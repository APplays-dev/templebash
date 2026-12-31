//! Values that change: brought up to date every [`EVERY`] while the start screen is in view
//! (BH-start-37). A thread of its own reads them, and the screen is drawn again where it stands.

use std::collections::HashMap;
use std::sync::Arc;
use std::sync::mpsc::{self, Receiver, Sender};
use std::thread;
use std::time::{Duration, Instant};

use tb_core::id::ViewId;
use tb_core::settings::Settings;
use tb_core::template::{Field, LineValue, PieceKind, Template};

use super::lock;
use super::readings::Sampler;
use crate::terminal::Terminal;

const EVERY: Duration = Duration::from_secs(2);

/// What reads the values, and when it is next asked.
#[derive(Default)]
pub(in crate::terminal) struct Refresh {
    /// The fields of the start screen that change. Empty when there is nothing to read.
    fields: Vec<Field>,
    due: Option<Instant>,
    /// A reading has not come back yet.
    asked: bool,
    reader: Option<Reader>,
}

/// The thread that reads. It ends when this is dropped.
struct Reader {
    ask: Sender<(ViewId, Vec<Field>)>,
    answers: Receiver<HashMap<Field, String>>,
}

impl Reader {
    /// `wake` is called when the answer to what a view asked is there.
    fn start(wake: Arc<dyn Fn(ViewId) + Send + Sync>) -> Self {
        let (ask, asked) = mpsc::channel::<(ViewId, Vec<Field>)>();
        let (answer, answers) = mpsc::channel();
        thread::spawn(move || {
            let mut sampler = Sampler::default();
            for (view, fields) in asked {
                if answer.send(sampler.read(&fields)).is_err() {
                    break;
                }
                wake(view);
            }
        });
        Self { ask, answers }
    }
}

fn changes(field: Field) -> bool {
    matches!(
        field,
        Field::Date
            | Field::Uptime
            | Field::Memory
            | Field::Disk
            | Field::Load
            | Field::Processes
            | Field::CpuUse
            | Field::CpuTemp
            | Field::GpuUse
            | Field::GpuTemp
            | Field::NetDown
            | Field::NetUp
            | Field::NetReceived
            | Field::NetSent
    )
}

/// The fields that the text of `template` names, in any of its sizes.
pub(super) fn fields(template: &Template) -> impl Iterator<Item = Field> {
    let own = [&template.medium, &template.small];
    let own = own.into_iter().flatten().flat_map(|a| &a.pieces);
    template
        .pieces
        .iter()
        .chain(own)
        .filter_map(|p| match &p.kind {
            PieceKind::Text(text) if p.visible => Some(&text.lines),
            _ => None,
        })
        .flatten()
        .filter_map(|l| match l.value {
            LineValue::Field(field) => Some(field),
            LineValue::Text(_) | LineValue::Command(_) => None,
        })
}

impl Refresh {
    /// Takes the fields of the start screen of `settings` that change.
    pub(super) fn follow(&mut self, settings: &Settings) {
        let template = settings.find_template(&settings.template);
        let template = template.filter(|_| settings.start_screen);
        let mut wanted: Vec<Field> = Vec::new();
        for field in template.into_iter().flat_map(fields) {
            if changes(field) && !wanted.contains(&field) {
                wanted.push(field);
            }
        }
        self.fields = wanted;
    }

    /// Nothing is read any more, until the next [`Refresh::follow`].
    pub(super) fn stop(&mut self) {
        self.fields.clear();
    }
}

impl Terminal {
    /// Brings the values of the start screen in front up to date when that is due. `minimised` is
    /// asked before anything is read. Returns when to call again: `None` while there is
    /// nothing to read or it is out of sight, until something else happens in the window.
    ///
    /// Not on Windows, where an open start screen is not drawn again yet.
    pub fn refresh_start_screen(
        &mut self,
        now: Instant,
        minimised: impl FnOnce() -> bool,
    ) -> Option<Instant> {
        let refresh = &mut self.start_refresh;
        if cfg!(windows) || refresh.fields.is_empty() {
            return None;
        }
        let answer = refresh
            .reader
            .as_ref()
            .and_then(|r| r.answers.try_recv().ok());
        let answered = answer.is_some();
        if let Some(found) = answer {
            refresh.asked = false;
            lock(&self.start_motion.shared.live).extend(found);
        }
        let due = refresh.due.is_none_or(|due| due <= now);
        if !answered && !due {
            return refresh.due;
        }
        // What has come is drawn, and drawing tells whether the block is in sight.
        let view = self.play_openings()?;
        let refresh = &mut self.start_refresh;
        if due && !refresh.asked {
            if minimised() {
                return None;
            }
            let reader = refresh
                .reader
                .get_or_insert_with(|| Reader::start(Arc::clone(&self.spawner.wake)));
            refresh.asked = reader.ask.send((view, refresh.fields.clone())).is_ok();
            refresh.due = Some(now + EVERY);
        }
        // A slow reading is not asked for again: its answer wakes the window.
        refresh.due.filter(|due| *due > now)
    }
}
