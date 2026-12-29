//! Previews: a running copy of a revision a branch has landed, made by
//! sluice at its caller's asking and released only at its caller's asking,
//! or here when nobody can use it. A preview decides nothing: its command
//! is never recorded as a run, read by a gate, or waited on by a submission
//! (`a-preview-is-made-only-at-a-landed-revision-and-decides-nothing`).
//!
//! What a preview is brought up with (`[preview]`, `[checkout]`, `[tests]`)
//! is read from the previewed revision, since it describes that revision's
//! stack; what its command may use and reach (`[executor]` and the time
//! limit) from the branch's current revision, since trust is the branch's
//! now (`a-branchs-gate-is-read-from-its-current-revision`). Its state is
//! read from its record and its run every time, never kept.

use anyhow::Result;
use sluice_seams::{
    Asked, GoneRelease, Limits, Part, Place, PreviewEnd, PreviewPlace, Progress, Rev, RunHandle,
    RunReport, RunRequest,
};

use crate::policy::{Policy, Preview};
use crate::release::Releasing;
use crate::{Sluice, OUTPUT};

/// The names of a preview begin so.
pub const PREVIEW: &str = "preview/";

/// How much of a failed command's output a preview keeps.
const KEPT: usize = 4000;

/// What a preview of one revision is held to.
#[derive(Clone, Debug)]
pub struct PreviewPlan {
    pub branch: String,
    pub revision: Rev,
    /// The policy of the previewed revision.
    pub policy: Policy,
    pub preview: Preview,
    /// `[executor]` of the branch's current revision.
    pub limits: Limits,
    /// `[preview] timeout`, else the branch's time limit.
    pub timeout: Option<std::time::Duration>,
}

/// Why no preview of a revision is made.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum PreviewRefusal {
    /// The revision named is no commit here.
    NoRevision,
    NoBranch,
    /// The branch's revision names no `[branches]` table for it.
    NotManaged,
    /// The revision is not in the branch's history.
    NotLanded,
    /// The previewed revision's policy has no `[preview]` table.
    NoTable,
    /// For the cloud's ask: a preview of the revision stands on the host
    /// under another id, by its name, whatever its state. One revision has
    /// one preview on a host, and the ask's id is in its events, so the ask
    /// is declined and the preview left as it is.
    Standing(String),
    /// An address of `[preview]` names a port `[checkout]` does not list:
    /// the words that name it. Refused before anything is made.
    UnlistedPort(String),
}

/// How the release of a preview made for the cloud's ask went.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum AskRelease {
    /// Released, as `sluice release` releases it.
    Released,
    /// A round holds its branch, or the branch cannot be read: left to a
    /// later pass.
    Left,
    /// No preview of that name holds a lease: nothing was released.
    NotAsked,
}

/// A preview's state, read from its record and its run.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum PreviewState {
    /// Its command waits for room in the host's bound.
    Waiting,
    /// Its command runs.
    Starting,
    /// Its command exited 0.
    Up,
    /// Its command failed, timed out or was lost: what it printed.
    Failed(String),
}

impl PreviewState {
    pub fn word(&self) -> &'static str {
        match self {
            PreviewState::Waiting => "waiting",
            PreviewState::Starting => "starting",
            PreviewState::Up => "up",
            PreviewState::Failed(_) => "failed",
        }
    }
}

/// A preview with its state.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct PreviewView {
    pub place: PreviewPlace,
    pub state: PreviewState,
}

/// A preview released here because nobody can use it.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Dropped {
    pub name: String,
    pub branch: String,
    /// Its command failed: what it printed. `None`: its checkout was
    /// gone, and it was freed.
    pub failed: Option<String>,
    /// Its checkout was gone: whether the release its run stored ran, once,
    /// and how it failed; it was freed whatever it did
    /// (`a-place-whose-working-copy-is-gone-is-released-once-and-freed`).
    pub gone: Option<GoneRelease>,
    /// The release failed, and how.
    pub error: Option<String>,
    /// The release failed on the last try it is given, and the preview is
    /// held until it is released by name
    /// (`a-failed-release-holds-its-place-and-never-its-branch`).
    pub held: bool,
}

/// Who waived a cleanup that a stopped process left unfinished: only a person
/// waives one, by hand, and the preview's record does not say who.
const BY_HAND: &str = "operator";

impl Sluice<'_> {
    /// A preview's name: its revision's first twelve characters.
    pub fn preview_name(revision: &Rev) -> String {
        format!(
            "{PREVIEW}{}",
            &revision.as_str()[..revision.as_str().len().min(12)]
        )
    }

    /// What a preview of `revision` through `branch` is held to, or why
    /// there is none: a revision the branch has not landed has none.
    pub fn preview_plan(
        &self,
        branch: &str,
        revision: &Rev,
    ) -> Result<Result<PreviewPlan, PreviewRefusal>> {
        let Some(tip) = self.seams.branch.fetch(branch)? else {
            return Ok(Err(PreviewRefusal::NoBranch));
        };
        let Some(rules) = self.rules_in_force(branch, &tip)? else {
            return Ok(Err(PreviewRefusal::NotManaged));
        };
        if !self.seams.branch.contains(&tip, revision)? {
            return Ok(Err(PreviewRefusal::NotLanded));
        }
        let current = self
            .policy_at(&tip)?
            .expect("a branch with a gate has a policy");
        let Some(policy) = self.policy_at(revision)? else {
            return Ok(Err(PreviewRefusal::NoTable));
        };
        let Some(preview) = policy.preview.clone() else {
            return Ok(Err(PreviewRefusal::NoTable));
        };
        Ok(Ok(PreviewPlan {
            branch: branch.into(),
            revision: revision.clone(),
            timeout: preview.timeout.or(rules.timeout),
            preview,
            policy,
            limits: current.limits,
        }))
    }

    /// The preview of `revision` on this host, if there is one: one
    /// revision has one preview on the host, whichever branch asked.
    pub fn preview_of(&self, revision: &Rev) -> Result<Option<PreviewPlace>> {
        let name = Sluice::preview_name(revision);
        Ok(self
            .seams
            .checkout
            .previews()?
            .into_iter()
            .find(|p| p.name == name))
    }

    /// Make the preview `plan` names, of the drive `drive` its caller
    /// named, or give back the one there is, with its place and the drive
    /// it was made with (`a-previews-drive-is-the-one-its-caller-names`).
    /// For `asked`, the cloud's ask, the preview is made under the ask's id
    /// with its lease, and a preview of the revision that stands under
    /// another id refuses it, [`PreviewRefusal::Standing`]; a caller's
    /// asking is given the preview that stands, whatever made it. An
    /// address naming a port the checkout does not list refuses it,
    /// [`PreviewRefusal::UnlistedPort`].
    pub fn make_preview(
        &self,
        plan: &PreviewPlan,
        drive: Option<&str>,
        asked: Option<&Asked>,
    ) -> Result<Result<(Place, PreviewPlace), PreviewRefusal>> {
        if let Some(asked) = asked {
            if let Some(standing) = self.preview_of(&plan.revision)? {
                if standing.id.as_deref() != Some(asked.preview.as_str()) {
                    return Ok(Err(PreviewRefusal::Standing(standing.name)));
                }
            }
        }
        let made = self.seams.checkout.preview(
            &Sluice::preview_name(&plan.revision),
            &plan.revision,
            &plan.branch,
            drive,
            asked,
            &plan.policy.checkout,
            &plan.preview.addresses,
            &self.now(),
        );
        match made {
            Ok(made) => Ok(Ok(made)),
            Err(e) => match e.downcast_ref::<sluice_seams::UnlistedPort>() {
                Some(unlisted) => Ok(Err(PreviewRefusal::UnlistedPort(unlisted.0.clone()))),
                None => Err(e),
            },
        }
    }

    /// Release the preview `name` made for the cloud's ask, at `end`, its
    /// stop or its lease's end, as `sluice release` releases a preview: only
    /// one whose record holds a lease, so no stop ends a caller's preview
    /// (`sluice-starts-a-preview-only-at-the-clouds-asking`). It takes its
    /// branch's lock, never waiting for it, and leaves a preview whose
    /// branch a round holds to a later pass. A release that fails is an
    /// error, and the profile keeps the preview held with its failure.
    pub fn release_asked(&self, name: &str, end: PreviewEnd) -> Result<AskRelease> {
        let Some(p) = self
            .seams
            .checkout
            .previews()?
            .into_iter()
            .find(|p| p.name == name && p.lease.is_some())
        else {
            return Ok(AskRelease::NotAsked);
        };
        let Some(_lock) = self.release_lock(&p.branch, false) else {
            return Ok(AskRelease::Left);
        };
        let retries = self.release_retries(&p.branch);
        match self.seams.checkout.release_preview(name, end, retries)? {
            true => Ok(AskRelease::Released),
            false => Ok(AskRelease::NotAsked),
        }
    }

    /// The run of a preview's command: the previewed revision's `[tests]`,
    /// its toolchain and release command included, the checkout equipped by
    /// the runner it names
    /// (`every-working-copy-is-equipped-by-one-sequence`) and the command
    /// run in place of its checks; the branch's executor and limits; never
    /// a check, so nothing is required and nothing replayed.
    pub fn preview_request(plan: &PreviewPlan, place: Place) -> RunRequest {
        RunRequest {
            place,
            revision: plan.revision.clone(),
            required: Vec::new(),
            since: None,
            always: Vec::new(),
            beyond: Vec::new(),
            limit: plan.timeout,
            limits: plan.limits.clone(),
            tests: plan.policy.tests.clone(),
            command: Some(shell_line(&plan.preview.command)),
            replay: false,
            listing: None,
            system: None,
            pushes: false,
        }
    }

    /// Start a preview's command in `part`, the room in the host's bound
    /// its caller holds for it, which it holds while it runs as a session's
    /// run does. Its caller holds the branch's lock too, and may have waited
    /// for it, so a preview that was let go meanwhile starts nothing.
    pub fn start_preview(&self, plan: &PreviewPlan, place: Place, part: Part) -> Result<RunHandle> {
        let name = place.name.clone();
        let mut previews = self.seams.checkout.previews()?.into_iter();
        if !previews.any(|p| p.name == name) {
            anyhow::bail!("{name} was released before its command started");
        }
        let run = self
            .seams
            .tests
            .start(&Sluice::preview_request(plan, place), part)?;
        self.seams.checkout.preview_run(&name, &run)?;
        Ok(run)
    }

    /// What the task of the preview's run `run` printed of its own, or else
    /// the run's output, and that it timed out where `report` says so: the end
    /// of it, or with `whole` all of it.
    fn printed(&self, run: &RunHandle, report: &RunReport, whole: bool) -> Result<String> {
        let task = report.tasks.first().map(|t| t.task.clone());
        let task = [task.unwrap_or_else(|| "preview".into())];
        let logs = match whole {
            true => self.seams.tests.whole_logs(run, &task)?,
            false => self.seams.tests.logs(run, &task)?,
        };
        let own = logs.tasks.into_iter().map(|l| l.text).next();
        let mut text = own.or(logs.run).unwrap_or_default();
        if report.timed_out {
            text.push_str("timed out\n");
        }
        Ok(text)
    }

    /// What the command of a preview that failed said last, as an event may
    /// hold it. All that it printed is cleaned before anything is cut: a cut
    /// can split a secret, and what is left of one looks like none.
    fn last_words(&self, p: &PreviewPlace, output: &str) -> Result<Option<String>> {
        let whole = match &p.run {
            Some(run) => match self.seams.tests.progress(run)? {
                Progress::Finished(r) => Some(self.printed(run, &r, true)?),
                _ => None,
            },
            None => None,
        };
        // Of a run that was lost sluice's own words say so.
        let words = whole.as_deref().unwrap_or(output);
        Ok(shown(words, LAST_WORDS, Keeps::Last))
    }

    /// A preview's state, read now.
    pub fn preview_state(&self, p: &PreviewPlace) -> Result<PreviewState> {
        if let Some(output) = &p.failed {
            return Ok(PreviewState::Failed(output.clone()));
        }
        let Some(run) = &p.run else {
            return Ok(PreviewState::Waiting);
        };
        Ok(match self.seams.tests.progress(run)? {
            Progress::Running => PreviewState::Starting,
            Progress::Lost => {
                PreviewState::Failed("its command's supervisor stopped before it reported".into())
            }
            Progress::Finished(r) => {
                // A check failed, failed by a task it depends on, or left
                // without a result is no pass
                // (`a-task-that-failed-a-check-fails-it-under-its-own-key`).
                if !r.timed_out && !r.failed() {
                    PreviewState::Up
                } else {
                    // What it printed last, for the person.
                    let text = self.printed(run, &r, false)?;
                    let start = text.len().saturating_sub(KEPT);
                    let start = (start..=text.len())
                        .find(|i| text.is_char_boundary(*i))
                        .unwrap_or(text.len());
                    let output = text[start..].to_string();
                    PreviewState::Failed(output)
                }
            }
        })
    }

    /// Every preview on the host, with its state.
    pub fn previews(&self) -> Result<Vec<PreviewView>> {
        let mut out = Vec::new();
        for place in self.seams.checkout.previews()? {
            let state = self.preview_state(&place)?;
            out.push(PreviewView { place, state });
        }
        Ok(out)
    }

    /// Release the preview `name` at its caller's asking, under its branch's
    /// lock, as its start is; `false` when there is none.
    pub fn release_preview(&self, name: &str) -> Result<bool> {
        let branch = self
            .seams
            .checkout
            .previews()?
            .into_iter()
            .find(|p| p.name == name)
            .map(|p| p.branch);
        let (_lock, retries) = match branch {
            Some(b) => {
                let lock = self.seams.state.wait_lock(&b)?;
                (Some(lock), self.release_retries(&b))
            }
            None => (None, crate::step::RELEASE_RETRIES),
        };
        self.seams
            .checkout
            .release_preview(name, PreviewEnd::Released, retries)
    }

    /// Free the preview `name` at its caller's accepting that its
    /// release failed: nothing run in its name, its checkout removed and
    /// its ports and names let go; logged `released` with what was
    /// accepted in its branch's records, under the branch's lock. `false`
    /// when there is none. `by` is who accepted it.
    pub fn accept_preview(&self, name: &str, by: &str) -> Result<bool> {
        let Some(p) = self
            .seams
            .checkout
            .previews()?
            .into_iter()
            .find(|p| p.name == name)
        else {
            return Ok(false);
        };
        let _lock = self.seams.state.wait_lock(&p.branch)?;
        self.seams.checkout.free(name)?;
        // Where its branch keeps a log, as its release is logged.
        if self.seams.state.branches()?.contains(&p.branch) {
            let failed = p.release_failed.map(|f| f.failed);
            let how = Releasing::Accepted(failed);
            self.say_released(&p.branch, name, None, how, Some(by))?;
        }
        Ok(true)
    }

    /// Whether a preview on this host is one to drop, or comes to be one or
    /// not as its command ends, or is up and not recorded so: its checkout
    /// gone, its command failed, timed out, lost or still running, or ended
    /// well with no up on its record. These are what
    /// [`Sluice::release_unusable_previews`] and
    /// [`Sluice::record_previews_up`] would take, read from the previews'
    /// places and their runs alone, with no process started, so an idle tick
    /// reads them. So is one of which an event is still to be written, or whose
    /// release the host stopped in. A preview being released now, recorded up, waiting for room, kept as failed,
    /// or held with its checkout in place is none.
    pub fn previews_in_play(&self) -> Result<bool> {
        if self.seams.checkout.owes_events()? {
            return Ok(true);
        }
        for p in self.seams.checkout.previews()? {
            let held = p.release_failed.as_ref().is_some_and(|f| f.stopped);
            if p.releasing || p.failed.is_some() || (held && !p.gone) {
                continue;
            }
            if p.gone || stopped_release(&p).is_some() {
                return Ok(true);
            }
            let Some(run) = &p.run else {
                continue;
            };
            match self.seams.tests.progress(run)? {
                Progress::Running | Progress::Lost => return Ok(true),
                Progress::Finished(r) if r.timed_out || r.failed() => return Ok(true),
                Progress::Finished(_) if p.up.is_none() => return Ok(true),
                Progress::Finished(_) => {}
            }
        }
        Ok(false)
    }

    /// Record up, at the core's clock, each preview whose record holds a
    /// run and no up and whose run ended with every check passed and none
    /// timed out: the state that reads `up`. Whichever read sees it first
    /// records it, and once (`sluices-store-records-a-preview-by-its-start-its-up-and-its-end`).
    /// Each takes its branch's lock, never waiting for it: a preview whose
    /// branch a round holds, or whose branch cannot be read, is left to a
    /// later read. Each event that a store still lacks of a preview is
    /// written first. The names of the previews it recorded up.
    pub fn record_previews_up(&self) -> Result<Vec<String>> {
        // First, so that one pass asks a store that refuses once.
        self.seams.checkout.write_events()?;
        let mut recorded = Vec::new();
        for p in self.seams.checkout.previews()? {
            if p.up.is_some() || p.failed.is_some() {
                continue;
            }
            let Some(run) = &p.run else {
                continue;
            };
            match self.seams.tests.progress(run)? {
                Progress::Finished(r) if !r.timed_out && !r.failed() => {}
                _ => continue,
            }
            let Some(_lock) = self.release_lock(&p.branch, false) else {
                continue;
            };
            if self.seams.checkout.preview_up(&p.name, &self.now())? {
                recorded.push(p.name);
            }
        }
        Ok(recorded)
    }

    /// Finishes the release of `p` that somebody asked for, for `end`, and
    /// that the host stopped in: an accepted failure by freeing it, with
    /// nothing run. One whose branch a round holds is left to a later pass.
    fn finish_release(&self, p: &PreviewPlace, end: PreviewEnd) -> Result<()> {
        let checkout = self.seams.checkout;
        let logged = self.seams.state.branches()?.contains(&p.branch);
        let Some(_lock) = self.release_lock(&p.branch, logged) else {
            return Ok(());
        };
        let done = match end {
            PreviewEnd::CleanupWaived => checkout.free(&p.name).and_then(|()| match logged {
                true => {
                    let failed = p.release_failed.clone().map(|f| f.failed);
                    self.say_released(
                        &p.branch,
                        &p.name,
                        None,
                        Releasing::Accepted(failed),
                        Some(BY_HAND),
                    )
                }
                false => Ok(()),
            }),
            end => checkout
                .release_preview(&p.name, end, self.release_retries(&p.branch))
                .map(drop),
        };
        if let Err(e) = done {
            tracing::warn!(sluice.preview = %p.name, "releasing a preview failed: {e:#}");
        }
        Ok(())
    }

    /// Release every preview nobody can use: one whose command failed,
    /// timed out or was lost, kept with what it printed, and one whose
    /// checkout is gone, its stored release run once from its scratch
    /// directory and freed whatever that did, logged `gone` with how it
    /// went and never tried again
    /// (`a-place-whose-working-copy-is-gone-is-released-once-and-freed`). A
    /// preview that is up, starting or waiting with its checkout in place
    /// is never released here, nor one whose checkout is in place held
    /// because its release failed on every try its branch gives it.
    ///
    /// Each release takes its branch's lock, never waiting for it: a
    /// preview whose branch a round holds, or whose branch cannot be read,
    /// is left to a later pass. One that fails is reported and the rest go
    /// on, and so is one released whose line cannot be written.
    ///
    /// A release that somebody asked for and that the host stopped in is
    /// finished here too, whatever the preview's state reads.
    pub fn release_unusable_previews(&self) -> Result<Vec<Dropped>> {
        let mut out = Vec::new();
        let checkout = self.seams.checkout;
        for p in checkout.previews()? {
            let held = p.release_failed.as_ref().is_some_and(|f| f.stopped);
            if p.releasing || p.failed.is_some() || (held && !p.gone) {
                continue;
            }
            if let Some(end) = stopped_release(&p) {
                self.finish_release(&p, end)?;
                continue;
            }
            let failed = match p.gone {
                true => None,
                false => match self.preview_state(&p)? {
                    PreviewState::Failed(output) => Some(output),
                    _ => continue,
                },
            };
            let host_restarted = match &p.run {
                Some(run) if !p.gone => {
                    self.seams.tests.progress(run)? == Progress::Lost
                        && self.seams.tests.lost_with_its_host(run)?
                }
                _ => false,
            };
            // Where its branch keeps a log, as its release is logged.
            let logged = self.seams.state.branches()?.contains(&p.branch);
            let _lock = match self.release_lock(&p.branch, logged) {
                Some(l) => l,
                None => continue,
            };
            let mut gone = None;
            let done = match &failed {
                None => checkout.release_gone(&p.name).map(|g| {
                    gone = Some(g);
                    true
                }),
                Some(output) => {
                    let retries = self.release_retries(&p.branch);
                    let end = match host_restarted {
                        true => PreviewEnd::HostRestarted(output.clone()),
                        false => PreviewEnd::CommandFailed {
                            output: output.clone(),
                            words: self.last_words(&p, output)?,
                        },
                    };
                    checkout.release_preview(&p.name, end, retries)
                }
            };
            let (released, error) = match done {
                Ok(r) => (r, None),
                Err(e) => {
                    tracing::warn!(sluice.preview = %p.name, "releasing a preview failed: {e:#}");
                    (false, Some(format!("{e:#}")))
                }
            };
            if !released && error.is_none() {
                continue;
            }
            // What the profile kept of a release that failed.
            let kept = match &error {
                Some(_) => checkout
                    .previews()?
                    .into_iter()
                    .find(|q| q.name == p.name)
                    .and_then(|q| q.release_failed),
                None => None,
            };
            // Once, where the failure is kept, for telemetry.
            if let (true, Some(output)) = (released, &failed) {
                tracing::event!(
                    target: OUTPUT,
                    tracing::Level::INFO,
                    sluice.branch = %p.branch,
                    sluice.preview = %p.name,
                    sluice.candidate = %p.revision,
                    sluice.bytes = output.len() as u64,
                    "{}",
                    output
                );
            }
            let how = match (&failed, &kept) {
                (_, Some(f)) => Some(Err(f.clone())),
                _ if !released => None,
                (None, None) => {
                    let g = gone.clone().unwrap_or_default();
                    Some(Ok(Releasing::Gone {
                        ran: g.ran,
                        failed: g.failed,
                    }))
                }
                (Some(_), None) => Some(Ok(Releasing::Released)),
            };
            if let Some(how) = how.filter(|_| logged) {
                let written = match how {
                    Ok(how) => self.say_released(&p.branch, &p.name, None, how, None),
                    Err(failed) => self.say_kept(&p.branch, &p.name, &failed),
                };
                // Released all the same; the profile let it go.
                if let Err(e) = written {
                    tracing::warn!(
                        sluice.preview = %p.name,
                        "logging the preview's release on {} failed: {e:#}",
                        p.branch
                    );
                }
            }
            out.push(Dropped {
                name: p.name,
                branch: p.branch,
                held: kept.is_some_and(|f| f.stopped),
                failed,
                gone,
                error,
            });
        }
        Ok(out)
    }
}

/// Why `p` ends, where somebody asked for its release and the host stopped in
/// it; one whose checkout went meanwhile is freed as gone, but for an accepted
/// failure, which is freed as it is.
fn stopped_release(p: &PreviewPlace) -> Option<PreviewEnd> {
    let asked = p.end.clone().filter(|end| !end.found());
    asked.filter(|end| !p.gone || *end == PreviewEnd::CleanupWaived)
}

/// The most characters of what a failed preview's command said last that its
/// event holds.
const LAST_WORDS: usize = 2000;

/// Which part of words that are too long is kept.
#[derive(Clone, Copy)]
pub enum Keeps {
    First,
    Last,
}

/// `text` as an event shows it: with a stand-in for each secret and each path
/// of this computer, and within `most` characters, how many were left out at
/// the end. It has to be given the whole text. None for words that say
/// nothing.
///
/// Cleaned words hold no secret and no path in any beginning of them, but an
/// end of them can: the rest of a digest whose name the cut took off reads as
/// a secret, and the rest of a web address as a path. The store would refuse
/// such words at every try, so they are cleaned once more as they are shown.
pub fn shown(text: &str, most: usize, keeps: Keeps) -> Option<String> {
    let clean = |words: &str| weir_words::clean(words, &weir_words::Known::default()).words;
    let words = clean(text.trim());
    let all = words.chars().count();
    if all <= most {
        return Some(words).filter(|words| !words.is_empty());
    }
    // The count takes room itself, at most that of the whole length, and so
    // does the stand-in of what the cut left, which can be longer than it.
    let count = format!("… ({all} more)<secret>").chars().count();
    let room = most.saturating_sub(count);
    let more = all - room;
    let cut = match keeps {
        Keeps::First => format!(
            "{}… ({more} more)",
            words.chars().take(room).collect::<String>()
        ),
        Keeps::Last => format!(
            "…{} ({more} more)",
            words.chars().skip(more).collect::<String>()
        ),
    };
    Some(clean(&cut))
}

/// `argv` as one `sh -c` command line, each word quoted where it needs it.
pub fn shell_line(argv: &[String]) -> String {
    if let [sh, c, line] = argv {
        if sh == "/bin/sh" && c == "-c" {
            return line.clone();
        }
    }
    argv.iter()
        .map(|a| {
            if !a.is_empty()
                && a.chars()
                    .all(|c| c.is_ascii_alphanumeric() || "-_./:=@%+,".contains(c))
            {
                a.clone()
            } else {
                format!("'{}'", a.replace('\'', r"'\''"))
            }
        })
        .collect::<Vec<_>>()
        .join(" ")
}

#[cfg(test)]
mod tests {
    use chrono::{DateTime, TimeZone, Utc};
    use sluice_fakes::Fakes;
    use sluice_seams::{Asked, Checkout, PreviewEnd, PreviewPlace, RunKind, State as _, Tests};

    use super::{shown, AskRelease, Keeps, PreviewRefusal};
    use crate::policy::POLICY_PATH;
    use crate::{Clock, Seams, Sluice};

    struct Noon;

    impl Clock for Noon {
        fn now(&self) -> DateTime<Utc> {
            Utc.with_ymd_and_hms(2026, 11, 30, 12, 0, 0).unwrap()
        }
    }

    const NOON: &str = "2026-11-30T12:00:00Z";

    const POLICY: &str = "[tests]\nrunner = \"fake\"\n\n[checkout]\n\n\
                          [branches.main]\nrequire = [\"#gate\"]\ntimeout = \"20m\"\n\n\
                          [preview]\ncommand = \"make preview\"\n";

    /// A sluice over `f`'s seams.
    fn sluice(f: &Fakes) -> Sluice<'_> {
        let seams = Seams {
            checkout: &f.checkout,
            tests: &f.tests,
            branch: &f.branch,
            driver: &f.driver,
            state: &f.state,
            deliveries: &f.deliveries,
            approvals: &f.approvals,
            quarantine: &sluice_seams::NoQuarantine,
        };
        Sluice::new(seams, &Noon)
    }

    /// `main` landed with a preview table, and its preview made and its
    /// command started, held running until the world completes it; the
    /// preview's name.
    fn started(f: &Fakes) -> String {
        f.world.hold_runs(true);
        let rev = f.world.init("main", &[(POLICY_PATH, POLICY), ("lib", "1")]);
        let s = sluice(f);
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
        made.name
    }

    fn listed(f: &Fakes, name: &str) -> PreviewPlace {
        f.checkout
            .previews()
            .unwrap()
            .into_iter()
            .find(|p| p.name == name)
            .unwrap()
    }

    /// A preview whose command ended well is recorded up at the core's
    /// clock by the first read, and a second read records nothing.
    #[test]
    fn a_preview_read_up_is_recorded_once() {
        let f = Fakes::new();
        let name = started(&f);
        let s = sluice(&f);
        assert!(s.record_previews_up().unwrap().is_empty(), "still running");
        f.world.complete_all();
        assert_eq!(s.record_previews_up().unwrap(), std::slice::from_ref(&name));
        assert_eq!(listed(&f, &name).up.as_deref(), Some(NOON));
        assert!(s.record_previews_up().unwrap().is_empty());
    }

    /// A preview up and not recorded so is in play, so the host's tick
    /// takes a pass that records it.
    #[test]
    fn a_preview_up_and_not_recorded_is_in_play() {
        let f = Fakes::new();
        started(&f);
        f.world.complete_all();
        assert!(sluice(&f).previews_in_play().unwrap());
    }

    /// A preview recorded up is not in play.
    #[test]
    fn a_recorded_preview_is_not_in_play() {
        let f = Fakes::new();
        started(&f);
        f.world.complete_all();
        let s = sluice(&f);
        s.record_previews_up().unwrap();
        assert!(!s.previews_in_play().unwrap());
    }

    /// A preview whose command failed is never recorded up.
    #[test]
    fn a_failed_preview_is_never_recorded_up() {
        let f = Fakes::new();
        f.world.preview_fails(true);
        let name = started(&f);
        f.world.complete_all();
        let s = sluice(&f);
        assert!(s.record_previews_up().unwrap().is_empty());
        assert_eq!(listed(&f, &name).up, None);
        assert!(s.previews_in_play().unwrap(), "in play to be released");
    }

    /// A preview whose branch a round holds is left to a later read.
    #[test]
    fn a_preview_whose_branch_is_held_is_left_to_a_later_read() {
        let f = Fakes::new();
        let name = started(&f);
        f.world.complete_all();
        let s = sluice(&f);
        let lock = f.state.lock("main").unwrap().expect("the branch is free");
        assert!(s.record_previews_up().unwrap().is_empty());
        assert_eq!(listed(&f, &name).up, None);
        drop(lock);
        assert_eq!(s.record_previews_up().unwrap(), [name]);
    }

    /// The cloud's ask of a preview, by the id `id`.
    fn asked(id: &str) -> Asked {
        Asked {
            preview: id.into(),
            lease: "2026-11-30T14:00:00Z".into(),
        }
    }

    const ASKED: &str = "7c9e6679-7425-40de-944b-e07fc1f90ae7";

    /// `main` landed with a preview table, and the preview of its tip made
    /// for the ask `ASKED`, its command started; the preview's name.
    fn asked_and_started(f: &Fakes) -> String {
        f.world.hold_runs(true);
        let rev = f.world.init("main", &[(POLICY_PATH, POLICY), ("lib", "1")]);
        let s = sluice(f);
        let plan = s.preview_plan("main", &rev).unwrap().unwrap();
        let (place, made) = s
            .make_preview(&plan, Some("d1"), Some(&asked(ASKED)))
            .unwrap()
            .unwrap();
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
        made.name
    }

    /// A preview made for an ask keeps the ask's id and lease, and is given
    /// back as it is when the ask is taken again.
    #[test]
    fn an_asks_preview_keeps_the_asks_id_and_lease() {
        let f = Fakes::new();
        let rev = f.world.init("main", &[(POLICY_PATH, POLICY), ("lib", "1")]);
        let s = sluice(&f);
        let plan = s.preview_plan("main", &rev).unwrap().unwrap();
        let (_, made) = s
            .make_preview(&plan, Some("d1"), Some(&asked(ASKED)))
            .unwrap()
            .unwrap();
        assert_eq!(made.id.as_deref(), Some(ASKED));
        assert_eq!(made.lease.as_deref(), Some("2026-11-30T14:00:00Z"));
        assert_eq!(made.drive.as_deref(), Some("d1"));
        let (_, again) = s
            .make_preview(&plan, Some("d1"), Some(&asked(ASKED)))
            .unwrap()
            .unwrap();
        assert_eq!(again, made);
    }

    /// An ask of a revision whose preview stands under another id is
    /// refused, naming that preview, which stays as it is; a caller's
    /// asking is given the preview that stands.
    #[test]
    fn an_ask_of_a_revision_whose_preview_stands_is_refused() {
        let f = Fakes::new();
        let name = started(&f);
        let s = sluice(&f);
        let rev = f.world.tip("main");
        let plan = s.preview_plan("main", &rev).unwrap().unwrap();
        let before = listed(&f, &name);
        assert_eq!(
            s.make_preview(&plan, Some("d1"), Some(&asked(ASKED)))
                .unwrap()
                .unwrap_err(),
            PreviewRefusal::Standing(name.clone())
        );
        assert_eq!(listed(&f, &name), before);
        let (_, callers) = s.make_preview(&plan, None, None).unwrap().unwrap();
        assert_eq!(callers, before);
    }

    /// A release by name waits for its branch's lock, which a start holds, and
    /// a start that waited for a release starts nothing: no command runs for
    /// a preview whose record is gone.
    #[test]
    fn a_release_by_name_and_a_start_never_cross() {
        let f = Fakes::new();
        let name = started(&f);
        let s = sluice(&f);
        let lock = f.state.lock("main").unwrap().expect("the branch is free");
        // The fakes have one thread, so a wait for a held lock is an error.
        s.release_preview(&name).unwrap_err();
        assert!(f.world.release_attempts().is_empty());
        assert_eq!(f.checkout.previews().unwrap().len(), 1);
        drop(lock);
        assert!(s.release_preview(&name).unwrap());

        let ran = f.world.requests().len();
        let plan = s.preview_plan("main", &f.world.tip("main"));
        let plan = plan.unwrap().unwrap();
        let (place, made) = s.make_preview(&plan, None, None).unwrap().unwrap();
        assert!(s.release_preview(&made.name).unwrap());
        let cost = &sluice_seams::DeclaredCost::EVEN_SHARE;
        let part = f.tests.hold(RunKind::Session, "main", cost);
        let part = part.unwrap().unwrap();
        s.start_preview(&plan, place, part).unwrap_err();
        assert_eq!(f.world.requests().len(), ran, "no command ran");
    }

    /// Words cut inside a digest's name, or right before a folder of a web
    /// address, hold nothing that the store would refuse, wherever the cut
    /// falls in them, and keep to their length.
    #[test]
    fn words_are_clean_where_the_cut_falls() {
        let digest = "sha256-qX9tR4kE7mZ2wB8nV5cL1pD6sH3gJ0fA9yU4iO7eT2r=";
        for held in [digest, "https://acme.example/home/jo/shop/a.json"] {
            for at in 0..held.len() {
                let rest = "x ".repeat(1000);
                let words = format!("{} {held} {rest}", "y ".repeat(1000));
                assert_eq!(weir_words::find(&words), None, "whole, it holds nothing");
                // The cut falls before the character `at` of what is held.
                let most = rest.trim_end().len() + 1 + held.len() - at;
                let count = format!("… ({} more)<secret>", words.trim().len());
                let most = most + count.chars().count();
                let shown = shown(&words, most, Keeps::Last).unwrap();
                assert_eq!(weir_words::find(&shown), None, "{at}: {held}");
                assert!(shown.chars().count() <= most, "{at}: {held}");
                assert!(shown.ends_with(" more)"));
            }
        }
    }

    /// The release of a preview made for an ask ends it, as `sluice
    /// release` does; a caller's preview is no ask's, and is left.
    #[test]
    fn the_release_of_an_asked_preview_ends_it() {
        let f = Fakes::new();
        let name = asked_and_started(&f);
        let s = sluice(&f);
        assert_eq!(
            s.release_asked(&name, PreviewEnd::StopRequested).unwrap(),
            AskRelease::Released
        );
        assert!(f.checkout.previews().unwrap().is_empty());
        assert_eq!(
            s.release_asked(&name, PreviewEnd::StopRequested).unwrap(),
            AskRelease::NotAsked
        );

        let f = Fakes::new();
        let name = started(&f);
        let s = sluice(&f);
        assert_eq!(
            s.release_asked(&name, PreviewEnd::StopRequested).unwrap(),
            AskRelease::NotAsked
        );
        assert_eq!(f.checkout.previews().unwrap().len(), 1);
    }

    /// An ask's preview whose branch a round holds is left to a later
    /// pass.
    #[test]
    fn an_asked_preview_whose_branch_is_held_is_left() {
        let f = Fakes::new();
        let name = asked_and_started(&f);
        let s = sluice(&f);
        let lock = f.state.lock("main").unwrap().expect("the branch is free");
        assert_eq!(
            s.release_asked(&name, PreviewEnd::StopRequested).unwrap(),
            AskRelease::Left
        );
        assert_eq!(f.checkout.previews().unwrap().len(), 1);
        drop(lock);
        assert_eq!(
            s.release_asked(&name, PreviewEnd::StopRequested).unwrap(),
            AskRelease::Released
        );
    }
}
