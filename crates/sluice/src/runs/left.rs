//! What a preview's command leaves running once it ended, kept as it is
//! left and ended before the preview's release command
//! (`a-release-ends-everything-started-in-its-place@982f76710ebc`).
//!
//! A command that brings a stack up can end well and leave a server in a
//! session or a group of its own, which the end of the command's group does
//! not reach. Its release command cannot end that server either: it is
//! another run, and a run signals nothing outside itself. So sluice ends
//! it, outside any sandbox.
//!
//! What a preview started is told in two ways, as flume tells what an
//! agent started
//! (`every-process-of-a-stages-agent-ends-with-the-agent@cc7326e6143f`)
//! and as a run's own group is told ([`super::groups`]):
//!
//! - by its mark: each process that the command starts inherits [`MARK`],
//!   whose value is the preview's own;
//! - by its group: the supervisor writes each group that the command's
//!   processes made, `left/<group>` in the run's directory, as `pgid` names
//!   the command's. macOS hides the environment of a program of its own,
//!   its `/bin/sh` among them, and the group names such a process.
//!
//! A run with no mark ends nothing here: a preview that an earlier sluice
//! started among them. Where its release command fails, the refusal names
//! what carries its place's name still ([`still_running`]).
//!
//! On Linux nothing is left where the run is held in a process namespace or
//! in a cgroup of its own ([`crate::cgroups`]): each ends with its command.

use std::collections::{BTreeMap, BTreeSet};
use std::path::{Path, PathBuf};
use std::time::Duration;

use anyhow::{bail, Context, Result};
use nix::sys::signal::Signal;

use super::groups::{Group, Process, Written};
use super::{Processes, Supervising};

/// The variable that marks each process that a preview's command starts,
/// its value the preview's id.
pub const MARK: &str = "SLUICE_PREVIEW";

/// The variable that names a run's place, which every run is given.
const PLACE: &str = "SLUICE_PLACE";

/// The folder of a run's directory that holds a file for each group.
const FOLDER: &str = "left";

/// How long between two looks at what still runs.
const BETWEEN: Duration = Duration::from_millis(100);

/// How many looks what is left has to be gone once killed: five seconds.
const KILLS: usize = 50;

/// A process that runs, told from a later one of the same pid by when it
/// started, with its program's name.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Running {
    pub pid: i32,
    pub start: u64,
    pub program: String,
}

/// The groups that a preview's command made, written down as its
/// supervisor sees them.
pub(super) struct Kept {
    folder: PathBuf,
    /// The preview's mark; none for any other run, whose groups are not
    /// kept.
    mark: Option<String>,
    /// The command's own group, which its supervisor ends.
    own: i32,
    groups: BTreeMap<i32, Written>,
}

impl Kept {
    /// Those of the run in `dir`, whose command has `env` and leads the
    /// group `own`.
    pub(super) fn new(dir: &Path, env: &BTreeMap<String, String>, own: i32) -> Kept {
        Kept {
            folder: dir.join(FOLDER),
            mark: env.get(MARK).filter(|m| !m.is_empty()).cloned(),
            own,
            groups: BTreeMap::new(),
        }
    }

    /// Write down each new group of the processes descended from the
    /// command, while they still are: one whose parent has ended is
    /// nobody's child.
    pub(super) fn look(&mut self, system: &mut dyn Supervising) {
        if self.mark.is_none() {
            return;
        }
        for id in system.groups_under(self.own) {
            if !self.groups.contains_key(&id) {
                self.keep(id, system);
            }
        }
    }

    /// Write down what each group that is kept holds now.
    pub(super) fn note(&mut self, system: &mut dyn Supervising) {
        for (id, written) in &mut self.groups {
            // A number that was given out again names another group.
            let now = system.standing(*id);
            if written.shares(&now) {
                written.note(now);
            }
        }
    }

    /// The command ended: write down each group of a process that carries
    /// the mark, and what each kept one holds now.
    pub(super) fn ended(&mut self, system: &mut dyn Supervising) {
        let Some(mark) = self.mark.clone() else {
            return;
        };
        for id in system.groups_marked(&word(MARK, &mark)) {
            if !self.groups.contains_key(&id) {
                self.keep(id, system);
            }
        }
        self.note(system);
    }

    /// Write down the group `id`. One that cannot be written is tried again
    /// at the next look, and never fails the run.
    fn keep(&mut self, id: i32, system: &mut dyn Supervising) {
        if id == self.own || id <= 1 {
            return;
        }
        let standing = system.standing(id);
        let written = std::fs::create_dir_all(&self.folder)
            .map_err(anyhow::Error::from)
            .and_then(|()| Written::new(self.folder.join(id.to_string()), standing));
        match written {
            Ok(written) => {
                self.groups.insert(id, written);
            }
            Err(e) => tracing::warn!("the group {id} of a preview is not written down: {e:#}"),
        }
    }
}

/// `name` holding `value`, as an environment has it.
fn word(name: &str, value: &str) -> String {
    format!("{name}={value}")
}

/// The groups written down in the run directory `dir`, each with its file.
fn read(dir: &Path) -> Result<Vec<(PathBuf, Group)>> {
    let folder = dir.join(FOLDER);
    let entries = match std::fs::read_dir(&folder) {
        Ok(e) => e,
        Err(e) if e.kind() == std::io::ErrorKind::NotFound => return Ok(Vec::new()),
        Err(e) => return Err(e).with_context(|| format!("listing {}", folder.display())),
    };
    let mut found = Vec::new();
    for entry in entries {
        let path = entry?.path();
        // A file by any other name is one whose write was cut short.
        let named = path.file_name().and_then(|n| n.to_str());
        if named.and_then(|n| n.parse::<i32>().ok()).is_none() {
            continue;
        }
        if let Some(group) = Group::read(&path)? {
            found.push((path, group));
        }
    }
    found.sort_by_key(|(_, group)| group.id);
    Ok(found)
}

/// End what the preview `name`, whose run in `dir` had `env`, left running:
/// each process is asked to end, given `grace`, then killed. Nothing for a
/// run with no mark. An error names what still runs once it was killed.
///
/// A group is ended only where it is still the one written down
/// ([`Group::still_stands`]); where another has its number, it is left, and
/// said. A process is signalled only where the one that was found still has
/// its pid.
pub(super) fn end(
    name: &str,
    dir: &Path,
    env: &BTreeMap<String, String>,
    grace: Duration,
    processes: &dyn Processes,
) -> Result<()> {
    let Some(mark) = env.get(MARK).filter(|m| !m.is_empty()) else {
        return Ok(());
    };
    let mark = word(MARK, mark);
    let mut groups = Vec::new();
    for (path, group) in read(dir)? {
        if group.still_stands(processes) {
            groups.push(group);
        } else if processes.is_there(group.id) {
            crate::telemetry::say(&format!(
                "sluice: the place {name}: process group {} runs, and nothing tells that it is \
                 the one that {} names, so it is not ended",
                group.id,
                path.display()
            ));
        }
    }
    let deadline = processes.now() + grace;
    let (mut asked, mut gone, mut kills) = (BTreeSet::new(), 0, 0);
    loop {
        let found = running(&mark, &mut groups, processes);
        if found.is_empty() {
            gone += 1;
            // Looked at twice where something was ended: a process whose
            // environment is hidden can start one more as it ends.
            if asked.is_empty() || gone == 2 {
                return Ok(());
            }
        } else if processes.now() < deadline {
            gone = 0;
            for p in &found {
                if asked.insert((p.pid, p.start)) {
                    processes.signal(p, Signal::SIGTERM);
                }
            }
        } else if kills < KILLS {
            (gone, kills) = (0, kills + 1);
            for p in &found {
                asked.insert((p.pid, p.start));
                processes.signal(p, Signal::SIGKILL);
            }
        } else {
            bail!(
                "what {name} started still runs, though sluice killed it: {}",
                said(&found)
            );
        }
        processes.pause(BETWEEN);
    }
}

/// Each process that carries `mark`, or runs in one of `groups` that still
/// stands. What a group is found to hold is added to it, so it still stands
/// once those written down have ended.
fn running(mark: &str, groups: &mut [Group], processes: &dyn Processes) -> Vec<Running> {
    let mut found: BTreeMap<i32, Running> = processes
        .marked(mark)
        .into_iter()
        .map(|p| (p.pid, p))
        .collect();
    for group in groups {
        if !group.still_stands(processes) {
            continue;
        }
        for p in processes.in_group(group.id) {
            let member = Process {
                pid: p.pid,
                start: p.start,
            };
            if !group.others.contains(&member) {
                group.others.push(member);
            }
            found.insert(p.pid, p);
        }
    }
    found.into_values().collect()
}

/// `found` in words: each number and its program.
fn said(found: &[Running]) -> String {
    let each: Vec<String> = found
        .iter()
        .map(|p| format!("{} {}", p.pid, p.program))
        .collect();
    each.join(", ")
}

/// What a refusal of the release command of a run with `env` adds. Of a
/// preview, that what it started had ended before the command ran. Of any
/// other run, a preview that an earlier sluice started among them, the
/// processes that carry its place's name and still run, which sluice ends
/// none of, so a person can; none where none does.
pub(super) fn still_running(
    env: &BTreeMap<String, String>,
    processes: &dyn Processes,
) -> Option<String> {
    if env.contains_key(MARK) {
        return Some(
            "sluice had ended what the preview started before this command ran, so one that it \
             does not find has ended already, which is no failure"
                .into(),
        );
    }
    let place = env.get(PLACE).filter(|p| !p.is_empty())?;
    let found = processes.marked(&word(PLACE, place));
    (!found.is_empty()).then(|| {
        format!(
            "still running, and not sluice's to end: {}; end each by its number, then release \
             it again",
            said(&found)
        )
    })
}

/// Each process of the host, this one aside, whose environment holds
/// `word`, a variable and its value. One whose environment the host hides
/// is not found.
pub(super) fn marked(word: &str) -> Vec<Running> {
    use sysinfo::{ProcessRefreshKind, ProcessStatus, ProcessesToUpdate, System, UpdateKind};
    let own = std::process::id();
    let mut system = System::new();
    let kind = ProcessRefreshKind::nothing().with_environ(UpdateKind::Always);
    system.refresh_processes_specifics(ProcessesToUpdate::All, true, kind);
    system
        .processes()
        .iter()
        .filter(|(pid, p)| {
            pid.as_u32() != own
                && p.thread_kind().is_none()
                && p.status() != ProcessStatus::Zombie
                && p.environ().iter().any(|e| e.to_str() == Some(word))
        })
        .filter_map(|(pid, p)| {
            Some(Running {
                pid: i32::try_from(pid.as_u32()).ok()?,
                start: p.start_time(),
                program: p.name().to_string_lossy().into_owned(),
            })
        })
        .collect()
}

/// Each process that runs in the group `id`, this one aside.
pub(super) fn in_group(id: i32) -> Vec<Running> {
    let own = i32::try_from(std::process::id()).ok();
    super::groups::pids(id)
        .into_iter()
        .filter(|pid| Some(*pid) != own)
        .filter_map(|pid| {
            let (start, program) = crate::protect::running(pid)?;
            Some(Running {
                pid,
                start,
                program,
            })
        })
        .collect()
}

/// `signal` sent to `process`, where the one that was found still has its
/// pid. One that may not be signalled is found again at the next look.
pub(super) fn signal(process: &Running, signal: Signal) {
    if crate::protect::started(process.pid) == Some(process.start) {
        let _ = nix::sys::signal::kill(nix::unistd::Pid::from_raw(process.pid), signal);
    }
}

#[cfg(test)]
mod tests {
    use super::super::fake::{Host, BOOT, START};
    use super::*;

    /// A preview's environment, its mark `one`.
    fn preview() -> BTreeMap<String, String> {
        BTreeMap::from([
            (MARK.to_string(), "one".to_string()),
            (PLACE.to_string(), "sluice-0a1b2c3d4e".to_string()),
        ])
    }

    /// A run directory whose `left` holds `text` for the group `id`.
    fn wrote(dir: &Path, id: i32, text: &str) {
        std::fs::create_dir_all(dir.join(FOLDER)).unwrap();
        std::fs::write(dir.join(FOLDER).join(id.to_string()), text).unwrap();
    }

    const GRACE: Duration = Duration::from_secs(1);

    /// A process that carries the mark is ended wherever it runs, and so is
    /// each of a group that was written down, one that shows no mark among
    /// them; another preview's, and one with no mark in no such group, go
    /// on.
    #[test]
    fn what_carries_the_mark_or_runs_in_a_kept_group_is_ended() {
        let dir = tempfile::tempdir().unwrap();
        let host = Host::new();
        host.has(4101, START, 4101);
        host.marks(4101, "SLUICE_PREVIEW=one");
        host.has(4201, START, 4201);
        host.has(4202, START + 1, 4201);
        wrote(dir.path(), 4201, &format!("4201 {START} {BOOT}\n"));
        host.has(4301, START, 4301);
        host.marks(4301, "SLUICE_PREVIEW=another");
        host.has(4401, START, 4401);
        end("p", dir.path(), &preview(), GRACE, &*host).unwrap();
        assert_eq!(
            host.log(),
            ["SIGTERM 4101", "SIGTERM 4201", "SIGTERM 4202"],
            "each once"
        );
        assert!(host.started(4301).is_some() && host.started(4401).is_some());
    }

    /// What does not end when it is asked is killed once its grace is over,
    /// and what still runs then is named.
    #[test]
    fn what_ignores_its_end_is_killed_and_what_is_left_is_named() {
        let dir = tempfile::tempdir().unwrap();
        for (stays, last) in [(Signal::SIGTERM, "SIGKILL 4202"), (Signal::SIGKILL, "")] {
            let host = Host::new();
            // The group's first process ends as asked, and the one that
            // stays was not written down.
            host.has(4201, START, 4201);
            host.has(4202, START, 4201);
            host.outlives(4202, stays);
            wrote(dir.path(), 4201, &format!("4201 {START} {BOOT}\n"));
            let ended = end("p", dir.path(), &preview(), GRACE, &*host);
            assert!(host.waited() >= GRACE);
            if stays == Signal::SIGTERM {
                ended.unwrap();
                assert_eq!(host.log().last().unwrap(), last);
                continue;
            }
            let said = format!("{:#}", ended.unwrap_err());
            assert!(said.ends_with("killed it: 4202 program"), "{said}");
        }
    }

    /// A group whose number another has now is left and said, a later
    /// process and another boot of the machine alike; one that is gone is
    /// passed over in silence.
    #[test]
    fn a_kept_group_that_is_another_now_is_left_and_said() {
        let later = START + 9;
        for (text, runs, says) in [
            (format!("4201 {START} {BOOT}\n"), Some(later), true),
            (format!("4201 {START} last-boot\n"), Some(START), true),
            (format!("4201 {START} {BOOT}\n"), None, false),
        ] {
            let dir = tempfile::tempdir().unwrap();
            let host = Host::new();
            if let Some(start) = runs {
                host.has(4201, start, 4201);
            }
            wrote(dir.path(), 4201, &text);
            let (ended, said) =
                crate::telemetry::capturing(|| end("p", dir.path(), &preview(), GRACE, &*host));
            ended.unwrap();
            assert!(host.log().is_empty(), "{text}: {:?}", host.log());
            let told = said.iter().any(|l| l.contains("process group 4201 runs"));
            assert_eq!(told, says, "{text}: {said:?}");
        }
    }

    /// The system's own read finds a child by its mark, or the host hides
    /// its environment; its group finds it either way, and a signal meant
    /// for another process of its pid is not sent.
    #[test]
    fn a_child_is_found_and_only_it_is_signalled() {
        use std::os::unix::process::CommandExt as _;
        let mark = format!("a-test-{}", std::process::id());
        let mut child = std::process::Command::new("sleep")
            .arg("30")
            .env(MARK, &mark)
            .process_group(0)
            .spawn()
            .unwrap();
        let pid = child.id() as i32;
        let by_group = in_group(pid);
        let by_mark = marked(&word(MARK, &mark));
        let later = Running {
            start: by_group.first().map_or(0, |p| p.start) + 9,
            pid,
            program: String::new(),
        };
        signal(&later, Signal::SIGKILL);
        let lives = child.try_wait().unwrap().is_none();
        for found in &by_group {
            signal(found, Signal::SIGKILL);
        }
        let _ = child.kill();
        let status = child.wait().unwrap();
        assert!(lives, "a signal for a later process ended the child");
        assert!(!status.success());
        assert_eq!(by_group.iter().map(|p| p.pid).collect::<Vec<_>>(), [pid]);
        assert!(
            by_mark.is_empty() || by_mark.iter().all(|p| p.pid == pid),
            "{by_mark:?}"
        );
    }
}
