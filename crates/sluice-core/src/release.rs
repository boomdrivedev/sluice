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

use std::time::Duration;

use anyhow::Result;

use crate::line::Line;
use crate::records::{Event, FailedRelease};
use crate::step::RELEASE_RETRIES;
use crate::Sluice;

/// How long a round's one release step goes on trying places' releases,
/// from its first: once it has passed, the round tries no further place,
/// writes what became of those it tried in its one write, and leaves the
/// rest for its next round. The first place is always tried, so each round
/// that has a place to release tries at least one.
pub const RELEASING_FOR: Duration = Duration::from_secs(10);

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
            Releasing::Released | Releasing::Gone { .. } | Releasing::Accepted(_)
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
    /// Places were left untried: the round's time for releasing passed.
    pub left: bool,
    /// The process stopped part way through a place's release, which is
    /// read as nothing: no failed try of it is written.
    pub stopped: Option<anyhow::Error>,
}

/// What `released` says was accepted of a place whose release never
/// failed: the operator's word is the ruling.
const NEVER_FAILED: &str = "no release had failed";

/// A place leaves the branch's lists of places to release.
fn forget(l: &mut Line, place: &str) {
    l.doc.release.retain(|p| p != place);
    l.doc.failed_releases.retain(|f| f.place != place);
}

/// A place released, freed or accepted leaves the branch's lists, and the
/// log says how.
fn freed(l: &mut Line, place: &str, how: &Releasing, now: &str) {
    let event = match how {
        Releasing::Gone { ran, failed } => Event::Gone {
            place: place.into(),
            worktree: None,
            ran: *ran,
            failed: failed.clone(),
        },
        Releasing::Accepted(failed) => Event::Released {
            place: place.into(),
            worktree: None,
            accepted: Some(failed.clone().unwrap_or_else(|| NEVER_FAILED.into())),
        },
        _ => Event::Released {
            place: place.into(),
            worktree: None,
            accepted: None,
        },
    };
    forget(l, place);
    l.log(now, event);
}

/// One more failed try of `place`'s release, with what failed; held once
/// its tries pass `retries`, and then no longer listed to release.
fn failed_try(
    l: &mut Line,
    place: &str,
    failed: &str,
    (retries, host): &(u32, Option<String>),
    now: &str,
) -> Releasing {
    let i = match l.doc.failed_releases.iter().position(|f| f.place == place) {
        Some(i) => i,
        None => {
            l.doc.failed_releases.push(FailedRelease {
                place: place.into(),
                failed: String::new(),
                tries: 0,
                at: now.into(),
                stopped: false,
                host: host.clone(),
            });
            l.doc.failed_releases.len() - 1
        }
    };
    let f = &mut l.doc.failed_releases[i];
    f.tries += 1;
    f.failed = failed.into();
    f.at = now.into();
    f.stopped |= f.tries > *retries;
    let (tries, held) = (f.tries, f.stopped);
    if held {
        l.doc.release.retain(|p| p != place);
    }
    l.log(
        now,
        Event::ReleaseFailed {
            place: place.into(),
            failed: failed.into(),
            tries,
            held,
        },
    );
    match held {
        true => Releasing::Held {
            failed: failed.into(),
            tries,
        },
        false => Releasing::Failed {
            failed: failed.into(),
            tries,
            of: retries.saturating_add(1),
        },
    }
}

impl Sluice<'_> {
    /// How many more times a failed release of a place on `branch` is
    /// tried, read from the branch's revision as the host holds it, with no
    /// fetch, and the host to name
    /// as the place's maker on a branch whose records are on its remote.
    /// The default bound when the branch names none or cannot be read, so a
    /// branch that cannot be read never stops a release.
    fn release_rules(&self, branch: &str) -> (u32, Option<String>) {
        let rules = match self.seams.branch.held(branch) {
            Ok(Some(tip)) => self.rules_in_force(branch, &tip).ok().flatten(),
            _ => None,
        };
        match rules {
            Some(r) => (r.release_retries, r.signed.then(|| self.peer.name.clone())),
            None => (RELEASE_RETRIES, None),
        }
    }

    /// How many more times a failed release of a place on `branch`
    /// is tried.
    pub(crate) fn release_retries(&self, branch: &str) -> u32 {
        self.release_rules(branch).0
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
        let tries = self.try_releases(&[place.to_string()], None);
        if let Some(e) = tries.stopped {
            return Err(e);
        }
        let mut outcomes = self.write_releases(branch, &tries.tried, |_, _| {})?;
        Ok(outcomes.pop().expect("the one place tried"))
    }

    /// Try the release of each of `places`, in order, by the checkout seam,
    /// writing nothing: a checkout whose working copy is gone has its
    /// stored release run once, and any other its release. Given `budget`,
    /// once that long has passed since the first was tried, no further one
    /// is tried, and the rest are left. A process that stops part way
    /// through a release ends the tries there.
    pub(crate) fn try_releases(&self, places: &[String], budget: Option<Duration>) -> Tries {
        // The clock is read only where a place after the first could be
        // left.
        let until = budget
            .filter(|_| places.len() > 1)
            .and_then(|b| chrono::TimeDelta::from_std(b).ok())
            .map(|b| self.clock.now() + b);
        let mut tries = Tries {
            tried: Vec::new(),
            left: false,
            stopped: None,
        };
        for place in places {
            if !tries.tried.is_empty() && until.is_some_and(|u| self.clock.now() >= u) {
                tries.left = true;
                break;
            }
            match self.try_release(place) {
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

    /// The release of `place` by the checkout seam: run once from what it
    /// holds for the place where its working copy is gone, else run.
    fn try_release(&self, place: &str) -> Result<Releasing> {
        let checkout = self.seams.checkout;
        match checkout.gone(place)? {
            true => checkout.release_gone(place).map(|g| Releasing::Gone {
                ran: g.ran,
                failed: g.failed,
            }),
            false => checkout.release(place).map(|()| Releasing::Released),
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
        mut also: impl FnMut(&mut Line, &[ReleaseOutcome]),
    ) -> Result<Vec<ReleaseOutcome>> {
        let rules = match tried.iter().any(|(_, how)| how.is_err()) {
            true => self.release_rules(branch),
            false => (RELEASE_RETRIES, None),
        };
        // The write's time, asked of the clock only where a place was tried.
        let now = match tried.is_empty() {
            true => String::new(),
            false => self.now(),
        };
        self.update(branch, |l| {
            let outcomes: Vec<ReleaseOutcome> = tried
                .iter()
                .map(|(place, how)| {
                    let how = match how {
                        Ok(how) => {
                            freed(l, place, how, &now);
                            how.clone()
                        }
                        Err(failed) => failed_try(l, place, failed, &rules, &now),
                    };
                    ReleaseOutcome {
                        branch: branch.into(),
                        place: place.clone(),
                        how,
                    }
                })
                .collect();
            also(l, &outcomes);
            Ok(outcomes)
        })
    }

    /// The operator's release of the held checkout `place` on `branch`,
    /// under the branch's lock: its release run once more, whatever its
    /// tries, or with `accept` its failure accepted and the place freed
    /// with nothing run. `None` when the branch's records name no such
    /// place and this host holds none.
    pub fn release_held(
        &self,
        branch: &str,
        place: &str,
        accept: bool,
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
            return self.release_made(branch, place).map(Some);
        }
        let how = match self.seams.checkout.free(place) {
            Ok(()) => Ok(Releasing::Accepted(failure)),
            Err(e) => Err(format!("{e:#}")),
        };
        let mut outcomes = self.write_releases(branch, &[(place.into(), how)], |_, _| {})?;
        Ok(outcomes.pop())
    }

    /// Log in `branch`'s records that `place` was freed at the operator's
    /// accepting what failed of its release.
    pub(crate) fn log_accepted(
        &self,
        branch: &str,
        place: &str,
        worktree: Option<&str>,
        failed: Option<String>,
    ) -> Result<()> {
        if branch.is_empty() {
            return Ok(());
        }
        let now = self.now();
        let event = Event::Released {
            place: place.into(),
            worktree: worktree.map(str::to_string),
            accepted: Some(failed.unwrap_or_else(|| NEVER_FAILED.into())),
        };
        self.update(branch, |l| {
            l.log(&now, event.clone());
            Ok(())
        })
    }
}
