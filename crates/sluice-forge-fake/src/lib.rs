//! A [`Forge`] that keeps one repository's pull requests in a JSON file,
//! for tests: what GitHub would hold, and what a test does to it as a
//! person would, opening, reviewing, checking, drafting and closing.
//! Every call reads the file and every change writes it, so a fake API
//! answering from it and the test that changes it see one GitHub. A change
//! GitHub records as one of the pull request's, a push, a review, a
//! comment, an edit, a draft or ready mark, a close, moves its
//! `updated_at`, as GitHub's does; another system's check moves nothing.
//!
//! Only tests take this crate: sluice's unit tests, which give GitHub's
//! API to an app in their own process, and its end-to-end set, which
//! serves the API over HTTP to the binary.

pub mod api;

use std::collections::{BTreeMap, BTreeSet};
use std::path::{Path, PathBuf};
use std::sync::Mutex;

use anyhow::{anyhow, bail, Context, Result};
use chrono::{DateTime, TimeDelta, Utc};
use serde::{Deserialize, Serialize};
use sluice_forge::{
    By, Check, Comment, Did, Forge, Lists, Posted, Posting, Pull, Repo, Request, Review, Standing,
    Status, Timeline, TimelineAct, Whole,
};

/// Each reviewer's latest review that decides anything, in the order
/// given: what GitHub's `latestOpinionatedReviews` holds of `reviews`,
/// oldest first.
pub fn latest_opinionated(reviews: &[Review]) -> Vec<Review> {
    let mut out: Vec<Review> = Vec::new();
    for r in reviews.iter().filter(|r| r.state != "COMMENTED") {
        out.retain(|o| o.user != r.user);
        out.push(r.clone());
    }
    out
}

/// The newest run of each name among `runs`, oldest first: what a system
/// that ran a check again stands at.
fn latest_runs(runs: &[Check]) -> Vec<Check> {
    let mut out: Vec<Check> = Vec::new();
    for r in runs {
        match out.iter_mut().find(|o| o.name == r.name) {
            Some(o) => *o = r.clone(),
            None => out.push(r.clone()),
        }
    }
    out
}

/// How many acts of a pull request's timeline the query gives, its last.
const ACTS: usize = 30;

/// The author this fake gives every pull request sluice opens.
pub const LOGIN: &str = "sluice";

/// Who a test's act on a pull request is by where it names nobody: a person
/// who may push, unless the test says they may only read.
pub const PERSON: &str = "person";

/// How a bot's login ends, as GitHub's REST API gives it.
const BOT_SUFFIX: &str = "[bot]";

#[derive(Clone, Debug, Default, Serialize, Deserialize)]
pub struct Held {
    pub next: u64,
    pub pulls: Vec<Pull>,
    pub reviews: BTreeMap<u64, Vec<Review>>,
    /// Who may not push to the repository; anyone else may.
    #[serde(default)]
    pub readers: BTreeSet<String>,
    /// Other systems' check runs, by revision, oldest first: several of
    /// one name where a system ran it again.
    pub checks: BTreeMap<String, Vec<Check>>,
    /// Other systems' commit statuses, by revision, one of each name.
    #[serde(default)]
    pub statuses: BTreeMap<String, Vec<Check>>,
    /// sluice's check runs, by revision.
    pub posted: BTreeMap<String, Vec<Posted>>,
    /// Every post of sluice's check runs, in order: the revision, the
    /// check's name and what.
    pub posts: Vec<(String, String, Posting)>,
    /// Each pull request's ready marks, draft marks and closings, oldest
    /// first.
    #[serde(default)]
    pub acts: BTreeMap<u64, Vec<Act>>,
    /// When a pull request's base last changed.
    #[serde(default)]
    pub based: BTreeMap<u64, DateTime<Utc>>,
    /// The pull requests whose description somebody but sluice edited.
    #[serde(default)]
    pub described: BTreeSet<u64>,
    /// Check runs another app posted, by revision, with their words.
    #[serde(default)]
    pub others: BTreeMap<String, Vec<Posted>>,
    /// Each push to a branch of the repository, by the branch, oldest
    /// first: the head it left and when.
    #[serde(default)]
    pub pushes: BTreeMap<String, Vec<(String, DateTime<Utc>)>>,
    pub comments: BTreeMap<u64, Vec<Comment>>,
    /// Every edit of a comment, in order: its id and new body.
    #[serde(default)]
    pub edits: Vec<(u64, String)>,
}

/// An act of a pull request's timeline as the file keeps it: `by` is a
/// login, [`LOGIN`] for sluice's app, or empty for somebody GitHub does not
/// name.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct Act {
    pub did: Did,
    pub at: DateTime<Utc>,
    pub by: String,
}

impl Held {
    /// Pull request `number`'s timeline.
    pub fn timeline(&self, number: u64) -> Timeline {
        let acts = self.acts.get(&number).map_or(&[][..], Vec::as_slice);
        Timeline {
            acts: acts
                .iter()
                .map(|a| TimelineAct {
                    did: a.did,
                    at: a.at,
                    by: match a.by.as_str() {
                        LOGIN => By::App,
                        "" => By::Unnamed,
                        login => By::Login(login.into()),
                    },
                })
                .collect(),
            whole: true,
            based: self.based.get(&number).copied(),
        }
    }

    /// `branch` pushed at `head` at the time `at`; nothing where it is
    /// there already.
    fn push(&mut self, branch: &str, head: &str, at: DateTime<Utc>) {
        let on = self.pushes.entry(branch.into()).or_default();
        if !head.is_empty() && on.last().is_none_or(|(h, _)| h != head) {
            on.push((head.into(), at));
        }
    }

    /// What other systems say of `rev`: the newest check run of each name,
    /// and the commit statuses.
    fn said_of(&self, rev: &str) -> Vec<Check> {
        let mut out = latest_runs(self.checks.get(rev).map_or(&[], Vec::as_slice));
        out.extend(self.statuses.get(rev).cloned().unwrap_or_default());
        let others = self.others.get(rev).into_iter().flatten();
        out.extend(others.map(|p| Check {
            name: p.name.clone(),
            standing: match p.posting.status {
                Status::Queued | Status::InProgress => Standing::Pending,
                Status::Failure => Standing::Failed,
                Status::Success => Standing::Passed,
                Status::Neutral => Standing::Skipped,
            },
        }));
        out
    }
}

pub struct FileForge {
    path: PathBuf,
    repo: String,
    lock: Mutex<()>,
    /// The time a change is stamped with, where a test's clock sets it,
    /// and how far each ready mark moves that clock on; the system's time
    /// otherwise.
    at: Mutex<Option<(DateTime<Utc>, TimeDelta)>>,
    /// What it answers an error for, as GitHub may.
    failing: Mutex<Failing>,
    /// How many times the app's login was asked.
    logins: std::sync::atomic::AtomicUsize,
    /// How many times each read was asked, by what it read.
    calls: Mutex<BTreeMap<String, usize>>,
    /// Each branch of the repository as last pushed, by name, where a
    /// test pushes through it.
    branches: Mutex<BTreeMap<String, String>>,
}

/// What a [`FileForge`] answers an error for.
#[derive(Default)]
struct Failing {
    /// The pull requests whose reviews it cannot read; the query of every
    /// pull request whole fails while one of them does.
    reviews: std::collections::BTreeSet<u64>,
    /// Those of whom it does not say whether they may push.
    rights: std::collections::BTreeSet<String>,
    /// The pull requests whose timeline it cannot read; the query of every
    /// pull request whole fails while one of them does.
    timelines: std::collections::BTreeSet<u64>,
    /// The list of open pull requests.
    pulls: bool,
    /// Each mark of a pull request as a draft or ready for review.
    drafts: bool,
    /// The query of a branch's pull requests whole.
    query: bool,
    /// Each post of a check run or a comment, and each edit of one.
    posts: bool,
    /// Each post of a check run whose name begins so.
    named: Option<String>,
    /// The pull requests whose head moves while the query reads them.
    moving: std::collections::BTreeSet<u64>,
    /// Those whose approvals the query counts and the reads of one request do
    /// not.
    query_alone: std::collections::BTreeSet<String>,
}

/// GitHub's words for a request its app may not make.
pub const NOT_ACCESSIBLE: &str = "Resource not accessible by integration";

impl FileForge {
    /// The fake GitHub of `repo` kept in `path`, empty when it does not
    /// exist yet.
    pub fn new(path: &Path, repo: &Repo) -> FileForge {
        FileForge {
            path: path.to_path_buf(),
            repo: repo.to_string(),
            lock: Mutex::new(()),
            at: Mutex::new(None),
            failing: Mutex::new(Failing::default()),
            logins: std::sync::atomic::AtomicUsize::new(0),
            calls: Mutex::new(BTreeMap::new()),
            branches: Mutex::new(BTreeMap::new()),
        }
    }

    /// The repository's `branch` pushed at `head`: each open pull request
    /// from it moves to that head, as GitHub moves it, and one opened from
    /// it later starts there.
    pub fn pushed(&self, branch: &str, head: &str) -> Result<()> {
        self.branches
            .lock()
            .unwrap()
            .insert(branch.into(), head.into());
        self.change(|h| {
            h.push(branch, head, self.now());
            Ok(())
        })?;
        let repo = self.repo.clone();
        let moving: Vec<u64> = self
            .held()?
            .pulls
            .iter()
            .filter(|p| p.open && p.head_ref == branch && p.head_repo == repo && p.head != head)
            .map(|p| p.number)
            .collect();
        for n in moving {
            self.push(n, head)?;
        }
        Ok(())
    }

    /// How many times the read `what` was asked: `list`, the open pull
    /// requests; `query/<base>`, a branch's pull requests whole;
    /// `pull/<n>`, `reviews/<n>`, `timeline/<n>`, `described/<n>` and
    /// `comments/<n>`, of a pull request; `right/<login>`, whether they may
    /// push; `checks/<rev>` and `posted/<rev>`, other systems' and
    /// sluice's checks on a revision; `at/<rev>`, the pull requests at a
    /// revision; `arrived/<branch>`, a branch's pushes; `draft/<n>` and `ready/<n>`, a pull
    /// request marked a draft or ready for review through the forge.
    pub fn calls(&self, what: &str) -> usize {
        self.calls.lock().unwrap().get(what).copied().unwrap_or(0)
    }

    fn called(&self, what: String) {
        *self.calls.lock().unwrap().entry(what).or_default() += 1;
    }

    /// How many times the app's login was asked.
    pub fn logins(&self) -> usize {
        self.logins.load(std::sync::atomic::Ordering::SeqCst)
    }

    /// Answer an error for pull request `n`'s reviews, or give them again:
    /// the query of every pull request whole fails while one fails.
    pub fn fail_reviews(&self, n: u64, fail: bool) {
        let mut f = self.failing.lock().unwrap();
        match fail {
            true => f.reviews.insert(n),
            false => f.reviews.remove(&n),
        };
    }

    /// Refuse to say whether `user` may push, or say it again: the reviews
    /// of a pull request they approved cannot be read alone, while the
    /// query of every pull request whole, which asks for writers' reviews,
    /// is answered.
    pub fn refuse_right(&self, user: &str, refuse: bool) {
        let mut f = self.failing.lock().unwrap();
        match refuse {
            true => f.rights.insert(user.into()),
            false => f.rights.remove(user),
        };
    }

    /// Answer an error for pull request `n`'s timeline, or give it again:
    /// the query of every pull request whole fails while one fails.
    pub fn fail_timeline(&self, n: u64, fail: bool) {
        let mut f = self.failing.lock().unwrap();
        match fail {
            true => f.timelines.insert(n),
            false => f.timelines.remove(&n),
        };
    }

    /// Answer an error for the list of open pull requests, or give it
    /// again.
    pub fn fail_pulls(&self, fail: bool) {
        self.failing.lock().unwrap().pulls = fail;
    }

    /// Refuse, or take again, a mark of a pull request as a draft or ready
    /// for review, in GitHub's words for what its app may not do.
    pub fn refuse_drafts(&self, refuse: bool) {
        self.failing.lock().unwrap().drafts = refuse;
    }

    /// Refuse, or answer again, the query of a branch's pull requests
    /// whole, as GitHub refuses one it cannot answer.
    pub fn refuse_query(&self, refuse: bool) {
        self.failing.lock().unwrap().query = refuse;
    }

    /// The query of a branch's pull requests counts the approvals of `user`,
    /// and the read of one request's reviews says that they may not push.
    pub fn counted_by_the_query_alone(&self, user: &str) {
        let mut f = self.failing.lock().unwrap();
        f.query_alone.insert(user.into());
    }

    /// Refuse, or take again, each post of a check run or a comment and
    /// each edit of one, as GitHub answers 422 to one it will not take.
    pub fn refuse_posts(&self, refuse: bool) {
        self.failing.lock().unwrap().posts = refuse;
    }

    /// Refuse each post of a check run whose name begins with `name`, or,
    /// with `None`, take them again.
    pub fn refuse_posts_named(&self, name: Option<&str>) {
        self.failing.lock().unwrap().named = name.map(str::to_string);
    }

    /// The head of pull request `n` moves while the query of every pull
    /// request reads its lists, or stands again.
    pub fn moves_while_read(&self, n: u64, moves: bool) {
        let mut f = self.failing.lock().unwrap();
        match moves {
            true => f.moving.insert(n),
            false => f.moving.remove(&n),
        };
    }

    fn posting(&self) -> Result<()> {
        if self.failing.lock().unwrap().posts {
            bail!("GitHub answered 422 Unprocessable Entity");
        }
        Ok(())
    }

    /// From now, each change is stamped `at`, as GitHub would stamp it at
    /// that time by the test's clock.
    pub fn stamp_at(&self, at: DateTime<Utc>) {
        self.stamp_from(at, TimeDelta::zero());
    }

    /// From now, each change is stamped by the test's clock, set at `at`,
    /// and each ready mark moves that clock on `step`, as GitHub's clock
    /// moves while sluice waits to mark a pull request ready again.
    pub fn stamp_from(&self, at: DateTime<Utc>, step: TimeDelta) {
        *self.at.lock().unwrap() = Some((at, step));
    }

    /// The time a change is stamped with now.
    fn now(&self) -> DateTime<Utc> {
        self.at.lock().unwrap().map_or_else(Utc::now, |(at, _)| at)
    }

    /// The time a ready mark is stamped with now, which moves the test's
    /// clock on its step.
    fn marked(&self) -> DateTime<Utc> {
        match self.at.lock().unwrap().as_mut() {
            Some((at, step)) => {
                let marked = *at;
                *at += *step;
                marked
            }
            None => Utc::now(),
        }
    }

    pub fn held(&self) -> Result<Held> {
        let _g = self.lock.lock().unwrap();
        self.read()
    }

    fn read(&self) -> Result<Held> {
        match std::fs::read(&self.path) {
            Ok(b) => serde_json::from_slice(&b).with_context(|| self.path.display().to_string()),
            Err(e) if e.kind() == std::io::ErrorKind::NotFound => Ok(Held {
                next: 1,
                ..Held::default()
            }),
            Err(e) => Err(e).with_context(|| self.path.display().to_string()),
        }
    }

    /// Read, change and write the file.
    pub fn change<T>(&self, f: impl FnOnce(&mut Held) -> Result<T>) -> Result<T> {
        let _g = self.lock.lock().unwrap();
        let mut held = self.read()?;
        let out = f(&mut held)?;
        let tmp = self.path.with_extension("tmp");
        std::fs::write(&tmp, serde_json::to_vec_pretty(&held)?)?;
        std::fs::rename(&tmp, &self.path)?;
        Ok(out)
    }

    /// Change pull request `number`, which moves its `updated_at`.
    fn with_pull<T>(&self, number: u64, f: impl FnOnce(&mut Pull) -> T) -> Result<T> {
        self.change(|h| {
            let p = h
                .pulls
                .iter_mut()
                .find(|p| p.number == number)
                .ok_or_else(|| anyhow!("no pull request {number}"))?;
            p.updated_at = Some(self.now());
            Ok(f(p))
        })
    }

    /// `author` opens a pull request into `base` from `head_ref` at
    /// `head`, in `from` (`None` for this repository itself); returns its
    /// number. `author` is a person's login, a bot's, which ends in
    /// `[bot]`, or empty for an author GitHub no longer names.
    pub fn open_by(
        &self,
        author: &str,
        base: &str,
        head_ref: &str,
        head: &str,
        draft: bool,
        from: Option<&str>,
    ) -> Result<u64> {
        let repo = self.repo.clone();
        self.change(|h| {
            let number = h.next;
            h.next += 1;
            if from.is_none() {
                h.push(head_ref, head, self.now());
            }
            h.pulls.push(Pull {
                number,
                node_id: format!("PR_{number}"),
                title: head_ref.into(),
                body: String::new(),
                author: author.into(),
                draft,
                open: true,
                head: head.into(),
                head_ref: head_ref.into(),
                head_repo: from.map_or(repo, str::to_string),
                base: base.into(),
                updated_at: Some(self.now()),
                merged: false,
            });
            Ok(number)
        })
    }

    /// A commit pushed to pull request `number`'s branch.
    pub fn push(&self, number: u64, head: &str) -> Result<()> {
        let (branch, from) = self.with_pull(number, |p| {
            p.head = head.into();
            (p.head_ref.clone(), p.head_repo.clone())
        })?;
        self.change(|h| {
            if from == self.repo {
                h.push(&branch, head, self.now());
            }
            Ok(())
        })
    }

    /// [`PERSON`] marks it a draft, or ready for review, which GitHub's
    /// timeline records.
    pub fn set_draft(&self, number: u64, draft: bool) -> Result<()> {
        self.set_draft_by(PERSON, number, draft)
    }

    /// `user` marks it a draft, or ready for review: a login, [`LOGIN`]
    /// for sluice's app, or empty for somebody GitHub does not name.
    pub fn set_draft_by(&self, user: &str, number: u64, draft: bool) -> Result<()> {
        self.change(|h| {
            let p = h
                .pulls
                .iter_mut()
                .find(|p| p.number == number)
                .ok_or_else(|| anyhow!("no pull request {number}"))?;
            let (at, did) = match draft {
                false if p.draft => (self.marked(), Some(Did::Ready)),
                true if !p.draft => (self.now(), Some(Did::Draft)),
                _ => (self.now(), None),
            };
            if let Some(did) = did {
                let by = user.into();
                h.acts.entry(number).or_default().push(Act { did, at, by });
            }
            p.draft = draft;
            p.updated_at = Some(at);
            Ok(())
        })
    }

    /// [`PERSON`] closes it.
    pub fn close(&self, number: u64) -> Result<()> {
        self.close_by(PERSON, number)
    }

    /// `user` closes it, which GitHub's timeline records.
    pub fn close_by(&self, user: &str, number: u64) -> Result<()> {
        self.with_pull(number, |p| p.open = false)?;
        self.change(|h| {
            h.acts.entry(number).or_default().push(Act {
                did: Did::Closed,
                at: self.now(),
                by: user.into(),
            });
            Ok(())
        })
    }

    /// [`PERSON`] opens it again, which GitHub's timeline records.
    pub fn reopen(&self, number: u64) -> Result<()> {
        self.with_pull(number, |p| p.open = true)?;
        self.change(|h| {
            h.acts.entry(number).or_default().push(Act {
                did: Did::Reopened,
                at: self.now(),
                by: PERSON.into(),
            });
            Ok(())
        })
    }

    /// A person sets the branch it is into, which GitHub's timeline
    /// records; its reviews stay, as GitHub keeps them.
    pub fn set_base(&self, number: u64, base: &str) -> Result<()> {
        self.with_pull(number, |p| p.base = base.into())?;
        self.change(|h| {
            h.based.insert(number, self.now());
            Ok(())
        })
    }

    /// A person replaces its description, which GitHub's history of the
    /// text records.
    pub fn describe(&self, number: u64, body: &str) -> Result<()> {
        self.with_pull(number, |p| p.body = body.into())?;
        self.change(|h| {
            h.described.insert(number);
            Ok(())
        })
    }

    /// Another app posts the check run `name` on `rev`, in the words of
    /// `posting`.
    pub fn post_by_another_app(&self, rev: &str, name: &str, posting: &Posting) -> Result<()> {
        self.change(|h| {
            let id = h.next;
            h.next += 1;
            h.others.entry(rev.into()).or_default().push(Posted {
                id,
                name: name.into(),
                posting: posting.clone(),
            });
            Ok(())
        })
    }

    /// Closed as merged: its head is in the branch it is into.
    pub fn merge(&self, number: u64) -> Result<()> {
        self.with_pull(number, |p| {
            p.open = false;
            p.merged = true;
        })
    }

    /// Pull request `number` changed on GitHub in a way sluice reads.
    fn touch(&self, h: &mut Held, number: u64) {
        if let Some(p) = h.pulls.iter_mut().find(|p| p.number == number) {
            p.updated_at = Some(self.now());
        }
    }

    /// `user` may read the repository and may not push to it.
    pub fn may_only_read(&self, user: &str) -> Result<()> {
        self.change(|h| {
            h.readers.insert(user.into());
            let all = h.reviews.values_mut().flatten();
            all.filter(|r| r.user == user)
                .for_each(|r| r.may_push = false);
            Ok(())
        })
    }

    /// Pull request `number` as one that nobody ever reviewed.
    pub fn forget_reviews(&self, number: u64) -> Result<()> {
        self.change(|h| {
            h.reviews.remove(&number);
            Ok(())
        })
    }

    /// Every review of `user` on it is dismissed, as GitHub marks a review
    /// that somebody took back: in place, at the time it was given.
    pub fn dismiss(&self, number: u64, user: &str) -> Result<()> {
        self.dismiss_unlisted(number, user)?;
        self.change(|h| {
            self.touch(h, number);
            Ok(())
        })
    }

    /// [`FileForge::dismiss`], right after sluice listed the pull requests:
    /// their list does not say it.
    pub fn dismiss_unlisted(&self, number: u64, user: &str) -> Result<()> {
        self.change(|h| {
            let given = h.reviews.entry(number).or_default();
            for r in given.iter_mut().filter(|r| r.user == user) {
                r.state = "DISMISSED".into();
            }
            Ok(())
        })
    }

    /// `user` reviews pull request `number` on `commit`.
    pub fn review(&self, number: u64, user: &str, state: &str, commit: &str) -> Result<()> {
        self.change(|h| {
            self.touch(h, number);
            let may_push = !h.readers.contains(user);
            h.reviews.entry(number).or_default().push(Review {
                user: user.into(),
                state: state.into(),
                commit: commit.into(),
                may_push,
                submitted_at: Some(self.now()),
            });
            Ok(())
        })
    }

    /// Another system posts the check `name` on `rev`.
    pub fn check(&self, rev: &str, name: &str, standing: Standing) -> Result<()> {
        self.change(|h| {
            let cs = h.checks.entry(rev.into()).or_default();
            cs.retain(|c| c.name != name);
            cs.push(Check {
                name: name.into(),
                standing,
            });
            Ok(())
        })
    }

    /// Another system runs the check `name` on `rev` again: its earlier
    /// runs stay on the revision, as GitHub keeps them.
    pub fn check_again(&self, rev: &str, name: &str, standing: Standing) -> Result<()> {
        self.change(|h| {
            h.checks.entry(rev.into()).or_default().push(Check {
                name: name.into(),
                standing,
            });
            Ok(())
        })
    }

    /// Another system sets the commit status `name` on `rev`.
    pub fn status(&self, rev: &str, name: &str, standing: Standing) -> Result<()> {
        self.change(|h| {
            let on = h.statuses.entry(rev.into()).or_default();
            on.retain(|c| c.name != name);
            on.push(Check {
                name: name.into(),
                standing,
            });
            Ok(())
        })
    }

    /// The pull request from `head_ref`, open or closed, the latest.
    pub fn by_ref(&self, head_ref: &str) -> Result<Option<Pull>> {
        Ok(self
            .held()?
            .pulls
            .into_iter()
            .rev()
            .find(|p| p.head_ref == head_ref))
    }
}

impl Forge for FileForge {
    fn login(&self, _: &Repo) -> Result<String> {
        self.logins
            .fetch_add(1, std::sync::atomic::Ordering::SeqCst);
        Ok(LOGIN.into())
    }

    fn open_pulls(&self, _: &Repo) -> Result<Vec<Pull>> {
        self.called("list".into());
        if self.failing.lock().unwrap().pulls {
            bail!("GitHub answered 502 Bad Gateway for the list of pull requests");
        }
        Ok(self.held()?.pulls.into_iter().filter(|p| p.open).collect())
    }

    /// Every open pull request into `base` whole, as GitHub's one query
    /// reads them: each reviewer's latest review that decides anything,
    /// and the last acts of its timeline.
    fn requests(&self, _: &Repo, base: &str) -> Result<Vec<Request>> {
        self.called(format!("query/{base}"));
        let moving = {
            let f = self.failing.lock().unwrap();
            if f.query || !f.reviews.is_empty() || !f.timelines.is_empty() {
                bail!("GitHub could not answer the query of {base}'s pull requests");
            }
            f.moving.clone()
        };
        let mut held = self.held()?;
        let pulls: Vec<Pull> = held
            .pulls
            .iter()
            .filter(|p| p.open && p.base == base)
            .cloned()
            .collect();
        Ok(pulls
            .into_iter()
            .map(|p| {
                let mut timeline = held.timeline(p.number);
                let left_out = timeline.acts.len().saturating_sub(ACTS);
                timeline.acts.drain(..left_out);
                timeline.whole = left_out == 0;
                let whole = Whole {
                    reviews: latest_opinionated(
                        &held.reviews.remove(&p.number).unwrap_or_default(),
                    ),
                    checks: held.said_of(&p.head),
                    posted: held.posted.get(&p.head).cloned().unwrap_or_default(),
                };
                Request {
                    lists: match moving.contains(&p.number) {
                        true => Lists::Moved,
                        false => Lists::Whole(whole),
                    },
                    timeline,
                    pull: p,
                }
            })
            .collect())
    }

    fn pull(&self, _: &Repo, number: u64) -> Result<Option<Pull>> {
        self.called(format!("pull/{number}"));
        Ok(self.held()?.pulls.into_iter().find(|p| p.number == number))
    }

    fn reviews(&self, _: &Repo, number: u64) -> Result<Vec<Review>> {
        self.called(format!("reviews/{number}"));
        if self.failing.lock().unwrap().reviews.contains(&number) {
            bail!("GitHub answered 502 Bad Gateway for pull request {number}'s reviews");
        }
        let mut reviews = self.held()?.reviews.remove(&number).unwrap_or_default();
        let failing = self.failing.lock().unwrap();
        for r in &mut reviews {
            r.may_push &= !failing.query_alone.contains(&r.user);
        }
        let rights = &failing.rights;
        let approved = reviews.iter().filter(|r| r.state == "APPROVED");
        if let Some(r) = approved.into_iter().find(|r| rights.contains(&r.user)) {
            bail!(
                "reading whether {} may push: GitHub answered 403 Forbidden",
                r.user
            );
        }
        Ok(reviews)
    }

    fn checks(&self, _: &Repo, rev: &str) -> Result<Vec<Check>> {
        self.called(format!("checks/{rev}"));
        Ok(self.held()?.said_of(rev))
    }

    fn timeline(&self, _: &Repo, number: u64) -> Result<Timeline> {
        self.called(format!("timeline/{number}"));
        if self.failing.lock().unwrap().timelines.contains(&number) {
            bail!("GitHub answered 502 Bad Gateway for pull request {number}'s timeline");
        }
        Ok(self.held()?.timeline(number))
    }

    fn login_may_push(&self, _: &Repo, login: &str) -> Result<bool> {
        self.called(format!("right/{login}"));
        if self.failing.lock().unwrap().rights.contains(login) {
            bail!("reading whether {login} may push: GitHub answered 403 Forbidden");
        }
        Ok(!login.is_empty() && !self.held()?.readers.contains(login))
    }

    fn described_by_another(&self, _: &Repo, number: u64) -> Result<bool> {
        self.called(format!("described/{number}"));
        let held = self.held()?;
        let p = held.pulls.iter().find(|p| p.number == number);
        let p = p.ok_or_else(|| anyhow!("no pull request {number}"))?;
        Ok(p.author != LOGIN || held.described.contains(&number))
    }

    fn at_head(&self, _: &Repo, _: &str, rev: &str) -> Result<Vec<Pull>> {
        self.called(format!("at/{rev}"));
        let pulls = self.held()?.pulls.into_iter();
        Ok(pulls.filter(|p| p.head == rev).collect())
    }

    fn arrived(&self, _: &Repo, branch: &str, rev: &str) -> Result<Option<DateTime<Utc>>> {
        self.called(format!("arrived/{branch}"));
        let pushes = self.held()?.pushes.remove(branch).unwrap_or_default();
        Ok(pushes.into_iter().find(|(h, _)| h == rev).map(|(_, at)| at))
    }

    fn posted_all(&self, _: &Repo, rev: &str) -> Result<Vec<Posted>> {
        self.called(format!("posted/{rev}"));
        Ok(self.held()?.posted.remove(rev).unwrap_or_default())
    }

    /// Post the check run `name` on `rev`, or patch the run `existing`. A
    /// completed run, `Failure` or `Success`, patched `Queued` or
    /// `InProgress` stays completed and takes only the posting's title,
    /// summary and text, as GitHub kept client/switchboard-kit #268's
    /// check on `977138a9` failed under `waiting: the next submit`. Any
    /// other posting replaces the run whole. `posts` keeps what sluice sent.
    fn post_named(
        &self,
        _: &Repo,
        rev: &str,
        name: &str,
        existing: Option<u64>,
        posting: &Posting,
    ) -> Result<u64> {
        self.posting()?;
        let refused = self.failing.lock().unwrap().named.clone();
        if refused.is_some_and(|r| name.starts_with(&r)) {
            bail!("GitHub answered 422 Unprocessable Entity");
        }
        self.change(|h| {
            let id = match existing {
                Some(id) => id,
                None => {
                    let id = h.next;
                    h.next += 1;
                    id
                }
            };
            let on = h.posted.entry(rev.into()).or_default();
            let mut kept = posting.clone();
            if let Some(was) = on.iter().find(|p| p.id == id) {
                let completed = matches!(
                    was.posting.status,
                    Status::Failure | Status::Success | Status::Neutral
                );
                let undecided = matches!(posting.status, Status::Queued | Status::InProgress);
                if completed && undecided {
                    kept.status = was.posting.status;
                }
            }
            on.retain(|p| p.id != id);
            on.push(Posted {
                id,
                name: name.into(),
                posting: kept,
            });
            h.posts.push((rev.into(), name.into(), posting.clone()));
            Ok(id)
        })
    }

    fn comment_list(&self, _: &Repo, number: u64) -> Result<Vec<Comment>> {
        self.called(format!("comments/{number}"));
        Ok(self.held()?.comments.remove(&number).unwrap_or_default())
    }

    fn comment(&self, repo: &Repo, number: u64, body: &str) -> Result<u64> {
        self.posting()?;
        self.change(|h| {
            self.touch(h, number);
            let id = h.next;
            h.next += 1;
            h.comments.entry(number).or_default().push(Comment {
                id,
                body: body.into(),
                url: format!("https://github.com/{repo}/pull/{number}#issuecomment-{id}"),
            });
            Ok(id)
        })
    }

    fn edit_comment(&self, _: &Repo, id: u64, body: &str) -> Result<()> {
        self.posting()?;
        self.change(|h| {
            let c = h
                .comments
                .values_mut()
                .flatten()
                .find(|c| c.id == id)
                .ok_or_else(|| anyhow!("no comment {id}"))?;
            c.body = body.into();
            h.edits.push((id, body.into()));
            Ok(())
        })
    }

    fn open(
        &self,
        repo: &Repo,
        base: &str,
        head_ref: &str,
        title: &str,
        body: &str,
        draft: bool,
    ) -> Result<Pull> {
        // GitHub reads the head from the branch as pushed; a test's push to
        // a bare remote this fake cannot see names it after.
        let head = self
            .branches
            .lock()
            .unwrap()
            .get(head_ref)
            .cloned()
            .unwrap_or_default();
        let number = self.open_by(LOGIN, base, head_ref, &head, draft, None)?;
        self.with_pull(number, |p| {
            p.title = title.into();
            p.body = body.into();
        })?;
        self.pull(repo, number)?
            .ok_or_else(|| anyhow!("no pull request {number}"))
    }

    fn edit(&self, _: &Repo, number: u64, title: Option<&str>, body: &str) -> Result<()> {
        self.with_pull(number, |p| {
            if let Some(title) = title {
                p.title = title.into();
            }
            p.body = body.into();
        })
    }

    fn set_draft(&self, _: &Repo, number: u64, draft: bool) -> Result<()> {
        if self.failing.lock().unwrap().drafts {
            bail!("{NOT_ACCESSIBLE}");
        }
        self.called(format!(
            "{}/{number}",
            if draft { "draft" } else { "ready" }
        ));
        self.set_draft_by(LOGIN, number, draft)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use sluice_forge::approvals;

    fn forge(name: &str) -> (FileForge, Repo, PathBuf) {
        let dir =
            std::env::temp_dir().join(format!("sluice-fake-forge-{}-{name}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(&dir).unwrap();
        let repo = Repo::from_url("https://github.com/o/r.git").unwrap();
        (FileForge::new(&dir.join("github.json"), &repo), repo, dir)
    }

    /// Open pull requests into a branch are listed with what intake reads;
    /// closed ones and those into other branches are not, and a fork's is
    /// known as one.
    #[test]
    fn pull_requests_are_listed() {
        let (f, repo, dir) = forge("list");
        let a = f
            .open_by("ann", "main", "unit/a", "aaa", false, None)
            .unwrap();
        let b = f
            .open_by("bob", "main", "unit/b", "bbb", true, None)
            .unwrap();
        f.open_by("cat", "bolt/x", "unit/c", "ccc", false, None)
            .unwrap();
        let d = f
            .open_by("dan", "main", "unit/d", "ddd", false, Some("dan/r"))
            .unwrap();
        f.close(b).unwrap();
        let open = f.pulls(&repo, "main").unwrap();
        assert_eq!(open.iter().map(|p| p.number).collect::<Vec<_>>(), [a, d]);
        assert!(open[0].from_repo(&repo) && !open[1].from_repo(&repo));
        assert!(!f.pull(&repo, b).unwrap().unwrap().open);
        f.push(a, "aa2").unwrap();
        assert_eq!(f.pull(&repo, a).unwrap().unwrap().head, "aa2");
        let _ = std::fs::remove_dir_all(dir);
    }

    /// The one query's answer holds what the reads per request do:
    /// each request's reviews as `approvals` counts them, the checks and
    /// sluice's check runs on its head, and its ready marks.
    #[test]
    fn requests_read_whole() {
        let (f, repo, dir) = forge("requests");
        let a = f
            .open_by("ann", "main", "unit/a", "aaa", true, None)
            .unwrap();
        f.open_by("cat", "bolt/x", "unit/c", "ccc", false, None)
            .unwrap();
        f.set_draft(a, false).unwrap();
        f.review(a, "bob", "APPROVED", "aaa").unwrap();
        f.review(a, "cat", "APPROVED", "old").unwrap();
        f.review(a, "cat", "COMMENTED", "aaa").unwrap();
        f.check("aaa", "qa/approved", Standing::Passed).unwrap();
        let waiting = Posting {
            status: Status::Queued,
            title: "waiting".into(),
            summary: String::new(),
            text: None,
        };
        f.post(&repo, "aaa", None, &waiting).unwrap();
        let rs = f.requests(&repo, "main").unwrap();
        assert_eq!(rs.len(), 1);
        let r = &rs[0];
        assert_eq!(r.pull, f.pull(&repo, a).unwrap().unwrap());
        let Lists::Whole(whole) = &r.lists else {
            panic!("{:?}", r.lists);
        };
        assert_eq!(
            approvals(&whole.reviews, "aaa"),
            approvals(&f.reviews(&repo, a).unwrap(), "aaa")
        );
        assert_eq!(whole.checks, f.checks(&repo, "aaa").unwrap());
        assert_eq!(whole.posted, f.posted_all(&repo, "aaa").unwrap());
        assert_eq!(r.timeline, f.timeline(&repo, a).unwrap());
        let _ = std::fs::remove_dir_all(dir);
    }

    #[test]
    fn reviews_on_a_head() {
        let (f, repo, dir) = forge("reviews");
        let n = f
            .open_by("ann", "main", "unit/a", "old", false, None)
            .unwrap();
        f.review(n, "bob", "APPROVED", "old").unwrap();
        f.push(n, "new").unwrap();
        let rs = f.reviews(&repo, n).unwrap();
        assert_eq!(approvals(&rs, "new"), 0);
        f.review(n, "bob", "APPROVED", "new").unwrap();
        assert_eq!(approvals(&f.reviews(&repo, n).unwrap(), "new"), 1);
        let _ = std::fs::remove_dir_all(dir);
    }

    #[test]
    fn checks_by_name() {
        let (f, repo, dir) = forge("checks");
        f.check("aaa", "qa/approved", Standing::Pending).unwrap();
        f.check("aaa", "ci", Standing::Failed).unwrap();
        f.check("aaa", "qa/approved", Standing::Passed).unwrap();
        let cs = f.checks(&repo, "aaa").unwrap();
        assert_eq!(cs.len(), 2);
        assert!(cs
            .iter()
            .any(|c| c.name == "qa/approved" && c.standing == Standing::Passed));
        assert!(f.checks(&repo, "bbb").unwrap().is_empty());
        let _ = std::fs::remove_dir_all(dir);
    }

    #[test]
    fn ready_for_review_events() {
        let (f, repo, dir) = forge("ready");
        let n = f
            .open_by("ann", "main", "unit/a", "aaa", true, None)
            .unwrap();
        assert!(f.readied(&repo, n).unwrap().is_empty());
        f.set_draft(n, false).unwrap();
        f.set_draft(n, false).unwrap();
        f.set_draft(n, true).unwrap();
        f.set_draft(n, false).unwrap();
        assert_eq!(f.readied(&repo, n).unwrap().len(), 2);
        let _ = std::fs::remove_dir_all(dir);
    }

    /// What GitHub says of a word: when a review was submitted; when each
    /// ready mark, draft mark, close and reopening was made and by whom, sluice's app
    /// told apart and somebody it does not name too; when the base last
    /// changed; who may push; whether anybody but sluice's app wrote or
    /// edited the description; and another app's check run, which is none
    /// of sluice's.
    #[test]
    fn who_marked_ready_and_when_a_base_changed() {
        let (f, repo, dir) = forge("acts");
        let at = |s: u32| {
            let t = format!("2026-12-28T09:00:{s:02}Z");
            t.parse::<DateTime<Utc>>().unwrap()
        };
        f.stamp_at(at(0));
        let n = f
            .open(&repo, "main", "unit/a", "A", "text", false)
            .unwrap()
            .number;
        let sluice: &dyn Forge = &f;
        f.stamp_at(at(1));
        f.review(n, "bob", "APPROVED", "aaa").unwrap();
        assert_eq!(f.reviews(&repo, n).unwrap()[0].submitted_at, Some(at(1)));
        f.stamp_at(at(2));
        sluice.set_draft(&repo, n, true).unwrap();
        f.stamp_at(at(3));
        f.set_draft_by("ann", n, false).unwrap();
        f.stamp_at(at(4));
        f.set_draft_by("", n, true).unwrap();
        f.stamp_at(at(5));
        sluice.set_draft(&repo, n, false).unwrap();
        f.stamp_at(at(6));
        f.close(n).unwrap();
        f.reopen(n).unwrap();
        let act = |did, s, by| TimelineAct { did, at: at(s), by };
        let timeline = f.timeline(&repo, n).unwrap();
        assert_eq!(
            timeline.acts,
            [
                act(Did::Draft, 2, By::App),
                act(Did::Ready, 3, By::Login("ann".into())),
                act(Did::Draft, 4, By::Unnamed),
                act(Did::Ready, 5, By::App),
                act(Did::Closed, 6, By::Login(PERSON.into())),
                act(Did::Reopened, 6, By::Login(PERSON.into())),
            ]
        );
        assert_eq!(timeline.readied(), [at(3), at(5)]);
        assert_eq!(timeline.based, None);
        assert!(f.pull(&repo, n).unwrap().unwrap().open);
        f.stamp_at(at(7));
        f.set_base(n, "bolt/x").unwrap();
        assert_eq!(f.timeline(&repo, n).unwrap().based, Some(at(7)));
        assert_eq!(f.pull(&repo, n).unwrap().unwrap().base, "bolt/x");
        assert_eq!(f.reviews(&repo, n).unwrap().len(), 1, "GitHub keeps it");

        f.may_only_read("eve").unwrap();
        assert!(f.login_may_push(&repo, "bob").unwrap());
        assert!(!f.login_may_push(&repo, "eve").unwrap());
        f.refuse_right("bob", true);
        assert!(f.login_may_push(&repo, "bob").is_err());

        f.edit(&repo, n, None, "text and marks").unwrap();
        assert!(!f.described_by_another(&repo, n).unwrap());
        f.describe(n, "a person's text").unwrap();
        assert!(f.described_by_another(&repo, n).unwrap());
        let by_hand = f
            .open_by("ann", "main", "unit/b", "bbb", false, None)
            .unwrap();
        assert!(f.described_by_another(&repo, by_hand).unwrap());

        let words = Posting {
            status: Status::Neutral,
            title: "submitted by ann".into(),
            summary: String::new(),
            text: None,
        };
        f.post_by_another_app("bbb", "sluice / submit into main", &words)
            .unwrap();
        assert!(f.posted_all(&repo, "bbb").unwrap().is_empty());
        let check = &f.checks(&repo, "bbb").unwrap()[0];
        assert_eq!(check.name, "sluice / submit into main");
        assert_eq!(check.standing, Standing::Skipped);
        f.fail_timeline(n, true);
        assert!(f.timeline(&repo, n).is_err());
        assert!(f.requests(&repo, "main").is_err());
        let _ = std::fs::remove_dir_all(dir);
    }

    /// Through the forge interface, as sluice marks it: a draft and then
    /// ready again is one new ready time on the timeline.
    #[test]
    fn a_draft_then_ready_is_one_ready_time() {
        let (f, repo, dir) = forge("draft-ready");
        let n = f
            .open_by("ann", "main", "unit/a", "aaa", false, None)
            .unwrap();
        let forge: &dyn Forge = &f;
        forge.set_draft(&repo, n, true).unwrap();
        assert!(forge.pull(&repo, n).unwrap().unwrap().draft);
        assert!(forge.readied(&repo, n).unwrap().is_empty());
        forge.set_draft(&repo, n, false).unwrap();
        let p = forge.pull(&repo, n).unwrap().unwrap();
        assert!(!p.draft);
        assert_eq!(p.node_id, format!("PR_{n}"));
        assert_eq!(forge.readied(&repo, n).unwrap().len(), 1);
        let _ = std::fs::remove_dir_all(dir);
    }

    /// sluice's check run is found by its head and updated in place; every
    /// post is kept, for a test to count.
    #[test]
    fn posting_a_status_and_a_comment() {
        let (f, repo, dir) = forge("post");
        let n = f
            .open_by("ann", "main", "unit/a", "aaa", false, None)
            .unwrap();
        assert_eq!(f.posted(&repo, "aaa").unwrap(), None);
        let waiting = Posting {
            status: Status::Queued,
            title: "waiting".into(),
            summary: "needs 1 review".into(),
            text: None,
        };
        f.post(&repo, "aaa", None, &waiting).unwrap();
        let first = f.posted(&repo, "aaa").unwrap().unwrap();
        assert_eq!(first.posting, waiting);
        let landed = Posting {
            status: Status::Success,
            title: "landed".into(),
            summary: String::new(),
            text: Some("the report".into()),
        };
        f.post(&repo, "aaa", Some(first.id), &landed).unwrap();
        let second = f.posted(&repo, "aaa").unwrap().unwrap();
        assert_eq!((second.id, second.posting), (first.id, landed));
        assert_eq!(f.held().unwrap().posts.len(), 2);
        f.comment(&repo, n, "blamed").unwrap();
        assert_eq!(f.comments(&repo, n).unwrap(), ["blamed"]);
        // A check for each required check, beside `sluice`, and a comment
        // edited in place.
        f.post_named(&repo, "aaa", "sluice / a:test", None, &waiting)
            .unwrap();
        let all = f.posted_all(&repo, "aaa").unwrap();
        assert_eq!(all.len(), 2);
        assert_eq!(f.posted(&repo, "aaa").unwrap().unwrap().id, first.id);
        let c = f.comment_list(&repo, n).unwrap().remove(0);
        f.edit_comment(&repo, c.id, "edited").unwrap();
        assert_eq!(f.comments(&repo, n).unwrap(), ["edited"]);
        let opened = f.open(&repo, "main", "unit/b", "B", "body", false).unwrap();
        assert!(!opened.draft);
        assert_eq!(opened.author, f.login(&repo).unwrap());
        f.edit(&repo, opened.number, None, "new body").unwrap();
        let edited = f.by_ref("unit/b").unwrap().unwrap();
        assert_eq!(
            (edited.title.as_str(), edited.body.as_str()),
            ("B", "new body")
        );
        f.edit(&repo, opened.number, Some("B2"), "new body")
            .unwrap();
        assert_eq!(f.by_ref("unit/b").unwrap().unwrap().title, "B2");
        let drafted = f.open(&repo, "main", "unit/c", "C", "", true).unwrap();
        assert!(drafted.draft && f.by_ref("unit/c").unwrap().unwrap().draft);
        assert!(f.readied(&repo, drafted.number).unwrap().is_empty());
        let _ = std::fs::remove_dir_all(dir);
    }

    /// A run posted `Failure` and patched `Queued` stays a failure under
    /// the queued posting's words, as GitHub kept switchboard-kit #268's;
    /// a decided posting replaces it whole.
    #[test]
    fn a_completed_check_run_stays_completed() {
        let (f, repo, dir) = forge("completed");
        let failed = Posting {
            status: Status::Failure,
            title: "failed: a:test".into(),
            summary: "a:test failed".into(),
            text: Some("the report".into()),
        };
        let id = f.post(&repo, "aaa", None, &failed).unwrap();
        let held = Posting {
            status: Status::Queued,
            title: "waiting: the next submit".into(),
            summary: "Its submission left the queue".into(),
            text: None,
        };
        f.post(&repo, "aaa", Some(id), &held).unwrap();
        let now = f.posted(&repo, "aaa").unwrap().unwrap();
        assert_eq!(now.id, id);
        assert_eq!(
            now.posting,
            Posting {
                status: Status::Failure,
                ..held.clone()
            }
        );
        let testing = Posting {
            status: Status::InProgress,
            title: "testing".into(),
            summary: String::new(),
            text: None,
        };
        f.post(&repo, "aaa", Some(id), &testing).unwrap();
        assert_eq!(
            f.posted(&repo, "aaa").unwrap().unwrap().posting.status,
            Status::Failure
        );
        let landed = Posting {
            status: Status::Success,
            title: "landed".into(),
            summary: String::new(),
            text: None,
        };
        f.post(&repo, "aaa", Some(id), &landed).unwrap();
        assert_eq!(f.posted(&repo, "aaa").unwrap().unwrap().posting, landed);
        f.post(&repo, "aaa", Some(id), &held).unwrap();
        assert_eq!(
            f.posted(&repo, "aaa").unwrap().unwrap().posting.status,
            Status::Success
        );
        assert_eq!(f.held().unwrap().posts[1].2, held);
        let _ = std::fs::remove_dir_all(dir);
    }

    /// Each reviewer's latest review that decides anything counts as every
    /// review does.
    #[test]
    fn the_latest_opinionated_reviews_count_as_every_review() {
        let review = |user: &str, state: &str, commit: &str| Review {
            user: user.into(),
            state: state.into(),
            commit: commit.into(),
            may_push: true,
            submitted_at: None,
        };
        let rs = [
            review("ann", "APPROVED", "old"),
            review("bob", "APPROVED", "head"),
            review("cat", "APPROVED", "head"),
            review("cat", "COMMENTED", "head"),
            review("dan", "APPROVED", "head"),
            review("dan", "CHANGES_REQUESTED", "head"),
            review("ann", "APPROVED", "head"),
            review("ann", "DISMISSED", "head"),
        ];
        let latest = latest_opinionated(&rs);
        assert_eq!(
            latest
                .iter()
                .map(|r| (r.user.as_str(), r.state.as_str()))
                .collect::<Vec<_>>(),
            [
                ("bob", "APPROVED"),
                ("cat", "APPROVED"),
                ("dan", "CHANGES_REQUESTED"),
                ("ann", "DISMISSED"),
            ]
        );
        for head in ["head", "old"] {
            assert_eq!(approvals(&latest, head), approvals(&rs, head), "{head}");
        }
    }
}
