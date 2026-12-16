//! The revision a checkout is at, and the files whose change moves it:
//! HEAD, and the branch HEAD names, whose file a commit on the branch
//! rewrites while HEAD's stays as it was. A branch git holds only packed
//! has no file of its own, and a build that watches a missing file runs
//! its script every time, so it stamps the right revision there too.
//! The build script and its test both include this file, which is timber's
//! (`timbers-binary-names-its-revision-and-its-build`), named for sluice.
//! Each function takes how to start git, so the test runs it with none of
//! the user's configuration.

use std::path::{Path, PathBuf};
use std::process::Command;

/// The commit `dir`'s checkout is at.
pub fn head(git: fn() -> Command, dir: &Path) -> Option<String> {
    run(git, dir, &["rev-parse", "HEAD"])
}

/// The files a commit, a checkout or a reset in `dir`'s checkout writes:
/// HEAD, and the branch's file where HEAD names a branch.
pub fn watched(git: fn() -> Command, dir: &Path) -> Vec<PathBuf> {
    let mut paths: Vec<PathBuf> = git_path(git, dir, "HEAD").into_iter().collect();
    if let Some(branch) = run(git, dir, &["symbolic-ref", "-q", "HEAD"]) {
        paths.extend(git_path(git, dir, &branch));
    }
    paths
}

fn git_path(git: fn() -> Command, dir: &Path, name: &str) -> Option<PathBuf> {
    run(
        git,
        dir,
        &["rev-parse", "--path-format=absolute", "--git-path", name],
    )
    .map(PathBuf::from)
}

fn run(git: fn() -> Command, dir: &Path, args: &[&str]) -> Option<String> {
    let out = git().arg("-C").arg(dir).args(args).output().ok()?;
    out.status
        .success()
        .then(|| String::from_utf8_lossy(&out.stdout).trim().to_string())
}
