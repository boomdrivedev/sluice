//! [`Forge`] over GitHub's REST API, as the app with its installation token:
//! pull requests, their reviews, the checks on their heads and their
//! timelines read; sluice's check run and comments posted. A list is read a
//! hundred at a time until a page comes back short. A branch's open pull
//! requests are read whole by one GraphQL query, fifty at a time, from
//! GraphQL's own allowance; one whose checks or reviews go on past what that
//! query gives is read to their end by queries of its own. A pull request is marked a draft or ready for
//! review through GraphQL, the one API that can. A check run, a comment or a
//! pull request whose making's answer was not read is read back on GitHub
//! before it is made again
//! (`a-forge-write-that-makes-something-is-read-back-before-it-is-made-again`).

use std::collections::BTreeSet;

use anyhow::{anyhow, bail, Context, Result};
use chrono::{DateTime, Utc};
use serde_json::{json, Value};

use super::app::{App, Bearer, Call, Repo};
use super::forge::{
    By, Check, Comment, Did, Forge, Listed, Lists, Posted, Posting, Pull, Request, Review,
    Standing, Status, Timeline, TimelineAct, Whole, SLUICE_CHECK,
};

/// The most a page of a list holds.
const PAGE: usize = 100;

/// What each query asks of a pull request's reviews that decide anything,
/// of those who may push to the repository (`writersOnly`), as GitHub's own
/// protection counts them: whether they go on, and each of them.
macro_rules! reviews {
    () => {
        "pageInfo { hasNextPage endCursor }
         nodes { author { login } state submittedAt commit { oid } }"
    };
}

/// What each query asks of the checks and statuses on a pull request's head:
/// whether they go on, and each of them.
macro_rules! contexts {
    () => {
        "pageInfo { hasNextPage endCursor }
         nodes {
           __typename
           ... on CheckRun { databaseId name status conclusion title summary text
                             checkSuite { app { databaseId } } }
           ... on StatusContext { context state }
         }"
    };
}

/// The query that reads a branch's open pull requests, fifty to a page:
/// about three points of GraphQL's allowance a page.
const REQUESTS: &str = concat!(
    "query($owner: String!, $name: String!, $base: String!, $after: String) {
  repository(owner: $owner, name: $name) {
    pullRequests(states: OPEN, baseRefName: $base, first: 50, after: $after) {
      pageInfo { hasNextPage endCursor }
      nodes {
        number id title body isDraft updatedAt headRefOid headRefName
        author { __typename login } headRepository { nameWithOwner } baseRefName
        latestOpinionatedReviews(first: 30, writersOnly: true) { ",
    reviews!(),
    " }
        acts: timelineItems(
          itemTypes: [READY_FOR_REVIEW_EVENT, CONVERT_TO_DRAFT_EVENT, CLOSED_EVENT], last: 30
        ) {
          pageInfo { hasPreviousPage }
          nodes {
            __typename
            ... on ReadyForReviewEvent { createdAt actor { __typename login } }
            ... on ConvertToDraftEvent { createdAt actor { __typename login } }
            ... on ClosedEvent { createdAt actor { __typename login } }
          }
        }
        based: timelineItems(
          itemTypes: [BASE_REF_CHANGED_EVENT, AUTOMATIC_BASE_CHANGE_SUCCEEDED_EVENT], last: 1
        ) {
          nodes {
            __typename
            ... on BaseRefChangedEvent { createdAt }
            ... on AutomaticBaseChangeSucceededEvent { createdAt }
          }
        }
        commits(last: 1) { nodes { commit { statusCheckRollup { contexts(first: 100) { ",
    contexts!(),
    " } } } } }
      }
    }
  }
}"
);

/// The query that reads what one pull request's lists hold after a cursor,
/// each list only where it goes on: a point of GraphQL's allowance.
const FURTHER: &str = concat!(
    "query($id: ID!, $moreChecks: Boolean!, $checks: String,
      $moreReviews: Boolean!, $reviews: String) {
  node(id: $id) {
    ... on PullRequest {
      headRefOid
      latestOpinionatedReviews(first: 100, after: $reviews, writersOnly: true)
        @include(if: $moreReviews) { ",
    reviews!(),
    " }
      commits(last: 1) @include(if: $moreChecks) {
        nodes { commit { statusCheckRollup { contexts(first: 100, after: $checks) { ",
    contexts!(),
    " } } } }
      }
    }
  }
}"
);

/// The query that reads who wrote a pull request's description and who
/// edited it, asked only where a submit would change the text of a request
/// sluice's app opened.
const EDITS: &str = "query($id: ID!, $after: String) {
  node(id: $id) {
    ... on PullRequest {
      author { __typename login }
      userContentEdits(first: 100, after: $after) {
        pageInfo { hasNextPage endCursor }
        nodes { editor { __typename login } }
      }
    }
  }
}";

/// Where a pull request of either query holds its reviews, and the checks
/// and statuses on its head.
const REVIEWS: &str = "/latestOpinionatedReviews";
const CONTEXTS: &str = "/commits/nodes/0/commit/statusCheckRollup/contexts";

impl App {
    fn repo_path(repo: &Repo, rest: &str) -> String {
        format!("/repos/{}/{}{rest}", repo.owner, repo.name)
    }

    /// Every item of a list, page by page; `items` picks the list out of
    /// a page's JSON.
    fn all(
        &self,
        repo: &Repo,
        path: &str,
        items: fn(&Value) -> Option<&Vec<Value>>,
    ) -> Result<Vec<Value>> {
        Ok(self.pages(repo, path, items)?.0)
    }

    /// [`App::all`], and whether GitHub sent any page afresh rather than
    /// answering that what the host keeps of it stands.
    fn pages(
        &self,
        repo: &Repo,
        path: &str,
        items: fn(&Value) -> Option<&Vec<Value>>,
    ) -> Result<(Vec<Value>, bool)> {
        let sep = if path.contains('?') { '&' } else { '?' };
        let mut out = Vec::new();
        let mut changed = false;
        for page in 1.. {
            let (v, fresh) = self.get_fresh(
                &format!("{path}{sep}per_page={PAGE}&page={page}"),
                Bearer::Repo(repo),
            )?;
            changed |= fresh;
            let got = items(&v).cloned().unwrap_or_default();
            let n = got.len();
            out.extend(got);
            if n < PAGE {
                break;
            }
        }
        Ok((out, changed))
    }

    /// Whether `user` may push to `repo`, by the highest role GitHub gives
    /// it there: `write`, which a maintainer reads as too, or `admin`.
    /// Nobody may whom GitHub does not name, or knows nothing of there.
    fn user_may_push(&self, repo: &Repo, user: &str) -> Result<bool> {
        if user.is_empty() {
            return Ok(false);
        }
        let path = format!("/collaborators/{}/permission", in_query(user));
        let role = self.get_found(&Self::repo_path(repo, &path), Bearer::Repo(repo))?;
        Ok(role.is_some_and(|r| matches!(r["permission"].as_str(), Some("admin" | "write"))))
    }

    /// The pull request `n` of the query's answer, the app's check runs
    /// told apart by its id `app`, with each of its lists read to its end.
    /// A list that goes on is asked for no more on a draft or a fork's pull
    /// request, which no list decides anything of. A spent allowance is an
    /// error; a further part refused otherwise is that pull request's alone.
    fn to_its_end(&self, repo: &Repo, mut n: Value, app: u64, bot: &str) -> Result<Request> {
        let mut q = request(&n, app, bot)?;
        if next_part(n.pointer(CONTEXTS)).is_ok_and(|c| c.is_none())
            && next_part(n.pointer(REVIEWS)).is_ok_and(|c| c.is_none())
        {
            return Ok(q);
        }
        if q.pull.draft || !q.pull.from_repo(repo) {
            q.lists = Lists::Unread;
            return Ok(q);
        }
        match self.read_on(repo, &mut n) {
            Ok(true) => return request(&n, app, bot),
            Ok(false) => q.lists = Lists::Moved,
            Err(e) if crate::retry::limited(&e).is_some() => return Err(e),
            Err(e) => q.lists = Lists::Refused(format!("{e:#}")),
        }
        Ok(q)
    }

    /// Add to the lists of the pull request `n` what GitHub holds of each
    /// after the part `n` has, until none goes on; `false` where its head
    /// moved meanwhile, so the parts are of two heads.
    fn read_on(&self, repo: &Repo, n: &mut Value) -> Result<bool> {
        loop {
            let checks = next_part(n.pointer(CONTEXTS))?;
            let reviews = next_part(n.pointer(REVIEWS))?;
            if checks.is_none() && reviews.is_none() {
                return Ok(true);
            }
            let asked = further_request(&n["id"], checks.as_deref(), reviews.as_deref());
            let body = asked.to_string();
            let v = self.post_api(Call::Read, "/graphql", Bearer::Repo(repo), &body)?;
            graphql_reply(&v)?;
            let more = &v["data"]["node"];
            if !more.is_object() {
                bail!("POST /graphql: GitHub answered no pull request");
            }
            if more["headRefOid"] != n["headRefOid"] {
                return Ok(false);
            }
            for (list, after) in [(CONTEXTS, checks), (REVIEWS, reviews)] {
                if let Some(after) = after {
                    join(n, more, list, &after)?;
                }
            }
        }
    }

    /// Make something on `repo` with a `POST` of `body` to `path`, read from
    /// GitHub's answer by `answer`
    /// (`a-forge-write-that-makes-something-is-read-back-before-it-is-made-again`).
    /// A call whose answer was not read is not made again until `held` reads
    /// whether GitHub holds what it made: what it holds is carried on, and
    /// what it lacks is made then, once more.
    fn make<T>(
        &self,
        repo: &Repo,
        path: &str,
        body: &str,
        answer: impl Fn(&Value) -> Result<T>,
        held: impl FnOnce() -> Result<Option<T>>,
    ) -> Result<T> {
        let post = || self.post_api(Call::Make, path, Bearer::Repo(repo), body);
        match post() {
            Ok(v) => answer(&v),
            Err(e) if sluice_seams::unanswered(&e) => {
                match held().with_context(|| format!("{e:#}; reading whether it was made"))? {
                    Some(made) => Ok(made),
                    None => answer(&post()?),
                }
            }
            Err(e) => Err(e),
        }
    }
}

/// The id GitHub gave what it just made, a check run or a comment.
fn made_id(v: &Value, what: &str) -> Result<u64> {
    v["id"]
        .as_u64()
        .ok_or_else(|| anyhow!("GitHub made a {what} and gave it no id"))
}

fn text(v: &Value) -> String {
    v.as_str().unwrap_or_default().to_string()
}

/// The account GitHub shows in place of an author it no longer names.
const NO_LONGER_NAMED: &str = "ghost";

/// Whether an author is a person: `kind`, what GitHub says its account is,
/// is a user's, and `login` is one GitHub still names.
fn is_person(kind: &Value, login: &Value) -> bool {
    kind == "User" && login.as_str().is_some_and(|l| l != NO_LONGER_NAMED)
}

fn pull(v: &Value) -> Result<Pull> {
    Ok(Pull {
        number: v["number"]
            .as_u64()
            .ok_or_else(|| anyhow!("a pull request with no number"))?,
        node_id: text(&v["node_id"]),
        title: text(&v["title"]),
        body: text(&v["body"]),
        author: text(&v["user"]["login"]),
        by_person: is_person(&v["user"]["type"], &v["user"]["login"]),
        draft: v["draft"].as_bool().unwrap_or(false),
        open: v["state"] == "open",
        head: text(&v["head"]["sha"]),
        head_ref: text(&v["head"]["ref"]),
        head_repo: text(&v["head"]["repo"]["full_name"]),
        base: text(&v["base"]["ref"]),
        updated_at: v["updated_at"]
            .as_str()
            .and_then(|t| DateTime::parse_from_rfc3339(t).ok())
            .map(|t| t.with_timezone(&Utc)),
        merged: v["merged_at"].is_string(),
    })
}

/// `s` as a query of a URL carries it.
fn in_query(s: &str) -> String {
    s.bytes().fold(String::new(), |mut out, b| {
        match b {
            b'a'..=b'z' | b'A'..=b'Z' | b'0'..=b'9' | b'-' | b'.' | b'_' | b'~' | b'/' => {
                out.push(char::from(b))
            }
            _ => out.push_str(&format!("%{b:02X}")),
        }
        out
    })
}

/// A check run's standing from its status and conclusion.
fn run_standing(v: &Value) -> Standing {
    if v["status"] != "completed" {
        return Standing::Pending;
    }
    match v["conclusion"].as_str() {
        Some("success") => Standing::Passed,
        Some("neutral" | "skipped") => Standing::Skipped,
        _ => Standing::Failed,
    }
}

/// A commit status's standing from its state.
fn status_standing(state: &str) -> Standing {
    match state {
        "success" => Standing::Passed,
        // `expected`, GraphQL's: a required status not yet reported.
        "pending" | "expected" => Standing::Pending,
        _ => Standing::Failed,
    }
}

fn posting_json(name: &str, posting: &Posting) -> Value {
    let (status, conclusion) = match posting.status {
        Status::Queued => ("queued", None),
        Status::InProgress => ("in_progress", None),
        Status::Failure => ("completed", Some("failure")),
        Status::Success => ("completed", Some("success")),
        Status::Neutral => ("completed", Some("neutral")),
    };
    // GitHub takes no output without a summary.
    let summary = if posting.summary.is_empty() {
        &posting.title
    } else {
        &posting.summary
    };
    let mut v = json!({
        "name": name,
        "status": status,
        "output": { "title": posting.title, "summary": summary },
    });
    if let Some(text) = &posting.text {
        v["output"]["text"] = json!(text);
    }
    if let Some(c) = conclusion {
        v["conclusion"] = json!(c);
    }
    v
}

/// The body of the REST request that opens a pull request, a draft or
/// ready for review.
fn open_request(base: &str, head_ref: &str, title: &str, body: &str, draft: bool) -> Value {
    json!({ "title": title, "head": head_ref, "base": base, "body": body, "draft": draft })
}

/// The body of the REST request that replaces a pull request's body, and
/// its title only when given: a field left out is left as it is.
fn edit_request(title: Option<&str>, body: &str) -> Value {
    let mut v = json!({ "body": body });
    if let Some(title) = title {
        v["title"] = json!(title);
    }
    v
}

/// The GraphQL request that marks the pull request `node_id` a draft, or
/// ready for review.
fn draft_request(node_id: &str, draft: bool) -> Value {
    let mutation = if draft {
        "convertPullRequestToDraft"
    } else {
        "markPullRequestReadyForReview"
    };
    json!({
        "query": format!(
            "mutation($id: ID!) {{ {mutation}(input: {{pullRequestId: $id}}) \
             {{ pullRequest {{ isDraft }} }} }}"
        ),
        "variables": { "id": node_id },
    })
}

/// A GraphQL reply, an error when it carries any: GraphQL answers 200 to
/// a request it refuses.
fn graphql_reply(v: &Value) -> Result<()> {
    match v["errors"].as_array() {
        Some(errors) if !errors.is_empty() => {
            let why: Vec<&str> = errors
                .iter()
                .map(|e| e["message"].as_str().unwrap_or("an error with no message"))
                .collect();
            bail!("POST /graphql: {}", why.join("; "))
        }
        _ => Ok(()),
    }
}

/// The body of the GraphQL request for the page of `base`'s open pull
/// requests after the cursor `after`.
fn requests_request(repo: &Repo, base: &str, after: Option<&str>) -> Value {
    json!({
        "query": REQUESTS,
        "variables": { "owner": repo.owner, "name": repo.name, "base": base, "after": after },
    })
}

/// The body of the GraphQL request for what the pull request with the node
/// id `id` holds of its checks after the cursor `checks`, and of its reviews
/// after `reviews`, each where there is one.
fn further_request(id: &Value, checks: Option<&str>, reviews: Option<&str>) -> Value {
    json!({
        "query": FURTHER,
        "variables": {
            "id": id,
            "moreChecks": checks.is_some(), "checks": checks,
            "moreReviews": reviews.is_some(), "reviews": reviews,
        },
    })
}

/// The cursor after which GitHub holds more of the GraphQL `list`; `None`
/// where it ends, or there is none.
fn next_part(list: Option<&Value>) -> Result<Option<String>> {
    let Some(page) = list.map(|l| &l["pageInfo"]) else {
        return Ok(None);
    };
    match page["hasNextPage"].as_bool() {
        Some(true) => match page["endCursor"].as_str() {
            Some(cursor) => Ok(Some(cursor.to_string())),
            None => bail!("POST /graphql: a next page with no cursor"),
        },
        _ => Ok(None),
    }
}

/// Add to the pull request `n`'s list at `list` the part of it that `more`
/// holds, which GitHub gave after the cursor `after`.
fn join(n: &mut Value, more: &Value, list: &str, after: &str) -> Result<()> {
    let part = more.pointer(list);
    let (Some(items), Some(to)) = (
        part.and_then(|p| p["nodes"].as_array()),
        n.pointer_mut(list),
    ) else {
        bail!("POST /graphql: GitHub said that a list goes on, and gave no more of it");
    };
    if next_part(part)?.as_deref() == Some(after) {
        bail!("POST /graphql: GitHub gave a list's next page the cursor of the last");
    }
    if let Some(held) = to["nodes"].as_array_mut() {
        held.extend(items.iter().cloned());
    }
    to["pageInfo"] = part.map_or(Value::Null, |p| p["pageInfo"].clone());
    Ok(())
}

/// The newest of `runs`, check runs as REST gives them, for each name and
/// app: the one GitHub made last, which has the greatest id.
fn newest(runs: impl IntoIterator<Item = Value>) -> Vec<Value> {
    let mut out: Vec<Value> = Vec::new();
    for run in runs {
        match out
            .iter_mut()
            .find(|r| r["name"] == run["name"] && r["app"]["id"] == run["app"]["id"])
        {
            Some(r) if r["id"].as_u64() < run["id"].as_u64() => *r = run,
            Some(_) => {}
            None => out.push(run),
        }
    }
    out
}

/// What `runs`, every check run on a head as REST gives them, say of it by
/// the newest of each name and app: other systems' checks, and sluice's own
/// check runs, those of the app `app`.
fn read_runs(runs: impl IntoIterator<Item = Value>, app: u64) -> (Vec<Check>, Vec<Posted>) {
    let (ours, others): (Vec<Value>, Vec<Value>) = newest(runs)
        .into_iter()
        .partition(|r| r["app"]["id"].as_u64() == Some(app));
    let checks = others
        .iter()
        .map(|r| Check {
            name: text(&r["name"]),
            standing: run_standing(r),
        })
        .collect();
    let posted = ours
        .iter()
        .filter(|r| {
            let n = r["name"].as_str().unwrap_or_default();
            n == SLUICE_CHECK || n.starts_with(&format!("{SLUICE_CHECK} / "))
        })
        .filter_map(posted)
        .collect();
    (checks, posted)
}

/// A GraphQL enum's value as REST spells it: `IN_PROGRESS` as
/// `in_progress`.
fn lower(v: &Value) -> Value {
    match v.as_str() {
        Some(s) => json!(s.to_ascii_lowercase()),
        None => Value::Null,
    }
}

fn time(v: &Value) -> Option<DateTime<Utc>> {
    DateTime::parse_from_rfc3339(v.as_str()?)
        .ok()
        .map(|t| t.with_timezone(&Utc))
}

/// The login of `actor`, as REST gives it: GraphQL names a bot by its login
/// alone, REST with `[bot]`. Empty for one GitHub does not name.
fn actor_login(actor: &Value) -> String {
    match (actor["__typename"].as_str(), text(&actor["login"])) {
        (Some("Bot"), login) if !login.is_empty() => format!("{login}[bot]"),
        (_, login) => login,
    }
}

/// Who made an act: sluice's app, whose login is `bot`, or another by the
/// `login` REST gives it; nobody GitHub names where that is empty.
fn made_by(login: String, bot: &str) -> By {
    match login.as_str() {
        "" => By::Unnamed,
        l if l == bot => By::App,
        _ => By::Login(login),
    }
}

/// The timeline of the pull request `n` of the query's answer, sluice's
/// app's acts told apart by its login `bot`. An act with no time is none
/// GitHub gives, and makes the timeline one that leaves acts out.
fn queried_timeline(n: &Value, bot: &str) -> Timeline {
    let nodes = |v: &Value| v["nodes"].as_array().cloned().unwrap_or_default();
    let mut whole = n["acts"]["pageInfo"]["hasPreviousPage"] == false;
    let mut acts = Vec::new();
    for e in nodes(&n["acts"]) {
        let did = match e["__typename"].as_str() {
            Some("ReadyForReviewEvent") => Did::Ready,
            Some("ConvertToDraftEvent") => Did::Draft,
            Some("ClosedEvent") => Did::Closed,
            _ => continue,
        };
        match time(&e["createdAt"]) {
            Some(at) => acts.push(TimelineAct {
                did,
                at,
                by: made_by(actor_login(&e["actor"]), bot),
            }),
            None => whole = false,
        }
    }
    acts.sort_by_key(|a| a.at);
    let based = nodes(&n["based"]);
    Timeline {
        acts,
        whole,
        based: based.iter().filter_map(|e| time(&e["createdAt"])).max(),
    }
}

/// The timeline `events` are, every event of it as REST gives them,
/// sluice's app's told apart by its login `bot`. GitHub's documents spell
/// a draft mark `convert_to_draft` and its API's description
/// `converted_to_draft`.
fn listed_timeline(events: &[Value], bot: &str) -> Timeline {
    let mut out = Timeline::default();
    for e in events {
        let did = match e["event"].as_str() {
            Some("ready_for_review") => Did::Ready,
            Some("convert_to_draft" | "converted_to_draft") => Did::Draft,
            Some("closed") => Did::Closed,
            Some("base_ref_changed" | "automatic_base_change_succeeded") => {
                out.based = out.based.max(time(&e["created_at"]));
                continue;
            }
            _ => continue,
        };
        match time(&e["created_at"]) {
            Some(at) => out.acts.push(TimelineAct {
                did,
                at,
                by: made_by(text(&e["actor"]["login"]), bot),
            }),
            None => out.whole = false,
        }
    }
    out.acts.sort_by_key(|a| a.at);
    out
}

/// A page of who wrote and edited a pull request's description: whether
/// any of them but sluice's app, whose login is `bot`, is among them, one
/// GitHub no longer names too, and the cursor of the next page.
fn edits_page(v: &Value, bot: &str) -> Result<(bool, Option<String>)> {
    graphql_reply(v)?;
    let node = &v["data"]["node"];
    let edits = &node["userContentEdits"];
    if !edits.is_object() {
        bail!("POST /graphql: GitHub answered no history of a pull request's description");
    }
    let editors = edits["nodes"].as_array().into_iter().flatten();
    let another = editors
        .map(|e| &e["editor"])
        .chain([&node["author"]])
        .any(|who| actor_login(who) != bot);
    Ok((another, next_part(Some(edits))?))
}

/// One pull request of the query's answer, its lists taken as whole, the
/// check runs of the app `app` told apart as sluice's own, and its acts by
/// its login `bot`.
fn request(n: &Value, app: u64, bot: &str) -> Result<Request> {
    let number = n["number"]
        .as_u64()
        .ok_or_else(|| anyhow!("a pull request with no number"))?;
    let pull = Pull {
        number,
        node_id: text(&n["id"]),
        title: text(&n["title"]),
        body: text(&n["body"]),
        author: actor_login(&n["author"]),
        by_person: is_person(&n["author"]["__typename"], &n["author"]["login"]),
        draft: n["isDraft"].as_bool().unwrap_or(false),
        open: true,
        head: text(&n["headRefOid"]),
        head_ref: text(&n["headRefName"]),
        head_repo: text(&n["headRepository"]["nameWithOwner"]),
        base: text(&n["baseRefName"]),
        updated_at: time(&n["updatedAt"]),
        merged: false,
    };
    let nodes = |v: &Value| v["nodes"].as_array().cloned().unwrap_or_default();
    let reviews = nodes(&n["latestOpinionatedReviews"])
        .iter()
        .map(|r| Review {
            user: text(&r["author"]["login"]),
            state: text(&r["state"]),
            commit: text(&r["commit"]["oid"]),
            // The query asks for the reviews of nobody else.
            may_push: true,
            submitted_at: time(&r["submittedAt"]),
        })
        .collect();
    let contexts = nodes(&n["commits"])
        .first()
        .map(|c| nodes(&c["commit"]["statusCheckRollup"]["contexts"]))
        .unwrap_or_default();
    // Each check run as REST gives it.
    let mut runs: Vec<Value> = Vec::new();
    let mut statuses: Vec<Check> = Vec::new();
    for c in &contexts {
        match c["__typename"].as_str() {
            Some("CheckRun") => runs.push(json!({
                "id": c["databaseId"],
                "name": c["name"],
                "status": lower(&c["status"]),
                "conclusion": lower(&c["conclusion"]),
                "output": { "title": c["title"], "summary": c["summary"], "text": c["text"] },
                "app": { "id": c["checkSuite"]["app"]["databaseId"] },
            })),
            Some("StatusContext") => statuses.push(Check {
                name: text(&c["context"]),
                standing: status_standing(&c["state"].as_str().unwrap_or_default().to_lowercase()),
            }),
            _ => {}
        }
    }
    let (mut checks, posted) = read_runs(runs, app);
    checks.extend(statuses);
    Ok(Request {
        pull,
        lists: Lists::Whole(Whole {
            reviews,
            checks,
            posted,
        }),
        timeline: queried_timeline(n, bot),
    })
}

/// A page of the query's answer: its pull requests as GitHub gave them,
/// and the cursor of the next page when there is one. An answer with errors
/// is an error, though GraphQL answers it 200.
fn requests_page(v: &Value) -> Result<(Vec<Value>, Option<String>)> {
    graphql_reply(v)?;
    let prs = &v["data"]["repository"]["pullRequests"];
    if !prs.is_object() {
        bail!("POST /graphql: GitHub answered no repository's pull requests");
    }
    let got = prs["nodes"].as_array().cloned().unwrap_or_default();
    Ok((got, next_part(Some(prs))?))
}

fn posted(v: &Value) -> Option<Posted> {
    let status = match (v["status"].as_str(), v["conclusion"].as_str()) {
        (Some("completed"), Some("success")) => Status::Success,
        (Some("completed"), Some("neutral")) => Status::Neutral,
        (Some("completed"), _) => Status::Failure,
        (Some("in_progress"), _) => Status::InProgress,
        _ => Status::Queued,
    };
    let title = text(&v["output"]["title"]);
    let summary = text(&v["output"]["summary"]);
    Some(Posted {
        id: v["id"].as_u64()?,
        name: text(&v["name"]),
        posting: Posting {
            text: v["output"]["text"].as_str().map(String::from),
            status,
            // Posted with the title for an empty summary: read back as
            // empty, so it reads the same as what is posted.
            summary: if summary == title {
                String::new()
            } else {
                summary
            },
            title,
        },
    })
}

impl Forge for App {
    /// The app's bot user, which GitHub records as the author of every
    /// pull request the app opens with its installation's token.
    fn login(&self, repo: &Repo) -> Result<String> {
        self.bot(repo)
    }

    fn open_pulls(&self, repo: &Repo) -> Result<Vec<Pull>> {
        Ok(self.listed(repo)?.pulls)
    }

    fn listed(&self, repo: &Repo) -> Result<Listed> {
        let path = Self::repo_path(repo, "/pulls?state=open");
        let (items, changed) = self.pages(repo, &path, Value::as_array)?;
        Ok(Listed {
            pulls: items.iter().map(pull).collect::<Result<_>>()?,
            changed,
        })
    }

    fn requests(&self, repo: &Repo, base: &str) -> Result<Vec<Request>> {
        let mut out = Vec::new();
        let mut after: Option<String> = None;
        loop {
            let v = self.post_api(
                Call::Read,
                "/graphql",
                Bearer::Repo(repo),
                &requests_request(repo, base, after.as_deref()).to_string(),
            )?;
            let (got, next) = requests_page(&v)?;
            let app = self.github_id(repo)?;
            let bot = self.bot(repo)?;
            for n in got {
                out.push(self.to_its_end(repo, n, app, &bot)?);
            }
            match next {
                Some(cursor) => after = Some(cursor),
                None => return Ok(out),
            }
        }
    }

    fn pull(&self, repo: &Repo, number: u64) -> Result<Option<Pull>> {
        match self.get_found(
            &Self::repo_path(repo, &format!("/pulls/{number}")),
            Bearer::Repo(repo),
        )? {
            None => Ok(None),
            Some(v) => Ok(Some(pull(&v)?)),
        }
    }

    /// REST does not say who may push, so each who approved is asked for by
    /// name; anyone else's review counts toward nothing, and is not asked for.
    fn reviews(&self, repo: &Repo, number: u64) -> Result<Vec<Review>> {
        let path = Self::repo_path(repo, &format!("/pulls/{number}/reviews"));
        let mut reviews: Vec<Review> = self
            .all(repo, &path, Value::as_array)?
            .iter()
            .map(|r| Review {
                user: text(&r["user"]["login"]),
                state: text(&r["state"]),
                commit: text(&r["commit_id"]),
                may_push: false,
                submitted_at: time(&r["submitted_at"]),
            })
            .collect();
        let approved: BTreeSet<String> = reviews
            .iter()
            .filter(|r| r.state == "APPROVED")
            .map(|r| r.user.clone())
            .collect();
        for user in approved {
            let may_push = self.login_may_push(repo, &user)?;
            let theirs = reviews.iter_mut().filter(|r| r.user == user);
            theirs.for_each(|r| r.may_push = may_push);
        }
        Ok(reviews)
    }

    fn checks(&self, repo: &Repo, rev: &str) -> Result<Vec<Check>> {
        let runs = self.all(
            repo,
            &Self::repo_path(repo, &format!("/commits/{rev}/check-runs")),
            |v| v["check_runs"].as_array(),
        )?;
        let (mut out, _) = read_runs(runs, self.github_id(repo)?);
        let statuses = self.all(
            repo,
            &Self::repo_path(repo, &format!("/commits/{rev}/status")),
            |v| v["statuses"].as_array(),
        )?;
        out.extend(statuses.iter().map(|s| Check {
            name: text(&s["context"]),
            standing: status_standing(s["state"].as_str().unwrap_or_default()),
        }));
        Ok(out)
    }

    fn timeline(&self, repo: &Repo, number: u64) -> Result<Timeline> {
        let path = Self::repo_path(repo, &format!("/issues/{number}/timeline"));
        let events = self.all(repo, &path, Value::as_array)?;
        Ok(listed_timeline(&events, &self.bot(repo)?))
    }

    fn login_may_push(&self, repo: &Repo, login: &str) -> Result<bool> {
        self.user_may_push(repo, login)
            .with_context(|| format!("reading whether {login} may push to {repo}"))
    }

    /// GraphQL alone gives the history of a description, so it is asked for
    /// only here.
    fn described_by_another(&self, repo: &Repo, number: u64) -> Result<bool> {
        let pull = self
            .pull(repo, number)?
            .ok_or_else(|| anyhow!("{repo} has no pull request {number}"))?;
        let bot = self.bot(repo)?;
        if pull.author != bot {
            return Ok(true);
        }
        let mut after: Option<String> = None;
        loop {
            let asked = json!({
                "query": EDITS,
                "variables": { "id": pull.node_id, "after": after },
            });
            let body = asked.to_string();
            let v = self.post_api(Call::Read, "/graphql", Bearer::Repo(repo), &body)?;
            match edits_page(&v, &bot)? {
                (true, _) => return Ok(true),
                (false, None) => return Ok(false),
                (false, next) if next == after => {
                    bail!("POST /graphql: GitHub gave a history's next page the cursor of the last")
                }
                (false, next) => after = next,
            }
        }
    }

    /// The requests from `head_ref`, closed ones among them, which GitHub
    /// names for no commit, and the open ones GitHub names for `rev`.
    fn at_head(&self, repo: &Repo, head_ref: &str, rev: &str) -> Result<Vec<Pull>> {
        let from = format!(
            "/pulls?state=all&head={}:{}",
            repo.owner,
            in_query(head_ref)
        );
        let mut out: Vec<Pull> = Vec::new();
        for path in [from, format!("/commits/{rev}/pulls")] {
            for v in self.all(repo, &Self::repo_path(repo, &path), Value::as_array)? {
                let p = pull(&v)?;
                if p.head == rev && out.iter().all(|o| o.number != p.number) {
                    out.push(p);
                }
            }
        }
        Ok(out)
    }

    /// From the branch's activity, its newest hundred pushes: GitHub pages
    /// it by a cursor, and a head pushed before those is not said.
    fn arrived(&self, repo: &Repo, branch: &str, rev: &str) -> Result<Option<DateTime<Utc>>> {
        let on = in_query(branch);
        let path = format!("/activity?ref=refs/heads/{on}&per_page={PAGE}");
        let v = self.get(&Self::repo_path(repo, &path), Bearer::Repo(repo))?;
        Ok(v.as_array()
            .into_iter()
            .flatten()
            .filter(|a| a["after"] == rev)
            .filter_map(|a| time(&a["timestamp"]))
            .min())
    }

    fn posted_all(&self, repo: &Repo, rev: &str) -> Result<Vec<Posted>> {
        let app = self.github_id(repo)?;
        let path = Self::repo_path(repo, &format!("/commits/{rev}/check-runs?app_id={app}"));
        let runs = self.all(repo, &path, |v| v["check_runs"].as_array())?;
        Ok(read_runs(runs, app).1)
    }

    fn post_named(
        &self,
        repo: &Repo,
        rev: &str,
        name: &str,
        existing: Option<u64>,
        posting: &Posting,
    ) -> Result<u64> {
        let mut body = posting_json(name, posting);
        match existing {
            Some(id) => {
                self.patch_api(
                    &Self::repo_path(repo, &format!("/check-runs/{id}")),
                    Bearer::Repo(repo),
                    &body.to_string(),
                )?;
                Ok(id)
            }
            None => {
                body["head_sha"] = json!(rev);
                self.make(
                    repo,
                    &Self::repo_path(repo, "/check-runs"),
                    &body.to_string(),
                    |v| made_id(v, "check run"),
                    || {
                        let runs = self.posted_all(repo, rev)?;
                        Ok(runs.iter().find(|p| p.name == name).map(|p| p.id))
                    },
                )
            }
        }
    }

    fn comment_list(&self, repo: &Repo, number: u64) -> Result<Vec<Comment>> {
        let path = Self::repo_path(repo, &format!("/issues/{number}/comments"));
        Ok(self
            .all(repo, &path, Value::as_array)?
            .iter()
            .map(|c| Comment {
                id: c["id"].as_u64().unwrap_or_default(),
                body: text(&c["body"]),
                url: text(&c["html_url"]),
            })
            .collect())
    }

    fn edit_comment(&self, repo: &Repo, id: u64, body: &str) -> Result<()> {
        self.patch_api(
            &Self::repo_path(repo, &format!("/issues/comments/{id}")),
            Bearer::Repo(repo),
            &crate::json::line(&json!({ "body": body })),
        )?;
        Ok(())
    }

    fn comment(&self, repo: &Repo, number: u64, body: &str) -> Result<u64> {
        self.make(
            repo,
            &Self::repo_path(repo, &format!("/issues/{number}/comments")),
            &crate::json::line(&json!({ "body": body })),
            |v| made_id(v, "comment"),
            || {
                let comments = self.comment_list(repo, number)?;
                Ok(comments.iter().find(|c| c.body == body).map(|c| c.id))
            },
        )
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
        self.make(
            repo,
            &Self::repo_path(repo, "/pulls"),
            &open_request(base, head_ref, title, body, draft).to_string(),
            pull,
            || {
                let pulls = self.pulls(repo, base)?;
                Ok(pulls
                    .into_iter()
                    .find(|p| p.head_ref == head_ref && p.from_repo(repo)))
            },
        )
    }

    fn edit(&self, repo: &Repo, number: u64, title: Option<&str>, body: &str) -> Result<()> {
        self.patch_api(
            &Self::repo_path(repo, &format!("/pulls/{number}")),
            Bearer::Repo(repo),
            &edit_request(title, body).to_string(),
        )?;
        Ok(())
    }

    fn set_draft(&self, repo: &Repo, number: u64, draft: bool) -> Result<()> {
        let pull = self
            .pull(repo, number)?
            .ok_or_else(|| anyhow!("{repo} has no pull request {number}"))?;
        if pull.node_id.is_empty() {
            bail!("GitHub gave {repo}'s pull request {number} no node id");
        }
        // Marking a draft or ready sets a state.
        let v = self.post_api(
            Call::Set,
            "/graphql",
            Bearer::Repo(repo),
            &draft_request(&pull.node_id, draft).to_string(),
        )?;
        graphql_reply(&v)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::sync::Arc;

    use crate::profiles::github::fake::api::testing::{skipping, OnGitHub};
    use crate::profiles::github::fake::api::{self as fake, Trouble};
    use crate::retry::Policy;

    fn o_r() -> Repo {
        fake::repo()
    }

    /// A pull request is read with when GitHub last changed it, and
    /// whether it was merged.
    #[test]
    fn a_pull_request_reads_its_last_change_and_its_merge() {
        let v = json!({
            "number": 7, "node_id": "PR_kw7", "title": "T", "body": "B",
            "user": { "login": "ann", "type": "User" }, "draft": false, "state": "closed",
            "head": { "sha": "abc", "ref": "unit/a", "repo": { "full_name": "o/r" } },
            "base": { "ref": "main" },
            "updated_at": "2026-10-28T12:34:56Z", "merged_at": "2026-10-28T12:34:50Z",
        });
        let p = pull(&v).unwrap();
        assert_eq!(
            p.updated_at,
            Some(
                DateTime::parse_from_rfc3339("2026-10-28T12:34:56Z")
                    .unwrap()
                    .into()
            )
        );
        assert!(p.merged && !p.open);
        let open = pull(&json!({ "number": 8, "state": "open", "merged_at": null })).unwrap();
        assert_eq!((open.updated_at, open.merged), (None, false));
    }

    /// A person opened a pull request only where GitHub says its author is
    /// a user, in the list and in the query alike: not a bot, whatever its
    /// login, nor an author GitHub no longer names
    /// (`a-ready-pull-request-is-its-persons-standing-offer`).
    #[test]
    fn a_person_opened_only_what_a_user_did() {
        for (author, person) in [
            (Some(("User", "ann")), true),
            (Some(("Bot", "renewer[bot]")), false),
            (Some(("Bot", "Renewer")), false),
            (Some(("Mannequin", "ann")), false),
            (Some(("User", "ghost")), false),
            (None, false),
        ] {
            let listed = author.map(|(kind, login)| json!({ "login": login, "type": kind }));
            let p = pull(&json!({ "number": 7, "user": listed })).unwrap();
            assert_eq!(p.by_person, person, "listed: {author:?}");
            let queried = author.map(|(kind, login)| {
                let login = login.trim_end_matches("[bot]");
                json!({ "login": login, "__typename": kind })
            });
            let q = request(
                &json!({ "number": 7, "author": queried }),
                4242,
                "sluice[bot]",
            )
            .unwrap();
            assert_eq!(q.pull.by_person, person, "queried: {author:?}");
        }
    }

    /// GitHub refuses to say whether a reviewer may push: the reviews that
    /// they approved among are not read, naming them, and another pull
    /// request's are. Where GitHub knows nothing of them, their approval
    /// counts for nothing, and another's on the same request counts.
    #[test]
    fn who_may_push_is_refused_or_not_known() {
        crate::in_kit(|kit, _| {
            use crate::profiles::github::fake::api::Trouble;
            use crate::profiles::github::forge::approvals;
            let g = OnGitHub::new(&kit);
            let (app, f, r, a) = (g.app(skipping()), &g.gh.forge, o_r(), g.n);
            let b = f
                .open_by("cat", "main", "unit/b", "bbb", false, None)
                .unwrap();
            f.review(a, "bob", "APPROVED", "aaa").unwrap();
            f.review(a, "dan", "APPROVED", "aaa").unwrap();
            f.review(b, "dan", "APPROVED", "bbb").unwrap();
            let bob = "/repos/o/r/collaborators/bob/permission";

            g.gh.trouble("GET", bob, 1, Trouble::Status(403));
            let said = format!("{:#}", app.reviews(&r, a).unwrap_err());
            assert!(said.contains("whether bob may push to o/r"), "{said}");
            assert_eq!(approvals(&app.reviews(&r, b).unwrap(), "bbb"), 1);

            g.gh.trouble("GET", bob, 1, Trouble::Status(404));
            assert_eq!(approvals(&app.reviews(&r, a).unwrap(), "aaa"), 1);
            assert_eq!(approvals(&app.reviews(&r, a).unwrap(), "aaa"), 2);
        })
    }

    /// What sluice posts reads back the same, so a round that would post
    /// it again posts nothing.
    #[test]
    fn a_posting_reads_back_as_posted() {
        for (status, summary) in [
            (Status::Queued, "needs 1 review"),
            (Status::InProgress, ""),
            (Status::Failure, "failed: #gate"),
            (Status::Success, ""),
        ] {
            let p = Posting {
                status,
                title: "t".into(),
                summary: summary.into(),
                text: (status == Status::Failure).then_some("| a | b |".into()),
            };
            let mut v = posting_json(SLUICE_CHECK, &p);
            v["id"] = json!(3);
            assert_eq!(posted(&v).unwrap().posting, p);
        }
    }

    /// A draft and a ready mark are one GraphQL mutation each, keyed by
    /// the pull request's node id; an `errors` array is an error, though
    /// GraphQL answers it with 200.
    #[test]
    fn marking_a_draft_or_ready() {
        let draft = draft_request("PR_kw1", true);
        let q = draft["query"].as_str().unwrap();
        assert!(
            q.contains("convertPullRequestToDraft(input: {pullRequestId: $id})"),
            "{q}"
        );
        assert!(q.starts_with("mutation($id: ID!)"), "{q}");
        assert_eq!(draft["variables"]["id"], "PR_kw1");
        let ready = draft_request("PR_kw1", false);
        let q = ready["query"].as_str().unwrap();
        assert!(
            q.contains("markPullRequestReadyForReview(input: {pullRequestId: $id})"),
            "{q}"
        );
        assert!(!q.contains("convertPullRequestToDraft"), "{q}");

        let ok = json!({ "data": { "markPullRequestReadyForReview": { "pullRequest": { "isDraft": false } } } });
        assert!(graphql_reply(&ok).is_ok());
        let refused = json!({ "data": null, "errors": [
            { "message": "Resource not accessible by integration" },
            { "type": "FORBIDDEN" },
        ] });
        let e = graphql_reply(&refused).unwrap_err().to_string();
        assert!(
            e.contains("Resource not accessible by integration")
                && e.contains("an error with no message"),
            "{e}"
        );
        assert!(graphql_reply(&json!({ "errors": [] })).is_ok());
    }

    /// A pull request is opened a draft only when asked.
    #[test]
    fn opening_a_draft_or_ready() {
        let draft = open_request("main", "unit/a", "A", "body", true);
        assert_eq!(draft["draft"], true);
        assert_eq!(
            (
                &draft["base"],
                &draft["head"],
                &draft["title"],
                &draft["body"]
            ),
            (
                &json!("main"),
                &json!("unit/a"),
                &json!("A"),
                &json!("body")
            )
        );
        assert_eq!(
            open_request("main", "unit/a", "A", "", false)["draft"],
            false
        );
    }

    /// An edit carries the title only when given, so one that gives none
    /// leaves the title GitHub holds.
    #[test]
    fn editing_the_body_and_the_title() {
        assert_eq!(edit_request(None, "body"), json!({ "body": "body" }));
        assert_eq!(
            edit_request(Some("Batch review cards"), "body"),
            json!({ "body": "body", "title": "Batch review cards" })
        );
    }

    /// A recorded answer of GitHub's to the query, two pull requests, the
    /// first of a bot's, with a next page.
    fn recorded() -> Value {
        serde_json::from_str(
            r#"{ "data": { "repository": { "pullRequests": {
            "pageInfo": { "hasNextPage": true, "endCursor": "Y3Vyc29yOjI=" },
            "nodes": [
                {
                    "number": 7, "id": "PR_kw7", "title": "T", "body": "B", "isDraft": false,
                    "updatedAt": "2026-10-29T10:00:00Z", "headRefOid": "aaa",
                    "headRefName": "unit/a", "author": { "__typename": "Bot", "login": "sluice" },
                    "headRepository": { "nameWithOwner": "o/r" }, "baseRefName": "main",
                    "latestOpinionatedReviews": { "nodes": [
                        { "author": { "login": "ann" }, "state": "APPROVED", "commit": { "oid": "old" } },
                        { "author": { "login": "bob" }, "state": "APPROVED", "commit": { "oid": "aaa" },
                          "submittedAt": "2026-10-29T09:50:00Z" }
                    ] },
                    "acts": { "pageInfo": { "hasPreviousPage": true }, "nodes": [
                        { "__typename": "ReadyForReviewEvent", "createdAt": "2026-10-29T09:00:00Z",
                          "actor": { "__typename": "Bot", "login": "sluice" } },
                        { "__typename": "ConvertToDraftEvent", "createdAt": "2026-10-29T09:10:00Z",
                          "actor": { "__typename": "User", "login": "ann" } },
                        { "__typename": "ReadyForReviewEvent", "createdAt": "2026-10-29T09:20:00Z",
                          "actor": null },
                        { "__typename": "ClosedEvent", "createdAt": "2026-10-29T09:30:00Z",
                          "actor": { "__typename": "User", "login": "sluice" } }
                    ] },
                    "based": { "nodes": [
                        { "__typename": "BaseRefChangedEvent", "createdAt": "2026-10-29T09:40:00Z" }
                    ] },
                    "commits": { "nodes": [ { "commit": { "statusCheckRollup": { "contexts": { "nodes": [
                        { "__typename": "CheckRun", "databaseId": 11, "name": "qa/approved",
                          "status": "COMPLETED", "conclusion": "FAILURE", "title": null,
                          "summary": null, "text": null, "checkSuite": { "app": { "databaseId": 1 } } },
                        { "__typename": "CheckRun", "databaseId": 12, "name": "qa/approved",
                          "status": "COMPLETED", "conclusion": "SUCCESS", "title": null,
                          "summary": null, "text": null, "checkSuite": { "app": { "databaseId": 1 } } },
                        { "__typename": "CheckRun", "databaseId": 13, "name": "ci",
                          "status": "IN_PROGRESS", "conclusion": null, "title": null,
                          "summary": null, "text": null, "checkSuite": { "app": { "databaseId": 2 } } },
                        { "__typename": "CheckRun", "databaseId": 21, "name": "sluice",
                          "status": "QUEUED", "conclusion": null, "title": "waiting",
                          "summary": "waiting", "text": null,
                          "checkSuite": { "app": { "databaseId": 4242 } } },
                        { "__typename": "CheckRun", "databaseId": 22, "name": "sluice / a:test",
                          "status": "COMPLETED", "conclusion": "FAILURE", "title": "failed",
                          "summary": "failed: a:test", "text": "| a | b |",
                          "checkSuite": { "app": { "databaseId": 4242 } } },
                        { "__typename": "StatusContext", "context": "legacy", "state": "EXPECTED" }
                    ] } } } } ] }
                },
                {
                    "number": 8, "id": "PR_kw8", "title": "U", "body": "", "isDraft": true,
                    "updatedAt": "2026-10-29T10:05:00Z", "headRefOid": "bbb",
                    "headRefName": "unit/b", "author": { "__typename": "User", "login": "cat" },
                    "headRepository": null, "baseRefName": "main",
                    "latestOpinionatedReviews": { "nodes": [] },
                    "acts": { "pageInfo": { "hasPreviousPage": false }, "nodes": [] },
                    "based": { "nodes": [] },
                    "commits": { "nodes": [ { "commit": { "statusCheckRollup": null } } ] }
                }
            ]
        } } } }"#,
        )
        .unwrap()
    }

    /// The query's answer read as the reads per request read: a
    /// bot's login as REST gives it, the latest check run of each name
    /// other systems posted, sluice's own told apart by the app's id, a
    /// status's standing, the ready marks, and the reviews counted by
    /// `approvals` as REST's would be.
    #[test]
    fn a_recorded_answer_reads_as_requests() {
        let (nodes, next) = requests_page(&recorded()).unwrap();
        assert_eq!(next.as_deref(), Some("Y3Vyc29yOjI="));
        let rs: Vec<Request> = nodes
            .iter()
            .map(|n| request(n, 4242, "sluice[bot]").unwrap())
            .collect();
        let whole = |r: &Request| match &r.lists {
            Lists::Whole(w) => w.clone(),
            other => panic!("{other:?}"),
        };
        assert_eq!(rs.len(), 2);
        let a = &rs[0];
        let read = whole(a);
        assert_eq!(
            (
                a.pull.number,
                a.pull.node_id.as_str(),
                a.pull.author.as_str()
            ),
            (7, "PR_kw7", "sluice[bot]")
        );
        assert!(a.pull.open && !a.pull.draft && !a.pull.merged);
        assert_eq!(
            (
                a.pull.head.as_str(),
                a.pull.head_ref.as_str(),
                a.pull.head_repo.as_str()
            ),
            ("aaa", "unit/a", "o/r")
        );
        assert_eq!(a.pull.updated_at, time(&json!("2026-10-29T10:00:00Z")));
        // REST lists every review; the query each reviewer's latest that
        // decides anything, which counts the same.
        let rest = [
            Review {
                user: "ann".into(),
                state: "APPROVED".into(),
                commit: "old".into(),
                may_push: true,
                submitted_at: None,
            },
            Review {
                user: "bob".into(),
                state: "COMMENTED".into(),
                commit: "aaa".into(),
                may_push: true,
                submitted_at: None,
            },
            Review {
                user: "bob".into(),
                state: "APPROVED".into(),
                commit: "aaa".into(),
                may_push: true,
                submitted_at: None,
            },
        ];
        assert_eq!(super::super::forge::approvals(&read.reviews, "aaa"), 1);
        assert_eq!(
            super::super::forge::approvals(&read.reviews, "aaa"),
            super::super::forge::approvals(&rest, "aaa")
        );
        assert_eq!(
            read.checks,
            [
                Check {
                    name: "qa/approved".into(),
                    standing: Standing::Passed
                },
                Check {
                    name: "ci".into(),
                    standing: Standing::Pending
                },
                Check {
                    name: "legacy".into(),
                    standing: Standing::Pending
                },
            ]
        );
        assert_eq!(read.posted.len(), 2);
        assert_eq!(
            (read.posted[0].id, read.posted[0].name.as_str()),
            (21, SLUICE_CHECK)
        );
        assert_eq!(
            read.posted[0].posting,
            Posting {
                status: Status::Queued,
                title: "waiting".into(),
                summary: String::new(),
                text: None,
            }
        );
        assert_eq!(read.posted[1].posting.status, Status::Failure);
        assert_eq!(read.posted[1].posting.text.as_deref(), Some("| a | b |"));
        assert_eq!(
            a.timeline.readied(),
            ["09:00:00", "09:20:00"].map(|t| time(&json!(format!("2026-10-29T{t}Z"))).unwrap())
        );
        let b = &rs[1];
        assert_eq!(
            (b.pull.author.as_str(), b.pull.head_repo.as_str()),
            ("cat", "")
        );
        assert!(b.pull.draft);
        assert_eq!(whole(b), Whole::default());

        let mut last = recorded();
        last["data"]["repository"]["pullRequests"]["pageInfo"] =
            json!({ "hasNextPage": false, "endCursor": null });
        assert_eq!(requests_page(&last).unwrap().1, None);
        // Asked again for the next page by its cursor.
        let asked = requests_request(
            &Repo::from_url("https://github.com/o/r").unwrap(),
            "main",
            Some("Y3Vyc29yOjI="),
        );
        assert_eq!(
            asked["variables"],
            json!({ "owner": "o", "name": "r", "base": "main", "after": "Y3Vyc29yOjI=" })
        );
        assert!(asked["query"]
            .as_str()
            .unwrap()
            .contains("latestOpinionatedReviews"));
    }

    /// The query reads when each act of a word was made and who made it: a
    /// review's time; each ready mark, draft mark and close, sluice's app's
    /// told apart by its login and its being a bot, and one by nobody
    /// GitHub names; whether earlier acts were left out; and when the base
    /// last changed. The reads of the request alone read the same, through
    /// REST's names for each.
    #[test]
    fn the_query_reads_each_acts_time_and_who_made_it() {
        let at = |t: &str| time(&json!(format!("2026-10-29T{t}:00Z"))).unwrap();
        let act = |did, t, by| TimelineAct { did, at: at(t), by };
        let (nodes, _) = requests_page(&recorded()).unwrap();
        let q = request(&nodes[0], 4242, "sluice[bot]").unwrap();
        let acts = [
            act(Did::Ready, "09:00", By::App),
            act(Did::Draft, "09:10", By::Login("ann".into())),
            act(Did::Ready, "09:20", By::Unnamed),
            act(Did::Closed, "09:30", By::Login("sluice".into())),
        ];
        assert_eq!(q.timeline.acts, acts);
        assert!(!q.timeline.whole, "earlier acts were left out");
        assert_eq!(q.timeline.based, Some(at("09:40")));
        let Lists::Whole(whole) = &q.lists else {
            panic!("{:?}", q.lists);
        };
        assert_eq!(whole.reviews[0].submitted_at, None);
        assert_eq!(whole.reviews[1].submitted_at, Some(at("09:50")));
        let quiet = request(&nodes[1], 4242, "sluice[bot]").unwrap();
        assert_eq!(quiet.timeline, Timeline::default());

        let event = |name: &str, t: &str, by: Value| json!({ "event": name, "created_at": format!("2026-10-29T{t}:00Z"), "actor": by });
        let by = |login: &str| json!({ "login": login });
        for draft in ["convert_to_draft", "converted_to_draft"] {
            let listed = listed_timeline(
                &[
                    event("ready_for_review", "09:00", by("sluice[bot]")),
                    event("labeled", "09:05", by("ann")),
                    event(draft, "09:10", by("ann")),
                    event("ready_for_review", "09:20", Value::Null),
                    event("closed", "09:30", by("sluice")),
                    event("base_ref_changed", "09:40", by("ann")),
                ],
                "sluice[bot]",
            );
            assert_eq!(listed.acts, acts, "{draft}");
            assert_eq!((listed.whole, listed.based), (true, Some(at("09:40"))));
        }

        crate::in_kit(move |kit, _| {
            let g = OnGitHub::new(&kit);
            let (app, f, r) = (g.app(skipping()), &g.gh.forge, o_r());
            f.stamp_at(at("10:00"));
            let n = app
                .open(&r, "main", "unit/w", "W", "text", true)
                .unwrap()
                .number;
            app.set_draft(&r, n, false).unwrap();
            f.stamp_at(at("10:01"));
            f.set_draft_by("ann", n, true).unwrap();
            f.stamp_at(at("10:02"));
            f.review(n, "bob", "APPROVED", "").unwrap();
            f.set_base(n, "main").unwrap();
            let read = app.requests(&r, "main").unwrap();
            let q = read.iter().find(|q| q.pull.number == n).unwrap();
            assert_eq!(q.timeline, app.timeline(&r, n).unwrap());
            assert_eq!(q.timeline, f.timeline(&r, n).unwrap());
            assert_eq!(q.timeline.acts[0].by, By::App);
            let reviews = app.reviews(&r, n).unwrap();
            assert_eq!(reviews[0].submitted_at, Some(at("10:02")));
            f.may_only_read("eve").unwrap();
            assert!(
                app.login_may_push(&r, "bob").unwrap() && !app.login_may_push(&r, "eve").unwrap()
            );

            // Who wrote the description is asked only when called.
            let asked = || {
                let calls = g.gh.requests();
                let edits = |q: &&fake::Request| q.body.contains("userContentEdits");
                calls.iter().filter(edits).count()
            };
            assert_eq!(asked(), 0);
            assert!(!app.described_by_another(&r, n).unwrap());
            assert_eq!(asked(), 1);
            f.describe(n, "a person's text").unwrap();
            assert!(app.described_by_another(&r, n).unwrap());
            assert!(app.described_by_another(&r, g.n).unwrap(), "ann opened it");
            assert_eq!(asked(), 2, "its author said so");
        })
    }

    /// A query GitHub refuses, other than for its allowance, is an error
    /// in GitHub's words; one that names no repository is one too.
    #[test]
    fn a_refused_query_is_an_error() {
        let refused = json!({ "data": null, "errors": [
            { "type": "FORBIDDEN", "message": "Resource not accessible by integration" },
        ] });
        let e = requests_page(&refused).unwrap_err().to_string();
        assert!(e.contains("Resource not accessible by integration"), "{e}");
        let e = requests_page(&json!({ "data": { "repository": null } }))
            .unwrap_err()
            .to_string();
        assert!(e.contains("no repository's pull requests"), "{e}");
    }

    /// GitHub's `RATE_LIMITED` answer to the query is a `Limited` failure,
    /// until the reset GitHub named, and no second query is made
    /// (`a-spent-forge-allowance-pauses-every-process-on-the-host`).
    #[test]
    fn a_rate_limited_answer_is_limited() {
        crate::in_kit(|kit, _| {
            let reset = Utc::now() + chrono::TimeDelta::minutes(20);
            let g = OnGitHub::new(&kit);
            g.gh.trouble(
                "POST",
                "/graphql",
                1,
                Trouble::Limited {
                    status: 200,
                    headers: vec![
                        ("x-ratelimit-remaining".into(), "0".into()),
                        ("x-ratelimit-reset".into(), reset.timestamp().to_string()),
                        ("x-ratelimit-resource".into(), "graphql".into()),
                    ],
                    body: json!({ "data": null, "errors": [{
                        "type": "RATE_LIMITED",
                        "message": "API rate limit exceeded for installation ID 7.",
                    }] }),
                },
            );
            let app = g.app(Arc::new(Policy::round()));
            let e = app.requests(&o_r(), "main").unwrap_err();
            let l = crate::retry::limited(&e).unwrap_or_else(|| panic!("not limited: {e:#}"));
            assert_eq!(l.until.timestamp(), reset.timestamp());
            assert!(l.words.contains("API rate limit exceeded"), "{}", l.words);
            assert_eq!(g.gh.queries(), 1);
        })
    }

    /// The run of the greatest id decides a name, in whatever order GitHub
    /// gives them, each app's apart.
    #[test]
    fn the_newest_run_of_a_name_and_app_is_taken_in_any_order() {
        let run =
            |id: u64, name: &str, app: u64| json!({ "id": id, "name": name, "app": { "id": app } });
        let runs = [
            run(3, "sign", 1),
            run(9, "sign", 1),
            run(4, "sign", 2),
            run(5, "sign", 1),
        ];
        let ids = |runs: Vec<Value>| {
            let mut ids: Vec<u64> = newest(runs)
                .iter()
                .filter_map(|r| r["id"].as_u64())
                .collect();
            ids.sort();
            ids
        };
        assert_eq!(ids(runs.to_vec()), [4, 9]);
        assert_eq!(ids(runs.iter().rev().cloned().collect()), [4, 9]);
    }

    #[test]
    fn standings() {
        assert_eq!(
            run_standing(&json!({"status": "in_progress"})),
            Standing::Pending
        );
        assert_eq!(
            run_standing(&json!({"status": "completed", "conclusion": "success"})),
            Standing::Passed
        );
        for ended in ["skipped", "neutral"] {
            assert_eq!(
                run_standing(&json!({"status": "completed", "conclusion": ended})),
                Standing::Skipped,
                "{ended}"
            );
        }
        assert_eq!(
            run_standing(&json!({"status": "completed", "conclusion": "cancelled"})),
            Standing::Failed
        );
        assert_eq!(status_standing("error"), Standing::Failed);
    }

    fn waiting() -> Posting {
        Posting {
            status: Status::Queued,
            title: "waiting".into(),
            summary: "needs qa/approved".into(),
            text: None,
        }
    }

    /// The app's pull request calls against the fake GitHub: what a person
    /// does there reads back through the app as GitHub would show it, and
    /// what the app posts lands there. sluice's own check run is added and
    /// then updated in place, and never counted among other systems'
    /// checks; a comment is edited in place; a pull request is opened ready
    /// or a draft, and its body and title edited.
    #[test]
    fn the_apps_pull_request_calls_read_and_write_github() {
        crate::in_kit(|kit, _| {
            use crate::profiles::github::forge::approvals;
            let g = OnGitHub::new(&kit);
            let app = g.app(skipping());
            let (f, r, a) = (&g.gh.forge, o_r(), g.n);
            let d = f
                .open_by("dan", "main", "unit/d", "ddd", true, Some("dan/r"))
                .unwrap();
            f.open_by("cat", "bolt/x", "unit/c", "ccc", false, None)
                .unwrap();
            let pulls = app.pulls(&r, "main").unwrap();
            assert_eq!(pulls.iter().map(|p| p.number).collect::<Vec<_>>(), [a, d]);
            assert_eq!(pulls[0].author, "ann");
            assert_eq!(pulls[0].head, "aaa");
            assert!(pulls[0].from_repo(&r) && !pulls[1].from_repo(&r) && pulls[1].draft);
            assert_eq!(app.pull(&r, 99).unwrap(), None);

            f.review(a, "bob", "APPROVED", "old").unwrap();
            f.review(a, "cat", "APPROVED", "aaa").unwrap();
            assert_eq!(approvals(&app.reviews(&r, a).unwrap(), "aaa"), 1);
            f.check("aaa", "qa/approved", Standing::Passed).unwrap();
            f.check("aaa", "ci", Standing::Pending).unwrap();
            let checks = app.checks(&r, "aaa").unwrap();
            assert!(checks
                .iter()
                .any(|c| c.name == "qa/approved" && c.standing == Standing::Passed));
            assert!(checks
                .iter()
                .any(|c| c.name == "ci" && c.standing == Standing::Pending));
            f.set_draft(d, false).unwrap();
            assert_eq!(app.readied(&r, d).unwrap().len(), 1);

            assert_eq!(app.posted(&r, "aaa").unwrap(), None);
            app.post(&r, "aaa", None, &waiting()).unwrap();
            let first = app.posted(&r, "aaa").unwrap().unwrap();
            assert_eq!(first.posting, waiting());
            let landed = Posting {
                status: Status::Success,
                title: "landed".into(),
                summary: String::new(),
                text: Some("## sluice: landed\n| | Check |".into()),
            };
            app.post(&r, "aaa", Some(first.id), &landed).unwrap();
            assert_eq!(app.posted(&r, "aaa").unwrap().unwrap().posting, landed);
            assert_eq!(f.held().unwrap().posts.len(), 2);
            assert!(app
                .checks(&r, "aaa")
                .unwrap()
                .iter()
                .all(|c| c.name != "sluice"));

            app.comment(&r, a, "blamed").unwrap();
            assert_eq!(app.comments(&r, a).unwrap(), ["blamed"]);
            // A check per check is sluice's and no other system's, and a
            // comment is edited in place.
            app.post_named(&r, "aaa", "sluice / a:test (linux-x64)", None, &waiting())
                .unwrap();
            let names: Vec<String> = app
                .posted_all(&r, "aaa")
                .unwrap()
                .into_iter()
                .map(|p| p.name)
                .collect();
            assert!(
                names.contains(&"sluice / a:test (linux-x64)".to_string()),
                "{names:?}"
            );
            assert!(app
                .checks(&r, "aaa")
                .unwrap()
                .iter()
                .all(|c| !c.name.starts_with("sluice")));
            let c = app.comment_list(&r, a).unwrap().remove(0);
            assert!(
                c.url.contains(&format!("issuecomment-{}", c.id)),
                "{}",
                c.url
            );
            app.edit_comment(&r, c.id, "edited").unwrap();
            assert_eq!(app.comments(&r, a).unwrap(), ["edited"]);
            let opened = app.open(&r, "main", "unit/e", "E", "body", false).unwrap();
            assert!(opened.open && !opened.draft && opened.title == "E");
            let drafted = app.open(&r, "main", "unit/f", "F", "", true).unwrap();
            assert!(drafted.open && drafted.draft);
            app.edit(&r, opened.number, None, "new body").unwrap();
            let edited = app.pull(&r, opened.number).unwrap().unwrap();
            assert_eq!(
                (edited.title.as_str(), edited.body.as_str()),
                ("E", "new body")
            );
            app.edit(&r, opened.number, Some("E, retitled"), "new body")
                .unwrap();
            assert_eq!(
                app.pull(&r, opened.number).unwrap().unwrap().title,
                "E, retitled"
            );
        })
    }

    /// Whose head a commit is and when it arrived, read through the app: a
    /// closed request from the branch and an open one from another among
    /// them, each once; a head GitHub names no push of has no time.
    #[test]
    fn a_commits_requests_and_its_arrival_are_read() {
        crate::in_kit(|kit, _| {
            let g = OnGitHub::new(&kit);
            let (app, f, r) = (g.app(skipping()), &g.gh.forge, o_r());
            let at = |s: &str| s.parse::<DateTime<Utc>>().unwrap();
            f.stamp_at(at("2026-12-28T09:00:00Z"));
            let open = |from: &str, head: &str, draft: bool| {
                f.open_by("ann", "main", from, head, draft, None).unwrap()
            };
            let closed = open("unit/s", "sss", true);
            f.close(closed).unwrap();
            f.stamp_at(at("2026-12-28T10:00:00Z"));
            let again = open("unit/s", "sss", false);
            let other = open("unit/t", "sss", false);
            open("unit/u", "uuu", false);
            let mut found: Vec<(u64, bool)> = app
                .at_head(&r, "unit/s", "sss")
                .unwrap()
                .iter()
                .map(|p| (p.number, p.draft))
                .collect();
            found.sort();
            assert_eq!(found, [(closed, true), (again, false), (other, false)]);
            assert_eq!(
                app.arrived(&r, "unit/s", "sss").unwrap(),
                Some(at("2026-12-28T09:00:00Z"))
            );
            assert_eq!(app.arrived(&r, "unit/s", "uuu").unwrap(), None);
            assert_eq!(in_query("fix/a#1 é"), "fix/a%231%20%C3%A9");
        })
    }

    /// A write that sets a state, such as a draft mark answered 502 or a
    /// check run's update cut after it was sent, is made again
    /// (`a-forge-write-that-makes-something-is-read-back-before-it-is-made-again`).
    #[test]
    fn a_write_that_sets_a_state_is_made_again() {
        crate::in_kit(|kit, _| {
            let g = OnGitHub::new(&kit);
            let (app, r, n) = (g.app(skipping()), o_r(), g.n);
            g.gh.trouble("POST", "/graphql", 1, Trouble::Status(502));
            app.set_draft(&r, n, true).unwrap();
            assert_eq!(g.gh.calls("POST", "/graphql"), 2);
            assert!(app.pull(&r, n).unwrap().unwrap().draft);

            app.post(&r, "aaa", None, &waiting()).unwrap();
            let id = app.posted(&r, "aaa").unwrap().unwrap().id;
            let landed = Posting {
                status: Status::Success,
                title: "landed".into(),
                summary: String::new(),
                text: None,
            };
            g.gh.trouble(
                "PATCH",
                "/repos/o/r/check-runs/",
                1,
                Trouble::Cut { taken: false },
            );
            app.post(&r, "aaa", Some(id), &landed).unwrap();
            assert_eq!(g.gh.calls("PATCH", "/repos/o/r/check-runs/"), 2);
            assert_eq!(app.posted(&r, "aaa").unwrap().unwrap().posting, landed);
        })
    }

    /// A write that makes something whose answer was not read, a comment
    /// posted or not taken or a check run made, is read back on GitHub,
    /// carried on when GitHub holds it and made once more when it does not
    /// (`a-forge-write-that-makes-something-is-read-back-before-it-is-made-again`).
    #[test]
    fn a_write_that_makes_something_is_read_back_before_it_is_made_again() {
        crate::in_kit(|kit, _| {
            let g = OnGitHub::new(&kit);
            let (app, r, n) = (g.app(skipping()), o_r(), g.n);
            let comments = format!("/repos/o/r/issues/{n}/comments");

            g.gh.trouble("POST", &comments, 1, Trouble::Taken(502));
            app.comment(&r, n, "taken").unwrap();
            assert_eq!(g.gh.calls("POST", &comments), 1);
            assert_eq!(app.comments(&r, n).unwrap(), ["taken"]);

            g.gh.trouble("POST", &comments, 1, Trouble::Status(502));
            app.comment(&r, n, "not taken").unwrap();
            assert_eq!(g.gh.calls("POST", &comments), 3);
            assert_eq!(app.comments(&r, n).unwrap(), ["taken", "not taken"]);

            g.gh.trouble(
                "POST",
                "/repos/o/r/check-runs",
                1,
                Trouble::Cut { taken: true },
            );
            app.post(&r, "aaa", None, &waiting()).unwrap();
            assert_eq!(g.gh.calls("POST", "/repos/o/r/check-runs"), 1);
            let names: Vec<String> = app
                .posted_all(&r, "aaa")
                .unwrap()
                .into_iter()
                .map(|p| p.name)
                .collect();
            assert_eq!(names, ["sluice"]);

            g.gh.trouble("POST", "/repos/o/r/pulls", 1, Trouble::Taken(502));
            let opened = app.open(&r, "main", "unit/e", "E", "body", false).unwrap();
            assert_eq!(
                (opened.head_ref.as_str(), opened.title.as_str()),
                ("unit/e", "E")
            );
            assert_eq!(g.gh.calls("POST", "/repos/o/r/pulls"), 1);
            assert_eq!(app.pulls(&r, "main").unwrap().len(), 2);
        })
    }

    /// A comment whose first try makes no connection is made again blind,
    /// with no read of whether GitHub holds it, and posted once
    /// (`a-forge-write-that-makes-something-is-read-back-before-it-is-made-again`).
    #[test]
    fn a_comment_whose_first_try_cannot_connect_is_posted_once() {
        crate::in_kit(|kit, _| {
            let g = OnGitHub::new(&kit);
            let (app, r, n) = (g.app(skipping()), o_r(), g.n);
            let comments = format!("/repos/o/r/issues/{n}/comments");
            g.gh.trouble("POST", &comments, 1, Trouble::Unconnected);
            app.comment(&r, n, "posted").unwrap();
            assert_eq!(g.gh.methods(&comments), ["POST", "POST"]);
            assert_eq!(g.gh.forge.held().unwrap().comments[&n].len(), 1);
            assert_eq!(app.comments(&r, n).unwrap(), ["posted"]);
        })
    }

    /// More open pull requests than a page holds are read fifty at a
    /// time, each page after the last one's cursor.
    #[test]
    fn the_query_reads_fifty_to_a_page() {
        crate::in_kit(|kit, _| {
            let g = OnGitHub::new(&kit);
            let app = g.app(skipping());
            for i in 0..50 {
                g.gh.forge
                    .open_by("ann", "main", &format!("unit/p{i}"), "ppp", false, None)
                    .unwrap();
            }
            let whole = app.requests(&o_r(), "main").unwrap();
            assert_eq!(whole.len(), 51);
            assert_eq!(g.gh.queries(), 2);
            let afters: Vec<Value> = g
                .gh
                .requests()
                .iter()
                .filter(|q| q.path == "/graphql")
                .map(|q| {
                    serde_json::from_str::<Value>(&q.body).unwrap()["variables"]["after"].clone()
                })
                .collect();
            assert_eq!(afters, [Value::Null, json!("50")]);
        })
    }

    /// The list says whether it changed since the host last read it: not on
    /// GitHub's 304 for what the host keeps, and so on a 200
    /// (`every-forge-read-is-conditional`).
    #[test]
    fn the_list_says_whether_it_changed() {
        crate::in_kit(|kit, _| {
            let g = OnGitHub::new(&kit);
            let app = g.kept(skipping());
            assert!(app.listed(&o_r()).unwrap().changed);
            let again = app.listed(&o_r()).unwrap();
            assert!(!again.changed);
            assert_eq!(again.pulls.len(), 1);
            g.gh.forge
                .open_by("bob", "main", "unit/b", "bbb", false, None)
                .unwrap();
            let moved = app.listed(&o_r()).unwrap();
            assert!(moved.changed);
            assert_eq!(moved.pulls.len(), 2);
        })
    }
}
