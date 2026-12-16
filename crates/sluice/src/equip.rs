//! `sluice equip`: the worktree it runs in, equipped for a branch's
//! runner as sluice equips every checkout before it runs anything there,
//! through the setup, and through `cargo fetch` where the policy holds the
//! branch's runs from the network
//! (`every-working-copy-is-equipped-by-one-sequence@690712ac387f`).
//! It holds nothing: no ports, no record of the worktree, no part of the
//! host's bound, and nothing of its own once it answers. The steps are
//! the check profile's, named as it runs them, so this command names no
//! task runner of its own.

use std::io::Write;
use std::path::Path;

use anyhow::Result;
use sluice_core::equip::{EquipRefusal, Equipment};
use sluice_core::Sluice;
use sluice_seams::Rev;

use crate::exec::Host;
use crate::profiles::fetches::CopyAge;
use crate::told::{self, Kind};
use crate::{Pushers, CONFLICT, FAILED, LANDED};

pub struct Equip<'a> {
    pub branch: String,
    /// The revision whose policy equips it; the branch's current one where
    /// none is named.
    pub at: Option<String>,
    pub json: bool,
    pub host: &'a dyn Host,
    /// Where each branch lives: the remote whose copy it is read from, and
    /// what to say when it cannot be read.
    pub pushers: &'a dyn Pushers,
}

impl Equip<'_> {
    pub fn run(&self, s: &Sluice<'_>, out: &mut dyn Write) -> Result<i32> {
        let json = self.json;
        let refuse = |out: &mut dyn Write, text: &str, next: &[String]| -> Result<i32> {
            told::tell(out, json, Kind::Refused, text, next)?;
            Ok(CONFLICT)
        };
        let Some(working_copy) = self.host.working_copy(".")? else {
            let folder = crate::caller::folder()
                .map(|d| d.display().to_string())
                .unwrap_or_else(|_| ".".into());
            return refuse(out, &format!("refused: {folder} is in no worktree"), &[]);
        };
        let at = match &self.at {
            None => None,
            Some(name) => match self.host.revision(name)? {
                Some(full) => Some(Rev::new(full)),
                None => {
                    return refuse(out, &format!("refused: {name} names no revision here"), &[]);
                }
            },
        };
        let overview = ["sluice overview".to_string()];
        let equipment = match s.equip(&self.branch, at.as_ref(), Path::new(&working_copy))? {
            Ok(e) => e,
            Err(EquipRefusal::NoBranch) => {
                return refuse(
                    out,
                    &crate::exec::not_held(self.host, self.pushers, &self.branch)?,
                    &overview,
                );
            }
            Err(EquipRefusal::NoPolicy(rev)) => {
                let text = format!("refused: no .config/sluice.toml at {}", rev.short());
                return refuse(out, &text, &[]);
            }
            Err(EquipRefusal::NotManaged(rev)) => {
                let text = format!(
                    "refused: no [branches] table in .config/sluice.toml at {} names {}",
                    rev.short(),
                    self.branch
                );
                return refuse(out, &text, &overview);
            }
        };
        // A branch read with no `--at` was read from this host's copy of
        // its remote, with nothing fetched: said with how old the copy is
        // (`sluice-host-alone-fetches-and-only-when-an-act-asks@34b95f7bcec1`,
        // item 2). `--at` reads nothing of the branch.
        let copy = match at {
            Some(_) => None,
            None => crate::exec::copy_of(self.host, self.pushers, &self.branch)?,
        };
        match json {
            true => writeln!(
                out,
                "{}",
                crate::json::line(&document(&equipment, copy.as_ref()))
            )?,
            false => write_text(&equipment, copy.as_ref(), &working_copy, out)?,
        }
        Ok(match equipment.equipped.failed() {
            Some(_) => FAILED,
            None => LANDED,
        })
    }
}

/// `--json`'s document: the branch, the revision whose policy was read,
/// this host's copy it was read from, `null` where none was, and each
/// step as it ran.
fn document(e: &Equipment, copy: Option<&CopyAge>) -> serde_json::Value {
    serde_json::json!({
        "branch": e.branch,
        "revision": e.revision,
        "copy": copy,
        "steps": e.equipped.steps,
    })
}

/// For a person: what is equipped, the copy of the branch it was read
/// from, then each step and its outcome, a failed step's words beneath
/// it.
fn write_text(
    e: &Equipment,
    copy: Option<&CopyAge>,
    working_copy: &str,
    out: &mut dyn Write,
) -> Result<()> {
    writeln!(
        out,
        "equipping {working_copy} for {} at {}",
        e.branch,
        e.revision.short()
    )?;
    if let Some(copy) = copy {
        writeln!(
            out,
            "{}",
            crate::exec::copy_line(&e.branch, &e.revision, copy)
        )?;
    }
    if e.equipped.steps.is_empty() {
        writeln!(
            out,
            "nothing to equip: {}'s policy names no toolchain, and its runner nothing to set up",
            e.branch
        )?;
    }
    for step in &e.equipped.steps {
        let outcome = if step.passed { "passed" } else { "failed" };
        writeln!(out, "{}: {outcome}", step.step)?;
        if !step.passed {
            for line in step.words.lines() {
                writeln!(out, "  {line}")?;
            }
        }
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;
    use sluice_fakes::Fakes;
    use sluice_seams::{RunHandle, TaskProgress};
    use std::any::Any;
    use std::path::PathBuf;

    /// A host as equip asks it: the worktree a folder is in, `None` where
    /// it is in none, and the revisions it holds, by name. Nothing else
    /// of it is asked.
    struct Here {
        working_copy: Option<String>,
        revisions: Vec<(&'static str, String)>,
    }

    impl Host for Here {
        fn reserved(&self) -> usize {
            unreachable!("equip asks no reserve")
        }
        fn programs(&self) -> Result<crate::programs::Programs> {
            unreachable!("equip asks no programs of the host")
        }
        fn host_process(&self) -> &dyn crate::host_process::HostProcess {
            unreachable!("equip asks no host process")
        }
        fn worktree(&self, _: &str) -> Result<String> {
            unreachable!("equip asks the working copy")
        }
        fn working_copy(&self, _: &str) -> Result<Option<String>> {
            Ok(self.working_copy.clone())
        }
        fn lock_sessions(&self) -> Result<Box<dyn Any>> {
            unreachable!("equip runs no session")
        }
        fn begin_session(&self, _: &dyn Any, _: &crate::sessions::SessionRun) -> Result<()> {
            unreachable!("equip runs no session")
        }
        fn end_session(&self, _: &str) -> Result<()> {
            unreachable!("equip runs no session")
        }
        fn session_tasks(&self, _: &str, _: &[TaskProgress]) -> Result<()> {
            unreachable!("equip runs no session")
        }
        fn run_dir(&self, _: &RunHandle) -> Option<PathBuf> {
            unreachable!("equip starts no run")
        }
        fn end_run(&self, _: &RunHandle) -> Result<()> {
            unreachable!("equip starts no run")
        }
        fn revision(&self, rev: &str) -> Result<Option<String>> {
            Ok(self
                .revisions
                .iter()
                .find(|(name, _)| *name == rev)
                .map(|(_, full)| full.clone()))
        }
        fn name(&self) -> String {
            unreachable!("equip records nothing")
        }
        fn repository(&self) -> Result<String> {
            unreachable!("equip reads no repository")
        }
        fn repository_gone(&self, _: &str) -> bool {
            unreachable!("equip watches nothing")
        }
        fn tips(&self) -> Result<Vec<Rev>> {
            unreachable!("equip reads no tips")
        }
        fn holds_policy(&self, _: &[Rev]) -> Result<bool> {
            unreachable!("equip reads no tips")
        }
        fn default_branch(&self) -> Result<Option<sluice_core::overview::OrderFrom>> {
            unreachable!("equip orders nothing")
        }
    }

    /// `sluice equip main` with `at` and `json` on `host`, over the fakes
    /// of a repository whose `main` holds a policy naming a toolchain: its
    /// exit and what it said.
    fn equip(f: &Fakes, host: &Here, at: Option<&str>, json: bool) -> (i32, String) {
        let s = Sluice::new(f.seams(), &f.clock);
        let mut out = Vec::new();
        let code = Equip {
            branch: "main".into(),
            at: at.map(String::from),
            json,
            host,
            pushers: &(),
        }
        .run(&s, &mut out)
        .unwrap();
        (code, String::from_utf8(out).unwrap())
    }

    fn fakes() -> Fakes {
        let f = Fakes::new();
        f.world.init(
            "main",
            &[(
                ".config/sluice.toml",
                "[tests]\ntoolchain = \"devenv print-dev-env\"\n\n[branches.main]\n",
            )],
        );
        f
    }

    /// The command: a revision that is no commit here is refused,
    /// exiting 2, and nothing is equipped.
    #[test]
    fn equip_refuses_a_revision_it_cannot_read() {
        let f = fakes();
        let host = Here {
            working_copy: Some("/w/a".into()),
            revisions: Vec::new(),
        };
        let (code, out) = equip(&f, &host, Some("nosuch"), false);
        assert_eq!(code, CONFLICT, "{out}");
        assert_eq!(out, "refused: nosuch names no revision here\n");
        assert!(f.tests.equips().is_empty());
    }

    /// The command: run in a folder that is in no worktree, a
    /// repository's bare git directory among them, `sluice equip` refuses
    /// the folder it was run in, with no steps, exiting 2, and nothing is
    /// equipped.
    #[test]
    fn equip_refuses_a_folder_in_no_worktree() {
        let f = fakes();
        let host = Here {
            working_copy: None,
            revisions: Vec::new(),
        };
        let (code, out) = equip(&f, &host, None, true);
        assert_eq!(code, CONFLICT, "{out}");
        let doc: serde_json::Value = serde_json::from_str(&out).unwrap();
        assert_eq!(doc["error"]["kind"], "refused", "{doc}");
        assert_eq!(
            doc["error"]["message"],
            format!(
                "{} is in no worktree",
                crate::caller::folder().unwrap().display()
            ),
            "{doc}"
        );
        assert!(doc.get("steps").is_none(), "{doc}");
        assert!(f.tests.equips().is_empty());
    }

    /// The command: the working copy equipped is the top of the
    /// worktree the folder is in, which the host gives, wherever below it
    /// the command was run; it is named first, and handed to the equip.
    #[test]
    fn equip_equips_the_top_of_the_worktree() {
        let f = fakes();
        let tip = f.world.tip("main");
        let host = Here {
            working_copy: Some("/w/a".into()),
            revisions: Vec::new(),
        };
        let (code, out) = equip(&f, &host, None, false);
        assert_eq!(code, crate::LANDED, "{out}");
        assert_eq!(
            out.lines().next(),
            Some(format!("equipping /w/a for main at {}", tip.short()).as_str())
        );
        let equips = f.tests.equips();
        assert_eq!(equips.len(), 1, "{equips:?}");
        assert_eq!(equips[0].working_copy, std::path::Path::new("/w/a"));
    }
}
