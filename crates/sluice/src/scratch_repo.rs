//! A repository that a unit test builds in its own process with gix, so
//! no git runs (`logic-is-tested-as-units-and-few-tests-run-the-binary@aaa03cb1719c`):
//! its commits, refs and configuration written as git would write them.

use std::path::{Path, PathBuf};

use gix::objs::tree::EntryKind;
use sluice_seams::Rev;

/// A repository with a worktree, in a folder of the test's own that goes
/// when the test drops it, unless the test made it at a folder of its
/// own choosing.
pub(crate) struct ScratchRepo {
    root: PathBuf,
    pub repo: gix::Repository,
    removed: bool,
}

impl Drop for ScratchRepo {
    fn drop(&mut self) {
        if self.removed {
            let _ = std::fs::remove_dir_all(&self.root);
        }
    }
}

impl ScratchRepo {
    /// A repository named `name`, with no commit, in a folder no other
    /// test shares, whatever name it gives.
    pub fn new(name: &str) -> ScratchRepo {
        let root = tempfile::Builder::new()
            .prefix(&format!("sluice-unit-{name}-"))
            .tempdir()
            .unwrap()
            .keep();
        let root = std::fs::canonicalize(&root).unwrap();
        let repo = gix::init(&root).unwrap();
        ScratchRepo {
            root,
            repo,
            removed: true,
        }
    }

    /// A repository at `dir`, with no commit, which stays when the test
    /// drops it: the folder that holds `dir` is the test's to remove.
    pub fn at(dir: &Path) -> ScratchRepo {
        std::fs::create_dir_all(dir).unwrap();
        let root = std::fs::canonicalize(dir).unwrap();
        let repo = gix::init(&root).unwrap();
        ScratchRepo {
            root,
            repo,
            removed: false,
        }
    }

    /// The repository's worktree.
    pub fn path(&self) -> &Path {
        &self.root
    }

    /// The repository's git directory.
    pub fn git_dir(&self) -> PathBuf {
        self.root.join(".git")
    }

    /// A commit of `parents` whose tree holds `files` and nothing else,
    /// written by sluice at the epoch.
    pub fn commit(&self, parents: &[&Rev], files: &[(&str, &str)]) -> Rev {
        let mut tree = self
            .repo
            .edit_tree(gix::ObjectId::empty_tree(gix::hash::Kind::Sha1))
            .unwrap();
        for (path, text) in files {
            let blob = self.repo.write_blob(text.as_bytes()).unwrap().detach();
            tree.upsert(*path, EntryKind::Blob, blob).unwrap();
        }
        let tree = tree.write().unwrap().detach();
        let who = gix::actor::Signature {
            name: "sluice".into(),
            email: "sluice@localhost".into(),
            time: gix::date::Time {
                seconds: 0,
                offset: 0,
            },
        };
        let commit = gix::objs::Commit {
            tree,
            parents: parents
                .iter()
                .map(|p| gix::ObjectId::from_hex(p.as_str().as_bytes()).unwrap())
                .collect(),
            author: who.clone(),
            committer: who,
            encoding: None,
            message: "scratch".into(),
            extra_headers: vec![],
        };
        Rev::new(
            self.repo
                .write_object(&commit)
                .unwrap()
                .detach()
                .to_string(),
        )
    }

    /// The ref `name`, such as `refs/heads/main`, set to `to`.
    pub fn set_ref(&self, name: &str, to: &Rev) {
        let path = self.git_dir().join(name);
        std::fs::create_dir_all(path.parent().unwrap()).unwrap();
        std::fs::write(path, format!("{to}\n")).unwrap();
    }

    /// `text` added to the repository's configuration.
    pub fn config(&self, text: &str) {
        let path = self.git_dir().join("config");
        let mut config = std::fs::read_to_string(&path).unwrap();
        config.push_str(text);
        std::fs::write(path, config).unwrap();
    }
}
