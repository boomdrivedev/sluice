//! What the pull request driver asks of GitHub, behind one interface:
//! sluice's GitHub App asks GitHub's API, and a fake that keeps the
//! repository in a file answers its tests. The pull requests, reviews and
//! checks GitHub holds, as sluice reads them, and the repository they are
//! in, are this crate's, so that the fake, a crate of its own that only
//! tests take, is one fake for sluice's unit tests and for its end-to-end
//! set (`the-fake-github-is-a-crate-that-only-tests-take`).

use anyhow::Result;
use chrono::{DateTime, Utc};
use serde::{Deserialize, Serialize};

/// A repository on github.com.
#[derive(Clone, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub struct Repo {
    pub owner: String,
    pub name: String,
}

impl Repo {
    /// The repository a remote's URL names on github.com, in its HTTPS,
    /// `ssh://` or `git@github.com:` form; `None` for any other host.
    pub fn from_url(url: &str) -> Option<Repo> {
        let path = [
            "https://github.com/",
            "ssh://git@github.com/",
            "git@github.com:",
        ]
        .iter()
        .find_map(|p| url.strip_prefix(p))?;
        let path = path.trim_end_matches('/');
        let path = path.strip_suffix(".git").unwrap_or(path);
        let (owner, name) = path.split_once('/')?;
        if owner.is_empty() || name.is_empty() || name.contains('/') {
            return None;
        }
        Some(Repo {
            owner: owner.into(),
            name: name.into(),
        })
    }

    pub fn https(&self) -> String {
        format!("https://github.com/{}/{}.git", self.owner, self.name)
    }
}

impl std::fmt::Display for Repo {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        write!(f, "{}/{}", self.owner, self.name)
    }
}

/// The name of the check run sluice posts on a pull request's head.
pub const SLUICE_CHECK: &str = sluice_core::policy::OWN_CHECK;

/// An open or closed pull request.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct Pull {
    pub number: u64,
    /// Its id in GitHub's GraphQL API, which alone marks it a draft or
    /// ready for review.
    #[serde(default)]
    pub node_id: String,
    pub title: String,
    pub body: String,
    /// Who opened it.
    pub author: String,
    pub draft: bool,
    pub open: bool,
    /// The revision of its head.
    pub head: String,
    /// The branch its head is on.
    pub head_ref: String,
    /// The repository its head is in, `owner/name`; another than the
    /// pull request's for a fork, and empty when that fork is gone.
    pub head_repo: String,
    /// The branch it is into.
    pub base: String,
    /// When GitHub last changed it: a push, a review, a comment, a draft
    /// or ready mark, an edit; never another system's check.
    #[serde(default)]
    pub updated_at: Option<DateTime<Utc>>,
    /// Merged, which a closed pull request sluice landed is.
    #[serde(default)]
    pub merged: bool,
}

impl Pull {
    /// From a branch of `repo` itself, not a fork.
    pub fn from_repo(&self, repo: &Repo) -> bool {
        self.head_repo == repo.to_string()
    }
}

/// One review, as GitHub keeps it.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct Review {
    pub user: String,
    /// `APPROVED`, `CHANGES_REQUESTED`, `COMMENTED` or `DISMISSED`.
    pub state: String,
    /// The revision it was given on.
    pub commit: String,
    /// Whether its reviewer may push to the repository, as the forge says;
    /// `false` too where it was not asked, as of one who approved nothing.
    pub may_push: bool,
    /// When it was submitted, by the forge's clock; `None` where the forge
    /// does not say.
    #[serde(default)]
    pub submitted_at: Option<DateTime<Utc>>,
}

/// How many reviewers approve `head`: each reviewer's last review that
/// decides anything, approving and given on `head` itself, by one who may
/// push to the repository. A review on an earlier head does not count
/// toward the policy's `reviews`, nor does one by anybody else.
pub fn approvals(reviews: &[Review], head: &str) -> u32 {
    approving(reviews, head).len() as u32
}

/// The reviews that [`approvals`] counts for `head`, each reviewer's one.
pub fn approving<'a>(reviews: &'a [Review], head: &str) -> Vec<&'a Review> {
    let mut last: Vec<(&str, &Review)> = Vec::new();
    for r in reviews.iter().filter(|r| r.state != "COMMENTED") {
        match last.iter_mut().find(|(u, _)| *u == r.user) {
            Some(slot) => slot.1 = r,
            None => last.push((&r.user, r)),
        }
    }
    last.into_iter()
        .map(|(_, r)| r)
        .filter(|r| r.state == "APPROVED" && r.commit == head && r.may_push)
        .collect()
}

/// What an act of a pull request's timeline did to it.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Did {
    /// Marked it ready for review.
    Ready,
    /// Turned it into a draft.
    Draft,
    Closed,
    Reopened,
}

/// Who made an act of a pull request's timeline.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum By {
    /// sluice's own app.
    App,
    /// Anybody else, by their login.
    Login(String),
    /// Somebody the forge does not name.
    Unnamed,
}

/// One act of a pull request's timeline, by the forge's clock.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct TimelineAct {
    pub did: Did,
    pub at: DateTime<Utc>,
    pub by: By,
}

/// What a pull request's timeline says of who took it out of review and
/// brought it back, and of its base.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Timeline {
    /// Its ready marks, draft marks, closings and reopenings, oldest first.
    pub acts: Vec<TimelineAct>,
    /// Whether these are all it had: `false` where earlier ones were left
    /// out.
    pub whole: bool,
    /// When the branch it is into last changed, by anybody.
    pub based: Option<DateTime<Utc>>,
}

impl Default for Timeline {
    /// The timeline of a request nothing was done to.
    fn default() -> Timeline {
        Timeline {
            acts: Vec::new(),
            whole: true,
            based: None,
        }
    }
}

impl Timeline {
    /// When it was marked ready for review, by anybody, oldest first.
    pub fn readied(&self) -> Vec<DateTime<Utc>> {
        let ready = self.acts.iter().filter(|a| a.did == Did::Ready);
        ready.map(|a| a.at).collect()
    }

    /// When sluice's app marked it ready for review, oldest first: only a
    /// submit does.
    pub fn readied_by_app(&self) -> Vec<DateTime<Utc>> {
        let ready = |a: &&TimelineAct| a.did == Did::Ready && a.by == By::App;
        self.acts.iter().filter(ready).map(|a| a.at).collect()
    }

    /// Whether it holds every act made since `at`.
    pub fn reaches(&self, at: DateTime<Utc>) -> bool {
        self.whole || self.acts.first().is_some_and(|a| a.at < at)
    }
}

/// Where a check another system posts stands.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum Standing {
    Pending,
    Passed,
    Failed,
    /// Ended with no result, as skipped or neutral: it counts as passed,
    /// but for nothing on a commit that a pull request held as a draft
    /// (`a-check-that-skipped-a-draft-counts-for-nothing`).
    Skipped,
}

/// A check run or a commit status on a revision, by its name.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct Check {
    pub name: String,
    pub standing: Standing,
}

/// The state of sluice's check run, as it posts it.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Status {
    /// Waiting, or in the queue.
    Queued,
    /// Under test.
    InProgress,
    /// Failed or conflict.
    Failure,
    /// Landed.
    Success,
    /// Neither passed nor failed: a check no result was asked of.
    Neutral,
}

/// sluice's check run on a head: its state, its title and its summary.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct Posting {
    pub status: Status,
    pub title: String,
    pub summary: String,
    /// The check's text, the submission's report; `None` posts none.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub text: Option<String>,
}

/// sluice's check run as found on a head.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct Posted {
    pub id: u64,
    /// Its name: `sluice`, or `sluice / <check> (<system>)` for one
    /// required check that ended without a pass on one system.
    #[serde(default = "sluice_check")]
    pub name: String,
    pub posting: Posting,
}

fn sluice_check() -> String {
    SLUICE_CHECK.into()
}

/// A comment on a pull request.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct Comment {
    pub id: u64,
    pub body: String,
    /// Where a person opens it.
    pub url: String,
}

/// A branch's open pull requests as their list gave them, and whether the
/// list changed since the host last read it: `false` only when GitHub
/// answered that what the host keeps of it stands.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Listed {
    pub pulls: Vec<Pull>,
    pub changed: bool,
}

/// An open pull request as one query reads every one of a branch's: what
/// its lists hold, and its timeline.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Request {
    pub pull: Pull,
    pub lists: Lists,
    /// Its timeline, the last acts of it.
    pub timeline: Timeline,
}

/// What was read of a pull request's lists: all they hold, or nothing. A
/// part of a list is never given, since a check or a review past it would
/// read as missing.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Lists {
    /// Each list to its end.
    Whole(Whole),
    /// A list goes on past what the query gives, on a draft or a fork's
    /// pull request, of which no list decides anything.
    Unread,
    /// Its head moved between two parts of a list.
    Moved,
    /// The forge refused a further part of a list, in these words.
    Refused(String),
}

/// All that a pull request's lists hold: its reviews that decide anything,
/// the checks other systems posted on its head and sluice's own check runs
/// there.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Whole {
    /// Each reviewer's latest review that decides anything, which
    /// [`approvals`] counts as it counts every review.
    pub reviews: Vec<Review>,
    /// Other systems' check runs and commit statuses on its head, the
    /// latest of each name.
    pub checks: Vec<Check>,
    /// sluice's own check runs on its head, each by its name.
    pub posted: Vec<Posted>,
}

/// The name of sluice's check of `task` on `system`.
pub fn check_name(task: &str, system: Option<&str>) -> String {
    match system {
        Some(s) => format!("{SLUICE_CHECK} / {task} ({s})"),
        None => format!("{SLUICE_CHECK} / {task}"),
    }
}

pub trait Forge {
    /// Who GitHub names as the author of a pull request sluice opens: a
    /// request whose author it is, sluice opened. Read with `repo`'s token
    /// where nothing else tells it.
    fn login(&self, repo: &Repo) -> Result<String>;

    /// Every open pull request of the repository, into any branch: one
    /// list for the repository, which every branch reads its own from
    /// (`one-forge-read-per-repository-per-interval@b3b6757cea2d`).
    fn open_pulls(&self, repo: &Repo) -> Result<Vec<Pull>>;

    /// The open pull requests into `base`, read from the repository's one
    /// list.
    fn pulls(&self, repo: &Repo, base: &str) -> Result<Vec<Pull>> {
        Ok(self
            .open_pulls(repo)?
            .into_iter()
            .filter(|p| p.base == base)
            .collect())
    }

    /// Every open pull request of the repository, and whether their list
    /// changed since the host last read it; a forge that cannot tell says
    /// it did.
    fn listed(&self, repo: &Repo) -> Result<Listed> {
        Ok(Listed {
            pulls: self.open_pulls(repo)?,
            changed: true,
        })
    }

    /// Every open pull request into `base` read whole, in one query where
    /// the forge answers one, and one more for each further part of a list
    /// that goes on past what the query gives.
    fn requests(&self, repo: &Repo, base: &str) -> Result<Vec<Request>>;

    /// Pull request `number`, open or closed; `None` when there is none.
    fn pull(&self, repo: &Repo, number: u64) -> Result<Option<Pull>>;

    /// Every review of pull request `number`, oldest first, each that
    /// approves saying whether its reviewer may push to the repository.
    fn reviews(&self, repo: &Repo, number: u64) -> Result<Vec<Review>>;

    /// The check runs and commit statuses other systems posted on `rev`,
    /// the latest of each name.
    fn checks(&self, repo: &Repo, rev: &str) -> Result<Vec<Check>>;

    /// The timeline of pull request `number`, to its first act.
    fn timeline(&self, repo: &Repo, number: u64) -> Result<Timeline>;

    /// When pull request `number` was marked ready for review, oldest
    /// first.
    fn readied(&self, repo: &Repo, number: u64) -> Result<Vec<DateTime<Utc>>> {
        Ok(self.timeline(repo, number)?.readied())
    }

    /// Whether `login` may push to the repository.
    fn login_may_push(&self, repo: &Repo, login: &str) -> Result<bool>;

    /// Whether anybody but sluice's app wrote or edited the description of
    /// pull request `number`.
    fn described_by_another(&self, repo: &Repo, number: u64) -> Result<bool>;

    /// The pull requests, open or closed, whose head is `rev`: those from
    /// the branch `head_ref`, and each other the forge names for `rev`.
    fn at_head(&self, repo: &Repo, head_ref: &str, rev: &str) -> Result<Vec<Pull>>;

    /// When `rev` was first pushed as the head of `branch`; `None` where
    /// the forge does not say.
    fn arrived(&self, repo: &Repo, branch: &str, rev: &str) -> Result<Option<DateTime<Utc>>>;

    /// sluice's own check run named `sluice` on `rev`, if it posted one.
    fn posted(&self, repo: &Repo, rev: &str) -> Result<Option<Posted>> {
        Ok(self
            .posted_all(repo, rev)?
            .into_iter()
            .find(|p| p.name == SLUICE_CHECK))
    }

    /// Every check run sluice's app posted on `rev`, the latest of each
    /// name.
    fn posted_all(&self, repo: &Repo, rev: &str) -> Result<Vec<Posted>>;

    /// Post sluice's check run on `rev`: update `existing`, or add one;
    /// its id.
    fn post(
        &self,
        repo: &Repo,
        rev: &str,
        existing: Option<u64>,
        posting: &Posting,
    ) -> Result<u64> {
        self.post_named(repo, rev, SLUICE_CHECK, existing, posting)
    }

    /// Post sluice's check run named `name` on `rev`: update `existing`,
    /// or add one; its id.
    fn post_named(
        &self,
        repo: &Repo,
        rev: &str,
        name: &str,
        existing: Option<u64>,
        posting: &Posting,
    ) -> Result<u64>;

    /// The bodies of the comments on pull request `number`.
    fn comments(&self, repo: &Repo, number: u64) -> Result<Vec<String>> {
        Ok(self
            .comment_list(repo, number)?
            .into_iter()
            .map(|c| c.body)
            .collect())
    }

    /// The comments on pull request `number`, oldest first.
    fn comment_list(&self, repo: &Repo, number: u64) -> Result<Vec<Comment>>;

    /// Comment `body` on pull request `number`; the comment's id.
    fn comment(&self, repo: &Repo, number: u64, body: &str) -> Result<u64>;

    /// Replace comment `id`'s body.
    fn edit_comment(&self, repo: &Repo, id: u64, body: &str) -> Result<()>;

    /// Open a pull request from the branch `head_ref` of `repo` into
    /// `base`, a draft or ready for review.
    fn open(
        &self,
        repo: &Repo,
        base: &str,
        head_ref: &str,
        title: &str,
        body: &str,
        draft: bool,
    ) -> Result<Pull>;

    /// Replace pull request `number`'s body, and its title when `title`
    /// is given, in one write.
    fn edit(&self, repo: &Repo, number: u64, title: Option<&str>, body: &str) -> Result<()>;

    /// Mark pull request `number` a draft, or ready for review, which
    /// GitHub's timeline records.
    fn set_draft(&self, repo: &Repo, number: u64, draft: bool) -> Result<()>;
}

#[cfg(test)]
mod tests {
    use super::*;

    fn review(user: &str, state: &str, commit: &str) -> Review {
        Review {
            user: user.into(),
            state: state.into(),
            commit: commit.into(),
            may_push: true,
            submitted_at: None,
        }
    }

    /// Each reviewer's last say counts toward the policy's `reviews`, on
    /// the head alone.
    #[test]
    fn approvals_count_on_the_head_alone() {
        let rs = [
            review("ann", "APPROVED", "old"),
            review("bob", "APPROVED", "head"),
            review("cat", "APPROVED", "head"),
            review("cat", "COMMENTED", "head"),
            review("dan", "APPROVED", "head"),
            review("dan", "CHANGES_REQUESTED", "head"),
        ];
        assert_eq!(approvals(&rs, "head"), 2);
        assert_eq!(approvals(&rs, "old"), 1);
        assert_eq!(approvals(&[], "head"), 0);
    }

    /// An approval counts only from a reviewer who may push.
    #[test]
    fn approvals_count_only_from_who_may_push() {
        let reader = Review {
            may_push: false,
            ..review("eve", "APPROVED", "head")
        };
        let rs = [reader, review("bob", "APPROVED", "head")];
        assert_eq!(approvals(&rs[..1], "head"), 0);
        assert_eq!(approvals(&rs, "head"), 1);
    }

    /// A timeline cut short holds every act since a time only where one
    /// before that time is among those it gives.
    #[test]
    fn a_timeline_says_how_far_back_it_goes() {
        let at = |s: &str| s.parse::<DateTime<Utc>>().unwrap();
        let cut = Timeline {
            acts: vec![TimelineAct {
                did: Did::Draft,
                at: at("2026-12-28T09:00:00Z"),
                by: By::Unnamed,
            }],
            whole: false,
            based: None,
        };
        assert!(cut.reaches(at("2026-12-28T09:00:01Z")));
        assert!(!cut.reaches(at("2026-12-28T09:00:00Z")));
        assert!(Timeline::default().reaches(at("2026-12-28T09:00:00Z")));
        assert!(cut.readied().is_empty());
    }

    #[test]
    fn a_remote_on_github_and_others() {
        let r = Repo {
            owner: "o".into(),
            name: "r".into(),
        };
        for url in [
            "https://github.com/o/r.git",
            "https://github.com/o/r",
            "git@github.com:o/r.git",
            "ssh://git@github.com/o/r.git",
        ] {
            assert_eq!(Repo::from_url(url), Some(r.clone()), "{url}");
        }
        assert_eq!(r.https(), "https://github.com/o/r.git");
        for url in [
            "https://gitlab.com/o/r.git",
            "/srv/git/r.git",
            "https://github.com/o",
            "https://github.com/o/r/x",
        ] {
            assert_eq!(Repo::from_url(url), None, "{url}");
        }
    }
}
