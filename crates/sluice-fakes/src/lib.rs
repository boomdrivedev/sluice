//! In-memory profiles of all five seams, and of the deliveries of each
//! drive's store, scriptable per test.
//!
//! One [`World`] holds everything a host would: a repository of commits
//! and refs, the places made on it and the runs started in them, the
//! sessions' places, and the records. Each seam's fake is a view of the
//! world implementing that seam's trait and nothing else.
//!
//! The records fake stores the real bytes the core writes, so a file
//! store need only put them on disk.

pub mod connected;

use std::cell::Cell;
use std::collections::{BTreeMap, BTreeSet, VecDeque};
use std::path::{Path, PathBuf};
use std::sync::{Arc, Condvar, Mutex};

use anyhow::{anyhow, bail, Result};
use chrono::{DateTime, Duration as Span, SecondsFormat, TimeZone, Utc};
use sluice_core::host_facts::HostFacts;
use sluice_core::line::Line as BranchLine;
use sluice_core::machine::act::end_of;
use sluice_core::machine::lead::{Barred, Waited};
use sluice_core::machine::log::read::{read, Place as EventPlace};
use sluice_core::machine::log::results::{self, OfRun};
use sluice_core::machine::{new_id, with_kept, Branch as QueueBranch, BranchKey, Brought, Turn};
use sluice_core::policy::POLICY_PATH;
use sluice_core::records::{parse_lines, to_line, Made, ResultKind, ResultLine};
use sluice_core::{Clock, Seams, Sluice};
use sluice_events::host::Event as HostEvent;
use sluice_events::{v8, Event};
use sluice_seams::connected::{Connected, Facts, Here, Host, Signs};
use sluice_seams::event_refused::EventRefused;
use sluice_seams::NumberedEvent;
use sluice_seams::{
    ActCame, Adopted, Alive, Approval, Approvals, AtBound, BaseCheck, BesideWhy, Branch, Changes,
    CheckFigures, CheckedOut, Checkout, ContestingCommit, Cost, DeclaredCost, Deliveries, Delivery,
    Driver, Ending, Enforced, Equip, EquipStep, Equipped, Formed, GoesLast, GoneRelease, Guard,
    Hand, Holder, HostCopy, HostRun, KeptHere, KeptOutTask, Landed, LandingCommit, LastResult,
    Listed, Listing, Looked, Merges, Moved, Network, NextNumber, NotRun, Notification, OpenAct,
    Outcome, Over, Own, Part, Place, PreviewEnd, PreviewPlace, Progress, Proof, PushUnanswered,
    Pushing, ReadRefused, Reading, Reads, ReleaseFailure, ReleasePolicy, Released, RemoteSaid,
    RemoteWaits, ResultAsk, Rev, RunHandle, RunKind, RunLogs, RunReport, RunRequest, Running,
    Session, SessionPlace, Setting, Settings, SettingsRefusal, Signed, SignedRun, Snapshot, Source,
    StartFailed, State, Stopped, StoreCommit, StoreEvent, Submitter, Taken, TaskLog, TaskProgress,
    TaskResult, TaskState, Tests, Tree as SettingsTree, TreeRead, Unanswered, WorkflowsOf, Written,
    NO_APPROVALS,
};

thread_local! {
    /// How often the worlds of this thread's test answer yet
    /// ([`World::answers_at_most`]).
    static ANSWERS: std::cell::Cell<Option<u32>> = const { std::cell::Cell::new(None) };
}

/// A lock of the fakes' shared state, which a thread's panic does not
/// poison: the profiles that the fakes stand in for move between threads,
/// so the world they share is behind a `Mutex`, each lock held within one
/// call.
trait Locked<T> {
    fn locked(&self) -> std::sync::MutexGuard<'_, T>;
}

impl<T> Locked<T> for Mutex<T> {
    fn locked(&self) -> std::sync::MutexGuard<'_, T> {
        ANSWERS.with(|left| {
            let next = left.get().map(|left| left.checked_sub(1));
            left.set(next.map(|next| next.expect("one round asks without end")));
        });
        self.lock()
            .unwrap_or_else(std::sync::PoisonError::into_inner)
    }
}

/// A tree: path to content.
pub type Tree = BTreeMap<String, String>;

/// A fault a test schedules for the next move of a branch.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Crash {
    /// The process stops before the branch moves.
    BeforeMove,
    /// The process stops after the branch moved, before it is recorded.
    AfterMove,
    /// The step stops once, after the next checkout is made, before
    /// anything is written of it.
    AfterCheckout,
    /// The step stops once, after the next run's checks are started,
    /// before its `running` is written.
    AfterStart,
    /// The step stops once, after the next checkout is released,
    /// before its run is written closed.
    AfterRelease,
    /// The step stops once, before the next dispatch of a pool's job is sent.
    BeforeDispatch,
    /// The step stops once, after the next dispatch of a pool's job is
    /// sent, before it is written.
    AfterDispatch,
    /// The process stops before the next change of lead is written in the
    /// branch's lead ref.
    BeforeLeadRef,
    /// The process stops once the next change of lead is written in the
    /// branch's lead ref, before anything else is done of it.
    AfterLeadRef,
}

/// What became of a push whose answer the host never reads, nor what the
/// refs hold after it.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Unread {
    /// The remote never took it.
    Lost,
    /// The remote took it.
    Made,
}

/// How a push of a submitted head that is sent fails.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum HeadPush {
    /// Its host reads no answer, nor what the remote holds after it.
    Unread(Unread),
    /// The remote refuses it, in these words.
    Refused(String),
}

#[derive(Clone, Debug)]
struct Commit {
    tree: Tree,
    parents: Vec<Rev>,
    message: String,
    generation: u64,
}

#[derive(Clone, Debug)]
pub struct MoveRecord {
    pub branch: String,
    pub from: Rev,
    pub to: Rev,
}

/// A push of a branch kept on a remote and of its lead ref together, sent
/// by the branch's lead, whatever its answer.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct PushRecord {
    pub branch: String,
    /// Who sent it.
    pub by: Holder,
    /// The revision that its lease names.
    pub from: Rev,
    /// The revision it moves the branch to; `None` for a removal.
    pub to: Option<Rev>,
}

type Predicate = Arc<dyn Fn(&Tree) -> bool + Send + Sync>;

/// What a run made of one task, as a check or as a task a check
/// depends on.
#[derive(Clone)]
enum Seen {
    Ran(TaskResult),
    /// It could not run, with why.
    NotRun(String),
    /// A task it depends on did not pass, so the runner skipped it.
    Skipped,
}

#[derive(Clone)]
struct TaskDef {
    name: String,
    /// The paths the task reads, by prefix; also its project.
    prefix: String,
    tags: BTreeSet<String>,
    /// Its pass is neither kept nor answered from the cache.
    never_cached: bool,
}

/// Where the host stops in the release of a preview, by what is gone then.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum StopInRelease {
    /// Nothing: its release command ended, and its run's folder still says
    /// how its own command did.
    Command,
    /// Its run's folder, and its checkout stands.
    Run,
    /// Its checkout too, and its record stands.
    Checkout,
    /// Its record too, before anything else is done.
    Record,
}

#[derive(Clone, Debug)]
struct RunState {
    request: RunRequest,
    /// The host that started it, whose count it is in.
    host: String,
    /// The clone whose files it is in.
    clone: std::path::PathBuf,
    /// The system its host ran as it started, where Nix manages the host.
    nix_system: Option<String>,
    complete: bool,
    lost: bool,
    /// Lost with the host process that ran it.
    host_ended: bool,
    /// Its folder removed: nothing it printed is left to read.
    gone: bool,
    killed: bool,
    report: Option<RunReport>,
    /// Its own start, by the world's clock.
    started: String,
    /// The cores and memory its part held, which it holds while it goes.
    cost: Cost,
}

impl Inner {
    /// Keeps the record `p` of a preview that is let go, where it says why.
    fn keep_ended(&mut self, p: PreviewPlace) {
        if let (Some(id), Some(_)) = (p.id.clone(), &p.end) {
            self.ended_previews.insert(id, p);
        }
    }
}

impl RunState {
    fn live(&self) -> bool {
        !self.killed && !self.lost && self.report.is_none()
    }

    /// A submission's run, as the host counts it: neither a session's nor
    /// a preview's, whose runs `sluice exec` and `sluice preview` record
    /// beside the session runs.
    fn queue(&self) -> bool {
        let place = &self.request.place.name;
        !place.starts_with("session/") && !place.starts_with("preview/")
    }
}

#[derive(Default)]
struct Line {
    version: u64,
    files: BTreeMap<String, Vec<u8>>,
}

/// The name a host's own store goes by among the fakes'; the drive's goes
/// by the remote's name.
fn own_home(host: &str) -> String {
    format!("here@{host}")
}

/// The floor of a repository's fetcher: a fetch within it of the host's
/// last call joins that call, and makes none
/// (`a-host-fetches-only-for-an-act-even-under-load@c0d95988d7a2`).
pub const FLOOR: Span = Span::seconds(10);

/// The way a test puts each call the fakes make to the remote: given the
/// call, it makes it, or answers it as the host's fetcher would without
/// making it, and gives its answer. A test sets one to put the real
/// fetcher, its floor and its waits, between the fakes and the rounds
/// that ask them, so the fakes count the calls a host makes and not its
/// asks.
pub type Through = Arc<dyn Fn(&mut dyn FnMut() -> Result<()>) -> Result<()> + Send + Sync>;

#[derive(Default)]
struct Inner {
    /// The way each call to the remote is made, where a test sets one
    /// ([`World::fetch_through`]).
    through: Option<Through>,
    // the repository
    commits: BTreeMap<Rev, Commit>,
    refs: BTreeMap<String, Rev>,
    /// How this host's file system joins branch names, and the branches whose
    /// refs are packed, so that each reads by its own name alone.
    spelling: sluice_seams::Spelling,
    packed: BTreeSet<String>,
    /// The repository's tags, on its remote where it has one.
    tags: BTreeMap<String, Rev>,
    /// The tags every host's own refs hold.
    host_tags: BTreeMap<String, Rev>,
    /// How many times the runner was asked which tasks a check has.
    tasks_asked: usize,
    /// Whether no read of the clock moves it on.
    clock_stopped: bool,
    /// How many times a history was asked whether it holds a commit.
    history_reads: usize,
    /// Each check whose tasks the runner cannot name, with why.
    tasks_unread: BTreeMap<String, String>,
    /// The hosts where a combination's run was last refused room.
    queue_waits: BTreeSet<String>,
    /// Why no revision that checks are asked for at can be published.
    asked_unpublished: Option<String>,
    /// The repository's HEAD: the first branch made, as `git init` names it.
    head: Option<String>,
    moves: Vec<MoveRecord>,
    /// Each branch kept on a remote, and the value every host's copy of it
    /// starts at. A branch absent here is kept in the host's own refs,
    /// which are the branch.
    remote: BTreeMap<String, Option<Rev>>,
    /// Each host's copy of a branch kept on a remote, by host and branch,
    /// once it differs from where it started: its value, `None` when the
    /// host has none.
    copies: BTreeMap<(String, String), Option<Rev>>,
    /// The next levellings fail with this error, as many as the count.
    level_fails: Option<(usize, String)>,
    /// How many levellings set a copy.
    levels: usize,
    /// How many merges were formed.
    forms: usize,
    /// Revisions whose objects the host lacks, as one another host made
    /// and none fetched here: [`Branch::holds`] reads it.
    lacking: BTreeSet<Rev>,
    /// Each host's revision of a branch kept on a remote as last fetched,
    /// by host and branch, once a read fetched it: until then, the value
    /// its copy starts at.
    fetched: BTreeMap<(String, String), Option<Rev>>,
    /// Who the lead ref of each branch kept on a remote names, there.
    leads: BTreeMap<String, Holder>,
    /// Who each host's copy of a branch's lead ref names, by host and
    /// branch, as last fetched or moved.
    leads_held: BTreeMap<(String, String), Option<Holder>>,
    /// Each push of a branch by its lead, in order.
    pushes: Vec<PushRecord>,
    /// The next such push has no answer that its host reads.
    unread: Option<Unread>,
    /// How the next push of a submitted head that is sent fails.
    head_push_fails: Option<HeadPush>,
    /// Each host that is a pool's machine whose checkout holds nothing of
    /// the remote yet ([`World::holds_nothing_yet`]).
    holding_nothing: BTreeSet<String>,
    /// How many reads and asks fetched a branch kept on a remote, or the
    /// work submitted to it.
    fetches: usize,
    /// How many of those fetches made a call, each ask within [`FLOOR`] of
    /// the host's last call joining it, as a fetcher joins them.
    calls: usize,
    /// When each host's last call to the remote began, on the world's
    /// clock.
    asked_at: BTreeMap<String, DateTime<Utc>>,
    /// How many times a branch's revision was read, fetched or as held.
    revision_reads: usize,
    /// How many times each file of a revision was read, by path.
    file_reads: BTreeMap<String, usize>,
    /// The words the remote refuses each host's reads of a branch with, by
    /// host and branch.
    refused_branch: BTreeMap<(String, String), String>,
    /// The words the remote refuses each host's fetches of a branch and its
    /// records with, by host and branch, its pushes taken.
    refused_fetch: BTreeMap<(String, String), String>,
    /// The words the remote refuses each host's reads of a branch's records
    /// with, by host and branch: a read answers what is held, stale, and a
    /// write fails.
    refused_state: BTreeMap<(String, String), String>,
    /// The words each branch's records fail to be read with, by branch: no
    /// answer at all, as when git cannot read them on a loaded host.
    failed_state: BTreeMap<String, String>,
    /// The words the list of the repository's records fails with: no
    /// answer at all, as when git cannot read them on a loaded host.
    failed_list: Option<String>,
    /// The repository's git directory is gone from the host.
    repository_gone: bool,
    /// Each remote's tracking branch the host holds, by name as
    /// `origin/main`, as last fetched: read only by [`World::holds_path`].
    tracking: BTreeMap<String, Rev>,
    /// The words the list of the repository's refs fails with.
    failed_refs: Option<String>,
    /// Each host's refusal document of a branch, by host and branch.
    refusals: BTreeMap<(String, String), Vec<u8>>,
    /// This host's refusal of each branch's intake.
    intake_refusals: BTreeMap<(String, String), Vec<u8>>,
    /// Each host's refusal of a branch's pools' reads.
    pool_refusals: BTreeMap<(String, String), Vec<u8>>,
    crash: Option<Crash>,
    /// Each branch whose every move the forge refuses, with its words,
    /// until cleared.
    forge_refuses: BTreeMap<String, String>,
    /// The forge refuses each push that changes a workflow, in its words.
    bars_workflows: bool,
    /// What the forge says of the right to change workflows.
    says_workflows: Option<bool>,
    /// Each move the forge refused, by branch, in order.
    refusals_of_moves: Vec<String>,
    // the check
    tasks: Vec<TaskDef>,
    /// Tasks every run reports, whatever checks it was given.
    reported_too: BTreeSet<String>,
    fail_rules: Vec<(String, Predicate)>,
    flaky: BTreeMap<String, VecDeque<Outcome>>,
    hang: BTreeSet<String>,
    /// Runs under a limit run past it and are ended naming no test, as a
    /// `[tests] command` run is.
    past_the_limit: bool,
    /// Tasks that print nothing of their own, as a `[tests] command`'s
    /// do: only the run's output names them.
    silent: BTreeSet<String>,
    /// The tasks that declare outputs, whose passes make files.
    makes_files: BTreeSet<String>,
    /// The runners, as a policy names them, that bear out no key of a task.
    refused_under: BTreeSet<(String, String)>,
    /// The words each push fails with, while set.
    push_fails: Option<String>,
    /// Each push that is started does not end, while set.
    push_waits: bool,
    /// Each push of a run's files, in the order they were started.
    run_pushes: Vec<RunPush>,
    /// How each run's end stands, by its run: the push that it started, and
    /// how that ended.
    ending: BTreeMap<String, Ending>,
    /// The signed results of each run that wait for its end, with the results
    /// that the end records once it stands, by the run.
    signed_runs: BTreeMap<String, (Vec<Vec<u8>>, Option<Vec<ResultLine>>)>,
    skip: BTreeSet<String>,
    kept_out: BTreeSet<String>,
    /// Asking the runner which required checks it keeps out of CI fails,
    /// with why.
    kept_out_fails: Option<String>,
    /// Every worktree the runner was asked in, in order.
    asked_kept_out: Vec<PathBuf>,
    /// The tasks a revision's tree does not give, by name, each where its
    /// tree satisfies the rule.
    drops: Vec<(String, Predicate)>,
    /// The words the runner refuses to list a tree's tasks in, each where
    /// the tree satisfies the rule.
    refuses_list: Vec<(String, Predicate)>,
    /// The runner cannot be started to list a tree's tasks, with why.
    list_fails: Option<String>,
    /// What the check seam's reading of a tree's workflows refuses, each
    /// where the file it names holds this text.
    refused_workflows: Vec<(SettingsRefusal, String)>,
    /// Each time the check seam read a tree's workflows, the names of the
    /// pools it was given: the tree's, then the branch's own landed tree's,
    /// that of the revision a submitted head was cut from and the followed
    /// branch's, `None` for one it was not given.
    workflow_asks: Vec<[Option<Vec<String>>; 4]>,
    /// Every tree the runner was asked to list the tasks of, in order: a
    /// revision, or a worktree's path, with what was asked of it.
    asked_lists: Vec<(String, Listing)>,
    /// The revision each worktree a list was asked in stands at.
    worktree_heads: BTreeMap<PathBuf, Rev>,
    /// The runner reads every check as affected, as the command
    /// runner does.
    reads_every: bool,
    /// The suite's one command, as the command runner's: every run is of
    /// this task alone, whatever checks it was given.
    one_command: Option<String>,
    /// Asking the runner's affected reading fails, with why.
    reads_fail: Option<String>,
    /// The one revision from which the affected reading still answers, where
    /// it answers of no change from another.
    reads_only_from: Option<Rev>,
    /// Why the branch seam cannot say where two revisions part.
    merge_base_fails: Option<String>,
    /// The head that no merge can be made of, and why: onto any revision, or
    /// onto the one named.
    form_fails: Option<(Option<Rev>, Rev, String)>,
    /// Why no push of an outcome to a session goes through.
    carrier_fails: Option<String>,
    /// Every change the runner's affected reading was asked of.
    read_pairs: Vec<(Rev, Rev)>,
    /// Every working copy the check seam was asked to equip, in order.
    equips: Vec<Equip>,
    /// The steps an equip answers.
    equip_steps: Vec<EquipStep>,
    /// Every head pushed to the remote, in order.
    published: Vec<Rev>,
    /// The submitted heads on the remote.
    remote_heads: BTreeSet<Rev>,
    /// How many heads were pushed to the remote, and how many removed.
    head_pushes: usize,
    head_removals: usize,
    /// The combinations on the remote, by branch and id, each at its
    /// revision.
    candidates: BTreeMap<(String, String), Rev>,
    /// How many combinations were pushed to the remote, and how many
    /// removed.
    combination_pushes: usize,
    combination_removals: usize,
    /// Each commit made with [`World::work`] and each combination formed
    /// is held by the host that made it alone, as each host's own clone
    /// holds it ([`World::hosts_apart`]).
    apart: bool,
    /// The revisions only some hosts hold, each by the hosts that hold it:
    /// the host that made it while hosts were apart, and each host that
    /// fetched it from the remote since.
    held_by: BTreeMap<Rev, BTreeSet<String>>,
    /// Every fetch of one candidate by its own ref, by the host that
    /// fetched it, its branch and its id, in order.
    candidate_fetches: Vec<(String, String, String)>,
    took: BTreeMap<String, (u64, u32)>,
    /// What each task's processes measure each time it runs.
    measured: BTreeMap<String, CheckFigures>,
    /// Tasks the runner answers from an earlier run, whatever the request asks.
    replays: BTreeSet<String>,
    /// Checks a run leaves not run, with why.
    cannot_run: BTreeMap<String, String>,
    /// The tasks each task depends on, which a run runs first.
    depends: BTreeMap<String, Vec<String>>,
    /// What each host lacks of what a run asks of it, by host, as the
    /// check seam's look at the host says it.
    unmet: BTreeMap<String, String>,
    /// Why each host cannot keep its credentials from a run, by host, as the
    /// check seam's look says it.
    unheld: BTreeMap<String, String>,
    /// Every look at what a host lacks, by the host that looked, in order.
    looks: Vec<String>,
    /// The system each host runs, by host, as the link Nix keeps for the
    /// active system names it; a host with none is one Nix doesn't manage.
    nix_systems: BTreeMap<String, String>,
    /// Every ask whether a host's system was switched during a run, by the
    /// host that asked, in order.
    system_looks: Vec<String>,
    /// The grant each host's executor records with its runs, by host; a
    /// host with none records none.
    grants: BTreeMap<String, String>,
    /// What each host's executor reports refusing a finished run, by host,
    /// in the profile's words.
    refuses: BTreeMap<String, String>,
    /// Why each host's executor cannot read its report of what it refused
    /// a run, by host.
    refusals_unread: BTreeMap<String, String>,
    /// Every ask of what a host's executor refused a run, by the host that
    /// asked, in order.
    refusal_looks: Vec<String>,
    /// Each start's place, with the places live as it started, in order.
    live_at_start: Vec<(String, Vec<String>)>,
    /// Why each host's executor cannot hold a run's memory limit, by host,
    /// as the check seam's look says it.
    memory_unmet: BTreeMap<String, String>,
    /// The hosts whose executor holds a run's memory limit, which the
    /// fake's open executor does not.
    holds_memory: BTreeSet<String>,
    cache: BTreeMap<(String, String), String>,
    runs: Vec<RunState>,
    /// What each run says of its tasks while it goes, by run.
    run_tasks: BTreeMap<usize, Vec<TaskProgress>>,
    /// When the runner starts and ends each run of a task, by its name.
    times: BTreeMap<String, (String, String)>,
    /// Asking after a run's tasks fails from now.
    tasks_fail: bool,
    hold: bool,
    crash_start: bool,
    /// Starts from now fail after the host's count admits them, as a
    /// toolchain that fails to enter does, with these words.
    start_fails: Option<String>,
    /// Checkouts from now cannot be made, with these words.
    checkout_fails: Option<String>,
    /// How many starts from now the forge a pool starts runs on answers
    /// 5xx.
    unanswered_starts: usize,
    /// The next start finds the host at its bound.
    refuse_start: bool,
    /// How many times the records were read afresh.
    state_reads: Cell<usize>,
    /// The next hold finds the host at its bound, as when another
    /// repository's run took the last one.
    refuse_hold: bool,
    /// Every part held, by kind, in order.
    holds: Vec<RunKind>,
    /// The cost each part held, in the same order.
    hold_costs: Vec<Cost>,
    /// Each ask for a combination's room, held or refused, in order: its
    /// branch, and what it said of going last.
    combination_asks: Vec<(String, Option<GoesLast>)>,
    /// Whether each release of a place and each outcome pushed asks, as an
    /// agent's `sluice exec` asks meanwhile, for a session's room.
    probe_holds: bool,
    /// What each such ask was answered: whether the room was there.
    probed: Vec<bool>,
    host_limit: Option<usize>,
    /// The host's allocation and its `[runs] max`, where a test gives them;
    /// otherwise `host_limit` runs of four cores each, or no bound at all.
    allocation: Option<(Cost, usize)>,
    /// The hosts with no room for a run of their own, whatever the limit.
    full: BTreeSet<String>,
    /// The hosts that are drained: each starts no run.
    drained: BTreeSet<String>,
    /// Other repositories' runs going on each host, by host.
    other_runs: BTreeMap<String, usize>,
    /// Parts of each host's bound held and not yet started, by host and kind.
    parts: BTreeMap<(String, RunKind), usize>,
    /// What the parts of each host held and not yet started hold, by host.
    part_costs: BTreeMap<String, Cost>,
    /// The system the host's executor is, as `(os, arch)`.
    platform: (String, String),
    /// Tasks whose reported keys the candidate's tree does not bear out.
    forged: BTreeSet<String>,
    /// Tasks whose keys name a file, by task: refused, naming the file,
    /// in a run whose tree does not hold it (the decision
    /// `a-key-the-tree-does-not-bear-out-holds-the-branch`).
    lacks: BTreeMap<String, String>,
    /// Where the run's record of a pass is looked for and not found:
    /// while set, every ran pass is unkept.
    no_proof: Option<String>,
    /// Replayed tasks whose proof lacks a record, by task: the task whose
    /// record is gone, itself or one it depends on.
    records_gone: BTreeMap<String, String>,
    /// Tasks whose ran results the records take and never answer.
    results_unread: BTreeSet<String>,
    /// What each host last saw of each branch, by host and branch.
    seen: BTreeMap<(String, String), (u64, String)>,
    /// The host that made each candidate's place.
    place_host: BTreeMap<String, String>,
    /// The clone of the repository that this computer works in now, and that
    /// each place was made in, by its folder ([`World::be_clone`]).
    clone: std::path::PathBuf,
    place_clone: BTreeMap<String, std::path::PathBuf>,
    /// Each host's last sign of life: a count of its beats, and the beat.
    beats: BTreeMap<String, (u64, Alive)>,
    /// Each host's view of every other host's beats.
    seen_beats: BTreeMap<(String, String), (String, String)>,
    /// When each host last pushed each branch's held landing, by host and
    /// branch.
    held_pushed: BTreeMap<(String, String), String>,
    /// Each host's waits before a pool, by host and branch.
    pool_waits: BTreeMap<(String, String), BTreeMap<String, String>>,
    /// Every run started on a pool, in order.
    launches: Vec<sluice_seams::Launch>,
    /// How the next start on a pool fails: `true` as a dispatch whose
    /// answer was not read, `false` as one the forge refused.
    launch_fails: Option<bool>,
    /// The pool jobs that ended, by claim.
    jobs_ended: BTreeSet<String>,
    /// Where set, every read of a pool's job fails with these words, as a
    /// pool refusing it.
    jobs_refused: Option<String>,
    /// Why this host can ask no pool, where it cannot.
    pools_unasked: Option<String>,
    /// Why this host can ask one pool nothing, by the pool's name.
    pool_unasked: BTreeMap<String, String>,
    /// Each pool job's state as a test moved it, by its claim.
    jobs: BTreeMap<String, sluice_seams::Job>,
    /// Every branch a pool was woken for, in order.
    wakes: Vec<String>,
    woken_kinds: Vec<String>,
    /// The signer the host's results are recorded as signed by.
    signer: Option<String>,
    /// The signers that hosts say on their connections, where another than
    /// [`Inner::signer`].
    said_signers: BTreeMap<String, String>,
    /// The hosts that have no connection to the cloud.
    cloud_away: BTreeSet<String>,
    /// The task whose result is too large to be signed.
    too_large: Option<String>,
    /// The hosts whose signing key no branch's policy lists for the signer
    /// they sign as: what they sign verifies for no gate.
    unlisted: BTreeSet<String>,
    /// This computer holds another clone of the repository.
    another_clone: bool,
    /// What the remote said to each push, with the host that made it.
    remote_said: Vec<(String, RemoteSaid)>,
    /// What the remote refused to each host.
    barred: BTreeMap<String, Barred>,
    /// When each host that can not push to the remote first said so.
    unpushable: BTreeMap<String, DateTime<Utc>>,
    /// The hosts whose move of a lead ref the remote refuses.
    lead_refused: BTreeSet<String>,
    /// The host whose process stopped, until another process of it reads what
    /// it holds.
    stopped: Option<String>,
    /// The hosts that only a list of who is connected asked for anew shows.
    back: BTreeSet<String>,
    /// Session runs on the host, by worktree: whether each still runs, and
    /// what its `sluice exec` kept of it.
    sessions: BTreeMap<String, (bool, HostRun)>,
    /// The cost a session run holds, by its worktree, where a test gave
    /// one; the even share otherwise.
    session_costs: BTreeMap<String, Cost>,
    observed: Vec<(String, String, Outcome)>,
    host: String,
    // the place
    places: BTreeMap<String, Rev>,
    made: Vec<String>,
    released: Vec<String>,
    /// Session places adopted and not yet released.
    adopted: Vec<String>,
    /// The branch each session place was adopted for.
    adopted_for: BTreeMap<String, String>,
    /// When each session place's last run started.
    adopted_at: BTreeMap<String, String>,
    /// How each session place's last run ended.
    last_results: BTreeMap<String, LastResult>,
    /// The early check's last finding of each session place.
    base_checks: BTreeMap<String, BaseCheck>,
    /// How long the results log was when each session place's last result
    /// was kept.
    results_when_ran: BTreeMap<String, usize>,
    /// Keeping a session run's result fails.
    keeping_fails: bool,
    /// Each session place released, and the `[tests] release` it was
    /// released with, or `None` for its last run's.
    session_releases: Vec<(String, Option<String>)>,
    /// The next release of a candidate's place fails, its place kept.
    fail_release: bool,
    /// Previews made and not yet released, by name.
    previews: BTreeMap<String, PreviewPlace>,
    /// The record of each preview that ended with its end noted, by its id.
    ended_previews: BTreeMap<String, PreviewPlace>,
    /// What each preview's command prints; its place's own words where none.
    preview_prints: Option<String>,
    /// The previews whose checkout can't be removed.
    locked_checkouts: BTreeSet<String>,
    /// What the release command of a preview does first.
    in_release: Option<Arc<dyn Fn() + Send + Sync>>,
    /// Where the host stops in the next release of a preview.
    stop_in_release: Option<StopInRelease>,
    /// How many previews' ids were made: each id is the next number, so a
    /// test can name it.
    preview_ids: u64,
    /// Each preview released, and whether it was kept as failed.
    preview_releases: Vec<(String, bool)>,
    /// Preview commands started from now fail.
    preview_fails: bool,
    /// Every release from now fails, with this.
    release_fails: Option<String>,
    /// How long each release of a candidate's place takes, on the world's
    /// clock.
    release_takes: Span,
    /// The candidates' places where something goes on running, and those of
    /// them that a round asked to end.
    ends_slowly: BTreeSet<String>,
    asked_to_end: BTreeSet<String>,
    /// What each release of a candidate's place does first.
    before_release: Option<Arc<dyn Fn() + Send + Sync>>,
    /// The release of these places fails, each with what it says.
    place_release_fails: BTreeMap<String, String>,
    /// What the release of the next place that is let go says as it fails,
    /// then and each time after.
    next_place_release_fails: Option<String>,
    /// Every release asked of the place seam, by place, in order: what
    /// would run a release command.
    release_attempts: Vec<String>,
    /// Places freed with nothing run.
    freed: Vec<String>,
    /// Each place whose working copy was gone and whose stored release
    /// ran, in order.
    gone_releases: Vec<String>,
    /// Places whose runs stored no release command.
    stored_none: BTreeSet<String>,
    /// Every removal of scratch no record names fails from now, with this.
    unnamed_scratch_fails: Option<String>,
    /// Each removal of scratch no record names asked of the place seam,
    /// with how many places were held then.
    unnamed_scratch_asks: Vec<usize>,
    /// Candidates' places whose checkout was deleted by hand.
    deleted: BTreeSet<String>,
    /// How each session place's release at its asking failed.
    session_release_failed: BTreeMap<String, ReleaseFailure>,
    // the records' kept logs, by where
    logs: BTreeMap<String, String>,
    /// The folder the records seam names each kept log in; `outputs` for
    /// none.
    outputs: Option<String>,
    // the driver
    worktrees: BTreeMap<String, Session>,
    /// The agent the session's harness names for a submit by name,
    /// `SLUICE_AGENT` to the worktrunk driver; `None` names the branch.
    harness_agent: Option<String>,
    /// Worktrees with a branch checked out: the branch and the revision.
    checked_out: BTreeMap<String, (String, Rev)>,
    delivered: Vec<Notification>,
    /// Agents whose sessions take no outcome, and every notification
    /// pushed to them, kept apart from those delivered.
    undelivering: BTreeSet<String>,
    undelivered: Vec<Notification>,
    crash_notify: bool,
    // the records
    /// Each branch's records, by the store that holds them and branch: a
    /// host's own as [`own_home`] names it, the drive's by the remote's name.
    lines: BTreeMap<(String, String), Line>,
    /// The branches whose lock is held, one lock a branch on the
    /// host, whichever store its records are in.
    locks: BTreeSet<String>,
    /// Each branch's candidates' tasks, kept beside its records.
    progress: BTreeMap<String, BTreeMap<String, Vec<TaskProgress>>>,
    /// Each record a pool's sign job added, by its signer and path.
    results: Vec<u8>,
    next_id: u64,
    /// What each host alone keeps of each branch.
    kept_here: BTreeMap<(String, String), KeptHere>,
    /// What is so of each branch on each host alone.
    facts: BTreeMap<(String, String), HostFacts>,
    /// Each event of a host's own store, by the host, as they were written.
    host_events: Vec<(String, HostEvent)>,
    /// How many tries met each open problem of each branch on each host, in
    /// its process's memory.
    facts_tries: BTreeMap<(String, String), BTreeMap<String, u64>>,
    /// Each event that a host's own store did not take, in the memory of the
    /// host's process, by the host and the branch.
    facts_waiting: Vec<((String, String), HostEvent)>,
    /// Why a host's own store takes no event.
    facts_refused: Option<String>,
    /// Each decision of each branch, in the order that they were written.
    events: Vec<Event>,
    /// The number of each submission, by its unique id.
    numbers: BTreeMap<String, u64>,
    /// What each host's process knows of its own lead of a branch.
    own: BTreeMap<(String, String), Own>,
    /// When each host first and last did anything in a store.
    acted: BTreeMap<String, (DateTime<Utc>, DateTime<Utc>)>,
    crash_writes: usize,
    /// The acts that began in this process and that nothing worked at yet.
    acts_begun: BTreeSet<String>,
    interfere: usize,
    /// What another process does before the next commit.
    before_commit: Option<BeforeCommit>,
    /// What happens right before the next read of a branch.
    before_read: Option<BeforeCommit>,
    /// What happens once the next push of a branch is on its way.
    before_move: Option<BeforeCommit>,
    /// The events that the store refuses.
    refused_events: Option<fn(&Event) -> bool>,
    /// No claim written here has its place in the store's order yet.
    claims_wait: bool,
    /// The head that the next submission is written with.
    submits: Option<Rev>,
    // the deliveries of each drive's store
    /// Each drive's store, by the host that keeps it and the drive's id: its
    /// delivery events in the order added. A drive whose store syncs is
    /// kept under no host, one store for every host of the world, and two
    /// worlds may share it, as two hosts attached to one drive.
    stores: BTreeMap<(String, String), FakeStore>,
    /// The drives whose stores sync between the hosts that keep them.
    synced: BTreeSet<String>,
    /// The drives whose store's reads fail from now, each with its words.
    store_read_fails: BTreeMap<String, String>,
    /// What is done before the store takes facts that rest on nothing.
    before_facts: Option<Arc<dyn Fn() + Send + Sync>>,
    /// The words that each read of results fails with, from now.
    results_fail: Option<String>,
    /// The words that the branches' store refuses each fact with, from now.
    refuses_facts: Option<String>,
    /// The drives whose store's adds fail from now, each with its words.
    store_add_fails: BTreeMap<String, String>,
    /// When each host last failed to record a delivery, by the host, the
    /// drive and the delivery's key.
    deliveries_failed: BTreeMap<(String, String, String), String>,
    /// The open submissions of a branch in another store of this computer,
    /// by the branch and the client id of that store.
    open_elsewhere: BTreeMap<(String, String), Vec<u64>>,
    /// Each line said on the host's log, in order.
    said: Vec<String>,
    /// The drives whose deliveries are held, and the wait for a hold to be
    /// let go.
    delivery_holds: Arc<(Mutex<BTreeSet<String>>, Condvar)>,
    // the approvals
    /// The approvals of each artifact in each drive, by `(drive,
    /// artifact)`, in the order approved.
    approvals: BTreeMap<(String, String), Vec<Approval>>,
    /// The words each read of the approvals fails with, while set.
    approvals_unread: Option<String>,
    /// Nothing reads approvals here ([`FakeApprovals::unbound`]).
    approvals_unbound: bool,
    // the list of quarantined tests
    /// The repository's list, a row for each test on it.
    quarantine: Vec<sluice_seams::QuarantineRow>,
    /// Each event added to the list, in order.
    quarantine_added: Vec<sluice_seams::QuarantineEvent>,
    /// The words each read of the list fails with, while set.
    quarantine_unread: Option<String>,
    /// The words each add to the list fails with, while set.
    quarantine_add_fails: Option<String>,
    /// Another host leads the default branch, so this one decides nothing on
    /// the list.
    quarantine_led_elsewhere: bool,
    /// The report each next ran result of a task gives, in order, before
    /// `standing_tests`.
    scripted_tests: BTreeMap<String, VecDeque<sluice_seams::TaskTests>>,
    /// The report every ran result of a task gives, once none is scripted.
    standing_tests: BTreeMap<String, sluice_seams::TaskTests>,
    // the clock
    now: DateTime<Utc>,
}

/// One drive's store of delivery events, in the order added.
type FakeStore = Arc<Mutex<Stored>>;

/// The delivery events of one drive's store.
#[derive(Default)]
struct Stored {
    /// Each event with the host that wrote it, in the store's order.
    events: Vec<(String, StoreEvent)>,
    /// How many of them are settled, while the cloud is away; `None` where
    /// each is.
    settled: Option<usize>,
}

impl Inner {
    /// Where `drive`'s store is kept for the host this world is now: under
    /// no host where it syncs, else under the host's own name.
    fn store_key(&self, drive: &str) -> (String, String) {
        match self.synced.contains(drive) {
            true => (String::new(), drive.into()),
            false => (self.host.clone(), drive.into()),
        }
    }
}

/// Everything a host holds, shared by the five fakes.
#[derive(Clone)]
pub struct World(Arc<Mutex<Inner>>);

impl Default for World {
    fn default() -> Self {
        Self::new()
    }
}

/// A tree held as its files alone, by their paths, that keeps which paths
/// were asked for.
#[derive(Debug, Default)]
pub struct Files {
    files: BTreeMap<String, String>,
    asked: Mutex<BTreeSet<String>>,
}

impl Files {
    /// Each path a file was asked for by, sorted.
    pub fn asked(&self) -> Vec<String> {
        self.asked.locked().iter().cloned().collect()
    }
}

impl<'a> FromIterator<(&'a str, &'a str)> for Files {
    fn from_iter<I: IntoIterator<Item = (&'a str, &'a str)>>(files: I) -> Files {
        Files {
            files: files
                .into_iter()
                .map(|(path, text)| (path.into(), text.into()))
                .collect(),
            asked: Mutex::default(),
        }
    }
}

impl<'a, const N: usize> From<[(&'a str, &'a str); N]> for Files {
    fn from(files: [(&'a str, &'a str); N]) -> Files {
        files.into_iter().collect()
    }
}

impl SettingsTree for Files {
    fn file(&self, path: &str) -> Result<Option<Vec<u8>>> {
        self.asked.locked().insert(path.into());
        Ok(self.files.get(path).map(|t| t.clone().into_bytes()))
    }
}

/// The five fakes, the deliveries of the host's stores, the approvals it
/// reads and a clock, ready to make a [`Sluice`].
pub struct Fakes {
    pub world: World,
    pub checkout: FakeCheckout,
    pub tests: FakeTests,
    pub branch: FakeBranch,
    pub driver: FakeDriver,
    pub state: FakeState,
    pub deliveries: FakeDeliveries,
    pub approvals: FakeApprovals,
    pub quarantine: FakeQuarantine,
    pub clock: FakeClock,
}

impl Default for Fakes {
    fn default() -> Self {
        Self::new()
    }
}

impl Fakes {
    pub fn new() -> Self {
        Fakes::of(World::new())
    }

    /// Fakes over `world`: another process on the same host, seeing what
    /// the first sees.
    pub fn of(world: World) -> Self {
        Fakes {
            checkout: FakeCheckout(world.clone()),
            tests: FakeTests(world.clone()),
            branch: FakeBranch(world.clone()),
            driver: FakeDriver(world.clone()),
            state: FakeState(world.clone()),
            deliveries: FakeDeliveries(world.clone()),
            approvals: FakeApprovals(world.clone()),
            quarantine: FakeQuarantine(world.clone()),
            clock: FakeClock(world.clone()),
            world,
        }
    }

    /// A sluice over these fakes. Making a new one is starting sluice
    /// again: it holds nothing between calls but what the records hold.
    pub fn sluice(&self) -> Sluice<'_> {
        Sluice::new(self.seams(), &self.clock)
    }

    pub fn seams(&self) -> Seams<'_> {
        Seams {
            checkout: &self.checkout,
            tests: &self.tests,
            branch: &self.branch,
            driver: &self.driver,
            state: &self.state,
            deliveries: &self.deliveries,
            approvals: &self.approvals,
            quarantine: &self.quarantine,
        }
    }
}

fn fnv(seed: u64, bytes: &[u8]) -> u64 {
    let mut h = 0xcbf2_9ce4_8422_2325u64 ^ seed;
    for b in bytes {
        h ^= *b as u64;
        h = h.wrapping_mul(0x0100_0000_01b3);
    }
    h
}

fn hex_id(bytes: &[u8]) -> String {
    let s = format!(
        "{:016x}{:016x}{:016x}",
        fnv(1, bytes),
        fnv(2, bytes),
        fnv(3, bytes)
    );
    s[..40].to_string()
}

impl Inner {
    /// The claims of `branch` that this host wrote and that wait for the
    /// store's order.
    fn unplaced(&self, branch: &str) -> Vec<Event> {
        let of = |e: &&Event| match e {
            Event::RunClaimed(e) => e.branch == branch && e.host == self.host,
            _ => false,
        };
        let claims = self.events.iter().filter(of).cloned();
        claims.filter(|_| self.claims_wait).collect()
    }
}

impl World {
    pub fn new() -> Self {
        World(Arc::new(Mutex::new(Inner {
            next_id: 1,
            numbers: BTreeMap::new(),
            own: BTreeMap::new(),
            acted: BTreeMap::new(),
            kept_here: BTreeMap::new(),
            events: Vec::new(),
            host: "this-host".into(),
            platform: ("linux".into(), "x86_64".into()),
            now: Utc.with_ymd_and_hms(2026, 10, 11, 9, 0, 0).unwrap(),
            ..Default::default()
        })))
    }

    // -- the repository ----------------------------------------------------

    fn put_commit(inner: &mut Inner, tree: Tree, parents: Vec<Rev>, message: &str) -> Rev {
        let mut bytes = Vec::new();
        for (p, c) in &tree {
            bytes.extend(p.as_bytes());
            bytes.push(0);
            bytes.extend(c.as_bytes());
            bytes.push(0);
        }
        for p in &parents {
            bytes.extend(p.0.as_bytes());
        }
        bytes.extend(message.as_bytes());
        let id = Rev(hex_id(&bytes));
        let generation = parents
            .iter()
            .map(|p| inner.commits[p].generation + 1)
            .max()
            .unwrap_or(0);
        inner.commits.entry(id.clone()).or_insert(Commit {
            tree,
            parents,
            message: message.into(),
            generation,
        });
        id
    }

    /// A branch holding `files`.
    pub fn init(&self, branch: &str, files: &[(&str, &str)]) -> Rev {
        let mut inner = self.0.locked();
        let tree: Tree = files
            .iter()
            .map(|(p, c)| (p.to_string(), c.to_string()))
            .collect();
        // Every branch goes back to one first commit, which holds nothing.
        let first = Self::put_commit(&mut inner, Tree::default(), vec![], "the first commit");
        let rev = Self::put_commit(&mut inner, tree, vec![first], &format!("init {branch}"));
        inner.refs.insert(branch.into(), rev.clone());
        inner.head.get_or_insert_with(|| branch.into());
        rev
    }

    /// The repository's default branch, its HEAD, and its revision.
    pub fn head(&self) -> Option<(String, Option<Rev>)> {
        let inner = self.0.locked();
        let name = inner.head.clone()?;
        let rev = inner.refs.get(&name).cloned();
        Some((name, rev))
    }

    /// Name `branch` the repository's HEAD.
    pub fn set_head(&self, branch: &str) {
        self.0.locked().head = Some(branch.into());
    }

    /// A session's work: a commit on `on` changing `changes` (`None`
    /// deletes). The first line of its message is empty, so it titles no
    /// submission, which its branch then names.
    pub fn work(&self, on: &Rev, changes: &[(&str, Option<&str>)]) -> Rev {
        self.work_saying(on, changes, &format!("\n\nwork {changes:?}"))
    }

    /// [`World::work`], its commit's message `message`.
    pub fn work_saying(&self, on: &Rev, changes: &[(&str, Option<&str>)], message: &str) -> Rev {
        let mut inner = self.0.locked();
        let mut tree = inner.commits[on].tree.clone();
        for (p, c) in changes {
            match c {
                Some(c) => tree.insert(p.to_string(), c.to_string()),
                None => tree.remove(*p),
            };
        }
        let rev = Self::put_commit(&mut inner, tree, vec![on.clone()], message);
        Self::made_here(&mut inner, &rev);
        rev
    }

    /// A commit of `on`'s files that shares no commit with any other, as a
    /// history made anew has.
    pub fn orphan(&self, on: &Rev, changes: &[(&str, &str)]) -> Rev {
        let mut inner = self.0.locked();
        let mut tree = inner.commits[on].tree.clone();
        let changes = changes.iter().map(|(p, c)| (p.to_string(), c.to_string()));
        tree.extend(changes);
        let rev = Self::put_commit(&mut inner, tree, Vec::new(), "made anew");
        Self::made_here(&mut inner, &rev);
        rev
    }

    /// From now, the file `path` of the commit `rev` reads as `text`: what it
    /// holds means that to a sluice of another version.
    pub fn reads_as(&self, rev: &Rev, path: &str, text: &str) {
        let mut inner = self.0.locked();
        let commit = inner.commits.get_mut(rev).expect("a commit");
        commit.tree.insert(path.into(), text.into());
    }

    /// A merge of `other` into `on` keeping `on`'s files, as `git merge
    /// -s ours` makes it, saying `message`. Returns the merge.
    pub fn merge_ours(&self, on: &Rev, other: &Rev, message: &str) -> Rev {
        let mut inner = self.0.locked();
        let tree = inner.commits[on].tree.clone();
        Self::put_commit(&mut inner, tree, vec![on.clone(), other.clone()], message)
    }

    /// Another queue lands `head` on `branch` by hand: a merge commit of
    /// the two, `head`'s files over the branch's, saying `message`, which
    /// the branch moves to. Returns the merge.
    pub fn merge_onto(&self, branch: &str, head: &Rev, message: &str) -> Rev {
        let mut inner = self.0.locked();
        let tip = inner.refs[branch].clone();
        let mut tree = inner.commits[&tip].tree.clone();
        tree.extend(inner.commits[head].tree.clone());
        let rev = Self::put_commit(&mut inner, tree, vec![tip, head.clone()], message);
        inner.refs.insert(branch.into(), rev.clone());
        rev
    }

    /// Someone moves the branch by hand with a commit of their own.
    /// The branch is deleted, as by hand.
    pub fn delete_branch(&self, branch: &str) {
        self.0.locked().refs.remove(branch);
    }

    pub fn hand_commit(&self, branch: &str, changes: &[(&str, Option<&str>)]) -> Rev {
        let tip = self.tip(branch);
        let rev = self.work(&tip, changes);
        self.0.locked().refs.insert(branch.into(), rev.clone());
        rev
    }

    /// The world's time, read without moving it.
    pub fn now(&self) -> DateTime<Utc> {
        self.0.locked().now
    }

    /// The branches the repository holds, by name.
    pub fn branches(&self) -> Vec<String> {
        self.0.locked().refs.keys().cloned().collect()
    }

    pub fn tip(&self, branch: &str) -> Rev {
        self.0.locked().refs[branch].clone()
    }

    pub fn tree(&self, rev: &Rev) -> Tree {
        self.0.locked().commits[rev].tree.clone()
    }

    pub fn parents(&self, rev: &Rev) -> Vec<Rev> {
        self.0.locked().commits[rev].parents.clone()
    }

    pub fn message(&self, rev: &Rev) -> String {
        self.0.locked().commits[rev].message.clone()
    }

    /// The first-parent history of a branch, newest first.
    pub fn first_parents(&self, branch: &str) -> Vec<Rev> {
        let inner = self.0.locked();
        let mut out = Vec::new();
        let mut at = inner.refs.get(branch).cloned();
        while let Some(r) = at {
            at = inner.commits[&r].parents.first().cloned();
            out.push(r);
        }
        out
    }

    pub fn is_ancestor(&self, ancestor: &Rev, of: &Rev) -> bool {
        Self::ancestors(&self.0.locked(), of).contains(ancestor)
    }

    fn ancestors(inner: &Inner, rev: &Rev) -> BTreeSet<Rev> {
        let mut seen = BTreeSet::new();
        let mut todo = vec![rev.clone()];
        while let Some(r) = todo.pop() {
            if seen.insert(r.clone()) {
                todo.extend(inner.commits[&r].parents.iter().cloned());
            }
        }
        seen
    }

    fn merge_base(inner: &Inner, a: &Rev, b: &Rev) -> Option<Rev> {
        let ours = Self::ancestors(inner, a);
        Self::ancestors(inner, b)
            .into_iter()
            .filter(|r| ours.contains(r))
            .max_by_key(|r| (inner.commits[r].generation, r.clone()))
    }

    /// Every best common ancestor of `a` and `b`: each commit both hold
    /// that no other commit both hold descends from.
    fn merge_bases(inner: &Inner, a: &Rev, b: &Rev) -> Vec<Rev> {
        let ours = Self::ancestors(inner, a);
        let common: Vec<Rev> = Self::ancestors(inner, b)
            .into_iter()
            .filter(|r| ours.contains(r))
            .collect();
        let under: BTreeSet<Rev> = common
            .iter()
            .flat_map(|r| inner.commits[r].parents.iter())
            .flat_map(|p| Self::ancestors(inner, p))
            .collect();
        common.into_iter().filter(|r| !under.contains(r)).collect()
    }

    /// The tree `a` and `b` are merged on: their merge base's, or, where
    /// they have several, those merged with each other, as git's own
    /// recursive merge does, a path they contest there left as neither has
    /// it.
    fn base_tree(inner: &Inner, a: &Rev, b: &Rev) -> Tree {
        let bases = Self::merge_bases(inner, a, b);
        let Some((first, rest)) = bases.split_first() else {
            return Tree::default();
        };
        rest.iter()
            .fold(inner.commits[first].tree.clone(), |tree, next| {
                let on = Self::base_tree(inner, first, next);
                let (mut merged, contested) = Self::merge_on(&on, &tree, &inner.commits[next].tree);
                for path in contested {
                    merged.insert(path.clone(), format!("<<<<<<< {path}"));
                }
                merged
            })
    }

    /// `head`'s tree merged onto `onto`'s, a three-way merge per path on
    /// their [`World::base_tree`]; the paths in conflict where they do not
    /// merge.
    fn merge_trees(
        inner: &Inner,
        onto: &Rev,
        head: &Rev,
    ) -> std::result::Result<Tree, Vec<String>> {
        let base = World::base_tree(inner, onto, head);
        let (tree, conflicts) =
            World::merge_on(&base, &inner.commits[onto].tree, &inner.commits[head].tree);
        match conflicts.is_empty() {
            true => Ok(tree),
            false => Err(conflicts),
        }
    }

    /// `theirs` merged onto `ours` path by path, from `base`: the tree, and
    /// the paths in conflict, which it holds as `ours` does.
    fn merge_on(base: &Tree, ours: &Tree, theirs: &Tree) -> (Tree, Vec<String>) {
        let mut tree = ours.clone();
        let mut conflicts = Vec::new();
        let paths: BTreeSet<&String> = base.keys().chain(theirs.keys()).collect();
        for p in paths {
            if base.get(p) == theirs.get(p) {
                continue;
            }
            if ours.get(p) == base.get(p) || ours.get(p) == theirs.get(p) {
                match theirs.get(p) {
                    Some(c) => tree.insert(p.clone(), c.clone()),
                    None => tree.remove(p),
                };
            } else {
                conflicts.push(p.clone());
            }
        }
        (tree, conflicts)
    }

    pub fn moves(&self) -> Vec<MoveRecord> {
        self.0.locked().moves.clone()
    }

    /// How many merges have been formed, conflicts included.
    pub fn forms(&self) -> usize {
        self.0.locked().forms
    }

    /// How many reads and asks fetched a branch kept on a remote, or the
    /// work submitted to it.
    pub fn fetches(&self) -> usize {
        self.0.locked().fetches
    }

    /// How many calls to the remote the fetches made, where each one
    /// within [`FLOOR`] of its host's last call joins it, as a repository's
    /// one fetcher makes them, refused or answered.
    pub fn calls(&self) -> usize {
        self.0.locked().calls
    }

    /// How many times a branch's records were read afresh, as a round
    /// reads them, rather than as the host holds them.
    pub fn state_reads(&self) -> usize {
        self.0.locked().state_reads.get()
    }

    /// How many times a branch's revision was read, fetched or as held.
    pub fn revision_reads(&self) -> usize {
        self.0.locked().revision_reads
    }

    /// How many times a file of a revision was read, a policy among them.
    pub fn file_reads(&self) -> usize {
        self.0.locked().file_reads.values().sum()
    }

    /// How many times the file `path` of a revision was read.
    pub fn reads_of(&self, path: &str) -> usize {
        self.0.locked().file_reads.get(path).copied().unwrap_or(0)
    }

    /// `branch` at `at`, as a bolt's is kept, with no place of it.
    pub fn set_branch(&self, branch: &str, at: &Rev) {
        self.0.locked().refs.insert(branch.into(), at.clone());
    }

    /// This host's file system joins branch names as `spelling` does.
    pub fn joins(&self, spelling: sluice_seams::Spelling) {
        self.0.locked().spelling = spelling;
    }

    /// `branch`'s ref is packed on this host: another spelling of its name
    /// reads nothing.
    pub fn pack(&self, branch: &str) {
        self.0.locked().packed.insert(branch.into());
    }

    /// The branch that a read of `branch` finds: the one whose loose ref the
    /// file system joins with it, where none has the name itself.
    fn read_as(inner: &Inner, branch: &str) -> String {
        let joined = |b: &&String| !inner.packed.contains(*b) && inner.spelling.same(b, branch);
        match inner.refs.contains_key(branch) {
            true => branch.to_string(),
            false => inner
                .refs
                .keys()
                .find(joined)
                .map_or_else(|| branch.to_string(), Clone::clone),
        }
    }

    /// `branch` is kept on a remote, `refs` holding the remote's revision;
    /// every host's copy of it starts at that revision.
    /// Each call to the remote from now on made through `through`: an ask
    /// of a branch kept on a remote, its fetch, and the fetch of the work
    /// submitted to it. Each call so made is one fetch that brings every
    /// branch kept on the remote and every candidate it holds, as one call
    /// of a remote brings them, refused as the asking branch's reads are.
    pub fn fetch_through(&self, through: Through) {
        self.0.locked().through = Some(through);
    }

    /// The way a call to the remote is made for `branch`, where a test set
    /// one and `branch` is kept on a remote.
    fn through_for(&self, branch: &str) -> Option<Through> {
        let inner = self.0.locked();
        inner
            .through
            .clone()
            .filter(|_| inner.remote.contains_key(branch))
    }

    /// One call of the remote, as [`World::fetch_through`] makes it: a
    /// fetch and a call, which the fetcher put there, refused as
    /// [`FakeBranch::ask`] is.
    fn call_remote(&self, branch: &str) -> Result<()> {
        let mut inner = self.0.locked();
        inner.fetches += 1;
        inner.calls += 1;
        let (host, now) = (inner.host.clone(), inner.now);
        inner.asked_at.insert(host, now);
        if let Some(refused) = World::ask_refused(&inner, branch) {
            return Err(refused);
        }
        let on: Vec<String> = inner.remote.keys().cloned().collect();
        for b in on {
            World::bring(&mut inner, &b);
        }
        let candidates: Vec<Rev> = inner.candidates.values().cloned().collect();
        for rev in candidates {
            inner.lacking.remove(&rev);
            World::fetched_here(&mut inner, &rev);
        }
        for head in inner.remote_heads.clone() {
            World::fetched_here(&mut inner, &head);
        }
        Ok(())
    }

    /// This host's copies of a branch kept on a remote and of its lead ref,
    /// as the remote holds both now.
    fn bring(inner: &mut Inner, branch: &str) {
        let key = (inner.host.clone(), branch.to_string());
        let (at, lead) = (inner.refs.get(branch), inner.leads.get(branch));
        let (at, lead) = (at.cloned(), lead.cloned());
        World::came_here(inner, at.as_ref());
        inner.fetched.insert(key.clone(), at);
        inner.leads_held.insert(key, lead);
    }

    /// Who the branch's lead ref names on its remote now, whatever any host
    /// holds of it.
    pub fn lead_ref(&self, branch: &str) -> Option<Holder> {
        self.0.locked().leads.get(branch).cloned()
    }

    /// This computer keeps another store too, whose copy has the client id
    /// `client`, with `open` submissions of `branch` in it.
    pub fn keeps_store(&self, branch: &str, client: &str, open: &[u64]) {
        let of = (branch.into(), client.into());
        self.0.locked().open_elsewhere.insert(of, open.to_vec());
    }

    /// The branch's lead ref names `holder` from now, or is gone with
    /// `None`, written there by none of the world's hosts.
    pub fn set_lead_ref(&self, branch: &str, holder: Option<Holder>) {
        let mut inner = self.0.locked();
        match holder {
            Some(holder) => inner.leads.insert(branch.into(), holder),
            None => inner.leads.remove(branch),
        };
    }

    /// Each push that moved, or would have moved, a branch kept on a remote
    /// with its lead ref, in the order sent.
    pub fn pushes(&self) -> Vec<PushRecord> {
        self.0.locked().pushes.clone()
    }

    /// The next push of a branch by its lead has no answer that its host
    /// reads, and what became of it is `unread`.
    pub fn next_push_unread(&self, unread: Unread) {
        self.0.locked().unread = Some(unread);
    }

    /// The next push of a submitted head that is sent fails as `how` says.
    pub fn next_head_push(&self, how: HeadPush) {
        self.0.locked().head_push_fails = Some(how);
    }

    pub fn on_remote(&self, branch: &str) {
        let mut inner = self.0.locked();
        let at = inner.refs.get(branch).cloned();
        inner.remote.insert(branch.into(), at);
        // What was recorded before of a branch that the test always meant to
        // be on a remote is in the drive's store.
        let own = (own_home(&inner.host), branch.to_string());
        if let Some(records) = inner.lines.remove(&own) {
            let shared = ("origin".to_string(), branch.to_string());
            inner.lines.entry(shared).or_insert(records);
        }
    }

    /// From now, `host` is a pool's machine in the checkout it just made,
    /// as a GitHub runner's of one revision: it reads none of the records a remote keeps, and,
    /// holding no revision of a branch to read the branch's remote from,
    /// no ask of one branch or of its work brings them. Its ask of every
    /// remote ([`Branch::ask_every_remote`]) brings them, and it reads
    /// them from then on.
    pub fn holds_nothing_yet(&self, host: &str) {
        self.0.locked().holding_nothing.insert(host.into());
    }

    /// Whether `branch` is kept on a remote.
    pub fn is_on_remote(&self, branch: &str) -> bool {
        self.0.locked().remote.contains_key(branch)
    }

    /// This host's copy of `branch`, set by hand.
    pub fn set_copy(&self, branch: &str, at: Option<&Rev>) {
        let mut inner = self.0.locked();
        assert!(
            inner.remote.contains_key(branch),
            "{branch} is on no remote"
        );
        let key = (inner.host.clone(), branch.to_string());
        inner.copies.insert(key, at.cloned());
    }

    /// This host's copy of `branch`, `None` when it has none.
    pub fn copy_of(&self, branch: &str) -> Option<Rev> {
        World::copy_here(&self.0.locked(), branch).flatten()
    }

    /// This host's copy of `branch`: `None` for a branch on no remote.
    fn copy_here(inner: &Inner, branch: &str) -> Option<Option<Rev>> {
        let start = inner.remote.get(branch)?;
        let key = (inner.host.clone(), branch.to_string());
        Some(inner.copies.get(&key).unwrap_or(start).clone())
    }

    /// The next `n` levellings of any copy fail with `why`, as on git's lock.
    pub fn fail_levels(&self, n: usize, why: &str) {
        self.0.locked().level_fails = Some((n, why.into()));
    }

    /// How many levellings set a copy.
    pub fn levels(&self) -> usize {
        self.0.locked().levels
    }

    /// From now the forge refuses each move of `branch` with `words`, or,
    /// with `None`, takes them again.
    pub fn forge_refuses(&self, branch: &str, words: Option<&str>) {
        let mut inner = self.0.locked();
        match words {
            Some(w) => inner.forge_refuses.insert(branch.into(), w.into()),
            None => inner.forge_refuses.remove(branch),
        };
    }

    /// The forge refuses each push that changes a workflow from now, with
    /// GitHub's words. `says` is what it says beforehand of the right to.
    pub fn bars_workflows(&self, says: Option<bool>) {
        let mut inner = self.0.locked();
        (inner.bars_workflows, inner.says_workflows) = (true, says);
    }

    /// GitHub's refusal of a push that takes a branch at `from` to `to`, where
    /// it changes a workflow and the forge bars that.
    fn workflow_barred(inner: &Inner, from: &Rev, to: &Rev) -> Option<String> {
        let changed = World::changed_in(inner, from, to, sluice_seams::WORKFLOWS);
        let file = changed.first().filter(|_| inner.bars_workflows)?;
        Some(format!(
            "! [remote rejected] refusing to allow a GitHub App to create or update workflow \
             `{file}` without `workflows` permission"
        ))
    }

    /// The files under `folder` that differ between two trees.
    fn changed_in(inner: &Inner, from: &Rev, to: &Rev, folder: &str) -> Vec<String> {
        let (old, new) = (&inner.commits[from].tree, &inner.commits[to].tree);
        let paths: BTreeSet<&String> = old.keys().chain(new.keys()).collect();
        let under = |path: &&String| path.starts_with(&format!("{folder}/"));
        let differs = |path: &&String| old.get(*path) != new.get(*path);
        let changed = paths.into_iter().filter(under).filter(differs);
        changed.cloned().collect()
    }

    /// Each move the forge refused, by branch, in order.
    pub fn refused_moves(&self) -> Vec<String> {
        self.0.locked().refusals_of_moves.clone()
    }

    pub fn crash(&self, crash: Crash) {
        self.0.locked().crash = Some(crash);
    }

    // -- the check ---------------------------------------------------------

    /// A check reading the paths under `prefix`, tagged `gate`.
    pub fn task(&self, name: &str, prefix: &str) {
        self.0.locked().tasks.push(TaskDef {
            name: name.into(),
            prefix: prefix.into(),
            tags: BTreeSet::from(["gate".to_string()]),
            never_cached: false,
        });
    }

    /// The tag `name` made, or moved, at `at`, on the remote and in every
    /// host's own refs.
    pub fn tag(&self, name: &str, at: &Rev) {
        self.tag_on_remote(name, at);
        self.0.locked().host_tags.insert(name.into(), at.clone());
    }

    /// The tag `name` made, or moved, at `at` on the remote alone, the
    /// hosts' own refs left as they are.
    pub fn tag_on_remote(&self, name: &str, at: &Rev) {
        self.0.locked().tags.insert(name.into(), at.clone());
    }

    /// How many times the runner was asked which tasks a check has.
    pub fn tasks_asked(&self) -> usize {
        self.0.locked().tasks_asked
    }

    /// How many times a history was asked whether it holds a commit.
    pub fn history_reads(&self) -> usize {
        self.0.locked().history_reads
    }

    /// From now, the runner cannot say which tasks the check `name` has, in
    /// the words `why`; with `None` it can again.
    pub fn tasks_unread(&self, name: &str, why: Option<&str>) {
        let mut inner = self.0.locked();
        match why {
            Some(why) => inner.tasks_unread.insert(name.into(), why.into()),
            None => inner.tasks_unread.remove(name),
        };
    }

    /// A check reading the paths under `prefix`, tagged `tag` alone, so
    /// only a gate requiring `#<tag>` runs it.
    pub fn tagged_task(&self, name: &str, prefix: &str, tag: &str) {
        self.0.locked().tasks.push(TaskDef {
            name: name.into(),
            prefix: prefix.into(),
            tags: BTreeSet::from([tag.to_string()]),
            never_cached: false,
        });
    }

    /// A task reading the paths under `prefix` that no tag carries, so no
    /// gate's tag holds it: a task a check depends on, as an install is.
    pub fn untagged_task(&self, name: &str, prefix: &str) {
        self.0.locked().tasks.push(TaskDef {
            name: name.into(),
            prefix: prefix.into(),
            tags: BTreeSet::new(),
            never_cached: false,
        });
    }

    /// The runner never caches `task`, one the world defines, as moon never
    /// does a task with `cache: false`: each run runs it, keeps no pass of
    /// it, and names it so in its report.
    pub fn never_caches(&self, task: &str) {
        let mut inner = self.0.locked();
        let t = inner.tasks.iter_mut().find(|t| t.name == task);
        t.unwrap_or_else(|| panic!("{task} is no task the world defines"))
            .never_cached = true;
    }

    /// From now, every run reports `task` too, whatever checks it was
    /// given, as an older run's report read as this one's does.
    pub fn reports_too(&self, task: &str) {
        self.0.locked().reported_too.insert(task.into());
    }

    /// `task` fails on any revision whose tree satisfies `when`.
    pub fn fails_when(&self, task: &str, when: impl Fn(&Tree) -> bool + Send + Sync + 'static) {
        self.0
            .locked()
            .fail_rules
            .push((task.into(), Arc::new(when)));
    }

    /// `task` fails on any revision holding `path` with `content`.
    pub fn fails_with(&self, task: &str, path: &str, content: &str) {
        let (p, c) = (path.to_string(), content.to_string());
        self.fails_when(task, move |t| t.get(&p) == Some(&c));
    }

    /// The next observed runs of `task` end in these outcomes, whatever
    /// the tree, and are never replayed.
    pub fn flaky(&self, task: &str, outcomes: &[Outcome]) {
        self.0
            .locked()
            .flaky
            .insert(task.into(), outcomes.iter().copied().collect());
    }

    /// The next ran results of `task` give these reports, in order, before
    /// any standing one.
    pub fn tests_next(&self, task: &str, reports: &[sluice_seams::TaskTests]) {
        self.0
            .locked()
            .scripted_tests
            .entry(task.into())
            .or_default()
            .extend(reports.iter().cloned());
    }

    /// Every ran result of `task` gives `report` from now, once none is
    /// scripted, or, with `None`, gives none.
    pub fn tests_of(&self, task: &str, report: Option<sluice_seams::TaskTests>) {
        let mut inner = self.0.locked();
        match report {
            Some(r) => inner.standing_tests.insert(task.into(), r),
            None => inner.standing_tests.remove(task),
        };
    }

    /// Keeping a session run's result on its place fails from now.
    pub fn keeping_fails(&self, fails: bool) {
        self.0.locked().keeping_fails = fails;
    }

    /// `task` runs past any time limit, which cuts it off: it has no
    /// result and is named missing.
    pub fn hangs(&self, task: &str) {
        self.0.locked().hang.insert(task.into());
    }

    /// `task` ends in time again, as on a host that keeps up once more.
    pub fn ends_in_time(&self, task: &str) {
        self.0.locked().hang.remove(task);
    }

    /// From now, every run under a time limit runs past it and is ended
    /// naming no test, as a `[tests] command` run is; `false` lets runs end
    /// in time again.
    pub fn runs_past_the_limit(&self, past: bool) {
        self.0.locked().past_the_limit = past;
    }

    /// `task` prints nothing of its own, as a `[tests] command`'s test
    /// does: a run's logs hold only the run's output for it.
    pub fn prints_nothing_of_its_own(&self, task: &str) {
        self.0.locked().silent.insert(task.into());
    }

    /// Runs leave `task` without a result, as a runner that skips it.
    pub fn skips(&self, task: &str) {
        self.0.locked().skip.insert(task.into());
    }

    /// Runs give `task` a result again, as a runner that no longer skips
    /// it.
    pub fn stops_skipping(&self, task: &str) {
        self.0.locked().skip.remove(task);
    }

    /// The runner keeps `task` out of its CI mode: never run, missing, and
    /// named kept out; and a submission whose gate requires it is refused.
    pub fn keeps_out(&self, task: &str) {
        self.0.locked().kept_out.insert(task.into());
    }

    /// The runner lets `task` run in its CI mode again, as a submission
    /// that changes its setting does.
    pub fn lets_run(&self, task: &str) {
        self.0.locked().kept_out.remove(task);
    }

    /// Asking the runner which required checks it keeps out of CI fails
    /// from now, for `why`; `None` lets it answer again.
    pub fn kept_out_fails(&self, why: Option<&str>) {
        self.0.locked().kept_out_fails = why.map(String::from);
    }

    /// Every worktree the runner was asked in which required checks it
    /// keeps out of CI, in order.
    pub fn asked_kept_out(&self) -> Vec<PathBuf> {
        self.0.locked().asked_kept_out.clone()
    }

    /// `task` is not among the tasks of a revision whose tree satisfies
    /// `when`, as where that revision removes it: its list does not give it,
    /// and no run there runs it.
    pub fn drops_when(&self, task: &str, when: impl Fn(&Tree) -> bool + Send + Sync + 'static) {
        let rule: Predicate = Arc::new(when);
        self.0.locked().drops.push((task.into(), rule));
    }

    /// The runner refuses, in `words`, to list the tasks of a revision whose
    /// tree satisfies `when`.
    pub fn refuses_list_when(
        &self,
        words: &str,
        when: impl Fn(&Tree) -> bool + Send + Sync + 'static,
    ) {
        let rule: Predicate = Arc::new(when);
        self.0.locked().refuses_list.push((words.into(), rule));
    }

    /// The runner cannot be started to list a tree's tasks from now, for
    /// `why`; `None` lets it start again.
    pub fn list_fails(&self, why: Option<&str>) {
        self.0.locked().list_fails = why.map(String::from);
    }

    /// The check seam refuses, with `refusal`, the workflows of a tree whose
    /// file `refusal.file` holds `content`.
    pub fn refuses_workflow(&self, refusal: SettingsRefusal, content: &str) {
        let mut inner = self.0.locked();
        inner.refused_workflows.push((refusal, content.into()));
    }

    /// Each ask of a tree's workflows, in order, as the names of the pools
    /// it gave: the tree's, then the branch's own landed tree's, that of
    /// the revision a submitted head was cut from and the followed branch's,
    /// `None` for a tree it did not give.
    pub fn workflow_asks(&self) -> Vec<[Option<Vec<String>>; 4]> {
        self.0.locked().workflow_asks.clone()
    }

    /// Every tree the runner was asked to list the tasks of, in order: a
    /// revision, or a worktree's path, with what was asked of it.
    pub fn asked_lists(&self) -> Vec<(String, Listing)> {
        self.0.locked().asked_lists.clone()
    }

    /// The worktree at `path` stands at `head`, whose tree a list asked in it
    /// reads; one never set reads every task of the world.
    pub fn worktree_at(&self, path: impl Into<PathBuf>, head: &Rev) {
        self.0
            .locked()
            .worktree_heads
            .insert(path.into(), head.clone());
    }

    /// The runner reads every check as affected from now, as the
    /// command runner does; `false` lets it narrow again.
    pub fn reads_every(&self, every: bool) {
        self.0.locked().reads_every = every;
    }

    /// The suite is one command from now, as `[tests] runner = "command"`
    /// has it: each run, whatever checks it was given, runs the one check
    /// `command` names and reports it, narrowed by nothing and never
    /// cached.
    pub fn runs_one_command(&self, command: &str) {
        self.untagged_task(command, "");
        self.never_caches(command);
        let mut inner = self.0.locked();
        inner.reads_every = true;
        inner.one_command = Some(command.into());
    }

    /// Asking the runner's affected reading fails from now, for
    /// `why`; `None` lets it answer again.
    pub fn reads_fail(&self, why: Option<&str>) {
        self.0.locked().reads_fail = why.map(String::from);
    }

    /// The runner's affected reading answers from now only of a change from
    /// `rev`, and fails of any other; `None` lets it answer of each again.
    pub fn reads_only_from(&self, rev: Option<&Rev>) {
        self.0.locked().reads_only_from = rev.cloned();
    }

    /// Asking the branch seam where two revisions part fails from now, for
    /// `why`; `None` lets it answer again.
    pub fn merge_base_fails(&self, why: Option<&str>) {
        self.0.locked().merge_base_fails = why.map(String::from);
    }

    /// Each merge of `head` fails from now, for `why`; `None` lets it be
    /// made again.
    pub fn form_fails(&self, head: &Rev, why: Option<&str>) {
        self.0.locked().form_fails = why.map(|why| (None, head.clone(), why.into()));
    }

    /// Each merge of `head` onto `onto` alone fails from now, for `why`.
    pub fn form_fails_onto(&self, onto: &Rev, head: &Rev, why: &str) {
        self.0.locked().form_fails = Some((Some(onto.clone()), head.clone(), why.into()));
    }

    /// Each push of an outcome to a session fails from now, for `why`;
    /// `None` lets them through again.
    pub fn carrier_fails(&self, why: Option<&str>) {
        self.0.locked().carrier_fails = why.map(String::from);
    }

    /// Every change the runner's affected reading was asked of, in order.
    pub fn read_pairs(&self) -> Vec<(Rev, Rev)> {
        self.0.locked().read_pairs.clone()
    }

    /// Every head pushed to the remote, in order.
    pub fn published(&self) -> Vec<Rev> {
        self.0.locked().published.clone()
    }

    /// From now, each commit made with [`World::work`] and each combination
    /// formed is held by the host that made it alone, and another host
    /// holds it only once it is on the remote and that host fetched it.
    /// With `false`, the default, every host holds every revision made from
    /// then.
    pub fn hosts_apart(&self, apart: bool) {
        self.0.locked().apart = apart;
    }

    /// Whether the host `host` holds `rev`, as its own clone would.
    pub fn held_on(&self, host: &str, rev: &Rev) -> bool {
        let inner = self.0.locked();
        inner.commits.contains_key(rev)
            && !inner.lacking.contains(rev)
            && World::held_by(&inner, host, rev)
    }

    /// The submitted heads on the remote.
    pub fn remote_heads(&self) -> Vec<Rev> {
        self.0.locked().remote_heads.iter().cloned().collect()
    }

    /// How many heads were pushed to the remote.
    pub fn head_pushes(&self) -> usize {
        self.0.locked().head_pushes
    }

    /// How many heads were removed from the remote.
    pub fn head_removals(&self) -> usize {
        self.0.locked().head_removals
    }

    /// The combinations on the remote, by branch and id.
    pub fn remote_combinations(&self) -> BTreeMap<(String, String), Rev> {
        self.0.locked().candidates.clone()
    }

    /// How many combinations were pushed to the remote.
    pub fn combination_pushes(&self) -> usize {
        self.0.locked().combination_pushes
    }

    /// How many combinations were removed from the remote.
    pub fn combination_removals(&self) -> usize {
        self.0.locked().combination_removals
    }

    /// Whether `host` holds `rev` by what it made or fetched: a revision
    /// no host was held apart for is held by each.
    fn held_by(inner: &Inner, host: &str, rev: &Rev) -> bool {
        inner.held_by.get(rev).is_none_or(|h| h.contains(host))
    }

    /// Whether this world's host lacks `rev`'s objects.
    fn lacks_here(inner: &Inner, rev: &Rev) -> bool {
        inner.lacking.contains(rev) || !World::held_by(inner, &inner.host, rev)
    }

    /// `rev`, made or formed on this world's host, held there alone where
    /// hosts are apart, and by this host too where another made it.
    fn made_here(inner: &mut Inner, rev: &Rev) {
        let host = inner.host.clone();
        match inner.held_by.get_mut(rev) {
            Some(h) => {
                h.insert(host);
            }
            None if inner.apart => {
                inner.held_by.insert(rev.clone(), BTreeSet::from([host]));
            }
            None => {}
        }
    }

    /// `rev`, on the remote, fetched to this world's host.
    fn fetched_here(inner: &mut Inner, rev: &Rev) {
        let host = inner.host.clone();
        if let Some(h) = inner.held_by.get_mut(rev) {
            h.insert(host);
        }
    }

    /// This world's host holds a ref at `at`, and with it each commit of its
    /// history, as a clone does.
    fn came_here(inner: &mut Inner, at: Option<&Rev>) {
        let Some(at) = at.filter(|_| !inner.held_by.is_empty()) else {
            return;
        };
        for rev in World::ancestors(inner, at) {
            World::fetched_here(inner, &rev);
        }
    }

    /// Every fetch of one candidate by its own ref, by the host that
    /// fetched it, its branch and its id, in order.
    pub fn candidate_fetches(&self) -> Vec<(String, String, String)> {
        self.0.locked().candidate_fetches.clone()
    }

    /// The runner says `task` took `ms` in `attempts` tries, and the run
    /// took the sum against an estimate of twice it.
    pub fn takes(&self, task: &str, ms: u64, attempts: u32) {
        self.0.locked().took.insert(task.into(), (ms, attempts));
    }

    /// Each run of `task` measures `figures`: its CPU time and peak memory,
    /// or why it has none, as a run's supervisor reads its processes.
    pub fn measures(&self, task: &str, figures: CheckFigures) {
        self.0.locked().measured.insert(task.into(), figures);
    }

    /// The runner answers `task` from an earlier run, a pass, whatever the
    /// request asks of replays, as a runner's own cache may.
    pub fn replays(&self, task: &str) {
        self.0.locked().replays.insert(task.into());
    }

    /// Runs leave `task` not run, for `reason`; `None` lets it run again.
    pub fn cannot_run(&self, task: &str, reason: Option<&str>) {
        let mut inner = self.0.locked();
        match reason {
            Some(r) => inner.cannot_run.insert(task.into(), r.into()),
            None => inner.cannot_run.remove(task),
        };
    }

    /// From now, this world's host lacks what a run asks of it for `why`,
    /// a container engine that answers, as its look says; with `None`, it
    /// meets it again.
    pub fn engine_unmet(&self, why: Option<&str>) {
        let mut inner = self.0.locked();
        let host = inner.host.clone();
        match why {
            Some(w) => inner.unmet.insert(host, w.into()),
            None => inner.unmet.remove(&host),
        };
    }

    /// From now, this world's host cannot keep its credentials from a run,
    /// for `why`, as its look says of every run; with `None`, it can again.
    pub fn unheld(&self, why: Option<&str>) {
        let mut inner = self.0.locked();
        let host = inner.host.clone();
        match why {
            Some(w) => inner.unheld.insert(host, w.into()),
            None => inner.unheld.remove(&host),
        };
    }

    /// From now, this world's host's executor cannot hold a run's memory
    /// limit, for `why`, as its look says of a policy that states one; with
    /// `None`, it holds one again.
    pub fn memory_unmet(&self, why: Option<&str>) {
        let mut inner = self.0.locked();
        let host = inner.host.clone();
        match why {
            Some(w) => inner.memory_unmet.insert(host, w.into()),
            None => inner.memory_unmet.remove(&host),
        };
    }

    /// This world's host's executor holds a run's memory limit from now,
    /// as an executor the fake does not stand for would.
    pub fn holds_memory(&self) {
        let mut inner = self.0.locked();
        let host = inner.host.clone();
        inner.holds_memory.insert(host);
    }

    /// Each look at the container engine, by the host that looked, in
    /// order.
    pub fn engine_looks(&self) -> Vec<String> {
        self.0.locked().looks.clone()
    }

    /// From now, this world's host runs the system Nix names `system`, a store
    /// path; with `None`, it is a host Nix doesn't manage, as every host is
    /// until this is asked. A run notes its host's system as it starts.
    pub fn nix_system(&self, system: Option<&str>) {
        let mut inner = self.0.locked();
        let host = inner.host.clone();
        match system {
            Some(s) => inner.nix_systems.insert(host, s.into()),
            None => inner.nix_systems.remove(&host),
        };
    }

    /// From now, this world's host's executor records `grant` with every run
    /// it reports; with `None`, none, as every host does until this is asked.
    pub fn grant(&self, grant: Option<&str>) {
        let mut inner = self.0.locked();
        let host = inner.host.clone();
        match grant {
            Some(g) => inner.grants.insert(host, g.into()),
            None => inner.grants.remove(&host),
        };
    }

    /// From now, this world's host's executor reports refusing every run
    /// it is asked of `words`; with `None`, nothing.
    pub fn refuses(&self, words: Option<&str>) {
        let mut inner = self.0.locked();
        let host = inner.host.clone();
        match words {
            Some(w) => inner.refuses.insert(host, w.into()),
            None => inner.refuses.remove(&host),
        };
    }

    /// From now, this world's host's executor cannot read its report of
    /// what it refused a run, for `words`; with `None`, it reads it
    /// again. A report it cannot read outweighs what it would report.
    pub fn refusals_unread(&self, words: Option<&str>) {
        let mut inner = self.0.locked();
        let host = inner.host.clone();
        match words {
            Some(w) => inner.refusals_unread.insert(host, w.into()),
            None => inner.refusals_unread.remove(&host),
        };
    }

    /// Each ask of what a host's executor refused a run, by the host that
    /// asked, in order.
    pub fn refusal_looks(&self) -> Vec<String> {
        self.0.locked().refusal_looks.clone()
    }

    /// Each ask whether the host's system was switched during a run, by
    /// the host that asked, in order.
    pub fn system_looks(&self) -> Vec<String> {
        self.0.locked().system_looks.clone()
    }

    /// Each start's place, with the places live as it started, in order of
    /// starting.
    pub fn live_at_each_start(&self) -> Vec<(String, Vec<String>)> {
        self.0.locked().live_at_start.clone()
    }

    /// The next start finds its place made and stops before starting.
    pub fn crash_next_start(&self) {
        self.0.locked().crash_start = true;
    }

    /// Starts from now fail with `words` once the host's count admits
    /// them, before any check runs, as a `[tests] toolchain` that fails to
    /// enter does: equipping the working copy fails, the step the failure
    /// names; `None` lets them start again.
    pub fn start_fails(&self, words: Option<&str>) {
        self.0.locked().start_fails = words.map(str::to_string);
    }

    /// Checkouts of combinations from now cannot be made, failing with
    /// `words`; `None` lets them be made again.
    pub fn checkout_fails(&self, words: Option<&str>) {
        self.0.locked().checkout_fails = words.map(str::to_string);
    }

    /// The next `n` starts fail as a forge's 5xx answer, as a pool's
    /// would whose forge could not answer, before anything starts.
    pub fn unanswer_starts(&self, n: usize) {
        self.0.locked().unanswered_starts = n;
    }

    /// How many of those are still to fail.
    pub fn unanswered_starts_left(&self) -> usize {
        self.0.locked().unanswered_starts
    }

    /// The next start is refused at the host's bound, as when another
    /// repository's run took the last one after the round counted.
    pub fn refuse_next_start(&self) {
        self.0.locked().refuse_start = true;
    }

    /// The next hold of a part finds the host at its bound, as when
    /// another repository's run took the last one.
    pub fn refuse_next_hold(&self) {
        self.0.locked().refuse_hold = true;
    }

    /// From now, each release of a place and each outcome pushed asks for
    /// a session's room as an agent's `sluice exec` would meanwhile, and
    /// gives it back at once: what a round holds between its decision and
    /// its starts.
    pub fn probe_holds(&self, probe: bool) {
        self.0.locked().probe_holds = probe;
    }

    /// What each ask [`World::probe_holds`] made was answered: whether a
    /// session's room was there.
    pub fn probed(&self) -> Vec<bool> {
        self.0.locked().probed.clone()
    }

    /// An agent's ask for a session's room meanwhile, where asked for.
    fn probe(inner: &mut Inner) {
        if inner.probe_holds {
            let free = FakeTests::count(inner).total() < inner.host_limit.unwrap_or(usize::MAX);
            inner.probed.push(free);
        }
    }

    /// Every part of the host's bound held so far, by kind, in order.
    pub fn holds(&self) -> Vec<RunKind> {
        self.0.locked().holds.clone()
    }

    /// Each ask for a combination's room so far, held or refused, in order:
    /// its branch, and what it said of going last, `None` where it asked for
    /// its ordinary turn.
    pub fn combination_asks(&self) -> Vec<(String, Option<GoesLast>)> {
        self.0.locked().combination_asks.clone()
    }

    /// The parts of this world's host's bound held and not yet started.
    pub fn parts_held(&self) -> usize {
        let inner = self.0.locked();
        inner
            .parts
            .iter()
            .filter(|((h, _), _)| *h == inner.host)
            .map(|(_, n)| n)
            .sum()
    }

    /// Runs started from now stay running until completed.
    pub fn hold_runs(&self, hold: bool) {
        self.0.locked().hold = hold;
    }

    /// Complete the held run on `revision`.
    pub fn complete(&self, revision: &Rev) {
        let mut inner = self.0.locked();
        let mut any = false;
        for r in inner.runs.iter_mut() {
            if r.request.revision == *revision && r.live() {
                r.complete = true;
                any = true;
            }
        }
        assert!(any, "no run on {revision}");
    }

    /// The runner times each run of `task` from `started` to `ended`, RFC
    /// 3339, as the check seam's times of a finished run say.
    pub fn times(&self, task: &str, started: &str, ended: &str) {
        self.0
            .locked()
            .times
            .insert(task.to_string(), (started.to_string(), ended.to_string()));
    }

    /// The live run on `revision` says this of its tasks until it ends.
    pub fn says_tasks(&self, revision: &Rev, tasks: &[TaskProgress]) {
        let mut inner = self.0.locked();
        let n = inner
            .runs
            .iter()
            .rposition(|r| r.request.revision == *revision && r.live())
            .unwrap_or_else(|| panic!("no live run on {revision}"));
        inner.run_tasks.insert(n, tasks.to_vec());
    }

    /// Asking after a run's tasks fails from now.
    pub fn tasks_fail(&self, fail: bool) {
        self.0.locked().tasks_fail = fail;
    }

    pub fn complete_all(&self) {
        for r in self.0.locked().runs.iter_mut() {
            r.complete = true;
        }
    }

    /// The executor running on `revision` stops before reporting.
    pub fn lose(&self, revision: &Rev) {
        for r in self.0.locked().runs.iter_mut() {
            if r.request.revision == *revision {
                r.lost = true;
            }
        }
    }

    /// As [`World::lose`], with the host process that ran it.
    pub fn lose_with_its_host(&self, revision: &Rev) {
        self.lose(revision);
        for r in self.0.locked().runs.iter_mut() {
            r.host_ended |= r.request.revision == *revision;
        }
    }

    /// As [`World::lose`], and the run's folder is removed, so nothing it
    /// printed is left to read.
    pub fn lose_with_its_folder(&self, revision: &Rev) {
        for r in self.0.locked().runs.iter_mut() {
            if r.request.revision == *revision {
                r.lost = true;
                r.gone = true;
            }
        }
    }

    pub fn host_limit(&self, limit: usize) {
        self.0.locked().host_limit = Some(limit);
    }

    /// The host's allocation, `cores` and `memory` in bytes, with
    /// `[runs] max` of `max`: its even share `cores` divided by `max`.
    pub fn host_allocation(&self, cores: usize, memory: u64, max: usize) {
        let mut inner = self.0.locked();
        inner.allocation = Some((Cost { cores, memory }, max));
        inner.host_limit = Some(max);
    }

    /// The cost each part of the host's room held, in order.
    pub fn held_costs(&self) -> Vec<Cost> {
        self.0.locked().hold_costs.clone()
    }

    /// The cost each run started holds, in the order they started.
    pub fn started_costs(&self) -> Vec<Cost> {
        self.0.locked().runs.iter().map(|r| r.cost).collect()
    }

    /// From now, this world's host has no room for a run: its bound is 0,
    /// whatever another host's is, as a lead that leaves its branch's runs
    /// to other hosts has.
    pub fn no_room(&self) {
        let mut inner = self.0.locked();
        let host = inner.host.clone();
        inner.full.insert(host);
    }

    /// From now, this world's host has room again, as one whose other runs
    /// have ended.
    pub fn has_room(&self) {
        let mut inner = self.0.locked();
        let host = inner.host.clone();
        inner.full.remove(&host);
    }

    /// From now, this world's host is drained, and starts no run.
    pub fn drain(&self) {
        let mut inner = self.0.locked();
        let host = inner.host.clone();
        inner.drained.insert(host);
    }

    /// From now, `n` runs of other repositories go on this world's host,
    /// counted with its own against its bound.
    pub fn other_runs(&self, n: usize) {
        let mut inner = self.0.locked();
        let host = inner.host.clone();
        inner.other_runs.insert(host, n);
    }

    /// From now, the host's results are recorded signed by `signer`, as
    /// on a branch whose records are on its remote.
    pub fn signs_as(&self, signer: &str) {
        self.0.locked().signer = Some(signer.into());
    }

    /// From now, a result of `task` is too large to be signed, or, with
    /// `None`, each is signed again.
    pub fn too_large(&self, task: Option<&str>) {
        self.0.locked().too_large = task.map(Into::into);
    }

    /// From now, this world's host signs with a key no branch's policy
    /// lists for its signer, or, with `false`, with one they list: the
    /// results it records are never read back, and its records answer that
    /// its runs count for no branch.
    pub fn key_unlisted(&self, unlisted: bool) {
        let mut inner = self.0.locked();
        let host = inner.host.clone();
        if unlisted {
            inner.unlisted.insert(host);
        } else {
            inner.unlisted.remove(&host);
        }
    }

    /// From now, this computer works in the clone in the folder `clone`: the
    /// files of its runs and its checkouts are its own.
    pub fn be_clone(&self, clone: &std::path::Path) {
        self.0.locked().clone = clone.to_path_buf();
    }

    /// From now, this computer holds another clone of the repository, or not.
    pub fn another_clone(&self, there: bool) {
        self.0.locked().another_clone = there;
    }

    /// From now, the remote refuses each move of a lead ref by `host`.
    pub fn refuses_lead_ref(&self, host: &str, refuses: bool) {
        let mut inner = self.0.locked();
        match refuses {
            true => inner.lead_refused.insert(host.into()),
            false => inner.lead_refused.remove(host),
        };
    }

    /// What the remote said to the pushes of `host`, in order.
    pub fn remote_said(&self, host: &str) -> Vec<RemoteSaid> {
        let inner = self.0.locked();
        let of_host = inner.remote_said.iter().filter(|(by, _)| by == host);
        of_host.map(|(_, said)| *said).collect()
    }

    /// `host` connected again since the list of who is connected was read, so
    /// only one that is asked for anew shows it.
    pub fn is_back(&self, host: &str) {
        self.0.locked().back.insert(host.into());
    }

    /// The cloud is `away` from `host` from now, so it knows of nobody whether
    /// they are connected.
    pub fn cloud_away(&self, host: &str, away: bool) {
        let mut inner = self.0.locked();
        match away {
            true => inner.cloud_away.insert(host.into()),
            false => inner.cloud_away.remove(host),
        };
    }

    /// From now, `host` says on its connection that it signs as `signer`.
    pub fn says_signer(&self, host: &str, signer: &str) {
        let mut inner = self.0.locked();
        inner.said_signers.insert(host.into(), signer.into());
    }

    /// From now, this world's host is `host`: what it observes is its own.
    pub fn be_host(&self, host: &str) {
        self.0.locked().host = host.into();
    }

    /// From now, a push of a revision that checks are asked for at fails
    /// with `why`; with `None`, it is taken again.
    pub fn asked_unpublished(&self, why: Option<&str>) {
        self.0.locked().asked_unpublished = why.map(str::to_string);
    }

    /// From now, the host lacks `rev`'s objects, or, with `false`, holds
    /// them again.
    pub fn lack(&self, rev: &Rev, lacking: bool) {
        let mut inner = self.0.locked();
        match lacking {
            true => inner.lacking.insert(rev.clone()),
            false => inner.lacking.remove(rev),
        };
    }

    /// From now, `origin` refuses this host's reads of `branch` with
    /// `said`; with `None`, it answers them again.
    pub fn refuse_reads(&self, branch: &str, said: Option<&str>) {
        let mut inner = self.0.locked();
        let key = (inner.host.clone(), branch.to_string());
        match said {
            Some(said) => inner.refused_branch.insert(key, said.into()),
            None => inner.refused_branch.remove(&key),
        };
    }

    /// From now, `origin` refuses this host's fetches of `branch` and its
    /// records with `said`, and takes its pushes: an ask is refused, the
    /// branch and its records read as last fetched, stale, naming the
    /// refusal, and a write is made; with `None`, it answers them again.
    pub fn refuse_fetches(&self, branch: &str, said: Option<&str>) {
        let mut inner = self.0.locked();
        let key = (inner.host.clone(), branch.to_string());
        match said {
            Some(said) => inner.refused_fetch.insert(key, said.into()),
            None => inner.refused_fetch.remove(&key),
        };
    }

    /// From now, `origin` refuses this host's reads of `branch`'s records
    /// with `said`: a read answers the records as last read, stale, and a
    /// write fails; with `None`, it answers them again.
    pub fn refuse_state_reads(&self, branch: &str, said: Option<&str>) {
        let mut inner = self.0.locked();
        let key = (inner.host.clone(), branch.to_string());
        match said {
            Some(said) => inner.refused_state.insert(key, said.into()),
            None => inner.refused_state.remove(&key),
        };
    }

    /// From now, every read of `branch`'s records fails with `said`, with
    /// nothing answered from what was last read; with `None`, they are
    /// read again.
    pub fn fail_state_reads(&self, branch: &str, said: Option<&str>) {
        let mut inner = self.0.locked();
        match said {
            Some(said) => inner.failed_state.insert(branch.into(), said.into()),
            None => inner.failed_state.remove(branch),
        };
    }

    /// From now, every list of the repository's records fails with `said`;
    /// with `None`, they are listed again.
    pub fn fail_state_list(&self, said: Option<&str>) {
        self.0.locked().failed_list = said.map(Into::into);
    }

    /// From now, the repository's git directory is gone from the host, or
    /// with `false` is there again.
    pub fn repository_gone(&self, gone: bool) {
        self.0.locked().repository_gone = gone;
    }

    /// Whether the repository's git directory is gone from the host.
    pub fn is_repository_gone(&self) -> bool {
        self.0.locked().repository_gone
    }

    /// `name`, a remote's tracking branch such as `origin/main`, as last
    /// fetched to the host: at `at`, or with `None` held no more.
    pub fn set_tracking(&self, name: &str, at: Option<&Rev>) {
        let mut inner = self.0.locked();
        match at {
            Some(at) => inner.tracking.insert(name.into(), at.clone()),
            None => inner.tracking.remove(name),
        };
    }

    /// From now, every list of the repository's refs fails with `said`;
    /// with `None`, they are listed again.
    pub fn fail_ref_list(&self, said: Option<&str>) {
        self.0.locked().failed_refs = said.map(Into::into);
    }

    /// Every revision a ref the host holds names, a branch, its copy of a
    /// branch kept on a remote, or a remote's tracking branch, each once,
    /// with nothing fetched.
    pub fn tips(&self) -> Result<Vec<Rev>> {
        let inner = self.0.locked();
        if let Some(said) = &inner.failed_refs {
            bail!("{said}");
        }
        let host = &inner.host;
        let copies = inner
            .copies
            .iter()
            .filter(|((h, _), _)| h == host)
            .filter_map(|(_, at)| at.as_ref());
        let mut tips: Vec<Rev> = Vec::new();
        for rev in inner
            .refs
            .values()
            .chain(copies)
            .chain(inner.tracking.values())
        {
            if !tips.contains(rev) {
                tips.push(rev.clone());
            }
        }
        Ok(tips)
    }

    /// Whether any ref the host holds, a branch, its copy of a branch kept
    /// on a remote, or a remote's tracking branch, has `path` in its tree,
    /// with nothing fetched.
    pub fn holds_path(&self, path: &str) -> Result<bool> {
        let inner = self.0.locked();
        if let Some(said) = &inner.failed_refs {
            bail!("{said}");
        }
        let host = &inner.host;
        let copies = inner
            .copies
            .iter()
            .filter(|((h, _), _)| h == host)
            .filter_map(|(_, at)| at.as_ref());
        Ok(inner
            .refs
            .values()
            .chain(copies)
            .chain(inner.tracking.values())
            .any(|rev| inner.commits[rev].tree.contains_key(path)))
    }

    /// This host's refusal document of `branch`, as kept.
    pub fn refusal(&self, branch: &str) -> Option<String> {
        let inner = self.0.locked();
        let key = (inner.host.clone(), branch.to_string());
        let doc = inner.refusals.get(&key)?;
        Some(String::from_utf8(doc.clone()).expect("a refusal is JSON"))
    }

    /// What `revision` names, a tag being one of `tags`.
    fn named_by(
        inner: &Inner,
        tags: &BTreeMap<String, Rev>,
        revision: &str,
    ) -> sluice_seams::Named {
        use sluice_seams::Named;
        let whole = Rev::new(revision);
        if inner.commits.contains_key(&whole) {
            return Named::Commit(whole);
        }
        if let Some(at) = tags.get(revision) {
            return Named::Commit(at.clone());
        }
        if inner.refs.contains_key(revision) {
            return Named::Branch;
        }
        World::begins_with(inner, revision)
    }

    /// The one commit that begins with `short`.
    fn begins_with(inner: &Inner, short: &str) -> sluice_seams::Named {
        use sluice_seams::Named;
        let mut held = inner
            .commits
            .keys()
            .filter(|c| short.len() >= 4 && c.as_str().starts_with(short));
        match (held.next(), held.next()) {
            (Some(one), None) => Named::Commit(one.clone()),
            (Some(_), Some(_)) => Named::NotUnique,
            _ => Named::Nothing,
        }
    }

    /// A fetch of the remote by this world's host: counted, and a call
    /// where its host's last call began [`FLOOR`] or more ago.
    fn fetch(inner: &mut Inner) {
        inner.fetches += 1;
        let (host, now) = (inner.host.clone(), inner.now);
        if inner
            .asked_at
            .get(&host)
            .is_none_or(|at| now - *at >= FLOOR)
        {
            inner.calls += 1;
            inner.asked_at.insert(host, now);
        }
    }

    /// The refusal of this host's ask for `branch`: of its reads, or of its
    /// records, which the same call fetches.
    fn ask_refused(inner: &Inner, branch: &str) -> Option<anyhow::Error> {
        let key = (inner.host.clone(), branch.to_string());
        if let Some(said) = inner
            .refused_branch
            .get(&key)
            .or_else(|| inner.refused_fetch.get(&key))
        {
            return Some(World::refused(format!("refs/heads/{branch}"), said));
        }
        let said = World::state_refused(inner, branch)?;
        Some(World::refused(format!("refs/sluice/state/{branch}"), &said))
    }

    /// The refused read of `asked` from `origin` with `said`.
    fn refused(asked: String, said: &str) -> anyhow::Error {
        ReadRefused {
            remote: "origin".into(),
            asked,
            said: said.into(),
            note: None,
        }
        .into()
    }

    /// Writes `changes` into `branch`'s documents: the version they leave.
    fn put(inner: &mut Inner, branch: &str, changes: Changes) -> u64 {
        let home = World::kept(inner, branch);
        let line = inner.lines.entry((home, branch.into())).or_default();
        for (path, bytes) in changes.put {
            line.files.insert(path, bytes);
        }
        for (path, bytes) in changes.append {
            line.files.entry(path).or_default().extend(bytes);
        }
        for path in changes.remove {
            line.files.remove(&path);
        }
        line.version += 1;
        let v = line.version;
        line.files
            .insert("version".into(), format!("{v}\n").into_bytes());
        v
    }

    /// `files`, documents of `branch`'s submissions, with what the host alone
    /// keeps of them.
    fn with_kept(inner: &Inner, branch: &str, files: &mut BTreeMap<String, Vec<u8>>) {
        let key = (inner.host.clone(), branch.to_string());
        if let Some(kept) = inner.kept_here.get(&key) {
            with_kept(files, &inner.host, kept);
        }
    }

    /// What is so of `branch` on this world's host alone.
    fn facts(inner: &Inner, branch: &str) -> HostFacts {
        let key = (inner.host.clone(), branch.to_string());
        let mut facts = inner.facts.get(&key).cloned().unwrap_or_default();
        let waiting = inner.facts_waiting.iter();
        for (_, event) in waiting.filter(|(of, _)| *of == key) {
            facts.read(event);
        }
        let tries = inner.facts_tries.get(&key).cloned().unwrap_or_default();
        facts.of(&inner.host, &tries)
    }

    /// The branches of which `is` is so on this world's host alone.
    fn with_facts(inner: &Inner, is: impl Fn(&HostFacts) -> bool) -> BTreeSet<String> {
        let kept = inner.facts.keys();
        let kept = kept.chain(inner.facts_waiting.iter().map(|(of, _)| of));
        let here = kept.filter(|(host, _)| *host == inner.host);
        let here = here.filter(|(_, branch)| is(&World::facts(inner, branch)));
        here.map(|(_, branch)| branch.clone()).collect()
    }

    /// The host's own store takes no event from now, for `why`, or, with
    /// `None`, takes them again.
    pub fn refuses_facts(&self, why: Option<&str>) {
        self.0.locked().facts_refused = why.map(str::to_string);
    }

    /// Writes `changes` into `branch`'s documents with no decision, for a
    /// case that starts from a state which is long to reach. Nothing else
    /// may have written the branch since `read_at`.
    pub fn rewrite(&self, branch: &str, read_at: u64, changes: Changes) {
        let mut inner = self.0.locked();
        let home = World::kept(&inner, branch);
        let at = inner.lines.get(&(home, branch.into())).map(|l| l.version);
        assert_eq!(at.unwrap_or_default(), read_at, "{branch} moved");
        World::put(&mut inner, branch, changes);
    }

    /// `then` happens once, right before the next read of a branch.
    pub fn before_read(&self, then: impl FnOnce(&World) + Send + 'static) {
        self.0.locked().before_read = Some(Box::new(then));
    }

    /// `then` happens once, when the next push of a branch is on its way and
    /// did not reach the remote yet.
    pub fn before_move(&self, then: impl FnOnce(&World) + Send + 'static) {
        self.0.locked().before_move = Some(Box::new(then));
    }

    /// The process on `host` ends, and what it knew of its own leads and of
    /// what it could not read with it. What its own store holds is there.
    pub fn restarts(&self, host: &str) {
        let mut inner = self.0.locked();
        inner.own.retain(|(of, _), _| of != host);
        inner.refusals.retain(|(of, _), _| of != host);
        inner.intake_refusals.retain(|(of, _), _| of != host);
        inner.pool_refusals.retain(|(of, _), _| of != host);
        inner.facts_tries.retain(|(of, _), _| of != host);
        inner.facts_waiting.retain(|((of, _), _)| of != host);
        inner.barred.remove(host);
        inner.unpushable.remove(host);
    }

    /// The process that works here stops, as a crash has it.
    fn stops(inner: &mut Inner) {
        inner.crash = None;
        let host = inner.host.clone();
        inner.own.retain(|(of, _), _| *of != host);
        inner.barred.remove(&host);
        inner.unpushable.remove(&host);
        inner.stopped = Some(host);
    }

    /// Writes `event` into `branch` with no decision, as a computer that can
    /// write the store may.
    pub fn says(&self, branch: &str, event: Event) {
        let state = FakeState(self.clone());
        let _lock = state.lock(branch).unwrap().expect("the branch's lock");
        let commit = StoreCommit {
            read_at: state.read_held(branch).unwrap().version,
            events: vec![event],
            ..StoreCommit::default()
        };
        let written = state.commit(branch, commit).unwrap();
        assert!(matches!(written, Written::Written(_)), "{branch} moved");
    }

    /// From now, the store refuses each event that `is` says; with none, it
    /// takes every event again.
    pub fn refuses_events(&self, is: Option<fn(&Event) -> bool>) {
        self.0.locked().refused_events = is;
    }

    /// From now, this thread's worlds answer `times` times, and fail the test
    /// at the next: a round that repeats itself without end. With none, they
    /// answer always.
    pub fn answers_at_most(&self, times: Option<u32>) {
        ANSWERS.with(|left| left.set(times));
    }

    /// Whether the claims written here wait for their places in the store's
    /// order, as while its cloud is away.
    pub fn claims_wait(&self, wait: bool) {
        self.0.locked().claims_wait = wait;
    }

    /// The next submission is written with `head`, which no computer read
    /// the settings of, as a sluice that makes no settings check writes it.
    pub fn submits_unread(&self, head: &Rev) {
        self.0.locked().submits = Some(head.clone());
    }

    /// Each event written so far, of every branch, in order.
    pub fn events(&self) -> Vec<Event> {
        self.0.locked().events.clone()
    }

    /// From now, `then` is done each time before the store of the branches
    /// takes facts that rest on nothing, as while its cloud is away.
    pub fn before_facts(&self, then: impl Fn() + Send + Sync + 'static) {
        self.0.locked().before_facts = Some(Arc::new(then));
    }

    /// From now, each read of the results fails with `words`; with `None`,
    /// they are read again.
    pub fn fail_results(&self, words: Option<&str>) {
        self.0.locked().results_fail = words.map(str::to_string);
    }

    /// From now, the store of the branches refuses each fact that rests on
    /// nothing, such as an agent's own run, with `words`; with `None`, none.
    pub fn refuse_facts(&self, words: Option<&str>) {
        self.0.locked().refuses_facts = words.map(str::to_string);
    }

    /// The words this host's reads of `branch`'s records are refused with.
    fn state_refused(inner: &Inner, branch: &str) -> Option<String> {
        let key = (inner.host.clone(), branch.to_string());
        inner.refused_state.get(&key).cloned()
    }

    /// Every run started on a pool.
    pub fn launches(&self) -> Vec<sluice_seams::Launch> {
        self.0.locked().launches.clone()
    }

    /// The next start on a pool fails: `unanswered`, as a dispatch whose
    /// answer was not read, which the forge may have taken and which is
    /// kept among the launches; otherwise as one the forge refused, which
    /// starts nothing.
    pub fn fail_next_launch(&self, unanswered: bool) {
        self.0.locked().launch_fails = Some(unanswered);
    }

    /// The pool's job under `claim` has ended: lost, cancelled, or done.
    /// The pool's job of `claim` stands as `job`.
    pub fn move_job(&self, claim: &str, job: sluice_seams::Job) {
        self.0.locked().jobs.insert(claim.into(), job);
    }

    pub fn end_job(&self, claim: &str) {
        self.0.locked().jobs_ended.insert(claim.into());
    }

    /// This host can ask no pool anything, for `words`, from now, or, with
    /// `None`, it can again.
    pub fn cannot_ask_pools(&self, words: Option<&str>) {
        self.0.locked().pools_unasked = words.map(String::from);
        self.refuse_jobs(words);
    }

    /// This host can ask the pool `pool` nothing, for `words`, from now.
    pub fn cannot_ask_pool(&self, pool: &str, words: &str) {
        let mut inner = self.0.locked();
        inner.pool_unasked.insert(pool.into(), words.into());
    }

    /// Every read of a pool's job fails with `words` from now, or, with
    /// `None`, is answered again.
    pub fn refuse_jobs(&self, words: Option<&str>) {
        self.0.locked().jobs_refused = words.map(String::from);
    }

    /// Every branch a pool was woken for.
    pub fn wakes(&self) -> Vec<String> {
        self.0.locked().wakes.clone()
    }

    /// The kind of the pool each of [`World::wakes`] asked, in order.
    pub fn woken_kinds(&self) -> Vec<String> {
        self.0.locked().woken_kinds.clone()
    }

    /// From now, `task`'s reported key is one the candidate's tree does
    /// not bear out, as a check that lies about its key reports it: the
    /// profile answers it refused, saying `<task>: the manifest under its
    /// key does not hash to it`, naming no file.
    pub fn forges(&self, task: &str) {
        self.0.locked().forged.insert(task.into());
    }

    /// From now, `task`'s key names `file` among its inputs, as a task
    /// whose inputs take in a file git ignores names it: in a run whose
    /// tree does not hold `file`, the profile answers the key refused,
    /// saying `<task>: <file> is not in the tree` and naming `file`; with
    /// `None`, its key names no such file again (the decision
    /// `a-key-the-tree-does-not-bear-out-holds-the-branch`).
    pub fn lacks(&self, task: &str, file: Option<&str>) {
        let mut inner = self.0.locked();
        match file {
            Some(f) => inner.lacks.insert(task.into(), f.into()),
            None => inner.lacks.remove(task),
        };
    }

    /// The refusal of `t`'s key in a run of `revision`, where the world
    /// forges it or it names a file `revision`'s tree does not hold.
    fn key_refusal(inner: &Inner, t: &TaskResult, revision: &Rev) -> Option<sluice_seams::Refused> {
        if inner.forged.contains(&t.task) {
            return Some(sluice_seams::Refused {
                task: t.task.clone(),
                key: t.hash.clone(),
                why: format!("{}: the manifest under its key does not hash to it", t.task),
                file: None,
            });
        }
        let file = inner.lacks.get(&t.task)?;
        let held = inner
            .commits
            .get(revision)
            .is_some_and(|c| c.tree.contains_key(file));
        (!held).then(|| sluice_seams::Refused {
            task: t.task.clone(),
            key: t.hash.clone(),
            why: format!("{}: {file} is not in the tree", t.task),
            file: Some(file.clone()),
        })
    }

    /// From now, `task` declares outputs: each pass of it that runs makes a
    /// file.
    pub fn makes_files(&self, task: &str) {
        self.0.locked().makes_files.insert(task.into());
    }

    /// From now, no key of `task` that a run job hands over is borne out
    /// under the runner `runner` of a policy.
    pub fn refuses_under(&self, runner: &str, task: &str) {
        let mut inner = self.0.locked();
        inner.refused_under.insert((runner.into(), task.into()));
    }

    /// From now, each push of a run's files fails with `words`; `None` lets
    /// it end well again.
    pub fn push_fails(&self, words: Option<&str>) {
        self.0.locked().push_fails = words.map(str::to_string);
    }

    /// Whether each push of a run's files that is started goes on.
    pub fn push_waits(&self, waits: bool) {
        self.0.locked().push_waits = waits;
    }

    /// The host process stops while each push that goes is going: what it
    /// signed is on no record, and nothing says that it was pushed.
    pub fn stops_in_its_pushes(&self) {
        self.0.locked().ending.clear();
    }

    /// Each push of a run's files that was started, in order.
    pub fn run_pushes(&self) -> Vec<RunPush> {
        self.0.locked().run_pushes.clone()
    }

    /// With `Some(store)`, from now on each ran pass of a run is unkept,
    /// its record not in `store`, naming its own key as the missing
    /// record's, and no longer proven; fails, the tasks a check was failed
    /// by and replays are proven as before. A run that keeps no proof keeps
    /// no pass to replay either, as a store a run could not write holds
    /// neither. `None` keeps proof again.
    pub fn keeps_no_proof(&self, store: Option<&str>) {
        self.0.locked().no_proof = store.map(str::to_string);
    }

    /// From now, each replay of a task of `tasks` is unkept, the record of
    /// `whose`, itself or a task it depends on, gone from the store; a run
    /// of the task writes it again, so its ran pass is proven as before.
    pub fn record_gone(&self, tasks: &[&str], whose: &str) {
        let mut inner = self.0.locked();
        for t in tasks {
            inner.records_gone.insert(t.to_string(), whose.into());
        }
    }

    /// From now, the records take each ran result of `task` and answer
    /// none of them, or, with `false`, answer the later ones again.
    pub fn results_unread(&self, task: &str, unread: bool) {
        let mut inner = self.0.locked();
        match unread {
            true => inner.results_unread.insert(task.into()),
            false => inner.results_unread.remove(task),
        };
    }

    /// The system the host's executor is, as `(os, arch)`: `linux` on
    /// `x86_64` unless set.
    pub fn platform(&self, os: &str, arch: &str) {
        self.0.locked().platform = (os.into(), arch.into());
    }

    /// Every run request, in order of starting.
    pub fn requests(&self) -> Vec<RunRequest> {
        self.0
            .locked()
            .runs
            .iter()
            .map(|r| r.request.clone())
            .collect()
    }

    /// The revisions runs were started on, in order of starting. Each run's
    /// own start, by the world's clock, in the order they started.
    pub fn run_starts(&self) -> Vec<String> {
        self.0
            .locked()
            .runs
            .iter()
            .map(|r| r.started.clone())
            .collect()
    }

    pub fn started(&self) -> Vec<Rev> {
        self.requests().into_iter().map(|r| r.revision).collect()
    }

    /// Runs neither finished nor ended: a process group still running.
    pub fn live_runs(&self) -> usize {
        self.0.locked().runs.iter().filter(|r| r.live()).count()
    }

    /// Every check an executor observed, in order: `(task, hash, outcome)`.
    pub fn observed(&self) -> Vec<(String, String, Outcome)> {
        self.0.locked().observed.clone()
    }

    fn task_hash(task: &TaskDef, tree: &Tree) -> String {
        let mut bytes = task.name.as_bytes().to_vec();
        for (p, c) in tree.iter().filter(|(p, _)| p.starts_with(&task.prefix)) {
            bytes.extend(p.as_bytes());
            bytes.extend(c.as_bytes());
        }
        hex_id(&bytes)[..10].to_string()
    }

    fn evaluate(inner: &mut Inner, request: &RunRequest) -> RunReport {
        // The grant of the host the run reports as its own.
        let grant = inner.grants.get(&inner.host).cloned();
        if request.place.name.starts_with("preview/") {
            // A preview's command: one exit, never a check.
            return RunReport {
                detail: None,
                kept_out: Vec::new(),
                never_cached: Vec::new(),
                tasks: vec![TaskResult {
                    took_ms: None,
                    attempts: None,
                    tests: None,
                    task: "preview".into(),
                    hash: request.revision.to_string(),
                    outcome: if inner.preview_fails {
                        Outcome::Fail
                    } else {
                        Outcome::Pass
                    },
                    source: Source::Ran {
                        host: inner.host.clone(),
                    },
                    figures: Default::default(),
                }],
                executor: Enforced {
                    kind: "open".into(),
                    confined: false,
                    processors: None,
                    memory: None,
                    network: None,
                    docker: false,
                    grant: grant.clone(),
                },
                missing: Vec::new(),
                not_run: Vec::new(),
                dependencies: Vec::new(),
                failed_by: Vec::new(),
                timed_out: false,
                refusals_unread: None,
                refused: None,
            };
        }
        let tree = inner.commits[&request.revision].tree.clone();
        // A session's or a preview's command: its one check is the
        // command, which fails where a rule names it.
        if let Some(command) = request.command.clone() {
            let outcome = match inner
                .fail_rules
                .iter()
                .any(|(n, f)| *n == command && f(&tree))
            {
                true => Outcome::Fail,
                false => Outcome::Pass,
            };
            return RunReport {
                detail: None,
                kept_out: Vec::new(),
                never_cached: vec![command.clone()],
                tasks: vec![TaskResult {
                    took_ms: None,
                    attempts: None,
                    tests: None,
                    task: command,
                    hash: request.revision.to_string(),
                    outcome,
                    source: Source::Ran {
                        host: inner.host.clone(),
                    },
                    figures: Default::default(),
                }],
                executor: Enforced {
                    kind: "open".into(),
                    confined: false,
                    processors: None,
                    memory: None,
                    network: None,
                    docker: request.limits.docker,
                    grant: grant.clone(),
                },
                missing: Vec::new(),
                not_run: Vec::new(),
                dependencies: Vec::new(),
                failed_by: Vec::new(),
                timed_out: false,
                refusals_unread: None,
                refused: None,
            };
        }
        let one_command = inner.one_command.clone();
        let since = request
            .since
            .as_ref()
            .filter(|_| one_command.is_none())
            .map(|r| inner.commits[r].tree.clone());
        let wanted: Vec<TaskDef> = Self::given(inner, Some(&tree))
            .filter(|t| match &one_command {
                Some(command) => t.name == *command,
                None => {
                    inner.reported_too.contains(&t.name)
                        || request.required.iter().any(|q| Self::names(q, t))
                }
            })
            .cloned()
            .collect();
        let mut report = RunReport {
            detail: None,
            kept_out: Vec::new(),
            never_cached: Vec::new(),
            tasks: Vec::new(),
            // What the run was held to: the request's container engine, as
            // an executor that holds it reports it.
            executor: Enforced {
                kind: "open".into(),
                confined: false,
                processors: None,
                memory: None,
                network: None,
                docker: request.limits.docker,
                grant,
            },
            missing: Vec::new(),
            not_run: Vec::new(),
            dependencies: Vec::new(),
            failed_by: Vec::new(),
            timed_out: false,
            refusals_unread: None,
            refused: None,
        };
        // Ended at the limit with nothing observed and no test named.
        if inner.past_the_limit && request.limit.is_some() {
            report.timed_out = true;
            return report;
        }
        let names: Vec<String> = wanted.iter().map(|t| t.name.clone()).collect();
        let mut seen = BTreeMap::new();
        for t in wanted {
            if let Some(old) = &since {
                let prefixes = Self::read_prefixes(inner, &t);
                let changed = tree
                    .keys()
                    .chain(old.keys())
                    .filter(|p| prefixes.iter().any(|x| p.starts_with(x)))
                    .any(|p| tree.get(p) != old.get(p));
                if !changed && !request.always.contains(&t.name) {
                    continue;
                }
            }
            for name in std::iter::once(t.name.clone()).chain(Self::depends_closure(inner, &t.name))
            {
                if inner.tasks.iter().any(|d| d.name == name && d.never_cached)
                    && !report.never_cached.contains(&name)
                {
                    report.never_cached.push(name);
                }
            }
            if inner.skip.contains(&t.name) {
                report.missing.push(t.name.clone());
                continue;
            }
            if inner.kept_out.contains(&t.name) {
                report.missing.push(t.name.clone());
                report.kept_out.push(t.name.clone());
                continue;
            }
            if let Some(reason) = inner.cannot_run.get(&t.name) {
                report.not_run.push(NotRun {
                    task: t.name.clone(),
                    reason: reason.clone(),
                    key: None,
                    file: None,
                });
                continue;
            }
            if inner.hang.contains(&t.name) && request.limit.is_some() {
                report.missing.push(t.name.clone());
                report.timed_out = true;
                break;
            }
            // What it depends on runs first, and a failure among them
            // skips it: failed by those that ran and failed, or else not
            // run where one could not run.
            let mut by = Vec::new();
            let mut could = None;
            for d in Self::depends_closure(inner, &t.name) {
                match Self::observe(inner, request, &tree, &d, &mut seen) {
                    Seen::Ran(r) if r.outcome == Outcome::Fail => by.push(r),
                    Seen::NotRun(why) if could.is_none() => could = Some((d, why)),
                    _ => {}
                }
            }
            if !by.is_empty() {
                report.failed_by.push(sluice_seams::FailedBy {
                    task: t.name.clone(),
                    by: by.iter().map(|r| r.task.clone()).collect(),
                });
                for r in by {
                    if !names.contains(&r.task)
                        && !report.dependencies.iter().any(|x| x.task == r.task)
                    {
                        report.dependencies.push(r);
                    }
                }
                continue;
            }
            if let Some((d, why)) = could {
                report.not_run.push(NotRun {
                    task: t.name.clone(),
                    reason: format!("its dependency {d} could not run: {why}"),
                    key: None,
                    file: None,
                });
                continue;
            }
            match Self::observe(inner, request, &tree, &t.name, &mut seen) {
                Seen::Ran(r) => report.tasks.push(r),
                Seen::NotRun(reason) => report.not_run.push(NotRun {
                    task: t.name.clone(),
                    reason,
                    key: None,
                    file: None,
                }),
                Seen::Skipped => report.missing.push(t.name.clone()),
            }
        }
        let total: u64 = report.tasks.iter().filter_map(|t| t.took_ms).sum();
        if total > 0 {
            report.detail = Some(sluice_seams::RunDetail {
                took_ms: Some(total),
                estimate_ms: Some(total * 2),
                changed: Vec::new(),
            });
        }
        report
    }

    /// Every task `task` depends on, at any depth, each once, sorted.
    fn depends_closure(inner: &Inner, task: &str) -> Vec<String> {
        let mut out = BTreeSet::new();
        let mut next = vec![task.to_string()];
        while let Some(t) = next.pop() {
            for d in inner.depends.get(&t).into_iter().flatten() {
                if d != task && out.insert(d.clone()) {
                    next.push(d.clone());
                }
            }
        }
        out.into_iter().collect()
    }

    /// The tasks the revision whose tree is `tree` gives, and those of the
    /// whole world where it has none.
    fn given<'a>(inner: &'a Inner, tree: Option<&'a Tree>) -> impl Iterator<Item = &'a TaskDef> {
        inner.tasks.iter().filter(move |t| {
            !inner
                .drops
                .iter()
                .any(|(name, when)| *name == t.name && tree.is_some_and(|tree| when(tree)))
        })
    }

    /// Whether `task` is what the policy's `entry` names: itself, or one of
    /// the tasks its tag carries.
    fn names(entry: &str, task: &TaskDef) -> bool {
        match entry.strip_prefix('#') {
            Some(tag) => task.tags.contains(tag),
            None => entry == task.name,
        }
    }

    /// What the runner lists of `tree` for `listing`, asked of `whose` tree;
    /// one command is asked for no list.
    fn list(
        inner: &mut Inner,
        whose: String,
        tree: Option<&Tree>,
        listing: &Listing,
    ) -> Result<Listed> {
        let command = Setting::Text("command".into());
        if listing.tests.get("runner") == Some(&command) {
            return Ok(Listed::NotAsked);
        }
        inner.asked_lists.push((whose, listing.clone()));
        if let Some(why) = &inner.list_fails {
            return Err(StartFailed {
                step: StartFailed::RUNNER.into(),
                words: why.clone(),
            }
            .into());
        }
        let refused = inner
            .refuses_list
            .iter()
            .find(|(_, when)| tree.is_some_and(|tree| when(tree)));
        if let Some((words, _)) = refused {
            return Ok(Listed::Refused(words.clone()));
        }
        let given: Vec<&TaskDef> = Self::given(inner, tree).collect();
        let missing = listing.entries.iter();
        Ok(Listed::Given {
            missing: missing
                .filter(|entry| !given.iter().any(|t| Self::names(entry, t)))
                .cloned()
                .collect(),
        })
    }

    /// [`World::list`] of the revision `at`, which the runner reads in a
    /// checkout of it.
    fn list_at(inner: &mut Inner, at: &Rev, listing: &Listing) -> Result<Listed> {
        let tree = inner
            .commits
            .get(at)
            .map(|c| c.tree.clone())
            .ok_or_else(|| anyhow!("no commit {at}"))?;
        Self::list(inner, at.to_string(), Some(&tree), listing)
    }

    /// The paths a check reads: its own and those of every task it
    /// depends on.
    fn read_prefixes(inner: &Inner, t: &TaskDef) -> Vec<String> {
        let deps = Self::depends_closure(inner, &t.name);
        std::iter::once(t.prefix.clone())
            .chain(
                inner
                    .tasks
                    .iter()
                    .filter(|d| deps.contains(&d.name))
                    .map(|d| d.prefix.clone()),
            )
            .collect()
    }

    /// What a run makes of the task `name`, once a run however many
    /// checks depend on it: skipped where a task it depends on did not
    /// pass, not run where it cannot run, and otherwise run, or replayed
    /// where the run may and a pass of its key is kept.
    fn observe(
        inner: &mut Inner,
        request: &RunRequest,
        tree: &Tree,
        name: &str,
        seen: &mut BTreeMap<String, Seen>,
    ) -> Seen {
        if let Some(s) = seen.get(name) {
            return s.clone();
        }
        // A cycle ends here, as the runner refuses one.
        seen.insert(name.into(), Seen::Skipped);
        let deps = inner.depends.get(name).cloned().unwrap_or_default();
        let mut passed = true;
        for d in &deps {
            let s = Self::observe(inner, request, tree, d, seen);
            passed &= matches!(s, Seen::Ran(ref r) if r.outcome == Outcome::Pass);
        }
        let s = if !passed {
            Seen::Skipped
        } else if let Some(why) = inner.cannot_run.get(name) {
            Seen::NotRun(why.clone())
        } else {
            Seen::Ran(Self::run_task(inner, request, tree, name))
        };
        seen.insert(name.into(), s.clone());
        s
    }

    /// The task `name` run on `tree`: replayed where the run may and a pass
    /// of its key is kept, else its `flaky` script's next outcome, else a
    /// fail where a rule names it, else a pass.
    fn run_task(inner: &mut Inner, request: &RunRequest, tree: &Tree, name: &str) -> TaskResult {
        let t = inner
            .tasks
            .iter()
            .find(|t| t.name == name)
            .unwrap_or_else(|| panic!("{name} is no task the world defines"))
            .clone();
        let hash = Self::task_hash(&t, tree);
        let key = (t.name.clone(), hash.clone());
        let scripted = inner.flaky.get_mut(&t.name).and_then(|q| q.pop_front());
        if scripted.is_none() && inner.replays.contains(&t.name) {
            return TaskResult {
                took_ms: None,
                attempts: None,
                tests: None,
                task: t.name.clone(),
                hash,
                outcome: Outcome::Pass,
                source: Source::Replayed { from_run_at: None },
                figures: Default::default(),
            };
        }
        if scripted.is_none() && request.replay && !t.never_cached {
            if let Some(at) = inner.cache.get(&key) {
                return TaskResult {
                    took_ms: None,
                    attempts: None,
                    tests: None,
                    task: t.name.clone(),
                    hash,
                    outcome: Outcome::Pass,
                    source: Source::Replayed {
                        from_run_at: Some(at.clone()),
                    },
                    figures: Default::default(),
                };
            }
        }
        let outcome = match scripted {
            Some(o) => o,
            None if inner
                .fail_rules
                .iter()
                .any(|(n, f)| *n == t.name && f(tree)) =>
            {
                Outcome::Fail
            }
            None => Outcome::Pass,
        };
        // Like a content-keyed cache: only a pass is kept, none of a task
        // never cached, and nothing by a run that keeps no proof, whose
        // store holds neither.
        if outcome == Outcome::Pass && inner.no_proof.is_none() && !t.never_cached {
            let at = inner.now.to_rfc3339();
            inner.cache.insert(key, at);
        }
        inner.observed.push((t.name.clone(), hash.clone(), outcome));
        let took = inner.took.get(&t.name).copied();
        let tests = inner
            .scripted_tests
            .get_mut(&t.name)
            .and_then(|q| q.pop_front())
            .or_else(|| inner.standing_tests.get(&t.name).cloned());
        TaskResult {
            took_ms: took.map(|t| t.0),
            attempts: took.map(|t| t.1),
            tests,
            task: t.name.clone(),
            hash,
            outcome,
            source: Source::Ran {
                host: inner.host.clone(),
            },
            figures: inner.measured.get(&t.name).cloned().unwrap_or_default(),
        }
    }

    // -- the place ---------------------------------------------------------

    pub fn live_places(&self) -> Vec<String> {
        self.0.locked().places.keys().cloned().collect()
    }

    pub fn made_places(&self) -> Vec<String> {
        self.0.locked().made.clone()
    }

    /// Each session place released, with the `[tests] release` text of the
    /// policy it was released under, or `None` for its last run's.
    pub fn session_releases(&self) -> Vec<(String, Option<String>)> {
        self.0.locked().session_releases.clone()
    }

    /// Session places adopted and not yet released.
    pub fn adopted_places(&self) -> Vec<String> {
        self.0.locked().adopted.clone()
    }

    pub fn released_places(&self) -> Vec<String> {
        self.0.locked().released.clone()
    }

    /// The next release of a candidate's place fails and keeps the place,
    /// as a release command that fails does.
    pub fn fail_next_release(&self) {
        self.0.locked().fail_release = true;
    }

    /// `lines`, one JSON document per line, stand among the results, signed
    /// by the host's signer, with no event that says them.
    pub fn record_results(&self, lines: &[u8]) {
        let mut inner = self.0.locked();
        let counted = World::counted(&inner, lines).expect("result lines");
        inner.results.extend(counted);
    }

    /// `alive`, a host's sign of life, stands as its last.
    pub fn shows(&self, alive: Alive) {
        World::show(&mut self.0.locked(), alive);
    }

    /// The host does something in a store, so its connection stands.
    fn acts(inner: &mut Inner) {
        let now = inner.now;
        let seen = inner.acted.entry(inner.host.clone()).or_insert((now, now));
        seen.1 = now;
    }

    /// The world's time, as a clock that only goes on.
    fn since_epoch(inner: &Inner) -> std::time::Duration {
        std::time::Duration::from_secs(inner.now.timestamp().unsigned_abs())
    }

    fn show(inner: &mut Inner, alive: Alive) {
        let now = inner.now;
        let seen = inner.acted.entry(alive.host.clone()).or_insert((now, now));
        seen.1 = now;
        let n = inner.beats.get(&alive.host).map_or(0, |(n, _)| n + 1);
        inner.beats.insert(alive.host.clone(), (n, alive));
    }

    /// `lines` as a gate reads them back: signed by the host's signer, where
    /// it has one, and none that was signed with a key no policy lists.
    fn counted(inner: &Inner, lines: &[u8]) -> Result<Vec<u8>> {
        let Some(signer) = &inner.signer else {
            return Ok(lines.to_vec());
        };
        if inner.unlisted.contains(&inner.host) {
            return Ok(Vec::new());
        }
        let mut counted = Vec::new();
        for mut l in parse_lines::<ResultLine>(lines)? {
            if l.kind == ResultKind::Ran && inner.results_unread.contains(&l.task) {
                continue;
            }
            l.signer = Some(signer.clone());
            counted.extend(to_line(&l));
        }
        Ok(counted)
    }

    /// Those of `tasks` that declare outputs.
    fn making(inner: &Inner, tasks: &[String]) -> Vec<String> {
        let making = tasks.iter().filter(|t| inner.makes_files.contains(*t));
        making.cloned().collect()
    }

    /// `lines` as this host signs them. The payload holds the results that the
    /// gate reads, as hexadecimal digits, and a key that no policy lists signs
    /// none.
    fn signed(inner: &Inner, lines: &[u8]) -> Result<Signed> {
        let counted = World::counted(inner, lines)?;
        if let Some(task) = &inner.too_large {
            if parse_lines::<ResultLine>(lines)?
                .iter()
                .any(|l| l.task == *task)
            {
                let words = format!("the result of {task} is too large");
                return Err(sluice_seams::too_large::ResultTooLarge(words).into());
            }
        }
        let runs = inner.signer.iter().filter(|_| !counted.is_empty());
        let runs: Vec<SignedRun> = runs
            .map(|signer| SignedRun {
                signer: signer.clone(),
                payload_type: FAKE_RESULTS.into(),
                payload: counted.iter().map(|b| format!("{b:02x}")).collect(),
                signatures: vec![(None, "ZmFrZQ==".into())],
                material: None,
            })
            .collect();
        let counted = match runs.first() {
            Some(run) => payload_of(&run.payload),
            None => counted,
        };
        Ok(Signed { runs, counted })
    }

    /// The results of `run` stand, unless something asks that they are signed:
    /// then those stand that a signature bears out.
    fn record(inner: &mut Inner, branch: &str, run: OfRun) {
        let own = World::kept(inner, branch).starts_with("here@");
        if own || inner.signer.is_none() {
            inner.results.extend(run.lines.iter().flat_map(to_line));
        }
    }

    /// The signed results of the run `id` stand among the results once its end
    /// does, which says whether its files were pushed.
    fn join(inner: &mut Inner, id: &str) {
        let Some((signed, Some(ended))) = inner.signed_runs.get_mut(id) else {
            return;
        };
        for lines in std::mem::take(signed) {
            let lines = parse_lines(&lines).expect("result lines");
            let lines = results::of_signed(lines, ended);
            inner.results.extend(lines.iter().flat_map(to_line));
        }
    }

    /// Whether the store passes over one of `events`, which are of `line`.
    fn falls(inner: &Inner, line: &BranchLine, events: &[Event], files: &Brought) -> bool {
        let (mut line, mut numbers) = (line.clone(), inner.numbers.clone());
        let mut next = inner.next_id;
        events.iter().any(|event| {
            let place = EventPlace {
                client: &inner.host,
                number: &|id| numbers.get(id).copied(),
                next,
                files,
            };
            let counts = match event {
                Event::AgentRunFinished(_)
                | Event::BranchGatesChanged(_)
                | Event::SubmissionNumberingStarted(_) => true,
                Event::RunResultSigned(e) if e.claim_event_id.is_none() => true,
                _ => read(&mut line, event, place),
            };
            if let Event::WorkSubmitted(e) = event {
                if !numbers.contains_key(&e.submission_id) {
                    numbers.insert(e.submission_id.clone(), next);
                    next += 1;
                }
            }
            !counts
        })
    }

    /// `event`, which this host's copy of the store wrote, gets its place in
    /// the order and is read into `line`. False where it changes nothing.
    fn stands(inner: &mut Inner, line: &mut BranchLine, event: &Event, files: &Brought) -> bool {
        let client = inner.host.clone();
        // No gate reads the list for a check that was asked for.
        let of_a_combination = |id: &str| {
            let planned = line.doc.named.runs.get(id);
            planned.is_some_and(|run| line.candidate(&run.combination).is_some())
        };
        let on_the_list = match event {
            Event::RunFinished(e)
                if inner.head.as_ref() == Some(&line.branch) && of_a_combination(&e.run_id) =>
            {
                results::all_of(line, e)
            }
            _ => Vec::new(),
        };
        let run = match event {
            Event::RunFinished(e) => results::of_run(line, e, files),
            _ => None,
        };
        let counts = match event {
            // They are of no queue: each stands by itself.
            Event::AgentRunFinished(e) => {
                World::record(inner, &e.branch, results::of_agent(e, files));
                true
            }
            Event::RunResultSigned(e) if e.claim_event_id.is_none() => true,
            Event::BranchGatesChanged(_) | Event::SubmissionNumberingStarted(_) => true,
            _ => {
                let place = EventPlace {
                    client: &client,
                    number: &|id| inner.numbers.get(id).copied(),
                    next: inner.next_id,
                    files,
                };
                read(line, event, place)
            }
        };
        if let Event::WorkSubmitted(e) = event {
            if !inner.numbers.contains_key(&e.submission_id) {
                inner.numbers.insert(e.submission_id.clone(), inner.next_id);
                inner.next_id += 1;
            }
        }
        if !counts {
            return false;
        }
        let ended = match (event, &run) {
            (Event::RunFinished(e), Some(run)) => Some((&e.run_id, run.lines.clone())),
            (Event::AgentRunFinished(e), _) => Some((&e.run_id, results::of_agent(e, files).lines)),
            _ => None,
        };
        if let Some((id, lines)) = ended {
            inner.signed_runs.entry(id.clone()).or_default().1 = Some(lines);
            World::join(inner, id);
        }
        if let Some(run) = run {
            World::record(inner, &line.branch, run);
        }
        count_passes(&mut inner.quarantine, &on_the_list);
        match event {
            // A run that a forge signed is read by the results beside it.
            Event::RunResultSigned(e) if e.payload_type == FAKE_RESULTS => {
                let run = inner.signed_runs.entry(e.run_id.clone()).or_default();
                run.0.push(payload_of(&e.payload));
                World::join(inner, &e.run_id);
            }
            Event::ExternalCallStarted(e) => {
                inner.acts_begun.insert(e.call_id.clone());
            }
            _ => {}
        }
        true
    }

    /// Each log kept from here on is named in `folder`, where a test writes
    /// the file a reader opens.
    pub fn keeps_outputs_in(&self, folder: &str) {
        self.0.locked().outputs = Some(folder.into());
    }

    /// A kept log's text, by where the records seam said it is.
    pub fn kept_log(&self, at: &str) -> Option<String> {
        self.0.locked().logs.get(at).cloned()
    }

    /// Where each log the records seam kept is, in order.
    pub fn kept_logs(&self) -> Vec<String> {
        self.0.locked().logs.keys().cloned().collect()
    }

    /// Previews made and not yet released, as the place seam lists them.
    pub fn live_previews(&self) -> Vec<PreviewPlace> {
        self.0.locked().previews.values().cloned().collect()
    }

    /// Each preview released, and whether it was kept as failed.
    pub fn preview_releases(&self) -> Vec<(String, bool)> {
        self.0.locked().preview_releases.clone()
    }

    /// Preview commands started from now exit non-zero, or zero again.
    pub fn preview_fails(&self, fails: bool) {
        self.0.locked().preview_fails = fails;
    }

    /// A preview's record as an earlier sluice wrote it: no drive, no id
    /// and no up.
    pub fn earlier_preview(&self, name: &str) {
        if let Some(p) = self.0.locked().previews.get_mut(name) {
            p.drive = None;
            p.id = None;
            p.up = None;
        }
    }

    /// A preview's checkout is removed by hand, with nothing released.
    pub fn remove_preview_checkout(&self, name: &str) {
        if let Some(p) = self.0.locked().previews.get_mut(name) {
            p.gone = true;
        }
    }

    /// From now each preview's command prints `output`.
    pub fn preview_prints(&self, output: &str) {
        self.0.locked().preview_prints = Some(output.into());
    }

    /// From now the checkout of the preview `name` is locked, so that it
    /// can't be removed, or is no longer.
    pub fn lock_preview_checkout(&self, name: &str, locked: bool) {
        let held = &mut self.0.locked().locked_checkouts;
        match locked {
            true => held.insert(name.into()),
            false => held.remove(name),
        };
    }

    /// The release command of a preview does `first` from now.
    pub fn in_preview_release(&self, first: Arc<dyn Fn() + Send + Sync>) {
        self.0.locked().in_release = Some(first);
    }

    /// The host stops once in the next release of a preview, a panic, once
    /// what `at` names is gone.
    pub fn stop_in_release(&self, at: StopInRelease) {
        self.0.locked().stop_in_release = Some(at);
    }

    /// Every release from now fails, saying `message`; `None` lets them
    /// succeed again.
    pub fn release_fails(&self, message: Option<&str>) {
        self.0.locked().release_fails = message.map(str::to_string);
    }

    /// Each release of a candidate's place from now takes `takes` on the
    /// world's clock, as a release whose command ends what its checks
    /// started takes its time.
    pub fn release_takes(&self, takes: Span) {
        self.0.locked().release_takes = takes;
    }

    /// What a check left in the candidate's place `name` ignores its end from
    /// now, where `slowly`, and has ended otherwise.
    pub fn ends_slowly(&self, name: &str, slowly: bool) {
        let mut inner = self.0.locked();
        match slowly {
            true => inner.ends_slowly.insert(name.into()),
            false => inner.ends_slowly.remove(name),
        };
    }

    /// Each release of a candidate's place from now calls `first` before
    /// it, with the world free, so a test can hold a release under way.
    pub fn before_each_release(&self, first: Arc<dyn Fn() + Send + Sync>) {
        self.0.locked().before_release = Some(first);
    }

    /// Every removal of scratch no record names fails from now, saying
    /// `message`; `None` lets it succeed again.
    pub fn unnamed_scratch_fails(&self, message: Option<&str>) {
        self.0.locked().unnamed_scratch_fails = message.map(str::to_string);
    }

    /// Each removal of scratch no record names asked, with how many places
    /// were held then.
    pub fn unnamed_scratch_asks(&self) -> Vec<usize> {
        self.0.locked().unnamed_scratch_asks.clone()
    }

    /// The release of the place `name` fails from now, saying `message`;
    /// `None` lets it succeed again.
    pub fn place_release_fails(&self, name: &str, message: Option<&str>) {
        let mut inner = self.0.locked();
        match message {
            Some(m) => inner.place_release_fails.insert(name.into(), m.into()),
            None => inner.place_release_fails.remove(name),
        };
    }

    /// [`World::place_release_fails`], of the next place that is let go.
    pub fn next_place_release_fails(&self, message: &str) {
        self.0.locked().next_place_release_fails = Some(message.into());
    }

    /// A candidate's place's checkout is deleted by hand, with nothing
    /// released: its record stays.
    pub fn delete_checkout(&self, name: &str) {
        self.0.locked().deleted.insert(name.into());
    }

    /// Every release asked of the place seam, by place, in order.
    pub fn release_attempts(&self) -> Vec<String> {
        self.0.locked().release_attempts.clone()
    }

    /// The places freed with nothing run, in order.
    pub fn freed_places(&self) -> Vec<String> {
        self.0.locked().freed.clone()
    }

    /// Each place whose working copy was gone and whose stored release
    /// ran, in order: a release command run from what sluice held.
    pub fn gone_releases(&self) -> Vec<String> {
        self.0.locked().gone_releases.clone()
    }

    /// The runs of the place `name` stored no release command.
    pub fn stores_no_release(&self, name: &str) {
        self.0.locked().stored_none.insert(name.into());
    }

    // -- the driver --------------------------------------------------------

    /// A session's place holding `head`.
    pub fn session(&self, worktree: &str, agent: &str, head: &Rev) {
        self.0.locked().worktrees.insert(
            worktree.into(),
            Session {
                head: head.clone(),
                from: Submitter {
                    agent: agent.into(),
                    worktree: worktree.into(),
                    path: None,
                    head: None,
                    host: None,
                    session: None,
                },
                dirty: Vec::new(),
                detached: false,
            },
        );
    }

    /// `worktree`'s session is on no branch, as a detached worktree's
    /// is: it names no session's work.
    pub fn detach(&self, worktree: &str) {
        if let Some(s) = self.0.locked().worktrees.get_mut(worktree) {
            s.detached = true;
        }
    }

    /// From now, a submit by name runs in a session whose harness
    /// names `agent`, as `SLUICE_AGENT` does; `None` names the branch.
    pub fn harness_names(&self, agent: Option<&str>) {
        self.0.locked().harness_agent = agent.map(str::to_string);
    }

    /// A worktree has `branch` checked out, at the branch's tip; `None`
    /// detaches it.
    pub fn check_out(&self, worktree: &str, branch: Option<&str>) {
        let mut inner = self.0.locked();
        match branch {
            Some(b) => {
                let head = inner.refs.get(b).cloned().expect("a branch");
                inner.checked_out.insert(worktree.into(), (b.into(), head));
            }
            None => {
                inner.checked_out.remove(worktree);
            }
        }
    }

    /// How long the results log was when the session place `name`'s last
    /// result was kept.
    pub fn results_when_ran(&self, name: &str) -> Option<usize> {
        self.0.locked().results_when_ran.get(name).copied()
    }

    /// From now, reading the clock moves it on no more, as each read does
    /// until then: it goes by [`World::advance`] alone.
    pub fn stop_clock(&self) {
        self.0.locked().clock_stopped = true;
    }

    /// The clock moves on by `by`.
    pub fn advance(&self, by: Span) {
        self.0.locked().now += by;
    }

    /// The head `worktree` holds, as its `HEAD` names it; none for no
    /// worktree.
    pub fn head_of(&self, worktree: &str) -> Option<Rev> {
        self.0
            .locked()
            .worktrees
            .get(worktree)
            .map(|s| s.head.clone())
    }

    /// The session's worktree is removed, as its driver or a person
    /// removes it, with nothing released first.
    pub fn remove_worktree(&self, worktree: &str) {
        self.0.locked().worktrees.remove(worktree);
    }

    /// The session's place holds `paths` beyond its commits.
    pub fn dirty(&self, worktree: &str, paths: &[&str]) {
        self.0
            .locked()
            .worktrees
            .get_mut(worktree)
            .expect("a session's place")
            .dirty = paths.iter().map(|p| p.to_string()).collect();
    }

    /// The session's place is at `path`, the path its submissions name.
    pub fn at_path(&self, worktree: &str, path: &str) {
        self.0
            .locked()
            .worktrees
            .get_mut(worktree)
            .expect("a session's place")
            .from
            .path = Some(path.into());
    }

    /// The session's place at `worktree` is a pull request opened from
    /// `head`, as the pull-request driver records it: no path of its own.
    pub fn opened_from(&self, worktree: &str, head: &str) {
        self.0
            .locked()
            .worktrees
            .get_mut(worktree)
            .expect("a session's place")
            .from
            .head = Some(head.into());
    }

    /// The session's place records `session`, the name its driver gives
    /// the session that submits from it.
    pub fn in_session(&self, worktree: &str, session: &str) {
        self.0
            .locked()
            .worktrees
            .get_mut(worktree)
            .expect("a session's place")
            .from
            .session = Some(session.into());
    }

    /// `agent`'s sessions take no outcome from now: each notify is
    /// answered undelivered, and kept with [`World::undelivered`].
    pub fn not_delivering(&self, agent: &str) {
        self.0.locked().undelivering.insert(agent.into());
    }

    /// Every notification not delivered, in order.
    pub fn undelivered(&self) -> Vec<Notification> {
        self.0.locked().undelivered.clone()
    }

    /// The next notification is delivered and the process stops before
    /// it is confirmed.
    pub fn crash_after_next_notify(&self) {
        self.0.locked().crash_notify = true;
    }

    /// Every notification delivered, in order.
    pub fn delivered(&self) -> Vec<Notification> {
        self.0.locked().delivered.clone()
    }

    /// The notifications delivered to `agent`.
    pub fn delivered_to(&self, agent: &str) -> Vec<Notification> {
        self.delivered()
            .into_iter()
            .filter(|n| n.to.agent == agent)
            .collect()
    }

    // -- the deliveries of each drive's store ------------------------------

    /// `drive`'s store, kept by this host from now, with no event where it
    /// held none.
    pub fn keep_store(&self, drive: &str) {
        let mut inner = self.0.locked();
        let key = inner.store_key(drive);
        inner.stores.entry(key).or_default();
    }

    /// `drive`'s store syncs from now between every host of this world, as
    /// a drive that an account's `host.toml` names does: one store, the one
    /// this host kept for it where it kept one.
    pub fn sync_store(&self, drive: &str) {
        let mut inner = self.0.locked();
        let own = inner.store_key(drive);
        let store = inner.stores.remove(&own).unwrap_or_default();
        inner.synced.insert(drive.into());
        inner
            .stores
            .entry((String::new(), drive.into()))
            .or_insert(store);
    }

    /// `drive`'s store, synced from now with `other`, another host attached
    /// to the drive: an event either adds the other reads, numbered in one
    /// order. The store this host keeps for it is the one shared.
    pub fn share_store(&self, drive: &str, other: &World) {
        self.sync_store(drive);
        let store = self.0.locked().stores[&(String::new(), drive.to_string())].clone();
        let mut theirs = other.0.locked();
        theirs.synced.insert(drive.into());
        theirs.stores.insert((String::new(), drive.into()), store);
    }

    /// The cloud is `away` for `drive`'s store from now, so an event that a
    /// host adds is not settled, or it is back, and each is.
    pub fn store_cloud_away(&self, drive: &str, away: bool) {
        let inner = self.0.locked();
        let store = inner.stores[&inner.store_key(drive)].clone();
        drop(inner);
        let mut store = store.locked();
        store.settled = away.then_some(store.events.len());
    }

    /// `event` of the host `from` reaches `drive`'s store, before each event
    /// that is not settled yet, as a copy's rebase puts it.
    pub fn store_event_arrives(&self, drive: &str, from: &str, event: StoreEvent) {
        let inner = self.0.locked();
        let store = inner.stores[&inner.store_key(drive)].clone();
        drop(inner);
        let mut store = store.locked();
        let at = store.settled.unwrap_or(store.events.len());
        store.events.insert(at, (from.into(), event));
        store.settled = store.settled.map(|n| n + 1);
    }

    /// Each read of `drive`'s store fails from now with `words`, or, with
    /// `None`, reads again.
    pub fn fail_store_reads(&self, drive: &str, words: Option<&str>) {
        let mut inner = self.0.locked();
        match words {
            Some(words) => inner.store_read_fails.insert(drive.into(), words.into()),
            None => inner.store_read_fails.remove(drive),
        };
    }

    /// Each add to `drive`'s store fails from now with `words`, or, with
    /// `None`, adds again.
    pub fn fail_store_adds(&self, drive: &str, words: Option<&str>) {
        let mut inner = self.0.locked();
        match words {
            Some(words) => inner.store_add_fails.insert(drive.into(), words.into()),
            None => inner.store_add_fails.remove(drive),
        };
    }

    /// The delivery events of `drive`'s store, each with its number, read
    /// whatever reads are made to fail; none where this host keeps none.
    pub fn store_events(&self, drive: &str) -> Vec<NumberedEvent> {
        let inner = self.0.locked();
        let store = inner.stores.get(&inner.store_key(drive)).cloned();
        drop(inner);
        store.map_or_else(Vec::new, |store| numbered(&store.locked()))
    }

    /// Each line said on the host's log, in order.
    pub fn said(&self) -> Vec<String> {
        self.0.locked().said.clone()
    }

    // -- the records -------------------------------------------------------

    /// The next records write fails as if the process stopped.
    pub fn crash_next_write(&self) {
        self.0.locked().crash_writes += 1;
    }

    /// Another writer writes the records just before the next write.
    pub fn interfere_next_write(&self) {
        self.0.locked().interfere += 1;
    }

    /// Runs `then` once, before the next commit: what another process does
    /// between a command's reading and its write.
    pub fn before_commit(&self, then: impl FnOnce(&World) + Send + 'static) {
        self.0.locked().before_commit = Some(Box::new(then));
    }

    /// The next number the records give is `n`: a branch whose records are
    /// on its remote numbers from the remote's count and one in the host's
    /// own files from the host's, so two branches may hold one number.
    pub fn numbers_from(&self, n: u64) {
        self.0.locked().next_id = n;
    }

    /// Each event of a host's own store, by the host, in order.
    pub fn host_events(&self) -> Vec<(String, HostEvent)> {
        self.0.locked().host_events.clone()
    }

    /// A branch's record file as written, in the store this host
    /// reads it from.
    pub fn file(&self, branch: &str, path: &str) -> Option<String> {
        self.files(branch)
            .remove(path)
            .map(|b| String::from_utf8(b).expect("records are text"))
    }

    /// Every file of a branch's records, as written, in the store this
    /// host reads it from.
    pub fn files(&self, branch: &str) -> BTreeMap<String, Vec<u8>> {
        let inner = self.0.locked();
        let home = World::kept(&inner, branch);
        inner
            .lines
            .get(&(home, branch.to_string()))
            .map(|l| l.files.clone())
            .unwrap_or_default()
    }

    pub fn version(&self, branch: &str) -> u64 {
        let inner = self.0.locked();
        inner
            .lines
            .get(&(World::kept(&inner, branch), branch.to_string()))
            .map_or(0, |l| l.version)
    }

    /// `branch`'s record file `path` as another host wrote it, `bytes`
    /// whole, in the store this host reads it from: a write
    /// of its own, moving the version, as a host of another release writes
    /// records this one may not read.
    pub fn put_file(&self, branch: &str, path: &str, bytes: &[u8]) {
        let mut inner = self.0.locked();
        let home = World::kept(&inner, branch);
        let line = inner.lines.entry((home, branch.to_string())).or_default();
        line.files.insert(path.into(), bytes.to_vec());
        line.version += 1;
    }

    /// The session in `worktree` submits as made on `host`, as a
    /// session's driver names the host it ran on.
    pub fn from_host(&self, worktree: &str, host: &str) {
        let mut inner = self.0.locked();
        let session = inner
            .worktrees
            .get_mut(worktree)
            .unwrap_or_else(|| panic!("no session in {worktree}"));
        session.from.host = Some(host.into());
    }

    /// The store that holds `branch`'s queue, as this host reaches it: the
    /// drive's, by its remote's name, for a branch on a remote, which every
    /// host shares; the host's own for any other.
    fn kept(inner: &Inner, branch: &str) -> String {
        World::remote_of(inner, branch).unwrap_or_else(|| own_home(&inner.host))
    }

    /// The remote `branch` is on: put there by a test
    /// ([`World::on_remote`]), or, from its first record, named by the
    /// policy then at its head beside its signers.
    fn remote_of(inner: &Inner, branch: &str) -> Option<String> {
        const ORIGIN: &str = "origin";
        let holds = |home: String| inner.lines.contains_key(&(home, branch.to_string()));
        if inner.remote.contains_key(branch) || holds(ORIGIN.into()) {
            return Some(ORIGIN.into());
        }
        match holds(own_home(&inner.host)) {
            true => None,
            false => World::named_at_head(inner, branch),
        }
    }

    /// The remote the policy at `branch`'s head keeps its records on,
    /// signers and a `remote` named for it; `None` for the host's own
    /// files, or where no policy there reads.
    fn named_at_head(inner: &Inner, branch: &str) -> Option<String> {
        let tip = inner.refs.get(branch)?;
        let text = inner.commits.get(tip)?.tree.get(POLICY_PATH)?;
        let policy = sluice_core::policy::Policy::read(text.as_bytes()).ok()?;
        if policy.signers.is_empty() {
            return None;
        }
        policy.remote_of(branch).ok().flatten()
    }

    pub fn results_log(&self) -> String {
        String::from_utf8(self.0.locked().results.clone()).expect("records are text")
    }

    /// A session run on `worktree`, running, that holds `cost` of the
    /// host's room in place of the even share.
    pub fn session_run_costing(&self, worktree: &str, cost: Cost) {
        self.0.locked().session_costs.insert(worktree.into(), cost);
        self.session_run(worktree, true);
    }

    /// A session run on `worktree`, running or ended with its record
    /// left.
    pub fn session_run(&self, worktree: &str, running: bool) {
        let run = HostRun {
            worktree: worktree.into(),
            branch: String::new(),
            started: String::new(),
            command: None,
            tasks: Vec::new(),
        };
        self.0
            .locked()
            .sessions
            .insert(worktree.into(), (running, run));
    }

    /// A session run started on the host, as `sluice exec` records it.
    pub fn begin_host_run(&self, run: HostRun) {
        self.0
            .locked()
            .sessions
            .insert(run.worktree.clone(), (true, run));
    }

    /// `worktree`'s session run's tasks, as its `sluice exec` keeps them.
    pub fn session_tasks(&self, worktree: &str, tasks: &[TaskProgress]) {
        if let Some((_, r)) = self.0.locked().sessions.get_mut(worktree) {
            r.tasks = tasks.to_vec();
        }
    }

    /// `worktree`'s session run has ended; its record is left behind.
    pub fn kill_session(&self, worktree: &str) {
        if let Some((r, _)) = self.0.locked().sessions.get_mut(worktree) {
            *r = false;
        }
    }

    pub fn hold_lock(&self, branch: &str, held: bool) {
        let mut inner = self.0.locked();
        match held {
            true => inner.locks.insert(branch.into()),
            false => inner.locks.remove(branch),
        };
    }
}

// ---------------------------------------------------------------------------
// The five seams
// ---------------------------------------------------------------------------

pub struct FakeBranch(World);
pub struct FakeTests(World);
pub struct FakeCheckout(World);
pub struct FakeDriver(World);
pub struct FakeState(World);
#[derive(Clone)]
pub struct FakeClock(World);
/// The deliveries of the stores this host keeps, in memory.
pub struct FakeDeliveries(World);
/// The approvals this host reads, in memory: a test scripts the approvers
/// of each artifact in each drive, and a read that fails. With nothing
/// scripted, an artifact reads no approval. Each scripted approval is
/// approved at [`FakeApprovals::AT`] and signed [`FakeApprovals::SIGNATURE`].
pub struct FakeApprovals(World);
/// The repository's list of quarantined tests, in memory, as the store of
/// the drive `local` keeps it for the repository [`FakeQuarantine::REPOSITORY`]:
/// a test sets the list and reads it, and makes a read or an add fail; an
/// add applies its events as the store's table does.
pub struct FakeQuarantine(World);

impl FakeQuarantine {
    /// The repository the fake list is of.
    pub const REPOSITORY: &'static str = "acme/shop";

    /// The list holds `rows` alone from now.
    pub fn set(&self, rows: Vec<sluice_seams::QuarantineRow>) {
        self.0 .0.locked().quarantine = rows;
    }

    /// The list's rows as they stand.
    pub fn rows(&self) -> Vec<sluice_seams::QuarantineRow> {
        self.0 .0.locked().quarantine.clone()
    }

    /// Each event added to the list, in order.
    pub fn added(&self) -> Vec<sluice_seams::QuarantineEvent> {
        self.0 .0.locked().quarantine_added.clone()
    }

    /// Each read of the list fails from now with `why`, or, with `None`,
    /// reads again.
    pub fn unread(&self, why: Option<&str>) {
        self.0 .0.locked().quarantine_unread = why.map(str::to_string);
    }

    /// Each add to the list fails from now with `why`, or, with `None`,
    /// adds again.
    pub fn add_fails(&self, why: Option<&str>) {
        self.0 .0.locked().quarantine_add_fails = why.map(str::to_string);
    }

    /// Another host leads the default branch from now, or this one again.
    pub fn led_elsewhere(&self, elsewhere: bool) {
        self.0 .0.locked().quarantine_led_elsewhere = elsewhere;
    }
}

/// Counts the end of a run of the default branch on the list, as the store's
/// table counts it: one more pass of each quarantined test that a check's
/// result names among those that passed, and none for each that failed.
pub fn count_passes(
    rows: &mut [sluice_seams::QuarantineRow],
    results: &[v8::RunFinishedCheckResultsItem],
) {
    let quarantined = |r: &&mut sluice_seams::QuarantineRow| {
        r.state == sluice_seams::QuarantineState::Quarantined
    };
    for row in rows.iter_mut().filter(quarantined) {
        for r in results.iter().filter(|r| r.check == row.task) {
            if r.quarantined_tests_failed.contains(&row.test) {
                row.passes = 0;
            } else if r.quarantined_tests_passed.contains(&row.test) {
                row.passes += 1;
            }
        }
    }
}

/// `event` applied to `rows` as the store's table `quarantine` applies it:
/// a test found, or asked for, writes its row where none is and makes a
/// released row `flaky` with no passes; a quarantine sets a `flaky` row's; a
/// release closes a quarantined row.
pub fn apply_quarantine(
    rows: &mut Vec<sluice_seams::QuarantineRow>,
    event: &sluice_seams::QuarantineEvent,
) {
    use sluice_seams::{QuarantineEvent as E, QuarantineRow, QuarantineState as S};
    let at = |rows: &mut Vec<QuarantineRow>, task: &str, test: &str| {
        rows.iter().position(|r| r.task == task && r.test == test)
    };
    let mut listed = |task: &str, test: &str, branch: &str, combination: &str, found_at: &str| {
        let row = QuarantineRow {
            task: task.into(),
            test: test.into(),
            state: S::Flaky,
            branch: Some(branch.into()),
            combination: Some(combination.into()),
            found_at: found_at.into(),
            quarantined_at: None,
            approvers: Vec::new(),
            passes: 0,
            released_at: None,
            moved: false,
            cause: None,
        };
        match at(rows, task, test) {
            None => rows.push(row),
            Some(i) if rows[i].state == S::Released => rows[i] = row,
            Some(_) => {}
        }
    };
    match event {
        E::Flaky {
            task,
            test,
            branch,
            combination,
            found_at,
            ..
        } => listed(task, test, branch, combination, found_at),
        E::Requested {
            task,
            test,
            branch,
            combination,
            requested_at,
            ..
        } => listed(task, test, branch, combination, requested_at),
        E::Quarantined {
            task,
            test,
            approvals,
            quarantined_at,
            ..
        } => {
            let waits = |r: &QuarantineRow| r.moved || r.state == S::Flaky;
            if let Some(i) = at(rows, task, test).filter(|i| waits(&rows[*i])) {
                let r = &mut rows[i];
                r.moved = false;
                r.state = S::Quarantined;
                r.quarantined_at = Some(quarantined_at.clone());
                r.approvers = approvals.iter().map(|a| a.approver.clone()).collect();
                r.passes = 0;
            }
        }
        E::Released {
            task,
            test,
            passes,
            released_at,
            ..
        } => {
            if let Some(i) = at(rows, task, test).filter(|i| rows[*i].state == S::Quarantined) {
                let r = &mut rows[i];
                r.state = S::Released;
                r.passes = *passes;
                r.released_at = Some(released_at.clone());
            }
        }
    }
}

impl sluice_seams::Quarantine for FakeQuarantine {
    fn repository(&self) -> String {
        Self::REPOSITORY.into()
    }

    fn drive(&self) -> Result<String> {
        Ok("local".into())
    }

    fn default_branch(&self) -> Option<String> {
        self.0 .0.locked().head.clone()
    }

    fn leads(&self) -> Result<bool> {
        Ok(!self.0 .0.locked().quarantine_led_elsewhere)
    }

    fn list(&self) -> Result<Vec<sluice_seams::QuarantineRow>> {
        let inner = self.0 .0.locked();
        if let Some(why) = &inner.quarantine_unread {
            bail!("{why}");
        }
        Ok(inner.quarantine.clone())
    }

    fn add(&self, events: &[sluice_seams::QuarantineEvent]) -> Result<()> {
        let mut inner = self.0 .0.locked();
        if let Some(why) = &inner.quarantine_add_fails {
            bail!("sluice_local could not be written: {why}");
        }
        let mut rows = inner.quarantine.clone();
        for event in events {
            apply_quarantine(&mut rows, event);
        }
        inner.quarantine = rows;
        inner.quarantine_added.extend(events.iter().cloned());
        Ok(())
    }
}

impl FakeApprovals {
    /// When each scripted approval was approved.
    pub const AT: &'static str = "2026-12-14T09:30:00Z";

    /// The signature of each scripted approval, an armored SSH signature in
    /// form, which no key made.
    pub const SIGNATURE: &'static str =
        "-----BEGIN SSH SIGNATURE-----\nU1NIU0lHAAAAAQ==\n-----END SSH SIGNATURE-----\n";

    /// `approver` approves `artifact`, a full head or a list's entry, in
    /// `drive`'s store.
    pub fn approve(&self, drive: &str, artifact: &str, approver: &str) {
        self.0
             .0
            .locked()
            .approvals
            .entry((drive.into(), artifact.into()))
            .or_default()
            .push(Approval {
                artifact: artifact.into(),
                approver: approver.into(),
                at: Self::AT.into(),
                signature: Self::SIGNATURE.into(),
            });
    }

    /// Every approval of `artifact` in `drive`'s store is gone.
    pub fn withdraw(&self, drive: &str, artifact: &str) {
        self.0
             .0
            .locked()
            .approvals
            .remove(&(drive.into(), artifact.into()));
    }

    /// Each read fails from now with `why`, or, with `None`, reads again.
    pub fn unread(&self, why: Option<&str>) {
        self.0 .0.locked().approvals_unread = why.map(str::to_string);
    }

    /// Nothing reads approvals from now, as where a build binds no reader.
    pub fn unbound(&self) {
        self.unread(Some(NO_APPROVALS));
        self.0 .0.locked().approvals_unbound = true;
    }
}

impl Approvals for FakeApprovals {
    fn approvals(&self, drive: &str, artifact: &str) -> Result<Vec<Approval>> {
        let inner = self.0 .0.locked();
        if let Some(why) = &inner.approvals_unread {
            bail!("{why}");
        }
        Ok(inner
            .approvals
            .get(&(drive.into(), artifact.into()))
            .cloned()
            .unwrap_or_default())
    }

    fn reads(&self) -> bool {
        !self.0 .0.locked().approvals_unbound
    }
}

/// `events` numbered from 1 in their order.
fn numbered(store: &Stored) -> Vec<NumberedEvent> {
    let settled = store.settled.unwrap_or(store.events.len()) as u64;
    store
        .events
        .iter()
        .zip(1..)
        .map(|((host, event), number)| NumberedEvent {
            number,
            client: host.clone(),
            settled: number <= settled,
            event: event.clone(),
        })
        .collect()
}

/// A hold of one drive's deliveries, let go when dropped.
struct FakeHold {
    holds: Arc<(Mutex<BTreeSet<String>>, Condvar)>,
    drive: String,
}

impl Guard for FakeHold {}

impl Drop for FakeHold {
    fn drop(&mut self) {
        let (held, let_go) = &*self.holds;
        held.locked().remove(&self.drive);
        let_go.notify_all();
    }
}

impl Deliveries for FakeDeliveries {
    fn kept(&self) -> Result<Vec<String>> {
        let inner = self.0 .0.locked();
        let kept: BTreeSet<String> = inner
            .stores
            .keys()
            .filter(|(host, _)| host.is_empty() || *host == inner.host)
            .map(|(_, drive)| drive.clone())
            .collect();
        Ok(kept.into_iter().collect())
    }

    fn read(&self, drive: &str) -> Result<Vec<NumberedEvent>> {
        let inner = self.0 .0.locked();
        if let Some(words) = inner.store_read_fails.get(drive) {
            bail!("sluice_{drive} could not be read: {words}");
        }
        let store = inner.stores.get(&inner.store_key(drive)).cloned();
        drop(inner);
        Ok(store.map_or_else(Vec::new, |store| numbered(&store.locked())))
    }

    fn add(&self, drive: &str, events: &[StoreEvent]) -> Result<()> {
        let mut inner = self.0 .0.locked();
        if let Some(words) = inner.store_add_fails.get(drive) {
            bail!("sluice_{drive} could not be written: {words}");
        }
        let key = inner.store_key(drive);
        let store = inner.stores.entry(key).or_default().clone();
        let host = inner.host.clone();
        drop(inner);
        let events = events.iter().map(|e| (host.clone(), e.clone()));
        store.locked().events.extend(events);
        Ok(())
    }

    fn hold<'a>(&'a self, drive: &str) -> Box<dyn Guard + 'a> {
        let holds = self.0 .0.locked().delivery_holds.clone();
        {
            let (held, let_go) = &*holds;
            let mut held = held.locked();
            while held.contains(drive) {
                held = let_go
                    .wait(held)
                    .unwrap_or_else(std::sync::PoisonError::into_inner);
            }
            held.insert(drive.into());
        }
        Box::new(FakeHold {
            holds,
            drive: drive.into(),
        })
    }

    fn say(&self, line: &str) {
        self.0 .0.locked().said.push(line.into());
    }

    fn failed_at(&self, drive: &str, key: &str) -> Option<String> {
        let inner = self.0 .0.locked();
        let of = (inner.host.clone(), drive.into(), key.into());
        inner.deliveries_failed.get(&of).cloned()
    }

    fn note_failed(&self, drive: &str, key: &str, at: Option<&str>) {
        let mut inner = self.0 .0.locked();
        let of = (inner.host.clone(), drive.into(), key.into());
        match at {
            Some(at) => inner.deliveries_failed.insert(of, at.into()),
            None => inner.deliveries_failed.remove(&of),
        };
    }
}

impl Branch for FakeBranch {
    /// A branch kept on a remote is fetched: this host holds it as read
    /// from then.
    fn fetch(&self, branch: &str) -> Result<Option<Rev>> {
        if let Some(through) = self.0.through_for(branch) {
            through(&mut || self.0.call_remote(branch))?;
            return self.held(branch);
        }
        let mut inner = self.0 .0.locked();
        inner.revision_reads += 1;
        let branch = &World::read_as(&inner, branch);
        let key = (inner.host.clone(), branch.to_string());
        let on_remote = inner.remote.contains_key(branch);
        if on_remote {
            World::fetch(&mut inner);
        }
        if let Some(said) = inner
            .refused_branch
            .get(&key)
            .or_else(|| inner.refused_fetch.get(&key))
        {
            return Err(World::refused(format!("refs/heads/{branch}"), said));
        }
        let at = inner.refs.get(branch).cloned();
        if on_remote {
            World::bring(&mut inner, branch);
        }
        World::came_here(&mut inner, at.as_ref());
        Ok(at)
    }

    /// An act's ask of the remote `branch` is on: one call, counted as a
    /// fetch, that brings every branch kept on a remote to this host as
    /// the remote holds it; a refusal of `branch`'s reads refuses it, as
    /// [`FakeBranch::fetch`] is refused, and so does a refusal of its
    /// records, which the same call fetches.
    fn ask(&self, branch: &str) -> Result<()> {
        if let Some(through) = self.0.through_for(branch) {
            return through(&mut || self.0.call_remote(branch));
        }
        let mut inner = self.0 .0.locked();
        let on_remote = inner.remote.contains_key(branch);
        if on_remote {
            World::fetch(&mut inner);
        }
        if let Some(refused) = World::ask_refused(&inner, branch) {
            return Err(refused);
        }
        if !on_remote {
            return Ok(());
        }
        let on: Vec<String> = inner.remote.keys().cloned().collect();
        for b in on {
            World::bring(&mut inner, &b);
        }
        Ok(())
    }

    /// The ask of a round that waits on another host or system: an ask
    /// as [`FakeBranch::ask`] makes it, where this host's last call began
    /// `age` or more ago on the world's clock; otherwise nothing is
    /// counted, and a refusal of the ask answers it.
    fn ask_older(&self, branch: &str, age: std::time::Duration) -> Result<()> {
        {
            let inner = self.0 .0.locked();
            let age = Span::from_std(age).unwrap_or(Span::MAX);
            let young = inner
                .asked_at
                .get(&inner.host)
                .is_some_and(|at| inner.now - *at < age);
            if young && inner.remote.contains_key(branch) {
                return match World::ask_refused(&inner, branch) {
                    Some(refused) => Err(refused),
                    None => Ok(()),
                };
            }
        }
        self.ask(branch)
    }

    /// The remote asked as a pool's machine asks it, needing no branch to
    /// route by: one call, counted as a fetch, that brings every branch
    /// kept on a remote, every candidate and the records kept there, read
    /// from then on by a host that held nothing of them
    /// ([`World::holds_nothing_yet`]); a refusal of any such branch's
    /// reads or records refuses it.
    fn ask_every_remote(&self) -> Result<()> {
        let mut inner = self.0 .0.locked();
        World::fetch(&mut inner);
        let on: Vec<String> = inner.remote.keys().cloned().collect();
        if let Some(refused) = on.iter().find_map(|b| World::ask_refused(&inner, b)) {
            return Err(refused);
        }
        let host = inner.host.clone();
        for b in on {
            World::bring(&mut inner, &b);
        }
        let candidates: Vec<Rev> = inner.candidates.values().cloned().collect();
        for rev in candidates {
            inner.lacking.remove(&rev);
        }
        inner.holding_nothing.remove(&host);
        Ok(())
    }

    /// A branch kept on a remote as this host last fetched it, with no
    /// fetch; any other as [`FakeBranch::fetch`] reads it.
    fn held(&self, branch: &str) -> Result<Option<Rev>> {
        let mut inner = self.0 .0.locked();
        inner.revision_reads += 1;
        let branch = &World::read_as(&inner, branch);
        let key = (inner.host.clone(), branch.to_string());
        let at = match inner.remote.get(branch) {
            None => inner.refs.get(branch).cloned(),
            Some(start) => inner.fetched.get(&key).unwrap_or(start).clone(),
        };
        World::came_here(&mut inner, at.as_ref());
        Ok(at)
    }

    fn spelling(&self) -> Result<sluice_seams::Spelling> {
        Ok(self.0 .0.locked().spelling)
    }

    fn names(&self) -> Result<Vec<String>> {
        Ok(self.0 .0.locked().refs.keys().cloned().collect())
    }

    fn spelled(&self, branch: &str) -> Result<Option<String>> {
        let inner = self.0 .0.locked();
        let joined = |b: &&String| inner.spelling.same(b, branch);
        Ok(match inner.refs.contains_key(branch) {
            true => None,
            false => inner.refs.keys().find(joined).cloned(),
        })
    }

    /// A revision of the world the host was not made to lack, and one it
    /// made or fetched where hosts are apart.
    fn holds(&self, rev: &Rev) -> Result<bool> {
        let inner = self.0 .0.locked();
        Ok(inner.commits.contains_key(rev) && !World::lacks_here(&inner, rev))
    }

    /// A whole commit, a tag, a branch's name or a shortened commit. A tag
    /// is the remote's where the branch is kept on one, and the ask of it
    /// counts as a fetch.
    fn named(&self, branch: &str, revision: &str) -> Result<sluice_seams::Named> {
        let mut inner = self.0 .0.locked();
        if !inner.remote.contains_key(branch) {
            return Ok(World::named_by(&inner, &inner.host_tags, revision));
        }
        if !inner.commits.contains_key(&Rev::new(revision)) {
            inner.fetches += 1;
        }
        Ok(World::named_by(&inner, &inner.tags, revision))
    }

    /// [`FakeBranch::named`], a tag read from the hosts' own refs and
    /// nothing fetched.
    fn named_here(&self, _: &str, revision: &str) -> Result<sluice_seams::Named> {
        let inner = self.0 .0.locked();
        Ok(World::named_by(&inner, &inner.host_tags, revision))
    }

    fn shortened(&self, short: &str) -> Result<sluice_seams::Named> {
        Ok(World::begins_with(&self.0 .0.locked(), short))
    }

    fn copy(&self, branch: &str) -> Result<HostCopy> {
        let inner = self.0 .0.locked();
        Ok(
            match World::copy_here(&inner, &World::read_as(&inner, branch)) {
                Some(at) => HostCopy::At(at),
                None => HostCopy::Itself,
            },
        )
    }

    fn level(&self, branch: &str, expected: Option<&Rev>, to: &Rev) -> Result<Moved> {
        let mut inner = self.0 .0.locked();
        let Some(found) = World::copy_here(&inner, branch) else {
            bail!("{branch} is kept in this host's own refs, which have no copy of it to level");
        };
        if let Some((n, why)) = inner.level_fails.take() {
            if n > 1 {
                inner.level_fails = Some((n - 1, why.clone()));
            }
            if n > 0 {
                bail!("{why}");
            }
        }
        if found.as_ref() != expected {
            return Ok(Moved::Elsewhere(found));
        }
        let key = (inner.host.clone(), branch.to_string());
        inner.copies.insert(key, Some(to.clone()));
        inner.levels += 1;
        Ok(Moved::Moved)
    }

    fn read_file(&self, rev: &Rev, path: &str) -> Result<Option<Vec<u8>>> {
        *self
            .0
             .0
            .locked()
            .file_reads
            .entry(path.to_string())
            .or_default() += 1;
        let inner = self.0 .0.locked();
        let c = inner
            .commits
            .get(rev)
            .ok_or_else(|| anyhow!("no revision {rev}"))?;
        Ok(c.tree.get(path).map(|s| s.as_bytes().to_vec()))
    }

    /// A three-way merge per path, on the merge base of the two.
    fn form(&self, onto: &Rev, head: &Rev) -> Result<Formed> {
        let mut inner = self.0 .0.locked();
        let host = inner.host.clone();
        for rev in [onto, head] {
            if !World::held_by(&inner, &host, rev) {
                bail!("merging {head} onto {onto}: {rev} is not on {host}");
            }
        }
        inner.forms += 1;
        let fails = inner
            .form_fails
            .as_ref()
            .filter(|(at, rev, _)| rev == head && at.as_ref().is_none_or(|at| at == onto));
        if let Some((_, _, why)) = fails {
            bail!("merging {head} onto {onto}: {why}");
        }
        if World::merge_base(&inner, onto, head).is_none() {
            bail!("merging {head} onto {onto}: refusing to merge unrelated histories");
        }
        let tree = match World::merge_trees(&inner, onto, head) {
            Ok(tree) => tree,
            Err(paths) => return Ok(Formed::Conflict { paths }),
        };
        let rev = World::put_commit(
            &mut inner,
            tree,
            vec![onto.clone(), head.clone()],
            "candidate",
        );
        World::made_here(&mut inner, &rev);
        Ok(Formed::Revision(rev))
    }

    /// The merge [`Branch::form`] makes, from the fake's trees, with no
    /// commit put and no form counted.
    fn merges(&self, onto: &Rev, head: &Rev) -> Result<Merges> {
        let inner = self.0 .0.locked();
        if !inner.commits.contains_key(onto) || !inner.commits.contains_key(head) {
            bail!("no revision {onto} or {head}");
        }
        Ok(match World::merge_trees(&inner, onto, head) {
            Ok(tree) => Merges::Clean {
                changes: tree != inner.commits[onto].tree,
            },
            Err(paths) => Merges::Conflict { paths },
        })
    }

    /// The fake's own commits from `onto` back through its parents, each
    /// that `head` holds left out, that change one of `paths`, newest
    /// first: a commit changes a path where its file there differs from
    /// each parent's, so a merge that only brought a change in is passed
    /// over, as git's history simplification passes over it.
    fn contesting(
        &self,
        onto: &Rev,
        head: &Rev,
        paths: &[String],
        most: usize,
    ) -> Result<(Vec<ContestingCommit>, usize)> {
        let inner = self.0 .0.locked();
        if !inner.commits.contains_key(onto) || !inner.commits.contains_key(head) {
            bail!("no revision {onto} or {head}");
        }
        let held = World::ancestors(&inner, head);
        let mut lacked: Vec<Rev> = World::ancestors(&inner, onto)
            .into_iter()
            .filter(|r| !held.contains(r))
            .collect();
        lacked.sort_by_key(|r| std::cmp::Reverse(inner.commits[r].generation));
        let changes = |r: &Rev| {
            let c = &inner.commits[r];
            paths.iter().any(|p| {
                let here = c.tree.get(p);
                match c.parents.as_slice() {
                    [] => here.is_some(),
                    parents => parents.iter().all(|q| inner.commits[q].tree.get(p) != here),
                }
            })
        };
        let touched: Vec<Rev> = lacked.into_iter().filter(changes).collect();
        let more = touched.len().saturating_sub(most);
        let commits = touched
            .into_iter()
            .take(most)
            .map(|r| ContestingCommit {
                subject: inner.commits[&r]
                    .message
                    .lines()
                    .next()
                    .unwrap_or_default()
                    .to_string(),
                revision: r,
            })
            .collect();
        Ok((commits, more))
    }

    fn commit(&self, _: &str, c: &LandingCommit) -> Result<Rev> {
        let mut inner = self.0 .0.locked();
        let tree = inner.commits[&c.tree_of].tree.clone();
        let parents = vec![c.parent.clone(), c.head.clone()];
        let made = World::put_commit(&mut inner, tree, parents, &c.message);
        World::made_here(&mut inner, &made);
        Ok(made)
    }

    fn message(&self, rev: &Rev) -> Result<String> {
        let inner = self.0 .0.locked();
        let commit = inner.commits.get(rev);
        let commit = commit.ok_or_else(|| anyhow!("{rev} is no commit here"))?;
        Ok(commit.message.clone())
    }

    /// As a clone answers it: a `tip` that this host lacks cannot be read,
    /// and a `rev` that it lacks is in nothing read here.
    fn contains(&self, tip: &Rev, rev: &Rev) -> Result<bool> {
        let mut inner = self.0 .0.locked();
        inner.history_reads += 1;
        let inner = inner;
        let host = &inner.host;
        if !World::held_by(&inner, host, tip) {
            bail!("reading the history of {tip}: it is not on {host}");
        }
        Ok(World::held_by(&inner, host, rev) && World::ancestors(&inner, tip).contains(rev))
    }

    fn lacked(&self, onto: &Rev, head: &Rev) -> Result<Vec<Rev>> {
        let inner = self.0 .0.locked();
        let held = World::ancestors(&inner, onto);
        Ok(World::ancestors(&inner, head)
            .into_iter()
            .filter(|r| !held.contains(r))
            .collect())
    }

    fn merge_base(&self, a: &Rev, b: &Rev) -> Result<Option<Rev>> {
        let inner = self.0 .0.locked();
        if let Some(why) = &inner.merge_base_fails {
            bail!("{why}");
        }
        Ok(World::merge_base(&inner, a, b))
    }

    fn changed_in(&self, from: &Rev, to: &Rev, folder: &str) -> Result<Vec<String>> {
        Ok(World::changed_in(&self.0 .0.locked(), from, to, folder))
    }

    fn may_write_workflows(&self, _: &str) -> Result<Option<bool>> {
        Ok(self.0 .0.locked().says_workflows)
    }

    /// Down `tip`'s first parents to the oldest that holds `rev`.
    fn landed_by(&self, tip: &Rev, rev: &Rev) -> Result<Option<Rev>> {
        let inner = self.0 .0.locked();
        if !World::ancestors(&inner, tip).contains(rev) {
            return Ok(None);
        }
        let mut at = tip.clone();
        while at != *rev {
            match inner.commits[&at].parents.first() {
                Some(p) if World::ancestors(&inner, p).contains(rev) => at = p.clone(),
                _ => break,
            }
        }
        Ok(Some(at))
    }

    fn remote(&self, branch: &str) -> Result<Option<String>> {
        Ok(World::remote_of(&self.0 .0.locked(), branch))
    }

    /// The host's copy of the lead ref of a branch kept on a remote, as last
    /// fetched or moved, with no fetch; `None` for any other.
    fn lead(&self, branch: &str) -> Result<Option<Holder>> {
        let inner = self.0 .0.locked();
        let key = (inner.host.clone(), branch.to_string());
        Ok(inner.leads_held.get(&key).cloned().flatten())
    }

    /// The ref is read on the remote and written there in one step, and the
    /// host holds what it then names.
    fn take_lead(&self, branch: &str, by: &Holder, over: Over<'_>) -> Result<Taken> {
        let mut inner = self.0 .0.locked();
        if !inner.remote.contains_key(branch) {
            return Ok(Taken::Named);
        }
        if inner.crash == Some(Crash::BeforeLeadRef) {
            World::stops(&mut inner);
            bail!("crashed before {branch}'s lead ref was written");
        }
        let key = (inner.host.clone(), branch.to_string());
        if inner.lead_refused.contains(&inner.host) {
            return Ok(Taken::Refused("the ref is protected".into()));
        }
        let found = inner.leads.get(branch).cloned();
        inner.leads_held.insert(key.clone(), found.clone());
        if let Some(lead) = found {
            if lead == *by {
                return Ok(Taken::Named);
            }
            if !over.allows(&lead, by) {
                return Ok(Taken::Held(lead));
            }
            if lead.take >= by.take {
                match over {
                    Over::Store(_) => return Ok(Taken::Held(lead)),
                    Over::Shown(_) => bail!(
                        "{branch}'s lead ref names take {} of {}, and take {} of {} is not above it",
                        lead.take,
                        lead.host,
                        by.take,
                        by.host
                    ),
                }
            }
        }
        inner.leads.insert(branch.into(), by.clone());
        if inner.crash == Some(Crash::AfterLeadRef) {
            World::stops(&mut inner);
            bail!("crashed after {branch}'s lead ref was written");
        }
        inner.leads_held.insert(key, Some(by.clone()));
        Ok(Taken::Named)
    }

    /// On a remote, the branch and its lead ref are checked and moved in one
    /// step; a branch in the host's own refs is moved alone.
    fn move_to(&self, branch: &str, by: &Holder, expected: &Rev, to: &Rev) -> Result<Landed> {
        let then = self.0 .0.locked().before_move.take();
        if let Some(then) = then {
            then(&self.0);
        }
        let mut inner = self.0 .0.locked();
        if inner.crash == Some(Crash::BeforeMove) {
            World::stops(&mut inner);
            bail!("crashed before moving {branch}");
        }
        let pushed = match World::push(&mut inner, branch, by, expected, Some(to)) {
            Push::Goes(pushed) => pushed,
            Push::Ends(landed) => return Ok(landed),
        };
        // A host pushes no commit that its own clone lacks.
        if World::lacks_here(&inner, to) {
            let host = &inner.host;
            bail!("pushing {to} to {branch}: {to} is not on {host}");
        }
        // The forge refuses the move, the branch where it was expected.
        let refused = inner.forge_refuses.get(branch).cloned();
        if let Some(words) = refused.or_else(|| World::workflow_barred(&inner, expected, to)) {
            inner.refusals_of_moves.push(branch.to_string());
            return Ok(Landed::Refused(words));
        }
        inner.refs.insert(branch.into(), to.clone());
        inner.moves.push(MoveRecord {
            branch: branch.into(),
            from: expected.clone(),
            to: to.clone(),
        });
        let landed = World::pushed(&mut inner, branch, pushed);
        if inner.crash == Some(Crash::AfterMove) {
            World::stops(&mut inner);
            bail!("crashed after moving {branch}");
        }
        Ok(landed)
    }

    fn make(&self, branch: &str, at: &Rev) -> Result<Moved> {
        let mut inner = self.0 .0.locked();
        if let Some(found) = inner.refs.get(branch) {
            return Ok(Moved::Elsewhere(Some(found.clone())));
        }
        inner.refs.insert(branch.into(), at.clone());
        Ok(Moved::Moved)
    }

    /// A branch kept on a remote takes its lead ref with it, in one step;
    /// one that nobody leads goes alone.
    fn remove(&self, branch: &str, by: &Holder, expected: &Rev) -> Result<Landed> {
        let mut inner = self.0 .0.locked();
        let pushed = match World::push(&mut inner, branch, by, expected, None) {
            Push::Goes(pushed) => pushed,
            Push::Ends(landed) => return Ok(landed),
        };
        inner.refs.remove(branch);
        inner.leads.remove(branch);
        let landed = World::pushed(&mut inner, branch, pushed);
        if inner.crash == Some(Crash::AfterMove) {
            World::stops(&mut inner);
            bail!("crashed after removing {branch}");
        }
        Ok(landed)
    }

    /// A branch kept on a remote stands there under its new name, and this
    /// host's copy of it moves with it.
    fn set_aside(&self, branch: &str, to: &str, by: &Holder, expected: &Rev) -> Result<Landed> {
        let mut inner = self.0 .0.locked();
        if inner.crash == Some(Crash::BeforeMove) {
            World::stops(&mut inner);
            bail!("crashed before moving {branch} aside");
        }
        if inner.refs.contains_key(to) {
            bail!("{to} is there already");
        }
        let pushed = match World::push(&mut inner, branch, by, expected, None) {
            Push::Goes(pushed) => pushed,
            Push::Ends(landed) => return Ok(landed),
        };
        inner.refs.remove(branch);
        inner.leads.remove(branch);
        inner.refs.insert(to.into(), expected.clone());
        if let Some(copy) = World::copy_here(&inner, branch) {
            let host = inner.host.clone();
            inner.copies.insert((host.clone(), branch.into()), None);
            inner.copies.insert((host, to.into()), copy);
            inner.remote.insert(to.into(), None);
            World::bring(&mut inner, to);
        }
        let landed = World::pushed(&mut inner, branch, pushed);
        if inner.crash == Some(Crash::AfterMove) {
            World::stops(&mut inner);
            bail!("crashed after moving {branch} aside");
        }
        Ok(landed)
    }
}

/// Where a move or a removal of a branch stands once its leases are read.
enum Push {
    /// Each lease holds, and the branch moves: how its answer is lost, where
    /// a test loses it.
    Goes(Option<Unread>),
    /// Nothing moves, and this is its answer.
    Ends(Landed),
}

impl World {
    /// The leases of a push of `branch` from `expected` to `to` as `by`: its
    /// lead ref's, where it is kept on a remote, and its own. A host that
    /// holds the ref as naming another reads it again, and one that then
    /// does not lead sends nothing.
    fn push(
        inner: &mut Inner,
        branch: &str,
        by: &Holder,
        expected: &Rev,
        to: Option<&Rev>,
    ) -> Push {
        let on_remote = inner.remote.contains_key(branch);
        let mut unread = None;
        if on_remote {
            let key = (inner.host.clone(), branch.to_string());
            let mut held = inner.leads_held.get(&key).cloned().flatten();
            if held.as_ref() != Some(by) {
                held = inner.leads.get(branch).cloned();
                inner.leads_held.insert(key, held.clone());
            }
            let leads = match &held {
                Some(lead) => lead == by,
                None => to.is_none(),
            };
            if !leads {
                return Push::Ends(Landed::Lost(held));
            }
            inner.pushes.push(PushRecord {
                branch: branch.into(),
                by: by.clone(),
                from: expected.clone(),
                to: to.cloned(),
            });
            unread = inner.unread.take();
            if unread == Some(Unread::Lost) {
                return Push::Ends(Landed::Unanswered("the push went unanswered".into()));
            }
            let now = inner.leads.get(branch).cloned();
            if now != held {
                World::bring(inner, branch);
                return Push::Ends(Landed::Lost(now));
            }
        }
        let found = inner.refs.get(branch).cloned();
        if found.as_ref() != Some(expected) {
            if on_remote {
                World::bring(inner, branch);
            }
            return Push::Ends(Landed::Elsewhere(found));
        }
        Push::Goes(unread)
    }

    /// The answer of a push that moved `branch`: what the remote took is
    /// what this host holds of it, unless the answer was lost.
    fn pushed(inner: &mut Inner, branch: &str, unread: Option<Unread>) -> Landed {
        if unread.is_some() {
            return Landed::Unanswered("the push went unanswered".into());
        }
        if inner.remote.contains_key(branch) {
            World::bring(inner, branch);
        }
        Landed::Moved
    }
}

impl FakeTests {
    /// `task` depends on `dependency`, a task the world defines
    /// (`World::task`), which a run runs first, as moon does: under its own
    /// key, fail rules, `flaky` script and `cannot_run`. Where it ran and
    /// failed, the run skips `task`, which is failed by it, and reports the
    /// dependency's result in `dependencies` unless it is itself a check of
    /// the run; where it could not run, `task` is not run, saying so in the
    /// dependency's words. Its log is its own, as any task's is. A check
    /// reads the paths of the tasks it depends on as its own.
    pub fn depends_on(&self, task: &str, dependency: &str) {
        let mut inner = self.0 .0.locked();
        let deps = inner.depends.entry(task.into()).or_default();
        if !deps.iter().any(|d| d == dependency) {
            deps.push(dependency.into());
        }
    }

    /// Every equip the check seam was asked, in order.
    pub fn equips(&self) -> Vec<Equip> {
        self.0 .0.locked().equips.clone()
    }

    /// Each equip from now answers `steps`, as they ran; none by default.
    pub fn equip_answers(&self, steps: &[EquipStep]) {
        self.0 .0.locked().equip_steps = steps.to_vec();
    }

    /// The host's allocation and its even share: as a test gives them, or
    /// `host_limit` runs of four cores each, or no bound; none on a host
    /// with no room for a run of its own.
    fn allocation(inner: &Inner) -> (Cost, usize) {
        let (allocation, max) = match (inner.allocation, inner.host_limit) {
            (Some(given), _) => given,
            (None, Some(n)) => (
                Cost {
                    cores: n.saturating_mul(4),
                    memory: u64::MAX,
                },
                n,
            ),
            (None, None) => (
                Cost {
                    cores: usize::MAX,
                    memory: u64::MAX,
                },
                usize::MAX,
            ),
        };
        let share = sluice_core::costs::even_share(allocation.cores, max);
        match inner.full.contains(&inner.host) {
            true => (Cost::default(), share),
            false => (allocation, share),
        }
    }

    /// What the host's runs hold: the submissions' runs it started that
    /// still go at their costs, the parts held, and other repositories'
    /// runs and the session runs at the even share, or a session run at
    /// the cost a test gave it.
    fn holds(inner: &Inner) -> Cost {
        let (queue, sessions) = FakeTests::holds_by_kind(inner);
        queue.plus(&sessions)
    }

    /// [`FakeTests::holds`] by kind: the submissions' runs, other
    /// repositories' and the parts held among them; and the session runs.
    fn holds_by_kind(inner: &Inner) -> (Cost, Cost) {
        let (_, share) = FakeTests::allocation(inner);
        let even = |n: usize| Cost {
            cores: n.saturating_mul(share),
            memory: 0,
        };
        let own = inner
            .runs
            .iter()
            .filter(|r| r.live() && r.queue() && r.host == inner.host)
            .fold(Cost::default(), |sum, r| sum.plus(&r.cost));
        let queue = own
            .plus(&even(
                inner.other_runs.get(&inner.host).copied().unwrap_or(0),
            ))
            .plus(
                &inner
                    .part_costs
                    .get(&inner.host)
                    .copied()
                    .unwrap_or_default(),
            );
        let sessions = inner.sessions.iter().filter(|(_, (r, _))| *r).fold(
            Cost::default(),
            |sum, (worktree, _)| {
                sum.plus(
                    &inner
                        .session_costs
                        .get(worktree)
                        .copied()
                        .unwrap_or_else(|| even(1)),
                )
            },
        );
        (queue, sessions)
    }

    /// The host's count: the submissions' runs it started that still go,
    /// other repositories' runs on it, and the session runs.
    fn count(inner: &Inner) -> Running {
        let own = inner
            .runs
            .iter()
            .filter(|r| r.live() && r.queue() && r.host == inner.host)
            .count();
        let parts = |kind| {
            inner
                .parts
                .get(&(inner.host.clone(), kind))
                .copied()
                .unwrap_or(0)
        };
        Running {
            queue: own
                + inner.other_runs.get(&inner.host).copied().unwrap_or(0)
                + parts(RunKind::Queue),
            sessions: inner.sessions.values().filter(|(r, _)| *r).count() + parts(RunKind::Session),
        }
    }
}

/// A part of the fakes' host's bound: counted while it is held, and
/// given back when it is dropped unstarted. A start that takes it moves
/// its room to the run it starts.
struct FakePart {
    world: std::sync::Weak<Mutex<Inner>>,
    host: String,
    kind: RunKind,
    cost: Cost,
    /// Taken by a start, which counted it out itself.
    spent: bool,
}

impl FakePart {
    fn give_back(inner: &mut Inner, host: &str, kind: RunKind, cost: Cost) {
        if let Some(n) = inner.parts.get_mut(&(host.to_string(), kind)) {
            *n = n.saturating_sub(1);
        }
        if let Some(held) = inner.part_costs.get_mut(host) {
            *held = held.less(&cost);
        }
    }
}

impl Drop for FakePart {
    fn drop(&mut self) {
        if self.spent {
            return;
        }
        if let Some(world) = self.world.upgrade() {
            if let Ok(mut inner) = world.try_lock() {
                FakePart::give_back(&mut inner, &self.host, self.kind, self.cost);
            }
        }
    }
}

impl FakeTests {
    /// The run's output, `<run> printed`, and each task's own, unless the
    /// world says it printed nothing of its own; nothing for a run whose
    /// folder is gone.
    fn logs_by(&self, run: &RunHandle, tasks: &[String], whole: bool) -> Result<RunLogs> {
        let inner = self.0 .0.locked();
        let gone = run
            .0
            .strip_prefix("run-")
            .and_then(|n| n.parse::<usize>().ok())
            .and_then(|n| inner.runs.get(n))
            .is_some_and(|r| r.gone);
        if gone {
            return Ok(RunLogs::default());
        }
        Ok(RunLogs {
            run: Some(format!("{} printed\n", run.0)),
            tasks: tasks
                .iter()
                .filter(|t| !inner.silent.contains(*t))
                .map(|t| TaskLog {
                    task: t.clone(),
                    text: match &inner.preview_prints {
                        Some(output) if whole => output.clone(),
                        Some(output) => sluice_seams::log_tail(output.as_bytes()),
                        None => format!("{t} failed in {}\n", run.0),
                    },
                })
                .collect(),
        })
    }
}

impl FakeTests {
    /// A part at `cost` on the host's allocation while what the parts held
    /// and the runs going on the host hold, other repositories' and
    /// sessions' among them, with it, fit the allocation.
    fn hold_part(&self, kind: RunKind, cost: &DeclaredCost) -> Result<Option<Part>> {
        let mut inner = self.0 .0.locked();
        if std::mem::take(&mut inner.refuse_hold) || inner.drained.contains(&inner.host) {
            return Ok(None);
        }
        let (allocation, share) = FakeTests::allocation(&inner);
        let cost = sluice_core::costs::resolve(cost, &allocation, share);
        let host = inner.host.clone();
        // A combination's run refused is owed the next room, which an asked
        // run never takes.
        if kind == RunKind::Asked && inner.queue_waits.contains(&host) {
            return Ok(None);
        }
        let fits = FakeTests::holds(&inner).plus(&cost).fits(&allocation);
        if kind == RunKind::Queue {
            match fits {
                true => inner.queue_waits.remove(&host),
                false => inner.queue_waits.insert(host.clone()),
            };
        }
        if !fits {
            return Ok(None);
        }
        *inner.parts.entry((host.clone(), kind)).or_default() += 1;
        let held = inner.part_costs.entry(host.clone()).or_default();
        *held = held.plus(&cost);
        inner.holds.push(kind);
        inner.hold_costs.push(cost);
        Ok(Some(Part::new(
            kind,
            cost,
            FakePart {
                world: Arc::downgrade(&self.0 .0),
                host,
                kind,
                cost,
                spent: false,
            },
        )))
    }
}

impl Tests for FakeTests {
    fn start(&self, request: &RunRequest, part: Part) -> Result<RunHandle> {
        // The part's room moves to the run, or back to the host where the
        // start fails: either way it is held no longer.
        let cost = part.cost();
        let mut part = part.take::<FakePart>().ok();
        let mut inner = self.0 .0.locked();
        if let Some(p) = part.as_mut() {
            FakePart::give_back(&mut inner, &p.host, p.kind, p.cost);
            p.spent = true;
        }
        let held = inner
            .places
            .get(&request.place.name)
            .ok_or_else(|| anyhow!("no place {}", request.place.name))?;
        // The place holds exactly the revision the run is for.
        if *held != request.revision {
            bail!(
                "place {} holds {held} not {}",
                request.place.name,
                request.revision
            );
        }
        // The fake is an open executor, which holds no memory or
        // network limit.
        if let Some(k) = request.limits.executor.as_deref().filter(|k| *k != "open") {
            bail!("the fake executor is open, not {k}");
        }
        if request.limits.memory.is_some() && !inner.holds_memory.contains(&inner.host) {
            bail!("the open executor cannot hold a memory limit");
        }
        if matches!(
            request.limits.network,
            Some(Network::Denied | Network::Localhost)
        ) {
            bail!("the open executor cannot keep a run off the network");
        }
        // Its room was held by its part; a part the host no longer
        // honours is refused before anything of the run runs.
        if std::mem::take(&mut inner.refuse_start) {
            return Err(AtBound.into());
        }
        if std::mem::take(&mut inner.crash_start) {
            World::stops(&mut inner);
            bail!("crashed before starting a run in {}", request.place.name);
        }
        if let Some(words) = &inner.start_fails {
            return Err(StartFailed {
                step: StartFailed::EQUIP.into(),
                words: words.clone(),
            }
            .into());
        }
        // The tree's own list, read once its checkout is equipped.
        if let Some(listing) = &request.listing {
            let listed = World::list_at(&mut inner, &request.revision, listing)?;
            if let Some(refused) = listed.refused() {
                return Err(refused.into());
            }
        }
        if inner.unanswered_starts > 0 {
            inner.unanswered_starts -= 1;
            return Err(Unanswered(format!(
                "starting a run in {}: 503 Service Unavailable",
                request.place.name
            ))
            .into());
        }
        let complete = !inner.hold;
        let host = inner.host.clone();
        let nix_system = inner.nix_systems.get(&host).cloned();
        let live = inner.places.keys().cloned().collect();
        inner.live_at_start.push((request.place.name.clone(), live));
        let started = inner.now.to_rfc3339_opts(chrono::SecondsFormat::Secs, true);
        let clone = inner.clone.clone();
        inner.runs.push(RunState {
            request: request.clone(),
            host,
            clone,
            nix_system,
            complete,
            lost: false,
            host_ended: false,
            gone: false,
            killed: false,
            report: None,
            started,
            cost,
        });
        let run = RunHandle(format!("run-{}", inner.runs.len() - 1));
        if inner.crash == Some(Crash::AfterStart) {
            World::stops(&mut inner);
            return Err(Stopped(format!(
                "crashed after starting a run in {}",
                request.place.name
            ))
            .into());
        }
        Ok(run)
    }

    /// The last run this host started in the checkout, as the
    /// supervisor's files would say, and its own start.
    fn found(&self, place: &str) -> Result<Option<sluice_seams::Found>> {
        let inner = self.0 .0.locked();
        Ok(inner
            .runs
            .iter()
            .enumerate()
            .rev()
            .find(|(_, r)| r.request.place.name == place && r.host == inner.host)
            .filter(|(_, r)| r.clone == inner.clone)
            .map(|(n, r)| sluice_seams::Found {
                run: RunHandle(format!("run-{n}")),
                since: r.started.clone(),
            }))
    }

    fn held_in(&self, place: &str, clones: &[std::path::PathBuf]) -> Result<bool> {
        let inner = self.0 .0.locked();
        let run = inner.runs.iter().rev();
        let run = run.filter(|r| r.host == inner.host && r.request.place.name == place);
        let mut has = run.map(|r| &r.clone).chain(inner.place_clone.get(place));
        Ok(has.any(|clone| clones.contains(clone)))
    }

    fn lost_with_its_host(&self, run: &RunHandle) -> Result<bool> {
        let inner = self.0 .0.locked();
        let n = run.0.strip_prefix("run-").and_then(|n| n.parse().ok());
        let run = n.and_then(|n: usize| inner.runs.get(n));
        Ok(run.is_some_and(|r| r.host_ended))
    }

    fn progress(&self, run: &RunHandle) -> Result<Progress> {
        let mut inner = self.0 .0.locked();
        // One that goes by its place has no files.
        if inner.places.contains_key(&run.0) || run.0.starts_with("sluice/try/") {
            return Ok(Progress::Lost);
        }
        let n: usize = run
            .0
            .strip_prefix("run-")
            .and_then(|n| n.parse().ok())
            .ok_or_else(|| anyhow!("no run {}", run.0))?;
        let r = inner
            .runs
            .get(n)
            .ok_or_else(|| anyhow!("no run {}", run.0))?
            .clone();
        if r.lost || r.killed {
            return Ok(Progress::Lost);
        }
        // A run still going is never finished, whatever of it there is
        // to read.
        if !r.complete {
            return Ok(Progress::Running);
        }
        if let Some(report) = r.report {
            return Ok(Progress::Finished(report));
        }
        let report = World::evaluate(&mut inner, &r.request);
        inner.runs[n].report = Some(report.clone());
        Ok(Progress::Finished(report))
    }

    fn unmet(&self, limits: &sluice_seams::Limits) -> Result<Option<String>> {
        let mut inner = self.0 .0.locked();
        let host = inner.host.clone();
        // A limit the executor cannot hold, before any engine.
        if limits.memory.is_some() {
            if let Some(why) = inner.memory_unmet.get(&host) {
                return Ok(Some(why.clone()));
            }
        }
        if let Some(why) = inner.unheld.get(&host) {
            return Ok(Some(why.clone()));
        }
        if !limits.docker {
            return Ok(None);
        }
        inner.looks.push(host.clone());
        Ok(inner.unmet.get(&host).cloned())
    }

    /// As the check profile reads the link Nix keeps, the system the run
    /// noted as it started against the one its host runs now, in the
    /// profile's words.
    fn switched(&self, run: &RunHandle) -> Result<Option<String>> {
        let mut inner = self.0 .0.locked();
        let host = inner.host.clone();
        inner.system_looks.push(host.clone());
        let began = run
            .0
            .strip_prefix("run-")
            .and_then(|n| n.parse::<usize>().ok())
            .and_then(|n| inner.runs.get(n))
            .ok_or_else(|| anyhow!("no run {}", run.0))?
            .nix_system
            .clone();
        Ok(match (began, inner.nix_systems.get(&host)) {
            (Some(from), Some(to)) if from != *to => Some(format!(
                "the host's system was switched during the run, from {from} to {to}"
            )),
            _ => None,
        })
    }

    /// What the host's executor reports refusing the run, as the world
    /// says, each ask counted.
    fn refused(&self, _: &RunHandle) -> Result<sluice_seams::Refusals> {
        let mut inner = self.0 .0.locked();
        let host = inner.host.clone();
        inner.refusal_looks.push(host.clone());
        Ok(
            match (inner.refusals_unread.get(&host), inner.refuses.get(&host)) {
                (Some(why), _) => sluice_seams::Refusals::Unread(why.clone()),
                (None, Some(words)) => sluice_seams::Refusals::Refused(words.clone()),
                (None, None) => sluice_seams::Refusals::None,
            },
        )
    }

    fn bound(&self) -> Result<usize> {
        let inner = self.0 .0.locked();
        if inner.full.contains(&inner.host) {
            return Ok(0);
        }
        Ok(inner.host_limit.unwrap_or(usize::MAX))
    }

    fn hold(&self, kind: RunKind, branch: &str, cost: &DeclaredCost) -> Result<Option<Part>> {
        if kind == RunKind::Queue {
            let mut inner = self.0 .0.locked();
            inner.combination_asks.push((branch.into(), None));
        }
        self.hold_part(kind, cost)
    }

    /// As any combination's part: the fakes' host has no order of who waits.
    fn hold_take(
        &self,
        branch: &str,
        goes_last: &GoesLast,
        cost: &DeclaredCost,
    ) -> Result<Option<Part>> {
        let ask = (branch.into(), Some(goes_last.clone()));
        self.0 .0.locked().combination_asks.push(ask);
        self.hold_part(RunKind::Queue, cost)
    }

    fn launch(&self, launch: &sluice_seams::Launch) -> Result<()> {
        let mut inner = self.0 .0.locked();
        let path = format!("dispatching {} for {}", launch.pool, launch.claim);
        if inner.crash == Some(Crash::BeforeDispatch) {
            World::stops(&mut inner);
            return Err(Stopped(format!("crashed before {path}")).into());
        }
        if inner.crash == Some(Crash::AfterDispatch) {
            World::stops(&mut inner);
            inner.launches.push(launch.clone());
            return Err(Stopped(format!("crashed after {path}")).into());
        }
        match inner.launch_fails.take() {
            Some(false) => bail!("{path}: 404 Not Found"),
            Some(true) => {
                inner.launches.push(launch.clone());
                Err(Unanswered(format!("{path}: its answer was not read: 502 Bad Gateway")).into())
            }
            None => {
                inner.launches.push(launch.clone());
                Ok(())
            }
        }
    }

    fn workflow_branch(
        &self,
        signer: &(String, sluice_seams::Setting),
        _remote: Option<&str>,
    ) -> Option<String> {
        let sluice_seams::Setting::Tables(of) = &signer.1 else {
            return None;
        };
        match of.first()?.get("ref")? {
            sluice_seams::Setting::Text(r) => Some(r.trim_start_matches("refs/heads/").into()),
            _ => None,
        }
    }

    fn cannot_ask(&self, _kind: &str, pool: &str, _remote: Option<&str>) -> Option<String> {
        let inner = self.0 .0.locked();
        let of_one = inner.pool_unasked.get(pool);
        of_one.or(inner.pools_unasked.as_ref()).cloned()
    }

    /// The job's state as a test moved it; one launched and not moved is
    /// queued, one ended with no record, and a claim never launched has none.
    fn job(
        &self,
        _kind: &(String, sluice_seams::Setting),
        _runners: &BTreeMap<String, String>,
        claim: &str,
        _remote: Option<&str>,
    ) -> Result<sluice_seams::Job> {
        let inner = self.0 .0.locked();
        if let Some(words) = &inner.jobs_refused {
            bail!("{words}");
        }
        if let Some(job) = inner.jobs.get(claim) {
            return Ok(job.clone());
        }
        if inner.jobs_ended.contains(claim) {
            return Ok(sluice_seams::Job::Ended {
                recorded: false,
                why: None,
            });
        }
        Ok(match inner.launches.iter().any(|l| l.claim == claim) {
            true => sluice_seams::Job::Queued,
            false => sluice_seams::Job::None,
        })
    }

    fn wake(
        &self,
        kind: &(String, sluice_seams::Setting),
        branch: &str,
        _remote: Option<&str>,
    ) -> Result<()> {
        let mut inner = self.0 .0.locked();
        inner.wakes.push(branch.into());
        inner.woken_kinds.push(kind.0.clone());
        Ok(())
    }

    fn platform(&self) -> Result<sluice_seams::Platform> {
        let inner = self.0 .0.locked();
        Ok(sluice_seams::Platform {
            os: inner.platform.0.clone(),
            arch: inner.platform.1.clone(),
        })
    }

    fn running(&self) -> Result<Running> {
        Ok(FakeTests::count(&self.0 .0.locked()))
    }

    fn host_room(&self) -> Result<sluice_seams::HostRoom> {
        let inner = self.0 .0.locked();
        let (allocation, share) = FakeTests::allocation(&inner);
        let (queue, sessions) = FakeTests::holds_by_kind(&inner);
        Ok(sluice_seams::HostRoom {
            allocation,
            holds: queue.plus(&sessions),
            share,
            queue,
            sessions,
            drained: inner.drained.contains(&inner.host),
        })
    }

    fn session_runs(&self) -> Result<Vec<HostRun>> {
        Ok(self
            .0
             .0
            .locked()
            .sessions
            .values()
            .filter(|(r, _)| *r)
            .map(|(_, run)| run.clone())
            .collect())
    }

    fn proven(&self, run: &RunHandle, report: &RunReport) -> Result<Proof> {
        let inner = self.0 .0.locked();
        let revision = run
            .0
            .strip_prefix("run-")
            .and_then(|n| n.parse::<usize>().ok())
            .and_then(|n| inner.runs.get(n))
            .map(|r| r.request.revision.clone())
            .ok_or_else(|| anyhow!("no run {}", run.0))?;
        let unkept = |t: &TaskResult| {
            inner
                .no_proof
                .as_ref()
                .filter(|_| matches!(t.source, Source::Ran { .. }) && t.outcome == Outcome::Pass)
        };
        // A forged key is refused with the profile's words.
        let refuse = |t: &TaskResult| World::key_refusal(&inner, t, &revision);
        let mut proof = Proof::default();
        for t in &report.tasks {
            if let Some(r) = refuse(t) {
                proof.refused.push(r);
                continue;
            }
            let gone = inner
                .records_gone
                .get(&t.task)
                .filter(|_| matches!(t.source, Source::Replayed { .. }));
            if let Some(whose) = gone {
                proof.unkept_replays.push(NotRun {
                    task: t.task.clone(),
                    reason: format!(
                        "it was replayed, but nothing the run kept proves its key: \
                         the record of {whose} is gone"
                    ),
                    key: Some(t.hash.clone()),
                    file: None,
                });
                continue;
            }
            match unkept(t) {
                Some(store) => proof.unkept.push(NotRun {
                    task: t.task.clone(),
                    reason: format!(
                        "it passed, but nothing the run kept proves it ran: \
                         its record is not in {store}"
                    ),
                    key: Some(t.hash.clone()),
                    file: None,
                }),
                None => proof.proven.push(t.task.clone()),
            }
        }
        proof.makes_files = World::making(&inner, &proof.proven);
        for t in &report.dependencies {
            if let Some(r) = refuse(t) {
                proof.refused.push(r);
            } else {
                proof.proven.push(t.task.clone());
            }
        }
        Ok(proof)
    }

    /// The fake's proof of a key is a line of `keys`, `<task> <key>`; a
    /// ran pass whose proof the world keeps none of has no line.
    fn keep_proof(
        &self,
        _run: &RunHandle,
        report: &RunReport,
        dir: &std::path::Path,
    ) -> Result<()> {
        let inner = self.0 .0.locked();
        let kept = |t: &&TaskResult| {
            inner.no_proof.is_none()
                || !(matches!(t.source, Source::Ran { .. }) && t.outcome == Outcome::Pass)
        };
        let lines: String = report
            .tasks
            .iter()
            .chain(&report.dependencies)
            .filter(kept)
            .map(|t| format!("{} {}\n", t.task, t.hash))
            .collect();
        std::fs::create_dir_all(dir)?;
        std::fs::write(dir.join("keys"), lines)?;
        Ok(())
    }

    /// A key is borne out where its run job kept its line in `keys` and the
    /// world forged nothing of its task; a ran pass with no line is unkept.
    fn proven_from(
        &self,
        dir: &std::path::Path,
        _files: &std::path::Path,
        revision: &Rev,
        tests: &sluice_seams::Settings,
        report: &RunReport,
    ) -> Result<Proof> {
        let inner = self.0 .0.locked();
        let runner = match tests.get("runner") {
            Some(Setting::Text(runner)) => runner.clone(),
            _ => String::new(),
        };
        let keys = std::fs::read_to_string(dir.join("keys")).unwrap_or_default();
        let kept = |t: &TaskResult| keys.lines().any(|l| l == format!("{} {}", t.task, t.hash));
        let mut proof = Proof::default();
        for t in report.tasks.iter().chain(&report.dependencies) {
            if let Some(r) = World::key_refusal(&inner, t, revision) {
                proof.refused.push(r);
            } else if inner
                .refused_under
                .contains(&(runner.clone(), t.task.clone()))
            {
                proof.refused.push(sluice_seams::Refused {
                    task: t.task.clone(),
                    key: t.hash.clone(),
                    why: format!("{runner} does not bear out the key of {}", t.task),
                    file: None,
                });
            } else if kept(t) {
                proof.proven.push(t.task.clone());
            } else if matches!(t.source, Source::Ran { .. }) && t.outcome == Outcome::Pass {
                proof.unkept.push(NotRun {
                    task: t.task.clone(),
                    reason: "it passed, but nothing the run job handed over proves it ran".into(),
                    key: Some(t.hash.clone()),
                    file: None,
                });
            }
        }
        proof.makes_files = World::making(&inner, &proof.proven);
        Ok(proof)
    }

    fn files(
        &self,
        _: &RunHandle,
        report: &RunReport,
    ) -> Result<BTreeMap<String, BTreeMap<String, String>>> {
        let inner = self.0 .0.locked();
        let made = report.tasks.iter().filter(|t| {
            matches!(t.source, Source::Ran { .. })
                && t.outcome == Outcome::Pass
                && inner.makes_files.contains(&t.task)
        });
        Ok(made.map(|t| (t.hash.clone(), file_of(&t.hash))).collect())
    }

    /// The first ask starts the push, and a later one reads it as ended.
    fn end(&self, run: &RunHandle, of: &sluice_seams::RunEnding<'_>) -> Result<Ending> {
        {
            let inner = self.0 .0.locked();
            if let Some(ending) = inner.ending.get(&run.0) {
                return Ok(match inner.push_waits {
                    true => Ending::Going,
                    false => ending.clone(),
                });
            }
        }
        let checkout = (of.checkout)()?;
        let files = self.files(run, of.report)?;
        let mut inner = self.0 .0.locked();
        let mut lines = parse_lines::<ResultLine>(of.lines)?;
        for l in lines.iter_mut().filter(|l| l.kind == ResultKind::Ran) {
            l.made = files.get(&l.hash).map(|files| Made {
                files: files.clone(),
                ..Made::default()
            });
        }
        let lines: Vec<u8> = lines.iter().flat_map(to_line).collect();
        let signed = World::signed(&inner, &lines)?.runs;
        let at = inner.places.get(&checkout.name).cloned();
        inner.run_pushes.push(RunPush {
            run: run.0.clone(),
            branch: of.branch.into(),
            command: of.push.into(),
            at: at.ok_or_else(|| anyhow!("no checkout {}", checkout.name))?,
            files: files
                .into_values()
                .flatten()
                .map(|(name, _)| name)
                .collect(),
            signed: signed.clone(),
        });
        let ending = match &inner.push_fails {
            Some(words) => Ending::Failed(words.clone()),
            None => Ending::Pushed(signed),
        };
        inner.ending.insert(run.0.clone(), ending);
        Ok(Ending::Going)
    }

    fn logs(&self, run: &RunHandle, tasks: &[String]) -> Result<RunLogs> {
        self.logs_by(run, tasks, false)
    }

    fn whole_logs(&self, run: &RunHandle, tasks: &[String]) -> Result<RunLogs> {
        self.logs_by(run, tasks, true)
    }

    fn tasks(&self, run: &RunHandle) -> Result<Vec<TaskProgress>> {
        let inner = self.0 .0.locked();
        if inner.tasks_fail {
            bail!("reading {}'s tasks failed", run.0);
        }
        let n: usize = run
            .0
            .strip_prefix("run-")
            .and_then(|n| n.parse().ok())
            .ok_or_else(|| anyhow!("no run {}", run.0))?;
        Ok(inner.run_tasks.get(&n).cloned().unwrap_or_default())
    }

    /// What the run said of its tasks, where it said anything; else, once
    /// it has ended, each check of its report, timed as the world's
    /// runner times it ([`World::times`]).
    fn timed(&self, run: &RunHandle) -> Result<Vec<TaskProgress>> {
        let inner = self.0 .0.locked();
        let n: usize = run
            .0
            .strip_prefix("run-")
            .and_then(|n| n.parse().ok())
            .ok_or_else(|| anyhow!("no run {}", run.0))?;
        if let Some(said) = inner.run_tasks.get(&n) {
            return Ok(said.clone());
        }
        let Some(report) = inner.runs.get(n).and_then(|r| r.report.as_ref()) else {
            return Ok(Vec::new());
        };
        Ok(report
            .tasks
            .iter()
            .map(|t| {
                let times = inner.times.get(&t.task);
                TaskProgress {
                    target: t.task.clone(),
                    state: match (&t.source, t.outcome) {
                        (Source::Replayed { .. }, _) => TaskState::Replayed,
                        (_, Outcome::Pass) => TaskState::Passed,
                        (_, Outcome::Fail) => TaskState::Failed,
                    },
                    started: times.map(|(s, _)| s.clone()),
                    ended: times.map(|(_, e)| e.clone()),
                    exit: None,
                }
            })
            .collect())
    }

    fn kept_out(
        &self,
        worktree: &Path,
        _tests: &Settings,
        required: &[String],
    ) -> Result<Vec<KeptOutTask>> {
        let mut inner = self.0 .0.locked();
        inner.asked_kept_out.push(worktree.to_path_buf());
        if let Some(why) = &inner.kept_out_fails {
            bail!("{why}");
        }
        // The entry naming the task itself, else the first tag it carries.
        Ok(inner
            .tasks
            .iter()
            .filter(|t| inner.kept_out.contains(&t.name))
            .filter_map(|t| {
                let entry = required.iter().find(|q| **q == t.name).or_else(|| {
                    required
                        .iter()
                        .find(|q| q.strip_prefix('#').is_some_and(|tag| t.tags.contains(tag)))
                })?;
                Some(KeptOutTask {
                    task: t.name.clone(),
                    entry: entry.clone(),
                })
            })
            .collect())
    }

    /// The steps [`FakeTests::equip_answers`] set, the equip kept for
    /// [`FakeTests::equips`]; it takes no place and counts nothing.
    fn equip(&self, equip: &Equip) -> Result<Equipped> {
        let mut inner = self.0 .0.locked();
        inner.equips.push(equip.clone());
        Ok(Equipped {
            steps: inner.equip_steps.clone(),
        })
    }

    fn one_command(&self, _tests: &Settings) -> Result<bool> {
        Ok(self.0 .0.locked().one_command.is_some())
    }

    /// The world's tasks: a task its own one, a tag each task the world
    /// tags with it, as it defines them now; of what a run runs alone, a
    /// name no task of the world has holds none, and one kept out of CI is
    /// told apart.
    fn tasks_of(
        &self,
        of: &sluice_seams::TasksOf,
    ) -> Result<BTreeMap<String, sluice_seams::TasksHeld>> {
        let mut inner = self.0 .0.locked();
        inner.tasks_asked += 1;
        let unread = of.required.iter().find_map(|c| inner.tasks_unread.get(c));
        if let Some(said) = unread {
            bail!("{said}");
        }
        let tree = inner.commits.get(&of.at).map(|c| &c.tree);
        Ok(of
            .required
            .iter()
            .map(|check| {
                let named: Vec<String> = match check.strip_prefix('#') {
                    Some(_) => World::given(&inner, tree)
                        .filter(|t| World::names(check, t))
                        .map(|t| t.name.clone())
                        .collect(),
                    None if of.run_alone => World::given(&inner, tree)
                        .filter(|t| t.name == *check)
                        .map(|t| t.name.clone())
                        .collect(),
                    None => vec![check.clone()],
                };
                let (kept_out, tasks): (Vec<_>, Vec<_>) = named
                    .into_iter()
                    .partition(|t| of.run_alone && inner.kept_out.contains(t));
                let makes_files = tasks
                    .iter()
                    .filter(|t| inner.makes_files.contains(*t))
                    .cloned()
                    .collect();
                let held = sluice_seams::TasksHeld {
                    tasks,
                    kept_out,
                    makes_files,
                };
                (check.clone(), held)
            })
            .collect())
    }

    fn workflows(&self, of: &WorkflowsOf) -> Result<Vec<SettingsRefusal>> {
        let rules = {
            let mut inner = self.0 .0.locked();
            let names = |t: &TreeRead| t.pools.iter().map(|p| p.name.clone()).collect();
            inner.workflow_asks.push([
                Some(names(&of.tree)),
                of.own.as_ref().map(names),
                of.cut_from.as_ref().map(names),
                of.followed.as_ref().map(names),
            ]);
            inner.refused_workflows.clone()
        };
        let mut refusals = Vec::new();
        for (refusal, content) in rules {
            let holds = |read: &TreeRead| -> Result<bool> {
                Ok(read.tree.file(&refusal.file)?.as_deref() == Some(content.as_bytes()))
            };
            let landed = of.landed().map(holds).collect::<Result<Vec<bool>>>()?;
            if holds(&of.tree)? && !landed.contains(&true) {
                refusals.push(refusal);
            }
        }
        Ok(refusals)
    }

    fn listed(&self, at: &Rev, listing: &Listing) -> Result<Listed> {
        World::list_at(&mut self.0 .0.locked(), at, listing)
    }

    fn listed_in(&self, worktree: &Path, listing: &Listing) -> Result<Listed> {
        let mut inner = self.0 .0.locked();
        let head = inner.worktree_heads.get(worktree);
        let tree = head
            .and_then(|head| inner.commits.get(head))
            .map(|c| c.tree.clone());
        let whose = worktree.display().to_string();
        World::list(&mut inner, whose, tree.as_ref(), listing)
    }

    /// Each pair's required checks whose prefix holds a path the
    /// change alters, as a run's narrowing reads them.
    fn reads(&self, reading: &Reading) -> Result<Vec<Reads>> {
        let mut inner = self.0 .0.locked();
        inner.read_pairs.extend(reading.pairs.iter().cloned());
        if let Some(why) = &inner.reads_fail {
            bail!("{why}");
        }
        if let Some(only) = &inner.reads_only_from {
            if let Some((from, _)) = reading.pairs.iter().find(|(from, _)| from != only) {
                bail!("no change from {from} can be read");
            }
        }
        if let (Some(listing), Some((_, at))) = (&reading.listing, reading.pairs.first()) {
            let listed = World::list_at(&mut inner, at, listing)?;
            if let Some(refused) = listed.refused() {
                return Err(refused.into());
            }
        }
        if inner.reads_every {
            return Ok(vec![Reads::Every; reading.pairs.len()]);
        }
        reading
            .pairs
            .iter()
            .map(|(from, to)| {
                let tree = |r: &Rev| {
                    inner
                        .commits
                        .get(r)
                        .map(|c| c.tree.clone())
                        .ok_or_else(|| anyhow!("no commit {r}"))
                };
                let (old, new) = (tree(from)?, tree(to)?);
                let read = inner
                    .tasks
                    .iter()
                    .filter(|t| {
                        reading.required.iter().any(|q| match q.strip_prefix('#') {
                            Some(tag) => t.tags.contains(tag),
                            None => *q == t.name,
                        })
                    })
                    .filter(|t| {
                        // A project's `reads` file, one prefix a line, names
                        // more paths its check reads in that tree, as a
                        // submission that widens a check's inputs does; and
                        // a check reads what the tasks it depends on read.
                        let more = new
                            .get(&format!("{}reads", t.prefix))
                            .map(|r| r.lines().map(String::from).collect::<Vec<_>>())
                            .unwrap_or_default();
                        let prefixes = World::read_prefixes(&inner, t);
                        new.keys()
                            .chain(old.keys())
                            .filter(|p| {
                                prefixes.iter().any(|x| p.starts_with(x))
                                    || more.iter().any(|m| p.starts_with(m))
                            })
                            .any(|p| new.get(p) != old.get(p))
                    })
                    .map(|t| t.name.clone())
                    .collect();
                Ok(Reads::Checks(read))
            })
            .collect()
    }
}

impl FakeCheckout {
    /// A place's removal, with everything started in it ended.
    fn drop_place(&self, name: &str) {
        self.drop_place_as(name, false);
    }

    /// A place's removal, released or, when `freed`, freed with nothing
    /// run.
    fn drop_place_as(&self, name: &str, freed: bool) {
        let mut inner = self.0 .0.locked();
        inner.adopted.retain(|a| a != name);
        inner.adopted_for.remove(name);
        inner.adopted_at.remove(name);
        inner.last_results.remove(name);
        inner.base_checks.remove(name);
        inner.session_release_failed.remove(name);
        inner.deleted.remove(name);
        if inner.places.remove(name).is_some() {
            if freed {
                inner.freed.push(name.into());
            } else {
                inner.released.push(name.into());
            }
            // Everything started in it is ended.
            for r in inner.runs.iter_mut() {
                if r.request.place.name == name && r.report.is_none() {
                    r.killed = true;
                }
            }
        }
    }

    /// A release asked of the place `name`: counted, and refused with
    /// what the world says its release fails with.
    fn attempt(&self, name: &str) -> Result<()> {
        let mut inner = self.0 .0.locked();
        inner.release_attempts.push(name.into());
        if let Some(message) = inner.next_place_release_fails.take() {
            inner.place_release_fails.insert(name.into(), message);
        }
        match inner
            .place_release_fails
            .get(name)
            .or(inner.release_fails.as_ref())
        {
            Some(m) => bail!("the release command of {name} ended exit status: 2: {m}"),
            None => Ok(()),
        }
    }

    /// Where the host stops in this release of the preview `name`; it stops
    /// here where that is once its release command ended.
    fn stops_after_its_command(&self, name: &str) -> Option<StopInRelease> {
        let mut inner = self.0 .0.locked();
        if !inner.previews.contains_key(name) {
            return None;
        }
        let stops = inner.stop_in_release.take();
        drop(inner);
        if stops == Some(StopInRelease::Command) {
            panic!("the host stops in the release of {name}");
        }
        stops
    }

    /// The checkout of the preview `name` goes, once its run's folder has; a
    /// locked one stays.
    fn removes_checkout(&self, name: &str) -> Result<()> {
        let mut inner = self.0 .0.locked();
        if !inner.locked_checkouts.contains(name) {
            return Ok(());
        }
        for r in inner.runs.iter_mut() {
            r.lost |= r.request.place.name == name;
        }
        bail!("the checkout of {name} is locked")
    }

    /// When the world's clock says it is.
    fn now(&self) -> String {
        self.0 .0.locked().now.to_rfc3339()
    }
}

/// `failure` with one more try, failing now with `e`, held when `stop`.
fn failed_again(
    failure: Option<&ReleaseFailure>,
    e: &anyhow::Error,
    at: String,
    stop: impl Fn(u32) -> bool,
) -> ReleaseFailure {
    let tries = failure.map_or(0, |f| f.tries) + 1;
    ReleaseFailure {
        failed: format!("{e:#}"),
        tries,
        at,
        stopped: failure.is_some_and(|f| f.stopped) || stop(tries),
    }
}

/// Each `{name.<port>}` and `{port.<port>}` of `template` filled in.
fn fake_fill(
    label: &str,
    template: &str,
    names: &BTreeMap<String, String>,
    ports: &BTreeMap<String, String>,
) -> Result<String> {
    let mut out = String::new();
    let mut rest = template;
    while let Some(i) = rest.find('{') {
        out.push_str(&rest[..i]);
        let close = rest[i..]
            .find('}')
            .ok_or_else(|| anyhow!("{label} leaves a {{ open"))?;
        let inner = &rest[i + 1..i + close];
        let value = match inner.split_once('.') {
            Some(("name", p)) => names.get(p),
            Some(("port", p)) => ports.get(p),
            _ => None,
        };
        let Some(value) = value else {
            return Err(sluice_seams::UnlistedPort(format!(
                "[preview] addresses {label} names {{{inner}}}, a port [checkout] ports does not list"
            ))
            .into());
        };
        out.push_str(value);
        rest = &rest[i + close + 1..];
    }
    out.push_str(rest);
    Ok(out)
}

impl Checkout for FakeCheckout {
    fn materialize(&self, name: &str, rev: &Rev, _: &Settings) -> Result<Place> {
        let mut inner = self.0 .0.locked();
        if let Some(words) = &inner.checkout_fails {
            bail!("{words}");
        }
        // A checkout this host made at `rev`, by a step that stopped before
        // its run started, is the place.
        if inner.places.get(name) == Some(rev) && inner.place_host.get(name) == Some(&inner.host) {
            return Ok(Place {
                name: name.into(),
                path: format!("/fake/places/{name}").into(),
                tmp: format!("/fake/tmp/{name}").into(),
                env: Default::default(),
            });
        }
        // Two places on one host never collide.
        if inner.places.contains_key(name) || inner.worktrees.contains_key(name) {
            bail!("place {name} already exists");
        }
        if !inner.commits.contains_key(rev) {
            bail!("no revision {rev}");
        }
        // git's worktree, at a revision whose objects the host lacks.
        if World::lacks_here(&inner, rev) {
            bail!("git worktree add /fake/places/{name}: fatal: invalid reference: {rev}");
        }
        inner.places.insert(name.into(), rev.clone());
        inner.made.push(name.into());
        let host = inner.host.clone();
        inner.place_host.insert(name.into(), host);
        let clone = inner.clone.clone();
        inner.place_clone.insert(name.into(), clone);
        if inner.crash == Some(Crash::AfterCheckout) {
            World::stops(&mut inner);
            return Err(Stopped(format!("crashed after making {name}")).into());
        }
        Ok(Place {
            name: name.into(),
            path: format!("/fake/places/{name}").into(),
            tmp: format!("/fake/tmp/{name}").into(),
            env: Default::default(),
        })
    }

    fn adopt(&self, worktree: &str, branch: &str, _: &Settings, at: &str) -> Result<Place> {
        let mut inner = self.0 .0.locked();
        let head = inner
            .worktrees
            .get(worktree)
            .ok_or_else(|| anyhow!("no worktree {worktree}"))?
            .head
            .clone();
        let name = format!("session/{worktree}");
        // The place holds what the worktree holds, for the run's check.
        inner.places.insert(name.clone(), head);
        if !inner.adopted.contains(&name) {
            inner.adopted.push(name.clone());
            inner.adopted_for.insert(name.clone(), branch.into());
        }
        inner.adopted_at.insert(name.clone(), at.into());
        // A run under way has no result.
        inner.last_results.remove(&name);
        Ok(Place {
            name: name.clone(),
            path: worktree.into(),
            tmp: format!("/fake/tmp/{name}").into(),
            env: Default::default(),
        })
    }

    fn adopted(&self, worktree: &str) -> Result<Option<Adopted>> {
        let name = format!("session/{worktree}");
        let inner = self.0 .0.locked();
        Ok(inner.adopted.contains(&name).then(|| Adopted {
            branch: inner.adopted_for.get(&name).cloned().unwrap_or_default(),
            name,
        }))
    }

    fn release_session(&self, name: &str, policy: Option<&ReleasePolicy>) -> Result<Released> {
        let release = policy.and_then(|p| match p.tests.get("release") {
            Some(sluice_seams::Setting::Text(t)) => Some(t.clone()),
            _ => None,
        });
        if !self.0 .0.locked().adopted.iter().any(|a| a == name) {
            // A worktree of the world's it holds nothing for is released
            // by the policy's release command all the same, and nothing
            // is kept for it, passed or failed.
            let worktree = name.strip_prefix("session/").unwrap_or(name);
            let Some(release) =
                release.filter(|_| self.0 .0.locked().worktrees.contains_key(worktree))
            else {
                return Ok(Released::Nothing);
            };
            self.attempt(name)?;
            self.0
                 .0
                .locked()
                .session_releases
                .push((name.into(), Some(release)));
            return Ok(Released::Policy);
        }
        if let Err(e) = self.attempt(name) {
            // Kept, held: no round releases a session's place.
            let at = self.now();
            let mut inner = self.0 .0.locked();
            let failure = failed_again(inner.session_release_failed.get(name), &e, at, |_| true);
            inner.session_release_failed.insert(name.into(), failure);
            return Err(e);
        }
        self.drop_place(name);
        self.0
             .0
            .locked()
            .session_releases
            .push((name.into(), release));
        Ok(if policy.is_some() {
            Released::Policy
        } else {
            Released::LastRun
        })
    }

    fn session_places(&self) -> Result<Vec<SessionPlace>> {
        let inner = self.0 .0.locked();
        Ok(inner
            .adopted
            .iter()
            .map(|name| {
                let worktree = name.strip_prefix("session/").unwrap_or(name);
                SessionPlace {
                    name: name.clone(),
                    worktree: worktree.into(),
                    branch: inner.adopted_for.get(name).cloned().unwrap_or_default(),
                    ports: BTreeMap::new(),
                    last_run: inner.adopted_at.get(name).cloned(),
                    gone: !inner.worktrees.contains_key(worktree),
                    last_result: inner.last_results.get(name).cloned(),
                    release_failed: inner.session_release_failed.get(name).cloned(),
                    base_check: inner.base_checks.get(name).cloned(),
                }
            })
            .collect())
    }

    fn ran(&self, name: &str, last: &LastResult) -> Result<()> {
        let mut inner = self.0 .0.locked();
        if inner.keeping_fails {
            bail!("the place's record could not be written");
        }
        if !inner.adopted.iter().any(|a| a == name) {
            if inner.places.contains_key(name) {
                bail!("place {name} is no session's");
            }
            // Released meanwhile: nothing to keep it on.
            return Ok(());
        }
        inner.last_results.insert(name.into(), last.clone());
        let len = inner.results.len();
        inner.results_when_ran.insert(name.into(), len);
        Ok(())
    }

    fn checked(&self, name: &str, check: Option<&BaseCheck>) -> Result<()> {
        let mut inner = self.0 .0.locked();
        if inner.keeping_fails {
            bail!("the place's record could not be written");
        }
        if !inner.adopted.iter().any(|a| a == name) {
            if inner.places.contains_key(name) {
                bail!("place {name} is no session's");
            }
            return Ok(());
        }
        match check {
            Some(c) => inner.base_checks.insert(name.into(), c.clone()),
            None => inner.base_checks.remove(name),
        };
        Ok(())
    }

    fn checked_out(&self) -> Result<Vec<CheckedOut>> {
        let inner = self.0 .0.locked();
        Ok(inner
            .checked_out
            .iter()
            .map(|(w, (branch, head))| CheckedOut {
                worktree: w.into(),
                branch: branch.clone(),
                head: head.clone(),
            })
            .collect())
    }

    fn made(&self) -> Result<Vec<String>> {
        let inner = self.0 .0.locked();
        Ok(inner
            .places
            .keys()
            .filter(|p| inner.place_host.get(*p) == Some(&inner.host))
            .filter(|p| inner.place_clone.get(*p) == Some(&inner.clone))
            .cloned()
            .collect())
    }

    fn ended_within(&self, name: &str, _: std::time::Duration) -> Result<bool> {
        let mut inner = self.0 .0.locked();
        let slowly = inner.ends_slowly.contains(name);
        match slowly {
            true => inner.asked_to_end.insert(name.into()),
            false => inner.asked_to_end.remove(name),
        };
        Ok(!slowly)
    }

    fn ending(&self) -> Result<Vec<String>> {
        Ok(self.0 .0.locked().asked_to_end.iter().cloned().collect())
    }

    fn release_ran(&self, name: &str) -> Result<bool> {
        self.release(name)?;
        Ok(!self.0 .0.locked().stored_none.contains(name))
    }

    fn release(&self, name: &str) -> Result<()> {
        // The core releases only places it made, never a session's; a
        // session's place goes only through `release_session`
        // (`a-candidates-place-is-released-at-its-verdict-and-a-sessions-place-never`).
        assert!(
            !self.0 .0.locked().worktrees.contains_key(name) && !name.starts_with("session/"),
            "sluice released a session's place {name}"
        );
        World::probe(&mut self.0 .0.locked());
        let first = self.0 .0.locked().before_release.clone();
        if let Some(first) = first {
            first();
        }
        {
            let mut inner = self.0 .0.locked();
            let takes = inner.release_takes;
            inner.now += takes;
        }
        if self.0 .0.locked().places.contains_key(name) {
            self.attempt(name)?;
        }
        if std::mem::take(&mut self.0 .0.locked().fail_release) {
            bail!("the release command of {name} failed");
        }
        self.drop_place(name);
        let mut inner = self.0 .0.locked();
        if inner.crash == Some(Crash::AfterRelease) {
            World::stops(&mut inner);
            return Err(Stopped(format!("crashed after releasing {name}")).into());
        }
        Ok(())
    }

    fn path(&self, name: &str) -> Result<Option<std::path::PathBuf>> {
        let inner = self.0 .0.locked();
        Ok(inner
            .places
            .contains_key(name)
            .then(|| format!("/fake/places/{name}").into()))
    }

    fn gone(&self, name: &str) -> Result<bool> {
        let inner = self.0 .0.locked();
        if let Some(p) = inner.previews.get(name) {
            return Ok(p.gone);
        }
        if let Some(worktree) = name.strip_prefix("session/") {
            return Ok(
                inner.adopted.iter().any(|a| a == name) && !inner.worktrees.contains_key(worktree)
            );
        }
        Ok(inner.places.contains_key(name) && inner.deleted.contains(name))
    }

    fn free(&self, name: &str) -> Result<()> {
        self.stops_after_its_command(name);
        self.removes_checkout(name)?;
        // The worktree of a session's place is left as it is.
        self.drop_place_as(name, true);
        let mut inner = self.0 .0.locked();
        if let Some(p) = inner.previews.remove(name) {
            inner.keep_ended(p);
        }
        inner.stored_none.remove(name);
        Ok(())
    }

    fn release_gone(&self, name: &str) -> Result<GoneRelease> {
        let mut gone = GoneRelease::default();
        {
            let mut inner = self.0 .0.locked();
            let held = inner.places.contains_key(name)
                || inner.adopted.iter().any(|a| a == name)
                || inner.previews.contains_key(name);
            if held && !inner.stored_none.contains(name) {
                // The release its runs stored, once, failing as the
                // world says its release fails.
                inner.gone_releases.push(name.into());
                gone.ran = true;
                gone.failed = inner
                    .place_release_fails
                    .get(name)
                    .or(inner.release_fails.as_ref())
                    .map(|m| format!("the release command of {name} ended exit status: 2: {m}"));
            }
        }
        self.free(name)?;
        Ok(gone)
    }

    /// The fake keeps no scratch directories: there is none to remove,
    /// unless the world says the removal fails.
    fn remove_unnamed_scratch(&self) -> Result<Vec<PathBuf>> {
        let mut inner = self.0 .0.locked();
        let held = inner.places.len();
        inner.unnamed_scratch_asks.push(held);
        match &inner.unnamed_scratch_fails {
            Some(m) => bail!("{m}"),
            None => Ok(Vec::new()),
        }
    }

    /// A preview as the places profile makes one, its ports and names the
    /// world's own; its id the ask's, for an ask, else the next of
    /// `00000000-0000-4000-8000-000000000001` and on, so a test can name
    /// it; and the ask's lease, for an ask.
    fn preview(
        &self,
        name: &str,
        rev: &Rev,
        branch: &str,
        drive: Option<&str>,
        asked: Option<&sluice_seams::Asked>,
        checkout: &Settings,
        addresses: &BTreeMap<String, String>,
        at: &str,
    ) -> Result<(Place, PreviewPlace)> {
        let mut inner = self.0 .0.locked();
        let place = |p: &PreviewPlace| Place {
            name: p.name.clone(),
            path: p.path.clone(),
            tmp: format!("/fake/tmp/{}", p.name).into(),
            env: p.ports.clone().into_iter().chain(p.names.clone()).collect(),
        };
        if let Some(p) = inner.previews.get(name) {
            return Ok((place(p), p.clone()));
        }
        if !inner.commits.contains_key(rev) {
            bail!("no revision {rev}");
        }
        let ports: Vec<String> = match checkout.get("ports") {
            Some(sluice_seams::Setting::List(xs)) => xs.clone(),
            _ => Vec::new(),
        };
        // Two previews never share a port or a name.
        let block = inner.previews.len() + inner.preview_releases.len();
        let (mut names, mut numbers) = (BTreeMap::new(), BTreeMap::new());
        for (i, p) in ports.iter().enumerate() {
            names.insert(p.clone(), format!("{p}-{}--{branch}", rev.short()));
            numbers.insert(p.clone(), (30000 + block * 10 + i).to_string());
        }
        let mut filled = BTreeMap::new();
        for (label, template) in addresses {
            filled.insert(label.clone(), fake_fill(label, template, &names, &numbers)?);
        }
        let upper = |prefix: &str, m: &BTreeMap<String, String>| -> BTreeMap<String, String> {
            m.iter()
                .map(|(k, v)| (format!("{prefix}{}", k.to_ascii_uppercase()), v.clone()))
                .collect()
        };
        let preview = PreviewPlace {
            name: name.into(),
            branch: branch.into(),
            revision: rev.clone(),
            path: format!("/fake/previews/{name}").into(),
            ports: upper("SLUICE_PORT_", &numbers),
            names: upper("SLUICE_NAME_", &names),
            addresses: filled,
            made: at.into(),
            run: None,
            gone: false,
            failed: None,
            release_failed: None,
            drive: drive.map(str::to_owned),
            id: None,
            up: None,
            lease: asked.map(|asked| asked.lease.clone()),
            end: None,
            releasing: false,
        };
        let id = match asked {
            Some(asked) => asked.preview.clone(),
            None => {
                inner.preview_ids += 1;
                fake_preview_id(inner.preview_ids)
            }
        };
        let preview = PreviewPlace {
            id: Some(id),
            ..preview
        };
        inner.places.insert(name.into(), rev.clone());
        inner.made.push(name.into());
        inner.previews.insert(name.into(), preview.clone());
        Ok((place(&preview), preview))
    }

    fn preview_run(&self, name: &str, run: &RunHandle) -> Result<()> {
        let mut inner = self.0 .0.locked();
        let p = inner
            .previews
            .get_mut(name)
            .ok_or_else(|| anyhow!("no preview {name}"))?;
        p.run = Some(run.clone());
        Ok(())
    }

    fn preview_up(&self, name: &str, at: &str) -> Result<bool> {
        let mut inner = self.0 .0.locked();
        let p = inner
            .previews
            .get_mut(name)
            .ok_or_else(|| anyhow!("no preview {name}"))?;
        if p.up.is_some() {
            return Ok(false);
        }
        p.up = Some(at.into());
        Ok(true)
    }

    fn previews(&self) -> Result<Vec<PreviewPlace>> {
        Ok(self.0 .0.locked().previews.values().cloned().collect())
    }

    fn note_end(&self, name: &str, end: Option<PreviewEnd>) -> Result<()> {
        if let Some(p) = self.0 .0.locked().previews.get_mut(name) {
            let asked = end.as_ref().is_some_and(|end| !end.found());
            if let Some(failure) = p.release_failed.as_mut().filter(|_| asked) {
                failure.stopped = false;
            }
            p.end = end;
        }
        Ok(())
    }

    fn ended_previews(&self) -> Result<Vec<PreviewPlace>> {
        let inner = self.0 .0.locked();
        Ok(inner.ended_previews.values().cloned().collect())
    }

    fn forget_ended(&self, id: &str) -> Result<()> {
        self.0 .0.locked().ended_previews.remove(id);
        Ok(())
    }

    fn release_preview(&self, name: &str, end: PreviewEnd, retries: u32) -> Result<bool> {
        let failed = end.failed();
        let Some(p) = self.0 .0.locked().previews.get(name).cloned() else {
            return Ok(false);
        };
        let first = self.0 .0.locked().in_release.clone();
        if let Some(first) = first {
            first();
        }
        if let Err(e) = self.attempt(name) {
            // Kept with what failed, held once its tries are spent.
            let failure = failed_again(p.release_failed.as_ref(), &e, self.now(), |t| t > retries);
            if let Some(q) = self.0 .0.locked().previews.get_mut(name) {
                q.release_failed = Some(failure);
                q.end = None;
            }
            return Err(e);
        }
        let stops = self.stops_after_its_command(name);
        if let Err(e) = self.removes_checkout(name) {
            let failure = failed_again(p.release_failed.as_ref(), &e, self.now(), |t| t > retries);
            if let Some(q) = self.0 .0.locked().previews.get_mut(name) {
                q.release_failed = Some(failure);
            }
            return Err(e);
        }
        if let Some(at @ (StopInRelease::Run | StopInRelease::Checkout)) = stops {
            let mut inner = self.0 .0.locked();
            for r in inner.runs.iter_mut() {
                r.lost |= r.request.place.name == name;
            }
            if let Some(q) = inner.previews.get_mut(name) {
                q.gone = at == StopInRelease::Checkout;
            }
            drop(inner);
            panic!("the host stops in the release of {name}");
        }
        self.drop_place(name);
        let mut inner = self.0 .0.locked();
        inner.preview_releases.push((name.into(), failed.is_some()));
        inner.keep_ended(p.clone());
        match failed {
            Some(output) if p.failed.is_none() => {
                inner.previews.insert(
                    name.into(),
                    PreviewPlace {
                        ports: BTreeMap::new(),
                        run: None,
                        gone: false,
                        failed: Some(output.into()),
                        release_failed: None,
                        end: None,
                        ..p
                    },
                );
            }
            _ => {
                inner.previews.remove(name);
            }
        }
        drop(inner);
        assert!(stops.is_none(), "the host stops in the release of {name}");
        Ok(true)
    }
}

/// The fake checkout's `n`th preview id, from 1: a UUID of version 4 in
/// form, `00000000-0000-4000-8000-00000000000n`.
pub fn fake_preview_id(n: u64) -> String {
    format!("00000000-0000-4000-8000-{n:012x}")
}

impl Driver for FakeDriver {
    fn session(&self, worktree: &str) -> Result<Session> {
        self.0
             .0
            .locked()
            .worktrees
            .get(worktree)
            .cloned()
            .ok_or_else(|| anyhow!("no place {worktree}"))
    }

    /// The agent the harness names, else the branch; the branch as its
    /// work and its head; this world's host; no path and no session,
    /// whatever places the world holds.
    fn named(&self, branch: &str) -> Result<Submitter> {
        let inner = self.0 .0.locked();
        Ok(Submitter {
            agent: inner
                .harness_agent
                .clone()
                .unwrap_or_else(|| branch.to_string()),
            worktree: branch.into(),
            path: None,
            head: Some(branch.into()),
            host: Some(inner.host.clone()),
            session: None,
        })
    }

    /// Delivered to the session its submitter recorded, or to its agent
    /// where it recorded none, unless the agent's sessions take nothing.
    fn notify(&self, notification: &Notification) -> Result<Delivery> {
        let mut inner = self.0 .0.locked();
        World::probe(&mut inner);
        if let Some(why) = &inner.carrier_fails {
            bail!("{why}");
        }
        let to = &notification.to;
        if inner.undelivering.contains(&to.agent) {
            inner.undelivered.push(notification.clone());
            return Ok(Delivery::Undelivered {
                why: format!("{} takes nothing", to.agent),
            });
        }
        inner.delivered.push(notification.clone());
        if std::mem::take(&mut inner.crash_notify) {
            World::stops(&mut inner);
            return Err(Stopped(format!("crashed after delivering {}", notification.id)).into());
        }
        Ok(Delivery::Handed {
            way: "notice".into(),
            to: to.session.clone().unwrap_or_else(|| to.agent.clone()),
            confirms: false,
        })
    }
}

struct FakeGuard<'a> {
    world: &'a World,
    branch: String,
}

impl Guard for FakeGuard<'_> {}

impl Drop for FakeGuard<'_> {
    fn drop(&mut self) {
        self.world.hold_lock(&self.branch, false);
    }
}

/// What another process does before a commit.
type BeforeCommit = Box<dyn FnOnce(&World) + Send>;

/// The type of what the fakes sign: the results' lines, as hex.
const FAKE_RESULTS: &str = "sluice/fake-results";

/// The results that the payload of a fake's signature holds, each that names
/// files with the name of the signed result.
fn payload_of(payload: &str) -> Vec<u8> {
    let digit = |b: u8| (b as char).to_digit(16).unwrap_or_default() as u8;
    let pairs = payload.as_bytes().chunks(2);
    let held: Vec<u8> = pairs.map(|p| digit(p[0]) << 4 | digit(p[1])).collect();
    let mut lines = parse_lines::<ResultLine>(&held).expect("result lines");
    for made in lines.iter_mut().filter_map(|l| l.made.as_mut()) {
        made.signed = signed_name(payload);
    }
    lines.iter().flat_map(to_line).collect()
}

/// The name of the signed result with `payload`, 64 hexadecimal digits as a
/// SHA-256 has.
fn signed_name(payload: &str) -> String {
    use std::hash::{Hash, Hasher};
    let part = |n: u8| {
        let mut of = std::collections::hash_map::DefaultHasher::new();
        (n, payload).hash(&mut of);
        format!("{:016x}", of.finish())
    };
    (0..4).map(part).collect()
}

/// The file that a pass under `key` makes, with its digest.
fn file_of(key: &str) -> BTreeMap<String, String> {
    BTreeMap::from([(format!("{key}.tar.gz"), format!("sha256 of {key}"))])
}

/// One push of a run's files, as it was started.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct RunPush {
    pub run: String,
    pub branch: String,
    /// The policy's push, as written.
    pub command: String,
    /// The commit of the checkout that it ran in.
    pub at: Rev,
    /// Each file, by its name.
    pub files: Vec<String>,
    /// The signed results of the run, whose first the push gets.
    pub signed: Vec<SignedRun>,
}

/// The name of `path` under the finished records, if it is one of them.
fn finished_name(path: &str) -> Option<&str> {
    path.strip_prefix(sluice_seams::FINISHED)?.strip_prefix('/')
}

impl State for FakeState {
    /// Each host has one copy of the store, named as the host is.
    fn client(&self) -> String {
        self.0 .0.locked().host.clone()
    }

    fn note(&self, facts: Vec<Event>, files: Brought) -> Result<()> {
        let before = self.0 .0.locked().before_facts.clone();
        if let Some(before) = before {
            before();
        }
        let mut inner = self.0 .0.locked();
        if let Some(words) = &inner.refuses_facts {
            bail!("{words}");
        }
        for fact in facts {
            if inner.refused_events.is_some_and(|is| is(&fact)) {
                let words = "it is too large".into();
                return Err(EventRefused { at: 0, words }.into());
            }
            let mut none = BranchLine::load("", Snapshot::default())?;
            World::stands(&mut inner, &mut none, &fact, &files);
            inner.events.push(fact);
        }
        Ok(())
    }

    fn own(&self, branch: &str) -> Result<Own> {
        let mut inner = self.0 .0.locked();
        if inner.stopped.as_ref() == Some(&inner.host) {
            inner.stopped = None;
        }
        let own = inner.own.get(&(inner.host.clone(), branch.to_string()));
        Ok(Own {
            on_remote: !World::kept(&inner, branch).starts_with("here@"),
            waiting: inner.unplaced(branch),
            ..own.cloned().unwrap_or_default()
        })
    }

    fn change_own(&self, branch: &str, change: &mut dyn FnMut(&mut Own)) -> Result<()> {
        let mut inner = self.0 .0.locked();
        let on_remote = !World::kept(&inner, branch).starts_with("here@");
        let key = (inner.host.clone(), branch.to_string());
        let own = inner.own.entry(key).or_default();
        own.on_remote = on_remote;
        change(own);
        Ok(())
    }

    fn number_of(&self, _: &str, id: &str) -> Result<Option<u64>> {
        Ok(self.0 .0.locked().numbers.get(id).copied())
    }

    /// Each host that did something here is connected until it did nothing for
    /// a minute, and is missed since what it did last.
    fn connected(&self, branch: &str) -> Result<Connected> {
        // A store asks git for the branch's remote.
        if branch.is_empty() {
            bail!("refs/heads/ is no branch");
        }
        let mut inner = self.0 .0.locked();
        if World::kept(&inner, branch).starts_with("here@") {
            return Ok(Connected::Alone);
        }
        if inner.cloud_away.contains(&inner.host) {
            return Ok(Connected::Unknown);
        }
        World::acts(&mut inner);
        let since = inner.acted[&inner.host].0;
        let now = inner.now;
        let passed = |from: DateTime<Utc>| (now - from).to_std().unwrap_or_default();
        let mut here = Here {
            connected_for: passed(since),
            ..Here::default()
        };
        for (host, (first, last)) in &inner.acted {
            if now - *last < Span::seconds(60) {
                let unpushable = inner.unpushable.get(host);
                let there = Host {
                    barred: unpushable
                        .map(|at| ("this-repository".to_string(), passed(*at)))
                        .into_iter()
                        .collect(),
                    connected_for: passed(since.max(*first)),
                    last_seen_at: last.to_rfc3339_opts(SecondsFormat::Millis, true),
                    facts: Facts {
                        signer: match inner.said_signers.get(host) {
                            Some(signer) => Some(signer.clone()),
                            None => inner.signer.clone(),
                        },
                        signer_key: Some(host.clone()),
                        ..Facts::default()
                    },
                };
                here.hosts.insert(host.clone(), there);
            } else if *last >= since {
                here.left.insert(host.clone(), passed(*last));
            }
        }
        Ok(Connected::Here(here))
    }

    fn connected_anew(&self, branch: &str) -> Result<Connected> {
        {
            let mut inner = self.0 .0.locked();
            let now = inner.now;
            for host in std::mem::take(&mut inner.back) {
                inner.acted.insert(host, (now, now));
            }
        }
        self.connected(branch)
    }

    fn remote_said(&self, branch: &str, said: RemoteSaid) -> Result<()> {
        let mut inner = self.0 .0.locked();
        let host = inner.host.clone();
        if inner.stopped.as_ref() == Some(&host) {
            return Ok(());
        }
        let now = World::since_epoch(&inner);
        let barred = inner.barred.entry(host.clone()).or_default();
        match said {
            RemoteSaid::Unreached => barred.unreached("this", now),
            RemoteSaid::LeadRefused => barred.refused("this", branch, now),
            RemoteSaid::Answered => barred.answered("this"),
            RemoteSaid::LeadMoved => barred.moved("this", branch),
        }
        match barred.repositories().is_empty() {
            true => drop(inner.unpushable.remove(&host)),
            false => {
                let at = inner.now;
                inner.unpushable.entry(host.clone()).or_insert(at);
            }
        }
        inner.remote_said.push((host, said));
        Ok(())
    }

    fn remote_waits(&self, branch: &str, lease: std::time::Duration) -> Result<RemoteWaits> {
        let inner = self.0 .0.locked();
        let now = World::since_epoch(&inner);
        let barred = inner.barred.get(&inner.host);
        Ok(
            barred.map_or_else(RemoteWaits::default, |barred| RemoteWaits {
                remote: !barred.may_ask("this", lease, now),
                lead_ref: barred
                    .of_ref("this", branch, lease, now)
                    .map(|waited| waited == Waited::Ended),
            }),
        )
    }

    fn shows(&self, alive: Alive) -> Result<()> {
        World::show(&mut self.0 .0.locked(), alive);
        Ok(())
    }

    fn beats(&self) -> Result<BTreeMap<String, (String, Alive)>> {
        let inner = self.0 .0.locked();
        let beats = inner.beats.clone();
        Ok(beats
            .into_iter()
            .map(|(h, (n, b))| (h, (n.to_string(), b)))
            .collect())
    }

    fn observed_beat(&self, host: &str) -> Result<Option<(String, String)>> {
        let inner = self.0 .0.locked();
        Ok(inner
            .seen_beats
            .get(&(inner.host.clone(), host.to_string()))
            .cloned())
    }

    fn held_pushed(&self, branch: &str) -> Result<Option<String>> {
        let inner = self.0 .0.locked();
        let key = (inner.host.clone(), branch.to_string());
        Ok(inner.held_pushed.get(&key).cloned())
    }

    fn note_held_pushed(&self, branch: &str, at: &str) -> Result<()> {
        let mut inner = self.0 .0.locked();
        let key = (inner.host.clone(), branch.to_string());
        inner.held_pushed.insert(key, at.into());
        Ok(())
    }

    /// Each host's own, as its files keep them.
    fn pool_waits(&self, branch: &str) -> Result<BTreeMap<String, String>> {
        let inner = self.0 .0.locked();
        let key = (inner.host.clone(), branch.to_string());
        Ok(inner.pool_waits.get(&key).cloned().unwrap_or_default())
    }

    fn keep_pool_waits(&self, branch: &str, waits: &BTreeMap<String, String>) -> Result<()> {
        let mut inner = self.0 .0.locked();
        let key = (inner.host.clone(), branch.to_string());
        inner.pool_waits.insert(key, waits.clone());
        Ok(())
    }

    fn observe_beat(&self, host: &str, marker: &str, at: &str) -> Result<()> {
        let mut inner = self.0 .0.locked();
        let key = (inner.host.clone(), host.to_string());
        inner.seen_beats.insert(key, (marker.into(), at.into()));
        Ok(())
    }

    fn observed(&self, branch: &str) -> Result<Option<(u64, String)>> {
        let inner = self.0 .0.locked();
        Ok(inner
            .seen
            .get(&(inner.host.clone(), branch.to_string()))
            .cloned())
    }

    fn observe(&self, branch: &str, version: u64, at: &str) -> Result<()> {
        let mut inner = self.0 .0.locked();
        let key = (inner.host.clone(), branch.to_string());
        inner.seen.insert(key, (version, at.to_string()));
        Ok(())
    }

    fn lock<'a>(&'a self, branch: &str) -> Result<Option<Box<dyn Guard + 'a>>> {
        let mut inner = self.0 .0.locked();
        World::acts(&mut inner);
        if !inner.locks.insert(branch.into()) {
            return Ok(None);
        }
        Ok(Some(Box::new(FakeGuard {
            world: &self.0,
            branch: branch.into(),
        })))
    }

    fn wait_lock<'a>(&'a self, branch: &str) -> Result<Box<dyn Guard + 'a>> {
        // One thread: a held lock would never be let go.
        self.lock(branch)?
            .ok_or_else(|| anyhow!("{branch}'s lock is held, and nothing here lets it go"))
    }

    /// As the host holds them: no read afresh is counted.
    fn read_held(&self, branch: &str) -> Result<Snapshot> {
        let read = self.read(branch);
        let inner = self.0 .0.locked();
        inner
            .state_reads
            .set(inner.state_reads.get().saturating_sub(1));
        read
    }

    fn read(&self, branch: &str) -> Result<Snapshot> {
        let then = self.0 .0.locked().before_read.take();
        if let Some(then) = then {
            then(&self.0);
        }
        let inner = self.0 .0.locked();
        inner.state_reads.set(inner.state_reads.get() + 1);
        if let Some(said) = inner.failed_state.get(branch) {
            bail!("{said}");
        }
        let key = (World::kept(&inner, branch), branch.to_string());
        // A pool's machine that has asked no remote holds none of the
        // records a remote keeps.
        if inner.holding_nothing.contains(&inner.host) && !key.0.starts_with("here@") {
            return Ok(Snapshot::default());
        }
        if let Some(said) = World::state_refused(&inner, branch) {
            // Answered from what was last read, when there is any.
            if !inner.lines.get(&key).is_some_and(|l| l.version > 0) {
                return Err(World::refused(format!("refs/sluice/state/{branch}"), &said));
            }
        }
        Ok(match inner.lines.get(&key) {
            Some(l) => {
                let live =
                    |(p, _): &(&String, &Vec<u8>)| *p != "version" && finished_name(p).is_none();
                let files = l.files.iter().filter(live);
                let mut files = files.map(|(p, b)| (p.clone(), b.clone())).collect();
                World::with_kept(&inner, branch, &mut files);
                World::facts(&inner, branch).lay_in(&mut files);
                Snapshot {
                    version: l.version,
                    files,
                }
            }
            // What is so on this host alone needs no event of the branch.
            None => {
                let mut files = BTreeMap::new();
                World::facts(&inner, branch).lay_in(&mut files);
                Snapshot { version: 0, files }
            }
        })
    }

    fn read_finished(&self, branch: &str, name: &str) -> Result<Option<Vec<u8>>> {
        Ok(self.read_all_finished(branch)?.remove(name))
    }

    fn read_all_finished(&self, branch: &str) -> Result<BTreeMap<String, Vec<u8>>> {
        let inner = self.0 .0.locked();
        if let Some(said) = inner.failed_state.get(branch) {
            bail!("{said}");
        }
        let key = (World::kept(&inner, branch), branch.to_string());
        let mut files = inner
            .lines
            .get(&key)
            .map(|l| {
                l.files
                    .iter()
                    .filter_map(|(p, b)| Some((finished_name(p)?.to_string(), b.clone())))
                    .collect()
            })
            .unwrap_or_default();
        World::with_kept(&inner, branch, &mut files);
        Ok(files)
    }

    /// Every copy of the store that the fakes hold is one, so a commit is
    /// passed over exactly where the branch, or the count of numbers, moved
    /// from what it was made on.
    fn commit(&self, branch: &str, mut commit: StoreCommit) -> Result<Written> {
        let then = self.0 .0.locked().before_commit.take();
        if let Some(then) = then {
            then(&self.0);
        }
        let read = self.read_held(branch)?;
        let mut inner = self.0 .0.locked();
        if inner.crash_writes > 0 {
            inner.crash_writes -= 1;
            World::stops(&mut inner);
            bail!("crashed before writing {branch}'s records");
        }
        if inner.interfere > 0 {
            inner.interfere -= 1;
            let home = World::kept(&inner, branch);
            inner
                .lines
                .entry((home, branch.into()))
                .or_default()
                .version += 1;
            return Ok(Written::Refused);
        }
        if read.version != commit.read_at {
            return Ok(Written::Refused);
        }
        let is = inner.refused_events;
        if let Some(at) = is.and_then(|is| commit.events.iter().position(is)) {
            let words = "it is too large".into();
            return Err(EventRefused { at, words }.into());
        }
        let client = inner.host.clone();
        let own = inner.own.get(&(client.clone(), branch.to_string()));
        let out = own.is_some_and(|own| own.push == Pushing::Out);
        let cancels = |e: &Event| matches!(e, Event::LandingCancelled(_));
        if out && !commit.push_out && commit.events.iter().any(cancels) {
            return Ok(Written::Refused);
        }
        for event in &mut commit.events {
            if let (Event::WorkSubmitted(e), Some(head)) = (event, inner.submits.take()) {
                e.head_revision = head.0;
            }
        }
        let mut line = BranchLine::load(branch, read)?;
        // A branch that the store orders has all of a commit or none of it.
        let ordered = !World::kept(&inner, branch).starts_with("here@");
        if ordered && World::falls(&inner, &line, &commit.events, &commit.files) {
            return Ok(Written::Refused);
        }
        for event in &commit.events {
            World::stands(&mut inner, &mut line, event, &commit.files);
        }
        for (digest, printed) in &commit.files.outputs {
            let at = printed.located(&commit.files.folder, digest);
            let at = at.run.into_iter().chain(at.checks.into_values());
            let texts = printed.run.iter().chain(printed.checks.values()).cloned();
            inner.logs.extend(at.zip(texts));
        }
        for mut kept in commit.submitters {
            // The store's order gave the number.
            let number = commit.events.iter().find_map(|event| match event {
                Event::WorkSubmitted(e) if e.head_revision == kept.head.0 => {
                    inner.numbers.get(&e.submission_id).copied()
                }
                _ => None,
            });
            kept.submission = number.unwrap_or(kept.submission);
            let here = inner.kept_here.entry((client.clone(), branch.into()));
            here.or_default().submitters.insert(kept.submission, kept);
        }
        inner.events.extend(commit.events);
        Ok(Written::Written(World::put(
            &mut inner,
            branch,
            line.changes(),
        )))
    }

    /// The act is made at once, on the thread that asks. One that a stopped
    /// process or another host began is looked at first, as the real queues
    /// have it. A call that fails stands for the process's own end, so the
    /// act stays open.
    fn work(&self, branch: &str, act: &OpenAct, hand: &dyn Hand) -> Result<()> {
        let begun_here = self.0 .0.locked().acts_begun.remove(&act.id);
        let looked = match begun_here {
            true => Looked::NotDone,
            false => hand.look(act)?,
        };
        let came = match looked {
            Looked::Happened(came) => came,
            Looked::NotDone => hand.run(act)?,
            Looked::Unknown(why) => ActCame::unknown(why),
        };
        loop {
            let read = self.read_held(branch)?;
            let read_at = read.version;
            let turn = {
                let inner = self.0 .0.locked();
                Turn {
                    at: inner.now.to_rfc3339_opts(chrono::SecondsFormat::Secs, true),
                    id: new_id(&inner.host, branch),
                    host: inner.host.clone(),
                    client: inner.host.clone(),
                    repository: "o/r".into(),
                    outputs: String::new(),
                }
            };
            let mut line = BranchLine::load(branch, read)?;
            line.own = self.own(branch)?;
            let name = match line.own.on_remote {
                true => BranchKey::with_remote("o/r", branch),
                false => BranchKey::with_no_remote("o/r", &turn.client, branch),
            };
            let state = QueueBranch {
                line,
                turn,
                passed_over: Vec::new(),
            };
            let commit = StoreCommit {
                read_at,
                events: end_of(&name, &state, act, came.clone()),
                ..StoreCommit::default()
            };
            if commit.events.is_empty() {
                return Ok(());
            }
            if let Written::Written(_) = self.commit(branch, commit)? {
                return Ok(());
            }
        }
    }

    fn facts(&self, branch: &str) -> Result<Option<Vec<u8>>> {
        let inner = self.0 .0.locked();
        Ok(Some(World::facts(&inner, branch).to_bytes()))
    }

    fn keep_facts(
        &self,
        branch: &str,
        events: Vec<HostEvent>,
        tries: BTreeMap<String, u64>,
    ) -> Result<()> {
        let mut inner = self.0 .0.locked();
        if inner.crash_writes > 0 && !events.is_empty() {
            inner.crash_writes -= 1;
            World::stops(&mut inner);
            bail!("crashed before writing what is so of {branch} on this host");
        }
        let key = (inner.host.clone(), branch.to_string());
        let new = events.into_iter().map(|event| (key.clone(), event));
        inner.facts_waiting.extend(new);
        inner.facts_tries.insert(key, tries);
        if inner.facts_refused.is_some() {
            return Ok(());
        }
        let own = inner.host.clone();
        let waiting = std::mem::take(&mut inner.facts_waiting);
        let (here, others) = waiting.into_iter().partition(|((of, _), _)| *of == own);
        inner.facts_waiting = others;
        let here: Vec<((String, String), HostEvent)> = here;
        for (key, event) in here {
            inner.host_events.push((key.0.clone(), event.clone()));
            inner.facts.entry(key).or_default().read(&event);
        }
        Ok(())
    }

    fn with_problems(&self) -> Result<Vec<String>> {
        let inner = self.0 .0.locked();
        let open = World::with_facts(&inner, |f| !f.problems.is_empty());
        Ok(open.into_iter().collect())
    }

    fn facts_refused(&self) -> Option<String> {
        self.0 .0.locked().facts_refused.clone()
    }

    fn keep_wait_behind(
        &self,
        branch: &str,
        submission: u64,
        behind: u64,
        why: BesideWhy,
    ) -> Result<()> {
        let mut inner = self.0 .0.locked();
        let host = inner.host.clone();
        let here = inner.kept_here.entry((host, branch.into())).or_default();
        here.waits_behind.insert(submission, (behind, why));
        Ok(())
    }

    fn branches(&self) -> Result<Vec<String>> {
        let inner = self.0 .0.locked();
        if let Some(said) = &inner.failed_list {
            bail!("{said}");
        }
        let own = own_home(&inner.host);
        let mut all: Vec<String> = inner
            .lines
            .iter()
            .filter(|((h, _), l)| l.version > 0 && (*h == own || !h.starts_with("here@")))
            .map(|((_, b), _)| b.clone())
            .collect();
        // A branch that this host refused a write of is shown with it.
        all.extend(World::with_facts(&inner, |f| !f.writes.is_empty()));
        all.sort();
        all.dedup();
        Ok(all)
    }

    /// Pushed where the remote lacks it, and only by a host that holds it.
    fn publish_head(&self, branch: &str, head: &Rev) -> Result<bool> {
        let mut inner = self.0 .0.locked();
        if inner.remote_heads.contains(head) {
            return Ok(false);
        }
        let host = inner.host.clone();
        if !World::held_by(&inner, &host, head) {
            bail!(
                "pushing the head {head} to origin failed: src refspec {head} does not match any"
            );
        }
        let tip = inner.refs.get(branch).cloned();
        if let Some(words) = tip.and_then(|tip| World::workflow_barred(&inner, &tip, head)) {
            bail!("pushing refs/sluice/heads/{head} to origin failed: {words}");
        }
        let fails = inner.head_push_fails.take();
        let name = format!("refs/sluice/heads/{head}");
        let said = format!("pushing {name} to origin failed");
        if let Some(HeadPush::Refused(words)) = &fails {
            bail!("{said}: {words}");
        }
        let unanswered = PushUnanswered {
            said: format!("{said}: the push went unanswered"),
            remote: "origin".into(),
            name,
            head: head.clone(),
        };
        if fails == Some(HeadPush::Unread(Unread::Lost)) {
            return Err(unanswered.into());
        }
        inner.remote_heads.insert(head.clone());
        inner.head_pushes += 1;
        inner.published.push(head.clone());
        match fails {
            Some(_) => Err(unanswered.into()),
            None => Ok(true),
        }
    }

    /// Removed where the remote holds it.
    fn unpublish_head(&self, _branch: &str, head: &Rev) -> Result<()> {
        let mut inner = self.0 .0.locked();
        if inner.remote_heads.remove(head) {
            inner.head_removals += 1;
        }
        Ok(())
    }

    /// An act's ask of the remote the branch is on, counted as a fetch:
    /// every head submitted to it and every candidate the remote holds of
    /// it come to the host.
    fn fetch_work(&self, branch: &str) -> Result<()> {
        if let Some(through) = self.0.through_for(branch) {
            return through(&mut || self.0.call_remote(branch));
        }
        let mut inner = self.0 .0.locked();
        if inner.remote.contains_key(branch) {
            inner.fetches += 1;
        }
        if let Some(said) = World::state_refused(&inner, branch) {
            return Err(World::refused(
                format!("refs/sluice/combinations/{branch}/*"),
                &said,
            ));
        }
        for head in inner.remote_heads.clone() {
            World::fetched_here(&mut inner, &head);
        }
        let fetched: Vec<Rev> = inner
            .candidates
            .iter()
            .filter(|((b, _), _)| b == branch)
            .map(|(_, rev)| rev.clone())
            .collect();
        for rev in fetched {
            inner.lacking.remove(&rev);
            World::fetched_here(&mut inner, &rev);
        }
        Ok(())
    }

    /// Pushed where the remote lacks it at `rev`.
    fn publish_candidate(&self, branch: &str, id: &str, rev: &Rev) -> Result<bool> {
        let mut inner = self.0 .0.locked();
        let asked = |e: &Event| matches!(e, Event::CheckRequested(e) if e.check_request_id == id);
        if let Some(why) = inner
            .asked_unpublished
            .as_ref()
            .filter(|_| inner.events.iter().any(asked))
        {
            bail!("pushing refs/sluice/combinations/{branch}/{id}: {why}");
        }
        let key = (branch.to_string(), id.to_string());
        if inner.candidates.get(&key) == Some(rev) {
            return Ok(false);
        }
        let tip = inner.refs.get(branch).cloned();
        if let Some(words) = tip.and_then(|tip| World::workflow_barred(&inner, &tip, rev)) {
            bail!("pushing refs/sluice/combinations/{branch}/{id}: {words}");
        }
        inner.candidates.insert(key, rev.clone());
        inner.combination_pushes += 1;
        Ok(true)
    }

    /// Removed where the remote holds it.
    fn unpublish_candidate(&self, branch: &str, id: &str) -> Result<()> {
        let mut inner = self.0 .0.locked();
        if inner
            .candidates
            .remove(&(branch.to_string(), id.to_string()))
            .is_some()
        {
            inner.combination_removals += 1;
        }
        Ok(())
    }

    /// The candidate comes to the host where the remote holds it.
    fn fetch_candidate(&self, branch: &str, id: &str) -> Result<()> {
        let mut inner = self.0 .0.locked();
        if let Some(said) = World::state_refused(&inner, branch) {
            return Err(World::refused(
                format!("refs/sluice/combinations/{branch}/{id}"),
                &said,
            ));
        }
        let host = inner.host.clone();
        inner
            .candidate_fetches
            .push((host, branch.into(), id.into()));
        if let Some(rev) = inner.candidates.get(&(branch.to_string(), id.to_string())) {
            let rev = rev.clone();
            inner.lacking.remove(&rev);
            World::fetched_here(&mut inner, &rev);
        }
        Ok(())
    }

    fn stale(&self, branch: &str) -> Option<ReadRefused> {
        let inner = self.0 .0.locked();
        let key = (inner.host.clone(), branch.to_string());
        let said = World::state_refused(&inner, branch)
            .or_else(|| inner.refused_fetch.get(&key).cloned())?;
        Some(ReadRefused {
            remote: "origin".into(),
            asked: format!("refs/sluice/state/{branch}"),
            said,
            note: None,
        })
    }

    fn refusal(&self, branch: &str) -> Result<Option<Vec<u8>>> {
        let inner = self.0 .0.locked();
        let key = (inner.host.clone(), branch.to_string());
        Ok(inner.refusals.get(&key).cloned())
    }

    fn keep_refusal(&self, branch: &str, doc: Option<&[u8]>) -> Result<()> {
        let mut inner = self.0 .0.locked();
        let key = (inner.host.clone(), branch.to_string());
        match doc {
            Some(doc) => inner.refusals.insert(key, doc.to_vec()),
            None => inner.refusals.remove(&key),
        };
        Ok(())
    }

    fn intake_refusal(&self, branch: &str) -> Result<Option<Vec<u8>>> {
        let inner = self.0 .0.locked();
        let key = (inner.host.clone(), branch.to_string());
        Ok(inner.intake_refusals.get(&key).cloned())
    }

    fn keep_intake_refusal(&self, branch: &str, doc: Option<&[u8]>) -> Result<()> {
        let mut inner = self.0 .0.locked();
        let key = (inner.host.clone(), branch.to_string());
        match doc {
            Some(doc) => inner.intake_refusals.insert(key, doc.to_vec()),
            None => inner.intake_refusals.remove(&key),
        };
        Ok(())
    }

    fn pool_refusal(&self, branch: &str) -> Result<Option<Vec<u8>>> {
        let inner = self.0 .0.locked();
        let key = (inner.host.clone(), branch.to_string());
        Ok(inner.pool_refusals.get(&key).cloned())
    }

    fn keep_pool_refusal(&self, branch: &str, doc: Option<&[u8]>) -> Result<()> {
        let mut inner = self.0 .0.locked();
        let key = (inner.host.clone(), branch.to_string());
        match doc {
            Some(doc) => inner.pool_refusals.insert(key, doc.to_vec()),
            None => inner.pool_refusals.remove(&key),
        };
        Ok(())
    }

    fn open_in(&self, branch: &str, client: &str) -> Result<Option<Vec<u64>>> {
        let of = (branch.into(), client.into());
        Ok(self.0 .0.locked().open_elsewhere.get(&of).cloned())
    }

    fn next_number(&self, _branch: &str) -> Result<NextNumber> {
        Ok(NextNumber {
            number: self.0 .0.locked().next_id,
            starts: false,
        })
    }

    /// From their own log, the lines `ask` names.
    fn results_for(&self, _: &str, ask: &ResultAsk) -> Result<Vec<u8>> {
        let inner = self.0 .0.locked();
        if let Some(words) = &inner.results_fail {
            bail!("{words}");
        }
        Ok(ask.answer(&inner.results))
    }

    /// Each host's key has the host's name.
    fn own_key(&self) -> Result<Option<String>> {
        Ok(Some(self.0 .0.locked().host.clone()))
    }

    fn own_public(&self) -> Result<Option<String>> {
        Ok(Some(format!("ssh-ed25519 KEY-{}", self.0 .0.locked().host)))
    }

    fn lists(&self, _: &str, _: &Rev, who: &Signs) -> Result<bool> {
        Ok(!self
            .0
             .0
            .locked()
            .unlisted
            .iter()
            .any(|key| who.key.as_ref() == Some(key)))
    }

    fn has_another_clone(&self) -> Result<bool> {
        Ok(self.0 .0.locked().another_clone)
    }

    fn signed(&self, _: &str, lines: &[u8]) -> Result<Signed> {
        World::signed(&self.0 .0.locked(), lines)
    }

    fn counted(&self, _: &str, runs: Vec<SignedRun>) -> Result<Signed> {
        Ok(Signed {
            counted: runs
                .iter()
                .flat_map(|run| payload_of(&run.payload))
                .collect(),
            runs,
        })
    }

    fn outputs(&self) -> String {
        let folder = self.0 .0.locked().outputs.clone();
        folder.unwrap_or_else(|| "outputs".into())
    }

    fn progress(&self, branch: &str) -> Result<BTreeMap<String, Vec<TaskProgress>>> {
        Ok(self
            .0
             .0
            .locked()
            .progress
            .get(branch)
            .cloned()
            .unwrap_or_default())
    }

    fn put_progress(
        &self,
        branch: &str,
        candidate: &str,
        tasks: Option<&[TaskProgress]>,
    ) -> Result<()> {
        let mut inner = self.0 .0.locked();
        // As a round's: kept under the branch's lock.
        if !inner.locks.contains(branch) {
            bail!("keeping {branch}'s tasks without holding its lock");
        }
        let kept = inner.progress.entry(branch.into()).or_default();
        match tasks {
            Some(t) => {
                kept.insert(candidate.into(), t.to_vec());
            }
            None => {
                kept.remove(candidate);
            }
        }
        Ok(())
    }
}

impl Clock for FakeClock {
    fn now(&self) -> DateTime<Utc> {
        let mut inner = self.0 .0.locked();
        if !inner.clock_stopped {
            inner.now += Span::seconds(1);
        }
        inner.now
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// The fake runner lists a tree's own tasks: every one of the world's
    /// but those the tree drops. It refuses in the words a test gives, it
    /// cannot be started where a test says so, a start is refused as the
    /// list is, one command is asked nothing, and each ask is counted.
    #[test]
    fn the_fakes_list_the_tasks_a_tree_gives() {
        let f = Fakes::new();
        let w = &f.world;
        w.task("a:test", "a/");
        w.tagged_task("b:test", "b/", "fast");
        let tip = w.init("main", &[("a/x", "1")]);
        let less = w.work(&tip, &[("b/gone", Some("yes"))]);
        let broken = w.work(&tip, &[("moon.yml", Some("tasks: ["))]);
        w.drops_when("b:test", |t| t.contains_key("b/gone"));
        w.refuses_list_when("moon.yml: not YAML", |t| t.contains_key("moon.yml"));
        let listing = |runner: &str| Listing {
            entries: ["#gate", "a:test", "#fast", "b:test", "#nope"]
                .map(String::from)
                .to_vec(),
            tests: Settings::from([("runner".into(), Setting::Text(runner.into()))]),
        };
        let moon = listing("moon");
        let given = |missing: &[&str]| Listed::Given {
            missing: missing.iter().map(|m| m.to_string()).collect(),
        };
        assert_eq!(f.tests.listed(&tip, &moon).unwrap(), given(&["#nope"]));
        let lost = given(&["#fast", "b:test", "#nope"]);
        assert_eq!(f.tests.listed(&less, &moon).unwrap(), lost);
        let refused = Listed::Refused("moon.yml: not YAML".into());
        assert_eq!(f.tests.listed(&broken, &moon).unwrap(), refused);
        let here = Path::new("/w");
        assert_eq!(f.tests.listed_in(here, &moon).unwrap(), given(&["#nope"]));
        w.worktree_at(here, &less);
        assert_eq!(f.tests.listed_in(here, &moon).unwrap(), lost);
        let reading = Reading {
            required: vec!["a:test".into()],
            tests: moon.tests.clone(),
            pairs: vec![(tip.clone(), less.clone())],
            listing: Some(moon.clone()),
        };
        let e = f.tests.reads(&reading).unwrap_err();
        assert!(sluice_seams::settings_refused(&e).is_some(), "{e:#}");
        assert_eq!(w.asked_lists().len(), 6);
        assert_eq!(w.asked_lists()[4].0, "/w");
        w.list_fails(Some("no moon"));
        let e = f.tests.listed(&tip, &moon).unwrap_err();
        assert!(sluice_seams::start_failed(&e).is_some(), "{e:#}");
        let command = f.tests.listed(&tip, &listing("command")).unwrap();
        assert_eq!(command, Listed::NotAsked);
        assert_eq!(w.asked_lists().len(), 7);

        let refusal = SettingsRefusal {
            file: "ci.yml".into(),
            why: "not YAML".into(),
            ..SettingsRefusal::default()
        };
        w.refuses_workflow(refusal.clone(), "jobs: [");
        let read = |text: &str, landed: bool| {
            let tree = Files::from([("ci.yml", text)]);
            let read = |tree| TreeRead {
                pools: Vec::new(),
                tree,
            };
            let of = WorkflowsOf {
                tree: read(&tree),
                own: None,
                cut_from: None,
                followed: landed.then(|| read(&tree)),
            };
            f.tests.workflows(&of).unwrap()
        };
        assert_eq!(read("jobs: [", false), [refusal]);
        assert_eq!(read("jobs: {}", false), []);
        assert_eq!(read("jobs: [", true), []);
        assert_eq!(w.workflow_asks().len(), 3);
    }

    /// Of three commits on `main` past a head, two that change
    /// `src/lib.rs` and one that changes only `README.md`, the fakes name
    /// the two that change the path, newest first, each with its subject,
    /// and, at most one, the newer and a count of one more; none where the
    /// head holds them, or no path is given.
    #[test]
    fn the_fakes_name_the_commits_that_change_the_paths() {
        let f = Fakes::new();
        let tip = f
            .world
            .init("main", &[("src/lib.rs", "1\n"), ("README.md", "a\n")]);
        let head = f.world.work(&tip, &[("src/lib.rs", Some("2\n"))]);
        let first = f
            .world
            .work_saying(&tip, &[("src/lib.rs", Some("3\n"))], "first change");
        let readme = f
            .world
            .work_saying(&first, &[("README.md", Some("b\n"))], "the readme");
        let second = f
            .world
            .work_saying(&readme, &[("src/lib.rs", Some("4\n"))], "second change");
        let paths = ["src/lib.rs".to_string()];
        let named = |onto: &Rev, most| f.branch.contesting(onto, &head, &paths, most).unwrap();
        let commit = |revision: &Rev, subject: &str| ContestingCommit {
            revision: revision.clone(),
            subject: subject.into(),
        };
        assert_eq!(
            named(&second, 10),
            (
                vec![
                    commit(&second, "second change"),
                    commit(&first, "first change")
                ],
                0
            )
        );
        assert_eq!(
            named(&second, 1),
            (vec![commit(&second, "second change")], 1)
        );
        assert_eq!(
            f.branch.contesting(&second, &second, &paths, 10).unwrap(),
            (Vec::new(), 0),
            "the head holds them"
        );
        assert!(f
            .branch
            .contesting(&second, &head, &[], 10)
            .unwrap()
            .0
            .is_empty());
    }

    fn flaky_of(test: &str, branch: &str) -> sluice_seams::QuarantineEvent {
        sluice_seams::QuarantineEvent::Flaky {
            task: "app:test".into(),
            test: test.into(),
            branch: branch.into(),
            revision: "r1".into(),
            combination: "c1".into(),
            found_at: "2026-12-14T10:00:00Z".into(),
            cause: None,
        }
    }

    /// The fake list applies its events as the store's table does: found,
    /// quarantined, its passes counted by each end of a run and started again
    /// by a failure, released, and found or asked for again with no passes;
    /// and it keeps each event added.
    #[test]
    fn the_fake_list_applies_its_events_as_the_store_does() {
        use sluice_seams::{Quarantine as _, QuarantineEvent as E, QuarantineState as S};
        let f = Fakes::new();
        f.world.init("main", &[]);
        let test = "app::cli::a_refund_is_refused";
        let ran = |failed: &[&str], passed: &[&str]| {
            let result = serde_json::json!([{
                "check": "app:test", "cache_key": "k", "outcome": "passed",
                "outcome_for_gate": "passed", "not_counted_reason": null, "from_cache": false,
                "never_cached": false, "failed_dependencies": [], "missing_input_file": null,
                "error_message": null, "duration_ms": 9, "attempt_count": 1, "cpu_ms": null,
                "peak_memory_bytes": null, "failed_tests": [], "failed_test_count": 0,
                "quarantined_tests_passed": passed, "quarantined_tests_failed": failed,
                "test_report_sha256": null,
            }]);
            let result: Vec<_> = serde_json::from_value(result).unwrap();
            count_passes(&mut f.world.0.locked().quarantine, &result);
        };
        let add = |events: &[E]| f.quarantine.add(events).unwrap();
        add(&[flaky_of(test, "bolt/x")]);
        let rows = f.quarantine.list().unwrap();
        assert_eq!(
            (rows.len(), rows[0].state, rows[0].branch.as_deref()),
            (1, S::Flaky, Some("bolt/x"))
        );
        // A result of a test not quarantined counts nothing.
        ran(&[], &[test]);
        assert_eq!(f.quarantine.rows()[0].passes, 0);
        add(&[
            E::Quarantined {
                task: "app:test".into(),
                test: test.into(),
                approvals: vec![Approval {
                    artifact: "e".repeat(64),
                    approver: "member-7f3a".into(),
                    at: FakeApprovals::AT.into(),
                    signature: FakeApprovals::SIGNATURE.into(),
                }],
                quarantined_at: "2026-12-14T10:01:00Z".into(),
                cause: None,
            },
            // Found again while quarantined, it stays as it is.
            flaky_of(test, "main"),
        ]);
        ran(&[], &[test]);
        ran(&[], &[test]);
        ran(&["another"], &[]);
        let row = &f.quarantine.rows()[0];
        assert_eq!(
            (row.state, row.passes, row.branch.as_deref()),
            (S::Quarantined, 2, Some("bolt/x"))
        );
        assert_eq!(row.approvers, ["member-7f3a"]);
        ran(&[test], &[]);
        assert_eq!(f.quarantine.rows()[0].passes, 0);
        ran(&[], &[test]);
        ran(&[test], &[]);
        assert_eq!(f.quarantine.rows()[0].passes, 0);
        let released = E::Released {
            task: "app:test".into(),
            test: test.into(),
            passes: 3,
            released_at: "2026-12-15T10:00:00Z".into(),
            cause: None,
        };
        add(std::slice::from_ref(&released));
        let row = &f.quarantine.rows()[0];
        assert_eq!((row.state, row.passes), (S::Released, 3));
        add(&[flaky_of(test, "main")]);
        let row = &f.quarantine.rows()[0];
        assert_eq!(
            (row.state, row.passes, row.branch.as_deref()),
            (S::Flaky, 0, Some("main"))
        );
        assert_eq!(row.released_at, None);
        f.quarantine.set(Vec::new());
        add(&[E::Requested {
            task: "app:test".into(),
            test: test.into(),
            branch: "bolt/x".into(),
            revision: "r3".into(),
            combination: "c3".into(),
            requested_at: "2026-12-16T10:00:00Z".into(),
            cause: None,
        }]);
        let row = &f.quarantine.rows()[0];
        assert_eq!(
            (row.state, row.combination.as_deref()),
            (S::Flaky, Some("c3"))
        );
        assert_eq!(f.quarantine.added().len(), 6);
        assert_eq!(f.quarantine.repository(), "acme/shop");
    }

    /// A fake list scripted not to read fails each read with its words, and
    /// one scripted not to add refuses each add, adding nothing, until each
    /// is let through again.
    #[test]
    fn a_fake_list_that_cannot_be_read_says_why() {
        use sluice_seams::Quarantine as _;
        let f = Fakes::new();
        f.quarantine.unread(Some("sluice_local is not open"));
        assert_eq!(
            f.quarantine.list().unwrap_err().to_string(),
            "sluice_local is not open"
        );
        f.quarantine.unread(None);
        assert!(f.quarantine.list().unwrap().is_empty());
        f.quarantine.add_fails(Some("the disk is full"));
        let refused = f.quarantine.add(&[flaky_of("t", "main")]).unwrap_err();
        assert!(
            refused.to_string().contains("the disk is full"),
            "{refused}"
        );
        assert!(f.quarantine.rows().is_empty() && f.quarantine.added().is_empty());
        f.quarantine.add_fails(None);
        f.quarantine.add(&[flaky_of("t", "main")]).unwrap();
        assert_eq!(f.quarantine.rows().len(), 1);
    }

    /// The fake approvals read no approval with nothing scripted, each
    /// approval of an artifact in its own drive alone, whole, and fail with
    /// the words scripted until a read is let through again.
    #[test]
    fn fake_approvals_answer_as_scripted() {
        let f = Fakes::new();
        let (head, other) = ("a".repeat(40), "b".repeat(40));
        assert!(f.approvals.approvals("local", &head).unwrap().is_empty());
        f.approvals.approve("local", &head, "member-7f3a");
        f.approvals.approve("local", &head, "member-91c2");
        let read = f.approvals.approvals("local", &head).unwrap();
        assert_eq!(
            read.iter().map(|a| a.approver.as_str()).collect::<Vec<_>>(),
            ["member-7f3a", "member-91c2"]
        );
        assert_eq!(
            read[0],
            Approval {
                artifact: head.clone(),
                approver: "member-7f3a".into(),
                at: FakeApprovals::AT.into(),
                signature: FakeApprovals::SIGNATURE.into(),
            }
        );
        assert!(f.approvals.approvals("local", &other).unwrap().is_empty());
        assert!(f.approvals.approvals("acme", &head).unwrap().is_empty());
        // Another process on the host reads what this one scripted.
        let peer = Fakes::of(f.world.clone());
        assert_eq!(peer.approvals.approvals("local", &head).unwrap().len(), 2);
        f.approvals
            .unread(Some("rollway_local could not be read: locked"));
        let said = f.approvals.approvals("local", &head).unwrap_err();
        assert_eq!(said.to_string(), "rollway_local could not be read: locked");
        f.approvals.unread(None);
        f.approvals.withdraw("local", &head);
        assert!(f.approvals.approvals("local", &head).unwrap().is_empty());
    }
    use sluice_seams::Decided;

    const SIGNED: &str = "[tests]\nrunner = \"fake\"\n\n[checkout]\n\n\
        [branches.\"bolt/*\"]\nrequire = [\"#gate\"]\nremote = \"origin\"\n\
        trust = [\"box\"]\n\n[signers.box]\nssh = \"box ssh-ed25519 AAAA\"\n";
    /// Two hosts of one remote have one lead ref of a branch and a copy of it
    /// each. A landing of the former lead moves nothing and says who leads,
    /// a lost answer leaves each host to read what stands, and a removed
    /// branch leaves no lead ref. A branch on no remote has none.
    #[test]
    fn a_branchs_lead_ref_is_moved_with_it_or_neither_is() {
        let f = Fakes::new();
        let w = &f.world;
        let base = w.init("bolt/x", &[("a/lib", "a1")]);
        let to = w.work(&base, &[("a/lib", Some("a2"))]);
        let holder = |host: &str, take| Holder {
            client: host.into(),
            host: host.into(),
            take,
        };
        let (a, b) = (holder("a", 1), holder("b", 2));
        let store = ["a".to_string(), "b".to_string()];
        let take = |by: &Holder| {
            w.be_host(&by.host);
            f.branch
                .take_lead("bolt/x", by, Over::Store(&store))
                .unwrap()
        };
        assert_eq!(take(&a), Taken::Named);
        assert_eq!(w.lead_ref("bolt/x"), None, "on no remote");

        w.on_remote("bolt/x");
        let unled = f.branch.move_to("bolt/x", &a, &base, &to).unwrap();
        assert_eq!(unled, Landed::Lost(None));
        assert_eq!(take(&a), Taken::Named);
        assert_eq!(take(&b), Taken::Named);
        assert_eq!(take(&a), Taken::Held(b.clone()), "no lower count");
        assert_eq!(take(&b), Taken::Named, "the same take again");

        w.set_lead_ref("bolt/x", Some(a.clone()));
        w.be_host("b");
        let late = f.branch.move_to("bolt/x", &b, &base, &to).unwrap();
        assert_eq!(late, Landed::Lost(Some(a.clone())));
        assert_eq!(w.pushes().len(), 1, "it held itself the lead");
        assert_eq!(w.tip("bolt/x"), base);

        assert_eq!(take(&b), Taken::Named);
        w.next_push_unread(Unread::Lost);
        for moved in [false, true] {
            let landed = f.branch.move_to("bolt/x", &b, &base, &to).unwrap();
            assert_eq!(landed == Landed::Moved, moved, "{landed:?}");
            assert_eq!(w.tip("bolt/x") == to, moved);
        }
        w.next_push_unread(Unread::Made);
        let gone = f.branch.remove("bolt/x", &b, &to).unwrap();
        assert!(matches!(gone, Landed::Unanswered(_)), "{gone:?}");
        assert_eq!(f.branch.lead("bolt/x").unwrap(), Some(b), "read no more");
        assert_eq!(f.branch.fetch("bolt/x").unwrap(), None);
        assert_eq!(f.branch.lead("bolt/x").unwrap(), None);
        assert_eq!(w.lead_ref("bolt/x"), None);
    }

    /// With hosts apart, a head made on one host is held there alone,
    /// another host lacks it until it is on the remote and that host
    /// fetched it, and so for a combination formed; a push or a removal is
    /// counted only where it changes the remote.
    #[test]
    fn a_host_lacks_another_hosts_head_until_it_is_pushed_and_fetched() {
        let f = Fakes::new();
        let base = f.world.init("bolt/x", &[(POLICY_PATH, SIGNED)]);
        f.world.hosts_apart(true);
        f.world.be_host("a");
        let head = f.world.work(&base, &[("a/lib", Some("a2"))]);
        assert!(f.branch.holds(&head).unwrap());
        f.world.be_host("b");
        assert!(!f.branch.holds(&head).unwrap());
        assert!(
            f.branch.form(&base, &head).is_err(),
            "b forms nothing of it"
        );
        assert!(
            f.state.publish_head("bolt/x", &head).is_err(),
            "b pushes nothing it lacks"
        );
        f.state.fetch_work("bolt/x").unwrap();
        assert!(!f.branch.holds(&head).unwrap(), "the remote holds nothing");
        f.world.be_host("a");
        f.state.publish_head("bolt/x", &head).unwrap();
        f.state.publish_head("bolt/x", &head).unwrap();
        assert_eq!(f.world.head_pushes(), 1);
        assert_eq!(f.world.remote_heads(), std::slice::from_ref(&head));
        f.world.be_host("b");
        f.state.fetch_work("bolt/x").unwrap();
        assert!(f.branch.holds(&head).unwrap());
        assert!(f.world.held_on("b", &head));
        assert!(!f.world.held_on("c", &head));
        f.state.unpublish_head("bolt/x", &head).unwrap();
        f.state.unpublish_head("bolt/x", &head).unwrap();
        assert_eq!(f.world.head_removals(), 1);
        assert!(f.world.remote_heads().is_empty());

        let Formed::Revision(formed) = f.branch.form(&base, &head).unwrap() else {
            panic!("the head forms on its base");
        };
        f.world.be_host("a");
        assert!(!f.branch.holds(&formed).unwrap());
        f.state.fetch_work("bolt/x").unwrap();
        assert!(!f.branch.holds(&formed).unwrap());
        f.world.be_host("b");
        f.state.publish_candidate("bolt/x", "c1", &formed).unwrap();
        f.state.publish_candidate("bolt/x", "c1", &formed).unwrap();
        assert_eq!(f.world.combination_pushes(), 1);
        f.world.be_host("a");
        f.state.fetch_work("bolt/x").unwrap();
        assert!(f.branch.holds(&formed).unwrap());
        f.state.unpublish_candidate("bolt/x", "c1").unwrap();
        f.state.unpublish_candidate("bolt/x", "c1").unwrap();
        assert_eq!(f.world.combination_removals(), 1);
        assert!(f.world.remote_combinations().is_empty());
    }

    /// With hosts not apart, every host holds every revision made.
    #[test]
    fn every_host_holds_what_any_made_while_hosts_are_not_apart() {
        let f = Fakes::new();
        let base = f.world.init("bolt/x", &[(POLICY_PATH, SIGNED)]);
        f.world.be_host("a");
        let head = f.world.work(&base, &[("a/lib", Some("a2"))]);
        f.world.be_host("b");
        assert!(f.branch.holds(&head).unwrap());
        assert!(matches!(
            f.branch.form(&base, &head).unwrap(),
            Formed::Revision(_)
        ));
    }

    /// The next number is the one that `numbers_from` sets, until a commit
    /// takes it, so a test can make two branches hold one.
    #[test]
    fn numbers_from_gives_the_next_number() {
        let f = Fakes::new();
        assert_eq!(f.state.next_number("main").unwrap().number, 1);
        assert_eq!(f.state.next_number("main").unwrap().number, 1);
        f.world.numbers_from(26);
        assert_eq!(f.state.next_number("main").unwrap().number, 26);
    }

    /// The driver fake delivers to the session its submitter recorded, or
    /// its agent where it recorded none, and an agent whose sessions take
    /// nothing is answered undelivered, kept apart from those delivered
    /// (`a-notice-goes-to-the-submitting-session-alone`).
    #[test]
    fn the_driver_delivers_to_the_session_or_answers_undelivered() {
        let f = Fakes::new();
        let head = Rev::new("h");
        f.world.session("unit/a", "agent-a", &head);
        f.world.session("unit/b", "agent-b", &head);
        f.world.in_session("unit/a", "pane-1");
        let to = |worktree: &str| Notification {
            id: format!("{worktree}:landed"),
            submission: 1,
            branch: "main".into(),
            to: f.driver.session(worktree).unwrap().from,
            decided: Decided::Landed {
                landed_as: head.clone(),
                beside: false,
                covered_by: None,
            },
            report: None,
        };
        let delivered = |to: &str| Delivery::Handed {
            way: "notice".into(),
            to: to.into(),
            confirms: false,
        };
        assert_eq!(f.driver.notify(&to("unit/a")).unwrap(), delivered("pane-1"));
        assert_eq!(
            f.driver.notify(&to("unit/b")).unwrap(),
            delivered("agent-b")
        );
        f.world.not_delivering("agent-b");
        assert!(matches!(
            f.driver.notify(&to("unit/b")).unwrap(),
            Delivery::Undelivered { .. }
        ));
        assert_eq!(f.world.delivered().len(), 2);
        assert_eq!(f.world.undelivered(), [to("unit/b")]);
    }

    /// A host's grant is on the executor of every report its runs make, a
    /// check's run, a command's and a preview's; another host's, and a
    /// host's once it records none, carry none.
    #[test]
    fn a_hosts_grant_is_on_its_reports() {
        let f = Fakes::new();
        let rev = f.world.init("main", &[("a/x", "1")]);
        f.world.task("a:test", "a/");
        let n = std::cell::Cell::new(0);
        let grant = |place: &str, command: Option<&str>| -> Option<String> {
            n.set(n.get() + 1);
            let request = RunRequest {
                place: f
                    .checkout
                    .materialize(&format!("{place}/{}", n.get()), &rev, &Settings::new())
                    .unwrap(),
                revision: rev.clone(),
                required: vec!["a:test".into()],
                since: None,
                always: Vec::new(),
                beyond: Vec::new(),
                limit: None,
                limits: Default::default(),
                tests: Settings::new(),
                command: command.map(str::to_string),
                replay: false,
                listing: None,
                system: None,
                signed: false,
            };
            let h = f.tests.start(&request, queue_part(&f)).unwrap();
            match f.tests.progress(&h).unwrap() {
                Progress::Finished(r) => r.executor.grant,
                other => panic!("{other:?}"),
            }
        };
        assert_eq!(grant("sluice/try/main", None), None);
        f.world.grant(Some("sb1:g1"));
        for (place, command) in [
            ("sluice/try/main", None),
            ("session/w", Some("make check")),
            ("preview/main", None),
        ] {
            assert_eq!(grant(place, command).as_deref(), Some("sb1:g1"), "{place}");
        }
        f.world.be_host("b");
        assert_eq!(grant("sluice/try/main", None), None);
        f.world.grant(Some("open:1"));
        assert_eq!(grant("sluice/try/main", None).as_deref(), Some("open:1"));
        f.world.be_host("this-host");
        assert_eq!(grant("sluice/try/main", None).as_deref(), Some("sb1:g1"));
        f.world.grant(None);
        assert_eq!(grant("sluice/try/main", None), None);
    }

    /// A host's executor answers what the world says it refused or
    /// could not read, nothing for another host, and counts each ask by
    /// the host that asked.
    #[test]
    fn a_hosts_refusals_are_answered_and_counted() {
        use sluice_seams::Refusals;
        let f = Fakes::new();
        let run = RunHandle("run-0".into());
        assert_eq!(f.tests.refused(&run).unwrap(), Refusals::None);
        f.world.refuses(Some("refused x"));
        assert_eq!(
            f.tests.refused(&run).unwrap(),
            Refusals::Refused("refused x".into())
        );
        f.world.refusals_unread(Some("log: exited 1"));
        assert_eq!(
            f.tests.refused(&run).unwrap(),
            Refusals::Unread("log: exited 1".into())
        );
        f.world.be_host("b");
        assert_eq!(f.tests.refused(&run).unwrap(), Refusals::None);
        f.world.be_host("this-host");
        f.world.refusals_unread(None);
        f.world.refuses(None);
        assert_eq!(f.tests.refused(&run).unwrap(), Refusals::None);
        assert_eq!(
            f.world.refusal_looks(),
            ["this-host", "this-host", "this-host", "b", "this-host"]
        );
    }

    /// The check fake counts the host's session runs while they run, and
    /// never one that has ended.
    #[test]
    fn session_runs_are_counted_while_they_run() {
        let f = Fakes::new();
        let sessions = || f.tests.running().unwrap().sessions;
        assert_eq!(sessions(), 0);
        f.world.session_run("/w/a", true);
        f.world.session_run("/w/b", true);
        f.world.session_run("/w/gone", false);
        assert_eq!(sessions(), 2);
        f.world.kill_session("/w/a");
        assert_eq!(sessions(), 1);
        assert_eq!(f.tests.running().unwrap().queue, 0);
    }

    /// A task a check depends on runs first, under its own key; where it
    /// fails, the check is failed by it, its result reported unless it is
    /// itself a check of the run, and its log is its own; where it cannot
    /// run, the check is not run in its words; a check two steps up is
    /// failed by the task that ran.
    #[test]
    fn a_check_is_failed_by_the_task_it_depends_on() {
        let f = Fakes::new();
        let rev = f
            .world
            .init("main", &[("a/lib", "1"), ("b/lib", "1"), ("r/lib", "1")]);
        f.world.task("api:integration", "a/");
        f.world.task("api:build", "b/");
        f.world.task("root:integration", "r/");
        f.world.task("root:all", "r/");
        f.tests.depends_on("root:integration", "api:integration");
        f.tests.depends_on("root:all", "api:build");
        f.tests.depends_on("api:build", "api:integration");
        f.world.fails_with("api:integration", "a/lib", "1");
        let n = std::cell::Cell::new(0);
        let run = |required: &[&str]| -> (RunHandle, RunReport) {
            n.set(n.get() + 1);
            let request = RunRequest {
                place: f
                    .checkout
                    .materialize(
                        &format!("sluice/try/main/{}", n.get()),
                        &rev,
                        &Settings::new(),
                    )
                    .unwrap(),
                revision: rev.clone(),
                required: required.iter().map(|r| r.to_string()).collect(),
                since: None,
                always: Vec::new(),
                beyond: Vec::new(),
                limit: None,
                limits: Default::default(),
                tests: Settings::new(),
                command: None,
                replay: true,
                listing: None,
                system: None,
                signed: false,
            };
            let h = f.tests.start(&request, queue_part(&f)).unwrap();
            match f.tests.progress(&h).unwrap() {
                Progress::Finished(r) => (h, r),
                other => panic!("{other:?}"),
            }
        };
        let (h, r) = run(&["root:integration", "root:all"]);
        assert!(r.tasks.is_empty() && r.missing.is_empty() && r.not_run.is_empty());
        let by = |task: &str| sluice_seams::FailedBy {
            task: task.into(),
            by: vec!["api:integration".into()],
        };
        assert_eq!(r.failed_by, [by("root:integration"), by("root:all")]);
        assert_eq!(r.dependencies.len(), 1, "once, however many it failed");
        let dep = &r.dependencies[0];
        assert_eq!(
            (dep.task.as_str(), dep.outcome),
            ("api:integration", Outcome::Fail)
        );
        assert!(matches!(dep.source, Source::Ran { .. }));
        assert_eq!(
            f.world
                .observed()
                .iter()
                .filter(|(t, _, _)| t == "api:integration")
                .count(),
            1,
            "run once"
        );
        let logs = f.tests.logs(&h, &["api:integration".into()]).unwrap();
        assert!(logs.tasks[0].text.starts_with("api:integration failed"));
        assert_eq!(f.tests.proven(&h, &r).unwrap().proven, ["api:integration"]);

        // A dependency that is itself a check is reported as one.
        let (_, r) = run(&["api:integration", "root:integration"]);
        assert_eq!(r.tasks.len(), 1);
        assert_eq!(r.tasks[0].task, "api:integration");
        assert!(r.dependencies.is_empty());
        assert_eq!(r.failed_by, [by("root:integration")]);

        // One that cannot run leaves the check not run, in its words.
        f.world.cannot_run("api:integration", Some("exited 77"));
        let (_, r) = run(&["root:integration"]);
        assert!(r.failed_by.is_empty() && r.dependencies.is_empty());
        assert_eq!(
            r.not_run,
            [NotRun {
                task: "root:integration".into(),
                reason: "its dependency api:integration could not run: exited 77".into(),
                key: None,
                file: None,
            }]
        );

        // One that passes, on a tree its rule does not name, lets the
        // check run.
        f.world.cannot_run("api:integration", None);
        let rev2 = f.world.work(&rev, &[("a/lib", Some("2"))]);
        let request = RunRequest {
            place: f
                .checkout
                .materialize("sluice/try/main/9", &rev2, &Settings::new())
                .unwrap(),
            revision: rev2,
            required: vec!["root:integration".into()],
            since: None,
            always: Vec::new(),
            beyond: Vec::new(),
            limit: None,
            limits: Default::default(),
            tests: Settings::new(),
            command: None,
            replay: true,
            listing: None,
            system: None,
            signed: false,
        };
        let h = f.tests.start(&request, queue_part(&f)).unwrap();
        let Progress::Finished(r) = f.tests.progress(&h).unwrap() else {
            panic!("finished")
        };
        assert!(r.failed_by.is_empty() && r.dependencies.is_empty());
        assert_eq!(r.tasks[0].task, "root:integration");
        assert_eq!(r.tasks[0].outcome, Outcome::Pass);
    }

    /// A world that keeps no proof answers each ran pass unkept, with
    /// why, and a fail proven as before; once it keeps proof again, both
    /// are proven.
    #[test]
    fn a_world_that_keeps_no_proof_answers_each_ran_pass_unkept() {
        let f = Fakes::new();
        let rev = f.world.init("main", &[("a/x", "1"), ("b/x", "1")]);
        f.world.task("a:test", "a/");
        f.world.task("b:test", "b/");
        f.world.fails_with("a:test", "a/x", "1");
        let n = std::cell::Cell::new(0);
        let run = || -> (RunHandle, RunReport) {
            n.set(n.get() + 1);
            let request = RunRequest {
                place: f
                    .checkout
                    .materialize(
                        &format!("sluice/try/main/{}", n.get()),
                        &rev,
                        &Settings::new(),
                    )
                    .unwrap(),
                revision: rev.clone(),
                required: vec!["a:test".into(), "b:test".into()],
                since: None,
                always: Vec::new(),
                beyond: Vec::new(),
                limit: None,
                limits: Default::default(),
                tests: Settings::new(),
                command: None,
                replay: false,
                listing: None,
                system: None,
                signed: false,
            };
            let h = f.tests.start(&request, queue_part(&f)).unwrap();
            match f.tests.progress(&h).unwrap() {
                Progress::Finished(r) => (h, r),
                other => panic!("{other:?}"),
            }
        };
        f.world.keeps_no_proof(Some("/the/store"));
        let (h, r) = run();
        let outcome = |task: &str| r.tasks.iter().find(|t| t.task == task).unwrap().outcome;
        assert_eq!(
            (outcome("a:test"), outcome("b:test")),
            (Outcome::Fail, Outcome::Pass)
        );
        let proof = f.tests.proven(&h, &r).unwrap();
        assert_eq!(proof.proven, ["a:test"]);
        let b = r.tasks.iter().find(|t| t.task == "b:test").unwrap();
        assert_eq!(
            proof.unkept,
            [NotRun {
                task: "b:test".into(),
                reason: "it passed, but nothing the run kept proves it ran: \
                         its record is not in /the/store"
                    .into(),
                key: Some(b.hash.clone()),
                file: None,
            }]
        );
        f.world.keeps_no_proof(None);
        let (h, r) = run();
        let mut proven = f.tests.proven(&h, &r).unwrap().proven;
        proven.sort();
        assert_eq!(proven, ["a:test", "b:test"]);
        assert!(f.tests.proven(&h, &r).unwrap().unkept.is_empty());
    }

    /// A task the world forges is neither proven nor unkept, and is
    /// answered refused with its key and the profile's words; the rest
    /// are proven as before.
    #[test]
    fn a_forged_key_is_refused_with_why() {
        let f = Fakes::new();
        let rev = f.world.init("main", &[("a/x", "1"), ("b/x", "1")]);
        f.world.task("a:test", "a/");
        f.world.task("b:test", "b/");
        f.world.forges("a:test");
        let request = RunRequest {
            place: f
                .checkout
                .materialize("sluice/try/main/1", &rev, &Settings::new())
                .unwrap(),
            revision: rev.clone(),
            required: vec!["a:test".into(), "b:test".into()],
            since: None,
            always: Vec::new(),
            beyond: Vec::new(),
            limit: None,
            limits: Default::default(),
            tests: Settings::new(),
            command: None,
            replay: false,
            listing: None,
            system: None,
            signed: false,
        };
        let h = f.tests.start(&request, queue_part(&f)).unwrap();
        let Progress::Finished(r) = f.tests.progress(&h).unwrap() else {
            panic!("finished")
        };
        let a = r.tasks.iter().find(|t| t.task == "a:test").unwrap();
        let proof = f.tests.proven(&h, &r).unwrap();
        assert_eq!(proof.proven, ["b:test"]);
        assert!(proof.unkept.is_empty(), "{proof:?}");
        assert_eq!(
            proof.refused,
            [sluice_seams::Refused {
                task: "a:test".into(),
                key: a.hash.clone(),
                why: "a:test: the manifest under its key does not hash to it".into(),
                file: None,
            }]
        );
    }

    /// The decision `a-key-the-tree-does-not-bear-out-holds-the-branch`:
    /// a task whose key names a file is refused, naming it, in a run whose
    /// tree does not hold the file, and proven in one whose tree does.
    #[test]
    fn a_key_naming_a_file_the_tree_lacks_is_refused_naming_it() {
        let f = Fakes::new();
        let lacking = f.world.init("main", &[("a/x", "1"), ("b/x", "1")]);
        f.world.task("a:test", "a/");
        f.world.task("b:test", "b/");
        f.world.lacks("a:test", Some("a/settings"));
        let run = |rev: &Rev, place: &str| {
            let request = RunRequest {
                place: f
                    .checkout
                    .materialize(place, rev, &Settings::new())
                    .unwrap(),
                revision: rev.clone(),
                required: vec!["a:test".into(), "b:test".into()],
                since: None,
                always: Vec::new(),
                beyond: Vec::new(),
                limit: None,
                limits: Default::default(),
                tests: Settings::new(),
                command: None,
                replay: false,
                listing: None,
                system: None,
                signed: false,
            };
            let h = f.tests.start(&request, queue_part(&f)).unwrap();
            let Progress::Finished(r) = f.tests.progress(&h).unwrap() else {
                panic!("finished")
            };
            f.tests.proven(&h, &r).unwrap()
        };
        let proof = run(&lacking, "sluice/try/main/1");
        assert_eq!(proof.proven, ["b:test"]);
        assert_eq!(proof.refused.len(), 1, "{proof:?}");
        assert_eq!(proof.refused[0].file.as_deref(), Some("a/settings"));
        assert_eq!(
            proof.refused[0].why,
            "a:test: a/settings is not in the tree"
        );
        let holding = f.world.work(&lacking, &[("a/settings", Some("1"))]);
        let mut proven = run(&holding, "sluice/try/main/2").proven;
        proven.sort();
        assert_eq!(proven, ["a:test", "b:test"]);
    }

    /// A part of the fakes' host's bound for a combination's run.
    fn queue_part(f: &Fakes) -> Part {
        f.tests
            .hold(
                RunKind::Queue,
                "main",
                &sluice_seams::DeclaredCost::EVEN_SHARE,
            )
            .unwrap()
            .expect("room on the host")
    }

    /// A task never cached runs in each run that asks for it, though the
    /// run may replay and its key passed, and the report names it, a check
    /// or a task a check depends on; the task beside it is replayed and not
    /// named. A world of one command names its command so.
    #[test]
    fn a_task_never_cached_runs_each_time_and_is_named() {
        let f = Fakes::new();
        let rev = f.world.init("main", &[("a/lib", "1")]);
        f.world.task("a:test", "a/");
        f.world.untagged_task("a:live", "a/");
        f.world.never_caches("a:live");
        let ran = |name: &str, required: &[&str]| {
            let request = RunRequest {
                required: required.iter().map(|r| r.to_string()).collect(),
                ..a_request(&f, name, &rev)
            };
            let run = f.tests.start(&request, queue_part(&f)).unwrap();
            match f.tests.progress(&run).unwrap() {
                Progress::Finished(report) => report,
                other => panic!("{other:?}"),
            }
        };
        let replayed = |report: &RunReport| -> Vec<(String, bool)> {
            report
                .tasks
                .iter()
                .map(|t| (t.task.clone(), matches!(t.source, Source::Replayed { .. })))
                .collect()
        };
        let task = |name: &str, replayed| (name.to_string(), replayed);

        let first = ran("sluice/try/main/1", &["a:test", "a:live"]);
        assert_eq!(
            replayed(&first),
            [task("a:test", false), task("a:live", false)]
        );
        assert_eq!(first.never_cached, ["a:live"]);
        let second = ran("sluice/try/main/2", &["a:test", "a:live"]);
        assert_eq!(
            replayed(&second),
            [task("a:test", true), task("a:live", false)]
        );
        assert_eq!(second.tasks[1].hash, first.tasks[1].hash, "one key");
        assert!(ran("sluice/try/main/3", &["a:test"])
            .never_cached
            .is_empty());

        f.tests.depends_on("a:test", "a:live");
        let below = ran("sluice/try/main/4", &["a:test"]);
        assert_eq!(below.never_cached, ["a:live"]);

        f.world.runs_one_command("make test");
        for name in ["sluice/try/main/5", "sluice/try/main/6"] {
            let one = ran(name, &[]);
            assert_eq!(replayed(&one), [task("make test", false)]);
            assert_eq!(one.never_cached, ["make test"]);
        }
    }

    fn a_request(f: &Fakes, name: &str, rev: &Rev) -> RunRequest {
        RunRequest {
            place: f.checkout.materialize(name, rev, &Settings::new()).unwrap(),
            revision: rev.clone(),
            required: Vec::new(),
            since: None,
            always: Vec::new(),
            beyond: Vec::new(),
            limit: None,
            limits: Default::default(),
            tests: Settings::new(),
            command: None,
            replay: true,
            listing: None,
            system: None,
            signed: false,
        }
    }

    /// A part is held while the parts held and the runs going are under
    /// the bound, other repositories' and sessions' among them, and none
    /// past it.
    #[test]
    fn a_part_is_refused_at_the_bound() {
        let f = Fakes::new();
        let rev = f.world.init("main", &[("x", "1")]);
        f.world.host_limit(3);
        f.world.hold_runs(true);
        f.world.other_runs(1);
        let first = f
            .tests
            .hold(
                RunKind::Queue,
                "main",
                &sluice_seams::DeclaredCost::EVEN_SHARE,
            )
            .unwrap()
            .expect("room");
        assert_eq!(first.kind(), RunKind::Queue);
        f.tests
            .start(&a_request(&f, "sluice/try/main/1", &rev), first)
            .unwrap();
        let second = f
            .tests
            .hold(
                RunKind::Session,
                "main",
                &sluice_seams::DeclaredCost::EVEN_SHARE,
            )
            .unwrap()
            .expect("room");
        assert_eq!(
            f.tests.running().unwrap(),
            Running {
                queue: 2,
                sessions: 1
            },
            "the part counts while it is held"
        );
        assert!(f
            .tests
            .hold(
                RunKind::Queue,
                "main",
                &sluice_seams::DeclaredCost::EVEN_SHARE
            )
            .unwrap()
            .is_none());
        assert!(f
            .tests
            .hold(
                RunKind::Session,
                "main",
                &sluice_seams::DeclaredCost::EVEN_SHARE
            )
            .unwrap()
            .is_none());
        drop(second);
        f.world.complete(&rev);
        assert!(f
            .tests
            .hold(
                RunKind::Queue,
                "main",
                &sluice_seams::DeclaredCost::EVEN_SHARE
            )
            .unwrap()
            .is_some());
    }

    /// A part dropped unstarted, or one whose start failed, gives its
    /// room back at once.
    #[test]
    fn a_dropped_part_frees_its_room() {
        let f = Fakes::new();
        let rev = f.world.init("main", &[("x", "1")]);
        f.world.host_limit(1);
        f.world.hold_runs(true);
        let part = f
            .tests
            .hold(
                RunKind::Queue,
                "main",
                &sluice_seams::DeclaredCost::EVEN_SHARE,
            )
            .unwrap()
            .expect("room");
        assert_eq!(f.world.parts_held(), 1);
        assert!(f
            .tests
            .hold(
                RunKind::Session,
                "main",
                &sluice_seams::DeclaredCost::EVEN_SHARE
            )
            .unwrap()
            .is_none());
        drop(part);
        assert_eq!(f.world.parts_held(), 0);
        assert_eq!(f.tests.running().unwrap(), Running::default());
        // A start that fails gives its part back.
        let part = f
            .tests
            .hold(
                RunKind::Queue,
                "main",
                &sluice_seams::DeclaredCost::EVEN_SHARE,
            )
            .unwrap()
            .expect("room");
        f.world.start_fails(Some("the toolchain did not enter"));
        let request = a_request(&f, "sluice/try/main/1", &rev);
        assert!(f.tests.start(&request, part).is_err());
        assert_eq!(f.tests.running().unwrap(), Running::default());
        assert!(f
            .tests
            .hold(
                RunKind::Queue,
                "main",
                &sluice_seams::DeclaredCost::EVEN_SHARE
            )
            .unwrap()
            .is_some());
    }

    /// The host's count holds other repositories' runs beside its own, and
    /// no part is held at the bound, nothing of a run started.
    #[test]
    fn the_host_count_holds_other_repositories_runs() {
        let f = Fakes::new();
        let rev = f.world.init("main", &[("x", "1")]);
        f.world.host_limit(2);
        f.world.hold_runs(true);
        f.world.other_runs(1);
        assert_eq!(
            f.tests.running().unwrap(),
            Running {
                queue: 1,
                sessions: 0
            }
        );
        let request = |name: &str| RunRequest {
            place: f
                .checkout
                .materialize(name, &rev, &Settings::new())
                .unwrap(),
            revision: rev.clone(),
            required: Vec::new(),
            since: None,
            always: Vec::new(),
            beyond: Vec::new(),
            limit: None,
            limits: Default::default(),
            tests: Settings::new(),
            command: None,
            replay: true,
            listing: None,
            system: None,
            signed: false,
        };
        f.tests
            .start(&request("sluice/try/main/1"), queue_part(&f))
            .unwrap();
        assert_eq!(f.tests.running().unwrap().queue, 2);
        let second = request("sluice/try/main/2");
        assert!(f
            .tests
            .hold(
                RunKind::Queue,
                "main",
                &sluice_seams::DeclaredCost::EVEN_SHARE
            )
            .unwrap()
            .is_none());
        assert_eq!(f.world.requests().len(), 1, "nothing of it ran");
        // Another host's count is its own.
        f.world.be_host("other");
        assert_eq!(f.tests.running().unwrap().queue, 0);
        f.world.be_host("this-host");
        f.world.other_runs(0);
        f.tests.start(&second, queue_part(&f)).unwrap();
        assert_eq!(f.tests.running().unwrap().queue, 2);
        // A part the host no longer honours is refused at its start.
        f.world.host_limit(3);
        let third = request("sluice/try/main/3");
        f.world.refuse_next_start();
        let err = f.tests.start(&third, queue_part(&f)).unwrap_err();
        assert!(err.downcast_ref::<AtBound>().is_some(), "{err:#}");
        assert_eq!(f.world.parts_held(), 0);
    }

    /// A branch on a remote has a host copy, levelled only from the value
    /// it holds, and failing as many times as it is told; any other
    /// branch is its own copy and is never levelled.
    #[test]
    fn a_branch_on_a_remote_has_a_copy_levelled_from_its_value() {
        let f = Fakes::new();
        let base = f.world.init("main", &[("a", "1")]);
        let bolt = f.world.init("bolt/x", &[("b", "1")]);
        f.world.on_remote("bolt/x");
        assert_eq!(f.branch.copy("main").unwrap(), HostCopy::Itself);
        assert!(f.branch.level("main", Some(&base), &base).is_err());
        assert_eq!(
            f.branch.copy("bolt/x").unwrap(),
            HostCopy::At(Some(bolt.clone()))
        );
        let landed = f.world.hand_commit("bolt/x", &[("b", Some("2"))]);
        assert_eq!(f.world.copy_of("bolt/x"), Some(bolt.clone()));
        assert_eq!(
            f.branch.level("bolt/x", Some(&base), &landed).unwrap(),
            Moved::Elsewhere(Some(bolt.clone()))
        );
        f.world
            .fail_levels(2, "git holds the lock on refs/heads/bolt/x");
        for _ in 0..2 {
            let err = f.branch.level("bolt/x", Some(&bolt), &landed).unwrap_err();
            assert_eq!(err.to_string(), "git holds the lock on refs/heads/bolt/x");
        }
        assert_eq!(f.world.copy_of("bolt/x"), Some(bolt.clone()));
        assert_eq!(f.world.levels(), 0);
        assert_eq!(
            f.branch.level("bolt/x", Some(&bolt), &landed).unwrap(),
            Moved::Moved
        );
        assert_eq!(
            f.branch.copy("bolt/x").unwrap(),
            HostCopy::At(Some(landed.clone()))
        );
        assert_eq!(f.world.levels(), 1);
        f.world.set_copy("bolt/x", None);
        assert_eq!(
            f.branch.level("bolt/x", None, &landed).unwrap(),
            Moved::Moved
        );
    }

    /// A host's reads of a branch, or of its records, are refused with the
    /// words given until answered again; a refused read of the records
    /// answers them as held, stale, and a write fails. Each host keeps its
    /// own refusal document.
    #[test]
    fn a_host_s_reads_are_refused_with_the_words_given() {
        let f = Fakes::new();
        let tip = f.world.init("main", &[("a", "1")]);
        f.world
            .refuse_reads("main", Some("remote: Repository not found."));
        let err = f.branch.fetch("main").unwrap_err();
        assert_eq!(
            sluice_seams::read_refused(&err),
            Some(&ReadRefused {
                remote: "origin".into(),
                asked: "refs/heads/main".into(),
                said: "remote: Repository not found.".into(),
                note: None,
            })
        );
        f.world.be_host("other");
        assert_eq!(f.branch.fetch("main").unwrap(), Some(tip.clone()));
        f.world.be_host("this-host");
        f.world.refuse_reads("main", None);
        assert_eq!(f.branch.fetch("main").unwrap(), Some(tip));

        f.world.refuse_state_reads("main", Some("HTTP 503"));
        let err = f.state.read("main").unwrap_err();
        let refused = sluice_seams::read_refused(&err).unwrap();
        assert_eq!(refused.asked, "refs/sluice/state/main");
        f.world.refuse_state_reads("main", None);
        {
            let _g = f.state.lock("main").unwrap().unwrap();
            f.world.rewrite("main", 0, Changes::default());
            f.world.refuse_state_reads("main", Some("HTTP 503"));
            assert_eq!(f.state.read("main").unwrap().version, 1);
            assert_eq!(f.state.stale("main").unwrap().said, "HTTP 503");
            let err = f.state.fetch_work("main").unwrap_err();
            assert_eq!(sluice_seams::read_refused(&err).unwrap().said, "HTTP 503");
        }
        f.world.refuse_state_reads("main", None);
        assert_eq!(f.state.stale("main"), None);

        f.state
            .keep_refusal("main", Some(b"{\"rounds\":1}"))
            .unwrap();
        assert_eq!(f.world.refusal("main").as_deref(), Some("{\"rounds\":1}"));
        f.world.be_host("other");
        assert_eq!(f.state.refusal("main").unwrap(), None);
        f.world.be_host("this-host");
        f.state.keep_refusal("main", None).unwrap();
        assert_eq!(f.world.refusal("main"), None);
    }

    /// A branch's records fail to be read with the words given, read
    /// before or not, until told otherwise; another branch's are read.
    #[test]
    fn a_read_of_the_records_fails_until_cleared() {
        let f = Fakes::new();
        f.world.init("main", &[("x", "1")]);
        {
            let _g = f.state.lock("main").unwrap().unwrap();
            f.world.rewrite("main", 0, Changes::default());
        }
        let said = "fatal: unable to read 4b825dc6: Resource temporarily unavailable";
        f.world.fail_state_reads("main", Some(said));
        let err = f.state.read("main").unwrap_err();
        assert_eq!(format!("{err:#}"), said);
        assert!(f.state.read_finished("main", "1").is_err());
        assert_eq!(f.state.read("other").unwrap().version, 0);
        f.world.fail_state_reads("main", None);
        assert_eq!(f.state.read("main").unwrap().version, 1);
    }

    fn last(outcome: sluice_seams::RunOutcome) -> LastResult {
        LastResult {
            at: "2026-10-16T09:00:00Z".into(),
            head: Rev("a".into()),
            kind: sluice_seams::SessionRunKind::Checks,
            outcome,
            recorded: true,
            tasks: Vec::new(),
            reused: None,
        }
    }

    /// A session place keeps its last run's result, the next replaces it,
    /// its release removes it and a result after the release is kept
    /// nowhere, and a candidate's place takes none
    /// (`a-sessions-place-keeps-its-last-runs-result`).
    #[test]
    fn a_session_place_keeps_its_last_result_until_released() {
        use sluice_seams::RunOutcome::{Fail, Pass};
        let f = Fakes::new();
        f.world.session("/w/a", "a", &Rev("a".into()));
        let place = f
            .checkout
            .adopt("/w/a", "main", &Settings::new(), "2026-10-16T08:59:00Z")
            .unwrap();
        assert_eq!(f.checkout.session_places().unwrap()[0].last_result, None);
        f.checkout.ran(&place.name, &last(Pass)).unwrap();
        assert_eq!(
            f.checkout.session_places().unwrap()[0].last_result,
            Some(last(Pass))
        );
        f.checkout.ran(&place.name, &last(Fail)).unwrap();
        assert_eq!(
            f.checkout.session_places().unwrap()[0].last_result,
            Some(last(Fail))
        );
        f.checkout.release_session(&place.name, None).unwrap();
        assert!(f.checkout.session_places().unwrap().is_empty());
        f.checkout.ran(&place.name, &last(Pass)).unwrap();
        assert!(f.checkout.session_places().unwrap().is_empty());
        f.world.init("main", &[("x", "1")]);
        f.checkout
            .materialize("candidate-1", &f.world.tip("main"), &Settings::new())
            .unwrap();
        assert!(f.checkout.ran("candidate-1", &last(Pass)).is_err());
    }

    /// A fake preview made for an ask keeps the ask's id and lease, as the
    /// places profile does, and takes no number of the ids made in order;
    /// a caller's keeps no lease.
    #[test]
    fn a_fake_preview_for_an_ask_keeps_its_id_and_lease() {
        let f = Fakes::new();
        let first = f.world.init("main", &[("x", "1")]);
        let second = f.world.hand_commit("main", &[("x", Some("2"))]);
        let none = BTreeMap::new();
        let asked = sluice_seams::Asked {
            preview: "7c9e6679-7425-40de-944b-e07fc1f90ae7".into(),
            lease: "2026-12-08T12:00:00Z".into(),
        };
        let (_, one) = f
            .checkout
            .preview(
                "preview/one",
                &first,
                "main",
                Some("d1"),
                Some(&asked),
                &Settings::new(),
                &none,
                "t",
            )
            .unwrap();
        assert_eq!(one.id.as_deref(), Some(asked.preview.as_str()));
        assert_eq!(one.lease.as_deref(), Some("2026-12-08T12:00:00Z"));
        let (_, two) = f
            .checkout
            .preview(
                "preview/two",
                &second,
                "main",
                None,
                None,
                &Settings::new(),
                &none,
                "t",
            )
            .unwrap();
        assert_eq!(
            (two.id.as_deref(), two.lease),
            (Some("00000000-0000-4000-8000-000000000001"), None)
        );
    }

    /// A fake preview keeps the drive it was made with and an id made in
    /// order, both given back when it is asked again, and is recorded up
    /// once, as the places profile does; a name that is no preview's is an
    /// error.
    #[test]
    fn a_fake_preview_keeps_its_drive_its_id_and_its_up() {
        let f = Fakes::new();
        let first = f.world.init("main", &[("x", "1")]);
        let second = f.world.hand_commit("main", &[("x", Some("2"))]);
        let none = BTreeMap::new();
        let (_, one) = f
            .checkout
            .preview(
                "preview/one",
                &first,
                "main",
                Some("d1"),
                None,
                &Settings::new(),
                &none,
                "t",
            )
            .unwrap();
        let (_, two) = f
            .checkout
            .preview(
                "preview/two",
                &second,
                "main",
                None,
                None,
                &Settings::new(),
                &none,
                "t",
            )
            .unwrap();
        assert_eq!(one.drive.as_deref(), Some("d1"));
        assert_eq!(
            one.id.as_deref(),
            Some("00000000-0000-4000-8000-000000000001")
        );
        assert_eq!(two.drive, None);
        assert_eq!(
            two.id.as_deref(),
            Some("00000000-0000-4000-8000-000000000002")
        );
        let (_, again) = f
            .checkout
            .preview(
                "preview/one",
                &first,
                "main",
                Some("d2"),
                None,
                &Settings::new(),
                &none,
                "t",
            )
            .unwrap();
        assert_eq!((again.drive, again.id), (one.drive, one.id));

        assert!(f
            .checkout
            .preview_up("preview/one", "2026-11-30T09:26:48Z")
            .unwrap());
        assert!(!f
            .checkout
            .preview_up("preview/one", "2026-11-30T09:30:00Z")
            .unwrap());
        let up = f.checkout.previews().unwrap();
        assert_eq!(up[0].up.as_deref(), Some("2026-11-30T09:26:48Z"));
        assert_eq!(up[1].up, None);
        assert!(f.checkout.preview_up("preview/none", "t").is_err());
    }

    /// The deliveries of each drive's store, in memory.
    mod deliveries {
        use super::*;
        use serde_json::json;

        fn event(name: &str, key: &str) -> StoreEvent {
            StoreEvent {
                name: name.into(),
                args: json!({ "key": key }),
            }
        }

        /// A drive's events read back in the order added, numbered from 1
        /// in its own store, whatever another drive holds.
        #[test]
        fn a_drives_deliveries_read_back_in_order_with_their_numbers() {
            let f = Fakes::new();
            let d = &f.deliveries;
            assert!(d.kept().unwrap().is_empty());
            assert!(d.read("local").unwrap().is_empty());
            d.add("local", &[event("Delivery", "a"), event("Handover", "a")])
                .unwrap();
            d.add("d1", &[event("Delivery", "b")]).unwrap();
            d.add("local", &[event("Confirmation", "a")]).unwrap();
            let read = d.read("local").unwrap();
            assert_eq!(
                read.iter()
                    .map(|e| (e.number, e.event.name.as_str()))
                    .collect::<Vec<_>>(),
                [(1, "Delivery"), (2, "Handover"), (3, "Confirmation")]
            );
            assert_eq!(d.read("d1").unwrap()[0].number, 1);
            assert_eq!(d.kept().unwrap(), ["d1", "local"]);
            d.say("a line");
            assert_eq!(f.world.said(), ["a line"]);
        }

        /// An add made to fail adds none of its events and names the
        /// store; a read made to fail names it too.
        #[test]
        fn an_add_that_fails_adds_nothing() {
            let f = Fakes::new();
            let d = &f.deliveries;
            d.add("local", &[event("Delivery", "a")]).unwrap();
            f.world.fail_store_adds("local", Some("disk full"));
            let refused = d
                .add("local", &[event("Delivery", "b"), event("Handover", "b")])
                .unwrap_err()
                .to_string();
            assert!(
                refused.contains("sluice_local") && refused.contains("disk full"),
                "{refused}"
            );
            f.world.fail_store_adds("local", None);
            assert_eq!(d.read("local").unwrap().len(), 1);
            f.world.fail_store_reads("local", Some("locked"));
            let refused = d.read("local").unwrap_err().to_string();
            assert!(
                refused.contains("sluice_local") && refused.contains("locked"),
                "{refused}"
            );
            assert_eq!(f.world.store_events("local").len(), 1);
        }

        /// Two hosts attached to one drive read each other's events in one
        /// order, and keep their `local` stores apart; a hold of a drive
        /// waits for the one before it to be let go.
        #[test]
        fn two_hosts_share_a_drives_deliveries() {
            let (a, b) = (Fakes::new(), Fakes::new());
            a.world.share_store("d1", &b.world);
            a.deliveries.add("d1", &[event("Delivery", "a")]).unwrap();
            b.deliveries.add("d1", &[event("Delivery", "b")]).unwrap();
            a.deliveries
                .add("local", &[event("Delivery", "c")])
                .unwrap();
            let keys = |f: &Fakes, drive: &str| -> Vec<(u64, String)> {
                f.deliveries
                    .read(drive)
                    .unwrap()
                    .into_iter()
                    .map(|e| (e.number, e.event.args["key"].as_str().unwrap().to_owned()))
                    .collect()
            };
            assert_eq!(keys(&a, "d1"), [(1, "a".into()), (2, "b".into())]);
            assert_eq!(keys(&a, "d1"), keys(&b, "d1"));
            assert!(b.deliveries.read("local").unwrap().is_empty());

            let held = a.deliveries.hold("d1");
            let world = a.world.clone();
            let waited = std::thread::spawn(move || {
                let other = FakeDeliveries(world);
                let _hold = other.hold("d1");
                other.say("held after");
            });
            std::thread::sleep(std::time::Duration::from_millis(20));
            a.deliveries.say("held first");
            drop(held);
            waited.join().unwrap();
            assert_eq!(a.world.said(), ["held first", "held after"]);
        }
    }
}
