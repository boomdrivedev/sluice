//! The one way a test starts a child process
//! (`a-leaked-child-fails-its-test@9a82a5147ba6`): through process-wrap,
//! in a process group of its own, which ends when the test drops the
//! child. A child that the test waited on still has its group ended as it
//! drops, so a process it left in the group ends with it.

use std::io::{self, Read};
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
/// read whole. Once the leader ends, its group ends too, so a process it
/// left holds neither pipe open and the read ends with the leader.
pub fn output(mut command: Command) -> io::Result<Output> {
    command
        .stdin(Stdio::null())
        .stdout(Stdio::piped())
        .stderr(Stdio::piped());
    let mut child = spawn(command)?;
    let stdout = child.stdout().take();
    let stderr = child.stderr().take();
    std::thread::scope(|s| {
        let out = s.spawn(|| read_all(stdout));
        let err = s.spawn(|| read_all(stderr));
        let status = child.wait()?;
        child.end_group();
        Ok(Output {
            status,
            stdout: out.join().expect("the read of its output")?,
            stderr: err.join().expect("the read of its errors")?,
        })
    })
}

fn read_all(pipe: Option<impl Read>) -> io::Result<Vec<u8>> {
    let mut bytes = Vec::new();
    if let Some(mut pipe) = pipe {
        pipe.read_to_end(&mut bytes)?;
    }
    Ok(bytes)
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

    /// End each process left in the group, once its leader has ended. A
    /// group with no process left is already ended.
    pub fn end_group(&self) {
        let _ = self.0.signal(nix::sys::signal::Signal::SIGKILL as i32);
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
