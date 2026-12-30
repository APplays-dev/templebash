//! The history files of the four shells. Entries that take more than one
//! line, or are not UTF-8, are left out.

use std::str;

use crate::HistoryKind;

pub(super) struct Used {
    pub line: String,
    /// Seconds since 1970.
    pub time: Option<u64>,
}

/// `cut` says the start of the file is missing, so the first line may be a
/// piece of one.
pub(super) fn parse(kind: HistoryKind, bytes: &[u8], cut: bool) -> Vec<Used> {
    let mut found = Vec::new();
    match kind {
        HistoryKind::Bash => bash(bytes, cut, &mut found),
        HistoryKind::Zsh => zsh(bytes, cut, &mut found),
        HistoryKind::Fish => fish(bytes, cut, &mut found),
        HistoryKind::PowerShell => powershell(bytes, cut, &mut found),
        HistoryKind::None => {}
    }
    found
}

fn lines(bytes: &[u8]) -> impl Iterator<Item = &[u8]> {
    bytes
        .strip_suffix(b"\n")
        .unwrap_or(bytes)
        .split(|&b| b == b'\n')
        .map(|line| line.strip_suffix(b"\r").unwrap_or(line))
}

/// Drops the cut line, and the lines that continue it.
fn after_cut(mut bytes: &[u8], continued_by: Option<u8>) -> &[u8] {
    while let Some(end) = bytes.iter().position(|&b| b == b'\n') {
        let dropped = &bytes[..end];
        let dropped = dropped.strip_suffix(b"\r").unwrap_or(dropped);
        bytes = &bytes[end + 1..];
        if continued_by.is_none() || dropped.last().copied() != continued_by {
            return bytes;
        }
    }
    &[]
}

fn number(digits: &[u8]) -> Option<u64> {
    str::from_utf8(digits).ok()?.parse().ok()
}

fn push(found: &mut Vec<Used>, line: &[u8], time: Option<u64>) {
    if let Ok(line) = str::from_utf8(line) {
        found.push(Used {
            line: line.to_owned(),
            time,
        });
    }
}

fn bash_stamp(line: &[u8]) -> Option<u64> {
    let digits = line.strip_prefix(b"#")?;
    (digits.len() >= 9 && digits.iter().all(u8::is_ascii_digit))
        .then(|| number(digits))
        .flatten()
}

/// A file that starts with a timestamp keeps the lines of one command together
/// between two of them.
fn bash(mut bytes: &[u8], cut: bool, found: &mut Vec<Used>) {
    if cut {
        bytes = after_cut(bytes, None);
        let mut at = 0;
        for line in bytes.split_inclusive(|&b| b == b'\n').take(64) {
            if bash_stamp(line.trim_ascii_end()).is_some() {
                bytes = &bytes[at..];
                break;
            }
            at += line.len();
        }
    }
    let grouped = lines(bytes).next().and_then(bash_stamp).is_some();
    let mut time = None;
    let mut group = Vec::new();
    for line in lines(bytes) {
        if let Some(stamp) = bash_stamp(line) {
            if let [only] = group[..] {
                push(found, only, time);
            }
            group.clear();
            time = Some(stamp);
        } else if grouped {
            group.push(line);
        } else {
            push(found, line, time.take());
        }
    }
    if let [only] = group[..] {
        push(found, only, time);
    }
}

/// zsh writes some bytes as `0x83` followed by the byte with bit 5 flipped.
fn unmetafy(bytes: &[u8]) -> Vec<u8> {
    let mut plain = Vec::with_capacity(bytes.len());
    let mut rest = bytes.iter();
    while let Some(&byte) = rest.next() {
        if byte == 0x83 {
            plain.extend(rest.next().map(|&next| next ^ 0x20));
        } else {
            plain.push(byte);
        }
    }
    plain
}

/// `: <time>:<duration>;<command>`
fn zsh_extended(line: &[u8]) -> Option<(u64, &[u8])> {
    let rest = line.strip_prefix(b": ")?;
    let semicolon = rest.iter().position(|&b| b == b';')?;
    let (stamp, command) = (&rest[..semicolon], &rest[semicolon + 1..]);
    let colon = stamp.iter().position(|&b| b == b':')?;
    Some((number(&stamp[..colon])?, command))
}

fn zsh(mut bytes: &[u8], cut: bool, found: &mut Vec<Used>) {
    if cut {
        bytes = after_cut(bytes, Some(b'\\'));
    }
    let plain = unmetafy(bytes);
    let mut continued = false;
    for line in lines(&plain) {
        let continues = line.ends_with(b"\\");
        if !continued && !continues {
            match zsh_extended(line) {
                Some((time, command)) => push(found, command, Some(time)),
                None => push(found, line, None),
            }
        }
        continued = continues;
    }
}

fn fish_command(escaped: &[u8]) -> Option<String> {
    let mut chars = str::from_utf8(escaped).ok()?.chars();
    let mut command = String::new();
    while let Some(c) = chars.next() {
        if c != '\\' {
            command.push(c);
            continue;
        }
        match chars.next() {
            Some('n') => return None,
            Some('\\') | None => command.push('\\'),
            Some(other) => command.extend(['\\', other]),
        }
    }
    Some(command)
}

fn fish(mut bytes: &[u8], cut: bool, found: &mut Vec<Used>) {
    if cut {
        bytes = after_cut(bytes, None);
    }
    let mut pending: Option<Used> = None;
    for line in lines(bytes) {
        if let Some(command) = line.strip_prefix(b"- cmd: ") {
            found.extend(pending.take());
            pending = fish_command(command).map(|line| Used { line, time: None });
        } else if let Some(when) = line.strip_prefix(b"  when: ")
            && let Some(used) = &mut pending
        {
            used.time = number(when);
        }
    }
    found.extend(pending);
}

/// PSReadLine ends every line of a command but the last with a backtick.
fn powershell(mut bytes: &[u8], cut: bool, found: &mut Vec<Used>) {
    bytes = if cut {
        after_cut(bytes, Some(b'`'))
    } else {
        bytes.strip_prefix(b"\xef\xbb\xbf").unwrap_or(bytes)
    };
    let mut continued = false;
    for line in lines(bytes) {
        let continues = line.ends_with(b"`");
        if !continued && !continues {
            push(found, line, None);
        }
        continued = continues;
    }
}
