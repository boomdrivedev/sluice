//! The Git side of a branch's state, in memory: the remote that a branch is
//! on, the refs there that other computers fetch work by, and results signed
//! with no key.

use std::collections::BTreeSet;
use std::sync::{Arc, Mutex, MutexGuard};

use anyhow::{bail, Result};
use base64::engine::general_purpose::STANDARD;
use base64::Engine as _;
use sluice_core::records::{parse_lines, ResultLine};
use sluice_fakes::FakeState;
use sluice_seams::connected::Signs;
use sluice_seams::{ReadRefused, Rev, SignedRun, State};
use sluice_store::Git;

/// What each clone of the repository sees alike.
#[derive(Default)]
struct Shared {
    remote: Option<String>,
    heads: BTreeSet<Rev>,
    /// The signers that the policy names.
    signers: BTreeSet<String>,
    /// The combinations whose signed results were changed since.
    changed: BTreeSet<Rev>,
    highest: Option<i64>,
    /// A landing on the remote that this clone has not fetched.
    unfetched: Option<i64>,
    /// Why the remote does not answer.
    silent: Option<String>,
}

/// The Git side of one computer's clone. Each clone of it has the same
/// remote, so a test keeps one to read what the others published.
#[derive(Clone, Default)]
pub struct FakeGit {
    shared: Arc<Mutex<Shared>>,
    /// The name that this computer signs its results by.
    signs: Option<String>,
    /// The world of the core's fakes, whose commits go from computer to
    /// computer through these refs.
    world: Option<Arc<FakeState>>,
}

impl FakeGit {
    /// A clone whose branches have no remote.
    pub fn alone() -> FakeGit {
        FakeGit::default()
    }

    /// A clone whose branches are on the remote `origin`.
    pub fn on_a_remote() -> FakeGit {
        let git = FakeGit::default();
        git.shared().remote = Some("origin".into());
        git
    }

    /// The clone of a computer that signs as `signer`, on the same remote.
    pub fn signing_as(&self, signer: &str) -> FakeGit {
        FakeGit {
            signs: Some(signer.into()),
            ..self.clone()
        }
    }

    /// The same clone, whose published commits are those of the world of
    /// `state`.
    pub fn moving(&self, state: FakeState) -> FakeGit {
        FakeGit {
            world: Some(Arc::new(state)),
            ..self.clone()
        }
    }

    /// From now the policy names `signers`, and no other.
    pub fn trust(&self, signers: &[&str]) {
        self.shared().signers = signers.iter().map(ToString::to_string).collect();
    }

    /// From now each result on `combination` is another than was signed, so
    /// that no signature of it verifies.
    pub fn change_results_on(&self, combination: &Rev) {
        self.shared().changed.insert(combination.clone());
    }

    /// From now the branch holds a landing of the submission `number`.
    pub fn landed(&self, number: i64) {
        self.shared().highest = Some(number);
    }

    /// From now the remote holds a landing of the submission `number`, which
    /// the clone has once it asked.
    pub fn landed_at_the_remote(&self, number: i64) {
        self.shared().unfetched = Some(number);
    }

    /// Whether the remote answers from now: `why` where it does not.
    pub fn silent(&self, why: Option<&str>) {
        self.shared().silent = why.map(Into::into);
    }

    /// The heads that the remote holds now.
    pub fn heads(&self) -> BTreeSet<Rev> {
        self.shared().heads.clone()
    }

    fn shared(&self) -> MutexGuard<'_, Shared> {
        self.shared.lock().unwrap()
    }
}

impl Git for FakeGit {
    fn remote(&self, _: &str) -> Result<Option<String>> {
        Ok(self.shared().remote.clone())
    }

    fn remote_at(&self, branch: &str, _: &Rev) -> Result<Option<String>> {
        self.remote(branch)
    }

    fn publish_head(&self, branch: &str, head: &Rev) -> Result<bool> {
        if let Some(world) = &self.world {
            world.publish_head(branch, head)?;
        }
        Ok(self.shared().heads.insert(head.clone()))
    }

    fn unpublish_head(&self, branch: &str, head: &Rev) -> Result<()> {
        if let Some(world) = &self.world {
            world.unpublish_head(branch, head)?;
        }
        self.shared().heads.remove(head);
        Ok(())
    }

    fn publish_candidate(&self, branch: &str, id: &str, rev: &Rev) -> Result<bool> {
        let world = self.world.as_ref();
        world.map_or(Ok(false), |w| w.publish_candidate(branch, id, rev))
    }

    fn unpublish_candidate(&self, branch: &str, id: &str) -> Result<()> {
        let world = self.world.as_ref();
        world.map_or(Ok(()), |w| w.unpublish_candidate(branch, id))
    }

    fn fetch_work(&self, branch: &str) -> Result<()> {
        {
            let mut shared = self.shared();
            if let Some(why) = &shared.silent {
                bail!("{why}");
            }
            let fetched = shared.unfetched.take();
            shared.highest = shared.highest.max(fetched);
        }
        self.world.as_ref().map_or(Ok(()), |w| w.fetch_work(branch))
    }

    fn fetch_candidate(&self, branch: &str, id: &str) -> Result<()> {
        let world = self.world.as_ref();
        world.map_or(Ok(()), |w| w.fetch_candidate(branch, id))
    }

    /// These tests move the branch through the core's fakes alone.
    fn tip(&self, _: &str) -> Result<Option<Rev>> {
        Ok(None)
    }

    fn contains(&self, _: &Rev, _: &Rev) -> Result<bool> {
        Ok(false)
    }

    fn stale(&self, _: &str) -> Option<ReadRefused> {
        None
    }

    fn highest_landing(&self, _: &str) -> Result<Option<i64>> {
        Ok(self.shared().highest)
    }

    fn counts_signed(&self, _: &str) -> Result<bool> {
        let shared = self.shared();
        Ok(shared.remote.is_some() && !shared.signers.is_empty())
    }

    /// One run of all the lines, whose payload is the lines themselves.
    fn sign(&self, _: &str, lines: &[u8]) -> Result<Vec<SignedRun>> {
        let signer = self.signs.iter().filter(|_| !lines.is_empty());
        let run = signer.map(|signer| SignedRun {
            signer: signer.clone(),
            payload_type: "application/vnd.in-toto+json".into(),
            payload: STANDARD.encode(lines),
            signatures: vec![(None, STANDARD.encode(format!("signed by {signer}")))],

            material: None,
        });
        Ok(run.collect())
    }

    /// The lines of each run whose signer the policy names, and whose
    /// results are those that were signed.
    fn verified(&self, _: &str, runs: &[SignedRun]) -> Result<Vec<Vec<ResultLine>>> {
        let (signers, changed) = {
            let shared = self.shared();
            (shared.signers.clone(), shared.changed.clone())
        };
        let mut each = Vec::new();
        for run in runs {
            let lines: Vec<ResultLine> = parse_lines(&STANDARD.decode(&run.payload)?)?;
            let changed = lines.iter().any(|line| changed.contains(&line.combination));
            let counts = signers.contains(&run.signer) && !changed;
            let lines = lines.into_iter().filter(|_| counts);
            each.push(
                lines
                    .map(|line| ResultLine {
                        signer: Some(run.signer.clone()),
                        ..line
                    })
                    .collect(),
            );
        }
        Ok(each)
    }

    fn key_fingerprint(&self) -> Option<String> {
        self.signs.clone()
    }

    fn key_public(&self) -> Option<String> {
        let key = self.signs.as_ref()?;
        Some(format!("ssh-ed25519 {key}"))
    }

    fn lists(&self, _: &str, _: &Rev, who: &Signs) -> Result<bool> {
        let shared = self.shared();
        Ok(who
            .key
            .as_ref()
            .is_some_and(|key| shared.signers.contains(key)))
    }
}
