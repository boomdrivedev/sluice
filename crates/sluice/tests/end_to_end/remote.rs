//! See the module's line in `main.rs`. The branches and refs on a remote
//! against real git: a bare repository on this host is the remote, which
//! git leases, refuses and fetches against as it does a forge's, and a
//! fake forge over HTTP answers as GitHub does where git's words for an
//! answer matter. The check-tools tier: run with `--features tools`.

#![cfg(feature = "tools")]

use std::io::{BufRead, BufReader, Read};
use std::net::{TcpListener, TcpStream};
use std::path::{Path, PathBuf};
use std::process::Stdio;
use std::sync::{Arc, Mutex};
use std::time::Duration;

use sluice::identity::{Author, Credentials, Identity};
use sluice::profiles::branch_git::BranchGit;
use sluice::profiles::branches::Branches;
use sluice::profiles::pushed_refs::{Call, Git, PushedRefs, Reach, Transport, Tried};
use sluice::profiles::repository_address::Way;
use sluice::retry;
use sluice_seams::Rev;
use sluice_store::Git as _;

use crate::support::fake_http::{is_push, json, takes, unavailable, Fake};
use crate::support::http::Answer;
use crate::support::{git_command, OnDisk, Repo};

/// One try of `call` from `repo` to `remote`, by real git run through the
/// kit's children, given `limit`.
fn git_within(repo: &Repo, remote: &str, call: Call<'_>, limit: Duration) -> Tried {
    git_through(repo.programs().clone(), repo, remote, call, limit)
}

/// [`git_within`], its git run through `programs`.
fn git_through(
    programs: sluice::programs::Programs,
    repo: &Repo,
    remote: &str,
    call: Call<'_>,
    limit: Duration,
) -> Tried {
    let git_dir = repo.dir().join(".git");
    let way = Git(repo.programs().clone());
    let settings = way.settings(&git_dir).unwrap();
    let url = (remote != "origin").then_some(remote);
    let to = Way::of(&settings, "origin", call.does(), url).unwrap();
    let reach = Reach {
        git_dir: &git_dir,
        common_dir: &git_dir,
        remote,
        way: &to,
        speaker: None,
        held: None,
        limit,
    };
    Git(programs).call(&reach, &call).unwrap()
}

/// One try of `call` from `repo` to its `origin`, by real git.
fn git(repo: &Repo, call: Call<'_>) -> Tried {
    git_within(repo, "origin", call, Duration::from_secs(600))
}

fn said(t: &Tried) -> (String, String) {
    (
        String::from_utf8_lossy(&t.out.stdout).into_owned(),
        String::from_utf8_lossy(&t.out.stderr).into_owned(),
    )
}

/// The revision the bare remote's ref `name` holds, or `None`, read by
/// git through the kit of `repo`.
fn on(repo: &Repo, bare: &Path, name: &str) -> Option<String> {
    let mut c = git_command(repo.kit());
    c.arg("--git-dir")
        .arg(bare)
        .args(["rev-parse", "--verify", "-q", name]);
    let out = repo.programs().output("git", c).unwrap();
    out.status
        .success()
        .then(|| String::from_utf8_lossy(&out.stdout).trim().to_string())
}

/// The revision `repo`'s ref `name` holds, or `None`.
fn held(repo: &Repo, name: &str) -> Option<String> {
    let out = repo.git_raw(&["rev-parse", "--verify", "-q", name]);
    out.status
        .success()
        .then(|| String::from_utf8_lossy(&out.stdout).trim().to_string())
}

/// A `pre-receive` hook at the bare remote `bare` running `script`.
fn pre_receive(bare: &Path, script: &str) {
    use std::os::unix::fs::PermissionsExt;
    let hook = bare.join("hooks/pre-receive");
    std::fs::create_dir_all(hook.parent().unwrap()).unwrap();
    std::fs::write(&hook, format!("#!/bin/sh\n{script}")).unwrap();
    std::fs::set_permissions(&hook, std::fs::Permissions::from_mode(0o755)).unwrap();
}

/// GitHub's answer to git with a token that may not read the repository.
fn not_found() -> Answer {
    (
        404,
        vec![("Content-Type".into(), "text/plain".into())],
        "Repository not found.\n".into(),
    )
}

/// What git is answered with no credentials: a 401 asking for some.
fn ask() -> Answer {
    (
        401,
        vec![("WWW-Authenticate".into(), "Basic realm=\"fake\"".into())],
        String::new(),
    )
}

/// A remote that takes each connection, reads its request and never
/// answers, holding the connection open from its side, as a server
/// stalled mid-call does.
struct Silent {
    url: String,
    held: Arc<Mutex<Vec<TcpStream>>>,
}

impl Silent {
    fn start() -> Silent {
        let listener = TcpListener::bind("127.0.0.1:0").unwrap();
        let url = format!("http://{}/o/r.git", listener.local_addr().unwrap());
        let held = Arc::new(Mutex::new(Vec::new()));
        let kept = held.clone();
        std::thread::spawn(move || {
            for stream in listener.incoming() {
                let Ok(stream) = stream else { continue };
                let mut lines = BufReader::new(&stream);
                let mut line = String::new();
                while lines.read_line(&mut line).is_ok_and(|n| n > 2) {
                    line.clear();
                }
                kept.lock().unwrap().push(stream);
            }
        });
        Silent { url, held }
    }

    /// Until the client has closed each connection it opened: a read of
    /// each that ends at the connection's end.
    fn let_go(&self) -> usize {
        let held = self.held.lock().unwrap();
        for mut stream in held.iter() {
            let mut rest = Vec::new();
            let _ = stream.read_to_end(&mut rest);
        }
        held.len()
    }
}

/// The way to a remote's contract with real git: each call's answer as the
/// profile reads it and as the units' fake way gives it. A fetch brings
/// each ref a refspec names, exact or a pattern, with its objects, prunes a
/// pattern's destination of what the remote lost, and fetches nothing where
/// an exact ref is not there, saying `couldn't find remote ref`; it brings
/// a commit asked for by its id, and fetches nothing where the remote does
/// not hold it, saying `not our ref`. A leased push makes a ref and moves
/// it; one whose lease is stale is `[rejected] (stale info)` at its ref; a
/// removal is done whether the remote holds the ref or not; one a hook
/// declines is `[remote rejected]` with the hook's words. A listing names
/// each ref a pattern matches across `/`. A remote not there is git's words
/// for every call. Over HTTP, a forge's 404, 503 and a credential asked for
/// that the host cannot give are git's words the profile reads, with no
/// prompt; and a try whose remote never answers ends at its limit with
/// every process it started.
#[test]
fn the_pushed_refs_against_real_git() {
    crate::support::in_kit(|kit| {
        let a = Repo::new(&kit, "transport-a");
        let bare = a.bare_origin();
        let base = a.rev("main");
        let b = Repo::clone_of(&kit, &bare, "transport-b");
        let moved = b.push_change("b", "2\n");

        // A fetch brings each ref its refspecs name, with its objects.
        let t = git(
            &a,
            Call::Fetch {
                refspecs: &[
                    "+refs/heads/main:refs/remotes/origin/main",
                    "+refs/heads/*:refs/sluice-fetched/origin/heads/*",
                ],
                prune: false,
            },
        );
        assert!(t.out.status.success(), "{:?}", said(&t));
        assert_eq!(held(&a, "refs/remotes/origin/main"), Some(moved.clone()));
        assert_eq!(
            held(&a, "refs/sluice-fetched/origin/heads/main"),
            Some(moved.clone())
        );
        a.git(&["cat-file", "-e", &format!("{moved}^{{commit}}")]);

        // Pruned, a pattern's destination loses what the remote does not hold.
        a.git(&["update-ref", "refs/sluice-fetched/origin/heads/gone", &base]);
        let t = git(
            &a,
            Call::Fetch {
                refspecs: &["+refs/heads/*:refs/sluice-fetched/origin/heads/*"],
                prune: true,
            },
        );
        assert!(t.out.status.success(), "{:?}", said(&t));
        assert_eq!(held(&a, "refs/sluice-fetched/origin/heads/gone"), None);

        // An exact ref the remote lacks: nothing of the fetch is written.
        let t = git(
            &a,
            Call::Fetch {
                refspecs: &[
                    "+refs/heads/main:refs/x/main",
                    "+refs/heads/none:refs/x/none",
                ],
                prune: false,
            },
        );
        assert!(!t.out.status.success());
        assert!(
            said(&t)
                .1
                .contains("couldn't find remote ref refs/heads/none"),
            "{:?}",
            said(&t)
        );
        assert_eq!(held(&a, "refs/x/main"), None);

        // A commit fetched by its id, which no ref the fetch names holds,
        // is written to its ref with its objects; one the remote does not
        // hold fetches nothing, in upload-pack's words.
        let aside = b.branch("unit/aside", "main", &[("aside", Some("3\n"))]);
        b.git(&["push", "-q", "origin", "unit/aside"]);
        let by_id = |rev: &str, dst: &str| {
            let refspec = format!("+{rev}:{dst}");
            git(
                &a,
                Call::Fetch {
                    refspecs: &[&refspec],
                    prune: false,
                },
            )
        };
        let t = by_id(&aside, "refs/x/aside");
        assert!(t.out.status.success(), "{:?}", said(&t));
        assert_eq!(held(&a, "refs/x/aside"), Some(aside.clone()));
        a.git(&["cat-file", "-e", &format!("{aside}^{{commit}}")]);
        let none = "0123456789abcdef0123456789abcdef01234567";
        let t = by_id(none, "refs/x/none");
        assert!(!t.out.status.success());
        assert!(
            said(&t)
                .1
                .contains(&format!("upload-pack: not our ref {none}")),
            "{:?}",
            said(&t)
        );
        assert_eq!(held(&a, "refs/x/none"), None);

        // A leased push makes a ref the remote lacks, and moves it from what
        // it holds; a stale lease is refused at the ref, which stays.
        let lead = "refs/sluice/lead/main";
        let push = |rev: &str, name: &str, lease: Option<(&str, &str)>| {
            let refspec = format!("{rev}:{name}");
            git(
                &a,
                Call::Push {
                    refspec: &refspec,
                    lease,
                },
            )
        };
        let t = push(&base, lead, Some((lead, "")));
        assert!(t.out.status.success(), "{:?}", said(&t));
        assert_eq!(on(&a, &bare, lead), Some(base.clone()));
        let t = push(&moved, lead, Some((lead, "")));
        assert_eq!(t.out.status.code(), Some(1));
        let (out, _) = said(&t);
        assert!(
            out.lines().any(|l| l.starts_with("!\t")
                && l.contains(&format!(":{lead}\t"))
                && l.contains("[rejected] (stale info)")),
            "{out}"
        );
        assert_eq!(on(&a, &bare, lead), Some(base.clone()));
        let t = push(&moved, lead, Some((lead, &base)));
        assert!(t.out.status.success(), "{:?}", said(&t));
        assert_eq!(on(&a, &bare, lead), Some(moved.clone()));

        // Forced with no lease, a push sets the ref whatever it held.
        let t = push(&format!("+{base}"), lead, None);
        assert!(t.out.status.success(), "{:?}", said(&t));
        assert_eq!(on(&a, &bare, lead), Some(base.clone()));

        // A listing names each ref a pattern matches, `*` across `/`.
        let nested = "refs/sluice/lead/bolt/x";
        assert!(push(&moved, nested, None).out.status.success());
        let t = git(
            &a,
            Call::List {
                patterns: &["refs/sluice/lead/*"],
            },
        );
        assert!(t.out.status.success(), "{:?}", said(&t));
        assert_eq!(said(&t).0, format!("{moved}\t{nested}\n{base}\t{lead}\n"));

        // A removal is done whether the remote holds the ref or not.
        for _ in 0..2 {
            let t = push("", nested, None);
            assert!(t.out.status.success(), "{:?}", said(&t));
            assert!(said(&t).0.contains("[deleted]"), "{:?}", said(&t));
            assert_eq!(on(&a, &bare, nested), None);
        }

        // A push the remote's hook declines is refused at its ref, with the
        // hook's words beside git's.
        pre_receive(
            bare.as_path(),
            "echo 'push declined due to repository rule violations' >&2\nexit 1\n",
        );
        let t = push(&moved, lead, Some((lead, &base)));
        std::fs::remove_file(bare.as_path().join("hooks/pre-receive")).unwrap();
        let (out, err) = said(&t);
        assert!(!t.out.status.success());
        assert!(
            out.lines().any(|l| l.starts_with("!\t")
                && l.contains("[remote rejected] (pre-receive hook declined)")),
            "{out}"
        );
        assert!(
            err.contains("push declined due to repository rule violations"),
            "{err}"
        );
        assert_eq!(on(&a, &bare, lead), Some(base.clone()));

        // A remote whose address holds no repository: git's words, each call.
        let aside = bare.as_path().with_extension("aside");
        std::fs::rename(bare.as_path(), &aside).unwrap();
        let words = format!(
            "fatal: '{}' does not appear to be a git repository",
            bare.as_path().display()
        );
        let refused = [
            git(
                &a,
                Call::Fetch {
                    refspecs: &["+refs/heads/main:refs/remotes/origin/main"],
                    prune: false,
                },
            ),
            push(&moved, lead, None),
            git(
                &a,
                Call::List {
                    patterns: &["refs/sluice/lead/*"],
                },
            ),
        ];
        std::fs::rename(&aside, bare.as_path()).unwrap();
        for t in refused {
            assert_eq!(t.out.status.code(), Some(128));
            assert!(said(&t).1.starts_with(&words), "{:?}", said(&t));
        }

        // Over HTTP: git's words for a forge's 404 and its 503, which the
        // profile reads as a credential refused and as a remote unable to
        // answer, and for a credential asked for that the host cannot give,
        // failing with no prompt.
        let fetch = Call::Fetch {
            refspecs: &["+refs/heads/main:refs/remotes/forge/main"],
            prune: false,
        };
        for (answer, words) in [
            (not_found as fn() -> Answer, "not found"),
            (unavailable, "The requested URL returned error: 503"),
            (ask, "could not read Username"),
        ] {
            let forge = Fake::start(move |_| answer());
            let url = format!("{}/o/r.git", forge.url());
            let t = git_within(&a, &url, fetch, Duration::from_secs(600));
            assert!(!t.out.status.success());
            assert!(said(&t).1.contains(words), "{words}: {:?}", said(&t));
        }

        // A try whose remote never answers ends at its limit, stopped, with
        // the helper git ran for it.
        // Its git runs through a `Direct` on the kit's state folder, which
        // ends a child at its limit as the kit's children do: the kit fails
        // a test whose child of its own runs to its limit, and this one's
        // must.
        let silent = Silent::start();
        let direct = weir_resident::children::Direct::new(kit.state()).unwrap();
        let supervisors = std::sync::Arc::new(sluice::runs::DirectSupervisors::new(kit.state()));
        let direct =
            sluice::programs::Programs::new(std::sync::Arc::new(direct), None, supervisors);
        let t = git_through(direct, &a, &silent.url, fetch, Duration::from_millis(300));
        assert!(t.stopped, "{:?}", said(&t));
        assert!(silent.let_go() > 0, "git reached the remote");
    });
}

/// The work of a branch on a remote, against real git
/// (`a-head-and-a-candidate-are-fetchable-by-every-host-that-can-act-on-them@31f5f6683fe2`):
/// an act's ask is one fetch that brings the branch, the work another host
/// submitted and the combinations formed on it, each a sound object on the
/// remote; the highest landing is read from the branch as fetched; a head
/// and a combination are pushed once, whichever host has them, and removed
/// once, also where another host removed them first; and once the remote
/// lost the branch, the ask still answers and prunes its tracking ref.
#[test]
fn the_work_of_a_branch_on_a_remote_against_real_git() {
    crate::support::in_kit(|kit| {
        let a = Repo::new(&kit, "work-a");
        a.write(".config/sluice.toml", ON_ORIGIN);
        a.git(&["add", "-A"]);
        a.git(&["commit", "-q", "-m", "keep main on origin"]);
        let bare = a.bare_origin();
        let b = Repo::clone_of(&kit, &bare, "work-b");
        let (ga, gb) = (host(&a), host(&b));
        assert_eq!(ga.remote("main").unwrap().as_deref(), Some("origin"));
        assert_eq!(ga.highest_landing("main").unwrap(), None);

        b.write("landed", "by b\n");
        b.git(&["add", "-A"]);
        let message = "chore(land): #7 a unit\n\nSluice-Submission: 7\n";
        b.git(&["commit", "-q", "-m", message]);
        b.git(&["push", "-q", "origin", "HEAD:main"]);
        let moved = b.rev("HEAD");
        let head = b.branch("unit/b", "main", &[("work", Some("b's\n"))]);
        gb.publish_head("main", &Rev::new(head.clone())).unwrap();
        let combination = b.branch("combined", "main", &[("both", Some("1 and 2\n"))]);
        gb.publish_candidate("main", "c1", &Rev::new(combination.clone()))
            .unwrap();
        let mut fsck = git_command(&kit);
        fsck.arg("--git-dir")
            .arg(bare.as_path())
            .args(["fsck", "--strict", "--no-dangling"]);
        let checked = a.programs().output("git", fsck).unwrap();
        assert!(checked.status.success(), "{checked:?}");

        let fetches = count_fetches(&a);
        ga.fetch_work("main").unwrap();
        let fetched = std::fs::read_to_string(&fetches).unwrap();
        assert_eq!(fetched.lines().count(), 1, "one fetch: {fetched}");
        assert_eq!(held(&a, "refs/remotes/origin/main"), Some(moved));
        for rev in [&head, &combination] {
            a.git(&["cat-file", "-e", &format!("{rev}^{{commit}}")]);
        }
        assert_eq!(ga.highest_landing("main").unwrap(), Some(7));

        // What the ask found is pushed no more, and what one host removed
        // the other, whose copy still holds it, removes without a failure.
        let of_head = format!("refs/sluice/heads/{head}");
        let of_combination = "refs/sluice/combinations/main/c1";
        assert_eq!(on(&a, &bare, &of_head), Some(head.clone()));
        assert_eq!(on(&a, &bare, of_combination), Some(combination));
        pre_receive(bare.as_path(), "exit 1\n");
        ga.publish_head("main", &Rev::new(head.clone())).unwrap();
        std::fs::remove_file(bare.as_path().join("hooks/pre-receive")).unwrap();
        for git in [&ga, &gb] {
            git.unpublish_head("main", &Rev::new(head.clone())).unwrap();
            git.unpublish_candidate("main", "c1").unwrap();
            assert_eq!(on(&a, &bare, &of_head), None);
            assert_eq!(on(&a, &bare, of_combination), None);
        }
        for repo in [&a, &b] {
            let copy = format!("refs/sluice-fetched/origin/heads/{head}");
            assert_eq!(held(repo, &copy), None);
        }

        let mut gone = git_command(&kit);
        gone.arg("--git-dir")
            .arg(bare.as_path())
            .args(["update-ref", "-d", "refs/heads/main"]);
        assert!(a.programs().output("git", gone).unwrap().status.success());
        // Past the floor, within which an ask gets the last call's answer.
        tokio::runtime::Handle::current()
            .block_on(tokio::time::advance(std::time::Duration::from_secs(11)));
        ga.fetch_work("main").unwrap();
        assert_eq!(ga.stale("main"), None);
        assert_eq!(held(&a, "refs/remotes/origin/main"), None);
    });
}

/// A command's retry policy whose pauses are skipped, as if taken.
fn recorded() -> Arc<retry::Policy> {
    Arc::new(retry::Policy::command().recording())
}

/// The Git side of `repo`'s branches, on the host's own credentials, of a
/// host that signs nothing and reads no bundle.
fn host(repo: &Repo) -> BranchGit {
    let programs = repo.programs().clone();
    let branches = Branches::open_as(repo.dir(), None, recorded(), programs).unwrap();
    let common = repo.dir().join(".git");
    BranchGit::new(&common, branches, None)
}

/// Count each fetch `repo` makes from `origin` in a file, one line a
/// fetch: git runs this in place of `git upload-pack` on the remote.
fn count_fetches(repo: &Repo) -> PathBuf {
    use std::os::unix::fs::PermissionsExt;
    let log = repo.dir().join(".git/fetches.log");
    let pack = repo.dir().join(".git/upload-pack");
    std::fs::write(
        &pack,
        format!(
            "#!/bin/sh\necho fetch >> '{}'\nexec git upload-pack \"$@\"\n",
            log.display()
        ),
    )
    .unwrap();
    std::fs::set_permissions(&pack, std::fs::Permissions::from_mode(0o755)).unwrap();
    repo.git(&["config", "remote.origin.uploadpack", pack.to_str().unwrap()]);
    log
}

/// An identity whose remote is a fake forge over HTTP, with a token of its
/// own: `token`, then `token-1`, `token-2` and on as it is renewed. A
/// commit pushed as it names `a fake <fake@identity.invalid>`.
struct FakeIdentity {
    url: String,
    token: String,
    renewed: std::sync::atomic::AtomicUsize,
}

impl FakeIdentity {
    fn new(url: &str, token: &str) -> FakeIdentity {
        FakeIdentity {
            url: url.into(),
            token: token.into(),
            renewed: std::sync::atomic::AtomicUsize::new(0),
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

    fn url(&self, _remote_url: &str) -> Option<String> {
        Some(self.url.clone())
    }

    fn credentials(&self, url: &str) -> anyhow::Result<Credentials> {
        assert_eq!(url, self.url);
        let n = self.renewed.load(std::sync::atomic::Ordering::SeqCst);
        Ok(Credentials {
            username: "x-fake".into(),
            password: self.token(n),
            about: format!("the fake's token number {n}"),
        })
    }

    fn renew(&self, url: &str, refused: &str) -> anyhow::Result<Credentials> {
        assert_eq!(
            refused,
            self.token(self.renewed.load(std::sync::atomic::Ordering::SeqCst))
        );
        self.renewed
            .fetch_add(1, std::sync::atomic::Ordering::SeqCst);
        self.credentials(url)
    }

    fn author(&self, _url: &str) -> anyhow::Result<Author> {
        Ok(Author {
            name: "a fake".into(),
            email: "fake@identity.invalid".into(),
        })
    }
}

/// The pushed refs of `repo`'s `origin`, reached as `identity`, git
/// running the `sluice` under test as its credential helper.
fn as_identity(repo: &Repo, identity: &Arc<FakeIdentity>) -> PushedRefs {
    let speaker = (
        identity.clone() as Arc<dyn Identity>,
        PathBuf::from(env!("CARGO_BIN_EXE_sluice")),
    );
    PushedRefs::open_as(
        repo.dir(),
        "origin",
        Some(speaker),
        recorded(),
        repo.programs().clone(),
    )
    .unwrap()
}

/// The `Authorization` header git sends with the fake's `token`.
fn basic(user: &str, token: &str) -> String {
    use base64::Engine as _;
    let pair = format!("{user}:{token}");
    format!(
        "Basic {}",
        base64::engine::general_purpose::STANDARD.encode(pair)
    )
}

/// The `Authorization` headers the fake forge was sent, in order.
fn given(forge: &Fake) -> Vec<String> {
    forge
        .requests()
        .iter()
        .filter_map(|r| r.header("Authorization").map(String::from))
        .collect()
}

/// A fake forge, answering each token as `answer` does for it; a request
/// with none is asked for one.
fn forge(
    answer: impl Fn(&str, &crate::support::http::Request) -> Answer + Send + Sync + 'static,
) -> Fake {
    Fake::start(move |r| match r.header("Authorization") {
        None => ask(),
        Some(a) => answer(a, r),
    })
}

/// GitHub's answer to a credential that may not write the repository.
fn denied() -> Answer {
    (
        403,
        vec![("Content-Type".into(), "text/plain".into())],
        "Permission to o/r.git denied to github-actions[bot].\n".into(),
    )
}

/// `sluice credential`, git's credential helper for sluice's identity,
/// against real git: git asks the helper its command line names for each
/// call's credentials, and for fresh ones once the forge refused them;
/// nothing of sluice's is stored, and a session's own git reaches the forge
/// with none of it. A header git's configuration stores for the forge's
/// address is never sent as the identity. Where the host's configuration
/// rewrites the address to one that carries a credential, or to one it
/// stores a header for, git sends that and never asks the helper, and
/// sluice names it by where git found it, never blaming the identity.
#[test]
fn sluices_credential_helper_against_real_git() {
    crate::support::in_kit(|kit| {
        let repo = Repo::new(&kit, "credential");
        let _bare = repo.bare_origin();
        let base = repo.rev("main");

        // git asks sluice's helper, and again for a fresh token once refused.
        let refuses = forge(|_, _| (403, vec![], "refused\n".into()));
        let url = format!("{}/o/r.git", refuses.url());
        let token = format!("fake-token-{}", std::process::id());
        let identity = Arc::new(FakeIdentity::new(&url, &token));
        let p = as_identity(&repo, &identity);
        assert_eq!(p.identity().unwrap().as_deref(), Some("a fake identity"));
        assert!(sluice_seams::Branch::fetch(&p, "main").is_err());
        let tokens: Vec<String> = (0..=identity.renewed.load(std::sync::atomic::Ordering::SeqCst))
            .map(|n| basic("x-fake", &identity.token(n)))
            .collect();
        assert!(tokens.len() > 1, "a fresh token was asked for");
        assert_eq!(given(&refuses), tokens, "the helper's tokens, in order");
        let config = std::fs::read_to_string(repo.dir().join(".git/config")).unwrap();
        assert!(!config.contains(&token), "{config}");
        assert!(std::env::vars().all(|(_, v)| !v.contains(&token)));

        // A session's own git reaches the forge with none of sluice's.
        let worktree = repo.dir().join("agent");
        let at = worktree.to_str().unwrap();
        repo.git(&["worktree", "add", "-q", "-b", "agent", at]);
        let before = refuses.requests().len();
        let mut own = git_command(&kit);
        own.current_dir(&worktree)
            .args(["push", &url, "HEAD:main"])
            .env_remove("GIT_DIR")
            .env_remove("GIT_WORK_TREE")
            .stdin(Stdio::null());
        assert!(!repo.programs().output("git", own).unwrap().status.success());
        let seen = refuses.requests();
        assert!(seen.len() > before, "the session's push reached the forge");
        assert!(seen[before..].iter().all(|r| r
            .header("Authorization")
            .is_none_or(|a| !tokens.iter().any(|t| t == a))));

        // A header stored for the forge's address is not sent as the identity.
        let jobs = basic("x-access-token", "the-jobs-token");
        let takes_ours = {
            let (jobs, base) = (jobs.clone(), base.clone());
            forge(move |a, r| match a == jobs {
                true => denied(),
                false => takes(r, &[("refs/heads/main", &base)]),
            })
        };
        let at = format!("{}/", takes_ours.url());
        let header = format!("http.{at}.extraheader");
        repo.git(&["config", &header, &format!("AUTHORIZATION: {jobs}")]);
        let identity = Arc::new(FakeIdentity::new(&format!("{at}o/r.git"), "fake-token"));
        as_identity(&repo, &identity)
            .push_branch(&Rev::new(base.clone()), "unit/u", None)
            .unwrap();
        let ours = basic("x-fake", "fake-token");
        assert!(
            given(&takes_ours).iter().all(|a| *a == ours),
            "git sent {:?}",
            given(&takes_ours)
        );
        assert!(takes_ours.requests().iter().any(is_push));
        repo.git(&["config", "--unset", &header]);

        // An address rewritten to carry a credential, or to one a header is
        // stored for: git sends that, never asking the helper, and the push
        // fails once, naming where git found it.
        for n in 0..2 {
            let denies = forge(|_, _| denied());
            let at = format!("{}/", denies.url());
            let (sent, named) = match n {
                0 => {
                    let carrying = at.replace("://", "://job:the-jobs-token@");
                    repo.git(&["config", &format!("url.{carrying}.insteadOf"), &at]);
                    (
                        basic("job", "the-jobs-token"),
                        "the user name \"job\" and the password in the address git reached it by"
                            .to_string(),
                    )
                }
                _ => {
                    let elsewhere = format!("{at}mirror/");
                    repo.git(&["config", &format!("url.{elsewhere}.insteadOf"), &at]);
                    repo.git(&[
                        "config",
                        &format!("http.{elsewhere}.extraheader"),
                        &format!("AUTHORIZATION: {jobs}"),
                    ]);
                    (
                        jobs.clone(),
                        format!("the header git's configuration stores for {elsewhere}o/r.git"),
                    )
                }
            };
            let identity = Arc::new(FakeIdentity::new(&format!("{at}o/r.git"), "fake-token"));
            let err = format!(
                "{:#}",
                as_identity(&repo, &identity)
                    .push_branch(&Rev::new(base.clone()), "agent", None)
                    .unwrap_err()
            );
            assert!(
                err.contains("Permission to o/r.git denied to github-actions[bot]."),
                "{err}"
            );
            assert!(
                err.ends_with(&format!(
                    "origin refused {named}, which git sent in place of a fake identity's \
                     credentials, never asking sluice for them"
                )),
                "{err}"
            );
            assert!(!err.contains("the-jobs-token"), "{err}");
            assert_eq!(given(&denies), [sent], "one push, on git's own credential");
            assert_eq!(
                identity.renewed.load(std::sync::atomic::Ordering::SeqCst),
                0,
                "no token bought afresh"
            );
        }
    });
}

/// A store of hosts' keys in memory, so no test reads the host's
/// credential store.
#[derive(Default)]
struct MemoryKeys(Mutex<std::collections::BTreeMap<String, weir_attach::HostKey>>);

impl weir_attach::KeyStore for MemoryKeys {
    fn keep(
        &self,
        name: &weir_attach::KeyName,
        key: &weir_attach::HostKey,
    ) -> Result<(), weir_attach::KeyError> {
        self.0
            .lock()
            .unwrap()
            .insert(name.account().to_string(), key.clone());
        Ok(())
    }

    fn read<'a>(
        &'a self,
        name: &'a weir_attach::KeyName,
        _: &'a weir_bounded::Halt,
    ) -> sluice_store::drive::KeyRead<'a> {
        let key = self.0.lock().unwrap().get(name.account()).cloned();
        Box::pin(async move { Ok(key) })
    }
}

/// The lead ref of `main`.
const LEAD: &str = "refs/sluice/lead/main";

/// A landing on a host attached to the cloud whose settings name no
/// `[forge]` pushes as the cloud's app, against real git: sluice asks the
/// cloud's stand-in for `o/r`'s token, through the `host.toml` whose drive
/// registers `o/r`, signed in the host calls' scheme; git asks `sluice
/// credential` and pushes `main` with the token the stand-in minted, the
/// one credential GitHub's git takes; and no file of the repository holds
/// the token.
#[test]
fn a_landing_on_an_attached_host_pushes_with_the_clouds_token() {
    use sluice::profiles::github::cloud::Cloud;
    use sluice::profiles::github::App;
    use sluice_seams::{Branch as _, Holder, Landed, Over, Taken};

    crate::support::in_kit(|kit| {
        let repo = Repo::new(&kit, "cloud-landing");
        let _bare = repo.bare_origin();
        let base = repo.rev("main");
        let head = repo.branch("unit/landing", "main", &[("landing", Some("1\n"))]);

        let token = format!("ghs_cloudMinted{}", std::process::id());
        let ends = chrono::Utc::now() + chrono::TimeDelta::hours(1);
        let minted = token.clone();
        let cloud = Fake::start(move |r| {
            let body: serde_json::Value = serde_json::from_str(&r.body).unwrap_or_default();
            match (r.path.as_str(), body["repository"].as_str()) {
                ("/host/v7/forge-token", Some("o/r")) => json(
                    200,
                    serde_json::json!({
                        "repository": "o/r", "token": minted, "expires_at": ends.to_rfc3339(),
                    }),
                ),
                _ => json(
                    403,
                    serde_json::json!({ "refused": "unregistered", "words": "not registered" }),
                ),
            }
        });
        let folder = repo.dir().with_extension("accounts");
        let host_toml = folder.join("acct-1").join("host.toml");
        std::fs::create_dir_all(host_toml.parent().unwrap()).unwrap();
        let keys = Arc::new(MemoryKeys::default());
        let key = weir_attach::HostKey::make().unwrap();
        weir_attach::KeyStore::keep(
            keys.as_ref(),
            &weir_attach::KeyName::of(&host_toml).unwrap(),
            &key,
        )
        .unwrap();
        weir_attach::write_attachment(
            &host_toml,
            &weir_attach::Attachment {
                host_id: key.id(),
                account_id: "acct-1".into(),
                cloud_origin: weir_attach::Origin::of_address(cloud.url()).unwrap(),
                drives: vec![weir_attach::Drive {
                    id: "d1".into(),
                    name: None,
                    stores: vec![sluice_store::drive::STORE.into()],
                }],
                tools: Default::default(),
            },
        )
        .unwrap();
        let mut file = std::fs::OpenOptions::new()
            .append(true)
            .open(&host_toml)
            .unwrap();
        use std::io::Write as _;
        file.write_all(b"\n[registered_repositories]\nd1 = [\"o/r\"]\n")
            .unwrap();

        let ours = basic("x-access-token", &token);
        let github = {
            let (ours, base) = (ours.clone(), base.clone());
            // Who the lead ref names, once a push took it.
            let lead = std::sync::Mutex::new(None::<String>);
            forge(move |a, r| {
                if a != ours {
                    return denied();
                }
                let mut lead = lead.lock().unwrap();
                if is_push(r) {
                    let pushed = crate::support::fake_http::commands(r);
                    let of_lead = pushed.into_iter().find(|(_, _, name)| name == LEAD);
                    *lead = of_lead.map(|(_, to, _)| to).or_else(|| lead.clone());
                }
                match lead.as_deref() {
                    Some(at) => takes(r, &[("refs/heads/main", &base), (LEAD, at)]),
                    None => takes(r, &[("refs/heads/main", &base)]),
                }
            })
        };
        repo.git(&["remote", "set-url", "origin", "https://github.com/o/r.git"]);
        repo.git(&[
            "config",
            &format!("url.{}/.insteadOf", github.url()),
            "https://github.com/",
        ]);

        let app = App::cloud(
            Cloud::new(sluice_store::drive::Accounts {
                folder: folder.clone(),
                keys,
                words: sluice_store::drive::host_calls(),
            }),
            "http://127.0.0.1:9",
            Box::new(chrono::Utc::now),
            recorded(),
        );
        let speaker = (
            Arc::new(app) as Arc<dyn Identity>,
            PathBuf::from(env!("CARGO_BIN_EXE_sluice")),
        );
        let p = PushedRefs::open_as(
            repo.dir(),
            "origin",
            Some(speaker),
            recorded(),
            repo.programs().clone(),
        )
        .unwrap();
        assert_eq!(
            p.identity().unwrap().as_deref(),
            Some("the cloud's GitHub app")
        );
        let by = Holder {
            client: "c1".into(),
            host: "one".into(),
            take: 1,
        };
        let took = p.take_lead("main", &by, Over::Store(&[])).unwrap();
        assert_eq!(took, Taken::Named);
        let moved = p.move_to(
            "main",
            &by,
            &Rev::new(base.clone()),
            &Rev::new(head.clone()),
        );
        assert_eq!(moved.unwrap(), Landed::Moved);

        let asked: Vec<_> = cloud.requests();
        assert_eq!(asked.len(), 1, "{asked:?}");
        assert_eq!(asked[0].path, "/host/v7/forge-token");
        assert!(asked[0]
            .header("Authorization")
            .is_some_and(|a| a.starts_with("BoomdriveHost ")));
        let pushes: Vec<_> = github.requests().into_iter().filter(is_push).collect();
        // The lead's ref first, then `main` and that ref in one push.
        assert_eq!(pushes.len(), 2, "{:?}", github.requests());
        for push in &pushes {
            assert_eq!(push.header("Authorization"), Some(ours.as_str()));
        }
        let commands = crate::support::fake_http::commands(&pushes[1]);
        assert_eq!(commands.len(), 2, "{commands:?}");
        assert!(commands.contains(&(base, head, "refs/heads/main".to_string())));
        assert!(commands.iter().any(|(_, _, name)| name == LEAD));
        let config = std::fs::read_to_string(repo.dir().join(".git/config")).unwrap();
        assert!(!config.contains(&token), "{config}");
        assert!(!std::fs::read_to_string(&host_toml)
            .unwrap()
            .contains(&token));
    });
}

/// The policy keeping `main` and every bolt on `origin`, each tested by
/// `true`.
const ON_ORIGIN: &str = "[tests]\nrunner = \"command\"\ncommand = \"true\"\n\n\
     [branches.main]\ntimeout = \"1m\"\nremote = \"origin\"\n\n\
     [branches.\"bolt/*\"]\ntimeout = \"1m\"\nremote = \"origin\"\n";

fn text(out: &std::process::Output) -> String {
    format!(
        "{}{}",
        String::from_utf8_lossy(&out.stdout),
        String::from_utf8_lossy(&out.stderr)
    )
}

/// A session's worktree on `unit/<name>`, cut from `base`, with one commit
/// of its own file: its directory.
fn session_on(od: &OnDisk, name: &str, base: &str) -> PathBuf {
    let dir = od.sessions.join(name);
    let at = dir.to_str().unwrap();
    od.repo.git(&[
        "worktree",
        "add",
        "-q",
        "-b",
        &format!("unit/{name}"),
        at,
        base,
    ]);
    std::fs::write(dir.join(format!("{name}.txt")), name).unwrap();
    od.repo.git(&["-C", at, "add", "-A"]);
    od.repo.git(&["-C", at, "commit", "-q", "-m", name]);
    dir
}

/// `sluice submit <branch>` in the session at `dir`, waiting until the
/// submission has landed.
fn land(od: &OnDisk, dir: &Path, branch: &str) {
    let mut c = od.command(dir);
    c.env("SLUICE_ROUND_SLEEP", "record")
        .args(["submit", branch, "--json"]);
    let out = od.output(c);
    assert!(out.status.success(), "{}", text(&out));
}

/// `sluice <args>` in the repository, which must exit 0.
fn ran(od: &OnDisk, args: &[&str]) -> std::process::Output {
    let out = od.sluice(args);
    assert!(out.status.success(), "{}", text(&out));
    out
}

/// Every ref of the bare remote, with its revision, read by git through
/// the kit of `repo`.
fn refs_of(repo: &Repo, bare: &Path) -> Vec<String> {
    let mut c = git_command(repo.kit());
    c.arg("--git-dir")
        .arg(bare)
        .args(["for-each-ref", "--format=%(refname) %(objectname)"]);
    let out = repo.programs().output("git", c).unwrap();
    String::from_utf8_lossy(&out.stdout)
        .lines()
        .map(String::from)
        .collect()
}

/// The states of `branch`'s submissions, every one, as `sluice status`
/// gives them, from a `sluice host` held while it reads: one that has landed
/// its last ends once nothing asks it.
fn states(od: &OnDisk, branch: &str) -> Vec<String> {
    let _held = od.client(od.repo.dir()).reach().expect("the host process");
    let out = ran(od, &["status", branch, "--json", "--all"]);
    let doc: serde_json::Value = serde_json::from_slice(&out.stdout).unwrap();
    doc["submissions"]
        .as_array()
        .unwrap()
        .iter()
        .map(|x| x["state"].as_str().unwrap().to_string())
        .collect()
}

/// `sluice submit`'s main path, on a branch whose shared copy is on a
/// remote: a session submits to `main` and waits, `sluice host` lands the
/// submission on the remote's `main`, and nothing else reaches the remote
/// but the ref that names the branch's lead.
#[test]
fn sluice_submit_lands_on_the_remote() {
    crate::support::in_kit(|kit| {
        let od = OnDisk::new(&kit, "remote-submit", ON_ORIGIN);
        let origin = od.repo.bare_origin();
        let others = || -> Vec<String> {
            refs_of(&od.repo, &origin)
                .into_iter()
                .filter(|r| !r.starts_with("refs/heads/main "))
                .collect()
        };
        let before = others();
        land(&od, &od.session("a"), "main");
        assert_eq!(states(&od, "main"), ["landed"]);
        let main = on(&od.repo, &origin, "refs/heads/main").unwrap();
        od.repo.git(&["cat-file", "-e", &format!("{main}:a.txt")]);
        let (leads, rest): (Vec<_>, Vec<_>) = others()
            .into_iter()
            .partition(|r| r.starts_with("refs/sluice/lead/"));
        assert_eq!(leads.len(), 1, "{leads:?}");
        assert!(leads[0].starts_with("refs/sluice/lead/main "), "{leads:?}");
        assert_eq!(rest, before);
    });
}

/// The refs that `repo` has under `prefix`, with their revisions.
fn refs_here(repo: &Repo, prefix: &str) -> Vec<String> {
    refs_of(repo, &repo.dir().join(".git"))
        .into_iter()
        .filter(|r| r.starts_with(prefix))
        .collect()
}

/// record-start's "After a day of work": after a submission, its run and its
/// landing, the remote's `refs/sluice` holds submitted heads, combinations
/// and leads alone, the clone fetched none of the kinds that earlier sluices
/// kept, and no file of a branch's records is in the clone's common folder.
#[test]
fn refs_sluice_holds_only_its_five_kinds() {
    crate::support::in_kit(|kit| {
        let od = OnDisk::new(&kit, "remote-refs-kinds", ON_ORIGIN);
        let origin = od.repo.bare_origin();
        land(&od, &od.session("a"), "main");
        assert_eq!(states(&od, "main"), ["landed"]);

        let kinds = ["heads", "combinations", "lead"];
        for held in refs_of(&od.repo, &origin) {
            if let Some(rest) = held.strip_prefix("refs/sluice/") {
                let kind = rest.split('/').next().unwrap();
                assert!(kinds.contains(&kind), "{held}");
            }
        }
        assert!(on(&od.repo, &origin, "refs/sluice/lead/main").is_some());
        for kind in ["state", "hosts", "observed", "runs", "ids", "logs"] {
            let fetched = refs_here(&od.repo, &format!("refs/sluice-fetched/origin/{kind}/"));
            assert_eq!(fetched, Vec::<String>::new());
        }
        let common = od.repo.dir().join(".git");
        for file in [
            "sluice/main/branch.json",
            "sluice/main/version",
            "sluice/main/log.jsonl",
            "sluice/main/submissions",
            "sluice/main/.next-id",
            "sluice/results.jsonl",
            "sluice-remote",
        ] {
            assert!(!common.join(file).exists(), "{file}");
        }
    });
}

/// record-start's "A remote with old runs": a remote that holds
/// `refs/sluice/runs/box` holds it unchanged after a landing, and the clone
/// never fetched it, nor what it names.
#[test]
fn the_old_signed_runs_are_never_read_or_written() {
    crate::support::in_kit(|kit| {
        let od = OnDisk::new(&kit, "remote-old-runs", ON_ORIGIN);
        let origin = od.repo.bare_origin();
        let at = |args: &[&str]| {
            let mut c = git_command(od.repo.kit());
            c.arg("--git-dir").arg(&origin).args(args);
            let out = od.repo.programs().output("git", c).unwrap();
            assert!(out.status.success(), "{}", text(&out));
            String::from_utf8(out.stdout).unwrap().trim().to_string()
        };
        // A commit that the remote alone has.
        let tree = at(&["rev-parse", "main^{tree}"]);
        let old = at(&[
            "-c",
            "user.name=box",
            "-c",
            "user.email=box@example.invalid",
            "commit-tree",
            &tree,
            "-m",
            "a signed run",
        ]);
        at(&["update-ref", "refs/sluice/runs/box", &old]);

        land(&od, &od.session("a"), "main");
        assert_eq!(states(&od, "main"), ["landed"]);
        assert_eq!(
            on(&od.repo, &origin, "refs/sluice/runs/box"),
            Some(old.clone())
        );
        let fetched = refs_here(&od.repo, "refs/sluice-fetched/origin/runs/");
        assert_eq!(fetched, Vec::<String>::new());
        let mut c = git_command(od.repo.kit());
        c.arg("-C")
            .arg(od.repo.dir())
            .args(["cat-file", "-e", &old]);
        let held = od.repo.programs().output("git", c).unwrap();
        assert!(!held.status.success(), "the clone holds {old}");
    });
}

/// `sluice branch create` and `sluice branch delete` on a remote
/// (`sluice-makes-a-branch-only-from-a-branch-it-lands-on`,
/// `sluice-removes-a-branch-only-once-its-work-landed-elsewhere`):
/// sluice makes a bolt on its remote at `main`'s revision and says so,
/// a submission lands on it there, and once the bolt has landed on
/// `main` sluice deletes it on the remote, with its copy and its
/// tracking ref here.
#[test]
fn a_bolt_is_made_landed_on_and_deleted_on_its_remote() {
    crate::support::in_kit(|kit| {
        let od = OnDisk::new(&kit, "remote-bolt-life", ON_ORIGIN);
        let origin = od.repo.bare_origin();
        od.repo.git(&["branch", "bolt/x", "main"]);
        let main = on(&od.repo, &origin, "refs/heads/main").unwrap();
        let out = ran(
            &od,
            &["branch", "create", "bolt/x", "--from", "main", "--json"],
        );
        let made: serde_json::Value = serde_json::from_slice(&out.stdout).unwrap();
        assert_eq!(made["created"], main.as_str());
        assert_eq!(on(&od.repo, &origin, "refs/heads/bolt/x"), Some(main));

        land(&od, &session_on(&od, "a", "bolt/x"), "bolt/x");
        let bolt = on(&od.repo, &origin, "refs/heads/bolt/x").unwrap();
        od.repo.git(&["cat-file", "-e", &format!("{bolt}:a.txt")]);

        land(&od, &session_on(&od, "land", "origin/bolt/x"), "main");
        ran(&od, &["branch", "delete", "bolt/x"]);
        assert_eq!(on(&od.repo, &origin, "refs/heads/bolt/x"), None);
        assert_eq!(held(&od.repo, "refs/heads/bolt/x"), None);
        assert_eq!(held(&od.repo, "refs/remotes/origin/bolt/x"), None);
    });
}

/// `sluice refresh` against a bare remote with no sluice host running at
/// first (spec remote-refresh, "A refresh fetches each remote of the
/// repository" and "A resident asks the refresh on sluice host's socket"):
/// another clone pushes `main`, and `sluice refresh --json` in a worktree
/// starts sluice host, which brings `origin/main` to the pushed revision
/// and gives `origin`'s copy with its age; then a client on sluice host's
/// socket asks for `main` as `origin` holds it, as flume asks for a base,
/// and is answered with the branch's document and exit 0.
#[test]
fn sluice_refresh_brings_the_copy_up_and_gives_its_age() {
    use std::io::Write as _;
    use std::os::unix::net::UnixStream;
    crate::support::in_kit(|kit| {
        let od = OnDisk::new(&kit, "remote-refresh", ON_ORIGIN);
        let origin = od.repo.bare_origin();
        let other = Repo::clone_of(&kit, &origin, "remote-refresh-other");
        let pushed = other.push_change("b.txt", "b\n");
        assert_ne!(
            held(&od.repo, "refs/remotes/origin/main"),
            Some(pushed.clone())
        );
        let worktree = od.session("w");
        let client = od.client(od.repo.dir());
        assert!(
            client.reach_running().unwrap().is_none(),
            "no sluice host runs at first"
        );

        let mut c = od.command(&worktree);
        c.args(["refresh", "--json"]);
        let out = od.output(c);
        assert!(out.status.success(), "{}", text(&out));
        assert!(
            client.reach_running().unwrap().is_some(),
            "the refresh started sluice host"
        );
        assert_eq!(
            held(&od.repo, "refs/remotes/origin/main"),
            Some(pushed.clone())
        );
        let doc: serde_json::Value =
            serde_json::from_slice(&out.stdout).unwrap_or_else(|_| panic!("{}", text(&out)));
        let copies = doc["copies"].as_array().expect("copies");
        assert_eq!(copies.len(), 1, "{doc}");
        assert_eq!(copies[0]["remote"], "origin", "{doc}");
        assert!(copies[0]["began"].is_string(), "{doc}");
        assert!(copies[0]["ended"].is_string(), "{doc}");
        assert_eq!(copies[0]["refused"], serde_json::Value::Null, "{doc}");

        let stream = UnixStream::connect(&client.paths().socket).unwrap();
        stream
            .set_read_timeout(Some(Duration::from_secs(60)))
            .unwrap();
        let mut reader = BufReader::new(stream.try_clone().unwrap());
        let mut writer = stream;
        writeln!(writer, "{{\"hello\":\"flume 0.1.0\"}}").unwrap();
        let mut line = String::new();
        reader.read_line(&mut line).unwrap();
        assert!(line.contains("\"version\""), "{line}");
        let folder = std::fs::canonicalize(od.repo.dir()).unwrap();
        let ask = serde_json::json!({
            "ask": "refresh", "folder": folder, "branch": "main", "json": true,
        });
        writeln!(writer, "{ask}").unwrap();
        let answer = loop {
            let mut line = String::new();
            assert!(reader.read_line(&mut line).unwrap() > 0, "an answer");
            let said: serde_json::Value = serde_json::from_str(&line).unwrap();
            if said.get("stderr").is_none() {
                break said;
            }
        };
        assert_eq!(answer["output"]["code"], 0, "{answer}");
        let head: serde_json::Value =
            serde_json::from_str(answer["output"]["stdout"].as_str().unwrap()).unwrap();
        assert_eq!(head["branch"], "main", "{head}");
        assert_eq!(head["remote"], "origin", "{head}");
        assert_eq!(head["revision"], pushed.as_str(), "{head}");
        assert!(head["began"].is_string(), "{head}");
        assert_eq!(head["refused"], serde_json::Value::Null, "{head}");
    });
}
