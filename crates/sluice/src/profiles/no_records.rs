//! The state of a process that keeps no store, as a pool's job is: it holds
//! no record of any branch, says so where one is to be written, and reaches
//! a combination through Git alone
//! (`a-launched-run-runs-in-one-job-and-is-signed-in-another@89dc85db267d`).

use std::collections::BTreeMap;
use std::sync::Arc;

use anyhow::{bail, Result};
use sluice_events::Event;
use sluice_seams::connected::{Connected, Signs};
use sluice_seams::{
    Alive, Brought, Guard, Hand, NextNumber, OpenAct, Own, ReadRefused, ResultAsk, Rev, Signed,
    Snapshot, State, StoreCommit, TaskProgress, Written,
};
use sluice_store::Git as _;

use super::branch_git::BranchGit;

/// No record of any branch, over the Git side of the repository's branches.
pub struct NoRecords {
    git: Arc<BranchGit>,
}

/// A lock that keeps nobody out, since there is nothing to write under it.
struct Unheld;

impl Guard for Unheld {}

impl NoRecords {
    pub fn new(git: Arc<BranchGit>) -> NoRecords {
        NoRecords { git }
    }
}

/// Why `what` is not written.
fn unkept<T>(what: &str) -> Result<T> {
    bail!("this process keeps no store, so it writes {what} nowhere")
}

impl State for NoRecords {
    fn lock<'a>(&'a self, _branch: &str) -> Result<Option<Box<dyn Guard + 'a>>> {
        Ok(Some(Box::new(Unheld)))
    }

    fn wait_lock<'a>(&'a self, _branch: &str) -> Result<Box<dyn Guard + 'a>> {
        Ok(Box::new(Unheld))
    }

    fn read(&self, _branch: &str) -> Result<Snapshot> {
        Ok(Snapshot::default())
    }

    fn read_held(&self, branch: &str) -> Result<Snapshot> {
        self.read(branch)
    }

    fn connected(&self, _branch: &str) -> Result<Connected> {
        Ok(Connected::Unknown)
    }

    fn stale(&self, branch: &str) -> Option<ReadRefused> {
        self.git.stale(branch)
    }

    fn client(&self) -> String {
        String::new()
    }

    fn note(&self, _facts: Vec<Event>, _files: Brought) -> Result<()> {
        unkept("a fact")
    }

    fn own(&self, _branch: &str) -> Result<Own> {
        Ok(Own::default())
    }

    fn change_own(&self, branch: &str, _: &mut dyn FnMut(&mut Own)) -> Result<()> {
        unkept(&format!("the lead of {branch}"))
    }

    fn number_of(&self, _branch: &str, _id: &str) -> Result<Option<u64>> {
        Ok(None)
    }

    fn shows(&self, _alive: Alive) -> Result<()> {
        unkept("a sign of life")
    }

    fn open_in(&self, _branch: &str, _client: &str) -> Result<Option<Vec<u64>>> {
        Ok(None)
    }

    fn work(&self, _branch: &str, _act: &OpenAct, _hand: &dyn Hand) -> Result<()> {
        unkept("an act")
    }

    fn pool_waits(&self, _branch: &str) -> Result<BTreeMap<String, String>> {
        Ok(BTreeMap::new())
    }

    fn keep_pool_waits(&self, _branch: &str, _waits: &BTreeMap<String, String>) -> Result<()> {
        unkept("a wait for a pool")
    }

    fn fetch_work(&self, branch: &str) -> Result<()> {
        self.git.fetch_work(branch)
    }

    fn fetch_candidate(&self, branch: &str, id: &str) -> Result<()> {
        self.git.fetch_candidate(branch, id)
    }

    fn read_finished(&self, _branch: &str, _name: &str) -> Result<Option<Vec<u8>>> {
        Ok(None)
    }

    fn read_all_finished(&self, _branch: &str) -> Result<BTreeMap<String, Vec<u8>>> {
        Ok(BTreeMap::new())
    }

    fn commit(&self, branch: &str, _commit: StoreCommit) -> Result<Written> {
        unkept(&format!("a change of {branch}"))
    }

    fn branches(&self) -> Result<Vec<String>> {
        Ok(Vec::new())
    }

    fn next_number(&self, branch: &str) -> Result<NextNumber> {
        bail!("this process keeps no store, so it numbers no submission to {branch}")
    }

    fn results_for(&self, _branch: &str, _ask: &ResultAsk) -> Result<Vec<u8>> {
        Ok(Vec::new())
    }

    fn own_key(&self) -> Result<Option<String>> {
        Ok(self.git.key_fingerprint())
    }

    fn own_public(&self) -> Result<Option<String>> {
        Ok(self.git.key_public())
    }

    fn lists(&self, branch: &str, at: &Rev, who: &Signs) -> Result<bool> {
        self.git.lists(branch, at, who)
    }

    fn has_another_clone(&self) -> Result<bool> {
        Ok(false)
    }

    fn signed(&self, branch: &str, _lines: &[u8]) -> Result<Signed> {
        unkept(&format!("a result of {branch}"))
    }

    fn counted(&self, branch: &str, _runs: Vec<sluice_seams::SignedRun>) -> Result<Signed> {
        unkept(&format!("a result of {branch}"))
    }

    fn outputs(&self) -> String {
        String::new()
    }

    fn progress(&self, _branch: &str) -> Result<BTreeMap<String, Vec<TaskProgress>>> {
        Ok(BTreeMap::new())
    }

    fn put_progress(
        &self,
        _branch: &str,
        _candidate: &str,
        _tasks: Option<&[TaskProgress]>,
    ) -> Result<()> {
        unkept("how far a run is")
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::profiles::branches::Branches;
    use crate::scratch_repo::ScratchRepo;

    /// A process with no store reads no record and writes none, saying why.
    #[test]
    fn a_process_with_no_store_reads_and_writes_no_record() {
        crate::in_kit(|kit, programs| {
            let repo = ScratchRepo::new(kit.state(), "no-records");
            let branches = Branches::open(repo.path(), programs).unwrap();
            let git = BranchGit::new(&repo.git_dir(), branches, None);
            let state = NoRecords::new(Arc::new(git));
            assert_eq!(state.read("main").unwrap(), Snapshot::default());
            assert!(state.branches().unwrap().is_empty());
            let refusals = [
                state.commit("main", StoreCommit::default()).unwrap_err(),
                state.note(Vec::new(), Brought::default()).unwrap_err(),
                state.next_number("main").unwrap_err(),
                state.signed("main", b"").unwrap_err(),
            ];
            for refused in refusals {
                let said = refused.to_string();
                assert!(said.contains("this process keeps no store"), "{said}");
            }
        })
    }
}
