//! A value from a command of the user (BH-start-39): the first line it prints, as plain text.

// Not on the start screen yet.
#![allow(dead_code)]

use std::str::Chars;

use crate::chrome::drawable;

/// The first line of `output` without what is not text (BR-start-41). `None` when nothing is left.
fn plain_first_line(output: &[u8]) -> Option<String> {
    let line = output.split(|&b| b == b'\n' || b == b'\r').next()?;
    let line = String::from_utf8_lossy(line);
    let mut chars = line.chars();
    let mut text = String::new();
    while let Some(c) = chars.next() {
        match c {
            '\x1b' => skip_escape(&mut chars),
            // The one-character forms of `ESC [` and of the sequences that carry a string.
            '\u{9b}' => skip_control(&mut chars),
            '\u{90}' | '\u{98}' | '\u{9d}' | '\u{9e}' | '\u{9f}' => skip_string(&mut chars),
            '\t' => text.push(' '),
            // The last two turn the direction and mark the byte order, and cannot be seen.
            c if drawable(c) && !matches!(c, '\u{61c}' | '\u{feff}') => text.push(c),
            _ => {}
        }
    }
    let text = text.trim();
    (!text.is_empty()).then(|| text.to_owned())
}

/// Takes what follows an escape character.
fn skip_escape(chars: &mut Chars) {
    match chars.next() {
        Some('[') => skip_control(chars),
        Some(']' | 'P' | 'X' | '^' | '_') => skip_string(chars),
        // Such as `ESC ( B`: more of these, then the last character.
        Some(' '..='/') => {
            chars.find(|c| !matches!(c, ' '..='/'));
        }
        _ => {}
    }
}

/// Parameters up to the letter or sign that ends them.
fn skip_control(chars: &mut Chars) {
    chars.find(|c| matches!(c, '@'..='~'));
}

/// A string, such as a window title, up to the bell or `ESC \` that ends it.
fn skip_string(chars: &mut Chars) {
    if chars.find(|c| matches!(c, '\x07' | '\u{9c}' | '\x1b')) == Some('\x1b') {
        chars.next();
    }
}

#[cfg(test)]
#[path = "command_tests.rs"]
mod tests;
