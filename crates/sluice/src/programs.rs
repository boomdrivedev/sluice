//! How sluice's profiles and commands run a program: the child call that
//! what builds them gives them, and the name of the `sluice host` they run
//! in, where they run in one
//! (`each-process-a-tool-starts-goes-through-weir-residents-child-call`).
//!
//! `sluice host` gives its `Children`, served from its pool for blocking
//! work, and its own name. A pool's job, the one command that runs outside
//! `sluice host`, runs each child through weir-bounded, in a process group
//! of the child's own, with no record; every other command asks `sluice host`,
//! and starts no program of its own
//! (`clients-never-fetch-or-start-a-tool`). A test gives the kit's scripted
//! child call, or its children.

use std::ffi::OsStr;
use std::io;
use std::process::{Command, Output};
use std::sync::Arc;
use std::time::Duration;

use weir_resident::children::{Call, Ended, Halt, Run};

/// How long a program may run whose work names no limit of its own: a
/// toolchain's build, a step that equips a place, a run's checks, its watch
/// and its supervisor. weir's child call takes a limit for each child, and a
/// long worker names a long one: a day is past any of them, and one that
/// hangs still ends.
pub const LONGEST: Duration = Duration::from_secs(24 * 60 * 60);

/// The child call that a profile or a command runs each program through,
/// and the name of the `sluice host` it runs in, where it runs in one, as
/// [`crate::protect::HOST_VAR`] holds it. Its clones share one child call.
#[derive(Clone)]
pub struct Programs {
    run: Arc<dyn Run>,
    host: Option<String>,
    /// What starts a run's supervisor.
    supervisors: Arc<dyn crate::runs::Supervisors>,
    /// The words that each [`Programs::command`] starts with, the hold that
    /// keeps a working copy's own code from the computer's credentials.
    within: Vec<String>,
    /// The words that [`Programs::for_tools`]'s start with, where they are
    /// others.
    tools_within: Option<Vec<String>>,
    /// The ends of runs whose files are pushed.
    ends: Arc<crate::run_push::Ends>,
    /// The releases of worktrees that are under way.
    releases: Arc<crate::runs::Releases>,
}

impl std::fmt::Debug for Programs {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("Programs")
            .field("host", &self.host)
            .finish_non_exhaustive()
    }
}

/// Take the marks of a run ([`crate::runs::left::MARKS`]) from what
/// `command` inherits.
fn unmarked(command: &mut Command) {
    for mark in crate::runs::left::MARKS {
        command.env_remove(mark);
    }
}

impl Programs {
    /// The programs run through `run`, in the `sluice host` that `host`
    /// names, where it is one, each run's supervisor started by
    /// `supervisors`.
    pub fn new(
        run: Arc<dyn Run>,
        host: Option<String>,
        supervisors: Arc<dyn crate::runs::Supervisors>,
    ) -> Programs {
        Programs {
            run,
            host,
            supervisors,
            within: Vec::new(),
            tools_within: None,
            ends: Arc::default(),
            releases: Arc::default(),
        }
    }

    /// The same programs, each command of a working copy's own started with
    /// the words `within` ([`crate::credentials::Kept::hold`]). sluice's git is
    /// its own, and starts with none.
    pub fn within(&self, within: Vec<String>) -> Programs {
        Programs {
            within,
            ..self.clone()
        }
    }

    /// The same programs, those that ready a working copy's tools started
    /// with the words `within`
    /// ([`crate::credentials::Kept::hold_for_tools`]).
    pub fn with_tools_within(&self, within: Vec<String>) -> Programs {
        Programs {
            tools_within: Some(within),
            ..self.clone()
        }
    }

    /// The programs that ready a working copy's tools and ask its runner.
    pub fn for_tools(&self) -> Programs {
        match &self.tools_within {
            Some(within) => self.within(within.clone()),
            None => self.clone(),
        }
    }

    /// The same programs, each run's files pushed by `workers`.
    pub fn with_workers(mut self, workers: Arc<dyn crate::run_push::Workers>) -> Programs {
        self.ends = Arc::new(crate::run_push::Ends::by(workers));
        self
    }

    /// The ends of runs whose files are pushed, one table for each clone of
    /// these programs, so a repository bound afresh finds the ends that go.
    pub fn ends(&self) -> &Arc<crate::run_push::Ends> {
        &self.ends
    }

    /// The releases of worktrees that are under way, one table for each clone
    /// of these programs, so that a command bound afresh finds another's.
    pub(crate) fn releases(&self) -> &Arc<crate::runs::Releases> {
        &self.releases
    }

    /// What starts a run's supervisor.
    pub fn supervisors(&self) -> &Arc<dyn crate::runs::Supervisors> {
        &self.supervisors
    }

    /// The programs of a pool's job, which runs where no `sluice host`
    /// does: each child runs through weir-bounded, in a process group of its
    /// own, with no record in sluice's state folder. A run's
    /// supervisor that a pool's job starts goes through a `Direct` on
    /// sluice's host state folder, made at its start: the core only answers
    /// that the supervisor starts, and this edge starts it.
    pub fn of_command() -> anyhow::Result<Programs> {
        let supervisors = Arc::new(crate::runs::DirectSupervisors::new(
            crate::runs::host_state()?,
        ));
        Ok(Programs::new(Arc::new(Bounded), None, supervisors))
    }

    /// The child call that each program runs through.
    pub fn run(&self) -> &Arc<dyn Run> {
        &self.run
    }

    /// A git command. In `sluice host` it names the host to the git hook
    /// through [`crate::protect::HOST_VAR`], so the hook lets its
    /// transaction go with no ask; in any other process it sets none
    /// (`the-git-hook-asks-sluice-host`). It carries no mark of a run, as
    /// [`Programs::command`] carries none.
    pub fn git(&self) -> Command {
        let mut command = Command::new("git");
        unmarked(&mut command);
        if let Some(host) = &self.host {
            command.env(crate::protect::HOST_VAR, host);
        }
        command
    }

    /// Any other command, `program`: it never names the host to the hook,
    /// so a write of a check, a session's command, a preview's command, a
    /// release command or an equip step to a protected branch is judged.
    /// Nor does it carry the mark of a run that started this process, by
    /// which the release of that run's place would end it: a run's supervisor
    /// among them. A run's own command is given its mark.
    pub fn command(&self, program: impl AsRef<OsStr>) -> Command {
        let mut command = match self.within.split_first() {
            None => Command::new(program),
            Some((first, rest)) => {
                let mut held = Command::new(first);
                held.args(rest).arg(program);
                held
            }
        };
        command.env_remove(crate::protect::HOST_VAR);
        unmarked(&mut command);
        command
    }

    /// `command`, a child that sluice calls `what`, run to its end through
    /// the child call, its output and its errors kept.
    pub fn output(&self, what: &str, command: Command) -> io::Result<Output> {
        let program = program_of(&command);
        exited(
            what,
            &program,
            self.ended(Call::new(what, command, LONGEST))?,
        )
    }

    /// As [`Programs::output`], ended once `limit` has passed.
    pub fn output_within(
        &self,
        what: &str,
        command: Command,
        limit: Duration,
    ) -> io::Result<Output> {
        let program = program_of(&command);
        exited(what, &program, self.ended(Call::new(what, command, limit))?)
    }

    /// As [`Programs::output`], with `input` on its standard input.
    pub fn output_with(&self, what: &str, command: Command, input: Vec<u8>) -> io::Result<Output> {
        let program = program_of(&command);
        exited(
            what,
            &program,
            self.ended(Call::new(what, command, LONGEST).with_input(input))?,
        )
    }

    /// `call` run to its end or its limit through the child call, as it
    /// ended: its limit alone stops it.
    pub fn ended(&self, call: Call) -> io::Result<Ended> {
        self.ended_unless(call, &Halt::default())
    }

    /// As [`Programs::ended`], stopped too where `halt` is set.
    pub fn ended_unless(&self, call: Call, halt: &Halt) -> io::Result<Ended> {
        self.run.output(call, halt)
    }
}

/// The child call of a command: each child runs through weir-bounded, in a
/// process group of its own that its limit or its caller's halt ends, with
/// no record.
struct Bounded;

impl Run for Bounded {
    fn output(&self, mut call: Call, halt: &Halt) -> io::Result<Ended> {
        let input = call.input().map(<[u8]>::to_vec);
        let (limit, grace, kept) = (call.limit(), call.grace(), call.kept());
        weir_bounded::output_given(
            call.command_mut(),
            input.as_deref(),
            Some(limit),
            grace,
            kept,
            halt,
            &weir_bounded::Count::default(),
            |_| {},
        )
    }
}

/// The program `command` runs, as its words name it.
fn program_of(command: &Command) -> String {
    command.get_program().to_string_lossy().into_owned()
}

/// A child's output where it exited by itself: one that has no exit, or
/// that its limit or its resident's stop ended, fails, naming the call.
pub fn exited(what: &str, program: &str, ended: Ended) -> io::Result<Output> {
    match (ended.status, ended.stopped) {
        (Some(status), None) => Ok(Output {
            status,
            stdout: ended.stdout,
            stderr: ended.stderr,
        }),
        (_, Some(stopped)) => Err(io::Error::other(format!(
            "the child `{what}` ({program}) was stopped before it ended: {stopped:?}"
        ))),
        (None, None) => Err(io::Error::other(format!(
            "the child `{what}` ({program}) ended with no exit"
        ))),
    }
}
