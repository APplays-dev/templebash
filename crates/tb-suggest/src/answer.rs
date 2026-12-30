use std::path::Path;
use std::time::{SystemTime, UNIX_EPOCH};

use crate::history::History;
use crate::{Answer, Item, ItemKind, Question, Sources};

const ITEMS: usize = 50;

pub(crate) struct Answerer {
    history: History,
}

impl Answerer {
    pub(crate) fn new(sources: Sources) -> Answerer {
        Answerer {
            history: History::new(
                sources.history_kind,
                sources.history_file,
                sources.home.as_deref(),
            ),
        }
    }

    pub(crate) fn ran(&mut self, line: &str, cwd: Option<&Path>) {
        self.history.ran(line, cwd, now());
    }

    pub(crate) fn answer(&mut self, question: &Question) -> Answer {
        self.history.refresh();
        let cursor = question.line.floor_char_boundary(question.cursor);
        let typed = &question.line[..cursor];
        let at_end = cursor == question.line.len();
        let ghost = (at_end && !typed.trim().is_empty())
            .then(|| self.history.ghost(typed, question.cwd.as_deref()))
            .flatten();
        let items = if at_end && !typed.trim().is_empty() {
            self.past_lines(typed, question.cwd.as_deref(), ITEMS)
        } else {
            Vec::new()
        };
        Answer {
            id: question.id,
            ghost,
            items,
        }
    }

    /// Whole lines from history, which replace all that was typed.
    fn past_lines(&self, typed: &str, cwd: Option<&Path>, limit: usize) -> Vec<Item> {
        let now = now();
        self.history
            .matching(typed, cwd, limit)
            .into_iter()
            .map(|line| Item {
                label: line.text.clone(),
                replace: typed.chars().count(),
                insert: line.text.clone(),
                kind: ItemKind::History,
                detail: used(line.count(), line.time.map(|then| now.saturating_sub(then))),
            })
            .collect()
    }
}

fn now() -> u64 {
    SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map_or(0, |since| since.as_secs())
}

/// `used 12 times, 2 days ago`
fn used(count: u32, seconds_ago: Option<u64>) -> String {
    let times = match count {
        1 => "used once".to_owned(),
        count => format!("used {count} times"),
    };
    let Some(seconds) = seconds_ago else {
        return times;
    };
    let ago = [
        (365 * 86_400, "year"),
        (30 * 86_400, "month"),
        (86_400, "day"),
        (3600, "hour"),
        (60, "minute"),
    ]
    .into_iter()
    .find(|&(length, _)| seconds >= length);
    match ago {
        None => format!("{times}, just now"),
        Some((length, unit)) => {
            let n = seconds / length;
            let s = if n == 1 { "" } else { "s" };
            format!("{times}, {n} {unit}{s} ago")
        }
    }
}
