//! The pull request driver: a branch whose policy names `pull_requests`
//! takes its work as pull requests on GitHub. A pull request waits until it
//! is out of draft and its conditions hold on its head, and is then
//! submitted through the same `submit` as any session's work, from the place
//! `pull/<n>` (`a-ready-pull-request-is-its-persons-standing-offer`).
//! Nothing of a waiting pull request decides anything from the host's state:
//! what it keeps of each ([`Reading`]) only spares reading again what has
//! not moved (`a-pull-request-is-read-again-only-once-it-moved`).
//!
//! Intake runs before each round of such a branch, and asks GitHub for the
//! branch's open pull requests once the host's `[forge] discovery` has
//! passed since any process on the host asked, or at once after a submit on
//! the host moved one, the branch moved or its records did; otherwise it
//! asks nothing
//! (`open-requests-are-asked-at-the-hosts-interval-or-after-a-move`). When
//! it asks, it submits each ready pull request, withdraws the entry of one
//! closed, back in draft or on a new head, forecasts every waiting one, and
//! posts each one's state as the `sluice` check run on its head, only where
//! what it says changed. A pull request's reviews, checks and timeline are
//! read again only once its head, its last change on GitHub, its draft mark
//! or its entry moved, or, out of draft and still short of its conditions,
//! at each asking.
//!
//! One host at a time takes a branch's pull requests in: the instance that
//! keeps the branch on its remote, the lead its records name, any process of
//! that host taking them in under intake's lock, a pass, a step and a
//! submit's own first intake alike
//! (`a-branchs-requests-are-taken-in-only-by-the-instance-that-keeps-it`). A
//! host that does not keep the branch asks GitHub nothing about its open
//! requests, withdraws nothing, and follows its own requests by GitHub's word
//! and sluice's check on their heads
//! (`a-host-follows-a-request-by-sluices-check-on-its-head`).
//!
//! The driver's `session("pull/<n>")` fetches the head GitHub's API names
//! for the request, never by GitHub's `refs/pull/<n>/head`; its `notify`
//! posts the outcome and, when a pull request is sent back, comments once.
//! Intake moves no branch: it fetches heads and asks the core to submit,
//! forecast and withdraw, as any driver does.
use std::collections::{BTreeMap, BTreeSet};
use std::path::{Path, PathBuf};
use std::sync::{Arc, Mutex};
use std::time::Duration;

use anyhow::{anyhow, bail, Context, Result};
use chrono::{DateTime, SubsecRound, Utc};
use sluice_core::line::Line;
use sluice_core::policy::{Policy, PullRequests as Conditions, POLICY_PATH};
use sluice_core::records::{Event, State, Submission};
use sluice_core::{
    BranchHeld, Clock, Forecast, GroupRequest, Requester, Seams, Sluice, SubmitHead, SubmitRefusal,
    SubmitRequest, SubmittedHead, Withdrew,
};
use sluice_seams::{
    Branch, CoveringVerdict, Decided, Delivery, Formed, Holder, HostCopy, Landed, LandingCommit,
    Moved, Notification, Over, Rev, Session, Submitter,
};

use super::acts::Acting;
use super::app::Repo;
use super::forge::{
    approvals, approving, By, Check, Did, Forge, Lists, Posted, Posting, Pull, Request, Review,
    Standing, Status, Timeline, TimelineAct, SLUICE_CHECK,
};
use super::kept::{Follow, Kept, Reading, Readings};
use super::render;
use super::request_refs::{ForgeRefs, RequestRefs};
use crate::retry;
use crate::Locked as _;
use crate::{Across, AcrossRow, Ahead, Followed, GroupRefused, Opened, Queue, Short, TakenInBy};
use sluice_core::verdict_view::{Row, Standing as Stands, VerdictView};
use sluice_core::workflows::BARRED;

/// The place a pull request's entry is submitted from.
pub fn place(number: u64) -> String {
    format!("pull/{number}")
}

/// The pull request a place names, if it names one.
pub fn number(worktree: &str) -> Option<u64> {
    worktree.strip_prefix("pull/")?.parse().ok()
}

/// How the name of the check that holds a submit's word begins, before the
/// branch it offers its head into.
const SUBMIT_CHECK: &str = "sluice / submit into ";

/// Where the block that carries a submit's word opens in its check's
/// summary, an HTML comment GitHub's Markdown hides.
const SUBMIT_BLOCK: &str = "<!-- sluice:submit ";

/// What a submit's check and its text say of a submitter whose only name
/// the public may not read.
const BY_NOBODY: &str = "submitted on one of the team's computers";

/// A submit's word, as sluice's check on the head submitted holds it: what
/// each host that takes the branch's pull requests in reads it by, and
/// nothing else
/// (`a-ready-pull-request-is-its-persons-standing-offer@5b5666c28e93`).
/// Everybody who can read the repository reads it, so it names no host.
#[derive(Clone, Debug, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
struct SubmitRecord {
    /// The pull request it was submitted in, since another request from the
    /// same branch can have the same head.
    request: u64,
    head: String,
    into: String,
    /// Who submitted, by [`public_name`].
    by: Option<String>,
    priority: i64,
    /// Its place in the group act that submitted it.
    group: Option<GroupPlace>,
    /// Whether it offers the head: `false` for one of a group act that was
    /// not taken, whose record binds its group alone.
    offers: bool,
}

/// A place in a group act: the act's token, and place `place` of `of`.
#[derive(Clone, Debug, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
struct GroupPlace {
    id: String,
    place: usize,
    of: usize,
}

impl SubmitRecord {
    /// The check that holds a submit's word for a head into `branch`.
    fn check(branch: &str) -> String {
        format!("{SUBMIT_CHECK}{branch}")
    }

    /// The record as its check: ended neutral, so it counts as a pass of
    /// nothing, its `>` escaped so that no field ends the comment.
    fn posting(&self) -> Posting {
        let title = match &self.by {
            Some(by) => format!("submitted by {by}"),
            None => BY_NOBODY.to_string(),
        };
        let who = match &self.by {
            Some(by) => format!("Submitted by {by}"),
            None => "Submitted on one of the team's computers".to_string(),
        };
        let what = match self.offers {
            true => format!("{who}, which offers this commit into {}.", self.into),
            false => format!(
                "{who} as one of a group that was not taken, so it offers this commit to \
                 nobody: submit the group again, or have each of its pull requests approved."
            ),
        };
        let fields = serde_json::to_string(self)
            .unwrap_or_default()
            .replace('>', "\\u003e");
        Posting {
            status: Status::Neutral,
            title,
            summary: format!(
                "{what} It counts as a pass of nothing.\n\n{SUBMIT_BLOCK}{fields} -->"
            ),
            text: None,
        }
    }

    /// The record of a submit of pull request `request` at `head` into
    /// `branch` among `posted`, the check runs of sluice's app on that head
    /// by name. One of another request, head or branch, one that does not
    /// parse, and one whose priority or place no submit can name, is none.
    fn of(
        posted: &BTreeMap<String, Posted>,
        request: u64,
        head: &str,
        branch: &str,
    ) -> Option<SubmitRecord> {
        SubmitRecord::read(posted.get(&SubmitRecord::check(branch))?)
            .filter(|r| r.request == request && r.head == head && r.into == branch)
    }

    /// The record that `posted`, a check run of sluice's app, holds, of
    /// whichever request and head.
    fn read(posted: &Posted) -> Option<SubmitRecord> {
        let posting = &posted.posting;
        let summary = &posting.summary;
        let rest = &summary[summary.rfind(SUBMIT_BLOCK)? + SUBMIT_BLOCK.len()..];
        let record: SubmitRecord = serde_json::from_str(&rest[..rest.find(" -->")?]).ok()?;
        let placed = record
            .group
            .as_ref()
            .is_none_or(|g| (1..=g.of).contains(&g.place));
        (posting.status == Status::Neutral
            && posted.name == SubmitRecord::check(&record.into)
            && record.priority.unsigned_abs() <= sluice_core::told::MOST.unsigned_abs()
            && placed)
            .then_some(record)
    }
}

/// `agent` as what everybody reads may name it: nothing where it is an
/// e-mail address, a path, or the name of one of `hosts`, with its domain
/// or without. A slash alone makes no path, since a submitter with no name
/// of its own goes by its branch.
fn public_name(agent: &str, hosts: &[&str]) -> Option<String> {
    let agent = agent.trim();
    let part = |c: Option<char>| c.is_some_and(|c| !c.is_whitespace());
    let address = agent.char_indices().any(|(i, c)| {
        c == '@' && part(agent[..i].chars().next_back()) && part(agent[i + 1..].chars().next())
    });
    let mut chars = agent.chars();
    let (first, second) = (chars.next(), chars.next());
    let path = matches!(first, Some('/' | '~' | '\\'))
        || first == Some('.') && agent.contains(['/', '\\'])
        || first.is_some_and(|c| c.is_ascii_alphabetic()) && second == Some(':')
        || agent.to_ascii_lowercase().starts_with("file:");
    let short = |name: &str| {
        let name = name.trim().to_lowercase();
        name.split('.').next().unwrap_or_default().to_string()
    };
    let computer = hosts
        .iter()
        .any(|h| !short(h).is_empty() && short(h) == short(agent));
    (!agent.is_empty() && !address && !path && !computer).then(|| agent.to_string())
}

/// The line `submit` writes in the body of a pull request it opens,
/// naming the agent whose work it is, for a reader: nothing decides by it.
fn marker(agent: &str) -> String {
    format!("<!-- sluice: agent={agent} -->")
}

/// The agent a pull request's body names, if any, as a reader finds it.
#[cfg(test)]
fn marked_agent(body: &str) -> Option<String> {
    body.lines().find_map(|l| {
        l.trim()
            .strip_prefix("<!-- sluice: agent=")?
            .strip_suffix("-->")
            .map(|a| a.trim().to_string())
    })
}

const PRIORITY_MARK: &str = "<!-- sluice: priority=";

/// The line `submit` writes in the body of a pull request, naming the
/// priority the submit named: none at 0, the priority of a submit that
/// names none.
fn priority_marker(priority: i64) -> Option<String> {
    (priority != 0).then(|| format!("{PRIORITY_MARK}{priority} -->"))
}

/// The priority a pull request's body names, as a reader finds it; 0 where
/// it names none, or one that no submit can name.
#[cfg(test)]
fn marked_priority(body: &str) -> i64 {
    body.lines()
        .find_map(|l| {
            let named = l.trim().strip_prefix(PRIORITY_MARK)?.strip_suffix("-->")?;
            let priority = named.trim().parse::<i64>().ok()?;
            (priority.unsigned_abs() <= sluice_core::told::MOST.unsigned_abs()).then_some(priority)
        })
        .unwrap_or(0)
}

/// `text` without any line that names an agent, a priority or a group.
fn unmarked(text: &str) -> String {
    let kept: Vec<&str> = text
        .lines()
        .filter(|l| {
            let l = l.trim();
            !l.starts_with("<!-- sluice: agent=")
                && !l.starts_with(PRIORITY_MARK)
                && !l.starts_with(GROUP_MARK)
        })
        .collect();
    kept.join("\n").trim_end().to_string()
}

/// `body` naming `agent` and `priority` and, with `group`, marked one of
/// that group, in place of any agent, priority and group it named. An agent
/// the public may not read is named nowhere.
fn with_marks(body: &str, agent: Option<&str>, priority: i64, group: Option<&Group>) -> String {
    let kept = unmarked(body);
    let marks: Vec<String> = agent
        .map(marker)
        .into_iter()
        .chain(priority_marker(priority))
        .chain(group.map(Group::marker))
        .collect();
    let marks = marks.join("\n");
    match (kept.is_empty(), marks.is_empty()) {
        (true, _) => marks,
        (false, true) => kept,
        (false, false) => format!("{kept}\n\n{marks}"),
    }
}

/// `text`, a description that a person wrote, with the marks beneath it in
/// place of any it held; `text` as it is where GitHub would not hold both.
fn marked_beneath(text: &str, agent: Option<&str>, priority: i64, group: Option<&Group>) -> String {
    let marked = with_marks(text, agent, priority, group);
    match marked.chars().count() <= DESCRIPTION_LIMIT {
        true => marked,
        false => text.to_string(),
    }
}

/// The characters GitHub holds in a pull request's description: a longer
/// one it refuses with `422 Validation Failed`.
pub const DESCRIPTION_LIMIT: usize = 65_536;

/// GitHub's compare view of the request's branch `head_ref` against
/// `branch`, every commit of the request in full.
fn compare_address(repo: &Repo, branch: &str, head_ref: &str) -> String {
    format!(
        "https://github.com/{}/{}/compare/{branch}...{head_ref}",
        repo.owner, repo.name
    )
}

/// A request's description from its commits' messages, oldest first, each
/// whole, a blank line between them, then the marks, when that fits
/// [`DESCRIPTION_LIMIT`]. Otherwise the first messages, as many as fit with
/// every other commit named; then a line counting the rest and linking
/// `compare`, and each one's subject; then the marks. When even every
/// subject cannot be named, no message is whole, and the subjects are named
/// in order as many as fit, the others counted.
fn description(
    messages: &[String],
    agent: Option<&str>,
    priority: i64,
    group: Option<&Group>,
    compare: &str,
) -> String {
    let len = |s: &str| s.chars().count();
    let messages: Vec<String> = messages
        .iter()
        .map(|m| unmarked(m).trim().to_string())
        .filter(|m| !m.is_empty())
        .collect();
    let all = with_marks(&messages.join("\n\n"), agent, priority, group);
    if len(&all) <= DESCRIPTION_LIMIT {
        return all;
    }
    let n = messages.len();
    let subjects: Vec<&str> = messages
        .iter()
        .map(|m| m.lines().next().unwrap_or_default().trim())
        .collect();
    let count = |r: usize| {
        let s = if r == 1 { "" } else { "s" };
        format!("{r} more commit{s}, each by its subject; all of them in full: {compare}")
    };
    let others = |r: usize| format!("and {r} more, in the compare view");
    // Each length counts the line breaks before its part: the marks follow
    // a blank line, a named subject is `- <subject>` and its line break.
    let marks = 2 + len(&with_marks("", agent, priority, group));
    let named = |s: &str| len(s) + 3;
    // The first `k` messages, each with the blank line after it, then the
    // count line, a blank line and the other subjects.
    let mut whole: usize = messages.iter().map(|m| len(m) + 2).sum();
    let mut rest = 0;
    for k in (0..n).rev() {
        whole -= len(&messages[k]) + 2;
        rest += named(subjects[k]);
        if whole + len(&count(n - k)) + 2 + rest - 1 + marks <= DESCRIPTION_LIMIT {
            let list: Vec<String> = subjects[k..].iter().map(|s| format!("- {s}")).collect();
            let mut parts = messages[..k].to_vec();
            parts.push(count(n - k));
            parts.push(list.join("\n"));
            return with_marks(&parts.join("\n\n"), agent, priority, group);
        }
    }
    let mut room = len(&count(n)) + 2;
    let mut j = 0;
    while j < n && room + named(subjects[j]) + len(&others(n - j - 1)) + marks <= DESCRIPTION_LIMIT
    {
        room += named(subjects[j]);
        j += 1;
    }
    let mut list: Vec<String> = subjects[..j].iter().map(|s| format!("- {s}")).collect();
    list.push(others(n - j));
    with_marks(
        &format!("{}\n\n{}", count(n), list.join("\n")),
        agent,
        priority,
        group,
    )
}

const GROUP_MARK: &str = "<!-- sluice: group=";

/// A pull request opened by a group submit, as its body marks it: the act's
/// token, its place `k` of `n`, and the head it was opened at.
#[derive(Clone, Debug, PartialEq, Eq)]
struct Group {
    token: String,
    k: usize,
    n: usize,
    head: String,
}

impl Group {
    /// `<!-- sluice: group=<token> <k>/<n> head=<oid> -->`
    fn marker(&self) -> String {
        format!(
            "{GROUP_MARK}{} {}/{} head={} -->",
            self.token, self.k, self.n, self.head
        )
    }

    /// The group a pull request's body marks it one of, if any, as a
    /// reader finds it.
    #[cfg(test)]
    fn of(body: &str) -> Option<Group> {
        body.lines().find_map(|l| {
            let rest = l.trim().strip_prefix(GROUP_MARK)?.strip_suffix("-->")?;
            let mut words = rest.split_whitespace();
            let token = words.next()?.to_string();
            let (k, n) = words.next()?.split_once('/')?;
            let head = words.next()?.strip_prefix("head=")?.to_string();
            let (k, n) = (k.parse().ok()?, n.parse().ok()?);
            (words.next().is_none() && (1..=n).contains(&k)).then_some(Group { token, k, n, head })
        })
    }
}

/// How a group submit's token names when it was made.
const GROUP_AT: &str = "%Y%m%dT%H%M%SZ";

/// A group submit's token: when it was made and its first head, short.
fn group_token(at: DateTime<Utc>, first: &Rev) -> String {
    format!("{}-{}", at.format(GROUP_AT), first.short())
}

/// Whether `e` was submitted before the act that left `record`, a group
/// act that was not taken, so not as one of its group: alone, or at a time
/// before the one its token names.
fn before_act(e: &Submission, record: &SubmitRecord) -> bool {
    let at = |t: &str| {
        let t = chrono::NaiveDateTime::parse_from_str(t, GROUP_AT).ok()?;
        Some(t.and_utc())
    };
    let token = record.group.as_ref().map(|g| g.id.split('-').next());
    let Some(act) = token.map(|t| t.and_then(at)) else {
        return false;
    };
    let submitted = DateTime::parse_from_rfc3339(&e.submitted);
    e.act.is_none()
        || act
            .zip(submitted.ok())
            .is_some_and(|(act, e)| e.with_timezone(&Utc) < act)
}

/// A pull request bound to a group intake has not taken: the group's size,
/// what of the group it waits for, and what it lacks itself.
#[derive(Clone, Debug, PartialEq, Eq)]
struct Bound {
    n: usize,
    on: Vec<String>,
    missing: Vec<String>,
}

/// What intake's pass over a branch's groups did: whether it took any, what
/// each bound request of a group not taken waits for, and what failed for
/// each it could not read.
struct Groups {
    taken: bool,
    bound: BTreeMap<u64, Bound>,
    unread: BTreeMap<u64, anyhow::Error>,
}

/// The line written into a comment, naming the notification it delivers, so
/// a repeat is known as one. Its key stays `told`, which the comments on a
/// forge already carry and a repeat is read by.
fn delivered_marker(id: &str) -> String {
    format!("<!-- sluice: told={id} -->")
}

/// Who offered a pull request's head into its branch, and the priority it
/// is queued at: a submit, or an approval by somebody who may push
/// (`a-ready-pull-request-is-its-persons-standing-offer@5b5666c28e93`).
#[derive(Clone, Debug, PartialEq, Eq)]
struct Word {
    /// `None` for a submit whose submitter the public may not read.
    by: Option<String>,
    priority: i64,
    /// Whether a submit gave it, which stands whoever takes an approval back.
    submit: bool,
}

/// Why a pull request's latest submission left the queue at its head,
/// without landing.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Why {
    /// Somebody withdrew it, its own agent too; or nothing says otherwise.
    Withdrawn,
    /// It was blamed, timed out, or in conflict.
    SentBack,
    /// A person turned the request into a draft.
    Drafted,
    /// A person closed the request.
    Closed,
}

/// A pull request's latest submission, once it left the queue at the
/// request's head, and what was done to the request since.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
struct Left {
    why: Why,
    /// When it left: an approval after this second is one given since.
    at: DateTime<Utc>,
    /// Whether a submit marked the request ready since: only a submit
    /// makes a ready mark of sluice's app.
    submitted: bool,
    /// Whether somebody who may push marked it ready since, where such a
    /// mark brings it back.
    readied: bool,
}

impl Left {
    /// Whether what offered the head before the submission left offers it
    /// still.
    fn offered_still(&self) -> bool {
        match self.why {
            Why::Closed => true,
            Why::Withdrawn => self.submitted,
            Why::SentBack | Why::Drafted => self.submitted || self.readied,
        }
    }
}

/// The word a submit's `record` on the head gives, where it offers it and
/// the request's latest submission, if it `left` at that head, did not end
/// it.
fn submitted_word(record: Option<&SubmitRecord>, left: Option<&Left>) -> Option<Word> {
    record
        .filter(|r| r.offers && left.is_none_or(Left::offered_still))
        .map(|r| Word {
            by: r.by.clone(),
            priority: r.priority,
            submit: true,
        })
}

/// The approvals of `p`'s head that serve as its word: by those who may
/// push, as many as the policy's `reviews` and one at least. An approval
/// after the submission `left` is one more act of its reviewer; without
/// one, none counts that the leaving ended.
fn approvals_as_word<'a>(
    p: &Pull,
    reviews: &'a [Review],
    needed: u32,
    left: Option<&Left>,
) -> Vec<&'a Review> {
    let given = approving(reviews, &p.head);
    let since = |l: &Left| {
        let last = given.iter().filter_map(|r| r.submitted_at).max();
        last.is_some_and(|t| t.trunc_subsecs(0) > l.at)
    };
    let stand = left.is_none_or(|l| l.offered_still() || since(l));
    match stand && given.len() >= needed.max(1) as usize {
        true => given,
        false => Vec::new(),
    }
}

/// The word of those who gave `given`, in the name of the last of them:
/// `None` where the request's base changed, at `based`, after too many of
/// them, since GitHub keeps a review through a new base. One of a group
/// act that was not taken keeps the priority its act named, by `record`.
fn approved_word(
    given: &[&Review],
    needed: u32,
    based: Option<DateTime<Utc>>,
    record: Option<&SubmitRecord>,
) -> Option<Word> {
    let mut given: Vec<&Review> = given
        .iter()
        .filter(|r| based.is_none_or(|b| r.submitted_at.is_some_and(|t| t > b)))
        .copied()
        .collect();
    given.sort_by_key(|r| r.submitted_at);
    let last = given
        .last()
        .filter(|_| given.len() >= needed.max(1) as usize)?;
    Some(Word {
        by: Some(last.user.clone()),
        priority: record
            .filter(|r| r.group.is_some() && !r.offers)
            .map_or(0, |r| r.priority),
        submit: false,
    })
}

/// What a request says that left the queue as nothing offered it, where no
/// review says whose approval went: nobody ever offered it, or its approver
/// may not push now, whose reviews GitHub's one query does not give.
const NOTHING_OFFERS: &str = "No submit offers this commit now, and its approvals do not either.";

/// Whose review of `head` took a request out of the queue, in the words of
/// the request: the last of those whose approval was dismissed, who asked
/// for changes, or who approved it and may not push now. `offered` is who
/// the submission names: GitHub's one query gives each reviewer's last
/// review alone, so a request for changes says of nobody else that they had
/// approved.
fn taken_back(reviews: &[Review], head: &str, offered: &str) -> Option<String> {
    let mut last: BTreeMap<&str, &Review> = BTreeMap::new();
    for r in reviews.iter().filter(|r| r.state != "COMMENTED") {
        last.insert(&r.user, r);
    }
    let ended = |r: &&Review| match r.state.as_str() {
        "APPROVED" => !r.may_push,
        state => matches!(state, "DISMISSED" | "CHANGES_REQUESTED"),
    };
    let on_head = last.into_values().filter(|r| r.commit == head);
    let r = on_head.filter(ended).max_by_key(|r| r.submitted_at)?;
    let who = &r.user;
    let approved = || {
        let mut theirs = reviews.iter().filter(|r| r.user == *who);
        offered == who || theirs.any(|r| r.state == "APPROVED" && r.commit == head)
    };
    Some(match r.state.as_str() {
        "APPROVED" => format!("The approval by {who} counts no more."),
        "CHANGES_REQUESTED" if !approved() => format!("{who} asked for changes."),
        _ => format!("{who} took the approval back."),
    })
}

/// Why `e`, a submission of a pull request that left the queue at its head
/// without landing, left it. Intake withdraws a request's submission as its
/// own agent, as that agent itself does, so GitHub's timeline says whether a
/// person drafted or closed the request: the last act on it, after the
/// submission was made and not after it left, is a draft mark or a close by
/// anybody but sluice's app. One that a ready mark or a reopening undid
/// before then took nothing out of the queue. sluice's own draft marks and
/// closes say nothing here. A timeline that cannot be read, that names
/// nobody, or that goes back less far says nothing, and the submission was
/// withdrawn.
fn why_left(
    e: &Submission,
    log: &[sluice_core::records::LogLine],
    timeline: Option<&Timeline>,
) -> Why {
    if e.state != State::Withdrawn {
        return Why::SentBack;
    }
    let made = DateTime::parse_from_rfc3339(&e.submitted).map(|t| t.with_timezone(&Utc));
    let (Some(t), None, Ok(made), Some(left)) =
        (timeline, withdrawn_by_another(e), made, removal(log, e.id))
    else {
        return Why::Withdrawn;
    };
    if !t.reaches(made) {
        return Why::Withdrawn;
    }
    let takes_out = |a: &TimelineAct| matches!(a.did, Did::Draft | Did::Closed);
    let last = t.acts.iter().rev().find(|a| {
        let at = a.at.trunc_subsecs(0);
        !(takes_out(a) && a.by == By::App) && at >= made && at <= left
    });
    match last {
        Some(a) if a.by == By::Unnamed => Why::Withdrawn,
        Some(a) if a.did == Did::Closed => Why::Closed,
        Some(a) if a.did == Did::Draft => Why::Drafted,
        _ => Why::Withdrawn,
    }
}

/// What a pass makes of an open pull request that no submission of the
/// queue holds at its head.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub(super) struct Judged {
    /// What it lacks before sluice takes it, a word first; nothing once it
    /// is ready to take.
    missing: Vec<String>,
    /// The word sluice takes it on, where it has one.
    word: Option<Word>,
    /// Whether sluice opened it and holds it as a draft for its next word,
    /// whether or not GitHub shows it one yet.
    held: bool,
    /// Why its latest submission left at its head, where one did.
    left: Option<Why>,
    /// Whose approval it left the queue for, where it did, in its words.
    taken_back: Option<String>,
    /// Whether an act after that leaving brought it back.
    back: bool,
}

/// How the words on a pull request into `branch` name the ways to offer
/// its head: `from` is the branch it is from, and `ours` whether sluice's
/// app opened it. From a branch that sluice lands on, `landed_on`, a submit
/// alone offers it.
#[derive(Clone, Copy, Debug)]
struct Way<'a> {
    branch: &'a str,
    from: &'a str,
    ours: bool,
    landed_on: bool,
    /// Why its latest submission left at its head, where one did.
    left: Option<Why>,
    /// Whose approval it left for, where it did for one, in its words.
    taken_back: Option<&'a str>,
}

impl Way<'_> {
    /// The submit that offers it, in the user's words.
    fn submit(&self) -> String {
        match self.landed_on {
            true => format!("`sluice submit {} --head {}`", self.branch, self.from),
            false => format!("`sluice submit {}` from `{}`", self.branch, self.from),
        }
    }

    /// What brings back a request that sluice holds as a draft.
    fn back(&self) -> String {
        let submit = self.submit();
        if self.landed_on {
            return format!("Only the next {submit} submits it again.");
        }
        match self.left {
            Some(Why::Withdrawn) => format!(
                "The next {submit} submits it again. So does a new approval by somebody who may \
                 push, once it is marked ready for review. {MARK_ALONE}"
            ),
            Some(_) => format!(
                "The next {submit} submits it again. So does marking it ready for review, by \
                 somebody who may push, or by anybody once somebody who may push approved it \
                 again."
            ),
            None => format!(
                "The next {submit} offers it. So does an approval of this commit by somebody who \
                 may push, once the pull request is marked ready for review. A ready mark alone \
                 does not offer the new head."
            ),
        }
    }
}

/// What the words of a request held after a withdrawal end with, which a
/// later pass knows them by.
const MARK_ALONE: &str = "A ready mark alone does not.";

/// What sluice knows of a pull request it read this round.
#[derive(Clone)]
struct Known {
    remote: String,
    pull: Pull,
    /// Who offered its head, by the word sluice takes it on; `None` where
    /// that word names nobody, and before it is read.
    by: Option<String>,
    /// Whether sluice lands on the branch it is from, once read.
    landed_on: Option<bool>,
}

/// A pull request as a submit's act leaves it: at the head the act pushed,
/// with the act's record on that head, the check that holds it, and the
/// second from which a ready mark is the act's, where the request's last
/// submission left the queue.
#[derive(Clone)]
struct Acted {
    pull: Pull,
    left: Option<DateTime<Utc>>,
    record: SubmitRecord,
    check: u64,
}

impl Acted {
    /// Post the act's record again, as offering its head or not.
    fn post(&self, forge: &dyn Forge, repo: &Repo, offers: bool) -> Result<()> {
        let record = SubmitRecord {
            offers,
            ..self.record.clone()
        };
        let name = SubmitRecord::check(&record.into);
        forge.post_named(
            repo,
            &record.head,
            &name,
            Some(self.check),
            &record.posting(),
        )?;
        Ok(())
    }

    fn not_offered(&self) -> String {
        not_offered(&self.pull.head_ref, &self.record.head)
    }
}

/// What a submit says whose word GitHub refused after its head was pushed.
fn not_offered(head_ref: &str, head: &str) -> String {
    format!(
        "{head_ref} was pushed at {} and is not offered, since GitHub refused sluice's record of \
         the submit on it; the same submit again offers it",
        Rev::new(head).short()
    )
}

/// A pull request's entry, for posting its outcome on its head.
#[derive(Clone)]
struct Entry {
    repo: Repo,
    number: u64,
    head: String,
}

pub struct Pulls {
    /// The repository: its default branch, its branches and its remotes'
    /// addresses, read with no process, and its remotes, reached under the
    /// retry policy every call to a remote runs under.
    refs: Arc<dyn RequestRefs>,
    /// Where intake's lock files are kept.
    locks: PathBuf,
    forge: Option<Arc<dyn Forge + Send + Sync>>,
    /// The pull requests the last intake read, by place.
    known: Mutex<BTreeMap<String, Known>>,
    /// Every pull request entry of the branches intake read, by id.
    entries: Mutex<BTreeMap<u64, Entry>>,
    /// What each pull request's state reads, as last posted, by number.
    shown: Mutex<BTreeMap<u64, Shown>>,
    /// Each branch's `pull_requests.log_lines`, as intake last read it.
    log_lines: Mutex<BTreeMap<String, Option<usize>>>,
    /// Each queued submission of a pull request whose word this process
    /// read, by branch and number, and whether a submit gave it.
    worded: Mutex<BTreeMap<(String, u64), bool>>,
    /// Each queued submission of a pull request that sat out of a landing, by
    /// branch and number, and why, until an intake settles it.
    out: Mutex<BTreeMap<(String, u64), SatOut>>,
    /// What the host keeps of its calls to GitHub, each branch's readings
    /// among them.
    kept: Kept,
    /// How often a branch's open pull requests are asked for while nothing
    /// on the host moves.
    discovery: chrono::TimeDelta,
    /// What GitHub last said of each pull request a wait on the host that
    /// takes it in follows, by number, and when, with its timeline once
    /// read; one another host takes in is read through the host's kept
    /// follows instead.
    seen: Mutex<BTreeMap<u64, Seen>>,
    /// The policies intake read, by revision, kept across its passes.
    policies: sluice_core::Policies,
    /// The default branch's policy as read at a revision, and that
    /// revision: the policy, no policy file, or the words it was
    /// refused with.
    default_policy: Mutex<Option<(Rev, std::result::Result<Option<Policy>, String>)>>,
    /// This host as its peers name it, and its lease.
    peer: sluice_core::Peer,
    /// Each cause the intake pass under way met, handed back by
    /// [`crate::PullRequests::intake`], printed by none of it, and whether
    /// it asked the forge for the branch's pull requests.
    causes: Mutex<Vec<crate::IntakeCause>>,
    asked: std::sync::atomic::AtomicBool,
    /// Each branch another host keeps on its remote and takes the pull
    /// requests of in, with that host where its records name one, as this
    /// process last found it, by its intake or by following a request
    /// into it.
    away: Mutex<BTreeMap<String, Option<String>>>,
    /// What this process's reader's documents last carried of the pull
    /// requests into each branch the host follows, by branch, read again
    /// only once the kept file or the mark moved.
    kept_across: Mutex<BTreeMap<String, KeptAcross>>,
    /// The repository's open pull requests as this process last listed
    /// them, by repository: one list that every branch reads its own from
    /// (`one-forge-read-per-repository-per-interval@b3b6757cea2d`).
    listings: Mutex<BTreeMap<String, Listing>>,
    /// The login of sluice's app on each repository, once asked: who a
    /// request that a submit opened is by.
    login: Mutex<BTreeMap<String, String>>,
    /// The repositories listed this pass: a pass lists each once at most.
    listed_this_pass: Mutex<std::collections::BTreeSet<String>>,
    /// The branches taken in this pass. A branch taken in again starts a
    /// new pass, as each `sluice step` of one branch does.
    taken_this_pass: Mutex<std::collections::BTreeSet<String>>,
}

/// A repository's open pull requests as one list of them answered: when
/// it was asked, every open pull request, and whether GitHub sent the
/// list afresh.
#[derive(Clone)]
struct Listing {
    at: DateTime<Utc>,
    pulls: Vec<Pull>,
    changed: bool,
}

impl Listing {
    /// The open pull requests into `base`, and whether they changed from
    /// what `kept` last read of them: a list GitHub answered unchanged
    /// changed none, and a changed one changed only the branches whose own
    /// requests moved.
    fn of(&self, base: &str, kept: &Readings) -> (Vec<Pull>, bool) {
        let pulls: Vec<Pull> = self
            .pulls
            .iter()
            .filter(|p| p.base == base)
            .cloned()
            .collect();
        let moved = pulls.len() != kept.requests.len()
            || pulls.iter().any(|p| {
                kept.requests.get(&p.number).is_none_or(|r| {
                    r.head != p.head || r.updated_at != p.updated_at || r.draft != p.draft
                })
            });
        (pulls, self.changed && moved)
    }
}

/// A branch's followed pull requests as a reader's document carries
/// them, and the kept file's modified time and the mark's commit they
/// were read at.
struct KeptAcross {
    modified: std::time::SystemTime,
    /// The host the branch's records named as keeping it.
    lead: Option<String>,
    across: Option<Across>,
}

/// What a binding of the pull request driver remembers of the requests it
/// follows: what GitHub last said of each and when, and what each state
/// reads as last shown. `sluice host` keeps it for each repository from one
/// wait's step to the next, so a wait asks GitHub of its request once in a
/// quarter of the interval, as one process's follow did.
#[derive(Clone, Debug, Default)]
pub struct Remembered {
    seen: BTreeMap<u64, Seen>,
    shown: BTreeMap<u64, Shown>,
}

impl Pulls {
    /// What this binding remembers of the requests it follows.
    pub fn remembered(&self) -> Remembered {
        Remembered {
            seen: self.seen.locked().clone(),
            shown: self.shown.locked().clone(),
        }
    }

    /// Follow on from what an earlier binding remembered.
    pub fn remember(&self, remembered: Remembered) {
        *self.seen.locked() = remembered.seen;
        *self.shown.locked() = remembered.shown;
    }
}

/// A pull request as a wait last read it from GitHub, and its timeline
/// once read, with its entry as this host's records held it then.
#[derive(Clone, Debug)]
struct Seen {
    at: DateTime<Utc>,
    pull: Option<Pull>,
    /// Whether an act after its submission was sent back brings it back,
    /// once asked.
    again: Option<bool>,
    entry: Held,
}

/// A pull request's entry in this host's records: the latest submission
/// of its place, by its number and state; `None` where it has none.
type Held = Option<(u64, State)>;

/// The entry `latest` is, as [`Seen`] keeps it.
fn entry_of(latest: Option<&Submission>) -> Held {
    latest.map(|e| (e.id, e.state))
}

/// A pull request's state: what sluice posts, and what a submit that
/// follows it prints.
#[derive(Clone, Debug, PartialEq, Eq)]
struct Shown {
    posting: Posting,
    lines: Vec<String>,
}

/// What intake makes of one pull request this round: what to post on it,
/// if anything, and what of it sluice could not read, if anything.
struct Considered {
    shown: Option<Shown>,
    failed: Option<anyhow::Error>,
}

impl From<Shown> for Considered {
    fn from(shown: Shown) -> Considered {
        Considered {
            shown: Some(shown),
            failed: None,
        }
    }
}

/// A branch with pull requests, read at its revision.
struct Target {
    remote: String,
    repo: Repo,
    conditions: Conditions,
    tip: Rev,
    /// Whether its records are on its remote.
    signed: bool,
}

/// Why a queued pull request sat out of the landing it was in. Another of its
/// act that sits out with it has no entry of its own.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum SatOut {
    /// It had no word: the next intake takes it out on that read, and asks
    /// no other whether it has one.
    Gone,
    /// GitHub has not said whether it had one, since then: each intake reads
    /// it again.
    Unread(DateTime<Utc>),
}

/// Why a "no" of GitHub's reads of one request alone is no answer.
const NOT_BY_THE_QUERY: &str = "GitHub refused the query that counts its approvals, and the reads \
                                of it alone count too few";

/// Whether this host takes a branch's pull requests in this pass.
enum Taking {
    /// It keeps the branch, and asks GitHub at once: a pass decides it only
    /// once it is due or the branch moved.
    Here,
    /// Another host keeps it, by its name, or none does yet.
    Elsewhere(Option<String>),
}

impl Pulls {
    /// Note a cause this intake pass met: what it asked and the words it
    /// was refused with.
    fn met(&self, asked: &str, said: String) {
        self.causes.locked().push(crate::IntakeCause {
            asked: asked.to_string(),
            said,
        });
    }

    /// The pull requests of the repository whose git directory is `dir` and
    /// whose common directory is `common`, read and posted on `forge`, and
    /// fetched as `identity` where it has one, each fetch and push under
    /// `retry`; each branch's open pull requests asked for every
    /// `discovery` while nothing on the host moves, and what was read of
    /// them kept in `kept`; `peer` is this host as its peers name it, with
    /// its lease.
    #[allow(clippy::too_many_arguments)]
    pub fn new(
        refs: Arc<dyn RequestRefs>,
        common: &Path,
        forge: Option<Arc<dyn Forge + Send + Sync>>,
        kept: Kept,
        discovery: Duration,
        peer: sluice_core::Peer,
    ) -> Pulls {
        Pulls {
            refs,
            locks: common.join("sluice").join(".intake"),
            forge,
            known: Mutex::default(),
            entries: Mutex::default(),
            shown: Mutex::default(),
            log_lines: Mutex::default(),
            worded: Mutex::default(),
            out: Mutex::default(),
            kept,
            discovery: chrono::TimeDelta::from_std(discovery).unwrap_or(chrono::TimeDelta::MAX),
            seen: Mutex::default(),
            policies: sluice_core::Policies::default(),
            default_policy: Mutex::default(),
            peer,
            causes: Mutex::default(),
            asked: std::sync::atomic::AtomicBool::new(false),
            away: Mutex::default(),
            kept_across: Mutex::default(),
            listings: Mutex::default(),
            login: Mutex::default(),
            listed_this_pass: Mutex::default(),
            taken_this_pass: Mutex::default(),
        }
    }

    /// Start a pass: the policies intake read and the last pass did not use
    /// are forgotten.
    pub fn next_pass(&self) {
        self.policies.next_pass();
        self.listed_this_pass.locked().clear();
        self.taken_this_pass.locked().clear();
    }

    fn forge(&self, branch: &str) -> Result<&dyn Forge> {
        let forge = self.forge.as_deref().map(|forge| forge as &dyn Forge);
        forge.ok_or_else(|| {
            anyhow!(
                "{branch} takes pull requests, which sluice reads and posts as its GitHub App, \
                 and this host's config has no [forge] table naming it: see the guide \
                 \"Protecting main on GitHub\""
            )
        })
    }

    fn pushed(&self, remote: &str) -> Result<Box<dyn ForgeRefs + '_>> {
        self.refs.remote(remote)
    }

    /// `branch`'s pull requests and where they are, at its revision as the
    /// host holds it, with no fetch; `None` for a branch that takes none.
    fn target(&self, s: &Sluice<'_>, branch: &str) -> Result<Option<Target>> {
        let Some(tip) = s.seams().branch.held(branch)? else {
            return Ok(None);
        };
        self.target_at(s, branch, tip)
    }

    /// `branch`'s pull requests and where they are, at `tip`; `None` for a
    /// branch that takes none there.
    fn target_at(&self, s: &Sluice<'_>, branch: &str, tip: Rev) -> Result<Option<Target>> {
        let Some(rules) = s.rules_in_force(branch, &tip)? else {
            return Ok(None);
        };
        let signed = rules.signed;
        let (Some(conditions), Some(remote)) = (rules.pull_requests, rules.remote) else {
            return Ok(None);
        };
        let url = self.refs.remote_url(&remote)?;
        let repo = Repo::from_url(&url).ok_or_else(|| {
            anyhow!(
                "{branch} takes pull requests, and its remote {remote} ({url}) is not on GitHub"
            )
        })?;
        Ok(Some(Target {
            remote,
            repo,
            conditions,
            tip,
            signed,
        }))
    }

    /// Whether this host takes `t`'s pull requests in this pass: where the
    /// branch's records are on its remote and this instance keeps it, it
    /// does; otherwise the host its records name as their lead does, or
    /// none yet. A branch whose records each host keeps is taken in by
    /// none: its policy is refused.
    fn takes(&self, s: &Sluice<'_>, t: &Target, branch: &str) -> Result<Taking> {
        if t.signed && s.keeps(branch)? {
            return Ok(Taking::Here);
        }
        let lead = match t.signed {
            true => s.lead_of(branch)?,
            false => None,
        };
        Ok(Taking::Elsewhere(lead))
    }

    /// Each open pull request's latest submission among `open`, past one
    /// this host handed over to the host that took the branch's pull
    /// requests in, which stands for no act on the pull request.
    fn latest_of(
        &self,
        s: &Sluice<'_>,
        branch: &str,
        open: &[String],
    ) -> Result<BTreeMap<String, Submission>> {
        let mut latest = s.latest_of(branch, open)?;
        latest.retain(|_, e| !handed_over(e));
        Ok(latest)
    }

    /// The file of intake's lock on `branch`, and its path.
    fn lock_file(&self, branch: &str) -> Result<(std::fs::File, PathBuf)> {
        std::fs::create_dir_all(&self.locks)?;
        let path = self.locks.join(format!("{}.lock", lock_name(branch)));
        let file = std::fs::OpenOptions::new()
            .create(true)
            .truncate(false)
            .write(true)
            .open(&path)
            .with_context(|| path.display().to_string())?;
        Ok((file, path))
    }

    /// Intake's lock on `branch`, or `None` when another process holds it:
    /// that process takes the branch's pull requests in this round.
    fn lock(&self, branch: &str) -> Result<Option<std::fs::File>> {
        let (file, path) = self.lock_file(branch)?;
        match file.try_lock() {
            Ok(()) => Ok(Some(file)),
            Err(std::fs::TryLockError::WouldBlock) => Ok(None),
            Err(std::fs::TryLockError::Error(e)) => Err(e).context(path.display().to_string()),
        }
    }

    /// Intake's lock on `branch`, waited for: a submit holds it while it
    /// changes its pull request, so no pass reads it halfway.
    fn wait_lock(&self, branch: &str) -> Result<std::fs::File> {
        let (file, path) = self.lock_file(branch)?;
        file.lock().context(path.display().to_string())?;
        Ok(file)
    }

    /// Read every pull request entry of `subs` for later calls this round.
    fn register(&self, repo: &Repo, subs: &[Submission]) {
        let mut entries = self.entries.locked();
        for s in subs {
            if let Some(n) = number(&s.from.worktree) {
                entries.insert(
                    s.id,
                    Entry {
                        repo: repo.clone(),
                        number: n,
                        head: s.head.0.clone(),
                    },
                );
            }
        }
    }

    /// Post `shown` on `head`, unless sluice's check there already reads
    /// it, as `r` keeps what it last posted or read there.
    fn show(
        &self,
        forge: &dyn Forge,
        repo: &Repo,
        number: u64,
        head: &str,
        shown: Shown,
        r: &mut Reading,
    ) -> Result<()> {
        post_check(forge, repo, head, SLUICE_CHECK, &shown.posting, r)?;
        self.shown.locked().insert(number, shown);
        Ok(())
    }

    /// Comment `body` on pull request `number` unless a comment tells
    /// notification `id` already: one `r` keeps as said, or one its
    /// comments hold.
    fn comment_once(
        &self,
        forge: &dyn Forge,
        repo: &Repo,
        number: u64,
        id: &str,
        body: &str,
        r: &mut Reading,
    ) -> Result<()> {
        if r.said.iter().any(|s| s == id) {
            return Ok(());
        }
        let m = delivered_marker(id);
        let comments = forge.comment_list(repo, number)?;
        if comments.iter().any(|c| c.body.contains(&m)) {
            r.said.push(id.to_string());
            return Ok(());
        }
        // A pull request sent back is pointed at its report.
        let report = comments
            .iter()
            .find(|c| c.body.starts_with("<!-- sluice-report: "))
            .map(|c| c.url.clone())
            .filter(|u| !u.is_empty())
            .unwrap_or_else(|| format!("https://github.com/{repo}/pull/{number}/checks"));
        forge.comment(
            repo,
            number,
            &format!("{m}\n{body}\n\nEvery check of the combination: [sluice's report]({report})."),
        )?;
        r.said.push(id.to_string());
        Ok(())
    }

    /// `repo`'s open pull requests: asked of `forge` where `ask` and this
    /// pass has not listed it yet, kept as the repository's last asking;
    /// else the list this pass took, or none.
    fn listing(
        &self,
        forge: &dyn Forge,
        repo: &Repo,
        now: DateTime<Utc>,
        ask: bool,
    ) -> Result<Option<Listing>> {
        let key = repo.to_string();
        if self.listed_this_pass.locked().contains(&key) {
            return Ok(self.listings.locked().get(&key).cloned());
        }
        if !ask {
            return Ok(None);
        }
        self.asked.store(true, std::sync::atomic::Ordering::SeqCst);
        let listed = forge.listed(repo)?;
        let listing = Listing {
            at: now,
            pulls: listed.pulls,
            changed: listed.changed,
        };
        self.kept.keep_listed(repo, now)?;
        self.listed_this_pass.locked().insert(key.clone());
        self.listings.locked().insert(key, listing.clone());
        Ok(Some(listing))
    }

    /// One intake pass over `branch`, reading the branch once: nothing
    /// asked of GitHub unless the host's interval has passed since any
    /// process on the host asked, a submit on the host moved one of its
    /// pull requests, or the branch as the host holds it or its records
    /// moved since. Whether any did is read with no fetch; the branch is
    /// fetched only once one did.
    fn take_in(&self, s: &Sluice<'_>, clock: &dyn Clock, branch: &str) -> Result<bool> {
        let Some(held) = self.target(s, branch)? else {
            return Ok(false);
        };
        let forge = &Acting {
            forge: self.forge(branch)?,
            sluice: s,
            branch,
        };
        // Another process of the host takes this pass; intake's one lock
        // and the records' one lead make one taker.
        let Some(_lock) = self.lock(branch)? else {
            return Ok(true);
        };
        self.log_lines
            .locked()
            .insert(branch.to_string(), held.conditions.log_lines);
        // A branch taken in a second time is in a new pass, which lists
        // its repository afresh.
        if !self.taken_this_pass.locked().insert(branch.to_string()) {
            self.listed_this_pass.locked().clear();
            let mut taken = self.taken_this_pass.locked();
            taken.clear();
            taken.insert(branch.to_string());
        }
        let now = clock.now();
        let kept = self.kept.readings(&held.repo, branch);
        let records = s.seams().state.read_held(branch)?;
        let version = records.version;
        // The repository's one list, asked at the host's interval by any
        // process of it, or at once after a move on the host; a list this
        // process holds that is newer than the branch's last reading is
        // read with nothing asked
        // (`one-forge-read-per-repository-per-interval@b3b6757cea2d`).
        let key = held.repo.to_string();
        let newer = self
            .listings
            .locked()
            .get(&key)
            .filter(|l| kept.asked.is_none_or(|a| l.at > a))
            .cloned();
        let interval = self
            .kept
            .listed(&held.repo)
            .is_none_or(|a| now - a >= self.discovery);
        let due = interval
            || self.kept.moved_since(&held.repo, branch, kept.asked)
            || (kept.asked.is_none() && newer.is_none());
        // Whether the branch as held, and its records, stand as at the last
        // asking.
        let still =
            kept.tip.as_deref() == Some(held.tip.0.as_str()) && kept.version == Some(version);
        if !due && still && newer.is_none() {
            // A notification of this round finds its pull request.
            let line = Line::load(branch, records)?;
            let subs: Vec<Submission> = line.subs.into_values().collect();
            self.register(&held.repo, &subs);
            return Ok(true);
        }
        // The branch where it is kept, as the last ask of its remote
        // fetched it, and its pull requests as its revision there names
        // them; a pull request taken in fetches its own head.
        let Some(tip) = s.seams().branch.held(branch)? else {
            return Ok(false);
        };
        let t = match tip == held.tip {
            true => held,
            false => match self.target_at(s, branch, tip)? {
                Some(t) => t,
                None => return Ok(false),
            },
        };
        let pushed = self.pushed(&t.remote)?;
        // Whether this host keeps the branch, before anything is asked of
        // GitHub; one that does not asks nothing and withdraws nothing. One
        // that does asks at once, the pass being due or the branch moved.
        match self.takes(s, &t, branch)? {
            Taking::Here => {}
            Taking::Elsewhere(host) => {
                match t.signed {
                    true => self.away.locked().insert(branch.to_string(), host),
                    false => self.away.locked().remove(branch),
                };
                self.register(&t.repo, &s.status(branch)?.submissions);
                return Ok(true);
            }
        }
        self.away.locked().remove(branch);
        let at_tip = kept.tip.as_deref() == Some(t.tip.0.as_str());
        let still = at_tip && kept.version == Some(version);
        let listing = self.listing(forge, &t.repo, now, due || !still)?;
        let Some(listing) = listing.or(newer) else {
            return Ok(true);
        };
        // The branch's readings are of the list it read, as of its asking.
        let asked = listing.at;
        let (pulls, changed) = listing.of(branch, &kept);
        let mut status = s.status(branch)?;
        self.register(&t.repo, &status.submissions);
        let mut names = names(&status.submissions);

        // A submitted pull request closed, back in draft or on another head
        // leaves the queue. One that left the open list because the branch
        // holds its head, as another queue's landing leaves it and GitHub
        // reads as merged, has landed: it is never withdrawn, and the round
        // finds it landed. Where the branch as last fetched lacks its head,
        // the withdrawal is an act: it asks the remote, and reads the branch
        // as that ask brought it.
        let mut withdrew = false;
        for sub in &status.submissions {
            let Some(n) = number(&sub.from.worktree) else {
                continue;
            };
            if sub.state.is_out() || sub.state == State::Landing {
                continue;
            }
            let gone = match pulls.iter().find(|p| p.number == n) {
                None => !holds_now(s, branch, &t.tip, &sub.head)?,
                Some(p) => p.draft || p.head != sub.head.0,
            };
            if gone {
                // Landing already: it lands, and the next round finds it so.
                let _ = s.withdraw_on(
                    &sub.branch,
                    sub.id,
                    &Requester::Session(sub.from.agent.clone()),
                )?;
                withdrew = true;
            }
        }
        if withdrew {
            status = s.status(branch)?;
        }
        let mut log = Line::read_log(&s.seams().state.read(branch)?)?;
        // Each open pull request's latest submission, finished or not: a
        // head that landed is never submitted again.
        let open: Vec<String> = pulls
            .iter()
            .filter(|p| p.from_repo(&t.repo))
            .map(|p| place(p.number))
            .collect();
        let mut latest = self.latest_of(s, branch, &open)?;
        let ours: Vec<&Pull> = pulls.iter().filter(|p| p.from_repo(&t.repo)).collect();
        for p in &ours {
            let mut known = self.known.locked();
            let landed_on = known
                .get(&place(p.number))
                .filter(|k| k.pull.head == p.head)
                .and_then(|k| k.landed_on);
            known.insert(
                place(p.number),
                Known {
                    remote: t.remote.clone(),
                    pull: (*p).clone(),
                    by: None,
                    landed_on,
                },
            );
        }
        // What was read of each while it stands, else what is read of it
        // this pass.
        let work: std::cell::RefCell<BTreeMap<u64, Reading>> = std::cell::RefCell::new(
            ours.iter()
                .map(|p| {
                    let r = standing(&kept, p, latest.get(&place(p.number)), at_tip, still);
                    (p.number, r)
                })
                .collect(),
        );
        // One query reads every open pull request whole, when their list
        // changed, while one out of draft waits on its conditions or for a
        // word, or when one has nothing kept; a draft is read by the list
        // alone.
        let asks = ours.iter().any(|p| {
            !p.draft
                && (changed
                    || !kept.requests.contains_key(&p.number)
                    || waits(p, latest.get(&place(p.number)), &work.borrow()[&p.number])
                    || self.unread_word(&t, p, &latest, &work.borrow()[&p.number]))
        });
        if asks {
            match forge.requests(&t.repo, branch) {
                Ok(read) => {
                    let mut work = work.borrow_mut();
                    for q in &read {
                        if let Some(r) = work.get_mut(&q.pull.number) {
                            read_whole(r, q);
                            if let Lists::Refused(why) = &q.lists {
                                self.met(
                                    &place(q.pull.number),
                                    format!(
                                        "GitHub refused the rest of its checks and reviews, so \
                                         it is read alone this pass: {why}"
                                    ),
                                );
                            }
                        }
                    }
                }
                // GraphQL's allowance spent: the round passes the forge's
                // part by, and the next discovery asks again.
                Err(e) if retry::limited(&e).is_some() => {
                    self.keep_readings(s, &t, branch, asked, &open, work.into_inner())?;
                    return Err(e);
                }
                // Refused otherwise: each is read alone this pass.
                Err(e) => self.met(
                    &format!("{branch}'s pull requests"),
                    format!(
                        "GitHub refused the query that reads them whole, so each is read \
                         alone this pass: {e:#}"
                    ),
                ),
            }
        }
        // A queued request whose word is gone leaves the queue: once for each
        // submission this process did not queue, as one that an older sluice
        // queued with no word, whenever its reviews were read, and where it
        // sat out of a landing, by what was read there.
        let mut gone = false;
        let live: BTreeSet<u64> = status
            .submissions
            .iter()
            .filter(|e| !e.state.is_out())
            .map(|e| e.id)
            .collect();
        self.out
            .locked()
            .retain(|(of, id), _| of != branch || live.contains(id));
        for p in ours.iter().filter(|p| !p.draft) {
            let live = latest.get(&place(p.number)).filter(|e| queued_at(e, p));
            let Some(sub) = live else { continue };
            let mut work = work.borrow_mut();
            let r = work
                .get_mut(&p.number)
                .expect("a reading of each open request");
            let key = (branch.to_string(), sub.id);
            let known = self.worded.locked().contains_key(&key);
            let sat_out = self.out.locked().get(&key).copied();
            let read = match sat_out {
                Some(SatOut::Gone) => Ok(false),
                _ if r.moved => continue,
                None if known && r.lists.is_none() => continue,
                _ => self.word_stands(s, forge, &t, &*pushed, sub, p, r),
            };
            // Its query refused, GitHub's reads of one request may count fewer
            // approvals than the query does, so their "no" takes nothing out.
            let read = match read {
                Ok(false) if sat_out != Some(SatOut::Gone) && r.lists.is_none() => {
                    Err(anyhow!(NOT_BY_THE_QUERY))
                }
                read => read,
            };
            if read.is_ok() {
                self.out.locked().remove(&key);
            }
            match read {
                Ok(true) => {}
                Ok(false) => {
                    let own = Requester::Session(sub.from.agent.clone());
                    // Landing already: it lands, and the next round finds it so.
                    let left = s.withdraw_on(branch, sub.id, &own)?;
                    gone |= left.is_ok();
                    r.missing = None;
                    r.judged = None;
                }
                Err(e) => self.met(
                    &place(p.number),
                    format!("whether its word stands is not known: {e:#}"),
                ),
            }
        }
        if gone {
            status = s.status(branch)?;
            log = Line::read_log(&s.seams().state.read(branch)?)?;
            latest = self.latest_of(s, branch, &open)?;
        }
        // A group is taken whole, before any of it is considered alone.
        let groups = self.take_groups(s, forge, &t, &*pushed, branch, &ours, &latest, &log, &work);
        let Groups {
            taken,
            bound,
            mut unread,
        } = match groups {
            Ok(g) => g,
            Err(e) => {
                self.keep_readings(s, &t, branch, asked, &open, work.into_inner())?;
                return Err(e);
            }
        };
        if taken {
            status = s.status(branch)?;
            self.register(&t.repo, &status.submissions);
            names = self::names(&status.submissions);
            latest = self.latest_of(s, branch, &open)?;
        }
        for p in ours {
            // What sluice reads of one pull request, or cannot, decides
            // that pull request alone; the next round reads it again.
            let step = || -> Result<Option<anyhow::Error>> {
                let mut work = work.borrow_mut();
                let r = work
                    .get_mut(&p.number)
                    .expect("a reading of each open request");
                left_for_the_next(r)?;
                let c = self.consider(
                    s,
                    forge,
                    &t,
                    &*pushed,
                    branch,
                    p,
                    latest.get(&place(p.number)),
                    bound.get(&p.number),
                    &status,
                    &log,
                    &names,
                    r,
                )?;
                if let Some(shown) = c.shown {
                    let report = match latest.get(&place(p.number)) {
                        Some(e) if e.head.0 == p.head => s.verdict_of(branch, e.id)?,
                        _ => None,
                    };
                    self.before_making(&t.repo, branch, p.number, report.as_ref(), r)?;
                    self.show_report(
                        forge,
                        &t.repo,
                        p.number,
                        &p.head,
                        t.conditions.log_lines,
                        &names,
                        shown,
                        report.as_ref(),
                        r,
                    )?;
                }
                Ok(c.failed)
            };
            // One of a group that could not be read is not considered
            // alone; the rest of its group waits for it.
            let stepped = match unread.remove(&p.number) {
                Some(e) => Ok(Some(e)),
                None => step(),
            };
            match stepped {
                Ok(None) => {}
                Ok(Some(e)) | Err(e) => self.met(&place(p.number), format!("{e:#}")),
            }
        }
        self.keep_readings(s, &t, branch, asked, &open, work.into_inner())?;
        Ok(true)
    }

    /// After a round of `branch`, each pull request a submit opened whose
    /// submission the round sent back, failed or in conflict, marked a
    /// draft and shown held for the next submit, as the next intake would
    /// show it, before any follower reads the pass. What the round sent
    /// back is told by the entry the host keeps of each request, which this
    /// pass's intake wrote, against its submission now; the request is the
    /// one intake last listed, at that submission's head. Nothing is asked
    /// of GitHub: no list, no query and no read of one request, its
    /// timeline but where the host keeps none, so a round that sent nothing
    /// back costs nothing. Its outcome and comment are the round's
    /// delivery's, and a request opened by hand, which no submit holds,
    /// keeps them as they are posted. When the request was last asked for,
    /// at which revision and which version of the records, stands, so the
    /// next intake asks as it would have.
    fn settle_in(&self, s: &Sluice<'_>, branch: &str) -> Result<()> {
        if self.away.locked().contains_key(branch) {
            return Ok(());
        }
        let Some(t) = self.target(s, branch)? else {
            return Ok(());
        };
        let Some(_lock) = self.lock(branch)? else {
            return Ok(());
        };
        let kept = self.kept.readings(&t.repo, branch);
        let queued: Vec<(u64, u64)> = kept
            .requests
            .iter()
            .filter_map(|(n, r)| {
                let (id, word) = r.entry.as_ref()?;
                let out = [
                    State::Landed,
                    State::Withdrawn,
                    State::Failed,
                    State::Conflict,
                ]
                .iter()
                .any(|x| x.word() == word);
                (!out).then_some((*n, *id))
            })
            .collect();
        if queued.is_empty() {
            return Ok(());
        }
        let places: Vec<String> = queued.iter().map(|(n, _)| place(*n)).collect();
        let latest = self.latest_of(s, branch, &places)?;
        let mut sent_back: Vec<(Pull, Submission)> = Vec::new();
        for (n, id) in &queued {
            let Some(e) = latest.get(&place(*n)) else {
                continue;
            };
            if e.id != *id || !matches!(e.state, State::Failed | State::Conflict) {
                continue;
            }
            let pull = self.known.locked().get(&place(*n)).map(|k| k.pull.clone());
            if let Some(p) = pull.filter(|p| p.head == e.head.0) {
                sent_back.push((p, e.clone()));
            }
        }
        if sent_back.is_empty() {
            return Ok(());
        }
        let forge = &Acting {
            forge: self.forge(branch)?,
            sluice: s,
            branch,
        };
        let status = s.status(branch)?;
        let log = Line::read_log(&s.seams().state.read(branch)?)?;
        let names = names(&status.submissions);
        let mut read: BTreeMap<u64, Reading> = BTreeMap::new();
        for (p, e) in &sent_back {
            let mut r = kept.requests.get(&p.number).cloned().unwrap_or_default();
            // A request opened by hand is no draft of sluice's, and one that a
            // submit marked ready since is offered again.
            let mut taken_again = || -> Result<bool> {
                if !self.opened_by_sluice(forge, &t.repo, p)? {
                    return Ok(true);
                }
                let readied = match r.readied.take() {
                    Some(readied) => readied,
                    None => forge
                        .timeline(&t.repo, p.number)
                        .with_context(|| format!("reading {}'s timeline", place(p.number)))?
                        .readied_by_app(),
                };
                let again = readied_since(&readied, acts_from(&log, e));
                r.readied = Some(readied);
                Ok(again)
            };
            match taken_again() {
                Ok(false) => {}
                Ok(true) => continue,
                Err(e) => {
                    self.met(&place(p.number), format!("{e:#}"));
                    continue;
                }
            }
            if !p.draft {
                match forge.set_draft(&t.repo, p.number, true) {
                    Ok(()) => r.draft = true,
                    Err(e) => self.met(
                        &place(p.number),
                        format!(
                            "it waits for the next submit, and GitHub would not mark it a draft: \
                             {e:#}"
                        ),
                    ),
                }
            }
            let queue = queue_at(&self.peer.name, Some(e), &status);
            let way = Way {
                branch,
                from: &p.head_ref,
                ours: true,
                landed_on: self.landed_on(p),
                left: Some(Why::SentBack),
                taken_back: None,
            };
            let shown = waiting(&way, &[NEXT_SUBMIT.to_string()], None, queue);
            let report = s.verdict_of(branch, e.id)?;
            let showed = self.show_report(
                forge,
                &t.repo,
                p.number,
                &p.head,
                t.conditions.log_lines,
                &names,
                shown,
                report.as_ref(),
                &mut r,
            );
            if let Err(e) = showed {
                self.met(&place(p.number), format!("{e:#}"));
            }
            r.entry = entry(Some(e));
            read.insert(p.number, r);
        }
        if read.is_empty() {
            return Ok(());
        }
        self.kept.change_readings(&t.repo, branch, |kept| {
            kept.requests.extend(read);
        })
    }

    /// Keep what this pass asked and read of `branch`'s pull requests: when
    /// it asked, at the branch's revision and its records' version as they
    /// stand once intake wrote, so its own submissions and withdrawals are
    /// no move; each open request's reading, with its entry as it stands
    /// now; and nothing of a request no longer open. A request this host's
    /// records hold at its head is followed no longer.
    fn keep_readings(
        &self,
        s: &Sluice<'_>,
        t: &Target,
        branch: &str,
        asked: DateTime<Utc>,
        open: &[String],
        mut work: BTreeMap<u64, Reading>,
    ) -> Result<()> {
        let latest = self.latest_of(s, branch, open)?;
        for (n, r) in &mut work {
            r.entry = entry(latest.get(&place(*n)));
        }
        let here: Vec<u64> = work
            .iter()
            .filter(|(n, r)| latest.get(&place(**n)).is_some_and(|e| e.head.0 == r.head))
            .map(|(n, _)| *n)
            .collect();
        self.unfollow(&t.repo, branch, &here);
        let version = s.seams().state.read(branch)?.version;
        self.kept.change_readings(&t.repo, branch, |kept| {
            kept.asked = Some(asked);
            kept.tip = Some(t.tip.0.clone());
            kept.version = Some(version);
            kept.requests = work;
        })
    }

    /// Before `view` is shown on pull request `number` of `branch`, where
    /// that makes a check `r` holds none of: the host's kept reading of its
    /// head is let go, and whether it was is returned. What is made is kept
    /// only once the round or the delivery ends, so one that ends before
    /// then leaves the host with no reading of the head: the next reads back
    /// what GitHub holds and makes no name again
    /// (`a-forge-write-that-makes-something-is-read-back-before-it-is-made-again`).
    /// It takes the readings' lock, so no caller holds it.
    fn before_making(
        &self,
        repo: &Repo,
        branch: &str,
        number: u64,
        view: Option<&VerdictView>,
        r: &Reading,
    ) -> Result<bool> {
        let makes = view.is_some_and(|v| {
            v.rows.iter().any(|row| {
                let name = super::forge::check_name(&row.task, row.system.as_deref());
                !render::passed(row) && !r.posted.contains_key(&name)
            })
        });
        if !makes || r.posted_on.is_none() {
            return Ok(false);
        }
        self.kept.change_readings(repo, branch, |kept| {
            if let Some(k) = kept.requests.get_mut(&number) {
                k.posted_on = None;
            }
        })?;
        Ok(true)
    }

    /// Post what pull request `p` shows of its submission: its `sluice`
    /// check, with the report as its text once a result touches it; the
    /// report as one comment in its conversation, edited in place; and a
    /// check for each required check that ended without a pass.
    #[allow(clippy::too_many_arguments)]
    fn show_report(
        &self,
        forge: &dyn Forge,
        repo: &Repo,
        number: u64,
        head: &str,
        log_lines: Option<usize>,
        names: &BTreeMap<u64, String>,
        mut shown: Shown,
        report: Option<&VerdictView>,
        r: &mut Reading,
    ) -> Result<()> {
        let Some(view) = report.filter(|v| render::has_report(v)) else {
            return self.show(forge, repo, number, head, shown, r);
        };
        // Settings that do not read name no secret to take out, so the
        // report then says where the output is kept and posts none of it.
        let scrub = log_lines.and_then(|_| crate::scrub::Scrub::here().ok());
        let log_lines = log_lines.filter(|_| scrub.is_some());
        let scrub = scrub.unwrap_or_else(crate::scrub::Scrub::shapes);
        let read_log = |at: &str| std::fs::read_to_string(at).ok();
        let cx = render::Context {
            names,
            repo_url: format!("https://github.com/{repo}"),
            log_lines,
            read_log: &read_log,
            scrub: &scrub,
        };
        let text = render::report(view, &cx);
        shown.posting.text = Some(text.clone());
        self.show(forge, repo, number, head, shown, r)?;

        // The comment: by the id the host keeps, else found by its marker,
        // created at the first result, edited after, never posted twice,
        // and edited only when what it says changed.
        let said = digest(&text);
        let mine = match r.report {
            Some(id) => Some((id, r.report_said.clone())),
            None => {
                let marker = render::marker(&view.branch);
                forge
                    .comment_list(repo, number)?
                    .into_iter()
                    .find(|c| c.body.starts_with(&marker))
                    .map(|c| (c.id, Some(digest(&c.body))))
            }
        };
        match mine {
            Some((id, before)) => {
                if before.as_deref() != Some(said.as_str()) {
                    if let Err(e) = forge.edit_comment(repo, id, &text) {
                        // Gone, perhaps: found again by its marker next time.
                        r.report = None;
                        return Err(e);
                    }
                }
                r.report = Some(id);
                r.report_said = Some(said);
            }
            None if view.standing != Stands::FormedAgain => {
                r.report = Some(forge.comment(repo, number, &text)?);
                r.report_said = Some(said);
            }
            None => {}
        }

        // A landing beside had no check run or replayed on its head, so
        // nothing is posted for one.
        if matches!(view.standing, Stands::Landed { beside: true, .. }) {
            return Ok(());
        }

        self.show_rows(forge, repo, head, view, &cx, r)
    }

    /// Post a check for each of `view`'s required checks that ended without
    /// a pass, and bring those already on `head` up to date: the calls
    /// follow what failed, never how many tasks the gate has
    /// (`a-pull-request-shows-one-check-and-one-for-each-that-ended-without-a-pass`).
    fn show_rows(
        &self,
        forge: &dyn Forge,
        repo: &Repo,
        head: &str,
        view: &VerdictView,
        cx: &render::Context,
        r: &mut Reading,
    ) -> Result<()> {
        let rows: BTreeMap<String, &Row> = view
            .rows
            .iter()
            .map(|row| {
                (
                    super::forge::check_name(&row.task, row.system.as_deref()),
                    row,
                )
            })
            .collect();
        // Only a sluice that posted a check for each task left one open, and
        // it may have sent "formed again" to one GitHub keeps completed. What
        // GitHub holds is read once, so none that is completed gets a call.
        let open = |p: &Posted| matches!(p.posting.status, Status::Queued | Status::InProgress);
        let unsure = rows
            .iter()
            .any(|(name, row)| render::passed(row) && r.posted.get(name).is_some_and(open));
        if unsure {
            for p in forge.posted_all(repo, head)? {
                if p.name != SLUICE_CHECK {
                    r.posted.insert(p.name.clone(), p);
                }
            }
        }
        for (name, row) in &rows {
            // A pass is posted only over a check that says otherwise.
            let says_otherwise = r
                .posted
                .get(name)
                .is_some_and(|p| p.posting.status != Status::Success);
            if !render::passed(row) || says_otherwise {
                post_check(forge, repo, head, name, &render::row_check(row, cx), r)?;
            }
        }
        // A posted failure with no result in this candidate is of one that
        // formed again. GitHub takes no completed check back to waiting, so
        // it stays a failure and says so, naming nothing of the old one.
        let stale: Vec<String> = r
            .posted
            .iter()
            .filter(|(name, p)| {
                *name != SLUICE_CHECK
                    && p.posting.status == Status::Failure
                    && !rows.contains_key(*name)
            })
            .map(|(name, _)| name.clone())
            .collect();
        for name in stale {
            post_check(forge, repo, head, &name, &render::formed_again(), r)?;
        }
        Ok(())
    }

    /// Where pull request `p` stands this round, submitting it if it is
    /// ready; with the failure to fetch its head, if it could not be.
    #[allow(clippy::too_many_arguments)]
    fn consider(
        &self,
        s: &Sluice<'_>,
        forge: &dyn Forge,
        t: &Target,
        pushed: &dyn ForgeRefs,
        branch: &str,
        p: &Pull,
        latest: Option<&Submission>,
        group: Option<&Bound>,
        status: &sluice_core::Status,
        log: &[sluice_core::records::LogLine],
        names: &BTreeMap<u64, String>,
        r: &mut Reading,
    ) -> Result<Considered> {
        let here = place(p.number);
        // Its queue on this host, as sluice's check on its head carries it,
        // from its submission at that head, if any.
        let at = latest.filter(|e| e.head.0 == p.head);
        let queue = || queue_at(&self.peer.name, at, status);
        match at.map(|e| (e, e.state)) {
            Some((e, State::Landed)) => {
                return Ok(outcome_shown(branch, &Outcome::of(e)?, names, queue()).into())
            }
            Some((_, State::Withdrawn | State::Failed | State::Conflict)) | None => {}
            // Its outcome's comment names the ways back, whichever they are.
            Some((e, _)) => {
                let _ = self.lands_on(s, pushed, p);
                return Ok(match self.unanswered(branch, e, status) {
                    Some((since, of)) => unanswered_shown(since, of, queue()),
                    None => queue_shown(branch, e, status, names, queue()),
                }
                .into());
            }
        }
        // No round submits it, in anybody's name, before its head has a
        // word, whoever opened it
        // (`sluice-submits-in-a-submitters-name-only-on-that-submitters-act@b495bd37f45c`).
        let judged = self.judge(s, forge, t, pushed, branch, p, latest, log, r)?;
        let mut way = Way {
            branch,
            from: &p.head_ref,
            ours: judged.held,
            landed_on: self.landed_on(p),
            left: judged.left,
            taken_back: judged.taken_back.as_deref(),
        };
        // Its draft shows the hold, and is not the hold: one GitHub
        // refuses holds it all the same, and the next pass tries again.
        if judged.held && !p.draft {
            if let Err(e) = forge.set_draft(&t.repo, p.number, true) {
                self.met(
                    &place(p.number),
                    format!(
                        "it waits for the next submit, and GitHub would not mark it a draft: {e:#}"
                    ),
                );
            }
        }
        if let Some(e) = at.filter(|e| e.state != State::Withdrawn && !judged.back) {
            let outcome = Outcome::of(e)?;
            way.ours = judged.held || self.opened_by_sluice(forge, &t.repo, p)?;
            if let Some(body) = comment(&way, &outcome, names) {
                let id = format!("{}:{}", e.id, e.state.word());
                self.comment_once(forge, &t.repo, p.number, &id, &body, r)?;
            }
            if !judged.held {
                return Ok(outcome_shown(branch, &outcome, names, queue()).into());
            }
        }
        // Waiting: what is missing, and where it would land now. One of a
        // group waits for its group whole, and is taken only with it.
        let missing = match group {
            Some(g) if !judged.held => g.missing.clone(),
            _ => judged.missing.clone(),
        };
        // A waiting pull request needs its head only for its forecast, and
        // is shown waiting without one; one missing nothing is not
        // submitted, and nothing new is posted on it.
        if let Err(e) = self.fetch_head(pushed, p) {
            return Ok(Considered {
                shown: (p.draft || !missing.is_empty() || group.is_some()).then(|| match group {
                    Some(g) => waiting_in_group(&way, &missing, g, None, queue()),
                    None => waiting(&way, &missing, None, queue()),
                }),
                failed: Some(e),
            });
        }
        if missing.is_empty() && group.is_none() {
            // Its submission is in the name of who offered it, at the
            // priority they named; its landing names the request's work by
            // its title.
            let word = judged
                .word
                .ok_or_else(|| anyhow!("{here} lacks nothing and has no word"))?;
            self.offered_by(p, &word);
            let submit = word.submit;
            let accepted = s.submit(&SubmitRequest {
                head: SubmitHead::Worktree(place(p.number)),
                branch: branch.into(),
                after: Vec::new(),
                priority: word.priority,
                subject: Some(p.title.clone()),
                trace: None,
                // A pull request's submission carries no drive, as it carries no
                // trace context, and stays on the host's drive `local`.
                drive: None,
            })?;
            return Ok(Considered::from(match accepted {
                Ok(a) => {
                    self.queued_by(branch, a.id, submit);
                    self.entries.locked().insert(
                        a.id,
                        Entry {
                            repo: t.repo.clone(),
                            number: p.number,
                            head: p.head.clone(),
                        },
                    );
                    // Ahead of it, each with its pull request: one this
                    // pass took in is in no status read before it, and is
                    // found among the entries it registered.
                    let pull_of = |i: u64| {
                        status
                            .submissions
                            .iter()
                            .find(|x| x.id == i)
                            .map(|x| number(&x.from.worktree))
                            .unwrap_or_else(|| self.entries.locked().get(&i).map(|e| e.number))
                    };
                    let ahead: Vec<Ahead> = a
                        .ahead
                        .iter()
                        .map(|i| Ahead {
                            submission: *i,
                            pull_request: pull_of(*i),
                        })
                        .collect();
                    let named: Vec<String> = ahead
                        .iter()
                        .map(|x| match (names.get(&x.submission), x.pull_request) {
                            (None, Some(n)) => format!("#{n}"),
                            _ => name(x.submission, names),
                        })
                        .collect();
                    let queue = Queue {
                        host: self.peer.name.clone(),
                        taken_in: true,
                        submission: Some(a.id),
                        state: Some(State::Queued.word().to_string()),
                        ahead,
                        waits_for: Vec::new(),
                    };
                    queued(branch, &named, queue)
                }
                Err(refused) => waiting(
                    &way,
                    &[format!("refused: {}", refusal_word(&refused))],
                    None,
                    queue(),
                ),
            }));
        }
        // What was forecast stands while the branch, its records and the
        // request do.
        if let Some(forecast) = r.forecast.clone() {
            return Ok(match group {
                Some(g) => waiting_in_group(&way, &missing, g, Some(forecast), queue()),
                None => waiting(&way, &missing, Some(forecast), queue()),
            }
            .into());
        }
        let forecast = match s
            .forecast(&place(p.number), branch, &[])?
            .map(|f| f.forecast)
        {
            Ok(Forecast::Clear) => {
                let ahead: Vec<String> = status
                    .submissions
                    .iter()
                    .filter(|x| !x.state.is_out() && x.from.worktree != here)
                    .map(|x| name(x.id, names))
                    .collect();
                if ahead.is_empty() {
                    format!("forecast: merges onto {branch} without conflict")
                } else {
                    format!(
                        "forecast: merges without conflict behind {}",
                        ahead.join(", ")
                    )
                }
            }
            Ok(Forecast::Conflict { paths, with }) => {
                let with: Vec<String> = with.iter().map(|c| name_of(c.id, &c.from)).collect();
                let with = if with.is_empty() {
                    branch.to_string()
                } else {
                    with.join(", ")
                };
                format!("forecast: conflicts with {with} in {}", paths.join(", "))
            }
            Err(refused) => format!("forecast: none, {}", refusal_word(&refused)),
        };
        r.forecast = Some(forecast.clone());
        Ok(match group {
            Some(g) => waiting_in_group(&way, &missing, g, Some(forecast), queue()),
            None => waiting(&way, &missing, Some(forecast), queue()),
        }
        .into())
    }

    /// Whether sluice's app opened pull request `p`, which says that a
    /// submit did; nothing in its description says it.
    fn opened_by_sluice(&self, forge: &dyn Forge, repo: &Repo, p: &Pull) -> Result<bool> {
        let kept = self.login.locked().get(&repo.to_string()).cloned();
        let login = match kept {
            Some(login) => login,
            None => {
                let login = forge.login(repo)?;
                self.login.locked().insert(repo.to_string(), login.clone());
                login
            }
        };
        Ok(p.author == login)
    }

    /// Whether `p` is from a branch that sluice lands on, as a bolt's is:
    /// that branch's policy at the request's head names it. Its head is
    /// fetched where it is not here.
    fn lands_on(&self, s: &Sluice<'_>, pushed: &dyn ForgeRefs, p: &Pull) -> Result<bool> {
        let here = place(p.number);
        let known = self.known.locked().get(&here).and_then(|k| k.landed_on);
        if let Some(landed_on) = known {
            return Ok(landed_on);
        }
        let head = self.fetch_head(pushed, p)?;
        let landed_on = s.rules_in_force(&p.head_ref, &head)?.is_some();
        if let Some(k) = self.known.locked().get_mut(&here) {
            k.landed_on = Some(landed_on);
        }
        Ok(landed_on)
    }

    /// [`Pulls::lands_on`] as this process last read it; not, where it did
    /// not.
    fn landed_on(&self, p: &Pull) -> bool {
        let known = self.known.locked();
        let k = known.get(&place(p.number));
        k.is_some_and(|k| k.landed_on == Some(true))
    }

    /// Whether this process is yet to read the word of `p`, which the queue
    /// holds at its head, and what it kept, `r`, does not say it; or could not
    /// read it when `p` was to land.
    fn unread_word(
        &self,
        t: &Target,
        p: &Pull,
        latest: &BTreeMap<String, Submission>,
        r: &Reading,
    ) -> bool {
        let live = latest.get(&place(p.number)).filter(|e| queued_at(e, p));
        live.is_some_and(|e| {
            let key = (e.branch.clone(), e.id);
            if matches!(self.out.locked().get(&key), Some(SatOut::Unread(_))) {
                return true;
            }
            let read = self.worded.locked().contains_key(&key);
            let offered = || self.record(&e.branch, p, r).is_some_and(|w| w.offers);
            !read && !(t.conditions.reviews == 0 && offered())
        })
    }

    /// Whether `p`, which the queue holds as `sub` at its head, has its word
    /// still: a submit's, or enough approvals of the head by people who may
    /// push, and, whichever its word is, as many approvals as the policy
    /// asks. Read as [`Pulls::judge_ready`] read it when it was queued: an
    /// act after its submission before this one, and nothing earlier, brought
    /// it back. An error where GitHub does not say.
    #[allow(clippy::too_many_arguments)]
    fn word_stands(
        &self,
        s: &Sluice<'_>,
        forge: &dyn Forge,
        t: &Target,
        pushed: &dyn ForgeRefs,
        sub: &Submission,
        p: &Pull,
        r: &mut Reading,
    ) -> Result<bool> {
        let here = place(p.number);
        let branch = &sub.branch;
        let needed = t.conditions.reviews;
        let offers = |r: &Reading| self.record(branch, p, r).is_some_and(|w| w.offers);
        if !offers(r) {
            self.own_checks(forge, &t.repo, p, r)?;
        }
        let landed_on = self.lands_on(s, pushed, p)?;
        let before = s
            .before(sub)?
            .filter(|e| left_unlanded(e) && e.head.0 == p.head);
        let since = match &before {
            Some(e) => {
                let log = Line::read_log(&s.seams().state.read(branch)?)?;
                let since = self.since_left(forge, &t.repo, p, e, &log, landed_on, r)?;
                if r.timeline.is_none() {
                    bail!("{here}'s timeline could not be read");
                }
                Some(since)
            }
            None => None,
        };
        let record = self.record(branch, p, r);
        let mut word = submitted_word(record.as_ref(), since.as_ref());
        if word.is_none() || needed > 0 {
            let reviews = match &r.lists {
                Some(whole) => whole.reviews.clone(),
                None => forge
                    .reviews(&t.repo, p.number)
                    .with_context(|| format!("reading {here}'s reviews"))?,
            };
            if approving(&reviews, &p.head).len() < needed as usize {
                return Ok(false);
            }
            if word.is_none() && !landed_on {
                let given = approvals_as_word(p, &reviews, needed, since.as_ref());
                if !given.is_empty() {
                    let timeline = self.timeline_of(forge, &t.repo, p, r);
                    let Some(timeline) = timeline else {
                        bail!("{here}'s timeline could not be read");
                    };
                    word = approved_word(&given, needed, timeline.based, record.as_ref());
                }
            }
        }
        if let Some(word) = &word {
            self.queued_by(branch, sub.id, word.submit);
        }
        Ok(word.is_some())
    }

    /// Those of `requests`, each a pull request's number with its submission
    /// on `branch`, that may not land by what GitHub says of their words now,
    /// each with why. One that cannot be read says nothing of another, and
    /// one found with no word by the reads of it alone, the one query refused,
    /// counts as unread.
    fn words_now(
        &self,
        s: &Sluice<'_>,
        now: DateTime<Utc>,
        branch: &str,
        requests: &[(u64, &Submission)],
    ) -> Result<BTreeMap<u64, (SatOut, String)>> {
        let Some(t) = self.target(s, branch)? else {
            return Ok(BTreeMap::new());
        };
        let submitted = |e: &Submission| {
            let worded = self.worded.locked();
            t.conditions.reviews == 0 && worded.get(&(branch.to_string(), e.id)) == Some(&true)
        };
        let asked: Vec<_> = requests.iter().filter(|(_, e)| !submitted(e)).collect();
        if asked.is_empty() {
            return Ok(BTreeMap::new());
        }
        let forge = self.forge(branch)?;
        let pushed = self.pushed(&t.remote)?;
        let whole = match forge.requests(&t.repo, branch) {
            Ok(whole) => whole,
            // The allowance is spent: nothing more is asked.
            Err(e) if retry::limited(&e).is_some() => {
                let why = format!("its word could not be read: {e:#}");
                let unread = asked
                    .iter()
                    .map(|(_, e)| (e.id, (SatOut::Unread(now), why.clone())));
                return Ok(unread.collect());
            }
            // Refused otherwise: each is read alone.
            Err(_) => Vec::new(),
        };
        let mut kept = self.kept.readings(&t.repo, branch).requests;
        let mut stands = |n: u64, sub: &Submission| -> Result<bool> {
            let q = whole.iter().find(|q| q.pull.number == n);
            let known = || self.known.locked().get(&place(n)).map(|k| k.pull.clone());
            let p = match q.map(|q| q.pull.clone()).or_else(known) {
                Some(p) if p.head == sub.head.0 => p,
                _ => forge
                    .pull(&t.repo, n)?
                    .filter(|p| p.head == sub.head.0)
                    .ok_or_else(|| anyhow!("#{n} is not at the head that was tested"))?,
            };
            let mut r = Reading {
                head: p.head.clone(),
                draft: p.draft,
                ..Reading::default()
            };
            if let Some(k) = kept.remove(&n) {
                (r.posted_on, r.posted) = (k.posted_on, k.posted);
            }
            if let Some(q) = q {
                read_whole(&mut r, q);
            }
            left_for_the_next(&r)?;
            let stands = self.word_stands(s, forge, &t, &*pushed, sub, &p, &mut r)?;
            if !stands && r.lists.is_none() {
                bail!(NOT_BY_THE_QUERY);
            }
            Ok(stands)
        };
        let mut out = BTreeMap::new();
        for (n, sub) in asked {
            match stands(*n, sub) {
                Ok(true) => {}
                Ok(false) => {
                    let why = format!("#{n} has no word any more");
                    out.insert(sub.id, (SatOut::Gone, why));
                }
                Err(e) => {
                    let why = format!("whether #{n}'s word stands is not known: {e:#}");
                    out.insert(sub.id, (SatOut::Unread(now), why));
                }
            }
        }
        Ok(out)
    }

    /// Since when `e`, queued on `branch`, sits out for GitHub's answer; with
    /// the number of the request that GitHub does not answer for, where that
    /// is another of its act. `None` where it sits out for none.
    fn unanswered(
        &self,
        branch: &str,
        e: &Submission,
        status: &sluice_core::Status,
    ) -> Option<(DateTime<Utc>, Option<u64>)> {
        let out = self.out.locked();
        let since = |id: u64| match out.get(&(branch.to_string(), id)) {
            Some(SatOut::Unread(at)) => Some(*at),
            _ => None,
        };
        if let Some(at) = since(e.id) {
            return Some((at, None));
        }
        let act = e.act?;
        let of_act = status.submissions.iter();
        of_act
            .filter(|x| x.act == Some(act) && !x.state.is_out())
            .filter_map(|x| Some((since(x.id)?, number(&x.from.worktree))))
            .min()
    }

    /// Submission `id` of `branch` is queued on a word that a submit gave, or
    /// approvals did.
    fn queued_by(&self, branch: &str, id: u64, submit: bool) {
        self.worded.locked().insert((branch.into(), id), submit);
    }

    /// The driver's session of `p` answers in the name of who gave `word`.
    fn offered_by(&self, p: &Pull, word: &Word) {
        if let Some(k) = self.known.locked().get_mut(&place(p.number)) {
            k.by = word.by.clone();
        }
    }

    /// Pull request `p`'s timeline, as this pass read it, else read. Where
    /// it cannot be read, the pass names the cause and it says nothing.
    fn timeline_of<'r>(
        &self,
        forge: &dyn Forge,
        repo: &Repo,
        p: &Pull,
        r: &'r mut Reading,
    ) -> Option<&'r Timeline> {
        if r.timeline.is_none() {
            match forge.timeline(repo, p.number) {
                Ok(t) => r.timeline = Some(t),
                Err(e) => {
                    let here = place(p.number);
                    self.met(&here, format!("reading {here}'s timeline: {e:#}"));
                }
            }
        }
        r.timeline.as_ref()
    }

    /// `r` holding what sluice's app holds on `p`'s head as GitHub has it
    /// now: another host may have posted since this one read it.
    fn own_checks(&self, forge: &dyn Forge, repo: &Repo, p: &Pull, r: &mut Reading) -> Result<()> {
        if r.posted_now {
            return Ok(());
        }
        let posted = forge
            .posted_all(repo, &p.head)
            .with_context(|| format!("reading sluice's checks on {}", place(p.number)))?;
        r.posted = posted.into_iter().map(|p| (p.name.clone(), p)).collect();
        r.posted_on = Some(p.head.clone());
        r.posted_now = true;
        Ok(())
    }

    /// The submit's record that `r` holds on `p`'s head into `branch`.
    fn record(&self, branch: &str, p: &Pull, r: &Reading) -> Option<SubmitRecord> {
        let on = r.posted_on.as_deref() == Some(p.head.as_str());
        on.then(|| SubmitRecord::of(&r.posted, p.number, &p.head, branch))
            .flatten()
    }

    /// What was done to `p` since `e`, its submission at its head, left the
    /// queue. Whether a person who marked it ready may push is asked only
    /// where such a mark brings it back and no submit did; where GitHub
    /// does not say, it is an error, and `p` waits.
    #[allow(clippy::too_many_arguments)]
    fn since_left(
        &self,
        forge: &dyn Forge,
        repo: &Repo,
        p: &Pull,
        e: &Submission,
        log: &[sluice_core::records::LogLine],
        landed_on: bool,
        r: &mut Reading,
    ) -> Result<Left> {
        let from = acts_from(log, e);
        let at = removal(log, e.id).map_or(from, |left| left.max(from - SECOND));
        let timeline = self.timeline_of(forge, repo, p, r).cloned();
        let why = why_left(e, log, timeline.as_ref());
        let timeline = timeline.unwrap_or_default();
        let mut readied = timeline.readied_by_app();
        let mut left = Left {
            why,
            at,
            submitted: readied_since(&readied, from),
            readied: false,
        };
        let by_mark = matches!(why, Why::SentBack | Why::Drafted) && !landed_on;
        if by_mark && !left.submitted {
            let mut asked: BTreeMap<&str, bool> = BTreeMap::new();
            for a in &timeline.acts {
                let By::Login(login) = &a.by else { continue };
                if a.did != Did::Ready || a.at.trunc_subsecs(0) < from {
                    continue;
                }
                let may = match asked.get(login.as_str()) {
                    Some(may) => *may,
                    None => forge.login_may_push(repo, login)?,
                };
                asked.insert(login, may);
                if may {
                    left.readied = true;
                    readied.push(a.at);
                }
            }
        }
        if r.timeline.is_some() {
            r.readied = Some(readied);
        }
        Ok(left)
    }

    /// What this pass makes of pull request `p`, which no submission of the
    /// queue holds at its head: whether its head has a word, what else it
    /// lacks, and whether sluice holds it as a draft. `latest` is its latest
    /// submission, at that head or an older one. Judged once a pass.
    #[allow(clippy::too_many_arguments)]
    fn judge(
        &self,
        s: &Sluice<'_>,
        forge: &dyn Forge,
        t: &Target,
        pushed: &dyn ForgeRefs,
        branch: &str,
        p: &Pull,
        latest: Option<&Submission>,
        log: &[sluice_core::records::LogLine],
        r: &mut Reading,
    ) -> Result<Judged> {
        if let Some(judged) = &r.judged {
            return Ok(judged.clone());
        }
        left_for_the_next(r)?;
        let left = latest.filter(|e| left_unlanded(e));
        let judged = match p.draft {
            true => self.judge_draft(s, forge, t, pushed, branch, p, left, log, r)?,
            false => self.judge_ready(s, forge, t, pushed, branch, p, left, log, r)?,
        };
        r.missing = Some(judged.missing.clone());
        r.judged = Some(judged.clone());
        Ok(judged)
    }

    /// [`Pulls::judge`] of a draft, which nothing offers: read by the list
    /// alone, but for why its submission left, once for each.
    #[allow(clippy::too_many_arguments)]
    fn judge_draft(
        &self,
        s: &Sluice<'_>,
        forge: &dyn Forge,
        t: &Target,
        pushed: &dyn ForgeRefs,
        branch: &str,
        p: &Pull,
        left: Option<&Submission>,
        log: &[sluice_core::records::LogLine],
        r: &mut Reading,
    ) -> Result<Judged> {
        let at = left.filter(|e| e.head.0 == p.head);
        let shown = r
            .posted
            .get(SLUICE_CHECK)
            .filter(|_| r.posted_on.as_deref() == Some(p.head.as_str()))
            .map(|c| c.posting.clone());
        let shown_held = shown.as_ref().is_some_and(|c| c.title == held_title());
        let mut judged = Judged {
            missing: vec![A_DRAFT.to_string()],
            ..Judged::default()
        };
        if left.is_none() && !shown_held {
            return Ok(judged);
        }
        let ours = self.opened_by_sluice(forge, &t.repo, p)?;
        if let Some(e) = at {
            // What its check says of this very submission stands for a read
            // of its timeline.
            let told = shown.filter(|_| shown_held).filter(|c| {
                queue_of(&c.summary).is_some_and(|q| q.taken_in && q.submission == Some(e.id))
            });
            let why = match told {
                _ if e.state != State::Withdrawn => Why::SentBack,
                _ if withdrawn_by_another(e).is_some() => Why::Withdrawn,
                Some(c) if c.summary.contains(MARK_ALONE) => Why::Withdrawn,
                Some(_) => Why::Drafted,
                // A draft of a person's own waits as any draft does.
                None if !ours => Why::Drafted,
                None => why_left(e, log, self.timeline_of(forge, &t.repo, p, r)),
            };
            judged.left = Some(why);
            if !ours && why == Why::Withdrawn {
                judged.missing = vec![withdrawn_words(e)];
            }
        }
        // One that a person closed keeps its word, and so does one offered
        // at a head no submission of it held.
        let offered = at.is_none() && self.record(branch, p, r).is_some_and(|w| w.offers);
        judged.held = ours && judged.left != Some(Why::Closed) && !offered;
        if judged.held {
            judged.missing = vec![NEXT_SUBMIT.to_string()];
            // Its words name the ways back, which its branch decides.
            let _ = self.lands_on(s, pushed, p);
        }
        Ok(judged)
    }

    /// [`Pulls::judge`] of a request out of draft. What the one query did
    /// not read of it is read alone, and only what decides something: no
    /// review where the policy asks for none and a submit offered the head,
    /// and its timeline only where a submission left, where an approval is
    /// its word, or where sluice would hold it.
    #[allow(clippy::too_many_arguments)]
    fn judge_ready(
        &self,
        s: &Sluice<'_>,
        forge: &dyn Forge,
        t: &Target,
        pushed: &dyn ForgeRefs,
        branch: &str,
        p: &Pull,
        left: Option<&Submission>,
        log: &[sluice_core::records::LogLine],
        r: &mut Reading,
    ) -> Result<Judged> {
        let here = place(p.number);
        // One that lacked nothing when it was last read lacks nothing
        // while nothing of it moved; who offered it is read again.
        let met = r.missing.as_ref().is_some_and(Vec::is_empty) && r.lists.is_none();
        if !met || r.posted_on.as_deref() != Some(p.head.as_str()) {
            self.own_checks(forge, &t.repo, p, r)?;
        }
        let landed_on = self.lands_on(s, pushed, p);
        let bolt = *landed_on.as_ref().unwrap_or(&false);
        let at = left.filter(|e| e.head.0 == p.head);
        let since = match at {
            Some(e) => Some(self.since_left(forge, &t.repo, p, e, log, bolt, r)?),
            None => None,
        };
        let record = self.record(branch, p, r);
        let needed = t.conditions.reviews;
        let mut word = submitted_word(record.as_ref(), since.as_ref());
        let reads_reviews = needed > 0 && !met || word.is_none() && !bolt;
        let reviews = match &r.lists {
            Some(whole) => whole.reviews.clone(),
            None if !reads_reviews => Vec::new(),
            None => forge
                .reviews(&t.repo, p.number)
                .with_context(|| format!("reading {here}'s reviews"))?,
        };
        if word.is_none() && !bolt {
            let given = approvals_as_word(p, &reviews, needed, since.as_ref());
            if !given.is_empty() {
                // An approval is no word on a branch sluice lands on, so
                // one whose branch's policy cannot be read waits.
                landed_on?;
                let based = match self.timeline_of(forge, &t.repo, p, r) {
                    Some(t) => t.based,
                    None => bail!(
                        "whether {here}'s base changed after its approval is not known, so it \
                         waits"
                    ),
                };
                word = approved_word(&given, needed, based, record.as_ref());
            }
        }
        let offer = match word {
            Some(_) => Offer::Made,
            None => Offer::Missing { landed_on: bolt },
        };
        let missing = if met && word.is_some() {
            Vec::new()
        } else {
            let checks = match &r.lists {
                Some(whole) => whole.checks.clone(),
                None if t.conditions.checks.is_empty() => Vec::new(),
                None => forge
                    .checks(&t.repo, &p.head)
                    .with_context(|| format!("reading {here}'s checks"))?,
            };
            let drafted = &mut r.drafted;
            lacks(&t.conditions, p, offer, &reviews, &checks, || {
                self.drafted(forge, &t.repo, p, drafted)
            })
        };
        let mut judged = Judged {
            missing,
            back: word.is_some() || since.as_ref().is_none_or(Left::offered_still),
            word,
            held: false,
            left: since.map(|l| l.why),
            taken_back: None,
        };
        if judged.back && (judged.word.is_some() || at.is_some()) {
            return Ok(judged);
        }
        // One that left as an approval was taken back is nobody's withdrawal:
        // it stays out of draft and says what it waits for. Where a submit
        // is the word and the policy asks for no review, no approval that
        // goes took it out.
        let by_approval = needed > 0 || record.as_ref().is_none_or(|r| !r.offers);
        let short = approving(&reviews, &p.head).len() < needed.max(1) as usize;
        judged.taken_back = at
            .filter(|e| by_approval && short && withdrawn_by_another(e).is_none())
            .filter(|_| judged.left == Some(Why::Withdrawn))
            .map(|e| {
                let whose = taken_back(&reviews, &p.head, &e.from.agent);
                whose.unwrap_or_else(|| NOTHING_OFFERS.to_string())
            });
        if judged.taken_back.is_some() {
            return Ok(judged);
        }
        let ours = self.opened_by_sluice(forge, &t.repo, p)?;
        judged.held = ours
            && match since {
                // What its timeline would say, a submit's ready mark too,
                // is not known where it cannot be read: it waits, and no
                // act marks it a draft.
                Some(_) => r.timeline.is_some(),
                None => self.moved_with_no_word(forge, t, p, left, log, r),
            };
        if judged.held && at.is_none() && r.lists.is_some() {
            // A submit on another host pushes a head before its word, so
            // the head is read once more before sluice marks it a draft.
            r.posted_now = false;
            self.own_checks(forge, &t.repo, p, r)?;
            if self.record(branch, p, r).is_some_and(|w| w.offers) {
                return self.judge_ready(s, forge, t, pushed, branch, p, left, log, r);
            }
        }
        if judged.held {
            judged.missing = vec![NEXT_SUBMIT.to_string()];
        } else if let Some(e) = at.filter(|_| judged.left == Some(Why::Withdrawn)) {
            judged.missing = vec![withdrawn_words(e)];
        }
        Ok(judged)
    }

    /// Whether the head of `p`, a request that a submit opened, moved with
    /// no word and nobody marked it ready since: it is held as one sent
    /// back is. `left` is its submission at an older head that left the
    /// queue, if one did. One that sluice held at this head stays held
    /// where GitHub would not mark it a draft.
    fn moved_with_no_word(
        &self,
        forge: &dyn Forge,
        t: &Target,
        p: &Pull,
        left: Option<&Submission>,
        log: &[sluice_core::records::LogLine],
        r: &mut Reading,
    ) -> bool {
        if r.head_moved {
            return true;
        }
        let held = r
            .posted
            .get(SLUICE_CHECK)
            .is_some_and(|c| c.posting.title == held_title());
        if !held && left.is_none() {
            return false;
        }
        let Some(timeline) = self.timeline_of(forge, &t.repo, p, r) else {
            return false;
        };
        let last = timeline.acts.iter().rev().find(|a| a.did == Did::Ready);
        let by_a_person = last.is_some_and(|a| a.by != By::App);
        held && !by_a_person
            || left.is_some_and(|e| !readied_since(&timeline.readied(), acts_from(log, e)))
    }

    /// What pull request `p`, which a group act offers, lacks before the act
    /// takes it: its reviews and checks on its head, each read only where
    /// the policy asks for one. `drafted` keeps what GitHub said of its
    /// head's drafts, where a check that skipped asked.
    fn missing(
        &self,
        forge: &dyn Forge,
        t: &Target,
        p: &Pull,
        drafted: &mut Option<bool>,
    ) -> Result<Vec<String>> {
        let here = place(p.number);
        if p.draft {
            return Ok(lacks(&t.conditions, p, Offer::Made, &[], &[], || false));
        }
        let reviews = if t.conditions.reviews == 0 {
            Vec::new()
        } else {
            forge
                .reviews(&t.repo, p.number)
                .with_context(|| format!("reading {here}'s reviews"))?
        };
        let checks = if t.conditions.checks.is_empty() {
            Vec::new()
        } else {
            forge
                .checks(&t.repo, &p.head)
                .with_context(|| format!("reading {here}'s checks"))?
        };
        Ok(lacks(
            &t.conditions,
            p,
            Offer::Made,
            &reviews,
            &checks,
            || self.drafted(forge, &t.repo, p, drafted),
        ))
    }

    /// Whether a check that skipped counts for nothing on `p`'s head: a
    /// pull request held it as a draft, as [`stood_in_draft`] reads it and
    /// `known` keeps it. Where GitHub does not say, or cannot be read, it
    /// does, so that `p` waits, and the next reading asks again.
    fn drafted(&self, forge: &dyn Forge, repo: &Repo, p: &Pull, known: &mut Option<bool>) -> bool {
        if known.is_none() {
            match stood_in_draft(forge, repo, p) {
                Ok(said) => *known = said,
                Err(e) => self.met(
                    &place(p.number),
                    format!("whether its head stood in a draft is not known: {e:#}"),
                ),
            }
        }
        known.unwrap_or(true)
    }

    /// Each group of bound pull requests submitted whole, through one group
    /// submit in its order, once every one of it is open, out of draft, at
    /// the head of its record, with a word and meeting its conditions;
    /// whether any was, what each request of a group not taken waits for,
    /// and what failed for each sluice could not read, which its group waits
    /// on. A request is bound to the group that sluice's record on its head
    /// names, and by nothing in its description, until the group is taken: a
    /// submission at that head that left the queue before the group's act
    /// leaves it bound.
    #[allow(clippy::too_many_arguments)]
    fn take_groups(
        &self,
        s: &Sluice<'_>,
        forge: &dyn Forge,
        t: &Target,
        pushed: &dyn ForgeRefs,
        branch: &str,
        pulls: &[&Pull],
        latest: &BTreeMap<String, Submission>,
        log: &[sluice_core::records::LogLine],
        work: &std::cell::RefCell<BTreeMap<u64, Reading>>,
    ) -> Result<Groups> {
        let mut groups: BTreeMap<String, Vec<(SubmitRecord, GroupPlace, &Pull)>> = BTreeMap::new();
        let mut taken = false;
        let mut bound = BTreeMap::new();
        let mut unread = BTreeMap::new();
        for p in pulls {
            let earlier = latest.get(&place(p.number)).filter(|e| e.head.0 == p.head);
            if earlier.is_some_and(|e| !left_unlanded(e)) {
                continue;
            }
            let mut work = work.borrow_mut();
            let r = work
                .get_mut(&p.number)
                .expect("a reading of each open request");
            // One read this pass, or that stood as it was, says its own; a
            // draft is known by what is kept of it.
            let stands = r.missing.as_ref().is_some_and(Vec::is_empty) && r.posted_on.is_some();
            if !p.draft && !r.moved && !stands {
                if let Err(e) = self.own_checks(forge, &t.repo, p, r) {
                    unread.insert(p.number, e);
                    continue;
                }
            }
            let Some(record) = self.record(branch, p, r) else {
                continue;
            };
            // One that its group took is on its own once it left the queue.
            if earlier.is_some_and(|e| record.offers || !before_act(e, &record)) {
                continue;
            }
            if let Some(g) = record.group.clone() {
                let id = g.id.clone();
                groups.entry(id).or_default().push((record, g, *p));
            }
        }
        for members in groups.values() {
            let n = members[0].1.of;
            let mut by_k: BTreeMap<usize, &Pull> = BTreeMap::new();
            let mut agree = true;
            for (_, g, p) in members {
                agree &= g.of == n && by_k.insert(g.place, p).is_none();
            }
            // What each lacks: a word while it is held, else a word and its
            // conditions; and who offers it.
            let mut missing = BTreeMap::new();
            let mut submits = BTreeMap::new();
            for p in by_k.values() {
                let mut work = work.borrow_mut();
                let r = work
                    .get_mut(&p.number)
                    .expect("a reading of each open request");
                let latest = latest.get(&place(p.number));
                let judged = self.judge(s, forge, t, pushed, branch, p, latest, log, r);
                if let Some(word) = judged.as_ref().ok().and_then(|j| j.word.as_ref()) {
                    self.offered_by(p, word);
                    submits.insert(p.number, word.submit);
                }
                let lacks = judged.map(|j| j.missing);
                match lacks {
                    Ok(m) => {
                        missing.insert(p.number, m);
                    }
                    Err(e) => {
                        unread.insert(p.number, e);
                    }
                }
            }
            let absent: Vec<usize> = (1..=n).filter(|k| !by_k.contains_key(k)).collect();
            let ready = missing.len() == by_k.len() && missing.values().all(Vec::is_empty);
            let mut refused = None;
            if agree
                && absent.is_empty()
                && ready
                && by_k.values().all(|p| match self.fetch_head(pushed, p) {
                    Ok(_) => true,
                    Err(e) => {
                        unread.insert(p.number, e);
                        false
                    }
                })
            {
                let req = GroupRequest {
                    branch: branch.into(),
                    heads: by_k
                        .values()
                        .map(|p| SubmitHead::Worktree(place(p.number)))
                        .collect(),
                    after: Vec::new(),
                    // One act records each of its group alike.
                    priority: members
                        .iter()
                        .map(|(record, _, _)| record.priority)
                        .max()
                        .unwrap_or(0),
                    subjects: by_k.values().map(|p| p.title.clone()).collect(),
                    trace: None,
                    // A pull request's submission carries no drive, as it carries no
                    // trace context, and stays on the host's drive `local`.
                    drive: None,
                    launch: None,
                    expects: Vec::new(),
                };
                match s.submit_group(&req)? {
                    Ok(accepted) => {
                        for (a, p) in accepted.iter().zip(by_k.values()) {
                            if let Some(submit) = submits.get(&p.number) {
                                self.queued_by(branch, a.id, *submit);
                            }
                            self.entries.locked().insert(
                                a.id,
                                Entry {
                                    repo: t.repo.clone(),
                                    number: p.number,
                                    head: p.head.clone(),
                                },
                            );
                        }
                        taken = true;
                        continue;
                    }
                    Err(r) => refused = r.first().map(|(_, r)| refusal_word(r)),
                }
            }
            // Each of the group that waits, on what it lacks or on being
            // read again.
            let waits: BTreeMap<u64, bool> = by_k
                .values()
                .map(|p| {
                    let lacks = missing.get(&p.number).is_some_and(|m| !m.is_empty());
                    (p.number, lacks || unread.contains_key(&p.number))
                })
                .collect();
            for p in by_k.values() {
                let Some(lacks) = missing
                    .get(&p.number)
                    .filter(|_| !unread.contains_key(&p.number))
                else {
                    continue;
                };
                let mut on: Vec<String> = waits
                    .iter()
                    .filter(|(number, w)| **number != p.number && **w)
                    .map(|(number, _)| format!("#{number}"))
                    .collect();
                on.extend(
                    absent
                        .iter()
                        .map(|k| format!("the request marked {k}/{n}, not open")),
                );
                if !agree {
                    on.push("its group's records, which disagree".into());
                }
                if let Some(r) = &refused {
                    on.push(format!("the group, refused: {r}"));
                }
                bound.insert(
                    p.number,
                    Bound {
                        n,
                        on,
                        missing: lacks.clone(),
                    },
                );
            }
        }
        Ok(Groups {
            taken,
            bound,
            unread,
        })
    }

    /// The act's pull requests, `acted`, each at the head the act pushed
    /// and with when its last submission left the queue. When every one
    /// meets its conditions there, the reviews and checks the branch names,
    /// each is marked ready as one submit marks it and all are queued in
    /// one write in the act's order, while the act holds intake's lock, so
    /// no pass takes one of them alone. Out of draft is the act's to give,
    /// so each is read as out of draft. Otherwise none is marked ready,
    /// each ready one is marked a draft, and none is queued: the refusal
    /// names each short of its conditions, and where one's cannot be read
    /// the act ends on that error, which names it.
    #[allow(clippy::too_many_arguments)]
    fn take_act(
        &self,
        s: &Sluice<'_>,
        forge: &dyn Forge,
        t: &Target,
        branch: &str,
        worktrees: &[String],
        priority: i64,
        acted: &[Acted],
        mut opened: Vec<Opened>,
    ) -> Result<Result<Vec<Opened>, GroupRefused>> {
        let mut short = Vec::new();
        for (w, Acted { pull: p, .. }) in worktrees.iter().zip(acted) {
            let ready = Pull {
                draft: false,
                ..p.clone()
            };
            let lacks = match self.missing(forge, t, &ready, &mut None) {
                Ok(lacks) => lacks,
                Err(e) => {
                    let left = match self.leave_drafts(forge, t, acted, &mut opened) {
                        Ok(()) => "its pull requests are drafts at their heads".to_string(),
                        Err(d) => format!("{d:#}"),
                    };
                    return Err(e.context(format!("nothing submitted: {left}")));
                }
            };
            if !lacks.is_empty() {
                short.push(Short {
                    worktree: w.clone(),
                    number: p.number,
                    lacks,
                });
            }
        }
        if !short.is_empty() {
            self.leave_drafts(forge, t, acted, &mut opened)?;
            return Ok(Err(GroupRefused::Short { opened, short }));
        }
        // Every head is here before any is marked ready, so one GitHub
        // serves none of leaves every request as it was.
        let pushed = self.pushed(&t.remote)?;
        for Acted { pull: p, .. } in acted {
            self.fetch_head(&*pushed, p)
                .with_context(|| format!("fetching #{}'s head", p.number))?;
        }
        // Every condition holds: each head is offered, before any is marked
        // ready, so no host sees one ready that nobody offered. An act that
        // ends short of its queue takes each offer back.
        let taken = self.queue_act(s, forge, t, branch, worktrees, priority, acted, &mut opened);
        if !matches!(taken, Ok(Ok(()))) {
            let unoffered: Vec<String> = acted
                .iter()
                .filter_map(|a| {
                    let e = a.post(forge, &t.repo, false).err()?;
                    Some(format!("#{}: {e:#}", a.pull.number))
                })
                .collect();
            if !unoffered.is_empty() {
                let still = format!(
                    "nothing submitted, and GitHub would not take back what the act offered: {}",
                    unoffered.join("; ")
                );
                return Err(match taken {
                    Err(e) => e.context(still),
                    _ => anyhow!(still),
                });
            }
        }
        Ok(taken?.map(|()| opened))
    }

    /// A group act whose every pull request meets its conditions, offered,
    /// marked ready and queued in one write, each of `opened` saying so.
    #[allow(clippy::too_many_arguments)]
    fn queue_act(
        &self,
        s: &Sluice<'_>,
        forge: &dyn Forge,
        t: &Target,
        branch: &str,
        worktrees: &[String],
        priority: i64,
        acted: &[Acted],
        opened: &mut [Opened],
    ) -> Result<Result<(), GroupRefused>> {
        for a in acted {
            a.post(forge, &t.repo, true)
                .with_context(|| a.not_offered())?;
        }
        for (a, o) in acted.iter().zip(&mut *opened) {
            let p = &a.pull;
            if p.draft || a.left.is_some() {
                mark_ready(forge, &t.repo, p.number, p.draft, a.left)?;
                o.said.push_str(" · marked ready for review");
            }
            // The driver's session of `pull/<n>` answers from what is known.
            self.known.locked().insert(
                place(p.number),
                Known {
                    remote: t.remote.clone(),
                    pull: Pull {
                        draft: false,
                        ..p.clone()
                    },
                    by: a.record.by.clone(),
                    landed_on: None,
                },
            );
        }
        let req = GroupRequest {
            branch: branch.into(),
            heads: acted
                .iter()
                .map(|a| SubmitHead::Worktree(place(a.pull.number)))
                .collect(),
            after: Vec::new(),
            priority,
            subjects: acted.iter().map(|a| a.pull.title.clone()).collect(),
            trace: None,
            // A pull request's submission carries no drive, as it carries no
            // trace context, and stays on the host's drive `local`.
            drive: None,
            launch: None,
            expects: Vec::new(),
        };
        let accepted = match s.submit_group(&req)? {
            Ok(accepted) => {
                for a in &accepted {
                    self.queued_by(branch, a.id, true);
                }
                accepted
            }
            Err(refused) => {
                // Refused by the branch since it was read: left drafts, as
                // any refused act leaves them, each refusal its worktree's.
                let drafted: Vec<Acted> = acted
                    .iter()
                    .map(|a| Acted {
                        pull: Pull {
                            draft: false,
                            ..a.pull.clone()
                        },
                        ..a.clone()
                    })
                    .collect();
                self.leave_drafts(forge, t, &drafted, opened)?;
                let refused = refused
                    .into_iter()
                    .map(|(at, r)| {
                        let w = req
                            .heads
                            .iter()
                            .position(|x| x.name() == at)
                            .map_or(at, |i| worktrees[i].clone());
                        (w, r)
                    })
                    .collect();
                return Ok(Err(GroupRefused::Worktrees(refused)));
            }
        };
        for ((a, Acted { pull: p, .. }), o) in accepted.into_iter().zip(acted).zip(opened) {
            self.entries.locked().insert(
                a.id,
                Entry {
                    repo: t.repo.clone(),
                    number: p.number,
                    head: p.head.clone(),
                },
            );
            o.submission = Some(a);
        }
        Ok(Ok(()))
    }

    /// Each of a refused act's pull requests left a draft at its head, so
    /// no round takes one of it alone, by its conditions or by its group's
    /// marks, in its submitter's name.
    fn leave_drafts(
        &self,
        forge: &dyn Forge,
        t: &Target,
        acted: &[Acted],
        opened: &mut [Opened],
    ) -> Result<()> {
        for (Acted { pull: p, .. }, o) in acted.iter().zip(opened) {
            if !p.draft {
                forge
                    .set_draft(&t.repo, p.number, true)
                    .with_context(|| format!("marking #{} a draft", p.number))?;
                o.said.push_str(" · marked a draft");
            }
        }
        Ok(())
    }

    /// The pull request's head on this host: the commit GitHub's API names
    /// for it, fetched unless it is here. Its branch, one of this
    /// repository's (`a-request-from-a-fork-is-never-submitted@5eb13c6cf7e1`),
    /// is fetched first, and where it holds another commit, the commit is
    /// fetched by its id. GitHub's `refs/pull/<n>/head` is never asked:
    /// GitHub can leave it behind the head its API names for a long time,
    /// through a base re-set, a close and a reopen, while the branch holds
    /// that head. A head that moved is refused only where the commit the
    /// API names cannot be fetched.
    fn fetch_head(&self, pushed: &dyn ForgeRefs, p: &Pull) -> Result<Rev> {
        let local = self.head_ref(pushed.name(), p.number);
        if let Some(r) = pushed.read_ref(&local)? {
            if r.0 == p.head {
                return Ok(r);
            }
        }
        let branch = match p.head_ref.is_empty() {
            true => None,
            false => pushed.fetch_ref(&format!("refs/heads/{}", p.head_ref), &local)?,
        };
        if let Some(b) = branch.as_ref().filter(|b| b.0 == p.head) {
            return Ok(b.clone());
        }
        if let Some(got) = pushed.fetch_commit(&Rev::new(&p.head), &local)? {
            return Ok(got);
        }
        match branch {
            Some(moved) => bail!(
                "{} moved to {} while sluice read it at {}; the next round takes its new head",
                place(p.number),
                moved.short(),
                &p.head[..p.head.len().min(7)]
            ),
            None => bail!("{} has no head on {}", place(p.number), pushed.name()),
        }
    }

    /// Where a pull request's head is kept on this host.
    fn head_ref(&self, remote: &str, number: u64) -> String {
        format!("refs/sluice/{remote}/pull/{number}")
    }
}

/// Sluice's check run `name` on `head` posted as `posting`, unless it reads
/// so already: as `r` keeps what was last posted or read on that head, and
/// as GitHub holds it where `r` keeps nothing of that head.
fn post_check(
    forge: &dyn Forge,
    repo: &Repo,
    head: &str,
    name: &str,
    posting: &Posting,
    r: &mut Reading,
) -> Result<()> {
    if r.posted_on.as_deref() != Some(head) {
        r.posted = forge
            .posted_all(repo, head)?
            .into_iter()
            .map(|p| (p.name.clone(), p))
            .collect();
        r.posted_on = Some(head.to_string());
    }
    let existing = r.posted.get(name).map(|p| p.id);
    if r.posted.get(name).map(|p| &p.posting) != Some(posting) {
        let id = forge.post_named(repo, head, name, existing, posting)?;
        r.posted.insert(
            name.to_string(),
            Posted {
                id,
                name: name.to_string(),
                posting: posting.clone(),
            },
        );
    }
    Ok(())
}

/// Whether a pull request's head has a word.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Offer {
    Made,
    /// It has none, and `landed_on` says whether a submit alone gives it.
    Missing {
        landed_on: bool,
    },
}

/// What pull request `p` lacks of `conditions` before sluice takes it, by
/// `reviews` and the `checks` on its head: out of draft, then a word, and
/// its reviews and checks. A missing review names the approval that is a
/// word as well, but on a branch that sluice lands on, whose word is a
/// submit. A check that skipped counts
/// as passed, but for nothing where `drafted`, asked only of such a one, says
/// a pull request held the head as a draft: it is then named as one that
/// skipped
/// (`a-check-that-skipped-a-draft-counts-for-nothing`).
fn lacks(
    conditions: &Conditions,
    p: &Pull,
    offer: Offer,
    reviews: &[Review],
    checks: &[Check],
    drafted: impl FnOnce() -> bool,
) -> Vec<String> {
    let mut missing = Vec::new();
    if p.draft {
        missing.push(A_DRAFT.to_string());
        return missing;
    }
    let have = approvals(reviews, &p.head);
    match offer {
        Offer::Missing { landed_on: true } => missing.push(A_SUBMIT.to_string()),
        Offer::Missing { landed_on: false } if have >= conditions.reviews => {
            missing.push(A_WORD.to_string());
        }
        Offer::Missing { .. } | Offer::Made => {}
    }
    if have < conditions.reviews {
        let need = conditions.reviews - have;
        missing.push(format!("{need} review{}", if need == 1 { "" } else { "s" }));
    }
    let stands =
        |name: &str, at: Standing| checks.iter().any(|c| c.name == name && c.standing == at);
    let unpassed: Vec<&String> = conditions
        .checks
        .iter()
        .filter(|name| !stands(name, Standing::Passed))
        .collect();
    let skipped = |name: &str| stands(name, Standing::Skipped);
    let counts = unpassed.iter().any(|name| skipped(name)) && !drafted();
    for name in unpassed {
        match skipped(name) {
            true if counts => {}
            true => missing.push(format!("{name}{SKIPPED_DRAFT}")),
            false => missing.push(name.clone()),
        }
    }
    missing
}

/// What follows the name of a check a pull request waits for since it
/// skipped a draft, in its check's title: why it waits, and what to do.
const SKIPPED_DRAFT: &str = " (skipped the draft: run it again)";

/// What a person does about each check in `missing` that skipped a draft.
fn skips(branch: &str, missing: &[String]) -> Vec<String> {
    missing
        .iter()
        .filter_map(|m| m.strip_suffix(SKIPPED_DRAFT))
        .map(|name| {
            format!(
                "`{name}` ended as skipped or neutral, which counts for nothing on a commit \
                 that was in a draft. Ask the system that posts `{name}` to run it again, or \
                 push a new commit. If it never runs, take `{name}` out of `checks` in \
                 {branch}'s policy."
            )
        })
        .collect()
}

/// Whether a pull request held `p`'s head as a draft, by GitHub's word
/// alone, so it reads the same after a ready mark and after a time sluice
/// was away: one at that head is a draft now, or was marked ready for review
/// at or after the head arrived on its branch, since each draft ends with
/// that mark. `None` where one was in a draft and GitHub does not say when
/// the head arrived.
fn stood_in_draft(forge: &dyn Forge, repo: &Repo, p: &Pull) -> Result<Option<bool>> {
    let mut at = forge.at_head(repo, &p.head_ref, &p.head)?;
    if at.iter().all(|q| q.number != p.number) {
        at.push(p.clone());
    }
    if at.iter().any(|q| q.draft) {
        return Ok(Some(true));
    }
    let mut unsaid = false;
    for q in &at {
        let Some(readied) = forge.readied(repo, q.number)?.into_iter().max() else {
            continue;
        };
        // A fork's branch is none of this repository's.
        let arrived = match q.from_repo(repo) {
            true => forge.arrived(repo, &q.head_ref, &p.head)?,
            false => None,
        };
        match arrived {
            Some(a) if a.trunc_subsecs(0) > readied.trunc_subsecs(0) => {}
            Some(_) => return Ok(Some(true)),
            None => unsaid = true,
        }
    }
    Ok((!unsaid).then_some(false))
}

/// Whether pull request `p`, out of draft, waits for a word or on its
/// conditions, as `r` read them: the queue holds no submission of it at its
/// head, nor landed one, and it lacked something when last read, or was not
/// read. Another system's check, and a word another host posts, move
/// nothing GitHub lists, so such a request is read again at each discovery.
fn waits(p: &Pull, latest: Option<&Submission>, r: &Reading) -> bool {
    latest.is_none_or(|e| e.head.0 != p.head || left_unlanded(e))
        && r.missing.as_ref().is_none_or(|m| !m.is_empty())
}

/// A request whose head moved while this pass read it is left for the next:
/// what was read is of two heads, and says nothing of either.
fn left_for_the_next(r: &Reading) -> Result<()> {
    if r.moved {
        bail!("its head moved while its checks and reviews were read, so the next pass reads it");
    }
    Ok(())
}

/// Fill `r` from `q`, the pull request as the one query read it, when it is
/// at the head the list gave: its timeline, and, where each of its lists
/// was read to its end, its reviews, its checks and sluice's check runs on
/// its head, so nothing of it is read alone this pass. Of a list not read to
/// its end nothing is taken: what the host keeps as posted stands, and a
/// request out of draft is read alone, or left where its head moved.
fn read_whole(r: &mut Reading, q: &Request) {
    if r.head != q.pull.head || r.draft != q.pull.draft {
        return;
    }
    r.readied = Some(q.timeline.readied_by_app());
    r.timeline = Some(q.timeline.clone());
    let whole = match &q.lists {
        Lists::Whole(whole) => whole,
        Lists::Unread | Lists::Refused(_) => return,
        Lists::Moved => {
            r.missing = None;
            r.moved = true;
            return;
        }
    };
    r.missing = None;
    r.posted = whole
        .posted
        .iter()
        .map(|p| (p.name.clone(), p.clone()))
        .collect();
    r.posted_on = Some(q.pull.head.clone());
    r.posted_now = true;
    r.lists = Some(whole.clone());
}

/// What a report comment says, kept short: the first 32 hex digits of its
/// SHA-256.
fn digest(text: &str) -> String {
    use sha2::{Digest, Sha256};
    Sha256::digest(text.as_bytes())
        .iter()
        .take(16)
        .map(|b| format!("{b:02x}"))
        .collect()
}

/// A pull request's latest submission as a reading keeps it: its id and
/// its state's word.
fn entry(latest: Option<&Submission>) -> Option<(u64, String)> {
    latest.map(|e| (e.id, e.state.word().to_string()))
}

/// What is known of `p` this pass. While its head, last change, draft
/// mark and latest submission are as last read, the reading kept
/// stands: what it lacked while the branch stands at the revision it
/// was read at (`at_tip`), whose policy names the conditions, and its
/// forecast while the branch's records stand too (`still`). Otherwise
/// only what sluice posted on it and commented is carried on, and
/// everything else is read again.
fn standing(
    kept: &Readings,
    p: &Pull,
    latest: Option<&Submission>,
    at_tip: bool,
    still: bool,
) -> Reading {
    let entry = entry(latest);
    let fresh = Reading {
        head: p.head.clone(),
        updated_at: p.updated_at,
        draft: p.draft,
        entry: entry.clone(),
        ..Reading::default()
    };
    match kept.requests.get(&p.number) {
        Some(r)
            if r.head == p.head
                && r.updated_at == p.updated_at
                && r.draft == p.draft
                && r.entry == entry =>
        {
            let mut r = r.clone();
            if !at_tip {
                r.missing = None;
            }
            if !still {
                r.forecast = None;
            }
            r
        }
        Some(r) => Reading {
            posted_on: r.posted_on.clone(),
            posted: r.posted.clone(),
            report: r.report,
            report_said: r.report_said.clone(),
            said: r.said.clone(),
            head_moved: r.head != p.head && !r.draft,
            ..fresh
        },
        None => fresh,
    }
}

/// An open pull request at `head` as this host's own act on it knows it,
/// `draft` or not, titled `title` and opened from `from`, with nothing yet
/// read of it.
fn known(head: &str, draft: bool, title: &str, from: &str) -> Follow {
    Follow {
        read_at: None,
        head: head.to_string(),
        open: true,
        merged: false,
        draft,
        title: title.to_string(),
        from: from.to_string(),
        check: None,
    }
}

/// A combination's name in a pull request's words: `main + #38 + #41`.
fn combination(branch: &str, ids: &[u64], names: &BTreeMap<u64, String>) -> String {
    let mut s = branch.to_string();
    for i in ids {
        s.push_str(&format!(" + {}", name(*i, names)));
    }
    s
}

/// What each submission is called on a pull request: `#<n>` for a pull
/// request's, its number otherwise.
fn names(subs: &[Submission]) -> BTreeMap<u64, String> {
    subs.iter()
        .map(|s| (s.id, name_of(s.id, &s.from)))
        .collect()
}

fn name_of(id: u64, from: &Submitter) -> String {
    match number(&from.worktree) {
        Some(n) => format!("#{n}"),
        None => format!("submission {id} ({})", from.agent),
    }
}

fn name(id: u64, names: &BTreeMap<u64, String>) -> String {
    names
        .get(&id)
        .cloned()
        .unwrap_or_else(|| format!("submission {id}"))
}

fn refusal_word(r: &SubmitRefusal) -> String {
    match r {
        SubmitRefusal::Dirty(_) => "its head holds more than its commits".into(),
        SubmitRefusal::Workflows(files) => {
            format!("it changes {}, and {BARRED}", files.join(", "))
        }
        SubmitRefusal::Detached => "its head is on no branch".into(),
        SubmitRefusal::NoBranch => "its branch is gone".into(),
        SubmitRefusal::LongName => format!(
            "the name of its branch has more than {} characters",
            sluice_core::ops::BRANCH_NAME
        ),
        SubmitRefusal::Unfit(why) | SubmitRefusal::NeverApproved(why) => why.clone(),
        SubmitRefusal::NotManaged => "no [branches] table names its branch".into(),
        SubmitRefusal::KeptMoving => "its branch moved each time that it was read".into(),
        SubmitRefusal::UnknownAfter(_) => "it names an unknown submission".into(),
        SubmitRefusal::NoHead(_) => "its head's branch is gone".into(),
        SubmitRefusal::ToItself => "its head is the branch it lands on".into(),
        SubmitRefusal::NotLandedOn => "its head is no branch sluice lands on".into(),
        SubmitRefusal::NamedTwice(_) => "it is named twice".into(),
        // Its submit compared the commit before it offered the head; the arm
        // keeps the match whole.
        SubmitRefusal::OtherHead(_) => "its head is not the commit that its submit names".into(),
        // Only a worktree's submit is refused so; the arm keeps the match
        // whole.
        SubmitRefusal::LacksHead { .. } => "its head lacks commits that its branch holds".into(),
        SubmitRefusal::KeptOut(kept) => format!(
            "its branch requires {}, which the task runner keeps out of CI",
            kept.iter()
                .map(|k| k.task.as_str())
                .collect::<Vec<_>>()
                .join(", ")
        ),
        SubmitRefusal::Settings { refusals, .. } => format!(
            "its tree fails the settings check: {}",
            refusals
                .iter()
                .map(ToString::to_string)
                .collect::<Vec<_>>()
                .join("; ")
        ),
        SubmitRefusal::Led(holder) => format!(
            "{} leads its branch, and that host's store does not sync with this one's",
            holder.host
        ),
        // No pull request's work is a branch's, so none is refused so; the
        // arm keeps the match whole.
        SubmitRefusal::TakeOpen { base, takes, .. } => format!(
            "its branch takes {base} in as {}",
            crate::words::open_takes(takes)
        ),
        // Nor is a pull request a take asked for by name.
        SubmitRefusal::Over { base, .. } => {
            format!("its branch is over: {base} holds all of its work")
        }
    }
}

/// When submission `id` left the queue without landing, withdrawn, blamed
/// or found conflicting, from the log: the last such line, past a
/// resubmission's withdrawal of one sent back already. That withdrawal is
/// written by the act that submitted its pull request again, after the
/// submit's ready mark; read as its leaving, it would hold the request
/// that mark brought back, and intake would mark it a draft and withdraw
/// the new submission.
fn removal(log: &[sluice_core::records::LogLine], id: u64) -> Option<DateTime<Utc>> {
    let leaving = |l: &&sluice_core::records::LogLine| match &l.event {
        Event::Withdrawn { id: i, .. }
        | Event::Blamed { id: i, .. }
        | Event::Conflict { id: i, .. } => *i == id,
        _ => false,
    };
    let resubmitted = |l: &&sluice_core::records::LogLine| matches!(&l.event, Event::Withdrawn { by, .. } if by == RESUBMISSION);
    log.iter()
        .rev()
        .filter(leaving)
        .find(|l| !resubmitted(l))
        .or_else(|| log.iter().rev().find(leaving))
        .and_then(|l| DateTime::parse_from_rfc3339(&l.at).ok())
        .map(|t| t.with_timezone(&Utc))
}

/// Whether `e` was withdrawn by its host's hand-over of its branch's pull
/// requests to another host, which holds no request: its withdrawal's
/// record names the host it handed over to.
fn handed_over(e: &Submission) -> bool {
    let Some(w) = e.withdrawn.as_ref().filter(|_| e.state == State::Withdrawn) else {
        return false;
    };
    w.handed_over_to.is_some()
}

/// Who a resubmission's withdrawal names: the core withdraws the earlier
/// submissions from a place as it queues its new one.
const RESUBMISSION: &str = "resubmission";

/// What a pull request a submit opened or updated waits for once its
/// submission left the queue.
const NEXT_SUBMIT: &str = "the next submit";

/// What a pull request waits for whose head nobody offered.
const A_WORD: &str = "a submit or an approval";

/// What one from a branch that sluice lands on waits for: an approval is no
/// word for it.
const A_SUBMIT: &str = "a submit";

/// What a draft waits for, in its check's title.
const A_DRAFT: &str = "a draft";

/// The commits a refused submit names, of those its head lacks.
const NAMED_COMMITS: usize = 10;

/// The second GitHub and the log both keep time to.
const SECOND: chrono::TimeDelta = chrono::TimeDelta::seconds(1);

/// The title of sluice's check on a pull request held for [`NEXT_SUBMIT`].
fn held_title() -> String {
    format!("waiting: {NEXT_SUBMIT}")
}

/// How the title of sluice's check on a pull request blamed begins, and on
/// one in conflict.
const BLAMED: &str = "failed: ";
const CONFLICTED: &str = "conflict: ";

/// What a pull request opened by hand waits for once its submission was
/// withdrawn, before who withdrew it.
const WITHDRAWN_BY: &str = "withdrawn by ";

/// [`WITHDRAWN_BY`] with who withdrew `e`, its own agent too.
fn withdrawn_words(e: &Submission) -> String {
    let by = e.withdrawn.as_ref().map_or(&e.from.agent, |w| &w.by);
    format!("{WITHDRAWN_BY}{}", withdrawer(by))
}

/// Who withdrew `e`, when it was not its own agent: the operator, a planner
/// or another agent, never intake, which withdraws a pull request's
/// submission as its agent, and never a hand-over, which holds no request.
fn withdrawn_by_another(e: &Submission) -> Option<&str> {
    e.withdrawn
        .as_ref()
        .filter(|_| !handed_over(e))
        .map(|w| w.by.as_str())
        .filter(|by| *by != e.from.agent)
}

/// A withdrawal's `by` in a pull request's words.
fn withdrawer(by: &str) -> String {
    match by {
        "operator" | "planner" => format!("the {by}"),
        agent => agent.to_string(),
    }
}

/// Whether the queue holds `e` at `p`'s head.
fn queued_at(e: &Submission, p: &Pull) -> bool {
    !e.state.is_out() && e.head.0 == p.head
}

/// Out of the queue without landing: withdrawn, blamed or conflicting;
/// never withdrawn for a hand-over of intake, which is none of these and
/// holds no request: whichever host holds the mark takes it in again as its
/// conditions hold, the host that withdrew it included.
fn left_unlanded(e: &Submission) -> bool {
    matches!(e.state, State::Withdrawn | State::Failed | State::Conflict) && !handed_over(e)
}

/// The second from which a ready mark is its submitter's act after `e`
/// left the queue: the second it left, from the log, as GitHub and the
/// log both keep whole seconds. Never the second `e` was submitted in,
/// whose ready mark is the act that submitted it.
fn acts_from(log: &[sluice_core::records::LogLine], e: &Submission) -> DateTime<Utc> {
    let submitted = DateTime::parse_from_rfc3339(&e.submitted)
        .map(|t| t.with_timezone(&Utc))
        .unwrap_or(DateTime::<Utc>::MIN_UTC);
    let left = removal(log, e.id).unwrap_or(submitted);
    if left > submitted {
        left
    } else {
        submitted + SECOND
    }
}

/// Whether a pull request marked ready for review at `readied` was so at
/// or after `at`, to the whole second.
fn readied_since(readied: &[DateTime<Utc>], at: DateTime<Utc>) -> bool {
    readied.iter().any(|r| r.trunc_subsecs(0) >= at)
}

/// A submit's ready mark on pull request `number`, a draft first unless
/// it is one, so that GitHub's timeline holds a ready mark at or after
/// `left`, the second from which it is the act after its submission left
/// the queue. GitHub's clock may be behind the host's: a mark read back
/// before `left` is made again the next second, three times at most.
fn mark_ready(
    forge: &dyn Forge,
    repo: &Repo,
    number: u64,
    draft: bool,
    left: Option<DateTime<Utc>>,
) -> Result<()> {
    const TRIES: usize = 3;
    let mut draft = draft;
    let mut newest = None;
    for tried in 1..=TRIES {
        if !draft {
            forge.set_draft(repo, number, true)?;
        }
        forge.set_draft(repo, number, false)?;
        draft = false;
        let Some(left) = left else {
            return Ok(());
        };
        newest = forge
            .timeline(repo, number)?
            .readied_by_app()
            .into_iter()
            .map(|r| r.trunc_subsecs(0))
            .max();
        if newest.is_some_and(|r| r >= left) {
            return Ok(());
        }
        if tried < TRIES {
            let into = Utc::now().timestamp_subsec_millis();
            std::thread::sleep(std::time::Duration::from_millis(u64::from(
                1000 - into.min(999),
            )));
        }
    }
    let at = |t: DateTime<Utc>| t.to_rfc3339_opts(chrono::SecondsFormat::Secs, true);
    let left = left.map(at).unwrap_or_default();
    match newest {
        Some(r) => bail!(
            "#{number}'s ready mark reads {} on GitHub, and a submit's counts from {left}, when \
             its submission left the queue, after {TRIES} tries: GitHub's clock may be behind \
             this host's; submit again",
            at(r)
        ),
        None => bail!(
            "GitHub's timeline of #{number} holds no ready mark after {TRIES} tries, and a \
             submit's counts from {left}, when its submission left the queue; submit again"
        ),
    }
}

/// Where the block that carries a request's queue opens in sluice's check's
/// summary, an HTML comment GitHub's Markdown hides.
const QUEUE_BLOCK: &str = "<!-- sluice:queue ";

/// The submissions ahead of `e` in its branch's queue as `status` reads it,
/// in the order a round takes them.
fn ahead_in<'a>(e: &Submission, status: &'a sluice_core::Status) -> Vec<&'a Submission> {
    status
        .ahead_of(e.id)
        .into_iter()
        .filter_map(|i| status.submissions.iter().find(|x| x.id == i))
        .collect()
}

/// A pull request's queue on `host`, as sluice's check on its head carries
/// it: `at` is the submission of the request at that head that `host`'s
/// records hold, if any, and `status` the branch's queue there, which gives
/// those ahead of it, in queue order, while it is in the queue. It waits
/// for nothing until a waiting check names what.
fn queue_at(host: &str, at: Option<&Submission>, status: &sluice_core::Status) -> Queue {
    let ahead = match at {
        Some(e) if !e.state.is_out() => ahead_in(e, status)
            .into_iter()
            .map(|x| Ahead {
                submission: x.id,
                pull_request: number(&x.from.worktree),
            })
            .collect(),
        _ => Vec::new(),
    };
    Queue {
        host: host.to_string(),
        taken_in: at.is_some(),
        submission: at.map(|e| e.id),
        state: at.map(|e| e.state.word().to_string()),
        ahead,
        waits_for: Vec::new(),
    }
}

/// The queue a check's summary carries in its last block; `None` where it
/// carries none, or where that block does not read.
pub fn queue_of(summary: &str) -> Option<Queue> {
    let rest = &summary[summary.rfind(QUEUE_BLOCK)? + QUEUE_BLOCK.len()..];
    serde_json::from_str(&rest[..rest.find(" -->")?]).ok()
}

/// What sluice's check on a pull request's head says of it, for a host that
/// follows it across hosts.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Told {
    /// Not decided, or not taken in.
    Open,
    Landed,
    /// Failed, or a conflict.
    SentBack {
        conflict: bool,
    },
    /// Held for [`NEXT_SUBMIT`], its submission having left the queue.
    Held,
}

/// The fields decide over the words. A check is read from its block alone:
/// waiting for the next submit is held, taken in and `failed` or `conflict`
/// is sent back, `landed` is landed, and anything else is open, whatever
/// GitHub kept of a run it completed earlier or the check's title says. A
/// check with no block is open.
fn told(posting: Option<&Posting>) -> Told {
    let Some(q) = posting.and_then(|p| queue_of(&p.summary)) else {
        return Told::Open;
    };
    if q.waits_for.iter().any(|w| w == NEXT_SUBMIT) {
        return Told::Held;
    }
    match q.state.as_deref().filter(|_| q.taken_in) {
        Some("landed") => Told::Landed,
        Some("failed") => Told::SentBack { conflict: false },
        Some("conflict") => Told::SentBack { conflict: true },
        _ => Told::Open,
    }
}

/// A check's summary as a person reads it, its block left out.
fn words(summary: &str) -> String {
    summary
        .lines()
        .filter(|l| !l.trim_start().starts_with(QUEUE_BLOCK))
        .collect::<Vec<_>>()
        .join("\n")
        .trim_end()
        .to_string()
}

/// A check's summary: a first line naming the request's submission on
/// the posting host, or that it waits to be taken in there; `words`; and
/// the block that carries `queue`, its `>` escaped so that no field ends
/// the comment.
fn summed(queue: &Queue, words: &str) -> String {
    let first = first_line(queue);
    let fields = serde_json::to_string(queue)
        .unwrap_or_default()
        .replace('>', "\\u003e");
    format!("{first}\n\n{words}\n\n{QUEUE_BLOCK}{fields} -->")
}

/// A check's first line: the request's submission on the posting host, or
/// that it waits to be taken in there.
fn first_line(queue: &Queue) -> String {
    match queue.submission.filter(|_| queue.taken_in) {
        Some(n) => format!("Submission {n} on {}.", queue.host),
        None => format!("Waiting to be taken in on {}.", queue.host),
    }
}

/// What a waiting pull request is titled, the words of its summary before
/// any forecast, and what it waits for in its title's words: `way` names
/// the acts that bring it back.
fn waiting_words(way: &Way<'_>, missing: &[String]) -> (String, Vec<String>, Vec<String>) {
    let branch = way.branch;
    let says = |what: &str| missing.iter().any(|m| m == what);
    let held = says(NEXT_SUBMIT);
    let rests = missing.iter().find_map(|m| m.strip_prefix(WITHDRAWN_BY));
    let draft = says(A_DRAFT);
    let (title, waits_for) = if held {
        (held_title(), vec![NEXT_SUBMIT.to_string()])
    } else if let Some(who) = rests {
        let w = format!("{WITHDRAWN_BY}{who}");
        (format!("waiting: {w}"), vec![w])
    } else if draft {
        (format!("waiting: {A_DRAFT}"), vec![A_DRAFT.to_string()])
    } else {
        (
            format!("waiting: needs {}", missing.join(", ")),
            missing.to_vec(),
        )
    };
    let words = if held {
        let why = match way.left {
            Some(Why::Withdrawn) => "Its submission was withdrawn",
            Some(_) => "Its submission left the queue",
            None => "Its head moved to a commit that nobody offered",
        };
        format!("{why}, and sluice marked it a draft. {}", way.back())
    } else if let Some(who) = rests {
        let submit = way.submit();
        let back = match way.landed_on {
            true => format!("Only the next {submit} submits it again."),
            false => format!(
                "The next {submit}, or a new approval by somebody who may push, submits it again."
            ),
        };
        format!("Withdrawn from {branch}'s queue by {who}. {back}")
    } else if draft {
        "A draft: sluice takes it once it is marked ready for review.".to_string()
    } else {
        let named: Vec<String> = missing
            .iter()
            .filter(|m| *m != A_WORD && *m != A_SUBMIT)
            .map(|m| {
                m.strip_suffix(SKIPPED_DRAFT)
                    .map_or(m.clone(), str::to_string)
            })
            .map(|m| {
                if m.ends_with("review") || m.ends_with("reviews") {
                    m
                } else {
                    format!("`{m}`")
                }
            })
            .collect();
        let submit = way.submit();
        let offer = if let Some(taken) = way.taken_back {
            Some(match way.landed_on {
                true => format!("{taken} It waits for a submit."),
                false => format!("{taken} It waits for a new approval or a submit."),
            })
        } else if says(A_SUBMIT) {
            Some(format!(
                "Nobody submitted this commit into {branch}. It is from a branch that sluice \
                 lands on, so an approval does not offer it: sluice takes it once {submit} runs."
            ))
        } else if says(A_WORD) {
            Some(format!(
                "Nobody offered this commit into {branch}. sluice takes it once {submit} runs, or \
                 once somebody who may push approves it."
            ))
        } else {
            None
        };
        let needs = (!named.is_empty()).then(|| {
            format!(
                "Needs {} on this commit before sluice takes it.",
                named.join(", ")
            )
        });
        let parts: Vec<String> = offer.into_iter().chain(needs).collect();
        parts.join(" ")
    };
    let mut summary = vec![words];
    summary.extend(skips(branch, &waits_for));
    (title, summary, waits_for)
}

/// What a waiting pull request shows: `way` names the acts that bring it
/// back, and `queue` is its queue on the host that posts it.
fn waiting(way: &Way<'_>, missing: &[String], forecast: Option<String>, mut queue: Queue) -> Shown {
    let (title, mut summary, waits_for) = waiting_words(way, missing);
    let mut lines = skips(way.branch, &waits_for);
    if let Some(f) = forecast {
        summary.push(f.replacen("forecast:", "Forecast:", 1));
        lines.push(f);
    }
    queue.waits_for = waits_for;
    Shown {
        posting: Posting {
            text: None,
            status: Status::Queued,
            title,
            summary: summed(&queue, &summary.join("\n\n")),
        },
        lines,
    }
}

/// One of a group intake has not taken, which waits for what it lacks
/// itself, or else for the rest of its group: `way` names the acts that
/// offer it, and `queue` is its queue on the host that posts it.
fn waiting_in_group(
    way: &Way<'_>,
    missing: &[String],
    g: &Bound,
    forecast: Option<String>,
    mut queue: Queue,
) -> Shown {
    let together = format!(
        "One of a group of {} submitted together, which sluice takes only all together, once \
         each is ready.",
        g.n
    );
    let (title, mut summary, waits_for) = if missing.is_empty() {
        let on = g.on.join(", ");
        (
            format!("waiting for its group: {on}"),
            vec![format!("{together} It waits for {on}.")],
            vec![format!("its group: {on}")],
        )
    } else {
        let (title, mut summary, waits_for) = waiting_words(way, missing);
        summary.push(together);
        (title, summary, waits_for)
    };
    let mut lines = skips(way.branch, &waits_for);
    if let Some(f) = forecast {
        summary.push(f.replacen("forecast:", "Forecast:", 1));
        lines.push(f);
    }
    queue.waits_for = waits_for;
    Shown {
        posting: Posting {
            text: None,
            status: Status::Queued,
            title,
            summary: summed(&queue, &summary.join("\n\n")),
        },
        lines,
    }
}

/// A pull request queued on `branch` behind `ahead`, as each is named on a
/// pull request: `queue` is its queue on the host that posts it.
fn queued(branch: &str, ahead: &[String], queue: Queue) -> Shown {
    let title = if ahead.is_empty() {
        format!("queued: next on {branch}")
    } else {
        format!("queued behind {}", ahead.join(", "))
    };
    Shown {
        posting: Posting {
            text: None,
            status: Status::Queued,
            summary: summed(
                &queue,
                &format!("In {branch}'s queue; it lands once its combination passes."),
            ),
            title,
        },
        lines: Vec::new(),
    }
}

/// A pull request whose submission waits while `branch` holds on `check`,
/// whose key names `file`, which its combination does not have as the check
/// read it: `queue` is its queue on the host that posts it. Nobody is
/// blamed, so it is no failure
/// (`a-key-the-tree-does-not-bear-out-holds-the-branch@96f536086318`).
fn held_shown(branch: &str, check: &str, file: &str, queue: Queue) -> Shown {
    Shown {
        posting: Posting {
            text: None,
            status: Status::Queued,
            summary: summed(
                &queue,
                &format!(
                    "{branch} holds on `{check}`, and nobody is blamed: `{check}` read \
                     `{file}`, which this pull request's combination does not have as \
                     `{check}` read it. It is tested again once a revision of {branch} \
                     changes `{check}`'s inputs."
                ),
            ),
            title: format!("waiting: {branch} holds on {check}, which read {file}"),
        },
        lines: Vec::new(),
    }
}

/// A queued pull request that sits out of each landing, GitHub not having said
/// since `since` whether it may land; or, where `of` names one, not having
/// said it of that request, submitted in one act with this one. `queue` is its
/// queue on the host that posts it. It keeps its place and lacks nothing, so
/// its block waits for nothing.
fn unanswered_shown(since: DateTime<Utc>, of: Option<u64>, queue: Queue) -> Shown {
    let since = since.format("%Y-%m-%d %H:%M UTC");
    let (on, why) = match of {
        None => (
            String::new(),
            "GitHub has not said whether this pull request may still land.".to_string(),
        ),
        Some(n) => (
            format!(" for #{n}"),
            format!(
                "GitHub has not said whether #{n} may still land, and this pull request was \
                 submitted together with it."
            ),
        ),
    };
    Shown {
        posting: Posting {
            text: None,
            status: Status::Queued,
            title: format!("waiting for GitHub's answer{on} since {since}"),
            summary: summed(
                &queue,
                &format!(
                    "{why} It keeps its place in the queue, nobody is blamed, and the pull \
                     requests submitted apart from it go on. sluice asks GitHub again, and goes \
                     on with this one once GitHub answers."
                ),
            ),
        },
        lines: Vec::new(),
    }
}

/// A submitted pull request's state in the queue, `status` the branch's
/// queue, whose order names what it is queued behind, and whose hold on a
/// key says what it waits on where it keeps it: `queue` is its queue on the
/// host that posts it.
fn queue_shown(
    branch: &str,
    e: &Submission,
    status: &sluice_core::Status,
    names: &BTreeMap<u64, String>,
    queue: Queue,
) -> Shown {
    let hold = status
        .key_held
        .as_ref()
        .filter(|h| h.keeps(&status.submissions).contains(&e.id));
    if let Some(h) = hold {
        return held_shown(branch, &h.check, &h.file, queue);
    }
    match (&e.tested, e.state) {
        (Some(t), State::Testing | State::Passed | State::Landing) => {
            let title = format!("testing {}", combination(branch, &t.submissions, names));
            Shown {
                posting: Posting {
                    text: None,
                    status: Status::InProgress,
                    summary: summed(
                        &queue,
                        &format!(
                            "sluice is testing `{}`, {branch} with what is ahead of it.",
                            t.combination.short()
                        ),
                    ),
                    title,
                },
                lines: Vec::new(),
            }
        }
        _ => {
            let ahead: Vec<String> = ahead_in(e, status)
                .iter()
                .map(|x| name(x.id, names))
                .collect();
            queued(branch, &ahead, queue)
        }
    }
}

/// What became of a submission, from its record or its notification.
enum Outcome {
    Landed {
        landed_as: Rev,
        /// Beside the queue, with no check run.
        beside: bool,
        /// Beside the queue, the result that covers the revision it landed
        /// on; `None` otherwise, and in outcomes recorded before it.
        covered_by: Option<CoveringVerdict>,
    },
    Failed {
        tasks: Vec<String>,
        logs: Vec<(String, String)>,
        combination: Rev,
        ids: Vec<u64>,
        timed_out: bool,
    },
    Conflict {
        paths: Vec<String>,
        with: Vec<String>,
    },
    /// The forge refused its landing.
    Refused { words: String },
    /// Its branch holds on a key, and it waits: no outcome of its own.
    Held { check: String, file: String },
}

impl Outcome {
    fn of(sub: &Submission) -> Result<Outcome> {
        Ok(match sub.state {
            State::Landed => Outcome::Landed {
                landed_as: sub.landed_as.clone().unwrap_or_else(|| sub.head.clone()),
                beside: sub.beside == Some(sluice_core::records::Beside::Landed),
                covered_by: sub.covered_by.clone(),
            },
            State::Failed => {
                let t = sub
                    .tested
                    .as_ref()
                    .ok_or_else(|| anyhow!("submission {} was blamed untested", sub.id))?;
                Outcome::Failed {
                    tasks: sub.failed.iter().map(|f| f.task.clone()).collect(),
                    logs: sub
                        .failed
                        .iter()
                        .filter_map(|f| Some((f.task.clone(), f.log.clone()?)))
                        .collect(),
                    combination: t.combination.clone(),
                    ids: t.submissions.clone(),
                    timed_out: sub.result.as_deref() == Some("timed out"),
                }
            }
            State::Conflict => {
                let c = sub
                    .conflict
                    .as_ref()
                    .ok_or_else(|| anyhow!("submission {} conflicts with nothing", sub.id))?;
                Outcome::Conflict {
                    paths: c.paths.clone(),
                    with: c.with.iter().map(|w| name_of(w.id, &w.from)).collect(),
                }
            }
            other => bail!("submission {} is {}", sub.id, other.word()),
        })
    }

    fn decided(decided: &Decided) -> Outcome {
        match decided.clone() {
            Decided::Landed {
                landed_as,
                beside,
                covered_by,
            } => Outcome::Landed {
                landed_as,
                beside,
                covered_by,
            },
            Decided::Failed {
                failed,
                combination,
                submissions,
                timed_out,
                logs,
            } => Outcome::Failed {
                tasks: failed,
                logs: logs.into_iter().map(|l| (l.task, l.text)).collect(),
                combination,
                ids: submissions,
                timed_out,
            },
            Decided::Conflict { paths, with } => Outcome::Conflict {
                paths,
                with: with.iter().map(|w| name_of(w.id, &w.from)).collect(),
            },
            Decided::Refused { words } => Outcome::Refused { words },
            Decided::Held { check, file } => Outcome::Held { check, file },
        }
    }

    /// The state the submission's record names for it.
    fn state(&self) -> State {
        match self {
            Outcome::Landed { .. } => State::Landed,
            Outcome::Failed { .. } => State::Failed,
            Outcome::Conflict { .. } => State::Conflict,
            Outcome::Refused { .. } => State::Refused,
            Outcome::Held { .. } => State::Waiting,
        }
    }
}

/// What became of a submission, on its pull request: `queue` is its queue
/// on the host that posts it.
fn outcome_shown(branch: &str, o: &Outcome, names: &BTreeMap<u64, String>, queue: Queue) -> Shown {
    let (status, title, summary) = match o {
        Outcome::Held { check, file } => return held_shown(branch, check, file, queue),
        Outcome::Landed {
            landed_as,
            beside: false,
            ..
        } => (
            Status::Success,
            format!("landed as {}", landed_as.short()),
            format!("Landed on {branch} as `{}`.", landed_as.short()),
        ),
        // No required check reads its changes; the result that covers it
        // named as its landing commit names it, where the outcome
        // carries it.
        Outcome::Landed {
            landed_as,
            beside: true,
            covered_by,
        } => (
            Status::Success,
            format!("landed as {} beside the queue", landed_as.short()),
            format!(
                "Landed on {branch} as `{}` beside the queue, with no check run: no required \
                 check reads its changes.{}",
                landed_as.short(),
                covered_by
                    .as_ref()
                    .map(|c| format!(
                        " Covered by the result at `{}`, {}.",
                        c.at.short(),
                        sluice_core::text::verdict_words(&c.result, c.ran, c.replayed)
                    ))
                    .unwrap_or_default()
            ),
        ),
        Outcome::Failed {
            tasks,
            combination: c,
            ids,
            timed_out,
            ..
        } => (
            Status::Failure,
            if *timed_out {
                format!("{BLAMED}timed out")
            } else {
                format!("{BLAMED}{}", tasks.join(", "))
            },
            format!(
                "`{}` failed on {} (`{}`), and this pull request is to blame.",
                tasks.join("`, `"),
                combination(branch, ids, names),
                c.short()
            ),
        ),
        Outcome::Refused { words } => (
            Status::Failure,
            "held: the forge refused its landing".to_string(),
            format!("Passed; the forge refused its landing on {branch}, and it is held: {words}"),
        ),
        Outcome::Conflict { paths, with } if paths.is_empty() && with.is_empty() => (
            Status::Failure,
            format!("{CONFLICTED}shares no commit with {branch}"),
            format!("It shares no commit with {branch}, so git can not merge it."),
        ),
        Outcome::Conflict { paths, with } => (
            Status::Failure,
            format!("{CONFLICTED}{}", paths.join(", ")),
            format!(
                "`{}` conflicts with {}.",
                paths.join("`, `"),
                if with.is_empty() {
                    branch.to_string()
                } else {
                    with.join(", ")
                }
            ),
        ),
    };
    Shown {
        posting: Posting {
            text: None,
            status,
            title,
            summary: summed(&queue, &summary),
        },
        lines: Vec::new(),
    }
}

/// The comment on a pull request sent back; none for a landing, and none
/// for one that waits on a hold, which asks nothing of it. It names each act
/// that brings the request back, as `way` gives them: sluice marked one that
/// a submit opened a draft.
fn comment(way: &Way<'_>, o: &Outcome, names: &BTreeMap<u64, String>) -> Option<String> {
    let branch = way.branch;
    let submit = way.submit();
    let drafted = way.ours.then(|| {
        let way = Way {
            left: Some(Why::SentBack),
            ..*way
        };
        format!("sluice marked it a draft. {}", way.back())
    });
    // What submits a fix to one opened by hand, and what the same commits.
    let offered = match way.landed_on {
        true => format!("submit it by {submit}"),
        false => format!("submit it by {submit} or have somebody who may push approve it"),
    };
    let same = match way.landed_on {
        true => String::new(),
        false => " To submit the same commits again, submit them, have them approved again, or \
                   have somebody who may push mark this pull request a draft and then ready for \
                   review."
            .to_string(),
    };
    let again = match &drafted {
        Some(d) => d.clone(),
        None => format!("Push a fix, then {offered}.{same}"),
    };
    match o {
        Outcome::Landed { .. } | Outcome::Held { .. } => None,
        Outcome::Refused { words } => Some(format!(
            "The forge refused this pull request's landing on {branch}, and it is held: \
             {words}\n\nPush a change that the forge takes, and sluice forms it again; or the \
             operator pushes the landing again once the forge's rule allows it."
        )),
        Outcome::Failed {
            tasks,
            logs,
            combination: c,
            ids,
            timed_out,
        } => {
            let mut s = if *timed_out {
                format!(
                    "sluice sent this pull request back: {} (`{}`) timed out, and it is to blame.",
                    combination(branch, ids, names),
                    c.short()
                )
            } else {
                format!(
                    "sluice sent this pull request back: `{}` failed on {} (`{}`), and it is to blame.",
                    tasks.join("`, `"),
                    combination(branch, ids, names),
                    c.short()
                )
            };
            if !logs.is_empty() {
                s.push_str("\n\nThe logs, on the host that runs sluice:\n");
                for (task, at) in logs {
                    s.push_str(&format!("\n- `{task}`: `{at}`"));
                }
            }
            s.push_str(&format!("\n\n{again}"));
            Some(s)
        }
        Outcome::Conflict { paths, with } => {
            let way = match &drafted {
                Some(d) => format!("Merge or rebase onto {branch}. {d}"),
                None => format!("Merge or rebase onto {branch} and push, then {offered}.{same}"),
            };
            if paths.is_empty() && with.is_empty() {
                return Some(format!(
                    "sluice sent this pull request back: it shares no commit with {branch}, so \
                     git can not merge it.\n\n{way}"
                ));
            }
            Some(format!(
                "sluice sent this pull request back: it no longer merges with what is ahead of \
                 it. `{}` conflicts with {}.\n\n{way}",
                paths.join("`, `"),
                if with.is_empty() {
                    branch.to_string()
                } else {
                    with.join(", ")
                }
            ))
        }
    }
}

/// Whether `branch` holds `head`: at `tip`, its revision as last fetched,
/// and, where that lacks it, as an act's ask of its remote brings it, so a
/// landing another queue made is never read as a pull request closed
/// without landing.
fn holds_now(s: &Sluice<'_>, branch: &str, tip: &Rev, head: &Rev) -> Result<bool> {
    let b = s.seams().branch;
    if b.contains(tip, head)? {
        return Ok(true);
    }
    b.ask(branch)?;
    match b.held(branch)? {
        Some(now) => b.contains(&now, head),
        None => Ok(false),
    }
}

/// The branch seam, each branch fetched once: an intake pass fetches the
/// branch for each pull request it forecasts and submits, and one fetch
/// serves them all. Built for one pass, so no revision outlives it.
struct FetchedOnce<'a> {
    branch: &'a dyn Branch,
    fetched: Mutex<BTreeMap<String, Option<Rev>>>,
}

impl Branch for FetchedOnce<'_> {
    fn fetch(&self, branch: &str) -> Result<Option<Rev>> {
        if let Some(r) = self.fetched.locked().get(branch) {
            return Ok(r.clone());
        }
        let r = self.branch.fetch(branch)?;
        self.fetched.locked().insert(branch.into(), r.clone());
        Ok(r)
    }

    fn ask(&self, branch: &str) -> Result<()> {
        self.branch.ask(branch)
    }

    fn ask_older(&self, branch: &str, age: std::time::Duration) -> Result<()> {
        self.branch.ask_older(branch, age)
    }

    fn held(&self, branch: &str) -> Result<Option<Rev>> {
        self.branch.held(branch)
    }

    fn named(&self, branch: &str, revision: &str) -> Result<sluice_seams::Named> {
        self.branch.named(branch, revision)
    }

    fn named_here(&self, branch: &str, revision: &str) -> Result<sluice_seams::Named> {
        self.branch.named_here(branch, revision)
    }

    fn shortened(&self, short: &str) -> Result<sluice_seams::Named> {
        self.branch.shortened(short)
    }

    fn copy(&self, branch: &str) -> Result<HostCopy> {
        self.branch.copy(branch)
    }

    fn level(&self, branch: &str, expected: Option<&Rev>, to: &Rev) -> Result<Moved> {
        self.branch.level(branch, expected, to)
    }

    fn read_file(&self, rev: &Rev, path: &str) -> Result<Option<Vec<u8>>> {
        self.branch.read_file(rev, path)
    }

    fn form(&self, onto: &Rev, head: &Rev) -> Result<Formed> {
        self.branch.form(onto, head)
    }

    fn merges(&self, onto: &Rev, head: &Rev) -> Result<sluice_seams::Merges> {
        self.branch.merges(onto, head)
    }

    fn contesting(
        &self,
        onto: &Rev,
        head: &Rev,
        paths: &[String],
        most: usize,
    ) -> Result<(Vec<sluice_seams::ContestingCommit>, usize)> {
        self.branch.contesting(onto, head, paths, most)
    }

    fn commit(&self, branch: &str, commit: &LandingCommit) -> Result<Rev> {
        self.branch.commit(branch, commit)
    }

    fn contains(&self, tip: &Rev, rev: &Rev) -> Result<bool> {
        self.branch.contains(tip, rev)
    }

    fn message(&self, rev: &Rev) -> Result<String> {
        self.branch.message(rev)
    }

    fn lacked(&self, onto: &Rev, head: &Rev) -> Result<Vec<Rev>> {
        self.branch.lacked(onto, head)
    }

    fn merge_base(&self, a: &Rev, b: &Rev) -> Result<Option<Rev>> {
        self.branch.merge_base(a, b)
    }

    fn changed_in(&self, from: &Rev, to: &Rev, folder: &str) -> Result<Vec<String>> {
        self.branch.changed_in(from, to, folder)
    }

    fn may_write_workflows(&self, branch: &str) -> Result<Option<bool>> {
        self.branch.may_write_workflows(branch)
    }

    fn landed_by(&self, tip: &Rev, rev: &Rev) -> Result<Option<Rev>> {
        self.branch.landed_by(tip, rev)
    }

    fn remote(&self, branch: &str) -> Result<Option<String>> {
        self.branch.remote(branch)
    }

    fn lead(&self, branch: &str) -> Result<Option<Holder>> {
        self.branch.lead(branch)
    }

    fn take_lead(&self, branch: &str, by: &Holder, over: Over<'_>) -> Result<sluice_seams::Taken> {
        self.branch.take_lead(branch, by, over)
    }

    fn move_to(&self, branch: &str, by: &Holder, expected: &Rev, to: &Rev) -> Result<Landed> {
        self.branch.move_to(branch, by, expected, to)
    }

    fn make(&self, branch: &str, at: &Rev) -> Result<Moved> {
        self.branch.make(branch, at)
    }

    fn remove(&self, branch: &str, by: &Holder, expected: &Rev) -> Result<Landed> {
        self.branch.remove(branch, by, expected)
    }

    fn revisions_of(&self, name: &str) -> Result<Vec<Rev>> {
        self.branch.revisions_of(name)
    }

    fn spelling(&self) -> Result<sluice_seams::Spelling> {
        self.branch.spelling()
    }

    fn names(&self) -> Result<Vec<String>> {
        self.branch.names()
    }

    fn spelled(&self, branch: &str) -> Result<Option<String>> {
        self.branch.spelled(branch)
    }

    fn set_aside(&self, branch: &str, to: &str, by: &Holder, expected: &Rev) -> Result<Landed> {
        self.branch.set_aside(branch, to, by, expected)
    }
}

/// `seams` with the branch read once, for one pass.
fn once<'a>(seams: Seams<'a>, memo: &'a FetchedOnce<'a>) -> Seams<'a> {
    Seams {
        branch: memo,
        ..seams
    }
}

/// `rows` with `lead`, the host that keeps their branch; `None` where there
/// are none.
fn across_of(lead: Option<String>, rows: Vec<AcrossRow>) -> Option<Across> {
    (!rows.is_empty()).then(|| Across {
        taken_in_by: lead.map(|host| TakenInBy { host }),
        pull_requests: rows,
    })
}

impl crate::PullRequests for Pulls {
    fn request_of(&self, place: &str) -> Option<u64> {
        number(place)
    }

    fn handed_over(&self, sub: &Submission) -> bool {
        handed_over(sub)
    }

    fn across(&self, seams: Seams<'_>, clock: &dyn Clock, branch: &str) -> Result<Option<Across>> {
        let s = Sluice::new(seams, clock);
        // A branch on its remote that this host does not keep.
        let Some((t, lead)) = self.away_from(&s, branch)? else {
            return Ok(None);
        };
        let repo = &t.repo;
        let follows = self.kept.follows(repo, branch).requests;
        if follows.is_empty() {
            return Ok(None);
        }
        // A read that cannot be made is warned of, and the request shown as
        // the host last read it.
        let warn = |e: &anyhow::Error| crate::telemetry::warn(&format!("sluice: warning: {e:#}"));
        let forge = self.forge(branch).map_err(|e| warn(&e)).ok();
        let now = clock.now();
        let read = |n: u64, kept: Follow| {
            match forge.map(|forge| self.read_followed(forge, repo, branch, n, now)) {
                Some(Ok(Some(f))) => f,
                // GitHub has no such pull request: followed no longer.
                Some(Ok(None)) => Follow {
                    open: false,
                    ..kept
                },
                Some(Err(e)) => {
                    warn(&e.context(format!("reading #{n} into {branch}")));
                    kept
                }
                None => kept,
            }
        };
        // One read merged or closed is kept until a status or a wait has
        // said so, which lets it go; one the queue holds at its head
        // goes now.
        let (rows, _) = self.across_rows(&s, branch, follows, read)?;
        let held: Vec<u64> = self
            .kept
            .follows(repo, branch)
            .requests
            .keys()
            .copied()
            .filter(|n| !rows.iter().any(|r| r.pull_request == *n))
            .collect();
        self.unfollow(repo, branch, &held);
        Ok(across_of(lead, rows))
    }

    fn kept_across(
        &self,
        seams: Seams<'_>,
        clock: &dyn Clock,
        branch: &str,
    ) -> Result<Option<Across>> {
        // The branch's policy read from git once while its revision stands,
        // across the reader's ticks.
        let s = Sluice::new(seams, clock).keeping(&self.policies);
        // A branch on its remote that this host does not keep, and the lead
        // its records name, read with no process: the rows are read again
        // only once the kept follows or the lead moved.
        let away = self.away_from(&s, branch)?;
        let Some(((t, lead), modified)) = away.and_then(|(t, lead)| {
            let modified = self.kept.follows_modified(&t.repo, branch)?;
            Some(((t, lead), modified))
        }) else {
            self.kept_across.locked().remove(branch);
            return Ok(None);
        };
        if let Some(k) = self.kept_across.locked().get(branch) {
            if k.modified == modified && k.lead == lead {
                return Ok(k.across.clone());
            }
        }
        let follows = self.kept.follows(&t.repo, branch).requests;
        let (rows, gone) = self.across_rows(&s, branch, follows, |_, kept| kept)?;
        // What a status shows of one read merged or closed says so once: it
        // is followed no longer, and the next status shows no row for it.
        self.unfollow(&t.repo, branch, &gone);
        let across = across_of(lead.clone(), rows);
        self.kept_across.locked().insert(
            branch.to_string(),
            KeptAcross {
                modified,
                lead,
                across: across.clone(),
            },
        );
        Ok(across)
    }

    fn branches(&self, seams: Seams<'_>) -> Result<Vec<String>> {
        let Some(default) = self.refs.default_branch()? else {
            return Ok(Vec::new());
        };
        // At its revision as the host holds it, with no fetch, and read
        // from git once while that revision stands, its refusal in the same
        // words; a read that failed is made again.
        let Some(rev) = seams.branch.held(&default)? else {
            return Ok(Vec::new());
        };
        let kept = match &*self.default_policy.locked() {
            Some((at, decided)) if *at == rev => Some(decided.clone()),
            _ => None,
        };
        let decided = match kept {
            Some(d) => d,
            None => {
                let decided = match seams.branch.read_file(&rev, POLICY_PATH)? {
                    None => Ok(None),
                    Some(bytes) => std::str::from_utf8(&bytes)
                        .map_err(anyhow::Error::from)
                        .and_then(Policy::parse)
                        .map(Some)
                        .map_err(|e| format!("{e:#}")),
                };
                *self.default_policy.locked() = Some((rev, decided.clone()));
                decided
            }
        };
        let Some(policy) = decided.map_err(|words| anyhow!(words))? else {
            return Ok(Vec::new());
        };
        let mut names = self.refs.branch_names()?;
        names.extend(
            policy
                .branches
                .iter()
                .map(|(p, _)| p.clone())
                .filter(|p| !p.contains('*')),
        );
        names.sort();
        names.dedup();
        // A branch refused alone, one taking pull requests on records each
        // host keeps among them, is passed by: its round and its status say
        // its refusal.
        let mut out = Vec::new();
        for n in names {
            if let Ok(Some(r)) = policy.rules_for(&n) {
                if r.pull_requests.is_some() {
                    out.push(n);
                }
            }
        }
        Ok(out)
    }

    fn intake(&self, seams: Seams<'_>, clock: &dyn Clock, branch: &str) -> Result<crate::Intake> {
        let memo = FetchedOnce {
            branch: seams.branch,
            fetched: Mutex::default(),
        };
        let s = Sluice::new(once(seams, &memo), clock)
            .keeping(&self.policies)
            .as_peer(self.peer.clone());
        self.causes.locked().clear();
        self.asked.store(false, std::sync::atomic::Ordering::SeqCst);
        let takes = self.take_in(&s, clock, branch);
        let causes = std::mem::take(&mut *self.causes.locked());
        Ok(crate::Intake {
            takes: takes?,
            asked: self.asked.load(std::sync::atomic::Ordering::SeqCst),
            causes,
        })
    }

    fn settle(&self, seams: Seams<'_>, clock: &dyn Clock, branch: &str) -> Result<crate::Intake> {
        let memo = FetchedOnce {
            branch: seams.branch,
            fetched: Mutex::default(),
        };
        let s = Sluice::new(once(seams, &memo), clock)
            .keeping(&self.policies)
            .as_peer(self.peer.clone());
        self.causes.locked().clear();
        let settled = self.settle_in(&s, branch);
        let causes = std::mem::take(&mut *self.causes.locked());
        settled?;
        Ok(crate::Intake {
            takes: true,
            asked: false,
            causes,
        })
    }

    fn elsewhere(&self, branch: &str) -> bool {
        self.away.locked().contains_key(branch)
    }

    fn open(
        &self,
        seams: Seams<'_>,
        clock: &dyn Clock,
        head: &SubmitHead,
        branch: &str,
        subject: Option<&str>,
        priority: i64,
        expects: Option<&str>,
    ) -> Result<Result<Opened, SubmitRefusal>> {
        let expects: Vec<String> = expects.map(str::to_owned).into_iter().collect();
        Ok(
            match self.opening(
                seams,
                clock,
                std::slice::from_ref(head),
                branch,
                &[subject],
                priority,
                &expects,
            )? {
                Ok(mut opened) => Ok(opened.remove(0)),
                Err(GroupRefused::Worktrees(mut refused)) => Err(refused.remove(0).1),
                Err(GroupRefused::Short { .. }) => {
                    bail!("a submit of one head read its pull request's conditions")
                }
            },
        )
    }

    fn open_group(
        &self,
        seams: Seams<'_>,
        clock: &dyn Clock,
        worktrees: &[String],
        subjects: &[String],
        branch: &str,
        priority: i64,
        expects: &[String],
    ) -> Result<Result<Vec<Opened>, GroupRefused>> {
        if !expects.is_empty() && expects.len() != worktrees.len() {
            bail!(
                "a group submit to {branch} gives {} commits for {} worktrees",
                expects.len(),
                worktrees.len()
            );
        }
        // One subject per worktree, in their order, or none.
        let subjects: Vec<Option<&str>> = if subjects.is_empty() {
            vec![None; worktrees.len()]
        } else if subjects.len() == worktrees.len() {
            subjects.iter().map(|s| Some(s.as_str())).collect()
        } else {
            bail!(
                "a group submit to {branch} gives {} subjects for {} worktrees",
                subjects.len(),
                worktrees.len()
            );
        };
        let heads: Vec<SubmitHead> = worktrees
            .iter()
            .cloned()
            .map(SubmitHead::Worktree)
            .collect();
        self.opening(seams, clock, &heads, branch, &subjects, priority, expects)
    }

    fn find(
        &self,
        seams: Seams<'_>,
        clock: &dyn Clock,
        branch: &str,
        worktree: &str,
    ) -> Result<Option<u64>> {
        let session = seams.driver.session(worktree)?;
        let s = Sluice::new(seams, clock);
        let Some(t) = self.target(&s, branch)? else {
            return Ok(None);
        };
        let forge = self.forge(branch)?;
        let head_ref = &session.from.worktree;
        if let Some(p) = forge
            .pulls(&t.repo, branch)?
            .into_iter()
            .find(|p| &p.head_ref == head_ref && p.from_repo(&t.repo))
        {
            return Ok(Some(p.number));
        }
        // Landed and closed: its entry has the head this worktree submits.
        let head = s.submitted_head(&session)?.head;
        Ok(s.history(branch)?
            .iter()
            .rev()
            .filter(|x| x.head == head)
            .find_map(|x| number(&x.from.worktree)))
    }

    /// One read of the pull request, conditional as every read is and kept
    /// for the follows after it.
    fn holds(&self, seams: Seams<'_>, clock: &dyn Clock, branch: &str, n: u64) -> Result<bool> {
        let s = Sluice::new(seams, clock);
        let Some(t) = self.target(&s, branch)? else {
            return Ok(false);
        };
        let forge = self.forge(branch)?;
        let pull = forge.pull(&t.repo, n)?;
        let held = pull.as_ref().is_some_and(|p| p.base == branch);
        let latest = self.latest_of(&s, branch, &[place(n)])?.remove(&place(n));
        let seen = Seen {
            at: clock.now(),
            pull,
            again: None,
            entry: entry_of(latest.as_ref()),
        };
        self.seen.locked().insert(n, seen);
        Ok(held)
    }

    /// By the submit's record on its head as this host keeps it or GitHub
    /// holds it, else by its reviews, each only as far as a submission that
    /// left the queue at that head did not end it; the reads of a submit's
    /// own status.
    fn unoffered(
        &self,
        seams: Seams<'_>,
        clock: &dyn Clock,
        branch: &str,
        n: u64,
    ) -> Result<Option<&'static str>> {
        let s = Sluice::new(seams, clock);
        let Some(t) = self.target(&s, branch)? else {
            return Ok(None);
        };
        let forge = self.forge(branch)?;
        let Some(p) = forge.pull(&t.repo, n)?.filter(|p| p.open) else {
            return Ok(None);
        };
        let left = self.left_at_head(&s, branch, &p)?;
        let kept = self.kept.readings(&t.repo, branch).requests.remove(&n);
        let mut r = kept.unwrap_or_default();
        let offers = |r: &Reading| self.record(branch, &p, r).is_some_and(|w| w.offers);
        if left.is_none() && offers(&r) {
            return Ok(None);
        }
        self.own_checks(forge, &t.repo, &p, &mut r)?;
        if left.is_none() && offers(&r) {
            return Ok(None);
        }
        // Its policy is read at its head, which somebody else may have
        // pushed: fetched where this host lacks it.
        let head = self.fetch_head(&*self.pushed(&t.remote)?, &p)?;
        let landed_on = s.rules_in_force(&p.head_ref, &head)?.is_some();
        let timeline = || {
            forge
                .timeline(&t.repo, n)
                .with_context(|| format!("reading {}'s timeline", place(n)))
        };
        let since = match &left {
            Some(e) => {
                r.timeline = Some(timeline()?);
                let log = Line::read_log(&s.seams().state.read(branch)?)?;
                Some(self.since_left(forge, &t.repo, &p, e, &log, landed_on, &mut r)?)
            }
            None => None,
        };
        if submitted_word(self.record(branch, &p, &r).as_ref(), since.as_ref()).is_some() {
            return Ok(None);
        }
        if landed_on {
            return Ok(Some(A_SUBMIT));
        }
        let reviews = forge
            .reviews(&t.repo, n)
            .with_context(|| format!("reading {}'s reviews", place(n)))?;
        let given = approvals_as_word(&p, &reviews, t.conditions.reviews, since.as_ref());
        if given.is_empty() {
            return Ok(Some(A_WORD));
        }
        let based = match &r.timeline {
            Some(t) => t.based,
            None => timeline()?.based,
        };
        let word = approved_word(&given, t.conditions.reviews, based, None);
        Ok(word.is_none().then_some(A_WORD))
    }

    /// Each pull request's word is read afresh, but where a submit gave it
    /// and the policy asks for no review: nobody takes that word back at
    /// GitHub. Read as intake reads it, by the one query, or alone where that
    /// is refused, so the two never count one approval differently.
    fn withheld(
        &self,
        seams: Seams<'_>,
        clock: &dyn Clock,
        branch: &str,
        subs: &[&Submission],
    ) -> BTreeMap<u64, String> {
        let requests: Vec<(u64, &Submission)> = subs
            .iter()
            .filter_map(|e| Some((number(&e.from.worktree)?, *e)))
            .collect();
        if requests.is_empty() {
            return BTreeMap::new();
        }
        let s = Sluice::new(seams, clock).as_peer(self.peer.clone());
        let now = clock.now();
        let read = self.words_now(&s, now, branch, &requests);
        let read = read.unwrap_or_else(|e| {
            let why = format!("its word could not be read: {e:#}");
            let unread = |(_, e): &(u64, &Submission)| (e.id, (SatOut::Unread(now), why.clone()));
            requests.iter().map(unread).collect()
        });
        if read.is_empty() {
            return BTreeMap::new();
        }
        // The next intake asks at once.
        let asks = self.target(&s, branch).and_then(|t| match t {
            Some(t) => self.kept.moved(&t.repo, branch, now),
            None => Ok(()),
        });
        if let Err(e) = asks {
            crate::telemetry::warn(&format!("sluice: warning: {e:#}"));
        }
        let mut out = self.out.locked();
        read.into_iter()
            .map(|(id, (sat_out, why))| {
                let key = (branch.to_string(), id);
                // One that GitHub has not answered for yet waits since it
                // first did.
                let waits = matches!(out.get(&key), Some(SatOut::Unread(_)));
                if !(waits && matches!(sat_out, SatOut::Unread(_))) {
                    out.insert(key, sat_out);
                }
                (id, why)
            })
            .collect()
    }

    fn sitting_out(&self, branch: &str, subs: &[&Submission]) -> BTreeSet<u64> {
        let out = self.out.locked();
        subs.iter()
            .map(|e| e.id)
            .filter(|id| out.contains_key(&(branch.to_string(), *id)))
            .collect()
    }

    /// By the reflog of the session's own branch, which held the head, and
    /// the submit's record there, which names nobody.
    fn unnamed_own(
        &self,
        seams: Seams<'_>,
        clock: &dyn Clock,
        sub: &Submission,
        session: &Session,
    ) -> Result<bool> {
        let from = &session.from.worktree;
        let Some(n) = number(&sub.from.worktree) else {
            return Ok(false);
        };
        if self.submitter(&session.from).is_some() || !self.refs.held_by_branch(from, &sub.head)? {
            return Ok(false);
        }
        let s = Sluice::new(seams, clock);
        let Some(t) = self.target(&s, &sub.branch)? else {
            return Ok(false);
        };
        let forge = self.forge(&sub.branch)?;
        if forge.pull(&t.repo, n)?.is_none_or(|p| &p.head_ref != from) {
            return Ok(false);
        }
        let posted = forge.posted_all(&t.repo, sub.head.as_str())?;
        Ok(posted
            .iter()
            .filter_map(SubmitRecord::read)
            .any(|r| r.request == n && r.head == sub.head.0 && r.by.is_none()))
    }

    fn offered_again(
        &self,
        seams: Seams<'_>,
        clock: &dyn Clock,
        branch: &str,
        n: u64,
    ) -> Result<bool> {
        let s = Sluice::new(seams, clock);
        let Some(t) = self.target(&s, branch)? else {
            return Ok(false);
        };
        let forge = self.forge(branch)?;
        let Some(p) = forge.pull(&t.repo, n)?.filter(|p| p.open) else {
            return Ok(false);
        };
        match self.left_at_head(&s, branch, &p)? {
            Some(e) => self.brought_back(&s, forge, &t, branch, &p, &e),
            None => Ok(false),
        }
    }

    fn follow(
        &self,
        seams: Seams<'_>,
        clock: &dyn Clock,
        branch: &str,
        n: u64,
    ) -> Result<Followed> {
        let s = Sluice::new(seams, clock);
        let Some(t) = self.target(&s, branch)? else {
            bail!("{branch} takes no pull requests");
        };
        let forge = self.forge(branch)?;
        // GitHub is asked about the request no more often than once in a
        // quarter of the host's interval; between, what it last said.
        let now = clock.now();
        // A branch another host keeps on its remote, as its records name
        // their lead, is followed by GitHub's word and sluice's check on
        // the request's head at the host's one pace, naming that host; a
        // wait runs no intake to find it so.
        match self.kept_elsewhere(&s, &t, branch)? {
            Some(keeper) => {
                self.away
                    .locked()
                    .insert(branch.to_string(), keeper.clone());
                return self.follow_across(forge, &t, branch, n, now, keeper.as_deref());
            }
            None => {
                self.away.locked().remove(branch);
            }
        }
        // What GitHub last said stands only while the request's entry here
        // stands as it was then: once its entry moved, as a closing read at
        // a discovery withdraws it, the request is read again, so no wait
        // decides on what GitHub said before it.
        let latest = self.latest_of(&s, branch, &[place(n)])?.remove(&place(n));
        let entry = entry_of(latest.as_ref());
        let fresh = self
            .seen
            .locked()
            .get(&n)
            .filter(|seen| now - seen.at < self.discovery / 4 && seen.entry == entry)
            .map(|seen| seen.pull.clone());
        let pull = match fresh {
            Some(pull) => pull,
            None => {
                let pull = forge.pull(&t.repo, n)?;
                let seen = Seen {
                    at: now,
                    pull: pull.clone(),
                    again: None,
                    entry,
                };
                self.seen.locked().insert(n, seen);
                pull
            }
        };
        let status = s.status(branch)?;
        if let Some(e) = &latest {
            let current = pull.as_ref().is_none_or(|p| p.head == e.head.0);
            if current && matches!(e.state, State::Landed | State::Failed | State::Conflict) {
                // Sent back on this head, and offered or marked ready since:
                // intake takes it again, so that verdict is no longer its
                // outcome.
                let again = match &pull {
                    Some(p) if p.open && e.state != State::Landed => {
                        let asked = self.seen.locked().get(&n).and_then(|seen| seen.again);
                        match asked {
                            Some(again) => again,
                            None => {
                                let again = self.brought_back(&s, forge, &t, branch, p, e)?;
                                if let Some(seen) = self.seen.locked().get_mut(&n) {
                                    seen.again = Some(again);
                                }
                                again
                            }
                        }
                    }
                    _ => false,
                };
                if !again {
                    return Ok(Followed::Done(e.clone(), names(&status.submissions)));
                }
            }
        }
        if !pull.as_ref().is_some_and(|p| p.open) {
            // Closed as the branch took its head, whichever landing took it:
            // landed, as the commit that landed it. The branch is read as the
            // last ask of its remote fetched it, and, where that lacks the
            // head, as the remote holds it now, never from the host's copy
            // alone: a closing read so is the submission's end, an act, which
            // asks within the floor; a read that fails is the follow's error,
            // never a closing.
            if let Some(e) = latest.filter(|e| e.state != State::Landed) {
                let branches = s.seams().branch;
                let landed = |tip: Option<Rev>| match tip {
                    Some(tip) => branches.landed_by(&tip, &e.head),
                    None => Ok(None),
                };
                let to = match landed(branches.held(branch)?)? {
                    Some(to) => Some(to),
                    None => {
                        branches.ask(branch)?;
                        landed(branches.held(branch)?)?
                    }
                };
                if let Some(to) = to {
                    let landed = Submission {
                        state: State::Landed,
                        landed_as: Some(to),
                        landed_elsewhere: true,
                        ..e
                    };
                    return Ok(Followed::Done(landed, names(&status.submissions)));
                }
            }
            return Ok(Followed::Closed);
        }
        // Taken in on the head it has now, and undecided: the submission
        // a submit that does not wait answers with, and a wait follows.
        let submission = latest
            .filter(|e| !e.state.is_out() && pull.as_ref().is_some_and(|p| p.head == e.head.0));
        let names = names(&status.submissions);
        // As this process last showed it, else as the host last posted it.
        let shown = (self.shown.locked().get(&n))
            .map(|shown| (shown.posting.title.clone(), shown.lines.clone()));
        let (title, lines) = match shown {
            Some(shown) => shown,
            None => {
                let posted = self
                    .kept
                    .readings(&t.repo, branch)
                    .requests
                    .remove(&n)
                    .filter(|r| pull.as_ref().is_some_and(|p| r.head == p.head))
                    .and_then(|mut r| r.posted.remove(SLUICE_CHECK));
                match posted {
                    Some(p) => (p.posting.title, Vec::new()),
                    None => ("waiting".into(), Vec::new()),
                }
            }
        };
        Ok(Followed::Open {
            title,
            lines,
            taken_in_by: None,
            queue: None,
            submission,
            names,
            head: pull.as_ref().map(|p| p.head.clone()),
            draft: pull.as_ref().is_some_and(|p| p.draft),
        })
    }
}

/// Where a pull request at `head` stands, read on a host that does not take
/// its branch's pull requests in, from `posting`, sluice's check on its
/// head, as [`told`] reads it, and its draft mark, never from the check's
/// status (`a-host-follows-a-request-by-sluices-check-on-its-head`): GitHub
/// keeps a check run completed once it was, and takes only the words of a
/// queued or in-progress posting after (switchboard-kit #268). Landed is
/// landed, and failed or in conflict sent back. Held for the next submit is
/// sent back while the pull request is a draft, which only a ready mark
/// ends, the next submit's or a person's; once one has, the request waits
/// for `host`, which the branch's intake mark names, to read it again.
/// Whether that mark offers its head is not read here: a submit's `--status
/// --json` asks [`crate::PullRequests::unoffered`]. Anything else is open
/// as the check says, with the queue it carries and its words beneath, the
/// first line, which says the same as the queue, left out; no check is open
/// and `waiting`. Its `taken_in_by` is left for the caller, which reads the
/// branch's records for the host that keeps it.
fn as_its_check_says(
    posting: Option<Posting>,
    head: &str,
    draft: bool,
    host: Option<&str>,
) -> Followed {
    let open = |title: String, lines: Vec<String>, queue: Option<Queue>| Followed::Open {
        title,
        lines,
        taken_in_by: None,
        queue,
        submission: None,
        names: BTreeMap::new(),
        head: Some(head.to_string()),
        draft,
    };
    let Some(posting) = posting else {
        return open("waiting".into(), Vec::new(), None);
    };
    let queue = queue_of(&posting.summary);
    let sent_back = |conflict: bool, posting: Posting| Followed::SentBack {
        conflict,
        summary: words(&posting.summary),
        title: posting.title,
        head: head.to_string(),
        draft,
    };
    match told(Some(&posting)) {
        Told::Landed => landed_as_it_says(Some(posting), head, draft),
        Told::SentBack { conflict } => sent_back(conflict, posting),
        Told::Held if draft => sent_back(false, posting),
        Told::Held => open(
            match host {
                Some(host) => format!("waiting to be taken in by {host}"),
                None => "waiting to be taken in".into(),
            },
            Vec::new(),
            queue,
        ),
        Told::Open => {
            let said = words(&posting.summary);
            let first = queue.as_ref().map(first_line);
            let rest = first.and_then(|f| said.strip_prefix(&f)).unwrap_or(&said);
            let lines = rest
                .lines()
                .filter(|l| !l.trim().is_empty())
                .map(str::to_string)
                .collect();
            open(posting.title, lines, queue)
        }
    }
}

/// A pull request at `head` landed, while another host takes its
/// branch's pull requests in: titled and summed up as `posting`,
/// sluice's check on its head, says, where it says it landed, and
/// `landed` with no summary otherwise.
fn landed_as_it_says(posting: Option<Posting>, head: &str, draft: bool) -> Followed {
    let (title, summary) = posting
        .filter(|p| p.title.starts_with("landed"))
        .map_or_else(
            || ("landed".into(), String::new()),
            |p| (p.title, words(&p.summary)),
        );
    Followed::Landed {
        title,
        summary,
        head: head.to_string(),
        draft,
    }
}

/// Whether `posting`, sluice's check on an open pull request at `head`,
/// says its submission left the queue: sent back, blamed or in conflict,
/// held for the next submit, draft or not, or withdrawn.
/// [`as_its_check_says`] reads the first three as of a draft, whose held
/// row is sent back, so the reading names no host.
fn left_by_its_check(posting: Option<Posting>, head: &str) -> bool {
    let withdrawn = posting
        .as_ref()
        .and_then(|p| queue_of(&p.summary))
        .is_some_and(|q| q.taken_in && q.state.as_deref() == Some(State::Withdrawn.word()));
    withdrawn
        || matches!(
            as_its_check_says(posting, head, true, None),
            Followed::SentBack { .. }
        )
}

impl Pulls {
    /// `p`'s latest submission into `branch` by this host's records, where it
    /// left the queue at the head `p` has now and did not land.
    fn left_at_head(&self, s: &Sluice<'_>, branch: &str, p: &Pull) -> Result<Option<Submission>> {
        let here = place(p.number);
        let latest = self
            .latest_of(s, branch, std::slice::from_ref(&here))?
            .remove(&here);
        Ok(latest.filter(|e| left_unlanded(e) && e.head.0 == p.head))
    }

    /// Whether an act since `e`, `p`'s submission at its head, was sent back
    /// brings `p` back: a submit, a ready mark by somebody who may push, or
    /// an approval, as [`Pulls::judge`] reads them. Its reviews are read
    /// only where no mark does.
    fn brought_back(
        &self,
        s: &Sluice<'_>,
        forge: &dyn Forge,
        t: &Target,
        branch: &str,
        p: &Pull,
        e: &Submission,
    ) -> Result<bool> {
        if p.draft {
            return Ok(false);
        }
        let log = Line::read_log(&s.seams().state.read(branch)?)?;
        let landed_on = s.rules_in_force(&p.head_ref, &e.head)?.is_some();
        let mut r = Reading {
            timeline: Some(
                forge
                    .timeline(&t.repo, p.number)
                    .with_context(|| format!("reading {}'s timeline", place(p.number)))?,
            ),
            ..Reading::default()
        };
        let since = self.since_left(forge, &t.repo, p, e, &log, landed_on, &mut r)?;
        if since.offered_still() || landed_on {
            return Ok(since.offered_still());
        }
        let reviews = forge
            .reviews(&t.repo, p.number)
            .with_context(|| format!("reading {}'s reviews", place(p.number)))?;
        let needed = t.conditions.reviews;
        Ok(!approvals_as_word(p, &reviews, needed, Some(&since)).is_empty())
    }

    /// Where pull request `n` into `branch` stands while `host` takes its
    /// pull requests in: by GitHub's word and sluice's check on its head,
    /// which that host posts, as the host's kept follows hold them, read
    /// again only once a quarter of the host's interval has passed since
    /// any process of the host read them. Merged is landed, and closed and
    /// not merged is closed; otherwise it is as [`as_its_check_says`] reads
    /// the check, never as the conclusion GitHub keeps for it. A request
    /// said to be landed or closed is followed no longer. One still open
    /// names `host`, the host that keeps the branch.
    fn follow_across(
        &self,
        forge: &dyn Forge,
        t: &Target,
        branch: &str,
        n: u64,
        now: DateTime<Utc>,
        host: Option<&str>,
    ) -> Result<Followed> {
        let repo = &t.repo;
        let Some(f) = self.read_followed(forge, repo, branch, n, now)? else {
            return Ok(Followed::Closed);
        };
        let posting = f.check.map(|p| p.posting);
        let mut followed = if f.merged {
            landed_as_it_says(posting, &f.head, f.draft)
        } else {
            match as_its_check_says(posting, &f.head, f.draft, host) {
                landed @ Followed::Landed { .. } => landed,
                _ if !f.open => Followed::Closed,
                other => other,
            }
        };
        match &mut followed {
            Followed::Landed { .. } | Followed::Closed => self.unfollow(repo, branch, &[n]),
            Followed::Open { taken_in_by, .. } => {
                *taken_in_by = host.map(|host| TakenInBy {
                    host: host.to_string(),
                });
            }
            _ => {}
        }
        Ok(followed)
    }

    /// Pull request `n` into `branch` and sluice's check on its head as the
    /// host's kept follows hold them, where a process of the host read them
    /// within a quarter of its interval; otherwise read from GitHub, each
    /// read conditional on the answer the host keeps for its address, and
    /// kept for every process of the host. The process that finds the read
    /// due claims it under the follows' lock, so no two read it in one
    /// quarter, and gives the claim back where its read failed. `None`:
    /// GitHub has no such pull request, and it is followed no longer.
    fn read_followed(
        &self,
        forge: &dyn Forge,
        repo: &Repo,
        branch: &str,
        n: u64,
        now: DateTime<Utc>,
    ) -> Result<Option<Follow>> {
        let quarter = self.discovery / 4;
        let fresh = |f: &Follow| f.read_at.is_some_and(|at| now - at < quarter);
        let kept = self.kept.follows(repo, branch).requests.remove(&n);
        if let Some(f) = kept.filter(fresh) {
            return Ok(Some(f));
        }
        let claimed = self.kept.change_follows(repo, branch, |follows| {
            match follows.requests.get_mut(&n) {
                Some(f) if fresh(f) => Err(Box::new(f.clone())),
                Some(f) => Ok(f.read_at.replace(now)),
                None => Ok(None),
            }
        })?;
        let before = match claimed {
            Err(read) => return Ok(Some(*read)),
            Ok(before) => before,
        };
        let read = || -> Result<Option<Follow>> {
            let Some(p) = forge.pull(repo, n)? else {
                return Ok(None);
            };
            let check = match p.open || p.merged {
                true => forge.posted(repo, &p.head)?,
                false => None,
            };
            Ok(Some(Follow {
                read_at: Some(now),
                open: p.open,
                merged: p.merged,
                check,
                ..known(&p.head, p.draft, &p.title, &p.head_ref)
            }))
        };
        let read = match read() {
            Ok(read) => read,
            Err(e) => {
                let _ = self.kept.change_follows(repo, branch, |follows| {
                    if let Some(f) = follows.requests.get_mut(&n) {
                        if f.read_at == Some(now) {
                            f.read_at = before;
                        }
                    }
                });
                return Err(e);
            }
        };
        // What was read is kept only into the follow this read claimed. A
        // status or a wait that let the request go while it was read has
        // said its end, so it stays let go; a process that followed it
        // again or read it since keeps what it wrote.
        self.kept.change_follows(repo, branch, |follows| {
            match (&read, follows.requests.get_mut(&n)) {
                (Some(f), Some(kept)) if kept.read_at == Some(now) => *kept = f.clone(),
                (Some(_), _) => {}
                (None, _) => {
                    follows.requests.remove(&n);
                }
            }
        })?;
        Ok(read)
    }

    /// Follow each of `known` into `branch`, by number, as this host's own
    /// act on it left it: what was read of one at the same head stands, and
    /// the next process to follow one at a new head reads it. A follow that
    /// could not be kept is warned of, and the act stands.
    fn follow_known(&self, repo: &Repo, branch: &str, known: Vec<(u64, Follow)>) {
        let kept = self.kept.change_follows(repo, branch, |follows| {
            for (n, k) in known {
                match follows.requests.get_mut(&n) {
                    Some(f) if f.head == k.head => {
                        f.open = true;
                        f.draft = k.draft;
                        if !k.title.is_empty() {
                            f.title = k.title;
                        }
                        if !k.from.is_empty() {
                            f.from = k.from;
                        }
                    }
                    _ => {
                        follows.requests.insert(n, k);
                    }
                }
            }
        });
        if let Err(e) = kept {
            crate::telemetry::warn(&format!("sluice: warning: {e:#}"));
        }
    }

    /// A row for each of `follows` into `branch` whose submission this
    /// host's queue does not hold at its head, as `read` gives it from what
    /// was kept of it, and the numbers to follow no longer: those the queue
    /// holds at their head, and those found merged or closed, which are
    /// shown `landed` or `closed without landing`. "Held" is the request's
    /// latest submission here at its head, in any state, past one this host
    /// handed over.
    fn across_rows(
        &self,
        s: &Sluice<'_>,
        branch: &str,
        follows: BTreeMap<u64, Follow>,
        mut read: impl FnMut(u64, Follow) -> Follow,
    ) -> Result<(Vec<AcrossRow>, Vec<u64>)> {
        let places: Vec<String> = follows.keys().map(|n| place(*n)).collect();
        let latest = self.latest_of(s, branch, &places)?;
        let held = |n: u64, head: &str| latest.get(&place(n)).is_some_and(|e| e.head.0 == head);
        let (mut rows, mut gone) = (Vec::new(), Vec::new());
        for (n, kept) in follows {
            // One the branch's queue holds at its head is followed no
            // longer; the queue shows it.
            if held(n, &kept.head) {
                gone.push(n);
                continue;
            }
            let f = read(n, kept);
            if held(n, &f.head) {
                gone.push(n);
                continue;
            }
            // The check's fields decide over its words.
            let posting = f.check.as_ref().map(|p| &p.posting);
            let state = if f.merged || told(posting) == Told::Landed {
                gone.push(n);
                crate::ACROSS_LANDED.to_string()
            } else if !f.open {
                gone.push(n);
                crate::ACROSS_CLOSED.to_string()
            } else {
                posting.map_or_else(|| "waiting".into(), |p| p.title.clone())
            };
            rows.push(AcrossRow {
                pull_request: n,
                queue: posting.and_then(|p| queue_of(&p.summary)),
                state,
                title: f.title,
                from: f.from,
                head: f.head,
                draft: f.draft,
                read_at: f.read_at,
            });
        }
        Ok((rows, gone))
    }

    /// `branch`'s pull requests and where they are, where its records are
    /// on its remote and this host does not keep it, with the host its
    /// records name as keeping it, `None` where none does yet; `None` where
    /// the branch takes none, its records are each host's own, or this host
    /// keeps it.
    fn away_from(&self, s: &Sluice<'_>, branch: &str) -> Result<Option<(Target, Option<String>)>> {
        let Some(t) = self.target(s, branch)? else {
            return Ok(None);
        };
        Ok(self.kept_elsewhere(s, &t, branch)?.map(|lead| (t, lead)))
    }

    /// Where `t`'s branch's records are on its remote and this host does
    /// not keep it, the host those records name as keeping it, as this host
    /// last fetched them, `None` where none does yet; `None` (the outer)
    /// where this host keeps it or each host keeps its own. Read with
    /// nothing written, so a wait may ask it.
    fn kept_elsewhere(
        &self,
        s: &Sluice<'_>,
        t: &Target,
        branch: &str,
    ) -> Result<Option<Option<String>>> {
        if !t.signed {
            return Ok(None);
        }
        let lead = s.lead_of(branch)?;
        Ok((lead.as_deref() != Some(self.peer.name.as_str())).then_some(lead))
    }

    /// Follow `numbers` into `branch` no longer, writing the kept follows
    /// only where they hold one of them; one that could not be let go is
    /// warned of.
    fn unfollow(&self, repo: &Repo, branch: &str, numbers: &[u64]) {
        let follows = self.kept.follows(repo, branch);
        if !numbers.iter().any(|n| follows.requests.contains_key(n)) {
            return;
        }
        let kept = self.kept.change_follows(repo, branch, |follows| {
            for n in numbers {
                follows.requests.remove(n);
            }
        });
        if let Err(e) = kept {
            crate::telemetry::warn(&format!("sluice: warning: {e:#}"));
        }
    }

    /// Every head read before anything is pushed, and a refusal for each
    /// refused; then, in order, each request marked one of the group before
    /// its head reaches it: an open request's description written for its
    /// head before its branch is pushed, a new one opened a draft with it
    /// once its branch is. Then the group is taken whole or left drafts
    /// ([`Pulls::take_act`]). One head is marked one of no group and marked
    /// ready, for intake to take on its conditions. Each head's of
    /// `subjects`, one per head, titles its request where given. A worktree
    /// is read through the driver's session; a branch named, through the
    /// core's, the branch as its remote holds it, so nothing of the folder
    /// the command runs in is read and nothing is pushed.
    #[allow(clippy::too_many_arguments)]
    fn opening(
        &self,
        seams: Seams<'_>,
        clock: &dyn Clock,
        heads: &[SubmitHead],
        branch: &str,
        subjects: &[Option<&str>],
        priority: i64,
        expects: &[String],
    ) -> Result<Result<Vec<Opened>, GroupRefused>> {
        let s = Sluice::new(seams, clock);
        let mut refused = Vec::new();
        // Each head read, by the name it was given, with the head a branch
        // named submits, read with it.
        let mut read: Vec<(&str, Session, Option<SubmittedHead>)> = Vec::new();
        for head in heads {
            let name = head.name();
            let (session, submitted) = match head {
                SubmitHead::Worktree(worktree) => (seams.driver.session(worktree)?, None),
                SubmitHead::Branch(named) => match s.named_session(named, branch)? {
                    Ok((session, submitted)) => (session, Some(submitted)),
                    Err(r) => {
                        refused.push((name.to_string(), r));
                        continue;
                    }
                },
            };
            let before = read
                .iter()
                .find(|(n, s, _)| *n == name || s.from.worktree == session.from.worktree);
            if let Some((earlier, _, _)) = before {
                refused.push((
                    name.to_string(),
                    SubmitRefusal::NamedTwice(earlier.to_string()),
                ));
            } else if session.detached {
                refused.push((name.to_string(), SubmitRefusal::Detached));
            } else if !session.dirty.is_empty() {
                refused.push((
                    name.to_string(),
                    SubmitRefusal::Dirty(session.dirty.clone()),
                ));
            }
            read.push((name, session, submitted));
        }
        let target = self.target(&s, branch)?;
        if target.is_none() {
            for h in heads {
                refused.push((h.name().to_string(), SubmitRefusal::NotManaged));
            }
        }
        let (Some(t), true) = (target, refused.is_empty()) else {
            return Ok(Err(GroupRefused::Worktrees(refused)));
        };
        if let Err(why) = s.check_approvals(branch, &t.tip)? {
            let of = heads.iter().map(|h| (h.name().to_string(), why.clone()));
            return Ok(Err(GroupRefused::Worktrees(of.collect())));
        }
        // A branch sluice lands on is asked for as its remote holds it, and
        // nothing is pushed; only a branch it lands on nowhere is. A branch
        // named was read so already.
        let submitted = read
            .iter()
            .map(|(_, session, named)| match named {
                Some(head) => Ok(head.clone()),
                None => s.submitted_head(session),
            })
            .collect::<Result<Vec<_>>>()?;
        // What is compared is what the act pushes and offers, and intake takes
        // no other commit.
        for ((head, given), at) in heads.iter().zip(expects).zip(&submitted) {
            if let Some(other) = s.other_head(head, given, &at.head)? {
                refused.push((head.name().to_string(), SubmitRefusal::OtherHead(other)));
            }
        }
        if !refused.is_empty() {
            return Ok(Err(GroupRefused::Worktrees(refused)));
        }
        // Refused before anything is pushed or opened: each head that changes
        // a workflow where this computer may not, then each whose tree fails
        // the settings check, then each place its runner keeps a
        // required check out of CI in. A branch named has no place to ask,
        // so its settings alone are read.
        for ((name, _, _), at) in read.iter().zip(&submitted) {
            if let Err(r) = s.check_workflows(&at.head, branch, &t.tip)? {
                refused.push((name.to_string(), r));
            }
        }
        if !refused.is_empty() {
            return Ok(Err(GroupRefused::Worktrees(refused)));
        }
        let mut warnings = Vec::new();
        for ((name, session, _), at) in read.iter().zip(&submitted) {
            match s.check_settings(session, &at.head, branch, &t.tip)? {
                Ok(w) => warnings.push(w),
                Err(r) => refused.push((name.to_string(), r)),
            }
        }
        if !refused.is_empty() {
            return Ok(Err(GroupRefused::Worktrees(refused)));
        }
        for ((name, session, _), warned) in read.iter().zip(&mut warnings) {
            match s.check_kept_out(session, branch, &t.tip)? {
                Ok(w) => warned.extend(w),
                Err(r) => refused.push((name.to_string(), r)),
            }
        }
        if !refused.is_empty() {
            return Ok(Err(GroupRefused::Worktrees(refused)));
        }
        let forge = self.forge(branch)?;
        let _lock = self.wait_lock(branch)?;
        let open = forge.open_pulls(&t.repo)?;
        // The open requests from a branch, the one into `branch` first: a
        // push to it moves each, whichever branch it is into.
        let open_from = |head_ref: &str| -> Vec<&Pull> {
            let mut from: Vec<&Pull> = open
                .iter()
                .filter(|p| p.head_ref == head_ref && p.from_repo(&t.repo))
                .collect();
            from.sort_by_key(|p| p.base != branch);
            from
        };
        let existing = |head_ref: &str| {
            let first = open_from(head_ref).into_iter().next();
            first.filter(|p| p.base == branch)
        };
        // Everybody reads what a submit posts, so a name the public may not
        // read stays off GitHub.
        let submitter = |from: &Submitter| self.submitter(from);
        // Refused before the first edit or push: a head that lacks what its
        // branch holds, by a request open from it, into whichever branch, or,
        // where none is open, on the remote, which the push would take off
        // it. What it was read at is the push's lease, so a commit that
        // reached the branch since refuses the push; an empty one is the
        // branch's absence.
        let mut leases: BTreeMap<String, Rev> = BTreeMap::new();
        for ((name, session, _), submitted) in read.iter().zip(&submitted) {
            if submitted.from_remote {
                continue;
            }
            let from = &session.from.worktree;
            let pushed = self.pushed(&t.remote)?;
            let mut held = Vec::new();
            for p in open_from(from) {
                held.push((Some(p.number), Rev::new(&p.head)));
            }
            if held.is_empty() {
                let src = format!("refs/heads/{from}");
                let dst = format!("refs/sluice/{}/submitted-over", pushed.name());
                let at = pushed.fetch_ref(&src, &dst)?;
                // What the branch it goes into holds already is not lost.
                let lands = match &at {
                    Some(at) => seams.branch.contains(&t.tip, at)?,
                    None => false,
                };
                leases.insert(from.clone(), at.clone().unwrap_or_else(|| Rev::new("")));
                held.extend(at.filter(|_| !lands).map(|at| (None, at)));
            } else {
                leases.insert(from.clone(), held[0].1.clone());
            }
            let by = submitter(&session.from);
            for (request, at) in held {
                if at == submitted.head {
                    continue;
                }
                if let Some(n) = request {
                    let p = open.iter().find(|p| p.number == n);
                    self.fetch_head(&*pushed, p.expect("an open request"))?;
                }
                let by = by.as_deref();
                let held = match request {
                    Some(n) => BranchHeld::Request(n),
                    None => BranchHeld::Branch {
                        remote: t.remote.clone(),
                        branch: from.clone(),
                        at: at.clone(),
                    },
                };
                let lacks =
                    self.lacks_head(seams, forge, &t, from, held, &at, &submitted.head, by)?;
                if let Some(r) = lacks {
                    refused.push((name.to_string(), r));
                    break;
                }
            }
        }
        if !refused.is_empty() {
            return Ok(Err(GroupRefused::Worktrees(refused)));
        }
        let n = read.len();
        let token = group_token(clock.now(), &submitted[0].head);
        let mut opened = Vec::new();
        // Each request as the act leaves it, and when its last submission
        // left the queue, for the group's taking.
        let mut acted = Vec::new();
        // What sluice's app holds on each head, its word among it.
        let mut words = Vec::new();
        for (k, (((_, session, _), submitted), &subject)) in
            read.iter().zip(&submitted).zip(subjects).enumerate()
        {
            let head_ref = session.from.worktree.clone();
            let head = &submitted.head;
            let agent = submitter(&session.from);
            let agent = agent.as_deref();
            let group = (n > 1).then(|| Group {
                token: token.clone(),
                k: k + 1,
                n,
                head: head.0.clone(),
            });
            let existing = existing(&head_ref);
            let push = || -> Result<()> {
                if !submitted.from_remote {
                    self.pushed(&t.remote)?
                        .push_branch(head, &head_ref, leases.get(&head_ref))?;
                }
                Ok(())
            };
            // The description of the head submitted, its commits' messages
            // as many as GitHub holds; the head is in the repository's
            // objects before it is pushed.
            let messages = self.refs.messages(&t.tip, head)?;
            let compare = compare_address(&t.repo, branch, &head_ref);
            let body = description(&messages, agent, priority, group.as_ref(), &compare);
            let (pull, word) = match existing {
                Some(p) => {
                    // A subject retitles a request sluice opened, never one
                    // a person opened; none leaves the title as it is.
                    let title = match subject {
                        Some(s) if s != p.title && p.author == forge.login(&t.repo)? => Some(s),
                        _ => None,
                    };
                    // A description a person wrote or edited keeps its
                    // text; who did is asked only where it would change.
                    let theirs =
                        p.body != body
                            && forge.described_by_another(&t.repo, p.number).with_context(
                                || format!("reading who wrote #{}'s description", p.number),
                            )?;
                    let body = match theirs {
                        true => marked_beneath(&p.body, agent, priority, group.as_ref()),
                        false => body,
                    };
                    if p.body != body || title.is_some() {
                        forge.edit(&t.repo, p.number, title, &body)?;
                    }
                    push()?;
                    let title = title.map_or_else(|| p.title.clone(), String::from);
                    (
                        Pull {
                            body,
                            title,
                            ..p.clone()
                        },
                        "updated",
                    )
                }
                None => {
                    push()?;
                    // Titled by what lands, the subject or the branch's name,
                    // never a commit's message
                    // (`a-request-sluice-opens-is-titled-by-what-lands`).
                    let title = subject.unwrap_or(&head_ref);
                    // A group's request is opened a draft, which the act
                    // marks ready only once it takes the group.
                    let p = forge.open(&t.repo, branch, &head_ref, title, &body, n > 1)?;
                    (p, "opened")
                }
            };
            let number = pull.number;
            let mut said = format!("{word} #{number}: {} · commit {}", pull.title, head.short());
            if !submitted.from_remote {
                said = format!("pushed {head_ref} · {said}");
            }
            // The submit is its submitter's act. The submission on an older
            // head, or at another priority than the one named now, leaves
            // the queue, withdrawn by the submit itself, and a
            // ready mark follows the latest leaving, so intake reads the
            // act as given.
            let here = place(number);
            let latest = s.latest_of(branch, std::slice::from_ref(&here))?;
            if let Some(e) = latest
                .get(&here)
                .filter(|e| !e.state.is_out() && e.state != State::Landing)
                // A group's own write replaces one at another priority.
                .filter(|e| e.head != *head || (n == 1 && e.priority != priority))
            {
                // Landing since it was read: it lands, and the new head waits.
                match s.withdraw_on(&e.branch, e.id, &Requester::Session(e.from.agent.clone()))? {
                    Ok(Withdrew::Now) => {
                        said.push_str(&format!(" · withdrew its submission {}", e.id));
                    }
                    Ok(Withdrew::Asked {
                        branch,
                        state,
                        lead,
                    }) => {
                        let why = crate::words::asked_out(e.id, &branch, state, lead.as_deref());
                        said.push_str(&format!(" · {why}; sluice wait {} tells its end", e.id));
                    }
                    Ok(Withdrew::Already) | Err(_) => {}
                }
            }
            let latest = s
                .latest_of(branch, std::slice::from_ref(&here))?
                .remove(&here);
            let log = Line::read_log(&s.seams().state.read(branch)?)?;
            let left = latest.filter(left_unlanded).map(|e| acts_from(&log, &e));
            // A submit takes again a request sent back or held for it, draft
            // or not, whichever host takes the branch's requests in; where
            // another does, this host's records hold no submission of it
            // that left the queue, and a request out of draft is held there
            // all the same (a request opened by hand, or one sent back
            // before that host's pass marked it a draft). So sluice's check
            // on the head it held before the push says, read once on the
            // submitter's own act; a new request, a draft or one whose
            // leaving this host's records give reads nothing. A check that
            // says anything else leaves the request as it is, never a draft
            // even for a moment, since a draft mark withdraws what the other
            // host queued.
            let sent_back = match existing {
                Some(p) if n == 1 && !p.draft && left.is_none() => {
                    let posted = forge.posted(&t.repo, &p.head)?;
                    left_by_its_check(posted.map(|p| p.posting), &p.head)
                }
                _ => false,
            };
            // The word stands on the head before the ready mark, so no host
            // sees the head ready that nobody offered; one of a group is
            // offered once the whole act is.
            let record = SubmitRecord {
                request: number,
                head: head.0.clone(),
                into: branch.to_string(),
                by: agent.map(str::to_string),
                priority,
                group: group.map(|g| GroupPlace {
                    id: g.token,
                    place: g.k,
                    of: g.n,
                }),
                offers: n == 1,
            };
            let mut word = Reading::default();
            let name = SubmitRecord::check(branch);
            post_check(forge, &t.repo, &head.0, &name, &record.posting(), &mut word)
                .with_context(|| not_offered(&head_ref, &head.0))?;
            let check = word.posted[&name].id;
            // Another host may have seen the head before its word, and
            // marked the request a draft: read once, it is marked ready.
            let draft = match n {
                1 => forge.pull(&t.repo, number)?.map_or(pull.draft, |p| p.draft),
                _ => pull.draft,
            };
            if n == 1 && (draft || left.is_some() || sent_back) {
                mark_ready(forge, &t.repo, number, draft, left)?;
                said.push_str(" · marked ready for review");
            }
            words.push((number, head.0.clone(), word));
            opened.push(Opened {
                number,
                head: head.clone(),
                said,
                copy: submitted.copy.clone(),
                submission: None,
            });
            acted.push(Acted {
                pull: Pull {
                    head: head.0.clone(),
                    ..pull
                },
                left,
                record,
                check,
            });
        }
        // Where another host keeps the branch, as its records name their
        // lead, this host follows each request the act opened, updated or
        // marked ready.
        let away = match t.signed {
            true => s.lead_of(branch)?.is_some_and(|h| h != self.peer.name),
            false => false,
        };
        if away {
            let follows = acted
                .iter()
                .map(|Acted { pull: p, .. }| {
                    (
                        p.number,
                        known(&p.head, n > 1 && p.draft, &p.title, &p.head_ref),
                    )
                })
                .collect();
            self.follow_known(&t.repo, branch, follows);
        } else {
            // This host's next pass knows each head's record, a draft's
            // too, which it reads by the list alone.
            let kept = self.kept.change_readings(&t.repo, branch, |kept| {
                for (number, head, word) in words {
                    let r = kept.requests.entry(number).or_insert_with(|| Reading {
                        head,
                        ..Reading::default()
                    });
                    (r.posted_on, r.posted) = (word.posted_on, word.posted);
                }
            });
            if let Err(e) = kept {
                crate::telemetry::warn(&format!("sluice: warning: {e:#}"));
            }
        }
        let taken = if n > 1 {
            let names: Vec<String> = heads.iter().map(|h| h.name().to_string()).collect();
            self.take_act(&s, forge, &t, branch, &names, priority, &acted, opened)?
        } else {
            Ok(opened)
        };
        // The host's next pass asks for the branch's pull requests at once,
        // the ones this act opened, updated or marked ready among them.
        if let Err(e) = self.kept.moved(&t.repo, branch, clock.now()) {
            crate::telemetry::warn(&format!("sluice: warning: {e:#}"));
        }
        // How the host's copy differs, and why the runner could not be asked,
        // beneath what the act did.
        let beneath = |mut opened: Vec<Opened>| {
            for (o, warnings) in opened.iter_mut().zip(&warnings) {
                if let Some(copy) = &o.copy {
                    o.said.push('\n');
                    o.said.push_str(&crate::copy_differs_line(copy));
                }
                for w in warnings {
                    o.said.push_str(&format!("\nwarning: {w}"));
                }
            }
            opened
        };
        Ok(match taken {
            Ok(opened) => Ok(beneath(opened)),
            Err(GroupRefused::Short { opened, short }) => Err(GroupRefused::Short {
                opened: beneath(opened),
                short,
            }),
            Err(refused) => Err(refused),
        })
    }

    /// The name of `from` that everybody may read, if it has one.
    fn submitter(&self, from: &Submitter) -> Option<String> {
        let machine = crate::profiles::checks::hostname();
        let on = from.host.as_deref().unwrap_or_default();
        public_name(&from.agent, &[&self.peer.name, &machine, on])
    }

    /// The refusal of a submit of `head` by `by` that would take commits off
    /// the branch `from`, which holds `at`, on this host too, as `held` says,
    /// by a request open from it into any branch, or on the remote: `head`
    /// lacks `at`, and that is no work of the submitter's own, which they may
    /// rebase or amend. It is theirs where a submit's record on it is in their
    /// name, taken or not, and the worktree's own branch stood at it once; a
    /// name is not enough, since two people with none share their branch's,
    /// and a name the public may not read is on no record: then the record
    /// names nobody, and the reflog alone tells whose it is. What of that
    /// cannot be read says nothing for them.
    #[allow(clippy::too_many_arguments)]
    fn lacks_head(
        &self,
        seams: Seams<'_>,
        forge: &dyn Forge,
        t: &Target,
        from: &str,
        held: BranchHeld,
        at: &Rev,
        head: &Rev,
        by: Option<&str>,
    ) -> Result<Option<SubmitRefusal>> {
        if seams.branch.contains(head, at)? {
            return Ok(None);
        }
        let own = || -> Result<bool> {
            // Whichever request it was submitted in: it is the head's.
            let posted = forge.posted_all(&t.repo, at.as_str())?;
            let submitted = posted
                .iter()
                .filter_map(SubmitRecord::read)
                .any(|r| r.head == at.0 && r.by.as_deref() == by);
            Ok(submitted && self.refs.held_by_branch(from, at)?)
        };
        match own() {
            Ok(true) => return Ok(None),
            Ok(false) => {}
            Err(e) => crate::telemetry::warn(&format!(
                "sluice: warning: whether what {from} holds is the submitter's own work is not \
                 known: {e:#}"
            )),
        }
        let lacked = seams.branch.lacked(head, at)?;
        let first = lacked
            .iter()
            .take(NAMED_COMMITS)
            .map(|rev| {
                let message = seams.branch.message(rev)?;
                let subject = message.lines().next().unwrap_or_default().trim();
                Ok((rev.clone(), subject.to_string()))
            })
            .collect::<Result<Vec<_>>>()?;
        Ok(Some(SubmitRefusal::LacksHead {
            held,
            missing: lacked.len(),
            first,
        }))
    }

    /// The head of pull request `worktree`, `pull/<n>`, as intake read it
    /// this round, fetched from its remote; never dirty, never detached;
    /// its agent who offered its head, by the word intake took it on, or its
    /// author where that names nobody; and the branch it was opened from,
    /// for a reader to find its worktree.
    pub fn session(&self, worktree: &str) -> Result<Session> {
        let k = self.known.locked().get(worktree).cloned().ok_or_else(|| {
            anyhow!(
                "{worktree} is a pull request, which only intake submits, and it has not read it"
            )
        })?;
        let pushed = self.pushed(&k.remote)?;
        let head = self.fetch_head(&*pushed, &k.pull)?;
        Ok(Session {
            head,
            from: Submitter {
                agent: k.by.clone().unwrap_or_else(|| k.pull.author.clone()),
                worktree: worktree.into(),
                path: None,
                head: Some(k.pull.head_ref.clone()),
                host: None,
                session: None,
            },
            dirty: Vec::new(),
            detached: false,
        })
    }

    /// Post the outcome on the pull request's head and, when it is sent
    /// back, comment once: delivered to the request once posted. An entry
    /// intake has not read this round holds no request here, and is not
    /// delivered; the next intake shows it, from its record.
    pub fn notify(&self, n: &Notification) -> Result<Delivery> {
        let Some(e) = self.entries.locked().get(&n.submission).cloned() else {
            return Ok(Delivery::Undelivered {
                why: format!("no pull request is held for submission {}", n.submission),
            });
        };
        let to = place(e.number);
        let forge = self.forge(&n.branch)?;
        let names: BTreeMap<u64, String> = self
            .entries
            .locked()
            .iter()
            .map(|(id, e)| (*id, format!("#{}", e.number)))
            .collect();
        let outcome = Outcome::decided(&n.decided);
        // Decided, so out of the queue, with nothing ahead of it; one that
        // waits on a hold is shown with what is ahead of it by intake.
        let queue = Queue {
            host: self.peer.name.clone(),
            taken_in: true,
            submission: Some(n.submission),
            state: Some(outcome.state().word().to_string()),
            ahead: Vec::new(),
            waits_for: Vec::new(),
        };
        let shown = outcome_shown(&n.branch, &outcome, &names, queue);
        // A pull request that landed is closed, so no intake reads it
        // again: its report is posted with the outcome. What the host keeps
        // of the request says what is posted already.
        let log_lines = self.log_lines.locked().get(&n.branch).copied().flatten();
        let reading = |f: &mut dyn FnMut(&mut Reading) -> Result<()>| -> Result<()> {
            self.kept.change_readings(&e.repo, &n.branch, |kept| {
                f(kept.requests.entry(e.number).or_default())
            })?
        };
        let before = self
            .kept
            .readings(&e.repo, &n.branch)
            .requests
            .remove(&e.number)
            .unwrap_or_default();
        let let_go =
            self.before_making(&e.repo, &n.branch, e.number, n.report.as_ref(), &before)?;
        reading(&mut |r| {
            // This delivery still holds the reading it let go.
            if let_go {
                r.posted_on = before.posted_on.clone();
            }
            self.show_report(
                forge,
                &e.repo,
                e.number,
                &e.head,
                log_lines,
                &names,
                shown.clone(),
                n.report.as_ref(),
                r,
            )
        })?;
        if matches!(outcome, Outcome::Landed { .. } | Outcome::Held { .. }) {
            return Ok(Delivery::Handed {
                way: "pull-request".into(),
                to,
                confirms: true,
            });
        }
        // Its author, as intake read it this round, says whether a submit
        // opened it.
        let known = self
            .known
            .locked()
            .get(&place(e.number))
            .map(|k| k.pull.clone());
        let pull = match known {
            Some(p) => Some(p),
            None => forge.pull(&e.repo, e.number)?,
        };
        let Some(p) = pull else {
            bail!("GitHub holds no pull request {}", e.number);
        };
        let way = Way {
            branch: &n.branch,
            from: &p.head_ref,
            ours: self.opened_by_sluice(forge, &e.repo, &p)?,
            landed_on: self.landed_on(&p),
            left: Some(Why::SentBack),
            taken_back: None,
        };
        if let Some(body) = comment(&way, &outcome, &names) {
            reading(&mut |r| self.comment_once(forge, &e.repo, e.number, &n.id, &body, r))?;
        }
        Ok(Delivery::Handed {
            way: "pull-request".into(),
            to,
            confirms: true,
        })
    }
}

/// The file name of `branch`'s intake lock, before `.lock`: each `/`
/// written `__`, and one too long for a file name shortened. A branch
/// never holds `~`, which git forbids in a ref, so the mark is in no
/// kept name; 250 bytes and `.lock` are the 255 a file name may hold.
fn lock_name(branch: &str) -> String {
    crate::runs::shortened(branch, branch.replace('/', "__"), "~", 250)
}

#[cfg(test)]
mod long_lists;

#[cfg(test)]
mod tests {
    use super::*;
    use crate::profiles::github::request_refs::GitRefs;

    /// A pull request `number` into `base` at `head`, ready.
    fn open_into(number: u64, base: &str, head: &str) -> Pull {
        Pull {
            number,
            node_id: String::new(),
            title: String::new(),
            body: String::new(),
            author: "person".into(),
            draft: false,
            open: true,
            head: head.into(),
            head_ref: format!("unit/{number}"),
            head_repo: "o/r".into(),
            base: base.into(),
            updated_at: None,
            merged: false,
        }
    }

    /// The repository's list, sent afresh because a bolt's request got a
    /// new head, changes main's list only where main's own requests moved;
    /// a list GitHub answered unchanged changes none.
    #[test]
    fn a_branchs_list_changed_only_where_its_requests_moved() {
        crate::in_kit(|kit, _| {
            let main = Readings {
                requests: [(
                    1,
                    Reading {
                        head: "a1".into(),
                        ..Reading::default()
                    },
                )]
                .into(),
                ..Readings::default()
            };
            let bolt = Readings {
                requests: [(
                    2,
                    Reading {
                        head: "b1".into(),
                        ..Reading::default()
                    },
                )]
                .into(),
                ..Readings::default()
            };
            let listing = Listing {
                at: crate::kit_now(&kit),
                pulls: vec![open_into(1, "main", "a1"), open_into(2, "bolt/x", "b2")],
                changed: true,
            };
            let (mains, changed) = listing.of("main", &main);
            assert_eq!(mains.iter().map(|p| p.number).collect::<Vec<_>>(), [1]);
            assert!(!changed, "main's own request stands");
            let (bolts, changed) = listing.of("bolt/x", &bolt);
            assert_eq!(bolts.iter().map(|p| p.number).collect::<Vec<_>>(), [2]);
            assert!(changed, "the bolt's request has a new head");
            let unchanged = Listing {
                changed: false,
                ..listing
            };
            assert!(!unchanged.of("bolt/x", &bolt).1, "GitHub's 304");
        })
    }
    use crate::profiles::github::fake::FileForge;
    use crate::PullRequests as _;
    use sluice_core::verdict_view::RowResult;

    fn row(system: &str, replayed: bool) -> Row {
        Row {
            task: "cli:build".into(),
            system: Some(system.into()),
            key: Some("k".into()),
            result: RowResult::Passed,
            replayed,
            host: (!replayed).then(|| "box-1".into()),
            signer: Some(if replayed { "earlier" } else { "box" }.into()),
            executor: None,
            took_ms: Some(1_000),
            attempts: None,
            flaky: None,
            not_run: None,
            failed_by: Vec::new(),
            failed_by_left_out: 0,
            unsigned: None,
            unsigned_pass: None,
            settings: Vec::new(),
            log: None,
            quarantined: Vec::new(),
            figures: Default::default(),
        }
    }

    /// Pull request 12 on a GitHub of its own, shown one report after
    /// another on one head, as rounds show it.
    struct Showing {
        pulls: Pulls,
        forge: Arc<FileForge>,
        repo: Repo,
        reading: Reading,
    }

    impl Showing {
        fn new(
            kit: &weir_resident::kit::Kit,
            programs: &crate::programs::Programs,
            name: &str,
        ) -> Self {
            let dir = kit.state().join(name);
            std::fs::create_dir_all(&dir).unwrap();
            let repo = Repo::from_url("https://github.com/o/r.git").unwrap();
            let forge = Arc::new(FileForge::new(&dir.join("github.json"), &repo));
            let pulls = Pulls::new(
                Arc::new(GitRefs::new(
                    &dir,
                    None,
                    Arc::new(retry::Policy::command()),
                    programs.clone(),
                )),
                &dir,
                Some(forge.clone()),
                Kept::new(&dir.join("state")),
                crate::instance::DISCOVERY,
                sluice_core::Peer::default(),
            );
            Showing {
                pulls,
                forge,
                repo,
                reading: Reading::default(),
            }
        }

        /// Show `view`; how many writes to GitHub it took, and the names of
        /// the checks beside `sluice` among them.
        fn show(&mut self, view: &VerdictView) -> (usize, Vec<String>) {
            let writes = |h: &crate::profiles::github::fake::Held| {
                let comments: usize = h.comments.values().map(Vec::len).sum();
                h.posts.len() + h.edits.len() + comments
            };
            let before = self.forge.held().unwrap();
            let shown = queued("main", &[], queue_at("b", None, &status_of(&[])));
            self.pulls
                .show_report(
                    &*self.forge,
                    &self.repo,
                    12,
                    "head",
                    None,
                    &BTreeMap::from([(12, "#12".to_string())]),
                    shown,
                    Some(view),
                    &mut self.reading,
                )
                .unwrap();
            let after = self.forge.held().unwrap();
            let named = after.posts[before.posts.len()..]
                .iter()
                .map(|(_, name, _)| name.clone())
                .filter(|name| name != SLUICE_CHECK)
                .collect();
            (writes(&after) - writes(&before), named)
        }

        /// The check `name` on the head, as GitHub holds it.
        fn check(&self, name: &str) -> Option<Posting> {
            let held = self.forge.held().unwrap();
            held.posted["head"]
                .iter()
                .find(|p| p.name == name)
                .map(|p| p.posting.clone())
        }

        /// A check a sluice from before posted for `task`, sent as each of
        /// `sent` in turn, and kept by the host as it was last sent.
        fn posted_before(&mut self, task: &str, sent: &[(Status, &str)]) {
            let name = format!("sluice / {task}");
            for (status, title) in sent {
                let posting = Posting {
                    status: *status,
                    title: (*title).into(),
                    summary: String::new(),
                    text: None,
                };
                post_check(
                    &*self.forge,
                    &self.repo,
                    "head",
                    &name,
                    &posting,
                    &mut self.reading,
                )
                .unwrap();
            }
        }
    }

    fn view_of(standing: Stands, rows: Vec<Row>) -> VerdictView {
        VerdictView {
            branch: "main".into(),
            id: 12,
            standing,
            combination: Some(Rev::new("c1")),
            on: Some(Rev::new("m0")),
            submissions: vec![12],
            runs: Vec::new(),
            rows,
            tasks: Vec::new(),
            pending: Vec::new(),
            quarantine_unread: None,
        }
    }

    fn landed() -> Stands {
        Stands::Landed {
            landed_as: Rev::new("0cef58d1234"),
            beside: false,
            covered_by: None,
        }
    }

    /// `n` required checks that passed, every other one replayed, on no
    /// system the policy names.
    fn passes(n: usize) -> Vec<Row> {
        (0..n)
            .map(|i| Row {
                task: format!("p{i:03}:test"),
                system: None,
                ..row("", i % 2 == 1)
            })
            .collect()
    }

    /// satisfies: `a-pull-request-shows-one-check-and-one-for-each-that-ended-without-a-pass@b53b878a8954`:
    /// a landing whose every required check passed posts the `sluice` check
    /// and the one comment, for a gate of 5 tasks and of 450 alike, and
    /// nothing while its tasks run and wait.
    #[test]
    fn a_landing_makes_as_many_calls_for_any_gate() {
        crate::in_kit(|kit, programs| {
            for n in [5, 450] {
                let mut on = Showing::new(&kit, &programs, &format!("pulls-landing-{n}"));
                assert_eq!(on.show(&view_of(landed(), passes(n))), (2, vec![]), "{n}");
                assert_eq!(on.show(&view_of(landed(), passes(n))), (0, vec![]), "{n}");

                let mut on = Showing::new(&kit, &programs, &format!("pulls-tested-{n}"));
                let mut testing = view_of(Stands::Testing, passes(1));
                testing.pending = passes(n).into_iter().map(|r| (r.task, None)).collect();
                assert_eq!(on.show(&testing), (2, vec![]), "{n}");
                // The check's text and the comment, each brought up to date.
                assert_eq!(on.show(&view_of(landed(), passes(n))), (2, vec![]), "{n}");
            }
        })
    }

    /// Each required check that ended without a pass gets its own check,
    /// with its key, by its system; one that passed or runs gets none. It
    /// stays a failure that says "formed again" while its candidate forms
    /// again and is tested, naming nothing of the old one, and becomes a
    /// success where the check passes later on the same head.
    #[test]
    fn a_check_for_each_that_ended_without_a_pass() {
        crate::in_kit(|kit, programs| {
            let mut on = Showing::new(&kit, &programs, "pulls-checks");
            let ended = [
                ("linux-x64", RowResult::Failed, "failed"),
                ("linux-arm64", RowResult::Flaky, "flaky"),
                ("macos-arm64", RowResult::TimedOut, "timed out"),
                ("macos-x64", RowResult::Missing, "missing"),
                ("windows-x64", RowResult::NotRun, "could not run"),
            ];
            let mut rows: Vec<Row> = ended
                .iter()
                .map(|(system, result, _)| Row {
                    result: *result,
                    ..row(system, false)
                })
                .collect();
            rows.extend(passes(3));
            let mut blamed = view_of(Stands::Blamed { timed_out: false }, rows);
            blamed.pending = vec![("cli:lint".into(), None)];
            let (calls, named) = on.show(&blamed);
            assert_eq!((calls, named.len()), (7, 5), "{named:?}");
            for (system, _, word) in ended {
                let own = on.check(&format!("sluice / cli:build ({system})")).unwrap();
                assert_eq!(own.status, Status::Failure);
                assert!(own.title.starts_with(word), "{}", own.title);
                assert!(own.summary.contains("\nKey `k`.\n"), "{}", own.summary);
            }
            assert_eq!(on.show(&blamed), (0, vec![]));

            let again = VerdictView {
                combination: None,
                on: None,
                submissions: Vec::new(),
                ..view_of(Stands::FormedAgain, Vec::new())
            };
            assert_eq!(on.show(&again).1.len(), 5);
            for (system, ..) in ended {
                let own = on.check(&format!("sluice / cli:build ({system})"));
                assert_eq!(own, Some(render::formed_again()), "{system}");
            }
            assert_eq!(on.show(&again), (0, vec![]));

            // Under test again, then passed on one system.
            let mut testing = view_of(Stands::Testing, passes(1));
            testing.pending = vec![("cli:build".into(), Some("linux-x64".into()))];
            assert_eq!(on.show(&testing).1, Vec::<String>::new());
            let passed = view_of(Stands::Passed, vec![row("linux-x64", false)]);
            assert_eq!(on.show(&passed).1, ["sluice / cli:build (linux-x64)"]);
            let own = on.check("sluice / cli:build (linux-x64)").unwrap();
            assert_eq!(
                (own.status, own.title.as_str()),
                (Status::Success, "passed · on box-1 · signed by box")
            );
        })
    }

    /// A pull request with 450 checks a sluice from before posted: none
    /// that is completed gets a call, also where its candidate forms again
    /// or that sluice sent it "formed again", which GitHub keeps a success;
    /// one that still reads "testing" is completed once, as its task ends.
    #[test]
    fn checks_from_before_get_no_call_once_completed() {
        crate::in_kit(|kit, programs| {
            let mut on = Showing::new(&kit, &programs, "pulls-before");
            for (i, r) in passes(450).iter().enumerate() {
                let sent: &[(Status, &str)] = match i {
                    0..=9 => &[(Status::InProgress, "testing")],
                    10..=99 => &[
                        (Status::Success, "passed · on box-1"),
                        (Status::Queued, "formed again"),
                    ],
                    _ => &[(Status::Success, "passed · on box-1")],
                };
                on.posted_before(&r.task, sent);
            }
            let none = Vec::<String>::new();
            assert_eq!(on.show(&view_of(Stands::FormedAgain, vec![])).1, none);

            // Five of the ten open ones end; the others still run.
            let mut testing = view_of(Stands::Testing, passes(5));
            testing.pending = passes(450)[5..]
                .iter()
                .map(|r| (r.task.clone(), None))
                .collect();
            let ended = |range: std::ops::Range<usize>| -> Vec<String> {
                range.map(|i| format!("sluice / p{i:03}:test")).collect()
            };
            assert_eq!(on.show(&testing).1, ended(0..5));
            assert_eq!(on.show(&testing), (0, vec![]));
            let (calls, named) = on.show(&view_of(landed(), passes(450)));
            assert_eq!((calls, named), (7, ended(5..10)));
            assert_eq!(on.show(&view_of(landed(), passes(450))), (0, vec![]));
            let held = on.forge.held().unwrap();
            assert!(held.posted["head"]
                .iter()
                .filter(|p| p.name != SLUICE_CHECK)
                .all(|p| p.posting.status == Status::Success));
        })
    }

    /// A request's earlier report is brought up to date: a request whose
    /// earlier head was blamed, and whose new head lands beside the queue,
    /// has its one report comment edited to the landing beside's, which is
    /// also its `sluice` check's text, and no check for a required check on
    /// its new head, since none was run or replayed there.
    #[test]
    fn a_landing_beside_edits_the_requests_report() {
        crate::in_kit(|kit, programs| {
            let dir = kit.state().join("pulls-beside");
            std::fs::create_dir_all(&dir).unwrap();
            let repo = Repo::from_url("https://github.com/o/r.git").unwrap();
            let forge = Arc::new(FileForge::new(&dir.join("github.json"), &repo));
            let pulls = Pulls::new(
                Arc::new(GitRefs::new(
                    &dir,
                    None,
                    Arc::new(retry::Policy::command()),
                    programs.clone(),
                )),
                &dir,
                Some(forge.clone()),
                Kept::new(&dir.join("state")),
                crate::instance::DISCOVERY,
                sluice_core::Peer::default(),
            );
            let mut reading = Reading::default();
            let names = BTreeMap::from([(12, "#12".to_string())]);
            let mut failed = row("linux-x64", false);
            failed.result = RowResult::Failed;
            let blamed = VerdictView {
                branch: "main".into(),
                id: 12,
                standing: Stands::Blamed { timed_out: false },
                combination: Some(Rev::new("c1")),
                on: Some(Rev::new("m0")),
                submissions: vec![12],
                runs: Vec::new(),
                rows: vec![failed],
                tasks: Vec::new(),
                pending: Vec::new(),
                quarantine_unread: None,
            };
            let sent_back = outcome_shown(
                "main",
                &Outcome::Failed {
                    tasks: vec!["cli:build".into()],
                    logs: Vec::new(),
                    combination: Rev::new("c1"),
                    ids: vec![12],
                    timed_out: false,
                },
                &names,
                queue_at("b", None, &status_of(&[])),
            );
            pulls
                .show_report(
                    &*forge,
                    &repo,
                    12,
                    "h1",
                    None,
                    &names,
                    sent_back,
                    Some(&blamed),
                    &mut reading,
                )
                .unwrap();
            let held = forge.held().unwrap();
            let [first] = held.comments[&12].as_slice() else {
                panic!("one report comment: {:?}", held.comments);
            };
            assert!(
                first.body.contains("failed on main, #12 is to blame"),
                "{}",
                first.body
            );
            assert!(held.posted["h1"].iter().any(|p| p.name != SLUICE_CHECK));

            let covered_by = Some(CoveringVerdict {
                at: Rev::new("e25fea4c0ffee0000000000000000000000000ab"),
                result: "passed".into(),
                ran: 141,
                replayed: 0,
            });
            let beside = VerdictView {
                standing: Stands::Landed {
                    landed_as: Rev::new("0cef58d1234"),
                    beside: true,
                    covered_by: covered_by.clone(),
                },
                combination: None,
                on: None,
                submissions: Vec::new(),
                rows: Vec::new(),
                ..blamed
            };
            let landed = outcome_shown(
                "main",
                &Outcome::Landed {
                    landed_as: Rev::new("0cef58d1234"),
                    beside: true,
                    covered_by,
                },
                &names,
                queue_at("b", None, &status_of(&[])),
            );
            pulls
                .show_report(
                    &*forge,
                    &repo,
                    12,
                    "h2",
                    None,
                    &names,
                    landed,
                    Some(&beside),
                    &mut reading,
                )
                .unwrap();
            let held = forge.held().unwrap();
            let [comment] = held.comments[&12].as_slice() else {
                panic!("still one report comment: {:?}", held.comments);
            };
            assert_eq!(comment.id, first.id);
            assert_eq!(held.edits.len(), 1);
            assert!(
                comment.body.contains(
                    "## sluice: landed on main as 0cef58d with no check run: no required check \
                     reads its changes\n\nCovered by the result at \
                     [`e25fea4`](https://github.com/o/r/commit/e25fea4c0ffee0000000000000000000000000ab), \
                     passed (141 run, 0 replayed).\n"
                ),
                "{}",
                comment.body
            );
            let [check] = held.posted["h2"].as_slice() else {
                panic!(
                    "only sluice's check on the new head: {:?}",
                    held.posted["h2"]
                );
            };
            assert_eq!(check.name, SLUICE_CHECK);
            assert_eq!(check.posting.status, Status::Success);
            assert_eq!(check.posting.text.as_deref(), Some(comment.body.as_str()));
        })
    }

    /// satisfies: `a-key-the-tree-does-not-bear-out-holds-the-branch@96f536086318`:
    /// a pull request whose submission a hold keeps, itself or queued after
    /// one it holds, shows sluice's check queued, naming the check and the
    /// file and that nobody is blamed, the same from intake and from the
    /// hold's notice, which posts no comment, marks no draft and is
    /// confirmed on receipt; one the hold does not keep shows as queued.
    #[test]
    fn a_hold_shows_a_request_waiting() {
        crate::in_kit(|kit, programs| {
            let mut after = submitted(13, "pull/42", "waiting");
            after.after = vec![12];
            let subs = [
                submitted(12, "pull/41", "waiting"),
                after,
                submitted(14, "pull/43", "queued"),
            ];
            let mut status = status_of(&subs);
            status.key_held = Some(sluice_core::records::KeyHold {
                check: "a:test".into(),
                file: "a/settings".into(),
                why: "a:test: a/settings is not in the tree".into(),
                at: Rev::new("m0"),
                ids: vec![12],
                since: "2026-12-22T10:15:00Z".into(),
                told: vec![12],
            });
            let names = names(&subs);
            let shown = |e: &Submission| {
                queue_shown("main", e, &status, &names, queue_at("b", Some(e), &status)).posting
            };
            let title = "waiting: main holds on a:test, which read a/settings";
            for e in &subs[..2] {
                let posting = shown(e);
                assert_eq!(
                    (posting.status, posting.title.as_str()),
                    (Status::Queued, title)
                );
                assert!(
                    posting.summary.contains("nobody is blamed"),
                    "{}",
                    posting.summary
                );
            }
            assert!(shown(&subs[2]).title.starts_with("queued"));

            let dir = kit.state().join("pulls-held");
            std::fs::create_dir_all(&dir).unwrap();
            let repo = Repo::from_url("https://github.com/o/r.git").unwrap();
            let forge = Arc::new(FileForge::new(&dir.join("github.json"), &repo));
            let pulls = Pulls::new(
                Arc::new(GitRefs::new(
                    &dir,
                    None,
                    Arc::new(retry::Policy::command()),
                    programs.clone(),
                )),
                &dir,
                Some(forge.clone()),
                Kept::new(&dir.join("state")),
                crate::instance::DISCOVERY,
                sluice_core::Peer {
                    name: "b".into(),
                    ..Default::default()
                },
            );
            pulls.entries.locked().insert(
                12,
                Entry {
                    repo: repo.clone(),
                    number: 41,
                    head: "h12".into(),
                },
            );
            let delivery = pulls
                .notify(&Notification {
                    id: "12:held-20261222T101500Z".into(),
                    submission: 12,
                    branch: "main".into(),
                    to: subs[0].from.clone(),
                    decided: Decided::Held {
                        check: "a:test".into(),
                        file: "a/settings".into(),
                    },
                    report: None,
                })
                .unwrap();
            assert!(
                matches!(&delivery, Delivery::Handed { confirms: true, .. }),
                "{delivery:?}"
            );
            let held = forge.held().unwrap();
            let [check] = held.posted["h12"].as_slice() else {
                panic!("sluice's check alone: {:?}", held.posted["h12"]);
            };
            assert_eq!(check.name, SLUICE_CHECK);
            assert_eq!(check.posting, shown(&subs[0]));
            assert!(held.comments.values().all(|c| c.is_empty()));
        })
    }

    /// Of the branches intake takes in: the default branch's policy sluice
    /// refuses is read from git once while its revision stands, each pass
    /// refused in the first's words, and read again once the branch moves;
    /// no policy file is kept the same way.
    #[test]
    fn a_refused_policy_is_kept_with_its_words() {
        crate::in_kit(|kit, programs| {
            let dir = kit.state().join("pulls-refused");
            gix::init_bare(&dir).unwrap();
            std::fs::write(dir.join("HEAD"), "ref: refs/heads/main\n").unwrap();
            let pulls = Pulls::new(
                Arc::new(GitRefs::new(
                    &dir,
                    None,
                    Arc::new(retry::Policy::command()),
                    programs.clone(),
                )),
                &dir,
                None,
                Kept::new(&dir.join("state")),
                crate::instance::DISCOVERY,
                sluice_core::Peer::default(),
            );
            let fakes = sluice_fakes::Fakes::new();
            fakes
                .world
                .init("main", &[(POLICY_PATH, "[branches.\"main\"\n")]);
            let refused = || format!("{:#}", pulls.branches(fakes.seams()).unwrap_err());
            let words = refused();
            assert_eq!([refused(), refused()], [words.clone(), words]);
            assert_eq!(fakes.world.reads_of(POLICY_PATH), 1);
            // Moved: read again, and its having no policy file kept.
            fakes.world.hand_commit("main", &[(POLICY_PATH, None)]);
            for _ in 0..3 {
                assert!(pulls.branches(fakes.seams()).unwrap().is_empty());
            }
            assert_eq!(fakes.world.reads_of(POLICY_PATH), 2);
        })
    }

    /// GitHub as `forge` holds it, with `meanwhile` run as each pull
    /// request is read from it: what another process does while a read is
    /// made.
    struct Meanwhile<'a> {
        forge: &'a FileForge,
        meanwhile: Box<dyn Fn() + Send + Sync + 'a>,
    }

    impl Forge for Meanwhile<'_> {
        fn login(&self, repo: &Repo) -> Result<String> {
            Forge::login(self.forge, repo)
        }
        fn open_pulls(&self, repo: &Repo) -> Result<Vec<Pull>> {
            Forge::open_pulls(self.forge, repo)
        }
        fn requests(&self, repo: &Repo, base: &str) -> Result<Vec<Request>> {
            Forge::requests(self.forge, repo, base)
        }
        fn pull(&self, repo: &Repo, number: u64) -> Result<Option<Pull>> {
            (self.meanwhile)();
            Forge::pull(self.forge, repo, number)
        }
        fn reviews(&self, repo: &Repo, number: u64) -> Result<Vec<Review>> {
            Forge::reviews(self.forge, repo, number)
        }
        fn checks(&self, repo: &Repo, rev: &str) -> Result<Vec<Check>> {
            Forge::checks(self.forge, repo, rev)
        }
        fn timeline(&self, repo: &Repo, number: u64) -> Result<super::super::forge::Timeline> {
            Forge::timeline(self.forge, repo, number)
        }
        fn login_may_push(&self, repo: &Repo, login: &str) -> Result<bool> {
            Forge::login_may_push(self.forge, repo, login)
        }
        fn described_by_another(&self, repo: &Repo, number: u64) -> Result<bool> {
            Forge::described_by_another(self.forge, repo, number)
        }
        fn at_head(&self, repo: &Repo, head_ref: &str, rev: &str) -> Result<Vec<Pull>> {
            Forge::at_head(self.forge, repo, head_ref, rev)
        }
        fn arrived(&self, repo: &Repo, branch: &str, rev: &str) -> Result<Option<DateTime<Utc>>> {
            Forge::arrived(self.forge, repo, branch, rev)
        }
        fn posted_all(&self, repo: &Repo, rev: &str) -> Result<Vec<Posted>> {
            Forge::posted_all(self.forge, repo, rev)
        }
        fn post_named(
            &self,
            repo: &Repo,
            rev: &str,
            name: &str,
            existing: Option<u64>,
            posting: &Posting,
        ) -> Result<u64> {
            Forge::post_named(self.forge, repo, rev, name, existing, posting)
        }
        fn comment_list(
            &self,
            repo: &Repo,
            number: u64,
        ) -> Result<Vec<super::super::forge::Comment>> {
            Forge::comment_list(self.forge, repo, number)
        }
        fn comment(&self, repo: &Repo, number: u64, body: &str) -> Result<u64> {
            Forge::comment(self.forge, repo, number, body)
        }
        fn edit_comment(&self, repo: &Repo, id: u64, body: &str) -> Result<()> {
            Forge::edit_comment(self.forge, repo, id, body)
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
            Forge::open(self.forge, repo, base, head_ref, title, body, draft)
        }
        fn edit(&self, repo: &Repo, number: u64, title: Option<&str>, body: &str) -> Result<()> {
            Forge::edit(self.forge, repo, number, title, body)
        }
        fn set_draft(&self, repo: &Repo, number: u64, draft: bool) -> Result<()> {
            Forge::set_draft(self.forge, repo, number, draft)
        }
    }

    /// Host A's reading reads pull request 7, which it follows into main,
    /// from GitHub, and finds it merged. While it reads, a status on A says
    /// it landed and lets it go, as a status does once it has said so. A's
    /// reading gives what it read, and keeps it into no follow: the request
    /// stays let go, so the next status shows no row for it.
    #[test]
    fn a_follow_let_go_while_it_is_read_stays_let_go() {
        crate::in_kit(|kit, programs| {
            let dir = kit.state().join("pulls-let-go");
            std::fs::create_dir_all(&dir).unwrap();
            let repo = Repo::from_url("https://github.com/o/r.git").unwrap();
            let github = FileForge::new(&dir.join("github.json"), &repo);
            let opened = github
                .open(&repo, "main", "unit/x", "x", "", false)
                .unwrap();
            github
                .change(|h| {
                    let p = h.pulls.iter_mut().find(|p| p.number == opened.number);
                    let p = p.expect("the request is held");
                    (p.open, p.merged) = (false, true);
                    Ok(())
                })
                .unwrap();
            let n = opened.number;
            let kept = Kept::new(&dir.join("state"));
            kept.change_follows(&repo, "main", |f| {
                f.requests
                    .insert(n, known(&opened.head, false, "x", "unit/x"))
            })
            .unwrap();
            let pulls = Pulls::new(
                Arc::new(GitRefs::new(
                    &dir,
                    None,
                    Arc::new(retry::Policy::command()),
                    programs.clone(),
                )),
                &dir,
                None,
                Kept::new(&dir.join("state")),
                crate::instance::DISCOVERY,
                sluice_core::Peer::default(),
            );
            let status = Kept::new(&dir.join("state"));
            let forge = Meanwhile {
                forge: &github,
                meanwhile: Box::new(|| {
                    status
                        .change_follows(&repo, "main", |f| f.requests.remove(&n))
                        .unwrap();
                }),
            };
            let read = pulls
                .read_followed(&forge, &repo, "main", n, crate::kit_now(&kit))
                .unwrap()
                .expect("GitHub holds the request");
            assert!(read.merged, "{read:?}");
            let follows = kept.follows(&repo, "main").requests;
            assert!(!follows.contains_key(&n), "{follows:?}");
        })
    }

    /// A branch's lock keeps its name when short; a long one is shortened
    /// under the 255 bytes a file name may hold, and two long branches
    /// that differ only at the end keep two locks.
    #[test]
    fn a_long_branchs_lock_name_is_shortened() {
        assert_eq!(lock_name("bolt/concurrent-units"), "bolt__concurrent-units");
        let edge = "a".repeat(250);
        assert_eq!(lock_name(&edge), edge);
        let long = "bolt/".repeat(60);
        let (a, b) = (
            lock_name(&format!("{long}a")),
            lock_name(&format!("{long}b")),
        );
        assert!(a.len() + ".lock".len() <= 255, "{a}");
        assert!(a.starts_with("bolt__bolt__") && a.contains('~'), "{a}");
        assert_ne!(a, b);
        assert_eq!(a, lock_name(&format!("{long}a")));
    }

    #[test]
    fn places_and_markers() {
        assert_eq!(place(7), "pull/7");
        assert_eq!(number("pull/7"), Some(7));
        assert_eq!(number("unit/x"), None);
        assert_eq!(number("pull/x"), None);
        let body = with_marks("Adds review cards.", Some("crw-1"), 0, None);
        assert_eq!(marked_agent(&body).as_deref(), Some("crw-1"));
        let again = with_marks(&body, Some("crw-2"), 0, None);
        assert_eq!(marked_agent(&again).as_deref(), Some("crw-2"));
        assert_eq!(again.matches("sluice: agent=").count(), 1);
        assert!(again.starts_with("Adds review cards."));
        assert_eq!(marked_agent("by hand"), None);
    }

    /// `record` as sluice's app holds it on a head, by its check's name.
    fn held_as(name: &str, posting: Posting) -> BTreeMap<String, Posted> {
        let name = name.to_string();
        let posted = Posted {
            id: 1,
            name: name.clone(),
            posting,
        };
        BTreeMap::from([(name, posted)])
    }

    fn a_record(by: Option<&str>) -> SubmitRecord {
        SubmitRecord {
            request: 7,
            head: "aaa".into(),
            into: "main".into(),
            by: by.map(str::to_string),
            priority: 5,
            group: Some(GroupPlace {
                id: "20261230T120000Z-0123456".into(),
                place: 1,
                of: 3,
            }),
            offers: true,
        }
    }

    /// A submit's record reads back whole from its check, whatever its name
    /// holds, for its own head into its own branch alone, by its exact name
    /// and as a neutral check; one that does not parse, and one whose
    /// priority or place no submit can name, is no record.
    #[test]
    fn a_submits_record_reads_back_for_its_head_and_branch_alone() {
        let name = "sluice / submit into main";
        assert_eq!(SubmitRecord::check("main"), name);
        for by in [Some("crw-1"), Some("unit/review"), Some("--> x"), None] {
            let record = a_record(by);
            let posting = record.posting();
            assert_eq!(posting.status, Status::Neutral);
            assert_eq!(
                posting.summary.matches("-->").count(),
                1 + usize::from(by == Some("--> x"))
            );
            let posted = held_as(name, posting.clone());
            assert_eq!(SubmitRecord::of(&posted, 7, "aaa", "main"), Some(record));
            assert_eq!(SubmitRecord::of(&posted, 8, "aaa", "main"), None);
            assert_eq!(SubmitRecord::of(&posted, 7, "bbb", "main"), None);
            assert_eq!(SubmitRecord::of(&posted, 7, "aaa", "bolt/x"), None);
            let elsewhere = held_as("sluice / submit into bolt/x", posting.clone());
            assert_eq!(SubmitRecord::of(&elsewhere, 7, "aaa", "bolt/x"), None);
            assert_eq!(SubmitRecord::of(&elsewhere, 7, "aaa", "main"), None);
            let passed = Posting {
                status: Status::Success,
                ..posting
            };
            assert_eq!(
                SubmitRecord::of(&held_as(name, passed), 7, "aaa", "main"),
                None
            );
        }
        let past = SubmitRecord {
            priority: sluice_core::told::MOST + 1,
            ..a_record(None)
        };
        let placed = |place, of| SubmitRecord {
            group: Some(GroupPlace {
                id: "g".into(),
                place,
                of,
            }),
            ..a_record(None)
        };
        for none in [past, placed(0, 3), placed(4, 3)] {
            let posted = held_as(name, none.posting());
            assert_eq!(
                SubmitRecord::of(&posted, 7, "aaa", "main"),
                None,
                "{none:?}"
            );
        }
        for summary in [
            String::new(),
            format!("{SUBMIT_BLOCK}{{\"head\":\"aaa\",\"into\":\"main\"}} -->"),
            format!("{SUBMIT_BLOCK}not json -->"),
        ] {
            let posting = Posting {
                summary,
                ..a_record(None).posting()
            };
            assert_eq!(
                SubmitRecord::of(&held_as(name, posting), 7, "aaa", "main"),
                None
            );
        }
    }

    /// What a submit posts from host `box-7`, its check's title, its text
    /// and its block, and the marks in the description, name the submitter
    /// and never the host.
    #[test]
    fn the_posted_text_holds_no_host() {
        let hosts = ["box-7", "box-7.example.com", ""];
        for (agent, by) in [("crw-1", Some("crw-1")), ("box-7", None)] {
            let by_name = public_name(agent, &hosts);
            assert_eq!(by_name.as_deref(), by);
            let posting = a_record(by_name.as_deref()).posting();
            let marks = with_marks("", by_name.as_deref(), 0, None);
            for text in [&posting.title, &posting.summary, &marks] {
                assert!(!text.contains("box-7"), "{text}");
                assert_eq!(text.contains("crw-1"), by.is_some(), "{text}");
            }
            assert_eq!(posting.text, None);
        }
    }

    /// An e-mail address, a path and a computer's name are no name the
    /// public may read: the record then names nobody and says so, and the
    /// description names no agent. A branch's name, with a slash or a dot,
    /// stays a name.
    #[test]
    fn a_name_the_public_may_not_read_is_left_out() {
        let hosts = ["box-7", "Studio.example.com"];
        for agent in [
            "ann@example.com",
            "Ann <ann@example.com>",
            "/Users/ann/work",
            "~/work",
            "~ann",
            "./work",
            "../work",
            "C:\\work",
            "d:/work",
            "file:///srv/work",
            "FILE:/srv/work",
            "\\\\server\\work",
            "box-7",
            "BOX-7",
            "box-7.local",
            "studio",
            "studio.example.com",
            "",
            " ",
        ] {
            assert_eq!(public_name(agent, &hosts), None, "{agent:?}");
        }
        for agent in ["crw-1", "unit/review", "bolt/v1.2", "@ann", "ann", "box-70"] {
            assert_eq!(public_name(agent, &hosts).as_deref(), Some(agent));
        }
        let posting = a_record(None).posting();
        assert_eq!(posting.title, "submitted on one of the team's computers");
        assert!(
            posting
                .summary
                .starts_with("Submitted on one of the team's computers"),
            "{}",
            posting.summary
        );
        assert!(posting.summary.contains(r#""by":null"#));
        assert_eq!(with_marks("Work.", None, 0, None), "Work.");
        assert_eq!(marked_agent(&with_marks("Work.", None, 5, None)), None);
    }

    /// A priority mark reads back as written, below 0 too; a body written
    /// at 0 drops it, and one that names none, or no number that a submit
    /// takes, reads 0.
    #[test]
    fn a_priority_mark_reads_back_and_is_dropped() {
        let body = with_marks("Adds review cards.", Some("crw-1"), 5, None);
        assert_eq!(marked_priority(&body), 5);
        let again = with_marks(&body, Some("crw-1"), -1, None);
        assert_eq!(marked_priority(&again), -1);
        assert_eq!(again.matches(PRIORITY_MARK).count(), 1);
        let none = with_marks(&body, Some("crw-1"), 0, None);
        assert_eq!(
            none,
            with_marks("Adds review cards.", Some("crw-1"), 0, None)
        );
        assert_eq!(marked_priority(&none), 0);
        assert_eq!(marked_priority("by hand"), 0);
        assert_eq!(marked_priority("<!-- sluice: priority=high -->"), 0);
        let past = format!("{PRIORITY_MARK}{} -->", sluice_core::told::MOST + 1);
        assert_eq!(marked_priority(&past), 0);
    }

    /// A group mark sits beside the agent mark, reads back as written, and
    /// a body written with no group drops it.
    #[test]
    fn a_group_mark_reads_back_and_is_dropped() {
        let g = Group {
            token: group_token(
                DateTime::parse_from_rfc3339("2026-10-23T12:00:00Z")
                    .unwrap()
                    .with_timezone(&Utc),
                &Rev::new("0123456789abcdef"),
            ),
            k: 2,
            n: 3,
            head: "0123456789abcdef".into(),
        };
        assert_eq!(
            g.marker(),
            "<!-- sluice: group=20261023T120000Z-0123456 2/3 head=0123456789abcdef -->"
        );
        let body = with_marks("Adds review cards.", Some("crw-1"), 0, Some(&g));
        assert_eq!(Group::of(&body), Some(g.clone()));
        assert_eq!(marked_agent(&body).as_deref(), Some("crw-1"));
        let again = with_marks(&body, Some("crw-1"), 0, Some(&g));
        assert_eq!(again.matches("sluice: group=").count(), 1);
        let single = with_marks(&body, Some("crw-1"), 0, None);
        assert_eq!(Group::of(&single), None);
        assert!(single.starts_with("Adds review cards."));
        assert_eq!(Group::of("<!-- sluice: group=t 4/3 head=x -->"), None);
    }

    const COMPARE: &str = "https://github.com/o/r/compare/main...unit/x";

    /// A request's marks with no group and with one.
    fn groups() -> [Option<Group>; 2] {
        [
            None,
            Some(Group {
                token: "20261024T120000Z-0123456".into(),
                k: 1,
                n: 2,
                head: "0123456789abcdef0123456789abcdef01234567".into(),
            }),
        ]
    }

    /// A message of `chars` characters: `subject`, a blank line, a body.
    fn message(subject: &str, chars: usize) -> String {
        let body = "x".repeat(chars - subject.chars().count() - 2);
        format!("{subject}\n\n{body}")
    }

    /// `body` no longer than GitHub holds, its marks read back.
    fn reads_back(body: &str, group: Option<&Group>) {
        let chars = body.chars().count();
        assert!(chars <= DESCRIPTION_LIMIT, "{chars} characters");
        assert_eq!(marked_agent(body).as_deref(), Some("crw-1"));
        assert_eq!(Group::of(body).as_ref(), group);
    }

    #[test]
    fn the_compare_view_of_a_request() {
        let repo = Repo::from_url("https://github.com/o/r.git").unwrap();
        assert_eq!(compare_address(&repo, "main", "unit/x"), COMPARE);
    }

    /// Every message fits, so the description is each message whole, oldest
    /// first, then the marks.
    #[test]
    fn a_description_holds_every_message_that_fits() {
        let ms = vec![
            "Add the first file".to_string(),
            "Add the second file\n\nIts body.".to_string(),
        ];
        for g in groups() {
            let body = description(&ms, Some("crw-1"), 0, g.as_ref(), COMPARE);
            assert_eq!(
                body,
                with_marks(&ms.join("\n\n"), Some("crw-1"), 0, g.as_ref())
            );
            assert!(!body.contains("more commit"), "{body}");
            reads_back(&body, g.as_ref());
        }
    }

    /// Three messages of 30,000 characters: two whole, the third named by
    /// its subject after the line counting it.
    #[test]
    fn a_description_too_long_names_the_rest_by_subject() {
        let ms: Vec<String> = (1..=3)
            .map(|k| message(&format!("Commit {k}"), 30_000))
            .collect();
        for g in groups() {
            let body = description(&ms, Some("crw-1"), 0, g.as_ref(), COMPARE);
            let text = format!(
                "{}\n\n{}\n\n1 more commit, each by its subject; all of them in full: \
                 {COMPARE}\n\n- Commit 3",
                ms[0], ms[1]
            );
            assert_eq!(body, with_marks(&text, Some("crw-1"), 0, g.as_ref()));
            reads_back(&body, g.as_ref());
        }
    }

    /// A message longer than the limit is never cut: its subject is named,
    /// and no part of its body is in the description.
    #[test]
    fn a_message_longer_than_the_limit_is_named_by_its_subject() {
        let ms = vec![message("One long commit", 70_000)];
        for g in groups() {
            let body = description(&ms, Some("crw-1"), 0, g.as_ref(), COMPARE);
            let text = format!(
                "1 more commit, each by its subject; all of them in full: \
                 {COMPARE}\n\n- One long commit"
            );
            assert_eq!(body, with_marks(&text, Some("crw-1"), 0, g.as_ref()));
            assert!(!body.contains("xx"), "{body}");
            reads_back(&body, g.as_ref());
        }
    }

    /// 70 subjects of 1,000 characters cannot all be named: none of the
    /// messages is whole, the subjects are named in order as many as fit,
    /// each whole, and the others counted.
    #[test]
    fn more_subjects_than_the_limit_holds_are_counted() {
        let ms: Vec<String> = (0..70)
            .map(|k| format!("{k:02}{}", "s".repeat(998)))
            .collect();
        for g in groups() {
            let body = description(&ms, Some("crw-1"), 0, g.as_ref(), COMPARE);
            let head =
                format!("70 more commits, each by its subject; all of them in full: {COMPARE}\n\n");
            assert!(body.starts_with(&head), "{}", &body[..200]);
            let named: Vec<&str> = body.lines().filter_map(|l| l.strip_prefix("- ")).collect();
            let j = named.len();
            assert!(j > 0 && j < 70, "{j} named");
            assert_eq!(
                named,
                ms[..j].iter().map(String::as_str).collect::<Vec<_>>()
            );
            assert!(
                body.contains(&format!("\nand {} more, in the compare view\n", 70 - j)),
                "{}",
                &body[body.len() - 300..]
            );
            // One more subject would not fit.
            assert!(body.chars().count() + 1_002 > DESCRIPTION_LIMIT);
            reads_back(&body, g.as_ref());
        }
    }

    /// The limit is counted in characters: a message of 39,000 two-byte
    /// characters is held whole, though its bytes pass it.
    #[test]
    fn a_description_is_measured_in_characters() {
        let long = |k: usize| format!("Écrit le fichier {k}\n\n{}", "é".repeat(39_000));
        for g in groups() {
            let one = description(&[long(1)], Some("crw-1"), 0, g.as_ref(), COMPARE);
            assert!(one.len() > DESCRIPTION_LIMIT, "{} bytes", one.len());
            assert_eq!(one, with_marks(&long(1), Some("crw-1"), 0, g.as_ref()));
            reads_back(&one, g.as_ref());
            let two = description(&[long(1), long(2)], Some("crw-1"), 0, g.as_ref(), COMPARE);
            let text = format!(
                "{}\n\n1 more commit, each by its subject; all of them in full: \
                 {COMPARE}\n\n- Écrit le fichier 2",
                long(1)
            );
            assert_eq!(two, with_marks(&text, Some("crw-1"), 0, g.as_ref()));
            reads_back(&two, g.as_ref());
        }
    }

    /// A submission into `main` from `worktree`, in `state`. A branch's
    /// queue holding `subs`, its chain as a round orders it, with no
    /// combination formed.
    fn status_of(subs: &[Submission]) -> sluice_core::Status {
        let landed = subs
            .iter()
            .filter(|s| s.state == State::Landed)
            .map(|s| s.id)
            .collect();
        sluice_core::Status {
            chain: sluice_core::order::chain(subs, &landed, &[], true, &Default::default()).chain,
            submissions: subs.to_vec(),
            ..Default::default()
        }
    }

    fn submitted(id: u64, worktree: &str, state: &str) -> Submission {
        serde_json::from_value(serde_json::json!({
            "schema": sluice_core::records::SUBMISSION_SCHEMA, "id": id, "branch": "main",
            "head": format!("h{id}"), "from": { "agent": "person", "worktree": worktree },
            "submitted": "2026-11-06T10:00:00Z", "after": [], "priority": 0, "attempt": 1,
            "state": state,
        }))
        .unwrap()
    }

    /// A request a person opened from `unit/review`, which no submission
    /// left.
    fn by_hand() -> Way<'static> {
        Way {
            branch: "main",
            from: "unit/review",
            ours: false,
            landed_on: false,
            left: None,
            taken_back: None,
        }
    }

    /// One a submit opened there, whose submission `left`.
    fn ours(left: Option<Why>) -> Way<'static> {
        Way {
            ours: true,
            left,
            ..by_hand()
        }
    }

    /// Waiting for a review: the check names the host that posts it and
    /// that the request waits to be taken in there, and its block what it
    /// waits for, in its title's words.
    #[test]
    fn what_a_waiting_pull_request_shows() {
        let w = waiting(
            &by_hand(),
            &["1 review".into(), "qa/approved".into()],
            Some("forecast: merges onto main without conflict".into()),
            queue_at("b", None, &status_of(&[])),
        );
        assert_eq!(w.posting.title, "waiting: needs 1 review, qa/approved");
        let s = &w.posting.summary;
        assert!(s.starts_with("Waiting to be taken in on b.\n\n"), "{s}");
        assert!(s.contains("1 review") && s.contains("`qa/approved`"), "{s}");
        assert!(
            s.ends_with(
                "<!-- sluice:queue {\"host\":\"b\",\"taken_in\":false,\"submission\":null,\
                 \"state\":null,\"ahead\":[],\"waits_for\":[\"1 review\",\"qa/approved\"]} -->"
            ),
            "{s}"
        );
        assert_eq!(w.lines, ["forecast: merges onto main without conflict"]);
        let draft = waiting(
            &by_hand(),
            &["a draft".into(), "1 review".into()],
            None,
            queue_at("b", None, &status_of(&[])),
        );
        assert_eq!(draft.posting.title, "waiting: a draft");
        assert_eq!(
            queue_of(&draft.posting.summary).unwrap().waits_for,
            ["a draft"]
        );
        let held = waiting(
            &ours(Some(Why::SentBack)),
            &[NEXT_SUBMIT.into()],
            None,
            queue_at(
                "b",
                Some(&submitted(9, "pull/13", "failed")),
                &status_of(&[]),
            ),
        );
        let s = &held.posting.summary;
        assert!(s.starts_with("Submission 9 on b.\n\n"), "{s}");
        let q = queue_of(s).unwrap();
        assert_eq!(
            (q.taken_in, q.state.as_deref(), q.waits_for.as_slice()),
            (true, Some("failed"), [NEXT_SUBMIT.to_string()].as_slice())
        );
        let bound = Bound {
            n: 2,
            on: vec!["#14".into()],
            missing: Vec::new(),
        };
        let grouped = waiting_in_group(
            &by_hand(),
            &[],
            &bound,
            Some("forecast: merges onto main without conflict".into()),
            queue_at("b", None, &status_of(&[])),
        );
        assert_eq!(grouped.posting.title, "waiting for its group: #14");
        let s = &grouped.posting.summary;
        assert!(s.starts_with("Waiting to be taken in on b.\n\n"), "{s}");
        assert!(s.contains("Forecast: merges onto main"), "{s}");
        assert_eq!(queue_of(s).unwrap().waits_for, ["its group: #14"]);
    }

    /// Queued behind another: the check names its submission on the host
    /// that posts it, and its block the submissions ahead of it there with
    /// their pull requests; testing and sent back name the same submission,
    /// with nothing ahead once it is out of the queue.
    #[test]
    fn what_a_queued_pull_request_carries_its_queue() {
        let subs = vec![
            submitted(1404, "pull/9", "landed"),
            submitted(1405, "pull/10", "queued"),
            submitted(1406, "pull/12", "queued"),
        ];
        let names = names(&subs);
        let shown = queue_shown(
            "main",
            &subs[2],
            &status_of(&subs),
            &names,
            queue_at("b", Some(&subs[2]), &status_of(&subs)),
        );
        assert_eq!(shown.posting.title, "queued behind #10");
        let s = &shown.posting.summary;
        assert!(s.starts_with("Submission 1406 on b.\n\n"), "{s}");
        assert!(
            s.ends_with(
                "<!-- sluice:queue {\"host\":\"b\",\"taken_in\":true,\"submission\":1406,\
                 \"state\":\"queued\",\"ahead\":[{\"submission\":1405,\"pull_request\":10}],\
                 \"waits_for\":[]} -->"
            ),
            "{s}"
        );

        let landed = [subs[0].clone(), subs[2].clone()];
        let next = queue_shown(
            "main",
            &landed[1],
            &status_of(&landed),
            &names,
            queue_at("b", Some(&landed[1]), &status_of(&landed)),
        );
        assert_eq!(next.posting.title, "queued: next on main");
        assert!(queue_of(&next.posting.summary).unwrap().ahead.is_empty());

        let mut testing = subs[2].clone();
        testing.state = State::Testing;
        testing.tested = Some(sluice_core::records::Tested {
            combination: Rev::new("c1c1c1c1"),
            on: Rev::new("m0"),
            submissions: vec![1405, 1406],
        });
        let tested = queue_shown(
            "main",
            &testing,
            &status_of(&subs),
            &names,
            queue_at("b", Some(&testing), &status_of(&subs)),
        );
        assert_eq!(tested.posting.title, "testing main + #10 + #12");
        let q = queue_of(&tested.posting.summary).unwrap();
        assert_eq!(q.state.as_deref(), Some("testing"));
        assert_eq!(q.ahead.len(), 1);

        let mut failed = subs[2].clone();
        failed.state = State::Failed;
        let sent_back = outcome_shown(
            "main",
            &Outcome::Failed {
                tasks: vec!["cli:test".into()],
                logs: Vec::new(),
                combination: Rev::new("c1c1c1c1"),
                ids: vec![1405, 1406],
                timed_out: false,
            },
            &names,
            queue_at("b", Some(&failed), &status_of(&subs)),
        );
        let s = &sent_back.posting.summary;
        assert!(s.starts_with("Submission 1406 on b.\n\n"), "{s}");
        let q = queue_of(s).unwrap();
        assert_eq!(q.state.as_deref(), Some("failed"));
        assert!(q.ahead.is_empty() && q.waits_for.is_empty());

        let worktrees = vec![
            submitted(7, "/work/a", "queued"),
            submitted(8, "pull/12", "queued"),
        ];
        let q = queue_at("b", Some(&worktrees[1]), &status_of(&worktrees));
        assert_eq!(
            q.ahead,
            [Ahead {
                submission: 7,
                pull_request: None,
            }]
        );
    }

    /// The block's `ahead` and the title's `queued behind` follow the
    /// queue's order, not the order of submission. A worktree's submission
    /// at priority 5 is ahead of `#12`, submitted before it at 0; `#14`, at
    /// priority 9 but after `#12`, is behind both; and a worktree's at
    /// priority -1, submitted first, is behind all three.
    #[test]
    fn the_check_names_whats_ahead_in_queue_order() {
        let mut subs = vec![
            submitted(1405, "/work/a", "queued"),
            submitted(1406, "pull/12", "queued"),
            submitted(1407, "/work/c", "queued"),
            submitted(1408, "pull/14", "queued"),
        ];
        subs[0].priority = -1;
        subs[2].priority = 5;
        subs[3].priority = 9;
        subs[3].after = vec![1406];
        let status = status_of(&subs);
        assert_eq!(status.chain, [1407, 1406, 1408, 1405]);
        let names = names(&subs);
        let ahead = |q: &Queue| -> Vec<(u64, Option<u64>)> {
            q.ahead
                .iter()
                .map(|a| (a.submission, a.pull_request))
                .collect()
        };

        let twelve = queue_at("b", Some(&subs[1]), &status);
        assert_eq!(ahead(&twelve), [(1407, None)]);
        let shown = queue_shown("main", &subs[1], &status, &names, twelve);
        assert_eq!(
            shown.posting.title,
            "queued behind submission 1407 (person)"
        );

        let fourteen = queue_at("b", Some(&subs[3]), &status);
        assert_eq!(ahead(&fourteen), [(1407, None), (1406, Some(12))]);
        let shown = queue_shown("main", &subs[3], &status, &names, fourteen.clone());
        assert_eq!(
            shown.posting.title,
            "queued behind submission 1407 (person), #12"
        );
        assert_eq!(queue_of(&shown.posting.summary), Some(fourteen));

        let first = queue_at("b", Some(&subs[0]), &status);
        assert_eq!(
            ahead(&first),
            [(1407, None), (1406, Some(12)), (1408, Some(14))]
        );

        // One whose `after` is in the queue but not yet in the chain has
        // the chain ahead of it, then what it waits on.
        let mut waits = subs.clone();
        waits[3].after = vec![1409];
        waits.push(submitted(1409, "pull/15", "queued"));
        waits[4].after = vec![1];
        let status = status_of(&waits);
        assert_eq!(status.chain, [1407, 1406, 1405]);
        let fourteen = queue_at("b", Some(&waits[3]), &status);
        assert_eq!(
            ahead(&fourteen),
            [
                (1407, None),
                (1406, Some(12)),
                (1405, None),
                (1409, Some(15))
            ]
        );
    }

    /// A reader takes the last block of a check's summary, and reads none
    /// in a check that carries none, or in one whose block does not read; a
    /// `>` in a field never ends the comment; and the words a wait prints
    /// leave the block out.
    #[test]
    fn a_queue_block_reads_back_and_a_check_with_none_reads_none() {
        let mut q = queue_at("b", None, &status_of(&[]));
        q.waits_for = vec!["ci/a->b".into()];
        let summary = summed(&q, "Needs `ci/a->b` on this commit before sluice takes it.");
        assert!(!summary[summary.rfind(QUEUE_BLOCK).unwrap()..]
            .trim_end_matches(" -->")
            .contains('>'));
        assert_eq!(queue_of(&summary), Some(q.clone()));
        assert_eq!(
            words(&summary),
            "Waiting to be taken in on b.\n\nNeeds `ci/a->b` on this commit before sluice takes it."
        );

        let blockless = "In main's queue; it lands once its combination passes.";
        assert_eq!(queue_of(blockless), None);
        assert_eq!(words(blockless), blockless);
        assert_eq!(queue_of("<!-- sluice:queue {\"host\": -->"), None);
        assert_eq!(queue_of("<!-- sluice:queue {\"host\":\"b\"}"), None);

        let mut later = q.clone();
        later.host = "c".into();
        let twice = format!("{summary}\n\n{}", summed(&later, "Again."));
        assert_eq!(queue_of(&twice), Some(later));
    }

    /// A run GitHub keeps completed as a failure whose block reads
    /// `testing` is open, the block's `failed`, `conflict` and `landed`
    /// decide whatever the run's status, and its waiting for the next
    /// submit is held whatever its title; a check with no block is open
    /// whatever its title and status.
    #[test]
    fn the_fields_decide_over_the_words() {
        let posting = |status, title: &str, state: Option<&str>| {
            let mut q = queue_at("b", None, &status_of(&[]));
            if let Some(state) = state {
                q.taken_in = true;
                q.submission = Some(1406);
                q.state = Some(state.into());
            }
            let words = "In main's queue.";
            Posting {
                status,
                title: title.into(),
                summary: match state {
                    Some(_) => summed(&q, words),
                    None => words.into(),
                },
                text: None,
            }
        };
        let read = |status, title: &str, state| told(Some(&posting(status, title, state)));
        assert_eq!(
            read(Status::Failure, "testing main + #12", Some("testing")),
            Told::Open
        );
        assert_eq!(
            read(Status::InProgress, "failed: app:test", Some("failed")),
            Told::SentBack { conflict: false }
        );
        assert_eq!(
            read(Status::Failure, "failed: app:test", Some("conflict")),
            Told::SentBack { conflict: true }
        );
        assert_eq!(read(Status::Queued, "queued", Some("landed")), Told::Landed);
        let mut waiting = posting(Status::Failure, "waiting: the next submit", None);
        waiting.summary = summed(&queue_at("b", None, &status_of(&[])), "Held.");
        assert_eq!(told(Some(&waiting)), Told::Open);
        let mut held = queue_at("b", None, &status_of(&[]));
        held.taken_in = true;
        held.state = Some("failed".into());
        held.waits_for = vec![NEXT_SUBMIT.into()];
        waiting.title = "waiting: needs 1 review".into();
        waiting.summary = summed(&held, "Held.");
        assert_eq!(told(Some(&waiting)), Told::Held);

        for (status, title) in [
            (Status::Failure, "failed: app:test"),
            (Status::Failure, "conflict: plan.py"),
            (Status::Success, "waiting: the next submit"),
            (Status::Failure, "conflict with #10"),
        ] {
            assert_eq!(read(status, title, None), Told::Open, "{title}");
        }
        assert_eq!(read(Status::Success, "landed as abc", None), Told::Open);
        assert_eq!(told(None), Told::Open);
    }

    /// A draft with no head: shown as a draft, with no forecast.
    #[test]
    fn a_draft_with_no_head_shows_no_forecast() {
        let w = waiting(
            &by_hand(),
            &["a draft".into()],
            None,
            queue_at("b", None, &status_of(&[])),
        );
        assert_eq!(w.posting.title, "waiting: a draft");
        assert!(
            !w.posting.summary.contains("Forecast:"),
            "{}",
            w.posting.summary
        );
        assert!(w.lines.is_empty(), "{:?}", w.lines);
    }

    /// A submit's pull request held for its submitter is queued, and names
    /// the next submit from its branch and the ready mark.
    #[test]
    fn what_a_held_pull_request_shows() {
        let w = waiting(
            &ours(Some(Why::SentBack)),
            &[NEXT_SUBMIT.into()],
            Some("forecast: merges onto main without conflict".into()),
            queue_at("b", None, &status_of(&[])),
        );
        assert_eq!(w.posting.status, Status::Queued);
        assert_eq!(w.posting.title, "waiting: the next submit");
        let s = &w.posting.summary;
        assert!(
            s.contains("sluice marked it a draft")
                && s.contains("The next `sluice submit main` from `unit/review`")
                && s.contains("marking it ready for review, by somebody who may push"),
            "{s}"
        );
        assert!(s.contains("Forecast: merges onto main"), "{s}");
    }

    /// Across hosts a pull request reads as sluice's check on its head says,
    /// whatever status GitHub keeps for it: each posting sluice makes, with
    /// its own status and with the `Failure` GitHub kept from an earlier one,
    /// draft and not, read by its fields, and with no block, open
    /// (`a-host-follows-a-request-by-sluices-check-on-its-head`).
    #[test]
    fn a_request_across_hosts_reads_as_its_check_says() {
        let names = BTreeMap::from([(12, "#12".to_string())]);
        let testing: Submission = serde_json::from_value(serde_json::json!({
            "schema": sluice_core::records::SUBMISSION_SCHEMA, "id": 12, "branch": "main",
            "head": "h", "from": { "agent": "a", "worktree": "pull/12" },
            "submitted": "2026-11-06T22:00:00Z", "after": [], "priority": 0, "attempt": 2,
            "state": "testing",
            "tested": { "combination": "c1c1c1c1", "on": "m0m0m0m0", "submissions": [12] },
        }))
        .unwrap();
        let blamed = Outcome::Failed {
            tasks: vec!["sh check.sh".into()],
            logs: Vec::new(),
            combination: Rev::new("c1c1c1c1"),
            ids: vec![12],
            timed_out: false,
        };
        let timed_out = Outcome::Failed {
            tasks: Vec::new(),
            logs: Vec::new(),
            combination: Rev::new("c1c1c1c1"),
            ids: vec![12],
            timed_out: true,
        };
        let conflict = Outcome::Conflict {
            paths: vec!["plan.py".into()],
            with: vec!["#11".into()],
        };
        let landed = Outcome::Landed {
            landed_as: Rev::new("l1l1l1l1"),
            beside: false,
            covered_by: None,
        };
        // Its queue on b, the host that posts it, its submission 12 there
        // in `state`, or not taken in.
        let on_b = |state: Option<&str>| {
            let at = state.map(|st| submitted(12, "pull/12", st));
            queue_at("b", at.as_ref(), &status_of(at.as_slice()))
        };
        // What each reads as, draft and not: sent back (and whether a
        // conflict), landed, or open with the title a wait shows.
        #[derive(Clone, Debug, PartialEq)]
        enum Read {
            SentBack(bool, String),
            Landed(String),
            Open(String),
        }
        let held = waiting(
            &ours(Some(Why::SentBack)),
            &[NEXT_SUBMIT.into()],
            None,
            on_b(Some("failed")),
        );
        let cases: Vec<(Shown, Read, Read)> = vec![
            (
                held.clone(),
                Read::SentBack(false, "waiting: the next submit".into()),
                Read::Open("waiting to be taken in by b".into()),
            ),
            (
                waiting(&by_hand(), &["1 review".into()], None, on_b(None)),
                Read::Open("waiting: needs 1 review".into()),
                Read::Open("waiting: needs 1 review".into()),
            ),
            (
                waiting(&by_hand(), &["a draft".into()], None, on_b(None)),
                Read::Open("waiting: a draft".into()),
                Read::Open("waiting: a draft".into()),
            ),
            (
                queued("main", &[], on_b(Some("queued"))),
                Read::Open("queued: next on main".into()),
                Read::Open("queued: next on main".into()),
            ),
            (
                queued("main", &["#11".into()], on_b(Some("queued"))),
                Read::Open("queued behind #11".into()),
                Read::Open("queued behind #11".into()),
            ),
            (
                queue_shown(
                    "main",
                    &testing,
                    &status_of(std::slice::from_ref(&testing)),
                    &names,
                    on_b(Some("testing")),
                ),
                Read::Open("testing main + #12".into()),
                Read::Open("testing main + #12".into()),
            ),
            (
                outcome_shown("main", &blamed, &names, on_b(Some("failed"))),
                Read::SentBack(false, "failed: sh check.sh".into()),
                Read::SentBack(false, "failed: sh check.sh".into()),
            ),
            (
                outcome_shown("main", &timed_out, &names, on_b(Some("failed"))),
                Read::SentBack(false, "failed: timed out".into()),
                Read::SentBack(false, "failed: timed out".into()),
            ),
            (
                outcome_shown("main", &conflict, &names, on_b(Some("conflict"))),
                Read::SentBack(true, "conflict: plan.py".into()),
                Read::SentBack(true, "conflict: plan.py".into()),
            ),
            (
                outcome_shown("main", &landed, &names, on_b(Some("landed"))),
                Read::Landed("landed as l1l1l1l".into()),
                Read::Landed("landed as l1l1l1l".into()),
            ),
        ];
        // One withdrawn there left the queue there, so a submit here brings
        // it back too.
        let withdrawn = format!("{WITHDRAWN_BY}the operator");
        let withdrawn = waiting(&by_hand(), &[withdrawn], None, on_b(Some("withdrawn")));
        assert!(left_by_its_check(Some(withdrawn.posting), "h"));
        let read = |posting: Option<Posting>, draft: bool| match as_its_check_says(
            posting.clone(),
            "h",
            draft,
            Some("b"),
        ) {
            Followed::SentBack {
                conflict,
                title,
                summary,
                head,
                draft: d,
            } => {
                let posting = posting.unwrap();
                assert_eq!(summary, words(&posting.summary), "{title}");
                assert_eq!((head.as_str(), d), ("h", draft), "{title}");
                Read::SentBack(conflict, title)
            }
            Followed::Landed {
                title,
                summary,
                head,
                draft: d,
            } => {
                let posting = posting.unwrap();
                assert_eq!(summary, words(&posting.summary), "{title}");
                assert_eq!((head.as_str(), d), ("h", draft), "{title}");
                Read::Landed(title)
            }
            Followed::Open {
                title,
                submission,
                head,
                draft: d,
                ..
            } => {
                assert!(submission.is_none(), "{title}");
                assert_eq!((head.as_deref(), d), (Some("h"), draft), "{title}");
                Read::Open(title)
            }
            _ => panic!("neither sent back, landed nor open"),
        };
        // With no block: open as its title says, whatever the title.
        let open = |p: &Posting| Read::Open(p.title.clone());
        for (shown, as_draft, out_of_draft) in cases {
            let own = shown.posting.clone();
            assert!(queue_of(&own.summary).is_some(), "{}", own.title);
            let unblocked = Posting {
                summary: words(&own.summary),
                ..own.clone()
            };
            let forms = [
                (own, as_draft.clone(), out_of_draft.clone()),
                (unblocked.clone(), open(&unblocked), open(&unblocked)),
            ];
            for (form, as_draft, out_of_draft) in forms {
                let sticky = Posting {
                    status: Status::Failure,
                    ..form.clone()
                };
                for posting in [form, sticky] {
                    let status = posting.status;
                    let block = queue_of(&posting.summary).is_some();
                    // A submit marks ready what reads sent back as a draft.
                    assert_eq!(
                        left_by_its_check(Some(posting.clone()), "h"),
                        matches!(as_draft, Read::SentBack(..)),
                        "{status:?}, block {block}, a submit's reading"
                    );
                    assert_eq!(
                        read(Some(posting.clone()), true),
                        as_draft,
                        "{status:?}, block {block}, a draft"
                    );
                    assert_eq!(
                        read(Some(posting), false),
                        out_of_draft,
                        "{status:?}, block {block}, out of draft"
                    );
                }
            }
        }
        // No check: open, and waiting.
        for draft in [true, false] {
            assert_eq!(read(None, draft), Read::Open("waiting".into()));
        }
        assert!(!left_by_its_check(None, "h"));
        // An open request's words beneath its state, as the check says
        // them, the first line naming its submission on b left out, and
        // the queue the check carries.
        match as_its_check_says(
            Some(queued("main", &[], on_b(Some("queued"))).posting),
            "h",
            false,
            Some("b"),
        ) {
            Followed::Open { lines, queue, .. } => {
                assert_eq!(
                    lines,
                    ["In main's queue; it lands once its combination passes."]
                );
                assert_eq!(queue.map(|q| q.submission), Some(Some(12)));
            }
            _ => panic!("not open"),
        }
    }

    /// Withdrawn by the operator: a hand-opened pull request someone other
    /// than its agent withdrew is queued, names who withdrew it, and says
    /// that a submit or a new approval submits it again; intake's
    /// own withdrawal, as its agent, is no one else's.
    #[test]
    fn what_a_withdrawn_pull_request_shows() {
        let w = waiting(
            &by_hand(),
            &[format!("{WITHDRAWN_BY}{}", withdrawer("operator"))],
            Some("forecast: merges onto main without conflict".into()),
            queue_at("b", None, &status_of(&[])),
        );
        assert_eq!(w.posting.status, Status::Queued);
        assert_eq!(w.posting.title, "waiting: withdrawn by the operator");
        let s = &w.posting.summary;
        assert!(
            s.contains("Withdrawn from main's queue by the operator")
                && s.contains(
                    "The next `sluice submit main` from `unit/review`, or a new approval by \
                     somebody who may push, submits it again."
                )
                && !s.contains("ready for review")
                && !s.contains("sluice marked it a draft"),
            "{s}"
        );
        assert!(s.contains("Forecast: merges onto main"), "{s}");
        assert_eq!(withdrawer("planner"), "the planner");
        assert_eq!(withdrawer("crw-2"), "crw-2");

        let sub = |by: &str| -> Submission {
            serde_json::from_value(serde_json::json!({
                "schema": sluice_core::records::SUBMISSION_SCHEMA, "id": 4, "branch": "main",
                "head": "h", "from": { "agent": "person", "worktree": "pull/4" },
                "submitted": "2026-10-23T10:00:00Z", "after": [], "priority": 0, "attempt": 1,
                "state": "withdrawn",
                "withdrawn": { "by": by, "at": "2026-10-23T10:00:05Z" },
            }))
            .unwrap()
        };
        assert_eq!(withdrawn_by_another(&sub("operator")), Some("operator"));
        assert_eq!(withdrawn_by_another(&sub("planner")), Some("planner"));
        assert_eq!(withdrawn_by_another(&sub("person")), None);
    }

    /// Blamed or in conflict: a submit's pull request is told it is a draft
    /// and each act that submits it again; one opened by hand is told to
    /// submit a fix or have it approved, and how the same commits go again.
    #[test]
    fn the_comment_on_a_pull_request_sent_back() {
        let names = BTreeMap::from([(4, "#4".to_string())]);
        let failed = Outcome::Failed {
            tasks: vec!["sh check.sh".into()],
            logs: Vec::new(),
            combination: Rev::new("c1c1c1c1"),
            ids: vec![4],
            timed_out: false,
        };
        let conflict = Outcome::Conflict {
            paths: vec!["plan.py".into()],
            with: vec!["#3".into()],
        };
        for o in [&failed, &conflict] {
            let mine = comment(&ours(None), o, &names).unwrap();
            assert!(
                mine.contains(
                    "sluice marked it a draft. The next `sluice submit main` from \
                     `unit/review` submits it again. So does marking it ready for review, by \
                     somebody who may push, or by anybody once somebody who may push approved \
                     it again."
                ),
                "{mine}"
            );
            assert!(
                !mine.contains("Push a fix") && !mine.contains("and push"),
                "{mine}"
            );
            let hand = comment(&by_hand(), o, &names).unwrap();
            for part in [
                "then submit it by `sluice submit main` from `unit/review` or have somebody who \
                 may push approve it.",
                "To submit the same commits again, submit them, have them approved again, or \
                 have somebody who may push mark this pull request a draft and then ready for \
                 review.",
            ] {
                assert!(hand.contains(part), "{part}: {hand}");
            }
            assert!(!hand.contains("sluice marked it a draft"), "{hand}");
        }
        let landed = Outcome::Landed {
            landed_as: Rev::new("l1"),
            beside: false,
            covered_by: None,
        };
        assert!(comment(&ours(None), &landed, &names).is_none());
    }

    /// Each way a request left the queue or waits for a word names the acts
    /// that bring it back, and no act that does not: an approval alone or a
    /// ready mark alone brings back no withdrawn one, a ready mark offers no
    /// new head, and a branch that sluice lands on names the submit alone.
    #[test]
    fn the_words_name_each_way_back() {
        let queue = || queue_at("b", None, &status_of(&[]));
        let words = |way: &Way<'_>, missing: &str| {
            waiting(way, &[missing.to_string()], None, queue())
                .posting
                .summary
        };
        let submit = "`sluice submit main` from `unit/review`";
        let held = |why| words(&ours(why), NEXT_SUBMIT);
        for why in [Why::SentBack, Why::Drafted] {
            let s = held(Some(why));
            assert!(
                s.contains(submit)
                    && s.contains("So does marking it ready for review, by somebody who may push"),
                "{s}"
            );
        }
        let s = held(Some(Why::Withdrawn));
        assert!(
            s.contains(submit)
                && s.contains("a new approval by somebody who may push, once it is marked ready")
                && s.contains(MARK_ALONE)
                && !s.contains("So does marking it"),
            "{s}"
        );
        let s = held(None);
        assert!(
            s.contains(submit)
                && s.contains("an approval of this commit")
                && s.contains("A ready mark alone does not offer the new head."),
            "{s}"
        );
        let s = words(&by_hand(), &format!("{WITHDRAWN_BY}the operator"));
        assert!(s.contains(submit) && s.contains("a new approval"), "{s}");
        let s = words(&by_hand(), A_WORD);
        assert!(
            s.contains(submit) && s.contains("once somebody who may push approves it"),
            "{s}"
        );

        let bolt = |ours| Way {
            from: "bolt/x",
            ours,
            landed_on: true,
            left: Some(Why::SentBack),
            ..by_hand()
        };
        let submit = "`sluice submit main --head bolt/x`";
        let failed = Outcome::Failed {
            tasks: vec!["sh check.sh".into()],
            logs: Vec::new(),
            combination: Rev::new("c1c1c1c1"),
            ids: vec![4],
            timed_out: false,
        };
        let names = BTreeMap::from([(4, "#4".to_string())]);
        for s in [
            words(&bolt(true), NEXT_SUBMIT),
            words(&bolt(false), &format!("{WITHDRAWN_BY}the operator")),
            words(&bolt(false), A_SUBMIT),
            comment(&bolt(true), &failed, &names).unwrap(),
            comment(&bolt(false), &failed, &names).unwrap(),
        ] {
            assert!(s.contains(submit), "{s}");
            for no in [
                "have somebody",
                "approved",
                "a new approval",
                "ready for review",
            ] {
                assert!(!s.contains(no), "{no}: {s}");
            }
        }
    }

    /// A timeline whose acts are `acts`, each at a minute of 21 o'clock.
    fn acts(acts: &[(Did, u32, By)]) -> Timeline {
        Timeline {
            acts: acts
                .iter()
                .map(|(did, m, by)| super::super::forge::TimelineAct {
                    did: *did,
                    at: format!("2026-11-06T21:{m:02}:00Z").parse().unwrap(),
                    by: by.clone(),
                })
                .collect(),
            whole: true,
            based: None,
        }
    }

    /// Intake withdraws as a request's own agent whatever happened to it,
    /// so its timeline says why it left: a draft or a close by a person
    /// between the submission and its leaving. What it does not say, or
    /// says of sluice's app or of nobody, is a withdrawal, as is each by
    /// anybody else.
    #[test]
    fn a_timeline_says_why_a_submission_left() {
        use sluice_core::records::LogLine;
        let ann = || By::Login("ann".into());
        let left = |by: &str| {
            let at = "2026-11-06T21:17:42Z";
            let log = vec![LogLine {
                schema: sluice_core::records::LOG_SCHEMA.into(),
                at: at.into(),
                event: Event::Withdrawn {
                    id: 7,
                    by: by.into(),
                    handed_over_to: None,
                },
            }];
            (withdrawn(serde_json::json!({ "by": by, "at": at })), log)
        };
        let (own, log) = left("unit/a");
        let why = |t: &[(Did, u32, By)]| why_left(&own, &log, Some(&acts(t)));
        assert_eq!(why(&[(Did::Draft, 10, ann())]), Why::Drafted);
        assert_eq!(why(&[(Did::Closed, 10, ann())]), Why::Closed);
        assert_eq!(
            why(&[(Did::Closed, 9, ann()), (Did::Draft, 10, ann())]),
            Why::Drafted,
            "the last says it"
        );
        assert_eq!(
            why(&[(Did::Draft, 9, ann()), (Did::Draft, 10, By::App)]),
            Why::Drafted,
            "sluice's own draft mark undoes nothing"
        );
        for none in [
            &[][..],
            &[(Did::Draft, 10, By::App)],
            &[(Did::Draft, 10, By::Unnamed)],
            &[(Did::Draft, 18, ann())],
            &[(Did::Ready, 10, ann())],
            &[(Did::Closed, 9, ann()), (Did::Reopened, 10, ann())],
            &[(Did::Closed, 9, ann()), (Did::Reopened, 10, By::Unnamed)],
            &[(Did::Draft, 9, ann()), (Did::Ready, 10, By::App)],
        ] {
            assert_eq!(why(none), Why::Withdrawn, "{none:?}");
        }
        assert_eq!(why_left(&own, &log, None), Why::Withdrawn);
        let drafted = acts(&[(Did::Draft, 10, ann())]);
        let short = Timeline {
            whole: false,
            ..drafted.clone()
        };
        assert_eq!(why_left(&own, &log, Some(&short)), Why::Withdrawn);
        let (other, log) = left("operator");
        assert_eq!(why_left(&other, &log, Some(&drafted)), Why::Withdrawn);
        let mut blamed = own.clone();
        blamed.state = State::Failed;
        assert_eq!(why_left(&blamed, &log, None), Why::SentBack);
    }

    /// An approval is a word from as many as the policy asks, and one at
    /// least, by the last to give it; given before the base last changed it
    /// is none, nor is one that a submission's leaving ended.
    #[test]
    fn an_approval_is_a_word_for_its_head_and_base() {
        let at =
            |m: u32| -> DateTime<Utc> { format!("2026-11-06T21:{m:02}:30.5Z").parse().unwrap() };
        let by = |user: &str, m: u32| Review {
            user: user.into(),
            state: "APPROVED".into(),
            commit: "h".into(),
            submitted_at: Some(at(m)),
            may_push: true,
        };
        let p = pull_at("h");
        let two = [by("bob", 5), by("ann", 3)];
        let word = |needed, based, left: Option<Left>| {
            let given = approvals_as_word(&p, &two, needed, left.as_ref());
            approved_word(&given, needed, based, None).and_then(|w| w.by)
        };
        for needed in 0..3 {
            assert_eq!(word(needed, None, None).as_deref(), Some("bob"));
        }
        assert_eq!(word(3, None, None), None);
        assert_eq!(word(1, Some(at(4)), None).as_deref(), Some("bob"));
        assert_eq!(word(2, Some(at(4)), None), None);
        assert_eq!(word(1, Some(at(6)), None), None);
        let left = |m, why, readied| Left {
            why,
            at: at(m).trunc_subsecs(0),
            submitted: false,
            readied,
        };
        assert!(word(1, None, Some(left(4, Why::Withdrawn, false))).is_some());
        assert_eq!(word(1, None, Some(left(5, Why::Withdrawn, true))), None);
        assert_eq!(word(1, None, Some(left(5, Why::SentBack, false))), None);
        assert!(word(1, None, Some(left(5, Why::SentBack, true))).is_some());
        assert!(word(1, None, Some(left(5, Why::Closed, false))).is_some());
        let refused = SubmitRecord {
            offers: false,
            ..a_record(None)
        };
        let given = approving(&two, "h");
        let kept = approved_word(&given, 1, None, Some(&refused)).unwrap();
        assert_eq!(kept.priority, 5, "a refused group act's");
        assert_eq!(submitted_word(Some(&refused), None), None);
        let alone = approved_word(&given, 1, None, Some(&a_record(None))).unwrap();
        assert_eq!(alone.priority, 0);
    }

    /// Who took a request out of the queue: the last whose approval of its
    /// head ended, whichever way, and nobody while each stands. A request
    /// for changes says that its author approved before only where that is
    /// known.
    #[test]
    fn the_last_approval_to_end_says_whose_it_was() {
        let of = |user: &str, state: &str, m: u32| Review {
            user: user.into(),
            state: state.into(),
            commit: "h".into(),
            submitted_at: Some(format!("2026-11-06T21:{m:02}:00Z").parse().unwrap()),
            may_push: user != "reader",
        };
        let said = |reviews: &[Review]| taken_back(reviews, "h", "ann");
        assert_eq!(
            said(&[of("ann", "APPROVED", 1), of("bob", "COMMENTED", 2)]),
            None
        );
        let back = Some("ann took the approval back.".to_string());
        let ann = of("ann", "DISMISSED", 1);
        assert_eq!(said(&[ann.clone(), of("bob", "APPROVED", 2)]), back);
        assert_eq!(said(&[of("ann", "CHANGES_REQUESTED", 1)]), back);
        let bob = of("bob", "CHANGES_REQUESTED", 2);
        let asked = Some("bob asked for changes.".to_string());
        assert_eq!(said(&[ann, bob.clone()]), asked);
        let before = of("bob", "APPROVED", 1);
        let bobs = Some("bob took the approval back.".to_string());
        assert_eq!(said(&[before, bob.clone()]), bobs);
        let reader = Some("The approval by reader counts no more.".to_string());
        assert_eq!(said(&[of("reader", "APPROVED", 1)]), reader);
        let older = Review {
            commit: "g".into(),
            ..bob
        };
        assert_eq!(said(&[older]), None);
    }

    /// Pull request 4 into main from `unit/a`, out of draft at `head`.
    fn pull_at(head: &str) -> Pull {
        Pull {
            number: 4,
            node_id: "PR_4".into(),
            title: "unit/a".into(),
            body: String::new(),
            author: "sluice".into(),
            draft: false,
            open: true,
            head: head.into(),
            head_ref: "unit/a".into(),
            head_repo: "o/r".into(),
            base: "main".into(),
            updated_at: None,
            merged: false,
        }
    }

    /// The `sluice` check of a request landed beside the queue says
    /// so, that no check ran, and the result that covers it, as its
    /// landing commit names it; an outcome recorded with none says
    /// what it said before.
    #[test]
    fn a_landing_beside_the_queue_says_no_check_ran() {
        let on_b = || {
            queue_at(
                "b",
                Some(&submitted(12, "pull/12", "landed")),
                &status_of(&[]),
            )
        };
        let covered = outcome_shown(
            "main",
            &Outcome::Landed {
                landed_as: Rev::new("0cef58d1234"),
                beside: true,
                covered_by: Some(CoveringVerdict {
                    at: Rev::new("e25fea4c0ffee0000000000000000000000000ab"),
                    result: "passed".into(),
                    ran: 141,
                    replayed: 0,
                }),
            },
            &BTreeMap::new(),
            on_b(),
        );
        assert_eq!(covered.posting.status, Status::Success);
        assert_eq!(covered.posting.title, "landed as 0cef58d beside the queue");
        assert_eq!(
            words(&covered.posting.summary),
            "Submission 12 on b.\n\nLanded on main as `0cef58d` beside the queue, with no check run: no required \
             check reads its changes. Covered by the result at `e25fea4`, passed (141 run, 0 \
             replayed)."
        );

        let shown = outcome_shown(
            "main",
            &Outcome::Landed {
                landed_as: Rev::new("l1abcdef0"),
                beside: true,
                covered_by: None,
            },
            &BTreeMap::new(),
            on_b(),
        );
        assert_eq!(shown.posting.title, "landed as l1abcde beside the queue");
        assert_eq!(
            words(&shown.posting.summary),
            "Submission 12 on b.\n\nLanded on main as `l1abcde` beside the queue, with no check run: no required \
             check reads its changes."
        );
    }

    /// A submit's ready mark: a draft first unless it is one, read back,
    /// and made again the next second while it reads before the second
    /// it counts from, three times at most, then refused naming both
    /// times. GitHub's clock is the test's, a second on with each mark,
    /// so no case depends on where the host's second ends.
    #[test]
    fn a_submits_ready_mark_is_read_back() {
        crate::in_kit(|kit, _| {
            let dir = kit.state().join("pulls-ready");
            std::fs::create_dir_all(&dir).unwrap();
            let repo = Repo::from_url("https://github.com/o/r.git").unwrap();
            let f = FileForge::new(&dir.join("github.json"), &repo);
            let n = f
                .open_by("ann", "main", "unit/a", "aaa", false, None)
                .unwrap();
            let t = |s: i64| {
                "2026-12-18T07:42:14Z".parse::<DateTime<Utc>>().unwrap()
                    + chrono::TimeDelta::seconds(s)
            };
            f.stamp_from(t(0), chrono::TimeDelta::seconds(1));
            let marks = || f.readied(&repo, n).unwrap();
            // Out of draft and nothing to count from: a draft, then ready.
            mark_ready(&f, &repo, n, false, None).unwrap();
            assert_eq!(marks(), [t(0)]);
            assert!(!f.pull(&repo, n).unwrap().unwrap().draft);
            // A draft already: ready, and read back at the second it counts
            // from.
            f.set_draft(n, true).unwrap();
            mark_ready(&f, &repo, n, true, Some(t(1))).unwrap();
            assert_eq!(marks(), [t(0), t(1)]);
            // GitHub a second behind: its mark reads t(2) and the host
            // counts from t(3), so it is made again the next second.
            mark_ready(&f, &repo, n, false, Some(t(3))).unwrap();
            assert_eq!(marks(), [t(0), t(1), t(2), t(3)]);
            // Never at or after it: refused after three tries.
            let e = mark_ready(&f, &repo, n, false, Some(t(60)))
                .unwrap_err()
                .to_string();
            assert_eq!(marks()[4..], [t(4), t(5), t(6)]);
            assert_eq!(
                e,
                format!(
                    "#{n}'s ready mark reads 2026-12-18T07:42:20Z on GitHub, and a submit's counts \
                     from 2026-12-18T07:43:14Z, when its submission left the queue, after 3 \
                     tries: GitHub's clock may be behind this host's; submit again"
                )
            );
        })
    }

    /// The second a submission left the queue: its withdrawal, blame or
    /// conflict, whichever the log holds last for it.
    #[test]
    fn when_a_submission_left() {
        use sluice_core::records::LogLine;
        let line = |at: &str, event: Event| LogLine {
            schema: sluice_core::records::LOG_SCHEMA.into(),
            at: at.into(),
            event,
        };
        let log = [
            line(
                "2026-10-23T10:00:00Z",
                Event::Blamed {
                    id: 1,
                    combination: Rev::new("c"),
                },
            ),
            line(
                "2026-10-23T10:00:05Z",
                Event::Withdrawn {
                    id: 2,
                    by: "unit/a".into(),
                    handed_over_to: None,
                },
            ),
        ];
        let at = |s: &str| DateTime::parse_from_rfc3339(s).unwrap().with_timezone(&Utc);
        assert_eq!(removal(&log, 1), Some(at("2026-10-23T10:00:00Z")));
        assert_eq!(removal(&log, 2), Some(at("2026-10-23T10:00:05Z")));
        assert_eq!(removal(&log, 3), None);
        // A ready mark counts from the second it left; one in the second
        // it was submitted in is the act that submitted it.
        let sub = |id: u64, submitted: &str| -> Submission {
            serde_json::from_value(serde_json::json!({
                "schema": sluice_core::records::SUBMISSION_SCHEMA, "id": id, "branch": "main",
                "head": "h", "from": { "agent": "unit/a", "worktree": "pull/4" },
                "submitted": submitted, "after": [], "priority": 0, "attempt": 1,
                "state": "failed",
            }))
            .unwrap()
        };
        assert_eq!(
            acts_from(&log, &sub(2, "2026-10-23T09:59:00Z")),
            at("2026-10-23T10:00:05Z")
        );
        assert_eq!(
            acts_from(&log, &sub(1, "2026-10-23T10:00:00Z")),
            at("2026-10-23T10:00:01Z")
        );
        assert_eq!(
            acts_from(&log, &sub(3, "2026-10-23T10:01:00Z")),
            at("2026-10-23T10:01:01Z")
        );
    }

    /// A submission from pull request 4 into main, withdrawn as `withdrawn`
    /// says, its record as JSON.
    fn withdrawn(withdrawn: serde_json::Value) -> Submission {
        serde_json::from_value(serde_json::json!({
            "schema": sluice_core::records::SUBMISSION_SCHEMA, "id": 7, "branch": "main",
            "head": "h", "from": { "agent": "unit/a", "worktree": "pull/4" },
            "submitted": "2026-11-06T21:00:00Z", "after": [], "priority": 0, "attempt": 1,
            "state": "withdrawn", "withdrawn": withdrawn,
        }))
        .unwrap()
    }

    /// A withdrawal for a hand-over of intake is told by the host its
    /// record names, whatever its words, and holds no request: it is no
    /// leaving and no one else's withdrawal, so a word stands through it.
    #[test]
    fn a_hand_overs_withdrawal_holds_no_request() {
        let e = withdrawn(serde_json::json!({
            "by": "anything at all", "at": "2026-11-06T21:17:42Z", "handed_over_to": "b",
        }));
        assert!(handed_over(&e));
        assert!(!left_unlanded(&e));
        assert_eq!(withdrawn_by_another(&e), None);
        // Any other withdrawal ends the word, whatever its words: the
        // operator's, its agent's, and one in a hand-over's words that names
        // no host.
        for by in [
            "operator",
            "planner",
            "unit/a",
            "b takes main's pull requests in",
        ] {
            let e = withdrawn(serde_json::json!({ "by": by, "at": "2026-11-06T21:17:42Z" }));
            assert!(!handed_over(&e), "{by}");
            assert!(left_unlanded(&e), "{by}");
            assert_eq!(why_left(&e, &[], None), Why::Withdrawn, "{by}");
        }
        // A submission blamed is no hand-over whatever it says.
        let mut blamed =
            withdrawn(serde_json::json!({ "by": "x", "at": "t", "handed_over_to": "b" }));
        blamed.state = State::Failed;
        assert!(!handed_over(&blamed));
        assert!(left_unlanded(&blamed));
    }

    /// On GitHub's fake: blamed, then submitted again by a submit whose ready
    /// mark came before the core withdrew the blamed submission as it queued
    /// the new one. The resubmission's withdrawal is no leaving: the request
    /// is not held, so no pass marks it a draft and withdraws what the submit
    /// queued (#285 and #287, 2026-10-29).
    #[test]
    fn a_resubmissions_withdrawal_holds_no_ready_mark_back() {
        crate::in_kit(|kit, _| {
            use sluice_core::records::LogLine;
            let dir = kit.state().join("pulls-resub");
            std::fs::create_dir_all(&dir).unwrap();
            let repo = Repo::from_url("https://github.com/o/r.git").unwrap();
            let f = FileForge::new(&dir.join("github.json"), &repo);
            let body = description(&[], Some("unit/a"), 0, None, "");
            let n = f
                .open(&repo, "main", "unit/a", "A", &body, false)
                .unwrap()
                .number;
            let now = Utc::now().trunc_subsecs(0);
            let at = |t: DateTime<Utc>| t.to_rfc3339_opts(chrono::SecondsFormat::Secs, true);
            let line = |t: DateTime<Utc>, event: Event| LogLine {
                schema: sluice_core::records::LOG_SCHEMA.into(),
                at: at(t),
                event,
            };
            let blamed = now - chrono::TimeDelta::seconds(600);
            let mut log = vec![line(
                blamed,
                Event::Blamed {
                    id: 1,
                    combination: Rev::new("c"),
                },
            )];
            // The submit's ready mark, counted from when the blamed one left.
            mark_ready(&f, &repo, n, false, Some(blamed)).unwrap();
            // The core queues the new head seconds later, withdrawing the
            // blamed one as it does.
            log.push(line(
                now + chrono::TimeDelta::seconds(3),
                Event::Withdrawn {
                    id: 1,
                    by: RESUBMISSION.into(),
                    handed_over_to: None,
                },
            ));
            let p = f.pull(&repo, n).unwrap().unwrap();
            assert!(!p.draft, "{p:?}");
            let old: Submission = serde_json::from_value(serde_json::json!({
                "schema": sluice_core::records::SUBMISSION_SCHEMA, "id": 1, "branch": "main",
                "head": p.head, "from": { "agent": "unit/a", "worktree": place(n) },
                "submitted": at(blamed - chrono::TimeDelta::seconds(600)), "after": [],
                "priority": 0, "attempt": 1, "state": "withdrawn",
                "withdrawn": { "by": RESUBMISSION, "at": at(now + chrono::TimeDelta::seconds(3)) },
            }))
            .unwrap();
            assert_eq!(acts_from(&log, &old), blamed);
            let marks = f.timeline(&repo, n).unwrap().readied_by_app();
            assert!(
                readied_since(&marks, acts_from(&log, &old)),
                "the submit's ready mark is held back"
            );
            // One that only a resubmission ever withdrew left then.
            let queued = [line(
                now,
                Event::Withdrawn {
                    id: 2,
                    by: RESUBMISSION.into(),
                    handed_over_to: None,
                },
            )];
            assert_eq!(removal(&queued, 2), Some(now));
        })
    }
}
