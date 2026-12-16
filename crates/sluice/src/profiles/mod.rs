//! Binding each seam to a profile. The only directory of this crate that
//! may name a tool (`each-seam-is-bound-by-naming-one-profile`).
//!
//! The branch is bound to [`local_refs`], or [`pushed_refs`] where its
//! policy names a remote, through [`branches`]; the records to
//! [`local_files`], the check to [`checks`], the place to [`places`] and the
//! driver to [`worktrunk`].

pub mod branches;
pub mod checks;
pub mod codebuild;
pub mod fetches;
pub mod git_read;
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
use std::sync::Arc;

use anyhow::Result;
use sluice_seams::{Branch, Rev};

use crate::identity::Identity;
use crate::instance::Instance;
use crate::retry;

/// The tokens of sluice's identity on the forge a process holds, one for
/// each repository, which every binding given them shares on any thread:
/// sluice's host process holds one for its life, so no binding it makes
/// gets a repository's token while one it holds lasts.
pub use github::app::Tokens;

/// The stores of the drives the host serves, which sluice's host process
/// holds and each binding it makes commits its writes through.
pub use sluice_store::drive::Stores;
use sluice_store::{Previewed, Recorded};

/// The variables a multiplexer's pane names its session by, as the
/// driver profile reads them: what nothing started outside a pane
/// carries, sluice's host process among it.
#[cfg(test)]
pub fn session_variables() -> [&'static str; 2] {
    [worktrunk::herdr::PANE, worktrunk::herdr::SOCKET]
}

/// The profiles the walkthrough's setup names, for the repository holding
/// a directory.
pub struct Bound {
    /// The places profile, which a binding sluice host makes commits each
    /// preview's start, up and end through to the store of the preview's
    /// drive; a binding with no stores has the profile alone.
    pub checkout: Previewed<places::Places>,
    pub tests: checks::Checks,
    pub branch: branches::Branches,
    pub driver: Drivers,
    /// The branch's records, which a binding sluice host makes commits
    /// each write of to the store of the repository's drive; a binding
    /// with no stores has the records alone.
    pub state: Recorded<records::Records>,
    /// The pull request driver, which also takes pull requests in.
    pub pulls: Arc<github::pulls::Pulls>,
    /// sluice's host process, reached through its socket, or, in its
    /// own repositories' tasks, read in place.
    pub host_process: Box<dyn crate::host_process::HostProcess>,
    /// The repository as every sluice made for it names it in its metrics,
    /// read once at the binding.
    pub repository: String,
    /// The deliveries of the stores of the drives the host serves, which a
    /// binding sluice host makes reads and commits each outcome through
    /// (`sluices-outcomes-are-events-of-its-store`); a binding with no
    /// stores keeps none.
    pub deliveries: Box<dyn sluice_seams::Deliveries + Send + Sync>,
    /// The repository's list of quarantined tests, in the store of the
    /// drive that registers it, which a binding sluice host makes reads and
    /// commits through; a binding with no stores reads none, and says so
    /// (`a-flaky-test-is-quarantined-by-the-gate-and-keeps-running@5fbb3f7f0039`).
    pub quarantine: Box<dyn sluice_seams::Quarantine + Send + Sync>,
}

/// The driver seam as an instance binds it: a pull request's place,
/// `pull/<n>`, to the pull request driver, and every other to worktrunk's.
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

    /// A folder is never a pull request's place, so worktrunk's reads who
    /// collects there.
    fn recipient(&self, folder: &str) -> Result<Option<sluice_seams::Submitter>> {
        self.worktrunk.recipient(folder)
    }

    /// A branch named is no pull request's place, so worktrunk's names
    /// its submitter.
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
    /// Bind the repository holding `dir`, a worktree or a git directory, for
    /// this executable and this instance's settings, every call to a remote
    /// under the command's `retry` policy
    /// (`every-call-to-a-remote-runs-under-one-retry-policy`), each program
    /// run through `programs`.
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

    /// As [`Bound::open_with`], its identity holding its tokens in `tokens`,
    /// which other bindings of this process hold theirs in too, and each
    /// write of its records committed to its drive's store among `stores`,
    /// where it is given them, as sluice's host process gives each binding
    /// it makes. Each program of its profiles runs through `programs`.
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

    /// Bind the repository holding `dir` for branch protection, as `sluice
    /// host` judges what the hook sends: the host's settings and each
    /// policy read only as far as guarding needs, every other field passed
    /// over (`the-protection-passes-what-it-cannot-read-said-once`), every
    /// call to a remote under `retry`, its identity holding its tokens in
    /// `tokens`, and each write of its records committed to its drive's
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
        // The app the host names is sluice's identity on GitHub, and what
        // reads and posts pull requests there.
        let app = forge_app(&instance, stores, &retry, tokens, programs)?;
        let app_for_pool = app.clone();
        let identity = app
            .clone()
            .map(|a| (a as Arc<dyn Identity>, program.clone()));
        let forge = app.map(|a| a as Arc<dyn github::Forge>);
        // The user's own directory, or the tests' folder standing for it,
        // holds back every read of a remote host that refused a fetch, for
        // each of the user's sluice host processes.
        let user = fetches::UserDir::named();
        let branch =
            branches::Branches::open_as(dir, identity.clone(), retry.clone(), programs.clone())?
                .sharing(user.clone());
        let common = branch.common_dir()?;
        // The repository each metric names, read once.
        let repository = branch.local().repository_name()?;
        // Each branch's open pull requests asked for at the host's
        // interval, what was read of them kept in the host's state.
        let discovery = instance
            .forge
            .as_ref()
            .map_or(crate::instance::DISCOVERY, |f| f.discovery);
        // This host as its peers name it, and its lease, for the branches it
        // keeps on their remotes, whose pull requests it alone takes in.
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
            Arc::new(
                github::request_refs::GitRefs::new(
                    branch.git_dir(),
                    identity.clone(),
                    retry.clone(),
                    programs.clone(),
                )
                .sharing(user)
                .over(branch.local().again()),
            ),
            &common,
            forge,
            github::kept::Kept::new(&crate::instance::state_dir()?),
            discovery,
            peer,
        ));
        // The host a session's submit is recorded on, as its peers name it.
        let host = instance.peers.name.clone().unwrap_or_else(checks::hostname);
        // A branch's records are in the home its records name, and, where
        // none does, on its remote when its policy names signers and this
        // host's own files otherwise
        // (`a-queues-home-is-read-from-its-records-and-moves-in-written-steps`).
        let state =
            records::Records::new(&common, branch.again(), instance.signing.clone()).as_host(&host);
        let state = if guarding { state.guarding() } else { state };
        let state = match stores {
            Some(stores) => Recorded::new(state, &repository, stores.clone()),
            None => Recorded::alone(state),
        };
        let deliveries: Box<dyn sluice_seams::Deliveries + Send + Sync> = match stores {
            Some(stores) => Box::new(sluice_store::StoreDeliveries::new(stores.clone())),
            None => Box::new(sluice_seams::NoStores),
        };
        // The list's gate is the policy of the repository's default branch,
        // its HEAD, read with no process.
        let quarantine: Box<dyn sluice_seams::Quarantine + Send + Sync> = match stores {
            Some(stores) => Box::new(sluice_store::StoreQuarantine::new(
                stores.clone(),
                &repository,
                branch.default_branch()?,
            )),
            None => Box::new(sluice_seams::NoQuarantine),
        };
        let jobs = instance.jobs();
        let caches = instance.caches.clone();
        let machine = instance.machine;
        Ok(Bound {
            // A session's place's release command is the check seam's to
            // build, and the end of a preview's containers the check seam's
            // to make, at each engine a run's is looked for at; the binding
            // hands both over (`each-seam-is-bound-by-naming-one-profile`).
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
                            place, tests, limits, machine, jobs, &caches, dir, &releasing,
                        )
                    }),
                )
                .with_containers(Box::new(|place| {
                    checks::end_containers(&checks::engine_endpoints(), place)
                }));
                // The tests' directory standing for the user's, where they
                // name one.
                let places =
                    match std::env::var_os(places::USER_SCRATCH_VAR).filter(|d| !d.is_empty()) {
                        Some(dir) => places.with_scratch_root(dir.into()),
                        None => places,
                    };
                match stores {
                    Some(stores) => Previewed::new(places, &repository, stores.clone()),
                    None => Previewed::alone(places),
                }
            },
            tests: {
                let (aws, alive) = (instance.aws.clone(), instance.peers.alive);
                let checks = checks::Checks::new(&common, program, instance, programs.clone());
                // With sluice's app, GitHub Actions is a pool this host can
                // start runs on; the binding hands it over.
                let checks = match &app_for_pool {
                    Some(app) => checks.with_pool(
                        "github",
                        Box::new(github::actions::Actions::new(app.clone(), dir)),
                    ),
                    None => checks,
                };
                // A CodeBuild fleet always, its credentials found at each
                // call by the host's AWS chain; its run builds read the
                // repository with a token of sluice's app, which a host with
                // none cannot buy.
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
            deliveries,
            quarantine,
        })
    }

    pub fn seams(&self) -> sluice_core::Seams<'_> {
        sluice_core::Seams {
            checkout: &self.checkout,
            tests: &self.tests,
            branch: &self.branch,
            driver: &self.driver,
            state: &self.state,
            deliveries: &*self.deliveries,
            // No reader of Rollway's approvals is bound yet: every process
            // reads none, so a manual branch's submissions wait and
            // `sluice status` says why (design.md D5).
            approvals: &sluice_seams::NoApprovals,
            quarantine: &*self.quarantine,
        }
    }
}

/// sluice's app on GitHub as the host's settings `instance` give it: its
/// identity there, which a binding reaches each remote on GitHub as, and
/// what reads and posts pull requests, holding its tokens where `tokens`
/// says, each call under `retry`. A host whose settings name no app and
/// that a `host.toml` of its accounts folder, which `stores` know, attaches
/// to a drive pushes as the cloud's app, whose tokens the cloud mints for
/// it
/// (`a-repositorys-forge-tokens-come-from-the-control-plane-of-its-account`);
/// a host that names one pushes as that one, attached or not. `None` where
/// there is neither: each remote is reached with the host's own
/// credentials. A binding of the queue and a refresh both reach the
/// remotes as this one.
pub fn forge_app(
    instance: &Instance,
    stores: Option<&Arc<Stores>>,
    retry: &Arc<retry::Policy>,
    tokens: &Tokens,
    programs: &crate::programs::Programs,
) -> Result<Option<Arc<github::App>>> {
    let attached = stores
        .and_then(|s| s.accounts())
        .filter(|a| github::cloud::Cloud::attaches(a));
    let app = match (&instance.forge, attached) {
        (Some(f), _) => Some(github::App::open(f, retry.clone(), programs.clone())?),
        (None, Some(accounts)) => Some(github::App::open_cloud(
            github::cloud::Cloud::new(accounts.clone()),
            retry.clone(),
        )?),
        (None, None) => None,
    };
    Ok(app.map(|app| Arc::new(app.holding(tokens.clone()))))
}

/// `sluice forge check [<branch>]`: whether sluice's identity on the forge
/// `branch`'s remote is on is set up so only sluice may move the branch
/// there. `branch` defaults to the one checked out in `dir`. Says each thing
/// checked, or with `json` one document of them; exits 1 when any fails.
/// Each pool on GitHub is read against what `version`, this sluice's,
/// writes; with no version, the check says it reads no pool's workflow.
pub fn forge_check(
    dir: &Path,
    version: Option<&crate::version::Version>,
    branch: Option<&str>,
    json: bool,
    out: &mut dyn Write,
    retry: Arc<retry::Policy>,
    programs: &crate::programs::Programs,
) -> Result<i32> {
    let branch = match branch {
        Some(b) => b.to_string(),
        None => checked_out(dir)?,
    };
    let found = forge_findings(dir, version, &branch, retry, programs)?;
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
    version: Option<&crate::version::Version>,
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
        version,
        branch,
        &instance,
        &open,
        &operator_token,
        retry.clone(),
        programs,
    )
}

/// [`forge_findings`] on the host's settings `instance`, its app opened by
/// `open` and the operator's token given by `operator`.
fn findings(
    dir: &Path,
    version: Option<&crate::version::Version>,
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
    // command gives a token, does this work.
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
    // Each pool on GitHub the policy names at the branch's revision, as
    // `sluice init actions` sets it up.
    match whole_policy(&branches, branch) {
        Ok(None) => {}
        Ok(Some(policy)) => {
            // Rendered for the toolchain the policy at that revision names,
            // as `sluice init actions` renders it for the working copy's.
            let toolchain = github::workflows::toolchain_of(&policy.tests);
            for pool in policy.pools.iter().filter(|p| p.kind.0 == "github") {
                // A pool's workflow downloads the release of the sluice that
                // wrote it, so only a sluice of a version reads it.
                let Some(version) = version else {
                    found.push(github::check::Finding {
                        ok: false,
                        what: format!(
                            "[pools.{}]'s workflow is read only by {}",
                            pool.name,
                            crate::init::a_release()
                        ),
                    });
                    continue;
                };
                let wants =
                    github::workflows::sluice(&version.to_string(), &pool.runners, toolchain);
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

/// The policy `sluice forge check` reads `branch`'s pools from: read whole,
/// at the branch's revision as this host holds it, with no fetch, or at
/// main's for a branch not yet made, which it is made from; `None` where
/// that revision holds no policy. Routing's reading,
/// [`branches::Branches::policy_of`], passes the pools over, so it is never
/// read for them. A policy that cannot be read whole is refused, naming the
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

/// The repository's default branch, the branch its common directory's HEAD
/// names, a bare repository's or the main checkout's, with its revision in
/// the host's own refs, never fetched: one reading for the overview's order
/// (`the-overview-orders-branches-by-the-default-branchs-policy`), the
/// remotes that may hold records and the branches that take pull requests.
/// `None` when HEAD names no branch. Read with no process.
pub(crate) fn default_branch(
    local: &local_refs::LocalRefs,
) -> Result<Option<(String, Option<Rev>)>> {
    let Some(branch) = local.default_branch()? else {
        return Ok(None);
    };
    let at = local.read_ref(&format!("refs/heads/{branch}"))?;
    Ok(Some((branch, at)))
}

/// Whether any of `tips` has the policy file: a policy in history, in a tag
/// or in a working copy alone is none a branch holds. Read with no process,
/// the first tip holding it ending the reading.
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

/// Whether the repository whose git directory is `dir` is gone: the
/// directory holds no `HEAD` file or no `objects` folder, as git reads a git
/// directory. A git directory removed or moved away is gone, and so is a
/// directory made again at its path that holds no repository, as a round in
/// flight makes when it writes its records there after the directory went.
pub fn repository_gone(dir: &Path) -> bool {
    !dir.join("HEAD").is_file() || !dir.join("objects").is_dir()
}

/// The top of the git worktree holding `dir`, read with gix, absolute
/// with no links; `None` where `dir` is in no worktree, as in a bare
/// repository's git directory or a folder in no repository.
pub fn worktree_top(dir: &Path) -> Option<String> {
    let repo = git_read::open(dir).ok()?;
    let seen = git_read::seen(&repo, dir).ok()?;
    seen.top.map(|t| t.display().to_string())
}

/// The commit that `rev` names, read with gix in the repository holding
/// `folder`, or `None` where it names no commit or `folder` is in no
/// repository.
pub fn revision_in(folder: &Path, rev: &str) -> Option<String> {
    let repo = git_read::open(folder).ok()?;
    let id = repo
        .rev_parse_single(format!("{rev}^{{commit}}").as_str())
        .ok()?;
    Some(id.detach().to_string())
}

/// The branch checked out in `dir`, read with gix.
fn checked_out(dir: &Path) -> Result<String> {
    let repo = git_read::open(dir)?;
    match git_read::seen(&repo, dir)?.branch {
        Some(name) if !name.is_empty() => Ok(name),
        _ => anyhow::bail!("no branch is checked out here: name one"),
    }
}

/// The operator's own GitHub token: the caller's `GH_TOKEN`, else its
/// `GITHUB_TOKEN`, as the request names them in `sluice host`; no `gh` is
/// asked
/// (`a-setup-command-runs-in-sluice-host-with-the-callers-token-and-aws-profile`).
fn operator_token() -> Option<String> {
    ["GH_TOKEN", "GITHUB_TOKEN"]
        .into_iter()
        .find_map(|var| crate::caller::var(var).filter(|t| !t.is_empty()))
}

impl crate::exec::Host for Bound {
    fn host_process(&self) -> &dyn crate::host_process::HostProcess {
        &*self.host_process
    }

    fn programs(&self) -> Result<crate::programs::Programs> {
        Ok(self.tests.runs().programs().clone())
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
        match worktree_top(&crate::caller::path(dir)) {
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
        // In the folder its caller runs in: a request's in `sluice host`.
        Ok(revision_in(&crate::caller::folder()?, rev))
    }

    fn name(&self) -> String {
        checks::hostname()
    }

    fn repository(&self) -> Result<String> {
        Ok(self.branch.common_dir()?.to_string_lossy().into_owned())
    }

    fn copies(&self) -> Result<Vec<fetches::CopyAge>> {
        Ok(fetches::copies(
            &self.branch.common_dir()?,
            &self.branch.remotes()?,
        ))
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

    /// A repository is there until its git directory is removed, and a
    /// directory made again at its path that holds no repository is gone too.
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

    // `sluice forge check` over a repository built with gix and the fake
    // GitHub in this process.

    use crate::profiles::github::fake::api::testing::{skipping, KEY};
    use crate::profiles::github::fake::api::{json as answer, Answering, Api};
    use crate::scratch_repo::ScratchRepo;
    use serde_json::json;

    /// A policy naming a pool on GitHub Actions, `forge`, and its signer,
    /// for `main` and for feature branches made from it.
    /// The version of the sluice whose `forge check` reads a pool.
    const VERSION: &str = "9.8.7";

    const POOL_POLICY: &str = "[tests]\nrunner = \"moon\"\n\n[branches.main]\nrequire = [\"#gate\"]\nremote = \"origin\"\n\
         \n[branches.\"feature/*\"]\nrequire = [\"#gate\"]\nremote = \"origin\"\n\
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
        checked_by(kit, repo, branch, host, api, Some(VERSION))
    }

    /// What `sluice forge check <branch>` of a sluice of `version`, `None`
    /// where its package names none, finds as [`checked`] has it.
    fn checked_by(
        kit: &weir_resident::kit::Kit,
        repo: &ScratchRepo,
        branch: &str,
        host: &Instance,
        api: &Api,
        version: Option<&str>,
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
            version.and_then(crate::version::Version::parse).as_ref(),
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

    /// A binding with no stores, as every process but `sluice host` makes,
    /// reads no list of quarantined tests, and says so; one sluice host
    /// makes with its stores reads the repository's list, its gate on the
    /// repository's HEAD.
    #[test]
    fn a_process_with_no_stores_reads_no_list() {
        crate::in_kit(|kit, programs| {
            let policy = "[tests]\nrunner = \"command\"\ncommand = \"true\"\n";
            let repo = on_github(&kit, "no-stores-list", policy);
            let bound = Bound::open_holding(
                repo.path(),
                PathBuf::from("/opt/sluice/bin/sluice"),
                host(false),
                skipping(),
                &Tokens::default(),
                None,
                &programs,
            )
            .unwrap();
            let said = bound.seams().quarantine.list().unwrap_err();
            assert_eq!(said.to_string(), sluice_seams::NO_QUARANTINE);

            let process = kit.state().join("no-stores-list-process");
            std::fs::create_dir_all(&process).unwrap();
            let stores = Arc::new(Stores::new(
                &process,
                kit.tasks(),
                sluice_store::drive::SPOKEN,
            ));
            let bound = Bound::open_holding(
                repo.path(),
                PathBuf::from("/opt/sluice/bin/sluice"),
                host(false),
                skipping(),
                &Tokens::default(),
                Some(&stores),
                &programs,
            )
            .unwrap();
            let list = bound.seams().quarantine;
            assert!(list.list().unwrap().is_empty());
            assert_eq!(list.drive().unwrap(), "local");
            assert_eq!(list.repository(), bound.repository);
        })
    }

    /// A host whose settings name no `[forge]` and that a `host.toml` of
    /// its accounts folder attaches to a drive pushes as the cloud's app; a
    /// host that names a `[forge]` pushes as that app, attached or not; and
    /// a host attached to no drive, with no `[forge]`, pushes with its own
    /// credentials. Nothing is asked of the cloud or of GitHub to bind.
    #[test]
    fn an_attached_host_with_no_forge_table_pushes_as_the_clouds_app() {
        use crate::profiles::github::cloud::tests::{accounts, attach, MemoryKeys, StandIn};
        use crate::Pushers as _;
        crate::in_kit(|kit, programs| {
            let policy = "[tests]\nrunner = \"command\"\ncommand = \"true\"\n\n\
                          [branches.main]\nremote = \"origin\"\n";
            let repo = on_github(&kit, "attached-host", policy);
            let cloud = StandIn::start(&["o/r"], crate::kit_now(&kit));
            let folder = kit.state().join("attached-host-accounts");
            let keys = Arc::new(MemoryKeys::default());
            let process = kit.state().join("attached-host-process");
            std::fs::create_dir_all(&process).unwrap();
            let stores = Arc::new(
                Stores::new(&process, kit.tasks(), sluice_store::drive::SPOKEN)
                    .attached(accounts(&folder, keys.clone())),
            );
            let pusher = |instance: Instance| {
                let bound = Bound::open_holding(
                    repo.path(),
                    PathBuf::from("/opt/sluice/bin/sluice"),
                    instance,
                    skipping(),
                    &Tokens::default(),
                    Some(&stores),
                    &programs,
                )
                .unwrap();
                bound.branch.pusher("main").unwrap().unwrap().identity
            };
            assert_eq!(pusher(host(false)), None, "attached to no drive");

            attach(
                &folder,
                "acct-1",
                &cloud.origin,
                &keys,
                &["d1"],
                "\n[registered_repositories]\nd1 = [\"o/r\"]\n",
            );
            assert_eq!(
                pusher(host(false)).as_deref(),
                Some("the cloud's GitHub app")
            );

            let key = kit.state().join("attached-host-app.pem");
            std::fs::write(&key, KEY).unwrap();
            let mut named = host(true);
            if let Some(forge) = named.forge.as_mut() {
                forge.source = crate::instance::Source::Key(key);
            }
            assert_eq!(pusher(named).as_deref(), Some("GitHub app 4242"));
            assert!(cloud.asked().is_empty(), "{:?}", cloud.asked());
        })
    }

    /// `sluice forge check` reads the pool from the policy read whole at the
    /// branch's revision, or at main's for a branch not yet made, and names
    /// each of its lines, exiting 1 while main holds no workflow and 0 once
    /// it holds the one init writes, every line ok and in the document too.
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
            // A sluice of no version reads no pool's workflow, which pins
            // the version of the sluice that wrote it.
            let found = checked_by(&kit, &repo, "main", &host(true), &github(&kit, None), None);
            let (code, lines) = said("main", &found, false);
            assert_eq!(code, 1, "{lines}");
            assert!(
                lines.contains(&format!(
                    "failed  [pools.forge]'s workflow is read only by a sluice installed from a \
                     release: this sluice's package names no version (revision {})",
                    crate::REVISION
                )),
                "{lines}"
            );
            assert!(
                !lines.contains("holds no .github/workflows/sluice.yml"),
                "{lines}"
            );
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

            let policy = sluice_core::policy::Policy::parse(POOL_POLICY).unwrap();
            let pool = &policy.pools[0];
            let wants = github::workflows::sluice(
                VERSION,
                &pool.runners,
                github::workflows::toolchain_of(&policy.tests),
            );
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

    /// `sluice forge check` renders the workflow it compares with the
    /// toolchain the policy at the branch's revision names: a `main` whose
    /// policy's toolchain runs devenv, holding `sluice.yml` as `sluice init
    /// actions` writes it for that policy, reads as sluice writes it, and
    /// the same workflow with no devenv step reads as differing
    /// (`every-working-copy-is-equipped-by-one-sequence@690712ac387f`).
    #[test]
    fn forge_check_reads_the_workflow_for_the_policys_toolchain() {
        crate::in_kit(|kit, _| {
            let policy = POOL_POLICY.replacen(
                "runner = \"moon\"\n",
                "runner = \"moon\"\ntoolchain = [\"devenv\", \"print-dev-env\"]\n",
                1,
            );
            assert_ne!(policy, POOL_POLICY);
            let repo = on_github(&kit, "forge-check-toolchain", &policy);
            let read = sluice_core::policy::Policy::parse(&policy).unwrap();
            let runners = &read.pools[0].runners;
            let devenv = ["devenv".to_string(), "print-dev-env".to_string()];
            let written = github::workflows::sluice(VERSION, runners, Some(&devenv));
            let none = github::workflows::sluice(VERSION, runners, None);
            assert!(written.contains("nixpkgs#devenv") && !none.contains("devenv"));
            let as_written =
                "ok      .github/workflows/sluice.yml on main is as sluice init actions writes it";

            let found = checked(
                &kit,
                &repo,
                "main",
                &host(true),
                &github(&kit, Some(written)),
            );
            let (code, lines) = said("main", &found, false);
            assert_eq!(code, 0, "{lines}");
            assert!(lines.contains(as_written), "{lines}");

            let found = checked(&kit, &repo, "main", &host(true), &github(&kit, Some(none)));
            let (code, lines) = said("main", &found, false);
            assert_eq!(code, 1, "{lines}");
            assert!(!lines.contains(as_written), "{lines}");
            assert!(
                lines.contains("is not as this sluice's init actions writes it"),
                "{lines}"
            );
        })
    }

    /// A policy that routing reads but `sluice forge check` cannot read
    /// whole is named with its revision, and its pools go unread.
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
