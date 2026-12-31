//! `sluice drain` and `sluice undrain`: the host closed to new checks before
//! a restart, and opened again
//! (`a-drained-host-starts-no-run-and-cuts-none@f8d464d8bf22`).
//!
//! The room refuses every run while the host is drained ([`super::room`]).
//! The drained state is the file `host/drained`, since the host process
//! keeps nothing that the records and the host's state do not hold
//! (`the-host-process-keeps-nothing-the-records-do-not-hold@f3fce0cc01d9`):
//!
//! ```text
//! {"since": <RFC 3339>, "kept": <the machine's boot, or null>}
//! ```
//!
//! A drain writes the file whole before it closes the room, and an undrain
//! removes it before it opens the room, so a write that fails changes
//! nothing. An image that passes the host on, with no stop of sluice, names
//! the machine's boot in `kept` ([`Leaving`]); any other end leaves it null.
//! The image that starts next is drained only where `kept` is this boot
//! ([`start`]).
//!
//! A drain that waits is answered as a session's command is: the checks
//! that run, named again as they change, then its `output`. It ends no
//! check and has no time limit.

use std::io::ErrorKind;
use std::path::Path;
use std::sync::{Arc, Mutex};
use std::time::Duration;

use anyhow::{Context, Result};
use chrono::{DateTime, Utc};
use serde::{Deserialize, Serialize};
use tokio_util::sync::CancellationToken;

use super::folder::Folder;
use super::protocol::{Answer, Output, Request};
use super::reads::failed;
use super::room::Shared;
use super::Hosting;
use crate::host_count::{Entry, Kind};

/// The file of the drained state, in `host/`.
const DRAINED: &str = "drained";

/// How long no check must have run before a drain that waited says that
/// none is left. A service manager's stop signals each run and the host
/// process at once, so a run that a stop cut may end before the host
/// process has taken the signal.
const SETTLE: Duration = Duration::from_millis(500);

/// `host/drained`, as it is written.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
struct State {
    /// When the host was drained, RFC 3339.
    since: String,
    /// The boot of the machine whose next image starts drained; `None`
    /// while the host process runs, so an end that says nothing opens the
    /// host.
    kept: Option<String>,
}

/// How a host process leaves the host: whether the next one starts drained
/// where this one was.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum Leaving {
    /// It ends for being idle (`an-idle-host-process-ends@fc53c0340243`).
    Idle,
    /// It starts afresh in place, for a newer sluice or changed settings
    /// (`a-newer-command-replaces-an-older-host-process@5e573174d214`).
    Afresh,
    /// A `sluice daemon` takes its place.
    ToDaemon,
    /// It is stopped, by a signal or by `sluice host --stop`, or its state
    /// folder is gone.
    Stopped,
}

impl Leaving {
    /// The end that a hand-over which `ends` the host process asks: a
    /// daemon that takes its place names its `program`, and `sluice host
    /// --stop` names none.
    pub fn asked(program: Option<&Path>) -> Leaving {
        match program {
            Some(_) => Leaving::ToDaemon,
            None => Leaving::Stopped,
        }
    }

    fn keeps(self) -> bool {
        self != Leaving::Stopped
    }
}

/// The host's drained state: its file, and the room that it closes.
pub(crate) struct Drain {
    folder: Arc<Folder>,
    room: Shared,
    /// This boot of the machine; `None` where it cannot be read, and then
    /// no drain is kept past this image.
    boot: Option<String>,
    /// Held across the file and the room, so the two always agree.
    moving: Mutex<()>,
}

impl Drain {
    pub fn new(folder: Arc<Folder>, room: Shared, boot: Option<String>) -> Drain {
        Drain {
            folder,
            room,
            boot,
            moving: Mutex::new(()),
        }
    }

    /// Close the host at `now`, the file written before the room closes. A
    /// host that is drained already stays so, since when it was.
    pub fn close(&self, now: DateTime<Utc>) -> Result<()> {
        let _moving = self.moving();
        if self.since().is_some() {
            return Ok(());
        }
        let since = now.to_rfc3339_opts(chrono::SecondsFormat::Secs, true);
        write(&self.folder, &since, None)?;
        self.room.drain(since);
        Ok(())
    }

    /// Open the host, the file removed before the room opens: whether it
    /// was drained.
    pub fn open(&self) -> Result<bool> {
        let _moving = self.moving();
        if self.since().is_none() {
            return Ok(false);
        }
        remove(&self.folder)?;
        self.room.open();
        Ok(true)
    }

    /// The host process leaves the host as `leaving` says: where it passes
    /// a drained host on, the file names this boot.
    pub fn leave(&self, leaving: Leaving) -> Result<()> {
        match leaving.keeps() {
            true => self.keep(self.boot.as_deref()),
            false => Ok(()),
        }
    }

    /// The host process stays, its start afresh failed: the file names no
    /// boot again, and the host stays drained.
    pub fn stay(&self) -> Result<()> {
        self.keep(None)
    }

    fn keep(&self, boot: Option<&str>) -> Result<()> {
        let _moving = self.moving();
        match self.since() {
            Some(since) => write(&self.folder, &since, boot),
            None => Ok(()),
        }
    }

    fn since(&self) -> Option<String> {
        self.room.lock().drained().map(str::to_string)
    }

    fn moving(&self) -> std::sync::MutexGuard<'_, ()> {
        self.moving.lock().unwrap_or_else(|e| e.into_inner())
    }
}

/// When the host was drained, where the image that starts on `folder` in
/// `boot` starts drained: the last image passed the host on in this boot of
/// the machine. The file then names no boot again. Otherwise the file goes,
/// and the host takes checks.
pub(crate) fn start(folder: &Folder, boot: Option<&str>) -> Result<Option<String>> {
    let bytes = match folder.read(DRAINED) {
        Ok(bytes) => bytes,
        Err(e) if e.kind() == ErrorKind::NotFound => return Ok(None),
        Err(e) => {
            return Err(e)
                .with_context(|| format!("reading {}", folder.path().join(DRAINED).display()))
        }
    };
    // A file that does not read names no boot, so it keeps nothing.
    let state = serde_json::from_slice::<State>(&bytes).ok();
    match state {
        Some(state) if state.kept.is_some() && state.kept.as_deref() == boot => {
            write(folder, &state.since, None)?;
            Ok(Some(state.since))
        }
        _ => {
            remove(folder)?;
            Ok(None)
        }
    }
}

fn write(folder: &Folder, since: &str, kept: Option<&str>) -> Result<()> {
    let state = State {
        since: since.to_string(),
        kept: kept.map(str::to_string),
    };
    folder.write(DRAINED, &serde_json::to_vec(&state)?)
}

fn remove(folder: &Folder) -> Result<()> {
    match folder.remove(DRAINED) {
        Err(e) if e.kind() != ErrorKind::NotFound => {
            Err(e).with_context(|| format!("removing {}", folder.path().join(DRAINED).display()))
        }
        _ => Ok(()),
    }
}

/// The kernel's own name for this boot of the machine, which no change of
/// the clock moves; `None` where it cannot be read.
pub(crate) fn boot() -> Option<String> {
    boot_read().filter(|b| !b.is_empty())
}

#[cfg(target_os = "macos")]
fn boot_read() -> Option<String> {
    let mut value = [0u8; 64];
    let mut len = value.len();
    // SAFETY: the name is a C string, and `value` holds `len` bytes, which
    // the kernel writes no more than.
    let read = unsafe {
        libc::sysctlbyname(
            c"kern.bootsessionuuid".as_ptr(),
            value.as_mut_ptr().cast(),
            &mut len,
            std::ptr::null_mut(),
            0,
        )
    };
    if read != 0 {
        return None;
    }
    let text = std::ffi::CStr::from_bytes_until_nul(&value).ok()?;
    Some(text.to_str().ok()?.trim().to_string())
}

#[cfg(not(target_os = "macos"))]
fn boot_read() -> Option<String> {
    let text = std::fs::read_to_string("/proc/sys/kernel/random/boot_id").ok()?;
    Some(text.trim().to_string())
}

/// What a drain reads of the host beside its room.
struct Reads {
    /// A repository's name, by its common git directory.
    name: Box<dyn Fn(&Path) -> String + Send + Sync>,
    /// The previews that are up, of every repository the host serves.
    previews: Box<dyn Fn() -> Vec<StaysUp> + Send + Sync>,
    /// The commands whose run ended and whose client is not answered yet:
    /// a check gives its result only then.
    unanswered: Box<dyn Fn() -> usize + Send + Sync>,
    now: Box<dyn Fn() -> DateTime<Utc> + Send + Sync>,
}

/// A check that runs on the host, as a drain names it.
#[derive(Clone, Debug, PartialEq, Eq, Serialize)]
struct Check {
    repository: String,
    /// `null` for a check whose record names none, an older sluice's.
    branch: Option<String>,
    /// Its checkout; `null` while it is about to start.
    place: Option<String>,
    /// Whose it is: `combination`, `agent`, `preview`, or `asked` for a
    /// check asked for at a landed revision.
    kind: &'static str,
    started: String,
}

impl Check {
    fn of(entry: &Entry, repository: String) -> Check {
        let preview = entry.place.starts_with(crate::profiles::places::PREVIEW);
        Check {
            repository,
            branch: entry.branch.clone(),
            place: Some(entry.place.clone()).filter(|p| !p.is_empty()),
            kind: match entry.kind {
                Kind::Queue => "combination",
                Kind::Session if entry.asked => "asked",
                Kind::Session if preview => "preview",
                Kind::Session => "agent",
            },
            started: entry.admitted.clone(),
        }
    }

    fn line(&self, now: DateTime<Utc>) -> String {
        let whose = match self.kind {
            "combination" => "a combination's checks",
            "preview" => "a preview's command",
            "asked" => "a check asked for at a landed revision",
            _ => "an agent's check",
        };
        let branch = self.branch.as_ref().map(|b| format!(" {b}"));
        let place = match &self.place {
            Some(p) => format!("{whose} in {p}"),
            None => format!("{whose}, about to start"),
        };
        let ran = DateTime::parse_from_rfc3339(&self.started)
            .map(|at| format!(" · {}", lasted(now.signed_duration_since(at).num_seconds())))
            .unwrap_or_default();
        format!(
            "  {}{} · {place}{ran}",
            self.repository,
            branch.unwrap_or_default()
        )
    }
}

/// A preview that is up: it stays up while the host is drained.
#[derive(Clone, Debug, PartialEq, Eq, Serialize)]
struct StaysUp {
    repository: String,
    name: String,
    branch: String,
    revision: String,
}

/// How long `seconds` are, in the two largest units.
fn lasted(seconds: i64) -> String {
    let s = seconds.max(0);
    match (s / 3600, s / 60 % 60, s % 60) {
        (0, 0, s) => format!("{s}s"),
        (0, m, s) => format!("{m}m {s}s"),
        (h, m, _) => format!("{h}h {m}m"),
    }
}

/// The host at one look: when it was drained, the checks that run on it,
/// and whether one of them is still to be answered.
struct Seen {
    drained: Option<String>,
    checks: Vec<Check>,
    unanswered: bool,
}

impl Seen {
    /// Read under the room's lock, so a part held is never missed between
    /// the room and the registry.
    fn look(room: &Shared, reads: &Reads) -> Result<Seen> {
        let (drained, entries) = {
            let room = room.lock();
            (room.drained().map(str::to_string), room.checks()?)
        };
        // After the registry: a check that ended before it was read is
        // unanswered until its client has its result.
        let unanswered = (reads.unanswered)() > 0;
        let checks = entries
            .iter()
            .map(|e| Check::of(e, (reads.name)(&e.repository)))
            .collect();
        Ok(Seen {
            drained,
            checks,
            unanswered,
        })
    }

    fn none(&self) -> bool {
        self.checks.is_empty() && !self.unanswered
    }

    /// The checks that run and the previews that stay up, as text.
    fn text(&self, reads: &Reads, waits: bool) -> String {
        let n = self.checks.len();
        let checks = if n == 1 { "check" } else { "checks" };
        let mut lines = vec![match (n, waits) {
            (0, _) => "no check is left on this host".to_string(),
            (_, true) => format!("waiting for {n} {checks}:"),
            (1, false) => "1 check runs:".to_string(),
            (_, false) => format!("{n} checks run:"),
        }];
        let now = (reads.now)();
        lines.extend(self.checks.iter().map(|c| c.line(now)));
        for p in (reads.previews)() {
            lines.push(format!(
                "stays up: {} of {} in {}",
                p.name, p.branch, p.repository
            ));
        }
        lines.join("\n") + "\n"
    }

    fn document(&self, reads: &Reads) -> String {
        let doc = serde_json::json!({
            "drained": self.drained,
            "waiting_for": self.checks,
            "previews": (reads.previews)(),
        });
        format!("{}\n", crate::json::line(&doc))
    }
}

/// What a drain says first: the host is drained from here.
const CLOSED: &str =
    "the host is drained: it starts no check until `sluice undrain` or a restart\n";

fn output(stdout: String, code: i32) -> Answer {
    Answer::Output(Output {
        stdout,
        stderr: Vec::new(),
        code,
        pass: None,
    })
}

/// Answer `request`, a drain or an undrain. A drain that waits is no longer
/// counted `asking` once the host is closed, so a start afresh does not
/// wait for it: its client asks the next image again.
pub(crate) async fn answer(
    hosting: &Arc<Hosting>,
    request: Request,
    asking: super::Asking,
    mut lines: super::Lines,
    mut writer: tokio::net::unix::OwnedWriteHalf,
) -> Result<()> {
    let (close, wait, json) = match request {
        Request::Drain { close, wait, json } => (close, wait, json),
        Request::Undrain { json } => {
            let held = hosting.clone();
            let opened = hosting
                .connected
                .core_caught(move |_| held.drain.open())
                .await
                .unwrap_or_else(|panicked| Err(anyhow::anyhow!("{panicked}")));
            if matches!(opened, Ok(true)) {
                super::log("sluice host: the host is opened: it takes checks");
            }
            return super::send(&mut writer, &undrained(opened, json)).await;
        }
        _ => return Ok(()),
    };
    if close {
        let held = hosting.clone();
        let closed = hosting
            .connected
            .core_caught(move |_| held.drain.close(Utc::now()))
            .await
            .unwrap_or_else(|panicked| Err(anyhow::anyhow!("{panicked}")));
        if let Err(e) = closed {
            let words = format!("the host is not drained: {e:#}");
            return super::send(&mut writer, &Answer::Output(failed(&words, json))).await;
        }
        super::log("sluice host: the host is drained: it starts no check");
        if !json {
            super::send(&mut writer, &Answer::Stdout(CLOSED.into())).await?;
        }
    }
    drop(asking);
    let execs = hosting.execs.clone();
    let held = hosting.clone();
    let reads = Reads {
        name: Box::new(name_of),
        previews: Box::new(move || previews_up(&held)),
        unanswered: Box::new(move || execs.unanswered()),
        now: Box::new(Utc::now),
    };
    follow(
        &mut writer,
        &hosting.room,
        Arc::new(reads),
        &hosting.connected,
        super::closed(&mut lines),
        (wait, json),
    )
    .await
}

/// What an undrain says: whether it opened the host, or found it open.
fn undrained(opened: Result<bool>, json: bool) -> Answer {
    let opened = match opened {
        Ok(opened) => opened,
        Err(e) => return Answer::Output(failed(&format!("the host stays drained: {e:#}"), json)),
    };
    let stdout = match (json, opened) {
        (true, _) => format!(
            "{}\n",
            crate::json::line(&serde_json::json!({ "opened": opened }))
        ),
        (false, true) => "the host takes checks again\n".into(),
        (false, false) => "the host is not drained: it takes checks\n".into(),
    };
    output(stdout, 0)
}

/// Follow the checks that run on `room`'s host until none is left, naming
/// them each time they change, then send the `output`; or, where the drain
/// does not wait, send it at once. `(wait, json)` are as the command was
/// given them. The drain ends too where the host is opened. A client that
/// `closed` its side, and a host process that stops, which `tasks` tells,
/// are sent nothing more: a check that a stop ends is never one that ended.
async fn follow(
    writer: &mut (impl tokio::io::AsyncWrite + Unpin),
    room: &Shared,
    reads: Arc<Reads>,
    tasks: &weir_resident::tasks::Tasks,
    closed: impl std::future::Future<Output = ()>,
    (wait, json): (bool, bool),
) -> Result<()> {
    tokio::pin!(closed);
    let stop: CancellationToken = tasks.token().clone();
    let mut changed = room.subscribe();
    // The checks last named, whether it waited for any, and whether none
    // has run for a moment since.
    let mut said: Option<Vec<Check>> = None;
    let (mut waited, mut settled) = (false, false);
    loop {
        changed.borrow_and_update();
        let (looked, reading) = (room.clone(), reads.clone());
        let again = said.clone();
        let look = tasks
            .core_caught(move |_| {
                let seen = Seen::look(&looked, &reading)?;
                let ends = seen.drained.is_none() || !wait || seen.none();
                // What is said of this look, read here since it reads the
                // repositories.
                let text = match (json, ends) {
                    (true, true) => seen.document(&reading),
                    (false, true) if seen.drained.is_none() => {
                        "the host takes checks again: `sluice undrain` opened it\n".into()
                    }
                    (false, true) => seen.text(&reading, false),
                    (false, false)
                        if again.as_ref() != Some(&seen.checks) && !seen.checks.is_empty() =>
                    {
                        seen.text(&reading, true)
                    }
                    (_, false) => String::new(),
                };
                Ok((seen, text))
            })
            .await
            .unwrap_or_else(|panicked| Err(anyhow::anyhow!("{panicked}")));
        if stop.is_cancelled() {
            return Ok(());
        }
        let (seen, text) = match look {
            Ok(look) => look,
            Err(e) => {
                let words = format!("reading the checks that run on this host: {e:#}");
                return super::send(writer, &Answer::Output(failed(&words, json))).await;
            }
        };
        if seen.drained.is_none() {
            return super::send(writer, &output(text, crate::FAILED)).await;
        }
        if !wait || (seen.none() && (settled || !waited)) {
            return super::send(writer, &output(text, 0)).await;
        }
        settled = seen.none();
        waited = true;
        if !seen.none() {
            if !text.is_empty() {
                super::send(writer, &Answer::Stdout(text)).await?;
            }
            said = Some(seen.checks);
        }
        tokio::select! {
            biased;
            () = stop.cancelled() => return Ok(()),
            () = &mut closed => return Ok(()),
            () = tokio::time::sleep(SETTLE), if settled => {}
            _ = changed.changed(), if !settled => {}
        }
    }
}

/// The repository's name as its metrics name it, or its folder's path where
/// it cannot be read.
fn name_of(repository: &Path) -> String {
    crate::profiles::local_refs::LocalRefs::open(repository)
        .and_then(|refs| refs.repository_name())
        .unwrap_or_else(|_| repository.display().to_string())
}

/// The previews that are up of each repository the host process holds. One
/// whose previews cannot be read is said in the host process's log.
fn previews_up(hosting: &Hosting) -> Vec<StaysUp> {
    let mut out = Vec::new();
    for repository in hosting.index().list().unwrap_or_default() {
        match previews_of(hosting, &repository) {
            Ok(up) => out.extend(up),
            Err(e) => super::log_again(&format!(
                "sluice host: reading the previews of {}: {e:#}",
                repository.display()
            )),
        }
    }
    out
}

fn previews_of(hosting: &Hosting, repository: &Path) -> Result<Vec<StaysUp>> {
    let bound = crate::profiles::Bound::open_holding(
        &super::tasks::open_dir(repository),
        std::env::current_exe()?,
        hosting.settings.instance(),
        Arc::new(crate::retry::Policy::round()),
        &hosting.tokens,
        Some(&hosting.stores),
        &hosting.programs,
    )?;
    let views = sluice_core::Sluice::new(bound.seams(), &sluice_core::SystemClock).previews()?;
    let name = name_of(repository);
    Ok(views
        .into_iter()
        .filter(|v| v.state == sluice_core::preview::PreviewState::Up && !v.place.gone)
        .map(|v| StaysUp {
            repository: name.clone(),
            name: v.place.name,
            branch: v.place.branch,
            revision: v.place.revision.to_string(),
        })
        .collect())
}

#[cfg(test)]
mod tests {
    use super::super::room::{Asked, Asker, Room};
    use super::*;
    use sluice_seams::{Cost, DeclaredCost};
    use std::path::PathBuf;
    use tokio::time::Instant;

    const BOOT: &str = "6F1D0C52-5C3B-4C43-A1C4-0E0B1F0B7D11";

    fn noon() -> DateTime<Utc> {
        "2026-12-20T12:00:00Z".parse().unwrap()
    }

    /// A host's folder `name` under the kit's state folder.
    fn folder(state: &Path, name: &str) -> Arc<Folder> {
        let dir = state.join(name).join("host");
        std::fs::create_dir_all(&dir).unwrap();
        Arc::new(Folder::open(&dir).unwrap())
    }

    /// A room of four runs of the even share.
    fn room() -> Shared {
        Shared::new(Room::new(
            Cost {
                cores: 16,
                memory: 64 << 30,
            },
            4,
            0,
        ))
    }

    fn drain(folder: &Arc<Folder>) -> Drain {
        Drain::new(folder.clone(), room(), Some(BOOT.into()))
    }

    fn written(folder: &Folder) -> Option<State> {
        let bytes = folder.read(DRAINED).ok()?;
        Some(serde_json::from_slice(&bytes).unwrap())
    }

    fn starts(room: &Shared) -> bool {
        let repository = PathBuf::from("/host/repo.git");
        let asked = room.lock().ask(
            &Asker::Queue(repository.clone()),
            &repository,
            Some("main"),
            &DeclaredCost::EVEN_SHARE,
            Instant::now(),
        );
        matches!(asked.unwrap(), Asked::Held(_))
    }

    /// The file is whole before the room closes, and gone before it opens:
    /// each time the room says that it changed, the file already says so. A
    /// second drain keeps when the first one was.
    #[test]
    fn a_drain_is_written_before_the_room_closes() {
        crate::in_kit(|kit, _| {
            let folder = folder(kit.state(), "written");
            let drain = drain(&folder);
            let seen: Arc<Mutex<Vec<bool>>> = Arc::default();
            let (looking, at) = (seen.clone(), folder.clone());
            // The opened room tells the repository that waits.
            drain
                .room
                .on_free(move |_| looking.lock().unwrap().push(at.read(DRAINED).is_err()));
            drain.close(noon()).unwrap();
            assert_eq!(
                written(&folder),
                Some(State {
                    since: "2026-12-20T12:00:00Z".into(),
                    kept: None
                })
            );
            assert!(!starts(&drain.room));
            drain.close(noon() + chrono::Duration::hours(1)).unwrap();
            assert_eq!(drain.since().unwrap(), "2026-12-20T12:00:00Z");
            assert!(drain.open().unwrap());
            assert_eq!(*seen.lock().unwrap(), [true], "the file went first");
            assert!(starts(&drain.room));
            assert!(!drain.open().unwrap(), "it was open");
        })
    }

    /// A drain whose file cannot be written fails with why and closes
    /// nothing; an undrain whose file cannot be removed leaves the host
    /// drained.
    #[test]
    fn a_drain_that_cannot_be_written_leaves_the_host_open() {
        crate::in_kit(|kit, _| {
            let folder = folder(kit.state(), "unwritten");
            // A folder stands where the file goes.
            let at = folder.path().join(DRAINED);
            std::fs::create_dir(&at).unwrap();
            let drain = drain(&folder);
            let failed = drain.close(noon()).unwrap_err();
            assert!(
                format!("{failed:#}").contains(&at.display().to_string()),
                "{failed:#}"
            );
            assert_eq!(drain.since(), None);
            assert!(starts(&drain.room));

            std::fs::remove_dir(&at).unwrap();
            drain.close(noon()).unwrap();
            std::fs::remove_file(&at).unwrap();
            std::fs::create_dir(&at).unwrap();
            drain.open().unwrap_err();
            assert!(!starts(&drain.room), "the host stays as it was");
        })
    }

    /// A host process that was stopped or killed leaves no boot in the
    /// file, so the next one takes checks and the file goes. So does a file
    /// that does not read.
    #[test]
    fn a_start_after_a_stop_opens_the_host() {
        crate::in_kit(|kit, _| {
            let folder = folder(kit.state(), "stopped");
            assert_eq!(
                start(&folder, Some(BOOT)).unwrap(),
                None,
                "none was drained"
            );
            let drain = drain(&folder);
            drain.close(noon()).unwrap();
            drain.leave(Leaving::Stopped).unwrap();
            assert_eq!(start(&folder, Some(BOOT)).unwrap(), None);
            assert!(folder.read(DRAINED).is_err(), "the file goes");
            folder.write(DRAINED, b"{").unwrap();
            assert_eq!(start(&folder, Some(BOOT)).unwrap(), None);
            assert!(folder.read(DRAINED).is_err(), "the file goes");
        })
    }

    /// The image after one that passed a drained host on starts drained,
    /// since when it was, and names no boot again, so its own stop opens
    /// the host.
    #[test]
    fn a_start_after_a_kept_drain_is_drained() {
        crate::in_kit(|kit, _| {
            let folder = folder(kit.state(), "kept");
            let drain = drain(&folder);
            drain.close(noon()).unwrap();
            drain.leave(Leaving::Afresh).unwrap();
            assert_eq!(written(&folder).unwrap().kept.as_deref(), Some(BOOT));
            assert_eq!(
                start(&folder, Some(BOOT)).unwrap().as_deref(),
                Some("2026-12-20T12:00:00Z")
            );
            assert_eq!(written(&folder).unwrap().kept, None);
            assert_eq!(start(&folder, Some(BOOT)).unwrap(), None);
        })
    }

    /// A machine that restarted since a drained host was passed on takes
    /// checks; so does one whose boot cannot be read.
    #[test]
    fn a_kept_drain_of_another_boot_opens_the_host() {
        crate::in_kit(|kit, _| {
            for (name, now) in [("another", Some("another boot")), ("unread", None)] {
                let folder = folder(kit.state(), name);
                let drain = drain(&folder);
                drain.close(noon()).unwrap();
                drain.leave(Leaving::Idle).unwrap();
                assert_eq!(start(&folder, now).unwrap(), None);
                assert!(folder.read(DRAINED).is_err());
            }
            let folder = folder(kit.state(), "never-read");
            let drain = Drain::new(folder.clone(), room(), None);
            drain.close(noon()).unwrap();
            drain.leave(Leaving::Idle).unwrap();
            assert_eq!(start(&folder, None).unwrap(), None);
        })
    }

    /// The kernel names this boot, the same at each read.
    #[test]
    fn this_machines_boot_reads_the_same_twice() {
        let first = boot().expect("this machine's boot");
        assert!(first.len() >= 32, "{first:?}");
        assert_eq!(boot(), Some(first));
    }

    /// A drain followed over `room`, its clock at noon, the previews `up`,
    /// and `unanswered` commands: what its client reads.
    struct Followed {
        lines: tokio::io::Lines<tokio::io::BufReader<tokio::io::DuplexStream>>,
        unanswered: Arc<std::sync::atomic::AtomicUsize>,
    }

    impl Followed {
        fn of(
            kit: &weir_resident::kit::Kit,
            room: &Shared,
            up: Vec<StaysUp>,
            asked: (bool, bool),
        ) -> Followed {
            use tokio::io::AsyncBufReadExt;
            let unanswered: Arc<std::sync::atomic::AtomicUsize> = Arc::default();
            let count = unanswered.clone();
            let reads = Arc::new(Reads {
                name: Box::new(|r| r.file_stem().unwrap().to_string_lossy().into_owned()),
                previews: Box::new(move || up.clone()),
                unanswered: Box::new(move || count.load(std::sync::atomic::Ordering::SeqCst)),
                now: Box::new(noon),
            });
            let (client, mut host) = tokio::io::duplex(1 << 16);
            let (room, tasks) = (room.clone(), kit.tasks().clone());
            kit.tasks().spawn(move |_| async move {
                let closed = std::future::pending();
                follow(&mut host, &room, reads, &tasks, closed, asked)
                    .await
                    .unwrap();
            });
            Followed {
                lines: tokio::io::BufReader::new(client).lines(),
                unanswered,
            }
        }

        /// The next answer: its text, and its exit where it is the last.
        async fn next(&mut self) -> (String, Option<i32>) {
            let line = self.lines.next_line().await.unwrap().expect("an answer");
            match serde_json::from_str(&line).unwrap() {
                Answer::Stdout(text) => (text, None),
                Answer::Output(o) => (o.stdout, Some(o.code)),
                other => panic!("{other:?}"),
            }
        }

        /// Whether nothing comes for a minute on the kit's clock.
        async fn quiet(&mut self) -> bool {
            tokio::time::timeout(Duration::from_secs(60), self.lines.next_line())
                .await
                .is_err()
        }
    }

    /// An entry of the host's registry, admitted `ago` before noon.
    fn entry(kind: Kind, repository: &str, branch: Option<&str>, place: &str, ago: i64) -> Entry {
        Entry {
            kind,
            repository: PathBuf::from(repository),
            place: place.into(),
            run_dir: PathBuf::new(),
            pid: std::process::id(),
            admitted: (noon() - chrono::Duration::seconds(ago))
                .to_rfc3339_opts(chrono::SecondsFormat::Secs, true),
            branch: branch.map(str::to_string),
            cost: None,
            asked: false,
        }
    }

    /// The checks `entries` running on a drained host, each until its
    /// admission drops, in its registry `name`; and the host's room.
    fn running(
        state: &Path,
        name: &str,
        entries: &[Entry],
    ) -> (Shared, Vec<crate::host_count::Admission>) {
        let registry = crate::host_count::HostCount::new(state.join(name).join("running"));
        let all = Cost {
            cores: 16,
            memory: 64 << 30,
        };
        let held = entries
            .iter()
            .map(|e| registry.admit(e, all, 4).unwrap().expect("room"))
            .collect();
        let room = Shared::new(Room::over(registry, all, 4, 0));
        room.drain("2026-12-20T12:00:00Z".into());
        (room, held)
    }

    fn combination() -> Entry {
        entry(
            Kind::Queue,
            "/host/sluice.git",
            Some("main"),
            "sluice/try/main/4",
            252,
        )
    }

    fn agents() -> Entry {
        entry(
            Kind::Session,
            "/host/timber.git",
            Some("bolt/x"),
            "session/feat",
            12,
        )
    }

    /// A drain names a combination's checks and an agent's, each with its
    /// repository, branch, checkout and time; once the agent's end it names
    /// the combination's alone; and once that ends and its client has its
    /// result, it says that none is left. A change that ends no check says
    /// nothing.
    #[test]
    fn a_drain_names_each_check_until_none_is_left() {
        weir_resident::kit::run(crate::kit_setup(), |kit| async move {
            let (room, mut held) = running(kit.state(), "each", &[combination(), agents()]);
            let mut drain = Followed::of(&kit, &room, Vec::new(), (true, false));
            assert_eq!(
                drain.next().await,
                (
                    "waiting for 2 checks:\n  \
                     sluice main · a combination's checks in sluice/try/main/4 · 4m 12s\n  \
                     timber bolt/x · an agent's check in session/feat · 12s\n"
                        .into(),
                    None
                )
            );
            room.changed();
            assert!(drain.quiet().await);
            drop(held.pop());
            room.changed();
            assert_eq!(
                drain.next().await,
                (
                    "waiting for 1 check:\n  \
                     sluice main · a combination's checks in sluice/try/main/4 · 4m 12s\n"
                        .into(),
                    None
                )
            );
            drain
                .unanswered
                .store(1, std::sync::atomic::Ordering::SeqCst);
            drop(held.pop());
            room.changed();
            assert!(drain.quiet().await, "a check's client has no result yet");
            drain
                .unanswered
                .store(0, std::sync::atomic::Ordering::SeqCst);
            room.changed();
            assert_eq!(
                drain.next().await,
                ("no check is left on this host\n".into(), Some(0))
            );
        });
    }

    /// A part held before the drain, whose run has not started, is waited
    /// for: named as about to start, then by its checkout.
    #[test]
    fn a_drain_counts_a_part_held_and_not_started() {
        weir_resident::kit::run(crate::kit_setup(), |kit| async move {
            let (room, _) = running(kit.state(), "held", &[]);
            room.open();
            let repository = PathBuf::from("/host/sluice.git");
            let part = room
                .hold(
                    sluice_seams::RunKind::Queue,
                    &repository,
                    "main",
                    &DeclaredCost::EVEN_SHARE,
                )
                .unwrap()
                .expect("a part");
            let holding = part.take::<super::super::room::Holding>().ok().unwrap();
            room.drain("2026-12-20T12:00:00Z".into());
            let mut drain = Followed::of(&kit, &room, Vec::new(), (true, false));
            let (said, exit) = drain.next().await;
            assert!(
                said.contains("sluice main · a combination's checks, about to start"),
                "{said}"
            );
            assert_eq!(exit, None);
            holding
                .begin("sluice/try/main/5", &kit.state().join("no-run"))
                .unwrap();
            room.changed();
            let (said, _) = drain.next().await;
            assert!(said.contains("in sluice/try/main/5"), "{said}");
            drop(holding);
            assert_eq!(drain.next().await.1, Some(0));
        });
    }

    /// An older sluice's check, whose record names no branch, is named by
    /// its repository and its checkout, and waited for; in the document its
    /// branch is null.
    #[test]
    fn a_drain_names_a_check_of_no_branch() {
        weir_resident::kit::run(crate::kit_setup(), |kit| async move {
            let old = entry(Kind::Session, "/host/weir.git", None, "session/old", 3723);
            let (room, held) = running(kit.state(), "old", &[old]);
            let mut drain = Followed::of(&kit, &room, Vec::new(), (true, false));
            assert_eq!(
                drain.next().await.0,
                "waiting for 1 check:\n  weir · an agent's check in session/old · 1h 2m\n"
            );
            let mut document = Followed::of(&kit, &room, Vec::new(), (false, true));
            let (doc, exit) = document.next().await;
            assert_eq!(exit, Some(0));
            let doc: serde_json::Value = serde_json::from_str(&doc).unwrap();
            assert_eq!(
                doc,
                serde_json::json!({
                    "drained": "2026-12-20T12:00:00Z",
                    "waiting_for": [{
                        "repository": "weir",
                        "branch": null,
                        "place": "session/old",
                        "kind": "agent",
                        "started": "2026-12-20T10:57:57Z",
                    }],
                    "previews": [],
                })
            );
            drop(held);
            room.changed();
            assert_eq!(drain.next().await.1, Some(0));
        });
    }

    /// A check asked for at a landed revision, whose entry is a session's in
    /// every other way, is named as one and no agent's.
    #[test]
    fn a_drain_names_an_asked_check_as_one() {
        let asked = Entry {
            asked: true,
            ..entry(
                Kind::Session,
                "/host/sluice.git",
                Some("main"),
                "sluice/try/main/7",
                90,
            )
        };
        let check = Check::of(&asked, "sluice".into());
        assert_eq!(check.kind, "asked");
        assert_eq!(
            check.line(noon()),
            "  sluice main · a check asked for at a landed revision in sluice/try/main/7 · 1m 30s"
        );
    }

    /// A preview that is up is named as staying up, and not waited for; one
    /// whose command still runs is a check.
    #[test]
    fn a_drain_names_the_previews_that_stay_up() {
        weir_resident::kit::run(crate::kit_setup(), |kit| async move {
            let up = StaysUp {
                repository: "sluice".into(),
                name: "preview/0123456789ab".into(),
                branch: "main".into(),
                revision: "0123456789ab".into(),
            };
            let (room, _) = running(kit.state(), "up", &[]);
            let mut drain = Followed::of(&kit, &room, vec![up.clone()], (true, false));
            assert_eq!(
                drain.next().await,
                (
                    "no check is left on this host\n\
                     stays up: preview/0123456789ab of main in sluice\n"
                        .into(),
                    Some(0)
                )
            );
            let starting = entry(
                Kind::Session,
                "/host/sluice.git",
                Some("main"),
                "preview/ba9876543210",
                5,
            );
            let (room, _held) = running(kit.state(), "starting", &[starting]);
            let mut drain = Followed::of(&kit, &room, vec![up], (true, false));
            let (said, exit) = drain.next().await;
            assert!(
                said.contains("sluice main · a preview's command in preview/ba9876543210 · 5s"),
                "{said}"
            );
            assert_eq!(exit, None);
        });
    }

    /// A drain that waits as the host is opened says that the host takes
    /// checks again, and exits 1, its check still running.
    #[test]
    fn a_drain_ends_when_the_host_is_opened() {
        weir_resident::kit::run(crate::kit_setup(), |kit| async move {
            let (room, held) = running(kit.state(), "opened", &[combination()]);
            let mut drain = Followed::of(&kit, &room, Vec::new(), (true, false));
            assert_eq!(drain.next().await.1, None);
            room.open();
            let (said, exit) = drain.next().await;
            assert!(said.contains("takes checks again"), "{said}");
            assert_eq!(exit, Some(crate::FAILED));
            assert_eq!(held.len(), 1);
        });
    }

    /// With `--no-wait` a drain names what runs and exits 0 at once, the
    /// check still running.
    #[test]
    fn a_drain_that_does_not_wait_answers_at_once() {
        weir_resident::kit::run(crate::kit_setup(), |kit| async move {
            let (room, held) = running(kit.state(), "no-wait", &[combination()]);
            let mut drain = Followed::of(&kit, &room, Vec::new(), (false, false));
            assert_eq!(
                drain.next().await,
                (
                    "1 check runs:\n  \
                     sluice main · a combination's checks in sluice/try/main/4 · 4m 12s\n"
                        .into(),
                    Some(0)
                )
            );
            assert_eq!(held.len(), 1);
        });
    }

    /// An undrain of an open host says that it is not drained, and exits 0;
    /// one that opened it says so; one that failed exits 3.
    #[test]
    fn an_undrain_of_an_open_host_says_so() {
        let said = |opened, json| match undrained(opened, json) {
            Answer::Output(o) => (o.stdout, o.code),
            other => panic!("{other:?}"),
        };
        assert_eq!(
            said(Ok(false), false),
            ("the host is not drained: it takes checks\n".into(), 0)
        );
        assert_eq!(
            said(Ok(true), false),
            ("the host takes checks again\n".into(), 0)
        );
        assert_eq!(said(Ok(false), true), ("{\"opened\":false}\n".into(), 0));
        assert_eq!(said(Err(anyhow::anyhow!("no")), false).1, 3);
    }
}
