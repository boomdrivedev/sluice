//! The `pushed refs` profile and the router that chooses it, against a
//! bare repository as the remote, which git treats as it treats a forge
//! (C.4, C.7 `remote`). The check-tools tier: run with `--features tools`.

#![cfg(feature = "tools")]

mod support;

use std::cell::{Cell, RefCell};
use std::path::PathBuf;
use std::process::Stdio;
use std::rc::Rc;
use std::time::{Duration, Instant};

use sluice::identity::{Author, Credentials, Identity};
use sluice::profiles::pushed_refs::PushedRefs;
use sluice::retry;
use sluice_seams::{read_refused, Branch, LandingCommit, Moved, ReadRefused, Rev};
use support::http::{
    commands, empty_repository, is_push, lists_for_push, report, takes, unavailable, Answer, Count,
    Fake, Request, Silent,
};
use support::{soon, Repo};

fn rev(s: String) -> Rev {
    Rev::new(s)
}

/// The pushed refs of `repo`'s `origin`, on the host's own credentials,
/// its retry policy's pauses skipped.
fn open(repo: &Repo) -> PushedRefs {
    PushedRefs::open_as(repo.dir(), "origin", None, recorded()).unwrap()
}

/// A landing commit of `head` onto `onto` for `main`, as the core writes
/// one.
fn landing(b: &impl Branch, onto: &Rev, head: &Rev) -> Rev {
    let Ok(sluice_seams::Formed::Revision(c)) = b.form(onto, head) else {
        panic!("formed no candidate");
    };
    b.commit(
        "main",
        &LandingCommit {
            parent: onto.clone(),
            head: head.clone(),
            tree_of: c,
            message: "land\n".into(),
        },
    )
    .unwrap()
}

/// 42: a read sees what another clone pushed, and moves no local branch
/// (rule core.4).
#[test]
fn a_read_sees_what_another_clone_pushed() {
    let repo = Repo::new("read");
    let bare = repo.bare_origin();
    let before = repo.rev("main");
    let other = Repo::clone_of(bare.path(), "other");
    let pushed = other.push_change("b", "2\n");
    let p = open(&repo);
    assert_eq!(p.read("main").unwrap(), Some(rev(pushed.clone())));
    assert_eq!(repo.rev("main"), before);
    assert_eq!(repo.rev("refs/remotes/origin/main"), pushed);
    assert_eq!(p.read("none").unwrap(), None);
}

/// Rules core.28, core.29: one fetch at a time in a repository. A fetch
/// waits while another process holds the repository's fetch lock, and
/// reads the branch once it is let go.
#[test]
fn a_fetch_waits_for_another_fetch_of_its_repository() {
    let repo = Repo::new("fetch-lock");
    let bare = repo.bare_origin();
    let other = Repo::clone_of(bare.path(), "fetch-lock-other");
    let pushed = other.push_change("b", "2\n");
    let lock = std::fs::File::create(repo.dir().join(".git/sluice-fetch.lock")).unwrap();
    lock.lock().unwrap();
    let dir = repo.dir().to_path_buf();
    let reader = std::thread::spawn(move || {
        let p = PushedRefs::open_as(&dir, "origin", None, recorded()).unwrap();
        p.read("main").map_err(|e| format!("{e:#}"))
    });
    std::thread::sleep(Duration::from_millis(500));
    assert!(!reader.is_finished(), "the fetch ran beside another");
    drop(lock);
    assert_eq!(reader.join().unwrap(), Ok(Some(rev(pushed))));
}

/// 134, rule core.29, record 0109: a fetch the remote never answers is
/// stopped at the limit of a try, with the remote's helper, and tried
/// again; once the policy's time is spent it is a refused read in
/// sluice's words, and the repository's fetch lock is free. Before the
/// limit, the first such fetch held the lock for as long as the remote
/// kept the connection, and every other read of the repository queued
/// behind it (deneb, 2026-11-10: sluice 0.73.1's `status <branch> --all
/// --json` and `overview --json` hanging 10 to 17 minutes).
#[test]
fn a_fetch_the_remote_never_answers_is_stopped_and_lets_its_lock_go() {
    let repo = Repo::new("fetch-silent");
    let _bare = repo.bare_origin();
    let silent = Silent::start();
    repo.git(&[
        "remote",
        "set-url",
        "origin",
        &format!("{}/o/r.git", silent.url()),
    ]);
    let p = PushedRefs::open_as(
        repo.dir(),
        "origin",
        None,
        trying(Duration::from_millis(300)),
    )
    .unwrap();
    let started = Instant::now();
    let err = p.read("main").unwrap_err();
    assert!(started.elapsed() < Duration::from_secs(20), "{err:#}");
    let refused = read_refused(&err).expect("a refused read");
    assert!(
        refused
            .said
            .ends_with("git fetch with origin was still going after 300ms, the most a try may take, and was stopped"),
        "{}",
        refused.said
    );
    assert!(silent.requests().len() > 1, "tried again");
    assert!(silent.all_let_go(), "a helper outlived its try");
    // A git another test of this binary starts meanwhile may hold the
    // lock for a moment, until it runs its program (deneb, 2026-11-11: the
    // lock read held at once after the read returned).
    let lock = std::fs::File::open(repo.dir().join(".git/sluice-fetch.lock")).unwrap();
    assert!(
        soon(|| lock.try_lock().is_ok()),
        "the fetch lock outlived the fetch"
    );
}

/// Rules core.28, core.29, record 0109: a fetch waits for the repository's
/// fetch lock no longer than a try may take, and fails, as no read the
/// remote refused, when another fetch held it every time it tried; once
/// the lock is let go it reads.
#[test]
fn a_fetch_waits_for_the_lock_no_longer_than_a_try() {
    let repo = Repo::new("fetch-lock-held");
    let bare = repo.bare_origin();
    let other = Repo::clone_of(bare.path(), "fetch-lock-held-other");
    let pushed = other.push_change("b", "2\n");
    let lock = std::fs::File::create(repo.dir().join(".git/sluice-fetch.lock")).unwrap();
    lock.lock().unwrap();
    let p = PushedRefs::open_as(
        repo.dir(),
        "origin",
        None,
        trying(Duration::from_millis(300)),
    )
    .unwrap();
    let started = Instant::now();
    let err = p.read("main").unwrap_err();
    assert!(started.elapsed() < Duration::from_secs(20), "{err:#}");
    assert!(read_refused(&err).is_none(), "{err:#}");
    assert!(
        format!("{err:#}").ends_with("sluice-fetch.lock past 300ms, the most a try waits for it"),
        "{err:#}"
    );
    drop(lock);
    assert_eq!(p.read("main").unwrap(), Some(rev(pushed)));
}

/// 122, 134, rule core.29, record 0109: a push the remote never answers is
/// stopped at the limit of a try and never pushed again, since whether the
/// remote took it is not known; what the remote holds is read, and a
/// remote that answers that read no more fails the move, saying so.
#[test]
fn a_push_the_remote_never_answers_is_stopped_and_not_pushed_again() {
    let repo = Repo::new("push-silent");
    let _bare = repo.bare_origin();
    let base = repo.rev("main");
    let head = rev(repo.branch("unit/u", "main", &[("a", Some("1"))]));
    let p = open(&repo);
    let to = landing(&p, &rev(base.clone()), &head);
    let silent = Silent::start();
    repo.git(&[
        "remote",
        "set-url",
        "origin",
        &format!("{}/o/r.git", silent.url()),
    ]);
    let p = PushedRefs::open_as(
        repo.dir(),
        "origin",
        None,
        trying(Duration::from_millis(300)),
    )
    .unwrap();
    let started = Instant::now();
    let err = format!("{:#}", p.move_to("main", &rev(base), &to).unwrap_err());
    assert!(started.elapsed() < Duration::from_secs(20), "{err}");
    assert!(
        err.contains("git push with origin was still going after 300ms"),
        "{err}"
    );
    assert!(err.contains("the push went unanswered"), "{err}");
    let pushes = silent
        .requests()
        .iter()
        .filter(|r| r.path.contains("git-receive-pack"))
        .count();
    assert_eq!(pushes, 1, "pushed again");
    assert!(silent.all_let_go(), "a helper outlived its try");
}

/// 45, 46, 124: a push the lease allows lands on the remote, and leaves
/// the host's copy where it was, for a round to level.
#[test]
fn a_push_lands_and_leaves_the_copy() {
    let repo = Repo::new("push");
    let bare = repo.bare_origin();
    let head = rev(repo.branch("unit/u", "main", &[("a", Some("1"))]));
    let p = open(&repo);
    let base = p.read("main").unwrap().unwrap();
    let to = landing(&p, &base, &head);
    assert_eq!(p.move_to("main", &base, &to).unwrap(), Moved::Moved);
    let remote = Repo::clone_of(bare.path(), "check");
    assert_eq!(remote.rev("origin/main"), to.as_str());
    assert_eq!(repo.rev("main"), base.as_str());
}

/// 122, 124: a push accepted while git holds the copy's lock is a
/// landing all the same; the copy is left where it was.
#[test]
fn a_push_accepted_under_the_copys_lock_is_moved() {
    let repo = Repo::new("push-locked");
    let bare = repo.bare_origin();
    let head = rev(repo.branch("unit/u", "main", &[("a", Some("1"))]));
    let p = open(&repo);
    let base = p.read("main").unwrap().unwrap();
    let to = landing(&p, &base, &head);
    let lock = repo.dir().join(".git/refs/heads/main.lock");
    std::fs::write(&lock, "").unwrap();
    assert_eq!(p.move_to("main", &base, &to).unwrap(), Moved::Moved);
    std::fs::remove_file(&lock).unwrap();
    let remote = Repo::clone_of(bare.path(), "check");
    assert_eq!(remote.rev("origin/main"), to.as_str());
    assert_eq!(repo.rev("main"), base.as_str());
}

/// 24, rule core.5: a push after another clone moved the branch is
/// refused and reports what the remote holds.
#[test]
fn a_push_after_the_branch_moved_is_elsewhere() {
    let repo = Repo::new("moved");
    let bare = repo.bare_origin();
    let head = rev(repo.branch("unit/u", "main", &[("a", Some("1"))]));
    let p = open(&repo);
    let base = p.read("main").unwrap().unwrap();
    let to = landing(&p, &base, &head);
    let other = Repo::clone_of(bare.path(), "other");
    let moved = other.push_change("b", "2\n");
    assert_eq!(
        p.move_to("main", &base, &to).unwrap(),
        Moved::Elsewhere(Some(rev(moved.clone())))
    );
    let remote = Repo::clone_of(bare.path(), "check");
    assert_eq!(remote.rev("origin/main"), moved);
    assert_eq!(repo.rev("main"), base.as_str());
}

/// A remote that cannot be reached: the read and the push fail, and the
/// push moves nothing.
#[test]
fn an_unreachable_remote_fails_the_read_and_the_push() {
    let repo = Repo::new("unreachable");
    let bare = repo.bare_origin();
    let head = rev(repo.branch("unit/u", "main", &[("a", Some("1"))]));
    let p = open(&repo);
    let base = p.read("main").unwrap().unwrap();
    let to = landing(&p, &base, &head);
    let aside = bare.path().with_extension("aside");
    std::fs::rename(bare.path(), &aside).unwrap();
    let read = p.read("main").unwrap_err().to_string();
    assert!(read.contains("fetching main from origin failed"), "{read}");
    let push = p.move_to("main", &base, &to).unwrap_err().to_string();
    assert!(push.contains("pushing main to origin failed"), "{push}");
    std::fs::rename(&aside, bare.path()).unwrap();
    assert_eq!(repo.rev("main"), base.as_str());
    assert_eq!(p.read("main").unwrap(), Some(base));
}

/// 133: a fetch from a remote whose path is not there fails as a refused
/// read naming the remote, the ref asked for and git's words unchanged, as
/// git prints them for the same fetch.
#[test]
fn a_fetch_from_a_remote_not_there_is_a_refused_read() {
    let repo = Repo::new("not-there");
    let bare = repo.bare_origin();
    let p = open(&repo);
    std::fs::rename(bare.path(), bare.path().with_extension("aside")).unwrap();
    let err = p.read("main").unwrap_err();
    let refused = read_refused(&err).expect("a refused read");
    let git = repo.git_raw(&[
        "fetch",
        "--quiet",
        "--no-tags",
        "--no-write-fetch-head",
        "origin",
        "+refs/heads/main:refs/remotes/origin/main",
    ]);
    assert!(!git.status.success());
    assert_eq!(
        refused,
        &ReadRefused {
            remote: "origin".into(),
            asked: "refs/heads/main".into(),
            said: String::from_utf8_lossy(&git.stderr).trim_end().into(),
            note: None,
        }
    );
    assert!(refused
        .said
        .contains("does not appear to be a git repository"));
    assert_eq!(
        err.to_string(),
        format!("fetching main from origin failed: {}", refused.said)
    );
}

/// A `pre-receive` hook at the bare remote `bare` running `script`.
fn pre_receive(bare: &std::path::Path, script: &str) {
    use std::os::unix::fs::PermissionsExt;
    let hook = bare.join("hooks/pre-receive");
    std::fs::create_dir_all(hook.parent().unwrap()).unwrap();
    std::fs::write(&hook, format!("#!/bin/sh\n{script}")).unwrap();
    std::fs::set_permissions(&hook, std::fs::Permissions::from_mode(0o755)).unwrap();
}

/// 152, rule core.5, record 0124 (design D10): a push the forge declines,
/// a ruleset's or push protection's, with the branch where the landing
/// expected it, reads as refused by the forge, with the forge's words
/// whole, and moves nothing; a session's branch it refuses names the
/// remote's reason, which git's own error leaves out (a forge refusing an
/// app's change to its workflows says so only there). The contract with
/// git's porcelain; how sluice reads each answer is
/// `pushed_refs::tests::a_refusal_for_the_ref_is_read_against_the_branch`.
#[test]
fn a_push_the_forge_declines_reads_as_refused_by_the_forge() {
    let repo = Repo::new("forge-declines");
    let bare = repo.bare_origin();
    pre_receive(
        bare.path(),
        "echo 'push declined due to repository rule violations' >&2\nexit 1\n",
    );
    let head = rev(repo.branch("unit/u", "main", &[("a", Some("1"))]));
    let p = open(&repo);
    let base = p.read("main").unwrap().unwrap();
    let err = p.push_branch(&head, "unit/u").unwrap_err().to_string();
    assert!(err.contains("pre-receive hook declined"), "{err}");
    let to = landing(&p, &base, &head);
    match p.move_to("main", &base, &to).unwrap() {
        Moved::Refused(words) => {
            assert!(
                words.contains("push declined due to repository rule violations"),
                "{words}"
            );
            assert!(words.contains("pre-receive hook declined"), "{words}");
        }
        other => panic!("{other:?}"),
    }
    assert_eq!(p.read("main").unwrap(), Some(base));
}

/// An identity whose remote is a fake HTTP server, with a token of its
/// own: `token`, then `token-1`, `token-2` and on as it is renewed. A
/// commit pushed as it names
/// `a fake <fake@identity.invalid>`, unless it cannot say who it is, as
/// `unnamed` says.
struct FakeIdentity {
    /// The URL it reaches every remote by; `None`, each remote's own.
    url: Option<String>,
    token: String,
    renewed: Cell<usize>,
    unnamed: Option<String>,
    /// The URL each credential was asked for, in order.
    asked: RefCell<Vec<String>>,
}

/// The author a commit pushed as [`FakeIdentity`] names.
fn fake_author() -> Author {
    Author {
        name: "a fake".into(),
        email: "fake@identity.invalid".into(),
    }
}

impl FakeIdentity {
    fn new(url: &str, token: &str) -> FakeIdentity {
        FakeIdentity {
            url: Some(url.into()),
            ..FakeIdentity::following(token)
        }
    }

    /// The identity that reaches each remote at its own address.
    fn following(token: &str) -> FakeIdentity {
        FakeIdentity {
            url: None,
            token: token.into(),
            renewed: Cell::new(0),
            unnamed: None,
            asked: RefCell::default(),
        }
    }

    /// The token it gives after `renewed` renewals.
    fn token(&self, renewed: usize) -> String {
        match renewed {
            0 => self.token.clone(),
            n => format!("{}-{n}", self.token),
        }
    }
}

impl Identity for FakeIdentity {
    fn name(&self) -> String {
        "a fake identity".into()
    }

    fn url(&self, remote_url: &str) -> Option<String> {
        Some(self.url.clone().unwrap_or_else(|| remote_url.into()))
    }

    fn credentials(&self, url: &str) -> anyhow::Result<Credentials> {
        if let Some(own) = &self.url {
            assert_eq!(url, own);
        }
        self.asked.borrow_mut().push(url.into());
        let n = self.renewed.get();
        Ok(Credentials {
            username: "x-fake".into(),
            password: self.token(n),
            about: format!("the fake's token number {n}"),
        })
    }

    /// Renewed in place of the token it gave last, which is the one the
    /// remote refused.
    fn renew(&self, url: &str, refused: &str) -> anyhow::Result<Credentials> {
        assert_eq!(refused, self.token(self.renewed.get()));
        self.renewed.set(self.renewed.get() + 1);
        self.credentials(url)
    }

    fn author(&self, url: &str) -> anyhow::Result<Author> {
        if let Some(own) = &self.url {
            assert_eq!(url, own);
        }
        match &self.unnamed {
            Some(why) => anyhow::bail!("{why}"),
            None => Ok(fake_author()),
        }
    }
}

/// The forge-identity spec's "Two hosts form one combination": a host that
/// pushes as an identity and one with the host's own credentials form one
/// combination as one commit, sluice's at the time 0 (record 0019 as
/// amended 2026-11-18; rules core.6, core.17, core.58).
#[test]
fn a_combination_is_one_commit_whatever_the_identity() {
    let repo = Repo::new("combination-one");
    let onto = rev(repo.rev("main"));
    let head = rev(repo.branch("unit/u", "main", &[("u", Some("1"))]));
    let bare = repo.bare_origin();
    let pushing_as = Repo::clone_of(bare.path(), "combination-as-identity");
    let pushing_own = Repo::clone_of(bare.path(), "combination-own");
    let formed = |p: &PushedRefs| {
        let Ok(sluice_seams::Formed::Revision(c)) = p.form(&onto, &head) else {
            panic!("formed no candidate");
        };
        c
    };
    let identity = Rc::new(FakeIdentity::following("tok"));
    let as_identity = formed(&as_identity(&pushing_as, &identity));
    let own = formed(&open(&pushing_own));
    assert_eq!(as_identity, own);
    let raw = pushing_as.git(&["cat-file", "-p", as_identity.as_str()]);
    assert!(
        raw.contains("\nauthor sluice <sluice@localhost> 0 +0000\n"),
        "{raw}"
    );
    assert!(
        raw.contains("\ncommitter sluice <sluice@localhost> 0 +0000\n"),
        "{raw}"
    );
}

/// The `Authorization` header git sends with the fake's `token`.
fn basic(token: &str) -> String {
    format!("Basic {}", base64(format!("x-fake:{token}").as_bytes()))
}

/// The `Authorization` headers the fake remote was sent, in order.
fn given(fake: &Fake) -> Vec<String> {
    fake.requests()
        .iter()
        .filter_map(|r| r.header("Authorization").map(String::from))
        .collect()
}

/// What git is answered with no credentials: a 401 asking for some.
fn ask() -> Answer {
    (
        401,
        vec![("WWW-Authenticate".into(), "Basic realm=\"fake\"".into())],
        String::new(),
    )
}

/// GitHub's answer to git with a token that may not read the repository.
fn not_found() -> Answer {
    (
        404,
        vec![("Content-Type".into(), "text/plain".into())],
        "Repository not found.\n".into(),
    )
}

/// The pushes the fake was sent, each its `Authorization` and its
/// commands, in order.
fn pushes(fake: &Fake) -> Vec<(String, Vec<(String, String, String)>)> {
    fake.requests()
        .iter()
        .filter(|r| is_push(r))
        .map(|r| (r.header("Authorization").unwrap_or("").into(), commands(r)))
        .collect()
}

/// The `Authorization` of each listing the fake gave a push, in order.
fn listed_for_push(fake: &Fake) -> Vec<String> {
    fake.requests()
        .iter()
        .filter(|r| lists_for_push(r))
        .filter_map(|r| r.header("Authorization").map(String::from))
        .collect()
}

/// A fake remote, answering each token as `answer` does for it; one that
/// gives none is asked for one.
fn remote(answer: impl Fn(&str, &Request) -> Answer + Send + Sync + 'static) -> Fake {
    Fake::start(move |r| match r.header("Authorization") {
        None => ask(),
        Some(a) => answer(a, r),
    })
}

/// The pushed refs of `repo` reached through `fake` as `identity`.
fn as_identity(repo: &Repo, identity: &Rc<FakeIdentity>) -> PushedRefs {
    PushedRefs::open_as(repo.dir(), "origin", Some(speaker(identity)), recorded()).unwrap()
}

/// `identity`, with the `sluice` git runs as its credential helper.
fn speaker(identity: &Rc<FakeIdentity>) -> (Rc<dyn Identity>, PathBuf) {
    (
        identity.clone() as Rc<dyn Identity>,
        PathBuf::from(env!("CARGO_BIN_EXE_sluice")),
    )
}

/// The `Authorization` of each token `identity` gave, in order: the first
/// and each made afresh since.
fn tokens(identity: &FakeIdentity) -> Vec<String> {
    (0..=identity.renewed.get())
        .map(|n| basic(&identity.token(n)))
        .collect()
}

/// What a refusal that stands says of every token `identity` gave.
fn refused_note(identity: &FakeIdentity) -> String {
    let each: Vec<String> = (0..=identity.renewed.get())
        .map(|n| format!("the fake's token number {n}"))
        .collect();
    format!("origin refused {}", each.join(", then "))
}

/// A command's retry policy whose pauses are skipped, as if taken.
fn recorded() -> Rc<retry::Policy> {
    Rc::new(retry::Policy::command().recording())
}

/// [`recorded`], each try given `limit`.
fn trying(limit: Duration) -> Rc<retry::Policy> {
    Rc::new(retry::Policy::command().recording().trying_for(limit))
}

fn base64(bytes: &[u8]) -> String {
    const A: &[u8] = b"ABCDEFGHIJKLMNOPQRSTUVWXYZabcdefghijklmnopqrstuvwxyz0123456789+/";
    let mut s = String::new();
    for c in bytes.chunks(3) {
        let n = (c[0] as u32) << 16
            | (*c.get(1).unwrap_or(&0) as u32) << 8
            | *c.get(2).unwrap_or(&0) as u32;
        for i in 0..4 {
            if i <= c.len() {
                s.push(A[(n >> (18 - 6 * i) & 63) as usize] as char);
            } else {
                s.push('=');
            }
        }
    }
    s
}

/// C.4: sluice's git calls get the identity's token through the helper
/// named on their own command line; nothing holds it afterwards, and git
/// run directly in a worktree gets nothing of sluice's.
#[test]
fn an_identity_reaches_only_sluices_git() {
    let repo = Repo::new("identity");
    let _bare = repo.bare_origin();
    // A remote that asks for credentials and refuses whatever it gets.
    let fake = Fake::start(|r| match r.header("Authorization") {
        Some(_) => (403, vec![], "refused\n".into()),
        None => ask(),
    });
    let token = format!("fake-token-{}", std::process::id());
    let url = format!("{}/o/r.git", fake.url());
    let identity = Rc::new(FakeIdentity::new(&url, &token));
    let p = as_identity(&repo, &identity);
    assert_eq!(p.identity().unwrap().as_deref(), Some("a fake identity"));
    assert!(p.read("main").is_err(), "the fake refuses every fetch");
    let basic = basic(&token);
    assert_eq!(
        given(&fake),
        tokens(&identity),
        "git gave the fake identity's credentials, then fresh ones"
    );

    let config = std::fs::read_to_string(repo.dir().join(".git/config")).unwrap();
    assert!(!config.contains(&token), "{config}");
    assert!(std::env::vars().all(|(_, v)| !v.contains(&token)));

    let worktree = repo.dir().join("agent");
    repo.git(&[
        "worktree",
        "add",
        "-q",
        "-b",
        "agent",
        worktree.to_str().unwrap(),
    ]);
    let before = fake.requests().len();
    let push = support::git_command()
        .current_dir(&worktree)
        .args(["push", &url, "HEAD:main"])
        .env_remove("GIT_DIR")
        .env_remove("GIT_WORK_TREE")
        .stdin(Stdio::null())
        .output()
        .unwrap();
    assert!(!push.status.success());
    let seen = fake.requests();
    assert!(seen.len() > before, "the agent's push reached the remote");
    for r in &seen[before..] {
        let auth = r.header("Authorization").unwrap_or("");
        assert_ne!(auth, basic, "an agent's push carried sluice's token");
    }
}

/// 134: a fetch refused on fresh credentials too, until the retry
/// policy's time is spent, fails with the remote's words and what each
/// refused credential was, in the order tried.
#[test]
fn a_refusal_that_stands_names_every_credential() {
    let repo = Repo::new("refused-twice");
    let _bare = repo.bare_origin();
    let fake = Fake::start(|r| match r.header("Authorization") {
        None => ask(),
        Some(_) => not_found(),
    });
    let token = format!("fake-token-{}", std::process::id());
    let url = format!("{}/o/r.git", fake.url());
    let identity = Rc::new(FakeIdentity::new(&url, &token));
    let p = as_identity(&repo, &identity);
    let read = p.read("main").unwrap_err();
    let err = format!("{read:#}");
    assert!(err.contains("Repository not found."), "{err}");
    let note = refused_note(&identity);
    assert!(err.contains(&note), "{err}");
    assert!(!err.contains(&token), "a report carries no token: {err}");
    assert_eq!(given(&fake), tokens(&identity), "a fresh token each try");
    assert!(identity.renewed.get() >= 2, "more than two tries");
    // 133: the note is sluice's, apart from what git said.
    let refused = read_refused(&read).expect("a refused read");
    assert_eq!(refused.asked, "refs/heads/main");
    assert!(
        refused.said.contains("Repository not found."),
        "{refused:?}"
    );
    assert!(!refused.said.contains("refused the fake's"), "{refused:?}");
    assert_eq!(refused.note.as_deref(), Some(note.as_str()));
}

/// 134, C.5: a session's branch the remote refuses on the identity's first
/// token, as GitHub refuses one it has just given, is pushed once more on
/// a fresh one.
#[test]
fn a_push_refused_on_its_token_is_made_once_more() {
    let repo = Repo::new("push-renewed");
    let _bare = repo.bare_origin();
    let base = repo.rev("main");
    let head = repo.branch("unit/u", "main", &[("a", Some("1"))]);
    let first = basic("fake-token");
    let fake = {
        let first = first.clone();
        remote(move |a, r| match a == first {
            true => not_found(),
            false => takes(r, &[("refs/heads/main", &base)]),
        })
    };
    let url = format!("{}/o/r.git", fake.url());
    let identity = Rc::new(FakeIdentity::new(&url, "fake-token"));
    let p = as_identity(&repo, &identity);
    p.push_branch(&rev(head.clone()), "unit/u").unwrap();
    let fresh = basic(&identity.token(1));
    assert_eq!(given(&fake), [first, fresh.clone(), fresh.clone()]);
    let zero = "0".repeat(40);
    assert_eq!(
        pushes(&fake),
        [(fresh, vec![(zero, head, "refs/heads/unit/u".into())])]
    );
    assert_eq!(identity.renewed.get(), 1);
}

/// GitHub's answer to a credential that may not write the repository, as
/// it answered the job's own token in boomdrivedev/sluice-actions-trial.
fn denied() -> Answer {
    (
        403,
        vec![("Content-Type".into(), "text/plain".into())],
        "Permission to o/r.git denied to github-actions[bot].\n".into(),
    )
}

/// Record 0019 as amended 2026-11-18 (boomdrivedev/sluice-actions-trial,
/// sluice 0.97.4: the sign job's `sluice job record` sent the job's own
/// token, which `actions/checkout` stores as a header for the forge's
/// address, and the App's token was blamed five times): a call as the
/// identity sends no header git's configuration holds for the remote's
/// address, and the push is the identity's.
#[test]
fn a_header_gits_configuration_holds_is_never_sent_as_the_identity() {
    let repo = Repo::new("stored-header");
    let _bare = repo.bare_origin();
    let base = repo.rev("main");
    let head = repo.branch("unit/u", "main", &[("a", Some("1"))]);
    let jobs = format!("Basic {}", base64(b"x-access-token:the-jobs-token"));
    let fake = {
        let jobs = jobs.clone();
        remote(move |a, r| match a == jobs {
            true => denied(),
            false => takes(r, &[("refs/heads/main", &base)]),
        })
    };
    let at = format!("{}/", fake.url());
    repo.git(&[
        "config",
        &format!("http.{at}.extraheader"),
        &format!("AUTHORIZATION: {jobs}"),
    ]);
    let identity = Rc::new(FakeIdentity::new(&format!("{at}o/r.git"), "fake-token"));
    let p = as_identity(&repo, &identity);
    p.push_branch(&rev(head.clone()), "unit/u").unwrap();
    let ours = basic("fake-token");
    assert!(
        given(&fake).iter().all(|a| *a == ours),
        "git sent {:?}",
        given(&fake)
    );
    let zero = "0".repeat(40);
    assert_eq!(
        pushes(&fake),
        [(ours, vec![(zero, head, "refs/heads/unit/u".into())])]
    );
    assert_eq!(identity.renewed.get(), 0);
}

/// 134, record 0019 as amended 2026-11-18: a push the remote refused on a
/// credential git sent of its own, never asking sluice for the
/// identity's, is the remote's answer: made once, its failure in the
/// remote's words, naming what git sent and never the identity's token as
/// refused, and no token bought afresh, since git would send the same.
/// Here the host's configuration rewrites the remote's address, to one
/// carrying a token or to one it stores a header for.
#[test]
fn a_credential_git_sends_of_its_own_is_named_and_never_blamed_on_the_identity() {
    for (n, stored) in ["a token in the address", "a header for the address"]
        .into_iter()
        .enumerate()
    {
        let repo = Repo::new(&format!("own-credential-{n}"));
        let _bare = repo.bare_origin();
        let fake = remote(|_, _| denied());
        let at = format!("{}/", fake.url());
        let (sent, named) = match n {
            0 => {
                let carrying = at.replace("://", "://job:the-jobs-token@");
                repo.git(&["config", &format!("url.{carrying}.insteadOf"), &at]);
                (
                    base64(b"job:the-jobs-token"),
                    "the user name \"job\" and the password in the address git reached it by"
                        .to_string(),
                )
            }
            _ => {
                let elsewhere = format!("{at}mirror/");
                let jobs = base64(b"x-access-token:the-jobs-token");
                repo.git(&["config", &format!("url.{elsewhere}.insteadOf"), &at]);
                repo.git(&[
                    "config",
                    &format!("http.{elsewhere}.extraheader"),
                    &format!("AUTHORIZATION: Basic {jobs}"),
                ]);
                (
                    jobs,
                    format!("the header git's configuration stores for {elsewhere}o/r.git"),
                )
            }
        };
        let identity = Rc::new(FakeIdentity::new(&format!("{at}o/r.git"), "fake-token"));
        let p = as_identity(&repo, &identity);
        let head = rev(repo.rev("HEAD"));
        let err = format!("{:#}", p.push_branch(&head, "agent").unwrap_err());
        assert!(
            err.contains("Permission to o/r.git denied to github-actions[bot]."),
            "{stored}: {err}"
        );
        assert!(
            err.ends_with(&format!(
                "origin refused {named}, which git sent in place of a fake identity's \
                 credentials, never asking sluice for them"
            )),
            "{stored}: {err}"
        );
        assert!(!err.contains("the fake's token"), "{stored}: {err}");
        assert!(!err.contains("the-jobs-token"), "{stored}: {err}");
        assert_eq!(
            given(&fake),
            [format!("Basic {sent}")],
            "{stored}: one push, on git's own credential"
        );
        assert_eq!(
            identity.renewed.get(),
            0,
            "{stored}: no token bought afresh"
        );
    }
}

/// 134, 24, 45: a push the remote answered at the ref is the move refused
/// and made once, whatever the remote said besides: with the branch where
/// the move expected it, refused by the forge in its words whole (152,
/// rule core.5, record 0124); so is one whose lease git found stale.
#[test]
fn a_push_refused_at_the_ref_is_made_once() {
    let repo = Repo::new("refused-at-the-ref");
    let _bare = repo.bare_origin();
    let base = repo.rev("main");
    let head = rev(repo.branch("unit/u", "main", &[("a", Some("1"))]));
    let moved = repo.branch("other", "main", &[("b", Some("2"))]);
    let local = open(&repo);
    let to = landing(&local, &rev(base.clone()), &head);

    let fake = {
        let base = base.clone();
        remote(move |_, r| match is_push(r) {
            true => report(
                &["ng refs/heads/main protected branch hook declined".into()],
                Some("error: 403 Forbidden: refs/heads/main is protected"),
            ),
            false => takes(r, &[("refs/heads/main", &base)]),
        })
    };
    let url = format!("{}/o/r.git", fake.url());
    let identity = Rc::new(FakeIdentity::new(&url, "fake-token"));
    let p = as_identity(&repo, &identity);
    let words = match p.move_to("main", &rev(base.clone()), &to).unwrap() {
        Moved::Refused(words) => words,
        other => panic!("{other:?}"),
    };
    assert!(words.contains("protected branch hook declined"), "{words}");
    assert!(words.contains("error: 403 Forbidden"), "{words}");
    assert_eq!(pushes(&fake).len(), 1, "one push: {words}");
    assert_eq!(identity.renewed.get(), 0);

    let fake = {
        let moved = moved.clone();
        remote(move |_, r| takes(r, &[("refs/heads/main", &moved)]))
    };
    let url = format!("{}/o/r.git", fake.url());
    let identity = Rc::new(FakeIdentity::new(&url, "fake-token"));
    let p = as_identity(&repo, &identity);
    assert_eq!(
        p.move_to("main", &rev(base), &to).unwrap(),
        Moved::Elsewhere(Some(rev(moved)))
    );
    assert_eq!(listed_for_push(&fake), [basic("fake-token")], "one push");
    assert!(pushes(&fake).is_empty(), "git found the lease stale");
    assert_eq!(identity.renewed.get(), 0);
}

/// sluice runs unattended: a push to a remote that wants a credential the
/// host cannot give fails at once with an error, never a prompt or a wait.
#[test]
fn a_push_with_no_credential_fails_rather_than_waits() {
    let repo = Repo::new("no-credential");
    let fake = Fake::start(|_| {
        (
            401,
            vec![("WWW-Authenticate".into(), "Basic realm=\"fake\"".into())],
            String::new(),
        )
    });
    repo.git(&[
        "remote",
        "add",
        "origin",
        &format!("{}/o/r.git", fake.url()),
    ]);
    let head = rev(repo.rev("main"));
    let dir = repo.dir().to_path_buf();
    let (tx, rx) = std::sync::mpsc::channel();
    std::thread::spawn(move || {
        let p = PushedRefs::open_as(&dir, "origin", None, recorded()).unwrap();
        let read = p.read("main").map_err(|e| e.to_string());
        let push = p.move_to("main", &head, &head).map_err(|e| e.to_string());
        let _ = tx.send((read, push));
    });
    let (read, push) = rx
        .recv_timeout(std::time::Duration::from_secs(60))
        .expect("git waited instead of failing");
    let read = read.unwrap_err();
    assert!(read.contains("fetching main from origin failed"), "{read}");
    let push = push.unwrap_err();
    assert!(push.contains("pushing main to origin failed"), "{push}");
}

/// 134: a fetch whose request for the remote's refs is answered 503 is
/// tried again on the same token, and reads once the remote answers.
#[test]
fn a_fetch_answered_503_twice_reads_on_the_third() {
    let repo = Repo::new("fetch-503");
    let _bare = repo.bare_origin();
    let fetches = Count::default();
    let fake = {
        let fetches = fetches.clone();
        remote(move |_, _| match fetches.take() {
            0 | 1 => unavailable(),
            _ => empty_repository(),
        })
    };
    let url = format!("{}/o/r.git", fake.url());
    let identity = Rc::new(FakeIdentity::new(&url, "fake-token"));
    let p = as_identity(&repo, &identity);
    assert_eq!(p.read("main").unwrap(), None, "the third fetch reads");
    assert_eq!(given(&fake), vec![basic("fake-token"); 3]);
    assert_eq!(identity.renewed.get(), 0, "a 503 buys no token");
}
