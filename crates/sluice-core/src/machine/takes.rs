//! Takes: each landing of a branch's base, brought into the branch through
//! its own queue
//! (`sluice-takes-each-landing-into-each-branch-that-follows-its-base@19c074ecf19a`).

use std::collections::BTreeSet;

use sluice_seams::{Rev, Submitter};

use super::{Change, Draft, NewSubmission};
use crate::line::Line;
use crate::records::State;
use crate::takes::{holds_take, is_take_of, BY_SLUICE};

/// A landing of the base to take in.
#[derive(Clone, Debug)]
pub struct Take {
    /// The number that it takes.
    pub number: u64,
    /// The branch's base.
    pub base: String,
    /// The base's landing.
    pub head: Rev,
    /// The trace context of the submission's own span.
    pub span: Option<String>,
    /// The store holds no number of the repository, so its count starts with
    /// this one.
    pub starts: bool,
}

/// A branch holds one take of its base that waits, at most: the newest
/// landing takes the place of those before it, and the one under test stays
/// as it is.
pub(super) fn take(draft: &mut Draft, take: &Take) {
    if holds_take(&draft.line, &take.base, &take.head) {
        return;
    }
    // Where the events are named, the lead answers that a newer take came.
    if !draft.named() {
        withdraw_waiting(draft, &take.base, crate::records::RESUBMISSION);
    }
    draft.numbers_from(take.starts, take.number);
    let attempt = draft.line.from_worktree(&take.base) as u32 + 1;
    draft.change(Change::Submitted(Box::new(NewSubmission {
        submission: take.number,
        id: id_of(draft, take),
        launch: None,
        lease: None,
        launch_event: None,
        head: take.head.clone(),
        from: Submitter {
            // No person and no agent submits it.
            agent: match draft.named() {
                true => BY_SLUICE.into(),
                false => take.base.clone(),
            },
            worktree: take.base.clone(),
            path: None,
            head: Some(take.base.clone()),
            host: Some(draft.turn.host.clone()),
            session: None,
        },
        attempt,
        after: Vec::new(),
        priority: 0,
        subject: None,
        group: None,
        trace: None,
        span: take.span.clone(),
        drive: None,
        takes: Some(take.base.clone()),
    })));
    draft.came(take.number, 1);
    super::landing::answer_if_leads(draft);
}

/// The id of a take is of the base's landed commit, so two hosts that take
/// one landing make one submission.
fn id_of(draft: &Draft, take: &Take) -> String {
    if !draft.named() {
        return super::event_id(&[draft.turn.id.as_bytes(), b"submission"]);
    }
    let of = [&draft.turn.repository, &draft.line.branch, &take.base];
    let of = of.map(|part| part.as_bytes());
    super::event_id(&[b"take", of[0], of[1], of[2], take.head.0.as_bytes()])
}

/// The base holds the branch's work, so that no take moves the branch past
/// it.
pub(super) fn drop_takes(draft: &mut Draft, base: &str) {
    withdraw_waiting(draft, base, crate::records::NOT_NEEDED);
}

/// The takes of `base` that wait and that no combination holds.
fn waiting(line: &Line, base: &str) -> Vec<u64> {
    let combinations = line.doc.candidates.iter();
    let held: BTreeSet<u64> = combinations
        .flat_map(|c| c.submissions.iter().copied())
        .collect();
    line.subs
        .values()
        .filter(|s| is_take_of(s, base))
        .filter(|s| matches!(s.state, State::Queued | State::Waiting))
        .filter(|s| !held.contains(&s.id))
        .map(|s| s.id)
        .collect()
}

fn withdraw_waiting(draft: &mut Draft, base: &str, by: &str) {
    for submission in waiting(&draft.line, base) {
        draft.change(Change::Withdrawn {
            submission,
            by: by.into(),
            handed_over_to: None,
        });
    }
}
