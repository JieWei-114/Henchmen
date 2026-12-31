//! What goes between the user and an agent while it works. A word is given into the work itself where
//! the program takes it, or waits its turn; another agent can be picked meanwhile; and the agent can
//! ask the user a question with answers to pick from.

use std::sync::Arc;
use std::time::Duration;

use serde::Serialize;
use serde_json::{Value, json};
use tokio::sync::oneshot;

use super::{Ask, Event, Order, Runtime, lock, pictures};
use crate::types::{Action, ChatFile, Choice, Item, ItemKind, Tool, ToolStatus};

/// As the agents know it.
pub const ASK: &str = "ask_user";

/// A word to a helper stands in its steps, and in what its lead hears of it, behind this.
pub(super) const TOLD: &str = "You told it: ";

const TAKE_OVER: &str = "The user gave this conversation to you while the assistant before you was in \
the middle of its work. Go on with the user's last message from where it stopped. What it changed \
is in the files already: look before you do a thing again.";

/// Words that wait in one chat: enough for whoever thinks of one thing after another.
const MOST: usize = 20;
/// How long a question stands. The agent's own limit for a tool is two hours.
const PATIENCE: Duration = Duration::from_secs(3_600);

/// A message written while the agent works.
#[derive(Clone)]
pub(super) struct Said {
    id: String,
    text: String,
    /// What Conduit read in its files.
    about: String,
    pictures: Vec<String>,
    files: Vec<ChatFile>,
    /// For the work that goes on, not for after it.
    now: bool,
    /// It stands in the chat already: it was given to the agent, which was done before it read it.
    shown: bool,
    /// The agent said so.
    missed: bool,
    /// The work it was for was cut off: it is sent only when the user says so.
    held: bool,
}

#[derive(Default)]
pub(super) struct Between {
    said: Vec<Said>,
    /// Who goes on in this chat, and whether at once or when the work is done.
    next: Option<(String, bool)>,
}

/// The same as the user sees it.
#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize)]
pub struct Later {
    pub said: Vec<Waits>,
    /// The agent that goes on after this one.
    pub next: Option<String>,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize)]
pub struct Waits {
    pub id: String,
    pub text: String,
    pub pictures: usize,
    pub files: Vec<String>,
    pub now: bool,
    /// Only the user sends it.
    pub held: bool,
}

impl Runtime {
    pub fn later(&self, id: &str) -> Later {
        let all = lock(&self.between);
        let Some(between) = all.get(id) else { return Later::default() };
        let line = |one: &Said| Waits {
            id: one.id.clone(),
            text: one.text.clone(),
            pictures: one.pictures.len(),
            files: one.files.iter().map(|f| f.name.clone()).collect(),
            now: one.now && !one.held,
            held: one.held,
        };
        Later {
            said: between.said.iter().map(line).collect(),
            next: between.next.as_ref().map(|(agent, _)| agent.clone()),
        }
    }

    /// Who works here now, who will, and what waits to be said.
    pub(super) fn tell_later(&self, id: &str) {
        let Ok(chat) = lock(&self.store).chat(id) else { return };
        // read and told in one go: what is told last is how it stands
        let _one = lock(&self.telling);
        let later = self.later(id);
        self.tell(id, Event::Later { later, agent: chat.agent, team: chat.team });
    }

    /// `now`: the agent is to hear it in the middle of its work. Otherwise it is sent when that is
    /// done. To a helper only the first, and only words.
    pub async fn say(
        self: &Arc<Self>,
        id: &str,
        text: &str,
        given: &[String],
        files: &[i64],
        now: bool,
    ) -> Result<(), String> {
        let text = text.trim();
        if text.is_empty() && given.is_empty() && files.is_empty() {
            return Err("nothing to send".into());
        }
        pictures::check(given)?;
        let chat = lock(&self.store).chat(id)?;
        let helper = chat.parent.is_some();
        if helper && !(now && given.is_empty() && files.is_empty()) {
            return Err("a helper is told words only, while it works".into());
        }
        let agent = self.agent_for(&chat.agent, &chat.project)?;
        if !given.is_empty() && !self.sees(&agent) {
            return Err(format!("{} cannot see pictures", agent.name));
        }
        let (files, about) = if files.is_empty() {
            (vec![], String::new())
        } else {
            self.with_files(id, text, files, false).await?
        };
        let one = Said {
            id: uuid::Uuid::new_v4().to_string(),
            text: text.into(),
            about,
            pictures: given.to_vec(),
            files,
            now,
            shown: false,
            missed: false,
            held: false,
        };
        {
            // with `live` held: its turn cannot end between the look and the word
            let live = lock(&self.live);
            let busy = self.busy(&live, id);
            if helper && !busy {
                return Err("it is done already; write to the one it helps".into());
            }
            let mut all = lock(&self.between);
            let between = all.entry(id.into()).or_default();
            if between.said.len() >= MOST {
                return Err(format!("{MOST} messages wait here already"));
            }
            between.said.push(one);
        }
        self.tell_later(id);
        self.order(id, Order::Listen);
        self.say_next(id);
        Ok(())
    }

    /// Other words for one that waits; none takes it away. `now` as in `say`.
    pub fn change_said(
        self: &Arc<Self>,
        id: &str,
        said: &str,
        text: Option<&str>,
        now: bool,
    ) -> Result<(), String> {
        {
            let mut all = lock(&self.between);
            let gone = "the agent has it already";
            let between = all.get_mut(id).ok_or(gone)?;
            let at = between.said.iter().position(|s| s.id == said).ok_or(gone)?;
            match text.map(str::trim) {
                None => drop(between.said.remove(at)),
                Some(text) => {
                    let one = &mut between.said[at];
                    if text.is_empty() && one.pictures.is_empty() && one.files.is_empty() {
                        return Err("nothing to send".into());
                    }
                    // other words than those that stand in the chat
                    one.shown &= one.text == text;
                    one.text = text.into();
                    one.now = now;
                    one.held &= !now;
                    if now && !self.busy_now(id) {
                        // the one the user pressed goes first
                        let one = between.said.remove(at);
                        between.said.insert(0, one);
                    }
                }
            }
        }
        self.tell_later(id);
        if now {
            self.order(id, Order::Listen);
            self.say_next(id);
        }
        Ok(())
    }

    fn busy_now(&self, id: &str) -> bool {
        // not `busy`: `between` is held here, and is taken after `live` elsewhere
        self.live.try_lock().is_ok_and(|live| live.get(id).is_some_and(|l| l.running))
    }

    /// The next word that is for the work that goes on, given away.
    pub(super) fn heard(&self, id: &str) -> Option<Said> {
        let mut all = lock(&self.between);
        let said = &mut all.get_mut(id)?.said;
        let at = said.iter().position(|one| one.now && !one.held)?;
        Some(said.remove(at))
    }

    /// It could not be given: it goes before the others.
    pub(super) fn unheard(&self, id: &str, one: Said) {
        lock(&self.between).entry(id.into()).or_default().said.insert(0, one);
        self.tell_later(id);
    }

    /// Sends the first of what waits, if nobody works.
    pub(super) fn say_next(self: &Arc<Self>, id: &str) {
        // a helper works for its lead only: what it did not read is told the user (`after_turn`)
        let helper = lock(&self.store).chat(id).is_ok_and(|c| c.parent.is_some());
        if helper || self.busy(&lock(&self.live), id) {
            return;
        }
        let one = {
            let mut all = lock(&self.between);
            let Some(between) = all.get_mut(id) else { return };
            let Some(at) = between.said.iter().position(|one| !one.held) else { return };
            between.said.remove(at)
        };
        let sent = if one.shown {
            let told = format!("{}{}", one.about, one.text);
            self.begin(id, &Ask { told: &told, pictures: &one.pictures, ..Ask::quiet() })
        } else {
            self.send_what(id, &one.text, &one.about, &one.pictures, &one.files)
        };
        if let Err(why) = sent {
            let raced = self.busy(&lock(&self.live), id);
            self.unheard(id, one);
            if !raced {
                self.say_error(id, why);
            }
            return;
        }
        self.tell_later(id);
    }

    /// The work was cut off: what waits is not for whatever comes next.
    pub(super) fn hold(&self, id: &str) {
        if let Some(between) = lock(&self.between).get_mut(id) {
            between.said.iter_mut().for_each(|one| one.held = true);
        }
    }

    /// Another agent goes on with the work, and with what was said for it. What stands in the chat
    /// it reads there.
    pub(super) fn hold_no_more(&self, id: &str) {
        if let Some(between) = lock(&self.between).get_mut(id) {
            between.said.retain(|one| !one.shown || !one.about.is_empty());
            between.said.iter_mut().for_each(|one| one.held = false);
        }
        self.tell_later(id);
    }

    /// The messages that would be lost if Henchmen closed now, each chat in the user's words.
    pub(super) fn unsaid(&self) -> Vec<String> {
        let waiting: Vec<(String, usize)> =
            lock(&self.between).iter().map(|(id, b)| (id.clone(), b.said.len())).collect();
        let line = |(id, count): (String, usize)| {
            let title = lock(&self.store).chat(&id).ok().filter(|_| count > 0)?.title;
            let what =
                if count == 1 { "A message is".into() } else { format!("{count} messages are") };
            Some(format!("{what} not sent in \u{201c}{title}\u{201d}"))
        };
        waiting.into_iter().filter_map(line).collect()
    }

    fn say_error(&self, id: &str, why: String) {
        self.show(id, Item::text(uuid::Uuid::new_v4().to_string(), ItemKind::Error, why));
    }

    /// The work here ended: by itself, or `cut` by the user or an error. What waits is not sent into
    /// a stopped chat by itself: the user may not want it any more.
    pub(super) fn after_turn(self: &Arc<Self>, id: &str, cut: bool) {
        let Ok(chat) = lock(&self.store).chat(id) else {
            lock(&self.between).remove(id);
            return;
        };
        if chat.parent.is_some() {
            let left = lock(&self.between).remove(id).map(|b| b.said).unwrap_or_default();
            for one in left {
                let text = format!("It was done before it could read: {}", one.text);
                self.show(id, Item::text(one.id, ItemKind::Note, text));
            }
            return;
        }
        // another took over because the plan was used up: it is that one's turn now
        if self.busy(&lock(&self.live), id) {
            return;
        }
        if cut {
            self.hold(id);
        }
        let next = lock(&self.between).get_mut(id).and_then(|b| b.next.take());
        if let Some((agent, now)) = next {
            let mut done = self.switch_because(id, &agent, "you chose it");
            if now && done.is_ok() {
                self.hold_no_more(id);
                done = self.begin(id, &Ask { told: TAKE_OVER, ..Ask::quiet() });
            }
            if let Err(why) = done {
                self.say_error(id, why);
                self.tell_later(id);
                return;
            }
        }
        if !cut {
            self.say_next(id);
        }
    }

    /// Another agent for this chat. While one works: after that, or `now`, which stops it and has
    /// the new one go on. The one at work again takes the choice back.
    pub fn choose(self: &Arc<Self>, id: &str, agent: &str, now: bool) -> Result<(), String> {
        let chat = lock(&self.store).chat(id)?;
        let Some(turn) = self.turn(id) else {
            if let Some(between) = lock(&self.between).get_mut(id) {
                between.next = None;
            }
            let switched = self.switch(id, agent);
            self.tell_later(id);
            return switched;
        };
        self.agent_for(agent, &chat.project)?;
        let next = (agent != chat.agent).then(|| (agent.to_owned(), now));
        let stop = now && next.is_some();
        lock(&self.between).entry(id.into()).or_default().next = next;
        self.tell_later(id);
        if stop {
            // the work may have ended by itself just now, and the new one begun
            self.stop_turn(id, Some(turn));
        }
        Ok(())
    }

    /// What an agent is told of the tool to ask with.
    pub(super) fn ask_user_tool() -> Value {
        json!({ "name": ASK,
            "description": "Ask the user one thing only they can decide, and go on with the answer. \
They see it at once, on the Mac and on their phone, with your options as buttons, and can answer in \
their own words. For a choice that changes what you do next and that neither the files nor common \
sense settle: not for leave to run or edit something (that is asked by itself), and not for small \
matters, where you decide and say so. Plain words, in the user's language. The option you would take \
comes first; say in `about` what each one means for them.",
            "inputSchema": { "type": "object", "required": ["question"], "properties": {
                "question": { "type": "string", "maxLength": 600 },
                "options": { "type": "array", "maxItems": 4, "items": {
                    "type": "object", "required": ["label"], "properties": {
                        "label": { "type": "string", "maxLength": 80 },
                        "about": { "type": "string", "maxLength": 200 } } } } } } })
    }

    pub(super) async fn ask_user(&self, chat: &str, args: &Value) -> Result<String, String> {
        let short = |v: &Value, most: usize| -> String {
            v.as_str().unwrap_or_default().trim().chars().take(most).collect()
        };
        let question = short(&args["question"], 600);
        if question.is_empty() {
            return Err("give the question".into());
        }
        let turn = self.still(chat).ok_or("the user stopped this")?;
        let options = args["options"].as_array().into_iter().flatten().take(4);
        let choices = options
            .map(|o| Choice { label: short(&o["label"], 80), about: short(&o["about"], 200) });
        let id = uuid::Uuid::new_v4().to_string();
        let approval = format!("ask:{id}");
        let mut item = Item::tool(
            id,
            Tool {
                action: Action::Ask,
                target: question,
                diff: None,
                output: None,
                status: ToolStatus::Waiting,
                approval: Some(approval.clone()),
            },
        );
        item.choices = choices.filter(|c| !c.label.is_empty()).collect();
        let (sender, answered) = oneshot::channel();
        // before it is shown: an answer may come at once
        lock(&self.asks).insert(approval.clone(), (chat.into(), sender));
        self.show(chat, item.clone());
        let answer = self.answer_of(chat, turn, answered).await;
        lock(&self.asks).remove(&approval);
        if let Some(tool) = &mut item.tool {
            tool.approval = None;
            tool.status = if answer.is_ok() { ToolStatus::Done } else { ToolStatus::Failed };
            tool.output = Some(answer.clone().unwrap_or_else(|(shown, _)| shown.into()));
        }
        if lock(&self.store).chat(chat).is_ok() {
            self.show(chat, item);
        }
        answer.map(|text| format!("The user answered: {text}")).or_else(|(_, told)| Ok(told.into()))
    }

    /// The answer, or why there is none: as it is shown, and as the agent is told.
    async fn answer_of(
        &self,
        chat: &str,
        turn: u64,
        mut answered: oneshot::Receiver<String>,
    ) -> Result<String, (&'static str, &'static str)> {
        let stopped = ("Stopped", "The user stopped this.");
        let late = tokio::time::sleep(PATIENCE);
        tokio::pin!(late);
        loop {
            tokio::select! {
                answer = &mut answered => return answer.map_err(|_| stopped),
                () = &mut late => return Err(("Not answered: it went on by itself",
                    "The user is not there. Go on with what you think best, and say in your answer \
            what you assumed.")),
                () = tokio::time::sleep(Duration::from_millis(500)) => {
                    if self.turn(chat) != Some(turn) {
                        return Err(stopped);
                    }
                }
            }
        }
    }

    pub fn answer(&self, id: &str, approval: &str, text: &str, who: &str) -> Result<(), String> {
        let text = text.trim();
        if text.is_empty() {
            return Err("write an answer, or pick one".into());
        }
        let (chat, _) = self.asked(id, approval)?;
        let (_, waiting) =
            lock(&self.asks).remove(approval).ok_or("this question is over already")?;
        self.log(who, id, &chat.project, &format!("answered: {text}"), "")?;
        waiting.send(text.into()).map_err(|_| "this question is over already".into())
    }

    /// What the user wants an agent to keep in mind. It waits with the other lessons, to be tested.
    pub fn teach(&self, agent: &str, lesson: &str, why: &str) -> Result<(), String> {
        self.learn(agent, None, lesson, why)
    }
}

impl Said {
    pub(super) fn id(&self) -> &str {
        &self.id
    }

    pub(super) fn told(&self) -> String {
        format!("{}{}", self.about, self.text)
    }

    /// As it stands in the chat once the agent has it.
    pub(super) fn item(&self, runtime: &Runtime, chat: &str, helper: bool) -> Result<Item, String> {
        if helper {
            return Ok(Item::text(&self.id, ItemKind::Note, format!("{TOLD}{}", self.text)));
        }
        let mut item = Item::text(&self.id, ItemKind::User, &self.text);
        item.pictures = runtime.keep_pictures(chat, &self.pictures)?;
        item.files.clone_from(&self.files);
        Ok(item)
    }

    /// It stands in the chat, and is said again.
    pub(super) fn stands(mut self) -> Self {
        self.shown = true;
        self.missed = false;
        self
    }

    pub(super) fn after(mut self) -> Self {
        self.now = false;
        self
    }

    pub(super) fn missed(&mut self) {
        self.missed = true;
    }

    pub(super) fn is_missed(&self) -> bool {
        self.missed
    }
}
