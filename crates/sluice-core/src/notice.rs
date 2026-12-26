//! An outcome's notice, one line, which the round records as its
//! delivery's message and pushes into the submitting session, and which
//! `sluice inbox` prints (`a-notice-goes-to-the-submitting-session-alone`).

use sluice_seams::Decided;

/// Why a submission landed beside the queue with nothing run
/// (`work-no-required-check-reads-lands-beside-the-chain`).
pub const NO_CHECK_READS: &str = "no required check reads its changes";

/// An outcome's notice, one line, the same whether the round pushes it
/// into the submitting session or the session collects it by `sluice
/// inbox`: the submission, its branch and its outcome, and for a failure
/// or a conflict the command that shows the rest. It opens `[sluice]`, so
/// it is never taken for the user's typing.
pub fn notice(id: u64, branch: &str, decided: &Decided) -> String {
    match decided {
        Decided::Landed {
            landed_as,
            beside: false,
            ..
        } => {
            format!(
                "[sluice] #{id} landed on {branch} as {}.",
                landed_as.short()
            )
        }
        Decided::Landed {
            landed_as,
            beside: true,
            ..
        } => {
            format!(
                "[sluice] #{id} landed on {branch} as {} beside the queue: {NO_CHECK_READS}.",
                landed_as.short()
            )
        }
        Decided::Failed {
            failed, timed_out, ..
        } => {
            let what = if *timed_out {
                ": timed out".to_string()
            } else if failed.is_empty() {
                String::new()
            } else {
                format!(": {}", failed.join(", "))
            };
            format!("[sluice] #{id} failed on {branch}{what}. sluice wait {id} shows why.")
        }
        Decided::Conflict { paths, with } => {
            let mut text = format!("[sluice] #{id} conflicts on {branch}");
            if !with.is_empty() {
                let ids: Vec<String> = with.iter().map(|c| format!("#{}", c.id)).collect();
                text.push_str(&format!(" with {}", ids.join(", ")));
            }
            if !paths.is_empty() {
                text.push_str(&format!(" in {}", paths.join(", ")));
            } else if with.is_empty() {
                text.push_str(": it shares no commit with it");
            }
            text.push_str(&format!(". sluice wait {id} shows it."));
            text
        }
        // A landing the forge refused is held, in the forge's words
        // (`a-landing-the-forge-refused-is-held-with-its-words-for-its-submitters`).
        Decided::Refused { words } => format!(
            "[sluice] #{id}'s landing on {branch} was refused by the forge and is held: {words}. \
             Withdraw it or submit again from its place, or the operator pushes it again once \
             the forge takes it."
        ),
        // A hold decides nothing of it and asks no change of its work
        // (`a-key-the-tree-does-not-bear-out-holds-the-branch@96f536086318`).
        Decided::Held { check, file } => format!(
            "[sluice] #{id} waits on {branch}, and nobody is blamed: {check} read {file}, which \
             its combination does not have as {check} read it. It is tested again once a \
             revision of {branch} changes {check}'s inputs. sluice status {branch} shows the hold."
        ),
    }
}

#[cfg(test)]
mod tests {
    use sluice_seams::{Contested, Rev, Submitter};

    use super::*;

    /// Each outcome is one line naming the submission, its branch and its
    /// outcome, a failure and a conflict the command showing the rest.
    #[test]
    fn an_outcomes_notice_is_one_line() {
        let landed = Decided::Landed {
            landed_as: Rev::new("abc1234def"),
            beside: false,
            covered_by: None,
        };
        assert_eq!(
            notice(12, "main", &landed),
            "[sluice] #12 landed on main as abc1234."
        );
        // Landed beside the queue, with no check run.
        let beside = Decided::Landed {
            landed_as: Rev::new("abc1234def"),
            beside: true,
            covered_by: None,
        };
        assert_eq!(
            notice(12, "main", &beside),
            "[sluice] #12 landed on main as abc1234 beside the queue: no required check \
             reads its changes."
        );
        let failed = |timed_out| Decided::Failed {
            failed: vec!["cli:test".into(), "core:test".into()],
            combination: Rev::new("c13"),
            submissions: vec![13],
            timed_out,
            logs: Vec::new(),
        };
        assert_eq!(
            notice(13, "main", &failed(false)),
            "[sluice] #13 failed on main: cli:test, core:test. sluice wait 13 shows why."
        );
        assert_eq!(
            notice(13, "main", &failed(true)),
            "[sluice] #13 failed on main: timed out. sluice wait 13 shows why."
        );
        let from = Submitter {
            agent: "a".into(),
            worktree: "unit/b".into(),
            path: None,
            head: None,
            host: None,
            session: None,
        };
        let conflict = Decided::Conflict {
            paths: vec!["src/lib.rs".into()],
            with: vec![Contested { id: 11, from }],
        };
        assert_eq!(
            notice(14, "main", &conflict),
            "[sluice] #14 conflicts on main with #11 in src/lib.rs. sluice wait 14 shows it."
        );
        let with_the_branch = Decided::Conflict {
            paths: vec!["src/lib.rs".into()],
            with: Vec::new(),
        };
        assert_eq!(
            notice(14, "main", &with_the_branch),
            "[sluice] #14 conflicts on main in src/lib.rs. sluice wait 14 shows it."
        );
    }

    /// satisfies: `a-key-the-tree-does-not-bear-out-holds-the-branch@96f536086318`:
    /// a hold's notice names the submission, the branch, the check and the
    /// file, says that nobody is blamed and what ends the hold.
    #[test]
    fn a_holds_notice_is_one_line() {
        let held = Decided::Held {
            check: "root:format".into(),
            file: "src/lib.rs".into(),
        };
        assert_eq!(held.word(), "held");
        assert_eq!(
            notice(12, "main", &held),
            "[sluice] #12 waits on main, and nobody is blamed: root:format read src/lib.rs, \
             which its combination does not have as root:format read it. It is tested again once \
             a revision of main changes root:format's inputs. sluice status main shows the hold."
        );
    }
}
