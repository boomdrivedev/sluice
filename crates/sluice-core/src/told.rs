//! What comes from outside, such as another tool's words, is made into what
//! the store's forms hold where it enters, before anything is decided from it.
//! So the branch's facts, its events and each answer hold one value.
//!
//! - [`Words`] are for a reader: cleaned, and cut with the count of what is
//!   left out at their end.
//! - [`name`] is what another tool names in the middle of work, such as a
//!   test. It stops nothing, and only names that it gave are compared.
//! - [`asked`] refuses a name that a caller or a setting gives and that the
//!   forms can not hold, since such a name is never changed.

use std::fmt;
use std::ops::Deref;

use serde::{Deserialize, Serialize};
use sha2::{Digest, Sha256};
use weir_words::{Held, Known};

/// The most characters of words for a reader.
const WORDS: usize = 2000;

/// The most characters of a submission's title.
const TITLE: usize = 300;

/// Words for a reader, such as another tool's message, as the store keeps
/// them. Only [`Words::of`] makes them of raw ones.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(transparent)]
pub struct Words(String);

impl Words {
    /// `raw` with a stand-in for each secret and each path of a computer, cut
    /// to what the store keeps. Those that this gave come out unchanged, and
    /// empty ones say so.
    pub fn of(raw: &str) -> Words {
        match raw.trim().is_empty() {
            true => Words("nothing was said".into()),
            false => Words(cut(&clean(raw), WORDS)),
        }
    }

    /// Those of an event, which holds them as they are kept.
    pub(crate) fn read(kept: &str) -> Words {
        Words(kept.into())
    }

    /// As text.
    pub fn as_str(&self) -> &str {
        &self.0
    }
}

impl Deref for Words {
    type Target = str;

    fn deref(&self) -> &str {
        &self.0
    }
}

impl fmt::Display for Words {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(&self.0)
    }
}

impl From<Words> for String {
    fn from(words: Words) -> String {
        words.0
    }
}

/// `text` with a stand-in for each secret and each path.
fn clean(text: &str) -> String {
    weir_words::clean(text, &Known::default()).words
}

/// `text` within `most` characters: longer text ends with the count of the
/// characters left out.
pub(crate) fn cut(text: &str, most: usize) -> String {
    let length = text.chars().count();
    if length <= most {
        return text.into();
    }
    // The count itself takes room, at most that of the whole length.
    let room = most.saturating_sub(format!("… ({length} more)").chars().count());
    let kept: String = text.chars().take(room).collect();
    format!("{kept}… ({} more)", length - room)
}

/// The title of a submission as the store keeps it.
pub fn title(raw: &str) -> String {
    cut(&clean(raw), TITLE)
}

/// The most of a number that every reader of the store's JSON holds exactly.
pub const MOST: i64 = (1 << 53) - 1;

/// Why the forms can not hold `raw`, a `field` that a caller or a setting
/// names; none where they can.
pub fn asked(field: &str, raw: &str) -> Result<(), String> {
    let why = match () {
        () if raw.trim().is_empty() => "it is empty".into(),
        () if raw.chars().count() > NAME => format!("it has more than {NAME} characters"),
        () if raw.contains(breaks) => "it has a line break".into(),
        // The words of a refusal reach the shared log too.
        () if weir_words::holds(raw, Held::Secret) => {
            return Err(format!("{field} holds a secret"))
        }
        () if raw.starts_with('/') || weir_words::holds(raw, Held::Path) => {
            "it holds a path of a computer".into()
        }
        () => return Ok(()),
    };
    Err(format!("{field} is refused: {why}"))
}

/// What ends a line, or shows as nothing.
fn breaks(c: char) -> bool {
    c.is_control() || matches!(c, '\u{2028}' | '\u{2029}')
}

/// The most characters of a name.
pub const NAME: usize = 500;

/// The characters of the digest's start that ends a changed name, with the
/// space before it.
const DIGEST: usize = 9;

/// `raw` as the store keeps it. One that fits stays as it is. In another each
/// path and each secret has its stand-in, each line break is a space, and the
/// start of the whole raw name's digest follows, so two names stay two. A name
/// that this gave comes out unchanged.
pub fn name(raw: &str) -> String {
    if raw.trim().is_empty() {
        return "unnamed".into();
    }
    let held = [Held::Secret, Held::Path];
    let fits = raw.chars().count() <= NAME
        && !raw.contains(breaks)
        && !raw.starts_with('/')
        && !held.into_iter().any(|held| weir_words::holds(raw, held));
    if fits {
        return raw.into();
    }
    let clean = clean(raw).replace(breaks, " ");
    let clean = clean.trim_start_matches('/');
    let short: String = clean.chars().take(NAME - DIGEST).collect();
    let digest = Sha256::digest(raw.as_bytes());
    let start: String = digest[..4].iter().map(|b| format!("{b:02x}")).collect();
    format!("{short} {start}")
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn words_come_out_as_they_are_kept_and_stay_so() {
        let raw = format!("cannot read /Users/ann/x.csv {}", "x".repeat(3000));
        let words = Words::of(&raw);
        assert!(words.starts_with("cannot read <path> x"), "{words}");
        assert!(words.ends_with(" more)"), "{words}");
        assert_eq!(words.chars().count(), WORDS);
        assert_eq!(Words::of(&words), words);
        assert_eq!(Words::of("\n ").as_str(), "nothing was said");
        let whole = "x".repeat(WORDS);
        assert_eq!(Words::of(&whole).as_str(), whole);
    }

    #[test]
    fn a_name_that_somebody_gives_is_taken_as_it_is_or_refused() {
        let most = "x".repeat(NAME);
        for fits in ["#gate", "a:test", "change/x y", &most] {
            assert_eq!(asked("the check", fits), Ok(()));
        }
        let token = format!("a:ghp_{}", "aB3".repeat(12));
        let long = "x".repeat(NAME + 1);
        for (raw, why) in [
            (" ", "empty"),
            (long.as_str(), "more than 500 characters"),
            ("a\nb", "line break"),
            ("/x", "path"),
            ("reads[/Users/ann/x.csv]", "path"),
            (token.as_str(), "secret"),
        ] {
            let said = asked("the check", raw).unwrap_err();
            assert!(
                said.starts_with("the check ") && said.contains(why),
                "{said}"
            );
            assert!(!said.contains(&token));
        }
    }

    #[test]
    fn a_name_is_one_that_the_store_takes_and_two_stay_two() {
        let long = "x".repeat(NAME + 1);
        let longer = "x".repeat(NAME + 2);
        let of = [
            "reads[/Users/ann/x.csv]",
            "reads[/Users/ann/y.csv]",
            "/x",
            "a\nb",
            "a\r\nb",
            &long,
            &longer,
        ];
        let named: Vec<String> = of.iter().map(|raw| name(raw)).collect();
        for (n, raw) in named.iter().zip(of) {
            assert_ne!(n, raw);
            assert_eq!(*n, name(n), "it stays as it is");
            assert!(n.chars().count() <= NAME && !n.contains('\n') && !n.starts_with('/'));
        }
        let two: std::collections::BTreeSet<_> = named.iter().collect();
        assert_eq!(two.len(), of.len(), "{named:?}");
        assert!(named[0].starts_with("reads[<path>] "), "{named:?}");
        let most = "x".repeat(NAME);
        for fits in ["t::own", "of_aB3aB3aB3aB3aB3aB3aB3aB3aB3aB3aB3aB3", &most] {
            assert_eq!(name(fits), fits);
        }
        assert_eq!(name(""), "unnamed");
    }
}
