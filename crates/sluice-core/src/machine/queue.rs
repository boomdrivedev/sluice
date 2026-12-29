//! Submissions: taking them into the queue, changing them and taking them
//! out of it.

use sluice_seams::{Session, Submitter};

use super::reading::ReadAt;
use super::{Change, Draft, NewSubmission, Refusal, WhyDropped};
use crate::line::Line;
use crate::ops::{AmendRefusal, Requester, SubmitRefusal, SubmittedHead, WithdrawRefusal};
use crate::records::{State, Submission};
use crate::takes::OpenTake;
use crate::told::Words;

/// Several heads submitted as one act, with what was read of them before
/// the turn. One head is an act of one
/// (`several-heads-submitted-as-one-act-are-taken-all-or-none`).
#[derive(Clone, Debug)]
pub struct Submit {
    /// Where the branch's policy and the settings of each head were read.
    pub read: ReadAt,
    /// Whether the policy at that revision names the branch.
    pub managed: bool,
    /// The heads, in the order they land.
    pub heads: Vec<Head>,
    /// Each name that gives no head to submit, with why.
    pub unread: Vec<(String, SubmitRefusal)>,
    /// The submissions that each of them lands after.
    pub after: Vec<u64>,
    /// Their priority.
    pub priority: i64,
    /// The trace context that the submit was started under.
    pub trace: Option<String>,
    /// The drive that the work belongs to, where the submit names one.
    pub drive: Option<String>,
    /// The store holds no number of the repository, so its count starts with
    /// this one.
    pub starts: bool,
    /// Its one head's id is made of its caller's own numbers; none for any
    /// other submit.
    pub by_id: Option<ById>,
}

/// A submit that its caller numbers.
#[derive(Clone, Copy, Debug)]
pub struct ById {
    /// The submission that has the id already, live or finished.
    pub there: Option<u64>,
}

/// One head of a [`Submit`], as it was read.
#[derive(Clone, Debug)]
pub struct Head {
    /// The place or the branch, as the submit named it.
    pub name: String,
    /// The session that submits it.
    pub session: Session,
    /// The head that is submitted.
    pub submitted: SubmittedHead,
    /// Its submitter's words for what lands.
    pub subject: Option<String>,
    /// The number that it takes.
    pub number: u64,
    /// The id that it takes. The same id again is the same submission.
    pub id: String,
    /// The launch that its work belongs to; none for work without one.
    pub launch: Option<String>,
    /// The number of the launch's lease that it is submitted under.
    pub lease: Option<u64>,
    /// The number of that launch's first event in Flume's log, the same under each of its leases.
    pub launch_event: Option<u64>,
    /// The trace context of the submission's own span.
    pub span: Option<String>,
    /// The takes of this branch that its work holds under test.
    pub takes: Vec<OpenTake>,
    /// It is a take of the base that this branch follows, and the branch is
    /// over for that base.
    pub over: bool,
}

/// A change of a submission that waits.
#[derive(Clone, Debug)]
pub struct Amend {
    /// Its number.
    pub submission: u64,
    /// Who asks.
    pub by: Requester,
    /// What it lands after, where that changes.
    pub after: Option<Vec<u64>>,
    /// Its priority, where that changes.
    pub priority: Option<i64>,
    /// The submission as its own record holds it, where it has left the
    /// live rows.
    pub finished: Option<Submission>,
}

/// A withdrawal.
#[derive(Clone, Debug)]
pub struct Withdraw {
    /// The submission's number.
    pub submission: u64,
    /// Who asks.
    pub by: Requester,
    /// The submission as its own record holds it, where it has left the
    /// live rows.
    pub finished: Option<Submission>,
}

/// Each head that is refused before anything more is read of it, with why.
pub fn refused(line: &Line, submit: &Submit) -> Vec<(String, SubmitRefusal)> {
    let mut refused = submit.unread.clone();
    for (k, head) in submit.heads.iter().enumerate() {
        let earlier = submit.heads[..k]
            .iter()
            .find(|h| h.name == head.name || h.session.from.worktree == head.session.from.worktree);
        let why = if let Some(earlier) = earlier {
            SubmitRefusal::NamedTwice(earlier.name.clone())
        } else if head.session.detached {
            SubmitRefusal::Detached
        } else if !head.session.dirty.is_empty() {
            SubmitRefusal::Dirty(head.session.dirty.clone())
        } else {
            continue;
        };
        refused.push((head.name.clone(), why));
    }
    // What the branch refuses, it refuses for every head.
    let unknown: Vec<u64> = submit
        .after
        .iter()
        .copied()
        .filter(|a| !line.has(*a))
        .collect();
    let whole = if submit.read.tip.is_none() {
        Some(SubmitRefusal::NoBranch)
    } else if !submit.managed {
        Some(SubmitRefusal::NotManaged)
    } else if !unknown.is_empty() {
        Some(SubmitRefusal::UnknownAfter(unknown))
    } else {
        None
    };
    if let Some(why) = whole {
        let names = submit.unread.iter().map(|(name, _)| name);
        let names: Vec<&String> = names.chain(submit.heads.iter().map(|h| &h.name)).collect();
        refused.extend(names.into_iter().map(|name| (name.clone(), why.clone())));
    }
    if !refused.is_empty() {
        return refused;
    }
    // A take that somebody asks for into a branch that is over would only be
    // withdrawn by the next round. The same submission delivered again is
    // given back, whatever became of it.
    if submit.by_id.and_then(|by_id| by_id.there).is_none() {
        refused.extend(submit.heads.iter().filter(|h| h.over).map(|h| {
            let why = SubmitRefusal::Over {
                branch: line.branch.clone(),
                base: h.session.from.worktree.clone(),
            };
            (h.name.clone(), why)
        }));
    }
    if !refused.is_empty() {
        return refused;
    }
    // A head whose work is a branch that follows this one, and holds a take
    // of it open, is refused, and the act with it
    // (`a-branchs-submission-to-its-base-and-a-take-into-it-never-run-at-once@f166d61f3617`).
    submit
        .heads
        .iter()
        .filter(|h| !h.takes.is_empty())
        .map(|h| {
            let why = SubmitRefusal::TakeOpen {
                branch: h.session.from.worktree.clone(),
                base: line.branch.clone(),
                takes: h.takes.clone(),
            };
            (h.name.clone(), why)
        })
        .collect()
}

/// The live submissions that `submit` gives back as the same ask delivered
/// again: for each head, the one that the same submitter made at that head
/// with the same words, which is still in the queue; for several heads, those
/// of one act and that act's alone. None where a head has no such one, which
/// is then submitted as any head is
/// (`a-submit-at-its-live-entrys-head-gives-that-entry-back`). The
/// submission that has the id of a submit already is given back whatever became
/// of it.
pub fn given_back(line: &Line, submit: &Submit) -> Option<Vec<u64>> {
    if let Some(id) = submit.by_id.and_then(|by_id| by_id.there) {
        return Some(vec![id]);
    }
    let live = submit
        .heads
        .iter()
        .map(|head| {
            line.subs.values().find(|s| {
                same_submitter(line, &s.from, &head.session.from)
                    && s.head == head.submitted.head
                    && !s.state.is_out()
                    && s.after == submit.after
                    && s.priority == submit.priority
                    && s.drive == submit.drive
                    && s.subject == head.subject.as_deref().map(crate::told::title)
                    && same_ask(line, s.id, head)
            })
        })
        .collect::<Option<Vec<&Submission>>>()?;
    if live.len() > 1 {
        let act = live[0].act?;
        let held = line.subs.values().filter(|s| s.act == Some(act)).count();
        if live.iter().any(|s| s.act != Some(act)) || held != live.len() {
            return None;
        }
    }
    Some(live.into_iter().map(|s| s.id).collect())
}

/// Where the branch's events are named, they say of a submitter its work and
/// its agent, and nothing of the place on its own computer.
fn same_submitter(line: &Line, one: &Submitter, other: &Submitter) -> bool {
    match line.doc.named.lead.is_some() || !line.doc.named.waiting.is_empty() {
        true => one.worktree == other.worktree && one.agent == other.agent,
        false => one == other,
    }
}

/// Where the branch's events are named, an ask of another launch or lease is a
/// submission of its own, and so is one whose earlier submission is on its way
/// out. So each id that a submitter holds gets an end in the log.
fn same_ask(line: &Line, submission: u64, head: &Head) -> bool {
    let waiting = line.doc.named.waiting.get(&submission);
    waiting.is_none_or(|w| {
        // Work is submitted here to land on its verdict.
        w.launch == head.launch && w.lease == head.lease && !w.owed() && !w.manual
    })
}

/// Take the heads of `submit` into the queue as one act, or none of them,
/// each in place of the earlier submissions of its work
/// (`a-new-submission-from-a-place-withdraws-its-earlier-entry`).
pub(super) fn submit(draft: &mut Draft, submit: &Submit) -> Result<(), Refusal> {
    submit.read.check(&draft.line)?;
    let refused = refused(&draft.line, submit);
    if !refused.is_empty() {
        return Err(Refusal::Submit(refused));
    }
    if given_back(&draft.line, submit).is_some() {
        return Ok(());
    }
    draft.numbers_from(submit.starts, submit.heads[0].number);
    let group = (submit.heads.len() > 1).then(|| submit.heads[0].number);
    for head in &submit.heads {
        let work = &head.session.from.worktree;
        let attempt = draft.line.from_worktree(work) as u32 + 1;
        // The lead answers for each that waits. One that was sent back has its
        // end.
        let withdrawn = draft.line.sent_back(work);
        for submission in withdrawn {
            draft.change(Change::Withdrawn {
                submission,
                by: "resubmission".into(),
                handed_over_to: None,
            });
        }
        draft.change(Change::Submitted(Box::new(NewSubmission {
            submission: head.number,
            id: head.id.clone(),
            launch: head.launch.clone(),
            lease: head.lease,
            launch_event: head.launch_event,
            head: head.submitted.head.clone(),
            from: head.session.from.clone(),
            attempt,
            after: submit.after.clone(),
            priority: submit.priority,
            subject: head.subject.clone(),
            group,
            trace: submit.trace.clone(),
            span: head.span.clone(),
            drive: submit.drive.clone(),
            takes: takes_in(&draft.line, &head.session.from),
        })));
        draft.came(head.number, submit.heads.len());
    }
    if draft.named() {
        super::landing::answer_if_leads(draft);
        return Ok(());
    }
    drop_left_landing(draft);
    Ok(())
}

/// The branch whose landing a submission `from` there takes in: the one that
/// the branch of `line` was made from, where a caller names it.
pub(crate) fn takes_in(line: &Line, from: &sluice_seams::Submitter) -> Option<String> {
    let base = line.doc.made_from.as_ref()?;
    (from.by_name() && from.worktree == *base).then(|| base.clone())
}

/// Change what a submission waits for or its priority, until it is under
/// test.
pub(super) fn amend(draft: &mut Draft, amend: &Amend) -> Result<(), Refusal> {
    let id = amend.submission;
    let refuse = |why| Err(Refusal::Amend(id, why));
    let live = draft.line.subs.get(&id);
    let Some(s) = live.or(amend.finished.as_ref()) else {
        return refuse(AmendRefusal::NoSuchSubmission(Vec::new()));
    };
    if !amend.by.may_change(s) {
        return refuse(AmendRefusal::NotYours);
    }
    if live.is_none() || s.state.is_out() || s.state == State::Landing {
        return refuse(AmendRefusal::NotQueued(s.state));
    }
    if under_test(&draft.line, id) {
        return refuse(AmendRefusal::UnderTest);
    }
    let after = amend.after.clone().unwrap_or_else(|| s.after.clone());
    let priority = amend.priority.unwrap_or(s.priority);
    let unknown: Vec<u64> = amend
        .after
        .iter()
        .flatten()
        .copied()
        .filter(|a| !draft.line.has(*a) || *a == id)
        .collect();
    if !unknown.is_empty() {
        return refuse(AmendRefusal::UnknownAfter(unknown));
    }
    if draft.named() {
        draft.change(Change::ReorderAsked {
            submission: id,
            by: amend.by.word(),
            after: amend.after.clone(),
            priority: amend.priority,
        });
        super::landing::answer_if_leads(draft);
        return Ok(());
    }
    draft.change(Change::Amended {
        submission: id,
        after,
        priority,
    });
    Ok(())
}

impl Draft {
    /// The submission `number`, which this decision made with as many as
    /// `together`, waits as the others of the log do.
    pub(super) fn came(&mut self, number: u64, together: usize) {
        if !self.named() {
            return;
        }
        let new = self.changes.iter().rev().find_map(|change| match change {
            Change::Submitted(new) if new.submission == number => Some(new.clone()),
            _ => None,
        });
        let Some(new) = new else {
            return;
        };
        let group = new.group.map(|first| first.to_string());
        let came = super::log::Came {
            number,
            id: &new.id,
            launch: new.launch.as_deref(),
            lease: new.lease,
            launched: new.drive.as_deref().zip(new.launch_event),
            group: group.as_deref().map(|group| (group, together)),
            unknown: Vec::new(),
        };
        super::log::came(&mut self.line, came);
    }

    /// The submissions of the repository are counted from `first` on, where no
    /// store counted them before.
    pub(super) fn numbers_from(&mut self, starts: bool, first: u64) {
        if starts && self.named() {
            self.change(Change::NumbersStarted { first });
        }
    }

    /// The answer to each request to change the order of `submission`: what
    /// is under test keeps its place.
    pub(super) fn reorder(&mut self, submission: u64) {
        let waiting = self.line.doc.named.waiting.get(&submission);
        let asked = waiting.map(|w| w.reorder.clone()).unwrap_or_default();
        for asked in asked {
            let Some(s) = self.line.subs.get(&submission) else {
                return;
            };
            let why = if under_test(&self.line, submission) {
                Some("it is under test".to_string())
            } else if !asked.unknown.is_empty() {
                let unknown = asked.unknown.join(", ");
                Some(format!("this branch never had {unknown}"))
            } else {
                None
            };
            let change = match why {
                Some(why) => Change::ReorderRefused {
                    submission,
                    why: Words::of(&why),
                },
                None => Change::Amended {
                    submission,
                    after: asked.after.clone().unwrap_or_else(|| s.after.clone()),
                    priority: asked.priority.unwrap_or(s.priority),
                },
            };
            self.change(change);
        }
    }
}

/// Take a submission out of the queue. One that was withdrawn already is
/// left as it is: asking again changes nothing
/// (`an-entry-leaves-only-by-landing-withdrawal-or-a-bound-the-policy-states`).
pub(super) fn withdraw(draft: &mut Draft, withdraw: &Withdraw) -> Result<(), Refusal> {
    let id = withdraw.submission;
    let refuse = |why| Err(Refusal::Withdraw(id, why));
    let live = draft.line.subs.get(&id);
    let Some(s) = live.or(withdraw.finished.as_ref()) else {
        return refuse(WithdrawRefusal::NoSuchSubmission(Vec::new()));
    };
    if !withdraw.by.may_change(s) {
        return refuse(WithdrawRefusal::NotYours);
    }
    if s.state == State::Withdrawn {
        return Ok(());
    }
    // Where the events are named, a request for work that lands is answered
    // once the landing ends.
    let lands = s.state == State::Landing && !draft.named();
    if live.is_none() || s.state.is_final() || lands {
        return refuse(WithdrawRefusal::Final(s.state));
    }
    if draft.named() {
        // Asked for already, it only waits for its answer.
        let waiting = draft.line.doc.named.waiting.get(&id);
        let own = draft.line.own.waiting.iter();
        let of = waiting.map(|w| w.id.clone());
        let mut out = own.filter_map(|e| match e {
            sluice_events::Event::WithdrawalRequested(e) => Some(&e.submission_id),
            _ => None,
        });
        let asked = waiting.is_some_and(|w| w.asked_out.is_some())
            || of.is_some_and(|of| out.any(|id| *id == of));
        if !asked {
            draft.change(Change::WithdrawalAsked {
                submission: id,
                by: withdraw.by.word(),
            });
        }
        if draft
            .line
            .subs
            .get(&id)
            .is_some_and(|s| s.state.is_sent_back())
        {
            draft.change(Change::Withdrawn {
                submission: id,
                by: withdraw.by.word(),
                handed_over_to: None,
            });
        }
        super::landing::answer_if_leads(draft);
        return Ok(());
    }
    draft.change(Change::Withdrawn {
        submission: id,
        by: withdraw.by.word(),
        handed_over_to: None,
    });
    drop_left_landing(draft);
    Ok(())
}

/// A landing that the forge refused goes with the first of its submissions
/// that left the queue, so that nothing pushes it, and the rest are formed
/// again
/// (`a-landing-the-forge-refused-is-held-with-its-words-for-its-submitters`).
pub(super) fn drop_left_landing(draft: &mut Draft) {
    if draft.line.left_landing().is_some() {
        draft.change(Change::LandingDropped(WhyDropped::Left));
    }
}

/// Whether a combination under test or judged on the branch's revision holds
/// the submission `id`, which fixes its order.
fn under_test(line: &Line, id: u64) -> bool {
    line.doc.candidates.iter().any(|c| {
        Some(&c.on) == line.doc.base.as_ref() && c.state.pins() && c.submissions.contains(&id)
    })
}
