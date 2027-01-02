//! Pull requests into a branch on GitHub (the pull request driver, and a
//! policy's `pull_requests` table), over the fakes: the pull request driver
//! takes them in from a file standing for GitHub, and reaches the
//! repository's git through a fake of its refs over the fakes' world, in
//! the test's own process. A round is `sluice step main` as the fakes' host
//! process runs it, its clock moved past the host's interval first, as a
//! test that changes GitHub as a person would and then steps.

use crate::support;
use sluice::Locked as _;
use std::cell::Cell;
use std::collections::{BTreeMap, BTreeSet};
use std::io::Write as _;
use std::sync::{Arc, Mutex};
use std::time::Duration;

use anyhow::{anyhow, bail, Result};
use chrono::{DateTime, Utc};
use clap::Parser;
use serde_json::Value;
use sluice::profiles::github::forge::{
    Check, Comment, Forge, Listed, Posted, Posting, Pull, Request, Review, Standing, Status,
    Timeline,
};
use sluice::profiles::github::kept::Kept;
use sluice::profiles::github::pulls::{self, Pulls};
use sluice::profiles::github::request_refs::{ForgeRefs, RequestRefs};
use sluice::profiles::github::Repo as GitHubRepo;
use sluice::retry::{clock, Limited};
use sluice::{run, Cli, Pause};
use sluice_core::line::Line;
use sluice_core::policy::POLICY_PATH;
use sluice_core::records::{Beside, Candidate, State, Submission};
use sluice_fakes::{Fakes, World};
use sluice_forge_fake::FileForge;
use sluice_seams::{Delivery, Driver, Notification, Rev, Session, Submitter};
use weir_resident::kit::Kit;

/// The repository on GitHub every test's `main` is on.
const ADDRESS: &str = "https://github.com/o/r.git";

/// The least interval the host's settings take between two askings of
/// GitHub for a branch's open pull requests.
const DISCOVERY: Duration = Duration::from_secs(10);

/// Host `name` as its peers name it, signing as the signer of its name: `a`
/// and `b` are the signers `main`'s policy names, any other none it names.
fn peer(name: &str) -> sluice_core::Peer {
    sluice_core::Peer {
        name: name.into(),
        repository: "this-repository".into(),
        signer: Some(name.into()),
        ..sluice_core::Peer::default()
    }
}

/// One host over the test's repository and GitHub: its peer, the refs it
/// fetched and pushed, and its pull request driver, with the state it
/// keeps of GitHub.
struct Host {
    peer: sluice_core::Peer,
    refs: Arc<FakeRefs>,
    pulls: Pulls,
    dir: std::path::PathBuf,
}

/// The repository's git as the pull request driver reaches it, over the
/// fakes' world. GitHub's git holds each pull request's branch, and its
/// `refs/pull/<n>/head`, at the head the file standing for GitHub holds
/// for it, unless a test held one elsewhere, and serves by its id each
/// commit it holds a ref at or is a pull request's head. It holds nothing
/// of a pull request whose head it serves no longer.
struct FakeRefs {
    world: World,
    forge: Arc<FileForge>,
    /// The host's own refs the driver fetched into.
    own: Mutex<BTreeMap<String, Rev>>,
    /// Each branch pushed to GitHub, in order, with what was pushed.
    pushed: Mutex<Vec<(String, Rev)>>,
    /// The pull requests whose head GitHub serves no longer.
    headless: Mutex<BTreeSet<u64>>,
    /// The pull requests whose `refs/pull/<n>/head` GitHub holds behind
    /// the head its API names, with what it holds.
    lagging: Mutex<BTreeMap<u64, Rev>>,
    /// The branches GitHub holds at another commit than the head of the
    /// pull request from them, with that commit.
    moved: Mutex<BTreeMap<String, Rev>>,
    /// The next push of a branch reaches GitHub and gets no answer.
    unanswered: Mutex<bool>,
    /// Each commit a worktree's own branch stood at on this host, by the
    /// branch.
    reflogs: Mutex<BTreeMap<String, Vec<Rev>>>,
    /// A commit that somebody else pushes to a branch just before this
    /// host's next push of it arrives.
    racing: Mutex<BTreeMap<String, Rev>>,
}

impl FakeRefs {
    /// What GitHub's git holds at `name`: a branch, or a pull request's
    /// `refs/pull/<n>/head`.
    fn on_github(&self, name: &str) -> Result<Option<Rev>> {
        let pulls = self.forge.held()?.pulls;
        let served = |p: &&Pull| !self.headless.locked().contains(&p.number);
        if let Some(branch) = name.strip_prefix("refs/heads/") {
            if let Some(at) = self.moved.locked().get(branch) {
                return Ok(Some(at.clone()));
            }
            return Ok(pulls
                .iter()
                .filter(served)
                .find(|p| p.open && p.head_ref == branch && p.from_repo(&repo()))
                .map(|p| Rev::new(&p.head)));
        }
        let n: u64 = name
            .strip_prefix("refs/pull/")
            .and_then(|s| s.strip_suffix("/head"))
            .and_then(|n| n.parse().ok())
            .ok_or_else(|| anyhow!("GitHub holds no {name}"))?;
        let Some(p) = pulls.iter().filter(served).find(|p| p.number == n) else {
            return Ok(None);
        };
        Ok(Some(
            self.lagging
                .locked()
                .get(&n)
                .cloned()
                .unwrap_or_else(|| Rev::new(&p.head)),
        ))
    }

    /// Whether GitHub's git serves the commit `rev` by its id.
    fn serves(&self, rev: &Rev) -> Result<bool> {
        let pulls = self.forge.held()?.pulls;
        let headless = self.headless.locked();
        let gone = |p: &Pull| headless.contains(&p.number) && p.head == rev.0;
        Ok(!pulls.iter().any(gone)
            && (pulls.iter().any(|p| p.head == rev.0)
                || self.moved.locked().values().any(|m| m == rev)
                || self.lagging.locked().values().any(|l| l == rev)))
    }
}

impl RequestRefs for FakeRefs {
    fn remote_url(&self, remote: &str) -> Result<String> {
        match remote {
            "origin" => Ok(ADDRESS.into()),
            other => bail!("no remote {other}"),
        }
    }

    fn default_branch(&self) -> Result<Option<String>> {
        Ok(self.world.head().map(|(name, _)| name))
    }

    fn branch_names(&self) -> Result<Vec<String>> {
        Ok(self.world.branches())
    }

    fn messages(&self, tip: &Rev, head: &Rev) -> Result<Vec<String>> {
        let mut out = Vec::new();
        let mut at = Some(head.clone());
        while let Some(rev) = at.filter(|r| r != tip) {
            out.push(self.world.message(&rev));
            at = self.world.parents(&rev).first().cloned();
        }
        out.reverse();
        Ok(out)
    }

    fn held_by_branch(&self, branch: &str, rev: &Rev) -> Result<bool> {
        let logs = self.reflogs.locked();
        Ok(logs.get(branch).is_some_and(|l| l.contains(rev)))
    }

    fn remote(&self, remote: &str) -> Result<Box<dyn ForgeRefs + '_>> {
        self.remote_url(remote)?;
        Ok(Box::new(FakeRemote(self)))
    }
}

struct FakeRemote<'a>(&'a FakeRefs);

impl ForgeRefs for FakeRemote<'_> {
    fn name(&self) -> &str {
        "origin"
    }

    fn read_ref(&self, name: &str) -> Result<Option<Rev>> {
        Ok(self.0.own.locked().get(name).cloned())
    }

    fn fetch_ref(&self, src: &str, dst: &str) -> Result<Option<Rev>> {
        let got = self.0.on_github(src)?;
        if let Some(rev) = &got {
            self.0.own.locked().insert(dst.into(), rev.clone());
        }
        Ok(got)
    }

    fn fetch_commit(&self, rev: &Rev, dst: &str) -> Result<Option<Rev>> {
        if !self.0.serves(rev)? {
            return Ok(None);
        }
        self.0.own.locked().insert(dst.into(), rev.clone());
        Ok(Some(rev.clone()))
    }

    fn push_branch(&self, rev: &Rev, branch: &str, lease: Option<&Rev>) -> Result<()> {
        if let Some(theirs) = self.0.racing.locked().remove(branch) {
            self.0.forge.pushed(branch, &theirs.0)?;
        }
        if let Some(lease) = lease {
            let at = self.0.on_github(&format!("refs/heads/{branch}"))?;
            if at.unwrap_or_else(|| Rev::new("")) != *lease {
                bail!("pushing {branch} to origin failed: [rejected] {branch} (stale info)");
            }
        }
        self.0.pushed.locked().push((branch.into(), rev.clone()));
        self.0.forge.pushed(branch, &rev.0)?;
        if std::mem::take(&mut *self.0.unanswered.locked()) {
            return Err(sluice_seams::PushUnanswered {
                said: format!("pushing {branch} to origin failed: the push went unanswered"),
                remote: "origin".into(),
                name: format!("refs/heads/{branch}"),
                head: rev.clone(),
            }
            .into());
        }
        Ok(())
    }
}

/// GitHub as a host's pull request driver reaches it: the file standing for
/// it, each call stamped at the fakes' time as it is made, so what the
/// driver changes on GitHub and what it records are on one clock. While
/// GitHub's allowance of calls is `spent`, every call is refused as the app
/// refuses one under the pause it keeps, which makes no call, as
/// `src/profiles/github/tests.rs` tests it.
struct Stamped {
    world: World,
    forge: Arc<FileForge>,
    spent: Arc<Mutex<Option<Limited>>>,
}

impl Stamped {
    fn now(&self) -> Result<&FileForge> {
        let at = self.world.now();
        if let Some(l) = self.spent.locked().as_ref().filter(|l| at < l.until) {
            return Err(l.clone().into());
        }
        self.forge.stamp_at(at);
        Ok(&self.forge)
    }
}

impl Forge for Stamped {
    fn login(&self, repo: &GitHubRepo) -> Result<String> {
        self.now()?.login(repo)
    }
    fn open_pulls(&self, repo: &GitHubRepo) -> Result<Vec<Pull>> {
        self.now()?.open_pulls(repo)
    }
    fn pulls(&self, repo: &GitHubRepo, base: &str) -> Result<Vec<Pull>> {
        self.now()?.pulls(repo, base)
    }
    fn listed(&self, repo: &GitHubRepo) -> Result<Listed> {
        self.now()?.listed(repo)
    }
    fn requests(&self, repo: &GitHubRepo, base: &str) -> Result<Vec<Request>> {
        self.now()?.requests(repo, base)
    }
    fn pull(&self, repo: &GitHubRepo, number: u64) -> Result<Option<Pull>> {
        self.now()?.pull(repo, number)
    }
    fn reviews(&self, repo: &GitHubRepo, number: u64) -> Result<Vec<Review>> {
        self.now()?.reviews(repo, number)
    }
    fn checks(&self, repo: &GitHubRepo, rev: &str) -> Result<Vec<Check>> {
        self.now()?.checks(repo, rev)
    }
    fn timeline(&self, repo: &GitHubRepo, number: u64) -> Result<Timeline> {
        self.now()?.timeline(repo, number)
    }
    fn login_may_push(&self, repo: &GitHubRepo, login: &str) -> Result<bool> {
        self.now()?.login_may_push(repo, login)
    }
    fn described_by_another(&self, repo: &GitHubRepo, number: u64) -> Result<bool> {
        self.now()?.described_by_another(repo, number)
    }
    fn at_head(&self, repo: &GitHubRepo, head_ref: &str, rev: &str) -> Result<Vec<Pull>> {
        self.now()?.at_head(repo, head_ref, rev)
    }
    fn arrived(&self, repo: &GitHubRepo, branch: &str, rev: &str) -> Result<Option<DateTime<Utc>>> {
        self.now()?.arrived(repo, branch, rev)
    }
    fn posted(&self, repo: &GitHubRepo, rev: &str) -> Result<Option<Posted>> {
        self.now()?.posted(repo, rev)
    }
    fn posted_all(&self, repo: &GitHubRepo, rev: &str) -> Result<Vec<Posted>> {
        self.now()?.posted_all(repo, rev)
    }
    fn post(
        &self,
        repo: &GitHubRepo,
        rev: &str,
        existing: Option<u64>,
        posting: &Posting,
    ) -> Result<u64> {
        self.now()?.post(repo, rev, existing, posting)
    }
    fn post_named(
        &self,
        repo: &GitHubRepo,
        rev: &str,
        name: &str,
        existing: Option<u64>,
        posting: &Posting,
    ) -> Result<u64> {
        self.now()?.post_named(repo, rev, name, existing, posting)
    }
    fn comments(&self, repo: &GitHubRepo, number: u64) -> Result<Vec<String>> {
        self.now()?.comments(repo, number)
    }
    fn comment_list(&self, repo: &GitHubRepo, number: u64) -> Result<Vec<Comment>> {
        self.now()?.comment_list(repo, number)
    }
    fn comment(&self, repo: &GitHubRepo, number: u64, body: &str) -> Result<u64> {
        self.now()?.comment(repo, number, body)
    }
    fn edit_comment(&self, repo: &GitHubRepo, id: u64, body: &str) -> Result<()> {
        self.now()?.edit_comment(repo, id, body)
    }
    fn open(
        &self,
        repo: &GitHubRepo,
        base: &str,
        head_ref: &str,
        title: &str,
        body: &str,
        draft: bool,
    ) -> Result<Pull> {
        self.now()?.open(repo, base, head_ref, title, body, draft)
    }
    fn edit(&self, repo: &GitHubRepo, number: u64, title: Option<&str>, body: &str) -> Result<()> {
        self.now()?.edit(repo, number, title, body)
    }
    fn set_draft(&self, repo: &GitHubRepo, number: u64, draft: bool) -> Result<()> {
        Forge::set_draft(self.now()?, repo, number, draft)
    }
}

fn repo() -> GitHubRepo {
    GitHubRepo::from_url(ADDRESS).unwrap()
}

/// The driver seam as an instance binds it: a pull request's place,
/// `pull/<n>`, to the pull request driver, and every other to the fakes'.
struct Drivers<'a> {
    sessions: &'a dyn Driver,
    pulls: &'a Pulls,
}

impl Driver for Drivers<'_> {
    fn session(&self, worktree: &str) -> Result<Session> {
        match pulls::number(worktree) {
            Some(_) => self.pulls.session(worktree),
            None => self.sessions.session(worktree),
        }
    }

    fn recipient(&self, folder: &str) -> Result<Option<Submitter>> {
        self.sessions.recipient(folder)
    }

    fn named(&self, branch: &str) -> Result<Submitter> {
        self.sessions.named(branch)
    }

    fn notify(&self, n: &Notification) -> Result<Delivery> {
        match pulls::number(&n.to.worktree) {
            Some(_) => self.pulls.notify(n),
            None => self.sessions.notify(n),
        }
    }
}

struct Rounds(Cell<usize>);

impl Pause for Rounds {
    fn pause(&self) -> bool {
        self.0.set(self.0.get() + 1);
        assert!(self.0.get() < 400, "waited too long");
        true
    }
}

/// `main` on GitHub, taking pull requests with `conditions`, the lines of
/// its `pull_requests` table. Its policy names signers `a` and `b`, so its
/// records are on its remote, and this host signs as `a`, so it keeps
/// `main` and takes its requests in.
struct OnGitHub {
    f: Fakes,
    forge: Arc<FileForge>,
    /// Each host that has run a command, by name.
    hosts: Mutex<BTreeMap<String, Arc<Host>>>,
    /// The host the next command runs on.
    here: Mutex<String>,
    /// The hosts' `[forge] discovery`.
    discovery: Cell<Duration>,
    /// The `[peers]` lease and liveness each host is set up with, where a
    /// test gives one.
    leases: Mutex<BTreeMap<String, (Duration, Duration)>>,
    /// The signer each host signs as, where a test gives one.
    signers: Mutex<BTreeMap<String, String>>,
    /// Each host's state on disk, a folder of the kit's, which outlives
    /// its processes.
    dirs: Mutex<BTreeMap<String, std::path::PathBuf>>,
    /// Whether main's check is mended, so a file named `broken` no longer
    /// fails it.
    mended: Arc<std::sync::atomic::AtomicBool>,
    /// GitHub's allowance of calls, where it is spent.
    spent: Arc<Mutex<Option<Limited>>>,
    /// The kit the test runs in.
    kit: Kit,
}

impl OnGitHub {
    fn new(kit: &Kit, conditions: &str) -> OnGitHub {
        OnGitHub::with_lines(kit, conditions, "")
    }

    /// `main` testing only its longest combination, under
    /// the policy's `batch`.
    fn batched(kit: &Kit, conditions: &str) -> OnGitHub {
        OnGitHub::with_lines(kit, conditions, "batch = true\n")
    }

    /// `main` with `lines` in its table beside its remote and time limit.
    fn with_lines(kit: &Kit, conditions: &str, lines: &str) -> OnGitHub {
        let g = OnGitHub::unled(kit, conditions, lines);
        // This host keeps main: a round of it takes the lead.
        g.f.sluice().as_peer(peer("a")).step("main").unwrap();
        g
    }

    /// [`OnGitHub::with_lines`], main's records naming no host yet as
    /// keeping it.
    fn unled(kit: &Kit, conditions: &str, lines: &str) -> OnGitHub {
        OnGitHub::built(kit, conditions, lines, "1h", "")
    }

    /// `main` whose runs its time limit `timeout` ends, kept by this host.
    fn timed(kit: &Kit, timeout: &str) -> OnGitHub {
        let g = OnGitHub::built(kit, "", "", timeout, "");
        g.f.sluice().as_peer(peer("a")).step("main").unwrap();
        g
    }

    /// `main`, kept by this host, and `bolt/x` beside it, a branch on
    /// GitHub sluice lands on, made from `main` and taking no pull
    /// requests.
    fn with_bolt(kit: &Kit) -> OnGitHub {
        let g = OnGitHub::built(
            kit,
            "",
            "",
            "1h",
            "\n[branches.\"bolt/*\"]\nrequire = [\"#gate\"]\ntrust = [\"a\", \"b\"]\n\
             remote = \"origin\"\n",
        );
        g.f.world.set_branch("bolt/x", &g.f.world.tip("main"));
        g.f.world.on_remote("bolt/x");
        g.f.sluice().as_peer(peer("a")).step("main").unwrap();
        g
    }

    /// `main` under the policy whose `main` table holds `lines` and its
    /// time limit `timeout`, whose `pull_requests` table holds
    /// `conditions`, and `extra` after them; `main` requires its gate.
    fn built(kit: &Kit, conditions: &str, lines: &str, timeout: &str, extra: &str) -> OnGitHub {
        OnGitHub::requiring(kit, "\"#gate\"", conditions, lines, timeout, extra)
    }

    /// [`OnGitHub::built`], `main` requiring `required`, the items of its `require`.
    fn requiring(
        kit: &Kit,
        required: &str,
        conditions: &str,
        lines: &str,
        timeout: &str,
        extra: &str,
    ) -> OnGitHub {
        OnGitHub::under(
            kit,
            &format!(
                "[tests]\nrunner = \"fake\"\n\n\
             [signers.a]\nssh = \"a ssh-ed25519 AAAA\"\n\n\
             [signers.b]\nssh = \"b ssh-ed25519 BBBB\"\n\n\
             [branches.main]\nrequire = [{required}]\ntrust = [\"a\", \"b\"]\n\
             remote = \"origin\"\ntimeout = \"{timeout}\"\n{lines}\n\
             [branches.main.pull_requests]\n{conditions}\n{extra}"
            ),
        )
    }

    /// `main` taking pull requests under a policy that names no signers, so
    /// its records are each host's own and main is refused alone
    /// (`a-branch-in-each-hosts-own-files-takes-no-pull-requests`); `extra`
    /// after its tables.
    fn unkept(kit: &Kit, extra: &str) -> OnGitHub {
        OnGitHub::under(
            kit,
            &format!(
                "[tests]\nrunner = \"fake\"\n\n\
             [branches.main]\nrequire = [\"#gate\"]\nremote = \"origin\"\ntimeout = \"1h\"\n\n\
             [branches.main.pull_requests]\n{extra}"
            ),
        )
    }

    /// `main` on GitHub under `policy`, this host `a`.
    fn under(kit: &Kit, policy: &str) -> OnGitHub {
        let f = Fakes::new();
        f.world.init("main", &[(POLICY_PATH, policy)]);
        // `main`'s one gate task reads every file, and fails on a tree
        // holding one named `broken`.
        f.world.task("app:test", "");
        let mended = Arc::new(std::sync::atomic::AtomicBool::new(false));
        let mending = mended.clone();
        f.world.fails_when("app:test", move |t| {
            !mending.load(std::sync::atomic::Ordering::SeqCst) && t.contains_key("broken")
        });
        f.world.on_remote("main");
        f.world.be_host("a");
        f.world.signs_as("a");
        let dir = support::folder(kit, "requests");
        let forge = Arc::new(FileForge::new(&dir.join("github.json"), &repo()));
        forge.stamp_at(f.world.now());
        OnGitHub {
            f,
            forge,
            hosts: Mutex::default(),
            here: Mutex::new("a".into()),
            discovery: Cell::new(DISCOVERY),
            leases: Mutex::default(),
            signers: Mutex::default(),
            dirs: Mutex::default(),
            mended,
            spent: Arc::default(),
            kit: kit.clone(),
        }
    }

    /// The host the next command runs on, made at its first command.
    fn host(&self) -> Arc<Host> {
        let name = self.here.locked().clone();
        if let Some(h) = self.hosts.locked().get(&name) {
            return h.clone();
        }
        let mut peer = peer(&name);
        peer.signer = Some(self.signer(&name));
        if let Some((lease, alive)) = self.leases.locked().get(&name) {
            (peer.lease, peer.alive) = (*lease, *alive);
        }
        let dir = self
            .dirs
            .locked()
            .entry(name.clone())
            .or_insert_with(|| support::folder(&self.kit, &format!("requests-{name}")))
            .clone();
        let refs = Arc::new(FakeRefs {
            world: self.f.world.clone(),
            forge: self.forge.clone(),
            own: Mutex::default(),
            pushed: Mutex::default(),
            headless: Mutex::default(),
            lagging: Mutex::default(),
            moved: Mutex::default(),
            unanswered: Mutex::default(),
            reflogs: Mutex::default(),
            racing: Mutex::default(),
        });
        let pulls = Pulls::new(
            refs.clone(),
            &dir,
            Some(Arc::new(Stamped {
                world: self.f.world.clone(),
                forge: self.forge.clone(),
                spent: self.spent.clone(),
            })),
            Kept::new(&dir.join("state")),
            self.discovery.get(),
            peer.clone(),
        );
        let host = Arc::new(Host {
            peer,
            refs,
            pulls,
            dir,
        });
        self.hosts.locked().insert(name, host.clone());
        host
    }

    /// This host's process starts afresh: what it held in memory is gone,
    /// and what it keeps on disk, the host's state, stands.
    fn restart(&self) {
        let name = self.here.locked().clone();
        self.hosts.locked().remove(&name);
    }

    /// The next commands run on host `name`, signing as its signer.
    fn be(&self, name: &str) {
        *self.here.locked() = name.into();
        self.f.world.be_host(name);
        self.f.world.signs_as(&self.signer(name));
    }

    /// The signer host `name` signs as: its own name, unless set otherwise.
    fn signer(&self, name: &str) -> String {
        self.signers
            .locked()
            .get(name)
            .cloned()
            .unwrap_or_else(|| name.into())
    }

    /// Host `name` signs as `signer`, set before its first command.
    fn signs(&self, name: &str, signer: &str) {
        self.signers.locked().insert(name.into(), signer.into());
    }

    /// Host `name` keeps main: a round of it takes the lead. The next
    /// commands run on it.
    fn leads(&self, name: &str) {
        self.be(name);
        let peer = self.host().peer.clone();
        self.f.sluice().as_peer(peer).step("main").unwrap();
        assert_eq!(self.lead().as_deref(), Some(name));
    }

    /// The pull requests into `main` this host follows, by number, as its
    /// forge state keeps them; `null` where it keeps none.
    fn follows(&self) -> Value {
        let path = self.host().dir.join("state/forge/follows/o/r/main.json");
        std::fs::read(path)
            .ok()
            .and_then(|b| serde_json::from_slice::<Value>(&b).ok())
            .map_or(Value::Null, |v| v["requests"].clone())
    }

    /// This host's next follow of pull request `n` into `main` reads it
    /// from GitHub, as if no process of the host had read it within a
    /// quarter of `discovery`.
    fn follow_due(&self, n: u64) {
        let path = self.host().dir.join("state/forge/follows/o/r/main.json");
        let mut v: Value = serde_json::from_slice(&std::fs::read(&path).unwrap()).unwrap();
        v["requests"][n.to_string()]["read_at"] = Value::Null;
        std::fs::write(&path, v.to_string()).unwrap();
    }

    /// sluice's check on `head`, pull request `n`'s, as another host's
    /// sluice left it, on GitHub alone; this host's next follow of the
    /// request reads it.
    fn posted_elsewhere(&self, n: u64, head: &str, status: Status, title: &str, summary: &str) {
        let posting = Posting {
            status,
            title: title.into(),
            summary: summary.into(),
            text: None,
        };
        self.posting_elsewhere(n, head, &posting);
    }

    fn posting_elsewhere(&self, n: u64, head: &str, posting: &Posting) {
        let run = self.forge.posted(&repo(), head).unwrap().map(|r| r.id);
        self.gh()
            .post_named(&repo(), head, "sluice", run, posting)
            .unwrap();
        self.follow_due(n);
    }

    /// sluice's check on `head`, pull request `n`'s, as host B posts it
    /// while B holds the request as `submission`, next on main.
    fn held_there(&self, n: u64, head: &str, submission: u64) {
        self.posting_elsewhere(n, head, &queued_on_b(submission));
    }

    /// The hosts' `[forge] discovery` is `every`, set before any host runs a
    /// command.
    fn discovery(&self, every: Duration) {
        self.discovery.set(every);
        self.hosts.locked().clear();
    }

    /// The host main's records name as keeping it; `None` where none does.
    fn lead(&self) -> Option<String> {
        let snap = self.f.sluice().seams().state.read("main").unwrap();
        sluice_core::line::Line::load("main", snap)
            .unwrap()
            .doc
            .lead
    }

    /// How many times GitHub was asked `what`, as [`FileForge::calls`]
    /// names it.
    fn calls(&self, what: &str) -> usize {
        self.forge.calls(what)
    }

    /// GitHub, each change to it stamped at this test's time.
    fn gh(&self) -> &FileForge {
        self.forge.stamp_at(self.f.world.now());
        &self.forge
    }

    /// The submissions from pull request `n`, after `steps` more rounds.
    fn of_after(&self, n: u64, steps: usize) -> Vec<Value> {
        for _ in 0..steps {
            self.step();
        }
        self.of(n)
    }

    /// Step until `done` holds, twenty rounds at most.
    fn step_until(&self, what: &str, done: impl Fn(&OnGitHub) -> bool) {
        for _ in 0..20 {
            if done(self) {
                return;
            }
            self.step();
        }
        assert!(done(self), "never {what}: {:?}", self.subs());
    }

    /// The comments on pull request `n`.
    fn comments(&self, n: u64) -> Vec<String> {
        self.forge
            .held()
            .unwrap()
            .comments
            .get(&n)
            .into_iter()
            .flatten()
            .map(|c| c.body.clone())
            .collect()
    }

    /// The report comment on pull request `n`.
    fn report(&self, n: u64) -> Option<String> {
        self.comments(n)
            .into_iter()
            .find(|c| c.starts_with("<!-- sluice-report: main -->"))
    }

    /// sluice's check named `name` on `head`: its status and title.
    fn check(&self, head: &Rev, name: &str) -> Option<(Status, String)> {
        let held = self.forge.held().unwrap();
        let p = held.posted.get(&head.0)?.iter().find(|p| p.name == name)?;
        Some((p.posting.status, p.posting.title.clone()))
    }

    /// The text of sluice's check named `name` on `head`.
    fn text(&self, head: &Rev, name: &str) -> Option<String> {
        let held = self.forge.held().unwrap();
        let p = held.posted.get(&head.0)?.iter().find(|p| p.name == name)?;
        p.posting.text.clone()
    }

    /// How many times sluice's check runs were posted.
    fn posts(&self) -> usize {
        self.forge.held().unwrap().posts.len()
    }

    /// The host's interval passes, so what it last read of a request it
    /// follows is read again.
    fn interval_passes(&self) {
        self.f
            .world
            .advance(chrono::Duration::from_std(self.discovery.get()).unwrap());
    }

    /// A second passes, so what is done next is later, to the second
    /// GitHub and the records keep, than what was done before.
    fn a_second_passes(&self) {
        self.f.world.advance(chrono::Duration::seconds(2));
    }

    /// `sluice <args>` on this host: its exit and what it said.
    fn sluice(&self, args: &[&str]) -> (i32, String) {
        self.sluice_pausing(args, &Rounds(Cell::new(0)))
    }

    /// What GitHub does by itself: an open pull request whose head `main`
    /// holds now reads merged.
    fn github_merges(&self) {
        let main = self.f.world.tip("main");
        for p in self.forge.held().unwrap().pulls {
            if p.open && !p.head.is_empty() && self.f.world.is_ancestor(&Rev::new(p.head), &main) {
                self.gh().merge(p.number).unwrap();
            }
        }
    }

    /// [`OnGitHub::sluice`], each of its pauses `pause`.
    fn sluice_pausing(&self, args: &[&str], pause: &dyn Pause) -> (i32, String) {
        self.sluice_from(".", args, pause)
    }

    /// `sluice withdraw <id>` by `who` in worktree `w`.
    fn withdraw_in(&self, w: &str, id: &str, who: &str) -> (i32, String) {
        let args = ["withdraw", id, "--as", who];
        self.sluice_from(w, &args, &Rounds(Cell::new(0)))
    }

    /// [`OnGitHub::sluice_pausing`], run in the folder `at`.
    fn sluice_from(&self, at: &str, args: &[&str], pause: &dyn Pause) -> (i32, String) {
        self.github_merges();
        self.forge.stamp_at(self.f.world.now());
        let mut cli =
            Cli::try_parse_from(std::iter::once("sluice").chain(args.iter().copied())).unwrap();
        cli.worktree = at.into();
        let here = self.host();
        let mut host = support::FakeHost::new(self.f.world.clone(), 0);
        host.peer = here.peer.clone();
        let seams = self.f.seams();
        let drivers = Drivers {
            sessions: seams.driver,
            pulls: &here.pulls,
        };
        let mut out = Vec::new();
        let code = run(
            cli,
            sluice_core::Seams {
                driver: &drivers,
                ..seams
            },
            &host,
            &(),
            &here.pulls,
            &self.f.clock,
            pause,
            &mut out,
        )
        // An error ends the command with sluice's own exit, its words
        // last, as the binary ends it.
        .unwrap_or_else(|e| {
            writeln!(out, "sluice: {e:#}").unwrap();
            sluice::INTERNAL
        });
        (code, String::from_utf8(out).unwrap())
    }

    /// One round of `main`, its pull requests taken in first, the host's
    /// interval past since it last asked GitHub, as the host process runs a
    /// step: each cause its intake met, which a step says as a warning.
    fn round(&self) -> Vec<String> {
        self.f
            .world
            .advance(chrono::Duration::from_std(self.discovery.get()).unwrap());
        self.github_merges();
        self.forge.stamp_at(self.f.world.now());
        let here = self.host();
        let seams = self.f.seams();
        let drivers = Drivers {
            sessions: seams.driver,
            pulls: &here.pulls,
        };
        let s = sluice_core::Sluice::new(
            sluice_core::Seams {
                driver: &drivers,
                ..seams
            },
            &self.f.clock,
        )
        .as_peer(here.peer.clone());
        let stepped = sluice::host_process::pass::step(&s, &here.pulls, &self.f.clock, "main")
            .unwrap_or_else(|e| panic!("a round of main: {e:#}"));
        stepped["warnings"]
            .as_array()
            .into_iter()
            .flatten()
            .filter_map(|w| w.as_str().map(str::to_string))
            .collect()
    }

    /// One round of `main`, which meets nothing.
    fn step(&self) {
        let warned = self.round();
        assert!(warned.is_empty(), "{warned:?}");
    }

    /// A session's worktree on `unit/<name>` off `main`, with one commit
    /// of `changes`, its message `Change <the first path>`.
    fn session(&self, name: &str, changes: &[(&str, &str)]) -> String {
        let w = self.worktree(name);
        self.commit_in(&w, changes);
        w
    }

    /// A session's worktree on `unit/<name>` off `main`, with no commit.
    fn worktree(&self, name: &str) -> String {
        self.worktree_on(&format!("unit/{name}"))
    }

    /// A session's worktree on the new branch `branch` off `main`, with no
    /// commit; its agent is named by its branch.
    fn worktree_on(&self, branch: &str) -> String {
        self.f
            .world
            .session(branch, branch, &self.f.world.tip("main"));
        branch.to_string()
    }

    /// A commit in the worktree `w` of `changes`; returns the new head.
    fn commit_in(&self, w: &str, changes: &[(&str, &str)]) -> Rev {
        let changes: Vec<(&str, Option<&str>)> =
            changes.iter().map(|(p, c)| (*p, Some(*c))).collect();
        self.commit(w, &changes, &format!("Change {}", changes[0].0))
    }

    /// A commit in the worktree `w` writing `path`, its message `message`;
    /// returns the new head.
    fn commit_message(&self, w: &str, path: &str, message: &str) -> Rev {
        self.commit(w, &[(path, Some(&format!("{path}\n")))], message)
    }

    fn commit(&self, w: &str, changes: &[(&str, Option<&str>)], message: &str) -> Rev {
        let at = self.f.seams().driver.session(w).unwrap().head;
        let head = self.f.world.work_saying(&at, changes, message);
        self.moves(w, &head);
        head
    }

    /// The worktree `w`'s branch stands at `head` from now on, as this
    /// host's reflog of it says.
    fn moves(&self, w: &str, head: &Rev) {
        self.f.world.session(w, w, head);
        let host = self.host();
        let mut logs = host.refs.reflogs.locked();
        logs.entry(w.into()).or_default().push(head.clone());
    }

    /// The worktree `w` rebased: its work is one commit of `changes` on
    /// `main`, which holds none of what its branch held. Returns its head.
    fn rebase(&self, w: &str, changes: &[(&str, Option<&str>)]) -> Rev {
        let main = self.f.world.tip("main");
        let head = self
            .f
            .world
            .work_saying(&main, changes, "The same, rebased");
        self.moves(w, &head);
        head
    }

    /// Somebody else pushes a commit of `message` on top of pull request
    /// `n`'s head to its branch; returns it.
    fn pushed_by_another(&self, n: u64, message: &str) -> Rev {
        let at = Rev::new(self.forge.pull(&repo(), n).unwrap().unwrap().head);
        let theirs = [("lock.txt", Some("fixed\n"))];
        let head = self.f.world.work_saying(&at, &theirs, message);
        self.gh().push(n, &head.0).unwrap();
        head
    }

    /// `sluice submit main <args>` from the worktree `w`: its exit and
    /// what it said.
    fn submit(&self, w: &str, args: &[&str]) -> (i32, String) {
        let mut all = vec!["submit", "main", "--worktree", w];
        all.extend(args);
        self.sluice(&all)
    }

    /// [`OnGitHub::submit`], which must take the work.
    fn submitted(&self, w: &str, args: &[&str]) -> String {
        let (code, said) = self.submit(w, args);
        assert_eq!(code, 0, "{said}");
        said
    }

    /// The pull request from `head_ref`, as GitHub holds it now.
    fn pull_from(&self, head_ref: &str) -> Pull {
        self.forge
            .by_ref(head_ref)
            .unwrap()
            .unwrap_or_else(|| panic!("no pull request from {head_ref}"))
    }

    /// A commit of `changes` in the worktree `w`, pushed to GitHub by git
    /// alone, as a fix another submission lands on its branch would be: no
    /// submit pushes it. Returns the new head.
    fn push_from(&self, w: &str, changes: &[(&str, &str)]) -> Rev {
        let head = self.commit_in(w, changes);
        self.gh().pushed(w, &head.0).unwrap();
        head
    }

    /// The revision last pushed to GitHub's `branch`.
    fn pushed(&self, branch: &str) -> Option<Rev> {
        self.host()
            .refs
            .pushed
            .locked()
            .iter()
            .rev()
            .find(|(b, _)| b == branch)
            .map(|(_, r)| r.clone())
    }

    /// GitHub serves no head for pull request `n`, its branch gone, or, with
    /// `false`, serves it again, its branch pushed again.
    fn headless(&self, n: u64, gone: bool) {
        let host = self.host();
        let mut headless = host.refs.headless.locked();
        match gone {
            true => headless.insert(n),
            false => headless.remove(&n),
        };
    }

    /// GitHub holds pull request `n`'s `refs/pull/<n>/head` at `at` from
    /// now on, whatever head its API names.
    fn lags(&self, n: u64, at: &Rev) {
        self.host().refs.lagging.locked().insert(n, at.clone());
    }

    /// GitHub holds `branch` at `at`, whatever head its API names for the
    /// pull request from it.
    fn branch_moved(&self, branch: &str, at: &Rev) {
        self.host()
            .refs
            .moved
            .locked()
            .insert(branch.into(), at.clone());
    }

    /// `main`'s submissions.
    fn subs(&self) -> Vec<Value> {
        let (code, out) = self.sluice(&["status", "main", "--json", "--all"]);
        assert_eq!(code, 0, "{out}");
        let v: Value = serde_json::from_str(&out).unwrap();
        v["submissions"].as_array().cloned().unwrap_or_default()
    }

    /// The submissions from pull request `n`.
    fn of(&self, n: u64) -> Vec<Value> {
        let place = format!("pull/{n}");
        self.subs()
            .into_iter()
            .filter(|s| s["from"]["worktree"] == place.as_str())
            .collect()
    }

    /// A branch of the repository off `main` with one commit of `changes`;
    /// returns its head.
    fn branch(&self, changes: &[(&str, Option<&str>)]) -> Rev {
        self.f.world.work(&self.f.world.tip("main"), changes)
    }

    /// A person opens a pull request into `main` from `name`, a branch of
    /// the repository with one commit of `changes`; returns its number and
    /// head.
    fn by_hand(&self, name: &str, changes: &[(&str, Option<&str>)], draft: bool) -> (u64, Rev) {
        let head = self.branch(changes);
        let n = self
            .forge
            .open_by("person", "main", name, &head.0, draft, None)
            .unwrap();
        (n, head)
    }

    /// [`OnGitHub::by_hand`], out of draft and offered: somebody who may
    /// push approved it at its head.
    fn by_hand_offered(&self, name: &str, changes: &[(&str, Option<&str>)]) -> (u64, Rev) {
        let (n, head) = self.by_hand(name, changes, false);
        self.approve(n);
        (n, head)
    }

    /// A commit on top of pull request `n`'s head, pushed to its branch;
    /// returns the new head.
    fn push_more(&self, n: u64, path: &str) -> Rev {
        let at = Rev::new(self.forge.pull(&repo(), n).unwrap().unwrap().head);
        let head = self.f.world.work(&at, &[(path, Some("more\n"))]);
        self.gh().push(n, &head.0).unwrap();
        head
    }

    /// How many of `main`'s combinations, as its records hold them, hold
    /// submission `id`.
    fn holding(&self, id: u64) -> usize {
        let snap = self.f.sluice().seams().state.read("main").unwrap();
        let doc = sluice_core::line::Line::load("main", snap).unwrap().doc;
        doc.candidates
            .iter()
            .filter(|c| c.submissions.contains(&id))
            .count()
    }

    /// What sluice's check on `head` reads: its status, title and
    /// summary.
    fn posted(&self, head: &Rev) -> Option<(Status, String, String)> {
        let held = self.forge.held().unwrap();
        let p = held
            .posted
            .get(&head.0)?
            .iter()
            .find(|p| p.name == "sluice")?;
        Some((
            p.posting.status,
            p.posting.title.clone(),
            p.posting.summary.clone(),
        ))
    }
}

// ---------------------------------------------------------------------------
// pull-request-intake
// ---------------------------------------------------------------------------

/// The check that holds a submit's word for a head into `main`.
const WORD: &str = "sluice / submit into main";

impl OnGitHub {
    /// The fields of the word a submit left on `head`, as sluice's check
    /// there holds them; `null` where none does.
    fn word(&self, head: &Rev) -> Value {
        let held = self.forge.held().unwrap();
        let mut on = held.posted.get(&head.0).into_iter().flatten();
        let word = on.rfind(|p| p.name == WORD);
        word.map_or(Value::Null, |p| {
            let (_, block) = p.posting.summary.split_once("<!-- sluice:submit ").unwrap();
            serde_json::from_str(block.strip_suffix(" -->").unwrap()).unwrap()
        })
    }

    /// The worktree `w` is `agent`'s from now on, at the head it has.
    fn agent(&self, w: &str, agent: &str) -> Rev {
        let head = self.f.seams().driver.session(w).unwrap().head;
        self.f.world.session(w, agent, &head);
        head
    }
}

/// A submit's word: the head submitted has one check of sluice's, neutral,
/// titled by who submitted, whose block holds the pull request, the head, the
/// branch, the submitter and the priority, and offers it. The same submit again writes
/// it no second time, one at another priority writes the same check anew,
/// and a new head has a word of its own.
#[test]
fn a_submit_writes_its_word_on_the_head() {
    support::in_kit(|kit| {
        let g = OnGitHub::new(&kit, "reviews = 1");
        let w = g.session("word", &[("w.txt", "w\n")]);
        let head = g.agent(&w, "crw-1");
        g.submitted(&w, &["--no-wait", "--priority", "5"]);
        assert_eq!(
            g.check(&head, WORD),
            Some((Status::Neutral, "submitted by crw-1".to_string()))
        );
        let n = g.pull_from(&w).number;
        let word = |head: &Rev, priority: i64| {
            serde_json::json!({
                "request": n, "head": head.0, "into": "main", "by": "crw-1", "priority": priority,
                "group": null, "offers": true,
            })
        };
        assert_eq!(g.word(&head), word(&head, 5));
        let words = |g: &OnGitHub| {
            let posts = g.forge.held().unwrap().posts;
            posts.iter().filter(|(_, name, _)| name == WORD).count()
        };
        assert_eq!(words(&g), 1);
        g.submitted(&w, &["--no-wait", "--priority", "5"]);
        assert_eq!(words(&g), 1, "it stands as it was");
        g.submitted(&w, &["--no-wait"]);
        assert_eq!((words(&g), g.word(&head)), (2, word(&head, 0)));
        let held = g.forge.held().unwrap().posted[&head.0].clone();
        assert_eq!(held.iter().filter(|p| p.name == WORD).count(), 1);

        // A draft is marked ready once its head's word stands.
        g.gh().set_draft(n, true).unwrap();
        g.commit_in(&w, &[("w2.txt", "w\n")]);
        let next = g.agent(&w, "crw-1");
        g.submitted(&w, &["--no-wait"]);
        assert_eq!(g.word(&next), word(&next, 0));
        assert!(!g.is_draft(n));
    });
}

/// GitHub refuses the check that holds a submit's word: the submit fails,
/// saying that the head was pushed and is not offered, and marks nothing
/// ready, so no round takes the head; the same submit again offers it.
#[test]
fn a_submit_whose_word_github_refuses_offers_nothing() {
    support::in_kit(|kit| {
        let g = OnGitHub::new(&kit, "");
        g.f.world.hold_runs(true);
        let (w, n) = opened_by(&g, "person", "refused", "Renew the lock", "By hand");
        g.gh().set_draft(n, true).unwrap();
        let head = g.commit_in(&w, &[("r2.txt", "r\n")]);
        g.forge.refuse_posts_named(Some("sluice / submit into"));
        let (code, said) = g.submit(&w, &["--no-wait"]);
        assert_eq!(code, sluice::INTERNAL, "{said}");
        for part in [
            "is not offered",
            "GitHub refused sluice's record of the submit",
            "the same submit again offers it",
            &head.0[..7],
        ] {
            assert!(said.contains(part), "{part}: {said}");
        }
        assert_eq!(g.pull_from(&w).head, head.0, "it was pushed");
        assert!(g.is_draft(n));
        g.step();
        assert!(g.of(n).is_empty(), "{:?}", g.subs());

        g.forge.refuse_posts_named(None);
        g.submitted(&w, &["--no-wait"]);
        assert_eq!(g.word(&head)["offers"], true);
        assert!(!g.is_draft(n));
        g.step();
        assert_eq!(g.of(n).len(), 1, "{:?}", g.subs());
    });
}

/// Waiting for QA: approved and out of draft, it waits while `qa/approved`
/// has not passed on its head; once it passes, the next round submits it,
/// its agent the one who approved it.
#[test]
fn waiting_for_qa() {
    support::in_kit(|kit| {
        let g = OnGitHub::new(&kit, "reviews = 1\nchecks = [\"qa/approved\"]");
        let (n, head) = g.by_hand("unit/qa", &[("qa.txt", Some("qa\n"))], false);
        g.gh().review(n, "reviewer", "APPROVED", &head.0).unwrap();
        g.gh()
            .check(&head.0, "qa/approved", Standing::Pending)
            .unwrap();
        g.step();
        assert!(g.of(n).is_empty(), "{:?}", g.subs());
        g.gh()
            .check(&head.0, "qa/approved", Standing::Passed)
            .unwrap();
        g.step();
        let subs = g.of(n);
        assert_eq!(subs.len(), 1, "{subs:?}");
        assert_eq!(subs[0]["head"], head.0.as_str());
        assert_eq!(subs[0]["from"]["agent"], "reviewer");
    });
}

/// What a check that skipped a draft reads as in its request's title.
const SKIPPED: &str = "(skipped the draft: run it again)";

/// A check that skipped a draft and never runs again: marked ready at the
/// same commit, with no round of sluice's while it was a draft, the request
/// waits however many rounds run. Its check, its block's `waits_for`,
/// `sluice submit --status` and `sluice wait` name the check, and what a
/// person can do.
#[test]
fn a_check_that_skipped_a_draft_counts_for_nothing() {
    support::in_kit(|kit| {
        let g = OnGitHub::new(&kit, "checks = [\"qa/approved\"]");
        let (n, head) = g.by_hand("unit/skipped", &[("s.txt", Some("s\n"))], true);
        g.approve(n);
        g.gh()
            .check(&head.0, "qa/approved", Standing::Skipped)
            .unwrap();
        g.a_second_passes();
        g.gh().set_draft(n, false).unwrap();
        for _ in 0..3 {
            g.step();
        }
        assert!(g.of(n).is_empty(), "{:?}", g.subs());
        let (status, title, summary) = g.posted(&head).unwrap();
        assert_eq!(status, Status::Queued);
        assert_eq!(title, format!("waiting: needs qa/approved {SKIPPED}"));
        for said in [
            "Needs `qa/approved` on this commit",
            "Ask the system that posts `qa/approved` to run it again",
            "take `qa/approved` out of `checks` in main's policy",
        ] {
            assert!(summary.contains(said), "{summary}");
        }
        assert_eq!(
            pulls::queue_of(&summary).unwrap().waits_for,
            [format!("qa/approved {SKIPPED}")]
        );
        assert_eq!(g.calls(&format!("at/{head}")), 1, "asked once");
        let number = n.to_string();
        let (code, said) =
            g.sluice(&["wait", "main", "--pull-request", &number, "--timeout", "2s"]);
        assert_eq!(code, sluice::WAITING, "{said}");
        assert!(said.contains(&title), "{said}");
    });
}

/// `sluice submit --status` of a worktree whose request's check skipped it
/// as a draft names the check and what to do.
#[test]
fn a_submits_status_names_the_check_that_skipped() {
    support::in_kit(|kit| {
        let g = OnGitHub::new(&kit, "checks = [\"qa/approved\"]");
        let w = g.session("skips", &[("s.txt", "s\n")]);
        g.submitted(&w, &["--no-wait"]);
        let pull = g.pull_from("unit/skips");
        g.gh().set_draft(pull.number, true).unwrap();
        g.gh()
            .check(&pull.head, "qa/approved", Standing::Skipped)
            .unwrap();
        g.a_second_passes();
        g.gh().set_draft(pull.number, false).unwrap();
        g.step();
        let said = g.submitted(&w, &["--status"]);
        let title = format!("waiting: needs qa/approved {SKIPPED}");
        assert!(said.contains(&title), "{said}");
    });
}

/// A check that skipped a draft and runs again at the same commit counts by
/// its own result: running, the request waits for it as for any check, and
/// passed, the next round submits it.
#[test]
fn a_check_run_again_after_the_draft_counts() {
    support::in_kit(|kit| {
        let g = OnGitHub::new(&kit, "checks = [\"qa/approved\"]");
        let (n, head) = g.by_hand("unit/again", &[("a.txt", Some("a\n"))], true);
        g.approve(n);
        g.gh()
            .check(&head.0, "qa/approved", Standing::Skipped)
            .unwrap();
        g.step();
        g.gh().set_draft(n, false).unwrap();
        g.step();
        assert!(g.of(n).is_empty(), "{:?}", g.subs());
        // The system posts a run anew of its one check on the commit.
        g.gh()
            .check(&head.0, "qa/approved", Standing::Pending)
            .unwrap();
        g.step();
        assert_eq!(g.posted(&head).unwrap().1, "waiting: needs qa/approved");
        g.gh()
            .check(&head.0, "qa/approved", Standing::Passed)
            .unwrap();
        g.step();
        assert_eq!(g.of(n).len(), 1, "{:?}", g.subs());
    });
}

/// Two systems' checks, one passed on the draft and one skipped it: the
/// request waits for the one that skipped alone.
#[test]
fn of_two_systems_the_one_that_skipped_is_waited_for() {
    support::in_kit(|kit| {
        let g = OnGitHub::new(&kit, "checks = [\"ci\", \"qa/approved\"]");
        let (n, head) = g.by_hand("unit/two", &[("t.txt", Some("t\n"))], true);
        g.approve(n);
        g.gh().check(&head.0, "ci", Standing::Passed).unwrap();
        g.gh()
            .check(&head.0, "qa/approved", Standing::Skipped)
            .unwrap();
        g.a_second_passes();
        g.gh().set_draft(n, false).unwrap();
        g.step();
        assert!(g.of(n).is_empty(), "{:?}", g.subs());
        assert_eq!(
            g.posted(&head).unwrap().1,
            format!("waiting: needs qa/approved {SKIPPED}")
        );
    });
}

/// A request that was never a draft: a check that skipped its commit counts
/// as passed, and no push of its branch is asked for.
#[test]
fn a_skip_on_a_request_never_a_draft_counts_as_passed() {
    support::in_kit(|kit| {
        let g = OnGitHub::new(&kit, "checks = [\"qa/approved\"]");
        let (n, head) = g.by_hand_offered("unit/never", &[("n.txt", Some("n\n"))]);
        g.gh()
            .check(&head.0, "qa/approved", Standing::Skipped)
            .unwrap();
        g.step();
        assert_eq!(g.of(n).len(), 1, "{:?}", g.subs());
        assert_eq!(g.calls("arrived/unit/never"), 0);
    });
}

/// A commit pushed once the request was ready was never in a draft, so a
/// skip of it counts as passed.
#[test]
fn a_skip_on_a_commit_pushed_after_the_draft_counts_as_passed() {
    support::in_kit(|kit| {
        let g = OnGitHub::new(&kit, "checks = [\"qa/approved\"]");
        let (n, old) = g.by_hand("unit/newer", &[("o.txt", Some("o\n"))], true);
        g.gh()
            .check(&old.0, "qa/approved", Standing::Skipped)
            .unwrap();
        g.gh().set_draft(n, false).unwrap();
        g.a_second_passes();
        let new = g.push_more(n, "o2.txt");
        g.approve(n);
        g.gh()
            .check(&new.0, "qa/approved", Standing::Skipped)
            .unwrap();
        g.step();
        let subs = g.of(n);
        assert_eq!(subs.len(), 1, "{subs:?}");
        assert_eq!(subs[0]["head"], new.0.as_str());
    });
}

/// Where GitHub names no push of the head, a request that was a draft waits.
#[test]
fn a_skip_waits_where_github_does_not_say_when_the_commit_arrived() {
    support::in_kit(|kit| {
        let g = OnGitHub::new(&kit, "checks = [\"qa/approved\"]");
        let (n, _) = g.by_hand("unit/unsaid", &[("u.txt", Some("u\n"))], true);
        g.gh().set_draft(n, false).unwrap();
        g.a_second_passes();
        let new = g.push_more(n, "u2.txt");
        g.approve(n);
        g.gh()
            .check(&new.0, "qa/approved", Standing::Skipped)
            .unwrap();
        g.forge
            .change(|h| {
                h.pushes.clear();
                Ok(())
            })
            .unwrap();
        g.step();
        assert!(g.of(n).is_empty(), "{:?}", g.subs());
        assert_eq!(
            g.posted(&new).unwrap().1,
            format!("waiting: needs qa/approved {SKIPPED}")
        );
    });
}

/// A commit an earlier request held as a draft, closed since: a second
/// request from the branch, never a draft itself, waits on the skip too.
#[test]
fn a_skip_of_an_earlier_requests_draft_counts_for_nothing() {
    support::in_kit(|kit| {
        let g = OnGitHub::new(&kit, "checks = [\"qa/approved\"]");
        let (first, head) = g.by_hand("unit/twice", &[("w.txt", Some("w\n"))], true);
        g.gh()
            .check(&head.0, "qa/approved", Standing::Skipped)
            .unwrap();
        g.gh().close(first).unwrap();
        let n = g
            .gh()
            .open_by("person", "main", "unit/twice", &head.0, false, None)
            .unwrap();
        g.approve(n);
        g.step();
        assert!(g.of(n).is_empty(), "{:?}", g.subs());
        assert_eq!(g.shows(n), format!("waiting: needs qa/approved {SKIPPED}"));
    });
}

/// A draft waits, approved and every condition holding, until it is marked
/// ready.
#[test]
fn a_draft_waits() {
    support::in_kit(|kit| {
        let g = OnGitHub::new(&kit, "");
        let (n, head) = g.by_hand("unit/draft", &[("d.txt", Some("d\n"))], true);
        g.approve(n);
        g.step();
        g.step();
        assert!(g.of(n).is_empty(), "{:?}", g.subs());
        assert_eq!(g.posted(&head).unwrap().1, "waiting: a draft");
        g.gh().set_draft(n, false).unwrap();
        g.step();
        assert_eq!(g.of(n).len(), 1, "{:?}", g.subs());
    });
}

/// The words of a request that waits for its head's word.
const NEEDS_A_WORD: &str = "waiting: needs a submit or an approval";

/// A pull request opened by hand, ready, whose description names an agent as
/// a submit writes it: no round submits it with every condition holding,
/// whoever wrote the mark, and its check says what offers it
/// (`sluice-submits-in-a-submitters-name-only-on-that-submitters-act`).
#[test]
fn a_request_marked_by_hand_waits_for_a_word() {
    support::in_kit(|kit| {
        let g = OnGitHub::new(&kit, "reviews = 0");
        let (n, head) = g.by_hand("unit/marked", &[("m.txt", Some("m\n"))], false);
        g.gh()
            .edit(&repo(), n, None, "Work.\n\n<!-- sluice: agent=crw-1 -->")
            .unwrap();
        let subs = g.of_after(n, 3);
        assert!(subs.is_empty(), "{subs:?}");
        let (status, title, summary) = g.posted(&head).unwrap();
        assert_eq!((status, title.as_str()), (Status::Queued, NEEDS_A_WORD));
        assert!(
            summary.contains("`sluice submit main` from `unit/marked`")
                && summary.contains("somebody who may push approves it")
                && summary.contains(r#""waits_for":["a submit or an approval"]"#),
            "{summary}"
        );
        assert!(!g.is_draft(n), "sluice drafts no request a person opened");
    });
}

/// A pull request opened by hand, ready, waits, and once somebody who may
/// push approves its head the next round submits it with no `sluice submit`
/// run for it, in the approver's name, from the place `pull/<n>` and the
/// branch it was opened from
/// (`a-pull-requests-submission-is-the-worktrees-on-the-branch-it-was-opened-from`),
/// with no path.
#[test]
fn a_pull_request_opened_by_hand() {
    support::in_kit(|kit| {
        let g = OnGitHub::new(&kit, "reviews = 0");
        let (n, head) = g.by_hand("unit/hand", &[("h.txt", Some("h\n"))], false);
        g.step();
        assert!(g.of(n).is_empty(), "{:?}", g.subs());
        assert_eq!(g.shows(n), NEEDS_A_WORD);
        g.approve(n);
        g.step();
        let subs = g.of(n);
        assert_eq!(subs.len(), 1, "{subs:?}");
        assert_eq!(subs[0]["head"], head.0.as_str());
        assert_eq!(subs[0]["from"]["agent"], "reviewer");
        assert_eq!(subs[0]["from"]["worktree"], format!("pull/{n}"));
        assert_eq!(subs[0]["from"]["head"], "unit/hand");
        assert!(subs[0]["from"].get("path").is_none());
    });
}

/// A description names neither the agent nor the priority: marks added by
/// hand give a request offered by an approval neither, and a submit's marks
/// taken out leave its word as it was.
#[test]
fn a_description_names_neither_the_agent_nor_the_priority() {
    support::in_kit(|kit| {
        let g = OnGitHub::new(&kit, "reviews = 1");
        g.f.world.hold_runs(true);
        let (hand, _) = g.by_hand("unit/hand", &[("h.txt", Some("h\n"))], false);
        g.gh()
            .describe(
                hand,
                "Work.\n\n<!-- sluice: agent=crw-9 -->\n<!-- sluice: priority=9 -->",
            )
            .unwrap();
        let w = g.session("own", &[("own.txt", "own\n")]);
        g.agent(&w, "crw-1");
        g.submitted(&w, &["--no-wait", "--priority", "5"]);
        let own = g.pull_from(&w).number;
        g.gh().describe(own, "Work.").unwrap();
        for (n, agent, priority) in [(hand, "reviewer", 0), (own, "crw-1", 5)] {
            g.approve(n);
            g.step();
            let subs = g.of(n);
            assert_eq!(subs.len(), 1, "{subs:?}");
            assert_eq!(subs[0]["from"]["agent"], agent, "{subs:?}");
            assert_eq!(priority_of(&subs[0]), priority, "{subs:?}");
        }
    });
}

/// A bot's request that a submit offered at one head is taken there, and
/// not at the next head the bot pushes, which nobody offered.
#[test]
fn a_bots_request_submitted_at_one_head_is_not_taken_at_the_next() {
    support::in_kit(|kit| {
        let g = OnGitHub::new(&kit, "");
        g.f.world.hold_runs(true);
        let (w, n) = opened_by(&g, "renewer[bot]", "renew", "Renew the lock", "Renew");
        g.submitted(&w, &["--no-wait"]);
        assert_eq!(g.of(n).len(), 1, "{:?}", g.subs());
        g.push_from(&w, &[("next.txt", "next\n")]);
        let subs = g.of_after(n, 3);
        assert_eq!(subs.len(), 1, "{subs:?}");
        assert_eq!(subs[0]["state"], "withdrawn", "{subs:?}");
        assert_eq!(g.shows(n), NEEDS_A_WORD);
        assert!(
            !g.is_draft(n),
            "another bot's request is no draft of sluice's"
        );
    });
}

/// A ready mark offers no new head: a commit no submit pushed moves the head
/// of a submit's request, and a person marks it ready. It waits for a word,
/// ready, until an approval of that head is one.
#[test]
fn a_ready_mark_on_a_new_head_offers_nothing() {
    support::in_kit(|kit| {
        let g = OnGitHub::new(&kit, "reviews = 0");
        g.f.world.hold_runs(true);
        let w = g.session("moved", &[("m.txt", "m\n")]);
        g.submitted(&w, &["--no-wait"]);
        let n = g.pull_from(&w).number;
        let new = g.push_from(&w, &[("fix.txt", "a fix\n")]);
        g.step();
        assert!(g.is_draft(n));
        g.a_second_passes();
        g.gh().set_draft(n, false).unwrap();
        let subs = g.of_after(n, 3);
        assert_eq!(subs.len(), 1, "{subs:?}");
        assert_eq!(g.shows(n), NEEDS_A_WORD);
        assert!(!g.is_draft(n), "the person's ready mark stands");
        g.approve(n);
        let subs = g.of_after(n, 1);
        assert_eq!(subs.len(), 2, "{subs:?}");
        assert_eq!(subs[1]["head"], new.0.as_str());
        assert_eq!(subs[1]["from"]["agent"], "reviewer");
    });
}

/// A word is for one branch: a request whose base a person changes to `main`
/// has none there by a submit's record into `bolt/x`, nor by an approval
/// given before the change, which GitHub keeps. A new approval is one.
#[test]
fn another_base_has_no_word() {
    support::in_kit(|kit| {
        let g = OnGitHub::with_bolt(&kit);
        let open = |name: &str, file: &str| {
            let head = g.branch(&[(file, Some("x\n"))]);
            let n = g
                .gh()
                .open_by("person", "bolt/x", name, &head.0, false, None)
                .unwrap();
            (n, head)
        };
        let (submitted, head) = open("unit/submitted", "s.txt");
        g.gh()
            .post_named(
                &repo(),
                &head.0,
                "sluice / submit into bolt/x",
                None,
                &word_posting(submitted, &head, "bolt/x"),
            )
            .unwrap();
        let (approved, _) = open("unit/approved", "a.txt");
        g.approve(approved);
        g.a_second_passes();
        for n in [submitted, approved] {
            g.gh().set_base(n, "main").unwrap();
        }
        for _ in 0..2 {
            g.step();
        }
        for n in [submitted, approved] {
            assert!(g.of(n).is_empty(), "{:?}", g.subs());
            assert_eq!(g.shows(n), NEEDS_A_WORD, "#{n}");
        }
        g.a_second_passes();
        g.approve(approved);
        g.step();
        assert_eq!(g.of(approved).len(), 1, "{:?}", g.subs());
        assert!(g.of(submitted).is_empty(), "{:?}", g.subs());
    });
}

/// A word is for one pull request: a submit offered `#1`'s head, the
/// operator withdrew it and `#1` was closed. A second request that somebody
/// opens from the same branch at the same head has no word until it is
/// offered itself.
#[test]
fn a_second_request_at_a_submitted_head_has_no_word() {
    support::in_kit(|kit| {
        let g = OnGitHub::new(&kit, "");
        g.f.world.hold_runs(true);
        let w = g.session("twice", &[("t.txt", "t\n")]);
        g.submitted(&w, &["--no-wait"]);
        let first = g.pull_from(&w);
        let id = g.of_after(first.number, 1)[0]["id"]
            .as_u64()
            .unwrap()
            .to_string();
        let (code, said) = g.sluice(&["withdraw", &id, "--as", "operator"]);
        assert_eq!(code, 0, "{said}");
        g.step();
        g.gh().close(first.number).unwrap();
        g.step();
        let again = g
            .gh()
            .open_by("reader", "main", &w, &first.head, false, None)
            .unwrap();
        assert!(g.of_after(again, 2).is_empty(), "{:?}", g.subs());
        assert_eq!(g.shows(again), NEEDS_A_WORD);
        g.submitted(&w, &["--no-wait"]);
        assert_eq!(g.of_after(again, 1).len(), 1, "{:?}", g.subs());
    });
}

/// A submit's word as its check holds it, for pull request `n` at `head`
/// into `branch`.
fn word_posting(n: u64, head: &Rev, branch: &str) -> Posting {
    let word = serde_json::json!({
        "request": n, "head": head.0, "into": branch, "by": "crw-1", "priority": 0, "group": null,
        "offers": true,
    });
    Posting {
        status: Status::Neutral,
        title: "submitted by crw-1".into(),
        summary: format!("Submitted.\n\n<!-- sluice:submit {word} -->"),
        text: None,
    }
}

/// A submit whose request waits for a review and for another system's check
/// keeps its word: once both hold the next round takes it, in the
/// submitter's name and at its priority, with no other submit.
#[test]
fn a_submit_that_waits_for_a_review_keeps_its_word() {
    support::in_kit(|kit| {
        let g = OnGitHub::new(&kit, "reviews = 1\nchecks = [\"qa/approved\"]");
        g.f.world.hold_runs(true);
        let w = g.session("kept", &[("k.txt", "k\n")]);
        let head = g.agent(&w, "crw-1");
        g.submitted(&w, &["--no-wait", "--priority", "5"]);
        let n = g.pull_from(&w).number;
        g.step();
        assert_eq!(g.shows(n), "waiting: needs 1 review, qa/approved");
        g.approve(n);
        g.step();
        assert_eq!(g.shows(n), "waiting: needs qa/approved");
        assert!(g.of(n).is_empty(), "{:?}", g.subs());
        g.gh()
            .check(&head.0, "qa/approved", Standing::Passed)
            .unwrap();
        g.step();
        let subs = g.of(n);
        assert_eq!(subs.len(), 1, "{subs:?}");
        assert_eq!(subs[0]["from"]["agent"], "crw-1");
        assert_eq!(priority_of(&subs[0]), 5);
    });
}

/// Host B leads main, and host A submits: B takes the request by the word on
/// its head, in A's submitter's name.
#[test]
fn the_host_that_leads_reads_another_hosts_word() {
    support::in_kit(|kit| {
        let g = OnGitHub::unled(&kit, "", "");
        g.f.world.hold_runs(true);
        let (w, pull) = g.opened_here_held_by_b("told");
        assert!(g.of(pull.number).is_empty(), "{:?}", g.subs());
        assert_eq!(g.word(&Rev::new(&pull.head))["by"], w.as_str());
        g.be("b");
        g.step();
        let subs = g.of(pull.number);
        assert_eq!(subs.len(), 1, "{subs:?}");
        assert_eq!(subs[0]["head"], pull.head.as_str());
        assert_eq!(subs[0]["from"]["agent"], w.as_str());
    });
}

/// A check of the word's name that another app posted, its block whole, is
/// no word, by the one query and where the request is read alone.
#[test]
fn another_apps_check_of_the_same_name_is_no_word() {
    support::in_kit(|kit| {
        let g = OnGitHub::new(&kit, "");
        let (n, head) = g.by_hand("unit/forged", &[("f.txt", Some("f\n"))], false);
        g.gh()
            .post_by_another_app(&head.0, WORD, &word_posting(n, &head, "main"))
            .unwrap();
        for alone in [false, true] {
            g.forge.refuse_query(alone);
            g.round();
            assert!(g.of(n).is_empty(), "alone: {alone}: {:?}", g.subs());
            assert_eq!(g.shows(n), NEEDS_A_WORD, "alone: {alone}");
        }
    });
}

/// A request from `bolt/x`, a branch sluice lands on, is offered by a submit
/// alone: approved and marked ready it waits, its check naming the submit,
/// and `sluice submit main --head bolt/x` offers it.
#[test]
fn a_bolts_request_is_offered_by_a_submit_alone() {
    support::in_kit(|kit| {
        let g = OnGitHub::with_bolt(&kit);
        g.f.world.hold_runs(true);
        let head = g.moved_on_github(&[("one.txt", Some("1\n"))]);
        let n = g
            .gh()
            .open_by("person", "main", "bolt/x", &head.0, true, None)
            .unwrap();
        g.approve(n);
        g.a_second_passes();
        g.gh().set_draft(n, false).unwrap();
        let subs = g.of_after(n, 2);
        assert!(subs.is_empty(), "{subs:?}");
        let (_, title, summary) = g.posted(&head).unwrap();
        assert_eq!(title, "waiting: needs a submit");
        assert!(
            summary.contains("`sluice submit main --head bolt/x`")
                && summary.contains("an approval does not offer it"),
            "{summary}"
        );
        let (code, said) = g.submit_by_name("bolt/x", &["--no-wait"]);
        assert_eq!(code, 0, "{said}");
        g.step();
        let subs = g.of(n);
        assert_eq!(subs.len(), 1, "{subs:?}");
        assert_eq!(subs[0]["head"], head.0.as_str());
    });
}

/// A pull request that no person opened, a bot's or one whose author GitHub
/// no longer names, waits for a word as a person's does: read by the one
/// query while it is ready and by the list alone while it is a draft, and
/// never submitted with every condition holding. A submit from its branch
/// offers it, in the submitter's name; so does an approval
/// (`a-ready-pull-request-is-its-persons-standing-offer`).
#[test]
fn a_request_no_person_opened_waits_for_a_submit() {
    for (author, draft) in [("renewer[bot]", false), ("renewer[bot]", true), ("", false)] {
        support::in_kit(move |kit| {
            let g = OnGitHub::new(&kit, "reviews = 0\nchecks = [\"qa/approved\"]");
            g.f.world.hold_runs(true);
            let (w, n) = opened_by(&g, author, "renew", "Renew the lock", "Renew");
            let head = Rev::new(g.pull_from(&w).head);
            g.gh().set_draft_by(author, n, draft).unwrap();
            g.gh()
                .check(&head.0, "qa/approved", Standing::Passed)
                .unwrap();
            for _ in 0..3 {
                g.step();
            }
            assert!(g.of(n).is_empty(), "{author:?}: {:?}", g.subs());
            let (shows, queries) = match draft {
                true => ("waiting: a draft", 0),
                false => (NEEDS_A_WORD, 3),
            };
            assert_eq!(g.shows(n), shows, "{author:?}");
            assert_eq!(
                (g.calls("query/main"), g.beside_reads(n, &head)),
                (queries, 0),
                "{author:?}"
            );

            g.submitted(&w, &["--no-wait"]);
            g.step();
            let subs = g.of(n);
            assert_eq!(subs.len(), 1, "{author:?}: {subs:?}");
            assert_eq!(subs[0]["head"], head.0.as_str());
            assert_eq!(subs[0]["from"]["agent"], w.as_str());
            assert_eq!(g.pull_from(&w).number, n);

            let (_, m) = opened_by(&g, author, "again", "Renew it again", "Renew");
            let head = g.forge.pull(&repo(), m).unwrap().unwrap().head;
            g.gh().set_draft(m, false).unwrap();
            g.gh()
                .check(&head, "qa/approved", Standing::Passed)
                .unwrap();
            g.approve(m);
            g.step();
            assert_eq!(g.of(m).len(), 1, "{author:?}: {:?}", g.subs());
        })
    }
}

/// Requests that wait for a word cost one query at each asking, whoever
/// opened them: nothing of any one is read alone, neither its reviews, its
/// checks nor its timeline.
#[test]
fn requests_that_wait_for_a_word_cost_one_query() {
    support::in_kit(|kit| {
        let g = OnGitHub::new(&kit, "");
        let waiting: Vec<(u64, Rev)> = ["person", "ann", "renewer[bot]"]
            .iter()
            .enumerate()
            .map(|(k, author)| {
                let head = g.branch(&[(&format!("{k}.txt"), Some("x\n"))]);
                let n = g
                    .gh()
                    .open_by(author, "main", &format!("unit/w{k}"), &head.0, false, None)
                    .unwrap();
                (n, head)
            })
            .collect();
        for asked in 1..=3 {
            g.step();
            assert_eq!(g.calls("query/main"), asked);
        }
        for (n, head) in &waiting {
            assert_eq!(g.shows(*n), NEEDS_A_WORD, "#{n}");
            assert_eq!(g.beside_reads(*n, head), 0, "#{n} read alone");
            assert_eq!(g.calls(&format!("posted/{head}")), 0, "#{n}");
        }
        // The query refused, each is read alone, past what the host keeps
        // as posted, so a word that arrived since is found.
        let (n, head) = &waiting[1];
        g.forge
            .post_named(
                &repo(),
                &head.0,
                WORD,
                None,
                &word_posting(*n, head, "main"),
            )
            .unwrap();
        g.forge.refuse_query(true);
        g.round();
        assert_eq!(g.of(*n).len(), 1, "{:?}", g.subs());
        assert_eq!(g.of(*n)[0]["from"]["agent"], "crw-1");
    });
}

/// A pull request that a submit opened, by sluice's own app, is the
/// submitter's offer: it waits for its conditions alone, and goes on once
/// they hold (`a-ready-pull-request-is-its-persons-standing-offer`).
#[test]
fn a_request_a_submit_opened_waits_for_its_conditions_alone() {
    support::in_kit(|kit| {
        let g = OnGitHub::new(&kit, "reviews = 1");
        g.f.world.hold_runs(true);
        let w = g.session("own", &[("own.txt", "own\n")]);
        g.submitted(&w, &["--no-wait"]);
        let pull = g.pull_from(&w);
        assert_eq!(pull.author, "sluice", "{pull:?}");
        g.step();
        let head = Rev::new(&pull.head);
        assert_eq!(g.posted(&head).unwrap().1, "waiting: needs 1 review");
        g.gh()
            .review(pull.number, "reviewer", "APPROVED", &pull.head)
            .unwrap();
        g.step();
        assert_eq!(g.of(pull.number).len(), 1, "{:?}", g.subs());
    });
}

/// The policy's `reviews`: an approval given on an earlier head
/// does not count.
#[test]
fn reviews_on_an_older_head_do_not_count() {
    support::in_kit(|kit| {
        let g = OnGitHub::new(&kit, "reviews = 1");
        let (n, old) = g.by_hand("unit/stale", &[("s.txt", Some("s\n"))], false);
        g.gh().review(n, "reviewer", "APPROVED", &old.0).unwrap();
        let new = g.push_more(n, "s2.txt");
        g.step();
        assert!(g.of(n).is_empty(), "{:?}", g.subs());
        assert_eq!(g.posted(&new).unwrap().1, "waiting: needs 1 review");
    });
}

/// The policy's `reviews`: an approval by somebody who may not push to the
/// repository counts for nothing, and one by somebody who may push counts,
/// where the one query reads them and where each request is read alone.
#[test]
fn an_approval_counts_only_from_one_who_may_push() {
    for alone in [false, true] {
        support::in_kit(move |kit| {
            let g = OnGitHub::new(&kit, "reviews = 1");
            g.f.world.hold_runs(true);
            g.forge.refuse_query(alone);
            g.gh().may_only_read("reader").unwrap();
            let (n, head) = g.by_hand("unit/read", &[("r.txt", Some("r\n"))], false);
            g.gh().review(n, "reader", "APPROVED", &head.0).unwrap();
            g.round();
            assert!(g.of(n).is_empty(), "alone: {alone}: {:?}", g.subs());
            assert_eq!(g.posted(&head).unwrap().1, "waiting: needs 1 review");
            g.gh().review(n, "writer", "APPROVED", &head.0).unwrap();
            g.round();
            assert_eq!(g.of(n).len(), 1, "alone: {alone}: {:?}", g.subs());
        })
    }
}

/// Under `reviews = 0` a pull request that a submit offered, read alone, is
/// submitted with nothing asked of its reviews, nor of who gave them. One
/// with no submit has its reviews read, and a reader's approval is no word.
#[test]
fn a_policy_that_asks_for_no_review_reads_none() {
    support::in_kit(|kit| {
        let g = OnGitHub::unled(&kit, "reviews = 0", "");
        g.f.world.hold_runs(true);
        let (_, pull) = g.opened_here_held_by_b("free");
        g.approve(pull.number);
        g.gh().may_only_read("reader").unwrap();
        let (hand, head) = g.by_hand("unit/hand", &[("h.txt", Some("h\n"))], false);
        g.gh().review(hand, "reader", "APPROVED", &head.0).unwrap();
        g.be("b");
        g.forge.refuse_query(true);
        g.round();
        assert_eq!(g.of(pull.number).len(), 1, "{:?}", g.subs());
        assert_eq!(g.calls(&format!("reviews/{}", pull.number)), 0);
        assert!(g.of(hand).is_empty(), "{:?}", g.subs());
        assert_eq!(g.shows(hand), NEEDS_A_WORD);
    });
}

/// A fork's pull request is never submitted, whatever its conditions, and
/// nothing is posted on it.
#[test]
fn a_forks_pull_request_is_never_submitted() {
    support::in_kit(|kit| {
        let g = OnGitHub::new(&kit, "reviews = 0");
        let head = g.branch(&[("f.txt", Some("f\n"))]);
        let n = g
            .gh()
            .open_by(
                "stranger",
                "main",
                "fork",
                &head.0,
                false,
                Some("stranger/r"),
            )
            .unwrap();
        g.step();
        g.step();
        assert!(g.of(n).is_empty(), "{:?}", g.subs());
        assert_eq!(g.posted(&head), None);
    });
}

/// A commit pushed to a submitted pull request withdraws its submission;
/// it waits for its conditions on the new head, and is submitted again
/// once they hold.
#[test]
fn a_new_commit_while_queued() {
    support::in_kit(|kit| {
        let g = OnGitHub::new(&kit, "reviews = 1");
        g.f.world.hold_runs(true);
        let (n, old) = g.by_hand("unit/moving", &[("m.txt", Some("x\n"))], false);
        g.gh().review(n, "reviewer", "APPROVED", &old.0).unwrap();
        g.step();
        assert_eq!(g.of(n).len(), 1);
        let new = g.push_more(n, "m2.txt");
        g.step();
        let subs = g.of(n);
        assert_eq!(subs.len(), 1, "{subs:?}");
        assert_eq!(subs[0]["state"], "withdrawn");
        assert_eq!(g.posted(&new).unwrap().1, "waiting: needs 1 review");
        g.gh().review(n, "reviewer", "APPROVED", &new.0).unwrap();
        g.step();
        let subs = g.of(n);
        assert_eq!(subs.len(), 2, "{subs:?}");
        assert_eq!(subs[1]["head"], new.0.as_str());
        assert_ne!(subs[1]["state"], "withdrawn");
    });
}

/// A submitted pull request closed is withdrawn.
#[test]
fn closed_while_queued() {
    support::in_kit(|kit| {
        let g = OnGitHub::new(&kit, "");
        g.f.world.hold_runs(true);
        let (n, _) = g.by_hand_offered("unit/closed", &[("c.txt", Some("x\n"))]);
        g.step();
        assert_eq!(g.of(n).len(), 1);
        g.gh().close(n).unwrap();
        g.step();
        assert_eq!(g.of(n)[0]["state"], "withdrawn", "{:?}", g.subs());
    });
}

/// Closed while under test: the host keeps main and is testing a pull
/// request's combination, and the request is closed; the round whose intake
/// withdraws it drops its combination before reading any run, so main's
/// records hold no combination with it, and its run is ended.
#[test]
fn a_request_closed_under_test_drops_its_combination() {
    support::in_kit(|kit| {
        let g = OnGitHub::new(&kit, "");
        g.f.world.hold_runs(true);
        let (n, _) = g.by_hand_offered("unit/closing", &[("c.txt", Some("x\n"))]);
        g.step();
        let id = g.of(n)[0]["id"].clone();
        assert_eq!(g.of(n)[0]["state"], "testing", "{:?}", g.subs());
        assert_eq!(g.holding(id.as_u64().unwrap()), 1, "under test");
        assert_eq!(g.f.world.live_runs(), 1, "under test");
        g.gh().close(n).unwrap();
        g.step();
        assert_eq!(g.of(n)[0]["state"], "withdrawn", "{:?}", g.subs());
        assert_eq!(
            g.holding(id.as_u64().unwrap()),
            0,
            "its combination dropped"
        );
        assert!(g.f.world.live_runs() == 0, "its run is ended");
    });
}

/// A blamed pull request that somebody who may push marks a draft and then
/// ready again, with no new commits, is submitted again on the same head.
#[test]
fn blamed_then_retried() {
    support::in_kit(|kit| {
        let g = OnGitHub::new(&kit, "");
        let (n, head) = g.by_hand_offered("unit/retried", &[("broken", Some("x\n"))]);
        g.step_until("blamed", |g| {
            g.of(n).first().is_some_and(|s| s["state"] == "failed")
        });
        g.a_second_passes();
        g.gh().set_draft(n, true).unwrap();
        g.gh().set_draft(n, false).unwrap();
        g.step();
        let subs = g.of(n);
        assert_eq!(subs.len(), 2, "{subs:?}");
        assert_eq!(subs[1]["head"], head.0.as_str());
    });
}

/// A blamed pull request left alone is never submitted again. Its check
/// says it failed; one comment names the failed check, where its log is and
/// how to submit again, pointing at the report; the report is one comment
/// of its own, which the `sluice` check carries, and the failed check has
/// its own check. Output is posted only where the policy asks for it.
#[test]
fn blamed_and_left_alone() {
    support::in_kit(|kit| {
        let g = OnGitHub::new(&kit, "");
        let (n, head) = g.by_hand_offered("unit/alone", &[("broken", Some("x\n"))]);
        g.step_until("blamed", |g| {
            g.of(n).first().is_some_and(|s| s["state"] == "failed")
        });
        for _ in 0..3 {
            g.step();
        }
        assert_eq!(g.of(n).len(), 1, "{:?}", g.subs());
        let (status, title, _) = g.posted(&head).unwrap();
        assert_eq!(
            (status, title.as_str()),
            (Status::Failure, "failed: app:test")
        );
        let comments = g.comments(n);
        assert_eq!(comments.len(), 2, "{comments:?}");
        let c = comments.iter().find(|c| c.contains("told=")).unwrap();
        assert!(c.contains("`app:test` failed"), "{c}");
        assert!(c.contains("The logs, on the host"), "{c}");
        assert!(
            c.contains("Push a fix") && c.contains("draft and then ready"),
            "{c}"
        );
        assert!(c.contains("[sluice's report]("), "{c}");
        let r = g.report(n).unwrap();
        assert!(
            r.contains("## sluice: failed on main, #1 is to blame"),
            "{r}"
        );
        assert!(r.contains("| 🟥 | `app:test` |"), "{r}");
        assert_eq!(g.text(&head, "sluice").as_deref(), Some(r.as_str()));
        let own = g.check(&head, "sluice / app:test").unwrap();
        assert_eq!(own.0, Status::Failure);
        assert!(!r.contains("it broke"), "{r}");
    });
}

/// What an equip that fails says: its toolchain's step and words.
const EQUIP_FAILS: &str = "toolchain: devenv print-dev-env exited 1: error: no such file";

/// satisfies: `a-run-whose-gate-never-started-blames-no-one`: an equip that
/// fails run after run, past the runs in a row, leaves each pull request's
/// submission waiting and blamed on none, with no comment, report or failed
/// check posted on either; the status names the queue's own fault, its
/// step equip and its words. Once the equip succeeds, both land.
#[test]
fn an_equip_that_fails_blames_no_one_and_posts_nothing() {
    support::in_kit(|kit| {
        let g = OnGitHub::new(&kit, "");
        g.f.world.start_fails(Some(EQUIP_FAILS));
        let (one, first) = g.by_hand_offered("unit/equip-a", &[("a.txt", Some("a\n"))]);
        let (two, second) = g.by_hand_offered("unit/equip-b", &[("b.txt", Some("b\n"))]);
        // Each round past a wait tries the branch once more.
        for round in 0..6 {
            if round > 0 {
                support::pass_waits(&g.f, "main");
            }
            g.step();
        }
        for (n, head) in [(one, &first), (two, &second)] {
            let subs = g.of(n);
            assert_eq!(subs.len(), 1, "#{n}: {subs:?}");
            assert_ne!(subs[0]["state"], "failed", "#{n}: {subs:?}");
            assert!(g.comments(n).is_empty(), "#{n}: {:?}", g.comments(n));
            if let Some((status, title, _)) = g.posted(head) {
                assert_ne!(status, Status::Failure, "#{n}: {title}");
            }
        }
        let doc = g.status_document();
        let failures = doc["start_failures"]
            .as_array()
            .unwrap_or_else(|| panic!("{doc}"));
        assert_eq!(failures.len(), 1, "{doc}");
        assert_eq!(failures[0]["step"], "equip", "{doc}");
        assert_eq!(failures[0]["words"], EQUIP_FAILS, "{doc}");
        assert!(failures[0]["runs"].as_u64().unwrap() > 3, "{doc}");
        assert!(failures[0]["next_at"].is_string(), "{doc}");
        let words = g.status_words();
        assert!(
            words.contains("its equip failing, so nobody is blamed"),
            "{words}"
        );
        // A wait on a pull request says it once, and goes on waiting.
        let n = one.to_string();
        let args = ["wait", "main", "--pull-request", &n, "--timeout", "10s"];
        let (code, said) = g.sluice(&args);
        assert_eq!(code, sluice::WAITING, "{said}");
        let line = |l: &&str| l.starts_with("could not start: ") && l.contains(EQUIP_FAILS);
        assert_eq!(said.lines().filter(line).count(), 1, "{said}");

        g.f.world.start_fails(None);
        support::pass_waits(&g.f, "main");
        g.step_until("both landed", |g| {
            [one, two]
                .iter()
                .all(|n| g.of(*n).first().is_some_and(|s| s["state"] == "landed"))
        });
        assert!(g.report(one).is_none_or(|r| !r.contains("to blame")));
        assert!(g.report(two).is_none_or(|r| !r.contains("to blame")));
    });
}

/// A pull request opened by hand, approved and submitted, whose
/// submission the operator withdraws with `sluice withdraw`; returns its
/// number and head.
fn withdrawn_by_hand(g: &OnGitHub, name: &str) -> (u64, Rev) {
    g.f.world.hold_runs(true);
    let (n, head) = g.by_hand(name, &[("w.txt", Some("x\n"))], false);
    g.gh().review(n, "reviewer", "APPROVED", &head.0).unwrap();
    g.step();
    let id = g.of(n)[0]["id"].as_u64().unwrap().to_string();
    let (code, said) = g.sluice(&["withdraw", &id, "--as", "operator"]);
    assert_eq!(code, 0, "{said}");
    (n, head)
}

/// Withdrawn by the operator, opened by hand: its conditions holding, no
/// later round submits it; its check names the operator and how to bring it
/// back, and no comment is left
/// (`sluice-submits-in-a-submitters-name-only-on-that-submitters-act`).
#[test]
fn withdrawn_by_the_operator_opened_by_hand() {
    support::in_kit(|kit| {
        let g = OnGitHub::new(&kit, "reviews = 1");
        let (n, head) = withdrawn_by_hand(&g, "unit/rests");
        let subs = g.of_after(n, 4);
        assert_eq!(subs.len(), 1, "never submitted again: {subs:?}");
        assert_eq!(subs[0]["state"], "withdrawn");
        assert_eq!(subs[0]["withdrawn"]["by"], "operator");
        assert!(!g.forge.pull(&repo(), n).unwrap().unwrap().draft);
        let (status, title, summary) = g.posted(&head).unwrap();
        assert_eq!(
            (status, title.as_str()),
            (Status::Queued, "waiting: withdrawn by the operator")
        );
        assert!(
            summary.contains("by the operator")
                && summary.contains("or a new approval by somebody who may push, submits it again")
                && summary.contains("Forecast:"),
            "{summary}"
        );
        assert!(
            !g.comments(n).iter().any(|c| c.contains("told=")),
            "{:?}",
            g.comments(n)
        );
    });
}

/// Withdrawn by the operator, then marked a draft and ready again by its
/// author, with no new commits: a ready mark brings back nothing withdrawn,
/// so it waits, its check still naming who withdrew it.
#[test]
fn withdrawn_by_the_operator_then_retried_by_its_author() {
    support::in_kit(|kit| {
        let g = OnGitHub::new(&kit, "reviews = 1");
        let (n, _) = withdrawn_by_hand(&g, "unit/rests-retried");
        assert_eq!(g.of_after(n, 2).len(), 1, "{:?}", g.subs());
        for draft in [true, false] {
            g.a_second_passes();
            g.gh().set_draft(n, draft).unwrap();
            assert_eq!(g.of_after(n, 2).len(), 1, "{:?}", g.subs());
            assert_eq!(g.shows(n), "waiting: withdrawn by the operator");
            assert_eq!(g.is_draft(n), draft);
        }
    });
}

/// An approval after a withdrawal is a new word: the same head is submitted
/// again, in its approver's name, though it was approved before. So it is by
/// a submit from its branch.
#[test]
fn an_approval_after_a_withdrawal_brings_it_back() {
    support::in_kit(|kit| {
        let g = OnGitHub::new(&kit, "reviews = 1");
        let (n, head) = withdrawn_by_hand(&g, "unit/rests-approved");
        assert_eq!(g.of_after(n, 2).len(), 1, "{:?}", g.subs());
        g.a_second_passes();
        g.gh().review(n, "second", "APPROVED", &head.0).unwrap();
        let subs = g.of_after(n, 1);
        assert_eq!(subs.len(), 2, "{subs:?}");
        assert_eq!(subs[1]["head"], head.0.as_str());
        assert_eq!(subs[1]["from"]["agent"], "second");
        assert_ne!(subs[1]["state"], "withdrawn", "{subs:?}");
    });
}

/// A request whose own agent withdrew its submission is taken no more for
/// standing open, approved and ready: neither a round nor a ready mark
/// brings it back. A submit from its branch does.
#[test]
fn a_request_its_own_agent_withdrew_is_not_taken_again() {
    support::in_kit(|kit| {
        let g = OnGitHub::new(&kit, "reviews = 1");
        g.f.world.hold_runs(true);
        let (w, n) = opened_by(&g, "person", "own", "Own work", "Own work");
        g.gh().set_draft(n, false).unwrap();
        g.approve(n);
        g.step();
        // Closed and opened again, and drafted and marked ready, while it
        // was queued: neither took it out, and neither excuses the
        // withdrawal.
        g.a_second_passes();
        g.gh().close(n).unwrap();
        g.gh().reopen(n).unwrap();
        g.a_second_passes();
        g.gh().set_draft(n, true).unwrap();
        g.gh().set_draft(n, false).unwrap();
        g.step();
        let id = g.of(n)[0]["id"].as_u64().unwrap().to_string();
        let (code, said) = g.sluice(&["withdraw", &id, "--as", "reviewer"]);
        assert_eq!(code, 0, "{said}");
        let subs = g.of_after(n, 3);
        assert_eq!(subs.len(), 1, "{subs:?}");
        assert_eq!(subs[0]["state"], "withdrawn", "{subs:?}");
        assert!(!g.is_draft(n), "it stays ready");
        assert_eq!(g.shows(n), "waiting: withdrawn by reviewer");
        g.a_second_passes();
        g.gh().set_draft(n, true).unwrap();
        g.gh().set_draft(n, false).unwrap();
        assert_eq!(g.of_after(n, 2).len(), 1, "{:?}", g.subs());
        g.a_second_passes();
        g.submitted(&w, &["--no-wait"]);
        assert_eq!(g.of_after(n, 1).len(), 2, "{:?}", g.subs());
    });
}

/// A person who takes a queued request out by GitHub's own means gives it
/// back so: one turned into a draft is submitted again once somebody who
/// may push marks it ready, and one closed once it is open again, whether a
/// person or a submit opened it.
#[test]
fn a_request_drafted_or_closed_by_a_person_keeps_its_way_back() {
    for by_submit in [false, true] {
        support::in_kit(move |kit| {
            let g = OnGitHub::new(&kit, "");
            g.f.world.hold_runs(true);
            let open = |name: &str| match by_submit {
                true => {
                    let w = g.session(name, &[(&format!("{name}.txt"), "x\n")]);
                    g.submitted(&w, &["--no-wait"]);
                    g.pull_from(&w).number
                }
                false => {
                    let file = format!("{name}.txt");
                    let changes = [(file.as_str(), Some("x\n"))];
                    g.by_hand_offered(&format!("unit/{name}"), &changes).0
                }
            };
            let (drafted, closed) = (open("drafted"), open("closed"));
            g.step();
            g.a_second_passes();
            g.gh().set_draft(drafted, true).unwrap();
            g.gh().close(closed).unwrap();
            g.step();
            g.step();
            for n in [drafted, closed] {
                let subs = g.of(n);
                assert_eq!(subs.len(), 1, "{subs:?}");
                assert_eq!(subs[0]["state"], "withdrawn", "{subs:?}");
            }
            g.a_second_passes();
            g.gh().set_draft(drafted, false).unwrap();
            g.gh().reopen(closed).unwrap();
            g.step();
            for n in [drafted, closed] {
                let subs = g.of(n);
                assert_eq!(subs.len(), 2, "by a submit: {by_submit}: {subs:?}");
                assert_ne!(subs[1]["state"], "withdrawn", "{subs:?}");
                assert!(!g.is_draft(n), "by a submit: {by_submit}: #{n}");
            }
        })
    }
}

/// The summary of sluice's check on pull request `n`'s head.
fn says(g: &OnGitHub, n: u64) -> String {
    let head = g.forge.pull(&repo(), n).unwrap().unwrap().head;
    g.posted(&Rev::new(head)).unwrap().2
}

/// The state of each submission from `n`, oldest first.
fn states(g: &OnGitHub, n: u64) -> Vec<String> {
    let state = |s: &Value| s["state"].as_str().unwrap().to_string();
    g.of(n).iter().map(state).collect()
}

/// The words of a request whose approval `reviewer` took back.
const TAKEN_BACK: &str =
    "reviewer took the approval back. It waits for a new approval or a submit.";

/// The one approval that offered a queued request is dismissed, or followed
/// by the same person's request for changes: it leaves the queue with no
/// blame and no comment, stays open and out of draft, and says whose
/// approval went. No draft, ready mark, close or reopening brings it back;
/// a new approval does.
#[test]
fn an_approval_taken_back_takes_its_request_out() {
    for asks_changes in [false, true] {
        support::in_kit(move |kit| {
            let g = OnGitHub::new(&kit, "");
            g.f.world.hold_runs(true);
            let (n, head) = g.by_hand_offered("ann/fix", &[("f.txt", Some("f\n"))]);
            assert_eq!(g.of_after(n, 2).len(), 1, "{:?}", g.subs());
            g.a_second_passes();
            match asks_changes {
                true => {
                    let changes = "CHANGES_REQUESTED";
                    g.gh().review(n, "reviewer", changes, &head.0).unwrap();
                }
                false => g.gh().dismiss(n, "reviewer").unwrap(),
            }
            g.step();
            assert_eq!(states(&g, n), ["withdrawn"], "{:?}", g.subs());
            assert!(!g.is_draft(n));
            assert_eq!(g.shows(n), NEEDS_A_WORD);
            assert!(says(&g, n).contains(TAKEN_BACK), "{}", says(&g, n));
            assert!(g.comments(n).is_empty(), "{:?}", g.comments(n));
            g.a_second_passes();
            g.gh().set_draft(n, true).unwrap();
            g.step();
            g.gh().set_draft(n, false).unwrap();
            g.step();
            g.gh().close(n).unwrap();
            g.gh().reopen(n).unwrap();
            assert_eq!(g.of_after(n, 2).len(), 1, "{:?}", g.subs());
            g.a_second_passes();
            g.approve(n);
            assert_eq!(g.of_after(n, 1).len(), 2, "{:?}", g.subs());
            assert_ne!(states(&g, n)[1], "withdrawn");
        });
    }
}

/// The approval goes after intake read the requests and before the merge is
/// written, so their list says nothing of it: the count is read once more
/// there, and nothing lands. While GitHub does not answer that read the
/// merge waits, whatever was read before, and is asked again.
#[test]
fn an_approval_taken_back_right_before_the_merge_stops_it() {
    support::in_kit(|kit| {
        let g = OnGitHub::new(&kit, "");
        g.f.world.hold_runs(true);
        let (n, _) = g.by_hand_offered("ann/fix", &[("f.txt", Some("f\n"))]);
        g.step();
        g.step();
        let tip = g.f.world.tip("main");
        g.forge.fail_reviews(n, true);
        g.f.world.hold_runs(false);
        g.f.world.complete_all();
        for _ in 0..3 {
            g.round();
            assert_eq!(g.f.world.tip("main"), tip, "GitHub did not answer");
            assert_ne!(states(&g, n), ["withdrawn"], "{:?}", g.subs());
        }
        g.gh().dismiss_unlisted(n, "reviewer").unwrap();
        g.forge.fail_reviews(n, false);
        g.round();
        assert_eq!(g.f.world.tip("main"), tip, "{:?}", g.subs());
        g.step();
        assert_eq!(states(&g, n), ["withdrawn"], "{:?}", g.subs());
        assert_eq!(g.f.world.tip("main"), tip);
        assert!(says(&g, n).contains(TAKEN_BACK), "{}", says(&g, n));
        g.a_second_passes();
        g.approve(n);
        g.step_until("landed", |g| {
            states(g, n).last().is_some_and(|s| s == "landed")
        });
    });
}

/// GitHub does not answer the read right before the merge, and nobody took
/// anything back: the request lands once GitHub answers.
#[test]
fn a_merge_waits_for_githubs_answer() {
    support::in_kit(|kit| {
        let g = OnGitHub::new(&kit, "reviews = 1");
        g.f.world.hold_runs(true);
        let (n, _) = g.by_hand_offered("ann/fix", &[("f.txt", Some("f\n"))]);
        g.step();
        g.step();
        g.forge.fail_reviews(n, true);
        g.f.world.hold_runs(false);
        g.f.world.complete_all();
        g.round();
        g.round();
        assert_ne!(states(&g, n), ["landed"]);
        g.forge.fail_reviews(n, false);
        g.step_until("landed", |g| states(g, n) == ["landed"]);
    });
}

/// GitHub does not answer for the first of two requests as they are to land:
/// that one sits out, and the other is tested without it and lands. The first
/// lands once GitHub answers.
#[test]
fn a_request_behind_an_unreadable_one_lands() {
    support::in_kit(|kit| {
        let g = OnGitHub::new(&kit, "");
        g.f.world.hold_runs(true);
        let (first, _) = g.by_hand_offered("ann/first", &[("f.txt", Some("f\n"))]);
        g.step();
        let (behind, _) = g.by_hand_offered("bob/behind", &[("b.txt", Some("b\n"))]);
        g.step();
        g.step();
        g.forge.fail_reviews(first, true);
        g.f.world.hold_runs(false);
        g.f.world.complete_all();
        for _ in 0..10 {
            g.round();
        }
        assert_eq!(states(&g, behind), ["landed"], "{:?}", g.subs());
        let waits = states(&g, first);
        assert_eq!(waits.len(), 1, "{:?}", g.subs());
        assert!(!["landed", "withdrawn"].contains(&waits[0].as_str()));
        g.forge.fail_reviews(first, false);
        g.step_until("landed", |g| states(g, first) == ["landed"]);
    });
}

/// GitHub does not answer for the first of a group as it is to land: the
/// second sits out with it and is neither tested, landed nor blamed without
/// it, while a request apart from the group lands. The check of each of the two
/// says that it waits for GitHub's answer, and since when, which stands. Both
/// land once GitHub answers.
#[test]
fn a_group_sits_out_with_its_unread_member() {
    support::in_kit(|kit| {
        let g = OnGitHub::new(&kit, "reviews = 1");
        g.f.world.hold_runs(true);
        let names = ["first", "second"];
        let (code, said) = g.submit_group(&g.sessions(&names), &["--no-wait"]);
        assert_eq!(code, 2, "{said}");
        let ns = names.map(|n| g.pull_of(n).number);
        g.a_second_passes();
        for n in ns {
            g.gh().set_draft(n, false).unwrap();
            g.approve(n);
        }
        g.step();
        let (apart, _) = g.by_hand_offered("ann/apart", &[("a.txt", Some("a\n"))]);
        g.step();
        g.step();
        for n in ns {
            assert_eq!(g.of(n).len(), 1, "{:?}", g.subs());
        }
        g.forge.fail_reviews(ns[0], true);
        g.f.world.hold_runs(false);
        g.f.world.complete_all();
        let mut titles: [BTreeSet<String>; 2] = Default::default();
        for _ in 0..10 {
            g.round();
            for (n, titles) in ns.iter().zip(&mut titles) {
                let shows = g.shows(*n);
                if shows.starts_with("waiting for GitHub's answer") {
                    titles.insert(shows);
                }
            }
        }
        assert_eq!(states(&g, apart), ["landed"], "{:?}", g.subs());
        for n in ns {
            let state = states(&g, n);
            assert_eq!(state.len(), 1, "{:?}", g.subs());
            let decided = ["landed", "failed", "conflict", "withdrawn"];
            assert!(!decided.contains(&state[0].as_str()), "{:?}", g.subs());
        }
        for (titles, of) in titles.iter().zip(["", &format!(" for #{}", ns[0])]) {
            assert_eq!(titles.len(), 1, "one time, which stands: {titles:?}");
            let title = titles.first().unwrap();
            let since = title.strip_prefix(&format!("waiting for GitHub's answer{of} since "));
            let read =
                since.map(|s| chrono::NaiveDateTime::parse_from_str(s, "%Y-%m-%d %H:%M UTC"));
            assert!(matches!(read, Some(Ok(_))), "{title}");
        }
        g.forge.fail_reviews(ns[0], false);
        g.step_until("landed", |g| ns.iter().all(|n| states(g, *n) == ["landed"]));
    });
}

/// GitHub refuses its one query as a request is to land, and its reads of that
/// request alone count too few approvals: that is no answer. The request stays
/// in the queue, its check saying since when it waits for GitHub, and the query
/// decides once it is answered: it lands, or leaves where its approval was
/// dismissed meanwhile.
#[test]
fn a_no_of_the_single_reads_is_asked_again() {
    for dismissed in [false, true] {
        support::in_kit(move |kit| {
            let g = OnGitHub::new(&kit, "reviews = 1");
            g.f.world.hold_runs(true);
            g.forge.counted_by_the_query_alone("reviewer");
            let (n, _) = g.by_hand_offered("ann/fix", &[("f.txt", Some("f\n"))]);
            g.step();
            g.step();
            let tip = g.f.world.tip("main");
            g.forge.refuse_query(true);
            if dismissed {
                g.gh().dismiss(n, "reviewer").unwrap();
            }
            g.f.world.hold_runs(false);
            g.f.world.complete_all();
            for _ in 0..4 {
                g.round();
                let state = states(&g, n);
                assert_eq!(state.len(), 1, "{:?}", g.subs());
                assert_ne!(state, ["withdrawn"], "dismissed: {dismissed}");
                assert_eq!(g.f.world.tip("main"), tip, "dismissed: {dismissed}");
            }
            let shows = g.shows(n);
            assert!(
                shows.starts_with("waiting for GitHub's answer since "),
                "{shows}"
            );
            assert!(says(&g, n).contains("nobody is blamed"), "{}", says(&g, n));
            g.forge.refuse_query(false);
            let ends = if dismissed { "withdrawn" } else { "landed" };
            g.step_until(ends, |g| states(g, n) == [ends]);
        });
    }
}

/// GitHub's one query counts an approval that its reads of one request do
/// not: what let the request into the queue lets it land.
#[test]
fn an_approval_only_the_query_counts_lands() {
    support::in_kit(|kit| {
        let g = OnGitHub::new(&kit, "reviews = 1");
        g.forge.counted_by_the_query_alone("reviewer");
        let (n, _) = g.by_hand_offered("ann/fix", &[("f.txt", Some("f\n"))]);
        g.step_until("landed", |g| states(g, n) == ["landed"]);
    });
}

/// The host stops once the landing is written and before its push, and the
/// approval goes then, which no list says. The next round asks before it
/// pushes: nothing lands, and the request leaves the queue, saying whose
/// approval went.
#[test]
fn an_approval_taken_back_after_its_landing_was_written() {
    support::in_kit(|kit| {
        let g = OnGitHub::new(&kit, "");
        g.f.world.hold_runs(true);
        let (n, _) = g.by_hand_offered("ann/fix", &[("f.txt", Some("f\n"))]);
        g.step();
        g.step();
        let tip = g.f.world.tip("main");
        g.f.world.hold_runs(false);
        g.f.world.complete_all();
        g.f.world.crash(sluice_fakes::Crash::BeforeMove);
        let (code, said) = g.sluice(&["step", "main"]);
        assert_eq!(code, sluice::INTERNAL, "{said}");
        assert_eq!(states(&g, n), ["landing"], "{:?}", g.subs());
        g.gh().dismiss_unlisted(n, "reviewer").unwrap();
        for _ in 0..3 {
            g.round();
            assert_eq!(g.f.world.tip("main"), tip, "{:?}", g.subs());
        }
        assert_eq!(states(&g, n), ["withdrawn"], "{:?}", g.subs());
        assert!(says(&g, n).contains(TAKEN_BACK), "{}", says(&g, n));
    });
}

/// One of two approvals is taken back: with `reviews = 1` the other holds
/// the request in the queue, in its place; with `reviews = 2` it leaves, and
/// one new approval beside the one that stands brings it back.
#[test]
fn one_of_two_approvals_taken_back() {
    for needed in [1, 2] {
        support::in_kit(move |kit| {
            let g = OnGitHub::new(&kit, &format!("reviews = {needed}"));
            g.f.world.hold_runs(true);
            let (n, head) = g.by_hand("ann/fix", &[("f.txt", Some("f\n"))], false);
            g.gh().review(n, "bob", "APPROVED", &head.0).unwrap();
            g.a_second_passes();
            g.approve(n);
            let queued = g.of_after(n, 2);
            assert_eq!(queued.len(), 1, "{:?}", g.subs());
            g.a_second_passes();
            g.gh().dismiss(n, "reviewer").unwrap();
            g.step();
            if needed == 1 {
                let still = g.of_after(n, 1);
                assert_eq!(still.len(), 1, "{still:?}");
                assert_eq!(still[0]["id"], queued[0]["id"]);
                assert_eq!(still[0]["submitted"], queued[0]["submitted"]);
                assert_ne!(still[0]["state"], "withdrawn");
                return;
            }
            assert_eq!(states(&g, n), ["withdrawn"], "{:?}", g.subs());
            assert_eq!(g.shows(n), "waiting: needs 1 review");
            assert!(says(&g, n).contains(TAKEN_BACK), "{}", says(&g, n));
            g.a_second_passes();
            g.gh().review(n, "cid", "APPROVED", &head.0).unwrap();
            assert_eq!(g.of_after(n, 1).len(), 2, "{:?}", g.subs());
        });
    }
}

/// A submit is the word. With no review asked for, an approval that goes
/// changes nothing, and no review is read before the merge. With one asked
/// for, the count holds all the same: the request leaves the queue.
#[test]
fn a_submitted_request_whose_approval_goes() {
    for needed in [0, 1] {
        support::in_kit(move |kit| {
            let g = OnGitHub::new(&kit, &format!("reviews = {needed}"));
            g.f.world.hold_runs(true);
            let w = g.session("counted", &[("c.txt", "c\n")]);
            g.submitted(&w, &["--no-wait"]);
            let n = g.pull_from(&w).number;
            g.approve(n);
            assert_eq!(g.of_after(n, 2).len(), 1, "{:?}", g.subs());
            g.a_second_passes();
            g.gh().dismiss(n, "reviewer").unwrap();
            g.step();
            assert_eq!(g.of(n).len(), 1, "{:?}", g.subs());
            if needed == 1 {
                assert_eq!(states(&g, n), ["withdrawn"], "{:?}", g.subs());
                assert!(!g.is_draft(n));
                assert!(says(&g, n).contains(TAKEN_BACK), "{}", says(&g, n));
                return;
            }
            let read = g.calls(&format!("reviews/{n}"));
            g.f.world.hold_runs(false);
            g.f.world.complete_all();
            g.step_until("landed", |g| states(g, n) == ["landed"]);
            assert_eq!(g.calls(&format!("reviews/{n}")), read);
        });
    }
}

/// An older sluice queued a request that nobody offered. A host that starts
/// with this one reads its word once and takes it out, with nothing landed;
/// one that a submit offered stays, across a restart too.
#[test]
fn a_request_queued_with_no_word_leaves_the_queue() {
    support::in_kit(|kit| {
        let g = OnGitHub::new(&kit, "");
        g.f.world.hold_runs(true);
        let w = g.session("offered", &[("o.txt", "o\n")]);
        g.submitted(&w, &["--no-wait"]);
        let offered = g.pull_from(&w).number;
        let (n, _) = g.by_hand_offered("ann/fix", &[("f.txt", Some("f\n"))]);
        assert_eq!(g.of_after(n, 2).len(), 1, "{:?}", g.subs());
        g.forge.forget_reviews(n).unwrap();
        g.restart();
        g.step();
        assert_eq!(states(&g, n), ["withdrawn"], "{:?}", g.subs());
        assert_eq!(g.shows(n), NEEDS_A_WORD);
        let words = says(&g, n);
        assert!(
            words.contains("No submit offers this commit now"),
            "{words}"
        );
        assert_ne!(states(&g, offered), ["withdrawn"], "{:?}", g.subs());
        g.a_second_passes();
        g.approve(n);
        assert_eq!(g.of_after(n, 1).len(), 2, "{:?}", g.subs());
    });
}

/// A request that somebody closed and opened again, or drafted and marked
/// ready, between two askings never left the queue by it. Its own agent's
/// withdrawal later is a withdrawal: nothing brings it back but a new word.
#[test]
fn an_act_undone_before_the_withdrawal_excuses_nothing() {
    for closes in [true, false] {
        support::in_kit(move |kit| {
            let g = OnGitHub::new(&kit, "");
            g.f.world.hold_runs(true);
            let w = g.session("undone", &[("u.txt", "u\n")]);
            g.submitted(&w, &["--no-wait"]);
            let n = g.pull_from(&w).number;
            let id = g.of_after(n, 1)[0]["id"].as_u64().unwrap().to_string();
            g.a_second_passes();
            match closes {
                true => g.gh().close(n).unwrap(),
                false => g.gh().set_draft(n, true).unwrap(),
            }
            g.a_second_passes();
            match closes {
                true => g.gh().reopen(n).unwrap(),
                false => g.gh().set_draft(n, false).unwrap(),
            }
            let subs = g.of_after(n, 1);
            assert_eq!(subs.len(), 1, "closes: {closes}: {subs:?}");
            assert_ne!(subs[0]["state"], "withdrawn", "closes: {closes}");
            let (code, said) = g.sluice(&["withdraw", &id, "--as", &w]);
            assert_eq!(code, 0, "{said}");
            for _ in 0..2 {
                g.step();
                g.a_second_passes();
                g.gh().set_draft(n, false).unwrap();
            }
            let subs = g.of_after(n, 1);
            assert_eq!(subs.len(), 1, "closes: {closes}: {subs:?}");
            assert_eq!(subs[0]["state"], "withdrawn", "{subs:?}");
        })
    }
}

/// GitHub refuses the timeline that would say a person drafted a queued
/// request: it reads as withdrawn, so their ready mark brings back nothing,
/// and each round names what it could not read. An approval given since is a
/// word once GitHub answers.
#[test]
fn a_timeline_that_cannot_be_read_is_a_withdrawal() {
    support::in_kit(|kit| {
        let g = OnGitHub::new(&kit, "");
        g.f.world.hold_runs(true);
        let (n, _) = g.by_hand_offered("unit/unread", &[("u.txt", Some("u\n"))]);
        g.step();
        assert_eq!(g.of(n).len(), 1, "{:?}", g.subs());
        g.forge.fail_timeline(n, true);
        g.a_second_passes();
        g.gh().set_draft(n, true).unwrap();
        g.round();
        g.a_second_passes();
        g.gh().set_draft(n, false).unwrap();
        for _ in 0..2 {
            let warned = g.round();
            let named = format!("reading pull/{n}'s timeline");
            assert!(warned.iter().any(|w| w.contains(&named)), "{warned:?}");
            assert_eq!(g.of(n).len(), 1, "{:?}", g.subs());
        }
        assert_eq!(g.shows(n), "waiting: withdrawn by reviewer");
        g.forge.fail_timeline(n, false);
        g.approve(n);
        let subs = g.of_after(n, 1);
        assert_eq!(subs.len(), 2, "{subs:?}");
    });
}

/// A ready mark by somebody who may only read brings back no blamed request,
/// whose check goes on saying that it failed; one by somebody who may push
/// does.
#[test]
fn a_ready_mark_by_a_reader_brings_nothing_back() {
    support::in_kit(|kit| {
        let g = OnGitHub::new(&kit, "");
        g.gh().may_only_read("reader").unwrap();
        let (n, _) = g.by_hand_offered("unit/read", &[("broken", Some("x\n"))]);
        g.step_until("blamed", |g| {
            g.of(n).first().is_some_and(|s| s["state"] == "failed")
        });
        for (who, submissions) in [("reader", 1), ("writer", 2)] {
            g.a_second_passes();
            g.gh().set_draft_by(who, n, true).unwrap();
            g.gh().set_draft_by(who, n, false).unwrap();
            let subs = g.of_after(n, 1);
            assert_eq!(subs.len(), submissions, "{who}: {subs:?}");
            if who == "reader" {
                assert_eq!(g.shows(n), "failed: app:test");
            }
        }
    });
}

/// Withdrawn by the operator, then a new commit: the new head is
/// submitted once its conditions hold on it.
#[test]
fn withdrawn_by_the_operator_then_a_new_commit() {
    support::in_kit(|kit| {
        let g = OnGitHub::new(&kit, "reviews = 1");
        let (n, _) = withdrawn_by_hand(&g, "unit/rests-moved");
        assert_eq!(g.of_after(n, 2).len(), 1, "{:?}", g.subs());
        let new = g.push_more(n, "m.txt");
        g.step();
        assert_eq!(g.of(n).len(), 1, "waits for its review: {:?}", g.subs());
        assert_eq!(g.posted(&new).unwrap().1, "waiting: needs 1 review");
        g.gh().review(n, "reviewer", "APPROVED", &new.0).unwrap();
        let subs = g.of_after(n, 1);
        assert_eq!(subs.len(), 2, "{subs:?}");
        assert_eq!(subs[1]["head"], new.0.as_str());
        assert_ne!(subs[1]["state"], "withdrawn", "{subs:?}");
    });
}

/// Edited, not repeated: one report comment, edited from testing to landed,
/// its check passed and given none of its own; a further round posts
/// and edits nothing.
#[test]
fn one_report_comment_edited_until_landed() {
    support::in_kit(|kit| {
        let g = OnGitHub::new(&kit, "");
        let (n, head) = g.by_hand_offered("unit/fine", &[("fine", Some("x\n"))]);
        g.step_until("landed", |g| {
            g.of(n).first().is_some_and(|s| s["state"] == "landed")
        });
        for _ in 0..2 {
            g.step();
        }
        let reports: Vec<String> = g
            .comments(n)
            .into_iter()
            .filter(|c| c.starts_with("<!-- sluice-report: main -->"))
            .collect();
        assert_eq!(reports.len(), 1, "{reports:?}");
        assert!(
            reports[0].contains("## sluice: landed on main as "),
            "{}",
            reports[0]
        );
        assert!(reports[0].contains("| 🟩 | `app:test` |"), "{}", reports[0]);
        assert_eq!(g.check(&head, "sluice / app:test"), None);
        let before = g.posts();
        let edits = g.forge.held().unwrap().edits.len();
        g.step();
        assert_eq!(g.posts(), before);
        assert_eq!(g.forge.held().unwrap().edits.len(), edits);
    });
}

/// Behind a blamed pull request, nothing of the failed combination is
/// shown, and it lands (`only-the-culprits-session-is-told-of-a-failure`).
#[test]
fn behind_a_blamed_pull_request_no_failure_is_shown() {
    support::in_kit(|kit| {
        let g = OnGitHub::new(&kit, "");
        let (one, _) = g.by_hand_offered("unit/broken", &[("broken", Some("x\n"))]);
        let (two, head) = g.by_hand_offered("unit/fine", &[("fine", Some("x\n"))]);
        g.step_until("blamed", |g| {
            g.of(one).first().is_some_and(|s| s["state"] == "failed")
        });
        let shown = g.report(two).unwrap_or_default();
        assert!(!shown.contains("#1") && !shown.contains("🟥"), "{shown}");
        if let Some((status, _, _)) = g.posted(&head) {
            assert_ne!(status, Status::Failure);
        }
        assert_eq!(g.check(&head, "sluice / app:test"), None);
        g.step_until("landed", |g| {
            g.of(two).iter().any(|s| s["state"] == "landed")
        });
    });
}

/// Whether a round's warnings name pull request `n` as having no head.
fn names_no_head(warned: &[String], n: u64) -> bool {
    warned.iter().any(|w| {
        w.starts_with(&format!("taking in main's pull requests: pull/{n}: "))
            && w.contains(&format!("pull/{n} has no head"))
    })
}

/// GitHub serves no head for one of two pull requests opened by hand,
/// the one it lists first, whose branch is gone. Each round names it and
/// that it has no head, and the other is submitted; once its branch is
/// pushed again, the next round submits it. Closed, one with no head is
/// named no more.
#[test]
fn s63_a_request_sluice_cannot_fetch_holds_no_other() {
    support::in_kit(|kit| {
        let g = OnGitHub::new(&kit, "reviews = 0");
        g.f.world.hold_runs(true);
        let (gone, gone_head) = g.by_hand_offered("unit/gone", &[("gone.txt", Some("g\n"))]);
        let (fine, fine_head) = g.by_hand_offered("unit/fine", &[("fine.txt", Some("x\n"))]);
        g.headless(gone, true);
        let warned = g.round();
        assert!(names_no_head(&warned, gone), "{warned:?}");
        assert!(g.of(gone).is_empty(), "{:?}", g.subs());
        assert_eq!(g.of(fine).len(), 1, "{:?}", g.subs());
        let (_, title, _) = g.posted(&fine_head).unwrap();
        assert!(
            title.starts_with("queued") || title.starts_with("testing"),
            "{title}"
        );
        for _ in 0..2 {
            let warned = g.round();
            assert!(names_no_head(&warned, gone), "{warned:?}");
            assert!(g.of(gone).is_empty(), "{:?}", g.subs());
        }
        g.headless(gone, false);
        g.step();
        let subs = g.of(gone);
        assert_eq!(subs.len(), 1, "{subs:?}");
        assert_eq!(subs[0]["head"], gone_head.0.as_str());
        let (third, _) = g.by_hand_offered("unit/third", &[("third.txt", Some("t\n"))]);
        g.headless(third, true);
        assert!(names_no_head(&g.round(), third));
        g.gh().close(third).unwrap();
        g.step();
        assert!(g.of(third).is_empty(), "{:?}", g.subs());
    });
}

/// Whether a round's warnings name pull request `n` at all.
fn names(warned: &[String], n: u64) -> bool {
    warned.iter().any(|w| w.contains(&format!("pull/{n}")))
}

/// GitHub can leave a pull request's `refs/pull/<n>/head` behind the head
/// its API names for a long time, through a base re-set, a close and a
/// reopen, while the request's branch holds that head: boomdrive-cloud's
/// pull request 118, 2026-12-04, of which every round said it moved and
/// took nothing. A round takes the request in at the head the API names,
/// fetched from its branch, and names it in no warning.
#[test]
fn a_request_is_taken_in_at_its_apis_head_while_its_pull_ref_lags() {
    support::in_kit(|kit| {
        let g = OnGitHub::new(&kit, "reviews = 0");
        g.f.world.hold_runs(true);
        let (n, first) = g.by_hand("unit/lagging", &[("lag.txt", Some("1\n"))], false);
        g.lags(n, &first);
        let head = g.push_more(n, "lag.txt");
        g.approve(n);
        let warned = g.round();
        assert!(!names(&warned, n), "{warned:?}");
        let subs = g.of(n);
        assert_eq!(subs.len(), 1, "{:?}", g.subs());
        assert_eq!(subs[0]["head"], head.0.as_str());
    });
}

/// A pull request whose branch GitHub holds at another commit than the
/// head its API names, as once the branch is pushed after GitHub was
/// asked, is taken in at the head the API names, fetched by its id.
#[test]
fn a_request_whose_branch_moved_on_is_taken_in_at_its_apis_head() {
    support::in_kit(|kit| {
        let g = OnGitHub::new(&kit, "reviews = 0");
        g.f.world.hold_runs(true);
        let (n, head) = g.by_hand_offered("unit/ahead", &[("a.txt", Some("1\n"))]);
        let later = g.f.world.work(&head, &[("a.txt", Some("2\n"))]);
        g.branch_moved("unit/ahead", &later);
        let warned = g.round();
        assert!(!names(&warned, n), "{warned:?}");
        let subs = g.of(n);
        assert_eq!(subs.len(), 1, "{:?}", g.subs());
        assert_eq!(subs[0]["head"], head.0.as_str());
    });
}

/// GitHub answers an error for one pull request's reviews. The round names
/// it and its reviews, and submits the other, whose review holds; once its
/// reviews can be read, the next round submits it.
#[test]
fn reviews_that_cannot_be_read_hold_no_other() {
    support::in_kit(|kit| {
        let g = OnGitHub::new(&kit, "reviews = 1");
        g.f.world.hold_runs(true);
        let (one, one_head) = g.by_hand("unit/one", &[("one.txt", Some("1\n"))], false);
        let (two, two_head) = g.by_hand("unit/two", &[("two.txt", Some("2\n"))], false);
        g.gh()
            .review(one, "reviewer", "APPROVED", &one_head.0)
            .unwrap();
        g.gh()
            .review(two, "reviewer", "APPROVED", &two_head.0)
            .unwrap();
        g.forge.fail_reviews(one, true);
        let warned = g.round();
        assert!(
            warned
                .iter()
                .any(|w| w.contains(&format!("pull/{one}: reading pull/{one}'s reviews"))),
            "{warned:?}"
        );
        assert!(g.of(one).is_empty(), "{:?}", g.subs());
        assert_eq!(g.of(two).len(), 1, "{:?}", g.subs());
        g.forge.fail_reviews(one, false);
        g.step();
        let subs = g.of(one);
        assert_eq!(subs.len(), 1, "{subs:?}");
        assert_eq!(subs[0]["head"], one_head.0.as_str());
    });
}

/// What is missing: a pull request out of draft needing a review and
/// `qa/approved` shows both, queued, with its forecast.
#[test]
fn the_check_names_what_is_missing() {
    support::in_kit(|kit| {
        let g = OnGitHub::new(&kit, "reviews = 1\nchecks = [\"qa/approved\"]");
        let (_, head) = g.by_hand("unit/missing", &[("m.txt", Some("m\n"))], false);
        g.step();
        let (status, title, summary) = g.posted(&head).unwrap();
        assert_eq!(status, Status::Queued);
        assert_eq!(title, "waiting: needs 1 review, qa/approved");
        assert!(
            summary.contains("1 review") && summary.contains("`qa/approved`"),
            "{summary}"
        );
        assert!(
            summary.contains("Forecast: merges onto main without conflict"),
            "{summary}"
        );
    });
}

/// Two rounds with nothing changed between them post nothing the second
/// time.
#[test]
fn no_repeated_posts() {
    support::in_kit(|kit| {
        let g = OnGitHub::new(&kit, "reviews = 1");
        g.by_hand("unit/quiet", &[("q.txt", Some("q\n"))], true);
        g.by_hand("unit/still", &[("r.txt", Some("r\n"))], false);
        g.step();
        let posts = g.posts();
        assert_eq!(posts, 2);
        g.step();
        assert_eq!(g.posts(), posts);
    });
}

/// A conflict seen early: a waiting pull request changing a file a queued
/// one changes otherwise names that one and the file, and runs nothing.
#[test]
fn a_conflict_seen_early() {
    support::in_kit(|kit| {
        let g = OnGitHub::new(&kit, "reviews = 1");
        g.f.world.hold_runs(true);
        let (a, a_head) = g.by_hand("unit/a", &[("plan.py", Some("a\n"))], false);
        g.gh().review(a, "reviewer", "APPROVED", &a_head.0).unwrap();
        let (b, b_head) = g.by_hand("unit/b", &[("plan.py", Some("b\n"))], false);
        g.step();
        assert_eq!(g.of(a).len(), 1);
        assert!(g.of(b).is_empty());
        let (_, _, summary) = g.posted(&b_head).unwrap();
        assert!(
            summary.contains(&format!("conflicts with #{a} in plan.py")),
            "{summary}"
        );
    });
}

/// A draft whose head GitHub serves none of is only a draft. The round
/// names it, submits the pull request that is ready, and posts the draft's
/// check as a draft's, with no forecast.
#[test]
fn a_draft_whose_head_cannot_be_fetched_is_only_a_draft() {
    support::in_kit(|kit| {
        let g = OnGitHub::new(&kit, "");
        g.f.world.hold_runs(true);
        let (draft, draft_head) = g.by_hand("unit/drafted", &[("d.txt", Some("d\n"))], true);
        let (ready, _) = g.by_hand_offered("unit/ready", &[("r.txt", Some("r\n"))]);
        g.headless(draft, true);
        let warned = g.round();
        assert!(
            warned
                .iter()
                .any(|w| w.contains(&format!("pull/{draft}: pull/{draft} has no head"))),
            "{warned:?}"
        );
        assert!(g.of(draft).is_empty(), "{:?}", g.subs());
        assert_eq!(g.of(ready).len(), 1, "{:?}", g.subs());
        let (status, title, summary) = g.posted(&draft_head).unwrap();
        assert_eq!(
            (status, title.as_str()),
            (Status::Queued, "waiting: a draft")
        );
        assert!(!summary.contains("Forecast:"), "{summary}");
    });
}

// ---------------------------------------------------------------------------
// pull-request-submit
// ---------------------------------------------------------------------------

/// First submit: the agent's branch is on GitHub, a pull request from it
/// into `main` is open, titled by the branch with no subject given, and
/// the output names it and what it waits for. Submit again: the same pull
/// request has the new head, and no second is opened.
#[test]
fn submit_opens_then_updates_a_pull_request() {
    support::in_kit(|kit| {
        let g = OnGitHub::new(&kit, "reviews = 1");
        let w = g.session("review", &[("r.txt", "r\n")]);
        let said = g.submitted(&w, &["--no-wait"]);
        let pull = g.pull_from("unit/review");
        assert!(pull.open && !pull.draft && pull.base == "main");
        assert_eq!(Some(Rev::new(pull.head.clone())), g.pushed("unit/review"));
        assert!(
            pull.body.contains("<!-- sluice: agent=unit/review -->"),
            "{}",
            pull.body
        );
        assert_eq!(pull.title, "unit/review");
        assert!(
            said.contains(&format!(
                "pushed unit/review · opened #{}: unit/review",
                pull.number
            )),
            "{said}"
        );
        assert!(said.contains("waiting: needs 1 review"), "{said}");
        assert!(g.of(pull.number).is_empty());
        let again = g.commit_in(&w, &[("r2.txt", "r2\n")]);
        let said = g.submitted(&w, &["--no-wait"]);
        assert!(
            said.contains(&format!("updated #{}", pull.number)),
            "{said}"
        );
        let held = g.forge.held().unwrap();
        assert_eq!(held.pulls.len(), 1);
        assert_eq!(held.pulls[0].head, again.0);
    });
}

/// The pull request of a bolt's branch submitted with no subject is titled
/// by its name, never by its first commit, its proposal's.
#[test]
fn a_bolt_submitted_with_no_subject_is_titled_by_its_branch() {
    support::in_kit(|kit| {
        let g = OnGitHub::new(&kit, "reviews = 1");
        let w = g.worktree_on("bolt/review-cards");
        g.commit_message(&w, "proposal.md", "docs(openspec): propose review-cards");
        g.commit_message(&w, "cards.txt", "feat(cards): batch review cards");
        let said = g.submitted(&w, &["--no-wait"]);
        let pull = g.pull_from("bolt/review-cards");
        assert_eq!(pull.title, "bolt/review-cards");
        assert!(
            said.contains(&format!("opened #{}: bolt/review-cards", pull.number)),
            "{said}"
        );
    });
}

/// A submit whose push of its branch got no answer ends with sluice's own
/// exit, naming the ref and the head that GitHub may hold, and opens nothing.
/// The same submit again opens the one pull request.
#[test]
fn a_submit_again_after_a_push_with_no_answer_opens_one_pull_request() {
    support::in_kit(|kit| {
        let g = OnGitHub::new(&kit, "reviews = 1");
        let w = g.session("review", &[("r.txt", "r\n")]);
        *g.host().refs.unanswered.locked() = true;
        let (code, said) = g.submit(&w, &["--no-wait"]);
        assert_eq!(code, 3, "{said}");
        let head = g.pushed("unit/review").expect("the branch was pushed");
        let may = format!("origin may hold refs/heads/unit/review at {head}");
        assert!(said.contains(&may), "{said}");
        assert!(g.forge.held().unwrap().pulls.is_empty());

        g.submitted(&w, &["--no-wait"]);
        g.submitted(&w, &["--no-wait"]);
        assert_eq!(g.forge.held().unwrap().pulls.len(), 1);
        assert_eq!(g.pull_from("unit/review").head, head.0);
    })
}

/// The pull request of a session submitted with a subject is titled by
/// it, as written.
#[test]
fn a_session_submitted_with_a_subject_is_titled_by_it() {
    support::in_kit(|kit| {
        let g = OnGitHub::new(&kit, "reviews = 1");
        let w = g.session("review", &[("r.txt", "r\n")]);
        let said = g.submitted(&w, &["--no-wait", "--subject", "Batch review cards"]);
        let pull = g.pull_from("unit/review");
        assert_eq!(pull.title, "Batch review cards");
        assert!(
            said.contains(&format!(
                "pushed unit/review · opened #{}: Batch review cards",
                pull.number
            )),
            "{said}"
        );
    });
}

/// Whatever titles a pull request, its description holds every commit's
/// message whole, oldest first, and the title is neither's.
#[test]
fn the_description_still_carries_the_commits() {
    support::in_kit(|kit| {
        let g = OnGitHub::new(&kit, "reviews = 1");
        let w = g.worktree("cards");
        g.commit_message(&w, "one.txt", "Add the first card\n\nWith its reasons.");
        g.commit_message(&w, "two.txt", "Add the second card");
        g.submitted(&w, &["--no-wait", "--subject", "Batch review cards"]);
        let pull = g.pull_from("unit/cards");
        assert_eq!(
            pull.body,
            "Add the first card\n\nWith its reasons.\n\nAdd the second card\n\n\
             <!-- sluice: agent=unit/cards -->"
        );
        assert_eq!(pull.title, "Batch review cards");
    });
}

/// sluice opened the pull request titled by its branch; a new head
/// submitted with a subject retitles it.
#[test]
fn a_new_head_with_a_subject_retitles_it() {
    support::in_kit(|kit| {
        let g = OnGitHub::new(&kit, "reviews = 1");
        let w = g.session("review", &[("r.txt", "r\n")]);
        g.submitted(&w, &["--no-wait"]);
        let n = g.pull_from("unit/review").number;
        assert_eq!(g.pull_from("unit/review").title, "unit/review");
        let head = g.commit_in(&w, &[("r2.txt", "r2\n")]);
        let said = g.submitted(&w, &["--no-wait", "--subject", "Batch review cards"]);
        let pull = g.pull_from("unit/review");
        assert_eq!((pull.number, pull.head.as_str()), (n, head.0.as_str()));
        assert_eq!(pull.title, "Batch review cards");
        assert!(
            said.contains(&format!("updated #{n}: Batch review cards")),
            "{said}"
        );
        assert_eq!(g.forge.held().unwrap().pulls.len(), 1);
    });
}

/// A new head submitted with no subject leaves the pull request's title as
/// it is, and asks nothing of who opened it.
#[test]
fn a_new_head_with_no_subject_keeps_the_title() {
    support::in_kit(|kit| {
        let g = OnGitHub::new(&kit, "reviews = 1");
        let w = g.session("review", &[("r.txt", "r\n")]);
        g.submitted(&w, &["--no-wait", "--subject", "Batch review cards"]);
        let logins = g.forge.logins();
        let head = g.commit_in(&w, &[("r2.txt", "r2\n")]);
        let said = g.submitted(&w, &["--no-wait"]);
        let pull = g.pull_from("unit/review");
        assert_eq!(pull.head, head.0);
        assert_eq!(pull.title, "Batch review cards");
        assert!(
            said.contains(&format!("updated #{}: Batch review cards", pull.number)),
            "{said}"
        );
        assert_eq!(g.forge.logins(), logins);
    });
}

/// A worktree on `unit/<name>` with one commit of `message`, pushed to
/// GitHub, and a pull request from it opened by `author` and titled
/// `title`, a draft; returns the worktree and the request's number.
fn opened_by(g: &OnGitHub, author: &str, name: &str, message: &str, title: &str) -> (String, u64) {
    let w = g.worktree(name);
    let head = g.commit_message(&w, &format!("{name}.txt"), message);
    let n = g
        .gh()
        .open_by(author, "main", &w, &head.0, true, None)
        .unwrap();
    g.gh().edit(&repo(), n, Some(title), "").unwrap();
    (w, n)
}

/// A pull request sluice opened while it titled them by the first commit is
/// retitled by the next subject, which asks who opened it.
#[test]
fn a_request_opened_before_titles_changed_is_retitled() {
    support::in_kit(|kit| {
        let g = OnGitHub::new(&kit, "reviews = 1");
        let proposal = "docs(openspec): propose review";
        let (w, n) = opened_by(&g, "sluice", "review", proposal, proposal);
        let logins = g.forge.logins();
        g.submitted(&w, &["--no-wait", "--subject", "Batch review cards"]);
        let pull = g.pull_from("unit/review");
        assert_eq!(pull.number, n);
        assert_eq!(pull.title, "Batch review cards");
        assert!(pull.body.starts_with(proposal), "{}", pull.body);
        assert_eq!(g.forge.logins(), logins + 1);
    });
}

/// A request a person opened keeps their title and the text of their
/// description, whatever the subject; the submit adds its marks beneath,
/// once however often it runs, and marks it ready at the head submitted.
#[test]
fn a_subject_on_a_request_opened_by_hand_leaves_its_title() {
    support::in_kit(|kit| {
        let g = OnGitHub::new(&kit, "reviews = 1");
        let (w, n) = opened_by(
            &g,
            "person",
            "review",
            "Change r.txt",
            "Review cards, first pass",
        );
        g.gh().describe(n, "Reviewers: start at cards.rs").unwrap();
        let head = g.pull_from("unit/review").head;
        g.submitted(&w, &["--no-wait"]);
        let said = g.submitted(&w, &["--no-wait", "--subject", "Batch review cards"]);
        let pull = g.pull_from("unit/review");
        assert_eq!(pull.number, n);
        assert_eq!(pull.title, "Review cards, first pass");
        assert_eq!(
            pull.body,
            "Reviewers: start at cards.rs\n\n<!-- sluice: agent=unit/review -->"
        );
        assert!(!pull.draft && pull.head == head, "{pull:?}");
        assert!(
            said.contains(&format!("updated #{n}: Review cards, first pass")),
            "{said}"
        );
    });
}

/// The description of a request a submit opened, once a person edited it,
/// keeps their text at every later submit, whose marks take the place of the
/// last; where GitHub would not hold the text and the marks, the text stays
/// alone.
#[test]
fn a_description_a_person_edited_stays() {
    support::in_kit(|kit| {
        let g = OnGitHub::new(&kit, "reviews = 1");
        let w = g.session("edited", &[("e.txt", "e\n")]);
        g.submitted(&w, &["--no-wait", "--priority", "5"]);
        let n = g.pull_from(&w).number;
        g.gh()
            .describe(n, "Read e.txt first.\n\n<!-- sluice: priority=5 -->")
            .unwrap();
        let head = g.commit_in(&w, &[("e2.txt", "e\n")]);
        g.submitted(&w, &["--no-wait"]);
        let pull = g.pull_from(&w);
        assert_eq!(pull.head, head.0);
        assert_eq!(
            pull.body,
            "Read e.txt first.\n\n<!-- sluice: agent=unit/edited -->"
        );
        let long = "x".repeat(pulls::DESCRIPTION_LIMIT);
        g.gh().describe(n, &long).unwrap();
        g.commit_in(&w, &[("e3.txt", "e\n")]);
        g.submitted(&w, &["--no-wait"]);
        assert!(g.pull_from(&w).body == long, "the text alone");
    });
}

/// Somebody else pushed a commit to the branch of an agent's request, and
/// the agent's worktree lacks it: its submit is refused, alone and in a
/// group, naming the commit, and nothing is pushed, edited, marked or
/// withdrawn for any worktree. Once the worktree takes the commit in, the
/// submit goes on.
#[test]
fn a_submit_that_lacks_the_requests_head_is_refused_and_pushes_nothing() {
    support::in_kit(|kit| {
        let g = OnGitHub::new(&kit, "");
        g.f.world.hold_runs(true);
        let w = g.session("lacks", &[("l.txt", "l\n")]);
        g.submitted(&w, &["--no-wait"]);
        let n = g.pull_from(&w).number;
        let theirs = g.pushed_by_another(n, "Fix the lock\n\nIt was open.");
        let own = g.commit_in(&w, &[("more.txt", "more\n")]);
        let other = g.session("other", &[("o.txt", "o\n")]);
        let stands = || -> Vec<(Value, Value)> {
            let subs = g.of(n);
            subs.iter()
                .map(|s| (s["head"].clone(), s["state"].clone()))
                .collect()
        };
        let (pull, subs) = (g.pull_from(&w), stands());

        let (code, said) = g.submit(&w, &["--no-wait"]);
        assert_eq!(code, 2, "{said}");
        for part in [
            "refused: ",
            &format!("lacks 1 commit of pull request #{n}"),
            &format!("{} Fix the lock", theirs.short()),
            "takes it into its branch and submits again",
        ] {
            assert!(said.contains(part), "{part}: {said}");
        }
        assert!(!said.contains("It was open"), "its subject alone: {said}");
        assert!(!said.contains("--force"), "a request is open: {said}");
        let (code, out) = g.submit_group(&[other.clone(), w.clone()], &["--no-wait", "--json"]);
        assert_eq!(code, 2, "{out}");
        let doc = last_document(&out);
        assert_eq!(doc["error"]["worktrees"], serde_json::json!([w]), "{doc}");
        assert_eq!(doc["error"]["kind"], "refused", "{doc}");
        assert!(
            doc["error"]["message"]
                .as_str()
                .is_some_and(|m| m.contains("Fix the lock")),
            "{doc}"
        );
        assert_eq!(g.pushed(&other), None);
        assert_eq!(g.pull_from(&w), pull);
        assert_eq!(stands(), subs, "its submission stands");
        assert_eq!(g.word(&own), Value::Null);

        let taken_in = g.f.world.merge_ours(&own, &theirs, "Take the fix in");
        g.moves(&w, &taken_in);
        g.submitted(&w, &["--no-wait"]);
        assert_eq!(g.pull_from(&w).head, taken_in.0);
        assert_eq!(g.word(&taken_in)["offers"], true);
    });
}

/// The request from the agent's branch is into `bolt/x`, and another person
/// pushed a commit to it. A submit into `main`, where the branch has no
/// request, is refused as one into `bolt/x` is, and pushes nothing. With the
/// commit taken in it goes through, its push leased on the head read.
#[test]
fn a_submit_into_another_branch_overwrites_no_commit_either() {
    support::in_kit(|kit| {
        let g = OnGitHub::with_bolt(&kit);
        g.f.world.hold_runs(true);
        let w = g.session("two-bases", &[("t.txt", "t\n")]);
        let own = g.f.seams().driver.session(&w).unwrap().head;
        let n = g
            .gh()
            .open_by("person", "bolt/x", &w, &own.0, false, None)
            .unwrap();
        let theirs = g.pushed_by_another(n, "Fix the lock");
        let (code, said) = g.submit(&w, &["--no-wait"]);
        assert_eq!(code, 2, "{said}");
        for part in [
            &format!("lacks 1 commit of pull request #{n}"),
            &format!("{} Fix the lock", theirs.short()),
        ] {
            assert!(said.contains(part), "{part}: {said}");
        }
        assert_eq!(g.pushed(&w), None);
        assert_eq!(g.pull_from(&w).head, theirs.0);

        let taken_in = g.f.world.merge_ours(&own, &theirs, "Take the fix in");
        g.moves(&w, &taken_in);
        let raced = g.f.world.work(&theirs, &[("late.txt", Some("late\n"))]);
        let host = g.host();
        host.refs.racing.locked().insert(w.clone(), raced.clone());
        let (code, said) = g.submit(&w, &["--no-wait"]);
        assert_eq!(code, sluice::INTERNAL, "{said}");
        assert_eq!(g.pull_from(&w).head, raced.0, "the late commit stays");
    });
}

/// An agent rebases the branch it submitted, in the worktree it submitted it
/// from: the next submit replaces its own head and offers the rebased one.
#[test]
fn an_agent_rebases_its_own_submitted_branch() {
    support::in_kit(|kit| {
        let g = OnGitHub::new(&kit, "");
        g.f.world.hold_runs(true);
        let w = g.session("rebased", &[("r.txt", "r\n")]);
        g.submitted(&w, &["--no-wait"]);
        let n = g.pull_from(&w).number;
        let head = g.rebase(&w, &[("r.txt", Some("r\n"))]);
        g.submitted(&w, &["--no-wait"]);
        assert_eq!(g.pull_from(&w).head, head.0);
        assert_eq!(g.word(&head)["offers"], true);
        let subs = g.of_after(n, 1);
        assert_eq!(subs.last().unwrap()["head"], head.0.as_str(), "{subs:?}");
    });
}

/// A refused group act offers nothing, and its heads are its submitter's own
/// all the same: each is amended or rebased and submitted again.
#[test]
fn a_refused_groups_heads_are_their_submitters_to_amend() {
    support::in_kit(|kit| {
        let g = OnGitHub::new(&kit, "reviews = 1");
        let ws = g.sessions(&["g1", "g2"]);
        let (code, said) = g.submit_group(&ws, &["--no-wait"]);
        assert_eq!(code, 2, "{said}");
        let head = g.rebase(&ws[0], &[("g1.txt", Some("amended\n"))]);
        g.submitted(&ws[0], &["--no-wait"]);
        assert_eq!(g.pull_from(&ws[0]).head, head.0);
        assert_eq!(g.word(&head)["offers"], true);
    });
}

/// A submitter whose only name is an address, as `ann@laptop`, is named
/// nowhere on GitHub, and its work is its own all the same: it rebases what
/// it submitted, and withdraws it by its own name, which nobody else does.
#[test]
fn a_submitter_the_public_may_not_read_keeps_its_own_work() {
    support::in_kit(|kit| {
        let g = OnGitHub::new(&kit, "");
        g.f.world.hold_runs(true);
        let w = g.session("nameless", &[("n.txt", "n\n")]);
        let own = g.agent(&w, "ann@laptop");
        g.submitted(&w, &["--no-wait"]);
        assert_eq!(g.word(&own)["by"], Value::Null);
        let n = g.pull_from(&w).number;
        g.step();
        let head = g.rebase(&w, &[("n.txt", Some("n again\n"))]);
        g.agent(&w, "ann@laptop");
        g.submitted(&w, &["--no-wait"]);
        assert_eq!(g.pull_from(&w).head, head.0);
        let subs = g.of_after(n, 1);
        let last = subs.last().unwrap();
        assert_eq!(last["head"], head.0.as_str(), "{subs:?}");
        let id = last["id"].as_u64().unwrap().to_string();
        let (code, said) = g.withdraw_in(&w, &id, "bob@laptop");
        assert_ne!(code, 0, "{said}");
        let (code, said) = g.withdraw_in(&w, &id, "ann@laptop");
        assert_eq!(code, 0, "{said}");
        let subs = g.of(n);
        assert_eq!(subs.last().unwrap()["state"], "withdrawn", "{subs:?}");
    });
}

/// A person's commit on top of an agent's submitted work is not the agent's
/// to overwrite: its rebase, which lacks the commit, is refused, and the
/// branch stays where the person put it.
#[test]
fn a_rebase_over_a_persons_commit_is_refused() {
    support::in_kit(|kit| {
        let g = OnGitHub::new(&kit, "reviews = 1");
        let w = g.session("over", &[("o.txt", "o\n")]);
        g.submitted(&w, &["--no-wait"]);
        let n = g.pull_from(&w).number;
        let theirs = g.pushed_by_another(n, "Fix the lock");
        g.rebase(&w, &[("o.txt", Some("o\n"))]);
        let (code, said) = g.submit(&w, &["--no-wait"]);
        assert_eq!(code, 2, "{said}");
        assert!(
            said.contains(&format!("{} Fix the lock", theirs.short())),
            "{said}"
        );
        assert_eq!(g.pull_from(&w).head, theirs.0);
    });
}

/// Two people on `unit/review` in two repositories, no agent named, go by
/// one name, their branch's: the second, whose own branch never held what
/// the first submitted, is refused, naming the first one's commit.
#[test]
fn two_submitters_of_one_name_overwrite_nothing() {
    support::in_kit(|kit| {
        let g = OnGitHub::new(&kit, "reviews = 1");
        let w = g.session("review", &[("first.txt", "1\n")]);
        g.submitted(&w, &["--no-wait"]);
        let first = g.pull_from(&w).head;
        g.be("b");
        g.rebase(&w, &[("second.txt", Some("2\n"))]);
        let (code, said) = g.submit(&w, &["--no-wait"]);
        assert_eq!(code, 2, "{said}");
        assert!(said.contains("Change first.txt"), "{said}");
        assert_eq!(g.pull_from(&w).head, first);
        assert_eq!(g.word(&Rev::new(&first))["by"], w.as_str());
    });
}

/// A commit that reaches the branch after a submit read its head and before
/// its push arrives refuses the push: the commit stays on the branch, and
/// the submit's own head is offered to nobody.
#[test]
fn a_commit_pushed_during_a_submit_stays_on_the_branch() {
    support::in_kit(|kit| {
        let g = OnGitHub::new(&kit, "");
        g.f.world.hold_runs(true);
        let w = g.session("raced", &[("r.txt", "r\n")]);
        g.submitted(&w, &["--no-wait"]);
        let at = Rev::new(g.pull_from(&w).head);
        let own = g.commit_in(&w, &[("own.txt", "own\n")]);
        let theirs = g.f.world.work(&at, &[("theirs.txt", Some("theirs\n"))]);
        let host = g.host();
        host.refs.racing.locked().insert(w.clone(), theirs.clone());
        let (code, said) = g.submit(&w, &["--no-wait"]);
        assert_eq!(code, sluice::INTERNAL, "{said}");
        assert!(
            said.contains(&format!("pushing {w} to origin failed")),
            "{said}"
        );
        assert_eq!(g.pull_from(&w).head, theirs.0);
        assert_eq!(g.word(&own), Value::Null);
        assert_eq!(g.word(&theirs), Value::Null);
    });
}

/// The branch holds another person's commit on GitHub and no request is open
/// from it, since none was opened yet or somebody closed it: a submit that
/// lacks the commit is refused, naming it, and pushes and opens nothing. With
/// the commit taken in it goes through.
#[test]
fn a_submit_with_no_open_request_overwrites_no_commit() {
    for closed in [false, true] {
        support::in_kit(move |kit| {
            let g = OnGitHub::new(&kit, "reviews = 1");
            let w = g.session("shared", &[("s.txt", "s\n")]);
            let own = g.f.seams().driver.session(&w).unwrap().head;
            if closed {
                g.submitted(&w, &["--no-wait"]);
                g.gh().close(g.pull_from(&w).number).unwrap();
            }
            let before = (g.pushed(&w), g.forge.held().unwrap().pulls.len());
            let lock = [("lock.txt", Some("fixed\n"))];
            let theirs = g.f.world.work_saying(&own, &lock, "Fix the lock");
            let host = g.host();
            host.refs.moved.locked().insert(w.clone(), theirs.clone());
            let (code, said) = g.submit(&w, &["--no-wait"]);
            assert_eq!(code, 2, "{said}");
            for part in [
                "lacks 1 commit that its branch on the remote holds",
                &format!("{} Fix the lock", theirs.short()),
            ] {
                assert!(said.contains(part), "{part}: {said}");
            }
            let after = (g.pushed(&w), g.forge.held().unwrap().pulls.len());
            assert_eq!(after, before, "nothing pushed or opened");

            let taken_in = g.f.world.merge_ours(&own, &theirs, "Take the fix in");
            g.moves(&w, &taken_in);
            g.submitted(&w, &["--no-wait"]);
            assert_eq!(g.pushed(&w), Some(taken_in));
        })
    }
}

/// An agent pushed its branch itself, with no submit, and rebased it: nothing
/// says that what the branch holds is its own, so its submit is refused, giving
/// the push that replaces exactly that. Once the agent ran it, the submit goes
/// through, and nothing that the rebase dropped comes back.
#[test]
fn an_agent_that_rebased_a_branch_it_pushed_itself_is_given_the_push() {
    support::in_kit(|kit| {
        let g = OnGitHub::new(&kit, "reviews = 1");
        let w = g.session("by-itself", &[("i.txt", "i\n")]);
        let pushed = g.f.seams().driver.session(&w).unwrap().head;
        let host = g.host();
        host.refs.moved.locked().insert(w.clone(), pushed.clone());
        let head = g.rebase(&w, &[("i.txt", Some("better\n"))]);
        let (code, said) = g.submit(&w, &["--no-wait"]);
        assert_eq!(code, 2, "{said}");
        let command = format!("git push --force-with-lease={w}:{pushed} origin HEAD:{w}");
        assert!(
            said.contains(&format!("`{command}`, then submit again.")),
            "{said}"
        );
        assert_eq!(g.pushed(&w), None);

        host.refs.moved.locked().insert(w.clone(), head.clone());
        g.submitted(&w, &["--no-wait"]);
        assert_eq!(g.pull_from(&w).head, head.0);
    });
}

/// An agent whose request was closed amends what it submitted, and submits
/// it again: the branch holds its own work alone, which it may replace.
#[test]
fn an_agent_amends_the_work_of_a_closed_request() {
    support::in_kit(|kit| {
        let g = OnGitHub::new(&kit, "reviews = 1");
        let w = g.session("amended", &[("a.txt", "a\n")]);
        g.submitted(&w, &["--no-wait"]);
        let pull = g.pull_from(&w);
        g.gh().close(pull.number).unwrap();
        let host = g.host();
        let held = Rev::new(&pull.head);
        host.refs.moved.locked().insert(w.clone(), held);
        let head = g.rebase(&w, &[("a.txt", Some("better\n"))]);
        g.submitted(&w, &["--no-wait"]);
        assert_eq!(g.pushed(&w), Some(head));
    });
}

/// What `wt submit` run again makes of the worktree `w`'s request: whether
/// it stands, by what `sluice submit --status --json` says of it.
fn stands(g: &OnGitHub, w: &str) -> bool {
    use sluice::profiles::worktrunk::{standing, Standing};
    let (code, out) = g.submit(w, &["--status", "--json"]);
    match standing(Some(code), out.as_bytes(), b"") {
        Ok(Standing::Nothing) => false,
        Ok(_) => true,
        Err(e) => panic!("{e}: {out}"),
    }
}

/// A request with no word does not stand, so a run again of `wt submit`
/// submits it: one a person opened, whether it waits for a word alone or
/// for a review as well, on the host that leads the branch and on another,
/// before the lead read it and after. Offered by a submit, or approved, it
/// stands while it waits, and not once it was withdrawn.
#[test]
fn a_request_with_no_word_does_not_stand() {
    for (lead, conditions) in [
        ("a", ""),
        ("a", "reviews = 1"),
        ("b", ""),
        ("b", "reviews = 1"),
    ] {
        support::in_kit(move |kit| {
            let conditions = format!("{conditions}\nchecks = [\"qa/approved\"]");
            let g = OnGitHub::unled(&kit, &conditions, "");
            let case = format!("{lead} leads, {conditions}");
            g.leads(lead);
            g.be("a");
            let opened = |name: &str| {
                let (w, n) = opened_by(&g, "person", name, "By hand", "By hand");
                g.gh().set_draft(n, false).unwrap();
                (w, n)
            };
            let read_by_the_lead = || {
                g.be(lead);
                g.step();
                g.be("a");
                g.interval_passes();
            };
            let (w, _) = opened("submitted");
            assert!(!stands(&g, &w), "{case}: not read by the lead");
            read_by_the_lead();
            assert!(!stands(&g, &w), "{case}");
            g.submitted(&w, &["--no-wait"]);
            assert!(stands(&g, &w), "{case}: offered by a submit");
            read_by_the_lead();
            assert!(stands(&g, &w), "{case}: offered by a submit");

            let (w, n) = opened("approved");
            g.approve(n);
            assert!(stands(&g, &w), "{case}: approved");

            let (w, n) = opened("approved-late");
            read_by_the_lead();
            assert!(!stands(&g, &w), "{case}: read by the lead with no word");
            g.approve(n);
            assert!(stands(&g, &w), "{case}: approved since the lead read it");
        })
    }
    support::in_kit(|kit| {
        let g = OnGitHub::new(&kit, "");
        g.f.world.hold_runs(true);
        let (w, n) = opened_by(&g, "person", "withdrawn", "By hand", "By hand");
        g.gh().set_draft(n, false).unwrap();
        g.approve(n);
        g.step();
        let id = g.of(n)[0]["id"].as_u64().unwrap().to_string();
        assert!(stands(&g, &w));
        let (code, said) = g.sluice(&["withdraw", &id, "--as", "operator"]);
        assert_eq!(code, 0, "{said}");
        g.step();
        assert!(!stands(&g, &w));
    });
}

/// The state `sluice submit --status --json` gives the worktree `w`'s
/// request.
fn state_of(g: &OnGitHub, w: &str) -> String {
    let doc = last_document(&g.submitted(w, &["--status", "--json"]));
    doc["state"].as_str().unwrap_or_default().to_string()
}

/// Host B leads main and posted that a request opened by hand has no word,
/// or that its submission was withdrawn; a submit on A offers the head. Until
/// B's next pass its check says so still, and the request stands on A, its
/// state saying who takes it in.
#[test]
fn an_offer_the_lead_has_not_read_stands() {
    support::in_kit(|kit| {
        let g = OnGitHub::unled(&kit, "", "");
        g.f.world.hold_runs(true);
        g.leads("b");
        g.be("a");
        let opened = |name: &str| {
            let (w, n) = opened_by(&g, "person", name, "By hand", "By hand");
            g.gh().set_draft(n, false).unwrap();
            (w, n)
        };
        let (waits, n) = opened("waits");
        let (withdrawn, m) = opened("withdrawn");
        g.approve(m);
        g.be("b");
        g.step();
        let id = g.of(m)[0]["id"].as_u64().unwrap().to_string();
        let (code, said) = g.sluice(&["withdraw", &id, "--as", "operator"]);
        assert_eq!(code, 0, "{said}");
        g.interval_passes();
        g.step();
        g.be("a");
        g.interval_passes();
        for (w, n, says) in [
            (waits, n, NEEDS_A_WORD),
            (withdrawn, m, "waiting: withdrawn by the operator"),
        ] {
            assert_eq!(g.shows(n), says);
            assert_eq!(state_of(&g, &w), says);
            assert!(!stands(&g, &w), "{says}");
            g.submitted(&w, &["--no-wait", "--priority", "5"]);
            g.interval_passes();
            assert_eq!(g.shows(n), says, "B has not read it since");
            assert_eq!(state_of(&g, &w), "waiting to be taken in by b", "{says}");
            assert!(stands(&g, &w), "{says}");
        }
    });
}

/// A request that a submit opened, withdrawn, and which GitHub would not
/// mark a draft, is held out of draft: it stands nowhere, on the host that
/// leads the branch either, until somebody offers its head again.
#[test]
fn a_request_held_out_of_draft_does_not_stand() {
    support::in_kit(|kit| {
        let g = OnGitHub::new(&kit, "");
        g.f.world.hold_runs(true);
        let w = g.session("undrafted", &[("u.txt", "u\n")]);
        g.submitted(&w, &["--no-wait"]);
        let n = g.pull_from(&w).number;
        g.step();
        let id = g.of(n)[0]["id"].as_u64().unwrap().to_string();
        g.forge.refuse_drafts(true);
        let (code, said) = g.sluice(&["withdraw", &id, "--as", "operator"]);
        assert_eq!(code, 0, "{said}");
        g.round();
        assert!(!g.is_draft(n));
        assert_eq!(state_of(&g, &w), "waiting: the next submit");
        assert!(!stands(&g, &w));
        g.a_second_passes();
        g.approve(n);
        assert!(stands(&g, &w), "approved since");
    });
}

/// How a request that host B holds for the next submit came out of draft with
/// no word for its head.
#[derive(Clone, Copy, Debug)]
enum OutOfDraft {
    /// Withdrawn, and GitHub refused the draft mark.
    DraftRefused,
    /// Withdrawn, and a person marked it ready.
    WithdrawnThenReadied,
    /// At a head that no submit pushed, and a person marked it ready.
    MovedThenReadied,
}

/// Host B leads main and holds a request that a submit on A opened, its check
/// saying that it waits for the next submit, and the request is out of draft
/// though nobody offered its head. It does not stand on A, until a submit on A
/// offers the head, which stands before B's next pass.
#[test]
fn a_request_another_host_holds_out_of_draft_does_not_stand() {
    for how in [
        OutOfDraft::DraftRefused,
        OutOfDraft::WithdrawnThenReadied,
        OutOfDraft::MovedThenReadied,
    ] {
        support::in_kit(move |kit| {
            let g = OnGitHub::unled(&kit, "", "");
            g.f.world.hold_runs(true);
            let (w, pull) = g.opened_here_held_by_b("held-there");
            let n = pull.number;
            g.be("b");
            g.step_until("taken in by B", |g| !g.of(n).is_empty());
            if let OutOfDraft::MovedThenReadied = how {
                g.push_from(&w, &[("fix.txt", "a fix\n")]);
            } else {
                g.forge
                    .refuse_drafts(matches!(how, OutOfDraft::DraftRefused));
                let id = g.of(n)[0]["id"].as_u64().unwrap().to_string();
                let (code, said) = g.sluice(&["withdraw", &id, "--as", "operator"]);
                assert_eq!(code, 0, "{said}");
            }
            g.round();
            g.round();
            assert_eq!(g.shows(n), "waiting: the next submit", "{how:?}");
            if !matches!(how, OutOfDraft::DraftRefused) {
                assert!(g.is_draft(n), "{how:?}");
                g.a_second_passes();
                g.gh().set_draft(n, false).unwrap();
            }
            g.forge.refuse_drafts(false);
            assert!(!g.is_draft(n), "{how:?}");

            g.be("a");
            g.interval_passes();
            assert_eq!(state_of(&g, &w), "waiting: the next submit", "{how:?}");
            assert!(!stands(&g, &w), "{how:?}");

            g.submitted(&w, &["--no-wait"]);
            g.interval_passes();
            assert_eq!(
                g.shows(n),
                "waiting: the next submit",
                "{how:?}: B has not read it since"
            );
            assert_eq!(state_of(&g, &w), "waiting to be taken in by b", "{how:?}");
            assert!(stands(&g, &w), "{how:?}");
        })
    }
}

/// Another person pushed a commit to the branch of a request, and the
/// agent's host, which does not lead the branch, lacks it. Whether the
/// request stands is answered, the commit fetched, and the submit that
/// follows is refused, naming it.
#[test]
fn the_status_of_a_head_this_host_lacks_is_read() {
    for conditions in ["", "reviews = 1"] {
        support::in_kit(move |kit| {
            let g = OnGitHub::unled(&kit, conditions, "");
            let (w, pull) = g.opened_here_held_by_b("behind");
            let theirs = g.pushed_by_another(pull.number, "Fix the lock");
            let kept = format!("refs/sluice/origin/pull/{}", pull.number);
            let host = g.host();
            let held = || host.refs.own.locked().get(&kept).cloned();
            assert_ne!(held().as_ref(), Some(&theirs), "A lacks it");
            g.interval_passes();
            assert!(!stands(&g, &w), "{conditions}");
            assert_eq!(held().as_ref(), Some(&theirs), "fetched for its policy");
            let (code, said) = g.submit(&w, &["--no-wait"]);
            assert_eq!(code, 2, "{said}");
            assert!(
                said.contains(&format!("{} Fix the lock", theirs.short())),
                "{said}"
            );
            assert_eq!(g.pull_from(&w).head, theirs.0);
        })
    }
}

/// Step until pull request `n`'s submission lands; returns it.
fn landed(g: &OnGitHub, n: u64) -> Value {
    g.step_until("landed", |g| g.of(n).iter().any(|s| s["state"] == "landed"));
    g.of(n)
        .into_iter()
        .find(|s| s["state"] == "landed")
        .unwrap()
}

/// The message of the commit `sub`, a submission of `main`, landed as.
fn landing_message(g: &OnGitHub, sub: &Value) -> String {
    g.f.world
        .message(&Rev::new(sub["landed_as"].as_str().expect("landed")))
}

/// A request a submit opened with a subject is taken with its title as the
/// submission's subject, so its landing commit names the work by it, its
/// trailers still naming the request's place.
#[test]
fn a_request_sluice_opened_with_a_subject_lands_named_by_it() {
    support::in_kit(|kit| {
        let g = OnGitHub::new(&kit, "");
        let w = g.session("review", &[("r.txt", "r\n")]);
        g.submitted(&w, &["--no-wait", "--subject", "Batch review cards"]);
        let n = g.pull_from("unit/review").number;
        let sub = landed(&g, n);
        let m = landing_message(&g, &sub);
        let id = &sub["id"];
        assert_eq!(
            m.lines().next(),
            Some(format!("chore(land): #{id} Batch review cards").as_str()),
            "{m}"
        );
        let from = format!(
            "\nSluice-From: {} (pull/{n})\n",
            sub["from"]["agent"].as_str().unwrap()
        );
        assert!(m.contains(&from), "{m}");
    });
}

/// A request a person opened lands named by the title they gave it.
#[test]
fn a_request_a_person_opened_lands_named_by_its_title() {
    support::in_kit(|kit| {
        let g = OnGitHub::new(&kit, "");
        let (n, _) = g.by_hand_offered("unit/hand", &[("h.txt", Some("h\n"))]);
        g.gh()
            .edit(&repo(), n, Some("Review cards, first pass"), "Hand work.")
            .unwrap();
        let sub = landed(&g, n);
        let m = landing_message(&g, &sub);
        assert_eq!(
            m.lines().next(),
            Some(format!("chore(land): #{} Review cards, first pass", sub["id"]).as_str()),
            "{m}"
        );
    });
}

/// A pull request titled by a Conventional Commit lands with its title as
/// the first line whole, and its number in `Sluice-Submission`.
#[test]
fn a_request_titled_by_a_conventional_commit_lands_with_that_line() {
    support::in_kit(|kit| {
        let g = OnGitHub::new(&kit, "");
        let (n, _) = g.by_hand_offered("unit/hand", &[("h.txt", Some("h\n"))]);
        g.gh()
            .edit(&repo(), n, Some("feat: batch review cards"), "Hand work.")
            .unwrap();
        let sub = landed(&g, n);
        let m = landing_message(&g, &sub);
        assert_eq!(m.lines().next(), Some("feat: batch review cards"), "{m}");
        assert!(
            m.contains(&format!("\n\nSluice-Submission: {}\n", sub["id"])),
            "{m}"
        );
    });
}

/// A message of `chars` characters: `subject`, a blank line, a body.
fn long_message(subject: &str, chars: usize) -> String {
    let body = "x".repeat(chars - subject.chars().count() - 2);
    format!("{subject}\n\n{body}")
}

/// The line a description gives the commits it holds by subject alone.
fn more_commits(r: usize, name: &str) -> String {
    let s = if r == 1 { "" } else { "s" };
    format!(
        "{r} more commit{s}, each by its subject; all of them in full: \
         https://github.com/o/r/compare/main...unit/{name}"
    )
}

/// A bolt too long for one description: its description holds the first
/// two messages whole, the line counting the third with the compare view,
/// the third's subject and the agent's mark, no longer than GitHub holds.
#[test]
fn a_bolt_too_long_for_one_description() {
    support::in_kit(|kit| {
        let g = OnGitHub::new(&kit, "reviews = 1");
        let w = g.worktree("long");
        let ms: Vec<String> = (1..=3)
            .map(|k| long_message(&format!("Add part {k}"), 30_000))
            .collect();
        for (k, m) in ms.iter().enumerate() {
            g.commit_message(&w, &format!("part-{k}.txt"), m);
        }
        g.submitted(&w, &["--no-wait"]);
        let pull = g.pull_from("unit/long");
        assert!(pull.open, "{pull:?}");
        assert_eq!(
            pull.body,
            format!(
                "{}\n\n{}\n\n{}\n\n- Add part 3\n\n<!-- sluice: agent=unit/long -->",
                ms[0],
                ms[1],
                more_commits(1, "long")
            )
        );
        assert!(pull.body.chars().count() <= 65_536);
    });
}

/// One message longer than GitHub holds: no part of its body, the line
/// counting it with the compare view, its subject and the agent's mark.
#[test]
fn one_message_longer_than_github_holds() {
    support::in_kit(|kit| {
        let g = OnGitHub::new(&kit, "reviews = 1");
        let w = g.worktree("huge");
        g.commit_message(&w, "huge.txt", &long_message("Add the huge file", 70_000));
        g.submitted(&w, &["--no-wait"]);
        let pull = g.pull_from("unit/huge");
        assert!(pull.open, "{pull:?}");
        assert_eq!(
            pull.body,
            format!(
                "{}\n\n- Add the huge file\n\n<!-- sluice: agent=unit/huge -->",
                more_commits(1, "huge")
            )
        );
    });
}

/// A new commit, submitted again: the description holds both messages,
/// oldest first, then the agent's mark.
#[test]
fn a_new_commit_submitted_again_is_described() {
    support::in_kit(|kit| {
        let g = OnGitHub::new(&kit, "reviews = 1");
        let w = g.worktree("again");
        g.commit_message(&w, "first.txt", "Add the first file");
        g.submitted(&w, &["--no-wait"]);
        assert_eq!(
            g.pull_from("unit/again").body,
            "Add the first file\n\n<!-- sluice: agent=unit/again -->"
        );
        g.commit_message(&w, "second.txt", "Add the second file");
        g.submitted(&w, &["--no-wait"]);
        assert_eq!(
            g.pull_from("unit/again").body,
            "Add the first file\n\nAdd the second file\n\n<!-- sluice: agent=unit/again -->"
        );
    });
}

/// Submitted again at the same head: the second submit does not edit the
/// pull request; the request stands there, so the submit answers with it.
#[test]
fn submitted_again_at_the_same_head_edits_nothing() {
    support::in_kit(|kit| {
        let g = OnGitHub::new(&kit, "reviews = 1");
        let w = g.session("same", &[("same.txt", "same\n")]);
        g.submitted(&w, &["--no-wait"]);
        let before = g.pull_from("unit/same");
        g.a_second_passes();
        let said = g.submitted(&w, &["--no-wait"]);
        assert!(said.contains("waiting: needs 1 review"), "{said}");
        let after = g.pull_from("unit/same");
        assert_eq!(after.updated_at, before.updated_at, "edited");
        assert_eq!(after.body, before.body);
    });
}

/// The crew #127/#128 case: a pull request a submit opened is queued, and a
/// commit no submit pushed moves its head. Its submission is withdrawn,
/// sluice marks it a draft, and no round submits it in its agent's name,
/// whatever its conditions and whatever its description says
/// (`sluice-submits-in-a-submitters-name-only-on-that-submitters-act`).
#[test]
fn a_new_head_no_submit_pushed() {
    support::in_kit(|kit| {
        let g = OnGitHub::new(&kit, "");
        g.f.world.hold_runs(true);
        let w = g.session("held", &[("h.txt", "x\n")]);
        g.submitted(&w, &["--no-wait"]);
        let n = g.pull_from("unit/held").number;
        assert_eq!(g.of(n).len(), 1, "queued: {:?}", g.subs());
        g.gh().describe(n, "A person's own words.").unwrap();
        let main = g.f.world.tip("main");
        let new = g.push_from(&w, &[("fix.txt", "a fix\n")]);
        let subs = g.of_after(n, 4);
        assert_eq!(subs.len(), 1, "never submitted again: {subs:?}");
        assert_eq!(subs[0]["state"], "withdrawn", "{subs:?}");
        let pull = g.pull_from("unit/held");
        assert!(pull.open && pull.draft, "{pull:?}");
        assert_eq!(pull.head, new.0);
        assert_eq!(g.f.world.tip("main"), main, "nothing landed");
        assert_eq!(
            g.posted(&new).map(|p| (p.0, p.1)),
            Some((Status::Queued, "waiting: the next submit".into()))
        );
    });
}

/// Withdrawn by the operator: a pull request a submit opened, its
/// submission withdrawn with `sluice withdraw`, is marked a draft, and no
/// later round submits it, a person's ready mark alone neither, which
/// sluice takes back; approved since and marked ready, it is submitted
/// again.
#[test]
fn withdrawn_by_the_operator() {
    support::in_kit(|kit| {
        let g = OnGitHub::new(&kit, "");
        g.f.world.hold_runs(true);
        let w = g.session("pulled", &[("p.txt", "x\n")]);
        g.submitted(&w, &["--no-wait"]);
        let pull = g.pull_from("unit/pulled");
        let id = g.of(pull.number)[0]["id"].as_u64().unwrap().to_string();
        let (code, said) = g.sluice(&["withdraw", &id, "--as", "operator"]);
        assert_eq!(code, 0, "{said}");
        let subs = g.of_after(pull.number, 3);
        assert_eq!(subs.len(), 1, "never submitted again: {subs:?}");
        assert_eq!(subs[0]["state"], "withdrawn");
        assert!(g.pull_from("unit/pulled").draft);
        let (_, title, summary) = g.posted(&Rev::new(pull.head.clone())).unwrap();
        assert_eq!(title, "waiting: the next submit");
        assert!(
            summary.contains("A ready mark alone does not."),
            "{summary}"
        );
        let n = pull.number;
        g.a_second_passes();
        g.gh().set_draft(n, false).unwrap();
        assert_eq!(g.of_after(n, 2).len(), 1, "{:?}", g.subs());
        assert!(g.is_draft(n));
        g.a_second_passes();
        g.approve(n);
        g.gh().set_draft(n, false).unwrap();
        let subs = g.of_after(n, 1);
        assert_eq!(subs.len(), 2, "{subs:?}");
        assert_eq!(subs[1]["from"]["agent"], "reviewer");
    });
}

/// Marked ready by a person: a pull request a submit opened, held and
/// marked a draft after its head moved, is not submitted at its new head,
/// which nobody offered, for a person's ready mark; it stays ready, and is
/// submitted once somebody who may push approves that head.
#[test]
fn held_then_marked_ready_by_a_person() {
    support::in_kit(|kit| {
        let g = OnGitHub::new(&kit, "");
        g.f.world.hold_runs(true);
        let w = g.session("readied", &[("r.txt", "x\n")]);
        g.submitted(&w, &["--no-wait"]);
        let n = g.pull_from("unit/readied").number;
        let new = g.push_from(&w, &[("fix.txt", "a fix\n")]);
        assert_eq!(g.of_after(n, 2).len(), 1);
        assert!(g.pull_from("unit/readied").draft);
        g.a_second_passes();
        g.gh().set_draft(n, false).unwrap();
        assert_eq!(g.of_after(n, 2).len(), 1, "{:?}", g.subs());
        assert!(!g.is_draft(n));
        assert_eq!(g.shows(n), NEEDS_A_WORD);
        g.approve(n);
        let subs = g.of_after(n, 1);
        assert_eq!(subs.len(), 2, "{subs:?}");
        assert_eq!(subs[1]["head"], new.0.as_str());
        assert_ne!(subs[1]["state"], "withdrawn", "{subs:?}");
    });
}

/// Held when it cannot be marked a draft: GitHub refuses the draft, and no
/// round submits the pull request; each round says it waits for the next
/// submit and that GitHub would not mark it a draft, in GitHub's words, its
/// check says it waits for the next submit, and each asking tries the draft
/// again, until one is taken.
#[test]
fn held_when_github_refuses_the_draft() {
    support::in_kit(|kit| {
        let g = OnGitHub::new(&kit, "");
        g.f.world.hold_runs(true);
        let w = g.session("refused", &[("r.txt", "x\n")]);
        g.submitted(&w, &["--no-wait"]);
        let n = g.pull_from("unit/refused").number;
        g.forge.refuse_drafts(true);
        let new = g.push_from(&w, &[("fix.txt", "a fix\n")]);
        for _ in 0..3 {
            let warned = g.round();
            assert!(
                warned.iter().any(|w| w.contains(&format!(
                    "taking in main's pull requests: pull/{n}: it waits for the next submit, and \
                     GitHub would not mark it a draft"
                )) && w.contains(sluice_forge_fake::NOT_ACCESSIBLE)),
                "{warned:?}"
            );
        }
        let subs = g.of(n);
        assert_eq!(subs.len(), 1, "never submitted again: {subs:?}");
        assert_eq!(subs[0]["state"], "withdrawn");
        assert!(!g.pull_from("unit/refused").draft);
        assert_eq!(g.posted(&new).unwrap().1, "waiting: the next submit");
        g.forge.refuse_drafts(false);
        g.step();
        assert!(g.pull_from("unit/refused").draft);
        assert_eq!(g.of(n).len(), 1, "{:?}", g.subs());
    });
}

/// A worktree holding more than its commits is refused, naming what it
/// holds, and nothing is pushed or opened.
#[test]
fn submit_refuses_a_dirty_worktree() {
    support::in_kit(|kit| {
        let g = OnGitHub::new(&kit, "");
        let w = g.session("dirty", &[("d.txt", "d\n")]);
        g.f.world.dirty(&w, &["d.txt"]);
        let (code, said) = g.submit(&w, &[]);
        assert_eq!(code, 2, "{said}");
        assert!(said.contains("d.txt"), "{said}");
        assert_eq!(g.pushed("unit/dirty"), None);
        assert!(g.forge.held().unwrap().pulls.is_empty());
    });
}

/// satisfies: settings-check, "A branch that takes pull requests": a
/// worktree whose tree requires a check no task gives is refused, its branch
/// not pushed and no request opened, alone and in a group, whose other
/// worktree is not pushed either.
#[test]
fn a_tree_that_fails_the_settings_check_opens_no_request() {
    support::in_kit(|kit| {
        let g = OnGitHub::new(&kit, "");
        let main = g.f.world.tip("main");
        let policy = g.f.seams().branch.read_file(&main, POLICY_PATH).unwrap();
        let policy = String::from_utf8(policy.unwrap()).unwrap();
        let wants = policy.replace("[\"#gate\"]", "[\"#gate\", \"#nope\"]");
        assert_ne!(wants, policy);
        let bad = g.session("bad", &[(POLICY_PATH, &wants)]);
        let good = g.session("good", &[("good.txt", "x\n")]);
        for (w, at) in [(&bad, "/work/bad"), (&good, "/work/good")] {
            let head = g.f.seams().driver.session(w).unwrap().head;
            g.f.world.at_path(w, at);
            g.f.world.worktree_at(at, &head);
        }
        for (code, said) in [
            g.submit(&bad, &[]),
            g.submit_group(&[good.clone(), bad.clone()], &[]),
        ] {
            assert_eq!(code, 2, "{said}");
            assert!(
                said.starts_with(
                    "refused: unit/bad fails the settings check:\n  .config/sluice.toml line "
                ),
                "{said}"
            );
            assert!(
                said.contains("the gate of main, #nope: no task of the tree has the tag nope"),
                "{said}"
            );
            assert_eq!(g.pushed("unit/bad"), None);
            assert_eq!(g.pushed("unit/good"), None);
            assert!(g.forge.held().unwrap().pulls.is_empty());
        }
        let (code, said) = g.submit(&good, &["--no-wait"]);
        assert_eq!(code, 0, "{said}");
    });
}

/// satisfies: settings-check, "A pull request's submit": work cut while
/// `main` held a workflow this sluice refuses, which `main` has written
/// again since, opens its pull request; and work so cut that changes a line
/// of the old file is refused, with nothing pushed or opened.
#[test]
fn work_cut_before_a_landing_opens_its_request() {
    support::in_kit(|kit| {
        const WORKFLOW: &str = ".github/workflows/sluice.yml";
        let g = OnGitHub::new(&kit, "");
        let refusal = sluice_seams::SettingsRefusal {
            file: WORKFLOW.into(),
            why: "it is not what sluice writes".into(),
            ..Default::default()
        };
        for content in ["an older form", "an older form, edited"] {
            g.f.world.refuses_workflow(refusal.clone(), content);
        }
        g.f.world
            .hand_commit("main", &[(WORKFLOW, Some("an older form"))]);
        let good = g.session("good", &[("good.txt", "x\n")]);
        let bad = g.session("bad", &[(WORKFLOW, "an older form, edited")]);
        g.f.world
            .hand_commit("main", &[(WORKFLOW, Some("this sluice's form"))]);

        let (code, said) = g.submit(&bad, &[]);
        assert_eq!(code, 2, "{said}");
        assert!(
            said.starts_with("refused: unit/bad fails the settings check:"),
            "{said}"
        );
        assert!(said.contains("it is not what sluice writes"), "{said}");
        assert_eq!(g.pushed("unit/bad"), None);
        assert!(g.forge.held().unwrap().pulls.is_empty());

        let said = g.submitted(&good, &["--no-wait"]);
        assert!(!said.contains("not what sluice writes"), "{said}");
        let head = g.f.seams().driver.session(&good).unwrap().head;
        assert_eq!(g.pushed("unit/good"), Some(head.clone()));
        assert_eq!(g.pull_from("unit/good").head, head.0);
    });
}

/// `--no-wait` returns once the pull request is open; `--status` later
/// reports its state.
#[test]
fn no_wait_then_status() {
    support::in_kit(|kit| {
        let g = OnGitHub::new(&kit, "reviews = 1");
        let w = g.session("later", &[("l.txt", "l\n")]);
        g.submitted(&w, &["--no-wait"]);
        let said = g.submitted(&w, &["--status"]);
        assert!(said.contains("waiting: needs 1 review"), "{said}");
    });
}

/// Waiting for a review: `--status --json` names the pull request's head,
/// that it is no draft, what a submit from the worktree would send and the
/// wait that follows it (`a-pull-requests-wait-is-named-by-its-number`),
/// beside its number, branch and state.
#[test]
fn status_names_the_head_waiting_for_a_review() {
    support::in_kit(|kit| {
        let g = OnGitHub::new(&kit, "reviews = 1");
        let w = g.session("headed", &[("h.txt", "h\n")]);
        g.submitted(&w, &["--no-wait"]);
        let pull = g.pull_from("unit/headed");
        let doc: Value = serde_json::from_str(&g.submitted(&w, &["--status", "--json"])).unwrap();
        assert_eq!(
            doc,
            serde_json::json!({
                "pull_request": pull.number, "branch": "main",
                "state": "waiting: needs 1 review", "head": pull.head, "draft": false,
                "sends": pull.head,
                "wait": format!("sluice wait main --pull-request {}", pull.number),
            })
        );
    });
}

/// A draft: `--status --json` names its head and that it is a draft.
#[test]
fn status_names_a_draft() {
    support::in_kit(|kit| {
        let g = OnGitHub::new(&kit, "reviews = 1");
        let w = g.session("drafted", &[("d.txt", "d\n")]);
        g.submitted(&w, &["--no-wait"]);
        let pull = g.pull_from("unit/drafted");
        g.gh().set_draft(pull.number, true).unwrap();
        g.interval_passes();
        let doc: Value = serde_json::from_str(&g.submitted(&w, &["--status", "--json"])).unwrap();
        assert_eq!(doc["pull_request"], pull.number, "{doc}");
        assert_eq!(doc["head"], pull.head.as_str(), "{doc}");
        assert_eq!(doc["draft"], true, "{doc}");
    });
}

/// A pull request sent back as a draft stands no more, so a submit again
/// with nothing committed marks the request ready for review at that head,
/// and intake takes that head again.
#[test]
fn run_again_marks_a_draft_ready() {
    support::in_kit(|kit| {
        let g = OnGitHub::new(&kit, "");
        let w = g.session("drafted", &[("broken", "x\n")]);
        g.submitted(&w, &["--no-wait"]);
        let pull = g.pull_from("unit/drafted");
        g.step_until("sent back", |g| g.pull_from("unit/drafted").draft);
        let said = g.submitted(&w, &["--no-wait"]);
        assert!(
            said.contains(&format!("updated #{}", pull.number))
                && said.contains("marked ready for review"),
            "{said}"
        );
        let subs = g.of(pull.number);
        assert_eq!(subs.len(), 2, "{subs:?}");
        assert_eq!(subs[1]["head"], pull.head.as_str());
    });
}

/// No wait, its conditions hold: the submit answers with the submission
/// sluice took the pull request in as, from its checkout `pull/<n>` at the
/// head pushed, with the pull request and the wait that follows it beside
/// it (`a-pull-requests-wait-is-named-by-its-number`); `sluice wait <id>`
/// follows that submission to its landing.
#[test]
fn no_wait_answers_with_its_submission() {
    support::in_kit(|kit| {
        let g = OnGitHub::new(&kit, "");
        let w = g.session("ready", &[("ready.txt", "ready\n")]);
        let doc: Value = serde_json::from_str(&g.submitted(&w, &["--no-wait", "--json"])).unwrap();
        let n = g.pull_from("unit/ready").number;
        assert_eq!(doc["pull_request"], n, "{doc}");
        assert_eq!(doc["branch"], "main", "{doc}");
        assert_eq!(doc["ahead"], serde_json::json!([]), "{doc}");
        assert_eq!(
            doc["wait"],
            format!("sluice wait main --pull-request {n}").as_str(),
            "{doc}"
        );
        let id = doc["id"]
            .as_u64()
            .unwrap_or_else(|| panic!("{doc}"))
            .to_string();
        let (code, out) = g.sluice(&["status", &id, "--json"]);
        assert_eq!(code, 0, "{out}");
        let record: Value = serde_json::from_str(&out).unwrap();
        assert_eq!(record["from"]["worktree"], format!("pull/{n}").as_str());
        assert_eq!(
            Some(Rev::new(record["head"].as_str().unwrap())),
            g.pushed("unit/ready")
        );
        let (code, out) = g.sluice(&["wait", &id, "--json"]);
        assert_eq!(code, sluice::LANDED, "{out}");
        let doc: Value = serde_json::from_str(&out).unwrap();
        assert_eq!(doc["state"], "landed");
    });
}

/// No wait, waiting for a review: the submit answers with the pull
/// request, what it waits for and the wait that follows it
/// (`a-pull-requests-wait-is-named-by-its-number`), and nothing of
/// it is queued.
#[test]
fn no_wait_waiting_for_a_review_answers_with_the_pull_request() {
    support::in_kit(|kit| {
        let g = OnGitHub::new(&kit, "reviews = 1");
        let w = g.session("unreviewed", &[("u.txt", "u\n")]);
        let doc: Value = serde_json::from_str(&g.submitted(&w, &["--no-wait", "--json"])).unwrap();
        let pull = g.pull_from("unit/unreviewed");
        let n = pull.number;
        assert_eq!(
            doc,
            serde_json::json!({
                "pull_request": n, "branch": "main", "state": "waiting: needs 1 review",
                "head_revision": pull.head,
                "wait": format!("sluice wait main --pull-request {n}"),
            })
        );
        assert!(g.of(n).is_empty(), "{:?}", g.subs());
    });
}

/// No wait, in words, waiting for a review: after the pull request's
/// state, the submit says the wait that follows it, on the last line, and
/// exits 0 (`a-pull-requests-wait-is-named-by-its-number`).
#[test]
fn no_wait_waiting_for_a_review_names_its_wait_in_words() {
    support::in_kit(|kit| {
        let g = OnGitHub::new(&kit, "reviews = 1");
        let w = g.session("review", &[("r.txt", "r\n")]);
        let said = g.submitted(&w, &["--no-wait"]);
        let n = g.pull_from("unit/review").number;
        let lines: Vec<&str> = said.lines().filter(|l| !l.trim().is_empty()).collect();
        let state = lines
            .iter()
            .position(|l| *l == "waiting: needs 1 review")
            .expect(&said);
        let wait = format!("wait: sluice wait main --pull-request {n}");
        assert_eq!(lines.last().copied(), Some(wait.as_str()), "{said}");
        assert!(state < lines.len() - 1, "{said}");
    });
}

/// No wait, in words: after the line naming the pull request opened, the
/// submission it was taken in as and what is queued ahead of it, then the
/// wait that follows the pull request
/// (`a-pull-requests-wait-is-named-by-its-number`).
#[test]
fn no_wait_says_its_submission() {
    support::in_kit(|kit| {
        let g = OnGitHub::new(&kit, "");
        g.f.world.hold_runs(true);
        let w = g.session("worded", &[("worded.txt", "w\n")]);
        let said = g.submitted(&w, &["--no-wait"]);
        let pull = g.pull_from("unit/worded");
        let (n, at) = (pull.number, Rev::new(pull.head));
        let at = at.short();
        let id = g.of(n)[0]["id"].as_u64().unwrap();
        let lines: Vec<&str> = said.lines().collect();
        let opened = format!("pushed unit/worded · opened #{n}: unit/worded · commit {at}");
        let at = lines.iter().position(|l| *l == opened).expect(&said);
        assert_eq!(
            lines.get(at + 1).copied(),
            Some(format!("submission {id} to main from #{n} · nothing queued ahead").as_str()),
            "{said}"
        );
        assert_eq!(
            lines.get(at + 2).copied(),
            Some(format!("wait: sluice wait main --pull-request {n}").as_str()),
            "{said}"
        );
    });
}

/// `sluice wait <branch>` follows this worktree's pull request, out of time
/// with the document `--status` prints; `sluice wait <n>` takes the pull
/// requests in before each round, and lands it.
#[test]
fn wait_follows_a_pull_request() {
    support::in_kit(|kit| {
        let g = OnGitHub::new(&kit, "reviews = 1");
        let w = g.session("waits", &[("v.txt", "v\n")]);
        g.submitted(&w, &["--no-wait"]);
        let (code, out) = g.sluice(&[
            "wait",
            "main",
            "--worktree",
            &w,
            "--timeout",
            "2s",
            "--json",
        ]);
        assert_eq!(code, sluice::WAITING, "{out}");
        let pull = g.pull_from("unit/waits");
        let doc: Value = serde_json::from_str(&out).unwrap();
        assert_eq!(doc["pull_request"], pull.number);
        assert_eq!(doc["state"], "waiting: needs 1 review");
        g.gh()
            .review(pull.number, "reviewer", "APPROVED", &pull.head)
            .unwrap();
        g.step();
        let id = g.of(pull.number)[0]["id"].as_u64().unwrap();
        let (code, out) = g.sluice(&["wait", &id.to_string(), "--json"]);
        assert_eq!(code, sluice::LANDED, "{out}");
        let doc: Value = serde_json::from_str(&out).unwrap();
        assert_eq!(doc["state"], "landed");
    });
}

/// Out of time, waiting for a review, in words: the agent's pull
/// request waits for a review, and `sluice wait main --timeout 2s`
/// for its worktree exits 5, its last line naming the wait that
/// follows the request by its number, never one that reads the folder
/// it runs in (`a-pull-requests-wait-is-named-by-its-number`).
#[test]
fn out_of_time_waiting_for_a_review_names_its_wait() {
    support::in_kit(|kit| {
        let g = OnGitHub::new(&kit, "reviews = 1");
        let w = g.session("reviewed", &[("r.txt", "r\n")]);
        g.submitted(&w, &["--no-wait"]);
        let n = g.pull_from("unit/reviewed").number;
        let (code, out) = g.sluice(&["wait", "main", "--worktree", &w, "--timeout", "2s"]);
        assert_eq!(code, sluice::WAITING, "{out}");
        let last = out.lines().rfind(|l| !l.trim().is_empty());
        assert_eq!(
            last,
            Some(format!("still open: #{n}; sluice wait main --pull-request {n}").as_str()),
            "{out}"
        );
    });
}

// ---------------------------------------------------------------------------
// several heads submitted as one act
// ---------------------------------------------------------------------------

impl OnGitHub {
    /// A session's worktree for each of `names`, each with one commit.
    fn sessions(&self, names: &[&str]) -> Vec<String> {
        names
            .iter()
            .map(|n| self.session(n, &[(&format!("{n}.txt"), "x\n")]))
            .collect()
    }

    /// `sluice submit main` naming each of `ws`, then `rest`.
    fn submit_group(&self, ws: &[String], rest: &[&str]) -> (i32, String) {
        let mut args = vec!["submit", "main"];
        for w in ws {
            args.extend(["--worktree", w.as_str()]);
        }
        args.extend(rest);
        self.sluice(&args)
    }

    /// The open pull request from `unit/<name>`.
    fn pull_of(&self, name: &str) -> Pull {
        self.pull_from(&format!("unit/{name}"))
    }

    /// Whether pull request `n` is a draft, as GitHub holds it now.
    fn is_draft(&self, n: u64) -> bool {
        self.forge.pull(&repo(), n).unwrap().unwrap().draft
    }

    /// A person approves pull request `n` at its head.
    fn approve(&self, n: u64) {
        let head = self.forge.pull(&repo(), n).unwrap().unwrap().head;
        self.gh().review(n, "reviewer", "APPROVED", &head).unwrap();
    }

    /// What sluice's check on pull request `n`'s head reads, its title.
    fn shows(&self, n: u64) -> String {
        let head = self.forge.pull(&repo(), n).unwrap().unwrap().head;
        self.posted(&Rev::new(head))
            .map(|p| p.1)
            .unwrap_or_default()
    }
}

/// The group mark of a pull request's body: its token and the rest.
fn group_mark(body: &str) -> Option<(String, String)> {
    body.lines().find_map(|l| {
        let (token, rest) = l.strip_prefix("<!-- sluice: group=")?.split_once(' ')?;
        Some((token.to_string(), rest.to_string()))
    })
}

/// Three worktrees submitted as one act, none of their pull requests
/// reviewed: each branch is on GitHub, each has an open pull request into
/// `main`, a draft marked 1, 2 and 3 of 3 of one group at its head, and
/// the refusal names each with the review it needs; nothing is queued.
/// One of them submitted alone afterwards is marked one of no group.
#[test]
fn a_group_submit_opens_every_pull_request_marked() {
    support::in_kit(|kit| {
        let g = OnGitHub::new(&kit, "reviews = 1");
        let names = ["g1", "g2", "g3"];
        let ws = g.sessions(&names);
        let (code, said) = g.submit_group(&ws, &["--no-wait"]);
        assert_eq!(code, 2, "{said}");
        let mut token = None;
        for (k, (name, w)) in names.iter().zip(&ws).enumerate() {
            let pull = g.pull_of(name);
            assert!(pull.open && pull.draft && pull.base == "main", "{pull:?}");
            let head = g.pushed(&format!("unit/{name}")).unwrap();
            assert_eq!(pull.head, head.0);
            assert!(pull
                .body
                .contains(&format!("<!-- sluice: agent=unit/{name} -->")));
            let (t, rest) = group_mark(&pull.body).unwrap_or_else(|| panic!("{}", pull.body));
            assert_eq!(rest, format!("{}/3 head={head} -->", k + 1));
            assert_eq!(*token.get_or_insert(t.clone()), t, "one group");
            let n = pull.number;
            assert!(
                said.contains(&format!("pushed unit/{name} · opened #{n}: unit/{name}")),
                "{said}"
            );
            assert!(
                said.contains(&format!("refused: #{n} from {w} needs 1 review")),
                "{said}"
            );
            assert!(g.of(n).is_empty());
        }
        g.submitted(&ws[0], &["--no-wait"]);
        let pull = g.pull_of("g1");
        assert_eq!(group_mark(&pull.body), None, "{}", pull.body);
        assert!(pull.body.contains("<!-- sluice: agent=unit/g1 -->"));
    });
}

/// signer-trust's "A computer that nobody trusts says so": two worktrees
/// submitted as one act by a host whose signer `main` does not trust, while
/// nobody leads `main`, open their pull requests, and the submit names the
/// signer once, whether it queues them or each still needs a review.
#[test]
fn a_group_submit_of_pull_requests_names_a_signer_that_nobody_trusts() {
    for (conditions, exit) in [("", 0), ("reviews = 1", 2)] {
        support::in_kit(move |kit| {
            let g = OnGitHub::unled(&kit, conditions, "");
            g.signs("a", "new");
            g.be("a");
            let ws = g.sessions(&["g1", "g2"]);
            let (code, said) = g.submit_group(&ws, &["--no-wait"]);
            assert_eq!(code, exit, "{said}");
            assert!(g.pull_of("g1").open && g.pull_of("g2").open);
            assert_eq!(said.matches("signs as new").count(), 1, "{said}");
            assert!(said.contains("[signers.new]"), "{said}");
            let trust = r#"trust = ["a", "b", "new"]"#;
            assert!(said.contains(trust), "{said}");
        });
    }
}

/// Two worktrees submitted with a subject each: each pull request is opened
/// titled by its own, in the worktrees' order; submitted again with the
/// subjects the other way round, each sluice opened takes its new one.
#[test]
fn two_requests_two_subjects() {
    support::in_kit(|kit| {
        let g = OnGitHub::new(&kit, "");
        g.f.world.hold_runs(true);
        let ws = g.sessions(&["a", "b"]);
        let subjects = [
            "--subject",
            "Batch review cards",
            "--subject",
            "Card filters",
        ];
        let (code, said) = g.submit_group(&ws, &[&["--no-wait"][..], &subjects].concat());
        assert_eq!(code, 0, "{said}");
        for (name, title) in [("a", "Batch review cards"), ("b", "Card filters")] {
            let pull = g.pull_of(name);
            assert_eq!(pull.title, title);
            assert!(
                said.contains(&format!(
                    "pushed unit/{name} · opened #{}: {title}",
                    pull.number
                )),
                "{said}"
            );
        }
        let swapped = [
            "--subject",
            "Card filters",
            "--subject",
            "Batch review cards",
        ];
        let (code, said) = g.submit_group(&ws, &[&["--no-wait"][..], &swapped].concat());
        assert_eq!(code, 0, "{said}");
        assert_eq!(g.pull_of("a").title, "Card filters");
        assert_eq!(g.pull_of("b").title, "Batch review cards");
    });
}

/// Two worktrees submitted with no subject: each pull request is titled by
/// its own branch.
#[test]
fn two_requests_no_subjects() {
    support::in_kit(|kit| {
        let g = OnGitHub::new(&kit, "");
        let ws = g.sessions(&["a", "b"]);
        let (code, said) = g.submit_group(&ws, &["--no-wait"]);
        assert_eq!(code, 0, "{said}");
        assert_eq!(g.pull_of("a").title, "unit/a");
        assert_eq!(g.pull_of("b").title, "unit/b");
    });
}

/// Three pull requests, every condition holding: the act leaves each ready
/// for review at its head, marked 1, 2 and 3 of 3 of one group, and queues
/// a submission from each, from its checkout `pull/<n>` at that head, in
/// the order given and in one write, each said after its pull request;
/// they are tested as one combination and land.
#[test]
fn a_group_submit_queues_three_pull_requests_in_order() {
    support::in_kit(|kit| {
        let g = OnGitHub::batched(&kit, "");
        g.f.world.hold_runs(true);
        let names = ["q1", "q2", "q3"];
        let ws = g.sessions(&names);
        let (code, said) = g.submit_group(&ws, &["--no-wait"]);
        assert_eq!(code, 0, "{said}");
        let mut token = None;
        let mut ns = Vec::new();
        let mut ids = Vec::new();
        for (k, name) in names.iter().enumerate() {
            let pull = g.pull_of(name);
            assert!(pull.open && !pull.draft && pull.base == "main", "{pull:?}");
            let head = g.pushed(&format!("unit/{name}")).unwrap();
            assert_eq!(pull.head, head.0);
            let (t, rest) = group_mark(&pull.body).unwrap_or_else(|| panic!("{}", pull.body));
            assert_eq!(rest, format!("{}/3 head={head} -->", k + 1));
            assert_eq!(*token.get_or_insert(t.clone()), t, "one group");
            let subs = g.of(pull.number);
            assert_eq!(subs.len(), 1, "{:?}", g.subs());
            assert_eq!(subs[0]["head"], head.0.as_str());
            assert_eq!(
                subs[0]["submitted"],
                g.of(g.pull_of(names[0]).number)[0]["submitted"]
            );
            ns.push(pull.number);
            ids.push(subs[0]["id"].as_u64().unwrap());
        }
        assert!(
            ids.windows(2).all(|w| w[0] < w[1]),
            "in the order given: {ids:?}"
        );
        let lines: Vec<&str> = said.lines().collect();
        for (k, name) in names.iter().enumerate() {
            let opened = format!(
                "pushed unit/{name} · opened #{}: unit/{name} · commit {} · marked ready for review",
                ns[k],
                g.pushed(&format!("unit/{name}")).unwrap().short()
            );
            let at = lines
                .iter()
                .position(|l| *l == opened)
                .unwrap_or_else(|| panic!("{opened:?} in {said}"));
            let ahead = match k {
                0 => "nothing queued ahead".to_string(),
                _ => format!(
                    "{k} queued ahead ({})",
                    ns[..k]
                        .iter()
                        .map(|n| format!("#{n}"))
                        .collect::<Vec<_>>()
                        .join(", ")
                ),
            };
            assert_eq!(
                lines.get(at + 1).copied(),
                Some(format!("submission {} to main from #{} · {ahead}", ids[k], ns[k]).as_str()),
                "{said}"
            );
        }
        g.f.world.hold_runs(false);
        g.f.world.complete_all();
        g.step_until("landed", |g| {
            ns.iter()
                .all(|n| g.of(*n).first().is_some_and(|s| s["state"] == "landed"))
        });
        for n in &ns {
            assert_eq!(
                g.of(*n)[0]["tested"]["submissions"],
                serde_json::json!(ids),
                "one combination of all three"
            );
        }
    });
}

/// A submit for a commit that is not the head pushes nothing, opens nothing
/// and leaves the pull request's live submission queued. A commit made while
/// the submit is taken is not pushed: the one named is, and the answer names
/// it.
#[test]
fn a_pull_request_offers_the_commit_named_or_nothing() {
    support::in_kit(|kit| {
        let g = OnGitHub::new(&kit, "");
        g.f.world.hold_runs(true);
        let w = g.session("cards", &[("a.txt", "a\n")]);
        let seen = g.f.seams().driver.session(&w).unwrap().head;
        let none = g.f.world.tip("main");
        let (code, said) = g.submit(&w, &["--no-wait", "--match-head-commit", none.as_str()]);
        assert_eq!(code, 2, "{said}");
        assert!(
            said.contains(none.as_str()) && said.contains(seen.as_str()),
            "{said}"
        );
        assert_eq!(g.pushed("unit/cards"), None);
        assert!(g.forge.held().unwrap().pulls.is_empty());

        let (moved, name) = (g.f.world.work(&seen, &[("a.txt", Some("b\n"))]), w.clone());
        let later = moved.clone();
        g.f.world
            .before_read(move |world| world.session(&name, &name, &later));
        let out = g.submitted(
            &w,
            &[
                "--no-wait",
                "--json",
                "--match-head-commit",
                &seen.as_str()[..12],
            ],
        );
        let doc: Value = serde_json::from_str(&out).unwrap_or_else(|_| panic!("{out}"));
        assert_eq!(doc["head_revision"], seen.as_str(), "{doc}");
        assert_eq!(g.pushed("unit/cards"), Some(seen.clone()));
        let n = g.pull_from("unit/cards").number;
        assert_eq!(g.of(n)[0]["head"], seen.as_str());

        assert_eq!(g.f.seams().driver.session(&w).unwrap().head, moved);
        let (code, said) = g.submit(&w, &["--no-wait", "--match-head-commit", seen.as_str()]);
        assert_eq!(code, 2, "{said}");
        assert_eq!(g.pushed("unit/cards"), Some(seen.clone()));
        let subs = g.of(n);
        assert_eq!(subs.len(), 1, "{subs:?}");
        assert_ne!(subs[0]["state"], "withdrawn", "{subs:?}");
    });
}

/// Two worktrees of pull requests have a commit each: where one is at
/// another, no branch is pushed and no pull request opened; else each item
/// names its own.
#[test]
fn a_group_of_pull_requests_offers_the_commits_named_or_nothing() {
    support::in_kit(|kit| {
        let g = OnGitHub::new(&kit, "");
        g.f.world.hold_runs(true);
        let ws = g.sessions(&["c1", "c2"]);
        let at = |w: &str| g.f.seams().driver.session(w).unwrap().head;
        let (one, two) = (at(&ws[0]), at(&ws[1]));
        let submit = |first: &Rev, second: &Rev| {
            let (first, second) = (first.as_str(), second.as_str());
            let commits = ["--match-head-commit", first, "--match-head-commit", second];
            g.submit_group(&ws, &[&["--no-wait", "--json"][..], &commits].concat())
        };
        let (code, out) = submit(&one, &one);
        assert_eq!(code, 2, "{out}");
        let doc: Value = serde_json::from_str(&out).unwrap_or_else(|_| panic!("{out}"));
        assert_eq!(doc["error"]["heads"][0]["head_revision"], two.as_str());
        assert!(g.pushed("unit/c1").is_none() && g.pushed("unit/c2").is_none());
        assert!(g.forge.held().unwrap().pulls.is_empty());
        let (code, out) = submit(&one, &two);
        assert_eq!(code, 0, "{out}");
        let doc: Value = serde_json::from_str(&out).unwrap_or_else(|_| panic!("{out}"));
        for (k, head) in [&one, &two].into_iter().enumerate() {
            assert_eq!(
                doc["submissions"][k]["head_revision"],
                head.as_str(),
                "{doc}"
            );
        }
    });
}

/// Under `--json` with `--no-wait`, the act answers with each submission
/// beside its worktree and pull request, and what is queued ahead of it.
#[test]
fn a_group_submit_answers_with_each_submission_in_json() {
    support::in_kit(|kit| {
        let g = OnGitHub::new(&kit, "");
        g.f.world.hold_runs(true);
        let names = ["j1", "j2"];
        let ws = g.sessions(&names);
        let (code, out) = g.submit_group(&ws, &["--no-wait", "--json"]);
        assert_eq!(code, 0, "{out}");
        let doc: Value = serde_json::from_str(&out).unwrap_or_else(|_| panic!("{out}"));
        assert_eq!(doc["branch"], "main", "{doc}");
        let items = doc["submissions"].as_array().expect("submissions");
        assert_eq!(items.len(), 2, "{doc}");
        let mut ahead = Vec::new();
        for ((item, w), name) in items.iter().zip(&ws).zip(names) {
            let n = g.pull_of(name).number;
            let id = g.of(n)[0]["id"].as_u64().unwrap();
            assert_eq!(item["id"], id, "{doc}");
            assert_eq!(item["worktree"], w.as_str(), "{doc}");
            assert_eq!(item["pull_request"], n, "{doc}");
            assert_eq!(item["ahead"], serde_json::json!(ahead), "{doc}");
            ahead.push(id);
        }
    });
}

/// No wait, every condition holding, as JSON and in words: under `--json`,
/// each item of `submissions` holds its `id`, its pull request and the wait
/// that follows that pull request; in words, the act says each wait on a
/// line of its own (`a-pull-requests-wait-is-named-by-its-number`).
#[test]
fn a_group_act_names_each_pull_requests_wait() {
    support::in_kit(|kit| {
        let g = OnGitHub::new(&kit, "");
        g.f.world.hold_runs(true);
        let ws = g.sessions(&["n1", "n2"]);
        let (code, out) = g.submit_group(&ws, &["--no-wait", "--json"]);
        assert_eq!(code, 0, "{out}");
        let doc: Value = serde_json::from_str(&out).unwrap_or_else(|_| panic!("{out}"));
        let items = doc["submissions"].as_array().expect("submissions");
        assert_eq!(items.len(), 2, "{doc}");
        for (item, name) in items.iter().zip(["n1", "n2"]) {
            let n = g.pull_of(name).number;
            assert!(item["id"].is_u64(), "{doc}");
            assert_eq!(item["pull_request"], n, "{doc}");
            assert_eq!(
                item["wait"],
                format!("sluice wait main --pull-request {n}").as_str(),
                "{doc}"
            );
        }
        let ws = g.sessions(&["w1", "w2"]);
        let (code, said) = g.submit_group(&ws, &["--no-wait"]);
        assert_eq!(code, 0, "{said}");
        let lines: Vec<&str> = said.lines().collect();
        for name in ["w1", "w2"] {
            let n = g.pull_of(name).number;
            let wait = format!("wait: sluice wait main --pull-request {n}");
            assert!(lines.contains(&wait.as_str()), "{wait:?} in {said}");
        }
    });
}

/// One short of a review: the pull requests of `s1` and `s3` are open at
/// the heads their worktrees hold, ready and approved there, and `s2`'s is
/// not open. The act queues nothing and exits 2, naming `s2`'s pull
/// request and that it needs 1 review, and saying all three are drafts;
/// each is a draft at its head, marked one of the group, and no round
/// takes any of them. Under `--json` the refusal is the error's document.
#[test]
fn a_group_submit_one_short_of_a_review_is_refused() {
    support::in_kit(|kit| {
        let g = OnGitHub::new(&kit, "reviews = 1");
        let names = ["s1", "s2", "s3"];
        let ws = g.sessions(&names);
        let mut by_hand = Vec::new();
        for w in [&ws[0], &ws[2]] {
            let head = g.f.seams().driver.session(w).unwrap().head;
            g.gh().pushed(w, &head.0).unwrap();
            let n = g
                .gh()
                .open_by("person", "main", w, &head.0, false, None)
                .unwrap();
            g.gh().review(n, "reviewer", "APPROVED", &head.0).unwrap();
            by_hand.push(n);
        }
        let (code, said) = g.submit_group(&ws, &["--no-wait"]);
        assert_eq!(code, 2, "{said}");
        let ns: Vec<u64> = names.iter().map(|n| g.pull_of(n).number).collect();
        assert_eq!([ns[0], ns[2]], [by_hand[0], by_hand[1]]);
        assert!(
            said.contains(&format!(
                "refused: #{} from {} needs 1 review",
                ns[1], ws[1]
            )),
            "{said}"
        );
        for n in [ns[0], ns[2]] {
            assert!(!said.contains(&format!("refused: #{n}")), "{said}");
        }
        assert!(
            said.contains(&format!(
                "nothing submitted: #{}, #{}, #{} are drafts at their heads",
                ns[0], ns[1], ns[2]
            )),
            "{said}"
        );
        let again = format!(
            "sluice submit main {}",
            ws.iter()
                .map(|w| format!("--worktree {w}"))
                .collect::<Vec<_>>()
                .join(" ")
        );
        assert!(
            said.contains(&format!(
                "once each meets its conditions, the same submit takes them all: {again}"
            )),
            "{said}"
        );
        let mut token = None;
        for (k, name) in names.iter().enumerate() {
            let pull = g.pull_of(name);
            assert!(pull.open && pull.draft, "{pull:?}");
            let head = g.f.seams().driver.session(&ws[k]).unwrap().head;
            assert_eq!(pull.head, head.0);
            let (t, rest) = group_mark(&pull.body).unwrap_or_else(|| panic!("{}", pull.body));
            assert_eq!(rest, format!("{}/3 head={head} -->", k + 1));
            assert_eq!(*token.get_or_insert(t.clone()), t, "one group");
            assert!(g.of(pull.number).is_empty(), "{:?}", g.subs());
        }
        g.step();
        g.step();
        for n in &ns {
            assert!(g.of(*n).is_empty(), "{:?}", g.subs());
            assert!(g.is_draft(*n));
        }
        let (code, out) = g.submit_group(&ws, &["--no-wait", "--json"]);
        assert_eq!(code, 2, "{out}");
        let doc: Value = serde_json::from_str(&out).unwrap_or_else(|_| panic!("{out}"));
        assert_eq!(
            doc,
            serde_json::json!({ "error": {
                "kind": "refused",
                "message": format!("#{} from {} needs 1 review", ns[1], ws[1]),
                "next": [again],
                "worktrees": [ws[1]],
            } })
        );
        for n in &ns {
            assert!(g.is_draft(*n) && g.of(*n).is_empty(), "{:?}", g.subs());
        }
    });
}

/// A group act refused for want of `qa/approved` leaves on each head a word
/// that names its place in the group and offers the head to nobody, so once
/// the check passes and a person marks both ready, no round takes either.
/// The same act again offers both. One that ends on GitHub's refusal of a
/// ready mark, after it offered them, takes each offer back.
#[test]
fn a_refused_group_act_offers_nothing() {
    support::in_kit(|kit| {
        let g = OnGitHub::new(&kit, "checks = [\"qa/approved\"]");
        g.f.world.hold_runs(true);
        let names = ["o1", "o2"];
        let ws = g.sessions(&names);
        let (code, said) = g.submit_group(&ws, &["--no-wait", "--priority", "5"]);
        assert_eq!(code, 2, "{said}");
        let pulls = names.map(|n| g.pull_of(n));
        let heads = pulls.each_ref().map(|p| Rev::new(&p.head));
        let words = |offers: bool| {
            for (k, head) in heads.iter().enumerate() {
                let word = g.word(head);
                assert_eq!(word["offers"], offers, "{word}");
                assert_eq!(word["priority"], 5, "{word}");
                assert_eq!(word["group"]["place"], k + 1, "{word}");
                assert_eq!(word["group"]["of"], 2, "{word}");
                assert_eq!(word["group"]["id"], g.word(&heads[0])["group"]["id"]);
            }
        };
        words(false);
        for p in &pulls {
            g.gh()
                .check(&p.head, "qa/approved", Standing::Passed)
                .unwrap();
        }
        g.forge.refuse_drafts(true);
        let (code, said) = g.submit_group(&ws, &["--no-wait", "--priority", "5"]);
        assert_eq!(code, sluice::INTERNAL, "{said}");
        words(false);
        g.forge.refuse_drafts(false);
        for p in &pulls {
            g.gh().set_draft(p.number, false).unwrap();
        }
        for _ in 0..3 {
            g.step();
        }
        for p in &pulls {
            assert!(g.of(p.number).is_empty(), "{:?}", g.subs());
            assert_eq!(
                g.shows(p.number),
                "waiting: needs a submit or an approval",
                "#{}",
                p.number
            );
        }
        let (code, said) = g.submit_group(&ws, &["--no-wait", "--priority", "5"]);
        assert_eq!(code, 0, "{said}");
        words(true);
        for p in &pulls {
            assert_eq!(g.of(p.number).len(), 1, "{:?}", g.subs());
        }
    });
}

/// GitHub does not say whether the approver of one of three may push: the
/// act ends on that error, naming the pull request and its approver, and
/// queues none. The two that were ready are drafts again, so no round takes
/// one of them alone, and once GitHub says, the same act takes all three.
#[test]
fn a_group_submit_ends_where_one_approvers_right_cannot_be_read() {
    support::in_kit(|kit| {
        let g = OnGitHub::new(&kit, "reviews = 1");
        g.f.world.hold_runs(true);
        let names = ["p1", "p2", "p3"];
        let ws = g.sessions(&names);
        let (code, said) = g.submit_group(&ws, &["--no-wait"]);
        assert_eq!(code, 2, "{said}");
        let pulls = names.map(|n| g.pull_of(n));
        let ns = pulls.each_ref().map(|p| p.number);
        g.approve(ns[0]);
        g.gh()
            .review(ns[1], "unread", "APPROVED", &pulls[1].head)
            .unwrap();
        g.approve(ns[2]);
        for n in &ns[..2] {
            g.gh().set_draft(*n, false).unwrap();
        }
        g.forge.refuse_right("unread", true);
        let (code, said) = g.submit_group(&ws, &["--no-wait"]);
        assert_eq!(code, sluice::INTERNAL, "{said}");
        for part in [
            "nothing submitted: its pull requests are drafts at their heads",
            &format!("reading pull/{}'s reviews", ns[1]),
            "whether unread may push",
        ] {
            assert!(said.contains(part), "{part}: {said}");
        }
        g.step();
        for n in &ns {
            assert!(g.is_draft(*n), "#{n}");
            assert!(g.of(*n).is_empty(), "{:?}", g.subs());
        }

        g.forge.refuse_right("unread", false);
        let (code, said) = g.submit_group(&ws, &["--no-wait"]);
        assert_eq!(code, 0, "{said}");
        for n in &ns {
            assert_eq!(g.of(*n).len(), 1, "{:?}", g.subs());
        }
    });
}

/// Refused, reviewed, submitted again: an act over two worktrees refused
/// for want of reviews leaves two drafts; once a reviewer approves each at
/// its head, the same act leaves both ready and queues both, in the order
/// given and in one write.
#[test]
fn a_group_submit_refused_then_reviewed_is_taken() {
    support::in_kit(|kit| {
        let g = OnGitHub::new(&kit, "reviews = 1");
        g.f.world.hold_runs(true);
        let names = ["r1", "r2"];
        let ws = g.sessions(&names);
        let (code, said) = g.submit_group(&ws, &["--no-wait"]);
        assert_eq!(code, 2, "{said}");
        let ns: Vec<u64> = names.iter().map(|n| g.pull_of(n).number).collect();
        for n in &ns {
            assert!(g.is_draft(*n));
            assert!(g.of(*n).is_empty(), "{:?}", g.subs());
            g.approve(*n);
        }
        let (code, said) = g.submit_group(&ws, &["--no-wait"]);
        assert_eq!(code, 0, "{said}");
        let subs: Vec<Value> = ns
            .iter()
            .map(|n| {
                assert!(!g.is_draft(*n));
                let mut of = g.of(*n);
                assert_eq!(of.len(), 1, "{:?}", g.subs());
                of.remove(0)
            })
            .collect();
        assert!(subs[0]["id"].as_u64() < subs[1]["id"].as_u64(), "{subs:?}");
        assert_eq!(subs[0]["submitted"], subs[1]["submitted"], "one write");
    });
}

/// A pull request sluice held as a draft: one of an earlier act is blamed
/// and sluice marks it a draft. Fixed, its worktree is named again in a
/// new act whose conditions hold: it is ready for review at the head
/// pushed, and queued with the rest of the new act.
#[test]
fn a_group_submit_takes_a_pull_request_held_as_a_draft() {
    support::in_kit(|kit| {
        let g = OnGitHub::new(&kit, "");
        let w1 = g.session("k1", &[("k1.txt", "x\n"), ("broken", "x\n")]);
        let w2 = g.session("k2", &[("k2.txt", "x\n")]);
        let (code, said) = g.submit_group(&[w1.clone(), w2], &["--no-wait"]);
        assert_eq!(code, 0, "{said}");
        let n1 = g.pull_of("k1").number;
        g.step_until("blamed and held", |g| {
            g.of(n1).first().is_some_and(|s| s["state"] == "failed") && g.is_draft(n1)
        });
        g.f.world.hold_runs(true);
        let fixed = g.commit(
            &w1,
            &[("broken", None), ("k1.txt", Some("fixed\n"))],
            "Fix k1",
        );
        let w3 = g.session("k3", &[("k3.txt", "x\n")]);
        let (code, said) = g.submit_group(&[w1, w3], &["--no-wait"]);
        assert_eq!(code, 0, "{said}");
        let p1 = g.pull_of("k1");
        assert!(!p1.draft && p1.head == fixed.0, "{p1:?}");
        let again: Vec<Value> = g
            .of(n1)
            .into_iter()
            .filter(|s| s["head"] == fixed.0.as_str())
            .collect();
        assert_eq!(again.len(), 1, "{:?}", g.subs());
        assert!(!again[0]["state"].as_str().is_some_and(|s| s == "withdrawn"));
        let n3 = g.pull_of("k3").number;
        let with = g.of(n3);
        assert_eq!(with.len(), 1, "{:?}", g.subs());
        assert_eq!(with[0]["submitted"], again[0]["submitted"], "one write");
        assert!(again[0]["id"].as_u64() < with[0]["id"].as_u64());
    });
}

/// A fork's pull request on a branch of the same name: a fork has a pull
/// request into `main` from its own `unit/f1`, and the act names the
/// worktree on the repository's `unit/f1`. The fork's is not edited,
/// marked or queued; the act's pull request is the repository's own.
#[test]
fn a_group_submit_leaves_a_forks_pull_request_alone() {
    support::in_kit(|kit| {
        let g = OnGitHub::new(&kit, "");
        g.f.world.hold_runs(true);
        let ws = g.sessions(&["f1", "f2"]);
        let fork_head = g.branch(&[("fork.txt", Some("f\n"))]);
        let fork = g
            .gh()
            .open_by(
                "forker",
                "main",
                "unit/f1",
                &fork_head.0,
                false,
                Some("forker/r"),
            )
            .unwrap();
        let before = g.forge.pull(&repo(), fork).unwrap().unwrap();
        let (code, said) = g.submit_group(&ws, &["--no-wait"]);
        assert_eq!(code, 0, "{said}");
        assert_eq!(g.forge.pull(&repo(), fork).unwrap().unwrap(), before);
        assert!(g.forge.readied(&repo(), fork).unwrap().is_empty());
        assert!(g.of(fork).is_empty(), "{:?}", g.subs());
        let ours = g.pull_of("f1");
        assert_ne!(ours.number, fork);
        assert_eq!(ours.head_repo, "o/r");
        assert!(!ours.draft, "{ours:?}");
        assert_eq!(g.of(ours.number).len(), 1, "{:?}", g.subs());
    });
}

/// A group whose second worktree holds more than its commits is refused
/// whole: it names the file, exits 2, and pushes and opens nothing for
/// either.
#[test]
fn a_group_submit_with_a_dirty_worktree_pushes_nothing() {
    support::in_kit(|kit| {
        let g = OnGitHub::new(&kit, "");
        let ws = g.sessions(&["d1", "d2"]);
        g.f.world.dirty(&ws[1], &["d2.txt"]);
        let (code, said) = g.submit_group(&ws, &[]);
        assert_eq!(code, 2, "{said}");
        assert!(said.contains("d2.txt"), "{said}");
        for name in ["d1", "d2"] {
            assert_eq!(g.pushed(&format!("unit/{name}")), None);
        }
        assert!(g.forge.held().unwrap().pulls.is_empty());
    });
}

/// A waiting act follows each pull request: it says each one's state as
/// it reaches it, then each one's outcome in the order given, and exits 0
/// once all three land.
#[test]
fn a_waiting_group_submit_follows_each_pull_request() {
    support::in_kit(|kit| {
        let g = OnGitHub::new(&kit, "");
        let names = ["w1", "w2", "w3"];
        let ws = g.sessions(&names);
        let (code, said) = g.submit_group(&ws, &[]);
        assert_eq!(code, 0, "{said}");
        let lines: Vec<&str> = said.lines().collect();
        let mut at = Vec::new();
        for (name, w) in names.iter().zip(&ws) {
            let n = g.pull_of(name).number;
            assert!(
                g.of(n).iter().any(|s| s["state"] == "landed"),
                "{:?}",
                g.subs()
            );
            let header = format!("#{n} from {w}:");
            let i = lines
                .iter()
                .position(|l| *l == header)
                .unwrap_or_else(|| panic!("{header:?} in {said}"));
            assert!(
                lines[..i]
                    .iter()
                    .any(|l| l.starts_with(&format!("#{n} queued"))
                        || l.starts_with(&format!("#{n} testing"))),
                "#{n}'s states before its outcome: {said}"
            );
            at.push(i);
        }
        assert!(
            at.windows(2).all(|w| w[0] < w[1]),
            "in the order given: {said}"
        );
        for (k, i) in at.iter().enumerate() {
            let end = at.get(k + 1).copied().unwrap_or(lines.len());
            assert!(
                lines[*i..end]
                    .iter()
                    .any(|l| l.starts_with("passed · landed as ")),
                "{said}"
            );
        }
    });
}

/// Two of three are ready: a group submit of three refused for want of
/// reviews leaves three drafts marked as one group; a reviewer approves
/// the first two, and a person marks all three ready for review. None is
/// submitted, and each of the two says it waits for the third; once the
/// third is approved, one round submits all three in the group's order,
/// and the first combination formed holds all three.
#[test]
fn two_of_a_group_ready_submits_none() {
    support::in_kit(|kit| {
        let g = OnGitHub::batched(&kit, "reviews = 1");
        let names = ["t1", "t2", "t3"];
        let (code, said) = g.submit_group(&g.sessions(&names), &["--no-wait"]);
        assert_eq!(code, 2, "{said}");
        let ns: Vec<u64> = names.iter().map(|n| g.pull_of(n).number).collect();
        g.approve(ns[0]);
        g.approve(ns[1]);
        for n in &ns {
            assert!(g.is_draft(*n));
            g.gh().set_draft(*n, false).unwrap();
        }
        g.step();
        g.step();
        for n in &ns {
            assert!(g.of(*n).is_empty(), "{:?}", g.subs());
        }
        for n in &ns[..2] {
            assert_eq!(g.shows(*n), format!("waiting for its group: #{}", ns[2]));
        }
        assert_eq!(g.shows(ns[2]), "waiting: needs 1 review");
        g.approve(ns[2]);
        g.f.world.hold_runs(true);
        g.step();
        let ids: Vec<u64> = ns
            .iter()
            .map(|n| g.of(*n)[0]["id"].as_u64().unwrap())
            .collect();
        assert!(
            ids.windows(2).all(|w| w[0] < w[1]),
            "in the group's order: {ids:?}"
        );
        g.f.world.hold_runs(false);
        g.f.world.complete_all();
        g.step_until("landed", |g| {
            ns.iter()
                .all(|n| g.of(*n).first().is_some_and(|s| s["state"] == "landed"))
        });
        for n in &ns {
            assert_eq!(
                g.of(*n)[0]["tested"]["submissions"],
                serde_json::json!(ids),
                "one combination of all three"
            );
        }
    });
}

/// One of a refused group had a submission at its head before the act, as
/// one withdrawn has: it is bound to its group all the same, so its new
/// approval takes it with the others and never alone.
#[test]
fn a_group_binds_one_submitted_at_its_head_before() {
    support::in_kit(|kit| {
        let g = OnGitHub::batched(&kit, "reviews = 1");
        g.f.world.hold_runs(true);
        let names = ["b1", "b2"];
        let ws = g.sessions(&names);
        g.submitted(&ws[0], &["--no-wait"]);
        let first = g.pull_of("b1").number;
        g.approve(first);
        g.step();
        let id = g.of(first)[0]["id"].as_u64().unwrap().to_string();
        g.a_second_passes();
        let (code, said) = g.sluice(&["withdraw", &id, "--as", "operator"]);
        assert_eq!(code, 0, "{said}");
        g.step();
        g.gh().dismiss(first, "reviewer").unwrap();
        g.a_second_passes();
        let (code, said) = g.submit_group(&ws, &["--no-wait"]);
        assert_eq!(code, 2, "{said}");
        let ns: Vec<u64> = names.iter().map(|n| g.pull_of(n).number).collect();
        for n in &ns {
            g.gh().set_draft(*n, false).unwrap();
        }
        g.a_second_passes();
        g.approve(ns[0]);
        assert_eq!(g.of_after(ns[0], 2).len(), 1, "alone: {:?}", g.subs());
        assert_eq!(g.shows(ns[0]), format!("waiting for its group: #{}", ns[1]));
        g.approve(ns[1]);
        g.step();
        let again: Vec<Value> = ns.iter().map(|n| g.of(*n).pop().unwrap()).collect();
        assert_eq!(g.of(ns[0]).len(), 2, "{:?}", g.subs());
        assert_eq!(again[0]["submitted"], again[1]["submitted"], "one write");
    });
}

/// GitHub does not say whether the approver of one of a group may push,
/// each pull request read alone: the round names that one, and takes none
/// of the group, the other saying that it waits for it. Once GitHub says,
/// the next round takes both in the group's order.
#[test]
fn a_group_waits_whole_where_one_approvers_right_cannot_be_read() {
    support::in_kit(|kit| {
        let g = OnGitHub::new(&kit, "reviews = 1");
        g.f.world.hold_runs(true);
        let names = ["v1", "v2"];
        let (code, said) = g.submit_group(&g.sessions(&names), &["--no-wait"]);
        assert_eq!(code, 2, "{said}");
        let pulls = names.map(|n| g.pull_of(n));
        let ns = pulls.each_ref().map(|p| p.number);
        g.approve(ns[0]);
        g.gh()
            .review(ns[1], "unread", "APPROVED", &pulls[1].head)
            .unwrap();
        for n in &ns {
            g.gh().set_draft(*n, false).unwrap();
        }
        g.forge.refuse_query(true);
        g.forge.refuse_right("unread", true);
        for _ in 0..2 {
            let warned = g.round();
            let named = format!("reading pull/{}'s reviews", ns[1]);
            assert!(
                warned
                    .iter()
                    .any(|w| w.contains(&named) && w.contains("whether unread may push")),
                "{warned:?}"
            );
            for n in &ns {
                assert!(g.of(*n).is_empty(), "{:?}", g.subs());
            }
            assert_eq!(g.shows(ns[0]), format!("waiting for its group: #{}", ns[1]));
        }

        g.forge.refuse_right("unread", false);
        g.round();
        let ids = ns.map(|n| {
            let subs = g.of(n);
            assert_eq!(subs.len(), 1, "{subs:?}");
            subs[0]["id"].as_u64().unwrap()
        });
        assert!(ids[0] < ids[1], "in the group's order: {ids:?}");
    });
}

/// A round between the opens: a group act of three was refused, and two of
/// its requests are open, approved and ready, the third not open: no round
/// submits either. Once the third is open, the next round submits all
/// three, and the first combination formed holds all three.
#[test]
fn a_round_between_a_groups_opens_submits_none() {
    support::in_kit(|kit| {
        let g = OnGitHub::batched(&kit, "reviews = 1");
        let names = ["o1", "o2", "o3"];
        let (code, said) = g.submit_group(&g.sessions(&names), &["--no-wait"]);
        assert_eq!(code, 2, "{said}");
        let ns = names.map(|n| g.pull_of(n).number);
        for n in ns {
            g.approve(n);
            g.gh().set_draft(n, false).unwrap();
        }
        g.gh().close(ns[2]).unwrap();
        g.step();
        g.step();
        for n in &ns[..2] {
            assert!(g.of(*n).is_empty(), "{:?}", g.subs());
            assert_eq!(
                g.shows(*n),
                "waiting for its group: the request marked 3/3, not open"
            );
        }
        g.gh().reopen(ns[2]).unwrap();
        g.f.world.hold_runs(true);
        g.step();
        let ids: Vec<u64> = ns
            .iter()
            .map(|n| g.of(*n)[0]["id"].as_u64().unwrap())
            .collect();
        g.f.world.hold_runs(false);
        g.f.world.complete_all();
        g.step_until("landed", |g| {
            ns.iter()
                .all(|n| g.of(*n).first().is_some_and(|s| s["state"] == "landed"))
        });
        for n in &ns {
            assert_eq!(g.of(*n)[0]["tested"]["submissions"], serde_json::json!(ids));
        }
    });
}

/// A group mark written by hand binds nothing: two requests whose
/// descriptions say they are two of a group of three, each offered by an
/// approval, are each submitted, with no wait for a third.
#[test]
fn a_group_written_by_hand_binds_nothing() {
    support::in_kit(|kit| {
        let g = OnGitHub::new(&kit, "");
        g.f.world.hold_runs(true);
        for k in 1..=2 {
            let file = format!("w{k}.txt");
            let changes = [(file.as_str(), Some("w\n"))];
            let (n, head) = g.by_hand_offered(&format!("unit/w{k}"), &changes);
            let marks =
                format!("<!-- sluice: agent=ops -->\n<!-- sluice: group=t {k}/3 head={head} -->");
            g.gh().describe(n, &marks).unwrap();
            g.step();
            assert_eq!(g.of(n).len(), 1, "{:?}", g.subs());
        }
    });
}

/// One of a group closed before it is taken: a group submit refused for
/// want of reviews leaves three drafts; the second is closed, and the
/// others approved and marked ready for review by a person. They are not
/// submitted and say they wait for it, until a submit names one of them
/// again, alone.
#[test]
fn one_of_a_group_closed_holds_the_rest() {
    support::in_kit(|kit| {
        let g = OnGitHub::new(&kit, "reviews = 1");
        g.f.world.hold_runs(true);
        let names = ["c1", "c2", "c3"];
        let ws = g.sessions(&names);
        let (code, said) = g.submit_group(&ws, &["--no-wait"]);
        assert_eq!(code, 2, "{said}");
        let ns: Vec<u64> = names.iter().map(|n| g.pull_of(n).number).collect();
        g.gh().close(ns[1]).unwrap();
        for n in [ns[0], ns[2]] {
            g.approve(n);
            g.gh().set_draft(n, false).unwrap();
        }
        g.step();
        g.step();
        for n in [ns[0], ns[2]] {
            assert!(g.of(n).is_empty(), "{:?}", g.subs());
            assert_eq!(
                g.shows(n),
                "waiting for its group: the request marked 2/3, not open"
            );
        }
        g.submitted(&ws[0], &["--no-wait"]);
        g.approve(ns[0]);
        g.step();
        assert_eq!(g.of(ns[0]).len(), 1, "{:?}", g.subs());
        assert!(g.of(ns[2]).is_empty(), "{:?}", g.subs());
    });
}

/// Each its own once taken: a commit no submit made, pushed to the second
/// of a group already submitted, withdraws only the second's submission,
/// and sluice marks the second a draft; the first and third are tested
/// without it and land, and no round submits the second again. Its
/// worktree's `sluice submit main` marks it ready at its new head, one of
/// no group, and it is submitted again alone and lands
/// (`sluice-submits-in-a-submitters-name-only-on-that-submitters-act`).
#[test]
fn one_of_a_group_on_a_new_head_is_withdrawn_alone() {
    support::in_kit(|kit| {
        let g = OnGitHub::new(&kit, "");
        g.f.world.hold_runs(true);
        let names = ["h1", "h2", "h3"];
        let ws = g.sessions(&names);
        let (code, said) = g.submit_group(&ws, &["--no-wait"]);
        assert_eq!(code, 0, "{said}");
        let ns: Vec<u64> = names.iter().map(|n| g.pull_of(n).number).collect();
        g.step();
        let first: Vec<u64> = ns
            .iter()
            .map(|n| g.of(*n)[0]["id"].as_u64().expect("submitted together"))
            .collect();
        let moved = g.push_from(&ws[1], &[("h2-more.txt", "more\n")]);
        g.step();
        assert_eq!(g.of(ns[1])[0]["state"], "withdrawn", "{:?}", g.subs());
        assert!(g.is_draft(ns[1]));
        for n in [ns[0], ns[2]] {
            assert_ne!(g.of(n)[0]["state"], "withdrawn", "{:?}", g.subs());
        }
        g.f.world.hold_runs(false);
        g.f.world.complete_all();
        g.step_until("the first and third landed", |g| {
            [ns[0], ns[2]]
                .iter()
                .all(|n| g.of(*n).iter().any(|s| s["state"] == "landed"))
        });
        for n in [ns[0], ns[2]] {
            let landed = g
                .of(n)
                .into_iter()
                .find(|s| s["state"] == "landed")
                .unwrap();
            let tested = landed["tested"]["submissions"].as_array().unwrap().clone();
            assert!(!tested.contains(&serde_json::json!(first[1])), "{landed}");
        }
        let held = g.of_after(ns[1], 2);
        assert_eq!(held.len(), 1, "never submitted again by a round: {held:?}");
        assert!(g.is_draft(ns[1]));
        g.submitted(&ws[1], &["--no-wait"]);
        let pull = g.pull_of("h2");
        assert!(!pull.draft && pull.head == moved.0, "{pull:?}");
        assert_eq!(group_mark(&pull.body), None, "{}", pull.body);
        g.step_until("the second submitted again and landed", |g| {
            g.of(ns[1])
                .iter()
                .any(|s| s["head"] == moved.0.as_str() && s["state"] == "landed")
        });
        let again: Vec<Value> = g
            .of(ns[1])
            .into_iter()
            .filter(|s| s["head"] == moved.0.as_str())
            .collect();
        assert_eq!(again.len(), 1, "{:?}", g.subs());
        assert_eq!(
            again[0]["tested"]["submissions"],
            serde_json::json!([again[0]["id"]]),
            "alone"
        );
    });
}

// ---------------------------------------------------------------------------
// one host takes a branch's requests in
// ---------------------------------------------------------------------------

/// sluice's check on a pull request's head as host B posts it while B
/// holds the request as `submission`, next on main.
fn queued_on_b(submission: u64) -> Posting {
    let block = serde_json::json!({
        "host": "b", "taken_in": true, "submission": submission, "state": "queued",
        "ahead": [], "waits_for": [],
    });
    Posting {
        status: Status::Queued,
        title: "queued: next on main".into(),
        summary: format!(
            "Submission {submission} on b.\n\n\
             In main's queue; it lands once its combination passes.\n\n\
             <!-- sluice:queue {block} -->"
        ),
        text: None,
    }
}

/// The last document a `--json` command printed.
fn last_document(out: &str) -> Value {
    let last = out.lines().rfind(|l| !l.trim().is_empty()).unwrap_or("");
    serde_json::from_str(last).unwrap_or_else(|e| panic!("{e}: {out}"))
}

impl OnGitHub {
    /// Host B keeps main, and host A opened a pull request from its session
    /// `name` by a submit that does not wait: the session's worktree, and
    /// the pull request. The next commands run on A.
    fn opened_here_held_by_b(&self, name: &str) -> (String, Pull) {
        self.leads("b");
        self.be("a");
        let w = self.session(name, &[(&format!("{name}.txt"), "x\n")]);
        self.submitted(&w, &["--no-wait"]);
        (w, self.pull_from(&format!("unit/{name}")))
    }

    /// Rounds of main on host B until pull request `n`'s submission there
    /// lands; the next commands run on A.
    fn b_lands(&self, n: u64) {
        self.be("b");
        self.step_until("landed by B", |g| {
            g.of(n).first().is_some_and(|s| s["state"] == "landed")
        });
        self.be("a");
    }
}

/// Records on the remote: another host keeps main, its lease not passed by
/// this host's observation, and a `sluice wait` on this host asks GitHub
/// nothing about main's open pull requests and runs no round of main.
#[test]
fn records_on_the_remote_only_the_lead_asks() {
    support::in_kit(|kit| {
        let g = OnGitHub::new(&kit, "");
        g.f.world.hold_runs(true);
        let (n, _) = g.by_hand_offered("unit/signed", &[("s.txt", Some("s\n"))]);
        g.step();
        let id = g.of(n)[0]["id"].as_u64().unwrap().to_string();
        g.be("b");
        let lists = g.calls("list");
        let (code, out) = g.sluice(&["wait", &id, "--timeout", "30s"]);
        assert_eq!(code, sluice::WAITING, "{out}");
        assert_eq!(g.calls("list"), lists, "{out}");
        assert_eq!(g.of(n)[0]["state"], "testing", "no round of main");
    });
}

/// Two hosts beside the keeper: host A keeps main and takes `#1` in; hosts
/// B and C each pass main ten times while its combination is tested, and
/// it lands as the one submission A took in, main's records holding no
/// other of it.
#[test]
fn a_request_keeps_one_number_while_other_hosts_pass() {
    support::in_kit(|kit| {
        let g = OnGitHub::new(&kit, "");
        g.f.world.hold_runs(true);
        let (n, head) = g.by_hand_offered("unit/one", &[("o.txt", Some("o\n"))]);
        g.step();
        let id = g.of(n)[0]["id"].clone();
        for host in ["b", "c"] {
            g.be(host);
            let (code, said) = g.sluice(&["run", "--rounds", "10"]);
            assert_eq!(code, 0, "{said}");
        }
        g.be("a");
        g.f.world.hold_runs(false);
        g.f.world.complete_all();
        g.step_until("landed", |g| g.of(n)[0]["state"] == "landed");
        let subs = g.of(n);
        assert_eq!(subs.len(), 1, "one submission of it: {subs:?}");
        assert_eq!(
            (&subs[0]["id"], &subs[0]["head"]),
            (&id, &head.0.as_str().into())
        );
        assert_eq!(g.lead().as_deref(), Some("a"));
    });
}

/// Another host keeps it: host B keeps main, and host A's step takes
/// nothing in and asks GitHub nothing of main's open pull requests.
#[test]
fn another_host_keeps_main_and_this_hosts_step_takes_nothing_in() {
    support::in_kit(|kit| {
        let g = OnGitHub::unled(&kit, "", "");
        g.leads("b");
        g.be("a");
        let (n, _) = g.by_hand_offered("unit/taken", &[("t.txt", Some("t\n"))]);
        let lists = g.calls("list");
        g.step();
        assert!(g.of(n).is_empty());
        assert_eq!(
            g.calls("list"),
            lists,
            "A asked GitHub nothing of main's list"
        );
        assert_eq!(g.lead().as_deref(), Some("b"));
    });
}

/// A waiting `sluice wait main` that follows its pull request for a minute
/// of the clock, nothing on the host moving, reads the request from GitHub
/// no more often than once in a quarter of the host's interval: four times,
/// at most. The host's interval has passed as it begins, so its first pass
/// asks for main's pull requests at the wait's own time, and its last finds
/// nothing due however long the commands before it took: deneb, 2026-11-18,
/// main at 15b5cf173, its last passes asking again.
#[test]
fn a_wait_reads_its_pull_request_once_in_a_quarter_of_the_interval() {
    support::in_kit(|kit| {
        let g = OnGitHub::new(&kit, "reviews = 1");
        g.discovery(Duration::from_secs(60));
        let w = g.session("followed", &[("f.txt", "f\n")]);
        g.submitted(&w, &["--no-wait"]);
        let n = g.pull_from("unit/followed").number;
        g.settle();
        let (before, lists) = (g.calls(&format!("pull/{n}")), g.calls("list"));
        g.interval_passes();
        let (code, out) = g.sluice(&["wait", "main", "--worktree", &w, "--timeout", "57s"]);
        assert_eq!(code, sluice::WAITING, "{out}");
        let reads = g.calls(&format!("pull/{n}")) - before;
        assert!((1..=4).contains(&reads), "{reads} reads: {out}");
        // Its own asking asked at its first pass and found nothing due after
        // it; beside that, only the wait's finding of it.
        assert_eq!(g.calls("list"), lists + 2, "{out}");
    });
}

/// GitHub's words for an installation's allowance of calls spent.
const SPENT: &str = "API rate limit exceeded for installation ID 7.";

/// The app whose allowance is spent.
const APP: u64 = 4242;

impl OnGitHub {
    /// GitHub's allowance of calls is spent for `minutes` of the clock;
    /// returns when it ends.
    fn spent_for(&self, minutes: i64) -> DateTime<Utc> {
        let until = self.f.world.now() + chrono::Duration::minutes(minutes);
        *self.spent.locked() = Some(Limited {
            app: APP,
            until,
            words: SPENT.into(),
        });
        until
    }
}

/// The user, 2026-10-28: a submit that does not wait fails at once on a
/// spent allowance, exit 3, naming when it ends, and opens nothing.
#[test]
fn a_submit_that_does_not_wait_fails_at_once_on_the_pause() {
    support::in_kit(|kit| {
        let g = OnGitHub::new(&kit, "");
        let w = g.session("hurried", &[("h.txt", "h\n")]);
        let until = g.spent_for(20);
        let (code, said) = g.submit(&w, &["--no-wait"]);
        assert_eq!(code, sluice::INTERNAL, "{said}");
        let words = format!(
            "GitHub's allowance of calls for app {APP} is spent until {}: {SPENT}",
            clock(until)
        );
        assert!(said.contains(&words), "{said}");
        assert!(!said.contains("waiting"), "{said}");
        assert!(g.forge.by_ref("unit/hurried").unwrap().is_none());
    });
}

/// A landing during the pause, said once: `sluice run` under a pause lands
/// a combination that passed, whose request a submit offered, and says the
/// pause once.
#[test]
fn a_round_lands_through_the_pause_and_says_it_once() {
    support::in_kit(|kit| {
        let g = OnGitHub::new(&kit, "");
        g.f.world.hold_runs(true);
        let w = g.session("through", &[("t.txt", "t\n")]);
        g.submitted(&w, &["--no-wait"]);
        let pull = g.pull_from("unit/through");
        let (n, head) = (pull.number, Rev::new(pull.head));
        g.step();
        g.f.world.hold_runs(false);
        g.f.world.complete_all();
        assert!(!g.f.world.is_ancestor(&head, &g.f.world.tip("main")));
        assert_eq!(g.of(n).len(), 1, "{:?}", g.subs());
        let until = g.spent_for(20);
        let (code, out) = g.sluice(&["run", "--rounds", "6"]);
        assert_eq!(code, 0, "{out}");
        let said = format!(
            "main's pull requests passed by: GitHub's allowance of calls for app {APP} is spent \
             until {}: {SPENT}",
            clock(until)
        );
        assert_eq!(out.matches(&said).count(), 1, "{out}");
        let main = g.f.world.tip("main");
        assert!(g.f.world.is_ancestor(&head, &main), "{out}");
    });
}

/// A landing that rests on an approval waits the pause out, since only GitHub
/// says whether the approval still counts, and lands once the pause ends.
#[test]
fn a_landing_that_rests_on_an_approval_waits_the_pause_out() {
    support::in_kit(|kit| {
        let g = OnGitHub::new(&kit, "");
        g.f.world.hold_runs(true);
        let (n, _) = g.by_hand_offered("ann/through", &[("t.txt", Some("t\n"))]);
        g.step();
        let tip = g.f.world.tip("main");
        g.f.world.hold_runs(false);
        g.f.world.complete_all();
        g.spent_for(20);
        let (code, out) = g.sluice(&["run", "--rounds", "6"]);
        assert_eq!(code, 0, "{out}");
        assert_eq!(g.f.world.tip("main"), tip, "{out}");
        assert_ne!(states(&g, n), ["withdrawn"], "{:?}", g.subs());
        *g.spent.locked() = None;
        g.step_until("landed", |g| states(g, n) == ["landed"]);
    });
}

/// Read at its pace: a wait on host A follows its pull request, which host
/// B takes in, for a minute with `discovery` at sixty seconds; it reads the
/// request and its check from GitHub no more than four times each, finds
/// its request by the list once, and runs no intake and no round.
#[test]
fn a_wait_across_hosts_reads_at_its_pace() {
    support::in_kit(|kit| {
        let g = OnGitHub::unled(&kit, "reviews = 1", "");
        g.discovery(Duration::from_secs(60));
        let (w, pull) = g.opened_here_held_by_b("paced");
        let n = pull.number;
        let (before, checks, lists) = (
            g.calls(&format!("pull/{n}")),
            g.calls(&format!("posted/{}", pull.head)),
            g.calls("list"),
        );
        let (code, out) = g.sluice(&["wait", "main", "--worktree", &w, "--timeout", "57s"]);
        assert_eq!(code, sluice::WAITING, "{out}");
        let reads = g.calls(&format!("pull/{n}")) - before;
        assert!((1..=4).contains(&reads), "{reads} reads: {out}");
        assert!(
            g.calls(&format!("posted/{}", pull.head)) - checks <= 4,
            "{out}"
        );
        assert_eq!(
            g.calls("list"),
            lists + 1,
            "its finding of its request alone"
        );
        assert!(g.of(n).is_empty(), "no intake, no round");
    });
}

/// Submitted here, taken in there: host B keeps main, and a submit on host
/// A that does not wait opens a pull request; A's follows name it at its
/// head, and A's next round asks GitHub nothing of main's open pull
/// requests and takes nothing in.
#[test]
fn submitted_here_taken_in_there() {
    support::in_kit(|kit| {
        let g = OnGitHub::unled(&kit, "", "");
        let (_w, pull) = g.opened_here_held_by_b("there");
        let lists = g.calls("list");
        let follows = g.follows();
        let row = &follows[pull.number.to_string()];
        assert_eq!(row["head"], pull.head.as_str(), "{follows}");
        assert_eq!(
            (&row["from"], &row["open"], &row["merged"]),
            (&"unit/there".into(), &true.into(), &false.into()),
            "{follows}"
        );
        g.step();
        assert_eq!(g.calls("list"), lists, "A's round asks nothing of the list");
        assert!(g.of(pull.number).is_empty(), "A took nothing in");
        assert!(g.follows()[pull.number.to_string()].is_object());
    });
}

/// Merged, and landed on another host: host A follows the pull request its
/// submit opened, host B takes it in and lands it, and A's wait on its
/// worktree reads it merged: it says it landed, exits 0, and A's follows
/// name it no longer.
#[test]
fn landed_on_another_host() {
    support::in_kit(|kit| {
        let g = OnGitHub::unled(&kit, "", "");
        let (w, pull) = g.opened_here_held_by_b("landed");
        let n = pull.number;
        assert!(g.follows()[n.to_string()].is_object(), "{}", g.follows());
        g.b_lands(n);
        g.interval_passes();
        let (code, out) = g.sluice(&["wait", "main", "--worktree", &w, "--timeout", "1m"]);
        assert_eq!(code, sluice::LANDED, "{out}");
        assert!(out.contains("passed · landed"), "{out}");
        assert!(g.follows().get(n.to_string()).is_none(), "{}", g.follows());
        assert_eq!(g.of(n).len(), 1, "B's submission alone");
    });
}

/// Blamed on another host: B's round blames a pull request a person opened
/// from A's worktree's branch, which no submit holds, so sluice's check on
/// its head concludes as a failure naming the blamed check, and A's wait
/// exits as a failed submission does, naming what the check names.
#[test]
fn blamed_on_another_host() {
    support::in_kit(|kit| {
        let g = OnGitHub::unled(&kit, "", "");
        g.leads("b");
        g.be("a");
        let w = g.session("blamed", &[("broken", "b\n")]);
        let head = g.f.seams().driver.session(&w).unwrap().head;
        g.gh().pushed(&w, &head.0).unwrap();
        let n = g
            .gh()
            .open_by("person", "main", &w, &head.0, false, None)
            .unwrap();
        g.approve(n);
        g.be("b");
        g.step_until("blamed by B", |g| {
            g.of(n).first().is_some_and(|s| s["state"] == "failed")
                && g.posted(&head).is_some_and(|p| p.1.starts_with("failed: "))
        });
        g.be("a");
        g.interval_passes();
        let (code, out) = g.sluice(&["wait", "main", "--worktree", &w, "--timeout", "1m"]);
        assert_eq!(code, sluice::FAILED, "{out}");
        let said = g.posted(&head).unwrap().1;
        assert!(out.contains(&said), "{out}");
    });
}

/// GitHub keeps a run completed: GitHub shows sluice's run on the head of
/// host A's pull request completed as a failure from an earlier blame,
/// while its block now reads it taken in and under test on B. A's wait
/// reads it under test and does not end, and A takes nothing in.
#[test]
fn a_run_github_keeps_completed_reads_by_its_block() {
    support::in_kit(|kit| {
        let g = OnGitHub::unled(&kit, "", "");
        let (w, pull) = g.opened_here_held_by_b("kept");
        let n = pull.number;
        let block = serde_json::json!({
            "host": "b", "taken_in": true, "submission": 1406, "state": "testing",
            "ahead": [], "waits_for": [],
        });
        let testing = format!("testing main + #{n}");
        g.posted_elsewhere(
            n,
            &pull.head,
            Status::Failure,
            &testing,
            &format!(
                "Submission 1406 on b.\n\nUnder test in main + #{n}.\n\n\
                 <!-- sluice:queue {block} -->"
            ),
        );
        let (code, out) = g.sluice(&["wait", "main", "--worktree", &w, "--timeout", "3s"]);
        assert_eq!(code, sluice::WAITING, "{out}");
        assert!(out.contains(&testing), "{out}");
        assert!(g.follows()[n.to_string()].is_object(), "{}", g.follows());
        assert!(g.of(n).is_empty(), "A took nothing in");
    });
}

/// Out of time, held on another host: host B holds host A's pull request as
/// submission 1406, and A's `sluice wait main --timeout 2s --json` for its
/// worktree exits 5, naming the request, the host that takes it in, the
/// queue B's check carries, and the wait that follows the request by its
/// number, never B's 1406 (`a-pull-requests-wait-is-named-by-its-number`).
#[test]
fn out_of_time_queued_on_the_other_host() {
    support::in_kit(|kit| {
        let g = OnGitHub::unled(&kit, "", "");
        let (w, pull) = g.opened_here_held_by_b("timeout");
        let n = pull.number;
        g.held_there(n, &pull.head, 1406);
        let (code, out) = g.sluice(&[
            "wait",
            "main",
            "--worktree",
            &w,
            "--timeout",
            "2s",
            "--json",
        ]);
        assert_eq!(code, sluice::WAITING, "{out}");
        let doc = last_document(&out);
        assert_eq!(doc["pull_request"], pull.number, "{doc}");
        assert_eq!(
            doc["taken_in_by"],
            serde_json::json!({ "host": "b" }),
            "{doc}"
        );
        assert_eq!(doc["queue"]["submission"], 1406, "{doc}");
        assert_eq!(doc["queue"]["host"], "b", "{doc}");
        assert_eq!(
            doc["wait"],
            format!("sluice wait main --pull-request {}", pull.number).as_str(),
            "{doc}"
        );
        assert!(doc.get("id").is_none(), "{doc}");
        assert!(g.of(pull.number).is_empty(), "A took nothing in");
    });
}

/// Held on another host, out of time, then landed there: host B
/// holds host A's pull request as submission 1406, and `sluice
/// wait main --pull-request <n> --timeout 2s --json`, from no
/// worktree, exits 5, naming the request, the host that takes it
/// in, B's queue and the wait itself, with no `id`. Once B lands
/// it and GitHub shows it merged, the same wait prints it landed
/// and exits 0 (`a-pull-requests-wait-is-named-by-its-number`).
#[test]
fn a_wait_by_pull_request_from_the_main_checkout_follows_it_on_another_host() {
    support::in_kit(|kit| {
        let g = OnGitHub::unled(&kit, "", "");
        let (_w, pull) = g.opened_here_held_by_b("bynumber");
        let n = pull.number;
        g.held_there(n, &pull.head, 1406);
        let number = n.to_string();
        let wait = ["wait", "main", "--pull-request", &number, "--json"];
        let (code, out) = g.sluice(&[&wait[..], &["--timeout", "2s"]].concat());
        assert_eq!(code, sluice::WAITING, "{out}");
        let doc = last_document(&out);
        assert_eq!(doc["pull_request"], n, "{doc}");
        assert_eq!(
            doc["taken_in_by"],
            serde_json::json!({ "host": "b" }),
            "{doc}"
        );
        assert_eq!(doc["queue"]["submission"], 1406, "{doc}");
        assert_eq!(doc["queue"]["host"], "b", "{doc}");
        assert_eq!(
            doc["wait"],
            format!("sluice wait main --pull-request {n}").as_str(),
            "{doc}"
        );
        assert!(doc.get("id").is_none(), "{doc}");
        g.gh().merge(n).unwrap();
        g.follow_due(n);
        let (code, out) = g.sluice(&[&wait[..], &["--timeout", "1m"]].concat());
        assert_eq!(code, sluice::LANDED, "{out}");
        let doc = last_document(&out);
        assert_eq!(doc["pull_request"], n, "{doc}");
        assert_eq!(doc["state"], "landed", "{doc}");
        assert!(g.of(n).is_empty(), "A took nothing in");
    });
}

/// No wait, another host takes it in: host B keeps main and takes its pull
/// requests in, and `sluice submit main --no-wait --json` on host A answers
/// with the pull request, its state, the host that takes it in and the wait
/// that follows it, with no `id`. That wait follows the request to the
/// landing B gives it (`a-pull-requests-wait-is-named-by-its-number`).
#[test]
fn no_wait_on_a_host_that_does_not_take_it_in_names_its_wait() {
    support::in_kit(|kit| {
        let g = OnGitHub::unled(&kit, "", "");
        g.leads("b");
        g.be("a");
        let w = g.session("two-apps", &[("t.txt", "t\n")]);
        let doc = last_document(&g.submitted(&w, &["--no-wait", "--json"]));
        let n = g.pull_from("unit/two-apps").number;
        assert_eq!(doc["pull_request"], n, "{doc}");
        assert_eq!(doc["branch"], "main", "{doc}");
        assert!(doc["state"].is_string(), "{doc}");
        assert_eq!(
            doc["taken_in_by"],
            serde_json::json!({ "host": "b" }),
            "{doc}"
        );
        let wait = format!("sluice wait main --pull-request {n}");
        assert_eq!(doc["wait"], wait.as_str(), "{doc}");
        assert!(doc.get("id").is_none(), "{doc}");
        g.b_lands(n);
        g.interval_passes();
        let args: Vec<&str> = wait.split(' ').skip(1).collect();
        let (code, out) = g.sluice(&[&args[..], &["--timeout", "1m", "--json"]].concat());
        assert_eq!(code, sluice::LANDED, "{out}");
        let doc = last_document(&out);
        assert_eq!(doc["pull_request"], n, "{doc}");
        assert_eq!(doc["state"], "landed", "{doc}");
        assert_eq!(g.of(n).len(), 1, "B's submission alone");
    });
}

/// The status a submit reads: `sluice submit main --status --json` in
/// the worktree gives the request's head, its draft mark, the host
/// that takes it in and the check's queue beside the request, its
/// branch and its state.
#[test]
fn the_status_a_submit_reads_across_hosts() {
    support::in_kit(|kit| {
        let g = OnGitHub::unled(&kit, "", "");
        let (w, pull) = g.opened_here_held_by_b("status");
        let n = pull.number;
        g.held_there(n, &pull.head, 1406);
        let doc = last_document(&g.submitted(&w, &["--status", "--json"]));
        assert_eq!(
            (&doc["pull_request"], &doc["branch"], &doc["state"]),
            (
                &pull.number.into(),
                &"main".into(),
                &"queued: next on main".into()
            ),
            "{doc}"
        );
        assert_eq!(
            (&doc["head"], &doc["draft"]),
            (&pull.head.as_str().into(), &false.into()),
            "{doc}"
        );
        assert_eq!(
            doc["taken_in_by"],
            serde_json::json!({ "host": "b" }),
            "{doc}"
        );
        assert_eq!(
            doc["queue"],
            serde_json::json!({
                "host": "b", "taken_in": true, "submission": 1406, "state": "queued",
                "ahead": [], "waits_for": [],
            }),
            "{doc}"
        );
        assert_eq!(
            doc["wait"],
            format!("sluice wait main --pull-request {}", pull.number).as_str(),
            "{doc}"
        );
    });
}

/// Each pause of a wait runs `then` with the count of pauses so far.
struct Then<F: Fn(usize)>(Cell<usize>, F);

impl<F: Fn(usize)> Pause for Then<F> {
    fn pause(&self) -> bool {
        self.0.set(self.0.get() + 1);
        assert!(self.0.get() < 400, "waited too long");
        (self.1)(self.0.get());
        true
    }
}

/// Another commit lands: waiting submits on host A, of one pull request and of
/// two as one act, offer a commit each, and another commit is pushed to each
/// and lands on host B. Each document's `head_revision` is the commit that
/// landed, and never the one offered.
#[test]
fn a_waiting_submit_names_the_commit_that_landed_on_another_host() {
    for names in [&["moved"][..], &["moved-a", "moved-b"]] {
        support::in_kit(|kit| {
            let g = OnGitHub::unled(&kit, "", "");
            g.leads("b");
            g.be("a");
            let ws = g.sessions(names);
            let offered: Vec<Rev> = (ws.iter())
                .map(|w| g.f.seams().driver.session(w).unwrap().head)
                .collect();
            let landed = std::cell::RefCell::new(Vec::new());
            let pause = Then(Cell::new(0), |k| {
                if k != 1 {
                    return;
                }
                for (name, old) in names.iter().zip(&offered) {
                    let pull = g.pull_of(name);
                    assert_eq!(pull.head, old.0, "the submit offers its head");
                    let new = g.push_more(pull.number, &format!("{name}-more.txt"));
                    let title = "landed as b7d2e94";
                    g.posted_elsewhere(pull.number, &new.0, Status::Success, title, "");
                    g.gh().merge(pull.number).unwrap();
                    landed.borrow_mut().push(new);
                }
            });
            let mut args = vec!["submit", "main", "--json"];
            for (w, head) in ws.iter().zip(&offered) {
                args.extend(["--worktree", w, "--match-head-commit", head.as_str()]);
            }
            let (code, out) = g.sluice_pausing(&args, &pause);
            assert_eq!(code, sluice::LANDED, "{out}");
            let items: Vec<Value> = match names.len() {
                1 => vec![last_document(&out)],
                _ => {
                    let doc: Value = serde_json::from_str(&out).unwrap();
                    doc["submissions"].as_array().unwrap().clone()
                }
            };
            assert_eq!(items.len(), names.len(), "{out}");
            for (item, new) in items.iter().zip(landed.borrow().iter()) {
                assert_eq!(item["state"], "landed", "{out}");
                assert_eq!(item["head_revision"], new.as_str(), "{out}");
            }
        });
    }
}

/// Its words: `sluice wait main` on host A follows its pull request while
/// host B holds it as submission 1406, with `discovery` at ten seconds, so
/// each pass reads it again. It says once that the request is submission
/// 1406 on `b`, taken in by `b`, and not again over the reads that find the
/// same; once B holds it as 1407, it says so, once. The check's own first
/// line, which says the same, is not said beside it.
#[test]
fn a_waits_words_across_hosts() {
    support::in_kit(|kit| {
        let g = OnGitHub::unled(&kit, "", "");
        let (w, pull) = g.opened_here_held_by_b("words");
        let n = pull.number;
        g.held_there(n, &pull.head, 1406);
        let moved = Cell::new(false);
        let pause = Then(Cell::new(0), |k| {
            if k == 5 && !moved.replace(true) {
                g.posting_elsewhere(n, &pull.head, &queued_on_b(1407));
            }
        });
        let (code, shown) = g.sluice_pausing(
            &["wait", "main", "--worktree", &w, "--timeout", "1m"],
            &pause,
        );
        assert_eq!(code, sluice::WAITING, "{shown}");
        assert!(moved.get(), "the wait paused five times: {shown}");
        let first = format!("#{n} is submission 1406 on b, taken in by b");
        let next = format!("#{n} is submission 1407 on b, taken in by b");
        assert_eq!(shown.matches(&first).count(), 1, "{shown}");
        assert_eq!(shown.matches(&next).count(), 1, "{shown}");
        assert!(!shown.contains("Submission 1406 on b."), "{shown}");
        assert!(shown.contains("queued: next on main"), "{shown}");
    });
}

/// Not yet taken in: host B keeps main, and B's check on the head of host
/// A's pull request says it needs one review; A's `sluice wait main
/// --timeout 2s --json` exits 5, its queue not taken in and waiting for the
/// review, taken in by B. Without `--json`, it says once that the request
/// waits to be taken in by B.
#[test]
fn not_yet_taken_in_across_hosts() {
    support::in_kit(|kit| {
        let g = OnGitHub::unled(&kit, "reviews = 1", "");
        let (w, pull) = g.opened_here_held_by_b("untaken");
        let n = pull.number;
        let block = serde_json::json!({
            "host": "b", "taken_in": false, "submission": null, "state": null,
            "ahead": [], "waits_for": ["1 review"],
        });
        g.posted_elsewhere(
            n,
            &pull.head,
            Status::Queued,
            "waiting: needs 1 review",
            &format!(
                "Waiting to be taken in on b.\n\n\
                 Needs 1 review on this commit before sluice takes it.\n\n\
                 <!-- sluice:queue {block} -->"
            ),
        );
        let (code, out) = g.sluice(&[
            "wait",
            "main",
            "--worktree",
            &w,
            "--timeout",
            "2s",
            "--json",
        ]);
        assert_eq!(code, sluice::WAITING, "{out}");
        let doc = last_document(&out);
        assert_eq!(doc["pull_request"], pull.number, "{doc}");
        assert_eq!(doc["queue"]["taken_in"], false, "{doc}");
        assert_eq!(
            doc["queue"]["waits_for"],
            serde_json::json!(["1 review"]),
            "{doc}"
        );
        assert_eq!(
            doc["taken_in_by"],
            serde_json::json!({ "host": "b" }),
            "{doc}"
        );
        let (code, out) = g.sluice(&["wait", "main", "--worktree", &w, "--timeout", "2s"]);
        assert_eq!(code, sluice::WAITING, "{out}");
        let line = format!("#{} waits to be taken in by b", pull.number);
        assert_eq!(out.matches(&line).count(), 1, "{out}");
    });
}

impl OnGitHub {
    /// A pass of this host's host process, which reads the pull requests it
    /// follows from GitHub, as one does before it answers a read.
    fn pass(&self) {
        let (code, out) = self.sluice(&["run", "--rounds", "1"]);
        assert_eq!(code, 0, "{out}");
    }

    /// `sluice status main --json` on this host, after a pass of its host
    /// process, which succeeds: its document.
    fn status_document(&self) -> Value {
        self.pass();
        let (code, out) = self.sluice(&["status", "main", "--json"]);
        assert_eq!(code, 0, "{out}");
        serde_json::from_str(&out).unwrap_or_else(|e| panic!("{e}: {out}"))
    }

    /// `sluice status main` on this host, after a pass of its host
    /// process, which succeeds: what it says.
    fn status_words(&self) -> String {
        self.pass();
        let (code, out) = self.sluice(&["status", "main"]);
        assert_eq!(code, 0, "{out}");
        out
    }
}

/// The one `pull_requests` row of a status document, pull request `n`'s.
fn row_of(doc: &Value, n: u64) -> &Value {
    let rows = doc["pull_requests"]
        .as_array()
        .unwrap_or_else(|| panic!("{doc}"));
    assert_eq!(rows.len(), 1, "{doc}");
    assert_eq!(rows[0]["pull_request"], n, "{doc}");
    &rows[0]
}

/// Queued on the other host: host B holds host A's pull request as
/// submission 1406 behind `#10`'s 1405. `sluice status main --json` on A
/// gives the host that takes it in, and a row for the request whose
/// queue names 1406, queued, behind 1405 and `#10`; its words name B and
/// the submission there.
#[test]
fn queued_on_the_other_host() {
    support::in_kit(|kit| {
        let g = OnGitHub::unled(&kit, "", "");
        let (_w, pull) = g.opened_here_held_by_b("queued");
        let n = pull.number;
        let block = serde_json::json!({
            "host": "b", "taken_in": true, "submission": 1406, "state": "queued",
            "ahead": [{ "submission": 1405, "pull_request": 10 }], "waits_for": [],
        });
        g.posted_elsewhere(
            n,
            &pull.head,
            Status::Queued,
            "queued behind #10",
            &format!(
                "Submission 1406 on b.\n\n\
                 In main's queue; it lands once its combination passes.\n\n\
                 <!-- sluice:queue {block} -->"
            ),
        );
        let doc = g.status_document();
        assert_eq!(
            doc["taken_in_by"],
            serde_json::json!({ "host": "b" }),
            "{doc}"
        );
        let row = row_of(&doc, n);
        assert_eq!(row["queue"], block, "{doc}");
        assert_eq!(
            (&row["title"], &row["from"], &row["head"]),
            (
                &pull.title.as_str().into(),
                &"unit/queued".into(),
                &pull.head.as_str().into()
            ),
            "{doc}"
        );
        assert_eq!(
            (&row["draft"], &row["state"]),
            (&false.into(), &"queued behind #10".into()),
            "{doc}"
        );
        assert!(row["read_at"].is_string(), "{doc}");
        let said = g.status_words();
        assert!(said.contains("pull requests b takes in:"), "{said}");
        let line = format!(
            "#{n} {} · submission 1406 there · queued behind #10",
            pull.title
        );
        assert!(said.contains(&line), "{said}");
        assert!(g.of(n).is_empty(), "A took nothing in");
    });
}

/// Waiting for a review there: host B keeps main, and B's check on host A's
/// pull request says it needs one review. `sluice status main` on A names
/// B, and says the request waits to be taken in, needing 1 review.
#[test]
fn waiting_for_a_review_there() {
    support::in_kit(|kit| {
        let g = OnGitHub::unled(&kit, "reviews = 1", "");
        let (_w, pull) = g.opened_here_held_by_b("review");
        let n = pull.number;
        let block = serde_json::json!({
            "host": "b", "taken_in": false, "submission": null, "state": null,
            "ahead": [], "waits_for": ["1 review"],
        });
        g.posted_elsewhere(
            n,
            &pull.head,
            Status::Queued,
            "waiting: needs 1 review",
            &format!(
                "Waiting to be taken in on b.\n\n\
                 Needs 1 review on this commit before sluice takes it.\n\n\
                 <!-- sluice:queue {block} -->"
            ),
        );
        let said = g.status_words();
        assert!(said.contains("pull requests b takes in:"), "{said}");
        let line = format!(
            "#{n} {} · waiting to be taken in by b: needs 1 review",
            pull.title
        );
        assert!(said.contains(&line), "{said}");
        let doc = g.status_document();
        assert_eq!(
            doc["taken_in_by"],
            serde_json::json!({ "host": "b" }),
            "{doc}"
        );
        let row = row_of(&doc, n);
        assert_eq!(row["queue"], block, "{doc}");
        assert_eq!(row["state"], "waiting: needs 1 review", "{doc}");
    });
}

/// No check on its head yet: host B keeps main, and host A's submit has
/// just pushed a new head to its pull request, on which no `sluice` check
/// stands. `sluice status main --json` on A gives the request at its new
/// head with a `queue` of `null`, and its words say it waits to be taken
/// in by B.
#[test]
fn no_check_on_its_head_yet() {
    support::in_kit(|kit| {
        let g = OnGitHub::unled(&kit, "", "");
        let (w, pull) = g.opened_here_held_by_b("fresh");
        let n = pull.number;
        g.held_there(n, &pull.head, 1406);
        g.commit_in(&w, &[("more.txt", "more\n")]);
        g.submitted(&w, &["--no-wait"]);
        let head = g.pull_from("unit/fresh").head;
        assert_ne!(head, pull.head, "the submit pushed a new head");
        let doc = g.status_document();
        let row = row_of(&doc, n);
        assert_eq!(row["head"], head.as_str(), "{doc}");
        assert_eq!(row["queue"], Value::Null, "{doc}");
        assert_eq!(row["state"], "waiting", "{doc}");
        let said = g.status_words();
        let line = format!("#{n} {} · waiting to be taken in by b", pull.title);
        assert!(said.contains(&line), "{said}");
    });
}

/// The keeper and the check name different hosts: host C keeps main,
/// while sluice's check on host A's pull request, posted by host B,
/// still names submission 1406 there. `sluice status main --json` on A
/// gives `taken_in_by` naming C and the request's queue naming B and
/// 1406, and its words say both. C signs as the policy's signer `b`, so
/// main accepts it.
#[test]
fn the_keeper_and_the_check_name_different_hosts() {
    support::in_kit(|kit| {
        let g = OnGitHub::unled(&kit, "", "");
        g.signs("c", "b");
        g.leads("c");
        g.be("a");
        let w = g.session("moved", &[("m.txt", "m\n")]);
        g.submitted(&w, &["--no-wait"]);
        let pull = g.pull_from("unit/moved");
        let n = pull.number;
        g.held_there(n, &pull.head, 1406);
        let doc = g.status_document();
        assert_eq!(
            doc["taken_in_by"],
            serde_json::json!({ "host": "c" }),
            "{doc}"
        );
        let row = row_of(&doc, n);
        assert_eq!(
            (&row["queue"]["host"], &row["queue"]["submission"]),
            (&"b".into(), &1406.into()),
            "{doc}"
        );
        let said = g.status_words();
        assert!(said.contains("pull requests c takes in:"), "{said}");
        let line = format!(
            "#{n} {} · submission 1406 on b · queued: next on main",
            pull.title
        );
        assert!(said.contains(&line), "{said}");
    });
}

/// Merged, read by status: host A follows its pull request, which host B
/// holds, and GitHub marks it merged. A's `sluice status main` says it
/// landed, once: A's follows name it no longer, and the next status shows
/// no row for it.
#[test]
fn a_status_says_a_merged_request_landed_once() {
    support::in_kit(|kit| {
        let g = OnGitHub::unled(&kit, "", "");
        let (_w, pull) = g.opened_here_held_by_b("merged");
        let n = pull.number;
        g.held_there(n, &pull.head, 1406);
        g.gh().merge(n).unwrap();
        g.follow_due(n);
        let said = g.status_words();
        assert!(
            said.contains(&format!("#{n} {} · landed", pull.title)),
            "{said}"
        );
        assert!(g.follows()[n.to_string()].is_null(), "{}", g.follows());
        let said = g.status_words();
        assert!(!said.contains(&format!("#{n} ")), "{said}");
        assert!(g.status_document()["pull_requests"].is_null());
    });
}

// ---------------------------------------------------------------------------
// a submission whose work lands elsewhere
// ---------------------------------------------------------------------------

impl OnGitHub {
    /// Another queue of `main` lands pull request `n` at `head`: a merge
    /// commit onto main, as a second copy of the repository on the host
    /// lands it, which GitHub reads as the pull request merged. Returns the
    /// landing.
    fn landed_elsewhere(&self, n: u64, head: &Rev) -> Rev {
        let landing = self
            .f
            .world
            .merge_onto("main", head, "chore(land): elsewhere");
        self.gh().merge(n).unwrap();
        landing
    }

    /// `main`'s log, a document a line, as its records hold it.
    fn log(&self) -> Vec<Value> {
        let snap = self.f.sluice().seams().state.read("main").unwrap();
        sluice_core::line::Line::read_log(&snap)
            .unwrap()
            .iter()
            .map(|l| serde_json::to_value(l).unwrap())
            .collect()
    }
}

/// Landed by another queue: a submitted pull request another
/// queue of `main` lands, under test here, leaves GitHub's open
/// list as merged; its submission here is landed as that
/// landing, never withdrawn, its run ended, and a wait on it
/// exits 0 (`a-landing-stands-once-the-branch-holds-its-work`).
#[test]
fn landed_by_another_queue_while_queued() {
    support::in_kit(|kit| {
        let g = OnGitHub::new(&kit, "");
        g.f.world.hold_runs(true);
        let (n, head) = g.by_hand_offered("unit/elsewhere", &[("e.txt", Some("x\n"))]);
        g.step();
        let id = g.of(n)[0]["id"].as_u64().unwrap();
        assert_eq!(g.of(n)[0]["state"], "testing", "{:?}", g.of(n));
        let landing = g.landed_elsewhere(n, &head);
        g.step();
        let a = g.of(n);
        assert_eq!(a.len(), 1, "{a:?}");
        assert_eq!(a[0]["state"], "landed", "{a:?}");
        assert_eq!(a[0]["landed_as"], landing.0.as_str());
        assert_eq!(a[0]["landed_elsewhere"], true);
        let log = g.log();
        assert!(!log.iter().any(|l| l["event"] == "withdrawn"), "{log:?}");
        assert!(
            log.iter()
                .any(|l| l["event"] == "found_landed" && l["to"] == landing.0.as_str()),
            "{log:?}"
        );
        assert_eq!(
            g.f.world.tip("main"),
            landing,
            "nothing more is landed of it"
        );
        assert_eq!(g.f.world.live_runs(), 0, "its run ended");
        let (code, out) = g.sluice(&["wait", &id.to_string(), "--json"]);
        assert_eq!(code, sluice::LANDED, "{out}");
        let doc: Value = serde_json::from_str(&out).unwrap();
        assert_eq!(doc["state"], "landed");
        assert_eq!(doc["landed_as"], landing.0.as_str());
    });
}

/// A submission withdrawn whose work the branch then took, as a copy whose
/// intake withdrew a request another queue landed left its records, is
/// reported landed as the commit that landed it, by `sluice wait <id>` and
/// by `sluice wait main` for its worktree, never as withdrawn
/// (`a-landing-stands-once-the-branch-holds-its-work`).
#[test]
fn a_withdrawn_submission_whose_work_landed_is_reported_landed() {
    support::in_kit(|kit| {
        let g = OnGitHub::new(&kit, "");
        g.f.world.hold_runs(true);
        let w = g.session("withdrawn-landed", &[("w.txt", "x\n")]);
        g.submitted(&w, &["--no-wait"]);
        let pull = g.pull_from("unit/withdrawn-landed");
        let id = g.of(pull.number)[0]["id"].as_u64().unwrap();
        let (code, said) = g.sluice(&["withdraw", &id.to_string()]);
        assert_eq!(code, 0, "{said}");
        let landing = g.landed_elsewhere(pull.number, &Rev::new(pull.head.clone()));
        let (code, out) = g.sluice(&["wait", &id.to_string(), "--json"]);
        assert_eq!(code, sluice::LANDED, "{out}");
        let doc: Value = serde_json::from_str(&out).unwrap();
        assert_eq!(doc["state"], "landed", "{doc}");
        assert_eq!(doc["landed_as"], landing.0.as_str());
        assert_eq!(
            g.of(pull.number)[0]["state"],
            "withdrawn",
            "its record stands"
        );
        let (code, said) = g.sluice(&["wait", "main", "--worktree", &w]);
        assert_eq!(code, sluice::LANDED, "{said}");
        assert!(
            said.contains(&format!("landed as {}", &landing.0[..7])),
            "{said}"
        );
        assert!(!said.contains("closed without landing"), "{said}");
    });
}

/// `sluice wait main` follows a pull request this host took in; another
/// queue then lands it, and GitHub reads it closed, with no fetch of `main`
/// on this host since the wait began. The wait reads the closed request
/// against `main` as a round reads it, from its remote: it says landed as
/// the commit that landed it and exits 0, never closed without landing
/// (`a-wait-reports-its-own-submissions-end-and-never-anothers`).
#[test]
fn a_wait_beside_a_driver_reads_a_request_another_queue_landed_from_the_branch() {
    support::in_kit(|kit| {
        let g = OnGitHub::new(&kit, "");
        g.f.world.hold_runs(true);
        let w = g.session("beside", &[("b.txt", "x\n")]);
        g.submitted(&w, &["--no-wait"]);
        let pull = g.pull_from("unit/beside");
        assert_eq!(g.of(pull.number).len(), 1, "{:?}", g.subs());
        let landing = std::cell::RefCell::new(None);
        let pause = Then(Cell::new(0), |k| {
            if k == 2 {
                *landing.borrow_mut() =
                    Some(g.landed_elsewhere(pull.number, &Rev::new(pull.head.clone())));
            }
        });
        let (code, said) = g.sluice_pausing(
            &["wait", "main", "--worktree", &w, "--timeout", "60s"],
            &pause,
        );
        assert_eq!(code, sluice::LANDED, "{said}");
        let landing = landing.into_inner().expect("landed while the wait went");
        assert!(
            said.contains(&format!("landed as {}", &landing.0[..7])),
            "{said}"
        );
        assert!(!said.contains("closed without landing"), "{said}");
    });
}

/// The operator's withdrawal of a hand-opened pull request's submission
/// rests it on its head, open and ready: no work of it goes on, so a wait
/// on it exits 4 at once.
#[test]
fn a_wait_on_a_request_the_operator_withdrew_exits_withdrawn() {
    support::in_kit(|kit| {
        let g = OnGitHub::new(&kit, "");
        g.f.world.hold_runs(true);
        let (n, _) = g.by_hand_offered("unit/rested", &[("r.txt", Some("x\n"))]);
        g.step();
        let id = g.of(n)[0]["id"].as_u64().unwrap();
        let (code, said) = g.sluice(&["withdraw", &id.to_string()]);
        assert_eq!(code, 0, "{said}");
        let (code, out) = g.sluice(&["wait", &id.to_string(), "--timeout", "20s", "--json"]);
        assert_eq!(code, sluice::WITHDRAWN, "{out}");
        let doc: Value = serde_json::from_str(&out).unwrap();
        assert_eq!(doc["state"], "withdrawn", "{doc}");
        assert_eq!(doc["id"], id, "{doc}");
    });
}

/// A wait on a pull request's submission its own submit withdrew for a
/// new head follows the request to the submission of that head
/// (`a-wait-reports-its-own-submissions-end-and-never-anothers`), and
/// ends with its own submission landed by that one's landing, naming
/// it in `carried_by`.
#[test]
fn a_wait_follows_the_new_head_its_submit_withdrew_it_for() {
    support::in_kit(|kit| {
        let g = OnGitHub::new(&kit, "");
        g.f.world.hold_runs(true);
        let w = g.session("follow", &[("f.txt", "x\n")]);
        g.submitted(&w, &["--no-wait"]);
        let n = g.pull_from("unit/follow").number;
        let first = g.of(n)[0]["id"].as_u64().unwrap();
        let new = g.commit_in(&w, &[("more.txt", "more\n")]);
        g.submitted(&w, &["--no-wait"]);
        g.f.world.hold_runs(false);
        g.f.world.complete_all();
        let (code, out) = g.sluice(&["wait", &first.to_string(), "--timeout", "60s", "--json"]);
        assert_eq!(code, sluice::LANDED, "{out}");
        let doc: Value = serde_json::from_str(&out).unwrap();
        let subs = g.of(n);
        let second = subs
            .iter()
            .find(|x| x["head"] == new.0.as_str())
            .unwrap_or_else(|| panic!("{subs:?}"));
        assert_eq!(second["state"], "landed", "{second}");
        assert_eq!(doc["id"], first, "{doc}");
        assert_eq!(doc["state"], "landed", "{doc}");
        assert_eq!(doc["landed_elsewhere"], true, "{doc}");
        assert_eq!(doc["landed_as"], second["landed_as"], "{doc}");
        assert_eq!(
            doc["carried_by"],
            serde_json::json!({ "id": second["id"], "state": "landed" }),
            "{doc}"
        );
        assert_eq!(g.of(n)[0]["state"], "withdrawn");
    });
}

/// A pull request closed on the new head that carries a withdrawn
/// submission's work, before that head lands, ends the withdrawn
/// submission's wait withdrawn, exit 4, its own record naming the request
/// closed in `carried_by`
/// (`a-wait-reports-its-own-submissions-end-and-never-anothers`). What the
/// submit read of the request stays the wait's for a quarter of the host's
/// interval, here the whole test, and is read again once the request's
/// entry moved, since sluice asks the forge only what could have moved: the
/// closing that withdrew the new head decides the wait, never the submit's
/// read of the request open.
#[test]
fn a_wait_exits_withdrawn_when_the_request_carrying_its_work_closes() {
    support::in_kit(|kit| {
        let g = OnGitHub::unled(&kit, "", "");
        g.discovery(Duration::from_secs(3600));
        g.f.sluice().as_peer(peer("a")).step("main").unwrap();
        g.f.world.hold_runs(true);
        let w = g.session("follow-closed", &[("c.txt", "x\n")]);
        g.submitted(&w, &["--no-wait"]);
        let n = g.pull_from("unit/follow-closed").number;
        let first = g.of(n)[0]["id"].as_u64().unwrap();
        g.commit_in(&w, &[("more.txt", "more\n")]);
        g.submitted(&w, &["--no-wait"]);
        assert_eq!(g.of(n).len(), 2, "{:?}", g.of(n));
        g.gh().close(n).unwrap();
        g.interval_passes();
        let (code, out) = g.sluice(&["wait", &first.to_string(), "--timeout", "60s", "--json"]);
        assert_eq!(code, sluice::WITHDRAWN, "{out}");
        let doc: Value = serde_json::from_str(&out).unwrap();
        assert_eq!(doc["id"], first, "{doc}");
        assert_eq!(doc["state"], "withdrawn", "{doc}");
        assert_eq!(
            doc["carried_by"],
            serde_json::json!({ "pull_request": n, "state": "closed" }),
            "{out}"
        );
    });
}

// ---------------------------------------------------------------------------
// pull-request-status: what a request shows of its entry
// ---------------------------------------------------------------------------

impl OnGitHub {
    /// Submission `id`'s `delivery`, as `sluice status <id> --json` gives
    /// it; null where it has none.
    fn delivery(&self, id: &Value) -> Value {
        let (code, out) = self.sluice(&["status", &id.to_string(), "--json"]);
        assert_eq!(code, 0, "{out}");
        serde_json::from_str::<Value>(&out).unwrap()["delivery"].clone()
    }

    /// The hand-overs and confirmations of the outcome on `main` under
    /// `key`, as `sluice_local` holds them: each event's name, its way where
    /// it has one, and its reader as sluice prints it.
    fn store_acts(&self, key: &str) -> Vec<(String, String, String)> {
        self.f
            .world
            .store_events("local")
            .into_iter()
            .filter(|n| {
                n.event.args["key"].as_str().is_some_and(|k| {
                    sluice_core::deliveries::StoreKey::read(k)
                        .is_some_and(|k| k.branch == "main" && k.printed() == key)
                })
            })
            .filter(|n| n.event.name != "Delivery")
            .map(|n| {
                let reader = n.event.args["reader"].as_str().unwrap_or_default();
                (
                    n.event.name.clone(),
                    n.event.args["by"].as_str().unwrap_or_default().to_string(),
                    sluice_core::deliveries::StoreReader::read(reader)
                        .map_or_else(|| reader.to_string(), |r| r.work),
                )
            })
            .collect()
    }

    /// The log's lines of `event` naming submission `id`.
    fn logged(&self, event: &str, id: &Value) -> Vec<Value> {
        self.log()
            .into_iter()
            .filter(|l| l["event"] == event && l["id"] == *id)
            .collect()
    }

    /// How many times sluice's check on `head` was posted.
    fn posts_on(&self, head: &Rev) -> usize {
        let held = self.forge.held().unwrap();
        held.posts
            .iter()
            .filter(|(at, name, _)| *at == head.0 && name == "sluice")
            .count()
    }
}

/// A pull request held for its submitter says so: one a waiting submit
/// opened, blamed, is a draft whose check reads "waiting: the next submit",
/// naming the next submit from its branch and the ready mark; GitHub keeps
/// the check failed once it was, so what sluice sent is queued. Its one
/// comment names the failed check, links to the report, and says sluice
/// marked it a draft and what submits it again.
#[test]
fn a_submits_pull_request_sent_back_says_so() {
    support::in_kit(|kit| {
        let g = OnGitHub::new(&kit, "");
        let w = g.session("blamed", &[("broken", "x\n")]);
        let (code, said) = g.submit(&w, &[]);
        assert_eq!(code, sluice::FAILED, "{said}");
        let pull = g.pull_from("unit/blamed");
        assert!(pull.draft, "{pull:?}");
        assert_eq!(g.of_after(pull.number, 2).len(), 1, "{:?}", g.subs());
        let head = Rev::new(pull.head.clone());
        let (_, title, summary) = g.posted(&head).unwrap();
        assert_eq!(title, "waiting: the next submit");
        let held = g.forge.held().unwrap();
        let sent = held
            .posts
            .iter()
            .rfind(|(rev, name, _)| *rev == pull.head && name == "sluice")
            .unwrap();
        assert_eq!(
            (sent.2.status, sent.2.title.as_str()),
            (Status::Queued, "waiting: the next submit")
        );
        assert!(
            summary.contains(
                "The next `sluice submit main` from `unit/blamed` submits it again. So does \
                 marking it ready for review, by somebody who may push, or by anybody once \
                 somebody who may push approved it again."
            ),
            "{summary}"
        );
        let delivered: Vec<String> = g
            .comments(pull.number)
            .into_iter()
            .filter(|c| c.contains("told="))
            .collect();
        assert_eq!(delivered.len(), 1, "{delivered:?}");
        let c = &delivered[0];
        assert!(c.contains("`app:test` failed"), "{c}");
        assert!(c.contains("[sluice's report]("), "{c}");
        assert!(
            c.contains(
                "sluice marked it a draft. The next `sluice submit main` from `unit/blamed` submits it again. So does \
                 marking it ready for review, by somebody who may push, or by anybody once \
                 somebody who may push approved it again."
            ),
            "{c}"
        );
        assert!(!c.contains("Push a fix"), "{c}");
    });
}

/// Landed, merged by landing: the check is success and reads landed;
/// `main` is sluice's landing commit, whose second parent is the pull
/// request's head, and GitHub shows it merged. No sent-back comment is
/// left, only the report.
#[test]
fn landed_and_merged_by_landing() {
    support::in_kit(|kit| {
        let g = OnGitHub::new(&kit, "");
        let (n, head) = g.by_hand_offered("unit/lands", &[("l.txt", Some("l\n"))]);
        g.step_until("landed", |g| {
            g.of(n).first().is_some_and(|s| s["state"] == "landed")
        });
        let landed = g.f.world.tip("main");
        assert_eq!(g.f.world.parents(&landed).get(1), Some(&head));
        let (status, title, _) = g.posted(&head).unwrap();
        assert_eq!(status, Status::Success);
        assert!(title.starts_with("landed as "), "{title}");
        g.step();
        let pull = g.forge.held().unwrap().pulls[0].clone();
        assert!(!pull.open, "GitHub shows it merged");
        let comments = g.comments(n);
        assert!(
            comments.iter().all(|c| !c.contains("told=")),
            "{comments:?}"
        );
        assert!(g
            .report(n)
            .unwrap()
            .contains("## sluice: landed on main as "));
    });
}

/// A request's landing is posted, and a post that fails: the driver's post
/// of a request's outcome is a hand-over by `pull-request` to `pull/<n>`
/// that confirms on receipt, committed with the request's confirmation to
/// the store in one add, so a landing posted is done, the host's log
/// saying where it reached and who confirmed it, and no inbox in a worktree
/// on the request's head branch gives it; a blame whose post GitHub
/// refuses stays owed to the request with no hand-over
/// (`a-hand-over-confirms-nothing-by-itself`,
/// `an-outcome-is-owed-to-the-entrys-work-until-its-reader-confirms`,
/// `sluices-outcomes-are-events-of-its-store`).
#[test]
fn a_requests_post_confirms_its_outcome_on_receipt() {
    support::in_kit(|kit| {
        let g = OnGitHub::new(&kit, "");
        let (n, head) = g.by_hand_offered("unit/delivered", &[("t.txt", Some("t\n"))]);
        g.step_until("landed", |g| {
            g.of(n).first().is_some_and(|s| s["state"] == "landed")
        });
        let id = g.of(n)[0]["id"].clone();
        let key = format!("{id}:landed");
        let reader = format!("pull/{n}");
        g.step_until("posted", |g| !g.store_acts(&key).is_empty());
        let delivery = g.delivery(&id);
        assert_eq!(delivery["key"], key.as_str(), "{delivery}");
        assert_eq!(delivery["state"], "done", "{delivery}");
        let acts = g.store_acts(&key);
        let names: Vec<&str> = acts.iter().map(|(name, _, _)| name.as_str()).collect();
        assert_eq!(names, ["Handover", "Confirmation"], "{acts:?}");
        assert_eq!(
            (acts[0].1.as_str(), acts[0].2.as_str()),
            ("pull-request", reader.as_str())
        );
        assert_eq!(acts[1].2, reader);
        let said = g.f.world.said().join("\n");
        assert!(
            said.contains(&format!(
                "{key}: handed over by pull-request, reaching {reader}"
            )),
            "{said}"
        );
        assert!(
            said.contains(&format!("{key}: confirmed for {reader} by pull-request")),
            "{said}"
        );
        assert!(
            g.logged("handed", &id).is_empty(),
            "the branch's log holds none"
        );
        assert!(g.logged("confirmed", &id).is_empty());
        g.f.world.session("unit/delivered", "unit/delivered", &head);
        let (code, out) = g.sluice(&["inbox", "--worktree", "unit/delivered", "--json"]);
        assert_eq!(code, 0, "{out}");
        let doc: Value = serde_json::from_str(&out).unwrap();
        assert_eq!(doc, serde_json::json!({ "outcomes": [] }));

        let (m, _) = g.by_hand_offered("unit/broken", &[("broken", Some("x\n"))]);
        g.forge.refuse_posts(true);
        // Each step whose post GitHub refuses fails, as it says.
        let step = || {
            g.interval_passes();
            g.sluice(&["step", "main"])
        };
        for _ in 0..20 {
            if g.of(m).iter().any(|s| s["state"] == "failed") {
                break;
            }
            step();
        }
        for _ in 0..2 {
            step();
        }
        let id = g.of(m)[0]["id"].clone();
        assert_eq!(g.of(m)[0]["state"], "failed", "{:?}", g.subs());
        let delivery = g.delivery(&id);
        assert_eq!(
            delivery["reader"],
            format!("pull/{m}").as_str(),
            "{delivery}"
        );
        assert_eq!(delivery["state"], "owed", "{delivery}");
        assert_eq!(delivery["handed"], serde_json::json!([]), "{delivery}");
        let key = format!("{id}:failed");
        assert!(g.store_acts(&key).is_empty(), "{:?}", g.store_acts(&key));
    });
}

/// The queue a check's summary carries in its block, as a program reads it.
fn block(summary: &str) -> Value {
    let q = sluice::profiles::github::pulls::queue_of(summary)
        .unwrap_or_else(|| panic!("no queue block: {summary}"));
    serde_json::to_value(q).unwrap()
}

/// A submission's number on this host.
fn id_of(subs: &[Value]) -> u64 {
    subs.first()
        .and_then(|s| s["id"].as_u64())
        .unwrap_or_else(|| panic!("not taken in: {subs:?}"))
}

/// Queued behind another, a queued submission's block, waiting for a
/// review, and nothing in it changed: host `b` takes main's pull requests
/// in, one at a time. The check on the second request's head names `b`, its
/// submission there and the one ahead of it with its pull request, in its
/// words and its block; the check of one needing a review says it waits to
/// be taken in on `b`, and for what. Once the second round has posted the
/// first as under test and the forecast behind both, a round where neither
/// moved posts nothing on either, since sluice posts its check only when
/// what it says changes.
#[test]
fn the_check_names_its_host_and_queue() {
    support::in_kit(|kit| {
        let g = OnGitHub::unled(&kit, "reviews = 1", "parallel = 1\n");
        g.leads("b");
        g.f.world.hold_runs(true);
        let (a, a_head) = g.by_hand("unit/ahead", &[("a.txt", Some("a\n"))], false);
        let (b, b_head) = g.by_hand("unit/behind", &[("b.txt", Some("b\n"))], false);
        let (_, c_head) = g.by_hand("unit/unreviewed", &[("c.txt", Some("c\n"))], false);
        for (n, head) in [(a, &a_head), (b, &b_head)] {
            g.gh().review(n, "reviewer", "APPROVED", &head.0).unwrap();
        }
        g.step();
        let (ahead, behind) = (id_of(&g.of(a)), id_of(&g.of(b)));
        let (status, title, summary) = g.posted(&b_head).unwrap();
        assert_eq!(status, Status::Queued);
        assert_eq!(title, format!("queued behind #{a}"));
        assert!(
            summary.starts_with(&format!("Submission {behind} on b.\n\n")),
            "{summary}"
        );
        assert_eq!(
            block(&summary),
            serde_json::json!({
                "host": "b", "taken_in": true, "submission": behind, "state": "queued",
                "ahead": [{ "submission": ahead, "pull_request": a }], "waits_for": [],
            })
        );
        let (_, title, summary) = g.posted(&c_head).unwrap();
        assert_eq!(title, "waiting: needs 1 review");
        assert!(
            summary.starts_with("Waiting to be taken in on b.\n\n"),
            "{summary}"
        );
        assert_eq!(
            block(&summary),
            serde_json::json!({
                "host": "b", "taken_in": false, "submission": null, "state": null,
                "ahead": [], "waits_for": ["1 review"],
            })
        );
        g.step();
        let (on_b, on_c) = (g.posts_on(&b_head), g.posts_on(&c_head));
        g.step();
        assert_eq!(g.posts_on(&b_head), on_b, "{:?}", g.posted(&b_head));
        assert_eq!(g.posts_on(&c_head), on_c, "{:?}", g.posted(&c_head));
    });
}

/// The queue ahead moves: once the submission ahead lands, host `b` posts
/// the check of the one behind it again, the same submission with nothing
/// ahead of it.
#[test]
fn the_queue_block_moves_with_the_queue_ahead() {
    support::in_kit(|kit| {
        let g = OnGitHub::unled(&kit, "", "parallel = 1\n");
        g.leads("b");
        g.f.world.hold_runs(true);
        let (a, _) = g.by_hand_offered("unit/first", &[("f.txt", Some("f\n"))]);
        let (b, b_head) = g.by_hand_offered("unit/second", &[("s.txt", Some("s\n"))]);
        g.step();
        let (ahead, behind) = (id_of(&g.of(a)), id_of(&g.of(b)));
        let before = block(&g.posted(&b_head).unwrap().2);
        assert_eq!(
            before["ahead"],
            serde_json::json!([{ "submission": ahead, "pull_request": a }])
        );
        g.f.world.complete_all();
        g.step_until("the first landed", |g| {
            g.of(a).first().is_some_and(|s| s["state"] == "landed")
        });
        g.step();
        let (_, title, summary) = g.posted(&b_head).unwrap();
        assert!(
            title == "queued: next on main" || title == format!("testing main + #{b}"),
            "{title}"
        );
        assert!(
            summary.starts_with(&format!("Submission {behind} on b.\n\n")),
            "{summary}"
        );
        let after = block(&summary);
        assert_eq!(after["submission"], behind, "{after}");
        assert_eq!(after["ahead"], serde_json::json!([]), "{after}");
    });
}

/// Each submission ahead of it: the check's block and title name what is
/// ahead in the order host `b`'s rounds take its queue, not the order of
/// submission. With the first request under test, a planner gives the third
/// priority 5, and the second's check names it ahead; then the third lands
/// after the second, and the second's check names only the first again, the
/// third's both (`entries-are-ordered-by-priority-then-by-submission`).
#[test]
fn the_queue_block_follows_the_queues_order() {
    support::in_kit(|kit| {
        let g = OnGitHub::unled(&kit, "", "parallel = 1\n");
        g.leads("b");
        g.f.world.hold_runs(true);
        let (a, _) = g.by_hand_offered("unit/tested", &[("t.txt", Some("t\n"))]);
        let (b, b_head) = g.by_hand_offered("unit/second", &[("b.txt", Some("b\n"))]);
        let (c, c_head) = g.by_hand_offered("unit/third", &[("c.txt", Some("c\n"))]);
        g.step();
        let (first, second, third) = (id_of(&g.of(a)), id_of(&g.of(b)), id_of(&g.of(c)));
        let amend = |args: &[&str]| {
            let (code, said) = g.sluice(&[&["amend", &third.to_string()], args].concat());
            assert_eq!(code, 0, "{said}");
        };
        let shown = |head: &Rev| {
            let (_, title, summary) = g.posted(head).unwrap();
            (title, block(&summary)["ahead"].clone())
        };
        let entry = |submission: u64, n: u64| serde_json::json!({ "submission": submission, "pull_request": n });
        amend(&["--priority", "5"]);
        g.step();
        assert_eq!(
            shown(&b_head),
            (
                format!("queued behind #{a}, #{c}"),
                serde_json::json!([entry(first, a), entry(third, c)])
            )
        );
        assert_eq!(
            shown(&c_head),
            (
                format!("queued behind #{a}"),
                serde_json::json!([entry(first, a)])
            )
        );
        amend(&["--after", &second.to_string()]);
        g.step();
        assert_eq!(
            shown(&b_head),
            (
                format!("queued behind #{a}"),
                serde_json::json!([entry(first, a)])
            )
        );
        assert_eq!(
            shown(&c_head),
            (
                format!("queued behind #{a}, #{b}"),
                serde_json::json!([entry(first, a), entry(second, b)])
            )
        );
    });
}

// ---------------------------------------------------------------------------
// a submission's wait and its submit again
// ---------------------------------------------------------------------------

/// A pull request taken in, out of time: `sluice wait <branch>` follows its
/// submission, and ends with that submission's record, as `sluice wait
/// <id>` does.
#[test]
fn wait_follows_a_pull_requests_submission() {
    support::in_kit(|kit| {
        let g = OnGitHub::new(&kit, "");
        g.f.world.hold_runs(true);
        let w = g.session("taken", &[("t.txt", "x\n")]);
        let doc: Value = serde_json::from_str(&g.submitted(&w, &["--no-wait", "--json"])).unwrap();
        let id = doc["id"].as_u64().unwrap_or_else(|| panic!("{doc}"));
        let (code, out) = g.sluice(&[
            "wait",
            "main",
            "--worktree",
            &w,
            "--timeout",
            "2s",
            "--json",
        ]);
        assert_eq!(code, sluice::WAITING, "{out}");
        let record: Value = serde_json::from_str(&out).unwrap();
        assert_eq!(record["id"], id, "{record}");
        assert!(
            record["state"] == "queued" || record["state"] == "testing",
            "{record}"
        );
        assert!(record.get("pull_request").is_none(), "{record}");
    });
}

/// Taken in here, out of time: this host took the agent's pull request in
/// as submission `<id>`, under test. `sluice wait main --timeout 2s --json`
/// for the agent's worktree exits 5 with `<id>`'s record, which gains no
/// `wait`; in words it says `still waiting: sluice wait <id>`.
#[test]
fn a_wait_on_a_request_taken_in_here_out_of_time_prints_its_record() {
    support::in_kit(|kit| {
        let g = OnGitHub::new(&kit, "");
        g.f.world.hold_runs(true);
        let w = g.session("record", &[("r.txt", "x\n")]);
        let doc: Value = serde_json::from_str(&g.submitted(&w, &["--no-wait", "--json"])).unwrap();
        let id = doc["id"].as_u64().unwrap_or_else(|| panic!("{doc}"));
        let wait = |rest: &[&str]| {
            g.sluice(
                &[
                    &["wait", "main", "--worktree", &w, "--timeout", "2s"][..],
                    rest,
                ]
                .concat(),
            )
        };
        let (code, out) = wait(&["--json"]);
        assert_eq!(code, sluice::WAITING, "{out}");
        let record: Value = serde_json::from_str(&out).unwrap();
        assert_eq!(record["id"], id, "{record}");
        assert!(
            record["state"] == "queued" || record["state"] == "testing",
            "{record}"
        );
        assert!(record.get("wait").is_none(), "{record}");
        let (code, out) = wait(&[]);
        assert_eq!(code, sluice::WAITING, "{out}");
        let last = out.lines().rfind(|l| !l.trim().is_empty());
        assert_eq!(
            last,
            Some(format!("still waiting: sluice wait {id}").as_str()),
            "{out}"
        );
    });
}

/// Into another branch, and a branch that takes no pull requests: pull
/// request `#n` is into `bolt/x`, which takes none. `sluice wait main
/// --pull-request <n> --json` prints the not-found document, `no pull
/// request #<n> into main`, and `sluice wait bolt/x --pull-request
/// <n>` says `no pull request #<n> into bolt/x`; each exits 1 and
/// follows nothing (`a-pull-requests-wait-is-named-by-its-number`).
#[test]
fn a_wait_by_pull_request_into_another_branch_is_not_found() {
    support::in_kit(|kit| {
        let g = OnGitHub::with_bolt(&kit);
        let head = g.branch(&[("x.txt", Some("x\n"))]);
        let n = g
            .gh()
            .open_by("person", "bolt/x", "unit/into-bolt", &head.0, false, None)
            .unwrap();
        let number = n.to_string();
        let (code, out) = g.sluice(&["wait", "main", "--pull-request", &number, "--json"]);
        assert_eq!(code, sluice::FAILED, "{out}");
        let doc: Value = serde_json::from_str(&out).unwrap();
        assert_eq!(doc["error"]["kind"], "not_found", "{doc}");
        assert_eq!(
            doc["error"]["message"],
            format!("no pull request #{n} into main").as_str(),
            "{doc}"
        );
        let (code, out) = g.sluice(&["wait", "bolt/x", "--pull-request", &number]);
        assert_eq!(code, sluice::FAILED, "{out}");
        assert_eq!(out, format!("no pull request #{n} into bolt/x\n"));
        assert!(g.subs().is_empty(), "{:?}", g.subs());
    });
}

/// Taken in here, out of time, by its number: this host took the agent's
/// pull request in as submission `<id>`, under test, and `sluice wait
/// main --pull-request <n> --timeout 2s --json` from no worktree exits 5
/// with `<id>`'s record, as `sluice wait <id> --timeout 2s --json`
/// prints it (`a-pull-requests-wait-is-named-by-its-number`).
#[test]
fn a_wait_by_pull_request_taken_in_here_prints_its_record() {
    support::in_kit(|kit| {
        let g = OnGitHub::new(&kit, "");
        g.f.world.hold_runs(true);
        let w = g.session("here", &[("h.txt", "x\n")]);
        let doc: Value = serde_json::from_str(&g.submitted(&w, &["--no-wait", "--json"])).unwrap();
        let id = doc["id"].as_u64().unwrap_or_else(|| panic!("{doc}"));
        let n = doc["pull_request"]
            .as_u64()
            .unwrap_or_else(|| panic!("{doc}"));
        g.step();
        let wait = |target: &str, rest: &[&str]| {
            let (code, out) =
                g.sluice(&[&["wait", target, "--timeout", "2s", "--json"][..], rest].concat());
            assert_eq!(code, sluice::WAITING, "{out}");
            serde_json::from_str::<Value>(&out).unwrap()
        };
        let record = wait("main", &["--pull-request", &n.to_string()]);
        assert_eq!(record["id"], id, "{record}");
        assert_eq!(record["state"], "testing", "{record}");
        assert!(record.get("wait").is_none(), "{record}");
        let by_id = wait(&id.to_string(), &[]);
        assert_eq!(record, by_id);
    });
}

/// Another worktree's pull request: worktree `unit/a` opened one pull
/// request and `unit/b` another, this host took both in, and GitHub refuses
/// every post of their outcomes, so neither is confirmed on the request.
/// `sluice wait main --pull-request <a's>` for `unit/b` reports `unit/a`'s
/// submission landed, never `unit/b`'s, and hands it over to no one;
/// `sluice inbox` in `unit/a` then hands that landing over
/// (`an-outcome-is-owed-to-the-entrys-work-until-its-reader-confirms`).
#[test]
fn a_wait_by_another_worktrees_pull_request_hands_nothing_over() {
    support::in_kit(|kit| {
        let g = OnGitHub::new(&kit, "");
        g.f.world.hold_runs(true);
        let submitted = |name: &str| {
            let w = g.session(name, &[(&format!("{name}.txt"), "x\n")]);
            let doc: Value =
                serde_json::from_str(&g.submitted(&w, &["--no-wait", "--json"])).unwrap();
            let id = doc["id"].as_u64().unwrap_or_else(|| panic!("{doc}"));
            (w, id, doc["pull_request"].clone())
        };
        let (a, a_id, a_n) = submitted("a");
        let (b, b_id, _) = submitted("b");
        g.forge.refuse_posts(true);
        g.f.world.hold_runs(false);
        g.f.world.complete_all();
        let (code, out) = g.sluice(&[
            "wait",
            "main",
            "--worktree",
            &b,
            "--pull-request",
            &a_n.to_string(),
            "--timeout",
            "1m",
            "--json",
        ]);
        assert_eq!(code, sluice::LANDED, "{out}");
        let record: Value = serde_json::from_str(&out).unwrap();
        assert_eq!(record["id"], a_id, "{record}");
        assert_ne!(record["id"], b_id, "{record}");
        assert_eq!(record["state"], "landed", "{record}");
        let id = Value::from(a_id);
        assert_eq!(g.delivery(&id)["state"], "owed", "{}", g.delivery(&id));
        assert_eq!(g.delivery(&id)["handed"], serde_json::json!([]));
        let (code, out) = g.sluice(&["inbox", "--worktree", &a, "--json"]);
        assert_eq!(code, 0, "{out}");
        let doc: Value = serde_json::from_str(&out).unwrap();
        let outcomes = doc["outcomes"]
            .as_array()
            .unwrap_or_else(|| panic!("{doc}"));
        assert_eq!(outcomes.len(), 1, "{doc}");
        assert_eq!(outcomes[0]["id"], a_id, "{doc}");
        assert_eq!(outcomes[0]["state"], "landed", "{doc}");
    });
}

/// A waiting submit whose pull request's submission lands, and whose round
/// then fails to release the combination's checkout, says the failed try,
/// reports it landed and exits 0: the round went on, so nothing failed
/// after the landing (`a-landing-stands-once-the-branch-holds-its-work`).
#[test]
fn a_landing_stands_when_its_release_then_fails() {
    support::in_kit(|kit| {
        let g = OnGitHub::new(&kit, "");
        let w = g.session("release", &[("r.txt", "r\n")]);
        g.f.world.fail_next_release();
        let (code, said) = g.submit(&w, &[]);
        assert_eq!(code, sluice::LANDED, "{said}");
        let n = g.pull_from("unit/release").number;
        assert!(said.contains(&format!("testing main + #{n} ·")), "{said}");
        let main = g.f.world.tip("main");
        assert!(
            said.lines()
                .any(|l| l.starts_with("could not release sluice/try/main/")),
            "{said}"
        );
        assert!(
            said.ends_with(&format!("passed · landed as {}\n", &main.0[..7])),
            "{said}"
        );
        assert!(!said.contains("sluice: after the landing: "), "{said}");
    });
}

/// Blamed, then submitted again on the same head: the submit marks the pull
/// request ready for review, intake takes the same head, and its checks run
/// again; the submit follows that test to its outcome, names who fixes it,
/// and the request is held for the next submit again.
#[test]
fn blamed_then_submitted_again_on_the_same_head() {
    support::in_kit(|kit| {
        let g = OnGitHub::new(&kit, "");
        let w = g.session("again", &[("broken", "x\n")]);
        let (code, said) = g.submit(&w, &[]);
        assert_eq!(code, sluice::FAILED, "{said}");
        let pull = g.pull_from("unit/again");
        let n = pull.number;
        assert!(pull.draft, "{pull:?}");
        let (code, said) = g.submit(&w, &[]);
        assert_eq!(code, sluice::FAILED, "{said}");
        assert!(
            said.contains(&format!("updated #{n}")) && said.contains("marked ready for review"),
            "{said}"
        );
        assert!(!said.contains("nothing was queued or run again"), "{said}");
        assert!(said.contains(&format!("testing main + #{n} ·")), "{said}");
        assert!(said.contains("failed: app:test"), "{said}");
        assert!(
            said.lines().last().is_some_and(
                |l| l == "the agent working in unit/again fixes it there and submits again"
            ),
            "{said}"
        );
        let subs = g.of(n);
        assert_eq!(subs.len(), 2, "{subs:?}");
        assert_eq!(subs[1]["head"], pull.head.as_str());
        assert_eq!(subs[1]["state"], "failed", "{subs:?}");
        assert!(g.pull_from("unit/again").draft);
        assert_eq!(g.of_after(n, 2).len(), 2, "{:?}", g.subs());
    });
}

/// Timed out, then submitted again on the same head: the advice to submit
/// the same head again is one sluice takes, never "nothing was queued or
/// run again".
#[test]
fn timed_out_then_submitted_again_on_the_same_head() {
    support::in_kit(|kit| {
        let g = OnGitHub::timed(&kit, "2s");
        g.f.world.hangs("app:test");
        let w = g.session("slowly", &[("s.txt", "x\n")]);
        let (code, said) = g.submit(&w, &[]);
        assert_eq!(code, sluice::FAILED, "{said}");
        assert!(
            said.contains(
                "if the host was slow, the agent working in unit/slowly submits the same head again"
            ),
            "{said}"
        );
        assert!(!said.contains("draft"), "{said}");
        let n = g.pull_from("unit/slowly").number;
        let (code, said) = g.submit(&w, &[]);
        assert_eq!(code, sluice::FAILED, "{said}");
        assert!(!said.contains("nothing was queued or run again"), "{said}");
        assert!(said.contains(&format!("testing main + #{n} ·")), "{said}");
        assert!(said.contains("timed out"), "{said}");
        let subs = g.of(n);
        assert_eq!(subs.len(), 2, "{subs:?}");
        assert_eq!(subs[1]["result"], "timed out", "{subs:?}");
    });
}

/// A submit on a queued pull request replaces its submission: the submit
/// withdraws the old head's submission itself, and the new head is taken
/// with no draft and no hold.
#[test]
fn a_new_head_submitted_while_queued() {
    support::in_kit(|kit| {
        let g = OnGitHub::new(&kit, "");
        g.f.world.hold_runs(true);
        let w = g.session("replaced", &[("r.txt", "x\n")]);
        g.submitted(&w, &["--no-wait"]);
        let n = g.pull_from("unit/replaced").number;
        let first = g.of(n);
        assert_eq!(first.len(), 1, "{first:?}");
        let new = g.commit_in(&w, &[("more.txt", "more\n")]);
        let said = g.submitted(&w, &["--no-wait"]);
        assert!(
            said.contains(&format!("withdrew its submission {}", first[0]["id"])),
            "{said}"
        );
        let pull = g.pull_from("unit/replaced");
        assert!(!pull.draft && pull.head == new.0, "{pull:?}");
        let subs = g.of_after(n, 1);
        assert_eq!(subs.len(), 2, "{subs:?}");
        assert_eq!(subs[0]["state"], "withdrawn");
        assert_eq!(subs[0]["withdrawn"]["by"], "unit/replaced");
        assert_eq!(subs[1]["head"], new.0.as_str());
        assert_ne!(subs[1]["state"], "withdrawn", "{subs:?}");
        assert_ne!(
            g.posted(&new).map(|p| p.1),
            Some("waiting: the next submit".into())
        );
    });
}

/// `sub`'s priority, as the records hold it.
fn priority_of(sub: &Value) -> i64 {
    sub["priority"].as_i64().unwrap()
}

/// An urgent fix sent after a bolt, both by pull requests, on host `a`
/// while host `b` takes main's requests in: `b` queues each at the
/// priority its submit named, and the fix alone is the first combination
/// tested, the bolt queued behind it
/// (`entries-are-ordered-by-priority-then-by-submission`).
#[test]
fn an_urgent_fix_sent_after_a_bolt_is_tested_first() {
    support::in_kit(|kit| {
        let g = OnGitHub::unled(&kit, "", "parallel = 1\n");
        g.leads("b");
        g.f.world.hold_runs(true);
        g.be("a");
        let bolt = g.session("bolt", &[("bolt.txt", "x\n")]);
        let fix = g.session("fix", &[("fix.txt", "x\n")]);
        g.submitted(&bolt, &["--no-wait"]);
        g.submitted(&fix, &["--no-wait", "--priority", "5"]);
        let of = |name: &str| g.of(g.pull_of(name).number);
        assert!(of("bolt").is_empty() && of("fix").is_empty());
        g.be("b");
        g.step();
        let (bolt, fix) = (of("bolt").remove(0), of("fix").remove(0));
        assert_eq!((priority_of(&bolt), priority_of(&fix)), (0, 5));
        let id = |s: &Value| s["id"].as_u64().unwrap();
        assert!(id(&bolt) < id(&fix), "the bolt was sent first");
        let snap = g.f.sluice().seams().state.read("main").unwrap();
        let doc = sluice_core::line::Line::load("main", snap).unwrap().doc;
        assert_eq!(doc.candidates[0].submissions, [id(&fix)]);
        assert_eq!(
            (&fix["state"], &bolt["state"]),
            (&"testing".into(), &"queued".into())
        );
    });
}

/// A pull request a person opened by hand names no priority, and is queued
/// at 0; so is one whose submit named none.
#[test]
fn a_request_naming_no_priority_is_queued_at_0() {
    support::in_kit(|kit| {
        let g = OnGitHub::new(&kit, "");
        g.f.world.hold_runs(true);
        let (n, _) = g.by_hand_offered("unit/hand", &[("h.txt", Some("h\n"))]);
        g.step();
        assert_eq!(priority_of(&g.of(n)[0]), 0);
        let w = g.session("plain", &[("p.txt", "p\n")]);
        g.submitted(&w, &["--no-wait"]);
        let pull = g.pull_of("plain");
        assert_eq!(priority_of(&g.of(pull.number)[0]), 0);
        assert!(!pull.body.contains("priority="), "{}", pull.body);
    });
}

/// A group submit's priority is each of its submissions', where the act
/// takes the group itself, and where a round takes it later, once a
/// review it was refused for is given.
#[test]
fn a_groups_requests_keep_its_priority() {
    support::in_kit(|kit| {
        let g = OnGitHub::new(&kit, "");
        g.f.world.hold_runs(true);
        let names = ["p1", "p2"];
        let args = ["--no-wait", "--priority", "5"];
        let (code, said) = g.submit_group(&g.sessions(&names), &args);
        assert_eq!(code, 0, "{said}");
        for n in names {
            assert_eq!(priority_of(&g.of(g.pull_of(n).number)[0]), 5);
        }
    });
    support::in_kit(|kit| {
        let g = OnGitHub::new(&kit, "reviews = 1");
        g.f.world.hold_runs(true);
        let names = ["p1", "p2"];
        let args = ["--no-wait", "--priority", "5"];
        let (code, said) = g.submit_group(&g.sessions(&names), &args);
        assert_eq!(code, 2, "{said}");
        let ns = names.map(|n| g.pull_of(n).number);
        for n in ns {
            assert!(g.of(n).is_empty());
            g.approve(n);
            g.gh().set_draft(n, false).unwrap();
        }
        g.step();
        for n in ns {
            assert_eq!(priority_of(&g.of(n)[0]), 5);
        }
    });
}

/// A pull request queued at 0 and submitted again at the same head with a
/// priority: the submit withdraws the submission at 0, and the request is
/// queued again at the priority named, as a submission without a pull
/// request is.
#[test]
fn a_queued_request_submitted_at_another_priority_takes_it() {
    support::in_kit(|kit| {
        let g = OnGitHub::new(&kit, "");
        g.f.world.hold_runs(true);
        let w = g.session("urgent", &[("u.txt", "u\n")]);
        g.submitted(&w, &["--no-wait"]);
        g.submitted(&w, &["--no-wait", "--priority", "5"]);
        let pull = g.pull_of("urgent");
        assert!(!pull.draft, "{pull:?}");
        let subs = g.of_after(pull.number, 1);
        assert_eq!(subs.len(), 2, "{subs:?}");
        assert_eq!(subs[0]["state"], "withdrawn");
        assert_ne!(subs[1]["state"], "withdrawn");
        assert_eq!(subs[0]["head"], subs[1]["head"]);
        assert_eq!(priority_of(&subs[1]), 5);
    });
}

/// Submitted by the operator's ops: an agent's pull request, sent back, is
/// submitted from a worktree on the same branch with ops's fix and ops as
/// its agent. It is ready for review at the head pushed, names ops as its
/// agent, and lands.
#[test]
fn submitted_by_the_operators_ops() {
    support::in_kit(|kit| {
        let g = OnGitHub::new(&kit, "");
        let w = g.session("unit-1", &[("broken", "x\n")]);
        let (code, said) = g.submit(&w, &[]);
        assert_eq!(code, sluice::FAILED, "{said}");
        let n = g.pull_from("unit/unit-1").number;
        assert!(g.pull_from("unit/unit-1").draft);
        let at = g.f.seams().driver.session(&w).unwrap().head;
        let fixed = g.f.world.work_saying(&at, &[("broken", None)], "ops's fix");
        g.f.world.session(&w, "madswan-ops", &fixed);
        let said = g.submitted(&w, &["--no-wait"]);
        assert!(said.contains("marked ready for review"), "{said}");
        let pull = g.pull_from("unit/unit-1");
        assert!(!pull.draft && pull.head == fixed.0, "{pull:?}");
        assert!(
            pull.body.contains("<!-- sluice: agent=madswan-ops -->")
                && !pull.body.contains("agent=unit/unit-1"),
            "{}",
            pull.body
        );
        g.step_until("landed", |g| g.of(n).iter().any(|s| s["state"] == "landed"));
        let subs = g.of(n);
        let landed = subs.iter().find(|s| s["state"] == "landed").unwrap();
        assert_eq!(landed["from"]["agent"], "madswan-ops", "{subs:?}");
        assert_eq!(landed["head"], fixed.0.as_str());
    });
}

impl OnGitHub {
    /// The request from `unit/first`, changing `plan.py`, landed,
    /// so a request made off `main` before it that changes
    /// `plan.py` too conflicts.
    fn s56_land_first(&self) {
        let (first, head) = self.by_hand("unit/first", &[("plan.py", Some("first\n"))], false);
        self.gh()
            .review(first, "reviewer", "APPROVED", &head.0)
            .unwrap();
        self.step_until("the first landed", |g| {
            g.of(first).iter().any(|s| s["state"] == "landed")
        });
    }

    /// A fix of pull request `n`'s branch onto `main`: a merge keeping the
    /// branch's files, which merges onto `main` without conflict, pushed to
    /// GitHub. Returns the new head.
    fn s56_fix_onto_main(&self, n: u64) -> Rev {
        let pull = self.forge.pull(&repo(), n).unwrap().unwrap();
        let fixed = self.f.world.merge_ours(
            &Rev::new(pull.head),
            &self.f.world.tip("main"),
            "Fix onto main",
        );
        self.gh().pushed(&pull.head_ref, &fixed.0).unwrap();
        fixed
    }
}

/// An agent's pull request, refused for a conflict, waits for its
/// submitter. A fix pushed to its branch, standing for one another
/// submission landed there, moves its head; over several rounds it is a
/// draft, and nothing is submitted or landed in the agent's name, though
/// its review holds. The agent's next submit marks it ready at the new
/// head, and it lands
/// (`sluice-submits-in-a-submitters-name-only-on-that-submitters-act`).
#[test]
fn s56_a_refused_request_waits_for_its_submitter() {
    support::in_kit(|kit| {
        let g = OnGitHub::new(&kit, "reviews = 1");
        let w = g.session("s56", &[("plan.py", "agent\n")]);
        g.s56_land_first();
        g.submitted(&w, &["--no-wait"]);
        let pull = g.pull_from("unit/s56");
        let n = pull.number;
        g.gh()
            .review(n, "reviewer", "APPROVED", &pull.head)
            .unwrap();
        g.step_until("conflict", |g| {
            g.of(n).iter().any(|s| s["state"] == "conflict")
        });
        let main = g.f.world.tip("main");
        let fixed = g.s56_fix_onto_main(n);
        g.f.world.session(&w, &w, &fixed);
        g.gh().review(n, "reviewer", "APPROVED", &fixed.0).unwrap();
        let subs = g.of_after(n, 3);
        assert_eq!(subs.len(), 1, "nothing submitted in its name: {subs:?}");
        assert_eq!(subs[0]["state"], "conflict");
        let pull = g.pull_from("unit/s56");
        assert!(pull.draft && pull.head == fixed.0, "{pull:?}");
        assert_eq!(g.f.world.tip("main"), main, "nothing landed in its name");
        assert_eq!(g.posted(&fixed).unwrap().1, "waiting: the next submit");
        let (code, said) = g.submit(&w, &[]);
        assert_eq!(code, sluice::LANDED, "{said}");
        assert!(said.contains("marked ready for review"), "{said}");
        assert!(said.contains("landed as"), "{said}");
        let subs = g.of(n);
        assert_eq!(subs.len(), 2, "{subs:?}");
        assert_eq!(subs[1]["head"], fixed.0.as_str());
        assert_eq!(subs[1]["state"], "landed");
        assert_eq!(subs[1]["from"]["agent"], "unit/s56");
    });
}

/// A pull request opened by hand, refused for a conflict, whose head
/// moves as an agent's would, is submitted again once its review holds on
/// the new head.
#[test]
fn s56_a_refused_request_opened_by_hand_is_taken_again_once_reviewed() {
    support::in_kit(|kit| {
        let g = OnGitHub::new(&kit, "reviews = 1");
        let (hand, hand_head) = g.by_hand("unit/hand", &[("plan.py", Some("hand\n"))], false);
        g.s56_land_first();
        g.gh()
            .review(hand, "reviewer", "APPROVED", &hand_head.0)
            .unwrap();
        g.step_until("the hand-opened conflict", |g| {
            g.of(hand).iter().any(|s| s["state"] == "conflict")
        });
        let moved = g.s56_fix_onto_main(hand);
        let subs = g.of_after(hand, 2);
        assert_eq!(subs.len(), 1, "waits for its review: {subs:?}");
        assert!(!g.pull_from("unit/hand").draft);
        assert_eq!(g.posted(&moved).unwrap().1, "waiting: needs 1 review");
        g.gh()
            .review(hand, "reviewer", "APPROVED", &moved.0)
            .unwrap();
        g.step_until("the hand-opened landed", |g| {
            g.of(hand)
                .iter()
                .any(|s| s["state"] == "landed" && s["head"] == moved.0.as_str())
        });
    });
}

/// A pull request opened by hand and withdrawn by the operator rests, its
/// review holding, until its author pushes a new head.
#[test]
fn s56_a_request_the_operator_withdrew_waits_for_a_new_head() {
    support::in_kit(|kit| {
        let g = OnGitHub::new(&kit, "reviews = 1");
        g.f.world.hold_runs(true);
        let (rest, rest_head) = g.by_hand("unit/rest", &[("r.txt", Some("x\n"))], false);
        g.gh()
            .review(rest, "reviewer", "APPROVED", &rest_head.0)
            .unwrap();
        g.step_until("the withdrawn one submitted", |g| !g.of(rest).is_empty());
        let id = g.of(rest)[0]["id"].as_u64().unwrap().to_string();
        let (code, said) = g.sluice(&["withdraw", &id, "--as", "operator"]);
        assert_eq!(code, 0, "{said}");
        let subs = g.of_after(rest, 3);
        assert_eq!(subs.len(), 1, "never submitted again: {subs:?}");
        assert_eq!(subs[0]["state"], "withdrawn");
        assert_eq!(
            g.posted(&rest_head).unwrap().1,
            "waiting: withdrawn by the operator"
        );
        let pushed = g.push_more(rest, "rest.txt");
        g.gh()
            .review(rest, "reviewer", "APPROVED", &pushed.0)
            .unwrap();
        g.step_until("the withdrawn one submitted again", |g| {
            g.of(rest).iter().any(|s| s["head"] == pushed.0.as_str())
        });
    });
}

// ---------------------------------------------------------------------------
// the forge's reads: the open pull requests asked for at the host's
// interval, a pull request read again only once it moved, and posted
// on only when what sluice says changed. The fakes' clock moves a
// second at each read, so a run of passes takes a span the test cannot
// set; an interval of an hour stands for the host's minute, which
// those passes fall within.
// ---------------------------------------------------------------------------

/// An hour: an interval no run of passes in a test reaches.
const HOUR: Duration = Duration::from_secs(3600);

impl OnGitHub {
    /// Two rounds of `main`: the first writes the branch's records, which
    /// the second's asking reads as a move; after them nothing on the host
    /// moves.
    fn settle(&self) {
        self.step();
        self.step();
    }

    /// `sluice run --rounds <rounds>` on this host: its host process's
    /// passes.
    fn passes(&self, rounds: usize) {
        let (code, out) = self.sluice(&["run", "--rounds", &rounds.to_string()]);
        assert_eq!(code, 0, "{out}");
    }

    /// `sluice step main` on this host, the clock moved on by nothing.
    fn steps(&self) {
        let (code, out) = self.sluice(&["step", "main"]);
        assert_eq!(code, 0, "{out}");
    }

    /// How many times what pull request `n` at `head` is beside its list
    /// entry was read alone: its reviews, other systems' checks on its
    /// head, its ready marks and its comments.
    fn beside_reads(&self, n: u64, head: &Rev) -> usize {
        [
            format!("reviews/{n}"),
            format!("checks/{head}"),
            format!("timeline/{n}"),
            format!("comments/{n}"),
        ]
        .iter()
        .map(|w| self.calls(w))
        .sum()
    }
}

/// Nothing moved, and a restart asks nothing new: twenty passes within the
/// interval ask for main's open pull requests once, and steps of a process
/// started again then ask nothing; the one waiting for a review is read
/// again only at that asking, by the one query.
#[test]
fn nothing_moved_asks_once_a_minute() {
    support::in_kit(|kit| {
        let g = OnGitHub::new(&kit, "reviews = 1");
        g.discovery(HOUR);
        let (n, head) = g.by_hand("unit/review", &[("r.txt", Some("r\n"))], false);
        g.settle();
        g.interval_passes();
        let (lists, beside, queries) = (
            g.calls("list"),
            g.beside_reads(n, &head),
            g.calls("query/main"),
        );
        g.passes(20);
        assert_eq!(g.calls("list"), lists + 1);
        assert_eq!(
            g.calls("query/main"),
            queries + 1,
            "its reviews, at the asking"
        );
        assert_eq!(g.beside_reads(n, &head), beside, "nothing read alone");
        assert_eq!(g.posted(&head).unwrap().1, "waiting: needs 1 review");
        let posts = g.posts();
        g.restart();
        for _ in 0..3 {
            g.steps();
        }
        assert_eq!(
            g.calls("list"),
            lists + 1,
            "a restart asks nothing within the interval"
        );
        assert_eq!(g.calls("query/main"), queries + 1);
        assert_eq!(g.beside_reads(n, &head), beside);
        assert_eq!(g.posts(), posts);
    });
}

/// Three branches, one list: main and two bolts take pull requests. Twenty
/// passes within the interval, with nothing on the host moving, ask GitHub
/// for the repository's open pull requests once, in one list that serves
/// all three branches
/// (`one-forge-read-per-repository-per-interval@b3b6757cea2d`).
#[test]
fn a_repositorys_branches_share_one_list_each_interval() {
    support::in_kit(|kit| {
        let g = OnGitHub::built(
            &kit,
            "",
            "",
            "1h",
            "\n[branches.\"bolt/*\"]\nrequire = [\"#gate\"]\ntrust = [\"a\", \"b\"]\n\
             remote = \"origin\"\n\n[branches.\"bolt/*\".pull_requests]\n",
        );
        g.discovery(HOUR);
        for bolt in ["bolt/x", "bolt/y"] {
            g.f.world.set_branch(bolt, &g.f.world.tip("main"));
            g.f.world.on_remote(bolt);
        }
        for branch in ["main", "bolt/x", "bolt/y"] {
            g.f.sluice().as_peer(peer("a")).step(branch).unwrap();
        }
        g.passes(2);
        g.interval_passes();
        let lists = g.calls("list");
        g.passes(20);
        assert_eq!(g.calls("list"), lists + 1);
    });
}

/// The host sets the interval: forty passes within the host's interval ask
/// once; the next pass, the interval on, asks again. The interval's setting
/// is `instance.rs`'s
/// `the_host_sets_the_discovery_interval_ten_seconds_at_least`.
#[test]
fn the_host_sets_the_interval() {
    support::in_kit(|kit| {
        let g = OnGitHub::new(&kit, "reviews = 1");
        g.discovery(2 * HOUR);
        g.by_hand("unit/slowly", &[("s.txt", Some("s\n"))], false);
        let lists = g.calls("list");
        g.passes(40);
        assert_eq!(g.calls("list"), lists + 1);
        g.f.world.advance(chrono::Duration::hours(2));
        g.passes(1);
        assert_eq!(g.calls("list"), lists + 2, "asked again, the interval on");
    });
}

/// A submit on the host asks at once: seconds after main's last asking, a
/// submit that does not wait opens a pull request, and its own pass asks
/// for main's pull requests and takes it in.
#[test]
fn a_submit_on_the_host_asks_at_once() {
    support::in_kit(|kit| {
        let g = OnGitHub::new(&kit, "");
        g.discovery(HOUR);
        g.f.world.hold_runs(true);
        g.step();
        let asked = g.calls("list");
        let w = g.session("prompt", &[("p.txt", "p\n")]);
        let said = g.submitted(&w, &["--no-wait"]);
        let n = g.pull_from("unit/prompt").number;
        assert!(said.contains(&format!("from #{n}")), "taken in: {said}");
        assert_eq!(g.of(n).len(), 1, "{:?}", g.subs());
        assert_eq!(
            g.calls("list"),
            asked + 2,
            "the open's own list and the pass's"
        );
    });
}

/// A landing asks at once: the pass after a round lands a submission
/// asks for main's pull requests, and once nothing moves again the
/// next asks nothing.
#[test]
fn a_landing_asks_at_once() {
    support::in_kit(|kit| {
        let g = OnGitHub::new(&kit, "");
        g.discovery(HOUR);
        let (n, _) = g.by_hand_offered("unit/lands", &[("l.txt", Some("l\n"))]);
        g.interval_passes();
        for _ in 0..20 {
            if g.of(n).first().is_some_and(|s| s["state"] == "landed") {
                break;
            }
            g.steps();
        }
        assert_eq!(g.of(n)[0]["state"], "landed", "{:?}", g.subs());
        let asked = g.calls("list");
        g.steps();
        assert_eq!(g.calls("list"), asked + 1, "the landing asks");
        g.steps();
        assert_eq!(g.calls("list"), asked + 1, "then nothing moved");
    });
}

/// A waiting pull request that stands, with nothing new to say: a pull
/// request taken into the queue, asked for three times more with nothing
/// moved, has nothing beside its list entry read again, and its check is
/// neither read back nor posted again.
#[test]
fn a_queued_pull_request_that_stands_is_read_by_the_list_alone() {
    support::in_kit(|kit| {
        let g = OnGitHub::new(&kit, "reviews = 1");
        g.discovery(HOUR);
        g.f.world.hold_runs(true);
        let w = g.session("stands", &[("s.txt", "x\n")]);
        g.submitted(&w, &["--no-wait"]);
        let pull = g.pull_from("unit/stands");
        let n = pull.number;
        let head = Rev::new(pull.head.clone());
        g.gh()
            .review(n, "reviewer", "APPROVED", &pull.head)
            .unwrap();
        let status = |g: &OnGitHub| {
            g.interval_passes();
            g.submitted(&w, &["--status"])
        };
        let said = status(&g);
        assert_eq!(g.of(n).len(), 1, "taken in: {said}");
        assert!(said.starts_with("queued"), "{said}");
        let (lists, beside) = (g.calls("list"), g.beside_reads(n, &head));
        let (read_back, posts) = (g.calls(&format!("posted/{head}")), g.posts());
        for _ in 0..3 {
            let said = status(&g);
            assert!(said.starts_with("queued"), "{said}");
        }
        assert_eq!(
            g.calls("list"),
            lists + 6,
            "each finds it in the list, and asks"
        );
        assert_eq!(g.beside_reads(n, &head), beside, "nothing beside the list");
        assert_eq!(
            g.calls(&format!("posted/{head}")),
            read_back,
            "its check not read back"
        );
        assert_eq!(g.posts(), posts, "nor posted again");
    });
}

/// The state moves: the pull request's submission goes from queued to
/// testing, and its check is posted once, saying testing, with no read of
/// GitHub's copy first.
#[test]
fn the_state_moves_and_is_posted_unread() {
    support::in_kit(|kit| {
        let g = OnGitHub::new(&kit, "");
        g.discovery(HOUR);
        g.f.world.hold_runs(true);
        let (n, head) = g.by_hand_offered("unit/moves", &[("m.txt", Some("m\n"))]);
        g.interval_passes();
        g.steps();
        assert_eq!(g.of(n).len(), 1, "{:?}", g.subs());
        let (read_back, posts) = (g.calls(&format!("posted/{head}")), g.posts());
        g.steps();
        let (status, title, _) = g.posted(&head).unwrap();
        assert_eq!(status, Status::InProgress, "{title}");
        assert!(title.starts_with("testing main + #"), "{title}");
        assert_eq!(g.posts(), posts + 1);
        assert_eq!(g.calls(&format!("posted/{head}")), read_back);
    });
}

/// A draft: each asking reads a draft from the list alone.
#[test]
fn a_draft_is_read_from_the_list_alone() {
    support::in_kit(|kit| {
        let g = OnGitHub::new(&kit, "reviews = 1\nchecks = [\"qa/approved\"]");
        let (n, head) = g.by_hand("unit/drafty", &[("d.txt", Some("d\n"))], true);
        let lists = g.calls("list");
        for _ in 0..3 {
            g.step();
        }
        assert_eq!(g.calls("list"), lists + 3);
        assert_eq!(g.beside_reads(n, &head), 0);
        assert_eq!(g.posted(&head).unwrap().1, "waiting: a draft");
    });
}

/// A pull request waiting on a check: out of draft, it waits for
/// `qa/approved`, which another system passes on its head, moving nothing
/// GitHub lists; the next asking reads its checks again, by the one query,
/// and submits it.
#[test]
fn a_pull_request_waiting_on_a_check_is_read_at_each_asking() {
    support::in_kit(|kit| {
        let g = OnGitHub::new(&kit, "checks = [\"qa/approved\"]");
        let (n, head) = g.by_hand_offered("unit/qa", &[("q.txt", Some("q\n"))]);
        g.step();
        assert!(g.of(n).is_empty(), "{:?}", g.subs());
        let (before, queries) = (g.calls(&format!("checks/{head}")), g.calls("query/main"));
        let updated = g.pull_from("unit/qa").updated_at;
        g.gh()
            .check(&head.0, "qa/approved", Standing::Passed)
            .unwrap();
        assert_eq!(g.pull_from("unit/qa").updated_at, updated);
        g.step();
        assert_eq!(g.calls("query/main"), queries + 1);
        assert_eq!(
            g.calls(&format!("checks/{head}")),
            before,
            "nothing read alone"
        );
        assert_eq!(g.of(n).len(), 1, "{:?}", g.subs());
    });
}

/// A new head: a pull request's head moves, and its reviews and checks are
/// read again at the next asking, against its new head, by the one query.
#[test]
fn a_new_head_is_read_again() {
    support::in_kit(|kit| {
        let g = OnGitHub::new(&kit, "reviews = 1\nchecks = [\"qa/approved\"]");
        let (n, old) = g.by_hand("unit/heads", &[("h.txt", Some("h\n"))], false);
        g.step();
        let reviews = g.calls(&format!("reviews/{n}"));
        let queries = g.calls("query/main");
        let new = g.push_more(n, "h2.txt");
        g.step();
        assert_eq!(g.calls("query/main"), queries + 1);
        assert_eq!(g.calls(&format!("reviews/{n}")), reviews);
        assert_eq!(g.beside_reads(n, &new), 0);
        assert_eq!(
            g.posted(&new).unwrap().1,
            "waiting: needs 1 review, qa/approved"
        );
        assert!(g.posted(&old).is_some());
    });
}

// ---------------------------------------------------------------------------
// a request another host sent back
// ---------------------------------------------------------------------------

impl OnGitHub {
    /// Host B keeps main; host A's submit that does not wait opened a pull
    /// request from its session `name` with `changes`, which B blamed and
    /// marked a draft, its check saying it waits for the next submit. The
    /// worktree and the pull request; the next commands run on A, a second
    /// on, its follow of the request due.
    fn held_on_b(&self, name: &str, changes: &[(&str, &str)]) -> (String, Pull) {
        self.leads("b");
        self.be("a");
        let w = self.session(name, changes);
        self.submitted(&w, &["--no-wait"]);
        let pull = self.pull_from(&format!("unit/{name}"));
        self.be("b");
        let head = Rev::new(pull.head.clone());
        self.step_until("held by B", |g| {
            g.pull_from(&pull.head_ref).draft
                && g.posted(&head)
                    .is_some_and(|p| p.1 == "waiting: the next submit")
        });
        assert_eq!(self.of(pull.number)[0]["state"], "failed");
        assert_eq!(
            self.posted(&head).unwrap().0,
            Status::Failure,
            "GitHub keeps the check failed"
        );
        self.be("a");
        self.a_second_passes();
        self.follow_due(pull.number);
        (w, pull)
    }

    /// [`OnGitHub::held_on_b`], then a submit on A that does not wait has
    /// marked the pull request ready for review at the same head: the
    /// worktree, the pull request as it was opened, and the submit's
    /// document.
    fn held_on_b_then_marked_ready(
        &self,
        name: &str,
        changes: &[(&str, &str)],
    ) -> (String, Pull, Value) {
        let (w, pull) = self.held_on_b(name, changes);
        let doc = last_document(&self.submitted(&w, &["--no-wait", "--json"]));
        let ready = self.pull_from(&pull.head_ref);
        assert!(!ready.draft && ready.head == pull.head, "{ready:?}");
        (w, pull, doc)
    }
}

/// Held, then marked ready: B blamed `#n` and marked it a draft, its check
/// saying `waiting: the next submit`, and a submit on A marked it ready at
/// the same head; before B's next pass, a wait on A reads it waiting to be
/// taken in by B, not sent back, though GitHub keeps the check failed.
#[test]
fn held_then_marked_ready_waits_to_be_taken_in() {
    support::in_kit(|kit| {
        let g = OnGitHub::unled(&kit, "", "");
        let (w, pull, doc) = g.held_on_b_then_marked_ready("held", &[("broken", "b\n")]);
        assert_eq!(doc["pull_request"], pull.number, "{doc}");
        assert_eq!(doc["state"], "waiting to be taken in by b", "{doc}");
        let (code, out) = g.sluice(&[
            "wait",
            "main",
            "--worktree",
            &w,
            "--timeout",
            "5s",
            "--json",
        ]);
        assert_eq!(code, sluice::WAITING, "{out}");
        let doc: Value = serde_json::from_str(&out).unwrap();
        assert_eq!(doc["pull_request"], pull.number, "{doc}");
        assert_eq!(doc["state"], "waiting to be taken in by b", "{doc}");
        assert_eq!(g.of(pull.number).len(), 1, "B has not taken it in again");
    });
}

/// Taken in again while GitHub keeps the check failed: after a submit on
/// A marked `#n` ready, main's check is mended, and B takes `#n` in again
/// at the same head and lands it, its check saying `queued: …`, then
/// `testing …`, while GitHub keeps that check completed and failed; a
/// wait on A, B passing at each of its pauses, says each as it changes
/// and exits 0 at the landing.
#[test]
fn taken_in_again_while_github_keeps_the_check_failed() {
    support::in_kit(|kit| {
        let g = OnGitHub::unled(&kit, "", "");
        let (w, pull, _) = g.held_on_b_then_marked_ready("again", &[("broken", "b\n")]);
        let n = pull.number;
        let head = Rev::new(pull.head.clone());
        // main's check mended, as a commit onto main that changes it, so
        // `broken` no longer fails it.
        g.mended.store(true, std::sync::atomic::Ordering::SeqCst);
        g.f.world
            .hand_commit("main", &[("check.mended", Some("x\n"))]);
        g.f.world.hold_runs(true);
        let pause = Then(Cell::new(0), |k| {
            let (status, now, _) = g.posted(&head).unwrap();
            if !now.starts_with("landed") {
                assert_eq!(status, Status::Failure, "GitHub keeps the check failed");
            }
            // B passes at every other pause, A's wait reading what B's check
            // says between them; B's run passes at every third of B's passes,
            // so A reads it under test before it lands.
            if k % 2 == 0 {
                g.be("b");
                if k % 6 == 0 {
                    g.f.world.complete_all();
                }
                g.round();
                g.be("a");
                g.follow_due(n);
            }
        });
        let (code, said) = g.sluice_pausing(
            &["wait", "main", "--worktree", &w, "--timeout", "10m"],
            &pause,
        );
        assert_eq!(code, sluice::LANDED, "{said}");
        let at = |what: &str| {
            said.find(what)
                .unwrap_or_else(|| panic!("never said {what:?}: {said}"))
        };
        assert!(
            at("waiting to be taken in by b") < at("queued: next on main"),
            "{said}"
        );
        assert!(
            at("queued: next on main") < at("testing main + #"),
            "{said}"
        );
        assert!(at("testing main + #") < at("passed · landed"), "{said}");
        assert!(!said.contains("failed: "), "{said}");
        let subs = g.of(n);
        assert_eq!(subs.len(), 2, "{subs:?}");
        assert_eq!(subs[1]["head"], pull.head.as_str());
        assert_eq!(subs[1]["state"], "landed", "{subs:?}");
    });
}

/// Sent back on another host: B blamed `#n` and marked it a draft; `sluice
/// submit main --status --json` on A exits 0 and prints it sent back, with
/// sluice's check's title and summary on its head, its head, its draft mark
/// and `sends`, as `--status` answers where the host takes the request in;
/// in words, the check's title.
#[test]
fn status_of_a_request_another_host_sent_back() {
    support::in_kit(|kit| {
        let g = OnGitHub::unled(&kit, "", "");
        let (w, pull) = g.held_on_b("statused", &[("broken", "b\n")]);
        let doc: Value = serde_json::from_str(&g.submitted(&w, &["--status", "--json"])).unwrap();
        let (_, title, summary) = g.posted(&Rev::new(pull.head.clone())).unwrap();
        assert_eq!(title, "waiting: the next submit");
        let summary = summary
            .lines()
            .filter(|l| !l.trim_start().starts_with("<!-- sluice:queue "))
            .collect::<Vec<_>>()
            .join("\n")
            .trim_end()
            .to_string();
        assert_eq!(
            doc,
            serde_json::json!({
                "pull_request": pull.number, "branch": "main", "state": "failed",
                "title": title, "summary": summary,
                "head": pull.head, "draft": true, "sends": pull.head,
            })
        );
        let said = g.submitted(&w, &["--status"]);
        assert!(said.starts_with(&title), "{said}");
        assert_eq!(g.of(pull.number).len(), 1, "A took nothing in");
    });
}

/// Sent back as a draft on another host, then run again before the
/// other host takes it in again, as sluice answers it: B blamed `#n`
/// and marked it a draft, its check saying `waiting: the next submit`
/// while GitHub keeps that check failed; a submit on A that does not
/// wait, nothing committed since, marks it ready at that head and
/// answers that it waits for B, with the queue B's check carries; a
/// wait under a time limit says the same and marks nothing; and B's
/// next pass takes `#n` in again at that head. Run again, wt submit
/// follows what stands: flow.rs's a_pull_request_standing_is_followed.
#[test]
fn run_again_marks_ready_a_draft_another_host_sent_back() {
    support::in_kit(|kit| {
        let g = OnGitHub::unled(&kit, "", "");
        let (w, pull) = g.held_on_b("redrafted", &[("broken", "b\n")]);
        let n = pull.number;
        let mut waiting = serde_json::json!({
            "pull_request": n, "branch": "main", "head_revision": pull.head,
            "state": "waiting to be taken in by b",
            "wait": format!("sluice wait main --pull-request {n}"),
            "taken_in_by": { "host": "b" },
            "queue": {
                "host": "b", "taken_in": true, "submission": g.of(n)[0]["id"],
                "state": "failed", "ahead": [], "waits_for": ["the next submit"],
            },
        });
        let doc = last_document(&g.submitted(&w, &["--no-wait", "--json"]));
        assert_eq!(doc, waiting);
        let ready = g.pull_from("unit/redrafted");
        assert!(!ready.draft && ready.head == pull.head, "{ready:?}");
        let marks = || g.calls(&format!("draft/{n}")) + g.calls(&format!("ready/{n}"));
        let (before, pushed) = (marks(), g.pushed("unit/redrafted"));
        let (code, out) = g.sluice(&[
            "wait",
            "main",
            "--worktree",
            &w,
            "--timeout",
            "2s",
            "--json",
        ]);
        assert_eq!(code, sluice::WAITING, "{out}");
        let doc: Value = serde_json::from_str(&out).unwrap();
        // A wait takes no commit, so it names none.
        waiting.as_object_mut().unwrap().remove("head_revision");
        assert_eq!(doc, waiting);
        assert_eq!(marks(), before, "nothing marked");
        assert_eq!(g.pushed("unit/redrafted"), pushed);
        assert!(!g.pull_from("unit/redrafted").draft);
        g.be("b");
        g.step_until("taken in again by B", |g| g.of(n).len() >= 2);
        assert_eq!(g.of(n)[1]["head"], pull.head.as_str());
    });
}

/// Sent back, not a draft: host B blamed `#n`, which a person opened from
/// `unit/review` and which B therefore left out of draft, its check saying
/// `failed: …`; `sluice submit main --no-wait` on host A from a worktree on
/// `unit/review`, nothing committed since, marks it a draft and then ready
/// for review at that head, though A's records hold no submission of it,
/// and B's next pass takes it in again.
#[test]
fn a_submit_marks_ready_a_request_another_host_sent_back_not_a_draft() {
    support::in_kit(|kit| {
        let g = OnGitHub::unled(&kit, "", "");
        g.leads("b");
        g.be("a");
        let w = g.session("review", &[("broken", "b\n")]);
        let head = g.f.seams().driver.session(&w).unwrap().head;
        g.gh().pushed(&w, &head.0).unwrap();
        let n = g
            .gh()
            .open_by("person", "main", &w, &head.0, false, None)
            .unwrap();
        g.approve(n);
        g.be("b");
        g.step_until("blamed by B", |g| {
            g.of(n).first().is_some_and(|s| s["state"] == "failed")
                && g.posted(&head).is_some_and(|p| p.1.starts_with("failed: "))
        });
        assert!(
            !g.pull_from("unit/review").draft,
            "B leaves a request opened by hand out of draft"
        );
        g.be("a");
        g.a_second_passes();
        let (drafted, readied) = (
            g.calls(&format!("draft/{n}")),
            g.calls(&format!("ready/{n}")),
        );
        let (_, said) = g.submit(&w, &["--no-wait"]);
        assert!(
            said.contains(&format!("updated #{n}")) && said.contains("marked ready"),
            "{said}"
        );
        assert_eq!(
            g.calls(&format!("draft/{n}")),
            drafted + 1,
            "a draft first: {said}"
        );
        assert_eq!(
            g.calls(&format!("ready/{n}")),
            readied + 1,
            "then ready: {said}"
        );
        let ready = g.pull_from("unit/review");
        assert!(!ready.draft && ready.head == head.0, "{ready:?}");
        g.be("b");
        g.step_until("taken in again by B", |g| g.of(n).len() >= 2);
        assert_eq!(g.of(n)[1]["head"], head.0.as_str());
    });
}

/// Still queued on the other host: host B has `#n` queued, its check saying
/// `queued: next on main`; `sluice submit main --no-wait` on host A,
/// nothing committed since, marks it no draft, even for a moment, and B's
/// submission of it stays in B's queue, which a draft mark would withdraw.
#[test]
fn a_submit_leaves_a_request_queued_on_another_host() {
    support::in_kit(|kit| {
        let g = OnGitHub::unled(&kit, "", "parallel = 1\n");
        g.leads("b");
        g.be("a");
        g.f.world.hold_runs(true);
        let (ahead, _) = g.by_hand_offered("unit/ahead", &[("ahead.txt", Some("x\n"))]);
        let w = g.session("queued", &[("q.txt", "q\n")]);
        g.submitted(&w, &["--no-wait"]);
        let pull = g.pull_from("unit/queued");
        let n = pull.number;
        let head = Rev::new(pull.head.clone());
        g.be("b");
        g.step_until("queued by B", |g| {
            !g.of(ahead).is_empty() && g.posted(&head).is_some_and(|p| p.1.starts_with("queued"))
        });
        let id = g.of(n)[0]["id"].clone();
        assert_eq!(g.of(n)[0]["state"], "queued", "{:?}", g.of(n));
        g.be("a");
        let drafted = g.calls(&format!("draft/{n}"));
        let said = g.submitted(&w, &["--no-wait"]);
        assert!(!said.contains("marked ready"), "{said}");
        assert_eq!(
            g.calls(&format!("draft/{n}")),
            drafted,
            "never a draft: {said}"
        );
        assert!(!g.pull_from("unit/queued").draft);
        g.be("b");
        g.step();
        let subs = g.of(n);
        assert_eq!(subs.len(), 1, "{subs:?}");
        assert_eq!(subs[0]["id"], id, "{subs:?}");
        assert_ne!(subs[0]["state"], "withdrawn", "{subs:?}");
    });
}

// ---------------------------------------------------------------------------
// the forge's reads: one query reads a branch's open pull requests whole,
// and a refused one falls back to the reads per pull request
// ---------------------------------------------------------------------------

/// Three pull requests, one query: main has three open pull requests out of
/// draft, waiting on a review and `qa/approved`: one query reads them, and
/// nothing of any one is read alone, its reviews, checks, ready marks or
/// sluice's check runs; each is shown what it lacks.
#[test]
fn three_pull_requests_one_query() {
    support::in_kit(|kit| {
        let g = OnGitHub::new(&kit, "reviews = 1\nchecks = [\"qa/approved\"]");
        let opened: Vec<(u64, Rev)> = ["a", "b", "c"]
            .iter()
            .map(|x| {
                g.by_hand(
                    &format!("unit/three-{x}"),
                    &[(&format!("{x}.txt"), Some("x\n"))],
                    false,
                )
            })
            .collect();
        g.step();
        assert_eq!(g.calls("query/main"), 1);
        for (n, head) in &opened {
            assert_eq!(g.beside_reads(*n, head), 0, "#{n} read alone");
            assert_eq!(
                g.calls(&format!("posted/{head}")),
                0,
                "#{n}'s check runs read back"
            );
            assert_eq!(
                g.posted(head).unwrap().1,
                "waiting: needs 1 review, qa/approved"
            );
        }
    });
}

/// Reviews counted as before: one reviewer approved the pull request's
/// older head and another its head; under `reviews = 2` it counts one
/// approval, and lacks one review. A second approval on the head: the next
/// asking submits it.
#[test]
fn the_querys_reviews_count_as_before() {
    support::in_kit(|kit| {
        let g = OnGitHub::new(&kit, "reviews = 2");
        g.f.world.hold_runs(true);
        let (n, old) = g.by_hand("unit/counted", &[("c.txt", Some("c\n"))], false);
        g.gh().review(n, "ann", "APPROVED", &old.0).unwrap();
        let head = g.push_more(n, "c2.txt");
        g.gh().review(n, "bob", "APPROVED", &head.0).unwrap();
        g.step();
        assert_eq!(g.calls("query/main"), 1);
        assert_eq!(g.beside_reads(n, &head), 0);
        assert_eq!(g.posted(&head).unwrap().1, "waiting: needs 1 review");
        g.gh().review(n, "cat", "APPROVED", &head.0).unwrap();
        g.step();
        assert_eq!(g.calls("query/main"), 2);
        assert_eq!(g.of(n).len(), 1, "{:?}", g.subs());
    });
}

/// The query refused: GitHub answers the query with an error that is not a
/// spent allowance; that pass reads each pull request alone, says so once
/// in GitHub's words, and shows each what it lacks; answered again, the
/// next asking reads them whole.
#[test]
fn a_refused_query_falls_back_to_the_reads_per_pull_request() {
    support::in_kit(|kit| {
        let g = OnGitHub::new(&kit, "reviews = 1");
        g.f.world.hold_runs(true);
        let (one, one_head) = g.by_hand("unit/refused-one", &[("1.txt", Some("1\n"))], false);
        let (two, two_head) = g.by_hand("unit/refused-two", &[("2.txt", Some("2\n"))], false);
        g.forge.refuse_query(true);
        let warned = g.round().join("\n");
        let warning =
            "GitHub refused the query that reads them whole, so each is read alone this pass";
        assert_eq!(warned.matches(warning).count(), 1, "{warned}");
        assert!(warned.contains("could not answer the query"), "{warned}");
        assert_eq!(g.calls("query/main"), 1);
        for (n, head) in [(one, &one_head), (two, &two_head)] {
            assert_eq!(g.calls(&format!("reviews/{n}")), 1, "#{n}");
            assert_eq!(g.posted(head).unwrap().1, "waiting: needs 1 review");
        }
        g.forge.refuse_query(false);
        g.gh()
            .review(one, "reviewer", "APPROVED", &one_head.0)
            .unwrap();
        let warned = g.round().join("\n");
        assert!(!warned.contains(warning), "{warned}");
        assert_eq!(g.calls("query/main"), 2);
        assert_eq!(g.calls(&format!("reviews/{one}")), 1);
        assert_eq!(g.of(one).len(), 1, "{:?}", g.subs());
    });
}

/// A pull request whose head moves while its checks and reviews are read is
/// left for the next round, though nothing is missing on the head that was
/// listed: it is not submitted there, nothing is posted on it, and none of
/// it is read alone; another into main is submitted in the same round, and
/// the next submits the first
/// (`what-sluice-reads-of-one-pull-request-decides-that-request-alone`).
#[test]
fn a_request_whose_head_moves_while_it_is_read_waits_for_the_next_round() {
    support::in_kit(|kit| {
        let g = OnGitHub::new(&kit, "reviews = 0");
        g.f.world.hold_runs(true);
        let (one, one_head) = g.by_hand_offered("unit/moving", &[("1.txt", Some("1\n"))]);
        let (two, _) = g.by_hand_offered("unit/standing", &[("2.txt", Some("2\n"))]);
        g.forge.moves_while_read(one, true);
        let warned = g.round().join("\n");
        assert!(warned.contains("its head moved while"), "{warned}");
        assert_eq!((g.of(one).len(), g.of(two).len()), (0, 1), "{:?}", g.subs());
        assert_eq!(g.beside_reads(one, &one_head), 0);
        assert!(g.posted(&one_head).is_none());
        g.forge.moves_while_read(one, false);
        g.round();
        assert_eq!(g.of(one).len(), 1, "{:?}", g.subs());
    });
}

// ---------------------------------------------------------------------------
// a branch submitted by name
// ---------------------------------------------------------------------------

impl OnGitHub {
    /// `bolt/x` moved on GitHub to a commit of `changes` over it, as
    /// another queue lands one there: returns its revision.
    fn moved_on_github(&self, changes: &[(&str, Option<&str>)]) -> Rev {
        let moved = self.f.world.hand_commit("bolt/x", changes);
        self.gh().pushed("bolt/x", &moved.0).unwrap();
        moved
    }

    /// `sluice submit main --head <branch>` from no worktree, then `args`.
    fn submit_by_name(&self, branch: &str, args: &[&str]) -> (i32, String) {
        self.sluice(&[&["submit", "main", "--head", branch][..], args].concat())
    }
}

/// A branch requiring a task the task runner keeps out of CI in the
/// worktree refuses the submission, naming the task and its line of the
/// policy, before anything is pushed: no branch on GitHub, and no pull
/// request opened or marked ready
/// (`a-submit-is-refused-while-its-gate-requires-a-check-the-runner-never-runs`).
#[test]
fn submit_refuses_a_gate_requiring_a_task_kept_out_of_ci() {
    support::in_kit(|kit| {
        let g = OnGitHub::requiring(&kit, "\"app:test\"", "", "", "1h", "");
        g.f.sluice().as_peer(peer("a")).step("main").unwrap();
        g.f.world.keeps_out("app:test");
        let w = g.session("kept", &[("k.txt", "k\n")]);
        g.f.world.at_path(&w, "/work/unit-kept");
        let policy =
            g.f.seams()
                .branch
                .read_file(&g.f.world.tip("main"), POLICY_PATH)
                .unwrap()
                .unwrap();
        let line = 1 + String::from_utf8(policy)
            .unwrap()
            .lines()
            .position(|l| l.starts_with("require = "))
            .expect("main's required checks");
        let (code, said) = g.submit(&w, &["--no-wait"]);
        assert_eq!(code, 2, "{said}");
        assert!(
            said.contains(&format!(
                "refused: main requires app:test (.config/sluice.toml line {line}), which \
                 the task runner in this worktree keeps out of CI"
            )),
            "{said}"
        );
        assert_eq!(g.pushed("unit/kept"), None);
        assert!(g.forge.held().unwrap().pulls.is_empty());
    });
}

/// satisfies: branch-gate, "A manual branch that takes pull requests": where
/// nothing reads approvals, a submit to a manual branch is refused before
/// anything is pushed, and opens no pull request.
#[test]
fn submit_to_a_manual_branch_that_nothing_approves_opens_no_request() {
    support::in_kit(|kit| {
        let g = OnGitHub::with_lines(&kit, "", "policy = \"manual\"\n");
        g.f.approvals.unbound();
        let w = g.session("asks", &[("a.txt", "a\n")]);
        let (code, said) = g.submit(&w, &["--no-wait"]);
        assert_eq!(code, 2, "{said}");
        assert!(
            said.starts_with(
                "refused: nothing reads approvals yet, so nothing can land here: main's policy \
                 is \"manual\" (.config/sluice.toml line 15); set policy = \"auto\" there: no \
                 queue can land the mend; whoever the rules of origin let push to main"
            ),
            "{said}"
        );
        assert_eq!(g.pushed("unit/asks"), None);
        assert!(g.forge.held().unwrap().pulls.is_empty());
    });
}

/// satisfies: submission-wait, "No host can run its checks": a waiting submit
/// of a pull request says so and exits 6, the request still open and in the
/// queue, where the one host whose key the branch trusts cannot keep its
/// credentials from a check.
#[test]
fn a_wait_on_a_request_that_no_host_can_run_says_so_and_exits_6() {
    support::in_kit(|kit| {
        let why = "this computer cannot keep its credentials from the checks, so it runs none";
        let alone = "[tests]\nrunner = \"fake\"\n\n\
                     [signers.a]\nssh = \"a ssh-ed25519 AAAA\"\n\n\
                     [branches.main]\nrequire = [\"#gate\"]\ntrust = [\"a\"]\n\
                     remote = \"origin\"\ntimeout = \"1h\"\n\n\
                     [branches.main.pull_requests]\n";
        let g = OnGitHub::under(&kit, alone);
        g.f.sluice().as_peer(peer("a")).step("main").unwrap();
        g.f.world.unheld(Some(why));
        let w = g.session("asks", &[("a.txt", "a\n")]);
        let (code, said) = g.submit(&w, &[]);
        assert_eq!(code, sluice::REFUSED, "{said}");
        let held = format!(
            "held: no host can run its tests as its policy asks, and no wait ends that: a: {why}\n\
             still waiting: sluice wait 1\n"
        );
        assert!(said.ends_with(&held), "{said}");
        assert!(g.forge.held().unwrap().pulls.iter().all(|p| p.open));
    });
}

/// satisfies: submission-wait, "A host that may come back is waited for":
/// where the branch trusts the key of another host, which shows no sign of
/// life, a wait on a request that this host cannot run goes on.
#[test]
fn a_wait_on_a_request_goes_on_while_another_host_may_run_it() {
    support::in_kit(|kit| {
        let why = "this computer cannot keep its credentials from the checks, so it runs none";
        let g = OnGitHub::new(&kit, "");
        g.f.world.unheld(Some(why));
        let w = g.session("asks", &[("a.txt", "a\n")]);
        let (code, said) = g.submit(&w, &["--no-wait"]);
        assert_eq!(code, 0, "{said}");
        let (code, said) = g.sluice(&["wait", "main", "--worktree", &w, "--timeout", "3m"]);
        assert_eq!(code, sluice::WAITING, "{said}");
        assert!(!said.contains("no host can run"), "{said}");
    });
}

/// `main` takes pull requests, and this host's `bolt/x` stands two landings
/// behind GitHub's. `sluice submit main --head bolt/x` opens the request
/// from `bolt/x` into `main`, ready, titled `bolt/x`, at GitHub's revision;
/// nothing is pushed and nothing is said of the host's copy; intake takes
/// it in as the request's, its `from.head` `bolt/x`, with no path and no
/// session. Submitted again with a subject, the same request is titled by
/// it (`a-submit-pushes-nothing-to-a-branch-sluice-lands-on`,
/// `a-submission-by-name-is-the-branchs-own-work`).
#[test]
fn a_submit_by_name_opens_the_request_from_the_branch() {
    support::in_kit(|kit| {
        let g = OnGitHub::with_bolt(&kit);
        g.f.world.hold_runs(true);
        let made = g.f.world.tip("bolt/x");
        g.moved_on_github(&[("one.txt", Some("1\n"))]);
        let remote = g.moved_on_github(&[("two.txt", Some("2\n"))]);
        g.f.world.set_copy("bolt/x", Some(&made));
        let doc: Value = {
            let (code, out) = g.submit_by_name("bolt/x", &["--no-wait", "--json"]);
            assert_eq!(code, 0, "{out}");
            last_document(&out)
        };
        let pull = g.pull_from("bolt/x");
        assert!(pull.open && !pull.draft && pull.base == "main", "{pull:?}");
        assert_eq!(pull.title, "bolt/x");
        assert_eq!(pull.head, remote.0);
        assert_eq!(
            g.pushed("bolt/x"),
            None,
            "nothing pushed to GitHub's bolt/x"
        );
        assert_eq!(
            g.f.world.copy_of("bolt/x"),
            Some(made),
            "this host's bolt/x unmoved"
        );
        assert_eq!(doc["pull_request"], pull.number, "{doc}");
        assert_eq!(doc["branch"], "main", "{doc}");
        assert!(doc.get("copy").is_none(), "{doc}");
        let id = doc["id"].as_u64().unwrap_or_else(|| panic!("{doc}"));
        let subs = g.of(pull.number);
        assert_eq!(subs.len(), 1, "{subs:?}");
        assert_eq!(subs[0]["id"], id);
        assert_eq!(subs[0]["head"], remote.0.as_str());
        assert_eq!(subs[0]["from"]["head"], "bolt/x");
        assert_eq!(subs[0]["from"]["path"], Value::Null);
        assert_eq!(subs[0]["from"]["session"], Value::Null);
        let (code, said) = g.submit_by_name(
            "bolt/x",
            &["--subject", "Batch the review cards", "--no-wait"],
        );
        assert_eq!(code, 0, "{said}");
        assert!(
            said.contains(&format!("updated #{}: Batch the review cards", pull.number)),
            "{said}"
        );
        assert!(
            !said.contains("pushed") && !said.contains("this host's"),
            "{said}"
        );
        let held = g.forge.held().unwrap();
        assert_eq!(held.pulls.len(), 1);
        assert_eq!(held.pulls[0].title, "Batch the review cards");
        assert_eq!(g.pushed("bolt/x"), None);
    });
}

/// Submitted by name: `main` takes pull requests with `reviews = 1`, and
/// `sluice submit main --head bolt/x --no-wait --json` opens a pull
/// request from `bolt/x` and answers with it and the wait that follows it,
/// with no `id` (`a-pull-requests-wait-is-named-by-its-number`).
#[test]
fn a_submit_by_name_names_its_pull_requests_wait() {
    support::in_kit(|kit| {
        let g = OnGitHub::built(
            &kit,
            "reviews = 1",
            "",
            "1h",
            "\n[branches.\"bolt/*\"]\nrequire = [\"#gate\"]\ntrust = [\"a\", \"b\"]\n\
             remote = \"origin\"\n",
        );
        g.f.sluice().as_peer(peer("a")).step("main").unwrap();
        g.f.world.set_branch("bolt/x", &g.f.world.tip("main"));
        g.f.world.on_remote("bolt/x");
        g.moved_on_github(&[("x.txt", Some("x\n"))]);
        let (code, out) = g.submit_by_name("bolt/x", &["--no-wait", "--json"]);
        assert_eq!(code, 0, "{out}");
        let doc = last_document(&out);
        let n = g.pull_from("bolt/x").number;
        assert_eq!(doc["pull_request"], n, "{doc}");
        assert_eq!(
            doc["wait"],
            format!("sluice wait main --pull-request {n}").as_str(),
            "{doc}"
        );
        assert!(doc.get("id").is_none(), "{doc}");
    });
}

/// A waiting submit by name whose request `bolt/x` moves under, taken in
/// again on its new head and landed there, ends with the submission it
/// made, landed by that one's landing and naming it in `carried_by`, never
/// with that one's record
/// (`a-wait-reports-its-own-submissions-end-and-never-anothers`).
#[test]
fn a_waiting_submit_ends_with_its_own_submission_when_the_branch_moves_under_it() {
    support::in_kit(|kit| {
        let g = OnGitHub::with_bolt(&kit);
        g.f.world.hold_runs(true);
        g.moved_on_github(&[("b.txt", Some("b\n"))]);
        let moved = std::cell::RefCell::new(None);
        let pause = Then(Cell::new(0), |k| {
            if k == 2 {
                let head = g.moved_on_github(&[("more.txt", Some("more\n"))]);
                let (code, said) = g.submit_by_name("bolt/x", &["--no-wait"]);
                assert_eq!(code, 0, "{said}");
                *moved.borrow_mut() = Some(head);
                g.f.world.hold_runs(false);
                g.f.world.complete_all();
            }
        });
        let (code, out) =
            g.sluice_pausing(&["submit", "main", "--head", "bolt/x", "--json"], &pause);
        assert_eq!(code, sluice::LANDED, "{out}");
        let moved = moved
            .into_inner()
            .expect("bolt/x moved while the submit waited");
        let doc: Value = serde_json::from_str(&out).unwrap_or_else(|e| panic!("{e}: {out}"));
        let n = g.pull_from("bolt/x").number;
        let subs = g.of(n);
        let first = subs[0]["id"].clone();
        let second = subs
            .iter()
            .find(|x| x["head"] == moved.0.as_str())
            .unwrap_or_else(|| panic!("{subs:?}"));
        assert_eq!(second["state"], "landed", "{second}");
        assert_eq!(doc["id"], first, "{doc}");
        assert_eq!(doc["state"], "landed", "{doc}");
        assert_eq!(doc["carried_by"]["id"], second["id"], "{doc}");
        assert_eq!(doc["carried_by"]["state"], "landed", "{doc}");
    });
}

/// The request a submit by name opened is blamed while GitHub refuses every
/// post of its outcome, so the outcome stays owed to the request with no
/// hand-over; `sluice inbox --json` in a worktree that has checked out
/// `bolt/x` collects nothing of it, since no worktree pushed a branch
/// sluice lands on, and `main`'s status shows it owed to the request,
/// handed over by nothing (`a-submission-by-name-is-the-branchs-own-work`).
#[test]
fn a_request_by_name_is_collected_by_no_worktree() {
    support::in_kit(|kit| {
        let g = OnGitHub::with_bolt(&kit);
        let broke = g.moved_on_github(&[("broken", Some("x\n"))]);
        let (code, out) = g.submit_by_name("bolt/x", &["--no-wait", "--json"]);
        assert_eq!(code, 0, "{out}");
        let id = last_document(&out)["id"]
            .as_u64()
            .unwrap_or_else(|| panic!("{out}"));
        let n = g.pull_from("bolt/x").number;
        g.forge.refuse_posts(true);
        for _ in 0..20 {
            if g.of(n).iter().any(|s| s["state"] == "failed") {
                break;
            }
            g.interval_passes();
            g.sluice(&["step", "main"]);
        }
        let sub = g.of(n).into_iter().find(|s| s["id"] == id).unwrap();
        assert_eq!(sub["state"], "failed", "{sub}");
        assert_eq!(sub["from"]["head"], "bolt/x", "{sub}");
        assert_eq!(g.delivery(&sub["id"])["state"], "owed", "{sub}");
        g.f.world.session("bolt/x", "bolt/x", &broke);
        let (code, out) = g.sluice(&["inbox", "--worktree", "bolt/x", "--json"]);
        assert_eq!(code, 0, "{out}");
        let doc: Value = serde_json::from_str(&out).unwrap();
        assert_eq!(doc, serde_json::json!({ "outcomes": [] }));
        let id = Value::from(id);
        assert_eq!(g.delivery(&id)["reader"], format!("pull/{n}").as_str());
        assert_eq!(g.delivery(&id)["handed"], serde_json::json!([]));
        let said = g.status_words();
        let owed = said
            .split_once("OWED\n")
            .unwrap_or_else(|| panic!("no OWED section: {said}"))
            .1;
        let mut lines = owed.lines();
        assert!(
            lines
                .next()
                .unwrap_or_default()
                .starts_with(&format!("  pull/{n}")),
            "{said}"
        );
        let row = lines.next().unwrap_or_default();
        assert!(row.contains(&format!("{id}:failed #{id}")), "{said}");
        assert!(row.contains("handed over by nothing"), "{said}");
    });
}

// ---------------------------------------------------------------------------
// intake of pull requests: a branch refused alone, and what intake
// could not do
// ---------------------------------------------------------------------------

/// The words main is refused in where it takes pull requests on records
/// each host keeps
/// (`a-branch-in-each-hosts-own-files-takes-no-pull-requests`).
const UNKEPT: &str = "main takes pull requests, which only the host that keeps it on origin \
                      takes in, and its state is each host's own: name [signers] in \
                      .config/sluice.toml so its state is kept on origin, as `sluice init \
                      actions` names a pool's signer (137)";

/// Records each host keeps: main takes pull requests and the policy names
/// no signers, so main is refused alone, in the refusal's words: a submit
/// to it exits 2 with nothing pushed and nothing opened, a step and a
/// status say it, and GitHub is asked nothing of main's pull requests
/// (`a-branch-in-each-hosts-own-files-takes-no-pull-requests`).
#[test]
fn pull_requests_need_records_on_the_remote() {
    support::in_kit(|kit| {
        let g = OnGitHub::unkept(&kit, "");
        g.by_hand("unit/each", &[("e.txt", Some("e\n"))], false);
        let w = g.session("refused", &[("r.txt", "r\n")]);
        let (code, said) = g.submit(&w, &["--no-wait"]);
        assert_eq!(code, sluice::CONFLICT, "{said}");
        assert!(said.contains(UNKEPT), "{said}");
        assert!(
            g.forge.by_ref("unit/refused").unwrap().is_none(),
            "nothing opened"
        );
        assert_eq!(g.pushed("unit/refused"), None, "nothing pushed");
        let (_, said) = g.sluice(&["step", "main"]);
        assert!(said.contains(UNKEPT), "{said}");
        let (_, said) = g.sluice(&["status", "main"]);
        assert!(said.contains(UNKEPT), "{said}");
        assert_eq!(
            g.calls("list"),
            0,
            "GitHub was asked nothing of main's list"
        );
    });
}

/// A refused main: main is refused for taking pull requests on records each
/// host keeps, and a worktree's submission to `bolt/x`, whose own tree gives
/// each branch it names a gate, lands as before
/// (`a-branch-that-cannot-be-read-is-refused-alone`).
#[test]
fn a_refused_main_leaves_a_bolt_landing() {
    support::in_kit(|kit| {
        let g = OnGitHub::unkept(&kit, "");
        // The bolt's own policy, whose `main` takes no pull requests: a tree
        // that held main's faulty table would fail the settings check.
        let own = "[tests]\nrunner = \"fake\"\n\n\
             [branches.main]\nrequire = [\"#gate\"]\nremote = \"origin\"\ntimeout = \"1h\"\n\n\
             [branches.\"bolt/*\"]\nrequire = [\"#gate\"]\nremote = \"origin\"\ntimeout = \"1h\"\n";
        let bolt =
            g.f.world
                .work(&g.f.world.tip("main"), &[(POLICY_PATH, Some(own))]);
        g.f.world.set_branch("bolt/x", &bolt);
        g.f.world.on_remote("bolt/x");
        let w =
            g.f.world
                .work(&g.f.world.tip("bolt/x"), &[("b.txt", Some("b\n"))]);
        g.f.world.session("unit/bolted", "unit/bolted", &w);
        let (code, said) =
            g.sluice(&["submit", "bolt/x", "--worktree", "unit/bolted", "--no-wait"]);
        assert_eq!(code, 0, "{said}");
        for _ in 0..20 {
            let (code, said) = g.sluice(&["step", "bolt/x"]);
            assert_eq!(code, 0, "{said}");
            let (_, out) = g.sluice(&["status", "bolt/x", "--json", "--all"]);
            let v: Value = serde_json::from_str(&out).unwrap();
            if v["submissions"][0]["state"] == "landed" {
                let (_, said) = g.sluice(&["step", "main"]);
                assert!(said.contains(UNKEPT), "{said}");
                return;
            }
        }
        panic!("never landed");
    });
}

/// While this host's passes cannot take in one of main's pull requests,
/// `sluice status main` says so above the queue, and `--json` carries it as
/// `intake_refused`; once a pass asks GitHub and meets nothing, it says
/// nothing of it.
#[test]
fn status_shows_this_hosts_standing_intake_refusal() {
    support::in_kit(|kit| {
        let g = OnGitHub::new(&kit, "");
        let (n, _) = g.by_hand_offered("unit/headless", &[("h.txt", Some("h\n"))]);
        g.headless(n, true);
        for _ in 0..2 {
            g.interval_passes();
            g.pass();
        }
        let words = g.status_words();
        let line = "this host could not take in main's pull requests since ";
        assert!(words.contains(line), "{words}");
        assert!(
            words.contains(&format!(": pull/{n}: pull/{n} has no head")),
            "{words}"
        );
        let doc = g.status_document();
        let refused = &doc["intake_refused"];
        assert_eq!(refused["remote"], "origin", "{doc}");
        assert_eq!(refused["asked"], format!("pull/{n}").as_str(), "{doc}");
        assert!(refused["since"].is_string(), "{doc}");
        assert!(refused["rounds"].as_u64().is_some_and(|r| r >= 2), "{doc}");
        g.gh().close(n).unwrap();
        g.interval_passes();
        g.pass();
        let doc = g.status_document();
        assert!(doc.get("intake_refused").is_none(), "{doc}");
        assert!(!g.status_words().contains(line));
    });
}

/// A failure that is no one pull request's: GitHub answers an error for the
/// list of `main`'s pull requests. Each round warns that taking in
/// `main`'s pull requests failed, naming no pull request; nothing is
/// submitted or withdrawn, and the submission already queued is tested and
/// lands. How many tries the list is given is the HTTP client's.
#[test]
fn a_failed_list_ends_intake_and_the_queue_still_lands() {
    support::in_kit(|kit| {
        let g = OnGitHub::new(&kit, "");
        g.f.world.hold_runs(true);
        let (n, head) = g.by_hand_offered("unit/listed", &[("l.txt", Some("x\n"))]);
        g.step();
        assert_eq!(g.of(n).len(), 1, "{:?}", g.subs());
        g.forge.fail_pulls(true);
        g.f.world.hold_runs(false);
        g.f.world.complete_all();
        for _ in 0..20 {
            let warned = g.round().join("\n");
            assert!(
                warned.contains("taking in main's pull requests: main's pull requests: ")
                    && warned.contains("the list of pull requests")
                    && !warned.contains(&format!("pull/{n}: ")),
                "{warned}"
            );
            let subs = g.of(n);
            assert_eq!(subs.len(), 1, "{subs:?}");
            assert_ne!(subs[0]["state"], "withdrawn", "{subs:?}");
            if subs[0]["state"] == "landed" {
                let landed = g.f.world.tip("main");
                assert_eq!(g.f.world.parents(&landed).get(1), Some(&head));
                return;
            }
        }
        panic!("never landed: {:?}", g.of(n));
    });
}

/// `main`'s part of an overview document.
fn main_of(doc: &Value) -> &Value {
    doc["branches"]
        .as_array()
        .and_then(|b| b.iter().find(|b| b["branch"] == "main"))
        .unwrap_or_else(|| panic!("{doc}"))
}

/// A one-shot overview: host B holds host A's pull request as submission
/// 1406, and `sluice overview --json` on A, which follows it, gives main
/// `taken_in_by` naming B and a row for the request whose queue names 1406,
/// read from GitHub as status reads it, with its `read_at`; its words list
/// the same row under main.
#[test]
fn a_one_shot_overview_lists_requests_taken_in_elsewhere() {
    support::in_kit(|kit| {
        let g = OnGitHub::unled(&kit, "", "");
        let (_w, pull) = g.opened_here_held_by_b("listed");
        let n = pull.number;
        g.held_there(n, &pull.head, 1406);
        g.pass();
        let (code, out) = g.sluice(&["overview", "--json"]);
        assert_eq!(code, 0, "{out}");
        let doc: Value = serde_json::from_str(&out).unwrap();
        let main = main_of(&doc);
        assert_eq!(
            main["taken_in_by"],
            serde_json::json!({ "host": "b" }),
            "{doc}"
        );
        let row = row_of(main, n);
        assert_eq!(
            (&row["queue"]["host"], &row["queue"]["submission"]),
            (&"b".into(), &1406.into()),
            "{doc}"
        );
        assert_eq!(
            (&row["state"], &row["from"], &row["head"]),
            (
                &"queued: next on main".into(),
                &"unit/listed".into(),
                &pull.head.as_str().into()
            ),
            "{doc}"
        );
        assert!(row["read_at"].is_string(), "{doc}");
        let (code, said) = g.sluice(&["overview"]);
        assert_eq!(code, 0, "{said}");
        let under: Vec<&str> = said
            .lines()
            .skip_while(|l| !l.starts_with("main "))
            .collect();
        let rows = format!(
            "\n  pull requests b takes in:\n    \
             #{n} {} · submission 1406 there · queued: next on main",
            pull.title
        );
        assert!(under.join("\n").contains(&rows), "{said}");
        assert!(g.of(n).is_empty(), "A took nothing in");
    });
}

/// A wait's every pause is a Ctrl-C: the wait stops at its first.
struct Stopped;

impl Pause for Stopped {
    fn pause(&self) -> bool {
        false
    }
}

/// Stopped while both are open: a waiting act of two pull requests, every
/// condition holding, neither decided since the runs are held. Stopped with
/// Ctrl-C, it says each one still open with the wait that follows it by its
/// number, and exits 130 (`a-pull-requests-wait-is-named-by-its-number`).
#[test]
fn a_group_act_stopped_names_each_open_pull_requests_wait() {
    support::in_kit(|kit| {
        let g = OnGitHub::new(&kit, "");
        g.f.world.hold_runs(true);
        let ws = g.sessions(&["o1", "o2"]);
        let mut args = vec!["submit", "main"];
        for w in &ws {
            args.extend(["--worktree", w.as_str()]);
        }
        let (code, said) = g.sluice_pausing(&args, &Stopped);
        assert_eq!(code, sluice::STOPPED, "{said}");
        let lines: Vec<&str> = said.lines().collect();
        for name in ["o1", "o2"] {
            let n = g.pull_of(name).number;
            let still = format!("still open: #{n}; sluice wait main --pull-request {n}");
            assert!(lines.contains(&still.as_str()), "{still:?} in {said}");
        }
    });
}

/// A watch reads none of them itself: host A follows its pull request,
/// which host B holds. The overview a watch's subscription gets, made by
/// one host process across its ticks, carries the request's row as A last
/// kept it and reads nothing from GitHub for it; once what A keeps of the
/// request moves, as another process's read would move it, the next
/// carries it moved.
#[test]
fn the_overview_a_watch_gets_carries_a_followed_request_as_kept() {
    support::in_kit(|kit| {
        let g = OnGitHub::unled(&kit, "", "");
        let (_w, pull) = g.opened_here_held_by_b("watched");
        let n = pull.number;
        g.held_there(n, &pull.head, 1406);
        g.pass();
        let reads = |g: &OnGitHub| {
            (
                g.calls(&format!("pull/{n}")),
                g.calls(&format!("posted/{}", pull.head)),
                g.calls("list"),
            )
        };
        let before = reads(&g);
        let row = |g: &OnGitHub| {
            let (code, out) = g.sluice(&["overview", "--json"]);
            assert_eq!(code, 0, "{out}");
            let doc: Value = serde_json::from_str(&out).unwrap();
            row_of(main_of(&doc), n).clone()
        };
        let first = row(&g);
        assert_eq!(first["queue"]["submission"], 1406, "{first}");
        assert_eq!(first["state"], "queued: next on main", "{first}");
        let path = g.host().dir.join("state/forge/follows/o/r/main.json");
        let mut kept: Value = serde_json::from_slice(&std::fs::read(&path).unwrap()).unwrap();
        kept["requests"][n.to_string()]["title"] = "Renamed while watched".into();
        std::fs::write(&path, kept.to_string()).unwrap();
        let moved = row(&g);
        assert_eq!(moved["title"], "Renamed while watched", "{moved}");
        assert_eq!(reads(&g), before, "the overview read GitHub");
        assert!(g.of(n).is_empty(), "A took nothing in");
    });
}

// ---------------------------------------------------------------------------
// a branch's submission and the takes of its base
// ---------------------------------------------------------------------------

/// `main` taking pull requests, and `bolt/x`, which follows it, each run
/// held: what `bolt/x` holds of its own landed there, and is on GitHub.
struct Following {
    g: OnGitHub,
}

/// Where the take of `main` stands when `bolt/x`'s pull request is
/// submitted.
#[derive(Clone, Copy, Debug, PartialEq)]
enum TakeMade {
    /// It is written after, the request being under test on `main`.
    After,
    /// It is queued on `bolt/x`.
    Queued,
    /// It is under test on `bolt/x`.
    Testing,
}

impl Following {
    /// `bolt/x` made from `main`, its gate one check that reads the paths
    /// under `reads`, with one landing of its own that writes `own`.
    fn new(kit: &Kit, reads: &str, own: &[(&str, &str)]) -> Following {
        let g = OnGitHub::built(
            kit,
            "",
            "",
            "1h",
            "\n[branches.\"bolt/*\"]\nrequire = [\"#bolt\"]\ntrust = [\"a\", \"b\"]\n\
             remote = \"origin\"\n",
        );
        g.f.world.tagged_task("app:bolt", reads, "bolt");
        let s = g.f.sluice().as_peer(peer("a"));
        s.step("main").unwrap();
        s.make_branch("bolt/x", "main").unwrap().unwrap();
        g.f.world.on_remote("bolt/x");
        let b = Following { g };
        let id = b.submit_to_bolt("own", own);
        for _ in 0..10 {
            b.round_of_bolt();
        }
        assert_eq!(b.on("bolt/x", id).state, State::Landed);
        b.g.f.world.hold_runs(true);
        b
    }

    /// Work on `bolt/x` of `changes`, submitted to it from a worktree of
    /// its own: its number.
    fn submit_to_bolt(&self, name: &str, changes: &[(&str, &str)]) -> u64 {
        let w = format!("unit/{name}");
        self.g
            .f
            .world
            .session(&w, &w, &self.g.f.world.tip("bolt/x"));
        self.g.commit_in(&w, changes);
        let (code, out) =
            self.g
                .sluice(&["submit", "bolt/x", "--worktree", &w, "--no-wait", "--json"]);
        assert_eq!(code, 0, "{out}");
        last_document(&out)["id"].as_u64().expect("its number")
    }

    /// One round of `bolt/x`, and what it landed pushed to GitHub, whose
    /// pull request from `bolt/x` moves with it.
    fn round_of_bolt(&self) {
        let s = self.g.f.sluice().as_peer(peer("a"));
        s.step("bolt/x").unwrap();
        let tip = self.g.f.world.tip("bolt/x");
        self.g.gh().pushed("bolt/x", &tip.0).unwrap();
    }

    fn line(&self, branch: &str) -> Line {
        let snap = self.g.f.sluice().seams().state.read(branch).unwrap();
        Line::load(branch, snap).unwrap()
    }

    /// Submission `id` of `branch`, live or finished.
    fn on(&self, branch: &str, id: u64) -> Submission {
        let s = self.g.f.sluice();
        s.state_on(branch, id).unwrap().expect("the submission")
    }

    /// The run of `branch`'s combination of exactly `ids` ends.
    fn ends(&self, branch: &str, ids: &[u64]) {
        let line = self.line(branch);
        let c = line.doc.candidates.iter().find(|c| c.submissions == ids);
        let c = c.unwrap_or_else(|| panic!("{ids:?} in {:?}", line.doc.candidates));
        self.g.f.world.complete(&c.revision);
    }

    /// Work of `changes` submitted to `main`: its number.
    fn submit_to_main(&self, changes: &[(&str, &str)]) -> u64 {
        let w = self.g.session("other", changes);
        self.g.submitted(&w, &["--no-wait"]);
        self.g.step();
        let n = self.g.pull_from("unit/other").number;
        id_of(&self.g.of(n))
    }

    /// `bolt/x` submitted to `main` by a pull request from it, and under
    /// test there: the request's number and the submission's.
    fn request(&self) -> (u64, u64) {
        let (code, said) = self.g.submit_by_name("bolt/x", &["--no-wait"]);
        assert_eq!(code, 0, "{said}");
        self.g.step();
        let n = self.g.pull_from("bolt/x").number;
        let id = id_of(&self.g.of(n));
        assert_eq!(self.on("main", id).state, State::Testing);
        (n, id)
    }

    /// The one open take of `main` on `bolt/x`.
    fn take(&self) -> u64 {
        let line = self.line("bolt/x");
        let mut takes = line
            .subs
            .values()
            .filter(|s| s.from.worktree == "main" && !s.state.is_out());
        let take = takes.next().expect("a take of main").id;
        assert_eq!(takes.next(), None);
        take
    }

    /// Work of `changes` landed on `main`, and `bolt/x`'s pull request
    /// under test there, the take of that landing made as `made` says: the
    /// request's number, its submission's and the take's.
    fn submitted(&self, made: TakeMade, changes: &[(&str, &str)]) -> (u64, u64, u64) {
        let other = self.submit_to_main(changes);
        let before = (made == TakeMade::After).then(|| self.request());
        self.ends("main", &[other]);
        self.g
            .step_until("landed", |_| self.on("main", other).state == State::Landed);
        // The round of `bolt/x` queues the take before it forms anything.
        let s = self.g.f.sluice().as_peer(peer("a"));
        s.take_base("bolt/x").unwrap();
        let take = self.take();
        if made == TakeMade::Testing {
            self.round_of_bolt();
            assert_eq!(self.on("bolt/x", take).state, State::Testing);
        }
        let (n, id) = before.unwrap_or_else(|| self.request());
        (n, id, take)
    }

    /// `bolt/x`'s take waits, in no combination.
    fn waits(&self, take: u64, why: &str) {
        let line = self.line("bolt/x");
        assert_eq!(self.on("bolt/x", take).state, State::Waiting, "{why}");
        let held = |c: &Candidate| c.submissions.contains(&take);
        assert!(!line.doc.candidates.iter().any(held), "{why}: formed");
    }
}

/// `a-branchs-submission-to-its-base-and-a-take-into-it-never-run-at-once@f166d61f3617`:
/// `bolt/x`'s pull request is under test on `main`, which landed another
/// submission. The take of that landing waits, where a check of `bolt/x`
/// reads it and where none does, so that it would land beside; and where
/// it was queued or under test before the request was submitted, which is
/// taken in all the same. Rounds of `bolt/x` and of `main`'s intake later,
/// `bolt/x` has not moved, the submission is live under its number, and
/// the request is ready.
#[test]
fn a_take_waits_while_its_branchs_pull_request_is_queued() {
    use TakeMade::{After, Queued, Testing};
    // A take no check reads is never under test: it lands beside.
    for (reads, made) in [
        ("", After),
        ("x", After),
        ("", Queued),
        ("x", Queued),
        ("", Testing),
    ] {
        support::in_kit(move |kit| {
            let why = format!("reads {reads:?}, {made:?}");
            let b = Following::new(&kit, reads, &[("x.txt", "x\n")]);
            let (n, id, take) = b.submitted(made, &[("b.txt", "b\n")]);
            let bolt = b.g.f.world.tip("bolt/x");
            for _ in 0..3 {
                b.round_of_bolt();
                b.g.step();
            }
            assert_eq!(b.g.f.world.tip("bolt/x"), bolt, "{why}: bolt/x moved");
            b.waits(take, &why);
            let subs = b.g.of(n);
            assert_eq!(subs.len(), 1, "{why}: {subs:?}");
            assert_eq!(id_of(&subs), id, "{why}");
            assert_eq!(subs[0]["state"], "testing", "{why}");
            assert!(!b.g.is_draft(n), "{why}: a draft");
        });
    }
}

/// `a-branchs-submission-to-its-base-and-a-take-into-it-never-run-at-once@f166d61f3617`:
/// `bolt/x`'s pull request lands on `main` while its take waits, and the
/// next round of `bolt/x` withdraws the take for that landing.
#[test]
fn a_pull_requests_landing_withdraws_the_take_that_waits() {
    support::in_kit(|kit| {
        let b = Following::new(&kit, "", &[("x.txt", "x\n")]);
        let (_, id, take) = b.submitted(TakeMade::After, &[("b.txt", "b\n")]);
        let bolt = b.g.f.world.tip("bolt/x");
        b.round_of_bolt();
        b.waits(take, "before the landing");
        b.ends("main", &[id]);
        b.g.step_until("landed", |_| b.on("main", id).state == State::Landed);
        b.round_of_bolt();
        let gone = b.on("bolt/x", take);
        assert_eq!(gone.state, State::Withdrawn);
        assert_eq!(gone.withdrawn.unwrap().by, "landing");
        assert_eq!(b.g.f.world.tip("bolt/x"), bolt, "bolt/x moved");
    });
}

/// `a-branchs-submission-to-its-base-and-a-take-into-it-never-run-at-once@f166d61f3617`:
/// `bolt/x`'s pull request is blamed on `main` while its take waits, and
/// the next round of `bolt/x` forms the take.
#[test]
fn a_blamed_pull_request_lets_the_take_form() {
    support::in_kit(|kit| {
        let b = Following::new(&kit, "", &[("broken", "x\n")]);
        let (_, id, take) = b.submitted(TakeMade::After, &[("b.txt", "b\n")]);
        b.round_of_bolt();
        b.waits(take, "before the blame");
        b.ends("main", &[id]);
        b.g.step_until("blamed", |_| b.on("main", id).state == State::Failed);
        b.round_of_bolt();
        assert_eq!(b.on("bolt/x", take).state, State::Testing);
    });
}

/// A commit pushed to `bolt/x` withdraws its queued pull request's
/// submission and makes the request a draft, also while a take of `main`
/// waits behind it
/// (`sluice-submits-in-a-submitters-name-only-on-that-submitters-act@db9fbbf553c3`).
#[test]
fn a_pushed_commit_withdraws_a_request_a_take_waits_behind() {
    support::in_kit(|kit| {
        let b = Following::new(&kit, "", &[("x.txt", "x\n")]);
        let (n, id, _) = b.submitted(TakeMade::After, &[("b.txt", "b\n")]);
        b.g.moved_on_github(&[("more.txt", Some("more\n"))]);
        b.g.step();
        assert_eq!(b.on("main", id).state, State::Withdrawn);
        assert_eq!(b.g.of(n).len(), 1, "submitted again: {:?}", b.g.of(n));
        assert!(b.g.is_draft(n));
    });
}

/// A take that waits behind its branch's pull request holds no other entry
/// of the branch back: work no check of `bolt/x` reads, which conflicts
/// with the take, lands beside in the next round, where the take is queued
/// ahead of it and where the take's combination is still under test.
#[test]
fn a_take_that_waits_holds_no_other_entry_back() {
    // The gate reads `b.txt`, so a take that writes it is tested.
    for (made, landed) in [
        (TakeMade::Queued, &[("docs.txt", "main\n")][..]),
        (
            TakeMade::Testing,
            &[("docs.txt", "main\n"), ("b.txt", "b\n")][..],
        ),
    ] {
        support::in_kit(move |kit| {
            let b = Following::new(&kit, "b", &[("bolt.txt", "x\n")]);
            let (_, _, take) = b.submitted(made, landed);
            let docs = b.submit_to_bolt("docs", &[("docs.txt", "bolt\n")]);
            b.round_of_bolt();
            let s = b.on("bolt/x", docs);
            assert_eq!(s.state, State::Landed, "{made:?}");
            assert_eq!(s.beside, Some(Beside::Landed), "{made:?}");
            b.round_of_bolt();
            b.waits(take, &format!("{made:?}"));
        });
    }
}
