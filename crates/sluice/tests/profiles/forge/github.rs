//! The fake GitHub of `sluice::profiles::github::fake::api` served over
//! HTTP on a port the system picks, for the tests that run sluice's real
//! client, or the binary, against it. Given the bare repository that
//! stands for GitHub's git, it keeps each open pull request's head at its
//! branch there and writes `refs/pull/<n>/head`, as GitHub does, and
//! closes as merged a pull request whose head is in its branch.

#![allow(dead_code)]

use std::path::{Path, PathBuf};
use std::sync::Arc;

use sluice::profiles::github::fake::api;
use sluice::profiles::github::fake::FileForge;

pub use sluice::profiles::github::fake::api::{repo, Trouble, APP, INSTALLATION, TOKEN};

use crate::support::http::{Fake, Request};

pub struct GitHub {
    pub forge: Arc<FileForge>,
    /// The fake that answers each call the server takes.
    pub api: api::GitHub,
    /// The server.
    pub fake: Fake,
}

impl GitHub {
    /// The fake GitHub kept in `file` on a port of its own; `bare` is the
    /// repository GitHub's git is, if any.
    pub fn start(file: &Path, bare: Option<&Path>) -> GitHub {
        let sync = bare.map(|b| {
            let b = b.to_path_buf();
            Arc::new(move |f: &FileForge| sync(f, &b)) as api::Syncing
        });
        let api = api::GitHub::syncing(file, sync);
        let answering = api.clone();
        let fake = Fake::start(move |r: &Request| {
            answering.answer(&api::Request {
                method: r.method.clone(),
                path: r.path.clone(),
                headers: r.headers.clone(),
                body: r.body.clone(),
            })
        });
        GitHub {
            forge: api.forge.clone(),
            api,
            fake,
        }
    }

    /// `http://127.0.0.1:<port>`
    pub fn url(&self) -> &str {
        self.fake.url()
    }

    /// How many calls of `method` to a path starting `path` it took.
    pub fn calls(&self, method: &str, path: &str) -> usize {
        self.api.calls(method, path)
    }

    /// How many calls of `method` to a path starting `path` it answered
    /// `status`.
    pub fn answered(&self, method: &str, path: &str, status: u16) -> usize {
        self.api.answered(method, path, status)
    }

    /// Trouble the next `n` calls of `method` to a path starting `path` as
    /// `trouble` says.
    pub fn trouble(&self, method: &str, path: &str, n: usize, trouble: Trouble) {
        self.api.trouble(method, path, n, trouble);
    }
}

/// GitHub's pull requests follow their branches.
fn sync(forge: &FileForge, bare: &Path) {
    let Ok(held) = forge.held() else { return };
    for p in held.pulls.iter().filter(|p| p.open && p.from_repo(&repo())) {
        let Some(head) = rev(bare, &format!("refs/heads/{}", p.head_ref)) else {
            continue;
        };
        if head != p.head {
            forge.push(p.number, &head).unwrap();
        }
        set_ref(bare, &format!("refs/pull/{}/head", p.number), &head);
    }
    // A pull request whose head is in its branch is merged.
    for p in held.pulls.iter().filter(|p| p.open && !p.head.is_empty()) {
        let into = format!("refs/heads/{}", p.base);
        let mut merged = crate::support::git_command();
        merged
            .arg("--git-dir")
            .arg(bare)
            .args(["merge-base", "--is-ancestor", &p.head, &into]);
        if crate::support::child::status(merged).unwrap().success() {
            forge.merge(p.number).unwrap();
        }
    }
}

pub fn rev(bare: &Path, name: &str) -> Option<String> {
    let mut c = crate::support::git_command();
    c.arg("--git-dir")
        .arg(bare)
        .args(["rev-parse", "--verify", "-q", name]);
    let out = crate::support::child::output(c).unwrap();
    out.status
        .success()
        .then(|| String::from_utf8_lossy(&out.stdout).trim().to_string())
}

pub fn set_ref(bare: &Path, name: &str, to: &str) {
    let mut c = crate::support::git_command();
    c.arg("--git-dir").arg(bare).args(["update-ref", name, to]);
    let out = crate::support::child::output(c).unwrap();
    assert!(
        out.status.success(),
        "{}",
        String::from_utf8_lossy(&out.stderr)
    );
}

/// Where a test keeps its fake GitHub's file.
pub fn file(dir: &Path) -> PathBuf {
    dir.join("github.json")
}
