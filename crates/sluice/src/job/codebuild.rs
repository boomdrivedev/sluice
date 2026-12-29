//! The two builds of a pool on CodeBuild: `sluice job run --codebuild` runs a
//! run's checks, and `sluice job sign --codebuild` signs what they came to
//! (`docs/codebuild-pool.md`).
//!
//! Each is started by names alone, and makes the repository that it reads.
//! So it begins before sluice opens one: [`Build::begin`] reads the start and
//! makes the repository, and [`Build::run`] goes on once it is open.

use std::collections::BTreeMap;
use std::ffi::OsString;
use std::io::Write;
use std::path::{Path, PathBuf};
use std::sync::Arc;

use anyhow::{bail, Context, Result};
use sluice_core::policy::{KmsKey, Policy, Pool, CODEBUILD};
use sluice_core::{Clock, Seams, Sluice};
use sluice_seams::{Checkout, Rev, StartFailed, Tests};
use sluice_setup::Resolved;

use super::{resolved, statement, Given, Own, PushedBy, Work};
use crate::pool_hand_over::{documents, RunInputs, SignedRun, Start};
use crate::profiles::checks::{run_env_here, with_run_env};
use crate::profiles::codebuild::aws::{Addresses, Aws, Content, Made};
use crate::profiles::codebuild::forge::{Forge, Held};
use crate::profiles::codebuild::names::{self, Names};
use crate::profiles::codebuild::start::{self, OfRun, OfSign, RunFile, Variables};
use crate::profiles::codebuild::{proof, sdk, POLICY, RESULT_MOST};
use crate::profiles::github::App;
use crate::programs::Programs;
use crate::retry::Policy as Retry;
use crate::run_push;
use crate::setup_install::Machine;
use crate::signing::{kms, runs};
use crate::source_pack::{self, Git, Source};
use crate::{JobCommand, Pause};
use weir_resident::children::Halt;

/// What installs a run's setups on its machine.
pub trait Installs {
    /// The variables that a run keeps, once `setups` are installed: those of
    /// this process, with the setups' own `PATH` and home.
    fn install(&self, setups: &[Resolved]) -> Result<BTreeMap<String, String>>;
}

/// The machine of this process.
struct Here {
    programs: Programs,
    retries: Arc<Retry>,
    folder: PathBuf,
}

impl Installs for Here {
    fn install(&self, setups: &[Resolved]) -> Result<BTreeMap<String, String>> {
        std::fs::create_dir_all(&self.folder)
            .with_context(|| format!("making {}", self.folder.display()))?;
        let (os, arch) = crate::instance::this_system();
        let machine = std::env::var_os("PATH");
        let installed = Machine {
            programs: &self.programs,
            retries: &self.retries,
            os,
            arch,
            folder: &self.folder,
            path: machine.clone(),
            nix: Path::new("/nix"),
            nix_settings: Path::new("/etc/nix/nix.conf"),
            root: nix::unistd::geteuid().is_root(),
        }
        .install(setups)?;
        let text = |path: OsString| match path.into_string() {
            Ok(text) => Ok(text),
            Err(path) => bail!("the path {} is no text", path.display()),
        };
        let mut env = run_env_here();
        env.insert("PATH".into(), text(installed.on(machine.as_deref())?)?);
        if let Some(home) = installed.proto_home {
            env.insert("PROTO_HOME".into(), text(home.into())?);
        }
        Ok(env)
    }
}

/// Each name of `vars` that is AWS's, the pool's or the start's.
pub fn of_the_pool(vars: &Variables) -> Vec<&str> {
    let of = |name: &&str| {
        ["AWS_", "CODEBUILD_", "POOL_"]
            .iter()
            .any(|p| name.starts_with(p))
            || start::OF_A_RUN.contains(name)
            || start::OF_A_SIGN.contains(name)
    };
    vars.keys().map(String::as_str).filter(of).collect()
}

/// One of the two builds, whose repository is made.
pub enum Build {
    Run(RunBuild),
    Sign(SignBuild),
}

impl Build {
    /// The build that `command` is, begun from this process's environment;
    /// none for a command of another pool. A build that runs checks has none
    /// of the variables of AWS, of the pool and of its start once this
    /// returns: it keeps its role's session in memory alone.
    pub fn begin(
        command: &JobCommand,
        retries: &Arc<Retry>,
        programs: &Programs,
    ) -> Result<Option<Build>> {
        let runs = match command {
            JobCommand::Run {
                codebuild: true, ..
            } => true,
            JobCommand::Sign {
                codebuild: true, ..
            } => false,
            _ => return Ok(None),
        };
        let vars: Variables = std::env::vars_os()
            .filter_map(|(name, text)| Some((name.into_string().ok()?, text.into_string().ok()?)))
            .collect();
        let region = start::Own::of(&vars)?.region().to_string();
        let aws: Arc<dyn Aws> = Arc::new(sdk::of_the_build(&region, retries.clone())?);
        // The machine goes with the build, and this folder with it.
        let dir = tempfile::Builder::new()
            .prefix("sluice-build-")
            .tempdir()
            .context("making the build's folder")?
            .keep()
            .canonicalize()?;
        if runs {
            let files = sdk::Web(retries.clone());
            let build = RunBuild::read(&vars, aws, &files, &Git(programs.clone()), &dir)?;
            for name in of_the_pool(&vars) {
                std::env::remove_var(name);
            }
            return Ok(Some(Build::Run(build)));
        }
        let sluice = std::env::current_exe()?;
        let forge = |start: &OfSign, key: &str| -> Result<Fetch<'_>> {
            let api = crate::profiles::github::app::API;
            let now = Box::new(chrono::Utc::now);
            let app = App::new(start.app, key.as_bytes(), api, now, retries.clone())?;
            let (owner, name) = names::on_github(Some(&start.repository))?;
            let repo = sluice_forge::Repo {
                owner: owner.into(),
                name: name.into(),
            };
            let token = app.reading_token(&repo)?;
            let url = format!("{}.git", start.repository);
            let sluice = sluice.as_path();
            Ok(Box::new(move |run, into| {
                let forge = Forge {
                    programs,
                    retries,
                    url: &url,
                    token: Some((&token, sluice)),
                };
                forge.fetch(run, into)
            }))
        };
        let build = SignBuild::read(&vars, aws, &forge, &dir)?;
        Ok(Some(Build::Sign(build)))
    }

    /// The repository that it made.
    pub fn repository(&self) -> &Path {
        match self {
            Build::Run(build) => &build.repository,
            Build::Sign(build) => &build.repository,
        }
    }

    pub fn run(
        &self,
        seams: Seams<'_>,
        host: &dyn crate::exec::Host,
        retries: &Arc<Retry>,
        clock: &dyn Clock,
        pause: &dyn Pause,
        out: &mut dyn Write,
    ) -> Result<i32> {
        match self {
            Build::Run(build) => {
                let here = Here {
                    programs: host.programs()?,
                    retries: retries.clone(),
                    folder: build.dir.join("setups"),
                };
                build.run(seams, host, &here, clock, pause, out)
            }
            Build::Sign(build) => {
                let s = Sluice::new(seams, clock).as_peer(host.peer());
                build.run(&s, &host.programs()?, clock, out)
            }
        }
    }
}

/// `policy`'s pool `name`, where it is the pool in AWS that the build `own`
/// is of.
fn pool_of<'p>(policy: &'p Policy, name: &str, own: &start::Own) -> Result<&'p Pool> {
    let named = |p: &&Pool| p.name == name && p.kind.0 == CODEBUILD;
    let Some(pool) = policy.pools.iter().find(named) else {
        bail!("the policy names no pool {name} on CodeBuild");
    };
    let in_aws = Names::of(&pool.kind)?;
    if (in_aws.region.as_str(), in_aws.pool.as_str()) != (own.region(), own.pool.as_str()) {
        bail!(
            "[pools.{name}] is the pool {} in {}, and this build is of {} in {}",
            in_aws.pool,
            in_aws.region,
            own.pool,
            own.region()
        );
    }
    Ok(pool)
}

/// Refuses `runner` where `pool` does not name it for the run's system.
fn names_runner(pool: &Pool, runner: &str, system: Option<&str>) -> Result<()> {
    let mut runners = pool.runners.iter();
    if !runners.any(|(s, r)| r == runner && system.is_none_or(|of| of == s)) {
        bail!(
            "[pools.{}] names no runner {runner} for {}",
            pool.name,
            system.unwrap_or("any system")
        );
    }
    Ok(())
}

/// The build that runs a run's checks.
pub struct RunBuild {
    start: OfRun,
    run: RunInputs,
    aws: Arc<dyn Aws>,
    dir: PathBuf,
    pub repository: PathBuf,
}

impl RunBuild {
    /// The build that `vars` start, its run and its source read at their
    /// addresses, and its repository made of the source in the folder `dir`.
    /// Nothing is installed or run where either is not what the start names.
    pub fn read(
        vars: &Variables,
        aws: Arc<dyn Aws>,
        files: &dyn Addresses,
        source: &dyn Source,
        dir: &Path,
    ) -> Result<RunBuild> {
        let start = OfRun::read(vars)?;
        let at = dir.join("run.json");
        files
            .read(&start.run, &at, start::RUN_FILE_MOST)
            .context("reading the run")?;
        let run = RunFile::read(std::fs::read(&at)?, &start.sha256)?.run;
        let packed = dir.join("source.pack");
        files
            .read(&start.source, &packed, source_pack::MOST)
            .context("reading the run's source")?;
        let repository = dir.join("repository.git");
        source.unpack(&packed, &repository, &run.branch, &run.base, &run.revision)?;
        std::fs::remove_file(&packed)?;
        Ok(RunBuild {
            start,
            run,
            aws,
            dir: dir.into(),
            repository,
        })
    }

    /// Its run, as the policy at its base decides it.
    fn given(&self, s: &Sluice<'_>) -> Result<Given> {
        let RunInputs { base, system, .. } = &self.run;
        let policy = s
            .policy_at(base)?
            .with_context(|| format!("the run's base {base} has no policy"))?;
        let own = &self.start.own;
        let pool = pool_of(&policy, super::pool_of_claim(&self.start.claim)?, own)?.clone();
        let of_run = format!("{}-run-", own.pool);
        let runner = own.machine().strip_prefix(&of_run);
        let runner = runner.context("this build is of no run machine of its pool")?;
        names_runner(&pool, runner, system.as_deref())?;
        Ok(Given {
            start: Start {
                claim: self.start.claim.clone(),
                runner: runner.into(),
                run: self.run.clone(),
            },
            policy,
            pool,
        })
    }

    /// Install the setups of the tree under test, and answer what its run then
    /// keeps, none where the tree names no setup; or say why they cannot be.
    /// A setup that cannot be read is the run's own to say, as it starts.
    fn installed(
        &self,
        s: &Sluice<'_>,
        given: &Given,
        machine: &dyn Installs,
    ) -> Result<std::result::Result<Option<BTreeMap<String, String>>, String>> {
        let tree = &self.run.revision;
        let Ok(setup) = s.setup_at(tree, &given.pool.name)? else {
            return Ok(Ok(None));
        };
        let setups = match resolved(s, tree, &setup)? {
            Ok(setups) => setups,
            Err(why) => return Ok(Err(format!("the tree at {tree}: {why}"))),
        };
        let installed = machine.install(&setups).map(Some);
        Ok(installed.map_err(|e| format!("{e:#}")))
    }

    /// Run its checks, and leave what they came to once, under this build's
    /// own ARN, when each process of them has ended. It exits 0 for a check
    /// that failed, since the build that signs signs that too.
    pub fn run(
        &self,
        seams: Seams<'_>,
        host: &dyn crate::exec::Host,
        machine: &dyn Installs,
        clock: &dyn Clock,
        pause: &dyn Pause,
        out: &mut dyn Write,
    ) -> Result<i32> {
        let s = Sluice::new(seams, clock).as_peer(host.peer());
        let given = self.given(&s)?;
        let left = self.dir.join("run");
        let installed = self.installed(&s, &given, machine)?;
        let work = Work::Given {
            given: Box::new(given),
            dir: left.clone(),
        };
        let code = match installed {
            Ok(None) => work.run(seams, host, clock, pause, None, out)?,
            Ok(Some(env)) => with_run_env(env, || work.run(seams, host, clock, pause, None, out))?,
            Err(why) => work.unstarted(StartFailed::SETUP, &why, out)?,
        };
        if code != 0 {
            return Ok(code);
        }
        let zip = self.dir.join(names::RUN_ZIP);
        documents::pack(&left, &zip)?;
        let own = &self.start.own;
        let key = names::result(&own.build, names::RUN_ZIP);
        let made = self
            .aws
            .put_new(&own.bucket, &key, Content::File(&zip), &BTreeMap::new())?;
        if made == Made::There {
            bail!("{key} is there already, and this build did not write it");
        }
        writeln!(out, "left the run's result as {key}")?;
        Ok(0)
    }
}

/// Fetches what a run needs from the forge into a new repository.
pub type Fetch<'a> = Box<dyn FnOnce(&RunInputs, &Path) -> Result<Held> + 'a>;

/// The forge of a start's repository, asked with the key of the pool's App for
/// what reads that repository alone.
pub type AtForge<'a> = &'a dyn Fn(&OfSign, &str) -> Result<Fetch<'a>>;

/// The build that signs.
pub struct SignBuild {
    start: OfSign,
    run: RunInputs,
    /// The runner of the build that ran the checks.
    runner: String,
    held: Held,
    aws: Arc<dyn Aws>,
    dir: PathBuf,
    /// The image's own `PATH`.
    path: OsString,
    pub repository: PathBuf,
}

/// `e` of the step `n` of the build, `what`.
fn step<T>(n: u8, what: &str, of: Result<T>) -> Result<T> {
    of.with_context(|| format!("step {n}, {what}"))
}

impl SignBuild {
    /// The first four steps: the start, the build that ran the checks, the
    /// token, and the run's commits at the forge.
    pub fn read(
        vars: &Variables,
        aws: Arc<dyn Aws>,
        forge: AtForge<'_>,
        dir: &Path,
    ) -> Result<SignBuild> {
        let start = step(1, "the start", OfSign::read(vars))?;
        let run = step(1, "the run", SignBuild::run_file(&start, &*aws, dir))?;
        let ran = SignBuild::runner(&start, &*aws);
        let runner = step(2, "the build that ran the checks", ran)?;
        let fetch = aws.secret(&start.secret);
        let fetch = fetch.and_then(|key| forge(&start, &key));
        let fetch = step(3, "the App's token", fetch)?;
        let repository = dir.join("repository.git");
        let held = fetch(&run, &repository);
        let held = step(4, "the run's commits at the forge", held)?;
        Ok(SignBuild {
            start,
            run,
            runner,
            held,
            aws,
            dir: dir.into(),
            path: vars.get("PATH").map(OsString::from).unwrap_or_default(),
            repository,
        })
    }

    fn run_file(start: &OfSign, aws: &dyn Aws, dir: &Path) -> Result<RunInputs> {
        let at = dir.join("run.json");
        let read = aws.get_object(&start.own.bucket, &start.run, &at, start::RUN_FILE_MOST)?;
        if read.is_none() {
            bail!("the bucket {} has no {}", start.own.bucket, start.run);
        }
        Ok(RunFile::read(std::fs::read(&at)?, &start.sha256)?.run)
    }

    fn runner(start: &OfSign, aws: &dyn Aws) -> Result<String> {
        let own = &start.own.build;
        let builds = own
            .find(":build/")
            .map_or("", |at| &own[..at + ":build/".len()]);
        let of = proof::Of {
            pool: &start.own.pool,
            builds,
            claim: &start.claim,
            sha256: &start.sha256,
        };
        let project = proof::project_of(&start.run_build, &of)?.to_string();
        let build = aws.batch_get_builds(std::slice::from_ref(&start.run_build))?;
        let build = build.first().context("CodeBuild does not know it")?;
        let projects = aws.batch_get_projects(std::slice::from_ref(&project))?;
        let project = projects
            .first()
            .with_context(|| format!("CodeBuild knows no project {project}"))?;
        proof::judged(build, project, &of)
    }

    /// Steps 5 and 6: what the default branch's policy says of this run, its
    /// pool and its push, and the run, whose gate is the policy at its base.
    fn checked(&self, s: &Sluice<'_>) -> Result<(Given, Own, KmsKey)> {
        let (start, run) = (&self.start, &self.run);
        let at = &self.held.default;
        let name = super::pool_of_claim(&start.claim)?;
        let of_default = || -> Result<(Policy, Pool, KmsKey)> {
            let policy = s.policy_at(at)?;
            let policy = policy.with_context(|| format!("the commit {at} has no policy"))?;
            let pool = pool_of(&policy, name, &start.own)?.clone();
            let signer = policy.signers.get(&pool.signer);
            let signer = signer.with_context(|| format!("[pools.{name}] names no signer"))?;
            let key = KmsKey::of(&signer.identity)?;
            if key.text != start.key {
                bail!(
                    "[signers.{}] names the key {}, and this build signs with {}",
                    pool.signer,
                    key.text,
                    start.key
                );
            }
            names_runner(&pool, &self.runner, run.system.as_deref())?;
            if policy.rules_for(&run.branch)?.is_none() {
                bail!("no [branches] table governs {}", run.branch);
            }
            Ok((policy, pool, key))
        };
        let (policy, pool, key) = step(5, "the default branch's policy", of_default())?;
        let based = || -> Result<Policy> {
            let branch = s.seams().branch;
            for (what, tip) in [
                (run.branch.as_str(), &self.held.branch),
                ("the commit under test", &run.revision),
            ] {
                if !branch.contains(tip, &run.base)? {
                    bail!("the run's base {} is not in {what}, at {tip}", run.base);
                }
            }
            let gate = s.policy_at(&run.base)?;
            gate.with_context(|| format!("the run's base {} has no policy", run.base))
        };
        let gate = step(5, "the run's base", based())?;
        if let Some(cache) = &policy.cache {
            let own = start.push.as_deref().unwrap_or_default();
            if cache.push != own {
                return step(
                    6,
                    "the push",
                    Err(anyhow::anyhow!(
                        "the policy at {at} pushes by {:?}, and this pool by {own:?}",
                        cache.push
                    )),
                );
            }
        }
        let given = Given {
            start: Start {
                claim: start.claim.clone(),
                runner: self.runner.clone(),
                run: run.clone(),
            },
            policy: gate,
            pool,
        };
        let own = Own {
            at: at.clone(),
            policy: Some(policy),
        };
        Ok((given, own, key))
    }

    /// The steps from the fifth on. The first that fails leaves nothing, and
    /// the signed result is left last, once the push is done.
    pub fn run(
        &self,
        s: &Sluice<'_>,
        programs: &Programs,
        clock: &dyn Clock,
        out: &mut dyn Write,
    ) -> Result<i32> {
        let (given, own, key) = self.checked(s)?;
        let start = &self.start;
        let left = self.dir.join("sign");
        let stated = self.stated(s.seams().tests, &given, &own, &left, clock, out);
        let mut envelope = step(7, "the statement", stated)?;
        let signer = &given.pool.signer;
        let signed = kms::sign_with(&mut envelope, signer, &start.key, |digest| {
            self.aws.sign(&start.key, digest)
        })
        .and_then(|()| kms::verify(&envelope, &start.key, &kms::public_half(&key.public)?));
        step(8, "the signature", signed)?;
        let signed = runs::signed_runs(envelope).pop();
        let signed = signed.context("the envelope holds no signature")?;

        let checkout = s.seams().checkout;
        let pushed = self.pushed(checkout, programs, &given, &own, &signed, &left, out);
        step(9, "the push", pushed)?;
        step(10, "the signed result", self.leaves(&signed, &own.at, out))?;
        Ok(0)
    }

    /// The envelope of what the tree bears out of the run's results, by the
    /// code that signs for a pool on GitHub.
    fn stated(
        &self,
        tests: &dyn Tests,
        given: &Given,
        own: &Own,
        left: &Path,
        clock: &dyn Clock,
        out: &mut dyn Write,
    ) -> Result<crate::signing::dsse::Envelope> {
        let start = &self.start;
        let zip = self.dir.join(names::RUN_ZIP);
        let key = names::result(&start.run_build, names::RUN_ZIP);
        let most = documents::ARTIFACT_MOST;
        let read = self.aws.get_object(&start.own.bucket, &key, &zip, most)?;
        if read.is_none() {
            bail!("the build that ran the checks left no {key}");
        }
        let repository = Some(start.repository.clone());
        let revision = &self.run.revision;
        let signed = statement(
            tests, given, own, revision, repository, &zip, left, clock, out,
        )?;
        // Read back as the leading host reads it. The bounds of GitHub's
        // attestations are not this pool's: the envelope has its own.
        let statement = signed.statement()?;
        SignedRun::of_statement(&serde_json::to_vec(&statement)?)?;
        statement.envelope()
    }

    /// Push the files that `signed` names by the pool's own command, with no
    /// shell, in a checkout of the default branch's newest commit; nothing
    /// where the policy there names no push.
    #[allow(clippy::too_many_arguments)]
    fn pushed(
        &self,
        checkout: &dyn Checkout,
        programs: &Programs,
        given: &Given,
        own: &Own,
        signed: &sluice_seams::SignedRun,
        left: &Path,
        out: &mut dyn Write,
    ) -> Result<()> {
        let Some(policy) = own.policy.as_ref().filter(|p| p.cache.is_some()) else {
            return Ok(());
        };
        let (Some(command), false) = (&self.start.push, runs::files_of(signed)?.is_empty()) else {
            return Ok(());
        };
        let push = |folder: &Path, place: &sluice_seams::Place| {
            let halt = Halt::default();
            let place = &place.path;
            let own = [(start::POOL_REGISTRY, self.start.registry.as_str())];
            run_push::push_with_no_shell(programs, command, folder, place, &self.path, &own, &halt)
        };
        PushedBy {
            checkout,
            claim: &given.start.claim,
            at: &own.at,
            settings: &policy.checkout,
            by: "sluice job sign",
            push: &push,
        }
        .push(signed, &left.join(documents::FILES), out)
    }

    fn leaves(
        &self,
        signed: &sluice_seams::SignedRun,
        at: &Rev,
        out: &mut dyn Write,
    ) -> Result<()> {
        let bytes = runs::stored(signed)?;
        if bytes.len() as u64 > RESULT_MOST {
            bail!("it is more than {RESULT_MOST} bytes");
        }
        let own = &self.start.own;
        let key = names::result(&own.build, names::SIGNED_RESULT);
        let policy = BTreeMap::from([(POLICY.to_string(), at.to_string())]);
        let made = self
            .aws
            .put_new(&own.bucket, &key, Content::Bytes(&bytes), &policy)?;
        if made == Made::There {
            bail!("{key} is there already, and this build did not write it");
        }
        writeln!(out, "left the signed result as {key}")?;
        Ok(())
    }
}
