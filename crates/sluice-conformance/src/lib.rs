//! The conformance suite's harness. Every scenario under `tests/` is a
//! `#[test]` whose doc comment names, in a `satisfies:` line, the claims in
//! Boom whose rules it proves.
//!
//! A scenario runs on a [`Rig`]: what every scenario needs of a world, a
//! branch to land on, sessions with work, and what sluice did. The
//! [`Harness`] is the rig over the fakes, which also inject faults
//! (crashes, interference, lost runs, held runs) through its [`World`].
//! The scenarios that need no fault are in [`shared`], and run on the
//! fakes here and on the real profiles in the `sluice` crate's tests.

use std::collections::BTreeMap;

use anyhow::Result;
use sluice_core::line::Line;
use sluice_core::records::{
    parse_lines, BranchDoc, Event, LogLine, OutboxItem, ResultLine, Submission,
};
use sluice_core::session::Recorded;
use sluice_core::{
    Accepted, GroupRequest, Peer, Requester, Sluice, Step, SubmitHead, SubmitRefusal, SubmitRequest,
};
use sluice_fakes::Fakes;
use sluice_seams::{Driver, Notification, Progress, Rev, RunReport, RunRequest};

pub use sluice_fakes::{Crash, World};

pub mod shared;

/// The branch every scenario lands on, unless it says otherwise.
pub const BRANCH: &str = "bolt/x";

/// A bolt's gate, with the walkthrough's keys. A rig over real profiles
/// names its own runner in place of `fake`.
pub fn policy(batch: bool, flaky: &str, parallel: usize) -> String {
    format!(
        "[tests]\nrunner = \"fake\"\n\n[checkout]\n\n\
         [branches.\"bolt/*\"]\nrequire = [\"#gate\"]\nparallel = {parallel}\n\
         batch = {batch}\nflaky = \"{flaky}\"\ntimeout = \"20m\"\n\
         trust = [\"open\", \"sandbox\", \"container\"]\n"
    )
}

/// `policy` with two ports and a preview table whose command is
/// `command`.
pub fn previewed(policy: &str, command: &str) -> String {
    policy.replace(
        "[checkout]\n",
        "[checkout]\nports = [\"web\", \"api\"]\n",
    ) + &format!(
        "\n[preview]\ncommand = \"{command}\"\n\
         addresses = {{ web = \"https://{{name.web}}.localhost\", api = \"http://localhost:{{port.api}}/docs\" }}\n"
    )
}

/// Whether `stored`, a key as a store holds it, is the branch's outcome
/// `key`, as sluice prints it.
fn on_branch(stored: &str, key: &str) -> bool {
    sluice_core::deliveries::StoreKey::read(stored)
        .is_some_and(|k| k.branch == BRANCH && k.printed() == key)
}

/// What a scenario needs of a world: `bolt/x` holding three projects,
/// `a/`, `b/` and `c/`, each with one check `<project>:test` tagged
/// `gate` that the project's files affect, under a policy.
pub trait Rig {
    /// A sluice over the rig's seams. Making a new one is starting sluice
    /// again: it holds nothing between calls but what the records hold.
    fn sluice(&self) -> Sluice<'_>;

    /// A session `agent` in place `worktree`, with work on the branch's
    /// current revision; returns the session's head.
    fn work(&self, worktree: &str, agent: &str, changes: &[(&str, Option<&str>)]) -> Rev;

    /// What a submission from the place `worktree` names it by.
    fn place(&self, worktree: &str) -> String;

    /// The session in place `worktree` starts its work again on `on`;
    /// returns its new head.
    fn work_on(&self, worktree: &str, on: &Rev, changes: &[(&str, Option<&str>)]) -> Rev;

    /// The branch `name` at `at`, as a bolt's is kept: read without a
    /// place of it.
    fn branch_at(&self, name: &str, at: &Rev);

    /// The place `worktree` holds `paths` beyond its commits.
    fn dirty(&self, worktree: &str, paths: &[&str]);

    /// The session's worktree `worktree` is removed, with nothing released
    /// first, as a person or a driver that knows nothing of sluice removes
    /// it.
    fn remove_worktree(&self, worktree: &str);

    /// `task` fails on any candidate whose `path` holds `content`.
    fn fails_with(&self, task: &str, path: &str, content: &str);

    /// `task` runs past any time limit on every candidate: a run of it
    /// goes on until it is ended. On the fakes every run started from now
    /// goes on so.
    fn hangs(&self, task: &str);

    /// Every release of a combination's checkout from now fails, as a
    /// release command that exits 2 printing [`shared::RELEASE_FAILS`]
    /// does, or succeeds again.
    fn release_fails(&self, fails: bool);

    /// How many times the release of the place `name`, a combination's, a
    /// session's or a preview's, was asked of the place seam: a release
    /// command run, or refused.
    fn releases_of(&self, name: &str) -> usize;

    /// How many times the release command the runs of the place `name`
    /// stored was run because its working copy was gone.
    fn gone_releases_of(&self, name: &str) -> usize;

    /// A policy written for the fakes, as this rig's own: its runner in
    /// place of `fake`.
    fn policy_text(&self, policy: &str) -> String {
        policy.into()
    }

    /// The host the rig's checks run on, as a run records it.
    fn host(&self) -> String;

    /// Step until the branch's work is done.
    fn settle(&self);

    /// Every outcome delivered to `agent`'s sessions, in order.
    fn delivered_to(&self, agent: &str) -> Vec<Notification>;

    /// A failed task's output, read where the records seam said it is kept.
    fn kept_log(&self, at: &str) -> Option<String>;

    /// The revisions runs were started on, in order.
    fn started(&self) -> Vec<Rev>;

    /// Every run the core asked the check seam for, in order.
    fn requests(&self) -> Vec<RunRequest>;

    /// The number of times the branch was moved.
    fn moves(&self) -> usize;

    /// Whether the branch is kept on a remote.
    fn on_remote(&self) -> bool;

    /// Another host's commit applying `changes` on the branch where it is
    /// kept, its remote or the host's own refs, with nothing fetched to
    /// this host: the branch's new revision.
    fn elsewhere(&self, changes: &[(&str, Option<&str>)]) -> Rev;

    /// The places made, and those not yet released.
    fn made_places(&self) -> Vec<String>;
    fn live_places(&self) -> Vec<String>;

    /// A commit's parents, its message, and its tree as a value equal
    /// exactly when the trees are.
    fn parents(&self, rev: &Rev) -> Vec<Rev>;
    fn message(&self, rev: &Rev) -> String;
    fn tree(&self, rev: &Rev) -> String;

    /// The revision whose gate judged what landed as `rev`: the one
    /// `Sluice-Judged-At` its message holds.
    fn judged_at(&self, rev: &Rev) -> Rev {
        let m = self.message(rev);
        let named: Vec<&str> = m
            .lines()
            .filter_map(|l| l.strip_prefix("Sluice-Judged-At: "))
            .collect();
        assert_eq!(named.len(), 1, "{m}");
        Rev::new(named[0])
    }

    /// The branch's first-parent history, newest first.
    fn first_parents(&self) -> Vec<Rev> {
        let mut out = Vec::new();
        let mut at = Some(self.tip());
        while let Some(r) = at {
            at = self.parents(&r).first().cloned();
            out.push(r);
        }
        out
    }

    /// A file of a revision's tree.
    fn file(&self, rev: &Rev, path: &str) -> Option<String> {
        let s = self.sluice();
        s.seams()
            .branch
            .read_file(rev, path)
            .expect("the file reads")
            .map(|b| String::from_utf8_lossy(&b).into_owned())
    }

    fn tip(&self) -> Rev {
        let s = self.sluice();
        s.seams()
            .branch
            .fetch(BRANCH)
            .expect("the branch reads")
            .expect("the branch exists")
    }

    fn try_submit(
        &self,
        worktree: &str,
        after: &[u64],
        priority: i64,
    ) -> Result<Accepted, SubmitRefusal> {
        self.sluice()
            .submit(&SubmitRequest {
                head: SubmitHead::Worktree(self.place(worktree)),
                branch: BRANCH.into(),
                after: after.to_vec(),
                priority,
                subject: None,
                trace: None,
                drive: None,
            })
            .expect("submit runs")
    }

    fn submit(&self, worktree: &str) -> u64 {
        self.try_submit(worktree, &[], 0).expect("accepted").id
    }

    /// The place `worktree`'s head submitted naming the drive `drive`, its
    /// events to that drive's store.
    fn submit_to_drive(&self, worktree: &str, drive: &str) -> u64 {
        self.sluice()
            .submit(&SubmitRequest {
                head: SubmitHead::Worktree(self.place(worktree)),
                branch: BRANCH.into(),
                after: Vec::new(),
                priority: 0,
                subject: None,
                trace: None,
                drive: Some(drive.into()),
            })
            .expect("submit runs")
            .expect("accepted")
            .id
    }

    /// The branch `branch` submitted by name, from no worktree.
    fn try_submit_by_name(&self, branch: &str) -> Result<Accepted, SubmitRefusal> {
        self.sluice()
            .submit(&SubmitRequest {
                head: SubmitHead::Branch(branch.into()),
                branch: BRANCH.into(),
                after: Vec::new(),
                priority: 0,
                subject: None,
                trace: None,
                drive: None,
            })
            .expect("submit runs")
    }

    fn submit_by_name(&self, branch: &str) -> u64 {
        self.try_submit_by_name(branch).expect("accepted").id
    }

    /// The places' heads submitted as one act, in the order given.
    fn try_submit_group(
        &self,
        worktrees: &[&str],
        after: &[u64],
        priority: i64,
    ) -> Result<Vec<Accepted>, Vec<(String, SubmitRefusal)>> {
        self.sluice()
            .submit_group(&GroupRequest {
                branch: BRANCH.into(),
                heads: worktrees
                    .iter()
                    .map(|w| SubmitHead::Worktree(self.place(w)))
                    .collect(),
                after: after.to_vec(),
                priority,
                subjects: Vec::new(),
                trace: None,
                drive: None,
                launch: None,
                expects: Vec::new(),
            })
            .expect("submit runs")
    }

    fn submit_group(&self, worktrees: &[&str]) -> Vec<u64> {
        let accepted = self.try_submit_group(worktrees, &[], 0).expect("accepted");
        accepted.iter().map(|a| a.id).collect()
    }

    fn step(&self) -> Step {
        self.sluice().step(BRANCH).expect("a step runs")
    }

    /// A session's run of its checks in its own place, against the branch,
    /// to its end, as the core read its report, and what it recorded. The
    /// caller stands for the run `sluice exec` would count against
    /// the bound.
    fn session_run(&self, worktree: &str) -> (RunReport, Recorded) {
        self.session_exec(worktree, None)
    }

    /// A session run of the checks, or of `command`, as `session_run`.
    fn session_exec(&self, worktree: &str, command: Option<&str>) -> (RunReport, Recorded) {
        let s = self.sluice();
        let place = self.place(worktree);
        let plan = s
            .session_plan(BRANCH)
            .expect("the plan reads")
            .expect("the branch is managed");
        let session = s.seams().driver.session(&place).expect("a session's place");
        let part = shared::session_part(&s);
        let work = s
            .session_work(&plan, &session, command)
            .expect("the work reads");
        let started = s
            .start_session(&plan, &place, &session.head, &work, part)
            .expect("the session run starts");
        let until = std::time::Instant::now() + std::time::Duration::from_secs(300);
        let report = loop {
            match s.seams().tests.progress(&started.run).expect("progress") {
                Progress::Running => {
                    assert!(
                        std::time::Instant::now() < until,
                        "the session run never ended"
                    );
                    std::thread::sleep(std::time::Duration::from_millis(50));
                }
                Progress::Finished(r) => break r,
                Progress::Lost => panic!("the session run was lost"),
            }
        };
        let finished = s
            .finish_session(&plan, &session, &started, command.is_some(), &report)
            .expect("the session run records");
        assert_eq!(finished.unkept, None, "its result is kept");
        (finished.report, finished.recorded)
    }

    fn sub(&self, id: u64) -> Submission {
        self.sluice()
            .state(id)
            .expect("state reads")
            .unwrap_or_else(|| panic!("no submission {id}"))
    }

    /// The branch's records' version.
    fn version(&self) -> u64 {
        let s = self.sluice();
        s.seams().state.read(BRANCH).expect("records read").version
    }

    /// The branch's record files, by path.
    fn files(&self) -> BTreeMap<String, Vec<u8>> {
        let s = self.sluice();
        s.seams().state.read(BRANCH).expect("records read").files
    }

    /// The repository's results log, as the branch's gate reads it, every
    /// line: the test's inspection of it, which no step makes.
    fn results(&self) -> Vec<ResultLine> {
        let s = self.sluice();
        let bytes = s
            .seams()
            .state
            .results_for(BRANCH, &sluice_seams::ResultAsk::every())
            .expect("results read");
        parse_lines(&bytes).expect("the results log parses")
    }

    /// The delivery events of `drive`'s store, as weir reads them, each
    /// with its number in the store's order
    /// (`sluices-outcomes-are-events-of-its-store`).
    fn deliveries_of(&self, drive: &str) -> Vec<weir_delivery::Numbered> {
        let s = self.sluice();
        sluice_core::deliveries::DriveStore::new(s.seams().deliveries, drive)
            .events()
            .expect("the store reads")
    }

    /// The delivery events of `local`'s store, the drive of a submission
    /// that names none.
    fn deliveries(&self) -> Vec<weir_delivery::Numbered> {
        self.deliveries_of(sluice_core::deliveries::LOCAL)
    }

    /// The hand-overs of the outcome on the branch under `key`, as sluice
    /// prints it, `<id>:<outcome>`, by their ways, in the order recorded.
    fn handed(&self, key: &str) -> Vec<String> {
        self.deliveries()
            .into_iter()
            .filter_map(|n| match n.event {
                weir_delivery::Event::Handover(h) if on_branch(h.key.as_str(), key) => {
                    Some(h.by.to_string())
                }
                _ => None,
            })
            .collect()
    }

    /// The readers, as sluice prints them, that have confirmed the outcome
    /// on the branch under `key`.
    fn confirmed(&self, key: &str) -> Vec<String> {
        self.deliveries()
            .into_iter()
            .filter_map(|n| match n.event {
                weir_delivery::Event::Confirmation(c) if on_branch(c.key.as_str(), key) => {
                    let reader = c.reader.to_string();
                    Some(
                        sluice_core::deliveries::StoreReader::read(&reader)
                            .map_or(reader, |r| r.work),
                    )
                }
                _ => None,
            })
            .collect()
    }

    /// The branch's own document.
    fn doc(&self) -> BranchDoc {
        let s = self.sluice();
        let own = s.seams().state.own(BRANCH).expect("what the process knows");
        let snap = s.seams().state.read(BRANCH).expect("records read");
        let line = Line::load(BRANCH, snap).expect("the records parse");
        line.with_own(own).doc
    }

    /// The outcomes of the branch whose delivery stands in no store.
    fn undelivered(&self) -> Vec<OutboxItem> {
        let s = self.sluice();
        let own = s.seams().state.own(BRANCH).expect("what it knows");
        let snap = s.seams().state.read(BRANCH).expect("records read");
        let line = Line::load(BRANCH, snap).expect("the records parse");
        s.undelivered(&line.with_own(own))
    }

    fn log(&self) -> Vec<LogLine> {
        let s = self.sluice();
        let snap = s.seams().state.read(BRANCH).expect("records read");
        Line::read_log(&snap).expect("the log parses")
    }

    fn events(&self) -> Vec<Event> {
        self.log().into_iter().map(|l| l.event).collect()
    }

    /// The combinations runs were started on, as lists of submissions.
    fn tested(&self) -> Vec<Vec<u64>> {
        self.events()
            .into_iter()
            .filter_map(|e| match e {
                Event::Testing { submissions, .. } => Some(submissions),
                _ => None,
            })
            .collect()
    }

    fn withdraw(&self, id: u64, by: Requester) {
        self.sluice()
            .withdraw(id, &by)
            .expect("withdraw runs")
            .expect("withdrawn");
    }
}

/// The rig over the fakes.
pub struct Harness {
    pub f: Fakes,
    /// The peer every sluice it makes is, where it is one.
    peer: Option<Peer>,
}

impl Harness {
    /// The three projects under the given policy.
    pub fn new(policy: &str) -> Harness {
        let f = Fakes::new();
        f.world.init(
            BRANCH,
            &[
                (".config/sluice.toml", policy),
                ("a/lib", "a1"),
                ("b/lib", "b1"),
                ("c/lib", "c1"),
            ],
        );
        for p in ["a", "b", "c"] {
            f.world.task(&format!("{p}:test"), &format!("{p}/"));
        }
        Harness { f, peer: None }
    }

    /// The same rig, each sluice it makes the peer `peer`, as a host
    /// whose branch's records are on its remote binds it.
    pub fn as_peer(self, peer: Peer) -> Harness {
        Harness {
            peer: Some(peer),
            ..self
        }
    }

    /// Every candidate tested, a flaky key read as failed, a window of
    /// four.
    pub fn bolt() -> Harness {
        Harness::new(&policy(false, "fail", 4))
    }

    pub fn w(&self) -> &World {
        &self.f.world
    }

    /// The clock moves past each wait of the branch before a host or pool
    /// tries it again after a start that failed.
    pub fn pass_waits(&self) {
        let waits = self.doc().start_failures;
        let Some(next) = waits.iter().filter_map(|f| f.next_at.as_deref()).max() else {
            return;
        };
        let next = chrono::DateTime::parse_from_rfc3339(next).expect("a time");
        let left = next.signed_duration_since(self.w().now());
        if left > chrono::Duration::zero() {
            self.w().advance(left);
        }
    }

    /// The same rig, each sluice it makes naming the repository
    /// `repository`, as a binding gives it.
    pub fn of_repository(self, repository: &str) -> Harness {
        let peer = Peer {
            repository: repository.into(),
            ..self.peer.clone().unwrap_or_default()
        };
        self.as_peer(peer)
    }

    /// `approver` approves `head`, a full commit id, in the `local`
    /// drive's store, an approval the host reads verified.
    pub fn approve(&self, head: &str, approver: &str) {
        self.approve_in("local", head, approver);
    }

    /// `approver` approves `head` in `drive`'s store.
    pub fn approve_in(&self, drive: &str, head: &str, approver: &str) {
        self.f.approvals.approve(drive, head, approver);
    }

    /// Each read of the approvals fails from now with `why`, or, with
    /// `None`, reads again.
    pub fn unread(&self, why: Option<&str>) {
        self.f.approvals.unread(why);
    }

    /// Each line the host said on its log, in order.
    pub fn said(&self) -> Vec<String> {
        self.f.world.said()
    }

    /// Each hand-over of submission `id` the host's log says, by its key,
    /// its way and where it reached, in order.
    pub fn handed_said(&self, id: u64) -> Vec<(String, String, String)> {
        let marker = format!(" #{id} ");
        self.said()
            .iter()
            .filter(|line| line.contains(&marker))
            .filter_map(|line| {
                let (_, rest) = line.split_once(&marker)?;
                let (key, rest) = rest.split_once(": handed over by ")?;
                let (by, to) = rest.split_once(", reaching ")?;
                Some((key.to_string(), by.to_string(), to.to_string()))
            })
            .collect()
    }

    /// Each confirmation of submission `id` the host's log says, by its
    /// key, its reader and who confirmed it, in order.
    pub fn confirmed_said(&self, id: u64) -> Vec<(String, String, String)> {
        let marker = format!(" #{id} ");
        self.said()
            .iter()
            .filter(|line| line.contains(&marker))
            .filter_map(|line| {
                let (_, rest) = line.split_once(&marker)?;
                let (key, rest) = rest.split_once(": confirmed for ")?;
                let (reader, by) = rest.split_once(" by ")?;
                Some((key.to_string(), reader.to_string(), by.to_string()))
            })
            .collect()
    }

    /// The reader in place `worktree` confirms the outcome on the branch
    /// under `key`, as `sluice confirm` does there.
    pub fn confirm_in(&self, worktree: &str, key: &str) -> Vec<sluice_core::Confirmation> {
        let s = self.sluice();
        let me = s
            .seams()
            .driver
            .session(&self.place(worktree))
            .expect("the place's session")
            .from;
        s.confirm(&[key.to_string()], &sluice_core::ConfirmAs::Folder(me))
            .expect("confirm runs")
            .answers
    }
}

impl Rig for Harness {
    fn sluice(&self) -> Sluice<'_> {
        match &self.peer {
            Some(peer) => self.f.sluice().as_peer(peer.clone()),
            None => self.f.sluice(),
        }
    }

    fn kept_log(&self, at: &str) -> Option<String> {
        self.w().kept_log(at)
    }

    fn work(&self, worktree: &str, agent: &str, changes: &[(&str, Option<&str>)]) -> Rev {
        let head = self.w().work(&self.tip(), changes);
        self.w().session(worktree, agent, &head);
        head
    }

    fn place(&self, worktree: &str) -> String {
        worktree.into()
    }

    fn work_on(&self, worktree: &str, on: &Rev, changes: &[(&str, Option<&str>)]) -> Rev {
        let session = self.f.driver.session(worktree).expect("a session's place");
        let head = self.w().work(on, changes);
        self.w().session(worktree, &session.from.agent, &head);
        head
    }

    fn branch_at(&self, name: &str, at: &Rev) {
        self.w().set_branch(name, at);
    }

    fn dirty(&self, worktree: &str, paths: &[&str]) {
        self.w().dirty(worktree, paths);
    }

    fn remove_worktree(&self, worktree: &str) {
        self.w().remove_worktree(worktree);
    }

    fn fails_with(&self, task: &str, path: &str, content: &str) {
        self.w().fails_with(task, path, content);
    }

    fn hangs(&self, task: &str) {
        self.w().hangs(task);
        self.w().hold_runs(true);
    }

    fn release_fails(&self, fails: bool) {
        self.w()
            .release_fails(fails.then_some(shared::RELEASE_FAILS));
    }

    fn releases_of(&self, name: &str) -> usize {
        self.w()
            .release_attempts()
            .iter()
            .filter(|p| *p == name)
            .count()
    }

    fn gone_releases_of(&self, name: &str) -> usize {
        self.w()
            .gone_releases()
            .iter()
            .filter(|p| *p == name)
            .count()
    }

    fn host(&self) -> String {
        "this-host".into()
    }

    /// Step until a step changes nothing.
    fn settle(&self) {
        for _ in 0..64 {
            let v = self.w().version(BRANCH);
            let delivered = self.w().delivered().len();
            let places = self.w().made_places().len();
            self.step();
            if v == self.w().version(BRANCH)
                && delivered == self.w().delivered().len()
                && places == self.w().made_places().len()
            {
                return;
            }
        }
        panic!("{BRANCH} never settled");
    }

    fn delivered_to(&self, agent: &str) -> Vec<Notification> {
        self.w().delivered_to(agent)
    }

    fn started(&self) -> Vec<Rev> {
        self.w().started()
    }

    fn requests(&self) -> Vec<RunRequest> {
        self.w().requests()
    }

    fn on_remote(&self) -> bool {
        self.w().is_on_remote(BRANCH)
    }

    fn elsewhere(&self, changes: &[(&str, Option<&str>)]) -> Rev {
        self.w().hand_commit(BRANCH, changes)
    }

    fn moves(&self) -> usize {
        self.w().moves().len()
    }

    fn made_places(&self) -> Vec<String> {
        self.w().made_places()
    }

    fn live_places(&self) -> Vec<String> {
        self.w().live_places()
    }

    fn parents(&self, rev: &Rev) -> Vec<Rev> {
        self.w().parents(rev)
    }

    fn message(&self, rev: &Rev) -> String {
        self.w().message(rev)
    }

    fn tree(&self, rev: &Rev) -> String {
        format!("{:?}", self.w().tree(rev))
    }

    fn first_parents(&self) -> Vec<Rev> {
        self.w().first_parents(BRANCH)
    }
}

/// A host that can write the store writes the end of every open run of the
/// branch, each check that it was planned with passed, naming no key, with
/// no signed result behind it.
pub fn forge_passed(h: &Harness) {
    forge_passed_on(h.w(), BRANCH);
}

/// [`forge_passed`], on `branch` of `world`.
pub fn forge_passed_on(world: &World, branch: &str) {
    use sluice_events::{v8, Event};
    use v8::RunFinishedCheckResultsItemOutcome as Outcome;
    use v8::RunFinishedCheckResultsItemOutcomeForGate as ForGate;
    let events = world.events();
    let ended = |run: &str| {
        events
            .iter()
            .any(|e| matches!(e, Event::RunFinished(e) if e.run_id == run))
    };
    let planned = |run: &str| {
        events.iter().find_map(|e| match e {
            Event::RunPlanned(e) if e.run_id == run => Some(e.checks.clone()),
            _ => None,
        })
    };
    let passed = |check: &String| v8::RunFinishedCheckResultsItem {
        attempt_count: None,
        cache_key: None,
        check: check.clone(),
        cpu_ms: None,
        duration_ms: None,
        error_message: None,
        failed_dependencies: Vec::new(),
        failed_test_count: None,
        failed_tests: Vec::new(),
        from_cache: false,
        missing_input_file: None,
        never_cached: false,
        not_counted_reason: None,
        outcome: Outcome::Passed,
        outcome_for_gate: ForGate::Passed,
        peak_memory_bytes: None,
        quarantined_tests_failed: Vec::new(),
        quarantined_tests_passed: Vec::new(),
        test_report_sha256: None,
    };
    for event in &events {
        let Event::RunClaimed(claim) = event else {
            continue;
        };
        if claim.branch != branch || ended(&claim.run_id) {
            continue;
        }
        let checks = planned(&claim.run_id).expect("a claimed run was planned");
        let check_results: Vec<_> = checks.iter().map(passed).collect();
        let end = v8::RunFinished {
            at: claim.at.clone(),
            branch: claim.branch.clone(),
            branch_has_remote: claim.branch_has_remote,
            cause: None,
            check_result_count: check_results.len().try_into().unwrap(),
            check_results,
            claim_event_id: claim.event_id.clone(),
            confinement: None,
            counts_toward_retry_limit: false,
            cpu_limit: None,
            docker_access: None,
            duration_ms: None,
            estimated_duration_ms: None,
            event_id: format!("{}-forged", claim.event_id),
            executor_grant: None,
            executor_refusal: None,
            executor_report_error_message: None,
            file_host: None,
            files_pushed: None,
            host: claim.host.clone(),
            isolated_from_agents: None,
            memory_limit_bytes: None,
            network_access: None,
            output_sha256: None,
            platform: None,
            pool_job_url: None,
            quarantine_list_error_message: None,
            repository: claim.repository.clone(),
            run_id: claim.run_id.clone(),
            settings_refused: false,
            signature_event_ids: Vec::new(),
            timed_out: false,
        };
        world.says(branch, Event::RunFinished(end));
    }
}
