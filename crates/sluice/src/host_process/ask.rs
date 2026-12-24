//! What a command asks of sluice's host process, as one interface: the
//! binding asks the host process through its socket, and the tests' host
//! answers in the test's own process.

use std::path::{Path, PathBuf};
use std::time::Duration;

use anyhow::{anyhow, Result};
use sluice_core::{Clock, Sluice};
use sluice_seams::Part;

use super::client::{Client, Connection};
use super::pass::Report;
use super::protocol::{
    Added, Named, PartAsk, Reading, RoomView, SubscriptionAsk, SubscriptionLine,
};
use super::room::Why;
use crate::{exec, Locked as _, PullRequests};

/// What an ask is made from: the command's binding of its repository, in
/// which the tests' host runs what it is asked.
pub struct Here<'h, 's> {
    pub s: &'h Sluice<'s>,
    pub host: &'h dyn exec::Host,
    pub pulls: &'h dyn PullRequests,
    pub clock: &'h dyn Clock,
}

impl Here<'_, '_> {
    /// The repository, as its common git directory.
    pub fn repository(&self) -> Result<PathBuf> {
        Ok(PathBuf::from(self.host.repository()?))
    }
}

/// What a session's or a preview's wait for a slot is told next.
pub enum Holds {
    /// It waits, for this.
    Waiting(Why),
    /// The room is its: the part its run starts with, which holds the cost
    /// the room held for it.
    Held(Part),
}

/// A subscription to the host process, while it lives.
pub trait Subscription {
    /// Whether the host process passes only when asked: its follower asks
    /// a pass at each of its ticks.
    fn asked_only(&self) -> bool;
    /// Send an `add` or a `remove` line.
    fn say(&mut self, ask: &SubscriptionAsk) -> Result<()>;
    /// The next line, waiting up to `wait`; `None` where none came. An
    /// error where the host process ended under it.
    fn next(&mut self, wait: Duration) -> Result<Option<SubscriptionLine>>;
}

/// A session's or a preview's ask for room, while it lives: one wait in the
/// host's line, from the ask until its run has started or its command ends.
/// Its asker keeps it past the part it holds, and asks it again where the
/// run's start is refused, so the run waits where it stood in the line; its
/// wait is let go when it drops.
pub trait Holding {
    /// What it is told next, waiting up to `wait`; `None` where nothing
    /// changed. Asked after it held a part, that part given back, it waits
    /// again. An error where the host process ended under it.
    fn next(&mut self, wait: Duration) -> Result<Option<Holds>>;
}

/// The requests a command makes of the host process, as it asks them.
pub trait HostProcess: Send + Sync {
    /// Whether the host process passes only when asked: a follower asks a
    /// pass at each of its ticks.
    fn asked_only(&self) -> bool;

    /// List the repository in the host's index where it is not there and
    /// has sluice.
    fn note(&self, here: &Here<'_, '_>) -> Result<()>;

    /// The repository has work: the host process, started where none
    /// answers, holds it and passes it at once.
    fn serve(&self, here: &Here<'_, '_>) -> Result<()>;

    /// The host process, started where none answers, which holds every
    /// repository in its index with work in play.
    fn reach(&self, here: &Here<'_, '_>) -> Result<()>;

    /// One round of `branch`: `{document, said, line}`.
    fn step(&self, here: &Here<'_, '_>, branch: &str) -> Result<serde_json::Value>;

    /// A pass of the repository now, once it ends.
    fn pass(&self, here: &Here<'_, '_>) -> Result<Report>;

    /// A reading of the repository, once one is current, or with `afresh`
    /// once one begun after the ask ends, the host process started where
    /// none answers.
    fn read(&self, here: &Here<'_, '_>, afresh: bool) -> Result<Reading>;

    /// Ask for a session's or a preview's room, as `ask` says it.
    fn hold<'a>(&'a self, here: &Here<'a, '_>, ask: &PartAsk) -> Result<Box<dyn Holding + 'a>>;

    /// The process that answers now and its room; `None` where none
    /// answers, and nothing is started.
    fn room(&self, here: &Here<'_, '_>) -> Result<Option<(Named, RoomView)>>;

    /// A subscription of `folders`, the host process started where none
    /// answers. `here` is the binding a test's host process reads in; the
    /// socket's takes none.
    fn subscribe<'a>(
        &'a self,
        here: Option<&'a Here<'a, 'a>>,
        folders: Vec<Added>,
    ) -> Result<Box<dyn Subscription + 'a>>;

    /// A wait's step of `ask`, from the folder `folder`. `here` as for
    /// [`HostProcess::subscribe`].
    fn wait(
        &self,
        here: Option<&Here<'_, '_>>,
        folder: &Path,
        ask: &super::protocol::WaitAsk,
    ) -> Result<super::protocol::WaitStep>;

    /// A pass of `repository` now, at the asker's time on `clock`, once it
    /// ends: a follower's ask at its tick where passes are taken only when
    /// asked. `here` as for [`HostProcess::subscribe`].
    fn pass_of(
        &self,
        here: Option<&Here<'_, '_>>,
        repository: &Path,
        clock: &dyn sluice_core::Clock,
    ) -> Result<Report>;

    /// What each of `tasks` measured in its last results on `branch` that
    /// this host ran: read in place from the results the binding reads,
    /// where the host process is the test's own or this one; the socket's
    /// asks the host process's index.
    fn measured(
        &self,
        here: &Here<'_, '_>,
        branch: &str,
        tasks: &std::collections::BTreeSet<String>,
    ) -> Result<std::collections::BTreeMap<String, super::results::Measured>> {
        let mut ask = sluice_seams::ResultAsk::default();
        ask.tasks = tasks.clone();
        let lines = sluice_core::records::parse_lines::<sluice_core::records::ResultLine>(
            &here.s.seams().state.results_for(branch, &ask)?,
        )?;
        Ok(super::results::measured_from(lines, branch, tasks))
    }
}

/// The host process reached through its socket: the binding's.
#[derive(Default)]
pub struct Socketed {
    client: std::sync::OnceLock<Result<Client, String>>,
    /// Whether the process last followed passes only when asked, as its
    /// `hello` said.
    mode: std::sync::Mutex<Option<bool>>,
}

impl Socketed {
    /// The host process `client` reaches, in place of this command's own
    /// ([`Client::host`]): a test's state folder, or the client a command
    /// already holds.
    pub fn over(client: Client) -> Socketed {
        let socketed = Socketed::default();
        let _ = socketed.client.set(Ok(client));
        socketed
    }

    fn client(&self) -> Result<&Client> {
        self.client
            .get_or_init(|| Client::host().map_err(|e| format!("{e:#}")))
            .as_ref()
            .map_err(|e| anyhow!("{e}"))
    }
}

impl HostProcess for Socketed {
    /// As the process this command last followed said of itself, else as
    /// the environment of its client says.
    fn asked_only(&self) -> bool {
        let mode = *self.mode.locked();
        mode.unwrap_or_else(|| match self.client() {
            Ok(c) => super::asked_only_in(c.env()),
            Err(_) => super::asked_only(),
        })
    }

    fn note(&self, here: &Here<'_, '_>) -> Result<()> {
        let repository = here.repository()?;
        let index = self.client()?.paths().index();
        if index.list()?.contains(&repository) {
            return Ok(());
        }
        if has_sluice(here)? {
            index.note(&repository)?;
        }
        Ok(())
    }

    fn serve(&self, here: &Here<'_, '_>) -> Result<()> {
        self.client()?.serve(&here.repository()?)
    }

    fn reach(&self, _: &Here<'_, '_>) -> Result<()> {
        self.client()?.reach().map(drop)
    }

    /// `sluice step` names its folder, which `sluice host` resolves.
    fn step(&self, _: &Here<'_, '_>, branch: &str) -> Result<serde_json::Value> {
        self.client()?.step(&crate::caller::folder()?, branch)
    }

    fn pass(&self, here: &Here<'_, '_>) -> Result<Report> {
        self.client()?
            .pass(&crate::caller::folder()?, Some(here.clock.now()))
    }

    /// A command reads through `sluice host`'s reads, never a reading of
    /// its own.
    fn read(&self, _: &Here<'_, '_>, _: bool) -> Result<Reading> {
        Err(anyhow!("a read is asked of sluice's host process"))
    }

    fn measured(
        &self,
        here: &Here<'_, '_>,
        branch: &str,
        tasks: &std::collections::BTreeSet<String>,
    ) -> Result<std::collections::BTreeMap<String, super::results::Measured>> {
        self.client()?.measured(&here.repository()?, branch, tasks)
    }

    /// A session's or a preview's slot is held in `sluice host`, which
    /// runs its command: a command asks none.
    fn hold<'a>(&'a self, _: &Here<'a, '_>, _: &PartAsk) -> Result<Box<dyn Holding + 'a>> {
        Err(anyhow!(
            "a session's slot is held in sluice's host process, which runs its command"
        ))
    }

    /// `sluice host` renders the room with each read: a command asks it for
    /// none of its own.
    fn room(&self, _: &Here<'_, '_>) -> Result<Option<(Named, RoomView)>> {
        Ok(None)
    }

    fn subscribe<'a>(
        &'a self,
        _: Option<&'a Here<'a, 'a>>,
        folders: Vec<Added>,
    ) -> Result<Box<dyn Subscription + 'a>> {
        let c = self.client()?.subscribe(folders)?;
        *self.mode.locked() = Some(c.named.asked_only);
        Ok(Box::new(Subscribed(c)))
    }

    fn pass_of(
        &self,
        _: Option<&Here<'_, '_>>,
        repository: &Path,
        clock: &dyn sluice_core::Clock,
    ) -> Result<Report> {
        self.client()?.pass(repository, Some(clock.now()))
    }

    fn wait(
        &self,
        _: Option<&Here<'_, '_>>,
        folder: &Path,
        ask: &super::protocol::WaitAsk,
    ) -> Result<super::protocol::WaitStep> {
        // The worktree as `sluice host` finds it, from its own folder.
        let ask = super::protocol::WaitAsk {
            worktree: ask
                .worktree
                .as_ref()
                .map(|w| folder.join(w).display().to_string()),
            ..ask.clone()
        };
        self.client()?.wait(folder, &ask)
    }
}

/// A subscription on the host process's socket.
struct Subscribed(Connection);

impl Subscription for Subscribed {
    fn asked_only(&self) -> bool {
        self.0.named.asked_only
    }

    fn say(&mut self, ask: &SubscriptionAsk) -> Result<()> {
        self.0.say(ask)
    }

    fn next(&mut self, wait: Duration) -> Result<Option<SubscriptionLine>> {
        match self.0.line(Some(wait))? {
            Some(SubscriptionLine::Error(words)) => Err(anyhow!("{words}")),
            line => Ok(line),
        }
    }
}

/// Whether the repository `here` binds has sluice, records or a policy at a
/// revision the host holds, read with no process started.
pub fn has_sluice(here: &Here<'_, '_>) -> Result<bool> {
    if !here.s.seams().state.branches()?.is_empty() {
        return Ok(true);
    }
    let tips = here.host.tips()?;
    here.host.holds_policy(&tips)
}

/// Tell the host process the repository `here` binds has work, starting it
/// where none answers. One that cannot be reached is said on stderr, and
/// the command's own work stands: the next command of sluice's that finds
/// work in play starts it.
pub fn serve(here: &Here<'_, '_>) {
    if let Err(e) = here.host.host_process().serve(here) {
        crate::telemetry::warn(&format!(
            "sluice: warning: sluice's host process could not be reached, so nothing moves the queue until a command of sluice's starts it: {e:#}"
        ));
    }
}

/// List the repository `here` binds in the host's index where it has
/// sluice. One that cannot be listed is passed over.
pub fn note(here: &Here<'_, '_>) {
    let _ = here.host.host_process().note(here);
}

/// The reading of the repository `here` binds that `sluice host` answers
/// a read with, current within its tick. One that did not come within the
/// round's retry bound and a tick is said on stderr, with when `sluice
/// host` last read the repository, and the read is answered from the
/// records as the host holds them all the same. A current reading whose
/// ask a remote refused says so in the remote's words, the records read as
/// last fetched. With `afresh`, the reading is one begun after the ask.
pub fn read(here: &Here<'_, '_>, afresh: bool) -> Option<Reading> {
    let read = here.host.host_process().read(here, afresh);
    if let Some(words) = read_said(&read) {
        crate::telemetry::warn(&words);
    }
    read.ok()
}

/// What a read says on stderr of the reading `read` it was answered with
/// ([`read`]): the remote's refusal of a current reading; of one that is
/// not current, when `sluice host` last read the repository; of none,
/// why; `None` where it says nothing.
fn read_said(read: &Result<Reading>) -> Option<String> {
    match read {
        Ok(r) if r.current => r.refused.as_ref().map(|words| {
            format!(
                "sluice: warning: sluice's host process could not read the repository's remote, so this reads it as last fetched: {words}"
            )
        }),
        Ok(r) => {
            let when = match &r.ended {
                Some(at) => format!("last read it at {at}"),
                None => "has not read it yet".to_string(),
            };
            Some(format!(
                "sluice: warning: sluice's host process {when}; this reads the repository as the host holds it"
            ))
        }
        Err(e) => Some(format!(
            "sluice: warning: sluice's host process could not be reached; this reads the repository as the host holds it: {e:#}"
        )),
    }
}

/// The host process as its own repositories' tasks ask it: its room, read
/// in place, and nothing else, since nothing in it asks its own socket.
pub struct Inside {
    pub room: super::room::Shared,
    pub named: Named,
}

impl HostProcess for Inside {
    fn asked_only(&self) -> bool {
        self.named.asked_only
    }

    fn note(&self, _: &Here<'_, '_>) -> Result<()> {
        Ok(())
    }

    fn serve(&self, _: &Here<'_, '_>) -> Result<()> {
        Ok(())
    }

    fn reach(&self, _: &Here<'_, '_>) -> Result<()> {
        Ok(())
    }

    fn step(&self, _: &Here<'_, '_>, _: &str) -> Result<serde_json::Value> {
        Err(anyhow!(
            "a step is asked of the host process, not from within it"
        ))
    }

    fn pass(&self, _: &Here<'_, '_>) -> Result<Report> {
        Err(anyhow!(
            "a pass is asked of the host process, not from within it"
        ))
    }

    fn read(&self, _: &Here<'_, '_>, _: bool) -> Result<Reading> {
        Err(anyhow!(
            "a reading is asked of the host process, not from within it"
        ))
    }

    fn hold<'a>(&'a self, _: &Here<'a, '_>, _: &PartAsk) -> Result<Box<dyn Holding + 'a>> {
        Err(anyhow!(
            "a session's room is asked of the host process, not from within it"
        ))
    }

    fn room(&self, _: &Here<'_, '_>) -> Result<Option<(Named, RoomView)>> {
        Ok(Some((self.named.clone(), super::view_of(&self.room)?)))
    }

    fn subscribe<'a>(
        &'a self,
        _: Option<&'a Here<'a, 'a>>,
        _: Vec<Added>,
    ) -> Result<Box<dyn Subscription + 'a>> {
        Err(anyhow!("the host process subscribes to nothing of its own"))
    }

    fn pass_of(
        &self,
        _: Option<&Here<'_, '_>>,
        _: &Path,
        _: &dyn sluice_core::Clock,
    ) -> Result<Report> {
        Err(anyhow!(
            "a pass is asked of the host process, not from within it"
        ))
    }

    fn wait(
        &self,
        _: Option<&Here<'_, '_>>,
        _: &Path,
        _: &super::protocol::WaitAsk,
    ) -> Result<super::protocol::WaitStep> {
        Err(anyhow!(
            "a wait is asked of the host process, not from within it"
        ))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn reading(current: bool, ended: Option<&str>, refused: Option<&str>) -> Reading {
        Reading {
            current,
            ended: ended.map(str::to_string),
            refused: refused.map(str::to_string),
            looked: false,
            stale: Default::default(),
        }
    }

    /// A read whose reading did not come within its bound is answered all
    /// the same, and says when `sluice host` last read the repository, or
    /// that it has not; a current reading says nothing but a remote's
    /// refusal, in the remote's words; a host process that could not be
    /// reached is said with why.
    #[test]
    fn a_read_says_when_the_host_process_last_read_the_repository() {
        let late = read_said(&Ok(reading(false, Some("2026-12-02T10:00:00Z"), None))).unwrap();
        assert!(
            late.contains("sluice's host process last read it at 2026-12-02T10:00:00Z")
                && late.contains("reads the repository as the host holds it"),
            "{late}"
        );
        let never = read_said(&Ok(reading(false, None, None))).unwrap();
        assert!(never.contains("has not read it yet"), "{never}");
        assert_eq!(read_said(&Ok(reading(true, Some("now"), None))), None);
        let refused = read_said(&Ok(reading(true, Some("now"), Some("origin: 503")))).unwrap();
        assert!(
            refused.ends_with("as last fetched: origin: 503"),
            "{refused}"
        );
        let unreached = read_said(&Err(anyhow!("connecting: refused"))).unwrap();
        assert!(
            unreached.contains("could not be reached") && unreached.contains("connecting: refused")
        );
    }
}
