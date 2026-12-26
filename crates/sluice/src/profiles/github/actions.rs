//! GitHub Actions as a pool: a run no standing host can take
//! (`a-pool-gets-a-run-only-when-no-live-host-has-room`) starts one job of
//! the workflow the policy's pool names, by `workflow_dispatch`, on the
//! runner its system names, with the inputs `sluice.yml` declares and no
//! other, since GitHub refuses a dispatch carrying an input its workflow
//! does not declare. A job is named by its claim in the run's title,
//! `sluice <claim>`, which the workflow sets, so where it stands is read
//! from the workflow's runs and their jobs. Its signed result is read from
//! the drive's registry, where its sign job left it
//! (`a-pools-run-hands-over-through-the-drives-registry@002bfd75f72e`). The
//! workflow runs no round, so a wake dispatches nothing.

use std::path::{Path, PathBuf};
use std::sync::Arc;

use anyhow::{anyhow, bail, Result};
use serde_json::{json, Value};
use sluice_seams::{Job, Launch, Setting};

use super::app::{App, Bearer, Call, Repo};
use super::keyless::Identity;
use super::workflows;
use crate::pool_hand_over::bundles::INSTALLATION;
use crate::pool_hand_over::registry::Wire;
use crate::pool_hand_over::{
    statement_in, verified, Https, Login, Registry, Repository, ResultName, RunInputs, Start,
};
use crate::profiles::checks::{Asked, Handed, Launcher, Signed};
use crate::profiles::pushed_refs::remote_url;
use crate::retry::Policy;

pub struct Actions {
    app: Arc<App>,
    dir: PathBuf,
    /// How the calls to a pool's registry are made: over HTTPS, or a unit
    /// test's fake.
    wire: Arc<dyn Wire>,
}

impl Actions {
    /// The pool of the repository holding `dir`, reached as `app`.
    pub fn new(app: Arc<App>, dir: &Path) -> Actions {
        Actions {
            app,
            dir: dir.to_path_buf(),
            wire: Arc::new(Https),
        }
    }

    /// `self`, its calls to a registry answered by `wire`.
    #[cfg(test)]
    fn answered_by(mut self, wire: Arc<dyn Wire>) -> Actions {
        self.wire = wire;
        self
    }

    fn repo(&self, remote: Option<&str>) -> Result<Repo> {
        let remote = remote.unwrap_or("origin");
        let url = remote_url(&self.dir, remote)?;
        Repo::from_url(&url).ok_or_else(|| anyhow!("{remote} ({url}) is no repository on GitHub"))
    }

    /// Start a run of `workflow` on `git_ref`: a call that starts
    /// something, which nothing reads back, so one whose answer was not
    /// read is never sent again and fails [`sluice_seams::Unanswered`] for
    /// its caller to judge
    /// (`a-forge-write-that-makes-something-is-read-back-before-it-is-made-again`).
    fn dispatch(&self, repo: &Repo, workflow: &str, git_ref: &str, inputs: Value) -> Result<()> {
        let path = format!(
            "/repos/{}/{}/actions/workflows/{workflow}/dispatches",
            repo.owner, repo.name
        );
        let body = crate::json::line(&json!({ "ref": git_ref, "inputs": inputs }));
        self.app
            .post_api(Call::Make, &path, Bearer::Repo(repo), &body)?;
        Ok(())
    }

    /// The newest run of `workflow` bearing `sluice <claim>` in its title,
    /// completed ones among them, from one listing conditional on what the
    /// host keeps (`every-forge-read-is-conditional`); none where no run
    /// bears it.
    fn run_of(&self, repo: &Repo, workflow: &str, claim: &str) -> Result<Option<Value>> {
        let title = run_title(claim);
        let path = format!(
            "/repos/{}/{}/actions/workflows/{workflow}/runs?per_page=100",
            repo.owner, repo.name
        );
        let v = self.app.get(&path, Bearer::Repo(repo))?;
        Ok(v["workflow_runs"].as_array().and_then(|runs| {
            runs.iter()
                .filter(|r| r["display_title"] == title.as_str())
                .max_by_key(|r| r["id"].as_u64().unwrap_or(0))
                .cloned()
        }))
    }

    /// The jobs of the workflow run `id`.
    fn jobs_of(&self, repo: &Repo, id: u64) -> Result<Value> {
        let path = format!(
            "/repos/{}/{}/actions/runs/{id}/jobs?per_page=100",
            repo.owner, repo.name
        );
        self.app.get(&path, Bearer::Repo(repo))
    }
}

/// The id of the workflow run `run`, one of `workflow`'s.
fn id_of(run: &Value, workflow: &str) -> Result<u64> {
    run["id"]
        .as_u64()
        .ok_or_else(|| anyhow!("a run of {workflow} with no id"))
}

/// Whether the sign job of `jobs`, a workflow run's, ended with success.
fn signed(jobs: &Value) -> bool {
    let sign = |j: &Value| j["name"] == workflows::sign_job() && j["conclusion"] == "success";
    jobs["jobs"].as_array().is_some_and(|j| j.iter().any(sign))
}

/// A key of a `github = { ... }` table.
pub(crate) fn field(kind: &(String, Setting), key: &str) -> Result<String> {
    if kind.0 != "github" {
        bail!("a {} pool is not GitHub Actions", kind.0);
    }
    match &kind.1 {
        Setting::Tables(t) => match t.first().and_then(|t| t.get(key)) {
            Some(Setting::Text(v)) => Ok(v.clone()),
            _ => bail!("the github table names no {key}"),
        },
        _ => bail!("github must be a table naming a workflow"),
    }
}

/// The branch a ref names: `refs/heads/main` is `main`.
pub(crate) fn branch_of(git_ref: &str) -> &str {
    git_ref.strip_prefix("refs/heads/").unwrap_or(git_ref)
}

/// The workflow a `github` table names, as the API names it: its file.
pub(crate) fn workflow(kind: &(String, Setting)) -> Result<String> {
    let path = field(kind, "workflow")?;
    Ok(path.rsplit('/').next().unwrap_or(&path).to_string())
}

/// The title of the run that bears `claim`, by which it is found.
pub(crate) fn run_title(claim: &str) -> String {
    format!("sluice {claim}")
}

/// The name of each input a pool's run is dispatched with.
pub(crate) fn run_input_names() -> Vec<String> {
    ["claim", "run", "runner"].map(String::from).into()
}

/// What `launch` starts its workflow run with: the run whole, so its jobs
/// read no record
/// (`a-pools-run-hands-over-through-the-drives-registry@002bfd75f72e`).
fn start_of(launch: &Launch) -> Start {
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
            system: launch.system.clone(),
            no_replay: launch.no_replay,
        },
    }
}

impl Launcher for Actions {
    fn launch(&self, launch: &Launch) -> Result<()> {
        let repo = self.repo(launch.remote.as_deref())?;
        let workflow = workflow(&launch.kind)?;
        let git_ref = field(&launch.signer, "ref").unwrap_or_else(|_| "refs/heads/main".into());
        let inputs = json!(start_of(launch).inputs()?);
        self.dispatch(&repo, &workflow, branch_of(&git_ref), inputs)
    }

    /// The workflow's runs listed, completed ones among them, in one call
    /// conditional on what the host keeps
    /// (`every-forge-read-is-conditional`), the newest bearing `sluice
    /// <claim>` in its title read: queued until its run job starts, running
    /// since that job's own start, and, completed, recorded where its sign
    /// job succeeded, since the host that leads the branch records the
    /// run's end from the result that job left ([`Launcher::handed`]). The run
    /// job runs the checks holding no identity, and the sign job signs and
    /// writes nothing; each is found by the name `sluice.yml`'s template
    /// gives it, [`workflows::run_job`] and [`workflows::sign_job`].
    fn job(
        &self,
        kind: &(String, Setting),
        _runners: &std::collections::BTreeMap<String, String>,
        claim: &str,
        remote: Option<&str>,
    ) -> Result<Job> {
        let repo = self.repo(remote)?;
        let workflow = workflow(kind)?;
        let Some(run) = self.run_of(&repo, &workflow, claim)? else {
            return Ok(Job::None);
        };
        let status = run["status"].as_str().unwrap_or_default();
        if matches!(status, "queued" | "waiting" | "pending" | "requested") {
            return Ok(Job::Queued);
        }
        let jobs = self.jobs_of(&repo, id_of(&run, &workflow)?)?;
        let job = |name: &str| {
            jobs["jobs"]
                .as_array()
                .and_then(|j| j.iter().find(|x| x["name"] == name).cloned())
        };
        if status == "completed" {
            let recorded = signed(&jobs);
            // A job lost names the workflow run whose log GitHub keeps, which
            // the culprit's session is told past the bound
            // (`a-candidate-with-no-outcome-in-runs-in-a-row-reads-not-passed`).
            let why = run["html_url"]
                .as_str()
                .filter(|_| !recorded)
                .map(|at| format!("{claim}'s job ended with no signed result; its log is at {at}"));
            return Ok(Job::Ended { recorded, why });
        }
        Ok(
            match job(workflows::run_job()).and_then(|j| j["started_at"].as_str().map(String::from))
            {
                Some(since) => Job::Running { since },
                None => Job::Queued,
            },
        )
    }

    /// Nothing is dispatched. `sluice.yml` runs a claimed run and signs it,
    /// and no round: no job leads a branch with every host off, so a
    /// submission's wake is lost, which only delays it: the branch's next
    /// round on any host advances it.
    fn wake(&self, _kind: &(String, Setting), _branch: &str, _remote: Option<&str>) -> Result<()> {
        Ok(())
    }

    /// The signed result of the newest run bearing `sluice <claim>`, once
    /// that run is completed with its sign job done: pulled from the pool's
    /// registry by the run's id, its attempt and its system, and verified
    /// against the signer's workflow in this repository. `None` while it
    /// runs and where its sign job did not succeed, which
    /// [`Launcher::job`] reads as a job ended with no record. A result that
    /// the registry lacks, or that is not this run's by that signer, counts
    /// for nothing, with why
    /// (`the-leading-host-records-a-pools-signed-result@493f8781b50e`).
    fn handed(&self, asked: &Asked<'_>) -> Result<Option<Handed>> {
        let repo = self.repo(asked.remote)?;
        let workflow = workflow(asked.kind)?;
        let Some(run) = self.run_of(&repo, &workflow, asked.of.claim)? else {
            return Ok(None);
        };
        if run["status"] != "completed" {
            return Ok(None);
        }
        let id = id_of(&run, &workflow)?;
        if !signed(&self.jobs_of(&repo, id)?) {
            return Ok(None);
        }
        let attempt = run["run_attempt"]
            .as_u64()
            .and_then(|a| u32::try_from(a).ok())
            .ok_or_else(|| anyhow!("the workflow run {id} names no attempt"))?;
        let name = ResultName::new(id, attempt, asked.of.system)?;
        let login = Login::of_github(asked.registry, INSTALLATION, || self.app.token(&repo))?;
        let results = Repository::runs(asked.registry, &repo.owner, &repo.name)?;
        let from = format!("{results}:{name}");
        let wire = Box::new(self.wire.clone());
        let registry = Registry::new(results, login, wire, Arc::new(Policy::round()));
        let signed = match registry.pull(&name)? {
            None => Err(format!(
                "its sign job ended with success, and {from} holds no result"
            )),
            Some(pulled) => {
                let by = field(asked.signer, "workflow")?;
                let on = field(asked.signer, "ref").unwrap_or_else(|_| "refs/heads/main".into());
                let identity = Identity::workflow(&repo.owner, &repo.name, &by, &on);
                statement_in(&pulled.bundle)
                    .and_then(|s| verified(&pulled.bundle, &s, &identity, &asked.of))
                    .map(|run| {
                        Box::new(Signed {
                            run,
                            bundle: pulled.bundle,
                            digest: pulled.digest,
                        })
                    })
                    .map_err(|e| format!("its signed result counts for nothing: {e:#}"))
            }
        };
        Ok(Some(Handed {
            signed,
            at: run["html_url"].as_str().map(String::from),
        }))
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::collections::BTreeMap;

    fn github(pairs: &[(&str, &str)]) -> (String, Setting) {
        let t: BTreeMap<String, Setting> = pairs
            .iter()
            .map(|(k, v)| (k.to_string(), Setting::Text(v.to_string())))
            .collect();
        ("github".into(), Setting::Tables(vec![t]))
    }

    fn rev(c: char) -> sluice_seams::Rev {
        sluice_seams::Rev::new(String::from(c).repeat(40))
    }

    /// The launch of a run of `main`'s combination `c3`.
    fn launch() -> Launch {
        Launch {
            pool: "forge".into(),
            kind: github(&[("workflow", ".github/workflows/sluice.yml")]),
            signer: github(&[
                ("workflow", ".github/workflows/sluice.yml"),
                ("ref", "refs/heads/main"),
            ]),
            runner: "macos-15".into(),
            remote: Some("origin".into()),
            branch: "main".into(),
            base: rev('a'),
            candidate: Some("c3".into()),
            combination: rev('b'),
            checks: vec!["#gate".into()],
            since: Some(rev('a')),
            system: Some("macos-arm64".into()),
            no_replay: false,
            claim: "pool/forge/7".into(),
        }
    }

    /// The inputs `workflow`'s `workflow_dispatch` declares, each with
    /// whether it is required, read from its lines as the template writes
    /// them.
    fn declared(workflow: &str) -> BTreeMap<String, bool> {
        let mut inputs = BTreeMap::new();
        let mut within = false;
        let mut last = None;
        for line in workflow.lines() {
            let indent = line.len() - line.trim_start().len();
            let text = line.trim();
            if text == "inputs:" && indent == 4 {
                within = true;
                continue;
            }
            if !within || text.is_empty() {
                continue;
            }
            match indent {
                6 => {
                    let name = text.trim_end_matches(':').to_string();
                    inputs.insert(name.clone(), false);
                    last = Some(name);
                }
                8 if text == "required: true" => {
                    inputs.insert(last.clone().expect("an input"), true);
                }
                0..=5 => break,
                _ => {}
            }
        }
        inputs
    }

    /// A dispatch carries the inputs `sluice.yml` declares and every one it
    /// requires: GitHub refuses a dispatch carrying an input its workflow
    /// does not declare, or lacking one it requires.
    #[test]
    fn a_dispatch_sends_the_inputs_sluice_yml_declares() {
        let workflow = workflows::sluice();
        let declared = declared(&workflow);
        assert!(declared.values().all(|required| *required), "{declared:?}");
        let inputs = start_of(&launch()).inputs().unwrap();
        let sent: Vec<&str> = inputs.keys().copied().collect();
        let names: Vec<&str> = declared.keys().map(String::as_str).collect();
        assert_eq!(sent, names, "each input sent is declared, and only those");
        assert_eq!(run_input_names(), names);
        assert!(inputs.values().all(|v| !v.is_empty()), "{inputs:?}");
    }

    /// satisfies: `a-pools-run-hands-over-through-the-drives-registry@002bfd75f72e`:
    /// the call that starts a run job holds the run whole, its combination,
    /// its checks, its system and its claim, so the job reads no record; a
    /// landed revision names no combination.
    #[test]
    fn a_run_job_gets_its_inputs_in_its_start() {
        let launch = launch();
        let sent = start_of(&launch).inputs().unwrap();
        let start = Start::read(&sent["claim"], &sent["runner"], &sent["run"]).unwrap();
        assert_eq!(start.claim, launch.claim);
        assert_eq!(start.runner, launch.runner);
        assert_eq!(
            start.run,
            RunInputs {
                branch: "main".into(),
                base: rev('a'),
                combination: Some("c3".into()),
                revision: rev('b'),
                checks: vec!["#gate".into()],
                since: Some(rev('a')),
                system: Some("macos-arm64".into()),
                no_replay: false,
            }
        );
        let landed = Launch {
            candidate: None,
            ..launch
        };
        assert_eq!(start_of(&landed).run.combination, None);
    }

    /// GitHub Actions as a pool, against the fake GitHub: a run is one
    /// dispatch of the pool's workflow on the signer's branch, with the
    /// runner of its system and its claim; a job is read from the run of
    /// the workflow that bears its claim in its title, queued, running
    /// since its run job's start, or ended, recorded where its sign job
    /// succeeded, or none. GitHub refuses a dispatch carrying an input the
    /// workflow does not declare, so the fake refuses one carrying any
    /// input `sluice.yml` does not; a wake dispatches nothing, the workflow
    /// running no round.
    #[test]
    fn the_pools_calls() {
        crate::in_kit(|kit, _| {
            use crate::profiles::github::fake::api::testing::{skipping, KEY};
            use crate::profiles::github::fake::api::{json as answer, Answering, Api};
            use crate::scratch_repo::ScratchRepo;
            let now = crate::kit_clock(&kit);
            let api = Api::start(move |r| {
                let path = r.path.as_str();
                if path == "/repos/o/r/installation" {
                    return answer(200, json!({ "id": 7, "app_id": 4242, "permissions": {} }));
                }
                if path.ends_with("/access_tokens") {
                    let ends = now() + chrono::TimeDelta::hours(1);
                    return answer(
                        201,
                        json!({ "token": "token-1", "expires_at": ends.to_rfc3339() }),
                    );
                }
                if path == "/repos/o/r/actions/workflows/sluice.yml/dispatches"
                    && r.method == "POST"
                {
                    const DECLARED: [&str; 3] = ["claim", "runner", "run"];
                    let body: Value = serde_json::from_str(&r.body).unwrap_or_default();
                    let unexpected: Vec<&String> = body["inputs"]
                        .as_object()
                        .map(|o| {
                            o.keys()
                                .filter(|k| !DECLARED.contains(&k.as_str()))
                                .collect()
                        })
                        .unwrap_or_default();
                    if !unexpected.is_empty() {
                        let message = format!("Unexpected inputs provided: {unexpected:?}");
                        return answer(422, json!({ "message": message }));
                    }
                    return (204, vec![], String::new());
                }
                if path.starts_with("/repos/o/r/actions/workflows/sluice.yml/runs") {
                    return answer(
                        200,
                        json!({ "workflow_runs": [
                            { "id": 1, "display_title": "sluice pool/forge/7", "status": "queued" },
                            { "id": 2, "display_title": "sluice pool/forge/9", "status": "in_progress" },
                            { "id": 3, "display_title": "sluice pool/forge/10", "status": "completed",
                              "html_url": "https://github.com/o/r/actions/runs/3" },
                            { "id": 4, "display_title": "sluice pool/forge/11", "status": "completed",
                              "html_url": "https://github.com/o/r/actions/runs/4" },
                        ] }),
                    );
                }
                let (run, sign) = (workflows::run_job(), workflows::sign_job());
                let jobs = match path.split('?').next().unwrap_or_default() {
                    "/repos/o/r/actions/runs/2/jobs" => json!([
                        { "name": run, "status": "in_progress", "started_at": "2026-11-16T09:00:00Z" },
                        { "name": sign, "status": "queued" },
                    ]),
                    "/repos/o/r/actions/runs/3/jobs" => json!([
                        { "name": run, "status": "completed", "conclusion": "success", "started_at": "2026-11-16T09:00:00Z" },
                        { "name": sign, "status": "completed", "conclusion": "success" },
                    ]),
                    "/repos/o/r/actions/runs/4/jobs" => json!([
                        { "name": run, "status": "completed", "conclusion": "cancelled" },
                        { "name": sign, "status": "completed", "conclusion": "skipped" },
                    ]),
                    _ => return answer(404, json!({ "message": "Not Found" })),
                };
                answer(200, json!({ "jobs": jobs }))
            });
            let dir = ScratchRepo::new(kit.state(), "actions-pool");
            dir.config("[remote \"origin\"]\n\turl = https://github.com/o/r.git\n");
            let app = App::new(4242, KEY, api.url(), Box::new(now), skipping())
                .unwrap()
                .answered_by(api.answerer());
            let kind = github(&[("workflow", ".github/workflows/sluice.yml")]);
            let pool = Actions::new(Arc::new(app), dir.path());
            pool.launch(&launch()).unwrap();
            let sent = api
                .requests()
                .into_iter()
                .find(|r| r.path.ends_with("/dispatches"))
                .unwrap();
            let body: Value = serde_json::from_str(&sent.body).unwrap();
            assert_eq!(body["ref"], "main");
            assert_eq!(body["inputs"]["runner"], "macos-15");
            assert_eq!(body["inputs"]["claim"], "pool/forge/7");
            let run: RunInputs =
                serde_json::from_str(body["inputs"]["run"].as_str().unwrap()).unwrap();
            assert_eq!(run, start_of(&launch()).run);
            // Where each claim's job stands.
            let runners = BTreeMap::new();
            let job = |claim: &str| pool.job(&kind, &runners, claim, Some("origin")).unwrap();
            assert_eq!(job("pool/forge/7"), Job::Queued);
            assert_eq!(
                job("pool/forge/9"),
                Job::Running {
                    since: "2026-11-16T09:00:00Z".into()
                }
            );
            assert_eq!(
                job("pool/forge/10"),
                Job::Ended {
                    recorded: true,
                    why: None
                }
            );
            // A job lost names its workflow run, where GitHub keeps its log.
            assert_eq!(
                job("pool/forge/11"),
                Job::Ended {
                    recorded: false,
                    why: Some(
                        "pool/forge/11's job ended with no signed result; its log is at \
                         https://github.com/o/r/actions/runs/4"
                            .into()
                    )
                }
            );
            assert_eq!(job("pool/forge/8"), Job::None);
            // An earlier branch's ended run of the same number is not the
            // job of a claim that names its own combination.
            assert_eq!(job("pool/forge/10-c0ffee000000"), Job::None);
            assert_eq!(job("pool/forge/11-c0ffee000000"), Job::None);
            let sent = api.requests().len();
            pool.wake(&kind, "main", Some("origin")).unwrap();
            assert_eq!(api.requests().len(), sent, "a wake calls nothing");
        })
    }

    /// A registry that asks for no sign-in and holds one result, the bundle
    /// `bundle` under `tag`.
    struct Holds {
        tag: &'static str,
        bundle: Vec<u8>,
        asked: std::sync::Mutex<Vec<String>>,
    }

    impl Wire for Holds {
        fn call(
            &self,
            ask: &crate::pool_hand_over::registry::Ask<'_>,
            _: std::time::Duration,
        ) -> Result<crate::pool_hand_over::registry::Answer, crate::retry::Failed<anyhow::Error>>
        {
            use crate::pool_hand_over::registry::{Answer, Manifest, ARTIFACT_TYPE, BUNDLE_TYPE};
            use crate::Locked as _;
            self.asked.locked().push(ask.url.clone());
            let digest = |bytes: &[u8]| format!("sha256:{}", crate::signing::sha256_hex(bytes));
            let blob = digest(&self.bundle);
            let body = match ask.url.rsplit('/').next() {
                Some(name) if name == self.tag => {
                    let manifest: Manifest = serde_json::from_value(json!({
                        "schemaVersion": 2,
                        "mediaType": "application/vnd.oci.image.manifest.v1+json",
                        "artifactType": ARTIFACT_TYPE,
                        "config": {
                            "mediaType": "application/vnd.oci.empty.v1+json",
                            "digest": digest(b"{}"),
                            "size": 2,
                        },
                        "layers": [
                            { "mediaType": BUNDLE_TYPE, "digest": blob, "size": self.bundle.len() },
                        ],
                    }))
                    .unwrap();
                    serde_json::to_vec(&manifest).unwrap()
                }
                Some(name) if name == blob => self.bundle.clone(),
                _ => {
                    return Ok(Answer {
                        status: 404,
                        ..Answer::default()
                    })
                }
            };
            Ok(Answer {
                status: 200,
                body,
                ..Answer::default()
            })
        }
    }

    /// satisfies: `the-leading-host-records-a-pools-signed-result@493f8781b50e`:
    /// the result of a run that ended with its sign job done is read from
    /// the registry, by the workflow run's id, the attempt that ended and
    /// the run's system. One that the registry lacks, one that another
    /// identity signed and one that is no pool's run count for nothing, each
    /// with why. A run still going, one whose sign job did not succeed and a
    /// claim that no run bears ask the registry nothing.
    #[test]
    fn a_signed_result_is_read_from_the_registry_and_verified() {
        crate::in_kit(|kit, _| {
            use crate::pool_hand_over::Of;
            use crate::profiles::github::fake::api::testing::{skipping, KEY};
            use crate::profiles::github::fake::api::{json as answer, Answering, Api};
            use crate::scratch_repo::ScratchRepo;
            use crate::Locked as _;
            let now = crate::kit_clock(&kit);
            let bundle = std::fs::read(
                std::path::Path::new(env!("CARGO_MANIFEST_DIR"))
                    .join("tests/profiles/forge/public-good.sigstore.json"),
            )
            .unwrap();
            let repo = "/repos/prefix-dev/sigstore-example";
            let api = Api::start(move |r| {
                let path = r.path.as_str();
                if path == format!("{repo}/installation") {
                    return answer(200, json!({ "id": 7, "app_id": 4242, "permissions": {} }));
                }
                if path.ends_with("/access_tokens") {
                    let ends = now() + chrono::TimeDelta::hours(1);
                    return answer(
                        201,
                        json!({ "token": "token-1", "expires_at": ends.to_rfc3339() }),
                    );
                }
                if path.starts_with(&format!("{repo}/actions/workflows/sluice.yml/runs")) {
                    return answer(
                        200,
                        json!({ "workflow_runs": [
                            { "id": 2, "display_title": "sluice pool/forge/9", "status": "in_progress" },
                            { "id": 3, "display_title": "sluice pool/forge/10", "status": "completed",
                              "run_attempt": 2, "html_url": "https://github.com/o/r/actions/runs/3" },
                            { "id": 4, "display_title": "sluice pool/forge/11", "status": "completed",
                              "run_attempt": 1 },
                        ] }),
                    );
                }
                let ended = |run: &str, sign: &str| {
                    json!({ "jobs": [
                        { "name": workflows::run_job(), "status": "completed", "conclusion": run },
                        { "name": workflows::sign_job(), "status": "completed", "conclusion": sign },
                    ] })
                };
                match path.split('?').next().unwrap_or_default() {
                    p if p == format!("{repo}/actions/runs/3/jobs") => {
                        answer(200, ended("success", "success"))
                    }
                    p if p == format!("{repo}/actions/runs/4/jobs") => {
                        answer(200, ended("failure", "skipped"))
                    }
                    _ => answer(404, json!({ "message": "Not Found" })),
                }
            });
            let dir = ScratchRepo::new(kit.state(), "actions-handed");
            dir.config(
                "[remote \"origin\"]\n\turl = https://github.com/prefix-dev/sigstore-example.git\n",
            );
            let app = App::new(4242, KEY, api.url(), Box::new(now), skipping())
                .unwrap()
                .answered_by(api.answerer());
            let held = Arc::new(Holds {
                tag: "3-2-linux-x64",
                bundle,
                asked: Default::default(),
            });
            let pool = Actions::new(Arc::new(app), dir.path()).answered_by(held.clone());
            let kind = github(&[("workflow", ".github/workflows/sluice.yml")]);
            let handed = |signer: &(String, Setting), claim: &str, system: &str| {
                pool.handed(&Asked {
                    kind: &kind,
                    signer,
                    registry: "oci.example",
                    remote: Some("origin"),
                    of: Of {
                        claim,
                        branch: "main",
                        revision: &rev('b'),
                        system: Some(system),
                        checks: &[],
                        since: None,
                    },
                })
                .unwrap()
            };
            // The workflow that signed the recorded bundle, on its ref.
            let signer = github(&[
                ("workflow", ".github/workflows/action.yaml"),
                ("ref", "refs/heads/main"),
            ]);
            for claim in ["pool/forge/9", "pool/forge/11", "pool/forge/8"] {
                assert_eq!(handed(&signer, claim, "linux-x64"), None, "{claim}");
            }
            assert!(held.asked.locked().is_empty());

            let refused = |signer: &(String, Setting), system: &str| {
                let got = handed(signer, "pool/forge/10", system).expect("a run that ended signed");
                assert_eq!(
                    got.at.as_deref(),
                    Some("https://github.com/o/r/actions/runs/3")
                );
                got.signed.expect_err("no result of this run")
            };
            let why = refused(&signer, "linux-x64");
            assert!(
                why.contains("counts for nothing") && why.contains("no pool's run"),
                "{why}"
            );
            assert_eq!(
                held.asked.locked()[0],
                "https://oci.example/v2/prefix-dev/sigstore-example/runs/manifests/3-2-linux-x64"
            );
            // Signed by another identity.
            let other = github(&[
                ("workflow", ".github/workflows/sluice.yml"),
                ("ref", "refs/heads/main"),
            ]);
            let why = refused(&other, "linux-x64");
            assert!(why.contains("does not verify"), "{why}");
            // The registry holds none for that system.
            let why = refused(&signer, "macos-arm64");
            assert!(why.contains("holds no result"), "{why}");
        })
    }

    /// `sluice init actions` writes both workflows with sluice's action at
    /// the commit the pool's `github` table names by its full hash, and
    /// refuses one that names it by less, writing nothing
    /// (`a-tools-workflows-run-its-release-or-a-stuck-releases-fix-build`).
    #[test]
    fn init_actions_names_the_action_at_the_commit_the_pool_names() {
        crate::in_kit(|kit, _| {
            use crate::scratch_repo::ScratchRepo;
            const AT: &str = "1d8f0b597d684172bf3a7cf15592889d1210b481";
            let policy = |action: &str| {
                format!(
                    "[systems]\nlinux-x64 = {{ os = \"linux\", arch = \"x86_64\" }}\n\n\
                     [signers.forge]\ngithub = {{ workflow = \".github/workflows/sluice.yml\", \
                     ref = \"refs/heads/main\" }}\n\n[pools.forge]\ngithub = {{ workflow = \
                     \".github/workflows/sluice.yml\", action = \"{action}\" }}\n\
                     signer = \"forge\"\nrunners = {{ linux-x64 = \"ubuntu-24.04\" }}\n"
                )
            };
            let written = |name: &str, action: &str| {
                let dir = ScratchRepo::new(kit.state(), name);
                let at = dir.path().join(sluice_core::policy::POLICY_PATH);
                std::fs::create_dir_all(at.parent().unwrap()).unwrap();
                std::fs::write(&at, policy(action)).unwrap();
                let mut said = Vec::new();
                let code = crate::init::actions(dir.path(), false, &mut said);
                let read = |file: &str| {
                    std::fs::read_to_string(dir.path().join(workflows::DIR).join(file)).ok()
                };
                (code, read(workflows::SLUICE), read(workflows::SLUICE_PR))
            };
            let (code, pool, prs) = written("init-actions-at", AT);
            assert_eq!(code.unwrap(), 0);
            assert_eq!(pool.unwrap(), workflows::sluice_at(Some(AT)));
            let runners = BTreeMap::from([("linux-x64".to_string(), "ubuntu-24.04".to_string())]);
            assert_eq!(prs.unwrap(), workflows::sluice_pr_at(&runners, Some(AT)));

            let (code, pool, prs) = written("init-actions-short", "1d8f0b5");
            let refused = format!("{:#}", code.unwrap_err());
            assert!(refused.contains("[pools.forge] github.action"), "{refused}");
            assert!(refused.contains("full hash"), "{refused}");
            assert_eq!((pool, prs), (None, None), "nothing is written");
        })
    }

    /// A run of the workflow `sluice init actions` writes reads back as its
    /// jobs go: GitHub lists each job of a run by its `name:`, else its key,
    /// so the fake GitHub answers the jobs the written `sluice.yml` holds,
    /// named as GitHub names them and by no name of sluice's. A run in
    /// progress, each job that needs none started and each that needs
    /// another queued, reads running since its run job's start; a completed
    /// one, every job succeeded, reads ended and recorded.
    #[test]
    fn a_run_of_the_workflow_init_actions_writes_reads_back() {
        crate::in_kit(|kit, _| {
            use crate::profiles::github::fake::api::testing::{skipping, KEY};
            use crate::profiles::github::fake::api::{json as answer, Answering, Api};
            use crate::scratch_repo::ScratchRepo;
            use yaml_rust2::{Yaml, YamlLoader};
            const SINCE: &str = "2026-11-16T09:00:00Z";
            let dir = ScratchRepo::new(kit.state(), "init-actions-read-back");
            dir.config("[remote \"origin\"]\n\turl = https://github.com/o/r.git\n");
            let policy = dir.path().join(sluice_core::policy::POLICY_PATH);
            std::fs::create_dir_all(policy.parent().unwrap()).unwrap();
            std::fs::write(
                &policy,
                "[systems]\nlinux-x64 = { os = \"linux\", arch = \"x86_64\" }\n",
            )
            .unwrap();
            let mut said = Vec::new();
            let code = crate::init::actions(dir.path(), false, &mut said).unwrap();
            assert_eq!(code, 0, "{}", String::from_utf8_lossy(&said));
            let written =
                std::fs::read_to_string(dir.path().join(".github/workflows/sluice.yml")).unwrap();
            let doc = &YamlLoader::load_from_str(&written).unwrap()[0];
            // Each job as GitHub lists it, by its `name:` or else its key,
            // and whether it needs another.
            let jobs: Vec<(String, bool)> = doc["jobs"]
                .as_hash()
                .expect("sluice.yml holds its jobs")
                .iter()
                .map(|(key, job)| {
                    let name = job["name"].as_str().or(key.as_str()).unwrap();
                    let needs = match &job["needs"] {
                        Yaml::String(_) => true,
                        Yaml::Array(a) => !a.is_empty(),
                        _ => false,
                    };
                    (name.to_string(), needs)
                })
                .collect();
            assert!(
                jobs.iter().any(|(_, needs)| *needs),
                "a job needs another: {jobs:?}"
            );
            let in_progress: Vec<Value> = jobs
                .iter()
                .map(|(name, needs)| match needs {
                    false => json!({ "name": name, "status": "in_progress", "started_at": SINCE }),
                    true => json!({ "name": name, "status": "queued" }),
                })
                .collect();
            let completed: Vec<Value> = jobs
                .iter()
                .map(|(name, _)| {
                    json!({ "name": name, "status": "completed", "conclusion": "success",
                            "started_at": SINCE })
                })
                .collect();
            let now = crate::kit_clock(&kit);
            let api = Api::start(move |r| {
                let path = r.path.as_str();
                if path == "/repos/o/r/installation" {
                    return answer(200, json!({ "id": 7, "app_id": 4242, "permissions": {} }));
                }
                if path.ends_with("/access_tokens") {
                    let ends = now() + chrono::TimeDelta::hours(1);
                    return answer(
                        201,
                        json!({ "token": "token-1", "expires_at": ends.to_rfc3339() }),
                    );
                }
                if path.starts_with("/repos/o/r/actions/workflows/sluice.yml/runs") {
                    return answer(
                        200,
                        json!({ "workflow_runs": [
                            { "id": 7, "display_title": "sluice pool/forge/7", "status": "in_progress" },
                            { "id": 8, "display_title": "sluice pool/forge/8", "status": "completed",
                              "html_url": "https://github.com/o/r/actions/runs/8" },
                        ] }),
                    );
                }
                let jobs = match path.split('?').next().unwrap_or_default() {
                    "/repos/o/r/actions/runs/7/jobs" => in_progress.clone(),
                    "/repos/o/r/actions/runs/8/jobs" => completed.clone(),
                    _ => return answer(404, json!({ "message": "Not Found" })),
                };
                answer(200, json!({ "jobs": jobs }))
            });
            let app = App::new(4242, KEY, api.url(), Box::new(now), skipping())
                .unwrap()
                .answered_by(api.answerer());
            let kind = github(&[("workflow", ".github/workflows/sluice.yml")]);
            let pool = Actions::new(Arc::new(app), dir.path());
            let runners = BTreeMap::new();
            let job = |claim: &str| pool.job(&kind, &runners, claim, Some("origin")).unwrap();
            assert_eq!(
                job("pool/forge/7"),
                Job::Running {
                    since: SINCE.into()
                }
            );
            assert_eq!(
                job("pool/forge/8"),
                Job::Ended {
                    recorded: true,
                    why: None
                }
            );
        })
    }

    #[test]
    fn a_github_table_names_its_workflow_file() {
        let kind = github(&[("workflow", ".github/workflows/sluice.yml")]);
        assert_eq!(workflow(&kind).unwrap(), "sluice.yml");
        assert!(workflow(&("ssh".into(), Setting::Text("k".into()))).is_err());
        assert_eq!(branch_of("refs/heads/main"), "main");
    }
}
