//! The refresh of the clones, on a schedule: where the host's settings
//! turn it on, `[clones] refresh = true`, sluice host fetches each clone
//! under the clone root once in each `[clones] refresh_interval`, its
//! fetches spread across the interval
//! (`sluice-host-alone-fetches-and-only-when-an-act-asks@8b34f363a28c`,
//! item 5; `a-remote-is-asked-once-a-tick-and-an-idle-one-once-a-minute@9a7d29380509`;
//! `the-refresh-and-the-early-checks-intervals-are-a-minute-at-least`).
//!
//! A clone is a bare repository at `<root>/<owner>/<name>/<name>.git`, as
//! flume host finds the host's clone of `<owner>/<name>`
//! (`flume-hosts-clone-is-the-hosts-one-clone-of-a-repository@687b55780d3a`).
//! [`super::registered`] finds each repository the host's drives register
//! among the same clones, and the host serves it there; the refresh asks
//! every clone under the root, served or not.
//! At the start of each interval `I` the refresh lists the `n` clones under
//! the root, sorted by `<owner>/<name>`, and asks clone `k` at `k·I/n`
//! after the start, so no two start together. The list is read again at
//! each interval's start, so a clone made or removed counts from the next.
//! The refresh makes, moves and removes nothing under the root but through
//! git's fetch, and makes no clone.
//!
//! Each ask is the one an act makes: a core call on the blocking pool that,
//! for each remote the clone's configuration names, opens it as sluice's
//! identity where the host has one on that forge, as a round reaches it, and
//! calls [`PushedRefs::ask`]. The repository's one fetcher makes it, so the
//! floor, the wait after a refusal and the age of the copy hold for it
//! ([`crate::profiles::fetches`]). A remote whose last answered fetch, as
//! [`fetches::copies`] reads it, an act made within the interval is not
//! asked. A clone that cannot be opened is logged once for its cause, and
//! the next clone is asked on time.
//!
//! The refresh a command asks, `sluice refresh`, is an act, which
//! [`super::refresh`] answers. It asks through the same fetcher, so a
//! clone it fetched within the interval is passed over here as any act's
//! is.
//!
//! The timer runs on the host process's edge, and reads its settings at
//! each interval's start. A change of `[clones]` taken up starts the next
//! interval from the change; with the refresh off, no timer runs and no
//! clone is asked on a schedule. The refresh runs while sluice host runs,
//! and keeps no idle host process running.

use std::collections::BTreeMap;
use std::path::{Path, PathBuf};
use std::sync::{Arc, Mutex};
use std::time::Duration;

use anyhow::Result;
use tokio::time::Instant;
use tokio_util::sync::CancellationToken;
use weir_resident::tasks::Tasks as Resident;

use super::tasks::Settings;
use crate::instance::{Clones, Instance};
use crate::profiles::fetches;
use crate::profiles::local_refs::LocalRefs;
use crate::profiles::pushed_refs::PushedRefs;
use crate::Locked as _;

/// How a clone's remote is opened for an ask on a host whose settings are
/// the first argument: as sluice's identity there, or a unit test's fake.
pub(crate) type Open = Arc<dyn Fn(&Instance, &Path, &str) -> Result<PushedRefs> + Send + Sync>;

/// Where the refresh says what it could not do: the host process's log.
pub(crate) type Say = Arc<dyn Fn(&str) + Send + Sync>;

/// One clone under the root: `<owner>/<name>`, and its bare repository.
#[derive(Clone, Debug, PartialEq, Eq)]
pub(crate) struct Listed {
    pub name: String,
    pub bare: PathBuf,
}

/// The clones under `root`: each bare repository at
/// `<root>/<owner>/<name>/<name>.git`, its `HEAD` a file and its `objects`
/// and `refs` folders, sorted by `<owner>/<name>`; anything else passed
/// over. Nothing under the root is made, moved or removed.
pub(crate) fn clones(root: &Path) -> Vec<Listed> {
    let folders = |dir: &Path| -> Vec<String> {
        let Ok(entries) = std::fs::read_dir(dir) else {
            return Vec::new();
        };
        entries
            .flatten()
            .filter(|e| e.file_type().is_ok_and(|t| t.is_dir()))
            .filter_map(|e| e.file_name().into_string().ok())
            .collect()
    };
    let mut listed = Vec::new();
    for owner in folders(root) {
        for name in folders(&root.join(&owner)) {
            let bare = root.join(&owner).join(&name).join(format!("{name}.git"));
            if is_bare(&bare) {
                listed.push(Listed {
                    name: format!("{owner}/{name}"),
                    bare,
                });
            }
        }
    }
    listed.sort_by(|a, b| a.name.cmp(&b.name));
    listed
}

/// Whether a bare repository stands at `path`, as git lays one out.
fn is_bare(path: &Path) -> bool {
    path.join("HEAD").is_file() && path.join("objects").is_dir() && path.join("refs").is_dir()
}

/// The way a clone's remote is opened on the host: as sluice's identity on
/// its forge where the host has one, each call under a round's retry
/// policy, its tokens held in `tokens`, its git run through `programs`.
pub(crate) fn opener(
    tokens: crate::profiles::Tokens,
    stores: Arc<crate::profiles::Stores>,
    programs: crate::programs::Programs,
) -> Open {
    Arc::new(move |instance, path, remote| {
        let retry = Arc::new(crate::retry::Policy::round().recording_where_set());
        let app = crate::profiles::forge_app(instance, Some(&stores), &retry, &tokens, &programs)?;
        let identity = match app {
            Some(app) => Some((
                app as Arc<dyn crate::identity::Identity>,
                std::env::current_exe()?,
            )),
            None => None,
        };
        PushedRefs::open_as(path, remote, identity, retry, programs.clone())
    })
}

/// The refresh's timer, as the host process starts it.
pub(crate) struct Refresh {
    /// The host's settings the host process holds.
    pub settings: Arc<Settings>,
    pub open: Open,
    pub say: Say,
}

/// What the refresh remembers from one ask to the next.
#[derive(Default)]
struct Memory {
    /// The start of the last answered fetch of each repository's remote as
    /// its own last ask left it, by its common git directory and the
    /// remote's name: a later one is an act's.
    own: BTreeMap<(PathBuf, String), Option<String>>,
    /// The cause last logged for each clone, or each of its remotes, that
    /// could not be opened, so each is logged once.
    logged: BTreeMap<String, String>,
}

impl Memory {
    /// `what` could not be opened for `cause`: logged where it was not for
    /// that cause already.
    fn cannot(&mut self, what: &str, cause: String, say: &Say) {
        if self.logged.get(what) != Some(&cause) {
            say(&format!("sluice host: refreshing {what}: {cause}"));
            self.logged.insert(what.to_string(), cause);
        }
    }

    /// `what` opened: a later failure is logged afresh.
    fn opened(&mut self, what: &str) {
        self.logged.remove(what);
    }
}

/// What woke a wait of a timer.
pub(super) enum Woke {
    /// Its time came.
    Due,
    /// A change of `[clones]` was taken up.
    Changed,
    /// The host process's tasks stop.
    Stopped,
}

impl Refresh {
    /// The timer, on `resident`, the host process's tasks.
    pub(crate) fn start(self, resident: &Resident) {
        let tasks = resident.clone();
        resident.spawn(move |stop| self.keep(tasks, stop));
    }

    /// Each interval while the refresh is on: its clones listed at its
    /// start and each asked at its time; while it is off, nothing but a
    /// wait for a change.
    async fn keep(self, resident: Resident, stop: CancellationToken) {
        let mut changes = self.settings.changes();
        let memory = Arc::new(Mutex::new(Memory::default()));
        'intervals: loop {
            changes.borrow_and_update();
            let instance = Arc::new(self.settings.instance());
            let held = instance.clones.clone();
            let (Some(root), Some(interval)) = (held.root.clone(), held.refresh) else {
                match until(&self.settings, clones_of, &held, None, &mut changes, &stop).await {
                    Woke::Stopped => return,
                    Woke::Due | Woke::Changed => continue,
                }
            };
            let start = Instant::now();
            let listed = match resident.core_caught(move |_| clones(&root)).await {
                Ok(listed) => listed,
                Err(panicked) => {
                    (self.say)(&format!("sluice host: listing the clones: {panicked}"));
                    Vec::new()
                }
            };
            let n = u32::try_from(listed.len()).unwrap_or(u32::MAX);
            for (k, clone) in (0..n).zip(listed) {
                let at = start + interval * k / n;
                match until(
                    &self.settings,
                    clones_of,
                    &held,
                    Some(at),
                    &mut changes,
                    &stop,
                )
                .await
                {
                    Woke::Stopped => return,
                    Woke::Changed => continue 'intervals,
                    Woke::Due => {}
                }
                let name = clone.name.clone();
                let (instance, open, memory, say) = (
                    instance.clone(),
                    self.open.clone(),
                    memory.clone(),
                    self.say.clone(),
                );
                let asked = resident
                    .core_caught(move |_| ask(&clone, interval, &instance, &open, &memory, &say))
                    .await;
                if let Err(panicked) = asked {
                    (self.say)(&format!("sluice host: refreshing {name}: {panicked}"));
                }
            }
            let end = Some(start + interval);
            if let Woke::Stopped =
                until(&self.settings, clones_of, &held, end, &mut changes, &stop).await
            {
                return;
            }
        }
    }
}

/// The settings' `[clones]`, which the refresh's timer follows.
fn clones_of(instance: &Instance) -> Clones {
    instance.clones.clone()
}

/// Wait until `at`, none for no time, a change taken up of what `read`
/// reads of `settings` from `held`, or the stop.
pub(super) async fn until<K: PartialEq>(
    settings: &Settings,
    read: impl Fn(&Instance) -> K,
    held: &K,
    at: Option<Instant>,
    changes: &mut tokio::sync::watch::Receiver<u64>,
    stop: &CancellationToken,
) -> Woke {
    let due = async {
        match at {
            Some(at) => tokio::time::sleep_until(at).await,
            None => std::future::pending().await,
        }
    };
    tokio::pin!(due);
    loop {
        tokio::select! {
            () = stop.cancelled() => return Woke::Stopped,
            () = &mut due => return Woke::Due,
            changed = changes.changed() => {
                if changed.is_err() {
                    return Woke::Stopped;
                }
                if read(&settings.instance()) != *held {
                    return Woke::Changed;
                }
            }
        }
    }
}

/// The refresh's ask of `clone`: for each remote its configuration names,
/// the act's ask, opened by `open` on a host whose settings are
/// `instance`; none for a remote whose last answered fetch an act made
/// within `interval`. What cannot be opened is said once for its cause.
fn ask(
    clone: &Listed,
    interval: Duration,
    instance: &Instance,
    open: &Open,
    memory: &Mutex<Memory>,
    say: &Say,
) {
    let opened = LocalRefs::open(&clone.bare).and_then(|l| Ok((l.common_dir()?, l.remotes()?)));
    let (common, remotes) = match opened {
        Ok(opened) => {
            memory.locked().opened(&clone.name);
            opened
        }
        Err(e) => {
            memory.locked().cannot(&clone.name, format!("{e:#}"), say);
            return;
        }
    };
    for remote in remotes {
        let key = (common.clone(), remote.clone());
        let what = format!("{}'s {remote}", clone.name);
        let copy = fetches::copies(&common, std::slice::from_ref(&remote)).remove(0);
        let ours = memory.locked().own.get(&key) == Some(&copy.began);
        if !ours && fetches::began_within(&copy, interval) {
            continue;
        }
        match open(instance, &clone.bare, &remote) {
            Ok(pushed) => {
                memory.locked().opened(&what);
                // A refusal stands in the fetcher, and in the copy's age.
                let _ = pushed.ask();
            }
            Err(e) => {
                memory.locked().cannot(&what, format!("{e:#}"), say);
                continue;
            }
        }
        let after = fetches::copies(&common, std::slice::from_ref(&remote)).remove(0);
        memory.locked().own.insert(key, after.began);
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::profiles::pushed_refs::fake::Remotes;
    use crate::profiles::pushed_refs::{Call, Reach, Reached, Transport, Tried};
    use crate::profiles::repository_address::{self, SshHost};
    use crate::scratch_repo::ScratchRepo;

    const MINUTE: Duration = Duration::from_secs(60);

    /// The fake way to every remote of a test, counting each fetch by the
    /// repository that made it, and when it began.
    pub(crate) struct Counted {
        way: Arc<Remotes>,
        fetches: Mutex<Vec<(PathBuf, Instant)>>,
    }

    impl Transport for Counted {
        fn call(&self, reach: &Reach<'_>, call: &Call<'_>) -> Result<Tried> {
            if let Call::Fetch { .. } = call {
                let dir = std::fs::canonicalize(reach.git_dir).unwrap();
                self.fetches.locked().push((dir, Instant::now()));
            }
            self.way.call(reach, call)
        }

        fn reached(&self, git_dir: &Path, url: &str) -> Reached {
            self.way.reached(git_dir, url)
        }

        fn settings(&self, git_dir: &Path) -> Result<repository_address::Settings> {
            self.way.settings(git_dir)
        }

        fn ssh(&self, settings: &repository_address::Settings, host: &SshHost) -> Result<String> {
            self.way.ssh(settings, host)
        }
    }

    impl Counted {
        pub(crate) fn new() -> Arc<Counted> {
            Arc::new(Counted {
                way: Remotes::new(),
                fetches: Mutex::default(),
            })
        }

        /// When each fetch `git_dir` made began.
        pub(crate) fn of(&self, git_dir: &Path) -> Vec<Instant> {
            let dir = std::fs::canonicalize(git_dir).unwrap();
            self.fetches
                .locked()
                .iter()
                .filter(|(d, _)| *d == dir)
                .map(|(_, at)| *at)
                .collect()
        }

        /// When each fetch began.
        pub(crate) fn all(&self) -> Vec<Instant> {
            self.fetches.locked().iter().map(|(_, at)| *at).collect()
        }
    }

    /// A test's host: its clone root, its fake way to each remote, and what
    /// its refresh said.
    struct Host {
        root: PathBuf,
        state: PathBuf,
        way: Arc<Counted>,
        said: Arc<Mutex<Vec<String>>>,
        programs: crate::programs::Programs,
    }

    impl Host {
        fn new(kit: &weir_resident::kit::Kit, name: &str) -> Host {
            let state = kit.state().join(name);
            let root = state.join("repositories");
            std::fs::create_dir_all(&root).unwrap();
            Host {
                root,
                state,
                way: Counted::new(),
                said: Arc::default(),
                programs: crate::kit_programs(kit),
            }
        }

        /// A bare clone of an origin of its own, its `main` holding one
        /// file, at `<root>/<owner>/<name>/<name>.git`: the clone's bare
        /// repository and the origin.
        fn clone_of(&self, owner: &str, name: &str) -> (PathBuf, ScratchRepo) {
            let origin = ScratchRepo::new(&self.state, &format!("{owner}-{name}-origin"));
            let main = origin.commit(&[], &[("README", "scratch\n")]);
            origin.set_ref("refs/heads/main", &main);
            let bare = self.root.join(owner).join(name).join(format!("{name}.git"));
            bare_at(&bare);
            let config = bare.join("config");
            let mut text = std::fs::read_to_string(&config).unwrap();
            text.push_str(&format!(
                "[remote \"origin\"]\n\turl = {}\n\tfetch = +refs/heads/*:refs/remotes/origin/*\n",
                origin.path().display()
            ));
            std::fs::write(&config, text).unwrap();
            (bare, origin)
        }

        /// The way a clone's remote is opened in a test: through the fake
        /// way, with no identity, its retry policy's pauses skipped;
        /// refused for a clone named `unopened`.
        fn open(&self) -> Open {
            let (way, programs) = (self.way.clone(), self.programs.clone());
            Arc::new(move |_, path, remote| {
                if path.ends_with("unopened.git") {
                    anyhow::bail!("its remote cannot be opened");
                }
                PushedRefs::open_through(
                    path,
                    remote,
                    None,
                    Arc::new(crate::retry::Policy::command().recording()),
                    way.clone(),
                    programs.clone(),
                )
            })
        }

        /// An act's ask of `bare`'s `origin`, as a round makes it, on the
        /// blocking pool of `kit`'s tasks.
        async fn act(&self, kit: &weir_resident::kit::Kit, bare: &Path) -> Result<()> {
            let (open, bare) = (self.open(), bare.to_path_buf());
            kit.tasks()
                .core(move |_| open(&settings(None, None), &bare, "origin")?.ask())
                .await
        }

        /// The host process's refresh, started on `kit`'s tasks over
        /// `settings`.
        fn start(&self, kit: &weir_resident::kit::Kit, settings: &Arc<Settings>) {
            let said = self.said.clone();
            Refresh {
                settings: settings.clone(),
                open: self.open(),
                say: Arc::new(move |line: &str| said.locked().push(line.to_string())),
            }
            .start(kit.tasks());
        }
    }

    /// The host's settings with the clone root `root` and the refresh every
    /// `refresh`, none for off.
    fn settings(root: Option<&Path>, refresh: Option<Duration>) -> Instance {
        let mut instance = Instance::from_text(
            "",
            None,
            4,
            4,
            crate::instance::HostMemory::all(16 << 30),
            None,
        )
        .unwrap();
        instance.clones = Clones {
            root: root.map(Path::to_path_buf),
            refresh,
        };
        instance
    }

    /// A bare repository made at `path`, and the folders that hold it.
    fn bare_at(path: &Path) {
        std::fs::create_dir_all(path).unwrap();
        gix::init_bare(path).unwrap();
    }

    /// The paused clock moved on by `d`, each timer it passes taken.
    async fn runs_for(d: Duration) {
        tokio::time::sleep(d).await;
    }

    /// Every path under `dir`, sorted.
    fn walk(dir: &Path) -> Vec<PathBuf> {
        let mut all = Vec::new();
        for e in std::fs::read_dir(dir).unwrap().flatten() {
            all.push(e.path());
            if e.file_type().unwrap().is_dir() {
                all.extend(walk(&e.path()));
            }
        }
        all.sort();
        all
    }

    /// When `copy`'s last answered fetch began.
    fn began(copy: &fetches::CopyAge) -> chrono::DateTime<chrono::Utc> {
        chrono::DateTime::parse_from_rfc3339(copy.began.as_deref().expect("began"))
            .unwrap()
            .with_timezone(&chrono::Utc)
    }

    /// copy-refresh's "A plain folder beside a clone": the clones under the
    /// root are its bare repositories alone, sorted by `<owner>/<name>`,
    /// and listing them leaves the root as it was.
    #[test]
    fn the_clones_under_the_root_are_its_bare_repositories() {
        crate::in_kit(|kit, _| {
            let host = Host::new(&kit, "listed");
            let (atlas, _) = host.clone_of("acme", "atlas");
            let (zeta, _) = host.clone_of("acme", "zeta");
            let (beta, _) = host.clone_of("aardvark", "beta");
            std::fs::create_dir_all(host.root.join("acme/other/other.git")).unwrap();
            std::fs::write(host.root.join("acme/notes"), "notes").unwrap();
            bare_at(&host.root.join("acme/misnamed/other.git"));
            let before = walk(&host.root);
            let listed = |name: &str, bare: &PathBuf| Listed {
                name: name.into(),
                bare: bare.clone(),
            };
            assert_eq!(
                clones(&host.root),
                vec![
                    listed("aardvark/beta", &beta),
                    listed("acme/atlas", &atlas),
                    listed("acme/zeta", &zeta),
                ]
            );
            assert_eq!(walk(&host.root), before);
            assert_eq!(clones(&host.root.join("none")), Vec::new());
        })
    }

    /// reader-tick's "Four clones in an hour": with an interval of four
    /// minutes, each of four clones is asked 15 times in an hour with no
    /// act, and no two asks start within a minute of each other.
    #[test]
    fn the_refresh_asks_each_clone_once_an_interval_spread_across_it() {
        weir_resident::kit::run(crate::kit_setup(), |kit| async move {
            let host = Host::new(&kit, "spread");
            let bares: Vec<PathBuf> = ["atlas", "beta", "gamma", "delta"]
                .iter()
                .map(|n| host.clone_of("acme", n).0)
                .collect();
            let held = Settings::new(settings(Some(&host.root), Some(4 * MINUTE)));
            host.start(&kit, &held);
            runs_for(60 * MINUTE - Duration::from_secs(1)).await;
            for bare in &bares {
                assert_eq!(host.way.of(bare).len(), 15, "{}", bare.display());
            }
            let mut at = host.way.all();
            at.sort();
            for pair in at.windows(2) {
                assert!(pair[1] - pair[0] >= MINUTE, "{:?}", pair[1] - pair[0]);
            }
            assert!(host.said.locked().is_empty(), "{:?}", host.said.locked());
        });
    }

    /// copy-refresh's "The refresh left unset": with the root named alone,
    /// no clone's remote is asked in an hour with no act.
    #[test]
    fn with_the_refresh_off_no_clone_is_fetched() {
        weir_resident::kit::run(crate::kit_setup(), |kit| async move {
            let host = Host::new(&kit, "off");
            for n in ["atlas", "beta", "gamma"] {
                host.clone_of("acme", n);
            }
            let held = Settings::new(settings(Some(&host.root), None));
            host.start(&kit, &held);
            runs_for(60 * MINUTE).await;
            assert!(host.way.all().is_empty(), "{:?}", host.way.all());
        });
    }

    /// reader-tick's "A clone an act just fetched": an act's fetch one
    /// minute before the refresh would ask the clone keeps the refresh from
    /// asking it in that interval, and it is asked in the next.
    #[test]
    fn the_refresh_passes_over_a_clone_an_act_fetched_within_the_interval() {
        weir_resident::kit::run(crate::kit_setup(), |kit| async move {
            let host = Host::new(&kit, "act");
            let (bare, _) = host.clone_of("acme", "atlas");
            let held = Settings::new(settings(Some(&host.root), Some(5 * MINUTE)));
            let start = Instant::now();
            host.start(&kit, &held);
            runs_for(4 * MINUTE).await;
            assert_eq!(host.way.of(&bare), vec![start], "the first interval's");
            host.act(&kit, &bare).await.unwrap();
            runs_for(2 * MINUTE).await;
            assert_eq!(
                host.way.of(&bare),
                vec![start, start + 4 * MINUTE],
                "the act's, and none of the refresh's at five minutes"
            );
            runs_for(5 * MINUTE).await;
            assert_eq!(
                host.way.of(&bare),
                vec![start, start + 4 * MINUTE, start + 10 * MINUTE],
                "the next interval's"
            );
        });
    }

    /// copy-refresh's "The remote refuses the refresh": the copy reads as
    /// last fetched, its refusal in the copy's age, and an act that asks
    /// within the wait gets that refusal with no call; a clone that cannot
    /// be opened is said once for its cause, and the clone after it is
    /// asked on time.
    #[test]
    fn a_refused_refresh_holds_back_the_clone_as_an_act_does() {
        weir_resident::kit::run(crate::kit_setup(), |kit| async move {
            let host = Host::new(&kit, "refused");
            let (bare, origin) = host.clone_of("acme", "atlas");
            let (unopened, _) = host.clone_of("acme", "unopened");
            let (zeta, _) = host.clone_of("acme", "zeta");
            let held = Settings::new(settings(Some(&host.root), Some(3 * MINUTE)));
            let start = Instant::now();
            host.start(&kit, &held);
            runs_for(MINUTE / 2).await;
            let common = std::fs::canonicalize(&bare).unwrap();
            let answered = fetches::copies(&common, &["origin".into()]).remove(0);
            assert!(answered.began.is_some(), "{answered:?}");
            // origin goes, so the next fetch of it is refused.
            let gone = origin.path().with_extension("gone");
            std::fs::rename(origin.path(), &gone).unwrap();
            runs_for(2 * MINUTE + 31 * Duration::from_secs(1)).await;
            // The refused fetch, tried again under its retry policy, at
            // the refresh's time.
            let mut asked = host.way.of(&bare);
            let calls = asked.len();
            asked.dedup();
            assert_eq!(asked, vec![start, start + 3 * MINUTE]);
            let refused = fetches::copies(&common, &["origin".into()]).remove(0);
            assert_eq!(refused.began, answered.began, "the copy as last fetched");
            let words = refused.refused.clone().expect("the refusal");
            assert!(
                words.contains("does not appear to be a git repository"),
                "{words}"
            );
            let held_back = host.act(&kit, &bare).await.unwrap_err();
            assert!(
                format!("{held_back:#}").contains("does not appear to be a git repository"),
                "{held_back:#}"
            );
            assert_eq!(
                host.way.of(&bare).len(),
                calls,
                "the act's ask made no call"
            );
            // The clone that cannot be opened is said once, and zeta, after
            // it, is asked at its time in each interval.
            runs_for(5 * MINUTE).await;
            assert!(host.way.of(&unopened).is_empty());
            assert_eq!(
                host.way.of(&zeta),
                vec![start + 2 * MINUTE, start + 5 * MINUTE, start + 8 * MINUTE]
            );
            let said = host.said.locked().clone();
            assert_eq!(said.len(), 1, "{said:?}");
            assert!(
                said[0].contains("acme/unopened") && said[0].contains("cannot be opened"),
                "{said:?}"
            );
        });
    }

    /// copy-refresh's "The age of the copy moves": an answered refresh
    /// gives the clone's copy a `began` of the refresh's start.
    #[test]
    fn a_refresh_moves_the_age_of_the_copy() {
        weir_resident::kit::run(crate::kit_setup(), |kit| async move {
            let host = Host::new(&kit, "age");
            let (bare, _) = host.clone_of("acme", "atlas");
            let common = std::fs::canonicalize(&bare).unwrap();
            let read = || fetches::copies(&common, &["origin".into()]).remove(0);
            assert_eq!(read().began, None, "never fetched");
            let held = Settings::new(settings(Some(&host.root), Some(5 * MINUTE)));
            host.start(&kit, &held);
            runs_for(MINUTE).await;
            let first = began(&read());
            runs_for(4 * MINUTE).await;
            let refreshed = fetches::wall();
            runs_for(MINUTE).await;
            let second = began(&read());
            assert!(
                (refreshed - second).abs() < chrono::TimeDelta::seconds(2),
                "{second} is not the refresh's start, {refreshed}"
            );
            assert!(
                second - first >= chrono::TimeDelta::seconds(299),
                "{first} to {second}"
            );
            assert_eq!(read().refused, None);
        });
    }

    /// copy-refresh's "The refresh turned on": a host process that runs
    /// with the refresh off takes up settings that name the root and turn
    /// it on, and asks the clone once within one interval of the change; a
    /// change of another table goes on with the interval, and the refresh
    /// turned off stops.
    #[test]
    fn the_refresh_turned_on_is_taken_up() {
        weir_resident::kit::run(crate::kit_setup(), |kit| async move {
            let host = Host::new(&kit, "turned-on");
            let (bare, _) = host.clone_of("acme", "atlas");
            let held = Settings::new(settings(None, None));
            host.start(&kit, &held);
            runs_for(30 * MINUTE).await;
            assert!(host.way.all().is_empty());
            let changed = Instant::now();
            held.take_up(settings(Some(&host.root), Some(5 * MINUTE)));
            runs_for(5 * MINUTE - Duration::from_secs(1)).await;
            assert_eq!(host.way.of(&bare), vec![changed]);
            let mut other = settings(Some(&host.root), Some(5 * MINUTE));
            other.bound = 3;
            held.take_up(other);
            runs_for(MINUTE).await;
            assert_eq!(host.way.of(&bare), vec![changed, changed + 5 * MINUTE]);
            held.take_up(settings(Some(&host.root), None));
            runs_for(30 * MINUTE).await;
            assert_eq!(host.way.of(&bare).len(), 2, "turned off");
        });
    }
}
