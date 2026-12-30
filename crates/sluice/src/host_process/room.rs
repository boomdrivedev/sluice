//! The host's room: the one value in sluice's host process that decides
//! whether a run may start, held behind a mutex by every repository's task
//! and every session's or preview's ask.
//!
//! The room is the gate's allocation of cores and memory less the costs
//! it holds (`a-hosts-room-is-the-gates-allocation-less-the-costs-it-holds@ac139e14d944`).
//! It counts the runs going on the host and the parts held for runs about
//! to start, each at its cost, through the host's registry where it is
//! given one, so a room made afresh counts the runs that outlived the
//! process before it at the costs they recorded. Each ask carries its
//! run's declared part, which the room resolves to a cost on its own
//! allocation and even share (`sluice_core::costs::resolve`), a cost
//! larger than the part of the allocation the run's kind may take cut to
//! that part, so it starts once the host holds none of it. It keeps the
//! runs waiting for room, by kind and repository, each with the cost of
//! its last ask, and whose turn the next contested run is.
//!
//! Who is first decides exactly as a count of runs did; a cost decides
//! only whether the one who is first fits. Where the first does not fit,
//! no run behind it is held in its room: a waiting combination is owed all
//! that is left, and a waiting session or preview all that is left beyond
//! what the reserve keeps.
//!
//! The reserve, `reserved` even shares of cores, is a floor for the
//! combinations, never the last free cores: while their runs and parts
//! hold less than it, the reserve keeps the rest of it free for them, and
//! once they hold it or more it keeps nothing. The room beyond what it
//! keeps is contested, and the turn decides it
//! (`a-candidates-run-starts-first-and-takes-turns-with-sessions-runs@42f2dbfed30a`).
//! A combination that can't start, its round asking no more, is owed
//! nothing once a pass of its repository ends without its ask, so it keeps
//! no contested room from the sessions.
//!
//! A part that frees goes, in this order, to:
//!
//! 1. the take past its hour whose hour began first, where the part before
//!    went to another run while such a take waited;
//! 2. the combinations that do not go last and the sessions' line, by the
//!    turn, the combinations among themselves by the share and the wait;
//! 3. the takes that go last, once nothing of 2 waits that could take the
//!    part: those past their hour first, the one whose hour began first
//!    before the others, and then the rest by the share and the wait.
//!
//! - A combination's part is held where its cost fits the room left, less
//!   what the sessions waiting are owed while the turn is theirs and what
//!   the combinations the share puts before it are owed. Held in room a
//!   waiting session could have taken, the turn becomes the sessions'.
//! - The share puts first, among the repositories with a combination
//!   waiting and the one asking, the one with the fewest runs under test,
//!   its runs holding a part of any kind, and among equals the one whose
//!   combination has waited longest. Among the branches of one repository
//!   it puts first the one that has waited longest, whichever asks first.
//!   Nothing under test is stopped for the share
//!   (`a-freed-part-goes-to-the-repository-with-the-fewest-runs-under-test@8aa62d48b80f`).
//! - A take that sluice made and nobody waits for goes last on the whole
//!   host: its part is held where its cost fits the room left less what
//!   each waiting branch's ordinary combination is owed, and less what the
//!   sessions' line is owed beyond what the reserve keeps, so it can start
//!   in the reserve while only sessions wait. It moves no turn. The core
//!   says at each ask whether a run goes last, so work that joins the branch
//!   gives the wait its ordinary turn, from the moment it began.
//! - Once such a take's hour is over ([`TAKE_GOES_LAST_FOR`]), each second
//!   part is a take's: as another run is held while one waits, the next part
//!   is owed to the first of them, whoever has the turn, and as one is held,
//!   the next is another run's. Two parts in a row never go to takes while
//!   another run waits
//!   (`a-freed-part-goes-to-the-repository-with-the-fewest-runs-under-test@8aa62d48b80f`).
//! - A session's or a preview's part is held where no session's or
//!   preview's run waits ahead of it, and its cost fits the room left less
//!   what the reserve keeps, and less what the combinations waiting are
//!   owed while the turn is theirs, what the reserve keeps counted toward
//!   what they are owed. Held, the turn becomes the queue's.
//! - Sessions' and previews' runs wait in one line, each with a number, the
//!   lowest first. A run joins the end when it first waits. As a part is
//!   held for one, each other wait of its worktree, the one its run is
//!   asked from in its repository, takes a new number, in their order, so
//!   they stand behind every wait that was there and worktrees take turns.
//!   Each preview is a worktree of its own
//!   (`a-candidates-run-starts-first-and-takes-turns-with-sessions-runs@42f2dbfed30a`).
//! - A session's or a preview's part given back unstarted puts its wait
//!   back in the line at the number it had, before each run that stood
//!   behind it, until its asker lets it go.
//! - A part for a check asked for at a landed revision is held where its
//!   cost fits the room left less what the reserve keeps and less what
//!   every combination and every session waiting is owed, whosever the turn
//!   is, of any repository. Refused, it records no wait and is owed nothing;
//!   held, it moves no turn, and the share never counts it
//!   (`sluice-runs-named-checks-at-a-landed-revision-when-asked@b46bad36b85c`).
//! - A combination's refusal records or renews its run's wait and its cost,
//!   a session's renews a wait that stands, and a hold takes the wait away.
//!   A combination's wait lasts until its branch's run holds a part, a pass
//!   of its repository ends without its branch's ask, or its repository's
//!   task ends, and keeps the moment it began through every pass that asks
//!   again; a step of one branch ends none. A pass or a step that has run
//!   for [`PASS_KEEPS`] keeps no room from another repository or a session,
//!   its waits standing. A session's or a preview's wait lasts while its
//!   asker waits.
//! - The allocation changes from the next ask; a part held or a run going
//!   keeps the cost it was held at
//!   (`host-settings-apply-from-the-next-round@a3d1a59d18de`).
//! - While the host is drained, every ask is refused with its wait recorded,
//!   but for a check asked for at a landed revision, which records none,
//!   the turn stays as it is, and no part that frees is owed to anyone. A
//!   part held before is still taken by its run
//!   (`a-drained-host-starts-no-run-and-cuts-none@f8d464d8bf22`).

use std::collections::{BTreeMap, BTreeSet};
use std::path::{Path, PathBuf};
use std::sync::{Arc, Mutex, MutexGuard};
use std::time::Duration;

// The host process's clock: tokio's, which a test can pause. Outside a
// runtime it reads the system's clock.
use tokio::time::Instant;

use anyhow::{Context, Result};
use chrono::{DateTime, SecondsFormat, Utc};
use serde::{Deserialize, Serialize};
use sluice_core::costs::{self, Cost, DeclaredCost};
use sluice_seams::{GoesLast, Part, RunKind, Running};

use crate::host_count::{self, Admission, HostCount};
pub use crate::host_count::{BranchRuns, Holds};
use crate::runs::supervised;

/// How long a pass, or a step, of a repository keeps the room owed to it: one
/// that has run longer keeps none, and its waits keep their moments.
pub const PASS_KEEPS: Duration = Duration::from_secs(5 * 60);

/// How long a take that sluice made and nobody waits for goes last, from the
/// first landing that its branch lacks: past it, each second part that frees
/// is such a take's
/// (`a-freed-part-goes-to-the-repository-with-the-fewest-runs-under-test@8aa62d48b80f`).
pub const TAKE_GOES_LAST_FOR: Duration = Duration::from_secs(60 * 60);

/// Whose the next run a combination and a session both want is.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum Turn {
    /// A combination's run starts first.
    #[default]
    Queue,
    /// A waiting session's or preview's run starts first.
    Sessions,
}

/// Why a run waits; a session's or a preview's says it in the words it
/// says once.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Why {
    /// The room left, less what the reserve keeps, has no room for the
    /// run's cost, or one that waited longer is owed it.
    Full,
    /// A free run is owed to a waiting combination.
    CombinationFirst,
    /// The host is drained: it starts no run until it is opened.
    Drained,
}

impl Why {
    /// What a waiting `sluice exec` or `sluice preview` says, once.
    pub fn words(self) -> &'static str {
        match self {
            Why::Full => "waiting: the host is full",
            Why::CombinationFirst => "waiting: a combination's run starts first",
            Why::Drained => "waiting: the host is drained; sluice undrain opens it",
        }
    }
}

/// The reasons a waiting `sluice exec` or `sluice preview` has said: each
/// once, whatever order the host process answers them in, and across a
/// hand-over that passes the wait on.
#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(transparent)]
pub struct Told(Vec<Why>);

impl Told {
    /// `why`'s words, where they were not said yet.
    pub fn first(&mut self, why: Why) -> Option<&'static str> {
        if self.0.contains(&why) {
            return None;
        }
        self.0.push(why);
        Some(why.words())
    }
}

/// The runs waiting for room, by kind: what the overview's `room` shows.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct Waiting {
    pub queue: usize,
    pub sessions: usize,
}

/// A session's or a preview's run in the host's line.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct InLine {
    /// Its repository, by its common git directory.
    pub repository: PathBuf,
    /// The worktree it is asked from, or its preview's name.
    pub worktree: String,
    /// The branch its run is held to, where its ask names one.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub branch: Option<String>,
}

/// Why a combination waits for room, as `sluice status` says it.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum WaitsFor {
    /// Its turn, by its repository's runs under test and its wait.
    Turn,
    /// It holds only takes that nobody waits for: it goes last.
    GoesLast,
    /// It is such a take past its hour: each second part goes to it.
    SecondPart,
    /// Its repository's pass has run for [`PASS_KEEPS`]: no room is kept for
    /// it.
    LongPass,
}

/// A combination that waits for room. Its times are those the room keeps,
/// so it reads the same until the room changes or an hour of it ends.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct WaitingCombination {
    /// Its repository, by its common git directory.
    pub repository: PathBuf,
    /// The branch its run is for, where its ask named one.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub branch: Option<String>,
    /// When it came to wait, RFC 3339.
    pub asked_at: String,
    /// Its repository's runs under test.
    pub under_test: usize,
    pub why: WaitsFor,
    /// The base it takes in, where it goes last.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub takes: Option<String>,
    /// When each second part becomes its own, RFC 3339, where it goes last.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub hour_ends_at: Option<String>,
}

/// One repository's share of the host's bound: its runs under test, a part
/// of any kind held for each, and its runs waiting.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct Share {
    pub under_test: usize,
    pub waiting: usize,
}

/// Who asks for room: a combination's round, by the repository its runs
/// are for, or a session's or a preview's asker, by the wait it took.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Asker {
    Queue(PathBuf),
    /// A round's combination that holds only takes that sluice made, on a
    /// branch where nobody waits: it goes last.
    Take {
        repository: PathBuf,
        /// The base it takes in.
        base: String,
        /// The first landing of the base that the branch lacks.
        since: DateTime<Utc>,
        /// When its hour is over, on the room's clock.
        due: Instant,
    },
    Session(u64),
    /// A check asked for at a landed revision, whose round asks again and
    /// waits for nothing.
    Asked,
}

impl Asker {
    fn kind(&self) -> RunKind {
        match self {
            Asker::Queue(_) | Asker::Take { .. } => RunKind::Queue,
            Asker::Session(_) => RunKind::Session,
            Asker::Asked => RunKind::Asked,
        }
    }

    /// The repository of a combination's round, and what of it goes last.
    fn combination(&self) -> Option<(&PathBuf, Option<Last>)> {
        match self {
            Asker::Queue(repository) => Some((repository, None)),
            Asker::Take {
                repository,
                base,
                since,
                due,
            } => Some((
                repository,
                Some(Last {
                    base: base.clone(),
                    since: *since,
                    due: *due,
                }),
            )),
            Asker::Session(_) | Asker::Asked => None,
        }
    }
}

/// What an ask came to.
#[derive(Debug, PartialEq, Eq)]
pub enum Asked {
    /// The part, by its id in the room.
    Held(u64),
    /// No room; a session's or a preview's run says why.
    Refused(Why),
}

/// A part held and not yet handed to its run's supervisor.
struct Held {
    kind: RunKind,
    repository: PathBuf,
    /// The branch it is held for; `None` for an ask that names none.
    branch: Option<String>,
    /// The cores and memory it holds.
    cost: Cost,
    /// The run it is held for, as the host's registry records it.
    entry: host_count::Entry,
    /// Its entry in the host's registry, where the room keeps one.
    admission: Option<Admission>,
    /// The session's or preview's wait it was held from, which goes back in
    /// the line at its number where the part is given back; `None` for any
    /// other run, and once its asker let the wait go.
    wait: Option<SessionWait>,
}

/// A run started from a part, as a room that keeps its own count holds it.
struct Going {
    entry: host_count::Entry,
    kind: RunKind,
    repository: PathBuf,
    branch: Option<String>,
    cost: Cost,
}

/// What a wait that goes last is for, and until when.
#[derive(Clone, Debug, PartialEq, Eq)]
struct Last {
    /// The base that it takes in.
    base: String,
    /// The first landing of the base that the branch lacks.
    since: DateTime<Utc>,
    /// When its hour is over.
    due: Instant,
}

/// A combination's wait for room, for one branch of a repository.
#[derive(Clone, Debug)]
struct QueueWait {
    /// When it began: its first ask refused since it last held a part.
    since: Instant,
    /// The same moment, as a person reads it.
    asked_at: DateTime<Utc>,
    /// What its last ask said of its going last; `None` for a run that takes
    /// its ordinary turn.
    last: Option<Last>,
    /// The cost of its last ask, which it is owed before any run behind it.
    cost: Cost,
}

impl QueueWait {
    /// Whether it goes last and its hour is over at `now`.
    fn past_its_hour(&self, now: Instant) -> bool {
        self.last.as_ref().is_some_and(|l| l.due <= now)
    }

    /// Whether it goes last, its hour not over at `now`.
    fn before_its_hour(&self, now: Instant) -> bool {
        self.last.as_ref().is_some_and(|l| l.due > now)
    }

    /// Whether it takes its ordinary turn.
    fn takes_its_turn(&self, _: Instant) -> bool {
        self.last.is_none()
    }
}

/// Which waits an order is of, at a moment.
type Of = fn(&QueueWait, Instant) -> bool;

/// A combination's wait, by its repository and branch.
type Waits<'a> = (&'a (PathBuf, Option<String>), &'a QueueWait);

/// The next run that a part that frees is owed to.
struct Next {
    repository: PathBuf,
    cost: Cost,
    /// Whether it is a take that goes last.
    take: bool,
}

/// A pass, or a step, of a repository under way.
struct Pass {
    began: Instant,
    /// A pass, which rounds every branch, so its end ends the wait of each
    /// branch that did not ask; a step rounds one, and ends none.
    every_branch: bool,
    /// The branches that asked for room in it.
    asked: BTreeSet<Option<String>>,
    /// Whether the room has let go what it kept for it past [`PASS_KEEPS`].
    let_go: bool,
}

/// A session's or a preview's wait.
#[derive(Clone, Debug)]
struct SessionWait {
    id: u64,
    /// Its place in the line: the lowest number is first.
    number: u64,
    repository: PathBuf,
    /// The worktree its run is asked from, or its preview's name: with the
    /// repository, whose turn its run takes.
    worktree: String,
    /// The branch its run is held to, where its ask names one.
    branch: Option<String>,
    /// When it came to wait, which its wait for room is timed from.
    since: Instant,
    /// The cost of its last ask; the even share until it asks.
    cost: Cost,
}

/// How long a run whose part the room held waited for room, from the ask
/// first refused to the hold, zero where none was, by repository
/// and branch.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Wait {
    pub repository: PathBuf,
    /// The branch it was held for; `None` where its ask named none.
    pub branch: Option<String>,
    pub waited: Duration,
}

/// How a room counts the runs going on the host.
enum Count {
    /// Its own: each run started from a part, until it ends, with the
    /// repository and the branch it was held for and its cost.
    Own(BTreeMap<u64, Going>),
    /// The host's registry of running checks: every live entry, the parts
    /// it holds among them.
    Registry(HostCount),
}

/// The host's room: see the module's documentation.
pub struct Room {
    /// The gate's allocation: the cores and memory sluice may use.
    allocation: Cost,
    /// `[runs] max`, which divides the allocation's cores into the even
    /// share.
    bound: usize,
    /// The even shares of cores kept for combinations.
    reserved: usize,
    count: Count,
    held: BTreeMap<u64, Held>,
    /// Combinations' waits, by repository and branch.
    queue_waits: BTreeMap<(PathBuf, Option<String>), QueueWait>,
    /// The pass or step under way of each repository.
    passes: BTreeMap<PathBuf, Pass>,
    /// The line of sessions' and previews' waits, by number.
    session_waits: Vec<SessionWait>,
    /// Each part held since the last [`Room::waits`], with its wait.
    waits: Vec<Wait>,
    turn: Turn,
    /// Whether the next part is a take's past its hour, where one waits: the
    /// last one went to another run while such a take waited.
    second: bool,
    next: u64,
    /// The runs counted at the last look, so a run that ended is found.
    last: Option<usize>,
    /// When the host was drained, RFC 3339, while it is.
    drained: Option<String>,
}

impl Room {
    /// A room of the gate's `allocation`, its cores divided by `bound`
    /// into the even share, `reserved` even shares of them kept for
    /// combinations, counting only what it holds itself.
    pub fn new(allocation: Cost, bound: usize, reserved: usize) -> Room {
        Room {
            allocation,
            bound,
            reserved,
            count: Count::Own(BTreeMap::new()),
            held: BTreeMap::new(),
            queue_waits: BTreeMap::new(),
            session_waits: Vec::new(),
            passes: BTreeMap::new(),
            waits: Vec::new(),
            turn: Turn::Queue,
            second: false,
            next: 1,
            last: None,
            drained: None,
        }
    }

    /// A room as [`Room::new`], counting through the host's registry
    /// `registry`: every live entry, the runs that outlived an earlier room
    /// among them, counts against it at the cost it recorded.
    pub fn over(registry: HostCount, allocation: Cost, bound: usize, reserved: usize) -> Room {
        Room {
            count: Count::Registry(registry),
            ..Room::new(allocation, bound, reserved)
        }
    }

    /// `[runs] max`.
    pub fn bound(&self) -> usize {
        self.bound
    }

    /// The gate's allocation.
    pub fn allocation(&self) -> Cost {
        self.allocation
    }

    /// The even share: the cores a check with no declared cost takes.
    pub fn share(&self) -> usize {
        costs::even_share(self.allocation.cores, self.bound)
    }

    /// The allocation, `[runs] max` and the reserve as the host's settings
    /// say them now, from the next admission.
    pub fn allocate(&mut self, allocation: Cost, bound: usize, reserved: usize) {
        self.allocation = allocation;
        self.bound = bound;
        self.reserved = reserved;
    }

    /// When the host was drained, RFC 3339, while it is.
    pub fn drained(&self) -> Option<&str> {
        self.drained.as_deref()
    }

    /// The even shares kept for combinations.
    pub fn reserved(&self) -> usize {
        self.reserved
    }

    /// The cores kept for combinations: `reserved` even shares, never more
    /// than the allocation.
    pub fn reserve(&self) -> Cost {
        Cost {
            cores: self
                .reserved
                .saturating_mul(self.share())
                .min(self.allocation.cores),
            memory: 0,
        }
    }

    /// The cores the reserve keeps free for combinations while their runs
    /// and parts hold `holds`: the part of it they don't hold. The reserve
    /// is a floor for them, never the last free cores.
    fn kept(&self, holds: &Holds) -> Cost {
        self.reserve().less(&holds.queue)
    }

    /// The part of the allocation a run of `kind` may take: all of it for
    /// a combination's, and for any other all of it but the reserve.
    fn allocation_for(&self, kind: RunKind) -> Cost {
        match kind {
            RunKind::Queue => self.allocation,
            RunKind::Session | RunKind::Asked => self.allocation.less(&self.reserve()),
        }
    }

    /// What `declared` costs a run of `kind` on this room's allocation: a
    /// cost larger than the part of it `kind` may take is cut to that part.
    pub fn cost_of(&self, kind: RunKind, declared: &DeclaredCost) -> Cost {
        costs::resolve(declared, &self.allocation_for(kind), self.share())
    }

    pub fn turn(&self) -> Turn {
        self.turn
    }

    /// The runs going on the host and the parts held, by kind.
    pub fn running(&self) -> Result<Running> {
        let (mut out, going): (Running, Vec<RunKind>) = match &self.count {
            Count::Registry(r) => return r.running(),
            Count::Own(going) => (Running::default(), going.values().map(|g| g.kind).collect()),
        };
        for kind in self.held.values().map(|h| h.kind).chain(going) {
            match kind {
                RunKind::Queue => out.queue += 1,
                RunKind::Session | RunKind::Asked => out.sessions += 1,
            }
        }
        Ok(out)
    }

    /// The runs going on the host and the parts held, each as the host's
    /// registry records it.
    pub fn checks(&self) -> Result<Vec<host_count::Entry>> {
        Ok(match &self.count {
            // The registry holds the room's own parts among its entries.
            Count::Registry(r) => return r.checks(),
            Count::Own(going) => going
                .values()
                .map(|g| &g.entry)
                .chain(self.held.values().map(|h| &h.entry))
                .cloned()
                .collect(),
        })
    }

    /// The cores and memory the runs going on the host and the parts held
    /// hold, by kind.
    pub fn holds(&self) -> Result<Holds> {
        let mut out = match &self.count {
            // The registry holds the room's own parts among its entries.
            Count::Registry(r) => return r.holds(self.share()),
            Count::Own(going) => {
                let mut out = Holds::default();
                for g in going.values() {
                    out.add(entry_kind(g.kind), g.cost);
                }
                out
            }
        };
        for h in self.held.values() {
            out.add(entry_kind(h.kind), h.cost);
        }
        Ok(out)
    }

    /// The cost of the part `id`, where the room holds it.
    pub fn held_cost(&self, id: u64) -> Option<Cost> {
        self.held.get(&id).map(|h| h.cost)
    }

    /// Each repository's runs under test: its runs going and its parts
    /// held, of any kind but those asked for at a landed revision.
    fn under_test(&self) -> Result<BTreeMap<PathBuf, usize>> {
        let mut out: BTreeMap<PathBuf, usize> = match &self.count {
            // The registry holds the room's own parts among its entries.
            Count::Registry(r) => return r.under_test(),
            Count::Own(going) => {
                let mut out = BTreeMap::new();
                for g in going.values().filter(|g| g.kind != RunKind::Asked) {
                    *out.entry(g.repository.clone()).or_default() += 1;
                }
                out
            }
        };
        for h in self.held.values().filter(|h| h.kind != RunKind::Asked) {
            *out.entry(h.repository.clone()).or_default() += 1;
        }
        Ok(out)
    }

    /// The repositories with a combination waiting.
    fn queueing(&self) -> BTreeSet<&PathBuf> {
        self.queue_waits.keys().map(|(r, _)| r).collect()
    }

    /// The runs waiting, by kind: a repository's combinations as one.
    pub fn waiting(&self) -> Waiting {
        Waiting {
            queue: self.queueing().len(),
            sessions: self.session_waits.len(),
        }
    }

    /// The sessions' and previews' runs that wait, the first to start first.
    /// A combination that waits is in no line: the share orders it.
    pub fn in_line(&self) -> Vec<InLine> {
        self.session_waits
            .iter()
            .map(|w| InLine {
                repository: w.repository.clone(),
                worktree: w.worktree.clone(),
                branch: w.branch.clone(),
            })
            .collect()
    }

    /// The runs the room counts against its allocation, by repository and
    /// branch, and the cores and memory they hold: the registry's live
    /// entries, an entry that records no cost at the even share, or the
    /// room's own count, and the parts it holds. An ask or an entry naming
    /// no branch counts against the allocation and in no branch's row.
    pub fn running_by_branch(&self) -> Result<BTreeMap<(PathBuf, String), BranchRuns>> {
        let mut out = match &self.count {
            // The registry holds the room's own parts among its entries.
            Count::Registry(r) => return r.by_branch(self.share()),
            Count::Own(going) => {
                let mut out = BTreeMap::<_, BranchRuns>::new();
                for g in going.values() {
                    if let Some(branch) = &g.branch {
                        out.entry((g.repository.clone(), branch.clone()))
                            .or_default()
                            .add(g.cost);
                    }
                }
                out
            }
        };
        for h in self.held.values() {
            if let Some(branch) = &h.branch {
                out.entry((h.repository.clone(), branch.clone()))
                    .or_default()
                    .add(h.cost);
            }
        }
        Ok(out)
    }

    /// Each repository with a run under test or waiting, and its share.
    pub fn repositories(&self) -> Result<BTreeMap<PathBuf, Share>> {
        let mut out: BTreeMap<PathBuf, Share> = BTreeMap::new();
        for (repository, n) in self.under_test()? {
            out.entry(repository).or_default().under_test = n;
        }
        for repository in self.queueing() {
            out.entry(repository.clone()).or_default().waiting += 1;
        }
        for w in &self.session_waits {
            out.entry(w.repository.clone()).or_default().waiting += 1;
        }
        Ok(out)
    }

    /// A session's or a preview's wait for a run of `repository` on
    /// `branch`, where it names one, asked from `worktree`, or for the
    /// preview it names, from now, at the end of the line: its asker's id,
    /// which it asks with and lets go of.
    pub fn wait(&mut self, repository: &Path, worktree: &str, branch: Option<&str>) -> u64 {
        self.wait_at(repository, worktree, branch, Instant::now())
    }

    /// [`Room::wait`], from `now`.
    pub fn wait_at(
        &mut self,
        repository: &Path,
        worktree: &str,
        branch: Option<&str>,
        now: Instant,
    ) -> u64 {
        let id = self.id();
        let cost = self.cost_of(RunKind::Session, &DeclaredCost::EVEN_SHARE);
        self.session_waits.push(SessionWait {
            id,
            number: id,
            repository: repository.to_path_buf(),
            worktree: worktree.to_string(),
            branch: branch.map(str::to_string),
            since: now,
            cost,
        });
        id
    }

    /// Each part held since the last call, with its repository, its branch
    /// and how long its run waited for room, taken from the room.
    pub fn waits(&mut self) -> Vec<Wait> {
        std::mem::take(&mut self.waits)
    }

    /// The session's or preview's wait `id` is let go: its asker ended,
    /// however it ended, or its run started. It stands in the line no
    /// longer, and a part held from it goes back to none.
    pub fn let_go(&mut self, id: u64) {
        self.session_waits.retain(|w| w.id != id);
        for held in self.held.values_mut() {
            held.wait.take_if(|w| w.id == id);
        }
    }

    /// The wait `id` leaves the line as its run holds a part, and each other
    /// wait of its worktree goes to the end of the line, in their order.
    fn take_turn(&mut self, id: u64) -> Option<SessionWait> {
        let at = self.session_waits.iter().position(|w| w.id == id)?;
        let wait = self.session_waits.remove(at);
        let (own, mut line): (Vec<_>, Vec<_>) = std::mem::take(&mut self.session_waits)
            .into_iter()
            .partition(|w| w.repository == wait.repository && w.worktree == wait.worktree);
        for mut w in own {
            w.number = self.id();
            line.push(w);
        }
        self.session_waits = line;
        Some(wait)
    }

    /// Whether the pass or step of `repository` under way has run for
    /// [`PASS_KEEPS`] at `now`, so that no room is kept for it.
    fn long_pass(&self, repository: &Path, now: Instant) -> bool {
        self.passes
            .get(repository)
            .is_some_and(|p| now >= p.began + PASS_KEEPS)
    }

    /// The waits that `of` names, in the order the share puts them in: the
    /// one whose repository would have the fewest runs under test once those
    /// of its own branches before it start, and among equals the one that has
    /// waited longest. Each comes with those runs, and with how many of its
    /// own branches come before it.
    fn ranked(&self, of: Of, now: Instant) -> Result<Vec<(usize, usize, Waits<'_>)>> {
        let under = self.under_test()?;
        let mut by_repository: BTreeMap<&PathBuf, Vec<Waits<'_>>> = BTreeMap::new();
        for wait in self.queue_waits.iter().filter(|(_, w)| of(w, now)) {
            by_repository.entry(&wait.0 .0).or_default().push(wait);
        }
        let mut ranked = Vec::new();
        for (repository, mut waits) in by_repository {
            waits.sort_by_key(|(of, w)| {
                let of: &(PathBuf, Option<String>) = of;
                (w.since, &of.1)
            });
            let under = under.get(repository).copied().unwrap_or(0);
            let each = waits.into_iter().enumerate();
            ranked.extend(each.map(|(before, wait)| (under + before, before, wait)));
        }
        ranked.sort_by_key(|(under, _, (of, w))| (*under, w.since, *of));
        Ok(ranked)
    }

    /// The takes past their hour at `now`, the one whose hour began first
    /// before the others.
    fn past_their_hour(&self, now: Instant) -> Vec<Waits<'_>> {
        let waits = self.queue_waits.iter();
        let mut takes: Vec<_> = waits.filter(|(_, w)| w.past_its_hour(now)).collect();
        takes.sort_by_key(|(of, w)| (w.last.as_ref().map(|l| l.since), w.since, *of));
        takes
    }

    /// The take past its hour that room is kept for first at `now`, where
    /// the next part is such a take's.
    fn second_part(&self, now: Instant) -> Option<Waits<'_>> {
        self.past_their_hour(now)
            .into_iter()
            .filter(|_| self.second)
            .find(|((r, _), _)| !self.long_pass(r, now))
    }

    /// The repositories with a combination waiting, of those `of` names, that
    /// room is kept for at `now`, in the order the share puts them in: the one
    /// with the fewest runs under test first, and among equals the one that
    /// has waited longest. Each comes with its runs under test, and the moment and the
    /// cost of its branch that has waited longest. One whose pass has run
    /// for [`PASS_KEEPS`] is passed by.
    fn line(&self, of: Of, now: Instant) -> Result<Vec<(usize, Instant, PathBuf, Cost)>> {
        Ok(self
            .ranked(of, now)?
            .into_iter()
            .filter(|(_, before, ((r, _), _))| *before == 0 && !self.long_pass(r, now))
            .map(|(under, _, ((r, _), w))| (under, w.since, r.clone(), w.cost))
            .collect())
    }

    /// Every combination that waits, in the order in which they start: the
    /// take past its hour that the next part is owed to, then those that take
    /// their turn, then the takes that go last.
    pub fn combinations(&self, now: Instant) -> Result<Vec<WaitingCombination>> {
        let under = self.under_test()?;
        let ranked = |of: Of| -> Result<Vec<Waits<'_>>> {
            let ranked = self.ranked(of, now)?.into_iter();
            Ok(ranked.map(|(_, _, wait)| wait).collect())
        };
        let mut order: Vec<Waits<'_>> = self.second_part(now).into_iter().collect();
        let second = order.first().map(|(of, _)| *of);
        order.extend(ranked(QueueWait::takes_its_turn)?);
        let past = self.past_their_hour(now).into_iter();
        order.extend(past.filter(|(of, _)| Some(*of) != second));
        order.extend(ranked(QueueWait::before_its_hour)?);
        let said = |at: DateTime<Utc>| at.to_rfc3339_opts(SecondsFormat::Secs, true);
        Ok(order
            .into_iter()
            .map(|((repository, branch), w)| WaitingCombination {
                repository: repository.clone(),
                branch: branch.clone(),
                asked_at: said(w.asked_at),
                under_test: under.get(repository).copied().unwrap_or(0),
                why: if self.long_pass(repository, now) {
                    WaitsFor::LongPass
                } else if w.past_its_hour(now) {
                    WaitsFor::SecondPart
                } else if w.last.is_some() {
                    WaitsFor::GoesLast
                } else {
                    WaitsFor::Turn
                },
                takes: w.last.as_ref().map(|l| l.base.clone()),
                hour_ends_at: w.last.as_ref().map(|l| said(l.since + TAKE_GOES_LAST_FOR)),
            })
            .collect())
    }

    /// The costs of the combinations that come before `repository`'s of
    /// `branch` for the next room at `now`, of the waits that `of` names:
    /// those of its own branches that have waited longer, however long its
    /// pass has run, and those of the repositories that would have fewer runs
    /// under test once these start, and among equals have waited longer. One that asks with no wait
    /// recorded waits from its ask.
    fn ahead_of(
        &self,
        repository: &Path,
        branch: &Option<String>,
        of: Of,
        now: Instant,
    ) -> Result<Vec<Cost>> {
        let waits = self
            .queue_waits
            .get(&(repository.to_path_buf(), branch.clone()));
        let since = waits.map_or(now, |w| w.since);
        let mut ahead: Vec<Cost> = self
            .queue_waits
            .iter()
            .filter(|((r, b), w)| r == repository && b != branch && of(w, now))
            .filter(|((_, b), w)| (w.since, false, b) < (since, waits.is_none(), branch))
            .map(|(_, w)| w.cost)
            .collect();
        let under = self.under_test()?.get(repository).copied().unwrap_or(0) + ahead.len();
        ahead.extend(
            self.line(of, now)?
                .into_iter()
                .filter(|(n, s, r, _)| {
                    r != repository && (*n, *s, r.as_path()) < (under, since, repository)
                })
                .map(|(.., cost)| cost),
        );
        Ok(ahead)
    }

    /// The combination that the next part is owed to at `now`, where one
    /// waits: a take past its hour where the part is such a take's, then the
    /// one the share puts first, and then a take that goes last, where the
    /// room that every other run leaves holds it now. None while the host is
    /// drained.
    fn next_run(&self, now: Instant) -> Result<Option<Next>> {
        if self.drained.is_some() {
            return Ok(None);
        }
        if let Some(((repository, _), w)) = self.second_part(now) {
            return Ok(Some(Next {
                repository: repository.clone(),
                cost: w.cost,
                take: true,
            }));
        }
        let first = self
            .line(QueueWait::takes_its_turn, now)?
            .into_iter()
            .next();
        if let Some((_, _, repository, cost)) = first {
            return Ok(Some(Next {
                repository,
                cost,
                take: false,
            }));
        }
        let kept = |(r, _): &(PathBuf, Option<String>)| !self.long_pass(r, now);
        let past = self.past_their_hour(now).into_iter();
        let mut takes = past
            .filter(|(of, _)| kept(of))
            .map(|((r, _), w)| (r.clone(), w.cost));
        let first = match takes.next() {
            Some(first) => Some(first),
            None => {
                let line = self.line(QueueWait::before_its_hour, now)?;
                line.into_iter().next().map(|(_, _, r, cost)| (r, cost))
            }
        };
        let Some((repository, cost)) = first else {
            return Ok(None);
        };
        let holds = self.holds()?;
        let free = self.allocation.less(&holds.total());
        let left = self.left_to_takes(free, self.kept(&holds), now)?;
        Ok(cost.fits(&left).then_some(Next {
            repository,
            cost,
            take: true,
        }))
    }

    /// The repository whose combination the next free room is owed to at
    /// `now`, where one waits: the one the room's order puts first, a take
    /// that goes last only where it can start. None while the host is
    /// drained.
    pub fn owed(&self, now: Instant) -> Result<Option<PathBuf>> {
        Ok(self.next_run(now)?.map(|n| n.repository))
    }

    /// The combination [`Room::owed`] names the repository of, where the room
    /// free now holds its run.
    fn startable(&self, now: Instant) -> Result<Option<Next>> {
        let Some(next) = self.next_run(now)? else {
            return Ok(None);
        };
        let free = self.allocation.less(&self.holds()?.total());
        Ok(Some(next).filter(|n| n.cost.fits(&free)))
    }

    /// What `costs` in turn are owed of `left`: each the cost it fits in
    /// what the ones before it leave, and the first that does not fit all
    /// that is left, so no run behind it passes it.
    fn owed_of(left: Cost, costs: impl IntoIterator<Item = Cost>) -> Cost {
        let mut owed = Cost::default();
        for cost in costs {
            let rest = left.less(&owed);
            if cost.fits(&rest) {
                owed = owed.plus(&cost);
            } else {
                return left;
            }
        }
        owed
    }

    /// What the combinations that take their turn are owed of `free` at `now`.
    fn owed_to_combinations(&self, free: Cost, now: Instant) -> Result<Cost> {
        Ok(Room::owed_of(
            free,
            self.line(QueueWait::takes_its_turn, now)?
                .into_iter()
                .map(|(.., cost)| cost),
        ))
    }

    /// The costs of every combination that waits, that `of` names, that room
    /// is kept for at `now`: one for each branch.
    fn each_branch(&self, of: Of, now: Instant) -> Result<Vec<Cost>> {
        Ok(self
            .ranked(of, now)?
            .into_iter()
            .filter(|(_, _, ((r, _), _))| !self.long_pass(r, now))
            .map(|(_, _, (_, w))| w.cost)
            .collect())
    }

    /// What the take past its hour that the next part belongs to is owed of
    /// `free` at `now`.
    fn owed_to_the_second_part(&self, free: Cost, now: Instant) -> Cost {
        Room::owed_of(free, self.second_part(now).map(|(_, w)| w.cost))
    }

    /// The room of `free` that a take that goes last may start in at `now`,
    /// `kept` what the reserve keeps: less what the take past its hour is
    /// owed where the part is its own, less what each waiting branch's
    /// ordinary combination is owed, and less what the sessions' line is owed
    /// of the room beyond the reserve.
    fn left_to_takes(&self, free: Cost, kept: Cost, now: Instant) -> Result<Cost> {
        let mut before: Vec<Cost> = self
            .second_part(now)
            .map(|(_, w)| w.cost)
            .into_iter()
            .collect();
        before.extend(self.each_branch(QueueWait::takes_its_turn, now)?);
        let owed = Room::owed_of(free, before);
        let sessions = self.owed_to_sessions(free, kept, owed);
        Ok(free.less(&owed.plus(&sessions)))
    }

    /// What the sessions and previews waiting are owed of `free`, once the
    /// combinations are owed `owed`: of the room beyond `kept`, what the
    /// reserve keeps, each in the line's order.
    fn owed_to_sessions(&self, free: Cost, kept: Cost, owed: Cost) -> Cost {
        Room::owed_of(
            Room::sessions_room(free, kept, owed),
            self.session_waits.iter().map(|w| w.cost),
        )
    }

    /// The room a session's or a preview's run may take of `free`, once
    /// the combinations are owed `owed`: none of `kept`, what the reserve
    /// keeps, which counts toward what the combinations are owed.
    fn sessions_room(free: Cost, kept: Cost, owed: Cost) -> Cost {
        Cost {
            cores: free.cores.saturating_sub(kept.cores.max(owed.cores)),
            memory: free.memory.saturating_sub(owed.memory),
        }
    }

    /// Ask for a part for `asker`'s run at `now`, the run's repository
    /// named for the share and the registry's entry, its branch, where the
    /// ask names one, for its row, and `declared` the part of its cost its
    /// checks declare: held at its cost on this room's allocation, or
    /// refused with its wait and its cost recorded or renewed.
    pub fn ask(
        &mut self,
        asker: &Asker,
        repository: &Path,
        branch: Option<&str>,
        declared: &DeclaredCost,
        now: Instant,
    ) -> Result<Asked> {
        // A session's or a preview's run is held for the branch its wait
        // named where its ask names none.
        let branch: Option<String> = branch.map(str::to_string).or_else(|| match asker {
            Asker::Session(id) => self
                .session_waits
                .iter()
                .find(|w| w.id == *id)
                .and_then(|w| w.branch.clone()),
            Asker::Queue(_) | Asker::Take { .. } | Asker::Asked => None,
        });
        let kind = asker.kind();
        let cost = self.cost_of(kind, declared);
        let combination = asker.combination();
        if let Some((repo, last)) = &combination {
            if let Some(pass) = self.passes.get_mut(*repo) {
                pass.asked.insert(branch.clone());
            }
            // Whether it goes last is this ask's to say, whatever the one
            // before it said; the wait keeps its moment.
            if let Some(w) = self.queue_waits.get_mut(&((*repo).clone(), branch.clone())) {
                w.last.clone_from(last);
            }
        }
        if self.drained.is_some() {
            if let Some((repo, last)) = combination {
                self.queue_wait(repo, &branch, cost, last, now);
            }
            if let Asker::Session(id) = asker {
                self.session_wait(*id, cost);
            }
            return Ok(Asked::Refused(Why::Drained));
        }
        let holds = self.holds()?;
        let free = self.allocation.less(&holds.total());
        let kept = self.kept(&holds);
        // Whose the next contested run is, once the part is held.
        let mut turn = self.turn;
        // The next part is a take's past its hour, whoever has the turn.
        let second = self.owed_to_the_second_part(free, now);
        let refused = match asker {
            Asker::Queue(repo) => {
                let sessions = match self.turn {
                    Turn::Sessions => self.owed_to_sessions(free, kept, second),
                    Turn::Queue => Cost::default(),
                };
                let left = free.less(&second).less(&sessions);
                let ahead = self.ahead_of(repo, &branch, QueueWait::takes_its_turn, now)?;
                let ahead = Room::owed_of(left, ahead);
                if cost.fits(&left.less(&ahead)) {
                    // Room a waiting session could have taken: the next
                    // contested room is the sessions'.
                    let before = second.plus(&ahead);
                    if !self.session_waits.is_empty()
                        && Room::sessions_room(free, kept, before.plus(&cost))
                            != Room::sessions_room(free, kept, before)
                    {
                        turn = Turn::Sessions;
                    }
                    None
                } else {
                    Some(Why::Full)
                }
            }
            Asker::Take {
                repository: repo,
                since,
                due,
                ..
            } => {
                let of = (repo.clone(), branch.clone());
                let waits = self.queue_waits.get(&of).map_or(now, |w| w.since);
                let mine = (Some(*since), waits, &of);
                let past = *due <= now;
                // The takes past their hour that come before it.
                let mut before: Vec<Cost> = self
                    .past_their_hour(now)
                    .into_iter()
                    .filter(|(o, w)| {
                        **o != of
                            && !self.long_pass(&o.0, now)
                            && (!past || (w.last.as_ref().map(|l| l.since), w.since, *o) < mine)
                    })
                    .map(|(_, w)| w.cost)
                    .collect();
                let left = match self.second && past && before.is_empty() {
                    // The part is its own.
                    true => free,
                    false => {
                        let left = self.left_to_takes(free, kept, now)?;
                        // The first of them has its part among what
                        // `left_to_takes` keeps, where the part is its own.
                        let counted = usize::from(self.second && !before.is_empty());
                        if !past {
                            let of: Of = QueueWait::before_its_hour;
                            before.extend(self.ahead_of(repo, &branch, of, now)?);
                        }
                        left.less(&Room::owed_of(left, before.into_iter().skip(counted)))
                    }
                };
                (!cost.fits(&left)).then_some(Why::Full)
            }
            Asker::Session(id) => {
                self.session_wait(*id, cost);
                let first = self.session_waits.first().map(|w| w.id) == Some(*id);
                let owed = match self.turn {
                    Turn::Queue => self.owed_to_combinations(free.less(&second), now)?,
                    Turn::Sessions => Cost::default(),
                };
                let owed = second.plus(&owed);
                if !first || !cost.fits(&Room::sessions_room(free, kept, Cost::default())) {
                    Some(Why::Full)
                } else if !cost.fits(&Room::sessions_room(free, kept, owed)) {
                    Some(Why::CombinationFirst)
                } else {
                    turn = Turn::Queue;
                    None
                }
            }
            Asker::Asked => {
                let mut waiting = self.each_branch(QueueWait::takes_its_turn, now)?;
                waiting.extend(self.each_branch(|w, _| w.last.is_some(), now)?);
                let combinations = Room::owed_of(free, waiting);
                let sessions = self.owed_to_sessions(free, kept, Cost::default());
                let left = Room::sessions_room(free, kept, combinations).less(&sessions);
                (!cost.fits(&left)).then_some(Why::Full)
            }
        };
        if let Some(why) = refused {
            if let Some((repo, last)) = combination {
                self.queue_wait(repo, &branch, cost, last, now);
            }
            return Ok(Asked::Refused(why));
        }
        let entry = host_count::Entry {
            kind: entry_kind(kind),
            repository: repository.to_path_buf(),
            place: String::new(),
            run_dir: PathBuf::new(),
            pid: std::process::id(),
            admitted: chrono::Utc::now().to_rfc3339_opts(chrono::SecondsFormat::Secs, true),
            branch: branch.clone(),
            cost: Some(cost),
            asked: kind == RunKind::Asked,
        };
        let admission = match &self.count {
            Count::Registry(r) => {
                let limit = self.allocation_for(kind);
                match r.admit(&entry, limit, self.share())? {
                    Some(a) => Some(a),
                    // Another room over the host's registry took the room
                    // between the count and the admission.
                    None => {
                        if let Some((repo, last)) = combination {
                            self.queue_wait(repo, &branch, cost, last, now);
                        }
                        return Ok(Asked::Refused(Why::Full));
                    }
                }
            }
            Count::Own(_) => None,
        };
        // The part is held for certain: the turn passes on, and a session's
        // or a preview's wait leaves the line.
        self.turn = turn;
        let wait = match asker {
            Asker::Session(id) => self.take_turn(*id),
            Asker::Queue(_) | Asker::Take { .. } | Asker::Asked => None,
        };
        // The run's wait for room, from the ask first refused to this hold,
        // zero where none was.
        let since = match asker {
            Asker::Queue(repo)
            | Asker::Take {
                repository: repo, ..
            } => self
                .queue_waits
                .remove(&(repo.clone(), branch.clone()))
                .map(|w| w.since),
            Asker::Session(_) => wait.as_ref().map(|w| w.since),
            Asker::Asked => None,
        };
        // The next part is a take's past its hour once another run took one
        // while such a take waits, and another run's once a take did.
        match asker {
            Asker::Queue(_) | Asker::Session(_) => {
                self.second = !self.past_their_hour(now).is_empty();
            }
            Asker::Take { due, .. } if *due <= now => self.second = false,
            Asker::Take { .. } | Asker::Asked => {}
        }
        // A run that is owed no room waited for none.
        if *asker != Asker::Asked {
            self.waits.push(Wait {
                repository: repository.to_path_buf(),
                branch: branch.clone(),
                waited: since.map_or(Duration::ZERO, |s| now.saturating_duration_since(s)),
            });
        }
        let id = self.id();
        self.held.insert(
            id,
            Held {
                kind,
                repository: repository.to_path_buf(),
                branch,
                cost,
                entry,
                admission,
                wait,
            },
        );
        Ok(Asked::Held(id))
    }

    /// The session's or preview's run `id` still waits, owed `cost`, the
    /// cost of its last ask. One whose wait was let go joins nothing.
    fn session_wait(&mut self, id: u64, cost: Cost) {
        if let Some(w) = self.session_waits.iter_mut().find(|w| w.id == id) {
            w.cost = cost;
        }
    }

    /// `repository`'s combination of `branch` waits from `now`, or still
    /// waits from the moment it began, owed `cost`, the cost of its last ask,
    /// and goes last as `last`, that ask's, says.
    fn queue_wait(
        &mut self,
        repository: &Path,
        branch: &Option<String>,
        cost: Cost,
        last: Option<Last>,
        now: Instant,
    ) {
        let of = (repository.to_path_buf(), branch.clone());
        let wait = self.queue_waits.entry(of).or_insert_with(|| QueueWait {
            since: now,
            asked_at: Utc::now(),
            last: None,
            cost,
        });
        wait.cost = cost;
        wait.last = last;
    }

    /// A pass of `repository` begins at `now`, or a step of one branch of it
    /// where it is not of `every_branch`.
    fn begin_pass(&mut self, repository: &Path, every_branch: bool, now: Instant) {
        self.passes.insert(
            repository.to_path_buf(),
            Pass {
                began: now,
                every_branch,
                asked: BTreeSet::new(),
                let_go: false,
            },
        );
    }

    /// The pass or step of `repository` under way ended: a pass ends the
    /// wait of each branch that did not ask for room in it. Whether any
    /// wait ended.
    fn end_pass(&mut self, repository: &Path) -> bool {
        match self.passes.remove(repository) {
            Some(pass) if pass.every_branch => {
                self.end_waits(repository, |branch| !pass.asked.contains(branch))
            }
            _ => false,
        }
    }

    /// `repository`'s task ended: no round asks for it any more, so its
    /// waits end. Whether any did.
    fn end_task(&mut self, repository: &Path) -> bool {
        self.passes.remove(repository);
        self.end_waits(repository, |_| true)
    }

    /// End the wait of each branch of `repository` that `ends` names;
    /// whether any did.
    fn end_waits(&mut self, repository: &Path, ends: impl Fn(&Option<String>) -> bool) -> bool {
        let were = self.queue_waits.len();
        self.queue_waits
            .retain(|(r, b), _| r != repository || !ends(b));
        self.queue_waits.len() < were
    }

    /// The part `id` begins its run in `run_dir`, in the place `place`:
    /// its registry entry names them from now.
    pub fn begin(&mut self, id: u64, place: &str, run_dir: &Path) -> Result<()> {
        if let Some(held) = self.held.get_mut(&id) {
            if let Some(a) = &mut held.admission {
                a.begin(place, run_dir)?;
            }
            held.entry.place = place.to_string();
            held.entry.run_dir = run_dir.to_path_buf();
        }
        Ok(())
    }

    /// The part `id`'s run's supervisor holds its run directory, or held it
    /// and has ended, so its lock alone counts the run from now: the part is
    /// the room's no longer.
    pub fn started(&mut self, id: u64) {
        if let Some(held) = self.held.remove(&id) {
            if let Some(a) = held.admission {
                a.started();
            }
            if let Count::Own(going) = &mut self.count {
                going.insert(
                    id,
                    Going {
                        entry: held.entry,
                        kind: held.kind,
                        repository: held.repository,
                        branch: held.branch,
                        cost: held.cost,
                    },
                );
            }
        }
    }

    /// The part `id` dropped unstarted, by a start that failed, a refused
    /// write or a connection that closed: its room is free at once, and the
    /// repository it is owed to is answered, where one waits. The session's
    /// or preview's wait it was held from stands in the line again, at the
    /// number it had.
    pub fn give_back(&mut self, id: u64) -> Option<PathBuf> {
        // The part's entry in the registry goes here, before the runs are
        // counted.
        let wait = self.held.remove(&id)?.wait;
        if let Some(wait) = wait {
            let at = self
                .session_waits
                .partition_point(|w| w.number < wait.number);
            self.session_waits.insert(at, wait);
        }
        self.last = self.running().ok().map(|r| r.total());
        self.owed(Instant::now()).ok().flatten()
    }

    /// The run in `run_dir`, whose part was just let go, looked at once
    /// more: one that ended while the part was still held freed no room as
    /// it ended, so the repository the room is owed to is answered, where
    /// one waits. One still supervised is among the runs of the last look
    /// from here, so [`Room::freed`] finds its end.
    fn look_again(&mut self, run_dir: &Path) -> Option<PathBuf> {
        // Counted first: a run supervised after the count was in it.
        let total = self.running().ok().map(|r| r.total());
        self.last = self.last.max(total);
        if supervised(run_dir).unwrap_or(false) {
            return None;
        }
        self.owed(Instant::now()).ok().flatten()
    }

    /// The repository a run that ended since the last look is owed to, at
    /// `now`, where a run ended and one waits: the runs counted now are
    /// fewer than at the last look.
    pub fn freed(&mut self, now: Instant) -> Result<Option<PathBuf>> {
        let total = self.running()?.total();
        let was = self.last.replace(total);
        match was {
            Some(was) if total < was => self.owed(now),
            _ => Ok(None),
        }
    }

    /// The run started from part `id` ended, where no registry counts it.
    pub fn ended(&mut self, id: u64) {
        if let Count::Own(going) = &mut self.count {
            going.remove(&id);
        }
    }

    /// Whether any part is held or any run waits: what keeps the host
    /// process from ending.
    pub fn busy(&self) -> bool {
        !self.held.is_empty() || !self.queue_waits.is_empty() || !self.session_waits.is_empty()
    }

    /// When the next pass under way of a repository that waits has run for
    /// [`PASS_KEEPS`], and the host process has the room let go what it
    /// keeps for it ([`Shared::let_go_long_passes`]).
    pub fn next_let_go(&self) -> Option<Instant> {
        let queueing = self.queueing();
        self.passes
            .iter()
            .filter(|(r, p)| !p.let_go && queueing.contains(r))
            .map(|(_, p)| p.began + PASS_KEEPS)
            .min()
    }

    fn id(&mut self) -> u64 {
        let id = self.next;
        self.next += 1;
        id
    }
}

/// The registry's kind of a run of `kind`.
fn entry_kind(kind: RunKind) -> host_count::Kind {
    match kind {
        RunKind::Queue => host_count::Kind::Queue,
        RunKind::Session | RunKind::Asked => host_count::Kind::Session,
    }
}

/// Who asks for a run of `repository` that goes last as `goes_last` says,
/// where the wall clock reads `wall` as the room's reads `now`.
pub fn take_asker(
    repository: &Path,
    goes_last: &GoesLast,
    wall: DateTime<Utc>,
    now: Instant,
) -> Result<Asker> {
    let since = &goes_last.since;
    let since = DateTime::parse_from_rfc3339(since)
        .with_context(|| format!("reading {since:?}, when a take's hour began"))?
        .with_timezone(&Utc);
    // One that is over already is over now.
    let left = (since + TAKE_GOES_LAST_FOR - wall)
        .to_std()
        .unwrap_or_default();
    Ok(Asker::Take {
        repository: repository.to_path_buf(),
        base: goes_last.base.clone(),
        since,
        due: now + left,
    })
}

/// What a freed part's repository is told: the host process's task of it
/// passes at once.
pub type Owed = Arc<dyn Fn(&Path) + Send + Sync>;

/// The room as every holder in one process shares it, with whom it tells
/// of a freed part's repository.
#[derive(Clone)]
pub struct Shared {
    room: Arc<Mutex<Room>>,
    owed: Arc<Mutex<Option<Owed>>>,
    /// Moved each time a part is given back or taken by its run, a run
    /// ends, a wait goes or the bounds change: a session's or a preview's
    /// wait asks again then, and the host process looks at whether it
    /// is idle.
    changed: Arc<tokio::sync::watch::Sender<u64>>,
}

impl Shared {
    pub fn new(room: Room) -> Shared {
        Shared {
            room: Arc::new(Mutex::new(room)),
            owed: Arc::default(),
            changed: Arc::new(tokio::sync::watch::Sender::new(0)),
        }
    }

    /// Say that the room changed.
    pub fn changed(&self) {
        self.changed.send_modify(|n| *n = n.wrapping_add(1));
    }

    /// A receiver that changes each time the room changes.
    pub fn subscribe(&self) -> tokio::sync::watch::Receiver<u64> {
        self.changed.subscribe()
    }

    /// The room, for one step; a holder that panicked leaves it as it was.
    pub fn lock(&self) -> MutexGuard<'_, Room> {
        self.room.lock().unwrap_or_else(|e| e.into_inner())
    }

    /// Tell `owed` of each repository a part that frees is owed to.
    pub fn on_free(&self, owed: impl Fn(&Path) + Send + Sync + 'static) {
        *self.owed.lock().unwrap_or_else(|e| e.into_inner()) = Some(Arc::new(owed));
    }

    /// Tell whom the room tells that a part `repository` is owed to frees.
    pub fn tell(&self, repository: &Path) {
        let owed = self.owed.lock().unwrap_or_else(|e| e.into_inner()).clone();
        if let Some(owed) = owed {
            owed(repository);
        }
    }

    /// The host is drained since `since`: the room starts no run from here.
    pub fn drain(&self, since: String) {
        self.lock().drained = Some(since);
        self.changed();
    }

    /// The host is open: each run that waits asks again at once, the
    /// repository of each combination that waits told among them.
    pub fn open(&self) {
        let waiting = {
            let mut room = self.lock();
            room.drained = None;
            let now = Instant::now();
            // Those that take their turn first, the takes that go last after.
            let order = room.combinations(now).unwrap_or_default();
            let mut told = BTreeSet::new();
            order
                .into_iter()
                .filter(|c| !room.long_pass(&c.repository, now))
                .map(|c| c.repository)
                .filter(|r| told.insert(r.clone()))
                .collect::<Vec<_>>()
        };
        self.changed();
        for repository in waiting {
            self.tell(&repository);
        }
    }

    /// A pass of `repository` runs until the answer is dropped, which ends
    /// the wait of each of its branches that asked for no room in it.
    pub fn passing(&self, repository: &Path) -> Passing {
        self.begin(repository, true)
    }

    /// A step of one branch of `repository` runs until the answer is
    /// dropped, which ends no wait.
    pub fn stepping(&self, repository: &Path) -> Passing {
        self.begin(repository, false)
    }

    fn begin(&self, repository: &Path, every_branch: bool) -> Passing {
        self.lock()
            .begin_pass(repository, every_branch, Instant::now());
        Passing {
            room: self.clone(),
            repository: repository.to_path_buf(),
        }
    }

    /// `repository`'s task ended, and its waits with it.
    pub fn task_ended(&self, repository: &Path) {
        let ended = self.lock().end_task(repository);
        if ended {
            self.kept_less();
        }
    }

    /// Room is kept no longer for a repository whose pass has run for
    /// [`PASS_KEEPS`]: the next in the line is told.
    pub fn let_go_long_passes(&self) {
        let now = Instant::now();
        for pass in self.lock().passes.values_mut() {
            pass.let_go |= now >= pass.began + PASS_KEEPS;
        }
        self.kept_less();
    }

    /// The room keeps less than it did: say so, and tell the repository
    /// whose run fits what is free now.
    fn kept_less(&self) {
        let next = self.lock().startable(Instant::now()).ok().flatten();
        self.changed();
        if let Some(next) = next {
            self.tell(&next.repository);
        }
    }

    /// The session's or preview's wait `id` is let go, however its command
    /// ended ([`Room::let_go`]).
    pub fn let_go(&self, id: u64) {
        self.lock().let_go(id);
        self.a_sessions_wait_ended();
    }

    /// A session's or a preview's wait ended, by its run's start or its
    /// command's end: another is first in the line now, and a take that goes
    /// last can start in what the line is owed no longer, so its repository is
    /// told where it can.
    pub fn a_sessions_wait_ended(&self) {
        let next = self.lock().startable(Instant::now()).ok().flatten();
        self.changed();
        if let Some(next) = next.filter(|n| n.take) {
            self.tell(&next.repository);
        }
    }

    /// A part for a run of `repository` on `branch` that holds only takes
    /// that sluice made and nobody waits for, as the check seam's `hold_take`
    /// gives it: the room's clock judges the hour that `goes_last` counts
    /// from its landing.
    pub fn hold_take(
        &self,
        repository: &Path,
        branch: &str,
        goes_last: &GoesLast,
        declared: &DeclaredCost,
    ) -> Result<Option<Part>> {
        let now = Instant::now();
        let asker = take_asker(repository, goes_last, Utc::now(), now)?;
        let asked = self
            .lock()
            .ask(&asker, repository, Some(branch), declared, now)?;
        Ok(match asked {
            Asked::Held(id) => Some(self.part(RunKind::Queue, id)),
            Asked::Refused(_) => None,
        })
    }

    /// A part of `kind` for a run of `repository` on `branch`, whose checks
    /// declare `declared`, as the check seam's `hold` gives it; `None` where
    /// the room refuses it, a combination's wait recorded. A session's or a
    /// preview's ask here waits for nothing: its wait is let go as it is
    /// refused.
    pub fn hold(
        &self,
        kind: RunKind,
        repository: &Path,
        branch: &str,
        declared: &DeclaredCost,
    ) -> Result<Option<Part>> {
        let mut room = self.lock();
        let asked = match kind {
            RunKind::Queue => room.ask(
                &Asker::Queue(repository.to_path_buf()),
                repository,
                Some(branch),
                declared,
                Instant::now(),
            )?,
            RunKind::Asked => room.ask(
                &Asker::Asked,
                repository,
                Some(branch),
                declared,
                Instant::now(),
            )?,
            RunKind::Session => {
                let waiter = room.wait(repository, "", Some(branch));
                let asked = room.ask(
                    &Asker::Session(waiter),
                    repository,
                    Some(branch),
                    declared,
                    Instant::now(),
                );
                room.let_go(waiter);
                asked?
            }
        };
        drop(room);
        Ok(match asked {
            Asked::Held(id) => Some(self.part(kind, id)),
            Asked::Refused(_) => None,
        })
    }

    /// The room's part `id`, which gives it back when dropped unstarted.
    pub fn holding(&self, id: u64) -> Holding {
        let cost = self.lock().held_cost(id).unwrap_or_default();
        Holding {
            room: self.clone(),
            id,
            cost,
            done: false,
        }
    }

    /// The seam's part for the room's part `id`, which gives it back when
    /// dropped unstarted.
    pub fn part(&self, kind: RunKind, id: u64) -> Part {
        let holding = self.holding(id);
        Part::new(kind, holding.cost(), holding)
    }
}

/// A pass or a step of a repository under way, as the room counts it, until
/// it is dropped, however it ends.
pub struct Passing {
    room: Shared,
    repository: PathBuf,
}

impl Drop for Passing {
    fn drop(&mut self) {
        let ended = self.room.lock().end_pass(&self.repository);
        if ended {
            self.room.kept_less();
        }
    }
}

/// A part of the room as the seam carries it: given back when dropped
/// unless its run's supervisor took it.
pub struct Holding {
    room: Shared,
    id: u64,
    /// The cores and memory it holds.
    cost: Cost,
    done: bool,
}

impl Holding {
    /// The cores and memory the part holds: what its run is given.
    pub fn cost(&self) -> Cost {
        self.cost
    }

    /// Its run begins in `run_dir`, in the place `place`.
    pub fn begin(&self, place: &str, run_dir: &Path) -> Result<()> {
        self.room.lock().begin(self.id, place, run_dir)
    }

    /// Its run's supervisor holds the run directory, or held it and has
    /// ended: the part is let go, and each session that waits asks again. No
    /// waiting combination is told.
    pub fn started(mut self) {
        self.room.lock().started(self.id);
        self.done = true;
        self.room.changed();
    }

    /// The start of its run in `run_dir` was heard, later than the call that
    /// asked for it: the part is let go as [`Holding::started`] lets it go,
    /// and the repository the room is owed to is told where the run has
    /// ended meanwhile.
    pub fn heard(self, run_dir: &Path) {
        let room = self.room.clone();
        self.started();
        let owed = room.lock().look_again(run_dir);
        if let Some(repository) = owed {
            room.tell(&repository);
        }
    }
}

impl Drop for Holding {
    fn drop(&mut self) {
        if !self.done {
            let owed = self.room.lock().give_back(self.id);
            self.room.changed();
            if let Some(repository) = owed {
                self.room.tell(&repository);
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// A room's allocation of `n` runs of the even share, four cores each,
    /// where a test names a bound of `n`.
    fn runs(n: usize) -> Cost {
        Cost {
            cores: 4 * n,
            memory: 64 << 30,
        }
    }

    /// An ask whose checks declare no cost.
    const EVEN: DeclaredCost = DeclaredCost::EVEN_SHARE;

    fn repo() -> PathBuf {
        PathBuf::from("/host/repo.git")
    }

    fn queue() -> Asker {
        Asker::Queue(repo())
    }

    /// Hold a part of `asker` at `now`, for `repository`, its id.
    fn held_for(room: &mut Room, asker: &Asker, repository: &Path, now: Instant) -> u64 {
        match room.ask(asker, repository, None, &EVEN, now).unwrap() {
            Asked::Held(id) => id,
            Asked::Refused(why) => panic!("{asker:?} refused: {why:?}"),
        }
    }

    fn held(room: &mut Room, asker: &Asker, now: Instant) -> u64 {
        held_for(room, asker, &repo(), now)
    }

    fn refused_for(room: &mut Room, asker: &Asker, repository: &Path, now: Instant) -> Why {
        match room.ask(asker, repository, None, &EVEN, now).unwrap() {
            Asked::Held(id) => panic!("{asker:?} held {id}"),
            Asked::Refused(why) => why,
        }
    }

    fn refused(room: &mut Room, asker: &Asker, now: Instant) -> Why {
        refused_for(room, asker, &repo(), now)
    }

    /// A run of `asker`'s held and started at `now`, going until it ends.
    fn go(room: &mut Room, asker: &Asker, now: Instant) -> u64 {
        let id = held(room, asker, now);
        room.started(id);
        id
    }

    /// satisfies: `sluice-runs-named-checks-at-a-landed-revision-when-asked`:
    /// a check asked for at a landed revision takes only the room that the
    /// combinations, the sessions and the reserve leave, of any repository;
    /// refused, it is owed nothing; and the share never counts it.
    #[test]
    fn an_asked_run_takes_only_what_the_queue_leaves() {
        let now = Instant::now();
        let other = PathBuf::from("/host/other.git");
        let elsewhere = Asker::Queue(other.clone());

        // The reserve is kept from it, and the rest is its to take.
        let mut room = Room::new(runs(2), 2, 1);
        let asked = go(&mut room, &Asker::Asked, now);
        assert_eq!(refused(&mut room, &Asker::Asked, now), Why::Full);
        let holds = room.holds().unwrap();
        assert_eq!((holds.queue.cores, holds.sessions.cores), (0, 4));
        // It took none of what a combination may take first.
        let queued = go(&mut room, &queue(), now);
        room.ended(asked);
        room.ended(queued);

        // The room that a waiting combination is owed, whichever repository
        // it is of, is never an asked run's, though the run would fit and
        // the turn is the sessions'.
        let two = DeclaredCost {
            cores: 2,
            memory: 0,
            undeclared: false,
        };
        let mut room = Room::new(runs(2), 2, 0);
        let first = go(&mut room, &queue(), now);
        let half = room.ask(&queue(), &repo(), None, &two, now).unwrap();
        assert!(matches!(half, Asked::Held(_)));
        assert_eq!(
            refused_for(&mut room, &elsewhere, &other, now),
            Why::Full,
            "two cores are left of the four it needs"
        );
        for turn in [Turn::Queue, Turn::Sessions] {
            room.turn = turn;
            let small = room.ask(&Asker::Asked, &repo(), None, &two, now).unwrap();
            assert_eq!(small, Asked::Refused(Why::Full), "{turn:?}");
            assert_eq!(room.turn(), turn);
        }
        // Refused, it is owed nothing: the room that frees is the
        // combination's, and nothing of the ask waits.
        assert_eq!(room.waiting().queue, 1);
        assert_eq!(room.waiting().sessions, 0);
        room.ended(first);
        held_for(&mut room, &elsewhere, &other, now);

        // Nor is what a waiting session is owed.
        let mut room = Room::new(runs(1), 1, 0);
        let going = go(&mut room, &queue(), now);
        let agent = room.wait(&repo(), "", None);
        assert_eq!(refused(&mut room, &Asker::Session(agent), now), Why::Full);
        room.ended(going);
        assert_eq!(refused(&mut room, &Asker::Asked, now), Why::Full);
        held(&mut room, &Asker::Session(agent), now);

        // The share puts first the repository with the fewest runs, and an
        // asked run is none of them.
        let mut room = Room::new(runs(3), 3, 0);
        let asked = go(&mut room, &Asker::Asked, now);
        let theirs = held_for(&mut room, &elsewhere, &other, now);
        room.started(theirs);
        let shares = room.repositories().unwrap();
        assert_eq!(shares.get(&repo()), None);
        assert_eq!(shares[&other].under_test, 1);
        assert!(room.waits().iter().all(|w| w.repository == other));
        room.ended(asked);

        // Two repositories' combinations wait for one place: the one that
        // waited longer comes first, though it has an asked run going.
        let later = now + Duration::from_secs(1);
        let mut room = Room::new(runs(2), 2, 0);
        go(&mut room, &Asker::Asked, now);
        let waited = room.wait(&repo(), "", None);
        let session = go(&mut room, &Asker::Session(waited), now);
        assert_eq!(refused(&mut room, &queue(), now), Why::Full);
        assert_eq!(refused_for(&mut room, &elsewhere, &other, later), Why::Full);
        room.ended(session);
        assert_eq!(room.owed(later).unwrap(), Some(repo()));
    }

    /// Where a combination's run and a session's both wait for one free
    /// run, the combination's starts, whichever asks first.
    #[test]
    fn a_combination_takes_a_free_run_before_a_waiting_session() {
        let now = Instant::now();
        let mut room = Room::new(runs(1), 1, 0);
        let going = go(&mut room, &queue(), now);
        let agent = room.wait(&repo(), "", None);
        assert_eq!(refused(&mut room, &Asker::Session(agent), now), Why::Full);
        assert_eq!(refused(&mut room, &queue(), now), Why::Full);
        room.ended(going);
        assert_eq!(
            refused(&mut room, &Asker::Session(agent), now),
            Why::CombinationFirst,
            "the free run is owed to the waiting combination"
        );
        held(&mut room, &queue(), now);
        assert_eq!(room.turn(), Turn::Sessions);
    }

    /// Once a combination's run started in room a waiting session could
    /// have taken, the next such room is the session's.
    #[test]
    fn the_next_contested_run_is_a_waiting_sessions_after_a_combination_took_one() {
        let now = Instant::now();
        let mut room = Room::new(runs(1), 1, 0);
        let going = go(&mut room, &queue(), now);
        let agent = room.wait(&repo(), "", None);
        assert_eq!(refused(&mut room, &Asker::Session(agent), now), Why::Full);
        room.ended(going);
        let first = go(&mut room, &queue(), now);
        assert_eq!(room.turn(), Turn::Sessions);
        room.ended(first);
        // The next combination's ask comes first, and is refused.
        assert_eq!(refused(&mut room, &queue(), now), Why::Full);
        held(&mut room, &Asker::Session(agent), now);
        assert_eq!(room.turn(), Turn::Queue);
        assert_eq!(room.waiting().sessions, 0);
    }

    /// Two agents' checks hold both runs of a bound of two, a third waits,
    /// and a combination falls due; the combination takes the first run to
    /// end, and the third agent the second, though the branch's next
    /// combination waits.
    #[test]
    fn s75_turns_on_a_bound_of_two() {
        let now = Instant::now();
        let mut room = Room::new(runs(2), 2, 0);
        let (one, two) = (room.wait(&repo(), "", None), room.wait(&repo(), "", None));
        let first = go(&mut room, &Asker::Session(one), now);
        let second = go(&mut room, &Asker::Session(two), now);
        let third = room.wait(&repo(), "", None);
        assert_eq!(refused(&mut room, &Asker::Session(third), now), Why::Full);
        assert_eq!(refused(&mut room, &queue(), now), Why::Full);
        assert_eq!(
            room.waiting(),
            Waiting {
                queue: 1,
                sessions: 1
            }
        );

        room.ended(first);
        assert_eq!(
            refused(&mut room, &Asker::Session(third), now),
            Why::CombinationFirst
        );
        go(&mut room, &queue(), now);
        assert_eq!(
            refused(&mut room, &Asker::Session(third), now),
            Why::Full,
            "the third agent's check still waits"
        );

        room.ended(second);
        assert_eq!(refused(&mut room, &queue(), now), Why::Full);
        held(&mut room, &Asker::Session(third), now);
        assert_eq!(room.turn(), Turn::Queue);
    }

    /// Runs of two worktrees start in the order they came to wait, whatever
    /// repository they are for.
    #[test]
    fn sessions_start_in_the_order_they_came_to_wait() {
        let now = Instant::now();
        let mut room = Room::new(runs(1), 1, 0);
        let going = go(&mut room, &queue(), now);
        let other = PathBuf::from("/host/other.git");
        let (a, b) = (room.wait(&repo(), "", None), room.wait(&other, "", None));
        room.ended(going);
        assert_eq!(
            refused_for(&mut room, &Asker::Session(b), &other, now),
            Why::Full
        );
        held(&mut room, &Asker::Session(a), now);
        assert_eq!(
            refused_for(&mut room, &Asker::Session(b), &other, now),
            Why::Full
        );
        assert_eq!(room.waiting().sessions, 1);
    }

    /// A run of `worktree` of [`repo`] that comes to wait, by its name and
    /// its asker.
    fn comes(room: &mut Room, name: &'static str, worktree: &str) -> (&'static str, Asker) {
        let id = room.wait(&repo(), worktree, None);
        (name, Asker::Session(id))
    }

    /// The names of `waiting` in the order they start as each run ends in
    /// turn, the run `going` first: at each end every run still waiting
    /// asks, the last to come first.
    fn starts(
        room: &mut Room,
        mut going: u64,
        mut waiting: Vec<(&'static str, Asker)>,
        now: Instant,
    ) -> Vec<&'static str> {
        let mut order = Vec::new();
        while !waiting.is_empty() {
            room.ended(going);
            let mut started = None;
            for at in (0..waiting.len()).rev() {
                let asked = room.ask(&waiting[at].1, &repo(), None, &EVEN, now);
                if let Asked::Held(id) = asked.unwrap() {
                    assert!(started.replace((at, id)).is_none(), "two started at once");
                    room.started(id);
                }
            }
            let (at, id) = started.expect("a run that waits starts");
            order.push(waiting.remove(at).0);
            going = id;
        }
        order
    }

    /// Six runs of one worktree wait, and then one each of two others: the
    /// two others start second and third.
    #[test]
    fn worktrees_take_turns_in_the_line() {
        let now = Instant::now();
        let mut room = Room::new(runs(1), 1, 0);
        let going = go(&mut room, &queue(), now);
        let mut waiting: Vec<_> = ["a1", "a2", "a3", "a4", "a5", "a6"]
            .into_iter()
            .map(|name| comes(&mut room, name, "/w/a"))
            .collect();
        waiting.push(comes(&mut room, "b", "/w/b"));
        waiting.push(comes(&mut room, "c", "/w/c"));
        assert_eq!(
            starts(&mut room, going, waiting, now),
            ["a1", "b", "c", "a2", "a3", "a4", "a5", "a6"]
        );
    }

    /// Two runs end at once: one worktree's second run waits for another
    /// worktree's, though it asks first.
    #[test]
    fn the_line_gives_two_free_runs_to_two_worktrees() {
        let now = Instant::now();
        let mut room = Room::new(runs(2), 2, 0);
        let going = [go(&mut room, &queue(), now), go(&mut room, &queue(), now)];
        let (_, a1) = comes(&mut room, "a1", "/w/a");
        let (_, a2) = comes(&mut room, "a2", "/w/a");
        let (_, b) = comes(&mut room, "b", "/w/b");
        for id in going {
            room.ended(id);
        }
        held(&mut room, &a1, now);
        assert_eq!(refused(&mut room, &a2, now), Why::Full);
        held(&mut room, &b, now);
        assert_eq!(refused(&mut room, &a2, now), Why::Full);
        assert_eq!(room.waiting().sessions, 1);
    }

    /// A worktree that comes to wait after another's turn stands behind it.
    #[test]
    fn the_line_puts_a_later_worktree_behind() {
        let now = Instant::now();
        let mut room = Room::new(runs(1), 1, 0);
        let (_, a1) = comes(&mut room, "a1", "/w/a");
        let a2 = comes(&mut room, "a2", "/w/a");
        let going = go(&mut room, &a1, now);
        let b = comes(&mut room, "b", "/w/b");
        assert_eq!(starts(&mut room, going, vec![a2, b], now), ["a2", "b"]);
    }

    /// One worktree alone in the line keeps the order its runs came in.
    #[test]
    fn the_line_keeps_one_worktrees_order() {
        let now = Instant::now();
        let mut room = Room::new(runs(1), 1, 0);
        let going = go(&mut room, &queue(), now);
        let waiting = ["a1", "a2", "a3"]
            .map(|name| comes(&mut room, name, "/w/a"))
            .to_vec();
        assert_eq!(starts(&mut room, going, waiting, now), ["a1", "a2", "a3"]);
    }

    /// Each preview is a worktree of its own in the line.
    #[test]
    fn the_line_gives_each_preview_a_turn() {
        let now = Instant::now();
        let mut room = Room::new(runs(1), 1, 0);
        let going = go(&mut room, &queue(), now);
        let waiting = vec![
            comes(&mut room, "a1", "/w/a"),
            comes(&mut room, "a2", "/w/a"),
            comes(&mut room, "one", "preview/0a1b2c3d4e5f"),
            comes(&mut room, "two", "preview/5f4e3d2c1b0a"),
        ];
        assert_eq!(
            starts(&mut room, going, waiting, now),
            ["a1", "one", "two", "a2"]
        );
    }

    /// `a-freed-part-goes-to-the-repository-with-the-fewest-runs-under-test@8aa62d48b80f`:
    /// the turns of worktrees move no combination: with one always waiting,
    /// a combination's run starts before each of the line's.
    #[test]
    fn combinations_take_turns_with_the_line_as_before() {
        let now = Instant::now();
        let mut room = Room::new(runs(1), 1, 0);
        let mut going = go(&mut room, &queue(), now);
        let mut line = vec![
            comes(&mut room, "a1", "/w/a"),
            comes(&mut room, "a2", "/w/a"),
            comes(&mut room, "b", "/w/b"),
        ];
        let mut order = Vec::new();
        while !line.is_empty() {
            assert_eq!(refused(&mut room, &queue(), now), Why::Full);
            room.ended(going);
            for (_, agent) in &line {
                refused(&mut room, agent, now);
            }
            let combination = go(&mut room, &queue(), now);
            order.push("combination");
            assert_eq!(refused(&mut room, &queue(), now), Why::Full);
            room.ended(combination);
            assert_eq!(refused(&mut room, &queue(), now), Why::Full);
            let (at, id) = line
                .iter()
                .enumerate()
                .find_map(|(at, (_, agent))| {
                    match room.ask(agent, &repo(), None, &EVEN, now).unwrap() {
                        Asked::Held(id) => Some((at, id)),
                        Asked::Refused(_) => None,
                    }
                })
                .expect("the line's turn");
            room.started(id);
            order.push(line.remove(at).0);
            going = id;
        }
        assert_eq!(
            order,
            ["combination", "a1", "combination", "b", "combination", "a2"]
        );
    }

    /// A run whose start is refused stands where it stood, before the runs
    /// that stood behind it and a worktree that came meanwhile; its
    /// worktree's other run goes after them both.
    #[test]
    fn a_refused_start_keeps_its_place_in_the_line() {
        let now = Instant::now();
        let mut room = Room::new(runs(1), 1, 0);
        let mut waiting = vec![
            comes(&mut room, "a1", "/w/a"),
            comes(&mut room, "a2", "/w/a"),
            comes(&mut room, "b", "/w/b"),
        ];
        let part = held(&mut room, &waiting[0].1, now);
        assert_eq!(room.waiting().sessions, 2);
        room.give_back(part);
        assert_eq!(room.waiting().sessions, 3);
        waiting.push(comes(&mut room, "c", "/w/c"));
        // No run goes: `starts` ends a run the room does not know.
        assert_eq!(
            starts(&mut room, part, waiting, now),
            ["a1", "b", "c", "a2"]
        );
    }

    /// A run whose command ends after its start was refused, or while its
    /// part is held, stands in the line no longer: the next one starts.
    #[test]
    fn a_refused_start_whose_command_ends_leaves_the_line() {
        let now = Instant::now();
        for given_back_first in [true, false] {
            let mut room = Room::new(runs(1), 1, 0);
            let a = room.wait(&repo(), "/w/a", None);
            let (_, b) = comes(&mut room, "b", "/w/b");
            let part = held(&mut room, &Asker::Session(a), now);
            if given_back_first {
                room.give_back(part);
                room.let_go(a);
            } else {
                room.let_go(a);
                room.give_back(part);
            }
            assert_eq!(room.waiting().sessions, 1);
            assert_eq!(room.running().unwrap().total(), 0);
            // Its wait let go, an ask joins nothing.
            assert_eq!(refused(&mut room, &Asker::Session(a), now), Why::Full);
            assert_eq!(room.waiting().sessions, 1);
            held(&mut room, &b, now);
            assert!(room.session_waits.is_empty());
        }
    }

    /// A check waiting for room says why: a check whose wait is at the
    /// bound, then owed to a combination, then at the bound again, as a
    /// third agent's is while two agents' checks hold a bound of two, says
    /// each reason once.
    #[test]
    fn a_waiting_check_says_each_reason_once() {
        let mut told = Told::default();
        let said: Vec<&str> = [
            Why::Full,
            Why::CombinationFirst,
            Why::Full,
            Why::CombinationFirst,
        ]
        .into_iter()
        .filter_map(|why| told.first(why))
        .collect();
        assert_eq!(
            said,
            [
                "waiting: the host is full",
                "waiting: a combination's run starts first"
            ]
        );
    }

    fn at() -> String {
        "2026-12-20T09:00:00Z".into()
    }

    /// `a-drained-host-starts-no-run-and-cuts-none@f8d464d8bf22`: a drained
    /// room with nothing in it refuses a combination, an agent's check and a
    /// preview's command, records each one's wait, moves no turn and owes a
    /// part that frees to nobody.
    #[test]
    fn a_drained_room_starts_no_run_of_any_kind() {
        let now = Instant::now();
        let mut one = Room::new(runs(2), 2, 0);
        let going = go(&mut one, &queue(), now);
        let _ = one.freed(now).unwrap();
        let room = Shared::new(one);
        let told: Arc<Mutex<Vec<PathBuf>>> = Arc::default();
        let telling = told.clone();
        room.on_free(move |r| telling.lock().unwrap().push(r.to_path_buf()));
        let mut changed = room.subscribe();
        room.drain(at());
        assert!(changed.has_changed().unwrap(), "it says the room changed");
        changed.borrow_and_update();
        {
            let mut room = room.lock();
            assert_eq!(room.drained(), Some(at().as_str()));
            let other = PathBuf::from("/host/other.git");
            let (agent, preview) = (room.wait(&repo(), "", None), room.wait(&other, "", None));
            assert_eq!(refused(&mut room, &queue(), now), Why::Drained);
            assert_eq!(
                refused(&mut room, &Asker::Session(agent), now),
                Why::Drained
            );
            assert_eq!(
                refused_for(&mut room, &Asker::Session(preview), &other, now),
                Why::Drained
            );
            assert_eq!(
                room.waiting(),
                Waiting {
                    queue: 1,
                    sessions: 2
                }
            );
            assert_eq!(room.turn(), Turn::Queue);
            room.ended(going);
            assert_eq!(room.freed(now).unwrap(), None, "a freed part is owed none");
            assert_eq!(room.owed(now).unwrap(), None);
        }
        for kind in [RunKind::Queue, RunKind::Session, RunKind::Asked] {
            assert!(room.hold(kind, &repo(), "main", &EVEN).unwrap().is_none());
        }
        assert!(told.lock().unwrap().is_empty());
    }

    /// A part held before the drain is still counted, and its run starts.
    #[test]
    fn a_part_held_before_the_drain_starts() {
        let room = Shared::new(Room::new(runs(1), 1, 0));
        let id = held(&mut room.lock(), &queue(), Instant::now());
        let holding = room.holding(id);
        room.drain(at());
        assert_eq!(room.lock().running().unwrap().total(), 1);
        holding.begin("sluice/try/main/1", Path::new("/r")).unwrap();
        holding.started();
        let room = room.lock();
        assert!(room.held.is_empty());
        assert_eq!(room.running().unwrap().total(), 1, "its run goes on");
    }

    /// An opened room says that it changed, tells the repository of each
    /// combination that waits, and starts what waited.
    #[test]
    fn an_opened_room_starts_what_waited() {
        let now = Instant::now();
        let room = Shared::new(Room::new(runs(3), 3, 0));
        let told: Arc<Mutex<Vec<PathBuf>>> = Arc::default();
        let telling = told.clone();
        room.on_free(move |r| telling.lock().unwrap().push(r.to_path_buf()));
        room.drain(at());
        let other = PathBuf::from("/host/other.git");
        let theirs = Asker::Queue(other.clone());
        let agent = {
            let mut room = room.lock();
            let agent = room.wait(&repo(), "", None);
            refused(&mut room, &queue(), now);
            refused_for(&mut room, &theirs, &other, now);
            refused(&mut room, &Asker::Session(agent), now);
            agent
        };
        let mut changed = room.subscribe();
        changed.borrow_and_update();
        room.open();
        assert!(changed.has_changed().unwrap(), "it says the room changed");
        let mut told = told.lock().unwrap().clone();
        told.sort();
        assert_eq!(told, [other.clone(), repo()]);
        let mut room = room.lock();
        assert_eq!(room.drained(), None);
        held(&mut room, &queue(), now);
        held_for(&mut room, &theirs, &other, now);
        held(&mut room, &Asker::Session(agent), now);
        assert_eq!(room.waiting(), Waiting::default());
    }

    /// A check that waited for a full host says the drain too, once.
    #[test]
    fn a_waiting_check_says_the_drain_once() {
        let mut told = Told::default();
        let said: Vec<&str> = [Why::Full, Why::Drained, Why::Full, Why::Drained]
            .into_iter()
            .filter_map(|why| told.first(why))
            .collect();
        assert_eq!(
            said,
            [
                "waiting: the host is full",
                "waiting: the host is drained; sluice undrain opens it"
            ]
        );
    }

    /// The reserve, `reserved` even shares of cores, is never a session's
    /// or a preview's: on eight cores with `max = 2` and `reserved = 1`,
    /// one agent's check runs and a second waits, and the four free cores
    /// are left for a combination.
    #[test]
    fn the_reserve_is_never_a_sessions() {
        let now = Instant::now();
        let mut room = Room::new(
            Cost {
                cores: 8,
                memory: 64 << 30,
            },
            2,
            1,
        );
        assert_eq!(room.reserve().cores, 4);
        let first = room.wait(&repo(), "", None);
        go(&mut room, &Asker::Session(first), now);
        let second = room.wait(&repo(), "", None);
        assert_eq!(refused(&mut room, &Asker::Session(second), now), Why::Full);
        held(&mut room, &queue(), now);
    }

    /// A room of eight cores with `max = 2` and `reserved = 1`: an even
    /// share of four cores, and a reserve of four.
    fn eight_cores_one_reserved() -> Room {
        Room::new(
            Cost {
                cores: 8,
                memory: 64 << 30,
            },
            2,
            1,
        )
    }

    /// deneb, 2026-12-20 06:10Z: on eight cores with `max = 2` and
    /// `reserved = 1`, a combination's run holds the four cores of the
    /// reserve. The branch's next combination waits and can't start: it
    /// last asked while another repository's run held the other four, and
    /// its round asks no more while the branch's window is full. Seven
    /// agents' checks wait. The four cores beside the reserve are owed to
    /// the waiting combination while its wait counts; once a pass ends with
    /// no ask for room, the first agent's check starts in them and the other
    /// six wait.
    #[test]
    fn a_combination_that_cannot_start_keeps_no_room_from_the_sessions() {
        let now = Instant::now();
        let mut room = eight_cores_one_reserved();
        let other = PathBuf::from("/host/other.git");
        go(&mut room, &queue(), now);
        let theirs = held_for(&mut room, &Asker::Queue(other.clone()), &other, now);
        room.started(theirs);
        room.begin_pass(&repo(), true, now);
        assert_eq!(refused(&mut room, &queue(), now), Why::Full);
        assert!(!room.end_pass(&repo()), "it asked, so its wait goes on");
        let agents: Vec<u64> = (0..7).map(|_| room.wait(&repo(), "", None)).collect();
        room.ended(theirs);
        let later = now + Duration::from_secs(1);
        assert_eq!(
            refused(&mut room, &Asker::Session(agents[0]), later),
            Why::CombinationFirst,
            "the four free cores are owed to the waiting combination while its wait counts"
        );
        room.begin_pass(&repo(), true, later);
        assert!(room.end_pass(&repo()), "a pass that asks nothing ends it");
        assert_eq!(
            room.waiting(),
            Waiting {
                queue: 0,
                sessions: 7
            }
        );
        held(&mut room, &Asker::Session(agents[0]), later);
        for agent in &agents[1..] {
            assert_eq!(
                refused(&mut room, &Asker::Session(*agent), later),
                Why::Full
            );
        }
    }

    /// While combinations keep the allocation full, the shares that free
    /// beside the reserve take turns: on eight cores with `max = 2` and
    /// `reserved = 1`, two combinations' runs hold all eight, the next
    /// combination waits, and seven agents' checks wait. The first share
    /// to free is the waiting combination's, which passes the turn, and the
    /// second is the first agent's, though the branch's next combination
    /// waits.
    #[test]
    fn beside_the_reserve_combinations_and_agents_take_turns() {
        let now = Instant::now();
        let mut room = eight_cores_one_reserved();
        let first = go(&mut room, &queue(), now);
        let second = go(&mut room, &queue(), now);
        assert_eq!(refused(&mut room, &queue(), now), Why::Full);
        let agents: Vec<u64> = (0..7).map(|_| room.wait(&repo(), "", None)).collect();
        room.ended(second);
        assert_eq!(
            refused(&mut room, &Asker::Session(agents[0]), now),
            Why::CombinationFirst
        );
        go(&mut room, &queue(), now);
        assert_eq!(
            room.turn(),
            Turn::Sessions,
            "it took room a waiting agent's check could have taken"
        );
        room.ended(first);
        assert_eq!(
            refused(&mut room, &queue(), now),
            Why::Full,
            "the next combination waits for its turn"
        );
        held(&mut room, &Asker::Session(agents[0]), now);
        assert_eq!(room.turn(), Turn::Queue);
        for agent in &agents[1..] {
            assert_eq!(refused(&mut room, &Asker::Session(*agent), now), Why::Full);
        }
    }

    /// While the combinations hold less than the reserve, the part of it
    /// they don't hold is still theirs: on eight cores with `max = 2` and
    /// `reserved = 1`, a combination's run of `#check-static`, at one core,
    /// holds one of the reserve's four. Four agents' checks of one core
    /// start beside the reserve, a fifth waits, and a combination's run of
    /// three cores starts in the three the reserve keeps, passing no turn.
    #[test]
    fn the_reserve_the_combinations_do_not_hold_is_never_a_sessions() {
        let now = Instant::now();
        let mut room = eight_cores_one_reserved();
        let one = costing(1, 0);
        let static_checks = held_at(&mut room, &queue(), &one, now);
        room.started(static_checks);
        for _ in 0..4 {
            let agent = room.wait(&repo(), "", None);
            let id = held_at(&mut room, &Asker::Session(agent), &one, now);
            room.started(id);
        }
        let fifth = room.wait(&repo(), "", None);
        assert_eq!(
            room.ask(&Asker::Session(fifth), &repo(), None, &one, now)
                .unwrap(),
            Asked::Refused(Why::Full),
            "the three free cores are the reserve's"
        );
        held_at(&mut room, &queue(), &costing(3, 0), now);
        assert_eq!(room.holds().unwrap().queue.cores, 4);
        assert_eq!(room.turn(), Turn::Queue);
    }

    /// A session's or a preview's run costing more than the allocation
    /// less the reserve counts as all of that part, leaving the reserve,
    /// and starts once no other session's or preview's run holds a core and
    /// the combinations' runs hold no more than the reserve: on eight cores
    /// with `max = 2` and `reserved = 1`, an agent's check of six cores, or
    /// of twelve, counts as four, waits while another agent's check holds a
    /// core, starts once it ends, and a combination still starts in the
    /// reserve beside it; beside a combination's run that holds the
    /// reserve it starts at once; the same through the host's registry.
    #[test]
    fn a_sessions_cost_larger_than_its_part_takes_all_of_it() {
        let eight = Cost {
            cores: 8,
            memory: 64 << 30,
        };
        for cores in [6, 12] {
            let now = Instant::now();
            let mut room = Room::new(eight, 2, 1);
            let other = room.wait(&repo(), "", None);
            let theirs = held_at(&mut room, &Asker::Session(other), &costing(1, 0), now);
            room.started(theirs);
            let agent = room.wait(&repo(), "", None);
            assert_eq!(
                room.ask(
                    &Asker::Session(agent),
                    &repo(),
                    None,
                    &costing(cores, 0),
                    now
                )
                .unwrap(),
                Asked::Refused(Why::Full),
                "{cores} cores wait while another agent's check holds a core"
            );
            room.ended(theirs);
            let id = held_at(&mut room, &Asker::Session(agent), &costing(cores, 0), now);
            assert_eq!(room.held_cost(id).unwrap().cores, 4, "{cores} cores");
            room.started(id);
            held(&mut room, &queue(), now);

            let mut room = Room::new(eight, 2, 1);
            go(&mut room, &queue(), now);
            let agent = room.wait(&repo(), "", None);
            let id = held_at(&mut room, &Asker::Session(agent), &costing(cores, 0), now);
            assert_eq!(room.held_cost(id).unwrap().cores, 4, "{cores} cores");
        }
        crate::in_kit(move |kit, _| {
            let registry = HostCount::new(kit.state().join("room-session-cut/running"));
            let mut room = Room::over(registry, eight, 2, 1);
            let agent = room.wait(&repo(), "", None);
            let id = held_at(
                &mut room,
                &Asker::Session(agent),
                &costing(12, 0),
                Instant::now(),
            );
            assert_eq!(room.held_cost(id).unwrap().cores, 4);
        })
    }

    /// A cost of `cores` and `gib` GiB, declared.
    fn costing(cores: usize, gib: u64) -> DeclaredCost {
        DeclaredCost {
            cores,
            memory: gib << 30,
            undeclared: false,
        }
    }

    /// Hold a part of `asker` declaring `declared` at `now`, its id.
    fn held_at(room: &mut Room, asker: &Asker, declared: &DeclaredCost, now: Instant) -> u64 {
        match room.ask(asker, &repo(), None, declared, now).unwrap() {
            Asked::Held(id) => id,
            Asked::Refused(why) => panic!("{asker:?} refused: {why:?}"),
        }
    }

    /// The room counts the cores and the memory its parts and runs hold,
    /// and holds a part only where its cost fits what is left of both: on
    /// twelve cores and 16 GiB, a release build of four cores and 12 GiB
    /// runs, and a second waits until the first ends, though eight cores
    /// are free. A larger allocation counts from the next ask.
    #[test]
    fn memory_fills_before_the_cores() {
        let now = Instant::now();
        let mut room = Room::new(
            Cost {
                cores: 12,
                memory: 16 << 30,
            },
            3,
            0,
        );
        let release = costing(4, 12);
        let first = held_at(&mut room, &queue(), &release, now);
        room.started(first);
        assert_eq!(
            room.holds().unwrap().total(),
            Cost {
                cores: 4,
                memory: 12 << 30
            }
        );
        let agent = room.wait(&repo(), "", None);
        assert_eq!(
            room.ask(&Asker::Session(agent), &repo(), None, &release, now)
                .unwrap(),
            Asked::Refused(Why::Full)
        );
        room.ended(first);
        held_at(&mut room, &Asker::Session(agent), &release, now);
        // The keeper gives the gate more memory: from the next ask, a second
        // release build fits beside the first.
        room.allocate(
            Cost {
                cores: 12,
                memory: 32 << 30,
            },
            3,
            0,
        );
        held_at(&mut room, &queue(), &release, now);
        assert_eq!(room.holds().unwrap().total().memory, 24 << 30);
    }

    /// Runs of a small declared cost fill the allocation by their costs:
    /// on twelve cores with `max = 3`, twelve agents' runs of
    /// `#check-static`, at one core each, go at once, and a thirteenth
    /// waits.
    #[test]
    fn twelve_static_checks_go_at_once() {
        let now = Instant::now();
        let mut room = Room::new(
            Cost {
                cores: 12,
                memory: 48 << 30,
            },
            3,
            0,
        );
        let static_checks = costing(1, 0);
        for _ in 0..12 {
            let agent = room.wait(&repo(), "", None);
            let id = held_at(&mut room, &Asker::Session(agent), &static_checks, now);
            room.started(id);
        }
        assert_eq!(room.running().unwrap().sessions, 12);
        assert_eq!(room.holds().unwrap().sessions.cores, 12);
        let thirteenth = room.wait(&repo(), "", None);
        assert_eq!(
            room.ask(
                &Asker::Session(thirteenth),
                &repo(),
                None,
                &static_checks,
                now
            )
            .unwrap(),
            Asked::Refused(Why::Full)
        );
    }

    /// No run passes the one room is owed to: on twelve cores, runs
    /// holding six are under test, `main`'s combination costing eight waits
    /// first, and an agent's check costing one waits behind it; once runs
    /// holding two more cores end, the combination's run starts before the
    /// agent's.
    #[test]
    fn a_release_build_waiting_first_is_not_passed() {
        let now = Instant::now();
        let mut room = Room::new(
            Cost {
                cores: 12,
                memory: 48 << 30,
            },
            3,
            0,
        );
        let (a, b) = (room.wait(&repo(), "", None), room.wait(&repo(), "", None));
        let four = held_at(&mut room, &Asker::Session(a), &costing(4, 0), now);
        room.started(four);
        let two = held_at(&mut room, &Asker::Session(b), &costing(2, 0), now);
        room.started(two);
        let release = costing(8, 0);
        assert_eq!(
            room.ask(&queue(), &repo(), Some("main"), &release, now)
                .unwrap(),
            Asked::Refused(Why::Full)
        );
        let agent = room.wait(&repo(), "", None);
        assert_eq!(
            room.ask(&Asker::Session(agent), &repo(), None, &costing(1, 0), now)
                .unwrap(),
            Asked::Refused(Why::CombinationFirst),
            "the six free cores are owed to the release build"
        );
        let later = now + Duration::from_secs(1);
        room.ended(two);
        assert_eq!(room.owed(later).unwrap(), Some(repo()));
        assert!(matches!(
            room.ask(&queue(), &repo(), Some("main"), &release, later)
                .unwrap(),
            Asked::Held(_)
        ));
        assert_eq!(
            room.ask(&Asker::Session(agent), &repo(), None, &costing(1, 0), later)
                .unwrap(),
            Asked::Refused(Why::Full),
            "the agent's check waits for the next room"
        );
    }

    /// A run that outlived its host process is counted at the cost its
    /// entry recorded: on twelve cores, a release build of eight is under
    /// test, the host process stops, and the next counts eight cores held,
    /// so a run costing six waits until the release build ends.
    #[test]
    fn a_release_build_that_outlived_its_host_process_holds_its_cost() {
        crate::in_kit(|kit, _| {
            let dir = kit.state().join("room-outlived");
            let run_dir = dir.join("repo/sluice/.runs/release");
            std::fs::create_dir_all(&run_dir).unwrap();
            let twelve = Cost {
                cores: 12,
                memory: 48 << 30,
            };
            let registry = || HostCount::new(dir.join("running"));
            let now = Instant::now();
            let supervisor = {
                let mut room = Room::over(registry(), twelve, 3, 0);
                let id = held_at(&mut room, &queue(), &costing(8, 0), now);
                room.begin(id, "sluice/try/main/1", &run_dir).unwrap();
                let lock = std::fs::File::create(run_dir.join("lock")).unwrap();
                lock.lock().unwrap();
                room.started(id);
                lock
                // The host process that held the room stops.
            };
            let mut room = Room::over(registry(), twelve, 3, 0);
            assert_eq!(room.holds().unwrap().total().cores, 8);
            let other = PathBuf::from("/host/other.git");
            assert_eq!(
                room.ask(
                    &Asker::Queue(other.clone()),
                    &other,
                    None,
                    &costing(6, 0),
                    now
                )
                .unwrap(),
                Asked::Refused(Why::Full)
            );
            drop(supervisor);
            assert!(matches!(
                room.ask(
                    &Asker::Queue(other.clone()),
                    &other,
                    None,
                    &costing(6, 0),
                    now
                )
                .unwrap(),
                Asked::Held(_)
            ));
        })
    }

    /// A combination's wait ends with no clock: it lasts an hour with no
    /// ask, and through a step that asks nothing, and ends with the pass
    /// that asks nothing, or with its repository's task.
    #[test]
    fn a_combinations_wait_ends_with_the_pass_that_does_not_ask() {
        let now = Instant::now();
        let mut room = Room::new(runs(1), 1, 0);
        let going = go(&mut room, &queue(), now);
        refused(&mut room, &queue(), now);
        room.ended(going);
        let agent = room.wait(&repo(), "", None);
        let later = now + Duration::from_secs(60 * 60);
        room.begin_pass(&repo(), false, later);
        assert!(!room.end_pass(&repo()), "a step ends no wait");
        assert_eq!(
            refused(&mut room, &Asker::Session(agent), later),
            Why::CombinationFirst
        );
        room.begin_pass(&repo(), true, later);
        assert_eq!(room.waiting().queue, 1, "it waits while the pass runs");
        assert!(room.end_pass(&repo()));
        assert_eq!(room.waiting().queue, 0);
        held(&mut room, &Asker::Session(agent), later);

        refused(&mut room, &queue(), later);
        assert!(room.end_task(&repo()));
        assert_eq!(room.waiting().queue, 0);
    }

    /// Each branch's wait ends by itself: a pass that asks for `main` alone
    /// ends the wait of `bolt/a`, and the wait of `main` keeps its moment.
    #[test]
    fn a_pass_ends_the_wait_of_each_branch_it_does_not_ask_for() {
        let t0 = Instant::now();
        let at = |s: u64| t0 + Duration::from_secs(s);
        let mut room = Room::new(runs(1), 1, 0);
        let going = go(&mut room, &queue(), t0);
        room.waits();
        let ask = |room: &mut Room, branch: &str, now| {
            room.ask(&queue(), &repo(), Some(branch), &EVEN, now)
                .unwrap()
        };
        for branch in ["bolt/a", "main"] {
            assert_eq!(ask(&mut room, branch, t0), Asked::Refused(Why::Full));
        }
        room.begin_pass(&repo(), true, at(80));
        assert_eq!(ask(&mut room, "main", at(80)), Asked::Refused(Why::Full));
        assert!(room.end_pass(&repo()));
        room.ended(going);
        let Asked::Held(first) = ask(&mut room, "main", at(100)) else {
            panic!("main refused");
        };
        room.started(first);
        room.ended(first);
        assert!(matches!(ask(&mut room, "bolt/a", at(110)), Asked::Held(_)));
        let waited: Vec<u64> = room.waits().iter().map(|w| w.waited.as_secs()).collect();
        assert_eq!(waited, [100, 0]);
    }

    /// Among the branches of one repository, the one that has waited longest
    /// takes the part that frees, though a pass asks for `bolt/a` first; and
    /// a branch that waits on after another's run starts keeps its moment.
    #[test]
    fn among_a_repositorys_branches_the_longest_waiting_goes_first() {
        let t0 = Instant::now();
        let at = |s: u64| t0 + Duration::from_secs(s);
        let mut room = Room::new(runs(1), 1, 0);
        let going = go(&mut room, &queue(), t0);
        let ask = |room: &mut Room, branch: &str, now| {
            room.ask(&queue(), &repo(), Some(branch), &EVEN, now)
                .unwrap()
        };
        assert_eq!(ask(&mut room, "main", at(0)), Asked::Refused(Why::Full));
        assert_eq!(ask(&mut room, "bolt/a", at(10)), Asked::Refused(Why::Full));
        room.ended(going);
        // However long the pass that asks has run.
        room.begin_pass(&repo(), true, at(20));
        let late = at(20) + PASS_KEEPS;
        assert_eq!(ask(&mut room, "bolt/a", late), Asked::Refused(Why::Full));
        let Asked::Held(main) = ask(&mut room, "main", late) else {
            panic!("main refused");
        };
        assert!(!room.end_pass(&repo()));
        room.started(main);
        // Another repository that came to wait after `bolt/a` comes after it
        // once both hold as many runs.
        let (other, _) = others();
        refused_for(&mut room, &Asker::Queue(other.clone()), &other, late);
        room.ended(main);
        assert_eq!(room.owed(late).unwrap(), Some(repo()));
        assert!(matches!(ask(&mut room, "bolt/a", late), Asked::Held(_)));
    }

    /// Of two parts that free, a repository's second branch takes none
    /// before a repository with none under test.
    #[test]
    fn a_repositorys_second_branch_comes_after_an_idle_repository() {
        let now = Instant::now();
        let later = now + Duration::from_secs(1);
        let (busy, idle) = others();
        let mut room = Room::new(runs(2), 2, 0);
        let going = [go(&mut room, &queue(), now), go(&mut room, &queue(), now)];
        let ask = |room: &mut Room, r: &PathBuf, branch: &str, now| {
            room.ask(&Asker::Queue(r.clone()), r, Some(branch), &EVEN, now)
                .unwrap()
        };
        let full = Asked::Refused(Why::Full);
        assert_eq!(ask(&mut room, &busy, "main", now), full);
        assert_eq!(ask(&mut room, &idle, "main", later), full);
        assert_eq!(ask(&mut room, &busy, "bolt/a", later), full);
        for id in going {
            room.ended(id);
        }
        let after = later + Duration::from_secs(1);
        assert_eq!(ask(&mut room, &busy, "bolt/a", after), full);
        assert!(matches!(
            ask(&mut room, &busy, "main", after),
            Asked::Held(_)
        ));
        assert_eq!(ask(&mut room, &busy, "bolt/a", after), full);
        assert!(matches!(
            ask(&mut room, &idle, "main", after),
            Asked::Held(_)
        ));
    }

    /// A pass, or a step, that has run for five minutes keeps no part: the
    /// part owed to its repository goes to the next in the line, which is
    /// told then; the repository's wait keeps its moment, so it comes first
    /// again at its next ask, and in the line once the pass ends.
    #[tokio::test(start_paused = true)]
    async fn a_pass_of_five_minutes_keeps_no_part() {
        for step in [false, true] {
            let (slow, quick) = others();
            let shared = Shared::new(Room::new(runs(1), 1, 0));
            let told: Arc<Mutex<Vec<PathBuf>>> = Arc::default();
            let telling = told.clone();
            shared.on_free(move |r| telling.lock().unwrap().push(r.to_path_buf()));
            let hold = |r: &Path| shared.hold(RunKind::Queue, r, "main", &EVEN).unwrap();
            let going = hold(&repo()).expect("room");
            let passing = match step {
                false => shared.passing(&slow),
                true => shared.stepping(&slow),
            };
            assert!(hold(&slow).is_none());
            tokio::time::advance(Duration::from_secs(1)).await;
            assert!(hold(&quick).is_none());
            drop(going);
            assert_eq!(*told.lock().unwrap(), std::slice::from_ref(&slow));
            tokio::time::advance(PASS_KEEPS - Duration::from_secs(2)).await;
            assert!(hold(&quick).is_none(), "kept while the pass runs");
            let at = shared.lock().next_let_go().expect("a pass keeps a part");
            tokio::time::sleep_until(at).await;
            shared.let_go_long_passes();
            assert_eq!(*told.lock().unwrap(), [slow.clone(), quick.clone()]);
            assert_eq!(shared.lock().next_let_go(), None, "once for each pass");
            let taken = hold(&quick).expect("the next in the line takes it");
            assert!(hold(&quick).is_none(), "its next run waits");
            drop(taken);
            assert_eq!(shared.lock().waiting().queue, 2, "its wait stands");
            let first = hold(&slow).expect("first again at its next ask");
            assert!(hold(&slow).is_none());
            drop(passing);
            drop(first);
            assert_eq!(shared.lock().waiting().queue, 2);
        }
    }

    /// The end of a pass that asks for no room tells the repository whose
    /// run the part it kept goes to, and says that the room changed, so the
    /// host process looks at whether it is idle.
    #[test]
    fn a_pass_that_asks_for_nothing_hands_its_part_on() {
        let (first, second) = others();
        let shared = Shared::new(Room::new(runs(1), 1, 0));
        let hold = |r: &Path| shared.hold(RunKind::Queue, r, "main", &EVEN).unwrap();
        let going = hold(&repo()).expect("room");
        assert!(hold(&first).is_none());
        assert!(hold(&second).is_none());
        drop(going);
        let told: Arc<Mutex<Vec<PathBuf>>> = Arc::default();
        let telling = told.clone();
        shared.on_free(move |r| telling.lock().unwrap().push(r.to_path_buf()));
        let mut changed = shared.subscribe();
        drop(shared.stepping(&first));
        assert!(told.lock().unwrap().is_empty(), "a step ends no wait");
        drop(shared.passing(&first));
        assert_eq!(*told.lock().unwrap(), std::slice::from_ref(&second));
        assert!(changed.has_changed().unwrap());
        assert!(shared.lock().busy());
        changed.borrow_and_update();
        shared.task_ended(&second);
        assert!(changed.has_changed().unwrap());
        assert!(!shared.lock().busy(), "the room is idle");
    }

    /// A part dropped unstarted frees its run at once.
    #[test]
    fn a_part_dropped_unstarted_frees_its_run_at_once() {
        let shared = Shared::new(Room::new(runs(1), 1, 0));
        let part = shared
            .hold(RunKind::Queue, &repo(), "main", &EVEN)
            .unwrap()
            .expect("room");
        assert_eq!(shared.lock().running().unwrap().queue, 1);
        assert!(shared
            .hold(RunKind::Queue, &repo(), "main", &EVEN)
            .unwrap()
            .is_none());
        drop(part);
        assert_eq!(shared.lock().running().unwrap(), Running::default());
        assert!(shared
            .hold(RunKind::Queue, &repo(), "main", &EVEN)
            .unwrap()
            .is_some());
    }

    /// telemetry's "Runs are counted by branch": a room over the host's
    /// registry holds two parts for `main` and one for `bolt/x` of one
    /// repository, each at four cores and 2 GiB, beside an entry held for
    /// no branch; each branch counts its own runs and the cores and memory
    /// they hold, and all four count against the allocation. A room that
    /// keeps its own count gives the same.
    #[test]
    fn the_host_s_running_checks_are_counted_by_branch() {
        fn by_branch(room: &mut Room) -> BTreeMap<(PathBuf, String), BranchRuns> {
            let now = Instant::now();
            for branch in [None, Some("main"), Some("main"), Some("bolt/x")] {
                match room
                    .ask(&queue(), &repo(), branch, &costing(4, 2), now)
                    .unwrap()
                {
                    Asked::Held(_) => {}
                    Asked::Refused(why) => panic!("{branch:?} refused: {why:?}"),
                }
            }
            assert_eq!(room.running().unwrap().total(), 4);
            room.running_by_branch().unwrap()
        }
        fn counted() -> BTreeMap<(PathBuf, String), BranchRuns> {
            let runs_of = |runs: usize| BranchRuns {
                runs,
                holds: Cost {
                    cores: 4 * runs,
                    memory: (2 * runs as u64) << 30,
                },
            };
            BTreeMap::from([
                ((repo(), "bolt/x".to_string()), runs_of(1)),
                ((repo(), "main".to_string()), runs_of(2)),
            ])
        }
        crate::in_kit(|kit, _| {
            let dir = kit.state().join("room-by-branch");
            let registry = HostCount::new(dir.join("running"));
            let mut room = Room::over(registry, runs(4), 4, 0);
            assert_eq!(by_branch(&mut room), counted());
        });
        assert_eq!(by_branch(&mut Room::new(runs(4), 4, 0)), counted());
    }

    /// A combination of `main` refused at 0 s and held at 20 s waited 20 s,
    /// one of another repository's `bolt/x` held at its first ask none, and a session's run that
    /// waited from 5 s and was held at 12 s, 7 s; each given once.
    #[test]
    fn a_run_s_wait_for_room_is_measured_by_branch() {
        let t0 = Instant::now();
        let at = |s: u64| t0 + Duration::from_secs(s);
        let (other, _) = others();
        let mut room = Room::new(runs(2), 2, 0);
        let (a, b) = (go(&mut room, &queue(), t0), go(&mut room, &queue(), t0));
        room.waits();
        assert_eq!(
            room.ask(&queue(), &repo(), Some("main"), &EVEN, t0)
                .unwrap(),
            Asked::Refused(Why::Full)
        );
        let agent = room.wait_at(&repo(), "", Some("work/s"), at(5));
        assert_eq!(
            room.ask(&Asker::Session(agent), &repo(), None, &EVEN, at(5))
                .unwrap(),
            Asked::Refused(Why::Full)
        );
        room.ended(a);
        let x = match room
            .ask(
                &Asker::Queue(other.clone()),
                &other,
                Some("bolt/x"),
                &EVEN,
                at(10),
            )
            .unwrap()
        {
            Asked::Held(id) => id,
            refused => panic!("bolt/x: {refused:?}"),
        };
        room.started(x);
        room.ended(b);
        assert!(matches!(
            room.ask(&Asker::Session(agent), &repo(), None, &EVEN, at(12))
                .unwrap(),
            Asked::Held(_)
        ));
        room.ended(x);
        assert!(matches!(
            room.ask(&queue(), &repo(), Some("main"), &EVEN, at(20))
                .unwrap(),
            Asked::Held(_)
        ));
        let wait = |repository: &Path, branch: &str, secs: u64| Wait {
            repository: repository.to_path_buf(),
            branch: Some(branch.into()),
            waited: Duration::from_secs(secs),
        };
        assert_eq!(
            room.waits(),
            [
                wait(&other, "bolt/x", 0),
                wait(&repo(), "work/s", 7),
                wait(&repo(), "main", 20)
            ]
        );
        assert!(room.waits().is_empty(), "each is given once");
    }

    /// Two repositories beside this one's.
    fn others() -> (PathBuf, PathBuf) {
        (
            PathBuf::from("/host/busy.git"),
            PathBuf::from("/host/idle.git"),
        )
    }

    /// A run that frees goes to the repository with a combination waiting
    /// and the fewest runs under test, whichever asks first: the busy
    /// repository holding the host's other runs, a session's among them,
    /// asks first and is refused, its wait recorded, and the idle one takes
    /// the run.
    #[test]
    fn a_freed_part_goes_to_the_repository_with_the_fewest_under_test() {
        let now = Instant::now();
        let (busy, idle) = others();
        let mut room = Room::new(runs(3), 3, 0);
        let mut ids = Vec::new();
        for _ in 0..2 {
            ids.push(held_for(&mut room, &Asker::Queue(busy.clone()), &busy, now));
        }
        let agent = room.wait(&busy, "", None);
        ids.push(held_for(&mut room, &Asker::Session(agent), &busy, now));
        for id in &ids {
            room.started(*id);
        }
        // Both wait for the full host.
        let later = now + Duration::from_secs(1);
        refused_for(&mut room, &Asker::Queue(idle.clone()), &idle, later);
        refused_for(&mut room, &Asker::Queue(busy.clone()), &busy, later);
        assert_eq!(
            room.repositories().unwrap()[&busy],
            Share {
                under_test: 3,
                waiting: 1
            }
        );
        // One of the busy repository's runs ends, and it asks first.
        room.ended(ids[0]);
        let after = later + Duration::from_secs(1);
        assert_eq!(room.owed(after).unwrap(), Some(idle.clone()));
        assert_eq!(
            refused_for(&mut room, &Asker::Queue(busy.clone()), &busy, after),
            Why::Full
        );
        held_for(&mut room, &Asker::Queue(idle.clone()), &idle, after);
        assert_eq!(room.repositories().unwrap()[&idle].under_test, 1);
    }

    /// Three repositories share the host's bound of three runs. Four
    /// combinations, two of one repository and one of each other, never
    /// have more than three under test at once: the fourth waits at the
    /// bound, takes the first run that frees, and so each of the four
    /// is tested.
    #[test]
    fn three_repositories_share_the_hosts_bound_and_each_combination_is_tested() {
        let now = Instant::now();
        let [a, b, c] = ["/host/a.git", "/host/b.git", "/host/c.git"].map(PathBuf::from);
        let mut room = Room::new(runs(3), 3, 0);
        let mut tested = Vec::new();
        for r in [&a, &b, &c] {
            let id = held_for(&mut room, &Asker::Queue(r.clone()), r, now);
            room.started(id);
            tested.push((r.clone(), id));
        }
        let later = now + Duration::from_secs(1);
        assert_eq!(
            refused_for(&mut room, &Asker::Queue(a.clone()), &a, later),
            Why::Full
        );
        let under_test = |room: &Room| -> usize {
            room.repositories()
                .unwrap()
                .values()
                .map(|s| s.under_test)
                .sum()
        };
        assert_eq!(under_test(&room), 3);
        // b's run ends: the run it frees is owed to a's waiting fourth.
        room.ended(tested[1].1);
        let after = later + Duration::from_secs(1);
        assert_eq!(room.owed(after).unwrap(), Some(a.clone()));
        let fourth = held_for(&mut room, &Asker::Queue(a.clone()), &a, after);
        room.started(fourth);
        tested.push((a.clone(), fourth));
        assert_eq!(under_test(&room), 3);
        for (_, id) in &tested {
            room.ended(*id);
        }
        assert_eq!(under_test(&room), 0);
        assert_eq!(tested.len(), 4, "each combination took a run");
        assert_eq!(room.owed(after).unwrap(), None);
    }

    /// Among repositories with as many runs under test, the one whose
    /// combination has waited longest takes the run that frees, though the
    /// other asks first.
    #[test]
    fn among_equals_the_longest_waiting_goes_first() {
        let now = Instant::now();
        let (first, second) = others();
        let mut room = Room::new(runs(1), 1, 0);
        let going = go(&mut room, &queue(), now);
        refused_for(&mut room, &Asker::Queue(first.clone()), &first, now);
        let later = now + Duration::from_secs(5);
        refused_for(&mut room, &Asker::Queue(second.clone()), &second, later);
        room.ended(going);
        let after = later + Duration::from_secs(1);
        assert_eq!(
            refused_for(&mut room, &Asker::Queue(second.clone()), &second, after),
            Why::Full,
            "the later wait asks first and is refused"
        );
        held_for(&mut room, &Asker::Queue(first.clone()), &first, after);
        // Its wait renewed, not begun again: the second goes next.
        assert_eq!(room.owed(after).unwrap(), Some(second));
    }

    /// A repository whose passes take longer than the others' keeps its
    /// place: with the bound held and as many runs under test in each, the
    /// first asks at 0 s and at 40 s, the second at 20 s, 35 s and 50 s, and
    /// a part that frees at 45 s is the first's, which has waited longest.
    #[tokio::test(start_paused = true)]
    async fn a_repository_whose_pass_is_long_keeps_its_place_in_the_line() {
        let began = Instant::now();
        let at = |s: u64| began + Duration::from_secs(s);
        let (slow, quick) = others();
        let mut room = Room::new(runs(1), 1, 0);
        let going = go(&mut room, &queue(), began);
        for (secs, repository) in [(0, &slow), (20, &quick), (35, &quick), (40, &slow)] {
            tokio::time::sleep_until(at(secs)).await;
            let asker = Asker::Queue(repository.clone());
            refused_for(&mut room, &asker, repository, Instant::now());
        }
        tokio::time::sleep_until(at(45)).await;
        room.ended(going);
        assert_eq!(room.owed(Instant::now()).unwrap(), Some(slow.clone()));
        tokio::time::sleep_until(at(50)).await;
        let asker = Asker::Queue(quick.clone());
        assert_eq!(
            refused_for(&mut room, &asker, &quick, Instant::now()),
            Why::Full
        );
        held_for(
            &mut room,
            &Asker::Queue(slow.clone()),
            &slow,
            Instant::now(),
        );
    }

    /// The share never stops a run under test: a repository holding every
    /// run keeps them, and the idle one waits for the first to end.
    #[test]
    fn nothing_under_test_is_stopped_for_the_share() {
        let now = Instant::now();
        let (busy, idle) = others();
        let mut room = Room::new(runs(2), 2, 0);
        let a = held_for(&mut room, &Asker::Queue(busy.clone()), &busy, now);
        room.started(a);
        let b = held_for(&mut room, &Asker::Queue(busy.clone()), &busy, now);
        room.started(b);
        refused_for(&mut room, &Asker::Queue(idle.clone()), &idle, now);
        assert_eq!(room.running().unwrap().queue, 2, "both runs go on");
        assert_eq!(room.repositories().unwrap()[&busy].under_test, 2);
        assert_eq!(room.repositories().unwrap()[&idle].waiting, 1);
        room.ended(a);
        held_for(&mut room, &Asker::Queue(idle.clone()), &idle, now);
    }

    // -- a-freed-part-goes-to-the-repository-with-the-fewest-runs-under-test:
    // takes that nobody waits for --

    /// What the wall clock reads as a test's room reads its first moment.
    fn noon() -> DateTime<Utc> {
        "2026-12-29T12:00:00Z".parse().unwrap()
    }

    /// The asker of a take of `main` in `repository` that nobody waits for,
    /// whose landing was `minutes` before `now`.
    fn take(repository: &Path, minutes: u64, now: Instant) -> Asker {
        let since = noon() - Duration::from_secs(60 * minutes);
        let last = GoesLast {
            base: "main".into(),
            since: since.to_rfc3339(),
        };
        take_asker(repository, &last, noon(), now).unwrap()
    }

    /// An ask of `asker` at `now` for a run of `branch` of `repository`: its
    /// part, `None` where it is refused.
    fn asks(
        room: &mut Room,
        asker: &Asker,
        (repository, branch): (&Path, &str),
        now: Instant,
    ) -> Option<u64> {
        match room
            .ask(asker, repository, Some(branch), &EVEN, now)
            .unwrap()
        {
            Asked::Held(id) => Some(id),
            Asked::Refused(_) => None,
        }
    }

    /// Takes into two older branches wait, and then `main` of another
    /// repository, with more runs under test: the part that frees is `main`'s,
    /// and the next one the take's that waited longest.
    #[test]
    fn a_take_nobody_waits_for_goes_last() {
        let now = Instant::now();
        let at = |secs| now + Duration::from_secs(secs);
        let (cloud, other) = others();
        let main = Asker::Queue(other.clone());
        let mut room = Room::new(runs(2), 2, 0);
        let going = [(); 2].map(|()| {
            let id = held_for(&mut room, &main, &other, now);
            room.started(id);
            id
        });
        let last = take(&cloud, 1, now);
        assert_eq!(asks(&mut room, &last, (&cloud, "bolt/a"), at(1)), None);
        assert_eq!(asks(&mut room, &last, (&cloud, "bolt/b"), at(2)), None);
        assert_eq!(asks(&mut room, &main, (&other, "main"), at(3)), None);
        room.ended(going[0]);
        assert_eq!(room.owed(at(4)).unwrap(), Some(other.clone()));
        assert_eq!(asks(&mut room, &last, (&cloud, "bolt/a"), at(4)), None);
        assert_eq!(asks(&mut room, &last, (&cloud, "bolt/b"), at(4)), None);
        assert!(asks(&mut room, &main, (&other, "main"), at(4)).is_some());
        room.ended(going[1]);
        assert_eq!(room.owed(at(5)).unwrap(), Some(cloud.clone()));
        assert_eq!(asks(&mut room, &last, (&cloud, "bolt/b"), at(5)), None);
        assert!(asks(&mut room, &last, (&cloud, "bolt/a"), at(5)).is_some());
    }

    /// A take waits first, then an agent's check, and the part that frees is
    /// the check's.
    #[test]
    fn a_waiting_check_starts_before_a_take_that_goes_last() {
        let now = Instant::now();
        let mut room = Room::new(runs(1), 1, 0);
        let going = go(&mut room, &queue(), now);
        let last = take(&repo(), 1, now);
        assert_eq!(asks(&mut room, &last, (&repo(), "bolt/x"), now), None);
        let agent = Asker::Session(room.wait(&repo(), "", None));
        assert_eq!(refused(&mut room, &agent, now), Why::Full);
        room.ended(going);
        assert_eq!(room.owed(now).unwrap(), None, "the take is not next");
        assert_eq!(asks(&mut room, &last, (&repo(), "bolt/x"), now), None);
        let check = go(&mut room, &agent, now);
        room.ended(check);
        assert_eq!(room.owed(now).unwrap(), Some(repo()));
        assert!(asks(&mut room, &last, (&repo(), "bolt/x"), now).is_some());
    }

    /// Two parts are free and two branches of one repository wait: each has
    /// its part before a take of another repository that asks first.
    #[test]
    fn a_take_leaves_room_for_each_branch_that_waits() {
        let now = Instant::now();
        let (cloud, other) = others();
        let ordinary = Asker::Queue(cloud.clone());
        let mut room = Room::new(runs(2), 2, 0);
        let going = [go(&mut room, &queue(), now), go(&mut room, &queue(), now)];
        for branch in ["bolt/a", "bolt/b"] {
            assert_eq!(asks(&mut room, &ordinary, (&cloud, branch), now), None);
        }
        for id in going {
            room.ended(id);
        }
        let last = take(&other, 1, now);
        assert_eq!(asks(&mut room, &last, (&other, "bolt/x"), now), None);
        for branch in ["bolt/a", "bolt/b"] {
            assert!(asks(&mut room, &ordinary, (&cloud, branch), now).is_some());
        }
        assert_eq!(asks(&mut room, &last, (&other, "bolt/x"), now), None);
    }

    /// Agents' checks hold all but the reserve and more of them wait: a take
    /// starts in the reserve, and the next room the agents may take is theirs.
    #[test]
    fn a_take_that_goes_last_starts_in_the_reserve() {
        let now = Instant::now();
        let mut room = Room::new(runs(2), 2, 1);
        let first = Asker::Session(room.wait(&repo(), "/w/a", None));
        let going = go(&mut room, &first, now);
        let next = Asker::Session(room.wait(&repo(), "/w/b", None));
        assert_eq!(refused(&mut room, &next, now), Why::Full);
        let turn = room.turn();
        let last = take(&repo(), 1, now);
        assert!(asks(&mut room, &last, (&repo(), "bolt/x"), now).is_some());
        assert_eq!(room.turn(), turn);
        assert_eq!(refused(&mut room, &next, now), Why::Full);
        room.ended(going);
        held(&mut room, &next, now);
    }

    /// Nothing else waits and the host has room: the take starts at once.
    #[test]
    fn a_take_starts_at_once_with_room_to_spare() {
        let now = Instant::now();
        let mut room = Room::new(runs(2), 2, 0);
        go(&mut room, &queue(), now);
        let last = take(&repo(), 1, now);
        assert!(asks(&mut room, &last, (&repo(), "bolt/x"), now).is_some());
        assert_eq!(room.waits().pop().unwrap().waited, Duration::ZERO);
    }

    /// Work joins the branch of a take that waits: its next ask is for its
    /// ordinary turn, which it has from the moment at which it first waited.
    #[test]
    fn a_take_keeps_its_moment_as_it_gets_its_turn() {
        let now = Instant::now();
        let at = |secs| now + Duration::from_secs(secs);
        let (cloud, other) = others();
        let (ours, theirs) = (Asker::Queue(cloud.clone()), Asker::Queue(other.clone()));
        let mut room = Room::new(runs(1), 1, 0);
        let going = go(&mut room, &queue(), now);
        let last = take(&cloud, 1, now);
        assert_eq!(asks(&mut room, &last, (&cloud, "bolt/x"), now), None);
        assert_eq!(asks(&mut room, &theirs, (&other, "main"), at(10)), None);
        let order = |room: &Room| -> Vec<(PathBuf, WaitsFor)> {
            let order = room.combinations(at(20)).unwrap().into_iter();
            order.map(|c| (c.repository, c.why)).collect()
        };
        let (turn, goes_last) = (WaitsFor::Turn, WaitsFor::GoesLast);
        assert_eq!(
            order(&room),
            [(other.clone(), turn), (cloud.clone(), goes_last)]
        );
        assert_eq!(asks(&mut room, &ours, (&cloud, "bolt/x"), at(20)), None);
        assert_eq!(order(&room), [(cloud.clone(), turn), (other.clone(), turn)]);
        room.ended(going);
        assert_eq!(asks(&mut room, &theirs, (&other, "main"), at(30)), None);
        assert!(asks(&mut room, &ours, (&cloud, "bolt/x"), at(30)).is_some());
        assert_eq!(
            room.waits().pop().unwrap().waited,
            Duration::from_secs(30),
            "timed from its first ask"
        );
    }

    /// Takes of two repositories wait: the part goes to the one with the
    /// fewest runs under test, though the other's waited longer.
    #[test]
    fn among_takes_that_go_last_the_fewest_under_test_goes_first() {
        let now = Instant::now();
        let later = now + Duration::from_secs(1);
        let (cloud, other) = others();
        let mut room = Room::new(runs(2), 2, 0);
        let going = go(&mut room, &queue(), now);
        let theirs = held_for(&mut room, &Asker::Queue(cloud.clone()), &cloud, now);
        room.started(theirs);
        let (busy, idle) = (take(&cloud, 1, now), take(&other, 1, now));
        assert_eq!(asks(&mut room, &busy, (&cloud, "bolt/x"), now), None);
        assert_eq!(asks(&mut room, &idle, (&other, "bolt/x"), later), None);
        room.ended(going);
        assert_eq!(room.owed(later).unwrap(), Some(other.clone()));
        assert_eq!(asks(&mut room, &busy, (&cloud, "bolt/x"), later), None);
        assert!(asks(&mut room, &idle, (&other, "bolt/x"), later).is_some());
    }

    /// The names of the runs that start in `parts` parts of a bound of one,
    /// one after the other, `takes` waiting past their hour, by their branch
    /// and the minutes since their landing, and a combination and an agent's
    /// check waiting all the time where they are named: at each end every
    /// run that waits asks, the takes first.
    fn parts_go_to(takes: &[(&'static str, u64)], checks: bool, parts: usize) -> Vec<&'static str> {
        let now = Instant::now();
        let (cloud, other) = others();
        let main = Asker::Queue(other.clone());
        let mut room = Room::new(runs(1), 1, 0);
        let mut going = go(&mut room, &queue(), now);
        let mut takes: Vec<(&'static str, Asker)> = takes
            .iter()
            .map(|(branch, minutes)| (*branch, take(&cloud, *minutes, now)))
            .collect();
        for (branch, asker) in &takes {
            assert_eq!(asks(&mut room, asker, (&cloud, *branch), now), None);
        }
        assert_eq!(asks(&mut room, &main, (&other, "main"), now), None);
        let mut agent = checks.then(|| Asker::Session(room.wait(&repo(), "", None)));
        let mut order = Vec::new();
        for _ in 0..parts {
            room.ended(going);
            let mut started = Vec::new();
            for (branch, asker) in &takes {
                let asked = asks(&mut room, asker, (&cloud, *branch), now);
                started.extend(asked.map(|id| (*branch, id)));
            }
            if let Some(waiting) = &agent {
                let asked = asks(&mut room, waiting, (&repo(), "main"), now);
                started.extend(asked.map(|id| ("check", id)));
            }
            let asked = asks(&mut room, &main, (&other, "main"), now);
            started.extend(asked.map(|id| ("main", id)));
            assert_eq!(started.len(), 1, "one part, after {order:?}: {started:?}");
            let (name, id) = started[0];
            room.started(id);
            going = id;
            order.push(name);
            // The next combination and the next check come to wait at once.
            takes.retain(|(branch, _)| *branch != name);
            if name == "main" {
                assert_eq!(asks(&mut room, &main, (&other, "main"), now), None);
            }
            if name == "check" {
                agent = Some(Asker::Session(room.wait(&repo(), "", None)));
            }
        }
        order
    }

    /// A take has waited for over an hour while combinations and agents'
    /// checks wait all the time: the second part is its own, and the turn goes
    /// on between the two others.
    #[test]
    fn a_take_past_its_hour_gets_each_second_part() {
        assert_eq!(
            parts_go_to(&[("bolt/x", 61)], true, 4),
            ["main", "bolt/x", "check", "main"]
        );
        // Before its hour it has none of them.
        assert_eq!(
            parts_go_to(&[("bolt/x", 59)], true, 4),
            ["main", "check", "main", "check"]
        );
    }

    /// Two takes past their hour: the one that waited longer has the second
    /// part, another run the next one, and the other take the one after.
    #[test]
    fn of_two_takes_past_their_hour_the_longest_waiting_goes_first() {
        assert_eq!(
            parts_go_to(&[("bolt/a", 61), ("bolt/b", 90)], false, 4),
            ["main", "bolt/b", "main", "bolt/a"]
        );
    }

    /// A take past its hour starts in the part that is its own, whoever has
    /// the turn, and the turn stays theirs.
    #[test]
    fn a_take_past_its_hour_moves_no_turn() {
        for turn in [Turn::Queue, Turn::Sessions] {
            let now = Instant::now();
            let (_, other) = others();
            let mut room = Room::new(runs(1), 1, 0);
            let going = go(&mut room, &queue(), now);
            let last = take(&repo(), 61, now);
            assert_eq!(asks(&mut room, &last, (&repo(), "bolt/x"), now), None);
            let main = Asker::Queue(other.clone());
            assert_eq!(asks(&mut room, &main, (&other, "main"), now), None);
            let agent = Asker::Session(room.wait(&repo(), "", None));
            assert_eq!(refused(&mut room, &agent, now), Why::Full);
            (room.turn, room.second) = (turn, true);
            room.ended(going);
            assert_eq!(room.owed(now).unwrap(), Some(repo()));
            assert_eq!(asks(&mut room, &main, (&other, "main"), now), None);
            assert_eq!(refused(&mut room, &agent, now), Why::CombinationFirst);
            assert!(asks(&mut room, &last, (&repo(), "bolt/x"), now).is_some());
            assert_eq!(room.turn(), turn);
            assert!(!room.second, "the next part is another run's");
        }
    }

    /// The hour that a take's landing begins is judged on the room's clock:
    /// one of an hour and a minute ago is over, and one of fifty minutes ago
    /// is over ten minutes later.
    #[test]
    fn the_hour_is_judged_on_the_rooms_clock() {
        let shared = Shared::new(Room::new(runs(1), 1, 0));
        let going = shared.hold(RunKind::Queue, &repo(), "main", &EVEN).unwrap();
        assert!(going.is_some());
        for (branch, minutes) in [("bolt/a", 61), ("bolt/b", 50)] {
            let since = Utc::now() - Duration::from_secs(60 * minutes);
            let last = GoesLast {
                base: "main".into(),
                since: since.to_rfc3339_opts(SecondsFormat::Secs, true),
            };
            let part = shared.hold_take(&repo(), branch, &last, &EVEN).unwrap();
            assert!(part.is_none(), "{branch} found room");
        }
        let why = |after: u64| -> Vec<(String, WaitsFor)> {
            let at = Instant::now() + Duration::from_secs(60 * after);
            let waiting = shared.lock().combinations(at).unwrap().into_iter();
            waiting.map(|c| (c.branch.unwrap(), c.why)).collect()
        };
        let (a, b) = ("bolt/a".to_string(), "bolt/b".to_string());
        assert_eq!(
            why(0),
            [
                (a.clone(), WaitsFor::SecondPart),
                (b.clone(), WaitsFor::GoesLast)
            ]
        );
        assert_eq!(
            why(11),
            [(a, WaitsFor::SecondPart), (b, WaitsFor::SecondPart)]
        );
    }

    /// A session's wait that ends, by its run's start or by its command's end,
    /// tells the repository of a take that can start then, and nobody where
    /// none can.
    #[test]
    fn a_sessions_wait_that_ends_wakes_a_waiting_take() {
        let waiting = |shared: &Shared, cores: usize| {
            let now = Instant::now();
            let id = shared.lock().wait(&repo(), "", None);
            let last = take(&others().0, 1, now);
            let (asker, declared) = (last, costing(cores, 0));
            let mut room = shared.lock();
            let asked = room.ask(&asker, &others().0, Some("bolt/x"), &declared, now);
            assert_eq!(asked.unwrap(), Asked::Refused(Why::Full));
            id
        };
        let listening = |bound: usize| {
            let shared = Shared::new(Room::new(runs(bound), bound, 0));
            let told = Arc::new(Mutex::new(Vec::new()));
            let tells = told.clone();
            shared.on_free(move |r| tells.lock().unwrap().push(r.to_path_buf()));
            (shared, told)
        };

        // Its command ended, and the room it was owed is the take's.
        let (shared, told) = listening(1);
        let id = waiting(&shared, 4);
        shared.let_go(id);
        assert_eq!(*told.lock().unwrap(), [others().0]);

        // Its run started in less than it was owed.
        let (shared, told) = listening(1);
        let id = waiting(&shared, 2);
        let asker = Asker::Session(id);
        let now = Instant::now();
        let asked = shared
            .lock()
            .ask(&asker, &repo(), None, &costing(2, 0), now);
        assert!(matches!(asked.unwrap(), Asked::Held(_)));
        shared.a_sessions_wait_ended();
        assert_eq!(*told.lock().unwrap(), [others().0]);

        // The host is full, so no take can start.
        let (shared, told) = listening(1);
        let going = shared.hold(RunKind::Queue, &repo(), "main", &EVEN).unwrap();
        assert!(going.is_some());
        let id = waiting(&shared, 4);
        shared.let_go(id);
        assert!(told.lock().unwrap().is_empty());
    }

    /// A run of the recorded day: when it was ready and how long it took, in
    /// seconds, and whether it held only takes that nobody waited for.
    #[derive(Deserialize)]
    struct Recorded {
        repository: PathBuf,
        branch: String,
        ready: u64,
        took: u64,
        take: bool,
    }

    /// How long each run of `day` waits with `bound` runs at once, its takes
    /// asked for last where `last`, and as any combination otherwise: in the
    /// day's order. A clock that this moves stands for the day's.
    fn replayed(day: &[Recorded], bound: usize, last: bool) -> Vec<u64> {
        let start = Instant::now();
        let mut room = Room::new(runs(bound), bound, 0);
        let mut waited: Vec<Option<u64>> = vec![None; day.len()];
        let mut coming: Vec<usize> = (0..day.len()).collect();
        coming.sort_by_key(|i| day[*i].ready);
        let mut coming = coming.into_iter().peekable();
        let mut waiting: Vec<usize> = Vec::new();
        // The runs going, by when each ends, with its part.
        let mut going: Vec<(u64, u64)> = Vec::new();
        let mut a_take_went = false;
        loop {
            let ends = going.iter().map(|(end, _)| *end).min();
            let comes = coming.peek().map(|i| day[*i].ready);
            let Some(at) = ends.into_iter().chain(comes).min() else {
                break;
            };
            let now = start + Duration::from_secs(at);
            // What comes at the moment a part frees waits before it does.
            if comes == Some(at) {
                while let Some(i) = coming.next_if(|i| day[*i].ready <= at) {
                    waiting.push(i);
                }
            } else {
                going.retain(|(end, id)| {
                    if *end <= at {
                        room.ended(*id);
                    }
                    *end > at
                });
            }
            // Every branch asks for its first run, until none finds room.
            let mut found = true;
            while found {
                found = false;
                let mut asked = BTreeSet::new();
                for i in waiting.clone() {
                    let run = &day[i];
                    if !asked.insert((&run.repository, &run.branch)) {
                        continue;
                    }
                    let since = Duration::from_secs(run.ready);
                    let asker = match last && run.take {
                        true => Asker::Take {
                            repository: run.repository.clone(),
                            base: "main".into(),
                            since: noon() + since,
                            due: start + since + TAKE_GOES_LAST_FOR,
                        },
                        false => Asker::Queue(run.repository.clone()),
                    };
                    let of = (run.repository.as_path(), run.branch.as_str());
                    let Some(id) = asks(&mut room, &asker, of, now) else {
                        continue;
                    };
                    room.started(id);
                    going.push((at + run.took, id));
                    waited[i] = Some(at - run.ready);
                    waiting.retain(|w| *w != i);
                    let hour = TAKE_GOES_LAST_FOR.as_secs();
                    let past = last && run.take && at - run.ready >= hour;
                    assert!(
                        !(past && a_take_went && waiting.iter().any(|w| !day[*w].take)),
                        "two parts in a row went to takes at {at}"
                    );
                    a_take_went = past;
                    found = true;
                }
            }
        }
        let started = waited.into_iter().enumerate();
        started
            .map(|(i, w)| w.unwrap_or_else(|| panic!("run {i} never started")))
            .collect()
    }

    /// The recorded day, 2026-12-26: 221 runs of six repositories on one
    /// host, replayed with takes as ordinary combinations and with takes last.
    /// It prints the waits of each, and `main`'s are no longer with takes last.
    #[test]
    fn a_recorded_day_waits_less_for_main_with_takes_last() {
        let day: Vec<Recorded> = include_str!("room/day.jsonl")
            .lines()
            .map(|l| serde_json::from_str(l).unwrap())
            .collect();
        assert_eq!(day.len(), 221);
        for bound in [1, 2] {
            let mut of_main = Vec::new();
            for last in [false, true] {
                let waited = replayed(&day, bound, last);
                let order = if last { "takes last" } else { "takes in turn" };
                println!("{bound} at once, {order}, in seconds:");
                let kinds: [(&str, fn(&Recorded) -> bool); 3] = [
                    ("main", |r| r.branch == "main"),
                    ("other submissions", |r| r.branch != "main" && !r.take),
                    ("takes", |r| r.take),
                ];
                for (name, of) in kinds {
                    let runs = day.iter().zip(&waited).filter(|(r, _)| of(r));
                    let mut waits: Vec<u64> = runs.map(|(_, w)| *w).collect();
                    waits.sort_unstable();
                    let count = waits.len();
                    let sum: u64 = waits.iter().sum();
                    let longest = waits[count - 1];
                    println!(
                        "  {name}: {count} runs, mean {}, median {}, nine of ten within {}, \
                         longest {longest}, over a minute {}",
                        sum / count as u64,
                        waits[count / 2],
                        waits[(count * 9).div_ceil(10) - 1],
                        waits.iter().filter(|w| **w > 60).count()
                    );
                    if name == "main" {
                        of_main.push((sum, longest));
                    }
                }
            }
            let [(sum, longest), (sum_last, longest_last)] = of_main[..] else {
                panic!("two orders");
            };
            assert!(sum_last <= sum, "{bound} at once: main's mean is longer");
            assert!(longest_last <= longest, "{bound} at once: main's longest");
        }
    }
}
