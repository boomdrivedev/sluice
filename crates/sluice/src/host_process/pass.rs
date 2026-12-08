//! A pass of one repository: what `sluice run` ran each tick, moved whole
//! into the host process. The remote's one ask, what the release apart from
//! the passes freed of the abandoned checkouts and unusable previews, the
//! intake, a round of each branch in play, each branch it could not read
//! passed by with its words, and whether the repository has sluice. A
//! step's round and a pass's are one round.
//!
//! The release runs apart from the pass ([`release`]), so a long release
//! holds no round, and `sluice host` shows its sign of life on a clock of
//! its own beside both, whatever either takes
//! (`a-claim-lapses-only-when-its-holder-shows-no-sign-of-life`).

use std::collections::BTreeMap;
use std::sync::atomic::Ordering;

use anyhow::Result;
use serde::{Deserialize, Serialize};
use sluice_core::preview::Dropped;
use sluice_core::session::Abandoned;
use sluice_core::{Clock, Sluice, Step};
use sluice_seams::Rev;

use crate::overview;
use crate::{exec, preview, telemetry, PullRequests, INTERRUPTED};

/// What a repository's passes keep from one to the next: what was last
/// said, so each thing is said once while it stands, and what was last
/// asked of whether the repository has sluice.
#[derive(Default)]
pub struct Kept {
    pub(crate) asked: Option<overview::Asked>,
    /// Each branch's hold as last said: the revision read and the landing
    /// it lacks, where sluice holds the branch for that.
    pub(crate) said: BTreeMap<String, Option<(Rev, Rev)>>,
    /// The words each branch passed by was last said with.
    pub(crate) passed: BTreeMap<String, String>,
    /// When each branch whose one work is a held landing last had
    /// its round.
    pub(crate) held: BTreeMap<String, chrono::DateTime<chrono::Utc>>,
}

impl Kept {
    /// What a `sluice run` started afresh was handed of what its last
    /// run said.
    pub fn handed(
        said: BTreeMap<String, Option<(Rev, Rev)>>,
        passed: BTreeMap<String, String>,
    ) -> Kept {
        Kept {
            asked: None,
            said,
            passed,
            held: BTreeMap::new(),
        }
    }

    /// Each branch's hold as last said.
    pub fn said(&self) -> &BTreeMap<String, Option<(Rev, Rev)>> {
        &self.said
    }

    /// The words each branch passed by was last said with.
    pub fn passed(&self) -> &BTreeMap<String, String> {
        &self.passed
    }
}

/// What a pass came to, as `sluice run` printed it and a follower is told.
#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct Report {
    /// Each line the pass said, as `sluice run` printed it on stdout.
    pub lines: Vec<String>,
    /// What it freed or released of the host's, whatever branch: worktrees
    /// and previews gone, said as they were.
    #[serde(default)]
    pub freed: Vec<String>,
    /// What each branch's round said of the checkouts it released, by
    /// branch: what a wait on the branch says, as its own rounds did.
    #[serde(default)]
    pub released: BTreeMap<String, Vec<String>>,
    /// Each branch this pass passed by, with its words.
    pub failed: BTreeMap<String, String>,
    /// Whether any branch still has work in play once the pass ended: a
    /// submission queued or under test, a checkout to release, or a
    /// preview to drop.
    pub in_play: bool,
    /// A branch holds a landing the forge refused, which keeps the host
    /// process while its rounds push it again once a minute.
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub held: bool,
    /// The reader found the repository has no sluice.
    pub no_sluice: bool,
    /// The words a remote refused the pass's one ask with, where one did.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub refused: Option<String>,
    /// Its number among the repository's passes whose reports `sluice
    /// host` sent, from one; 0 from a host that numbers none.
    #[serde(default)]
    pub pass: u64,
    /// The branches its binding reads as last fetched, each with the
    /// remote's refusal. It stays in the host process.
    #[serde(skip)]
    pub stale: BTreeMap<String, sluice_seams::ReadRefused>,
}

impl Report {
    /// What the host process's log takes of this pass of `repository`:
    /// each line the pass said, and nothing more. A branch it passed by is
    /// in the log only as the pass said it, once while its words stand,
    /// never at each pass that passes it by
    /// (`a-branch-that-cannot-be-read-is-refused-alone@c8d236d40181`).
    /// `failed` names each branch of this pass for its followers alone.
    pub fn logged(&self, repository: &str) -> Vec<String> {
        self.lines
            .iter()
            .map(|line| format!("{repository}: {line}"))
            .collect()
    }
}

/// One pass of the repository `s` and `host` bind. It asks each remote
/// that keeps branches' records where `asks`, and otherwise reads them as
/// the binding's last ask fetched them, which a binding that has asked
/// nothing must not do. It tells first what the release apart from the
/// passes freed since the last, `released`. A branch whose read or round
/// fails is passed by with its words, and the pass goes on to every
/// other (`a-branch-that-cannot-be-read-is-refused-alone`).
#[allow(clippy::too_many_arguments)]
pub fn pass(
    s: &Sluice<'_>,
    host: &dyn exec::Host,
    pulls: &dyn PullRequests,
    clock: &dyn Clock,
    asks: bool,
    kept: &mut Kept,
    released: &Released,
) -> Result<Report> {
    let mut out: Vec<u8> = Vec::new();
    let mut report = Report::default();
    // What the last pass read by revision and this one does not use
    // is forgotten.
    s.next_pass();
    host.next_pass();
    let seams = s.seams();
    // Each remote that keeps branches' records asked once, first, where
    // the pass asks; a refusal is its branches' alone, read as last
    // fetched. Where nothing is in play, it asks once a minute at most, and
    // reads them as last fetched between.
    if asks {
        if let Err(e) = seams.state.refresh() {
            telemetry::warn(&format!("sluice: warning: {e:#}"));
            report.refused = Some(format!("{e:#}"));
        }
    }
    // What the release apart from the passes freed, whether or not a branch
    // has a queue, said first.
    let mut freed: Vec<u8> = Vec::new();
    exec::tell_abandoned(&mut freed, false, &released.abandoned)?;
    preview::tell_dropped(&mut freed, false, &released.previews)?;
    for words in &released.refused {
        telemetry::warn(&format!("sluice: warning: {words}"));
    }
    out.extend_from_slice(&freed);
    // Records it cannot list are its document, in the words it was refused
    // with, read again at its next pass.
    let mut branches = match seams.state.branches() {
        Ok(b) => b,
        Err(_) => {
            report.lines = lines_of(&out);
            report.freed = lines_of(&freed);
            report.in_play = true;
            return Ok(report);
        }
    };
    let records = branches.clone();
    match pulls.branches(seams) {
        Ok(b) => branches.extend(b),
        Err(e) => telemetry::warn(&format!("sluice: warning: {e:#}")),
    }
    branches.sort();
    branches.dedup();
    for branch in &branches {
        // Only the causes its note logged are said, read from the kept
        // document, so a restarted host process, a step and a submit say
        // none again.
        let intaken = crate::intake(pulls, s, clock, branch, false, &mut out);
        for c in &intaken.logged {
            telemetry::warn(&format!("sluice: warning: {}", c.line(branch)));
        }
        // A branch whose records' read or round fails is that branch's
        // alone; the pass goes on to every other branch
        // (`a-branch-that-cannot-be-read-is-refused-alone`). One with
        // nothing in play costs the pass its records' read alone. One whose
        // one work is a held landing has its round, which pushes it again,
        // once a minute at most, as a branch with nothing in play has its
        // remote asked
        // (`rounds-alone-push-a-held-landing-once-a-minute-at-most`).
        let every = chrono::TimeDelta::from_std(HELD_EVERY).unwrap_or_default();
        let held_due = s.holds_refused_landing(branch).unwrap_or(false)
            && kept
                .held
                .get(branch)
                .is_none_or(|at| clock.now() - *at >= every);
        let held_due = |_: &str| held_due;
        let ran = s.in_play(branch).and_then(|in_play| match in_play {
            false if held_due(branch) => {
                kept.held.insert(branch.clone(), clock.now());
                s.round(branch).map(Some)
            }
            false => Ok(None),
            true => s.round(branch).map(Some),
        });
        let round = match ran {
            Ok(round) => {
                kept.passed.remove(branch);
                round
            }
            // Ctrl-C reaching the git a branch's read runs is no refusal of
            // that branch's.
            Err(_) if INTERRUPTED.load(Ordering::SeqCst) => None,
            Err(e) => {
                let words = format!("{e:#}");
                crate::tell_passed(&mut out, branch, &words, &mut kept.passed)?;
                report.failed.insert(branch.clone(), words);
                None
            }
        };
        if let Some(round) = round {
            // A submit's pull request the round sent back is marked a draft
            // and shown held before any follower reads the pass, with
            // nothing asked of the forge.
            if round.step == Step::Stepped {
                let again = crate::settle(pulls, s, clock, branch);
                for c in &again.logged {
                    telemetry::warn(&format!("sluice: warning: {}", c.line(branch)));
                }
            }
            let mut gone: Vec<u8> = Vec::new();
            exec::tell_abandoned(&mut gone, false, &round.released)?;
            preview::tell_dropped(&mut gone, false, &round.previews)?;
            freed.extend_from_slice(&gone);
            out.extend_from_slice(&gone);
            let mut released: Vec<u8> = Vec::new();
            exec::tell_releases(&mut released, false, &round.releases)?;
            out.extend_from_slice(&released);
            report.released.insert(branch.clone(), lines_of(&released));
            if matches!(round.step, Step::Stepped | Step::Held) {
                let said = kept.said.entry(branch.clone()).or_default();
                crate::tell_hold(&mut out, branch, round.held.as_ref(), said)?;
            }
        }
    }
    // Whether the repository has sluice, read as a one-shot overview reads
    // it; the pass reads each request this host follows into a branch it
    // does not keep, as it falls due at the host's one bound. It builds no
    // overview for them: a branch's view, its log and its policy are read
    // when a reader asks. A read it could not make says nothing of it.
    if let Ok(none) = overview::pass_reads(s, host, clock, pulls, &records, &mut kept.asked) {
        report.no_sluice = none;
    }
    // What is left in play once the pass ended keeps its repository held: a
    // branch that cannot be read counts as in play, and so does a preview
    // to drop.
    report.in_play = branches
        .iter()
        .any(|b| report.failed.contains_key(b) || s.in_play(b).unwrap_or(true))
        || s.previews_in_play().unwrap_or(true);
    report.held = held(s);
    report.lines = lines_of(&out);
    report.freed = lines_of(&freed);
    Ok(report)
}

/// What the release apart from the passes freed: each session place whose
/// worktree is gone, each preview nobody can use, and the words each
/// listing it could not make was refused with.
#[derive(Debug, Default)]
pub struct Released {
    pub abandoned: Vec<Abandoned>,
    pub previews: Vec<Dropped>,
    pub refused: Vec<String>,
}

impl Released {
    /// Whether it freed nothing and was refused nothing: nothing to tell.
    pub fn is_empty(&self) -> bool {
        self.abandoned.is_empty() && self.previews.is_empty() && self.refused.is_empty()
    }

    /// `then`, released after these, kept to be told after them.
    pub fn and(&mut self, then: Released) {
        self.abandoned.extend(then.abandoned);
        self.previews.extend(then.previews);
        self.refused.extend(then.refused);
    }
}

/// The release `sluice host` runs apart from its passes: each session place
/// whose worktree is gone and each preview nobody can use, released by `s`,
/// each taking its own branch's lock, so a long release holds no round of
/// another branch and no sign of life
/// (`a-claim-lapses-only-when-its-holder-shows-no-sign-of-life`); then each
/// preview read up recorded so, which a preview asked for without `--wait`
/// needs when no command of sluice runs after it. A listing it could not
/// make is said with its words, and the next release tries again.
pub fn release(s: &Sluice<'_>) -> Released {
    let mut released = Released::default();
    match s.release_abandoned() {
        Ok(abandoned) => released.abandoned = abandoned,
        Err(e) => released.refused.push(format!(
            "releasing the places whose worktree is gone failed: {e:#}"
        )),
    }
    match s.release_unusable_previews() {
        Ok(previews) => released.previews = previews,
        Err(e) => released.refused.push(format!(
            "releasing the previews nobody can use failed: {e:#}"
        )),
    }
    if let Err(e) = s.record_previews_up() {
        released
            .refused
            .push(format!("recording the previews that are up failed: {e:#}"));
    }
    released
}

/// `said`, a pass's output, as its lines.
fn lines_of(said: &[u8]) -> Vec<String> {
    String::from_utf8_lossy(said)
        .lines()
        .map(str::to_string)
        .collect()
}

/// Whether the repository has work in play: a submission queued or under
/// test or a checkout to release on any branch, read from the records
/// alone, or a preview to drop, read from the previews' places and runs, so
/// an idle tick reads it with no process started. A branch whose records
/// cannot be read counts, as do previews that cannot be listed.
pub fn in_play(s: &Sluice<'_>) -> bool {
    let branches = match s.seams().state.branches() {
        Ok(branches) => branches.iter().any(|b| s.in_play(b).unwrap_or(true)),
        Err(_) => true,
    };
    branches || s.previews_in_play().unwrap_or(true)
}

/// How often a branch whose one work is a held landing has its round: a
/// minute, the pace of a repository with nothing in
/// play (`rounds-alone-push-a-held-landing-once-a-minute-at-most`).
pub const HELD_EVERY: std::time::Duration = super::IDLE_ASK;

/// Whether any branch of the repository holds a landing the forge
/// refused (`a-landing-the-forge-refused-is-held-with-its-words-for-its-submitters`),
/// read from the records alone.
pub fn held(s: &Sluice<'_>) -> bool {
    s.seams().state.branches().is_ok_and(|b| {
        b.iter()
            .any(|b| s.holds_refused_landing(b).unwrap_or(false))
    })
}

/// Each round of the branches of the repository `s` binds that hold a
/// landing the forge refused, as a look of a repository with nothing else
/// in play takes them, once a minute. A round that fails is the
/// branch's alone.
pub fn push_held(s: &Sluice<'_>) {
    let Ok(branches) = s.seams().state.branches() else {
        return;
    };
    for branch in branches {
        if s.holds_refused_landing(&branch).unwrap_or(false) {
            if let Err(e) = s.round(&branch) {
                telemetry::warn(&format!("sluice: warning: {branch}: {e:#}"));
            }
        }
    }
}

/// `sluice step`'s round of `branch`, as the host process runs it between
/// its passes: the remote's one ask, its intake as today, then the round,
/// then what the round sent back of a pull request shown where it stepped,
/// as a pass's are, so a step reads each signer's runs as a pass does,
/// answered as the document `sluice step --json` prints, with what the
/// round said beside it, each warning its intakes met, once each, which the
/// step prints on stderr, and the line a step prints without `--json`.
pub fn step(
    s: &Sluice<'_>,
    pulls: &dyn PullRequests,
    clock: &dyn Clock,
    branch: &str,
) -> Result<serde_json::Value> {
    let mut said: Vec<u8> = Vec::new();
    // Each remote that keeps branches' records asked once, first, its
    // signers' runs among it, as a pass asks it; a refusal is said, and the
    // round reads the remote as last fetched.
    let refused = s.seams().state.refresh().err().map(|e| format!("{e:#}"));
    // Each cause its intake met, which the step prints on stderr,
    // every step.
    let mut warnings: Vec<String> = refused.into_iter().collect();
    warnings.extend(
        crate::intake(pulls, s, clock, branch, false, &mut said)
            .causes
            .iter()
            .map(|c| c.line(branch)),
    );
    let round = s.round(branch)?;
    if round.step == Step::Stepped {
        for c in &crate::settle(pulls, s, clock, branch).causes {
            let line = c.line(branch);
            if !warnings.contains(&line) {
                warnings.push(line);
            }
        }
    }
    exec::tell_abandoned(&mut said, false, &round.released)?;
    preview::tell_dropped(&mut said, false, &round.previews)?;
    exec::tell_releases(&mut said, false, &round.releases)?;
    let outcome = match round.step {
        Step::Stepped => "stepped",
        Step::Busy => "busy",
        Step::Led => "elsewhere",
        Step::Contended => "contended",
        Step::Held => "held",
    };
    let mut document = serde_json::json!({
        "branch": branch,
        "outcome": outcome,
        "released": exec::abandoned_json(&round.released),
        "previews_released": preview::dropped_json(&round.previews),
        "releases": exec::releases_json(&round.releases),
    });
    let line = match &round.held {
        Some(hold) => {
            document["held"] = crate::held_json(hold);
            crate::held_line(branch, hold)
        }
        None => {
            let word = match round.step {
                Step::Stepped => "stepped",
                Step::Busy => "busy: another round holds the lock",
                Step::Led => {
                    "elsewhere: another host runs the branch's queue, and its lease has not passed"
                }
                Step::Contended => "contended: the records moved; nothing done",
                Step::Held => "held",
            };
            format!("{branch}: {word}")
        }
    };
    Ok(serde_json::json!({
        "document": document,
        "said": lines_of(&said),
        "warnings": warnings,
        "line": line,
    }))
}

#[cfg(test)]
mod tests {
    use sluice_core::Sluice;
    use sluice_fakes::Fakes;
    use sluice_seams::{Checkout, RunKind, Tests};

    const POLICY: &str = "[tests]\nrunner = \"fake\"\n\n[checkout]\n\n\
                          [branches.main]\nrequired = [\"#gate\"]\n\n\
                          [preview]\ncommand = \"make preview\"\n";

    /// The release apart from the passes records up a preview whose command
    /// ended well, asked for with no command of sluice run after it.
    #[test]
    fn the_release_records_a_preview_up() {
        let f = Fakes::new();
        f.world.hold_runs(true);
        let rev = f.world.init("main", &[(".config/sluice.toml", POLICY)]);
        let s = Sluice::new(f.seams(), &f.clock);
        let plan = s.preview_plan("main", &rev).unwrap().unwrap();
        let (place, made) = s.make_preview(&plan, None, None).unwrap().unwrap();
        let part = f.tests.hold(RunKind::Session, "main").unwrap().unwrap();
        s.start_preview(&plan, place, part).unwrap();
        f.world.complete_all();

        let released = super::release(&s);
        assert!(released.refused.is_empty(), "{:?}", released.refused);
        let up = f.checkout.previews().unwrap();
        assert_eq!(up.len(), 1);
        assert_eq!(up[0].name, made.name);
        assert!(up[0].up.is_some(), "{up:?}");
    }
}
