//! A settings file read as TOML, and why one does not read: the line, the
//! column, the key where it is known, and what is wrong with it, in words
//! that hold nothing of the file's own but its keys. A line of a settings
//! file can hold a credential, and the words of a refusal go to a terminal,
//! a log and telemetry
//! (`no-tool-repeats-a-secret-or-a-private-name@05fee066a88b`). Every
//! settings file whose reading is told is read here, since the parser's own
//! error shows the line it stopped at.

use std::ops::Range;

use serde::de::DeserializeOwned;
use toml::de::{DeTable, DeValue};

/// Why a settings file does not read.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Unread {
    /// The line and the column, each counted from one, where the parser
    /// says one.
    pub at: Option<(usize, usize)>,
    /// The key it is of, under its table, where one is known.
    pub key: Option<String>,
    /// What is wrong, with no value of the file.
    pub what: String,
}

impl std::fmt::Display for Unread {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        if let Some((line, column)) = self.at {
            write!(f, "line {line}, column {column}: ")?;
        }
        if let Some(key) = &self.key {
            write!(f, "{key}: ")?;
        }
        f.write_str(&self.what)
    }
}

impl std::error::Error for Unread {}

/// `text`, a settings file's, read as a `T`.
pub fn from_toml<T: DeserializeOwned>(text: &str) -> Result<T, Unread> {
    toml::from_str(text).map_err(|e| {
        let (parsed, faults) = DeTable::parse_recoverable(text);
        let mut entries = Vec::new();
        gather(parsed.get_ref(), &mut Vec::new(), &mut entries);
        let span = e.span();
        // A text that is no TOML is told in the parser's own words, each
        // fixed; a value that a form refuses in the form's, which quote it.
        let (key, what) = match faults.is_empty() {
            false => (
                span.as_ref()
                    .and_then(|s| assigned(text, &entries, s.start)),
                e.message().trim().to_string(),
            ),
            true => (
                span.as_ref().and_then(|s| spanning(&entries, s)),
                unquoted(e.message()),
            ),
        };
        Unread {
            at: span.map(|s| position(text, s.start)),
            key,
            what,
        }
    })
}

/// One step of the way to an entry: a key, or a place in a list.
#[derive(Clone)]
enum Step {
    Key(String),
    Place(usize),
}

/// A key's entry in the file, or a table's in a list.
struct Entry {
    path: Vec<Step>,
    /// Where its key is written; none for a table in a list.
    key: Option<Range<usize>>,
    value: Range<usize>,
    is_table: bool,
}

/// Every entry of `table`, which is at `path`, each table before what it
/// holds.
fn gather(table: &DeTable<'_>, path: &mut Vec<Step>, entries: &mut Vec<Entry>) {
    for (key, value) in table.iter() {
        path.push(Step::Key(key.get_ref().to_string()));
        gather_value(Some(key.span()), value, path, entries);
        path.pop();
    }
}

fn gather_value(
    key: Option<Range<usize>>,
    value: &toml::Spanned<DeValue<'_>>,
    path: &mut Vec<Step>,
    entries: &mut Vec<Entry>,
) {
    let held = value.get_ref();
    entries.push(Entry {
        path: path.clone(),
        key,
        value: value.span(),
        is_table: matches!(held, DeValue::Table(_)),
    });
    match held {
        DeValue::Table(table) => gather(table, path, entries),
        DeValue::Array(list) => {
            for (i, value) in list.iter().enumerate() {
                path.push(Step::Place(i));
                gather_value(None, value, path, entries);
                path.pop();
            }
        }
        _ => {}
    }
}

/// The entry whose key or value is written at `span`, which a form refused:
/// the innermost, where a table's header stands for more than one.
fn spanning(entries: &[Entry], span: &Range<usize>) -> Option<String> {
    let at = |e: &&Entry| e.key.as_ref() == Some(span) || e.value == *span;
    entries.iter().rev().find(at).and_then(named)
}

/// The key whose value byte `at`, where the parser stopped, is in or right
/// after. A line that is no `key = value` gives none: what stands there may
/// be a value alone, pasted or carried over from the line before, and a
/// value in base64 can end with a `=` of its own.
fn assigned(text: &str, entries: &[Entry], at: usize) -> Option<String> {
    let before = |e: &&Entry| e.key.as_ref().is_some_and(|k| k.start <= at);
    let last = entries
        .iter()
        .filter(before)
        .max_by_key(|e| e.key.as_ref().map(|k| k.start))?;
    let key = last.key.as_ref()?;
    let between = text.get(key.end..last.value.start)?;
    let value = text.get(last.value.clone())?;
    if between.trim() != "=" || value.is_empty() {
        return None;
    }
    let past = text.get(last.value.end..at).unwrap_or_default();
    (!past.contains('\n')).then(|| named(last)).flatten()
}

/// The entry as sluice's own words name one: `max`, `[runs] max`, `the
/// second [[caches]] env NAME`.
fn named(entry: &Entry) -> Option<String> {
    let mut path = entry.path.iter();
    let Step::Key(first) = path.next()? else {
        return None;
    };
    let mut said = match entry.path.get(1) {
        Some(Step::Place(i)) => format!("the {} [[{first}]]", ordinal(i + 1)),
        None if !entry.is_table => first.clone(),
        _ => format!("[{first}]"),
    };
    for step in path {
        if let Step::Key(key) = step {
            said.push(' ');
            said.push_str(key);
        }
    }
    Some(said)
}

/// What a form says of a value it refuses, `message`, without the value: the
/// value's kind and what was expected. Words of another shape are not
/// passed on, since they may quote it.
fn unquoted(message: &str) -> String {
    /// The kinds a form names a value by, before it quotes it.
    const KINDS: [&str; 8] = [
        "string",
        "integer",
        "floating point",
        "boolean",
        "character",
        "sequence",
        "map",
        "byte array",
    ];
    // Each names keys alone, or nothing of the file.
    const WHOLE: [&str; 6] = [
        "unknown field ",
        "missing field ",
        "duplicate field ",
        "invalid length ",
        "integer number overflowed",
        "floating-point number overflowed",
    ];
    let message = message.trim();
    if WHOLE.iter().any(|w| message.starts_with(w)) {
        return message.to_string();
    }
    // The last, since the value before it can hold the same words.
    let expected = message.rsplit_once(", expected ").map(|(_, e)| e);
    let refused = ["invalid type: ", "invalid value: "]
        .iter()
        .find_map(|w| message.strip_prefix(w).map(|rest| (*w, rest)));
    match (refused, expected) {
        (Some((w, rest)), Some(expected)) => {
            let kind = KINDS.iter().find(|k| rest.starts_with(*k));
            format!("{w}{}, expected {expected}", kind.unwrap_or(&"a value"))
        }
        (None, Some(expected)) if message.starts_with("unknown variant ") => {
            format!("unknown value, expected {expected}")
        }
        _ => "its value does not read".into(),
    }
}

/// The line and the column of byte `at` of `text`, each counted from one,
/// the column in characters.
fn position(text: &str, at: usize) -> (usize, usize) {
    let before = text.get(..at).unwrap_or(text);
    let line = before.rsplit('\n').next().unwrap_or_default();
    (crate::policy::line_at(text, at), line.chars().count() + 1)
}

/// `1` → `first`: an entry named by its place among the others.
pub fn ordinal(n: usize) -> String {
    const WORDS: [&str; 10] = [
        "first", "second", "third", "fourth", "fifth", "sixth", "seventh", "eighth", "ninth",
        "tenth",
    ];
    match WORDS.get(n.wrapping_sub(1)) {
        Some(w) => w.to_string(),
        None => {
            let suffix = match (n % 10, n % 100) {
                (_, 11..=13) => "th",
                (1, _) => "st",
                (2, _) => "nd",
                (3, _) => "rd",
                _ => "th",
            };
            format!("{n}{suffix}")
        }
    }
}

#[cfg(test)]
mod tests {
    use std::collections::BTreeMap;

    use serde::Deserialize;

    use super::*;

    #[derive(Debug, Deserialize)]
    #[serde(deny_unknown_fields)]
    #[allow(dead_code)]
    struct Form {
        #[serde(default)]
        runs: Runs,
        #[serde(default)]
        caches: Vec<Cache>,
    }

    #[derive(Debug, Default, Deserialize)]
    #[serde(deny_unknown_fields)]
    #[allow(dead_code)]
    struct Runs {
        max: Option<i64>,
        kind: Option<Kind>,
    }

    #[derive(Debug, Deserialize)]
    #[serde(rename_all = "lowercase")]
    enum Kind {
        Open,
        Closed,
    }

    #[derive(Debug, Deserialize)]
    #[serde(deny_unknown_fields)]
    #[allow(dead_code)]
    struct Cache {
        dir: String,
        #[serde(default)]
        env: BTreeMap<String, String>,
    }

    /// A value of no known shape, made by this test.
    const MADE: &str = "made-up-by-this-test";

    fn unread(text: &str) -> Unread {
        let e = from_toml::<Form>(text).unwrap_err();
        let said = format!("{e} {e:?}");
        for part in [MADE, "made", "this-test"] {
            assert!(!said.contains(part), "{text}: {said}");
        }
        e
    }

    /// A value whose quote is not closed is named by its line, its column
    /// and its key.
    #[test]
    fn a_line_that_is_no_toml_is_named_and_not_quoted() {
        let e = unread(&format!(
            "[[caches]]\ndir = \"/c\"\n[caches.env]\nCACHE_TOKEN = \"{MADE}\n"
        ));
        assert_eq!(e.at, Some((4, 36)));
        assert_eq!(
            e.key.as_deref(),
            Some("the first [[caches]] env CACHE_TOKEN")
        );
        assert!(e.what.starts_with("invalid basic string"), "{e}");
        assert!(
            e.to_string()
                .starts_with("line 4, column 36: the first [[caches]] env CACHE_TOKEN: "),
            "{e}"
        );
        let e = unread(&format!("[runs]\nmax = {MADE}\n"));
        assert_eq!(e.at.map(|(line, _)| line), Some(2));
        assert_eq!(e.key.as_deref(), Some("[runs] max"));
    }

    /// A value that stands with no key, one in base64 with its own `=`
    /// among them, is never taken for a key.
    #[test]
    fn a_value_alone_on_its_line_is_no_key() {
        for line in [
            MADE.to_string(),
            format!("{MADE}="),
            format!("{MADE}=="),
            format!("user:{MADE}@host"),
            format!("\"{MADE}\""),
        ] {
            let e = unread(&format!("[runs]\nmax = 2\n{line}\n"));
            assert_eq!(e.at.map(|(line, _)| line), Some(3), "{line}: {e}");
            assert_eq!(e.key, None, "{line}: {e}");
        }
    }

    /// A value of another type than its key takes is told by its type.
    #[test]
    fn a_value_a_form_refuses_is_told_by_its_kind() {
        let e = unread(&format!("[runs]\nmax = \"{MADE}\"\n"));
        assert_eq!(
            e.to_string(),
            "line 2, column 7: [runs] max: invalid type: string, expected i64"
        );
        // Words of its own that look like the form's.
        let e = unread(&format!("[runs]\nmax = \"a, expected {MADE}\"\n"));
        assert_eq!(e.what, "invalid type: string, expected i64");
        let e = unread(&format!("[runs]\nkind = \"{MADE}\"\n"));
        assert_eq!(e.what, "unknown value, expected `open` or `closed`");
        assert_eq!(e.key.as_deref(), Some("[runs] kind"));
        let e = unread(&format!(
            "[[caches]]\ndir = \"/c\"\n\n[[caches]]\ndir = \"/d\"\nenv = \"A_TOKEN={MADE}\"\n"
        ));
        assert_eq!(e.at, Some((6, 7)));
        assert_eq!(e.key.as_deref(), Some("the second [[caches]] env"));
        assert_eq!(e.what, "invalid type: string, expected a map");
    }

    /// A key that the form does not know is named with its line, and its
    /// value is not said (`a-settings-file-with-a-key-that-its-tool-does-not-know-is-refused`).
    #[test]
    fn a_key_the_form_does_not_know_is_named() {
        let e = unread(&format!("[runs]\nmax = 2\ntoken = \"{MADE}\"\n"));
        assert_eq!(e.at, Some((3, 1)));
        assert_eq!(e.key.as_deref(), Some("[runs] token"));
        assert!(e.what.starts_with("unknown field `token`"), "{e}");
        let e = unread("[[caches]]\n");
        assert_eq!(e.what, "missing field `dir`");
        assert_eq!(e.key.as_deref(), Some("the first [[caches]]"));
    }

    #[test]
    fn an_entry_is_named_by_its_place() {
        let said = [1, 2, 11, 12, 21, 22, 23].map(ordinal);
        assert_eq!(
            said,
            ["first", "second", "11th", "12th", "21st", "22nd", "23rd"]
        );
    }
}
