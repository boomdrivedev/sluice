//! The process group of a run, or of its watch, as its supervisor writes it
//! down and a later process ends it.
//!
//! The system gives a process's number out again, on a busy host within
//! hours, so the number alone names whatever has it now. The file therefore
//! says beside it what tells the group's processes from later ones: the boot
//! of the machine, and when each process started. A group is ended by its
//! file only where one of those processes still runs in it.
//!
//! ```text
//! <group> <start of its first process> <boot of the machine>
//! <pid> <start>      a line for each other process of the group
//! ```
//!
//! What could not be read is `-`. The other processes are what still names
//! the group once its first process has ended and they live on: the
//! supervisor reads them once a second while the first runs. A file of an
//! earlier sluice holds the number alone, and names no process.

use std::collections::{BTreeMap, BTreeSet};
use std::path::{Path, PathBuf};

use anyhow::{Context, Result};

use super::{write_atomic, Processes};

/// What stands for a fact that could not be read.
const UNREAD: &str = "-";

/// A process, told from a later one of the same pid by when it started, in
/// seconds since the epoch.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Process {
    pub pid: i32,
    pub start: u64,
}

/// A process group, as it stood when it was read.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Group {
    /// Its number, the pid of its first process.
    pub id: i32,
    /// When its first process started.
    pub start: Option<u64>,
    /// The boot of the machine it ran in.
    pub boot: Option<String>,
    /// Its other processes.
    pub others: Vec<Process>,
}

impl Group {
    /// The group `id` as the system has it now. Its first process must be
    /// a child of the caller that the caller has not waited for, so the
    /// number is not given out again meanwhile.
    pub(crate) fn standing(id: i32) -> Group {
        let others = pids(id)
            .into_iter()
            .filter(|pid| *pid != id)
            .filter_map(|pid| {
                let start = crate::protect::started(pid)?;
                Some(Process { pid, start })
            })
            .collect();
        Group {
            id,
            start: crate::protect::started(id),
            boot: crate::host_process::drain::boot(),
            others,
        }
    }

    /// Its file's text.
    fn text(&self) -> String {
        let start = self.start.map(|s| s.to_string());
        let mut text = format!(
            "{} {} {}\n",
            self.id,
            start.as_deref().unwrap_or(UNREAD),
            self.boot.as_deref().unwrap_or(UNREAD),
        );
        for p in &self.others {
            text.push_str(&format!("{} {}\n", p.pid, p.start));
        }
        text
    }

    /// The group that `text` names; none where it names no number.
    fn parse(text: &str) -> Option<Group> {
        let mut lines = text.lines();
        let mut words = lines.next()?.split_whitespace();
        let id = words.next()?.parse().ok().filter(|id| *id > 1)?;
        let start = words.next().and_then(|w| w.parse().ok());
        let boot = words.next().filter(|w| *w != UNREAD).map(str::to_string);
        let others = lines
            .filter_map(|line| {
                let (pid, start) = line.split_once(' ')?;
                Some(Process {
                    pid: pid.parse().ok()?,
                    start: start.trim().parse().ok()?,
                })
            })
            .collect();
        Some(Group {
            id,
            start,
            boot,
            others,
        })
    }

    /// The group that the file at `path` names; none where there is no file.
    pub(crate) fn read(path: &Path) -> Result<Option<Group>> {
        match std::fs::read_to_string(path) {
            Ok(text) => Group::parse(&text)
                .map(Some)
                .with_context(|| format!("{} holds no process group", path.display())),
            Err(e) if e.kind() == std::io::ErrorKind::NotFound => Ok(None),
            Err(e) => Err(e).with_context(|| format!("reading {}", path.display())),
        }
    }

    /// Whether the group that has the number now is the one written down:
    /// the machine has not started again since, and a process that was
    /// written down still runs, in this group. While one does, the system
    /// gives the number to no other group.
    pub(crate) fn still_stands(&self, processes: &dyn Processes) -> bool {
        let first = self.start.map(|start| Process {
            pid: self.id,
            start,
        });
        self.boot.is_some()
            && self.boot == processes.boot()
            && first.iter().chain(&self.others).any(|p| {
                processes.started(p.pid) == Some(p.start)
                    && processes.group_of(p.pid) == Some(self.id)
            })
    }
}

impl Group {
    /// Whether `now`, a group of the same number, is this one: a process
    /// that was written down is in it.
    fn shares(&self, now: &Group) -> bool {
        self.boot == now.boot
            && (self.start.is_some() && self.start == now.start
                || self.others.iter().any(|p| now.others.contains(p)))
    }
}

/// The file that names a group, kept as the group changes.
pub(crate) struct Written {
    path: PathBuf,
    group: Group,
}

impl Written {
    /// `group` written to the file at `path`.
    pub(crate) fn new(path: PathBuf, group: Group) -> Result<Written> {
        write_atomic(&path, group.text().as_bytes())?;
        Ok(Written { path, group })
    }

    /// The group's number.
    pub(crate) fn id(&self) -> i32 {
        self.group.id
    }

    /// Whether `now`, a group of the same number, is the one written down.
    pub(crate) fn shares(&self, now: &Group) -> bool {
        self.group.shares(now)
    }

    /// Its group has ended: the file goes, so no later process reads a
    /// number that the system may have given out again.
    pub(crate) fn over(self) {
        let _ = std::fs::remove_file(&self.path);
    }

    /// Write the group as it stands `now`, where it changed. A fact that
    /// no longer reads, as of a first process that has just ended, stays as
    /// it was written. A file that cannot be written keeps what it said, and
    /// never fails the run.
    pub(crate) fn note(&mut self, now: Group) {
        let mut next = now;
        next.start = next.start.or(self.group.start);
        next.boot = next.boot.or_else(|| self.group.boot.clone());
        if next.others.is_empty() {
            next.others.clone_from(&self.group.others);
        }
        if next != self.group && write_atomic(&self.path, next.text().as_bytes()).is_ok() {
            self.group = next;
        }
    }
}

/// The group of the process `pid`, where it runs.
pub(crate) fn group_of(pid: i32) -> Option<i32> {
    nix::unistd::getpgid(Some(nix::unistd::Pid::from_raw(pid)))
        .ok()
        .map(nix::unistd::Pid::as_raw)
}

/// Whether any process has the group `id`, one that may not be signalled
/// among them.
pub(crate) fn is_there(id: i32) -> bool {
    nix::sys::signal::killpg(nix::unistd::Pid::from_raw(id), None) != Err(nix::errno::Errno::ESRCH)
}

/// The groups of the processes descended from `leader`, the leader's own
/// among them, but for sluice's host process in a group of its own and what
/// descends from it ([`is_host`]): a git write of `leader`'s may have started
/// it, and it runs the checks of every repository. This look is taken ten
/// times a second, so the arguments are read only of a process that leads its
/// group, and only where `hosts` does not remember them; a host process in
/// another's group is left at the release.
pub(crate) fn under(leader: i32, hosts: &mut Hosts) -> BTreeSet<i32> {
    let of = BTreeSet::from([leader]);
    hosts.next_look();
    let found = descended(&of, |pid| {
        group_of(pid) == Some(pid)
            && hosts.is_host(pid, crate::protect::running(pid), || is_host(pid))
    });
    found.into_iter().chain(of).filter_map(group_of).collect()
}

/// Which of the processes that a supervisor's looks found are a host process
/// of sluice's, remembered from one look to the next, so that each one's
/// arguments are read twice at most. A release reads them afresh
/// ([`super::left`]), so one that is taken here for another's costs a file and
/// is never ended.
#[derive(Debug, Default)]
pub(crate) struct Hosts {
    /// What this look and the one before it read, by the process's number.
    now: BTreeMap<i32, Told>,
    before: BTreeMap<i32, Told>,
}

/// What the arguments of a process said.
#[derive(Clone, Debug)]
struct Told {
    /// When it started and its program: another process, or another program of
    /// the same one, is read anew.
    process: (u64, String),
    host: bool,
    /// How many looks read them. A process has its parent's arguments until it
    /// takes on its own program, so that it is no host stands once two did.
    reads: u8,
}

impl Hosts {
    /// A look begins: what the last one did not ask of is forgotten.
    fn next_look(&mut self) {
        self.before = std::mem::take(&mut self.now);
    }

    /// Whether the process `pid`, which started and runs as `process` says, is
    /// a host process, as `read` tells where it is not remembered. One that
    /// has ended is none.
    fn is_host(
        &mut self,
        pid: i32,
        process: Option<(u64, String)>,
        read: impl FnOnce() -> bool,
    ) -> bool {
        let Some(process) = process else {
            return false;
        };
        let known = self.before.remove(&pid).filter(|t| t.process == process);
        let told = match known {
            Some(told) if told.host || told.reads >= 2 => told,
            known => Told {
                process,
                host: read(),
                reads: known.map_or(0, |t| t.reads) + 1,
            },
        };
        let host = told.host;
        self.now.insert(pid, told);
        host
    }
}

/// The processes that descend from those of `of`, none of `of` among them,
/// but for each that `spares` and what descends from it. The process table is
/// read once on Linux, and on macOS each process's children.
pub(crate) fn descended(of: &BTreeSet<i32>, mut spares: impl FnMut(i32) -> bool) -> BTreeSet<i32> {
    let children = children();
    let mut look: Vec<i32> = of.iter().copied().collect();
    let mut found = BTreeSet::new();
    while let Some(pid) = look.pop() {
        for child in children(pid) {
            if !of.contains(&child) && !found.contains(&child) && !spares(child) {
                found.insert(child);
                look.push(child);
            }
        }
    }
    found
}

/// The number of each process that runs.
#[cfg(target_os = "macos")]
pub(crate) fn every_pid() -> BTreeSet<i32> {
    // SAFETY: the call writes at most `bytes` bytes to `found`, which holds
    // that many.
    listed(|found, bytes| unsafe { libc::proc_listallpids(found, bytes) })
        .into_iter()
        .collect()
}

/// The number of each process that runs.
#[cfg(not(target_os = "macos"))]
pub(crate) fn every_pid() -> BTreeSet<i32> {
    std::fs::read_dir("/proc")
        .into_iter()
        .flatten()
        .filter_map(|e| e.ok()?.file_name().to_str()?.parse().ok())
        .collect()
}

/// Whether the process `pid` is a host process of sluice's, whatever group it
/// is in. It is told by its arguments, only ever to leave it running: nothing
/// is ended by them.
pub(crate) fn is_host(pid: i32) -> bool {
    crate::protect::arguments(pid).is_some_and(|a| names_a_host(&a))
}

/// Whether `arguments`, a process's own, are of `sluice host` or `sluice
/// daemon`.
fn names_a_host(arguments: &[String]) -> bool {
    let Some((program, rest)) = arguments.split_first() else {
        return false;
    };
    // Nix's wrapper starts it as `.sluice-wrapped`.
    let name = Path::new(program).file_name().and_then(|n| n.to_str());
    matches!(name, Some("sluice" | ".sluice-wrapped"))
        && crate::host_process::environment::is_a_host(rest)
}

/// What gives a process's children, in the process table as it stands.
#[cfg(target_os = "macos")]
fn children() -> impl Fn(i32) -> Vec<i32> {
    |parent| {
        // SAFETY: the call writes at most `bytes` bytes to `found`, which
        // holds that many.
        listed(|found, bytes| unsafe { libc::proc_listchildpids(parent, found, bytes) })
    }
}

/// What gives a process's children, in the process table as it stood at
/// this call.
#[cfg(not(target_os = "macos"))]
fn children() -> impl Fn(i32) -> Vec<i32> {
    let mut of: std::collections::BTreeMap<i32, Vec<i32>> = Default::default();
    for entry in std::fs::read_dir("/proc").into_iter().flatten().flatten() {
        let pid = entry.file_name().to_str().and_then(|n| n.parse().ok());
        let stat = std::fs::read_to_string(entry.path().join("stat")).ok();
        let (Some(pid), Some(stat)) = (pid, stat) else {
            continue;
        };
        // The program's name, in parentheses, may hold any character: the
        // parent is the second field after the last `)`.
        let parent = stat
            .rfind(')')
            .and_then(|at| stat[at + 1..].split_whitespace().nth(1)?.parse().ok());
        if let Some(parent) = parent {
            of.entry(parent).or_default().push(pid);
        }
    }
    move |parent| of.get(&parent).cloned().unwrap_or_default()
}

/// The pids of the group `id`, in order; none where they cannot be read.
#[cfg(target_os = "macos")]
pub(crate) fn pids(id: i32) -> Vec<i32> {
    // SAFETY: the call writes at most `bytes` bytes to `found`, which
    // holds that many.
    listed(|found, bytes| unsafe { libc::proc_listpgrppids(id, found, bytes) })
}

/// The pids that `list` writes to the buffer it is given, of as many
/// bytes, in order.
#[cfg(target_os = "macos")]
fn listed(list: impl Fn(*mut libc::c_void, libc::c_int) -> libc::c_int) -> Vec<i32> {
    let mut room = 64;
    loop {
        let mut found = vec![0i32; room];
        let bytes = libc::c_int::try_from(std::mem::size_of_val(&found[..])).unwrap_or(0);
        let count = list(found.as_mut_ptr().cast(), bytes);
        let count = usize::try_from(count).unwrap_or(0);
        // A full answer may have left some out.
        if count >= room && room < 1 << 16 {
            room *= 4;
            continue;
        }
        found.truncate(count);
        found.retain(|pid| *pid > 0);
        found.sort_unstable();
        return found;
    }
}

/// The pids of the group `id`, in order; none where they cannot be read.
#[cfg(not(target_os = "macos"))]
pub(crate) fn pids(id: i32) -> Vec<i32> {
    let Ok(entries) = std::fs::read_dir("/proc") else {
        return Vec::new();
    };
    let mut found: Vec<i32> = entries
        .filter_map(|e| e.ok()?.file_name().to_str()?.parse().ok())
        .filter(|pid| group_of(*pid) == Some(id))
        .collect();
    found.sort_unstable();
    found
}

#[cfg(test)]
mod tests {
    use super::*;

    /// The arguments of a process are read at two looks at most, and of a host
    /// process at one; a later process of its number, another program of the
    /// same one, and one that a look did not find are each read anew.
    #[test]
    fn a_processs_arguments_are_read_twice_at_most() {
        let mut hosts = Hosts::default();
        let mut reads = Vec::new();
        let mut look = |looks: &[(i32, u64, &str, bool)]| -> Vec<bool> {
            hosts.next_look();
            looks
                .iter()
                .map(|(pid, start, program, host)| {
                    hosts.is_host(*pid, Some((*start, program.to_string())), || {
                        reads.push((*pid, *start));
                        *host
                    })
                })
                .collect()
        };
        for _ in 0..5 {
            assert_eq!(
                look(&[(1, 7, "sh", false), (2, 7, "sluice", true)]),
                [false, true]
            );
        }
        assert_eq!(look(&[(1, 8, "sh", false)]), [false], "a later process");
        assert_eq!(look(&[(1, 8, "sluice", true)]), [true], "another program");
        assert_eq!(look(&[]), [false; 0]);
        assert_eq!(
            look(&[(1, 8, "sluice", true)]),
            [true],
            "not found meanwhile"
        );
        assert_eq!(reads, [(1, 7), (2, 7), (1, 7), (1, 8), (1, 8), (1, 8)]);
        assert!(!hosts.is_host(3, None, || panic!("it has ended")));
    }

    /// A group reads back as it was written, facts that could not be read
    /// among them; a file of an earlier sluice names no process, and one
    /// that names no group does not read.
    #[test]
    fn a_group_reads_back_as_it_was_written() {
        let whole = Group {
            id: 4101,
            start: Some(1_800_000_000),
            boot: Some("5F2C".into()),
            others: vec![Process {
                pid: 4103,
                start: 1_800_000_002,
            }],
        };
        assert_eq!(whole.text(), "4101 1800000000 5F2C\n4103 1800000002\n");
        assert_eq!(Group::parse(&whole.text()), Some(whole));
        let bare = Group {
            id: 4101,
            start: None,
            boot: None,
            others: Vec::new(),
        };
        assert_eq!(Group::parse(&bare.text()), Some(bare.clone()));
        assert_eq!(Group::parse("4101\n"), Some(bare));
        for text in ["", "\n", "group\n", "0\n", "1 5 b\n", "-7\n"] {
            assert_eq!(Group::parse(text), None, "{text:?}");
        }
    }

    /// The system's own reads agree on this process and its group.
    #[test]
    fn this_process_stands_in_its_group() {
        let me = std::process::id() as i32;
        let id = group_of(me).unwrap();
        assert!(is_there(id));
        assert!(pids(id).contains(&me));
        let now = Group::standing(id);
        assert!(now.boot.is_some());
        assert!(
            id == me || now.others.iter().any(|p| p.pid == me),
            "{now:?}"
        );
    }

    /// The host process is told by its program and its command alone.
    #[test]
    fn the_host_process_is_told_by_its_arguments() {
        for (arguments, host) in [
            (vec!["/opt/bin/sluice", "host"], true),
            (vec!["sluice", "daemon"], true),
            (vec!["sluice", "--otel", "daemon"], true),
            (vec!["/nix/store/x/bin/.sluice-wrapped", "daemon"], true),
            (vec!["sluice", "supervise", "host"], false),
            (vec!["/opt/bin/server", "host"], false),
            (vec!["sluice"], false),
            (vec![], false),
        ] {
            let given: Vec<String> = arguments.iter().map(|a| a.to_string()).collect();
            assert_eq!(names_a_host(&given), host, "{arguments:?}");
        }
    }

    /// The groups under a process hold none of sluice's host process that it
    /// started: here a shell under its name, which ends with its input.
    #[test]
    fn a_host_process_is_under_no_other() {
        use std::os::unix::process::CommandExt as _;
        let dir = tempfile::tempdir().unwrap();
        std::fs::write(dir.path().join("host"), "read end\n").unwrap();
        let mut host = std::process::Command::new("/bin/sh")
            .arg0("sluice")
            .arg("host")
            .current_dir(dir.path())
            .process_group(0)
            .stdin(std::process::Stdio::piped())
            .spawn()
            .unwrap();
        let id = host.id() as i32;
        let told = is_host(id);
        let found = under(std::process::id() as i32, &mut Hosts::default());
        drop(host.stdin.take());
        host.wait().unwrap();
        assert!(told);
        assert!(!found.contains(&id), "{found:?}");
    }

    /// A child in a group of its own is under this process, and its group
    /// is the one written down while a process of it is the same.
    #[test]
    fn a_childs_own_group_is_under_its_parent() {
        use std::os::unix::process::CommandExt as _;
        let mut child = std::process::Command::new("sleep")
            .arg("30")
            .process_group(0)
            .spawn()
            .unwrap();
        let id = child.id() as i32;
        let found = under(std::process::id() as i32, &mut Hosts::default());
        let now = Group::standing(id);
        let _ = child.kill();
        let _ = child.wait();
        assert!(found.contains(&id), "{found:?}");
        assert!(now.shares(&now));
        let later = Group {
            start: now.start.map(|s| s + 9),
            ..now.clone()
        };
        assert!(!now.shares(&later), "{now:?}");
    }
}
