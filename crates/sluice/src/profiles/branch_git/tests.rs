//! The Git side of a branch's state over repositories built in the test's
//! own process, each remote reached through the tests' fake way.

use std::collections::BTreeMap;
use std::path::Path;
use std::sync::atomic::Ordering;
use std::sync::Arc;

use sluice_core::records::{to_line, ResultKind, ResultLine, RESULT_SCHEMA};
use sluice_seams::connected::Signs;
use sluice_seams::{
    read_refused, Branch, Enforced, Holder, Landed, LandingCommit, Outcome, Over, ReadRefused, Rev,
    SignedRun, Taken,
};
use sluice_store::drive::{Drive, Stores};
use sluice_store::Git as _;
use ssh_key::{Algorithm, PrivateKey};
use weir_resident::kit::Kit;

use super::BranchGit;
use crate::identity::Author;
use crate::instance::Signing;
use crate::profiles::branches::Branches;
use crate::profiles::fetches::{floor_passes, starts_again};
use crate::profiles::github::keyless::Identity;
use crate::profiles::local_refs::LocalRefs;
use crate::profiles::pushed_refs::fake::{commit_over, World, TRACKING};
use crate::scratch_repo::ScratchRepo;
use crate::signing::dsse::{Envelope, IN_TOTO};
use crate::signing::runs::{bundled_run, envelope, signed_runs, Reader, SignerKey};
use crate::signing::ssh;

const POLICY: &str = ".config/sluice.toml";

/// A policy that keeps `main` on origin and names no signer.
const ON_ORIGIN: &str = "[branches.main]\nremote = \"origin\"\n";

/// A `[[checkout.cache]]` table, whose policy sluice refuses whole.
const CACHE: &str = "\n[[checkout.cache]]\nkey = [\"Cargo.lock\"]\npaths = [\"target\"]\n";

/// A bundle of the public-good instance, issued to prefix-dev's workflow
/// `action.yaml` on its `main`, its statement a conda package's.
const PUBLIC_GOOD: &str = include_str!("../../../tests/profiles/forge/public-good.sigstore.json");

fn key() -> PrivateKey {
    PrivateKey::random(&mut rand_core::OsRng, Algorithm::Ed25519).unwrap()
}

/// The table of each signer in `signers`, with its keys.
fn signer_tables(signers: &[(&str, &[&PrivateKey])]) -> String {
    let mut out = String::new();
    for (name, keys) in signers {
        let lines: Vec<String> = keys
            .iter()
            .map(|k| format!("{name} {}", k.public_key().to_openssh().unwrap()))
            .collect();
        out += &format!("[signers.{name}]\nssh = \"{}\"\n\n", lines.join("\\n"));
    }
    out
}

/// A policy keeping `main` and `release` on origin, naming each signer in
/// `signers` with its keys, every one trusted.
fn signers_policy(signers: &[(&str, &[&PrivateKey])]) -> String {
    let mut out = signer_tables(signers);
    let trust: Vec<String> = signers.iter().map(|(n, _)| format!("\"{n}\"")).collect();
    for b in ["main", "release"] {
        out += &format!(
            "[branches.{b}]\nremote = \"origin\"\ntrust = [{}]\n\n",
            trust.join(", ")
        );
    }
    out
}

/// A policy keeping `main` and `release` on origin, which trusts the job of
/// `workflow` on `main` as the signer `forge`.
fn forge_policy(workflow: &str) -> String {
    let mut out = format!(
        "[signers.forge]\ngithub = {{ workflow = \"{workflow}\", ref = \"refs/heads/main\" }}\n\n"
    );
    for b in ["main", "release"] {
        out += &format!("[branches.{b}]\nremote = \"origin\"\ntrust = [\"forge\"]\n\n");
    }
    out
}

/// A world whose `origin` holds `main` with `policy` as its policy.
fn under(kit: &Kit, name: &str, policy: &str) -> World {
    World::new(kit, name, &[(POLICY, policy)])
}

/// The address of the repository of most tests of signed runs.
const SHOP: &str = "https://github.com/acme/shop.git";

/// As [`under`], its `origin` at [`SHOP`], so a run that one computer signed
/// counts for another.
fn at_shop(kit: &Kit, name: &str, policy: &str) -> World {
    under(kit, name, policy).at(SHOP)
}

/// A world whose `main` is on origin with no signer, and two hosts' clones.
fn two_hosts(kit: &Kit, name: &str) -> (World, ScratchRepo, ScratchRepo) {
    let world = under(kit, name, ON_ORIGIN);
    let (a, b) = (world.clone("a"), world.clone("b"));
    (world, a, b)
}

/// The Git side of `repo`'s branches, as a binding gives it, reaching
/// `origin` through the world's way, signing as `signing` says.
fn host_signing(world: &World, repo: &ScratchRepo, signing: Option<Signing>) -> BranchGit {
    let policy = Arc::new(crate::retry::Policy::command().recording());
    let branches = Branches::open_as(repo.path(), None, policy, world.programs())
        .unwrap()
        .through(world.remotes.clone());
    BranchGit::new(&repo.git_dir(), branches, signing)
}

impl BranchGit {
    /// Whether `branch`'s policy at `at` lists the key that this host signs
    /// with, for the signer that it signs as.
    fn lists_own(&self, branch: &str, at: &Rev) -> anyhow::Result<bool> {
        let Some(key) = self.key_fingerprint() else {
            return Ok(false);
        };
        let signer = self.signing.as_ref().unwrap().signer.clone();
        self.lists(
            branch,
            at,
            &Signs {
                signer,
                key: Some(key),
            },
        )
    }
}

/// As [`host_signing`], of a host that signs nothing.
fn host(world: &World, repo: &ScratchRepo) -> BranchGit {
    host_signing(world, repo, None)
}

/// What a host signs as: `signer`, with `k` in a key file of its own under
/// the kit's state folder.
fn signing(state: &Path, signer: &str, k: &PrivateKey) -> Signing {
    use std::os::unix::fs::PermissionsExt as _;
    static FILES: std::sync::atomic::AtomicUsize = std::sync::atomic::AtomicUsize::new(0);
    let n = FILES.fetch_add(1, Ordering::Relaxed);
    let dir = state.join(format!("keys-{n}"));
    std::fs::create_dir_all(&dir).unwrap();
    let path = dir.join("signing");
    k.write_openssh_file(&path, ssh_key::LineEnding::LF)
        .unwrap();
    std::fs::set_permissions(&path, std::fs::Permissions::from_mode(0o600)).unwrap();
    Signing {
        signer: signer.into(),
        key: path,
    }
}

/// A pass of `task` on a combination of `branch`, run by a confined
/// container on `linux-x64`.
fn passed_on(task: &str, branch: &str) -> ResultLine {
    ResultLine {
        schema: RESULT_SCHEMA.into(),
        at: "2026-10-19T12:00:00Z".into(),
        kind: ResultKind::Ran,
        task: task.into(),
        hash: format!("{task}-key"),
        outcome: Outcome::Pass,
        host: Some("box".into()),
        executor: Some(Enforced {
            kind: "container".into(),
            confined: true,
            processors: None,
            memory: None,
            network: None,
            docker: false,
            grant: None,
        }),
        branch: branch.into(),
        combination: Rev::new("c0ffee"),
        worktree: None,
        system: Some("linux-x64".into()),
        signer: None,
        took_ms: None,
        attempts: None,
        tests: None,
        figures: Default::default(),
        made: None,
        again: false,
    }
}

/// A pass of `task` on `branch` as a host of `repo` signs it, as `signer`
/// with `k`.
fn signed(
    kit: &Kit,
    world: &World,
    repo: &ScratchRepo,
    (signer, k): (&str, &PrivateKey),
    (task, branch): (&str, &str),
) -> Vec<SignedRun> {
    let own = host_signing(world, repo, Some(signing(kit.state(), signer, k)));
    let runs = own
        .sign(branch, &to_line(&passed_on(task, branch)))
        .unwrap();
    assert_eq!(runs.len(), 1, "{runs:?}");
    assert_eq!(runs[0].signer, signer);
    runs
}

/// The checks of those of `runs` that count for `branch`, in order.
fn counted(git: &BranchGit, branch: &str, runs: &[SignedRun]) -> Vec<String> {
    let lines = git.verified(branch, runs).unwrap().concat();
    assert!(lines.iter().all(|l| l.signer.is_some()), "{lines:?}");
    let mut tasks: Vec<String> = lines.into_iter().map(|l| l.task).collect();
    tasks.sort();
    tasks
}

/// How many times `git` read a branch's policy whole for its signers.
fn lists_read(git: &BranchGit) -> u64 {
    git.lists_read.load(Ordering::SeqCst)
}

/// The revision `repo`'s ref `name` holds.
fn ref_at(repo: &ScratchRepo, name: &str) -> Option<Rev> {
    LocalRefs::open(repo.path())
        .unwrap()
        .read_ref(name)
        .unwrap()
}

/// Whether `repo` holds the object `rev`.
fn holds(repo: &ScratchRepo, rev: &Rev) -> bool {
    repo.repo
        .has_object(gix::ObjectId::from_hex(rev.as_str().as_bytes()).unwrap())
}

/// `name` gone from `origin`, as another host's push removes it.
fn gone_from_origin(world: &World, name: &str) {
    LocalRefs::open(world.origin.path())
        .unwrap()
        .delete_ref(name)
        .unwrap();
}

/// A branch `name` of `repo` made from its `main` by a commit holding
/// `files`, pushed to `origin` as a person pushes a branch where `push`
/// says so: the commit.
fn branch(
    world: &World,
    repo: &ScratchRepo,
    name: &str,
    files: &[(&str, &str)],
    push: bool,
) -> Rev {
    let base = ref_at(repo, "refs/heads/main").unwrap();
    let made = commit_over(repo, &base, files);
    repo.set_ref(&format!("refs/heads/{name}"), &made);
    if push {
        world.push(repo, &made, &format!("refs/heads/{name}"));
        repo.set_ref(&format!("refs/remotes/origin/{name}"), &made);
    }
    made
}

/// A world whose `main` names `main`'s signers and whose `release`, a
/// branch of it on origin too, names `release`'s; and a host's clone
/// holding both.
fn branches_on_origin(
    kit: &Kit,
    name: &str,
    main: &[(&str, &[&PrivateKey])],
    release: &[(&str, &[&PrivateKey])],
) -> (World, ScratchRepo) {
    let world = at_shop(kit, name, &signers_policy(main));
    let a = world.clone("a");
    let policy = signers_policy(release);
    branch(&world, &a, "release", &[(POLICY, &policy)], true);
    (world, a)
}

/// `origin` moved aside while `during` runs, so its address holds no
/// repository.
fn out_of_reach<T>(world: &World, during: impl FnOnce() -> T) -> T {
    let aside = world.origin.path().with_extension("aside");
    std::fs::rename(world.origin.path(), &aside).unwrap();
    let out = during();
    std::fs::rename(&aside, world.origin.path()).unwrap();
    out
}

/// `main` lists key A for `box` and `release` key B; each branch's runs
/// are verified with its own key, whichever branch one binding reads first.
#[test]
fn each_branch_reads_runs_with_its_own_key_whichever_is_read_first() {
    crate::in_kit(|kit, _| {
        let (ka, kb) = (key(), key());
        let (world, a) =
            branches_on_origin(&kit, "bg-own-keys", &[("box", &[&ka])], &[("box", &[&kb])]);
        let mut runs = signed(&kit, &world, &a, ("box", &ka), ("a:test", "main"));
        runs.extend(signed(
            &kit,
            &world,
            &a,
            ("box", &kb),
            ("b:test", "release"),
        ));
        for order in [["main", "release"], ["release", "main"]] {
            let git = host(&world, &a);
            let read: BTreeMap<&str, Vec<String>> = order
                .iter()
                .map(|b| (*b, counted(&git, b, &runs)))
                .collect();
            assert_eq!(read["main"], ["a:test"], "read {order:?}");
            assert_eq!(read["release"], ["b:test"], "read {order:?}");
        }
    })
}

/// A statement verified with one branch's key for a signer is not read as
/// verified for another branch, which lists another key for that signer,
/// and is again for the first.
#[test]
fn a_statement_verified_with_one_key_is_unverified_with_another() {
    crate::in_kit(|kit, _| {
        let (ka, kb) = (key(), key());
        let (world, a) =
            branches_on_origin(&kit, "bg-two-keys", &[("box", &[&ka])], &[("box", &[&kb])]);
        let runs = signed(&kit, &world, &a, ("box", &ka), ("a:test", "main"));
        let git = host(&world, &a);
        assert_eq!(counted(&git, "main", &runs), ["a:test"]);
        assert!(
            counted(&git, "release", &runs).is_empty(),
            "verified with key A, asked with B"
        );
        assert_eq!(counted(&git, "main", &runs), ["a:test"]);
    })
}

/// A run whose statement was changed after it was signed counts for
/// nothing, whether the signed one was read before it or not, and hides no
/// other run.
#[test]
fn a_run_changed_after_it_was_signed_counts_for_nothing() {
    crate::in_kit(|kit, _| {
        let k = key();
        let world = at_shop(&kit, "bg-forged", &signers_policy(&[("box", &[&k])]));
        let a = world.clone("a");
        let runs = signed(&kit, &world, &a, ("box", &k), ("a:test", "main"));
        let other = signed(&kit, &world, &a, ("box", &k), ("b:test", "main"));
        let forged = SignedRun {
            payload: other[0].payload.clone(),
            ..runs[0].clone()
        };
        let git = host(&world, &a);
        assert!(counted(&git, "main", std::slice::from_ref(&forged)).is_empty());
        let both = [runs[0].clone(), forged];
        assert_eq!(counted(&git, "main", &both), ["a:test"]);
        assert_eq!(counted(&git, "main", &both), ["a:test"]);
    })
}

/// The public half that a host shows is its algorithm and its key: the
/// comment of the key's file, which can name a person, stays out.
#[test]
fn a_hosts_public_half_has_no_comment() {
    crate::in_kit(|kit, _| {
        let mut own = key();
        own.set_comment("a comment");
        let (world, a, _) = two_hosts(&kit, "bg-public-half");
        let git = host_signing(&world, &a, Some(signing(kit.state(), "box", &own)));
        let public = git.key_public().unwrap();
        let whole = own.public_key().to_openssh().unwrap();
        assert_eq!(whole, format!("{public} a comment"));
        assert_eq!(host(&world, &a).key_public(), None);
    })
}

/// A host signing as `box` with key A has runs that count for `main`, whose
/// policy lists A, and none for `release`, whose policy lists B for `box`;
/// a host that signs nothing has none; each branch's list is read once at a
/// revision (`a-run-is-taken-only-by-its-system-and-a-listed-key`).
#[test]
fn a_hosts_runs_count_only_where_the_branch_lists_its_key() {
    crate::in_kit(|kit, _| {
        let (ka, kb) = (key(), key());
        let (world, a) = branches_on_origin(
            &kit,
            "bg-own-claims",
            &[("box", &[&ka])],
            &[("box", &[&kb])],
        );
        let git = host_signing(&world, &a, Some(signing(kit.state(), "box", &ka)));
        let main = ref_at(&a, "refs/heads/main").unwrap();
        let release = ref_at(&a, "refs/heads/release").unwrap();
        assert!(git.lists_own("main", &main).unwrap());
        assert!(!git.lists_own("release", &release).unwrap());
        assert!(!host(&world, &a).lists_own("main", &main).unwrap());
        let unnamed = host_signing(&world, &a, Some(signing(kit.state(), "other", &ka)));
        assert!(!unnamed.lists_own("main", &main).unwrap(), "no signer");
        let named = ka.public_key().fingerprint(ssh_key::HashAlg::Sha256);
        assert_eq!(git.key_fingerprint(), Some(named.to_string()));
        assert_eq!(host(&world, &a).key_fingerprint(), None);
        assert_eq!(lists_read(&git), 2, "one read of each branch's list");
        assert!(git.lists_own("main", &main).unwrap());
        assert_eq!(lists_read(&git), 2, "no read again at a revision read");
    })
}

/// A signer only the second branch names counts for it; a key added to
/// `main` on origin while a binding lives counts once the host fetched the
/// revision, its policy read again once for the move and not again while
/// the revision stands.
#[test]
fn a_signer_only_the_second_branch_names_and_a_key_added_later_count() {
    crate::in_kit(|kit, _| {
        let (ka, kb, kc) = (key(), key(), key());
        let (world, a) = branches_on_origin(
            &kit,
            "bg-later-key",
            &[("box", &[&ka])],
            &[("box", &[&ka]), ("ci", &[&kc])],
        );
        let mut runs = signed(&kit, &world, &a, ("box", &ka), ("a:test", "main"));
        runs.extend(signed(&kit, &world, &a, ("box", &kb), ("b:test", "main")));
        runs.extend(signed(&kit, &world, &a, ("ci", &kc), ("c:test", "release")));
        let git = host(&world, &a);
        assert_eq!(counted(&git, "main", &runs), ["a:test"]);
        assert_eq!(counted(&git, "release", &runs), ["a:test", "c:test"]);
        let read = lists_read(&git);
        assert_eq!(counted(&git, "main", &runs), ["a:test"]);
        assert_eq!(lists_read(&git), read, "nothing moved, nothing read");

        let later = signers_policy(&[("box", &[&ka, &kb])]);
        world.moved("main", &[(POLICY, &later)]);
        world.fetch(&a, &[TRACKING]);
        assert_eq!(counted(&git, "main", &runs), ["a:test", "b:test"]);
        assert_eq!(lists_read(&git), read + 1, "read again for the move");
        assert_eq!(counted(&git, "main", &runs), ["a:test", "b:test"]);
        assert_eq!(lists_read(&git), read + 1, "not again at one revision");
        assert_eq!(counted(&git, "release", &runs), ["a:test", "c:test"]);
    })
}

/// `release` is routed to origin, which holds no `release`, and the host's
/// own `release` names `box`: no signed run counts for it, while `main`,
/// which origin holds, reads box's run.
#[test]
fn a_branch_its_remote_does_not_hold_reads_no_signed_run() {
    crate::in_kit(|kit, _| {
        let k = key();
        let world = at_shop(&kit, "bg-unheld", &signers_policy(&[("box", &[&k])]));
        let a = world.clone("a");
        branch(&world, &a, "release", &[("notes", "only here\n")], false);
        let runs = signed(&kit, &world, &a, ("box", &k), ("a:test", "release"));
        let git = host(&world, &a);
        assert_eq!(git.remote("release").unwrap().as_deref(), Some("origin"));
        assert!(counted(&git, "release", &runs).is_empty());
        assert_eq!(counted(&git, "main", &runs), ["a:test"]);
    })
}

/// `scratch` is on no remote and its policy names no signer, `main` on
/// origin names `box`: none of box's runs counts for `scratch`. `own`, on
/// no remote with a signer of its own, reads its own list. Results count by
/// a signature alone only on a branch on a remote whose policy names
/// signers.
#[test]
fn a_branch_on_no_remote_reads_its_own_list() {
    crate::in_kit(|kit, _| {
        let (ka, kb) = (key(), key());
        let world = at_shop(&kit, "bg-no-remote", &signers_policy(&[("box", &[&ka])]));
        let a = world.clone("a");
        branch(
            &world,
            &a,
            "scratch",
            &[(POLICY, "[branches.scratch]\n")],
            false,
        );
        let own = format!("{}[branches.own]\n", signer_tables(&[("box", &[&kb])]));
        branch(&world, &a, "own", &[(POLICY, &own)], false);
        let unsigned = "[branches.unsigned]\nremote = \"origin\"\n";
        branch(&world, &a, "unsigned", &[(POLICY, unsigned)], true);
        let mut runs = signed(&kit, &world, &a, ("box", &ka), ("a:test", "main"));
        runs.extend(signed(&kit, &world, &a, ("box", &kb), ("b:test", "own")));
        let git = host(&world, &a);
        assert_eq!(counted(&git, "main", &runs), ["a:test"]);
        assert_eq!(git.remote("scratch").unwrap(), None);
        assert!(counted(&git, "scratch", &runs).is_empty());
        assert_eq!(git.remote("own").unwrap(), None);
        // With no remote it has no address, so the reading computer's own key
        // alone counts there.
        assert!(counted(&git, "own", &runs).is_empty());
        let itself = host_signing(&world, &a, Some(signing(kit.state(), "box", &kb)));
        assert_eq!(counted(&itself, "own", &runs), ["b:test"]);
        let signs: Vec<bool> = ["main", "scratch", "own", "unsigned"]
            .iter()
            .map(|b| git.counts_signed(b).unwrap())
            .collect();
        assert_eq!(signs, [true, false, false, false]);
    })
}

/// A host whose settings name no signing key signs no result of a branch
/// that counts signed ones, and says why; with no result there is nothing
/// to sign.
#[test]
fn a_host_with_no_signing_key_signs_nothing_and_says_so() {
    crate::in_kit(|kit, _| {
        let world = under(&kit, "bg-unsigned", &signers_policy(&[("box", &[&key()])]));
        let git = host(&world, &world.clone("a"));
        let line = to_line(&passed_on("a:test", "main"));
        let err = format!("{:#}", git.sign("main", &line).unwrap_err());
        assert!(err.contains("[signing]") && err.contains("main"), "{err}");
        assert!(git.sign("main", b"").unwrap().is_empty());
        assert_eq!(world.remotes.made("push"), 0);
    })
}

/// A binding for branch protection reads no key, so no run counts through
/// it, its own host's among them, and it signs nothing; it still says which
/// remote a branch is on.
#[test]
fn a_binding_for_protection_verifies_and_signs_nothing() {
    crate::in_kit(|kit, _| {
        let k = key();
        let world = under(&kit, "bg-guarding", &signers_policy(&[("box", &[&k])]));
        let a = world.clone("a");
        let runs = signed(&kit, &world, &a, ("box", &k), ("a:test", "main"));
        let as_box = Signing {
            signer: "box".into(),
            key: kit.state().join("no-such-key"),
        };
        let git = host_signing(&world, &a, Some(as_box)).guarding();
        let main = ref_at(&a, "refs/heads/main").unwrap();
        assert_eq!(git.remote("main").unwrap().as_deref(), Some("origin"));
        assert!(counted(&git, "main", &runs).is_empty());
        assert!(!git.lists_own("main", &main).unwrap());
        let line = to_line(&passed_on("a:test", "main"));
        assert!(git.sign("main", &line).is_err());
        assert_eq!(lists_read(&git), 0);
    })
}

/// The host's own `main`, the default branch, holds a policy this sluice
/// refuses where the routing reads it, its `remote` no remote's name.
/// `main` is refused in the policy's words, alone, and `bolt/a` is on
/// origin as before and reads its signed runs.
#[test]
fn a_refused_main_hides_no_other_branch() {
    crate::in_kit(|kit, _| {
        let k = key();
        let policy = signers_policy(&[("box", &[&k])])
            .replace("[branches.release]", "[branches.\"bolt/*\"]");
        let world = at_shop(&kit, "bg-refused-main", &policy);
        let main = world.on_origin("refs/heads/main").unwrap();
        world.origin.set_ref("refs/heads/bolt/a", &main);
        let a = world.clone("a");
        a.set_ref("refs/heads/bolt/a", &main);
        let runs = signed(&kit, &world, &a, ("box", &k), ("a:test", "bolt/a"));
        let refused = policy.replacen("remote = \"origin\"", "remote = 1", 1);
        let own = commit_over(&a, &main, &[(POLICY, &refused)]);
        a.set_ref("refs/heads/main", &own);

        let git = host(&world, &a);
        for said in [
            format!("{:#}", git.remote("main").unwrap_err()),
            format!("{:#}", git.verified("main", &runs).unwrap_err()),
        ] {
            assert!(
                said.contains("remote must be the name of a git remote"),
                "{said}"
            );
        }
        assert_eq!(git.remote("bolt/a").unwrap().as_deref(), Some("origin"));
        assert!(git.counts_signed("bolt/a").unwrap());
        assert_eq!(counted(&git, "bolt/a", &runs), ["a:test"]);
    })
}

/// The host's own `main`, moved past the protection, holds a policy sluice
/// refuses whole, a `[[checkout.cache]]` table, while origin's `main` names
/// `[signers.box]`. `main` is still on origin, and the host's runs, signed
/// as box, count by the key origin's policy names. Once origin's own policy
/// is refused so, no run is read, and why names the branch, the remote and
/// the revision.
#[test]
fn a_host_whose_own_main_is_refused_counts_the_remotes_signers() {
    crate::in_kit(|kit, _| {
        let k = key();
        let policy = signers_policy(&[("box", &[&k])]);
        let world = under(&kit, "bg-own-main-refused", &policy);
        let a = world.clone("a");
        let theirs = ref_at(&a, "refs/remotes/origin/main").unwrap();
        let cache = format!("{policy}{CACHE}");
        let own = commit_over(&a, &theirs, &[(POLICY, &cache)]);
        a.set_ref("refs/heads/main", &own);
        let runs = signed(&kit, &world, &a, ("box", &k), ("a:test", "main"));
        let git = host_signing(&world, &a, Some(signing(kit.state(), "box", &k)));
        assert_eq!(git.remote("main").unwrap().as_deref(), Some("origin"));
        assert!(git.counts_signed("main").unwrap());
        assert!(git.lists_own("main", &theirs).unwrap());
        assert_eq!(counted(&git, "main", &runs), ["a:test"]);

        let refused = world.moved("main", &[(POLICY, &cache)]);
        world.fetch(&a, &[TRACKING]);
        let said = format!("{:#}", git.verified("main", &runs).unwrap_err());
        assert!(
            said.contains(&format!("main's policy on origin at {refused}")),
            "{said}"
        );
    })
}

/// `each-claim-that-timber-signs-names-its-repository-and-its-component@073e6f40211d`,
/// for sluice's own records: a host names the repository of the branch's
/// remote in what it signs, however the remote is written, and a clone of
/// another repository that lists the same key counts none of it.
#[test]
fn a_hosts_result_counts_only_in_the_repository_that_it_names() {
    crate::in_kit(|kit, _| {
        let k = key();
        let policy = signers_policy(&[("box", &[&k])]);
        let clone = |name: &str, address: &str| {
            let world = under(&kit, name, &policy).at(address);
            let a = world.clone("a");
            (world, a)
        };
        let (shop, a) = clone("bg-shop", "git@github.com:acme/shop.git");
        let (same, b) = clone("bg-shop-too", "https://github.com/Acme/Shop");
        let (site, c) = clone("bg-site", "https://github.com/acme/site.git");
        let runs = signed(&kit, &shop, &a, ("box", &k), ("a:test", "main"));
        let body = envelope(&runs[0]).body().unwrap();
        let body: serde_json::Value = serde_json::from_slice(&body).unwrap();
        assert_eq!(
            body["predicate"]["configuration"][1]["annotations"]["repository"],
            "https://github.com/acme/shop"
        );
        assert_eq!(counted(&host(&shop, &a), "main", &runs), ["a:test"]);
        assert_eq!(counted(&host(&same, &b), "main", &runs), ["a:test"]);
        assert!(counted(&host(&site, &c), "main", &runs).is_empty());
        // On a path of the computer's own a repository has no address, which
        // its results say, and none of a repository that has one counts there.
        let local = under(&kit, "bg-path", &policy);
        let d = local.clone("a");
        assert!(counted(&host(&local, &d), "main", &runs).is_empty());
        let none = signed(&kit, &local, &d, ("box", &k), ("a:test", "main"));
        let itself = host_signing(&local, &d, Some(signing(kit.state(), "box", &k)));
        assert_eq!(counted(&itself, "main", &none), ["a:test"]);
        assert!(counted(&host(&shop, &a), "main", &none).is_empty());
    })
}

/// Two repositories on paths, whose policies list the same two keys, take none
/// of each other's runs: with no address on either side a run counts by the
/// reading computer's own key alone, and by no key on a computer with none.
#[test]
fn two_repositories_with_no_address_take_none_of_each_others_runs() {
    crate::in_kit(|kit, _| {
        let (ka, kb) = (key(), key());
        let policy = signers_policy(&[("a", &[&ka]), ("b", &[&kb])]);
        let shop = under(&kit, "bg-path-shop", &policy);
        let site = under(&kit, "bg-path-site", &policy);
        let (at_shop, at_site) = (shop.clone("a"), site.clone("b"));
        let runs = signed(&kit, &shop, &at_shop, ("a", &ka), ("a:test", "main"));
        let as_b = host_signing(&site, &at_site, Some(signing(kit.state(), "b", &kb)));
        assert!(counted(&as_b, "main", &runs).is_empty());
        assert!(counted(&host(&site, &at_site), "main", &runs).is_empty());
        // A run that the reading computer's own key signed counts.
        let as_a = host_signing(&site, &at_site, Some(signing(kit.state(), "a", &ka)));
        assert_eq!(counted(&as_a, "main", &runs), ["a:test"]);
    })
}

/// A computer whose git settings send `acme/shop` to `acme/site` signs nothing
/// for it and reads no result as its own, before any is there too, and says
/// both addresses and the setting. Settings that only change the way, and those
/// set right again, change nothing: they are read afresh each pass.
#[test]
fn a_host_whose_git_reaches_another_repository_signs_and_counts_nothing() {
    crate::in_kit(|kit, _| {
        let k = key();
        let world = at_shop(&kit, "bg-elsewhere", &signers_policy(&[("box", &[&k])]));
        let a = world.clone("a");
        let runs = signed(&kit, &world, &a, ("box", &k), ("a:test", "main"));
        let git = host_signing(&world, &a, Some(signing(kit.state(), "box", &k)));
        let line = to_line(&passed_on("b:test", "main"));
        let config = a.git_dir().join("config");
        let own = std::fs::read_to_string(&config).unwrap();
        for key in ["insteadOf", "pushInsteadOf"] {
            a.config(&format!(
                "[url \"git@github.com:acme/site\"]\n\t{key} = https://github.com/acme/shop\n"
            ));
            git.next_pass();
            for refused in [
                git.sign("main", &line).unwrap_err(),
                git.verified("main", &runs).unwrap_err(),
                git.verified("main", &[]).unwrap_err(),
            ] {
                let said = format!("{refused:#}");
                for part in [
                    "main",
                    "https://github.com/acme/shop",
                    "https://github.com/acme/site",
                    &format!("acme/site.{key} = "),
                ] {
                    assert!(said.contains(part), "{part} is not in: {said}");
                }
            }
            std::fs::write(&config, &own).unwrap();
            git.next_pass();
            assert_eq!(counted(&git, "main", &runs), ["a:test"]);
        }
        a.config("[url \"git@github.com:\"]\n\tinsteadOf = https://github.com/\n");
        git.next_pass();
        let same = git.sign("main", &line).unwrap();
        assert_eq!(counted(&git, "main", &same), ["b:test"]);
        assert_eq!(counted(&git, "main", &runs), ["a:test"]);
    })
}

/// A computer whose remote is a name from its SSH settings signs as the host
/// that ssh says and counts what a computer with that host's own address
/// signed, a workflow's by the repository of that host too. Where ssh cannot
/// say, it signs and counts nothing, and says the name.
#[test]
fn a_remote_at_an_ssh_alias_is_the_repository_that_ssh_says() {
    crate::in_kit(|kit, _| {
        let k = key();
        let policy = signers_policy(&[("box", &[&k])]);
        let shop = at_shop(&kit, "bg-ssh-shop", &policy);
        let a = shop.clone("a");
        let runs = signed(&kit, &shop, &a, ("box", &k), ("a:test", "main"));
        let work = under(&kit, "bg-ssh-work", &policy).at("git@gh-work:acme/shop");
        work.remotes.alias("gh-work", "github.com", 22);
        let b = work.clone("b");
        let git = host_signing(&work, &b, Some(signing(kit.state(), "box", &k)));
        assert_eq!(counted(&git, "main", &runs), ["a:test"]);
        let own = git
            .sign("main", &to_line(&passed_on("b:test", "main")))
            .unwrap();
        assert_eq!(counted(&host(&shop, &a), "main", &own), ["b:test"]);

        work.remotes.no_ssh("gh-work");
        git.next_pass();
        let said = format!("{:#}", git.verified("main", &runs).unwrap_err());
        assert!(said.contains("which host `gh-work` is"), "{said}");

        let workflow = ".github/workflows/action.yaml";
        let forge =
            under(&kit, "bg-ssh-forge", &forge_policy(workflow)).at("git@gh-work:acme/shop");
        forge.remotes.alias("gh-work", "github.com", 22);
        let c = forge.clone("c");
        let signers = host(&forge, &c).signers_of("main").unwrap();
        let ours = Identity::workflow("acme", "shop", workflow, "refs/heads/main");
        assert!(
            matches!(&signers["forge"], SignerKey::Keyless(Some(it)) if *it == ours),
            "{signers:?}"
        );
    })
}

/// What a fetch brought from another repository counts for no signed result
/// after the settings are right again, until a whole fetch goes to the
/// remote's own. While they are wrong, no push of sluice's goes there.
#[test]
fn a_copy_fetched_from_another_repository_counts_nothing_until_the_next_fetch() {
    crate::in_kit(|kit, _| {
        let k = key();
        let policy = signers_policy(&[("box", &[&k])]);
        let world = at_shop(&kit, "bg-copy", &policy);
        let a = world.clone("a");
        let runs = signed(&kit, &world, &a, ("box", &k), ("a:test", "main"));
        let git = host(&world, &a);
        assert_eq!(counted(&git, "main", &runs), ["a:test"]);
        let site = "https://github.com/acme/site.git";
        world.remotes.serve(site, world.origin.path());
        let config = a.git_dir().join("config");
        let own = std::fs::read_to_string(&config).unwrap();
        a.config(&format!("[url \"{site}\"]\n\tinsteadOf = {SHOP}\n"));
        floor_passes();
        git.fetch_work("main").unwrap();
        assert_eq!(world.remotes.last_reached(), site);
        let pushes = world.remotes.made("push");
        let head = ref_at(&a, "refs/heads/main").unwrap();
        let said = format!("{:#}", git.publish_head("main", &head).unwrap_err());
        assert!(said.contains("https://github.com/acme/site"), "{said}");
        assert_eq!(world.remotes.made("push"), pushes, "no push was made");

        std::fs::write(&config, &own).unwrap();
        git.next_pass();
        let said = format!("{:#}", git.verified("main", &runs).unwrap_err());
        assert!(said.contains("the last fetch is not known"), "{said}");
        floor_passes();
        git.fetch_work("main").unwrap();
        assert_eq!(counted(&git, "main", &runs), ["a:test"]);
    })
}

/// sluice host starts again after a fetch brought another repository's copy and
/// the settings were set right: what it knew of that fetch is gone. A whole
/// fetch of the remote comes before it signs or counts a result, one for all
/// the branches there, and where none can be made it does neither. An act's ask
/// takes no answer from before the start.
#[test]
fn a_host_that_starts_again_fetches_whole_before_it_signs_or_counts() {
    crate::in_kit(|kit, _| {
        let k = key();
        let policy = signers_policy(&[("box", &[&k])]);
        let world = at_shop(&kit, "bg-again", &policy);
        let a = world.clone("a");
        branch(&world, &a, "release", &[("r", "1")], true);
        let runs = signed(&kit, &world, &a, ("box", &k), ("a:test", "main"));
        let site = under(&kit, "bg-again-site", &policy);
        let foreign = site.moved("main", &[("site", "1")]);
        let address = "https://github.com/acme/site.git";
        world.remotes.serve(address, site.origin.path());
        let own = ref_at(&a, "refs/remotes/origin/main").unwrap();
        let config = a.git_dir().join("config");
        let right = std::fs::read_to_string(&config).unwrap();
        let line = to_line(&passed_on("b:test", "main"));
        let common = LocalRefs::open(a.path()).unwrap().common_dir().unwrap();
        // A fetch of the other repository, the settings right again after it,
        // and a start of sluice host within the floor.
        let again = || {
            a.config(&format!("[url \"{address}\"]\n\tinsteadOf = {SHOP}\n"));
            floor_passes();
            host(&world, &a).fetch_work("main").unwrap();
            let held = ref_at(&a, "refs/remotes/origin/main");
            assert_eq!(held.as_ref(), Some(&foreign));
            std::fs::write(&config, &right).unwrap();
            starts_again(&common, "origin");
            (
                host_signing(&world, &a, Some(signing(kit.state(), "box", &k))),
                world.remotes.made("fetch"),
            )
        };
        let main = || ref_at(&a, "refs/remotes/origin/main").unwrap();

        let (git, fetches) = again();
        assert_eq!(counted(&git, "main", &runs), ["a:test"]);
        assert_eq!(main(), own, "the remote's own copy");
        assert_eq!(counted(&git, "release", &runs), ["a:test"]);
        git.sign("main", &line).unwrap();
        assert_eq!(world.remotes.made("fetch"), fetches + 1);

        let (git, fetches) = again();
        git.sign("main", &line).unwrap();
        assert_eq!(
            (main(), world.remotes.made("fetch")),
            (own.clone(), fetches + 1)
        );

        let (git, fetches) = again();
        git.fetch_work("main").unwrap();
        assert_eq!(
            (main(), world.remotes.made("fetch")),
            (own.clone(), fetches + 1)
        );

        let (git, _) = again();
        out_of_reach(&world, || {
            for refused in [
                git.sign("main", &line).unwrap_err(),
                git.verified("main", &runs).unwrap_err(),
                git.verified("main", &[]).unwrap_err(),
            ] {
                assert!(read_refused(&refused).is_some(), "{refused:#}");
            }
        });
        floor_passes();
        assert_eq!(counted(&git, "main", &runs), ["a:test"]);
    })
}

/// A read of a host that starts again counts results from the copy as it is and
/// asks the remote nothing, out of reach too; a signature by the same binding
/// has its fetch first.
#[test]
fn a_read_of_a_host_that_starts_again_asks_its_remote_nothing() {
    crate::in_kit(|kit, _| {
        let k = key();
        let world = at_shop(&kit, "bg-read", &signers_policy(&[("box", &[&k])]));
        let a = world.clone("a");
        let runs = signed(&kit, &world, &a, ("box", &k), ("a:test", "main"));
        let common = LocalRefs::open(a.path()).unwrap().common_dir().unwrap();
        starts_again(&common, "origin");
        let calls = world.remotes.calls().len();
        let git = host_signing(&world, &a, Some(signing(kit.state(), "box", &k)));
        git.reads();
        assert_eq!(counted(&git, "main", &runs), ["a:test"]);
        out_of_reach(&world, || {
            assert_eq!(counted(&git, "main", &runs), ["a:test"]);
        });
        assert_eq!(world.remotes.calls().len(), calls, "a read makes no call");
        let fetches = world.remotes.made("fetch");
        git.sign("main", &to_line(&passed_on("b:test", "main")))
            .unwrap();
        assert_eq!(world.remotes.made("fetch"), fetches + 1);
    })
}

/// Beside a new result, one that an older sluice signed with no `repository`,
/// and one signed when the repository had another address, count for nothing
/// and hide nothing, in either order.
#[test]
fn an_older_result_counts_for_nothing_beside_a_new_one() {
    crate::in_kit(|kit, _| {
        let k = key();
        let policy = signers_policy(&[("box", &[&k])]);
        let world = at_shop(&kit, "bg-older", &policy);
        let a = world.clone("a");
        let new = signed(&kit, &world, &a, ("box", &k), ("new:test", "main"));
        let mut older = signed(&kit, &world, &a, ("box", &k), ("older:test", "main"));
        let body = envelope(&older[0]).body().unwrap();
        let mut body: serde_json::Value = serde_json::from_slice(&body).unwrap();
        let executor = &mut body["predicate"]["configuration"][1]["annotations"];
        let executor = executor.as_object_mut().unwrap();
        executor.remove("repository").expect("the field");
        let body = serde_json::to_vec(&body).unwrap();
        let mut unnamed = Envelope::new(IN_TOTO, &body);
        ssh::sign(&mut unnamed, "box", &k).unwrap();
        older = signed_runs(unnamed);

        let earlier = under(&kit, "bg-earlier", &policy).at("https://github.com/acme/store");
        let b = earlier.clone("b");
        let moved = signed(&kit, &earlier, &b, ("box", &k), ("moved:test", "main"));
        assert_eq!(counted(&host(&earlier, &b), "main", &moved), ["moved:test"]);

        let mut runs = [older, new, moved].concat();
        let git = host(&world, &a);
        assert_eq!(counted(&git, "main", &runs), ["new:test"]);
        runs.reverse();
        assert_eq!(counted(&host(&world, &a), "main", &runs), ["new:test"]);
    })
}

/// A run that a `github` signer's workflow signed is verified from its record
/// alone, by the identity that the branch's policy and remote name. One that
/// holds no material counts for nothing, and so does every run where the remote
/// is no repository on GitHub.
#[test]
fn a_github_signers_run_counts_only_with_its_own_bundle() {
    crate::in_kit(|kit, _| {
        let workflow = ".github/workflows/action.yaml";
        let world = under(&kit, "bg-forge", &forge_policy(workflow))
            .at("https://github.com/prefix-dev/sigstore-example.git");
        let a = world.clone("a");
        let run = bundled_run("forge", PUBLIC_GOOD.as_bytes()).unwrap();
        let git = host(&world, &a);
        assert!(counted(&git, "main", std::slice::from_ref(&run)).is_empty());
        let signers = git.signers_of("main").unwrap();
        let SignerKey::Keyless(Some(identity)) = &signers["forge"] else {
            panic!("{signers:?}");
        };
        let ours = Identity::workflow(
            "prefix-dev",
            "sigstore-example",
            workflow,
            "refs/heads/main",
        );
        assert_eq!(*identity, ours);
        // The signature holds, and what is left to refuse is that the
        // recorded statement is of a package.
        let read =
            crate::signing::runs::verify("forge", &signers["forge"], Reader::default(), &run);
        let said = format!("{:#}", read.unwrap_err());
        assert!(said.contains("the signed statement is no run's"), "{said}");
        let unnamed = SignedRun {
            material: None,
            ..run.clone()
        };
        assert!(counted(&git, "main", &[unnamed]).is_empty());

        // The same workflow's file in another repository is another signer, so
        // the true signature of the first one's run counts for nothing there.
        let shop = at_shop(&kit, "bg-forge-shop", &forge_policy(workflow));
        let c = shop.clone("c");
        let git = host(&shop, &c);
        let ours = git.signers_of("main").unwrap();
        let read = crate::signing::runs::verify("forge", &ours["forge"], Reader::default(), &run);
        let said = format!("{:#}", read.unwrap_err());
        assert!(said.contains("prefix-dev/sigstore-example"), "{said}");
        assert!(counted(&git, "main", std::slice::from_ref(&run)).is_empty());

        let elsewhere = under(&kit, "bg-forge-none", &forge_policy(workflow))
            .at("https://git.example.com/acme/widgets.git");
        let b = elsewhere.clone("b");
        let git = host(&elsewhere, &b);
        let signers = git.signers_of("main").unwrap();
        assert!(
            matches!(signers["forge"], SignerKey::Keyless(None)),
            "{signers:?}"
        );
        assert!(counted(&git, "main", &[run]).is_empty());
    })
}

/// Each bundle that the forge tests hold goes into the store with the results
/// of a run, and is verified again from the events that the store gives
/// alone, as a computer that never saw its artifact does: it is the envelope
/// that the bundle gave. With one character of its certificate changed it
/// counts for nothing.
#[test]
fn a_workflows_signature_is_verified_again_from_the_events_alone() {
    use crate::profiles::github::keyless::{envelope_of, verify};
    use sluice_core::machine::log::results::{agent_run, signed_of, AgentRun};
    let public_good = Identity::workflow(
        "prefix-dev",
        "sigstore-example",
        ".github/workflows/action.yaml",
        "refs/heads/main",
    );
    let issued_to = |uri: &str| Identity {
        uri: uri.into(),
        issuer: None,
    };
    // Sluice carries no root of the staging instance, so its bundle is
    // refused before it goes in as well as after.
    let bundles = [
        ("public-good", public_good, true),
        ("github", issued_to("https://dotcom.releases.github.com"), true),
        (
            "staging",
            issued_to(
                "https://github.com/sigstore-conformance/extremely-dangerous-public-oidc-beacon/.github/workflows/extremely-dangerous-oidc-beacon.yml@refs/heads/main",
            ),
            false,
        ),
    ];
    over_a_store("bg-proof", move |_, a, run| {
        for (name, identity, counts) in &bundles {
            let path = Path::new(env!("CARGO_MANIFEST_DIR"))
                .join("tests/profiles/forge")
                .join(format!("{name}.sigstore.json"));
            let bundle = std::fs::read_to_string(path).unwrap();
            run(a, &|s, _| {
                let signed = bundled_run("forge", bundle.as_bytes()).unwrap();
                let at = ref_at(a, "refs/heads/main").unwrap();
                let line = ResultLine {
                    combination: at,
                    ..passed_on("a:test", "bolt/x")
                };
                let executor = line.executor.clone().unwrap();
                let of = AgentRun {
                    repository: "o/r",
                    branch: "bolt/x",
                    has_remote: true,
                    host: "one",
                    id: name,
                    executor: &executor,
                    never_cached: &[],
                };
                let (events, files) = agent_run(of, &[line], &[signed]);
                s.seams().state.note(events, files).unwrap();
            });
            let held = std::cell::RefCell::new(None);
            run(a, &|_, stores| {
                let events = stores.events(&Drive::local()).unwrap();
                let mut signed = events
                    .into_iter()
                    .filter(|(n, _)| n == "v8.RunResultSigned");
                let (_, newest) = signed.next_back().expect("the signature is in the store");
                let event = serde_json::from_value(newest).unwrap();
                *held.borrow_mut() = Some(signed_of(&event));
            });
            let read = held.into_inner().unwrap();
            let left = envelope_of("forge", bundle.as_bytes()).unwrap();
            let again = envelope(&read);
            assert_eq!(again, left, "{name}");
            let whole = verify(&again, identity).map_err(|e| format!("{e:#}"));
            assert_eq!(whole.is_ok(), *counts, "{name}: {whole:?}");

            let mut material = read.material.clone().unwrap();
            let certificate = &mut material["verificationMaterial"]["certificate"]["rawBytes"];
            let mut bytes = certificate.as_str().expect("a certificate").to_string();
            let middle = bytes.len() / 2;
            let other = match bytes.as_bytes()[middle] {
                b'A' => "B",
                _ => "A",
            };
            bytes.replace_range(middle..=middle, other);
            *certificate = bytes.into();
            let changed = SignedRun {
                material: Some(material),
                ..read
            };
            let key = SignerKey::Keyless(Some(identity.clone()));
            let said = crate::signing::runs::verify("forge", &key, Reader::default(), &changed)
                .unwrap_err();
            assert!(
                !format!("{said:#}").contains("is no run's"),
                "{name}: the signature is refused, and not what it signs: {said:#}"
            );
        }
    });
}

/// `each-host-reads-a-shared-branchs-records-while-another-is-unreachable`:
/// an ask the remote refuses leaves every branch on it read as last
/// fetched, and says why: the remote, what the ask asked and git's words;
/// an ask within the wait gets that refusal too, and the next that reaches
/// the remote after the wait ends it. A branch on no remote is never stale.
#[test]
fn a_refused_ask_is_stale_with_why() {
    crate::in_kit(|kit, _| {
        let world = under(&kit, "bg-refused", &signers_policy(&[("box", &[&key()])]));
        let a = world.clone("a");
        branch(&world, &a, "release", &[("notes", "r\n")], true);
        branch(
            &world,
            &a,
            "scratch",
            &[(POLICY, "[branches.scratch]\n")],
            false,
        );
        let all: Vec<String> = ["main", "release", "scratch"].map(String::from).into();
        let git = host(&world, &a);
        git.fetch_work("main").unwrap();
        assert_eq!(git.stale("main"), None);
        assert!(git.stale_of(&all).is_empty());
        let tracked = ref_at(&a, "refs/remotes/origin/main");
        let moved = world.moved("main", &[("moved", "on the remote\n")]);
        floor_passes();
        let (asked, stale, again) = out_of_reach(&world, || {
            let asked = git.fetch_work("main");
            (asked, git.stale("main"), git.fetch_work("main"))
        });
        let stale = stale.expect("a stale read");
        assert_eq!(stale.remote, "origin");
        assert_eq!(stale.asked, "every branch and sluice's records");
        assert!(
            stale
                .said
                .contains("does not appear to be a git repository"),
            "{stale:?}"
        );
        for (e, said) in [(asked, "the ask's refusal"), (again, "the wait's refusal")] {
            let e = e.unwrap_err();
            assert_eq!(read_refused(&e), Some(&stale), "{said}");
        }
        let of = git.stale_of(&all);
        assert_eq!(of.keys().collect::<Vec<_>>(), ["main", "release"]);
        assert!(of.values().all(|r| *r == stale), "{of:?}");
        assert_eq!(ref_at(&a, "refs/remotes/origin/main"), tracked);

        floor_passes();
        git.fetch_work("main").unwrap();
        assert_eq!(git.stale("main"), None);
        assert!(git.stale_of(&all).is_empty());
        assert_eq!(ref_at(&a, "refs/remotes/origin/main"), Some(moved));
    })
}

/// What another binding's last ask was refused with is said of its branches
/// until the next seed; where this one's own ask was refused, its own
/// refusal is what is said.
#[test]
fn a_seeded_refusal_is_stale_until_the_next_seed() {
    crate::in_kit(|kit, _| {
        let (world, a, _b) = two_hosts(&kit, "bg-seeded");
        let git = host(&world, &a);
        let refused = ReadRefused {
            remote: "origin".into(),
            asked: "every branch and sluice's records".into(),
            said: "fatal: the remote hung up".into(),
            note: None,
        };
        let seeded = BTreeMap::from([("main".to_string(), refused.clone())]);
        git.seed(seeded.clone());
        assert_eq!(git.stale("main"), Some(refused.clone()));
        assert_eq!(git.stale("bolt/x"), None);
        let all = ["main".to_string(), "bolt/x".to_string()];
        assert_eq!(git.stale_of(&all), seeded);
        let own = out_of_reach(&world, || {
            git.fetch_work("main").unwrap_err();
            git.stale("main").expect("a stale read")
        });
        assert_ne!(own, refused);
        assert!(own.said.contains("does not appear to be"), "{own:?}");
        floor_passes();
        git.fetch_work("main").unwrap();
        assert_eq!(git.stale("main"), Some(refused));
        git.seed(BTreeMap::new());
        assert_eq!(git.stale("main"), None);
    })
}

/// `a-host-fetches-only-for-an-act-even-under-load@c0d95988d7a2`: a round's
/// read of a branch reads its remote, its signers and its landings as the
/// last ask fetched them: a key that another host's landing listed since
/// counts after the next ask, and no read fetches it.
#[test]
fn a_rounds_read_fetches_nothing() {
    crate::in_kit(|kit, _| {
        let (ka, kb) = (key(), key());
        let world = at_shop(&kit, "bg-round", &signers_policy(&[("box", &[&ka])]));
        let a = world.clone("a");
        let runs = signed(&kit, &world, &a, ("box", &kb), ("b:test", "main"));
        let git = host(&world, &a);
        git.fetch_work("main").unwrap();
        let later = signers_policy(&[("box", &[&ka, &kb])]);
        world.moved("main", &[(POLICY, &later)]);
        floor_passes();
        let before = world.remotes.calls().len();
        git.next_pass();
        assert!(counted(&git, "main", &runs).is_empty(), "as last fetched");
        assert!(git.counts_signed("main").unwrap());
        assert_eq!(git.highest_landing("main").unwrap(), None);
        assert_eq!(world.remotes.calls().len(), before, "no read fetched");
        git.fetch_work("main").unwrap();
        assert_eq!(counted(&git, "main", &runs), ["b:test"]);
    })
}

/// `a-host-fetches-only-for-an-act-even-under-load@c0d95988d7a2`: ten
/// minutes of reads every 100 milliseconds, of each branch's remote, its
/// revision as held, its signed runs, whether this host's own count, its
/// highest landing and its staleness, call no remote; twenty asks within a
/// floor make one call, and asks a floor apart one each.
#[test]
fn reads_call_no_remote() {
    crate::in_kit(|kit, _| {
        let k = key();
        let list: &[(&str, &[&PrivateKey])] = &[("box", &[&k])];
        let (world, a) = branches_on_origin(&kit, "bg-under-load", list, list);
        let runs = signed(&kit, &world, &a, ("box", &k), ("a:test", "main"));
        let git = host_signing(&world, &a, Some(signing(kit.state(), "box", &k)));
        git.fetch_work("main").unwrap();
        let at = ref_at(&a, "refs/remotes/origin/main").unwrap();
        let calls = || world.remotes.calls().len();
        let before = calls();
        let tenth = std::time::Duration::from_millis(100);
        let mut last = at.clone();
        for n in 0..6000 {
            if n % 600 == 0 {
                last = world.moved("main", &[("moved", &format!("{n}\n"))]);
                git.next_pass();
            }
            for branch in ["main", "release"] {
                assert_eq!(git.remote(branch).unwrap().as_deref(), Some("origin"));
                assert!(git.counts_signed(branch).unwrap());
                assert_eq!(git.verified(branch, &runs).unwrap().concat().len(), 1);
                assert_eq!(git.highest_landing(branch).unwrap(), None);
                assert_eq!(git.stale(branch), None);
            }
            assert!(git.lists_own("main", &at).unwrap());
            let held = Branch::held(&git.branches, "main").unwrap();
            assert_eq!(held.as_ref(), Some(&at), "as last fetched");
            tokio::runtime::Handle::current().block_on(tokio::time::advance(tenth));
        }
        assert_eq!(calls(), before, "{:?}", world.remotes.calls());
        floor_passes();
        for _ in 0..20 {
            git.fetch_work("main").unwrap();
            tokio::runtime::Handle::current()
                .block_on(tokio::time::advance(std::time::Duration::from_millis(400)));
        }
        assert_eq!(calls(), before + 1, "twenty asks within a floor");
        let held = Branch::held(&git.branches, "main").unwrap();
        assert_eq!(held, Some(last), "as the ask fetched it");
        for n in 2..=4 {
            floor_passes();
            git.fetch_work("main").unwrap();
            assert_eq!(calls(), before + n, "asks a floor apart");
        }
    })
}

/// An act's ask brings, in its one fetch, the branch into its tracking ref,
/// every other branch, the work another host submitted and the combinations
/// formed on it.
#[test]
fn an_ask_brings_the_branches_and_the_work_in_one_fetch() {
    crate::in_kit(|kit, _| {
        let (world, a, b) = two_hosts(&kit, "bg-one-fetch");
        let (ga, gb) = (host(&world, &a), host(&world, &b));
        let base = ref_at(&b, "refs/heads/main").unwrap();
        let moved = world.moved("main", &[("moved", "on the remote\n")]);
        let late = world.origin.commit(&[&base], &[("late.txt", "late\n")]);
        world.origin.set_ref("refs/heads/bolt/late", &late);
        let head = b.commit(&[&base], &[("work", "b's\n")]);
        gb.publish_head("main", &head).unwrap();
        let combination = b.commit(&[&base], &[("both", "1 and 2\n")]);
        gb.publish_candidate("main", "c1", &combination).unwrap();
        for rev in [&moved, &late, &head, &combination] {
            assert!(!holds(&a, rev));
        }

        let fetches = world.remotes.made("fetch");
        ga.fetch_work("main").unwrap();
        assert_eq!(world.remotes.made("fetch"), fetches + 1, "one fetch");
        assert_eq!(ref_at(&a, "refs/remotes/origin/main"), Some(moved.clone()));
        assert_eq!(
            ref_at(&a, "refs/remotes/origin/bolt/late"),
            Some(late.clone())
        );
        for rev in [&moved, &late, &head, &combination] {
            assert!(holds(&a, rev));
        }
        assert_eq!(ga.stale("main"), None);
    })
}

/// `a-head-and-a-candidate-are-fetchable-by-every-host-that-can-act-on-them@31f5f6683fe2`:
/// a repository that names `origin` and holds nothing of it is on no remote
/// for `main`, and an ask of `main` calls none; its ask of every remote
/// brings the branch and the work submitted to it in one call.
#[test]
fn a_repository_that_holds_nothing_reads_a_branch_once_it_asks_every_remote() {
    crate::in_kit(|kit, _| {
        let (world, _a, b) = two_hosts(&kit, "bg-every-remote");
        let base = ref_at(&b, "refs/heads/main").unwrap();
        let head = b.commit(&[&base], &[("work", "b's\n")]);
        host(&world, &b).publish_head("main", &head).unwrap();
        let empty = ScratchRepo::new(kit.state(), "bg-every-remote-empty");
        empty.config(&format!(
            "[remote \"origin\"]\n\turl = {}\n",
            world.origin.path().display()
        ));
        let git = host(&world, &empty);
        assert_eq!(git.remote("main").unwrap(), None);
        let before = world.remotes.made("fetch");
        Branch::ask(&git.branches, "main").unwrap();
        assert_eq!(world.remotes.made("fetch"), before, "no remote to ask");

        Branch::ask_every_remote(&git.branches).unwrap();
        assert_eq!(world.remotes.made("fetch"), before + 1, "one call");
        assert_eq!(git.remote("main").unwrap().as_deref(), Some("origin"));
        assert!(holds(&empty, &head));
    })
}

/// A combination is fetched by its own ref alone, into the ref that an ask
/// fills; one the remote does not hold fetches nothing and is no failure.
#[test]
fn a_combination_is_fetched_by_its_own_ref() {
    crate::in_kit(|kit, _| {
        let (world, a, b) = two_hosts(&kit, "bg-one-combination");
        let base = ref_at(&b, "refs/heads/main").unwrap();
        let rev = b.commit(&[&base], &[("both", "1 and 2\n")]);
        let other = b.commit(&[&base], &[("both", "1 and 3\n")]);
        let gb = host(&world, &b);
        gb.publish_candidate("main", "c1", &rev).unwrap();
        gb.publish_candidate("main", "c2", &other).unwrap();
        let git = host(&world, &a);
        git.fetch_candidate("main", "c1").unwrap();
        git.fetch_candidate("main", "c9").unwrap();
        let copy = |id: &str| {
            let name = format!("refs/sluice-fetched/origin/combinations/main/{id}");
            ref_at(&a, &name)
        };
        assert_eq!(copy("c1"), Some(rev.clone()));
        assert!(holds(&a, &rev));
        assert_eq!((copy("c2"), copy("c9")), (None, None));
        assert!(!holds(&a, &other));
    })
}

/// Where the remote no longer holds the branch, an ask is answered all the
/// same, and leaves no revision of the branch to name as the remote's: no
/// signed run counts for it, and its landings are those of this host's own
/// ref.
#[test]
fn a_branch_the_remote_lacks_leaves_no_revision_of_it() {
    crate::in_kit(|kit, _| {
        let k = key();
        let world = at_shop(&kit, "bg-no-branch", &signers_policy(&[("box", &[&k])]));
        let a = world.clone("a");
        let runs = signed(&kit, &world, &a, ("box", &k), ("a:test", "main"));
        let git = host(&world, &a);
        assert_eq!(counted(&git, "main", &runs), ["a:test"]);
        gone_from_origin(&world, "refs/heads/main");
        floor_passes();
        git.fetch_work("main").unwrap();
        assert_eq!(git.stale("main"), None);
        assert_eq!(ref_at(&a, "refs/remotes/origin/main"), None);
        assert_eq!(git.remote("main").unwrap().as_deref(), Some("origin"));
        assert!(counted(&git, "main", &runs).is_empty());
        assert_eq!(git.highest_landing("main").unwrap(), None);
    })
}

/// A head on the remote, by this host's push or by its last ask, is pushed
/// no more, and is removed once; one that the remote does not hold is
/// removed with no call.
#[test]
fn a_head_is_pushed_once_and_removed_once() {
    crate::in_kit(|kit, _| {
        let (world, a, b) = two_hosts(&kit, "bg-head-once");
        let (ga, gb) = (host(&world, &a), host(&world, &b));
        let base = ref_at(&a, "refs/heads/main").unwrap();
        let head = a.commit(&[&base], &[("work", "a's\n")]);
        let name = format!("refs/sluice/heads/{head}");
        let pushes = world.remotes.made("push");
        ga.unpublish_head("main", &head).unwrap();
        assert_eq!(world.remotes.made("push"), pushes, "never pushed, no call");
        ga.publish_head("main", &head).unwrap();
        ga.publish_head("main", &head).unwrap();
        assert_eq!(world.remotes.made("push"), pushes + 1, "pushed once");
        assert_eq!(world.on_origin(&name), Some(head.clone()));
        gb.fetch_work("main").unwrap();
        gb.publish_head("main", &head).unwrap();
        assert_eq!(
            world.remotes.made("push"),
            pushes + 1,
            "a head the last ask found is not pushed again"
        );
        gb.unpublish_head("main", &head).unwrap();
        gb.unpublish_head("main", &head).unwrap();
        assert_eq!(world.remotes.made("push"), pushes + 2, "removed once");
        assert_eq!(world.on_origin(&name), None);
        let copy = format!("refs/sluice-fetched/origin/heads/{head}");
        assert_eq!(ref_at(&b, &copy), None);
    })
}

/// A push of a head with no answer is read from the remote: made where the
/// remote holds the head, and otherwise a push with no answer, which names the
/// ref and the head that the remote may hold. A push that the remote declines
/// is no such one. The same head pushed again after each is on the remote.
#[test]
fn a_heads_push_with_no_answer_is_told_apart_from_a_refused_one() {
    crate::in_kit(|kit, _| {
        let unanswered = sluice_seams::push_unanswered;
        let world = at_shop(&kit, "bg-head-unanswered", ON_ORIGIN);
        let a = world.clone("a");
        let git = host(&world, &a);
        let base = ref_at(&a, "refs/heads/main").unwrap();
        let work = |k: &str| {
            let head = a.commit(&[&base], &[("work", k)]);
            let name = format!("refs/sluice/heads/{head}");
            (head, name)
        };
        let pushed_again = |head: &Rev, name: &str| {
            git.publish_head("main", head).unwrap();
            assert_eq!(world.on_origin(name), Some(head.clone()));
            let pushes = world.remotes.made("push");
            git.publish_head("main", head).unwrap();
            assert_eq!(world.remotes.made("push"), pushes, "pushed no more");
        };

        let (head, name) = work("there");
        let pushes = world.remotes.made("push");
        world.remotes.lose_next_answer(true);
        assert!(git.publish_head("main", &head).unwrap(), "it was made");
        assert_eq!(world.remotes.made("push"), pushes + 1, "pushed once");
        pushed_again(&head, &name);

        let (head, name) = work("not there");
        world.remotes.lose_next_answer(false);
        let e = git.publish_head("main", &head).unwrap_err();
        let push = unanswered(&e).expect("no answer");
        assert_eq!((&push.name, &push.head), (&name, &head));
        assert!(format!("{e:#}").contains("origin has no"), "{e:#}");
        assert_eq!(world.on_origin(&name), None);
        pushed_again(&head, &name);

        let (head, name) = work("declined");
        // The fake's hook declines for good, so this head is not pushed again.
        world
            .remotes
            .decline(world.origin.path(), &name, "no such work here");
        let e = git.publish_head("main", &head).unwrap_err();
        assert!(unanswered(&e).is_none(), "{e:#}");
        assert!(format!("{e:#}").contains("no such work here"), "{e:#}");
        assert_eq!(world.on_origin(&name), None);

        // The remote took it, and does not say so when it is read either.
        let (head, name) = work("there, unread");
        world.remotes.lose_next_answer(true);
        world.remotes.refuse(SHOP, "fatal: repository not found");
        let e = git.publish_head("main", &head).unwrap_err();
        let push = unanswered(&e).expect("no answer");
        assert_eq!((&push.name, &push.head), (&name, &head));
        assert_eq!(world.on_origin(&name), Some(head.clone()));
        pushed_again(&head, &name);
    })
}

/// A combination this host never pushed, and the remote does not hold, is
/// removed with no call to the remote; one it pushed is removed with one
/// call, and the copy of the remote's refs no longer holds it. One formed
/// again at another revision replaces the first there, and an id that no
/// ref can hold is refused with no call.
#[test]
fn a_combination_is_pushed_once_and_removed_once() {
    crate::in_kit(|kit, _| {
        let (world, a, _b) = two_hosts(&kit, "bg-combination-once");
        let git = host(&world, &a);
        let base = ref_at(&a, "refs/heads/main").unwrap();
        let rev = a.commit(&[&base], &[("work", "a's\n")]);
        let again = a.commit(&[&base], &[("work", "a's again\n")]);
        let pushes = world.remotes.made("push");
        git.unpublish_candidate("main", "c1").unwrap();
        assert!(git.publish_candidate("main", "c..1", &rev).is_err());
        assert_eq!(world.remotes.made("push"), pushes, "no call");
        git.publish_candidate("main", "c2", &rev).unwrap();
        git.publish_candidate("main", "c2", &rev).unwrap();
        assert_eq!(world.remotes.made("push"), pushes + 1, "pushed once");
        let name = "refs/sluice/combinations/main/c2";
        assert_eq!(world.on_origin(name), Some(rev));
        git.publish_candidate("main", "c2", &again).unwrap();
        assert_eq!(world.remotes.made("push"), pushes + 2, "the other revision");
        assert_eq!(world.on_origin(name), Some(again));
        git.unpublish_candidate("main", "c2").unwrap();
        git.unpublish_candidate("main", "c2").unwrap();
        assert_eq!(world.remotes.made("push"), pushes + 3, "removed once");
        assert_eq!(world.on_origin(name), None);
        let copy = "refs/sluice-fetched/origin/combinations/main/c2";
        assert_eq!(ref_at(&a, copy), None);
    })
}

/// A ref that another host took off the remote since this one's last ask is
/// removed all the same, whether the remote takes the removal or answers
/// that it has no such ref; a removal the remote refuses for a reason of its
/// own fails in its words, and the copy still holds the ref, so the next
/// removal asks again.
#[test]
fn a_ref_the_remote_no_longer_holds_is_removed() {
    crate::in_kit(|kit, _| {
        let (world, a, _b) = two_hosts(&kit, "bg-gone-ref");
        let git = host(&world, &a);
        let base = ref_at(&a, "refs/heads/main").unwrap();
        let rev = a.commit(&[&base], &[("work", "a's\n")]);
        let name = |id: &str| format!("refs/sluice/combinations/main/{id}");
        let copy = |id: &str| {
            let name = format!("refs/sluice-fetched/origin/combinations/main/{id}");
            ref_at(&a, &name)
        };
        for id in ["c1", "c2", "c3"] {
            git.publish_candidate("main", id, &rev).unwrap();
            assert_eq!(copy(id), Some(rev.clone()));
        }
        let lacks = format!(
            "error: unable to delete '{}': remote ref does not exist",
            name("c2")
        );
        let origin = world.origin.path();
        world.remotes.decline(origin, &name("c2"), &lacks);
        for id in ["c1", "c2"] {
            gone_from_origin(&world, &name(id));
            git.unpublish_candidate("main", id).unwrap();
            assert_eq!(copy(id), None, "{id}");
        }
        world
            .remotes
            .decline(origin, &name("c3"), "refs/sluice/ is protected");
        for _ in 0..2 {
            let pushes = world.remotes.made("push");
            let said = format!("{:#}", git.unpublish_candidate("main", "c3").unwrap_err());
            assert!(said.contains("refs/sluice/ is protected"), "{said}");
            assert!(said.contains(&name("c3")), "{said}");
            assert_eq!(world.remotes.made("push"), pushes + 1);
            assert_eq!(copy("c3"), Some(rev.clone()));
        }
    })
}

/// Every push of the state's work to the remote, the lead's and a landing's
/// with it, is of the branch or of a ref under `refs/sluice/`, and of
/// nothing else.
#[test]
fn sluice_pushes_only_the_branch_and_refs_under_refs_sluice() {
    crate::in_kit(|kit, _| {
        let k = key();
        let world = under(&kit, "bg-only-sluice", &signers_policy(&[("box", &[&k])]));
        let a = world.clone("a");
        let git = host_signing(&world, &a, Some(signing(kit.state(), "box", &k)));
        let base = ref_at(&a, "refs/heads/main").unwrap();
        let head = commit_over(&a, &base, &[("work", "a's\n")]);
        git.publish_head("main", &head).unwrap();
        git.fetch_work("main").unwrap();
        git.unpublish_head("main", &head).unwrap();
        git.publish_candidate("main", "c1", &head).unwrap();
        git.unpublish_candidate("main", "c1").unwrap();
        let pushes = world.remotes.made("push");
        assert_eq!(pushes, 4);
        let runs = git
            .sign("main", &to_line(&passed_on("a:test", "main")))
            .unwrap();
        assert_eq!(counted(&git, "main", &runs), ["a:test"]);
        assert_eq!(world.remotes.made("push"), pushes, "a result is not pushed");
        let landing = world.pushed(&a);
        let by = Holder {
            client: "c1".into(),
            host: "box".into(),
            take: 1,
        };
        let took = Branch::take_lead(&landing, "main", &by, Over::Store(&[])).unwrap();
        assert_eq!(took, Taken::Named);
        let landed = Branch::move_to(&landing, "main", &by, &base, &head).unwrap();
        assert_eq!(landed, Landed::Moved);
        let pushed: Vec<String> = world
            .remotes
            .calls()
            .iter()
            .filter(|l| l[0] == "push")
            .flat_map(|l| l.iter().skip_while(|word| *word != "origin").skip(1))
            .map(|refspec| refspec.rsplit(':').next().unwrap().to_string())
            .collect();
        assert!(pushed.len() > pushes + 2, "{pushed:?}");
        assert!(pushed.contains(&"refs/heads/main".to_string()));
        for name in &pushed {
            assert!(
                name == "refs/heads/main" || name.starts_with("refs/sluice/"),
                "sluice pushed {name}"
            );
        }
    })
}

/// A landing on `onto` in `repo` that names the submission `number`.
fn landing(repo: &ScratchRepo, onto: &Rev, number: i64) -> Rev {
    let head = commit_over(repo, onto, &[("work", &format!("{number}\n"))]);
    let commit = LandingCommit {
        tree_of: head.clone(),
        parent: onto.clone(),
        head,
        message: format!("chore(land): #{number} a unit\n\nSluice-Submission: {number}\n"),
    };
    LocalRefs::open(repo.path())
        .unwrap()
        .commit_as(&commit, &Author::sluice())
        .unwrap()
}

/// The highest landing of a branch is the highest that this host's own ref of
/// it and its copy of any branch of the remote name, since those share one
/// count, with no fetch; a branch on no remote has its own ref alone, and one
/// with no landing has none.
#[test]
fn the_highest_landing_is_of_the_branch_and_its_remotes_copy() {
    crate::in_kit(|kit, _| {
        let (world, a, _b) = two_hosts(&kit, "bg-highest");
        let git = host(&world, &a);
        let base = ref_at(&a, "refs/heads/main").unwrap();
        assert_eq!(git.highest_landing("main").unwrap(), None);
        assert_eq!(git.highest_landing("bolt/none").unwrap(), None);
        let three = landing(&a, &base, 3);
        let eight = landing(&a, &three, 8);
        let calls = world.remotes.calls().len();
        for (own, theirs, highest) in [
            (&base, &three, Some(3)),
            (&three, &eight, Some(8)),
            (&eight, &three, Some(8)),
            (&three, &base, Some(3)),
            (&base, &base, None),
        ] {
            a.set_ref("refs/heads/main", own);
            a.set_ref("refs/remotes/origin/main", theirs);
            assert_eq!(git.highest_landing("main").unwrap(), highest);
        }
        a.set_ref("refs/remotes/origin/bolt/x", &eight);
        assert_eq!(git.highest_landing("main").unwrap(), Some(8));
        let policy = [(POLICY, "[branches.scratch]\n")];
        let scratch = commit_over(&a, &base, &policy);
        a.set_ref("refs/heads/scratch", &landing(&a, &scratch, 5));
        a.set_ref("refs/remotes/origin/scratch", &landing(&a, &scratch, 40));
        assert_eq!(git.remote("scratch").unwrap(), None);
        assert_eq!(git.highest_landing("scratch").unwrap(), Some(5));
        assert_eq!(world.remotes.calls().len(), calls, "nothing fetched");
    })
}

/// A policy that keeps `main` and each `bolt/` branch on origin.
const BOLTS: &str = "[tests]\nrunner = \"fake\"\n\n[branches.main]\nremote = \"origin\"\n\n\
     [branches.\"bolt/*\"]\nremote = \"origin\"\n";

/// Runs an act in a clone.
type Run<'a> = dyn Fn(&ScratchRepo, &dyn Fn(&sluice_core::Sluice<'_>, &Stores)) + 'a;

/// Runs `test` with sluice's core over the real refs of a clone of `origin`,
/// which holds `main` and `bolt/x` at one commit, and over a real store.
fn over_a_store(
    name: &'static str,
    test: impl FnOnce(&World, &ScratchRepo, &Run<'_>) + Send + 'static,
) {
    crate::in_kit(move |kit, _| {
        let world = under(&kit, name, BOLTS);
        let main = world.on_origin("refs/heads/main").unwrap();
        let a = world.clone("a");
        world.push(&a, &main, "refs/heads/bolt/x");
        world.fetch(&a, &["+refs/heads/*:refs/remotes/origin/*"]);
        a.set_ref("refs/heads/bolt/x", &main);
        let folder = kit.state().join(format!("{name}-host"));
        std::fs::create_dir_all(&folder).unwrap();
        let stores = Arc::new(Stores::new(
            &folder,
            kit.tasks(),
            sluice_store::drive::SPOKEN,
            crate::store_build(),
        ));
        let fakes = sluice_fakes::Fakes::new();
        // Each call is a process of its own over the refs, on one store.
        let run = |repo: &ScratchRepo, act: &dyn Fn(&sluice_core::Sluice<'_>, &Stores)| {
            let policy = Arc::new(crate::retry::Policy::command().recording());
            let branches = Branches::open_as(repo.path(), None, policy, world.programs())
                .unwrap()
                .through(world.remotes.clone());
            let git = Arc::new(host(&world, repo));
            let of = |g: Arc<BranchGit>| -> Arc<dyn sluice_store::Git> { g };
            let state =
                sluice_store::StoreState::new(stores.clone(), of(git), "o/r", repo.path(), "one");
            let seams = sluice_core::Seams {
                branch: &branches,
                state: &state,
                ..fakes.seams()
            };
            let peer = sluice_core::Peer {
                name: "one".into(),
                repository: "o/r".into(),
                ..sluice_core::Peer::default()
            };
            act(
                &sluice_core::Sluice::new(seams, &fakes.clock).as_peer(peer),
                &stores,
            );
        };
        test(&world, &a, &run);
    })
}

/// The branch `name` as a process that starts now reads it: whether it is one
/// on a remote, and its records.
fn as_read(s: &sluice_core::Sluice<'_>, name: &str) -> (bool, sluice_core::records::BranchDoc) {
    let state = s.seams().state;
    let line = sluice_core::line::Line::load(name, state.read(name).unwrap()).unwrap();
    (state.own(name).unwrap().on_remote, line.doc)
}

/// A branch that was removed from its remote has no ref here, and is still the
/// one that the store has: its end is told, and the same call again gives it.
#[test]
fn a_removed_branch_is_the_one_that_its_remote_had() {
    over_a_store("bg-removed", |world, a, run| {
        let main = ref_at(a, "refs/heads/main").unwrap();
        run(a, &|s, stores| {
            assert!(s.keeps("bolt/x").unwrap());
            let removed = s.remove_branch("bolt/x", "main").unwrap();
            assert_eq!(removed, Ok(main.clone()));
            let events = stores.events(&Drive::local()).unwrap();
            let told = events.iter().find(|(name, _)| name == "v8.BranchDeleted");
            let (_, told) = told.expect("its end is told");
            assert_eq!(told["branch_has_remote"], true);
        });
        assert_eq!(world.on_origin("refs/heads/bolt/x"), None);
        run(a, &|s, _| assert!(as_read(s, "bolt/x").0));
    });
}

/// Once the refs of a branch that is moved aside have gone, and before the end
/// of the move is told, whoever reads the branch finds the move open.
#[test]
fn a_branch_moved_aside_shows_its_open_move() {
    use sluice_core::acts::{set_aside, Aside};
    use sluice_seams::ActCame;
    over_a_store("bg-aside", |_, a, run| {
        let at = ref_at(a, "refs/heads/bolt/x").unwrap();
        run(a, &|s, _| {
            assert!(s.keeps("bolt/x").unwrap());
            let seams = s.seams();
            let by = Holder {
                client: seams.state.client(),
                host: "one".into(),
                take: seams.state.own("bolt/x").unwrap().term.unwrap(),
            };
            let aside = Aside {
                to: "ended/bolt/x".into(),
                at: at.clone(),
            };
            s.act("bolt/x", &set_aside("bolt/x", &aside), &|| {
                let moved = seams.branch.set_aside("bolt/x", &aside.to, &by, &at)?;
                assert!(matches!(moved, Landed::Moved), "{moved:?}");
                assert_eq!(seams.branch.held("bolt/x")?, None);
                let (on_remote, doc) = as_read(s, "bolt/x");
                assert!(on_remote);
                assert_eq!(doc.open_acts.len(), 1);
                Ok(ActCame::done())
            })
            .unwrap();
            assert!(as_read(s, "bolt/x").1.open_acts.is_empty());
        });
    });
}

/// A branch that a person makes is on the remote that the policy names for it
/// before any ref of it is there, so its lead and its making are of one branch.
#[test]
fn a_branch_that_is_made_is_on_the_remote_that_the_policy_names() {
    over_a_store("bg-made", |world, a, run| {
        let main = ref_at(a, "refs/heads/main").unwrap();
        run(a, &|s, _| {
            let made = s.make_branch("bolt/y", "main").unwrap();
            assert_eq!(made, Ok(main.clone()));
            let (on_remote, doc) = as_read(s, "bolt/y");
            assert!(on_remote);
            assert_eq!(doc.made_from.as_deref(), Some("main"));
        });
        assert_eq!(world.on_origin("refs/heads/bolt/y"), Some(main));
    });
}

/// The names of the store's events of branches with a remote.
fn told_on_a_remote(stores: &Stores) -> Vec<String> {
    let events = stores.events(&Drive::local()).unwrap().into_iter();
    let events = events.filter(|(_, args)| args["branch_has_remote"] == true);
    events.map(|(name, _)| name).collect()
}

/// The clone of another person, made before `bolt/x` was on origin.
fn without_the_branch(world: &World) -> ScratchRepo {
    let b = world.clone("b");
    let refs = b.git_dir().join("refs/remotes/origin/bolt");
    let _ = std::fs::remove_dir_all(refs);
    assert_eq!(ref_at(&b, "refs/remotes/origin/bolt/x"), None);
    b
}

/// Leads `bolt/x`, and has a landing of the submission `s1` open there that
/// moves it from `from` to `to`.
fn opens_a_landing(s: &sluice_core::Sluice<'_>, from: &Rev, to: &Rev) {
    assert!(s.keeps("bolt/x").unwrap());
    let state = s.seams().state;
    let read = state.read("bolt/x").unwrap().version;
    let head = to.to_string();
    let passed = serde_json::json!({
        "check": "a:test", "cache_key": "k1", "outcome": "passed",
        "outcome_for_gate": "passed", "not_counted_reason": null, "from_cache": false,
        "never_cached": false, "failed_dependencies": [], "missing_input_file": null,
        "error_message": null, "duration_ms": 9, "attempt_count": 1, "cpu_ms": null,
        "peak_memory_bytes": null, "failed_tests": [], "failed_test_count": 0,
        "quarantined_tests_passed": [], "quarantined_tests_failed": [],
        "test_report_sha256": null,
    });
    let events = [
        (
            "SubmissionNumberingStarted",
            serde_json::json!({ "first_submission_number": 1 }),
        ),
        (
            "BranchMoved",
            serde_json::json!({ "from_revision": null, "to_revision": from.to_string() }),
        ),
        (
            "WorkSubmitted",
            serde_json::json!({ "submission_id": "s1", "head_revision": head }),
        ),
        (
            "CombinationFormed",
            serde_json::json!({
                "combination_id": "c1", "branch_revision": from.to_string(),
                "combined_revision": head, "submission_ids": ["s1"],
            }),
        ),
        (
            "RunPlanned",
            serde_json::json!({
                "run_id": "c1/0", "combination_id": "c1", "checks": ["a:test"],
            }),
        ),
        ("RunClaimed", serde_json::json!({ "run_id": "c1/0" })),
        (
            "RunFinished",
            serde_json::json!({
                "run_id": "c1/0", "claim_event_id": said_id(6),
                "check_results": [passed], "check_result_count": 1,
                "signature_event_ids": [], "platform": null, "output_sha256": null, "file_host": null,
            }),
        ),
        (
            "LandingStarted",
            serde_json::json!({
                "landing_id": "l1", "from_revision": from.to_string(), "to_revision": head,
                "commits": [{
                    "submission_id": "s1", "landed_revision": head, "combination_id": "c1",
                }],
            }),
        ),
    ];
    let term = state.own("bolt/x").unwrap().term.unwrap();
    let events = events.into_iter().zip(1..);
    let commit = sluice_seams::StoreCommit {
        read_at: read,
        events: events
            .map(|((name, with), n)| said(n, name, term, with))
            .collect(),
        ..Default::default()
    };
    let written = state.commit("bolt/x", commit).unwrap();
    assert!(matches!(written, sluice_seams::Written::Written(_)));
    assert!(as_read(s, "bolt/x").1.landing.is_some());
}

/// `repo` has another remote, listed before origin, that nothing answers at.
fn with_a_dead_remote(world: &World, repo: &ScratchRepo) {
    let gone = "https://gone.example/o/r.git";
    repo.config(&format!("[remote \"archive\"]\n\turl = {gone}\n"));
    world.remotes.refuse(gone, "fatal: repository not found");
}

/// A clone with no ref of a branch asks the remotes before it takes the branch
/// for gone: a landing whose push arrived is completed, and not cancelled. A
/// remote that refuses keeps no other from being asked.
#[test]
fn a_clone_without_the_branch_cancels_no_landing_of_it() {
    for (name, dead) in [("bg-second-landing", false), ("bg-dead-landing", true)] {
        over_a_store(name, move |world, a, run| {
            let main = ref_at(a, "refs/heads/bolt/x").unwrap();
            let b = without_the_branch(world);
            if dead {
                with_a_dead_remote(world, &b);
            }
            let to = commit_over(a, &main, &[("work", "done")]);
            world.push(a, &to, "refs/heads/bolt/x");
            run(a, &|s, _| opens_a_landing(s, &main, &to));
            run(&b, &|s, stores| {
                let step = s.step("bolt/x");
                let told = told_on_a_remote(stores);
                let has = |name: &str| told.iter().any(|told| told == name);
                assert!(!has("v8.LandingCancelled"), "{told:?} {step:?}");
                assert!(has("v8.LandingCompleted"), "{told:?} {step:?}");
            });
        });
    }
}

/// A branch that somebody deleted on its remote while a landing was open is
/// led by a process that starts anew: the landing ends, and the withdrawal
/// that waited for it is answered.
#[test]
fn what_waits_on_a_deleted_branch_ends_after_a_new_start() {
    over_a_store("bg-deleted", |world, a, run| {
        let main = ref_at(a, "refs/heads/bolt/x").unwrap();
        let to = commit_over(a, &main, &[("work", "done")]);
        run(a, &|s, _| {
            opens_a_landing(s, &main, &to);
            let state = s.seams().state;
            let asks = serde_json::json!({ "submission_id": "s1" });
            let commit = sluice_seams::StoreCommit {
                read_at: state.read("bolt/x").unwrap().version,
                events: vec![said(9, "WithdrawalRequested", 1, asks)],
                ..Default::default()
            };
            let written = state.commit("bolt/x", commit).unwrap();
            assert!(matches!(written, sluice_seams::Written::Written(_)));
        });
        let origin = LocalRefs::open(world.origin.path()).unwrap();
        origin.delete_ref("refs/heads/bolt/x").unwrap();
        let here = LocalRefs::open(a.path()).unwrap();
        for name in ["refs/heads/bolt/x", "refs/remotes/origin/bolt/x"] {
            here.delete_ref(name).unwrap();
        }
        run(a, &|s, stores| {
            // What a process that starts knows of its lead: nothing.
            let forgets = &mut |own: &mut sluice_seams::Own| *own = Default::default();
            s.seams().state.change_own("bolt/x", forgets).unwrap();
            let steps: Vec<_> = (0..3).map(|_| s.step("bolt/x")).collect();
            let told = told_on_a_remote(stores);
            let has = |name: &str| told.iter().any(|told| told == name);
            assert!(has("v8.LandingCancelled"), "{told:?} {steps:?}");
            assert!(has("v8.SubmissionWithdrawn"), "{told:?} {steps:?}");
        });
    });
}

fn said_id(n: u32) -> String {
    format!("0190b1c2-{n:04}-7c3e-9e21-4f0d6b7c8a91")
}

/// The published example of the event `name`, the `n`th of a test and of
/// `bolt/x`, in `term`, with the fields of `with` in place of its own.
fn said(n: u32, name: &str, term: u64, with: serde_json::Value) -> sluice_events::Event {
    let mut args = crate::published::file(8, name)["examples"][0].clone();
    let fields = args.as_object_mut().unwrap();
    let every = serde_json::json!({
        "event_id": said_id(n),
        "repository": "o/r", "branch": "bolt/x", "branch_has_remote": true,
        "host": "one", "cause": null,
    });
    fields.extend(every.as_object().unwrap().clone());
    if fields.contains_key("lead_term") {
        fields.insert("lead_term".into(), term.into());
    }
    fields.extend(with.as_object().unwrap().clone());
    sluice_events::Event::read(&format!("v8.{name}"), args).unwrap()
}

/// The same clone asked to delete the branch finds it, and deletes it on its
/// remote, where nothing says that it is gone before that.
#[test]
fn a_clone_without_the_branch_does_not_tell_that_it_is_gone() {
    over_a_store("bg-second-delete", |world, a, run| {
        let main = ref_at(a, "refs/heads/bolt/x").unwrap();
        let b = without_the_branch(world);
        with_a_dead_remote(world, &b);
        let more = commit_over(a, &main, &[("work", "more")]);
        world.push(a, &more, "refs/heads/bolt/x");
        world.fetch(a, &["+refs/heads/*:refs/remotes/origin/*"]);
        run(a, &|s, _| {
            assert!(s.keeps("bolt/x").unwrap());
            let state = s.seams().state;
            let moved = said(
                1,
                "BranchMoved",
                state.own("bolt/x").unwrap().term.unwrap(),
                serde_json::json!({ "from_revision": null, "to_revision": more.to_string() }),
            );
            let commit = sluice_seams::StoreCommit {
                read_at: state.read("bolt/x").unwrap().version,
                events: vec![moved],
                ..Default::default()
            };
            state.commit("bolt/x", commit).unwrap();
        });
        run(&b, &|s, stores| {
            let removed = s.remove_branch("bolt/x", "main").unwrap();
            assert_eq!(
                removed,
                Err(sluice_core::branches::RemoveRefusal::NotLanded(
                    more.clone()
                ))
            );
            let told = told_on_a_remote(stores);
            assert!(!told.contains(&"v8.BranchDeleted".to_string()), "{told:?}");
        });
        assert_eq!(world.on_origin("refs/heads/bolt/x"), Some(more));
    });
}

/// Two branches of one name, one clone's own and one on the remote, stay two
/// once the clone deletes its own: nothing is told of the other.
#[test]
fn a_clones_own_branch_that_goes_is_not_the_remotes() {
    over_a_store("bg-own-goes", |world, a, run| {
        let b = without_the_branch(world);
        // Its own `bolt/x` holds a policy that keeps it here.
        let here = b.commit(
            &[],
            &[(POLICY, "[tests]\nrunner = \"fake\"\n\n[branches.\"*\"]\n")],
        );
        b.set_ref("refs/heads/bolt/x", &here);
        run(a, &|s, _| assert!(s.keeps("bolt/x").unwrap()));
        run(&b, &|s, _| {
            let state = s.seams().state;
            assert!(!state.own("bolt/x").unwrap().on_remote);
            std::fs::remove_file(b.git_dir().join("refs/heads/bolt/x")).unwrap();
            assert!(!state.own("bolt/x").unwrap().on_remote);
            assert_eq!(as_read(s, "bolt/x").1.lead, None);
        });
        run(a, &|s, _| {
            assert_eq!(as_read(s, "bolt/x").1.lead.as_deref(), Some("one"))
        });
    });
}

/// A run that a key of AWS's key service signed is counted on a host from the
/// branch's own policy, with no call to AWS; and a policy whose `public` is no
/// point of the curve is refused, naming the key.
#[test]
fn a_kms_signers_run_verifies_from_the_policy_alone_on_a_host() {
    use crate::signing::kms::{sign_with, tests::*};
    use crate::signing::statement::Statement;
    let policy = |public: &str| {
        format!(
            "[signers.aws]\nkms = \"{KEY}\"\npublic = \"{public}\"\n\n\
             [branches.main]\nremote = \"origin\"\ntrust = [\"aws\"]\n"
        )
    };
    crate::in_kit(move |kit, _| {
        let key = p256::ecdsa::SigningKey::random(&mut rand_core::OsRng);
        let mut of = crate::signing::statement::tests::run();
        of.branch = "main".into();
        let mut e = Statement::of(&of).unwrap().envelope().unwrap();
        sign_with(&mut e, "aws", KEY, |d| Ok(service_signs(&key, d))).unwrap();
        let run = crate::signing::runs::signed_runs(e).pop().unwrap();

        // The repository that the signed run names.
        let world = at_shop(&kit, "bg-kms", &policy(&listed(&key)));
        let a = world.clone("a");
        let read = host(&world, &a).verified("main", &[run]).unwrap();
        assert_eq!(read[0].len(), of.results.len());

        let half = "A".repeat(120) + "AA==";
        let world = under(&kit, "bg-kms-none", &policy(&half));
        let a = world.clone("a");
        let e = host(&world, &a).signers_of("main").unwrap_err();
        let e = format!("{e:#}");
        assert!(e.contains("[signers.aws] public"), "{e}");
    })
}
