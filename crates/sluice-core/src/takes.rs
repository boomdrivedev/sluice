//! A branch sluice made from another follows it: each landing on the base
//! is taken into it, through its own queue and gate, with no agent and no
//! call to a remote beyond the landing's own
//! (`sluice-takes-each-landing-into-each-branch-that-follows-its-base@19c074ecf19a`,
//! `a-host-fetches-only-for-an-act-even-under-load@19964faff924`).

use std::collections::BTreeSet;

use anyhow::{Context, Result};
use sluice_seams::{Merges, Rev, Submitter};
use tracing::warn;

use crate::line::Line;
use crate::policy::Rules;
use crate::records::{
    finished_name, BranchDoc, Event, InStep, QueueStep, State, Submission, Withdrawal,
    SUBMISSION_SCHEMA,
};
use crate::Sluice;

/// What a write of a take came to.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Taken {
    /// Written, as this submission.
    Written(u64),
    /// Its branch holds it already: a take of the base at that head, or a
    /// revision every read of the branch must contain that holds the head.
    There,
    /// Another step holds the branch's lock: the take is still owed, and
    /// the base's next round writes it.
    Busy,
}

/// Whether `s` is a take of `base`: a submission by name of `base`, made by
/// sluice after a landing there or by a caller who named it
/// (`sluice-takes-each-landing-into-each-branch-that-follows-its-base@19c074ecf19a`).
pub(crate) fn is_take_of(s: &Submission, base: &str) -> bool {
    s.from.by_name() && s.from.head.as_deref() == Some(base)
}

/// Withdraw, `by` the word given, each take of `base` in `line` that is
/// queued or waiting and that no combination holds, leaving the one under
/// test as it is: the numbers withdrawn.
pub(crate) fn withdraw_waiting(line: &mut Line, base: &str, by: &str, now: &str) -> Vec<u64> {
    let held: BTreeSet<u64> = line
        .doc
        .candidates
        .iter()
        .flat_map(|c| c.submissions.iter().copied())
        .collect();
    let waiting: Vec<u64> = line
        .subs
        .values()
        .filter(|s| {
            is_take_of(s, base)
                && matches!(s.state, State::Queued | State::Waiting)
                && !held.contains(&s.id)
        })
        .map(|s| s.id)
        .collect();
    for old in &waiting {
        let s = line.sub_mut(*old);
        s.state = State::Withdrawn;
        s.withdrawn = Some(Withdrawal {
            by: by.into(),
            at: now.into(),
            handed_over_to: None,
        });
    }
    for old in &waiting {
        line.log(
            now,
            Event::Withdrawn {
                id: *old,
                by: by.into(),
                handed_over_to: None,
            },
        );
    }
    waiting
}

/// A take of a base that its branch holds open: neither landed, withdrawn,
/// blamed nor conflicting.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct OpenTake {
    /// Its number on the branch.
    pub id: u64,
    /// Its state, as `sluice status` says it.
    pub state: State,
}

/// The takes of `base` that `line` holds open: each take of `base` not out
/// of the queue, in the branch's order of submission. While one is open,
/// the branch's own submission to `base` is refused
/// (`a-branchs-submission-to-its-base-and-a-take-into-it-never-run-at-once@1b6be39ada65`).
pub(crate) fn open_takes(line: &Line, base: &str) -> Vec<OpenTake> {
    line.subs
        .values()
        .filter(|s| is_take_of(s, base) && !s.state.is_out())
        .map(|s| OpenTake {
            id: s.id,
            state: s.state,
        })
        .collect()
}

/// Whether `s` is `branch`'s own submission, however it was made: its head
/// is `branch`, by name, from a worktree on it, or by a pull request opened
/// from it. The takes' wait and their withdrawal at the landing both read
/// it
/// (`a-branchs-submission-to-its-base-and-a-take-into-it-never-run-at-once@1b6be39ada65`).
fn is_own_of(s: &Submission, branch: &str) -> bool {
    s.from.head.as_deref().unwrap_or(&s.from.worktree) == branch
}

/// Whether `base`, a base's records, holds `branch`'s own submission
/// ([`is_own_of`]) not out of its queue. While it does, the takes of that
/// base on `branch` wait behind it
/// (`a-branchs-submission-to-its-base-and-a-take-into-it-never-run-at-once@1b6be39ada65`).
fn submitted_to_base(base: &Line, branch: &str) -> bool {
    base.subs
        .values()
        .any(|s| is_own_of(s, branch) && !s.state.is_out())
}

/// Whether `base`, a base's records, holds a submission from the place
/// `work` not out of its queue: one that a submission of `work`, by name or
/// from a worktree on it, replaces. A pull request's place is its own, so
/// its submission is never one.
fn replaced_by(base: &Line, work: &str) -> bool {
    base.subs
        .values()
        .any(|s| s.from.worktree == work && !s.state.is_out())
}

/// Whether `line` holds a take of `base` at `head`, in any state.
fn holds_take(line: &Line, base: &str, head: &Rev) -> bool {
    line.subs
        .values()
        .any(|s| is_take_of(s, base) && s.head == *head)
}

/// The base a branch follows: the branch its records say sluice made it
/// from, where its rules at its revision give `follow_base`; `None` for a
/// branch sluice did not make, one whose rules opt out, and one with no
/// rules there.
pub(crate) fn followed(doc: &BranchDoc, rules: Option<&Rules>) -> Option<String> {
    doc.made_from
        .clone()
        .filter(|_| rules.is_some_and(|r| r.follow_base))
}

impl Sluice<'_> {
    /// The base `branch` follows: its records' `made_from`, read as the
    /// host holds them, where the rules for it at its revision as the host
    /// holds it give `follow_base`; `None` otherwise, and for a branch the
    /// host holds no revision of. It asks no remote and fetches nothing.
    pub fn follows(&self, branch: &str) -> Result<Option<String>> {
        let line = Line::load(branch, self.seams.state.read_held(branch)?)?;
        self.follows_by(branch, &line.doc)
    }

    /// [`Sluice::follows`], of `branch`'s records `doc` as read.
    pub(crate) fn follows_by(&self, branch: &str, doc: &BranchDoc) -> Result<Option<String>> {
        if doc.made_from.is_none() {
            return Ok(None);
        }
        let Some(at) = self.seams.branch.held(branch)? else {
            return Ok(None);
        };
        Ok(followed(doc, self.rules_in_force(branch, &at)?.as_ref()))
    }

    /// The branches a landing on `base` at `revision` is taken into: each
    /// branch with records whose `made_from` is `base`, that the host holds
    /// a revision of, that follows `base` ([`Sluice::follows`]), and whose
    /// work `base` does not hold at `revision`: `revision` lacks its
    /// revision or its records' `landed`, and it is not over for `base`
    /// ([`Sluice::over`])
    /// (`sluice-takes-each-landing-into-each-branch-that-follows-its-base@19c074ecf19a`).
    /// It reads the records and revisions as the host holds them, asking no
    /// remote and fetching nothing. A branch whose records or rules cannot
    /// be read is passed over with a warning naming it, and so is every
    /// branch where the records cannot be listed: none of them stops the
    /// landing.
    pub fn following(&self, base: &str, revision: &Rev) -> Result<Vec<String>> {
        let branches = match self.seams.state.branches() {
            Ok(b) => b,
            Err(e) => {
                warn!(
                    sluice.branch = base,
                    "the branches could not be listed, so {base}'s landing at {revision} is \
                     taken into none of them: {e:#}"
                );
                return Ok(Vec::new());
            }
        };
        let mut takers = Vec::new();
        for branch in branches.into_iter().filter(|b| b != base) {
            match self.takes_in(&branch, base, revision) {
                Ok(true) => takers.push(branch),
                Ok(false) => {}
                Err(e) => warn!(
                    sluice.branch = %branch,
                    "whether {branch} follows {base} could not be read, so {base}'s landing \
                     at {revision} is not taken into it: {e:#}"
                ),
            }
        }
        Ok(takers)
    }

    /// Whether `base`'s landing at `revision` is taken into `branch`, as
    /// [`Sluice::following`] lists it.
    fn takes_in(&self, branch: &str, base: &str, revision: &Rev) -> Result<bool> {
        let line = Line::load(branch, self.seams.state.read_held(branch)?)?;
        if line.doc.made_from.as_deref() != Some(base)
            || self.follows_by(branch, &line.doc)?.as_deref() != Some(base)
        {
            return Ok(false);
        }
        let Some(landed) = &line.doc.landed else {
            return Ok(false);
        };
        let Some(tip) = self.seams.branch.held(branch)? else {
            return Ok(false);
        };
        let held = self.seams.branch.contains(revision, landed)?
            && self.seams.branch.contains(revision, &tip)?;
        Ok(!held && !self.over(&line, &tip, base, revision)?)
    }

    /// Whether the branch of `line`, at `tip`, is over for `base`, at `at`:
    /// `at` contains the branch's last landing of its own, or the revision
    /// its operator accepted since; every commit of `tip` that `at` lacks is
    /// one a take of `base` landed as after it; and merging `tip` into `at`
    /// changes no file. A branch that has landed nothing of its own since it
    /// was made is not over. It reads the records and git as the host holds
    /// them, fetching nothing
    /// (`sluice-removes-a-branch-only-once-its-work-landed-elsewhere@dd26ebca1034`,
    /// `sluice-takes-each-landing-into-each-branch-that-follows-its-base@19c074ecf19a`).
    pub(crate) fn over(&self, line: &Line, tip: &Rev, base: &str, at: &Rev) -> Result<bool> {
        // A branch made again under its name keeps the log of the one
        // removed, whose landings are none of its own: it stands on the
        // revision it was made at, and not on the log's last landing.
        let last = line.last_landed_or_accepted()?;
        if last.is_none() || last != line.doc.landed {
            return Ok(false);
        }
        let mut takes = BTreeSet::new();
        let own = line
            .last_logged(|event| match event {
                Event::Landed { ids, to, .. } => {
                    let mut commits = Vec::new();
                    for id in ids {
                        match self.landed_take(line, base, id) {
                            Ok(Some(commit)) => commits.push(commit),
                            Ok(None) => return Some(Ok(to)),
                            Err(e) => return Some(Err(e)),
                        }
                    }
                    takes.extend(commits);
                    None
                }
                Event::Accepted { revision, .. } => Some(Ok(revision)),
                _ => None,
            })?
            .transpose()?;
        let Some(own) = own else {
            return Ok(false);
        };
        let git = self.seams.branch;
        // Made again and moved on by takes alone, the branch has the removed
        // one's landing in its history only through its base, and never on
        // its own first-parent line.
        if !git.contains(at, &own)? || git.landed_by(tip, &own)?.as_ref() != Some(&own) {
            return Ok(false);
        }
        let lacked = git.lacked(at, tip)?;
        if lacked.is_empty() {
            return Ok(true);
        }
        Ok(lacked.iter().all(|c| takes.contains(c))
            && git.merges(at, tip)? == Merges::Clean { changes: false })
    }

    /// The commit submission `id` of `line`'s branch landed as, where it is
    /// a take of `base`; `None` for any other, and for one whose record the
    /// host does not hold. A finished one's record is read as the host holds
    /// it, and only where the index names `base` as its work.
    fn landed_take(&self, line: &Line, base: &str, id: u64) -> Result<Option<Rev>> {
        let landed_as = |s: &Submission| s.landed_as.clone().filter(|_| is_take_of(s, base));
        if let Some(s) = line.subs.get(&id) {
            return Ok(landed_as(s));
        }
        if line.finished.get(&id).is_none_or(|f| f.worktree != base) {
            return Ok(None);
        }
        let name = finished_name(id);
        let Some(bytes) = self.seams.state.read_finished_held(&line.branch, &name)? else {
            return Ok(None);
        };
        let s: Submission = serde_json::from_slice(&bytes)
            .with_context(|| format!("reading {}'s finished submission {id}", line.branch))?;
        Ok(landed_as(&s))
    }

    /// The takes of `base` open on `work` that refuse `work`'s own
    /// submission to `base`: where `work` follows `base`
    /// ([`Sluice::follows`]) and holds a take of it open ([`open_takes`]),
    /// unless `base`'s records hold a submission from `work` already, which
    /// the takes wait behind and which a submission of `work` replaces
    /// ([`replaced_by`]). Empty otherwise. It reads the records as
    /// this sluice reads them, `base`'s only where a take is open, and
    /// fetches nothing
    /// (`a-branchs-submission-to-its-base-and-a-take-into-it-never-run-at-once@1b6be39ada65`).
    pub(crate) fn takes_open(&self, work: &str, base: &str) -> Result<Vec<OpenTake>> {
        if work == base {
            return Ok(Vec::new());
        }
        let line = self
            .read_line(work)
            .with_context(|| format!("reading {work}'s records for a take of {base}"))?;
        if self.follows_by(work, &line.doc)?.as_deref() != Some(base) {
            return Ok(Vec::new());
        }
        let takes = open_takes(&line, base);
        if takes.is_empty() || replaced_by(&self.read_line(base)?, work) {
            return Ok(Vec::new());
        }
        Ok(takes)
    }

    /// Write each take `base`'s records still owe, and take out of them each
    /// one written, or no longer owed: its branch holds it, has been
    /// removed, follows `base` no more, or holds nothing `base`'s new
    /// revision lacks. One whose branch another step holds, or that cannot
    /// be written, stays owed, for the next round of `base`
    /// (`sluice-takes-each-landing-into-each-branch-that-follows-its-base@19c074ecf19a`).
    pub(crate) fn write_owed_takes(&self, base: &str) -> Result<()> {
        let owed = self.read_line(base)?.doc.owed_takes;
        let mut done = Vec::new();
        for take in owed {
            let written =
                self.takes_in(&take.branch, base, &take.head)
                    .and_then(|owed| match owed {
                        true => self.write_take(&take.branch, base, &take.head),
                        false => Ok(Taken::There),
                    });
            match written {
                Ok(Taken::Written(_) | Taken::There) => done.push(take),
                Ok(Taken::Busy) => {}
                Err(e) => warn!(
                    sluice.branch = base,
                    "the take of {base} at {} into {} could not be written, and stays owed: {e:#}",
                    take.head,
                    take.branch
                ),
            }
        }
        if done.is_empty() {
            return Ok(());
        }
        self.update(base, |l| {
            l.doc.owed_takes.retain(|o| !done.contains(o));
            Ok(())
        })
    }

    /// Whether the takes of `base` on `branch` wait: while `branch`'s own
    /// submission to `base` is in `base`'s queue ([`submitted_to_base`]),
    /// read as the host holds `base`'s records, no take is formed, so none
    /// lands on `branch` while `base` tests an older head of it. Where
    /// `base`'s records cannot be read, they wait too, and a warning says
    /// why
    /// (`sluice-takes-each-landing-into-each-branch-that-follows-its-base@19c074ecf19a`,
    /// `a-branchs-submission-to-its-base-and-a-take-into-it-never-run-at-once@1b6be39ada65`).
    pub(crate) fn takes_wait(&self, branch: &str, base: &str) -> bool {
        let read = self
            .seams
            .state
            .read_held(base)
            .and_then(|snapshot| Line::load(base, snapshot));
        match read {
            Ok(line) => submitted_to_base(&line, branch),
            Err(e) => {
                warn!(
                    sluice.branch = branch,
                    "{base}'s records could not be read, so {branch}'s takes of it wait: {e:#}"
                );
                true
            }
        }
    }

    /// Once `base` lands the own submission of a branch that follows it
    /// ([`is_own_of`]), each take of `base` still queued or waiting on that
    /// branch is withdrawn `by` `landing`: the branch holds nothing `base`
    /// lacks, so no take moves it past `base`. `landed` are the submissions
    /// landed. A branch another step holds, or whose records cannot be
    /// read, is passed over, and its own round withdraws them
    /// ([`Sluice::withdraw_held_takes`])
    /// (`sluice-takes-each-landing-into-each-branch-that-follows-its-base@19c074ecf19a`).
    pub(crate) fn withdraw_landed_takes(&self, base: &str, landed: &[&Submission]) {
        let Ok(branches) = self.seams.state.branches() else {
            return;
        };
        let own = |b: &&String| landed.iter().any(|s| is_own_of(s, b));
        for work in branches.iter().filter(own) {
            if let Err(e) = self.withdraw_takes_of(work, base) {
                warn!(
                    sluice.branch = %work,
                    "withdrawing {work}'s takes of {base}, which holds its work now, failed: {e:#}"
                );
            }
        }
    }

    /// [`Sluice::withdraw_landed_takes`], of one branch.
    fn withdraw_takes_of(&self, branch: &str, base: &str) -> Result<()> {
        let line = Line::load(branch, self.seams.state.read_held(branch)?)?;
        if self.follows_by(branch, &line.doc)?.as_deref() != Some(base) {
            return Ok(());
        }
        let Some(_lock) = self.seams.state.lock(branch)? else {
            return Ok(());
        };
        let now = self.now();
        self.update(branch, |l| {
            withdraw_waiting(l, base, "landing", &now);
            Ok(())
        })
    }

    /// A round's own withdrawal of the takes its base has no use for: where
    /// `line`'s branch, at `tip`, is over for `base` as the host holds it
    /// ([`Sluice::over`]), each take of `base` still queued or waiting is
    /// withdrawn `by` `landing`, as `base`'s landing of the branch's work
    /// withdraws them ([`Sluice::withdraw_landed_takes`]), for a landing
    /// that could not. A branch that has landed nothing of its own is not
    /// over, and keeps its takes.
    pub(crate) fn withdraw_held_takes(
        &self,
        line: &mut Line,
        tip: &Rev,
        base: &str,
        now: &str,
    ) -> Result<()> {
        if open_takes(line, base).is_empty() {
            return Ok(());
        }
        let Some(at) = self.seams.branch.held(base)? else {
            return Ok(());
        };
        if self.over(line, tip, base, &at)? {
            withdraw_waiting(line, base, "landing", now);
        }
        Ok(())
    }

    /// Whether `submission` on `branch` is a take: a submission by name of
    /// the base `branch` follows ([`Sluice::follows`]).
    pub fn is_take(&self, branch: &str, submission: &Submission) -> Result<bool> {
        Ok(self
            .follows(branch)?
            .is_some_and(|base| is_take_of(submission, &base)))
    }

    /// Write a take of `base` at `head` into `branch`'s records: a queued
    /// submission by name of `base`, numbered as any submission is, its
    /// head the revision `base` landed, from `base` as its agent, its work
    /// and its head, on this host, with no worktree and no session
    /// (`sluice-takes-each-landing-into-each-branch-that-follows-its-base@19c074ecf19a`).
    /// One write from the version read, under `branch`'s lock; where another
    /// step holds it, nothing is written and the take stays owed. Nothing is
    /// written where `branch` holds the take already. It asks no remote and
    /// fetches nothing: the head is the base's own landing, which the host
    /// holds.
    ///
    /// A branch holds at most one take of its base waiting: the same write
    /// withdraws, `by` `resubmission`, each take of `base` queued or waiting
    /// that no combination holds, and leaves the one under test as it is.
    pub fn write_take(&self, branch: &str, base: &str, head: &Rev) -> Result<Taken> {
        let Some(_lock) = self.seams.state.lock(branch)? else {
            return Ok(Taken::Busy);
        };
        let line = self.read_line(branch)?;
        let contained = match &line.doc.landed {
            Some(landed) => self.seams.branch.contains(landed, head)?,
            None => false,
        };
        if contained || holds_take(&line, base, head) {
            return Ok(Taken::There);
        }
        let mut id = self.seams.state.allocate_id(branch)?;
        let now = self.now();
        self.update(branch, |l| {
            if holds_take(l, base, head) {
                return Ok(Taken::There);
            }
            // A number the records hold already, as after a move of the
            // queue's home, is given again.
            if l.has(id) {
                id = self.seams.state.allocate_id(branch)?;
            }
            withdraw_waiting(l, base, "resubmission", &now);
            let attempt = l.from_worktree(base) as u32 + 1;
            l.subs.insert(
                id,
                Submission {
                    schema: SUBMISSION_SCHEMA.into(),
                    id,
                    branch: branch.into(),
                    head: head.clone(),
                    from: Submitter {
                        agent: base.into(),
                        worktree: base.into(),
                        path: None,
                        head: Some(base.into()),
                        host: Some(self.peer.name.clone()),
                        session: None,
                    },
                    submitted: now.clone(),
                    after: Vec::new(),
                    priority: 0,
                    attempt,
                    state: State::Queued,
                    tested: None,
                    result: None,
                    failed: Vec::new(),
                    run_logs: Vec::new(),
                    conflict: None,
                    withdrawn: None,
                    landed_as: None,
                    landed_elsewhere: false,
                    was: None,
                    carried_from: None,
                    held: None,
                    subject: None,
                    beside: None,
                    covered_by: None,
                    act: None,
                    trace: None,
                    drive: None,
                    under_test_ms: 0,
                    under_test_since: None,
                    runs_with_no_outcome: 0,
                    span: crate::life::span_of(None),
                    step: Some(InStep::new(QueueStep::Intake, &now)),
                    sent_back: None,
                },
            );
            l.log(
                &now,
                Event::Submitted {
                    id,
                    head: head.clone(),
                },
            );
            Ok(Taken::Written(id))
        })
    }
}

#[cfg(test)]
mod tests {
    use chrono::{DateTime, TimeZone, Utc};
    use sluice_fakes::Fakes;
    use sluice_seams::Rev;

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

    /// [`POLICY`], its bolts following no base.
    const NO_FOLLOWING: &str = "[branches.main]\n\n[branches.release]\n\n\
                                [branches.\"bolt/*\"]\nfollow_base = false\n";

    /// A landing of `branch`'s own, `changes` committed on it and recorded
    /// as the revision every read of it must contain: its revision.
    fn landed_on(f: &Fakes, s: &Sluice<'_>, branch: &str, changes: &[(&str, Option<&str>)]) -> Rev {
        let tip = f.world.hand_commit(branch, changes);
        let _lock = s.seams.state.lock(branch).unwrap().expect("the lock");
        s.update(branch, |l| {
            l.doc.landed = Some(tip.clone());
            Ok(())
        })
        .unwrap();
        tip
    }

    /// `sluice-takes-each-landing-into-each-branch-that-follows-its-base@19c074ecf19a`:
    /// of five bolts, only the one made from `main` with a landing of its
    /// own `main` lacks, that the host holds and whose policy lets it
    /// follow, takes `main`'s new revision in; the listing fetches nothing.
    #[test]
    fn the_branches_that_follow_a_base_are_listed() {
        let f = Fakes::new();
        let main = f.world.init("main", &[(POLICY_PATH, POLICY), ("a", "1")]);
        f.world.set_branch("release", &main);
        let s = sluice(&f);
        for bolt in ["bolt/x", "bolt/y", "bolt/w", "bolt/v"] {
            assert_eq!(s.make_branch(bolt, "main").unwrap(), Ok(main.clone()));
        }
        assert_eq!(
            s.make_branch("bolt/z", "release").unwrap(),
            Ok(main.clone())
        );
        landed_on(&f, &s, "bolt/x", &[("x", Some("1"))]);
        landed_on(
            &f,
            &s,
            "bolt/y",
            &[(POLICY_PATH, Some(NO_FOLLOWING)), ("y", Some("1"))],
        );
        landed_on(&f, &s, "bolt/z", &[("z", Some("1"))]);
        let w = landed_on(&f, &s, "bolt/w", &[("w", Some("1"))]);
        f.world.set_branch("kept/w", &w);
        assert_eq!(s.remove_branch("bolt/w", "kept/w").unwrap(), Ok(w));
        let to = f.world.hand_commit("main", &[("a", Some("2"))]);
        for branch in ["main", "release", "bolt/x", "bolt/y", "bolt/z", "bolt/v"] {
            f.world.on_remote(branch);
        }
        let fetches = f.world.fetches();
        assert_eq!(s.following("main", &to).unwrap(), ["bolt/x"]);
        assert_eq!(f.world.fetches(), fetches, "the listing fetched");
        assert_eq!(s.following("release", &main).unwrap(), ["bolt/z"]);
        assert_eq!(s.follows("bolt/y").unwrap(), None);
        assert_eq!(s.follows("bolt/z").unwrap().as_deref(), Some("release"));
    }

    /// `main` and `bolt/x` on the remote under `policy`, `bolt/x` made from
    /// `main` with a landing of its own, and `main` moved on: `main`'s new
    /// revision.
    fn following_bolt(f: &Fakes, policy: &str) -> Rev {
        let main = f.world.init("main", &[(POLICY_PATH, policy), ("a", "1")]);
        let s = sluice(f);
        assert_eq!(s.make_branch("bolt/x", "main").unwrap(), Ok(main));
        landed_on(f, &s, "bolt/x", &[("x", Some("1"))]);
        let to = f.world.hand_commit("main", &[("a", Some("2"))]);
        f.world.on_remote("main");
        f.world.on_remote("bolt/x");
        to
    }

    /// `sluice-takes-each-landing-into-each-branch-that-follows-its-base@19c074ecf19a`:
    /// a take is a queued submission by name of `main` at the revision
    /// `main` landed, from this host, with no worktree and no session; a
    /// second write of it writes nothing, and neither asks the remote.
    #[test]
    fn a_take_is_written_as_a_submission_by_name_of_the_base() {
        let f = Fakes::new();
        let to = following_bolt(&f, POLICY);
        let s = sluice(&f);
        let (fetches, calls) = (f.world.fetches(), f.world.calls());
        let super::Taken::Written(id) = s.write_take("bolt/x", "main", &to).unwrap() else {
            panic!("no take was written");
        };
        let line = s.read_line("bolt/x").unwrap();
        let take = line.sub(id).unwrap();
        assert_eq!(take.head, to);
        assert_eq!(take.state, crate::records::State::Queued);
        assert_eq!(
            take.from,
            sluice_seams::Submitter {
                agent: "main".into(),
                worktree: "main".into(),
                path: None,
                head: Some("main".into()),
                host: Some("this-host".into()),
                session: None,
            }
        );
        assert!(take.from.by_name());
        assert!(s.is_take("bolt/x", take).unwrap());
        let version = line.version;
        assert_eq!(
            s.write_take("bolt/x", "main", &to).unwrap(),
            super::Taken::There
        );
        assert_eq!(s.read_line("bolt/x").unwrap().version, version);
        assert_eq!(
            (f.world.fetches(), f.world.calls()),
            (fetches, calls),
            "a take asked the remote"
        );
    }

    /// The take written into `bolt/x` of `main` at `head`: its number.
    fn take(s: &Sluice<'_>, head: &Rev) -> u64 {
        match s.write_take("bolt/x", "main", head).unwrap() {
            super::Taken::Written(id) => id,
            other => panic!("the take of {head} was not written: {other:?}"),
        }
    }

    /// `sluice-takes-each-landing-into-each-branch-that-follows-its-base@19c074ecf19a`:
    /// with take A under test on `bolt/x` and take B queued, a take C
    /// withdraws B `by` `resubmission` in the write that adds it, and
    /// leaves A under test.
    #[test]
    fn a_new_take_replaces_the_waiting_one() {
        use crate::records::State;
        let f = Fakes::new();
        f.world.task("app:test", "");
        f.world.hold_runs(true);
        let one = following_bolt(
            &f,
            "[branches.main]\n\n[branches.\"bolt/*\"]\nrequire = [\"#gate\"]\n",
        );
        let s = sluice(&f);
        let a = take(&s, &one);
        s.round("bolt/x").unwrap();
        assert_eq!(
            s.state_on("bolt/x", a).unwrap().unwrap().state,
            State::Testing
        );
        let two = f.world.hand_commit("main", &[("a", Some("3"))]);
        let b = take(&s, &two);
        let three = f.world.hand_commit("main", &[("a", Some("4"))]);
        let c = take(&s, &three);
        let withdrawn = s.state_on("bolt/x", b).unwrap().unwrap();
        assert_eq!(withdrawn.state, State::Withdrawn);
        assert_eq!(withdrawn.withdrawn.as_ref().unwrap().by, "resubmission");
        let line = s.read_line("bolt/x").unwrap();
        assert_eq!(line.sub(a).unwrap().state, State::Testing);
        assert!(line.doc.candidates.iter().any(|k| k.submissions == [a]));
        assert_eq!(line.sub(c).unwrap().state, State::Queued);
    }
}
