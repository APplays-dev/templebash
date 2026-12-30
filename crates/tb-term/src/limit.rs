//! The grid has no limit on the combining marks of a cell, so one is set where they arrive, before
//! the cell can scroll into the history.

use alacritty_terminal::event::EventListener;
use alacritty_terminal::index::Column;
use alacritty_terminal::term::cell::{Cell, Flags};
use alacritty_terminal::term::{Term, TermMode};
use alacritty_terminal::vte::ansi::{
    self, Attr, CharsetIndex, CursorShape, CursorStyle, Handler, Hyperlink, KeyboardModes,
    KeyboardModesApplyBehavior, PrivateMode, Rgb, StandardCharset,
};

/// The most combining marks that one cell keeps.
const MARKS_MAX: usize = 16;

/// What of the primary screen has been cleared.
#[derive(Debug, Default, Clone, Copy)]
pub(crate) struct Cleared {
    pub(crate) screen: bool,
    pub(crate) history: bool,
}

/// What the parsers draw through: the grid, with that limit.
pub(crate) struct Limited<'a, T> {
    term: &'a mut Term<T>,
    /// Through this.
    pub(crate) cleared: Cleared,
    /// The cursor was last sent to the top left corner by its address, as `clear` does.
    homed: bool,
}

impl<'a, T> Limited<'a, T> {
    pub(crate) fn new(term: &'a mut Term<T>) -> Self {
        Self {
            term,
            cleared: Cleared::default(),
            homed: false,
        }
    }
}

impl<T: EventListener> Limited<'_, T> {
    /// Cuts down the cell that a combining mark has just gone to.
    // Kept out of `input`, which plain output goes through.
    #[inline(never)]
    fn trim(&mut self) {
        let cursor = &self.term.grid().cursor;
        let (line, mut column) = (cursor.point.line, cursor.point.column);
        if !cursor.input_needs_wrap {
            column = Column(column.0.saturating_sub(1));
        }
        let grid = self.term.grid_mut();
        if grid[line][column].flags.contains(Flags::WIDE_CHAR_SPACER) {
            column = Column(column.0.saturating_sub(1));
        }
        let cell = &mut grid[line][column];
        let Some(marks) = cell.zerowidth().filter(|m| m.len() > MARKS_MAX) else {
            return;
        };
        let mut trimmed = Cell::default();
        for &mark in &marks[..MARKS_MAX] {
            trimmed.push_zerowidth(mark);
        }
        trimmed.c = cell.c;
        trimmed.fg = cell.fg;
        trimmed.bg = cell.bg;
        trimmed.flags = cell.flags;
        trimmed.set_underline_color(cell.underline_color());
        trimmed.set_hyperlink(cell.hyperlink());
        *cell = trimmed;
    }
}

/// Hands each call on to the grid.
macro_rules! forward {
    ($($name:ident($($arg:ident: $type:ty),*);)*) => {$(
        #[inline]
        fn $name(&mut self, $($arg: $type),*) {
            self.term.$name($($arg),*);
        }
    )*};
}

impl<T: EventListener> Handler for Limited<'_, T> {
    #[inline(always)]
    fn input(&mut self, c: char) {
        self.term.input(c);
        // Combining marks are never ASCII.
        if !c.is_ascii() {
            self.trim();
        }
    }

    fn goto(&mut self, line: i32, col: usize) {
        self.term.goto(line, col);
        self.homed = line == 0 && col == 0;
    }

    fn clear_screen(&mut self, mode: ansi::ClearMode) {
        let primary = !self.term.mode().contains(TermMode::ALT_SCREEN);
        // Erasing from there to the end clears all of it, as some `clear`s do. A line editor
        // erases from where it is, without an address first.
        let cursor = self.term.grid().cursor.point;
        let from_home = matches!(mode, ansi::ClearMode::Below)
            && self.homed
            && cursor.line.0 == 0
            && cursor.column.0 == 0;
        let screen = primary && (matches!(mode, ansi::ClearMode::All) || from_home);
        let history = primary && matches!(mode, ansi::ClearMode::Saved);
        self.term.clear_screen(mode);
        self.cleared.screen |= screen;
        self.cleared.history |= history;
        // Some `clear`s erase the scrollback first, and the screen then goes into it.
        if screen && self.cleared.history {
            self.term.clear_screen(ansi::ClearMode::Saved);
        }
    }

    // Every other method that `Term` has. A new version of it may have more, which would then do
    // nothing here until they are listed.
    forward! {
        decaln();
        goto_line(line: i32);
        goto_col(col: usize);
        insert_blank(count: usize);
        move_up(lines: usize);
        move_down(lines: usize);
        move_forward(cols: usize);
        move_backward(cols: usize);
        identify_terminal(intermediate: Option<char>);
        report_keyboard_mode();
        push_keyboard_mode(mode: KeyboardModes);
        pop_keyboard_modes(to_pop: u16);
        set_keyboard_mode(mode: KeyboardModes, apply: KeyboardModesApplyBehavior);
        device_status(arg: usize);
        move_down_and_cr(lines: usize);
        move_up_and_cr(lines: usize);
        put_tab(count: u16);
        backspace();
        carriage_return();
        linefeed();
        bell();
        substitute();
        newline();
        set_horizontal_tabstop();
        scroll_up(lines: usize);
        scroll_down(lines: usize);
        insert_blank_lines(lines: usize);
        delete_lines(lines: usize);
        erase_chars(count: usize);
        delete_chars(count: usize);
        move_backward_tabs(count: u16);
        move_forward_tabs(count: u16);
        save_cursor_position();
        restore_cursor_position();
        clear_line(mode: ansi::LineClearMode);
        set_color(index: usize, color: Rgb);
        dynamic_color_sequence(prefix: String, index: usize, terminator: &str);
        reset_color(index: usize);
        clipboard_store(clipboard: u8, base64: &[u8]);
        clipboard_load(clipboard: u8, terminator: &str);
        clear_tabs(mode: ansi::TabulationClearMode);
        reset_state();
        reverse_index();
        set_hyperlink(hyperlink: Option<Hyperlink>);
        terminal_attribute(attr: Attr);
        set_private_mode(mode: PrivateMode);
        unset_private_mode(mode: PrivateMode);
        report_private_mode(mode: PrivateMode);
        set_mode(mode: ansi::Mode);
        unset_mode(mode: ansi::Mode);
        report_mode(mode: ansi::Mode);
        set_scrolling_region(top: usize, bottom: Option<usize>);
        set_keypad_application_mode();
        unset_keypad_application_mode();
        configure_charset(index: CharsetIndex, charset: StandardCharset);
        set_active_charset(index: CharsetIndex);
        set_cursor_style(style: Option<CursorStyle>);
        set_cursor_shape(shape: CursorShape);
        set_title(title: Option<String>);
        push_title();
        pop_title();
        text_area_size_pixels();
        text_area_size_chars();
    }
}
