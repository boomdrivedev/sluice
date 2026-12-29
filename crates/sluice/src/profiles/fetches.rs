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
//!   [`LONGEST_WAIT`] at most, or longer where the remote's words name a
//!   longer wait, which is kept whole; an answered call sets it back to the
//!   floor;
//! - an ask that takes a copy of an age, [`Fetcher::ask_older`], makes no
//!   call where an answered call began within that age.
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
//! wait, while the first ask after a restart makes a call ([`Record`];
//! `sluice-host-alone-fetches-and-only-when-an-act-asks@34b95f7bcec1`,
//! item 4).

use std::collections::BTreeMap;
use std::path::{Path, PathBuf};
use std::sync::atomic::AtomicBool;
use std::sync::{Arc, Condvar, LazyLock, Mutex};
use std::time::Duration;

use anyhow::{anyhow, Context as _, Result};
use sluice_core::Clock as _;
use sluice_seams::{read_refused, ReadRefused};
use tokio::time::Instant;

use super::places;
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

/// The wall time now, on the fetchers' clock. The age of the copy is kept
/// in it, and the refresh and the early check read their interval against
/// it.
pub(crate) fn wall() -> chrono::DateTime<chrono::Utc> {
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

impl CopyAge {
    /// The copy on one line, as the overview, exec, equip and refresh say
    /// it: when its last answered fetch began, or that none was, and the
    /// first line of the remote's words while a refusal of a later fetch
    /// stands.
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

/// Whether the last answered fetch of `copy` began within `interval` of
/// the fetchers' clock now ([`wall`]); false where none is kept or its time
/// does not read. The refresh and the early check read their interval so,
/// so a test that moves a paused clock moves both.
pub(crate) fn began_within(copy: &CopyAge, interval: Duration) -> bool {
    let Some(began) = copy
        .began
        .as_deref()
        .and_then(|b| chrono::DateTime::parse_from_rfc3339(b).ok())
    else {
        return false;
    };
    let since = wall().signed_duration_since(began.with_timezone(&chrono::Utc));
    since < chrono::TimeDelta::from_std(interval).unwrap_or(chrono::TimeDelta::MAX)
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

/// `remote`'s fetcher forgotten, as when sluice host starts again: the next
/// one is made from what the host kept.
#[cfg(test)]
pub(crate) fn starts_again(common: &Path, remote: &str) {
    let of = (common.to_path_buf(), remote.to_string());
    FETCHERS.locked().remove(&of).expect("a fetcher");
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
    /// The repository's common git directory and the remote's name, which
    /// a hold of its remote host names.
    repository: PathBuf,
    remote: String,
    /// Whether signed results count on a branch of the remote.
    signed: AtomicBool,
    /// Which repository the copy is known to be of.
    copy_of: Mutex<CopyOf>,
}

/// Which repository a copy of a remote is known to be of. It is kept for the
/// life of the process alone, so after each start a whole fetch comes before
/// any signed result.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub(crate) enum CopyOf {
    /// No whole fetch ended in this process.
    #[default]
    Unread,
    /// The last whole fetch, and each one after it, went to the remote's own.
    Own,
    /// A fetch since went to another, and why that is so.
    Elsewhere(String),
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
    /// The last flight's refusal, which each ask that joined it gets:
    /// `None` where the remote answered it.
    outcome: Option<Refusal>,
}

impl Calls {
    /// The calls `record` keeps of `remote`: its last fetch, refused in
    /// the remote's words where the record keeps a refusal that stands, with
    /// the end of a wait they named, the refusals in a row up to it, and
    /// when the last answered fetch began, the age of the copy.
    fn resumed(record: &Record, remote: &str) -> Calls {
        let last = record
            .last_fetch
            .as_ref()
            .and_then(|f| Some((instant_of(&f.began)?, instant_of(&f.ended)?)))
            .map(|(began, ended)| Last {
                began,
                ended,
                refused: record.copy.refused.clone().map(|said| {
                    Refusal::Read(ReadRefused {
                        remote: remote.into(),
                        asked: ASKED_NAMED.into(),
                        said,
                        note: None,
                    })
                }),
                named_until: record.named_wait_until.as_deref().and_then(instant_of),
                earlier: true,
            });
        Calls {
            last,
            refused: record.refusals_in_a_row,
            answered: record.copy.began.as_deref().and_then(instant_of),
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

/// A call that ended: when it began and ended, how it was refused, if it
/// was, and when a wait the remote's words named ends.
#[derive(Clone)]
struct Last {
    began: Instant,
    /// When [`Flight::drop`] ended it, from which a refusal's wait counts.
    ended: Instant,
    refused: Option<Refusal>,
    named_until: Option<Instant>,
    /// It was made before this process started, and is read from the record.
    earlier: bool,
}

/// How a call was refused: the remote's refusal, or a failure of sluice's
/// own, which keeps its words.
#[derive(Clone, Debug, PartialEq, Eq)]
pub(crate) enum Refusal {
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

    /// It as an ask's error.
    fn error(&self) -> anyhow::Error {
        match self {
            Refusal::Read(r) => r.clone().into(),
            Refusal::Other(words) => anyhow!("{words}"),
        }
    }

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
        self.refused.as_ref().map_or(Ok(()), |r| Err(r.error()))
    }
}

impl Fetcher {
    pub(crate) fn new(floor: Duration) -> Fetcher {
        Fetcher {
            floor,
            calls: Mutex::default(),
            ended: Condvar::new(),
            head_read: Mutex::default(),
            record: Mutex::default(),
            repository: PathBuf::new(),
            remote: String::new(),
            signed: AtomicBool::new(false),
            copy_of: Mutex::default(),
        }
    }

    /// Whether signed results count on a branch of the remote, as a read of
    /// them in this process has marked: then no push of sluice's goes to
    /// another repository.
    pub(crate) fn is_signed(&self) -> bool {
        self.signed.load(std::sync::atomic::Ordering::SeqCst)
    }

    pub(crate) fn mark_signed(&self) {
        self.signed.store(true, std::sync::atomic::Ordering::SeqCst);
    }

    /// Which repository the copy is known to be of.
    pub(crate) fn copy_of(&self) -> CopyOf {
        self.copy_of.locked().clone()
    }

    /// Keeps where a fetch went: `why` where it was to another repository,
    /// and otherwise nothing where it was a `whole` one, which replaces every
    /// ref of the copy.
    pub(crate) fn went(&self, why: Option<String>, whole: bool) {
        match why {
            Some(why) => *self.copy_of.locked() = CopyOf::Elsewhere(why),
            None if whole => *self.copy_of.locked() = CopyOf::Own,
            None => {}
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
        Fetcher {
            repository: common.to_path_buf(),
            remote: remote.into(),
            ..self
        }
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
    /// within the floor and no refusal's wait, counted from the refused
    /// call's end, stands, nor a wait the remote's words named; otherwise
    /// the answer of the call that is under way, or of the last.
    ///
    /// An answer from before this process started answers no ask, though the
    /// floor after it stands: which repository that fetch went to is known to
    /// the process that made it alone ([`CopyOf`]), and an act forms what this
    /// host then signs. This departs from
    /// `sluice-host-alone-fetches-and-only-when-an-act-asks@c45a9078d6ce`,
    /// item 4, by one call for each remote at a start. A refusal's wait from
    /// before it stands.
    ///
    /// Where the remote's address names a remote host and its holds are
    /// kept, `on`, an ask that would make a call while a hold of that host
    /// stands makes none, and gets the hold's refusal; its last call and its
    /// refusals in a row stay as they were. A call the remote refuses for
    /// the sign-in or the rate holds the host until this repository's wait
    /// ends, every repository on it with it.
    pub(crate) fn ask(
        &self,
        on: Option<OnHost<'_>>,
        call: impl FnOnce() -> Result<()>,
    ) -> Result<()> {
        let mut calls = self.calls.locked();
        if calls.flying {
            let joined = calls.made;
            while calls.made == joined {
                calls = self
                    .ended
                    .wait(calls)
                    .unwrap_or_else(std::sync::PoisonError::into_inner);
            }
            return calls.outcome.as_ref().map_or(Ok(()), |r| Err(r.error()));
        }
        if calls
            .last
            .as_ref()
            .is_some_and(|l| l.earlier && l.refused.is_none())
        {
            calls.last = None;
        }
        if let Some(last) = self.standing(&calls) {
            return last.answer();
        }
        if let Some(hold) = on.and_then(|on| on.holds.held(on.host)) {
            return Err(hold.refusal(&self.remote, ASKED_NAMED).into());
        }
        calls.flying = true;
        drop(calls);
        let mut flight = Flight {
            fetcher: self,
            on,
            began: Instant::now(),
            began_at: wall(),
            refused: Some(Refusal::Other("the fetch ended before it answered".into())),
            held: false,
        };
        let ran = call();
        let refused = ran.as_ref().err().and_then(read_refused);
        // A try that met a hold of the host begun since this ask read none
        // made no call either.
        flight.held = on.is_some_and(|on| {
            refused.is_some_and(|r| {
                on.holds
                    .held(on.host)
                    .is_some_and(|h| r.note.as_deref() == Some(h.note().as_str()))
            })
        });
        flight.refused = ran.as_ref().err().map(|e| match refused {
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
    /// does; otherwise an [`ask`](Fetcher::ask), within the floor, the
    /// refusal's wait and the hold of the remote host, `on`, as every ask
    /// is.
    pub(crate) fn ask_older(
        &self,
        age: Duration,
        on: Option<OnHost<'_>>,
        call: impl FnOnce() -> Result<()>,
    ) -> Result<()> {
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
        self.ask(on, call)
    }

    /// The ask that comes before any signed result: none where a whole fetch
    /// ended in this process, and otherwise an [`ask`](Fetcher::ask).
    pub(crate) fn ask_first(
        &self,
        on: Option<OnHost<'_>>,
        call: impl FnOnce() -> Result<()>,
    ) -> Result<()> {
        if self.copy_of() != CopyOf::Unread {
            return Ok(());
        }
        self.ask(on, call)
    }

    /// The refusal that stands: the last call's, where it was refused,
    /// the remote's or sluice's own, until a call is answered.
    pub(crate) fn refusal(&self) -> Option<Refusal> {
        self.calls.locked().last.as_ref()?.refused.clone()
    }

    /// The refusal an ask gets now with no call, as [`Fetcher::ask`] gives
    /// it, told the remote host as an ask is, `on`: the last call's, while
    /// the wait after it stands and no call is under way, or else the hold
    /// of the remote host while it stands. None where an ask now makes a
    /// call, joins one, or gets an answered call's answer.
    pub(crate) fn holds_back(&self, on: Option<OnHost<'_>>) -> Option<Refusal> {
        let calls = self.calls.locked();
        if calls.flying {
            return None;
        }
        if let Some(last) = self.standing(&calls) {
            return last.refused.clone();
        }
        let hold = on.and_then(|on| on.holds.held(on.host))?;
        Some(Refusal::Read(hold.refusal(&self.remote, ASKED_NAMED)))
    }

    /// The last call, where an ask now gets its answer with no call: it
    /// began within the floor, or it was refused and the wait counted from
    /// its end stands, or a wait the remote's words named stands.
    fn standing<'a>(&self, calls: &'a Calls) -> Option<&'a Last> {
        let last = calls.last.as_ref()?;
        let now = Instant::now();
        let stands = match last.refused {
            None => now.saturating_duration_since(last.began) < self.floor,
            Some(_) => {
                now.saturating_duration_since(last.ended) < self.wait(calls.refused)
                    || last.named_until.is_some_and(|until| now < until)
            }
        };
        stands.then_some(last)
    }

    /// How long the remote goes unasked after `refused` calls refused in
    /// a row: one floor after the first, doubled at each further one, to
    /// [`LONGEST_WAIT`] at most.
    fn wait(&self, refused: u32) -> Duration {
        let doubled = 2u32.saturating_pow(refused.saturating_sub(1));
        self.floor.saturating_mul(doubled).min(LONGEST_WAIT)
    }
}

/// The user's own directory, as the host's reads of a remote share it
/// across every sluice host process of the user: `/tmp/sluice-<uid>`
/// ([`places::user_scratch`]), or the folder the tests name in its stead
/// ([`places::USER_SCRATCH_VAR`]). It keeps the hold of each remote host
/// in `fetch-holds/`, and the host's slots for reads of a remote in
/// `fetching/`, each folder made the user's own as the checkouts' scratch
/// is made (`places::make_own`).
#[derive(Clone, Debug)]
pub struct UserDir(PathBuf);

/// Set once sluice host said why the user's own directory keeps no hold.
static UNSHARED: AtomicBool = AtomicBool::new(false);

impl UserDir {
    /// The user's own directory, or the folder the tests name in its
    /// stead; `None`, said one time, where it cannot be found.
    pub fn named() -> Option<UserDir> {
        if let Some(dir) = std::env::var_os(places::USER_SCRATCH_VAR).filter(|d| !d.is_empty()) {
            return Some(UserDir(dir.into()));
        }
        places::user_scratch()
            .map_err(|e| unshared(&e))
            .ok()
            .map(UserDir)
    }

    /// `dir`, standing for the user's own directory.
    #[cfg(test)]
    pub(crate) fn at(dir: PathBuf) -> UserDir {
        UserDir(dir)
    }

    /// The folder `name` in it, it and the folder made the user's own, or
    /// `None`, said one time, where either fails that check.
    fn own(&self, name: &str) -> Option<PathBuf> {
        let dir = self.0.join(name);
        places::make_own(&self.0)
            .and_then(|()| places::make_own(&dir))
            .map_err(|e| unshared(&e))
            .ok()
            .map(|()| dir)
    }

    /// The holds of remote hosts it keeps.
    pub(crate) fn holds(&self) -> Option<Holds> {
        self.own("fetch-holds").map(Holds::at)
    }

    /// The host's slots for reads of a remote it keeps.
    pub(crate) fn slots(&self) -> Option<Slots> {
        self.own("fetching").map(|dir| Slots { dir })
    }
}

/// The most reads of a remote, fetches and listings, that run at one time
/// on a host, across every repository and every sluice host process of the
/// user (`sluice-host-alone-fetches-and-only-when-an-act-asks@34b95f7bcec1`,
/// item 4).
pub(crate) const READS_AT_ONCE: usize = 4;

/// The host's slots for reads of a remote: `fetching/1.lock` to
/// `fetching/4.lock` in the user's own directory, file locks, so the kernel
/// lets a slot go with the process that held it.
#[derive(Clone, Debug)]
pub(crate) struct Slots {
    dir: PathBuf,
}

/// A slot of the host's for one read of a remote, held until it is
/// dropped.
pub(crate) struct Slot {
    _held: std::fs::File,
}

impl Slots {
    /// The folder the slots are in.
    pub(crate) fn dir(&self) -> &Path {
        &self.dir
    }

    /// One slot, the first free, each tried in turn in steps of 20 ms for
    /// as long as `limit`: `None` where none came free in that time.
    pub(crate) fn take(&self, limit: Duration) -> Result<Option<Slot>> {
        let mut files = (1..=READS_AT_ONCE)
            .map(|n| {
                let path = self.dir.join(format!("{n}.lock"));
                std::fs::OpenOptions::new()
                    .create(true)
                    .truncate(false)
                    .write(true)
                    .open(&path)
                    .with_context(|| format!("opening {}", path.display()))
            })
            .collect::<Result<Vec<_>>>()?;
        let until = std::time::Instant::now() + limit;
        loop {
            let mut free = None;
            for (at, file) in files.iter().enumerate() {
                match file.try_lock() {
                    Ok(()) => {
                        free = Some(at);
                        break;
                    }
                    Err(std::fs::TryLockError::WouldBlock) => {}
                    Err(std::fs::TryLockError::Error(e)) => {
                        return Err(e)
                            .with_context(|| format!("locking a slot in {}", self.dir.display()))
                    }
                }
            }
            if let Some(at) = free {
                return Ok(Some(Slot {
                    _held: files.swap_remove(at),
                }));
            }
            if std::time::Instant::now() >= until {
                return Ok(None);
            }
            std::thread::sleep(Duration::from_millis(20));
        }
    }
}

/// Say one time in the process why sluice host keeps no hold of a remote
/// host and no bound of reads in the user's own directory.
fn unshared(e: &anyhow::Error) {
    if !UNSHARED.swap(true, std::sync::atomic::Ordering::SeqCst) {
        tracing::warn!(
            "{e:#}: so sluice keeps no hold of a remote host that refused it and no bound \
             on reads of a remote at one time across this user's sluice host processes"
        );
    }
}

/// The remote host an ask reads, and the holds of remote hosts it is read
/// and held under.
#[derive(Clone, Copy)]
pub(crate) struct OnHost<'a> {
    pub host: &'a str,
    pub holds: &'a Holds,
}

/// The holds of remote hosts, a file for each in a folder of its own:
/// `fetch-holds/` in the user's own directory, which every sluice host
/// process of the user reads, and a restart keeps
/// (`sluice-host-alone-fetches-and-only-when-an-act-asks@34b95f7bcec1`,
/// item 4).
#[derive(Clone, Debug)]
pub(crate) struct Holds {
    dir: PathBuf,
}

/// A hold of a remote host, as its file keeps it: the host, when the hold
/// ends, the remote's words, and the repository and remote whose fetch the
/// host refused.
#[derive(Clone, Debug, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
pub(crate) struct Hold {
    pub remote_host: String,
    pub until: String,
    pub said: String,
    pub repository: String,
    pub remote: String,
}

impl Holds {
    /// The holds kept in `dir`, a folder the user's alone.
    pub(crate) fn at(dir: PathBuf) -> Holds {
        Holds { dir }
    }

    fn file(&self, host: &str) -> PathBuf {
        self.dir.join(format!("{host}.json"))
    }

    /// The hold of `host` that stands now, read from its file with no
    /// process; `None` where none is kept, it does not read, or it ended.
    pub(crate) fn held(&self, host: &str) -> Option<Hold> {
        let hold: Hold = serde_json::from_slice(&std::fs::read(self.file(host)).ok()?).ok()?;
        (hold.ends()? > wall()).then_some(hold)
    }

    /// `hold` kept in its host's file, where no hold kept there ends as
    /// late: one that ends sooner changes nothing.
    fn hold(&self, hold: &Hold) {
        let path = self.file(&hold.remote_host);
        let kept: Option<Hold> = std::fs::read(&path)
            .ok()
            .and_then(|b| serde_json::from_slice(&b).ok());
        if kept.and_then(|k| k.ends()) >= hold.ends() {
            return;
        }
        let tmp = self
            .dir
            .join(format!(".{}.{}.tmp", hold.remote_host, std::process::id()));
        let written = std::fs::write(&tmp, crate::json::line(&serde_json::json!(hold)))
            .and_then(|()| std::fs::rename(&tmp, &path));
        if let Err(e) = written {
            tracing::warn!(
                "keeping the hold of {} in {} failed: {e}",
                hold.remote_host,
                path.display()
            );
        }
    }
}

impl Hold {
    /// When it ends.
    fn ends(&self) -> Option<chrono::DateTime<chrono::Utc>> {
        Some(
            chrono::DateTime::parse_from_rfc3339(&self.until)
                .ok()?
                .with_timezone(&chrono::Utc),
        )
    }

    /// sluice's words beside the remote's in each answer it gives: the
    /// remote host, when the hold ends, to the second after, and whose
    /// fetch the host refused.
    pub(crate) fn note(&self) -> String {
        let until = self.ends().map_or_else(
            || self.until.clone(),
            |t| {
                let whole = t.timestamp() + i64::from(t.timestamp_subsec_nanos() > 0);
                chrono::DateTime::from_timestamp(whole, 0).map_or_else(
                    || self.until.clone(),
                    |t| kept(t, chrono::SecondsFormat::Secs),
                )
            },
        );
        format!(
            "{} is held until {until}: it refused {}'s fetch of {} in the words above, \
             so sluice asks it nothing for any repository until then",
            self.remote_host, self.repository, self.remote
        )
    }

    /// The answer to a read of `remote`'s `asked` that it keeps back: the
    /// remote's words, with [`Hold::note`] beside them.
    pub(crate) fn refusal(&self, remote: &str, asked: &str) -> ReadRefused {
        ReadRefused {
            remote: remote.into(),
            asked: asked.into(),
            said: self.said.clone(),
            note: Some(self.note()),
        }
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

/// The remote host of a remote's `address`, as a hold of it is named: its
/// host lower-cased, with no user and no port, `github.com` for
/// `https://github.com/o/r`, `git@github.com:o/r.git` and
/// `ssh://git@github.com:22/o/r`. `None` for a path, a `file://` address, or
/// one whose host is not a plain name.
pub(crate) fn remote_host(address: &str) -> Option<String> {
    let rest = match address.split_once("://") {
        Some((scheme, _)) if scheme.eq_ignore_ascii_case("file") => return None,
        Some((_, rest)) => rest,
        // git's other way to write an SSH address, `[user@]host:path`, has
        // no slash before its colon; a path has one, or no colon.
        None => address
            .split_once(':')
            .map(|(host, _)| host)
            .filter(|host| !host.contains('/'))?,
    };
    let authority = rest.split('/').next().unwrap_or_default();
    let host = authority.rsplit_once('@').map_or(authority, |(_, h)| h);
    let host = host.split(':').next().unwrap_or_default().to_lowercase();
    let plain = host
        .bytes()
        .all(|b| b.is_ascii_lowercase() || b.is_ascii_digit() || b == b'.' || b == b'-');
    (plain && host.starts_with(|c: char| c.is_ascii_alphanumeric())).then_some(host)
}

/// git's words for a remote host's refusal of the sign-in.
const SIGN_IN: [&str; 7] = [
    "authentication failed",
    "could not read username",
    "could not read password",
    "invalid username or password",
    "permission denied (publickey)",
    "error: 401",
    "http 401",
];

/// git's words for a remote host's refusal of the rate.
const RATE: [&str; 3] = ["error: 429", "http 429", "rate limit"];

/// Whether a refusal's `words` are of the remote host's sign-in or its
/// rate, in any case, which hold back every repository on it. Any other
/// refusal, `Repository not found`, a 404 or a 403 that names no rate
/// among them, holds its repository alone: a forge answers those for one
/// repository a token may not read.
fn holds_the_host(words: &str) -> bool {
    let words = words.to_lowercase();
    SIGN_IN.iter().chain(&RATE).any(|w| words.contains(w))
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
    /// The remote host it reads, and its holds, where both are known.
    on: Option<OnHost<'a>>,
    began: Instant,
    /// When it began, on the wall clock, for the age of the copy.
    began_at: chrono::DateTime<chrono::Utc>,
    refused: Option<Refusal>,
    /// It met a hold of its remote host, and made no call: it leaves the
    /// record, the last call and the refusals in a row as they were.
    held: bool,
}

impl Drop for Flight<'_> {
    fn drop(&mut self) {
        let refused = self.refused.take();
        if self.held {
            let mut calls = self.fetcher.calls.locked();
            calls.flying = false;
            calls.made += 1;
            calls.outcome = refused;
            drop(calls);
            self.fetcher.ended.notify_all();
            return;
        }
        let (ended, ended_at) = (Instant::now(), wall());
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
        // A refusal of the sign-in or the rate holds the remote host until
        // this repository's wait ends: the wait after refusals in a row,
        // counted from the refused call's end, or the wait the remote named
        // where it ends later.
        if let (Some(on), Some(Refusal::Read(r))) = (self.on, &refused) {
            if holds_the_host(&r.said) {
                let wait =
                    chrono::TimeDelta::from_std(self.fetcher.wait(in_a_row)).unwrap_or_default();
                let until = (ended_at + wait).max(named_until_at.unwrap_or_default());
                on.holds.hold(&Hold {
                    remote_host: on.host.into(),
                    until: kept(until, chrono::SecondsFormat::Millis),
                    said: r.said.clone(),
                    repository: self.fetcher.repository.display().to_string(),
                    remote: self.fetcher.remote.clone(),
                });
            }
        }
        let mut calls = self.fetcher.calls.locked();
        calls.flying = false;
        calls.made += 1;
        calls.refused = in_a_row;
        calls.outcome = refused.clone();
        if refused.is_none() {
            calls.answered = Some(self.began);
        }
        calls.last = Some(Last {
            began: self.began,
            ended,
            refused,
            named_until,
            earlier: false,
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
                f.ask(None, call).unwrap();
                tokio::time::advance(FLOOR / 40).await;
            }
            assert_eq!(made.load(Ordering::SeqCst), 1, "20 acts within a floor");
            for n in 2..=4 {
                tokio::time::advance(FLOOR).await;
                f.ask(None, call).unwrap();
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
            assert!(f.ask(None, refusing).is_err());
            for (n, floors) in [(2, 1), (3, 2), (4, 4), (5, 6), (6, 6)] {
                pass(FLOOR * floors - second);
                let held = f.ask(None, refusing).unwrap_err();
                assert!(read_refused(&held).is_some(), "{held:#}");
                assert_eq!(made.load(Ordering::SeqCst), n - 1, "waiting {floors}");
                pass(second);
                assert!(f.ask(None, refusing).is_err());
                assert_eq!(made.load(Ordering::SeqCst), n, "after {floors}");
            }
            assert!(f.refusal().is_some());
            pass(LONGEST_WAIT);
            f.ask(None, || Ok(())).unwrap();
            assert!(f.refusal().is_none());
            pass(FLOOR);
            assert!(f.ask(None, refusing).is_err());
            let calls = made.load(Ordering::SeqCst);
            pass(FLOOR);
            assert!(f.ask(None, refusing).is_err());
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
            assert!(f.ask(None, refusing).is_err());
            pass(Duration::from_secs(5));
            let held = f.ask(None, refusing).unwrap_err();
            assert!(read_refused(&held).is_some(), "{held:#}");
            assert_eq!(made.load(Ordering::SeqCst), 1, "5 seconds after it came");
            pass(Duration::from_secs(5));
            assert!(f.ask(None, refusing).is_err());
            assert_eq!(made.load(Ordering::SeqCst), 2, "10 seconds after it came");
        });
    }

    /// An ask that takes a copy younger than a minute makes no call where
    /// an answered call began within the minute, and calls once one did
    /// not; within a refusal's wait it gets the refusal, with no call. A
    /// fetcher made afresh, as after a restart, reads when the last answered
    /// call began from the age of the copy the host keeps.
    #[test]
    fn an_ask_older_than_its_age_makes_no_call() {
        crate::in_kit(|kit, _| {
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
            f.ask_older(minute, None, answering).unwrap();
            assert_eq!(made.load(Ordering::SeqCst), 1, "no answered call yet");
            for _ in 0..5 {
                pass(FLOOR);
                f.ask_older(minute, None, answering).unwrap();
            }
            assert_eq!(made.load(Ordering::SeqCst), 1, "within the minute");
            pass(FLOOR);
            f.ask_older(minute, None, answering).unwrap();
            assert_eq!(made.load(Ordering::SeqCst), 2, "a minute after");
            pass(FLOOR);
            assert!(f.ask(None, refusing).is_err());
            assert_eq!(made.load(Ordering::SeqCst), 3, "an act's ask, refused");
            let held = f.ask_older(minute, None, answering).unwrap_err();
            assert!(read_refused(&held).is_some(), "{held:#}");
            pass(FLOOR);
            f.ask_older(minute, None, answering).unwrap();
            assert_eq!(
                made.load(Ordering::SeqCst),
                3,
                "past the wait, within the minute"
            );
            pass(FLOOR * 4);
            assert!(f.ask_older(minute, None, refusing).is_err());
            assert_eq!(made.load(Ordering::SeqCst), 4, "a minute after the answer");
            pass(FLOOR - Duration::from_secs(1));
            assert!(f.ask_older(minute, None, answering).is_err());
            assert_eq!(made.load(Ordering::SeqCst), 4, "within the refusal's wait");

            // sluice host starts again within the minute.
            let common = kit.state().join("restart.git");
            Fetcher::new(FLOOR)
                .keeping(&common, "origin")
                .ask(None, answering)
                .unwrap();
            assert_eq!(made.load(Ordering::SeqCst), 5, "the answered call");
            pass(FLOOR * 2);
            let after = Fetcher::new(FLOOR).keeping(&common, "origin");
            after.ask_older(minute, None, answering).unwrap();
            assert_eq!(made.load(Ordering::SeqCst), 5, "within its minute");
            pass(FLOOR * 4);
            after.ask_older(minute, None, answering).unwrap();
            assert_eq!(made.load(Ordering::SeqCst), 6, "a minute after it");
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
            assert!(f.ask(None, || Err(anyhow!("{words}"))).is_err());
            assert_eq!(f.refusal(), Some(Refusal::Other(words.into())));
            let read = f.refusal().unwrap().read("origin", "every branch");
            assert_eq!(
                (read.remote.as_str(), read.said.as_str()),
                ("origin", words)
            );
            assert_eq!(f.holds_back(None), f.refusal(), "within the wait");
            tokio::time::advance(FLOOR).await;
            assert_eq!(f.holds_back(None), None, "the wait passed");
            assert!(f.refusal().is_some(), "it stands until a call is answered");
            f.ask(None, || Ok(())).unwrap();
            assert_eq!((f.refusal(), f.holds_back(None)), (None, None));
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
                f.ask(None, || {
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
                f.ask(None, || {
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
                f.ask(None, || panic!("a fetch that panics"))
            }));
            assert!(panicked.is_err());
            tokio::time::advance(FLOOR).await;
            let made = AtomicUsize::new(0);
            f.ask(None, || {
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
            f.ask(None, || Ok(())).unwrap();
            let first = file();
            assert_eq!(first["refusals_in_a_row"], 0, "{first}");
            let answered = f.copy();
            assert!(
                answered.began.is_some() && answered.ended.is_some(),
                "{answered:?}"
            );
            assert_eq!(answered.refused, None);
            tokio::time::advance(FLOOR).await;
            assert!(f.ask(None, || Err(refused())).is_err());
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
            after.ask(None, || Ok(())).unwrap();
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
    /// item 4: a fetcher made afresh, as after a restart, resumes the wait
    /// from the record of the last fetch. The first ask after a restart makes
    /// a call within the floor of an answered one, and the next in its floor
    /// makes none; asks within the wait
    /// after three refusals in a row each get the refusal with no call, and
    /// a fourth refusal waits a minute. A record kept before the last fetch
    /// was resumes nothing.
    #[test]
    fn the_wait_resumes_after_a_restart_and_the_first_ask_makes_a_call() {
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
                .ask(None, answering)
                .unwrap();
            tokio::time::advance(FLOOR / 2).await;
            let after = Fetcher::new(FLOOR).keeping(&common, "origin");
            after.ask(None, answering).unwrap();
            assert_eq!(
                calls(),
                2,
                "within the floor of the fetch before the restart"
            );
            tokio::time::advance(FLOOR / 2).await;
            after.ask(None, answering).unwrap();
            assert_eq!(calls(), 2, "within the floor of its own");

            // A restart within the wait after three refusals in a row.
            let common = kit.state().join("wait.git");
            let before = Fetcher::new(FLOOR).keeping(&common, "origin");
            for floors in [1, 2] {
                assert!(before.ask(None, refusing).is_err());
                tokio::time::advance(FLOOR * floors).await;
            }
            assert!(before.ask(None, refusing).is_err());
            assert_eq!(calls(), 5, "three refusals in a row");
            tokio::time::advance(FLOOR).await;
            let after = Fetcher::new(FLOOR).keeping(&common, "origin");
            for _ in 0..3 {
                let held = after.ask(None, refusing).unwrap_err();
                let r = read_refused(&held).expect("the refusal");
                assert_eq!(r.said, "fatal: unable to access");
                assert_eq!(calls(), 5, "within the third's wait of four floors");
                tokio::time::advance(FLOOR - second).await;
            }
            tokio::time::advance(second * 3).await;
            assert!(after.ask(None, refusing).is_err());
            assert_eq!(calls(), 6, "once the third's wait ends");
            tokio::time::advance(LONGEST_WAIT - second).await;
            assert!(after.ask(None, refusing).is_err());
            assert_eq!(calls(), 6, "a fourth refusal waits a minute");
            tokio::time::advance(second).await;
            assert!(after.ask(None, refusing).is_err());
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
                .ask(None, answering)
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
            assert!(f.ask(None, refusing(five)).is_err());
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
                let held = f.ask(None, refusing(five)).unwrap_err();
                assert_eq!(read_refused(&held).expect("the refusal").said, five);
            }
            tokio::time::advance(FLOOR - second).await;
            assert!(f.ask(None, refusing(five)).is_err());
            assert_eq!(calls(), 1, "no call for five minutes");
            tokio::time::advance(second).await;
            assert!(f.ask(None, refusing(five)).is_err());
            assert_eq!(calls(), 2, "the first ask after them");

            // The remote names a shorter wait.
            let f = Fetcher::new(FLOOR);
            assert!(f.ask(None, refusing("Retry-After: 3")).is_err());
            tokio::time::advance(FLOOR - second).await;
            assert!(f.ask(None, refusing("Retry-After: 3")).is_err());
            assert_eq!(calls(), 3, "one floor, as for a refusal that names none");
            tokio::time::advance(second).await;
            assert!(f.ask(None, refusing("Retry-After: 3")).is_err());
            assert_eq!(calls(), 4);
        });
    }

    /// `sluice-host-alone-fetches-and-only-when-an-act-asks@34b95f7bcec1`,
    /// item 4: the remote host is read from the remote's address, whatever
    /// way it is written, and a refusal of the sign-in or the rate is read
    /// from git's words, in any case; a refusal of one repository is not.
    #[test]
    fn a_refusals_remote_host_is_read_from_the_address() {
        for address in [
            "https://github.com/o/r",
            "git@github.com:o/r.git",
            "ssh://git@github.com:22/o/r",
            "https://x-access-token:secret@GitHub.com:443/o/r.git",
            "GIT@GITHUB.COM:o/r",
        ] {
            assert_eq!(
                remote_host(address).as_deref(),
                Some("github.com"),
                "{address}"
            );
        }
        for address in ["/srv/git/r.git", "file:///srv/git/r.git", "../r.git", "r"] {
            assert_eq!(remote_host(address), None, "{address}");
        }

        // An address over SSH.
        assert_eq!(
            remote_host("git@github.com:o/a.git"),
            remote_host("https://github.com/o/b")
        );
        assert!(holds_the_host(
            "git@github.com: Permission denied (publickey).\n\
             fatal: Could not read from remote repository."
        ));

        // A rate limit in the remote's words.
        assert!(holds_the_host(
            "remote: API rate limit exceeded for installation ID 1.\n\
             fatal: unable to access 'https://github.com/o/a/': \
             The requested URL returned error: 403"
        ));

        for sign_in in [
            "fatal: Authentication failed for 'https://github.com/o/a/'",
            "fatal: could not read Username for 'https://github.com': terminal prompts disabled",
            "fatal: could not read Password for 'https://x@github.com': no such device",
            "remote: Invalid username or password.",
            "fatal: unable to access 'https://github.com/o/a/': The requested URL returned error: 401",
            "error: RPC failed; HTTP 401 curl 22",
            "The requested URL returned error: 429",
            "error: RPC failed; HTTP 429 curl 22",
            "remote: Rate Limit exceeded",
        ] {
            assert!(holds_the_host(sign_in), "{sign_in}");
        }
        for alone in [
            "remote: Repository not found.\nfatal: repository 'https://github.com/o/a/' not found",
            "fatal: unable to access 'https://github.com/o/a/': The requested URL returned error: 404",
            "fatal: unable to access 'https://github.com/o/a/': The requested URL returned error: 403",
            "fatal: unable to access 'https://github.com/o/a/': Could not resolve host: github.com",
        ] {
            assert!(!holds_the_host(alone), "{alone}");
        }

        // Each scenario, through the fetchers: `o/b` is held.
        weir_resident::kit::run(crate::kit_setup(), |kit| async move {
            let holds = holds(&kit);
            let n = Counted::new();
            let on = |address: &'static str| remote_host(address);
            let (ssh, https) = (on("git@github.com:o/a.git"), on("https://github.com/o/b"));
            for (n_th, said) in [
                "git@github.com: Permission denied (publickey).",
                "remote: API rate limit exceeded\n\
                 fatal: unable to access 'https://github.com/o/a/': \
                 The requested URL returned error: 403",
            ]
            .into_iter()
            .enumerate()
            {
                let state = kit.state().join(n_th.to_string());
                let a = Fetcher::new(FLOOR).keeping(&state.join("a.git"), "origin");
                let b = Fetcher::new(FLOOR).keeping(&state.join("b.git"), "origin");
                let (a_on, b_on) = (ssh.as_deref().unwrap(), https.as_deref().unwrap());
                let a_on = Some(OnHost {
                    host: a_on,
                    holds: &holds,
                });
                let b_on = Some(OnHost {
                    host: b_on,
                    holds: &holds,
                });
                assert!(a.ask(a_on, n.refusing(said)).is_err());
                let before = n.calls();
                assert!(b.ask(b_on, n.answering()).is_err());
                assert_eq!(n.calls(), before, "o/b is held: {said}");
                tokio::time::advance(LONGEST_WAIT).await;
            }
        });
    }

    /// Fetchers that keep their records under `kit`'s state, and count
    /// their calls: `refusing(words)` a call the remote refuses with
    /// `words`, `answering()` one it answers.
    struct Counted {
        made: Arc<AtomicUsize>,
    }

    impl Counted {
        fn new() -> Counted {
            Counted {
                made: Arc::default(),
            }
        }

        fn calls(&self) -> usize {
            self.made.load(Ordering::SeqCst)
        }

        fn refusing(&self, words: &str) -> impl FnOnce() -> Result<()> {
            let (made, said) = (self.made.clone(), words.to_string());
            move || {
                made.fetch_add(1, Ordering::SeqCst);
                Err(ReadRefused {
                    remote: "origin".into(),
                    asked: ASKED_NAMED.into(),
                    said,
                    note: None,
                }
                .into())
            }
        }

        fn answering(&self) -> impl FnOnce() -> Result<()> {
            let made = self.made.clone();
            move || {
                made.fetch_add(1, Ordering::SeqCst);
                Ok(())
            }
        }
    }

    /// The holds folder of a test, under `kit`'s state.
    fn holds(kit: &weir_resident::kit::Kit) -> Holds {
        let dir = kit.state().join("u").join("fetch-holds");
        std::fs::create_dir_all(&dir).unwrap();
        Holds::at(dir)
    }

    /// `sluice-host-alone-fetches-and-only-when-an-act-asks@34b95f7bcec1`,
    /// item 4: a fetch refused for the rate or the sign-in holds every
    /// repository on its remote host until the refused repository's wait
    /// ends. An ask of another repository on it within the hold makes no
    /// call and gets the remote's words, with sluice's naming the host, the
    /// refused repository and the hold's end, and its own record is left as
    /// it was; the first ask after the hold makes its call. A repository on
    /// another host is not held.
    #[test]
    fn a_refused_sign_in_or_rate_holds_every_repository_on_its_host() {
        weir_resident::kit::run(crate::kit_setup(), |kit| async move {
            let holds = holds(&kit);
            let github = Some(OnHost {
                host: "github.com",
                holds: &holds,
            });
            let n = Counted::new();
            let fetcher = |name: &str| {
                Fetcher::new(FLOOR).keeping(&kit.state().join(format!("{name}.git")), "origin")
            };

            // GitHub refuses one repository's rate.
            let rate = "fatal: unable to access 'https://github.com/o/a/': \
                        The requested URL returned error: 429";
            let (a, b) = (fetcher("a"), fetcher("b"));
            assert!(a.ask(github, n.refusing(rate)).is_err());
            assert_eq!(n.calls(), 1);
            let hold = holds.held("github.com").expect("github.com is held");
            assert_eq!(hold.remote_host, "github.com");
            assert_eq!(hold.said, rate);
            assert_eq!(hold.remote, "origin");
            assert_eq!(
                hold.repository,
                kit.state().join("a.git").display().to_string()
            );
            let a_last = read_record(&kept_at(&kit.state().join("a.git"), "origin")).unwrap();
            let ends = |at: &str| chrono::DateTime::parse_from_rfc3339(at).unwrap();
            assert_eq!(
                ends(&hold.until) - ends(&a_last.last_fetch.unwrap().ended),
                chrono::TimeDelta::from_std(FLOOR).unwrap(),
                "the hold ends with a's wait, counted from its fetch's end"
            );
            tokio::time::advance(FLOOR / 2).await;
            let held = b.ask(github, n.answering()).unwrap_err();
            assert_eq!(n.calls(), 1, "b makes no call within a's wait");
            let r = read_refused(&held).expect("the remote's refusal");
            assert_eq!(r.said, rate, "in the remote's words");
            let note = r.note.clone().unwrap_or_default();
            for named in ["github.com", "a.git", "held until"] {
                assert!(note.contains(named), "{note}");
            }
            assert!(
                read_record(&kept_at(&kit.state().join("b.git"), "origin")).is_none(),
                "b's own record is left as it was"
            );
            tokio::time::advance(FLOOR / 2).await;
            b.ask(github, n.answering()).unwrap();
            assert_eq!(n.calls(), 2, "the first ask after the hold makes one call");
            assert!(holds.held("github.com").is_none(), "the hold ended");

            // GitHub refuses the sign-in.
            let sign_in = "fatal: Authentication failed for 'https://github.com/o/c/'";
            let (c, d, e) = (fetcher("c"), fetcher("d"), fetcher("e"));
            assert!(c.ask(github, n.refusing(sign_in)).is_err());
            assert!(d.ask(github, n.answering()).is_err());
            assert_eq!(n.calls(), 3, "d on github.com is held");
            let elsewhere = Some(OnHost {
                host: "git.example.org",
                holds: &holds,
            });
            e.ask(elsewhere, n.answering()).unwrap();
            assert_eq!(
                n.calls(),
                4,
                "a repository on git.example.org makes its call"
            );

            // A hold that ends sooner replaces none that stands.
            let standing = holds.held("github.com").unwrap();
            holds.hold(&Hold {
                until: kept(wall(), chrono::SecondsFormat::Millis),
                ..standing.clone()
            });
            assert_eq!(holds.held("github.com"), Some(standing));
        });
    }

    /// `sluice-host-alone-fetches-and-only-when-an-act-asks@34b95f7bcec1`,
    /// item 4: a refusal that is not of the sign-in or the rate, such as a
    /// repository not found, a 404 or a 403 that names no rate, writes no
    /// hold: another repository on the same remote host makes its call
    /// within the refused one's wait, and the refused one alone waits.
    #[test]
    fn a_refusal_of_one_repository_holds_it_alone() {
        weir_resident::kit::run(crate::kit_setup(), |kit| async move {
            let holds = holds(&kit);
            let github = Some(OnHost {
                host: "github.com",
                holds: &holds,
            });
            let n = Counted::new();
            for (at, said) in [
                "remote: Repository not found.\n\
                 fatal: repository 'https://github.com/o/a/' not found",
                "fatal: unable to access 'https://github.com/o/a/': \
                 The requested URL returned error: 404",
                "fatal: unable to access 'https://github.com/o/a/': \
                 The requested URL returned error: 403",
            ]
            .into_iter()
            .enumerate()
            {
                let state = kit.state().join(at.to_string());
                let a = Fetcher::new(FLOOR).keeping(&state.join("a.git"), "origin");
                let b = Fetcher::new(FLOOR).keeping(&state.join("b.git"), "origin");
                assert!(a.ask(github, n.refusing(said)).is_err());
                assert!(holds.held("github.com").is_none(), "no hold: {said}");
                let before = n.calls();
                tokio::time::advance(FLOOR / 2).await;
                b.ask(github, n.answering()).unwrap();
                assert_eq!(n.calls(), before + 1, "o/b makes one call: {said}");
                assert!(a.ask(github, n.answering()).is_err());
                assert_eq!(n.calls(), before + 1, "o/a waits alone: {said}");
                tokio::time::advance(FLOOR).await;
            }
        });
    }

    /// `sluice-host-alone-fetches-and-only-when-an-act-asks@34b95f7bcec1`,
    /// item 4: a hold is read from its file at each check, so a fetcher made
    /// afresh, as after sluice host starts again, or in another of the
    /// user's sluice host processes, honours it until it ends, a hold the
    /// remote's words made longer among them.
    #[test]
    fn a_hold_is_kept_across_a_restart() {
        weir_resident::kit::run(crate::kit_setup(), |kit| async move {
            let second = Duration::from_secs(1);
            let n = Counted::new();
            let said = "remote: API rate limit exceeded, try again in 5 minutes";
            {
                let before = holds(&kit);
                let a = Fetcher::new(FLOOR).keeping(&kit.state().join("a.git"), "origin");
                let on = Some(OnHost {
                    host: "github.com",
                    holds: &before,
                });
                assert!(a.ask(on, n.refusing(said)).is_err());
            }
            tokio::time::advance(LONGEST_WAIT).await;
            let after = holds(&kit);
            let b = Fetcher::new(FLOOR).keeping(&kit.state().join("b.git"), "origin");
            let on = Some(OnHost {
                host: "github.com",
                holds: &after,
            });
            for _ in 0..3 {
                let held = b.ask(on, n.answering()).unwrap_err();
                assert_eq!(read_refused(&held).expect("the refusal").said, said);
                tokio::time::advance(LONGEST_WAIT).await;
            }
            tokio::time::advance(LONGEST_WAIT - second).await;
            assert!(b.ask(on, n.answering()).is_err());
            assert_eq!(n.calls(), 1, "no call until the hold ends");
            tokio::time::advance(second).await;
            b.ask(on, n.answering()).unwrap();
            assert_eq!(n.calls(), 2, "one call after it");
        });
    }

    /// `sluice-host-alone-fetches-and-only-when-an-act-asks@34b95f7bcec1`,
    /// item 4: six acts on six repositories ask their remotes at one time,
    /// each call taking one of the host's slots and held on a channel. No
    /// more than 4 calls are under way at any one time, a fifth starts once
    /// one ends, and each of the six asks is answered.
    #[test]
    fn at_most_four_reads_of_a_remote_run_at_one_time_on_a_host() {
        crate::in_kit(|kit, _| {
            use std::sync::mpsc;
            let slots = UserDir::at(kit.state().join("u"))
                .slots()
                .expect("the slots");
            let under = Arc::new(AtomicUsize::new(0));
            let most = Arc::new(AtomicUsize::new(0));
            let (started, starts) = mpsc::channel();
            let mut go = Vec::new();
            let asks: Vec<_> = (0..6)
                .map(|n| {
                    let (tell, told) = mpsc::channel::<()>();
                    go.push(tell);
                    let common = kit.state().join(format!("r{n}.git"));
                    let f = Fetcher::new(FLOOR).keeping(&common, "origin");
                    let (slots, under, most, started) =
                        (slots.clone(), under.clone(), most.clone(), started.clone());
                    std::thread::spawn(move || {
                        f.ask(None, || {
                            let slot = slots.take(Duration::from_secs(30))?;
                            let slot = slot.ok_or_else(|| anyhow!("no slot came free"))?;
                            let now = under.fetch_add(1, Ordering::SeqCst) + 1;
                            most.fetch_max(now, Ordering::SeqCst);
                            started.send(n).unwrap();
                            told.recv().unwrap();
                            under.fetch_sub(1, Ordering::SeqCst);
                            drop(slot);
                            Ok(())
                        })
                    })
                })
                .collect();
            let wait = Duration::from_secs(10);
            let mut running: Vec<usize> =
                (0..4).map(|_| starts.recv_timeout(wait).unwrap()).collect();
            assert!(
                starts.recv_timeout(Duration::from_millis(200)).is_err(),
                "a fifth started while four ran"
            );
            let mut waiting = 2;
            while let Some(n) = running.pop() {
                go[n].send(()).unwrap();
                if waiting > 0 {
                    let next = starts.recv_timeout(wait).expect("one starts once one ends");
                    running.insert(0, next);
                    waiting -= 1;
                }
            }
            for ask in asks {
                ask.join().unwrap().unwrap();
            }
            assert_eq!(most.load(Ordering::SeqCst), READS_AT_ONCE);
        })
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
