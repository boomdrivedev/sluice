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
//! (`a-candidates-run-starts-first-and-takes-turns-with-sessions-runs@4a62f61f7359`).
//! A combination that can't start, its round asking no more, is owed
//! nothing once a pass of its repository ends without its ask, so it keeps
//! no contested room from the sessions.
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
//!   (`a-freed-part-goes-to-the-repository-with-the-fewest-runs-under-test@71463377c673`).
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
//!   (`a-candidates-run-starts-first-and-takes-turns-with-sessions-runs@4a62f61f7359`).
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

use anyhow::Result;
use serde::{Deserialize, Serialize};
use sluice_core::costs::{self, Cost, DeclaredCost};
use sluice_seams::{Part, RunKind, Running};

use crate::host_count::{self, Admission, HostCount};
pub use crate::host_count::{BranchRuns, Holds};
use crate::runs::supervised;

/// How long a pass, or a step, of a repository keeps the room owed to it: one
/// that has run longer keeps none, and its waits keep their moments.
pub const PASS_KEEPS: Duration = Duration::from_secs(5 * 60);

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
    Session(u64),
    /// A check asked for at a landed revision, whose round asks again and
    /// waits for nothing.
    Asked,
}

impl Asker {
    fn kind(&self) -> RunKind {
        match self {
            Asker::Queue(_) => RunKind::Queue,
            Asker::Session(_) => RunKind::Session,
            Asker::Asked => RunKind::Asked,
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

/// A combination's wait for room, for one branch of a repository.
#[derive(Clone, Copy, Debug)]
struct QueueWait {
    /// When it began: its first ask refused since it last held a part.
    since: Instant,
    /// The cost of its last ask, which it is owed before any run behind it.
    cost: Cost,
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

    /// The repositories with a combination waiting that room is kept for at
    /// `now`, in the order the share puts them in: the one with the fewest
    /// runs under test first, and among equals the one that has waited
    /// longest. Each comes with its runs under test, and the moment and the
    /// cost of its branch that has waited longest. One whose pass has run
    /// for [`PASS_KEEPS`] is passed by.
    fn line(&self, now: Instant) -> Result<Vec<(usize, Instant, PathBuf, Cost)>> {
        let under = self.under_test()?;
        let mut first: BTreeMap<&PathBuf, &QueueWait> = BTreeMap::new();
        for ((r, _), w) in &self.queue_waits {
            if self
                .passes
                .get(r)
                .is_some_and(|p| now >= p.began + PASS_KEEPS)
            {
                continue;
            }
            let longest = first.entry(r).or_insert(w);
            if w.since < longest.since {
                *longest = w;
            }
        }
        let mut line: Vec<_> = first
            .into_iter()
            .map(|(r, w)| {
                (
                    under.get(r).copied().unwrap_or(0),
                    w.since,
                    r.clone(),
                    w.cost,
                )
            })
            .collect();
        line.sort_by(|a, b| (a.0, a.1, &a.2).cmp(&(b.0, b.1, &b.2)));
        Ok(line)
    }

    /// The costs of the combinations that come before `repository`'s of
    /// `branch` for the next room at `now`: those of its own branches that
    /// have waited longer, however long its pass has run, and those of the
    /// repositories that would have fewer runs under test once these start,
    /// and among equals have waited longer. One that asks with no wait
    /// recorded waits from its ask.
    fn ahead_of(
        &self,
        repository: &Path,
        branch: &Option<String>,
        now: Instant,
    ) -> Result<Vec<Cost>> {
        let waits = self
            .queue_waits
            .get(&(repository.to_path_buf(), branch.clone()));
        let since = waits.map_or(now, |w| w.since);
        let mut ahead: Vec<Cost> = self
            .queue_waits
            .iter()
            .filter(|((r, b), _)| r == repository && b != branch)
            .filter(|((_, b), w)| (w.since, false, b) < (since, waits.is_none(), branch))
            .map(|(_, w)| w.cost)
            .collect();
        let under = self.under_test()?.get(repository).copied().unwrap_or(0) + ahead.len();
        ahead.extend(
            self.line(now)?
                .into_iter()
                .filter(|(n, s, r, _)| {
                    r != repository && (*n, *s, r.as_path()) < (under, since, repository)
                })
                .map(|(.., cost)| cost),
        );
        Ok(ahead)
    }

    /// The repository whose combination the next free room is owed to at
    /// `now`, where one waits: the one the share puts first. None while the
    /// host is drained.
    pub fn owed(&self, now: Instant) -> Result<Option<PathBuf>> {
        if self.drained.is_some() {
            return Ok(None);
        }
        Ok(self.line(now)?.into_iter().next().map(|(_, _, r, _)| r))
    }

    /// The repository [`Room::owed`] names, where the room free now holds
    /// its run.
    fn startable(&self, now: Instant) -> Result<Option<PathBuf>> {
        if self.drained.is_some() {
            return Ok(None);
        }
        let free = self.allocation.less(&self.holds()?.total());
        Ok(self
            .line(now)?
            .into_iter()
            .next()
            .filter(|(.., cost)| cost.fits(&free))
            .map(|(_, _, r, _)| r))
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

    /// What the combinations waiting are owed of `free` at `now`.
    fn owed_to_combinations(&self, free: Cost, now: Instant) -> Result<Cost> {
        Ok(Room::owed_of(
            free,
            self.line(now)?.into_iter().map(|(.., cost)| cost),
        ))
    }

    /// What the sessions and previews waiting are owed of `free`: of the
    /// room beyond `kept`, what the reserve keeps, each in the line's
    /// order.
    fn owed_to_sessions(&self, free: Cost, kept: Cost) -> Cost {
        Room::owed_of(free.less(&kept), self.session_waits.iter().map(|w| w.cost))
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
            Asker::Queue(_) | Asker::Asked => None,
        });
        let kind = asker.kind();
        let cost = self.cost_of(kind, declared);
        if let Asker::Queue(repo) = asker {
            if let Some(pass) = self.passes.get_mut(repo) {
                pass.asked.insert(branch.clone());
            }
        }
        if self.drained.is_some() {
            match asker {
                Asker::Queue(repo) => self.queue_wait(repo, &branch, cost, now),
                Asker::Session(id) => self.session_wait(*id, cost),
                Asker::Asked => {}
            }
            return Ok(Asked::Refused(Why::Drained));
        }
        let holds = self.holds()?;
        let free = self.allocation.less(&holds.total());
        let kept = self.kept(&holds);
        // Whose the next contested run is, once the part is held.
        let mut turn = self.turn;
        let refused = match asker {
            Asker::Queue(repo) => {
                let sessions = match self.turn {
                    Turn::Sessions => self.owed_to_sessions(free, kept),
                    Turn::Queue => Cost::default(),
                };
                let left = free.less(&sessions);
                let ahead = Room::owed_of(left, self.ahead_of(repo, &branch, now)?);
                if cost.fits(&left.less(&ahead)) {
                    // Room a waiting session could have taken: the next
                    // contested room is the sessions'.
                    if !self.session_waits.is_empty()
                        && Room::sessions_room(free, kept, ahead.plus(&cost))
                            != Room::sessions_room(free, kept, ahead)
                    {
                        turn = Turn::Sessions;
                    }
                    None
                } else {
                    self.queue_wait(repo, &branch, cost, now);
                    Some(Why::Full)
                }
            }
            Asker::Session(id) => {
                self.session_wait(*id, cost);
                let first = self.session_waits.first().map(|w| w.id) == Some(*id);
                let owed = match self.turn {
                    Turn::Queue => self.owed_to_combinations(free, now)?,
                    Turn::Sessions => Cost::default(),
                };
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
                let combinations = self.owed_to_combinations(free, now)?;
                let sessions = self.owed_to_sessions(free, kept);
                let left = Room::sessions_room(free, kept, combinations).less(&sessions);
                (!cost.fits(&left)).then_some(Why::Full)
            }
        };
        if let Some(why) = refused {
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
                        if let Asker::Queue(repo) = asker {
                            self.queue_wait(repo, &branch, cost, now);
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
            Asker::Queue(_) | Asker::Asked => None,
        };
        // The run's wait for room, from the ask first refused to this hold,
        // zero where none was.
        let since = match asker {
            Asker::Queue(repo) => self
                .queue_waits
                .remove(&(repo.clone(), branch.clone()))
                .map(|w| w.since),
            Asker::Session(_) => wait.as_ref().map(|w| w.since),
            Asker::Asked => None,
        };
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
    /// waits, owed `cost`, the cost of its last ask.
    fn queue_wait(&mut self, repository: &Path, branch: &Option<String>, cost: Cost, now: Instant) {
        self.queue_waits
            .entry((repository.to_path_buf(), branch.clone()))
            .and_modify(|w| w.cost = cost)
            .or_insert(QueueWait { since: now, cost });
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
            room.line(Instant::now()).unwrap_or_default()
        };
        self.changed();
        for (_, _, repository, _) in waiting {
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
        if let Some(repository) = next {
            self.tell(&repository);
        }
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

    /// `a-freed-part-goes-to-the-repository-with-the-fewest-runs-under-test@71463377c673`:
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
}
