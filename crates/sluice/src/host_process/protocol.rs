//! What a command and the host process say to each other on its socket:
//! lines of JSON. A command says `hello` with its version, the process
//! answers with its own, and the command asks one request on the
//! connection; a subscription and a session's command keep their connection
//! open, the command's output sent as it comes.

use std::collections::BTreeMap;
use std::io::{BufRead, Write};
use std::path::PathBuf;

use anyhow::{bail, Context, Result};
use serde::{Deserialize, Serialize};

use super::pass::Report;
use super::room::{InLine, Share, Turn, Waiting, WaitingCombination};
use super::version::naming;
use crate::version::Version;

/// What a command says first on a connection: its version, its revision
/// and its build
/// (`a-tool-reads-its-version-from-the-package-that-installed-it`).
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct Hello {
    /// Its version, as its package names it; empty where it names none.
    pub hello: String,
    /// The revision it was built from. A command of a release before it
    /// says none.
    #[serde(default)]
    pub revision: String,
    /// The build that made it: the compiler and the target.
    #[serde(default)]
    pub build: String,
}

impl Hello {
    /// The hello of a command of `version`, built as this process was.
    pub fn of(version: Option<&Version>) -> Hello {
        Hello {
            hello: version.map(ToString::to_string).unwrap_or_default(),
            revision: crate::REVISION.to_string(),
            build: crate::BUILD.to_string(),
        }
    }

    /// The command's version; `None` where it says none.
    pub fn version(&self) -> Option<Version> {
        Version::parse(&self.hello)
    }

    /// How words name the command: its version, or its revision where it
    /// has none.
    pub fn naming(&self) -> String {
        naming(self.version().as_ref(), &self.revision)
    }
}

/// The process as it answers `hello`, and as `host/version` names it.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct Named {
    /// Its version, as its package names it; empty where it names none, so
    /// a command of an earlier release reads it still.
    pub version: String,
    /// The revision it was built from. A process of a release before it
    /// names none.
    #[serde(default)]
    pub revision: String,
    /// The build that made it: the compiler and the target.
    #[serde(default)]
    pub build: String,
    pub pid: u32,
    /// When it started, RFC 3339, to the millisecond, so an image started
    /// afresh in place within the second its pid's last image started is
    /// told apart.
    pub since: String,
    /// Whether it passes only when asked: a follower of it asks a pass at
    /// each of its own ticks, whatever its own setting.
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub asked_only: bool,
    /// Whether it is `sluice daemon`, which never ends for being idle and
    /// hands over by starting afresh in place. An older process says
    /// nothing of it.
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub daemon: bool,
    /// The executable it runs, resolved through every link: what a service
    /// manager's activation compares with the program it installs. An older
    /// process says nothing of it.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub program: Option<PathBuf>,
}

impl Named {
    /// Its version; `None` where it names none.
    pub fn release(&self) -> Option<Version> {
        Version::parse(&self.version)
    }

    /// How words name it: its version, or its revision where it has none.
    pub fn naming(&self) -> String {
        naming(self.release().as_ref(), &self.revision)
    }
}

/// What follows the host process's passes of a repository, and how a
/// subscription follows a folder.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum FollowKind {
    /// `sluice overview --watch`: its repository is read each second while
    /// work is in play, and on a file event otherwise.
    #[default]
    Watch,
    /// `sluice wait`, a waiting submit or `wt submit`.
    Wait,
    /// `sluice run`, which prints each pass.
    Run,
}

/// A folder that `subscribe` names, and how the client follows it.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct Added {
    pub folder: PathBuf,
    #[serde(rename = "as", default)]
    pub kind: FollowKind,
}

/// A line a client sends on a subscription: `add` or `remove`.
pub type SubscriptionAsk = super::subscription::Ask<FollowKind>;

/// A line `sluice host` sends on a subscription: a folder's `document`, a
/// folder's `pass`, a forecast, a followed worktree's line, a part of a
/// followed state, a line that says it lives, or an error.
pub type SubscriptionLine = super::subscription::Sent<serde_json::Value, Report, WorktreeLine>;

/// A followed worktree, as `sluice host` reads it with gix.
#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct WorktreeLine {
    /// The folder the client follows, as it named it.
    pub folder: PathBuf,
    /// The repository's common folder, absolute with no links; `None` for
    /// a folder in no repository, which then leaves the subscription.
    pub repository: Option<PathBuf>,
    /// Whether sluice serves the repository: the host's index lists it,
    /// or its records list a branch, or a revision this host holds has
    /// the policy. A line where it does not, a folder in no repository's
    /// among them, ends its follow, and `sluice host` notes the repository
    /// nowhere and asks its remote nothing for it.
    #[serde(default)]
    pub set_up: bool,
    /// The worktree's top; `None` in a bare repository or its git folder.
    pub top: Option<PathBuf>,
    /// The branch checked out; `None` for a detached head.
    pub branch: Option<String>,
    /// The commit of the head; `None` where the branch has no commit.
    pub head: Option<String>,
    /// For each branch the repository's overview lists at a revision, how
    /// many commits of the head are not on that revision.
    pub ahead: std::collections::BTreeMap<String, u64>,
    /// For each branch the repository's overview lists at a revision, how
    /// many commits of that revision are not on the head. A line of an
    /// older `sluice host` has none.
    #[serde(default)]
    pub behind: std::collections::BTreeMap<String, u64>,
    /// Each remote's address as it is configured, before any rewrite.
    pub remotes: std::collections::BTreeMap<String, String>,
    /// The words of the last read, where it failed: the line keeps what
    /// the last read that did not fail gave, and the follow reads again
    /// at the next event or the backstop. A read error ends no follow.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub error: Option<String>,
}

/// A submission a wait follows: its number and its branch.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct Followed {
    pub id: u64,
    pub branch: String,
}

/// What a wait asks of `sluice host`: its command's arguments, the
/// submission it waits on and the one it follows, where it knows them.
#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct WaitAsk {
    /// `sluice wait`'s target: a submission's number or a branch.
    pub target: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub branch: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub pull_request: Option<u64>,
    /// The waiting worktree, whose outcome the wait hands over; none for a
    /// wait that hands over nothing, a submit by name's.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub worktree: Option<String>,
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub json: bool,
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub confirm: bool,
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub confirm_landing: bool,
    /// The submission it waits on, once it knows it.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub own: Option<Followed>,
    /// The submission it follows now, its own or what carries its work.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub following: Option<Followed>,
    /// A waiting submit's copy, which its record's document carries.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub copy: Option<sluice_core::ops::CopyDiffers>,
    /// The pull request it follows, as its last step left it.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub pull: Option<Box<PullWait>>,
    /// The act of several worktrees it waits on, in their order.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub group: Option<GroupWait>,
    /// The act of several pull requests it waits on, as its last step
    /// left it.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub pulls: Option<Box<PullGroupWait>>,
    /// The wait stops with this exit, out of time or stopped: `sluice host`
    /// says what it waits on as it stands, and reads no forge for it.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub stopped: Option<i32>,
    /// When the wait's `--timeout` runs out, RFC 3339: a forge read of its
    /// step is tried again until then.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub deadline: Option<String>,
    /// The wait's time as it asks this step. Where `sluice host` passes
    /// only when asked, the step is at this time, as a pass is at the time
    /// of the command that asks it.
    pub at: chrono::DateTime<chrono::Utc>,
}

/// A pull request a wait follows, as its last step left it: `sluice host`
/// reads the forge for each step, and the wait carries what it said.
#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct PullWait {
    pub branch: String,
    pub number: u64,
    /// The worktree whose branch opened it, which its outcome is handed
    /// over to; none for a branch named.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub delivered_to: Option<String>,
    /// The submission the wait follows the request
    /// for (`a-wait-reports-its-own-submissions-end-and-never-anothers`).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub follows_for: Option<sluice_core::records::Submission>,
    /// A waiting submit's and `sluice wait <branch>`'s own is the first
    /// submission of the request it reads.
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub takes_own: bool,
    /// The commit that the submit offered, where the wait is a submit's.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub head: Option<sluice_seams::Rev>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub own: Option<sluice_core::records::Submission>,
    /// Its state and the lines beneath it, as last said.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub last: Option<(String, Vec<String>)>,
    /// Where it stands on the host that takes it in, as last read, and as
    /// last said, where that is another host.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub there: Option<crate::There>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub said_there: Option<String>,
    /// The submission it was last read taken in as.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub taken: Option<u64>,
    /// The end of the spent allowance the wait has said, which no later
    /// step says again.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub told: Option<chrono::DateTime<chrono::Utc>>,
}

/// One worktree of an act a wait follows.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct GroupItem {
    pub id: u64,
    /// The worktree, as the act named it.
    pub worktree: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub copy: Option<sluice_core::ops::CopyDiffers>,
    /// What carries its work, where its wait follows another.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub following: Option<Followed>,
}

/// An act of several worktrees a wait follows, each in turn.
#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct GroupWait {
    pub branch: String,
    pub items: Vec<GroupItem>,
}

/// One pull request of an act a wait follows.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct PullItem {
    pub number: u64,
    /// The worktree, as the act named it.
    pub worktree: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub copy: Option<sluice_core::ops::CopyDiffers>,
    /// The commit that the act offers.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub head: Option<sluice_seams::Rev>,
    /// The submission the act queued for it, where it took its group
    /// whole, and what was queued ahead of it.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub id: Option<u64>,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub ahead: Vec<u64>,
    /// How it was decided, once a step read it so.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub decided: Option<crate::Followed>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub last: Option<(String, Vec<String>)>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub there: Option<crate::There>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub said_there: Option<String>,
}

/// An act of several pull requests a wait follows, as its last step
/// left it.
#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct PullGroupWait {
    pub branch: String,
    pub items: Vec<PullItem>,
    /// The end of the spent allowance the wait has said, which no later
    /// step says again.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub told: Option<chrono::DateTime<chrono::Utc>>,
}

/// What `sluice submit` asks of `sluice host`: its command's arguments.
#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct SubmitAsk {
    pub branch: String,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub after: Vec<u64>,
    #[serde(default, skip_serializing_if = "is_zero")]
    pub priority: i64,
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub no_wait: bool,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub subject: Vec<String>,
    /// The drive the submission's work belongs to, as the command names
    /// it, which each submission it makes keeps
    /// (`a-submissions-drive-is-the-one-its-caller-names`).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub drive: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub head: Option<String>,
    /// The commit that each head must be, in their order.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub match_head_commit: Vec<String>,
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub status: bool,
    /// The worktrees as the command names them, each from its folder.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub worktree: Vec<String>,
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub json: bool,
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub confirm: bool,
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub confirm_landing: bool,
    /// What Flume submits for; no command of a person names it.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub launch: Option<LaunchAsk>,
}

/// The launch, its lease and the submission, by Flume's own numbers. `sluice
/// host` makes the submission's id of the launch, the place, the lease and the
/// submission's number, so the same submission asked again makes no second one.
#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct LaunchAsk {
    #[serde(default)]
    pub launch_id: Option<String>,
    #[serde(default)]
    pub place_id: Option<String>,
    #[serde(default)]
    pub lease_number: Option<u64>,
    #[serde(default)]
    pub launch_event_number: Option<u64>,
    #[serde(default)]
    pub submission_number: Option<u64>,
}

impl LaunchAsk {
    /// What it names, or the words that refuse it.
    pub fn read(self) -> Result<sluice_core::ops::Launched, String> {
        for (field, id) in [("launch_id", &self.launch_id), ("place_id", &self.place_id)] {
            if let Some(id) = id {
                sluice_core::told::asked(&format!("the launch's {field}"), id)?;
            }
        }
        for (field, number) in [
            ("lease_number", self.lease_number),
            ("launch_event_number", self.launch_event_number),
            ("submission_number", self.submission_number),
        ] {
            if number.is_some_and(|n| n > sluice_core::told::MOST.unsigned_abs()) {
                let most = sluice_core::told::MOST;
                return Err(format!("the submit's {field} is more than {most}"));
            }
        }
        let missing = |field| format!("the submit's launch names no {field}");
        if self.lease_number.is_some() && self.launch_id.is_none() {
            return Err("the submit's launch names a lease_number and no launch_id".into());
        }
        Ok(sluice_core::ops::Launched {
            launch: self.launch_id,
            place: self.place_id.ok_or_else(|| missing("place_id"))?,
            lease: self.lease_number,
            launch_event: self.launch_event_number,
            submission: self
                .submission_number
                .ok_or_else(|| missing("submission_number"))?,
        })
    }
}

/// What `sluice check` asks of `sluice host`: its command's arguments.
#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct CheckAsk {
    pub revision: String,
    pub checks: Vec<String>,
    /// The branch, the repository's default where the command names none.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub branch: Option<String>,
    /// The command waits: it is answered with the document its wait
    /// follows on from, whatever it prints at its end.
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub wait: bool,
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub json: bool,
    /// Each check runs once more, whatever is known of it there.
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub again: bool,
}

fn is_zero(n: &i64) -> bool {
    *n == 0
}

/// How `sluice host` answers a submit: what the submit printed, and, for a
/// waiting submit, the wait it follows next.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct Submitted {
    pub output: Output,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub wait: Option<WaitAsk>,
    /// Whether the submit said its submission queued, so the wait says it
    /// no more.
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub queued: bool,
}

/// How `sluice host` answers a wait's step.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "kebab-case")]
pub enum WaitStep {
    /// The wait ends: its report, the hand-over recorded, and its exit.
    Ended(Output),
    /// The wait follows `follows`, its own submission `own` or what carries
    /// its work, as the records hold each now.
    Follow {
        own: sluice_core::records::Submission,
        follows: sluice_core::records::Submission,
        /// What the step said, as `sluice wait` said it, such as what
        /// carries its work.
        #[serde(default, skip_serializing_if = "String::is_empty")]
        said: String,
        /// The lines the step said on standard error.
        #[serde(default, skip_serializing_if = "Vec::is_empty")]
        stderr: Vec<String>,
    },
    /// The wait follows a pull request, as this step left it, and
    /// says `said`.
    Pull {
        pull: Box<PullWait>,
        #[serde(default, skip_serializing_if = "String::is_empty")]
        said: String,
        #[serde(default, skip_serializing_if = "Vec::is_empty")]
        stderr: Vec<String>,
    },
    /// The wait follows an act's pull requests, as this step left them.
    Pulls {
        pulls: Box<PullGroupWait>,
        #[serde(default, skip_serializing_if = "String::is_empty")]
        said: String,
        #[serde(default, skip_serializing_if = "Vec::is_empty")]
        stderr: Vec<String>,
    },
}

/// A request, after `hello`.
///
/// The reads (`status`, `overview`, `home`, `forecast`, `inbox`, `outcomes` and
/// `previews`) each name the client's folder, an absolute path, and the
/// command's own arguments; `sluice host` answers each with `output`. So does
/// each change (`submit`, `submit-commit`, `amend`, `withdraw`, `confirm`, `release`, `branch`
/// and `protect`), naming its caller's session and trace context too, and
/// so does `refresh`.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(tag = "ask", rename_all = "kebab-case")]
pub enum Request {
    /// `sluice status`, in each form.
    Status {
        folder: PathBuf,
        /// The caller's session variables.
        #[serde(default, skip_serializing_if = "BTreeMap::is_empty")]
        caller: BTreeMap<String, String>,
        #[serde(default, skip_serializing_if = "Option::is_none")]
        target: Option<String>,
        #[serde(default, skip_serializing_if = "std::ops::Not::not")]
        all: bool,
        #[serde(default, skip_serializing_if = "std::ops::Not::not")]
        json: bool,
        #[serde(default, skip_serializing_if = "Option::is_none")]
        branch: Option<String>,
    },
    /// `sluice overview` without `--watch`.
    Overview {
        folder: PathBuf,
        /// The caller's session variables.
        #[serde(default, skip_serializing_if = "BTreeMap::is_empty")]
        caller: BTreeMap<String, String>,
        #[serde(default, skip_serializing_if = "std::ops::Not::not")]
        json: bool,
    },
    /// The home view, `sluice` with no command, of the worktree at
    /// `worktree`.
    Home {
        folder: PathBuf,
        /// The caller's session variables.
        #[serde(default, skip_serializing_if = "BTreeMap::is_empty")]
        caller: BTreeMap<String, String>,
        worktree: PathBuf,
        #[serde(default, skip_serializing_if = "std::ops::Not::not")]
        json: bool,
    },
    /// `sluice submit --check`: a forecast of `worktree`'s head, or of the
    /// branch `head`, on `branch`.
    Forecast {
        folder: PathBuf,
        /// The caller's session variables.
        #[serde(default, skip_serializing_if = "BTreeMap::is_empty")]
        caller: BTreeMap<String, String>,
        branch: String,
        worktree: PathBuf,
        #[serde(default, skip_serializing_if = "Option::is_none")]
        head: Option<String>,
        #[serde(default, skip_serializing_if = "Vec::is_empty")]
        after: Vec<u64>,
        #[serde(default, skip_serializing_if = "std::ops::Not::not")]
        json: bool,
    },
    /// `sluice inbox` of the worktree at `worktree`.
    Inbox {
        folder: PathBuf,
        /// The caller's session variables.
        #[serde(default, skip_serializing_if = "BTreeMap::is_empty")]
        caller: BTreeMap<String, String>,
        worktree: PathBuf,
        #[serde(default, skip_serializing_if = "std::ops::Not::not")]
        json: bool,
        #[serde(default, skip_serializing_if = "std::ops::Not::not")]
        confirm: bool,
        #[serde(default, skip_serializing_if = "std::ops::Not::not")]
        new: bool,
    },
    /// `sluice outcomes`, in the store of the drive `drive`, `local` where
    /// it names none, past the number `after` gives, as its text
    /// (`sluice-outcomes-reads-every-delivery-after-a-position`).
    Outcomes {
        folder: PathBuf,
        /// The caller's session variables.
        #[serde(default, skip_serializing_if = "BTreeMap::is_empty")]
        caller: BTreeMap<String, String>,
        #[serde(default, skip_serializing_if = "Option::is_none")]
        drive: Option<String>,
        #[serde(default, skip_serializing_if = "Option::is_none")]
        after: Option<String>,
        #[serde(default, skip_serializing_if = "std::ops::Not::not")]
        json: bool,
    },
    /// A wait's step: where its submission stands, as `wait`.
    Wait {
        folder: PathBuf,
        #[serde(default, skip_serializing_if = "BTreeMap::is_empty")]
        caller: BTreeMap<String, String>,
        #[serde(flatten)]
        wait: WaitAsk,
    },
    /// `sluice exec` from `folder`: a session's checks, or the command
    /// after `--`, in the worktree `worktree`, which `sluice host` runs as
    /// its worker, its output sent as it comes.
    Exec {
        folder: PathBuf,
        /// The caller's session variables.
        #[serde(default, skip_serializing_if = "BTreeMap::is_empty")]
        caller: BTreeMap<String, String>,
        /// The variables of the caller's environment that a run keeps.
        #[serde(default, skip_serializing_if = "BTreeMap::is_empty")]
        run_env: BTreeMap<String, String>,
        /// The command's own telemetry choices, `--otel` among them, which
        /// choose its telemetry alone.
        #[serde(default, skip_serializing_if = "crate::telemetry::Choices::is_empty")]
        otel: crate::telemetry::Choices,
        branch: String,
        #[serde(default, skip_serializing_if = "Vec::is_empty")]
        command: Vec<String>,
        worktree: PathBuf,
        #[serde(default, skip_serializing_if = "std::ops::Not::not")]
        json: bool,
        #[serde(default, skip_serializing_if = "std::ops::Not::not")]
        release: bool,
    },
    /// `sluice preview` from `folder`: its command a worker of `sluice
    /// host`, which stays after the connection closes, until its release.
    Preview {
        folder: PathBuf,
        #[serde(default, skip_serializing_if = "BTreeMap::is_empty")]
        caller: BTreeMap<String, String>,
        #[serde(default, skip_serializing_if = "BTreeMap::is_empty")]
        run_env: BTreeMap<String, String>,
        /// The command's own telemetry choices, `--otel` among them, which
        /// choose its telemetry alone.
        #[serde(default, skip_serializing_if = "crate::telemetry::Choices::is_empty")]
        otel: crate::telemetry::Choices,
        branch: String,
        revision: String,
        /// The drive the preview belongs to, as the command names it; none
        /// where it names none
        /// (`a-previews-drive-is-the-one-its-caller-names`).
        #[serde(default, skip_serializing_if = "Option::is_none")]
        drive: Option<String>,
        #[serde(default, skip_serializing_if = "std::ops::Not::not")]
        wait: bool,
        #[serde(default, skip_serializing_if = "std::ops::Not::not")]
        json: bool,
    },
    /// `sluice equip` from `folder`, its steps workers of `sluice host`,
    /// the worktree's top found from the folder.
    Equip {
        folder: PathBuf,
        #[serde(default, skip_serializing_if = "BTreeMap::is_empty")]
        caller: BTreeMap<String, String>,
        #[serde(default, skip_serializing_if = "BTreeMap::is_empty")]
        run_env: BTreeMap<String, String>,
        /// The command's own telemetry choices, `--otel` among them, which
        /// choose its telemetry alone.
        #[serde(default, skip_serializing_if = "crate::telemetry::Choices::is_empty")]
        otel: crate::telemetry::Choices,
        branch: String,
        #[serde(default, skip_serializing_if = "Option::is_none")]
        at: Option<String>,
        #[serde(default, skip_serializing_if = "std::ops::Not::not")]
        json: bool,
    },
    /// `sluice release` of the worktree `worktree`, its release command a
    /// worker of `sluice host`.
    ReleaseWorktree {
        folder: PathBuf,
        #[serde(default, skip_serializing_if = "BTreeMap::is_empty")]
        caller: BTreeMap<String, String>,
        #[serde(default, skip_serializing_if = "BTreeMap::is_empty")]
        run_env: BTreeMap<String, String>,
        /// The command's own telemetry choices, `--otel` among them, which
        /// choose its telemetry alone.
        #[serde(default, skip_serializing_if = "crate::telemetry::Choices::is_empty")]
        otel: crate::telemetry::Choices,
        worktree: PathBuf,
        #[serde(default, skip_serializing_if = "std::ops::Not::not")]
        accept_failure: bool,
        #[serde(default, skip_serializing_if = "std::ops::Not::not")]
        json: bool,
    },
    /// `sluice forge check`, run in `sluice host` with the caller's
    /// `GH_TOKEN` or `GITHUB_TOKEN` as the operator's token.
    ForgeCheck {
        folder: PathBuf,
        #[serde(default, skip_serializing_if = "BTreeMap::is_empty")]
        caller: BTreeMap<String, String>,
        #[serde(default, skip_serializing_if = "Option::is_none")]
        branch: Option<String>,
        #[serde(default, skip_serializing_if = "std::ops::Not::not")]
        json: bool,
    },
    /// `sluice init actions`, run in `sluice
    /// host` with the caller's `AWS_PROFILE` and `AWS_REGION`.
    Init {
        folder: PathBuf,
        #[serde(default, skip_serializing_if = "BTreeMap::is_empty")]
        caller: BTreeMap<String, String>,
        init: crate::InitCommand,
    },
    /// `sluice pool check`, run in `sluice host` with the caller's
    /// `AWS_PROFILE` and `AWS_REGION`.
    PoolCheck {
        folder: PathBuf,
        #[serde(default, skip_serializing_if = "BTreeMap::is_empty")]
        caller: BTreeMap<String, String>,
        branch: String,
    },
    /// `sluice mark-earlier`, run in `sluice host`, whose git pushes the
    /// marks.
    MarkEarlier {
        folder: PathBuf,
        #[serde(default, skip_serializing_if = "BTreeMap::is_empty")]
        caller: BTreeMap<String, String>,
        /// The remotes to mark though no policy names them.
        #[serde(default, skip_serializing_if = "Vec::is_empty")]
        remotes: Vec<String>,
    },
    /// `sluice guard`: why the Claude Code guard refuses the Bash call
    /// `command`, run in `folder`, as `sluice host` judges it.
    Guard { folder: PathBuf, command: String },
    /// `sluice protect --list`: the patterns of the policy committed at
    /// `folder`'s head.
    Protected {
        folder: PathBuf,
        #[serde(default, skip_serializing_if = "std::ops::Not::not")]
        json: bool,
    },
    /// `sluice previews`.
    Previews {
        folder: PathBuf,
        #[serde(default, skip_serializing_if = "BTreeMap::is_empty")]
        caller: BTreeMap<String, String>,
        #[serde(default, skip_serializing_if = "std::ops::Not::not")]
        json: bool,
    },
    /// `sluice submit`, but `--check`, which is a forecast.
    Submit {
        folder: PathBuf,
        #[serde(default, skip_serializing_if = "BTreeMap::is_empty")]
        caller: BTreeMap<String, String>,
        #[serde(flatten)]
        submit: SubmitAsk,
    },
    /// `sluice submit --match-head-commit`. A request of its own, so a
    /// `sluice host` that does not know it answers with an error and submits
    /// nothing: under `submit` it would pass over the commits and take the
    /// head as it found it. Answered as `submit` is.
    SubmitCommit {
        folder: PathBuf,
        #[serde(default, skip_serializing_if = "BTreeMap::is_empty")]
        caller: BTreeMap<String, String>,
        #[serde(flatten)]
        submit: SubmitAsk,
    },
    /// `sluice amend`.
    Amend {
        folder: PathBuf,
        #[serde(default, skip_serializing_if = "BTreeMap::is_empty")]
        caller: BTreeMap<String, String>,
        id: u64,
        #[serde(default, skip_serializing_if = "Option::is_none")]
        after: Option<Vec<u64>>,
        #[serde(default, skip_serializing_if = "Option::is_none")]
        priority: Option<i64>,
        by: String,
        #[serde(default, skip_serializing_if = "std::ops::Not::not")]
        json: bool,
        #[serde(default, skip_serializing_if = "Option::is_none")]
        branch: Option<String>,
    },
    /// `sluice withdraw`.
    Withdraw {
        folder: PathBuf,
        #[serde(default, skip_serializing_if = "BTreeMap::is_empty")]
        caller: BTreeMap<String, String>,
        id: u64,
        by: String,
        #[serde(default, skip_serializing_if = "std::ops::Not::not")]
        json: bool,
        #[serde(default, skip_serializing_if = "Option::is_none")]
        branch: Option<String>,
    },
    /// `sluice confirm` for the worktree at `worktree`.
    Confirm {
        folder: PathBuf,
        #[serde(default, skip_serializing_if = "BTreeMap::is_empty")]
        caller: BTreeMap<String, String>,
        keys: Vec<String>,
        #[serde(default, skip_serializing_if = "Option::is_none")]
        who: Option<String>,
        worktree: PathBuf,
        #[serde(default, skip_serializing_if = "std::ops::Not::not")]
        json: bool,
    },
    /// `sluice release` of a checkout or a preview, by its name.
    Release {
        folder: PathBuf,
        #[serde(default, skip_serializing_if = "BTreeMap::is_empty")]
        caller: BTreeMap<String, String>,
        name: String,
        #[serde(default, skip_serializing_if = "std::ops::Not::not")]
        accept_failure: bool,
        #[serde(default, skip_serializing_if = "std::ops::Not::not")]
        json: bool,
    },
    /// `sluice branch create`, `accept` or `delete`.
    Branch {
        folder: PathBuf,
        #[serde(default, skip_serializing_if = "BTreeMap::is_empty")]
        caller: BTreeMap<String, String>,
        branch: crate::BranchCommand,
    },
    /// `sluice protect`, or `sluice protect --remove`.
    Protect {
        folder: PathBuf,
        #[serde(default, skip_serializing_if = "BTreeMap::is_empty")]
        caller: BTreeMap<String, String>,
        #[serde(default, skip_serializing_if = "std::ops::Not::not")]
        remove: bool,
        #[serde(default, skip_serializing_if = "std::ops::Not::not")]
        json: bool,
    },
    /// `sluice check`: checks asked for at a landed revision. Answered with
    /// `output`.
    Check {
        folder: PathBuf,
        #[serde(default, skip_serializing_if = "BTreeMap::is_empty")]
        caller: BTreeMap<String, String>,
        check: CheckAsk,
    },
    /// A step of `sluice check --wait`: where what it asked for stands, a
    /// read that asks for nothing. Answered with `output`, a document.
    Checks {
        folder: PathBuf,
        #[serde(default, skip_serializing_if = "BTreeMap::is_empty")]
        caller: BTreeMap<String, String>,
        asked: sluice_core::Asked,
    },
    /// `sluice check --status`: where named checks stand at a revision, a
    /// read that asks for none. A request of its own, so a `sluice host`
    /// that does not know it answers with an error and asks for no check.
    /// Answered with `output`.
    CheckStatus {
        folder: PathBuf,
        #[serde(default, skip_serializing_if = "BTreeMap::is_empty")]
        caller: BTreeMap<String, String>,
        /// The branch, the repository's default where the command names
        /// none.
        #[serde(default, skip_serializing_if = "Option::is_none")]
        branch: Option<String>,
        revision: String,
        checks: Vec<String>,
        #[serde(default, skip_serializing_if = "std::ops::Not::not")]
        json: bool,
    },
    /// `sluice refresh`: each remote's copy, or `remote`'s, brought up
    /// through the repository's one fetcher; with `branch`, the head of the
    /// branch as its remote holds it now. Answered with `output`, with no
    /// wait for a round.
    Refresh {
        folder: PathBuf,
        #[serde(default, skip_serializing_if = "BTreeMap::is_empty")]
        caller: BTreeMap<String, String>,
        #[serde(default, skip_serializing_if = "Option::is_none")]
        branch: Option<String>,
        #[serde(default, skip_serializing_if = "Option::is_none")]
        remote: Option<String>,
        #[serde(default, skip_serializing_if = "std::ops::Not::not")]
        json: bool,
    },
    /// Serve `folders`, and the folders that the client adds after on the
    /// connection, each with its newest overview. With `alive`, a line comes
    /// every ten seconds too, whatever changes, so the client can bound its
    /// wait for one.
    Subscribe {
        #[serde(default, skip_serializing_if = "Vec::is_empty")]
        folders: Vec<Added>,
        #[serde(default, skip_serializing_if = "std::ops::Not::not")]
        alive: bool,
    },
    /// The repository has work: hold it, and pass it at once.
    Serve { repository: PathBuf },
    /// A submitter's claim of the worktree whose top is `worktree`, on
    /// `branch`, for the submitter serving `socket`: taken only where the
    /// sender serves `socket`, and answered `ok` or with the words of its
    /// refusal (`a-worktree-names-its-one-submitter`).
    Claim {
        worktree: PathBuf,
        branch: String,
        socket: PathBuf,
    },
    /// The end of the claim of `worktree` for `socket`, taken only from the
    /// process serving `socket`.
    ReleaseClaim { worktree: PathBuf, socket: PathBuf },
    /// One round of `branch` of the repository that holds `folder`,
    /// answered with the step's document.
    Step { folder: PathBuf, branch: String },
    /// A pass of the repository that holds `folder` now, answered once it
    /// ends. `at`, RFC 3339, is the asker's time: where passes are taken
    /// only when asked, the pass is at that time, so the host process's
    /// time is its askers', however many ask.
    Pass {
        folder: PathBuf,
        #[serde(default, skip_serializing_if = "Option::is_none")]
        at: Option<String>,
    },
    /// The results `wants` names, as `branch`'s gate reads them, answered
    /// from the host process's index of the repository on the connection's
    /// own thread.
    Results {
        repository: PathBuf,
        branch: String,
        wants: sluice_seams::ResultAsk,
    },
    /// What each of `tasks` measured in its last results on `branch` that
    /// this host ran, as `sluice costs` shows them, answered from the host
    /// process's index of the repository on the connection's own thread.
    Measured {
        repository: PathBuf,
        branch: String,
        tasks: std::collections::BTreeSet<String>,
    },
    /// Whether to let the git transaction `lines`, in git's `prepared`
    /// state, go: what branch protection's hook sends, answered with
    /// `output`, its refusal on standard error and its exit. `folder` is
    /// where git ran the hook, `git_dir` git's `GIT_DIR` there where it set
    /// one, and `by` the command line of the git that ran it.
    ReferenceTransaction {
        folder: PathBuf,
        #[serde(default, skip_serializing_if = "Option::is_none")]
        git_dir: Option<PathBuf>,
        by: String,
        lines: String,
    },
    /// Hand over, for a newer sluice. `program` is the asker's executable,
    /// resolved through every link, which the host process starts afresh in
    /// place as; an older command sends none, and the host process starts
    /// afresh as its own. `ends` says that the asker takes the host's place
    /// itself, as a daemon does: the host process ends, and its runs end
    /// with it. A host process of an older sluice ends on any `hand-over`.
    HandOver {
        #[serde(default, skip_serializing_if = "Option::is_none")]
        program: Option<PathBuf>,
        #[serde(default, skip_serializing_if = "std::ops::Not::not")]
        ends: bool,
    },
    /// `sluice drain`: with `close`, close the host to new checks; then,
    /// with `wait`, wait until no check runs on it, the checks named as
    /// they change, and answer with `output`. A client whose host process
    /// started afresh meanwhile asks again without `close`, so it closes no
    /// host that was opened since.
    Drain {
        #[serde(default, skip_serializing_if = "std::ops::Not::not")]
        close: bool,
        #[serde(default, skip_serializing_if = "std::ops::Not::not")]
        wait: bool,
        #[serde(default, skip_serializing_if = "std::ops::Not::not")]
        json: bool,
    },
    /// `sluice undrain`: open the host again, answered with `output`.
    Undrain {
        #[serde(default, skip_serializing_if = "std::ops::Not::not")]
        json: bool,
    },
}

impl Request {
    /// The submit `submit` from `folder`, under the name that its commits
    /// ask for.
    pub fn submitting(
        folder: PathBuf,
        caller: BTreeMap<String, String>,
        submit: SubmitAsk,
    ) -> Request {
        match submit.match_head_commit.is_empty() {
            true => Request::Submit {
                folder,
                caller,
                submit,
            },
            false => Request::SubmitCommit {
                folder,
                caller,
                submit,
            },
        }
    }

    /// What a submit asks, under either name; `None` for any other request.
    pub fn submit(&self) -> Option<&SubmitAsk> {
        match self {
            Request::Submit { submit, .. } | Request::SubmitCommit { submit, .. } => Some(submit),
            _ => None,
        }
    }

    /// Why a submit's name and its commits do not go together; `None` where
    /// they do, and for any other request.
    pub fn misnamed(&self) -> Option<&'static str> {
        match self {
            Request::Submit { submit, .. } if !submit.match_head_commit.is_empty() => {
                Some("a submit that names a commit asks as `submit-commit`; nothing was submitted")
            }
            Request::SubmitCommit { submit, .. } if submit.match_head_commit.is_empty() => {
                Some("a `submit-commit` names no commit; nothing was submitted")
            }
            _ => None,
        }
    }

    /// The request as the host process's log names it: with no variable of
    /// its caller's environment, a token among them, and of a command to run
    /// its program alone, since its arguments can hold a secret
    /// (`no-tool-repeats-a-secret-or-a-private-name@05fee066a88b`).
    pub fn said(&self) -> String {
        let Ok(serde_json::Value::Object(mut fields)) = serde_json::to_value(self) else {
            return String::new();
        };
        for of_the_environment in ["caller", "run_env", "otel"] {
            fields.remove(of_the_environment);
        }
        if let Some(command) = fields.get_mut("command") {
            let program = command.get(0).and_then(|p| p.as_str()).unwrap_or_default();
            let plain = |c: char| c.is_ascii_alphanumeric() || "/._-".contains(c);
            *command = match !program.is_empty() && program.chars().all(plain) {
                true => program.into(),
                false => "not shown".into(),
            };
        }
        // Git's transaction and the command line that ran it.
        if matches!(self, Request::ReferenceTransaction { .. }) {
            fields.remove("lines");
            fields.remove("by");
        }
        serde_json::Value::Object(fields).to_string()
    }
}

/// A repository's reading, as the host process holds it for a read: whether
/// it was current, when it ended, and the words a remote refused it with,
/// where one did.
#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct Reading {
    pub current: bool,
    /// When it ended, RFC 3339; `None` where none has.
    #[serde(default)]
    pub ended: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub refused: Option<String>,
    /// Whether the look made it, which writes no reader's document: a
    /// one-shot overview then renders the records as the host holds them,
    /// never a document an earlier pass wrote.
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub looked: bool,
    /// The branches the reading's last ask read as last fetched, each with
    /// the remote's refusal: what a read's call binds the repository with,
    /// as the host holds it. It stays in the host process.
    #[serde(skip)]
    pub stale: std::collections::BTreeMap<String, sluice_seams::ReadRefused>,
}

/// A session's or a preview's ask for its part of the host's room, for the
/// place `place`, held for `branch`, the branch its run is held to. The
/// place is the one its run counts for in the host's line: for a session,
/// the top of the worktree that holds the folder it is asked from, and for
/// a preview, the preview's name. It says what its run's checks declare,
/// `cost`, which the room resolves on the host's allocation, and answers
/// with the cost it held. An ask that carries no cost, as an older
/// command's, holds the even share
/// (`each-run-gets-the-cores-of-its-cost@8dc90c05b3bb`).
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct PartAsk {
    pub kind: sluice_seams::RunKind,
    pub place: String,
    pub branch: String,
    #[serde(default)]
    pub cost: sluice_seams::DeclaredCost,
}

/// The room as the process holds it, for a person to read.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct RoomView {
    pub bound: usize,
    pub reserve: usize,
    pub queue: usize,
    pub sessions: usize,
    pub waiting: Waiting,
    pub turn: Turn,
    /// When the host was drained, RFC 3339, while it is.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub drained: Option<String>,
    /// Each repository's runs under test and runs waiting, by its common
    /// git directory.
    #[serde(default)]
    pub repositories: BTreeMap<PathBuf, Share>,
    /// The sessions' and previews' runs that wait, the first to start
    /// first; empty from a host process that gives none.
    #[serde(default)]
    pub in_line: Vec<InLine>,
    /// The combinations that wait, in the order in which they start, each
    /// with why; empty from a host process that gives none.
    #[serde(default)]
    pub combinations: Vec<WaitingCombination>,
}

/// A read's answer: what the command prints on standard output, the lines
/// it says on standard error, and its exit code.
#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct Output {
    pub stdout: String,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub stderr: Vec<String>,
    pub code: i32,
    /// A wait's step that ends the wait: the number of the repository's
    /// last pass whose report went to its followers once the passes in
    /// flight as it read had ended, which the wait says before it
    /// prints this.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub pass: Option<u64>,
}

/// An answer.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "kebab-case")]
pub enum Answer {
    /// What a session's command writes on standard output, as it writes it,
    /// before its `output`.
    Stdout(String),
    /// A line that a session's command says on standard error, as it says
    /// it, before its `output`.
    Stderr(String),
    /// A read's output.
    Output(Output),
    /// A wait's step.
    Waited(WaitStep),
    /// A submit's output, and the wait it follows next.
    Submitted(Submitted),
    /// Done, for a serve or a hand-over.
    Ok,
    /// A step's document, as `sluice step --json` prints it.
    Step(serde_json::Value),
    /// A pass's report: for a pass, and each pass of a followed
    /// repository.
    Pass(Report),
    /// The results asked for, one JSON document per line.
    Results(String),
    /// What each task asked for measured, by task.
    Measured(BTreeMap<String, super::results::Measured>),
    /// The host process stops, and the `sluice exec` or `sluice preview`
    /// asked for waited for room: no run of it started, so its client may
    /// ask the next host process.
    NotStarted,
    /// The request could not be answered, in these words.
    Error(String),
}

/// Write `value` as one line, flushed.
pub fn send(to: &mut impl Write, value: &impl Serialize) -> Result<()> {
    let mut line = serde_json::to_vec(value)?;
    line.push(b'\n');
    to.write_all(&line)?;
    to.flush()?;
    Ok(())
}

/// The next line read as `T`; an error where the other end closed.
pub fn receive<T: for<'de> Deserialize<'de>>(from: &mut impl BufRead) -> Result<T> {
    let mut line = String::new();
    if from.read_line(&mut line)? == 0 {
        bail!("the host process closed the connection");
    }
    serde_json::from_str(line.trim_end()).with_context(|| format!("reading {:?}", line.trim_end()))
}

#[cfg(test)]
mod tests {
    use super::*;

    /// The request as an older sluice's host process knows it: `hand-over`
    /// with no field.
    #[derive(Debug, PartialEq, Deserialize)]
    #[serde(tag = "ask", rename_all = "kebab-case")]
    enum Older {
        HandOver,
    }

    /// What Flume names of a launch is read whole, or refused with the words
    /// that say what is wrong with it.
    #[test]
    fn a_submits_launch_is_read_or_refused_with_words() {
        let read = |launch: serde_json::Value| {
            let ask = serde_json::json!({"branch": "main", "launch": launch});
            let ask: SubmitAsk = serde_json::from_value(ask).unwrap();
            ask.launch.expect("a launch").read()
        };
        let whole = serde_json::json!({
            "launch_id": "l-1", "place_id": "p-1", "lease_number": 2,
            "launch_event_number": 7, "submission_number": 3
        });
        let launched = sluice_core::ops::Launched {
            launch: Some("l-1".into()),
            place: "p-1".into(),
            lease: Some(2),
            launch_event: Some(7),
            submission: 3,
        };
        assert_eq!(read(whole.clone()), Ok(launched));
        let none = serde_json::json!({
            "launch_id": null, "place_id": "p-1", "lease_number": null,
            "launch_event_number": null, "submission_number": 3
        });
        assert_eq!(read(none).unwrap().launch, None);
        for (field, value, words) in [
            ("place_id", serde_json::json!(null), "no place_id"),
            (
                "place_id",
                serde_json::json!(" "),
                "place_id is refused: it is empty",
            ),
            (
                "launch_id",
                serde_json::json!("/a"),
                "launch_id is refused: it holds a path",
            ),
            (
                "submission_number",
                serde_json::json!(null),
                "no submission_number",
            ),
            ("launch_id", serde_json::json!(null), "no launch_id"),
            (
                "lease_number",
                serde_json::json!(1u64 << 53),
                "lease_number is more than",
            ),
        ] {
            let mut wrong = whole.clone();
            wrong[field] = value;
            let why = read(wrong).unwrap_err();
            assert!(why.contains(words), "{field}: {why}");
        }
        let ask: SubmitAsk = serde_json::from_str(r#"{"branch": "main"}"#).unwrap();
        assert_eq!(ask.launch, None);
    }

    /// A newer sluice's command has a daemon start afresh in place: a
    /// `hand-over` naming the asker's executable reads as a hand-over
    /// naming it; one from an older command, which names none, reads as one
    /// naming none; and a host process of an older sluice reads the one
    /// naming it as its own bare `hand-over`, so it ends on it as before.
    #[test]
    fn a_hand_over_naming_a_program_reads_as_a_hand_over() {
        let named = Request::HandOver {
            program: Some(PathBuf::from("/x/sluice")),
            ends: false,
        };
        let line = serde_json::to_string(&named).unwrap();
        assert_eq!(line, r#"{"ask":"hand-over","program":"/x/sluice"}"#);
        assert_eq!(serde_json::from_str::<Request>(&line).unwrap(), named);
        assert_eq!(
            serde_json::from_str::<Request>(r#"{"ask":"hand-over"}"#).unwrap(),
            Request::HandOver {
                program: None,
                ends: false
            }
        );
        assert_eq!(
            serde_json::to_string(&Request::HandOver {
                program: None,
                ends: false
            })
            .unwrap(),
            r#"{"ask":"hand-over"}"#
        );
        assert_eq!(
            serde_json::from_str::<Older>(&line).unwrap(),
            Older::HandOver
        );
        // A daemon's ask to end reads as one to an older host process,
        // which ends on it.
        let ending = Request::HandOver {
            program: Some(PathBuf::from("/x/sluice")),
            ends: true,
        };
        let line = serde_json::to_string(&ending).unwrap();
        assert_eq!(
            line,
            r#"{"ask":"hand-over","program":"/x/sluice","ends":true}"#
        );
        assert_eq!(serde_json::from_str::<Request>(&line).unwrap(), ending);
        assert_eq!(
            serde_json::from_str::<Older>(&line).unwrap(),
            Older::HandOver
        );
    }

    /// Each read names its folder and its command's arguments, and reads
    /// back as it was sent; a read's output reads back.
    #[test]
    fn the_reads_read_back() {
        let reads = [
            Request::Status {
                folder: "/w/feat".into(),
                caller: BTreeMap::new(),
                target: Some("main".into()),
                all: false,
                json: true,
                branch: None,
            },
            Request::Overview {
                folder: "/w/feat".into(),
                caller: BTreeMap::new(),
                json: false,
            },
            Request::Home {
                folder: "/w/feat".into(),
                caller: BTreeMap::new(),
                worktree: "/w/feat".into(),
                json: true,
            },
            Request::Forecast {
                folder: "/w/feat".into(),
                caller: BTreeMap::new(),
                branch: "main".into(),
                worktree: "/w/feat".into(),
                head: None,
                after: vec![4],
                json: true,
            },
            Request::Inbox {
                folder: "/w/feat".into(),
                caller: BTreeMap::new(),
                worktree: "/w/feat".into(),
                json: false,
                confirm: true,
                new: false,
            },
            Request::Outcomes {
                folder: "/w/feat".into(),
                caller: BTreeMap::new(),
                drive: Some("d1".into()),
                after: Some("4".into()),
                json: true,
            },
        ];
        for read in reads {
            let mut line = Vec::new();
            send(&mut line, &read).unwrap();
            assert_eq!(receive::<Request>(&mut line.as_slice()).unwrap(), read);
        }
        let line = br#"{"ask":"status","folder":"/w/feat","target":"main","json":true}"#;
        assert_eq!(
            serde_json::from_slice::<Request>(line).unwrap(),
            Request::Status {
                folder: "/w/feat".into(),
                caller: BTreeMap::new(),
                target: Some("main".into()),
                all: false,
                json: true,
                branch: None,
            }
        );
        let output = Answer::Output(Output {
            stdout: "{}\n".into(),
            stderr: vec!["sluice: warning: late".into()],
            code: 0,
            pass: None,
        });
        let line = serde_json::to_string(&output).unwrap();
        assert_eq!(
            line,
            r#"{"output":{"stdout":"{}\n","stderr":["sluice: warning: late"],"code":0}}"#
        );
        assert_eq!(serde_json::from_str::<Answer>(&line).unwrap(), output);
    }

    /// The hook's request names the transaction, the folder, `GIT_DIR` and
    /// git's command line, and reads back as it was sent.
    #[test]
    fn a_reference_transaction_reads_back() {
        let asked = Request::ReferenceTransaction {
            folder: "/w/feat".into(),
            git_dir: Some(".git".into()),
            by: "git update-ref refs/heads/main b a".into(),
            lines: "a b refs/heads/main\n".into(),
        };
        let mut line = Vec::new();
        send(&mut line, &asked).unwrap();
        assert_eq!(
            String::from_utf8_lossy(&line).trim_end(),
            r#"{"ask":"reference-transaction","folder":"/w/feat","git_dir":".git","by":"git update-ref refs/heads/main b a","lines":"a b refs/heads/main\n"}"#
        );
        assert_eq!(receive::<Request>(&mut line.as_slice()).unwrap(), asked);
        let bare =
            br#"{"ask":"reference-transaction","folder":"/r.git","by":"git fetch","lines":""}"#;
        assert_eq!(
            serde_json::from_slice::<Request>(bare).unwrap(),
            Request::ReferenceTransaction {
                folder: "/r.git".into(),
                git_dir: None,
                by: "git fetch".into(),
                lines: String::new(),
            }
        );
    }

    /// Each change names its folder, its command's arguments and its
    /// caller, and reads back as it was sent; a step and a pass name a
    /// folder; a submit's answer and a pull request's step read back.
    #[test]
    fn the_changes_read_back() {
        let caller = BTreeMap::from([
            ("SLUICE_AGENT".to_string(), "feat".to_string()),
            (
                "TRACEPARENT".to_string(),
                "00-0af7651916cd43dd8448eb211c80319c-b7ad6b7169203331-01".to_string(),
            ),
        ]);
        let changes = [
            Request::SubmitCommit {
                folder: "/w/feat".into(),
                caller: caller.clone(),
                submit: SubmitAsk {
                    branch: "main".into(),
                    after: vec![3],
                    priority: 2,
                    no_wait: true,
                    subject: vec!["a line".into()],
                    drive: Some("7c9e6679-7425-40de-944b-e07fc1f90ae7".into()),
                    match_head_commit: vec!["4f1c9ae".into(), "8d2e07b".into()],
                    worktree: vec![".".into(), "../b".into()],
                    json: true,
                    ..Default::default()
                },
            },
            Request::Amend {
                folder: "/w/feat".into(),
                caller: caller.clone(),
                id: 4,
                after: Some(vec![2]),
                priority: Some(5),
                by: "planner".into(),
                json: true,
                branch: Some("main".into()),
            },
            Request::Withdraw {
                folder: "/w/feat".into(),
                caller: caller.clone(),
                id: 4,
                by: "operator".into(),
                json: true,
                branch: None,
            },
            Request::Confirm {
                folder: "/w/feat".into(),
                caller: caller.clone(),
                keys: vec!["4:landed".into()],
                who: Some("operator".into()),
                worktree: "/w/feat".into(),
                json: false,
            },
            Request::Release {
                folder: "/w/feat".into(),
                caller: caller.clone(),
                name: "sluice/try/main/48".into(),
                accept_failure: true,
                json: true,
            },
            Request::Branch {
                folder: "/w/feat".into(),
                caller: caller.clone(),
                branch: crate::BranchCommand::Create {
                    branch: "feature/x".into(),
                    from: "main".into(),
                    json: true,
                },
            },
            Request::Protect {
                folder: "/w/feat".into(),
                caller: caller.clone(),
                remove: false,
                json: true,
            },
            Request::Previews {
                folder: "/w/feat".into(),
                caller: BTreeMap::new(),
                json: true,
            },
            Request::Step {
                folder: "/w/feat".into(),
                branch: "main".into(),
            },
            Request::Pass {
                folder: "/w/feat".into(),
                at: None,
            },
        ];
        for change in changes {
            let mut line = Vec::new();
            send(&mut line, &change).unwrap();
            assert_eq!(receive::<Request>(&mut line.as_slice()).unwrap(), change);
        }
        let line = br#"{"ask":"withdraw","folder":"/w/app/feat","caller":{"SLUICE_AGENT":"feat"},"id":4,"by":"operator","json":true}"#;
        assert_eq!(
            serde_json::from_slice::<Request>(line).unwrap(),
            Request::Withdraw {
                folder: "/w/app/feat".into(),
                caller: BTreeMap::from([("SLUICE_AGENT".to_string(), "feat".to_string())]),
                id: 4,
                by: "operator".into(),
                json: true,
                branch: None,
            }
        );
        // A step that names a repository and no folder is no request of
        // this release.
        assert!(serde_json::from_str::<Request>(
            r#"{"ask":"step","repository":"/w/app.git","branch":"main"}"#
        )
        .is_err());
        let submitted = Answer::Submitted(Submitted {
            output: Output {
                stdout: "submission 4 to main · nothing queued ahead\n".into(),
                stderr: vec![],
                code: 0,
                pass: None,
            },
            wait: Some(WaitAsk {
                target: "4".into(),
                own: Some(Followed {
                    id: 4,
                    branch: "main".into(),
                }),
                ..Default::default()
            }),
            queued: true,
        });
        let line = serde_json::to_string(&submitted).unwrap();
        assert_eq!(serde_json::from_str::<Answer>(&line).unwrap(), submitted);
        let step = WaitStep::Pull {
            pull: Box::new(PullWait {
                branch: "main".into(),
                number: 7,
                delivered_to: Some("/w/feat".into()),
                takes_own: true,
                last: Some(("waiting: review".into(), vec!["needs 1 review".into()])),
                ..Default::default()
            }),
            said: "waiting: review\n".into(),
            stderr: vec![],
        };
        let line = serde_json::to_string(&step).unwrap();
        assert_eq!(serde_json::from_str::<WaitStep>(&line).unwrap(), step);
        // An act's pull requests, one decided with its names, read back
        // inside a wait's request, whose fields serde reads flattened.
        let sub: sluice_core::records::Submission = serde_json::from_value(serde_json::json!({
            "schema": "sluice/submission@1",
            "id": 1, "branch": "main", "head": "5741393bd46752f9f125b25587c709243b0a0c10",
            "from": {"agent": "unit/w1", "worktree": "pull/1"},
            "submitted": "2026-11-23T17:49:36Z", "after": [], "priority": 0,
            "attempt": 1, "state": "landed",
        }))
        .unwrap();
        let wait = Request::Wait {
            folder: "/w/feat".into(),
            caller: BTreeMap::new(),
            wait: WaitAsk {
                target: "main".into(),
                pulls: Some(Box::new(PullGroupWait {
                    branch: "main".into(),
                    told: None,
                    items: vec![PullItem {
                        number: 1,
                        worktree: "/w/a".into(),
                        copy: None,
                        head: Some(sluice_seams::Rev::new("9a1b")),
                        id: Some(1),
                        ahead: vec![],
                        decided: Some(crate::Followed::Done(
                            sub,
                            std::collections::BTreeMap::from([(1, "#1".to_string())]),
                        )),
                        last: None,
                        there: None,
                        said_there: None,
                    }],
                })),
                ..Default::default()
            },
        };
        let line = serde_json::to_string(&wait).unwrap();
        assert_eq!(serde_json::from_str::<Request>(&line).unwrap(), wait);
    }

    /// `subscribe` with its folders, its `add` and `remove` lines, and its
    /// `document` and `pass` lines read back.
    #[test]
    fn a_subscription_reads_back() {
        let subscribe = Request::Subscribe {
            folders: vec![Added {
                folder: "/w/feat".into(),
                kind: FollowKind::Wait,
            }],
            alive: false,
        };
        let line = serde_json::to_string(&subscribe).unwrap();
        assert_eq!(
            line,
            r#"{"ask":"subscribe","folders":[{"folder":"/w/feat","as":"wait"}]}"#
        );
        assert_eq!(serde_json::from_str::<Request>(&line).unwrap(), subscribe);
        assert_eq!(
            serde_json::from_str::<Request>(r#"{"ask":"subscribe"}"#).unwrap(),
            Request::Subscribe {
                folders: vec![],
                alive: false
            }
        );
        assert_eq!(
            serde_json::from_str::<Request>(r#"{"ask":"subscribe","alive":true}"#).unwrap(),
            Request::Subscribe {
                folders: vec![],
                alive: true
            }
        );
        let add: SubscriptionAsk = serde_json::from_str(r#"{"add":"/w/feat"}"#).unwrap();
        assert_eq!(
            add,
            SubscriptionAsk::Add {
                add: "/w/feat".into(),
                kind: None
            }
        );
        let add: SubscriptionAsk = serde_json::from_str(r#"{"add":"/w/main","as":"run"}"#).unwrap();
        assert_eq!(
            add,
            SubscriptionAsk::Add {
                add: "/w/main".into(),
                kind: Some(FollowKind::Run)
            }
        );
        let remove: SubscriptionAsk = serde_json::from_str(r#"{"remove":"/w/feat"}"#).unwrap();
        assert_eq!(
            remove,
            SubscriptionAsk::Remove {
                remove: "/w/feat".into()
            }
        );
        let document: SubscriptionLine = serde_json::from_str(
            r#"{"document":{"folder":"/w/feat","overview":{"schema":"sluice/overview@1"}}}"#,
        )
        .unwrap();
        assert_eq!(
            document,
            SubscriptionLine::Document(super::super::subscription::Document {
                folder: "/w/feat".into(),
                overview: serde_json::json!({"schema": "sluice/overview@1"}),
            })
        );
        let pass = SubscriptionLine::Pass(super::super::subscription::Pass {
            folder: "/w/main".into(),
            report: Report {
                lines: vec!["main: #4 landed as 9c1e2f0".into()],
                ..Report::default()
            },
        });
        let line = serde_json::to_string(&pass).unwrap();
        assert_eq!(
            serde_json::from_str::<SubscriptionLine>(&line).unwrap(),
            pass
        );
    }

    /// A command's hello of a release before the hello named a revision
    /// and a build reads, with neither, as that release; and a process
    /// named before them reads with neither. A hello of no version names
    /// the command by its revision.
    #[test]
    fn a_hello_of_an_earlier_release_still_reads() {
        let hello: Hello = serde_json::from_str(r#"{"hello":"0.126.0"}"#).unwrap();
        assert_eq!(
            hello,
            Hello {
                hello: "0.126.0".into(),
                revision: String::new(),
                build: String::new(),
            }
        );
        assert_eq!(hello.version(), Version::parse("0.126.0"));
        assert_eq!(hello.naming(), "sluice 0.126.0");
        let named: Named =
            serde_json::from_str(r#"{"version":"0.126.0","pid":7,"since":"2026-11-07T00:00:00Z"}"#)
                .unwrap();
        assert_eq!((named.revision.as_str(), named.build.as_str()), ("", ""));
        assert_eq!(named.release(), Version::parse("0.126.0"));

        let none = Hello::of(None);
        assert_eq!(none.hello, "");
        assert_eq!(none.revision, crate::REVISION);
        assert_eq!(none.build, crate::BUILD);
        assert_eq!(none.version(), None);
        assert_eq!(
            none.naming(),
            format!("a sluice of no version (revision {})", crate::REVISION)
        );
        let sent = serde_json::to_value(&none).unwrap();
        assert_eq!(
            sent,
            serde_json::json!({
                "hello": "",
                "revision": crate::REVISION,
                "build": crate::BUILD,
            })
        );
    }

    /// A process's `hello` from before a daemon says nothing of one, and
    /// reads as no daemon.
    #[test]
    fn a_hello_that_names_no_daemon_is_no_daemon() {
        let named: Named =
            serde_json::from_str(r#"{"version":"0.71.0","pid":7,"since":"2026-11-07T00:00:00Z"}"#)
                .unwrap();
        assert!(!named.daemon);
    }

    /// A hold's ask carries its run's declared part, and the part the room
    /// answers holds its cost; an ask that carries none, as an older
    /// command's, holds the even share: four cores on twelve with
    /// `max = 3`.
    #[test]
    fn an_ask_with_no_cost_holds_the_even_share() {
        use super::super::room::{Room, Shared};
        use sluice_seams::{Cost, DeclaredCost, RunKind};
        let older: PartAsk =
            serde_json::from_str(r#"{"kind":"session","place":"/w/feat","branch":"main"}"#)
                .unwrap();
        assert_eq!(older.cost, DeclaredCost::EVEN_SHARE);
        let release = PartAsk {
            cost: DeclaredCost {
                cores: 8,
                memory: 12 << 30,
                undeclared: false,
            },
            ..older.clone()
        };
        let line = serde_json::to_string(&release).unwrap();
        assert_eq!(serde_json::from_str::<PartAsk>(&line).unwrap(), release);
        let room = Shared::new(Room::new(
            Cost {
                cores: 12,
                memory: 48 << 30,
            },
            3,
            0,
        ));
        let held = |ask: &PartAsk| {
            room.hold(ask.kind, "/host/repo.git".as_ref(), &ask.branch, &ask.cost)
                .unwrap()
                .expect("room")
                .take::<super::super::room::Holding>()
                .expect("the room's holding")
        };
        assert_eq!(older.kind, RunKind::Session);
        let even = held(&older);
        assert_eq!(
            even.cost(),
            Cost {
                cores: 4,
                memory: 0
            }
        );
        let build = held(&release);
        assert_eq!(
            build.cost(),
            Cost {
                cores: 8,
                memory: 12 << 30
            }
        );
        drop((even, build));
    }

    /// `exec`, `preview`, `equip` and a worktree's `release` each name the
    /// folder, the command's arguments, the caller and the caller's run
    /// variables, and read back as they were sent; the streamed `stdout`
    /// and `stderr` answers read back.
    #[test]
    fn a_sessions_commands_and_their_streamed_answers_read_back() {
        let caller = BTreeMap::from([("SLUICE_AGENT".to_string(), "a".to_string())]);
        let run_env = BTreeMap::from([("PATH".to_string(), "/b:/usr/bin".to_string())]);
        let asks = [
            Request::Exec {
                folder: "/w/feat".into(),
                caller: caller.clone(),
                run_env: run_env.clone(),
                otel: Default::default(),
                branch: "main".into(),
                command: vec!["sh".into(), "-c".into(), "echo one".into()],
                worktree: "/w/feat".into(),
                json: false,
                release: true,
            },
            Request::Preview {
                folder: "/w/feat".into(),
                caller: caller.clone(),
                run_env: run_env.clone(),
                otel: Default::default(),
                branch: "main".into(),
                revision: "2eb676c".into(),
                drive: Some("d1".into()),
                wait: true,
                json: true,
            },
            Request::Equip {
                folder: "/w/feat/src".into(),
                caller: caller.clone(),
                run_env: run_env.clone(),
                otel: Default::default(),
                branch: "main".into(),
                at: Some("2eb676c".into()),
                json: false,
            },
            Request::ReleaseWorktree {
                folder: "/w/feat".into(),
                caller,
                run_env,
                otel: crate::telemetry::Choices {
                    otel: Some(true),
                    ..Default::default()
                },
                worktree: "/w/feat".into(),
                accept_failure: true,
                json: true,
            },
        ];
        for ask in asks {
            let mut line = Vec::new();
            send(&mut line, &ask).unwrap();
            assert_eq!(receive::<Request>(&mut line.as_slice()).unwrap(), ask);
        }
        let line = br#"{"ask":"exec","folder":"/w/feat","branch":"main","worktree":"/w/feat"}"#;
        assert_eq!(
            serde_json::from_slice::<Request>(line).unwrap(),
            Request::Exec {
                folder: "/w/feat".into(),
                caller: BTreeMap::new(),
                run_env: BTreeMap::new(),
                otel: Default::default(),
                branch: "main".into(),
                command: vec![],
                worktree: "/w/feat".into(),
                json: false,
                release: false,
            }
        );
        for (answer, line) in [
            (
                Answer::Stdout("running cli:test ...\n".into()),
                r#"{"stdout":"running cli:test ...\n"}"#,
            ),
            (
                Answer::Stderr("waiting: the host is full".into()),
                r#"{"stderr":"waiting: the host is full"}"#,
            ),
        ] {
            assert_eq!(serde_json::to_string(&answer).unwrap(), line);
            assert_eq!(serde_json::from_str::<Answer>(line).unwrap(), answer);
        }
    }

    /// A claim reads as its line, `claim` with the worktree, the branch and
    /// the socket in that order, and writes back as the same line.
    #[test]
    fn a_claim_reads_as_its_line() {
        let line = r#"{"ask":"claim","worktree":"/w/change--x","branch":"change/x","socket":"/tmp/flume-501/host-0a1b2c3d4e.sock"}"#;
        let claim = Request::Claim {
            worktree: "/w/change--x".into(),
            branch: "change/x".into(),
            socket: "/tmp/flume-501/host-0a1b2c3d4e.sock".into(),
        };
        assert_eq!(serde_json::from_str::<Request>(line).unwrap(), claim);
        assert_eq!(serde_json::to_string(&claim).unwrap(), line);
    }

    /// A release of a claim reads as its line, `release-claim` with the
    /// worktree and the socket, and writes back as the same line.
    #[test]
    fn a_release_of_a_claim_reads_as_its_line() {
        let line = r#"{"ask":"release-claim","worktree":"/w/change--x","socket":"/tmp/flume-501/host-0a1b2c3d4e.sock"}"#;
        let release = Request::ReleaseClaim {
            worktree: "/w/change--x".into(),
            socket: "/tmp/flume-501/host-0a1b2c3d4e.sock".into(),
        };
        assert_eq!(serde_json::from_str::<Request>(line).unwrap(), release);
        assert_eq!(serde_json::to_string(&release).unwrap(), line);
    }

    /// What the log says of a request holds no variable of its caller's
    /// environment and no argument of its command.
    #[test]
    fn a_request_is_said_with_no_variable_and_no_argument() {
        for (line, said) in [
            (
                r#"{"ask":"forge-check","folder":"/r","caller":{"GH_TOKEN":"hidden"}}"#,
                r#"{"ask":"forge-check","folder":"/r"}"#,
            ),
            (
                r#"{"ask":"overview","folder":"/r","caller":{"SESSION":"hidden"},"json":true}"#,
                r#"{"ask":"overview","folder":"/r","json":true}"#,
            ),
            (
                r#"{"ask":"exec","folder":"/r","run_env":{"A":"hidden"},"otel":{"service":"hidden"},"branch":"main","command":["make","KEY=hidden"],"worktree":"/r"}"#,
                r#"{"ask":"exec","branch":"main","command":"make","folder":"/r","worktree":"/r"}"#,
            ),
            (
                r#"{"ask":"exec","folder":"/r","branch":"main","command":["KEY=hidden make"],"worktree":"/r"}"#,
                r#"{"ask":"exec","branch":"main","command":"not shown","folder":"/r","worktree":"/r"}"#,
            ),
        ] {
            let request: Request = serde_json::from_str(line).unwrap();
            let read = |text: &str| serde_json::from_str::<serde_json::Value>(text).unwrap();
            assert_eq!(read(&request.said()), read(said));
        }
    }

    /// A drain and an undrain read as their lines, and write back as the
    /// same lines; so does the answer to a check that never started.
    #[test]
    fn a_drain_reads_as_its_line() {
        for (line, request) in [
            (
                r#"{"ask":"drain","close":true,"wait":true}"#,
                Request::Drain {
                    close: true,
                    wait: true,
                    json: false,
                },
            ),
            (
                r#"{"ask":"undrain","json":true}"#,
                Request::Undrain { json: true },
            ),
        ] {
            assert_eq!(serde_json::from_str::<Request>(line).unwrap(), request);
            assert_eq!(serde_json::to_string(&request).unwrap(), line);
        }
        let answer = serde_json::to_string(&Answer::NotStarted).unwrap();
        assert_eq!(answer, r#""not-started""#);
        assert_eq!(
            serde_json::from_str::<Answer>(&answer).unwrap(),
            Answer::NotStarted
        );
    }

    /// `hold` is no request of this release.
    #[test]
    fn a_hold_is_no_request() {
        let older = br#"{"ask":"hold","kind":"session","repository":"/host/repo.git","place":"unit/a","branch":"main"}"#;
        assert!(serde_json::from_slice::<Request>(older).is_err());
    }
}
