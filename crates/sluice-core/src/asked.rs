//! The checks asked for at a landed revision
//! (`sluice-runs-named-checks-at-a-landed-revision-when-asked@b46bad36b85c`):
//! the ask, what it opens, and the answer. No submission, combination or
//! landing reads any of it.

use std::collections::{BTreeMap, BTreeSet};

use anyhow::Result;
use serde::Serialize;
use sluice_seams::{Named, Outcome, ResultAsk, Rev, TasksOf};

use crate::line::Line;
use crate::machine::checks::{in_a_row, NOT_RUN_BOUND};
use crate::machine::forming::Gate;
use crate::machine::runs::no_result;
use crate::machine::{asks, Change, Request};
use crate::policy::{CheckPlace, Flaky, Policy, Pool, Rules};
use crate::records::{
    AskedCheck, AskedChecks, CheckOutcome, Ended, FailedTask, ResultKind, ResultLine, RunState,
    SystemRun,
};
use crate::Sluice;

/// An ask that named a revision the branch holds and checks it has: what is
/// written, and what a wait reads.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, serde::Deserialize)]
pub struct Asked {
    pub branch: String,
    pub revision: Rev,
    pub checks: Vec<AskedFor>,
    /// Who asks, where it is written: the agent whose session it is, and else
    /// `operator`.
    pub by: String,
    /// `--again`: each check runs once more, whatever is known of it.
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub again: bool,
    /// The id of the request with `--again` that a wait follows; none until
    /// it is written, and for an ask that joins what is known.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub request: Option<String>,
}

/// A check asked for, and the tasks it has at the revision, sorted.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, serde::Deserialize)]
pub struct AskedFor {
    pub check: String,
    pub tasks: Vec<String>,
}

/// Why an ask is refused, with nothing written.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum AskRefusal {
    /// The branch does not exist.
    NoBranch(String),
    /// The branch's policy names no such branch.
    NotManaged(String),
    /// The revision is a branch's name.
    BranchNamed(String),
    /// More than one commit begins so.
    NotUnique(String),
    /// It names no commit and no tag.
    NoCommit { revision: String, branch: String },
    /// This host holds no commit and no tag of that name, and a status asks
    /// no remote for one.
    NotHere { revision: String },
    /// The branch does not hold the commit; these branches do.
    NotHeld {
        named: String,
        revision: Rev,
        branch: String,
        held_by: Vec<String>,
    },
    /// The forms can not hold a check's name: which, and why.
    Unfit(String),
    /// No run would run anything of these checks.
    NoTasks { revision: Rev, checks: Vec<NoTasks> },
}

/// A check that no run would run anything of.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct NoTasks {
    pub check: String,
    /// The tasks it names that the runner keeps out of its CI mode; empty
    /// where no task has the name.
    pub kept_out: Vec<String>,
}

impl std::fmt::Display for AskRefusal {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            AskRefusal::NoBranch(b) => write!(f, "there is no branch {b}"),
            AskRefusal::Unfit(why) => f.write_str(why),
            AskRefusal::NotManaged(b) => write!(
                f,
                "no [branches] table of .config/sluice.toml names {b}, so sluice runs no check \
                 for it"
            ),
            AskRefusal::BranchNamed(r) => write!(
                f,
                "{r} is a branch, which names another commit tomorrow: name a commit or a tag"
            ),
            AskRefusal::NotUnique(r) => {
                write!(f, "more than one commit begins with {r}: give more of it")
            }
            AskRefusal::NoCommit { revision, branch } => write!(
                f,
                "{revision} names no commit that {branch} holds, and no tag"
            ),
            AskRefusal::NotHere { revision } => write!(
                f,
                "this host holds no commit and no tag {revision}, and a status asks no remote: \
                 name the commit"
            ),
            AskRefusal::NotHeld {
                named,
                revision,
                branch,
                held_by,
            } => {
                write!(f, "{branch} does not hold {named}")?;
                if named != revision.as_str() {
                    write!(f, ", the commit {}", revision.short())?;
                }
                match held_by.as_slice() {
                    [] => Ok(()),
                    held => write!(f, "; {} does: name it with --branch", held.join(" and ")),
                }
            }
            AskRefusal::NoTasks { revision, checks } => {
                let said: Vec<String> = checks
                    .iter()
                    .map(|n| match n.kept_out.is_empty() {
                        true => format!("no task of {} has {}", revision.short(), n.check),
                        false => format!(
                            "every task of {} at {} is kept out of CI by the runner: {}",
                            n.check,
                            revision.short(),
                            n.kept_out.join(", ")
                        ),
                    })
                    .collect();
                write!(f, "{}", said.join("; "))
            }
        }
    }
}

/// Where a check, or its run on one system, stands.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, serde::Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Stands {
    Passed,
    Failed,
    Running,
    Waiting,
    /// No result of it counts and no ask of it stands: a status's alone.
    NotAsked,
    /// Not asked, at a commit that the branch's own list went past: it asked
    /// for the check at an older commit and then at a newer one. A status's
    /// alone.
    PassedOver,
}

impl Stands {
    pub fn word(self) -> &'static str {
        match self {
            Stands::Passed => "passed",
            Stands::Failed => "failed",
            Stands::Running => "running",
            Stands::Waiting => "waiting",
            Stands::NotAsked => "not asked",
            Stands::PassedOver => "passed over",
        }
    }

    /// Whether nothing more comes of it.
    pub fn ended(self) -> bool {
        matches!(self, Stands::Passed | Stands::Failed)
    }
}

/// How a check failed.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, serde::Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Cause {
    /// A task failed, and a record of its result says so.
    Failed,
    /// The branch's time limit ended its run.
    TimeLimit,
    /// Its run gave no result as often as sluice tries one again.
    NoResult,
}

/// What `sluice check` answers, its fields in the order of its keys: the
/// form that `sluice check --json` prints.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, serde::Deserialize)]
pub struct Answer {
    pub branch: String,
    pub checks: Vec<CheckAnswer>,
    /// The request with `--again` that this answers alone.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub request: Option<String>,
    pub revision: Rev,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, serde::Deserialize)]
pub struct CheckAnswer {
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub cause: Option<Cause>,
    pub check: String,
    /// The commit that the branch's own list ran it at in place of this one,
    /// where it is passed over.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub ran_at: Option<Rev>,
    pub runs: Vec<RunAnswer>,
    pub state: Stands,
    pub tasks: Vec<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub why: Option<String>,
}

/// A check on one system the policy asks it on, or on any one.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, serde::Deserialize)]
pub struct RunAnswer {
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub asked_at: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub cause: Option<Cause>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub ended_at: Option<String>,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub failed: Vec<FailedAnswer>,
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub flaky: bool,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub host: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub log: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub pool: Option<String>,
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub replayed: bool,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub signer: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub started_at: Option<String>,
    pub state: Stands,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub system: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub took_ms: Option<u64>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub why: Option<String>,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, serde::Deserialize)]
pub struct FailedAnswer {
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub log: Option<String>,
    pub task: String,
}

impl RunAnswer {
    fn of(state: Stands, system: Option<&str>) -> RunAnswer {
        RunAnswer {
            asked_at: None,
            cause: None,
            ended_at: None,
            failed: Vec::new(),
            flaky: false,
            host: None,
            log: None,
            pool: None,
            replayed: false,
            signer: None,
            started_at: None,
            state,
            system: system.map(str::to_string),
            took_ms: None,
            why: None,
        }
    }

    /// The machine that `by`, a claim or a record's word for one, names.
    fn on(mut self, by: Option<&str>) -> RunAnswer {
        match by.and_then(|b| b.strip_prefix("pool/")) {
            Some(rest) => self.pool = rest.split('/').next().map(str::to_string),
            None => self.host = by.map(str::to_string),
        }
        self
    }
}

impl Answer {
    /// The ask it answers, which a wait reads again.
    pub fn asked(&self) -> Asked {
        let of = |c: &CheckAnswer| AskedFor {
            check: c.check.clone(),
            tasks: c.tasks.clone(),
        };
        Asked {
            branch: self.branch.clone(),
            revision: self.revision.clone(),
            checks: self.checks.iter().map(of).collect(),
            by: String::new(),
            again: self.request.is_some(),
            request: self.request.clone(),
        }
    }
}

impl CheckAnswer {
    fn of(asked: &AskedFor, runs: Vec<RunAnswer>) -> CheckAnswer {
        // Failed where any run failed, else running, else waiting, else not
        // asked, else passed over.
        let first = [
            Stands::Failed,
            Stands::Running,
            Stands::Waiting,
            Stands::NotAsked,
            Stands::PassedOver,
        ]
        .into_iter()
        .find_map(|s| runs.iter().find(|r| r.state == s));
        CheckAnswer {
            cause: first.and_then(|r| r.cause),
            check: asked.check.clone(),
            ran_at: None,
            state: first.map_or(Stands::Passed, |r| r.state),
            why: first.and_then(|r| r.why.clone()),
            tasks: asked.tasks.clone(),
            runs,
        }
    }

    /// Whether every run of it ended, so nothing more comes of the ask.
    pub fn ended(&self) -> bool {
        self.runs.iter().all(|r| r.state.ended())
    }
}

/// Where one check stands on one system, read from the branch's records.
pub(crate) enum Standing {
    /// A run of the entry holds something of it still, the last of its
    /// chain by its index.
    Live(usize),
    /// The results at the revision answer it: passed, or failed as flaky.
    Settled(RunAnswer),
    /// Nothing answers it: how its last run ended, where one did.
    Unanswered(Option<RunAnswer>),
}

/// What a check of a revision is read from.
pub(crate) struct ReadFrom<'r> {
    pub branch: &'r str,
    pub rules: &'r Rules,
    pub home: Option<&'r str>,
    pub revision: &'r Rev,
    /// The results of the revision, and every one of their keys.
    pub results: &'r [ResultLine],
    pub entry: Option<&'r AskedChecks>,
    /// This host, by whose own claim a run of its own files is held.
    pub host: &'r str,
    /// Each pool that takes none of the entry's open runs, with why.
    pub unpushing: Vec<(String, String)>,
    /// A check that runs once more stands as its run before left it, until the
    /// new one ends.
    pub judged: bool,
}

/// The chains of `runs`, each a run and those that follow it up, in order.
pub(crate) fn chains(runs: &[SystemRun]) -> Vec<Vec<usize>> {
    (0..runs.len())
        .filter(|n| runs[*n].follows.is_none())
        .map(|root| {
            let mut chain = vec![root];
            while let Some(next) = runs.iter().position(|r| r.follows == chain.last().copied()) {
                chain.push(next);
            }
            chain
        })
        .collect()
}

impl AskedChecks {
    /// What a chain still holds: the checks of its last run while that has
    /// not ended, else those it left with no outcome, to be run again.
    /// Empty once each has one, its time limit ended it, or its runs in a row
    /// gave no result as often as sluice tries one again.
    pub(crate) fn left(&self, chain: &[usize]) -> Vec<String> {
        let last = &self.runs[*chain.last().expect("a chain holds a run")];
        if !last.state.done() {
            return last.checks.clone();
        }
        if self.at_bound(chain) {
            return Vec::new();
        }
        let mut outcomes: BTreeMap<&String, &CheckOutcome> = BTreeMap::new();
        for run in chain.iter().map(|n| &self.runs[*n]) {
            // What a run held again is read from it alone: a job that was
            // lost ends a tag as one, and the next each task of it.
            outcomes.retain(|k, _| {
                !run.checks.contains(k) && !crate::machine::checks::stands_for_every(k)
            });
            let Some(ended) = &run.ended else {
                continue;
            };
            if ended.timed_out {
                return Vec::new();
            }
            outcomes.extend(&ended.outcomes);
        }
        let left: Vec<String> = outcomes
            .into_iter()
            .filter(|(_, o)| !matches!(o, CheckOutcome::Passed | CheckOutcome::Failed))
            .map(|(check, _)| check.clone())
            .collect();
        // What stands for every check of a run is each of them again.
        match left
            .iter()
            .any(|c| crate::machine::checks::stands_for_every(c))
        {
            true => self.runs[chain[0]].checks.clone(),
            false => left,
        }
    }

    /// Whether the runs of `chain` left a check with no result as often in a
    /// row as sluice tries one again, as a combination's may
    /// (`a-candidate-with-no-outcome-in-runs-in-a-row-reads-not-passed`).
    fn at_bound(&self, chain: &[usize]) -> bool {
        let last = *chain.last().expect("a chain holds a run");
        in_a_row(&self.runs, last) >= NOT_RUN_BOUND
    }

    /// Whether `tasks` need no run for one more request of them, by the ends of
    /// the runs alone: on each system that they ran on, the last chain that
    /// holds them goes on with one of them, or passed them all. What else such
    /// a run held is no matter of theirs.
    pub(crate) fn holds_or_passed(&self, tasks: &[String]) -> bool {
        self.rests(tasks, |chain| self.passed(chain, tasks))
    }

    /// Whether `tasks` need no run for a request of the branch's own list: as
    /// [`AskedChecks::holds_or_passed`], and where their runs failed too, since
    /// the list runs nothing a second time at one commit.
    pub(crate) fn holds_or_judged(&self, tasks: &[String]) -> bool {
        self.rests(tasks, |chain| self.judged(chain, tasks))
    }

    /// Whether, on each system that `tasks` ran on, the last chain that holds
    /// them goes on with one of them, or ended as `over` says; false where
    /// none holds them.
    fn rests(&self, tasks: &[String], over: impl Fn(&[usize]) -> bool) -> bool {
        let last = self.last_chains(tasks);
        !last.is_empty()
            && last
                .iter()
                .all(|chain| self.goes_with(chain, tasks) || over(chain))
    }

    /// The last chain that holds `tasks` on each system that they ran on.
    fn last_chains(&self, tasks: &[String]) -> Vec<Vec<usize>> {
        let mut last: BTreeMap<Option<&str>, Vec<usize>> = BTreeMap::new();
        for chain in chains(&self.runs) {
            if self.is_held_by(&chain, tasks) {
                last.insert(self.runs[chain[0]].system.as_deref(), chain);
            }
        }
        last.into_values().collect()
    }

    /// On each system that `tasks` ran on, the last chain that is over for them
    /// and says what they came to; none where no chain there does yet. While
    /// they run once more, that is the chain before.
    fn judged_chains(&self, tasks: &[String]) -> Vec<Option<Vec<usize>>> {
        let mut judged: BTreeMap<Option<&str>, Option<Vec<usize>>> = BTreeMap::new();
        for chain in chains(&self.runs) {
            if self.is_held_by(&chain, tasks) {
                let last = judged.entry(self.runs[chain[0]].system.as_deref());
                let last = last.or_default();
                if self.judged(&chain, tasks) {
                    *last = Some(chain);
                }
            }
        }
        judged.into_values().collect()
    }

    /// Whether the first run of `chain` holds every one of `tasks`.
    fn is_held_by(&self, chain: &[usize], tasks: &[String]) -> bool {
        let holds = self.tasks_of_all(&self.runs[chain[0]].checks);
        tasks.iter().all(|t| holds.contains(t))
    }

    /// Whether `chain` still holds one of `tasks`, to be run or run again.
    fn goes_with(&self, chain: &[usize], tasks: &[String]) -> bool {
        let left = self.tasks_of_all(&self.left(chain));
        tasks.iter().any(|t| left.contains(t))
    }

    /// What the last end in `chain` that says something of `task`, by its own
    /// name or by one that stands for it, says of it.
    fn said_of(&self, chain: &[usize], task: &String) -> Option<&CheckOutcome> {
        chain.iter().rev().find_map(|n| {
            let ends = &self.runs[*n].ended.as_ref()?.outcomes;
            let of_name = |(name, _): &(&String, _)| self.tasks_of(name).contains(task);
            ends.get(task)
                .or_else(|| ends.iter().find(of_name).map(|(_, end)| end))
        })
    }

    /// Whether the last end in `chain` that says something of each of `tasks`
    /// says that it passed.
    fn passed(&self, chain: &[usize], tasks: &[String]) -> bool {
        let passed = |task| self.said_of(chain, task) == Some(&CheckOutcome::Passed);
        tasks.iter().all(passed)
    }

    /// Whether `chain` is over for `tasks` and says what they came to: each
    /// passed, one failed, or the runs gave no result as often as sluice
    /// tries one again or ran out of their time.
    fn judged(&self, chain: &[usize], tasks: &[String]) -> bool {
        let mut said = tasks.iter().map(|task| self.said_of(chain, task));
        let failed = said.any(|end| end == Some(&CheckOutcome::Failed));
        let timed_out = || {
            let mut ends = chain.iter().filter_map(|n| self.runs[*n].ended.as_ref());
            ends.any(|end| end.timed_out)
        };
        !self.goes_with(chain, tasks)
            && (failed || timed_out() || self.at_bound(chain) || self.passed(chain, tasks))
    }

    /// Whether the check asked for by the name `check` has its answer here on
    /// every system: a run on each is over and says what it came to, or the
    /// results alone answered it, so that none was opened. An answer stays one
    /// while the check runs once more. False where the branch's list gave the
    /// check up on a system before it had one. Whether the answer is a pass
    /// is the results' and the policy's to say: a run's end does not tell of a
    /// key that came to something else in another run.
    pub(crate) fn has_answer(&self, check: &str) -> bool {
        let mut checks = self.checks.iter().filter(|c| c.check == check);
        checks.any(|c| {
            let judged = self.judged_chains(&c.tasks);
            (c.listed || c.others)
                && !(c.wanted && judged.is_empty())
                && judged.iter().all(Option::is_some)
        })
    }

    /// Whether the last runs that judged the check asked for by the name
    /// `check` failed it on one system. It reads failed then, whatever is left
    /// on another, but for a branch that reads a flaky key as passed.
    pub(crate) fn failed_somewhere(&self, check: &str) -> bool {
        let mut checks = self.checks.iter().filter(|c| c.check == check);
        checks.any(|c| {
            let judged = self.judged_chains(&c.tasks);
            let mut judged = judged.iter().flatten();
            judged.any(|chain| !self.passed(chain, &c.tasks))
        })
    }

    /// Whether a run that holds a check of the branch's own list is under
    /// way: a machine took it and it has not closed, or it ended with one of
    /// the list's to be tried again, and a machine may take that retry as the
    /// lead last looked. Any other run that nobody took is not.
    pub(crate) fn list_goes(&self) -> bool {
        let goes = |chain: &Vec<usize>, c: &AskedCheck| {
            let last = &self.runs[*chain.last().expect("a chain holds a run")];
            match last.state {
                RunState::Closed => self.goes_with(chain, &c.tasks),
                RunState::Open if last.follows.is_none() || last.no_executor => false,
                _ => self
                    .tasks_of_all(&last.checks)
                    .iter()
                    .any(|t| c.tasks.contains(t)),
            }
        };
        let chains = chains(&self.runs);
        self.checks.iter().filter(|c| c.listed).any(|c| {
            let of = chains
                .iter()
                .filter(|chain| self.is_held_by(chain, &c.tasks));
            of.into_iter().any(|chain| goes(chain, c))
        })
    }

    /// The checks asked for that the name `name` in run `n` is of: the one of
    /// that name, or for a task run again each that its first run held.
    fn asked_by(&self, n: usize, name: &str) -> Vec<&AskedCheck> {
        let root = &self.runs[self.root_of(n)].checks;
        let of = |c: &&AskedCheck| {
            c.check == name || (root.contains(&c.check) && c.tasks.iter().any(|t| t == name))
        };
        self.checks.iter().filter(of).collect()
    }

    /// Whether the branch's list alone asked for each check of run `n`, and
    /// `list`, the list as it is now, names none of them.
    pub(crate) fn is_dropped(&self, n: usize, list: &[String]) -> bool {
        let names = &self.runs[n].checks;
        let off = |name: &String| {
            let mut of = self.asked_by(n, name).into_iter();
            self.is_the_lists_name(n, name) && of.all(|c| !list.contains(&c.check))
        };
        !names.is_empty() && names.iter().all(off)
    }

    fn is_the_lists_name(&self, n: usize, name: &str) -> bool {
        let of = self.asked_by(n, name);
        !of.is_empty() && of.iter().all(|c| c.of_list_alone())
    }

    /// Whether what still runs or waits of `tasks`, those of `check`, would go
    /// with the branch's list as it moves on, so that somebody else who wants
    /// them has to say so.
    pub(crate) fn goes_with_the_list(&self, check: &str, tasks: &[String]) -> bool {
        let named = self.checks.iter().find(|c| c.check == check);
        match named {
            Some(c) if !c.of_list_alone() => return false,
            Some(c) if c.wanted => return true,
            _ => {}
        }
        chains(&self.runs).iter().any(|chain| {
            let last = *chain.last().expect("a chain holds a run");
            self.is_held_by(chain, tasks)
                && self.left(chain).iter().any(|name| {
                    let of = self.tasks_of(name);
                    self.is_the_lists_name(last, name) && tasks.iter().any(|t| of.contains(t))
                })
        })
    }

    /// The branch's list is asked for at a newer commit, so each check that it
    /// alone asked for here and that no machine has taken waits here no more:
    /// it is wanted no more and leaves each open run that nobody claimed. A
    /// run left with no check closes with no end, and nothing of it is tried
    /// again. What somebody else asked for, and such a run held, is wanted.
    ///
    /// A check given up so is `listed` no more, since nothing else would tell
    /// it from one that the results answered with no run. It stays `listed`
    /// while a run of it goes on, which the list waits for.
    pub(crate) fn list_moves_on(&mut self, now: &str) {
        let waited = self.checks.iter().filter(|c| c.of_list_alone() && c.wanted);
        let mut given_up: BTreeSet<String> = waited.map(|c| c.check.clone()).collect();
        for c in self.checks.iter_mut().filter(|c| c.of_list_alone()) {
            c.wanted = false;
        }
        let held: Vec<bool> = self
            .checks
            .iter()
            .map(|c| self.holds_or_passed(&c.tasks))
            .collect();
        for chain in chains(&self.runs) {
            let last = *chain.last().expect("a chain holds a run");
            let run = &self.runs[last];
            if run.state != RunState::Open || run.claim.is_some() {
                continue;
            }
            let leave: BTreeSet<String> = run
                .checks
                .iter()
                .filter(|name| self.is_the_lists_name(last, name))
                .cloned()
                .collect();
            if leave.is_empty() {
                continue;
            }
            for name in &leave {
                let of = self.asked_by(last, name).into_iter();
                given_up.extend(of.map(|c| c.check.clone()));
            }
            // What an earlier run of the chain left of them is not to be run
            // again either.
            for n in &chain[..chain.len() - 1] {
                if let Some(end) = &mut self.runs[*n].ended {
                    end.outcomes.retain(|name, end| {
                        !leave.contains(name)
                            || matches!(end, CheckOutcome::Passed | CheckOutcome::Failed)
                    });
                }
            }
            let run = &mut self.runs[last];
            run.checks.retain(|name| !leave.contains(name));
            if run.checks.is_empty() {
                run.state = RunState::Closed;
                run.closed = Some(now.into());
                run.no_executor = false;
            }
        }
        let gone: Vec<bool> = self
            .checks
            .iter()
            .zip(held)
            .map(|(c, held)| held && !c.of_list_alone() && !self.holds_or_passed(&c.tasks))
            .collect();
        let goes: Vec<bool> = self
            .checks
            .iter()
            .map(|c| {
                let last = self.last_chains(&c.tasks);
                last.iter().any(|chain| self.goes_with(chain, &c.tasks))
            })
            .collect();
        for ((c, gone), goes) in self.checks.iter_mut().zip(gone).zip(goes) {
            c.wanted |= gone;
            c.listed &= goes || !given_up.contains(&c.check);
        }
    }

    /// The last chain on `system` whose first run holds every one of
    /// `tasks`; on any system where it is `None`. With `judged`, the last that
    /// is over for them and says what they came to, where there is one.
    fn chain_of(&self, tasks: &[String], system: Option<&str>, judged: bool) -> Option<Vec<usize>> {
        let of = |chain: &Vec<usize>| {
            let root = &self.runs[chain[0]];
            (system.is_none() || root.system.as_deref() == system) && self.is_held_by(chain, tasks)
        };
        let mut held: Vec<Vec<usize>> = chains(&self.runs).into_iter().filter(of).collect();
        let last = held.iter().rposition(|chain| self.judged(chain, tasks));
        match last.filter(|_| judged) {
            Some(last) => Some(held.swap_remove(last)),
            None => held.pop(),
        }
    }
}

/// How a task's results at the revision read on one system.
enum TaskReads<'r> {
    Passed {
        line: &'r ResultLine,
        flaky: bool,
    },
    /// Its key has a pass and a fail, read as failed.
    Flaky(&'r ResultLine),
    Failed(&'r ResultLine),
    Nothing,
}

impl ReadFrom<'_> {
    /// Whether `r`, of a check that may run in `places`, counts for the
    /// branch, as for its gate
    /// (`a-run-counts-only-through-a-signer-the-gate-trusts@0c24660ec0e1`).
    fn trusted(&self, r: &ResultLine, places: Option<&BTreeSet<CheckPlace>>) -> bool {
        let on = r.system_as_read(self.home);
        match (self.rules.signed, &r.executor) {
            (true, Some(e)) => r.signer.as_deref().is_some_and(|s| {
                self.rules.trusts_signed(s, e.confined, on) && self.rules.admits(places, s)
            }),
            (false, Some(e)) => self.rules.trusts_run(&e.kind, e.confined),
            // A replay in the host's own files names no executor, and
            // counts through the pass of its key.
            (false, None) => r.kind == ResultKind::Replayed,
            (true, None) => false,
        }
    }

    /// `task`, of a check that may run in `places`, on `system` by the
    /// results at the revision, each read as its key reads across every
    /// trusted one
    /// (`a-flaky-key-reads-as-the-policy-says-whatever-came-first`), or
    /// across those at the revision alone where a run of the entry says its
    /// runner never caches it
    /// (`a-never-cached-tasks-result-counts-for-the-revision-it-ran-on`).
    fn task(
        &self,
        task: &str,
        system: Option<&str>,
        places: Option<&BTreeSet<CheckPlace>>,
    ) -> TaskReads<'_> {
        let mut here: Vec<&ResultLine> = self
            .results
            .iter()
            .filter(|r| r.combination == *self.revision && r.worktree.is_none())
            .filter(|r| r.task == task && r.system_as_read(self.home) == system)
            .filter(|r| self.trusted(r, places))
            .collect();
        here.sort_by(|a, b| b.at.cmp(&a.at));
        let ends = self.entry.iter().flat_map(|e| &e.runs);
        let never_cached = ends
            .filter_map(|r| r.ended.as_ref())
            .any(|e| e.never_cached.iter().any(|t| t == task));
        let mut read = TaskReads::Nothing;
        for line in here {
            let of_key: Vec<&ResultLine> = self
                .results
                .iter()
                .filter(|r| r.kind == ResultKind::Ran && r.task == task && r.hash == line.hash)
                .filter(|r| !never_cached || r.combination == *self.revision)
                .filter(|r| r.system_as_read(self.home) == system && self.trusted(r, places))
                .collect();
            let alike = |a: &ResultLine, b: &ResultLine| match (&a.executor, &b.executor) {
                (Some(a), Some(b)) => crate::verdict::same_limits(a, b),
                _ => false,
            };
            let passes: Vec<&&ResultLine> = of_key
                .iter()
                .filter(|r| r.outcome == Outcome::Pass)
                .filter(|r| line.executor.is_none() || alike(r, line))
                .collect();
            let fails = |r: &ResultLine| r.outcome == Outcome::Fail;
            let now = match passes.first() {
                None if line.kind == ResultKind::Ran => TaskReads::Failed(line),
                None => TaskReads::Nothing,
                Some(pass) => match of_key.iter().any(|r| fails(r) && alike(r, pass)) {
                    true if self.rules.flaky == Flaky::Fail => TaskReads::Flaky(line),
                    flaky => TaskReads::Passed { line, flaky },
                },
            };
            let rank = |t: &TaskReads| match t {
                TaskReads::Passed { flaky: false, .. } => 4,
                TaskReads::Passed { .. } => 3,
                TaskReads::Flaky(_) => 2,
                TaskReads::Failed(_) => 1,
                TaskReads::Nothing => 0,
            };
            if rank(&now) > rank(&read) {
                read = now;
            }
        }
        read
    }

    /// What the results at the revision say of `tasks`, those of `check`, on
    /// `system`: the answer, and whether it stands, no further run able to
    /// change it.
    fn record(
        &self,
        check: &str,
        tasks: &[String],
        system: Option<&str>,
    ) -> Option<(RunAnswer, bool)> {
        let places = self.rules.places_of(check);
        let reads: Vec<(&String, TaskReads)> = tasks
            .iter()
            .map(|t| (t, self.task(t, system, places.as_ref())))
            .collect();
        let lines: Vec<&ResultLine> = reads
            .iter()
            .filter_map(|(_, r)| match r {
                TaskReads::Passed { line, .. }
                | TaskReads::Flaky(line)
                | TaskReads::Failed(line) => Some(*line),
                TaskReads::Nothing => None,
            })
            .collect();
        let last = lines.iter().max_by(|a, b| a.at.cmp(&b.at))?;
        let flaky: Vec<&str> = reads
            .iter()
            .filter(|(_, r)| matches!(r, TaskReads::Flaky(_)))
            .map(|(t, _)| t.as_str())
            .collect();
        let failed: Vec<&str> = reads
            .iter()
            .filter(|(_, r)| matches!(r, TaskReads::Flaky(_) | TaskReads::Failed(_)))
            .map(|(t, _)| t.as_str())
            .collect();
        let state = match failed.is_empty() {
            false => Stands::Failed,
            true if lines.len() == tasks.len() => Stands::Passed,
            // Some passed, and nothing is known of the rest.
            true => return None,
        };
        let took: Vec<u64> = lines.iter().filter_map(|l| l.took_ms).collect();
        let mut run = RunAnswer {
            ended_at: Some(last.at.clone()),
            took_ms: (!took.is_empty()).then(|| took.iter().sum()),
            signer: last.signer.clone(),
            replayed: lines.iter().all(|l| l.kind == ResultKind::Replayed),
            flaky: !flaky.is_empty()
                || reads
                    .iter()
                    .any(|(_, r)| matches!(r, TaskReads::Passed { flaky: true, .. })),
            ..RunAnswer::of(state, last.system_as_read(self.home))
        }
        .on(last.host.as_deref());
        if state == Stands::Failed {
            run.cause = Some(Cause::Failed);
            run.why = Some(match flaky.is_empty() {
                true => format!("{} failed", failed.join(" and ")),
                false => format!(
                    "{} passed and failed on the same inputs, which {} reads as failed",
                    flaky.join(" and "),
                    self.branch
                ),
            });
            run.failed = failed
                .iter()
                .map(|t| FailedAnswer {
                    log: None,
                    task: t.to_string(),
                })
                .collect();
        }
        Some((run, state == Stands::Passed || !flaky.is_empty()))
    }

    /// Where `tasks`, those of `check`, stand on `system`, `None` for any one.
    pub(crate) fn standing(&self, check: &str, tasks: &[String], system: Option<&str>) -> Standing {
        let chain = self
            .entry
            .and_then(|e| Some((e, e.chain_of(tasks, system, self.judged)?)));
        if let Some((e, chain)) = &chain {
            let left = e.tasks_of_all(&e.left(chain));
            if tasks.iter().any(|t| left.contains(t)) {
                return Standing::Live(*chain.last().expect("a chain holds a run"));
            }
        }
        // One by `--again` stands by its own runs, whatever else is known.
        if self.entry.is_some_and(|e| e.again) {
            return match chain {
                Some((e, chain)) if e.passed(&chain, tasks) => {
                    Standing::Settled(self.passed_again(e, &chain, tasks))
                }
                Some((e, chain)) => Standing::Unanswered(self.ended(e, &chain, tasks)),
                None => Standing::Unanswered(None),
            };
        }
        // On any one system, the one the results answer best.
        let systems: Vec<Option<&str>> = match system {
            Some(s) => vec![Some(s)],
            None => {
                let named: BTreeSet<Option<&str>> = self
                    .results
                    .iter()
                    .filter(|r| r.combination == *self.revision)
                    .map(|r| r.system_as_read(self.home))
                    .collect();
                named.into_iter().collect()
            }
        };
        let records: Vec<(RunAnswer, bool)> = systems
            .into_iter()
            .filter_map(|s| self.record(check, tasks, s))
            .collect();
        let settled = records
            .iter()
            .filter(|(_, stands)| *stands)
            .max_by_key(|(r, _)| r.state == Stands::Passed);
        let ended = chain
            .as_ref()
            .and_then(|(e, chain)| self.ended(e, chain, tasks));
        if let Some((run, _)) = settled {
            let mut run = run.clone();
            // A flaky fail's output is where its run kept it.
            if let (Stands::Failed, Some(ended)) = (run.state, ended) {
                run.log = ended.log;
                run.failed = ended.failed;
            }
            return Standing::Settled(run);
        }
        Standing::Unanswered(ended.or_else(|| records.into_iter().map(|(r, _)| r).next()))
    }

    /// Whether `r` is of a run of `chain`: two requests with `--again` can
    /// each have a result of one check at the revision.
    fn is_of(&self, e: &AskedChecks, chain: &[usize], r: &ResultLine) -> bool {
        let mut ends = chain.iter().filter_map(|n| e.runs[*n].ended.as_ref());
        !e.again || ends.any(|end| end.at == r.at)
    }

    /// The pass of `tasks` by `chain`, of a request with `--again`.
    fn passed_again(&self, e: &AskedChecks, chain: &[usize], tasks: &[String]) -> RunAnswer {
        let last = &e.runs[*chain.last().expect("a chain holds a run")];
        let passes: Vec<&ResultLine> = self
            .results
            .iter()
            .filter(|r| r.combination == *self.revision && r.outcome == Outcome::Pass)
            .filter(|r| tasks.contains(&r.task) && self.is_of(e, chain, r))
            .filter(|r| {
                last.system.is_none() || r.system_as_read(self.home) == last.system.as_deref()
            })
            .collect();
        let took: Vec<u64> = passes.iter().filter_map(|r| r.took_ms).collect();
        RunAnswer {
            ended_at: last.ended.as_ref().map(|end| end.at.clone()),
            took_ms: (!took.is_empty()).then(|| took.iter().sum()),
            signer: passes.last().and_then(|r| r.signer.clone()),
            ..RunAnswer::of(Stands::Passed, last.system.as_deref())
        }
        .on(Some(last.holder().unwrap_or(self.host)))
    }

    /// How a chain that holds nothing of `tasks` more ended for them, where
    /// it failed one.
    fn ended(&self, e: &AskedChecks, chain: &[usize], tasks: &[String]) -> Option<RunAnswer> {
        // The tasks a name of a run's end stands for: a run that was lost
        // names its checks as they were asked.
        let root = &e.runs[chain[0]].checks;
        let named = |name: &String| match crate::machine::checks::stands_for_every(name) {
            true => e.tasks_of_all(root),
            false => e.tasks_of(name),
        };
        let of = |f: &FailedTask| tasks.contains(&f.task);
        let failed_in = |n: &usize| -> Vec<FailedTask> {
            let mut failed = e.failed.get(n).cloned().unwrap_or_default();
            // At the bound, what its last run left with no result is failed.
            if chain.last() == Some(n) && e.at_bound(chain) {
                failed.extend(no_result(&e.runs[*n]));
            }
            let each = |f: &FailedTask| {
                let f = f.clone();
                move |task| FailedTask { task, ..f.clone() }
            };
            failed
                .iter()
                .flat_map(|f| named(&f.task).into_iter().map(each(f)))
                .collect()
        };
        // What a pool's job signed failed is in the run's end alone.
        let signed = |end: &Ended| -> BTreeSet<String> {
            let failed = |o: &CheckOutcome| *o == CheckOutcome::Failed;
            let names = end.outcomes.iter().filter(|(_, o)| failed(o));
            names
                .flat_map(|(name, _)| named(name))
                .filter(|t| tasks.contains(t))
                .collect()
        };
        // The run of the chain that failed one of them, or ran out of time.
        let (n, end) = chain.iter().rev().find_map(|n| {
            let end = e.runs[*n].ended.as_ref()?;
            let failed = failed_in(n).iter().any(of) || !signed(end).is_empty();
            (failed || end.timed_out).then_some((*n, end))
        })?;
        let run = &e.runs[n];
        let all = failed_in(&n);
        // A task that failed a check it depends on is named with it.
        let by: BTreeSet<&String> = all
            .iter()
            .filter(|f| of(f))
            .flat_map(|f| &f.failed_by)
            .collect();
        let read: Vec<&FailedTask> = all
            .iter()
            .filter(|f| of(f) || by.contains(&f.task))
            .collect();
        let mut failed: Vec<FailedAnswer> = read
            .iter()
            .map(|f| FailedAnswer {
                log: f.log.clone(),
                task: f.task.clone(),
            })
            .collect();
        for task in signed(end) {
            if !failed.iter().any(|f| f.task == task) {
                failed.push(FailedAnswer { log: None, task });
            }
        }
        let unjudged = |task: &str| {
            read.iter()
                .find(|f| f.task == task)
                .and_then(|f| f.not_run.as_deref())
        };
        let judged: Vec<&str> = failed
            .iter()
            .map(|f| f.task.as_str())
            .filter(|t| unjudged(t).is_none())
            .collect();
        let (cause, why) = if end.timed_out {
            let limit = match self.rules.timeout {
                Some(t) => format!("{}'s time limit of {}", self.branch, limit_words(t)),
                None => format!("{}'s time limit", self.branch),
            };
            (Cause::TimeLimit, format!("its run went past {limit}"))
        } else if judged.is_empty() {
            let task = &failed.first()?.task;
            let why = unjudged(task).unwrap_or_default();
            (Cause::NoResult, format!("{task} gave no result: {why}"))
        } else {
            (Cause::Failed, format!("{} failed", judged.join(" and ")))
        };
        let results: Vec<&ResultLine> = self
            .results
            .iter()
            .filter(|r| r.combination == *self.revision && r.worktree.is_none())
            .filter(|r| self.is_of(e, chain, r))
            .filter(|r| r.kind == ResultKind::Ran && failed.iter().any(|f| f.task == r.task))
            .filter(|r| {
                run.system.is_none() || r.system_as_read(self.home) == run.system.as_deref()
            })
            .collect();
        let last = results.iter().max_by(|a, b| a.at.cmp(&b.at));
        let took: Vec<u64> = results
            .iter()
            .filter(|r| Some(&r.at) == last.map(|l| &l.at))
            .filter_map(|r| r.took_ms)
            .collect();
        Some(
            RunAnswer {
                cause: Some(cause),
                why: Some(why),
                ended_at: Some(end.at.clone()),
                took_ms: (!took.is_empty()).then(|| took.iter().sum()),
                signer: last.and_then(|l| l.signer.clone()),
                failed,
                log: e.run_logs.get(&n).cloned(),
                ..RunAnswer::of(Stands::Failed, run.system.as_deref())
            }
            .on(Some(run.holder().unwrap_or(self.host))),
        )
    }
}

/// A time limit in words: `2h`, `30m`, `90s`.
fn limit_words(t: std::time::Duration) -> String {
    match t.as_secs() {
        s if s >= 3600 && s % 3600 == 0 => format!("{}h", s / 3600),
        s if s >= 60 && s % 60 == 0 => format!("{}m", s / 60),
        s => format!("{s}s"),
    }
}

/// The systems the policy asks `check` on, or the one `None` where it names
/// none.
pub(crate) fn asked_on<'r>(rules: &'r Rules, check: &str) -> Vec<Option<&'r str>> {
    match rules.systems_of(check) {
        [] => vec![None],
        systems => systems.iter().map(|s| Some(s.as_str())).collect(),
    }
}

/// `checks` in the order given, each once.
fn each_once(checks: &[String]) -> Vec<String> {
    let mut names: Vec<String> = Vec::new();
    for c in checks {
        if !names.contains(c) {
            names.push(c.clone());
        }
    }
    names
}

/// Whom an answer is for: what it says of a check that nothing answers and
/// no ask stands for.
#[derive(Clone, Copy, PartialEq, Eq)]
pub(crate) enum For {
    /// An ask, or a step of its wait: the check was asked for.
    Ask,
    /// A status, which asks for nothing.
    Status,
    /// What the check last came to: a status that passes over a run that has
    /// yet to judge it once more.
    Found,
}

impl Sluice<'_> {
    /// The commit that `revision` names, held by `branch`, and the branch's
    /// policy: read afresh for an ask, and as the host holds them, with no
    /// fetch, where this sluice reads held.
    fn read_revision(
        &self,
        branch: &str,
        revision: &str,
    ) -> Result<Result<(Rev, Policy), AskRefusal>> {
        let Some(tip) = self.branch_read(branch)? else {
            return Ok(Err(AskRefusal::NoBranch(branch.into())));
        };
        let Some(policy) = self.policy_at(&tip)? else {
            return Ok(Err(AskRefusal::NotManaged(branch.into())));
        };
        if policy.rules_for(branch)?.is_none() {
            return Ok(Err(AskRefusal::NotManaged(branch.into())));
        }
        let named = match self.is_held() {
            true => self.seams.branch.named_here(branch, revision)?,
            false => self.seams.branch.named(branch, revision)?,
        };
        let rev = match named {
            Named::Commit(rev) => rev,
            Named::Branch => return Ok(Err(AskRefusal::BranchNamed(revision.into()))),
            Named::NotUnique => return Ok(Err(AskRefusal::NotUnique(revision.into()))),
            Named::Nothing if self.is_held() => {
                return Ok(Err(AskRefusal::NotHere {
                    revision: revision.into(),
                }))
            }
            Named::Nothing => {
                return Ok(Err(AskRefusal::NoCommit {
                    revision: revision.into(),
                    branch: branch.into(),
                }))
            }
        };
        if !self.seams.branch.contains(&tip, &rev)? {
            return Ok(Err(AskRefusal::NotHeld {
                named: revision.into(),
                held_by: self.held_by(branch, &rev),
                revision: rev,
                branch: branch.into(),
            }));
        }
        Ok(Ok((rev, policy)))
    }

    /// What `sluice check` names, read: the commit `revision` names, held
    /// by `branch`, and the tasks each of `checks` has there. Writes
    /// nothing, and holds no lock while the runner is asked.
    pub fn read_ask(
        &self,
        branch: &str,
        revision: &str,
        checks: &[String],
    ) -> Result<Result<Asked, AskRefusal>> {
        for check in checks {
            if let Err(why) = crate::told::asked("the check's name", check) {
                return Ok(Err(AskRefusal::Unfit(why)));
            }
        }
        let (rev, policy) = match self.read_revision(branch, revision)? {
            Ok(read) => read,
            Err(refusal) => return Ok(Err(refusal)),
        };
        let names = each_once(checks);
        let held = self.seams.tests.tasks_of(&TasksOf {
            required: names.clone(),
            tests: policy.tests.clone(),
            at: rev.clone(),
            run_alone: true,
        })?;
        let mut none = Vec::new();
        let mut asked = Vec::new();
        for check in names {
            let h = held.get(&check).cloned().unwrap_or_default();
            if h.tasks.is_empty() {
                none.push(NoTasks {
                    check,
                    kept_out: h.kept_out,
                });
            } else {
                let tasks: BTreeSet<String> = h.tasks.into_iter().collect();
                asked.push(AskedFor {
                    check,
                    tasks: tasks.into_iter().collect(),
                });
            }
        }
        Ok(match none.is_empty() {
            false => Err(AskRefusal::NoTasks {
                revision: rev,
                checks: none,
            }),
            true => Ok(Asked {
                branch: branch.into(),
                revision: rev,
                checks: asked,
                by: crate::told::name(&self.seams.driver.named("operator")?.agent),
                again: false,
                request: None,
            }),
        })
    }

    /// The branches with records, other than `branch`, that hold `rev`; one
    /// that cannot be read is left out.
    fn held_by(&self, branch: &str, rev: &Rev) -> Vec<String> {
        let branches = self.seams.state.branches().unwrap_or_default();
        branches
            .into_iter()
            .filter(|b| b != branch)
            .filter(|b| match self.seams.branch.held(b) {
                Ok(Some(tip)) => self.seams.branch.contains(&tip, rev).unwrap_or(false),
                _ => false,
            })
            .collect()
    }

    /// The ask written to the branch's records, as a submission is, for the
    /// round of the host that leads the branch: each check that no run of
    /// the revision holds and no result there answers is wanted. Nothing is
    /// written where none is. The answer is what stands after it. With
    /// `--again` each check is wanted once more, by a request of its own that
    /// the answer names, and is read from that request's runs alone.
    pub fn ask_checks(&self, asked: &Asked) -> Result<Answer> {
        let turned = self.turn(&asked.branch, |line| {
            let (tip, rules, home) = self.asked_rules(&asked.branch)?;
            Ok(Request::Ask(asks::Ask {
                gate: Gate {
                    // The branch as its last round read it: what it holds by
                    // now is the next round's to say.
                    at: line.doc.base.clone().unwrap_or(tip),
                    rules,
                    home,
                    // What it asks for has landed, and is read whole.
                    before: None,
                },
                revision: asked.revision.clone(),
                checks: asked.checks.clone(),
                by: asked.by.clone(),
                results: self.asked_results(&asked.branch, &asked.revision, asked.again)?,
                again: asked.again,
            }))
        })?;
        let turned = match turned {
            Ok(turned) => turned,
            Err(refusal) => return crate::turns::not_its_own(&asked.branch, &refusal),
        };
        let written = turned.changes.iter().find_map(|change| match change {
            Change::ChecksAsked { ask, again, .. } => again.then(|| ask.clone()),
            _ => None,
        });
        self.answer(&Asked {
            request: written,
            ..asked.clone()
        })
    }

    /// Where each check of `asked` stands, from the branch's records and the
    /// results at the revision. Asks for nothing.
    pub fn answer(&self, asked: &Asked) -> Result<Answer> {
        self.answer_from(&self.read_line(&asked.branch)?, asked, For::Ask)
    }

    /// Where each of `checks` stands at the commit that `revision` names,
    /// asked for or not: read as the host holds the branch, with no fetch,
    /// no runner asked and nothing written
    /// (`a-read-of-sluice-changes-nothing@0da3064ddbf7`). A sluice that does
    /// not read held refuses it ([`Sluice::holding`]).
    pub fn checks_status(
        &self,
        branch: &str,
        revision: &str,
        checks: &[String],
    ) -> Result<Result<Answer, AskRefusal>> {
        anyhow::ensure!(
            self.is_held(),
            "a status of checks reads {branch} as the host holds it"
        );
        let rev = match self.read_revision(branch, revision)? {
            Ok((rev, _)) => rev,
            Err(refusal) => return Ok(Err(refusal)),
        };
        let line = self.read_line(branch)?;
        let asked = crate::after_merge::asked_at(&line, &rev, &each_once(checks));
        let answer = self.answer_from(&line, &asked, For::Status)?;
        self.with_passed_over(&line, answer).map(Ok)
    }

    /// Where each check of `asked` stands, `line` the branch's records.
    pub(crate) fn answer_from(&self, line: &Line, asked: &Asked, to: For) -> Result<Answer> {
        let (tip, rules, home) = self.asked_rules(&asked.branch)?;
        let pools = self.policy_at(&tip)?.map(|p| p.pools).unwrap_or_default();
        let results = self.asked_results(&asked.branch, &asked.revision, asked.again)?;
        let entry = match &asked.request {
            Some(id) => line.doc.asked.iter().find(|a| a.id == *id),
            None => line.doc.asked_at(&asked.revision),
        };
        let from = ReadFrom {
            branch: &asked.branch,
            rules: &rules,
            home: home.as_deref(),
            revision: &asked.revision,
            results: &results,
            entry,
            host: &self.peer.name,
            unpushing: entry.map(|e| line.unpushing(&e.id)).unwrap_or_default(),
            judged: to == For::Found,
        };
        let unled = self.unled(line, &tip, &rules)?;
        let checks = asked
            .checks
            .iter()
            .map(|c| {
                let runs = asked_on(&rules, &c.check)
                    .into_iter()
                    .map(|system| self.run_answer(&from, c, system, unled, &pools, to))
                    .collect();
                CheckAnswer::of(c, runs)
            })
            .collect();
        Ok(Answer {
            branch: asked.branch.clone(),
            checks,
            request: asked.request.clone(),
            revision: asked.revision.clone(),
        })
    }

    /// `check` on `system`, as the answer shows it.
    fn run_answer(
        &self,
        from: &ReadFrom,
        check: &AskedFor,
        system: Option<&str>,
        unled: bool,
        pools: &[Pool],
        to: For,
    ) -> RunAnswer {
        // The tasks of a tag never asked for are not known, and every run
        // holds all of none.
        if to != For::Ask && check.tasks.is_empty() {
            return RunAnswer::of(Stands::NotAsked, system);
        }
        let asks = || from.entry.into_iter().flat_map(|e| &e.checks);
        let named = asks().find(|x| x.check == check.check);
        let asked = match (to, named) {
            // An ask that waits for a tag stands for each of its tasks, on
            // the systems it is for.
            (For::Status | For::Found, named) if !named.is_some_and(|x| x.wanted) => asks()
                .filter(|x| x.wanted && check.tasks.iter().all(|t| x.tasks.contains(t)))
                .find(|x| system.is_none() || asked_on(from.rules, &x.check).contains(&system))
                .or(named),
            (_, named) => named,
        };
        let no_lead = || format!("no host leads {}", from.branch);
        match from.standing(&check.check, &check.tasks, system) {
            Standing::Settled(run) => run,
            Standing::Live(n) => {
                let e = from.entry.expect("a live run is an entry's");
                let run = &e.runs[n];
                let by = run.state.held().then(|| run.holder().unwrap_or(from.host));
                let mut answer = RunAnswer {
                    asked_at: asked.map(|a| a.at.clone()).or(run.opened.clone()),
                    ..RunAnswer::of(Stands::Waiting, run.system.as_deref())
                }
                .on(by);
                if run.state == RunState::Running {
                    answer.state = Stands::Running;
                    answer.started_at = run.running.clone();
                    return answer;
                }
                answer.why = Some(match (&e.error, run.state) {
                    _ if unled => no_lead(),
                    (Some(error), _) => format!("the last round could not go on with it: {error}"),
                    (None, RunState::Open) => {
                        let names = &e.runs[e.root_of(n)].checks;
                        let dropped = || {
                            e.is_dropped(n, &from.rules.after_merge).then(|| {
                                format!("the after_merge of {} names it no more", from.branch)
                            })
                        };
                        let unpushing = || {
                            let (pool, why) = from.unpushing.first()?;
                            Some(format!("the pool {pool} takes none of it: {why}"))
                        };
                        dropped()
                            .or_else(|| no_place(from.rules, names))
                            .or_else(unpushing)
                            .or_else(|| {
                                run.no_executor
                                    .then(|| no_machine(from.rules, pools, names, run))
                            })
                            .unwrap_or_else(|| {
                                "no machine that may run it has room for it now".to_string()
                            })
                    }
                    (None, RunState::Claimed) => match &answer.pool {
                        Some(pool) => format!("the pool {pool} has not started its job"),
                        None => "its machine has not started it".to_string(),
                    },
                    _ => {
                        let why = run.ended.as_ref().and_then(|x| x.why.clone());
                        let why = why.unwrap_or_else(|| "it gave no result".to_string());
                        format!("it runs again, its last run having no result: {why}")
                    }
                });
                answer
            }
            Standing::Unanswered(last) => match (asked, last) {
                // Asked for once more, and not judged again yet.
                (_, Some(failed)) if to == For::Found => failed,
                // Asked, and no round has taken the ask up.
                (Some(a), _) if a.wanted => RunAnswer {
                    asked_at: Some(a.at.clone()),
                    why: Some(match unled {
                        true => no_lead(),
                        false => from
                            .entry
                            .and_then(|e| e.error.as_ref())
                            .map(|e| format!("the last round could not go on with it: {e}"))
                            .unwrap_or_else(|| {
                                format!("the next round of {} opens its run", from.branch)
                            }),
                    }),
                    ..RunAnswer::of(Stands::Waiting, system)
                },
                (_, Some(failed)) => failed,
                (_, None) if to != For::Ask => RunAnswer::of(Stands::NotAsked, system),
                // No event names a system, so a request for this one alone
                // counts for nothing, and nobody waits for it.
                (_, None) if from.entry.is_some_and(|e| e.holds_or_passed(&check.tasks)) => {
                    let on = system.map(|s| format!(" on {s}")).unwrap_or_default();
                    RunAnswer {
                        cause: Some(Cause::NoResult),
                        why: Some(format!(
                            "no result of it{on} counts for {} as its policy stands now, and an \
                             ask runs it no more at this commit, since no run of it there \
                             failed: a submission runs it",
                            from.branch
                        )),
                        ..RunAnswer::of(Stands::Failed, system)
                    }
                }
                (_, None) => RunAnswer {
                    why: Some(format!(
                        "no result of it counts for {} as its policy stands now: ask for it again",
                        from.branch
                    )),
                    ..RunAnswer::of(Stands::Waiting, system)
                },
            },
        }
    }

    /// The branch's revision, its gate there, and this host's system.
    fn asked_rules(&self, branch: &str) -> Result<(Rev, Rules, Option<String>)> {
        let tip = self
            .seams
            .branch
            .held(branch)?
            .ok_or_else(|| anyhow::anyhow!("this host holds no revision of {branch}"))?;
        let (rules, home) = (self.gate(branch, &tip)?, self.home_system(&tip)?);
        Ok((tip, rules, home))
    }

    /// The results of `revision`, with every one of the keys they name; with
    /// `again`, those that its runs by `--again` recorded there, alone.
    pub(crate) fn asked_results(
        &self,
        branch: &str,
        revision: &Rev,
        again: bool,
    ) -> Result<Vec<ResultLine>> {
        if again {
            let ask = ResultAsk::default().combination(revision).of_again();
            return self.results_for(branch, &ask);
        }
        let here = self.results_for(branch, &ResultAsk::default().combination(revision))?;
        let ask = here
            .iter()
            .fold(ResultAsk::default().combination(revision), |ask, r| {
                ask.key(&r.task, &r.hash)
            });
        self.results_for(branch, &ask)
    }

    /// Whether no host leads the branch: it is on a remote, no
    /// lead stands in them or the one that does has shown no sign of life
    /// for the lease by this host's own observation, and this host may not
    /// lead it. A sluice that reads held notes no observation, and takes a
    /// lead with none, or with one of another marker, as alive.
    fn unled(&self, line: &Line, tip: &Rev, rules: &Rules) -> Result<bool> {
        let remote = self.seams.branch.remote(&line.branch)?;
        if remote.is_none() || self.accepted(&line.branch, tip, Some(rules))? {
            return Ok(false);
        }
        let Some(lead) = &line.doc.lead else {
            return Ok(true);
        };
        let now = self.now();
        let beats = self.seams.state.beats()?;
        let marker = beats.get(lead).map(|(m, _)| m.as_str()).unwrap_or_default();
        match self.seams.state.observed_beat(lead)? {
            Some((seen, since)) if seen == marker => Ok(crate::step::seconds_since(&since, &now)
                .is_some_and(|s| s >= self.peer.lease.as_secs_f64())),
            _ if self.is_held() => Ok(false),
            _ => {
                self.seams.state.observe_beat(lead, marker, &now)?;
                Ok(false)
            }
        }
    }
}

/// Why the `[runs_on]` keys that name `checks` leave them nowhere to run;
/// `None` where they leave a place.
fn no_place(rules: &Rules, checks: &[String]) -> Option<String> {
    if !rules.run_places(checks).is_some_and(|p| p.is_empty()) {
        return None;
    }
    let keys: BTreeSet<&str> = checks
        .iter()
        .flat_map(|c| rules.place_keys_of(c))
        .map(|(key, _)| key)
        .collect();
    let keys: Vec<&str> = keys.into_iter().collect();
    Some(format!(
        "its [runs_on] keys have no place in common: {}",
        keys.join(" and ")
    ))
}

/// Why no machine may take `run`, a run of `checks` by the names they were
/// asked by.
fn no_machine(rules: &Rules, pools: &[Pool], checks: &[String], run: &SystemRun) -> String {
    let places = rules.run_places(checks);
    let may = |p: &CheckPlace| places.as_ref().is_none_or(|l| l.contains(p));
    let system = run.system.as_deref();
    let of = system.map(|s| format!(" for {s}")).unwrap_or_default();
    let trusted =
        |signer: &str| rules.claims.contains_key(signer) && rules.may_claim(signer, system);
    let lacks = |pool: &str| match pools.iter().find(|p| p.name == pool) {
        None => "which the policy does not define".to_string(),
        Some(p) if !p.starts_jobs() => match trusted(&p.signer) {
            true => format!("none of whose hosts is live{of}"),
            false => format!("whose signer {} the branch does not trust{of}", p.signer),
        },
        Some(p) if !system.map_or(!p.runners.is_empty(), |s| p.runners.contains_key(s)) => {
            format!("which has no runner{of}")
        }
        Some(p) if !trusted(&p.signer) => {
            format!("whose signer {} the branch does not trust{of}", p.signer)
        }
        Some(_) => "which may take it from the next round".to_string(),
    };
    let mut said = Vec::new();
    match &places {
        Some(list) => said.extend(list.iter().map(|p| match p {
            CheckPlace::Pool(p) => format!("in the pool {p}, {}", lacks(p)),
            CheckPlace::Hosts => format!("on the branch's hosts, none of which is live{of}"),
        })),
        None => {
            said.push(format!("on the branch's hosts, none of which is live{of}"));
            said.extend(
                pools
                    .iter()
                    .map(|p| format!("in the pool {}, {}", p.name, lacks(&p.name))),
            );
        }
    }
    let mut why = format!(
        "no machine may run it now: it may run only {}",
        said.join(", or ")
    );
    if may(&CheckPlace::Hosts) {
        for (host, lack) in &run.declined {
            why += &format!("; {host} turned it down: {lack}");
        }
    }
    why
}
