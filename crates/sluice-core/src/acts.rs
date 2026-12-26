//! The acts outside a branch's queue, from the side of whoever wants one
//! made: its beginning is an event that stands before it is made, and its
//! end is an event too
//! (`an-act-with-no-recorded-end-is-looked-at-before-it-is-repeated@a7a4a351f5bc`).
//! What it means for the branch, such as that work landed, is decided after
//! it on what the outside then holds.

use anyhow::Result;
use sluice_seams::{ActCame, ActKind, ActResult, Hand, Landed, Looked, OpenAct, Rev};

use crate::machine::act::Begin;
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
    let mut parts = act.target.split(' ').skip(1);
    let to = parts.next()?.strip_prefix("refs/heads/")?;
    let at = parts.next().filter(|_| act.kind == ActKind::PushRef)?;
    Some(Aside {
        to: to.into(),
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
    /// An act needs what its asker holds, who makes it again.
    fn run(&self, _: &OpenAct) -> Result<ActCame> {
        Ok(ActCame::failed("nothing asks for it as it was begun"))
    }

    fn look(&self, act: &OpenAct) -> Result<Looked> {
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

    /// Whether a move aside of `branch` has no recorded end.
    pub(crate) fn moves_aside(&self, branch: &str) -> Result<bool> {
        let open = self.read_line(branch)?.doc.open_acts;
        Ok(open.iter().any(|act| aside_of(act).is_some()))
    }

    /// Finish the move aside of `branch` that a stopped process left with no
    /// recorded end: what it came to where it happened, and none where it did
    /// not or no such move is open.
    pub(crate) fn finish_aside(&self, branch: &str) -> Result<Option<Aside>> {
        let open = self.read_line(branch)?.doc.open_acts;
        match open.iter().find(|act| aside_of(act).is_some()) {
            Some(act) => self.finish_act(branch, act),
            None => Ok(None),
        }
    }

    /// Finish one act that was left open. A move aside that happened is said
    /// of the branch too, and is the answer.
    fn finish_act(&self, branch: &str, act: &OpenAct) -> Result<Option<Aside>> {
        let left = Left {
            sluice: self,
            branch,
        };
        self.seams.state.work(branch, act, &left)?;
        let Some(aside) = aside_of(act) else {
            return Ok(None);
        };
        if !self.stands_aside(branch, &aside)? {
            return Ok(None);
        }
        self.note_aside(branch, &aside)?;
        Ok(Some(aside))
    }

    /// Whether `branch` is gone from its name and stands as `aside` says.
    fn stands_aside(&self, branch: &str, aside: &Aside) -> Result<bool> {
        let refs = self.seams.branch;
        refs.ask(branch)?;
        Ok(refs.held(branch)?.is_none() && refs.revisions_of(&aside.to)?.contains(&aside.at))
    }

    /// Say that `branch` stands aside, once it is known to.
    pub(crate) fn note_aside(&self, branch: &str, aside: &Aside) -> Result<()> {
        let to = format!("refs/heads/{}", aside.to);
        self.update(branch, |l| {
            self.settle(l, &self.now(), Request::SetAside(to.clone()))?;
            Ok(())
        })
    }
}

/// Whether the act was done.
pub fn done(came: &ActCame) -> bool {
    came.result == ActResult::Done
}
