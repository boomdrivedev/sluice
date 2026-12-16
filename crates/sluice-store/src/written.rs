//! The store's events, and those of one write of a branch's records: one
//! for each line the write appends to the branch's log of a kind the
//! schema names, in the log's order, read from the write and nothing else,
//! each beside the numbers of the submissions it names, whose drives it
//! goes to. A preview's events come from its record, which no branch's log
//! holds (`sluices-store-records-a-preview-by-its-start-its-up-and-its-end`),
//! so no write gives one; nor does a write give a delivery's event, which
//! `sluice host` commits from the round's outbox and its commands
//! (`sluices-outcomes-are-events-of-its-store`), nor a worktree's claim or
//! its release, which `sluice host` commits as a submitter's request or a
//! worktree's removal comes (`a-worktree-names-its-one-submitter`), nor a
//! quarantine's events, which `sluice host` commits after a combination's
//! verdict (`a-flaky-test-is-quarantined-by-the-gate-and-keeps-running@5fbb3f7f0039`).

use anyhow::{anyhow, bail, Context, Result};
use livestore_schema::EventInput;
use serde::Deserialize;
use sluice_core::records::{
    finished_file, submission_file, Event as Line, LogLine, Submission, BRANCH_FILE, LOG_FILE,
};
use sluice_seams::{Changes, Rev};

use crate::events::{v1, v2, v3, v4, v5, v7};

/// One event of the store: the five of a branch's records, of version 1
/// of its schema; the three of a preview, of version 2; the ask of a
/// preview, its stop and its decline, of version 3, of which sluice commits
/// the decline, and the cloud the ask and the stop, which sluice only
/// reads; a delivery's four events, of version 4, in weir-delivery's
/// fields, which `sluice host` commits; and a worktree's claim and its
/// release, of version 5, which `sluice host` commits to the store of the
/// drive `local` alone, whatever drive the claimant's work belongs to; and
/// a quarantine's four events, of version 7, which `sluice host` commits to
/// the store of the drive that registers the repository.
#[derive(Clone, Debug)]
pub enum Event {
    Submitted(v1::Submitted),
    Combined(v1::Combined),
    Judged(v1::Judged),
    Blamed(v1::Blamed),
    Landed(v1::Landed),
    PreviewStarted(v2::PreviewStarted),
    PreviewUp(v2::PreviewUp),
    PreviewEnded(v2::PreviewEnded),
    PreviewAsked(v3::PreviewAsked),
    PreviewStopAsked(v3::PreviewStopAsked),
    PreviewDeclined(v3::PreviewDeclined),
    Delivery(v4::Delivery),
    Handover(v4::Handover),
    Confirmation(v4::Confirmation),
    Known(v4::Known),
    WorktreeClaimed(v5::WorktreeClaimed),
    WorktreeReleased(v5::WorktreeReleased),
    TestFlaky(v7::TestFlaky),
    TestQuarantined(v7::TestQuarantined),
    QuarantinedTestRan(v7::QuarantinedTestRan),
    TestReleased(v7::TestReleased),
}

impl Event {
    /// Its name in the store, `v<N>.<Name>`.
    pub fn name(&self) -> &'static str {
        use livestore_schema::Event as _;
        match self {
            Event::Submitted(_) => v1::Submitted::NAME,
            Event::Combined(_) => v1::Combined::NAME,
            Event::Judged(_) => v1::Judged::NAME,
            Event::Blamed(_) => v1::Blamed::NAME,
            Event::Landed(_) => v1::Landed::NAME,
            Event::PreviewStarted(_) => v2::PreviewStarted::NAME,
            Event::PreviewUp(_) => v2::PreviewUp::NAME,
            Event::PreviewEnded(_) => v2::PreviewEnded::NAME,
            Event::PreviewAsked(_) => v3::PreviewAsked::NAME,
            Event::PreviewStopAsked(_) => v3::PreviewStopAsked::NAME,
            Event::PreviewDeclined(_) => v3::PreviewDeclined::NAME,
            Event::Delivery(_) => v4::Delivery::NAME,
            Event::Handover(_) => v4::Handover::NAME,
            Event::Confirmation(_) => v4::Confirmation::NAME,
            Event::Known(_) => v4::Known::NAME,
            Event::WorktreeClaimed(_) => v5::WorktreeClaimed::NAME,
            Event::WorktreeReleased(_) => v5::WorktreeReleased::NAME,
            Event::TestFlaky(_) => v7::TestFlaky::NAME,
            Event::TestQuarantined(_) => v7::TestQuarantined::NAME,
            Event::QuarantinedTestRan(_) => v7::QuarantinedTestRan::NAME,
            Event::TestReleased(_) => v7::TestReleased::NAME,
        }
    }
}

impl From<Event> for EventInput {
    fn from(event: Event) -> EventInput {
        match event {
            Event::Submitted(e) => e.into(),
            Event::Combined(e) => e.into(),
            Event::Judged(e) => e.into(),
            Event::Blamed(e) => e.into(),
            Event::Landed(e) => e.into(),
            Event::PreviewStarted(e) => e.into(),
            Event::PreviewUp(e) => e.into(),
            Event::PreviewEnded(e) => e.into(),
            Event::PreviewAsked(e) => e.into(),
            Event::PreviewStopAsked(e) => e.into(),
            Event::PreviewDeclined(e) => e.into(),
            Event::Delivery(e) => e.into(),
            Event::Handover(e) => e.into(),
            Event::Confirmation(e) => e.into(),
            Event::Known(e) => e.into(),
            Event::WorktreeClaimed(e) => e.into(),
            Event::WorktreeReleased(e) => e.into(),
            Event::TestFlaky(e) => e.into(),
            Event::TestQuarantined(e) => e.into(),
            Event::QuarantinedTestRan(e) => e.into(),
            Event::TestReleased(e) => e.into(),
        }
    }
}

/// The kinds of line that give an event, by their `event` in the log.
const KINDS: [&str; 6] = [
    "submitted",
    "testing",
    "result",
    "blamed",
    "landed",
    "found_landed",
];

/// The events of the write `changes` of `branch`'s records in
/// `repository`: one for each line it appends to the log of a kind the
/// schema names, in the log's order, each beside the numbers of the
/// submissions it names. A `submitted` line's fields are read from the
/// submission's document that the same write puts, under `submissions/`
/// or, for one done with in that write, among the finished records; a
/// `submitted` line whose document the write puts nowhere is an error
/// naming the branch and the number. Any other line gives none.
///
/// A `v1.Submitted` or a `v1.Blamed` names its own submission, and a
/// `v1.Combined` or a `v1.Landed` its combination's. A `v1.Judged` names
/// the submissions of the candidate whose revision is its combination, in
/// the `branch.json` that the write puts, and none where the write puts no
/// such candidate: its reader looks for it among the records held.
pub fn events(repository: &str, branch: &str, changes: &Changes) -> Result<Vec<(Event, Vec<u64>)>> {
    let Some(appended) = changes.append.get(LOG_FILE) else {
        return Ok(Vec::new());
    };
    let text = std::str::from_utf8(appended)
        .with_context(|| format!("the lines a write appends to {branch}'s log are not text"))?;
    let mut events = Vec::new();
    for text in text.lines().filter(|l| !l.trim().is_empty()) {
        #[derive(Deserialize)]
        struct Kind {
            event: String,
        }
        let kind: Kind = serde_json::from_str(text)
            .with_context(|| format!("a line a write appends to {branch}'s log: {text}"))?;
        if !KINDS.contains(&kind.event.as_str()) {
            continue;
        }
        let line: LogLine = serde_json::from_str(text)
            .with_context(|| format!("a line a write appends to {branch}'s log: {text}"))?;
        events.push(event(repository, branch, changes, line)?);
    }
    Ok(events)
}

/// The event of `line`, one of the kinds of [`KINDS`], and the numbers
/// of the submissions it names.
fn event(
    repository: &str,
    branch: &str,
    changes: &Changes,
    line: LogLine,
) -> Result<(Event, Vec<u64>)> {
    let repository = v1::Repository(repository.to_owned());
    let branch_name = branch;
    let branch = v1::Branch(branch.to_owned());
    let at = line.at;
    Ok(match line.event {
        Line::Submitted { id, .. } => {
            let s = submission(branch_name, changes, id)?;
            let event = Event::Submitted(v1::Submitted {
                repository,
                branch,
                submission: number(id)?,
                head: revision(&s.head),
                work: s.from.worktree,
                agent: s.from.agent,
                subject: s.subject,
                after: numbers(&s.after)?,
                priority: s.priority,
                attempt: i64::from(s.attempt),
                submitted_at: at,
            });
            (event, vec![id])
        }
        Line::Testing {
            combination,
            submissions,
            ..
        } => {
            let event = Event::Combined(v1::Combined {
                repository,
                branch,
                combination: revision(&combination),
                submissions: numbers(&submissions)?,
                combined_at: at,
            });
            (event, submissions)
        }
        Line::Result {
            combination,
            result,
            failed,
        } => {
            let named = match changes.put.get(BRANCH_FILE) {
                Some(doc) => candidate(branch_name, doc, &combination)?.unwrap_or_default(),
                None => Vec::new(),
            };
            let event = Event::Judged(v1::Judged {
            repository,
            branch,
            combination: revision(&combination),
            result: match result.as_str() {
                "passed" => v1::JudgedResult::Passed,
                "failed" => v1::JudgedResult::Failed,
                "timed out" => v1::JudgedResult::TimedOut,
                "not passed" => v1::JudgedResult::NotPassed,
                other => bail!("{branch_name}'s log gives {combination:?} the result {other:?}, which names no result"),
            },
            failed,
            judged_at: at,
        });
            (event, named)
        }
        Line::Blamed { id, combination } => {
            let event = Event::Blamed(v1::Blamed {
                repository,
                branch,
                submission: number(id)?,
                combination: revision(&combination),
                blamed_at: at,
            });
            (event, vec![id])
        }
        Line::Landed { ids, to, beside } => {
            let event = Event::Landed(v1::Landed {
                repository,
                branch,
                submissions: numbers(&ids)?,
                revision: revision(&to),
                how: match beside {
                    true => v1::LandedHow::Beside,
                    false => v1::LandedHow::Tested,
                },
                landed_at: at,
            });
            (event, ids)
        }
        Line::FoundLanded { ids, to } => {
            let event = Event::Landed(v1::Landed {
                repository,
                branch,
                submissions: numbers(&ids)?,
                revision: revision(&to),
                how: v1::LandedHow::Elsewhere,
                landed_at: at,
            });
            (event, ids)
        }
        other => bail!("{branch_name}'s log line {other:?} gives no event"),
    })
}

/// The submissions of the candidate whose revision is `combination`, in
/// `doc`, a `branch.json` of `branch`, or none where it holds no such
/// candidate.
pub(crate) fn candidate(branch: &str, doc: &[u8], combination: &Rev) -> Result<Option<Vec<u64>>> {
    #[derive(Deserialize)]
    struct Doc {
        #[serde(default)]
        candidates: Vec<Candidate>,
    }
    #[derive(Deserialize)]
    struct Candidate {
        revision: Rev,
        submissions: Vec<u64>,
    }
    let doc: Doc =
        serde_json::from_slice(doc).with_context(|| format!("{branch}'s {BRANCH_FILE}"))?;
    Ok(doc
        .candidates
        .into_iter()
        .find(|c| c.revision == *combination)
        .map(|c| c.submissions))
}

/// Submission `id`'s document as the write puts it, live or finished.
fn submission(branch: &str, changes: &Changes, id: u64) -> Result<Submission> {
    let bytes = changes
        .put
        .get(&submission_file(id))
        .or_else(|| changes.put.get(&finished_file(id)))
        .ok_or_else(|| {
            anyhow!("{branch}'s log names #{id} submitted, and the write puts no document of #{id}")
        })?;
    serde_json::from_slice(bytes).with_context(|| format!("#{id}'s document on {branch}"))
}

fn revision(rev: &Rev) -> v1::Revision {
    v1::Revision(rev.0.clone())
}

fn number(id: u64) -> Result<v1::Submission> {
    Ok(v1::Submission(i64::try_from(id).with_context(|| {
        format!("#{id} is past the store's numbers")
    })?))
}

fn numbers(ids: &[u64]) -> Result<Vec<v1::Submission>> {
    ids.iter().map(|&id| number(id)).collect()
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::{json, Value};
    use sluice_core::records::LOG_SCHEMA;

    const HEAD: &str = "3f2a9c1e5b7d4f6a8c0e2b4d6f8a0c2e4b6d8f0a";
    const COMBINATION: &str = "9e8d7c6b5a4f3e2d1c0b9a8f7e6d5c4b3a2f1e0d";
    const TO: &str = "5c4b3a2f1e0d9e8d7c6b5a4f3e2d1c0b9a8f7e6d";
    const AT: &str = "2026-11-30T09:15:00Z";

    /// A write that appends `lines` to the log and puts `put`.
    fn write(lines: &[Line], put: &[(String, Value)]) -> Changes {
        let mut changes = Changes::default();
        let mut log = Vec::new();
        for event in lines {
            let line = LogLine {
                schema: LOG_SCHEMA.into(),
                at: AT.into(),
                event: event.clone(),
            };
            log.extend(serde_json::to_vec(&line).unwrap());
            log.push(b'\n');
        }
        if !log.is_empty() {
            changes.append.insert(LOG_FILE.into(), log);
        }
        for (path, doc) in put {
            changes
                .put
                .insert(path.clone(), serde_json::to_vec(doc).unwrap());
        }
        changes
    }

    /// Submission `id`'s document, from the worktree `work`.
    fn document(id: u64, work: &str) -> Value {
        json!({
            "schema": "sluice/submission@1",
            "id": id,
            "branch": "main",
            "head": HEAD,
            "from": {
                "agent": "claude",
                "worktree": work,
                "path": "/home/a/work/o-r.feature",
                "host": "deneb",
                "session": "session-7",
            },
            "submitted": AT,
            "after": [2],
            "priority": 3,
            "attempt": 2,
            "state": "queued",
            "subject": "feat: a feature",
            "trace": "00-0af7651916cd43dd8448eb211c80319c-b7ad6b7169203331-01",
        })
    }

    fn submitted(id: u64) -> Line {
        Line::Submitted {
            id,
            head: Rev::new(HEAD),
        }
    }

    fn one(changes: &Changes) -> Value {
        let events = events("o/r", "main", changes).unwrap();
        assert_eq!(events.len(), 1, "{events:?}");
        let input: EventInput = events[0].0.clone().into();
        let (name, args) = input.into_parts();
        json!({ "name": name, "args": args })
    }

    /// Each preview event, of version 2, has its name, and its input's
    /// arguments are its fields.
    #[test]
    fn each_preview_event_has_its_name_and_input() {
        const PREVIEW: &str = "7c9e6679-7425-40de-944b-e07fc1f90ae7";
        let started = json!({
            "repository": "o/r",
            "branch": "main",
            "preview": PREVIEW,
            "revision": COMBINATION,
            "addresses": { "web": "https://web.localhost" },
            "started_at": AT,
        });
        let up = json!({ "repository": "o/r", "preview": PREVIEW, "up_at": AT });
        let ended = json!({
            "repository": "o/r",
            "preview": PREVIEW,
            "how": "released",
            "ended_at": AT,
        });
        for (event, name, fields) in [
            (
                Event::PreviewStarted(serde_json::from_value(started.clone()).unwrap()),
                "v2.PreviewStarted",
                started,
            ),
            (
                Event::PreviewUp(serde_json::from_value(up.clone()).unwrap()),
                "v2.PreviewUp",
                up,
            ),
            (
                Event::PreviewEnded(serde_json::from_value(ended.clone()).unwrap()),
                "v2.PreviewEnded",
                ended,
            ),
        ] {
            assert_eq!(event.name(), name);
            let (input, args) = EventInput::from(event).into_parts();
            assert_eq!(input, name);
            assert_eq!(args, fields, "{name}");
        }
    }

    /// Each event of version 3, the ask of a preview, its stop and its
    /// decline, has its name, and its input's arguments are its fields.
    #[test]
    fn each_ask_event_has_its_name_and_input() {
        const PREVIEW: &str = "7c9e6679-7425-40de-944b-e07fc1f90ae7";
        const MEMBER: &str = "mbr-3f2b8c1e-5d4a-4c6b-9e7f-1a2b3c4d5e6f";
        let asked = json!({
            "preview": PREVIEW,
            "repository": "o/r",
            "branch": "main",
            "revision": COMBINATION,
            "host": "hst-0123456789abcdef0123456789abcdef",
            "member": MEMBER,
            "asked_at": AT,
            "expires_at": "2026-11-30T11:15:00Z",
        });
        let stop = json!({
            "preview": PREVIEW,
            "repository": "o/r",
            "member": MEMBER,
            "asked_at": AT,
        });
        let declined = json!({
            "preview": PREVIEW,
            "repository": "o/r",
            "lacks": "main has not landed it",
            "declined_at": AT,
        });
        for (event, name, fields) in [
            (
                Event::PreviewAsked(serde_json::from_value(asked.clone()).unwrap()),
                "v3.PreviewAsked",
                asked,
            ),
            (
                Event::PreviewStopAsked(serde_json::from_value(stop.clone()).unwrap()),
                "v3.PreviewStopAsked",
                stop,
            ),
            (
                Event::PreviewDeclined(serde_json::from_value(declined.clone()).unwrap()),
                "v3.PreviewDeclined",
                declined,
            ),
        ] {
            assert_eq!(event.name(), name);
            let (input, args) = EventInput::from(event).into_parts();
            assert_eq!(input, name);
            assert_eq!(args, fields, "{name}");
        }
    }

    /// Each event of version 4, a delivery's four, has its name, and its
    /// input's arguments are its fields, weir-delivery's.
    #[test]
    fn each_delivery_event_has_its_name_and_input() {
        const KEY: &str = "o/r:main:12:landed";
        const READER: &str = "o/r:unit-a";
        let delivery = json!({
            "format": "weir-delivery/3",
            "key": KEY,
            "readers": [READER],
            "message": "[sluice] #12 landed on main as abc1234.",
            "recorded_at": AT,
            "expires_at": "2026-12-07T09:15:00Z",
        });
        let handover = json!({
            "format": "weir-handover/1",
            "key": KEY,
            "reader": READER,
            "by": "notice",
            "at": AT,
        });
        let confirmation = json!({
            "format": "weir-confirmation/3",
            "key": KEY,
            "reader": READER,
            "at": AT,
        });
        let known = json!({ "format": "weir-known/1", "reader": READER, "known_at": AT });
        for (event, name, fields) in [
            (
                Event::Delivery(serde_json::from_value(delivery.clone()).unwrap()),
                "v4.Delivery",
                delivery,
            ),
            (
                Event::Handover(serde_json::from_value(handover.clone()).unwrap()),
                "v4.Handover",
                handover,
            ),
            (
                Event::Confirmation(serde_json::from_value(confirmation.clone()).unwrap()),
                "v4.Confirmation",
                confirmation,
            ),
            (
                Event::Known(serde_json::from_value(known.clone()).unwrap()),
                "v4.Known",
                known,
            ),
        ] {
            assert_eq!(event.name(), name);
            let (input, args) = EventInput::from(event).into_parts();
            assert_eq!(input, name);
            assert_eq!(args, fields, "{name}");
        }
    }

    /// Each event of version 5, a worktree's claim and its release, has its
    /// name, and its input's arguments are its fields.
    #[test]
    fn each_claim_event_has_its_name_and_input() {
        const WORKTREE: &str = "/w/change--x";
        const SOCKET: &str = "/tmp/flume-501/host-0a1b2c3d4e.sock";
        let claimed = json!({
            "worktree": WORKTREE,
            "branch": "change/x",
            "socket": SOCKET,
            "claimed_at": AT,
        });
        let released = json!({
            "worktree": WORKTREE,
            "socket": SOCKET,
            "why": "released",
            "released_at": AT,
        });
        for (event, name, fields) in [
            (
                Event::WorktreeClaimed(serde_json::from_value(claimed.clone()).unwrap()),
                "v5.WorktreeClaimed",
                claimed,
            ),
            (
                Event::WorktreeReleased(serde_json::from_value(released.clone()).unwrap()),
                "v5.WorktreeReleased",
                released,
            ),
        ] {
            assert_eq!(event.name(), name);
            let (input, args) = EventInput::from(event).into_parts();
            assert_eq!(input, name);
            assert_eq!(args, fields, "{name}");
        }
    }

    /// Each quarantine event of version 7 has its name, and its input's
    /// arguments are its fields.
    #[test]
    fn each_quarantine_event_has_its_name_and_input() {
        const COMBINATION: &str = "4b825dc642cb6eb9a060e54bf8d69288fbee4904";
        let entry = |more: serde_json::Value| {
            let mut fields = json!({
                "repository": "acme/shop",
                "task": "app:test",
                "test": "app::cli::a_refund_is_refused",
            });
            fields
                .as_object_mut()
                .unwrap()
                .extend(more.as_object().unwrap().clone());
            fields
        };
        let flaky = entry(json!({"branch": "bolt/x", "combination": COMBINATION, "found_at": AT}));
        let quarantined = entry(json!({
            "approvals": [{
                "artifact": "d55f56422e921adf4736b543f5ddc6e764df36889332f378f5aaac5ad5e0ba71",
                "approver": "member-7f3a",
                "at": AT,
                "signature": "-----BEGIN SSH SIGNATURE-----\nU1NIU0lHAAAAAQ==\n-----END SSH SIGNATURE-----\n",
            }],
            "quarantined_at": AT,
        }));
        let ran = entry(json!({
            "branch": "main",
            "combination": COMBINATION,
            "result": "passed",
            "toward_release": true,
            "ran_at": AT,
        }));
        let released = entry(json!({"passes": 20, "released_at": AT}));
        for (event, name, fields) in [
            (
                Event::TestFlaky(serde_json::from_value(flaky.clone()).unwrap()),
                "v7.TestFlaky",
                flaky,
            ),
            (
                Event::TestQuarantined(serde_json::from_value(quarantined.clone()).unwrap()),
                "v7.TestQuarantined",
                quarantined,
            ),
            (
                Event::QuarantinedTestRan(serde_json::from_value(ran.clone()).unwrap()),
                "v7.QuarantinedTestRan",
                ran,
            ),
            (
                Event::TestReleased(serde_json::from_value(released.clone()).unwrap()),
                "v7.TestReleased",
                released,
            ),
        ] {
            assert_eq!(event.name(), name);
            let (input, args) = EventInput::from(event).into_parts();
            assert_eq!(input, name);
            assert_eq!(args, fields, "{name}");
        }
    }

    #[test]
    fn a_submitted_line_is_a_submitted_event() {
        let changes = write(
            &[submitted(4)],
            &[(submission_file(4), document(4, "feature"))],
        );
        assert_eq!(
            one(&changes),
            json!({
                "name": "v1.Submitted",
                "args": {
                    "repository": "o/r",
                    "branch": "main",
                    "submission": 4,
                    "head": HEAD,
                    "work": "feature",
                    "agent": "claude",
                    "subject": "feat: a feature",
                    "after": [2],
                    "priority": 3,
                    "attempt": 2,
                    "submitted_at": AT,
                },
            })
        );
    }

    #[test]
    fn a_pull_requests_submission_names_its_work() {
        let changes = write(
            &[submitted(12)],
            &[(submission_file(12), document(12, "pull/12"))],
        );
        assert_eq!(one(&changes)["args"]["work"], "pull/12");
    }

    #[test]
    fn a_testing_line_is_a_combined_event() {
        let changes = write(
            &[Line::Testing {
                combination: Rev::new(COMBINATION),
                submissions: vec![4, 5],
                place: "/home/a/.local/state/sluice/places/main-1".into(),
            }],
            &[],
        );
        assert_eq!(
            one(&changes),
            json!({
                "name": "v1.Combined",
                "args": {
                    "repository": "o/r",
                    "branch": "main",
                    "combination": COMBINATION,
                    "submissions": [4, 5],
                    "combined_at": AT,
                },
            })
        );
    }

    #[test]
    fn a_result_line_is_a_judged_event() {
        let changes = write(
            &[Line::Result {
                combination: Rev::new(COMBINATION),
                result: "passed".into(),
                failed: vec![],
            }],
            &[],
        );
        assert_eq!(
            one(&changes),
            json!({
                "name": "v1.Judged",
                "args": {
                    "repository": "o/r",
                    "branch": "main",
                    "combination": COMBINATION,
                    "result": "passed",
                    "failed": [],
                    "judged_at": AT,
                },
            })
        );
    }

    #[test]
    fn a_failed_result_names_its_checks() {
        for (word, failed) in [
            ("failed", vec!["cli:test".to_string()]),
            ("timed out", vec!["cli:e2e".to_string()]),
            ("not passed", vec![]),
        ] {
            let changes = write(
                &[Line::Result {
                    combination: Rev::new(COMBINATION),
                    result: word.into(),
                    failed: failed.clone(),
                }],
                &[],
            );
            let args = &one(&changes)["args"];
            assert_eq!(args["result"], word);
            assert_eq!(args["failed"], json!(failed));
        }
    }

    #[test]
    fn a_blamed_line_is_a_blamed_event() {
        let changes = write(
            &[Line::Blamed {
                id: 6,
                combination: Rev::new(COMBINATION),
            }],
            &[],
        );
        assert_eq!(
            one(&changes),
            json!({
                "name": "v1.Blamed",
                "args": {
                    "repository": "o/r",
                    "branch": "main",
                    "submission": 6,
                    "combination": COMBINATION,
                    "blamed_at": AT,
                },
            })
        );
    }

    #[test]
    fn a_landed_line_lands_tested() {
        let changes = write(
            &[Line::Landed {
                ids: vec![4, 5],
                to: Rev::new(TO),
                beside: false,
            }],
            &[],
        );
        assert_eq!(
            one(&changes),
            json!({
                "name": "v1.Landed",
                "args": {
                    "repository": "o/r",
                    "branch": "main",
                    "submissions": [4, 5],
                    "revision": TO,
                    "how": "tested",
                    "landed_at": AT,
                },
            })
        );
    }

    #[test]
    fn a_landed_line_beside_lands_beside() {
        let changes = write(
            &[Line::Landed {
                ids: vec![8],
                to: Rev::new(TO),
                beside: true,
            }],
            &[],
        );
        let args = &one(&changes)["args"];
        assert_eq!(args["how"], "beside");
        assert_eq!(args["submissions"], json!([8]));
    }

    #[test]
    fn a_found_landed_line_lands_elsewhere() {
        let changes = write(
            &[Line::FoundLanded {
                ids: vec![7],
                to: Rev::new(TO),
            }],
            &[],
        );
        let args = &one(&changes)["args"];
        assert_eq!(args["how"], "elsewhere");
        assert_eq!(args["submissions"], json!([7]));
        assert_eq!(args["revision"], TO);
    }

    #[test]
    fn a_write_of_other_lines_gives_no_event() {
        let changes = write(
            &[
                Line::Amended {
                    id: 4,
                    after: vec![],
                    priority: 1,
                },
                Line::Landing {
                    ids: vec![4],
                    from: Rev::new(HEAD),
                    to: Rev::new(TO),
                },
                Line::Unsigned {
                    combination: Rev::new(COMBINATION),
                    checks: vec!["#gate".into()],
                },
            ],
            &[(submission_file(4), document(4, "feature"))],
        );
        assert!(events("o/r", "main", &changes).unwrap().is_empty());
        assert!(events("o/r", "main", &Changes::default())
            .unwrap()
            .is_empty());
    }

    #[test]
    fn a_submitted_line_with_no_document_is_an_error() {
        let changes = write(&[submitted(4)], &[]);
        let error = events("o/r", "main", &changes).unwrap_err().to_string();
        assert!(error.contains("main") && error.contains("#4"), "{error}");
        // A submission done with in the same write is read among the
        // finished records.
        let changes = write(
            &[submitted(4)],
            &[(finished_file(4), document(4, "feature"))],
        );
        assert_eq!(one(&changes)["args"]["submission"], 4);
    }

    #[test]
    fn an_event_holds_no_path_session_or_trace() {
        let changes = write(
            &[submitted(4)],
            &[(submission_file(4), document(4, "feature"))],
        );
        let text = one(&changes).to_string();
        for held in [
            "/home/a/work/o-r.feature",
            "session-7",
            "deneb",
            "0af7651916cd43dd8448eb211c80319c",
        ] {
            assert!(!text.contains(held), "{held} in {text}");
        }
        let changes = write(
            &[Line::Testing {
                combination: Rev::new(COMBINATION),
                submissions: vec![4],
                place: "/home/a/.local/state/sluice/places/main-1".into(),
            }],
            &[],
        );
        let text = one(&changes).to_string();
        assert!(!text.contains("places/main-1"), "{text}");
    }

    #[test]
    fn events_keep_the_logs_order() {
        let changes = write(
            &[
                submitted(4),
                Line::Testing {
                    combination: Rev::new(COMBINATION),
                    submissions: vec![4],
                    place: "p".into(),
                },
                Line::Blamed {
                    id: 4,
                    combination: Rev::new(COMBINATION),
                },
            ],
            &[(submission_file(4), document(4, "feature"))],
        );
        let names: Vec<&str> = events("o/r", "main", &changes)
            .unwrap()
            .iter()
            .map(|(event, _)| event.name())
            .collect();
        assert_eq!(names, ["v1.Submitted", "v1.Combined", "v1.Blamed"]);
    }

    /// The names of each event of `changes`, beside the numbers of the
    /// submissions it names.
    fn named(changes: &Changes) -> Vec<(&'static str, Vec<u64>)> {
        events("o/r", "main", changes)
            .unwrap()
            .into_iter()
            .map(|(event, submissions)| (event.name(), submissions))
            .collect()
    }

    /// A `branch.json` whose candidates are each a revision and its
    /// submissions.
    fn branch(candidates: &[(&str, &[u64])]) -> (String, Value) {
        let candidates: Vec<Value> = candidates
            .iter()
            .enumerate()
            .map(|(i, (revision, submissions))| {
                json!({
                    "id": format!("c{i}"),
                    "on": TO,
                    "submissions": submissions,
                    "revision": revision,
                    "state": "testing",
                })
            })
            .collect();
        (
            BRANCH_FILE.to_string(),
            json!({
                "schema": "sluice/branch@1",
                "branch": "main",
                "log": LOG_FILE,
                "candidates": candidates,
            }),
        )
    }

    /// A submission's own events name it, a combination's and a landing's
    /// name each submission of it, and a result names its candidate's.
    #[test]
    fn each_event_names_its_submissions() {
        let changes = write(
            &[
                submitted(4),
                Line::Testing {
                    combination: Rev::new(COMBINATION),
                    submissions: vec![4, 5],
                    place: "p".into(),
                },
                Line::Result {
                    combination: Rev::new(COMBINATION),
                    result: "passed".into(),
                    failed: vec![],
                },
                Line::Blamed {
                    id: 6,
                    combination: Rev::new(COMBINATION),
                },
                Line::Landed {
                    ids: vec![4, 5],
                    to: Rev::new(TO),
                    beside: false,
                },
                Line::FoundLanded {
                    ids: vec![7],
                    to: Rev::new(TO),
                },
            ],
            &[
                (submission_file(4), document(4, "feature")),
                branch(&[(COMBINATION, &[4, 5])]),
            ],
        );
        assert_eq!(
            named(&changes),
            [
                ("v1.Submitted", vec![4]),
                ("v1.Combined", vec![4, 5]),
                ("v1.Judged", vec![4, 5]),
                ("v1.Blamed", vec![6]),
                ("v1.Landed", vec![4, 5]),
                ("v1.Landed", vec![7]),
            ]
        );
    }

    /// A result names the submissions of the candidate, in the
    /// `branch.json` the write puts, whose revision is its combination;
    /// and none where the write puts no `branch.json`, or one with no
    /// such candidate.
    #[test]
    fn a_result_names_its_candidates_submissions() {
        const OTHER: &str = "1e0d9e8d7c6b5a4f3e2d1c0b9a8f7e6d5c4b3a2f";
        let result = Line::Result {
            combination: Rev::new(COMBINATION),
            result: "failed".into(),
            failed: vec!["a:test".into()],
        };
        let judged = |put: &[(String, Value)]| named(&write(std::slice::from_ref(&result), put));
        assert_eq!(
            judged(&[branch(&[(OTHER, &[3]), (COMBINATION, &[8, 9])])]),
            [("v1.Judged", vec![8, 9])]
        );
        assert_eq!(judged(&[]), [("v1.Judged", vec![])]);
        assert_eq!(judged(&[branch(&[(OTHER, &[3])])]), [("v1.Judged", vec![])]);
    }
}
