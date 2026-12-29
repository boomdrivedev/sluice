//! A pool's run on GitHub from its job's start to its record, over the
//! fakes: the run job, the sign job and the host that leads the branch, each
//! with only what the one before it left (`docs/pool-hand-over.md`).

use std::path::{Path, PathBuf};
use std::time::Duration;

use base64::Engine as _;
use clap::Parser;
use sluice::pool_hand_over::{
    HandOver, Of, RunEnd, RunInputs, SignedRun, Start, Unstarted, FILES, PROOF,
};
use sluice::profiles::checks::{Asked, Checks, Gone, Handed, Launcher, Signed};
use sluice::{run, Cli, Pause, FAILED, INTERNAL, STOPPED};
use sluice_core::policy::POLICY_PATH;
use sluice_core::records::{to_line, CheckOutcome, ResultLine, RunState, SystemRun};
use sluice_fakes::Fakes;
use sluice_seams::{self as seams, Checkout, Outcome, Place, Rev, Setting, Settings};

use crate::support;

const POLICY: &str = "[tests]\nrunner = \"fake\"\n\n[checkout]\n\n\
    [branches.main]\nrequire = [\"#gate\"]\nparallel = 4\ntimeout = \"20m\"\n\
    trust = [\"box\", \"forge\"]\nremote = \"origin\"\nsystems = [\"macos-arm64\"]\n\
    \n[signers.box]\nssh = \"box ssh-ed25519 AAAA\"\n\
    \n[signers.forge]\ngithub = { workflow = \".github/workflows/sluice.yml\", ref = \"refs/heads/main\" }\n\
    \n[pools.forge]\ngithub = { workflow = \".github/workflows/sluice.yml\" }\nsigner = \"forge\"\n\
    runners = { macos-arm64 = \"macos-15\" }\n\
    \n[systems]\nmacos-arm64 = { os = \"macos\", arch = \"aarch64\" }\n";

/// The log of the run, as the pool's fake names it.
const LOG: &str = "https://github.com/o/r/actions/runs/7";

/// Whether each wait goes on, or was stopped.
struct Rounds(bool);

impl Pause for Rounds {
    fn pause(&self) -> bool {
        self.0
    }
}

fn sluice_with(f: &Fakes, goes_on: bool, args: &[&str]) -> anyhow::Result<(i32, String)> {
    sluice_on(f, f.seams(), goes_on, args)
}

fn sluice_on(
    f: &Fakes,
    seams: sluice_core::Seams<'_>,
    goes_on: bool,
    args: &[&str],
) -> anyhow::Result<(i32, String)> {
    let cli = Cli::try_parse_from(std::iter::once("sluice").chain(args.iter().copied())).unwrap();
    let mut out = Vec::new();
    let code = run(
        cli,
        seams,
        &support::FakeHost::new(f.world.clone(), 0),
        &(),
        &(),
        &f.clock,
        &Rounds(goes_on),
        &mut out,
    )?;
    Ok((code, String::from_utf8(out).unwrap()))
}

/// The fake's checkouts, each a folder under `dir` that a command can run in,
/// whose file `revision` names the commit it is of.
pub(crate) struct Checkouts<'a> {
    pub(crate) of: &'a dyn Checkout,
    pub(crate) dir: PathBuf,
}

impl Checkout for Checkouts<'_> {
    fn materialize(&self, name: &str, rev: &Rev, settings: &Settings) -> anyhow::Result<Place> {
        let place = self.of.materialize(name, rev, settings)?;
        let path = self.dir.join(name);
        std::fs::create_dir_all(&path)?;
        std::fs::write(path.join("revision"), rev.as_str())?;
        Ok(Place { path, ..place })
    }

    fn release(&self, name: &str) -> anyhow::Result<()> {
        self.of.release(name)
    }

    fn gone(&self, name: &str) -> anyhow::Result<bool> {
        self.of.gone(name)
    }

    fn path(&self, name: &str) -> anyhow::Result<Option<PathBuf>> {
        self.of.path(name)
    }

    fn free(&self, name: &str) -> anyhow::Result<()> {
        self.of.free(name)
    }

    fn release_gone(&self, name: &str) -> anyhow::Result<sluice_seams::GoneRelease> {
        self.of.release_gone(name)
    }

    fn remove_unnamed_scratch(&self) -> anyhow::Result<Vec<PathBuf>> {
        self.of.remove_unnamed_scratch()
    }

    fn made(&self) -> anyhow::Result<Vec<String>> {
        self.of.made()
    }

    fn adopt(
        &self,
        worktree: &str,
        branch: &str,
        settings: &Settings,
        at: &str,
    ) -> anyhow::Result<Place> {
        self.of.adopt(worktree, branch, settings, at)
    }

    fn adopted(&self, worktree: &str) -> anyhow::Result<Option<seams::Adopted>> {
        self.of.adopted(worktree)
    }

    fn release_session(
        &self,
        name: &str,
        policy: Option<&seams::ReleasePolicy>,
    ) -> anyhow::Result<seams::Released> {
        self.of.release_session(name, policy)
    }

    fn session_places(&self) -> anyhow::Result<Vec<seams::SessionPlace>> {
        self.of.session_places()
    }

    fn ran(&self, name: &str, last: &seams::LastResult) -> anyhow::Result<()> {
        self.of.ran(name, last)
    }

    fn checked(&self, name: &str, check: Option<&seams::BaseCheck>) -> anyhow::Result<()> {
        self.of.checked(name, check)
    }

    fn checked_out(&self) -> anyhow::Result<Vec<seams::CheckedOut>> {
        self.of.checked_out()
    }

    fn preview(
        &self,
        _: &str,
        _: &Rev,
        _: &str,
        _: Option<&str>,
        _: Option<&seams::Asked>,
        _: &Settings,
        _: &std::collections::BTreeMap<String, String>,
        _: &str,
    ) -> anyhow::Result<(Place, seams::PreviewPlace)> {
        anyhow::bail!("a pool's job makes no preview")
    }

    fn preview_run(&self, name: &str, run: &seams::RunHandle) -> anyhow::Result<()> {
        self.of.preview_run(name, run)
    }

    fn preview_up(&self, name: &str, at: &str) -> anyhow::Result<bool> {
        self.of.preview_up(name, at)
    }

    fn previews(&self) -> anyhow::Result<Vec<seams::PreviewPlace>> {
        self.of.previews()
    }

    fn note_end(&self, name: &str, end: Option<seams::PreviewEnd>) -> anyhow::Result<()> {
        self.of.note_end(name, end)
    }

    fn ended_previews(&self) -> anyhow::Result<Vec<seams::PreviewPlace>> {
        self.of.ended_previews()
    }

    fn forget_ended(&self, id: &str) -> anyhow::Result<()> {
        self.of.forget_ended(id)
    }

    fn release_preview(
        &self,
        name: &str,
        end: seams::PreviewEnd,
        retries: u32,
    ) -> anyhow::Result<bool> {
        self.of.release_preview(name, end, retries)
    }
}

/// Host `a`, which leads `main` and has no room of its own.
fn lead(f: &Fakes) -> sluice_core::Sluice<'_> {
    f.world.be_host("a");
    f.sluice().as_peer(sluice_core::Peer {
        name: "a".into(),
        repository: "this-repository".into(),
        lease: Duration::from_secs(300),
        alive: Duration::from_secs(120),
        signer: Some("box".into()),
        systems: None,
        expire_after: sluice_core::EXPIRE_AFTER,
        version: None,
    })
}

/// Submits the head of the worktree `from` to `main` on the leading host.
fn submit(f: &Fakes, from: &str) -> u64 {
    let request = sluice_core::SubmitRequest {
        head: sluice_core::SubmitHead::Worktree(from.into()),
        branch: "main".into(),
        after: Vec::new(),
        priority: 0,
        subject: None,
        trace: None,
        drive: None,
    };
    let accepted = lead(f).submit(&request).unwrap().expect("accepted");
    accepted.id
}

/// What the job of `launch` is started with.
fn start_of(launch: &seams::Launch) -> Start {
    Start {
        claim: launch.claim.clone(),
        runner: launch.runner.clone(),
        run: RunInputs {
            branch: launch.branch.clone(),
            base: launch.base.clone(),
            combination: launch.candidate.clone(),
            revision: launch.combination.clone(),
            checks: launch.checks.clone(),
            since: launch.since.clone(),
            always: launch.always.clone(),
            system: launch.system.clone(),
            no_replay: launch.no_replay,
        },
    }
}

/// A pool's run: the world, the start its job is given, and the folder that
/// its jobs write in.
struct Pooled {
    f: Fakes,
    start: Start,
    dir: PathBuf,
}

impl Pooled {
    /// One submission to `main` that changes `a/lib` and `b/lib`, under
    /// `policy`, whose run the lead claimed for the pool and dispatched.
    fn under(kit: &weir_resident::kit::Kit, name: &str, policy: &str) -> Pooled {
        let f = Fakes::new();
        let files = [(POLICY_PATH, policy), ("a/lib", "a1"), ("b/lib", "b1")];
        f.world.init("main", &files);
        f.world.task("a:test", "a/");
        f.world.task("b:test", "b/");
        let changes = [("a/lib", Some("a2")), ("b/lib", Some("b2"))];
        let head = f.world.work(&f.world.tip("main"), &changes);
        f.world.session("unit/a", "agent-a", &head);
        f.world.be_host("a");
        f.world.signs_as("box");
        f.world.no_room();
        submit(&f, "unit/a");
        lead(&f).step("main").unwrap();
        let [launch] = &f.world.launches()[..] else {
            panic!("one job is dispatched");
        };
        let start = start_of(launch);
        let dir = support::folder(kit, name).as_path().to_path_buf();
        f.world.be_host("runner");
        Pooled { f, start, dir }
    }

    fn new(kit: &weir_resident::kit::Kit, name: &str) -> Pooled {
        Pooled::under(kit, name, POLICY)
    }

    fn path(&self, name: &str) -> String {
        self.dir.join(name).to_str().unwrap().to_string()
    }

    /// The event of the workflow run, as GitHub leaves it for each job.
    fn event(&self) -> String {
        let inputs = self.start.inputs().unwrap();
        let event = serde_json::json!({ "inputs": inputs });
        let path = self.path("event.json");
        std::fs::write(&path, event.to_string()).unwrap();
        path
    }

    fn job_run(&self, goes_on: bool) -> (i32, String) {
        let args = [
            "job",
            "run",
            "--event",
            &self.event(),
            "--out",
            &self.path("run"),
            "--checkout",
            &self.path("checkout"),
        ];
        sluice_with(&self.f, goes_on, &args).unwrap()
    }

    /// What the run job left.
    fn left(&self) -> RunEnd {
        HandOver::read_in(&self.dir.join("run"), &self.start.claim)
            .unwrap()
            .end
    }

    /// `sluice job sign` of the run job's folder, as GitHub zips it.
    fn job_sign(&self) -> anyhow::Result<(i32, String)> {
        let zip = self.path("run.zip");
        std::fs::write(&zip, zipped(&self.dir.join("run"))).unwrap();
        let args = [
            "job",
            "sign",
            "--event",
            &self.event(),
            "--from",
            &zip,
            "--out",
            &self.path("sign"),
        ];
        self.of_workflow(|| sluice_with(&self.f, true, &args))
    }

    /// `sluice job bundle` of the bundle that the action made of what the sign
    /// job wrote, with `files` as the folder of the run's files.
    fn job_bundle(&self, files: Option<&str>) -> anyhow::Result<(i32, String)> {
        let path = self.path("attestation.json");
        std::fs::write(&path, bundle(&self.signed())).unwrap();
        let event = self.event();
        let mut args = vec!["job", "bundle", "--event", &event, "--bundle", &path];
        args.extend(files.iter().flat_map(|files| ["--files", files]));
        let checkout = Checkouts {
            of: &self.f.checkout,
            dir: self.dir.join("places"),
        };
        let seams = sluice_core::Seams {
            checkout: &checkout,
            ..self.f.seams()
        };
        self.of_workflow(|| sluice_on(&self.f, seams, true, &args))
    }

    /// `sluice job sign`, then `sluice job bundle` with the folder that it
    /// left, as sluice's action runs them.
    fn signs_and_hands_over(&self) -> anyhow::Result<String> {
        let (code, said) = self.job_sign()?;
        assert_eq!(code, 0, "{said}");
        let (code, then) = self.job_bundle(Some(&self.path("sign/files")))?;
        assert_eq!(code, 0, "{then}");
        Ok(said + &then)
    }

    /// The files of the checks that the sign job signed, by name.
    fn named(&self) -> Vec<String> {
        let results = self.signed().run.results;
        results
            .iter()
            .flat_map(|r| r.files.keys().cloned())
            .collect()
    }

    /// `f` as a job of a workflow run that was started on `main`.
    fn of_workflow<T>(&self, f: impl FnOnce() -> T) -> T {
        let sha = self.f.world.tip("main").to_string();
        let vars = [
            ("GITHUB_SHA".to_string(), sha),
            ("GITHUB_SERVER_URL".to_string(), "https://github.com".into()),
            ("GITHUB_REPOSITORY".to_string(), "acme/shop".into()),
        ];
        sluice::caller::as_caller(vars.into(), f)
    }

    /// A file that the run job left of its first check that passed.
    fn leaves_a_file(&self) {
        let RunEnd::Reported(report) = self.left() else {
            panic!("the run reported");
        };
        let files = self.dir.join("run").join(FILES);
        std::fs::create_dir_all(&files).unwrap();
        let name = format!("{}.tar.gz", report.tasks[0].hash);
        std::fs::write(files.join(name), "made").unwrap();
    }

    /// The run of a workflow that was started on `main` for the branch `x`,
    /// which stands at a commit of its own with `policy`; its run job done.
    fn for_a_branch(kit: &weir_resident::kit::Kit, name: &str, main: &str, policy: &str) -> Pooled {
        Pooled::of_pool(kit, name, main, policy, "forge")
    }

    /// As [`Pooled::for_a_branch`], in the pool that `policy` names `pool`.
    fn of_pool(
        kit: &weir_resident::kit::Kit,
        name: &str,
        main: &str,
        policy: &str,
        pool: &str,
    ) -> Pooled {
        let mut p = Pooled::under(kit, name, main);
        p.start.claim = p
            .start
            .claim
            .replace("pool/forge/", &format!("pool/{pool}/"));
        let world = &p.f.world;
        let policy = policy.replace("[branches.main]", "[branches.x]");
        let changes = [
            (POLICY_PATH, Some(policy.as_str())),
            (".prototools", Some("proto = \"0.0.1\"\n")),
        ];
        let at = world.work(&world.tip("main"), &changes);
        world.set_branch("x", &at);
        let read = sluice_core::policy::Policy::parse(&policy).unwrap();
        p.start.runner = read.pools[0].runners["macos-arm64"].clone();
        p.start.run = RunInputs {
            branch: "x".into(),
            base: at.clone(),
            combination: None,
            revision: at,
            since: None,
            ..p.start.run.clone()
        };
        let (code, said) = p.job_run(true);
        assert_eq!(code, 0, "{said}");
        p
    }

    /// What the sign job wrote to sign.
    fn signed(&self) -> SignedRun {
        let bytes = std::fs::read(self.dir.join("sign/statement.json")).unwrap();
        SignedRun::of_statement(&bytes).unwrap()
    }

    /// The lead's round over a pool whose sign job left `signed`.
    fn lead_records(&self, signed: Result<SignedRun, String>) -> Vec<String> {
        recorded(&self.f, signed, LOG)
    }

    fn stored(&self) -> Vec<sluice_seams::SignedRun> {
        stored(&self.f)
    }

    /// `main`'s first run, as its records hold it.
    fn first_run(&self) -> SystemRun {
        let snap = self.f.sluice().seams().state.read("main").unwrap();
        let doc = sluice_core::line::Line::load("main", snap).unwrap().doc;
        doc.candidates[0].runs[0].clone()
    }
}

/// Each run's signed results that the store holds, in order.
pub(crate) fn stored(f: &Fakes) -> Vec<sluice_seams::SignedRun> {
    let signed = |event| match event {
        sluice_events::Event::RunResultSigned(e) => {
            Some(sluice_core::machine::log::results::signed_of(&e))
        }
        _ => None,
    };
    f.world.events().into_iter().filter_map(signed).collect()
}

/// What the host that leads `main` says as it records the pool's runs, whose
/// workflow run at `at` left `signed`.
pub(crate) fn recorded(f: &Fakes, signed: Result<SignedRun, String>, at: &str) -> Vec<String> {
    recorded_from(f, Box::new(LeftBy(signed, at.into())))
}

/// What the host that leads `main` says as it records the runs of `pool`.
fn recorded_from(f: &Fakes, pool: Box<dyn Launcher>) -> Vec<String> {
    let checks = Checks::new(
        Path::new("/nonexistent/repo.git"),
        "sluice".into(),
        sluice::instance::Instance::from_file(None, 4).unwrap(),
        sluice::programs::Programs::of_command().unwrap(),
    )
    .with_pool("github", pool);
    sluice::job::record_ended(&lead(f), &checks, "main").unwrap()
}

/// The files under `dir`, in one zip.
pub(crate) fn zipped(dir: &Path) -> Vec<u8> {
    use std::io::Write as _;
    fn add(zip: &mut zip::ZipWriter<std::io::Cursor<Vec<u8>>>, dir: &Path, under: &Path) {
        for entry in std::fs::read_dir(dir).unwrap() {
            let path = entry.unwrap().path();
            if path.is_dir() {
                add(zip, &path, under);
                continue;
            }
            let name = path.strip_prefix(under).unwrap().to_str().unwrap();
            let options = zip::write::SimpleFileOptions::default();
            zip.start_file(name, options).unwrap();
            zip.write_all(&std::fs::read(&path).unwrap()).unwrap();
        }
    }
    let mut zip = zip::ZipWriter::new(std::io::Cursor::new(Vec::new()));
    add(&mut zip, dir, dir);
    zip.finish().unwrap().into_inner()
}

/// The bundle of `run`, in the form that GitHub's attestation gives.
pub(crate) fn bundle(run: &SignedRun) -> Vec<u8> {
    let statement = serde_json::to_vec(&run.statement().unwrap()).unwrap();
    let payload = base64::engine::general_purpose::STANDARD.encode(statement);
    let bundle = serde_json::json!({
        "mediaType": "application/vnd.dev.sigstore.bundle.v0.3+json",
        "verificationMaterial": { "certificate": { "rawBytes": "AA==" } },
        "dsseEnvelope": {
            "payloadType": "application/vnd.in-toto+json",
            "payload": payload,
            "signatures": [{ "sig": "c2lnbmVk" }],
        }
    });
    serde_json::to_vec(&bundle).unwrap()
}

/// A pool on GitHub whose sign job ended with success and left this with
/// its workflow run, its signature checked, or why it counts for nothing; and where
/// that workflow run is. It left nothing for a run under another claim.
struct LeftBy(Result<SignedRun, String>, String);

impl Launcher for LeftBy {
    fn launch(&self, _: &sluice_seams::Launch) -> anyhow::Result<()> {
        Ok(())
    }

    fn job(
        &self,
        _: &(String, Setting),
        _: &std::collections::BTreeMap<String, String>,
        _: &str,
        _: Option<&str>,
    ) -> anyhow::Result<sluice_seams::Job> {
        Ok(sluice_seams::Job::None)
    }

    fn wake(&self, _: &(String, Setting), _: &str, _: Option<&str>) -> anyhow::Result<()> {
        Ok(())
    }

    fn handed(&self, asked: &Asked<'_>) -> anyhow::Result<Option<Handed>> {
        // Of a run under another claim it has nothing.
        let own = |run: &SignedRun| run.run.claim.as_deref() == Some(asked.of.claim);
        if self.0.as_ref().is_ok_and(|run| !own(run)) {
            return Ok(None);
        }
        let signed = self.0.clone().and_then(|run| {
            run.is_of(&asked.of).map_err(|e| format!("{e:#}"))?;
            Ok(run)
        });
        let signed = signed.map(|run| {
            Box::new(Signed {
                bundle: bundle(&run),
                run,
            })
        });
        Ok(Some(Handed {
            signed,
            at: Some(self.1.clone()),
            commit: None,
        }))
    }
}

/// The same, of a workflow run that GitHub says ran from this commit.
struct FromCommit(LeftBy, Rev);

impl Launcher for FromCommit {
    fn launch(&self, launch: &sluice_seams::Launch) -> anyhow::Result<()> {
        self.0.launch(launch)
    }

    fn job(
        &self,
        kind: &(String, Setting),
        runners: &std::collections::BTreeMap<String, String>,
        claim: &str,
        remote: Option<&str>,
    ) -> anyhow::Result<sluice_seams::Job> {
        self.0.job(kind, runners, claim, remote)
    }

    fn wake(&self, k: &(String, Setting), b: &str, r: Option<&str>) -> anyhow::Result<()> {
        self.0.wake(k, b, r)
    }

    fn handed(&self, asked: &Asked<'_>) -> anyhow::Result<Option<Handed>> {
        let commit = Some(self.1.clone());
        let handed = self.0.handed(asked)?;
        Ok(handed.map(|handed| Handed { commit, ..handed }))
    }
}

/// `a-run-ends-with-the-push-of-its-cache-entries@f90f88c1f612`: whether a
/// pool's run pushed its files is what the policy says at the commit that
/// GitHub names with the workflow run, one that names the pool and a push. The
/// job's own signed result is the same each time. A run that names no file
/// says nothing of a push.
#[test]
fn a_pools_push_is_read_from_the_workflow_runs_commit() {
    support::in_kit(|kit| {
        let pushing = format!("{POLICY}\n[cache]\npush = \"touch {{folder}}/pushed\"\n");
        let of_no_pool = pushing.replace("[pools.forge]", "[pools.other]");
        for (name, at, makes, says) in [
            ("commit-pushes", pushing.as_str(), true, Some(true)),
            ("commit-pushes-nothing", POLICY, true, Some(false)),
            ("commit-of-no-pool", of_no_pool.as_str(), true, Some(false)),
            ("commit-and-no-file", pushing.as_str(), false, None),
        ] {
            let p = Pooled::under(&kit, name, &pushing);
            let (code, said) = p.job_run(true);
            assert_eq!(code, 0, "{said}");
            if makes {
                p.leaves_a_file();
            }
            p.signs_and_hands_over().unwrap();
            assert_eq!(p.named().is_empty(), !makes, "{name}");
            let world = &p.f.world;
            let commit = world.work(&world.tip("main"), &[(POLICY_PATH, Some(at))]);
            let left = LeftBy(Ok(p.signed()), LOG.into());
            recorded_from(&p.f, Box::new(FromCommit(left, commit)));
            let ends: Vec<Option<bool>> = world
                .events()
                .into_iter()
                .filter_map(|e| match e {
                    sluice_events::Event::RunFinished(e) => Some(e.files_pushed),
                    _ => None,
                })
                .collect();
            assert_eq!(ends, [says], "{name}");
        }
    });
}

/// satisfies: `a-launched-run-runs-in-one-job-and-is-signed-in-another@89dc85db267d`:
/// the run job runs from its inputs alone. With every read of the branch's
/// records refused it runs the checks it was given, and writes none.
#[test]
fn a_run_job_reads_and_writes_no_record() {
    support::in_kit(|kit| {
        let p = Pooled::new(&kit, "run-no-record");
        let world = &p.f.world;
        let (version, results) = (world.version("main"), world.results_log());
        world.refuse_state_reads("main", Some("no record is a run job's to read"));
        let (code, said) = p.job_run(true);
        assert_eq!(code, 0, "{said}");
        let requests = world.requests();
        let request = requests.last().expect("the run");
        assert_eq!(request.required, p.start.run.checks);
        assert_eq!(request.revision, p.start.run.revision);
        assert_eq!(request.since, p.start.run.since);
        assert_eq!(request.system, p.start.run.system);
        world.refuse_state_reads("main", None);
        assert_eq!(world.version("main"), version, "no state written");
        assert_eq!(world.results_log(), results, "nothing recorded");
    });
}

/// `a-landing-commit-names-the-signed-result-of-each-check-that-makes-files@1ba0b71e8f78`:
/// a pool's run of work on a revision that names no signed result of a check
/// that makes files is given that check as one that always runs, and its job
/// runs it though the work does not change it, and no other. The inputs of a
/// run with no such check do not have the key.
#[test]
fn a_run_job_runs_the_checks_that_no_trailer_names() {
    support::in_kit(|kit| {
        let p = Pooled::new(&kit, "no-check-always-runs");
        let inputs = p.start.inputs().unwrap();
        assert!(!inputs["run"].contains("always"), "{inputs:?}");

        // `main` lands the push, judged by the gate before it, on a host.
        let f = Fakes::new();
        let files = [(POLICY_PATH, POLICY), ("a/lib", "a1"), ("b/lib", "b1")];
        f.world.init("main", &files);
        f.world.task("a:test", "a/");
        f.world.task("b:test", "b/");
        f.world.makes_files("b:test");
        f.world.platform("macos", "aarch64");
        f.world.be_host("a");
        f.world.signs_as("box");
        let policy = format!("{POLICY}\n[cache]\npush = \"push {{folder}}\"\n");
        let work = |name: &str, path: &str, content: &str| {
            let head = f.world.work(&f.world.tip("main"), &[(path, Some(content))]);
            f.world.session(name, "agent", &head);
            submit(&f, name)
        };
        let named = work("unit/push", POLICY_PATH, &policy);
        let landed = |id: u64| lead(&f).state(id).unwrap().unwrap().landed_as;
        for _ in 0..16 {
            lead(&f).step("main").unwrap();
        }
        assert!(landed(named).is_some(), "{:?}", lead(&f).state(named));

        f.world.no_room();
        work("unit/page", "docs/page", "1");
        lead(&f).step("main").unwrap();
        let launches = f.world.launches();
        let launch = launches.last().expect("a job is started");
        assert_eq!(launch.since, Some(f.world.tip("main")));
        assert_eq!(launch.always, ["b:test"]);
        let start = start_of(launch);
        assert!(start.inputs().unwrap()["run"].contains(r#""always":["b:test"]"#));
        f.world.be_host("runner");
        let dir = support::folder(&kit, "always-runs").as_path().to_path_buf();
        let p = Pooled { f, start, dir };
        let (code, out) = p.job_run(true);
        assert_eq!(code, 0, "{out}");
        let RunEnd::Reported(report) = p.left() else {
            panic!("the run ended with no report");
        };
        let ran: Vec<&str> = report.tasks.iter().map(|t| t.task.as_str()).collect();
        assert_eq!(ran, ["b:test"]);
    });
}

/// The run job leaves one folder, which holds its report and what proves
/// its keys and nothing that a sign job would refuse, and names the checkout
/// it keeps for the job's own steps. Its job ends with success.
#[test]
fn a_run_job_leaves_its_report_and_files_as_one_artifact() {
    support::in_kit(|kit| {
        let p = Pooled::new(&kit, "run-artifact");
        let (code, said) = p.job_run(true);
        assert_eq!(code, 0, "{said}");
        let RunEnd::Reported(report) = p.left() else {
            panic!("the run reported");
        };
        let mut tasks: Vec<_> = report.tasks.iter().map(|t| t.task.as_str()).collect();
        tasks.sort();
        assert_eq!(tasks, ["a:test", "b:test"]);
        let mut held: Vec<_> = std::fs::read_dir(p.dir.join("run"))
            .unwrap()
            .map(|e| e.unwrap().file_name().into_string().unwrap())
            .collect();
        held.sort();
        assert_eq!(
            held,
            ["hand-over.json", PROOF],
            "no {FILES}: none is pushed"
        );
        let place = p.f.world.made_places().last().cloned().unwrap();
        let kept = std::fs::read_to_string(p.dir.join("checkout")).unwrap();
        assert!(kept.ends_with(&format!("\n{place}\n")), "{kept}");
        assert!(p.f.world.live_places().contains(&place));
    });
}

/// satisfies: `a-run-whose-gate-never-started-blames-no-one`: a run job
/// whose runner has no room leaves why, and ends with success, so its sign
/// job signs why and the lead records the pool's fault with no outcome of a
/// check. One that is stopped leaves nothing and releases its checkout.
#[test]
fn a_run_that_did_not_start_is_signed_and_recorded_as_that() {
    support::in_kit(|kit| {
        let p = Pooled::new(&kit, "run-no-room");
        p.f.world.no_room();
        let (code, said) = p.job_run(true);
        assert_eq!(code, 0, "{said}");
        let RunEnd::Unstarted(Unstarted::Failed(failed)) = p.left() else {
            panic!("the run did not start");
        };
        assert_eq!(failed.step, sluice_seams::StartFailed::ROOM);
        assert!(!p.dir.join("checkout").exists(), "no checkout made");
        let (code, said) = p.job_sign().unwrap();
        assert_eq!(code, 0, "{said}");
        let signed = p.signed();
        assert!(signed.run.results.is_empty());
        let said = p.lead_records(Ok(signed));
        assert!(said[0].starts_with("ended pool/forge/"), "{said:?}");
        let run = p.first_run();
        assert_eq!(run.state, RunState::Closed);
        let ended = run.ended.expect("ended");
        assert!(
            matches!(&ended.outcomes["#gate"], CheckOutcome::None { why } if why.contains("no room")),
            "{ended:?}"
        );
        assert!(p.stored().is_empty(), "no result to keep");

        let p = Pooled::new(&kit, "run-stopped");
        p.f.world.hold_runs(true);
        let (code, said) = p.job_run(false);
        assert_eq!(code, STOPPED, "{said}");
        assert!(!p.dir.join("run/hand-over.json").exists());
        assert!(!p.dir.join("checkout").exists());
        assert!(p.f.world.live_places().is_empty(), "its checkout released");
    });
}

/// Two tags in one run of the pool, `a:test` the one task of `#gate` and
/// `a:slow` of `#slow`; and what the run's jobs left, `a:test` signed alone
/// and `cut` saying what became of the rest.
fn cut_off(
    kit: &weir_resident::kit::Kit,
    name: &str,
    cut: impl FnOnce(&mut SignedRun),
) -> (Pooled, sluice_seams::Rev, SignedRun) {
    let policy = POLICY.replace("[\"#gate\"]", "[\"#gate\", \"#slow\"]");
    let p = Pooled::under(kit, name, &policy);
    let tip = p.f.world.tip("main");
    p.f.world.tagged_task("a:slow", "a/", "slow");
    let mut given = p.start.run.checks.clone();
    given.sort();
    assert_eq!(given, ["#gate", "#slow"]);
    assert_eq!(p.job_run(true).0, 0);
    let (code, said) = p.job_sign().unwrap();
    assert_eq!(code, 0, "{said}");
    let mut signed = p.signed();
    signed.run.results.retain(|r| r.check == "a:test");
    assert_eq!(signed.run.results.len(), 1);
    cut(&mut signed);
    (p, tip, signed)
}

/// satisfies: `the-leading-host-records-a-pools-signed-result@493f8781b50e`: a
/// signed result counts only where its run was given each check that the lead
/// gives the run, taken against the revision that the lead takes them against.
/// Of a run that was started again with fewer checks, or with another since,
/// nothing passes.
#[test]
fn a_result_of_a_run_given_less_counts_for_nothing() {
    support::in_kit(|kit| {
        let fewer = |s: &mut RunInputs| s.checks.retain(|c| c != "#slow");
        let since = |s: &mut RunInputs| s.since = Some(s.revision.clone());
        let cases: [(&str, &dyn Fn(&mut RunInputs)); 2] =
            [("given-fewer", &fewer), ("given-another-since", &since)];
        for (name, other) in cases {
            let policy = POLICY.replace("[\"#gate\"]", "[\"#gate\", \"#slow\"]");
            let mut p = Pooled::under(&kit, name, &policy);
            let tip = p.f.world.tip("main");
            p.f.world.tagged_task("a:slow", "a/", "slow");
            other(&mut p.start.run);
            assert_eq!(p.job_run(true).0, 0, "{name}");
            assert_eq!(p.job_sign().unwrap().0, 0, "{name}");
            let signed = p.signed();
            let checks = p.f.world.launches()[0].checks.clone();
            let given = p.f.world.launches()[0].clone();
            let of = Of {
                claim: &p.start.claim,
                branch: "main",
                revision: &p.start.run.revision,
                system: p.start.run.system.as_deref(),
                checks: &checks,
                bases: std::slice::from_ref(&given.base),
                sinces: given.since.as_slice(),
            };
            let why = format!("{:#}", signed.is_of(&of).unwrap_err());
            let said = p.lead_records(Ok(signed));
            assert!(said[0].contains(&why), "{said:?}");
            for _ in 0..2 {
                lead(&p.f).step("main").unwrap();
            }
            assert!(p.stored().is_empty(), "{name}: nothing is recorded");
            let ended = p.first_run().ended.expect("ended");
            let none = |o: &CheckOutcome| matches!(o, CheckOutcome::None { .. });
            assert!(ended.outcomes.values().all(none), "{name}: {ended:?}");
            assert_eq!(p.f.world.tip("main"), tip, "{name}: nothing lands");
        }
    });
}

/// satisfies: `the-leading-host-records-a-pools-signed-result@493f8781b50e`: a
/// pool's result counts where work landed, beside the queue and ahead in it,
/// while its job ran: it ran by the policy at a revision that its combination
/// stood on, and took its affected checks against that. An older revision of
/// the branch, which the combination never stood on, is none of its own.
#[test]
fn a_pools_result_counts_after_work_landed_while_its_job_ran() {
    support::in_kit(|kit| {
        let mut p = Pooled::new(&kit, "landed-meanwhile");
        let root = p.f.world.tip("main");
        // The job of the launch `n`, whose sign job left its result.
        let runs = |p: &mut Pooled, n: usize| {
            p.start = start_of(&p.f.world.launches()[n]);
            // Each job's machine is new, and holds no result of another.
            p.start.run.no_replay = true;
            p.f.world.be_host("runner");
            assert_eq!(p.job_run(true).0, 0);
            assert_eq!(p.job_sign().unwrap().0, 0);
            // The fakes read no forge's signature, so its results are signed
            // as the leading host's.
            let RunEnd::Reported(report) = p.left() else {
                panic!("the run reported");
            };
            let run = &p.start.run;
            let line = |t| {
                let system = run.system.as_deref();
                ResultLine::of(
                    "2026-11-16T03:00:00Z",
                    t,
                    &report.executor,
                    &run.branch,
                    &run.revision,
                    None,
                    system,
                )
            };
            let lines: Vec<u8> = report
                .tasks
                .iter()
                .flat_map(|t| to_line(&line(t)))
                .collect();
            p.f.world.record_results(&lines);
            p.signed()
        };
        #[track_caller]
        fn lands(p: &Pooled) {
            let before = p.f.world.tip("main");
            let step = || lead(&p.f).step("main").unwrap();
            let landed = (0..4).any(|_| {
                step();
                p.f.world.tip("main") != before
            });
            assert!(landed, "work lands");
        }
        let first = runs(&mut p, 0);
        p.lead_records(Ok(first));
        lands(&p);

        let works = [("unit/b", "a/lib"), ("unit/c", "b/lib")];
        for (from, file) in works {
            let head =
                p.f.world
                    .work(&p.f.world.tip("main"), &[(file, Some(from))]);
            p.f.world.session(from, from, &head);
            submit(&p.f, from);
        }
        lead(&p.f).step("main").unwrap();
        assert_eq!(p.f.world.launches().len(), 3, "each combination has a job");
        let on = p.f.world.tip("main");
        let (ahead, behind) = (runs(&mut p, 1), runs(&mut p, 2));
        assert_eq!(behind.told.since.as_ref(), Some(&on));

        let docs = [("docs/guide.md", Some("guide"))];
        let head = p.f.world.work(&on, &docs);
        p.f.world.session("unit/d", "agent-d", &head);
        submit(&p.f, "unit/d");
        lands(&p);
        p.lead_records(Ok(ahead));
        lands(&p);

        let snap = p.f.sluice().seams().state.read("main").unwrap();
        let line = sluice_core::line::Line::load("main", snap).unwrap();
        let (c, _, run) = line.runs().next().expect("the last run");
        let c = line.owner(c).expect("its combination");
        let gives = lead(&p.f).gives(&line, &c, run).unwrap();
        let of = Of {
            claim: &p.start.claim,
            branch: "main",
            revision: &p.start.run.revision,
            system: p.start.run.system.as_deref(),
            checks: &gives.checks,
            bases: &gives.bases,
            sinces: &gives.sinces,
        };
        behind.is_of(&of).unwrap();
        let (mut by, mut against) = (behind.clone(), behind.clone());
        by.told.base = root.clone();
        against.told.since = Some(root);
        assert!(by.is_of(&of).is_err() && against.is_of(&of).is_err());

        let said = p.lead_records(Ok(behind));
        assert!(said[0].starts_with("ended pool/forge/"), "{said:?}");
        lands(&p);
        assert_eq!(p.f.world.launches().len(), 3, "no check runs again");
    });
}

/// Records `signed` as the lead does, and goes on some rounds; the pool's
/// runs of `main` that wait then or are claimed, with their checks.
fn after(p: &Pooled, signed: SignedRun) -> Vec<Vec<String>> {
    let said = p.lead_records(Ok(signed));
    assert!(said[0].starts_with("ended pool/forge/"), "{said:?}");
    for _ in 0..4 {
        lead(&p.f).step("main").unwrap();
    }
    let snap = p.f.sluice().seams().state.read("main").unwrap();
    let doc = sluice_core::line::Line::load("main", snap).unwrap().doc;
    let open = doc.candidates.iter().flat_map(|c| &c.runs);
    let open = open.filter(|r| r.ended.is_none());
    open.map(|r| r.checks.clone()).collect()
}

/// satisfies: `a-check-the-run-did-not-judge-has-no-outcome`,
/// `the-leading-host-records-a-pools-signed-result@493f8781b50e`: a pool's
/// job that was cut off passes no tag by the signed pass of another. Where
/// its end names the task that is missing, the next run holds that task; a
/// run that its time limit ended names nothing that it never reached, and the
/// next run holds each tag that was given.
#[test]
fn a_tag_that_a_pools_job_was_cut_off_before_lands_nothing() {
    support::in_kit(|kit| {
        let missing = |s: &mut SignedRun| s.told.missing = vec!["a:slow".into()];
        let (p, tip, signed) = cut_off(&kit, "cut-missing", missing);
        assert_eq!(after(&p, signed), [["a:slow"]]);
        assert_eq!(p.f.world.tip("main"), tip, "nothing lands");

        let late = |s: &mut SignedRun| s.told.timed_out = true;
        let (p, tip, signed) = cut_off(&kit, "cut-late", late);
        assert_eq!(after(&p, signed), [["#gate", "#slow"]]);
        assert_eq!(p.f.world.tip("main"), tip, "nothing lands");
    });
}

/// satisfies:
/// `a-candidate-with-no-outcome-in-runs-in-a-row-reads-not-passed`: a pool's
/// job that signs nothing, since it is cut off each time before its one task
/// ends, is tried three times in a row; the submitter is then told why.
#[test]
fn a_pools_job_that_signs_nothing_each_time_ends_after_three() {
    support::in_kit(|kit| {
        let missing = |s: &mut SignedRun| s.told.missing = vec!["a:slow".into()];
        let (p, tip, first) = cut_off(&kit, "cut-each-time", missing);
        let mut held = after(&p, first.clone());
        for n in 2..=3 {
            assert_eq!(held, [["a:slow"]], "run {n}");
            let launches = p.f.world.launches();
            assert_eq!(launches.len(), n, "{launches:?}");
            let mut again = first.clone();
            again.run.results.clear();
            again.run.claim = Some(launches[n - 1].claim.clone());
            again.told.checks = launches[n - 1].checks.clone();
            held = after(&p, again);
        }
        assert_eq!(held, Vec::<Vec<String>>::new());
        assert_eq!(p.f.world.launches().len(), 3, "no job past the bound");
        assert_eq!(p.f.world.tip("main"), tip, "nothing lands");
        let sub = p.f.sluice().state(1).unwrap().expect("the submission");
        assert_eq!(sub.state, sluice_core::records::State::Failed, "{sub:?}");
        let why = |f: &sluice_core::records::FailedTask| f.task == "a:slow" && f.not_run.is_some();
        assert!(sub.failed.iter().any(why), "{:?}", sub.failed);
    });
}

/// satisfies: `a-launched-run-runs-in-one-job-and-is-signed-in-another@021fb0b865e3`:
/// the sign job starts no run, makes no checkout of the combination, and
/// reads no record.
#[test]
fn a_sign_job_runs_no_file_of_the_tree() {
    support::in_kit(|kit| {
        let p = Pooled::new(&kit, "sign-runs-nothing");
        assert_eq!(p.job_run(true).0, 0);
        let world = &p.f.world;
        let (starts, places) = (world.run_starts().len(), world.made_places());
        let (version, results) = (world.version("main"), world.results_log());
        world.refuse_state_reads("main", Some("no record is a sign job's to read"));
        let (code, said) = p.job_sign().unwrap();
        assert_eq!(code, 0, "{said}");
        assert_eq!(world.run_starts().len(), starts, "nothing of it ran");
        assert_eq!(world.made_places(), places, "no checkout made");
        world.refuse_state_reads("main", None);
        assert_eq!(world.version("main"), version, "no state written");
        assert_eq!(world.results_log(), results, "nothing recorded");
        let signed = p.signed();
        assert_eq!(signed.run.results.len(), 2);
        assert_eq!(signed.run.claim.as_deref(), Some(p.start.claim.as_str()));
        assert_eq!(signed.run.combination, p.start.run.revision);
        assert_eq!(signed.run.claims.system, "macos-arm64");
    });
}

/// The sign job signs no result whose key the tree does not bear out, and
/// says which it left out and why; and it signs nothing at all for a base
/// that the branch does not hold, so no policy decides a run but one that
/// landed.
#[test]
fn a_sign_job_drops_what_the_run_cannot_bear() {
    support::in_kit(|kit| {
        let mut p = Pooled::new(&kit, "sign-drops");
        assert_eq!(p.job_run(true).0, 0);
        p.f.world.forges("b:test");
        let (code, said) = p.job_sign().unwrap();
        assert_eq!(code, 0, "{said}");
        assert!(said.contains("not signed: b:test"), "{said}");
        let signed = p.signed();
        let results: Vec<_> = signed.run.results.iter().map(|r| &r.check).collect();
        assert_eq!(results, ["a:test"]);
        let left: Vec<_> = signed.told.left.iter().map(|n| &n.task).collect();
        assert_eq!(left, ["b:test"]);
        let key = &signed.run.results[0].key;
        let statement = std::fs::read(p.dir.join("sign/statement.json")).unwrap();
        let statement: serde_json::Value = serde_json::from_slice(&statement).unwrap();
        let subject = &statement["subject"];
        assert_eq!(subject.as_array().unwrap().len(), 1);
        assert_eq!(subject[0]["name"], "a:test@macos-arm64");
        assert_eq!(subject[0]["digest"]["sha256"], **key);
        assert_eq!(signed.run.platform, sluice::instance::this_platform());

        std::fs::remove_dir_all(p.dir.join("sign")).unwrap();
        p.start.run.base = p.start.run.revision.clone();
        let why = p.job_sign().expect_err("a base that did not land");
        assert!(
            format!("{why:#}").contains("no revision of main"),
            "{why:#}"
        );
        assert!(!p.dir.join("sign/statement.json").exists());
    });
}

/// A check that failed is signed as a fail, its job having ended with
/// success, and the lead records it as one.
#[test]
fn a_failed_check_is_signed_as_a_fail() {
    support::in_kit(|kit| {
        let p = Pooled::new(&kit, "sign-fail");
        p.f.world.fails_with("b:test", "b/lib", "b2");
        let (code, said) = p.job_run(true);
        assert_eq!(code, 0, "{said}");
        assert!(said.contains("failed: b:test"), "{said}");
        let (code, said) = p.job_sign().unwrap();
        assert_eq!(code, 0, "{said}");
        let signed = p.signed();
        // The repository that GitHub names to the job.
        let repository = signed.run.repository.as_ref().map(|at| at.as_str());
        assert_eq!(repository, Some("https://github.com/acme/shop"));
        let of = |check: &str| {
            let mut results = signed.run.results.iter();
            results.find(|r| r.check == check).map(|r| r.outcome)
        };
        assert_eq!(of("a:test"), Some(Outcome::Pass));
        assert_eq!(of("b:test"), Some(Outcome::Fail));
        p.lead_records(Ok(signed.clone()));
        let ended = p.first_run().ended.expect("ended");
        assert_eq!(ended.outcomes["b:test"], CheckOutcome::Failed);
    });
}

/// satisfies: `a-run-takes-the-same-steps-on-every-machine@3b672e481dce`: the
/// sign job signs and leaves the run's files, and the push comes after. One
/// that fails fails the job, so nothing is handed over, in the command's
/// words; the checkout that it ran in is released.
#[test]
fn a_failed_step_voids_the_run() {
    support::in_kit(|kit| {
        let push = "echo 'quota exceeded' >&2; false {folder}";
        let policy = format!("{POLICY}\n[cache]\npush = \"{push}\"\n");
        let p = Pooled::under(&kit, "sign-push-fails", &policy);
        assert_eq!(p.job_run(true).0, 0);
        p.leaves_a_file();
        assert_eq!(p.job_sign().unwrap().0, 0);
        let files = p.path("sign/files");
        let why = p.job_bundle(Some(&files)).expect_err("the push fails");
        let why = format!("{why:#}");
        assert!(why.contains("pushing the run's files: "), "{why}");
        assert!(why.contains("quota exceeded"), "{why}");
        let pushed = p.f.world.made_places().last().cloned().unwrap();
        assert!(pushed.ends_with("/push"), "{pushed}");
        assert!(p.f.world.released_places().contains(&pushed));
    });
}

/// satisfies: `a-run-takes-the-same-steps-on-every-machine@3b672e481dce`:
/// the job that signs pushes the files by the command that the policy names
/// at the commit its workflow runs from, in a checkout of that commit, for a
/// run of any branch, once the result is signed. It pushes them with that
/// signed result. A push that the branch of the run names is not run. A file
/// is named in the signed result whether or not a push is named.
#[test]
fn a_sign_job_pushes_by_the_commit_its_workflow_runs_from() {
    support::in_kit(|kit| {
        let push = |by: &str| {
            // The folder that `sluice job sign` left, which the push is made in.
            let to = "{folder}/../..";
            format!(
                "{POLICY}\n[cache]\npush = \"cp revision {to}/{by}; ls {{folder}} > {to}/{by}.held\"\n"
            )
            .replace("{to}", to)
        };
        for (name, main, pushes) in [
            ("push-of-main", push("of-main"), true),
            ("push-of-none", POLICY.to_string(), false),
        ] {
            let p = Pooled::for_a_branch(&kit, name, &main, &push("of-x"));
            p.leaves_a_file();
            let left = |by: &str| std::fs::read_to_string(p.dir.join("sign").join(by)).ok();
            assert_eq!(p.job_sign().unwrap().0, 0);
            assert_eq!(left("of-main"), None, "the signing pushes nothing");
            let named = p.named();
            let [file] = &named[..] else {
                panic!("one file is named: {named:?}");
            };
            assert!(p.dir.join("sign/files").join(file).is_file());
            let (code, said) = p.job_bundle(Some(&p.path("sign/files"))).unwrap();
            assert_eq!(code, 0, "{said}");
            let tip = p.f.world.tip("main").to_string();
            assert_eq!(left("of-main"), pushes.then_some(tip));
            let held = format!("{file}\nsigned-result.json\n");
            assert_eq!(left("of-main.held"), pushes.then_some(held));
            assert_eq!(left("of-x"), None, "{said}");
        }
    });
}

/// A run that made files is not handed over where the policy names a push and
/// the job gives no folder, or one whose file is not the one that was signed.
/// The words say which.
#[test]
fn a_sign_job_pushes_only_the_files_it_signed() {
    support::in_kit(|kit| {
        let push = format!("{POLICY}\n[cache]\npush = \"touch {{folder}}/../../ran\"\n");
        let p = Pooled::under(&kit, "push-of-another-file", &push);
        assert_eq!(p.job_run(true).0, 0);
        p.leaves_a_file();
        assert_eq!(p.job_sign().unwrap().0, 0);
        let why = format!("{:#}", p.job_bundle(None).expect_err("no folder"));
        assert!(why.contains("--files"), "{why}");
        let file = p.named().remove(0);
        std::fs::write(p.dir.join("sign/files").join(&file), "another").unwrap();
        let files = p.path("sign/files");
        let why = format!(
            "{:#}",
            p.job_bundle(Some(&files)).expect_err("another file")
        );
        assert!(why.contains(&format!("{file} has the digest")), "{why}");
        assert!(!p.dir.join("sign/ran").exists(), "nothing is pushed");
    });
}

/// satisfies: `a-run-takes-the-same-steps-on-every-machine@3b672e481dce`: the
/// key of a file holds under the policy of the workflow's own commit too,
/// whatever runner the branch of the run names. A result whose key that
/// refuses is left out with its file, and the log says why; one that names no
/// file is signed by the policy at the run's base.
#[test]
fn a_sign_job_holds_a_files_key_by_its_own_commits_policy() {
    support::in_kit(|kit| {
        let of_main = POLICY.replace("runner = \"fake\"", "runner = \"moon\"");
        let p = Pooled::for_a_branch(&kit, "key-by-own-policy", &of_main, POLICY);
        p.leaves_a_file();
        let RunEnd::Reported(report) = p.left() else {
            panic!("the run reported");
        };
        let making = report.tasks[0].task.clone();
        p.f.world.refuses_under("moon", &making);
        let (code, said) = p.job_sign().unwrap();
        assert_eq!(code, 0, "{said}");
        let why = format!("not signed: {making}: moon does not bear out the key");
        assert!(said.contains(&why), "{said}");
        let signed = p.signed();
        let checks: Vec<_> = signed.run.results.iter().map(|r| &r.check).collect();
        assert_eq!(checks, [&report.tasks[1].task]);
        assert!(p.named().is_empty());
        assert!(!p.dir.join("sign/files").exists());
        assert_eq!(signed.told.left[0].task, making);
    });
}

/// Where the commit that the workflow runs from names no pool of the run's
/// name, or has no policy, the sign job answers no setup, pushes nothing and
/// signs the run.
#[test]
fn a_sign_job_of_a_pool_that_its_own_commit_does_not_name_signs() {
    support::in_kit(|kit| {
        let push = format!("{POLICY}\n[cache]\npush = \"cp revision {{folder}}/pushed\"\n");
        let renamed = push.replace("[pools.forge]", "[pools.other]");
        for (name, main) in [("pool-of-x", Some(&*renamed)), ("no-policy", None)] {
            let p = Pooled::for_a_branch(&kit, name, POLICY, POLICY);
            p.leaves_a_file();
            let world = &p.f.world;
            let at = world.work(&world.tip("main"), &[(POLICY_PATH, main)]);
            world.set_branch("main", &at);
            let setup = ["job", "setup", "--event", &p.event(), "--sign", "--json"];
            let (code, said) = p.of_workflow(|| sluice_with(&p.f, true, &setup)).unwrap();
            assert_eq!((code, said.trim()), (0, r#"{"pool":"forge","setup":[]}"#));
            let said = p.signs_and_hands_over().unwrap();
            assert!(!said.contains("pushed"), "{name}: {said}");
            let signed = p.signed();
            assert_eq!(signed.run.results.len(), 2, "{name}");
        }
    });
}

/// A sign job signs a run of any pool's name where a pool on GitHub names the
/// run's runner for its system at the commit that the workflow runs from, and
/// where the policy at the run's base names it too. It signs nothing for any
/// other runner.
#[test]
fn a_sign_job_signs_no_run_of_another_runner() {
    support::in_kit(|kit| {
        let on = |runner: &str| POLICY.replace("macos-15", runner);
        for (name, of_x, started) in [
            ("runner-of-x", on("macos-26"), "macos-26"),
            ("runner-of-none", POLICY.to_string(), "macos-26"),
        ] {
            let mut p = Pooled::for_a_branch(&kit, name, POLICY, &of_x);
            p.start.runner = started.into();
            let why = format!("{:#}", p.job_sign().unwrap_err());
            assert!(why.contains("macos-26"), "{name}: {why}");
            assert!(!p.dir.join("sign/statement.json").exists(), "{name}");
        }
        // A pool that the workflow's own commit does not name.
        for (name, runner, signs) in [
            ("other-pool-other-runner", "ubuntu-24.04", false),
            ("other-pool-same-runner", "macos-15", true),
        ] {
            let of_x = on(runner).replace("[pools.forge]", "[pools.other]");
            let p = Pooled::of_pool(&kit, name, POLICY, &of_x, "other");
            let signed = p.job_sign();
            let statement = p.dir.join("sign/statement.json").exists();
            assert_eq!((signed.is_ok(), statement), (signs, signs), "{name}");
            let why = signed.map_or_else(|e| format!("{e:#}"), |_| String::new());
            assert_eq!(
                why.contains("names the runner ubuntu-24.04"),
                !signs,
                "{why}"
            );
        }
    });
}

/// satisfies: `a-pool-names-the-setup-of-its-machines@6ba3a963658c`: a sign job
/// installs the setup, at the version, that the commit its workflow runs from
/// names, for a run of any branch; the run job installs that of the tree under
/// test.
#[test]
fn a_sign_job_installs_the_setup_of_the_commit_its_workflow_runs_from() {
    support::in_kit(|kit| {
        let of = |setup: &str| {
            let named = format!("signer = \"forge\"\nsetup = \"{setup}\"\nrunners");
            POLICY.replace("signer = \"forge\"\nrunners", &named)
        };
        let p = Pooled::for_a_branch(&kit, "setup-of-main", &of("proto"), &of("nix"));
        let setup = |sign: bool| {
            let event = p.event();
            let mut args = vec!["job", "setup", "--event", &event];
            args.extend(sign.then_some("--sign"));
            let (code, said) = p.of_workflow(|| sluice_with(&p.f, true, &args)).unwrap();
            assert_eq!(code, 0, "{said}");
            said
        };
        assert_eq!(setup(false), "nix 2.36.0\n");
        assert_eq!(setup(true), "proto 0.64.2\n");

        // Both name proto, and the branch pins a version of its own.
        let p = Pooled::for_a_branch(&kit, "pins-of-main", &of("proto"), &of("proto"));
        let event = p.event();
        let setup = |args: &[&str]| {
            let args = [&["job", "setup", "--event", &event], args].concat();
            p.of_workflow(|| sluice_with(&p.f, true, &args)).unwrap()
        };
        assert_eq!(setup(&["--sign"]), (0, "proto 0.64.2\n".to_string()));
        assert_eq!(setup(&[]).0, FAILED, "the tree pins one that sluice lacks");
    });
}

/// satisfies: `the-leading-host-records-a-pools-signed-result@493f8781b50e`:
/// the lead ends the run from the signed result alone, and keeps in the
/// store the signed result whole, so that its envelope is there again from
/// the record alone. A sign job that ended with success and left none
/// that counts ends the run with no outcome, saying why.
#[test]
fn the_lead_records_a_signed_result_whole() {
    support::in_kit(|kit| {
        let p = Pooled::new(&kit, "lead-records");
        assert_eq!(p.job_run(true).0, 0);
        assert_eq!(p.job_sign().unwrap().0, 0);
        let signed = p.signed();
        let said = p.lead_records(Ok(signed.clone()));
        let ended = format!(
            "ended {}'s run of {}: 2 of 2 signed results passed (its log is at {LOG})",
            p.start.claim, p.start.run.revision
        );
        assert_eq!(said, [ended]);
        let run = p.first_run();
        assert_eq!(run.state, RunState::Closed);
        let ended = run.ended.expect("ended");
        assert_eq!(ended.outcomes["a:test"], CheckOutcome::Passed);
        assert_eq!(ended.outcomes["b:test"], CheckOutcome::Passed);
        let stored = p.stored();
        let [run] = &stored[..] else {
            panic!("one run's signed results are kept: {}", stored.len());
        };
        let left = bundle(&signed);
        assert_eq!(run.signer, "forge");
        let proof = serde_json::json!({
            "mediaType": "application/vnd.dev.sigstore.bundle.v0.3+json",
            "verificationMaterial": { "certificate": { "rawBytes": "AA==" } },
        });
        assert_eq!(run.material, Some(proof));
        assert_eq!(run.signatures, [(None, "c2lnbmVk".to_string())]);
        let statement = sluice::pool_hand_over::statement_in(&left).unwrap();
        let payload = base64::engine::general_purpose::STANDARD.decode(&run.payload);
        assert_eq!(payload.unwrap(), statement);
        // It holds the claim no more, so the next round records nothing.
        assert_eq!(p.lead_records(Ok(signed)), Vec::<String>::new());

        let p = Pooled::new(&kit, "lead-refuses");
        let why = "its signed result counts for nothing: signed by another";
        let said = p.lead_records(Err(why.into()));
        assert!(said[0].contains(why), "{said:?}");
        let run = p.first_run();
        assert_eq!(run.state, RunState::Closed);
        let ended = run.ended.expect("ended");
        let none = CheckOutcome::None { why: why.into() };
        assert_eq!(ended.outcomes["#gate"], none);
        assert!(p.stored().is_empty());
    });
}

/// A pool on GitHub whose sign job left this run, its signature checked, in
/// this bundle.
struct Leaves(SignedRun, Vec<u8>);

impl Launcher for Leaves {
    fn launch(&self, _: &sluice_seams::Launch) -> anyhow::Result<()> {
        Ok(())
    }

    fn job(
        &self,
        _: &(String, Setting),
        _: &std::collections::BTreeMap<String, String>,
        _: &str,
        _: Option<&str>,
    ) -> anyhow::Result<sluice_seams::Job> {
        Ok(sluice_seams::Job::None)
    }

    fn wake(&self, _: &(String, Setting), _: &str, _: Option<&str>) -> anyhow::Result<()> {
        Ok(())
    }

    fn handed(&self, _: &Asked<'_>) -> anyhow::Result<Option<Handed>> {
        Ok(Some(Handed {
            signed: Ok(Box::new(Signed {
                run: self.0.clone(),
                bundle: self.1.clone(),
            })),
            at: Some(LOG.into()),
            commit: None,
        }))
    }
}

/// A pool on GitHub that answers each read of a signed result in place of it.
#[derive(Clone, Copy)]
enum Answers {
    /// It has it no more.
    Gone,
    /// The app may not read it.
    Forbidden,
    /// Nothing.
    Nothing,
}

impl Launcher for Answers {
    fn launch(&self, _: &sluice_seams::Launch) -> anyhow::Result<()> {
        Ok(())
    }

    fn job(
        &self,
        _: &(String, Setting),
        _: &std::collections::BTreeMap<String, String>,
        _: &str,
        _: Option<&str>,
    ) -> anyhow::Result<sluice_seams::Job> {
        Ok(sluice_seams::Job::Queued)
    }

    fn wake(&self, _: &(String, Setting), _: &str, _: Option<&str>) -> anyhow::Result<()> {
        Ok(())
    }

    fn handed(&self, _: &Asked<'_>) -> anyhow::Result<Option<Handed>> {
        match self {
            Answers::Gone => Err(Gone(GONE.into()).into()),
            Answers::Forbidden => anyhow::bail!(FORBIDDEN),
            Answers::Nothing => anyhow::bail!(NOTHING),
        }
    }
}

const GONE: &str = "GET /artifacts: 410 Gone";
const FORBIDDEN: &str = "GET /artifacts: 403 Resource not accessible by integration";
const NOTHING: &str = "no connection was made";

/// What a pool answers in place of a signed result is in the branch's status
/// from the first time, whatever a read of the job says. A result that is
/// gone, also when it is asked for a minute later, loses its run, whose end
/// says that its result was refused, in the pool's words, and its checks run
/// again. One that the app may not read, and one whose pool gives no answer,
/// waits however long that lasts.
#[test]
fn a_run_whose_signed_result_is_gone_is_lost_and_any_other_waits() {
    support::in_kit(|kit| {
        let p = Pooled::new(&kit, "lead-gone");
        let asks = |answer: Answers| {
            let said = recorded_from(&p.f, Box::new(answer));
            lead(&p.f).step("main").unwrap();
            said
        };
        let shown = || {
            let r = lead(&p.f).pool_refusal("main").unwrap();
            let r = r.filter(|r| r.ended.is_none());
            r.and_then(|r| Some(r.latest()?.said.clone()))
        };
        let lost = || {
            let events = p.f.world.events().into_iter();
            let lost = events.filter_map(|e| match e {
                sluice_events::Event::RunLost(e) => Some(e),
                _ => None,
            });
            lost.collect::<Vec<_>>()
        };
        let waits = |seconds: i64| p.f.world.advance(chrono::TimeDelta::seconds(seconds));
        for (answer, words) in [(Answers::Forbidden, FORBIDDEN), (Answers::Nothing, NOTHING)] {
            for _ in 0..40 {
                asks(answer);
                assert_eq!(shown().as_deref(), Some(words));
                waits(60);
            }
            assert_eq!(p.first_run().holder(), Some(p.start.claim.as_str()));
            assert!(lost().is_empty(), "{words}");
        }
        asks(Answers::Gone);
        assert_eq!(shown().as_deref(), Some(GONE));
        waits(30);
        asks(Answers::Gone);
        // An answer of another kind between them starts the minute again.
        asks(Answers::Nothing);
        waits(40);
        asks(Answers::Gone);
        assert!(lost().is_empty());
        waits(61);
        let said = asks(Answers::Gone);
        assert!(said.iter().any(|l| l.contains("is lost")), "{said:?}");
        let lost = lost();
        let [end] = &lost[..] else {
            panic!("one run is lost: {lost:?}");
        };
        let refused = sluice_events::v8::RunLostReason::ResultRefused;
        assert_eq!(format!("{:?}", end.reason), format!("{refused:?}"));
        let why = end.error_message.as_deref().unwrap();
        assert!(why.contains(": 410 Gone"), "{why}");
        assert_eq!(p.f.world.launches().len(), 2, "its checks run again");
        assert_eq!(p.f.world.tip("main"), p.start.run.base, "nothing lands");
    });
}

/// A signed result whose proof no record can hold loses its run, whose end
/// says so with the size.
#[test]
fn a_signed_result_with_too_large_a_proof_loses_its_run() {
    support::in_kit(|kit| {
        let p = Pooled::new(&kit, "lead-too-large");
        assert_eq!(p.job_run(true).0, 0);
        assert_eq!(p.job_sign().unwrap().0, 0);
        let signed = p.signed();
        let mut left: serde_json::Value = serde_json::from_slice(&bundle(&signed)).unwrap();
        left["verificationMaterial"] = "x".repeat(60_000).into();
        let left = serde_json::to_vec(&left).unwrap();
        let said = recorded_from(&p.f, Box::new(Leaves(signed, left)));
        assert!(said[0].contains("is lost"), "{said:?}");
        let events = p.f.world.events().into_iter();
        let why = events.filter_map(|e| match e {
            sluice_events::Event::RunLost(e) => Some((format!("{:?}", e.reason), e.error_message)),
            _ => None,
        });
        let [(reason, Some(why))] = &why.collect::<Vec<_>>()[..] else {
            panic!("one run is lost");
        };
        assert_eq!(reason, "ResultRefused");
        assert!(why.starts_with("the proof of its signature has "), "{why}");
        assert!(why.ends_with(" characters, more than 64,000"), "{why}");
        assert!(p.stored().is_empty());
    });
}

/// satisfies: `a-pull-requests-head-run-counts-for-no-merge@44a73a522223`: a
/// head's run job leaves no file for a sign job, shows each check, and fails
/// where one failed.
#[test]
fn a_heads_run_shows_its_checks_and_leaves_nothing_to_sign() {
    support::in_kit(|kit| {
        let dir = support::folder(&kit, "head-run");
        let checkout = dir.as_path().join("checkout");
        for (fails, exits) in [(false, 0), (true, FAILED)] {
            let f = Fakes::new();
            f.world
                .init("main", &[(POLICY_PATH, POLICY), ("a/lib", "a1")]);
            f.world.task("a:test", "a/");
            let head = f.world.work(&f.world.tip("main"), &[("a/lib", Some("a2"))]);
            if fails {
                f.world.fails_with("a:test", "a/lib", "a2");
            }
            let args = [
                "job",
                "run",
                "--head",
                head.as_str(),
                "--branch",
                "main",
                "--system",
                "macos-arm64",
                "--checkout",
                checkout.to_str().unwrap(),
            ];
            let (code, said) = sluice_with(&f, true, &args).unwrap();
            assert_eq!(code, exits, "{said}");
            assert_ne!(code, INTERNAL);
            let how = if fails { "failed" } else { "passed" };
            assert!(said.contains(&format!("{how}: a:test")), "{said}");
            let held: Vec<_> = std::fs::read_dir(dir.as_path())
                .unwrap()
                .map(|e| e.unwrap().file_name())
                .collect();
            assert_eq!(held, ["checkout"], "nothing beside the checkout's name");
        }
    });
}
