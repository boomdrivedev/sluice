//! The way to a remote: the calls the `pushed refs` profile makes to it, a
//! fetch, a push of one ref or of several together, and a listing, one try
//! each. The real way is git, [`Git`]; a unit test's fake moves refs and
//! objects between repositories built in its own process, so the logic around
//! the calls, sluice's retries and credentials, how records are laid out as
//! refs and how a refusal is read, is proven with no process
//! (`logic-is-tested-as-units-and-few-tests-run-the-binary@aaa03cb1719c`).
//! Each call answers as git does, with its exit, what it printed and whether
//! its limit came first, so the profile reads every way's answer the same.
//! The end-to-end set's contract test of the way runs these calls against
//! real git and checks the answers the fake gives.

use std::path::{Path, PathBuf};
use std::process::Output;
use std::time::Duration;

use anyhow::{bail, Context, Result};
use gix::bstr::ByteSlice as _;

use super::{command, FETCH_HELD_VAR};
use crate::identity::{Credentials, ASKED_VAR, PASSWORD_VAR, USERNAME_VAR};
use crate::profiles::lead_ref;
use crate::profiles::repository_address::{Does, Settings, SshHost, Way};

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
    /// `git push --porcelain --no-verify --atomic
    /// --force-with-lease=<ref>:<expected>... <remote> <refspecs>`: each
    /// step moves its ref from what its lease names, and all move or none
    /// does ([`lead_ref::line`]).
    Together { steps: &'a [lead_ref::Step] },
    /// `git ls-remote --refs <remote> <patterns>`: each ref whose whole
    /// name a pattern matches, `*` matching any run of characters.
    List { patterns: &'a [&'a str] },
    /// `git ls-remote --symref <remote> HEAD`: the branch the remote's
    /// HEAD names, as `ref: refs/heads/<branch>\tHEAD`, and its revision.
    Head,
}

impl Call<'_> {
    /// What the call does at the remote: a listing goes where a fetch does.
    pub fn does(&self) -> Does {
        match self {
            Call::Push { .. } | Call::Together { .. } => Does::Push,
            Call::Fetch { .. } | Call::List { .. } | Call::Head => Does::Fetch,
        }
    }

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
            Call::Together { steps } => line = lead_ref::line(remote, steps),
            Call::List { patterns } => {
                line.extend(["ls-remote", "--refs"].map(String::from));
                line.push(remote.into());
                line.extend(patterns.iter().map(|s| s.to_string()));
            }
            Call::Head => {
                line.extend(["ls-remote", "--symref"].map(String::from));
                line.push(remote.into());
                line.push("HEAD".into());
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
    /// The remote's name, or the address sluice's identity reaches it by, as
    /// the call's words name it.
    pub remote: &'a str,
    /// Where the call goes, worked out before it from git's settings.
    pub way: &'a Way,
    /// sluice's identity, where the try reaches the remote as one: the
    /// helper git asks for its credentials, the address, and the
    /// credentials the helper gives. `None` for the host's own.
    pub speaker: Option<Speaking<'a>>,
    /// The repository's fetch lock, where the try is a fetch that holds
    /// it, named to git and every process git runs.
    pub held: Option<&'a Path>,
    /// The most the try may take.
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
    /// remote, read with nothing sent to it: `url` itself where nothing
    /// rewrites it or the reading fails.
    fn reached(&self, git_dir: &Path, url: &str) -> Reached;

    /// git's settings for the repository at `git_dir` as they are now, those
    /// of the user, of the computer, of git's own installation and of its
    /// environment among them.
    fn settings(&self, git_dir: &Path) -> Result<Settings>;

    /// What `ssh -G` prints for `host`, by the ssh that git runs under
    /// `settings`: the settings it would connect by. It connects to nothing.
    fn ssh(&self, settings: &Settings, host: &SshHost) -> Result<String>;
}

/// The most that git takes to print its settings, and ssh a host's.
const SETTINGS_WITHIN: Duration = Duration::from_secs(10);

/// A name for one call that no setting can hold, so no rule of git's settings
/// is for it but the ones that the call gives.
fn name_for_one_call() -> String {
    use std::hash::{BuildHasher as _, RandomState};
    let drawn = || RandomState::new().hash_one(std::time::Instant::now());
    format!("sluice-{:016x}{:016x}", drawn(), drawn())
}

/// `settings` given to the git that `cmd` starts through its environment,
/// after those that the environment already gives it.
fn give(cmd: &mut std::process::Command, settings: &[(String, String)]) {
    const COUNT: &str = "GIT_CONFIG_COUNT";
    let held = std::env::var(COUNT).ok().and_then(|n| n.parse().ok());
    let held: usize = held.unwrap_or(0);
    for (nth, (key, value)) in settings.iter().enumerate() {
        cmd.env(format!("GIT_CONFIG_KEY_{}", held + nth), key)
            .env(format!("GIT_CONFIG_VALUE_{}", held + nth), value);
    }
    cmd.env(COUNT, (held + settings.len()).to_string());
}

/// The real way to a remote: git, carrying the host's credential helpers
/// and SSH setup, or, as sluice's identity, that identity's credentials
/// alone, run through the child call that what builds the profile gives.
pub struct Git(pub crate::programs::Programs);

impl Transport for Git {
    /// git for the remote, one try: with the host's own credentials where
    /// the reach has no speaker, and otherwise with the speaker's helper
    /// alone, given them. A fetch holding the repository's fetch lock names
    /// it to its git and so to every process its git runs. It runs in a
    /// process group of its own for as long as a try may take: what git
    /// printed, and `stopped` where that limit came first and the group was
    /// ended, the remote's helper and any hook with it
    /// (`every-call-to-a-remote-runs-under-one-retry-policy`).
    ///
    /// As a speaker, git is given the speaker's credentials alone: the
    /// host's helpers are emptied, and the headers git's configuration
    /// holds for the speaker's address with them, as `actions/checkout`
    /// stores its job's token there, on the call's command line, the most
    /// specific match for the address and the last read. The try says
    /// whether git asked the speaker's helper for the credentials: one that
    /// did not sent the remote whatever git found itself, the helper
    /// marking a file the call made for it ([`ASKED_VAR`]).
    ///
    /// git goes to the reach's way and nowhere else: it is given a remote of
    /// a name made for this call, whose address is that way's, so it reads
    /// none of its other settings for where to go.
    fn call(&self, reach: &Reach<'_>, call: &Call<'_>) -> Result<Tried> {
        let name = name_for_one_call();
        let line = call.line(&name);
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
        give(&mut cmd, &reach.way.pinned(&name));
        if std::env::var_os("GIT_REFLOG_ACTION").is_none() {
            let verb = line.first().map_or("fetch", String::as_str);
            cmd.env("GIT_REFLOG_ACTION", format!("{verb} {}", reach.remote));
        }
        if let Some(lock) = reach.held {
            cmd.env(FETCH_HELD_VAR, lock);
        }
        // sluice halts no try: its limit alone stops one, so a try runs its
        // command and has an exit.
        let ended = self
            .0
            .ended(weir_resident::children::Call::new("git", cmd, reach.limit))
            .with_context(|| format!("running git {}", call.line(reach.remote).join(" ")))?;
        let status = ended
            .status
            .with_context(|| format!("git {} ran no process", call.line(reach.remote).join(" ")))?;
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
    /// configuration with no git: `url` as gix's own remote rewrites it by
    /// `url.<base>.insteadOf`, as `git ls-remote --get-url` gives it, and
    /// whether a header is stored for the address a rewrite reached, as
    /// `git config --get-urlmatch http.extraheader` reads it, which the
    /// header a call empties for its own address does not cover. `url`
    /// itself, with no header, where gix cannot read it.
    fn reached(&self, git_dir: &Path, url: &str) -> Reached {
        let as_given = || Reached {
            url: url.to_string(),
            header: false,
        };
        let Ok(repo) = gix::open(git_dir) else {
            return as_given();
        };
        let Some(reached) = repo.remote_at(url).ok().and_then(|remote| {
            remote
                .url(gix::remote::Direction::Fetch)
                .map(|u| u.to_bstring().to_string())
        }) else {
            return as_given();
        };
        let header = reached != url && stored_header(repo.config_snapshot().plumbing(), &reached);
        Reached {
            url: reached,
            header,
        }
    }

    /// `git config --list`, one process for the whole of it, so what git
    /// reads and gix does not, such as the file of git's own installation, is
    /// among them.
    fn settings(&self, git_dir: &Path) -> Result<Settings> {
        let args = ["config", "--list", "--null", "--show-origin"];
        let out = self
            .0
            .output_within("git", command(&self.0, git_dir, &args), SETTINGS_WITHIN)
            .context("reading git's settings")?;
        if !out.status.success() {
            bail!(
                "reading git's settings failed: {}",
                String::from_utf8_lossy(&out.stderr).trim()
            );
        }
        Ok(Settings::read(&out.stdout))
    }

    /// The command that git itself runs for a connection, read as git reads
    /// it: `GIT_SSH_COMMAND` or `core.sshCommand`, through the shell, then
    /// `GIT_SSH`, then `ssh`.
    fn ssh(&self, settings: &Settings, host: &SshHost) -> Result<String> {
        let own = std::env::var("GIT_SSH_COMMAND").ok();
        let own = own.or_else(|| settings.value("core", "sshcommand").map(String::from));
        let mut cmd = match own {
            Some(line) => {
                let mut cmd = std::process::Command::new("sh");
                cmd.arg("-c").arg(format!("{line} \"$@\"")).arg(line);
                cmd
            }
            None => {
                let ssh = std::env::var_os("GIT_SSH").unwrap_or_else(|| "ssh".into());
                std::process::Command::new(ssh)
            }
        };
        cmd.args(host.arguments())
            .stdin(std::process::Stdio::null());
        let out = self.0.output_within("ssh", cmd, SETTINGS_WITHIN)?;
        if !out.status.success() {
            let said = String::from_utf8_lossy(&out.stderr);
            bail!("`ssh -G` failed, {}: {}", out.status, said.trim());
        }
        Ok(String::from_utf8_lossy(&out.stdout).into_owned())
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

/// An address as git's URL match reads it, parsed by `gix::url`: its
/// scheme and host in lower case, the user it names, its port or the
/// scheme's own, and its path.
#[derive(Debug, PartialEq, Eq)]
struct Address {
    scheme: String,
    user: Option<String>,
    host: String,
    port: Option<u16>,
    path: String,
}

impl Address {
    /// `text` as `gix::url` parses an address with a scheme and a host;
    /// `None` for any other form, as git's URL match takes no other.
    fn parse(text: &str) -> Option<Address> {
        let url = gix::url::parse(text.as_bytes().as_bstr()).ok()?;
        if url.serialize_alternative_form {
            return None;
        }
        Some(Address {
            scheme: url.scheme.as_str().to_ascii_lowercase(),
            user: url.user().map(str::to_string),
            host: url.host()?.to_ascii_lowercase(),
            port: url.port_or_default(),
            path: url.path.to_string(),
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
