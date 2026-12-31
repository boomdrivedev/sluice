//! The host process's own log, `host/log`: what is written to it, and where
//! it ends.
//!
//! The process opens the file itself once it holds the host's lock, and
//! sends its output there, whoever started it: launchd, systemd or a
//! command. So it can move the file and send its output to a new one. What it
//! says before then goes where its starter sends it. On a Mac that is a file
//! that launchd opened, whose name it can't take away, so that one is copied
//! aside and emptied in place ([`turn_opened`]). On NixOS it is the journal,
//! which has an end of its own.
//!
//! An act is a line each time ([`log`]). A failure, a refusal and a slow read
//! are a line once, and each hour after that a count of how often it came
//! again ([`log_again`]). A read that is answered well is no line.
//!
//! Each line is cleaned of what reads as a secret, and no line holds a
//! variable of a caller's environment
//! (`no-tool-repeats-a-secret-or-a-private-name@05fee066a88b`,
//! `a-check-never-reaches-a-credential-of-its-host@9a19d6c34b60`).

use std::collections::BTreeMap;
use std::fs::File;
use std::os::fd::AsFd;
use std::os::unix::fs::MetadataExt;
use std::path::{Path, PathBuf};
use std::sync::{Arc, LazyLock, Mutex, MutexGuard};
use std::time::{Duration, Instant};

use anyhow::{Context, Result};
use regex::Regex;

use super::folder::{Folder, How};
use super::protocol::Output;
use super::LOG;
use crate::scrub::Scrub;

/// The size at which the log is turned over, 16 MiB.
pub const TURNS_AT: u64 = 16 << 20;

/// How many logs before this one are kept, `log.1` the newest.
pub const KEPT: usize = 4;

/// How long a line that comes again is counted before the count is said.
const COUNTED_FOR: Duration = Duration::from_secs(60 * 60);

/// How many lines that may come again are held at one time.
const HELD: usize = 256;

/// A read that takes this long is slow, and is said.
pub const SLOW: Duration = Duration::from_secs(10);

/// The most characters of a failure's words that a line holds.
const WORDS: usize = 1024;

/// How long what cleans the lines is used before the host's settings are
/// read again.
const CLEANS_FOR: Duration = Duration::from_secs(60);

/// This process's log.
static OWN: Mutex<Own> = Mutex::new(Own {
    folder: None,
    stuck: false,
    again: Again(BTreeMap::new()),
});

struct Own {
    /// The folder that holds the log, once this process writes to it.
    folder: Option<Arc<Folder>>,
    /// Whether the log was last found too big and could not be turned over,
    /// which is said once.
    stuck: bool,
    again: Again,
}

fn own() -> MutexGuard<'static, Own> {
    OWN.lock().unwrap_or_else(|e| e.into_inner())
}

impl Own {
    fn write(&mut self, lines: &[String]) {
        for line in lines {
            eprintln!("{} {line}", now());
        }
        self.turn_if_due();
    }

    /// Turn the log over where it reached its size.
    fn turn_if_due(&mut self) {
        let Some(folder) = &self.folder else {
            return;
        };
        let size = File::from(match std::io::stderr().as_fd().try_clone_to_owned() {
            Ok(fd) => fd,
            Err(_) => return,
        })
        .metadata()
        .map_or(0, |m| m.len());
        if size < TURNS_AT {
            self.stuck = false;
            return;
        }
        match turn(folder).and_then(|file| send_output_to(&file)) {
            Ok(()) => self.stuck = false,
            Err(e) if !self.stuck => {
                self.stuck = true;
                eprintln!(
                    "{} sluice host: warning: its log could not be turned over: {e:#}",
                    now()
                );
            }
            Err(_) => {}
        }
    }
}

fn now() -> String {
    chrono::Utc::now().to_rfc3339_opts(chrono::SecondsFormat::Secs, true)
}

/// A line in the host process's log, which is its stderr.
pub(crate) fn log(line: &str) {
    let line = cleaned(line);
    own().write(&[line]);
}

/// A line that may come again and again, such as a failure: written once,
/// then counted, and the count said each hour while it comes.
pub(crate) fn log_again(line: &str) {
    log_again_with(line, "");
}

/// [`log_again`], with `once` after the line where it is written: what
/// differs each time, such as how long a read took.
pub(crate) fn log_again_with(line: &str, once: &str) {
    let line = cleaned(line);
    let mut own = own();
    let lines = own.again.said(&line, once, Instant::now(), &now());
    own.write(&lines);
}

/// The counts that are due, and the log turned over where output that is no
/// line of its own filled it: each minute.
pub(crate) fn tick() {
    let mut own = own();
    let lines = own.again.due(Instant::now(), &now(), false);
    own.write(&lines);
}

/// Every count not said yet, as the process ends or starts afresh.
pub(crate) fn settle() {
    let mut own = own();
    let lines = own.again.due(Instant::now(), &now(), true);
    own.write(&lines);
}

/// The lines that came again, each with how often.
struct Again(BTreeMap<String, Came>);

struct Came {
    /// When it, or its last count, was written.
    said: Instant,
    /// The same, as its count says it.
    since: String,
    /// How often it came again since.
    times: u64,
}

impl Came {
    fn count(&self, line: &str) -> Option<String> {
        (self.times > 0).then(|| {
            let times = match self.times {
                1 => "once".to_string(),
                n => format!("{n} times"),
            };
            format!("{line} (again {times} since {})", self.since)
        })
    }
}

impl Again {
    /// What to write as `line` comes, `once` after it where it is new.
    fn said(&mut self, line: &str, once: &str, now: Instant, at: &str) -> Vec<String> {
        if let Some(came) = self.0.get_mut(line) {
            came.times += 1;
            return Vec::new();
        }
        let mut lines = Vec::new();
        if self.0.len() >= HELD {
            let oldest = self.0.iter().min_by_key(|(_, came)| came.said);
            if let Some(oldest) = oldest.map(|(line, _)| line.clone()) {
                let came = self.0.remove(&oldest);
                lines.extend(came.and_then(|came| came.count(&oldest)));
            }
        }
        self.0.insert(
            line.to_string(),
            Came {
                said: now,
                since: at.to_string(),
                times: 0,
            },
        );
        lines.push(format!("{line}{once}"));
        lines
    }

    /// The counts of an hour, or `all` of them. A line that did not come
    /// again for an hour is let go, so it is new when it comes next.
    fn due(&mut self, now: Instant, at: &str, all: bool) -> Vec<String> {
        let mut lines = Vec::new();
        self.0.retain(|line, came| {
            if !all && now.saturating_duration_since(came.said) < COUNTED_FOR {
                return true;
            }
            let Some(count) = came.count(line) else {
                return false;
            };
            lines.push(count);
            *came = Came {
                said: now,
                since: at.to_string(),
                times: 0,
            };
            true
        });
        lines
    }
}

/// `line` with nothing in it that reads as a secret: the values of this
/// process's secret variables, those that the host's settings give, what is
/// shaped as a token, and who an address signs in as.
fn cleaned(line: &str) -> String {
    static CLEANS: Mutex<Option<(Instant, Arc<Scrub>)>> = Mutex::new(None);
    let scrub = {
        let mut held = CLEANS.lock().unwrap_or_else(|e| e.into_inner());
        match &*held {
            Some((read, scrub)) if read.elapsed() < CLEANS_FOR => scrub.clone(),
            _ => {
                let scrub =
                    Arc::new(Scrub::here().unwrap_or_else(|_| {
                        Scrub::new(std::env::vars_os().filter_map(|(k, v)| {
                            Some((k.into_string().ok()?, v.into_string().ok()?))
                        }))
                    }));
                *held = Some((Instant::now(), scrub.clone()));
                scrub
            }
        }
    };
    without_users(&scrub.scrub(line))
}

/// `line` with no user or password in an address.
fn without_users(line: &str) -> String {
    static USER: LazyLock<Regex> =
        LazyLock::new(|| Regex::new(r"://[^/\s@]+@").expect("an address's user"));
    USER.replace_all(line, "://[redacted]@").into_owned()
}

/// What `output` says of why it failed, in one line: its standard error, or
/// where that is empty its standard output.
pub(super) fn words_of(output: &Output) -> String {
    let said = output.stderr.join(" ");
    let said = match said.trim() {
        "" => output.stdout.trim(),
        said => said,
    };
    let said = said.split_whitespace().collect::<Vec<_>>().join(" ");
    match said.char_indices().nth(WORDS) {
        Some((at, _)) => format!("{}…", &said[..at]),
        None => said,
    }
}

/// Whether `output` is a read that was not answered: it failed, or it was
/// asked for what there is not. Every other exit is the answer.
pub(super) fn unanswered(output: &Output) -> bool {
    matches!(output.code, crate::INTERNAL | crate::USAGE)
}

/// What the log says of the read `asked` of `at`, which gave `output` after
/// `took`: nothing where it was answered well and in time.
pub(super) fn read_ended(at: &Path, asked: &str, output: &Output, took: Duration) {
    let read = format!("sluice host: {}: read {asked}", at.display());
    if unanswered(output) {
        log_again(&format!(
            "{read} failed, exit {}: {}",
            output.code,
            words_of(output)
        ));
    } else if took >= SLOW {
        log_again_with(
            &format!("{read} was slow"),
            &format!(": it took {} s", took.as_secs()),
        );
    }
}

/// The log's name `n` turns ago.
fn kept(n: usize) -> String {
    format!("{LOG}.{n}")
}

/// Send this process's output to the log in `folder`, after what the
/// process before it wrote, and turn the log over first where it is too big
/// already. Nothing in it is deleted: it is `log.1` then.
pub(super) fn take(folder: &Arc<Folder>) -> Result<()> {
    let file = folder
        .file(LOG, How::Append)
        .with_context(|| format!("opening {}", folder.path().join(LOG).display()))?;
    send_output_to(&file)?;
    let mut own = own();
    own.folder = Some(folder.clone());
    own.turn_if_due();
    Ok(())
}

fn send_output_to(file: &File) -> Result<()> {
    nix::unistd::dup2_stdout(file).context("sending the host process's output to its log")?;
    nix::unistd::dup2_stderr(file).context("sending the host process's output to its log")?;
    Ok(())
}

/// Turn the log in `folder` over: each kept one moves one on, the oldest
/// goes, and the log is `log.1`. The new, empty log. It is made first, so
/// where that fails nothing moved.
fn turn(folder: &Folder) -> Result<File> {
    let new = format!(".{LOG}.new");
    let file = folder
        .file(&new, How::Append)
        .with_context(|| format!("making {}", folder.path().join(&new).display()))?;
    for n in (1..KEPT).rev() {
        if folder.file(&kept(n), How::Read).is_ok() {
            folder.rename(&kept(n), &kept(n + 1))?;
        }
    }
    folder.rename(LOG, &kept(1))?;
    folder.rename(&new, LOG)?;
    Ok(file)
}

/// Turn over the file that a service manager opened for this process's
/// output, such as launchd's `StandardErrorPath`, where it is too big. The
/// manager holds it by its name and by its open file, so it stays in place:
/// it is copied aside, and emptied only once the copy is whole. `own` is the
/// folder of the process's own log, which [`take`] turns over.
pub(super) fn turn_opened(own: &Folder) {
    let held = [
        std::io::stdout().as_fd().try_clone_to_owned(),
        std::io::stderr().as_fd().try_clone_to_owned(),
    ];
    let held = held.map(|fd| fd.ok().map(File::from));
    let mut held: Vec<&File> = held.iter().flatten().collect();
    held.retain(|file| file.metadata().is_ok_and(|m| m.is_file()));
    // The two can be one file, opened twice: each writes at its end before
    // either is emptied.
    let turned = held
        .iter()
        .try_for_each(|file| match file.metadata()?.len() < TURNS_AT {
            true => Ok(()),
            false => held.iter().try_for_each(|file| at_its_end(file)),
        })
        .and_then(|()| {
            held.iter()
                .try_for_each(|file| turn_in_place(file, own, TURNS_AT).map(drop))
        });
    if let Err(e) = turned {
        log(&format!(
            "sluice daemon: warning: the file of its output could not be turned over: {e:#}"
        ));
    }
}

/// [`turn_opened`] of the file `held`, at the size `at`: whether it was
/// turned over.
fn turn_in_place(held: &File, own: &Folder, at: u64) -> Result<bool> {
    let is = held.metadata()?;
    let kind = is.file_type();
    if !kind.is_file() || is.len() < at {
        return Ok(false);
    }
    let same = |m: &std::fs::Metadata| (m.dev(), m.ino()) == (is.dev(), is.ino());
    if own
        .file(LOG, How::Read)
        .and_then(|f| f.metadata())
        .is_ok_and(|m| same(&m))
    {
        return Ok(false);
    }
    let path = path_of(held)?;
    if !std::fs::metadata(&path).is_ok_and(|m| same(&m)) {
        anyhow::bail!("{} is another file now", path.display());
    }
    let beside = |end: String| {
        let mut name = path.clone().into_os_string();
        name.push(end);
        PathBuf::from(name)
    };
    let new = beside(".new".into());
    let _ = std::fs::remove_file(&new);
    let copied =
        std::fs::copy(&path, &new).with_context(|| format!("copying {}", path.display()))?;
    if copied < is.len() {
        let _ = std::fs::remove_file(&new);
        anyhow::bail!("the copy of {} is not whole", path.display());
    }
    for n in (1..KEPT).rev() {
        let from = beside(format!(".{n}"));
        if from.exists() {
            std::fs::rename(&from, beside(format!(".{}", n + 1)))?;
        }
    }
    std::fs::rename(&new, beside(".1".into()))?;
    at_its_end(held)?;
    nix::unistd::ftruncate(held, 0).with_context(|| format!("emptying {}", path.display()))?;
    Ok(true)
}

/// Have `held` written at its end from here, so what comes after it is
/// emptied begins the file and leaves no hole in it.
fn at_its_end(held: &File) -> Result<()> {
    let flags = nix::fcntl::fcntl(held, nix::fcntl::FcntlArg::F_GETFL)?;
    let flags = nix::fcntl::OFlag::from_bits_truncate(flags) | nix::fcntl::OFlag::O_APPEND;
    nix::fcntl::fcntl(held, nix::fcntl::FcntlArg::F_SETFL(flags))?;
    Ok(())
}

/// The path of the open file `held`.
fn path_of(held: &File) -> Result<PathBuf> {
    #[cfg(target_os = "macos")]
    {
        let mut path = PathBuf::new();
        nix::fcntl::fcntl(held, nix::fcntl::FcntlArg::F_GETPATH(&mut path))?;
        Ok(path)
    }
    #[cfg(not(target_os = "macos"))]
    {
        use std::os::fd::AsRawFd;
        Ok(std::fs::read_link(format!(
            "/proc/self/fd/{}",
            held.as_raw_fd()
        ))?)
    }
}

#[cfg(test)]
mod tests {
    use std::io::Write as _;

    use super::*;

    const LINE: &str = "sluice host: /r/.git: read {\"ask\":\"overview\"} failed, exit 3: no";

    /// The same failure a thousand times is one line, and one count at the
    /// hour's end; once it stopped for an hour, it is new when it comes.
    #[test]
    fn a_failure_that_comes_again_is_one_line_and_then_a_count() {
        let mut again = Again(BTreeMap::new());
        let start = Instant::now();
        assert_eq!(again.said(LINE, "", start, "T0"), [LINE]);
        for _ in 0..1000 {
            assert!(again.said(LINE, "", start, "T1").is_empty());
        }
        assert!(again.due(start, "T1", false).is_empty(), "within the hour");
        let hour = start + COUNTED_FOR;
        assert_eq!(
            again.due(hour, "T2", false),
            [format!("{LINE} (again 1000 times since T0)")]
        );
        assert!(again.said(LINE, "", hour, "T2").is_empty());
        assert_eq!(
            again.due(hour + COUNTED_FOR, "T3", false),
            [format!("{LINE} (again once since T2)")]
        );
        assert!(again.due(hour + COUNTED_FOR * 2, "T4", false).is_empty());
        assert_eq!(again.said(LINE, "", hour, "T5"), [LINE]);
    }

    /// A slow read's time is on its one line, and is no part of what makes
    /// the line the same.
    #[test]
    fn a_slow_read_is_said_once_with_its_time() {
        let mut again = Again(BTreeMap::new());
        let start = Instant::now();
        assert_eq!(
            again.said("read was slow", ": it took 12 s", start, "T0"),
            ["read was slow: it took 12 s"]
        );
        assert!(again
            .said("read was slow", ": it took 31 s", start, "T0")
            .is_empty());
    }

    /// As the process ends each count is said, and no more lines are held
    /// than [`HELD`]: the one let go says its count.
    #[test]
    fn no_count_is_lost() {
        let mut again = Again(BTreeMap::new());
        let start = Instant::now();
        again.said(LINE, "", start, "T0");
        again.said(LINE, "", start, "T0");
        for n in 1..HELD {
            again.said(&format!("other {n}"), "", start + COUNTED_FOR / 2, "T1");
        }
        assert_eq!(
            again.said("one more", "", start + COUNTED_FOR / 2, "T1"),
            [format!("{LINE} (again once since T0)"), "one more".into()]
        );
        assert_eq!(again.0.len(), HELD);
        again.said("one more", "", start, "T2");
        assert_eq!(
            again.due(start, "T2", true),
            ["one more (again once since T1)"]
        );
    }

    /// Each turn keeps what the log held, moves the kept ones on and lets
    /// only the oldest go.
    #[test]
    fn a_turn_keeps_a_few_logs_and_the_oldest_goes() {
        crate::in_kit(|kit, _| {
            let dir = kit.state().join("turns");
            std::fs::create_dir_all(&dir).unwrap();
            let folder = Folder::open(&dir).unwrap();
            let mut file = folder.file(LOG, How::Append).unwrap();
            for n in 0..=KEPT {
                write!(file, "log {n}").unwrap();
                file = turn(&folder).unwrap();
                assert_eq!(folder.read(LOG).unwrap(), b"");
                assert_eq!(folder.read("log.1").unwrap(), format!("log {n}").as_bytes());
            }
            assert_eq!(folder.read(&kept(KEPT)).unwrap(), b"log 1", "log 0 went");
            assert_eq!(std::fs::read_dir(&dir).unwrap().count(), KEPT + 1);
        })
    }

    /// A file that another opened for the process is copied aside and
    /// emptied in place: the one who holds it writes on in the same file.
    #[test]
    fn a_file_the_service_manager_holds_is_turned_over_in_place() {
        crate::in_kit(|kit, _| {
            let dir = kit.state().join("opened");
            std::fs::create_dir_all(&dir).unwrap();
            let folder = Folder::open(&dir).unwrap();
            let path = dir.join("daemon.log");
            // Not opened to append, as a manager may open it.
            let mut held = File::create(&path).unwrap();
            held.write_all(b"before").unwrap();
            let same = std::fs::metadata(&path).unwrap().ino();
            assert!(!turn_in_place(&held, &folder, 7).unwrap(), "small enough");
            assert!(turn_in_place(&held, &folder, 6).unwrap());
            held.write_all(b"after").unwrap();
            assert_eq!(std::fs::read(&path).unwrap(), b"after");
            assert_eq!(std::fs::metadata(&path).unwrap().ino(), same);
            assert_eq!(std::fs::read(dir.join("daemon.log.1")).unwrap(), b"before");
            // The process's own log is turned over by its name alone.
            let mut own = folder.file(LOG, How::Append).unwrap();
            own.write_all(b"its own").unwrap();
            assert!(!turn_in_place(&own, &folder, 1).unwrap());
        })
    }

    /// An address's user and what is shaped as a token are in no line.
    #[test]
    fn a_line_holds_no_secret() {
        let line = cleaned(
            "fetching https://x-access-token:s3cr3tw0rd@example.com/a/b failed: \
             ghs_0123456789abcdefghij",
        );
        assert!(!line.contains("s3cr3tw0rd"), "{line}");
        assert!(!line.contains("ghs_"), "{line}");
        assert!(line.contains("example.com/a/b failed"), "{line}");
    }
}
