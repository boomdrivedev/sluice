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
/// neither (`a-pool-names-the-setup-of-its-machines@0f8ba9b0548e`).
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
