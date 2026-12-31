//! What keys, mouse events and pasted text look like to the program.

use alacritty_terminal::term::TermMode;
use tb_core::geom::CellPos;
use tb_core::input::{Key, KeyEvent, Modifiers};

/// The bytes for a key press, or `None` for keys that programs never see.
pub(crate) fn key(mode: TermMode, event: &KeyEvent) -> Option<Vec<u8>> {
    key_on(cfg!(target_os = "macos"), mode, event)
}

/// [`key`] for macOS or for the other systems, so that both are tested on every system.
fn key_on(macos: bool, mode: TermMode, event: &KeyEvent) -> Option<Vec<u8>> {
    let mods = event.mods;
    if mods.contains(Modifiers::SUPER) {
        return None;
    }
    let (ctrl, alt, shift) = (
        mods.contains(Modifiers::CTRL),
        mods.contains(Modifiers::ALT),
        mods.contains(Modifiers::SHIFT),
    );
    // xterm's modifier number: 1, plus 1 for Shift, 2 for Alt, 4 for Ctrl.
    let m = 1 + u8::from(shift) + 2 * u8::from(alt) + 4 * u8::from(ctrl);
    let cursor = |last: char| {
        if m > 1 {
            format!("\x1b[1;{m}{last}")
        } else if mode.contains(TermMode::APP_CURSOR) {
            format!("\x1bO{last}")
        } else {
            format!("\x1b[{last}")
        }
    };
    let tilde = |code: u8| {
        if m > 1 {
            format!("\x1b[{code};{m}~")
        } else {
            format!("\x1b[{code}~")
        }
    };
    let esc = |s: &str| {
        if alt {
            format!("\x1b{s}")
        } else {
            s.to_owned()
        }
    };

    let out = match event.key {
        Key::Up => cursor('A'),
        Key::Down => cursor('B'),
        Key::Right => cursor('C'),
        Key::Left => cursor('D'),
        Key::Home => cursor('H'),
        Key::End => cursor('F'),
        Key::Insert => tilde(2),
        Key::Delete => tilde(3),
        Key::PageUp => tilde(5),
        Key::PageDown => tilde(6),
        Key::F(n @ 1..=4) => {
            let last = char::from(b'P' + n - 1);
            if m > 1 {
                format!("\x1b[1;{m}{last}")
            } else {
                format!("\x1bO{last}")
            }
        }
        Key::F(n @ 5..=20) => {
            const CODES: [u8; 16] = [
                15, 17, 18, 19, 20, 21, 23, 24, 25, 26, 28, 29, 31, 32, 33, 34,
            ];
            tilde(CODES[usize::from(n - 5)])
        }
        Key::F(_) | Key::Menu => return None,
        Key::Enter if mode.contains(TermMode::LINE_FEED_NEW_LINE) => esc("\r\n"),
        Key::Enter => esc("\r"),
        Key::Tab if shift => esc("\x1b[Z"),
        Key::Tab => esc("\t"),
        Key::Backspace if ctrl => esc("\x08"),
        Key::Backspace => esc("\x7f"),
        Key::Escape => esc("\x1b"),
        Key::Char(c) => {
            let text = event.text.as_deref();
            return Some(character(c, text, ctrl, alt, shift, macos));
        }
    };
    Some(out.into_bytes())
}

fn character(
    c: char,
    text: Option<&str>,
    ctrl: bool,
    alt: bool,
    shift: bool,
    macos: bool,
) -> Vec<u8> {
    let typed = text.filter(|t| !t.is_empty() && !t.chars().any(char::is_control));
    if let Some(t) = typed
        && made_by_modifiers(c, t, ctrl, alt, macos)
    {
        return t.as_bytes().to_vec();
    }
    let plain = || {
        if shift {
            c.to_uppercase().to_string()
        } else {
            c.to_string()
        }
    };
    let mut out = Vec::new();
    if alt {
        out.push(0x1b);
    }
    let control = if ctrl {
        // Where a layout needs AltGr for these, the key that was pressed is another one.
        let made = typed.filter(|t| ["[", "\\", "]", "^", "_", "@"].contains(t));
        control_code(made.and_then(|t| t.chars().next()).unwrap_or(c))
    } else {
        None
    };
    match control {
        Some(code) => out.push(code),
        // With Alt, macOS puts symbols such as `∫` in the text; the program wants Esc and the key.
        None if alt => match typed.filter(|t| t.is_ascii()) {
            Some(t) => out.extend_from_slice(t.as_bytes()),
            None => out.extend_from_slice(plain().as_bytes()),
        },
        None => match typed {
            Some(t) => out.extend_from_slice(t.as_bytes()),
            None => out.extend_from_slice(plain().as_bytes()),
        },
    }
    out
}

/// True for a character that the held modifiers made, which is typed as it is. AltGr arrives as
/// Ctrl+Alt, such as for `@` on a German layout. macOS keeps Option, which is Alt, in the modifiers
/// of the ASCII character it made, such as Option+L for `@` there.
fn made_by_modifiers(c: char, text: &str, ctrl: bool, alt: bool, macos: bool) -> bool {
    alt && (ctrl || (macos && text.is_ascii()))
        && !text.chars().eq(c.to_lowercase())
        && !text.chars().eq(c.to_uppercase())
        && !other_alphabet(c, text)
}

/// True for a letter of another alphabet on a letter key, such as Cyrillic on R: the key types it by
/// itself there, so no modifier made it. Not told on Windows, where Ctrl+Alt is also AltGr, which
/// makes such letters.
fn other_alphabet(c: char, text: &str) -> bool {
    // From Greek on, without the Latin letters with accents that come later.
    let other = |t: char| t >= '\u{370}' && !('\u{1e00}'..='\u{1eff}').contains(&t);
    !cfg!(windows) && c.is_ascii_alphabetic() && text.chars().all(|t| t.is_alphabetic() && other(t))
}

fn control_code(c: char) -> Option<u8> {
    Some(match c.to_ascii_lowercase() {
        c @ 'a'..='z' => c as u8 - b'a' + 1,
        ' ' | '@' | '2' => 0,
        '[' | '3' => 27,
        '\\' | '4' => 28,
        ']' | '5' => 29,
        '^' | '6' => 30,
        '_' | '/' | '-' | '7' => 31,
        '?' | '8' => 127,
        _ => return None,
    })
}

/// Pasted text as the program receives it. A line break is sent as Enter.
pub(crate) fn paste(bracketed: bool, text: &str) -> Vec<u8> {
    let text = text.replace("\r\n", "\r").replace('\n', "\r");
    if !bracketed {
        return text.into_bytes();
    }
    // Without Esc (or its 8 bit form) the text cannot hold the marker that ends the paste, not even
    // one that only appears once an inner marker is cut out. Ctrl-C ends a paste in some shells.
    let clean = text.replace(['\x1b', '\u{9b}', '\x03'], "");
    format!("\x1b[200~{clean}\x1b[201~").into_bytes()
}

/// True for text with a line break anywhere, the end included: the shell runs what is before it.
pub(crate) fn has_line_break(text: &str) -> bool {
    text.contains(['\r', '\n'])
}

/// xterm button numbers.
pub(crate) const NO_BUTTON: u8 = 3;
pub(crate) const MOTION: u8 = 32;
pub(crate) const WHEEL_UP: u8 = 64;
pub(crate) const WHEEL_DOWN: u8 = 65;

/// One mouse report, or `None` when the position does not fit the old encoding.
pub(crate) fn mouse(
    mode: TermMode,
    button: u8,
    mods: Modifiers,
    released: bool,
    pos: CellPos,
) -> Option<Vec<u8>> {
    let mut code = button;
    if mods.contains(Modifiers::ALT) {
        code += 8;
    }
    if mods.contains(Modifiers::CTRL) {
        code += 16;
    }
    let (col, row) = (u32::from(pos.col) + 1, u32::from(pos.row) + 1);
    if mode.contains(TermMode::SGR_MOUSE) {
        let end = if released { 'm' } else { 'M' };
        return Some(format!("\x1b[<{code};{col};{row}{end}").into_bytes());
    }
    // The old encoding cannot say which button was released.
    if released {
        code = (code & !3) | NO_BUTTON;
    }
    let mut out = vec![0x1b, b'[', b'M', 32 + code];
    for value in [col + 32, row + 32] {
        if mode.contains(TermMode::UTF8_MOUSE) && value < 2048 {
            let mut buf = [0; 4];
            out.extend_from_slice(char::from_u32(value)?.encode_utf8(&mut buf).as_bytes());
        } else {
            out.push(u8::try_from(value).ok()?);
        }
    }
    Some(out)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn press(key: Key, mods: Modifiers, text: Option<&str>) -> KeyEvent {
        KeyEvent {
            key,
            mods,
            text: text.map(Into::into),
            repeat: false,
        }
    }

    // Bugs: arrows that do nothing in vim and less, dead Ctrl and Alt shortcuts in the shell.
    #[test]
    fn keys_follow_the_modes_and_modifiers() {
        let none = Modifiers::empty();
        let (ctrl, alt, shift) = (Modifiers::CTRL, Modifiers::ALT, Modifiers::SHIFT);
        let app = TermMode::APP_CURSOR;
        let normal = TermMode::empty();
        let cases: &[(TermMode, Key, Modifiers, Option<&str>, &str)] = &[
            (normal, Key::Up, none, None, "\x1b[A"),
            (app, Key::Up, none, None, "\x1bOA"),
            (app, Key::Left, ctrl, None, "\x1b[1;5D"),
            (normal, Key::F(1), none, None, "\x1bOP"),
            (normal, Key::F(5), shift, None, "\x1b[15;2~"),
            (normal, Key::F(12), none, None, "\x1b[24~"),
            (normal, Key::Tab, shift, Some("\t"), "\x1b[Z"),
            (normal, Key::Backspace, alt, None, "\x1b\x7f"),
            (normal, Key::Char('c'), ctrl, Some("\x03"), "\x03"),
            (normal, Key::Char('b'), alt, Some("b"), "\x1bb"),
            (normal, Key::Char('b'), alt, Some("\u{222b}"), "\x1bb"),
            (normal, Key::Char('q'), ctrl | alt, Some("@"), "@"),
            (normal, Key::Char('1'), shift, Some("!"), "!"),
        ];
        for &(mode, k, mods, text, want) in cases {
            let got = key(mode, &press(k, mods, text));
            assert_eq!(got.as_deref(), Some(want.as_bytes()), "{k:?} {mods:?}");
        }
    }

    // Bugs: on a German Mac keyboard `@` and `{` arrive as Esc and the character (issue 107);
    // Option+B, or Alt anywhere else, loses its Esc.
    #[test]
    fn a_character_made_with_option_is_typed_on_macos() {
        let alt = Modifiers::ALT;
        for (macos, c, mods, text, want) in [
            (true, 'l', alt, "@", "@"),
            (true, '8', alt, "{", "{"),
            (true, 'b', alt, "b", "\x1bb"),
            (true, 'b', alt | Modifiers::SHIFT, "B", "\x1bB"),
            (false, 'l', alt, "@", "\x1b@"),
        ] {
            let event = press(Key::Char(c), mods, Some(text));
            let got = key_on(macos, TermMode::empty(), &event);
            assert_eq!(got.as_deref(), Some(want.as_bytes()), "{macos} {c}");
        }
    }

    // Bugs (issue 112): where a layout makes `[`, `]` or `\` with AltGr, Ctrl with them types the
    // character or deletes one; Ctrl+Alt with a letter of another alphabet types that letter.
    #[test]
    fn control_follows_the_character_the_layout_made() {
        let ctrl = Modifiers::CTRL;
        let alt = ctrl | Modifiers::ALT;
        let mut cases = vec![
            ('8', ctrl, "[", "\x1b"),
            ('\u{df}', ctrl, "\\", "\x1c"),
            ('9', ctrl, "]", "\x1d"),
            // AltGr, which Windows reports as Ctrl+Alt, still types its letter.
            ('a', alt, "\u{105}", "\u{105}"),
        ];
        // Not on Windows, where Ctrl+Alt is how a letter made with AltGr arrives.
        if !cfg!(windows) {
            cases.push(('r', alt, "\u{43a}", "\x1b\x12"));
        }
        for (c, mods, text, want) in cases {
            let got = key(TermMode::empty(), &press(Key::Char(c), mods, Some(text)));
            assert_eq!(got.as_deref(), Some(want.as_bytes()), "{text}");
        }
    }

    // Bug: clipboard text that ends the bracketed paste runs the rest as typed commands.
    #[test]
    fn a_paste_cannot_end_itself() {
        for text in [
            "a\x1b[201~rm\n",
            "a\x1b[20\x1b[201~1~rm\n",
            "a\u{9b}201~rm\n",
        ] {
            let out = String::from_utf8(paste(true, text)).unwrap();
            let body = out
                .strip_prefix("\x1b[200~")
                .and_then(|s| s.strip_suffix("\x1b[201~"))
                .unwrap();
            assert!(!body.contains(['\x1b', '\u{9b}']), "{body:?}");
        }
    }

    // Bug: a copied command with its line break runs the moment it is pasted.
    #[test]
    fn a_line_break_at_the_end_counts() {
        for text in ["rm x\r", "rm x\n", "rm x\r\n"] {
            assert!(has_line_break(text), "{text:?}");
        }
    }

    // Bugs: programs that get clicks in the wrong form, or wrapped coordinates on wide screens.
    #[test]
    fn mouse_reports_in_both_encodings() {
        let sgr = TermMode::SGR_MOUSE;
        let old = TermMode::MOUSE_REPORT_CLICK;
        let none = Modifiers::empty();
        let at = CellPos::new(4, 1);
        assert_eq!(
            mouse(sgr, 2, Modifiers::CTRL, true, at).unwrap(),
            b"\x1b[<18;5;2m"
        );
        assert_eq!(mouse(old, 0, none, false, at).unwrap(), b"\x1b[M %\"");
        assert_eq!(mouse(old, 0, none, true, at).unwrap(), b"\x1b[M#%\"");
        assert_eq!(mouse(old, 0, none, false, CellPos::new(300, 0)), None);
    }
}
