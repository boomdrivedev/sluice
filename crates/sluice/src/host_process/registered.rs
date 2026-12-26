//! The repositories that the host's drives register, which `sluice host`
//! serves though no command of sluice's ever ran in them on this host
//! (`one-sluice-serves-every-repository-on-a-host@c122dfd48228`).
//!
//! What is registered is read from each account's `host.toml`, through the
//! stores' [`Accounts`], and copied nowhere: a repository its drive
//! registers no more leaves the set at the next read. A registered
//! repository is the host's one clone of it under `[clones] root`, as
//! [`super::clones::clones`] lists them
//! (`flume-hosts-clone-is-the-hosts-one-clone-of-a-repository@687b55780d3a`),
//! matched by its place there in any case: under its registered name, else
//! under the first of its earlier names that has one. The runner makes the
//! clone; one registered and not cloned yet, or whose clone has no sluice,
//! is passed over, and looked for again at the next read.
//!
//! [`Registered::read`] renews the set, as the host process starts, at each
//! scan of its upkeep and as an ask of the cloud names a repository. It
//! starts no process, calls no remote and writes nothing.
//! [`Registered::served`] gives the set as the last read left it, and reads
//! no file.
//!
//! A `host.toml` that stops reading keeps what it last registered while it
//! stands, and so does every file while the accounts folder does not list.
//! Each cause is said once in the host process's log, and again only once
//! it changed or passed.

use std::collections::BTreeMap;
use std::path::{Path, PathBuf};
use std::sync::{Arc, Mutex};

use sluice_store::drive::{Accounts, Registration};

use super::clones::{clones, Listed, Say};
use super::tasks::Settings;
use crate::profiles::local_refs::LocalRefs;
use crate::programs::Programs;
use crate::Locked as _;

/// What the log says where a drive registers a repository and the host's
/// settings name no `[clones] root`.
const NO_ROOT: &str = "the host's drives register repositories, and it serves none of them for \
                       lack of [clones] root in the host's settings, the folder of the host's \
                       clones";

/// The repositories the host's drives register, kept as last read.
pub(crate) struct Registered {
    /// flume's accounts; none where the host has no accounts folder.
    accounts: Option<Accounts>,
    settings: Arc<Settings>,
    programs: Programs,
    say: Say,
    /// Held through a read, so of two reads at once the later begun is the
    /// one kept, and [`Registered::served`] waits on neither.
    reading: Mutex<()>,
    kept: Mutex<Kept>,
}

/// What a read leaves for the next.
#[derive(Clone, Default)]
struct Kept {
    /// Each clone served, by its bare repository's path under the root,
    /// with its common git directory.
    clones: Vec<(PathBuf, PathBuf)>,
    /// What each `host.toml` registers, as it last read.
    files: BTreeMap<PathBuf, Vec<Registration>>,
    /// Each cause that stands, by what it is of, as it was last said.
    said: BTreeMap<PathBuf, String>,
    /// The names of each repository whose clone is there and does not read.
    unread: Vec<String>,
}

impl Registered {
    /// The set of `accounts`, empty until its first read.
    pub(crate) fn new(
        accounts: Option<Accounts>,
        settings: Arc<Settings>,
        programs: Programs,
        say: Say,
    ) -> Arc<Registered> {
        Arc::new(Registered {
            accounts,
            settings,
            programs,
            say,
            reading: Mutex::default(),
            kept: Mutex::default(),
        })
    }

    /// Each registered repository the host serves, by its common git
    /// directory, as the last read left them.
    pub(crate) fn served(&self) -> Vec<PathBuf> {
        let kept = self.kept.locked();
        kept.clones.iter().map(|(_, c)| c.clone()).collect()
    }

    /// The names of each registered repository whose clone was there at the
    /// last read and did not read: its earlier names too.
    pub(crate) fn unread(&self) -> Vec<String> {
        self.kept.locked().unread.clone()
    }

    /// The common git directory of each clone under `[clones] root` whose
    /// repository sluice names `name`, in any case, registered or not: where
    /// a repository that left its drive is looked for. It reads files, so it
    /// blocks the calling thread.
    pub(crate) fn cloned(&self, name: &str) -> Vec<PathBuf> {
        let Some(root) = self.settings.instance().clones.root else {
            return Vec::new();
        };
        clones(&root)
            .into_iter()
            .filter_map(|clone| {
                let refs = LocalRefs::open(&clone.bare).ok()?;
                let named = refs.repository_name().ok()?;
                named.eq_ignore_ascii_case(name).then(|| refs.common_dir())
            })
            .flatten()
            .collect()
    }

    /// Read what the drives register now, find the clone of each, and keep
    /// those that have sluice. It reads files, so it blocks the calling
    /// thread.
    pub(crate) fn read(&self) {
        let Some(accounts) = &self.accounts else {
            return;
        };
        let _reading = self.reading.locked();
        let last = self.kept.locked().clone();
        let mut causes = BTreeMap::new();
        let files = files(accounts, &last, &mut causes);
        let (clones, unread) = self.found(&files, &last, &mut causes);
        for (of, cause) in &causes {
            if last.said.get(of) != Some(cause) {
                (self.say)(&format!("sluice host: {cause}"));
            }
        }
        *self.kept.locked() = Kept {
            clones,
            files,
            said: causes,
            unread,
        };
    }

    /// The clone of each registration of `files` that has sluice, each
    /// once, and the names of each whose clone is there and does not read.
    /// One that `last` kept is not opened again.
    fn found(
        &self,
        files: &BTreeMap<PathBuf, Vec<Registration>>,
        last: &Kept,
        causes: &mut BTreeMap<PathBuf, String>,
    ) -> (Vec<(PathBuf, PathBuf)>, Vec<String>) {
        let mut registrations = files.values().flatten().peekable();
        if registrations.peek().is_none() {
            return Default::default();
        }
        let Some(root) = self.settings.instance().clones.root else {
            causes.insert(PathBuf::from("[clones] root"), NO_ROOT.to_string());
            return Default::default();
        };
        let listed = clones(&root);
        let mut found: Vec<(PathBuf, PathBuf)> = Vec::new();
        let mut unread = Vec::new();
        let names = |of: &Registration| -> Vec<String> {
            std::iter::once(&of.name).chain(&of.was).cloned().collect()
        };
        for registration in registrations {
            let Some(clone) = clone_of(registration, &listed) else {
                let named = names(registration);
                let mut places = named.iter().filter_map(|name| place(&root, name));
                if places.any(|bare| !crate::profiles::repository_gone(&bare)) {
                    unread.extend(names(registration));
                }
                continue;
            };
            if found.iter().any(|(bare, _)| *bare == clone.bare) {
                continue;
            }
            if let Some(held) = last.clones.iter().find(|(bare, _)| *bare == clone.bare) {
                found.push(held.clone());
                continue;
            }
            match self.with_sluice(&clone.bare) {
                Ok(Some(common)) => found.push((clone.bare.clone(), common)),
                Ok(None) => {}
                Err(e) => {
                    unread.extend(names(registration));
                    causes.insert(
                        clone.bare.clone(),
                        format!(
                            "reading {}, the clone of {}, which a drive registers: {e:#}",
                            clone.bare.display(),
                            registration.name
                        ),
                    );
                }
            }
        }
        (found, unread)
    }

    /// The common git directory of the clone at `bare`, as a command notes
    /// it in the index, where it has sluice.
    fn with_sluice(&self, bare: &Path) -> anyhow::Result<Option<PathBuf>> {
        let common = LocalRefs::open(bare)?.common_dir()?;
        Ok(super::index::has_sluice(&common, &self.programs)?.then_some(common))
    }
}

/// What each `host.toml` of `accounts` registers now: a file that does not
/// read as it last read in `last`, and every file so where the folder does
/// not list, each cause among `causes`. A file that is gone registers
/// nothing.
fn files(
    accounts: &Accounts,
    last: &Kept,
    causes: &mut BTreeMap<PathBuf, String>,
) -> BTreeMap<PathBuf, Vec<Registration>> {
    let (registrations, unread) = match accounts.registrations() {
        Ok(read) => read,
        Err(e) => {
            // Nothing is known of a file, so what was said of each stands.
            for file in last.files.keys() {
                if let Some(cause) = last.said.get(file) {
                    causes.insert(file.clone(), cause.clone());
                }
            }
            causes.insert(accounts.folder.clone(), format!("{e:#}"));
            return last.files.clone();
        }
    };
    let mut files: BTreeMap<PathBuf, Vec<Registration>> = BTreeMap::new();
    for registration in registrations {
        files
            .entry(registration.host_toml.clone())
            .or_default()
            .push(registration);
    }
    for file in unread {
        // A file that never read is kept with nothing, so its cause is
        // known while the folder does not list.
        let held = last.files.get(&file.host_toml).cloned();
        files.insert(file.host_toml.clone(), held.unwrap_or_default());
        causes.insert(file.host_toml, file.why.replace('\n', "; "));
    }
    files
}

/// Where the clone of the repository `name`, `<owner>/<name>`, is under `root`.
fn place(root: &Path, name: &str) -> Option<PathBuf> {
    let (_, short) = name.rsplit_once('/')?;
    Some(root.join(name).join(format!("{short}.git")))
}

/// The clone of `registration` among `listed`: the one under its name, else
/// under the first of its earlier names that has one, each in any case.
fn clone_of<'a>(registration: &Registration, listed: &'a [Listed]) -> Option<&'a Listed> {
    std::iter::once(&registration.name)
        .chain(&registration.was)
        .find_map(|name| listed.iter().find(|l| l.name.eq_ignore_ascii_case(name)))
}

#[cfg(test)]
pub(crate) mod tests {
    use std::sync::atomic::{AtomicUsize, Ordering};

    use super::*;
    use crate::instance::{Clones, Instance};
    use crate::scratch_repo::ScratchRepo;

    /// A test's host: its accounts folder and its clone root, and what its
    /// registered repositories say and start.
    pub(crate) struct Host {
        pub(crate) state: PathBuf,
        pub(crate) root: PathBuf,
        pub(crate) settings: Arc<Settings>,
        pub(crate) registered: Arc<Registered>,
        accounts: PathBuf,
        said: Arc<Mutex<Vec<String>>>,
        /// How many programs its reads started.
        started: Arc<AtomicUsize>,
    }

    /// A child call that refuses every program, and counts them.
    struct Refusing(Arc<AtomicUsize>);

    impl weir_resident::children::Run for Refusing {
        fn output(
            &self,
            call: weir_resident::children::Call,
            _: &weir_resident::children::Halt,
        ) -> std::io::Result<weir_resident::children::Ended> {
            self.0.fetch_add(1, Ordering::SeqCst);
            Err(std::io::Error::other(format!(
                "{} was started",
                call.what()
            )))
        }
    }

    /// The host's settings with the clone root `root`.
    fn instance(root: Option<&Path>) -> Instance {
        let memory = crate::instance::HostMemory::all(16 << 30);
        let mut instance = Instance::from_text("", None, 4, 4, memory, None).unwrap();
        instance.clones = Clones {
            root: root.map(Path::to_path_buf),
            refresh: None,
        };
        instance
    }

    impl Host {
        /// A host with no account and an empty clone root, in the folder
        /// `name` under `kit`'s state folder.
        pub(crate) fn new(kit: &weir_resident::kit::Kit, name: &str) -> Host {
            let state = kit.state().join(name);
            let (root, accounts) = (state.join("repositories"), state.join("accounts"));
            std::fs::create_dir_all(&root).unwrap();
            std::fs::create_dir_all(&accounts).unwrap();
            let state = std::fs::canonicalize(state).unwrap();
            let settings = Settings::new(instance(Some(&root)));
            let (said, started) = (Arc::<Mutex<Vec<String>>>::default(), Arc::default());
            let saying = said.clone();
            let registered = Registered::new(
                Some(Accounts {
                    folder: accounts.clone(),
                    keys: Arc::new(crate::profiles::github::cloud::tests::MemoryKeys::default()),
                    words: sluice_store::drive::host_calls(),
                }),
                settings.clone(),
                Programs::new(
                    Arc::new(Refusing(Arc::clone(&started))),
                    None,
                    crate::runs::fake::Unscripted::given(),
                ),
                Arc::new(move |line: &str| saying.locked().push(line.to_string())),
            );
            Host {
                state,
                root,
                settings,
                registered,
                accounts,
                said,
                started,
            }
        }

        /// The path of `account`'s `host.toml`.
        pub(crate) fn host_toml(&self, account: &str) -> PathBuf {
            self.accounts.join(account).join("host.toml")
        }

        /// `account`'s `host.toml`, written to register `repositories`, the
        /// value of its drive `d1` in `registered_repositories`.
        pub(crate) fn registers(&self, account: &str, repositories: &str) {
            let file = self.host_toml(account);
            std::fs::create_dir_all(file.parent().unwrap()).unwrap();
            let attachment = weir_attach::Attachment {
                host_id: "hst-21fe31dfa154a261626bf854046fd227".into(),
                account_id: account.into(),
                cloud_origin: weir_attach::Origin::of_address("http://127.0.0.1:9").unwrap(),
                drives: vec![weir_attach::Drive {
                    id: "d1".into(),
                    name: None,
                    stores: vec![sluice_store::drive::STORE.into()],
                }],
                tools: Default::default(),
            };
            let _ = std::fs::remove_file(&file);
            weir_attach::write_attachment(&file, &attachment).unwrap();
            let mut text = std::fs::read_to_string(&file).unwrap();
            text.push_str(&format!(
                "\n[registered_repositories]\nd1 = {repositories}\n"
            ));
            std::fs::write(&file, text).unwrap();
        }

        /// A bare clone at the place of `owner`/`name` under the root, its
        /// `main` holding `files`: its common git directory.
        pub(crate) fn clone_of(&self, owner: &str, name: &str, files: &[(&str, &str)]) -> PathBuf {
            let bare = self.root.join(owner).join(name).join(format!("{name}.git"));
            let made = ScratchRepo::new(&self.state, &format!("made-{owner}-{name}"));
            std::fs::create_dir_all(bare.parent().unwrap()).unwrap();
            std::fs::rename(made.git_dir(), &bare).unwrap();
            let config = bare.join("config");
            let text = std::fs::read_to_string(&config).unwrap();
            assert!(text.contains("bare = false"), "{text}");
            std::fs::write(&config, text.replace("bare = false", "bare = true")).unwrap();
            self.main_holds(owner, name, files);
            std::fs::canonicalize(bare).unwrap()
        }

        /// The `main` of the clone of `owner`/`name` moved to a commit that
        /// holds `files`, as a fetch moves it.
        fn main_holds(&self, owner: &str, name: &str, files: &[(&str, &str)]) {
            let bare = self.root.join(owner).join(name).join(format!("{name}.git"));
            // Its commit is written in a repository of its own, whose
            // objects the clone then takes.
            let scratch = tempfile::tempdir_in(&self.state).unwrap();
            let made = ScratchRepo::at(scratch.path());
            let commit = made.commit(&[], files);
            for from in walk(&made.git_dir().join("objects")) {
                let to = bare
                    .join("objects")
                    .join(from.strip_prefix(made.git_dir().join("objects")).unwrap());
                if from.is_dir() {
                    std::fs::create_dir_all(to).unwrap();
                } else if !to.exists() {
                    std::fs::copy(from, to).unwrap();
                }
            }
            std::fs::create_dir_all(bare.join("refs/heads")).unwrap();
            std::fs::write(bare.join("refs/heads/main"), format!("{commit}\n")).unwrap();
        }

        /// A read, and what is served after it.
        fn read(&self) -> Vec<PathBuf> {
            self.registered.read();
            self.registered.served()
        }

        fn said(&self) -> Vec<String> {
            self.said.locked().clone()
        }
    }

    pub(crate) const POLICY: &[(&str, &str)] = &[(".config/sluice.toml", "")];

    /// Every path under `dir`, sorted, each folder before what it holds.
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

    /// A registered repository is served at its clone under the root, in
    /// any case, by its common git directory; one no drive registers, one
    /// with no sluice and one not cloned yet are not, and hold no other
    /// back. One renamed is found under its earlier name where no clone
    /// stands under its name now, and under its name alone where both do.
    #[test]
    fn a_registered_repository_is_found_at_its_clone() {
        crate::in_kit(|kit, _| {
            let host = Host::new(&kit, "registered-found");
            assert!(host.read().is_empty(), "no host.toml");
            let atlas = host.clone_of("acme", "atlas", POLICY);
            host.clone_of("acme", "other", POLICY);
            host.clone_of("acme", "plain", &[("README", "scratch\n")]);
            host.registers("acct-1", "[\"acme/new\", \"acme/plain\", \"Acme/Atlas\"]");
            assert!(host.registered.served().is_empty(), "served reads no file");
            assert_eq!(host.read(), [atlas]);

            let host = Host::new(&kit, "registered-renamed");
            let maps = host.clone_of("acme", "maps", POLICY);
            host.registers(
                "acct-1",
                "{ \"acme/atlas\" = { id = 7, was = [\"acme/older\", \"acme/maps\"] } }",
            );
            assert_eq!(host.read(), [maps]);
            let atlas = host.clone_of("acme", "atlas", POLICY);
            assert_eq!(host.read(), [atlas]);
            assert!(host.said().is_empty(), "{:?}", host.said());
        })
    }

    /// A registered clone that this process may not read is not served, and is
    /// told apart from one that is gone.
    #[test]
    fn a_registered_clone_that_does_not_read_is_still_there() {
        use std::os::unix::fs::PermissionsExt;
        if nix::unistd::geteuid().is_root() {
            return;
        }
        crate::in_kit(|kit, _| {
            let host = Host::new(&kit, "registered-unread");
            host.registers("acct-1", "[\"acme/atlas\"]");
            let atlas = host.clone_of("acme", "atlas", POLICY);
            let may = |mode| {
                let mode = std::fs::Permissions::from_mode(mode);
                std::fs::set_permissions(&atlas, mode).unwrap();
            };
            may(0o000);
            let served = host.read();
            may(0o700);
            assert!(served.is_empty(), "{served:?}");
            assert_eq!(host.registered.unread(), ["acme/atlas"]);
            assert_eq!(host.read(), std::slice::from_ref(&atlas));
            assert!(host.registered.unread().is_empty());
            std::fs::remove_dir_all(&atlas).unwrap();
            host.read();
            assert!(host.registered.unread().is_empty(), "it is gone");
        })
    }

    /// Each read takes up what changed since the last: a clone made, a
    /// policy that arrived and a repository registered are served; one
    /// taken off its drive, and one whose `host.toml` is gone, are not, and
    /// their clones stand as they were.
    #[test]
    fn a_read_takes_up_what_the_drives_register_now() {
        crate::in_kit(|kit, _| {
            let host = Host::new(&kit, "registered-changes");
            host.registers("acct-1", "[\"acme/atlas\"]");
            assert!(host.read().is_empty(), "not cloned yet");
            let atlas = host.clone_of("acme", "atlas", &[("README", "scratch\n")]);
            assert!(host.read().is_empty(), "no policy yet");
            host.main_holds("acme", "atlas", POLICY);
            assert_eq!(host.read(), std::slice::from_ref(&atlas));

            let charts = host.clone_of("acme", "charts", POLICY);
            assert_eq!(
                host.read(),
                std::slice::from_ref(&atlas),
                "not registered yet"
            );
            host.registers("acct-2", "[\"acme/charts\"]");
            assert_eq!(host.read(), [atlas.clone(), charts.clone()]);

            let before = (walk(&atlas), walk(&charts));
            host.registers("acct-1", "[]");
            assert_eq!(
                host.read(),
                std::slice::from_ref(&charts),
                "taken off its drive"
            );
            std::fs::remove_file(host.host_toml("acct-2")).unwrap();
            assert!(host.read().is_empty(), "its file is gone");
            assert_eq!((walk(&atlas), walk(&charts)), before);
            assert!(host.said().is_empty(), "{:?}", host.said());
        })
    }

    /// A `host.toml` that stops reading keeps what it last registered, and
    /// an accounts folder that does not list keeps all; each cause is said
    /// once until it changes or passes, naming the file. A file that reads
    /// again is taken as it is.
    #[test]
    fn a_file_that_does_not_read_takes_no_repository_away() {
        crate::in_kit(|kit, _| {
            let host = Host::new(&kit, "registered-unread");
            let atlas = host.clone_of("acme", "atlas", POLICY);
            let charts = host.clone_of("acme", "charts", POLICY);
            host.registers("acct-1", "[\"acme/atlas\"]");
            host.registers("acct-2", "[\"acme/charts\"]");
            let both = [atlas.clone(), charts.clone()];
            assert_eq!(host.read(), both);

            let file = host.host_toml("acct-1");
            let first_line = std::fs::read_to_string(&file)
                .unwrap()
                .lines()
                .next()
                .unwrap()
                .to_string();
            std::fs::write(&file, format!("{first_line}\nnot [toml\n")).unwrap();
            for _ in 0..3 {
                assert_eq!(host.read(), both);
            }
            let said = host.said();
            assert_eq!(said.len(), 1, "{said:?}");
            assert!(said[0].contains(&file.display().to_string()), "{said:?}");

            // The folder replaced by a file does not list.
            let aside = host.state.join("aside");
            std::fs::rename(&host.accounts, &aside).unwrap();
            std::fs::write(&host.accounts, "").unwrap();
            for _ in 0..3 {
                assert_eq!(host.read(), both);
            }
            let said = host.said();
            assert_eq!(said.len(), 2, "{said:?}");
            assert!(said[1].contains("the accounts folder"), "{said:?}");
            std::fs::remove_file(&host.accounts).unwrap();
            std::fs::rename(&aside, &host.accounts).unwrap();
            assert_eq!(host.read(), both);
            assert_eq!(host.said().len(), 2, "the file's cause stands");

            // Another cause of the same file is said.
            std::fs::write(&file, "another = \"tool's\"\n").unwrap();
            assert_eq!(host.read(), both);
            assert_eq!(host.said().len(), 3, "{:?}", host.said());

            // It reads again, registering nothing; a cause that comes back
            // is said again.
            host.registers("acct-1", "[]");
            assert_eq!(host.read(), std::slice::from_ref(&charts));
            std::fs::write(&file, "another = \"tool's\"\n").unwrap();
            assert_eq!(host.read(), [charts]);
            assert_eq!(host.said().len(), 4, "{:?}", host.said());
        })
    }

    /// A host whose drives register a repository and whose settings name no
    /// `[clones] root` serves none of them, and says so once, naming the
    /// key; one whose drives register nothing says nothing.
    #[test]
    fn a_host_with_no_clone_root_says_so_once() {
        crate::in_kit(|kit, _| {
            let host = Host::new(&kit, "registered-no-root");
            let atlas = host.clone_of("acme", "atlas", POLICY);
            host.settings.take_up(instance(None));
            host.registers("acct-1", "[]");
            assert!(host.read().is_empty());
            assert!(host.said().is_empty(), "{:?}", host.said());

            host.registers("acct-1", "[\"acme/atlas\"]");
            for _ in 0..3 {
                assert!(host.read().is_empty());
            }
            let said = host.said();
            assert_eq!(said.len(), 1, "{said:?}");
            assert!(said[0].contains("[clones] root"), "{said:?}");

            host.settings.take_up(instance(Some(&host.root)));
            assert_eq!(host.read(), [atlas], "a root taken up");
        })
    }

    /// Finding the registered repositories ten times starts no program, so
    /// calls no remote, though the clone names one, and leaves the index,
    /// the clones and `host.toml` as they were, byte for byte.
    #[test]
    fn finding_the_registered_repositories_changes_nothing() {
        crate::in_kit(|kit, _| {
            let host = Host::new(&kit, "registered-changes-nothing");
            let atlas = host.clone_of("acme", "atlas", POLICY);
            // One with no sluice is opened again at each read.
            let plain = host.clone_of("acme", "plain", &[("README", "scratch\n")]);
            for bare in [&atlas, &plain] {
                let config = bare.join("config");
                let mut text = std::fs::read_to_string(&config).unwrap();
                text.push_str(
                    "[remote \"origin\"]\n\turl = https://forge.invalid/acme/atlas\n\
                     \tfetch = +refs/heads/*:refs/remotes/origin/*\n",
                );
                std::fs::write(&config, text).unwrap();
            }
            host.registers("acct-1", "[\"acme/atlas\", \"acme/plain\"]");
            let index = host.state.join("host");
            std::fs::create_dir_all(&index).unwrap();
            super::super::index::Index::at(&index)
                .note(Path::new("/x/a.git"))
                .unwrap();
            let held = || -> Vec<(PathBuf, Option<Vec<u8>>)> {
                walk(&host.state)
                    .into_iter()
                    .map(|p| (p.clone(), std::fs::read(&p).ok()))
                    .collect()
            };
            let before = held();
            for _ in 0..10 {
                assert_eq!(host.read(), std::slice::from_ref(&atlas));
            }
            assert!(held() == before, "a read changed a file");
            assert_eq!(host.started.load(Ordering::SeqCst), 0);
            assert!(host.said().is_empty(), "{:?}", host.said());
        })
    }
}
