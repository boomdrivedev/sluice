//! GitHub's API in this process, for tests: each call an [`App`] makes is
//! given to a fake with no connection ([`App::answered_by`]), so a test of
//! what sluice does with GitHub's answers starts no server and binds no
//! socket.
//!
//! [`Api`] answers each call as a test's handler says and keeps each call.
//! [`GitHub`] is one repository's API, `o/r`, answered from a
//! [`FileForge`]: the app, its installation and tokens, and the pull
//! request calls the app makes; a request the file holds as sluice's shows
//! the app's bot user as its author. It marks a pull request a draft or
//! ready for review through GraphQL, as GitHub alone does, unless told to
//! refuse, and answers GraphQL's query of a branch's open pull requests
//! whole, fifty to a page, unless told to refuse it. It answers an error
//! for a pull request's reviews, the query that reads them among them, or
//! for the list of pull requests, while told to fail them, and answers a
//! read of a pull request 503 as often as told to. It refuses a pull
//! request whose body is longer than GitHub holds with GitHub's `422`, and
//! keeps nothing of it. Told to, it troubles the next calls of a method and
//! path: answers them with a status, takes them and then answers a status,
//! cuts the connection once it read them, taken or not, or answers them as
//! GitHub does when an allowance is spent, or as the last call of one. It
//! gives the app's bot user, [`BOT`], to whoever asks. It gives every
//! answer to a `GET` an ETag, answers `304` to a `GET` whose
//! `If-None-Match` is the answer's own, and keeps each call's status.
//!
//! [`App`]: crate::profiles::github::App
//! [`App::answered_by`]: crate::profiles::github::App::answered_by

use std::collections::BTreeSet;
use std::sync::atomic::{AtomicBool, AtomicUsize, Ordering};
use std::sync::{Arc, Mutex};

use serde_json::{json, Value};

use super::{FileForge, LOGIN};
use crate::profiles::github::client::{Answered, Answerer};
use crate::profiles::github::forge::{Forge, Posting, Pull, Request as Whole, Standing, Status};
use crate::profiles::github::Repo;

/// A call as the fake took it: its method, its path with its query, its
/// headers and its body.
#[derive(Clone, Debug)]
pub struct Request {
    pub method: String,
    pub path: String,
    pub headers: Vec<(String, String)>,
    pub body: String,
}

impl Request {
    /// The value of the header `name`, whatever its case.
    pub fn header(&self, name: &str) -> Option<&str> {
        self.headers
            .iter()
            .find(|(k, _)| k.eq_ignore_ascii_case(name))
            .map(|(_, v)| v.as_str())
    }

    /// The call as the fake takes it from `req`.
    pub fn of(req: &http::Request<String>) -> Request {
        Request {
            method: req.method().to_string(),
            path: req
                .uri()
                .path_and_query()
                .map_or_else(|| req.uri().path().to_string(), |p| p.to_string()),
            headers: req
                .headers()
                .iter()
                .map(|(k, v)| (k.to_string(), v.to_str().unwrap_or_default().to_string()))
                .collect(),
            body: req.body().clone(),
        }
    }
}

/// An answer: its status, its headers and its body.
pub type Answer = (u16, Vec<(String, String)>, String);

/// The status of an answer never given: the connection is cut once the
/// call was sent.
pub const CUT: u16 = 0;

/// The status of an answer to a call never sent: no connection was made.
pub const UNCONNECTED: u16 = 1;

/// The JSON answer `v` with `status`.
pub fn json(status: u16, v: Value) -> Answer {
    (
        status,
        vec![("Content-Type".into(), "application/json".into())],
        v.to_string(),
    )
}

/// What a handler answers each call.
type Handler = dyn Fn(&Request) -> Answer + Send + Sync;

/// GitHub's API in this process, answering each call as its handler says
/// and keeping each call it took.
#[derive(Clone)]
pub struct Api {
    handler: Arc<Handler>,
    seen: Arc<Mutex<Vec<Request>>>,
}

impl Api {
    /// The API whose answers `handler` gives.
    pub fn start(handler: impl Fn(&Request) -> Answer + Send + Sync + 'static) -> Api {
        Api {
            handler: Arc::new(handler),
            seen: Arc::default(),
        }
    }

    /// The address the app calls it at, which no connection is made to.
    pub fn url(&self) -> &str {
        "http://api.github.fake"
    }

    /// Each call it took, in order.
    pub fn requests(&self) -> Vec<Request> {
        self.seen.lock().unwrap().clone()
    }

    /// Its answer to `r`, kept among the calls it took.
    pub fn answer(&self, r: &Request) -> Answer {
        self.seen.lock().unwrap().push(r.clone());
        (self.handler)(r)
    }

    /// The answerer an app's calls are given to ([`App::answered_by`]).
    ///
    /// [`App::answered_by`]: crate::profiles::github::App::answered_by
    pub fn answerer(&self) -> Answerer {
        let api = self.clone();
        Arc::new(move |req| {
            let (status, headers, body) = api.answer(&Request::of(&req));
            match status {
                CUT => Answered::Cut,
                UNCONNECTED => Answered::Unconnected,
                _ => {
                    let mut answer = http::Response::builder().status(status);
                    for (k, v) in headers {
                        answer = answer.header(k, v);
                    }
                    Answered::Answer(answer.body(body).expect("an answer the fake can give"))
                }
            }
        })
    }
}

pub const APP: u64 = 4242;
/// The app's slug, which GitHub names its bot user after.
pub const SLUG: &str = "sluice";
/// The user id GitHub gives the app's bot, `sluice[bot]`.
pub const BOT: u64 = 900042;
pub const INSTALLATION: u64 = 7;
/// The pull request calls' prefix.
const REPO: &str = "/repos/o/r";
/// The characters GitHub holds in a pull request's body.
const BODY_LIMIT: usize = 65_536;
/// The installation token the fake sells: one no answer holds by chance.
pub const TOKEN: &str = "ghs_fakeInstallationToken0123456789";

/// The repository the fake GitHub holds.
pub fn repo() -> Repo {
    Repo::from_url("https://github.com/o/r.git").unwrap()
}

/// What the fake does to a call it is told to trouble.
#[derive(Clone, Debug)]
pub enum Trouble {
    /// Answers it with this status, these headers and this JSON, taking
    /// nothing of it: an allowance spent.
    Limited {
        status: u16,
        headers: Vec<(String, String)>,
        body: Value,
    },
    /// Answers it as it would, with these headers beside: the last call
    /// of an allowance.
    With(Vec<(String, String)>),
    /// Answers it with this status, taking nothing of it.
    Status(u16),
    /// Takes it, then answers it with this status, as GitHub may.
    Taken(u16),
    /// Reads it, takes it when `taken`, and cuts the connection with no
    /// answer.
    Cut { taken: bool },
    /// Makes no connection, so the call is never sent.
    Unconnected,
}

/// The next `left` calls of `method` to a path starting `path`, troubled
/// as `trouble` says.
struct Troubled {
    method: String,
    path: String,
    left: usize,
    trouble: Trouble,
}

/// The calls the fake answers with an error while a test asks it to.
#[derive(Default)]
struct Failing {
    /// The pull requests whose reviews it gives no list of.
    reviews: BTreeSet<u64>,
    /// Whether it gives no list of pull requests.
    pulls: bool,
}

/// What the fake does before it answers each call, and once it opened a
/// pull request: a test's, which keeps the pull requests at the branches
/// of the repository that stands for GitHub's git.
pub type Syncing = Arc<dyn Fn(&FileForge) + Send + Sync>;

/// One repository's API, answered from a [`FileForge`].
#[derive(Clone)]
pub struct GitHub {
    pub forge: Arc<FileForge>,
    pub api: Api,
    state: Arc<State>,
}

/// What a test tells the fake, and what it keeps of each call.
#[derive(Default)]
struct State {
    /// While set, GraphQL refuses to mark a pull request a draft or ready.
    refuse: AtomicBool,
    /// While set, GraphQL refuses the query of a branch's pull requests.
    refuse_query: AtomicBool,
    /// The calls answered with an error.
    failing: Mutex<Failing>,
    /// How many reads of a pull request from now are answered 503.
    unavailable: AtomicUsize,
    /// The calls troubled from now.
    troubles: Mutex<Vec<Troubled>>,
    /// Each call's method, path and the status it was answered.
    answered: Mutex<Vec<(String, String, u16)>>,
}

impl GitHub {
    /// The API over the fake GitHub kept in `file`.
    pub fn start(file: &std::path::Path) -> GitHub {
        GitHub::syncing(file, None)
    }

    /// [`GitHub::start`], doing what `sync` does before each answer and
    /// once it opened a pull request.
    pub fn syncing(file: &std::path::Path, sync: Option<Syncing>) -> GitHub {
        let forge = Arc::new(FileForge::new(file, &repo()));
        let state = Arc::new(State::default());
        let (held, kept) = (forge.clone(), state.clone());
        let api = Api::start(move |r| {
            let a = respond(&held, sync.as_ref(), &kept, r);
            kept.answered
                .lock()
                .unwrap()
                .push((r.method.clone(), r.path.clone(), a.0));
            a
        });
        GitHub { forge, api, state }
    }

    /// The address the app calls it at.
    pub fn url(&self) -> &str {
        self.api.url()
    }

    /// The answerer an app's calls are given to.
    pub fn answerer(&self) -> Answerer {
        self.api.answerer()
    }

    /// Its answer to `r`, kept among the calls it took.
    pub fn answer(&self, r: &Request) -> Answer {
        self.api.answer(r)
    }

    /// Each call it took, in order.
    pub fn requests(&self) -> Vec<Request> {
        self.api.requests()
    }

    /// How many calls of `method` to a path starting `path` the fake
    /// answered `status`.
    pub fn answered(&self, method: &str, path: &str, status: u16) -> usize {
        self.state
            .answered
            .lock()
            .unwrap()
            .iter()
            .filter(|(m, p, s)| m == method && p.starts_with(path) && *s == status)
            .count()
    }

    /// Trouble the next `n` calls of `method` to a path starting `path` as
    /// `trouble` says.
    pub fn trouble(&self, method: &str, path: &str, n: usize, trouble: Trouble) {
        self.state.troubles.lock().unwrap().push(Troubled {
            method: method.into(),
            path: path.into(),
            left: n,
            trouble,
        });
    }

    /// Every trouble set is lifted: the fake answers as GitHub does.
    pub fn calm(&self) {
        self.state.troubles.lock().unwrap().clear();
    }

    /// How many calls of `method` to a path starting `path` the fake took.
    pub fn calls(&self, method: &str, path: &str) -> usize {
        self.requests()
            .iter()
            .filter(|r| r.method == method && r.path.starts_with(path))
            .count()
    }

    /// The methods of the calls to a path starting `path` the fake took,
    /// in the order it took them.
    pub fn methods(&self, path: &str) -> Vec<String> {
        self.requests()
            .into_iter()
            .filter(|r| r.path.starts_with(path))
            .map(|r| r.method)
            .collect()
    }

    /// Refuse, or take again, a request to mark a pull request a draft or
    /// ready for review.
    pub fn refuse_drafts(&self, refuse: bool) {
        self.state.refuse.store(refuse, Ordering::SeqCst);
    }

    /// Refuse, or answer again, the query of a branch's pull requests
    /// whole, as GitHub refuses one it cannot answer.
    pub fn refuse_query(&self, refuse: bool) {
        self.state.refuse_query.store(refuse, Ordering::SeqCst);
    }

    /// How many queries of a branch's pull requests whole the fake took.
    pub fn queries(&self) -> usize {
        self.requests()
            .iter()
            .filter(|r| {
                r.method == "POST" && r.path == "/graphql" && r.body.contains("pullRequests(")
            })
            .count()
    }

    /// Answer an error for pull request `n`'s reviews, or give them again:
    /// the query of every pull request's reviews fails while one fails.
    pub fn fail_reviews(&self, n: u64, fail: bool) {
        let mut f = self.state.failing.lock().unwrap();
        if fail {
            f.reviews.insert(n);
        } else {
            f.reviews.remove(&n);
        }
    }

    /// Answer an error for the list of pull requests, or give it again.
    pub fn fail_pulls(&self, fail: bool) {
        self.state.failing.lock().unwrap().pulls = fail;
    }

    /// Answer the next `n` reads of a pull request 503, as GitHub does
    /// while it cannot answer.
    pub fn unavailable(&self, n: usize) {
        self.state.unavailable.store(n, Ordering::SeqCst);
    }

    /// How many of those are still to be answered.
    pub fn unavailable_left(&self) -> usize {
        self.state.unavailable.load(Ordering::SeqCst)
    }
}

/// The fake's answer to `r`: troubled where a test said, else GitHub's.
fn respond(forge: &FileForge, sync: Option<&Syncing>, state: &State, r: &Request) -> Answer {
    if let Some(sync) = sync {
        sync(forge);
    }
    let trouble = state.troubles.lock().unwrap().iter_mut().find_map(|t| {
        let hit = t.left > 0 && r.method == t.method && r.path.starts_with(&t.path);
        hit.then(|| {
            t.left -= 1;
            t.trouble.clone()
        })
    });
    let take = |r: &Request| {
        let _ = answer(forge, sync, &state.failing.lock().unwrap(), r);
    };
    let mut beside = Vec::new();
    match trouble {
        Some(Trouble::Limited {
            status,
            headers,
            body,
        }) => {
            let (code, mut h, body) = json(status, body);
            h.extend(headers);
            return (code, h, body);
        }
        Some(Trouble::With(headers)) => beside = headers,
        Some(Trouble::Status(status)) => return erring(status),
        Some(Trouble::Taken(status)) => {
            take(r);
            return erring(status);
        }
        Some(Trouble::Cut { taken }) => {
            if taken {
                take(r);
            }
            return (CUT, vec![], String::new());
        }
        Some(Trouble::Unconnected) => return (UNCONNECTED, vec![], String::new()),
        None => {}
    }
    let a_pull = r.method == "GET"
        && r.path
            .strip_prefix(&format!("{REPO}/pulls/"))
            .is_some_and(|n| !n.is_empty() && n.bytes().all(|b| b.is_ascii_digit()));
    if a_pull
        && state
            .unavailable
            .try_update(Ordering::SeqCst, Ordering::SeqCst, |n| n.checked_sub(1))
            .is_ok()
    {
        return json(503, json!({ "message": "Service Unavailable" }));
    }
    let (status, mut headers, body) = if r.method == "POST" && r.path == "/graphql" {
        let f = state.failing.lock().unwrap();
        let refuse_query = state.refuse_query.load(Ordering::SeqCst) || !f.reviews.is_empty();
        graphql(forge, state.refuse.load(Ordering::SeqCst), refuse_query, r)
    } else {
        answer(forge, sync, &state.failing.lock().unwrap(), r)
    };
    headers.extend(beside);
    versioned(r, (status, headers, body))
}

/// GitHub's GraphQL API, for the two mutations sluice makes, a pull
/// request, by its node id, marked a draft or ready for review, refused
/// while `refuse`; and for its one query, a branch's open pull requests
/// whole, refused while `refuse_query`. GraphQL answers a request it
/// refuses with 200 and `errors`.
fn graphql(forge: &FileForge, refuse: bool, refuse_query: bool, r: &Request) -> Answer {
    let body: Value = serde_json::from_str(&r.body).unwrap_or(Value::Null);
    let query = body["query"].as_str().unwrap_or_default();
    let error = |kind: &str, message: &str| {
        json(
            200,
            json!({ "data": null, "errors": [{ "type": kind, "message": message }] }),
        )
    };
    if query.contains("pullRequests(") {
        if refuse_query {
            return error("FORBIDDEN", "Resource not accessible by integration");
        }
        return pull_requests(forge, &body["variables"]);
    }
    let (mutation, draft) = if query.contains("convertPullRequestToDraft") {
        ("convertPullRequestToDraft", true)
    } else if query.contains("markPullRequestReadyForReview") {
        ("markPullRequestReadyForReview", false)
    } else {
        return error("UNKNOWN", &format!("the fake answers no {query}"));
    };
    if refuse {
        return error("FORBIDDEN", "Resource not accessible by integration");
    }
    let id = body["variables"]["id"].as_str().unwrap_or_default();
    let Some(n) = forge
        .held()
        .unwrap()
        .pulls
        .iter()
        .find(|p| p.node_id == id)
        .map(|p| p.number)
    else {
        return error(
            "NOT_FOUND",
            &format!("Could not resolve to a node with the global id of '{id}'"),
        );
    };
    forge.set_draft(n, draft).unwrap();
    json(
        200,
        json!({ "data": { mutation: { "pullRequest": { "isDraft": draft } } } }),
    )
}

/// The page of the query's answer `variables` ask for: the open pull
/// requests into `base`, fifty from the one after the cursor `after`, each
/// whole as GitHub's GraphQL spells it.
fn pull_requests(forge: &FileForge, variables: &Value) -> Answer {
    const FIRST: usize = 50;
    let base = variables["base"].as_str().unwrap_or_default();
    let from: usize = variables["after"]
        .as_str()
        .and_then(|c| c.parse().ok())
        .unwrap_or(0);
    let all = forge.requests(&repo(), base).unwrap();
    let page: Vec<Value> = all.iter().skip(from).take(FIRST).map(whole_json).collect();
    let next = from + page.len();
    json(
        200,
        json!({ "data": { "repository": { "pullRequests": {
            "pageInfo": { "hasNextPage": next < all.len(), "endCursor": next.to_string() },
            "nodes": page,
        } } } }),
    )
}

/// A pull request read whole, as a node of GraphQL's answer.
fn whole_json(q: &Whole) -> Value {
    let p = &q.pull;
    let author = if p.author == LOGIN {
        json!({ "__typename": "Bot", "login": SLUG })
    } else {
        json!({ "__typename": "User", "login": p.author })
    };
    let upper = |s: &str| json!(s.to_ascii_uppercase());
    let mut contexts: Vec<Value> = q
        .posted
        .iter()
        .map(|r| {
            let run = run_json(r.id, &r.name, &r.posting);
            json!({
                "__typename": "CheckRun", "databaseId": r.id, "name": r.name,
                "status": upper(run["status"].as_str().unwrap()),
                "conclusion": run["conclusion"].as_str().map(upper),
                "title": run["output"]["title"], "summary": run["output"]["summary"],
                "text": run["output"]["text"], "checkSuite": { "app": { "databaseId": APP } },
            })
        })
        .collect();
    for c in &q.checks {
        let (status, conclusion) = match c.standing {
            Standing::Pending => ("IN_PROGRESS", Value::Null),
            Standing::Passed => ("COMPLETED", json!("SUCCESS")),
            Standing::Failed => ("COMPLETED", json!("FAILURE")),
        };
        contexts.push(json!({
            "__typename": "CheckRun", "databaseId": 1, "name": c.name, "status": status,
            "conclusion": conclusion, "title": null, "summary": null, "text": null,
            "checkSuite": { "app": { "databaseId": 1 } },
        }));
    }
    json!({
        "number": p.number, "id": p.node_id, "title": p.title, "body": p.body,
        "isDraft": p.draft, "updatedAt": p.updated_at.map(|t| t.to_rfc3339()),
        "headRefOid": p.head, "headRefName": p.head_ref, "author": author,
        "headRepository": (!p.head_repo.is_empty()).then(|| json!({ "nameWithOwner": p.head_repo })),
        "baseRefName": p.base,
        "latestOpinionatedReviews": { "nodes": q.reviews.iter().map(|r| json!({
            "author": { "login": r.user }, "state": r.state, "commit": { "oid": r.commit },
        })).collect::<Vec<_>>() },
        "timelineItems": { "nodes": q.readied.iter().map(|t| json!({ "createdAt": t.to_rfc3339() })).collect::<Vec<_>>() },
        "commits": { "nodes": [ { "commit": { "statusCheckRollup": { "contexts": { "nodes": contexts } } } } ] },
    })
}

/// `a`, GitHub's answer to `r`, with an ETag when it is a `GET`'s 200:
/// `304` with nothing when `r` sent that ETag as `If-None-Match`.
fn versioned(r: &Request, a: Answer) -> Answer {
    let (status, mut headers, body) = a;
    if r.method != "GET" || status != 200 {
        return (status, headers, body);
    }
    use std::hash::{Hash, Hasher};
    let mut h = std::collections::hash_map::DefaultHasher::new();
    body.hash(&mut h);
    let etag = format!("\"{:016x}\"", h.finish());
    if r.header("If-None-Match") == Some(etag.as_str()) {
        headers.retain(|(k, _)| !k.eq_ignore_ascii_case("content-type"));
        headers.push(("ETag".into(), etag));
        return (304, headers, String::new());
    }
    headers.push(("ETag".into(), etag));
    (status, headers, body)
}

/// Who GitHub shows as a pull request's author: the app's bot user for one
/// the file holds as sluice's.
fn author(p: &Pull) -> String {
    if p.author == LOGIN {
        format!("{SLUG}[bot]")
    } else {
        p.author.clone()
    }
}

fn pull_json(p: &Pull) -> Value {
    json!({
        "number": p.number,
        "node_id": p.node_id,
        "title": p.title,
        "body": p.body,
        "user": { "login": author(p) },
        "draft": p.draft,
        "state": if p.open { "open" } else { "closed" },
        "head": { "sha": p.head, "ref": p.head_ref, "repo": { "full_name": p.head_repo } },
        "base": { "ref": p.base },
        "updated_at": p.updated_at.map(|t| t.to_rfc3339()),
        "merged_at": p.updated_at.filter(|_| p.merged).map(|t| t.to_rfc3339()),
    })
}

fn posting(body: &Value) -> Posting {
    let status = match (body["status"].as_str(), body["conclusion"].as_str()) {
        (Some("completed"), Some("success")) => Status::Success,
        (Some("completed"), _) => Status::Failure,
        (Some("in_progress"), _) => Status::InProgress,
        _ => Status::Queued,
    };
    let title = body["output"]["title"]
        .as_str()
        .unwrap_or_default()
        .to_string();
    let summary = body["output"]["summary"]
        .as_str()
        .unwrap_or_default()
        .to_string();
    Posting {
        status,
        summary: if summary == title {
            String::new()
        } else {
            summary
        },
        title,
        text: body["output"]["text"].as_str().map(String::from),
    }
}

fn run_json(id: u64, name: &str, p: &Posting) -> Value {
    let (status, conclusion) = match p.status {
        Status::Queued => ("queued", Value::Null),
        Status::InProgress => ("in_progress", Value::Null),
        Status::Failure => ("completed", json!("failure")),
        Status::Success => ("completed", json!("success")),
    };
    let summary = if p.summary.is_empty() {
        &p.title
    } else {
        &p.summary
    };
    json!({
        "id": id, "name": name, "status": status, "conclusion": conclusion,
        "output": { "title": p.title, "summary": summary, "text": p.text }, "app": { "id": APP },
    })
}

fn not_found() -> Answer {
    json(404, json!({ "message": "Not Found" }))
}

/// GitHub answering `status`, in its words.
fn erring(status: u16) -> Answer {
    let why = match status {
        502 => "Bad Gateway",
        503 => "Service Unavailable",
        429 => "API rate limit exceeded",
        404 => "Not Found",
        _ => "Server Error",
    };
    json(status, json!({ "message": why }))
}

/// GitHub failing a call of its own.
fn server_error() -> Answer {
    json(500, json!({ "message": "Server Error" }))
}

/// GitHub refusing a pull request's body longer than it holds.
fn too_long() -> Answer {
    json(
        422,
        json!({
            "message": "Validation Failed",
            "errors": [{
                "resource": "PullRequest", "field": "body", "code": "custom",
                "message": format!("body is too long (maximum is {BODY_LIMIT} characters)"),
            }],
        }),
    )
}

fn answer(forge: &FileForge, sync: Option<&Syncing>, failing: &Failing, r: &Request) -> Answer {
    let (path, query) = r.path.split_once('?').unwrap_or((&r.path, ""));
    let param = |k: &str| {
        query
            .split('&')
            .find_map(|kv| kv.strip_prefix(&format!("{k}=")))
            .map(str::to_string)
    };
    // Every list fits on its first page.
    if param("page").is_some_and(|p| p != "1") {
        return if path.ends_with("/check-runs") {
            json(200, json!({ "check_runs": [] }))
        } else {
            json(200, json!([]))
        };
    }
    let body: Value = serde_json::from_str(&r.body).unwrap_or(Value::Null);
    let m = r.method.as_str();
    if path == "/app" {
        return json(200, json!({ "id": APP, "slug": SLUG }));
    }
    // The app's bot, which every landing and records commit pushed as the
    // app names (record 0019 as amended 2026-11-18).
    if path == "/users/sluice%5Bbot%5D" && m == "GET" {
        return json(
            200,
            json!({ "login": format!("{SLUG}[bot]"), "id": BOT, "type": "Bot" }),
        );
    }
    if path == format!("{REPO}/installation") {
        return json(
            200,
            json!({ "id": INSTALLATION, "app_id": APP,
                    "permissions": { "contents": "write", "checks": "write", "pull_requests": "write" } }),
        );
    }
    // What a token reaches, as GitHub answers its holder (record 0108).
    if path == "/installation/repositories" && m == "GET" {
        return json(
            200,
            json!({ "total_count": 1, "repository_selection": "selected",
                    "repositories": [{ "full_name": "o/r" }] }),
        );
    }
    if path == format!("/app/installations/{INSTALLATION}/access_tokens") {
        let ends = chrono::Utc::now() + chrono::TimeDelta::hours(1);
        return json(
            201,
            json!({ "token": TOKEN, "expires_at": ends.to_rfc3339() }),
        );
    }
    let Some(rest) = path.strip_prefix(REPO) else {
        return not_found();
    };
    let rest: Vec<&str> = rest.split('/').skip(1).collect();
    let repo = repo();
    match (m, rest.as_slice()) {
        ("GET", ["pulls"]) if failing.pulls => server_error(),
        ("GET", ["pulls", n, "reviews"])
            if n.parse().is_ok_and(|n| failing.reviews.contains(&n)) =>
        {
            server_error()
        }
        ("GET", ["pulls"]) => {
            let ps = match param("base") {
                Some(base) => forge.pulls(&repo, &base).unwrap(),
                None => forge.open_pulls(&repo).unwrap(),
            };
            json(200, Value::Array(ps.iter().map(pull_json).collect()))
        }
        ("POST", ["pulls"]) | ("PATCH", ["pulls", _])
            if body["body"]
                .as_str()
                .is_some_and(|b| b.chars().count() > BODY_LIMIT) =>
        {
            too_long()
        }
        ("POST", ["pulls"]) => {
            let p = forge
                .open(
                    &repo,
                    body["base"].as_str().unwrap(),
                    body["head"].as_str().unwrap(),
                    body["title"].as_str().unwrap_or_default(),
                    body["body"].as_str().unwrap_or_default(),
                    body["draft"].as_bool().unwrap_or(false),
                )
                .unwrap();
            if let Some(sync) = sync {
                sync(forge);
            }
            let p = forge.pull(&repo, p.number).unwrap().unwrap();
            json(201, pull_json(&p))
        }
        ("GET", ["pulls", n]) => match forge.pull(&repo, n.parse().unwrap()).unwrap() {
            Some(p) => json(200, pull_json(&p)),
            None => not_found(),
        },
        ("PATCH", ["pulls", n]) => {
            let n: u64 = n.parse().unwrap();
            forge
                .edit(
                    &repo,
                    n,
                    body["title"].as_str(),
                    body["body"].as_str().unwrap_or_default(),
                )
                .unwrap();
            json(200, pull_json(&forge.pull(&repo, n).unwrap().unwrap()))
        }
        ("GET", ["pulls", n, "reviews"]) => {
            let rs = forge.reviews(&repo, n.parse().unwrap()).unwrap();
            json(
                200,
                Value::Array(
                    rs.iter()
                        .map(|r| json!({ "user": { "login": r.user }, "state": r.state, "commit_id": r.commit }))
                        .collect(),
                ),
            )
        }
        ("GET", ["commits", sha, "check-runs"]) => {
            let mut runs: Vec<Value> = Vec::new();
            for p in forge.posted_all(&repo, sha).unwrap() {
                runs.push(run_json(p.id, &p.name, &p.posting));
            }
            if param("check_name").is_none() {
                for c in forge.checks(&repo, sha).unwrap() {
                    let (status, conclusion) = match c.standing {
                        Standing::Pending => ("in_progress", Value::Null),
                        Standing::Passed => ("completed", json!("success")),
                        Standing::Failed => ("completed", json!("failure")),
                    };
                    runs.push(json!({ "id": 1, "name": c.name, "status": status,
                                      "conclusion": conclusion, "app": { "id": 1 } }));
                }
            }
            json(
                200,
                json!({ "total_count": runs.len(), "check_runs": runs }),
            )
        }
        ("GET", ["commits", _, "status"]) => {
            json(200, json!({ "state": "pending", "statuses": [] }))
        }
        ("POST", ["check-runs"]) => {
            let id = forge
                .post_named(
                    &repo,
                    body["head_sha"].as_str().unwrap(),
                    body["name"].as_str().unwrap(),
                    None,
                    &posting(&body),
                )
                .unwrap();
            json(201, json!({ "id": id }))
        }
        ("PATCH", ["check-runs", id]) => {
            let id: u64 = id.parse().unwrap();
            let held = forge.held().unwrap();
            let Some((sha, name)) = held
                .posted
                .iter()
                .find_map(|(sha, ps)| ps.iter().find(|p| p.id == id).map(|p| (sha, &p.name)))
            else {
                return not_found();
            };
            let name = body["name"].as_str().unwrap_or(name);
            forge
                .post_named(&repo, sha, name, Some(id), &posting(&body))
                .unwrap();
            json(200, json!({}))
        }
        ("GET", ["issues", n, "timeline"]) => {
            let ts = forge.readied(&repo, n.parse().unwrap()).unwrap();
            json(
                200,
                Value::Array(
                    ts.iter()
                        .map(|t| json!({ "event": "ready_for_review", "created_at": t.to_rfc3339() }))
                        .collect(),
                ),
            )
        }
        ("GET", ["issues", n, "comments"]) => {
            let cs = forge.comment_list(&repo, n.parse().unwrap()).unwrap();
            json(
                200,
                Value::Array(
                    cs.iter()
                        .map(|c| json!({ "id": c.id, "body": c.body, "html_url": c.url }))
                        .collect(),
                ),
            )
        }
        ("POST", ["issues", n, "comments"]) => {
            let id = forge
                .comment(
                    &repo,
                    n.parse().unwrap(),
                    body["body"].as_str().unwrap_or_default(),
                )
                .unwrap();
            json(201, json!({ "id": id }))
        }
        ("PATCH", ["issues", "comments", id]) => {
            forge
                .edit_comment(
                    &repo,
                    id.parse().unwrap(),
                    body["body"].as_str().unwrap_or_default(),
                )
                .unwrap();
            json(200, json!({}))
        }
        _ => not_found(),
    }
}

/// What the forge's units share: the app's key, a fake GitHub holding one
/// open pull request in a folder of the test's own, the folder standing
/// for the host's state, and the retry policies they call under.
#[cfg(test)]
pub(crate) mod testing {
    use std::cell::{Cell, RefCell};
    use std::rc::Rc;
    use std::time::{Duration, Instant};

    use chrono::Utc;

    use super::GitHub;
    use crate::profiles::github::kept::Kept;
    use crate::profiles::github::App;
    use crate::retry::Policy;

    /// The app's private key, which the fake takes any JWT of.
    pub const KEY: &[u8] = include_bytes!("../../../../tests/profiles/forge/test-key.pem");

    /// A fake GitHub holding one open pull request from `unit/a` at
    /// `aaa`, the folder that holds its file, and the folder that stands
    /// for the host's state; both go with it.
    pub struct OnGitHub {
        pub gh: GitHub,
        /// The open pull request's number.
        pub n: u64,
        pub state: tempfile::TempDir,
        _dir: tempfile::TempDir,
    }

    impl OnGitHub {
        pub fn new() -> OnGitHub {
            let dir = tempfile::tempdir().unwrap();
            let gh = GitHub::start(&dir.path().join("github.json"));
            let n = gh
                .forge
                .open_by("ann", "main", "unit/a", "aaa", false, None)
                .unwrap();
            OnGitHub {
                gh,
                n,
                state: tempfile::tempdir().unwrap(),
                _dir: dir,
            }
        }

        /// The app on the fake under `policy`, keeping nothing on the host.
        pub fn app(&self, policy: Rc<Policy>) -> App {
            App::new(super::APP, KEY, self.gh.url(), Box::new(Utc::now), policy)
                .unwrap()
                .answered_by(self.gh.answerer())
        }

        /// The app on the fake under `policy`, keeping its answers and
        /// pauses in the host's state, as each process on one host does.
        pub fn kept(&self, policy: Rc<Policy>) -> App {
            self.app(policy).keeping(Kept::new(self.state.path()))
        }
    }

    /// A command's retry policy, its pauses skipped.
    pub fn skipping() -> Rc<Policy> {
        Rc::new(Policy::command().recording())
    }

    /// `policy`, each pause kept and skipped, its clock moved on by each.
    pub fn pausing_as(policy: Policy) -> (Rc<Policy>, Rc<RefCell<Vec<Duration>>>) {
        let pauses = Rc::new(RefCell::new(Vec::new()));
        let clock = Rc::new(Cell::new(Instant::now()));
        let (kept, moved) = (pauses.clone(), clock.clone());
        let policy = policy.pausing(
            move |d| {
                kept.borrow_mut().push(d);
                moved.set(moved.get() + d);
                true
            },
            move || clock.get(),
        );
        (Rc::new(policy), pauses)
    }
}
