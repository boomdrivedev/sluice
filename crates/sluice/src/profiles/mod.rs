//! Binding each seam to a profile (52; ADR 0003). The only directory of
//! this crate that may name a tool (rule core.1).
//!
//! The profiles are `docs/plans/phase-1-integrations.md`'s: the branch is
//! bound to [`local_refs`], or [`pushed_refs`] where its policy names a
//! remote, through [`branches`]; the records to [`local_files`], the check to
//! [`checks`], the place to [`places`] and the driver to [`worktrunk`].

pub mod branches;
pub mod checks;
pub mod codebuild;
pub mod github;
pub mod local_files;
pub mod local_refs;
pub mod moon;
pub mod places;
pub mod pushed_refs;
pub mod records;
pub mod refusals;
pub mod remote_refs;
pub mod worktrunk;

use std::io::Write;
use std::path::{Path, PathBuf};
use std::process::Stdio;
use std::sync::Arc;

use anyhow::Result;
use sluice_seams::{Branch, Rev};

use crate::identity::Identity;
use crate::instance::Instance;
use crate::retry;

/// The tokens of sluice's identity on the forge a process holds, one for
/// each repository, which every binding given them shares on any thread:
/// sluice's host process holds one for its life, so no binding it makes
/// gets a repository's token while one it holds lasts (record 0108 as
/// amended 2026-11-19).
pub use github::app::Tokens;

/// The stores of the drives the host serves, which sluice's host process
/// holds and each binding it makes commits its writes through (the change
/// `sluice-keeps-a-store-for-each-drive-its-host-serves`, design D4).
pub use sluice_store::drive::Stores;
use sluice_store::Recorded;

/// The variables a multiplexer's pane names its session by, as the
/// driver profile reads them (51): what nothing started outside a pane
/// carries, sluice's host process among it (135; design D3).
#[cfg(test)]
pub fn session_variables() -> [&'static str; 2] {
    [worktrunk::herdr::PANE, worktrunk::herdr::SOCKET]
}

/// The profiles the walkthrough's setup names, for the repository holding
/// a directory.
pub struct Bound {
    pub checkout: places::Places,
    pub tests: checks::Checks,
    pub branch: branches::Branches,
    pub driver: Drivers,
    /// The branch's records, which a binding sluice host makes commits
    /// each write of to the store of the repository's drive; a binding
    /// with no stores has the records alone (the change
    /// `sluice-keeps-a-store-for-each-drive-its-host-serves`, design D4).
    pub state: Recorded<records::Records>,
    /// The pull request driver, which also takes pull requests in.
    pub pulls: Arc<github::pulls::Pulls>,
    /// 135: sluice's host process, reached through its socket, or, in its
    /// own repositories' tasks, read in place.
    pub host_process: Box<dyn crate::host_process::HostProcess>,
    /// The repository as every sluice made for it names it in its metrics,
    /// read once at the binding (rule core.66; design D3).
    pub repository: String,
}

/// The driver seam as an instance binds it: a pull request's place,
/// `pull/<n>`, to the pull request driver, and every other to worktrunk's
/// (C.5).
pub struct Drivers {
    worktrunk: worktrunk::Worktrunk,
    pulls: Arc<github::pulls::Pulls>,
}

impl sluice_seams::Driver for Drivers {
    fn session(&self, worktree: &str) -> Result<sluice_seams::Session> {
        match github::pulls::number(worktree) {
            Some(_) => self.pulls.session(worktree),
            None => self.worktrunk.session(worktree),
        }
    }

    /// 51: a folder is never a pull request's place, so worktrunk's reads
    /// who collects there (C.5; record 0099).
    fn recipient(&self, folder: &str) -> Result<Option<sluice_seams::Submitter>> {
        self.worktrunk.recipient(folder)
    }

    /// 124: a branch named is no pull request's place, so worktrunk's
    /// names its submitter (C.5).
    fn named(&self, branch: &str) -> Result<sluice_seams::Submitter> {
        self.worktrunk.named(branch)
    }

    fn notify(&self, n: &sluice_seams::Notification) -> Result<sluice_seams::Delivery> {
        match github::pulls::number(&n.to.worktree) {
            Some(_) => self.pulls.notify(n),
            None => self.worktrunk.notify(n),
        }
    }
}

/// What a binding is made with beside its folder and its settings: the
/// `sluice` executable that supervises check runs, the policy of each call
/// to a remote, the store of its identity's tokens, the drives' stores
/// where it is given them, and the programs its profiles run.
struct Parts<'a> {
    program: PathBuf,
    retry: Arc<retry::Policy>,
    tokens: &'a Tokens,
    stores: Option<&'a Arc<Stores>>,
    programs: &'a crate::programs::Programs,
}

impl Bound {
    /// Bind the repository holding `dir`, a worktree or a git directory,
    /// for this executable and this instance's settings, every call to a
    /// remote under the command's `retry` policy (134), each program run
    /// through `programs`.
    pub fn open(
        dir: &Path,
        retry: Arc<retry::Policy>,
        programs: &crate::programs::Programs,
    ) -> Result<Self> {
        Bound::open_with(
            dir,
            std::env::current_exe()?,
            Instance::read()?,
            retry,
            programs,
        )
    }

    /// `program` is the `sluice` executable that supervises check runs.
    pub fn open_with(
        dir: &Path,
        program: PathBuf,
        instance: Instance,
        retry: Arc<retry::Policy>,
        programs: &crate::programs::Programs,
    ) -> Result<Self> {
        Bound::open_holding(
            dir,
            program,
            instance,
            retry,
            &Tokens::default(),
            None,
            programs,
        )
    }

    /// As [`Bound::open_with`], its identity holding its tokens in
    /// `tokens`, which other bindings of this process hold theirs in too
    /// (record 0108 as amended 2026-11-19), and each write of its records
    /// committed to its drive's store among `stores`, where it is given
    /// them, as sluice's host process gives each binding it makes. Each
    /// program of its profiles runs through `programs` (the change
    /// `sluice-runs-on-the-residents-skeleton`).
    pub fn open_holding(
        dir: &Path,
        program: PathBuf,
        instance: Instance,
        retry: Arc<retry::Policy>,
        tokens: &Tokens,
        stores: Option<&Arc<Stores>>,
        programs: &crate::programs::Programs,
    ) -> Result<Self> {
        Bound::bind(
            dir,
            instance,
            false,
            Parts {
                program,
                retry,
                tokens,
                stores,
                programs,
            },
        )
    }

    /// 124: bind the repository holding `dir` for branch protection, as
    /// `sluice host` judges what the hook sends: the host's settings and
    /// each policy read only as far as guarding needs, every other field
    /// passed over (ADR 0059), every call to a remote under `retry` (134),
    /// its identity holding its tokens in `tokens` (record 0108 as amended
    /// 2026-11-19), and each write of its records committed to its drive's
    /// store among `stores`.
    pub fn guarding(
        dir: &Path,
        program: PathBuf,
        retry: Arc<retry::Policy>,
        tokens: &Tokens,
        stores: &Arc<Stores>,
        programs: &crate::programs::Programs,
    ) -> Result<Self> {
        Bound::bind(
            dir,
            Instance::guarding()?,
            true,
            Parts {
                program,
                retry,
                tokens,
                stores: Some(stores),
                programs,
            },
        )
    }

    fn bind(dir: &Path, instance: Instance, guarding: bool, parts: Parts<'_>) -> Result<Self> {
        let Parts {
            program,
            retry,
            tokens,
            stores,
            programs,
        } = parts;
        // C.4: the app the host names is sluice's identity on GitHub, and
        // C.5: what reads and posts pull requests there, holding its
        // tokens where `tokens` says (record 0108 as amended 2026-11-19).
        let app = match &instance.forge {
            Some(f) => Some(Arc::new(
                github::App::open(f, retry.clone(), programs.clone())?.holding(tokens.clone()),
            )),
            None => None,
        };
        let app_for_pool = app.clone();
        let identity = app
            .clone()
            .map(|a| (a as Arc<dyn Identity>, program.clone()));
        let forge = app.map(|a| a as Arc<dyn github::Forge>);
        let branch =
            branches::Branches::open_as(dir, identity.clone(), retry.clone(), programs.clone())?;
        let common = branch.common_dir()?;
        // Rule core.66: the repository each metric names, read once.
        let repository = branch.local().repository_name()?;
        // 136: each branch's open pull requests asked for at the host's
        // interval, what was read of them kept in the host's state.
        let discovery = instance
            .forge
            .as_ref()
            .map_or(crate::instance::DISCOVERY, |f| f.discovery);
        // 72, 137: this host as its peers name it, and its lease, for the
        // branches it keeps on their remotes, whose pull requests it alone
        // takes in (design D21).
        let peer = sluice_core::Peer {
            name: instance.peers.name.clone().unwrap_or_else(checks::hostname),
            repository: repository.clone(),
            lease: instance.peers.lease,
            alive: instance.peers.alive,
            signer: instance.signing.as_ref().map(|s| s.signer.clone()),
            systems: instance.systems.clone(),
            expire_after: instance.expire_after,
        };
        let pulls = Arc::new(github::pulls::Pulls::new(
            Arc::new(github::request_refs::GitRefs::new(
                branch.git_dir(),
                identity.clone(),
                retry.clone(),
                programs.clone(),
            )),
            &common,
            forge,
            github::kept::Kept::new(&crate::instance::state_dir()?),
            discovery,
            peer,
        ));
        // 51: the host a session's submit is recorded on, as its peers
        // name it.
        let host = instance.peers.name.clone().unwrap_or_else(checks::hostname);
        // C.6, record 0122: a branch's records are in the home its records
        // name, and, where none does, on its remote when its policy names
        // signers and this host's own files otherwise.
        let state = records::Records::new(
            &common,
            branches::Branches::open_as(dir, identity.clone(), retry.clone(), programs.clone())?,
            instance.signing.clone(),
        )
        .as_host(&host);
        let state = if guarding { state.guarding() } else { state };
        let state = match stores {
            Some(stores) => Recorded::new(state, &repository, stores.clone()),
            None => Recorded::alone(state),
        };
        let jobs = instance.jobs();
        let caches = instance.caches.clone();
        Ok(Bound {
            // A session's place's release command is the check seam's to
            // build, and the end of a preview's containers the check seam's
            // to make, at each engine a run's is looked for at; the binding
            // hands both over (rule core.2; record 0121).
            checkout: {
                let runs = crate::runs::Runs::new(&common, program.clone(), programs.clone());
                let releasing = programs.clone();
                let places = places::Places::new(
                    &common,
                    std::sync::Arc::new(places::GitWorktrees::new(&common, programs.clone())),
                    std::sync::Arc::new(runs),
                )
                .with_release(
                    Box::new(checks::names_release),
                    Box::new(move |place, tests, limits, dir| {
                        checks::release_request(
                            place, tests, limits, jobs, &caches, dir, &releasing,
                        )
                    }),
                )
                .with_containers(Box::new(|place| {
                    checks::end_containers(&checks::engine_endpoints(), place)
                }));
                // 35 as amended: the tests' directory standing for the
                // user's, where they name one.
                match std::env::var_os(places::USER_SCRATCH_VAR).filter(|d| !d.is_empty()) {
                    Some(dir) => places.with_scratch_root(dir.into()),
                    None => places,
                }
            },
            tests: {
                let (aws, alive) = (instance.aws.clone(), instance.peers.alive);
                let checks = checks::Checks::new(&common, program, instance, programs.clone());
                // 88: with sluice's app, GitHub Actions is a pool this host
                // can start runs on; the binding hands it over (core.2).
                let checks = match &app_for_pool {
                    Some(app) => checks.with_pool(
                        "github",
                        Box::new(github::actions::Actions::new(app.clone(), dir)),
                    ),
                    None => checks,
                };
                // Record 0119 (design D5 of the change
                // `a-codebuild-fleet-runs-a-queues-checks`): a CodeBuild
                // fleet always, its credentials found at each call by the
                // host's AWS chain; its run builds read the repository with
                // a token of sluice's app, which a host with none cannot buy.
                let reader = app_for_pool.clone().map(|app| {
                    let dir = dir.to_path_buf();
                    Box::new(move |remote: Option<&str>| {
                        let remote = remote.unwrap_or("origin");
                        let url = pushed_refs::remote_url(&dir, remote)?;
                        let repo = github::Repo::from_url(&url).ok_or_else(|| {
                            anyhow::anyhow!("{remote} ({url}) is no repository on GitHub")
                        })?;
                        Ok(app.reading(&repo)?.secret)
                    }) as codebuild::Reader
                });
                let calls = retry.clone();
                checks.with_pool(
                    "codebuild",
                    Box::new(codebuild::CodeBuild::new(
                        Box::new(move |region| {
                            Arc::new(codebuild::sdk::Sdk::new(
                                codebuild::sdk::Chain::of(&aws),
                                region,
                                calls.clone(),
                            )) as Arc<dyn codebuild::aws::Aws>
                        }),
                        reader,
                        &common,
                        &crate::instance::state_dir()?,
                        alive,
                    )),
                )
            },
            branch,
            driver: Drivers {
                worktrunk: worktrunk::Worktrunk::new(host, programs.clone()),
                pulls: pulls.clone(),
            },
            state,
            pulls,
            host_process: Box::new(crate::host_process::Socketed::default()),
            repository,
        })
    }

    pub fn seams(&self) -> sluice_core::Seams<'_> {
        sluice_core::Seams {
            checkout: &self.checkout,
            tests: &self.tests,
            branch: &self.branch,
            driver: &self.driver,
            state: &self.state,
        }
    }
}

/// `sluice forge check [<branch>]`: whether sluice's identity on the
/// forge `branch`'s remote is on is set up so only sluice may move the
/// branch there (C.4 pushed refs). `branch` defaults to the one checked
/// out in `dir`. Says each thing checked, or with `json` one document of
/// them; exits 1 when any fails.
pub fn forge_check(
    dir: &Path,
    branch: Option<&str>,
    json: bool,
    out: &mut dyn Write,
    retry: Arc<retry::Policy>,
    programs: &crate::programs::Programs,
) -> Result<i32> {
    let branch = match branch {
        Some(b) => b.to_string(),
        None => checked_out(dir, programs)?,
    };
    let found = forge_findings(dir, &branch, retry, programs)?;
    told(&branch, &found, json, out)
}

/// What `sluice forge check` says of `branch`'s findings `found`, each on
/// a line or with `json` one document of them, and its exit: 1 when any
/// fails.
fn told(
    branch: &str,
    found: &[github::check::Finding],
    json: bool,
    out: &mut dyn Write,
) -> Result<i32> {
    let ok = found.iter().all(|f| f.ok);
    if json {
        let checks: Vec<serde_json::Value> = found
            .iter()
            .map(|f| serde_json::json!({ "ok": f.ok, "message": f.what }))
            .collect();
        writeln!(
            out,
            "{}",
            crate::json::line(&serde_json::json!({ "branch": branch, "ok": ok, "checks": checks }))
        )?;
    } else {
        for f in found {
            writeln!(
                out,
                "{}  {}",
                if f.ok { "ok    " } else { "failed" },
                f.what
            )?;
        }
    }
    Ok(if ok { 0 } else { 1 })
}

/// Each thing `sluice forge check` checks for `branch`, up to the first
/// that stops the rest, on this host's settings, its app opened from them
/// and the operator's own token.
fn forge_findings(
    dir: &Path,
    branch: &str,
    retry: Arc<retry::Policy>,
    programs: &crate::programs::Programs,
) -> Result<Vec<github::check::Finding>> {
    let instance = match Instance::read() {
        Ok(i) => i,
        Err(e) => {
            return Ok(vec![github::check::Finding {
                ok: false,
                what: format!("{e:#}"),
            }])
        }
    };
    let open =
        |forge: &crate::instance::Forge| github::App::open(forge, retry.clone(), programs.clone());
    findings(
        dir,
        branch,
        &instance,
        &open,
        &|| operator_token(programs),
        retry.clone(),
        programs,
    )
}

/// [`forge_findings`] on the host's settings `instance`, its app opened by
/// `open` and the operator's token given by `operator`.
fn findings(
    dir: &Path,
    branch: &str,
    instance: &Instance,
    open: &dyn Fn(&crate::instance::Forge) -> Result<github::App>,
    operator: &dyn Fn() -> Option<String>,
    retry: Arc<retry::Policy>,
    programs: &crate::programs::Programs,
) -> Result<Vec<github::check::Finding>> {
    let mut found = Vec::new();
    let mut said = |ok: bool, what: String| found.push(github::check::Finding { ok, what });
    let Some(forge) = &instance.forge else {
        said(
            false,
            "the host's config has no [forge] table: sluice pushes with this host's own credentials"
                .into(),
        );
        return Ok(found);
    };
    let branches = branches::Branches::open_as(dir, None, retry.clone(), programs.clone())?;
    let remote = match branches.remote(branch)? {
        Some(r) => Some(r),
        // A bolt not yet made is checked before it is: its rules on the
        // forge are read by name, and its remote from main's policy.
        None => {
            let r = branches.remote_if_made_from(branch, "main")?;
            if r.is_some() {
                said(
                    true,
                    format!("{branch} is not made yet; main's policy puts it on its remote"),
                );
            }
            r
        }
    };
    let Some(remote) = remote else {
        said(false, format!("{branch}'s policy names no remote"));
        return Ok(found);
    };
    let url = pushed_refs::remote_url(dir, &remote)?;
    let Some(repo) = github::Repo::from_url(&url) else {
        said(
            false,
            format!("{branch}'s remote {remote} ({url}) is on no forge sluice has an identity on"),
        );
        return Ok(found);
    };
    let app = match open(forge) {
        Ok(a) => a,
        Err(e) => {
            said(false, format!("{e:#}"));
            return Ok(found);
        }
    };
    // Under a credential command, the check's first finding, that the
    // command gives a token, does this work (record 0108).
    if let crate::instance::Source::Key(key) = &forge.source {
        said(true, format!("[forge] key {} reads", key.display()));
    }
    let operator = operator();
    found.extend(github::check::check(
        &app,
        &repo,
        branch,
        operator.as_deref(),
    ));
    // Record 0119 (design D14): each pool on GitHub the policy names at
    // the branch's revision, as `sluice init actions` sets it up.
    match whole_policy(&branches, branch) {
        Ok(None) => {}
        Ok(Some(policy)) => {
            for pool in policy.pools.iter().filter(|p| p.kind.0 == "github") {
                let wants = github::workflows::sluice(crate::VERSION, &pool.runners);
                let signer = policy.signers.get(&pool.signer).map(|s| &s.identity);
                found.extend(github::check::pool(&app, &repo, pool, signer, &wants));
            }
        }
        Err(e) => found.push(github::check::Finding {
            ok: false,
            what: format!("{e:#}"),
        }),
    }
    Ok(found)
}

/// The policy `sluice forge check` reads `branch`'s pools from: read
/// whole, at the branch's revision as this host holds it, with no fetch
/// (56; rule core.15), or at main's for a branch not yet made, which it is
/// made from; `None` where that revision holds no policy. Routing's
/// reading, [`branches::Branches::policy_of`], passes the pools over
/// (record 0069), so it is never read for them (record 0119 as amended
/// 2026-11-18). A policy that cannot be read whole is refused, naming the
/// revision and that its pools went unread.
fn whole_policy(
    branches: &branches::Branches,
    branch: &str,
) -> Result<Option<sluice_core::policy::Policy>> {
    let (name, rev) = match branches.held(branch)? {
        Some(rev) => (branch, rev),
        None => match branches.held("main")? {
            Some(rev) => ("main", rev),
            None => return Ok(None),
        },
    };
    let Some(bytes) = branches.file_at(&rev, sluice_core::policy::POLICY_PATH)? else {
        return Ok(None);
    };
    std::str::from_utf8(&bytes)
        .map_err(anyhow::Error::from)
        .and_then(sluice_core::policy::Policy::parse)
        .map(Some)
        .map_err(|e| {
            e.context(format!(
                "{name}'s policy at {} is refused, so its pools are not read",
                rev.short()
            ))
        })
}

/// The repository's default branch, the branch its common directory's
/// HEAD names, a bare repository's or the main checkout's, with its
/// revision in the host's own refs, never fetched: one reading for the
/// overview's order (ADR 0036), the remotes that may hold records and the
/// branches that take pull requests. `None` when HEAD names no branch.
/// Read with no process (129).
pub(crate) fn default_branch(
    local: &local_refs::LocalRefs,
) -> Result<Option<(String, Option<Rev>)>> {
    let Some(branch) = local.default_branch()? else {
        return Ok(None);
    };
    let at = local.read_ref(&format!("refs/heads/{branch}"))?;
    Ok(Some((branch, at)))
}

/// Whether any of `tips` has the policy file (129; rule core.27): a
/// policy in history, in a tag or in a working copy alone is none a branch
/// holds. Read with no process, the first tip holding it ending the
/// reading.
fn holds_policy(local: &local_refs::LocalRefs, tips: &[Rev]) -> Result<bool> {
    for tip in tips {
        if local
            .read_file(tip, sluice_core::policy::POLICY_PATH)?
            .is_some()
        {
            return Ok(true);
        }
    }
    Ok(false)
}

/// Whether the repository whose git directory is `dir` is gone (129): the
/// directory holds no `HEAD` file or no `objects` folder, as git reads a git
/// directory. A git directory removed or moved away is gone, and so is a
/// directory made again at its path that holds no repository, as a round in
/// flight makes when it writes its records there after the directory went.
pub fn repository_gone(dir: &Path) -> bool {
    !dir.join("HEAD").is_file() || !dir.join("objects").is_dir()
}

/// The top of the git worktree holding `dir`, as git run through
/// `programs` prints it; `None` where git finds no worktree, as in a bare
/// repository's git directory.
pub fn worktree_top(dir: &Path, programs: &crate::programs::Programs) -> Result<Option<String>> {
    let mut command = programs.git();
    command
        .args(["rev-parse", "--show-toplevel"])
        .current_dir(dir)
        .env_remove("GIT_DIR")
        .env_remove("GIT_WORK_TREE")
        .stdin(Stdio::null())
        .stderr(Stdio::null());
    let out = programs.output("git", command)?;
    let top = String::from_utf8_lossy(&out.stdout).trim().to_string();
    if !out.status.success() || top.is_empty() {
        return Ok(None);
    }
    Ok(Some(top))
}

/// The commit that `rev` names, read by git run through `programs` in
/// `folder`, or `None` where it names no commit.
fn revision_in(
    folder: &Path,
    rev: &str,
    programs: &crate::programs::Programs,
) -> Result<Option<String>> {
    let mut command = programs.git();
    command
        .current_dir(folder)
        .args(["rev-parse", "--verify", "--quiet", "--end-of-options"])
        .arg(format!("{rev}^{{commit}}"))
        .env_remove("GIT_DIR")
        .env_remove("GIT_WORK_TREE")
        .stdin(Stdio::null())
        .stderr(Stdio::null());
    let out = programs.output("git", command)?;
    let full = String::from_utf8_lossy(&out.stdout).trim().to_string();
    Ok((out.status.success() && !full.is_empty()).then_some(full))
}

/// The branch checked out in `dir`, as git run through `programs` says.
fn checked_out(dir: &Path, programs: &crate::programs::Programs) -> Result<String> {
    let mut command = programs.git();
    command
        .current_dir(dir)
        .args(["symbolic-ref", "--short", "-q", "HEAD"])
        .stdin(Stdio::null());
    let out = programs.output("git", command)?;
    let name = String::from_utf8_lossy(&out.stdout).trim().to_string();
    if !out.status.success() || name.is_empty() {
        anyhow::bail!("no branch is checked out here: name one");
    }
    Ok(name)
}

/// The operator's own GitHub token: `GH_TOKEN`, `GITHUB_TOKEN`, or the one
/// `gh` holds, asked without a prompt through `programs`, the command's
/// child call.
fn operator_token(programs: &crate::programs::Programs) -> Option<String> {
    for var in ["GH_TOKEN", "GITHUB_TOKEN"] {
        if let Ok(t) = std::env::var(var) {
            if !t.is_empty() {
                return Some(t);
            }
        }
    }
    let mut command = programs.command("gh");
    command
        .args(["auth", "token"])
        .env("GH_PROMPT_DISABLED", "1");
    let out = programs.output("gh", command).ok()?;
    let t = String::from_utf8_lossy(&out.stdout).trim().to_string();
    (out.status.success() && !t.is_empty()).then_some(t)
}

impl crate::exec::Host for Bound {
    fn host_process(&self) -> &dyn crate::host_process::HostProcess {
        &*self.host_process
    }

    fn reserved(&self) -> usize {
        self.tests.instance().reserved
    }

    fn peer(&self) -> sluice_core::Peer {
        let i = self.tests.instance();
        sluice_core::Peer {
            name: i.peers.name.clone().unwrap_or_else(checks::hostname),
            repository: self.repository.clone(),
            lease: i.peers.lease,
            alive: i.peers.alive,
            signer: i.signing.as_ref().map(|s| s.signer.clone()),
            systems: i.systems.clone(),
            expire_after: i.expire_after,
        }
    }

    fn worktree(&self, dir: &str) -> Result<String> {
        let path = std::fs::canonicalize(crate::caller::path(dir))?;
        path.to_str()
            .map(str::to_string)
            .ok_or_else(|| anyhow::anyhow!("{} is not UTF-8", path.display()))
    }

    fn working_copy(&self, dir: &str) -> Result<Option<String>> {
        match worktree_top(&crate::caller::path(dir), self.tests.runs().programs())? {
            Some(top) => self.worktree(&top).map(Some),
            None => Ok(None),
        }
    }

    fn lock_sessions(&self) -> Result<Box<dyn std::any::Any>> {
        Ok(Box::new(self.tests.host_sessions()?.lock()?))
    }

    fn begin_session(
        &self,
        held: &dyn std::any::Any,
        run: &crate::sessions::SessionRun,
    ) -> Result<()> {
        let held = held
            .downcast_ref::<crate::sessions::SessionsLock>()
            .ok_or_else(|| anyhow::anyhow!("the host's session runs are not locked"))?;
        self.tests.host_sessions()?.begin(held, run)
    }

    fn end_session(&self, worktree: &str) -> Result<()> {
        self.tests.host_sessions()?.end(worktree)
    }

    fn session_tasks(&self, worktree: &str, tasks: &[sluice_seams::TaskProgress]) -> Result<()> {
        self.tests.host_sessions()?.keep_tasks(worktree, tasks)
    }

    fn run_dir(&self, run: &sluice_seams::RunHandle) -> Option<PathBuf> {
        Some(self.tests.runs().dir(&run.0))
    }

    fn end_run(&self, run: &sluice_seams::RunHandle) -> Result<()> {
        self.tests.runs().end(&run.0)
    }

    fn revision(&self, rev: &str) -> Result<Option<String>> {
        // In the folder its caller runs in: a request's in `sluice host`
        // (the change `sluice-host-makes-each-change`, design D1).
        revision_in(&crate::caller::folder()?, rev, self.tests.runs().programs())
    }

    fn name(&self) -> String {
        checks::hostname()
    }

    fn repository(&self) -> Result<String> {
        Ok(self.branch.common_dir()?.to_string_lossy().into_owned())
    }

    fn repository_gone(&self, repository: &str) -> bool {
        repository_gone(Path::new(repository))
    }

    fn tips(&self) -> Result<Vec<Rev>> {
        self.branch.local().tips()
    }

    fn holds_policy(&self, tips: &[Rev]) -> Result<bool> {
        holds_policy(self.branch.local(), tips)
    }

    fn next_pass(&self) {
        self.branch.next_pass();
        self.state.next_pass();
        self.pulls.next_pass();
    }

    fn default_branch(&self) -> Result<Option<sluice_core::overview::OrderFrom>> {
        // Its revision here, never fetched: the overview reads it only when
        // the branch has no records.
        Ok(default_branch(self.branch.local())?
            .map(|(branch, local)| sluice_core::overview::OrderFrom { branch, local }))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// 129: a repository is there until its git directory is removed, and
    /// a directory made again at its path that holds no repository is gone
    /// too (the change `a-gone-repository-is-told-as-gone`).
    #[test]
    fn a_repository_is_gone_once_its_git_directory_holds_none() {
        crate::in_kit(|kit, _| {
            let dir = kit.state().join("gone");
            std::fs::create_dir_all(dir.join("objects")).unwrap();
            std::fs::write(dir.join("HEAD"), "ref: refs/heads/main\n").unwrap();
            assert!(!repository_gone(&dir));
            std::fs::remove_dir_all(&dir).unwrap();
            assert!(repository_gone(&dir));
            std::fs::create_dir_all(dir.join("sluice/main")).unwrap();
            assert!(repository_gone(&dir), "a folder of records alone");
            std::fs::remove_dir_all(&dir).unwrap();
        })
    }

    /// git's answer, as `git` exits with `code` printing `stdout`.
    fn git_says(code: i32, stdout: &str) -> std::process::Output {
        use std::os::unix::process::ExitStatusExt as _;
        std::process::Output {
            status: std::process::ExitStatus::from_raw(code << 8),
            stdout: stdout.as_bytes().to_vec(),
            stderr: Vec::new(),
        }
    }

    /// What git was asked: each command line, with the folder it was
    /// asked in.
    type Asked = std::sync::Arc<std::sync::Mutex<Vec<(Vec<String>, Option<PathBuf>)>>>;

    /// A fake whose git notes each command line it is asked, with the
    /// folder it is asked in, and gives one answer to all.
    fn asking_git(code: i32, stdout: &'static str) -> (Asked, Arc<crate::runs::fake::Host>) {
        let asked = Asked::default();
        let kept = asked.clone();
        let fake = crate::runs::fake::Host::new();
        fake.running(move |c: &std::process::Command, _: Option<&[u8]>| {
            let words = c
                .get_args()
                .map(|a| a.to_string_lossy().into_owned())
                .collect();
            kept.lock()
                .unwrap()
                .push((words, c.get_current_dir().map(Path::to_path_buf)));
            Ok(git_says(code, stdout))
        });
        (asked, fake)
    }

    /// A worktree's top is what git prints for it; a folder in no
    /// worktree, a bare repository's among them, where git refuses or
    /// prints nothing, has none (equip's and exec's working copy).
    #[test]
    fn a_folder_in_no_worktree_has_no_top() {
        crate::in_kit(|_kit, _| {
            let (asked, git) = asking_git(0, "/work/tree\n");
            let top = worktree_top(Path::new("/work/tree/a"), &git.programs());
            assert_eq!(top.unwrap().as_deref(), Some("/work/tree"));
            assert_eq!(
                asked.lock().unwrap().as_slice(),
                [(
                    vec!["rev-parse".to_string(), "--show-toplevel".to_string()],
                    Some(PathBuf::from("/work/tree/a"))
                )]
            );
            for (code, stdout) in [(128, ""), (0, ""), (0, "\n")] {
                let (_, git) = asking_git(code, stdout);
                let top = worktree_top(Path::new("/bare.git"), &git.programs());
                assert_eq!(top.unwrap(), None, "git exits {code} printing {stdout:?}");
            }
        })
    }

    /// A revision reads as the commit git names for it, asked in the
    /// caller's folder; one git cannot verify as a commit, a revision no
    /// branch or commit has among them, reads as none.
    #[test]
    fn a_revision_reads_as_the_commit_git_verifies() {
        crate::in_kit(|_kit, _| {
            let full = "0123456789abcdef0123456789abcdef01234567";
            let (asked, git) = asking_git(0, "0123456789abcdef0123456789abcdef01234567\n");
            let read = revision_in(Path::new("/work/tree"), "-main", &git.programs());
            assert_eq!(read.unwrap().as_deref(), Some(full));
            let words = |w: &[&str]| w.iter().map(|w| w.to_string()).collect::<Vec<_>>();
            assert_eq!(
                asked.lock().unwrap().as_slice(),
                [(
                    words(&[
                        "rev-parse",
                        "--verify",
                        "--quiet",
                        "--end-of-options",
                        "-main^{commit}"
                    ]),
                    Some(PathBuf::from("/work/tree"))
                )],
                "a revision that starts with a dash is never read as an option"
            );
            for (code, stdout) in [(1, ""), (0, "")] {
                let (_, git) = asking_git(code, stdout);
                let read = revision_in(Path::new("/w"), "nowhere", &git.programs());
                assert_eq!(read.unwrap(), None, "git exits {code} printing {stdout:?}");
            }
        })
    }

    // `sluice forge check` over a repository built with gix and the fake
    // GitHub in this process (C.4 pushed refs; record 0119, design D14).

    use crate::profiles::github::fake::api::testing::{skipping, KEY};
    use crate::profiles::github::fake::api::{json as answer, Answering, Api};
    use crate::scratch_repo::ScratchRepo;
    use serde_json::json;

    /// A policy naming a pool on GitHub Actions, `forge`, and its signer,
    /// for `main` and for feature branches made from it.
    const POOL_POLICY: &str = "[tests]\nrunner = \"moon\"\n\n[branches.main]\nrequired = [\"#gate\"]\nremote = \"origin\"\n\
         \n[branches.\"feature/*\"]\nrequired = [\"#gate\"]\nremote = \"origin\"\n\
         \n[systems]\nlinux-x64 = { os = \"linux\", arch = \"x86_64\" }\n\
         \n[signers.forge]\ngithub = { workflow = \".github/workflows/sluice.yml\", ref = \"refs/heads/main\" }\n\
         \n[pools.forge]\ngithub = { workflow = \".github/workflows/sluice.yml\" }\nsigner = \"forge\"\n\
         runners = { linux-x64 = \"ubuntu-24.04\" }\n";

    /// A repository whose `main`, here and as last fetched from `origin`
    /// on GitHub, holds `policy`.
    fn on_github(kit: &weir_resident::kit::Kit, name: &str, policy: &str) -> ScratchRepo {
        let repo = ScratchRepo::new(kit.state(), name);
        let main = repo.commit(&[], &[(sluice_core::policy::POLICY_PATH, policy)]);
        repo.set_ref("refs/heads/main", &main);
        repo.set_ref("refs/remotes/origin/main", &main);
        repo.config("[remote \"origin\"]\n\turl = https://github.com/o/r.git\n");
        repo
    }

    /// GitHub as the app's key reaches it, the app installed to write all
    /// it needs and the one bypass of `main`'s ruleset, its pool's workflow
    /// on `main` as `workflow` holds it, and only `main` may use its
    /// `sluice` environment.
    fn github(kit: &weir_resident::kit::Kit, workflow: Option<String>) -> Api {
        use base64::Engine;
        let now = crate::kit_clock(kit);
        let workflow = workflow.map(|w| base64::engine::general_purpose::STANDARD.encode(w));
        Api::start(move |r| {
            let path = r.path.as_str();
            if path == "/repos/o/r/installation" {
                let permissions = json!({
                    "contents": "write", "workflows": "write", "checks": "write",
                    "pull_requests": "write", "actions": "write", "metadata": "read",
                });
                return answer(
                    200,
                    json!({ "id": 7, "app_id": 4242, "permissions": permissions }),
                );
            }
            if path == "/app/installations/7/access_tokens" {
                let ends = now() + chrono::TimeDelta::hours(1);
                return answer(
                    201,
                    json!({
                        "token": "token-1", "expires_at": ends.to_rfc3339(),
                        "permissions": { "contents": "write", "metadata": "read" },
                        "repository_selection": "selected",
                        "repositories": [{ "full_name": "o/r" }],
                    }),
                );
            }
            if path.starts_with("/repos/o/r/rules/branches/") {
                return answer(200, json!([{ "type": "update", "ruleset_id": 11 }]));
            }
            if path.starts_with("/repos/o/r/rulesets/11") {
                let mut set = json!({ "id": 11, "name": "ruleset 11" });
                if r.header("Authorization") == Some("Bearer operator") {
                    set["bypass_actors"] = json!([
                        { "actor_id": 4242, "actor_type": "Integration", "bypass_mode": "always" }
                    ]);
                }
                return answer(200, set);
            }
            match (path, &workflow) {
                ("/repos/o/r/contents/.github/workflows/sluice.yml?ref=main", Some(w)) => answer(
                    200,
                    json!({ "type": "file", "encoding": "base64", "content": w }),
                ),
                ("/repos/o/r/environments/sluice", _) => answer(
                    200,
                    json!({
                        "name": "sluice",
                        "deployment_branch_policy": {
                            "protected_branches": false, "custom_branch_policies": true
                        },
                    }),
                ),
                ("/repos/o/r/environments/sluice/deployment-branch-policies", _) => answer(
                    200,
                    json!({ "total_count": 1, "branch_policies": [{ "name": "main", "type": "branch" }] }),
                ),
                _ => answer(404, json!({ "message": "Not Found" })),
            }
        })
    }

    /// A host whose `[forge]` names app 4242 and its key, or no `[forge]`.
    fn host(forge: bool) -> Instance {
        let mut instance = Instance::from_text("", None, 4, 4, None).unwrap();
        instance.forge = forge.then(|| crate::instance::Forge {
            app_id: 4242,
            source: crate::instance::Source::Key("/etc/sluice/app.pem".into()),
            discovery: std::time::Duration::from_secs(60),
        });
        instance
    }

    /// What `sluice forge check <branch>` finds in `repo` on `host`, its app
    /// on `api`, the operator's token `operator`.
    fn checked(
        kit: &weir_resident::kit::Kit,
        repo: &ScratchRepo,
        branch: &str,
        host: &Instance,
        api: &Api,
    ) -> Vec<github::check::Finding> {
        let open = |_: &crate::instance::Forge| {
            Ok(github::App::new(
                4242,
                KEY,
                api.url(),
                Box::new(crate::kit_clock(kit)),
                skipping(),
            )?
            .answered_by(api.answerer()))
        };
        findings(
            repo.path(),
            branch,
            host,
            &open,
            &|| Some("operator".into()),
            skipping(),
            &crate::kit_programs(kit),
        )
        .unwrap()
    }

    /// What the check says of `found` for `branch`, and its exit.
    fn said(branch: &str, found: &[github::check::Finding], json: bool) -> (i32, String) {
        let mut out = Vec::new();
        let code = told(branch, found, json, &mut out).unwrap();
        (code, String::from_utf8(out).unwrap())
    }

    /// `sluice forge check main` exits 1 on a host with no `[forge]`,
    /// saying so in its line and in its document, and asks GitHub nothing.
    #[test]
    fn a_host_with_no_forge_table_fails_the_check() {
        crate::in_kit(|kit, _| {
            let repo = on_github(&kit, "forge-check-no-forge", POOL_POLICY);
            let api = github(&kit, None);
            let found = checked(&kit, &repo, "main", &host(false), &api);
            let (code, lines) = said("main", &found, false);
            assert_eq!(code, 1, "{lines}");
            assert!(
                lines.starts_with("failed  the host's config has no [forge] table"),
                "{lines}"
            );
            let (code, doc) = said("main", &found, true);
            assert_eq!(code, 1);
            let doc: serde_json::Value = serde_json::from_str(&doc).unwrap();
            assert_eq!(
                (&doc["branch"], &doc["ok"]),
                (&json!("main"), &json!(false))
            );
            assert_eq!(doc["checks"][0]["ok"], false);
            assert!(
                doc["checks"][0]["message"]
                    .as_str()
                    .unwrap()
                    .contains("no [forge] table"),
                "{doc}"
            );
            assert!(api.requests().is_empty(), "{:?}", api.requests());
        })
    }

    /// satisfies: record 0119 (design D14, as amended 2026-11-18); the
    /// forge-identity spec's "The workflow and the policy disagree":
    /// `sluice forge check` reads the pool from the policy read whole at
    /// the branch's revision, or at main's for a branch not yet made, and
    /// names each of its lines, exiting 1 while main holds no workflow and
    /// 0 once it holds the one init writes, every line ok and in the
    /// document too.
    #[test]
    fn the_check_reads_the_pool_the_branchs_policy_names() {
        crate::in_kit(|kit, _| {
            let repo = on_github(&kit, "forge-check-pool", POOL_POLICY);
            let pools = [
                "ok      the signer forge verifies .github/workflows/sluice.yml at refs/heads/main",
                "ok      the app may run o/r's workflows",
                "ok      only main may use o/r's sluice environment",
            ];
            let found = checked(&kit, &repo, "main", &host(true), &github(&kit, None));
            let (code, lines) = said("main", &found, false);
            assert_eq!(code, 1, "{lines}");
            assert!(
                lines.contains("ok      [forge] key /etc/sluice/app.pem reads"),
                "{lines}"
            );
            assert!(
                lines.contains("ok      app 4242 makes a token for o/r"),
                "{lines}"
            );
            assert!(
                lines.contains(
                    "failed  main holds no .github/workflows/sluice.yml: sluice init actions writes \
                     it, to land on main"
                ),
                "{lines}"
            );
            for line in pools {
                assert!(lines.contains(line), "{line}\n{lines}");
            }
            // A branch not yet made: its pools are main's, which it is made from.
            let found = checked(&kit, &repo, "feature/x", &host(true), &github(&kit, None));
            let (code, lines) = said("feature/x", &found, false);
            assert_eq!(code, 1, "{lines}");
            assert!(
                lines.contains(
                    "ok      feature/x is not made yet; main's policy puts it on its remote"
                ),
                "{lines}"
            );
            assert!(
                lines.contains("failed  main holds no .github/workflows/sluice.yml"),
                "{lines}"
            );

            let pool = &sluice_core::policy::Policy::parse(POOL_POLICY)
                .unwrap()
                .pools[0];
            let wants = github::workflows::sluice(crate::VERSION, &pool.runners);
            let found = checked(&kit, &repo, "main", &host(true), &github(&kit, Some(wants)));
            let (code, lines) = said("main", &found, false);
            assert_eq!(code, 0, "{lines}");
            assert!(
                lines.contains(
                    "ok      .github/workflows/sluice.yml on main is as sluice init actions writes it"
                ),
                "{lines}"
            );
            assert!(lines.contains("lets only app 4242 through"), "{lines}");
            for line in pools {
                assert!(lines.contains(line), "{line}\n{lines}");
            }
            let (code, doc) = said("main", &found, true);
            assert_eq!(code, 0);
            let doc: serde_json::Value = serde_json::from_str(&doc).unwrap();
            assert_eq!(doc["ok"], true);
            let checks = doc["checks"].as_array().unwrap();
            assert!(checks.iter().all(|c| c["ok"] == true), "{doc}");
            assert_eq!(checks.len(), found.len());
        })
    }

    /// The forge-identity spec's "A policy forge check cannot read whole":
    /// a policy routing reads, refused whole, is named with its revision,
    /// and its pools go unread.
    #[test]
    fn a_policy_refused_whole_reads_no_pool() {
        crate::in_kit(|kit, _| {
            let policy = format!("{POOL_POLICY}\n[landing]\nsubject = \"{{nope}}\"\n");
            let repo = on_github(&kit, "forge-check-refused", &policy);
            let found = checked(&kit, &repo, "main", &host(true), &github(&kit, None));
            let (code, lines) = said("main", &found, false);
            assert_eq!(code, 1, "{lines}");
            assert!(
                lines.contains("failed  main's policy at ")
                    && lines.contains("is refused, so its pools are not read: ")
                    && lines.contains("[landing] subject names {nope}"),
                "{lines}"
            );
            assert!(
                !lines.contains("verifies .github/workflows/sluice.yml"),
                "{lines}"
            );
        })
    }
}
