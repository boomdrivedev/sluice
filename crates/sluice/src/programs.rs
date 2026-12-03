//! How sluice's profiles and commands run a program: the skeleton's child
//! call that what builds them gives them, and the name of the `sluice host`
//! they run in, where they run in one
//! (`each-process-a-tool-starts-goes-through-weir-residents-child-call`;
//! the change `sluice-runs-on-the-residents-skeleton`, design "Each seam to
//! a real program takes the skeleton's Run").
//!
//! `sluice host` gives its `Children`, served from its pool for blocking
//! work, and its own name. A command, a run's supervisor, a pool's job and
//! the git hook give one `Direct` each, on sluice's host state folder. A
//! test gives the kit's scripted child call, or its children.

use std::ffi::OsStr;
use std::io;
use std::process::{Command, Output};
use std::sync::Arc;

use weir_resident::children::{Call, Direct, Ended, Run};

/// The child call that a profile or a command runs each program through,
/// and the name of the `sluice host` it runs in, where it runs in one, as
/// [`crate::protect::HOST_VAR`] holds it. Its clones share one child call.
#[derive(Clone)]
pub struct Programs {
    run: Arc<dyn Run>,
    host: Option<String>,
    /// What starts a run's supervisor, where these programs start any.
    supervisors: Option<Arc<dyn crate::runs::Supervisors>>,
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
    /// names, where it is one.
    pub fn new(run: Arc<dyn Run>, host: Option<String>) -> Programs {
        Programs {
            run,
            host,
            supervisors: None,
        }
    }

    /// The same programs, each run's supervisor started by `supervisors`.
    pub fn starting(mut self, supervisors: Arc<dyn crate::runs::Supervisors>) -> Programs {
        self.supervisors = Some(supervisors);
        self
    }

    /// What starts a run's supervisor; an error where these programs were
    /// given none.
    pub fn supervisors(&self) -> anyhow::Result<&Arc<dyn crate::runs::Supervisors>> {
        self.supervisors
            .as_ref()
            .ok_or_else(|| anyhow::anyhow!("these programs start no run's supervisor"))
    }

    /// The programs of a process with no runtime, a command, a run's
    /// supervisor, a pool's job or the git hook: one `Direct` on sluice's
    /// host state folder, which is made where it is not. Where the variable
    /// `WEIR_RESIDENT_OWNER` names `sluice host`, the records go to its
    /// folder under its name.
    pub fn direct() -> anyhow::Result<Programs> {
        let direct = direct()?;
        let supervisors = Arc::new(crate::runs::DirectSupervisors::new(direct.clone()));
        Ok(Programs::new(Arc::new(direct), None).starting(supervisors))
    }

    /// The child call that each program runs through.
    pub fn run(&self) -> &Arc<dyn Run> {
        &self.run
    }

    /// The name of the `sluice host` these programs run in, where they run
    /// in one.
    pub fn host(&self) -> Option<&str> {
        self.host.as_deref()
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

/// The child call of a process with no runtime: one `Direct` on sluice's
/// host state folder, which is made where it is not. A command makes one,
/// and starts or runs each of its children through it.
pub fn direct() -> anyhow::Result<Direct> {
    let paths = crate::host_process::Paths::host()?;
    Ok(Direct::new(&paths.dir)?)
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
