//! The place seam's profile over fakes of what it reaches: the repository's
//! worktrees as git would keep them, and the runs, whose supervisors and
//! release commands would be processes of their own. Its ports, scratch,
//! records, releases and previews are proven here in the test's own process,
//! starting no process and no git; git's own part, what a checkout holds and
//! how git lists and locks one, is the contract test
//! `tests/end_to_end/git.rs::the_git_worktree_places_against_real_git`.
use std::collections::{BTreeMap, BTreeSet};
use std::path::{Path, PathBuf};
use std::sync::{Arc, Mutex};

use crate::profiles::places::{Listed, PlaceRuns, Places, Worktrees};
use crate::runs::ReleaseWith;
use crate::Locked as _;
use anyhow::{bail, Result};
use sluice_seams::{Asked, CheckedOut, Checkout, Place, PreviewEnd, Rev, Setting, Settings};

const NAME: &str = "sluice/try/bolt/x/1";

/// A folder of the test's own under the kit's state folder, which no
/// other folder of the test shares, whatever name it gives.
struct Scratch(PathBuf);

impl Scratch {
    fn new(state: &Path, name: &str) -> Scratch {
        static MADE: std::sync::atomic::AtomicUsize = std::sync::atomic::AtomicUsize::new(0);
        let made = MADE.fetch_add(1, std::sync::atomic::Ordering::Relaxed);
        let dir = state.join(format!("{name}-{made}"));
        std::fs::create_dir_all(&dir).unwrap();
        Scratch(dir)
    }

    fn path(&self) -> &Path {
        &self.0
    }
}

/// A checkout as the fake keeps it.
#[derive(Clone, Debug)]
struct Entry {
    head: Rev,
    locked: Option<String>,
    branch: Option<String>,
}

/// The repository's worktrees as git would keep them: a checkout added is
/// a folder holding nothing, which is clean while nothing is written in
/// it; one locked is refused removal, as `git worktree remove --force`
/// refuses one.
#[derive(Default)]
struct FakeWorktrees {
    list: Mutex<BTreeMap<PathBuf, Entry>>,
}

impl FakeWorktrees {
    /// `path` as the fake lists it, resolved where it exists, as git
    /// matches a folder by what it is on disk.
    fn key(path: &Path) -> PathBuf {
        std::fs::canonicalize(path).unwrap_or_else(|_| path.to_path_buf())
    }

    /// A worktree at `path` with `branch` checked out at `head`, as a
    /// session's is.
    fn on_branch(&self, path: &Path, branch: &str, head: &Rev) {
        std::fs::create_dir_all(path).unwrap();
        self.list.locked().insert(
            FakeWorktrees::key(path),
            Entry {
                head: head.clone(),
                locked: None,
                branch: Some(branch.into()),
            },
        );
    }

    /// git's entry for the checkout at `path` dropped, its folder left,
    /// as git's removal that stopped part way leaves it (deneb,
    /// 2026-11-10: `Directory not empty`, then `is not a working tree`).
    fn forget(&self, path: &Path) {
        assert!(path.is_dir());
        self.list.locked().remove(&FakeWorktrees::key(path));
    }

    /// The checkout at `path` locked with `reason`, as `git worktree lock`
    /// or an add stopped part way leaves it.
    fn lock(&self, path: &Path, reason: &str) {
        let mut list = self.list.locked();
        list.get_mut(&FakeWorktrees::key(path)).unwrap().locked = Some(reason.into());
    }
}

impl Worktrees for FakeWorktrees {
    fn listed(&self, path: &Path) -> Result<bool> {
        Ok(self.list.locked().contains_key(&FakeWorktrees::key(path)))
    }

    fn entry(&self, path: &Path) -> Result<Option<Listed>> {
        Ok(self
            .list
            .locked()
            .get(&FakeWorktrees::key(path))
            .map(|e| Listed {
                head: Some(e.head.clone()),
                locked: e.locked.clone(),
            }))
    }

    fn checked_out(&self) -> Result<Vec<CheckedOut>> {
        Ok(self
            .list
            .locked()
            .iter()
            .filter_map(|(path, e)| {
                e.branch.as_ref().map(|b| CheckedOut {
                    worktree: path.clone(),
                    branch: b.clone(),
                    head: e.head.clone(),
                })
            })
            .collect())
    }

    fn add(&self, path: &Path, rev: &Rev) -> Result<()> {
        if path.exists() {
            bail!("'{}' already exists", path.display());
        }
        std::fs::create_dir_all(path)?;
        self.list.locked().insert(
            FakeWorktrees::key(path),
            Entry {
                head: rev.clone(),
                locked: None,
                branch: None,
            },
        );
        Ok(())
    }

    fn clean(&self, path: &Path) -> Result<bool> {
        Ok(std::fs::read_dir(path)?.next().is_none())
    }

    fn unlock(&self, path: &Path) -> Result<()> {
        if let Some(e) = self.list.locked().get_mut(&FakeWorktrees::key(path)) {
            e.locked = None;
        }
        Ok(())
    }

    fn remove(&self, path: &Path) -> Result<std::result::Result<(), String>> {
        let key = FakeWorktrees::key(path);
        if let Some(why) = self.list.locked().get(&key).and_then(|e| e.locked.clone()) {
            return Ok(Err(format!(
                "fatal: cannot remove a locked working tree, lock reason: {why}"
            )));
        }
        if path.exists() {
            std::fs::remove_dir_all(path)?;
        }
        self.list.locked().remove(&key);
        Ok(Ok(()))
    }

    fn prune(&self) -> Result<()> {
        self.list.locked().retain(|p, _| p.exists());
        Ok(())
    }
}

/// The runs of the repository's places as their supervisors would keep
/// them: each call the profile makes is noted, and a release fails while
/// the test gives it words.
#[derive(Default)]
struct FakeRuns {
    dir: PathBuf,
    calls: Mutex<Vec<String>>,
    failing: Mutex<Option<String>>,
    /// The places whose runs stored a release command.
    stored: Mutex<BTreeSet<String>>,
    /// What happens once while the next release is under way.
    during: Mutex<Option<Box<dyn FnOnce() + Send>>>,
}

impl FakeRuns {
    fn noted(&self, call: String) -> Result<()> {
        self.calls.locked().push(call);
        let during = self.during.locked().take();
        if let Some(during) = during {
            during();
        }
        match self.failing.locked().as_ref() {
            Some(words) => bail!("{words}"),
            None => Ok(()),
        }
    }

    /// The calls made of `name`, each by its method alone.
    fn of(&self, name: &str) -> Vec<String> {
        self.calls
            .locked()
            .iter()
            .filter_map(|c| {
                let (method, rest) = c.split_once(' ')?;
                (rest == name || rest.starts_with(&format!("{name} "))).then(|| method.into())
            })
            .collect()
    }
}

impl PlaceRuns for FakeRuns {
    fn discard(&self, name: &str) -> Result<()> {
        self.calls.locked().push(format!("discard {name}"));
        Ok(())
    }
    fn discard_all(&self, place: &str) -> Result<()> {
        self.calls.locked().push(format!("discard_all {place}"));
        Ok(())
    }
    fn end_keeping(&self, name: &str) -> Result<()> {
        self.calls.locked().push(format!("end_keeping {name}"));
        Ok(())
    }
    fn release_dir(&self, place: &str) -> PathBuf {
        self.dir.join(crate::runs::flat_name(place))
    }
    fn release_gone(&self, name: &str, cwd: &Path) -> Result<bool> {
        self.noted(format!("release_gone {name} {}", cwd.display()))?;
        Ok(self.stored.locked().contains(name))
    }
    fn remove(&self, name: &str) -> Result<()> {
        self.noted(format!("remove {name}"))
    }
    fn release_keeping(&self, name: &str) -> Result<()> {
        self.noted(format!("release_keeping {name}"))
    }
    /// Ending the runs with no release fails never, since it runs nothing;
    /// a release fails as the fake says.
    fn remove_all_with(&self, place: &str, with: ReleaseWith) -> Result<()> {
        let with = match with {
            ReleaseWith::LastRun => "last-run".to_string(),
            ReleaseWith::Fresh(None) => {
                let call = format!("remove_all_with {place} none");
                self.calls.locked().push(call);
                return Ok(());
            }
            ReleaseWith::Fresh(Some(r)) => r.release.unwrap_or(r.argv).join(" "),
        };
        self.noted(format!("remove_all_with {place} {with}"))
    }
}

/// A repository's places over the fakes: its common directory, the
/// directory standing for the user's scratch, the host's held ports, and
/// the ports something else on the host listens on.
struct Repo {
    common: PathBuf,
    worktrees: Arc<FakeWorktrees>,
    runs: Arc<FakeRuns>,
    user: Scratch,
    ports: Scratch,
    listened: Arc<Mutex<std::collections::BTreeSet<u16>>>,
    _dir: Scratch,
}

impl Repo {
    fn new(state: &Path, name: &str) -> Repo {
        let dir = Scratch::new(state, name);
        let common = dir.path().join(name).join(".git");
        std::fs::create_dir_all(&common).unwrap();
        let runs = Arc::new(FakeRuns {
            dir: dir.path().join("runs"),
            ..FakeRuns::default()
        });
        Repo {
            common,
            worktrees: Arc::default(),
            runs,
            user: Scratch::new(state, "u"),
            ports: Scratch::new(state, &format!("{name}-ports")),
            listened: Arc::default(),
            _dir: dir,
        }
    }

    /// Something else on the host listens on `port` from now.
    fn listen(&self, port: u16) {
        self.listened.locked().insert(port);
    }

    /// The directory standing for the user's scratch directory: a path not
    /// yet made, in a short directory of the test's own
    /// (`a-places-scratch-has-a-short-path-that-its-record-names`).
    fn user_dir(&self) -> PathBuf {
        self.user.path().join("u")
    }

    fn places(&self) -> Places {
        let listened = self.listened.clone();
        Places::new(&self.common, self.worktrees.clone(), self.runs.clone())
            .with_scratch_root(self.user_dir())
            .with_ports(self.ports.path().to_path_buf())
            .probing_ports(move |port| !listened.locked().contains(&port))
    }

    /// The ports the host holds, `held/<port>`, each naming the record of
    /// the place that holds it.
    fn held(&self) -> Vec<u16> {
        let mut held: Vec<u16> = match std::fs::read_dir(self.ports.path().join("held")) {
            Ok(entries) => entries
                .map(|e| e.unwrap().file_name().to_string_lossy().parse().unwrap())
                .collect(),
            Err(e) if e.kind() == std::io::ErrorKind::NotFound => Vec::new(),
            Err(e) => panic!("{e}"),
        };
        held.sort();
        held
    }

    /// The record of the place `name`, as written.
    fn record(&self, file: &str) -> serde_json::Value {
        let path = self.common.join("sluice/.places").join(file);
        serde_json::from_slice(&std::fs::read(path).unwrap()).unwrap()
    }

    /// The one record under `.places/`.
    fn only_record(&self) -> serde_json::Value {
        let dir = self.common.join("sluice/.places");
        let file = dir
            .read_dir()
            .unwrap()
            .map(|e| e.unwrap().path())
            .find(|p| p.extension().is_some_and(|x| x == "json"))
            .unwrap();
        self.record(&file.file_name().unwrap().to_string_lossy())
    }

    /// A session's worktree on `unit/<name>`, as git lists it.
    fn session(&self, name: &str) -> PathBuf {
        let path = self._dir.path().join(format!("{name}.session"));
        self.worktrees
            .on_branch(&path, &format!("unit/{name}"), &rev());
        path
    }
}

fn rev() -> Rev {
    Rev::new("c0ffee0000000000000000000000000000000000")
}

fn ported(names: &[&str], from: &str) -> Settings {
    let mut s = Settings::new();
    s.insert(
        "ports".into(),
        Setting::List(names.iter().map(|n| n.to_string()).collect()),
    );
    s.insert("ports_from".into(), Setting::Text(from.into()));
    s
}

fn port(place: &Place, name: &str) -> u16 {
    place.env[name].parse().unwrap()
}

/// The ports `place` was given, sorted.
fn given(place: &Place) -> Vec<u16> {
    let mut ports: Vec<u16> = place
        .env
        .iter()
        .filter(|(k, _)| k.starts_with("SLUICE_PORT_"))
        .map(|(_, v)| v.parse().unwrap())
        .collect();
    ports.sort();
    ports
}

/// The first of `n` ports in a row for the test that asks: the next that
/// no test of this process was given. The host's listeners are the
/// repository's table ([`Repo::listen`]) and its held ports a folder of
/// the test's own, so no port of the host is bound or asked.
fn ports(n: u16) -> u16 {
    static NEXT: std::sync::Mutex<Option<u16>> = std::sync::Mutex::new(None);
    let mut next = NEXT.lock().unwrap_or_else(|e| e.into_inner());
    let from = next.unwrap_or(25000);
    *next = Some(from + n);
    from
}

/// Two places alive at once hold their own ports, each its names' ports in a
/// row, in the order written, no port shared, and a short name each; a
/// place's ports are free again once it is released
/// (`each-place-holds-its-own-ports-for-its-whole-life`).
#[test]
fn places_alive_at_once_hold_their_own_ports() {
    crate::in_kit(|kit, _| {
        let repo = Repo::new(kit.state(), "checkouts-ports");
        let p = repo.places();
        let from = ports(6);
        let settings = ported(&["web", "api-server"], &from.to_string());
        let in_a_row = |place: &Place| {
            let web = port(place, "SLUICE_PORT_WEB");
            assert_eq!(
                port(place, "SLUICE_PORT_API_SERVER"),
                web + 1,
                "not in a row"
            );
            assert!(web >= from, "below ports_from: {web}");
        };
        let a = p.materialize("sluice/try/a/1", &rev(), &settings).unwrap();
        let b = p.materialize("sluice/try/b/1", &rev(), &settings).unwrap();
        in_a_row(&a);
        in_a_row(&b);
        let mut both = [given(&a), given(&b)].concat();
        both.sort();
        both.dedup();
        assert_eq!(both.len(), 4, "two places hold one port");
        assert_eq!(repo.held(), both);
        assert_ne!(a.env["SLUICE_PLACE"], b.env["SLUICE_PLACE"]);
        assert!(a.env["SLUICE_PLACE"].starts_with("sluice-"));

        p.release("sluice/try/a/1").unwrap();
        assert_eq!(repo.held(), given(&b), "a's ports are free again");
        let c = p.materialize("sluice/try/c/1", &rev(), &settings).unwrap();
        assert!(
            given(&c).iter().all(|p| !given(&b).contains(p)),
            "c was given a port b holds"
        );
        p.release("sluice/try/b/1").unwrap();
        p.release("sluice/try/c/1").unwrap();
        assert!(repo.held().is_empty());
    })
}

/// A port something else holds is passed over, with the run it would
/// begin (`each-place-holds-its-own-ports-for-its-whole-life`).
#[test]
fn a_block_with_a_port_in_use_is_passed_over() {
    crate::in_kit(|kit, _| {
        let repo = Repo::new(kit.state(), "checkouts-busy");
        let p = repo.places();
        let from = ports(4);
        repo.listen(from + 1);
        let a = p
            .materialize(NAME, &rev(), &ported(&["web", "api"], &from.to_string()))
            .unwrap();
        // The run from `from` holds the busy port, so the run after it is
        // given.
        assert_eq!(port(&a, "SLUICE_PORT_WEB"), from + 2);
        assert_eq!(port(&a, "SLUICE_PORT_API"), from + 3);
        p.release(NAME).unwrap();
    })
}

/// A worktree's place keeps the ports it was given at its first run, read from
/// its record, however its branch's policy changes: a port listed before its
/// name moves nothing (`each-place-holds-its-own-ports-for-its-whole-life`).
#[test]
fn a_places_ports_are_read_from_its_record() {
    crate::in_kit(|kit, _| {
        let repo = Repo::new(kit.state(), "checkouts-ports-record");
        let p = repo.places();
        let session = repo.session("a");
        let from = ports(6);
        let first = p
            .adopt(
                session.to_str().unwrap(),
                "bolt/x",
                &ported(&["web", "api"], &from.to_string()),
                "2026-11-13T09:00:00Z",
            )
            .unwrap();
        let api = port(&first, "SLUICE_PORT_API");
        // The policy now lists a port more, before both.
        let next = p
            .adopt(
                session.to_str().unwrap(),
                "bolt/x",
                &ported(&["db", "web", "api"], &from.to_string()),
                "2026-11-13T09:05:00Z",
            )
            .unwrap();
        assert_eq!(port(&next, "SLUICE_PORT_API"), api);
        assert_eq!(given(&next), given(&first));
        assert!(!next.env.contains_key("SLUICE_PORT_DB"));
        // The record names them, and the host holds them for it.
        assert_eq!(
            repo.only_record()["ports"]["SLUICE_PORT_API"],
            api.to_string()
        );
        assert_eq!(repo.held(), given(&first));
        p.release(&first.name).unwrap();
        assert!(repo.held().is_empty());
    })
}

/// A candidate's place holding three ports, released, leaves none of the
/// three held on the host, and the next place may take them.
#[test]
fn a_release_frees_the_ports_its_record_names() {
    crate::in_kit(|kit, _| {
        let repo = Repo::new(kit.state(), "checkouts-release-ports");
        let p = repo.places();
        let from = ports(3);
        let settings = ported(&["web", "api", "db"], &from.to_string());
        let a = p.materialize(NAME, &rev(), &settings).unwrap();
        assert_eq!(given(&a).len(), 3);
        assert_eq!(repo.held(), given(&a));
        p.release(NAME).unwrap();
        assert!(repo.held().is_empty(), "a port is still held");
        let b = p.materialize(NAME, &rev(), &settings).unwrap();
        assert_eq!(given(&b), given(&a));
        p.release(NAME).unwrap();
    })
}

/// A place's ports are names a check can be given: refused otherwise.
#[test]
fn ports_with_bad_names_are_refused() {
    crate::in_kit(|kit, _| {
        let repo = Repo::new(kit.state(), "checkouts-bad-ports");
        let p = repo.places();
        for (names, from) in [
            (&["a b"][..], "41200"),
            (&["web", "WEB"][..], "41200"),
            (&["web"][..], "80"),
        ] {
            assert!(p.materialize(NAME, &rev(), &ported(names, from)).is_err());
        }
    })
}

/// The worktrees git lists for the repository.
fn listed(repo: &Repo) -> Vec<PathBuf> {
    repo.worktrees
        .checked_out()
        .unwrap()
        .into_iter()
        .map(|c| c.worktree)
        .collect()
}

/// Whether the call `call` was made, as [`FakeRuns`] notes it.
fn called(repo: &Repo, call: &str) -> bool {
    repo.runs.calls.locked().iter().any(|c| c == call)
}

/// A session's worktree is adopted as found, never made: no worktree is
/// added and nothing of it changes; it holds the same ports on every run
/// until it is released, and no two worktrees share a port.
#[test]
fn a_sessions_worktree_is_adopted_with_ports_it_keeps() {
    crate::in_kit(|kit, _| {
        let repo = Repo::new(kit.state(), "checkouts-adopt");
        let p = repo.places();
        let session = repo.session("a");
        let other = repo.session("other");
        let from = ports(4);
        let settings = ported(&["web", "db"], &from.to_string());
        let before = listed(&repo);

        let a = p
            .adopt(
                session.to_str().unwrap(),
                "bolt/x",
                &settings,
                "2026-10-14T09:00:00Z",
            )
            .unwrap();
        assert_eq!(a.path, std::fs::canonicalize(&session).unwrap());
        assert!(a.name.starts_with("session/"), "{}", a.name);
        assert!(a.tmp.is_dir());
        assert_eq!(port(&a, "SLUICE_PORT_DB"), port(&a, "SLUICE_PORT_WEB") + 1);
        assert!(a.env["SLUICE_PLACE"].starts_with("sluice-"));

        // Its second run: the same place, the same ports, the same short name,
        // whatever the policy now lists.
        let again = p
            .adopt(
                session.to_str().unwrap(),
                "bolt/x",
                &ported(&["web"], &from.to_string()),
                "2026-10-14T09:00:00Z",
            )
            .unwrap();
        assert_eq!(again, a);

        let b = p
            .adopt(
                other.to_str().unwrap(),
                "bolt/x",
                &settings,
                "2026-10-14T09:00:00Z",
            )
            .unwrap();
        // Other ports: a port something else holds is passed over, so which
        // are given is the host's to say.
        let (aw, ad) = (port(&a, "SLUICE_PORT_WEB"), port(&a, "SLUICE_PORT_DB"));
        let (bw, bd) = (port(&b, "SLUICE_PORT_WEB"), port(&b, "SLUICE_PORT_DB"));
        assert_eq!(bd, bw + 1);
        assert!(bw >= from, "{bw}");
        assert!(![aw, ad].contains(&bw) && ![aw, ad].contains(&bd));
        assert_ne!(a.env["SLUICE_PLACE"], b.env["SLUICE_PLACE"]);

        assert_eq!(
            std::fs::read_dir(&session).unwrap().count(),
            0,
            "the session's worktree was touched"
        );
        assert_eq!(listed(&repo), before, "a worktree was added");
        p.release(&a.name).unwrap();
        p.release(&b.name).unwrap();
    })
}

/// Releasing a session's place ends its runs and runs the release command
/// once, as its last run carried it, removes its scratch directory and
/// lets its ports go, and leaves the worktree as it was; a second release
/// runs nothing (`a-release-ends-everything-started-in-its-place`).
#[test]
fn releasing_a_sessions_place_leaves_its_worktree() {
    crate::in_kit(|kit, _| {
        let repo = Repo::new(kit.state(), "checkouts-session-release");
        let p = repo.places();
        let session = repo.session("a");
        let settings = ported(&["web"], &ports(1).to_string());
        let before = listed(&repo);
        let place = p
            .adopt(
                session.to_str().unwrap(),
                "bolt/x",
                &settings,
                "2026-10-14T09:00:00Z",
            )
            .unwrap();

        p.release(&place.name).unwrap();
        assert_eq!(repo.runs.of(&place.name), ["remove_all_with"]);
        assert!(called(
            &repo,
            &format!("remove_all_with {} last-run", place.name)
        ));
        assert!(!place.tmp.exists());
        assert!(repo.held().is_empty());
        assert!(session.is_dir());
        assert_eq!(listed(&repo), before, "the worktree is still listed");

        // Its ports are free for another worktree.
        let other = repo.session("next");
        let next = p
            .adopt(
                other.to_str().unwrap(),
                "bolt/x",
                &settings,
                "2026-10-14T09:00:00Z",
            )
            .unwrap();
        assert_eq!(
            port(&next, "SLUICE_PORT_WEB"),
            port(&place, "SLUICE_PORT_WEB")
        );
        p.release(&next.name).unwrap();

        // Again: nothing to release, and no release command runs, though any
        // run a stop left ends.
        p.release(&place.name).unwrap();
        assert!(called(
            &repo,
            &format!("remove_all_with {} none", place.name)
        ));
        assert!(session.exists());
    })
}

/// A session's place is released under the release command its branch's
/// policy states now, built by the check seam; given no policy, the one its
/// last run carried runs; released, it has nothing more to release.
#[test]
fn a_sessions_place_is_released_under_the_policy_read_now() {
    crate::in_kit(|kit, programs| {
        use sluice_seams::{Limits, ReleasePolicy, Released};
        let repo = Repo::new(kit.state(), "checkouts-release-now");
        let p = repo.places().with_release(
            Box::new(crate::profiles::checks::names_release),
            Box::new(move |place, tests, limits, dir| {
                crate::profiles::checks::release_request(
                    place,
                    tests,
                    limits,
                    crate::instance::Machine::Shared,
                    2,
                    &[],
                    &Default::default(),
                    dir,
                    &programs,
                )
            }),
        );
        let session = repo.session("a");
        let settings = ported(&["web"], &ports(1).to_string());
        let adopt = || {
            p.adopt(
                session.to_str().unwrap(),
                "bolt/x",
                &settings,
                "2026-10-14T09:00:00Z",
            )
            .unwrap()
        };
        let policy = |cmd: &str| ReleasePolicy {
            branch: "bolt/x".into(),
            tests: Settings::from([("release".into(), Setting::Text(cmd.into()))]),
            limits: Limits::default(),
        };

        // Released under the policy's command.
        let place = adopt();
        assert_eq!(
            p.release_session(&place.name, Some(&policy("scripts/new")))
                .unwrap(),
            Released::Policy
        );
        assert!(called(
            &repo,
            &format!("remove_all_with {} /bin/sh -c scripts/new", place.name)
        ));
        assert!(p.adopted(session.to_str().unwrap()).unwrap().is_none());

        // Given no policy: the last run's.
        let place = adopt();
        assert_eq!(
            p.adopted(session.to_str().unwrap())
                .unwrap()
                .map(|a| a.branch),
            Some("bolt/x".to_string())
        );
        assert_eq!(
            p.release_session(&place.name, None).unwrap(),
            Released::LastRun
        );
        assert!(called(
            &repo,
            &format!("remove_all_with {} last-run", place.name)
        ));
        assert_eq!(
            p.release_session(&place.name, None).unwrap(),
            Released::Nothing
        );
        assert!(session.is_dir());
    })
}

/// A worktree sluice holds nothing for is released under the policy's
/// release command, by a place made for the release alone and let go once
/// it ends, passed or failed, so nothing is kept for the worktree.
#[test]
fn an_unheld_worktrees_release_runs_its_command_and_keeps_nothing() {
    crate::in_kit(|kit, programs| {
        use sluice_seams::{Limits, ReleasePolicy, Released};
        let repo = Repo::new(kit.state(), "checkouts-release-unheld");
        let p = repo.places().with_release(
            Box::new(crate::profiles::checks::names_release),
            Box::new(move |place, tests, limits, dir| {
                crate::profiles::checks::release_request(
                    place,
                    tests,
                    limits,
                    crate::instance::Machine::Shared,
                    2,
                    &[],
                    &Default::default(),
                    dir,
                    &programs,
                )
            }),
        );
        let session = repo.session("a");
        let name = format!(
            "{}{}",
            crate::runs::SESSION,
            std::fs::canonicalize(&session).unwrap().display()
        );
        let policy = ReleasePolicy {
            branch: "main".into(),
            tests: Settings::from([("release".into(), Setting::Text("scripts/release".into()))]),
            limits: Limits::default(),
        };

        assert_eq!(
            p.release_session(&name, Some(&policy)).unwrap(),
            Released::Policy
        );
        assert!(called(
            &repo,
            &format!("remove_all_with {name} /bin/sh -c scripts/release")
        ));
        assert!(p.session_places().unwrap().is_empty());

        *repo.runs.failing.locked() = Some("emulator still answers".into());
        let e = p.release_session(&name, Some(&policy)).unwrap_err();
        assert!(format!("{e:#}").contains("emulator still answers"), "{e:#}");
        assert!(called(&repo, &format!("discard_all {name}")));
        assert!(p.session_places().unwrap().is_empty());
        assert!(session.is_dir());
    })
}

/// A session's place freed at its failure's acceptance has its runs removed
/// and its scratch directory and ports let go, with no release command run,
/// and its worktree left as it was.
#[test]
fn freeing_a_sessions_place_leaves_its_worktree() {
    crate::in_kit(|kit, _| {
        let repo = Repo::new(kit.state(), "checkouts-session-free");
        let p = repo.places();
        let session = repo.session("a");
        let settings = ported(&["web"], &ports(1).to_string());
        let before = listed(&repo);
        let place = p
            .adopt(session.to_str().unwrap(), "bolt/x", &settings, "now")
            .unwrap();
        assert!(!p.gone(&place.name).unwrap());

        p.free(&place.name).unwrap();
        assert_eq!(repo.runs.of(&place.name), ["discard"], "a release ran");
        assert!(!place.tmp.exists());
        assert!(p.session_places().unwrap().is_empty());
        assert!(session.is_dir());
        assert_eq!(listed(&repo), before, "the worktree is still listed");
        let other = repo.session("after-free");
        let next = p
            .adopt(other.to_str().unwrap(), "bolt/x", &settings, "now")
            .unwrap();
        assert_eq!(
            port(&next, "SLUICE_PORT_WEB"),
            port(&place, "SLUICE_PORT_WEB")
        );
        p.release(&next.name).unwrap();
    })
}

/// A session's place whose release command fails keeps its record, held at
/// once, with what failed and its tries, its ports and its scratch
/// directory; freed, it is gone
/// (`a-failed-release-holds-its-place-and-never-its-branch`).
#[test]
fn a_failed_session_release_keeps_its_place_with_what_failed() {
    crate::in_kit(|kit, _| {
        let repo = Repo::new(kit.state(), "checkouts-session-failed");
        let p = repo.places();
        let session = repo.session("a");
        let place = p
            .adopt(
                session.to_str().unwrap(),
                "bolt/x",
                &ported(&["web"], &ports(1).to_string()),
                "now",
            )
            .unwrap();
        *repo.runs.failing.locked() = Some("release: usage: scripts/preview up".into());

        let e = p.release_session(&place.name, None).unwrap_err();
        assert!(
            format!("{e:#}").contains("usage: scripts/preview up"),
            "{e:#}"
        );
        let held = p.session_places().unwrap();
        assert_eq!(held.len(), 1);
        let failure = held[0].release_failed.clone().expect("what failed is kept");
        assert!(
            failure.failed.contains("usage: scripts/preview up"),
            "{failure:?}"
        );
        assert_eq!((failure.tries, failure.stopped), (1, true));
        assert_eq!(
            held[0].ports.get("SLUICE_PORT_WEB"),
            place.env.get("SLUICE_PORT_WEB"),
            "its ports are kept"
        );
        assert!(place.tmp.exists());

        p.release_session(&place.name, None).unwrap_err();
        let again = p.session_places().unwrap()[0]
            .release_failed
            .clone()
            .unwrap();
        assert_eq!(again.tries, 2);

        *repo.runs.failing.locked() = None;
        p.free(&place.name).unwrap();
        assert!(p.session_places().unwrap().is_empty());
        assert!(!place.tmp.exists());
        assert!(session.exists());
    })
}

/// While a release of a worktree is under way, no other ends anything of it:
/// one asked again, one of a worktree that has gone, and one that accepts the
/// failure of a release that is another process's are each refused at once and
/// hold nothing. The first ends whole, and what follows it finds nothing to
/// release
/// (`a-release-ends-everything-started-in-its-place@982f76710ebc`).
#[test]
fn a_worktree_has_one_release_at_a_time() {
    crate::in_kit(|kit, _| {
        use sluice_seams::Released;
        let repo = Repo::new(kit.state(), "checkouts-one-release");
        let p = repo.places();
        let session = repo.session("a");
        let place = p
            .adopt(
                session.to_str().unwrap(),
                "bolt/x",
                &ported(&[], "0"),
                "now",
            )
            .unwrap();
        let name = place.name.clone();
        let said: Arc<Mutex<Vec<String>>> = Arc::default();
        let (second, words, of) = (repo.places(), said.clone(), name.clone());
        *repo.runs.during.locked() = Some(Box::new(move || {
            for refused in [
                second.release_session(&of, None).map(|_| ()),
                second.free(&of),
                second.release_gone(&of).map(|_| ()),
            ] {
                let e = refused.expect_err("a second release went on");
                assert!(sluice_seams::release_under_way(&e), "{e:#}");
                words.locked().push(format!("{e:#}"));
            }
            assert!(second.session_places().unwrap()[0].release_failed.is_none());
        }));
        assert_eq!(p.release_session(&name, None).unwrap(), Released::LastRun);
        assert_eq!(said.locked().len(), 3);
        assert!(said.locked()[0].contains("is under way"), "{said:?}");
        assert_eq!(repo.runs.of(&name), ["remove_all_with"], "a second one ran");
        assert_eq!(p.release_session(&name, None).unwrap(), Released::Nothing);
        let left = std::fs::read_dir(repo.common.join("sluice/.places")).unwrap();
        assert_eq!(left.count(), 0, "its lock is left");
    })
}

fn method(m: &str) -> Settings {
    Settings::from([("method".into(), Setting::Text(m.into()))])
}

/// The place holds its revision, with a scratch directory of its own
/// outside it, as git made it.
fn holds(repo: &Repo, place: &Place, rev: &Rev) {
    let entry = repo.worktrees.entry(&place.path).unwrap().expect("listed");
    assert_eq!(entry.head.as_ref(), Some(rev));
    assert!(repo.worktrees.clean(&place.path).unwrap());
    assert!(place.tmp.is_dir());
    assert_eq!(std::fs::read_dir(&place.tmp).unwrap().count(), 0);
    assert!(!place.tmp.starts_with(&place.path));
}

/// Nothing of `place` is left: its checkout, its scratch, its listing.
fn left_behind(repo: &Repo, place: &Place) {
    assert!(!place.path.exists(), "{} left", place.path.display());
    assert!(!place.tmp.exists());
    assert!(!repo.worktrees.listed(&place.path).unwrap());
}

/// A place is made under the repository's `.places/`, holding its revision,
/// its directories' names holding no `%`, which clang and other tools read
/// as a random character in a temporary file's path; its release ends its
/// run first, which the runs end as the supervisor's contract test
/// (`tests/end_to_end/processes.rs`) has a run in progress removed, and
/// leaves nothing, and a release of one released or never made is nothing.
#[test]
fn a_place_is_its_candidate_and_leaves_nothing() {
    crate::in_kit(|kit, _| {
        let repo = Repo::new(kit.state(), "checkouts-made");
        let p = repo.places();
        let place = p.materialize(NAME, &rev(), &Settings::new()).unwrap();
        holds(&repo, &place, &rev());
        assert!(place.path.starts_with(repo.common.join("sluice/.places")));
        for dir in [&place.path, &place.tmp] {
            let name = dir.file_name().unwrap().to_string_lossy();
            assert!(!name.contains('%'), "{}", dir.display());
        }
        p.release(NAME).unwrap();
        assert_eq!(repo.runs.of(NAME), ["remove"]);
        left_behind(&repo, &place);
        p.release(NAME).unwrap();
        p.release("sluice/try/bolt/x/never").unwrap();
    })
}

/// A place left by a step that stopped part way is made again under its
/// name; one whose checkout was deleted by hand is released.
#[test]
fn a_place_left_by_a_crash() {
    crate::in_kit(|kit, _| {
        let repo = Repo::new(kit.state(), "checkouts-crash");
        let p = repo.places();
        let first = p.materialize(NAME, &rev(), &Settings::new()).unwrap();
        std::fs::write(first.path.join("debris"), "x").unwrap();
        let again = p.materialize(NAME, &rev(), &Settings::new()).unwrap();
        holds(&repo, &again, &rev());
        std::fs::remove_dir_all(&again.path).unwrap();
        p.release(NAME).unwrap();
        left_behind(&repo, &again);
    })
}

/// A checkout git left locked `initializing` is unlocked, removed and made
/// again under its name.
#[test]
fn a_checkout_left_locked_initializing_is_made_again() {
    crate::in_kit(|kit, _| {
        let repo = Repo::new(kit.state(), "checkouts-locked-again");
        let p = repo.places();
        let place = p.materialize(NAME, &rev(), &Settings::new()).unwrap();
        repo.worktrees.lock(&place.path, "initializing");
        let again = p.materialize(NAME, &rev(), &Settings::new()).unwrap();
        holds(&repo, &again, &rev());
        let entry = repo.worktrees.entry(&again.path).unwrap().unwrap();
        assert_eq!(entry.locked, None);
        p.release(NAME).unwrap();
        left_behind(&repo, &again);
    })
}

/// A policy that names a method, the one there is among them, is refused
/// before anything is made, naming it.
#[test]
fn an_unknown_method_is_refused() {
    crate::in_kit(|kit, _| {
        let repo = Repo::new(kit.state(), "checkouts-method");
        let p = repo.places();
        for name in ["worktrunk", "archive", "rsync", "git-worktree"] {
            let e = p.materialize(NAME, &rev(), &method(name)).unwrap_err();
            assert!(format!("{e:#}").contains(name), "{e:#}");
        }
        assert!(!repo.common.join("sluice/.places").exists());
        assert!(listed(&repo).is_empty());
    })
}

/// `[checkout]` names no method, and a place is made all the same.
#[test]
fn a_policy_need_not_name_the_method() {
    crate::in_kit(|kit, _| {
        let repo = Repo::new(kit.state(), "checkouts-no-method");
        let p = repo.places();
        let place = p.materialize(NAME, &rev(), &Settings::new()).unwrap();
        holds(&repo, &place, &rev());
        p.release(NAME).unwrap();
        assert!(!place.path.exists());
    })
}

/// A place holds its candidate and nothing restored from another; one
/// released as passed saves nothing, so the next starts with no `target`.
/// The caches an earlier sluice saved go when a place is made, and nothing
/// else of sluice's beside them (`a-place-holds-exactly-its-revision`).
#[test]
fn a_checkout_starts_with_nothing_but_its_revision() {
    crate::in_kit(|kit, _| {
        let repo = Repo::new(kit.state(), "checkouts-no-cache");
        let p = repo.places();
        let root = repo.common.join("sluice");
        let saved = root.join(".caches/bucket/key/target/debug");
        std::fs::create_dir_all(&saved).unwrap();
        std::fs::write(saved.join("a"), "saved by an earlier sluice\n").unwrap();
        // `caches`, without the dot, may be a branch's records.
        std::fs::create_dir_all(root.join("caches")).unwrap();
        std::fs::write(root.join("caches/version"), "1\n").unwrap();

        let place = p.materialize(NAME, &rev(), &Settings::new()).unwrap();
        holds(&repo, &place, &rev());
        assert!(!root.join(".caches").exists(), "the saved caches are gone");
        assert!(root.join("caches/version").exists());
        // Built, as a check would.
        std::fs::create_dir_all(place.path.join("target/debug")).unwrap();
        std::fs::write(place.path.join("target/debug/a"), "built\n").unwrap();
        p.release(NAME).unwrap();
        left_behind(&repo, &place);

        let next = p.materialize(NAME, &rev(), &Settings::new()).unwrap();
        holds(&repo, &next, &rev());
        assert!(!next.path.join("target").exists());
        assert!(!root.join(".caches").exists());
        p.release(NAME).unwrap();
    })
}

/// With nothing under the scratch root, unnamed scratch is looked for with
/// no place's record read: records that could not be listed fail nothing.
#[test]
fn an_empty_scratch_root_reads_no_record() {
    crate::in_kit(|kit, _| {
        let repo = Repo::new(kit.state(), "checkouts-empty-tmp");
        let p = repo.places();
        let root = repo.common.join("sluice");
        std::fs::create_dir_all(&root).unwrap();
        // A file where the records' directory is: a read of it fails.
        std::fs::write(root.join(".places"), "not a directory\n").unwrap();
        assert!(p.remove_unnamed_scratch().unwrap().is_empty());
        p.make_scratch(&repository_dir(&repo).join("0123456789"))
            .unwrap();
        assert!(p.remove_unnamed_scratch().is_err(), "a record read");
    })
}

fn preview_name(rev: &Rev) -> String {
    format!("preview/{}", &rev.as_str()[..12])
}

fn addresses(pairs: &[(&str, &str)]) -> BTreeMap<String, String> {
    pairs
        .iter()
        .map(|(k, v)| (k.to_string(), v.to_string()))
        .collect()
}

/// A preview of `rev` in `p`, holding a `web` port.
fn ported_preview(p: &Places, rev: &Rev) -> (String, Place) {
    let name = preview_name(rev);
    let (place, _) = p
        .preview(
            &name,
            rev,
            "main",
            None,
            None,
            &ported(&["web"], &ports(1).to_string()),
            &BTreeMap::new(),
            "now",
        )
        .unwrap();
    (name, place)
}

/// A preview is made at its revision with its ports and a name for each, kept
/// apart in `.previews/` where no session's or candidate's reader looks,
/// given back as it is when asked again, and released with its checkout, its
/// scratch directory and its ports; a second release is nothing.
#[test]
fn a_preview_is_made_kept_apart_and_released() {
    crate::in_kit(|kit, _| {
        let repo = Repo::new(kit.state(), "checkouts-preview");
        let p = repo.places();
        let from = ports(6);
        let settings = ported(&["web", "api"], &from.to_string());
        let name = preview_name(&rev());
        let urls = addresses(&[
            ("web", "https://{name.web}.localhost"),
            ("api", "http://localhost:{port.api}/docs"),
        ]);

        let (place, preview) = p
            .preview(
                &name,
                &rev(),
                "bolt/x",
                None,
                None,
                &settings,
                &urls,
                "2026-10-14T09:00:00Z",
            )
            .unwrap();
        holds(&repo, &place, &rev());
        let flat = format!("{}.json", name.replace('/', "%2F"));
        let record = repo.common.join("sluice/.previews").join(&flat);
        assert!(record.exists(), "{}", record.display());
        assert!(place.path.starts_with(repo.common.join("sluice/.previews")));
        assert_eq!(preview.revision, rev());
        assert_eq!(preview.branch, "bolt/x");
        let web = &preview.names["SLUICE_NAME_WEB"];
        // `<port>-<rev>--<branch>--<repository>`, the repository named by
        // the directory holding `.git`.
        assert!(
            web.starts_with(&format!("web-{}--bolt-x--", rev().short())),
            "{web}"
        );
        assert!(web.ends_with("checkouts-preview"), "{web}");
        assert_eq!(place.env["SLUICE_NAME_WEB"], *web);
        assert_eq!(place.env["SLUICE_BRANCH"], "bolt/x");
        assert_eq!(place.env["SLUICE_REVISION"], rev().as_str());
        assert_eq!(Some(&place.env["SLUICE_PREVIEW"]), preview.id.as_ref());
        assert_eq!(preview.addresses["web"], format!("https://{web}.localhost"));
        assert_eq!(
            preview.addresses["api"],
            format!("http://localhost:{}/docs", place.env["SLUICE_PORT_API"])
        );
        assert!(p.session_places().unwrap().is_empty());
        assert!(!repo.common.join("sluice/.places").join(&flat).exists());

        // Asked again: the same preview, whatever the settings now say.
        let (again, listed) = p
            .preview(
                &name,
                &rev(),
                "main",
                None,
                None,
                &ported(&["web"], &from.to_string()),
                &BTreeMap::new(),
                "later",
            )
            .unwrap();
        assert_eq!(again.path, place.path);
        assert_eq!(listed.names, preview.names);
        assert_eq!(listed.ports, preview.ports);
        assert_eq!(p.previews().unwrap(), vec![listed]);

        // A candidate's place and a session's worktree beside it share nothing.
        let cand = p.materialize(NAME, &rev(), &settings).unwrap();
        let session = repo.session("a");
        let adopted = p
            .adopt(session.to_str().unwrap(), "bolt/x", &settings, "now")
            .unwrap();
        for other in [&cand, &adopted] {
            for k in ["SLUICE_PORT_WEB", "SLUICE_PORT_API"] {
                assert!(
                    !place.env.values().any(|v| *v == other.env[k]),
                    "{k} shared"
                );
            }
        }
        p.release(NAME).unwrap();
        p.release(&adopted.name).unwrap();

        assert!(p.release_preview(&name, PreviewEnd::Released, 3).unwrap());
        left_behind(&repo, &place);
        assert!(!record.exists());
        assert!(p.previews().unwrap().is_empty());
        assert!(!p.release_preview(&name, PreviewEnd::Released, 3).unwrap());
        assert!(repo.held().is_empty(), "a port is still held");
    })
}

/// A preview's record, as the places profile keeps it.
fn preview_record(repo: &Repo, name: &str) -> serde_json::Value {
    let flat = format!("{}.json", name.replace('/', "%2F"));
    let path = repo.common.join("sluice/.previews").join(flat);
    serde_json::from_slice(&std::fs::read(path).unwrap()).unwrap()
}

/// Whether `id` is a UUID of version 4, hyphenated and in lower case.
fn is_uuid_v4(id: &str) -> bool {
    regex::Regex::new("^[0-9a-f]{8}-[0-9a-f]{4}-4[0-9a-f]{3}-[89ab][0-9a-f]{3}-[0-9a-f]{12}$")
        .unwrap()
        .is_match(id)
}

/// A preview's record keeps the drive its caller named and an id of its
/// own, a UUID of version 4, which no other preview's shares; a preview
/// whose caller named no drive keeps none.
#[test]
fn a_preview_keeps_its_drive_and_an_id() {
    crate::in_kit(|kit, _| {
        let repo = Repo::new(kit.state(), "checkouts-preview-drive");
        let p = repo.places();
        let settings = ported(&["web"], &ports(2).to_string());
        let name = preview_name(&rev());
        let (_, preview) = p
            .preview(
                &name,
                &rev(),
                "main",
                Some("d1"),
                None,
                &settings,
                &BTreeMap::new(),
                "now",
            )
            .unwrap();
        assert_eq!(preview.drive.as_deref(), Some("d1"));
        let id = preview.id.clone().expect("a preview has an id");
        assert!(is_uuid_v4(&id), "{id}");
        assert_eq!(preview.up, None);
        let record = preview_record(&repo, &name);
        assert_eq!(record["drive"], "d1");
        assert_eq!(record["id"], id.as_str());
        assert!(record.get("up").is_none(), "{record}");

        let other = Rev::new("d00d000000000000000000000000000000000000");
        let other_name = preview_name(&other);
        let (_, second) = p
            .preview(
                &other_name,
                &other,
                "main",
                None,
                None,
                &settings,
                &BTreeMap::new(),
                "now",
            )
            .unwrap();
        assert_eq!(second.drive, None);
        assert!(preview_record(&repo, &other_name).get("drive").is_none());
        let second_id = second.id.expect("a preview has an id");
        assert!(is_uuid_v4(&second_id), "{second_id}");
        assert_ne!(second_id, id);
        p.release_preview(&name, PreviewEnd::Released, 3).unwrap();
        p.release_preview(&other_name, PreviewEnd::Released, 3)
            .unwrap();
    })
}

/// A preview asked again, with another drive, is given back with the drive
/// and the id it was made with.
#[test]
fn a_preview_asked_again_keeps_its_first_drive() {
    crate::in_kit(|kit, _| {
        let repo = Repo::new(kit.state(), "checkouts-preview-drive-again");
        let p = repo.places();
        let settings = ported(&["web"], &ports(1).to_string());
        let name = preview_name(&rev());
        let (_, first) = p
            .preview(
                &name,
                &rev(),
                "main",
                Some("d1"),
                None,
                &settings,
                &BTreeMap::new(),
                "now",
            )
            .unwrap();
        let (_, again) = p
            .preview(
                &name,
                &rev(),
                "main",
                Some("d2"),
                None,
                &settings,
                &BTreeMap::new(),
                "later",
            )
            .unwrap();
        assert_eq!(again.drive.as_deref(), Some("d1"));
        assert_eq!(again.id, first.id);
        assert_eq!(preview_record(&repo, &name)["drive"], "d1");
        p.release_preview(&name, PreviewEnd::Released, 3).unwrap();
    })
}

/// A preview is recorded up once: the first `preview_up` keeps its time
/// and a second keeps nothing; a name that is no preview's is an error.
#[test]
fn a_preview_is_recorded_up_once() {
    crate::in_kit(|kit, _| {
        let repo = Repo::new(kit.state(), "checkouts-preview-up");
        let p = repo.places();
        let (name, _) = ported_preview(&p, &rev());
        assert!(p.preview_up(&name, "2026-11-30T09:26:48Z").unwrap());
        assert!(!p.preview_up(&name, "2026-11-30T09:30:00Z").unwrap());
        let listed = p.previews().unwrap();
        assert_eq!(listed[0].up.as_deref(), Some("2026-11-30T09:26:48Z"));
        assert_eq!(preview_record(&repo, &name)["up"], "2026-11-30T09:26:48Z");
        let e = p
            .preview_up("preview/d00d00000000", "2026-11-30T09:26:48Z")
            .unwrap_err();
        assert!(
            format!("{e:#}").contains("no preview preview/d00d00000000"),
            "{e:#}"
        );
        p.release_preview(&name, PreviewEnd::Released, 3).unwrap();
    })
}

/// A preview's record that an earlier sluice wrote, with no drive, id or
/// up, reads with none of them, and its up is kept all the same.
#[test]
fn an_earlier_preview_record_reads_with_no_id() {
    crate::in_kit(|kit, _| {
        let repo = Repo::new(kit.state(), "checkouts-preview-earlier");
        let p = repo.places();
        let name = preview_name(&rev());
        p.preview(
            &name,
            &rev(),
            "main",
            Some("d1"),
            None,
            &ported(&["web"], &ports(1).to_string()),
            &BTreeMap::new(),
            "now",
        )
        .unwrap();
        let mut earlier = preview_record(&repo, &name);
        let fields = earlier.as_object_mut().unwrap();
        fields.remove("drive");
        fields.remove("id");
        let flat = format!("{}.json", name.replace('/', "%2F"));
        std::fs::write(
            repo.common.join("sluice/.previews").join(flat),
            earlier.to_string(),
        )
        .unwrap();
        let listed = p.previews().unwrap();
        assert_eq!(
            (&listed[0].drive, &listed[0].id, &listed[0].up),
            (&None, &None, &None)
        );
        assert!(p.preview_up(&name, "2026-11-30T09:26:48Z").unwrap());
        p.release_preview(&name, PreviewEnd::Released, 3).unwrap();
    })
}

/// A preview made for the cloud's ask keeps the ask's id in place of one
/// it makes, and the ask's lease; asked again by a caller, it is given back
/// with both; a caller's preview keeps no lease.
#[test]
fn a_preview_for_an_ask_keeps_its_id_and_lease() {
    crate::in_kit(|kit, _| {
        let repo = Repo::new(kit.state(), "checkouts-preview-asked");
        let p = repo.places();
        let settings = ported(&["web"], &ports(2).to_string());
        let name = preview_name(&rev());
        let asked = Asked {
            preview: "7c9e6679-7425-40de-944b-e07fc1f90ae7".into(),
            lease: "2026-12-08T12:00:00Z".into(),
        };
        let (_, preview) = p
            .preview(
                &name,
                &rev(),
                "main",
                Some("d1"),
                Some(&asked),
                &settings,
                &BTreeMap::new(),
                "now",
            )
            .unwrap();
        assert_eq!(preview.id.as_deref(), Some(asked.preview.as_str()));
        assert_eq!(preview.lease.as_deref(), Some("2026-12-08T12:00:00Z"));
        let record = preview_record(&repo, &name);
        assert_eq!(record["id"], asked.preview.as_str());
        assert_eq!(record["lease"], "2026-12-08T12:00:00Z");
        let (_, again) = p
            .preview(
                &name,
                &rev(),
                "main",
                None,
                None,
                &settings,
                &BTreeMap::new(),
                "later",
            )
            .unwrap();
        assert_eq!(
            (again.id, again.lease),
            (preview.id.clone(), preview.lease.clone())
        );
        assert_eq!(p.previews().unwrap()[0].lease, preview.lease);

        let other = Rev::new("d00d000000000000000000000000000000000000");
        let other_name = preview_name(&other);
        let (_, callers) = p
            .preview(
                &other_name,
                &other,
                "main",
                None,
                None,
                &settings,
                &BTreeMap::new(),
                "now",
            )
            .unwrap();
        assert_eq!(callers.lease, None);
        assert!(preview_record(&repo, &other_name).get("lease").is_none());
        p.release_preview(&name, PreviewEnd::Released, 3).unwrap();
        p.release_preview(&other_name, PreviewEnd::Released, 3)
            .unwrap();
    })
}

/// A preview's record that an earlier sluice wrote, with no lease, reads
/// with none.
#[test]
fn an_earlier_preview_record_reads_with_no_lease() {
    crate::in_kit(|kit, _| {
        let repo = Repo::new(kit.state(), "checkouts-preview-earlier-lease");
        let p = repo.places();
        let name = preview_name(&rev());
        let asked = Asked {
            preview: "7c9e6679-7425-40de-944b-e07fc1f90ae7".into(),
            lease: "2026-12-08T12:00:00Z".into(),
        };
        p.preview(
            &name,
            &rev(),
            "main",
            Some("d1"),
            Some(&asked),
            &ported(&["web"], &ports(1).to_string()),
            &BTreeMap::new(),
            "now",
        )
        .unwrap();
        let mut earlier = preview_record(&repo, &name);
        earlier.as_object_mut().unwrap().remove("lease");
        let flat = format!("{}.json", name.replace('/', "%2F"));
        std::fs::write(
            repo.common.join("sluice/.previews").join(flat),
            earlier.to_string(),
        )
        .unwrap();
        let listed = p.previews().unwrap();
        assert_eq!(listed[0].lease, None);
        assert_eq!(listed[0].id.as_deref(), Some(asked.preview.as_str()));
        p.release_preview(&name, PreviewEnd::Released, 3).unwrap();
    })
}

/// An address that names a port the policy does not list is refused before
/// anything is made.
#[test]
fn a_preview_naming_an_unlisted_port_is_refused() {
    crate::in_kit(|kit, _| {
        let repo = Repo::new(kit.state(), "checkouts-preview-refused");
        let p = repo.places();
        let name = preview_name(&rev());
        let e = p
            .preview(
                &name,
                &rev(),
                "main",
                None,
                None,
                &ported(&["web"], "41750"),
                &addresses(&[("api", "https://{name.api}.localhost")]),
                "now",
            )
            .unwrap_err();
        assert!(
            format!("{e:#}").contains("[preview] addresses api names {name.api}"),
            "{e:#}"
        );
        assert!(p.previews().unwrap().is_empty());
        assert!(!repo.common.join("sluice/.previews").exists());
        assert!(repo.held().is_empty());
        assert!(listed(&repo).is_empty());
    })
}

/// The end of a preview whose command printed `output` and failed.
fn failed(output: &str) -> PreviewEnd {
    PreviewEnd::CommandFailed {
        output: output.into(),
        words: None,
    }
}

/// A preview released because its command failed has its run's release
/// command run, and keeps its record, holding nothing, with what the
/// command printed, until it is released again.
#[test]
fn a_failed_preview_is_kept_holding_nothing() {
    crate::in_kit(|kit, _| {
        let repo = Repo::new(kit.state(), "checkouts-preview-failed");
        let p = repo.places();
        let (name, place) = ported_preview(&p, &rev());
        p.preview_run(&name, &sluice_seams::RunHandle(name.clone()))
            .unwrap();

        assert!(p.release_preview(&name, failed("broken\n"), 3).unwrap());
        assert_eq!(repo.runs.of(&name), ["release_keeping", "remove"]);
        left_behind(&repo, &place);
        let kept = p.previews().unwrap();
        assert_eq!(kept.len(), 1);
        assert_eq!(kept[0].failed.as_deref(), Some("broken\n"));
        assert!(kept[0].ports.is_empty() && kept[0].run.is_none() && !kept[0].gone);
        assert!(repo.held().is_empty());
        assert!(p.release_preview(&name, PreviewEnd::Released, 3).unwrap());
        assert!(p.previews().unwrap().is_empty());
    })
}

/// The end of a preview is noted on its record before it is let go, where a
/// host process that starts afterwards reads it. Its record then waits among
/// the ended, whatever let it go, until it is forgotten, and is no preview
/// meanwhile; one whose command failed is kept beside that.
#[test]
fn a_noted_end_waits_until_it_is_forgotten() {
    type Lets = fn(&Places);
    let ways: [(PreviewEnd, Lets, usize); 4] = [
        (
            PreviewEnd::Released,
            |p| {
                let name = preview_name(&rev());
                p.release_preview(&name, PreviewEnd::Released, 0).unwrap();
            },
            0,
        ),
        (
            failed("broken"),
            |p| {
                let end = failed("broken");
                p.release_preview(&preview_name(&rev()), end, 0).unwrap();
            },
            1,
        ),
        (
            PreviewEnd::CleanupWaived,
            |p| p.free(&preview_name(&rev())).unwrap(),
            0,
        ),
        (
            PreviewEnd::CheckoutMissing,
            |p| drop(p.release_gone(&preview_name(&rev())).unwrap()),
            0,
        ),
    ];
    for (end, lets_go, kept) in ways {
        crate::in_kit(move |kit, _| {
            let repo = Repo::new(kit.state(), "checkouts-preview-ended");
            let p = repo.places();
            let (name, _) = ported_preview(&p, &rev());
            let run = sluice_seams::RunHandle(name.clone());
            p.preview_run(&name, &run).unwrap();
            p.note_end(&name, Some(end.clone())).unwrap();
            assert!(p.ended_previews().unwrap().is_empty());
            let p = repo.places();
            assert_eq!(p.previews().unwrap()[0].end, Some(end.clone()));

            lets_go(&p);
            let p = repo.places();
            assert_eq!(p.previews().unwrap().len(), kept);
            assert!(p.previews().unwrap().iter().all(|p| p.end.is_none()));
            let ended = p.ended_previews().unwrap();
            assert_eq!(ended.len(), 1);
            assert_eq!((&ended[0].end, &ended[0].run), (&Some(end), &Some(run)));
            assert!(!ended[0].names.is_empty());
            p.forget_ended(ended[0].id.as_ref().unwrap()).unwrap();
            assert!(p.ended_previews().unwrap().is_empty());
            assert_eq!(p.previews().unwrap().len(), kept);
        })
    }
}

/// A release that fails once its command and its containers have ended keeps
/// why the preview ends, for the next try, and is held once its tries are
/// spent; one whose command failed says so no more. A release that somebody
/// asks for lets a held one go on.
#[test]
fn a_noted_end_goes_only_where_the_release_itself_failed() {
    crate::in_kit(|kit, _| {
        let repo = Repo::new(kit.state(), "checkouts-preview-locked");
        let p = repo.places();
        let (name, place) = ported_preview(&p, &rev());
        let lock = |why: Option<&str>| {
            let mut list = repo.worktrees.list.locked();
            let entry = list.get_mut(&FakeWorktrees::key(&place.path)).unwrap();
            entry.locked = why.map(str::to_string);
        };
        let release = || p.release_preview(&name, PreviewEnd::Released, 1);
        let kept = || p.previews().unwrap().remove(0);

        p.note_end(&name, Some(PreviewEnd::Released)).unwrap();
        lock(Some("kept"));
        release().unwrap_err();
        assert_eq!(kept().end, Some(PreviewEnd::Released));
        assert!(!kept().release_failed.unwrap().stopped);
        release().unwrap_err();
        assert!(
            kept().release_failed.unwrap().stopped,
            "its tries are spent"
        );

        p.note_end(&name, Some(PreviewEnd::CleanupWaived)).unwrap();
        assert!(!kept().release_failed.unwrap().stopped);
        *repo.runs.failing.locked() = Some("exit status: 2".into());
        release().unwrap_err();
        assert_eq!(kept().end, None, "its release command failed");

        *repo.runs.failing.locked() = None;
        p.note_end(&name, Some(PreviewEnd::CleanupWaived)).unwrap();
        p.free(&name).unwrap_err();
        assert_eq!(kept().end, Some(PreviewEnd::CleanupWaived));
        lock(None);
        p.free(&name).unwrap();
        assert!(p.previews().unwrap().is_empty());
        let ended = p.ended_previews().unwrap();
        assert_eq!(ended[0].end, Some(PreviewEnd::CleanupWaived));
    })
}

/// A preview whose short revision would give a name another preview holds
/// is named by the longer revision.
#[test]
fn a_name_another_preview_holds_takes_the_longer_revision() {
    crate::in_kit(|kit, _| {
        let repo = Repo::new(kit.state(), "checkouts-preview-clash");
        let p = repo.places();
        let settings = ported(&["web"], &ports(1).to_string());
        let name = preview_name(&rev());
        let (_, first) = p
            .preview(
                &name,
                &rev(),
                "main",
                None,
                None,
                &settings,
                &BTreeMap::new(),
                "now",
            )
            .unwrap();
        let short = first.names["SLUICE_NAME_WEB"].clone();
        // Another revision's preview that took the same name.
        let dir = repo.common.join("sluice/.previews");
        let record = |n: &str| dir.join(format!("{}.json", n.replace('/', "%2F")));
        let mut other: serde_json::Value =
            serde_json::from_slice(&std::fs::read(record(&name)).unwrap()).unwrap();
        let rival = "f".repeat(40);
        other["revision"] = rival.clone().into();
        other["block"] = serde_json::Value::Null;
        std::fs::write(
            record(&format!("preview/{}", &rival[..12])),
            other.to_string(),
        )
        .unwrap();
        p.release_preview(&name, PreviewEnd::Released, 3).unwrap();

        let (_, again) = p
            .preview(
                &name,
                &rev(),
                "main",
                None,
                None,
                &settings,
                &BTreeMap::new(),
                "now",
            )
            .unwrap();
        let long = &again.names["SLUICE_NAME_WEB"];
        assert_ne!(*long, short);
        assert!(
            long.starts_with(&format!("web-{}--", &rev().as_str()[..12])),
            "{long}"
        );
        p.release_preview(&name, PreviewEnd::Released, 3).unwrap();
        p.release_preview(
            &format!("preview/{}", &rival[..12]),
            PreviewEnd::Released,
            3,
        )
        .unwrap();
    })
}

/// A preview whose release command fails keeps its record with what failed,
/// held once tried more than the retries it was given; freed, its checkout
/// and record go with nothing run.
#[test]
fn a_failed_preview_release_is_held_once_its_retries_are_spent() {
    crate::in_kit(|kit, _| {
        let repo = Repo::new(kit.state(), "checkouts-preview-release-failed");
        let p = repo.places();
        let (name, place) = ported_preview(&p, &rev());
        *repo.runs.failing.locked() = Some("usage: scripts/preview up".into());

        p.release_preview(&name, PreviewEnd::Released, 1)
            .unwrap_err();
        let kept = p.previews().unwrap()[0].release_failed.clone().unwrap();
        assert!(
            kept.failed.contains("usage: scripts/preview up"),
            "{kept:?}"
        );
        assert_eq!((kept.tries, kept.stopped), (1, false));
        assert!(place.path.exists());
        p.release_preview(&name, PreviewEnd::Released, 1)
            .unwrap_err();
        let kept = p.previews().unwrap()[0].release_failed.clone().unwrap();
        assert_eq!((kept.tries, kept.stopped), (2, true));

        *repo.runs.failing.locked() = None;
        let tried = repo.runs.of(&name).len();
        p.free(&name).unwrap();
        assert_eq!(
            repo.runs.of(&name)[tried..],
            ["end_keeping", "discard"],
            "a release ran"
        );
        left_behind(&repo, &place);
        assert!(p.previews().unwrap().is_empty());
    })
}

/// What a preview's containers' end saw at each call: the place it was
/// handed, whether the checkout was there, how many ports were held, and
/// what had been asked of its runs.
type Seen = Arc<Mutex<Vec<(Place, bool, usize, Vec<String>)>>>;

/// The place profile of `repo`, ending a preview's containers by noting what
/// each end was handed, refusing while `refusing` counts down; which
/// containers an end removes is the check profile's,
/// `src/profiles/checks/profile_tests.rs`'s.
fn ending(repo: &Repo) -> (Places, Seen, Arc<std::sync::atomic::AtomicUsize>) {
    let seen: Seen = Arc::default();
    let refusing = Arc::new(std::sync::atomic::AtomicUsize::new(0));
    let (noted, refused, held, runs) = (
        seen.clone(),
        refusing.clone(),
        repo.ports.path().join("held"),
        repo.runs.clone(),
    );
    let p = repo.places().with_containers(Box::new(move |place| {
        let count = std::fs::read_dir(&held).map_or(0, |d| d.count());
        noted.locked().push((
            place.clone(),
            place.path.exists(),
            count,
            runs.of(&place.name),
        ));
        if refused.load(std::sync::atomic::Ordering::SeqCst) > 0 {
            refused.fetch_sub(1, std::sync::atomic::Ordering::SeqCst);
            bail!("could not remove the containers: publishes: the engine refused");
        }
        Ok(())
    }));
    (p, seen, refusing)
}

/// A preview released at its caller's asking has its release command run,
/// then its containers ended while its checkout and its ports are still
/// held, the place handed as its command was given it; then its checkout
/// and ports go.
#[test]
fn a_released_preview_ends_its_containers_before_its_ports_go() {
    crate::in_kit(|kit, _| {
        let repo = Repo::new(kit.state(), "checkouts-preview-containers");
        let (p, seen, _) = ending(&repo);
        let (name, place) = ported_preview(&p, &rev());

        assert!(p.release_preview(&name, PreviewEnd::Released, 3).unwrap());
        assert_eq!(repo.runs.of(&name), ["release_keeping", "remove"]);
        let seen = seen.locked();
        assert_eq!(seen.len(), 1);
        let (handed, checkout, held, ran) = &seen[0];
        assert_eq!(handed, &place, "the place its command was given");
        assert_eq!(ran, &["release_keeping"], "its release command ran first");
        assert!(checkout, "its checkout went before its containers ended");
        assert_eq!(*held, 1, "its port went before its containers ended");
        left_behind(&repo, &place);
        assert!(repo.held().is_empty());
    })
}

/// A preview whose checkout was removed has its stored release run once
/// in its scratch directory, which fails there; its containers are ended
/// all the same, after that release and while its port is held; then it
/// is freed.
#[test]
fn a_gone_previews_containers_end_after_its_stored_release() {
    crate::in_kit(|kit, _| {
        let repo = Repo::new(kit.state(), "checkouts-preview-gone-containers");
        let (p, seen, _) = ending(&repo);
        let (name, place) = ported_preview(&p, &rev());
        *repo.runs.failing.locked() = Some("sh: infra/release.sh: No such file".into());

        std::fs::remove_dir_all(&place.path).unwrap();
        let gone = p.release_gone(&name).unwrap();
        assert!(gone.ran);
        let failed = gone.failed.expect("its release failed in the scratch");
        assert!(failed.contains("infra/release.sh"), "{failed}");
        assert_eq!(
            repo.runs.of(&name),
            ["release_gone", "end_keeping", "discard"]
        );
        let seen = seen.locked();
        assert_eq!(seen.len(), 1);
        assert_eq!(seen[0].0, place);
        assert_eq!(seen[0].2, 1, "its port went before its containers ended");
        assert_eq!(
            seen[0].3,
            ["release_gone", "end_keeping"],
            "after its release"
        );
        left_behind(&repo, &place);
        assert!(p.previews().unwrap().is_empty());
        assert!(repo.held().is_empty());
    })
}

/// A preview freed at its release's failure's acceptance runs nothing in
/// its name, its release command included, and has its containers ended
/// while its checkout and port are still held; then it is freed.
#[test]
fn an_accepted_previews_containers_end_with_nothing_run() {
    crate::in_kit(|kit, _| {
        let repo = Repo::new(kit.state(), "checkouts-preview-accepted");
        let (p, seen, _) = ending(&repo);
        let (name, place) = ported_preview(&p, &rev());

        p.free(&name).unwrap();
        assert_eq!(repo.runs.of(&name), ["end_keeping", "discard"]);
        let seen = seen.locked();
        assert_eq!(seen.len(), 1);
        assert_eq!(
            (&seen[0].0, seen[0].1, seen[0].2, &seen[0].3[..]),
            (&place, true, 1, &["end_keeping".to_string()][..])
        );
        left_behind(&repo, &place);
        assert!(p.previews().unwrap().is_empty());
        assert!(repo.held().is_empty());
    })
}

/// A container the engine will not remove keeps its preview whole. A
/// release fails, keeping the failure with one try, the checkout and the
/// port; with the checkout then removed, a gone release fails and lets
/// nothing go; once the engine removes it, the next gone release frees the
/// preview, its release command having run once in all.
#[test]
fn a_container_left_keeps_the_preview_and_its_ports() {
    crate::in_kit(|kit, _| {
        let repo = Repo::new(kit.state(), "checkouts-preview-container-left");
        let (p, _, refusing) = ending(&repo);
        let (name, place) = ported_preview(&p, &rev());
        let refused = "publishes: the engine refused";

        refusing.store(1, std::sync::atomic::Ordering::SeqCst);
        let e = format!(
            "{:#}",
            p.release_preview(&name, PreviewEnd::Released, 3)
                .unwrap_err()
        );
        assert!(e.contains("could not remove the containers"), "{e}");
        assert!(e.contains(refused), "{e}");
        let kept = p.previews().unwrap()[0].release_failed.clone().unwrap();
        assert!(kept.failed.contains(refused), "{kept:?}");
        assert_eq!((kept.tries, kept.stopped), (1, false));
        assert!(place.path.exists(), "its checkout stays");
        assert_eq!(repo.held().len(), 1, "its port stays held");

        std::fs::remove_dir_all(&place.path).unwrap();
        refusing.store(1, std::sync::atomic::Ordering::SeqCst);
        let e = format!("{:#}", p.release_gone(&name).unwrap_err());
        assert!(e.contains(refused), "{e}");
        let listed = p.previews().unwrap();
        assert_eq!(listed.len(), 1, "the preview stays listed");
        assert!(listed[0].gone);
        assert_eq!(repo.held().len(), 1, "its port stays held");
        assert!(place.tmp.exists(), "its scratch stays");

        let gone = p.release_gone(&name).unwrap();
        assert_eq!((gone.ran, gone.failed), (false, None));
        let of = repo.runs.of(&name);
        assert_eq!(
            of.iter().filter(|c| *c == "release_keeping").count()
                + of.iter().filter(|c| *c == "release_gone").count(),
            2,
            "{of:?}"
        );
        left_behind(&repo, &place);
        assert!(p.previews().unwrap().is_empty());
        assert!(repo.held().is_empty());
    })
}

/// A combination's checkout deleted by hand is gone, and freed with nothing
/// run in its name: its run removed, git no longer listing it, its scratch
/// directory and record gone and its port free.
#[test]
fn a_deleted_checkout_is_gone_and_freed_with_nothing_run() {
    crate::in_kit(|kit, _| {
        let repo = Repo::new(kit.state(), "checkouts-gone");
        let p = repo.places();
        let settings = ported(&["web"], &ports(1).to_string());
        let place = p.materialize(NAME, &rev(), &settings).unwrap();
        assert!(!p.gone(NAME).unwrap());
        assert!(!p.gone("sluice/try/bolt/x/99").unwrap(), "no record");

        std::fs::remove_dir_all(&place.path).unwrap();
        assert!(p.gone(NAME).unwrap());
        p.free(NAME).unwrap();
        assert_eq!(repo.runs.of(NAME), ["discard"], "a release ran");
        left_behind(&repo, &place);
        assert!(p.made().unwrap().is_empty());
        assert!(!p.gone(NAME).unwrap());

        let next = p
            .materialize("sluice/try/bolt/x/2", &rev(), &settings)
            .unwrap();
        assert_eq!(
            port(&next, "SLUICE_PORT_WEB"),
            port(&place, "SLUICE_PORT_WEB")
        );
        p.release("sluice/try/bolt/x/2").unwrap();
    })
}

/// A combination's checkout deleted by hand has the release its run stored
/// run once, from its scratch directory; then it is freed: git no longer
/// lists it, its scratch directory and record are gone and its port is free.
/// A second release of it runs nothing
/// (`a-place-whose-working-copy-is-gone-is-released-once-and-freed`).
#[test]
fn a_deleted_checkouts_stored_release_runs_once_from_its_scratch_directory() {
    crate::in_kit(|kit, _| {
        let repo = Repo::new(kit.state(), "checkouts-release-gone");
        let p = repo.places();
        let settings = ported(&["web"], &ports(1).to_string());
        let place = p.materialize(NAME, &rev(), &settings).unwrap();
        repo.runs.stored.locked().insert(NAME.into());

        std::fs::remove_dir_all(&place.path).unwrap();
        assert!(p.gone(NAME).unwrap());
        let gone = p.release_gone(NAME).unwrap();
        assert_eq!((gone.ran, gone.failed), (true, None));
        assert!(called(
            &repo,
            &format!("release_gone {NAME} {}", place.tmp.display())
        ));
        assert_eq!(repo.runs.of(NAME), ["release_gone", "discard"]);
        left_behind(&repo, &place);
        assert!(p.made().unwrap().is_empty());

        let again = p.release_gone(NAME).unwrap();
        assert_eq!((again.ran, again.failed), (false, None));
        assert_eq!(
            repo.runs
                .of(NAME)
                .iter()
                .filter(|c| *c == "release_gone")
                .count(),
            1
        );

        let next = p
            .materialize("sluice/try/bolt/x/2", &rev(), &settings)
            .unwrap();
        assert_eq!(
            port(&next, "SLUICE_PORT_WEB"),
            port(&place, "SLUICE_PORT_WEB")
        );
        p.release("sluice/try/bolt/x/2").unwrap();
    })
}

/// A gone checkout whose stored release fails is freed all the same, the
/// release's failure returned with what it said; one whose gone release was
/// noted started, as a free that stopped part way leaves it, runs nothing;
/// and one whose runs stored no release runs nothing.
#[test]
fn a_gone_checkout_is_freed_whatever_its_stored_release_did() {
    crate::in_kit(|kit, _| {
        let repo = Repo::new(kit.state(), "checkouts-release-gone-fails");
        let p = repo.places();
        let settings = ported(&["web"], &ports(1).to_string());
        let place = p.materialize(NAME, &rev(), &settings).unwrap();
        *repo.runs.failing.locked() = Some("exit status: 2: usage: scripts/preview up".into());
        std::fs::remove_dir_all(&place.path).unwrap();
        let gone = p.release_gone(NAME).unwrap();
        assert!(gone.ran);
        let failed = gone.failed.expect("its failure is returned");
        assert!(failed.contains("usage: scripts/preview up"), "{failed}");
        *repo.runs.failing.locked() = None;
        left_behind(&repo, &place);
        assert!(p.made().unwrap().is_empty());
        assert!(!p.gone(NAME).unwrap());
        let next_name = "sluice/try/bolt/x/2";
        let next = p.materialize(next_name, &rev(), &settings).unwrap();
        assert_eq!(
            port(&next, "SLUICE_PORT_WEB"),
            port(&place, "SLUICE_PORT_WEB"),
            "its port is free"
        );

        // Its gone release noted started before: nothing runs again.
        repo.runs.stored.locked().insert(next_name.into());
        std::fs::remove_dir_all(&next.path).unwrap();
        let file = "sluice%2Ftry%2Fbolt%2Fx%2F2.json";
        let mut made = repo.record(file);
        made["gone_release"] = "2026-10-23T09:00:00Z".into();
        std::fs::write(
            repo.common.join("sluice/.places").join(file),
            serde_json::to_vec(&made).unwrap(),
        )
        .unwrap();
        let gone = p.release_gone(next_name).unwrap();
        assert_eq!((gone.ran, gone.failed), (false, None));
        assert_eq!(repo.runs.of(next_name), ["discard"], "it ran again");
        left_behind(&repo, &next);

        // No run stored a release.
        let third = p
            .materialize("sluice/try/bolt/x/3", &rev(), &settings)
            .unwrap();
        std::fs::remove_dir_all(&third.path).unwrap();
        let gone = p.release_gone("sluice/try/bolt/x/3").unwrap();
        assert_eq!((gone.ran, gone.failed), (false, None));
        left_behind(&repo, &third);
        assert!(p.made().unwrap().is_empty());
    })
}

/// Gives `dir` back its mode when dropped, so a test that fails with it
/// read-only leaves nothing its scratch cannot remove.
struct Unlock(PathBuf, u32);

impl Drop for Unlock {
    fn drop(&mut self) {
        let _ = std::fs::set_permissions(
            &self.0,
            std::os::unix::fs::PermissionsExt::from_mode(self.1),
        );
    }
}

/// A directory in `dir` a check left read-only, holding a file.
fn read_only(dir: &Path) -> Unlock {
    let dir = dir.join("locked");
    std::fs::create_dir(&dir).unwrap();
    std::fs::write(dir.join("file"), "x").unwrap();
    std::fs::set_permissions(&dir, std::os::unix::fs::PermissionsExt::from_mode(0o555)).unwrap();
    Unlock(dir, 0o755)
}

/// A combination's checkout whose folder git no longer lists, holding a
/// directory a check left read-only, is released once from what sluice holds
/// and freed: the release its run stored runs once, or nothing where it ran
/// already, as on deneb, and sluice removes what is left of the folder, its
/// scratch, its record and its ports going with it. The operator's
/// acceptance frees one the same way, with nothing run
/// (`a-place-whose-working-copy-is-gone-is-released-once-and-freed`).
#[test]
fn a_checkout_git_no_longer_lists_is_freed() {
    crate::in_kit(|kit, _| {
        let repo = Repo::new(kit.state(), "checkouts-unlisted-freed");
        let p = repo.places();
        let settings = ported(&["web"], &ports(1).to_string());
        let freed = |name: &str, place: &Place| {
            left_behind(&repo, place);
            assert!(p.made().unwrap().is_empty());
            assert!(!p.gone(name).unwrap());
        };

        // Released once: its stored release runs, and what is left goes.
        let first = p.materialize(NAME, &rev(), &settings).unwrap();
        repo.runs.stored.locked().insert(NAME.into());
        let _unlock = read_only(&first.path);
        repo.worktrees.forget(&first.path);
        assert!(p.gone(NAME).unwrap());
        let gone = p.release_gone(NAME).unwrap();
        assert_eq!((gone.ran, gone.failed), (true, None));
        freed(NAME, &first);

        // The incident: its release ran as its run was removed, before git
        // stopped part way; nothing runs again.
        let second_name = "sluice/try/bolt/x/2";
        let second = p.materialize(second_name, &rev(), &settings).unwrap();
        assert_eq!(
            port(&second, "SLUICE_PORT_WEB"),
            port(&first, "SLUICE_PORT_WEB"),
            "its port is free"
        );
        let _unlock = read_only(&second.path);
        repo.worktrees.forget(&second.path);
        let gone = p.release_gone(second_name).unwrap();
        assert_eq!((gone.ran, gone.failed), (false, None));
        freed(second_name, &second);

        // The operator's acceptance: nothing runs, and what is left goes.
        let third_name = "sluice/try/bolt/x/3";
        let third = p.materialize(third_name, &rev(), &settings).unwrap();
        let _unlock = read_only(&third.path);
        repo.worktrees.forget(&third.path);
        p.free(third_name).unwrap();
        assert_eq!(repo.runs.of(third_name), ["discard"], "a release ran");
        freed(third_name, &third);
    })
}

/// A place's scratch holding a directory a check left read-only, as bun's
/// install cache leaves each package it keeps, is removed however the place
/// goes: a session's release, the acceptance of its failure, and a
/// combination's release (deneb, 2026-12-05: a worktree's release failed
/// 589 times with `Permission denied (os error 13)`, `--accept-failure`
/// with it, until the scratch was made writable by hand).
#[test]
fn a_scratch_holding_a_read_only_directory_is_removed() {
    crate::in_kit(|kit, _| {
        let repo = Repo::new(kit.state(), "checkouts-scratch-read-only");
        let p = repo.places();

        // A session's release.
        let released = adopted(&p, &repo.session("a")).unwrap();
        let _unlock = read_only(&released.tmp);
        p.release(&released.name).unwrap();
        assert!(!released.tmp.exists(), "{}", released.tmp.display());
        assert!(p.session_places().unwrap().is_empty());

        // Its failure accepted: nothing runs, and the scratch goes.
        let freed = adopted(&p, &repo.session("b")).unwrap();
        let _unlock = read_only(&freed.tmp);
        p.free(&freed.name).unwrap();
        assert!(!freed.tmp.exists(), "{}", freed.tmp.display());
        assert!(p.session_places().unwrap().is_empty());

        // A combination's release.
        let made = p.materialize(NAME, &rev(), &Settings::new()).unwrap();
        let _unlock = read_only(&made.tmp);
        p.release(NAME).unwrap();
        left_behind(&repo, &made);
        assert!(p.made().unwrap().is_empty());
    })
}

/// A scratch sluice still cannot remove, its own entry refused, fails the
/// session's release naming the path that refused it, and the place is held
/// with it; once the path can go, a release removes the scratch.
#[test]
fn a_scratch_that_cannot_be_removed_is_named() {
    crate::in_kit(|kit, _| {
        if nix::unistd::geteuid().is_root() {
            eprintln!("skipped: as root, no directory refuses a removal in it");
            return;
        }
        let repo = Repo::new(kit.state(), "checkouts-scratch-refused");
        let p = repo.places();
        let place = adopted(&p, &repo.session("a")).unwrap();
        let _unlock = read_only(&place.tmp);
        let holder = repository_dir(&repo);
        let _closed = Unlock(holder.clone(), 0o700);
        std::fs::set_permissions(&holder, std::os::unix::fs::PermissionsExt::from_mode(0o500))
            .unwrap();

        let said = format!("{:#}", p.release(&place.name).unwrap_err());
        let refused = format!("removing {}: ", place.tmp.display());
        assert!(said.contains(&refused), "{said}");
        let held = p.session_places().unwrap();
        assert_eq!(held.len(), 1);
        let failure = held[0].release_failed.clone().expect("what failed is kept");
        assert!(failure.failed.contains(&refused), "{failure:?}");

        std::fs::set_permissions(&holder, std::os::unix::fs::PermissionsExt::from_mode(0o700))
            .unwrap();
        p.release(&place.name).unwrap();
        assert!(!place.tmp.exists(), "{}", place.tmp.display());
        assert!(p.session_places().unwrap().is_empty());
    })
}

/// Where a candidate's or a session's place's record is.
fn record_path(repo: &Repo, name: &str) -> PathBuf {
    repo.common.join(format!(
        "sluice/.places/{}.json",
        crate::runs::flat_name(name)
    ))
}

/// A place's record, as it is written.
fn record_of(repo: &Repo, name: &str) -> serde_json::Value {
    serde_json::from_slice(&std::fs::read(record_path(repo, name)).unwrap()).unwrap()
}

/// The repository's directory under the one standing for the user's.
fn repository_dir(repo: &Repo) -> PathBuf {
    repo.user_dir()
        .join(crate::profiles::places::repository_key(&repo.common))
}

/// Whether `path` is the repository's directory under the user's and 10
/// hex digits.
fn short_scratch(repo: &Repo, path: &std::path::Path) -> bool {
    let name = path.file_name().unwrap().to_string_lossy();
    path.parent() == Some(&repository_dir(repo))
        && name.len() == 10
        && name.chars().all(|c| matches!(c, '0'..='9' | 'a'..='f'))
}

/// Whether `dir` is a directory of this user's own, closed to everyone
/// else.
fn users_own(dir: &std::path::Path) -> bool {
    use std::os::unix::fs::{MetadataExt as _, PermissionsExt as _};
    let meta = std::fs::symlink_metadata(dir).unwrap();
    meta.is_dir()
        && meta.uid() == nix::unistd::geteuid().as_raw()
        && meta.permissions().mode() & 0o777 == 0o700
}

/// A session's place adopted for the worktree `worktree`'s run.
fn adopted(p: &Places, worktree: &std::path::Path) -> anyhow::Result<Place> {
    p.adopt(
        worktree.to_str().unwrap(),
        "bolt/x",
        &Settings::new(),
        "2026-11-03T09:00:00Z",
    )
}

/// A worktree's checkout made for its first run, with neither the user's
/// scratch directory nor the repository's there, makes both, the user's own
/// and closed to everyone else, and its scratch is under them
/// (`a-places-scratch-has-a-short-path-that-its-record-names`).
#[test]
fn the_users_scratch_directory_is_made_its_own() {
    crate::in_kit(|kit, _| {
        let repo = Repo::new(kit.state(), "checkouts-scratch-made");
        let p = repo.places();
        assert!(!repo.user_dir().exists());
        let place = adopted(&p, &repo.session("a")).unwrap();
        for dir in [repo.user_dir(), repository_dir(&repo)] {
            assert!(users_own(&dir), "{}", dir.display());
        }
        assert!(short_scratch(&repo, &place.tmp), "{}", place.tmp.display());
        assert!(place.tmp.is_dir());
        p.release(&place.name).unwrap();
    })
}

/// Where the user's scratch directory is a link, or a directory others may
/// enter, no checkout is made under it, the error names it and says what is
/// wrong, and it is as it was, its mode included
/// (`a-places-scratch-has-a-short-path-that-its-record-names`).
#[test]
fn a_scratch_directory_not_the_users_own_is_refused() {
    crate::in_kit(|kit, _| {
        use std::os::unix::fs::PermissionsExt as _;
        let repo = Repo::new(kit.state(), "checkouts-scratch-refused");
        let p = repo.places();
        let session = repo.session("a");
        let user = repo.user_dir();
        let elsewhere = user.with_file_name("elsewhere");
        std::fs::create_dir(&elsewhere).unwrap();

        std::os::unix::fs::symlink(&elsewhere, &user).unwrap();
        let e = format!("{:#}", adopted(&p, &session).unwrap_err());
        assert!(
            e.contains(&format!(
                "{} is not a directory of this user's own, closed to everyone else: is a link",
                user.display()
            )),
            "{e}"
        );
        assert_eq!(std::fs::read_link(&user).unwrap(), elsewhere);
        assert_eq!(std::fs::read_dir(&elsewhere).unwrap().count(), 0);
        let name = adopted_name(&session);
        p.release(&name).unwrap();
        std::fs::remove_file(&user).unwrap();

        std::fs::create_dir(&user).unwrap();
        std::fs::set_permissions(&user, std::fs::Permissions::from_mode(0o755)).unwrap();
        let e = format!("{:#}", adopted(&p, &session).unwrap_err());
        assert!(
            e.contains(&format!(
                "{} is not a directory of this user's own, closed to everyone else: may be entered by others",
                user.display()
            )),
            "{e}"
        );
        let mode = std::fs::metadata(&user).unwrap().permissions().mode();
        assert_eq!(mode & 0o777, 0o755);
        assert_eq!(std::fs::read_dir(&user).unwrap().count(), 0);
        p.release(&name).unwrap();
    })
}

/// The name of the session's place of the worktree `worktree`.
fn adopted_name(worktree: &std::path::Path) -> String {
    format!(
        "session/{}",
        std::fs::canonicalize(worktree).unwrap().display()
    )
}

/// A worktree's scratch, the repository's directory and the user's, removed
/// between two runs as a restart or the system's cleaning removes them, are
/// made again, the scratch at the path its record names and both directories
/// the user's own (`a-places-scratch-has-a-short-path-that-its-record-names`).
#[test]
fn a_scratch_the_system_emptied_is_made_again() {
    crate::in_kit(|kit, _| {
        let repo = Repo::new(kit.state(), "checkouts-scratch-emptied");
        let p = repo.places();
        let session = repo.session("a");
        let first = adopted(&p, &session).unwrap();
        std::fs::remove_dir_all(repo.user_dir()).unwrap();

        let second = adopted(&p, &session).unwrap();
        assert_eq!(second.tmp, first.tmp);
        assert!(second.tmp.is_dir());
        for dir in [repo.user_dir(), repository_dir(&repo)] {
            assert!(users_own(&dir), "{}", dir.display());
        }
        p.release(&second.name).unwrap();
    })
}

/// Two repositories' checkouts of one name, under one user's directory, are
/// given scratch paths of the same length that differ in the repository's 10
/// hex digits alone
/// (`a-places-scratch-has-a-short-path-that-its-record-names`).
#[test]
fn two_repositories_keep_their_scratch_apart() {
    crate::in_kit(|kit, _| {
        let one = Repo::new(kit.state(), "checkouts-scratch-one");
        let two = Repo::new(kit.state(), "checkouts-scratch-two");
        let user = one.user_dir();
        let a = one.places().with_scratch_root(user.clone());
        let b = two.places().with_scratch_root(user.clone());
        let at_a = a.materialize(NAME, &rev(), &Settings::new()).unwrap();
        let at_b = b.materialize(NAME, &rev(), &Settings::new()).unwrap();
        assert_eq!(at_a.tmp.as_os_str().len(), at_b.tmp.as_os_str().len());
        assert_ne!(at_a.tmp, at_b.tmp);
        assert_eq!(at_a.tmp.file_name(), at_b.tmp.file_name());
        let (ka, kb) = (at_a.tmp.parent().unwrap(), at_b.tmp.parent().unwrap());
        assert_eq!(ka.parent(), Some(user.as_path()));
        assert_eq!(kb.parent(), Some(user.as_path()));
        assert_ne!(ka.file_name(), kb.file_name());
        a.release(NAME).unwrap();
        b.release(NAME).unwrap();
    })
}

/// A candidate's checkout's record names its scratch, under the
/// repository's directory in the user's and 10 hex digits long, and its
/// checks are given that directory; its release removes the directory and
/// the record (`a-places-scratch-has-a-short-path-that-its-record-names`).
#[test]
fn a_place_names_its_scratch_on_its_record() {
    crate::in_kit(|kit, _| {
        let repo = Repo::new(kit.state(), "checkouts-scratch-record");
        let p = repo.places();
        let place = p.materialize(NAME, &rev(), &Settings::new()).unwrap();
        let named = PathBuf::from(record_of(&repo, NAME)["scratch"].as_str().unwrap());
        assert!(short_scratch(&repo, &named), "{}", named.display());
        assert_eq!(place.tmp, named);
        assert!(place.tmp.is_dir());

        p.release(NAME).unwrap();
        assert!(!place.tmp.exists(), "{} left", place.tmp.display());
        assert!(!record_path(&repo, NAME).exists());
    })
}

/// A worktree is given one scratch on every run, under the repository's
/// directory in the user's, of the same length as another worktree's and not
/// the same, holding nothing of the worktree's path
/// (`a-places-scratch-has-a-short-path-that-its-record-names`).
#[test]
fn a_worktree_keeps_one_short_scratch() {
    crate::in_kit(|kit, _| {
        let repo = Repo::new(kit.state(), "checkouts-scratch-keep");
        let p = repo.places();
        let session = repo.session("a");
        let other = repo.session("other-with-a-longer-name");
        let adopt = |w: &PathBuf| {
            p.adopt(
                w.to_str().unwrap(),
                "bolt/x",
                &Settings::new(),
                "2026-10-27T09:00:00Z",
            )
            .unwrap()
        };
        let (a, b) = (adopt(&session), adopt(&other));
        assert_eq!(adopt(&session).tmp, a.tmp);
        assert_eq!(adopt(&other).tmp, b.tmp);
        assert_ne!(a.tmp, b.tmp);
        for (place, worktree) in [(&a, &session), (&b, &other)] {
            assert!(short_scratch(&repo, &place.tmp), "{}", place.tmp.display());
            let tmp = place.tmp.to_string_lossy();
            let worktree = std::fs::canonicalize(worktree).unwrap();
            assert!(!tmp.contains(worktree.to_str().unwrap()), "{tmp}");
            let own = worktree.file_name().unwrap().to_string_lossy();
            assert!(!tmp.contains(own.as_ref()), "{tmp}");
        }
        p.release(&a.name).unwrap();
        p.release(&b.name).unwrap();
    })
}

/// What `run` warned of, each warning's words, beside what it returned.
fn warnings<T>(run: impl FnOnce() -> T) -> (T, Vec<String>) {
    use tracing_subscriber::layer::SubscriberExt as _;
    #[derive(Clone, Default)]
    struct Warned(std::sync::Arc<std::sync::Mutex<Vec<String>>>);
    struct Words(String);
    impl tracing::field::Visit for Words {
        fn record_debug(&mut self, field: &tracing::field::Field, value: &dyn std::fmt::Debug) {
            if field.name() == "message" {
                self.0 = format!("{value:?}");
            }
        }
    }
    impl<S: tracing::Subscriber> tracing_subscriber::Layer<S> for Warned {
        fn on_event(
            &self,
            event: &tracing::Event<'_>,
            _: tracing_subscriber::layer::Context<'_, S>,
        ) {
            if *event.metadata().level() == tracing::Level::WARN {
                let mut words = Words(String::new());
                event.record(&mut words);
                self.0.lock().unwrap().push(words.0);
            }
        }
    }
    let warned = Warned::default();
    let subscriber = tracing_subscriber::registry().with(warned.clone());
    let out = tracing::subscriber::with_default(subscriber, run);
    let seen = warned.0.lock().unwrap().clone();
    (out, seen)
}

/// `dir` made as sluice makes the user's scratch directory, the user's
/// own and closed to everyone else.
fn make_users(dir: &std::path::Path) {
    use std::os::unix::fs::DirBuilderExt as _;
    std::fs::DirBuilder::new().mode(0o700).create(dir).unwrap();
}

/// Of the repository's directory under the user's, only what no record
/// names is removed, a directory a check left read-only in it with it, a
/// held worktree's checkout's scratch left as it was; the repository's
/// `sluice/.tmp/` is swept no more.
#[test]
fn scratch_no_record_names_is_removed() {
    crate::in_kit(|kit, _| {
        let repo = Repo::new(kit.state(), "checkouts-scratch-sweep");
        let p = repo.places();
        let held = adopted(&p, &repo.session("a")).unwrap();
        std::fs::write(held.tmp.join("socket"), "").unwrap();
        let users_stray = repository_dir(&repo).join("abcdef0123");
        std::fs::create_dir_all(users_stray.join("deep")).unwrap();
        let _unlock = read_only(&users_stray.join("deep"));
        let in_repository = repo.common.join("sluice/.tmp/0123abcdef");
        std::fs::create_dir_all(in_repository.join("deep")).unwrap();

        assert_eq!(
            p.remove_unnamed_scratch().unwrap(),
            vec![users_stray.clone()]
        );
        assert!(!users_stray.exists());
        assert!(
            held.tmp.join("socket").exists(),
            "a held scratch was removed"
        );
        assert!(in_repository.is_dir(), "sluice/.tmp/ was swept");
        assert_eq!(p.remove_unnamed_scratch().unwrap(), Vec::<PathBuf>::new());
        p.release(&held.name).unwrap();
    })
}

/// A checkout's record that exists and cannot be read names its scratch
/// still: the scratch of the place its file name reads back as is kept,
/// while a directory no record names is removed, and the record is warned
/// of by its path; and while such a record's file name was cut short, so
/// that it names no place, no scratch directory is removed. The sweep
/// succeeds both times.
#[test]
fn an_unreadable_record_keeps_its_scratch() {
    crate::in_kit(|kit, _| {
        let repo = Repo::new(kit.state(), "checkouts-scratch-unreadable");
        let p = repo.places();
        let held = p.materialize(NAME, &rev(), &Settings::new()).unwrap();
        std::fs::write(held.tmp.join("socket"), "").unwrap();
        let record = record_path(&repo, NAME);
        let written = std::fs::read(&record).unwrap();
        std::fs::write(&record, "{\"kind\":").unwrap();
        let users_stray = repository_dir(&repo).join("abcdef0123");
        std::fs::create_dir_all(&users_stray).unwrap();

        let (removed, warned) = warnings(|| p.remove_unnamed_scratch().unwrap());
        assert_eq!(removed, vec![users_stray.clone()]);
        let reading = format!(
            "reading {}, whose checkout's scratch is kept: ",
            record.display()
        );
        assert!(warned.iter().any(|w| w.starts_with(&reading)), "{warned:?}");
        assert!(
            held.tmp.join("socket").exists(),
            "an unreadable record's scratch was removed"
        );

        let cut = repo.common.join(format!(
            "sluice/.places/{}%~0123456789abcdef.json",
            "x".repeat(160)
        ));
        std::fs::write(&cut, "").unwrap();
        let stray = repository_dir(&repo).join("fedcba9876");
        std::fs::create_dir_all(&stray).unwrap();
        assert_eq!(p.remove_unnamed_scratch().unwrap(), Vec::<PathBuf>::new());
        assert!(stray.is_dir(), "{} was removed", stray.display());

        std::fs::remove_file(&cut).unwrap();
        std::fs::write(&record, written).unwrap();
        p.release(NAME).unwrap();
        assert!(!held.tmp.exists());
    })
}

/// A checkout's record that names no scratch does not read; the sweep warns
/// of it by its path, keeps the scratch of the place its file name reads
/// back as, and removes a directory no record names.
#[test]
fn a_record_that_names_no_scratch_does_not_read() {
    crate::in_kit(|kit, _| {
        let repo = Repo::new(kit.state(), "checkouts-scratch-unnamed");
        let p = repo.places();
        let held = p.materialize(NAME, &rev(), &Settings::new()).unwrap();
        std::fs::write(held.tmp.join("socket"), "").unwrap();
        let record = record_path(&repo, NAME);
        let mut doc = record_of(&repo, NAME);
        doc.as_object_mut().unwrap().remove("scratch");
        std::fs::write(&record, doc.to_string()).unwrap();
        assert!(p.made().is_err(), "a record that names no scratch read");
        let users_stray = repository_dir(&repo).join("abcdef0123");
        std::fs::create_dir_all(&users_stray).unwrap();

        let (removed, warned) = warnings(|| p.remove_unnamed_scratch().unwrap());
        assert_eq!(removed, vec![users_stray.clone()]);
        let reading = format!(
            "reading {}, whose checkout's scratch is kept: ",
            record.display()
        );
        assert!(warned.iter().any(|w| w.starts_with(&reading)), "{warned:?}");
        assert!(
            held.tmp.join("socket").exists(),
            "the scratch of a record that names none was removed"
        );
    })
}

/// A repository's sweep weighs only its own directory under the user's:
/// another repository's directory there, and a directory in the user's own
/// itself, are left as they were though no record of the first names them,
/// and the other repository's sweep removes its own.
#[test]
fn another_repositorys_scratch_is_left() {
    crate::in_kit(|kit, _| {
        let one = Repo::new(kit.state(), "checkouts-sweep-one");
        let two = Repo::new(kit.state(), "checkouts-sweep-two");
        let user = one.user_dir();
        let a = one.places();
        let b = two.places().with_scratch_root(user.clone());
        make_users(&user);
        let ones = repository_dir(&one).join("abcdef0123");
        let twos = user
            .join(crate::profiles::places::repository_key(&two.common))
            .join("abcdef0123");
        let top = user.join("0123456789");
        for dir in [&ones, &twos, &top] {
            std::fs::create_dir_all(dir).unwrap();
        }

        assert_eq!(a.remove_unnamed_scratch().unwrap(), vec![ones.clone()]);
        assert!(!ones.exists());
        assert!(twos.is_dir(), "another repository's scratch was removed");
        assert!(top.is_dir(), "the user's directory was swept");
        assert_eq!(b.remove_unnamed_scratch().unwrap(), vec![twos.clone()]);
        assert!(top.is_dir(), "the user's directory was swept");
    })
}

/// Where the user's scratch directory may be entered by others, the sweep
/// removes nothing under it and warns naming it, as its making refuses it;
/// the directory is as it was, its mode included.
#[test]
fn a_users_directory_not_its_own_is_not_swept() {
    crate::in_kit(|kit, _| {
        use std::os::unix::fs::PermissionsExt as _;
        let repo = Repo::new(kit.state(), "checkouts-sweep-open");
        let p = repo.places();
        let user = repo.user_dir();
        std::fs::create_dir(&user).unwrap();
        std::fs::set_permissions(&user, std::fs::Permissions::from_mode(0o755)).unwrap();
        let users_stray = repository_dir(&repo).join("abcdef0123");
        std::fs::create_dir_all(&users_stray).unwrap();

        let (removed, warned) = warnings(|| p.remove_unnamed_scratch().unwrap());
        assert_eq!(removed, Vec::<PathBuf>::new());
        assert!(
            users_stray.is_dir(),
            "a directory others may enter was swept"
        );
        let mode = std::fs::metadata(&user).unwrap().permissions().mode();
        assert_eq!(mode & 0o777, 0o755);
        let refusal = format!(
            "{} is not a directory of this user's own, closed to everyone else: may be entered by others",
            user.display()
        );
        assert!(warned.iter().any(|w| w.contains(&refusal)), "{warned:?}");
    })
}
