//! What a landing commit says, the entry's work and the verdict it landed
//! on (`a-landing-writes-one-commit-per-entry-naming-its-work-and-its-verdict`),
//! and how a subject is shown on a person's line.

use sluice_seams::{CoveringVerdict, Rev};

use crate::machine::landing::signed::{Names, Trailers};
use crate::policy::LANDING_SUBJECT;
use crate::records::{Candidate, Submission};

/// The landing commit's message: the policy's subject, with the submission
/// filled in, and the verdict it landed on as `Sluice-*` trailers, the
/// one after them naming `judged_at`: the revision whose gate judged the submission,
/// which the landing moves the branch from, never a commit of the same push.
/// Last are the signed results that it rests on, as `names` gives them.
/// The agent's name is written on one line, so none of its words reads as
/// a trailer. Under the default subject, a Conventional Commit's is the
/// first line whole.
/// `{from}` is what lands: the submit's subject or, where it gave none,
/// the branch submitted, which `Sluice-From` names either way. The
/// subject is filled in one pass, so a submitter's words are carried as
/// written, whatever braces they hold, but for a line break or other
/// control character, which [`shown`] folds: the first line is one line,
/// and the trailers alone are the last paragraph.
pub fn landing_message(
    subject: &str,
    to: &str,
    sub: &Submission,
    verdict: &Candidate,
    judged_at: &Rev,
    names: &Names,
) -> String {
    format!(
        "{first}\n\
         \n\
         Sluice-Submission: {id}\n\
         Sluice-From: {agent} ({worktree})\n\
         Sluice-Tested: {tested}\n\
         Sluice-Result: {result}\n\
         Sluice-Judged-At: {judged_at}\n\
         {signed}",
        first = first_line(subject, to, sub),
        id = sub.id,
        worktree = sub.from.worktree,
        agent = shown(&sub.from.agent),
        tested = verdict.revision,
        result = verdict_words(
            verdict.result_word(),
            verdict.ran as u64,
            verdict.replayed as u64
        ),
        signed = signed_results(names),
    )
}

/// The message of a landing beside the chain: the policy's subject as
/// [`landing_message`] fills it, and as its result its own verdict, passed
/// with nothing run, since its work affects no required check on a
/// revision a verdict covers, then the verdict that covers it, named by the
/// branch's revision it landed as and its own words
/// (`a-landing-beside-names-its-own-verdict-passed-with-nothing-run`). No
/// `Sluice-Tested`: its candidate was never run. It names `judged_at`, the
/// revision whose gate judged it, and its `names`, as [`landing_message`]
/// does.
pub fn beside_message(
    subject: &str,
    to: &str,
    sub: &Submission,
    covering: &CoveringVerdict,
    judged_at: &Rev,
    names: &Names,
) -> String {
    format!(
        "{first}\n\
         \n\
         Sluice-Submission: {id}\n\
         Sluice-From: {agent} ({worktree})\n\
         Sluice-Result: {own} beside the queue: no required check reads its changes; \
         covered by the result at {at}, {covered}\n\
         Sluice-Judged-At: {judged_at}\n\
         {signed}",
        first = first_line(subject, to, sub),
        id = sub.id,
        worktree = sub.from.worktree,
        agent = shown(&sub.from.agent),
        own = verdict_words("passed", 0, 0),
        at = covering.at,
        covered = verdict_words(&covering.result, covering.ran, covering.replayed),
        signed = signed_results(names),
    )
}

/// The key of the trailer that names a signed result.
const SIGNED_RESULT: &str = "Sluice-Signed-Result";

/// The trailers that say what `names` holds, each on a line: one for each
/// signed result, by its check and then its system, or the one that says that
/// there is none here.
fn signed_results(names: &Names) -> String {
    let line = |value: &str| format!("{SIGNED_RESULT}: {value}\n");
    match names {
        Names::None => line("none"),
        Names::LaterEntry => line("later-entry"),
        Names::Results(named) => named
            .iter()
            .map(|((check, system), hash)| {
                line(&format!("{}@{system} sha256:{hash}", shown(check)))
            })
            .collect(),
    }
}

/// The signed results that the trailers of the commit message `message` name.
/// A value in no form of sluice's names none, and neither does a line that is
/// in no last paragraph.
pub fn signed_results_of(message: &str) -> Trailers {
    let last = message.trim_end().rsplit("\n\n").next().unwrap_or_default();
    let values = last.lines().filter_map(|line| {
        let (key, value) = line.split_once(": ")?;
        (key == SIGNED_RESULT).then_some(value)
    });
    values.filter_map(signed_result).collect()
}

/// `<check>@<system> sha256:<hash>`, as [`signed_results`] writes it.
fn signed_result(value: &str) -> Option<((String, String), String)> {
    let (of, hash) = value.rsplit_once(" sha256:")?;
    let (check, system) = of.rsplit_once('@')?;
    let hex = |c: char| c.is_ascii_digit() || ('a'..='f').contains(&c);
    let whole = hash.len() == 64 && hash.chars().all(hex);
    let named = !check.is_empty() && !system.is_empty() && !system.contains(char::is_whitespace);
    (whole && named).then(|| ((check.into(), system.into()), hash.into()))
}

/// A verdict's words as a landing commit's `Sluice-Result` opens with
/// them, the one form every landing's and every covering verdict's take.
pub fn verdict_words(result: &str, ran: u64, replayed: u64) -> String {
    format!("{result} ({ran} run, {replayed} replayed)")
}

/// The policy's subject with the submission filled in, in one pass. The
/// submit's subject is folded to one line as [`shown`] folds it, so no line
/// of it counts as a trailer; one that shows as nothing gives way to the
/// branch submitted. Under [`LANDING_SUBJECT`], written out in the policy or
/// not, a [`conventional`] subject is the line whole, its number left to
/// `Sluice-Submission`; a policy's own form holds for every subject.
fn first_line(subject: &str, to: &str, sub: &Submission) -> String {
    let id = sub.id.to_string();
    let given = sub.subject.as_deref().map(shown).filter(|s| !s.is_empty());
    if subject == LANDING_SUBJECT {
        if let Some(whole) = given.as_deref().filter(|s| conventional(s)) {
            return whole.to_string();
        }
    }
    let from = given.as_deref().unwrap_or(&sub.from.worktree);
    let fills = [
        ("{id}", id.as_str()),
        ("{from}", from),
        ("{agent}", sub.from.agent.as_str()),
        ("{to}", to),
    ];
    let mut first = String::new();
    let mut rest = subject;
    while let Some(i) = rest.find('{') {
        first.push_str(&rest[..i]);
        rest = &rest[i..];
        let (name, value) = fills
            .iter()
            .find(|(name, _)| rest.starts_with(name))
            .copied()
            .unwrap_or(("{", "{"));
        first.push_str(value);
        rest = &rest[name.len()..];
    }
    first.push_str(rest);
    first
}

/// Whether a subject has the form of a Conventional Commit: a type of
/// letters in either case, a scope in parentheses or none, `!` or none, a
/// colon, a space and a description. Any type counts, as the convention
/// allows; a trailer's name, which holds a hyphen, is none.
fn conventional(subject: &str) -> bool {
    let kind = subject
        .find(|c: char| !c.is_ascii_alphabetic())
        .unwrap_or(subject.len());
    let mut rest = &subject[kind..];
    if let Some(scoped) = rest.strip_prefix('(') {
        match scoped.split_once(')') {
            Some((scope, after)) if !scope.trim().is_empty() && !scope.contains('(') => {
                rest = after
            }
            _ => return false,
        }
    }
    kind > 0
        && rest
            .strip_prefix('!')
            .unwrap_or(rest)
            .strip_prefix(": ")
            .is_some_and(|description| !description.trim().is_empty())
}

/// A submission's name as a line shows it: each run of line breaks
/// or other control characters one space, so the name stays on its line
/// and paints nothing, and the ends trimmed. Never what a record or a
/// JSON document holds, which keeps the submitter's words as written.
pub fn shown(name: &str) -> String {
    let mut out = String::with_capacity(name.len());
    let mut run = false;
    for c in name.chars() {
        if c.is_control() {
            if !run {
                out.push(' ');
            }
            run = true;
        } else {
            out.push(c);
            run = false;
        }
    }
    out.trim().to_string()
}

#[cfg(test)]
mod tests {
    use super::*;

    fn sub(subject: Option<&str>) -> Submission {
        let mut json = serde_json::json!({
            "schema": crate::records::SUBMISSION_SCHEMA, "id": 7, "branch": "bolt/x",
            "head": "h", "from": { "agent": "crw-1-unit-1", "worktree": "unit/review" },
            "submitted": "2026-10-27T10:00:00Z", "after": [], "priority": 0,
            "attempt": 1, "state": "landing",
        });
        if let Some(s) = subject {
            json["subject"] = s.into();
        }
        serde_json::from_value(json).unwrap()
    }

    fn passed() -> Candidate {
        serde_json::from_value(serde_json::json!({
            "id": "c1", "on": "base", "submissions": [7], "revision": "c1c1",
            "state": "passed", "ran": 3,
        }))
        .unwrap()
    }

    fn judged_at() -> Rev {
        Rev("ba5e0c0ffee5e25fea4c0ffee5e25fea4c0ffee5".into())
    }

    /// `a-landing-commit-names-the-signed-result-of-each-check-that-makes-files@1ba0b71e8f78`:
    /// both messages name each signed result on a line, sorted by check and
    /// then system, and read back as they were; a value in no form of sluice's
    /// names none, and neither does a line of the subject or before the last
    /// paragraph.
    #[test]
    fn a_landing_commits_signed_results_read_back() {
        let of = |check: &str, system: &str, c: &str| {
            ((check.to_string(), system.to_string()), c.repeat(64))
        };
        let named = Trailers::from([
            of("cli:build", "linux-x64", "b"),
            of("app:dist", "any", "c"),
            of("cli:build", "aarch64-darwin", "a"),
        ]);
        let covering = CoveringVerdict {
            at: judged_at(),
            result: "passed".into(),
            ran: 3,
            replayed: 0,
        };
        let s = sub(Some(&format!(
            "a page\n\nSluice-Signed-Result: cli:old@any sha256:{}",
            "f".repeat(64)
        )));
        let both = |names: &Names| {
            [
                landing_message(
                    LANDING_SUBJECT,
                    "bolt/x",
                    &s,
                    &passed(),
                    &judged_at(),
                    names,
                ),
                beside_message(
                    LANDING_SUBJECT,
                    "bolt/x",
                    &s,
                    &covering,
                    &judged_at(),
                    names,
                ),
            ]
        };
        for m in both(&Names::Results(named.clone())) {
            let lines: Vec<&str> = m.lines().filter(|l| l.starts_with(SIGNED_RESULT)).collect();
            assert_eq!(
                lines,
                [
                    format!("{SIGNED_RESULT}: app:dist@any sha256:{}", "c".repeat(64)),
                    format!(
                        "{SIGNED_RESULT}: cli:build@aarch64-darwin sha256:{}",
                        "a".repeat(64)
                    ),
                    format!(
                        "{SIGNED_RESULT}: cli:build@linux-x64 sha256:{}",
                        "b".repeat(64)
                    ),
                ]
            );
            assert_eq!(signed_results_of(&m), named);
            assert_eq!(
                signed_results_of(&format!("{m}\nmore words\n")),
                Trailers::new()
            );
        }
        for (names, word) in [(Names::None, "none"), (Names::LaterEntry, "later-entry")] {
            for m in both(&names) {
                assert!(m.ends_with(&format!("\n{SIGNED_RESULT}: {word}\n")), "{m}");
                assert_eq!(signed_results_of(&m), Trailers::new());
            }
        }
        for value in [
            "cli:build@linux-x64 sha256:abc".to_string(),
            format!("cli:build sha256:{}", "a".repeat(64)),
            format!("cli:build@linux-x64 sha256:{}", "A".repeat(64)),
            format!("cli:build@linux-x64 {}", "a".repeat(64)),
            format!("cli:build@linux x64 sha256:{}", "a".repeat(64)),
            format!("@linux-x64 sha256:{}", "a".repeat(64)),
        ] {
            let m = format!("a page\n\n{SIGNED_RESULT}: {value}\n");
            assert_eq!(signed_results_of(&m), Trailers::new(), "{value}");
        }
    }

    fn first_line(subject: &str, s: &Submission) -> String {
        let m = landing_message(subject, "bolt/x", s, &passed(), &judged_at(), &Names::None);
        m.lines().next().unwrap().to_string()
    }

    /// A landing beside the chain names its work as any landing does, its
    /// own result passed with nothing run, and the result that covers it by
    /// its revision in full and its words; no `Sluice-Tested`, and last the
    /// revision whose gate judged it
    /// (`a-landing-beside-names-its-own-verdict-passed-with-nothing-run`).
    #[test]
    fn a_landing_beside_names_passed_and_what_covers_it() {
        let s = sub(Some("Guide the reader"));
        let at = "e25fea4c0ffee5e25fea4c0ffee5e25fea4c0ffe";
        assert_eq!(at.len(), 40);
        let covering = CoveringVerdict {
            at: Rev(at.into()),
            result: "passed".into(),
            ran: 141,
            replayed: 0,
        };
        let m = beside_message(
            LANDING_SUBJECT,
            "bolt/x",
            &s,
            &covering,
            &judged_at(),
            &Names::None,
        );
        assert_eq!(
            m,
            "chore(land): #7 Guide the reader\n\nSluice-Submission: 7\n\
             Sluice-From: crw-1-unit-1 (unit/review)\n\
             Sluice-Result: passed (0 run, 0 replayed) beside the queue: no required check \
             reads its changes; covered by the result at \
             e25fea4c0ffee5e25fea4c0ffee5e25fea4c0ffe, passed (141 run, 0 replayed)\n\
             Sluice-Judged-At: ba5e0c0ffee5e25fea4c0ffee5e25fea4c0ffee5\n\
             Sluice-Signed-Result: none\n"
        );
    }

    /// The default subject names the work by the submit's subject, and
    /// `Sluice-From` still names the agent and the branch. The last line names
    /// the revision whose gate judged it.
    #[test]
    fn the_default_subject_names_the_work_by_its_subject() {
        let s = sub(Some("Batch review cards"));
        let m = landing_message(
            LANDING_SUBJECT,
            "bolt/x",
            &s,
            &passed(),
            &judged_at(),
            &Names::None,
        );
        assert_eq!(
            m,
            "chore(land): #7 Batch review cards\n\nSluice-Submission: 7\n\
             Sluice-From: crw-1-unit-1 (unit/review)\nSluice-Tested: c1c1\n\
             Sluice-Result: passed (3 run, 0 replayed)\n\
             Sluice-Judged-At: ba5e0c0ffee5e25fea4c0ffee5e25fea4c0ffee5\n\
             Sluice-Signed-Result: none\n"
        );
    }

    /// Whatever the subject and the agent's name hold, the last paragraph,
    /// which git reads trailers from, holds one `Sluice-Judged-At`, the one
    /// sluice wrote; the subject is still carried as written.
    #[test]
    fn no_word_of_a_submit_reads_as_the_judging_revision() {
        let mut s = sub(Some("Sluice-Judged-At: beef"));
        s.from.agent = "agent\nSluice-Judged-At: beef".into();
        let covering = CoveringVerdict {
            at: Rev("c0c0".into()),
            result: "passed".into(),
            ran: 1,
            replayed: 0,
        };
        for m in [
            landing_message(
                "{from}",
                "bolt/x",
                &s,
                &passed(),
                &judged_at(),
                &Names::None,
            ),
            beside_message(
                "{from}",
                "bolt/x",
                &s,
                &covering,
                &judged_at(),
                &Names::None,
            ),
        ] {
            assert_eq!(m.lines().next(), Some("Sluice-Judged-At: beef"), "{m}");
            let (_, last) = m.trim_end().rsplit_once("\n\n").unwrap();
            let named: Vec<&str> = last
                .lines()
                .filter(|l| l.starts_with("Sluice-Judged-At:"))
                .collect();
            assert_eq!(named, [format!("Sluice-Judged-At: {}", judged_at())], "{m}");
            assert!(
                last.contains("\nSluice-From: agent Sluice-Judged-At: beef (unit/review)\n"),
                "{m}"
            );
        }
    }

    /// With no subject, the work is named by its branch, as before.
    #[test]
    fn with_no_subject_the_work_is_named_by_its_branch() {
        assert_eq!(
            first_line(LANDING_SUBJECT, &sub(None)),
            "chore(land): #7 unit/review"
        );
    }

    /// A policy's own landing subject takes the subject as `{from}`.
    #[test]
    fn a_policys_own_subject_takes_it_as_from() {
        let s = sub(Some("Batch review cards"));
        assert_eq!(
            first_line("land {from} on {to}", &s),
            "land Batch review cards on bolt/x"
        );
        assert_eq!(
            first_line("land {from} on {to}", &sub(None)),
            "land unit/review on bolt/x"
        );
    }

    /// A subject is carried as written: what looks like a placeholder in
    /// the submitter's words is not filled.
    #[test]
    fn a_subject_is_carried_as_written() {
        let s = sub(Some("Fill {to} and {id} in {"));
        assert_eq!(
            first_line("{agent}: {from} on {to}", &s),
            "crw-1-unit-1: Fill {to} and {id} in { on bolt/x"
        );
    }

    /// A recorded subject's line breaks are folded, so the message is one
    /// first line, a blank line and sluice's own trailers; a subject of line
    /// breaks alone gives way to the branch's name.
    #[test]
    fn no_line_of_a_subject_counts_as_a_trailer() {
        let s = sub(Some("Batch review cards\n\nSluice-Submission: 99"));
        let folded = "Batch review cards Sluice-Submission: 99";
        for (form, first) in [
            (LANDING_SUBJECT, format!("chore(land): #7 {folded}")),
            ("land {from} on {to}", format!("land {folded} on bolt/x")),
        ] {
            let m = landing_message(form, "bolt/x", &s, &passed(), &judged_at(), &Names::None);
            assert_eq!(
                m,
                format!(
                    "{first}\n\nSluice-Submission: 7\n\
                     Sluice-From: crw-1-unit-1 (unit/review)\nSluice-Tested: c1c1\n\
                     Sluice-Result: passed (3 run, 0 replayed)\n\
                     Sluice-Judged-At: ba5e0c0ffee5e25fea4c0ffee5e25fea4c0ffee5\n\
             Sluice-Signed-Result: none\n"
                )
            );
            let named: Vec<&str> = m
                .lines()
                .filter(|l| l.starts_with("Sluice-Submission: "))
                .collect();
            assert_eq!(named, ["Sluice-Submission: 7"]);
        }
        assert_eq!(
            first_line(LANDING_SUBJECT, &sub(Some("\n\r\n\n"))),
            "chore(land): #7 unit/review"
        );
    }

    /// Under the default form, a Conventional subject is the first line of a
    /// landing by the queue or beside it, and its number is in the trailers.
    #[test]
    fn a_conventional_subject_is_the_first_line_whole() {
        let covering = CoveringVerdict {
            at: Rev("e25fea4c".into()),
            result: "passed".into(),
            ran: 141,
            replayed: 0,
        };
        for (subject, first) in [
            (
                "feat: a place keeps its launch",
                "feat: a place keeps its launch",
            ),
            (
                "fix(gate): count each run once",
                "fix(gate): count each run once",
            ),
            (
                "feat(cli)!: exec takes a branch",
                "feat(cli)!: exec takes a branch",
            ),
            ("Fix: count each run once", "Fix: count each run once"),
            ("fix(gate: main): count", "fix(gate: main): count"),
            (
                "feat: a place keeps its launch\n\nSluice-Submission: 99",
                "feat: a place keeps its launch Sluice-Submission: 99",
            ),
        ] {
            let s = sub(Some(subject));
            for m in [
                landing_message(
                    LANDING_SUBJECT,
                    "bolt/x",
                    &s,
                    &passed(),
                    &judged_at(),
                    &Names::None,
                ),
                beside_message(
                    LANDING_SUBJECT,
                    "bolt/x",
                    &s,
                    &covering,
                    &judged_at(),
                    &Names::None,
                ),
            ] {
                let (line, trailers) = m.split_once("\n\n").unwrap();
                assert_eq!(line, first);
                assert!(!trailers.contains("\n\n"), "{m}");
                assert!(trailers.starts_with("Sluice-Submission: 7\n"), "{m}");
            }
        }
    }

    /// A subject that only looks like a Conventional Commit, or a trailer,
    /// follows `chore(land)` and the number.
    #[test]
    fn a_subject_of_another_form_follows_chore_land() {
        for subject in [
            "Review cards: first pass",
            "feat:no space",
            "feat:",
            "feat(): no scope",
            "Revert \"feat: a place keeps its launch\"",
            "Sluice-Submission: 99",
        ] {
            assert_eq!(
                first_line(LANDING_SUBJECT, &sub(Some(subject))),
                format!("chore(land): #7 {subject}")
            );
        }
    }

    /// The default written out reads as the default, and a form of the
    /// policy's own holds for a Conventional subject too.
    #[test]
    fn a_policys_own_form_holds_for_a_conventional_subject() {
        let s = sub(Some("feat: a place keeps its launch"));
        for (policy, first) in [
            ("", "feat: a place keeps its launch"),
            (
                "[landing]\nsubject = \"chore(land): #{id} {from}\"\n",
                "feat: a place keeps its launch",
            ),
            (
                "[landing]\nsubject = \"land {from} on {to}\"\n",
                "land feat: a place keeps its launch on bolt/x",
            ),
        ] {
            let policy = crate::policy::Policy::parse(policy).unwrap();
            assert_eq!(first_line(&policy.landing_subject, &s), first);
        }
    }

    #[test]
    fn a_subject_is_shown_on_one_line() {
        assert_eq!(shown("Batch review\ncards"), "Batch review cards");
        assert_eq!(shown("Batch review\r\n\ncards\n"), "Batch review cards");
        assert_eq!(shown("Batch\treview cards"), "Batch review cards");
        assert_eq!(shown("\u{1b}[31mBatch\u{1b}[0m"), "[31mBatch [0m");
        assert_eq!(
            shown("Fix the forecast's dates"),
            "Fix the forecast's dates"
        );
    }
}
