//! What a run's checks measured: each check's CPU time and peak memory,
//! read from the run's own processes about once a second while it runs
//! (design 6 of `a-hosts-room-is-counted-in-cores-and-memory-against-declared-costs`).
//!
//! A reading lists every process descended from the run's leader, the
//! leader among them: its parent, its resident memory, its CPU time with
//! that of the children it has waited for, and, where the run's runner
//! names each process's check in its environment (moon's `MOON_TARGET`),
//! what a read of that environment gives. Every process counts toward the
//! run as a whole, which is the command runner's one check, with no read of
//! an environment. Under a runner that names checks, a process counts
//! toward the check of its nearest ancestor, itself included, whose
//! environment names one, so the runner's own processes count toward none.
//! A check's CPU time is the largest sum of its processes' times at a
//! reading, and its peak memory the largest sum of their resident memory.
//!
//! A process that has ended, or ends while it is read, decides nothing. A
//! host may hide its processes' environments, as macOS does: a read of a
//! live process's environment that comes back empty or refused says so,
//! whatever the host's system, and from that reading on no check of the
//! run is measured. The run keeps its own figures, and each check the
//! reason it has none ([`HIDDEN`]): never a zero, never a share of the
//! run's.
//!
//! Sampling misses at most the last second of a check's CPU time and a
//! spike of memory shorter than a second; the figures are shown and never
//! read to decide anything
//! (`a-runners-own-figures-are-shown-and-never-read@15463dbdf7a0`).

use std::collections::{BTreeMap, HashMap};

use serde::{Deserialize, Serialize};

/// How often the supervisor reads its run's processes.
pub(crate) const READING: std::time::Duration = std::time::Duration::from_secs(1);

/// Why a run's checks have no figures of their own, on a host that showed
/// sluice no environment of a process of the run.
pub const HIDDEN: &str = "this host hides other processes' environments";

/// A check's figures: its CPU time, in milliseconds, and its peak memory,
/// the most resident memory its processes held at once, in bytes.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct Figures {
    pub cpu_ms: u64,
    pub peak_memory: u64,
}

impl Figures {
    /// The larger of each of these and `other`.
    fn most(self, other: Figures) -> Figures {
        Figures {
            cpu_ms: self.cpu_ms.max(other.cpu_ms),
            peak_memory: self.peak_memory.max(other.peak_memory),
        }
    }

    /// These and `other` summed.
    fn plus(self, other: Figures) -> Figures {
        Figures {
            cpu_ms: self.cpu_ms.saturating_add(other.cpu_ms),
            peak_memory: self.peak_memory.saturating_add(other.peak_memory),
        }
    }
}

/// What a run's processes measured, as `result.json` keeps it.
#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct Measured {
    /// The run's, every process of it counted; none where no reading was
    /// taken.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub figures: Option<Figures>,
    /// Each check's, by the name its runner gave it in its processes'
    /// environment.
    #[serde(default, skip_serializing_if = "BTreeMap::is_empty")]
    pub checks: BTreeMap<String, Figures>,
    /// Why no check of the run has figures of its own, where none has.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub unmeasured: Option<String>,
}

/// What a reading found of one process's environment.
#[derive(Clone, Debug, PartialEq, Eq)]
pub(crate) enum Read {
    /// It names this check.
    Check(String),
    /// It was read, and names no check.
    NoCheck,
    /// It came back empty, or its read was refused: the host hides it.
    Hidden,
    /// It was not read: the run is one check.
    Unread,
    /// The process ended before it was read, or while it was.
    Ended,
}

/// One process of a run, as a reading saw it.
#[derive(Clone, Debug, PartialEq, Eq)]
pub(crate) struct Seen {
    pub pid: u32,
    pub parent: Option<u32>,
    /// What its environment gave.
    pub read: Read,
    /// Its resident memory, in bytes.
    pub resident: u64,
    /// Its CPU time with that of the children it waited for, in
    /// milliseconds.
    pub cpu_ms: u64,
}

/// What the readings of a run found so far.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub(crate) struct Measures {
    /// Whether the run's runner names each process's check, so that its
    /// checks are told apart.
    by_check: bool,
    /// Every process of the run counted.
    run: Option<Figures>,
    /// Each check, by its name, its processes counted.
    checks: BTreeMap<String, Figures>,
    /// A reading found a live process's environment hidden.
    hidden: bool,
}

impl Measures {
    /// The measures of a run whose processes are told apart by check where
    /// `by_check`, else of a run of one check.
    pub(crate) fn new(by_check: bool) -> Measures {
        Measures {
            by_check,
            ..Measures::default()
        }
    }

    /// One reading: `seen`, the run's processes at once.
    pub(crate) fn read(&mut self, seen: &[Seen]) {
        // A process that ended is no longer the run's: it decides nothing.
        let live: Vec<&Seen> = seen.iter().filter(|s| s.read != Read::Ended).collect();
        let by_pid: HashMap<u32, &Seen> = live.iter().map(|s| (s.pid, *s)).collect();
        let mut run = Figures::default();
        let mut checks: BTreeMap<String, Figures> = BTreeMap::new();
        for process in &live {
            let own = Figures {
                cpu_ms: process.cpu_ms,
                peak_memory: process.resident,
            };
            run = run.plus(own);
            if !self.by_check {
                continue;
            }
            if process.read == Read::Hidden {
                self.hidden = true;
            }
            if let Some(check) = nearest_check(process, &by_pid) {
                let sum = checks.entry(check.to_string()).or_default();
                *sum = sum.plus(own);
            }
        }
        if live.is_empty() {
            return;
        }
        self.run = Some(self.run.unwrap_or_default().most(run));
        for (check, figures) in checks {
            let most = self.checks.entry(check).or_default();
            *most = most.most(figures);
        }
    }

    /// What the readings measured: the run's figures, and each check's or,
    /// where the host hid an environment, the reason no check has any.
    pub(crate) fn measured(self) -> Measured {
        match self.hidden {
            true => Measured {
                figures: self.run,
                checks: BTreeMap::new(),
                unmeasured: Some(HIDDEN.to_string()),
            },
            false => Measured {
                figures: self.run,
                checks: self.checks,
                unmeasured: None,
            },
        }
    }
}

/// The check of `process`'s nearest ancestor, itself included, among the
/// processes of `by_pid`, whose environment names one.
fn nearest_check<'a>(process: &'a Seen, by_pid: &HashMap<u32, &'a Seen>) -> Option<&'a str> {
    let mut at = Some(process);
    // Each step goes up one parent; a loop in what was read ends the walk.
    for _ in 0..=by_pid.len() {
        let here = at?;
        if let Read::Check(check) = &here.read {
            return Some(check);
        }
        at = here.parent.and_then(|p| by_pid.get(&p).copied());
    }
    None
}

/// The processes descended from `leader`, the leader among them, as the
/// system reports them now, each with what a read of its environment gives
/// of the check `variable` names there; where `variable` is none, no
/// environment is read. A process is judged by its read alone: an
/// environment that comes back empty, of a process still there once it is
/// read, is hidden, and one whose process is gone, or is a zombie, ended.
pub(crate) fn sample(leader: u32, variable: Option<&str>) -> Vec<Seen> {
    use sysinfo::{ProcessRefreshKind, ProcessStatus, ProcessesToUpdate, System, UpdateKind};
    let mut system = System::new();
    let kind = ProcessRefreshKind::nothing().with_memory();
    let kind = match variable {
        Some(_) => kind.with_environ(UpdateKind::Always),
        None => kind,
    };
    system.refresh_processes_specifics(ProcessesToUpdate::All, true, kind);
    let parents: HashMap<u32, u32> = system
        .processes()
        .iter()
        .filter_map(|(pid, p)| Some((pid.as_u32(), p.parent()?.as_u32())))
        .collect();
    let descends = |pid: u32| {
        let mut at = pid;
        for _ in 0..=parents.len() {
            if at == leader {
                return true;
            }
            match parents.get(&at) {
                Some(&parent) if parent != at => at = parent,
                _ => return false,
            }
        }
        false
    };
    system
        .processes()
        .iter()
        .filter(|(pid, _)| descends(pid.as_u32()))
        .map(|(pid, p)| {
            let pid = pid.as_u32();
            let read = match variable {
                None => Read::Unread,
                Some(_) if p.status() == ProcessStatus::Zombie => Read::Ended,
                Some(variable) => judge(p.environ(), variable, || alive(pid)),
            };
            Seen {
                pid,
                parent: p.parent().map(|q| q.as_u32()),
                read,
                resident: p.memory(),
                cpu_ms: cpu_ms(pid).unwrap_or(0),
            }
        })
        .collect()
}

/// What `environ`, a process's environment as read, gives of the check
/// `variable` names there; an empty read is the host hiding it while
/// `alive` says the process is still there, and its end otherwise.
fn judge(environ: &[std::ffi::OsString], variable: &str, alive: impl FnOnce() -> bool) -> Read {
    if environ.is_empty() {
        return match alive() {
            true => Read::Hidden,
            false => Read::Ended,
        };
    }
    environ
        .iter()
        .find_map(|e| {
            e.to_str()?
                .strip_prefix(variable)?
                .strip_prefix('=')
                .filter(|c| !c.is_empty())
                .map(|c| Read::Check(c.to_string()))
        })
        .unwrap_or(Read::NoCheck)
}

/// Whether the process `pid` is still there: a signal of none sent to it
/// finds it, or finds it is not this user's.
fn alive(pid: u32) -> bool {
    let Ok(pid) = i32::try_from(pid) else {
        return false;
    };
    // SAFETY: a signal of 0 is sent to nothing; it only checks the process.
    if unsafe { libc::kill(pid, 0) } == 0 {
        return true;
    }
    std::io::Error::last_os_error().raw_os_error() == Some(libc::EPERM)
}

/// The CPU time of `pid`, user and system, with that of the children it
/// has waited for, in milliseconds: from `/proc/<pid>/stat`'s `utime`,
/// `stime`, `cutime` and `cstime`.
#[cfg(target_os = "linux")]
fn cpu_ms(pid: u32) -> Option<u64> {
    let stat = std::fs::read_to_string(format!("/proc/{pid}/stat")).ok()?;
    // The command's name, in parentheses, may hold spaces: the fields
    // after it are counted from the last `)`.
    let fields: Vec<&str> = stat[stat.rfind(')')? + 1..].split_whitespace().collect();
    // utime is the 14th field of the line, the 12th after the name.
    let ticks: u64 = fields
        .get(11..15)?
        .iter()
        .map(|f| f.parse::<u64>().ok())
        .sum::<Option<u64>>()?;
    // SAFETY: sysconf reads a value and touches no memory of ours.
    let per_second = unsafe { libc::sysconf(libc::_SC_CLK_TCK) };
    let per_second = u64::try_from(per_second).ok().filter(|n| *n > 0)?;
    Some(ticks.saturating_mul(1000) / per_second)
}

/// The CPU time of `pid`, user and system, with that of the children it
/// has waited for, in milliseconds: from `proc_pid_rusage`, whose times
/// are in the units of the host's time base.
#[cfg(target_os = "macos")]
// libc's `mach_timebase_info`, read as sysinfo reads it: no crate in the
// tree gives the time base otherwise.
#[allow(deprecated)]
fn cpu_ms(pid: u32) -> Option<u64> {
    let mut info = std::mem::MaybeUninit::<libc::rusage_info_v2>::zeroed();
    // SAFETY: `info` is as large as the flavour asked for, which the call
    // fills.
    let read = unsafe {
        libc::proc_pid_rusage(
            i32::try_from(pid).ok()?,
            libc::RUSAGE_INFO_V2,
            info.as_mut_ptr().cast(),
        )
    };
    if read != 0 {
        return None;
    }
    // SAFETY: the call succeeded, so it filled `info`.
    let info = unsafe { info.assume_init() };
    let mut base = libc::mach_timebase_info { numer: 0, denom: 0 };
    // SAFETY: the call fills the struct it is given.
    if unsafe { libc::mach_timebase_info(&mut base) } != 0 || base.denom == 0 {
        return None;
    }
    let ticks = info
        .ri_user_time
        .saturating_add(info.ri_system_time)
        .saturating_add(info.ri_child_user_time)
        .saturating_add(info.ri_child_system_time);
    let nanos = u128::from(ticks) * u128::from(base.numer) / u128::from(base.denom);
    u64::try_from(nanos / 1_000_000).ok()
}

/// A host whose CPU times sluice cannot read.
#[cfg(not(any(target_os = "linux", target_os = "macos")))]
fn cpu_ms(_pid: u32) -> Option<u64> {
    None
}

#[cfg(test)]
mod tests {
    use super::*;

    /// A child started with `MOON_TARGET` reads as naming its check where
    /// the host shows sluice its processes' environments, and as hidden
    /// where it does not; a child started with none reads as naming no
    /// check on the one host and hidden on the other. Neither is judged by
    /// the host's system, only by what the read gives.
    #[test]
    fn a_childs_environment_is_judged_by_its_read() {
        let start = |target: Option<&str>| {
            let mut command = std::process::Command::new("/bin/sleep");
            command.arg("30").env_clear().env("PATH", "/usr/bin:/bin");
            if let Some(target) = target {
                command.env("MOON_TARGET", target);
            }
            command.spawn().unwrap()
        };
        let read = |child: &std::process::Child| {
            let seen = sample(child.id(), Some("MOON_TARGET"));
            let [one] = seen.as_slice() else {
                panic!("{seen:?}")
            };
            assert_eq!(one.pid, child.id());
            one.read.clone()
        };
        let mut named = start(Some("a:build"));
        let mut unnamed = start(None);
        let reads = (read(&named), read(&unnamed));
        for child in [&mut named, &mut unnamed] {
            let _ = child.kill();
            let _ = child.wait();
        }
        assert!(
            matches!(
                &reads,
                (Read::Check(c), Read::NoCheck) if c == "a:build"
            ) || reads == (Read::Hidden, Read::Hidden),
            "{reads:?}"
        );
        // A read that comes back empty is the host hiding it while the
        // process is there, and its end once it is gone.
        assert_eq!(judge(&[], "MOON_TARGET", || true), Read::Hidden);
        assert_eq!(judge(&[], "MOON_TARGET", || false), Read::Ended);
        // Once it has ended and been waited for, it is not there.
        assert!(!alive(named.id()));
    }
}
