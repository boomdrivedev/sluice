//! How sluice's profiles and commands run a program: the child call that
//! what builds them gives them, and the name of the `sluice host` they run
//! in, where they run in one
//! (`each-process-a-tool-starts-goes-through-weir-residents-child-call`;
//! the change `sluice-runs-on-the-residents-skeleton`, design "Each seam to
//! a real program takes the skeleton's Run").
//!
//! `sluice host` gives its `Children`, served from its pool for blocking
//! work, and its own name. A pool's job, the one command that runs
//! outside `sluice host`, runs each child as std's `Command` runs it, in
//! its own process group, with no record; every other command asks
//! `sluice host`, and starts no program of its own (the change
//! `sluices-clients-reach-sluice-host-alone`). A test gives the kit's
//! scripted child call, or its children.

use std::ffi::OsStr;
use std::io;
use std::process::{Command, Output, Stdio};
use std::sync::Arc;

use weir_resident::children::{Call, Ended, Run};

/// The child call that a profile or a command runs each program through,
/// and the name of the `sluice host` it runs in, where it runs in one, as
/// [`crate::protect::HOST_VAR`] holds it. Its clones share one child call.
#[derive(Clone)]
pub struct Programs {
    run: Arc<dyn Run>,
    host: Option<String>,
    /// What starts a run's supervisor.
    supervisors: Arc<dyn crate::runs::Supervisors>,
}

impl std::fmt::Debug for Programs {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("Programs")
            .field("host", &self.host)
            .finish_non_exhaustive()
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
        }
    }

    /// What starts a run's supervisor.
    pub fn supervisors(&self) -> &Arc<dyn crate::runs::Supervisors> {
        &self.supervisors
    }

    /// The programs of a pool's job, which runs where no `sluice host`
    /// does: each child runs as std's `Command` runs it, in the job's own
    /// process group, with no record in sluice's state folder. A run's supervisor that a pool's job
    /// starts goes through a `Direct` on sluice's host state folder, made
    /// at its start (design "The core answers that a run's supervisor
    /// starts, and the edge starts it").
    pub fn of_command() -> anyhow::Result<Programs> {
        let supervisors = Arc::new(crate::runs::DirectSupervisors::new(
            crate::runs::host_state()?,
        ));
        Ok(Programs::new(Arc::new(AsStd), None, supervisors))
    }

    /// The child call that each program runs through.
    pub fn run(&self) -> &Arc<dyn Run> {
        &self.run
    }

    /// A git command. In `sluice host` it names the host to the git hook
    /// through [`crate::protect::HOST_VAR`], so the hook lets its
    /// transaction go with no ask; in any other process it sets none (the
    /// change `the-git-hook-asks-sluice-host`, design D3).
    pub fn git(&self) -> Command {
        let mut command = Command::new("git");
        if let Some(host) = &self.host {
            command.env(crate::protect::HOST_VAR, host);
        }
        command
    }

    /// Any other command, `program`: it never names the host to the hook,
    /// so a write of a check, a session's command, a preview's command, a
    /// release command or an equip step to a protected branch is judged.
    pub fn command(&self, program: impl AsRef<OsStr>) -> Command {
        let mut command = Command::new(program);
        command.env_remove(crate::protect::HOST_VAR);
        command
    }

    /// `command`, a child that sluice calls `what`, run to its end through
    /// the child call, its output and its errors kept.
    pub fn output(&self, what: &str, command: Command) -> io::Result<Output> {
        let program = program_of(&command);
        exited(what, &program, self.run.output(Call::new(what, command))?)
    }

    /// As [`Programs::output`], with `input` on its standard input.
    pub fn output_with(&self, what: &str, command: Command, input: Vec<u8>) -> io::Result<Output> {
        let program = program_of(&command);
        exited(
            what,
            &program,
            self.run
                .output(Call::new(what, command).with_input(input))?,
        )
    }

    /// `call` run to its end through the child call, as it ended.
    pub fn ended(&self, call: Call) -> io::Result<Ended> {
        self.run.output(call)
    }
}

/// The child call of a command: each child as std's `Command` runs it, in
/// the command's own process group, with no record, as main ran a child of
/// a process that `sluice host` did not own. A call with its own limit
/// runs through weir-bounded, in a process group of its own that its limit
/// ends, as main ran a release command or a credential command.
struct AsStd;

impl Run for AsStd {
    fn output(&self, mut call: Call) -> io::Result<Ended> {
        let input = call.input().map(<[u8]>::to_vec);
        let (limit, grace, kept) = (call.limit(), call.grace(), call.kept());
        let command = call.command_mut();
        if let Some(limit) = limit {
            return weir_bounded::output_given(
                command,
                input.as_deref(),
                Some(limit),
                grace,
                kept,
                &weir_bounded::Halt::default(),
                |_| {},
            );
        }
        if let Some(input) = input {
            // The input is written whole to an unnamed file first, which
            // the command reads as its standard input: no thread writes it.
            use std::io::{Seek as _, Write as _};
            let mut given = tempfile::tempfile()?;
            given.write_all(&input)?;
            given.seek(io::SeekFrom::Start(0))?;
            command.stdin(Stdio::from(given));
        }
        let out = command.output()?;
        let (stdout, stdout_cut) = cut(out.stdout, kept);
        let (stderr, stderr_cut) = cut(out.stderr, kept);
        Ok(Ended {
            status: Some(out.status),
            stopped: None,
            stdout,
            stderr,
            stdout_cut,
            stderr_cut,
        })
    }
}

/// The first `kept` bytes of `bytes`, and whether that is less than all.
fn cut(mut bytes: Vec<u8>, kept: u64) -> (Vec<u8>, bool) {
    let kept = usize::try_from(kept).unwrap_or(usize::MAX);
    let cut = bytes.len() > kept;
    bytes.truncate(kept);
    (bytes, cut)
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
