//! Installs, on the machine of one run, the setups that a pool names, where
//! no action of a forge does it: a build of a pool on CodeBuild.
//!
//! What is installed is what [`sluice_setup::resolve`] answers, in its
//! order. Each archive is downloaded and held to its SHA-256 before anything
//! of it is unpacked, and each store path to the SHA-256 of its NAR before
//! anything of it runs. The machine is the run's alone and goes with it, so
//! nothing is kept for a later run
//! (`a-pool-names-the-setup-of-its-machines@6f5c735edc51`).

use std::ffi::{OsStr, OsString};
use std::io::Read as _;
use std::path::{Component, Path, PathBuf};
use std::process::Command;
use std::time::Duration;

use anyhow::{anyhow, bail, Context, Result};
use sha2::{Digest as _, Sha256};
use sluice_setup::{Archive, From, Install, Resolved};

use crate::programs::Programs;
use crate::retry::{Failed, Judged, Kind, Policy};

/// The most bytes of an archive, ten times the largest that sluice holds.
const MOST: u64 = 512 << 20;

/// How long one download may take.
const WITHIN: Duration = Duration::from_secs(10 * 60);

/// The one cache that a store path is taken from, and the key that signs
/// what it holds.
const CACHE: &str = "https://cache.nixos.org";
const CACHE_KEY: &str = "cache.nixos.org-1:6NCHdD59X431o0gWypbMrAURkbJ16ZPMQFGspcDShjY=";

/// What the installed setups give the run.
#[derive(Debug, Default, PartialEq, Eq)]
pub struct Installed {
    /// The folders that go before the machine's own on `PATH`, in order.
    pub path: Vec<PathBuf>,
    /// The run's `PROTO_HOME`.
    pub proto_home: Option<PathBuf>,
}

impl Installed {
    /// `folders` before what is there, each folder once.
    fn first(&mut self, folders: &[PathBuf]) {
        self.path.retain(|p| !folders.contains(p));
        self.path.splice(..0, folders.iter().cloned());
    }

    fn proto(&mut self, home: &Path) {
        self.first(&[home.join("shims"), home.join("bin")]);
        self.proto_home = Some(home.into());
    }

    /// The `PATH` of a program that runs with the setups, on a machine
    /// whose own is `machine`.
    pub fn on(&self, machine: Option<&OsStr>) -> Result<OsString> {
        let own = machine.map(std::env::split_paths).into_iter().flatten();
        std::env::join_paths(self.path.iter().cloned().chain(own))
            .context("a folder of a setup cannot be on PATH")
    }
}

/// The machine that the setups are installed on.
pub struct Machine<'a> {
    pub programs: &'a Programs,
    pub retries: &'a Policy,
    /// `linux` or `macos`, and `x86_64` or `aarch64`.
    pub os: &'a str,
    pub arch: &'a str,
    /// The run's own folder for what it installs, which is there.
    pub folder: &'a Path,
    /// The machine's `PATH`.
    pub path: Option<OsString>,
    /// Nix's one store: `/nix`.
    pub nix: &'a Path,
    /// Nix's settings of the machine: `/etc/nix/nix.conf`.
    pub nix_settings: &'a Path,
    /// Whether this process is root's.
    pub root: bool,
}

impl Machine<'_> {
    /// Install `chain`, each setup that an earlier one gives only entered.
    pub fn install(&self, chain: &[Resolved]) -> Result<Installed> {
        let mut given = Installed::default();
        let proto_home = self.folder.join("proto");
        for setup in chain {
            for release in &setup.installs {
                let archive = self.archive_of(release)?;
                let what = format!("{} {}", release.name, release.version);
                match (release.name, &archive.from) {
                    ("proto", From::Url(url)) => {
                        self.proto(&what, archive, url, &proto_home, &given)?;
                        given.proto(&proto_home);
                    }
                    ("nix", From::Url(url)) => self.nix(&what, archive, url, &mut given)?,
                    (_, From::StorePath(path)) => {
                        self.store_path(&what, archive, path, &given)?;
                        given.first(&[Path::new(path).join("bin")]);
                    }
                    (_, From::Url(_)) => bail!("sluice knows no way to install {what}"),
                }
            }
            // A proto that an earlier setup gives keeps its tools in the
            // run's own folder too.
            if setup.name == "proto" {
                given.proto(&proto_home);
            }
        }
        Ok(given)
    }

    /// The archive of `release` for this machine.
    pub fn archive_of<'r>(&self, release: &'r Install) -> Result<&'r Archive> {
        let of = |a: &&Archive| a.os == self.os && a.arch == self.arch;
        release.archives.iter().find(of).ok_or_else(|| {
            anyhow!(
                "sluice holds no {} {} for {} on {}",
                release.name,
                release.version,
                self.os,
                self.arch
            )
        })
    }

    /// `archive`, of `url`, downloaded and at its SHA-256, and its entries
    /// unpacked into the new folder `into`, without the folder that holds
    /// them all.
    fn unpacked(
        &self,
        what: &str,
        archive: &Archive,
        url: &str,
        into: &Path,
        given: &Installed,
    ) -> Result<()> {
        let held = tempfile::NamedTempFile::new_in(self.folder)?;
        let got = self.download(url, held.path())?;
        differs(&format!("{url}, of {what},"), &got, archive)
            .context("nothing of it is unpacked")?;
        let at = held.path().as_os_str();
        let run = |args: &[&OsStr]| self.run("tar", args, given, None);
        let listed = run(&["-tJf".as_ref(), at])?;
        for name in String::from_utf8_lossy(&listed).lines() {
            let leaves = |c: Component<'_>| !matches!(c, Component::Normal(_) | Component::CurDir);
            if Path::new(name).components().any(leaves) {
                bail!("the archive of {what} holds {name}, a path that leaves its folder");
            }
        }
        std::fs::create_dir_all(into).with_context(|| format!("making {}", into.display()))?;
        let strip = "--strip-components=1".as_ref();
        run(&["-xJf".as_ref(), at, "-C".as_ref(), into.as_ref(), strip])?;
        Ok(())
    }

    fn proto(
        &self,
        what: &str,
        archive: &Archive,
        url: &str,
        home: &Path,
        given: &Installed,
    ) -> Result<()> {
        self.unpacked(what, archive, url, &home.join("bin"), given)
    }

    /// The home of Nix's own programs, which holds the profile that its
    /// installer links.
    fn nix_home(&self) -> PathBuf {
        self.folder.join("nix-home")
    }

    /// Nix, for this one user, by the release's own installer: with no
    /// daemon, no channel and no change to a shell's profile.
    fn nix(&self, what: &str, archive: &Archive, url: &str, given: &mut Installed) -> Result<()> {
        if self.nix.exists() {
            bail!(
                "the machine holds {} already, and sluice installs {what} only where none is",
                self.nix.display()
            );
        }
        let release = self.folder.join("nix-release");
        self.unpacked(what, archive, url, &release, given)?;
        let home = self.nix_home();
        std::fs::create_dir_all(&home)?;
        if self.root {
            // Nix that runs as root builds as users of a group that this
            // machine has none of, unless its settings name none.
            let folder = self.nix_settings.parent().context("no folder")?;
            std::fs::create_dir_all(folder)
                .and_then(|()| std::fs::write(self.nix_settings, "build-users-group =\n"))
                .with_context(|| format!("writing {}", self.nix_settings.display()))?;
        }
        let words = ["--no-daemon", "--no-channel-add", "--no-modify-profile"];
        let installer = release.join("install");
        self.run(&installer, &words.map(OsStr::new), given, Some(&home))
            .with_context(|| format!("installing {what}"))?;
        given.first(&[home.join(".nix-profile/bin")]);
        Ok(())
    }

    /// The store path `path`, from the one cache that signs it, and nothing
    /// of it kept in the run's `PATH` unless its NAR is at its SHA-256.
    fn store_path(
        &self,
        what: &str,
        archive: &Archive,
        path: &str,
        given: &Installed,
    ) -> Result<()> {
        let home = self.nix_home();
        let run = |program: &str, args: &[&str]| -> Result<String> {
            let args: Vec<&OsStr> = args.iter().map(OsStr::new).collect();
            let said = self.run(program, &args, given, Some(&home))?;
            Ok(String::from_utf8_lossy(&said).trim().to_string())
        };
        let from = ["--option", "substituters", CACHE];
        let signed = ["--option", "trusted-public-keys", CACHE_KEY];
        let held = ["--option", "require-sigs", "true"];
        let words = [&["--realise", path][..], &from, &signed, &held].concat();
        run("nix-store", &words).with_context(|| format!("installing {what}"))?;
        let hash = run("nix-store", &["--query", "--hash", path])?;
        let got = run("nix-hash", &["--type", "sha256", "--to-base16", &hash])?;
        differs(&format!("the NAR of {path}, {what},"), &got, archive).context("nothing of it runs")
    }

    /// What `program` prints, run with the setups given so far. With `home`,
    /// one of Nix's own programs, which reads no setting of the machine's
    /// and keeps nothing in this user's home.
    fn run(
        &self,
        program: impl AsRef<OsStr>,
        args: &[&OsStr],
        given: &Installed,
        home: Option<&Path>,
    ) -> Result<Vec<u8>> {
        let mut command: Command = self.programs.command(&program);
        command
            .args(args)
            .current_dir(self.folder)
            .env("PATH", given.on(self.path.as_deref())?);
        if let Some(home) = home {
            for (name, _) in std::env::vars_os() {
                let text = name.to_string_lossy();
                if text.starts_with("NIX_") || text.starts_with("XDG_") {
                    command.env_remove(&name);
                }
            }
            command.env("HOME", home);
        }
        let name = Path::new(program.as_ref()).file_name();
        let name = name.unwrap_or_default().to_string_lossy().into_owned();
        let ended = self
            .programs
            .output("setup", command)
            .with_context(|| format!("running {name}"))?;
        if !ended.status.success() {
            // It goes into the build's log and the run's signed result
            // (`no-tool-repeats-a-secret-or-a-private-name@05fee066a88b`).
            let said = match crate::scrub::Scrub::here() {
                Ok(scrub) => scrub.scrub(String::from_utf8_lossy(&ended.stderr).trim()),
                Err(_) => crate::scrub::NOT_SHOWN.into(),
            };
            bail!("{name}, {}: {said}", ended.status);
        }
        Ok(ended.stdout)
    }

    /// Download `url` into `into`, and answer the SHA-256 of its bytes.
    fn download(&self, url: &str, into: &Path) -> Result<String> {
        let agent: ureq::Agent = ureq::Agent::config_builder()
            .http_status_as_error(false)
            .timeout_connect(Some(weir_bounded::TRY_FOR))
            .timeout_global(Some(WITHIN))
            .user_agent("sluice")
            .build()
            .into();
        let read = self.retries.run(Kind::Read, |_| {
            let mut answer = agent
                .get(url)
                .call()
                .map_err(|e| Failed::new(Judged::Unknown, anyhow!("{e}")))?;
            let status = answer.status().as_u16();
            if status != 200 {
                let judged = match status {
                    429 => Judged::Never,
                    500.. => Judged::Unknown,
                    _ => Judged::Answered,
                };
                return Err(Failed::new(judged, anyhow!("it answered {status}")));
            }
            let here = |e: std::io::Error| Failed::new(Judged::Answered, e.into());
            let mut file = std::fs::File::create(into).map_err(here)?;
            let mut from = answer.body_mut().as_reader().take(MOST + 1);
            let (mut digest, mut part, mut size) = (Sha256::new(), vec![0; 64 * 1024], 0);
            loop {
                let n = from
                    .read(&mut part)
                    .map_err(|e| Failed::new(Judged::Unknown, e.into()))?;
                if n == 0 {
                    let hash = digest.finalize();
                    return Ok(hash.iter().map(|b| format!("{b:02x}")).collect());
                }
                size += n as u64;
                if size > MOST {
                    let most = crate::words::size(MOST);
                    return Err(Failed::new(Judged::Answered, anyhow!("it is over {most}")));
                }
                digest.update(&part[..n]);
                std::io::Write::write_all(&mut file, &part[..n]).map_err(here)?;
            }
        });
        read.map_err(|stopped| stopped.into_error())
            .with_context(|| format!("downloading {url}"))
    }
}

/// Refuses `what` where its SHA-256, `got`, is not `archive`'s.
fn differs(what: &str, got: &str, archive: &Archive) -> Result<()> {
    if got != archive.sha256 {
        bail!(
            "{what} has the SHA-256 {got}, and sluice holds {}",
            archive.sha256
        );
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::io::Write as _;
    use std::net::TcpListener;
    use weir_resident::kit::{Answer, Kit, Scripted};

    const PROTO: &[u8] = b"the archive of proto";
    const NIX: &[u8] = b"the archive of Nix";
    const DEVENV: &[u8] = b"the NAR of devenv";
    const STORE_PATH: &str = "/nix/store/00000000000000000000000000000000-devenv-1";

    fn sha256(bytes: &[u8]) -> &'static str {
        Box::leak(crate::signing::sha256_hex(bytes).into_boxed_str())
    }

    /// A server of the archives, each at its name.
    fn served() -> String {
        let server = TcpListener::bind("127.0.0.1:0").unwrap();
        let at = format!("http://{}", server.local_addr().unwrap());
        std::thread::spawn(move || {
            for asked in server.incoming() {
                let mut asked = asked.unwrap();
                let mut words = [0; 2048];
                let n = asked.read(&mut words).unwrap();
                let words = String::from_utf8_lossy(&words[..n]).into_owned();
                let (status, body) = match words.split(' ').nth(1) {
                    Some("/proto.tar.xz") => ("200 OK", PROTO),
                    Some("/nix.tar.xz") => ("200 OK", NIX),
                    _ => ("404 Not Found", &b""[..]),
                };
                let length = body.len();
                let head = format!(
                    "HTTP/1.1 {status}\r\ncontent-length: {length}\r\nconnection: close\r\n\r\n"
                );
                asked.write_all(head.as_bytes()).unwrap();
                asked.write_all(body).unwrap();
            }
        });
        at
    }

    fn release(name: &'static str, from: &str, sha256: &'static str) -> Install {
        let archive = |os, arch| Archive {
            os,
            arch,
            from: match from.starts_with("/nix/") {
                true => From::StorePath(STORE_PATH),
                false => From::Url(Box::leak(from.to_string().into_boxed_str())),
            },
            sha256,
        };
        let archives = [
            archive("linux", "x86_64"),
            archive("linux", "aarch64"),
            archive("macos", "aarch64"),
        ];
        Install {
            name,
            version: "1",
            archives: Box::leak(Box::new(archives)),
        }
    }

    fn setup(
        name: &'static str,
        given_by: Option<&'static str>,
        installs: Vec<Install>,
    ) -> Resolved {
        Resolved {
            name,
            given_by,
            installs,
            entering: None,
        }
    }

    /// Each call made, without the name of a file that is made for it.
    fn calls(scripted: &Scripted) -> Vec<String> {
        let calls = scripted.calls().into_iter();
        let said = calls.map(|c| format!("{} {}", c.program, c.arguments.join(" ")));
        said.collect()
    }

    /// The kit's child call, with what each program of a chain answers
    /// given by the call itself, since an archive's name is new each time.
    #[derive(Clone)]
    struct Answers {
        scripted: Scripted,
        listing: &'static str,
        nar: &'static str,
    }

    impl weir_resident::children::Run for Answers {
        fn output(
            &self,
            call: weir_resident::children::Call,
            halt: &weir_resident::children::Halt,
        ) -> std::io::Result<weir_resident::children::Ended> {
            let command = call.command();
            let program = command.get_program().to_str().unwrap().to_string();
            let words: Vec<_> = command.get_args().map(|a| a.to_str().unwrap()).collect();
            let answer = match words[0] {
                "-tJf" => Answer::code(0).stdout(self.listing),
                "--query" => Answer::code(0).stdout("sha256:of-the-nar\n"),
                "--type" => Answer::code(0).stdout(format!("{}\n", self.nar)),
                _ => Answer::code(0),
            };
            self.scripted.script(&program, &words, answer);
            self.scripted.output(call, halt)
        }
    }

    /// Install `chain` on a machine of the kit's, in the folder `name`.
    fn install(
        kit: &Kit,
        name: &str,
        (listing, nar): (&'static str, &'static str),
        chain: &[Resolved],
    ) -> (Result<Installed>, PathBuf, Vec<String>) {
        let folder = kit.state().join(name);
        std::fs::create_dir_all(&folder).unwrap();
        let answers = Answers {
            scripted: Scripted::default(),
            listing,
            nar,
        };
        let programs = Programs::new(
            std::sync::Arc::new(answers.clone()),
            None,
            crate::runs::fake::Unscripted::given(),
        );
        let machine = Machine {
            programs: &programs,
            retries: &Policy::command().recording(),
            os: "linux",
            arch: "aarch64",
            folder: &folder,
            path: Some("/usr/bin".into()),
            nix: &folder.join("no-nix"),
            nix_settings: &folder.join("etc/nix.conf"),
            root: true,
        };
        let installed = machine.install(chain);
        let calls = calls(&answers.scripted);
        (installed, folder, calls)
    }

    #[test]
    fn a_setup_is_installed_only_at_its_digest() {
        crate::in_kit(|kit, _| {
            let at = served();
            let from = format!("{at}/proto.tar.xz");
            let proto = |sha| [setup("proto", None, vec![release("proto", &from, sha)])];
            let listing = "proto-1/\nproto-1/proto\nproto-1/proto-shim\n";

            let (installed, folder, calls) =
                install(&kit, "right", (listing, ""), &proto(sha256(PROTO)));
            let installed = installed.unwrap();
            let home = folder.join("proto");
            assert_eq!(installed.path, [home.join("shims"), home.join("bin")]);
            assert_eq!(installed.proto_home, Some(home.clone()));
            let path = installed.on(Some("/usr/bin".as_ref())).unwrap();
            let path = path.into_string().unwrap();
            assert!(path.ends_with("/proto/bin:/usr/bin"), "{path}");
            assert_eq!(calls.len(), 2, "{calls:?}");
            let into = format!("-C {}/bin --strip-components=1", home.display());
            assert!(calls[1].starts_with("tar -xJf ") && calls[1].ends_with(&into));

            let other = sha256(b"another archive");
            let (refused, folder, calls) = install(&kit, "other", (listing, ""), &proto(other));
            let refused = format!("{:#}", refused.unwrap_err());
            for part in ["proto 1", sha256(PROTO), other, "nothing of it is unpacked"] {
                assert!(refused.contains(part), "{refused}");
            }
            assert!(calls.is_empty() && !folder.join("proto").exists());

            for (name, listing) in [
                ("up", "proto-1/proto\nproto-1/../../out\n"),
                ("root", "proto-1/proto\n/etc/out\n"),
            ] {
                let (refused, folder, calls) =
                    install(&kit, name, (listing, ""), &proto(sha256(PROTO)));
                let refused = refused.unwrap_err().to_string();
                assert!(
                    refused.contains("a path that leaves its folder"),
                    "{refused}"
                );
                assert!(calls.len() == 1 && !folder.join("proto").exists());
            }

            let gone = [setup(
                "proto",
                None,
                vec![release("proto", &format!("{at}/gone.tar.xz"), other)],
            )];
            let (refused, _, _) = install(&kit, "gone", (listing, ""), &gone);
            let refused = format!("{:#}", refused.unwrap_err());
            assert!(
                refused.contains("gone.tar.xz: it answered 404"),
                "{refused}"
            );
        })
    }

    #[test]
    fn a_chain_of_setups_is_installed_in_its_order() {
        crate::in_kit(|kit, _| {
            let at = served();
            let chain = [
                setup(
                    "devenv",
                    None,
                    vec![
                        release("nix", &format!("{at}/nix.tar.xz"), sha256(NIX)),
                        release("devenv", STORE_PATH, sha256(DEVENV)),
                    ],
                ),
                setup("proto", Some("devenv"), vec![]),
            ];
            let listing = "nix-1/\nnix-1/install\n";

            let (installed, folder, calls) =
                install(&kit, "right", (listing, sha256(DEVENV)), &chain);
            let installed = installed.unwrap();
            let home = folder.join("proto");
            let bins = [
                home.join("shims"),
                home.join("bin"),
                Path::new(STORE_PATH).join("bin"),
                folder.join("nix-home/.nix-profile/bin"),
            ];
            assert_eq!(installed.path, bins);
            assert_eq!(installed.proto_home, Some(home));
            let of_nix = &calls[2..];
            let release = folder.join("nix-release/install");
            assert_eq!(
                of_nix,
                [
                    format!(
                        "{} --no-daemon --no-channel-add --no-modify-profile",
                        release.display()
                    ),
                    format!(
                        "nix-store --realise {STORE_PATH} --option substituters {CACHE} \
                         --option trusted-public-keys {CACHE_KEY} --option require-sigs true"
                    ),
                    format!("nix-store --query --hash {STORE_PATH}"),
                    "nix-hash --type sha256 --to-base16 sha256:of-the-nar".to_string(),
                ]
            );
            let settings = std::fs::read_to_string(folder.join("etc/nix.conf")).unwrap();
            assert_eq!(settings, "build-users-group =\n");

            let other = sha256(b"another NAR");
            let (refused, _, _) = install(&kit, "other", (listing, other), &chain);
            let refused = format!("{:#}", refused.unwrap_err());
            for part in ["the NAR of", other, sha256(DEVENV), "nothing of it runs"] {
                assert!(refused.contains(part), "{refused}");
            }

            std::fs::create_dir_all(kit.state().join("there/no-nix")).unwrap();
            let (refused, _, calls) = install(&kit, "there", (listing, ""), &chain);
            let refused = refused.unwrap_err().to_string();
            assert!(refused.contains("holds") && calls.is_empty(), "{refused}");
        })
    }
}
