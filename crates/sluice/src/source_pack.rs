//! The source of a run as one file: two commits with their whole trees and no
//! parent of either, which a build that may not reach the forge makes its
//! checkout from.
//!
//! [`pack`] makes the file on the host that starts the run. [`unpack`] makes
//! a repository of it in the build. git works out the id of every object as
//! it reads the file, so what the build tests is what the ids name, whoever
//! kept the file meanwhile.

use std::io::Write as _;
use std::path::Path;
use std::process::Command;

use anyhow::{bail, Context, Result};
use sluice_seams::Rev;

use crate::programs::Programs;

/// The most bytes of a source: what S3 takes in one part.
pub const MOST: u64 = 5 << 30;

/// `args` of git in the repository `git_dir`, which reads no configuration
/// but the repository's own.
pub(crate) fn git(
    programs: &Programs,
    git_dir: &Path,
    args: &[&str],
    input: &[u8],
) -> Result<Vec<u8>> {
    let mut command: Command = programs.git();
    let sluice = crate::identity::Author::sluice();
    command.arg("--git-dir").arg(git_dir).args(args);
    for name in [
        "GIT_DIR",
        "GIT_WORK_TREE",
        "GIT_INDEX_FILE",
        "GIT_OBJECT_DIRECTORY",
        "GIT_ALTERNATE_OBJECT_DIRECTORIES",
    ] {
        command.env_remove(name);
    }
    command
        .env("GIT_CONFIG_NOSYSTEM", "1")
        .env("GIT_CONFIG_GLOBAL", "/dev/null")
        // A blob that a partial clone lacks is an error, and never fetched.
        .env("GIT_NO_LAZY_FETCH", "1")
        .env("GIT_AUTHOR_NAME", &sluice.name)
        .env("GIT_AUTHOR_EMAIL", &sluice.email)
        .env("GIT_COMMITTER_NAME", &sluice.name)
        .env("GIT_COMMITTER_EMAIL", &sluice.email);
    let what = format!("git {}", args.first().copied().unwrap_or_default());
    let ended = programs
        .output_with(&what, command, input.to_vec())
        .with_context(|| format!("running {what}"))?;
    if !ended.status.success() {
        let said = String::from_utf8_lossy(&ended.stderr);
        bail!("{what}, {}: {}", ended.status, said.trim());
    }
    Ok(ended.stdout)
}

/// The two commits a line each, one where they are one.
fn named(base: &Rev, revision: &Rev) -> String {
    match base == revision {
        true => format!("{base}\n"),
        false => format!("{base}\n{revision}\n"),
    }
}

/// How a run's source goes from the host that starts it to the machine that
/// checks it.
pub trait Source: Send + Sync {
    /// Make the new file `into` of the commits `base` and `revision` of the
    /// repository at `common`.
    fn pack(&self, common: &Path, base: &Rev, revision: &Rev, into: &Path) -> Result<()>;

    /// Make the new repository `into` of the file `packed`, refused where it
    /// is not of these two commits. Its `branch` is at `base`.
    fn unpack(
        &self,
        packed: &Path,
        into: &Path,
        branch: &str,
        base: &Rev,
        revision: &Rev,
    ) -> Result<()>;
}

/// A source that git packs, and works out each id of.
pub struct Git(pub Programs);

impl Source for Git {
    fn pack(&self, common: &Path, base: &Rev, revision: &Rev, into: &Path) -> Result<()> {
        pack(&self.0, common, base, revision, into, MOST)
    }

    fn unpack(
        &self,
        packed: &Path,
        into: &Path,
        branch: &str,
        base: &Rev,
        revision: &Rev,
    ) -> Result<()> {
        unpack(&self.0, packed, into, branch, base, revision)
    }
}

/// Write the new file `into`, the source of `revision` on `base`, from the
/// repository `git_dir`. One of more than `most` bytes is refused by its
/// size.
pub fn pack(
    programs: &Programs,
    git_dir: &Path,
    base: &Rev,
    revision: &Rev,
    into: &Path,
    most: u64,
) -> Result<()> {
    let listing = ["rev-list", "--objects", "--no-walk", "--stdin"];
    let commits = named(base, revision);
    let objects = git(programs, git_dir, &listing, commits.as_bytes())
        .context("listing the objects of the run's source")?;
    let beside = into.parent().context("the source has no folder")?;
    let made = tempfile::tempdir_in(beside).context("making a folder for the run's source")?;
    let name = made.path().join("source");
    let name = name.to_str().context("a folder that is no text")?;
    git(programs, git_dir, &["pack-objects", "-q", name], &objects)
        .context("packing the run's source")?;
    let packs = std::fs::read_dir(made.path())?
        .map(|e| Ok(e?.path()))
        .collect::<std::io::Result<Vec<_>>>()?;
    let of_pack = |p: &&std::path::PathBuf| p.extension().is_some_and(|e| e == "pack");
    let packs: Vec<_> = packs.iter().filter(of_pack).collect();
    let [packed] = packs[..] else {
        bail!(
            "git made {} packs of the run's source, not one",
            packs.len()
        );
    };
    let bytes = std::fs::metadata(packed)?.len();
    if bytes > most {
        bail!(
            "the run's source is {}, and a pool on CodeBuild takes {} at most",
            crate::words::size(bytes),
            crate::words::size(most)
        );
    }
    std::fs::rename(packed, into).with_context(|| format!("writing {}", into.display()))
}

/// Whether `commit`, as git keeps it, has `base` as its one parent. git
/// refuses to graft such a commit onto `base`, since that changes nothing.
fn is_child_of(commit: &[u8], base: &Rev) -> bool {
    let commit = String::from_utf8_lossy(commit);
    let head = commit.lines().take_while(|l| !l.is_empty());
    let parents = head.filter_map(|l| l.strip_prefix("parent "));
    parents.eq([base.as_str()])
}

/// Make the new repository `into` of the source `packed`, whose branch
/// `branch` is at `base`, and whose `revision` has `base` as its one parent.
/// Refused where the source lacks either commit or any object of their
/// trees. It has no checkout and no remote.
pub fn unpack(
    programs: &Programs,
    packed: &Path,
    into: &Path,
    branch: &str,
    base: &Rev,
    revision: &Rev,
) -> Result<()> {
    let format = match base.as_str().len() {
        64 => "sha256",
        _ => "sha1",
    };
    let run = |args: &[&str], input: &[u8]| git(programs, into, args, input);
    let hash = format!("--object-format={format}");
    let first = format!("--initial-branch={branch}");
    run(&["init", "-q", "--bare", &hash, &first], b"").context("making the run's repository")?;
    let held = into.join("objects/pack/pack-source.pack");
    std::fs::copy(packed, &held).with_context(|| format!("reading {}", packed.display()))?;
    let at = held.to_str().context("a folder that is no text")?;
    run(&["index-pack", at], b"").context("reading the run's source")?;
    for commit in [base, revision] {
        let kind = run(&["cat-file", "-t", commit.as_str()], b"");
        if !kind.is_ok_and(|k| k == b"commit\n") {
            bail!("the run's source does not hold the commit {commit}");
        }
    }
    let every = ["rev-list", "--objects", "--no-walk", "--quiet", "--stdin"];
    run(&every, named(base, revision).as_bytes())
        .context("the run's source lacks an object of its commits")?;

    let mut shallow = std::fs::File::create(into.join("shallow"))?;
    writeln!(shallow, "{base}").context("writing where the history ends")?;
    drop(shallow);
    let of_branch = format!("refs/heads/{branch}");
    run(&["update-ref", &of_branch, base.as_str()], b"").context("placing the branch")?;
    if base != revision
        && !is_child_of(&run(&["cat-file", "commit", revision.as_str()], b"")?, base)
    {
        let graft = ["replace", "--graft", revision.as_str(), base.as_str()];
        run(&graft, b"").context("placing the commit under test on its base")?;
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::path::PathBuf;

    /// A repository of git's own, whose `main` and a merge onto it have
    /// history that neither needs.
    struct Repo {
        programs: Programs,
        dir: tempfile::TempDir,
        base: Rev,
        revision: Rev,
    }

    impl Repo {
        fn git_dir(&self) -> PathBuf {
            self.dir.path().join("from/.git")
        }

        fn packed(&self, base: &Rev, revision: &Rev) -> PathBuf {
            let into = self.dir.path().join("source.pack");
            pack(&self.programs, &self.git_dir(), base, revision, &into, MOST).unwrap();
            into
        }

        fn unpacked(&self, name: &str) -> PathBuf {
            let into = self.dir.path().join(name);
            let packed = self.packed(&self.base, &self.revision);
            let (base, revision) = (&self.base, &self.revision);
            unpack(&self.programs, &packed, &into, "main", base, revision).unwrap();
            into
        }
    }

    /// What `args` of git print in the folder `at`.
    fn asked(programs: &Programs, at: &Path, args: &[&str]) -> Result<String> {
        let mut command = programs.git();
        command
            .arg("-C")
            .arg(at)
            .args(args)
            .env("GIT_CONFIG_NOSYSTEM", "1")
            .env("GIT_CONFIG_GLOBAL", "/dev/null");
        for who in ["AUTHOR", "COMMITTER"] {
            command
                .env(format!("GIT_{who}_NAME"), "Ann")
                .env(format!("GIT_{who}_EMAIL"), "ann@localhost");
        }
        let ended = programs.output("git", command)?;
        if !ended.status.success() {
            bail!("{args:?}: {}", String::from_utf8_lossy(&ended.stderr));
        }
        Ok(String::from_utf8(ended.stdout)?.trim_end().to_string())
    }

    fn repo(format: &str) -> Repo {
        let programs = Programs::of_command().unwrap();
        let dir = tempfile::tempdir().unwrap();
        let at = dir.path().join("from");
        std::fs::create_dir_all(at.join("lib")).unwrap();
        let run = |args: &[&str]| asked(&programs, &at, args).unwrap();
        run(&[
            "init",
            "-q",
            "-b",
            "main",
            &format!("--object-format={format}"),
        ]);
        let commit = |file: &str, text: &str, message: &str| {
            std::fs::write(at.join(file), text).unwrap();
            run(&["add", "."]);
            run(&["commit", "-q", "-m", message]);
            Rev::new(run(&["rev-parse", "HEAD"]))
        };
        commit("lib/a", "1\n", "feat: one");
        run(&["branch", "work"]);
        let base = commit("lib/a", "2\n", "feat: two");
        run(&["checkout", "-q", "work"]);
        commit("lib/b", "b\n", "feat: three");
        run(&["checkout", "-q", "main"]);
        run(&["merge", "-q", "--no-ff", "-m", "chore: combine", "work"]);
        let revision = Rev::new(run(&["rev-parse", "HEAD"]));
        Repo {
            programs,
            dir,
            base,
            revision,
        }
    }

    #[test]
    fn a_source_pack_holds_two_trees_and_no_history() {
        for format in ["sha1", "sha256"] {
            let repo = repo(format);
            let into = repo.unpacked("into");
            let run = |args: &[&str]| asked(&repo.programs, &into, args);
            let all = [
                "cat-file",
                "--batch-check=%(objecttype)",
                "--batch-all-objects",
            ];
            let all = run(&all).unwrap();
            // The two commits, and the one that places the second on the
            // first; `lib/a` and `lib/b`; and the trees of two commits.
            let count = |kind: &str| all.lines().filter(|l| *l == kind).count();
            assert_eq!((count("commit"), count("blob"), count("tree")), (3, 2, 4));

            let one = repo.dir.path().join("one");
            let packed = repo.packed(&repo.base, &repo.base);
            unpack(
                &repo.programs,
                &packed,
                &one,
                "main",
                &repo.base,
                &repo.base,
            )
            .unwrap();
            let log = asked(&repo.programs, &one, &["log", "--format=%s", "main"]);
            assert_eq!(log.unwrap(), "feat: two");

            let into = repo.dir.path().join("large.pack");
            let (base, revision) = (&repo.base, &repo.revision);
            let large = pack(&repo.programs, &repo.git_dir(), base, revision, &into, 100);
            let large = format!("{:#}", large.unwrap_err());
            assert!(large.contains("the run's source is"), "{large}");
            assert!(!into.exists());
        }
    }

    /// Nothing is left to run where the source is not the one asked for: a
    /// commit that it lacks, an object of a tree that it lacks, and bytes
    /// that are no pack.
    #[test]
    fn a_source_of_another_commit_is_refused() {
        let repo = repo("sha1");
        let packed = repo.packed(&repo.base, &repo.revision);
        let refused = |packed: &Path, name: &str, base: &Rev, revision: &Rev| {
            let into = repo.dir.path().join(name);
            let made = unpack(&repo.programs, packed, &into, "main", base, revision);
            format!("{:#}", made.unwrap_err())
        };
        let other = Rev::new("a".repeat(40));
        for (name, base, revision) in [
            ("no-revision", &repo.base, &other),
            ("no-base", &other, &repo.revision),
        ] {
            let e = refused(&packed, name, base, revision);
            assert!(
                e.contains(&format!("does not hold the commit {other}")),
                "{e}"
            );
        }

        // The commit and its trees, and no blob.
        let run = |args: &[&str], input: &[u8]| git(&repo.programs, &repo.git_dir(), args, input);
        let listing = [
            "rev-list",
            "--objects",
            "--no-walk",
            "--filter=blob:none",
            "--stdin",
        ];
        let some = run(&listing, named(&repo.base, &repo.revision).as_bytes()).unwrap();
        let name = repo.dir.path().join("some");
        run(&["pack-objects", "-q", name.to_str().unwrap()], &some).unwrap();
        let some = std::fs::read_dir(repo.dir.path())
            .unwrap()
            .map(|e| e.unwrap().path())
            .find(|p| p.extension().is_some_and(|e| e == "pack") && *p != packed)
            .unwrap();
        let e = refused(&some, "no-blob", &repo.base, &repo.revision);
        assert!(e.contains("lacks an object"), "{e}");

        let bytes = repo.dir.path().join("bytes");
        std::fs::write(&bytes, b"no pack").unwrap();
        let e = refused(&bytes, "no-pack", &repo.base, &repo.revision);
        assert!(e.contains("reading the run's source"), "{e}");
    }

    /// Each question that the checks of the family's repositories ask of git,
    /// moon's own and those of a changelog and of a copy of the tree among
    /// them.
    #[test]
    fn a_checkout_with_no_history_answers_git() {
        let repo = repo("sha1");
        let into = repo.unpacked("into");
        let at = repo.dir.path().join("checkout");
        let revision = repo.revision.as_str();
        let add = ["worktree", "add", "-q", "--detach", at.to_str().unwrap()];
        asked(&repo.programs, &into, &[&add[..], &[revision]].concat()).unwrap();
        let ask = |args: &[&str]| asked(&repo.programs, &at, args).unwrap();
        let from = repo.git_dir();
        let there = |args: &[&str]| asked(&repo.programs, from.parent().unwrap(), args).unwrap();

        assert_eq!(ask(&["ls-files"]), "lib/a\nlib/b");
        assert_eq!(ask(&["rev-parse", "HEAD"]), revision);
        let short = ask(&["rev-parse", "--short", "HEAD"]);
        assert!(short.len() >= 4 && revision.starts_with(&short), "{short}");
        assert_eq!(ask(&["merge-base", "main", "HEAD"]), repo.base.as_str());
        ask(&["merge-base", "--is-ancestor", "main", "HEAD"]);
        assert_eq!(ask(&["diff", "main", "--", "lib/a"]), "");
        assert!(ask(&["diff", "main", "--", "lib/b"]).contains("+b"));
        assert_eq!(ask(&["diff", "--name-status", "main...HEAD"]), "A\tlib/b");
        assert_eq!(ask(&["show", "main:lib/a"]), "2");
        assert_eq!(ask(&["log", "--format=%s"]), "chore: combine\nfeat: two");
        assert_eq!(ask(&["status", "--porcelain", "--untracked-files=all"]), "");
        for same in [
            &["rev-parse", "HEAD^{tree}"][..],
            &["ls-tree", "-r", "HEAD"],
            &["ls-files", "--stage", "-z"],
            &["hash-object", "lib/b"],
            &["grep", "-c", "b", "HEAD", "--", "lib"],
        ] {
            assert_eq!(ask(same), there(same), "{same:?}");
        }
        let top = std::fs::canonicalize(&at).unwrap();
        assert_eq!(
            ask(&["rev-parse", "--show-toplevel"]),
            top.to_str().unwrap()
        );
        let common = ["rev-parse", "--path-format=absolute", "--git-common-dir"];
        let held = std::fs::canonicalize(&into).unwrap();
        assert_eq!(ask(&common), held.to_str().unwrap());
        assert_eq!(ask(&["remote"]), "");
        assert_eq!(ask(&["tag"]), "");
    }
}
