//! What a host or a person says of the branch itself: who leads it, that it
//! was made, let go or accepted, and what one host's own copy, its refused
//! writes and its places came to.

use sluice_seams::{ReleaseFailure, Rev};

use super::{wire, Change, Draft, Refusal};
use crate::records::RefusedWrite;
use crate::refused_writes::{command_of, ends, stands, STANDING};
use crate::release::Releasing;

/// The operator's word that the branch may stand at a revision that lacks
/// its last landing.
#[derive(Clone, Debug)]
pub struct Accept {
    /// The revision it was read at.
    pub revision: Rev,
    /// The landing that this lacks.
    pub lacked: Rev,
    /// The operator.
    pub by: String,
}

/// A branch that sluice made.
#[derive(Clone, Debug)]
pub struct Made {
    /// The branch it was made from.
    pub from: String,
    /// The revision it was made at.
    pub at: Rev,
}

/// What the levelling of this host's own copy of the branch came to.
#[derive(Clone, Debug)]
pub struct Copied {
    /// The landing that it was levelled to.
    pub landed: Rev,
    /// Where it stands behind: what it holds, and why.
    pub behind: Option<(Option<Rev>, String)>,
}

/// A write to a ref of the branch that the protection refused on this host.
#[derive(Clone, Debug)]
pub struct Protected {
    /// The ref, by its full name.
    pub reference: String,
    /// The command, as Git ran it.
    pub by: String,
    /// What the ref held.
    pub from: Rev,
    /// What the write asked for; none for a removal.
    pub to: Option<Rev>,
}

/// Places whose release this host tried.
#[derive(Clone, Debug)]
pub struct Released {
    /// Each place, with how it was let go or what failed.
    pub tried: Vec<(String, Result<Releasing, String>)>,
    /// The worktree that a place was a session's or a preview's of.
    pub worktree: Option<String>,
    /// How many more times a failed release is tried.
    pub retries: u32,
}

/// The deciding host takes the lead of the branch, by a take above each one
/// before it and above `above`, what the branch's lead ref counts already.
pub(super) fn take_lead(draft: &mut Draft, above: u64) {
    let doc = &draft.line.doc;
    let leads = match draft.named() {
        // Each process that leads took the lead itself.
        true => draft
            .turn
            .term
            .is_some_and(|term| doc.named.leads(&draft.turn.client, term)),
        false => doc.lead.as_deref() == Some(draft.turn.host.as_str()),
    };
    if leads && doc.take > above {
        return;
    }
    let take = doc.take.max(above) + 1;
    let host = draft.turn.host.clone();
    draft.change(Change::LeadTaken { host, take });
}

/// The deciding host says that it still leads the branch, where it does
/// (`a-lead-keeps-a-branch-only-by-writing-its-records`).
pub(super) fn keep_lead(draft: &mut Draft) {
    if draft.line.doc.lead.as_deref() == Some(draft.turn.host.as_str()) {
        draft.change(Change::LeadKept);
    }
}

/// Only the hold that the operator read is ended by their word.
pub(super) fn accept(draft: &mut Draft, accept: &Accept) -> Result<(), Refusal> {
    let hold = draft.line.doc.held.as_ref();
    if hold.is_none_or(|h| h.read != accept.revision || h.lacks != accept.lacked) {
        return Err(Refusal::ReadAgain);
    }
    if draft.named() {
        draft.change(Change::AcceptAsked {
            revision: accept.revision.clone(),
            lacked: accept.lacked.clone(),
            by: accept.by.clone(),
        });
        super::landing::answer_if_leads(draft);
        return Ok(());
    }
    draft.change(Change::BranchAccepted {
        revision: accept.revision.clone(),
        lacked: accept.lacked.clone(),
    });
    Ok(())
}

pub(super) fn made(draft: &mut Draft, made: &Made) {
    draft.change(Change::BranchCreated {
        from: made.from.clone(),
        at: made.at.clone(),
    });
}

/// The branch stands at the ref `to`, and its name is free.
pub(super) fn set_aside(draft: &mut Draft, to: &str) {
    draft.change(Change::BranchSetAside { to: to.into() });
}

/// No reader sees a hold on a branch that is gone.
pub(super) fn removed(draft: &mut Draft, at: &Option<Rev>) {
    if draft.named() {
        let revision = at.clone();
        draft.change(Change::BranchDeleted { revision });
        return;
    }
    if draft.line.doc.held.is_some() {
        draft.change(Change::BranchReleased);
    }
}

/// A copy left behind is said once for each value, landing and cause, and
/// one that holds the landing again is said where it was behind.
pub(super) fn copied(draft: &mut Draft, copied: &Copied) {
    let host = draft.turn.host.clone();
    let stands = draft.line.doc.copies.get(&host);
    match &copied.behind {
        None if stands.is_none() => {}
        None => draft.change(Change::CopyLevelled {
            host,
            holds: copied.landed.clone(),
        }),
        Some((holds, why)) => {
            let told = |e: &crate::records::CopyBehind| {
                e.at == *holds && e.lacks == copied.landed && e.why == *why
            };
            if !stands.is_some_and(told) {
                draft.change(Change::CopyBehind {
                    host,
                    holds: holds.clone(),
                    lacks: copied.landed.clone(),
                    why: why.clone(),
                });
            }
        }
    }
}

/// A refused write is said once for each cause while that stands, and
/// counted each time; the one refused longest ago of a host's goes where it
/// has too many
/// (`a-refused-write-is-logged-once-per-cause-and-counted-in-the-live-records`).
pub(super) fn protected(draft: &mut Draft, write: &Protected) {
    draft.end_refused_writes();
    let host = draft.turn.host.clone();
    let now = draft.turn.at.clone();
    let command = command_of(&wire::kept(&write.by));
    let causes = &draft.line.doc.refused_writes;
    let standing = causes
        .iter()
        .find(|c| c.key() == (host.as_str(), write.reference.as_str(), command.as_str()));
    let cause = RefusedWrite {
        host: host.clone(),
        reference: write.reference.clone(),
        command,
        times: standing.map_or(1, |c| c.times + 1),
        first: standing.map_or_else(|| now.clone(), |c| c.first.clone()),
        last: now.clone(),
        from: write.from.clone(),
        to: write.to.clone(),
    };
    draft.change(Change::WriteRefused {
        cause,
        by: write.by.clone(),
    });
    let own = draft.line.doc.refused_writes.iter();
    let own: Vec<&RefusedWrite> = own.filter(|c| c.host == host).collect();
    if own.len() > STANDING {
        let oldest = own.into_iter().min_by_key(|c| c.last_at()).cloned();
        if let Some(cause) = oldest {
            draft.change(Change::WriteRefusalEnded { cause });
        }
    }
}

impl Draft {
    /// Each cause of refused writes ends a day after its last one, in the
    /// order that they end; one whose last does not read ends now.
    pub(super) fn end_refused_writes(&mut self) {
        let now = self.turn.at.clone();
        let causes = self.line.doc.refused_writes.iter();
        let mut ended: Vec<RefusedWrite> = causes.filter(|c| !stands(c, &now)).cloned().collect();
        ended.sort_by_key(ends);
        for cause in ended {
            self.change(Change::WriteRefusalEnded { cause });
        }
    }
}

/// Each place let go leaves the lists, and each that failed counts one more
/// try, after the last of which it is held.
pub(super) fn released(draft: &mut Draft, released: &Released) {
    for (place, how) in &released.tried {
        let place = place.clone();
        let how = match how {
            Ok(how) => how,
            Err(failed) => {
                let tries = 1 + tries_failed(draft, &place);
                draft.change(Change::ReleaseFailed {
                    host: draft.turn.host.clone(),
                    place,
                    failed: failed.clone(),
                    tries,
                    stopped: tries > released.retries,
                });
                continue;
            }
        };
        let gone = matches!(how, Releasing::Gone { .. });
        let (ran, failed, forced) = match how {
            Releasing::Gone { ran, failed } => (*ran, failed.clone(), None),
            Releasing::Accepted(failed) => {
                let words = failed.as_deref().unwrap_or(crate::release::NEVER_FAILED);
                (false, None, Some(words.to_string()))
            }
            _ => (true, None, None),
        };
        draft.change(Change::PlaceReleased {
            place,
            worktree: released.worktree.clone(),
            gone,
            ran,
            failed,
            forced,
        });
    }
}

/// A preview's release failed, whose tries its profile counts.
pub(super) fn release_kept(draft: &mut Draft, place: &str, kept: &ReleaseFailure) {
    draft.change(Change::ReleaseFailed {
        host: draft.turn.host.clone(),
        place: format!("{}{place}", super::wire::PREVIEW),
        failed: kept.failed.clone(),
        tries: kept.tries,
        stopped: kept.stopped,
    });
}

/// An outcome that no carrier took. It stays owed in its store.
#[derive(Clone, Debug)]
pub struct NotDelivered {
    /// The submission.
    pub submission: u64,
    /// The outcome's key, `<n>:<outcome>`.
    pub key: String,
    /// The carrier's words.
    pub why: String,
}

pub(super) fn not_delivered(draft: &mut Draft, outcome: &NotDelivered) {
    draft.change(Change::OutcomeNotDelivered {
        submission: outcome.submission,
        key: outcome.key.clone(),
        why: outcome.why.clone(),
    });
}

/// How many tries of the release of `place` failed so far.
fn tries_failed(draft: &Draft, place: &str) -> u32 {
    let failed = &draft.line.doc.failed_releases;
    failed
        .iter()
        .find(|f| f.place == place)
        .map_or(0, |f| f.tries)
}

/// What this host could not read of a branch, and for how long.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct ReadFact {
    /// What could not be read.
    pub of: crate::refused::Of,
    /// The remote or the pool that was asked.
    pub remote: String,
    /// What was asked.
    pub asked: String,
    /// What was answered.
    pub said: String,
    /// How many rounds were refused.
    pub rounds: u64,
    /// Since when.
    pub since: String,
}
