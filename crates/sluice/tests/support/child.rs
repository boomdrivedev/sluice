//! The one way a test starts a child process
//! (`a-leaked-child-fails-its-test@9a82a5147ba6`): through process-wrap,
//! in a process group of its own, which ends when the test drops the
//! child. A child that the test waited on still has its group ended as it
//! drops, so a process it left in the group ends with it.

use std::io;
use std::process::{Command, ExitStatus, Output, Stdio};

use process_wrap::std::{ChildWrapper, CommandWrap, KillOnDrop, ProcessGroup};

/// A child of a test, the leader of a process group of its own.
#[derive(Debug)]
pub struct Child(Box<dyn ChildWrapper>);

/// Start `command` as a child of the test.
pub fn spawn(command: Command) -> io::Result<Child> {
    let mut wrap = CommandWrap::from(command);
    wrap.wrap(ProcessGroup::leader()).wrap(KillOnDrop);
    wrap.spawn().map(Child)
}

/// Run `command` to its end and take what it printed, as
/// [`Command::output`] does: no standard input, its output and its errors
/// read whole.
pub fn output(mut command: Command) -> io::Result<Output> {
    command
        .stdin(Stdio::null())
        .stdout(Stdio::piped())
        .stderr(Stdio::piped());
    spawn(command)?.wait_with_output()
}

/// Run `command` to its end, as [`Command::status`] does, with the
/// standard streams of the test.
pub fn status(command: Command) -> io::Result<ExitStatus> {
    spawn(command)?.wait()
}

impl Child {
    /// The leader's process ID, which is also its group's.
    pub fn id(&self) -> u32 {
        self.0.id()
    }

    pub fn wait(&mut self) -> io::Result<ExitStatus> {
        self.0.wait()
    }

    pub fn try_wait(&mut self) -> io::Result<Option<ExitStatus>> {
        self.0.try_wait()
    }

    /// End the group now, and wait on the leader.
    pub fn kill(&mut self) -> io::Result<()> {
        self.0.kill()
    }

    pub fn wait_with_output(self) -> io::Result<Output> {
        self.0.wait_with_output()
    }

    pub fn stdin(&mut self) -> &mut Option<std::process::ChildStdin> {
        self.0.stdin()
    }

    pub fn stdout(&mut self) -> &mut Option<std::process::ChildStdout> {
        self.0.stdout()
    }

    pub fn stderr(&mut self) -> &mut Option<std::process::ChildStderr> {
        self.0.stderr()
    }
}
