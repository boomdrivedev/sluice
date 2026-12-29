//! The launcher over the fake AWS and a repository on disk whose remote is on
//! GitHub.

use std::collections::BTreeMap;
use std::time::Duration;

use p256::ecdsa::SigningKey;
use p256::pkcs8::EncodePublicKey as _;
use sluice_seams::{Job, Launch, Rev, Setting};

use super::aws::Addresses as _;
use super::fake::{Fake, ACCOUNT, REGION};
use super::start::{self, RunFile};
use super::*;
use crate::pool_hand_over::Of;
use crate::programs::Programs;
use crate::scratch_repo::ScratchRepo;
use crate::signing::statement::tests::run as a_run;
use crate::signing::{kms, runs};
use crate::source_pack;

const CLAIM: &str = "pool/aws/12-4f2c9e1b7a30";
const RUN: &str = "acme-pool-run-linux-x64";
const SIGN: &str = "acme-pool-sign";
const BUCKET: &str = "acme-pool-111122223333-us-west-2";
const RESULT: &str = "signed-result.json";

/// A pool on CodeBuild in the fake AWS, and a repository that uses it.
struct Pool {
    aws: Fake,
    repo: ScratchRepo,
    programs: Programs,
    key: SigningKey,
    base: Rev,
    revision: Rev,
}

fn key_arn() -> String {
    format!("arn:aws:kms:{REGION}:{ACCOUNT}:key/1234abcd-12ab-34cd-56ef-1234567890ab")
}

fn texts(of: &[(&str, String)]) -> Setting {
    let texts = of
        .iter()
        .map(|(name, text)| (name.to_string(), Setting::Text(text.clone())));
    Setting::Tables(vec![texts.collect()])
}

fn kind() -> (String, Setting) {
    let table = texts(&[
        ("region", REGION.into()),
        ("pool", "acme-pool".into()),
        ("key", key_arn()),
    ]);
    ("codebuild".into(), table)
}

fn runners() -> BTreeMap<String, String> {
    [("linux-x64".into(), "linux-x64".into())].into()
}

impl Pool {
    fn on(kit: &weir_resident::kit::Kit, remote: &str) -> Pool {
        // A test has more than one, each in a folder of its own.
        std::fs::create_dir_all(kit.state()).unwrap();
        let folder = tempfile::tempdir_in(kit.state()).unwrap().keep();
        let repo = ScratchRepo::new(&folder, "codebuild-pool");
        repo.config(&format!("[remote \"origin\"]\n\turl = {remote}\n"));
        let base = repo.commit(&[], &[("lib/a", "1\n")]);
        let revision = repo.commit(&[&base], &[("lib/a", "2\n")]);
        Pool {
            aws: Fake::default()
                .with_project(RUN, &[])
                .with_project(SIGN, &[]),
            repo,
            programs: Programs::of_command().unwrap(),
            key: SigningKey::random(&mut rand_core::OsRng),
            base,
            revision,
        }
    }

    fn new(kit: &weir_resident::kit::Kit) -> Pool {
        Pool::on(kit, "git@github.com:Acme/shop.git")
    }

    /// The launcher of one host, which kept nothing.
    fn host(&self) -> Builds {
        let dir = self.repo.git_dir();
        self.host_at(Arc::new(move |remote| {
            let url = crate::profiles::pushed_refs::remote_url(&dir, remote)?;
            Ok(Address::of_remote(&url))
        }))
    }

    /// As [`Pool::host`], of a host that reads its repository's address by
    /// `address`.
    fn host_at(&self, address: AddressOf) -> Builds {
        let clock = self.aws.clone();
        Builds::new(
            Box::new(self.aws.clone()),
            Box::new(crate::source_pack::Git(self.programs.clone())),
            self.repo.git_dir(),
            address,
            Box::new(move || clock.now()),
        )
    }

    fn launch(&self) -> Launch {
        Launch {
            pool: "aws".into(),
            kind: kind(),
            signer: self.signer(),
            runner: "linux-x64".into(),
            remote: Some("origin".into()),
            branch: "main".into(),
            base: self.base.clone(),
            candidate: Some("12".into()),
            combination: self.revision.clone(),
            checks: vec!["cli:build".into(), "cli:test".into()],
            since: None,
            always: Vec::new(),
            system: Some("linux-x64".into()),
            no_replay: false,
            claim: CLAIM.into(),
        }
    }

    fn signer(&self) -> (String, Setting) {
        use base64::Engine as _;
        let public = p256::PublicKey::from(self.key.verifying_key());
        let public = public.to_public_key_der().unwrap();
        let public = base64::engine::general_purpose::STANDARD.encode(public.as_bytes());
        (
            "kms".into(),
            texts(&[("arn", key_arn()), ("public", public)]),
        )
    }

    fn job(&self, on: &Builds) -> Job {
        on.job(&kind(), &runners(), CLAIM, Some("origin")).unwrap()
    }

    /// `ask` of the run, as the leading host asks for it.
    fn asked<T>(&self, ask: impl FnOnce(&Asked<'_>) -> T) -> T {
        let (kind, signer, runners) = (kind(), self.signer(), runners());
        let checks = ["cli:build".to_string(), "cli:test".to_string()];
        let bases = [self.base.clone()];
        ask(&Asked {
            kind: &kind,
            signer: &signer,
            runners: &runners,
            remote: Some("origin"),
            of: Of {
                claim: CLAIM,
                branch: "main",
                revision: &self.revision,
                system: Some("linux-x64"),
                checks: &checks,
                bases: &bases,
                sinces: &[],
            },
        })
    }

    fn sign(&self, on: &Builds) {
        self.asked(|asked| on.sign(asked)).unwrap();
    }

    /// The run's build, once it is started and ended well.
    fn ran(&self) -> Build {
        self.host().launch(&self.launch()).unwrap();
        let build = self.aws.builds_of(RUN).pop().unwrap();
        self.aws.ends(&build.arn, "SUCCEEDED");
        build
    }

    fn started(&self, machine: &str) -> usize {
        let start = format!("StartExecution arn:aws:states:{REGION}:{ACCOUNT}:stateMachine:");
        let of = format!("{start}{machine} ");
        let calls = &self.aws.state().calls;
        calls.iter().filter(|c| c.starts_with(&of)).count()
    }

    /// The bytes of a result of this run, changed by `change`, that the key
    /// signed.
    fn signed(&self, change: impl FnOnce(&mut crate::pool_hand_over::SignedRun)) -> Vec<u8> {
        let mut run = a_run();
        run.repository = Some(Address::parse("https://github.com/acme/shop").unwrap());
        run.claim = Some(CLAIM.into());
        run.combination = self.revision.clone();
        let given = RunInputs {
            branch: "main".into(),
            base: self.base.clone(),
            combination: Some("12".into()),
            revision: self.revision.clone(),
            checks: vec!["cli:build".into(), "cli:test".into()],
            since: None,
            always: Vec::new(),
            system: Some("linux-x64".into()),
            no_replay: false,
        };
        let failed = crate::pool_hand_over::FailedStart {
            step: "setup".into(),
            words: "no words".into(),
        };
        let why = crate::pool_hand_over::Unstarted::Failed(failed);
        run.results.clear();
        let mut signed = crate::pool_hand_over::SignedRun::unstarted(run, &given, why);
        change(&mut signed);
        let mut envelope = signed.statement().unwrap().envelope().unwrap();
        let arn = key_arn();
        let aws = Fake::default().with_key(&arn, self.key.clone());
        kms::sign_with(&mut envelope, "aws", &arn, |digest| aws.sign(&arn, digest)).unwrap();
        runs::stored(&runs::signed_runs(envelope).remove(0)).unwrap()
    }
}

#[test]
fn a_run_is_started_with_its_names_and_its_source() {
    crate::in_kit(|kit, _| {
        let pool = Pool::new(&kit);
        let host = pool.host();
        host.launch(&pool.launch()).unwrap();
        let build = pool.aws.builds_of(RUN).pop().expect("one build");
        let given = &build.settings.variables;
        let names: Vec<&str> = given.keys().map(String::as_str).collect();
        let mut four = start::OF_A_RUN.to_vec();
        four.sort_unstable();
        assert_eq!(names, four, "the four texts and no more");
        assert_eq!(given[start::CLAIM].value, CLAIM);
        assert_eq!(
            pool.aws.state().sessions.last().unwrap(),
            "arn:aws:iam::111122223333:role/acme-pool-starter"
        );

        // What the build reads at the two addresses.
        let dir = tempfile::tempdir().unwrap();
        let read = |name: &str| {
            let into = dir.path().join(name);
            pool.aws.read(&given[name].value, &into, 1 << 20).unwrap();
            into
        };
        let bytes = std::fs::read(read(start::RUN)).unwrap();
        let run = RunFile::read(bytes, &given[start::RUN_SHA256].value).unwrap();
        assert_eq!(run.run.revision, pool.revision);
        assert_eq!(run.run.checks, ["cli:build", "cli:test"]);
        let source = read(start::SOURCE);
        let into = dir.path().join("repository");
        source_pack::unpack(
            &pool.programs,
            &source,
            &into,
            "main",
            &pool.base,
            &pool.revision,
        )
        .unwrap();
        pool.aws.pass(Duration::from_secs(61 * 60));
        let late = pool.aws.read(
            &given[start::SOURCE].value,
            &dir.path().join("late"),
            1 << 20,
        );
        assert!(late.is_err(), "an address reads for 60 minutes");

        // The same start again is this one, from any host.
        pool.host().launch(&pool.launch()).unwrap();
        assert_eq!(pool.aws.builds_of(RUN).len(), 1);

        // Another run under this claim is refused, and starts nothing.
        let mut other = pool.launch();
        other.checks.push("cli:lint".into());
        let e = format!("{:#}", pool.host().launch(&other).unwrap_err());
        assert!(e.contains("run.json") && e.contains("another run"), "{e}");
        let taken = Fake::default()
            .with_project(RUN, &[])
            .with_project(SIGN, &[]);
        let address = Address::parse("https://github.com/acme/shop").unwrap();
        let started = Names::of(&kind()).unwrap().start(&address, CLAIM);
        let door = Names::of(&kind()).unwrap().door(RUN);
        taken.start_execution(&door, started.run(), "{}").unwrap();
        let held = Pool { aws: taken, ..pool };
        let e = format!("{:#}", held.host().launch(&held.launch()).unwrap_err());
        assert!(e.contains(RUN) && e.contains("another run"), "{e}");

        // A run of 1,000 checks asks what one of two does.
        let calls = |checks: usize| {
            let pool = Pool::new(&kit);
            let mut launch = pool.launch();
            launch.checks = (0..checks).map(|n| format!("p{n}:test")).collect();
            pool.host().launch(&launch).unwrap();
            let build = pool.aws.builds_of(RUN).pop().unwrap();
            let given = build.settings.variables.len();
            let calls = pool.aws.state().calls.len();
            (calls, given)
        };
        assert_eq!(calls(1_000), calls(2));
    })
}

#[test]
fn a_claims_build_is_found_by_the_claim_alone() {
    crate::in_kit(|kit, _| {
        let pool = Pool::new(&kit);
        // Each read is by a host that kept nothing.
        let job = || pool.job(&pool.host());
        let lost = |job: Job, says: &str| match job {
            Job::Ended {
                recorded: false,
                why: Some(why),
            } => assert!(why.contains(CLAIM) && why.contains(says), "{why}"),
            other => panic!("{other:?}"),
        };
        assert_eq!(job(), Job::None);

        // A start of the same name that was given another claim is none of it.
        let names = Names::of(&kind()).unwrap();
        let address = Address::parse("https://github.com/acme/shop").unwrap();
        let start = names.start(&address, CLAIM);
        let other = "{\"SLUICE_CLAIM\":\"pool/aws/9-4f2c9e1b7a30\"}";
        let door = names.door(RUN);
        pool.aws.start_execution(&door, start.run(), other).unwrap();
        assert_eq!(job(), Job::None);
        pool.aws.state().executions.clear();
        pool.aws.state().builds.clear();

        pool.host().launch(&pool.launch()).unwrap();
        assert_eq!(job(), Job::Queued, "it waits for a machine");
        let execution = names.execution(RUN, start.run());
        let whole = pool.aws.state().executions[&execution].clone();
        let goes = Execution {
            going: true,
            build: None,
            ..whole.clone()
        };
        pool.aws.state().executions.insert(execution.clone(), goes);
        assert_eq!(job(), Job::Queued, "its start goes");
        pool.aws.state().executions.insert(execution, whole);

        let build = pool.aws.builds_of(RUN).pop().unwrap();
        pool.aws.leaves_queue(&build.arn);
        let since = rfc3339(pool.aws.now());
        let runs = Job::Running { since };
        assert_eq!(job(), runs);
        pool.aws.pass(Duration::from_secs(60));
        for status in ["FAILED", "FAULT", "STOPPED", "TIMED_OUT"] {
            pool.aws.change(&build.arn, |b| b.status = status.into());
            lost(
                job(),
                &format!("; its log is at {}", build.log.clone().unwrap()),
            );
        }
        pool.aws
            .change(&build.arn, |b| b.status = "SUCCEEDED".into());
        assert_eq!(job(), runs, "its signature is still to come");
        assert_eq!(pool.started(SIGN), 0, "a read starts nothing");

        pool.sign(&pool.host());
        assert_eq!(job(), runs);
        let sign = pool.aws.builds_of(SIGN).pop().unwrap();
        pool.aws.ends(&sign.arn, "SUCCEEDED");
        let recorded = Job::Ended {
            recorded: true,
            why: None,
        };
        assert_eq!(job(), recorded);

        // A start that AWS made no build of says AWS's words.
        let refused = Pool::new(&kit);
        let words = "AccountLimitExceededException: no more builds";
        refused.aws.state().no_build = Some(words.into());
        refused.host().launch(&refused.launch()).unwrap();
        let why = words.into();
        assert_eq!(refused.job(&refused.host()), Job::Unstarted { why });

        // One host keeps one session, until five minutes before its end.
        let host = pool.host();
        let taken = || pool.aws.state().sessions.len();
        let before = taken();
        pool.job(&host);
        pool.aws.pass(Duration::from_secs(54 * 60));
        pool.job(&host);
        assert_eq!(taken(), before + 1);
        pool.aws.pass(Duration::from_secs(2 * 60));
        pool.job(&host);
        assert_eq!(taken(), before + 2);

        let away = Pool::on(&kit, "https://git.example.com/acme/shop");
        assert_eq!(
            away.host().cannot_ask("aws", Some("origin")).as_deref(),
            Some(
                "[pools.aws] reads repositories on github.com alone, and origin is on \
                 git.example.com"
            )
        );
        assert_eq!(pool.host().cannot_ask("aws", Some("origin")), None);
    })
}

/// A host starts nothing on the pool, neither a run nor a signature, and takes
/// no result from it, where git reaches another repository than the remote
/// names. The pool's key would sign for the name.
#[test]
fn a_host_whose_git_reaches_another_repository_asks_the_pool_nothing() {
    crate::in_kit(|kit, _| {
        let pool = Pool::new(&kit);
        pool.ran();
        let before = pool.aws.state().calls.len();
        let words = "git reaches https://github.com/acme/site";
        let host = pool.host_at(Arc::new(move |_| bail!(words)));
        assert_eq!(
            host.cannot_ask("aws", Some("origin")).as_deref(),
            Some(words)
        );
        for refused in [
            host.launch(&pool.launch()).unwrap_err(),
            pool.asked(|asked| host.sign(asked)).unwrap_err(),
            pool.asked(|asked| host.handed(asked)).unwrap_err(),
        ] {
            assert_eq!(refused.to_string(), words);
        }
        assert_eq!(pool.aws.state().calls.len(), before, "AWS is asked nothing");
        assert_eq!(pool.started(SIGN), 0);
    })
}

#[test]
fn a_signature_is_started_by_names_once_the_run_succeeded() {
    crate::in_kit(|kit, _| {
        let pool = Pool::new(&kit);
        let host = pool.host();
        pool.sign(&host);
        host.launch(&pool.launch()).unwrap();
        pool.sign(&host);
        let run = pool.aws.builds_of(RUN).pop().unwrap();
        pool.aws.leaves_queue(&run.arn);
        pool.sign(&host);
        pool.aws.ends(&run.arn, "FAILED");
        pool.sign(&host);
        assert_eq!(pool.started(SIGN), 0, "no build of the checks succeeded");

        pool.aws.ends(&run.arn, "SUCCEEDED");
        // A read of the run and of its result starts none.
        pool.job(&host);
        assert_eq!(pool.asked(|asked| host.handed(asked)).unwrap(), None);
        assert_eq!(pool.started(SIGN), 0);
        for _ in 0..3 {
            pool.sign(&host);
            pool.sign(&pool.host());
        }
        assert_eq!(pool.started(SIGN), 1, "one, whoever leads");
        let build = pool.aws.builds_of(SIGN).pop().unwrap();
        let given: BTreeMap<&str, &str> = build
            .settings
            .variables
            .iter()
            .map(|(name, v)| (name.as_str(), v.value.as_str()))
            .collect();
        let of_run = &run.settings.variables;
        let address = Address::parse("https://github.com/Acme/shop").unwrap();
        let start = Names::of(&kind()).unwrap().start(&address, CLAIM);
        assert_eq!(
            given,
            BTreeMap::from([
                (start::REPOSITORY, "https://github.com/Acme/shop"),
                (start::CLAIM, CLAIM),
                (start::RUN, start.run_file().as_str()),
                (start::RUN_SHA256, of_run[start::RUN_SHA256].value.as_str()),
                (start::RUN_BUILD, run.arn.as_str()),
            ])
        );
    })
}

#[test]
fn a_failed_signature_is_tried_again_without_its_checks() {
    crate::in_kit(|kit, _| {
        let pool = Pool::new(&kit);
        pool.ran();
        for n in 1..=3 {
            pool.sign(&pool.host());
            pool.sign(&pool.host());
            let builds = pool.aws.builds_of(SIGN);
            assert_eq!(builds.len(), n, "one at a time");
            assert!(matches!(pool.job(&pool.host()), Job::Running { .. }));
            pool.aws.ends(&builds[n - 1].arn, "FAILED");
        }
        pool.sign(&pool.host());
        let builds = pool.aws.builds_of(SIGN);
        assert_eq!((builds.len(), pool.aws.builds_of(RUN).len()), (3, 1));
        let log = builds[2].log.clone().unwrap();
        assert_eq!(
            pool.job(&pool.host()),
            Job::Ended {
                recorded: false,
                why: Some(format!(
                    "{CLAIM} was not signed after 3 tries; the last log is at {log}"
                )),
            }
        );
    })
}

#[test]
fn a_result_of_another_repository_counts_for_nothing() {
    crate::in_kit(|kit, _| {
        let pool = Pool::new(&kit);
        pool.ran();
        pool.sign(&pool.host());
        let build = pool.aws.builds_of(SIGN).pop().unwrap();
        pool.aws.ends(&build.arn, "SUCCEEDED");
        let handed = || pool.asked(|asked| pool.host().handed(asked));
        let gone = handed().unwrap_err();
        assert!(gone.is::<Gone>(), "{gone:#}");

        let left = |bytes: &[u8]| {
            let at = format!("{BUCKET}/{}", names::result(&build.arn, RESULT));
            let metadata = BTreeMap::from([(POLICY.to_string(), pool.base.to_string())]);
            let file = (bytes.to_vec(), metadata);
            pool.aws.state().files.insert(at, file);
            handed().unwrap().expect("a signed result")
        };
        let whole = pool.signed(|_| {});
        let got = left(&whole);
        assert_eq!(got.commit.as_ref(), Some(&pool.base));
        assert_eq!(got.at, build.log);
        assert_eq!(got.signed.unwrap().bundle, whole);
        assert!(runs::bundled_run("aws", &whole).is_ok());
        let e = runs::bundled_run("other", &whole).unwrap_err().to_string();
        assert!(e.contains("\"aws\"") && e.contains("\"other\""), "{e}");

        let other = Rev::new("c".repeat(40));
        let cases: [(&str, Vec<u8>); 7] = [
            (
                "https://github.com/acme/site, and not of the repository \
                 https://github.com/Acme/shop",
                pool.signed(|s| {
                    s.run.repository = Address::parse("https://github.com/acme/site");
                }),
            ),
            ("repository", pool.signed(|s| s.run.repository = None)),
            (
                "pool/aws/13-4f2c9e1b7a30",
                pool.signed(|s| s.run.claim = Some("pool/aws/13-4f2c9e1b7a30".into())),
            ),
            (
                other.as_str(),
                pool.signed(|s| s.run.combination = other.clone()),
            ),
            ("bolt/x", pool.signed(|s| s.run.branch = "bolt/x".into())),
            (other.as_str(), pool.signed(|s| s.told.base = other.clone())),
            (
                "signature",
                Pool {
                    key: SigningKey::random(&mut rand_core::OsRng),
                    ..Pool::new(&kit)
                }
                .signed(|s| {
                    s.run.combination = pool.revision.clone();
                }),
            ),
        ];
        for (says, bytes) in cases {
            let why = left(&bytes).signed.unwrap_err();
            assert!(why.contains("counts for nothing"), "{why}");
            assert!(why.contains(says), "{says}: {why}");
        }
    })
}

/// The binding names no launcher where the host's settings have no `[aws]`,
/// so the check seam says so of the pool.
#[test]
fn a_host_with_no_aws_says_so_of_each_pool() {
    crate::in_kit(|kit, programs| {
        use sluice_seams::Tests as _;
        let checks = crate::profiles::checks::Checks::new(
            kit.state(),
            "sluice".into(),
            crate::instance::Instance::from_file(None, 4).unwrap(),
            programs.clone(),
        );
        assert_eq!(
            checks
                .cannot_ask("codebuild", "aws", Some("origin"))
                .unwrap(),
            "this host names no [aws], so it starts no build on [pools.aws]"
        );
    })
}
