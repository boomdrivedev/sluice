//! The branch seam's `pushed refs` profile: a branch whose shared copy lives
//! on the git remote its policy's `remote` names. Only an act asks the
//! remote, through the repository's one fetcher ([`super::fetches`]): one
//! fetch of every branch and of sluice's records, submitted heads,
//! combinations, signed runs, hosts' signs of life and leads, which every ask
//! within the floor of its start joins
//! (`sluice-host-alone-fetches-and-only-when-an-act-asks@34b95f7bcec1`).
//! Every other read reads the remote-tracking refs as the last ask left
//! them, with no fetch. An act that needs one ref the ask does not bring,
//! a pull request's head or one combination by its own ref, fetches that
//! ref alone, at once. A landing is a push leased on the revision the
//! combination was formed on
//! (`a-landing-moves-the-branch-only-from-the-revision-it-expects`), which
//! moves the branch's lead ref with it ([`super::lead_ref`]); a push
//! the remote refused or answered at the ref fetches that branch alone, at
//! once and outside the floor, as the write's own. Forming and committing
//! stay local refs: every object is on this host.
//!
//! A fetch writes only the remote-tracking refs and sluice's fetched refs,
//! never the local branch, so the submit operation, which fetches the
//! branch, moves no branch
//! (`a-session-submits-a-head-and-never-moves-a-branch`). The local branch
//! is sluice's copy of the remote's: a landing's push leaves it, and only a
//! round levels it
//! (`a-remote-branchs-host-ref-is-a-copy-sluice-levels-and-never-reads`).
//! The git command fetches and pushes, carrying the host's credential
//! helpers and SSH setup, or, where sluice has an [`Identity`] on the
//! remote's forge, that identity's credentials alone. Every call it makes to
//! the remote runs under the retry policy, which tries again what the remote
//! never judged, a refused credential bought afresh, and never a push the
//! remote answered (`every-call-to-a-remote-runs-under-one-retry-policy`,
//! `a-push-is-tried-again-only-with-its-first-lease`). One fetch at a time
//! holds the repository's fetch lock, and a process that fetch's git runs,
//! the `reference-transaction` hook above all, fetches nothing and waits on
//! no lock of its ancestor's. No try outlasts the policy's limit for one:
//! git is ended with everything it started, and a fetch's lock goes with it.
//!
//! The remote's address is read as the host's configuration holds it when
//! each call begins, never kept from the profile's opening: a driver that
//! runs for days reaches a remote pointed elsewhere since, as at a
//! repository renamed on its forge, at its next call.
//!
//! A landing commit names whoever pushes it, read as the commit is written:
//! the author the identity names through its own interface, where sluice
//! reaches the remote as one, and `sluice <sluice@localhost>` where it reaches
//! it with the host's own credentials. An author the identity cannot give is
//! the commit's failure, and nothing is written. A combination is written as
//! sluice on every host, so one combination forms one commit wherever it is
//! formed (`a-candidate-is-its-head-merged-onto-its-revision`).

use std::fs::TryLockError;
use std::path::{Path, PathBuf};
use std::process::{Command, Output, Stdio};
use std::sync::Arc;
use std::time::{Duration, Instant};

use anyhow::{bail, Context, Result};
use sluice_seams::{
    read_refused, Branch, Formed, Holder, HostCopy, Landed, LandingCommit, Merges, Moved, Over,
    PushUnanswered, ReadRefused, Rev, Taken,
};
use weir_bounded::span;

use super::fetches::CopyOf;
use super::lead_ref::{Answer, LeadRefs, Remote, Step};
use super::local_refs::LocalRefs;
use super::repository_address::{asked_once, Does, SshHost, Way};
use crate::identity::{
    withheld, Author, Credentials, Identity, ASKED_VAR, PASSWORD_VAR, USERNAME_VAR,
};
use crate::retry::{Failed, Judged, Kind, Policy};
use crate::signing::address::Address;

mod transport;
pub use transport::{Call, Git, Reach, Reached, Speaking, Transport, Tried};

#[cfg(test)]
pub(crate) mod fake;

pub struct PushedRefs {
    local: LocalRefs,
    remote: String,
    /// sluice's identity, where it has one, and the helper command that
    /// gives git its credentials.
    identity: Option<(Arc<dyn Identity>, String)>,
    policy: Arc<Policy>,
    /// The way to the remote: git, or a unit test's fake.
    transport: Arc<dyn Transport>,
    /// The user's own directory, which keeps the hold of each remote host
    /// for every sluice host process of the user, where the binding names
    /// it ([`super::fetches::UserDir`]).
    user: Option<super::fetches::UserDir>,
}

/// Which copy of the remote an ask takes.
enum Asks {
    /// One within the floor ([`super::fetches::Fetcher::ask`]).
    Now,
    /// One younger than this ([`super::fetches::Fetcher::ask_older`]).
    Older(Duration),
    /// One that this process made ([`super::fetches::Fetcher::ask_first`]).
    First,
}

/// sluice's identity on the remote as one call reaches it: the URL its
/// git reaches the remote by, read from the remote's address when the call
/// began, and the helper command that gives git its credentials.
struct Speaker<'a> {
    identity: &'a dyn Identity,
    url: String,
    helper: &'a str,
}

impl PushedRefs {
    /// The repository holding `path`, whose branches live on `remote`,
    /// reached with the host's own credentials under a command's retry
    /// policy, its git run through `programs`. Refused when the repository
    /// has no remote of that name.
    pub fn open(path: &Path, remote: &str, programs: crate::programs::Programs) -> Result<Self> {
        PushedRefs::open_as(path, remote, None, Arc::new(Policy::command()), programs)
    }

    /// As [`PushedRefs::open`], reaching the remote as `identity` where it
    /// has one on the remote's forge, each call under `policy`; `program`
    /// is the `sluice` executable git runs as its credential helper, and
    /// git runs through `programs`.
    pub fn open_as(
        path: &Path,
        remote: &str,
        identity: Option<(Arc<dyn Identity>, PathBuf)>,
        policy: Arc<Policy>,
        programs: crate::programs::Programs,
    ) -> Result<Self> {
        let git = Arc::new(Git(programs.clone()));
        PushedRefs::open_through(path, remote, identity, policy, git, programs)
    }

    /// As [`PushedRefs::open_as`], reaching the remote through `transport`:
    /// git, or a unit test's fake; its local git runs through `programs`.
    pub(crate) fn open_through(
        path: &Path,
        remote: &str,
        identity: Option<(Arc<dyn Identity>, PathBuf)>,
        policy: Arc<Policy>,
        transport: Arc<dyn Transport>,
        programs: crate::programs::Programs,
    ) -> Result<Self> {
        PushedRefs::over(
            LocalRefs::open(path)?.running(programs),
            remote,
            identity,
            policy,
            transport,
        )
    }

    /// As [`PushedRefs::open_through`], over `local`, a repository already
    /// opened, so its binding opens the object store once.
    pub(crate) fn over(
        local: LocalRefs,
        remote: &str,
        identity: Option<(Arc<dyn Identity>, PathBuf)>,
        policy: Arc<Policy>,
        transport: Arc<dyn Transport>,
    ) -> Result<Self> {
        if !local.remotes()?.iter().any(|n| n == remote) {
            bail!("the policy names the remote {remote:?}, which this repository does not have");
        }
        Ok(PushedRefs {
            local,
            remote: remote.into(),
            identity: identity
                .map(|(identity, program)| (identity, format!("!{} credential", quoted(&program)))),
            policy,
            transport,
            user: None,
        })
    }

    /// The same profile, its reads of the remote held, with every
    /// repository on the remote's host, while a hold of that host stands in
    /// `user`, the user's own directory, and its fetches holding it after
    /// the host refuses their sign-in or their rate
    /// (`sluice-host-alone-fetches-and-only-when-an-act-asks@34b95f7bcec1`,
    /// item 4).
    pub(crate) fn sharing(self, user: Option<super::fetches::UserDir>) -> Self {
        PushedRefs { user, ..self }
    }

    /// The remote host of the remote's address as the host's configuration
    /// holds it now, and the holds of the user's own directory, where both
    /// are: what an ask and each try of a read are held under.
    fn held_under(&self) -> Result<Option<(String, super::fetches::Holds)>> {
        let Some(user) = &self.user else {
            return Ok(None);
        };
        let host = super::fetches::remote_host(&self.local.remote_url(&self.remote)?);
        Ok(host.and_then(|host| Some((host, user.holds()?))))
    }

    /// The repository's git directory.
    pub fn git_dir(&self) -> &Path {
        self.local.git_dir()
    }

    /// The remote's name.
    pub fn remote(&self) -> &str {
        &self.remote
    }

    /// An act's ask of the remote
    /// (`sluice-host-alone-fetches-and-only-when-an-act-asks@6356e2d574f7`):
    /// one fetch of every branch and of sluice's records, submitted
    /// heads, combinations, signed runs and hosts' signs of life on it
    /// ([`ASKED`]), each replacing what was last fetched and pruned of
    /// what the remote lost. The repository's one fetcher makes it, and
    /// answers an ask while it is under way, or within the floor after it
    /// began, with its answer, and an ask in the wait after a refusal with
    /// that refusal ([`super::fetches`]); while the remote's host is held
    /// after it refused a fetch of any repository's for the sign-in or the
    /// rate, an ask makes no call and gets that refusal, naming the host
    /// and when the hold ends. A refusal is a [`ReadRefused`], and
    /// everything reads as the last answered ask left it. A fetch with
    /// refspecs of its own sets no `refs/remotes/<remote>/HEAD`, so where
    /// that ref is unset the ask reads the remote's HEAD too, one time in
    /// each hour at most ([`PushedRefs::set_head`]).
    pub fn ask(&self) -> Result<()> {
        self.ask_as(Asks::Now)
    }

    /// The ask of a round that waits on another host or system: as
    /// [`PushedRefs::ask`], but no call where the last answered one began
    /// within `age` ([`super::fetches::Fetcher::ask_older`]).
    pub fn ask_older(&self, age: std::time::Duration) -> Result<()> {
        self.ask_as(Asks::Older(age))
    }

    fn ask_as(&self, asks: Asks) -> Result<()> {
        let fetcher = super::fetches::of(&self.local.common_dir()?, &self.remote);
        let held = self.held_under()?;
        let on = held
            .as_ref()
            .map(|(host, holds)| super::fetches::OnHost { host, holds });
        let call = || {
            let specs = asked(&self.remote);
            let specs: Vec<&str> = specs.iter().map(String::as_str).collect();
            self.fetch_specs(ASKED_NAMED, &specs, true)?;
            self.set_head(&fetcher);
            Ok(())
        };
        match asks {
            Asks::Now => fetcher.ask(on, call),
            Asks::Older(age) => fetcher.ask_older(age, on, call),
            Asks::First => fetcher.ask_first(on, call),
        }
    }

    /// Where `refs/remotes/<remote>/HEAD` is unset and `fetcher` has read
    /// no HEAD of the remote within the hour, the remote's HEAD read with
    /// `git ls-remote --symref`, and the ref pointed at the branch it names,
    /// as `git remote set-head` points it, so a reader finds the remote's
    /// default branch with no call. A read that fails is logged, and fails
    /// no ask.
    fn set_head(&self, fetcher: &super::fetches::Fetcher) {
        let name = format!("refs/remotes/{}/HEAD", self.remote);
        if self.local.has_ref(&name).unwrap_or(true) || !fetcher.head_due() {
            return;
        }
        let set = self.remote_git(Call::Head).and_then(|out| {
            if !out.status.success() {
                bail!("{}", String::from_utf8_lossy(&out.stderr).trim());
            }
            let said = String::from_utf8_lossy(&out.stdout);
            let branch = said.lines().find_map(|l| {
                l.strip_prefix("ref: refs/heads/")?
                    .strip_suffix("\tHEAD")
                    .map(str::to_string)
            });
            match branch {
                Some(b) => self.local.write_symbolic(&name, &self.tracking(&b)),
                None => Ok(()),
            }
        });
        if let Err(e) = set {
            tracing::warn!("reading {}'s HEAD to set {name} failed: {e:#}", self.remote);
        }
    }

    /// The refusal of the last ask, while it stands: in the remote's words
    /// where the remote refused it, and in sluice's own where it failed
    /// for a cause of sluice's.
    pub fn refusal(&self) -> Option<ReadRefused> {
        let common = self.local.common_dir().ok()?;
        let refused = super::fetches::of(&common, &self.remote).refusal()?;
        Some(refused.read(&self.remote, ASKED_NAMED))
    }

    /// The refusal an ask now gets with no call, as [`PushedRefs::refusal`]
    /// gives it, while the wait after it stands; or else, while the
    /// remote's host is held, the hold's refusal, as [`PushedRefs::ask`]
    /// gets it.
    pub fn holds_back(&self) -> Option<ReadRefused> {
        let common = self.local.common_dir().ok()?;
        let held = self.held_under().ok().flatten();
        let on = held
            .as_ref()
            .map(|(host, holds)| super::fetches::OnHost { host, holds });
        let refused = super::fetches::of(&common, &self.remote).holds_back(on)?;
        Some(refused.read(&self.remote, ASKED_NAMED))
    }

    /// The identity sluice reaches the remote as at its address now;
    /// `None` for the host's own credentials.
    pub fn identity(&self) -> Result<Option<String>> {
        Ok(self.speaker()?.map(|s| s.identity.name()))
    }

    /// Who a commit pushed to the remote at its address now names as its
    /// author and committer: the identity's author where sluice reaches the
    /// remote as one, else [`Author::sluice`]. The identity's failure to give
    /// one is this one's.
    pub fn author(&self) -> Result<Author> {
        match self.speaker()? {
            Some(s) => s.identity.author(&s.url),
            None => Ok(Author::sluice()),
        }
    }

    /// sluice's identity on the remote at its address as the host's
    /// configuration holds it now, read with no process: `None` for the
    /// host's own credentials, or a remote on no forge the identity is on.
    fn speaker(&self) -> Result<Option<Speaker<'_>>> {
        match &self.identity {
            Some(_) => Ok(self.speaker_at(&self.local.remote_url(&self.remote)?)),
            None => Ok(None),
        }
    }

    /// As [`PushedRefs::speaker`], for a remote whose address is `url`.
    fn speaker_at(&self, url: &str) -> Option<Speaker<'_>> {
        let (identity, helper) = self.identity.as_ref()?;
        identity.url(url).map(|url| Speaker {
            identity: identity.as_ref(),
            url,
            helper,
        })
    }

    /// The address of the repository that the remote is, for the results of
    /// its branches: `None` where it has none, such as at a path. Refused
    /// where a fetch or a push of sluice's goes to another repository by git's
    /// settings as they are now ([`Way::repository`]). From then on no push
    /// goes to one either.
    pub fn repository(&self) -> Result<Option<Address>> {
        self.fetcher()?.mark_signed();
        let settings = self.transport.settings(self.local.git_dir())?;
        let ssh = |host: &SshHost| self.transport.ssh(&settings, host);
        let ssh = asked_once(&ssh);
        let speaker = self.speaker_at(&settings.configured(&self.remote)?);
        let identity = speaker.as_ref().map(|s| s.url.as_str());
        let way = |does| Way::of(&settings, &self.remote, does, identity);
        let pushes = way(Does::Push)?.repository(&ssh)?;
        let fetches = way(Does::Fetch)?.repository(&ssh)?;
        if pushes != fetches {
            let said = |at: &Option<Address>| match at {
                Some(at) => at.to_string(),
                None => "a repository with no address".into(),
            };
            bail!(
                "git fetches {} from {} and pushes it to {}. sluice cannot take the two for one \
                 repository, so this computer signs no result of it and counts none",
                self.remote,
                said(&fetches),
                said(&pushes)
            );
        }
        Ok(fetches)
    }

    /// Refused where the copy here is of another repository than the
    /// remote's, by a fetch that git's settings sent there. This process knows
    /// that of its own fetches alone, so where no whole one ended since it
    /// started, one is made `first`, or, for a read, which fetches nothing,
    /// the copy is taken as it is.
    pub fn fetched_here(&self, first: bool) -> Result<()> {
        if first {
            self.ask_as(Asks::First)?;
        }
        match self.fetcher()?.copy_of() {
            CopyOf::Elsewhere(why) => {
                bail!("the last fetch is not known to be of this repository: {why}")
            }
            CopyOf::Unread if first => bail!(
                "no whole fetch of {} ended since sluice started, so this computer signs no \
                 result of it and counts none until one does",
                self.remote
            ),
            CopyOf::Unread | CopyOf::Own => Ok(()),
        }
    }

    fn fetcher(&self) -> Result<Arc<super::fetches::Fetcher>> {
        Ok(super::fetches::of(&self.local.common_dir()?, &self.remote))
    }

    /// A read of the remote, `call`: a fetch or a listing. With an identity, the user's credential helpers
    /// are cleared for this call alone and sluice's is named in their
    /// place, given the credentials in this call's environment; nothing is
    /// written to a git config, so no other git finds them.
    ///
    /// The read runs under the retry policy, tried again whatever failed but
    /// the remote's answer, on credentials made afresh after the remote
    /// refused them, since a forge may refuse ones it has just given
    /// (`every-call-to-a-remote-runs-under-one-retry-policy`). A refusal
    /// that stands has what each refused credential was added to git's
    /// words, for whoever reports the failure.
    pub(crate) fn remote_git(&self, call: Call<'_>) -> Result<Output> {
        let called = self.call(Kind::Read, call)?;
        Ok(match called.note {
            Some(note) => told(called.out, &note),
            None => called.out,
        })
    }

    /// `call` to the remote, a call of `kind`, through the profile's way to
    /// it, under the retry policy: its last try's output, what each
    /// credential the remote refused was, apart from git's words (sluice's,
    /// never the remote's), and how the last try stands when it failed. A try
    /// after a credential the remote refused carries one made afresh. The
    /// remote is reached where its address was when the call began, and the
    /// same arguments go every time, so a push keeps its target, its refspec
    /// and its lease (`a-push-is-tried-again-only-with-its-first-lease`).
    fn call(&self, kind: Kind, call: Call<'_>) -> Result<Called> {
        let fetch = matches!(call, Call::Fetch { .. });
        if fetch && self.under_own_fetch()? {
            tracing::debug!(
                "a fetch of sluice's own holds this repository's fetch lock above this process, \
                 so nothing is fetched and its refs are read as they stand"
            );
            return Ok(Called {
                out: fetched_nothing(),
                note: None,
                judged: None,
            });
        }
        // Where the call goes is worked out here, once, and git is given it.
        let settings = self.transport.settings(self.local.git_dir())?;
        let speaker = self.speaker_at(&settings.configured(&self.remote)?);
        let identity = speaker.as_ref().map(|s| s.url.as_str());
        let way = Way::of(&settings, &self.remote, call.does(), identity)?;
        let fetcher = self.fetcher()?;
        let went = match fetch || fetcher.is_signed() {
            true => way.repository(&|host| self.transport.ssh(&settings, host)),
            false => Ok(None),
        };
        // A fetch that goes elsewhere is kept as one, and what it brings
        // counts for no signed result; any other call is not made.
        let elsewhere = match went {
            Ok(_) => None,
            Err(why) if fetch => Some(format!("{why:#}")),
            Err(why) => return Err(why),
        };
        let remote = speaker.as_ref().map_or(self.remote.as_str(), |s| &s.url);
        let words = call.line(remote);
        let line: Vec<&str> = words.iter().map(String::as_str).collect();
        let common = self.local.common_dir()?;
        // A read of the remote is held while a hold of its host stands,
        // and takes one of the host's slots for reads of a remote; a push
        // does neither, and a process that runs under a fetch of sluice's
        // own takes no slot, since that fetch holds one.
        let (held, slots) = match call {
            Call::Push { .. } | Call::Together { .. } => (None, None),
            Call::Fetch { .. } | Call::List { .. } | Call::Head => (
                self.held_under()?,
                match std::env::var_os(FETCH_HELD_VAR) {
                    Some(_) => None,
                    None => self.user.as_ref().and_then(super::fetches::UserDir::slots),
                },
            ),
        };
        let mut attempt = |_: &[&str], given: Option<&Credentials>| -> Result<Attempt> {
            // The hold first: one that stands fails the read in the
            // remote's words, with no process and no try again.
            if let Some(hold) = held.as_ref().and_then(|(host, holds)| holds.held(host)) {
                return Err(hold.refusal(&self.remote, &asked_of(&call)).into());
            }
            // One fetch at a time in this repository, held for the try
            // alone, never over a pause between tries, and named to its git,
            // so a sluice its git runs waits on no lock its ancestor holds;
            // and waited for no longer than a try may take: one held past it
            // is a try the remote never judged.
            let fetching = match fetch {
                true => match self.fetching()? {
                    Ok(held) => Some(held),
                    Err(held) => return Ok(Attempt::Held(Waited::Lock(held))),
                },
                false => None,
            };
            // Then a slot of the host's, held while its git runs, waited for
            // as long as a try may take: one found in none is a try the
            // remote never judged.
            let slot = match &slots {
                Some(slots) => match slots.take(self.policy.try_for())? {
                    Some(slot) => Some(slot),
                    None => return Ok(Attempt::Held(Waited::Slots(slots.dir().to_path_buf()))),
                },
                None => None,
            };
            let reach = Reach {
                git_dir: self.local.git_dir(),
                common_dir: &common,
                remote,
                way: &way,
                speaker: speaker.as_ref().zip(given).map(|(s, given)| Speaking {
                    helper: s.helper,
                    url: &s.url,
                    given,
                }),
                held: fetching.as_ref().map(|(_, path)| path.as_path()),
                limit: self.policy.try_for(),
            };
            let tried = self.transport.call(&reach, &call);
            drop((fetching, slot));
            tried.map(Attempt::Ran)
        };
        let called = calling(
            &self.policy,
            kind,
            &self.remote,
            speaker.as_ref(),
            &line,
            &mut attempt,
            &|s, out| self.unasked(s, out),
        );
        if fetch {
            let done = called.as_ref().is_ok_and(|c| c.out.status.success());
            let whole = done && matches!(call, Call::Fetch { prune: true, .. });
            fetcher.went(elsewhere, whole);
        }
        called
    }

    /// What a call as `s` that the remote refused was refused on, where git
    /// never asked sluice's helper for `s`'s credentials: none, git getting
    /// none from the helper, or a credential git sent of its own in their
    /// place, named where sluice can find it, in the address git reached the
    /// remote by once its configuration rewrote the speaker's. The remote's
    /// own words, before it, name whose it was where the remote does, as
    /// GitHub's `Permission to <repository> denied to <account>` does.
    fn unasked(&self, s: &Speaker, out: &Output) -> String {
        let who = s.identity.name();
        let err = String::from_utf8_lossy(&out.stderr);
        if err.contains("could not read Username") || err.contains("could not read Password") {
            return format!(
                "{} asked for credentials, and git got none from sluice's helper, `{}`, for {who}",
                self.remote,
                s.helper.trim_start_matches('!')
            );
        }
        let Reached {
            url: reached,
            header,
        } = self.transport.reached(self.local.git_dir(), &s.url);
        format!(
            "{} refused {}, which git sent in place of {who}'s credentials, never asking sluice for them",
            self.remote,
            own_credential(
                &reached,
                header,
                std::env::var_os("HOME").as_deref().map(Path::new)
            )
        )
    }

    /// The lock that makes one fetch at a time of this repository's, by any
    /// process: two at once race to write the refs a fetch writes here,
    /// sluice's under `refs/sluice-fetched/` and the remote-tracking refs,
    /// and the one that loses would read its own lock's words as the
    /// remote's refusal. The lock held, and its path, which the fetch's git
    /// is told. It is waited for as long as a try may take, and no longer:
    /// `Err` with the lock's path when another fetch held it all that time,
    /// which its own limit ends.
    fn fetching(&self) -> Result<std::result::Result<(std::fs::File, PathBuf), PathBuf>> {
        let path = self.fetch_lock()?;
        let file = std::fs::OpenOptions::new()
            .create(true)
            .truncate(false)
            .write(true)
            .open(&path)
            .with_context(|| format!("opening {}", path.display()))?;
        let until = Instant::now() + self.policy.try_for();
        loop {
            match file.try_lock() {
                Ok(()) => return Ok(Ok((file, path))),
                Err(TryLockError::WouldBlock) => {}
                Err(TryLockError::Error(e)) => {
                    return Err(e).with_context(|| format!("locking {}", path.display()))
                }
            }
            if Instant::now() >= until {
                return Ok(Err(path));
            }
            std::thread::sleep(Duration::from_millis(20));
        }
    }

    /// The repository's fetch lock, in its common git directory.
    fn fetch_lock(&self) -> Result<PathBuf> {
        Ok(self.local.common_dir()?.join(FETCH_LOCK))
    }

    /// Whether this process runs under a fetch of sluice's own of this
    /// repository, as the `reference-transaction` hook a fetch's git runs
    /// does, its packing of refs included: its environment names this
    /// repository's fetch lock, as sluice names it to the git of a fetch
    /// that holds it, and the lock is held. Such a process takes no fetch
    /// lock and fetches nothing, since the lock is its ancestor's and is
    /// let go only once it ends.
    fn under_own_fetch(&self) -> Result<bool> {
        let Some(named) = std::env::var_os(FETCH_HELD_VAR) else {
            return Ok(false);
        };
        let path = self.fetch_lock()?;
        if std::fs::canonicalize(&named).ok().as_deref() != Some(path.as_path()) {
            return Ok(false);
        }
        let file = match std::fs::OpenOptions::new().write(true).open(&path) {
            Ok(file) => file,
            Err(e) if e.kind() == std::io::ErrorKind::NotFound => return Ok(false),
            Err(e) => return Err(e).with_context(|| format!("opening {}", path.display())),
        };
        match file.try_lock() {
            Ok(()) => Ok(false),
            Err(std::fs::TryLockError::WouldBlock) => Ok(true),
            Err(std::fs::TryLockError::Error(e)) => {
                Err(e).with_context(|| format!("locking {}", path.display()))
            }
        }
    }

    /// Fetch `refspec`, whose source is `asked`, pruning what a pattern's
    /// destination holds that the remote lost where `prune` says so.
    /// `Ok(false)` when the remote has no such ref, or serves no such
    /// commit where `asked` is a commit's id; a fetch that fails otherwise
    /// is a [`ReadRefused`].
    pub(crate) fn fetch_spec(&self, asked: &str, refspec: &str, prune: bool) -> Result<bool> {
        self.fetch_specs(asked, &[refspec], prune)
    }

    /// [`PushedRefs::fetch_spec`] of every one of `refspecs`, in one fetch
    /// under the retry policy: `Ok(false)` when the remote has no ref one of
    /// them names exactly, or serves no commit one of them names by its id,
    /// which fetches none of them. A fetch the forge would not give sluice's
    /// identity a credential for is a [`ReadRefused`] in the forge's words,
    /// as one git was refused is.
    pub(crate) fn fetch_specs(&self, asked: &str, refspecs: &[&str], prune: bool) -> Result<bool> {
        let called = self
            .call(Kind::Read, Call::Fetch { refspecs, prune })
            .map_err(|e| match read_refused(&e) {
                // A hold of the remote's host, which names what it read.
                Some(held) => ReadRefused {
                    asked: asked.into(),
                    ..held.clone()
                }
                .into(),
                None => withheld_read(&self.remote, asked, e),
            });
        let Called { out, note, .. } = called?;
        if out.status.success() {
            return Ok(true);
        }
        let said = String::from_utf8_lossy(&out.stderr);
        if said.contains(NO_SUCH_REF) || NO_SUCH_COMMIT.iter().any(|w| said.contains(w)) {
            return Ok(false);
        }
        // A race lost to a fetch no lock held, a person's or an older
        // sluice's, as each try was: the remote refused nothing, and the
        // refs hold what that fetch brought.
        if lost_race(&said) {
            return Ok(true);
        }
        Err(ReadRefused {
            remote: self.remote.clone(),
            asked: asked.into(),
            said: said.trim_end().into(),
            note,
        }
        .into())
    }

    /// A push of `refspec` under the retry policy, setting the remote's ref
    /// `name` to `to`, or removing it when `to` is `None`, leased on `name`
    /// holding `lease`, an empty one its absence, where there is a lease. A
    /// push the remote never judged is tried again with the same refspec and
    /// lease (`a-push-is-tried-again-only-with-its-first-lease`). A push
    /// whose answer git did not read is never made again: `name` is read
    /// once, and the push is done when the remote holds `to`, or no `name`
    /// for a removal.
    pub(crate) fn push(
        &self,
        lease: Option<&str>,
        refspec: &str,
        name: &str,
        to: Option<&str>,
    ) -> Result<Pushed> {
        let lease = lease.map(|expected| (name, expected));
        let called = self.call(Kind::Push, Call::Push { refspec, lease })?;
        Ok(settled(&self.remote, called, name, to, || {
            self.on_remote(name)
        }))
    }

    /// The revision the remote's ref `name` holds, listed under the retry
    /// policy as a read; `None` when it has no such ref.
    fn on_remote(&self, name: &str) -> Result<Option<String>> {
        let mut listed = self.listed(name)?.into_iter();
        Ok(listed.find(|(r, _)| r == name).map(|(_, at)| at))
    }

    /// Each ref of the remote that `pattern` matches, by its name, with the
    /// revision it holds, listed under the retry policy as a read.
    pub(crate) fn listed(&self, pattern: &str) -> Result<Vec<(String, String)>> {
        let patterns = &[pattern];
        let out = self.remote_git(Call::List { patterns })?;
        if !out.status.success() {
            bail!(
                "listing {pattern} on {} failed: {}",
                self.remote,
                String::from_utf8_lossy(&out.stderr).trim()
            );
        }
        let said = String::from_utf8_lossy(&out.stdout);
        let refs = said.lines().filter_map(|l| l.split_once('\t'));
        Ok(refs.map(|(at, name)| (name.into(), at.into())).collect())
    }

    fn tracking(&self, branch: &str) -> String {
        format!("refs/remotes/{}/{branch}", self.remote)
    }

    /// Fetch `branch` alone into its remote-tracking ref, at once and
    /// outside the floor: the fetch of a push the remote refused at the
    /// ref, or answered for it, which is that write's own. `None` when the
    /// remote has no such branch, a [`ReadRefused`] when it cannot be
    /// read. An intake mark an older sluice left on the remote is fetched
    /// by nothing.
    fn fetch_alone(&self, branch: &str) -> Result<Option<Rev>> {
        let src = format!("refs/heads/{branch}");
        let spec = format!("+{src}:{}", self.tracking(branch));
        if !self.fetch_specs(&src, &[&spec], false)? {
            return Ok(None);
        }
        self.local.read_ref(&self.tracking(branch))
    }

    /// Fetch the remote's ref `src` into the local ref `dst`, which it
    /// replaces; `None` when the remote has no such ref, a [`ReadRefused`]
    /// when it cannot be read. Writes no branch.
    pub fn fetch_ref(&self, src: &str, dst: &str) -> Result<Option<Rev>> {
        if !self.fetch_spec(src, &format!("+{src}:{dst}"), false)? {
            return Ok(None);
        }
        self.local.read_ref(dst)
    }

    /// Fetch the commit `rev` by its id into the local ref `dst`, which it
    /// replaces, whichever of the remote's refs holds it; `None` when the
    /// remote serves no such commit, a [`ReadRefused`] when it cannot be
    /// read. Writes no branch.
    pub fn fetch_commit(&self, rev: &Rev, dst: &str) -> Result<Option<Rev>> {
        self.fetch_ref(rev.as_str(), dst)
    }

    /// A local ref's revision, `None` when there is none.
    pub fn read_ref(&self, name: &str) -> Result<Option<Rev>> {
        self.local.read_ref(name)
    }

    /// The repository, as gix reads its refs and objects.
    pub fn local(&self) -> &LocalRefs {
        &self.local
    }

    /// Set the remote's branch `branch` to `rev`: a session's own branch,
    /// which no policy protects, pushed for its pull request. With `lease`
    /// it is set only while the remote holds the branch there, or, where that
    /// is empty, holds no such branch, so no commit that arrived since is
    /// lost; with none, whatever it held.
    pub fn push_branch(&self, rev: &Rev, branch: &str, lease: Option<&Rev>) -> Result<()> {
        let name = format!("refs/heads/{branch}");
        let refspec = format!("+{rev}:{name}");
        self.push(lease.map(Rev::as_str), &refspec, &name, Some(rev.as_str()))?
            .made(branch, &self.remote, &name, rev)
    }
}

/// A read of `asked` on `remote` that failed with `e`: a [`ReadRefused`] in
/// the forge's words, with sluice's note beside them, where the forge gave
/// sluice's identity no credential for it, and `e` otherwise.
fn withheld_read(remote: &str, asked: &str, e: anyhow::Error) -> anyhow::Error {
    let Some(w) = withheld(&e) else { return e };
    ReadRefused {
        remote: remote.into(),
        asked: asked.into(),
        said: w.said.clone(),
        note: w.note.clone(),
    }
    .into()
}

/// What a read of the remote, `call`, asks for, as its refusal names it:
/// the sources of a fetch's refspecs, a listing's patterns, or `HEAD`.
fn asked_of(call: &Call<'_>) -> String {
    match call {
        Call::Fetch { refspecs, .. } => refspecs
            .iter()
            .map(|s| s.trim_start_matches('+').split(':').next().unwrap_or(s))
            .collect::<Vec<_>>()
            .join(", "),
        Call::List { patterns } => patterns.join(", "),
        Call::Head => "HEAD".into(),
        Call::Push { refspec, .. } => (*refspec).into(),
        Call::Together { steps } => steps
            .iter()
            .map(|s| s.name.as_str())
            .collect::<Vec<_>>()
            .join(", "),
    }
}

/// One try of a git call to the remote, as [`calling`] is told it.
enum Attempt {
    /// git ran: what it printed, whether its limit came first, and whether
    /// it asked sluice's helper for the speaker's credentials.
    Ran(Tried),
    /// The try found what it waits for held for as long as a try may
    /// take: a try the remote never judged.
    Held(Waited),
}

/// What a try found held for as long as a try may take.
enum Waited {
    /// Another fetch held the repository's fetch lock, at this path.
    Lock(PathBuf),
    /// Other reads of a remote held each of the host's slots, in this
    /// folder.
    Slots(PathBuf),
}

/// The tries of a git call to `remote` of `kind`, `line` its whole command
/// line, under `policy`
/// (`every-call-to-a-remote-runs-under-one-retry-policy`): each try is
/// `attempt` of the same line, given the speaker's credentials where there
/// is a speaker, ones made afresh after the remote refused the last that git
/// asked sluice's helper for; `unasked` says what the remote refused where
/// git never asked for them. Its last try's output, what each credential the
/// remote refused was, apart from git's words, and how the last try stands
/// when it failed. A fault of sluice's own, git not run or no credential
/// given, is its error, and no try follows it.
fn calling(
    policy: &Policy,
    kind: Kind,
    remote: &str,
    speaker: Option<&Speaker>,
    line: &[&str],
    attempt: &mut dyn FnMut(&[&str], Option<&Credentials>) -> Result<Attempt>,
    unasked: &dyn Fn(&Speaker, &Output) -> String,
) -> Result<Called> {
    // Why sluice could not make a try: git not run, or no credential.
    let mut fault = None;
    let mut unrenewed = None;
    let mut refused: Vec<String> = Vec::new();
    // The password of the credentials the remote refused last, which a
    // renewal replaces.
    let mut refused_password = String::new();
    // What the remote refused where git never asked for the speaker's
    // credentials.
    let mut refused_unasked = None;
    let mut last = None;
    // Set while the last try found the fetch lock held past its limit.
    let mut waited = None;
    let ran = policy.run(kind, |t| {
        let given = match speaker {
            None => None,
            Some(s) if t.renew() => match s.identity.renew(&s.url, &refused_password) {
                Ok(c) => Some(c),
                Err(e) => {
                    unrenewed = Some(e);
                    return Err(Failed::new(Judged::Answered, ()));
                }
            },
            Some(s) => match s.identity.credentials(&s.url) {
                Ok(c) => Some(c),
                Err(e) => {
                    let e = e.context(format!("{} on {remote}", s.identity.name()));
                    fault = Some(e);
                    return Err(Failed::new(Judged::Answered, ()));
                }
            },
        };
        let tried = match attempt(line, given.as_ref()) {
            Ok(Attempt::Held(held)) => {
                waited = Some(held);
                return Err(Failed::new(Judged::Never, ()));
            }
            Ok(Attempt::Ran(tried)) => tried,
            Err(e) => {
                fault = Some(e);
                return Err(Failed::new(Judged::Answered, ()));
            }
        };
        waited = None;
        let (out, asked) = match tried {
            // A try git did not end within its limit: whether the remote
            // judged it is not known, so a read is tried again and a
            // push is settled by reading what the remote holds.
            Tried {
                out, stopped: true, ..
            } => {
                let verb = line.first().copied().unwrap_or("call");
                last = Some(told(
                    out,
                    &weir_bounded::stopped(&format!("git {verb}"), remote, policy.try_for()),
                ));
                return Err(Failed::new(Judged::Unknown, ()));
            }
            Tried { out, .. } if out.status.success() => return Ok(out),
            Tried { out, asked, .. } => (out, asked),
        };
        let mut judged = judged(&out, kind, speaker.is_some());
        match (judged, speaker, given) {
            (Judged::Credential, Some(_), Some(c)) if asked => {
                refused.push(c.about);
                refused_password = c.password;
            }
            // The remote refused what git sent of its own, or nothing
            // sluice gave: its answer, which no credential bought
            // afresh changes, since git sends the same again.
            (Judged::Credential, Some(s), Some(_)) => {
                refused_unasked = Some(unasked(s, &out));
                judged = Judged::Answered;
            }
            _ => {}
        }
        last = Some(out);
        Err(Failed::new(judged, ()))
    });
    let stopped = match ran {
        Ok(out) => {
            return Ok(Called {
                out,
                note: None,
                judged: None,
            })
        }
        Err(stopped) => stopped,
    };
    if let Some(e) = fault {
        return Err(e);
    }
    match waited {
        Some(Waited::Lock(lock)) => bail!(
            "another fetch of this repository held {} past {}, the most a try waits for it",
            lock.display(),
            span(policy.try_for())
        ),
        Some(Waited::Slots(dir)) => bail!(
            "other reads of a remote held each of this host's {} slots for them, in {}, \
             past {}, the most a try waits for one",
            super::fetches::READS_AT_ONCE,
            dir.display(),
            span(policy.try_for())
        ),
        None => {}
    }
    let out = last.expect("a try git failed");
    let note = match (unrenewed, refused_unasked) {
        (Some(e), _) => Some(format!(
            "{remote} refused {}, and none could be made afresh: {e:#}",
            refused.join(", then ")
        )),
        (None, Some(unasked)) if refused.is_empty() => Some(unasked),
        (None, Some(unasked)) => Some(format!(
            "{remote} refused {}; {unasked}",
            refused.join(", then ")
        )),
        (None, None) if stopped.judged == Judged::Credential && !refused.is_empty() => {
            Some(format!("{remote} refused {}", refused.join(", then ")))
        }
        (None, None) => None,
    };
    Ok(Called {
        out,
        note,
        judged: Some(stopped.judged),
    })
}

/// How a push to `remote` setting its ref `name` to `to`, or removing it
/// where `to` is `None`, stands once `called` has made it: done where a try
/// succeeded; refused where the remote answered, its credential refused
/// among it; and where its answer was not read, done where the remote holds
/// what the push set, as `holds` reads its ref once, and otherwise
/// unanswered, saying what the remote holds.
fn settled(
    remote: &str,
    called: Called,
    name: &str,
    to: Option<&str>,
    holds: impl FnOnce() -> Result<Option<String>>,
) -> Pushed {
    let out = match called.note {
        Some(note) => told(called.out, &note),
        None => called.out,
    };
    match called.judged {
        None => Pushed::Done,
        Some(Judged::Unknown) => {
            let shown = name.strip_prefix("refs/heads/").unwrap_or(name);
            let holds = match holds() {
                Ok(at) if at.as_deref() == to => return Pushed::Done,
                Ok(Some(at)) => format!("{remote} holds {shown} at {at}"),
                Ok(None) => format!("{remote} has no {shown}"),
                Err(e) => format!("{e:#}"),
            };
            Pushed::Unanswered(out, holds)
        }
        Some(_) => Pushed::Refused(out),
    }
}

/// A git call to the remote under the retry policy: its last try's output,
/// what each credential the remote refused was, and how the last try stood
/// when it failed.
struct Called {
    out: Output,
    note: Option<String>,
    judged: Option<Judged>,
}

/// How a push of [`PushedRefs::push`] ended.
pub(crate) enum Pushed {
    /// The remote took it, or holds what it set though its answer was
    /// lost.
    Done,
    /// The remote answered it with a refusal, or it failed before it was
    /// sent: git's output, with what each refused credential was.
    Refused(Output),
    /// Its answer was not read, and the remote does not hold what it set:
    /// git's output, and what the remote holds.
    Unanswered(Output, String),
}

impl Pushed {
    /// Why the push was not done, for a report; `None` when it was.
    pub(crate) fn why(&self) -> Option<String> {
        match self {
            Pushed::Done => None,
            Pushed::Refused(out) => Some(refusal(out)),
            Pushed::Unanswered(out, holds) => Some(format!(
                "{}; the push went unanswered, and {holds}",
                refusal(out)
            )),
        }
    }

    /// The push of `head` to the ref `name` of `remote`, said as `what`,
    /// done, or why not: a [`PushUnanswered`] where its answer was not read,
    /// and any other error where the remote refused it.
    pub(crate) fn made(&self, what: &str, remote: &str, name: &str, head: &Rev) -> Result<()> {
        let Some(why) = self.why() else {
            return Ok(());
        };
        let said = format!("pushing {what} to {remote} failed: {why}");
        match self {
            Pushed::Unanswered(..) => Err(PushUnanswered {
                said,
                remote: remote.into(),
                name: name.into(),
                head: head.clone(),
            }
            .into()),
            _ => bail!("{said}"),
        }
    }
}

/// How a failed git call to the remote stands: answered, when git
/// printed the remote's answer for a ref or the remote has no such ref; a
/// credential refused before the remote answered for any ref; not known,
/// when the call may have been sent with its answer lost; never judged,
/// when no connection was made or the remote could not answer git's
/// request for its refs, before anything of a push was sent; and not
/// known for any wording sluice does not know, which is never pushed
/// again. On the host's own credentials, which sluice cannot make afresh
/// (`renewable` false), a refused push is answered.
fn judged(out: &Output, kind: Kind, renewable: bool) -> Judged {
    let err = String::from_utf8_lossy(&out.stderr);
    if kind == Kind::Read && lost_race(&err) {
        Judged::Never
    } else if answered(out) || ANSWERED.iter().any(|w| err.contains(w)) {
        Judged::Answered
    } else if refused(out) {
        match renewable || kind == Kind::Read {
            true => Judged::Credential,
            false => Judged::Answered,
        }
    } else if err.contains(UNANSWERED) {
        Judged::Unknown
    } else if NEVER.iter().any(|w| err.contains(w)) || unable(&err) {
        Judged::Never
    } else {
        Judged::Unknown
    }
}

/// The credential git sends the remote at `url` of its own, without
/// asking a helper, where sluice can name it: the user name and password
/// the address it reached the remote by carries, the header git's
/// configuration stores for that address where `header` says one is, or
/// the entry `.netrc` in `home` holds for its host, which git's HTTP
/// library reads; never the secret itself.
fn own_credential(url: &str, header: bool, home: Option<&Path>) -> String {
    let rest = url.split_once("://").map_or(url, |(_, rest)| rest);
    let authority = rest.split('/').next().unwrap_or_default();
    let (userinfo, at) = match authority.rsplit_once('@') {
        Some((userinfo, at)) => (Some(userinfo), at),
        None => (None, authority),
    };
    if let Some(userinfo) = userinfo {
        let user = userinfo.split(':').next().unwrap_or_default();
        return format!("the user name {user:?} and the password in the address git reached it by");
    }
    if header {
        let scheme = url.split_once("://").map_or("", |(scheme, _)| scheme);
        return format!("the header git's configuration stores for {scheme}://{rest}");
    }
    let host = match at.rsplit_once(':') {
        Some((host, port)) if port.bytes().all(|b| b.is_ascii_digit()) => host,
        _ => at,
    };
    if let Some(netrc) = home.map(|h| h.join(".netrc")) {
        if std::fs::read_to_string(&netrc).is_ok_and(|text| netrc_names(&text, host)) {
            return format!("the credential {} holds for {host}", netrc.display());
        }
    }
    format!("a credential of git's own for {host} that sluice cannot name")
}

/// Whether a `.netrc`'s `text` gives a credential for `host`: an entry
/// for that machine, or a default one.
fn netrc_names(text: &str, host: &str) -> bool {
    let mut words = text.split_whitespace();
    while let Some(word) = words.next() {
        match word {
            "default" => return true,
            "machine" if words.next() == Some(host) => return true,
            _ => {}
        }
    }
    false
}

/// What git prints when the remote has no ref a fetch asks for.
const NO_SUCH_REF: &str = "couldn't find remote ref";

/// What git prints when the remote serves no commit a fetch asks for by
/// its id: one it does not hold, in upload-pack's words, or, from a remote
/// that takes no request for an object its refs do not name, git's own.
const NO_SUCH_COMMIT: &[&str] = &[NOT_OUR_REF, UNADVERTISED];
const NOT_OUR_REF: &str = "upload-pack: not our ref";
const UNADVERTISED: &str = "does not allow request for unadvertised object";

/// What an ask fetches from `remote`, as [`PushedRefs::ask`] makes it:
/// every branch into its remote-tracking ref, and each of sluice's refs
/// under [`ASKED`] into `refs/sluice-fetched/<remote>/`.
fn asked(remote: &str) -> Vec<String> {
    let mut specs = vec![format!("+refs/heads/*:refs/remotes/{remote}/*")];
    specs.extend(
        ASKED
            .iter()
            .map(|kind| format!("+refs/sluice/{kind}/*:refs/sluice-fetched/{remote}/{kind}/*")),
    );
    specs
}

/// The kinds of sluice's refs an ask fetches: the submitted heads, the
/// combinations open to claims and who leads each branch. Whatever else an
/// older sluice left under `refs/sluice` stays there, read by nothing.
pub(crate) const ASKED: [&str; 3] = ["heads", "combinations", "lead"];

/// How a refusal of an ask names what it asked.
pub(crate) const ASKED_NAMED: &str = "every branch and sluice's records";

/// The file in the repository's git directory whose lock one fetch holds
/// at a time ([`PushedRefs::fetching`]).
const FETCH_LOCK: &str = "sluice-fetch.lock";

/// The variable a fetch holding the repository's fetch lock names its path
/// in, to its git and every process that runs under it
/// ([`PushedRefs::under_own_fetch`]).
const FETCH_HELD_VAR: &str = "SLUICE_FETCH_HELD";

/// What a fetch reads as where it fetched nothing under a fetch of
/// sluice's own of the repository: done, the refs as that fetch leaves
/// them, as after a race lost to it.
fn fetched_nothing() -> Output {
    use std::os::unix::process::ExitStatusExt as _;
    Output {
        status: std::process::ExitStatus::from_raw(0),
        stdout: Vec::new(),
        stderr: Vec::new(),
    }
}

/// Whether git says a fetch could not write a ref of this repository's,
/// as when another fetch wrote it first: `cannot lock ref '<name>': is at
/// <a> but expected <b>`, or its lock file standing. A local race, which
/// the remote never judged: nothing of a remote's is a local ref's lock.
fn lost_race(err: &str) -> bool {
    err.lines().any(|l| {
        let l = l
            .trim_start_matches("error: ")
            .trim_start_matches("fatal: ");
        l.starts_with("cannot lock ref '")
            || l.starts_with("Unable to create '") && l.contains(".lock': File exists")
    })
}

/// What git prints for a call the remote answered with no line for a ref:
/// a fetch's ref the remote lacks, a fetch's commit by its id that the
/// remote does not serve, and a removal of a ref it lacks, which git finds
/// in the remote's listing.
const ANSWERED: &[&str] = &[
    NO_SUCH_REF,
    NOT_OUR_REF,
    UNADVERTISED,
    "remote ref does not exist",
    NO_ATOMIC,
];

/// What git prints for a push of several refs together to a remote that
/// does not take one: nothing of it was sent.
const NO_ATOMIC: &str = "the receiving end does not support --atomic push";

/// What git prints when a request it sent the remote over HTTP failed,
/// git's `remote-curl.c`: after a push was sent, so its answer was lost.
const UNANSWERED: &str = "RPC failed";

/// What git and curl print when no connection to the remote was made.
const NEVER: &[&str] = &[
    "Could not resolve host",
    "Could not resolve hostname",
    "Failed to connect",
    "Connection refused",
    "Connection timed out",
    "Operation timed out",
];

/// Whether git says the remote answered its request for the refs with a
/// 5xx or a 429: unable to answer then, and nothing of a push sent.
fn unable(err: &str) -> bool {
    const SAID: &str = "The requested URL returned error: ";
    err.match_indices(SAID).any(|(at, _)| {
        let code = &err[at + SAID.len()..];
        code.starts_with('5') || code.starts_with("429")
    })
}

/// What git prints when the remote refuses a call's credentials over
/// HTTP: 404, which GitHub answers a token that may not read the
/// repository, 401 and 403.
const REFUSED: &[&str] = &[
    // repository '…' not found; GitHub's own: Repository not found.
    "not found",
    // 401
    "Authentication failed",
    // 401, on the host's own credentials, when it has none to give
    "could not read Username",
    "could not read Password",
    // The requested URL returned error: …
    "error: 401",
    "error: 403",
    "error: 404",
    // RPC failed; HTTP …
    "HTTP 401",
    "HTTP 403",
    "HTTP 404",
];

/// Whether git says the remote refused the call's credentials.
fn refused(out: &Output) -> bool {
    let err = String::from_utf8_lossy(&out.stderr);
    REFUSED.iter().any(|w| err.contains(w))
}

/// Whether git printed the remote's answer for a ref: a line of `git push
/// --porcelain`, `<flag>\t<from>:<to>\t<summary>`. No other output of a
/// failed git call of sluice's holds a tab.
fn answered(out: &Output) -> bool {
    out.stdout.contains(&b'\t')
}

/// `out` with `said` on the line after what git printed on stderr, or as
/// all of it where git printed nothing.
fn told(mut out: Output, said: &str) -> Output {
    out.stderr.truncate(out.stderr.trim_ascii_end().len());
    if !out.stderr.is_empty() {
        out.stderr.push(b'\n');
    }
    out.stderr.extend_from_slice(said.as_bytes());
    out
}

/// A push that makes a branch at `at`, leased on its absence, that the
/// remote answered for the ref with a refusal, a hook's, a ruleset's or push
/// protection's, read against the branch as fetched after it, `found`:
/// holding `at`, it was made; still absent, the forge refused it, in its
/// words whole; elsewhere, another host made it meanwhile.
fn answered_refusal(found: Option<Rev>, at: &Rev, out: &Output) -> Moved {
    match found {
        Some(f) if f == *at => Moved::Moved,
        None => Moved::Refused(refusal(out)),
        found => Moved::Elsewhere(found),
    }
}

/// Why a `git push --porcelain` failed: the remote's reason for each ref
/// it refused, which porcelain prints on stdout, then what git printed on
/// stderr, which alone says only that some refs failed.
pub(crate) fn refusal(out: &Output) -> String {
    let report = String::from_utf8_lossy(&out.stdout);
    let err = String::from_utf8_lossy(&out.stderr);
    report
        .lines()
        .filter(|l| l.starts_with('!'))
        .filter_map(|l| l.rsplit('\t').next())
        .map(str::trim)
        .chain(std::iter::once(err.trim()))
        .filter(|s| !s.is_empty())
        .collect::<Vec<_>>()
        .join("; ")
}

pub(crate) fn command(
    programs: &crate::programs::Programs,
    git_dir: &Path,
    args: &[&str],
) -> Command {
    let mut c = programs.git();
    c.arg("--git-dir")
        .arg(git_dir)
        .args(args)
        .env_remove("GIT_DIR")
        .env_remove("GIT_WORK_TREE")
        .env_remove("GIT_INDEX_FILE")
        .env_remove("GIT_OBJECT_DIRECTORY")
        .env_remove("GIT_ALTERNATE_OBJECT_DIRECTORIES")
        .env_remove(USERNAME_VAR)
        .env_remove(PASSWORD_VAR)
        .env_remove(ASKED_VAR)
        .env("GIT_TERMINAL_PROMPT", "0")
        .env("GCM_INTERACTIVE", "never")
        .env("GIT_ASKPASS", "")
        .stdin(Stdio::null());
    c
}

/// The URL of the remote `remote` of the repository holding `path`, as
/// configured, before any `insteadOf`, read with no process.
pub fn remote_url(path: &Path, remote: &str) -> Result<String> {
    LocalRefs::open(path)?.remote_url(remote)
}

/// `path` quoted for the shell git runs a `!` helper with.
fn quoted(path: &Path) -> String {
    format!("'{}'", path.display().to_string().replace('\'', "'\\''"))
}

/// A refusal of an ask, naming `branch`, the branch the act needed; any
/// other failure as it is.
fn naming(e: anyhow::Error, branch: &str) -> anyhow::Error {
    match read_refused(&e) {
        Some(r) => ReadRefused {
            asked: format!("refs/heads/{branch}"),
            ..r.clone()
        }
        .into(),
        None => e,
    }
}

impl Branch for PushedRefs {
    /// The remote's revision of the branch, as an act's ask of the remote
    /// brings it ([`PushedRefs::ask`]): `None` when the remote has no such
    /// branch, a [`ReadRefused`] naming the branch when the ask was
    /// refused.
    fn fetch(&self, branch: &str) -> Result<Option<Rev>> {
        Branch::ask(self, branch)?;
        self.local.read_ref(&self.tracking(branch))
    }

    /// An act's ask of the remote, for every branch on it; a refusal names
    /// `branch`, the branch the act needed.
    fn ask(&self, branch: &str) -> Result<()> {
        PushedRefs::ask(self).map_err(|e| naming(e, branch))
    }

    /// The ask of a round that waits on another host or system, where the
    /// copy is `age` or older; a refusal names `branch`.
    fn ask_older(&self, branch: &str, age: std::time::Duration) -> Result<()> {
        PushedRefs::ask_older(self, age).map_err(|e| naming(e, branch))
    }

    /// The remote's tracking ref of the branch as last fetched, with
    /// no fetch.
    fn held(&self, branch: &str) -> Result<Option<Rev>> {
        self.local.read_ref(&self.tracking(branch))
    }

    /// Every object fetched is on this host.
    fn holds(&self, rev: &Rev) -> Result<bool> {
        self.local.holds(rev)
    }

    /// The remote's tag, fetched into a ref of sluice's own that goes once
    /// it is read, so the person's tags stay as they are.
    fn named(&self, _: &str, revision: &str) -> Result<sluice_seams::Named> {
        self.local.named_by(
            revision,
            &|tag| {
                let into = format!("refs/sluice-fetched/{}/tag/{tag}", self.remote);
                let at = self.fetch_ref(&format!("refs/tags/{tag}"), &into)?;
                self.local.delete_ref(&into)?;
                Ok(at)
            },
            &|branch| {
                Ok(Branch::held(self, branch)?.is_some() || self.local.held(branch)?.is_some())
            },
        )
    }

    /// The host's own tag, in place of the remote's.
    fn named_here(&self, _: &str, revision: &str) -> Result<sluice_seams::Named> {
        self.local.named_by(
            revision,
            &|tag| self.local.read_ref(&format!("refs/tags/{tag}")),
            &|branch| {
                Ok(Branch::held(self, branch)?.is_some() || self.local.held(branch)?.is_some())
            },
        )
    }

    fn shortened(&self, short: &str) -> Result<sluice_seams::Named> {
        Branch::shortened(&self.local, short)
    }

    /// The host's `refs/heads/<branch>`, sluice's copy of the remote's
    /// branch, read with no fetch.
    fn copy(&self, branch: &str) -> Result<HostCopy> {
        Ok(HostCopy::At(self.local.held(branch)?))
    }

    /// Set the copy with gix, from exactly the value expected.
    fn level(&self, branch: &str, expected: Option<&Rev>, to: &Rev) -> Result<Moved> {
        self.local.level_copy(branch, expected, to)
    }

    fn read_file(&self, rev: &Rev, path: &str) -> Result<Option<Vec<u8>>> {
        self.local.read_file(rev, path)
    }

    fn form(&self, onto: &Rev, head: &Rev) -> Result<Formed> {
        self.local.form(onto, head)
    }

    fn merges(&self, onto: &Rev, head: &Rev) -> Result<Merges> {
        self.local.merges(onto, head)
    }

    fn contesting(
        &self,
        onto: &Rev,
        head: &Rev,
        paths: &[String],
        most: usize,
    ) -> Result<(Vec<sluice_seams::ContestingCommit>, usize)> {
        self.local.contesting(onto, head, paths, most)
    }

    /// The landing written as whoever pushes it, [`PushedRefs::author`]:
    /// nothing is written where that cannot be read.
    fn commit(&self, _: &str, commit: &LandingCommit) -> Result<Rev> {
        let author = self.author()?;
        self.local.commit_as(commit, &author)
    }

    fn contains(&self, tip: &Rev, rev: &Rev) -> Result<bool> {
        self.local.contains(tip, rev)
    }

    fn message(&self, rev: &Rev) -> Result<String> {
        self.local.message(rev)
    }

    fn lacked(&self, onto: &Rev, head: &Rev) -> Result<Vec<Rev>> {
        self.local.lacked(onto, head)
    }

    fn merge_base(&self, a: &Rev, b: &Rev) -> Result<Option<Rev>> {
        self.local.merge_base(a, b)
    }

    fn landed_by(&self, tip: &Rev, rev: &Rev) -> Result<Option<Rev>> {
        self.local.landed_by(tip, rev)
    }

    fn changed_in(&self, from: &Rev, to: &Rev, folder: &str) -> Result<Vec<String>> {
        self.local.changed_in(from, to, folder)
    }

    /// As sluice's identity on the remote says; the host's own credentials
    /// say nothing.
    fn may_write_workflows(&self, _: &str) -> Result<Option<bool>> {
        match self.speaker()? {
            Some(s) => s.identity.may_write_workflows(&s.url),
            None => Ok(None),
        }
    }

    fn remote(&self, _: &str) -> Result<Option<String>> {
        Ok(Some(PushedRefs::remote(self).into()))
    }

    fn lead(&self, branch: &str) -> Result<Option<Holder>> {
        Ok(LeadRefs::new(self).held(branch)?.map(|lead| lead.holder))
    }

    fn take_lead(&self, branch: &str, by: &Holder, over: Over<'_>) -> Result<Taken> {
        LeadRefs::new(self).take(branch, by, over)
    }

    /// Push `to` and the branch's lead ref in one atomic push, accepted only
    /// while the remote's branch is `expected` and the ref names `by`
    /// ([`LeadRefs::land`]). An accepted push is the move, whatever the
    /// host's copy does next.
    fn move_to(&self, branch: &str, by: &Holder, expected: &Rev, to: &Rev) -> Result<Landed> {
        LeadRefs::new(self).land(branch, by, expected, to)
    }

    /// Push `at` as the branch, leased on its being absent
    /// (`--force-with-lease=<ref>:` with nothing after the colon)
    /// (`sluice-makes-a-branch-only-from-a-branch-it-lands-on`). A push the
    /// remote never judged, its credential refused among them, is tried
    /// again under the retry policy with the same lease; a refusal at the
    /// ref is reported with what the remote holds, never retried blind
    /// (`a-push-is-tried-again-only-with-its-first-lease`). One whose answer
    /// git never read is settled by reading the branch; any other failure
    /// is an error.
    fn make(&self, branch: &str, at: &Rev) -> Result<Moved> {
        let name = format!("refs/heads/{branch}");
        let refspec = format!("{at}:{name}");
        let pushed = self.push(Some(""), &refspec, &name, Some(at.as_str()))?;
        if let Pushed::Refused(out) = &pushed {
            let report = String::from_utf8_lossy(&out.stdout);
            let mut refused = report.lines().filter(|l| l.starts_with('!')).peekable();
            // A refusal the remote answered for the ref, `[remote rejected]`
            // by a hook, a ruleset or push protection, is read against the
            // branch, fetched; one at the lease says that it is there.
            if refused.peek().is_some() {
                let found = self.fetch_alone(branch)?;
                return Ok(match refused.any(|l| l.contains("[rejected]")) {
                    true => Moved::Elsewhere(found),
                    false => answered_refusal(found, at, out),
                });
            }
        }
        if let Some(why) = pushed.why() {
            bail!("pushing {branch} to {} failed: {why}", self.remote);
        }
        // What the remote took is what this host holds of it, so a read
        // with no ask reads the branch, as the next ask would bring it.
        self.local.write_ref(&self.tracking(branch), at)?;
        Ok(Moved::Moved)
    }

    /// Delete the remote's branch and its lead ref in one atomic push,
    /// leased on `expected` and on the ref naming `by`; once they are gone,
    /// so are this host's branch and its copies of both
    /// ([`LeadRefs::remove`]).
    fn remove(&self, branch: &str, by: &Holder, expected: &Rev) -> Result<Landed> {
        LeadRefs::new(self).remove(branch, by, expected)
    }

    /// Make the new name and delete the branch and its lead ref on the
    /// remote in one atomic push, and then move this host's copies
    /// ([`LeadRefs::set_aside`]).
    fn set_aside(&self, branch: &str, to: &str, by: &Holder, expected: &Rev) -> Result<Landed> {
        LeadRefs::new(self).set_aside(branch, to, by, expected)
    }
}

/// The calls that the lead refs make to the remote, each under the retry
/// policy as every call is.
impl Remote for PushedRefs {
    fn name(&self) -> &str {
        &self.remote
    }

    fn local(&self) -> &LocalRefs {
        &self.local
    }

    fn fetch(&self, name: &str, into: &str) -> Result<Option<Rev>> {
        self.fetch_ref(name, into)
    }

    fn push_together(&self, steps: &[Step]) -> Result<Answer> {
        let called = self.call(Kind::Push, Call::Together { steps })?;
        let out = match called.note {
            Some(note) => told(called.out, &note),
            None => called.out,
        };
        Ok(match called.judged {
            None => Answer::Taken,
            Some(Judged::Unknown) => Answer::Unread(out),
            Some(_) => Answer::Refused(out),
        })
    }
}

#[cfg(test)]
mod tests {
    use crate::Locked as _;
    use std::collections::VecDeque;
    use std::os::unix::process::ExitStatusExt as _;
    use std::sync::Mutex;
    use std::time::Duration;

    use super::{
        answered_refusal, calling, lost_race, netrc_names, own_credential, settled, withheld_read,
        Attempt, Called, Moved, Output, Pushed, Rev, Speaker, Tried, Waited,
    };
    use crate::identity::{Author, Credentials, Identity, Withheld};
    use crate::profiles::repository_address::Settings;
    use crate::retry::{Judged, Kind, Policy};
    use crate::scratch_repo::ScratchRepo;
    use sluice_seams::{
        Branch as _, Holder, HostCopy, Landed, Named as Is, Over, ReadRefused, Taken,
    };

    /// The git a call to the remote starts, a reading's fetch among them,
    /// names `sluice host` to the hook where its programs run in `sluice
    /// host`, and names none in any other process
    /// (`the-git-hook-asks-sluice-host`).
    #[test]
    fn a_remote_calls_git_names_sluice_host_to_the_hook() {
        crate::in_kit(|kit, _| {
            let named = |host: Option<String>| {
                let programs = crate::programs::Programs::new(
                    std::sync::Arc::new(kit.scripted()),
                    host,
                    crate::runs::fake::Unscripted::given(),
                );
                let line = super::transport::Call::Fetch {
                    refspecs: &[],
                    prune: false,
                }
                .line("origin");
                let args: Vec<&str> = line.iter().map(String::as_str).collect();
                let fetch = super::command(&programs, std::path::Path::new("/r/.git"), &args);
                fetch
                    .get_envs()
                    .find(|(k, _)| *k == crate::protect::HOST_VAR)
                    .and_then(|(_, v)| v)
                    .map(|v| v.to_string_lossy().into_owned())
            };
            let host = crate::protect::host_name(4242, 1_790_000_000);
            assert_eq!(named(Some(host.clone())), Some(host));
            assert_eq!(named(None), None);
        })
    }

    /// A repository whose branches live on `origin`, a remote out of
    /// reach, its `main` at a commit of its own, and the pushed refs
    /// profile over it: the repository, the profile and `main`'s commit.
    fn on_origin(
        kit: &weir_resident::kit::Kit,
        name: &str,
    ) -> (ScratchRepo, super::PushedRefs, Rev) {
        let repo = ScratchRepo::new(kit.state(), name);
        repo.config("[remote \"origin\"]\n\turl = /nowhere/origin.git\n");
        let base = repo.commit(&[], &[("README", "scratch\n")]);
        repo.set_ref("refs/heads/main", &base);
        let p = super::PushedRefs::open(repo.path(), "origin", crate::kit_programs(kit)).unwrap();
        (repo, p, base)
    }

    /// The host's copy is its own `refs/heads/<branch>`, read with no
    /// fetch, so with the remote out of reach.
    #[test]
    fn the_copy_is_read_with_no_fetch() {
        crate::in_kit(|kit, _| {
            let (_repo, p, base) = on_origin(&kit, "copy-read");
            assert_eq!(p.copy("main").unwrap(), HostCopy::At(Some(base)));
            assert_eq!(p.copy("none").unwrap(), HostCopy::At(None));
        })
    }

    /// A levelling from the value the copy holds sets it, with sluice's
    /// reflog line; one from any other value, or from none while the copy
    /// exists, is reported with what it holds and moves nothing; a copy that
    /// does not exist is made.
    #[test]
    fn a_copy_is_levelled_only_from_the_value_it_holds() {
        crate::in_kit(|kit, _| {
            let (repo, p, base) = on_origin(&kit, "copy-level");
            let stale = repo.commit(&[&base], &[("a", "1\n")]);
            let pushed = repo.commit(&[&base], &[("b", "2\n")]);
            assert_eq!(
                p.level("main", Some(&stale), &pushed).unwrap(),
                Moved::Elsewhere(Some(base.clone()))
            );
            assert_eq!(
                p.level("main", None, &pushed).unwrap(),
                Moved::Elsewhere(Some(base.clone()))
            );
            assert_eq!(p.copy("main").unwrap(), HostCopy::At(Some(base.clone())));
            assert_eq!(p.level("main", Some(&base), &pushed).unwrap(), Moved::Moved);
            assert_eq!(p.copy("main").unwrap(), HostCopy::At(Some(pushed.clone())));
            let log = std::fs::read_to_string(repo.git_dir().join("logs/refs/heads/main")).unwrap();
            assert!(
                log.trim_end()
                    .ends_with("sluice: level main to its landing"),
                "{log}"
            );
            assert_eq!(p.level("bolt/y", None, &pushed).unwrap(), Moved::Moved);
            assert_eq!(p.copy("bolt/y").unwrap(), HostCopy::At(Some(pushed)));
        })
    }

    /// A levelling while git holds the copy's lock fails, saying so,
    /// and moves nothing; once git lets go, it levels.
    #[test]
    fn a_levelling_fails_on_the_copys_lock() {
        crate::in_kit(|kit, _| {
            let (repo, p, base) = on_origin(&kit, "copy-lock");
            let pushed = repo.commit(&[&base], &[("b", "2\n")]);
            let lock = repo.git_dir().join("refs/heads/main.lock");
            std::fs::write(&lock, "").unwrap();
            let err = format!("{:#}", p.level("main", Some(&base), &pushed).unwrap_err());
            assert!(
                err.contains("git holds the lock on refs/heads/main"),
                "{err}"
            );
            assert_eq!(p.copy("main").unwrap(), HostCopy::At(Some(base.clone())));
            std::fs::remove_file(&lock).unwrap();
            assert_eq!(p.level("main", Some(&base), &pushed).unwrap(), Moved::Moved);
        })
    }

    /// An identity on a forge that names itself, or that cannot, saying
    /// why, and that keeps each address its author is asked for.
    struct Named {
        author: Result<Author, String>,
        asked: Mutex<Vec<String>>,
    }

    impl Named {
        fn new(author: Result<Author, String>) -> std::sync::Arc<Named> {
            std::sync::Arc::new(Named {
                author,
                asked: Mutex::default(),
            })
        }
    }

    impl Identity for Named {
        fn name(&self) -> String {
            "a named identity".into()
        }

        fn url(&self, remote_url: &str) -> Option<String> {
            Some(remote_url.into())
        }

        fn credentials(&self, _: &str) -> anyhow::Result<Credentials> {
            unreachable!("no unit reaches the remote")
        }

        fn renew(&self, _: &str, _: &str) -> anyhow::Result<Credentials> {
            unreachable!("no unit reaches the remote")
        }

        fn author(&self, url: &str) -> anyhow::Result<Author> {
            self.asked.locked().push(url.into());
            self.author.clone().map_err(|why| anyhow::anyhow!("{why}"))
        }
    }

    /// The identity's author: `fake <fake@forge.invalid>`.
    fn fake_author() -> Author {
        Author {
            name: "fake".into(),
            email: "fake@forge.invalid".into(),
        }
    }

    /// `identity`, with the `sluice` that git would run as its helper.
    fn as_named(
        identity: &std::sync::Arc<Named>,
    ) -> Option<(std::sync::Arc<dyn Identity>, std::path::PathBuf)> {
        Some((
            identity.clone() as std::sync::Arc<dyn Identity>,
            std::path::PathBuf::from("sluice"),
        ))
    }

    /// The landing of a branch's `head` onto `onto`, its tree a commit
    /// of `repo`'s own, as the core writes one.
    fn landing(repo: &ScratchRepo, onto: &Rev, head: &Rev) -> sluice_seams::LandingCommit {
        sluice_seams::LandingCommit {
            parent: onto.clone(),
            head: head.clone(),
            tree_of: repo.commit(&[onto, head], &[("README", "scratch\n"), ("u", "1\n")]),
            message: "land\n".into(),
        }
    }

    /// Who wrote the commit `rev`, and who committed it.
    fn signed_by(repo: &ScratchRepo, rev: &Rev) -> (String, String) {
        let id = gix::ObjectId::from_hex(rev.as_str().as_bytes()).unwrap();
        let commit = repo.repo.find_commit(id).unwrap();
        let who = |s: gix::actor::SignatureRef<'_>| format!("{} <{}>", s.name, s.email);
        (
            who(commit.author().unwrap()),
            who(commit.committer().unwrap()),
        )
    }

    /// A landing commit names whoever pushes it, the identity's author where
    /// sluice reaches the remote as one, and sluice where it reaches it with
    /// the host's own credentials
    #[test]
    fn a_landing_names_whoever_pushes_it() {
        crate::in_kit(|kit, programs| {
            let (repo, plain, onto) = on_origin(&kit, "landing-author");
            let head = repo.commit(&[&onto], &[("README", "scratch\n"), ("u", "1\n")]);
            let identity = Named::new(Ok(fake_author()));
            let p = super::PushedRefs::open_as(
                repo.path(),
                "origin",
                as_named(&identity),
                std::sync::Arc::new(Policy::command()),
                programs.clone(),
            )
            .unwrap();
            let landed = p.commit("main", &landing(&repo, &onto, &head)).unwrap();
            let fake = "fake <fake@forge.invalid>".to_string();
            assert_eq!(signed_by(&repo, &landed), (fake.clone(), fake));
            let landed = plain.commit("main", &landing(&repo, &onto, &head)).unwrap();
            let sluice = "sluice <sluice@localhost>".to_string();
            assert_eq!(signed_by(&repo, &landed), (sluice.clone(), sluice));
        })
    }

    /// A landing pushed as an identity that cannot give its author is not
    /// written, under its name or sluice's, and the failure carries the
    /// identity's words.
    #[test]
    fn a_landing_whose_author_cannot_be_read_is_not_written() {
        crate::in_kit(|kit, programs| {
            let (repo, _, onto) = on_origin(&kit, "landing-unnamed");
            let head = repo.commit(&[&onto], &[("README", "scratch\n"), ("u", "1\n")]);
            let identity = Named::new(Err("the fake cannot say who it is".into()));
            let p = super::PushedRefs::open_as(
                repo.path(),
                "origin",
                as_named(&identity),
                std::sync::Arc::new(Policy::command()),
                programs.clone(),
            )
            .unwrap();
            let e = p.commit("main", &landing(&repo, &onto, &head)).unwrap_err();
            assert!(
                format!("{e:#}").contains("the fake cannot say who it is"),
                "{e:#}"
            );
        })
    }

    /// deneb, 2026-11-05: a profile kept open while the remote is pointed
    /// at its repository's new address, as after GitHub renamed it, asks
    /// its identity for that address at its next call, with nothing opened
    /// again.
    #[test]
    fn a_remote_pointed_elsewhere_is_asked_for_there_at_the_next_call() {
        crate::in_kit(|kit, programs| {
            let repo = ScratchRepo::new(kit.state(), "repointed");
            repo.config("[remote \"origin\"]\n\turl = https://forge.invalid/o/old.git\n");
            let identity = Named::new(Ok(fake_author()));
            let p = super::PushedRefs::open_as(
                repo.path(),
                "origin",
                as_named(&identity),
                std::sync::Arc::new(Policy::command()),
                programs.clone(),
            )
            .unwrap();
            p.author().unwrap();
            let config = std::fs::read_to_string(repo.git_dir().join("config")).unwrap();
            std::fs::write(
                repo.git_dir().join("config"),
                config.replace("/o/old.git", "/o/new.git"),
            )
            .unwrap();
            p.author().unwrap();
            assert_eq!(
                *identity.asked.locked(),
                [
                    "https://forge.invalid/o/old.git",
                    "https://forge.invalid/o/new.git"
                ]
            );
        })
    }

    /// A repository whose `main`, `bolt/x` and their copies on `origin`
    /// hold `policy`, `origin` out of reach, routed by the branches'
    /// profile as `identity`: the repository, the router and the commit.
    fn routed(
        kit: &weir_resident::kit::Kit,
        name: &str,
        policy: &str,
        identity: Option<(std::sync::Arc<dyn Identity>, std::path::PathBuf)>,
    ) -> (ScratchRepo, crate::profiles::branches::Branches, Rev) {
        let repo = ScratchRepo::new(kit.state(), name);
        repo.config("[remote \"origin\"]\n\turl = /nowhere/origin.git\n");
        let base = repo.commit(&[], &[(".config/sluice.toml", policy)]);
        for r in ["heads/main", "heads/bolt/x", "remotes/origin/main"] {
            repo.set_ref(&format!("refs/{r}"), &base);
        }
        let b = crate::profiles::branches::Branches::open_as(
            repo.path(),
            identity,
            std::sync::Arc::new(Policy::command()),
            crate::kit_programs(kit),
        )
        .unwrap();
        (repo, b, base)
    }

    const ON_ORIGIN: &str = "[branches.main]\nremote = \"origin\"\n[branches.\"bolt/*\"]\n";

    /// The router sends `copy` and `level` where it sends a read: a branch
    /// on a remote has a copy of its own, and a branch in the host's own
    /// refs is its own copy, which no levelling moves.
    #[test]
    fn the_router_sends_the_copy_to_the_branchs_profile() {
        crate::in_kit(|kit, _| {
            let (_repo, b, base) = routed(&kit, "router-copy", ON_ORIGIN, None);
            assert_eq!(b.copy("main").unwrap(), HostCopy::At(Some(base.clone())));
            assert_eq!(b.copy("bolt/x").unwrap(), HostCopy::Itself);
            assert!(b.level("bolt/x", Some(&base), &base).is_err());
        })
    }

    /// A branch whose `remote` names a remote is routed to it; one
    /// naming a remote the repository lacks is refused by name, with no
    /// read of any remote.
    #[test]
    fn the_router_sends_a_branch_to_its_remote() {
        crate::in_kit(|kit, _| {
            let policy =
                "[branches.main]\nremote = \"origin\"\n[branches.\"bolt/*\"]\nremote = \"nowhere\"\n";
            let (_repo, b, _) = routed(&kit, "router-remote", policy, None);
            assert_eq!(b.remote("main").unwrap().as_deref(), Some("origin"));
            let err = format!("{:#}", b.fetch("bolt/x").unwrap_err());
            assert!(err.contains("\"nowhere\""), "{err}");
        })
    }

    /// A remote added after the profile opened is read, and routes the
    /// branch whose policy its tracking ref holds, at the next call.
    #[test]
    fn a_remote_added_after_the_profile_opened_routes_at_its_next_call() {
        crate::in_kit(|kit, programs| {
            let repo = ScratchRepo::new(kit.state(), "added");
            let b = crate::profiles::branches::Branches::open_as(
                repo.path(),
                None,
                std::sync::Arc::new(Policy::command()),
                programs.clone(),
            )
            .unwrap();
            assert_eq!(b.remote("main").unwrap(), None);
            repo.config("[remote \"up\"]\n\turl = /nowhere/up.git\n");
            let up = repo.commit(
                &[],
                &[(".config/sluice.toml", "[branches.main]\nremote = \"up\"\n")],
            );
            repo.set_ref("refs/remotes/up/main", &up);
            assert_eq!(b.remotes().unwrap(), ["up"]);
            assert_eq!(b.remote("main").unwrap().as_deref(), Some("up"));
        })
    }

    /// The router writes a landing through the profile of the branch it
    /// lands on: one on `main`, whose policy names `origin`, names the
    /// identity sluice pushes `origin` as, and one on `bolt/x`, which names
    /// no remote, names sluice.
    #[test]
    fn the_router_writes_a_landing_as_its_branchs_profile() {
        crate::in_kit(|kit, _| {
            let identity = Named::new(Ok(fake_author()));
            let (repo, b, onto) = routed(&kit, "router-author", ON_ORIGIN, as_named(&identity));
            let head = repo.commit(&[&onto], &[("u", "1\n")]);
            let landed = b.commit("main", &landing(&repo, &onto, &head)).unwrap();
            let fake = "fake <fake@forge.invalid>".to_string();
            assert_eq!(signed_by(&repo, &landed), (fake.clone(), fake));
            let landed = b.commit("bolt/x", &landing(&repo, &onto, &head)).unwrap();
            let sluice = "sluice <sluice@localhost>".to_string();
            assert_eq!(signed_by(&repo, &landed), (sluice.clone(), sluice));
        })
    }

    /// A branch held as last fetched is read from its tracking ref,
    /// with no fetch, so with the remote out of reach; a branch never
    /// fetched is held at nothing.
    #[test]
    fn a_branch_held_is_its_tracking_ref() {
        crate::in_kit(|kit, _| {
            let (repo, p, base) = on_origin(&kit, "held");
            repo.set_ref("refs/remotes/origin/main", &base);
            assert_eq!(p.held("main").unwrap(), Some(base));
            assert_eq!(p.held("none").unwrap(), None);
        })
    }

    /// An identity on the forge with a token of its own: `t`, then `t-1`,
    /// `t-2` and on as it is renewed, unless its forge makes no fresh one,
    /// saying `refuses`, or gives none at all, as `withholds` says.
    #[derive(Default)]
    struct Fake {
        renewed: std::sync::atomic::AtomicUsize,
        refuses: Option<String>,
        withholds: Option<Withheld>,
        asked: std::sync::atomic::AtomicUsize,
    }

    impl Fake {
        fn token(&self, renewed: usize) -> String {
            match renewed {
                0 => "t".into(),
                n => format!("t-{n}"),
            }
        }
    }

    impl Identity for Fake {
        fn name(&self) -> String {
            "a fake identity".into()
        }

        fn url(&self, remote_url: &str) -> Option<String> {
            Some(remote_url.into())
        }

        fn credentials(&self, _: &str) -> anyhow::Result<Credentials> {
            self.asked.fetch_add(1, std::sync::atomic::Ordering::SeqCst);
            if let Some(w) = &self.withholds {
                return Err(w.clone().into());
            }
            let n = self.renewed.load(std::sync::atomic::Ordering::SeqCst);
            Ok(Credentials {
                username: "x-fake".into(),
                password: self.token(n),
                about: format!("the fake's token number {n}"),
            })
        }

        /// Renewed in place of the token it gave last, which is the one
        /// the remote refused.
        fn renew(&self, url: &str, refused: &str) -> anyhow::Result<Credentials> {
            assert_eq!(
                refused,
                self.token(self.renewed.load(std::sync::atomic::Ordering::SeqCst))
            );
            if let Some(why) = &self.refuses {
                anyhow::bail!("{why}");
            }
            self.renewed
                .fetch_add(1, std::sync::atomic::Ordering::SeqCst);
            self.credentials(url)
        }

        fn author(&self, _: &str) -> anyhow::Result<Author> {
            Ok(Author::sluice())
        }
    }

    fn speaker(fake: &Fake) -> Speaker<'_> {
        Speaker {
            identity: fake,
            url: "https://forge.invalid/o/r.git".into(),
            helper: "!sluice credential",
        }
    }

    /// git's try as `code`, `stdout` and `stderr`, its helper asked for
    /// the speaker's credentials.
    fn ran(code: i32, stdout: &str, stderr: &str) -> Attempt {
        Attempt::Ran(Tried {
            out: Output {
                status: std::process::ExitStatus::from_raw(code << 8),
                stdout: stdout.into(),
                stderr: stderr.into(),
            },
            stopped: false,
            asked: true,
        })
    }

    fn done() -> Attempt {
        ran(0, "", "")
    }

    /// A try git did not end within its limit, stopped with its group.
    fn stopped() -> Attempt {
        Attempt::Ran(Tried {
            out: Output {
                status: std::process::ExitStatus::from_raw(9),
                stdout: Vec::new(),
                stderr: Vec::new(),
            },
            stopped: true,
            asked: false,
        })
    }

    /// A try git did not end within its limit is stopped, and said in
    /// sluice's words; whether the remote judged it is not known, so a read
    /// is tried again, and a push is made once, never again.
    #[test]
    fn a_stopped_try_is_tried_again_for_a_read_alone() {
        let (called, given) = call(&recorded(), Kind::Read, None, vec![stopped(), done()]);
        assert!(called.is_ok(), "{:?}", called.err());
        assert_eq!(given.len(), 2, "tried again");
        let (called, given) = call(
            &recorded(),
            Kind::Push,
            None,
            std::iter::repeat_with(stopped).take(10).collect(),
        );
        assert_eq!(given.len(), 1, "pushed again");
        let said = match called {
            Ok(c) => String::from_utf8_lossy(&c.out.stderr).into_owned(),
            Err(e) => format!("{e:#}"),
        };
        assert!(
            said.contains("git push with origin was still going after "),
            "{said}"
        );
    }

    /// A fetch that found the repository's fetch lock held at every try
    /// fails, as no read the remote refused, naming the lock and the most a
    /// try waits for it.
    #[test]
    fn a_fetch_lock_held_at_every_try_fails_naming_the_lock() {
        let lock = std::path::PathBuf::from("/repo/.git/sluice-fetch.lock");
        let (called, given) = call(
            &recorded(),
            Kind::Read,
            None,
            std::iter::repeat_with(|| Attempt::Held(Waited::Lock(lock.clone())))
                .take(100)
                .collect(),
        );
        assert!(given.len() > 1, "tried again");
        let Err(e) = called else {
            panic!("a fetch with the lock held at every try was made");
        };
        let said = format!("{e:#}");
        assert!(
            said.starts_with(
                "another fetch of this repository held /repo/.git/sluice-fetch.lock past "
            ),
            "{said}"
        );
        assert!(said.ends_with(", the most a try waits for it"), "{said}");
        assert!(sluice_seams::read_refused(&e).is_none(), "{said}");
    }

    /// What git prints for GitHub's 404 to a token that may not reach the
    /// repository.
    fn not_found() -> Attempt {
        ran(
            128,
            "",
            "remote: Repository not found.\nfatal: repository 'https://forge.invalid/o/r.git/' not found\n",
        )
    }

    /// What git prints for a 503 to its request for the remote's refs.
    fn unavailable() -> Attempt {
        ran(
            128,
            "",
            "fatal: unable to access 'https://forge.invalid/o/r.git/': The requested URL returned error: 503\n",
        )
    }

    /// What the tries of a call were given: its line and the password.
    type Given = Mutex<Vec<(Vec<String>, Option<String>)>>;

    /// The tries of `line`, as `kind` under `policy`, as `speaker`, each
    /// answered in turn by `answers`; what each try was given.
    fn call(
        policy: &Policy,
        kind: Kind,
        speaker: Option<&Speaker>,
        answers: Vec<Attempt>,
    ) -> (
        anyhow::Result<super::Called>,
        Vec<(Vec<String>, Option<String>)>,
    ) {
        let answers = std::cell::RefCell::new(VecDeque::from(answers));
        let given: Given = Mutex::default();
        let line = [
            "push",
            "--porcelain",
            "--force-with-lease=refs/heads/main:a",
            "origin",
            "b:refs/heads/main",
        ];
        let called = calling(
            policy,
            kind,
            "origin",
            speaker,
            &line,
            &mut |line, c| {
                given.locked().push((
                    line.iter().map(|a| a.to_string()).collect(),
                    c.map(|c| c.password.clone()),
                ));
                Ok(answers
                    .borrow_mut()
                    .pop_front()
                    .expect("a try past the fake's answers"))
            },
            &|_, _| "git sent its own".into(),
        );
        (
            called,
            given
                .into_inner()
                .unwrap_or_else(std::sync::PoisonError::into_inner),
        )
    }

    fn recorded() -> Policy {
        Policy::command().recording()
    }

    /// A read the remote refused on the identity's credentials is run
    /// once more on credentials made afresh, and reads what the second
    /// run finds (`every-call-to-a-remote-runs-under-one-retry-policy`).
    #[test]
    fn a_refused_read_is_run_again_with_fresh_credentials() {
        let fake = Fake::default();
        let s = speaker(&fake);
        let (called, given) = call(&recorded(), Kind::Read, Some(&s), vec![not_found(), done()]);
        let called = called.unwrap();
        assert!(called.out.status.success());
        assert_eq!(called.judged, None);
        let passwords: Vec<_> = given.iter().map(|(_, p)| p.clone()).collect();
        assert_eq!(passwords, [Some("t".into()), Some("t-1".into())]);
    }

    /// A leased push the remote refuses on the identity's tokens is made
    /// again on a fresh one each time, with the same lease and ref, and lands
    /// on the third (`a-push-is-tried-again-only-with-its-first-lease`).
    #[test]
    fn a_push_refused_on_its_tokens_is_made_again_with_its_lease_on_fresh_ones() {
        let fake = Fake::default();
        let s = speaker(&fake);
        let (called, given) = call(
            &recorded(),
            Kind::Push,
            Some(&s),
            vec![not_found(), not_found(), done()],
        );
        assert!(called.unwrap().out.status.success());
        let passwords: Vec<_> = given.iter().map(|(_, p)| p.clone()).collect();
        assert_eq!(
            passwords,
            [Some("t".into()), Some("t-1".into()), Some("t-2".into())]
        );
        assert!(
            given.iter().all(|(line, _)| *line == given[0].0),
            "{given:?}"
        );
        assert_eq!(fake.renewed.load(std::sync::atomic::Ordering::SeqCst), 2);
    }

    /// A push refused on every token until the retry policy's time is
    /// spent stands refused, its note naming what each refused token was,
    /// in the order tried, and carrying no token.
    #[test]
    fn a_push_refused_on_every_token_names_each_in_order() {
        let fake = Fake::default();
        let s = speaker(&fake);
        let (called, given) = call(
            &recorded(),
            Kind::Push,
            Some(&s),
            std::iter::repeat_with(not_found).take(100).collect(),
        );
        let called = called.unwrap();
        assert_eq!(called.judged, Some(Judged::Credential));
        assert!(given.len() > 2, "more than two tries: {}", given.len());
        let each: Vec<String> = (0..given.len())
            .map(|n| format!("the fake's token number {n}"))
            .collect();
        let note = called.note.unwrap();
        assert_eq!(note, format!("origin refused {}", each.join(", then ")));
        assert!(!note.contains("t-1"), "{note}");
    }

    /// A push refused on its token and on a fresh one, the policy's time
    /// spent before another try, is two tries whose note names both tokens.
    #[test]
    fn a_push_refused_twice_with_the_time_spent_names_both() {
        let fake = Fake::default();
        let s = speaker(&fake);
        // Room for one pause of a second or two, and no second pause.
        let policy = Policy::new(Duration::from_secs(2)).recording();
        let (called, given) = call(
            &policy,
            Kind::Push,
            Some(&s),
            vec![not_found(), not_found(), not_found()],
        );
        assert_eq!(given.len(), 2, "two pushes");
        assert_eq!(
            called.unwrap().note.unwrap(),
            "origin refused the fake's token number 0, then the fake's token number 1"
        );
    }

    /// A push refused on its token, when its forge makes no fresh
    /// one, is made once, its note naming the refused token and why none
    /// could be made afresh.
    #[test]
    fn a_push_with_no_fresh_token_is_made_once() {
        let fake = Fake {
            refuses: Some("the forge made no token".into()),
            ..Fake::default()
        };
        let s = speaker(&fake);
        let (called, given) = call(&recorded(), Kind::Push, Some(&s), vec![not_found(), done()]);
        assert_eq!(given.len(), 1, "one push");
        assert_eq!(
            called.unwrap().note.unwrap(),
            "origin refused the fake's token number 0, and none could be made afresh: \
             the forge made no token"
        );
        assert_eq!(fake.renewed.load(std::sync::atomic::Ordering::SeqCst), 0);
    }

    /// A push whose request for the remote's refs is answered 503, before
    /// anything of it was sent, is tried again on the same token, and lands.
    #[test]
    fn a_push_answered_503_before_it_was_sent_is_tried_again() {
        let fake = Fake::default();
        let s = speaker(&fake);
        let (called, given) = call(
            &recorded(),
            Kind::Push,
            Some(&s),
            vec![unavailable(), done()],
        );
        assert!(called.unwrap().out.status.success());
        let passwords: Vec<_> = given.iter().map(|(_, p)| p.clone()).collect();
        assert_eq!(passwords, [Some("t".into()), Some("t".into())]);
        assert_eq!(fake.renewed.load(std::sync::atomic::Ordering::SeqCst), 0);
    }

    /// On the host's own credentials, which sluice cannot make afresh, a
    /// push the remote refuses is the remote's answer, made once.
    #[test]
    fn a_push_refused_on_the_hosts_credentials_is_made_once() {
        let (called, given) = call(&recorded(), Kind::Push, None, vec![not_found(), done()]);
        let called = called.unwrap();
        assert_eq!(
            given,
            [(given[0].0.clone(), None)],
            "one push, given nothing"
        );
        assert_eq!(called.judged, Some(Judged::Answered));
        assert_eq!(called.note, None);
    }

    /// A push's call, judged `judged`, git's words those of a connection
    /// cut after the push was sent.
    fn pushed(judged: Option<Judged>) -> Called {
        let code = if judged.is_none() { 0 } else { 1 };
        let stderr = "error: RPC failed; curl 52 Empty reply from server\n";
        let Attempt::Ran(tried) = ran(code, "", stderr) else {
            unreachable!()
        };
        Called {
            out: tried.out,
            note: None,
            judged,
        }
    }

    /// A push whose answer was not read is settled by reading the remote's
    /// ref once: done where the remote holds what the push set, a removal's
    /// absence among it, and otherwise unanswered, saying what the remote
    /// holds; a push that went through, or that the remote answered, asks
    /// the remote nothing.
    #[test]
    fn a_push_whose_answer_was_lost_is_what_the_remote_holds() {
        let lost = || pushed(Some(Judged::Unknown));
        let holds = |at: Option<&'static str>| move || Ok(at.map(String::from));
        let why = |p: Pushed| p.why().expect("not done");
        let x = "refs/heads/bolt/x";
        let main = "refs/heads/main";
        assert!(matches!(
            settled("origin", lost(), x, Some("b"), holds(Some("b"))),
            Pushed::Done
        ));
        assert!(matches!(
            settled("origin", lost(), x, None, holds(None)),
            Pushed::Done
        ));
        let absent = why(settled("origin", lost(), x, Some("b"), holds(None)));
        assert!(
            absent.ends_with("the push went unanswered, and origin has no bolt/x"),
            "{absent}"
        );
        let elsewhere = why(settled("origin", lost(), main, Some("b"), holds(Some("a"))));
        assert!(
            elsewhere.ends_with("the push went unanswered, and origin holds main at a"),
            "{elsewhere}"
        );
        let unread = why(settled("origin", lost(), main, Some("b"), || {
            Err(anyhow::anyhow!("listing main on origin failed"))
        }));
        assert!(
            unread.ends_with("and listing main on origin failed"),
            "{unread}"
        );

        let asks = || -> anyhow::Result<Option<String>> { panic!("the remote was asked") };
        assert!(matches!(
            settled("origin", pushed(None), main, Some("b"), asks),
            Pushed::Done
        ));
        assert!(matches!(
            settled(
                "origin",
                pushed(Some(Judged::Answered)),
                main,
                Some("b"),
                asks
            ),
            Pushed::Refused(_)
        ));
    }

    /// A read the forge gives sluice's identity no credential for runs no
    /// git and asks the forge once; it is a read of the remote refused, in
    /// the forge's words with sluice's note beside them.
    #[test]
    fn a_credential_the_forge_withholds_is_a_refused_read() {
        let withheld = Withheld {
            said: "GET /repos/o/r/installation: 404 Not Found".into(),
            note: Some("point the remote that names o/r at its new address".into()),
        };
        let fake = Fake {
            withholds: Some(withheld.clone()),
            ..Fake::default()
        };
        let s = speaker(&fake);
        let (called, given) = call(&recorded(), Kind::Read, Some(&s), vec![done()]);
        assert!(given.is_empty(), "no git ran");
        assert_eq!(
            fake.asked.load(std::sync::atomic::Ordering::SeqCst),
            1,
            "asked once"
        );
        let read = withheld_read("origin", "refs/heads/main", called.err().unwrap());
        assert_eq!(
            sluice_seams::read_refused(&read),
            Some(&ReadRefused {
                remote: "origin".into(),
                asked: "refs/heads/main".into(),
                said: withheld.said,
                note: withheld.note,
            })
        );
        let other = withheld_read("origin", "refs/heads/main", anyhow::anyhow!("no git"));
        assert!(sluice_seams::read_refused(&other).is_none());
    }

    /// A credential git sent of its own is named by where git found it, the
    /// address's user name, a header stored for the address or the user's
    /// `.netrc`, and never by its secret.
    #[test]
    fn a_credential_git_sends_of_its_own_is_named_by_where_it_is() {
        crate::in_kit(|kit, _| {
            assert_eq!(
                own_credential("https://job:secret@github.com/o/r.git", true, None),
                "the user name \"job\" and the password in the address git reached it by"
            );
            let home = kit.state().join("netrc");
            std::fs::create_dir_all(&home).unwrap();
            let named = own_credential("https://github.com:443/o/r.git", false, Some(&home));
            std::fs::write(
                home.join(".netrc"),
                "machine gitlab.com login a password b\nmachine github.com\n  login x-access-token\n  password secret\n",
            )
            .unwrap();
            let netrc = own_credential("https://github.com/o/r.git", false, Some(&home));
            assert_eq!(
                named,
                "a credential of git's own for github.com that sluice cannot name"
            );
            assert_eq!(
                netrc,
                format!(
                    "the credential {} holds for github.com",
                    home.join(".netrc").display()
                )
            );
            assert!(!netrc.contains("secret"));
            assert_eq!(
                own_credential("https://mirror.example/o/r.git", true, Some(&home)),
                "the header git's configuration stores for https://mirror.example/o/r.git"
            );
            assert!(netrc_names("default login a password b", "github.com"));
            assert!(!netrc_names(
                "machine gitlab.com login github.com",
                "github.com"
            ));
        })
    }

    /// A fetch that lost a race for a ref of this repository's is told from
    /// a remote's refusal by git's own words.
    #[test]
    fn a_lost_race_is_told_by_gits_words() {
        // deneb, 2026-11-06, the runner's copy of swancloud.
        assert!(lost_race(
            "error: cannot lock ref 'refs/sluice-fetched/origin/intake/main': is at \
             08a038f7b4c564805aea19d394784850e6a76580 but expected \
             36bceb3675e9d6a79ec9ab94f67ec63111c22fcc"
        ));
        assert!(lost_race(
            "error: cannot lock ref 'refs/remotes/origin/main': Unable to create \
             '/r/.git/refs/remotes/origin/main.lock': File exists."
        ));
        assert!(!lost_race(
            "remote: Repository not found.\nfatal: repository 'https://github.com/o/r/' not found"
        ));
        assert!(!lost_race(
            "fatal: unable to access 'https://github.com/o/r/': Could not resolve host"
        ));
    }

    /// git's output of a push the remote refused for its ref, its
    /// porcelain line on stdout and git's words on stderr.
    fn declined() -> Output {
        use std::os::unix::process::ExitStatusExt;
        Output {
            status: std::process::ExitStatus::from_raw(256),
            stdout: b"To /remote.git\n!\trefs/heads/main:refs/heads/main\t[remote rejected] (pre-receive hook declined)\nDone\n".to_vec(),
            stderr: b"remote: push declined due to repository rule violations\nerror: failed to push some refs to '/remote.git'\n".to_vec(),
        }
    }

    /// A refusal the remote answered for a branch that is made is read
    /// against the branch fetched after it: still absent, the forge refused
    /// it, its porcelain reason and its words both said; holding what was
    /// pushed, it was made; anywhere else, another made it meanwhile.
    #[test]
    fn a_refusal_for_the_ref_is_read_against_the_branch() {
        let (at, side) = (Rev::new("c1"), Rev::new("s2"));
        match answered_refusal(None, &at, &declined()) {
            Moved::Refused(words) => {
                assert!(
                    words.contains("[remote rejected] (pre-receive hook declined)"),
                    "{words}"
                );
                assert!(
                    words.contains("push declined due to repository rule violations"),
                    "{words}"
                );
            }
            other => panic!("{other:?}"),
        }
        assert_eq!(
            answered_refusal(Some(at.clone()), &at, &declined()),
            Moved::Moved
        );
        assert_eq!(
            answered_refusal(Some(side.clone()), &at, &declined()),
            Moved::Elsewhere(Some(side))
        );
    }

    /// `p`'s host named the lead of `branch` at its first take: who it is.
    fn leads(p: &super::PushedRefs, branch: &str) -> Holder {
        let by = Holder {
            client: "client-host".into(),
            host: "host".into(),
            take: 1,
        };
        let took = p.take_lead(branch, &by, Over::Store(&[])).unwrap();
        assert_eq!(took, Taken::Named);
        by
    }

    /// A world whose `origin` holds `main` at a commit of its own, and a
    /// host's clone of it: the world, the clone, its pushed refs through
    /// the world's way, and `main`'s commit.
    fn cloned(
        kit: &weir_resident::kit::Kit,
        name: &str,
    ) -> (super::fake::World, ScratchRepo, super::PushedRefs, Rev) {
        let world = super::fake::World::new(kit, name, &[("README", "scratch\n")]);
        let repo = world.clone("host");
        let p = world.pushed(&repo);
        let base = world.on_origin("refs/heads/main").unwrap();
        (world, repo, p, base)
    }

    /// The revision `repo`'s ref `name` holds.
    fn at(repo: &ScratchRepo, name: &str) -> Option<Rev> {
        crate::profiles::local_refs::LocalRefs::open(repo.path())
            .unwrap()
            .read_ref(name)
            .unwrap()
    }

    /// A commit is fetched by its id into the ref asked for, whichever of
    /// the remote's refs holds it, as the head a forge names for a pull
    /// request is, whatever its own ref for the request holds. One the
    /// remote does not hold is none, the remote's answer, asked once.
    #[test]
    fn a_commit_is_fetched_by_its_id_and_one_the_remote_lacks_is_none() {
        crate::in_kit(|kit, _| {
            let (world, repo, p, base) = cloned(&kit, "pushed-by-id");
            let head = super::fake::commit_over(&world.origin, &base, &[("w", "1\n")]);
            world.origin.set_ref("refs/heads/unit/w", &head);
            let dst = "refs/sluice/origin/pull/1";
            assert_eq!(p.fetch_commit(&head, dst).unwrap(), Some(head.clone()));
            assert_eq!(at(&repo, dst), Some(head));
            let none = Rev::new("0123456789abcdef0123456789abcdef01234567");
            let other = "refs/sluice/origin/pull/2";
            assert_eq!(p.fetch_commit(&none, other).unwrap(), None);
            assert_eq!(at(&repo, other), None);
            assert_eq!(world.remotes.made("fetch"), 2);
        })
    }

    /// A read fetches what another host pushed into the branch's tracking
    /// ref and moves no local branch; a branch the remote does not have
    /// reads as none.
    #[test]
    fn a_read_fetches_what_another_host_pushed_and_moves_no_branch() {
        crate::in_kit(|kit, _| {
            let (world, repo, p, base) = cloned(&kit, "pushed-read");
            let pushed = world.moved("main", &[("b", "2\n")]);
            assert_eq!(p.fetch("main").unwrap(), Some(pushed.clone()));
            assert_eq!(at(&repo, "refs/heads/main"), Some(base));
            assert_eq!(at(&repo, "refs/remotes/origin/main"), Some(pushed));
            assert_eq!(p.fetch("none").unwrap(), None);
        })
    }

    /// `a-remote-is-asked-once-a-tick-and-an-idle-one-once-a-minute@9a7d29380509`:
    /// an ask fetches every branch and sluice's records in one call, and,
    /// where the clone has no `refs/remotes/origin/HEAD`, reads the
    /// remote's HEAD once and sets it; a branch's read within the floor
    /// joins the ask with no call of its own, and a held read calls
    /// nothing; the first read a floor later asks again, in one call.
    #[test]
    fn an_ask_fetches_every_branch_and_the_records_in_one_call() {
        crate::in_kit(|kit, _| {
            let (world, repo, p, _) = cloned(&kit, "pushed-one-call");
            let main = world.on_origin("refs/heads/main").unwrap();
            let bolt = world.origin.commit(&[&main], &[("bolt", "1\n")]);
            world.origin.set_ref("refs/heads/bolt/x", &bolt);
            world.origin.set_ref("refs/sluice/lead/main", &bolt);
            world.origin.set_ref("refs/sluice/heads/x", &bolt);
            world.origin.set_ref("refs/sluice/runs/box", &bolt);
            let before = world.remotes.calls().len();
            p.ask().unwrap();
            let calls = world.remotes.calls();
            assert_eq!(calls.len(), before + 2, "a fetch, and the HEAD unset here");
            assert_eq!(
                calls[before + 1],
                ["ls-remote", "--symref", "origin", "HEAD"]
            );
            assert_eq!(
                p.local().default_branch_of("origin").unwrap().as_deref(),
                Some("main")
            );
            let line = calls[before].join(" ");
            let common = p.local().common_dir().unwrap();
            let copy = &super::super::fetches::copies(&common, &["origin".into()])[0];
            assert!(copy.began.is_some() && copy.ended.is_some(), "{copy:?}");
            assert_eq!(copy.refused, None);
            for spec in [
                "+refs/heads/*:refs/remotes/origin/*",
                "+refs/sluice/heads/*:refs/sluice-fetched/origin/heads/*",
                "+refs/sluice/combinations/*:refs/sluice-fetched/origin/combinations/*",
                "+refs/sluice/lead/*:refs/sluice-fetched/origin/lead/*",
            ] {
                assert!(line.contains(spec), "{line}");
            }
            assert!(line.contains("--prune"), "{line}");
            assert_eq!(at(&repo, "refs/remotes/origin/bolt/x"), Some(bolt.clone()));
            assert_eq!(
                at(&repo, "refs/sluice-fetched/origin/lead/main"),
                Some(bolt.clone())
            );
            assert_eq!(
                at(&repo, "refs/sluice-fetched/origin/heads/x"),
                Some(bolt.clone())
            );
            // The runs that an older sluice signed stay there as history.
            assert_eq!(at(&repo, "refs/sluice-fetched/origin/runs/box"), None);
            for _ in 0..20 {
                assert_eq!(p.fetch("bolt/x").unwrap(), Some(bolt.clone()));
                assert_eq!(p.held("main").unwrap(), Some(main.clone()));
            }
            assert_eq!(world.remotes.calls().len(), before + 2, "within the floor");
            let moved = world.moved("main", &[("b", "2\n")]);
            assert_eq!(p.held("main").unwrap(), Some(main.clone()), "as last asked");
            super::super::fetches::floor_passes();
            assert_eq!(p.fetch("main").unwrap(), Some(moved));
            assert_eq!(world.remotes.calls().len(), before + 3, "a floor later");
        })
    }

    /// Where the clone's `refs/remotes/origin/HEAD` is unset, an ask reads
    /// the remote's HEAD one time in each hour at most, and sets it.
    #[test]
    fn the_remotes_head_is_read_once_an_hour_where_unset() {
        crate::in_kit(|kit, _| {
            let (world, _repo, p, _) = cloned(&kit, "pushed-head");
            let heads = || world.remotes.made("ls-remote");
            p.ask().unwrap();
            assert_eq!(heads(), 1);
            p.local().delete_ref("refs/remotes/origin/HEAD").unwrap();
            assert_eq!(p.local().default_branch_of("origin").unwrap(), None);
            super::super::fetches::floor_passes();
            p.ask().unwrap();
            assert_eq!(heads(), 1, "within the hour");
            tokio::runtime::Handle::current()
                .block_on(tokio::time::advance(super::super::fetches::HEAD_EVERY));
            p.ask().unwrap();
            assert_eq!(heads(), 2, "an hour later");
            assert_eq!(
                p.local().default_branch_of("origin").unwrap().as_deref(),
                Some("main")
            );
        })
    }

    /// A push the lease allows lands on the remote, and leaves the host's
    /// copy where it was for a round to level, even while git holds the
    /// copy's lock.
    #[test]
    fn a_landing_lands_on_the_remote_and_leaves_the_copy_under_its_lock() {
        crate::in_kit(|kit, _| {
            let (world, repo, p, base) = cloned(&kit, "pushed-lands");
            let head = repo.commit(&[&base], &[("README", "scratch\n"), ("u", "1\n")]);
            let to = p.commit("main", &landing(&repo, &base, &head)).unwrap();
            let by = leads(&p, "main");
            std::fs::write(repo.git_dir().join("refs/heads/main.lock"), "").unwrap();
            assert_eq!(p.move_to("main", &by, &base, &to).unwrap(), Landed::Moved);
            assert_eq!(world.on_origin("refs/heads/main"), Some(to));
            assert_eq!(at(&repo, "refs/heads/main"), Some(base));
        })
    }

    /// A landing pushed after another host moved the branch is refused at
    /// its lease, made once, and reads as moved elsewhere, to what the
    /// remote holds; nothing moves.
    #[test]
    fn a_landing_after_the_branch_moved_is_elsewhere_and_made_once() {
        crate::in_kit(|kit, _| {
            let (world, repo, p, base) = cloned(&kit, "pushed-moved");
            let head = repo.commit(&[&base], &[("README", "scratch\n"), ("u", "1\n")]);
            let to = p.commit("main", &landing(&repo, &base, &head)).unwrap();
            let by = leads(&p, "main");
            let moved = world.moved("main", &[("b", "2\n")]);
            assert_eq!(
                p.move_to("main", &by, &base, &to).unwrap(),
                Landed::Elsewhere(Some(moved.clone()))
            );
            assert_eq!(world.remotes.made("push"), 2, "the take, and one push");
            assert_eq!(world.on_origin("refs/heads/main"), Some(moved));
            assert_eq!(at(&repo, "refs/heads/main"), Some(base));
        })
    }

    /// A push the forge's hook declines, with the branch where the landing
    /// expected it, is refused by the forge in its words whole and moves
    /// nothing; a session's branch it declines fails naming the remote's
    /// reason, which git's own error leaves out
    /// (`a-landing-the-forge-refused-is-held-with-its-words-for-its-submitters`).
    #[test]
    fn a_push_the_forge_declines_is_refused_in_its_words() {
        crate::in_kit(|kit, _| {
            let (world, repo, p, base) = cloned(&kit, "pushed-declined");
            let words = "push declined due to repository rule violations";
            for name in ["refs/heads/main", "refs/heads/unit/u"] {
                world.remotes.decline(world.origin.path(), name, words);
            }
            let head = repo.commit(&[&base], &[("README", "scratch\n"), ("u", "1\n")]);
            let err = format!("{:#}", p.push_branch(&head, "unit/u", None).unwrap_err());
            assert!(err.contains("pre-receive hook declined"), "{err}");
            let to = p.commit("main", &landing(&repo, &base, &head)).unwrap();
            let by = leads(&p, "main");
            match p.move_to("main", &by, &base, &to).unwrap() {
                Landed::Refused(said) => {
                    assert!(said.contains(words), "{said}");
                    assert!(said.contains("pre-receive hook declined"), "{said}");
                }
                other => panic!("{other:?}"),
            }
            assert_eq!(p.fetch("main").unwrap(), Some(base));
        })
    }

    /// A fetch from a remote whose address holds no repository is a
    /// refused read naming the remote, the ref asked for and git's words
    /// unchanged, with no note of sluice's.
    #[test]
    fn a_fetch_from_a_remote_not_there_is_a_refused_read_in_gits_words() {
        crate::in_kit(|kit, _| {
            let (world, _repo, p, _) = cloned(&kit, "pushed-not-there");
            let aside = world.origin.path().with_extension("aside");
            std::fs::rename(world.origin.path(), &aside).unwrap();
            let err = p.fetch("main").unwrap_err();
            std::fs::rename(&aside, world.origin.path()).unwrap();
            let refused = sluice_seams::read_refused(&err).expect("a refused read");
            assert_eq!(
                refused,
                &ReadRefused {
                    remote: "origin".into(),
                    asked: "refs/heads/main".into(),
                    said: format!(
                        "fatal: '{}' does not appear to be a git repository\n\
                         fatal: Could not read from remote repository.\n\n\
                         Please make sure you have the correct access rights\n\
                         and the repository exists.",
                        world.origin.path().display()
                    ),
                    note: None,
                }
            );
            assert_eq!(
                err.to_string(),
                format!("fetching main from origin failed: {}", refused.said)
            );
        })
    }

    /// A landing pushed to a remote out of reach goes unanswered, in git's
    /// words, and moves nothing; once the remote is back, the branch reads.
    #[test]
    fn a_landing_to_a_remote_out_of_reach_is_unanswered_and_moves_nothing() {
        crate::in_kit(|kit, _| {
            let (world, repo, p, base) = cloned(&kit, "pushed-unreachable");
            let head = repo.commit(&[&base], &[("README", "scratch\n"), ("u", "1\n")]);
            let to = p.commit("main", &landing(&repo, &base, &head)).unwrap();
            let by = leads(&p, "main");
            let aside = world.origin.path().with_extension("aside");
            std::fs::rename(world.origin.path(), &aside).unwrap();
            let push = p.move_to("main", &by, &base, &to);
            std::fs::rename(&aside, world.origin.path()).unwrap();
            match push.unwrap() {
                Landed::Unanswered(said) => {
                    assert!(said.contains("does not appear to be a git"), "{said}")
                }
                other => panic!("{other:?}"),
            }
            assert_eq!(at(&repo, "refs/heads/main"), Some(base.clone()));
            assert_eq!(p.fetch("main").unwrap(), Some(base));
        })
    }

    /// The lock a try held and the password it was given, for each try
    /// a way to the remote was asked for.
    type Tries = Mutex<Vec<(Option<std::path::PathBuf>, Option<String>)>>;

    /// A way to the remote that answers each try as `answer` says, given
    /// its reach, keeping each try's lock and password.
    struct Answering<F: Fn(&super::Reach<'_>) -> Tried + Send + Sync> {
        answer: F,
        tries: Tries,
    }

    impl<F: Fn(&super::Reach<'_>) -> Tried + Send + Sync> super::Transport for Answering<F> {
        fn call(&self, reach: &super::Reach<'_>, _: &super::Call<'_>) -> anyhow::Result<Tried> {
            self.tries.locked().push((
                reach.held.map(std::path::Path::to_path_buf),
                reach.speaker.as_ref().map(|s| s.given.password.clone()),
            ));
            Ok((self.answer)(reach))
        }

        fn reached(&self, _: &std::path::Path, url: &str) -> super::Reached {
            super::Reached {
                url: url.into(),
                header: false,
            }
        }

        fn settings(&self, git_dir: &std::path::Path) -> anyhow::Result<Settings> {
            super::fake::settings(git_dir)
        }

        fn ssh(&self, _: &Settings, host: &super::SshHost) -> anyhow::Result<String> {
            Ok(super::fake::plain(host))
        }
    }

    /// The pushed refs of `repo`'s `origin`, reached as `identity` where
    /// there is one, under `policy`, each try answered as `answer` says,
    /// each program run through `programs`.
    fn answered_by<F: Fn(&super::Reach<'_>) -> Tried + Send + Sync + 'static>(
        programs: crate::programs::Programs,
        repo: &ScratchRepo,
        identity: Option<std::sync::Arc<dyn Identity>>,
        policy: Policy,
        answer: F,
    ) -> (super::PushedRefs, std::sync::Arc<Answering<F>>) {
        let way = std::sync::Arc::new(Answering {
            answer,
            tries: Mutex::default(),
        });
        let p = super::PushedRefs::open_through(
            repo.path(),
            "origin",
            identity.map(|i| (i, std::path::PathBuf::from("sluice"))),
            std::sync::Arc::new(policy),
            way.clone(),
            programs,
        )
        .unwrap();
        (p, way)
    }

    /// The try `attempt` is, as a way to the remote answers it.
    fn tried(attempt: Attempt) -> Tried {
        match attempt {
            Attempt::Ran(tried) => tried,
            Attempt::Held(_) => unreachable!("a way answers a try it ran"),
        }
    }

    /// A read the remote refuses on the identity's token and on
    /// each made afresh, until the policy's time is spent, is a refused
    /// read in git's words, sluice's note beside them naming each refused
    /// token in the order tried, and no token in either.
    #[test]
    fn a_read_refused_on_every_token_is_refused_naming_each_apart() {
        crate::in_kit(|kit, programs| {
            let (repo, _, _) = on_origin(&kit, "pushed-refused-tokens");
            let fake = std::sync::Arc::new(Fake::default());
            let (p, way) = answered_by(
                programs.clone(),
                &repo,
                Some(fake.clone()),
                recorded(),
                |_| tried(not_found()),
            );
            let err = p.fetch("main").unwrap_err();
            let tries = way.tries.locked().clone();
            assert!(tries.len() > 2, "more than two tries: {}", tries.len());
            let given: Vec<Option<String>> = tries.into_iter().map(|(_, p)| p).collect();
            let tokens: Vec<Option<String>> =
                (0..given.len()).map(|n| Some(fake.token(n))).collect();
            assert_eq!(given, tokens, "a fresh token each try");
            let refused = sluice_seams::read_refused(&err).expect("a refused read");
            assert_eq!(refused.asked, "refs/heads/main");
            assert!(
                refused.said.contains("Repository not found."),
                "{refused:?}"
            );
            assert!(!refused.said.contains("refused the fake's"), "{refused:?}");
            let each: Vec<String> = (0..given.len())
                .map(|n| format!("the fake's token number {n}"))
                .collect();
            let note = format!("origin refused {}", each.join(", then "));
            assert_eq!(refused.note.as_deref(), Some(note.as_str()));
            let said = format!("{err:#}");
            assert!(!said.contains("t-1"), "a report carries no token: {said}");
        })
    }

    /// A read whose request for the remote's refs is answered 503 is
    /// tried again on the same token, and reads once the remote answers.
    #[test]
    fn a_read_answered_503_is_tried_again_on_the_same_token() {
        let fake = Fake::default();
        let s = speaker(&fake);
        let (called, given) = call(
            &recorded(),
            Kind::Read,
            Some(&s),
            vec![unavailable(), unavailable(), done()],
        );
        assert!(called.unwrap().out.status.success());
        let passwords: Vec<_> = given.iter().map(|(_, p)| p.clone()).collect();
        assert_eq!(passwords, vec![Some("t".to_string()); 3]);
        assert_eq!(
            fake.renewed.load(std::sync::atomic::Ordering::SeqCst),
            0,
            "a 503 buys no token"
        );
    }

    /// `name` in the repository at `git_dir` set to `to`, as a fetch sets
    /// it.
    fn fetched_into(git_dir: &std::path::Path, name: &str, to: &Rev) {
        crate::profiles::local_refs::LocalRefs::open(git_dir)
            .unwrap()
            .write_ref(name, to)
            .unwrap();
    }

    /// One fetch at a time in a repository. A fetch whose repository's fetch
    /// lock another holds waits, asking the remote nothing, and reads once
    /// the lock is let go; its try holds the lock and names it to its git.
    #[test]
    fn a_fetch_waits_for_another_fetch_of_its_repository() {
        crate::in_kit(|kit, programs| {
            let (repo, _, base) = on_origin(&kit, "pushed-fetch-lock");
            // The remote's HEAD as the clone holds it, so the ask makes its
            // one fetch alone.
            crate::profiles::local_refs::LocalRefs::open(repo.path())
                .unwrap()
                .write_symbolic("refs/remotes/origin/HEAD", "refs/remotes/origin/main")
                .unwrap();
            let lock_path = repo.git_dir().join("sluice-fetch.lock");
            let held = std::fs::File::create(&lock_path).unwrap();
            held.lock().unwrap();
            let other = std::sync::Arc::new(Mutex::new(Some(held)));
            let let_go = other.clone();
            let policy = Policy::command()
                .trying_for(Duration::from_millis(1))
                .pausing(
                    move |_| {
                        let_go.locked().take();
                        true
                    },
                    crate::kit_instant,
                );
            let named = lock_path.clone();
            let tip = base.clone();
            let (p, way) = answered_by(programs.clone(), &repo, None, policy, move |reach| {
                assert_eq!(reach.held, Some(named.as_path()), "the try names its lock");
                let probe = std::fs::File::open(&named).unwrap();
                assert!(probe.try_lock().is_err(), "the try holds the lock");
                fetched_into(reach.git_dir, "refs/remotes/origin/main", &tip);
                tried(done())
            });
            assert_eq!(p.fetch("main").unwrap(), Some(base));
            assert!(other.locked().is_none(), "the other fetch let go first");
            assert_eq!(way.tries.locked().len(), 1, "no try beside the other");
        })
    }

    /// A fetch whose every try outlasts the limit of one is tried again, and
    /// once the policy's time is spent is a refused read in sluice's words;
    /// the repository's fetch lock is free once it fails.
    #[test]
    fn a_fetch_whose_tries_all_stop_is_refused_and_lets_its_lock_go() {
        crate::in_kit(|kit, programs| {
            let (repo, _, _) = on_origin(&kit, "pushed-fetch-stopped");
            let policy = Policy::command()
                .recording()
                .trying_for(Duration::from_millis(300));
            let (p, way) = answered_by(programs.clone(), &repo, None, policy, |_| tried(stopped()));
            let err = p.fetch("main").unwrap_err();
            assert!(way.tries.locked().len() > 1, "tried again");
            let refused = sluice_seams::read_refused(&err).expect("a refused read");
            assert!(
                refused.said.ends_with(
                    "git fetch with origin was still going after 300ms, the most a try may take, \
                     and was stopped"
                ),
                "{}",
                refused.said
            );
            let lock = std::fs::File::open(repo.git_dir().join("sluice-fetch.lock")).unwrap();
            assert!(lock.try_lock().is_ok(), "the fetch lock outlived the fetch");
        })
    }

    /// A push the remote refused on a credential git sent of its own,
    /// never asking sluice's helper for the identity's, is the remote's
    /// answer: made once, with no token bought afresh, since git would
    /// send the same, and said as what git sent, never as the identity's
    /// token refused.
    #[test]
    fn a_push_refused_on_a_credential_git_sent_of_its_own_is_made_once() {
        let fake = Fake::default();
        let s = speaker(&fake);
        let mut unasked = tried(not_found());
        unasked.asked = false;
        let (called, given) = call(
            &recorded(),
            Kind::Push,
            Some(&s),
            vec![Attempt::Ran(unasked), done()],
        );
        let called = called.unwrap();
        assert_eq!(given.len(), 1, "one push");
        assert_eq!(called.judged, Some(Judged::Answered));
        assert_eq!(called.note.as_deref(), Some("git sent its own"));
        assert_eq!(
            fake.renewed.load(std::sync::atomic::Ordering::SeqCst),
            0,
            "no token bought afresh"
        );
    }

    /// A branch is made on its remote at the revision asked for, leased on
    /// its absence, so a second making finds it there and moves nothing; its
    /// removal, leased on the revision it holds, takes it from the remote
    /// and its copy and tracking ref from here.
    #[test]
    fn a_branch_is_made_on_its_remote_and_removed_with_its_copies() {
        crate::in_kit(|kit, _| {
            let (world, repo, p, base) = cloned(&kit, "pushed-make");
            assert_eq!(p.make("bolt/x", &base).unwrap(), Moved::Moved);
            assert_eq!(world.on_origin("refs/heads/bolt/x"), Some(base.clone()));
            let elsewhere = repo.commit(&[&base], &[("README", "scratch\n"), ("o", "1\n")]);
            assert_eq!(
                p.make("bolt/x", &elsewhere).unwrap(),
                Moved::Elsewhere(Some(base.clone()))
            );
            assert_eq!(world.on_origin("refs/heads/bolt/x"), Some(base.clone()));
            assert_eq!(p.level("bolt/x", None, &base).unwrap(), Moved::Moved);
            assert_eq!(at(&repo, "refs/remotes/origin/bolt/x"), Some(base.clone()));
            let by = leads(&p, "bolt/x");
            assert_eq!(p.remove("bolt/x", &by, &base).unwrap(), Landed::Moved);
            assert_eq!(world.on_origin("refs/sluice/lead/bolt/x"), None);
            assert_eq!(world.on_origin("refs/heads/bolt/x"), None);
            assert_eq!(at(&repo, "refs/heads/bolt/x"), None);
            assert_eq!(at(&repo, "refs/remotes/origin/bolt/x"), None);
        })
    }

    /// An identity that reaches a repository on GitHub over HTTPS, whatever
    /// its remote's address, as GitHub's app does.
    struct OverHttps;

    impl Identity for OverHttps {
        fn name(&self) -> String {
            "an app".into()
        }

        fn url(&self, remote_url: &str) -> Option<String> {
            crate::profiles::github::Repo::from_url(remote_url).map(|repo| repo.https())
        }

        fn credentials(&self, _: &str) -> anyhow::Result<Credentials> {
            Ok(Credentials {
                username: "app".into(),
                password: "token".into(),
                about: "the app's token".into(),
            })
        }

        fn renew(&self, url: &str, _: &str) -> anyhow::Result<Credentials> {
            self.credentials(url)
        }

        fn author(&self, _: &str) -> anyhow::Result<Author> {
            Ok(fake_author())
        }
    }

    /// The app's fetch goes to the HTTPS address of a remote over SSH, so a
    /// setting for that address alone is what moves it: the repository is
    /// refused by the app's own way, with both addresses and the setting, and
    /// what the fetch brought is not taken for the remote's. The host's own
    /// credentials go over SSH, which the setting leaves as it is.
    #[test]
    fn a_fetch_by_the_app_is_judged_by_the_address_that_it_goes_to() {
        crate::in_kit(|kit, _| {
            let world = super::fake::World::new(&kit, "pr-app-way", &[("README", "x")])
                .at("git@github.com:acme/shop.git");
            let (shop, site) = (
                "https://github.com/acme/shop.git",
                "https://github.com/acme/site.git",
            );
            for at in [shop, site] {
                world.remotes.serve(at, world.origin.path());
            }
            let repo = world.clone("a");
            let p = world.pushed_as(&repo, Some(std::sync::Arc::new(OverHttps)));
            p.ask().unwrap();
            assert_eq!(world.remotes.last_reached(), shop);
            let address = |p: &super::PushedRefs| p.repository().map(|at| at.unwrap().to_string());
            assert_eq!(address(&p).unwrap(), "https://github.com/acme/shop");

            repo.config(&format!("[url \"{site}\"]\n\tinsteadOf = {shop}\n"));
            super::super::fetches::floor_passes();
            p.ask().unwrap();
            assert_eq!(world.remotes.last_reached(), site);
            for said in [address(&p).unwrap_err(), p.fetched_here(false).unwrap_err()] {
                let said = format!("{said:#}");
                for part in [
                    "https://github.com/acme/shop",
                    "https://github.com/acme/site",
                    "acme/site.git.insteadOf = ",
                ] {
                    assert!(said.contains(part), "{part} is not in: {said}");
                }
            }
            assert_eq!(
                address(&world.pushed(&repo)).unwrap(),
                "https://github.com/acme/shop"
            );
        })
    }

    /// A computer with no ssh, whose remote is an SSH address that the app
    /// reaches over HTTPS: the app's way gives the host, so the repository is
    /// read, a fetch is known to be of it, and a push is made. With the host's
    /// own credentials git itself needs ssh, and the repository is refused.
    #[test]
    fn a_computer_with_no_ssh_reads_the_repository_by_the_apps_way() {
        crate::in_kit(|kit, _| {
            let shop = "https://github.com/acme/shop.git";
            let world = super::fake::World::new(&kit, "pr-no-ssh", &[("README", "x")])
                .at("git@github.com:acme/shop.git");
            world.remotes.serve(shop, world.origin.path());
            world.remotes.no_ssh("github.com");
            let repo = world.clone("a");
            let p = world.pushed_as(&repo, Some(std::sync::Arc::new(OverHttps)));
            p.fetched_here(true).unwrap();
            let at = p.repository().unwrap().unwrap().to_string();
            assert_eq!(at, "https://github.com/acme/shop");
            let main = world.on_origin("refs/heads/main").unwrap();
            p.push_branch(&main, "x", None).unwrap();
            assert_eq!(world.on_origin("refs/heads/x"), Some(main));
            assert_eq!(world.remotes.last_reached(), shop);
            let own = format!("{:#}", world.pushed(&repo).repository().unwrap_err());
            assert!(own.contains("which host `github.com` is"), "{own}");
        })
    }

    /// Two repositories on `https://github.com/`, `o/a` and `o/b`, each a
    /// host's clone of its own origin served there through one fake way,
    /// their reads held under the user's own directory `<name>-u`: the way,
    /// and each one's address, origin, clone and pushed refs.
    fn on_github(
        kit: &weir_resident::kit::Kit,
        programs: &crate::programs::Programs,
        name: &str,
        policy: Policy,
    ) -> (
        std::sync::Arc<super::fake::Remotes>,
        [(String, ScratchRepo, ScratchRepo, super::PushedRefs); 2],
    ) {
        let way = super::fake::Remotes::new();
        let user = super::super::fetches::UserDir::at(kit.state().join(format!("{name}-u")));
        let policy = std::sync::Arc::new(policy);
        let clone = |repo: &str| {
            let origin = ScratchRepo::new(kit.state(), &format!("{name}-{repo}-origin"));
            let main = origin.commit(&[], &[("README", repo)]);
            origin.set_ref("refs/heads/main", &main);
            let address = format!("https://github.com/o/{repo}");
            way.serve(&address, origin.path());
            let clone = ScratchRepo::new(kit.state(), &format!("{name}-{repo}"));
            clone.config(&format!(
                "[remote \"origin\"]\n\turl = {address}\n\tfetch = {}\n",
                super::fake::TRACKING
            ));
            let p = super::PushedRefs::open_through(
                clone.path(),
                "origin",
                None,
                policy.clone(),
                way.clone(),
                programs.clone(),
            )
            .unwrap()
            .sharing(Some(user.clone()));
            (address, origin, clone, p)
        };
        let both = [clone("a"), clone("b")];
        (way, both)
    }

    /// `sluice-host-alone-fetches-and-only-when-an-act-asks@34b95f7bcec1`,
    /// item 4: once GitHub refuses `o/a`'s rate, `o/b`'s ask and a fetch of
    /// a head by its id from `o/b` are held, each failing in the remote's
    /// words with no fetch made.
    #[test]
    fn a_held_remote_host_is_read_by_no_try() {
        crate::in_kit(|kit, programs| {
            let (way, [(a_at, _, _, a), (b_at, b_origin, _, b)]) =
                on_github(&kit, &programs, "held", Policy::command().recording());
            let rate = "fatal: unable to access 'https://github.com/o/a/': \
                        The requested URL returned error: 429";
            way.refuse(&a_at, rate);
            let refused = a.ask().unwrap_err();
            assert_eq!(sluice_seams::read_refused(&refused).unwrap().said, rate);
            assert!(way.made_to(&a_at, "fetch") > 0, "o/a's fetch was made");

            let held = b.ask().unwrap_err();
            let r = sluice_seams::read_refused(&held).expect("a refused read");
            assert_eq!(r.said, rate, "in the remote's words");
            assert!(
                r.note
                    .as_deref()
                    .unwrap_or_default()
                    .contains("github.com is held"),
                "{r:?}"
            );
            let head = b_origin.commit(&[], &[("w", "1\n")]);
            b_origin.set_ref("refs/heads/unit/w", &head);
            let held = b
                .fetch_commit(&head, "refs/sluice/origin/pull/1")
                .unwrap_err();
            let r = sluice_seams::read_refused(&held).expect("a refused read");
            assert_eq!(r.said, rate);
            assert_eq!(r.asked, head.as_str(), "it names the head it read");
            assert_eq!(way.made_to(&b_at, "fetch"), 0, "no fetch of o/b was made");
            assert_eq!(way.made_to(&b_at, "ls-remote"), 0);
        })
    }

    /// `sluice-host-alone-fetches-and-only-when-an-act-asks@34b95f7bcec1`,
    /// item 4: once GitHub refuses `o/a`'s rate, `o/b`'s remote holds an
    /// ask back with the hold's refusal, as `o/b`'s ask would get it, so the
    /// cloud's asks of `o/b`'s previews wait out the hold; before it, `o/b`
    /// held nothing back.
    #[test]
    fn a_hold_of_the_remote_host_holds_asks_back() {
        crate::in_kit(|kit, programs| {
            let (way, [(a_at, _, _, a), (b_at, _, _, b)]) =
                on_github(&kit, &programs, "holds", Policy::command().recording());
            assert!(b.holds_back().is_none(), "no hold yet");
            let rate = "fatal: unable to access 'https://github.com/o/a/': \
                        The requested URL returned error: 429";
            way.refuse(&a_at, rate);
            assert!(a.ask().is_err());
            assert_eq!(a.holds_back().map(|r| r.said), Some(rate.to_string()));

            let r = b.holds_back().expect("o/b held back by github.com's hold");
            assert_eq!(r.said, rate, "in the remote's words");
            assert!(
                r.note
                    .as_deref()
                    .unwrap_or_default()
                    .contains("github.com is held"),
                "{r:?}"
            );
            let asked = b.ask().unwrap_err();
            assert_eq!(
                sluice_seams::read_refused(&asked).map(|a| (&a.said, &a.note)),
                Some((&r.said, &r.note)),
                "as o/b's ask gets it"
            );
            assert_eq!(way.made_to(&b_at, "fetch"), 0, "no fetch of o/b was made");
        })
    }

    /// `sluice-host-alone-fetches-and-only-when-an-act-asks@34b95f7bcec1`,
    /// item 4: while four reads of remotes hold the host's slots, a landing
    /// is pushed at once, taking none, and a fetch asked then waits until
    /// one of the four ends, and is made.
    #[test]
    fn a_push_waits_for_no_read_of_a_remote() {
        crate::in_kit(|kit, programs| {
            use std::sync::atomic::{AtomicUsize, Ordering};
            let slots = super::super::fetches::UserDir::at(kit.state().join("pushes-u"))
                .slots()
                .unwrap();
            let held = std::sync::Arc::new(Mutex::new(Vec::new()));
            let paused = std::sync::Arc::new(AtomicUsize::new(0));
            let (let_go, pauses) = (held.clone(), paused.clone());
            let policy = Policy::command()
                .trying_for(Duration::from_millis(1))
                .pausing(
                    move |_| {
                        pauses.fetch_add(1, Ordering::SeqCst);
                        let_go.locked().pop();
                        true
                    },
                    crate::kit_instant,
                );
            let (way, [(at, origin, clone, a), _]) = on_github(&kit, &programs, "pushes", policy);
            a.ask().unwrap();
            let base = crate::profiles::local_refs::LocalRefs::open(origin.path())
                .unwrap()
                .read_ref("refs/heads/main")
                .unwrap()
                .unwrap();
            let by = leads(&a, "main");
            let (fetches, pushes) = (way.made_to(&at, "fetch"), way.made_to(&at, "push"));
            for _ in 0..4 {
                let slot = slots.take(Duration::ZERO).unwrap().expect("a free slot");
                held.locked().push(slot);
            }
            assert!(
                slots.take(Duration::ZERO).unwrap().is_none(),
                "four reads run"
            );

            let head = clone.commit(&[&base], &[("README", "scratch\n"), ("w", "1\n")]);
            let to = a.commit("main", &landing(&clone, &base, &head)).unwrap();
            assert_eq!(a.move_to("main", &by, &base, &to).unwrap(), Landed::Moved);
            assert_eq!(way.made_to(&at, "push"), pushes + 1, "the push ran");
            assert_eq!(paused.load(Ordering::SeqCst), 0, "at once");
            assert_eq!(held.locked().len(), 4, "while the four held their slots");

            super::super::fetches::floor_passes();
            a.ask().unwrap();
            assert_eq!(held.locked().len(), 3, "one of the four ended first");
            assert!(paused.load(Ordering::SeqCst) >= 1, "the fetch waited");
            assert_eq!(way.made_to(&at, "fetch"), fetches + 1, "and was made");
        })
    }

    /// A tag the copy lacks, or holds at another commit, is read from the
    /// branch's remote by its own ref, an annotated one as its commit, and
    /// the copy's own tags stay as they were. A commit is read whole or
    /// shortened; a branch's name, a shortened commit two commits begin
    /// with, and a name of nothing are each told apart.
    #[test]
    fn a_tag_the_copy_lacks_is_read_from_the_remote() {
        crate::in_kit(|kit, _| {
            let remote = ScratchRepo::new(kit.state(), "remote");
            let one = remote.commit(&[], &[("README", "one\n")]);
            // Two commits that begin with the same four characters.
            let mut seen: std::collections::BTreeMap<String, Rev> = Default::default();
            let mut last = one.clone();
            let twin = loop {
                let next = remote.commit(&[&last], &[("README", &format!("{}\n", seen.len()))]);
                last = next.clone();
                if let Some(_twin) = seen.insert(next.as_str()[..4].into(), next.clone()) {
                    break next.as_str()[..4].to_string();
                }
            };
            remote.set_ref("refs/heads/main", &last);
            remote.set_ref("refs/tags/v0.42.0", &one);
            remote.set_ref("refs/tags/moved", &last);

            let copy = ScratchRepo::new(kit.state(), "copy");
            copy.config(&format!(
                "[remote \"origin\"]\n\turl = {}\n",
                remote.path().display()
            ));
            let way = super::fake::Remotes::new();
            let p = super::PushedRefs::open_through(
                copy.path(),
                "origin",
                None,
                std::sync::Arc::new(crate::retry::Policy::round()),
                way.clone(),
                crate::kit_programs(&kit),
            )
            .unwrap();
            p.fetch("main").unwrap();
            copy.set_ref("refs/tags/moved", &one);

            let named = |revision: &str| p.named("main", revision).unwrap();
            assert_eq!(named("v0.42.0"), Is::Commit(one.clone()));
            assert_eq!(named("refs/tags/v0.42.0"), Is::Commit(one.clone()));
            assert_eq!(named("moved"), Is::Commit(last.clone()));
            assert!(way
                .calls()
                .iter()
                .any(|l| l.iter().any(|a| a.starts_with("+refs/tags/v0.42.0:"))));
            assert_eq!(p.read_ref("refs/tags/v0.42.0").unwrap(), None);
            assert_eq!(p.read_ref("refs/tags/moved").unwrap(), Some(one.clone()));
            assert!(p
                .local
                .refs_under("refs/sluice-fetched/")
                .unwrap()
                .iter()
                .all(|(name, _)| !name.contains("/tag/")));

            assert_eq!(named(one.as_str()), Is::Commit(one.clone()));
            assert_eq!(named(&one.as_str()[..12]), Is::Commit(one.clone()));
            assert_eq!(named("main"), Is::Branch);
            assert_eq!(named("refs/heads/main"), Is::Branch);
            assert_eq!(named(&twin), Is::NotUnique);
            assert_eq!(named(&"0".repeat(40)), Is::Nothing);
            assert_eq!(named("v9"), Is::Nothing);
            assert_eq!(named("no:such *"), Is::Nothing);
        })
    }

    /// satisfies: `a-read-of-sluice-changes-nothing`: a revision read on the
    /// host alone names a commit, a tag of the host's own and a branch, and
    /// nothing for a tag that only the remote holds. It calls no remote, and
    /// leaves the host's refs as they were.
    #[test]
    fn a_tag_only_the_remote_holds_is_not_named_here() {
        crate::in_kit(|kit, _| {
            let remote = ScratchRepo::new(kit.state(), "remote");
            let one = remote.commit(&[], &[("README", "one\n")]);
            let last = remote.commit(&[&one], &[("README", "two\n")]);
            remote.set_ref("refs/heads/main", &last);
            remote.set_ref("refs/tags/v0.42.0", &one);
            remote.set_ref("refs/tags/moved", &last);

            let copy = ScratchRepo::new(kit.state(), "copy");
            copy.config(&format!(
                "[remote \"origin\"]\n\turl = {}\n",
                remote.path().display()
            ));
            let way = super::fake::Remotes::new();
            let p = super::PushedRefs::open_through(
                copy.path(),
                "origin",
                None,
                std::sync::Arc::new(crate::retry::Policy::round()),
                way.clone(),
                crate::kit_programs(&kit),
            )
            .unwrap();
            p.fetch("main").unwrap();
            copy.set_ref("refs/tags/moved", &one);

            let (calls, refs) = (way.calls().len(), p.local.refs_under("refs/").unwrap());
            let named = |revision: &str| p.named_here("main", revision).unwrap();
            assert_eq!(named("v0.42.0"), Is::Nothing);
            assert_eq!(named("refs/tags/v0.42.0"), Is::Nothing);
            assert_eq!(named("moved"), Is::Commit(one.clone()), "the host's own");
            assert_eq!(named(one.as_str()), Is::Commit(one.clone()));
            assert_eq!(named(&last.as_str()[..12]), Is::Commit(last.clone()));
            assert_eq!(named("main"), Is::Branch);
            assert_eq!(way.calls().len(), calls, "the remote was asked");
            assert_eq!(p.local.refs_under("refs/").unwrap(), refs);
        })
    }
}
