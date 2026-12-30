//! Suggestions while typing (BH-sug-01 to BH-sug-14): an engine for each view, what of its answer
//! is on screen, and the keys and clicks that take it.
//!
//! The shell gets every key as it always does, unless the key takes the ghost or acts on a list
//! that the user has entered.

use std::ffi::OsString;
use std::path::PathBuf;
use std::sync::Arc;

use tb_core::geom::{CellPos, GridSize};
use tb_core::grid::GridSnapshot;
use tb_core::id::ViewId;
use tb_core::input::{Key, KeyEvent, Modifiers, MouseButton, MouseEvent, MouseKind};
use tb_core::settings::{ListStyle, Suggestions};
use tb_core::template::SizeClass;
use tb_suggest::{Answer, Engine, HistoryKind, Item, ItemKind, Question, Sources};
use tb_term::{ShellKind, TypedLine, View};

use super::{Effect, Pane, Session, Terminal};
use crate::chrome::text_width;
use crate::suggest_list::{self, LABEL_AT, ListRow, Table};

const POPOVER_ROWS: u16 = 8;
const STRIP_ROWS: u16 = 5;
/// The widest the popover gets, and the narrowest view that has one.
const POPOVER_COLS: u16 = 68;
const LEAST_COLS: u16 = 16;

/// What one view has been told about its typed line, and how the user deals with it.
#[derive(Default)]
pub(super) struct State {
    engine: Option<Engine>,
    /// The shell shows a ghost itself.
    own_ghost: bool,
    fish: bool,
    line: Option<TypedLine>,
    /// The number of the last question, and its line and folder.
    id: u64,
    asked: Option<(String, Option<PathBuf>)>,
    answer: Answer,
    /// The line that `answer` is for.
    answered: String,
    /// The line of the list the user has entered.
    chosen: Option<usize>,
    /// The first row on screen.
    first: usize,
    /// Esc closed the list, until the next command.
    closed: bool,
    /// Nothing shows until a letter is typed.
    muted: bool,
    /// The shell searches its history: what is on the row is not a command line.
    searching: bool,
    /// The cursor was moved back into the line.
    moved: bool,
    /// Where the line that Enter sent started, and its text: nothing shows until it is gone.
    entered: Option<(CellPos, String)>,
    /// The line as it will be once the shell has echoed what was typed.
    ahead: Option<String>,
    /// Keys went to the shell and nothing has come back.
    unechoed: bool,
    /// Enter picked a line; a held Enter must not then run it.
    picked: bool,
}

impl State {
    fn hide(&mut self) {
        self.muted = true;
        self.forget_answer();
    }

    fn forget_answer(&mut self) {
        self.answer = Answer::default();
        self.answered.clear();
        self.chosen = None;
        self.first = 0;
    }

    /// `text` goes to the shell at the cursor.
    fn follow(&mut self, text: &str) {
        let typed = self.ahead.take();
        self.ahead = match &self.line {
            Some(line) if !self.moved && self.entered.is_none() => {
                Some(typed.unwrap_or_else(|| line.text.clone()) + text)
            }
            _ => None,
        };
    }

    /// The command is over, one way or the other.
    fn new_command(&mut self) {
        self.forget_answer();
        self.closed = false;
        self.muted = false;
        self.searching = false;
        self.moved = false;
        self.ahead = None;
        self.asked = None;
    }

    fn text(&self) -> Option<&str> {
        let line = self.line.as_ref()?;
        let shows = !self.muted && !self.searching && self.entered.is_none();
        (shows && !line.text.trim().is_empty()).then_some(line.text.as_str())
    }

    /// The answer is for the line as it stands, so that a choice from it means what it shows.
    fn current(&self) -> bool {
        !self.unechoed && self.text() == Some(self.answered.as_str())
    }

    /// The rest of the suggested line. While the typed letters go along it, it only gets shorter.
    fn ghost(&self) -> Option<String> {
        let text = self.text()?;
        if self.own_ghost || self.line.as_ref()?.cells_after {
            return None;
        }
        let full = format!("{}{}", self.answered, self.answer.ghost.as_ref()?);
        let rest = full.strip_prefix(text)?;
        (!rest.is_empty()).then(|| rest.to_owned())
    }

    fn items(&self) -> &[Item] {
        let Some(text) = self.text().filter(|_| !self.closed) else {
            return &[];
        };
        // An answer to a line that has nothing to do with this one is not shown meanwhile.
        let near = text.starts_with(&self.answered) || self.answered.starts_with(text);
        if near && !self.answered.is_empty() {
            &self.answer.items
        } else {
            &[]
        }
    }

    fn take_answer(&mut self) -> bool {
        let Some(answer) = self.engine.as_ref().and_then(Engine::poll) else {
            return false;
        };
        let Some((line, _)) = &self.asked else {
            return false;
        };
        if answer.id != self.id {
            return false;
        }
        let news = answer.items != self.answer.items
            || answer.ghost != self.answer.ghost
            || *line != self.answered;
        // A later answer may sort differently: the choice stays on its line.
        let held = self.chosen.and_then(|i| self.answer.items.get(i));
        self.chosen = held.and_then(|held| answer.items.iter().position(|item| item == held));
        self.answered.clone_from(line);
        self.answer = answer;
        news
    }
}

/// What the view shows of the list, and where: cells of the view.
struct Placed {
    style: ListStyle,
    origin: CellPos,
    size: GridSize,
    first: usize,
    shown: usize,
}

impl Placed {
    /// The index of the item at `pos`, which is inside.
    fn item(&self, pos: CellPos) -> Option<usize> {
        let row = usize::from(pos.row - self.origin.row).checked_sub(1)?;
        (row < self.shown).then_some(self.first + row)
    }
}

/// Where the list goes in a view of `view` cells with the typed line on the rows `line`: below it,
/// else above it, else on the side with more room. It never covers the line.
fn place(
    state: &State,
    style: ListStyle,
    view: GridSize,
    line: std::ops::Range<u16>,
    word_col: u16,
) -> Option<Placed> {
    let items = state.items();
    let count = u16::try_from(items.len()).unwrap_or(u16::MAX);
    let (most, around, cols) = match style {
        ListStyle::Popover => (POPOVER_ROWS, 2, view.cols.min(POPOVER_COLS)),
        ListStyle::Strip => (STRIP_ROWS, 1, view.cols),
        ListStyle::Off => return None,
    };
    if count == 0 || view.cols < LEAST_COLS {
        return None;
    }
    let wanted = count.min(most) + around;
    let above = line.start;
    let below = view.rows.saturating_sub(line.end);
    let (row, rows) = if wanted <= below {
        (line.end, wanted)
    } else if wanted <= above {
        (line.start - wanted, wanted)
    } else if below >= above {
        (line.end, below)
    } else {
        (0, above)
    };
    let shown = usize::from(rows.checked_sub(around).filter(|&rows| rows > 0)?);
    let chosen = state.chosen.unwrap_or(state.first);
    let first = state
        .first
        .min(chosen)
        .max((chosen + 1).saturating_sub(shown))
        .min(items.len() - shown.min(items.len()));
    let col = match style {
        // The labels stand under the word they complete.
        ListStyle::Popover => word_col.saturating_sub(LABEL_AT).min(view.cols - cols),
        _ => 0,
    };
    Some(Placed {
        style,
        origin: CellPos::new(col, row),
        size: GridSize::new(cols, rows),
        first,
        shown,
    })
}

fn kind_name(kind: ItemKind) -> &'static str {
    match kind {
        ItemKind::History => "history",
        ItemKind::Command => "command",
        ItemKind::Alias => "alias",
        ItemKind::Subcommand => "subcommand",
        ItemKind::Option => "option",
        ItemKind::Folder => "folder",
        ItemKind::File => "file",
    }
}

/// The parts of `line` that `item` completes, to be marked in its label.
fn typed_parts<'a>(line: &'a str, item: &Item) -> Vec<&'a str> {
    let kept = line.chars().count().saturating_sub(item.replace);
    let from = line
        .char_indices()
        .nth(kept)
        .map_or(line.len(), |(at, _)| at);
    let typed = &line[from..];
    if item.kind == ItemKind::History {
        if item.label.starts_with(typed) {
            return vec![typed];
        }
        return typed.split_whitespace().collect();
    }
    // A path's label is the name without its folders.
    let name = typed.rsplit(['/', '\\']).next().unwrap_or(typed);
    vec![name.trim_start_matches(['\'', '"'])]
}

fn table<'a>(state: &'a State, placed: &Placed) -> Table<'a> {
    let items = state.items();
    let rows = items
        .iter()
        .skip(placed.first)
        .take(placed.shown)
        .map(|item| ListRow {
            label: &item.label,
            kind: kind_name(item.kind),
            detail: &item.detail,
            typed: typed_parts(&state.answered, item),
        })
        .collect();
    Table {
        rows,
        chosen: state.chosen.map(|c| c - placed.first),
        position: (state.chosen.unwrap_or(placed.first), items.len()),
        widest: items
            .iter()
            .map(|item| text_width(&item.label))
            .max()
            .unwrap_or(0),
    }
}

/// Where to look for what `view`, started by this terminal, may run.
fn sources(terminal: &Terminal, view: &View) -> Sources {
    let facts = view.shell_facts();
    let command = &terminal.spawner.command;
    let env = |name: &str| -> Option<OsString> {
        let set = command.env.iter().rev().find(|(key, _)| {
            let key = key.to_string_lossy();
            key == name || cfg!(windows) && key.eq_ignore_ascii_case(name)
        });
        set.map(|(_, value)| value.clone())
    };
    let history_kind = match facts.kind {
        ShellKind::Bash => HistoryKind::Bash,
        ShellKind::Zsh => HistoryKind::Zsh,
        ShellKind::Fish => HistoryKind::Fish,
        ShellKind::PowerShell => HistoryKind::PowerShell,
        ShellKind::Cmd | ShellKind::Other => HistoryKind::None,
    };
    // These three tell their file. One that keeps none must not have the usual one read.
    let tells = matches!(
        history_kind,
        HistoryKind::Bash | HistoryKind::Zsh | HistoryKind::Fish
    );
    let history_file = facts.history_file.or_else(|| tells.then(PathBuf::new));
    let home = (!cfg!(windows))
        .then(|| env("HOME").map(PathBuf::from))
        .flatten();
    Sources {
        history_file,
        history_kind,
        path: env("PATH").or_else(|| tb_plugins::path_for(&command.program)),
        aliases: facts.aliases,
        home: home.or_else(|| terminal.spawner.home.clone()),
    }
}

fn on(suggestions: &Suggestions) -> bool {
    let list = &suggestions.list;
    suggestions.ghost || [list.wide, list.medium, list.small] != [ListStyle::Off; 3]
}

/// What one key does to the line, for what is shown after it.
enum Does<'a> {
    Types(&'a str),
    Erases,
    Runs,
    Cancels,
    /// Changes the line in a way that only the echo tells.
    Edits,
    Searches,
    StopsSearch,
    /// Leaves the line, or the cursor's place at its end.
    Leaves {
        moves_back: bool,
    },
    Completes,
    End,
    Nothing,
}

fn does(event: &KeyEvent) -> Does<'_> {
    let ctrl = event.mods.contains(Modifiers::CTRL);
    let alt = event.mods.contains(Modifiers::ALT);
    let logo = event.mods.contains(Modifiers::SUPER);
    let plain = event.mods.is_empty() || event.mods == Modifiers::SHIFT;
    // AltGr counts as Ctrl with Alt on Windows; either one alone makes a control character.
    if let Some(text) = event.text.as_deref()
        && ctrl == alt
        && !logo
        && !text.is_empty()
        && !text.chars().any(char::is_control)
    {
        return Does::Types(text);
    }
    match event.key {
        Key::Backspace if plain => Does::Erases,
        Key::Backspace | Key::Delete => Does::Edits,
        Key::Enter if plain => Does::Runs,
        Key::Enter => Does::Edits,
        Key::Tab => Does::Completes,
        Key::End if plain => Does::End,
        Key::Escape => Does::Leaves { moves_back: false },
        Key::Left | Key::Home => Does::Leaves { moves_back: true },
        Key::Up | Key::Down | Key::Right | Key::PageUp | Key::PageDown => {
            Does::Leaves { moves_back: false }
        }
        Key::Char(c) if ctrl && !alt => match c.to_ascii_lowercase() {
            'j' | 'm' => Does::Runs,
            'c' => Does::Cancels,
            'u' | 'w' | 'k' | 'd' | 'h' | 'y' => Does::Edits,
            'r' | 's' => Does::Searches,
            'g' => Does::StopsSearch,
            'l' => Does::Nothing,
            'a' | 'b' => Does::Leaves { moves_back: true },
            _ => Does::Leaves { moves_back: false },
        },
        Key::Char(c) if alt => match c {
            'b' => Does::Leaves { moves_back: true },
            'd' => Does::Edits,
            _ => Does::Leaves { moves_back: false },
        },
        _ => Does::Nothing,
    }
}

/// The first word of `ghost`, with the blanks before it.
fn next_word(ghost: &str) -> &str {
    let start = ghost.len() - ghost.trim_start().len();
    let end = ghost[start..]
        .find(char::is_whitespace)
        .map_or(ghost.len(), |at| start + at);
    &ghost[..end]
}

impl Terminal {
    /// Takes on the settings for suggestions, at once in every view.
    pub fn set_suggestions(&mut self, suggestions: Suggestions) {
        self.dirty |= suggestions != self.suggestions;
        self.suggestions = suggestions;
        if !on(&self.suggestions) {
            for session in self.tabs.sessions.values_mut() {
                session.suggest = State::default();
            }
        }
        self.refresh_all_suggestions();
    }

    /// Makes every view's engine anew, with the `PATH` known now.
    pub(super) fn renew_suggestions(&mut self) {
        for session in self.tabs.sessions.values_mut() {
            session.suggest.engine = None;
            session.suggest.asked = None;
        }
        self.refresh_all_suggestions();
    }

    pub(super) fn refresh_all_suggestions(&mut self) {
        let views: Vec<ViewId> = self.tabs.sessions.keys().copied().collect();
        for id in views {
            self.refresh_suggestions(id);
        }
    }

    /// Reads the typed line of `id` again, asks about it if it changed, and takes in an answer.
    pub(super) fn refresh_suggestions(&mut self, id: ViewId) {
        if !on(&self.suggestions) {
            return;
        }
        let Some(session) = self.tabs.sessions.get(&id) else {
            return;
        };
        let view = session.view().filter(|_| session.ended.is_none());
        let line = view.and_then(View::typed_line);
        let folder = view.and_then(View::cwd).map(PathBuf::from);
        let made = match (view, &line, &session.suggest.engine) {
            (Some(view), Some(_), None) => {
                let wake = Arc::clone(&self.spawner.wake);
                let engine = Engine::new(sources(self, view), Box::new(move || wake(id)));
                let facts = view.shell_facts();
                Some((engine, facts.own_ghost, facts.kind == ShellKind::Fish))
            }
            _ => None,
        };
        let Some(session) = self.tabs.sessions.get_mut(&id) else {
            return;
        };
        let state = &mut session.suggest;
        if let Some((engine, own_ghost, fish)) = made {
            (state.engine, state.own_ghost, state.fish) = (Some(engine), own_ghost, fish);
        }
        let gone = state.entered.as_ref().is_some_and(|(start, ran)| {
            line.as_ref().is_none_or(|line| {
                line.start != *start || line.text.is_empty() || !ran.starts_with(&line.text)
            })
        });
        if gone {
            state.entered = None;
        }
        if let Some(line) = &line {
            if let Some(ahead) = &state.ahead
                && (*ahead == line.text
                    || !(ahead.starts_with(&line.text) || line.text.starts_with(ahead)))
            {
                state.ahead = None;
            }
            let asked = (line.text.clone(), folder);
            if state.entered.is_none()
                && state.asked.as_ref() != Some(&asked)
                && let Some(engine) = &state.engine
            {
                state.id += 1;
                engine.ask(Question {
                    id: state.id,
                    line: asked.0.clone(),
                    cursor: asked.0.len(),
                    cwd: asked.1.clone(),
                });
                state.asked = Some(asked);
                state.chosen = None;
                state.first = 0;
            }
        }
        state.line = line;
        self.dirty |= state.take_answer();
    }

    /// The shell has written something: what it was sent may show now.
    pub(super) fn echoed(&mut self, id: ViewId) {
        if let Some(session) = self.tabs.sessions.get_mut(&id) {
            session.suggest.unechoed = false;
        }
    }

    /// The view in front, when nothing lies over its line.
    fn suggesting(&self) -> Option<&Session> {
        let session = self.tabs.active()?;
        let selects = self.grab.is_some() && session.view()?.selection_text().is_some();
        let covered = self.ask.is_some()
            || self.menu.is_open()
            || self.renaming.is_some()
            || self.composing()
            || selects
            || self.screen_of(session.id).is_some()
            || self.command_menu_shown();
        (!covered && on(&self.suggestions)).then_some(session)
    }

    /// Where the list stands in the view in front, whose screen is `grid`.
    fn list_at(&self, grid: &GridSnapshot) -> Option<Placed> {
        let session = self.suggesting()?;
        let state = &session.suggest;
        let line = state.line.as_ref()?;
        let cursor = grid.cursor;
        if !cursor.visible || grid.scroll_offset != 0 {
            return None;
        }
        let size = grid.size();
        let style = *self.suggestions.list.get(SizeClass::of(size.cols));
        let mut last = cursor.pos.row;
        // What stands after the cursor may go on in further rows.
        let full = |row| {
            let end = grid.cell(CellPos::new(size.cols.saturating_sub(1), row));
            end.is_some_and(|c| c.ch != ' ')
        };
        while line.cells_after && last + 1 < size.rows && full(last) {
            last += 1;
        }
        let word = line.text.rsplit(char::is_whitespace).next().unwrap_or("");
        let word_col = cursor.pos.col.saturating_sub(text_width(word));
        place(state, style, size, line.start.row..last + 1, word_col)
    }

    /// The same for keys and clicks, which have no screen at hand.
    fn list_now(&self) -> Option<Placed> {
        let session = self.suggesting()?;
        if session.suggest.items().is_empty() {
            return None;
        }
        self.list_at(&session.view()?.snapshot())
    }

    /// The ghost of the view in front, when it is on screen and may be taken: one for the line as
    /// it was before the last keys would be typed in after them.
    fn ghost_now(&self) -> Option<String> {
        let session = self.suggesting().filter(|s| s.suggest.current())?;
        let ghost = session.suggest.ghost().filter(|_| self.suggestions.ghost)?;
        let cursor = session.view()?.snapshot().cursor;
        cursor.visible.then_some(ghost)
    }

    /// Draws the ghost into the copy of the screen of the view in front, which `panes` starts
    /// with, and returns the list to go over it.
    pub(super) fn overlay_suggestions(&self, panes: &mut [Pane]) -> Option<Pane> {
        let session = self.suggesting()?;
        let pane = panes.first_mut().filter(|p| p.view == Some(session.id))?;
        let state = &session.suggest;
        let placed = self.list_at(&pane.grid);
        if let Some(ghost) = state.ghost().filter(|_| self.suggestions.ghost)
            && pane.grid.cursor.visible
        {
            suggest_list::ghost(&mut pane.grid, &ghost);
        }
        let placed = placed?;
        let table = table(state, &placed);
        let cols = placed.size.cols;
        let grid = match placed.style {
            ListStyle::Strip => suggest_list::strip(cols, &table),
            _ => suggest_list::popover(cols, &table),
        };
        let origin = CellPos::new(
            pane.origin.col + placed.origin.col,
            pane.origin.row + placed.origin.row,
        );
        Some(Pane::chrome(origin, grid))
    }

    /// Takes a key for the ghost or the list, and else notes what it does to the line. `None`
    /// when the shell must get it.
    pub(super) fn suggest_key(&mut self, event: &KeyEvent) -> Option<Vec<Effect>> {
        if !on(&self.suggestions) {
            return None;
        }
        let bare = event.mods.is_empty();
        // Both read the screen, which typing has no use for.
        let acts_on_list = matches!(
            event.key,
            Key::Up | Key::Down | Key::Enter | Key::Tab | Key::Escape
        );
        let placed = (bare && acts_on_list).then(|| self.list_now()).flatten();
        // A held key never takes it.
        let takes_ghost = matches!(event.key, Key::Right | Key::End) && !event.repeat;
        let ghost = takes_ghost.then(|| self.ghost_now()).flatten();
        let state = &mut self.tabs.active_mut()?.suggest;
        let held = event.repeat && std::mem::replace(&mut state.picked, false);
        if held && event.key == Key::Enter {
            state.picked = true;
            return Some(Vec::new());
        }
        state.picked = false;
        if placed.is_some() && state.current() {
            let count = state.answer.items.len();
            match (event.key, state.chosen) {
                (Key::Up, Some(at)) if bare => return self.choose((at + count - 1) % count),
                (Key::Down, Some(at)) if bare => return self.choose((at + 1) % count),
                (Key::Down, None) if bare => return self.choose(0),
                (Key::Enter | Key::Tab, Some(at)) if bare => {
                    return Some(if event.repeat {
                        Vec::new()
                    } else {
                        self.put_in(at)
                    });
                }
                (Key::Escape, Some(_)) if bare => {
                    state.closed = true;
                    state.hide();
                    self.dirty = true;
                    return Some(Vec::new());
                }
                _ => {}
            }
        }
        self.dirty |= state.chosen.take().is_some();
        if let Some(ghost) = ghost {
            let word_mods = if cfg!(target_os = "macos") {
                Modifiers::ALT
            } else {
                Modifiers::CTRL
            };
            match event.key {
                Key::Right | Key::End if bare => return self.take(&ghost),
                Key::Right if event.mods == word_mods => return self.take(next_word(&ghost)),
                _ => {}
            }
        }
        self.note_key(event);
        None
    }

    fn choose(&mut self, at: usize) -> Option<Vec<Effect>> {
        let placed = self.list_now();
        if let Some(session) = self.tabs.active_mut() {
            session.suggest.chosen = Some(at);
            if let Some(placed) = placed {
                let first = placed.first.min(at);
                session.suggest.first = first.max((at + 1).saturating_sub(placed.shown));
            }
        }
        self.dirty = true;
        Some(Vec::new())
    }

    /// Types `rest` of the ghost into the shell.
    fn take(&mut self, rest: &str) -> Option<Vec<Effect>> {
        let session = self.tabs.active_mut()?;
        let id = session.id;
        let state = &mut session.suggest;
        state.follow(rest);
        state.unechoed = true;
        session.typed = true;
        self.edit_line(id, 0, rest.chars());
        self.dirty = true;
        Some(Vec::new())
    }

    /// Writes line `at` of the list on the command line. Nothing is run.
    fn put_in(&mut self, at: usize) -> Vec<Effect> {
        let Some(session) = self.tabs.active_mut() else {
            return Vec::new();
        };
        let id = session.id;
        let state = &mut session.suggest;
        let Some(item) = state.answer.items.get(at).cloned() else {
            return Vec::new();
        };
        let kept = state.answered.chars().count().saturating_sub(item.replace);
        let line: String = state.answered.chars().take(kept).collect();
        state.ahead = (!state.moved).then(|| line + &item.insert);
        state.chosen = None;
        state.first = 0;
        state.unechoed = true;
        state.picked = true;
        session.typed = true;
        self.edit_line(id, item.replace, item.insert.chars());
        self.dirty = true;
        Vec::new()
    }

    /// Follows a key that the shell is about to get.
    fn note_key(&mut self, event: &KeyEvent) {
        let Some(session) = self.tabs.active() else {
            return;
        };
        let Some(view) = session.view() else {
            return;
        };
        let does = does(event);
        let state = &session.suggest;
        // Read before the shell can run it.
        let ran = match (&does, &state.line) {
            (Does::Runs, Some(_)) if !state.searching && state.entered.is_none() => {
                if state.moved {
                    view.line_to_run()
                } else {
                    let echoed = state.line.as_ref().filter(|_| !state.unechoed);
                    let ahead = state.ahead.clone();
                    ahead.or_else(|| echoed.map(|line| line.text.clone()))
                }
            }
            _ => None,
        };
        if let (Some(ran), Some(engine)) = (&ran, &state.engine) {
            engine.ran(ran, view.cwd());
        }
        let Some(session) = self.tabs.active_mut() else {
            return;
        };
        let state = &mut session.suggest;
        let at_prompt = state.line.is_some() && state.entered.is_none();
        match does {
            Does::Types(text) => {
                state.muted = false;
                state.follow(text);
            }
            Does::Erases => match &mut state.ahead {
                Some(ahead) if !state.moved => drop(ahead.pop()),
                _ => state.ahead = None,
            },
            Does::Runs | Does::Cancels => {
                let line = state.line.as_ref().filter(|_| at_prompt);
                let entered = line.map(|line| {
                    let text = ran.or_else(|| state.ahead.clone());
                    (line.start, text.unwrap_or_else(|| line.text.clone()))
                });
                state.new_command();
                if entered.is_some() {
                    state.entered = entered;
                }
            }
            Does::Edits => state.ahead = None,
            Does::Searches => {
                state.searching = true;
                state.ahead = None;
                state.forget_answer();
            }
            Does::StopsSearch => state.searching = false,
            Does::Leaves { moves_back } => {
                state.searching = false;
                state.moved |= moves_back;
                state.ahead = None;
                state.hide();
            }
            Does::Completes => {
                state.ahead = None;
                // fish lists its completions below the line, where the list would lie over them.
                if state.fish {
                    state.hide();
                }
            }
            Does::End => {
                if state.line.as_ref().is_some_and(|line| line.cells_after) {
                    state.hide();
                }
                state.moved = false;
            }
            Does::Nothing => return,
        }
        state.unechoed = at_prompt;
        self.dirty = true;
    }

    /// Follows text that is pasted into the view in front.
    pub(super) fn note_paste(&mut self, text: &str) {
        let Some(session) = self.tabs.active_mut() else {
            return;
        };
        let state = &mut session.suggest;
        state.chosen = None;
        if text.contains(['\n', '\r']) {
            state.ahead = None;
            state.hide();
        } else {
            state.muted = false;
            state.follow(text);
        }
        state.unechoed = state.line.is_some();
    }

    /// A mouse event while the list is on screen. `None` when it is for what is under the list.
    pub(super) fn suggest_mouse(&mut self, event: &MouseEvent) -> Option<Vec<Effect>> {
        if self.grab.is_some() || self.drag.is_some() {
            return None;
        }
        let placed = self.list_now()?;
        let layout = self.tabs.panes.layout();
        let front = self.tabs.panes.focused();
        let pane = layout.panes.iter().find(|p| p.view == front)?;
        let pos = CellPos::new(
            event.pos.col.checked_sub(pane.inner.origin.col)?,
            event
                .pos
                .row
                .checked_sub(pane.inner.origin.row + self.top())?,
        );
        let cols = placed.origin.col..placed.origin.col + placed.size.cols;
        let rows = placed.origin.row..placed.origin.row + placed.size.rows;
        if !cols.contains(&pos.col) || !rows.contains(&pos.row) {
            return None;
        }
        let state = &mut self.tabs.active_mut()?.suggest;
        match event.kind {
            MouseKind::Scroll { lines } => {
                let last = state.answer.items.len().saturating_sub(placed.shown);
                let back = isize::try_from(lines).unwrap_or(0);
                state.first = placed.first.saturating_add_signed(-back).min(last);
                if let Some(chosen) = &mut state.chosen {
                    *chosen = (*chosen).clamp(state.first, state.first + placed.shown - 1);
                }
                self.dirty = true;
            }
            MouseKind::Press(MouseButton::Left) => {
                self.swallow = true;
                if state.current()
                    && let Some(at) = placed.item(pos)
                {
                    return Some(self.put_in(at));
                }
            }
            // A right click opens the menu, as anywhere else.
            MouseKind::Press(_) => return None,
            MouseKind::Release(_) | MouseKind::Move { .. } => {}
        }
        Some(Vec::new())
    }

    /// The ghost and the list of the view in front, once both are for its line as it stands.
    #[cfg(all(test, unix))]
    pub(super) fn offered(&self) -> Option<(Option<String>, Vec<String>)> {
        let state = &self.tabs.active()?.suggest;
        let list = self.list_now().map(|_| state.items());
        let labels = list.into_iter().flatten().map(|item| item.label.clone());
        state
            .current()
            .then(|| (self.ghost_now(), labels.collect()))
    }

    /// The view in front has read its history, or is reading it.
    #[cfg(all(test, unix))]
    pub(super) fn has_engine(&self) -> bool {
        self.tabs
            .active()
            .is_some_and(|s| s.suggest.engine.is_some())
    }
}
