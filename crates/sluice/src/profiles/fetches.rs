//! The host's one fetcher of each repository's remote
//! (`sluice-host-alone-fetches-and-only-when-an-act-asks@6356e2d574f7`,
//! `a-remote-is-asked-once-a-tick-and-an-idle-one-once-a-minute@9a7d29380509`).
//!
//! sluice asks a remote only for an act that needs the remote's state: a
//! round that forms a combination or lands one, a submit, or a refresh a
//! person or an agent asks for. Each ask goes to the repository's
//! [`Fetcher`], one for each repository and remote in the process, which
//! makes one call for all of them:
//!
//! - an ask while a call is under way joins it, and gets its answer;
//! - an ask within one floor of the last call's start, [`FLOOR`], gets that
//!   call's answer, so a burst of acts makes one call;
//! - after a refused call, an ask within the wait, counted from the end of
//!   the refused call, gets that refusal, and no call is made: the wait is
//!   one floor, doubled at each further refusal in a row, to
//!   [`LONGEST_WAIT`] at most; an answered call sets it back to the floor;
//! - an ask that takes a copy of an age, [`Fetcher::ask_older`], makes no
//!   call where an answered call began within that age.
//!
//! Every other read reads the repository as the last call left it. The
//! clock is tokio's, so a test that pauses tokio's clock and moves it
//! moves the floor and the waits.
//!
//! The age of that copy is kept in the host's own state, so a restart
//! keeps it: for each repository and remote, when the last answered call
//! began and ended, and the words of a refusal that stands, in
//! `<common>/sluice-fetched/<remote>.json` ([`CopyAge`];
//! `sluice-host-alone-fetches-and-only-when-an-act-asks@6356e2d574f7`,
//! item 6). The overview gives each remote's, and so does its document on
//! sluice host's socket.

use std::collections::BTreeMap;
use std::path::{Path, PathBuf};
use std::sync::{Arc, Condvar, LazyLock, Mutex};
use std::time::Duration;

use anyhow::{anyhow, Result};
use sluice_seams::{read_refused, ReadRefused};
use tokio::time::Instant;

use crate::Locked as _;

/// The floor: an ask within it of the last call's start joins that call
/// (`a-host-fetches-only-for-an-act-even-under-load@c0d95988d7a2`).
pub const FLOOR: Duration = Duration::from_secs(10);

/// The longest a repository's remote goes unasked after refusals in a row.
pub const LONGEST_WAIT: Duration = Duration::from_secs(60);

/// How often, at most, an ask reads the remote's HEAD for a repository
/// whose `refs/remotes/<remote>/HEAD` is unset.
pub const HEAD_EVERY: Duration = Duration::from_secs(60 * 60);

/// Every repository's fetcher in this process, by its common git directory
/// and its remote's name.
static FETCHERS: LazyLock<Mutex<BTreeMap<(PathBuf, String), Arc<Fetcher>>>> =
    LazyLock::new(Mutex::default);

/// The fetcher of `remote` of the repository whose common git directory is
/// `common`, made at its first ask in this process, keeping the age of the
/// copy where the host last kept it.
pub(crate) fn of(common: &Path, remote: &str) -> Arc<Fetcher> {
    FETCHERS
        .locked()
        .entry((common.to_path_buf(), remote.to_string()))
        .or_insert_with(|| Arc::new(Fetcher::new(FLOOR).keeping(kept_at(common, remote))))
        .clone()
}

/// The age of this host's copy of one remote of a repository, as the
/// overview gives it in `copies`: when the last answered fetch of it began
/// and ended, `null` where none was, and the remote's words while a
/// refusal of a later fetch stands. A reader's age of the copy is the time
/// since `began`.
#[derive(Clone, Debug, Default, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
pub struct CopyAge {
    pub remote: String,
    pub began: Option<String>,
    pub ended: Option<String>,
    pub refused: Option<String>,
}

impl CopyAge {
    /// The copy on one line, as the overview, exec and equip say it: when
    /// its last answered fetch began, or that none was, and the first line
    /// of the remote's words while a refusal of a later fetch stands.
    pub fn words(&self) -> String {
        let remote = &self.remote;
        let mut line = match &self.began {
            Some(at) => format!("{remote} as fetched at {at}"),
            None => format!("{remote} never fetched on this host"),
        };
        if let Some(words) = &self.refused {
            let first = words.lines().next().unwrap_or(words);
            line.push_str(&format!(" · its last fetch was refused: {first}"));
        }
        line
    }
}

/// Where the age of the copy of `remote` of the repository whose common git
/// directory is `common` is kept.
fn kept_at(common: &Path, remote: &str) -> PathBuf {
    common.join("sluice-fetched").join(format!("{remote}.json"))
}

/// The age of the copy of each of `remotes` of the repository whose common
/// git directory is `common`, as the host last kept it, read with no
/// process: an entry for each, with no time where no answered fetch is
/// kept.
pub fn copies(common: &Path, remotes: &[String]) -> Vec<CopyAge> {
    remotes
        .iter()
        .map(|remote| CopyAge {
            remote: remote.clone(),
            ..read_copy(&kept_at(common, remote)).unwrap_or_default()
        })
        .collect()
}

/// The copy kept at `path`; `None` where none is, or it cannot be read.
fn read_copy(path: &Path) -> Option<CopyAge> {
    serde_json::from_slice(&std::fs::read(path).ok()?).ok()
}

/// Move tokio's paused clock past the floor, from a test's core call on
/// the kit's pool for blocking work, so the next ask makes a call.
#[cfg(test)]
pub(crate) fn floor_passes() {
    tokio::runtime::Handle::current().block_on(tokio::time::advance(FLOOR));
}

/// One repository's asks of one remote, made one call at a time, within
/// the floor and the wait after refusals.
pub(crate) struct Fetcher {
    floor: Duration,
    calls: Mutex<Calls>,
    ended: Condvar,
    /// When an ask last read the remote's HEAD.
    head_read: Mutex<Option<Instant>>,
    /// The age of the copy, and the file it is kept in, where it is kept.
    copy: Mutex<(CopyAge, Option<PathBuf>)>,
}

/// What a fetcher knows of its calls.
#[derive(Default)]
struct Calls {
    /// A call is under way.
    flying: bool,
    /// How many calls ended, so an ask that joined one knows its end.
    made: u64,
    /// The last call's start, and its refusal where the remote refused it.
    last: Option<Last>,
    /// The calls refused in a row, up to the last.
    refused: u32,
    /// When the last answered call began.
    answered: Option<Instant>,
}

/// A call that ended: when it began and ended, and how it was refused, if
/// it was.
#[derive(Clone)]
struct Last {
    began: Instant,
    /// When [`Flight::drop`] ended it, from which a refusal's wait counts.
    ended: Instant,
    refused: Option<Refusal>,
}

/// How a call was refused: the remote's refusal, or a failure of sluice's
/// own, which keeps its words.
#[derive(Clone, Debug, PartialEq, Eq)]
pub(crate) enum Refusal {
    Read(ReadRefused),
    Other(String),
}

impl Refusal {
    /// The refusal as a read of `remote`, asking `asked`, that could not be
    /// made: the remote's own as the remote said it, and a failure of
    /// sluice's own in its own words.
    pub(crate) fn read(self, remote: &str, asked: &str) -> ReadRefused {
        match self {
            Refusal::Read(r) => r,
            Refusal::Other(said) => ReadRefused {
                remote: remote.into(),
                asked: asked.into(),
                said,
                note: None,
            },
        }
    }
}

impl Last {
    /// Its answer to an ask that joins it.
    fn answer(&self) -> Result<()> {
        match &self.refused {
            None => Ok(()),
            Some(Refusal::Read(r)) => Err(r.clone().into()),
            Some(Refusal::Other(words)) => Err(anyhow!("{words}")),
        }
    }
}

impl Fetcher {
    pub(crate) fn new(floor: Duration) -> Fetcher {
        Fetcher {
            floor,
            calls: Mutex::default(),
            ended: Condvar::new(),
            head_read: Mutex::default(),
            copy: Mutex::default(),
        }
    }

    /// The same fetcher, keeping the age of its copy in the file `path`,
    /// read from it as the host last kept it.
    fn keeping(self, path: PathBuf) -> Fetcher {
        let copy = read_copy(&path).unwrap_or_default();
        *self.copy.locked() = (copy, Some(path));
        self
    }

    /// The age of the copy, as the last call left it.
    #[cfg(test)]
    pub(crate) fn copy(&self) -> CopyAge {
        self.copy.locked().0.clone()
    }

    /// The age of the copy after a call that began at `began` and ended
    /// now, `refused` with the remote's words where it was, kept in its
    /// file: an answered call's times replace the last, and its refusal
    /// goes; a refused call leaves the times as they were, with its words.
    fn note(&self, began: chrono::DateTime<chrono::Utc>, refused: Option<String>) {
        let mut kept = self.copy.locked();
        let (copy, path) = &mut *kept;
        let at = |t: chrono::DateTime<chrono::Utc>| {
            Some(t.to_rfc3339_opts(chrono::SecondsFormat::Secs, true))
        };
        if refused.is_none() {
            copy.began = at(began);
            copy.ended = at(chrono::Utc::now());
        }
        copy.refused = refused;
        let Some(path) = path else {
            return;
        };
        let written = path
            .parent()
            .map_or(Ok(()), std::fs::create_dir_all)
            .and_then(|()| {
                let tmp = path.with_extension("json.tmp");
                std::fs::write(&tmp, crate::json::line(&serde_json::json!(copy)))?;
                std::fs::rename(&tmp, &*path)
            });
        if let Err(e) = written {
            tracing::warn!(
                "keeping the age of the copy in {} failed: {e}",
                path.display()
            );
        }
    }

    /// Whether an ask may read the remote's HEAD now: none read it within
    /// [`HEAD_EVERY`]. Where it may, the read is marked now.
    pub(crate) fn head_due(&self) -> bool {
        let mut read = self.head_read.locked();
        let now = Instant::now();
        if read.is_some_and(|at| now.saturating_duration_since(at) < HEAD_EVERY) {
            return false;
        }
        *read = Some(now);
        true
    }

    /// An act's ask: `call` made where no call is under way, none began
    /// within the floor and no refusal's wait, counted from the refused
    /// call's end, stands; otherwise the answer of the call that is under
    /// way, or of the last.
    pub(crate) fn ask(&self, call: impl FnOnce() -> Result<()>) -> Result<()> {
        let mut calls = self.calls.locked();
        if calls.flying {
            let joined = calls.made;
            while calls.made == joined {
                calls = self
                    .ended
                    .wait(calls)
                    .unwrap_or_else(std::sync::PoisonError::into_inner);
            }
            return calls.last.as_ref().map_or(Ok(()), Last::answer);
        }
        if let Some(last) = self.standing(&calls) {
            return last.answer();
        }
        calls.flying = true;
        drop(calls);
        let mut flight = Flight {
            fetcher: self,
            began: Instant::now(),
            began_at: chrono::Utc::now(),
            refused: Some(Refusal::Other("the fetch ended before it answered".into())),
        };
        let ran = call();
        flight.refused = ran.as_ref().err().map(|e| match read_refused(e) {
            Some(r) => Refusal::Read(r.clone()),
            None => Refusal::Other(format!("{e:#}")),
        });
        drop(flight);
        ran
    }

    /// The ask of a round that waits on another host or system, which
    /// takes a copy younger than `age`
    /// (`sluice-host-alone-fetches-and-only-when-an-act-asks@34b95f7bcec1`):
    /// where an answered call began within `age` and none is under way,
    /// no call, and the answer is the refusal whose wait stands, if one
    /// does; otherwise an [`ask`](Fetcher::ask), within the floor and the
    /// refusal's wait as every ask is.
    pub(crate) fn ask_older(&self, age: Duration, call: impl FnOnce() -> Result<()>) -> Result<()> {
        let calls = self.calls.locked();
        let young = calls
            .answered
            .is_some_and(|at| Instant::now().saturating_duration_since(at) < age);
        if young && !calls.flying {
            return match &calls.last {
                Some(Last {
                    refused: Some(_), ..
                }) => self.standing(&calls).map_or(Ok(()), Last::answer),
                _ => Ok(()),
            };
        }
        drop(calls);
        self.ask(call)
    }

    /// The refusal that stands: the last call's, where it was refused,
    /// the remote's or sluice's own, until a call is answered.
    pub(crate) fn refusal(&self) -> Option<Refusal> {
        self.calls.locked().last.as_ref()?.refused.clone()
    }

    /// The refusal an ask gets now with no call: the last call's, while
    /// the wait after it stands and no call is under way. None where an
    /// ask now makes a call, joins one, or gets an answered call's answer.
    pub(crate) fn holds_back(&self) -> Option<Refusal> {
        let calls = self.calls.locked();
        if calls.flying {
            return None;
        }
        self.standing(&calls)?.refused.clone()
    }

    /// The last call, where an ask now gets its answer with no call: it
    /// began within the floor, or it was refused and the wait counted
    /// from its end stands.
    fn standing<'a>(&self, calls: &'a Calls) -> Option<&'a Last> {
        let last = calls.last.as_ref()?;
        let (from, wait) = match last.refused {
            None => (last.began, self.floor),
            Some(_) => (last.ended, self.wait(calls.refused)),
        };
        (Instant::now().saturating_duration_since(from) < wait).then_some(last)
    }

    /// How long the remote goes unasked after `refused` calls refused in
    /// a row: one floor after the first, doubled at each further one, to
    /// [`LONGEST_WAIT`] at most.
    fn wait(&self, refused: u32) -> Duration {
        let doubled = 2u32.saturating_pow(refused.saturating_sub(1));
        self.floor.saturating_mul(doubled).min(LONGEST_WAIT)
    }
}

/// A call under way: when it ends, even by a panic, the fetcher knows
/// how, and each ask that joined it is answered.
struct Flight<'a> {
    fetcher: &'a Fetcher,
    began: Instant,
    /// When it began, on the wall clock, for the age of the copy.
    began_at: chrono::DateTime<chrono::Utc>,
    refused: Option<Refusal>,
}

impl Drop for Flight<'_> {
    fn drop(&mut self) {
        self.fetcher.note(
            self.began_at,
            self.refused.as_ref().map(|r| match r {
                Refusal::Read(r) => r.said.clone(),
                Refusal::Other(words) => words.clone(),
            }),
        );
        let mut calls = self.fetcher.calls.locked();
        calls.flying = false;
        calls.made += 1;
        calls.refused = match self.refused {
            Some(_) => calls.refused.saturating_add(1),
            None => 0,
        };
        if self.refused.is_none() {
            calls.answered = Some(self.began);
        }
        calls.last = Some(Last {
            began: self.began,
            ended: Instant::now(),
            refused: self.refused.take(),
        });
        drop(calls);
        self.fetcher.ended.notify_all();
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::sync::atomic::{AtomicUsize, Ordering};

    fn refused() -> anyhow::Error {
        ReadRefused {
            remote: "origin".into(),
            asked: "refs/heads/*".into(),
            said: "fatal: unable to access".into(),
            note: None,
        }
        .into()
    }

    /// `a-host-fetches-only-for-an-act-even-under-load@c0d95988d7a2`: 20
    /// acts within one floor make one call, and acts one floor apart make
    /// one call each.
    #[test]
    fn acts_within_a_floor_make_one_call() {
        weir_resident::kit::run(crate::kit_setup(), |_kit| async move {
            let f = Fetcher::new(FLOOR);
            let made = AtomicUsize::new(0);
            let call = || {
                made.fetch_add(1, Ordering::SeqCst);
                Ok(())
            };
            for _ in 0..20 {
                f.ask(call).unwrap();
                tokio::time::advance(FLOOR / 40).await;
            }
            assert_eq!(made.load(Ordering::SeqCst), 1, "20 acts within a floor");
            for n in 2..=4 {
                tokio::time::advance(FLOOR).await;
                f.ask(call).unwrap();
                assert_eq!(made.load(Ordering::SeqCst), n, "acts a floor apart");
            }
        });
    }

    /// Move tokio's paused clock by `by`, from a test's core call, as a
    /// call that takes `by` does.
    fn pass(by: Duration) {
        tokio::runtime::Handle::current().block_on(tokio::time::advance(by));
    }

    /// After refused calls in a row, the next call waits one floor, then
    /// two, then four, to a minute at most, each counted from the refused
    /// call's end; each ask in the wait gets the refusal, and an answered
    /// call sets the wait back to the floor.
    #[test]
    fn refusals_in_a_row_double_the_wait_to_a_minute() {
        crate::in_kit(|_kit, _| {
            let f = Fetcher::new(FLOOR);
            let made = AtomicUsize::new(0);
            let refusing = || {
                made.fetch_add(1, Ordering::SeqCst);
                pass(Duration::from_secs(3));
                Err(refused())
            };
            let second = Duration::from_secs(1);
            assert!(f.ask(refusing).is_err());
            for (n, floors) in [(2, 1), (3, 2), (4, 4), (5, 6), (6, 6)] {
                pass(FLOOR * floors - second);
                let held = f.ask(refusing).unwrap_err();
                assert!(read_refused(&held).is_some(), "{held:#}");
                assert_eq!(made.load(Ordering::SeqCst), n - 1, "waiting {floors}");
                pass(second);
                assert!(f.ask(refusing).is_err());
                assert_eq!(made.load(Ordering::SeqCst), n, "after {floors}");
            }
            assert!(f.refusal().is_some());
            pass(LONGEST_WAIT);
            f.ask(|| Ok(())).unwrap();
            assert!(f.refusal().is_none());
            pass(FLOOR);
            assert!(f.ask(refusing).is_err());
            let calls = made.load(Ordering::SeqCst);
            pass(FLOOR);
            assert!(f.ask(refusing).is_err());
            assert_eq!(made.load(Ordering::SeqCst), calls + 1, "one floor again");
        });
    }

    /// A refusal's wait counts from its end: after a refusal that took 30
    /// seconds to come, an act 5 seconds after it gets the refusal with no
    /// call, and an act 10 seconds after it makes one.
    #[test]
    fn a_refusals_wait_counts_from_its_end() {
        crate::in_kit(|_kit, _| {
            let f = Fetcher::new(FLOOR);
            let made = AtomicUsize::new(0);
            let refusing = || {
                made.fetch_add(1, Ordering::SeqCst);
                pass(Duration::from_secs(30));
                Err(refused())
            };
            assert!(f.ask(refusing).is_err());
            pass(Duration::from_secs(5));
            let held = f.ask(refusing).unwrap_err();
            assert!(read_refused(&held).is_some(), "{held:#}");
            assert_eq!(made.load(Ordering::SeqCst), 1, "5 seconds after it came");
            pass(Duration::from_secs(5));
            assert!(f.ask(refusing).is_err());
            assert_eq!(made.load(Ordering::SeqCst), 2, "10 seconds after it came");
        });
    }

    /// An ask that takes a copy younger than a minute makes no call where
    /// an answered call began within the minute, and calls once one did
    /// not; within a refusal's wait it gets the refusal, with no call.
    #[test]
    fn an_ask_older_than_its_age_makes_no_call() {
        crate::in_kit(|_kit, _| {
            let minute = Duration::from_secs(60);
            let f = Fetcher::new(FLOOR);
            let made = AtomicUsize::new(0);
            let answering = || {
                made.fetch_add(1, Ordering::SeqCst);
                Ok(())
            };
            let refusing = || {
                made.fetch_add(1, Ordering::SeqCst);
                Err(refused())
            };
            f.ask_older(minute, answering).unwrap();
            assert_eq!(made.load(Ordering::SeqCst), 1, "no answered call yet");
            for _ in 0..5 {
                pass(FLOOR);
                f.ask_older(minute, answering).unwrap();
            }
            assert_eq!(made.load(Ordering::SeqCst), 1, "within the minute");
            pass(FLOOR);
            f.ask_older(minute, answering).unwrap();
            assert_eq!(made.load(Ordering::SeqCst), 2, "a minute after");
            pass(FLOOR);
            assert!(f.ask(refusing).is_err());
            assert_eq!(made.load(Ordering::SeqCst), 3, "an act's ask, refused");
            let held = f.ask_older(minute, answering).unwrap_err();
            assert!(read_refused(&held).is_some(), "{held:#}");
            pass(FLOOR);
            f.ask_older(minute, answering).unwrap();
            assert_eq!(
                made.load(Ordering::SeqCst),
                3,
                "past the wait, within the minute"
            );
            pass(FLOOR * 4);
            assert!(f.ask_older(minute, refusing).is_err());
            assert_eq!(made.load(Ordering::SeqCst), 4, "a minute after the answer");
            pass(FLOOR - Duration::from_secs(1));
            assert!(f.ask_older(minute, answering).is_err());
            assert_eq!(made.load(Ordering::SeqCst), 4, "within the refusal's wait");
        });
    }

    /// A refusal of sluice's own, no remote's, stands in its own words as
    /// the remote's does, and holds an ask back for the wait after it;
    /// once the wait passes, an ask is held back no more, though the
    /// refusal stands until a call is answered.
    #[test]
    fn a_refusal_of_sluices_own_keeps_its_words() {
        weir_resident::kit::run(crate::kit_setup(), |_kit| async move {
            let f = Fetcher::new(FLOOR);
            let words = "locking the fetch failed: busy";
            assert!(f.ask(|| Err(anyhow!("{words}"))).is_err());
            assert_eq!(f.refusal(), Some(Refusal::Other(words.into())));
            let read = f.refusal().unwrap().read("origin", "every branch");
            assert_eq!(
                (read.remote.as_str(), read.said.as_str()),
                ("origin", words)
            );
            assert_eq!(f.holds_back(), f.refusal(), "within the wait");
            tokio::time::advance(FLOOR).await;
            assert_eq!(f.holds_back(), None, "the wait passed");
            assert!(f.refusal().is_some(), "it stands until a call is answered");
            f.ask(|| Ok(())).unwrap();
            assert_eq!((f.refusal(), f.holds_back()), (None, None));
        });
    }

    /// An ask while a call is under way joins it, and gets its answer.
    #[test]
    fn an_ask_in_flight_joins_the_call() {
        let f = Arc::new(Fetcher::new(FLOOR));
        let made = Arc::new(AtomicUsize::new(0));
        let (started, wait) = std::sync::mpsc::channel();
        let (go, release) = std::sync::mpsc::channel::<()>();
        let first = {
            let (f, made) = (f.clone(), made.clone());
            std::thread::spawn(move || {
                f.ask(|| {
                    made.fetch_add(1, Ordering::SeqCst);
                    started.send(()).unwrap();
                    release.recv().unwrap();
                    Err(refused())
                })
            })
        };
        wait.recv().unwrap();
        let joined = {
            let (f, made) = (f.clone(), made.clone());
            std::thread::spawn(move || {
                f.ask(|| {
                    made.fetch_add(1, Ordering::SeqCst);
                    Ok(())
                })
            })
        };
        std::thread::sleep(Duration::from_millis(50));
        go.send(()).unwrap();
        assert!(first.join().unwrap().is_err());
        assert!(joined.join().unwrap().is_err(), "the joined ask's answer");
        assert_eq!(made.load(Ordering::SeqCst), 1);
    }

    /// A call that panics ends its flight: the next ask after the wait
    /// calls again.
    #[test]
    fn a_call_that_panics_ends_its_flight() {
        weir_resident::kit::run(crate::kit_setup(), |_kit| async move {
            let f = Fetcher::new(FLOOR);
            let panicked = std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| {
                f.ask(|| panic!("a fetch that panics"))
            }));
            assert!(panicked.is_err());
            tokio::time::advance(FLOOR).await;
            let made = AtomicUsize::new(0);
            f.ask(|| {
                made.fetch_add(1, Ordering::SeqCst);
                Ok(())
            })
            .unwrap();
            assert_eq!(made.load(Ordering::SeqCst), 1);
        });
    }

    /// `sluice-host-alone-fetches-and-only-when-an-act-asks@6356e2d574f7`,
    /// item 6: the age of the copy is when the last answered call began
    /// and ended, with the remote's words while a refusal stands, kept in
    /// the host's own state, so a fetcher made afresh, as after a restart,
    /// reads it; a repository never fetched has no times.
    #[test]
    fn the_age_of_the_copy_is_kept_across_a_restart() {
        weir_resident::kit::run(crate::kit_setup(), |kit| async move {
            let common = kit.state().join("repo.git");
            let remotes = ["origin".to_string(), "upstream".to_string()];
            let never = copies(&common, &remotes);
            assert_eq!(
                never[0],
                CopyAge {
                    remote: "origin".into(),
                    ..CopyAge::default()
                }
            );
            let f = Fetcher::new(FLOOR).keeping(kept_at(&common, "origin"));
            f.ask(|| Ok(())).unwrap();
            let answered = f.copy();
            assert!(
                answered.began.is_some() && answered.ended.is_some(),
                "{answered:?}"
            );
            assert_eq!(answered.refused, None);
            tokio::time::advance(FLOOR).await;
            assert!(f.ask(|| Err(refused())).is_err());
            let standing = f.copy();
            assert_eq!(standing.began, answered.began, "the last answered call's");
            assert_eq!(standing.refused.as_deref(), Some("fatal: unable to access"));
            let after = Fetcher::new(FLOOR).keeping(kept_at(&common, "origin"));
            assert_eq!(after.copy(), standing, "a restart keeps it");
            let read = copies(&common, &remotes);
            assert_eq!(
                read[0],
                CopyAge {
                    remote: "origin".into(),
                    ..standing
                }
            );
            assert_eq!(
                read[1],
                CopyAge {
                    remote: "upstream".into(),
                    ..CopyAge::default()
                }
            );
            tokio::time::advance(LONGEST_WAIT).await;
            after.ask(|| Ok(())).unwrap();
            assert_eq!(after.copy().refused, None, "an answered call ends it");
        });
    }

    /// One fetcher for each repository and remote.
    #[test]
    fn one_fetcher_for_each_repository_and_remote() {
        let a = of(Path::new("/r/a.git"), "origin");
        assert!(Arc::ptr_eq(&a, &of(Path::new("/r/a.git"), "origin")));
        assert!(!Arc::ptr_eq(&a, &of(Path::new("/r/a.git"), "upstream")));
        assert!(!Arc::ptr_eq(&a, &of(Path::new("/r/b.git"), "origin")));
    }
}
