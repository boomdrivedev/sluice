//! What a run's checks measured: each check's CPU time and peak memory,
//! read from the run's own processes about once a second while it runs
//! (design 6 of `a-hosts-room-is-counted-in-cores-and-memory-against-declared-costs`).
//!
//! A reading lists every process descended from the run's leader, the
//! leader among them: its parent, the `MOON_TARGET` its environment names,
//! its resident memory, and its CPU time with that of the children it has
//! waited for. A process counts toward the check of its nearest ancestor,
//! itself included, whose environment names `MOON_TARGET`, so moon's own
//! processes count toward none; every process counts toward the run as a
//! whole, the one check of the command runner. A check's CPU time is the
//! largest sum of its processes' times at a reading, and its peak memory
//! the largest sum of their resident memory. Sampling misses at most the
//! last second of a check's CPU time and a spike of memory shorter than a
//! second; the figures are shown and never read to decide anything
//! (`a-runners-own-figures-are-shown-and-never-read@15463dbdf7a0`).

use std::collections::{BTreeMap, HashMap};

use serde::{Deserialize, Serialize};

/// How often the supervisor reads its run's processes.
pub(crate) const READING: std::time::Duration = std::time::Duration::from_secs(1);

/// The variable moon names a task's target in, in the environment of the
/// processes it runs for that task.
const TARGET: &str = "MOON_TARGET";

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

/// One process of a run, as a reading saw it.
#[derive(Clone, Debug, PartialEq, Eq)]
pub(crate) struct Seen {
    pub pid: u32,
    pub parent: Option<u32>,
    /// The `MOON_TARGET` its environment names, where it names one.
    pub target: Option<String>,
    /// Its resident memory, in bytes.
    pub resident: u64,
    /// Its CPU time with that of the children it waited for, in
    /// milliseconds.
    pub cpu_ms: u64,
}

/// What the readings of a run found so far.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub(crate) struct Measures {
    /// Every process of the run counted.
    pub run: Option<Figures>,
    /// Each check, by its target, its processes counted.
    pub checks: BTreeMap<String, Figures>,
}

impl Measures {
    /// One reading: `seen`, the run's processes at once.
    pub(crate) fn read(&mut self, seen: &[Seen]) {
        let by_pid: HashMap<u32, &Seen> = seen.iter().map(|s| (s.pid, s)).collect();
        let mut run = Figures::default();
        let mut checks: BTreeMap<String, Figures> = BTreeMap::new();
        for process in seen {
            let own = Figures {
                cpu_ms: process.cpu_ms,
                peak_memory: process.resident,
            };
            run = run.plus(own);
            if let Some(target) = nearest_target(process, &by_pid) {
                let sum = checks.entry(target.to_string()).or_default();
                *sum = sum.plus(own);
            }
        }
        self.run = Some(self.run.unwrap_or_default().most(run));
        for (target, figures) in checks {
            let most = self.checks.entry(target).or_default();
            *most = most.most(figures);
        }
    }
}

/// The target of `process`'s nearest ancestor, itself included, among
/// the processes of `by_pid`, whose environment names one.
fn nearest_target<'a>(process: &'a Seen, by_pid: &HashMap<u32, &'a Seen>) -> Option<&'a str> {
    let mut at = Some(process);
    // Each step goes up one parent; a loop in what was read ends the walk.
    for _ in 0..=by_pid.len() {
        let here = at?;
        if let Some(target) = here.target.as_deref() {
            return Some(target);
        }
        at = here.parent.and_then(|p| by_pid.get(&p).copied());
    }
    None
}

/// The processes descended from `leader`, the leader among them, as the
/// system reports them now. A process that ends while it is read is left
/// out.
pub(crate) fn sample(leader: u32) -> Vec<Seen> {
    use sysinfo::{ProcessRefreshKind, ProcessesToUpdate, System, UpdateKind};
    let mut system = System::new();
    system.refresh_processes_specifics(
        ProcessesToUpdate::All,
        true,
        ProcessRefreshKind::nothing()
            .with_memory()
            .with_environ(UpdateKind::Always),
    );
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
            let target = p.environ().iter().find_map(|e| {
                e.to_str()?
                    .strip_prefix(TARGET)?
                    .strip_prefix('=')
                    .filter(|t| !t.is_empty())
                    .map(str::to_string)
            });
            Seen {
                pid: pid.as_u32(),
                parent: p.parent().map(|q| q.as_u32()),
                target,
                resident: p.memory(),
                cpu_ms: cpu_ms(pid.as_u32()).unwrap_or(0),
            }
        })
        .collect()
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
