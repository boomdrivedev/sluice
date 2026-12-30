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
//! sluice's host process is no preview's, whoever starts it: it carries no
//! mark ([`crate::host_process::environment`]), and its group and those of
//! what it starts are not a preview's ([`super::groups::is_host`]).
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
use nix::errno::Errno;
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

/// What the looks at the host's processes read so far: each process's
/// environment is read once, at the first look that finds its number.
#[derive(Default)]
pub struct Known {
    pids: BTreeSet<i32>,
    marked: Vec<Running>,
}

impl Known {
    /// Of the processes `all`, each that carries the mark: `read` gives
    /// those of the numbers that it is given, which are the ones that no
    /// look saw before, and `runs` whether one found before still runs.
    pub(super) fn look(
        &mut self,
        all: BTreeSet<i32>,
        read: impl FnOnce(&[i32]) -> Vec<Running>,
        runs: impl Fn(&Running) -> bool,
    ) -> Vec<Running> {
        let new: Vec<i32> = all.difference(&self.pids).copied().collect();
        self.marked.retain(runs);
        if !new.is_empty() {
            self.marked.extend(read(&new));
        }
        self.pids = all;
        self.marked.clone()
    }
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

/// The groups written down in the run directory `dir` of the place `name`,
/// each with its file. A file that names no group, as one that a power cut
/// left empty, is passed over and said: the mark still finds what it named.
fn read(name: &str, dir: &Path) -> Result<Vec<(PathBuf, Group)>> {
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
        match Group::read(&path) {
            Ok(Some(group)) => found.push((path, group)),
            Ok(None) => {}
            Err(e) => crate::telemetry::say(&format!(
                "sluice: the place {name}: {e:#}, so no process is ended by it"
            )),
        }
    }
    found.sort_by_key(|(_, group)| group.id);
    Ok(found)
}

/// End what the preview `name`, whose run in `dir` had `env`, left running:
/// each process is asked to end, given `grace`, then killed. Nothing for a
/// run with no mark. Each process is said, by its number and its program,
/// before it is asked. An error names what still runs at the end, and why.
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
    for (path, group) in read(name, dir)? {
        // Written down as it started, before it was told from a preview's.
        if processes.is_host(group.id) {
            continue;
        }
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
    let mut refused: BTreeMap<i32, Errno> = BTreeMap::new();
    let mut known = Known::default();
    loop {
        let found = running(&mark, &mut known, &mut groups, processes);
        let new: Vec<Running> = found
            .iter()
            .filter(|p| asked.insert((p.pid, p.start)))
            .cloned()
            .collect();
        if !new.is_empty() {
            crate::telemetry::say(&format!(
                "sluice: the place {name}: ending what its command left running: {}",
                said(&new)
            ));
        }
        if found.is_empty() {
            gone += 1;
            // The look that decides reads each environment again: a process
            // may have taken on a program that shows its own since.
            known = Known::default();
            // Looked at twice where something was ended: a process whose
            // environment is hidden can start one more as it ends.
            if asked.is_empty() || gone == 2 {
                return Ok(());
            }
        } else if processes.now() < deadline {
            gone = 0;
            for p in &new {
                // One that may not be signalled is told by its kill.
                let _ = processes.signal(p, Signal::SIGTERM);
            }
        } else if kills < KILLS {
            (gone, kills) = (0, kills + 1);
            refused.clear();
            for p in &found {
                if let Err(e) = processes.signal(p, Signal::SIGKILL) {
                    refused.insert(p.pid, e);
                }
            }
        } else {
            let each: Vec<String> = found
                .iter()
                .map(|p| match refused.get(&p.pid) {
                    Some(e) => format!(
                        "{} {}, which sluice may not end ({})",
                        p.pid,
                        p.program,
                        e.desc()
                    ),
                    None => format!("{} {}, though sluice killed it", p.pid, p.program),
                })
                .collect();
            bail!("what {name} started still runs: {}", each.join("; "));
        }
        processes.pause(BETWEEN);
    }
}

/// Each process that carries `mark`, or runs in one of `groups` that still
/// stands. What a group is found to hold is added to it, so it still stands
/// once those written down have ended.
fn running(
    mark: &str,
    known: &mut Known,
    groups: &mut [Group],
    processes: &dyn Processes,
) -> Vec<Running> {
    let mut found: BTreeMap<i32, Running> = processes
        .marked(mark, known)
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
    let found = processes.marked(&word(PLACE, place), &mut Known::default());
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
/// is not found. The environments that `known` tells of are not read again.
pub(super) fn marked(word: &str, known: &mut Known) -> Vec<Running> {
    known.look(
        super::groups::every_pid(),
        |new| carrying(word, new),
        |p| crate::protect::started(p.pid) == Some(p.start),
    )
}

/// Each of the processes `pids`, this one aside, whose environment holds
/// `word`.
fn carrying(word: &str, pids: &[i32]) -> Vec<Running> {
    use sysinfo::{Pid, ProcessRefreshKind, ProcessStatus, ProcessesToUpdate, System, UpdateKind};
    let own = std::process::id();
    let pids: Vec<Pid> = pids
        .iter()
        .filter_map(|pid| Some(Pid::from_u32(u32::try_from(*pid).ok()?)))
        .collect();
    let mut system = System::new();
    let kind = ProcessRefreshKind::nothing().with_environ(UpdateKind::Always);
    system.refresh_processes_specifics(ProcessesToUpdate::Some(&pids), true, kind);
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
/// pid; the system's refusal, where it refuses it.
pub(super) fn signal(process: &Running, signal: Signal) -> nix::Result<()> {
    if crate::protect::started(process.pid) != Some(process.start) {
        return Ok(());
    }
    match nix::sys::signal::kill(nix::unistd::Pid::from_raw(process.pid), signal) {
        Err(Errno::ESRCH) => Ok(()),
        sent => sent,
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
            assert!(
                said.ends_with("still runs: 4202 program, though sluice killed it"),
                "{said}"
            );
        }
    }

    /// One that sluice may not signal is named as such, and never as one
    /// that it killed.
    #[test]
    fn what_may_not_be_ended_is_named_as_refused() {
        let dir = tempfile::tempdir().unwrap();
        let host = Host::new();
        host.has(4101, START, 4101);
        host.marks(4101, "SLUICE_PREVIEW=one");
        host.refuses(4101);
        let ended = end("p", dir.path(), &preview(), GRACE, &*host);
        let said = format!("{:#}", ended.unwrap_err());
        assert!(
            said.contains("4101 program, which sluice may not end"),
            "{said}"
        );
        assert!(!said.contains("killed"), "{said}");
    }

    /// Each process is said once, by its number and its program, as it is
    /// asked to end.
    #[test]
    fn what_is_ended_is_said() {
        let dir = tempfile::tempdir().unwrap();
        let host = Host::new();
        for pid in [4101, 4102] {
            host.has(pid, START, 4101);
            host.marks(pid, "SLUICE_PREVIEW=one");
        }
        host.outlives(4102, Signal::SIGTERM);
        let (ended, said) =
            crate::telemetry::capturing(|| end("p", dir.path(), &preview(), GRACE, &*host));
        ended.unwrap();
        assert_eq!(
            said,
            ["sluice: the place p: ending what its command left running: 4101 program, 4102 program"]
        );
    }

    /// sluice's host process, whose group was written down as it started,
    /// goes on, and nothing of it is signalled.
    #[test]
    fn a_kept_group_that_is_sluices_host_process_goes_on() {
        let dir = tempfile::tempdir().unwrap();
        let host = Host::new();
        host.has(4201, START, 4201);
        host.hosts(4201);
        wrote(dir.path(), 4201, &format!("4201 {START} {BOOT}\n"));
        end("p", dir.path(), &preview(), GRACE, &*host).unwrap();
        assert!(host.log().is_empty(), "{:?}", host.log());
    }

    /// A file that names no group, as one cut short, is said and passed
    /// over, and the others end.
    #[test]
    fn a_file_that_names_no_group_holds_nothing_up() {
        let dir = tempfile::tempdir().unwrap();
        let host = Host::new();
        host.has(4201, START, 4201);
        wrote(dir.path(), 4101, "");
        wrote(dir.path(), 4201, &format!("4201 {START} {BOOT}\n"));
        let (ended, said) =
            crate::telemetry::capturing(|| end("p", dir.path(), &preview(), GRACE, &*host));
        ended.unwrap();
        assert_eq!(host.log(), ["SIGTERM 4201"]);
        assert!(
            said.iter().any(|l| l.contains("holds no process group")),
            "{said:?}"
        );
    }

    /// Each environment is read at the first look alone, however many looks
    /// a process takes to end, and again at the look that decides that
    /// nothing is left.
    #[test]
    fn an_environment_is_read_once_until_the_last_look() {
        let dir = tempfile::tempdir().unwrap();
        let host = Host::new();
        host.has(4101, START, 4101);
        host.marks(4101, "SLUICE_PREVIEW=one");
        host.outlives(4101, Signal::SIGTERM);
        host.has(4401, START, 4401);
        end("p", dir.path(), &preview(), GRACE, &*host).unwrap();
        assert!(host.waited() >= GRACE);
        assert_eq!(host.reads(), [vec![4101, 4401], vec![4401]]);

        // One that started between two looks is read at the second.
        let mut known = Known::default();
        for (all, new) in [(vec![1, 2], vec![1, 2]), (vec![2, 3], vec![3])] {
            let mut read = Vec::new();
            known.look(
                all.into_iter().collect(),
                |pids| {
                    read = pids.to_vec();
                    Vec::new()
                },
                |_| true,
            );
            assert_eq!(read, new);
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

    /// The variable that has [`a_child_waits_for_its_end`] wait.
    const WAITS: &str = "SLUICE_TEST_WAITS";

    /// The child of the test after it, in a process of its own: this test's
    /// program, whose environment every host shows, as macOS does not show
    /// that of its own `sleep`. It ends with its input. In any other run it
    /// has nothing to do.
    #[test]
    fn a_child_waits_for_its_end() {
        if std::env::var_os(WAITS).is_some() {
            let _ = std::io::copy(&mut std::io::stdin(), &mut std::io::sink());
        }
    }

    /// The system's own read finds a child by its mark, and by its group,
    /// and a signal meant for another process of its pid is not sent.
    #[test]
    fn a_child_is_found_and_only_it_is_signalled() {
        use std::os::unix::process::CommandExt as _;
        let mark = format!("a-test-{}", std::process::id());
        let mut child = std::process::Command::new(std::env::current_exe().unwrap())
            .args(["--exact", "runs::left::tests::a_child_waits_for_its_end"])
            .env(MARK, &mark)
            .env(WAITS, "1")
            .stdin(std::process::Stdio::piped())
            .stdout(std::process::Stdio::null())
            .process_group(0)
            .spawn()
            .unwrap();
        let pid = child.id() as i32;
        let by_group = in_group(pid);
        let mut known = Known::default();
        let by_mark = marked(&word(MARK, &mark), &mut known);
        let again = marked(&word(MARK, &mark), &mut known);
        let later = Running {
            start: by_group.first().map_or(0, |p| p.start) + 9,
            pid,
            program: String::new(),
        };
        signal(&later, Signal::SIGKILL).unwrap();
        let lives = child.try_wait().unwrap().is_none();
        for found in &by_group {
            signal(found, Signal::SIGKILL).unwrap();
        }
        let _ = child.kill();
        let status = child.wait().unwrap();
        assert!(lives, "a signal for a later process ended the child");
        assert!(!status.success());
        assert_eq!(by_group.iter().map(|p| p.pid).collect::<Vec<_>>(), [pid]);
        assert_eq!(by_mark.iter().map(|p| p.pid).collect::<Vec<_>>(), [pid]);
        assert_eq!(again, by_mark, "a later look finds it with no read");
        assert!(marked(&word(MARK, &mark), &mut known).is_empty());
    }
}
