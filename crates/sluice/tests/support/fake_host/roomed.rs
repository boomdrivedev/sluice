//! The fakes' check seam with its parts held of the fakes' room, as
//! sluice's host process holds a repository's checks. The seam counts the
//! runs going on the fakes' host, its own and those a test gives it; the
//! room counts the parts it holds. Before each ask, the room's allocation
//! is the seam's bound less the runs the seam counts, each of the even
//! share, so the room admits as one counting every run would, and it
//! counts no run it started.

use std::collections::BTreeMap;
use std::path::{Path, PathBuf};

use anyhow::Result;
use sluice::host_process::room::{take_asker, Asked, Asker, Holding, Shared};
use sluice_seams::{
    AtBound, Cost, DeclaredCost, Equip, Equipped, GoesLast, HostRun, KeptOutTask, Launch, Limits,
    NotRun, Part, Platform, Progress, Proof, Reading, Reads, Refusals, RunHandle, RunKind, RunLogs,
    RunReport, RunRequest, Running, Setting, Settings, TaskProgress, Tests,
};
use tokio::time::Instant;

/// A part of the fakes' room as the fakes' seam carries it: the room's
/// holding, and its number, by which the room is told its run started.
struct FakePart {
    id: u64,
    holding: Holding,
}

/// A check seam whose parts are held of a room, every other ask its own:
/// the tests' fakes as sluice's host process holds them.
pub struct Roomed<'a> {
    pub inner: &'a dyn Tests,
    pub room: Shared,
    /// The repository its runs are for.
    pub repository: PathBuf,
    /// The bound of the fakes' host, as the seam says it.
    pub bound: usize,
    /// The runs of the bound kept for combinations.
    pub reserved: usize,
}

/// The fakes' host's allocation of `bound` runs of the even share, four
/// cores each.
pub fn runs(bound: usize) -> Cost {
    Cost {
        cores: bound.saturating_mul(4),
        memory: 64 << 30,
    }
}

impl Roomed<'_> {
    /// Ask for a part for `asker` now, for `branch` where it names one,
    /// its checks declaring `declared`: held, or refused with why.
    pub fn ask(
        &self,
        asker: &Asker,
        branch: Option<&str>,
        declared: &DeclaredCost,
    ) -> Result<Asked> {
        self.sees()?;
        self.room
            .lock()
            .ask(asker, &self.repository, branch, declared, Instant::now())
    }

    /// The runs the seam counts now, which the room's allocation leaves
    /// out.
    fn sees(&self) -> Result<Running> {
        let seen = self.inner.running()?;
        let bound = self.bound.saturating_sub(seen.total());
        self.room.lock().allocate(runs(bound), bound, self.reserved);
        Ok(seen)
    }

    /// The seam's part for the room's part `id`, which gives it back when
    /// dropped unstarted.
    pub fn part(&self, kind: RunKind, id: u64) -> Part {
        let Ok(holding) = self.room.part(kind, id).take::<Holding>() else {
            panic!("the room's part holds its holding");
        };
        Part::new(kind, holding.cost(), FakePart { id, holding })
    }
}

impl Tests for Roomed<'_> {
    fn start(&self, request: &RunRequest, part: Part) -> Result<RunHandle> {
        let (kind, cost) = (part.kind(), part.cost());
        let Ok(held) = part.take::<FakePart>() else {
            return Err(AtBound.into());
        };
        // The seam counts the run from its start, and the room no longer:
        // the part is the room's until then, and given back where the start
        // fails.
        let run = self.inner.start(request, Part::new(kind, cost, ()))?;
        held.holding.started();
        self.room.lock().ended(held.id);
        Ok(run)
    }

    fn hold(&self, kind: RunKind, branch: &str, cost: &DeclaredCost) -> Result<Option<Part>> {
        let asked = match kind {
            RunKind::Queue => {
                self.ask(&Asker::Queue(self.repository.clone()), Some(branch), cost)?
            }
            RunKind::Asked => self.ask(&Asker::Asked, Some(branch), cost)?,
            RunKind::Session => {
                let waiter = self.room.lock().wait(&self.repository, "", Some(branch));
                let asked = self.ask(&Asker::Session(waiter), Some(branch), cost);
                self.room.lock().let_go(waiter);
                asked?
            }
        };
        Ok(match asked {
            Asked::Held(id) => Some(self.part(kind, id)),
            Asked::Refused(_) => None,
        })
    }

    fn hold_take(
        &self,
        branch: &str,
        goes_last: &GoesLast,
        cost: &DeclaredCost,
    ) -> Result<Option<Part>> {
        let wall = chrono::Utc::now();
        let asker = take_asker(&self.repository, goes_last, wall, Instant::now())?;
        Ok(match self.ask(&asker, Some(branch), cost)? {
            Asked::Held(id) => Some(self.part(RunKind::Queue, id)),
            Asked::Refused(_) => None,
        })
    }

    fn found(&self, place: &str) -> Result<Option<sluice_seams::Found>> {
        self.inner.found(place)
    }

    fn held_in(&self, place: &str, clones: &[std::path::PathBuf]) -> Result<bool> {
        self.inner.held_in(place, clones)
    }

    fn progress(&self, run: &RunHandle) -> Result<Progress> {
        self.inner.progress(run)
    }

    fn unmet(&self, limits: &Limits) -> Result<Option<String>> {
        self.inner.unmet(limits)
    }

    fn switched(&self, run: &RunHandle) -> Result<Option<String>> {
        self.inner.switched(run)
    }

    fn refused(&self, run: &RunHandle) -> Result<Refusals> {
        self.inner.refused(run)
    }

    fn bound(&self) -> Result<usize> {
        self.inner.bound()
    }

    fn workflow_branch(
        &self,
        signer: &(String, sluice_seams::Setting),
        remote: Option<&str>,
    ) -> Option<String> {
        self.inner.workflow_branch(signer, remote)
    }

    fn cannot_ask(&self, kind: &str, pool: &str, remote: Option<&str>) -> Option<String> {
        self.inner.cannot_ask(kind, pool, remote)
    }

    fn platform(&self) -> Result<Platform> {
        self.inner.platform()
    }

    fn launch(&self, launch: &Launch) -> Result<()> {
        self.inner.launch(launch)
    }

    fn job(
        &self,
        kind: &(String, Setting),
        runners: &std::collections::BTreeMap<String, String>,
        claim: &str,
        remote: Option<&str>,
    ) -> Result<sluice_seams::Job> {
        self.inner.job(kind, runners, claim, remote)
    }

    fn wake(&self, kind: &(String, Setting), branch: &str, remote: Option<&str>) -> Result<()> {
        self.inner.wake(kind, branch, remote)
    }

    fn running(&self) -> Result<Running> {
        let seen = self.sees()?;
        let held = self.room.lock().running()?;
        Ok(Running {
            queue: seen.queue + held.queue,
            sessions: seen.sessions + held.sessions,
        })
    }

    /// The seam's room, the parts the room holds among what it holds.
    fn host_room(&self) -> Result<sluice_seams::HostRoom> {
        let seen = self.inner.host_room()?;
        let held = self.room.lock().holds()?;
        Ok(sluice_seams::HostRoom {
            holds: seen.holds.plus(&held.total()),
            queue: seen.queue.plus(&held.queue),
            sessions: seen.sessions.plus(&held.sessions),
            drained: self.room.lock().drained().is_some(),
            ..seen
        })
    }

    fn proven(&self, run: &RunHandle, report: &RunReport) -> Result<Proof> {
        self.inner.proven(run, report)
    }

    fn keep_proof(&self, run: &RunHandle, report: &RunReport, dir: &Path) -> Result<()> {
        self.inner.keep_proof(run, report, dir)
    }

    fn keep_files(&self, run: &RunHandle, report: &RunReport, dir: &Path) -> Result<Vec<NotRun>> {
        self.inner.keep_files(run, report, dir)
    }

    fn files(
        &self,
        run: &RunHandle,
        report: &RunReport,
    ) -> Result<BTreeMap<String, BTreeMap<String, String>>> {
        self.inner.files(run, report)
    }

    fn end(
        &self,
        run: &RunHandle,
        ending: &sluice_seams::RunEnding<'_>,
    ) -> Result<sluice_seams::Ending> {
        self.inner.end(run, ending)
    }

    fn proven_from(
        &self,
        dir: &Path,
        files: &Path,
        revision: &sluice_seams::Rev,
        tests: &sluice_seams::Settings,
        report: &RunReport,
    ) -> Result<Proof> {
        self.inner.proven_from(dir, files, revision, tests, report)
    }

    fn session_runs(&self) -> Result<Vec<HostRun>> {
        self.inner.session_runs()
    }

    fn logs(&self, run: &RunHandle, tasks: &[String]) -> Result<RunLogs> {
        self.inner.logs(run, tasks)
    }

    fn whole_logs(&self, run: &RunHandle, tasks: &[String]) -> Result<RunLogs> {
        self.inner.whole_logs(run, tasks)
    }

    fn tasks(&self, run: &RunHandle) -> Result<Vec<TaskProgress>> {
        self.inner.tasks(run)
    }

    fn timed(&self, run: &RunHandle) -> Result<Vec<TaskProgress>> {
        self.inner.timed(run)
    }

    fn kept_out(
        &self,
        worktree: &Path,
        tests: &Settings,
        required: &[String],
    ) -> Result<Vec<KeptOutTask>> {
        self.inner.kept_out(worktree, tests, required)
    }

    fn reads(&self, reading: &Reading) -> Result<Vec<Reads>> {
        self.inner.reads(reading)
    }

    fn one_command(&self, tests: &Settings) -> Result<bool> {
        self.inner.one_command(tests)
    }

    fn tasks_of(
        &self,
        of: &sluice_seams::TasksOf,
    ) -> Result<std::collections::BTreeMap<String, sluice_seams::TasksHeld>> {
        self.inner.tasks_of(of)
    }

    fn workflows(
        &self,
        of: &sluice_seams::WorkflowsOf,
    ) -> Result<Vec<sluice_seams::SettingsRefusal>> {
        self.inner.workflows(of)
    }

    fn listed(
        &self,
        at: &sluice_seams::Rev,
        listing: &sluice_seams::Listing,
    ) -> Result<sluice_seams::Listed> {
        self.inner.listed(at, listing)
    }

    fn listed_in(
        &self,
        worktree: &Path,
        listing: &sluice_seams::Listing,
    ) -> Result<sluice_seams::Listed> {
        self.inner.listed_in(worktree, listing)
    }

    fn equip(&self, equip: &Equip) -> Result<Equipped> {
        self.inner.equip(equip)
    }
}
