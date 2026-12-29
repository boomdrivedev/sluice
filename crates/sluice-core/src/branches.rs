//! sluice makes and removes the branches it lands on, at the operator's or
//! a planner's asking. Neither is a landing: no commit is written, no
//! verdict recorded and no gate's checks read
//! (`making-or-removing-a-branch-is-no-landing`). Each takes the branch's
//! lock, so no step acts on it meanwhile, and each is one move from the
//! revision it expects, refused when the branch was elsewhere and never
//! retried blind (`a-branch-moves-only-from-the-revision-it-expects`).
//!
//! A branch whose work ended can hold a name that a new one needs. It is
//! moved aside to `ended/<name>` with every commit on it, unless something
//! still uses it.
//!
//! The operator accepts the revision a held branch is read at, under the
//! same lock; it moves nothing
//! (`a-round-forms-nothing-on-a-revision-that-lacks-the-last-landing`).

use std::cell::RefCell;

use anyhow::{bail, Result};
use sluice_seams::{Holder, Landed, Moved, Rev};

use crate::acts::{self, Aside};
use crate::line::Line;
use crate::machine::facts::{Accept, Made};
use crate::machine::lead::Next;
use crate::machine::Request;
use crate::{LeadMoved, Sluice};

/// Why a branch was not made
/// (`sluice-makes-a-branch-only-from-a-branch-it-lands-on`).
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum MakeRefusal {
    /// Another step holds the branch's lock.
    Busy,
    /// The branch to make it from does not exist.
    NoFrom,
    /// The branch to make it from is no branch sluice lands on.
    FromNotManaged,
    /// The policy at the revision it would start at gives it no gate.
    NotManaged,
    /// Its records hold entries still in a chain.
    Queued(Vec<u64>),
    /// It is present, at this revision.
    Present(Option<Rev>),
    /// Another host leads the branch of this name, and alone makes it.
    Led(Holder),
}

/// Why a branch was not removed
/// (`sluice-removes-a-branch-only-once-its-work-landed-elsewhere`).
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum RemoveRefusal {
    /// Another step holds the branch's lock.
    Busy,
    /// There is no such branch.
    Absent,
    /// The branch its work landed into does not exist.
    NoInto,
    /// Entries on it are still in a chain.
    Queued(Vec<u64>),
    /// A landing on it was left unrecorded: the next round settles it.
    LandingUnfinished,
    /// The branch named does not hold its work.
    NotLanded(Rev),
    /// It moved after it was read.
    Elsewhere(Option<Rev>),
    /// Another host leads it, and alone removes it.
    Led(Holder),
}

/// What uses a branch, so that it keeps its name.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum InUse {
    /// These submissions of it are open.
    Submissions(Vec<u64>),
    /// The worktree at this path has it checked out.
    Worktree(String),
    /// This other host leads it, and lives as far as this host knows.
    Led(String),
}

/// Why a branch was not moved aside.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum AsideRefusal {
    /// Another step holds the branch's lock.
    Busy,
    /// There is no such branch.
    Absent,
    /// Something uses it.
    InUse(InUse),
    /// A landing on it was left unrecorded: the next round settles it.
    LandingUnfinished,
    /// This host, which another led the branch before, cannot lead it: its
    /// policy does not list the key that this host signs with.
    NotAccepted,
    /// It moved after it was read.
    Elsewhere(Option<Rev>),
}

/// Who leads a branch beside this host.
enum OtherLead {
    /// Nobody does.
    Nobody,
    /// This host does, and it lives as far as this one knows.
    Lives(String),
    /// Its lead ref names this one, which wrote nothing for the lease.
    Lapsed(Holder),
}

/// What one try to move a branch aside came to.
enum Tried {
    /// Its answer.
    Came(Result<Aside, AsideRefusal>),
    /// Its lead ref names a lapsed lead, whose lead is taken first.
    Lapsed(Holder),
}

/// A revision the operator accepted as a held branch's, and the landing
/// it lacked.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Acceptance {
    pub revision: Rev,
    pub lacked: Rev,
}

/// Why a revision was not accepted.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum AcceptRefusal {
    /// Another step holds the branch's lock.
    Busy,
    /// There is no such branch.
    Absent,
    /// Its reading and its records agree: it is not held. It reads this.
    NotHeld(Rev),
    /// It is held at `held`, and reads `read`: the revision given is not
    /// both.
    NotHeldAt { held: Rev, read: Rev },
}

/// Whether `given` names `rev`: all of it, or a prefix of seven hex
/// digits or more, as git takes one.
fn names(given: &str, rev: &Rev) -> bool {
    let given = given.to_ascii_lowercase();
    given.len() >= 7
        && given.chars().all(|c| c.is_ascii_hexdigit())
        && rev.as_str().starts_with(&given)
}

impl Sluice<'_> {
    /// Record the operator's acceptance, by `sluice branch accept`, of
    /// `revision`, the one `branch` is held at and still read at, as the
    /// landing it stands on: every later read must contain it, and the
    /// next round forms on it
    /// (`a-round-forms-nothing-on-a-revision-that-lacks-the-last-landing`).
    /// It moves no branch and touches no candidate.
    pub fn accept_branch(
        &self,
        branch: &str,
        revision: &str,
    ) -> Result<Result<Acceptance, AcceptRefusal>> {
        let Some(_lock) = self.seams.state.lock(branch)? else {
            return Ok(Err(AcceptRefusal::Busy));
        };
        let Some(read) = self.seams.branch.fetch(branch)? else {
            return Ok(Err(AcceptRefusal::Absent));
        };
        // A refusal writes nothing, not even records for a branch that has
        // none.
        let Some(hold) = self.read_line(branch)?.doc.held else {
            return Ok(Err(AcceptRefusal::NotHeld(read)));
        };
        if hold.read != read || !names(revision, &read) {
            return Ok(Err(AcceptRefusal::NotHeldAt {
                held: hold.read,
                read,
            }));
        }
        let now = self.now();
        self.update(branch, |l| {
            let accept = Accept {
                revision: read.clone(),
                lacked: hold.lacks.clone(),
                by: crate::ops::Requester::Operator.word(),
            };
            self.settle(l, &now, Request::Accept(accept))?;
            Ok(())
        })?;
        Ok(Ok(Acceptance {
            revision: read,
            lacked: hold.lacks,
        }))
    }

    /// Make `branch` at `from`'s current revision, when the policy there
    /// gives it a gate and its records hold nothing still queued
    /// (`sluice-makes-a-branch-only-from-a-branch-it-lands-on`); that
    /// revision is the one its reads must contain, and `from` the branch it
    /// was made from, which it follows
    /// (`sluice-takes-each-landing-into-each-branch-that-follows-its-base@19c074ecf19a`).
    pub fn make_branch(&self, branch: &str, from: &str) -> Result<Result<Rev, MakeRefusal>> {
        let Some(_lock) = self.seams.state.lock(branch)? else {
            return Ok(Err(MakeRefusal::Busy));
        };
        if let Err(lead) = self.finish_aside(branch)? {
            return Ok(Err(MakeRefusal::Led(lead)));
        }
        // Git and gix both take making a branch at the revision it already
        // holds as done, so a branch present is refused before the move;
        // the move's own expectation refuses one made since.
        if let Some(found) = self.seams.branch.fetch(branch)? {
            return Ok(Err(MakeRefusal::Present(Some(found))));
        }
        // One there in another spelling is the ref that a making would move.
        if let Some(there) = self.seams.branch.spelled(branch)? {
            let found = self.seams.branch.held(&there)?;
            return Ok(Err(MakeRefusal::Present(found)));
        }
        let Some(at) = self.seams.branch.fetch(from)? else {
            return Ok(Err(MakeRefusal::NoFrom));
        };
        if self.rules_at(from, &at)?.is_none() {
            return Ok(Err(MakeRefusal::FromNotManaged));
        }
        if self.rules_at(branch, &at)?.is_none() {
            return Ok(Err(MakeRefusal::NotManaged));
        }
        self.seams.state.makes(branch, &at)?;
        let queued = self.in_chain(branch)?;
        if !queued.is_empty() {
            return Ok(Err(MakeRefusal::Queued(queued)));
        }
        if let Err(lead) = self.lead_for(branch)? {
            return Ok(Err(MakeRefusal::Led(lead)));
        }
        Ok(match self.push_new(branch, &at)? {
            Moved::Moved => {
                // It stands on the revision it was made at until its first
                // landing, whatever a branch of its name removed before
                // had landed.
                self.update(branch, |l| {
                    let made = Made {
                        from: from.to_string(),
                        at: at.clone(),
                    };
                    self.settle(l, &self.now(), Request::Made(made))?;
                    Ok(())
                })?;
                Ok(at)
            }
            Moved::Elsewhere(found) => Err(MakeRefusal::Present(found)),
            // The forge refused the branch's making.
            Moved::Refused(words) => bail!("the forge refused making {branch}: {words}"),
        })
    }

    /// Remove `branch` from the revision read, when nothing on it is still
    /// in a chain, no landing on it is unrecorded, and `into` holds its
    /// work: `into`'s current revision contains the one read, or the branch
    /// is over for it ([`Sluice::over`])
    /// (`sluice-removes-a-branch-only-once-its-work-landed-elsewhere`). Its
    /// records stay.
    pub fn remove_branch(&self, branch: &str, into: &str) -> Result<Result<Rev, RemoveRefusal>> {
        let Some(_lock) = self.seams.state.lock(branch)? else {
            return Ok(Err(RemoveRefusal::Busy));
        };
        let mut line = self.read_line(branch)?;
        let mut found = self.seams.branch.fetch(branch)?;
        // Its queue is the one of the name that it is held under.
        if self.seams.branch.spelled(branch)?.is_some() {
            return Ok(Err(RemoveRefusal::Absent));
        }
        if found.is_none() && line.own.on_remote {
            // This clone may never have had a ref of it.
            let asked = self.seams.branch.ask_every_remote();
            found = self.seams.branch.fetch(branch)?;
            // A remote that refused may be the one that has it.
            if found.is_none() {
                asked?;
            }
            line = self.read_line(branch)?;
        }
        let Some(tip) = found else {
            // It went, and whoever removed it stopped before that was said.
            let Some(tip) = line
                .doc
                .base
                .clone()
                .or(line.doc.landed.clone())
                .filter(|_| open_of(&line).is_empty())
            else {
                return Ok(Err(RemoveRefusal::Absent));
            };
            if let Err(lead) = self.lead_for(branch)? {
                return Ok(Err(RemoveRefusal::Led(lead)));
            }
            self.note_removed(branch, &tip)?;
            return Ok(Ok(tip));
        };
        if line.doc.landing.is_some() {
            return Ok(Err(RemoveRefusal::LandingUnfinished));
        }
        let queued = self.in_chain(branch)?;
        if !queued.is_empty() {
            return Ok(Err(RemoveRefusal::Queued(queued)));
        }
        let Some(target) = self.seams.branch.fetch(into)? else {
            return Ok(Err(RemoveRefusal::NoInto));
        };
        if !self.seams.branch.contains(&target, &tip)? && !self.over(&line, &tip, into, &target)? {
            return Ok(Err(RemoveRefusal::NotLanded(tip)));
        }
        let line = match self.lead_for(branch)? {
            Ok(line) => line,
            Err(lead) => return Ok(Err(RemoveRefusal::Led(lead))),
        };
        Ok(
            match self.push_moved(
                branch,
                self.seams.branch.remove(branch, &self.holder(&line), &tip),
            )? {
                Landed::Moved => {
                    self.note_removed(branch, &tip)?;
                    Ok(tip)
                }
                Landed::Elsewhere(found) => Err(RemoveRefusal::Elsewhere(found)),
                Landed::Lost(Some(lead)) => Err(RemoveRefusal::Led(lead)),
                Landed::Lost(None) => bail!("{branch}'s lead ref went while {branch} was removed"),
                // It can still arrive, and changes nothing in a new term.
                Landed::Unanswered(words) => {
                    self.update(branch, |l| {
                        let above = l.doc.take;
                        self.settle(l, &self.now(), Request::TakeLead { above })?;
                        Ok(())
                    })?;
                    bail!("removing {branch}: {words}")
                }
                // The forge refused the branch's removal.
                Landed::Refused(words) => bail!("the forge refused removing {branch}: {words}"),
            },
        )
    }

    /// Say that `branch` was removed at `tip`.
    fn note_removed(&self, branch: &str, tip: &Rev) -> Result<()> {
        self.update(branch, |l| {
            self.settle(l, &self.now(), Request::Removed(Some(tip.clone())))?;
            Ok(())
        })
    }

    /// Move `branch`, whose work ended, aside to `ended/<branch>`, or to that
    /// name with the first free number after it, with every commit on it. It
    /// moves where it is kept, on its remote in one push. Its records say so
    /// once it is known to have moved. A move that stopped on the way is gone
    /// on with by the same call.
    pub fn set_aside_branch(&self, branch: &str) -> Result<Result<Aside, AsideRefusal>> {
        let lapsed = match self.try_aside(branch)? {
            Tried::Came(came) => return Ok(came),
            Tried::Lapsed(lead) => lead,
        };
        let led = |lead: Holder| Ok(Err(AsideRefusal::InUse(InUse::Led(lead.host))));
        match self.move_lead(branch, &lapsed)? {
            LeadMoved::Here { .. } | LeadMoved::Held(None) => {}
            LeadMoved::Held(Some(lead)) => return led(lead),
            LeadMoved::NotAccepted => return Ok(Err(AsideRefusal::NotAccepted)),
        }
        match self.try_aside(branch)? {
            Tried::Came(came) => Ok(came),
            Tried::Lapsed(lead) => led(lead),
        }
    }

    fn try_aside(&self, branch: &str) -> Result<Tried> {
        let refused = |why| Ok(Tried::Came(Err(why)));
        let Some(_lock) = self.seams.state.lock(branch)? else {
            return refused(AsideRefusal::Busy);
        };
        match self.finish_aside(branch)? {
            Ok(None) => {}
            Ok(Some(aside)) => return Ok(Tried::Came(Ok(aside))),
            Err(lead) => return refused(AsideRefusal::InUse(InUse::Led(lead.host))),
        }
        let Some(tip) = self.seams.branch.fetch(branch)? else {
            return refused(AsideRefusal::Absent);
        };
        // Its queue is the one of the name that it is held under.
        if self.seams.branch.spelled(branch)?.is_some() {
            return refused(AsideRefusal::Absent);
        }
        let line = self.read_line(branch)?;
        if let Some(used) = self.used_here(&line)? {
            return refused(AsideRefusal::InUse(used));
        }
        if line.doc.landing.is_some() {
            return refused(AsideRefusal::LandingUnfinished);
        }
        match self.other_lead(&line)? {
            OtherLead::Nobody => {}
            OtherLead::Lives(host) => return refused(AsideRefusal::InUse(InUse::Led(host))),
            OtherLead::Lapsed(lead) => return Ok(Tried::Lapsed(lead)),
        }
        match self.lead_for(branch)? {
            Ok(line) => self.move_aside(&line, tip).map(Tried::Came),
            Err(lead) => refused(AsideRefusal::InUse(InUse::Led(lead.host))),
        }
    }

    /// Move `line`'s branch, which nothing uses, from `tip` to a free name.
    fn move_aside(&self, line: &Line, tip: Rev) -> Result<Result<Aside, AsideRefusal>> {
        let branch = line.branch.as_str();
        let by = self.holder(line);
        let aside = Aside {
            to: self.free_name(branch)?,
            at: tip,
        };
        let moved = RefCell::new(None);
        self.act(branch, &acts::set_aside(branch, &aside), &|| {
            let refs = self.seams.branch;
            let answer = refs.set_aside(branch, &aside.to, &by, &aside.at);
            let landed = self.push_moved(branch, answer)?;
            let came = acts::came_of(&landed);
            *moved.borrow_mut() = Some(landed);
            Ok(came)
        })?;
        Ok(match moved.into_inner() {
            Some(Landed::Moved) => Ok(aside),
            Some(Landed::Elsewhere(found)) => Err(AsideRefusal::Elsewhere(found)),
            Some(Landed::Lost(Some(lead))) => Err(AsideRefusal::InUse(InUse::Led(lead.host))),
            Some(Landed::Lost(None)) => {
                bail!("{branch}'s lead ref went while {branch} was moved aside")
            }
            Some(Landed::Unanswered(words)) => bail!("moving {branch} aside: {words}"),
            Some(Landed::Refused(words)) => {
                bail!("the forge refused moving {branch} aside: {words}")
            }
            None => bail!("the move of {branch} aside was not made; ask again"),
        })
    }

    /// The first name for `branch` moved aside that no branch here or on a
    /// remote has.
    fn free_name(&self, branch: &str) -> Result<String> {
        let first = format!("ended/{branch}");
        let mut name = first.clone();
        let mut number = 2;
        let taken = |name: &str| -> Result<bool> {
            let refs = self.seams.branch;
            Ok(!refs.revisions_of(name)?.is_empty() || refs.spelled(name)?.is_some())
        };
        while taken(&name)? {
            name = format!("{first}-{number}");
            number += 1;
        }
        Ok(name)
    }

    /// What uses `branch`, so that it keeps its name; none where it can be
    /// moved aside. Its remote is read as last asked.
    pub fn in_use(&self, branch: &str) -> Result<Option<InUse>> {
        let line = self.read_line(branch)?;
        if let Some(used) = self.used_here(&line)? {
            return Ok(Some(used));
        }
        Ok(match self.other_lead(&line)? {
            OtherLead::Lives(host) => Some(InUse::Led(host)),
            OtherLead::Nobody | OtherLead::Lapsed(_) => None,
        })
    }

    /// The open submissions of `line`'s branch, else a worktree on it.
    fn used_here(&self, line: &Line) -> Result<Option<InUse>> {
        let open = open_of(line);
        if !open.is_empty() {
            return Ok(Some(InUse::Submissions(open)));
        }
        let worktrees = self.seams.checkout.checked_out()?;
        let on = worktrees.into_iter().find(|w| w.branch == line.branch);
        Ok(on.map(|w| InUse::Worktree(w.worktree.display().to_string())))
    }

    /// Who leads `line`'s branch beside this host, by its lead ref as last
    /// asked for and by its records. A lead lives until this host saw it write
    /// nothing for the lease
    /// (`a-taker-measures-the-lease-by-its-own-observation`), and one whose
    /// store does not sync with this host's lives as far as this host knows.
    fn other_lead(&self, line: &Line) -> Result<OtherLead> {
        let branch = line.branch.as_str();
        if self.seams.branch.remote(branch)?.is_none() {
            return Ok(OtherLead::Nobody);
        }
        let own = self.client();
        let named = self.seams.branch.lead(branch)?;
        let named = named.filter(|lead| lead.client != own);
        let recorded = line.doc.lead.clone().filter(|l| *l != self.peer.name);
        let Some(host) = named.as_ref().map(|lead| lead.host.clone()).or(recorded) else {
            return Ok(OtherLead::Nobody);
        };
        if self.led_elsewhere(line)?.is_some() || self.sight(line)?.next() != Next::Takes {
            return Ok(OtherLead::Lives(host));
        }
        Ok(named.map_or(OtherLead::Nobody, OtherLead::Lapsed))
    }

    /// `branch` once this process leads it, which each act of a person on the
    /// branch itself needs; else who does.
    pub(crate) fn lead_for(&self, branch: &str) -> Result<Result<Line, Holder>> {
        let line = self.read_line(branch)?;
        let may = self.leads_now(&line) || self.sight(&line)?.next() == Next::Takes;
        if let Some(tip) = self.seams.branch.held(branch)?.filter(|_| may) {
            if !self.may_lead(&line, &tip, self.signs()?.as_ref())? {
                bail!(
                    "{branch}'s policy at {} trusts no key that this host signs with, so this \
                     host may not lead the branch",
                    tip.short()
                );
            }
        }
        let recorded = line.doc.lead.clone().filter(|l| *l != self.peer.name);
        let recorded = recorded.map(|host| Holder {
            client: String::new(),
            host,
            take: line.doc.take,
        });
        let line = match may && !self.leads_now(&line) {
            true => self.may_take(branch)?,
            false => may.then_some(line),
        };
        if let Some(line) = line {
            if self.leads(branch, line)? {
                return Ok(Ok(self.read_line(branch)?));
            }
        }
        let own = self.client();
        let named = self.seams.branch.lead(branch)?;
        match named.filter(|lead| lead.client != own).or(recorded) {
            Some(lead) => Ok(Err(lead)),
            None => bail!("this host does not lead {branch} yet; ask again"),
        }
    }

    /// The entries on `branch` still in a chain.
    fn in_chain(&self, branch: &str) -> Result<Vec<u64>> {
        Ok(open_of(&self.read_line(branch)?))
    }
}

/// The submissions of `line` still in a chain: neither landed, withdrawn,
/// blamed nor conflicting.
fn open_of(line: &Line) -> Vec<u64> {
    let open = line.subs.values().filter(|s| !s.state.is_out());
    open.map(|s| s.id).collect()
}

#[cfg(test)]
mod tests {
    use chrono::{DateTime, TimeZone, Utc};
    use sluice_fakes::Fakes;

    use crate::policy::POLICY_PATH;
    use crate::{Clock, Seams, Sluice};

    struct Noon;

    impl Clock for Noon {
        fn now(&self) -> DateTime<Utc> {
            Utc.with_ymd_and_hms(2026, 12, 14, 12, 0, 0).unwrap()
        }
    }

    /// A sluice of this crate over the fakes.
    fn sluice(f: &Fakes) -> Sluice<'_> {
        let seams = Seams {
            checkout: &f.checkout,
            tests: &f.tests,
            branch: &f.branch,
            driver: &f.driver,
            state: &f.state,
            deliveries: &f.deliveries,
            approvals: &f.approvals,
            quarantine: &sluice_seams::NoQuarantine,
        };
        Sluice::new(seams, &Noon)
    }

    /// A policy giving `main`, `release` and every bolt a gate.
    const POLICY: &str = "[branches.main]\n\n[branches.release]\n\n[branches.\"bolt/*\"]\n";

    /// `sluice-takes-each-landing-into-each-branch-that-follows-its-base@19c074ecf19a`:
    /// a branch's records name the branch it was made from, in the write
    /// that sets the revision it stands on; removed and made again from
    /// another, they name that one.
    #[test]
    fn a_branch_made_from_another_records_it() {
        let f = Fakes::new();
        let main = f.world.init("main", &[(POLICY_PATH, POLICY)]);
        f.world.set_branch("release", &main);
        let s = sluice(&f);
        assert_eq!(s.make_branch("bolt/x", "main").unwrap(), Ok(main.clone()));
        let doc = s.read_line("bolt/x").unwrap().doc;
        assert_eq!(doc.made_from.as_deref(), Some("main"));
        assert_eq!(doc.landed.as_ref(), Some(&main));
        assert_eq!(s.remove_branch("bolt/x", "main").unwrap(), Ok(main.clone()));
        assert_eq!(s.make_branch("bolt/x", "release").unwrap(), Ok(main));
        let doc = s.read_line("bolt/x").unwrap().doc;
        assert_eq!(doc.made_from.as_deref(), Some("release"));
    }
}
