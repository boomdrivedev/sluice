//! The setups sluice knows, held by one crate that builds alone so that
//! another tool takes it whole at a revision of sluice and keeps no list
//! of setups of its own (`a-rule-two-tools-apply-has-one-owner@9141538ac2c2`).
//!
//! A pool on GitHub names the setups of its machines in the order of their
//! install, and sluice's action installs each from the release and digest
//! this crate holds (`a-pool-names-the-setup-of-its-machines@0f8ba9b0548e`).
//!
//! Systems are named as a policy's `[systems]` names them: `os` `linux` or
//! `macos`, `arch` `x86_64` or `aarch64`.

use std::ffi::OsStr;
use std::path::{Path, PathBuf};

use serde::Serialize;

/// A setup sluice knows: a named way to get a repository's tools onto a
/// pool's fresh machine, which sluice's action installs before the checks.
#[derive(Debug, PartialEq, Eq)]
pub struct Setup {
    /// Its name in a policy.
    pub name: &'static str,
    /// The one release of it the crate holds.
    pub release: Release,
    /// Setups whose install this one's takes first, unless an earlier
    /// setup of the chain gives them: devenv needs nix.
    pub needs: &'static [&'static str],
    /// Setups an install of this one gives besides itself.
    pub gives: &'static [&'static str],
    /// The command that prints the setup's shell variables, as `[tests]
    /// toolchain` does, or none where a run enters it by no command.
    pub entering: Option<&'static [&'static str]>,
    /// The file and top-level key where a tree names its version.
    pub version_in: Option<(&'static str, &'static str)>,
}

/// A release of a setup: its version and its archive for each system.
#[derive(Debug, PartialEq, Eq)]
pub struct Release {
    pub version: &'static str,
    pub archives: [Archive; 3],
}

/// A release's archive for one system, and the SHA-256 of its bytes, or of
/// its NAR where it is a store path, in 64 lowercase hexadecimal digits.
#[derive(Debug, PartialEq, Eq, Serialize)]
pub struct Archive {
    pub os: &'static str,
    pub arch: &'static str,
    #[serde(flatten)]
    pub from: From,
    pub sha256: &'static str,
}

/// Where an archive comes from: an address to download, or a store path
/// that cache.nixos.org serves. In an answer a store path is `store_path`
/// where a download is `url`, so an action that knows only downloads
/// refuses it, never misreads it.
#[derive(Debug, PartialEq, Eq, Serialize)]
#[serde(rename_all = "snake_case")]
pub enum From {
    Url(&'static str),
    StorePath(&'static str),
}

/// proto 0.64.2, the release whose Rust plugin installs rustc and cargo
/// where a tree's `rust-toolchain.toml` lists only components, as
/// sluice-action's `action:live-rust` proves live. Its archives are those
/// of `https://github.com/moonrepo/proto/releases/download/v0.64.2/`, and
/// their SHA-256 are sluice-action's `action/setups.json` at its main
/// `ae218a1`, to which the downloaded bytes hash, each checked on
/// 2026-12-17. A tree names its version as `proto` in `.prototools`.
pub static PROTO: Setup = Setup {
    name: "proto",
    release: Release {
        version: "0.64.2",
        archives: [
            Archive {
                os: "linux",
                arch: "x86_64",
                from: From::Url(
                    "https://github.com/moonrepo/proto/releases/download/v0.64.2/proto_cli-x86_64-unknown-linux-gnu.tar.xz",
                ),
                sha256: "2148571ecd36f85fb76a671515dccd73d187cc628c487d987b27f645d964c8a2",
            },
            Archive {
                os: "linux",
                arch: "aarch64",
                from: From::Url(
                    "https://github.com/moonrepo/proto/releases/download/v0.64.2/proto_cli-aarch64-unknown-linux-gnu.tar.xz",
                ),
                sha256: "9259e0b72944ab1780fcbe9149dc806865e85b857e83332d7e8442e0f5409aa1",
            },
            Archive {
                os: "macos",
                arch: "aarch64",
                from: From::Url(
                    "https://github.com/moonrepo/proto/releases/download/v0.64.2/proto_cli-aarch64-apple-darwin.tar.xz",
                ),
                sha256: "5bbcae319320c61aecf4a3a2f448b30e86b239ba4bca256677262048846e1fab",
            },
        ],
    },
    needs: &[],
    gives: &[],
    entering: None,
    version_in: Some((".prototools", "proto")),
};

/// Nix 2.36.0, the newest Nix release at least two weeks old on
/// 2026-12-17, when 2.36.1 was four days old. Its archives are those of
/// `https://releases.nixos.org/nix/nix-2.36.0/`, and their SHA-256 are
/// what the downloaded bytes hash to, as are the release's own `.sha256`
/// files, each checked on 2026-12-17.
pub static NIX: Setup = Setup {
    name: "nix",
    release: Release {
        version: "2.36.0",
        archives: [
            Archive {
                os: "linux",
                arch: "x86_64",
                from: From::Url(
                    "https://releases.nixos.org/nix/nix-2.36.0/nix-2.36.0-x86_64-linux.tar.xz",
                ),
                sha256: "c4d1aed088f62aa729823cffa3269e880de6ce6102fecb8909f2821eedb2f2eb",
            },
            Archive {
                os: "linux",
                arch: "aarch64",
                from: From::Url(
                    "https://releases.nixos.org/nix/nix-2.36.0/nix-2.36.0-aarch64-linux.tar.xz",
                ),
                sha256: "ee696971de946d311699f6dd639cccc8c6734aec9a061b8e205de0ce6515e5ae",
            },
            Archive {
                os: "macos",
                arch: "aarch64",
                from: From::Url(
                    "https://releases.nixos.org/nix/nix-2.36.0/nix-2.36.0-aarch64-darwin.tar.xz",
                ),
                sha256: "0e1cadd91de1580f1c5c34d9004b65c6465f0eba055a33c203c305bf68c1e765",
            },
        ],
    },
    needs: &[],
    gives: &[],
    entering: None,
    version_in: None,
};

/// The revision of nixpkgs whose build of devenv the crate holds:
/// nixpkgs-unstable, `nixpkgs-27.05pre1144026`.
pub const DEVENV_NIXPKGS: &str = "1e69be93f90631933f1b6cb823bc985c152d2575";

/// devenv 2.4.0, nixpkgs's build at [`DEVENV_NIXPKGS`], since devenv
/// publishes no archive: none of its last 30 GitHub releases holds an
/// asset. Each archive is the store path of that build that
/// `https://cache.nixos.org` serves for the system, with the SHA-256 of
/// its NAR, the narinfo's `NarHash` in hexadecimal, each checked on
/// 2026-12-17. Its install takes Nix's first, and gives Nix and its
/// shell's proto, so a chain enters a later `nix` or `proto` and installs
/// neither (`a-pool-names-the-setup-of-its-machines@0f8ba9b0548e`). A store
/// path is realised only by Nix, so this setup serves only machines that
/// may run Nix, such as a pool's sandbox, and never a GitHub-hosted runner
/// in a job that builds no Nix package
/// (`nix-is-installed-on-a-github-hosted-runner-only-to-build-nix-packages@0d6f717edaec`).
pub static DEVENV: Setup = Setup {
    name: "devenv",
    release: Release {
        version: "2.4.0",
        archives: [
            Archive {
                os: "linux",
                arch: "x86_64",
                from: From::StorePath("/nix/store/hjx1wsj7r5zgmzsj3fw9r5g4qafxhj45-devenv-2.4.0"),
                sha256: "963bea01138724aad2fc8a44fd2ba53eac63fed439059d483b530dc5d70025d1",
            },
            Archive {
                os: "linux",
                arch: "aarch64",
                from: From::StorePath("/nix/store/ipsch3mipk0f177354gsnw59lrn40fhp-devenv-2.4.0"),
                sha256: "f89db292b6cd324d723197d012a31e159ee8677175d3de9a7c3e924fb299e0eb",
            },
            Archive {
                os: "macos",
                arch: "aarch64",
                from: From::StorePath("/nix/store/gh411anz5b210m9az4f1n1pkb98mli35-devenv-2.4.0"),
                sha256: "0a5d9fdba4a4008da2428f083ab1351dbc9ba7799db4d16724b5b44d4636aa25",
            },
        ],
    },
    needs: &["nix"],
    gives: &["nix", "proto"],
    entering: Some(&["devenv", "print-dev-env"]),
    version_in: None,
};

/// Every setup sluice knows, in the order a refusal names them.
pub static KNOWN: [&Setup; 3] = [&PROTO, &NIX, &DEVENV];

/// The setup named `name`, if sluice knows one.
pub fn named(name: &str) -> Option<&'static Setup> {
    KNOWN.iter().copied().find(|s| s.name == name)
}

/// The setups sluice knows as a refusal names them: `proto, nix and
/// devenv`.
pub fn known() -> String {
    let names: Vec<&str> = KNOWN.iter().map(|s| s.name).collect();
    match names.split_last() {
        Some((last, rest)) if !rest.is_empty() => format!("{} and {last}", rest.join(", ")),
        _ => names.concat(),
    }
}

/// A setup of a chain, as the chain installs and enters it, and as a
/// tool answers it: every key on every setup.
#[derive(Debug, PartialEq, Eq, Serialize)]
pub struct Resolved {
    pub name: &'static str,
    /// The earlier setup of the chain whose install gave this one, which
    /// then installs nothing and is only entered.
    pub given_by: Option<&'static str>,
    /// The releases its install installs, in order: each setup it needs
    /// that no earlier one gives, then its own.
    pub installs: Vec<Install>,
    /// The command that enters it, or none.
    pub entering: Option<&'static [&'static str]>,
}

/// A release that a setup's install installs.
#[derive(Debug, PartialEq, Eq, Serialize)]
pub struct Install {
    /// The setup it is the release of.
    pub name: &'static str,
    pub version: &'static str,
    pub archives: &'static [Archive; 3],
}

/// Why a chain cannot be resolved.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Refused {
    /// A name of no setup sluice knows.
    Unknown(String),
    /// A setup the chain names twice.
    Twice(&'static str),
    /// A version a tree names of a setup the chain installs, of which the
    /// crate holds no release: a range, an alias, another version or a
    /// value of another form.
    Version {
        setup: &'static str,
        /// What the tree names.
        named: String,
        /// The file that names it.
        file: &'static str,
        /// The version the crate holds.
        holds: &'static str,
    },
    /// A file a setup's version is read from that is not TOML.
    NotToml {
        setup: &'static str,
        file: &'static str,
        why: String,
    },
}

impl std::fmt::Display for Refused {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            Refused::Unknown(name) => write!(
                f,
                "{name} is no setup sluice knows; the setups sluice knows are {}",
                known()
            ),
            Refused::Twice(name) => {
                write!(f, "{name} is named twice; a chain names each setup once")
            }
            Refused::Version {
                setup,
                named,
                file,
                holds,
            } => write!(
                f,
                "{file} names {setup} {named}, and sluice holds {setup} {holds} alone; \
                 name {holds} there, or no version"
            ),
            Refused::NotToml { setup, file, why } => write!(
                f,
                "{file} is not TOML, so sluice reads no version of {setup} from it: {why}"
            ),
        }
    }
}

impl std::error::Error for Refused {}

/// A setup's line: `proto 0.64.2`, `devenv 2.4.0, with nix 2.36.0` where
/// it installs a setup it needs, or `proto, given by devenv`.
impl std::fmt::Display for Resolved {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        if let Some(by) = self.given_by {
            return write!(f, "{}, given by {by}", self.name);
        }
        let (own, needs): (Vec<&Install>, Vec<&Install>) =
            self.installs.iter().partition(|i| i.name == self.name);
        let releases = |installs: &[&Install]| -> Vec<String> {
            installs
                .iter()
                .map(|i| format!("{} {}", i.name, i.version))
                .collect()
        };
        write!(f, "{}", releases(&own).concat())?;
        match releases(&needs).split_last() {
            None => Ok(()),
            Some((last, [])) => write!(f, ", with {last}"),
            Some((last, rest)) => write!(f, ", with {} and {last}", rest.join(", ")),
        }
    }
}

/// The chain of setups `chain` names, in order, as it is installed and
/// entered: each setup that an earlier one gives is given by it and
/// installs nothing; each other installs every setup it needs that no
/// earlier one gives, then its own release, and gives itself, what it
/// needs and what it gives to the setups after it. A release is installed
/// at the version the tree names, read through `read`, which gives a file
/// of the tree by its path or none where the tree holds no such file, and
/// is refused where the crate holds no release of that version.
pub fn resolve(
    chain: &[&str],
    read: impl Fn(&str) -> Option<String>,
) -> Result<Vec<Resolved>, Refused> {
    // Each setup given so far, with the setup whose install gave it.
    let mut given: Vec<(&'static str, &'static str)> = Vec::new();
    let mut resolved: Vec<Resolved> = Vec::new();
    for name in chain {
        let setup = named(name).ok_or_else(|| Refused::Unknown((*name).to_owned()))?;
        if resolved.iter().any(|r| r.name == setup.name) {
            return Err(Refused::Twice(setup.name));
        }
        let by = |name: &str| given.iter().find(|(g, _)| *g == name).map(|(_, by)| *by);
        if let Some(by) = by(setup.name) {
            resolved.push(Resolved {
                name: setup.name,
                given_by: Some(by),
                installs: Vec::new(),
                entering: setup.entering,
            });
            continue;
        }
        let mut installs = Vec::new();
        for need in setup.needs.iter().filter(|n| by(n).is_none()) {
            let need = named(need).ok_or_else(|| Refused::Unknown((*need).to_owned()))?;
            installs.push(install(need, &read)?);
        }
        installs.push(install(setup, &read)?);
        for g in std::iter::once(&setup.name)
            .chain(setup.needs)
            .chain(setup.gives)
        {
            if !given.iter().any(|(n, _)| n == g) {
                given.push((g, setup.name));
            }
        }
        resolved.push(Resolved {
            name: setup.name,
            given_by: None,
            installs,
            entering: setup.entering,
        });
    }
    Ok(resolved)
}

/// `setup`'s release, where the tree names its version as the crate holds
/// it or names none.
fn install(
    setup: &'static Setup,
    read: &impl Fn(&str) -> Option<String>,
) -> Result<Install, Refused> {
    let release = &setup.release;
    if let Some((file, key)) = setup.version_in {
        if let Some(text) = read(file) {
            let table: toml::Table =
                text.parse()
                    .map_err(|e: toml::de::Error| Refused::NotToml {
                        setup: setup.name,
                        file,
                        why: e.message().to_owned(),
                    })?;
            match table.get(key) {
                None => {}
                Some(toml::Value::String(v)) if v == release.version => {}
                Some(other) => {
                    return Err(Refused::Version {
                        setup: setup.name,
                        named: match other {
                            toml::Value::String(v) => v.clone(),
                            v => v.to_string(),
                        },
                        file,
                        holds: release.version,
                    })
                }
            }
        }
    }
    Ok(Install {
        name: setup.name,
        version: release.version,
        archives: &release.archives,
    })
}

/// The one command that enters `chain`, in place of `[tests] toolchain`:
/// the entering commands of its setups that have one, given or installed,
/// in order, each run with what the ones before it printed in effect, and
/// printing what each printed, in order. None where no setup has one, and
/// a setup's own command where one alone has one. Several run in the bash
/// that `bash` names, [`bash`]'s, asked only then, and its refusal is the
/// one command's.
pub fn entering<E>(
    chain: &[&Setup],
    bash: impl FnOnce() -> Result<PathBuf, E>,
) -> Result<Option<Vec<String>>, E> {
    let commands: Vec<&[&str]> = chain.iter().filter_map(|s| s.entering).collect();
    one_command(&commands, bash)
}

/// `commands` as one: none, the one, or several as a script of the bash
/// `bash` names, which runs each inside what the ones before it printed,
/// evaluated, and prints it all. That bash, since what a toolchain prints
/// is written for a current bash, as the check profile sources it. A
/// command that fails fails the script with its exit code.
fn one_command<E>(
    commands: &[&[&str]],
    bash: impl FnOnce() -> Result<PathBuf, E>,
) -> Result<Option<Vec<String>>, E> {
    Ok(match commands {
        [] => None,
        [one] => Some(one.iter().map(|w| (*w).to_owned()).collect()),
        several => {
            let mut script = String::from("set -e\ns=\n");
            for (i, command) in several.iter().enumerate() {
                let words: Vec<String> = command.iter().map(|w| quoted(w)).collect();
                let words = words.join(" ");
                let run = if i == 0 {
                    words
                } else {
                    format!("eval \"$s\" >&2 && {words}")
                };
                script.push_str(&format!("p=$({run}); s=\"$s$p\n\"\n"));
            }
            script.push_str("printf '%s' \"$s\"\n");
            let bash = bash()?.to_string_lossy().into_owned();
            Some(vec![bash, "-c".into(), script])
        }
    })
}

/// The oldest bash, by its major version, that sources a toolchain's
/// script: what a toolchain prints is written for a current bash,
/// devenv's with bash 4's `;&`, and macOS's `/bin/bash` is 3.2.
pub const BASH_MAJOR: u32 = 4;

/// What sluice runs each `bash` it finds with, to read its version.
pub const BASH_VERSION: &[&str] = &["--version"];

/// The bash that sources a toolchain's script, and runs a chain's one
/// command of several, for a run whose PATH is `path`: the first `bash` on
/// it whose version is [`BASH_MAJOR`] or later, by its path, so no command
/// of the run looks a `bash` up for itself
/// (`tools-at-their-pinned-versions@274efe1244ff`). Each absolute folder of
/// `path` is looked in, in order, and a `bash` there that may be run is
/// given to `version`, which runs it with [`BASH_VERSION`] through the
/// caller's child call and gives what it printed where it exited 0. A
/// PATH that holds no such bash is refused, naming each `bash` it holds
/// and its version.
///
/// It is read from the run's PATH, not a bash built into sluice's package:
/// sluice's release archives are cargo builds that run where no Nix store
/// is (`crates/sluice/dist.sh`), a pool's job among them, and a host's
/// module puts its profiles first on PATH so that its daemon and a
/// person's shell run one copy of each tool.
pub fn bash(
    path: Option<&OsStr>,
    mut version: impl FnMut(&Path) -> Option<String>,
) -> Result<PathBuf, NoBash> {
    let mut found: Vec<(PathBuf, Option<String>)> = Vec::new();
    for folder in path.map(std::env::split_paths).into_iter().flatten() {
        let bash = folder.join("bash");
        if !folder.is_absolute() || !runnable(&bash) || found.iter().any(|(f, _)| *f == bash) {
            continue;
        }
        let named = version(&bash).as_deref().and_then(version_of);
        if named.as_deref().and_then(major_of) >= Some(BASH_MAJOR) {
            return Ok(bash);
        }
        found.push((bash, named));
    }
    Err(NoBash { found })
}

/// Whether `path` is a file that may be run, as a lookup on PATH takes it.
fn runnable(path: &Path) -> bool {
    let Ok(meta) = std::fs::metadata(path) else {
        return false;
    };
    #[cfg(unix)]
    {
        use std::os::unix::fs::PermissionsExt as _;
        meta.is_file() && meta.permissions().mode() & 0o111 != 0
    }
    #[cfg(not(unix))]
    {
        meta.is_file()
    }
}

/// The version that `said`, what a bash printed for [`BASH_VERSION`],
/// names on its first line: `5.2.37` of `GNU bash, version
/// 5.2.37(1)-release (aarch64-apple-darwin24)`. None where it names none.
fn version_of(said: &str) -> Option<String> {
    let (_, after) = said.lines().next()?.split_once("version ")?;
    let version: String = after
        .chars()
        .take_while(|c| c.is_ascii_digit() || *c == '.')
        .collect();
    major_of(&version).map(|_| version)
}

/// The major number of `version`, `5` of `5.2.37`.
fn major_of(version: &str) -> Option<u32> {
    version.split('.').next()?.parse().ok()
}

/// A run's PATH that holds no bash of version [`BASH_MAJOR`] or later: each
/// `bash` it holds, in order, with the version it named, or none where it
/// named none.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct NoBash {
    pub found: Vec<(PathBuf, Option<String>)>,
}

impl std::fmt::Display for NoBash {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        if self.found.is_empty() {
            return write!(f, "no bash is on the run's PATH to source its toolchain");
        }
        let found: Vec<String> = self
            .found
            .iter()
            .map(|(bash, version)| match version {
                Some(v) => format!("{} is bash {v}", bash.display()),
                None => format!("{} names no version", bash.display()),
            })
            .collect();
        write!(
            f,
            "no bash of version {BASH_MAJOR} or later is on the run's PATH to source its \
             toolchain: {}",
            found.join(", ")
        )
    }
}

impl std::error::Error for NoBash {}

/// `word` in single quotes for a shell, a `'` in it written `'\''`.
fn quoted(word: &str) -> String {
    format!("'{}'", word.replace('\'', r"'\''"))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn each_setup_holds_a_release_for_each_system() {
        let systems = [
            ("linux", "x86_64"),
            ("linux", "aarch64"),
            ("macos", "aarch64"),
        ];
        let held: Vec<&str> = KNOWN.iter().map(|s| s.name).collect();
        assert_eq!(held, ["proto", "nix", "devenv"]);
        for setup in KNOWN {
            assert_eq!(named(setup.name), Some(setup));
            let at: Vec<(&str, &str)> = setup
                .release
                .archives
                .iter()
                .map(|a| (a.os, a.arch))
                .collect();
            assert_eq!(at, systems, "{}", setup.name);
            for a in &setup.release.archives {
                assert!(
                    a.sha256.len() == 64
                        && a.sha256
                            .bytes()
                            .all(|b| matches!(b, b'0'..=b'9' | b'a'..=b'f')),
                    "{} {} {}: {}",
                    setup.name,
                    a.os,
                    a.arch,
                    a.sha256
                );
            }
            for other in setup.needs.iter().chain(setup.gives) {
                assert!(named(other).is_some(), "{}: {other}", setup.name);
            }
        }
        assert_eq!(named("bun"), None);

        let urls = |s: &Setup| -> Vec<(&str, &str)> {
            s.release
                .archives
                .iter()
                .map(|a| match a.from {
                    From::Url(u) => (u, a.sha256),
                    From::StorePath(p) => panic!("{}: {p} is no address", s.name),
                })
                .collect()
        };

        let proto = "https://github.com/moonrepo/proto/releases/download/v0.64.2/";
        assert_eq!(PROTO.release.version, "0.64.2");
        assert_eq!(
            urls(&PROTO),
            [
                (
                    &*format!("{proto}proto_cli-x86_64-unknown-linux-gnu.tar.xz"),
                    "2148571ecd36f85fb76a671515dccd73d187cc628c487d987b27f645d964c8a2"
                ),
                (
                    &*format!("{proto}proto_cli-aarch64-unknown-linux-gnu.tar.xz"),
                    "9259e0b72944ab1780fcbe9149dc806865e85b857e83332d7e8442e0f5409aa1"
                ),
                (
                    &*format!("{proto}proto_cli-aarch64-apple-darwin.tar.xz"),
                    "5bbcae319320c61aecf4a3a2f448b30e86b239ba4bca256677262048846e1fab"
                ),
            ]
        );
        assert_eq!(PROTO.entering, None);
        assert_eq!(PROTO.version_in, Some((".prototools", "proto")));
        assert!(PROTO.needs.is_empty() && PROTO.gives.is_empty());

        let nix = "https://releases.nixos.org/nix/nix-2.36.0/";
        assert_eq!(NIX.release.version, "2.36.0");
        assert_eq!(
            urls(&NIX),
            [
                (
                    &*format!("{nix}nix-2.36.0-x86_64-linux.tar.xz"),
                    "c4d1aed088f62aa729823cffa3269e880de6ce6102fecb8909f2821eedb2f2eb"
                ),
                (
                    &*format!("{nix}nix-2.36.0-aarch64-linux.tar.xz"),
                    "ee696971de946d311699f6dd639cccc8c6734aec9a061b8e205de0ce6515e5ae"
                ),
                (
                    &*format!("{nix}nix-2.36.0-aarch64-darwin.tar.xz"),
                    "0e1cadd91de1580f1c5c34d9004b65c6465f0eba055a33c203c305bf68c1e765"
                ),
            ]
        );
        assert_eq!(NIX.entering, None);
        assert_eq!(NIX.version_in, None);
        assert!(NIX.needs.is_empty() && NIX.gives.is_empty());

        assert_eq!(DEVENV.release.version, "2.4.0");
        assert_eq!(DEVENV_NIXPKGS, "1e69be93f90631933f1b6cb823bc985c152d2575");
        let paths: Vec<(&str, &str)> = DEVENV
            .release
            .archives
            .iter()
            .map(|a| match a.from {
                From::StorePath(p) => (p, a.sha256),
                From::Url(u) => panic!("devenv: {u} is no store path"),
            })
            .collect();
        assert_eq!(
            paths,
            [
                (
                    "/nix/store/hjx1wsj7r5zgmzsj3fw9r5g4qafxhj45-devenv-2.4.0",
                    "963bea01138724aad2fc8a44fd2ba53eac63fed439059d483b530dc5d70025d1"
                ),
                (
                    "/nix/store/ipsch3mipk0f177354gsnw59lrn40fhp-devenv-2.4.0",
                    "f89db292b6cd324d723197d012a31e159ee8677175d3de9a7c3e924fb299e0eb"
                ),
                (
                    "/nix/store/gh411anz5b210m9az4f1n1pkb98mli35-devenv-2.4.0",
                    "0a5d9fdba4a4008da2428f083ab1351dbc9ba7799db4d16724b5b44d4636aa25"
                ),
            ]
        );
        assert_eq!(DEVENV.entering, Some(&["devenv", "print-dev-env"][..]));
        assert_eq!(DEVENV.version_in, None);
        assert_eq!(DEVENV.needs, ["nix"]);
        assert_eq!(DEVENV.gives, ["nix", "proto"]);
    }

    /// The numbers of a version, `0.64.2` as `[0, 64, 2]`.
    fn numbers(version: &str) -> Vec<u64> {
        version.split('.').map(|n| n.parse().unwrap()).collect()
    }

    #[test]
    fn protos_release_installs_rust_with_rustc_and_cargo() {
        let held = numbers(PROTO.release.version);
        assert_eq!(held.len(), 3, "{}", PROTO.release.version);
        assert!(
            held >= numbers("0.64.2"),
            "proto {} installs no rustc and cargo where rust-toolchain.toml lists only \
             components; 0.64.2 is the first that does",
            PROTO.release.version
        );
        assert!(numbers("0.64.10") > numbers("0.64.2"));
    }

    /// A tree that holds `files`, each a path and its text.
    fn tree<'a>(files: &'a [(&'a str, &'a str)]) -> impl Fn(&str) -> Option<String> + 'a {
        |path| {
            files
                .iter()
                .find(|(p, _)| *p == path)
                .map(|(_, text)| (*text).to_owned())
        }
    }

    /// Each setup of `chain` resolved over a tree with no file: its name,
    /// the setup that gives it, and each release it installs.
    fn resolved(
        chain: &[&str],
    ) -> Vec<(
        &'static str,
        Option<&'static str>,
        Vec<(&'static str, &'static str)>,
    )> {
        resolve(chain, tree(&[]))
            .unwrap()
            .into_iter()
            .map(|r| {
                (
                    r.name,
                    r.given_by,
                    r.installs.iter().map(|i| (i.name, i.version)).collect(),
                )
            })
            .collect()
    }

    #[test]
    fn a_chain_installs_each_setup_once() {
        // devenv, then proto: devenv installs Nix and then itself, and
        // its shell gives proto.
        assert_eq!(
            resolved(&["devenv", "proto"]),
            [
                ("devenv", None, vec![("nix", "2.36.0"), ("devenv", "2.4.0")]),
                ("proto", Some("devenv"), vec![]),
            ]
        );
        // nix, then devenv: devenv installs itself alone.
        assert_eq!(
            resolved(&["nix", "devenv"]),
            [
                ("nix", None, vec![("nix", "2.36.0")]),
                ("devenv", None, vec![("devenv", "2.4.0")]),
            ]
        );
        // devenv, then nix: nix is given by devenv.
        assert_eq!(
            resolved(&["devenv", "nix"]),
            [
                ("devenv", None, vec![("nix", "2.36.0"), ("devenv", "2.4.0")]),
                ("nix", Some("devenv"), vec![]),
            ]
        );
        // proto, then devenv: proto is installed first, and devenv's
        // install gives it again to no later setup.
        assert_eq!(
            resolved(&["proto", "devenv"]),
            [
                ("proto", None, vec![("proto", "0.64.2")]),
                ("devenv", None, vec![("nix", "2.36.0"), ("devenv", "2.4.0")]),
            ]
        );
        // proto alone.
        assert_eq!(
            resolved(&["proto"]),
            [("proto", None, vec![("proto", "0.64.2")])]
        );
        assert_eq!(resolved(&[]), []);

        // Each release's archives are the crate's, and each setup's
        // entering command its own, given or installed.
        let chain = resolve(&["devenv", "proto"], tree(&[])).unwrap();
        assert_eq!(chain[0].installs[0].archives, &NIX.release.archives);
        assert_eq!(chain[0].installs[1].archives, &DEVENV.release.archives);
        assert_eq!(chain[0].entering, DEVENV.entering);
        assert_eq!(chain[1].entering, PROTO.entering);

        // A name of no setup, and a setup named twice.
        let e = resolve(&["proto", "bun"], tree(&[])).unwrap_err();
        assert_eq!(e, Refused::Unknown("bun".into()));
        assert!(e.to_string().contains("proto, nix and devenv"), "{e}");
        let e = resolve(&["nix", "devenv", "nix"], tree(&[])).unwrap_err();
        assert_eq!(e, Refused::Twice("nix"));
    }

    #[test]
    fn the_trees_version_is_installed_only_where_the_crate_holds_it() {
        let read = std::cell::RefCell::new(Vec::new());
        let proto = |files: &[(&str, &str)], chain: &[&str]| {
            read.borrow_mut().clear();
            let files: Vec<(&str, &str)> = files.to_vec();
            resolve(chain, |path: &str| {
                read.borrow_mut().push(path.to_owned());
                tree(&files)(path)
            })
        };

        // The version the crate holds.
        let r = proto(&[(".prototools", "proto = \"0.64.2\"\n")], &["proto"]).unwrap();
        assert_eq!(r[0].installs[0].version, "0.64.2");
        assert_eq!(*read.borrow(), [".prototools"]);

        // A version the crate does not hold, a range among them, and a
        // value of another form.
        for (text, named) in [
            ("proto = \"0.63.1\"\n", "0.63.1"),
            ("proto = \"^0.64\"\n", "^0.64"),
            ("proto = \"latest\"\n", "latest"),
            ("proto = 64\n", "64"),
        ] {
            let e = proto(&[(".prototools", text)], &["proto"]).unwrap_err();
            assert_eq!(
                e,
                Refused::Version {
                    setup: "proto",
                    named: named.into(),
                    file: ".prototools",
                    holds: "0.64.2",
                },
                "{text}"
            );
            let said = e.to_string();
            assert!(
                said.contains(&format!(".prototools names proto {named}"))
                    && said.contains("sluice holds proto 0.64.2"),
                "{said}"
            );
        }

        // A tree that names no version: no `.prototools`, or one with no
        // `proto` key.
        for files in [&[][..], &[(".prototools", "node = \"22.0.0\"\n")][..]] {
            let r = proto(files, &["proto"]).unwrap();
            assert_eq!(r[0].installs[0].version, "0.64.2", "{files:?}");
        }

        // A `.prototools` that is not TOML is refused, naming it.
        let e = proto(&[(".prototools", "proto = \n")], &["proto"]).unwrap_err();
        assert!(
            matches!(
                &e,
                Refused::NotToml {
                    setup: "proto",
                    file: ".prototools",
                    ..
                }
            ),
            "{e:?}"
        );
        assert!(e.to_string().contains(".prototools is not TOML"), "{e}");

        // A version of a setup that another gives: no version is read.
        let r = proto(
            &[(".prototools", "proto = \"0.63.1\"\n")],
            &["devenv", "proto"],
        )
        .unwrap();
        assert_eq!(r[1].given_by, Some("devenv"));
        assert!(read.borrow().is_empty(), "{:?}", read.borrow());

        // proto installed before devenv still reads its version.
        let e = proto(
            &[(".prototools", "proto = \"0.63.1\"\n")],
            &["proto", "devenv"],
        )
        .unwrap_err();
        assert!(
            matches!(e, Refused::Version { setup: "proto", .. }),
            "{e:?}"
        );
    }

    /// The bash [`bash`] names on the test's own PATH, each `bash` there
    /// run for its version.
    fn current_bash() -> Result<PathBuf, NoBash> {
        let path = std::env::var_os("PATH");
        bash(path.as_deref(), |bash| {
            let out = std::process::Command::new(bash)
                .args(BASH_VERSION)
                .output()
                .ok()?;
            out.status
                .success()
                .then(|| String::from_utf8_lossy(&out.stdout).into_owned())
        })
    }

    /// A bash that is never asked for: the chain has fewer than two
    /// commands.
    fn no_bash() -> Result<PathBuf, NoBash> {
        panic!("a bash was named for fewer than two commands")
    }

    /// The one command `commands` give, its bash the test's own, run with
    /// `PATH` alone in its environment: its exit code and what it printed.
    fn run(commands: &[&[&str]]) -> (Option<i32>, String) {
        let command = one_command(commands, current_bash).unwrap().unwrap();
        let out = std::process::Command::new("env")
            .arg("-i")
            .arg(format!("PATH={}", std::env::var("PATH").unwrap()))
            .args(&command)
            .output()
            .unwrap();
        (out.status.code(), String::from_utf8(out.stdout).unwrap())
    }

    /// A folder of the system's temporary folder for the test `name`, made
    /// empty, holding a `bash` for each of `held`, one that may be run
    /// where it is true, as `<name>/<folder>/bash`; the folder of each.
    fn bashes(name: &str, held: &[(&str, bool)]) -> Vec<PathBuf> {
        use std::os::unix::fs::PermissionsExt as _;
        let top = std::env::temp_dir().join(format!("sluice-setup-{name}-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&top);
        held.iter()
            .map(|(folder, runnable)| {
                let folder = top.join(folder);
                std::fs::create_dir_all(&folder).unwrap();
                let bash = folder.join("bash");
                std::fs::write(&bash, "").unwrap();
                let mode = if *runnable { 0o755 } else { 0o644 };
                std::fs::set_permissions(&bash, std::fs::Permissions::from_mode(mode)).unwrap();
                folder
            })
            .collect()
    }

    /// What a bash prints for [`BASH_VERSION`] at `version`.
    fn said(version: &str) -> String {
        format!(
            "GNU bash, version {version}(1)-release (aarch64-apple-darwin25)\n\
             Copyright (C) 2007 Free Software Foundation, Inc.\n"
        )
    }

    /// The bash named is the first on the PATH whose version is 4 or
    /// later, by its path: a bash 3.2 before it, as macOS's `/bin/bash`
    /// is where the system's folders come before Nix's, is passed over,
    /// and each folder of the PATH after the one named is not looked in.
    /// A folder that is not absolute, a `bash` that may not be run and a
    /// folder named twice are passed over unasked.
    #[test]
    fn the_first_bash_of_version_4_or_later_on_the_path_is_named() {
        let f = bashes(
            "first",
            &[
                ("old", true),
                ("unrunnable", false),
                ("current", true),
                ("later", true),
            ],
        );
        let (old, unrunnable, current, later) = (&f[0], &f[1], &f[2], &f[3]);
        let path = std::env::join_paths([
            Path::new("relative"),
            old.as_path(),
            unrunnable.as_path(),
            old.as_path(),
            current.as_path(),
            later.as_path(),
        ])
        .unwrap();
        let mut asked = Vec::new();
        let named = bash(Some(path.as_os_str()), |bash| {
            asked.push(bash.to_path_buf());
            Some(said(match bash.parent() {
                Some(p) if p == old => "3.2.57",
                _ => "5.2.37",
            }))
        });
        assert_eq!(named, Ok(current.join("bash")));
        assert_eq!(asked, [old.join("bash"), current.join("bash")]);
        std::fs::remove_dir_all(old.parent().unwrap()).unwrap();
    }

    /// A PATH with no bash of version 4 or later is refused, naming each
    /// `bash` on it and the version it named, or that it named none; a
    /// PATH with no `bash`, or no PATH, says there is none.
    #[test]
    fn a_path_with_no_current_bash_is_refused_naming_each_bash_and_its_version() {
        let f = bashes("none", &[("old", true), ("mute", true)]);
        let (old, mute) = (&f[0], &f[1]);
        let path = std::env::join_paths([old, mute]).unwrap();
        let e = bash(Some(path.as_os_str()), |bash| {
            (bash.parent() == Some(old.as_path())).then(|| said("3.2.57"))
        })
        .unwrap_err();
        assert_eq!(
            e.found,
            [
                (old.join("bash"), Some("3.2.57".to_owned())),
                (mute.join("bash"), None),
            ]
        );
        assert_eq!(
            e.to_string(),
            format!(
                "no bash of version 4 or later is on the run's PATH to source its toolchain: \
                 {}/bash is bash 3.2.57, {}/bash names no version",
                old.display(),
                mute.display()
            )
        );

        let empty = old.parent().unwrap().join("empty");
        std::fs::create_dir_all(&empty).unwrap();
        for path in [Some(empty.as_os_str()), None] {
            let e = bash(path, |_| panic!("no bash to ask")).unwrap_err();
            assert_eq!(e, NoBash { found: Vec::new() });
            assert_eq!(
                e.to_string(),
                "no bash is on the run's PATH to source its toolchain"
            );
        }
        std::fs::remove_dir_all(old.parent().unwrap()).unwrap();
    }

    /// A bash's version is read from the first line it printed: macOS's,
    /// nixpkgs', and words that name none.
    #[test]
    fn a_bashs_version_is_read_from_its_first_line() {
        assert_eq!(version_of(&said("3.2.57")).as_deref(), Some("3.2.57"));
        assert_eq!(
            version_of("GNU bash, version 5.3.3(1)-release (aarch64-apple-darwin)\n").as_deref(),
            Some("5.3.3")
        );
        for none in [
            "",
            "bash\n",
            "\nGNU bash, version 5.2.37\n",
            "version x.1\n",
        ] {
            assert_eq!(version_of(none), None, "{none:?}");
        }
    }

    #[test]
    fn a_chain_is_entered_in_order_each_inside_the_ones_before() {
        let chain = |names: &[&str]| -> Option<Vec<String>> {
            let setups: Vec<&Setup> = names.iter().map(|n| named(n).unwrap()).collect();
            entering(&setups, no_bash).unwrap()
        };
        let devenv = Some(vec!["devenv".to_owned(), "print-dev-env".to_owned()]);
        assert_eq!(chain(&["devenv", "proto"]), devenv);
        assert_eq!(chain(&["proto", "devenv"]), devenv);
        assert_eq!(chain(&["devenv"]), devenv);
        assert_eq!(chain(&["nix", "proto"]), None);
        assert_eq!(chain(&[]), None);

        // Two commands: the second runs with what the first printed in
        // effect, and the one command prints both, in order. The first's
        // words hold a `'`, which the crate quotes. They run in the bash
        // named, by its path, and its refusal is the one command's.
        let first: &[&str] = &["sh", "-c", "echo 'export A=1'"];
        let second: &[&str] = &["sh", "-c", "echo \"export B=$A$A\""];
        let at = PathBuf::from("/named/bin/bash");
        let command = one_command(&[first, second], || Ok::<_, NoBash>(at.clone()))
            .unwrap()
            .unwrap();
        assert_eq!(command[..2], ["/named/bin/bash", "-c"]);
        let none = NoBash { found: Vec::new() };
        assert_eq!(
            one_command(&[first, second], || Err(none.clone())),
            Err(none)
        );
        assert_eq!(
            run(&[first, second]),
            (Some(0), "export A=1\nexport B=11\n".into())
        );

        // A first command that fails fails the one command with its exit
        // code, and the second never runs.
        let fails: &[&str] = &["sh", "-c", "echo 'export A=1'; exit 3"];
        assert_eq!(run(&[fails, second]).0, Some(3));
    }

    #[test]
    fn a_resolved_chain_is_answered_in_one_form() {
        let chain = resolve(&["devenv", "proto"], tree(&[])).unwrap();
        let nix = "https://releases.nixos.org/nix/nix-2.36.0/";
        assert_eq!(
            serde_json::to_value(&chain).unwrap(),
            serde_json::json!([
                {
                    "name": "devenv",
                    "given_by": null,
                    "installs": [
                        {
                            "name": "nix",
                            "version": "2.36.0",
                            "archives": [
                                {
                                    "os": "linux",
                                    "arch": "x86_64",
                                    "url": format!("{nix}nix-2.36.0-x86_64-linux.tar.xz"),
                                    "sha256": "c4d1aed088f62aa729823cffa3269e880de6ce6102fecb8909f2821eedb2f2eb",
                                },
                                {
                                    "os": "linux",
                                    "arch": "aarch64",
                                    "url": format!("{nix}nix-2.36.0-aarch64-linux.tar.xz"),
                                    "sha256": "ee696971de946d311699f6dd639cccc8c6734aec9a061b8e205de0ce6515e5ae",
                                },
                                {
                                    "os": "macos",
                                    "arch": "aarch64",
                                    "url": format!("{nix}nix-2.36.0-aarch64-darwin.tar.xz"),
                                    "sha256": "0e1cadd91de1580f1c5c34d9004b65c6465f0eba055a33c203c305bf68c1e765",
                                },
                            ],
                        },
                        {
                            "name": "devenv",
                            "version": "2.4.0",
                            "archives": [
                                {
                                    "os": "linux",
                                    "arch": "x86_64",
                                    "store_path": "/nix/store/hjx1wsj7r5zgmzsj3fw9r5g4qafxhj45-devenv-2.4.0",
                                    "sha256": "963bea01138724aad2fc8a44fd2ba53eac63fed439059d483b530dc5d70025d1",
                                },
                                {
                                    "os": "linux",
                                    "arch": "aarch64",
                                    "store_path": "/nix/store/ipsch3mipk0f177354gsnw59lrn40fhp-devenv-2.4.0",
                                    "sha256": "f89db292b6cd324d723197d012a31e159ee8677175d3de9a7c3e924fb299e0eb",
                                },
                                {
                                    "os": "macos",
                                    "arch": "aarch64",
                                    "store_path": "/nix/store/gh411anz5b210m9az4f1n1pkb98mli35-devenv-2.4.0",
                                    "sha256": "0a5d9fdba4a4008da2428f083ab1351dbc9ba7799db4d16724b5b44d4636aa25",
                                },
                            ],
                        },
                    ],
                    "entering": ["devenv", "print-dev-env"],
                },
                {
                    "name": "proto",
                    "given_by": "devenv",
                    "installs": [],
                    "entering": null,
                },
            ])
        );
        // Each archive's keys in the answer's order, on one line.
        let line = serde_json::to_string(&chain[0].installs[1].archives[0]).unwrap();
        assert!(
            line.starts_with("{\"os\":\"linux\",\"arch\":\"x86_64\",\"store_path\":")
                && line.contains("\",\"sha256\":"),
            "{line}"
        );
    }

    /// The tables of a manifest that name dependencies, at its top or
    /// under a target, in either spelling Cargo reads.
    const TABLES: [&str; 5] = [
        "dependencies",
        "dev-dependencies",
        "dev_dependencies",
        "build-dependencies",
        "build_dependencies",
    ];

    /// Each dependency of the crate's own manifest, in every table of
    /// dependencies, with the table it is in.
    fn dependencies() -> Vec<(String, String, toml::Value)> {
        let path = concat!(env!("CARGO_MANIFEST_DIR"), "/Cargo.toml");
        let text = std::fs::read_to_string(path).unwrap();
        let manifest: toml::Table = text.parse().unwrap();
        let mut tables: Vec<(String, &toml::Value)> = TABLES
            .iter()
            .filter_map(|t| manifest.get(*t).map(|v| ((*t).to_owned(), v)))
            .collect();
        if let Some(targets) = manifest.get("target").and_then(|t| t.as_table()) {
            for (cfg, target) in targets {
                for t in TABLES {
                    if let Some(v) = target.get(t) {
                        tables.push((format!("target.{cfg}.{t}"), v));
                    }
                }
            }
        }
        let mut found = Vec::new();
        for (table, value) in tables {
            for (name, dep) in value.as_table().unwrap() {
                found.push((table.clone(), name.clone(), dep.clone()));
            }
        }
        found
    }

    #[test]
    fn the_setup_crate_takes_no_other_sluice_crate() {
        let found = dependencies();
        assert!(
            found
                .iter()
                .any(|(t, n, _)| t == "dependencies" && n == "toml"),
            "the manifest's dependencies are read: {found:?}"
        );
        for (table, name, dep) in &found {
            let package = dep.get("package").and_then(|p| p.as_str()).unwrap_or(name);
            assert!(
                !name.starts_with("sluice") && !package.starts_with("sluice"),
                "{table} names {name}, a crate of sluice's"
            );
            assert!(dep.get("path").is_none(), "{table} takes {name} by path");
        }
    }
}
