//! What the sign build reads at the forge: the default branch, the run's
//! branch and the commit under test, each by the name that the forge gives
//! it. The token that it reads them with goes to those calls of git alone.

use std::collections::BTreeMap;
use std::path::Path;

use anyhow::{anyhow, bail, Context, Result};
use sluice_seams::Rev;

use crate::identity::{ASKED_VAR, PASSWORD_VAR, USERNAME_VAR};
use crate::pool_hand_over::RunInputs;
use crate::programs::Programs;
use crate::retry::{Failed, Judged, Kind, Policy};
use crate::source_pack::git;

/// What a remote says of a call that no later try mends.
const ANSWERED: [&str; 6] = [
    "not found",
    "couldn't find remote ref",
    "Authentication failed",
    "Permission",
    "denied",
    "does not appear to be a git repository",
];

/// The tips that the forge has.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Held {
    /// The default branch's newest commit.
    pub default: Rev,
    /// The newest commit of the run's branch.
    pub branch: Rev,
}

/// A repository of the forge, and what reads it.
pub struct Forge<'a> {
    pub programs: &'a Programs,
    pub retries: &'a Policy,
    pub url: &'a str,
    /// The token that reads it, with the `sluice` program that gives it to
    /// git; none for a repository that asks for none.
    pub token: Option<(&'a str, &'a Path)>,
}

impl Forge<'_> {
    /// `args` of git in `dir`, which ask the remote.
    fn ask(&self, dir: &Path, args: &[&str], input: &[u8]) -> Result<Vec<u8>> {
        let what = format!("git {}", args.first().copied().unwrap_or_default());
        let once = || -> Result<Vec<u8>, Failed<anyhow::Error>> {
            let mut command = self.programs.git();
            command.arg("--git-dir").arg(dir);
            // No helper but this one, whatever the image holds, and no wait for
            // a connection that gives nothing.
            for config in [
                "credential.helper=",
                "http.lowSpeedLimit=1000",
                "http.lowSpeedTime=60",
            ] {
                command.args(["-c", config]);
            }
            // The files asked for by their ids follow from no commit that is
            // here already.
            if !input.is_empty() {
                command.args(["-c", "fetch.negotiationAlgorithm=noop"]);
            }
            command
                .env("GIT_CONFIG_NOSYSTEM", "1")
                .env("GIT_CONFIG_GLOBAL", "/dev/null")
                .env("GIT_TERMINAL_PROMPT", "0")
                .env_remove(ASKED_VAR);
            if let Some((token, sluice)) = self.token {
                let program = sluice.display().to_string().replace('\'', "'\\''");
                command
                    .arg("-c")
                    .arg(format!("credential.helper=!'{program}' credential"))
                    .env(USERNAME_VAR, "x-access-token")
                    .env(PASSWORD_VAR, token);
            }
            command.args(args);
            let ended = self.programs.output_with(&what, command, input.to_vec());
            let ended = ended.map_err(|e| Failed::new(Judged::Answered, anyhow!("{what}: {e}")))?;
            if ended.status.success() {
                return Ok(ended.stdout);
            }
            let said = String::from_utf8_lossy(&ended.stderr);
            let judged = match ANSWERED.iter().any(|a| said.contains(a)) {
                true => Judged::Answered,
                false => Judged::Unknown,
            };
            Err(Failed::new(judged, anyhow!("{what}: {}", said.trim())))
        };
        let read = self.retries.run(Kind::Read, |_| once());
        read.map_err(|stopped| stopped.into_error())
    }

    /// Make the new repository `into` with what `run` needs, and answer the
    /// tips of the forge. Refused where the forge does not hold the commit
    /// under test for this run: at its combination's own ref, or, where the
    /// run names no combination, in its branch. A pull request's head is at
    /// neither. The histories come with no file of theirs, and then each file
    /// of the three commits that the build reads.
    pub fn fetch(&self, run: &RunInputs, into: &Path) -> Result<Held> {
        let local = |args: &[&str]| git(self.programs, into, args, b"");
        local(&["init", "-q", "--bare"]).context("making the build's repository")?;
        local(&["config", "remote.origin.url", self.url])?;
        let branch = format!("refs/heads/{}", run.branch);
        let combination = run
            .combination
            .as_ref()
            .map(|id| format!("refs/sluice/combinations/{}/{id}", run.branch));
        let mut args = vec!["ls-remote", "--symref", "origin", "HEAD", &branch];
        args.extend(combination.as_deref());
        let listed = String::from_utf8(self.ask(into, &args, b"")?)?;
        let refs: BTreeMap<&str, &str> = listed
            .lines()
            .filter_map(|line| line.split_once('\t'))
            .map(|(at, name)| match at.strip_prefix("ref: ") {
                Some(at) => ("default", at),
                None => (name, at),
            })
            .collect();
        let default = *refs
            .get("default")
            .context("the forge names no default branch")?;
        if !refs.contains_key(branch.as_str()) {
            bail!("the forge has no branch {}", run.branch);
        }
        if let Some(name) = &combination {
            match refs.get(name.as_str()) {
                Some(at) if *at == run.revision.as_str() => {}
                Some(at) => bail!("the forge has {at} at {name}, not {}", run.revision),
                None => bail!("the forge has nothing at {name}"),
            }
        }

        let (own_default, own_branch) = ("refs/sluice-build/default", "refs/sluice-build/branch");
        let mut wanted = vec![
            format!("+{default}:{own_default}"),
            format!("+{branch}:{own_branch}"),
        ];
        wanted.extend(
            combination
                .iter()
                .map(|name| format!("+{name}:refs/sluice-build/combination")),
        );
        let mut args = vec!["fetch", "-q", "--no-tags", "--filter=blob:none", "origin"];
        args.extend(wanted.iter().map(String::as_str));
        self.ask(into, &args, b"")
            .context("fetching the run's commits")?;
        let at = |name: &str| -> Result<Rev> {
            let commit = format!("{name}^{{commit}}");
            let id = local(&["rev-parse", "--verify", "--end-of-options", &commit])?;
            Ok(Rev::new(String::from_utf8(id)?.trim_end()))
        };
        let held = Held {
            default: at(own_default)?,
            branch: at(own_branch)?,
        };
        if combination.is_none() {
            let revision = run.revision.as_str();
            let within = ["merge-base", "--is-ancestor", revision, own_branch];
            local(&within)
                .map_err(|_| anyhow!("the forge's {} does not hold {revision}", run.branch))?;
        }
        // The base is refused by its own words where the forge lacks it.
        let base = format!("{}^{{commit}}", run.base);
        local(&["cat-file", "-e", &base]).map_err(|_| {
            anyhow!(
                "the forge's {} does not hold the base {}",
                run.branch,
                run.base
            )
        })?;

        let read = [&held.default, &run.base, &run.revision];
        let read: String = read.iter().map(|rev| format!("{rev}\n")).collect();
        let listing = [
            "rev-list",
            "--objects",
            "--no-walk",
            "--missing=print",
            "--stdin",
        ];
        let listed = git(self.programs, into, &listing, read.as_bytes())?;
        let lacked: String = String::from_utf8_lossy(&listed)
            .lines()
            .filter_map(|line| line.strip_prefix('?'))
            .map(|id| format!("{id}\n"))
            .collect();
        if !lacked.is_empty() {
            let files = [
                "fetch",
                "-q",
                "--no-tags",
                "--no-write-fetch-head",
                "--filter=blob:none",
                "--stdin",
                "origin",
            ];
            self.ask(into, &files, lacked.as_bytes())
                .context("fetching the files of the run's commits")?;
        }
        local(&["symbolic-ref", "HEAD", default])?;
        local(&["update-ref", default, held.default.as_str()])?;
        Ok(held)
    }
}
