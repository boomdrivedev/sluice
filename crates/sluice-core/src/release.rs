//! The release of a combination's checkout: one path for every place the
//! core made for a candidate, whether a round releases it once its verdict
//! is read, `recover` releases a place left from a run that never started,
//! or a returning host releases what it left before it claims
//! (`a-host-claims-no-run-while-a-place-it-left-stands`).
//!
//! A release that fails is an outcome, never an error: the place stays,
//! named in the branch's records with what failed and how many times it
//! was tried, and the round goes on with the branch's work
//! (`a-failed-release-holds-its-place-and-never-its-branch`). It is tried
//! once a round until the branch's `release_retries` are spent, then held
//! until the operator releases it by name or accepts its failure. A place
//! whose working copy is gone has the release its last run stored run
//! once, from its scratch directory, and is freed whatever that did; it is
//! never tried again
//! (`a-place-whose-working-copy-is-gone-is-released-once-and-freed`).
//!
//! A round has one release step, one time for it and one write. The step
//! gathers every place the round releases, its ended runs' first; tries
//! each by the checkout seam for [`RELEASING_FOR`] at most from the first;
//! and writes what became of all of them, with the runs that closes, to
//! the branch's records in one write, so a withdrawal that leaves many
//! places is one write, not one for each place. The places it did not try
//! wait in its records, or among this host's places, for the next round,
//! so a long release keeps no change of the repository waiting for more
//! than one round, and the host starts and claims no run until a round has
//! tried each (`a-long-release-keeps-no-ask-waiting-past-one-round`,
//! `a-host-claims-no-run-while-a-place-it-left-stands`). `sluice release`
//! and a pool's job are no round, and release their one place at once.
//!
//! A round holds its branch and its repository, so it waits for no server
//! that a check left and that takes its time to end: it asks what runs in a
//! place to end, waits [`ENDING_FOR`] in all, and leaves a place that still
//! has something running to its next round. That place holds no landing, and
//! bars each start until it is released.

use std::time::Duration;

use anyhow::Result;
use sluice_seams::ReleaseFailure;

use crate::line::Line;
use crate::machine::facts::Released;
use crate::machine::{Change, Request};
use crate::step::RELEASE_RETRIES;
use crate::turns::OrWaits;
use crate::Sluice;

/// How long a round's one release step goes on trying places' releases,
/// from its first: once it has passed, the round tries no further place,
/// writes what became of those it tried in its one write, and leaves the
/// rest for its next round. The first place is always tried, so each round
/// that has a place to release tries at least one.
pub const RELEASING_FOR: Duration = Duration::from_secs(10);

/// How long a round waits for what still runs in the places that it
/// releases to end, in all: long enough for a server that ends as it is
/// asked, so that its place is released in the same round.
pub const ENDING_FOR: Duration = Duration::from_secs(1);

/// What became of a combination's checkout that was released, as the
/// round or `sluice release` that released it reports it.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct ReleaseOutcome {
    pub branch: String,
    pub place: String,
    pub how: Releasing,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Releasing {
    /// Its release ran, and it is gone.
    Released,
    /// It is gone, and had no release command to run. The round and the
    /// command that released it are told [`Releasing::Released`].
    NothingRun,
    /// Its working copy was gone: the release its runs stored was run
    /// once, when there was one, and it was freed whatever that did.
    Gone { ran: bool, failed: Option<String> },
    /// Freed with nothing run, at the operator's accepting that its
    /// release failed: what failed last, if its release ever did.
    Accepted(Option<String>),
    /// Its release failed on try `tries` of the `of` it is given.
    Failed { failed: String, tries: u32, of: u32 },
    /// Its release failed and is tried no more: held.
    Held { failed: String, tries: u32 },
}

impl Releasing {
    /// The place is no longer there to release.
    pub fn freed(&self) -> bool {
        matches!(
            self,
            Releasing::Released
                | Releasing::NothingRun
                | Releasing::Gone { .. }
                | Releasing::Accepted(_)
        )
    }
}

/// A place whose release the checkout seam tried, and how it was freed or
/// what failed, before the branch's records say so.
pub(crate) type Tried = (String, std::result::Result<Releasing, String>);

/// The releases of places tried in one go, none of them written yet.
pub(crate) struct Tries {
    /// Each place tried, in order.
    pub tried: Vec<Tried>,
    /// Each place that still has something running, asked to end: its
    /// release comes in a later round, and has not failed.
    pub ending: Vec<String>,
    /// Places were left untried: the round's time for releasing passed.
    pub left: bool,
    /// The process stopped part way through a place's release, which is
    /// read as nothing: no failed try of it is written.
    pub stopped: Option<anyhow::Error>,
}

/// What `released` says was accepted of a place whose release never
/// failed: the operator's word is the ruling.
pub(crate) const NEVER_FAILED: &str = "no release had failed";

impl Sluice<'_> {
    /// How many more times a failed release of a place on `branch` is
    /// tried, read from the branch's revision as the host holds it, with no
    /// fetch. The default bound when the branch names none or cannot be
    /// read, so a branch that cannot be read never stops a release.
    pub(crate) fn release_retries(&self, branch: &str) -> u32 {
        let rules = match self.seams.branch.held(branch) {
            Ok(Some(tip)) => self.rules_in_force(branch, &tip).ok().flatten(),
            _ => None,
        };
        rules.map_or(RELEASE_RETRIES, |r| r.release_retries)
    }

    /// Release the combination's checkout `place` on `branch`, under the
    /// branch's lock. A checkout whose working copy is gone has its stored
    /// release run once and is freed whatever it did, logged `gone` with how
    /// its release went; one released is logged `released`; either leaves
    /// the branch's lists, and is never tried again. A release that fails
    /// counts a try and is logged `release_failed`; once its tries pass the
    /// branch's `release_retries` it leaves `release` and is held. Only a
    /// failure to write the records is an error.
    pub fn release_made(&self, branch: &str, place: &str) -> Result<ReleaseOutcome> {
        self.release_made_by(branch, place, None)
    }

    /// [`Sluice::release_made`], where `by` asked for it by hand.
    fn release_made_by(
        &self,
        branch: &str,
        place: &str,
        by: Option<&str>,
    ) -> Result<ReleaseOutcome> {
        let tries = self.try_releases(&[place.to_string()], None);
        if let Some(e) = tries.stopped {
            return Err(e);
        }
        let mut outcomes = self.write_releases_by(branch, &tries.tried, by, |_, _| Ok(()))?;
        Ok(outcomes.pop().expect("the one place tried"))
    }

    /// Try the release of each of `places`, in order, by the checkout seam,
    /// writing nothing: a checkout whose working copy is gone has its
    /// stored release run once, and any other its release. Given `budget`,
    /// once that long has passed since the first was tried, no further one
    /// is tried, and the rest are left; and what still runs in the places is
    /// waited for [`ENDING_FOR`] in all, a place where it goes on being left
    /// as ending. A process that stops part way through a release ends the
    /// tries there.
    pub(crate) fn try_releases(&self, places: &[String], budget: Option<Duration>) -> Tries {
        // The clock is read only where a place after the first could be
        // left.
        let until = budget
            .filter(|_| places.len() > 1)
            .and_then(|b| chrono::TimeDelta::from_std(b).ok())
            .map(|b| self.clock.now() + b);
        let mut tries = Tries {
            tried: Vec::new(),
            ending: Vec::new(),
            left: false,
            stopped: None,
        };
        let mut within = budget.map(|_| ENDING_FOR);
        for place in places {
            let first = tries.tried.is_empty() && tries.ending.is_empty();
            if !first && until.is_some_and(|u| self.clock.now() >= u) {
                tries.left = true;
                break;
            }
            let released = match within.map(|within| self.ended_within(place, within)) {
                Some(Ok(false)) => {
                    // The round has waited: the others are asked to end, and
                    // their graces run at once.
                    within = Some(Duration::ZERO);
                    tries.ending.push(place.clone());
                    continue;
                }
                Some(Err(e)) => Err(e),
                Some(Ok(true)) | None => self.try_release(place),
            };
            match released {
                Ok(how) => tries.tried.push((place.clone(), Ok(how))),
                // A process that stopped part way through the release reads
                // nothing of it, and writes no failed try.
                Err(e) if sluice_seams::stopped(&e) => {
                    tries.stopped = Some(e);
                    break;
                }
                Err(e) => tries.tried.push((place.clone(), Err(format!("{e:#}")))),
            }
        }
        tries
    }

    /// Whether nothing of `place` runs, waited for `within` at most
    /// ([`sluice_seams::Checkout::ended_within`]). A place whose working copy
    /// is gone is released whatever of it stays.
    fn ended_within(&self, place: &str, within: Duration) -> Result<bool> {
        let checkout = self.seams.checkout;
        match checkout.ended_within(place, within) {
            Err(e) if !sluice_seams::stopped(&e) && checkout.gone(place)? => Ok(true),
            ended => ended,
        }
    }

    /// The release of `place` by the checkout seam: run once from what it
    /// holds for the place where its working copy is gone, else run.
    fn try_release(&self, place: &str) -> Result<Releasing> {
        let checkout = self.seams.checkout;
        match checkout.gone(place)? {
            true => checkout.release_gone(place).map(|g| Releasing::Gone {
                ran: g.ran,
                failed: g.failed,
            }),
            false => checkout.release_ran(place).map(|ran| match ran {
                true => Releasing::Released,
                false => Releasing::NothingRun,
            }),
        }
    }

    /// Write what became of each place `tried` in one write of `branch`'s
    /// records, under the branch's lock, with whatever `also` writes beside
    /// them, given what each came to. Each place freed leaves the branch's
    /// lists, logged `released`, `gone` or accepted; each that failed counts
    /// a try, logged `release_failed`, and is held once its tries pass the
    /// branch's `release_retries`. What each came to, in order.
    pub(crate) fn write_releases(
        &self,
        branch: &str,
        tried: &[Tried],
        also: impl FnMut(&mut Line, &[ReleaseOutcome]) -> Result<()>,
    ) -> Result<Vec<ReleaseOutcome>> {
        self.write_releases_by(branch, tried, None, also)
    }

    /// [`Sluice::write_releases`], where `by` let the places go by hand.
    fn write_releases_by(
        &self,
        branch: &str,
        tried: &[Tried],
        by: Option<&str>,
        mut also: impl FnMut(&mut Line, &[ReleaseOutcome]) -> Result<()>,
    ) -> Result<Vec<ReleaseOutcome>> {
        let retries = match tried.iter().any(|(_, how)| how.is_err()) {
            true => self.release_retries(branch),
            false => RELEASE_RETRIES,
        };
        // The write's time, asked of the clock only where a place was tried.
        let now = match tried.is_empty() {
            true => String::new(),
            false => self.now(),
        };
        self.update(branch, |l| {
            let released = Released {
                tried: tried.to_vec(),
                worktree: None,
                retries,
                by: by.map(str::to_string),
            };
            let changes = match tried.is_empty() {
                true => Vec::new(),
                false => {
                    let changes = self.settle(l, &now, Request::Released(released));
                    changes.or_waits()?.unwrap_or_default()
                }
            };
            let mut failed = changes.iter().filter_map(|change| match change {
                Change::ReleaseFailed { tries, stopped, .. } => Some((*tries, *stopped)),
                _ => None,
            });
            let outcomes: Vec<ReleaseOutcome> = tried
                .iter()
                .map(|(place, how)| ReleaseOutcome {
                    branch: branch.into(),
                    place: place.clone(),
                    how: match how {
                        Ok(Releasing::NothingRun) => Releasing::Released,
                        Ok(how) => how.clone(),
                        Err(words) => {
                            let (tries, held) = failed.next().unwrap_or((1, false));
                            let failed = words.clone();
                            match held {
                                true => Releasing::Held { failed, tries },
                                false => Releasing::Failed {
                                    failed,
                                    tries,
                                    of: retries.saturating_add(1),
                                },
                            }
                        }
                    },
                })
                .collect();
            also(l, &outcomes)?;
            Ok(outcomes)
        })
    }

    /// The operator's release of the held checkout `place` on `branch`,
    /// under the branch's lock: its release run once more, whatever its
    /// tries, or with `accept` its failure accepted and the place freed
    /// with nothing run; `by` is who asked. `None` when the branch's records
    /// name no such place and this host holds none.
    pub fn release_held(
        &self,
        branch: &str,
        place: &str,
        accept: bool,
        by: &str,
    ) -> Result<Option<ReleaseOutcome>> {
        let line = self.read_line(branch)?;
        let entry = line.doc.failed_releases.iter().find(|f| f.place == place);
        let here = self.seams.checkout.made()?.iter().any(|p| p == place);
        // A checkout is released on the host that made it.
        let elsewhere = entry
            .and_then(|f| f.host.as_deref())
            .is_some_and(|h| h != self.peer.name);
        if !here && (entry.is_none() || elsewhere) {
            return Ok(None);
        }
        let failure = entry.map(|f| f.failed.clone());
        if !accept {
            return self.release_made_by(branch, place, Some(by)).map(Some);
        }
        let how = match self.seams.checkout.free(place) {
            Ok(()) => Ok(Releasing::Accepted(failure)),
            Err(e) => Err(format!("{e:#}")),
        };
        let tried = [(place.into(), how)];
        let mut outcomes = self.write_releases_by(branch, &tried, Some(by), |_, _| Ok(()))?;
        Ok(outcomes.pop())
    }

    /// Say how the place of a session or a preview on `branch`, `place`, was
    /// let go, and by whom where that was by hand.
    pub(crate) fn say_released(
        &self,
        branch: &str,
        place: &str,
        worktree: Option<&str>,
        how: Releasing,
        by: Option<&str>,
    ) -> Result<()> {
        if branch.is_empty() {
            return Ok(());
        }
        let now = self.now();
        self.update(branch, |l| {
            let released = Released {
                tried: vec![(place.into(), Ok(how.clone()))],
                worktree: worktree.map(str::to_string),
                retries: 0,
                by: by.map(str::to_string),
            };
            self.settle(l, &now, Request::Released(released))
                .or_waits()?;
            Ok(())
        })
    }

    /// Say in `branch`'s records that the release of the preview `place`
    /// failed, as its profile kept the failure.
    pub(crate) fn say_kept(&self, branch: &str, place: &str, kept: &ReleaseFailure) -> Result<()> {
        let now = self.now();
        self.update(branch, |l| {
            let kept = Request::ReleaseKept(place.into(), kept.clone());
            self.settle(l, &now, kept).or_waits()?;
            Ok(())
        })
    }
}
