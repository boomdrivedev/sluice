//! The Claude Code guard's judgment of a Bash call, made in `sluice host`
//! (the change `sluices-clients-reach-sluice-host-alone`, design "The
//! Claude Code guard asks sluice host through `sluice guard`";
//! `the-guards-judgment-runs-in-sluice-host`): a push, a merge, a ref
//! update or a pull request's merge onto a branch sluice protects is
//! refused, naming `sluice submit` instead (rule core.4). sluice's own git
//! hook refuses a local update already; the guard says why before git
//! does, and covers a push to the remote and `gh pr merge`, which the git
//! hook never sees. Anything it cannot read is let through: the git hook
//! and the forge's ruleset still stand.
//!
//! Nothing of the command is run or evaluated: it is split into segments
//! on `;`, `&&`, `||` and `|`, each segment into words on whitespace, and
//! read as words.

use std::path::{Path, PathBuf};

use sluice_core::policy::Policy;

use crate::profiles::git_read;

/// What a Bash call would move, as the guard reads it.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Destination {
    /// The branch `branch`, of the repository holding `folder`.
    Branch { folder: PathBuf, branch: String },
    /// The branch checked out in `folder`.
    CheckedOut { folder: PathBuf },
    /// Every branch, as `git push --all` pushes them.
    Every { folder: PathBuf },
    /// The base of the pull request `number`, or of the one of the branch
    /// checked out in `folder` where it names none, as `gh pr merge`
    /// merges it.
    PullRequest {
        folder: PathBuf,
        number: Option<String>,
    },
}

/// Each destination of `command`, run in `cwd`, in the order the command
/// names them; `home` is the user's folder a `cd ~` goes to.
pub fn destinations(command: &str, cwd: &Path, home: Option<&Path>) -> Vec<Destination> {
    let mut dir = cwd.to_path_buf();
    let mut found = Vec::new();
    for segment in segments(command) {
        let words: Vec<String> = segment.split_whitespace().map(unquote).collect();
        let raw: Vec<&str> = segment.split_whitespace().collect();
        // Leading `VAR=value` assignments.
        let mut i = raw.iter().take_while(|w| is_assignment(w)).count();
        let Some(program) = words.get(i).cloned() else {
            continue;
        };
        i += 1;
        let mut here = dir.clone();
        match program.as_str() {
            "cd" => {
                if let Some(to) = words.get(i) {
                    dir = match (to.strip_prefix('~'), home) {
                        _ if to.starts_with('/') => PathBuf::from(to),
                        (Some(rest), Some(home)) => {
                            PathBuf::from(format!("{}{rest}", home.display()))
                        }
                        _ => dir.join(to),
                    };
                }
            }
            "gh" => {
                if words.get(i).map(String::as_str) != Some("pr")
                    || words.get(i + 1).map(String::as_str) != Some("merge")
                {
                    continue;
                }
                let mut number = None;
                let mut j = i + 2;
                while let Some(a) = words.get(j) {
                    match a.as_str() {
                        "-R"
                        | "--repo"
                        | "-b"
                        | "--body"
                        | "-t"
                        | "--subject"
                        | "-F"
                        | "--body-file"
                        | "-A"
                        | "--author-email"
                        | "--match-head-commit" => j += 1,
                        a if a.starts_with('-') => {}
                        a => {
                            number.get_or_insert_with(|| a.to_string());
                        }
                    }
                    j += 1;
                }
                found.push(Destination::PullRequest {
                    folder: here,
                    number,
                });
            }
            "git" => {
                // git's own options before the subcommand.
                while let Some(a) = words.get(i) {
                    match a.as_str() {
                        "-C" => {
                            let to = words.get(i + 1).cloned().unwrap_or_default();
                            here = match to.starts_with('/') {
                                true => PathBuf::from(to),
                                false => dir.join(to),
                            };
                            i += 2;
                        }
                        "-c" | "--git-dir" | "--work-tree" | "--namespace" => i += 2,
                        a if a.starts_with('-') => i += 1,
                        _ => break,
                    }
                }
                let Some(sub) = words.get(i) else {
                    continue;
                };
                let rest = &words[(i + 1).min(words.len())..];
                found.extend(git(sub, rest, &here));
            }
            _ => {}
        }
    }
    found
}

/// What a git subcommand `sub`, with the words after it `rest`, run in
/// `here`, would move.
fn git(sub: &str, rest: &[String], here: &Path) -> Vec<Destination> {
    let folder = here.to_path_buf();
    match sub {
        "push" => {
            let mut args = Vec::new();
            let mut every = false;
            let mut j = 0;
            while let Some(a) = rest.get(j) {
                match a.as_str() {
                    "--all" | "--mirror" | "--branches" => every = true,
                    "-o" | "--push-option" | "--repo" | "--receive-pack" | "--exec" => j += 1,
                    a if a.starts_with('-') => {}
                    a => args.push(a.to_string()),
                }
                j += 1;
            }
            if every {
                return vec![Destination::Every { folder }];
            }
            // No refspec: the branch checked out goes to its upstream.
            if args.len() <= 1 {
                return vec![Destination::CheckedOut { folder }];
            }
            args[1..]
                .iter()
                .filter_map(|spec| destination(spec, &folder))
                .collect()
        }
        "merge" => {
            let ongoing = rest
                .iter()
                .any(|a| matches!(a.as_str(), "--abort" | "--continue" | "--quit"));
            match ongoing {
                true => Vec::new(),
                false => vec![Destination::CheckedOut { folder }],
            }
        }
        "update-ref" => {
            let mut j = 0;
            while let Some(a) = rest.get(j) {
                match a.as_str() {
                    "--stdin" => break,
                    "-m" => j += 2,
                    a if a.starts_with('-') => j += 1,
                    "HEAD" => return vec![Destination::CheckedOut { folder }],
                    a => {
                        return vec![Destination::Branch {
                            branch: a.strip_prefix("refs/heads/").unwrap_or(a).to_string(),
                            folder,
                        }]
                    }
                }
            }
            Vec::new()
        }
        _ => Vec::new(),
    }
}

/// The branch a refspec's destination names, in `folder`; `None` for a
/// ref that is no branch.
fn destination(spec: &str, folder: &Path) -> Option<Destination> {
    let spec = spec.strip_prefix('+').unwrap_or(spec);
    let dst = spec.split_once(':').map_or(spec, |(_, d)| d);
    if dst == "HEAD" {
        return Some(Destination::CheckedOut {
            folder: folder.to_path_buf(),
        });
    }
    let dst = dst.strip_prefix("refs/heads/").unwrap_or(dst);
    (!dst.starts_with("refs/") && !dst.is_empty()).then(|| Destination::Branch {
        folder: folder.to_path_buf(),
        branch: dst.to_string(),
    })
}

/// `command`'s segments, split on `&&`, `||`, `;` and `|`.
fn segments(command: &str) -> Vec<String> {
    command
        .replace("&&", "\n")
        .replace("||", "\n")
        .replace([';', '|'], "\n")
        .lines()
        .map(str::to_string)
        .collect()
}

/// Whether `word` is a leading `VAR=value` assignment.
fn is_assignment(word: &str) -> bool {
    word.starts_with(|c: char| c.is_ascii_alphabetic() || c == '_') && word.contains('=')
}

/// `word` with one double quote and then one single quote taken off each
/// end.
fn unquote(word: &str) -> String {
    let w = word.strip_prefix('"').unwrap_or(word);
    let w = w.strip_suffix('"').unwrap_or(w);
    let w = w.strip_prefix('\'').unwrap_or(w);
    w.strip_suffix('\'').unwrap_or(w).to_string()
}

/// What the guard reads of the repositories a call names.
pub trait Reads {
    /// The policy committed at the head of the repository holding
    /// `folder`; `None` where there is none, or it cannot be read.
    fn policy(&self, folder: &Path) -> Option<Policy>;
    /// The branch checked out in `folder`.
    fn checked_out(&self, folder: &Path) -> Option<String>;
    /// The base of the open pull request `number` of the repository
    /// holding `folder`, or of the one whose head is the branch checked
    /// out there where `number` is `None`, among those `sluice host` holds.
    fn pull_base(&self, folder: &Path, number: Option<&str>) -> Option<String>;
}

/// Why the guard refuses a call that would move `destinations`, as
/// `reads` reads them: the first destination on a protected branch;
/// `None` for a call it lets through.
pub fn refusal(destinations: &[Destination], reads: &dyn Reads) -> Option<String> {
    destinations.iter().find_map(|d| refused(d, reads))
}

/// Why the guard refuses `destination`, where it does.
fn refused(destination: &Destination, reads: &dyn Reads) -> Option<String> {
    let check = |branch: &str, folder: &Path| {
        let policy = reads.policy(folder)?;
        protects(&policy, branch).then(|| deny(branch))
    };
    match destination {
        Destination::Branch { folder, branch } => check(branch, folder),
        Destination::CheckedOut { folder } => check(&reads.checked_out(folder)?, folder),
        Destination::Every { folder } => {
            let policy = reads.policy(folder)?;
            patterns(&policy).protected.first().map(|p| deny(p))
        }
        Destination::PullRequest { folder, number } => {
            match reads.pull_base(folder, number.as_deref()) {
                Some(base) => check(&base, folder),
                // A request sluice holds none of: refused where the policy
                // takes pull requests at all, since merging one there is
                // sluice's.
                None => {
                    let policy = reads.policy(folder)?;
                    patterns(&policy).pull_requests.first().map(|p| deny(p))
                }
            }
        }
    }
}

/// Whether `policy` protects `branch`: a `[branches]` table gives it its
/// gate (rule core.4).
pub fn protects(policy: &Policy, branch: &str) -> bool {
    policy.table_for(branch).ok().flatten().is_some()
}

/// The patterns a policy names: of every `[branches]` table, and of those
/// that take pull requests, each in order and once.
#[derive(Clone, Debug, Default, PartialEq, Eq, serde::Serialize)]
pub struct Patterns {
    pub protected: Vec<String>,
    pub pull_requests: Vec<String>,
}

/// The patterns `policy` names.
pub fn patterns(policy: &Policy) -> Patterns {
    let sorted = |it: &mut dyn Iterator<Item = String>| -> Vec<String> {
        let set: std::collections::BTreeSet<String> = it.collect();
        set.into_iter().collect()
    };
    Patterns {
        protected: sorted(&mut policy.branches.iter().map(|(p, _)| p.clone())),
        pull_requests: sorted(
            &mut policy
                .branches
                .iter()
                .filter(|(_, r)| r.pull_requests.is_some())
                .map(|(p, _)| p.clone()),
        ),
    }
}

/// The guard's words for a call onto `branch`.
fn deny(branch: &str) -> String {
    format!(
        "sluice protects {branch}: only sluice lands work on it. Submit instead, from your \
         worktree with everything committed: `sluice submit {branch}` (or `wt submit \
         {branch}` under worktrunk). See the using-sluice skill."
    )
}

/// The policy committed at the head of the repository holding `folder`,
/// read with gix; `None` where there is none or it cannot be read.
pub fn policy_at_head(folder: &Path) -> Option<Policy> {
    let repo = git_read::open(folder).ok()?;
    let tree = repo.head_commit().ok()?.tree().ok()?;
    let entry = tree
        .lookup_entry_by_path(sluice_core::policy::POLICY_PATH)
        .ok()??;
    let blob = entry.object().ok()?;
    let text = std::str::from_utf8(&blob.data).ok()?;
    Policy::parse(text).ok()
}

/// The reads of a host whose forge state is `forge`, the pull requests it
/// holds among them.
pub struct HostReads {
    pub forge: crate::profiles::github::kept::Kept,
}

impl Reads for HostReads {
    fn policy(&self, folder: &Path) -> Option<Policy> {
        policy_at_head(folder)
    }

    fn checked_out(&self, folder: &Path) -> Option<String> {
        let repo = git_read::open(folder).ok()?;
        git_read::seen(&repo, folder).ok()?.branch
    }

    fn pull_base(&self, folder: &Path, number: Option<&str>) -> Option<String> {
        let repo = git_read::open(folder).ok()?;
        let seen = git_read::seen(&repo, folder).ok()?;
        let policy = self.policy(folder)?;
        // The repository on GitHub that a pull request table's remote
        // names.
        let remote = policy
            .branches
            .iter()
            .filter(|(_, r)| r.pull_requests.is_some())
            .find_map(|(_, r)| r.remote.clone())
            .unwrap_or_else(|| "origin".into());
        let url = repo
            .config_snapshot()
            .string(format!("remote.{remote}.url").as_str())?
            .to_string();
        let on = sluice_forge::Repo::from_url(&url)?;
        let held = self.forge.held_requests(&on);
        match number {
            Some(n) => {
                let n: u64 = n.trim_start_matches('#').parse().ok()?;
                held.into_iter().find(|h| h.number == n).map(|h| h.base)
            }
            None => held
                .into_iter()
                .find(|h| {
                    h.from
                        .as_deref()
                        .is_some_and(|f| Some(f) == seen.branch.as_deref())
                        || Some(h.head.as_str()) == seen.head.as_deref()
                })
                .map(|h| h.base),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::collections::BTreeMap;

    /// The policy of `plugins/sluice/tests/hooks.sh`: `feature/*`, and
    /// `main` on `origin`, which takes pull requests.
    const POLICY: &str = "[tests]\nrunner = \"command\"\ncommand = \"true\"\n\n\
        [branches.\"feature/*\"]\nparallel = 2\n\n\
        [branches.main] # the trunk\nremote = \"origin\"\n\n\
        [branches.main.pull_requests]\nreviews = 0\n";

    /// The repositories of the plugin's test: `/repo`, its worktree
    /// `/wt` on `unit/x`, and `/plain`, which has no policy; a pull
    /// request's base where the test gives one.
    struct Given {
        base: Option<&'static str>,
    }

    impl Reads for Given {
        fn policy(&self, folder: &Path) -> Option<Policy> {
            (!folder.starts_with("/plain")).then(|| Policy::parse(POLICY).unwrap())
        }

        fn checked_out(&self, folder: &Path) -> Option<String> {
            let on: BTreeMap<&str, &str> =
                [("/repo", "main"), ("/wt", "unit/x"), ("/plain", "main")].into();
            on.get(folder.to_str()?).map(|b| b.to_string())
        }

        fn pull_base(&self, _: &Path, _: Option<&str>) -> Option<String> {
            self.base.map(str::to_string)
        }
    }

    fn judged(dir: &str, command: &str, base: Option<&'static str>) -> Option<String> {
        let found = destinations(command, Path::new(dir), Some(Path::new("/home")));
        refusal(&found, &Given { base })
    }

    /// Each case of the plugin's test of its guard (the change
    /// `sluices-clients-reach-sluice-host-alone`, design "The Claude Code
    /// guard asks sluice host through `sluice guard`"): a push, a merge, a
    /// ref update or a pull request's merge onto a protected branch is
    /// refused, naming the branch and `sluice submit`; every other call is
    /// let through.
    #[test]
    fn the_guard_refuses_what_moves_a_protected_branch() {
        let denies = [
            ("/wt", "git push origin HEAD:main", None, "main"),
            ("/wt", "git push origin main", None, "main"),
            (
                "/wt",
                "git push -f origin unit/x:refs/heads/main",
                None,
                "main",
            ),
            ("/wt", "git push origin unit/x:feature/y", None, "feature/y"),
            ("/wt", "git push --all origin", None, "feature/*"),
            ("/wt", "git -C /repo merge unit/x", None, "main"),
            ("/wt", "cd /repo && git merge --no-ff unit/x", None, "main"),
            ("/wt", "git update-ref refs/heads/main HEAD", None, "main"),
            ("/wt", "git status; git push origin HEAD:main", None, "main"),
            ("/wt", "gh pr merge 5 --merge", Some("main"), "main"),
            ("/wt", "gh pr merge 5", None, "main"),
        ];
        for (dir, command, base, branch) in denies {
            let why =
                judged(dir, command, base).unwrap_or_else(|| panic!("let through: {command}"));
            assert!(
                why.starts_with(&format!("sluice protects {branch}: "))
                    && why.contains(&format!("`sluice submit {branch}`")),
                "{command}: {why}"
            );
        }
        let allows = [
            ("/wt", "sluice status --all", None),
            ("/wt", "sluice exec main -- cargo test", None),
            ("/wt", "git push origin unit/x", None),
            ("/wt", "git push -u origin HEAD", None),
            ("/wt", "git push", None),
            ("/wt", "git merge main", None),
            ("/repo", "git merge --abort", None),
            ("/wt", "git update-ref refs/heads/unit/x HEAD", None),
            ("/wt", "gh pr merge 5", Some("feature")),
            ("/wt", "echo \"git push origin main\"", None),
            ("/wt", "ls -la", None),
            ("/plain", "git push origin main", None),
            ("/plain", "git merge topic", None),
        ];
        for (dir, command, base) in allows {
            assert_eq!(judged(dir, command, base), None, "{command}");
        }
    }

    /// The words of a call: a segment's leading assignments, `cd` to a
    /// folder, `~` and a relative one, `git -C`, git's own options, quoted
    /// words, a refspec's `+`, and a ref that is no branch.
    #[test]
    fn a_calls_words_are_read_as_the_shell_splits_them() {
        let at = |dir: &str, command: &str| {
            destinations(command, Path::new(dir), Some(Path::new("/home/me")))
        };
        let branch = |folder: &str, branch: &str| Destination::Branch {
            folder: folder.into(),
            branch: branch.into(),
        };
        assert_eq!(
            at(
                "/w",
                "GIT_TRACE=1 git -c a=b --no-pager push origin '+x:main'"
            ),
            [branch("/w", "main")]
        );
        assert_eq!(
            at("/w", "cd ~/r; git push o \"a:b\""),
            [branch("/home/me/r", "b")]
        );
        assert_eq!(
            at("/w", "cd sub && git push o a:b"),
            [branch("/w/sub", "b")]
        );
        assert_eq!(
            at("/w", "git -C ../r update-ref -m why refs/heads/b x"),
            [branch("/w/../r", "b")]
        );
        assert_eq!(at("/w", "git push o a:refs/tags/v1"), []);
        assert_eq!(at("/w", "git update-ref --stdin"), []);
        assert_eq!(
            at("/w", "gh pr merge --repo o/r 7 --squash"),
            [Destination::PullRequest {
                folder: "/w".into(),
                number: Some("7".into())
            }]
        );
    }

    /// The patterns a policy names, each once and in order: every table's,
    /// and those that take pull requests.
    #[test]
    fn a_policys_patterns_are_its_tables() {
        assert_eq!(
            patterns(&Policy::parse(POLICY).unwrap()),
            Patterns {
                protected: vec!["feature/*".into(), "main".into()],
                pull_requests: vec!["main".into()],
            }
        );
    }
}
