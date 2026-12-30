use crate::history::History;
use crate::{Answer, Question, Sources};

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

    pub(crate) fn answer(&mut self, question: &Question) -> Answer {
        self.history.refresh();
        let cursor = question.line.floor_char_boundary(question.cursor);
        let typed = &question.line[..cursor];
        let at_end = cursor == question.line.len();
        let ghost = (at_end && !typed.trim().is_empty())
            .then(|| self.history.ghost(typed))
            .flatten();
        Answer {
            id: question.id,
            ghost,
            items: Vec::new(),
        }
    }
}
