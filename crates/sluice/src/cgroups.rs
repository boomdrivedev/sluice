//! Each run in a cgroup of its own on Linux, beside the host process in
//! the cgroup that the host process's unit delegates to it, so the
//! kernel's memory killer ends the run it kills in, and that run alone,
//! and the memory a branch's policy states is held as the run's
//! `memory.max` (`a-run-is-recorded-with-what-its-executor-enforced@7fb45d1de721`).
//!
//! ```text
//! <the unit's cgroup>/   delegated by systemd; memory on for its
//!                        subgroups
//!   host/                the host process and each run's supervisor
//!   run-<pid>/           one run's checks, made by its supervisor <pid>
//!   release-<pid>-<n>/   one release command, made by the process <pid>
//! ```
//!
//! Each cgroup a run or a release is given sets `memory.oom.group`, so a
//! memory kill ends every process of it together, and holds the memory
//! the policy states as its `memory.max`, with no swap beyond it
//! (`memory.swap.max` 0, where the kernel counts swap). Where the policy
//! states none, it
//! sets no limit: a check's declared cost is a count for the host's room,
//! never a limit (`the-hosts-bound-is-one-count-that-sluice-host-keeps@4502b07d8c28`).
//! The command joins its cgroup between its fork and its exec, so nothing
//! it starts is outside it. Once the command's group has ended, its
//! `memory.events` says whether the memory killer ended any of it, and
//! whatever is left in it is ended and the cgroup removed.
//!
//! The host process readies the unit's cgroup as it starts ([`prepare`]):
//! where it is in the `host/` subgroup of a service's cgroup, as the
//! unit's `DelegateSubgroup` puts it, it stays there; where its own cgroup
//! carries the mark a system manager gives a cgroup it delegates, it moves
//! into `host/`. It then turns the memory controller on for the
//! subgroups. Where it finds no such cgroup,
//! on macOS, on a pool's runner, or in a host process that no unit
//! started, no run gets a cgroup, and the open executor refuses a stated
//! memory, as it cannot hold it.

use std::ffi::{CStr, CString};
use std::io::{ErrorKind, Write as _};
use std::os::unix::ffi::OsStrExt as _;
use std::path::{Path, PathBuf};
use std::sync::OnceLock;
use std::time::{Duration, Instant};

use anyhow::{bail, Context, Result};
use serde::{Deserialize, Serialize};

/// The subgroup of the unit's cgroup that the host process runs in, which
/// the NixOS module names as its unit's `DelegateSubgroup`.
pub const HOST: &str = "host";

/// Where the kernel mounts the unified cgroup hierarchy.
#[cfg(target_os = "linux")]
const MOUNT: &str = "/sys/fs/cgroup";

/// How long the processes left in a cgroup have to be gone once killed,
/// before it is removed.
const EMPTIED: Duration = Duration::from_secs(5);

/// The unit's cgroup, once this host process has readied it.
static BASE: OnceLock<PathBuf> = OnceLock::new();

/// The unit's cgroup that this process gives each run a cgroup under, where
/// it is a host process that readied one as it started.
pub fn base() -> Option<&'static Path> {
    BASE.get().map(PathBuf::as_path)
}

/// What a run's or a release's cgroup is made with: the unit's cgroup it is
/// made in, and the memory the branch's policy states, in bytes, which it
/// holds as its `memory.max`.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct Held {
    pub base: PathBuf,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub memory: Option<u64>,
}

impl Held {
    /// A cgroup under this process's unit's cgroup, holding `memory`; none
    /// where this process readied none.
    pub fn here(memory: Option<u64>) -> Option<Held> {
        base().map(|base| Held {
            base: base.to_path_buf(),
            memory,
        })
    }
}

/// How the kernel's memory killer ended a run.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct MemoryKill {
    /// The memory the policy states, where the run reached it; none where
    /// the host ran out of memory.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub limit: Option<u64>,
}

impl MemoryKill {
    /// Why the checks it ended have no outcome.
    pub fn words(&self) -> String {
        match self.limit {
            Some(m) => format!(
                "the kernel's memory killer ended the run at its [executor] memory of {m} bytes"
            ),
            None => "the host ran out of memory, and the kernel's memory killer ended the run"
                .to_string(),
        }
    }
}

/// Readies the cgroup that this host process's unit delegates to it, as the
/// host process starts, and keeps it for the runs this process starts: the
/// cgroup readied, or none where this process runs under no such unit. An
/// error where it does and the cgroup could not be readied, and its runs
/// then get none.
pub fn prepare() -> Result<Option<PathBuf>> {
    let Some(own) = own_cgroup()? else {
        return Ok(None);
    };
    let Some(base) = delegated_base(&own, marked) else {
        return Ok(None);
    };
    ready(&base, &own, std::process::id())?;
    let _ = BASE.set(base.clone());
    Ok(Some(base))
}

/// The unit's cgroup `base` readied for the process `pid`, whose cgroup is
/// `own`: the process in `host/`, and the memory controller on for the
/// subgroups.
fn ready(base: &Path, own: &Path, pid: u32) -> Result<()> {
    let controllers = std::fs::read_to_string(base.join("cgroup.controllers"))
        .with_context(|| format!("reading {}", base.join("cgroup.controllers").display()))?;
    if !controllers.split_whitespace().any(|c| c == "memory") {
        bail!(
            "{} has no memory controller delegated to it",
            base.display()
        );
    }
    if own == base {
        let host = base.join(HOST);
        match std::fs::create_dir(&host) {
            Ok(()) => {}
            Err(e) if e.kind() == ErrorKind::AlreadyExists => {}
            Err(e) => return Err(e).with_context(|| format!("making {}", host.display())),
        }
        set(&host, "cgroup.procs", &pid.to_string())?;
    }
    set(base, "cgroup.subtree_control", "+memory")
}

/// The cgroup a unit delegates to a process in `own`, where `marked` says
/// whether a manager marked a cgroup as delegated: `own`'s parent where
/// `own` is that parent's `host` subgroup, and the parent is a service's
/// cgroup, which systemd gives a subgroup only where the service's cgroup
/// is delegated, or is marked; `own` itself where it is marked; none
/// otherwise. A user's manager marks none of its units' cgroups, so a
/// user unit is known by its `host` subgroup alone.
fn delegated_base(own: &Path, marked: impl Fn(&Path) -> bool) -> Option<PathBuf> {
    if let Some(parent) = own.parent() {
        let service = parent
            .file_name()
            .is_some_and(|n| n.to_string_lossy().ends_with(".service"));
        if own.file_name().is_some_and(|n| n == HOST) && (service || marked(parent)) {
            return Some(parent.to_path_buf());
        }
    }
    marked(own).then(|| own.to_path_buf())
}

/// This process's cgroup in the unified hierarchy, where Linux mounts one.
#[cfg(target_os = "linux")]
fn own_cgroup() -> Result<Option<PathBuf>> {
    let text = match std::fs::read_to_string("/proc/self/cgroup") {
        Ok(text) => text,
        Err(e) if e.kind() == ErrorKind::NotFound => return Ok(None),
        Err(e) => return Err(e).context("reading /proc/self/cgroup"),
    };
    let Some(path) = unified(&text) else {
        return Ok(None);
    };
    let own = Path::new(MOUNT).join(path.trim_start_matches('/'));
    Ok(own.join("cgroup.controllers").exists().then_some(own))
}

/// No cgroups but Linux's.
#[cfg(not(target_os = "linux"))]
fn own_cgroup() -> Result<Option<PathBuf>> {
    Ok(None)
}

/// The path in the unified hierarchy that `/proc/<pid>/cgroup` names: its
/// `0::` line's.
#[cfg(any(target_os = "linux", test))]
fn unified(text: &str) -> Option<&str> {
    text.lines().find_map(|l| l.strip_prefix("0::"))
}

/// Whether systemd marked `dir` as a cgroup it delegates: its
/// `user.delegate` attribute, or a system manager's `trusted.delegate`,
/// is `1`.
#[cfg(target_os = "linux")]
fn marked(dir: &Path) -> bool {
    let Ok(path) = CString::new(dir.as_os_str().as_bytes()) else {
        return false;
    };
    [c"user.delegate", c"trusted.delegate"].iter().any(|name| {
        let mut value = [0u8; 8];
        // SAFETY: both names are NUL-terminated and outlive the call, and
        // the kernel writes at most `value.len()` bytes into `value`.
        let n = unsafe {
            libc::getxattr(
                path.as_ptr(),
                name.as_ptr(),
                value.as_mut_ptr().cast(),
                value.len(),
            )
        };
        n == 1 && value[0] == b'1'
    })
}

#[cfg(not(target_os = "linux"))]
fn marked(_: &Path) -> bool {
    false
}

/// Writes `value` into the interface file `file` of the cgroup `dir`.
fn set(dir: &Path, file: &str, value: &str) -> Result<()> {
    let path = dir.join(file);
    std::fs::OpenOptions::new()
        .write(true)
        .create(true)
        .truncate(true)
        .open(&path)
        .and_then(|mut f| f.write_all(value.as_bytes()))
        .with_context(|| format!("writing {value} to {}", path.display()))
}

/// One run's or one release's cgroup, whatever is left in it ended and the
/// cgroup removed when it is dropped.
#[derive(Debug)]
pub struct Cgroup {
    path: PathBuf,
    memory: Option<u64>,
}

impl Cgroup {
    /// The cgroup `name` under `held`'s base, holding its memory: a memory
    /// kill in it ends every process of it together. One left by an earlier
    /// process of the same id is ended and made afresh, so no kill of its
    /// is read as this one's.
    pub fn make(held: &Held, name: &str) -> Result<Cgroup> {
        let made = Cgroup {
            path: held.base.join(name),
            memory: held.memory,
        };
        if made.path.exists() {
            made.end_and_remove()?;
        }
        std::fs::create_dir(&made.path)
            .with_context(|| format!("making the cgroup {}", made.path.display()))?;
        set(&made.path, "memory.oom.group", "1")?;
        if let Some(m) = made.memory {
            set(&made.path, "memory.max", &m.to_string())?;
            // Swap is memory too: a run held to its memory swaps none of
            // it, where the kernel counts swap.
            if made.path.join("memory.swap.max").exists() {
                set(&made.path, "memory.swap.max", "0")?;
            }
        }
        Ok(made)
    }

    /// Where it is.
    pub fn path(&self) -> &Path {
        &self.path
    }

    /// The hook that moves `command`'s process into this cgroup between its
    /// fork and its exec; its start fails where it cannot join.
    pub fn join(&self, command: &mut std::process::Command) -> Result<()> {
        use std::os::unix::process::CommandExt as _;
        let procs = CString::new(self.path.join("cgroup.procs").as_os_str().as_bytes())
            .with_context(|| format!("the cgroup {}", self.path.display()))?;
        // SAFETY: the hook calls only open, write and close, each safe
        // between a fork and an exec, and allocates nothing.
        unsafe {
            command.pre_exec(move || join_self(&procs));
        }
        Ok(())
    }

    /// How the kernel's memory killer ended any of it, from its
    /// `memory.events`: none where it ended nothing.
    pub fn killed(&self) -> Result<Option<MemoryKill>> {
        let path = self.path.join("memory.events");
        let events = std::fs::read_to_string(&path)
            .with_context(|| format!("reading {}", path.display()))?;
        Ok(kill_of(&events, self.memory))
    }

    /// Ends every process left in it and removes it.
    fn end_and_remove(&self) -> Result<()> {
        // `cgroup.kill`, where the kernel has it, kills every process in
        // it at once; else each is killed by its pid.
        let all = std::fs::OpenOptions::new()
            .write(true)
            .open(self.path.join("cgroup.kill"))
            .and_then(|mut f| f.write_all(b"1"));
        if all.is_err() {
            for pid in pids(&self.path) {
                // SAFETY: a signal sent to a pid the cgroup names.
                unsafe {
                    libc::kill(pid, libc::SIGKILL);
                }
            }
        }
        let until = Instant::now() + EMPTIED;
        while populated(&self.path) && Instant::now() < until {
            std::thread::sleep(Duration::from_millis(10));
        }
        std::fs::remove_dir(&self.path)
            .with_context(|| format!("removing the cgroup {}", self.path.display()))
    }
}

impl Drop for Cgroup {
    fn drop(&mut self) {
        if let Err(e) = self.end_and_remove() {
            tracing::warn!("{e:#}");
        }
    }
}

/// Moves the calling process into the cgroup whose `cgroup.procs` is
/// `procs`: `0` there names the writer.
fn join_self(procs: &CStr) -> std::io::Result<()> {
    // SAFETY: `procs` is NUL-terminated and outlives the call.
    let fd = unsafe { libc::open(procs.as_ptr(), libc::O_WRONLY | libc::O_CLOEXEC) };
    if fd < 0 {
        return Err(std::io::Error::last_os_error());
    }
    // SAFETY: one byte of a static buffer, written to the descriptor just
    // opened.
    let n = unsafe { libc::write(fd, b"0".as_ptr().cast(), 1) };
    let failed = (n != 1).then(std::io::Error::last_os_error);
    // SAFETY: the descriptor opened above, closed once.
    unsafe {
        libc::close(fd);
    }
    failed.map_or(Ok(()), Err)
}

/// The kill that a cgroup's `memory.events` says, holding `memory`: at its
/// limit where the cgroup reached it (`oom`), else the host's.
fn kill_of(events: &str, memory: Option<u64>) -> Option<MemoryKill> {
    let count = |key: &str| {
        events
            .lines()
            .find_map(|l| {
                l.strip_prefix(key)?
                    .strip_prefix(' ')?
                    .trim()
                    .parse::<u64>()
                    .ok()
            })
            .unwrap_or(0)
    };
    if count("oom_kill") == 0 && count("oom_group_kill") == 0 {
        return None;
    }
    Some(MemoryKill {
        limit: memory.filter(|_| count("oom") > 0),
    })
}

/// The processes `cgroup.procs` names in `dir`.
fn pids(dir: &Path) -> Vec<libc::pid_t> {
    std::fs::read_to_string(dir.join("cgroup.procs"))
        .unwrap_or_default()
        .lines()
        .filter_map(|l| l.trim().parse().ok())
        .collect()
}

/// Whether a process is left in `dir` or under it, by its `cgroup.events`.
fn populated(dir: &Path) -> bool {
    std::fs::read_to_string(dir.join("cgroup.events"))
        .unwrap_or_default()
        .lines()
        .any(|l| l.trim() == "populated 1")
}

/// A cgroup under this process's unit's cgroup for one release command,
/// holding `memory`, named `release-<pid>-<n>`, `n` this process's next;
/// none where this process readied none.
pub fn for_release(memory: Option<u64>) -> Result<Option<Cgroup>> {
    use std::sync::atomic::{AtomicU64, Ordering};
    static NEXT: AtomicU64 = AtomicU64::new(0);
    let Some(held) = Held::here(memory) else {
        return Ok(None);
    };
    let n = NEXT.fetch_add(1, Ordering::Relaxed);
    Cgroup::make(&held, &format!("release-{}-{n}", std::process::id())).map(Some)
}

#[cfg(test)]
mod tests {
    use super::*;

    /// The unified hierarchy's line of `/proc/<pid>/cgroup`, beside a
    /// hybrid host's version 1 lines.
    #[test]
    fn the_unified_line_names_the_cgroup() {
        let text = "12:memory:/x\n0::/user.slice/user-1000.slice/user@1000.service/app.slice/sluice.service/host\n";
        assert_eq!(
            unified(text),
            Some("/user.slice/user-1000.slice/user@1000.service/app.slice/sluice.service/host")
        );
        assert_eq!(unified("12:memory:/x\n"), None);
    }

    /// The unit's cgroup is the host process's parent where the host
    /// process is in a service's `host` subgroup, as `DelegateSubgroup`
    /// puts it, though no manager marked the service's cgroup, as a user's
    /// manager marks none; or in a marked cgroup's; and its own where its
    /// own is marked. Nothing elsewhere: the service's cgroup itself or
    /// another subgroup of it, unmarked, or a `host` folder of a scope.
    #[test]
    fn the_delegated_cgroup_is_the_marked_one_or_the_parent_of_host() {
        let unit = Path::new("/sys/fs/cgroup/u/app.slice/sluice.service");
        let none = |_: &Path| false;
        assert_eq!(
            delegated_base(&unit.join(HOST), none).as_deref(),
            Some(unit)
        );
        assert_eq!(delegated_base(unit, none), None);
        assert_eq!(delegated_base(&unit.join("other"), none), None);
        let scope = Path::new("/sys/fs/cgroup/u/app.slice/term.scope");
        assert_eq!(delegated_base(&scope.join(HOST), none), None);

        let marked = |d: &Path| d == scope;
        assert_eq!(
            delegated_base(&scope.join(HOST), marked).as_deref(),
            Some(scope)
        );
        assert_eq!(delegated_base(scope, marked).as_deref(), Some(scope));
    }

    /// A kill at the run's own limit names the limit; one the host's memory
    /// running out made names none; and none where nothing was killed,
    /// though the run reached its limit and the kernel reclaimed.
    #[test]
    fn memory_events_say_how_the_run_was_killed() {
        let at_limit = "low 0\nhigh 0\nmax 12\noom 1\noom_kill 3\noom_group_kill 1\n";
        assert_eq!(
            kill_of(at_limit, Some(64 << 20)),
            Some(MemoryKill {
                limit: Some(64 << 20)
            })
        );
        let host = "low 0\nhigh 0\nmax 0\noom 0\noom_kill 2\noom_group_kill 0\n";
        assert_eq!(
            kill_of(host, Some(64 << 20)),
            Some(MemoryKill { limit: None })
        );
        assert_eq!(kill_of(host, None), Some(MemoryKill { limit: None }));
        let reclaimed = "low 0\nhigh 0\nmax 40\noom 0\noom_kill 0\noom_group_kill 0\n";
        assert_eq!(kill_of(reclaimed, Some(64 << 20)), None);
    }

    /// A unit's cgroup readied: the process moved into `host/` where it
    /// was in the unit's own, and the memory controller turned on for the
    /// subgroups; refused where the unit has no memory controller.
    #[test]
    fn a_units_cgroup_is_readied() {
        let dir = tempfile::tempdir().unwrap();
        let unit = dir.path().join("sluice.service");
        std::fs::create_dir(&unit).unwrap();
        std::fs::write(unit.join("cgroup.controllers"), "cpu memory pids\n").unwrap();
        ready(&unit, &unit, 4242).unwrap();
        assert_eq!(
            std::fs::read_to_string(unit.join(HOST).join("cgroup.procs")).unwrap(),
            "4242"
        );
        assert_eq!(
            std::fs::read_to_string(unit.join("cgroup.subtree_control")).unwrap(),
            "+memory"
        );

        let other = dir.path().join("other.service");
        std::fs::create_dir_all(other.join(HOST)).unwrap();
        std::fs::write(other.join("cgroup.controllers"), "cpu memory\n").unwrap();
        ready(&other, &other.join(HOST), 4242).unwrap();
        assert!(!other.join(HOST).join("cgroup.procs").exists(), "no move");

        let bare = dir.path().join("bare.service");
        std::fs::create_dir(&bare).unwrap();
        std::fs::write(bare.join("cgroup.controllers"), "cpu pids\n").unwrap();
        let e = format!("{:#}", ready(&bare, &bare, 1).unwrap_err());
        assert!(e.contains("no memory controller"), "{e}");
    }

    /// A run's cgroup holds the stated memory as `memory.max` and ends its
    /// processes together; one with no memory stated sets no limit. Its
    /// swap is held on Linux alone, in the end-to-end set.
    #[test]
    fn a_runs_cgroup_holds_its_memory() {
        let dir = tempfile::tempdir().unwrap();
        let held = Held {
            base: dir.path().to_path_buf(),
            memory: Some(64 << 20),
        };
        let c = Cgroup::make(&held, "run-1").unwrap();
        assert_eq!(
            std::fs::read_to_string(c.path().join("memory.max")).unwrap(),
            "67108864"
        );
        // Where the kernel counts no swap it has no `memory.swap.max`, and
        // none is made.
        assert!(!c.path().join("memory.swap.max").exists());
        assert_eq!(
            std::fs::read_to_string(c.path().join("memory.oom.group")).unwrap(),
            "1"
        );
        let unlimited = Cgroup::make(
            &Held {
                memory: None,
                ..held
            },
            "run-2",
        )
        .unwrap();
        assert!(!unlimited.path().join("memory.max").exists());
    }
}
