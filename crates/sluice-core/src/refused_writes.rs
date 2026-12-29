//! A write the protection refused, kept once per cause in the branch's
//! document while it stands and counted there, never from the log
//! (`a-refused-write-is-logged-once-per-cause-and-counted-in-the-live-records`).
//! A cause is the host whose ref was tried, the ref, and the words in which
//! the host process says what wrote and which rule refused it. No word of
//! those is the writer's own: its command, its folder and what it asked for
//! come from the one that is refused
//! (`a-check-never-reaches-a-credential-of-its-host@5f51beec0f93`). A cause
//! that an older sluice wrote names the command, each full object name in it
//! read as `<revision>`. It stands until a day
//! passes with none of its writes refused. Nothing a round, gate, landing or
//! submission decides reads it: only the hook's write, the write that ends
//! it, status and the overview do.

use chrono::{DateTime, Utc};
use sluice_seams::Rev;

use crate::records::RefusedWrite;

/// How long a cause stands after its last refused write: a day.
pub const SHOWN: chrono::Duration = chrono::Duration::seconds(86_400);

/// How many causes one host keeps standing on one branch; a cause past
/// them ends the one whose last refusal is oldest.
pub const STANDING: usize = 20;

/// Which kind of `[branches]` table guards a branch. The policy that guards a
/// branch is the one at its own tip, which a check can write before the branch
/// is guarded, so a record says the kind and never the pattern's text
/// (`a-check-never-reaches-a-credential-of-its-host@5f51beec0f93`).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum GuardedBy {
    /// One whose pattern is the branch's whole name.
    Name,
    /// One whose pattern matches it.
    Pattern,
}

impl GuardedBy {
    /// The kind, as a record says it.
    pub fn words(self) -> &'static str {
        match self {
            GuardedBy::Name => "a [branches] table that names the branch",
            GuardedBy::Pattern => "a [branches] pattern",
        }
    }
}

/// `by`, the command git ran, with each whole word of 40 or 64
/// hexadecimal digits, no letter, digit or underscore on either side,
/// written as `<revision>`. Nothing else of it changes.
pub fn command_of(by: &str) -> String {
    let word = |c: char| c.is_alphanumeric() || c == '_';
    let mut out = String::with_capacity(by.len());
    let mut rest = by;
    while let Some(start) = rest.find(word) {
        out.push_str(&rest[..start]);
        let after = &rest[start..];
        let end = after.find(|c: char| !word(c)).unwrap_or(after.len());
        let w = &after[..end];
        if matches!(w.len(), 40 | 64) && w.bytes().all(|b| b.is_ascii_hexdigit()) {
            out.push_str("<revision>");
        } else {
            out.push_str(w);
        }
        rest = &after[end..];
    }
    out.push_str(rest);
    out
}

/// What stands for the commit of a write that names none this host holds: an
/// object name of zeros, as long as `from`'s. What the write named instead is
/// its writer's own word, so it is kept nowhere. A deletion has no commit.
pub fn unheld(from: &Rev) -> Rev {
    Rev::new("0".repeat(from.as_str().len()))
}

/// Whether `to` is [`unheld`]'s.
pub fn is_unheld(to: &Rev) -> bool {
    !to.as_str().is_empty() && to.as_str().bytes().all(|b| b == b'0')
}

/// Whether `cause` stands at `now`: less than a day since its last refused
/// write. A cause whose `last` cannot be read stands no more.
pub fn stands(cause: &RefusedWrite, now: &str) -> bool {
    match (ends(cause), time(now)) {
        (Some(end), Some(now)) => now < end,
        _ => false,
    }
}

/// When `cause` ends: its last refused write and a day; `None` where its
/// `last` cannot be read.
pub fn ends(cause: &RefusedWrite) -> Option<DateTime<Utc>> {
    Some(time(&cause.last)? + SHOWN)
}

/// The causes of `causes` that stand at `now`, newest last refusal first:
/// what status and the overview show. `now` is asked only where there are
/// causes, so a branch with none reads no clock.
pub fn standing(causes: &[RefusedWrite], now: impl FnOnce() -> String) -> Vec<RefusedWrite> {
    if causes.is_empty() {
        return Vec::new();
    }
    let now = now();
    let mut out: Vec<RefusedWrite> = causes.iter().filter(|c| stands(c, &now)).cloned().collect();
    out.sort_by_key(|c| std::cmp::Reverse(c.last_at()));
    out
}

fn time(at: &str) -> Option<DateTime<Utc>> {
    DateTime::parse_from_rfc3339(at)
        .ok()
        .map(|t| t.with_timezone(&Utc))
}

impl RefusedWrite {
    /// The cause: two refused writes are one exactly when these are the
    /// same.
    pub fn key(&self) -> (&str, &str, &str) {
        (&self.host, &self.reference, &self.command)
    }

    /// The time its last write was refused, for ordering; `None` sorts
    /// first.
    pub fn last_at(&self) -> Option<DateTime<Utc>> {
        time(&self.last)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const FULL: &str = "8079db3c2b1e9f0a4d5c6b7a8f9e0d1c2b3a4f5e";
    const OTHER: &str = "10e4791a2b3c4d5e6f708192a3b4c5d6e7f80912";

    fn cause(last: &str) -> RefusedWrite {
        RefusedWrite {
            host: "build-1".into(),
            reference: "refs/heads/main".into(),
            command: "git reset --hard origin/main".into(),
            times: 1,
            first: last.into(),
            last: last.into(),
            from: Rev::new("10e4791"),
            to: Some(Rev::new("8079db3")),
        }
    }

    /// `a-refused-write-is-logged-once-per-cause-and-counted-in-the-live-records`:
    /// a full revision of 40 or 64 digits is `<revision>`, wherever it stands
    /// in the command.
    #[test]
    fn a_full_revision_is_written_as_revision() {
        assert_eq!(
            command_of(&format!(
                "git -C /home/me/app update-ref refs/heads/main {FULL} {OTHER}"
            )),
            "git -C /home/me/app update-ref refs/heads/main <revision> <revision>"
        );
        let sha256 = FULL.repeat(2)[..64].to_string();
        assert_eq!(
            command_of(&format!("git update-ref refs/heads/main {sha256}")),
            "git update-ref refs/heads/main <revision>"
        );
        assert_eq!(
            command_of(&format!("git push origin {FULL}:refs/heads/main")),
            "git push origin <revision>:refs/heads/main"
        );
    }

    /// `a-refused-write-is-logged-once-per-cause-and-counted-in-the-live-records`:
    /// an abbreviated revision, a word of 41 digits, and digits inside a
    /// longer word are left as written, and nothing else changes.
    #[test]
    fn anything_but_a_whole_full_revision_is_left_as_written() {
        for by in [
            "git branch -f main 8079db3",
            &format!("git branch -f main {FULL}a"),
            &format!("git branch -f main x{FULL}"),
            &format!("git branch -f main {FULL}_x"),
            &format!("git branch -f main _{FULL}"),
            "git commit -m 'views: refresh  anchors\n\tagain' --  ",
            "",
            "  ",
        ] {
            assert_eq!(command_of(by), by);
        }
    }

    /// `a-refused-write-is-logged-once-per-cause-and-counted-in-the-live-records`:
    /// a cause stands one second before its day, and not at it.
    #[test]
    fn a_cause_stands_until_a_day_after_its_last() {
        let c = cause("2026-11-02T16:01:20Z");
        assert!(stands(&c, "2026-11-02T16:01:20Z"));
        assert!(stands(&c, "2026-11-03T16:01:19Z"));
        assert!(!stands(&c, "2026-11-03T16:01:20Z"));
        assert_eq!(
            ends(&c)
                .unwrap()
                .to_rfc3339_opts(chrono::SecondsFormat::Secs, true),
            "2026-11-03T16:01:20Z"
        );
    }

    /// A cause whose last refusal cannot be read stands no more, and has
    /// no end of its own.
    #[test]
    fn a_cause_whose_last_cannot_be_read_stands_no_more() {
        let c = cause("yesterday");
        assert!(!stands(&c, "2026-11-02T16:01:20Z"));
        assert_eq!(ends(&c), None);
    }
}
