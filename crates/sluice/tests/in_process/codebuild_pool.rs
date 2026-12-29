//! A run of a pool on CodeBuild from its start to its record, over the fakes
//! and a fake AWS: the build that runs the checks, the build that signs, and
//! the host that leads the branch, each with only what the one before it left
//! (`docs/codebuild-pool.md`).

use std::collections::BTreeMap;
use std::path::{Path, PathBuf};
use std::sync::Arc;
use std::time::Duration;

use base64::Engine as _;
use p256::ecdsa::SigningKey;
use p256::pkcs8::EncodePublicKey as _;
use sluice::job::codebuild::{of_the_pool, Fetch, Installs, RunBuild, SignBuild};
use sluice::pool_hand_over::{unpack, HandOver, RunEnd, RunInputs, SignedRun, Unstarted};
use sluice::profiles::checks::{run_keeps, Checks};
use sluice::profiles::codebuild::aws::Aws as _;
use sluice::profiles::codebuild::forge::{Forge, Held};
use sluice::profiles::codebuild::names::{Names, Start};
use sluice::profiles::codebuild::start::{self, RunFile, Variables};
use sluice::profiles::codebuild::Builds;
use sluice::profiles::local_refs::LocalRefs;
use sluice::programs::Programs;
use sluice::setup_install::Machine;
use sluice::signing::address::Address;
use sluice::signing::dsse::{Envelope, IN_TOTO};
use sluice::signing::kms;
use sluice::source_pack::{Git, Source};
use sluice::Pause;
use sluice_core::policy::{KeyArn, POLICY_PATH};
use sluice_core::records::{to_line, ResultLine, RunState};
use sluice_core::{Seams, Sluice};
use sluice_fakes::Fakes;
use sluice_seams::{Launch, Outcome, Rev, Setting, Tests as _};
use sluice_setup::Resolved;
use weir_resident::kit::Kit;

use crate::pool_hand_over::Checkouts;
use crate::support;
use fake::{Fake, ACCOUNT, REGION};
use scratch_repo::ScratchRepo;

/// What the fake AWS names beside itself.
mod aws {
    pub use sluice::profiles::codebuild::aws::*;
}

#[allow(dead_code)]
#[path = "../../src/profiles/codebuild/fake.rs"]
mod fake;

#[allow(dead_code)]
#[path = "../../src/scratch_repo.rs"]
mod scratch_repo;

const KEY: &str = "arn:aws:kms:us-west-2:111122223333:key/1234abcd-12ab-34cd-56ef-1234567890ab";
const OTHER_KEY: &str =
    "arn:aws:kms:us-west-2:111122223333:key/ffffffff-12ab-34cd-56ef-1234567890ab";
const POOL: &str = "acme-pool";
const RUN: &str = "acme-pool-run-linux-x64";
const SIGN: &str = "acme-pool-sign";
const SHOP: &str = "https://github.com/acme/shop";

/// Each wait goes on.
struct GoesOn;

impl Pause for GoesOn {
    fn pause(&self) -> bool {
        true
    }
}

/// A source that holds the ids of its two commits alone, as the commits of the
/// fakes' world are in no repository of git's.
struct Ids;

impl Source for Ids {
    fn pack(&self, _: &Path, base: &Rev, revision: &Rev, into: &Path) -> anyhow::Result<()> {
        Ok(std::fs::write(into, format!("{base} {revision}"))?)
    }

    fn unpack(
        &self,
        packed: &Path,
        into: &Path,
        _: &str,
        base: &Rev,
        revision: &Rev,
    ) -> anyhow::Result<()> {
        let held = std::fs::read_to_string(packed)?;
        anyhow::ensure!(held == format!("{base} {revision}"), "another source");
        Ok(std::fs::create_dir(into)?)
    }
}

/// A machine that installs nothing, and keeps the archive that it would take
/// for each release.
struct Kept {
    arch: &'static str,
    archives: std::cell::RefCell<Vec<String>>,
    fails: Option<&'static str>,
}

impl Kept {
    fn on(arch: &'static str) -> Kept {
        Kept {
            arch,
            archives: Default::default(),
            fails: None,
        }
    }
}

impl Installs for Kept {
    fn install(&self, setups: &[Resolved]) -> anyhow::Result<BTreeMap<String, String>> {
        let nowhere = Path::new("/nonexistent");
        let machine = Machine {
            programs: &Programs::of_command()?,
            retries: &sluice::retry::Policy::command(),
            os: "linux",
            arch: self.arch,
            folder: nowhere,
            path: None,
            nix: nowhere,
            nix_settings: nowhere,
            root: false,
        };
        for release in setups.iter().flat_map(|s| &s.installs) {
            let archive = machine.archive_of(release)?;
            let at = format!("{} {:?}", release.name, archive.from);
            self.archives.borrow_mut().push(at);
        }
        match self.fails {
            Some(why) => anyhow::bail!("{why}"),
            None => Ok(sluice::profiles::checks::run_env_here()),
        }
    }
}

fn public(key: &SigningKey) -> String {
    let key = p256::PublicKey::from(key.verifying_key());
    let der = key.to_public_key_der().unwrap();
    base64::engine::general_purpose::STANDARD.encode(der.as_bytes())
}

/// The policy of a repository that uses the pool, signed for by `key`.
fn policy(key: &SigningKey) -> String {
    format!(
        "[tests]\nrunner = \"fake\"\n\n[checkout]\n\n\
         [branches.main]\nrequire = [\"#gate\"]\nparallel = 4\ntimeout = \"20m\"\n\
         trust = [\"box\", \"aws\"]\nremote = \"origin\"\nsystems = [\"linux-x64\"]\n\
         \n[signers.box]\nssh = \"box ssh-ed25519 AAAA\"\n\
         \n[signers.aws]\nkms = \"{KEY}\"\npublic = \"{}\"\n\
         \n[pools.aws]\ncodebuild = {{ region = \"{REGION}\", pool = \"{POOL}\" }}\n\
         signer = \"aws\"\nrunners = {{ linux-x64 = \"linux-x64\" }}\n\
         \n[systems]\nlinux-x64 = {{ os = \"linux\", arch = \"x86_64\" }}\n",
        public(key)
    )
}

fn names() -> Names {
    let key = KeyArn::read(KEY).unwrap();
    Names::with(&key, REGION.into(), POOL.into())
}

/// The pool in the fake AWS, whose sign machine pushes by `push`.
fn pool_in_aws(key: &SigningKey, push: &str) -> Fake {
    let bucket = names().bucket();
    let own = [
        (start::POOL_NAME, POOL),
        (start::POOL_BUCKET, bucket.as_str()),
    ];
    let mut sign = own.to_vec();
    sign.extend([
        (start::POOL_KEY, KEY),
        (start::POOL_APP_ID, "4242"),
        (start::POOL_APP_SECRET, "acme-pool/app"),
        (start::POOL_PUSH, push),
        (
            start::POOL_REGISTRY,
            "111122223333.dkr.ecr.us-west-2.amazonaws.com/acme",
        ),
    ]);
    Fake::default()
        .with_project(RUN, &own)
        .with_project(SIGN, &sign)
        .with_key(KEY, key.clone())
        .with_secret("acme-pool/app", "the App's key")
}

/// The variables of the newest build of `project`, as its machine has them.
fn variables(aws: &Fake, project: &str) -> Variables {
    let build = aws.builds_of(project).pop().expect("a build is started");
    let given = build.settings.variables.into_iter();
    let mut vars: Variables = given.map(|(name, v)| (name, v.value)).collect();
    vars.insert("CODEBUILD_BUILD_ARN".into(), build.arn);
    vars.insert("PATH".into(), "/usr/bin:/bin".into());
    vars
}

/// `f`'s host `name` as the one that leads `main`.
fn lead<'a>(f: &'a Fakes, name: &str) -> Sluice<'a> {
    f.world.be_host(name);
    f.sluice().as_peer(sluice_core::Peer {
        name: name.into(),
        repository: "this-repository".into(),
        lease: Duration::from_secs(300),
        alive: Duration::from_secs(120),
        signer: Some("box".into()),
        systems: None,
        expire_after: sluice_core::EXPIRE_AFTER,
        version: None,
    })
}

/// A repository that uses the pool, over the fakes, with a submission whose
/// run the host `a` claimed for the pool.
struct Whole {
    f: Fakes,
    aws: Fake,
    key: SigningKey,
    /// Its repository on disk, whose configuration names the remote.
    repo: ScratchRepo,
    dir: PathBuf,
}

impl Whole {
    fn new(kit: &Kit, name: &str) -> Whole {
        Whole::with(kit, name, "", |policy| policy)
    }

    /// As [`Whole::new`], whose pool pushes by `push` and whose policy `change`
    /// makes of the usual one.
    fn with(kit: &Kit, name: &str, push: &str, change: impl Fn(String) -> String) -> Whole {
        let key = SigningKey::random(&mut rand_core::OsRng);
        let f = Fakes::new();
        let policy = change(policy(&key));
        let files = [
            (POLICY_PATH, policy.as_str()),
            ("a/lib", "a1"),
            ("b/lib", "b1"),
        ];
        f.world.init("main", &files);
        f.world.platform("linux", "x86_64");
        f.world.task("a:test", "a/");
        f.world.task("b:test", "b/");
        let changes = [("a/lib", Some("a2")), ("b/lib", Some("b2"))];
        let head = f.world.work(&f.world.tip("main"), &changes);
        f.world.session("unit/a", "agent-a", &head);
        f.world.be_host("a");
        f.world.signs_as("box");
        f.world.no_room();
        let request = sluice_core::SubmitRequest {
            head: sluice_core::SubmitHead::Worktree("unit/a".into()),
            branch: "main".into(),
            after: Vec::new(),
            priority: 0,
            subject: None,
            trace: None,
            drive: None,
        };
        lead(&f, "a").submit(&request).unwrap().expect("accepted");
        lead(&f, "a").step("main").unwrap();
        let dir = support::folder(kit, name);
        let repo = ScratchRepo::at(&dir.join("repo"));
        repo.config(&format!("[remote \"origin\"]\n\turl = {SHOP}.git\n"));
        Whole {
            f,
            aws: pool_in_aws(&key, push),
            key,
            repo,
            dir,
        }
    }

    fn launched(&self) -> Launch {
        let launches = self.f.world.launches();
        let [launch] = &launches[..] else {
            panic!("one run is dispatched: {launches:?}");
        };
        assert_eq!(launch.kind.0, "codebuild");
        launch.clone()
    }

    /// The launcher of one host, which kept nothing.
    fn builds(&self) -> Builds {
        let clock = self.aws.clone();
        Builds::new(
            Box::new(self.aws.clone()),
            Box::new(Ids),
            self.repo.git_dir(),
            address_of(&self.repo),
            Box::new(move || clock.now()),
        )
    }

    /// The pools that a host with `[aws]` asks, or one without.
    fn checks(&self, aws: bool) -> Checks {
        checks(&self.repo.git_dir(), aws.then(|| self.builds()))
    }

    /// Start the run's build, as the host that leads does.
    fn starts(&self) {
        self.checks(true).launch(&self.launched()).unwrap();
    }

    /// The build that `vars` start, in the new folder `name`.
    fn run_build(&self, vars: &Variables, name: &str) -> anyhow::Result<RunBuild> {
        let dir = self.dir.join(name);
        std::fs::create_dir(&dir).unwrap();
        RunBuild::read(vars, Arc::new(self.aws.clone()), &self.aws, &Ids, &dir)
    }

    /// Run the checks of the newest run build on a machine of its own.
    fn runs(&self, name: &str, machine: &Kept) -> anyhow::Result<(i32, String)> {
        let build = self.run_build(&variables(&self.aws, RUN), name)?;
        self.f.world.be_host("runner");
        let host = support::FakeHost::new(self.f.world.clone(), 0);
        let mut out = Vec::new();
        let seams = self.f.seams();
        let code = build.run(seams, &host, machine, &self.f.clock, &GoesOn, &mut out)?;
        Ok((code, String::from_utf8(out).unwrap()))
    }

    /// The build of `project` ended as `status`.
    fn ends(&self, project: &str, status: &str) {
        let build = self.aws.builds_of(project).pop().unwrap();
        self.aws.ends(&build.arn, status);
    }

    /// The file `name` that the newest build of `project` left.
    fn left(&self, project: &str, name: &str) -> Option<(Vec<u8>, BTreeMap<String, String>)> {
        let build = self.aws.builds_of(project).pop().unwrap();
        let at = format!("{}/runs/{}/{name}", names().bucket(), build.arn);
        self.aws.state().files.get(&at).cloned()
    }

    /// What the run build left.
    fn hand_over(&self) -> HandOver {
        let (zip, _) = self.left(RUN, "sluice-run.zip").expect("a result");
        let into = tempfile::tempdir_in(&self.dir).unwrap();
        let into = into.path().join("artifact");
        unpack(std::io::Cursor::new(zip), &into).unwrap();
        HandOver::read_in(&into, &self.launched().claim).unwrap()
    }

    /// One round of the host `name`, which leads `main`: what it says of the
    /// pool's runs.
    fn records(&self, name: &str, aws: bool) -> Vec<String> {
        sluice::job::record_ended(&lead(&self.f, name), &self.checks(aws), "main").unwrap()
    }

    /// The run was started, ran and succeeded, and its signature was started.
    fn ran(&self) {
        self.starts();
        let (code, said) = self.runs("run", &Kept::on("x86_64")).unwrap();
        assert_eq!(code, 0, "{said}");
        self.ends(RUN, "SUCCEEDED");
        self.records("a", true);
        assert_eq!(self.aws.builds_of(SIGN).len(), 1);
    }

    /// Sign as the newest sign build does, in the new folder `name`.
    fn signs(&self, name: &str) -> anyhow::Result<String> {
        let dir = self.dir.join(name);
        std::fs::create_dir(&dir).unwrap();
        let world = &self.f.world;
        world.be_host("signer");
        let fetch = |start: &start::OfSign, key: &str| -> anyhow::Result<Fetch<'_>> {
            assert_eq!((start.app, key), (4242, "the App's key"));
            Ok(Box::new(|run, _| {
                Ok(Held {
                    default: world.tip("main"),
                    branch: world.tip(&run.branch),
                })
            }))
        };
        let vars = variables(&self.aws, SIGN);
        let build = SignBuild::read(&vars, Arc::new(self.aws.clone()), &fetch, &dir)?;
        let checkout = Checkouts {
            of: &self.f.checkout,
            dir: dir.join("places"),
        };
        let seams = Seams {
            checkout: &checkout,
            ..self.f.seams()
        };
        let mut out = Vec::new();
        let s = Sluice::new(seams, &self.f.clock);
        let code = build.run(&s, &Programs::of_command()?, &self.f.clock, &mut out)?;
        assert_eq!(code, 0);
        Ok(String::from_utf8(out).unwrap())
    }

    /// The signed result that the sign build left, its signature verified by
    /// the key's public half, with the commit beside it.
    fn signed(&self) -> (SignedRun, String) {
        let (bytes, metadata) = self.left(SIGN, "signed-result.json").expect("a result");
        let envelope: Envelope = serde_json::from_slice(&bytes).unwrap();
        let half = kms::public_half(&public(&self.key)).unwrap();
        kms::verify(&envelope, KEY, &half).unwrap();
        let statement = envelope.payload_of(IN_TOTO).unwrap();
        let signed = SignedRun::of_statement(&statement).unwrap();
        (signed, metadata["policy"].clone())
    }
}

/// The address of each remote of `repo` as its settings write it.
fn address_of(repo: &ScratchRepo) -> sluice::profiles::checks::AddressOf {
    let dir = repo.git_dir();
    std::sync::Arc::new(move |remote| {
        let url = sluice::profiles::pushed_refs::remote_url(&dir, remote)?;
        Ok(sluice::signing::address::Address::of_remote(&url))
    })
}

/// The check profile of the repository at `common`, whose host starts builds
/// through `builds`, or names no `[aws]`.
fn checks(common: &Path, builds: Option<Builds>) -> Checks {
    let checks = Checks::new(
        common,
        "sluice".into(),
        sluice::instance::Instance::from_file(None, 4).unwrap(),
        Programs::of_command().unwrap(),
    );
    match builds {
        Some(builds) => checks.with_pool("codebuild", Box::new(builds)),
        None => checks,
    }
}

/// `a-pools-job-start-is-its-claim-and-a-lost-job-lapses`: a host whose
/// settings name no `[aws]` starts no build, says so in the branch's status,
/// and gives the run to the next pool of the policy; and so does one whose
/// remote is not on github.com.
#[test]
fn a_host_with_no_aws_leaves_a_run_to_the_next_pool() {
    support::in_kit(|kit| {
        let dir = support::folder(&kit, "no-aws");
        let elsewhere = ScratchRepo::at(&dir.join("elsewhere"));
        elsewhere.config("[remote \"origin\"]\n\turl = https://git.example.com/acme/shop.git\n");
        let on_github = ScratchRepo::at(&dir.join("on-github"));
        on_github.config(&format!("[remote \"origin\"]\n\turl = {SHOP}.git\n"));
        let builds = |repo: &ScratchRepo| {
            let source = Box::new(Ids);
            let now = Box::new(chrono::Utc::now);
            Builds::new(
                Box::new(Fake::default()),
                source,
                repo.git_dir(),
                address_of(repo),
                now,
            )
        };
        let asks = |repo: &ScratchRepo, aws: bool| {
            let checks = checks(&repo.git_dir(), aws.then(|| builds(repo)));
            checks.cannot_ask("codebuild", "aws", Some("origin"))
        };
        assert_eq!(asks(&on_github, true), None);
        for (words, says) in [
            (
                asks(&on_github, false),
                "this host names no [aws], so it starts no build on [pools.aws]",
            ),
            (
                asks(&elsewhere, true),
                "[pools.aws] reads repositories on github.com alone, and origin is on \
                 git.example.com",
            ),
        ] {
            assert_eq!(words.as_deref(), Some(says));
            for next in [true, false] {
                let f = Fakes::new();
                let key = SigningKey::random(&mut rand_core::OsRng);
                let mut text = policy(&key);
                if next {
                    text = text.replace("trust = [\"box\", ", "trust = [\"box\", \"forge\", ");
                    text.push_str(
                        "\n[signers.forge]\ngithub = { workflow = \".github/workflows/sluice.yml\", \
                         ref = \"refs/heads/main\" }\n\
                         \n[pools.forge]\ngithub = { workflow = \".github/workflows/sluice.yml\" }\n\
                         signer = \"forge\"\nrunners = { linux-x64 = \"ubuntu-24.04\" }\n",
                    );
                }
                f.world
                    .init("main", &[(POLICY_PATH, &text), ("a/lib", "a1")]);
                f.world.platform("linux", "x86_64");
                f.world.task("a:test", "a/");
                let tip = f.world.tip("main");
                let head = f.world.work(&tip, &[("a/lib", Some("a2"))]);
                f.world.session("unit/a", "agent-a", &head);
                f.world.be_host("a");
                f.world.signs_as("box");
                f.world.no_room();
                f.world.cannot_ask_pool("aws", says);
                let request = sluice_core::SubmitRequest {
                    head: sluice_core::SubmitHead::Worktree("unit/a".into()),
                    branch: "main".into(),
                    after: Vec::new(),
                    priority: 0,
                    subject: None,
                    trace: None,
                    drive: None,
                };
                lead(&f, "a").submit(&request).unwrap().expect("accepted");
                lead(&f, "a").step("main").unwrap();
                let pools: Vec<String> = f.world.launches().into_iter().map(|l| l.pool).collect();
                let refusal = lead(&f, "a").pool_refusal("main").unwrap();
                let said = refusal.and_then(|r| Some(r.latest()?.said.clone()));
                match next {
                    true => assert_eq!(pools, ["forge"]),
                    false => {
                        assert!(pools.is_empty(), "{pools:?}");
                        assert_eq!(said.as_deref(), Some(says));
                    }
                }
            }
        }
    });
}

/// `a-confined-executor-is-started-with-names-alone@64f5ab7b5ac8`: the build
/// takes its run and its source from the start alone. A run or a source that is
/// not the start's installs nothing and runs nothing.
#[test]
fn a_run_build_runs_its_checks_from_the_source_alone() {
    support::in_kit(|kit| {
        let p = Whole::new(&kit, "run-source");
        p.starts();
        let world = &p.f.world;
        let (version, results) = (world.version("main"), world.results_log());
        world.be_host("runner");
        world.refuse_state_reads("main", Some("no record is a build's to read"));
        let (code, said) = p.runs("run", &Kept::on("x86_64")).unwrap();
        assert_eq!(code, 0, "{said}");
        let launch = p.launched();
        let requests = world.requests();
        let [request] = &requests[..] else {
            panic!("one run: {requests:?}");
        };
        assert_eq!(request.revision, launch.combination);
        assert_eq!(request.required, launch.checks);
        assert_eq!(request.since, launch.since);
        assert_eq!(request.system.as_deref(), Some("linux-x64"));
        world.refuse_state_reads("main", None);
        assert_eq!(world.version("main"), version, "no state written");
        assert_eq!(world.results_log(), results, "nothing recorded");

        let vars = variables(&p.aws, RUN);
        let start = start_of(&launch);
        let bucket = names().bucket();
        for (name, file, bytes, says) in [
            ("other-run", start.run_file(), &b"{}"[..], "SHA-256"),
            ("other-source", start.source(), b"x y", "another source"),
        ] {
            let at = format!("{bucket}/{file}");
            let was = p.aws.state().files[&at].clone();
            let changed = (bytes.to_vec(), BTreeMap::new());
            p.aws.state().files.insert(at.clone(), changed);
            let refused = p.run_build(&vars, name).err().expect(name);
            assert!(format!("{refused:#}").contains(says), "{refused:#}");
            p.aws.state().files.insert(at, was);
        }
        let mut other = vars.clone();
        other.insert(
            "CODEBUILD_BUILD_ARN".into(),
            vars["CODEBUILD_BUILD_ARN"].replace("run-linux-x64", "run-other"),
        );
        let build = p.run_build(&other, "other-machine").unwrap();
        let host = support::FakeHost::new(world.clone(), 0);
        let (machine, mut out) = (Kept::on("x86_64"), Vec::new());
        let refused = build
            .run(p.f.seams(), &host, &machine, &p.f.clock, &GoesOn, &mut out)
            .unwrap_err();
        assert!(refused.to_string().contains("names no runner other"));
        assert_eq!(world.requests().len(), 1, "nothing else ran");
    });
}

/// The names of the start of `launch`.
fn start_of(launch: &Launch) -> Start {
    names().start(&Address::parse(SHOP).unwrap(), &launch.claim)
}

/// A check gets the environment that each run gets, which keeps no variable
/// of AWS, of the pool or of the start, and the build has none of them once
/// its checks run. Its repository has no remote and nothing of the one that
/// it was made from but the two commits, and a run of it asks the forge for
/// nothing.
#[test]
fn a_check_of_a_run_build_finds_no_credential() {
    support::in_kit(|kit| {
        let p = Whole::new(&kit, "run-credentials");
        p.starts();
        let mut vars = variables(&p.aws, RUN);
        let role = "AWS_CONTAINER_CREDENTIALS_RELATIVE_URI";
        vars.insert(role.into(), "/v2/credentials/x".into());
        let gone = of_the_pool(&vars);
        let own = [role, "CODEBUILD_BUILD_ARN", start::POOL_NAME];
        for name in start::OF_A_RUN.iter().chain(&own) {
            assert!(gone.contains(name), "{name} is removed");
            assert!(!run_keeps(name), "a run keeps no {name}");
        }
        assert!(!gone.contains(&"PATH"));

        let said = Some("no read of the forge is a build's");
        p.f.world.be_host("runner");
        p.f.world.refuse_reads("main", said);
        p.f.world.refuse_fetches("main", said);
        let (code, said) = p.runs("run", &Kept::on("x86_64")).unwrap();
        assert_eq!(code, 0, "{said}");
        for request in p.f.world.requests() {
            let kept: Vec<_> = request
                .place
                .env
                .keys()
                .filter(|n| vars.contains_key(*n))
                .collect();
            assert!(kept.is_empty(), "{kept:?}");
        }

        let from = ScratchRepo::at(&p.dir.join("from"));
        from.config("[remote \"origin\"]\n\turl = https://x:a-token@github.com/acme/shop.git\n");
        let older = from.commit(&[], &[("a/lib", "a0")]);
        let base = from.commit(&[&older], &[("a/lib", "a1")]);
        let revision = from.commit(&[&base], &[("a/lib", "a2")]);
        let git = Git(Programs::of_command().unwrap());
        let (packed, into) = (p.dir.join("source.pack"), p.dir.join("of-the-build.git"));
        git.pack(&from.git_dir(), &base, &revision, &packed)
            .unwrap();
        git.unpack(&packed, &into, "main", &base, &revision)
            .unwrap();
        let config = std::fs::read_to_string(into.join("config")).unwrap();
        for other in ["remote", "token", "credential"] {
            assert!(!config.contains(other), "{config}");
        }
        let refs = LocalRefs::open(&into).unwrap();
        let refs = refs.running(Programs::of_command().unwrap());
        use sluice_seams::Branch as _;
        assert!(refs.contains(&revision, &base).unwrap());
        assert!(!refs.holds(&older).unwrap(), "no older history");
    });
}

/// `a-pool-names-the-setup-of-its-machines@6f5c735edc51`: the build installs
/// the setups that the tree under test names, each release from its archive
/// for the machine that the build is on, and the run enters them in place of
/// the policy's toolchain. One that cannot be installed is what the run came
/// to, which the build that signs signs.
#[test]
fn a_run_build_installs_the_trees_setup() {
    support::in_kit(|kit| {
        let with_setup = |policy: String| {
            policy
                .replace(
                    "runner = \"fake\"\n",
                    "runner = \"fake\"\ntoolchain = [\"own\"]\n",
                )
                .replace(
                    "signer = \"aws\"\n",
                    "signer = \"aws\"\nsetup = \"devenv\"\n",
                )
        };
        let mut each = Vec::new();
        for arch in ["x86_64", "aarch64"] {
            let p = Whole::with(&kit, &format!("setup-{arch}"), "", with_setup);
            p.starts();
            let machine = Kept::on(arch);
            let (code, said) = p.runs("run", &machine).unwrap();
            assert_eq!(code, 0, "{said}");
            let requests = p.f.world.requests();
            let entered = ["devenv", "print-dev-env"].map(String::from).to_vec();
            assert_eq!(
                requests[0].tests.get("toolchain"),
                Some(&Setting::List(entered))
            );
            let archives = machine.archives.take();
            let of: Vec<&str> = archives
                .iter()
                .filter_map(|a| a.split(' ').next())
                .collect();
            assert_eq!(of, ["nix", "devenv"]);
            assert!(
                archives[0].contains(&format!("{arch}-linux")),
                "{archives:?}"
            );
            each.push(archives);
        }
        assert!(
            each[0].iter().zip(&each[1]).all(|(a, b)| a != b),
            "{each:?}"
        );

        let p = Whole::with(&kit, "setup-fails", "", with_setup);
        p.starts();
        let mut machine = Kept::on("x86_64");
        machine.fails = Some("nix 1 has another SHA-256");
        let (code, said) = p.runs("run", &machine).unwrap();
        assert_eq!(code, 0, "{said}");
        assert!(p.f.world.requests().is_empty(), "no check ran");
        let RunEnd::Unstarted(Unstarted::Failed(failed)) = p.hand_over().end else {
            panic!("the run did not start");
        };
        assert_eq!(failed.step, "setup");
        assert!(failed.words.contains("another SHA-256"), "{failed:?}");
    });
}

/// The build leaves one zip, once, under its own ARN, when its checkout is
/// released and so each process of its checks ended; and it ends well for a
/// check that failed. A build that finds a file of that name fails, and leaves
/// that file as it is.
#[test]
fn a_run_build_leaves_its_result_once() {
    support::in_kit(|kit| {
        let p = Whole::new(&kit, "run-once");
        p.f.world.fails_with("b:test", "b/lib", "b2");
        p.starts();
        let (code, said) = p.runs("run", &Kept::on("x86_64")).unwrap();
        assert_eq!(code, 0, "{said}");
        assert!(said.contains("failed: b:test"), "{said}");
        let place = p.f.world.made_places().pop().unwrap();
        assert!(p.f.world.released_places().contains(&place));
        let (released, left) = (
            said.find("released its checkout"),
            said.find("left the run"),
        );
        assert!(released.is_some() && released < left, "{said}");
        let RunEnd::Reported(report) = p.hand_over().end else {
            panic!("the run reported");
        };
        assert_eq!(report.tasks.len(), 2);

        let first = p.left(RUN, "sluice-run.zip");
        let refused = p.runs("again", &Kept::on("x86_64")).unwrap_err();
        assert!(
            refused.to_string().contains("is there already"),
            "{refused}"
        );
        assert_eq!(p.left(RUN, "sluice-run.zip"), first);
        let state = p.aws.state();
        let runs = state.files.keys().filter(|k| k.contains("/runs/"));
        assert_eq!(runs.count(), 1);
    });
}

/// A repository on disk as the forge, and one run of it.
struct OnDisk {
    repo: ScratchRepo,
    run: RunInputs,
    policy: String,
}

/// The sign build's start of `run`, whose run build succeeded.
fn sign_started(aws: &Fake, run: &RunInputs) -> Variables {
    let names = names();
    let claim = format!("pool/aws/12-{}", &run.revision.as_str()[..12]);
    let start = names.start(&Address::parse(SHOP).unwrap(), &claim);
    let file = RunFile::of(run.clone()).unwrap();
    let content = sluice::profiles::codebuild::aws::Content::Bytes(&file.bytes);
    let none = BTreeMap::new();
    aws.put_new(&names.bucket(), &start.run_file(), content, &none)
        .unwrap();
    let begins = |machine: &str, input: serde_json::Value| {
        let door = names.door(machine);
        aws.start_execution(&door, start.run(), &input.to_string())
            .unwrap();
        aws.builds_of(machine).pop().unwrap().arn
    };
    let run_build = begins(
        RUN,
        serde_json::json!({
            start::CLAIM: claim,
            start::RUN: "https://aws.fake/run",
            start::RUN_SHA256: file.sha256(),
            start::SOURCE: "https://aws.fake/source",
        }),
    );
    aws.ends(&run_build, "SUCCEEDED");
    begins(
        SIGN,
        serde_json::json!({
            start::REPOSITORY: SHOP,
            start::CLAIM: claim,
            start::RUN: start.run_file(),
            start::RUN_SHA256: file.sha256(),
            start::RUN_BUILD: run_build,
        }),
    );
    variables(aws, SIGN)
}

/// `a-confined-executor-is-started-with-names-alone@64f5ab7b5ac8`: the build
/// signs for a commit that the forge holds for the run, under a policy that
/// the default branch holds, whatever its start says. The forge is a
/// repository on disk, read as GitHub's is, with its files left for later.
#[test]
fn the_sign_build_signs_only_what_the_forge_holds() {
    support::in_kit(|kit| {
        let key = SigningKey::random(&mut rand_core::OsRng);
        let signs = |name: &str, change: &dyn Fn(&mut OnDisk)| -> String {
            let dir = support::folder(&kit, name);
            let repo = ScratchRepo::at(&dir.join("forge"));
            repo.config("[uploadpack]\n\tallowFilter = true\n\tallowAnySHA1InWant = true\n");
            std::fs::write(repo.git_dir().join("HEAD"), "ref: refs/heads/main\n").unwrap();
            let policy = policy(&key);
            let older = repo.commit(&[], &[("a/lib", "a0")]);
            let base = repo.commit(&[&older], &[(POLICY_PATH, &policy), ("a/lib", "a1")]);
            let revision = repo.commit(&[&base], &[(POLICY_PATH, &policy), ("a/lib", "a2")]);
            repo.set_ref("refs/heads/main", &base);
            repo.set_ref("refs/sluice/combinations/main/c3", &revision);
            let mut on_disk = OnDisk {
                repo,
                policy,
                run: RunInputs {
                    branch: "main".into(),
                    base: base.clone(),
                    combination: Some("c3".into()),
                    revision,
                    checks: vec!["a:test".into()],
                    since: Some(base),
                    always: Vec::new(),
                    system: Some("linux-x64".into()),
                    no_replay: false,
                },
            };
            change(&mut on_disk);
            let aws = pool_in_aws(&key, "");
            let vars = sign_started(&aws, &on_disk.run);
            let url = format!("file://{}", on_disk.repo.git_dir().display());
            let programs = Programs::of_command().unwrap();
            let fetch = |_: &start::OfSign, _: &str| -> anyhow::Result<Fetch<'_>> {
                Ok(Box::new(|run, into| {
                    let forge = Forge {
                        programs: &programs,
                        retries: &sluice::retry::Policy::command(),
                        url: &url,
                        token: None,
                    };
                    forge.fetch(run, into)
                }))
            };
            let of_build = dir.join("build");
            std::fs::create_dir(&of_build).unwrap();
            let refused = (|| {
                let read = SignBuild::read(&vars, Arc::new(aws.clone()), &fetch, &of_build)?;
                let refs = LocalRefs::open(&read.repository)?.running(programs.clone());
                let f = Fakes::new();
                let seams = Seams {
                    branch: &refs,
                    ..f.seams()
                };
                let s = Sluice::new(seams, &f.clock);
                read.run(&s, &programs, &f.clock, &mut Vec::new())
            })();
            let state = aws.state();
            assert!(
                !state.calls.iter().any(|c| c.starts_with("Sign ")),
                "{name}"
            );
            assert!(!state.files.keys().any(|k| k.contains("signed-result")));
            drop(state);
            format!("{:#}", refused.expect_err(name))
        };
        /// The default branch at a commit whose policy `change` made.
        fn lands(on: &mut OnDisk, change: impl Fn(&str) -> String) {
            let policy = change(&on.policy);
            let files = [(POLICY_PATH, policy.as_str()), ("a/lib", "a1")];
            let at = on.repo.commit(&[&on.run.base], &files);
            on.repo.set_ref("refs/heads/main", &at);
        }

        // One that the forge holds goes on to what its run build left.
        let left_none = "the build that ran the checks left no";
        for (name, change) in [
            ("holds", (&|_: &mut OnDisk| {}) as &dyn Fn(&mut OnDisk)),
            ("holds-in-its-branch", &|on| {
                on.run.combination = None;
                on.repo.set_ref("refs/heads/main", &on.run.revision);
            }),
        ] {
            let said = signs(name, change);
            assert!(said.contains(left_none), "{name}: {said}");
        }

        let cases: [(&str, &str, &dyn Fn(&mut OnDisk)); 10] = [
            ("no-pool", "the policy names no pool aws", &|on| {
                lands(on, |p| p.replace("[pools.aws]", "[pools.other]"))
            }),
            ("other-key", "names the key", &|on| {
                lands(on, |p| p.replace(KEY, OTHER_KEY))
            }),
            (
                "other-region",
                "is the pool acme-pool in us-east-1",
                &|on| lands(on, |p| p.replace("us-west-2", "us-east-1")),
            ),
            ("not-governed", "no [branches] table governs x", &|on| {
                on.repo.set_ref("refs/heads/x", &on.run.base);
                on.repo
                    .set_ref("refs/sluice/combinations/x/c3", &on.run.revision);
                on.run.branch = "x".into();
            }),
            ("other-runner", "names no runner linux-x64", &|on| {
                lands(on, |p| {
                    p.replace("linux-x64 = \"linux-x64\"", "linux-x64 = \"java\"")
                })
            }),
            (
                "base-off-the-branch",
                "the forge's main does not hold",
                &|on| {
                    let files = [(POLICY_PATH, on.policy.as_str()), ("a/lib", "x")];
                    on.run.base = on.repo.commit(&[], &files);
                },
            ),
            ("base-not-under-it", "the run's base", &|on| {
                let tip = on
                    .repo
                    .commit(&[&on.run.base], &[(POLICY_PATH, &on.policy)]);
                on.repo.set_ref("refs/heads/main", &tip);
                on.run.base = tip;
            }),
            ("other-commit", "the forge has", &|on| {
                let revision = on.run.revision.clone();
                on.run.revision = on.repo.commit(&[&revision], &[("a/lib", "a3")]);
            }),
            ("no-combination", "the forge has nothing at", &|on| {
                on.run.combination = Some("c4".into());
            }),
            ("a-pull-requests-head", "main does not hold", &|on| {
                on.repo.set_ref("refs/pull/5/head", &on.run.revision);
                on.run.combination = None;
            }),
        ];
        for (name, says, change) in cases {
            let said = signs(name, change);
            assert!(said.contains(says), "{name}: {said}");
            assert!(
                said.starts_with("step 4") || said.starts_with("step 5"),
                "{said}"
            );
        }
    });
}

/// The build that signs keeps of a run what the tree bears out, by the code
/// that signs for a pool on GitHub: it names the repository that it read at
/// the forge, the run and its claim, and leaves out a result whose key the
/// tree does not have. It starts no run, and reads and writes no record.
#[test]
fn a_sign_builds_statement_names_what_the_tree_bears_out() {
    support::in_kit(|kit| {
        let p = Whole::new(&kit, "sign-bears-out");
        p.ran();
        let world = &p.f.world;
        world.forges("b:test");
        let (runs, version) = (world.requests().len(), world.version("main"));
        world.be_host("signer");
        world.refuse_state_reads("main", Some("no record is a build's to read"));
        let said = p.signs("sign").unwrap();
        world.refuse_state_reads("main", None);
        assert!(said.contains("not signed: b:test"), "{said}");
        assert_eq!(world.requests().len(), runs, "nothing of it ran");
        assert_eq!(world.version("main"), version, "no state written");

        let (signed, commit) = p.signed();
        let launch = p.launched();
        let results: Vec<_> = signed.run.results.iter().map(|r| &r.check).collect();
        assert_eq!(results, ["a:test"]);
        let left: Vec<_> = signed.told.left.iter().map(|n| &n.task).collect();
        assert_eq!(left, ["b:test"]);
        assert_eq!(signed.run.repository, Address::parse(SHOP));
        assert_eq!(signed.run.claim.as_deref(), Some(launch.claim.as_str()));
        assert_eq!(signed.run.combination, launch.combination);
        assert_eq!(signed.run.claims.system, "linux-x64");
        assert_eq!(signed.told.base, launch.base);
        assert_eq!(commit, world.tip("main").as_str());
    });
}

/// The build signs, verifies by the policy's `public`, pushes, and leaves its
/// result last and once. A push that fails, a push that is not the pool's own
/// and another `public` leave nothing.
#[test]
fn a_sign_build_leaves_its_result_after_the_push() {
    support::in_kit(|kit| {
        let made = |name: &str, own: &str, policys: &str| {
            let pushed = kit.state().join(format!("{name}-pushed"));
            let at = pushed.to_str().unwrap();
            let (own, policys) = (own.replace("<at>", at), policys.replace("<at>", at));
            let with = |policy: String| format!("{policy}\n[cache]\npush = \"{policys}\"\n");
            let p = Whole::with(&kit, name, &own, with);
            p.starts();
            let (code, said) = p.runs("run", &Kept::on("x86_64")).unwrap();
            assert_eq!(code, 0, "{said}");
            // What the check made, which the fakes' run leaves in no folder.
            p.with_a_file();
            p.ends(RUN, "SUCCEEDED");
            p.records("a", true);
            (p, pushed)
        };
        let copy = "cp -R {folder} <at>";
        let (p, pushed) = made("push-once", copy, copy);
        let said = p.signs("sign").unwrap();
        let (signed, _) = p.signed();
        let files: Vec<&String> = signed
            .run
            .results
            .iter()
            .flat_map(|r| r.files.keys())
            .collect();
        assert_eq!(files.len(), 1, "{said}");
        assert!(pushed.join(files[0]).is_file(), "{said}");
        let (push, left) = (said.find("pushed 1 files"), said.find("left the signed"));
        assert!(push.is_some() && push < left, "{said}");
        let place = p.f.world.made_places().pop().unwrap();
        assert!(place.ends_with("/push"), "{place}");
        assert!(p.f.world.released_places().contains(&place));
        let first = p.left(SIGN, "signed-result.json");
        std::fs::remove_dir_all(&pushed).unwrap();
        let again = format!("{:#}", p.signs("again").unwrap_err());
        assert!(again.starts_with("step 10"), "{again}");
        assert_eq!(p.left(SIGN, "signed-result.json"), first);

        let refused = |p: &Whole, step: &str, says: &[&str]| {
            let why = format!("{:#}", p.signs("sign").unwrap_err());
            assert!(why.starts_with(step), "{why}");
            for part in says {
                assert!(why.contains(part), "{why}");
            }
            assert_eq!(p.left(SIGN, "signed-result.json"), None);
        };
        let none = "false {folder}";
        refused(&made("push-fails", none, none).0, "step 9, ", &[]);
        let (p, pushed) = made("push-other", none, copy);
        refused(&p, "step 6, ", &["false {folder}", "cp -R {folder}"]);
        assert!(!pushed.exists());

        let (p, pushed) = made("other-public", copy, copy);
        let other = SigningKey::random(&mut rand_core::OsRng);
        p.aws.state().keys.insert(KEY.into(), other);
        refused(&p, "step 8, ", &["does not verify"]);
        assert!(!pushed.exists());
    });
}

impl Whole {
    /// The file that the first check of the newest run build made, in what
    /// that build left.
    fn with_a_file(&self) {
        let RunEnd::Reported(report) = self.hand_over().end else {
            panic!("the run reported");
        };
        let task = report.tasks.iter().find(|t| t.task == "a:test").unwrap();
        let name = format!("{}.tar.gz", task.hash);
        let build = self.aws.builds_of(RUN).pop().unwrap();
        let at = format!("{}/runs/{}/sluice-run.zip", names().bucket(), build.arn);
        let mut state = self.aws.state();
        let (zip, _) = state.files.get_mut(&at).unwrap();
        let into = tempfile::tempdir_in(&self.dir).unwrap();
        let into = into.path().join("artifact");
        unpack(std::io::Cursor::new(&*zip), &into).unwrap();
        std::fs::create_dir_all(into.join("files")).unwrap();
        std::fs::write(into.join("files").join(name), "made").unwrap();
        *zip = crate::pool_hand_over::zipped(&into);
    }

    /// Whether each recorded run pushed its files.
    fn pushed(&self) -> Vec<Option<bool>> {
        let ends = self.f.world.events().into_iter();
        ends.filter_map(|e| match e {
            sluice_events::Event::RunFinished(e) => Some(e.files_pushed),
            _ => None,
        })
        .collect()
    }
}

/// `a-run-ends-with-the-push-of-its-cache-entries@f90f88c1f612`: whether a
/// run on CodeBuild pushed its files is what the policy says at the commit
/// that came with the result, and never the build's own word; and a pool's
/// push is asked of the remote's default branch before a run is claimed for
/// it.
#[test]
fn a_codebuild_runs_push_is_read_from_the_default_branch() {
    support::in_kit(|kit| {
        let push = "true {folder}";
        let pushing = |policy: String| format!("{policy}\n[cache]\npush = \"{push}\"\n");
        for (name, removes, says) in [
            ("read-pushes", false, Some(true)),
            ("read-pushes-nothing", true, Some(false)),
        ] {
            let p = Whole::with(&kit, name, push, pushing);
            p.starts();
            p.runs("run", &Kept::on("x86_64")).unwrap();
            p.with_a_file();
            p.ends(RUN, "SUCCEEDED");
            p.records("a", true);
            p.signs("sign").unwrap();
            p.ends(SIGN, "SUCCEEDED");
            let world = &p.f.world;
            if removes {
                // The commit beside the result is one whose policy names no
                // push.
                let policy = policy(&p.key);
                let at = world.work(&world.tip("main"), &[(POLICY_PATH, Some(&policy))]);
                let mut state = p.aws.state();
                let result = state
                    .files
                    .iter_mut()
                    .find(|(k, _)| k.ends_with("signed-result.json"));
                let (_, (_, metadata)) = result.unwrap();
                metadata.insert("policy".into(), at.to_string());
            }
            let said = p.records("a", true);
            assert!(said[0].starts_with("ended pool/aws/"), "{said:?}");
            assert_eq!(p.pushed(), [says], "{name}");
        }

        let p = Whole::new(&kit, "read-branch");
        p.repo
            .set_ref("refs/remotes/origin/main", &Rev::new("a".repeat(40)));
        std::fs::write(
            p.repo.git_dir().join("refs/remotes/origin/HEAD"),
            "ref: refs/remotes/origin/main\n",
        )
        .unwrap();
        let signer = p.launched().signer;
        let read = p.checks(true).workflow_branch(&signer, Some("origin"));
        assert_eq!(read.as_deref(), Some("main"));
    });
}

/// A run on a pool in AWS goes the whole way: claimed, started, run, signed,
/// recorded and landed, on a drive with no account. The host that leads
/// changes between the two builds and finds the run by its claim alone, and
/// the one that lands names no `[aws]`, since a landing asks AWS nothing.
#[test]
fn a_combination_lands_on_a_codebuild_pools_result() {
    support::in_kit(|kit| {
        let p = Whole::new(&kit, "whole-way");
        let world = &p.f.world;
        let tip = world.tip("main");
        let launch = p.launched();
        let moves = || {
            let builds = p.checks(true);
            let (kind, runners) = (&launch.kind, runners());
            let job = builds.job(kind, &runners, &launch.claim, Some("origin"));
            world.move_job(&launch.claim, job.unwrap());
        };
        p.starts();
        moves();
        lead(&p.f, "a").step("main").unwrap();
        let (code, said) = p.runs("run", &Kept::on("x86_64")).unwrap();
        assert_eq!(code, 0, "{said}");
        p.ends(RUN, "SUCCEEDED");
        moves();

        // `a` is gone, and `b` leads once its lease has passed.
        p.takes_the_lead("b");
        assert_eq!(p.records("b", true), Vec::<String>::new());
        assert_eq!(p.aws.builds_of(SIGN).len(), 1, "b starts the signature");
        p.records("b", true);
        assert_eq!(
            p.aws.builds_of(SIGN).len(),
            1,
            "a round starts no second one"
        );
        moves();
        p.signs("sign").unwrap();
        p.ends(SIGN, "SUCCEEDED");
        // The fakes read no signature of a key service, so the results are
        // signed as the leading host's too.
        p.f.world.record_results(&p.lines());
        let said = p.records("b", true);
        assert!(said[0].starts_with("ended pool/aws/"), "{said:?}");

        let stored = crate::pool_hand_over::stored(&p.f);
        let [stored] = &stored[..] else {
            panic!("one signed result is recorded: {}", stored.len());
        };
        assert_eq!(stored.signer, "aws");
        let whole = sluice::signing::runs::stored(stored).unwrap();
        assert_eq!(Some(whole), p.left(SIGN, "signed-result.json").map(|f| f.0));
        p.signed();

        let calls = p.aws.state().calls.len();
        p.takes_the_lead("c");
        let landed = (0..6).any(|_| {
            p.records("c", false);
            lead(&p.f, "c").step("main").unwrap();
            world.tip("main") != tip
        });
        assert!(landed, "the combination lands");
        assert_eq!(
            p.aws.state().calls.len(),
            calls,
            "a landing asks AWS nothing"
        );
        assert_eq!(p.aws.builds_of(RUN).len(), 1, "no check ran again");
        let snap = p.f.sluice().seams().state.read("main").unwrap();
        let line = sluice_core::line::Line::load("main", snap).unwrap();
        assert!(!line.runs().any(|(_, _, r)| r.state == RunState::Running));
    });
}

fn runners() -> BTreeMap<String, String> {
    [("linux-x64".into(), "linux-x64".into())].into()
}

impl Whole {
    /// The host `name`, with no room of its own, leads `main` once the lease of
    /// the one before it has passed.
    fn takes_the_lead(&self, name: &str) {
        let world = &self.f.world;
        world.be_host(name);
        world.no_room();
        let step = || lead(&self.f, name).step("main").unwrap();
        assert_eq!(step(), sluice_core::step::Step::Led);
        world.advance(chrono::Duration::minutes(6));
        step();
        let snap = self.f.sluice().seams().state.read("main").unwrap();
        let line = sluice_core::line::Line::load("main", snap).unwrap();
        assert_eq!(line.doc.lead.as_deref(), Some(name));
    }

    /// The results of the run, as a host that ran it records them.
    fn lines(&self) -> Vec<u8> {
        let RunEnd::Reported(report) = self.hand_over().end else {
            panic!("the run reported");
        };
        let launch = self.launched();
        let line = |t| {
            let line = ResultLine::of(
                "2026-11-16T03:00:00Z",
                t,
                &report.executor,
                &launch.branch,
                &launch.combination,
                None,
                launch.system.as_deref(),
            );
            to_line(&line)
        };
        assert!(report.tasks.iter().all(|t| t.outcome == Outcome::Pass));
        report.tasks.iter().flat_map(line).collect()
    }
}

/// `sluice pool check` of a branch whose policy names the pool: what differs
/// of its projects in AWS from what the policy says, each by its name. It
/// starts nothing. A host with no `[aws]` says so, and the check fails.
#[test]
fn pool_check_reads_a_codebuild_pool() {
    let key = SigningKey::random(&mut rand_core::OsRng);
    let pushing = |push: &str| format!("{}\n[cache]\npush = \"{push}\"\n", policy(&key));
    let push = "timber push {folder}";
    let check = |policy: &str, aws: Option<&Fake>| {
        let f = Fakes::new();
        f.world.init("main", &[(POLICY_PATH, policy)]);
        let mut out = Vec::new();
        let aws = aws.map(|a| a as &dyn sluice::profiles::codebuild::aws::Reach);
        let code = sluice::pool::check(&f.sluice(), aws, "main", &mut out).unwrap();
        (code, String::from_utf8(out).unwrap())
    };

    let aws = pool_in_aws(&key, push);
    let (code, said) = check(&pushing(push), Some(&aws));
    assert_eq!(code, 0, "{said}");
    assert!(
        said.contains("ok      [pools.aws] is the pool acme-pool in us-west-2, as the policy says"),
        "{said}"
    );
    let role = "arn:aws:iam::111122223333:role/acme-pool-starter";
    assert_eq!(aws.state().sessions, [role]);
    let calls = aws.state().calls.clone();
    assert!(
        calls.iter().all(|c| {
            let read = ["BatchGetProjects ", "DescribeKey ", "GetPublicKey "];
            read.iter().any(|r| c.starts_with(r))
        }),
        "{calls:?}"
    );

    let another = policy(&SigningKey::random(&mut rand_core::OsRng));
    let (code, said) = check(&another, Some(&pool_in_aws(&key, "")));
    assert_eq!(code, sluice::FAILED, "{said}");
    let says = "failed  [pools.aws]: [signers.aws] public is not the public half of the key";
    assert!(said.contains(says), "{said}");
    let disabled = pool_in_aws(&key, "");
    // In one statement, so that the check finds the fake's lock free.
    (disabled.state().key_states).insert(KEY.into(), "Disabled".into());
    let (code, said) = check(&policy(&key), Some(&disabled));
    assert_eq!(code, sluice::FAILED, "{said}");
    assert!(
        said.contains(&format!("the key {KEY} is Disabled")),
        "{said}"
    );

    let other = pushing("weir push {folder}")
        .replace(KEY, OTHER_KEY)
        .replace("linux-x64 = \"linux-x64\"", "linux-x64 = \"java\"");
    let (code, said) = check(&other, Some(&aws));
    assert_eq!(code, sluice::FAILED, "{said}");
    for part in [
        "failed  [pools.aws]: CodeBuild has no project acme-pool-run-java",
        &format!("failed  [pools.aws]: [signers.aws] names the key {OTHER_KEY}"),
        "failed  [pools.aws]: [cache] pushes by \"weir push {folder}\", and acme-pool-sign by \
         \"timber push {folder}\"",
    ] {
        assert!(said.contains(part), "{part}: {said}");
    }
    let (code, said) = check(&policy(&key), Some(&Fake::default()));
    assert_eq!(code, sluice::FAILED, "{said}");
    assert!(said.contains("CodeBuild has no project acme-pool-sign, which signs"));

    let refused = pool_in_aws(&key, "");
    refused.state().no_session = Some("AWS refused the profile acme-builds: expired".into());
    for (aws, says) in [
        (
            None,
            "failed  this host names no [aws], so it cannot read [pools.aws]",
        ),
        (
            Some(&refused),
            "failed  [pools.aws] could not be read: AWS refused the profile acme-builds: expired",
        ),
    ] {
        let (code, said) = check(&policy(&key), aws);
        assert_eq!(code, sluice::FAILED, "{said}");
        assert!(said.contains(says), "{said}");
    }
    assert_eq!(ACCOUNT, names().account);
}
