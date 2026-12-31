//! What a run's command leaves running once it ended, kept as it is left
//! and ended before the release command of the run's place
//! (`a-release-ends-everything-started-in-its-place@982f76710ebc`).
//!
//! A command can end well and leave a server in a session or a group of its
//! own, which the end of the command's group does not reach. Its release
//! command cannot end that server either: it is another run, and a run
//! signals nothing outside itself. So sluice ends it, outside any sandbox.
//!
//! What a run started is told in two ways, as flume tells what an agent
//! started
//! (`every-process-of-a-stages-agent-ends-with-the-agent@cc7326e6143f`)
//! and as a run's own group is told ([`super::groups`]):
//!
//! - by its mark ([`Mark`]): each process that the command starts inherits
//!   it, a preview's by the preview's id, [`MARK`], and any other run's by
//!   an id of the run's own, [`RUN`], which no other run has;
//! - by its group: the supervisor writes each group that the command's
//!   processes made, `left/<group>` in the run's directory, as `pgid` names
//!   the command's. macOS hides the environment of a program of its own,
//!   its `/bin/sh` among them, and the group names such a process;
//! - by descent, at the release: what a process so found started, and what
//!   that started. A process manager that outlives its run starts a program
//!   that shows no mark in a group that no supervisor saw.
//!
//! A host process of sluice's is no run's, whoever starts it: it carries no
//! mark ([`crate::host_process::environment`]), and neither it nor what
//! descends from it is ended, one of an earlier sluice that carries a mark
//! still among them ([`of_a_host`]).
//!
//! A run with no mark ends nothing here: one that an earlier sluice started
//! among them. Where its release command fails, the refusal names what
//! carries its place's name still ([`still_running`]).
//!
//! On Linux nothing is left where the run is held in a process namespace or
//! in a cgroup of its own ([`crate::cgroups`]): each ends with its command.
//! There a preview alone is given a mark.

use std::collections::{BTreeMap, BTreeSet};
use std::path::{Path, PathBuf};
use std::time::{Duration, Instant};

use anyhow::{bail, Context, Result};
use nix::errno::Errno;
use nix::sys::signal::Signal;

use super::groups::{Group, Hosts, Process, Written};
use super::{Processes, Supervising};

/// The variable that marks each process that a preview's command starts,
/// its value the preview's id.
pub const MARK: &str = "SLUICE_PREVIEW";

/// The variable that marks each process that any other run's command starts,
/// its value the run's own id.
pub const RUN: &str = "SLUICE_RUN_ID";

/// The variables that mark what a run started. No program of sluice's own
/// carries one on ([`crate::programs::Programs`]).
pub const MARKS: [&str; 2] = [MARK, RUN];

/// The variable that names a run's place, which every run is given.
const PLACE: &str = "SLUICE_PLACE";

/// The folder of a run's directory that holds a file for each group.
const FOLDER: &str = "left";

/// How long between two looks at what still runs.
const BETWEEN: Duration = Duration::from_millis(100);

/// How long what is left has to be gone once killed.
const KILLING: Duration = Duration::from_secs(5);

/// What each line that names a process which still runs asks of its reader,
/// an agent as often as a person
/// (`an-agent-ends-only-the-processes-it-started@0512a79835ee`).
pub(crate) const ONLY_YOURS: &str = "end only what you started yourself";

/// What each process of a run inherits: a variable of [`MARKS`], and a value
/// that no other run's has.
#[derive(Clone, Debug, PartialEq, Eq)]
pub(super) struct Mark {
    name: &'static str,
    value: String,
}

impl Mark {
    /// A new run's own.
    pub(super) fn new() -> Mark {
        use rand_core::RngCore as _;
        let mut bytes = [0u8; 16];
        rand_core::OsRng.fill_bytes(&mut bytes);
        Mark {
            name: RUN,
            value: bytes.iter().map(|b| format!("{b:02x}")).collect(),
        }
    }

    /// That of the run whose command has `env`; none where it has none.
    pub(super) fn of(env: &BTreeMap<String, String>) -> Option<Mark> {
        MARKS.into_iter().find_map(|name| {
            let value = env.get(name).filter(|v| !v.is_empty())?.clone();
            Some(Mark { name, value })
        })
    }

    /// Put it into `env`, a command's own.
    pub(super) fn give(&self, env: &mut BTreeMap<String, String>) {
        env.insert(self.name.into(), self.value.clone());
    }

    /// As an environment has it.
    fn word(&self) -> String {
        word(self.name, &self.value)
    }
}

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
#[derive(Debug, Default)]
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

/// The groups that a run's command made, written down as its
/// supervisor sees them.
pub(super) struct Kept {
    folder: PathBuf,
    /// The run's mark; none for one whose groups are not kept.
    mark: Option<Mark>,
    /// The command's own group, which its supervisor ends.
    own: i32,
    groups: BTreeMap<i32, Written>,
    /// The host processes of sluice's among what its looks found.
    hosts: Hosts,
}

impl Kept {
    /// Those of the run in `dir`, whose command has `env` and leads the
    /// group `own`.
    pub(super) fn new(dir: &Path, env: &BTreeMap<String, String>, own: i32) -> Kept {
        Kept {
            folder: dir.join(FOLDER),
            mark: Mark::of(env),
            own,
            groups: BTreeMap::new(),
            hosts: Hosts::default(),
        }
    }

    /// Write down each new group of the processes descended from the
    /// command, while they still are: one whose parent has ended is
    /// nobody's child.
    pub(super) fn look(&mut self, system: &mut dyn Supervising) {
        if self.mark.is_none() {
            return;
        }
        for id in system.groups_under(self.own, &mut self.hosts) {
            if !self.groups.contains_key(&id) {
                self.keep(id, system);
            }
        }
    }

    /// Write down what each group that is kept holds now. One that has ended
    /// is let go with its file: a check may start thousands, each of its
    /// tests one, and none of them is read again.
    pub(super) fn note(&mut self, system: &mut dyn Supervising) {
        let kept = std::mem::take(&mut self.groups);
        for (id, mut written) in kept {
            if !system.is_there(id) {
                written.over();
                continue;
            }
            // A number that was given out again names another group.
            let now = system.standing(id);
            if written.shares(&now) {
                written.note(now);
            }
            self.groups.insert(id, written);
        }
    }

    /// The command ended: write down each group of a process that carries
    /// the mark, and what each kept one holds now.
    pub(super) fn ended(&mut self, system: &mut dyn Supervising) {
        let Some(mark) = self.mark.clone() else {
            return;
        };
        for id in system.groups_marked(&mark.word()) {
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
            Err(e) => tracing::warn!("the group {id} of a run is not written down: {e:#}"),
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

/// Whether the process `pid` is a host process of sluice's, or descends from
/// one, which runs the checks of every repository.
fn of_a_host(pid: i32, processes: &dyn Processes) -> bool {
    let mut at = Some(pid);
    // No process is that deep, and one that ends meanwhile ends the walk.
    for _ in 0..64 {
        let Some(pid) = at.filter(|pid| *pid > 1) else {
            return false;
        };
        if processes.is_host(pid) {
            return true;
        }
        at = processes.parent(pid);
    }
    false
}

/// The end of what the runs of a place left running, gone on with until
/// nothing of it runs: each process is asked to end, given a grace, then
/// killed; one found only after that is asked first too, and killed at the
/// next look. Each process is said, by its number and its program, before it
/// is asked. However many the runs, each look reads the host's processes
/// once.
///
/// It can be gone on with in parts, so a round, which holds its branch and
/// its repository, waits for no server that takes its time
/// ([`super::Runs::ended_within`]): the grace runs on between them.
///
/// A group is ended only where it is still the one written down
/// ([`Group::still_stands`]); where another has its number, it is left, and
/// said. A process is signalled only where the one that was found still has
/// its pid.
#[derive(Debug)]
pub(super) struct Ending {
    name: String,
    marks: BTreeSet<String>,
    groups: Vec<Group>,
    known: Known,
    /// What descends from a process that was found ([`running`]).
    under: Vec<Running>,
    /// Each process asked, by its number and its start.
    asked: BTreeSet<(i32, u64)>,
    /// When what still runs is killed.
    deadline: Instant,
    /// When a kill was first sent, and how many looks sent one since.
    killing: Option<(Instant, usize)>,
    /// The kills that the system refused, at the last look that killed.
    refused: BTreeMap<i32, Errno>,
    /// How many looks in a row found nothing.
    gone: usize,
    /// It gave up before: what stayed then is killed and looked for once
    /// more, and not waited for as long again.
    pub(super) failed: bool,
}

impl Ending {
    /// That of the runs `left` of the place `name`, each told by its
    /// directory and its mark, with `grace` from now.
    pub(super) fn new(
        name: &str,
        left: &[(PathBuf, Mark)],
        grace: Duration,
        processes: &dyn Processes,
    ) -> Result<Ending> {
        let mut groups = Vec::new();
        for (dir, _) in left {
            for (path, group) in read(name, dir)? {
                // Written down as it started, before it was told from the
                // run's.
                if processes.is_host(group.id) {
                    continue;
                }
                if group.still_stands(processes) {
                    groups.push(group);
                } else if processes.is_there(group.id) {
                    crate::telemetry::say(&format!(
                        "sluice: the place {name}: process group {} runs, and nothing tells that \
                         it is the one that {} names, so it is not ended",
                        group.id,
                        path.display()
                    ));
                }
            }
        }
        Ok(Ending {
            name: name.into(),
            marks: left.iter().map(|(_, mark)| mark.word()).collect(),
            groups,
            known: Known::default(),
            under: Vec::new(),
            asked: BTreeSet::new(),
            deadline: processes.now() + grace,
            killing: None,
            refused: BTreeMap::new(),
            gone: 0,
            failed: false,
        })
    }

    /// Go on until nothing of it runs, which is `true`, or, given `within`,
    /// for that long at most, which is `false` where something still runs. It
    /// looks once at least. An error names what still runs once it was
    /// killed, and why.
    pub(super) fn go_on(
        &mut self,
        within: Option<Duration>,
        processes: &dyn Processes,
    ) -> Result<bool> {
        let until = within.map(|within| processes.now() + within);
        loop {
            let found = running(
                &self.marks,
                &mut self.known,
                &mut self.groups,
                &mut self.under,
                processes,
            );
            if found.is_empty() {
                self.gone += 1;
                // The look that decides reads each environment again: a
                // process may have taken on a program that shows its own
                // since.
                self.known = Known::default();
                // Looked at twice where something was ended: a process whose
                // environment is hidden can start one more as it ends.
                if self.asked.is_empty() || self.gone >= 2 {
                    return Ok(true);
                }
                processes.pause(BETWEEN);
                continue;
            }
            self.gone = 0;
            let new = self.ask(&found, processes);
            if processes.now() >= self.deadline {
                self.kill(&found, &new, processes)?;
            }
            if until.is_some_and(|until| processes.now() >= until) {
                return Ok(false);
            }
            processes.pause(BETWEEN);
        }
    }

    /// Ask each of `found` that was not asked before to end: those.
    fn ask(&mut self, found: &[Running], processes: &dyn Processes) -> Vec<Running> {
        let new: Vec<Running> = found
            .iter()
            .filter(|p| self.asked.insert((p.pid, p.start)))
            .cloned()
            .collect();
        if !new.is_empty() {
            crate::telemetry::say(&format!(
                "sluice: the place {}: ending what was left running: {}",
                self.name,
                said(&new)
            ));
        }
        for p in &new {
            // One that may not be signalled is told by its kill.
            let _ = processes.signal(p, Signal::SIGTERM);
        }
        new
    }

    /// Kill each of `found` but those of `new`, asked only now. An error once
    /// they had [`KILLING`] to be gone, and a second look at least.
    fn kill(
        &mut self,
        found: &[Running],
        new: &[Running],
        processes: &dyn Processes,
    ) -> Result<()> {
        let now = processes.now();
        let (since, looks) = self.killing.unwrap_or((now, 0));
        if looks < 2 || !self.failed && now < since + KILLING {
            self.killing = Some((since, looks + 1));
            self.refused.clear();
            for p in found.iter().filter(|p| !new.contains(p)) {
                if let Err(e) = processes.signal(p, Signal::SIGKILL) {
                    self.refused.insert(p.pid, e);
                }
            }
            return Ok(());
        }
        (self.killing, self.failed) = (None, true);
        let each: Vec<String> = found
            .iter()
            .map(|p| match self.refused.get(&p.pid) {
                Some(e) => format!(
                    "{} {}, which sluice may not end ({})",
                    p.pid,
                    p.program,
                    e.desc()
                ),
                None if new.contains(p) => {
                    format!("{} {}, which sluice asked to end", p.pid, p.program)
                }
                None => format!("{} {}, though sluice killed it", p.pid, p.program),
            })
            .collect();
        bail!("what {} started still runs: {}", self.name, each.join("; "));
    }
}

/// Each process that carries one of `marks`, or runs in one of `groups` that
/// still stands, and what descends from those, but for a host process of
/// sluice's and what descends from it. What a group is found to hold is added
/// to it, so it still stands once those written down have ended; and what
/// descended from a process is kept in `under`, since it is nobody's child
/// once that process has ended.
fn running(
    marks: &BTreeSet<String>,
    known: &mut Known,
    groups: &mut [Group],
    under: &mut Vec<Running>,
    processes: &dyn Processes,
) -> Vec<Running> {
    let mut found: BTreeMap<i32, Running> = processes
        .marked(marks, known)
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
    under.retain(|p| processes.started(p.pid) == Some(p.start));
    found.extend(under.iter().map(|p| (p.pid, p.clone())));
    // The one place that says what goes on though a run started it.
    found.retain(|pid, _| !of_a_host(*pid, processes));
    for p in processes.descended(&found.keys().copied().collect()) {
        if let std::collections::btree_map::Entry::Vacant(new) = found.entry(p.pid) {
            under.push(p.clone());
            new.insert(p);
        }
    }
    found.into_values().collect()
}

/// `found` in words: each number and its program.
pub(crate) fn said(found: &[Running]) -> String {
    let each: Vec<String> = found
        .iter()
        .map(|p| format!("{} {}", p.pid, p.program))
        .collect();
    each.join(", ")
}

/// What a refusal of the release command of a run with `env` adds. Of one
/// with a mark, that what it started had ended before the command ran. Of
/// any other, one that an earlier sluice started among them, the processes
/// that carry its place's name and still run, which sluice ends none of;
/// none where none does.
pub(super) fn still_running(
    env: &BTreeMap<String, String>,
    processes: &dyn Processes,
) -> Option<String> {
    if Mark::of(env).is_some() {
        return Some(
            "sluice had ended what was started here before this command ran, so one that it \
             does not find has ended already, which is no failure"
                .into(),
        );
    }
    let place = env.get(PLACE).filter(|p| !p.is_empty())?;
    let words = BTreeSet::from([word(PLACE, place)]);
    let mut found = processes.marked(&words, &mut Known::default());
    found.retain(|p| !of_a_host(p.pid, processes));
    (!found.is_empty()).then(|| {
        format!(
            "still running, and not told from what others started here: {}; {ONLY_YOURS}, and \
             release it again once the others have ended",
            said(&found)
        )
    })
}

/// Each process of the host, this one aside, whose environment holds one of
/// `words`, each a variable and its value. One whose environment the host hides
/// is not found. The environments that `known` tells of are not read again.
pub(super) fn marked(words: &BTreeSet<String>, known: &mut Known) -> Vec<Running> {
    known.look(
        super::groups::every_pid(),
        |new| carrying(words, new),
        |p| crate::protect::started(p.pid) == Some(p.start),
    )
}

/// Each of the processes `pids`, this one aside, whose environment holds
/// one of `words`.
fn carrying(words: &BTreeSet<String>, pids: &[i32]) -> Vec<Running> {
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
                && p.environ()
                    .iter()
                    .any(|e| e.to_str().is_some_and(|e| words.contains(e)))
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

/// Each process of the host, this one aside, whose working folder is
/// `folder` or lies in it: what still holds the folder open once its release
/// ended what sluice started there. Left out are the process `caller` and
/// each that it descends from, the shell or the agent that asks among them,
/// and a host process of sluice's with what descends from it. One whose
/// working folder the host hides is not found.
pub fn standing_in(folder: &Path, caller: Option<i32>) -> Vec<Running> {
    standing_by(folder, caller, &super::System)
}

/// [`standing_in`], where `processes` says which is a host process and which
/// is whose child.
fn standing_by(folder: &Path, caller: Option<i32>, processes: &dyn Processes) -> Vec<Running> {
    use sysinfo::{ProcessRefreshKind, ProcessStatus, ProcessesToUpdate, System, UpdateKind};
    let mut asks = BTreeSet::from([std::process::id() as i32]);
    let mut at = caller;
    while let Some(pid) = at.filter(|pid| *pid > 1 && asks.insert(*pid)) {
        at = crate::protect::parent(pid);
    }
    let mut system = System::new();
    let kind = ProcessRefreshKind::nothing().with_cwd(UpdateKind::Always);
    system.refresh_processes_specifics(ProcessesToUpdate::All, true, kind);
    let mut found: Vec<Running> = system
        .processes()
        .iter()
        .filter(|(_, p)| {
            p.thread_kind().is_none()
                && p.status() != ProcessStatus::Zombie
                && p.cwd().is_some_and(|cwd| cwd.starts_with(folder))
        })
        .filter_map(|(pid, p)| {
            Some(Running {
                pid: i32::try_from(pid.as_u32()).ok()?,
                start: p.start_time(),
                program: p.name().to_string_lossy().into_owned(),
            })
        })
        .filter(|p| !asks.contains(&p.pid) && !of_a_host(p.pid, processes))
        .collect();
    found.sort_by_key(|p| p.pid);
    found
}

/// Each process that runs in the group `id`, this one aside.
pub(super) fn in_group(id: i32) -> Vec<Running> {
    named(super::groups::pids(id))
}

/// Each process that descends from one of `pids`, this one aside, but for a
/// host process of sluice's and what descends from it.
pub(super) fn descended(pids: &BTreeSet<i32>) -> Vec<Running> {
    named(super::groups::descended(pids, super::groups::is_host))
}

/// Those of the processes `pids` that run, this one aside, with their
/// programs.
fn named(pids: impl IntoIterator<Item = i32>) -> Vec<Running> {
    let own = i32::try_from(std::process::id()).ok();
    pids.into_iter()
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

    /// An [`Ending`] of the one run in `dir`, whose command had `env`, gone on
    /// with to its end.
    fn end(
        name: &str,
        dir: &Path,
        env: &BTreeMap<String, String>,
        grace: Duration,
        processes: &dyn Processes,
    ) -> Result<()> {
        let mark = Mark::of(env).expect("a mark");
        let left = [(dir.to_path_buf(), mark)];
        let done = Ending::new(name, &left, grace, processes)?.go_on(None, processes)?;
        assert!(done, "it waits until nothing runs");
        Ok(())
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

    /// One that starts once the grace is over is asked to end all the same,
    /// and killed only where it goes on.
    #[test]
    fn what_starts_late_is_asked_before_it_is_killed() {
        let dir = tempfile::tempdir().unwrap();
        for stays in [false, true] {
            let host = Host::new();
            host.has(4101, START, 4101);
            host.marks(4101, "SLUICE_PREVIEW=one");
            host.outlives(4101, Signal::SIGTERM);
            host.later(GRACE + BETWEEN, 4102, "SLUICE_PREVIEW=one");
            let mut log = vec!["SIGTERM 4101", "SIGKILL 4101", "SIGTERM 4102"];
            if stays {
                host.outlives(4102, Signal::SIGTERM);
                log.push("SIGKILL 4102");
            }
            end("p", dir.path(), &preview(), GRACE, &*host).unwrap();
            assert_eq!(host.log(), log);
        }
    }

    /// Gone on with in parts, it waits in each no longer than it is given,
    /// the grace runs on between them, and one that stays is named once it
    /// had its time after its kill. Gone on with once more, that one is killed
    /// again and named with no such wait.
    #[test]
    fn an_end_goes_on_in_parts() {
        let dir = tempfile::tempdir().unwrap();
        let part = Duration::from_millis(500);
        for stays in [Signal::SIGTERM, Signal::SIGKILL] {
            let host = Host::new();
            host.has(4101, START, 4101);
            host.marks(4101, "SLUICE_PREVIEW=one");
            host.outlives(4101, stays);
            let left = [(dir.path().to_path_buf(), Mark::of(&preview()).unwrap())];
            let mut ending = Ending::new("p", &left, GRACE, &*host).unwrap();
            assert!(!ending.go_on(Some(part), &*host).unwrap());
            assert_eq!(host.waited(), part);
            assert!(!ending.go_on(Some(Duration::ZERO), &*host).unwrap());
            assert_eq!(host.waited(), part, "it waited");
            assert_eq!(host.log(), ["SIGTERM 4101"], "within its grace");
            host.pause(GRACE);
            assert!(!ending.go_on(Some(Duration::ZERO), &*host).unwrap());
            assert_eq!(host.log(), ["SIGTERM 4101", "SIGKILL 4101"]);
            if stays == Signal::SIGTERM {
                assert!(ending.go_on(Some(part), &*host).unwrap());
                continue;
            }
            host.pause(KILLING);
            // Its second kill, however long the first was ago.
            assert!(!ending.go_on(Some(Duration::ZERO), &*host).unwrap());
            for _ in 0..2 {
                let before = host.waited();
                let said = format!("{:#}", ending.go_on(None, &*host).unwrap_err());
                assert!(
                    said.contains("4101 program, though sluice killed"),
                    "{said}"
                );
                assert!(host.waited() - before < part, "it waited as long again");
            }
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

    /// A process manager that outlived its run starts programs that show no
    /// mark, in groups that nobody wrote down: each ends with it, and one
    /// that ignores its end is killed though its manager is gone by then.
    /// What a person started goes on.
    #[test]
    fn what_a_found_process_started_is_ended_with_it() {
        let dir = tempfile::tempdir().unwrap();
        let host = Host::new();
        host.has(4101, START, 4101);
        host.marks(4101, "SLUICE_PREVIEW=one");
        for (pid, parent) in [(4201, 4101), (4202, 4201), (4401, 4400)] {
            host.has(pid, START, pid);
            host.under(pid, parent);
        }
        host.outlives(4202, Signal::SIGTERM);
        end("p", dir.path(), &preview(), GRACE, &*host).unwrap();
        assert_eq!(
            host.log(),
            [
                "SIGTERM 4101",
                "SIGTERM 4201",
                "SIGTERM 4202",
                "SIGKILL 4202"
            ]
        );
        assert!(host.started(4401).is_some());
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
            ["sluice: the place p: ending what was left running: 4101 program, 4102 program"]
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

    /// A host process that a command starts in a group that was written down
    /// goes on with its checks, and what shares the group ends.
    #[test]
    fn a_host_process_in_anothers_group_goes_on_with_its_checks() {
        let dir = tempfile::tempdir().unwrap();
        let host = Host::new();
        for (pid, parent) in [(4201, 1), (4202, 4201), (4203, 4202)] {
            host.has(pid, START, 4201);
            host.under(pid, parent);
        }
        host.hosts(4202);
        wrote(dir.path(), 4201, &format!("4201 {START} {BOOT}\n"));
        end("p", dir.path(), &preview(), GRACE, &*host).unwrap();
        assert_eq!(host.log(), ["SIGTERM 4201"]);
    }

    /// A host process of an earlier sluice carries the mark of the run that
    /// woke it, and so do its checks: none of them is signalled, and what
    /// else carries the mark ends.
    #[test]
    fn a_host_process_that_carries_the_mark_goes_on_with_its_checks() {
        let dir = tempfile::tempdir().unwrap();
        let host = Host::new();
        for (pid, parent) in [(4101, 1), (4201, 1), (4202, 4201), (4203, 4202)] {
            host.has(pid, START, pid);
            host.marks(pid, "SLUICE_PREVIEW=one");
            host.under(pid, parent);
        }
        host.hosts(4201);
        end("p", dir.path(), &preview(), GRACE, &*host).unwrap();
        assert_eq!(host.log(), ["SIGTERM 4101"]);
    }

    /// A run's mark is its own, and a preview's stands before it.
    #[test]
    fn each_run_has_a_mark_of_its_own() {
        let (one, two) = (Mark::new(), Mark::new());
        assert_ne!(one, two);
        let mut env = BTreeMap::new();
        assert_eq!(Mark::of(&env), None);
        one.give(&mut env);
        assert_eq!(env.keys().collect::<Vec<_>>(), [RUN]);
        assert_eq!(Mark::of(&env), Some(one));
        env.insert(MARK.into(), "one".into());
        assert_eq!(Mark::of(&env).unwrap().word(), "SLUICE_PREVIEW=one");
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

    /// A child whose working folder lies in a folder holds it, and neither
    /// does one of another folder, nor one that asks for the release, nor one
    /// that descends from a host process of sluice's. Which one does is
    /// scripted, since the test's own run can descend from one.
    #[test]
    fn a_child_in_a_folder_is_named_but_for_the_one_that_asks() {
        let dir = tempfile::tempdir().unwrap();
        let folder = std::fs::canonicalize(dir.path()).unwrap();
        let (held, other) = (folder.join("held"), folder.join("held-not"));
        std::fs::create_dir_all(held.join("deep")).unwrap();
        std::fs::create_dir_all(&other).unwrap();
        let mut children = [held.join("deep"), other].map(|cwd| {
            std::process::Command::new(std::env::current_exe().unwrap())
                .args(["--exact", "runs::left::tests::a_child_waits_for_its_end"])
                .env(WAITS, "1")
                .current_dir(cwd)
                .stdin(std::process::Stdio::piped())
                .stdout(std::process::Stdio::null())
                .spawn()
                .unwrap()
        });
        let pid = children[0].id() as i32;
        let host = Host::new();
        let found = standing_by(&held, None, &*host);
        let asked = standing_by(&held, Some(pid), &*host);
        host.under(pid, 4200);
        host.hosts(4200);
        let of_a_host = standing_by(&held, None, &*host);
        for child in &mut children {
            let _ = child.kill();
            child.wait().unwrap();
        }
        assert_eq!(found.iter().map(|p| p.pid).collect::<Vec<_>>(), [pid]);
        assert!(asked.is_empty(), "{asked:?}");
        assert!(of_a_host.is_empty(), "{of_a_host:?}");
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
        let words = BTreeSet::from([word(MARK, &mark)]);
        let by_mark = marked(&words, &mut known);
        let again = marked(&words, &mut known);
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
        assert!(marked(&words, &mut known).is_empty());
    }
}
