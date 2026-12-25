//! The early check for conflicts: unless the host's settings turn it off,
//! `[conflicts] early_check = false`, sluice host checks, once in each
//! `[conflicts] early_check_interval`, each worktree it holds whose head
//! has work its branch lacks, and tells the worktree where its head no
//! longer merges with the branch
//! (`sluice-host-alone-fetches-and-only-when-an-act-asks@bc314639bc63`,
//! item 5; `the-refresh-and-the-early-checks-intervals-are-a-minute-at-least`).
//!
//! The worktrees it holds are its sessions' places: each worktree that ran
//! `sluice exec <branch>`, checked against the branch that command named,
//! until its release. At each interval, one repository after another of
//! those the host serves, its index's and those its drives register, the
//! check takes each place whose worktree exists and whose head, read from the worktree's `HEAD` with no process, the branch's
//! revision as the host's copy holds it does not contain. It passes over a
//! place whose head is the revision of a branch that follows a base, as the
//! host's copy holds it ([`sluice_core::Sluice::follows`]), since sluice's
//! take into that branch checks it
//! (`sluice-takes-each-landing-into-each-branch-that-follows-its-base@19c074ecf19a`).
//! Every other place keeps no finding.
//!
//! Where a repository has such a place, the check asks each branch's
//! remote once, by the ask a round makes, unless an act's answered fetch
//! of it began within the interval; a branch in this host's own refs, and a
//! repository with no such place, is asked nothing. It then reads each
//! branch's revision again and merges each place's head onto it as a
//! combination is formed, with no commit made ([`sluice_seams::Branch::merges`]),
//! and keeps the finding with the place's held state
//! ([`sluice_seams::Checkout::checked`]). It writes no ref, no commit and no
//! record of any branch, submits nothing and runs nothing in the worktree.
//! No round, gate, submission, replay or forecast reads the finding: a
//! submit still finds a conflict at its own forming.
//!
//! A finding that differs from the place's last wakes the repository's
//! readers as a change of its files does, so a watch prints it. The timer
//! runs on the host process's edge, and reads its settings at each
//! interval's start; a change of `[conflicts]` taken up starts the next
//! interval from the change. With the check off, no timer runs.

use std::collections::{BTreeMap, BTreeSet};
use std::path::{Path, PathBuf};
use std::sync::{Arc, Mutex};
use std::time::Duration;

use anyhow::Result;
use sluice_seams::{BaseCheck, Merges, Rev, BASE_CHECK_COMMITS};
use tokio::time::Instant;
use tokio_util::sync::CancellationToken;
use weir_resident::tasks::Tasks as Resident;

use super::clones::{until, Say, Woke};
use super::tasks::Settings;
use crate::instance::Instance;
use crate::profiles::fetches;
use crate::Locked as _;

/// A repository as the early check reads it: its seams, and what they do
/// not give.
pub(crate) trait Held {
    fn seams(&self) -> sluice_core::Seams<'_>;
    /// The remote `branch` is kept on; none for this host's own refs.
    fn remote(&self, branch: &str) -> Result<Option<String>>;
    /// The repository's common git directory, where the age of each
    /// remote's copy is kept.
    fn common(&self) -> Result<PathBuf>;
    /// The head the worktree at `worktree` holds, as its `HEAD` names it,
    /// read with no process; none where it names no commit.
    fn head(&self, worktree: &Path) -> Result<Option<Rev>>;
}

/// How a repository the host serves is opened for the check, on a host
/// whose settings are the first argument.
pub(crate) type Bind = Arc<dyn Fn(&Instance, &Path) -> Result<Box<dyn Held>> + Send + Sync>;

/// The repositories the host serves: its index's, and those its drives
/// register.
pub(crate) type Listed = Arc<dyn Fn() -> Vec<PathBuf> + Send + Sync>;

/// How a repository's readers are woken for a finding that changed.
pub(crate) type Wake = Arc<dyn Fn(&Path) + Send + Sync>;

/// A repository as sluice host binds it.
struct Bound(crate::profiles::Bound);

impl Held for Bound {
    fn seams(&self) -> sluice_core::Seams<'_> {
        self.0.seams()
    }

    fn remote(&self, branch: &str) -> Result<Option<String>> {
        self.0.branch.remote(branch)
    }

    fn common(&self) -> Result<PathBuf> {
        self.0.branch.common_dir()
    }

    fn head(&self, worktree: &Path) -> Result<Option<Rev>> {
        let repo = gix::open(worktree)
            .map_err(|e| anyhow::anyhow!("opening {}: {e}", worktree.display()))?;
        Ok(repo.head_id().ok().map(|id| Rev::new(id.to_string())))
    }
}

/// The way a repository is opened on the host: bound as a round binds it,
/// as sluice's identity where the host has one, its tokens held in
/// `tokens`, its records committed to its drive's store among `stores`.
pub(crate) fn binder(
    tokens: crate::profiles::Tokens,
    stores: Arc<crate::profiles::Stores>,
    programs: crate::programs::Programs,
) -> Bind {
    Arc::new(move |instance, repository| {
        let retry = Arc::new(crate::retry::Policy::round().recording_where_set());
        let bound = crate::profiles::Bound::open_holding(
            &super::tasks::open_dir(repository),
            std::env::current_exe()?,
            instance.clone(),
            retry,
            &tokens,
            Some(&stores),
            &programs,
        )?;
        Ok(Box::new(Bound(bound)) as Box<dyn Held>)
    })
}

/// The early check's timer, as the host process starts it.
pub(crate) struct Check {
    /// The host's settings the host process holds.
    pub settings: Arc<Settings>,
    pub repositories: Listed,
    pub bind: Bind,
    pub wake: Wake,
    pub say: Say,
}

/// What the check remembers from one interval to the next.
#[derive(Default)]
struct Memory {
    /// The start of the last answered fetch of each repository's remote as
    /// the check's own last ask left it: a later one is an act's.
    own: BTreeMap<(PathBuf, String), Option<String>>,
    /// The cause last logged for each repository the check could not
    /// read, so each is logged once.
    logged: BTreeMap<PathBuf, String>,
}

/// The settings' `[conflicts] early_check`, which the check's timer
/// follows.
fn early_check_of(instance: &Instance) -> Option<Duration> {
    instance.early_check
}

impl Check {
    /// The timer, on `resident`, the host process's tasks.
    pub(crate) fn start(self, resident: &Resident) {
        let tasks = resident.clone();
        resident.spawn(move |stop| self.keep(tasks, stop));
    }

    /// Each interval while the check is on: each repository the host serves
    /// checked at its start, one after another; while it is off, nothing
    /// but a wait for a change.
    async fn keep(self, resident: Resident, stop: CancellationToken) {
        let mut changes = self.settings.changes();
        let memory = Arc::new(Mutex::new(Memory::default()));
        loop {
            changes.borrow_and_update();
            let instance = Arc::new(self.settings.instance());
            let held = instance.early_check;
            let s = &self.settings;
            let Some(interval) = held else {
                match until(s, early_check_of, &held, None, &mut changes, &stop).await {
                    Woke::Stopped => return,
                    Woke::Due | Woke::Changed => continue,
                }
            };
            let start = Instant::now();
            let listed = self.repositories.clone();
            let repositories = resident.core_caught(move |_| listed()).await;
            for repository in repositories.unwrap_or_default() {
                let (r, instance, bind, kept) = (
                    repository.clone(),
                    instance.clone(),
                    self.bind.clone(),
                    memory.clone(),
                );
                let checked = resident
                    .core_caught(move |_| check(&r, interval, &instance, &bind, &kept))
                    .await;
                match checked {
                    Ok(Ok(changed)) => {
                        memory.locked().logged.remove(&repository);
                        if changed {
                            (self.wake)(&repository);
                        }
                    }
                    Ok(Err(e)) => {
                        let cause = format!("{e:#}");
                        let mut memory = memory.locked();
                        if memory.logged.get(&repository) != Some(&cause) {
                            (self.say)(&format!(
                                "sluice host: checking {} for conflicts: {cause}",
                                repository.display()
                            ));
                            memory.logged.insert(repository, cause);
                        }
                    }
                    Err(panicked) => (self.say)(&format!(
                        "sluice host: checking {} for conflicts: {panicked}",
                        repository.display()
                    )),
                }
            }
            let end = Some(start + interval);
            if let Woke::Stopped = until(s, early_check_of, &held, end, &mut changes, &stop).await {
                return;
            }
        }
    }
}

/// The check of `repository`, bound by `bind` on a host whose settings
/// are `instance`: each session's place with work checked against its
/// branch after one ask of each branch's remote, each other place keeping
/// none. Whether any place's finding changed.
fn check(
    repository: &Path,
    interval: Duration,
    instance: &Instance,
    bind: &Bind,
    memory: &Mutex<Memory>,
) -> Result<bool> {
    let held = bind(instance, repository)?;
    let seams = held.seams();
    let mut changed = false;
    let mut keep = |place: &sluice_seams::SessionPlace, check: Option<BaseCheck>| -> Result<()> {
        if place.base_check != check {
            seams.checkout.checked(&place.name, check.as_ref())?;
            changed = true;
        }
        Ok(())
    };
    let places = seams.checkout.session_places()?;
    let mut work = Vec::new();
    let mut following = None;
    for place in &places {
        match with_work(&*held, place, &mut following)? {
            Some(head) => work.push((place, head)),
            None => keep(place, None)?,
        }
    }
    let mut branches: Vec<&str> = work.iter().map(|(p, _)| p.branch.as_str()).collect();
    branches.sort_unstable();
    branches.dedup();
    for branch in branches {
        ask(&*held, branch, interval, memory)?;
    }
    for (place, head) in work {
        let onto = match seams.branch.held(&place.branch)? {
            Some(onto) if !seams.branch.contains(&onto, &head)? => onto,
            // Its branch took its work in, or is gone, since.
            _ => {
                keep(place, None)?;
                continue;
            }
        };
        let (merges, paths) = match seams.branch.merges(&onto, &head)? {
            Merges::Clean { .. } => (true, Vec::new()),
            Merges::Conflict { paths } => (false, paths),
        };
        // The commits follow from `onto`, `head` and `paths`: where the last
        // finding had the same, its commits stand, and no history is walked.
        let last = place
            .base_check
            .as_ref()
            .filter(|last| (&last.onto, &last.head, &last.paths) == (&onto, &head, &paths));
        let (commits, more_commits) = match last {
            _ if merges => (Vec::new(), 0),
            Some(last) => (last.commits.clone(), last.more_commits),
            None => seams
                .branch
                .contesting(&onto, &head, &paths, BASE_CHECK_COMMITS)?,
        };
        let found = BaseCheck {
            at: fetches::wall().to_rfc3339_opts(chrono::SecondsFormat::Secs, true),
            branch: place.branch.clone(),
            onto,
            head,
            merges,
            paths,
            commits,
            more_commits,
        };
        // A check that finds what the last found keeps it as it was.
        let same = place.base_check.as_ref().is_some_and(|last| {
            BaseCheck {
                at: last.at.clone(),
                ..found.clone()
            } == *last
        });
        if !same {
            keep(place, Some(found))?;
        }
    }
    Ok(changed)
}

/// The head of `place`'s worktree where it has work: the worktree exists,
/// its head is not in its branch's revision as the host's copy holds it,
/// and it is not the revision of a branch that follows a base; none
/// otherwise. The revisions of the following branches are read into
/// `following` at the first place that needs them, once for the
/// repository's check.
fn with_work(
    held: &dyn Held,
    place: &sluice_seams::SessionPlace,
    following: &mut Option<BTreeSet<Rev>>,
) -> Result<Option<Rev>> {
    if place.gone {
        return Ok(None);
    }
    let Ok(Some(head)) = held.head(&place.worktree) else {
        return Ok(None);
    };
    let branch = held.seams().branch;
    match branch.held(&place.branch)? {
        Some(tip) if !branch.contains(&tip, &head)? => {}
        _ => return Ok(None),
    }
    let following = match following {
        Some(f) => f,
        None => following.insert(following_heads(held)?),
    };
    Ok((!following.contains(&head)).then_some(head))
}

/// The revision of each branch with records that follows a base, as the
/// host's copy holds it, read with no remote asked. A branch whose records
/// or policy cannot be read is left out, so a place at its head is checked.
fn following_heads(held: &dyn Held) -> Result<BTreeSet<Rev>> {
    let seams = held.seams();
    let branches = seams.state.branches()?;
    let s = sluice_core::Sluice::new(held.seams(), &sluice_core::SystemClock);
    let mut heads = BTreeSet::new();
    for b in branches {
        if let Ok(Some(_)) = s.follows(&b) {
            if let Some(at) = seams.branch.held(&b)? {
                heads.insert(at);
            }
        }
    }
    Ok(heads)
}

/// The check's ask of `branch`'s remote, the ask a round makes; none for a
/// branch in this host's own refs, nor where an act's answered fetch of the
/// remote began within `interval`. A refusal leaves the copy as last
/// fetched, which the check reads.
fn ask(held: &dyn Held, branch: &str, interval: Duration, memory: &Mutex<Memory>) -> Result<()> {
    let Some(remote) = held.remote(branch)? else {
        return Ok(());
    };
    let common = held.common()?;
    let key = (common.clone(), remote.clone());
    let copy = fetches::copies(&common, std::slice::from_ref(&remote)).remove(0);
    let ours = memory.locked().own.get(&key) == Some(&copy.began);
    if !ours && fetches::began_within(&copy, interval) {
        return Ok(());
    }
    let _ = held.seams().branch.ask(branch);
    let after = fetches::copies(&common, std::slice::from_ref(&remote)).remove(0);
    memory.locked().own.insert(key, after.began);
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;
    use sluice_core::ops::{SubmitHead, SubmitRequest};
    use sluice_core::Sluice;
    use sluice_fakes::Fakes;
    use sluice_seams::Checkout as _;

    const MINUTE: Duration = Duration::from_secs(60);

    /// A repository of the fakes, as the check reads it.
    struct FakeHeld {
        f: Arc<Fakes>,
        common: PathBuf,
    }

    impl Held for FakeHeld {
        fn seams(&self) -> sluice_core::Seams<'_> {
            self.f.seams()
        }

        fn remote(&self, branch: &str) -> Result<Option<String>> {
            Ok(self.f.world.is_on_remote(branch).then(|| "origin".into()))
        }

        fn common(&self) -> Result<PathBuf> {
            Ok(self.common.clone())
        }

        fn head(&self, worktree: &Path) -> Result<Option<Rev>> {
            Ok(self.f.world.head_of(&worktree.to_string_lossy()))
        }
    }

    /// What a test's check said, and the repositories it woke.
    #[derive(Clone, Default)]
    struct Told {
        said: Arc<Mutex<Vec<String>>>,
        woke: Arc<Mutex<Vec<PathBuf>>>,
    }

    /// The host process's early check, started on `kit`'s tasks over
    /// `settings`, its index holding `repositories`, each over its
    /// fakes, its readers woken by `wake`.
    fn start(
        kit: &weir_resident::kit::Kit,
        settings: &Arc<Settings>,
        repositories: &[(&str, &Arc<Fakes>)],
        wake: Option<Wake>,
    ) -> Told {
        let commons = kit.state().join("commons");
        let held: BTreeMap<PathBuf, Arc<Fakes>> = repositories
            .iter()
            .map(|(r, f)| (PathBuf::from(r), Arc::clone(f)))
            .collect();
        let listed: Vec<PathBuf> = held.keys().cloned().collect();
        let told = Told::default();
        let (said, woke) = (told.said.clone(), told.woke.clone());
        Check {
            settings: settings.clone(),
            repositories: Arc::new(move || listed.clone()),
            bind: Arc::new(move |_, repository| {
                let f = held
                    .get(repository)
                    .cloned()
                    .ok_or_else(|| anyhow::anyhow!("no repository {}", repository.display()))?;
                let common = commons.join(repository.file_name().unwrap_or_default());
                Ok(Box::new(FakeHeld { f, common }) as Box<dyn Held>)
            }),
            wake: Arc::new(move |repository: &Path| {
                woke.locked().push(repository.to_path_buf());
                if let Some(wake) = &wake {
                    wake(repository);
                }
            }),
            say: Arc::new(move |line: &str| said.locked().push(line.to_string())),
        }
        .start(kit.tasks());
        told
    }

    /// The host's settings with the early check every `interval`, none for
    /// off.
    fn settings(interval: Option<Duration>) -> Arc<Settings> {
        let mut instance = Instance::from_text(
            "",
            None,
            4,
            4,
            crate::instance::HostMemory::all(16 << 30),
            None,
        )
        .unwrap();
        instance.early_check = interval;
        Settings::new(instance)
    }

    /// The host's settings as read from the host file's `text`.
    fn settings_read(text: &str) -> Arc<Settings> {
        Settings::new(
            Instance::from_text(
                text,
                None,
                4,
                4,
                crate::instance::HostMemory::all(16 << 30),
                None,
            )
            .unwrap(),
        )
    }

    /// A repository whose `main`, kept on its remote, holds `src/lib.rs`:
    /// its fakes and `main`'s revision.
    fn repository() -> (Arc<Fakes>, Rev) {
        let f = Arc::new(Fakes::new());
        let tip = f.world.init(
            "main",
            &[
                (
                    sluice_core::policy::POLICY_PATH,
                    "[branches.main]\nrequired = [\"#gate\"]\n",
                ),
                ("src/lib.rs", "1\n"),
            ],
        );
        f.world.on_remote("main");
        (f, tip)
    }

    /// A policy giving `main` and every bolt a gate.
    const BOLTS: &str = "[branches.main]\nrequire = [\"#gate\"]\n\n\
                         [branches.\"bolt/*\"]\nrequire = [\"#gate\"]\n";

    /// A repository whose `main`, kept on its remote, holds `src/lib.rs`
    /// under [`BOLTS`], and `bolt/x`, in this host's own refs, made from
    /// `main` and landed on once by a change of `x`, and of the policy to
    /// `policy` where one is given: its fakes and `bolt/x`'s revision.
    async fn with_bolt(kit: &weir_resident::kit::Kit, policy: Option<&str>) -> (Arc<Fakes>, Rev) {
        let f = Arc::new(Fakes::new());
        let tip = f.world.init(
            "main",
            &[
                (sluice_core::policy::POLICY_PATH, BOLTS),
                ("src/lib.rs", "1\n"),
            ],
        );
        f.world.on_remote("main");
        f.world.task("app:test", "");
        let f2 = f.clone();
        let policy = policy.map(str::to_string);
        let bolt = kit
            .tasks()
            .core(move |_| {
                let s = Sluice::new(f2.seams(), &f2.clock);
                assert_eq!(s.make_branch("bolt/x", "main").unwrap(), Ok(tip.clone()));
                let mut changes = vec![("x", Some("1\n"))];
                if let Some(policy) = &policy {
                    changes.push((sluice_core::policy::POLICY_PATH, Some(policy.as_str())));
                }
                let head = f2.world.work(&tip, &changes);
                f2.world.session("unit/x/landing", "agent", &head);
                let asked = SubmitRequest {
                    head: SubmitHead::Worktree("unit/x/landing".into()),
                    branch: "bolt/x".into(),
                    after: Vec::new(),
                    priority: 0,
                    subject: None,
                    trace: None,
                    drive: None,
                };
                let id = s.submit(&asked).unwrap().unwrap().id;
                for _ in 0..10 {
                    s.step("bolt/x").unwrap();
                    let state = s.state_on("bolt/x", id).unwrap().unwrap().state;
                    if state == sluice_core::records::State::Landed {
                        return f2.world.tip("bolt/x");
                    }
                }
                panic!("#{id} did not land on bolt/x in ten rounds");
            })
            .await;
        (f, bolt)
    }

    /// The worktree `name` at `head`, held by `sluice exec main`.
    fn held(f: &Fakes, name: &str, head: &Rev) {
        f.world.session(name, "agent", head);
        f.checkout
            .adopt(name, "main", &Default::default(), "2026-12-12T09:00:00Z")
            .unwrap();
    }

    /// The early check's last finding of the worktree `name`.
    fn base_check(f: &Fakes, name: &str) -> Option<BaseCheck> {
        f.checkout
            .session_places()
            .unwrap()
            .into_iter()
            .find(|p| p.worktree == Path::new(name))
            .and_then(|p| p.base_check)
    }

    /// `main` moved on the remote by a change of `src/lib.rs`, as another
    /// host's landing moves it: its revision.
    fn main_moves(f: &Fakes, on: &Rev, text: &str) -> Rev {
        let moved = f.world.work(on, &[("src/lib.rs", Some(text))]);
        f.world.set_branch("main", &moved);
        moved
    }

    /// The paused clock moved on by `d`, each timer it passes taken.
    async fn runs_for(d: Duration) {
        tokio::time::sleep(d).await;
    }

    /// conflict-check's "The early check turned off": with
    /// `[conflicts] early_check = false` and a worktree whose head has
    /// work, an hour with no act asks `main`'s remote nothing and leaves
    /// the worktree no finding.
    #[test]
    fn with_the_early_check_off_no_worktree_is_checked() {
        weir_resident::kit::run(crate::kit_setup(), |kit| async move {
            let (f, tip) = repository();
            let a = f.world.work(&tip, &[("src/lib.rs", Some("2\n"))]);
            held(&f, "unit/a", &a);
            let fetched = f.world.fetches();
            let off = settings_read("[conflicts]\nearly_check = false\n");
            let told = start(&kit, &off, &[("/host/a.git", &f)], None);
            runs_for(60 * MINUTE).await;
            assert_eq!(f.world.fetches(), fetched, "main's remote asked");
            assert_eq!(base_check(&f, "unit/a"), None);
            assert!(told.woke.locked().is_empty());
        });
    }

    /// conflict-check's "The early check left unset": with no
    /// `[conflicts]` table and a worktree whose head has work `main`
    /// lacks, a minute with no act asks `main`'s remote once and leaves
    /// the worktree a finding.
    #[test]
    fn the_early_check_left_unset_checks_each_worktree_with_work() {
        weir_resident::kit::run(crate::kit_setup(), |kit| async move {
            let (f, tip) = repository();
            let a = f.world.work(&tip, &[("src/lib.rs", Some("2\n"))]);
            held(&f, "unit/a", &a);
            let fetched = f.world.fetches();
            let told = start(&kit, &settings_read(""), &[("/host/a.git", &f)], None);
            runs_for(MINUTE).await;
            assert_eq!(f.world.fetches() - fetched, 1, "main's remote asked");
            let found = base_check(&f, "unit/a").expect("a's finding");
            assert_eq!((found.branch.as_str(), &found.head), ("main", &a));
            assert_eq!(told.woke.locked().len(), 1);
        });
    }

    /// conflict-check's "Work and no work": after one interval, the
    /// worktree whose head has work `main` lacks has a finding, and the one
    /// whose head `main` holds, and the one whose folder is gone, have
    /// none, a finding kept before taken off.
    #[test]
    fn only_a_worktree_with_work_is_checked() {
        weir_resident::kit::run(crate::kit_setup(), |kit| async move {
            let (f, tip) = repository();
            let a = f.world.work(&tip, &[("other", Some("1\n"))]);
            held(&f, "unit/a", &a);
            held(&f, "unit/b", &tip);
            held(&f, "unit/c", &a);
            f.world.remove_worktree("unit/c");
            let stale = BaseCheck {
                at: "2026-12-12T08:00:00Z".into(),
                branch: "main".into(),
                onto: tip.clone(),
                head: tip.clone(),
                merges: true,
                paths: Vec::new(),
                commits: Vec::new(),
                more_commits: 0,
            };
            f.checkout.checked("session/unit/b", Some(&stale)).unwrap();
            start(
                &kit,
                &settings(Some(5 * MINUTE)),
                &[("/host/a.git", &f)],
                None,
            );
            runs_for(MINUTE).await;
            let found = base_check(&f, "unit/a").expect("a's finding");
            assert_eq!(
                (
                    found.branch.as_str(),
                    &found.onto,
                    &found.head,
                    found.merges
                ),
                ("main", &tip, &a, true)
            );
            assert!(found.paths.is_empty());
            assert!(
                found.commits.is_empty() && found.more_commits == 0,
                "{found:?}"
            );
            assert_eq!(base_check(&f, "unit/b"), None, "no work");
            assert_eq!(base_check(&f, "unit/c"), None, "its folder gone");
        });
    }

    /// reader-tick's "Two worktrees against one branch for an hour": with
    /// an interval of five minutes, `main`'s remote is asked 12 times in
    /// an hour with no act, and a repository with no worktree with work
    /// asks its remote nothing.
    #[test]
    fn the_early_check_asks_each_branch_once_an_interval() {
        weir_resident::kit::run(crate::kit_setup(), |kit| async move {
            let (f, tip) = repository();
            for (name, file) in [("unit/a", "a"), ("unit/b", "b")] {
                let head = f.world.work(&tip, &[(file, Some("1\n"))]);
                held(&f, name, &head);
            }
            let (third, third_tip) = repository();
            held(&third, "unit/c", &third_tip);
            let (fetched, third_fetched) = (f.world.fetches(), third.world.fetches());
            start(
                &kit,
                &settings(Some(5 * MINUTE)),
                &[("/host/a.git", &f), ("/host/c.git", &third)],
                None,
            );
            runs_for(60 * MINUTE - Duration::from_secs(1)).await;
            assert_eq!(f.world.fetches() - fetched, 12);
            assert_eq!(
                third.world.fetches(),
                third_fetched,
                "no worktree with work"
            );
        });
    }

    /// conflict-check's "A bolt's base place", and reader-tick's "A
    /// worktree at a following branch's head alone": a worktree held by
    /// `sluice exec main` at the revision of `bolt/x`, which follows `main`
    /// and holds a landing `main` lacks, loses the finding kept before, and
    /// `main`'s remote is asked nothing.
    #[test]
    fn a_worktree_at_a_following_branchs_head_is_passed_over() {
        weir_resident::kit::run(crate::kit_setup(), |kit| async move {
            let (f, bolt) = with_bolt(&kit, None).await;
            held(&f, "unit/b", &bolt);
            let stale = BaseCheck {
                at: "2026-12-12T08:00:00Z".into(),
                branch: "main".into(),
                onto: f.world.tip("main"),
                head: bolt.clone(),
                merges: true,
                paths: Vec::new(),
                commits: Vec::new(),
                more_commits: 0,
            };
            f.checkout.checked("session/unit/b", Some(&stale)).unwrap();
            let fetched = f.world.fetches();
            start(
                &kit,
                &settings(Some(5 * MINUTE)),
                &[("/host/a.git", &f)],
                None,
            );
            runs_for(MINUTE).await;
            assert_eq!(base_check(&f, "unit/b"), None, "the finding kept");
            assert_eq!(f.world.fetches(), fetched, "main's remote asked");
        });
    }

    /// conflict-check's "Work past the following branch's head": once the
    /// worktree at `bolt/x`'s revision commits on top of it, the next
    /// interval checks it against `main`.
    #[test]
    fn a_worktree_past_a_following_branchs_head_is_checked() {
        weir_resident::kit::run(crate::kit_setup(), |kit| async move {
            let (f, bolt) = with_bolt(&kit, None).await;
            held(&f, "unit/b", &bolt);
            start(
                &kit,
                &settings(Some(5 * MINUTE)),
                &[("/host/a.git", &f)],
                None,
            );
            runs_for(MINUTE).await;
            assert_eq!(base_check(&f, "unit/b"), None, "at bolt/x's head");
            let past = f.world.work(&bolt, &[("src/lib.rs", Some("2\n"))]);
            f.world.session("unit/b", "agent", &past);
            runs_for(5 * MINUTE).await;
            let found = base_check(&f, "unit/b").expect("b's finding");
            assert_eq!((found.branch.as_str(), &found.head), ("main", &past));
        });
    }

    /// conflict-check's "A branch that follows no base": where the policy
    /// at `bolt/x`'s revision gives its bolts `follow_base = false`, a
    /// worktree at its revision is checked against `main`.
    #[test]
    fn a_worktree_at_a_branch_that_follows_no_base_is_checked() {
        weir_resident::kit::run(crate::kit_setup(), |kit| async move {
            let unfollowing = format!("{BOLTS}follow_base = false\n");
            let (f, bolt) = with_bolt(&kit, Some(&unfollowing)).await;
            held(&f, "unit/b", &bolt);
            start(
                &kit,
                &settings(Some(5 * MINUTE)),
                &[("/host/a.git", &f)],
                None,
            );
            runs_for(MINUTE).await;
            let found = base_check(&f, "unit/b").expect("b's finding");
            assert_eq!((found.branch.as_str(), &found.head), ("main", &bolt));
        });
    }

    /// conflict-check's "A head that no longer merges": a worktree that
    /// changed line 1 of `src/lib.rs`, against a `main` that, as fetched,
    /// changed the same line, has a finding that it does not merge,
    /// contesting `src/lib.rs`; no branch moved, nothing formed, `main`'s
    /// records and the worktree as they were.
    #[test]
    fn a_head_that_no_longer_merges_is_told_and_nothing_else_changes() {
        weir_resident::kit::run(crate::kit_setup(), |kit| async move {
            let (f, tip) = repository();
            let a = f.world.work(&tip, &[("src/lib.rs", Some("2\n"))]);
            held(&f, "unit/a", &a);
            let moved = main_moves(&f, &tip, "3\n");
            let status = || {
                let st = Sluice::new(f.seams(), &f.clock).status("main").unwrap();
                (st.submissions.len(), st.chain.clone(), st.at.clone())
            };
            let (moves, forms, before) = (f.world.moves(), f.world.forms(), status());
            start(
                &kit,
                &settings(Some(5 * MINUTE)),
                &[("/host/a.git", &f)],
                None,
            );
            runs_for(MINUTE).await;
            let found = base_check(&f, "unit/a").expect("a's finding");
            assert!(!found.merges);
            assert_eq!(found.paths, ["src/lib.rs"]);
            assert_eq!((&found.onto, &found.head), (&moved, &a), "main as fetched");
            assert_eq!(f.world.moves().len(), moves.len(), "a branch moved");
            assert_eq!(f.world.forms(), forms, "a combination formed");
            assert_eq!(status().0, before.0, "main's records");
            assert_eq!(status().1, before.1, "main's records");
            assert_eq!(f.world.head_of("unit/a"), Some(a), "the worktree");
        });
    }

    /// conflict-check's "Two commits of main contest a file": of three
    /// commits `main` gains past the worktree's head, the two that changed
    /// its line 1 of `src/lib.rs` are the finding's commits, newest first,
    /// each with its revision and subject, and none is counted beyond them.
    #[test]
    fn a_finding_names_the_commits_that_contest_its_files() {
        weir_resident::kit::run(crate::kit_setup(), |kit| async move {
            let (f, tip) = repository();
            let a = f.world.work(&tip, &[("src/lib.rs", Some("2\n"))]);
            held(&f, "unit/a", &a);
            let first =
                f.world
                    .work_saying(&tip, &[("src/lib.rs", Some("3\n"))], "the first change");
            let readme = f
                .world
                .work_saying(&first, &[("README.md", Some("a\n"))], "the readme");
            let second =
                f.world
                    .work_saying(&readme, &[("src/lib.rs", Some("4\n"))], "the second change");
            f.world.set_branch("main", &second);
            start(
                &kit,
                &settings(Some(5 * MINUTE)),
                &[("/host/a.git", &f)],
                None,
            );
            runs_for(MINUTE).await;
            let found = base_check(&f, "unit/a").expect("a's finding");
            assert!(!found.merges);
            let named: Vec<_> = found
                .commits
                .iter()
                .map(|c| (&c.revision, c.subject.as_str()))
                .collect();
            assert_eq!(
                named,
                [(&second, "the second change"), (&first, "the first change")]
            );
            assert_eq!(found.more_commits, 0);
        });
    }

    /// conflict-check's "Twelve commits contest a file": of twelve commits
    /// of `main` past the worktree's head that each changed its line, the
    /// finding names the newest ten and counts 2 more.
    #[test]
    fn a_finding_names_ten_commits_and_counts_the_rest() {
        weir_resident::kit::run(crate::kit_setup(), |kit| async move {
            let (f, tip) = repository();
            let a = f.world.work(&tip, &[("src/lib.rs", Some("a\n"))]);
            held(&f, "unit/a", &a);
            let mut on = tip;
            let mut made = Vec::new();
            for n in 1..=12 {
                on = f.world.work_saying(
                    &on,
                    &[("src/lib.rs", Some(&format!("change {n}\n")))],
                    &format!("change {n}"),
                );
                made.push(on.clone());
            }
            f.world.set_branch("main", &on);
            start(
                &kit,
                &settings(Some(5 * MINUTE)),
                &[("/host/a.git", &f)],
                None,
            );
            runs_for(MINUTE).await;
            let found = base_check(&f, "unit/a").expect("a's finding");
            let named: Vec<_> = found.commits.iter().map(|c| c.revision.clone()).collect();
            let newest: Vec<_> = made.iter().rev().take(10).cloned().collect();
            assert_eq!(named, newest);
            assert_eq!(found.more_commits, 2);
        });
    }

    /// conflict-check's "The branch taken in": once the worktree takes
    /// `main` in and resolves `src/lib.rs`, the next interval's finding
    /// replaces the conflict: it merges.
    #[test]
    fn a_check_that_merges_again_replaces_the_conflict() {
        weir_resident::kit::run(crate::kit_setup(), |kit| async move {
            let (f, tip) = repository();
            let a = f.world.work(&tip, &[("src/lib.rs", Some("2\n"))]);
            held(&f, "unit/a", &a);
            let moved = main_moves(&f, &tip, "3\n");
            start(
                &kit,
                &settings(Some(5 * MINUTE)),
                &[("/host/a.git", &f)],
                None,
            );
            runs_for(MINUTE).await;
            assert!(!base_check(&f, "unit/a").expect("a's finding").merges);
            let resolved = f.world.work(&moved, &[("src/lib.rs", Some("4\n"))]);
            f.world.session("unit/a", "agent", &resolved);
            runs_for(5 * MINUTE).await;
            let found = base_check(&f, "unit/a").expect("a's finding");
            assert!(found.merges, "{found:?}");
            assert!(found.paths.is_empty());
            assert_eq!(found.head, resolved);
        });
    }

    /// conflict-check's "A check that merged, then a submit that
    /// conflicts": a worktree whose finding merges, submitted after `main`
    /// took a change to the same line, is found in conflict at its forming,
    /// as it would be with no check.
    #[test]
    fn the_check_decides_no_submission() {
        weir_resident::kit::run(crate::kit_setup(), |kit| async move {
            let (f, tip) = repository();
            let a = f.world.work(&tip, &[("src/lib.rs", Some("2\n"))]);
            held(&f, "unit/a", &a);
            start(
                &kit,
                &settings(Some(5 * MINUTE)),
                &[("/host/a.git", &f)],
                None,
            );
            runs_for(MINUTE).await;
            assert!(base_check(&f, "unit/a").expect("a's finding").merges);
            main_moves(&f, &tip, "3\n");
            let f2 = f.clone();
            let state = kit
                .tasks()
                .core(move |_| {
                    let s = Sluice::new(f2.seams(), &f2.clock);
                    let asked = SubmitRequest {
                        head: SubmitHead::Worktree("unit/a".into()),
                        branch: "main".into(),
                        after: Vec::new(),
                        priority: 0,
                        subject: None,
                        trace: None,
                        drive: None,
                    };
                    let id = s.submit(&asked).unwrap().unwrap().id;
                    s.step("main").unwrap();
                    let st = s.status("main").unwrap();
                    st.submissions
                        .into_iter()
                        .find(|e| e.id == id)
                        .unwrap()
                        .state
                })
                .await;
            assert_eq!(state, sluice_core::records::State::Conflict);
            assert!(base_check(&f, "unit/a").expect("a's finding").merges);
        });
    }

    /// conflict-check's "The watch prints a new check": a finding that
    /// differs from the last wakes the repository's readers as a file
    /// event does, so a watch's document is read again with it; a check
    /// that finds the same wakes nothing.
    #[test]
    fn a_new_base_check_wakes_the_watch() {
        use super::super::protocol::FollowKind;
        use super::super::tasks::{Looked, Tasks};
        weir_resident::kit::run(crate::kit_setup(), |kit| async move {
            let (f, tip) = repository();
            let a = f.world.work(&tip, &[("src/lib.rs", Some("2\n"))]);
            held(&f, "unit/a", &a);
            let tasks = Tasks::new(
                Arc::new(|_: &Path| Err("no worker".to_string())),
                Arc::new(|_: &Path| Looked::default()),
                Arc::new(|_: &Path| Ok(())),
                kit.tasks(),
            );
            let documented = f.clone();
            tasks.documenting(Arc::new(move |_, began| {
                let found = base_check(&documented, "unit/a");
                Box::pin(async move { Some((began, serde_json::json!({ "base_check": found }))) })
            }));
            let repo = PathBuf::from("/host/a.git");
            tasks.watched(&repo);
            let mut documents = tasks.documents(&repo).expect("its channel");
            let _watch = tasks.handle(&repo).follow(FollowKind::Watch);
            let printed = |documents: &mut super::super::tasks::Documents| {
                documents.borrow_and_update().clone().unwrap_or_default()["base_check"].clone()
            };
            let woken = tasks.clone();
            let told = start(
                &kit,
                &settings(Some(5 * MINUTE)),
                &[("/host/a.git", &f)],
                Some(Arc::new(move |r: &Path| woken.event(r))),
            );
            runs_for(MINUTE).await;
            assert_eq!(told.woke.locked().len(), 1, "the first finding");
            assert_eq!(printed(&mut documents)["merges"], true);
            runs_for(5 * MINUTE).await;
            assert_eq!(told.woke.locked().len(), 1, "the same finding woke");
            main_moves(&f, &tip, "3\n");
            runs_for(5 * MINUTE).await;
            assert_eq!(told.woke.locked().len(), 2, "the conflict");
            let shown = printed(&mut documents);
            assert_eq!(shown["merges"], false, "{shown}");
            assert_eq!(shown["paths"], serde_json::json!(["src/lib.rs"]));
        });
    }
}
