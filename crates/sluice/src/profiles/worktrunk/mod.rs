//! The worktrunk driver profile. Its front door: worktrunk runs any
//! `wt-<name>` on the path as `wt <name>`, so `wt submit` runs `wt-submit`,
//! which forwards to `sluice submit` from the session's worktree. A submit
//! records the herdr pane it ran in, and the round that decides its
//! outcome, on the same host, types it into that pane as one line to the
//! agent there ([`herdr`]); a waiting submit's outcome is also its exit and
//! its last lines. When a waiting submit lands, `wt-submit` removes the
//! session's worktree as `wt merge` does: the driver's, never the core's
//! (`a-candidates-place-is-released-at-its-verdict-and-a-sessions-place-never`).
//! Run again where the worktree's submission stands, at the revision sluice
//! says a submit from it would send, it submits nothing: it follows that
//! submission with `sluice wait`, removing the worktree on the same terms
//! once it lands, or under `--no-wait` answers with it. Its own `--timeout`
//! bounds a wait, a first submit's too, which submits without waiting and
//! then follows
//! (`wt-submit-is-sluice-submit-and-removes-the-worktree-on-landing`):
//! `sluice wait` itself removes nothing.

use std::ffi::OsString;
use std::path::{Path, PathBuf};
use std::process::{Command, Stdio};

use anyhow::{bail, Context as _, Result};
use clap::{CommandFactory as _, FromArgMatches as _};
use sluice_seams::{Delivery, Driver, Notification, Rev, Session, Submitter};

use super::git_read;
use crate::scrub::Scrub;

pub mod flow;
pub mod herdr;

/// The worktrunk driver, on the host its peers name `host`.
pub struct Worktrunk {
    host: String,
    /// The child call its git and its notifications run through.
    programs: crate::programs::Programs,
}

impl Worktrunk {
    /// The driver on `host`, as its peers name it: the instance's
    /// `[peers] name`, else the hostname, which the binding reads, each
    /// program it runs run through `programs`.
    pub fn new(host: impl Into<String>, programs: crate::programs::Programs) -> Worktrunk {
        Worktrunk {
            host: host.into(),
            programs,
        }
    }

    /// The session of the worktree `worktree`, from what gix read of it,
    /// `seen`, and its uncommitted paths, `dirty`, read only where it has
    /// files checked out ([`Driver::session`]).
    fn session_of(
        &self,
        worktree: &str,
        seen: &git_read::Seen,
        dirty: impl FnOnce() -> Result<Vec<String>>,
    ) -> Result<Session> {
        let Some(head) = &seen.head else {
            bail!("{worktree} is no git worktree with a commit: its branch has no commit");
        };
        let branch = seen.branch.clone().unwrap_or_default();
        // A repository with no files checked out, a bare one or a git
        // directory, holds no uncommitted work; nor has it a top level to
        // find a session by.
        let (path, dirty) = match &seen.top {
            None => (None, Vec::new()),
            // Where it was submitted from, for a reader to find the session
            // by its worktree.
            Some(top) => (Some(top.display().to_string()), dirty()?),
        };
        Ok(Session {
            head: Rev::new(head.clone()),
            from: self.submitter(&branch, path),
            dirty,
            detached: branch.is_empty(),
        })
    }

    /// Who collects outcomes in a folder, from what gix read of it, `seen`
    /// ([`Driver::recipient`]).
    fn recipient_of(&self, seen: &git_read::Seen) -> Option<Submitter> {
        let branch = seen.branch.as_deref().filter(|b| !b.is_empty())?;
        let path = seen.top.as_ref().map(|t| t.display().to_string());
        Some(self.submitter(branch, path))
    }

    /// Who submits from `branch`, empty for none, at `path`: the agent the
    /// session's harness names, else the branch; the branch as its work;
    /// this host; the herdr pane it runs in.
    fn submitter(&self, branch: &str, path: Option<String>) -> Submitter {
        Submitter {
            agent: agent_or(branch),
            worktree: branch.to_string(),
            path,
            head: None,
            host: Some(self.host.clone()),
            session: herdr::session_here(),
        }
    }
}

/// `git status --porcelain=v1 -z --untracked-files=all`, one entry per
/// path held beyond the commits, as git shows it: `XY path`, and for a
/// rename or copy `XY new <- old`.
pub fn dirty(status: &[u8]) -> Vec<String> {
    let mut out = Vec::new();
    let mut fields = status.split(|b| *b == 0).filter(|f| !f.is_empty());
    while let Some(f) = fields.next() {
        let text = String::from_utf8_lossy(f).into_owned();
        let moved = matches!(text.as_bytes().first(), Some(b'R' | b'C'))
            || matches!(text.as_bytes().get(1), Some(b'R' | b'C'));
        if moved {
            if let Some(old) = fields.next() {
                out.push(format!("{text} <- {}", String::from_utf8_lossy(old)));
                continue;
            }
        }
        out.push(text);
    }
    out
}

/// Who submitted: the session's own name when its harness sets one
/// (`SLUICE_AGENT`), else `branch`.
fn agent_or(branch: &str) -> String {
    crate::caller::var("SLUICE_AGENT")
        .filter(|a| !a.is_empty())
        .unwrap_or_else(|| branch.to_string())
}

impl Driver for Worktrunk {
    /// A worktree's session: its head, the branch as its work, its agent
    /// the harness names else the branch, its top level as its path, this
    /// host, where the outcome is pushed once it is decided, its herdr
    /// pane, and every path held beyond its commits as git status gives it;
    /// on no branch, detached. A folder with no files checked out has no
    /// path and holds nothing beyond its commits, its status never read.
    /// Each is read with gix, with no git process.
    fn session(&self, worktree: &str) -> Result<Session> {
        // A request's call reads a relative path from its caller's folder.
        let folder = crate::caller::path(worktree);
        let repo = git_read::open(&folder)
            .with_context(|| format!("{worktree} is no git worktree with a commit"))?;
        let seen = git_read::seen(&repo, &folder)?;
        self.session_of(worktree, &seen, || {
            git_read::dirty(&repo, false).with_context(|| format!("git status in {worktree}"))
        })
    }

    /// Who collects outcomes in `folder`: the branch its `HEAD` names, read
    /// with gix, so a branch with no commit yet is read all the same; the
    /// top level as its path only where files are checked out; the agent
    /// the session's harness names, else the branch; this host; the herdr
    /// pane it runs in. No status is read, so a bare repository or a git
    /// directory is the worktree on its branch with no path
    /// (`a-delivery-read-with-no-files-checked-out-reads-as-a-worktree-on-its-branch`).
    /// `None` where `HEAD` names no branch.
    fn recipient(&self, folder: &str) -> Result<Option<Submitter>> {
        let dir = crate::caller::path(folder);
        let repo =
            git_read::open(&dir).with_context(|| format!("{folder} is no git repository"))?;
        Ok(self.recipient_of(&git_read::seen(&repo, &dir)?))
    }

    /// A branch submitted by name, from anywhere in the repository: the
    /// agent the session's harness names, else the branch; the branch as
    /// its work and its head; this host. No path, no pane, and nothing read
    /// of the folder the command runs in, so no `git status`: its outcome
    /// is pushed into no session
    /// (`a-submission-by-name-is-the-branchs-own-work`).
    fn named(&self, branch: &str) -> Result<Submitter> {
        Ok(Submitter {
            agent: agent_or(branch),
            worktree: branch.into(),
            path: None,
            head: Some(branch.into()),
            host: Some(self.host.clone()),
            session: None,
        })
    }

    /// Push the outcome into the pane the submit ran in
    /// (`a-notice-goes-to-the-submitting-session-alone`), ending with the
    /// key it is confirmed by: a hand-over by `notice` to the pane once
    /// herdr takes it, which confirms nothing
    /// (`a-hand-over-confirms-nothing-by-itself`). A submit in no pane, or
    /// on another host, is not handed over, and nothing is called; herdr's
    /// refusal is not handed over, in its words.
    fn notify(&self, n: &Notification) -> Result<Delivery> {
        let undelivered = |why: String| Ok(Delivery::Undelivered { why });
        let Some(session) = &n.to.session else {
            return undelivered("no session recorded".into());
        };
        if n.to.host.as_deref() != Some(self.host.as_str()) {
            return undelivered(format!(
                "{session} is on {}, and this round on {}",
                n.to.host.as_deref().unwrap_or("a host it did not name"),
                self.host
            ));
        }
        let Some((pane, socket)) = herdr::pane_of(session) else {
            return undelivered(format!("{session} is no herdr pane"));
        };
        Ok(
            match herdr::prompt(
                pane,
                socket,
                &words(n, Scrub::here),
                herdr::BOUND,
                &self.programs,
            )? {
                herdr::Answer::Took => Delivery::Handed {
                    way: "notice".into(),
                    to: session.clone(),
                    confirms: false,
                },
                herdr::Answer::Refused(why) => Delivery::Undelivered { why },
            },
        )
    }
}

/// What is typed into the pane for `n`: the notice, the key the agent
/// there confirms it by, then the end of what each failed check printed, as
/// `scrub` cleans it.
fn words(n: &Notification, scrub: impl FnOnce() -> Result<Scrub>) -> String {
    let notice = format!(
        "{} sluice confirm {} once you have read it.",
        sluice_core::notice(n.submission, &n.branch, &n.decided),
        n.id
    );
    crate::failed_output::after(notice, &n.decided, scrub)
}

/// The `sluice` command line a `wt submit` stands for.
pub fn forward(args: impl IntoIterator<Item = OsString>) -> Vec<OsString> {
    let mut out = vec![OsString::from("submit")];
    out.extend(args);
    out
}

/// What `wt submit` does: the arguments for sluice, and the submit from one
/// worktree, if it is one; or why its command line is refused, exiting 64
/// with nothing run.
#[derive(Debug, PartialEq, Eq)]
pub struct Submit {
    pub sluice: Vec<OsString>,
    pub single: Option<Single>,
    pub refused: Option<String>,
}

/// A submit from one worktree, waiting or not, which reads what stands
/// before it submits: the branch it submits to and the worktree it is
/// from.
#[derive(Debug, PartialEq, Eq)]
pub struct Single {
    pub branch: String,
    pub worktree: PathBuf,
    /// No `--no-wait`: it waits for the outcome, and so may remove.
    pub waits: bool,
    /// Its worktree goes once it lands: no `--no-remove`.
    pub remove: bool,
    /// `wt submit`'s own `--timeout`, as given: how long a waiting run
    /// follows its submission, standing or just made.
    pub timeout: Option<OsString>,
    /// `--json`, for the wait it follows with and the status it answers
    /// with.
    pub json: bool,
    /// `--after` or `--priority` given: a place in the queue, which only a
    /// new submission takes.
    pub orders: bool,
    /// The commit that the submit is for, which what stands must be too.
    pub expects: Option<String>,
}

impl Submit {
    /// `--no-remove` and `--timeout` are `wt submit`'s own; the rest is
    /// read as sluice reads it, so that only a submit from one worktree
    /// reads what stands, follows or removes anything: not one that
    /// submits nothing (`--check`, `--status`), a branch by name or
    /// several worktrees as one act, and not `--help`, `--version` or
    /// arguments sluice refuses, which exit as they do with nothing
    /// submitted. `--timeout` bounds a wait, so it is refused on a run
    /// that does not wait.
    pub fn parse(args: impl IntoIterator<Item = OsString>) -> Submit {
        let mut keep = false;
        let mut timeout: Option<OsString> = None;
        let mut refused = None;
        let mut rest = Vec::new();
        let mut args = args.into_iter();
        while let Some(a) = args.next() {
            match a.to_str() {
                Some("--no-remove") => keep = true,
                Some("--timeout") => match args.next() {
                    Some(t) => timeout = Some(t),
                    None => refused = Some("--timeout takes a duration, as 9m".to_string()),
                },
                Some(t) if t.starts_with("--timeout=") => {
                    timeout = Some(t["--timeout=".len()..].into());
                }
                _ => rest.push(a),
            }
        }
        if let (None, Some(t)) = (&refused, &timeout) {
            let text = t.to_string_lossy();
            if let Err(e) = crate::timeout(&text) {
                refused = Some(format!("--timeout {text}: {e}"));
            }
        }
        let sluice = forward(rest);
        let read = crate::Cli::command()
            .try_get_matches_from(
                std::iter::once(OsString::from("sluice")).chain(sluice.iter().cloned()),
            )
            .ok()
            .and_then(|m| {
                let given = |id: &str| {
                    m.subcommand_matches("submit")
                        .and_then(|s| s.value_source(id))
                        == Some(clap::parser::ValueSource::CommandLine)
                };
                let orders = given("after") || given("priority");
                crate::Cli::from_arg_matches(&m)
                    .ok()
                    .and_then(|c| c.command)
                    .map(|c| (c, orders))
            });
        let Some((
            crate::Command::Submit {
                no_wait,
                check,
                head,
                match_head_commit,
                status,
                worktree,
                json,
                branch,
                ..
            },
            orders,
        )) = read
        else {
            // Help, a version or a command line sluice refuses: sluice says
            // so, as it would with no `--timeout`.
            return Submit {
                sluice,
                single: None,
                refused,
            };
        };
        if refused.is_none() && timeout.is_some() {
            let given = if no_wait {
                Some("this one gives --no-wait")
            } else if check {
                Some("this one gives --check")
            } else if status {
                Some("this one gives --status")
            } else if head.is_some() {
                Some("this one submits a branch by name")
            } else if worktree.len() > 1 {
                Some("this one submits several worktrees")
            } else {
                None
            };
            if let Some(given) = given {
                refused = Some(format!("--timeout is for a run that waits, and {given}"));
            }
        }
        // Several worktrees are one act of `sluice submit`'s, which none
        // follows and none is removed by; a branch submitted by name is no
        // worktree's (`a-submission-by-name-is-the-branchs-own-work`).
        let single = (!check && !status && head.is_none() && worktree.len() <= 1).then(|| Single {
            branch,
            worktree: worktree.first().map_or(".", String::as_str).into(),
            waits: !no_wait,
            remove: !keep,
            timeout,
            json,
            orders,
            expects: match_head_commit.into_iter().next(),
        });
        Submit {
            sluice,
            single,
            refused,
        }
    }
}

/// What stands of a worktree's last submission to a branch, at the revision
/// a submit from the worktree would send now.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Standing {
    /// A submission of that revision, undecided or landed.
    Submission { id: u64, landed: bool },
    /// The worktree's pull request at that revision: open and ready, not
    /// yet decided, or `landed` there, on whichever host takes the branch's
    /// pull requests in.
    PullRequest { number: u64, landed: bool },
    /// None: never submitted, or of another revision, or blamed,
    /// conflicting, withdrawn or closed, a pull request sent back on any
    /// host among them.
    Nothing,
}

/// A submission's states that stand: undecided, or landed.
const STANDS: [&str; 6] = [
    "queued", "waiting", "testing", "passed", "landing", "landed",
];

/// How the state of a pull request begins that waits for a submit or an
/// approval of its head, by sluice's words for each.
const UNOFFERED: [&str; 3] = [
    "waiting: needs a submit",
    "waiting: withdrawn by ",
    "waiting: the next submit",
];

/// [`Standing`] read from `sluice submit <branch> --status --json`'s exit
/// `code` and output, against the revision it says a submit would send, its
/// `sends`; or, when sluice gave no answer to read, its words. The driver
/// never decides that revision itself: which remote the branch is on, and
/// so what a submit sends, is sluice's to read
/// (`the-remote-of-a-branch-is-read-from-every-revision-the-host-holds`).
pub fn standing(
    code: Option<i32>,
    stdout: &[u8],
    stderr: &[u8],
) -> std::result::Result<Standing, String> {
    let words = || {
        let said = String::from_utf8_lossy(stderr).trim().to_string();
        let said = if said.is_empty() {
            String::from_utf8_lossy(stdout).trim().to_string()
        } else {
            said
        };
        match code {
            Some(c) => format!("sluice submit --status exited {c}: {said}"),
            None => format!("sluice submit --status was stopped: {said}"),
        }
    };
    // 0 says where it stands; 1 that nothing was submitted, or a pull
    // request closed.
    if !matches!(code, Some(0 | 1)) {
        return Err(words());
    }
    let Ok(doc) = serde_json::from_slice::<serde_json::Value>(stdout) else {
        return Err(words());
    };
    if let Some(error) = doc.get("error") {
        return match error["kind"].as_str() {
            Some("not_found") => Ok(Standing::Nothing),
            _ => Err(error["message"].as_str().map_or_else(words, str::to_string)),
        };
    }
    let state = doc["state"].as_str().unwrap_or_default();
    let pull = doc["pull_request"].as_u64().filter(|_| doc["id"].is_null());
    // Closed, it stands at no revision.
    if pull.is_some() && state == "closed" {
        return Ok(Standing::Nothing);
    }
    let Some(sends) = doc["sends"].as_str() else {
        return Err(words());
    };
    // Sent back, failed or in conflict, on whichever host took it in, it
    // stands at no revision, as a failed submission does, and the worktree
    // submits it again
    // (`sluice-submits-in-a-submitters-name-only-on-that-submitters-act`).
    if pull.is_some() && matches!(state, "failed" | "conflict") {
        return Ok(Standing::Nothing);
    }
    // One whose head nobody offers, whose submission was withdrawn, or which
    // is held for the next submit, draft or not, is submitted.
    if pull.is_some() && UNOFFERED.iter().any(|w| state.starts_with(w)) {
        return Ok(Standing::Nothing);
    }
    let at = doc["head"] == sends;
    if let Some(id) = doc["id"].as_u64() {
        return Ok(if at && STANDS.contains(&state) {
            Standing::Submission {
                id,
                landed: state == "landed",
            }
        } else {
            Standing::Nothing
        });
    }
    if let Some(number) = pull {
        // Landed on another host, it stands where it landed, draft or not.
        let landed = state == "landed";
        let ready = doc["draft"] == false;
        return Ok(if at && (landed || ready) {
            Standing::PullRequest { number, landed }
        } else {
            Standing::Nothing
        });
    }
    Err(words())
}

/// `sluice` with `args`, asked of `sluice host` in this process as the
/// binary asks it: what it prints on `out`, what it says on `err`, and its
/// exit. It starts no `sluice`.
pub fn asked(args: &[OsString], out: &mut dyn std::io::Write, err: &mut dyn std::io::Write) -> i32 {
    let words = std::iter::once(OsString::from("sluice")).chain(args.iter().cloned());
    let cli = match <crate::Cli as clap::Parser>::try_parse_from(words) {
        Ok(cli) => cli,
        Err(e) => {
            let _ = write!(err, "{}", e.render());
            return if e.exit_code() == 0 { 0 } else { crate::USAGE };
        }
    };
    crate::asks::run(&cli, out, err).unwrap_or_else(|| {
        let words: Vec<String> = args
            .iter()
            .map(|a| a.to_string_lossy().into_owned())
            .collect();
        let _ = writeln!(
            err,
            "wt submit: `sluice {}` is not asked of sluice host",
            words.join(" ")
        );
        crate::INTERNAL
    })
}

/// What stands of `worktree`'s last submission to `branch`, as sluice
/// records it, at the revision a submit from the worktree would send now;
/// or why it could not be read. It asks `sluice host` in this process.
/// `wt submit` is a change, so it reaches `sluice host` first, starting one
/// where none answers as a change does, and holds that connection while it
/// reads, so the host does not end for being idle meanwhile: the read
/// alone, `sluice submit --status`, starts none
/// (`a-read-of-sluice-changes-nothing`).
///
/// Nothing stands for a run that is for the commit `expects` where a submit
/// would send another: that run submits, and is refused.
pub fn standing_in(
    branch: &str,
    worktree: &Path,
    expects: Option<&str>,
) -> std::result::Result<Standing, String> {
    let _held = crate::host_process::client::Client::host()
        .and_then(|c| c.reach())
        .ok();
    let mut args: Vec<OsString> = vec![
        "submit".into(),
        branch.into(),
        "--status".into(),
        "--json".into(),
        "--worktree".into(),
        worktree.into(),
    ];
    args.extend(expects.map(matching).into_iter().flatten());
    let (mut out, mut err) = (Vec::new(), Vec::new());
    let code = asked(&args, &mut out, &mut err);
    if expects.is_some() && is_other_head(code, &out) {
        return Ok(Standing::Nothing);
    }
    standing(Some(code), &out, &err)
}

/// The arguments that name the commit a submit is for.
fn matching(commit: &str) -> [OsString; 2] {
    ["--match-head-commit".into(), commit.into()]
}

/// Whether sluice refused, with exit `code` and the document `out`, since the
/// head is not the commit that it was asked for.
fn is_other_head(code: i32, out: &[u8]) -> bool {
    let doc = serde_json::from_slice::<serde_json::Value>(out);
    code == crate::CONFLICT && doc.is_ok_and(|doc| doc["error"]["heads"].is_array())
}

/// Whether worktrunk removes a worktree once it lands: the user's
/// `[merge] remove`, true when unset, as `wt merge` reads it, read from
/// worktrunk's user config file, `$XDG_CONFIG_HOME/worktrunk/config.toml`,
/// else `~/.config/worktrunk/config.toml`. It starts no `wt`
/// (`clients-never-fetch-or-start-a-tool`).
pub fn removes_on_landing() -> bool {
    let config = std::env::var_os("XDG_CONFIG_HOME")
        .filter(|d| !d.is_empty())
        .map(PathBuf::from)
        .or_else(|| std::env::var_os("HOME").map(|h| PathBuf::from(h).join(".config")));
    let text = config.and_then(|c| std::fs::read_to_string(c.join("worktrunk/config.toml")).ok());
    removes_in(text.as_deref())
}

/// Whether worktrunk's user config `text` removes a worktree once it
/// lands: its `[merge] remove`, true where the file, the table or the key
/// is missing, or the file cannot be read.
fn removes_in(text: Option<&str>) -> bool {
    text.and_then(|t| t.parse::<toml::Table>().ok())
        .and_then(|t| t.get("merge")?.get("remove")?.as_bool())
        .unwrap_or(true)
}

/// `sluice release` in the landed session's worktree, before worktrunk
/// removes it, so a `post-remove` hook finds nothing of its runs left. It
/// asks `sluice host` in this process; what it says goes to stderr, so a
/// `--json` submit's stdout stays its one document.
pub fn release(worktree: &Path) -> Result<()> {
    let args: Vec<OsString> = vec!["release".into(), "--worktree".into(), worktree.into()];
    let mut err = std::io::stderr();
    let code = asked(&args, &mut std::io::stderr(), &mut err);
    if code != 0 {
        bail!("sluice release exited {code}");
    }
    Ok(())
}

/// `wt remove` of the landed session's worktree, in the foreground so it is
/// gone when `wt submit` exits; its branch goes with it once merged. Its
/// own hooks need approval as any `wt remove`'s do. What it says goes to
/// stderr, as [`release`]'s does.
pub fn remove(worktree: &Path) -> Result<()> {
    let status = Command::new("wt")
        .arg("-C")
        .arg(worktree)
        .args(["remove", "--foreground"])
        .stdin(Stdio::null())
        .stdout(std::io::stderr())
        .status()
        .context("running wt remove")?;
    if !status.success() {
        bail!("wt remove exited {status}");
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    /// A waiting submit from one worktree removes it once it lands, unless
    /// told not to; one that does not wait never does, nor does asking for
    /// help or arguments sluice refuses. A `--no-wait` submit from one
    /// worktree reads what stands as a waiting one does. `--timeout` is
    /// `wt submit`'s own, kept for the wait and refused on a run that does
    /// not wait, or with a value sluice cannot read.
    #[test]
    fn what_a_submit_removes() {
        let parse = |a: &[&str]| Submit::parse(a.iter().map(OsString::from));
        // The branch and worktree a run removes once it lands.
        let removes = |s: &Submit| {
            s.single
                .as_ref()
                .filter(|w| w.waits && w.remove)
                .map(|w| (w.branch.clone(), w.worktree.clone()))
        };
        let at = |b: &str, w: &str| Some((b.to_string(), PathBuf::from(w)));
        let s = parse(&["main", "--json"]);
        assert_eq!(s.sluice, ["submit", "main", "--json"]);
        assert_eq!(removes(&s), at("main", "."));
        assert!(s.single.as_ref().is_some_and(|w| w.json && !w.orders));
        assert_eq!(s.refused, None);
        // Kept, and still a waiting run, which a run again follows with.
        let s = parse(&["main", "--no-remove"]);
        assert_eq!(removes(&s), None);
        assert!(s.single.as_ref().is_some_and(|w| w.waits && !w.remove));
        assert_eq!(s.sluice, ["submit", "main"]);
        for reads in [
            &["main", "--check"][..],
            &["main", "--status"],
            &["main", "--head", "feature/x"],
        ] {
            let s = parse(reads);
            assert_eq!(s.single, None, "{reads:?}");
            assert_eq!(s.refused, None, "{reads:?}");
        }
        // Without waiting, from one worktree: it reads what stands, and
        // removes nothing.
        let s = parse(&["main", "--no-wait", "--json", "--worktree", "../s"]);
        assert_eq!(removes(&s), None);
        assert_eq!(s.refused, None);
        assert_eq!(
            s.single,
            Some(Single {
                branch: "main".into(),
                worktree: "../s".into(),
                waits: false,
                remove: true,
                timeout: None,
                json: true,
                orders: false,
                expects: None,
            })
        );
        assert_eq!(
            s.sluice,
            [
                "submit",
                "main",
                "--no-wait",
                "--json",
                "--worktree",
                "../s"
            ]
        );
        // The commit that it is for is kept, and sluice is told it.
        let s = parse(&["main", "--match-head-commit", "4f1c9ae"]);
        assert_eq!(
            s.sluice,
            ["submit", "main", "--match-head-commit", "4f1c9ae"]
        );
        let expects = s.single.and_then(|w| w.expects);
        assert_eq!(expects.as_deref(), Some("4f1c9ae"));
        let s = parse(&["main", "--no-wait", "--after", "7"]);
        assert!(s.single.is_some_and(|w| !w.waits && w.orders && !w.json));
        let w = parse(&["main", "--worktree", "../s"]);
        assert_eq!(removes(&w), at("main", "../s"));
        assert_eq!(w.sluice, ["submit", "main", "--worktree", "../s"]);
        let w = parse(&["main", "--worktree=../t"]);
        assert_eq!(removes(&w), at("main", "../t"));
        let w = parse(&["--priority", "3", "main", "--after", "1,2"]);
        assert_eq!(removes(&w), at("main", "."));
        assert!(w.single.as_ref().is_some_and(|w| w.orders));
        let w = parse(&["main", "--priority", "0"]);
        assert!(w.single.as_ref().is_some_and(|w| w.orders));
        for several in [
            &["main", "--worktree", "../a", "--worktree", "../b"][..],
            &[
                "main",
                "--no-wait",
                "--worktree",
                "../a",
                "--worktree",
                "../b",
            ],
        ] {
            assert_eq!(parse(several).single, None, "{several:?}");
        }
        for asks in [
            &["--help"][..],
            &["-h"],
            &["main", "--help"],
            &["--version"],
            &[],
            &["main", "--no-such-flag"],
        ] {
            let s = parse(asks);
            assert_eq!(s.single, None, "{asks:?}");
            assert_eq!(s.sluice.len(), asks.len() + 1, "{asks:?}");
        }

        // `--timeout`, in either form, is kept for the wait and never
        // forwarded to sluice.
        for given in [
            &["main", "--timeout", "9m", "--json"][..],
            &["main", "--timeout=9m", "--json"],
        ] {
            let s = parse(given);
            assert_eq!(s.sluice, ["submit", "main", "--json"], "{given:?}");
            assert_eq!(s.refused, None, "{given:?}");
            let w = s.single.expect("a waiting run");
            assert_eq!(w.timeout, Some(OsString::from("9m")), "{given:?}");
            assert!(w.waits && w.remove && w.json, "{given:?}");
        }
        let s = parse(&["main", "--timeout", "1h30m", "--no-remove"]);
        assert_eq!(s.refused, None);
        assert!(s
            .single
            .is_some_and(|w| !w.remove && w.timeout == Some("1h30m".into())));
        // A place in the queue, with a time limit: refused only where a
        // submission stands, which the run reads.
        for given in [
            &["main", "--timeout", "9m", "--after", "3"][..],
            &["main", "--priority", "2", "--timeout", "9m"],
        ] {
            let s = parse(given);
            assert_eq!(s.refused, None, "{given:?}");
            assert!(
                s.single
                    .is_some_and(|w| w.orders && w.timeout == Some("9m".into())),
                "{given:?}"
            );
        }
        // Refused with nothing run where a run does not wait.
        for (given, why) in [
            (
                &["main", "--timeout", "9m", "--no-wait"][..],
                "this one gives --no-wait",
            ),
            (
                &["main", "--check", "--timeout", "9m"],
                "this one gives --check",
            ),
            (
                &["main", "--timeout=9m", "--status"],
                "this one gives --status",
            ),
            (
                &[
                    "main",
                    "--timeout",
                    "9m",
                    "--worktree",
                    "../a",
                    "--worktree",
                    "../b",
                ],
                "this one submits several worktrees",
            ),
            (
                &["main", "--timeout", "9m", "--head", "feature/x"],
                "this one submits a branch by name",
            ),
        ] {
            let s = parse(given);
            assert_eq!(
                s.refused,
                Some(format!("--timeout is for a run that waits, and {why}")),
                "{given:?}"
            );
        }
        // A value sluice cannot read, or none.
        let s = parse(&["main", "--timeout", "soon"]);
        assert!(
            s.refused
                .as_ref()
                .is_some_and(|r| r.starts_with("--timeout soon: ")),
            "{:?}",
            s.refused
        );
        assert!(parse(&["main", "--timeout=9x"]).refused.is_some());
        assert_eq!(
            parse(&["main", "--timeout"]).refused,
            Some("--timeout takes a duration, as 9m".into())
        );
    }

    /// Nothing stands where sluice refused the read since the head is not the
    /// commit named; any other refusal is no such answer.
    #[test]
    fn another_head_is_told_from_every_other_refusal() {
        let heads = br#"{"error":{"kind":"refused","message":"m","next":[],"heads":[{}]}}"#;
        let other = br#"{"error":{"kind":"refused","message":"m","next":[]}}"#;
        assert!(is_other_head(crate::CONFLICT, heads));
        assert!(!is_other_head(crate::CONFLICT, other));
        assert!(!is_other_head(0, heads));
        assert!(!is_other_head(crate::CONFLICT, b""));
    }

    /// A run again follows a submission of the revision sluice says a
    /// submit would send, undecided or landed, or its pull request open and
    /// ready there; anything else is submitted, and an answer sluice did
    /// not give, or one that names no such revision, is no answer.
    #[test]
    fn what_stands_at_what_a_submit_sends() {
        const SENDS: &str = "0123456789abcdef0123456789abcdef01234567";
        const OTHER: &str = "fedcba9876543210fedcba9876543210fedcba98";
        let read = |code: i32, doc: serde_json::Value| {
            standing(Some(code), doc.to_string().as_bytes(), b"")
        };
        let record = |state: &str, head: &str| {
            serde_json::json!({
                "id": 7, "branch": "main", "state": state, "head": head, "sends": SENDS,
            })
        };
        for state in ["queued", "waiting", "testing", "passed", "landing"] {
            assert_eq!(
                read(0, record(state, SENDS)),
                Ok(Standing::Submission {
                    id: 7,
                    landed: false
                }),
                "{state}"
            );
        }
        assert_eq!(
            read(0, record("landed", SENDS)),
            Ok(Standing::Submission {
                id: 7,
                landed: true
            })
        );
        for state in ["failed", "conflict", "withdrawn"] {
            assert_eq!(
                read(0, record(state, SENDS)),
                Ok(Standing::Nothing),
                "{state}"
            );
        }
        assert_eq!(read(0, record("queued", OTHER)), Ok(Standing::Nothing));
        assert_eq!(read(0, record("landed", OTHER)), Ok(Standing::Nothing));
        // From a worktree on a branch sluice lands on, its copy behind, the
        // record is of the remote's revision, which is what a submit sends;
        // the worktree's own head is never read.
        let bolt = serde_json::json!({
            "id": 8, "branch": "main", "state": "queued", "head": OTHER, "sends": OTHER,
            "copy": { "branch": "bolt/x", "copy": SENDS, "at": OTHER, "how": "behind" },
        });
        assert_eq!(
            read(0, bolt),
            Ok(Standing::Submission {
                id: 8,
                landed: false
            })
        );

        let pull = |state: &str, head: Option<&str>, draft: bool| {
            serde_json::json!({
                "pull_request": 12, "branch": "main", "state": state,
                "head": head, "draft": draft, "sends": SENDS,
            })
        };
        for state in [
            "waiting: needs 1 review",
            "waiting to be taken in",
            "waiting to be taken in by b",
        ] {
            assert_eq!(
                read(0, pull(state, Some(SENDS), false)),
                Ok(Standing::PullRequest {
                    number: 12,
                    landed: false
                }),
                "{state}"
            );
        }
        for state in [
            "waiting: needs a submit",
            "waiting: needs a submit or an approval",
            "waiting: needs a submit or an approval, 1 review",
            "waiting: withdrawn by the operator",
            "waiting: the next submit",
        ] {
            assert_eq!(
                read(0, pull(state, Some(SENDS), false)),
                Ok(Standing::Nothing),
                "{state}"
            );
        }
        assert_eq!(
            read(0, pull("waiting: a draft", Some(SENDS), true)),
            Ok(Standing::Nothing)
        );
        assert_eq!(
            read(0, pull("waiting", Some(OTHER), false)),
            Ok(Standing::Nothing)
        );
        assert_eq!(read(0, pull("waiting", None, false)), Ok(Standing::Nothing));
        assert_eq!(
            read(
                1,
                serde_json::json!({ "pull_request": 12, "branch": "main", "state": "closed" })
            ),
            Ok(Standing::Nothing)
        );
        // Sent back on another host, failed or in conflict, draft or not, it
        // stands nowhere; landed there, it stands at the revision it landed.
        for state in ["failed", "conflict"] {
            for draft in [true, false] {
                assert_eq!(
                    read(0, pull(state, Some(SENDS), draft)),
                    Ok(Standing::Nothing),
                    "{state}, draft {draft}"
                );
            }
        }
        assert_eq!(
            read(0, pull("landed", Some(SENDS), false)),
            Ok(Standing::PullRequest {
                number: 12,
                landed: true
            })
        );
        assert_eq!(
            read(0, pull("landed", Some(OTHER), false)),
            Ok(Standing::Nothing)
        );
        // A document that names no such revision is no answer, sent back
        // or not.
        let unsent = serde_json::json!({
            "pull_request": 12, "branch": "main", "state": "failed",
            "head": SENDS, "draft": true,
        });
        assert!(read(0, unsent).is_err());

        // Never submitted from this worktree.
        let none = serde_json::json!({ "error": {
            "kind": "not_found", "message": "nothing submitted from . to main",
            "next": ["sluice submit main"],
        }});
        assert_eq!(read(1, none), Ok(Standing::Nothing));

        // No answer: sluice's words, never Nothing.
        let internal = serde_json::json!({ "error": {
            "kind": "internal", "message": "reading main's records: refused", "next": [],
        }});
        assert_eq!(
            read(3, internal.clone()),
            Err("sluice submit --status exited 3: ".to_string() + &internal.to_string())
        );
        assert_eq!(
            read(1, internal),
            Err("reading main's records: refused".to_string())
        );
        // A record or a pull request that names no `sends`.
        let unsent =
            serde_json::json!({ "id": 7, "branch": "main", "state": "queued", "head": SENDS });
        let e = read(0, unsent.clone()).unwrap_err();
        assert_eq!(e, format!("sluice submit --status exited 0: {unsent}"));
        let unsent = serde_json::json!({
            "pull_request": 12, "branch": "main", "state": "waiting", "head": SENDS, "draft": false,
        });
        assert!(read(0, unsent).is_err());
        let e = standing(Some(0), b"not json", b"").unwrap_err();
        assert!(e.contains("not json"), "{e}");
        let e = standing(Some(0), b"{}", b"").unwrap_err();
        assert!(e.contains("{}"), "{e}");
        let e = standing(Some(64), b"", b"error: unexpected argument").unwrap_err();
        assert_eq!(
            e,
            "sluice submit --status exited 64: error: unexpected argument"
        );
        assert!(standing(None, b"", b"").is_err());
    }

    /// `--subject` is sluice's, handed on as given, its words one
    /// argument: a submit that does not wait removes nothing, and one that
    /// waits removes its worktree as without it.
    #[test]
    fn a_subject_is_handed_on_whole() {
        let parse = |a: &[&str]| Submit::parse(a.iter().map(OsString::from));
        let s = parse(&["main", "--no-wait", "--subject", "Two words"]);
        assert_eq!(
            s.sluice,
            ["submit", "main", "--no-wait", "--subject", "Two words"]
        );
        assert_eq!(s.refused, None);
        assert!(s.single.is_some_and(|w| !w.waits));
        let s = parse(&["main", "--subject", "Two words"]);
        assert_eq!(
            s.single,
            Some(Single {
                branch: "main".into(),
                worktree: ".".into(),
                waits: true,
                remove: true,
                timeout: None,
                json: false,
                orders: false,
                expects: None,
            })
        );
    }

    /// git's own bytes for a staged deletion, a modification staged and
    /// not, a rename, an addition, and untracked files with a space and
    /// in a new directory (section 7).
    #[test]
    fn every_path_held_beyond_the_commits() {
        let raw = b"D  .config/wt.toml\0MM .gitattributes\0 M a.txt\0R  b-renamed.txt\0b.txt\0A  staged.txt\0?? .config/wt.toml\0?? sp ace.txt\0?? sub/new.txt\0";
        assert_eq!(
            dirty(raw),
            vec![
                "D  .config/wt.toml",
                "MM .gitattributes",
                " M a.txt",
                "R  b-renamed.txt <- b.txt",
                "A  staged.txt",
                "?? .config/wt.toml",
                "?? sp ace.txt",
                "?? sub/new.txt",
            ]
        );
        assert!(dirty(b"").is_empty());
    }

    #[test]
    fn wt_submit_is_sluice_submit() {
        let args = forward(["bolt/x".into(), "--no-wait".into()]);
        assert_eq!(args, vec!["submit", "bolt/x", "--no-wait"]);
    }

    fn vars(pairs: &[(&str, &str)]) -> std::collections::BTreeMap<String, String> {
        pairs
            .iter()
            .map(|(k, v)| (k.to_string(), v.to_string()))
            .collect()
    }

    const PANE: [(&str, &str); 2] = [
        ("HERDR_PANE_ID", "w1:p2"),
        ("HERDR_SOCKET_PATH", "/run/herdr.sock"),
    ];

    /// `a-submission-by-name-is-the-branchs-own-work`: a branch submitted
    /// by name, from a pane or not, is the agent the harness names, else
    /// the branch; the branch as its work and its head; this host; and no
    /// path and no pane, nothing of the folder read
    /// (`named_records_no_worktree`).
    #[test]
    fn a_branch_by_name_records_no_worktree() {
        crate::in_kit(|_kit, programs| {
            let w = Worktrunk::new("box-1", programs.clone());
            let from = crate::caller::as_caller(vars(&PANE), || w.named("bolt/x")).unwrap();
            assert_eq!(
                from,
                Submitter {
                    agent: "bolt/x".into(),
                    worktree: "bolt/x".into(),
                    path: None,
                    head: Some("bolt/x".into()),
                    host: Some("box-1".into()),
                    session: None,
                }
            );
            assert!(from.by_name());
            let mut named = vars(&PANE);
            named.insert("SLUICE_AGENT".into(), "flume-base-1".into());
            let from = crate::caller::as_caller(named, || w.named("bolt/x")).unwrap();
            assert_eq!(from.agent, "flume-base-1");
            assert_eq!((from.path, from.session), (None, None));
        })
    }

    fn landing(to: Submitter) -> Notification {
        Notification {
            id: "1:landed".into(),
            submission: 1,
            branch: "bolt/x".into(),
            to,
            decided: sluice_seams::Decided::Landed {
                landed_as: Rev::new("abc1234def"),
                beside: false,
                covered_by: None,
            },
            report: None,
        }
    }

    fn submitter(host: Option<&str>, session: Option<&str>) -> Submitter {
        Submitter {
            agent: "unit/a".into(),
            worktree: "unit/a".into(),
            path: None,
            head: None,
            host: host.map(str::to_string),
            session: session.map(str::to_string),
        }
    }

    /// `a-notice-goes-to-the-submitting-session-alone`: a submission in no
    /// pane, one on another host, and one whose session is no herdr pane
    /// are handed nothing, and herdr is never called; each says why
    /// (`a_submit_in_no_pane_is_pushed_nothing`,
    /// `a_submission_from_another_host_is_not_pushed`).
    #[test]
    fn an_outcome_reaches_only_a_pane_on_this_host() {
        crate::in_kit(|_kit, programs| {
            let w = Worktrunk::new("box-2", programs.clone());
            let why = |to: Submitter| match w.notify(&landing(to)).unwrap() {
                Delivery::Undelivered { why } => why,
                other => panic!("{other:?}"),
            };
            assert_eq!(why(submitter(Some("box-2"), None)), "no session recorded");
            assert_eq!(
                why(submitter(
                    Some("box-1"),
                    Some("herdr:w1:p2@/run/herdr.sock")
                )),
                "herdr:w1:p2@/run/herdr.sock is on box-1, and this round on box-2"
            );
            assert_eq!(
                why(submitter(Some("box-2"), Some("tmux:%1"))),
                "tmux:%1 is no herdr pane"
            );
        })
    }

    /// The words typed for a failure end with what the failed check printed
    /// last, and are one line where this computer keeps no output of it, as
    /// for a pool's run.
    #[test]
    fn a_failures_words_end_with_what_its_check_printed() {
        crate::in_kit(|kit, _| {
            let at = kit.state().join("check.log");
            let mut n = landing(submitter(None, None));
            n.id = "1:failed".into();
            n.decided = sluice_seams::Decided::Failed {
                failed: vec!["make check".into()],
                combination: Rev::new("c1"),
                submissions: vec![1],
                timed_out: false,
                logs: vec![sluice_seams::TaskLog {
                    task: "make check".into(),
                    text: at.display().to_string(),
                }],
            };
            let line = "[sluice] #1 failed on bolt/x: make check. sluice wait 1 shows why. \
                        sluice confirm 1:failed once you have read it.";
            assert_eq!(words(&n, || Ok(Scrub::shapes())), line);
            std::fs::write(&at, "greeting: no name given\n").unwrap();
            assert_eq!(
                words(&n, || Ok(Scrub::shapes())),
                format!("{line}\nThe end of what make check printed:\ngreeting: no name given")
            );
        })
    }

    /// One call of git and its answer: its arguments, its exit, its output
    /// and its errors.
    /// What gix reads of a worktree at `/w/a` on `branch`, with files
    /// checked out where `top`.
    fn seen(branch: Option<&str>, top: bool) -> git_read::Seen {
        git_read::Seen {
            common: "/r/.git".into(),
            top: top.then(|| "/w/a".into()),
            branch: branch.map(str::to_string),
            head: Some("1".repeat(40)),
        }
    }

    /// The uncommitted paths of `/w/a`.
    fn status() -> Result<Vec<String>> {
        Ok(vec![" M a.txt".into(), "?? new.txt".into()])
    }

    /// What the driver reads of a folder that gix reads as `seen`, with
    /// `vars` as its caller's environment: its session and its recipient.
    fn read(
        programs: crate::programs::Programs,
        seen: git_read::Seen,
        vars: std::collections::BTreeMap<String, String>,
    ) -> (Result<Session>, Option<Submitter>) {
        let w = Worktrunk::new("h", programs);
        crate::caller::as_caller(vars, || {
            (w.session_of("/w/a", &seen, status), w.recipient_of(&seen))
        })
    }

    /// A worktree on a branch is its session: its head, the branch as its
    /// work, the branch as its agent unless the harness names one, its top
    /// level as its path, this host, its herdr pane, and every path its
    /// status holds beyond its commits. Its recipient is the same submitter.
    #[test]
    fn a_worktree_on_a_branch_is_its_session() {
        crate::in_kit(|_kit, programs| {
            let (session, me) = read(programs.clone(), seen(Some("unit/a"), true), vars(&PANE));
            let session = session.unwrap();
            let from = Submitter {
                agent: "unit/a".into(),
                worktree: "unit/a".into(),
                path: Some("/w/a".into()),
                head: None,
                host: Some("h".into()),
                session: Some("herdr:w1:p2@/run/herdr.sock".into()),
            };
            assert_eq!(
                session,
                Session {
                    head: Rev::new("1".repeat(40)),
                    from: from.clone(),
                    dirty: vec![" M a.txt".into(), "?? new.txt".into()],
                    detached: false,
                }
            );
            assert_eq!(me, Some(from));
            let (named, _) = read(
                programs.clone(),
                seen(Some("unit/a"), true),
                vars(&[("SLUICE_AGENT", "crw-1-unit-1")]),
            );
            let named = named.unwrap();
            assert_eq!(named.from.agent, "crw-1-unit-1");
            assert_eq!(named.from.session, None);
        })
    }

    /// A worktree on no branch is detached, and no one collects
    /// outcomes there.
    #[test]
    fn a_detached_worktree_is_no_ones() {
        crate::in_kit(|_kit, programs| {
            let (session, me) = read(programs.clone(), seen(None, true), vars(&[]));
            let session = session.unwrap();
            assert!(session.detached);
            assert_eq!(session.from.worktree, "");
            assert_eq!(me, None);
        })
    }

    /// `a-delivery-read-with-no-files-checked-out-reads-as-a-worktree-on-its-branch`:
    /// a folder with no files checked out, a bare repository or a git
    /// directory, is the worktree on its branch with no path, holding
    /// nothing beyond its commits, its status never read; a branch with no
    /// commit yet is read all the same by the one who collects outcomes
    /// there, and is no session.
    #[test]
    fn a_folder_with_no_files_checked_out_has_no_path() {
        crate::in_kit(|_kit, programs| {
            let w = Worktrunk::new("h", programs.clone());
            let bare = seen(Some("main"), false);
            let session = crate::caller::as_caller(vars(&[]), || {
                w.session_of("/w/a", &bare, || panic!("a status was read"))
            })
            .unwrap();
            assert_eq!(
                (session.from.worktree.as_str(), session.from.path.as_deref()),
                ("main", None)
            );
            assert!(session.dirty.is_empty() && !session.detached);
            let me = crate::caller::as_caller(vars(&[]), || w.recipient_of(&bare)).expect("main's");
            assert_eq!(
                (me.worktree.as_str(), me.agent.as_str(), me.path.as_deref()),
                ("main", "main", None)
            );
            let unborn = git_read::Seen {
                head: None,
                ..seen(Some("nothing"), false)
            };
            let me = crate::caller::as_caller(vars(&[]), || w.recipient_of(&unborn));
            assert_eq!(me.map(|m| m.worktree), Some("nothing".into()));
            let session =
                crate::caller::as_caller(vars(&[]), || w.session_of("/w/a", &unborn, status));
            assert_eq!(
                format!("{:#}", session.unwrap_err()),
                "/w/a is no git worktree with a commit: its branch has no commit"
            );
        })
    }

    /// A status that cannot be read is the session's error.
    #[test]
    fn a_status_that_cannot_be_read_is_an_error() {
        crate::in_kit(|_kit, programs| {
            let w = Worktrunk::new("h", programs.clone());
            let session = crate::caller::as_caller(vars(&[]), || {
                w.session_of("/w/a", &seen(Some("unit/a"), true), || {
                    Err(anyhow::anyhow!("index file corrupt")).context("git status in /w/a")
                })
            });
            assert_eq!(
                format!("{:#}", session.unwrap_err()),
                "git status in /w/a: index file corrupt"
            );
        })
    }

    /// `clients-never-fetch-or-start-a-tool`: worktrunk's `[merge] remove`
    /// is read from its user config file, with no `wt` started; a missing
    /// file, table or key, or a file that cannot be read, removes.
    #[test]
    fn worktrunks_remove_is_read_from_its_file() {
        assert!(!removes_in(Some("[merge]\nremove = false\n")));
        assert!(removes_in(Some("[merge]\nremove = true\n")));
        assert!(removes_in(Some("[merge]\nsquash = true\n")));
        assert!(removes_in(Some("[list]\nfull = true\n")));
        assert!(removes_in(Some("not toml [")));
        assert!(removes_in(None));
    }
}
