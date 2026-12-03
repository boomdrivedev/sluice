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
use gix::bstr::ByteSlice as _;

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

    /// The address as git reaches it, read with gix from the repository's
    /// configuration with no git (the change
    /// `sluices-clients-reach-sluice-host-alone`): `url` rewritten by its
    /// longest matching `url.<base>.insteadOf`, as `git ls-remote
    /// --get-url` gives it, and whether a header is stored for the address
    /// a rewrite reached, as `git config --get-urlmatch http.extraheader`
    /// reads it, which the header a call empties for its own address does
    /// not cover.
    fn reached(&self, git_dir: &Path, url: &str) -> Reached {
        let Ok(repo) = gix::open(git_dir) else {
            return Reached {
                url: url.to_string(),
                header: false,
            };
        };
        let config = repo.config_snapshot();
        let reached = rewritten(config.plumbing(), url);
        let header = reached != url && stored_header(config.plumbing(), &reached);
        Reached {
            url: reached,
            header,
        }
    }
}

/// `url` as git rewrites it before it reaches the remote: the base of the
/// longest `url.<base>.insteadOf` prefix that starts it, the first of
/// equal ones, put in that prefix's place; `url` itself where none does.
fn rewritten(config: &gix::config::File, url: &str) -> String {
    let mut best: Option<(usize, String)> = None;
    for section in config.sections_by_name("url").into_iter().flatten() {
        let Some(base) = section.header().subsection_name() else {
            continue;
        };
        for prefix in section.values("insteadOf") {
            let prefix = prefix.to_str_lossy();
            let longer = best.as_ref().is_none_or(|(len, _)| prefix.len() > *len);
            if !prefix.is_empty() && url.starts_with(prefix.as_ref()) && longer {
                best = Some((prefix.len(), base.to_str_lossy().into_owned()));
            }
        }
    }
    match best {
        Some((len, base)) => format!("{base}{}", &url[len..]),
        None => url.to_string(),
    }
}

/// Whether the configuration stores a header for `url`, as git's URL
/// match reads `http.<pattern>.extraHeader`: the value of the best match,
/// the last read of equal ones, is not empty. A match is better for a
/// longer host, then a longer path, then a user named; the section with
/// no pattern matches every address, below every pattern.
fn stored_header(config: &gix::config::File, url: &str) -> bool {
    let Some(target) = Address::parse(url) else {
        return false;
    };
    let mut best: Option<((usize, usize, bool), bool)> = None;
    for section in config.sections_by_name("http").into_iter().flatten() {
        let priority = match section.header().subsection_name() {
            None => (0, 0, false),
            Some(pattern) => {
                let Some(priority) =
                    Address::parse(&pattern.to_str_lossy()).and_then(|p| p.matches(&target))
                else {
                    continue;
                };
                priority
            }
        };
        for value in section.values("extraHeader") {
            if best.as_ref().is_none_or(|(held, _)| priority >= *held) {
                best = Some((priority, !value.trim().is_empty()));
            }
        }
    }
    best.is_some_and(|(_, stored)| stored)
}

/// An address as git's URL match reads it: its scheme and host in lower
/// case, the user it names, its port where it is not the scheme's own,
/// and its path.
#[derive(Debug, PartialEq, Eq)]
struct Address {
    scheme: String,
    user: Option<String>,
    host: String,
    port: Option<u16>,
    path: String,
}

impl Address {
    /// `text`, `<scheme>://[<user>[:<password>]@]<host>[:<port>][<path>]`;
    /// `None` for any other form.
    fn parse(text: &str) -> Option<Address> {
        let (scheme, rest) = text.split_once("://")?;
        let scheme = scheme.to_ascii_lowercase();
        let (authority, path) = match rest.find('/') {
            Some(i) => (&rest[..i], &rest[i..]),
            None => (rest, ""),
        };
        let (user, at) = match authority.rsplit_once('@') {
            Some((user, at)) => (user.split(':').next().map(str::to_string), at),
            None => (None, authority),
        };
        let (host, port) = match at.rsplit_once(':') {
            Some((host, "")) => (host, None),
            Some((host, port)) => (host, Some(port.parse::<u16>().ok()?)),
            None => (at, None),
        };
        let own = match scheme.as_str() {
            "http" => Some(80),
            "https" => Some(443),
            _ => None,
        };
        Some(Address {
            scheme,
            user,
            host: host.to_ascii_lowercase(),
            port: port.filter(|p| Some(*p) != own),
            path: path.to_string(),
        })
    }

    /// How well this address, a pattern, matches `url`, as git ranks it:
    /// the length of its host, of the path it matched, and whether it
    /// named the user; `None` where it does not match. A host label `*`
    /// matches any one label, and the path matches up to a `/`.
    fn matches(&self, url: &Address) -> Option<(usize, usize, bool)> {
        if self.scheme != url.scheme || self.port != url.port {
            return None;
        }
        let user = match &self.user {
            Some(user) if url.user.as_ref() == Some(user) => true,
            Some(_) => return None,
            None => false,
        };
        let (mine, theirs): (Vec<&str>, Vec<&str>) = (
            self.host.split('.').collect(),
            url.host.split('.').collect(),
        );
        if mine.len() != theirs.len() || !mine.iter().zip(&theirs).all(|(m, t)| *m == "*" || m == t)
        {
            return None;
        }
        let path = path_match(&url.path, &self.path)?;
        Some((self.host.len(), path, user))
    }
}

/// The length git's URL match gives `prefix` matching the path `path`:
/// whole components, counting the `/` that ends it, implicit or not;
/// `None` where it does not match.
fn path_match(path: &str, prefix: &str) -> Option<usize> {
    if prefix.is_empty() || prefix == "/" {
        return (path.is_empty() || path.starts_with('/')).then_some(1);
    }
    let prefix = prefix.strip_suffix('/').unwrap_or(prefix);
    let rest = path.strip_prefix(prefix)?;
    (rest.is_empty() || rest.starts_with('/')).then_some(prefix.len() + 1)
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
