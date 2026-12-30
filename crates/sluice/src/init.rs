//! `sluice init actions`: the pool on GitHub Actions set up in a working
//! copy: both workflows written, the signer and the pool appended to the
//! policy where it names no pool on GitHub, and what to set on GitHub said.
//! It writes files and nothing else; they land as any change does.
//!
//! The workflows it writes name sluice's own action, whose release names the
//! sluice it installs, so a sluice of any version writes them
//! (`sluice-runs-in-a-workflow-by-its-own-action`).

use std::collections::BTreeMap;
use std::io::Write;
use std::path::Path;

use anyhow::{Context, Result};
use sluice_core::policy::POLICY_PATH;

use crate::own_steps::{Carry, Reading};
use crate::profiles::github::workflows::{self, Pool};
use crate::FAILED;

/// The file at a repository's root that pins its tools with proto: where
/// it stands, the pool `sluice init actions` appends names `setup = ["proto"]`
/// (`a-pool-names-the-setup-of-its-machines`).
const PROTOTOOLS: &str = ".prototools";

/// The tables `sluice init actions` appends for the `github` signer and
/// pool to a policy that names no pool on GitHub: the signer's workflow at
/// `git_ref`, the pool's `runners`, `setup = ["proto"]` where the repository's
/// root holds `.prototools` (`pinned`), and, where the policy names no
/// `systems`, a `linux-x64` system with them, since a run's result is its
/// system's (`a-result-belongs-to-its-key-and-its-system`).
fn appended(
    runners: &BTreeMap<String, String>,
    systems: bool,
    git_ref: &str,
    pinned: bool,
) -> String {
    let workflow = format!("{}/{}", workflows::DIR, workflows::SLUICE);
    let mut text = String::new();
    if !systems {
        text.push_str("\n[systems]\nlinux-x64 = { os = \"linux\", arch = \"x86_64\" }\n");
    }
    let listed: Vec<String> = runners
        .iter()
        .map(|(s, r)| format!("{s} = \"{r}\""))
        .collect();
    text.push_str(&format!(
        "\n[signers.github]\ngithub = {{ workflow = \"{workflow}\", ref = \"{git_ref}\" }}\n\
         \n[pools.github]\ngithub = {{ workflow = \"{workflow}\" }}\nsigner = \"github\"\n\
         runners = {{ {} }}\n",
        listed.join(", ")
    ));
    if pinned {
        text.push_str("setup = [\"proto\"]\n");
    }
    text
}

/// The ref the signer's workflow runs from: the remote's default branch as
/// the working copy holds it, else `main`'s, never the branch the working
/// copy has checked out, which may be a feature branch's.
///
/// Read with gix in `sluice host`, with no git
/// (`a-setup-command-runs-in-sluice-host-with-the-callers-token-and-aws-profile`,
/// `sluice-host-reads-git-in-process-and-starts-git-only-to-reach-a-remote-or-change-the-repository`).
fn signer_ref(dir: &Path) -> String {
    let named = crate::profiles::git_read::open(dir).ok().and_then(|repo| {
        let found = repo.try_find_reference("refs/remotes/origin/HEAD").ok()??;
        match found.target() {
            gix::refs::TargetRef::Symbolic(name) => Some(name.as_bstr().to_string()),
            gix::refs::TargetRef::Object(_) => None,
        }
    });
    match named
        .as_deref()
        .and_then(|n| n.strip_prefix("refs/remotes/origin/"))
    {
        Some(b) => format!("refs/heads/{b}"),
        None => "refs/heads/main".into(),
    }
}

/// `sluice init actions` in the working copy at `dir`, from a sluice of
/// any version: the workflows name sluice's action and no release of
/// sluice's.
pub fn actions(dir: &Path, force: bool, out: &mut dyn Write) -> Result<i32> {
    let policy_path = dir.join(POLICY_PATH);
    let policy = std::fs::read_to_string(&policy_path).with_context(|| {
        format!(
            "{} holds no policy; sluice init actions adds the pool to one",
            policy_path.display()
        )
    })?;
    let git_ref = signer_ref(dir);
    let pinned = dir.join(PROTOTOOLS).is_file();
    let pool = workflows::pool_of(&policy)?;
    let files = pool.files();
    let mut left = false;
    let at = dir.join(workflows::DIR);
    std::fs::create_dir_all(&at).with_context(|| format!("making {}", at.display()))?;
    for (name, wants) in &files {
        let path = at.join(name);
        let shown = format!("{}/{name}", workflows::DIR);
        // The repository's own steps are its own; a line of them that leaves
        // the run job's steps is left, `--force` or not, since carrying them would carry it, and
        // the job that signs runs none of the repository's code
        // (`a-launched-run-runs-in-one-job-and-is-signed-in-another`).
        let had = match std::fs::read_to_string(&path) {
            Ok(had) => had,
            Err(_) => {
                std::fs::write(&path, wants).with_context(|| format!("writing {shown}"))?;
                writeln!(out, "{shown}: written")?;
                continue;
            }
        };
        let written = match workflows::read(&had, wants)? {
            reading @ Reading::AsWritten { .. } => {
                writeln!(
                    out,
                    "{shown}: as sluice writes it{}",
                    workflows::holds(&reading)
                )?;
                continue;
            }
            Reading::Leaves(l) => Carry::Leaves(l),
            Reading::Differs(d) if !force => {
                writeln!(out, "{shown}: left as it is; {d}; --force writes it")?;
                left = true;
                continue;
            }
            Reading::Differs(_) => workflows::carry(&had, wants)?,
        };
        match written {
            Carry::Leaves(l) => {
                writeln!(
                    out,
                    "{shown}: left as it is; {l} leaves the run job's steps, where the \
                     repository's own steps go; move it between the run job's `# sluice:` lines"
                )?;
                left = true;
            }
            Carry::Carried { text, dropped } => {
                std::fs::write(&path, &text).with_context(|| format!("writing {shown}"))?;
                writeln!(
                    out,
                    "{shown}: written{}",
                    workflows::holds(&workflows::read(&text, wants)?)
                )?;
                if let Some((job, rights)) = workflows::lost_rights(&had, wants) {
                    writeln!(
                        out,
                        "{shown}: the token of the job {job} had {}, and has not now; take \
                         out each step of your own that writes with it, and name a push of \
                         the checks' files in the policy, under [cache]",
                        rights.join(" and ")
                    )?;
                }
                for job in dropped {
                    writeln!(
                        out,
                        "{shown}: the repository's own steps of the job {job}, which sluice \
                         no longer writes, are not carried"
                    )?;
                }
            }
        }
    }
    match pool {
        Pool::Named { name, setup, .. } => {
            writeln!(out, "{POLICY_PATH}: names its pool on GitHub already")?;
            if pinned && !setup {
                writeln!(
                    out,
                    "{POLICY_PATH}: [pools.{name}] names no setup, so its checks run in the \
                     job's own environment until it names setup = [\"proto\"], for the tools \
                     {PROTOTOOLS} pins"
                )?;
            }
        }
        Pool::Unnamed {
            runners,
            systems,
            unhosted,
        } => {
            let text = appended(&runners, systems, &git_ref, pinned);
            let mut file = std::fs::OpenOptions::new()
                .append(true)
                .open(&policy_path)
                .with_context(|| format!("appending to {POLICY_PATH}"))?;
            if !policy.ends_with('\n') {
                file.write_all(b"\n")?;
            }
            file.write_all(text.as_bytes())?;
            let appended = match systems {
                true => "[signers.github] and [pools.github]",
                false => "[systems], naming linux-x64, [signers.github] and [pools.github]",
            };
            writeln!(
                out,
                "{POLICY_PATH}: {appended} appended; a branch's `systems` names the systems \
                 its runs need, and `trust` names github"
            )?;
            if pinned {
                writeln!(
                    out,
                    "{POLICY_PATH}: [pools.github] names setup = [\"proto\"], for the tools \
                     {PROTOTOOLS} pins"
                )?;
            }
            for system in unhosted {
                writeln!(
                    out,
                    "{POLICY_PATH}: GitHub hosts no runner for {system}; name one for it in \
                     [pools.github] runners to run it on the pool"
                )?;
            }
        }
    }
    let branch = git_ref.strip_prefix("refs/heads/").unwrap_or(&git_ref);
    writeln!(out, "\nThen, on GitHub:")?;
    writeln!(
        out,
        "  - give sluice's app the permission to run workflows: Actions, read and write"
    )?;
    writeln!(
        out,
        "  - land these files on {branch}, where the workflow runs from"
    )?;
    Ok(if left { FAILED } else { 0 })
}
