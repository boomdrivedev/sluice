//! The acts outside a branch's queue, from the side of whoever wants one
//! made: its beginning is an event that stands before it is made, and its
//! end is an event too
//! (`an-act-with-no-recorded-end-is-looked-at-before-it-is-repeated@a7a4a351f5bc`).
//! What it means for the branch, such as that work landed, is decided after
//! it on what the outside then holds.

use anyhow::Result;
use sluice_seams::{ActCame, ActKind, ActResult, Hand, Holder, Landed, Looked, OpenAct, Rev};

use crate::machine::act::{set_aside_to, Begin};
use crate::machine::Request;
use crate::Sluice;

/// What makes one act that its asker holds everything for.
struct Made<'a> {
    make: &'a dyn Fn() -> Result<ActCame>,
}

impl Hand for Made<'_> {
    fn run(&self, _: &OpenAct) -> Result<ActCame> {
        (self.make)()
    }

    /// The asker looks before it asks, so an act of the same target that is
    /// open here is one that stopped, and its asker makes it again.
    fn look(&self, _: &OpenAct) -> Result<Looked> {
        Ok(Looked::Unknown(
            "it stopped before its end was known, and is made again as another act".into(),
        ))
    }
}

/// What finishes the acts that a stopped host left.
struct Left<'a, 'b> {
    sluice: &'a Sluice<'b>,
    branch: &'a str,
}

/// An old branch moved aside, so that its name is free.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Aside {
    /// The name that it has now.
    pub to: String,
    /// The commit that it is at.
    pub at: Rev,
}

/// The act that moves `branch` aside.
pub fn set_aside(branch: &str, aside: &Aside) -> Begin {
    let Aside { to, at } = aside;
    Begin {
        kind: ActKind::PushRef,
        target: format!("refs/heads/{branch} refs/heads/{to} {at}"),
    }
}

/// The move aside that `act` makes; none for any other act.
fn aside_of(act: &OpenAct) -> Option<Aside> {
    let to = set_aside_to(act)?;
    let (_, at) = act.target.rsplit_once(' ')?;
    Some(Aside {
        to: to.strip_prefix("refs/heads/")?.into(),
        at: Rev::new(at),
    })
}

/// What a move of a branch came to, as its act.
pub(crate) fn came_of(landed: &Landed) -> ActCame {
    match landed {
        Landed::Moved => ActCame::done(),
        Landed::Refused(words) => ActCame::failed(words.clone()),
        Landed::Elsewhere(Some(at)) => ActCame::failed(format!("the branch is at {at}")),
        Landed::Elsewhere(None) => ActCame::failed("the branch is not there"),
        Landed::Lost(_) => ActCame::failed("another host leads the branch, or none is named"),
        Landed::Unanswered(words) => ActCame::unknown(words.clone()),
    }
}

impl Hand for Left<'_, '_> {
    /// An act needs what its asker holds, who makes it again. So does the
    /// start of a pool's job, once the pool says that no job has its claim.
    fn run(&self, _: &OpenAct) -> Result<ActCame> {
        Ok(ActCame::failed("nothing asks for it as it was begun"))
    }

    fn look(&self, act: &OpenAct) -> Result<Looked> {
        if act.kind == ActKind::Dispatch && !self.sluice.has_job(self.branch, act)? {
            return Ok(Looked::NotDone);
        }
        let Some(aside) = aside_of(act) else {
            return Ok(Looked::Unknown(
                "it stopped before its end was known".into(),
            ));
        };
        Ok(match self.sluice.stands_aside(self.branch, &aside)? {
            true => Looked::Happened(ActCame::done()),
            false => Looked::NotDone,
        })
    }
}

impl Sluice<'_> {
    /// Make an act of `branch`: that it begins stands first, then `make`
    /// makes it, and then its end stands.
    pub fn act(
        &self,
        branch: &str,
        begin: &Begin,
        make: &dyn Fn() -> Result<ActCame>,
    ) -> Result<()> {
        let turned = self.turn(branch, |_| Ok(Request::Begin(begin.clone())))?;
        let line = match turned {
            Ok(turned) => turned.line,
            Err(refusal) => return crate::turns::not_its_own(branch, &refusal),
        };
        let mut open = line.doc.open_acts.iter();
        let act = open.find(|act| act.kind == begin.kind && act.target == begin.target);
        match act {
            Some(act) => self.seams.state.work(branch, act, &Made { make }),
            None => Ok(()),
        }
    }

    /// Finish each act of `branch`, which this host leads, that a stopped
    /// host left with no recorded end: each is looked at, and made only
    /// where it did not happen.
    pub(crate) fn finish_acts(&self, branch: &str) -> Result<()> {
        for act in &self.read_line(branch)?.doc.open_acts {
            self.finish_act(branch, act)?;
        }
        Ok(())
    }

    /// Finish the move aside of `branch` that a stopped process left with no
    /// recorded end: what it came to where it happened, and none where it did
    /// not or no such move is open. Its end is the lead's to say, so this
    /// process leads first; else who does.
    pub(crate) fn finish_aside(&self, branch: &str) -> Result<Result<Option<Aside>, Holder>> {
        let open = self.read_line(branch)?.doc.open_acts;
        let Some(act) = open.iter().find(|act| aside_of(act).is_some()) else {
            return Ok(Ok(None));
        };
        if let Err(lead) = self.lead_for(branch)? {
            return Ok(Err(lead));
        }
        self.finish_act(branch, act).map(Ok)
    }

    /// Finish one act that was left open. A move aside that happened is the
    /// answer.
    fn finish_act(&self, branch: &str, act: &OpenAct) -> Result<Option<Aside>> {
        let left = Left {
            sluice: self,
            branch,
        };
        self.seams.state.work(branch, act, &left)?;
        let Some(aside) = aside_of(act) else {
            return Ok(None);
        };
        let line = self.read_line(branch)?;
        let open = line.doc.open_acts.iter().any(|open| open.id == act.id);
        Ok((!open && self.stands_aside(branch, &aside)?).then_some(aside))
    }

    /// Whether `branch` is gone from its name and stands as `aside` says.
    fn stands_aside(&self, branch: &str, aside: &Aside) -> Result<bool> {
        let refs = self.seams.branch;
        refs.ask(branch)?;
        Ok(refs.held(branch)?.is_none() && refs.revisions_of(&aside.to)?.contains(&aside.at))
    }
}

/// Whether the act was done.
pub fn done(came: &ActCame) -> bool {
    came.result == ActResult::Done
}
