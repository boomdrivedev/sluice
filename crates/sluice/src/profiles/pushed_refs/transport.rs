//! The way to a remote: the three calls the `pushed refs` profile makes
//! to it, a fetch, a push and a listing, one try each (C.4; 134). The
//! real way is git, [`Git`]; a unit test's fake moves refs and objects
//! between repositories built in its own process, so the logic around the
//! calls, sluice's retries and credentials, how records are laid out as
//! refs and how a refusal is read, is proven with no process
//! (`logic-is-tested-as-units-and-few-tests-run-the-binary@aaa03cb1719c`).
//! Each call answers as git does, with its exit, what it printed and
//! whether its limit came first, so the profile reads every way's answer
//! the same. The end-to-end set's contract test of the way runs these
//! calls against real git and checks the answers the fake gives.

use std::path::{Path, PathBuf};
use std::process::Output;
use std::time::Duration;

use anyhow::{Context, Result};

use super::{command, FETCH_HELD_VAR};
use crate::identity::{Credentials, ASKED_VAR, PASSWORD_VAR, USERNAME_VAR};

/// One call to a remote, as git makes it after its own flags.
#[derive(Clone, Copy, Debug)]
pub enum Call<'a> {
    /// `git fetch --quiet --no-tags --no-write-fetch-head [--prune]
    /// <remote> <refspecs>`: each refspec `[+]<src>:<dst>`, its source a
    /// ref or a pattern ending in `*`. With `prune`, a local ref under a
    /// pattern's destination that the remote no longer holds is removed.
    Fetch {
        refspecs: &'a [&'a str],
        prune: bool,
    },
    /// `git push --porcelain --no-verify
    /// [--force-with-lease=<ref>:<expected>] <remote> <refspec>`: the
    /// refspec `[+]<revision>:<ref>`, or `:<ref>` for a removal; the lease
    /// the ref and the revision it must hold, empty for none.
    Push {
        refspec: &'a str,
        lease: Option<(&'a str, &'a str)>,
    },
    /// `git ls-remote --refs <remote> <patterns>`: each ref whose whole
    /// name a pattern matches, `*` matching any run of characters.
    List { patterns: &'a [&'a str] },
}

impl Call<'_> {
    /// The call's command line, after `git`, reaching `remote`.
    pub fn line(&self, remote: &str) -> Vec<String> {
        let mut line: Vec<String> = Vec::new();
        match self {
            Call::Fetch { refspecs, prune } => {
                line.extend(
                    ["fetch", "--quiet", "--no-tags", "--no-write-fetch-head"].map(String::from),
                );
                if *prune {
                    line.push("--prune".into());
                }
                line.push(remote.into());
                line.extend(refspecs.iter().map(|s| s.to_string()));
            }
            Call::Push { refspec, lease } => {
                line.extend(["push", "--porcelain", "--no-verify"].map(String::from));
                if let Some((name, expected)) = lease {
                    line.push(format!("--force-with-lease={name}:{expected}"));
                }
                line.push(remote.into());
                line.push(refspec.to_string());
            }
            Call::List { patterns } => {
                line.extend(["ls-remote", "--refs"].map(String::from));
                line.push(remote.into());
                line.extend(patterns.iter().map(|s| s.to_string()));
            }
        }
        line
    }
}

/// One try's way to the remote, as the profile makes it.
pub struct Reach<'a> {
    /// The repository's git directory, and its common one.
    pub git_dir: &'a Path,
    pub common_dir: &'a Path,
    /// The remote's name, or the address sluice's identity reaches it by.
    pub remote: &'a str,
    /// sluice's identity, where the try reaches the remote as one: the
    /// helper git asks for its credentials, the address, and the
    /// credentials the helper gives. `None` for the host's own.
    pub speaker: Option<Speaking<'a>>,
    /// The repository's fetch lock, where the try is a fetch that holds
    /// it, named to git and every process git runs (record 0110).
    pub held: Option<&'a Path>,
    /// The most the try may take (record 0109).
    pub limit: Duration,
}

/// sluice's identity on the remote for one try ([`Reach::speaker`]).
pub struct Speaking<'a> {
    pub helper: &'a str,
    pub url: &'a str,
    pub given: &'a Credentials,
}

/// One try of a call: what the remote's tool printed and how it exited,
/// whether the try's limit came first and ended it, and whether it asked
/// sluice's helper for the speaker's credentials.
pub struct Tried {
    pub out: Output,
    pub stopped: bool,
    pub asked: bool,
}

/// Where git reaches a remote at an address once its configuration
/// rewrote it (`url.<base>.insteadOf`), and whether that configuration
/// stores a header for the address reached, apart from the one a call
/// empties for the address it names.
pub struct Reached {
    pub url: String,
    pub header: bool,
}

/// The way to a remote: one try of each call, answered as git answers it,
/// and git's reading of the address a call reaches.
pub trait Transport: Send + Sync {
    fn call(&self, reach: &Reach<'_>, call: &Call<'_>) -> Result<Tried>;

    /// Where a call to `url` from the repository at `git_dir` reaches the
    /// remote, read with nothing sent to it (record 0019 as amended
    /// 2026-11-18): `url` itself where nothing rewrites it or the reading
    /// fails.
    fn reached(&self, git_dir: &Path, url: &str) -> Reached;
}

/// The real way to a remote: git, carrying the host's credential helpers
/// and SSH setup, or, as sluice's identity, that identity's credentials
/// alone, run through the child call that what builds the profile gives.
pub struct Git(pub crate::programs::Programs);

impl Transport for Git {
    /// git for the remote, one try: with the host's own credentials where
    /// the reach has no speaker, and otherwise with the speaker's helper
    /// alone, given them. A fetch holding the repository's fetch lock
    /// names it to its git and so to every process its git runs (record
    /// 0110). It runs in a process group of its own for as long as a try
    /// may take: what git printed, and `stopped` where that limit came
    /// first and the group was ended, the remote's helper and any hook
    /// with it (134; record 0109).
    ///
    /// As a speaker, git is given the speaker's credentials alone: the
    /// host's helpers are emptied, and the headers git's configuration
    /// holds for the speaker's address with them, as `actions/checkout`
    /// stores its job's token there, on the call's command line, the most
    /// specific match for the address and the last read (record 0019 as
    /// amended 2026-11-18). The try says whether git asked the speaker's
    /// helper for the credentials: one that did not sent the remote
    /// whatever git found itself, the helper marking a file the call made
    /// for it ([`ASKED_VAR`]).
    fn call(&self, reach: &Reach<'_>, call: &Call<'_>) -> Result<Tried> {
        let line = call.line(reach.remote);
        let args: Vec<&str> = line.iter().map(String::as_str).collect();
        let (helper, headers);
        let mut asked = None;
        let mut cmd = match &reach.speaker {
            Some(s) => {
                helper = format!("credential.helper={}", s.helper);
                headers = format!("http.{}.extraheader=", s.url);
                let mut all = vec!["-c", "credential.helper=", "-c", &helper, "-c", &headers];
                all.extend(&args);
                let mut cmd = command(&self.0, reach.git_dir, &all);
                let mark = Asked::make(reach.common_dir)?;
                cmd.env(USERNAME_VAR, &s.given.username)
                    .env(PASSWORD_VAR, &s.given.password)
                    .env(ASKED_VAR, &mark.path);
                asked = Some(mark);
                cmd
            }
            None => command(&self.0, reach.git_dir, &args),
        };
        if let Some(lock) = reach.held {
            cmd.env(FETCH_HELD_VAR, lock);
        }
        // sluice halts no try: its limit alone stops one, so a try runs its
        // command and has an exit.
        let ended = self
            .0
            .ended(weir_resident::children::Call::new("git", cmd).with_limit(reach.limit))
            .with_context(|| format!("running git {}", args.join(" ")))?;
        let status = ended
            .status
            .with_context(|| format!("git {} ran no process", args.join(" ")))?;
        Ok(Tried {
            out: Output {
                status,
                stdout: ended.stdout,
                stderr: ended.stderr,
            },
            stopped: ended.stopped.is_some(),
            asked: asked.is_some_and(|m| m.marked()),
        })
    }

    /// git's own reading of the address, `git ls-remote --get-url`, and of
    /// a header stored for the address a rewrite reached, `git config
    /// --get-urlmatch http.extraheader`, which the header a call empties
    /// for its own address does not cover.
    fn reached(&self, git_dir: &Path, url: &str) -> Reached {
        let reached = self
            .0
            .output(
                "git",
                command(&self.0, git_dir, &["ls-remote", "--get-url", url]),
            )
            .ok()
            .filter(|o| o.status.success())
            .map(|o| String::from_utf8_lossy(&o.stdout).trim().to_string())
            .filter(|u| !u.is_empty())
            .unwrap_or_else(|| url.to_string());
        let header = reached != url
            && self
                .0
                .output(
                    "git",
                    command(
                        &self.0,
                        git_dir,
                        &["config", "--get-urlmatch", "http.extraheader", &reached],
                    ),
                )
                .is_ok_and(|o| o.status.success() && !o.stdout.trim_ascii().is_empty());
        Reached {
            url: reached,
            header,
        }
    }
}

/// The file a git call as sluice's identity names to its helper in
/// [`ASKED_VAR`], which the helper marks once it gives git the
/// credentials: made empty, for this user alone, in the repository's
/// common git directory, and removed with the try.
struct Asked {
    path: PathBuf,
}

impl Asked {
    /// A file of its own in `dir`, made afresh.
    fn make(dir: &Path) -> Result<Asked> {
        use std::os::unix::fs::OpenOptionsExt as _;
        use std::sync::atomic::{AtomicU64, Ordering};
        static MADE: AtomicU64 = AtomicU64::new(0);
        loop {
            let n = MADE.fetch_add(1, Ordering::Relaxed);
            let path = dir.join(format!("sluice-asked-{}-{n}", std::process::id()));
            match std::fs::OpenOptions::new()
                .write(true)
                .create_new(true)
                .mode(0o600)
                .open(&path)
            {
                Ok(_) => return Ok(Asked { path }),
                Err(e) if e.kind() == std::io::ErrorKind::AlreadyExists => continue,
                Err(e) => return Err(e).with_context(|| format!("making {}", path.display())),
            }
        }
    }

    /// Whether the helper marked it.
    fn marked(&self) -> bool {
        std::fs::metadata(&self.path).is_ok_and(|m| m.len() > 0)
    }
}

impl Drop for Asked {
    fn drop(&mut self) {
        let _ = std::fs::remove_file(&self.path);
    }
}
