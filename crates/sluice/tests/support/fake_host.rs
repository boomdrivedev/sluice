//! The host over the fakes, and its host process in the test's own process,
//! with the fakes' check seam held of its room.

mod roomed;

use std::cell::{Cell, RefCell};
use std::path::PathBuf;

use sluice::Locked as _;

/// The version of sluice a fakes' host is unless its test names another.
pub const FAKES_VERSION: sluice::version::Version = sluice::version::Version::new(9, 8, 7);

thread_local! {
    /// The version of sluice this thread's fakes' host is, as its package
    /// would name it: [`FAKES_VERSION`] unless the test sets another, or
    /// none for a sluice whose package names no version.
    pub static VERSION: Cell<Option<&'static sluice::version::Version>> =
        const { Cell::new(Some(&FAKES_VERSION)) };
}

/// The version of sluice the fakes' host is on this thread.
pub fn version() -> Option<&'static sluice::version::Version> {
    VERSION.with(Cell::get)
}

/// The host over the fakes: session runs counted by the fake check seam,
/// a reserve, no run directories, the thread's [`version`], and the host
/// process in the test's own process. It is also where each branch lives:
/// on `origin` for each branch the world keeps on a remote, so a test
/// passes it to `run` as its `Pushers`.
pub struct FakeHost {
    pub world: sluice_fakes::World,
    pub reserved: usize,
    pub process: FakeProcess,
    /// This host as its peers name it, the span an outcome stays owed
    /// among it (the host's `[deliveries] expire_after`).
    pub peer: sluice_core::Peer,
    /// The age of this host's copy of each remote, as a test sets it: what
    /// `Host::copies` gives. None until a test sets one.
    pub copies: Vec<sluice::profiles::fetches::CopyAge>,
}

impl FakeHost {
    pub fn new(world: sluice_fakes::World, reserved: usize) -> FakeHost {
        FakeHost {
            world,
            reserved,
            process: FakeProcess {
                reserved,
                ..FakeProcess::default()
            },
            peer: sluice_core::Peer::default(),
            copies: Vec::new(),
        }
    }
}

/// Each branch the world keeps on a remote is on `origin`, which this
/// host pushes to as itself; every other branch is in its own refs.
impl sluice::Pushers for FakeHost {
    fn pusher(&self, branch: &str) -> anyhow::Result<Option<sluice::Pusher>> {
        Ok(self.world.is_on_remote(branch).then(|| sluice::Pusher {
            remote: "origin".into(),
            identity: None,
        }))
    }
}

thread_local! {
    /// The chain the tests' host on this thread reaches AWS through, where
    /// a test points it at the fake of AWS, which answers each call in the
    /// test's own process (`FakeAws::point_here`, in `aws_here`).
    pub static AWS_AT: RefCell<Option<sluice::profiles::codebuild::sdk::Chain>> =
        const { RefCell::new(None) };
    /// A document the fakes' host process on this thread sends its
    /// subscribers in place of its own reading's, as a test sets it.
    pub static SENDS: RefCell<Option<serde_json::Value>> = const { RefCell::new(None) };
    /// The last document the fakes' host process on this thread sent.
    pub static SENT: RefCell<Option<serde_json::Value>> = const { RefCell::new(None) };
    /// The top of the worktree that holds each folder a test on this thread
    /// names, by the folder: any other folder is its worktree's top.
    pub static TOPS: RefCell<std::collections::BTreeMap<String, String>> =
        const { RefCell::new(std::collections::BTreeMap::new()) };
    /// How many passes the fakes' host process on this thread made: its
    /// document is read again after each, as `sluice host` reads it
    /// after each reading.
    static PASSES: Cell<u64> = const { Cell::new(0) };
    /// Whether the fakes' host process on this thread is to end at its
    /// next ask, as one killed does.
    pub static ENDS: Cell<bool> = const { Cell::new(false) };
    /// The room of the fakes' host process on this thread, which outlives
    /// each command a test runs, as sluice's host process outlives the
    /// commands that reach it. A test gives it to another thread for a
    /// command that runs beside its own.
    pub static ROOM: RefCell<Option<sluice::host_process::room::Shared>> = const { RefCell::new(None) };
}

/// The fakes' host's room on this thread, bounded as the check seam and
/// `reserved` say now.
pub fn fake_room(bound: usize, reserved: usize) -> sluice::host_process::room::Shared {
    ROOM.with(|r| {
        let room = r
            .borrow_mut()
            .get_or_insert_with(|| {
                sluice::host_process::room::Shared::new(sluice::host_process::room::Room::new(
                    roomed::runs(bound),
                    bound,
                    reserved,
                ))
            })
            .clone();
        room.lock().allocate(roomed::runs(bound), bound, reserved);
        room
    })
}

/// The document that the fakes' host process sends a subscriber of the
/// repository `h` binds: the overview that `sluice overview --json` prints,
/// as sluice's host process reads it, or its error document where the read
/// failed, naming the follower's tick of a second.
fn overview_document(h: &sluice::host_process::Here<'_, '_>) -> serde_json::Value {
    let mut out = Vec::new();
    let mut doc = match sluice::overview::run(h.s, h.host, h.clock, h.pulls, true, &mut out) {
        Ok(_) => serde_json::from_slice(&out).expect("the overview's JSON"),
        Err(e) => sluice::told::document(sluice::told::Kind::Internal, &format!("{e:#}"), &[]),
    };
    doc["tick"] = 1.into();
    doc
}

/// sluice's host process as the fakes' host answers it, in the test's own
/// process: a pass and a step run the pass or the round on the fakes'
/// seams there, through the same `host_process::pass` the host process
/// runs; a session's or a preview's room is asked of the room it keeps;
/// and it passes only when asked, so a follower asks a pass at each tick
/// and a serve holds the repository for the next ask. What it reads with
/// lasts one command.
#[derive(Default)]
pub struct FakeProcess {
    reserved: usize,
    kept: std::sync::Mutex<sluice::host_process::pass::Kept>,
    /// The policies its passes read, kept across them as the host process's
    /// task keeps them.
    policies: sluice_core::Policies,
}

impl FakeProcess {
    fn room(
        &self,
        here: &sluice::host_process::Here<'_, '_>,
    ) -> anyhow::Result<sluice::host_process::room::Shared> {
        Ok(fake_room(here.s.seams().tests.bound()?, self.reserved))
    }

    /// The fakes' seams with their parts held of the room, as the host
    /// process holds a repository's.
    fn roomed<'a>(
        &self,
        here: &sluice::host_process::Here<'a, '_>,
    ) -> anyhow::Result<roomed::Roomed<'a>> {
        Ok(roomed::Roomed {
            inner: here.s.seams().tests,
            room: self.room(here)?,
            repository: here.repository()?,
            bound: here.s.seams().tests.bound()?,
            reserved: self.reserved,
        })
    }
}

impl sluice::host_process::HostProcess for FakeProcess {
    fn asked_only(&self) -> bool {
        true
    }

    fn note(&self, _: &sluice::host_process::Here<'_, '_>) -> anyhow::Result<()> {
        Ok(())
    }

    /// It passes only when asked: a serve holds the repository, and the
    /// test's next command that asks moves it.
    fn serve(&self, _: &sluice::host_process::Here<'_, '_>) -> anyhow::Result<()> {
        Ok(())
    }

    /// The fakes' host process is the test's own process: it answers.
    fn reach(&self, _: &sluice::host_process::Here<'_, '_>) -> anyhow::Result<()> {
        Ok(())
    }

    fn step(
        &self,
        here: &sluice::host_process::Here<'_, '_>,
        branch: &str,
    ) -> anyhow::Result<serde_json::Value> {
        let roomed = self.roomed(here)?;
        let seams = sluice_core::Seams {
            tests: &roomed,
            ..here.s.seams()
        };
        let s = sluice_core::Sluice::new(seams, here.clock)
            .as_peer(here.host.peer())
            .keeping(&self.policies);
        sluice::host_process::pass::step(&s, here.pulls, here.clock, branch)
    }

    fn pass(
        &self,
        here: &sluice::host_process::Here<'_, '_>,
    ) -> anyhow::Result<sluice::host_process::pass::Report> {
        if ENDS.with(|e| e.replace(false)) {
            *self.kept.locked() = Default::default();
            anyhow::bail!("sluice's host process ended");
        }
        PASSES.with(|p| p.set(p.get() + 1));
        let roomed = self.roomed(here)?;
        let seams = sluice_core::Seams {
            tests: &roomed,
            ..here.s.seams()
        };
        let s = sluice_core::Sluice::new(seams, here.clock)
            .as_peer(here.host.peer())
            .keeping(&self.policies);
        // The fake host process has no task beside its passes, so each pass
        // releases first itself.
        let released = sluice::host_process::pass::release(&s, None, None);
        sluice::host_process::pass::pass(
            &s,
            here.host,
            here.pulls,
            here.clock,
            &mut self.kept.locked(),
            &released,
        )
    }

    /// It passes only when asked: a read is answered at once, as the
    /// fakes' records stand, which every read reads directly.
    fn read(
        &self,
        here: &sluice::host_process::Here<'_, '_>,
        _: bool,
    ) -> anyhow::Result<sluice::host_process::protocol::Reading> {
        Ok(sluice::host_process::protocol::Reading {
            current: true,
            ended: Some(
                here.clock
                    .now()
                    .to_rfc3339_opts(chrono::SecondsFormat::Secs, true),
            ),
            refused: None,
            looked: false,
            stale: Default::default(),
        })
    }

    fn hold<'a>(
        &'a self,
        here: &sluice::host_process::Here<'a, '_>,
        ask: &sluice::host_process::protocol::PartAsk,
    ) -> anyhow::Result<Box<dyn sluice::host_process::Holding + 'a>> {
        let roomed = self.roomed(here)?;
        let waiter = roomed
            .room
            .lock()
            .wait(&roomed.repository, &ask.place, Some(&ask.branch));
        Ok(Box::new(FakeHolding {
            roomed,
            waiter,
            kind: ask.kind,
            cost: ask.cost,
            said: None,
        }))
    }

    fn room(
        &self,
        here: &sluice::host_process::Here<'_, '_>,
    ) -> anyhow::Result<
        Option<(
            sluice::host_process::protocol::Named,
            sluice::host_process::protocol::RoomView,
        )>,
    > {
        let roomed = self.roomed(here)?;
        let running = sluice_seams::Tests::running(&roomed)?;
        let room = roomed.room.lock();
        let view = sluice::host_process::protocol::RoomView {
            bound: roomed.bound,
            reserve: room.reserved(),
            queue: running.queue,
            sessions: running.sessions,
            waiting: room.waiting(),
            turn: room.turn(),
            drained: room.drained().map(str::to_string),
            repositories: room.repositories()?,
            in_line: room.in_line(),
        };
        let named = sluice::host_process::protocol::Named {
            version: here
                .host
                .version()
                .map(ToString::to_string)
                .unwrap_or_default(),
            revision: sluice::REVISION.to_string(),
            build: sluice::BUILD.to_string(),
            pid: std::process::id(),
            since: "2026-11-07T00:00:00Z".into(),
            asked_only: true,
            daemon: false,
            program: None,
        };
        Ok(Some((named, view)))
    }

    fn subscribe<'a>(
        &'a self,
        here: Option<&'a sluice::host_process::Here<'a, 'a>>,
        folders: Vec<sluice::host_process::protocol::Added>,
    ) -> anyhow::Result<Box<dyn sluice::host_process::Subscription + 'a>> {
        if ENDS.with(|e| e.replace(false)) {
            anyhow::bail!("sluice's host process ended");
        }
        let here = here.ok_or_else(|| anyhow::anyhow!("the fakes' host reads in a binding"))?;
        let documents = folders
            .iter()
            .any(|f| f.kind != sluice::host_process::protocol::FollowKind::Run);
        Ok(Box::new(FakeSubscription {
            here,
            last: None,
            documents,
            read_at: None,
        }))
    }

    fn wait(
        &self,
        here: Option<&sluice::host_process::Here<'_, '_>>,
        _: &std::path::Path,
        ask: &sluice::host_process::protocol::WaitAsk,
    ) -> anyhow::Result<sluice::host_process::protocol::WaitStep> {
        use sluice::host_process::protocol::{Output, WaitStep};
        let here = here.ok_or_else(|| anyhow::anyhow!("the fakes' host reads in a binding"))?;
        let mut out = Vec::new();
        Ok(
            match sluice::wait_step(here.s, here.host, here.pulls, here.clock, ask, &mut out)? {
                sluice::WaitStepped::Ended(code) => WaitStep::Ended(Output {
                    stdout: String::from_utf8_lossy(&out).into_owned(),
                    stderr: Vec::new(),
                    code,
                    pass: None,
                }),
                sluice::WaitStepped::Follow(own, follows) => WaitStep::Follow {
                    own,
                    follows,
                    said: String::from_utf8_lossy(&out).into_owned(),
                    stderr: Vec::new(),
                },
                sluice::WaitStepped::Pull(pull) => WaitStep::Pull {
                    pull: Box::new(pull),
                    said: String::from_utf8_lossy(&out).into_owned(),
                    stderr: Vec::new(),
                },
                sluice::WaitStepped::Pulls(pulls) => WaitStep::Pulls {
                    pulls: Box::new(pulls),
                    said: String::from_utf8_lossy(&out).into_owned(),
                    stderr: Vec::new(),
                },
            },
        )
    }

    fn pass_of(
        &self,
        here: Option<&sluice::host_process::Here<'_, '_>>,
        _: &std::path::Path,
        _: &dyn sluice_core::Clock,
    ) -> anyhow::Result<sluice::host_process::pass::Report> {
        let here = here.ok_or_else(|| anyhow::anyhow!("the fakes' host reads in a binding"))?;
        sluice::host_process::HostProcess::pass(self, here)
    }
}

/// A subscription of the fakes' host process: the overview of the
/// repository that the command binds, sent where it changed in a part other
/// than its time, as `sluice host` sends it.
struct FakeSubscription<'a> {
    here: &'a sluice::host_process::Here<'a, 'a>,
    last: Option<serde_json::Value>,
    /// Whether it serves documents: `sluice run`'s takes none.
    documents: bool,
    /// The passes made when it last read the document.
    read_at: Option<u64>,
}

impl sluice::host_process::Subscription for FakeSubscription<'_> {
    fn asked_only(&self) -> bool {
        true
    }

    fn say(&mut self, _: &sluice::host_process::protocol::SubscriptionAsk) -> anyhow::Result<()> {
        Ok(())
    }

    fn next(
        &mut self,
        _: std::time::Duration,
    ) -> anyhow::Result<Option<sluice::host_process::protocol::SubscriptionLine>> {
        if ENDS.with(|e| e.replace(false)) {
            anyhow::bail!("sluice's host process ended");
        }
        if !self.documents {
            return Ok(None);
        }
        let h = self.here;
        // A repository gone: the document that says so, in the words its
        // read failed with.
        let repository = h.host.repository()?;
        if h.host.repository_gone(&repository) {
            let mut doc = overview_document(h);
            if doc.get("error").is_none() {
                let words = format!("the repository at {repository} is gone");
                doc = sluice::told::document(sluice::told::Kind::Internal, &words, &[]);
            }
            doc["gone"] = true.into();
            if self.last.as_ref() == Some(&doc) {
                return Ok(None);
            }
            self.last = Some(doc.clone());
            return Ok(Some(
                sluice::host_process::protocol::SubscriptionLine::Document(
                    sluice::host_process::subscription::Document {
                        folder: std::path::PathBuf::from("."),
                        overview: doc,
                    },
                ),
            ));
        }
        let passes = PASSES.with(Cell::get);
        let sent = SENDS.with(|s| s.borrow().clone());
        if sent.is_none() && self.read_at == Some(passes) {
            return Ok(None);
        }
        self.read_at = Some(passes);
        let doc = sent.unwrap_or_else(|| overview_document(h));
        // A document not yet made: the first reading's follows.
        if doc.is_null() {
            return Ok(None);
        }
        SENT.with(|s| *s.borrow_mut() = Some(doc.clone()));
        let mut untimed = doc.clone();
        if let Some(o) = untimed.as_object_mut() {
            o.remove("at");
        }
        if self.last.as_ref() == Some(&untimed) {
            return Ok(None);
        }
        self.last = Some(untimed);
        Ok(Some(
            sluice::host_process::protocol::SubscriptionLine::Document(
                sluice::host_process::subscription::Document {
                    folder: std::path::PathBuf::from("."),
                    overview: doc,
                },
            ),
        ))
    }
}

/// A session's or a preview's ask of the fakes' room, its wait let go
/// when it is dropped.
struct FakeHolding<'a> {
    roomed: roomed::Roomed<'a>,
    waiter: u64,
    kind: sluice_seams::RunKind,
    cost: sluice_seams::DeclaredCost,
    said: Option<sluice::host_process::room::Why>,
}

impl sluice::host_process::Holding for FakeHolding<'_> {
    fn next(
        &mut self,
        _: std::time::Duration,
    ) -> anyhow::Result<Option<sluice::host_process::Holds>> {
        use sluice::host_process::room::{Asked, Asker};
        match self
            .roomed
            .ask(&Asker::Session(self.waiter), None, &self.cost)?
        {
            Asked::Held(id) => Ok(Some(sluice::host_process::Holds::Held(
                self.roomed.part(self.kind, id),
            ))),
            Asked::Refused(why) if self.said != Some(why) => {
                self.said = Some(why);
                Ok(Some(sluice::host_process::Holds::Waiting(why)))
            }
            Asked::Refused(_) => Ok(None),
        }
    }
}

impl Drop for FakeHolding<'_> {
    fn drop(&mut self) {
        self.roomed.room.lock().let_go(self.waiter);
    }
}

impl sluice::exec::Host for FakeHost {
    fn reserved(&self) -> usize {
        self.reserved
    }

    /// The tests' host runs a command's programs as a process of its own
    /// runs them.
    fn programs(&self) -> anyhow::Result<sluice::programs::Programs> {
        sluice::programs::Programs::of_command()
    }

    /// The chain to the fake of AWS a test on this thread pointed its
    /// host at, else the host's settings, as sluice's own host reaches AWS.
    fn aws(&self, settings: &sluice::instance::Aws) -> sluice::profiles::codebuild::sdk::Chain {
        use sluice::profiles::codebuild::sdk::Chain;
        match AWS_AT.with(|a| a.borrow().clone()) {
            Some(chain) => chain,
            None => Chain::of(settings),
        }
    }

    fn peer(&self) -> sluice_core::Peer {
        self.peer.clone()
    }

    fn host_process(&self) -> &dyn sluice::host_process::HostProcess {
        &self.process
    }

    fn worktree(&self, dir: &str) -> anyhow::Result<String> {
        Ok(dir.to_string())
    }

    fn working_copy(&self, dir: &str) -> anyhow::Result<Option<String>> {
        let top = TOPS.with(|t| t.borrow().get(dir).cloned());
        Ok(Some(top.unwrap_or_else(|| dir.to_string())))
    }

    fn lock_sessions(&self) -> anyhow::Result<Box<dyn std::any::Any>> {
        Ok(Box::new(()))
    }

    fn begin_session(
        &self,
        _: &dyn std::any::Any,
        run: &sluice::sessions::SessionRun,
    ) -> anyhow::Result<()> {
        self.world.begin_host_run(sluice_seams::HostRun {
            worktree: run.worktree.clone(),
            branch: run.branch.clone(),
            started: run.started.clone(),
            command: run.command.clone(),
            tasks: run.tasks.clone(),
        });
        Ok(())
    }

    fn end_session(&self, worktree: &str) -> anyhow::Result<()> {
        self.world.kill_session(worktree);
        Ok(())
    }

    fn session_tasks(
        &self,
        worktree: &str,
        tasks: &[sluice_seams::TaskProgress],
    ) -> anyhow::Result<()> {
        self.world.session_tasks(worktree, tasks);
        Ok(())
    }

    fn run_dir(&self, _: &sluice_seams::RunHandle) -> Option<PathBuf> {
        None
    }

    fn end_run(&self, _: &sluice_seams::RunHandle) -> anyhow::Result<()> {
        Ok(())
    }

    /// The fakes' revisions are named whole, and `HEAD` is the head of the
    /// session a test puts at `.`, the folder each command runs in.
    fn revision(&self, rev: &str) -> anyhow::Result<Option<String>> {
        let here = match rev {
            "HEAD" => self.world.head_of("."),
            _ => None,
        };
        Ok(Some(
            here.map_or_else(|| rev.to_string(), |h| h.to_string()),
        ))
    }

    fn name(&self) -> String {
        "fake-host".into()
    }

    fn repository(&self) -> anyhow::Result<String> {
        Ok("/fake/repo.git".into())
    }

    /// The copies a test set.
    fn copies(&self) -> anyhow::Result<Vec<sluice::profiles::fetches::CopyAge>> {
        Ok(self.copies.clone())
    }

    /// The fakes' repository is no directory: it is gone when the world
    /// says so.
    fn repository_gone(&self, _: &str) -> bool {
        self.world.is_repository_gone()
    }

    fn tips(&self) -> anyhow::Result<Vec<sluice_seams::Rev>> {
        self.world.tips()
    }

    /// The fakes hold every tip [`FakeHost::tips`] reads.
    fn holds_policy(&self, _tips: &[sluice_seams::Rev]) -> anyhow::Result<bool> {
        self.world.holds_path(sluice_core::policy::POLICY_PATH)
    }

    fn version(&self) -> Option<&sluice::version::Version> {
        version()
    }

    fn default_branch(&self) -> anyhow::Result<Option<sluice_core::overview::OrderFrom>> {
        Ok(self
            .world
            .head()
            .map(|(branch, local)| sluice_core::overview::OrderFrom { branch, local }))
    }
}

/// The clock moves past each wait of `branch` before a host or pool tries it
/// again after a start that failed.
#[allow(dead_code)]
pub fn pass_waits(f: &sluice_fakes::Fakes, branch: &str) {
    let snap = sluice_seams::State::read(&f.state, branch).unwrap();
    let line = sluice_core::line::Line::load(branch, snap).unwrap();
    let waits = &line.doc.start_failures;
    let Some(next) = waits.iter().filter_map(|w| w.next_at.as_deref()).max() else {
        return;
    };
    let next = chrono::DateTime::parse_from_rfc3339(next).unwrap();
    let left = next.signed_duration_since(f.world.now());
    if left > chrono::Duration::zero() {
        f.world.advance(left);
    }
}
