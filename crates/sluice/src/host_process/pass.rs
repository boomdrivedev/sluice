//! A pass of one repository: what `sluice run` ran each tick, moved whole
//! into the host process. What the release apart from the passes freed of
//! the abandoned checkouts and unusable previews, the
//! intake, a round of each branch in play, each branch it could not read
//! passed by with its words, and whether the repository has sluice. A
//! step's round and a pass's are one round. A pass asks no remote: a round
//! of it asks only where it acts
//! (`sluice-host-alone-fetches-and-only-when-an-act-asks@6356e2d574f7`).
//!
//! The release runs apart from the pass ([`release`]), so a long release
//! holds no round, and `sluice host` shows its sign of life on a clock of
//! its own beside both, whatever either takes
//! (`a-claim-lapses-only-when-its-holder-shows-no-sign-of-life`).

use std::collections::{BTreeMap, BTreeSet};
use std::sync::atomic::Ordering;

use anyhow::Result;
use serde::{Deserialize, Serialize};
use sluice_core::preview::Dropped;
use sluice_core::records::Submission;
use sluice_core::session::Abandoned;
use sluice_core::{Clock, Lands, Seams, Sluice, Step};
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
    /// The words a remote refused the last ask with, while the refusal
    /// stands.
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

/// What of `branch` may land, as its pull requests say.
struct Landing<'a> {
    pulls: &'a dyn PullRequests,
    seams: Seams<'a>,
    clock: &'a dyn Clock,
    branch: &'a str,
}

impl Lands for Landing<'_> {
    fn withheld(&self, subs: &[&Submission]) -> BTreeMap<u64, String> {
        self.pulls
            .withheld(self.seams, self.clock, self.branch, subs)
    }

    fn sitting_out(&self, subs: &[&Submission]) -> BTreeSet<u64> {
        self.pulls.sitting_out(self.branch, subs)
    }
}

/// One pass of the repository `s` and `host` bind. It reads each remote
/// that keeps branches' records as the last ask of it fetched them, and
/// asks none: a round of it asks the branch's remote only where it acts.
/// It tells first what the release apart from the
/// passes freed since the last, `released`. A branch whose read or round
/// fails is passed by with its words, and the pass goes on to every
/// other (`a-branch-that-cannot-be-read-is-refused-alone`).
#[allow(clippy::too_many_arguments)]
pub fn pass(
    s: &Sluice<'_>,
    host: &dyn exec::Host,
    pulls: &dyn PullRequests,
    clock: &dyn Clock,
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
        // Each pool run that ended signed is recorded before the round
        // reads its claim (`the-leading-host-records-a-pools-signed-result`).
        for line in host.record_pool_ends(s, branch) {
            telemetry::warn(&format!("sluice: {line}"));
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
        let may_land = Landing {
            pulls,
            seams,
            clock,
            branch,
        };
        let ran = s.in_play(branch).and_then(|in_play| match in_play {
            false if held_due(branch) => {
                kept.held.insert(branch.clone(), clock.now());
                s.round_landing(branch, false, &may_land).map(Some)
            }
            false => Ok(None),
            true => s.round_landing(branch, false, &may_land).map(Some),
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

/// The open asks of one repository, as the cloud asked for its previews
/// through a drive's store ([`super::asks`]), and whether an ask of the
/// repository's remote now would be answered.
#[derive(Clone, Copy)]
pub struct Answered<'a> {
    pub asks: &'a super::asks::Asks,
    /// The repository's common folder, as the host's index lists it.
    pub repository: &'a std::path::Path,
    /// No refusal of the repository's remote holds an ask of it back: the
    /// wait after a refused fetch has passed, or none was refused, and no
    /// hold of the remote's host stands. An ask is acted on only then, so
    /// none is declined for a revision the host could not fetch while the
    /// remote's refusal stands in its wait, or the hold of its host.
    pub answered: bool,
}

/// The release `sluice host` runs apart from its passes: each session place
/// whose worktree is gone and each preview nobody can use, released by `s`,
/// each taking its own branch's lock, so a long release holds no round of
/// another branch and no sign of life
/// (`a-claim-lapses-only-when-its-holder-shows-no-sign-of-life`); then each
/// preview read up recorded so, which a preview asked for without `--wait`
/// needs when no command of sluice runs after it. A listing it could not
/// make is said with its words, and the next release tries again. Given
/// the host's `claims`, after the places whose worktree is gone, it drops
/// each claim whose worktree no longer exists, said once on the host's log
/// (`a-worktree-names-its-one-submitter`). Given the repository's open
/// asks, where no refusal of its remote holds an ask back, it then acts on
/// each, as [`super::asks::Asks::act`] gives it.
pub fn release(
    s: &Sluice<'_>,
    asks: Option<Answered<'_>>,
    claims: Option<&super::claims::Claims>,
) -> Released {
    let mut released = Released::default();
    match s.release_abandoned() {
        Ok(abandoned) => released.abandoned = abandoned,
        Err(e) => released.refused.push(format!(
            "releasing the places whose worktree is gone failed: {e:#}"
        )),
    }
    if let Some(claims) = claims {
        match claims.drop_gone() {
            Ok(dropped) => {
                for claim in dropped {
                    super::log(&format!(
                        "sluice host: {}: the claim for {} dropped, its worktree removed",
                        claim.worktree.display(),
                        claim.socket.display()
                    ));
                }
            }
            Err(e) => released.refused.push(format!(
                "dropping the claims whose worktree is gone failed: {e:#}"
            )),
        }
    }
    release_previews(s, &mut released);
    // A problem of this computer alone that nothing tries any more, one that a
    // process before this one left open among them (rule 44c).
    if let Err(e) = s.end_untried() {
        released.refused.push(format!(
            "ending the problems that nothing tries any more failed: {e:#}"
        ));
    }
    if let Some(asks) = asks {
        release_asks(s, asks);
    }
    released
}

/// What the host still does in a repository that left its drive while a
/// preview it made for the cloud's ask stands there: each preview nobody can
/// use released, each read up recorded so, and each open ask acted on, as
/// [`release`] does them. It runs no round, reads no queue and asks no
/// remote, so it finds no new work there.
pub fn release_left(s: &Sluice<'_>, asks: Answered<'_>) -> Released {
    let mut released = Released::default();
    release_previews(s, &mut released);
    release_asks(s, asks);
    released
}

/// Releases each preview nobody can use and records up each read up, into
/// `released`, a listing it could not make among it.
fn release_previews(s: &Sluice<'_>, released: &mut Released) {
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
}

/// Acts on each open ask of the repository `asks` names, where no refusal
/// of its remote holds an ask back: what the release does for the cloud's
/// asks, which a worker runs after its pass.
pub fn release_asks(s: &Sluice<'_>, asks: Answered<'_>) {
    if asks.answered {
        asks.asks.act(s, asks.repository);
    }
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
/// an idle tick reads it with no process started; or, given its open asks,
/// an ask still to be acted on, read from the asks kept and the previews'
/// records. A branch whose records cannot be read counts, as do previews
/// that cannot be listed.
pub fn in_play(s: &Sluice<'_>, asks: Option<(&super::asks::Asks, &std::path::Path)>) -> bool {
    let branches = match s.seams().state.branches() {
        Ok(branches) => branches.iter().any(|b| s.in_play(b).unwrap_or(true)),
        Err(_) => true,
    };
    branches
        || s.previews_in_play().unwrap_or(true)
        || asks.is_some_and(|(asks, repository)| asks.in_play(s, repository))
}

/// The look of the repository `s` binds, as this host's peer, that no
/// worker holds: what an idle tick reads, asking no remote. It reads each
/// pull request this host follows into a branch it does not keep, as each
/// falls due at the host's one bound, so a status and the overview show it
/// as fresh as that bound allows; a read that fails is warned of, and the
/// request shown as last read. Then whether work is in play, read as
/// [`in_play`] reads it with the repository's open `asks`, and whether a
/// branch holds a landing the forge refused, which the look pushes no
/// more than it runs a round: the minute's backstop has the worker's pass
/// round the branch, which pushes it again
/// (`a-read-of-sluice-changes-nothing@0da3064ddbf7`,
/// `rounds-alone-push-a-held-landing-once-a-minute-at-most@a3fb6ab1d08d`).
/// What its remotes refused is the caller's to add, from its binding.
pub fn look(
    s: &Sluice<'_>,
    pulls: &dyn PullRequests,
    clock: &dyn Clock,
    asks: Option<(&super::asks::Asks, &std::path::Path)>,
) -> super::tasks::Looked {
    if let Ok(branches) = pulls.branches(s.seams()) {
        for branch in branches {
            let _ = pulls.across(s.seams(), clock, &branch);
        }
    }
    super::tasks::Looked {
        in_play: in_play(s, asks),
        held: held(s),
        ..super::tasks::Looked::default()
    }
}

/// How often a branch whose one work is a held landing has its round: a
/// minute, the pace of a repository with nothing in
/// play (`rounds-alone-push-a-held-landing-once-a-minute-at-most`).
pub const HELD_EVERY: std::time::Duration = super::IDLE_READ;

/// Whether any branch of the repository holds a landing the forge
/// refused (`a-landing-the-forge-refused-is-held-with-its-words-for-its-submitters`),
/// read from the records alone.
pub fn held(s: &Sluice<'_>) -> bool {
    s.seams().state.branches().is_ok_and(|b| {
        b.iter()
            .any(|b| s.holds_refused_landing(b).unwrap_or(false))
    })
}

/// `sluice step`'s round of `branch`, as the host process runs it between
/// its passes: its intake as today, then the round, which a person or an
/// agent asked for, so it asks the branch's remote first,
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
    // Each cause its intake met, which the step prints on stderr,
    // every step.
    let mut warnings: Vec<String> = Vec::new();
    warnings.extend(
        crate::intake(pulls, s, clock, branch, false, &mut said)
            .causes
            .iter()
            .map(|c| c.line(branch)),
    );
    let may_land = Landing {
        pulls,
        seams: s.seams(),
        clock,
        branch,
    };
    let round = s.round_landing(branch, true, &may_land)?;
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
    // Who leads is nobody, where this host is kept out by its signer alone.
    let untrusted = match round.step {
        Step::Led => s.untrusted(branch)?,
        _ => None,
    };
    let outcome = match round.step {
        Step::Led if untrusted.is_some() => "untrusted",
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
    if let Some(untrusted) = &untrusted {
        document["untrusted"] = untrusted.words().into();
    }
    let line = match (&round.held, &untrusted) {
        (_, Some(untrusted)) => format!("{branch}: untrusted: {}", untrusted.words()),
        (Some(hold), None) => {
            document["held"] = crate::held_json(hold);
            crate::held_line(branch, hold)
        }
        (None, None) => {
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
                          [branches.main]\nrequire = [\"#gate\"]\n\n\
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
        let part = f
            .tests
            .hold(
                RunKind::Session,
                "main",
                &sluice_seams::DeclaredCost::EVEN_SHARE,
            )
            .unwrap()
            .unwrap();
        s.start_preview(&plan, place, part).unwrap();
        f.world.complete_all();

        let released = super::release(&s, None, None);
        assert!(released.refused.is_empty(), "{:?}", released.refused);
        let up = f.checkout.previews().unwrap();
        assert_eq!(up.len(), 1);
        assert_eq!(up[0].name, made.name);
        assert!(up[0].up.is_some(), "{up:?}");
    }

    /// The release drops the claim of a worktree that no longer exists,
    /// naming `removed`, and keeps the claim of one that does.
    #[test]
    fn the_release_drops_the_claim_of_a_gone_worktree() {
        use crate::host_process::claims::tests::{claims, socket, worktree, Fake};
        weir_resident::kit::run(weir_resident::kit::Setup::default(), |kit| async move {
            let (held, stores) = claims(&kit);
            let (w, v) = (worktree(&kit, "change--x"), worktree(&kit, "change--y"));
            let s_ = socket(&kit, "s.sock");
            let kernel = Fake::sent_by(7, &[(&s_, 7)]);
            for top in [&w, &v] {
                held.claim(&kernel, kit.tasks(), top, "change/x", &s_)
                    .await
                    .unwrap();
            }
            std::fs::remove_dir_all(&w).unwrap();
            let releasing = held.clone();
            let released = kit
                .tasks()
                .core(move |_| {
                    let f = Fakes::new();
                    f.world.init("main", &[(".config/sluice.toml", POLICY)]);
                    let s = Sluice::new(f.seams(), &f.clock);
                    super::release(&s, None, Some(&releasing))
                })
                .await;
            assert!(released.refused.is_empty(), "{:?}", released.refused);
            let standing = held.standing(kit.tasks()).await.unwrap();
            assert_eq!(standing.len(), 1);
            assert_eq!(standing[0].worktree, v);
            let read = stores.clone();
            let events = kit
                .tasks()
                .core(move |_| read.host_store().events())
                .await
                .unwrap();
            let (name, args) = events.last().unwrap();
            assert_eq!(name, "v5.WorktreeReleased");
            assert_eq!(args["why"], "removed");
            assert_eq!(args["worktree"], w.to_string_lossy().as_ref());
            stores.shut().await;
        });
    }

    /// The cloud's asks over the fakes, as a test of the release reads
    /// them.
    mod asked {
        use std::path::{Path, PathBuf};
        use std::sync::{Arc, Mutex};

        use chrono::{DateTime, TimeDelta, Utc};
        use sluice_core::ops::{SubmitHead, SubmitRequest};
        use sluice_core::preview::PreviewRefusal;
        use sluice_core::{Seams, Sluice};
        use sluice_events::v8;
        use sluice_fakes::{FakeCheckout, Fakes, StopInRelease};
        use sluice_seams::{Asked, Checkout, RunKind, Tests};
        use sluice_store::drive::{Drive, PreviewAsk};
        use sluice_store::{Event, Previewed};

        use super::POLICY;
        use crate::host_process::asks::{Asks, Find, Open};
        use crate::host_process::pass::{self, Answered};
        use crate::preview::Ran;
        use crate::profiles::Stores;

        const ASKED: &str = "7c9e6679-7425-40de-944b-e07fc1f90ae7";
        /// The id of the event of the ask.
        const REQUEST: &str = "0190b1c2-0060-7c3e-9e21-4f0d6b7c8a91";
        /// The id of the event of its stop.
        const STOP: &str = "0190b1c2-0068-7c3e-9e21-4f0d6b7c8a91";

        fn repository() -> PathBuf {
            PathBuf::from("/r")
        }

        /// Every ask's repository is `/r`, served.
        fn serving() -> Find {
            Find {
                served: Arc::new(|_: &str| Some(repository())),
                cloned: Arc::new(|_: &str| Vec::new()),
            }
        }

        /// The fakes of `main` landed with a preview table, the store of
        /// `d1`, the asks of `/r` over it at a clock a test moves, and each
        /// ask taken.
        struct Asking {
            f: Fakes,
            /// The checkout of `f`, its previews' events in `stores`.
            previewed: Previewed<FakeCheckout>,
            host: PathBuf,
            tasks: weir_resident::tasks::Tasks,
            stores: Arc<Stores>,
            asks: Arc<Asks>,
            now: Arc<Mutex<DateTime<Utc>>>,
            taken: Arc<Mutex<Vec<Open>>>,
        }

        impl Asking {
            fn new(kit: &weir_resident::kit::Kit) -> Asking {
                let f = Fakes::new();
                f.world.hold_runs(true);
                f.world.init("main", &[(".config/sluice.toml", POLICY)]);
                let host = kit.state().join("host");
                std::fs::create_dir_all(&host).unwrap();
                let now = Arc::new(Mutex::new(
                    "2026-12-08T10:00:00Z".parse::<DateTime<Utc>>().unwrap(),
                ));
                let taken = Arc::default();
                Asking::over(f, host, kit.tasks().clone(), now, taken)
            }

            /// What a host process that starts now has.
            fn over(
                f: Fakes,
                host: PathBuf,
                tasks: weir_resident::tasks::Tasks,
                now: Arc<Mutex<DateTime<Utc>>>,
                taken: Arc<Mutex<Vec<Open>>>,
            ) -> Asking {
                let at = now.clone();
                let stores = Arc::new(
                    Stores::new(
                        &host,
                        &tasks,
                        sluice_store::drive::SPOKEN,
                        crate::store_build(),
                    )
                    .clocked(move || *at.lock().unwrap()),
                );
                let at = now.clone();
                let asks = Asks::new(stores.clone(), move || *at.lock().unwrap());
                let took = taken.clone();
                asks.taking_with(
                    Arc::new(move |_, open| took.lock().unwrap().push(open)),
                    Arc::new(|_: &Path| {}),
                );
                let checkout = Fakes::of(f.world.clone()).checkout;
                let on_a_remote = Arc::new(|_: &str| Ok(true));
                Asking {
                    previewed: Previewed::new(checkout, "o/r", stores.clone(), on_a_remote),
                    f,
                    host,
                    tasks,
                    stores,
                    asks,
                    now,
                    taken,
                }
            }

            /// The host process stops, and another starts on what it left.
            fn restarted(self) -> Asking {
                tokio::runtime::Handle::current().block_on(self.stores.shut());
                Asking::over(self.f, self.host, self.tasks, self.now, self.taken)
            }

            /// The host process stops where `at` says in the release that `act`
            /// makes, and another starts.
            fn stopped_in(self, at: StopInRelease, act: impl FnOnce(&Asking)) -> Asking {
                self.f.world.stop_in_release(at);
                let act = std::panic::AssertUnwindSafe(|| act(&self));
                assert!(std::panic::catch_unwind(act).is_err(), "it stops");
                self.restarted()
            }

            fn s(&self) -> Sluice<'_> {
                let seams = Seams {
                    checkout: &self.previewed,
                    ..self.f.seams()
                };
                Sluice::new(seams, &self.f.clock)
            }

            /// The ask `ASKED` of `main`'s tip, its lease ending in two
            /// hours, as the watch of `d1` reads it, stopped at `stop`; its events in
            /// the store.
            fn asked(&self, stop: Option<&str>, started: bool) -> Open {
                let row = PreviewAsk {
                    preview: ASKED.into(),
                    event_id: REQUEST.into(),
                    repository: "o/r".into(),
                    branch: "main".into(),
                    branch_has_remote: true,
                    revision: self.f.world.tip("main").to_string(),
                    host: "hst-21fe31dfa154a261626bf854046fd227".into(),
                    asked_at: "2026-12-08T10:00:00Z".into(),
                    expires_at: "2026-12-08T12:00:00Z".into(),
                    stop_asked_at: stop.map(str::to_owned),
                    stop_event_id: stop.map(|_| STOP.to_owned()),
                    started_at: started.then(|| "2026-12-08T10:00:05Z".to_owned()),
                };
                let mut events = vec![Event::PreviewRequested(v8::PreviewRequested {
                    at: row.asked_at.clone(),
                    branch: row.branch.clone(),
                    branch_has_remote: true,
                    cause: None,
                    event_id: REQUEST.into(),
                    expires_at: row.expires_at.clone(),
                    host: None,
                    preview_id: ASKED.into(),
                    repository: row.repository.clone(),
                    requested_by_member_id: "mbr-3f2b8c1e-5d4a-4c6b-9e7f-1a2b3c4d5e6f".into(),
                    requested_host_id: row.host.clone(),
                    revision: row.revision.clone(),
                })];
                events.extend(stop.map(|at| {
                    Event::PreviewStopRequested(v8::PreviewStopRequested {
                        at: at.into(),
                        branch: row.branch.clone(),
                        branch_has_remote: true,
                        cause: None,
                        event_id: STOP.into(),
                        host: None,
                        preview_id: ASKED.into(),
                        repository: row.repository.clone(),
                        requested_by_member_id: "mbr-3f2b8c1e-5d4a-4c6b-9e7f-1a2b3c4d5e6f".into(),
                    })
                }));
                self.stores.commit(&Drive::named("d1"), events).unwrap();
                self.asks.read(&Drive::named("d1"), vec![row], &serving());
                self.asks.of(&repository())[0].clone()
            }

            /// The release, where an ask of the remote now would be
            /// `answered`.
            fn release(&self, answered: bool) {
                pass::release(
                    &self.s(),
                    Some(Answered {
                        asks: &self.asks,
                        repository: &repository(),
                        answered,
                    }),
                    None,
                );
            }

            fn in_play(&self) -> bool {
                pass::in_play(&self.s(), Some((&self.asks, &repository())))
            }

            /// Whether an ask is still to be acted on, beside what else of
            /// the repository is in play: a preview whose command runs is.
            fn ask_in_play(&self) -> bool {
                self.asks.in_play(&self.s(), &repository())
            }

            fn taken(&self) -> usize {
                self.taken.lock().unwrap().len()
            }

            /// The events of `d1`'s store that this host wrote, and not the
            /// cloud.
            fn events(&self) -> Vec<(String, serde_json::Value)> {
                let events = self.stores.events(&Drive::named("d1")).unwrap();
                let ours = events.into_iter().filter(|(_, e)| !e["host"].is_null());
                ours.collect()
            }

            /// `act`, while `d1`'s store takes no event: a file lies where its
            /// folder goes.
            fn refusing(&self, act: impl FnOnce()) {
                let shut = || tokio::runtime::Handle::current().block_on(self.stores.shut());
                self.stores.events(&Drive::named("d1")).unwrap();
                let folder = self.stores.folder(&Drive::named("d1"));
                let aside = folder.with_extension("aside");
                shut();
                std::fs::rename(&folder, &aside).unwrap();
                std::fs::write(&folder, "no folder").unwrap();
                act();
                shut();
                std::fs::remove_file(&folder).unwrap();
                std::fs::rename(&aside, &folder).unwrap();
            }

            /// The reason and the cause of each end that this host wrote.
            fn ends(&self) -> Vec<(String, Option<String>)> {
                let ends = self.events().into_iter();
                ends.filter(|(name, _)| name == "v8.PreviewEnded")
                    .map(|(_, e)| {
                        let of = |field: &str| e[field].as_str().map(str::to_owned);
                        (of("reason").unwrap(), of("cause"))
                    })
                    .collect()
            }

            fn names(&self) -> Vec<String> {
                self.events().into_iter().map(|(name, _)| name).collect()
            }

            /// The preview of `main`'s tip made for the ask, its command
            /// started where `starts`: its name.
            fn made(&self, starts: bool) -> String {
                let asked = Asked {
                    preview: ASKED.into(),
                    lease: "2026-12-08T12:00:00Z".into(),
                };
                self.made_for(Some(asked), starts)
            }

            /// [`Asking::made`] for `asked`, or for a caller.
            fn made_for(&self, asked: Option<Asked>, starts: bool) -> String {
                let s = self.s();
                let plan = s
                    .preview_plan("main", &self.f.world.tip("main"))
                    .unwrap()
                    .unwrap();
                let (place, made) = s
                    .make_preview(&plan, Some("d1"), asked.as_ref())
                    .unwrap()
                    .unwrap();
                if starts {
                    let part = self
                        .f
                        .tests
                        .hold(
                            RunKind::Session,
                            "main",
                            &sluice_seams::DeclaredCost::EVEN_SHARE,
                        )
                        .unwrap()
                        .unwrap();
                    s.start_preview(&plan, place, part).unwrap();
                }
                made.name
            }

            fn previews(&self) -> usize {
                self.f.checkout.previews().unwrap().len()
            }

            fn at(&self, hours: i64) {
                *self.now.lock().unwrap() =
                    "2026-12-08T10:00:00Z".parse::<DateTime<Utc>>().unwrap()
                        + TimeDelta::hours(hours);
            }
        }

        fn in_kit(test: impl FnOnce(Asking) + Send + 'static) {
            crate::in_kit(move |kit, _| {
                let asking = Asking::new(&kit);
                let stores = asking.stores.clone();
                test(asking);
                drop(stores);
            })
        }

        /// An open ask not taken is work in play for its repository, read
        /// with no process started.
        #[test]
        fn an_open_ask_is_in_play() {
            in_kit(|a| {
                assert!(!a.in_play());
                a.asked(None, false);
                assert!(a.in_play());
                assert!(!pass::in_play(&a.s(), None), "no ask without the asks");
            })
        }

        /// The release takes an ask not taken, on one call: while it runs,
        /// a second release takes nothing and the ask is not in play.
        #[test]
        fn the_release_takes_an_ask() {
            in_kit(|a| {
                let open = a.asked(None, false);
                a.release(true);
                assert_eq!(a.taken(), 1);
                assert_eq!(a.taken.lock().unwrap()[0], open);
                assert!(!a.in_play(), "its call runs");
                a.release(true);
                assert_eq!(a.taken(), 1, "one call at a time for each ask");
                a.asks.answered(
                    &repository(),
                    &open,
                    Ok(Ran {
                        code: 0,
                        refused: None,
                    }),
                );
                assert!(a.names().is_empty());
            })
        }

        /// A refusal of `sluice preview` commits the ask's decline with
        /// its words, and the ask is answered.
        #[test]
        fn the_release_declines_a_refused_ask() {
            in_kit(|a| {
                let open = a.asked(None, false);
                a.release(true);
                let words =
                    "main has not landed d00d000: only what a branch has landed is previewed";
                a.asks.answered(
                    &repository(),
                    &open,
                    Ok(Ran {
                        code: 2,
                        refused: Some((PreviewRefusal::NotLanded, words.into())),
                    }),
                );
                let events = a.events();
                assert_eq!(events.len(), 1);
                assert_eq!(events[0].0, "v8.PreviewDeclined");
                assert_eq!(events[0].1["error_message"], words);
                assert_eq!(events[0].1["preview_id"], ASKED);
                assert!(a.asks.of(&repository()).is_empty());
                a.release(true);
                assert_eq!(a.taken(), 1, "a declined ask is taken no more");
            })
        }

        /// A failure that is no refusal declines nothing, and the ask is
        /// taken again at the next pass.
        #[test]
        fn a_failure_that_is_no_refusal_is_taken_again() {
            in_kit(|a| {
                let open = a.asked(None, false);
                a.release(true);
                a.asks
                    .answered(&repository(), &open, Err("git worktree add failed".into()));
                assert!(a.names().is_empty());
                assert!(a.in_play());
                a.release(true);
                assert_eq!(a.taken(), 2);
            })
        }

        /// Where the pass's remote ask failed, no ask is acted on.
        #[test]
        fn asks_wait_while_the_remote_ask_failed() {
            in_kit(|a| {
                a.asked(None, false);
                a.release(false);
                assert_eq!(a.taken(), 0);
                assert!(a.in_play(), "the ask waits for the next pass");
            })
        }

        /// A stop of an ask whose preview's command started releases it, as
        /// `sluice release` does.
        #[test]
        fn the_release_stops_an_asked_preview() {
            in_kit(|a| {
                a.made(true);
                a.asked(Some("2026-12-08T10:30:00Z"), true);
                assert!(a.in_play());
                a.release(true);
                assert_eq!(a.previews(), 0);
                assert_eq!(a.taken(), 0);
                assert!(a.asks.of(&repository()).is_empty());
            })
        }

        /// A stop of an ask whose preview never started ends the ask,
        /// `stopped`, and lets go a record made for it; nothing is taken.
        #[test]
        fn the_release_ends_a_stop_of_a_preview_never_started() {
            in_kit(|a| {
                a.asked(Some("2026-12-08T10:30:00Z"), false);
                a.release(true);
                assert_eq!(a.taken(), 0);
                let events = a.events();
                assert_eq!(events.len(), 1);
                assert_eq!(events[0].0, "v8.PreviewEnded");
                assert_eq!(events[0].1["reason"], "stopped");
                assert_eq!(events[0].1["cause"], STOP);
                assert_eq!(events[0].1["preview_id"], ASKED);
                assert!(!a.in_play());
            });
            in_kit(|a| {
                a.made(false);
                a.asked(Some("2026-12-08T10:30:00Z"), false);
                a.release(true);
                assert_eq!(a.previews(), 0, "the waiting preview is let go");
                assert_eq!(a.names(), ["v8.PreviewEnded"]);
            })
        }

        /// A member's preview that still waits for room, and that a person lets
        /// go, ends its ask, which would start it again.
        #[test]
        fn a_waiting_preview_that_a_person_lets_go_is_not_taken_again() {
            in_kit(|a| {
                let name = a.made(false);
                a.asked(None, false);
                assert!(a.s().release_preview(&name).unwrap());
                a.release(true);
                assert_eq!(a.taken(), 0);
                assert_eq!(a.names(), ["v8.PreviewEnded"]);
                assert_eq!(a.ends(), [("stopped".into(), None)]);
                assert!(!a.in_play());
            })
        }

        /// So does one whose release failed, and whose failure the person then
        /// accepts.
        #[test]
        fn a_waiting_preview_whose_failed_release_is_accepted_is_not_taken_again() {
            in_kit(|a| {
                let name = a.made(false);
                a.asked(None, false);
                a.f.world
                    .place_release_fails(&name, Some("a container stays"));
                a.s().release_preview(&name).unwrap_err();
                assert!(a.names().is_empty(), "a release that fails ends nothing");
                assert!(a.s().accept_preview(&name, "operator").unwrap());
                a.release(true);
                assert_eq!(a.taken(), 0);
                assert_eq!(a.names(), ["v8.PreviewEnded"]);
                assert_eq!(a.ends(), [("cleanup_waived".into(), None)]);
                assert!(!a.in_play());
            })
        }

        /// A preview made for an ask is released once its lease's end has
        /// passed.
        #[test]
        fn the_release_ends_a_preview_at_its_lease() {
            in_kit(|a| {
                a.made(true);
                a.asked(None, true);
                assert!(!a.ask_in_play(), "up within its lease");
                a.at(2);
                assert!(a.ask_in_play());
                a.release(true);
                assert_eq!(a.previews(), 0);
            })
        }

        /// What the host still does in a repository that left its drive:
        /// it records the ask's preview up, leaves it standing within its
        /// lease, and releases it at the lease's end or at its stop, while
        /// a submission queued there gets no round.
        #[test]
        fn the_release_of_a_repository_that_left_ends_its_asked_preview_alone() {
            for stop in [None, Some("2026-12-08T10:30:00Z")] {
                in_kit(move |a| {
                    let tip = a.f.world.tip("main");
                    let head = a.f.world.work(&tip, &[("a.txt", Some("a"))]);
                    a.f.world.session("feat", "agent", &head);
                    let asked = SubmitRequest {
                        head: SubmitHead::Worktree("feat".into()),
                        branch: "main".into(),
                        after: Vec::new(),
                        priority: 0,
                        subject: None,
                        trace: None,
                        drive: None,
                    };
                    a.s().submit(&asked).unwrap().unwrap();
                    a.made(true);
                    a.f.world.complete_all();
                    a.asked(None, true);
                    let left = || {
                        let released = pass::release_left(
                            &a.s(),
                            Answered {
                                asks: &a.asks,
                                repository: &repository(),
                                answered: true,
                            },
                        );
                        assert!(released.is_empty(), "{released:?}");
                    };
                    left();
                    let standing = a.f.checkout.previews().unwrap();
                    assert_eq!(standing.len(), 1);
                    assert!(standing[0].up.is_some(), "{standing:?}");

                    match stop {
                        Some(_) => drop(a.asked(stop, true)),
                        None => a.at(2),
                    }
                    left();
                    assert_eq!(a.previews(), 0);
                    assert!(a.asks.of(&repository()).is_empty());
                    assert_eq!(a.taken(), 0);
                    assert!(a.s().in_play("main").unwrap(), "its submission waits");
                    assert!(a.f.checkout.made().unwrap().is_empty(), "a round ran");
                })
            }
        }

        /// A start and a ready that the store refused, or that the host
        /// stopped before, are written at the next pass, once each, while the
        /// preview stands; and nothing is in play after.
        #[test]
        fn each_pass_writes_what_the_store_lacks_of_a_standing_preview() {
            in_kit(|a| {
                a.asked(None, true);
                a.refusing(|| drop(a.made(true)));
                assert!(a.names().is_empty());
                a.release(true);
                assert_eq!(a.names(), ["v8.PreviewStarted"]);

                a.f.world.complete_all();
                a.refusing(|| assert_eq!(a.s().record_previews_up().unwrap().len(), 1));
                assert_eq!(a.names(), ["v8.PreviewStarted"]);
                assert!(a.in_play());
                a.release(true);
                a.release(true);
                assert_eq!(a.names(), ["v8.PreviewStarted", "v8.PreviewReady"]);
                assert!(!a.in_play());
            });
            in_kit(|a| {
                a.asked(None, true);
                let name = a.made(true);
                a.f.world.complete_all();
                // The record says up, and the host stops there.
                let up = a.f.checkout.preview_up(&name, "2026-12-08T10:01:00Z");
                assert!(up.unwrap());
                let a = a.restarted();
                assert!(a.in_play());
                a.release(true);
                assert_eq!(a.names(), ["v8.PreviewStarted", "v8.PreviewReady"]);
                assert_eq!(a.previews(), 1);
            })
        }

        /// The end of a caller's preview, which no ask follows, is written at
        /// the next pass where the store refused it, though another host
        /// process makes that pass; and so are its start and its ready that
        /// the store lacks too.
        #[test]
        fn a_callers_refused_end_is_written_after_a_restart() {
            in_kit(|a| {
                let mut name = String::new();
                a.refusing(|| {
                    name = a.made_for(None, true);
                    a.f.world.complete_all();
                    a.s().record_previews_up().unwrap();
                    assert!(a.s().release_preview(&name).unwrap());
                });
                assert_eq!(a.previews(), 0);
                let a = a.restarted();
                assert!(a.in_play());
                a.release(true);
                a.release(true);
                let whole = ["v8.PreviewStarted", "v8.PreviewReady", "v8.PreviewEnded"];
                assert_eq!(a.names(), whole);
                assert_eq!(a.ends(), [("stopped".into(), None)]);
                assert!(!a.in_play());
            })
        }

        /// A preview whose release the host stopped in ends for the reason
        /// that the release had, wherever it stopped, and once.
        #[test]
        fn a_release_that_the_host_stopped_in_keeps_its_reason() {
            use StopInRelease::{Checkout, Record, Run};
            for at in [Run, Checkout, Record] {
                for (stop, hours, reason, cause) in [
                    (None, 0, "stopped", None),
                    (None, 2, "expired", Some(REQUEST)),
                    (Some("2026-12-08T10:30:00Z"), 0, "stopped", Some(STOP)),
                ] {
                    in_kit(move |a| {
                        let name = a.made(true);
                        a.at(hours);
                        a.asked(stop, true);
                        let a = a.stopped_in(at, |a| match cause {
                            None => drop(a.s().release_preview(&name)),
                            Some(_) => a.release(true),
                        });
                        a.asked(stop, true);
                        a.release(true);
                        a.release(true);
                        let ends = [(reason.into(), cause.map(str::to_owned))];
                        assert_eq!(a.ends(), ends, "stopped at {at:?}");
                        assert_eq!((a.previews(), a.taken()), (0, 0), "{at:?}");
                    })
                }
            }
        }

        /// What a failed command said last holds no part of a secret, wherever
        /// the secret opened: a token that a cut would split, a private key
        /// whose first line is further back than what is shown, and one whose
        /// first line is further back than what sluice keeps of a log.
        #[test]
        fn a_failed_previews_words_hold_no_part_of_a_secret() {
            let token = "ghp_a1B2c3D4e5F6g7H8i9J0k1L2m3N4o5P6q7R8";
            let wide = "\u{6f22}".repeat(1310);
            let pad = "x".repeat(4000 - 30 - wide.len() - 15);
            let split = format!("{token} {wide}{pad}\nno such file\n");
            let key = |lines: usize| {
                let body = "qX9+/tR4+/".repeat(6);
                let body = format!("{body}\n").repeat(lines);
                format!(
                    "-----BEGIN RSA PRIVATE KEY-----\n{body}-----END RSA PRIVATE KEY-----\n\
                     no such file\n"
                )
            };
            for output in [split, key(100), key(2000)] {
                in_kit(move |a| {
                    a.f.world.preview_fails(true);
                    a.f.world.preview_prints(&output);
                    a.made(true);
                    a.f.world.complete_all();
                    a.release(true);
                    let events = a.events();
                    let words = events[1].1["error_message"].as_str().unwrap();
                    assert!(words.contains("no such file"), "{words}");
                    assert!(!words.contains("o5P6q7R8"), "{words}");
                    assert!(!words.contains("qX9") && !words.contains("tR4"), "{words}");
                    assert!(words.contains("<secret>") || words.contains(" more)"));
                })
            }
        }

        /// A release that somebody asked for and that the host stopped in, once
        /// its command had ended, is finished by the next pass, though the
        /// preview's own command still reads as passed; an accepted failure
        /// with nothing run.
        #[test]
        fn a_stopped_release_of_a_preview_that_is_up_is_finished() {
            for (waives, reason) in [(false, "stopped"), (true, "cleanup_waived")] {
                in_kit(move |a| {
                    let name = a.made(true);
                    a.f.world.complete_all();
                    a.release(true);
                    assert!(!a.in_play(), "it is up");
                    let a = a.stopped_in(StopInRelease::Command, |a| match waives {
                        true => drop(a.s().accept_preview(&name, "operator")),
                        false => drop(a.s().release_preview(&name)),
                    });
                    assert!(a.in_play());
                    let tried = a.f.world.release_attempts().len();
                    a.release(true);
                    assert_eq!(a.previews(), 0);
                    assert_eq!(a.ends(), [(reason.into(), None)]);
                    let again = a.f.world.release_attempts().len() - tried;
                    assert_eq!(again, usize::from(!waives));
                    assert!(!a.in_play());
                })
            }
        }

        /// A release that goes on now is no stopped one: a pass meanwhile
        /// leaves the preview to it.
        #[test]
        fn a_pass_leaves_a_release_that_goes_on() {
            in_kit(|a| {
                let name = a.made(true);
                a.f.world.complete_all();
                a.release(true);
                let checkout = Fakes::of(a.f.world.clone()).checkout;
                let on_a_remote = Arc::new(|_: &str| Ok(true));
                let other = Previewed::new(checkout, "o/r", a.stores.clone(), on_a_remote);
                let f = Fakes::of(a.f.world.clone());
                let world = a.f.world.clone();
                let once = std::sync::atomic::AtomicBool::new(true);
                world.in_preview_release(Arc::new(move || {
                    if once.swap(false, std::sync::atomic::Ordering::Relaxed) {
                        let seams = Seams {
                            checkout: &other,
                            ..f.seams()
                        };
                        let s = Sluice::new(seams, &f.clock);
                        assert!(!s.previews_in_play().unwrap());
                        s.release_unusable_previews().unwrap();
                    }
                }));
                assert!(a.s().release_preview(&name).unwrap());
                assert_eq!(a.f.world.release_attempts().len(), 1);
                assert_eq!(a.ends(), [("stopped".into(), None)]);
            })
        }

        /// A release whose checkout can't be removed keeps its reason: once it
        /// can, the next pass ends the preview for it.
        #[test]
        fn a_release_whose_checkout_stays_keeps_its_reason() {
            for (stop, hours, reason, cause) in [
                (None, 0, "stopped", None),
                (None, 2, "expired", Some(REQUEST)),
                (Some("2026-12-08T10:30:00Z"), 0, "stopped", Some(STOP)),
            ] {
                in_kit(move |a| {
                    let name = a.made(true);
                    a.at(hours);
                    a.asked(stop, true);
                    a.f.world.lock_preview_checkout(&name, true);
                    match cause {
                        None => assert!(a.s().release_preview(&name).is_err()),
                        Some(_) => a.release(true),
                    }
                    assert_eq!(a.ends(), []);
                    a.f.world.lock_preview_checkout(&name, false);
                    a.release(true);
                    a.release(true);
                    assert_eq!(a.ends(), [(reason.into(), cause.map(str::to_owned))]);
                    assert_eq!(a.previews(), 0);
                })
            }
        }

        /// A store that refuses each write is tried again after a wait that
        /// grows to ten minutes, and the repository is in play only then; an
        /// event is written once the store takes it.
        #[test]
        fn a_store_that_always_refuses_is_tried_after_a_growing_wait() {
            in_kit(|a| {
                let name = a.made(true);
                a.f.world.complete_all();
                a.release(true);
                let start = *a.now.lock().unwrap();
                let at = |second: i64| {
                    *a.now.lock().unwrap() = start + TimeDelta::seconds(second);
                };
                let mut tried = Vec::new();
                a.refusing(|| {
                    assert!(a.s().release_preview(&name).unwrap());
                    for second in 0..4000 {
                        at(second);
                        if a.in_play() {
                            tried.push(second);
                            a.release(true);
                        }
                    }
                });
                assert_eq!(tried[0], 0, "at the next pass");
                let waits: Vec<i64> = tried.windows(2).map(|w| w[1] - w[0]).collect();
                assert!(waits.windows(2).all(|w| w[0] <= w[1]), "{waits:?}");
                assert_eq!(waits.last(), Some(&600), "{waits:?}");
                assert!(tried.len() < 15, "{tried:?}");
                assert_eq!(a.ends(), []);
                at(4000 + 600);
                assert!(a.in_play());
                a.release(true);
                assert_eq!(a.ends(), [("stopped".into(), None)]);
                assert!(!a.in_play());
            })
        }

        /// An ask is taken only while the store holds it open: a copy of it
        /// read before its preview started and was released starts nothing.
        #[test]
        fn an_ask_that_ended_since_it_was_read_is_not_taken() {
            in_kit(|a| {
                let open = a.asked(None, false);
                a.release(true);
                assert_eq!(a.taken(), 1);
                let name = a.made(true);
                let ran = Ran {
                    code: 0,
                    refused: None,
                };
                a.asks.answered(&repository(), &open, Ok(ran));
                assert!(a.s().release_preview(&name).unwrap());
                assert_eq!(a.ends().len(), 1);
                a.release(true);
                assert_eq!(a.taken(), 1, "it is not taken again");
                assert!(a.asks.of(&repository()).is_empty());
            })
        }

        /// An ask whose lease ended before it was taken makes nothing and
        /// has no event.
        #[test]
        fn a_lease_ended_before_the_ask_was_taken_makes_nothing() {
            in_kit(|a| {
                a.at(3);
                a.asked(None, false);
                assert!(!a.in_play());
                a.release(true);
                assert_eq!((a.taken(), a.previews()), (0, 0));
                assert!(a.names().is_empty());
            })
        }

        /// A stop that names a preview a caller made ends nothing.
        #[test]
        fn a_stop_of_a_callers_preview_ends_nothing() {
            in_kit(|a| {
                let s = a.s();
                let plan = s
                    .preview_plan("main", &a.f.world.tip("main"))
                    .unwrap()
                    .unwrap();
                let (place, made) = s.make_preview(&plan, None, None).unwrap().unwrap();
                let part =
                    a.f.tests
                        .hold(
                            RunKind::Session,
                            "main",
                            &sluice_seams::DeclaredCost::EVEN_SHARE,
                        )
                        .unwrap()
                        .unwrap();
                s.start_preview(&plan, place, part).unwrap();
                let row = PreviewAsk {
                    preview: made.id.clone().unwrap(),
                    event_id: REQUEST.into(),
                    repository: "o/r".into(),
                    branch: "main".into(),
                    branch_has_remote: true,
                    revision: made.revision.to_string(),
                    host: "hst-21fe31dfa154a261626bf854046fd227".into(),
                    asked_at: "2026-12-08T10:00:00Z".into(),
                    expires_at: "2026-12-08T12:00:00Z".into(),
                    stop_asked_at: Some("2026-12-08T10:30:00Z".into()),
                    stop_event_id: Some(STOP.into()),
                    started_at: None,
                };
                a.asks.read(&Drive::named("d1"), vec![row], &serving());
                assert!(!a.ask_in_play());
                a.release(true);
                assert_eq!(a.previews(), 1, "the caller's preview stands");
                assert!(a.names().is_empty());
            })
        }

        /// A release that fails at a stop holds the preview with its
        /// failure, and is not run again.
        #[test]
        fn a_failed_release_at_a_stop_is_not_run_again() {
            in_kit(|a| {
                let name = a.made(true);
                a.asked(Some("2026-12-08T10:30:00Z"), true);
                a.f.world
                    .place_release_fails(&name, Some("the release exited 1"));
                a.release(true);
                let held = a.f.checkout.previews().unwrap();
                assert!(held[0].release_failed.is_some(), "{held:?}");
                assert!(!a.ask_in_play());
                a.f.world.place_release_fails(&name, None);
                a.release(true);
                assert_eq!(a.previews(), 1, "its release is not run again");
                assert_eq!(a.names(), ["v8.PreviewStarted"], "it did not end");
            })
        }

        /// A preview whose stop is asked ends `stopped` by that ask, though
        /// its lease ended too before the release; one whose lease alone ended
        /// ends `expired`, by the ask that gave the lease.
        #[test]
        fn a_stop_is_why_a_preview_ends_though_its_lease_ended_too() {
            for (stop, reason, cause) in [
                (Some("2026-12-08T10:30:00Z"), "stopped", STOP),
                (None, "expired", REQUEST),
            ] {
                in_kit(move |a| {
                    a.made(true);
                    a.asked(stop, true);
                    a.at(2);
                    a.release(true);
                    assert_eq!(a.ends(), [(reason.into(), Some(cause.into()))]);
                })
            }
        }

        /// The end of an ask's preview that the store refused is written at
        /// the next pass, for the reason that it had, and the preview is not
        /// started again under the ask that is still open.
        #[test]
        fn a_refused_end_is_written_at_the_next_pass() {
            in_kit(|a| {
                let name = a.made(true);
                a.asked(None, true);
                a.refusing(|| assert!(a.s().release_preview(&name).unwrap()));
                assert_eq!(a.previews(), 0);
                assert_eq!(a.ends(), []);
                assert!(a.in_play());
                a.release(true);
                a.asked(None, true);
                a.release(true);
                assert_eq!(a.taken(), 0);
                assert_eq!(a.ends(), [("stopped".into(), None)], "once");
            });
            in_kit(|a| {
                a.f.world.preview_fails(true);
                a.made(true);
                a.asked(None, true);
                a.f.world.complete_all();
                a.refusing(|| drop(a.s().release_unusable_previews().unwrap()));
                assert_eq!(a.ends(), []);
                a.release(true);
                assert_eq!(a.taken(), 0);
                assert_eq!(a.ends(), [("command_failed".into(), None)]);
            })
        }

        /// A preview that started, and that a host process which ended let go
        /// with no end in the store, is ended by the next one, never started
        /// again: by its stop, or its lease's end, or else with the host.
        #[test]
        fn a_started_preview_with_no_record_is_ended_and_not_taken() {
            for (stop, hours, reason, cause) in [
                (None, 0, "host_restarted", None),
                (None, 3, "expired", Some(REQUEST)),
                (Some("2026-12-08T10:30:00Z"), 0, "stopped", Some(STOP)),
            ] {
                in_kit(move |a| {
                    a.at(hours);
                    a.asked(stop, true);
                    assert!(a.ask_in_play());
                    a.release(true);
                    assert_eq!(a.taken(), 0);
                    assert_eq!(a.ends(), [(reason.into(), cause.map(str::to_owned))]);
                    assert!(a.asks.of(&repository()).is_empty());
                })
            }
        }
    }
}
