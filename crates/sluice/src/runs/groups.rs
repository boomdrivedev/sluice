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

/// The pids of the group `id`, in order; none where they cannot be read.
#[cfg(target_os = "macos")]
fn pids(id: i32) -> Vec<i32> {
    let mut room = 64;
    loop {
        let mut found = vec![0i32; room];
        let bytes = libc::c_int::try_from(std::mem::size_of_val(&found[..])).unwrap_or(0);
        // SAFETY: the call writes at most `bytes` bytes to `found`, which
        // holds that many.
        let count = unsafe { libc::proc_listpgrppids(id, found.as_mut_ptr().cast(), bytes) };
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
fn pids(id: i32) -> Vec<i32> {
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
}
