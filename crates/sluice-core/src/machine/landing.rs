//! Landings: what stands between a branch and its next landing, which work
//! lands beside the queue, which combinations land together, and what the
//! push of a landing came to.

use std::collections::{BTreeMap, BTreeSet};

use sluice_events::Event;
use sluice_seams::{ActKind, CoveringVerdict, Rev};
use weir_decide::{Act, End};

use super::act::{within, LandingPush};
use super::checks::{held, landable, Unaffected};
use super::forming::Gate;
use super::signed::{unborne, Filed, SignedResults};
use super::{
    Change, Discard, Draft, GatesChanged, Job, Landed, Outcome, Pushing, Refusal, WhyDropped,
};
use crate::line::Line;
use crate::policy::Rules;
use crate::records::{
    BesideWhy, Candidate, CandidateState, FailedTask, Held, LandingCommitRecord, LandingIntent,
    ResultLine, State, Submission, GROUP_BROKEN, NO_SUCH_ORDER, RESUBMISSION,
};
use crate::told::Words;
use crate::verdict::{self, Files};
use signed::{missing, names, Asked, Lacks, LandingOf, Names, Repair, Trailers};

pub mod signed;
#[cfg(test)]
mod tests;

/// The submissions that wait for an approval of their head, as the forge
/// gives it.
#[derive(Clone, Debug, Default)]
pub struct Clear {
    /// Those submissions.
    pub awaiting: BTreeSet<u64>,
}

/// A landing that the forge refused goes once one of its submissions has
/// left the queue. A combination under test goes once one of its submissions
/// was withdrawn or waits for an approval.
pub(super) fn clear(draft: &mut Draft, clear: &Clear) {
    // Whoever is to leave leaves before anything is chosen or formed.
    let_go(draft);
    if draft.line.left_landing().is_some() && !draft.pushes() {
        draft.change(Change::LandingDropped(WhyDropped::Left));
    }
    let line = &draft.line;
    let gone = |id: &u64| {
        clear.awaiting.contains(id)
            || line
                .subs
                .get(id)
                .is_some_and(|s| s.state == State::Withdrawn)
    };
    let why = |c: &Candidate| match c.submissions.iter().all(|id| clear.awaiting.contains(id)) {
        true => Discard::Approval,
        false => Discard::Left,
    };
    let obsolete: Vec<(String, Discard)> = line
        .doc
        .candidates
        .iter()
        .filter(|c| c.state.under_test() && c.submissions.iter().any(gone))
        .map(|c| (c.id.clone(), why(c)))
        .collect();
    for (combination, why) in obsolete {
        draft.apart(|draft| draft.change(Change::CombinationDropped { combination, why }));
    }
}

/// Each submission that is to leave leaves, but for those of the landing that
/// goes on, which it returns.
pub(super) fn let_go(draft: &mut Draft) -> Vec<u64> {
    let owed = draft.line.doc.named.owed();
    if let Some(landing) = &draft.line.doc.landing {
        let leaves = landing.ids.iter().any(|id| owed.contains(id));
        if draft.line.own.push == Pushing::Free && leaves {
            draft.apart(|draft| draft.change(Change::LandingDropped(WhyDropped::Left)));
        }
    }
    let landing = draft.line.doc.landing.as_ref();
    let lands = landing.map(|l| l.ids.clone()).unwrap_or_default();
    let mut left = BTreeSet::new();
    for submission in owed.into_iter().filter(|id| !lands.contains(id)) {
        let named = &draft.line.doc.named;
        let Some(waiting) = named.waiting.get(&submission) else {
            continue;
        };
        // A group that one leaves before it is whole goes out whole.
        let group = waiting.group.as_ref().and_then(|id| named.groups.get(id));
        let leave = group.map_or(vec![submission], |group| group.here.clone());
        let by = |id: &u64| {
            let w = named.waiting.get(id).unwrap_or(waiting);
            match &w.asked_out {
                _ if w.late => RESUBMISSION.to_string(),
                _ if group.is_some() || w.broken => GROUP_BROKEN.to_string(),
                Some(asked) => asked.by.clone(),
                None if w.replaced_by.is_some() => RESUBMISSION.to_string(),
                None => NO_SUCH_ORDER.to_string(),
            }
        };
        let leave = leave.into_iter().filter(|id| left.insert(*id));
        let leave: Vec<(u64, String)> = leave.map(|id| (id, by(&id))).collect();
        draft.apart(|draft| {
            for (submission, by) in leave {
                draft.change(Change::Withdrawn {
                    submission,
                    by,
                    handed_over_to: None,
                });
            }
        });
    }
    lands
}

/// The lead answers what it owes, in this order: each request to take a
/// submission out and each submission that newer work replaces, but for one
/// that lands, which waits for the landing's end; then the submission that a
/// failed combination blames, once everything ahead of it has passed. A
/// landing goes with a submission that leaves it, once no push of it is on its
/// way.
pub(super) fn answer(draft: &mut Draft) {
    let lands = let_go(draft);
    let asked: Vec<u64> = draft.line.doc.named.waiting.keys().copied().collect();
    for submission in asked {
        draft.apart(|draft| draft.reorder(submission));
    }
    if let Some(accepts) = draft.line.doc.named.accepts.clone() {
        let (revision, lacked) = (Rev(accepts.revision), Rev(accepts.lacked));
        let hold = draft.line.doc.held.as_ref();
        if hold.is_some_and(|h| h.read == revision && h.lacks == lacked) {
            draft.apart(|draft| draft.change(Change::BranchAccepted { revision, lacked }));
        }
    }
    let line = &draft.line;
    let waits = |id: &u64| line.subs.get(id).is_some_and(|s| !s.state.is_out());
    let on = |c: &&Candidate| Some(&c.on) == line.doc.base.as_ref();
    let all = || line.doc.candidates.iter().filter(on);
    let passed = |ahead: &[u64]| {
        let same = |c: &Candidate| c.submissions == ahead && c.state == CandidateState::Passed;
        ahead.is_empty() || all().any(same)
    };
    let failed = all().filter(|c| c.state.failed() && c.submissions.iter().all(waits));
    let blamed = failed.filter_map(|c| {
        let (submission, ahead) = c.submissions.split_last()?;
        let named = &line.doc.named;
        let owed = |id: &u64| named.waiting.get(id).is_some_and(|w| w.owed());
        let sent_back =
            passed(ahead) && !lands.contains(submission) && !c.submissions.iter().any(owed);
        sent_back.then(|| (*submission, c.id.clone()))
    });
    for (submission, combination) in blamed.collect::<Vec<_>>() {
        draft.apart(|draft| {
            draft.change(Change::Blamed {
                submission,
                combination,
            });
        });
    }
}

/// The lead answers at once what its own decision made it owe.
pub(super) fn answer_if_leads(draft: &mut Draft) {
    if draft.decides().is_ok() {
        answer(draft);
    }
}

/// The branch was read.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct BranchRead {
    /// What it holds.
    pub tip: Rev,
    /// It holds the last landing that the branch must contain.
    pub holds_last: bool,
}

/// A branch read at a revision that lacks its last landing is held, and
/// nothing is formed, started or landed on it; its combinations stand, so
/// that a landing put back keeps each of them
/// (`a-round-forms-nothing-on-a-revision-that-lacks-the-last-landing`). One
/// that something else moved has each combination formed again.
pub(super) fn branch_read(draft: &mut Draft, read: &BranchRead) {
    // What an open landing came to is said first.
    if draft.named() && draft.line.doc.landing.is_some() {
        return;
    }
    let landed = draft.line.doc.landed.clone();
    if let Some(lacks) = landed.filter(|l| *l != read.tip && !read.holds_last) {
        let hold = draft.line.doc.held.as_ref();
        if hold.is_none_or(|h| h.read != read.tip || h.lacks != lacks) {
            draft.change(Change::BranchHeld {
                read: read.tip.clone(),
                lacks,
            });
        }
        return;
    }
    if draft.line.doc.held.is_some() {
        draft.change(Change::BranchReleased);
    }
    if draft.line.doc.base.as_ref() != Some(&read.tip) {
        draft.change(Change::BranchMoved {
            from: draft.line.doc.base.clone(),
            to: read.tip.clone(),
        });
    }
}

/// The work of submissions that the branch was found to hold already.
#[derive(Clone, Debug)]
pub struct FoundLanded {
    /// The branch's revision that it was read at.
    pub at: Rev,
    /// Each submission, with the commit that landed it.
    pub landed: Vec<(u64, Rev)>,
}

/// The submissions that are read for that: those in the queue that no
/// combination on the branch's revision `at` holds. One of a group that is not
/// whole is none yet: it lands or leaves with the others.
pub fn unformed(line: &Line, at: &Rev) -> Vec<(u64, Rev)> {
    let incomplete = line.doc.named.incomplete();
    line.subs
        .values()
        .filter(|s| !s.state.is_out() && s.state != State::Landing)
        .filter(|s| !formed(line, at, s.id) && !incomplete.contains(&s.id))
        .map(|s| (s.id, s.head.clone()))
        .collect()
}

/// Whether a combination on `at` holds submission `id`.
fn formed(line: &Line, at: &Rev, id: u64) -> bool {
    let combinations = &line.doc.candidates;
    combinations
        .iter()
        .any(|c| c.on == *at && c.submissions.contains(&id))
}

pub(super) fn found_landed(draft: &mut Draft, found: &FoundLanded) -> Result<(), Refusal> {
    if draft.line.doc.base.as_ref() != Some(&found.at) {
        return Err(Refusal::ReadAgain);
    }
    let unformed: BTreeSet<u64> = unformed(&draft.line, &found.at)
        .into_iter()
        .map(|(id, _)| id)
        .collect();
    let mut by: BTreeMap<&Rev, Vec<u64>> = BTreeMap::new();
    for (id, to) in found.landed.iter().filter(|(id, _)| unformed.contains(id)) {
        by.entry(to).or_default().push(*id);
    }
    for (to, submissions) in by {
        draft.apart(|draft| {
            draft.change(Change::FoundLanded {
                submissions,
                to: to.clone(),
            });
        });
    }
    Ok(())
}

/// Work that no required check reads lands beside the queue, with nothing
/// run. Its submissions are read one at a time, each on what those before it
/// make of the branch.
#[derive(Clone, Debug)]
pub struct BesideRead {
    /// The gate in force.
    pub gate: Gate,
    /// The submissions that are not read so: those that wait for an approval
    /// of their head, and the takes that wait.
    pub passed_over: BTreeSet<u64>,
    /// Those of them that wait while the branch's own work is in its base's
    /// queue, takes of that base: a combination of one holds no other work
    /// back.
    pub waiting_takes: BTreeSet<u64>,
    /// The required checks that make files, of which the branch's revision
    /// names no signed result: while there is one, all work takes the queue,
    /// whose run holds it.
    pub missing: Vec<Asked>,
    /// Each submission read so far, in order.
    pub read: Vec<(u64, BesideFound)>,
}

/// How the work of a submission was read beside the queue.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum BesideFound {
    /// Some required check reads it at the branch's revision, or it cannot
    /// be read: it takes the queue as any submission.
    Queue,
    /// It takes the queue behind that submission, for that.
    Behind(u64, BesideWhy),
    /// It lands beside the queue.
    Lands {
        /// The branch's revision with it.
        formed: Rev,
        /// Its landing commit.
        commit: Rev,
    },
}

/// The next submission to read beside the queue.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct NextBeside {
    /// Its number.
    pub submission: u64,
    /// The submissions ahead of it in the queue, whose work it meets first.
    pub ahead: Vec<u64>,
}

/// Which submission of `line` is read next beside the queue; none where each
/// was, where none may land so, and on a revision that no named verdict
/// covers, whose work takes the queue, for a landing that names one
/// (`a-landing-beside-names-its-own-verdict-passed-with-nothing-run`).
pub fn next_beside(line: &Line, read: &BesideRead) -> Option<NextBeside> {
    let at = &read.gate.at;
    if !read.gate.covered(line) || line.doc.covered_by.is_none() || !read.missing.is_empty() {
        return None;
    }
    let landed = line.landed();
    let live: Vec<&Submission> = line
        .subs
        .values()
        .filter(|s| !s.state.is_out() && s.state != State::Landing)
        .filter(|s| !read.passed_over.contains(&s.id))
        .collect();
    let lands: BTreeSet<u64> = read
        .read
        .iter()
        .filter(|(_, r)| matches!(r, BesideFound::Lands { .. }))
        .map(|(id, _)| *id)
        .collect();
    let after = read.read.last().map_or(0, |(id, _)| *id);
    let kept_out = line.doc.named.kept_out();
    let next = live.iter().find(|s| {
        // An entry whose after-entries have not landed waits; and of an
        // act's heads only the leading ones land beside, each after the one
        // before it.
        let act = line
            .subs
            .values()
            .filter(|o| s.act.is_some() && o.act == s.act && o.id < s.id)
            .map(|o| o.id);
        let clear = |id: u64| landed.contains(&id) || lands.contains(&id);
        s.id > after
            && s.beside.is_none()
            && !kept_out.contains(&s.id)
            && !formed(line, at, s.id)
            && s.after.iter().copied().chain(act).all(clear)
    })?;
    let ahead = live
        .iter()
        .filter(|a| a.id != next.id && !lands.contains(&a.id))
        .filter(|a| a.priority > next.priority || (a.priority == next.priority && a.id < next.id))
        .map(|a| a.id)
        .collect();
    Some(NextBeside {
        submission: next.id,
        ahead,
    })
}

pub(super) fn beside(draft: &mut Draft, read: &BesideRead) -> Result<(), Refusal> {
    read.gate.check(&draft.line)?;
    let Some(covering) = draft.line.doc.covered_by.clone() else {
        return Ok(());
    };
    // Each is taken in the order it is asked for in, so none lands that a
    // change since its reading put behind another.
    let mut so_far = BesideRead {
        read: Vec::new(),
        ..read.clone()
    };
    let mut commits = Vec::new();
    for (id, found) in &read.read {
        if next_beside(&draft.line, &so_far).is_none_or(|next| next.submission != *id) {
            return Err(Refusal::ReadAgain);
        }
        so_far.read.push((*id, found.clone()));
        if let BesideFound::Lands { formed, commit } = found {
            commits.push(LandingCommitRecord {
                id: *id,
                commit: commit.clone(),
                tested: formed.clone(),
            });
        }
    }
    let Some(to) = commits.last().map(|c| c.commit.clone()) else {
        return Ok(());
    };
    draft.change(Change::LandingStarted(Box::new(LandingIntent {
        ids: commits.iter().map(|c| c.id).collect(),
        from: read.gate.at.clone(),
        to,
        commits,
        beside: true,
        // The branch it lands as is covered by the verdict that covered the
        // revision it landed on.
        covering: Some(covering),
        refused: None,
    })));
    Ok(())
}

/// The combinations at the front of the queue that may land.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Ready {
    /// None may.
    Nothing,
    /// These passed, and wait for a deeper one under test.
    Waits {
        /// The newest submission of each.
        submissions: Vec<u64>,
        /// For what, and until when.
        held: Held,
    },
    /// These land together, in order.
    Lands(Vec<Candidate>),
}

/// The combinations of `chain`, the queue in order, that may land at `now`
/// under `rules`.
pub fn ready(line: &Line, rules: &Rules, chain: &[String], now: &str) -> Ready {
    let mut combinations: Vec<Candidate> = chain
        .iter()
        .filter_map(|id| line.candidate(id).cloned())
        .collect();
    let n = match rules.batch {
        true => landable(&combinations, true),
        // What is past the bound of one landing goes with the next.
        false => landable(&combinations, false).min(crate::line::LANDS_AT_ONCE),
    };
    if n == 0 {
        return Ready::Nothing;
    }
    if let Some(held) = held(&combinations, n, rules.hold, now) {
        let passed = |c: &&Candidate| c.state == CandidateState::Passed;
        return Ready::Waits {
            submissions: combinations[..n]
                .iter()
                .filter(passed)
                .map(Candidate::newest)
                .collect(),
            held,
        };
    }
    combinations.truncate(n);
    Ready::Lands(combinations)
}

/// The combination of `landing`, those that land together, whose verdict
/// `c`, one of them, lands on: its own, or, deepest first, the deepest's.
pub fn verdict_of<'c>(landing: &'c [Candidate], c: &'c Candidate) -> &'c Candidate {
    match (c.state, landing.last()) {
        (CandidateState::Passed, _) | (_, None) => c,
        (_, Some(deepest)) => deepest,
    }
}

/// The signed results on the combinations that are ready to land, read again
/// (`a-landing-reads-its-verdict-again-from-the-signed-runs`).
#[derive(Clone, Debug)]
pub struct Prove {
    /// The gate in force.
    pub gate: Gate,
    /// The queue in order.
    pub chain: Vec<String>,
    /// The results on those combinations, and of each key that they
    /// replayed or failed.
    pub results: Vec<ResultLine>,
    /// What says which gate it is: `<branch>'s policy at <revision>`.
    pub policy: String,
    /// The list of quarantined tests.
    pub list: verdict::List,
    /// The checks that each combination cannot change, by its id, by this
    /// host's own reading, where a pass is signed by nobody.
    pub unaffected: BTreeMap<String, Unaffected>,
    /// The required checks that make files at each combination, by its id.
    pub making: BTreeMap<String, Vec<Asked>>,
    /// The signed results that the branch's revision names.
    pub before: Trailers,
    /// The checks that make files that each combination cannot change, by its
    /// id, by this host's own reading of the change from the branch's revision
    /// to it. One with no reading is not there, and copies no trailer.
    pub unchanged: BTreeMap<String, BTreeSet<String>>,
    /// The passes of runs by `--again` that take the place of those.
    pub repairs: Vec<Repair>,
}

/// What a landing's signed results come to.
#[derive(Clone, Debug, Default)]
pub struct Proven {
    /// The passes that no signed result bears out, by the combination whose
    /// verdict each is of.
    pub unsigned: Vec<(String, Vec<crate::records::FailedTask>)>,
    /// The checks that run again and blame nobody, by the combination and the
    /// run of it that the next one follows.
    pub again: BTreeMap<(String, usize), BTreeSet<String>>,
}

impl Prove {
    /// The required checks that make files at `c`.
    fn making(&self, c: &Candidate) -> &[Asked] {
        self.making.get(&c.id).map(Vec::as_slice).unwrap_or(&[])
    }

    /// What the signed results come to for the combinations of `line` that
    /// land. The turn is at `now`.
    pub fn read(&self, line: &Line, now: &str) -> Proven {
        let mut proven = Proven::default();
        let Ready::Lands(landing) = ready(line, &self.gate.rules, &self.chain, now) else {
            return proven;
        };
        for c in &landing {
            if verdict_of(&landing, c).id != c.id {
                continue;
            }
            let unaffected = || self.unaffected.get(&c.id).cloned().unwrap_or_default();
            let making = tasks(self.making(c));
            let missing = tasks(&missing(&self.before, self.making(c)));
            let read = unborne(
                c,
                &self.results,
                &self.gate.rules,
                &self.policy,
                self.gate.home.as_deref(),
                &self.list,
                Filed {
                    files: Files {
                        now,
                        making: &making,
                    },
                    missing: &missing,
                },
                &unaffected,
            );
            if !read.unsigned.is_empty() {
                proven.unsigned.push((c.id.clone(), read.unsigned));
            }
            for (run, task) in read.again {
                let of = proven.again.entry((c.id.clone(), run)).or_default();
                of.insert(task);
            }
        }
        // One that the runs passed and that its commit can still name no
        // signed result of runs again too.
        for (c, named) in self.names(line, now) {
            let Err(Lacks(lacks)) = named else {
                continue;
            };
            for asked in lacks {
                let Some(run) = last_run_of(&c, &asked, &self.gate.rules) else {
                    continue;
                };
                let of = proven.again.entry((c.id.clone(), run)).or_default();
                of.insert(asked.task);
            }
        }
        proven
    }

    /// The passes of `c` that count for its checks that make files, each with
    /// the system that it is read on.
    fn counted(&self, c: &Candidate, now: &str) -> Vec<ResultLine> {
        let rules = &super::checks::gate_of(c, &self.gate.rules);
        let making = tasks(self.making(c));
        let home = self.gate.home.as_deref();
        let signed = SignedResults {
            results: &self.results,
            combination: &c.revision,
            rules,
            home,
            list: &self.list,
            files: Files {
                now,
                making: &making,
            },
        };
        let ends = c.runs.iter().filter_map(|r| r.ended.as_ref());
        let never_cached: BTreeSet<&String> = ends.flat_map(|e| &e.never_cached).collect();
        let mut counted: Vec<ResultLine> = Vec::new();
        for asked in self.making(c) {
            let places = asked.places(rules);
            let found = signed.answering(
                &asked.task,
                asked.system.as_deref(),
                places.as_ref(),
                never_cached.contains(&asked.task),
            );
            counted.extend(found.into_iter().map(|r| ResultLine {
                system: r.system_as_read(home).map(str::to_string),
                ..r.clone()
            }));
        }
        counted
    }

    /// The checks of each combination that lands on its own verdict that no
    /// result counts for, and whose trailer the branch's revision has: each is
    /// copied only where the change is read not to reach it.
    pub fn to_read(&self, line: &Line, now: &str) -> Vec<(Candidate, Vec<String>)> {
        let mut found = Vec::new();
        for (c, named) in self.names(line, now) {
            let Err(Lacks(lacks)) = named else {
                continue;
            };
            let copies = |asked: &Asked| signed::copied(&self.before, asked).is_some();
            let lacks: Vec<Asked> = lacks.into_iter().filter(copies).collect();
            if !lacks.is_empty() {
                found.push((c, tasks(&lacks)));
            }
        }
        found
    }

    /// What the commit of each combination that lands names, in order.
    pub fn names(&self, line: &Line, now: &str) -> Vec<(Candidate, Result<Names, Lacks>)> {
        let Ready::Lands(landing) = ready(line, &self.gate.rules, &self.chain, now) else {
            return Vec::new();
        };
        let read_as_changed = BTreeSet::new();
        let mut earlier = Trailers::new();
        let mut all = Vec::new();
        for c in &landing {
            let later = verdict_of(&landing, c).id != c.id;
            let counted = match later {
                true => Vec::new(),
                false => self.counted(c, now),
            };
            let named = names(&LandingOf {
                later,
                pushes: self.gate.rules.pushes,
                asked: self.making(c),
                counted: &counted,
                before: &self.before,
                unchanged: self.unchanged.get(&c.id).unwrap_or(&read_as_changed),
                earlier: &earlier,
                repairs: &self.repairs,
                now,
            });
            if let Ok(Names::Results(named)) = &named {
                earlier.clone_from(named);
            }
            all.push((c.clone(), named));
        }
        all
    }
}

/// The checks of `asked`, each once.
pub(crate) fn tasks(asked: &[Asked]) -> Vec<String> {
    let tasks: BTreeSet<&String> = asked.iter().map(|a| &a.task).collect();
    tasks.into_iter().cloned().collect()
}

/// The last run of the row of `c` that holds `asked` on its system.
fn last_run_of(c: &Candidate, asked: &Asked, rules: &Rules) -> Option<usize> {
    let holds = |n: &usize| {
        let run = &c.runs[*n];
        run.follows.is_none()
            && (asked.system.is_none() || run.system.is_none() || run.system == asked.system)
            && super::checks::given_checks(c, run, rules).contains(&asked.by)
    };
    let root = (0..c.runs.len()).find(holds)?;
    let next = |cur: &usize| c.runs.iter().position(|r| r.follows == Some(*cur));
    std::iter::successors(Some(root), next).last()
}

/// Whether run `n` of `c` ran `task` by its name with no saved answer, so one
/// more run of it makes nothing else.
fn ran_afresh(c: &Candidate, n: usize, task: &str) -> bool {
    let run = &c.runs[n];
    run.no_replay && run.follows.is_some() && run.checks.iter().any(|t| t == task)
}

/// A combination whose pass no signed result bears out is read failed for
/// each such check, with why. Its runs stand as written: testing it again
/// signs nothing new, so nothing runs again, and its newest submission is
/// blamed once
/// (`a-pass-no-signed-result-bears-out-blames-its-entry-once-with-why`).
///
/// A check that makes files whose pass answers no more is no fault of the
/// work: its combination is under test again, by one run of that check with no
/// saved answer, and it lands once that passed.
pub(super) fn prove(draft: &mut Draft, prove: &Prove) -> Result<(), Refusal> {
    prove.gate.check(&draft.line)?;
    let Proven {
        mut unsigned,
        again,
    } = prove.read(&draft.line, &draft.turn.at);
    // One that ran so already and still names nothing would run without end.
    let mut runs: Vec<(String, usize, Vec<String>)> = Vec::new();
    for ((id, run), tasks) in again {
        let Some(c) = draft.line.candidate(&id) else {
            continue;
        };
        let (ran, tasks): (Vec<String>, Vec<String>) =
            tasks.into_iter().partition(|task| ran_afresh(c, run, task));
        if !ran.is_empty() {
            let system = c.runs[run].system.as_deref();
            let failed = ran.iter().map(|task| nothing_named(task, system)).collect();
            unsigned.push((id.clone(), failed));
        }
        if !tasks.is_empty() {
            runs.push((id, run, tasks));
        }
    }
    let mut failed: BTreeMap<String, Vec<FailedTask>> = BTreeMap::new();
    for (combination, tasks) in unsigned {
        failed.entry(combination).or_default().extend(tasks);
    }
    runs.retain(|(id, ..)| !failed.contains_key(id));
    for (combination, failed) in failed {
        draft.change(Change::PassUnsigned {
            combination,
            failed,
            window: draft.line.window(prove.gate.rules.parallel),
        });
    }
    let mut again = BTreeSet::new();
    for (combination, run, tasks) in runs {
        if again.insert(combination.clone()) {
            draft.change(Change::TestedAgain {
                combination: combination.clone(),
            });
        }
        draft.follow_up(&combination, run, tasks, true);
    }
    Ok(())
}

/// The check `task` on `system`, of which a run with no saved answer passed
/// and left no signed result that a landing can name.
fn nothing_named(task: &str, system: Option<&str>) -> FailedTask {
    FailedTask {
        task: task.into(),
        hash: String::new(),
        log: None,
        flaky: None,
        system: system.map(str::to_string),
        not_run: None,
        failed_by: Vec::new(),
        failed_by_left_out: 0,
        unsigned: None,
        unsigned_pass: Some(
            "its run passed it and pushed no file of it with a signed result".into(),
        ),
        settings: Vec::new(),
    }
}

/// The combinations that are ready land, by their commits, which the clone
/// alone holds until the branch moves.
#[derive(Clone, Debug)]
pub struct Land {
    /// The gate in force.
    pub gate: Gate,
    /// The queue in order.
    pub chain: Vec<String>,
    /// Each submission that lands, with its commit, in order.
    pub commits: Vec<(u64, Rev)>,
}

pub(super) fn land(draft: &mut Draft, land: &Land) -> Result<(), Refusal> {
    land.gate.check(&draft.line)?;
    if draft.line.doc.landing.is_some() {
        return Err(Refusal::ReadAgain);
    }
    let landing = match ready(&draft.line, &land.gate.rules, &land.chain, &draft.turn.at) {
        Ready::Lands(landing) => landing,
        Ready::Nothing | Ready::Waits { .. } => return Err(Refusal::ReadAgain),
    };
    if draft.named() {
        // What asks a submission out goes before a landing. One whose way out
        // the store refused stays out of it, and holds no other work.
        let owed = draft.line.doc.named.owed();
        if !owed.is_empty() {
            let changes = draft.changes.len();
            answer(draft);
            if draft.changes.len() > changes {
                return Ok(());
            }
            let mut lands = landing.iter().flat_map(|c| &c.submissions);
            if lands.any(|id| owed.contains(id)) {
                return Err(Refusal::ReadAgain);
            }
        }
        let ids: Vec<&str> = landing.iter().map(|c| c.id.as_str()).collect();
        draft.ordered(&ids)?;
        // What a landing before it added to the gate runs first.
        let lacks = super::forming::lacking(&draft.line, &land.gate);
        if ids.iter().any(|id| lacks.iter().any(|l| l == id)) {
            return Err(Refusal::ReadAgain);
        }
    }
    let ids: Vec<u64> = landing.iter().map(Candidate::newest).collect();
    let (Some(deepest), Some((_, to))) = (landing.last(), land.commits.last()) else {
        return Err(Refusal::ReadAgain);
    };
    if !ids.iter().eq(land.commits.iter().map(|(id, _)| id)) {
        return Err(Refusal::ReadAgain);
    }
    let commits = landing
        .iter()
        .zip(&land.commits)
        .map(|(c, (id, commit))| LandingCommitRecord {
            id: *id,
            commit: commit.clone(),
            tested: verdict_of(&landing, c).revision.clone(),
        })
        .collect();
    draft.change(Change::LandingStarted(Box::new(LandingIntent {
        ids,
        from: land.gate.at.clone(),
        to: to.clone(),
        commits,
        beside: false,
        // The branch it lands as is covered by the verdict its last commit
        // names, the deepest combination's, at that commit.
        covering: Some(CoveringVerdict {
            at: to.clone(),
            result: deepest.result_word().into(),
            ran: deepest.ran as u64,
            replayed: deepest.replayed as u64,
        }),
        refused: None,
    })));
    Ok(())
}

/// What the push of a landing came to.
#[derive(Clone, Debug)]
pub struct Pushed {
    /// The landing, by the revision that it was decided on.
    pub from: Rev,
    /// The revision that it lands.
    pub to: Rev,
    /// What it came to.
    pub came: Came,
}

/// What the push of a landing can come to.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Came {
    /// The branch holds it.
    Holds {
        /// The gates of the repository's branches, where this is its default
        /// branch and they are others than at its landing before, or it had
        /// none.
        changed: Option<Box<GatesChanged>>,
    },
    /// The forge refused it, with the branch where it was expected.
    Refused(Words),
    /// The branch was found elsewhere, or gone.
    Elsewhere(Option<Rev>),
    /// The branch is where it was expected, and this host does not hold the
    /// landing's commit.
    Lost,
    /// The branch is where it was expected, and a submission of the landing may
    /// not land any more, so it was not pushed.
    Withheld,
    /// The branch is where it was expected, and this host holds the landing's
    /// commit, so it can be pushed.
    Ready,
    /// The branch's lead ref no longer named this host, so nothing moved.
    /// It is no refusal of the work, by sluice or by the forge.
    LeadLost,
    /// The remote refused to move the lead ref, which still named this host,
    /// with these words. It is no refusal of the work either: this host can
    /// not push to the branch's repository.
    LeadRefused(String),
}

/// The open landing is pushed, unless a push of it is on its way, a submission
/// of it is to leave, or this process did not read the branch yet.
pub(super) fn push(draft: &mut Draft) {
    answer(draft);
    let Some(push) = push_of(&draft.line) else {
        return;
    };
    // Its start has its place in the order before anything is pushed.
    let own = &draft.line.own;
    let began = |e: &Event| matches!(e, Event::LandingStarted(e) if e.landing_id == push.landing);
    if own.push != Pushing::Free || own.waiting.iter().any(began) {
        return;
    }
    // The second push in a row with no known end, and each after it, makes the
    // next wait. No other host would fare better at the same remote.
    let unanswered = own.unanswered.as_ref();
    if unanswered.is_some_and(|tries| super::log::still_waits(tries, 1, &draft.turn.at)) {
        return;
    }
    let act = Act::new(draft.act_id(), within(ActKind::PushRef), Job::Push(push));
    draft.reads.push(act);
}

/// The push of the open landing of `line` that this process makes in its term;
/// none where it leads none, or no landing is open.
pub fn push_of(line: &Line) -> Option<LandingPush> {
    let landing = line.doc.landing.as_ref()?;
    Some(LandingPush {
        landing: line.doc.named.landing.clone()?,
        from: landing.from.clone(),
        to: landing.to.clone(),
        term: line.own.term?,
    })
}

/// The push of a landing ended. Where its answer is not known, it can still
/// move the branch: the lead takes a new term, moves the lead ref to it, and
/// reads the branch before it says anything of the landing.
pub(super) fn push_ended(draft: &mut Draft, push: &LandingPush, end: &End<Outcome>) {
    let named = &draft.line.doc.named;
    let open = named.landing.as_deref() == Some(&push.landing);
    if !open
        || !named.leads(&draft.turn.client, push.term)
        || draft.line.own.term != Some(push.term)
    {
        return;
    }
    match end {
        End::Done(Outcome::Pushed(came)) => {
            let (from, to) = (push.from.clone(), push.to.clone());
            let came = came.clone();
            if !matches!(came, Came::LeadLost) {
                draft.line.own.push = Pushing::Free;
            }
            pushed(draft, &Pushed { from, to, came });
        }
        _ => super::facts::take_lead(draft, push.term),
    }
}

pub(super) fn pushed(draft: &mut Draft, pushed: &Pushed) {
    let landing = draft.line.doc.landing.clone();
    let Some(landing) = landing.filter(|l| l.from == pushed.from && l.to == pushed.to) else {
        return;
    };
    match &pushed.came {
        Came::Holds { changed } => {
            // One that the store refused holds back no landing.
            if let Some(changed) = changed.clone() {
                draft.apart(|draft| draft.change(Change::GatesChanged(changed)));
            }
            // Whoever reads the branch next reads the gate before the landing
            // and the one after it, and judges by them whether its verdict
            // covers the branch.
            draft.change(Change::Landed(Box::new(Landed {
                covering: landing.covering,
                commits: landing.commits,
                from: landing.from,
                to: landing.to,
                beside: landing.beside,
            })));
        }
        Came::Refused(words) => {
            let held = landing.refused.as_ref();
            let again = held.is_some_and(|r| r.words == words.as_str());
            if !(draft.named() && again) {
                draft.change(Change::LandingRefused {
                    words: words.clone(),
                });
            }
        }
        Came::Elsewhere(found) => {
            draft.change(Change::LandingDropped(WhyDropped::Moved {
                found: found.clone(),
            }));
        }
        Came::Lost => draft.change(Change::LandingDropped(WhyDropped::Lost)),
        Came::Withheld => draft.change(Change::LandingDropped(WhyDropped::Left)),
        // It is pushed again, unless a submission of it is to leave.
        Came::Ready => {}
        // A host that lost the lead decides nothing: the landing stands as
        // it was decided, its submissions keep their places, and whoever
        // leads next pushes it or forms it again
        // (`one-lead-advances-a-branch-at-a-time@49c042012573`).
        Came::LeadLost | Came::LeadRefused(_) => return,
    }
    // A request that came during the landing is answered as it ends.
    if draft.named() {
        answer(draft);
    }
}
