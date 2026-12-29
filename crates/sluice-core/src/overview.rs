//! What a reader sees of a repository's queues at a glance: every
//! branch with records, its candidates, its submissions still in play and
//! its latest landings, blames and conflicts
//! (`an-entrys-state-is-readable-from-every-host-that-submits-to-its-branch`).
//!
//! Read from the records alone: it takes no lock, holds no decision and
//! writes nothing. A branch's policy is read at its revision as the host
//! holds it, and at the revision its records last saw only where the host
//! holds none, never fetched: only an act asks the remote, so a reader
//! that asks every second asks a remote nothing.

use std::cell::OnceCell;
use std::collections::btree_map::Entry;
use std::collections::{BTreeMap, BTreeSet};
use std::path::PathBuf;

use anyhow::{Context, Result};
use serde::{Deserialize, Serialize, Serializer};
use sluice_seams::connected::{Connected, Presence};
use sluice_seams::{Own, Rev, Snapshot, Submitter, TaskProgress};

use crate::line::Line;
use crate::policy::{Policy, Rules};
use crate::records::{
    parse_lines, BranchHold, CandidateState, Event, FailedRelease, FailedTask, LogLine, LostRun,
    RefusedWrite, RunState, Submission, LOG_FILE,
};
use crate::start_failures::StartFailureView;
use crate::Sluice;

pub const OVERVIEW_SCHEMA: &str = "sluice/overview@1";

/// How many of a branch's latest landings, blames and conflicts are
/// shown.
pub const RECENT: usize = 10;

/// The log events a reader is shown as recent: what became of
/// submissions.
const RECENT_EVENTS: [&str; 3] = ["landed", "blamed", "conflict"];

/// One branch as the overview is computed from: its records, and the
/// gate and executor the policy names at the revision they last saw.
#[derive(Clone, Debug)]
pub struct BranchRead {
    pub branch: String,
    pub snapshot: Snapshot,
    /// What this process knows of its own lead of the branch.
    pub own: Own,
    pub rules: Option<Rules>,
    /// The executor `[executor] kind` names; `None` names none.
    pub executor: Option<String>,
    /// Each candidate's tasks as last kept beside the records.
    pub progress: BTreeMap<String, Vec<TaskProgress>>,
    /// The time of the read, by which a wait that is over is left out.
    pub now: String,
}

/// One branch's part of the overview: read back from a reader's document
/// as it was written.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct BranchView {
    pub branch: String,
    /// The branch's revision as its records last saw it.
    pub at: Option<Rev>,
    /// The branch's revision as the read found it, the remote's for a
    /// branch on a remote, which a forecast forms on; `None` where the
    /// read could not ask the branch's remote or the remote holds no such
    /// branch, for a view built from records alone, and in a document from
    /// before it.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub revision: Option<Rev>,
    /// The branch itself is gone: the host holds no revision of it, and the
    /// read of its records was not refused. Its records stay, and are read
    /// as any branch's
    /// (`sluice-removes-a-branch-only-once-its-work-landed-elsewhere`); left
    /// out while the branch is there, and in a document from before it.
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub gone: bool,
    /// The records' version: it moves on every write, so a reader redraws
    /// only when it does.
    pub version: u64,
    /// How many candidates are under test at once.
    pub window: usize,
    /// The window's upper bound, as the policy states it.
    pub parallel: Option<usize>,
    /// The git remote the policy lands the branch on, by its name, never
    /// its URL, which can carry credentials: a reader resolves it and
    /// decides what it links to, so the core names no forge. `None` for a
    /// branch kept in this host's repository.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub remote: Option<String>,
    /// Submissions still in a chain: queued, waiting, testing, passed or
    /// landing.
    pub depth: usize,
    pub candidates: Vec<CandidateView>,
    /// The submissions still in a chain, as `sluice status <id> --json`
    /// prints each.
    pub submissions: Vec<Submission>,
    /// The submissions a queued submission's `after` names that have
    /// landed, in number order: with the queue, all a forecast orders it
    /// by. `[]` in a document from before it.
    #[serde(default)]
    pub after_landed: Vec<u64>,
    /// The latest `landed`, `blamed` and `conflict` lines of the branch's
    /// log, oldest first, exactly as written.
    pub recent: Vec<serde_json::Value>,
    /// The worktree each submission the recent lines name was submitted
    /// from, as its `from.worktree` says: live, or moved to the finished
    /// index, which keeps it.
    pub recent_from: BTreeMap<u64, String>,
    /// The subject each submission the recent lines name was given at its
    /// submit, live or moved to the finished index, which keeps it; none
    /// for a submission whose submit gave none, which a reader names by
    /// `recent_from`, and `{}` in a document from before it.
    #[serde(default)]
    pub recent_subjects: BTreeMap<u64, String>,
    /// The folder each submission the recent lines name was submitted from,
    /// as its `from.path` says, for one the live records hold
    /// (`live-reads-take-the-live-records-and-the-index-alone`): a blame's
    /// and a conflict's, which stay live. A submission with no path, a pull
    /// request's, or one moved to the finished records, whose index keeps
    /// none, has no key.
    #[serde(default)]
    pub recent_paths: BTreeMap<u64, String>,
    /// The checks each submission a recent `blamed` line names failed, as
    /// its record's `failed[].task` says in its order, for one the live
    /// records hold.
    #[serde(default)]
    pub recent_failed: BTreeMap<u64, Vec<String>>,
    /// The branch was last read at a revision lacking its last landing, and
    /// nothing is formed or landed on it
    /// (`a-round-forms-nothing-on-a-revision-that-lacks-the-last-landing`).
    #[serde(skip_serializing_if = "Option::is_none")]
    pub held: Option<BranchHold>,
    /// The branch's checkouts whose release failed, from its state, so
    /// every host's overview lists them: held once `stopped`, tried again
    /// by the next round until then
    /// (`a-failed-release-holds-its-place-and-never-its-branch`).
    #[serde(serialize_with = "held_checkouts")]
    pub held_checkouts: Vec<FailedRelease>,
    /// The causes of writes the protection refused, from the branch's
    /// state: those standing when the view was read, newest last refusal
    /// first, as `sluice status <branch> --json` lists them; `[]` in a
    /// document from before it
    /// (`a-refused-write-is-logged-once-per-cause-and-counted-in-the-live-records`).
    #[serde(default)]
    pub refused_writes: Vec<RefusedWrite>,
    /// Each host or pool whose runs of the branch could not start, the
    /// queue's own fault, with when it tries again while it waits, as
    /// `sluice status <branch> --json` lists them; left out where there is
    /// none, and in a document from before it
    /// (`a-run-whose-gate-never-started-blames-no-one`).
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub start_failures: Vec<StartFailureView>,
    /// What refused this host's read of the branch, its policy, its
    /// revision or its records, in the words it was refused with. Nothing
    /// else of the branch is read, and no other branch is hidden
    /// (`a-branch-that-cannot-be-read-is-refused-alone`).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub unread: Option<String>,
    /// The read of the branch's records on its remote that could not be
    /// made, in the remote's words: what is shown is what was last fetched
    /// (`each-host-reads-a-shared-branchs-records-while-another-is-unreachable`).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub stale: Option<String>,
    /// A decision of the branch that waits for the store's order, of which
    /// nothing is shown yet.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub waits: Option<sluice_seams::Waits>,
    /// Where the branch's queue is kept; `None` in a document from before it.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub home: Option<HomeView>,
    /// The branch's list of checks after a merge, as `sluice status <branch>
    /// --json` gives it; left out where the branch's policy has none, and in a
    /// document from before it.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub after_merge: Option<crate::after_merge::AfterMerge>,
}

/// Where a branch's queue is kept, as the overview and a status give it:
/// `at` is the remote that the branch is on, or `here` for a branch in this
/// host's own refs.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct HomeView {
    pub at: String,
}

impl HomeView {
    /// Of a branch on `remote`, or on none.
    pub fn of(remote: Option<String>) -> HomeView {
        HomeView {
            at: remote.unwrap_or_else(|| HERE.into()),
        }
    }

    /// The line a status says it in: `on origin`, or
    /// `in this host's own files`.
    pub fn line(&self) -> String {
        match self.at == HERE {
            true => "in this host's own files".into(),
            false => format!("on {}", self.at),
        }
    }
}

/// What [`HomeView::at`] says of a branch that is on no remote.
const HERE: &str = "here";

impl BranchView {
    /// `branch`, which could not be read, shown with the refusal `why` and
    /// nothing read of it (`a-branch-that-cannot-be-read-is-refused-alone`).
    pub fn unread(branch: &str, why: &anyhow::Error) -> BranchView {
        BranchView {
            branch: branch.to_string(),
            at: None,
            revision: None,
            gone: false,
            version: 0,
            window: 0,
            parallel: None,
            remote: None,
            depth: 0,
            candidates: Vec::new(),
            submissions: Vec::new(),
            after_landed: Vec::new(),
            recent: Vec::new(),
            recent_from: BTreeMap::new(),
            recent_subjects: BTreeMap::new(),
            recent_paths: BTreeMap::new(),
            recent_failed: BTreeMap::new(),
            held: None,
            held_checkouts: Vec::new(),
            refused_writes: Vec::new(),
            start_failures: Vec::new(),
            unread: Some(format!("{why:#}")),
            stale: None,
            waits: None,
            home: None,
            after_merge: None,
        }
    }

    /// Submission `id`'s combination under test: the one whose last
    /// submission it is, else any that holds it.
    pub fn combination_of(&self, id: u64) -> Option<&CandidateView> {
        let testing = || self.candidates.iter().filter(|c| c.state.under_test());
        testing()
            .find(|c| c.submissions.last() == Some(&id))
            .or_else(|| testing().find(|c| c.submissions.contains(&id)))
    }

    /// The queue's faults that submission `id` waits for: each on a system
    /// where its combination under test has no run under way and none that
    /// passed, unless it changes nothing its checks there read, and every one while no combination of it is under test. None
    /// once it is decided, and none of an asked check's runs, for which no
    /// submission waits (`a-run-whose-gate-never-started-blames-no-one`).
    pub fn faults_of(&self, id: u64) -> Vec<StartFailureView> {
        if !self.submissions.iter().any(|s| s.id == id) {
            return Vec::new();
        }
        let combination = self.combination_of(id);
        let goes_on = |system: &Option<String>| {
            combination.is_some_and(|c| {
                let mut on = c.runs.iter().filter(|r| r.system == *system).peekable();
                let ran_nothing = on.peek().is_some() && on.clone().all(RunView::ran_nothing);
                ran_nothing || on.any(RunView::goes_on)
            })
        };
        self.start_failures
            .iter()
            .filter(|f| !f.asked && !goes_on(&f.system))
            .cloned()
            .collect()
    }
}

/// Each held checkout as `sluice status <branch> --json` lists it,
/// `stopped` said either way, and `host` where the state names one.
fn held_checkouts<S: Serializer>(held: &[FailedRelease], s: S) -> Result<S::Ok, S::Error> {
    #[derive(Serialize)]
    struct Entry<'a> {
        place: &'a str,
        failed: &'a str,
        tries: u32,
        at: &'a str,
        stopped: bool,
        #[serde(skip_serializing_if = "Option::is_none")]
        host: Option<&'a str>,
    }
    s.collect_seq(held.iter().map(|f| Entry {
        place: &f.place,
        failed: &f.failed,
        tries: f.tries,
        at: &f.at,
        stopped: f.stopped,
        host: f.host.as_deref(),
    }))
}

/// One candidate: a combination under test or judged.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct CandidateView {
    pub id: String,
    pub submissions: Vec<u64>,
    pub revision: Rev,
    /// The branch's revision it was formed on, which a forecast on that
    /// revision takes it from; `None` in a document from before it.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub on: Option<Rev>,
    pub state: CandidateState,
    /// When its run started, from the branch's log.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub started: Option<String>,
    /// How long its checks may run, in seconds.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub limit: Option<u64>,
    /// The checks the gate requires.
    pub targets: Vec<String>,
    /// The executor the policy names.
    pub executor: Option<String>,
    pub ran: usize,
    pub replayed: usize,
    /// Each failed check, with where its output is kept.
    pub failed: Vec<FailedTask>,
    /// Where each task of its run has got, while it is under test and its
    /// runner says. Never a result.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub tasks: Option<Vec<TaskProgress>>,
    /// Each host that turned down a run of it still open, for what it lacks
    /// of what the run asks of it, and each pool that takes none of it while
    /// its workflow pushes no file, with why: what the combination waits
    /// for (`a-run-that-needs-an-engine-goes-only-to-a-host-with-one`).
    #[serde(default, skip_serializing_if = "BTreeMap::is_empty")]
    pub waiting: BTreeMap<String, String>,
    /// Each of its runs whose last run had no outcome
    /// (`a-check-the-run-did-not-judge-has-no-outcome`), until that run's
    /// next report is read: the host that read it, its system, and each
    /// check it left not run with why, whatever the cause. None in a
    /// document from before it.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub lost: Vec<LostRun>,
    /// Each of its runs by its state and since when. None in a document
    /// from before it.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub runs: Vec<RunView>,
}

/// One run of a combination, as a reader is shown it: its system, its state
/// and since when, open since it opened, claimed since its claim, running
/// since its own start, ended or closed since then; the instance or pool's
/// job whose claim holds it; and, ended, why where it ended with checks
/// undecided or nothing run.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct RunView {
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub system: Option<String>,
    pub state: RunState,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub since: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub host: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub why: Option<String>,
    /// It ended with no live executor that may take it, its combination not
    /// passed (`a-run-is-taken-only-by-its-system-and-a-listed-key`).
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub untaken: bool,
    /// Open, and the lead's last reading found no live executor that may
    /// take it: it waits for a host of its system, not for room.
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub no_executor: bool,
}

impl RunView {
    /// The view of `r`.
    pub fn of(r: &crate::records::SystemRun) -> RunView {
        let since = match r.state {
            RunState::Open => r.opened.clone(),
            RunState::Claimed => r.claim.as_ref().map(|c| c.at.clone()),
            RunState::Running => r.running.clone(),
            RunState::Ended => r.ended.as_ref().map(|e| e.at.clone()),
            RunState::Closed => r.closed.clone(),
        };
        RunView {
            system: r.system.clone(),
            state: r.state,
            since,
            host: r.holder().map(str::to_string),
            why: r.ended.as_ref().and_then(|e| e.why.clone()),
            untaken: r.ended.as_ref().is_some_and(|e| e.untaken),
            no_executor: r.state == RunState::Open && r.no_executor,
        }
    }

    /// Whether it is under way, claimed or running, or ended with nothing
    /// left undecided.
    fn goes_on(&self) -> bool {
        self.state.held() || (self.state.done() && self.why.is_none())
    }

    /// Whether it ended passed with no job, since its combination changes
    /// nothing it reads.
    fn ran_nothing(&self) -> bool {
        self.state.done() && self.why.as_deref() == Some(crate::machine::checks::NOTHING_READ)
    }
}

/// A combination's time as a person reads it: its longest running run's
/// time from that run's own start, against the limit; where none runs, each
/// run's state, in order: `starting on <host>` for a claimed run, and for
/// an open run `waiting for room since <time>` where a live executor may
/// take it and `waiting for a host of <system> since <time>` where none
/// may, by the lead's last reading, the time it opened. `None` where its
/// runs say none of these, as in a document from before them.
pub fn run_time(c: &CandidateView, now: chrono::DateTime<chrono::Utc>) -> Option<String> {
    let running = c
        .runs
        .iter()
        .filter(|r| r.state == RunState::Running)
        .filter_map(|r| r.since.as_deref())
        .min();
    if let Some(at) = running {
        let s = seconds(at, now)?;
        return Some(match c.limit {
            Some(l) => format!("{} of {}", duration(s), limit(l)),
            None => duration(s),
        });
    }
    let mut states: Vec<String> = Vec::new();
    for r in &c.runs {
        let state = match r.state {
            RunState::Claimed => {
                format!("starting on {}", r.host.as_deref().unwrap_or("this host"))
            }
            RunState::Open => {
                let Some(since) = r.since.as_deref() else {
                    continue;
                };
                match (r.no_executor, &r.system) {
                    (true, Some(system)) => format!("waiting for a host of {system} since {since}"),
                    (true, None) => format!("waiting for a host since {since}"),
                    (false, _) => format!("waiting for room since {since}"),
                }
            }
            _ => continue,
        };
        if !states.contains(&state) {
            states.push(state);
        }
    }
    (!states.is_empty()).then(|| states.join(", "))
}

/// Whole seconds from `at` to `now`; none for a time that cannot be read.
fn seconds(at: &str, now: chrono::DateTime<chrono::Utc>) -> Option<i64> {
    let at = chrono::DateTime::parse_from_rfc3339(at).ok()?;
    Some((now - at.with_timezone(&chrono::Utc)).num_seconds().max(0))
}

/// `45s`, `2m10s`, `1h03m`, as the board says a time.
pub fn duration(seconds: i64) -> String {
    let s = seconds.max(0);
    match s {
        0..60 => format!("{s}s"),
        60..3600 => format!("{}m{:02}s", s / 60, s % 60),
        _ => format!("{}h{:02}m", s / 3600, (s % 3600) / 60),
    }
}

/// `15m` for a limit of whole minutes under an hour, else a [`duration`].
pub fn limit(seconds: u64) -> String {
    let s = seconds as i64;
    if s % 60 == 0 && s < 3600 {
        format!("{}m", s / 60)
    } else {
        duration(s)
    }
}

/// One branch's part of the overview, from what was read of it.
pub fn branch_view(read: BranchRead) -> Result<BranchView> {
    let BranchRead {
        branch,
        snapshot,
        own,
        rules,
        executor,
        mut progress,
        now,
    } = read;
    let log = snapshot.files.get(LOG_FILE).cloned().unwrap_or_default();
    let line = Line::load(&branch, snapshot)?.with_own(own);
    let events: Vec<LogLine> = parse_lines(&log)?;
    let started = |revision: &Rev| {
        events.iter().rev().find_map(|l| match &l.event {
            Event::Testing { combination, .. } if combination == revision => Some(l.at.clone()),
            _ => None,
        })
    };
    let candidates = line
        .doc
        .candidates
        .iter()
        .map(|c| CandidateView {
            id: c.id.clone(),
            submissions: c.submissions.clone(),
            revision: c.revision.clone(),
            on: Some(c.on.clone()),
            state: c.state,
            started: (c.state != CandidateState::Formed)
                .then(|| started(&c.revision))
                .flatten(),
            limit: rules.as_ref().and_then(|r| r.timeout).map(|t| t.as_secs()),
            targets: rules
                .as_ref()
                .map(|r| r.require.clone())
                .unwrap_or_default(),
            executor: executor.clone(),
            ran: c.ran,
            replayed: c.replayed,
            failed: c.failed.clone(),
            tasks: (c.state == CandidateState::Testing)
                .then(|| progress.remove(&c.id))
                .flatten(),
            waiting: c
                .runs
                .iter()
                .filter(|r| r.state == RunState::Open && r.claim.is_none())
                .flat_map(|r| r.declined.clone())
                .chain(line.unpushing(&c.id))
                .collect(),
            lost: c.runs.iter().filter_map(|r| r.lost.clone()).collect(),
            runs: c.runs.iter().map(RunView::of).collect(),
        })
        .collect();
    let submissions: Vec<Submission> = in_queue(line.subs.values()).cloned().collect();
    let after_landed = after_landed(&line);
    let recent = recent(&log, RECENT)?;
    // An id in neither the live records nor the finished index, which only
    // a hand-edited record gives, is left out.
    let recent_from = recent
        .iter()
        .flat_map(named)
        .filter_map(|id| {
            let worktree = match line.subs.get(&id) {
                Some(s) => s.from.worktree.clone(),
                None => line.finished.get(&id)?.worktree.clone(),
            };
            Some((id, worktree))
        })
        .collect();
    let recent_subjects = recent
        .iter()
        .flat_map(named)
        .filter_map(|id| {
            let subject = match line.subs.get(&id) {
                Some(s) => s.subject.clone(),
                None => line.finished.get(&id)?.subject.clone(),
            };
            Some((id, subject?))
        })
        .collect();
    let recent_paths = recent
        .iter()
        .flat_map(named)
        .filter_map(|id| Some((id, line.subs.get(&id)?.from.path.clone()?)))
        .collect();
    let recent_failed = recent
        .iter()
        .filter(|r| r["event"] == "blamed")
        .flat_map(named)
        .filter_map(|id| {
            let failed = &line.subs.get(&id)?.failed;
            Some((id, failed.iter().map(|f| f.task.clone()).collect()))
        })
        .collect();
    Ok(BranchView {
        branch,
        at: line.doc.base.clone(),
        revision: None,
        gone: false,
        version: line.version,
        window: rules
            .as_ref()
            .map_or(line.doc.window, |r| line.window(r.parallel)),
        parallel: rules.as_ref().map(|r| r.parallel),
        remote: rules.as_ref().and_then(|r| r.remote.clone()),
        depth: submissions.len(),
        candidates,
        submissions,
        after_landed,
        recent,
        recent_from,
        recent_subjects,
        recent_paths,
        recent_failed,
        held: line.doc.held.clone(),
        held_checkouts: line.doc.failed_releases.clone(),
        refused_writes: line.doc.refused_writes.clone(),
        start_failures: crate::start_failures::views(&line.doc, &now),
        unread: None,
        stale: None,
        waits: None,
        home: None,
        after_merge: None,
    })
}

/// The submissions a queued submission's `after` names that have landed,
/// in number order.
pub fn after_landed(line: &Line) -> Vec<u64> {
    let landed = line.landed();
    let named: BTreeSet<u64> = in_queue(line.subs.values())
        .flat_map(|s| s.after.iter().copied())
        .filter(|a| landed.contains(a))
        .collect();
    named.into_iter().collect()
}

/// The submissions a recent line names: a landing's `ids`, a blame's
/// `id`, and a conflict's `id` and the submissions it is `with`.
fn named(line: &serde_json::Value) -> Vec<u64> {
    let ids = |key: &str| -> Vec<u64> {
        line[key]
            .as_array()
            .into_iter()
            .flatten()
            .filter_map(serde_json::Value::as_u64)
            .collect()
    };
    match line["event"].as_str() {
        Some("landed") => ids("ids"),
        Some("blamed") => line["id"].as_u64().into_iter().collect(),
        Some("conflict") => line["id"].as_u64().into_iter().chain(ids("with")).collect(),
        _ => Vec::new(),
    }
}

/// The last `n` lines of a log whose event is one a reader is shown as
/// recent, oldest first, each as written.
pub fn recent(log: &[u8], n: usize) -> Result<Vec<serde_json::Value>> {
    let mut out: Vec<serde_json::Value> = Vec::new();
    for l in std::str::from_utf8(log)?.lines() {
        if l.trim().is_empty() {
            continue;
        }
        let v: serde_json::Value = serde_json::from_str(l)?;
        if v["event"]
            .as_str()
            .is_some_and(|e| RECENT_EVENTS.contains(&e))
        {
            out.push(v);
        }
    }
    let skip = out.len().saturating_sub(n);
    Ok(out.split_off(skip))
}

/// A worktree that has checked out a branch sluice lands on. sluice
/// moves the branch under it and leaves its files as they were, so it is
/// reported, never moved, and never stops a landing
/// (`a-worktree-on-a-branch-sluice-lands-on-is-reported-and-never-moved`).
#[derive(Clone, Debug, PartialEq, Eq, Serialize)]
pub struct Held {
    pub worktree: PathBuf,
    pub branch: String,
}

/// Whether sluice lands on `branch`: it has records, or `policy`, read from
/// the branch's own revision, gives it a gate.
pub fn lands_on(branch: &str, recorded: &[String], policy: Option<&Policy>) -> bool {
    recorded.iter().any(|b| b == branch)
        || policy.is_some_and(|p| matches!(p.rules_for(branch), Ok(Some(_))))
}

impl Sluice<'_> {
    /// Every worktree that has checked out a branch sluice lands on, as
    /// the place seam lists them. A read: a policy it cannot read marks
    /// nothing.
    pub fn held(&self) -> Result<Vec<Held>> {
        let recorded = self.seams.state.branches()?;
        let mut out = Vec::new();
        for c in self.seams.checkout.checked_out()? {
            let policy = if recorded.contains(&c.branch) {
                None
            } else {
                self.policy_at(&c.head).ok().flatten()
            };
            if lands_on(&c.branch, &recorded, policy.as_ref()) {
                out.push(Held {
                    worktree: c.worktree,
                    branch: c.branch,
                });
            }
        }
        Ok(out)
    }

    /// Every branch with records, as last written, each as
    /// [`Sluice::branch_view_of`] reads it, in the order `from`'s policy
    /// names them
    /// (`the-overview-orders-branches-by-the-default-branchs-policy`). A
    /// branch whose policy, revision or records could not be read is shown
    /// with the refusal and hides no other
    /// (`a-branch-that-cannot-be-read-is-refused-alone`): only the records'
    /// own list fails it whole. Each branch's view names its revision as the
    /// last ask of its remote found it, so a forecast can form from what a
    /// reader wrote.
    ///
    /// The order is read from `from`'s policy at the revision its view
    /// reads its policy at, and at `from`'s own revision only where it has
    /// no records, never fetching, so one revision gives everything the
    /// overview reads of that branch's policy.
    pub fn overview(&self, from: Option<&OrderFrom>) -> Result<Vec<BranchView>> {
        let mut out = Vec::new();
        let mut order_at = from.and_then(|f| f.local.clone());
        for branch in self.seams.state.branches()? {
            let read = self.view_read(&branch);
            if from.is_some_and(|f| f.branch == branch) {
                if let Ok(read) = &read {
                    order_at = read.policy_at.clone().or(order_at);
                }
            }
            let view = read
                .and_then(|read| self.view_from(&branch, read))
                .unwrap_or_else(|e| BranchView::unread(&branch, &e));
            out.push(view);
        }
        // The order decides nothing, so a policy it cannot read leaves the
        // branches in name order rather than failing the overview.
        let policy = order_at.and_then(|rev| self.policy_at(&rev).ok().flatten());
        order(&mut out, policy.as_ref());
        Ok(out)
    }

    /// One branch's part of the overview, as last written, read at the
    /// revision its records last saw: what `sluice status` and a waiting
    /// command show of its combinations.
    ///
    /// The records as the host holds them since the last ask of their
    /// remote, with no fetch, and, where that ask was refused, its words;
    /// and the branch's revision as the host holds it, none where that ask
    /// was refused, so a forecast can form from what a reader wrote.
    ///
    /// Its policy at the branch's revision as this host holds it, whether
    /// or not that ask was refused, and at the revision its records last
    /// saw only where the host holds none, so a policy mended outside
    /// sluice ends the branch's refusal with no round run.
    pub fn branch_view_of(&self, branch: &str) -> Result<BranchView> {
        let read = self.view_read(branch)?;
        self.view_from(branch, read)
    }

    /// What a branch's view is read from, before its policy is: its
    /// records as the host holds them, its revision as the host holds it,
    /// and the revision its policy is read at, that one, then the one its
    /// records last saw.
    fn view_read(&self, branch: &str) -> Result<ViewRead> {
        let snapshot = self.seams.state.read_held(branch)?;
        let base = Line::load(branch, snapshot.clone())?.doc.base;
        let held = self.seams.branch.held(branch)?;
        Ok(ViewRead {
            policy_at: held.clone().or(base),
            snapshot,
            held,
        })
    }

    fn view_from(&self, branch: &str, read: ViewRead) -> Result<BranchView> {
        let ViewRead {
            snapshot,
            held,
            policy_at,
        } = read;
        let policy = match policy_at {
            Some(rev) => self
                .policy_at(&rev)
                .with_context(|| format!("{branch}'s policy at {rev}"))?,
            None => None,
        };
        let rules = match &policy {
            Some(p) => p.rules_for(branch)?.cloned(),
            None => None,
        };
        let line = Line::load(branch, snapshot.clone())?;
        let line = line.with_own(self.seams.state.own(branch)?);
        let shown = rules.clone();
        let mut view = branch_view(BranchRead {
            executor: policy.and_then(|p| p.limits.executor),
            progress: self.seams.state.progress(branch)?,
            branch: branch.to_string(),
            snapshot,
            own: self.seams.state.own(branch)?,
            rules,
            now: self.now(),
        })?;
        self.show_waits(&line, shown.as_ref(), &mut view.submissions);
        for sub in view.submissions.iter_mut().filter(|s| !s.failed.is_empty()) {
            self.explain(branch, sub);
        }
        for c in &mut view.candidates {
            if let Err(e) = self.point_at_flakes(branch, &c.revision, &mut c.failed) {
                tracing::warn!(
                    sluice.branch = %branch,
                    sluice.candidate = %c.revision,
                    "reading the results of what it failed failed: {e:#}"
                );
            }
        }
        let stale = self.seams.state.stale(branch);
        view.revision = match &stale {
            Some(_) => None,
            None => held,
        };
        // A branch the host holds no revision of, read with no refusal, is
        // gone; its records are shown all the same.
        view.gone = stale.is_none() && view.revision.is_none();
        if view.gone && view.at.is_none() {
            view.at = line.doc.named.deleted_at.clone();
        }
        view.stale = stale.map(|r| r.to_string());
        view.after_merge = self.after_merge(&line, shown.as_ref())?;
        view.waits = self.seams.state.waits(branch)?;
        let remote = self.seams.branch.remote(branch)?;
        if remote.is_none() {
            // Every checkout of the branch is this host's.
            view.held_checkouts.iter_mut().for_each(|f| f.host = None);
        }
        view.home = Some(HomeView::of(remote));
        view.refused_writes = crate::refused_writes::standing(&view.refused_writes, || self.now());
        Ok(view)
    }
}

/// A branch's records and revisions as its view reads them.
struct ViewRead {
    snapshot: Snapshot,
    held: Option<Rev>,
    policy_at: Option<Rev>,
}

/// A host serving a remote, by its last sign of life.
#[derive(Clone, Debug, PartialEq, Eq, Serialize)]
pub struct HostView {
    pub host: String,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub signer: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub system: Option<String>,
    pub held: u64,
    /// The runs it has room for by its last sign of life; none once it
    /// has lapsed.
    pub room: u64,
    /// The gate's allocation of cores and memory by its last sign of life;
    /// none where an older host's gives none.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub allocation: Option<sluice_seams::Cost>,
    /// The cores and memory its runs hold of it by its last sign of life.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub holds: Option<sluice_seams::Cost>,
    /// Its sign of life says that it is drained: it starts no run.
    #[serde(skip_serializing_if = "std::ops::Not::not")]
    pub drained: bool,
    /// Its sign of life has stood still for the bound, by this host's observation
    /// (`a-claim-lapses-only-when-its-holder-shows-no-sign-of-life`).
    pub lapsed: bool,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub at: Option<String>,
}

impl Sluice<'_> {
    /// Every host serving a remote, by its last sign of life, and whether it
    /// is not connected for the bound.
    pub fn hosts(&self) -> Result<Vec<HostView>> {
        let mut seen = Vec::new();
        for branch in self.seams.state.branches()? {
            seen.push(self.seams.state.connected(&branch)?);
        }
        let mut out = Vec::new();
        for (host, (_, beat)) in self.seams.state.beats()? {
            let gone = |c: &Connected| matches!(c.of(&host), Presence::NotConnected { unseen } if unseen >= self.peer.alive);
            let lapsed = seen.iter().any(gone);
            out.push(HostView {
                signer: beat.signer,
                system: beat.system,
                held: beat.held,
                room: if lapsed {
                    0
                } else {
                    beat.bound.saturating_sub(beat.held)
                },
                allocation: beat.allocation,
                holds: beat.holds,
                drained: beat.drained,
                lapsed,
                at: beat.at,
                host,
            });
        }
        Ok(out)
    }
}

/// The host's runs against its bound: the bound, the submissions' runs
/// running on the host, every repository's, the host's session runs, and
/// the part of the bound session runs never take; and the cores and memory
/// of the gate's allocation that they hold. It decides nothing;
/// `session_capacity` reads the same numbers.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, serde::Deserialize)]
pub struct Room {
    pub bound: usize,
    pub queue: usize,
    pub sessions: usize,
    pub reserve: usize,
    /// The cores of the allocation, of what holds them and kept; none
    /// from an older host process, which counts runs alone.
    #[serde(default)]
    pub cores: RoomCores,
    /// The memory of the allocation and of what holds it, in bytes.
    #[serde(default)]
    pub memory: RoomMemory,
}

/// The host's cores: the gate's allocation, what the submissions' runs and
/// the session runs hold, the cores kept from session runs, and the even
/// share.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, serde::Deserialize)]
pub struct RoomCores {
    pub allocation: usize,
    pub queue: usize,
    pub sessions: usize,
    pub reserve: usize,
    pub share: usize,
}

/// The host's memory, in bytes: the gate's allocation and what the
/// submissions' runs and the session runs hold.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, serde::Deserialize)]
pub struct RoomMemory {
    pub allocation: u64,
    pub queue: u64,
    pub sessions: u64,
}

impl Room {
    /// How many more session runs may start now: the bound less the runs
    /// running, and less the part of the reserve the submissions' runs
    /// don't hold. The reserve is a floor for submissions' runs, never the
    /// last free runs.
    pub fn for_sessions(&self) -> usize {
        self.bound
            .saturating_sub(self.reserve.saturating_sub(self.queue))
            .saturating_sub(self.queue + self.sessions)
    }

    /// How many runs agents' checks hold while they hold a branch's queue
    /// back: the host has no room for a run of the even share, a session
    /// run holds some, and the branch has `queued` submissions while fewer
    /// than its `window` of candidates are under test. `None` when they hold
    /// nothing back.
    pub fn held_by_checks(&self, queued: usize, testing: usize, window: usize) -> Option<usize> {
        let free = self
            .cores
            .allocation
            .saturating_sub(self.cores.queue + self.cores.sessions);
        (self.sessions > 0 && free < self.cores.share.max(1) && queued > 0 && testing < window)
            .then_some(self.sessions)
    }
}

/// The branch whose policy orders the overview, the repository's default
/// (`the-overview-orders-branches-by-the-default-branchs-policy`): its
/// name, and its revision for when it has no records.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct OrderFrom {
    pub branch: String,
    pub local: Option<Rev>,
}

/// `branches` in the order `policy` writes the tables their gates come
/// from, the branches one pattern gives a gate together in name order, and
/// those no table names last in name order
/// (`the-overview-orders-branches-by-the-default-branchs-policy`). No
/// round, gate or landing reads it.
pub fn order(branches: &mut [BranchView], policy: Option<&Policy>) {
    branches.sort_by_cached_key(|b| {
        let table = policy.and_then(|p| p.table_for(&b.branch).ok().flatten());
        (table.unwrap_or(usize::MAX), b.branch.clone())
    });
}

pub const HOME_SCHEMA: &str = "sluice/home@1";

/// One branch as the home view counts it: the overview's own counts.
#[derive(Clone, Debug, PartialEq, Eq, Serialize)]
pub struct BranchCount {
    pub branch: String,
    pub depth: usize,
    pub testing: usize,
    pub parallel: Option<usize>,
    /// The refusal the branch could not be read for, as the overview shows it.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub unread: Option<String>,
}

/// Every branch's counts, as the overview gives them.
pub fn counts(branches: &[BranchView]) -> Vec<BranchCount> {
    branches
        .iter()
        .map(|b| BranchCount {
            branch: b.branch.clone(),
            depth: b.depth,
            testing: b.candidates.iter().filter(|c| c.state.under_test()).count(),
            parallel: b.parallel,
            unread: b.unread.clone(),
        })
        .collect()
}

/// The submissions still in a chain, queued or under test, whose count is
/// a branch's `depth`: what `sluice status <branch>` shows by default.
pub fn in_queue<'a>(
    subs: impl IntoIterator<Item = &'a Submission>,
) -> impl Iterator<Item = &'a Submission> {
    subs.into_iter().filter(|s| !s.state.is_out())
}

/// The worktree a reading of whose a submission is is for: the branch it
/// is on, empty when it is on none, and its path where its own
/// submissions are read by it, as the home view reads them.
#[derive(Debug)]
pub struct Here<'a> {
    path: Option<&'a str>,
    branch: &'a str,
    /// Whether sluice lands on `branch`, read once, when a pull request
    /// opened from it is first found.
    lands_on: OnceCell<bool>,
}

impl<'a> Here<'a> {
    /// The worktree at `path` on `branch`, its own submissions read by
    /// its path: the home view's.
    pub fn at(path: &'a str, branch: &'a str) -> Here<'a> {
        Here {
            path: Some(path),
            branch,
            lands_on: OnceCell::new(),
        }
    }

    /// The worktree on `branch`, its own submissions read by the work they
    /// name: the inbox's and a wait's delivery.
    pub fn on(branch: &'a str) -> Here<'a> {
        Here {
            path: None,
            branch,
            lands_on: OnceCell::new(),
        }
    }

    /// The branch the worktree is on, empty when it is on none.
    pub fn branch(&self) -> &str {
        self.branch
    }

    /// Whether `from` is this worktree's. Never a submission by name, which
    /// no worktree made (`a-submission-by-name-is-the-branchs-own-work`). Its
    /// own: the path it was submitted from where the worktree is read by its
    /// path, else a submission naming no head whose work is the worktree's
    /// branch. A pull request's opened from the worktree's branch, where
    /// sluice lands on that branch nowhere, as `lands_on` says, asked only
    /// when such a request is found and once for this worktree
    /// (`a-pull-requests-submission-is-the-worktrees-on-the-branch-it-was-opened-from`):
    /// no worktree pushes a branch sluice lands on
    /// (`a-submit-pushes-nothing-to-a-branch-sluice-lands-on`).
    pub fn made(&self, from: &Submitter, lands_on: impl FnOnce(&str) -> bool) -> bool {
        if from.by_name() {
            return false;
        }
        let own = match self.path {
            Some(path) => from.path.as_deref() == Some(path),
            None => from.head.is_none() && from.worktree == self.branch,
        };
        own || (!self.branch.is_empty()
            && from.head.as_deref() == Some(self.branch)
            && !*self.lands_on.get_or_init(|| lands_on(self.branch)))
    }
}

/// The latest submission still in a chain that `made` says the worktree
/// made.
pub fn in_play(branches: &[BranchView], made: impl Fn(&Submitter) -> bool) -> Option<&Submission> {
    branches
        .iter()
        .flat_map(|b| &b.submissions)
        .filter(|s| made(&s.from))
        .max_by_key(|s| s.id)
}

/// The submissions the branches' recent lines name, newest first, each
/// with its branch.
pub fn recent_ids(branches: &[BranchView]) -> Vec<(&str, u64)> {
    let mut named: Vec<(&str, &str, u64)> = Vec::new();
    for b in branches {
        let branch = b.branch.as_str();
        for r in &b.recent {
            let at = r["at"].as_str().unwrap_or("");
            match r["event"].as_str() {
                Some("landed") => named.extend(
                    r["ids"]
                        .as_array()
                        .into_iter()
                        .flatten()
                        .filter_map(serde_json::Value::as_u64)
                        .map(|id| (at, branch, id)),
                ),
                Some(_) => named.extend(r["id"].as_u64().map(|id| (at, branch, id))),
                None => {}
            }
        }
    }
    named.sort_by(|a, b| (b.0, b.2).cmp(&(a.0, a.2)));
    named.into_iter().map(|(_, b, id)| (b, id)).collect()
}

impl Sluice<'_> {
    /// Whether `from` is the worktree `here`'s, by the one
    /// reading of [`Here::made`].
    pub fn made(&self, here: &Here<'_>, from: &Submitter) -> bool {
        here.made(from, |branch| self.lands_on_held(branch))
    }

    /// Whether sluice lands on `branch`, as the protection reads it: the
    /// policy at the branch's revision as the host holds it, with no fetch.
    /// A branch the host holds no revision of, or whose policy cannot be
    /// read, is one it lands on nowhere.
    pub fn lands_on_held(&self, branch: &str) -> bool {
        match self.seams.branch.held(branch) {
            Ok(Some(at)) => self.protects(branch, &at).unwrap_or(false),
            _ => false,
        }
    }

    /// The worktree `here`'s submission, as the home view shows it: the
    /// latest still in a chain, else the latest the branches' recent
    /// lines name. A read, as the overview is, of each branch's records
    /// once at most, however many recent lines name it.
    pub fn home(&self, branches: &[BranchView], here: &Here<'_>) -> Result<Option<Submission>> {
        if let Some(s) = in_play(branches, |from| self.made(here, from)) {
            return Ok(Some(s.clone()));
        }
        let mut read: BTreeMap<&str, crate::line::Line> = BTreeMap::new();
        for (branch, id) in recent_ids(branches) {
            let line = match read.entry(branch) {
                Entry::Occupied(e) => e.into_mut(),
                Entry::Vacant(e) => e.insert(self.read_line(branch)?),
            };
            // Live, or moved to the finished records: one file then.
            let s = match line.subs.get(&id) {
                Some(s) => Some(s.clone()),
                None if line.finished.contains_key(&id) => self.finished_sub(branch, id)?,
                None => None,
            };
            if let Some(s) = s.filter(|s| self.made(here, &s.from)) {
                return Ok(Some(s));
            }
        }
        Ok(None)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn line(event: &str, rest: &str) -> String {
        format!("{{\"schema\":\"sluice/log@1\",\"at\":\"2026-10-16T00:00:00Z\",\"event\":\"{event}\"{rest}}}\n")
    }

    #[test]
    fn recent_keeps_the_last_landings_blames_and_conflicts_verbatim() {
        let mut log = String::new();
        log += &line("submitted", ",\"id\":1,\"head\":\"a\"");
        for id in 1..=12 {
            log += &line("landed", &format!(",\"ids\":[{id}],\"to\":\"b\""));
        }
        log += &line("blamed", ",\"id\":13,\"combination\":\"c\"");
        log += &line("ran", ",\"combination\":\"c\",\"task\":\"t\",\"hash\":\"h\",\"outcome\":\"fail\",\"host\":\"x\"");
        log += &line("conflict", ",\"id\":14,\"paths\":[\"p\"],\"with\":[]");

        let r = recent(log.as_bytes(), RECENT).unwrap();
        assert_eq!(r.len(), RECENT);
        assert_eq!(r[0]["ids"][0], 5);
        assert_eq!(r[8]["event"], "blamed");
        assert_eq!(r[9]["event"], "conflict");
        assert_eq!(r[9]["paths"][0], "p");
        assert_eq!(r[9]["schema"], "sluice/log@1");
    }

    #[test]
    fn a_branch_with_records_or_a_gate_is_one_sluice_lands_on() {
        let policy = Policy::parse(
            "[branches.main]\nrequire = [\"#gate\"]\n[branches.\"bolt/*\"]\nrequire = [\"#gate\"]\n",
        )
        .unwrap();
        let recorded = vec!["unit/queued".to_string()];
        assert!(lands_on("main", &[], Some(&policy)));
        assert!(lands_on("bolt/units", &[], Some(&policy)));
        assert!(lands_on("unit/queued", &recorded, None));
        assert!(!lands_on("unit/mine", &recorded, Some(&policy)));
        assert!(!lands_on("main", &[], None));
    }

    fn view(branch: &str, recent: Vec<serde_json::Value>) -> BranchView {
        BranchView {
            branch: branch.into(),
            at: None,
            revision: None,
            gone: false,
            version: 0,
            window: 0,
            parallel: None,
            remote: None,
            depth: 0,
            candidates: Vec::new(),
            submissions: Vec::new(),
            after_landed: Vec::new(),
            recent,
            recent_from: BTreeMap::new(),
            recent_subjects: BTreeMap::new(),
            recent_paths: BTreeMap::new(),
            recent_failed: BTreeMap::new(),
            held: None,
            held_checkouts: Vec::new(),
            refused_writes: Vec::new(),
            start_failures: Vec::new(),
            unread: None,
            stale: None,
            waits: None,
            home: None,
            after_merge: None,
        }
    }

    /// A branch's view from its record files, under `policy`'s gate for
    /// it.
    fn read(policy: &str, files: &[(&str, String)]) -> BranchView {
        let rules = Policy::parse(policy)
            .unwrap()
            .rules_for("main")
            .unwrap()
            .cloned();
        branch_view(BranchRead {
            own: Own::default(),
            branch: "main".into(),
            snapshot: Snapshot {
                version: 1,
                files: files
                    .iter()
                    .map(|(p, b)| (p.to_string(), b.clone().into_bytes()))
                    .collect(),
            },
            rules,
            executor: None,
            progress: BTreeMap::new(),
            now: "2026-12-23T13:19:00Z".into(),
        })
        .unwrap()
    }

    /// A submission under test is given the faults on the systems its
    /// combination has no run under way and no result on, one behind it
    /// every fault, and a decided one none; none is given an asked run's.
    #[test]
    fn a_submission_is_given_the_faults_it_waits_for() {
        const GATE: &str = "[branches.main]\nrequire = []\n";
        let subs = [
            submission(1, "unit/a", "testing"),
            submission(2, "unit/b", "queued"),
            submission(3, "unit/c", "landed"),
        ];
        let fault = |system: &str, asked: bool, next: &str| {
            serde_json::json!({
                "host": "pool/forge", "system": system, "asked": asked, "step": "equip",
                "words": "proto install: could not be run", "since": "2026-12-23T12:37:10Z",
                "runs": 5, "wait": 960, "next_at": next, "first": "c1r",
            })
        };
        let ended = |none: bool| {
            let outcome = match none {
                true => crate::records::CheckOutcome::None {
                    why: "could not start".into(),
                },
                false => crate::records::CheckOutcome::Passed,
            };
            crate::records::Ended {
                at: "2026-12-23T12:40:00Z".into(),
                outcomes: BTreeMap::from([("a:test".to_string(), outcome)]),
                timed_out: false,
                why: none.then(|| "could not start".to_string()),
                untaken: false,
                never_cached: Vec::new(),
                settings: Vec::new(),
                unproven: Vec::new(),
                quarantine_unread: None,
                files_pushed: None,
            }
        };
        let run = |state: RunState, end: Option<bool>| {
            let mut run: crate::records::SystemRun = serde_json::from_value(serde_json::json!({
                "system": "linux-x64", "checks": ["a:test"], "state": "open",
            }))
            .unwrap();
            run.state = state;
            run.ended = end.map(ended);
            run
        };
        // The view with the runs `runs` of #1's combination on `linux-x64`.
        let seen = |runs: Vec<crate::records::SystemRun>| {
            let mut doc = crate::records::BranchDoc::new("main");
            doc.candidates = vec![serde_json::from_value(serde_json::json!({
                "id": "c1", "on": "r0", "submissions": [1], "revision": "c1r",
                "state": "testing",
            }))
            .unwrap()];
            doc.candidates[0].runs = runs;
            doc.start_failures = [
                fault("linux-x64", false, "2026-12-23T13:20:00Z"),
                fault("linux-arm64", false, "2026-12-23T13:18:00Z"),
                fault("linux-x64", true, "2026-12-23T13:20:00Z"),
            ]
            .into_iter()
            .map(|f| serde_json::from_value(f).unwrap())
            .collect();
            let doc = String::from_utf8(crate::records::to_document(&doc)).unwrap();
            let mut files: Vec<(&str, String)> =
                subs.iter().map(|(p, d)| (p.as_str(), d.clone())).collect();
            files.push((crate::records::BRANCH_FILE, doc));
            read(GATE, &files)
        };
        let given = |v: &BranchView, id: u64| -> Vec<(String, Option<String>)> {
            v.faults_of(id)
                .into_iter()
                .map(|f| (f.system.unwrap(), f.next_at))
                .collect()
        };
        let x64 = (
            "linux-x64".to_string(),
            Some("2026-12-23T13:20:00Z".to_string()),
        );
        // Its wait is over, so it names no next try.
        let arm64 = ("linux-arm64".to_string(), None);

        // Under test, its last run could not start and the next is open.
        let v = seen(vec![
            run(RunState::Closed, Some(true)),
            run(RunState::Open, None),
        ]);
        assert_eq!(v.start_failures.len(), 3);
        assert_eq!(given(&v, 1), [x64.clone(), arm64.clone()]);
        // Behind it, and decided.
        assert_eq!(given(&v, 2), [x64.clone(), arm64.clone()]);
        assert!(given(&v, 3).is_empty(), "decided");
        // Its run goes on elsewhere, or passed there.
        for goes_on in [
            run(RunState::Claimed, None),
            run(RunState::Running, None),
            run(RunState::Closed, Some(false)),
        ] {
            let v = seen(vec![run(RunState::Closed, Some(true)), goes_on]);
            assert_eq!(given(&v, 1), std::slice::from_ref(&arm64));
            assert_eq!(given(&v, 2), [x64.clone(), arm64.clone()]);
        }

        // Its checks there passed with no job, which settles the system
        // alone, and not beside a run that still waits.
        let mut no_job = run(RunState::Closed, Some(false));
        no_job.ended.as_mut().unwrap().why = Some(crate::machine::checks::NOTHING_READ.into());
        let v = seen(vec![no_job.clone()]);
        assert_eq!(given(&v, 1), std::slice::from_ref(&arm64));
        for waits in [run(RunState::Closed, Some(true)), run(RunState::Open, None)] {
            let v = seen(vec![waits, no_job.clone()]);
            assert_eq!(given(&v, 1), [x64.clone(), arm64.clone()]);
        }

        // As a reader's document gives it, and one from before it.
        let mut json = serde_json::to_value(&v).unwrap();
        let entry = &json["start_failures"][0];
        assert_eq!(entry["next_at"], "2026-12-23T13:20:00Z");
        assert!(entry.get("wait").is_none() && entry.get("first").is_none());
        json.as_object_mut().unwrap().remove("start_failures");
        let before: BranchView = serde_json::from_value(json).unwrap();
        assert!(before.start_failures.is_empty());
    }

    /// A branch names the remote its policy lands it on, and a branch kept
    /// in this host's repository names none.
    #[test]
    fn a_branch_names_its_remote_by_the_policys_name() {
        let on = read("[branches.main]\nrequire = []\nremote = \"origin\"\n", &[]);
        assert_eq!(on.remote.as_deref(), Some("origin"));
        assert_eq!(serde_json::to_value(&on).unwrap()["remote"], "origin");
        let local = read("[branches.main]\nrequire = []\n", &[]);
        assert_eq!(local.remote, None);
        let json = serde_json::to_value(&local).unwrap();
        assert!(json.get("remote").is_none(), "{json}");
    }

    /// A branch lists every checkout its state names whose release failed,
    /// held or still tried, each as `sluice status --json` names it; one
    /// with none an empty list.
    #[test]
    fn a_branch_lists_its_checkouts_whose_release_failed() {
        const GATE: &str = "[branches.main]\nrequire = []\n";
        let mut doc = crate::records::BranchDoc::new("main");
        doc.failed_releases = vec![
            FailedRelease {
                place: "sluice/try/main/48".into(),
                failed: "preview: down\nusage: scripts/preview up\n".into(),
                tries: 4,
                at: "2026-10-23T09:00:00Z".into(),
                stopped: true,
                host: Some("deneb".into()),
            },
            FailedRelease {
                place: "sluice/try/main/51".into(),
                failed: "busy".into(),
                tries: 1,
                at: "2026-10-23T09:05:00Z".into(),
                stopped: false,
                host: None,
            },
        ];
        let branch = String::from_utf8(crate::records::to_document(&doc)).unwrap();
        let v = read(GATE, &[(crate::records::BRANCH_FILE, branch)]);
        assert_eq!(v.held_checkouts, doc.failed_releases);
        assert_eq!(
            serde_json::to_value(&v).unwrap()["held_checkouts"],
            serde_json::json!([
                {"place": "sluice/try/main/48", "failed": "preview: down\nusage: scripts/preview up\n",
                 "tries": 4, "at": "2026-10-23T09:00:00Z", "stopped": true, "host": "deneb"},
                {"place": "sluice/try/main/51", "failed": "busy",
                 "tries": 1, "at": "2026-10-23T09:05:00Z", "stopped": false},
            ])
        );

        let none = read(GATE, &[]);
        assert_eq!(
            serde_json::to_value(&none).unwrap()["held_checkouts"],
            serde_json::json!([])
        );
    }

    fn submission(id: u64, worktree: &str, state: &str) -> (String, String) {
        (
            format!("submissions/{id}.json"),
            format!(
                "{{\"schema\":\"sluice/submission@1\",\"id\":{id},\"branch\":\"main\",\
                 \"head\":\"h{id}\",\"from\":{{\"agent\":\"a\",\"worktree\":\"{worktree}\"}},\
                 \"submitted\":\"t\",\"after\":[],\"priority\":0,\"attempt\":1,\
                 \"state\":\"{state}\"}}"
            ),
        )
    }

    /// `id`'s record in `state`, queued after `after`.
    fn after(id: u64, state: &str, after: &[u64]) -> (String, String) {
        let (path, doc) = submission(id, "unit/a", state);
        let after = format!("\"after\":{after:?}");
        (path, doc.replace("\"after\":[]", &after))
    }

    /// A branch names the landed submissions a queued one's `after` names,
    /// live or moved to the finished index, in number order; one no queued
    /// submission names, or one still queued, is no part of it.
    #[test]
    fn a_branch_names_the_landed_submissions_its_queue_waits_behind() {
        const GATE: &str = "[branches.main]\nrequire = []\n";
        let subs = [
            after(1, "landed", &[]),
            after(3, "landed", &[]),
            after(5, "queued", &[4, 3, 6]),
            after(6, "queued", &[]),
            after(7, "failed", &[1]),
        ];
        let mut files: Vec<(&str, String)> =
            subs.iter().map(|(p, d)| (p.as_str(), d.clone())).collect();
        files.push((
            crate::records::FINISHED_INDEX,
            "{\"id\":4,\"state\":\"landed\",\"worktree\":\"unit/a\"}\n".into(),
        ));
        let v = read(GATE, &files);
        assert_eq!(v.after_landed, [3, 4]);
        assert_eq!(
            serde_json::to_value(&v).unwrap()["after_landed"],
            serde_json::json!([3, 4])
        );
        let none = read(GATE, &[]);
        assert_eq!(
            serde_json::to_value(&none).unwrap()["after_landed"],
            serde_json::json!([])
        );
    }

    /// Each combination names the branch's revision it was formed on beside
    /// its own; a document from before it reads with none.
    #[test]
    fn a_combination_names_the_revision_it_was_formed_on() {
        const GATE: &str = "[branches.main]\nrequire = []\n";
        let mut doc = crate::records::BranchDoc::new("main");
        doc.candidates = vec![serde_json::from_value(serde_json::json!({
            "id": "c1", "on": "r0", "submissions": [1, 2], "revision": "c12",
            "state": "testing",
        }))
        .unwrap()];
        let branch = String::from_utf8(crate::records::to_document(&doc)).unwrap();
        let v = read(GATE, &[(crate::records::BRANCH_FILE, branch)]);
        assert_eq!(v.candidates[0].on, Some(Rev::new("r0")));
        let json = serde_json::to_value(&v).unwrap();
        assert_eq!(json["candidates"][0]["on"], "r0");
        assert_eq!(json["candidates"][0]["revision"], "c12");
        assert_eq!(
            json["candidates"][0]["submissions"],
            serde_json::json!([1, 2])
        );

        let mut before = json.clone();
        before["candidates"][0]
            .as_object_mut()
            .unwrap()
            .remove("on");
        before.as_object_mut().unwrap().remove("after_landed");
        let read: BranchView = serde_json::from_value(before).unwrap();
        assert_eq!(read.candidates[0].on, None);
        assert_eq!(read.after_landed, Vec::<u64>::new());
    }

    /// A branch read from its records alone names no revision of the
    /// branch, and says nothing of one.
    #[test]
    fn a_branch_read_alone_names_no_revision() {
        let v = read("[branches.main]\nrequire = []\n", &[]);
        assert_eq!(v.revision, None);
        assert!(serde_json::to_value(&v).unwrap().get("revision").is_none());
    }

    /// Each submission a recent line names, by the worktree it came from,
    /// whether still live or moved to the finished index; the recent lines
    /// themselves as written.
    #[test]
    fn a_branch_names_where_its_recent_submissions_came_from() {
        const GATE: &str = "[branches.main]\nrequire = []\n";
        let mut log = String::new();
        log += &line("landed", ",\"ids\":[1],\"to\":\"b\"");
        log += &line("blamed", ",\"id\":2,\"combination\":\"c\"");
        log += &line("conflict", ",\"id\":3,\"paths\":[\"p\"],\"with\":[1]");
        log += &line("conflict", ",\"id\":9,\"paths\":[\"p\"],\"with\":[]");
        let (two, two_doc) = submission(2, "unit/b", "failed");
        let (three, three_doc) = submission(3, "pull/41", "conflict");
        let files = [
            (LOG_FILE, log.clone()),
            (
                crate::records::FINISHED_INDEX,
                "{\"id\":1,\"state\":\"landed\",\"worktree\":\"unit/a\"}\n".to_string(),
            ),
            (two.as_str(), two_doc),
            (three.as_str(), three_doc),
        ];
        let v = read(GATE, &files);
        assert_eq!(
            serde_json::to_value(&v).unwrap()["recent_from"],
            serde_json::json!({"1": "unit/a", "2": "unit/b", "3": "pull/41"}),
            "an id in no record is left out"
        );
        assert_eq!(v.recent, recent(log.as_bytes(), RECENT).unwrap());

        let (one, one_doc) = submission(1, "unit/a", "queued");
        let queued = read(GATE, &[(one.as_str(), one_doc)]);
        assert_eq!(
            serde_json::to_value(&queued).unwrap()["recent_from"],
            serde_json::json!({})
        );
    }

    /// The subject of each submission a recent line names whose submit gave
    /// one, live or from the finished index; none for one with no subject
    /// or an index line written before subjects were kept.
    #[test]
    fn a_branch_names_the_subjects_of_its_recent_submissions() {
        const GATE: &str = "[branches.main]\nrequire = []\n";
        let subject = |id: u64, worktree: &str, given: &str| {
            let (path, doc) = submission(id, worktree, "landed");
            let doc = doc.replacen(
                "\"state\":",
                &format!("\"subject\":{given:?},\"state\":"),
                1,
            );
            (path, doc)
        };
        let log = line("landed", ",\"ids\":[1,2],\"to\":\"b\"");
        let (one, one_doc) = subject(1, "unit/a", "Batch review cards");
        let (two, two_doc) = submission(2, "unit/b", "landed");
        let live = read(
            GATE,
            &[
                (LOG_FILE, log.clone()),
                (one.as_str(), one_doc),
                (two.as_str(), two_doc),
            ],
        );
        let json = serde_json::to_value(&live).unwrap();
        assert_eq!(
            json["recent_subjects"],
            serde_json::json!({"1": "Batch review cards"})
        );
        assert_eq!(
            json["recent_from"],
            serde_json::json!({"1": "unit/a", "2": "unit/b"})
        );

        let finished = read(
            GATE,
            &[
                (LOG_FILE, log.clone()),
                (
                    crate::records::FINISHED_INDEX,
                    "{\"id\":1,\"state\":\"landed\",\"worktree\":\"unit/a\",\
                     \"subject\":\"Batch review cards\"}\n\
                     {\"id\":2,\"state\":\"landed\",\"worktree\":\"unit/b\"}\n"
                        .to_string(),
                ),
            ],
        );
        assert_eq!(
            serde_json::to_value(&finished).unwrap()["recent_subjects"],
            serde_json::json!({"1": "Batch review cards"})
        );
        assert_eq!(finished.recent_from, live.recent_from);
        assert_eq!(finished.recent, live.recent);

        let (one, one_doc) = submission(1, "unit/a", "queued");
        let queued = read(GATE, &[(one.as_str(), one_doc)]);
        assert_eq!(
            serde_json::to_value(&queued).unwrap()["recent_subjects"],
            serde_json::json!({})
        );
    }

    /// `id`'s record in `state` from `worktree`, submitted from `path`.
    fn from_path(id: u64, worktree: &str, path: &str, state: &str) -> (String, String) {
        let (file, doc) = submission(id, worktree, state);
        let from = format!("\"worktree\":\"{worktree}\",\"path\":\"{path}\"");
        (
            file,
            doc.replacen(&format!("\"worktree\":\"{worktree}\""), &from, 1),
        )
    }

    /// The folder of each live submission the recent lines name, a blame's
    /// and a conflict's, from its record's `from.path`.
    #[test]
    fn a_branch_names_the_folders_of_its_recent_live_submissions() {
        let mut log = String::new();
        log += &line("blamed", ",\"id\":2,\"combination\":\"c\"");
        log += &line("conflict", ",\"id\":3,\"paths\":[\"p\"],\"with\":[]");
        let (two, two_doc) = from_path(2, "unit/b", "/w/unit-b", "failed");
        let (three, three_doc) = from_path(3, "unit/c", "/w/unit-c", "conflict");
        let v = read(
            "[branches.main]\nrequire = []\n",
            &[
                (LOG_FILE, log),
                (two.as_str(), two_doc),
                (three.as_str(), three_doc),
            ],
        );
        assert_eq!(
            serde_json::to_value(&v).unwrap()["recent_paths"],
            serde_json::json!({"2": "/w/unit-b", "3": "/w/unit-c"})
        );
    }

    /// A landed submission moved to the finished records, whose index keeps
    /// no folder, has no path; its worktree stays
    /// (`a-finished-submission-leaves-the-live-records-unchanged-in-form`).
    #[test]
    fn a_landed_submission_has_no_recent_path() {
        let v = read(
            "[branches.main]\nrequire = []\n",
            &[
                (LOG_FILE, line("landed", ",\"ids\":[1],\"to\":\"b\"")),
                (
                    crate::records::FINISHED_INDEX,
                    "{\"id\":1,\"state\":\"landed\",\"worktree\":\"unit/a\"}\n".to_string(),
                ),
            ],
        );
        let json = serde_json::to_value(&v).unwrap();
        assert_eq!(json["recent_paths"], serde_json::json!({}));
        assert_eq!(json["recent_from"], serde_json::json!({"1": "unit/a"}));
    }

    /// A pull request's submission records no `from.path`, so a blame of it
    /// has no path.
    #[test]
    fn a_pull_requests_submission_has_no_recent_path() {
        let (five, five_doc) = submission(5, "pull/41", "failed");
        let v = read(
            "[branches.main]\nrequire = []\n",
            &[
                (LOG_FILE, line("blamed", ",\"id\":5,\"combination\":\"c\"")),
                (five.as_str(), five_doc),
            ],
        );
        assert_eq!(
            serde_json::to_value(&v).unwrap()["recent_paths"],
            serde_json::json!({})
        );
    }

    /// The failed checks of each blamed submission a recent line names, in
    /// its record's order.
    #[test]
    fn a_branch_names_the_failed_tests_of_its_recent_blames() {
        let (two, two_doc) = submission(2, "unit/b", "failed");
        let two_doc = two_doc.replacen(
            "\"state\":",
            "\"failed\":[{\"task\":\"cli:test\",\"hash\":\"h1\"},\
             {\"task\":\"core:test\",\"hash\":\"h2\"}],\"state\":",
            1,
        );
        let v = read(
            "[branches.main]\nrequire = []\n",
            &[
                (LOG_FILE, line("blamed", ",\"id\":2,\"combination\":\"c\"")),
                (two.as_str(), two_doc),
            ],
        );
        assert_eq!(
            serde_json::to_value(&v).unwrap()["recent_failed"],
            serde_json::json!({"2": ["cli:test", "core:test"]})
        );
    }

    /// A branch whose recent lines name a landing and a conflict alone
    /// names no failed tests.
    #[test]
    fn a_branch_with_no_blame_has_no_recent_failed() {
        let mut log = String::new();
        log += &line("landed", ",\"ids\":[1],\"to\":\"b\"");
        log += &line("conflict", ",\"id\":3,\"paths\":[\"p\"],\"with\":[1]");
        let (three, three_doc) = submission(3, "unit/c", "conflict");
        let v = read(
            "[branches.main]\nrequire = []\n",
            &[(LOG_FILE, log), (three.as_str(), three_doc)],
        );
        assert_eq!(
            serde_json::to_value(&v).unwrap()["recent_failed"],
            serde_json::json!({})
        );
    }

    /// A reader's document from a sluice before `recent_subjects` reads
    /// with none.
    #[test]
    fn a_branch_view_without_recent_subjects_reads() {
        let mut json = serde_json::to_value(view("main", Vec::new())).unwrap();
        json.as_object_mut().unwrap().remove("recent_subjects");
        let back: BranchView = serde_json::from_value(json).unwrap();
        assert!(back.recent_subjects.is_empty());
    }

    #[test]
    fn recent_ids_are_newest_first_across_branches() {
        let at = |t: &str, rest: &str| -> serde_json::Value {
            serde_json::from_str(&format!("{{\"at\":\"{t}\"{rest}}}")).unwrap()
        };
        let a = view(
            "a",
            vec![
                at(
                    "2026-10-16T01:00:00Z",
                    ",\"event\":\"landed\",\"ids\":[1,2]",
                ),
                at("2026-10-16T03:00:00Z", ",\"event\":\"blamed\",\"id\":5"),
            ],
        );
        let b = view(
            "b",
            vec![at(
                "2026-10-16T02:00:00Z",
                ",\"event\":\"conflict\",\"id\":3",
            )],
        );
        assert_eq!(
            recent_ids(&[a, b]),
            [("a", 5), ("b", 3), ("a", 2), ("a", 1)]
        );
    }

    fn from(worktree: &str, path: Option<&str>, head: Option<&str>) -> Submitter {
        Submitter {
            agent: "a".into(),
            worktree: worktree.into(),
            path: path.map(Into::into),
            head: head.map(Into::into),
            host: None,
            session: None,
        }
    }

    /// A worktree made what names its path, or its branch as a pull
    /// request's head where sluice lands on that branch nowhere; read by
    /// its branch, what names its branch as its work and no head.
    #[test]
    fn a_worktree_made_what_names_its_path_or_its_branch_as_a_pull_requests_head() {
        let nowhere = |_: &str| false;
        let here = Here::at("/w/unit", "unit");
        assert!(here.made(&from("unit", Some("/w/unit"), None), nowhere));
        assert!(here.made(&from("pull/9", None, Some("unit")), nowhere));
        assert!(!here.made(&from("unit", None, None), nowhere));
        assert!(!here.made(&from("pull/9", None, Some("other")), nowhere));
        let detached = Here::at("/w/unit", "");
        assert!(!detached.made(&from("pull/9", None, Some("")), nowhere));

        let on = Here::on("unit");
        assert!(on.made(&from("unit", None, None), nowhere));
        assert!(on.made(&from("pull/9", None, Some("unit")), nowhere));
        assert!(!on.made(&from("unit-b", None, None), nowhere));
        assert!(!on.made(&from("pull/9", None, Some("other")), nowhere));
    }

    /// A submission by name is no worktree's
    /// (`a-submission-by-name-is-the-branchs-own-work`), and a pull request
    /// from a branch sluice lands on is no worktree's either; whether
    /// sluice lands on the branch is asked once, and only when such a
    /// request is found.
    #[test]
    fn a_submission_by_name_or_a_request_from_a_branch_sluice_lands_on_is_no_worktrees() {
        let asked = std::cell::Cell::new(0);
        let lands_on = |branch: &str| {
            assert_eq!(branch, "bolt/x");
            asked.set(asked.get() + 1);
            true
        };
        let on = Here::on("bolt/x");
        assert!(!on.made(&from("bolt/x", None, Some("bolt/x")), lands_on));
        assert!(on.made(&from("bolt/x", None, None), lands_on), "its own");
        assert_eq!(asked.get(), 0, "asked only for a request");
        assert!(!on.made(&from("pull/9", None, Some("bolt/x")), lands_on));
        assert!(!on.made(&from("pull/10", None, Some("bolt/x")), lands_on));
        assert_eq!(asked.get(), 1, "asked once");
        let at = Here::at("/w/bolt-x", "bolt/x");
        assert!(!at.made(&from("bolt/x", None, Some("bolt/x")), lands_on));
        assert!(!at.made(&from("pull/9", None, Some("bolt/x")), lands_on));
        assert!(at.made(&from("bolt/x", Some("/w/bolt-x"), None), lands_on));
    }

    /// The home view on the branch: a submission by name of the branch a
    /// worktree has checked out is not shown as the worktree's, queued or
    /// landed, nor a request from that branch, which sluice lands on; the
    /// worktree's own is.
    #[test]
    fn the_home_view_takes_no_submission_by_name() {
        use chrono::{DateTime, TimeZone, Utc};
        use sluice_fakes::Fakes;

        use crate::{Clock, SubmitHead, SubmitRequest};

        struct Noon;

        impl Clock for Noon {
            fn now(&self) -> DateTime<Utc> {
                Utc.with_ymd_and_hms(2026, 11, 6, 12, 0, 0).unwrap()
            }
        }

        let f = Fakes::new();
        let tip = f.world.init(
            "main",
            &[
                (
                    crate::policy::POLICY_PATH,
                    "[tests]\nrunner = \"fake\"\n\n[checkout]\n\n\
                     [branches.main]\nrequire = []\n\
                     [branches.\"bolt/*\"]\nrequire = []\n",
                ),
                ("a/lib", "a1"),
            ],
        );
        let at = f.world.work(&tip, &[("a/lib", Some("a2"))]);
        f.world.set_branch("bolt/x", &at);
        let s = Sluice::new(
            crate::Seams {
                checkout: &f.checkout,
                tests: &f.tests,
                branch: &f.branch,
                driver: &f.driver,
                state: &f.state,
                deliveries: &f.deliveries,
                approvals: &f.approvals,
                quarantine: &sluice_seams::NoQuarantine,
            },
            &Noon,
        );
        let submit = |head: SubmitHead| {
            s.submit(&SubmitRequest {
                head,
                branch: "main".into(),
                after: Vec::new(),
                priority: 0,
                subject: None,
                trace: None,
                drive: None,
            })
            .unwrap()
            .unwrap()
            .id
        };
        let by_name = submit(SubmitHead::Branch("bolt/x".into()));
        let here = Here::at("/w/bolt-x", "bolt/x");
        let branches = s.overview(None).unwrap();
        assert!(branches[0].submissions.iter().any(|x| x.id == by_name));
        assert_eq!(s.home(&branches, &here).unwrap(), None, "queued");
        for _ in 0..24 {
            s.step("main").unwrap();
        }
        assert_eq!(
            s.state(by_name).unwrap().unwrap().state,
            crate::records::State::Landed
        );
        let branches = s.overview(None).unwrap();
        assert!(recent_ids(&branches).contains(&("main", by_name)));
        assert_eq!(s.home(&branches, &here).unwrap(), None, "landed");

        // A request from the branch, which sluice lands on, is no
        // worktree's; one from a branch sluice lands on nowhere is.
        let mut request = s.state(by_name).unwrap().unwrap();
        request.from = from("pull/9", None, Some("bolt/x"));
        assert!(!s.made(&here, &request.from));
        f.world.set_branch("unit", &at);
        assert!(s.made(
            &Here::at("/w/unit", "unit"),
            &from("pull/9", None, Some("unit"))
        ));
        // The worktree's own, by its path.
        assert!(s.made(&here, &from("bolt/x", Some("/w/bolt-x"), None)));
    }

    /// The policy's tables in the order written, a pattern's branches
    /// together in name order, unnamed branches last.
    #[test]
    fn orders_branches_by_the_policy() {
        let policy = Policy::parse(
            "[branches.main]\nrequire = []\n\
             [branches.\"bolt/*\"]\nrequire = []\n\
             [branches.release]\nrequire = []\n",
        )
        .unwrap();
        let names = |v: &[BranchView]| v.iter().map(|b| b.branch.clone()).collect::<Vec<_>>();
        let mut v: Vec<BranchView> = ["scratch", "release", "bolt/b", "main", "bolt/a", "aside"]
            .iter()
            .map(|b| view(b, Vec::new()))
            .collect();
        order(&mut v, Some(&policy));
        assert_eq!(
            names(&v),
            ["main", "bolt/a", "bolt/b", "release", "aside", "scratch"]
        );
        order(&mut v, None);
        assert_eq!(
            names(&v),
            ["aside", "bolt/a", "bolt/b", "main", "release", "scratch"]
        );
    }

    /// Checks hold a branch back only with no room on the host for a run
    /// of the even share, a check holding some of it, and the branch with
    /// room in its window for a submission queued: on twelve cores with an
    /// even share of four, the runs and the cores each kind holds.
    #[test]
    fn checks_hold_a_queue_back_only_when_they_take_its_room() {
        let room = |(queue, queue_cores), (sessions, session_cores)| Room {
            bound: 3,
            queue,
            sessions,
            reserve: 0,
            cores: RoomCores {
                allocation: 12,
                queue: queue_cores,
                sessions: session_cores,
                reserve: 0,
                share: 4,
            },
            memory: RoomMemory::default(),
        };
        assert_eq!(room((2, 8), (1, 4)).held_by_checks(1, 2, 3), Some(1));
        assert_eq!(room((1, 4), (2, 8)).held_by_checks(1, 1, 3), Some(2));
        // A release build of eight cores and an agent's check of one leave
        // three cores, less than the even share, though a run is free.
        assert_eq!(room((1, 8), (1, 1)).held_by_checks(1, 1, 3), Some(1));
        assert_eq!(
            room((2, 2), (1, 1)).held_by_checks(1, 2, 3),
            None,
            "room for a run of the even share"
        );
        assert_eq!(
            room((3, 12), (0, 0)).held_by_checks(1, 3, 4),
            None,
            "no check"
        );
        assert_eq!(
            room((2, 8), (1, 4)).held_by_checks(0, 2, 3),
            None,
            "none queued"
        );
        assert_eq!(
            room((2, 8), (1, 4)).held_by_checks(1, 2, 2),
            None,
            "window full"
        );
    }

    #[test]
    fn recent_of_no_log_is_empty() {
        assert!(recent(b"", RECENT).unwrap().is_empty());
    }
}
