//! GitHub Actions as a pool: a run no standing host can take
//! (`a-pool-gets-a-run-only-when-no-live-host-has-room`) starts one job of
//! the workflow the policy's pool names, by `workflow_dispatch`, on the
//! runner its system names, with the inputs `sluice.yml` declares and no
//! other, since GitHub refuses a dispatch carrying an input its workflow
//! does not declare. A job is named by its claim in the run's title,
//! `sluice <claim>`, which the workflow sets, so where it stands is read
//! from the workflow's runs and their jobs. The workflow runs no round, so
//! a wake dispatches nothing.

use std::path::{Path, PathBuf};
use std::sync::Arc;

use anyhow::{anyhow, bail, Result};
use serde_json::{json, Value};
use sluice_seams::{Job, Launch, Setting};

use super::app::{App, Bearer, Call, Repo};
use super::workflows;
use crate::profiles::checks::Launcher;
use crate::profiles::pushed_refs::remote_url;

pub struct Actions {
    app: Arc<App>,
    dir: PathBuf,
}

impl Actions {
    /// The pool of the repository holding `dir`, reached as `app`.
    pub fn new(app: Arc<App>, dir: &Path) -> Actions {
        Actions {
            app,
            dir: dir.to_path_buf(),
        }
    }

    fn repo(&self, remote: Option<&str>) -> Result<Repo> {
        let remote = remote.unwrap_or("origin");
        let url = remote_url(&self.dir, remote)?;
        Repo::from_url(&url).ok_or_else(|| anyhow!("{remote} ({url}) is no repository on GitHub"))
    }

    /// The workflow a `github` table names, as the API names it: its file.
    fn workflow(kind: &(String, Setting)) -> Result<String> {
        let path = field(kind, "workflow")?;
        Ok(path.rsplit('/').next().unwrap_or(&path).to_string())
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

/// The inputs a pool's run is dispatched with, each one `sluice.yml`'s
/// `workflow_dispatch` declares, and every input it requires.
fn run_inputs(launch: &Launch) -> Value {
    json!({
        "claim": launch.claim,
        "branch": launch.branch,
        "combination": launch.combination.as_str(),
        "system": launch.system.clone().unwrap_or_default(),
        "runner": launch.runner,
    })
}

impl Launcher for Actions {
    fn launch(&self, launch: &Launch) -> Result<()> {
        let repo = self.repo(launch.remote.as_deref())?;
        let workflow = Actions::workflow(&launch.kind)?;
        let git_ref = field(&launch.signer, "ref").unwrap_or_else(|_| "refs/heads/main".into());
        self.dispatch(&repo, &workflow, branch_of(&git_ref), run_inputs(launch))
    }

    /// The workflow's runs listed, completed ones among them, in one call
    /// conditional on what the host keeps
    /// (`every-forge-read-is-conditional`), the newest bearing `sluice
    /// <claim>` in its title read: queued until its run job starts, running
    /// since that job's own start, and, completed, recorded where its sign
    /// job succeeded. The run job runs the checks holding no identity, and
    /// the sign job signs and records the run's end; each is found by the
    /// name `sluice.yml`'s template gives it, [`workflows::run_job`] and
    /// [`workflows::sign_job`].
    fn job(
        &self,
        kind: &(String, Setting),
        _runners: &std::collections::BTreeMap<String, String>,
        claim: &str,
        remote: Option<&str>,
    ) -> Result<Job> {
        let repo = self.repo(remote)?;
        let workflow = Actions::workflow(kind)?;
        let title = format!("sluice {claim}");
        let path = format!(
            "/repos/{}/{}/actions/workflows/{workflow}/runs?per_page=100",
            repo.owner, repo.name
        );
        let v = self.app.get(&path, Bearer::Repo(&repo))?;
        let Some(run) = v["workflow_runs"].as_array().and_then(|runs| {
            runs.iter()
                .filter(|r| r["display_title"] == title.as_str())
                .max_by_key(|r| r["id"].as_u64().unwrap_or(0))
        }) else {
            return Ok(Job::None);
        };
        let status = run["status"].as_str().unwrap_or_default();
        if matches!(status, "queued" | "waiting" | "pending" | "requested") {
            return Ok(Job::Queued);
        }
        let id = run["id"]
            .as_u64()
            .ok_or_else(|| anyhow!("a run of {workflow} with no id"))?;
        let path = format!(
            "/repos/{}/{}/actions/runs/{id}/jobs?per_page=100",
            repo.owner, repo.name
        );
        let jobs = self.app.get(&path, Bearer::Repo(&repo))?;
        let job = |name: &str| {
            jobs["jobs"]
                .as_array()
                .and_then(|j| j.iter().find(|x| x["name"] == name).cloned())
        };
        if status == "completed" {
            let recorded = job(workflows::sign_job()).is_some_and(|j| j["conclusion"] == "success");
            // A job lost names the workflow run whose log GitHub keeps, which
            // the culprit's session is told past the bound
            // (`a-candidate-with-no-outcome-in-runs-in-a-row-reads-not-passed`).
            let why = run["html_url"].as_str().filter(|_| !recorded).map(|at| {
                format!("{claim}'s job ended with no record of its run; its log is at {at}")
            });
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
        let runners = BTreeMap::from([("macos-arm64".to_string(), "macos-15".to_string())]);
        let workflow = workflows::sluice("0.0.0", &runners, None);
        let declared = declared(&workflow);
        assert!(declared.len() >= 5, "{declared:?}");
        let launch = Launch {
            pool: "forge".into(),
            kind: github(&[("workflow", ".github/workflows/sluice.yml")]),
            signer: github(&[("ref", "refs/heads/main")]),
            runner: "macos-15".into(),
            remote: Some("origin".into()),
            branch: "main".into(),
            candidate: "c3".into(),
            combination: sluice_seams::Rev::new("c0ffee"),
            system: Some("macos-arm64".into()),
            claim: "pool/forge/7".into(),
        };
        let inputs = run_inputs(&launch);
        let sent: std::collections::BTreeSet<&String> =
            inputs.as_object().unwrap().keys().collect();
        let names: std::collections::BTreeSet<&String> = declared.keys().collect();
        assert_eq!(sent, names, "each input sent is declared, and only those");
        for (name, required) in &declared {
            if *required {
                assert_ne!(inputs[name], "", "{name} is required");
            }
        }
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
                    const DECLARED: [&str; 5] =
                        ["claim", "branch", "combination", "system", "runner"];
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
            pool.launch(&Launch {
                pool: "forge".into(),
                kind: kind.clone(),
                signer: github(&[
                    ("workflow", ".github/workflows/sluice.yml"),
                    ("ref", "refs/heads/main"),
                ]),
                runner: "macos-15".into(),
                remote: Some("origin".into()),
                branch: "main".into(),
                candidate: "c3".into(),
                combination: sluice_seams::Rev::new("c0ffee"),
                system: Some("macos-arm64".into()),
                claim: "pool/forge/7".into(),
            })
            .unwrap();
            let sent = api
                .requests()
                .into_iter()
                .find(|r| r.path.ends_with("/dispatches"))
                .unwrap();
            let body: Value = serde_json::from_str(&sent.body).unwrap();
            assert_eq!(body["ref"], "main");
            assert_eq!(body["inputs"]["mode"], Value::Null);
            assert_eq!(body["inputs"]["branch"], "main");
            assert_eq!(body["inputs"]["system"], "macos-arm64");
            assert_eq!(body["inputs"]["runner"], "macos-15");
            assert_eq!(body["inputs"]["claim"], "pool/forge/7");
            assert_eq!(body["inputs"]["combination"], "c0ffee");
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
                        "pool/forge/11's job ended with no record of its run; its log is at \
                         https://github.com/o/r/actions/runs/4"
                            .into()
                    )
                }
            );
            assert_eq!(job("pool/forge/8"), Job::None);
            let sent = api.requests().len();
            pool.wake(&kind, "main", Some("origin")).unwrap();
            assert_eq!(api.requests().len(), sent, "a wake calls nothing");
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
            let version = crate::version::Version::parse("1.2.3").unwrap();
            let mut said = Vec::new();
            let code = crate::init::actions(dir.path(), Some(&version), false, &mut said).unwrap();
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
        assert_eq!(Actions::workflow(&kind).unwrap(), "sluice.yml");
        assert!(Actions::workflow(&("ssh".into(), Setting::Text("k".into()))).is_err());
        assert_eq!(branch_of("refs/heads/main"), "main");
    }
}
