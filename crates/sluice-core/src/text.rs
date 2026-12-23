//! What a landing commit says, the entry's work and the verdict it landed
//! on (`a-landing-writes-one-commit-per-entry-naming-its-work-and-its-verdict`),
//! and how a subject is shown on a person's line.

use sluice_seams::{CoveringVerdict, Rev};

use crate::records::{Candidate, Submission};

/// The landing commit's message: the policy's subject, with the submission
/// filled in, and the verdict it landed on as `Sluice-*` trailers, the
/// last naming `judged_at`: the revision whose gate judged the submission,
/// which the landing moves the branch from, never a commit of the same push.
/// The agent's name is written on one line, so none of its words reads as
/// a trailer.
/// `{from}` is what lands: the submit's subject or, where it gave none,
/// the branch submitted, which `Sluice-From` names either way. The
/// subject is filled in one pass, so a submitter's words are carried as
/// written, whatever braces they hold.
pub fn landing_message(
    subject: &str,
    to: &str,
    sub: &Submission,
    verdict: &Candidate,
    judged_at: &Rev,
) -> String {
    format!(
        "{first}\n\
         \n\
         Sluice-Submission: {id}\n\
         Sluice-From: {agent} ({worktree})\n\
         Sluice-Tested: {tested}\n\
         Sluice-Result: {result}\n\
         Sluice-Judged-At: {judged_at}\n",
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
    )
}

/// The message of a landing beside the chain: the policy's subject as
/// [`landing_message`] fills it, and as its result its own verdict, passed
/// with nothing run, since its work affects no required check on a
/// revision a verdict covers, then the verdict that covers it, named by the
/// branch's revision it landed as and its own words
/// (`a-landing-beside-names-its-own-verdict-passed-with-nothing-run`). No
/// `Sluice-Tested`: its candidate was never run. It names `judged_at`, the
/// revision whose gate judged it, as [`landing_message`] does.
pub fn beside_message(
    subject: &str,
    to: &str,
    sub: &Submission,
    covering: &CoveringVerdict,
    judged_at: &Rev,
) -> String {
    format!(
        "{first}\n\
         \n\
         Sluice-Submission: {id}\n\
         Sluice-From: {agent} ({worktree})\n\
         Sluice-Result: {own} beside the queue: no required check reads its changes; \
         covered by the result at {at}, {covered}\n\
         Sluice-Judged-At: {judged_at}\n",
        first = first_line(subject, to, sub),
        id = sub.id,
        worktree = sub.from.worktree,
        agent = shown(&sub.from.agent),
        own = verdict_words("passed", 0, 0),
        at = covering.at,
        covered = verdict_words(&covering.result, covering.ran, covering.replayed),
    )
}

/// A verdict's words as a landing commit's `Sluice-Result` opens with
/// them, the one form every landing's and every covering verdict's take.
pub fn verdict_words(result: &str, ran: u64, replayed: u64) -> String {
    format!("{result} ({ran} run, {replayed} replayed)")
}

/// The policy's subject with the submission filled in, in one pass.
fn first_line(subject: &str, to: &str, sub: &Submission) -> String {
    let id = sub.id.to_string();
    let from = sub.subject.as_deref().unwrap_or(&sub.from.worktree);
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

    fn first_line(subject: &str, s: &Submission) -> String {
        let m = landing_message(subject, "bolt/x", s, &passed(), &judged_at());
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
            crate::policy::LANDING_SUBJECT,
            "bolt/x",
            &s,
            &covering,
            &judged_at(),
        );
        assert_eq!(
            m,
            "chore(land): #7 Guide the reader\n\nSluice-Submission: 7\n\
             Sluice-From: crw-1-unit-1 (unit/review)\n\
             Sluice-Result: passed (0 run, 0 replayed) beside the queue: no required check \
             reads its changes; covered by the result at \
             e25fea4c0ffee5e25fea4c0ffee5e25fea4c0ffe, passed (141 run, 0 replayed)\n\
             Sluice-Judged-At: ba5e0c0ffee5e25fea4c0ffee5e25fea4c0ffee5\n"
        );
    }

    /// The default subject names the work by the submit's subject, and
    /// `Sluice-From` still names the agent and the branch. The last line names
    /// the revision whose gate judged it.
    #[test]
    fn the_default_subject_names_the_work_by_its_subject() {
        let s = sub(Some("Batch review cards"));
        let m = landing_message(
            crate::policy::LANDING_SUBJECT,
            "bolt/x",
            &s,
            &passed(),
            &judged_at(),
        );
        assert_eq!(
            m,
            "chore(land): #7 Batch review cards\n\nSluice-Submission: 7\n\
             Sluice-From: crw-1-unit-1 (unit/review)\nSluice-Tested: c1c1\n\
             Sluice-Result: passed (3 run, 0 replayed)\n\
             Sluice-Judged-At: ba5e0c0ffee5e25fea4c0ffee5e25fea4c0ffee5\n"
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
            landing_message("{from}", "bolt/x", &s, &passed(), &judged_at()),
            beside_message("{from}", "bolt/x", &s, &covering, &judged_at()),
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
            first_line(crate::policy::LANDING_SUBJECT, &sub(None)),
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
