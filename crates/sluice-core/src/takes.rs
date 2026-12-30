//! A branch sluice made from another follows it: each landing on the base
//! is taken into it, through its own queue and gate, with no agent and no
//! call to a remote beyond the landing's own
//! (`sluice-takes-each-landing-into-each-branch-that-follows-its-base@19c074ecf19a`,
//! `a-host-fetches-only-for-an-act-even-under-load@19964faff924`).

use std::collections::BTreeSet;

use anyhow::{Context, Result};
use sluice_seams::{GoesLast, Merges, Rev};
use tracing::warn;

use crate::line::Line;
use crate::machine::takes::Take;
use crate::machine::Request;
use crate::policy::Rules;
use crate::records::{finished_name, BranchDoc, Event, State, Submission, SystemRun};
use crate::turns::OrWaits;
use crate::Sluice;

/// Whether `s` takes a landing of `base` in, as its own record says: made by
/// sluice after a landing there, or by a caller who named the base
/// (`sluice-takes-each-landing-into-each-branch-that-follows-its-base@19c074ecf19a`).
pub(crate) fn is_take_of(s: &Submission, base: &str) -> bool {
    s.takes.as_deref() == Some(base)
}

/// The agent that a take which sluice made names. A take that a caller asked
/// for names the caller's own, or the branch.
pub(crate) const BY_SLUICE: &str = "sluice";

/// Whether `s` is a take of `base` that sluice made itself after a landing
/// there, which nobody asked for.
pub(crate) fn made_by_sluice(s: &Submission, base: &str) -> bool {
    is_take_of(s, base) && s.from.agent == BY_SLUICE
}

/// The base whose takes a combination of `submissions` holds alone, where
/// nobody waits for it: each of them is a take that sluice made, and so is
/// each other submission of the branch not out of its queue
/// (`a-freed-part-goes-to-the-repository-with-the-fewest-runs-under-test@8aa62d48b80f`).
pub(crate) fn nobody_waits_for(line: &Line, rules: &Rules, submissions: &[u64]) -> Option<String> {
    let base = followed(&line.doc, Some(rules))?;
    let own = |id: &u64| line.subs.get(id).is_some_and(|s| made_by_sluice(s, &base));
    let mut queue = line.subs.values().filter(|s| !s.state.is_out());
    let alone = !submissions.is_empty()
        && submissions.iter().all(own)
        && queue.all(|s| made_by_sluice(s, &base));
    alone.then_some(base)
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
/// of the queue, in the branch's order of submission. One behind another
/// waits, since one take of a base is under test at a time.
pub(crate) fn open_takes(line: &Line, base: &str) -> Vec<OpenTake> {
    line.subs
        .values()
        .filter(|s| is_take_of(s, base) && !s.state.is_out())
        .enumerate()
        .map(|(ahead, s)| OpenTake {
            id: s.id,
            state: match s.state {
                State::Queued if ahead > 0 => State::Waiting,
                state => state,
            },
        })
        .collect()
}

/// The takes of `base` under test on `line`, of [`open_takes`]: each that
/// passed, lands or whose landing was refused, and each held by a combination
/// that a run was claimed or started for. A claimed run holds its room, or its
/// pool's job, and starts in the same act. One that is queued, or formed and
/// waits for room, is not, whatever its state's word: a run that found no room
/// ends with nothing started. While one is under test, the branch's own
/// submission to `base` is refused
/// (`a-branchs-submission-to-its-base-and-a-take-into-it-never-run-at-once@f166d61f3617`).
pub(crate) fn under_test(line: &Line, base: &str) -> Vec<OpenTake> {
    let began = |run: &SystemRun| run.state.held() || run.running.is_some();
    let tested = |take: &OpenTake| {
        let mut holding = line.doc.candidates.iter();
        matches!(take.state, State::Passed | State::Landing | State::Refused)
            || holding.any(|c| c.submissions.contains(&take.id) && c.runs.iter().any(began))
    };
    open_takes(line, base).into_iter().filter(tested).collect()
}

/// Whether `s` is `branch`'s own submission, however it was made: its head
/// is `branch`, by name, from a worktree on it, or by a pull request opened
/// from it. The takes' wait and their withdrawal at the landing both read
/// it
/// (`a-branchs-submission-to-its-base-and-a-take-into-it-never-run-at-once@f166d61f3617`).
fn is_own_of(s: &Submission, branch: &str) -> bool {
    s.from.head.as_deref().unwrap_or(&s.from.worktree) == branch
}

/// Whether `base`, a base's records, holds `branch`'s own submission
/// ([`is_own_of`]) not out of its queue. While it does, the takes of that
/// base on `branch` wait behind it
/// (`a-branchs-submission-to-its-base-and-a-take-into-it-never-run-at-once@f166d61f3617`).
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
pub(crate) fn holds_take(line: &Line, base: &str, head: &Rev) -> bool {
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
        let line = self.held_line(branch)?;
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

    /// Whether the branch of `line`, which follows `base`, lacks `base`'s
    /// landing at `revision` and holds no take of it. A landing that this
    /// clone lacks is judged by `base` as the clone holds it: what `base`
    /// held, it holds after each later landing.
    fn lacks_landing(&self, line: &Line, base: &str, revision: &Rev) -> Result<bool> {
        let Some(landed) = &line.doc.landed else {
            return Ok(false);
        };
        let Some(tip) = self.seams.branch.held(&line.branch)? else {
            return Ok(false);
        };
        let git = self.seams.branch;
        if git.contains(&tip, revision)? || self.took(line, base, revision)? {
            return Ok(false);
        }
        let at = match git.holds(revision)? {
            true => Some(revision.clone()),
            false => git.held(base)?,
        };
        let Some(at) = at else {
            return Ok(true);
        };
        let held = git.contains(&at, landed)? && git.contains(&at, &tip)?;
        Ok(!held && !self.over(line, &tip, base, &at)?)
    }

    /// Whether the branch of `line` holds a take of `base` at `head`, in any
    /// state, live or finished: the last finished one of that base is read.
    fn took(&self, line: &Line, base: &str, head: &Rev) -> Result<bool> {
        if holds_take(line, base, head) {
            return Ok(true);
        }
        let last = line.finished.values().rev().find(|f| f.worktree == base);
        let last = match last {
            Some(f) => self.finished_sub(&line.branch, f.id)?,
            None => None,
        };
        Ok(last.is_some_and(|s| is_take_of(&s, base) && s.head == *head))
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
    /// a take of `base` ([`Sluice::take_of`]).
    fn landed_take(&self, line: &Line, base: &str, id: u64) -> Result<Option<Rev>> {
        Ok(self.take_of(line, base, id)?.and_then(|s| s.landed_as))
    }

    /// Submission `id` of `line`'s branch, where it is a take of `base`;
    /// `None` for any other, and for one whose record the host does not hold.
    /// A finished one's record is read as the host holds it, and only where
    /// the index names `base` as its work.
    fn take_of(&self, line: &Line, base: &str, id: u64) -> Result<Option<Submission>> {
        if let Some(s) = line.subs.get(&id) {
            return Ok(Some(s.clone()).filter(|s| is_take_of(s, base)));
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
        Ok(Some(s).filter(|s| is_take_of(s, base)))
    }

    /// Whether the run of a combination of `submissions` on the branch of
    /// `line` goes last on its host, since when, and for which base's takes:
    /// where nobody waits for it ([`nobody_waits_for`]). Its hour counts from
    /// the first landing on the base after the last take of the branch that
    /// ran, read from the two branches' records as the host holds them, so a
    /// newer landing never starts it again. Where they give no such landing,
    /// or cannot be read, it counts from the take's own submission. It asks no
    /// remote
    /// (`a-freed-part-goes-to-the-repository-with-the-fewest-runs-under-test@8aa62d48b80f`).
    pub(crate) fn goes_last(
        &self,
        line: &Line,
        rules: &Rules,
        submissions: &[u64],
    ) -> Result<Option<GoesLast>> {
        let Some(base) = nobody_waits_for(line, rules, submissions) else {
            return Ok(None);
        };
        let since = self.lacks_since(line, &base, submissions);
        let since = since.unwrap_or_else(|e| {
            warn!(
                sluice.branch = %line.branch,
                "since when {} lacks a landing of {base} could not be read, so the hour of its \
                 take counts from the take: {e:#}",
                line.branch
            );
            None
        });
        let own = || {
            let takes = submissions.iter().filter_map(|id| line.subs.get(id));
            takes.map(|s| s.submitted.clone()).min()
        };
        Ok(since.or_else(own).map(|since| GoesLast { base, since }))
    }

    /// When the first landing of `base` was made that the takes of it that ran
    /// on the branch of `line` did not take in, those of `own`, the
    /// combination that asks, left out: its run that ended with no outcome
    /// runs again, and keeps its hour. Where none ran, the landing that the
    /// branch's first take carries.
    fn lacks_since(&self, line: &Line, base: &str, own: &[u64]) -> Result<Option<String>> {
        let ran = self.last_take_that_ran(line, base, own)?;
        let (head, itself) = match ran {
            Some(head) => (head, false),
            None => match self.first_take(line, base)? {
                Some(head) => (head, true),
                None => return Ok(None),
            },
        };
        // The base's landings, the newest first, down to that one.
        let mut landings: Vec<(Rev, String)> = Vec::new();
        self.held_line(base)?.logged(true, |l| match l.event {
            Event::Landed { to, .. } => {
                let last = to == head;
                landings.push((to, l.at));
                last.then_some(())
            }
            _ => None,
        })?;
        let Some((oldest, at)) = landings.last() else {
            return Ok(None);
        };
        if *oldest == head {
            let first = if itself {
                landings.pop()
            } else {
                landings.iter().rev().nth(1).cloned()
            };
            return Ok(first.map(|(_, at)| at));
        }
        let git = self.seams.branch;
        let held = |landing: &Rev| -> Result<bool> {
            Ok(git.holds(&head)? && git.holds(landing)? && git.contains(&head, landing)?)
        };
        // The log starts after it: the hour ends late, and never early.
        if !held(oldest)? {
            return Ok(Some(at.clone()));
        }
        // It is no landing of the base's own, as one that was accepted.
        let mut first = None;
        for (landing, at) in &landings {
            if held(landing)? {
                break;
            }
            first = Some(at.clone());
        }
        Ok(first)
    }

    /// The landing of `base` that the last take of it that ran on the branch
    /// of `line` took in, however its run ended, as the log has it: the last
    /// combination with a run started that holds such a take, `own` left out.
    fn last_take_that_ran(&self, line: &Line, base: &str, own: &[u64]) -> Result<Option<Rev>> {
        let mut ran = BTreeSet::new();
        line.last_logged(|event| match event {
            Event::Running { combination, .. } => {
                ran.insert(combination);
                None
            }
            Event::Testing {
                combination,
                submissions,
                ..
            } if ran.contains(&combination) => {
                let others = submissions.iter().rev().filter(|id| !own.contains(id));
                others
                    .map(|id| self.take_of(line, base, *id))
                    .find_map(|take| take.map(|t| t.map(|s| s.head)).transpose())
            }
            _ => None,
        })?
        .transpose()
    }

    /// The landing of `base` that the branch of `line`'s first take of it
    /// carries, of those the log holds.
    fn first_take(&self, line: &Line, base: &str) -> Result<Option<Rev>> {
        line.logged(false, |l| match l.event {
            Event::Submitted { id, .. } => {
                let take = self.take_of(line, base, id);
                take.map(|t| t.map(|s| s.head)).transpose()
            }
            _ => None,
        })?
        .transpose()
    }

    /// The takes of `base` under test on `work` that refuse `work`'s own
    /// submission to `base`: where `work` follows `base`
    /// ([`Sluice::follows`]) and holds a take of it under test
    /// ([`under_test`]), unless `base`'s records hold a submission from
    /// `work` already, which the takes wait behind and which a submission of
    /// `work` replaces ([`replaced_by`]). Empty otherwise. It reads the records as
    /// this sluice reads them, `base`'s only where a take is under test, and
    /// fetches nothing
    /// (`a-branchs-submission-to-its-base-and-a-take-into-it-never-run-at-once@f166d61f3617`).
    pub(crate) fn takes_under_test(&self, work: &str, base: &str) -> Result<Vec<OpenTake>> {
        if work == base {
            return Ok(Vec::new());
        }
        let line = self
            .read_line(work)
            .with_context(|| format!("reading {work}'s records for a take of {base}"))?;
        if self.follows_by(work, &line.doc)?.as_deref() != Some(base) {
            return Ok(Vec::new());
        }
        let takes = under_test(&line, base);
        if takes.is_empty() || replaced_by(&self.read_line(base)?, work) {
            return Ok(Vec::new());
        }
        Ok(takes)
    }

    /// The landing of its base that the branch of `line` lacks and holds no
    /// take of, in any state: the base, and the revision that it landed. The
    /// base's records are read as the host holds them.
    pub(crate) fn owed_take(&self, line: &Line) -> Result<Option<(String, Rev)>> {
        let Some(base) = self.follows_by(&line.branch, &line.doc)? else {
            return Ok(None);
        };
        let landed = self.held_line(&base)?.doc.landed;
        match landed {
            Some(at) if self.lacks_landing(line, &base, &at)? => Ok(Some((base, at))),
            _ => Ok(None),
        }
    }

    /// The round of `branch`, which this host leads, takes the last landing
    /// of the base that it follows in. The landing's event wakes that round:
    /// a branch with a take owed is in play ([`Sluice::in_play`]). Where
    /// another host landed it and this clone lacks its commits, the base is
    /// fetched, once, and a fetch that the remote refuses fails the round.
    /// It queues the take alone: the rest of the round forms it.
    pub fn take_base(&self, branch: &str) -> Result<()> {
        let line = self.read_line(branch)?;
        let (base, head) = match self.owed_take(&line) {
            Ok(None) => return Ok(()),
            Ok(Some(owed)) => owed,
            Err(e) => {
                warn!(
                    sluice.branch = branch,
                    "whether {branch} lacks a landing of its base could not be read: {e:#}"
                );
                return Ok(());
            }
        };
        if !self.seams.branch.holds(&head)? {
            self.seams.branch.ask(&base)?;
            if !self.seams.branch.holds(&head)? {
                warn!(
                    sluice.branch = branch,
                    "{base}'s landing {head} is not on its remote, so {branch} takes nothing in"
                );
                return Ok(());
            }
            if !self.lacks_landing(&line, &base, &head)? {
                return Ok(());
            }
        }
        self.write_take(branch, &base, &head)
    }

    /// For whom the take that the branch of `line` is owed waits, as its
    /// status says it: a host that signs as one of the signers that `rules`,
    /// its gate, trust. `None` where no take is owed, and where the branch
    /// accepts this host, which makes the take as its lead
    /// (`sluice-takes-each-landing-into-each-branch-that-follows-its-base@8412dd3852ce`).
    pub(crate) fn take_waits(&self, line: &Line, rules: Option<&Rules>) -> Option<String> {
        let branch = &line.branch;
        let rules = rules.filter(|r| r.signed)?;
        let read = || -> Result<Option<(String, Rev)>> {
            let Some(tip) = self.seams.branch.held(branch)? else {
                return Ok(None);
            };
            if self.accepted(branch, &tip, Some(rules))? {
                return Ok(None);
            }
            self.owed_take(line)
        };
        match read() {
            Ok(owed) => owed.map(|(base, head)| {
                let signers: Vec<&str> = rules.claims.keys().map(String::as_str).collect();
                format!(
                    "{branch} lacks {base}'s landing {}: its take waits for a host that signs as {}",
                    head.short(),
                    signers.join(" or ")
                )
            }),
            Err(e) => Some(format!(
                "whether {branch} lacks a landing of its base could not be read: {e:#}"
            )),
        }
    }

    /// Whether the takes of `base` on `branch` wait: while `branch`'s own
    /// submission to `base` is in `base`'s queue ([`submitted_to_base`]),
    /// read as the host holds `base`'s records, no take is formed, so none
    /// lands on `branch` while `base` tests an older head of it. Where
    /// `base`'s records cannot be read, they wait too, and a warning says
    /// why
    /// (`sluice-takes-each-landing-into-each-branch-that-follows-its-base@19c074ecf19a`,
    /// `a-branchs-submission-to-its-base-and-a-take-into-it-never-run-at-once@f166d61f3617`).
    pub(crate) fn takes_wait(&self, branch: &str, base: &str) -> bool {
        match self.held_line(base) {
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

    /// A round's own withdrawal of the takes its base has no use for: where
    /// `line`'s branch, at `tip`, is over for `base` as the host holds it
    /// ([`Sluice::over`]), each take of `base` still queued or waiting is
    /// withdrawn `by` `landing`: the branch holds nothing that `base` lacks,
    /// so no take moves it past `base`. A branch that has landed nothing of its own is not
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
            self.settle(line, now, Request::DropTakes(base.into()))
                .or_waits()?;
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

    /// Writes a take of `base` at `head` into `branch`: a queued submission by
    /// name of `base`, numbered as any submission is, its head the revision
    /// that `base` landed, from `base` as its agent, its work and its head, on
    /// this host, with no worktree and no session
    /// (`sluice-takes-each-landing-into-each-branch-that-follows-its-base@19c074ecf19a`).
    /// Nothing is written where `branch` holds the take already. It asks no
    /// remote and fetches nothing, since the clone holds the base's landing
    /// by now ([`Sluice::take_base`]).
    ///
    /// A branch holds at most one take of its base waiting: the same decision
    /// withdraws, `by` `resubmission`, each take of `base` queued or waiting
    /// that no combination holds, and leaves the one under test as it is.
    fn write_take(&self, branch: &str, base: &str, head: &Rev) -> Result<()> {
        let now = self.now();
        self.update(branch, |l| {
            if holds_take(l, base, head) {
                return Ok(());
            }
            let next = self.seams.state.next_number(branch)?;
            let take = Take {
                number: next.number,
                base: base.into(),
                head: head.clone(),
                span: crate::life::span_of(None),
                starts: next.starts,
            };
            self.settle(l, &now, Request::Take(take)).or_waits()?;
            Ok(())
        })
    }
}

#[cfg(test)]
mod tests {
    use chrono::{DateTime, TimeZone, Utc};
    use sluice_fakes::Fakes;
    use sluice_seams::{GoesLast, Rev};

    use crate::policy::POLICY_PATH;
    use crate::records::{Event, State};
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
        crate::rewrite(f, s, branch, |l| l.doc.landed = Some(tip.clone()));
        tip
    }

    /// `sluice-takes-each-landing-into-each-branch-that-follows-its-base@19c074ecf19a`:
    /// of five bolts, only the one made from `main` with a landing of its
    /// own `main` lacks, that the host holds and whose policy lets it
    /// follow, takes `main`'s new revision in; finding it fetches nothing.
    #[test]
    fn a_landing_is_owed_to_the_branches_that_follow_its_base() {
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
        let to = landed_on(&f, &s, "main", &[("a", Some("2"))]);
        let release = landed_on(&f, &s, "release", &[("r", Some("1"))]);
        for branch in ["main", "release", "bolt/x", "bolt/y", "bolt/z", "bolt/v"] {
            f.world.on_remote(branch);
        }
        let fetches = f.world.fetches();
        let owed = |branch: &str| s.owed_take(&s.held_line(branch).unwrap()).unwrap();
        assert_eq!(owed("bolt/x"), Some(("main".to_string(), to)));
        assert_eq!(owed("bolt/z"), Some(("release".to_string(), release)));
        for branch in ["bolt/y", "bolt/w", "bolt/v"] {
            assert_eq!(owed(branch), None, "{branch}");
        }
        assert_eq!(f.world.fetches(), fetches, "it fetched");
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
        let id = take(&s, &to);
        let line = s.read_line("bolt/x").unwrap();
        let take = line.sub(id).unwrap();
        assert_eq!(take.head, to);
        assert_eq!(take.state, crate::records::State::Queued);
        assert_eq!(
            take.from,
            sluice_seams::Submitter {
                agent: "sluice".into(),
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
        s.write_take("bolt/x", "main", &to).unwrap();
        assert_eq!(s.read_line("bolt/x").unwrap().version, version);
        assert_eq!(
            (f.world.fetches(), f.world.calls()),
            (fetches, calls),
            "a take asked the remote"
        );
    }

    /// The take written into `bolt/x` of `main` at `head`: its number.
    fn take(s: &Sluice<'_>, head: &Rev) -> u64 {
        s.write_take("bolt/x", "main", head).unwrap();
        let line = s.read_line("bolt/x").unwrap();
        let take = line.subs.values().rfind(|s| s.head == *head);
        take.expect("the take").id
    }

    /// `sluice-takes-each-landing-into-each-branch-that-follows-its-base@19c074ecf19a`:
    /// with take A under test on `bolt/x` and take B queued, a take C
    /// withdraws B `by` `resubmission` in the write that adds it, and
    /// leaves A under test.
    #[test]
    fn a_new_take_replaces_the_waiting_one() {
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

    // -- a-freed-part-goes-to-the-repository-with-the-fewest-runs-under-test --

    /// The bolts of [`POLICY`] gated by one check.
    const GATED: &str = "[branches.main]\n\n[branches.\"bolt/*\"]\nrequire = [\"#gate\"]\n";

    /// What a combination of `ids` on `bolt/x` asks its room with, asking no
    /// remote.
    fn goes_last(f: &Fakes, s: &Sluice<'_>, ids: &[u64]) -> Option<GoesLast> {
        let asked = (f.world.fetches(), f.world.calls());
        let line = s.held_line("bolt/x").unwrap();
        let at = s.seams.branch.held("bolt/x").unwrap().unwrap();
        let rules = s.rules_in_force("bolt/x", &at).unwrap().unwrap();
        let last = s.goes_last(&line, &rules, ids).unwrap();
        assert_eq!(
            (f.world.fetches(), f.world.calls()),
            asked,
            "it asked the remote"
        );
        last
    }

    /// Since when `bolt/x` lacks a landing of `main`, for its take `id`.
    fn since(f: &Fakes, s: &Sluice<'_>, id: u64) -> String {
        let last = goes_last(f, s, &[id]).expect("nobody waits for it");
        assert_eq!(last.base, "main");
        last.since
    }

    /// `main`'s log says that it landed `to` at `at` on the test's day.
    fn logs_landing(f: &Fakes, s: &Sluice<'_>, to: &Rev, at: &str) {
        crate::rewrite(f, s, "main", |l| {
            let landed = Event::Landed {
                ids: vec![1],
                to: to.clone(),
                beside: false,
            };
            l.log(&format!("2026-12-14T{at}Z"), landed);
        });
    }

    /// `main` lands `a` holding `text`, at `at`: its revision.
    fn lands(f: &Fakes, s: &Sluice<'_>, text: &str, at: &str) -> Rev {
        let to = f.world.hand_commit("main", &[("a", Some(text))]);
        logs_landing(f, s, &to, at);
        to
    }

    /// `bolt/x`'s log says that a combination of its take `id` formed, and,
    /// where `ran`, that a run of it started; the take is then in `state`.
    fn formed(f: &Fakes, s: &Sluice<'_>, id: u64, ran: bool, state: State) {
        crate::rewrite(f, s, "bolt/x", |l| {
            let combination = Rev::new(format!("combination-of-{id}"));
            let testing = Event::Testing {
                combination: combination.clone(),
                submissions: vec![id],
                place: "bolt-x".into(),
            };
            l.log("2026-12-14T11:00:00Z", testing);
            if ran {
                let running = Event::Running {
                    combination,
                    system: None,
                    run: 0,
                };
                l.log("2026-12-14T11:01:00Z", running);
            }
            l.subs.get_mut(&id).unwrap().state = state;
        });
    }

    /// A take that sluice made goes last. The same take asked for by a
    /// caller, which names its harness or the branch, does not, and nor does
    /// one of a branch that follows no base.
    #[test]
    fn only_a_take_that_sluice_made_goes_last() {
        let f = Fakes::new();
        let to = following_bolt(&f, GATED);
        let s = sluice(&f);
        let id = take(&s, &to);
        assert!(goes_last(&f, &s, &[id]).is_some());
        assert_eq!(goes_last(&f, &s, &[]), None, "it holds no take");
        for caller in ["claude", "main"] {
            crate::rewrite(&f, &s, "bolt/x", |l| {
                l.subs.get_mut(&id).unwrap().from.agent = caller.into();
            });
            assert_eq!(goes_last(&f, &s, &[id]), None, "{caller} asked for it");
        }

        let f = Fakes::new();
        let to = following_bolt(&f, NO_FOLLOWING);
        let s = sluice(&f);
        s.write_take("bolt/x", "main", &to).unwrap();
        let ids: Vec<u64> = s.read_line("bolt/x").unwrap().subs.into_keys().collect();
        assert_eq!(goes_last(&f, &s, &ids), None, "it follows no base");
    }

    /// Any submission of the branch that is no take of sluice's and not out
    /// of the queue gives the take its turn, whatever its state and whichever
    /// combination holds it; one that left the queue does not.
    #[test]
    fn a_submission_on_the_branch_gives_the_take_its_turn() {
        for (state, turn) in [
            (State::Queued, true),
            (State::Testing, true),
            (State::Withdrawn, false),
        ] {
            let f = Fakes::new();
            let to = following_bolt(&f, GATED);
            let s = sluice(&f);
            let id = take(&s, &to);
            let other = id + 1;
            crate::rewrite(&f, &s, "bolt/x", |l| {
                let mut work = l.subs[&id].clone();
                work.id = other;
                work.takes = None;
                work.state = state;
                work.from.agent = "agent-a".into();
                work.from.worktree = "unit/a".into();
                work.from.head = None;
                l.subs.insert(other, work);
            });
            let asked = goes_last(&f, &s, &[id]);
            assert_eq!(asked.is_none(), turn, "{state:?}: {asked:?}");
            assert_eq!(goes_last(&f, &s, &[id, other]), None, "{state:?}");
        }
    }

    /// Three landings on `main`, each replacing the take that waits: the hour
    /// counts from the first of them all the same.
    #[test]
    fn a_newer_landing_never_starts_the_hour_again() {
        let f = Fakes::new();
        let one = following_bolt(&f, GATED);
        let s = sluice(&f);
        logs_landing(&f, &s, &one, "10:00:00");
        let first = take(&s, &one);
        assert_eq!(since(&f, &s, first), "2026-12-14T10:00:00Z");
        for (text, at) in [("3", "10:30:00"), ("4", "10:50:00")] {
            let to = lands(&f, &s, text, at);
            let newer = take(&s, &to);
            assert_eq!(since(&f, &s, newer), "2026-12-14T10:00:00Z", "at {at}");
        }
    }

    /// A take ran and failed: the next one's hour counts from the first
    /// landing after the one that the failed take took in.
    #[test]
    fn a_take_that_ran_and_failed_starts_the_hour_again() {
        let f = Fakes::new();
        let one = following_bolt(&f, GATED);
        let s = sluice(&f);
        logs_landing(&f, &s, &one, "10:00:00");
        let first = take(&s, &one);
        formed(&f, &s, first, true, State::Failed);
        for (text, at) in [("3", "10:30:00"), ("4", "10:50:00")] {
            let to = lands(&f, &s, text, at);
            let newer = take(&s, &to);
            assert_eq!(since(&f, &s, newer), "2026-12-14T10:30:00Z", "at {at}");
        }
    }

    /// A take's own run started and ended with no outcome, so it runs again,
    /// after `main` landed once more: its hour still counts from its own
    /// landing.
    #[test]
    fn a_run_that_ran_again_keeps_its_own_hour() {
        let f = Fakes::new();
        let one = following_bolt(&f, GATED);
        let s = sluice(&f);
        logs_landing(&f, &s, &one, "10:00:00");
        let first = take(&s, &one);
        formed(&f, &s, first, true, State::Failed);
        let two = lands(&f, &s, "3", "10:30:00");
        let second = take(&s, &two);
        formed(&f, &s, second, true, State::Testing);
        lands(&f, &s, "4", "10:50:00");
        assert_eq!(since(&f, &s, second), "2026-12-14T10:30:00Z");
    }

    /// No take of the branch ran, though one formed: the hour counts from the
    /// landing that its first take carries, and not from that take, which
    /// was made later.
    #[test]
    fn a_branch_whose_takes_never_ran_counts_from_its_first_take() {
        let f = Fakes::new();
        let one = following_bolt(&f, GATED);
        let s = sluice(&f);
        logs_landing(&f, &s, &one, "10:00:00");
        let first = take(&s, &one);
        formed(&f, &s, first, false, State::Queued);
        let two = lands(&f, &s, "3", "10:30:00");
        let second = take(&s, &two);
        let line = s.read_line("bolt/x").unwrap();
        assert_eq!(line.sub(second).unwrap().submitted, "2026-12-14T12:00:00Z");
        assert_eq!(since(&f, &s, second), "2026-12-14T10:00:00Z");
    }

    /// Where `main`'s log starts after the landing sought, the hour counts
    /// from the oldest landing it holds, and with none, from the take: later
    /// than it began, and never earlier.
    #[test]
    fn a_log_cut_short_never_ends_the_hour_early() {
        for ran in [false, true] {
            let f = Fakes::new();
            let one = following_bolt(&f, GATED);
            let s = sluice(&f);
            let first = take(&s, &one);
            assert_eq!(since(&f, &s, first), "2026-12-14T12:00:00Z", "no landing");
            formed(&f, &s, first, ran, State::Failed);
            lands(&f, &s, "3", "10:30:00");
            let three = lands(&f, &s, "4", "10:50:00");
            let newer = take(&s, &three);
            assert_eq!(since(&f, &s, newer), "2026-12-14T10:30:00Z", "ran: {ran}");
        }
    }
}
