//! Work an agent begins by itself at a set time, and what the user wants to be reminded of.

use serde::{Deserialize, Serialize};

use crate::config::Config;
use crate::teams::Team;

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct Plan {
    #[serde(default)]
    pub id: String,
    pub name: String,
    pub agent: String,
    pub project: String,
    pub text: String,
    /// HH:MM, by this machine's clock.
    pub time: String,
    /// 0 is Sunday.
    pub days: Vec<u8>,
    /// Only once, on this day (YYYY-MM-DD); empty is every week on `days`.
    #[serde(default)]
    pub date: String,
    /// The user is only told `text`: no agent, no chat, no tokens.
    #[serde(default)]
    pub remind: bool,
    pub on: bool,
    /// Again every so many minutes after `time`, until `until`; 0 is once a day.
    #[serde(default)]
    pub every: u32,
    /// HH:MM; empty is until midnight.
    #[serde(default)]
    pub until: String,
    /// A saved team; its lead is the agent then.
    #[serde(default)]
    pub team: String,
    /// The day (YYYY-MM-DD) it last ran, or was too late for when it was made.
    #[serde(default)]
    pub last: String,
    /// Which time of that day it was, from 0.
    #[serde(default)]
    pub round: u32,
    /// Its chat of that day: later times go on in it.
    #[serde(default)]
    pub chat: String,
    /// Why it did not begin that day.
    #[serde(default)]
    pub error: String,
}

/// This machine's clock.
#[derive(Clone, Debug, PartialEq)]
pub struct Now {
    pub day: String,
    pub time: String,
    pub weekday: u8,
}

const MOST: usize = 50;

impl Plan {
    /// Late when Henchmen was closed or the machine asleep; not on a later day. Times that were
    /// missed in between are not made up for.
    pub fn due(&self, now: &Now) -> bool {
        if !self.date.is_empty() {
            // late on any later day too: a reminder that was slept through is still wanted
            return self.on
                && self.last.is_empty()
                && (&self.date, &self.time) <= (&now.day, &now.time);
        }
        self.on
            && self.days.contains(&now.weekday)
            && self.time <= now.time
            && (self.last != now.day || self.round_at(now) > self.round)
    }

    /// The latest time of the day that has come, from 0.
    pub fn round_at(&self, now: &Now) -> u32 {
        if self.every == 0 || !self.date.is_empty() {
            return 0;
        }
        let end =
            if self.until.is_empty() { &now.time } else { now.time.as_str().min(&self.until) };
        minutes(end).saturating_sub(minutes(&self.time)) / self.every
    }
}

/// Of the day, for a time that was checked.
fn minutes(time: &str) -> u32 {
    let part = |at: usize| time.get(at..at + 2).and_then(|t| t.parse::<u32>().ok()).unwrap_or(0);
    part(0) * 60 + part(3)
}

fn is_time(time: &str) -> bool {
    let Some((hour, minute)) = time.split_once(':') else { return false };
    let below =
        |text: &str, most: u8| text.len() == 2 && text.parse::<u8>().is_ok_and(|n| n < most);
    below(hour, 24) && below(minute, 60)
}

fn is_date(day: &str) -> bool {
    let part = |from: usize, to: usize| day.get(from..to).and_then(|t| t.parse::<u32>().ok());
    day.len() == 10
        && day.bytes().all(|b| b.is_ascii_digit() || b == b'-')
        && (day.get(4..5), day.get(7..8)) == (Some("-"), Some("-"))
        && part(5, 7).is_some_and(|m| (1..=12).contains(&m))
        && part(8, 10).is_some_and(|d| (1..=31).contains(&d))
}

pub fn checked(
    plans: Vec<Plan>,
    old: &[Plan],
    config: &Config,
    teams: &[Team],
    now: &Now,
) -> Result<Vec<Plan>, String> {
    if plans.len() > MOST {
        return Err(format!("at most {MOST} plans"));
    }
    let mut done = vec![];
    for mut plan in plans {
        plan.name = plan.name.trim().into();
        plan.text = plan.text.trim().into();
        if plan.remind && plan.text.is_empty() {
            return Err("write what to remind you of".into());
        }
        if plan.remind && plan.name.is_empty() {
            plan.name = plan.text.lines().next().unwrap_or_default().chars().take(60).collect();
        }
        if plan.name.is_empty() || plan.text.is_empty() {
            return Err("a plan needs a name and what to do".into());
        }
        let wrong = |what: &str| format!("\"{}\": {what}", plan.name);
        if !is_time(&plan.time) {
            return Err(wrong("the time is not like 09:00"));
        }
        let once = !plan.date.is_empty();
        if once && !is_date(&plan.date) {
            return Err(wrong("the day is not like 2026-12-31"));
        }
        if once {
            plan.every = 0;
        }
        if !once && (plan.days.is_empty() || plan.days.iter().any(|d| *d > 6)) {
            return Err(wrong("pick at least one day"));
        }
        if plan.every != 0 && !(5..=720).contains(&plan.every) {
            return Err(wrong("again every 5 minutes to 12 hours"));
        }
        if plan.every == 0 {
            plan.until = String::new();
        } else if !plan.until.is_empty() && (!is_time(&plan.until) || plan.until <= plan.time) {
            return Err(wrong("it ends after it begins, on the same day"));
        }
        if plan.remind {
            plan.team.clear();
            plan.agent.clear();
            plan.project.clear();
        }
        if !plan.team.is_empty() {
            let team = teams.iter().find(|t| t.id == plan.team);
            plan.agent.clone_from(&team.ok_or(wrong("its team is not there any more"))?.lead);
        }
        if !plan.remind && config.agent(&plan.agent).is_none() {
            return Err(wrong("its agent is not in the list"));
        }
        let before = old.iter().find(|p| !plan.id.is_empty() && p.id == plan.id);
        // one whose folder is away for now does not keep the others from being changed
        if !plan.remind && before.is_none_or(|p| p.project != plan.project) {
            let project = config.project(&plan.project).map_err(|e| wrong(&e))?;
            plan.project = project.display().to_string();
        }
        let same = before.is_some_and(|p| {
            (&p.time, &p.days, p.on, p.every, &p.until, &p.date)
                == (&plan.time, &plan.days, plan.on, plan.every, &plan.until, &plan.date)
        });
        (plan.last, plan.error) = match before {
            Some(p) => (p.last.clone(), p.error.clone()),
            None => Default::default(),
        };
        (plan.round, plan.chat) =
            before.map_or_else(Default::default, |p| (p.round, p.chat.clone()));
        // made in the afternoon for the morning: it starts tomorrow
        if !same {
            plan.last = String::new();
            // off is how one that has come is kept: it needs no new time
            if once && plan.on && (&plan.date, &plan.time) <= (&now.day, &now.time) {
                return Err(format!("\"{}\": that time is over", plan.name));
            }
            if !once && plan.due(now) || !once && !plan.on && plan.time <= now.time {
                plan.last.clone_from(&now.day);
                plan.round = plan.round_at(now);
            }
        }
        if before.is_none() {
            plan.id = uuid::Uuid::new_v4().to_string();
        }
        done.push(plan);
    }
    Ok(done)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn it_runs_once_a_day_and_not_for_a_time_already_past_when_made() {
        let dir = tempfile::tempdir().unwrap();
        let config = Config { blocked: vec![], ..Config::default() };
        let at =
            |day: &str, time: &str, weekday| Now { day: day.into(), time: time.into(), weekday };
        let plan = Plan {
            id: String::new(),
            name: "n".into(),
            agent: "claude".into(),
            project: dir.path().display().to_string(),
            text: "t".into(),
            time: "09:00".into(),
            days: vec![4, 5],
            date: String::new(),
            remind: false,
            on: true,
            every: 0,
            until: String::new(),
            team: String::new(),
            round: 0,
            chat: String::new(),
            last: String::new(),
            error: String::new(),
        };
        let thursday = at("2026-12-24", "15:00", 4);
        let made = checked(vec![plan.clone()], &[], &config, &[], &thursday).unwrap().remove(0);

        assert!(!made.due(&thursday), "09:00 is over");
        assert!(!made.due(&at("2026-12-25", "08:59", 5)));
        assert!(made.due(&at("2026-12-25", "11:30", 5)), "late is better than not");
        assert!(!made.due(&at("2026-12-26", "09:00", 6)), "not a day of it");
        let ran = Plan { last: "2026-12-25".into(), ..made.clone() };
        assert!(!ran.due(&at("2026-12-25", "23:00", 5)));

        // only its words change: it does not run a second time
        let edited = Plan { text: "other".into(), last: String::new(), ..ran.clone() };
        let kept =
            checked(vec![edited], &[ran], &config, &[], &at("2026-12-25", "12:00", 5)).unwrap();
        assert_eq!(kept[0].last, "2026-12-25");
        let wrong = Plan { time: "9:00".into(), ..plan.clone() };
        assert!(checked(vec![wrong], &[], &config, &[], &thursday).is_err());

        // again and again: each time once, and those that were missed not one after another
        let often = Plan { every: 30, until: "18:00".into(), ..plan };
        let made = checked(vec![often], &[], &config, &[], &thursday).unwrap().remove(0);
        assert!(!made.due(&at("2026-12-24", "15:29", 4)), "it waits for its next time");
        assert!(made.due(&at("2026-12-24", "15:30", 4)));
        let friday = at("2026-12-25", "11:40", 5);
        let ran = Plan { last: friday.day.clone(), round: made.round_at(&friday), ..made };
        assert!(!ran.due(&at("2026-12-25", "11:59", 5)));
        assert!(ran.due(&at("2026-12-25", "12:00", 5)));
        let end = at("2026-12-25", "18:00", 5);
        let ran = Plan { round: ran.round_at(&end), ..ran };
        assert!(!ran.due(&at("2026-12-25", "23:00", 5)), "it ended at 18:00");

        // once, and only told: no agent or folder is needed, and a day slept through does not lose it
        let once = Plan {
            name: String::new(),
            agent: String::new(),
            project: "/not/there".into(),
            text: "Call the bank\nabout the card".into(),
            time: "14:00".into(),
            days: vec![],
            date: "2026-12-25".into(),
            remind: true,
            every: 0,
            until: String::new(),
            last: String::new(),
            ..ran
        };
        let check = |plan: &Plan, now: &Now| checked(vec![plan.clone()], &[], &config, &[], now);
        let made = check(&once, &thursday).unwrap().remove(0);
        assert_eq!(made.name, "Call the bank");
        assert!(!made.due(&at("2026-12-25", "13:59", 5)));
        assert!(made.due(&at("2026-12-25", "14:00", 5)) && made.due(&at("2026-12-27", "08:00", 0)));
        let told = Plan { last: "2026-12-25".into(), ..made };
        assert!(!told.due(&at("2026-12-26", "15:00", 6)));
        assert!(check(&once, &at("2026-12-25", "14:01", 5)).is_err(), "that time is over");
        let wrong = Plan { date: "25-12-2026".into(), ..once };
        assert!(check(&wrong, &thursday).is_err());
    }
}
