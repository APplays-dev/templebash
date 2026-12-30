//! Writing a name so that the shell reads it back as it is.

use crate::tokens::Dialect;

fn safe(value: &str, dialect: Dialect) -> bool {
    let marks = match dialect {
        Dialect::Posix | Dialect::Fish => "_-./+:@%=,",
        Dialect::PowerShell => "_-./+:%=\\",
        Dialect::Cmd => "_-./+:@\\",
    };
    !value.starts_with(['=', '~'])
        && value
            .chars()
            .all(|c| c.is_alphanumeric() || marks.contains(c))
}

fn prefixed(value: &str, special: impl Fn(char) -> bool, prefix: char) -> String {
    let mut escaped = String::with_capacity(value.len());
    for c in value.chars() {
        if special(c) {
            escaped.push(prefix);
        }
        escaped.push(c);
    }
    escaped
}

/// `value` as one word, keeping the quote the user opened where that is safe.
/// `None` when the shell cannot be given this name.
pub(crate) fn quote(value: &str, dialect: Dialect, opened: Option<char>) -> Option<String> {
    if opened.is_none() && safe(value, dialect) {
        return Some(value.to_owned());
    }
    let double = opened == Some('"');
    Some(match dialect {
        // bash expands `!` between double quotes.
        Dialect::Posix if double && !value.contains('!') => {
            let special = |c| matches!(c, '"' | '\\' | '$' | '`');
            format!("\"{}\"", prefixed(value, special, '\\'))
        }
        Dialect::Posix => format!("'{}'", value.replace('\'', "'\\''")),
        Dialect::Fish if double => {
            let special = |c| matches!(c, '"' | '\\' | '$');
            format!("\"{}\"", prefixed(value, special, '\\'))
        }
        Dialect::Fish => {
            let special = |c| matches!(c, '\'' | '\\');
            format!("'{}'", prefixed(value, special, '\\'))
        }
        // Each kind of single quote is written twice to stand for itself.
        Dialect::PowerShell => {
            let mut inside = String::new();
            for c in value.chars() {
                inside.push(c);
                if matches!(c, '\'' | '‘' | '’' | '‚' | '‛') {
                    inside.push(c);
                }
            }
            format!("'{inside}'")
        }
        Dialect::Cmd if value.contains('"') => return None,
        Dialect::Cmd => format!("\"{value}\""),
    })
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::tokens::context;

    const NAMES: [&str; 8] = [
        "a b",
        "it's",
        "say \"hi\"",
        "$(rm -rf x)",
        "a`b`;c|d&e",
        "back\\slash",
        "~x",
        "wow!",
    ];

    #[test]
    fn every_shell_reads_a_quoted_name_back() {
        for dialect in [Dialect::Posix, Dialect::Fish, Dialect::PowerShell] {
            for opened in [None, Some('"'), Some('\'')] {
                for name in NAMES {
                    let written = quote(name, dialect, opened).unwrap();
                    let line = format!("cat {written}");
                    let read = context(&line, dialect);
                    assert_eq!(read.word.value, name, "{dialect:?} {written}");
                    assert_eq!(read.before, ["cat"], "{dialect:?} {written}");
                }
            }
        }
    }

    #[test]
    fn plain_names_stay_bare_and_the_users_quote_is_kept() {
        let posix = |value, opened| quote(value, Dialect::Posix, opened).unwrap();
        assert_eq!(posix("src/main.rs", None), "src/main.rs");
        assert_eq!(posix("My Dir/", None), "'My Dir/'");
        assert_eq!(posix("My Dir/", Some('"')), "\"My Dir/\"");
        assert_eq!(posix("it's $5", None), "'it'\\''s $5'");
        assert_eq!(
            quote("a’;calc", Dialect::PowerShell, None).unwrap(),
            "'a’’;calc'"
        );
        assert_eq!(quote("a b", Dialect::Cmd, None).unwrap(), "\"a b\"");
    }
}
