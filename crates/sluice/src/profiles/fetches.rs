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
//! - after a refused call, an ask within the wait gets that refusal, and
//!   no call is made: the wait is one floor, doubled at each further
//!   refusal in a row, to [`LONGEST_WAIT`] at most, or longer where the
//!   remote's words name a longer wait, which is kept whole; an answered
//!   call sets it back to the floor.
//!
//! Every other read reads the repository as the last call left it. The
//! clock is tokio's, and the wall time is read from one clock of tokio's
//! for the process, so a test that pauses tokio's clock and moves it moves
//! the floor, the waits and every time the fetchers keep.
//!
//! The age of that copy is kept in the host's own state, so a restart
//! keeps it: for each repository and remote, when the last answered call
//! began and ended, and the words of a refusal that stands, in
//! `<common>/sluice-fetched/<remote>.json` ([`CopyAge`];
//! `sluice-host-alone-fetches-and-only-when-an-act-asks@6356e2d574f7`,
//! item 6). The overview gives each remote's, and so does its document on
//! sluice host's socket. Beside it the host keeps the last fetch, answered
//! or refused, the refusals in a row and the end of a wait the remote's
//! words named, so a fetcher made afresh, as after a restart, resumes its
//! floor and its wait ([`Record`];
//! `sluice-host-alone-fetches-and-only-when-an-act-asks@34b95f7bcec1`,
//! item 4).

use std::collections::BTreeMap;
use std::path::{Path, PathBuf};
use std::sync::{Arc, Condvar, LazyLock, Mutex};
use std::time::Duration;

use anyhow::{anyhow, Result};
use sluice_core::Clock as _;
use sluice_seams::{read_refused, ReadRefused};
use tokio::time::Instant;

use super::pushed_refs::ASKED_NAMED;
use crate::host_process::clock::TokioClock;
use crate::Locked as _;

/// The floor: an ask within it of the last call's start joins that call
/// (`a-host-fetches-only-for-an-act-even-under-load@c0d95988d7a2`).
pub const FLOOR: Duration = Duration::from_secs(10);

/// The longest a repository's remote goes unasked after refusals in a row.
pub const LONGEST_WAIT: Duration = Duration::from_secs(60);

/// How often, at most, an ask reads the remote's HEAD for a repository
/// whose `refs/remotes/<remote>/HEAD` is unset.
pub const HEAD_EVERY: Duration = Duration::from_secs(60 * 60);

/// The fetchers' clock: the wall time read from tokio's clock, one for the
/// process, so a test that pauses tokio's clock and moves it moves the age
/// of the copy and every time the fetchers keep.
static CLOCK: LazyLock<TokioClock> = LazyLock::new(TokioClock::new);

/// The wall time now, on the fetchers' clock.
fn wall() -> chrono::DateTime<chrono::Utc> {
    CLOCK.now()
}

/// Every repository's fetcher in this process, by its common git directory
/// and its remote's name.
static FETCHERS: LazyLock<Mutex<BTreeMap<(PathBuf, String), Arc<Fetcher>>>> =
    LazyLock::new(Mutex::default);

/// The fetcher of `remote` of the repository whose common git directory is
/// `common`, made at its first ask in this process, resuming its calls where
/// the host last kept them.
pub(crate) fn of(common: &Path, remote: &str) -> Arc<Fetcher> {
    FETCHERS
        .locked()
        .entry((common.to_path_buf(), remote.to_string()))
        .or_insert_with(|| Arc::new(Fetcher::new(FLOOR).keeping(common, remote)))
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

/// What the host keeps of one remote of a repository, in
/// `<common>/sluice-fetched/<remote>.json`: the age of the copy, which
/// [`copies`] gives alone, and, so a fetcher made afresh resumes its floor
/// and its wait, the last fetch, answered or refused, the refusals in a row
/// up to it, and the end of a wait the remote's words named. A file kept
/// before the last fetch was kept has none of them.
#[derive(Clone, Debug, Default, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
struct Record {
    #[serde(flatten)]
    copy: CopyAge,
    #[serde(default)]
    last_fetch: Option<LastFetch>,
    #[serde(default)]
    refusals_in_a_row: u32,
    #[serde(default)]
    named_wait_until: Option<String>,
}

/// When the last fetch, answered or refused, began and ended.
#[derive(Clone, Debug, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
struct LastFetch {
    began: String,
    ended: String,
}

/// The record kept at `path`; `None` where none is, or it cannot be read.
fn read_record(path: &Path) -> Option<Record> {
    serde_json::from_slice(&std::fs::read(path).ok()?).ok()
}

/// `t` as a record keeps it: RFC 3339, to the second for the age of the
/// copy, which a reader shows, and to the millisecond for the times the
/// floor and the wait are reckoned from.
fn kept(t: chrono::DateTime<chrono::Utc>, to: chrono::SecondsFormat) -> String {
    t.to_rfc3339_opts(to, true)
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
    /// The record of its calls, and the file it is kept in, where it is
    /// kept.
    record: Mutex<(Record, Option<PathBuf>)>,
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
}

impl Calls {
    /// The calls `record` keeps of `remote`: its last fetch, refused in
    /// the remote's words where the record keeps a refusal that stands, with
    /// the end of a wait they named, and the refusals in a row up to it.
    fn resumed(record: &Record, remote: &str) -> Calls {
        let last = record
            .last_fetch
            .as_ref()
            .and_then(|f| instant_of(&f.began))
            .map(|began| Last {
                began,
                refused: record.copy.refused.clone().map(|said| {
                    Refusal::Read(ReadRefused {
                        remote: remote.into(),
                        asked: ASKED_NAMED.into(),
                        said,
                        note: None,
                    })
                }),
                named_until: record.named_wait_until.as_deref().and_then(instant_of),
            });
        Calls {
            last,
            refused: record.refusals_in_a_row,
            ..Calls::default()
        }
    }
}

/// The instant of tokio's clock the wall time `at`, as a record keeps it,
/// stands for: as far before now, or after it, as `at` is from the wall time
/// now. `None` where it does not read, or lies before any instant the clock
/// holds, so long ago that no floor or wait of it stands.
fn instant_of(at: &str) -> Option<Instant> {
    let at = chrono::DateTime::parse_from_rfc3339(at)
        .ok()?
        .with_timezone(&chrono::Utc);
    let (now, wall_now) = (Instant::now(), wall());
    match (at - wall_now).to_std() {
        Ok(ahead) => now.checked_add(ahead),
        Err(_) => now.checked_sub((wall_now - at).to_std().ok()?),
    }
}

/// A call that ended: when it began, how it was refused, if it was, and
/// when a wait the remote's words named ends.
#[derive(Clone)]
struct Last {
    began: Instant,
    refused: Option<Refusal>,
    named_until: Option<Instant>,
}

/// How a call was refused: the remote's refusal, or a failure of sluice's
/// own in its words.
#[derive(Clone)]
enum Refusal {
    Read(ReadRefused),
    Other(String),
}

impl Refusal {
    /// Its words: the remote's, or sluice's own.
    fn words(&self) -> &str {
        match self {
            Refusal::Read(r) => &r.said,
            Refusal::Other(words) => words,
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
    fn new(floor: Duration) -> Fetcher {
        Fetcher {
            floor,
            calls: Mutex::default(),
            ended: Condvar::new(),
            head_read: Mutex::default(),
            record: Mutex::default(),
        }
    }

    /// The same fetcher, the one of `remote` of the repository whose common
    /// git directory is `common`, keeping the record of its calls in the
    /// host's state and resuming them from it as the host last kept it: its
    /// last call and its refusals in a row, each wall time an instant of
    /// tokio's clock as far before now, so the floor and the wait run on as
    /// for a call made in this process. A record with no last fetch, one
    /// kept before the last fetch was, resumes nothing.
    fn keeping(self, common: &Path, remote: &str) -> Fetcher {
        let path = kept_at(common, remote);
        let record = read_record(&path).unwrap_or_default();
        *self.calls.locked() = Calls::resumed(&record, remote);
        *self.record.locked() = (record, Some(path));
        self
    }

    /// The age of the copy, as the last call left it.
    #[cfg(test)]
    pub(crate) fn copy(&self) -> CopyAge {
        self.record.locked().0.copy.clone()
    }

    /// The record after a call that began at `began` and ended at `ended`,
    /// `refused` with the remote's words where it was, the `in_a_row`th
    /// refused in a row, and a wait its words named ending at
    /// `named_until`, kept in its file. An answered call's times replace
    /// the age of the copy, and its refusal goes; a refused call leaves
    /// them as they were, with its words. Either is the last fetch.
    fn note(
        &self,
        (began, ended): (chrono::DateTime<chrono::Utc>, chrono::DateTime<chrono::Utc>),
        refused: Option<String>,
        in_a_row: u32,
        named_until: Option<chrono::DateTime<chrono::Utc>>,
    ) {
        use chrono::SecondsFormat::{Millis, Secs};
        let mut held = self.record.locked();
        let (record, path) = &mut *held;
        if refused.is_none() {
            record.copy.began = Some(kept(began, Secs));
            record.copy.ended = Some(kept(ended, Secs));
        }
        record.copy.refused = refused;
        record.last_fetch = Some(LastFetch {
            began: kept(began, Millis),
            ended: kept(ended, Millis),
        });
        record.refusals_in_a_row = in_a_row;
        record.named_wait_until = named_until.map(|t| kept(t, Millis));
        let Some(path) = path else {
            return;
        };
        let written = path
            .parent()
            .map_or(Ok(()), std::fs::create_dir_all)
            .and_then(|()| {
                let tmp = path.with_extension("json.tmp");
                std::fs::write(&tmp, crate::json::line(&serde_json::json!(record)))?;
                std::fs::rename(&tmp, &*path)
            });
        if let Err(e) = written {
            tracing::warn!(
                "keeping the record of the last fetch in {} failed: {e}",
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
    /// within the floor and no refusal's wait stands, nor a wait the
    /// remote's words named; otherwise the answer of the call that is under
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
        if let Some(last) = &calls.last {
            let now = Instant::now();
            let since = now.saturating_duration_since(last.began);
            let unasked = match last.refused {
                None => since < self.floor,
                Some(_) => {
                    since < self.wait(calls.refused)
                        || last.named_until.is_some_and(|until| now < until)
                }
            };
            if unasked {
                return last.answer();
            }
        }
        calls.flying = true;
        drop(calls);
        let mut flight = Flight {
            fetcher: self,
            began: Instant::now(),
            began_at: wall(),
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

    /// The refusal that stands: the last call's, where the remote refused
    /// it.
    pub(crate) fn refusal(&self) -> Option<ReadRefused> {
        let calls = self.calls.locked();
        match calls.last.as_ref()?.refused.as_ref()? {
            Refusal::Read(r) => Some(r.clone()),
            Refusal::Other(_) => None,
        }
    }

    /// How long the remote goes unasked after `refused` calls refused in
    /// a row: one floor after the first, doubled at each further one, to
    /// [`LONGEST_WAIT`] at most.
    fn wait(&self, refused: u32) -> Duration {
        let doubled = 2u32.saturating_pow(refused.saturating_sub(1));
        self.floor.saturating_mul(doubled).min(LONGEST_WAIT)
    }
}

/// The wait a refusal's `words` name, where they name one: `Retry-After:
/// <n>`, in seconds, or `retry after <n>` or `try again in <n>` followed by
/// `second`, `seconds`, `minute` or `minutes`, in any case; the longest,
/// where they name more than one.
fn named_wait(words: &str) -> Option<Duration> {
    let words = words.to_lowercase();
    let mut named: Option<u64> = None;
    let mut found = |secs: u64| named = Some(named.map_or(secs, |n| n.max(secs)));
    let lead = "retry-after:";
    for (at, _) in words.match_indices(lead) {
        if let Some((n, _)) = number(&words[at + lead.len()..]) {
            found(n);
        }
    }
    for lead in ["retry after", "try again in"] {
        for (at, _) in words.match_indices(lead) {
            let Some((n, unit)) = number(&words[at + lead.len()..]) else {
                continue;
            };
            let unit = unit.trim_start();
            if unit.starts_with("minute") {
                found(n.saturating_mul(60));
            } else if unit.starts_with("second") {
                found(n);
            }
        }
    }
    named.map(Duration::from_secs)
}

/// The whole number `text` starts with, after any spaces, and the words
/// after it.
fn number(text: &str) -> Option<(u64, &str)> {
    let text = text.trim_start();
    let end = text
        .find(|c: char| !c.is_ascii_digit())
        .unwrap_or(text.len());
    Some((text[..end].parse().ok()?, &text[end..]))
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
        let (ended, ended_at) = (Instant::now(), wall());
        let refused = self.refused.take();
        let in_a_row = match refused {
            Some(_) => self.fetcher.calls.locked().refused.saturating_add(1),
            None => 0,
        };
        // A wait the remote's words named, from the end of the call they
        // answered, kept whole: on tokio's clock and on the wall's.
        let named = match &refused {
            Some(Refusal::Read(r)) => named_wait(&r.said),
            _ => None,
        };
        let named_until = named.and_then(|d| ended.checked_add(d));
        let named_until_at = named
            .and_then(|d| chrono::TimeDelta::from_std(d).ok())
            .and_then(|d| ended_at.checked_add_signed(d));
        self.fetcher.note(
            (self.began_at, ended_at),
            refused.as_ref().map(|r| r.words().to_string()),
            in_a_row,
            named_until_at,
        );
        let mut calls = self.fetcher.calls.locked();
        calls.flying = false;
        calls.made += 1;
        calls.refused = in_a_row;
        calls.last = Some(Last {
            began: self.began,
            refused,
            named_until,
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

    /// After refused calls in a row, the next call waits one floor, then
    /// two, then four, to a minute at most; each ask in the wait gets the
    /// refusal, and an answered call sets the wait back to the floor.
    #[test]
    fn refusals_in_a_row_double_the_wait_to_a_minute() {
        weir_resident::kit::run(crate::kit_setup(), |_kit| async move {
            let f = Fetcher::new(FLOOR);
            let made = AtomicUsize::new(0);
            let refusing = || {
                made.fetch_add(1, Ordering::SeqCst);
                Err(refused())
            };
            let second = Duration::from_secs(1);
            assert!(f.ask(refusing).is_err());
            for (n, floors) in [(2, 1), (3, 2), (4, 4), (5, 6), (6, 6)] {
                tokio::time::advance(FLOOR * floors - second).await;
                let held = f.ask(refusing).unwrap_err();
                assert!(read_refused(&held).is_some(), "{held:#}");
                assert_eq!(made.load(Ordering::SeqCst), n - 1, "waiting {floors}");
                tokio::time::advance(second).await;
                assert!(f.ask(refusing).is_err());
                assert_eq!(made.load(Ordering::SeqCst), n, "after {floors}");
            }
            assert!(f.refusal().is_some());
            tokio::time::advance(LONGEST_WAIT).await;
            f.ask(|| Ok(())).unwrap();
            assert!(f.refusal().is_none());
            tokio::time::advance(FLOOR).await;
            assert!(f.ask(refusing).is_err());
            let calls = made.load(Ordering::SeqCst);
            tokio::time::advance(FLOOR).await;
            assert!(f.ask(refusing).is_err());
            assert_eq!(made.load(Ordering::SeqCst), calls + 1, "one floor again");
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
            let f = Fetcher::new(FLOOR).keeping(&common, "origin");
            let file = || -> serde_json::Value {
                serde_json::from_slice(&std::fs::read(kept_at(&common, "origin")).unwrap()).unwrap()
            };
            let at = |v: &serde_json::Value| {
                chrono::DateTime::parse_from_rfc3339(v.as_str().unwrap()).unwrap()
            };
            f.ask(|| Ok(())).unwrap();
            let first = file();
            assert_eq!(first["refusals_in_a_row"], 0, "{first}");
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
            let file = file();
            let last = &file["last_fetch"];
            assert_eq!(
                at(&last["began"]) - at(&first["last_fetch"]["began"]),
                chrono::TimeDelta::from_std(FLOOR).unwrap(),
                "the refused fetch is the last, a floor after the answered one: {file}"
            );
            assert_eq!(at(&last["ended"]), at(&last["began"]), "{file}");
            assert_eq!(file["refusals_in_a_row"], 1, "{file}");
            assert_eq!(file["named_wait_until"], serde_json::Value::Null, "{file}");
            let after = Fetcher::new(FLOOR).keeping(&common, "origin");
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
            let read = |at: &Option<String>| {
                chrono::DateTime::parse_from_rfc3339(at.as_deref().unwrap()).unwrap()
            };
            assert_eq!(
                read(&after.copy().began) - read(&answered.began),
                chrono::TimeDelta::from_std(FLOOR + LONGEST_WAIT).unwrap(),
                "the times move with tokio's paused clock"
            );
        });
    }

    /// `sluice-host-alone-fetches-and-only-when-an-act-asks@34b95f7bcec1`,
    /// item 4: a fetcher made afresh, as after a restart, resumes the floor
    /// and the wait from the record of the last fetch. An ask within the
    /// floor after an answered fetch makes no call; asks within the wait
    /// after three refusals in a row each get the refusal with no call, and
    /// a fourth refusal waits a minute. A record kept before the last fetch
    /// was resumes nothing.
    #[test]
    fn the_floor_and_the_wait_resume_after_a_restart() {
        weir_resident::kit::run(crate::kit_setup(), |kit| async move {
            let second = Duration::from_secs(1);
            let made = AtomicUsize::new(0);
            let answering = || {
                made.fetch_add(1, Ordering::SeqCst);
                Ok(())
            };
            let refusing = || {
                made.fetch_add(1, Ordering::SeqCst);
                Err(refused())
            };
            let calls = || made.load(Ordering::SeqCst);

            // A restart within the floor.
            let common = kit.state().join("floor.git");
            Fetcher::new(FLOOR)
                .keeping(&common, "origin")
                .ask(answering)
                .unwrap();
            tokio::time::advance(FLOOR / 2).await;
            let after = Fetcher::new(FLOOR).keeping(&common, "origin");
            after.ask(answering).unwrap();
            assert_eq!(
                calls(),
                1,
                "within the floor of the fetch before the restart"
            );
            tokio::time::advance(FLOOR / 2).await;
            after.ask(answering).unwrap();
            assert_eq!(calls(), 2, "a floor after it");

            // A restart within the wait after three refusals in a row.
            let common = kit.state().join("wait.git");
            let before = Fetcher::new(FLOOR).keeping(&common, "origin");
            for floors in [1, 2] {
                assert!(before.ask(refusing).is_err());
                tokio::time::advance(FLOOR * floors).await;
            }
            assert!(before.ask(refusing).is_err());
            assert_eq!(calls(), 5, "three refusals in a row");
            tokio::time::advance(FLOOR).await;
            let after = Fetcher::new(FLOOR).keeping(&common, "origin");
            for _ in 0..3 {
                let held = after.ask(refusing).unwrap_err();
                let r = read_refused(&held).expect("the refusal");
                assert_eq!(r.said, "fatal: unable to access");
                assert_eq!(calls(), 5, "within the third's wait of four floors");
                tokio::time::advance(FLOOR - second).await;
            }
            tokio::time::advance(second * 3).await;
            assert!(after.ask(refusing).is_err());
            assert_eq!(calls(), 6, "once the third's wait ends");
            tokio::time::advance(LONGEST_WAIT - second).await;
            assert!(after.ask(refusing).is_err());
            assert_eq!(calls(), 6, "a fourth refusal waits a minute");
            tokio::time::advance(second).await;
            assert!(after.ask(refusing).is_err());
            assert_eq!(calls(), 7, "a minute after the fourth");

            // A record kept before the last fetch was resumes nothing.
            let common = kit.state().join("older.git");
            std::fs::create_dir_all(common.join("sluice-fetched")).unwrap();
            let older = serde_json::json!({
                "remote": "origin",
                "began": crate::kit_now(&kit).to_rfc3339(),
                "ended": crate::kit_now(&kit).to_rfc3339(),
                "refused": "fatal: unable to access",
            });
            std::fs::write(kept_at(&common, "origin"), older.to_string()).unwrap();
            Fetcher::new(FLOOR)
                .keeping(&common, "origin")
                .ask(answering)
                .unwrap();
            assert_eq!(calls(), 8, "nothing resumed");
        });
    }

    /// `sluice-host-alone-fetches-and-only-when-an-act-asks@34b95f7bcec1`,
    /// item 4: where a refusal's words name a wait longer than the wait
    /// after refusals in a row, the remote goes unasked for all of it, past
    /// the minute, each ask in it getting the refusal; a shorter named wait
    /// changes nothing.
    #[test]
    fn a_wait_the_remote_names_is_kept_where_it_is_longer() {
        let minutes = |n: u64| Some(Duration::from_secs(n * 60));
        assert_eq!(named_wait("Retry-After: 300"), minutes(5));
        assert_eq!(named_wait("retry-after:2"), Some(Duration::from_secs(2)));
        assert_eq!(named_wait("RETRY AFTER 2 Minutes"), minutes(2));
        assert_eq!(
            named_wait("try again in 1 second"),
            Some(Duration::from_secs(1))
        );
        assert_eq!(named_wait("try again in 5"), None, "no unit");
        assert_eq!(named_wait("retry-after: soon"), None);
        assert_eq!(named_wait("fatal: unable to access"), None);
        weir_resident::kit::run(crate::kit_setup(), |kit| async move {
            let second = Duration::from_secs(1);
            let made = AtomicUsize::new(0);
            let refusing = |said: &'static str| {
                let made = &made;
                move || {
                    made.fetch_add(1, Ordering::SeqCst);
                    Err(ReadRefused {
                        remote: "origin".into(),
                        asked: "refs/heads/*".into(),
                        said: said.into(),
                        note: None,
                    }
                    .into())
                }
            };
            let calls = || made.load(Ordering::SeqCst);

            // The remote names five minutes.
            let five = "remote: rate limit exceeded, try again in 5 minutes";
            let common = kit.state().join("five.git");
            let f = Fetcher::new(FLOOR).keeping(&common, "origin");
            assert!(f.ask(refusing(five)).is_err());
            let file: serde_json::Value =
                serde_json::from_slice(&std::fs::read(kept_at(&common, "origin")).unwrap())
                    .unwrap();
            let at = |v: &serde_json::Value| {
                chrono::DateTime::parse_from_rfc3339(v.as_str().unwrap()).unwrap()
            };
            assert_eq!(
                at(&file["named_wait_until"]) - at(&file["last_fetch"]["ended"]),
                chrono::TimeDelta::minutes(5),
                "{file}"
            );
            for _ in 0..29 {
                tokio::time::advance(FLOOR).await;
                let held = f.ask(refusing(five)).unwrap_err();
                assert_eq!(read_refused(&held).expect("the refusal").said, five);
            }
            tokio::time::advance(FLOOR - second).await;
            assert!(f.ask(refusing(five)).is_err());
            assert_eq!(calls(), 1, "no call for five minutes");
            tokio::time::advance(second).await;
            assert!(f.ask(refusing(five)).is_err());
            assert_eq!(calls(), 2, "the first ask after them");

            // The remote names a shorter wait.
            let f = Fetcher::new(FLOOR);
            assert!(f.ask(refusing("Retry-After: 3")).is_err());
            tokio::time::advance(FLOOR - second).await;
            assert!(f.ask(refusing("Retry-After: 3")).is_err());
            assert_eq!(calls(), 3, "one floor, as for a refusal that names none");
            tokio::time::advance(second).await;
            assert!(f.ask(refusing("Retry-After: 3")).is_err());
            assert_eq!(calls(), 4);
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
