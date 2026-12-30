//! When an agent's plan is used up, the next of the user's list goes on in its chat. Only those the
//! user put there: another company then reads what was said. Never one of the same plan, and in an
//! offline folder only a local one, as everywhere.

use std::sync::Arc;
use std::time::Duration;

use tokio::time::Instant;

use super::{Ask, Runtime, lock, now};
use crate::config::{Agent, AgentKind};
use crate::store::Chat;

const GO_ON: &str = "The assistant before you had to stop in the middle of its work: its plan is \
used up. Go on with the user's last message from where it stopped. What it changed is in the files \
already: look before you do a thing again.";

/// It said itself that nothing is left, and not until when: it is asked again after this.
const REST: Duration = Duration::from_secs(1800);

/// The programs say it in words only. A "rate limit" passes in a moment and is not meant.
fn says_used_up(error: &str) -> bool {
    let error = error.to_lowercase();
    let has = |words: &[&str]| words.iter().any(|words| error.contains(words));
    if has(&["rate limit", "fast limit", "context", "token limit"]) {
        return false;
    }
    // "You've hit your session limit", "your monthly spend limit", "your org's limit"
    let hit = error.split("hit your ").nth(1).is_some_and(|rest| {
        rest.split(['.', '\n', '\u{b7}']).next().is_some_and(|said| said.contains("limit"))
    });
    hit || has(&["usage limit", "hour limit", "weekly limit"])
        || has(&["insufficient_quota", "insufficient credits"])
}

/// Two with the same one of these are paid for by the same plan or account.
fn payer(agent: &Agent) -> String {
    match agent.kind {
        AgentKind::Local => format!("local {}", agent.id),
        AgentKind::Service => {
            let host = agent.address.split("://").last().unwrap_or_default();
            format!("service {}", host.split('/').next().unwrap_or_default())
        }
        kind => format!("{kind:?}"),
    }
}

impl Runtime {
    /// How much of its plan is used, when that is as much as may be.
    fn used_up(&self, agent: &Agent) -> Option<String> {
        if agent.kind == AgentKind::Local {
            return None;
        }
        let most = f64::from(self.config().limits.plan_percent);
        let used = lock(&self.store).plan_used(agent.kind, now()).unwrap_or(0.0);
        if used >= most {
            return Some(format!("{used:.0}% of {}'s plan is used", agent.name));
        }
        let rests = lock(&self.resting).get(&payer(agent)).is_some_and(|at| at.elapsed() < REST);
        rests.then(|| format!("{}'s plan is used up", agent.name))
    }

    /// The first of the user's list that may work there and has something left.
    fn next_for(&self, chat: &Chat, before: &Agent, pictures: bool) -> Option<Agent> {
        let config = self.config();
        config.takeover.iter().find_map(|id| {
            let next = self.agent_for(id, &chat.project).ok()?;
            let may = payer(&next) != payer(before)
                && self.used_up(&next).is_none()
                && (!pictures || self.sees(&next));
            may.then_some(next)
        })
    }

    /// Before a message is sent: the chat is given on if its agent has nothing left. With nobody to
    /// take over it stays, and is refused as before.
    pub(super) fn hand_on(&self, id: &str, pictures: bool) -> Result<(), String> {
        let chat = lock(&self.store).chat(id)?;
        let Ok(agent) = self.agent_for(&chat.agent, &chat.project) else { return Ok(()) };
        let Some(why) = self.used_up(&agent) else { return Ok(()) };
        match self.next_for(&chat, &agent, pictures) {
            Some(next) => self.switch_because(id, &next.id, &why),
            None => Ok(()),
        }
    }

    /// Its work ended with this error. If that was its plan, the next goes on with it by itself.
    pub(super) fn go_on_with_next(
        self: &Arc<Self>,
        id: &str,
        error: &str,
        look: bool,
    ) -> Result<(), String> {
        let chat = lock(&self.store).chat(id)?;
        if chat.parent.is_some() || self.is_exam(&chat.project) {
            return Ok(());
        }
        let agent = self.agent_for(&chat.agent, &chat.project)?;
        if agent.kind == AgentKind::Local {
            return Ok(());
        }
        if says_used_up(error) {
            lock(&self.resting).insert(payer(&agent), Instant::now());
        } else if lock(&self.store).plan_used(agent.kind, now())? < 100.0 {
            return Ok(());
        }
        let Some(next) = self.next_for(&chat, &agent, false) else { return Ok(()) };
        self.switch_because(id, &next.id, &format!("{}'s plan is used up", agent.name))?;
        let ask = Ask {
            shown: None,
            told: GO_ON,
            pictures: &[],
            files: &[],
            look,
            talk: None,
            again: None,
        };
        self.hold_no_more(id);
        self.begin(id, &ask)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::config::Config;
    use crate::runtime::Timing;
    use crate::types::Limit;

    #[test]
    fn the_next_one_the_user_listed_takes_over_and_never_leaves_an_offline_folder() {
        // Arrange
        let dir = tempfile::tempdir().unwrap();
        let project = dir.path().canonicalize().unwrap().join("project");
        std::fs::create_dir_all(&project).unwrap();
        let project = project.display().to_string();
        let runtime =
            Runtime::new(&dir.path().join("data"), Timing::default(), Box::new(|_| ())).unwrap();
        let agent = |id: &str, kind: AgentKind| Agent {
            id: id.into(),
            name: id.into(),
            kind,
            ..runtime.config().agents[0].clone()
        };
        let config = Config {
            agents: vec![
                agent("claude", AgentKind::ClaudeCli),
                agent("claude2", AgentKind::ClaudeCli),
                agent("codex", AgentKind::CodexAppServer),
                agent("local", AgentKind::Local),
            ],
            ..(*runtime.config()).clone()
        };
        let list = |takeover: &[&str]| {
            let takeover = takeover.iter().map(|id| (*id).to_owned()).collect();
            *lock(&runtime.config) = Arc::new(Config { takeover, ..config.clone() });
        };
        let used = |kind, used_percent| {
            let limit = Limit { label: "5h".into(), used_percent, resets_at: None };
            lock(&runtime.store).set_plan(kind, &[limit], now()).unwrap();
        };
        let after = |project: &str| {
            let id = runtime.create(project, "claude").unwrap().id;
            runtime.hand_on(&id, false).unwrap();
            lock(&runtime.store).chat(&id).unwrap().agent
        };

        // Act, Assert
        list(&["claude2", "codex", "local"]);
        assert_eq!(after(&project), "claude", "something is left");
        used(AgentKind::ClaudeCli, 100.0);
        assert_eq!(after(&project), "codex", "not the same plan under another name");
        used(AgentKind::CodexAppServer, 100.0);
        assert_eq!(after(&project), "local");
        list(&[]);
        assert_eq!(after(&project), "claude", "nobody was listed");
        used(AgentKind::CodexAppServer, 0.0);
        list(&["codex", "local"]);
        lock(&runtime.store).set_offline(&project, true).unwrap();
        let chat = runtime.create(&project, "local").unwrap();
        let claude = runtime.config().agent("claude").cloned().unwrap();
        let next = runtime.next_for(&chat, &claude, false).unwrap();
        assert_eq!(next.id, "local", "codex would carry it out of the folder");
    }

    #[test]
    fn only_a_plan_that_is_used_up_counts() {
        assert!(says_used_up("Claude AI usage limit reached|1700000000"));
        assert!(says_used_up("You've hit your limit · resets 3pm"));
        assert!(says_used_up("You've hit your session limit · resets 3pm"));
        assert!(says_used_up("You've hit your monthly spend limit."));
        assert!(says_used_up("5-hour limit reached ∙ resets 3pm"));
        assert!(!says_used_up("Context window limit reached"));
        assert!(!says_used_up("You've hit your fast limit"));
        assert!(!says_used_up("429 rate limit, retrying"));
        assert!(!says_used_up("Rate limit reached for the model, try again in 2 s"));
        assert!(!says_used_up("context limit reached"));
        assert!(!says_used_up("the agent ended"));
    }
}
