//! crates/sluice/dist.sh, the script of each archive's task, run from a
//! scratch copy of it in a tree with a `.prototools` of its own, with
//! stand-ins first on `PATH` for the tools it calls (`uname`, `zig`,
//! `cargo`, `cargo-zigbuild`, `readelf` and `otool`), and with cargo's home
//! and the target folder in the scratch folder (the change
//! `sluices-linux-archives-build-with-zig-from-its-pins`, design D7;
//! `the-linux-archives-build-with-zig-from-the-trees-pins@abbffdfad5ef`).
//! The stand-in cargo records the command it was given, the zig that
//! cargo-zigbuild was given and the toolchain and SDK a macOS build is
//! linked with, and writes the two binaries the script packs; the stand-in
//! sluice prints a revision line. The stand-in readelf and otool answer
//! what the test gives each binary. No test runs git or reaches the
//! network.

use crate::support;
use std::ffi::OsString;
use std::os::unix::fs::PermissionsExt as _;
use std::path::{Path, PathBuf};
use std::process::Command;

use weir_resident::children::{Call, Ended, Halt, Run};
use weir_resident::kit::Kit;

/// The releases the scratch tree's `.prototools` lists.
const ZIG: &str = "0.17.1";
const ZIGBUILD: &str = "0.24.1";

/// The script under test, as the tree holds it.
fn script() -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR")).join("dist.sh")
}

/// The libraries a macOS binary links where a test names none: the
/// system's own, under /usr/lib and /System, as `otool -L` lists them.
const SYSTEMS_LIBRARIES: [&str; 3] = [
    "/usr/lib/libiconv.2.dylib",
    "/System/Library/Frameworks/CoreFoundation.framework/Versions/A/CoreFoundation",
    "/usr/lib/libSystem.B.dylib",
];

/// The libiconv of Nix's that sluice-a70d071's macOS archive linked.
const NIXS_LIBICONV: &str =
    "/nix/store/ls125wfdax9gk2ryq7fgzrncpi6x5v2s-libiconv-115.100.1/lib/libiconv.2.dylib";

/// What a devenv shell on a Mac gives a build: Nix's SDK, its deployment
/// target, its clang wrapper as cc, and the link flags that put Nix's
/// libiconv on the link line.
const DEVENVS_SHELL: [(&str, &str); 7] = [
    (
        "SDKROOT",
        "/nix/store/rq88pmfxfl98jhzfhb46jvl0rl8nyd6g-apple-sdk-14.4/Platforms/MacOSX.platform/Developer/SDKs/MacOSX.sdk",
    ),
    (
        "DEVELOPER_DIR",
        "/nix/store/rq88pmfxfl98jhzfhb46jvl0rl8nyd6g-apple-sdk-14.4",
    ),
    ("MACOSX_DEPLOYMENT_TARGET", "14.0"),
    (
        "NIX_LDFLAGS",
        " -L/nix/store/ls125wfdax9gk2ryq7fgzrncpi6x5v2s-libiconv-115.100.1/lib",
    ),
    ("CC", "clang"),
    ("CXX", "clang++"),
    ("AR", "ar"),
];

/// A host as `uname -s` and `uname -m` name it.
#[derive(Clone, Copy)]
struct Host {
    system: &'static str,
    machine: &'static str,
}

const ARM64_LINUX: Host = Host {
    system: "Linux",
    machine: "aarch64",
};
const X86_64_LINUX: Host = Host {
    system: "Linux",
    machine: "x86_64",
};
const APPLE_SILICON: Host = Host {
    system: "Darwin",
    machine: "arm64",
};

/// A scratch tree for one run of dist.sh, in the kit's state folder: the
/// tree with its copy of the script and its `.prototools`, the stand-ins'
/// folder, cargo's home, the target folder and the log in which each
/// stand-in writes a line for each call.
struct Scratch {
    root: PathBuf,
}

impl Scratch {
    /// A scratch tree on `host`, whose stand-in zig answers `zig` and whose
    /// cargo-zigbuild on `PATH` answers `zigbuild`, with `.prototools`
    /// listing [`ZIG`] and [`ZIGBUILD`].
    fn new(kit: &Kit, host: Host, zig: &str, zigbuild: &str) -> Scratch {
        let s = Scratch {
            root: kit.state().join("dist"),
        };
        for folder in [
            s.tree().join("crates/sluice"),
            s.bin(),
            s.cargo_home(),
            s.home(),
            s.target(),
        ] {
            std::fs::create_dir_all(folder).unwrap();
        }
        std::fs::copy(script(), s.tree().join("crates/sluice/dist.sh")).unwrap();
        std::fs::write(
            s.tree().join(".prototools"),
            format!("moon = \"2.6.1\"\nrust = \"1.99.1\"\nzig = \"{ZIG}\"\n\"cargo:cargo-zigbuild\" = \"{ZIGBUILD}\"\n"),
        )
        .unwrap();
        std::fs::write(s.log(), "").unwrap();

        let log = s.log().display().to_string();
        s.stand_in(
            &s.bin(),
            "uname",
            &format!(
                "case $1 in -s) echo {} ;; -m) echo {} ;; *) exit 1 ;; esac\n",
                host.system, host.machine
            ),
        );
        let zig_path = s.bin().join("zig").display().to_string();
        s.stand_in(
            &s.bin(),
            "zig",
            &format!(
                "echo \"zig $*\" >> '{log}'\n\
                 case $1 in\n\
                 env) printf '.{{\\n    .zig_exe = \"%s\",\\n    .version = \"%s\",\\n}}\\n' '{zig_path}' '{zig}' ;;\n\
                 version) echo '{zig}' ;;\n\
                 *) exit 1 ;;\n\
                 esac\n"
            ),
        );
        s.zigbuild_in(&s.bin(), "cargo-zigbuild on PATH", zigbuild);
        s.stand_in(
            &s.bin(),
            "cargo",
            &format!(
                "echo \"cargo $*\" >> '{log}'\n\
                 echo \"env CARGO_ZIGBUILD_ZIG_PATH=${{CARGO_ZIGBUILD_ZIG_PATH:-}}\" >> '{log}'\n\
                 target=\n\
                 while [ $# -gt 0 ]; do\n\
                 \x20 case $1 in --target) target=$2; shift ;; esac\n\
                 \x20 shift\n\
                 done\n\
                 out=$CARGO_TARGET_DIR/$target/release\n\
                 mkdir -p \"$out\"\n\
                 printf '#!/bin/sh\\necho \"sluice revision 0123456789ab\"\\n' > \"$out/sluice\"\n\
                 printf '#!/bin/sh\\nexit 0\\n' > \"$out/wt-submit\"\n\
                 chmod 755 \"$out/sluice\" \"$out/wt-submit\"\n\
                 for v in {LINKED_BY}; do echo \"env $v=$(printenv $v)\" >> '{log}'; done\n"
            ),
        );
        let root = s.root.display().to_string();
        s.stand_in(
            &s.bin(),
            "readelf",
            &format!(
                "echo \"readelf $*\" >> '{log}'\n\
                 name=${{2##*/}}\n\
                 echo 'Program Headers:'\n\
                 echo '  LOAD           0x0000000000000000 0x0000000000000000'\n\
                 [ ! -e '{root}/interp-'\"$name\" ] ||\n\
                 \x20 echo '  INTERP         0x0000000000000238 0x0000000000400238'\n"
            ),
        );
        s.stand_in(
            &s.bin(),
            "otool",
            &format!(
                "echo \"otool $*\" >> '{log}'\n\
                 name=${{2##*/}}\n\
                 echo \"$2:\"\n\
                 cat '{root}/links-'\"$name\" 2>/dev/null || cat '{root}/links'\n"
            ),
        );
        s.write_links("", &SYSTEMS_LIBRARIES);
        s
    }

    /// Has the stand-in otool list `libraries` for the binary `name`, or
    /// for every binary given no list of its own where `name` is empty.
    fn write_links(&self, name: &str, libraries: &[&str]) {
        let file = if name.is_empty() {
            "links".to_string()
        } else {
            format!("links-{name}")
        };
        let lines: String = libraries
            .iter()
            .map(|l| format!("\t{l} (compatibility version 1.0.0, current version 1.0.0)\n"))
            .collect();
        std::fs::write(self.root.join(file), lines).unwrap();
    }

    /// Has the stand-in readelf list a program interpreter for the binary
    /// `name`.
    fn write_interpreter(&self, name: &str) {
        std::fs::write(self.root.join(format!("interp-{name}")), "").unwrap();
    }

    fn tree(&self) -> PathBuf {
        self.root.join("tree")
    }

    fn bin(&self) -> PathBuf {
        self.root.join("bin")
    }

    fn cargo_home(&self) -> PathBuf {
        self.root.join("cargo-home")
    }

    fn home(&self) -> PathBuf {
        self.root.join("home")
    }

    fn target(&self) -> PathBuf {
        self.root.join("target")
    }

    fn log(&self) -> PathBuf {
        self.root.join("calls.log")
    }

    /// The archive dist.sh packs for `system`.
    fn archive(&self, system: &str) -> PathBuf {
        self.tree()
            .join(format!("crates/sluice/dist/sluice-{system}.tar.gz"))
    }

    /// Writes `body` as the shell script `name` in `folder`.
    fn stand_in(&self, folder: &Path, name: &str, body: &str) {
        let path = folder.join(name);
        std::fs::write(&path, format!("#!/bin/sh\n{body}")).unwrap();
        std::fs::set_permissions(&path, std::fs::Permissions::from_mode(0o755)).unwrap();
    }

    /// A stand-in cargo-zigbuild in `folder`, which the log calls `what`
    /// and which answers `release`.
    fn zigbuild_in(&self, folder: &Path, what: &str, release: &str) {
        let log = self.log().display().to_string();
        self.stand_in(
            folder,
            "cargo-zigbuild",
            &format!(
                "echo \"{what} $*\" >> '{log}'\n\
                 case $1 in --version) echo 'cargo-zigbuild {release}' ;; *) exit 1 ;; esac\n"
            ),
        );
    }

    /// Runs `sh crates/sluice/dist.sh <system>` in the tree through the
    /// kit's children, with the stand-ins first on `PATH` and cargo's
    /// home, the home and the target folder in the scratch folder.
    fn run(&self, kit: &Kit, system: &str) -> Ended {
        self.run_in(kit, system, &[])
    }

    /// [`Scratch::run`], with `shell` in the script's environment as well.
    fn run_in(&self, kit: &Kit, system: &str, shell: &[(&str, &str)]) -> Ended {
        let mut path = OsString::from(self.bin());
        if let Some(rest) = std::env::var_os("PATH") {
            path.push(":");
            path.push(rest);
        }
        let mut command = Command::new("sh");
        command
            .args(["crates/sluice/dist.sh", system])
            .current_dir(self.tree())
            .env_clear()
            .env("PATH", path)
            .env("HOME", self.home())
            .env("CARGO_HOME", self.cargo_home())
            .env("CARGO_TARGET_DIR", self.target())
            .envs(shell.iter().copied());
        let children = tokio::runtime::Handle::current().block_on(kit.children());
        Run::output(
            &children,
            Call::new("dist.sh", command, sluice::programs::LONGEST),
            &Halt::default(),
        )
        .unwrap_or_else(|e| panic!("dist.sh did not run: {e}"))
    }

    /// The lines the stand-ins wrote, one for each call, in order.
    fn calls(&self) -> Vec<String> {
        std::fs::read_to_string(self.log())
            .unwrap()
            .lines()
            .map(str::to_string)
            .collect()
    }

    /// The calls of the stand-in named `name`.
    fn calls_of(&self, name: &str) -> Vec<String> {
        self.calls()
            .into_iter()
            .filter(|c| c.starts_with(&format!("{name} ")))
            .collect()
    }

    /// The names in the archive dist.sh packed for `system`, read by tar
    /// through the kit's children.
    fn packed(&self, kit: &Kit, system: &str) -> Vec<String> {
        let mut command = Command::new("tar");
        command.arg("-tzf").arg(self.archive(system));
        let children = tokio::runtime::Handle::current().block_on(kit.children());
        let ended = Run::output(
            &children,
            Call::new("tar", command, sluice::programs::LONGEST),
            &Halt::default(),
        )
        .unwrap();
        assert!(
            ended.status.is_some_and(|s| s.success()),
            "{}",
            said(&ended)
        );
        let mut names: Vec<String> = String::from_utf8_lossy(&ended.stdout)
            .lines()
            .map(str::to_string)
            .collect();
        names.sort();
        names
    }
}

/// The variables the stand-in cargo records: what links a macOS build.
const LINKED_BY: &str = "SDKROOT DEVELOPER_DIR MACOSX_DEPLOYMENT_TARGET NIX_LDFLAGS CC CXX AR CARGO_TARGET_AARCH64_APPLE_DARWIN_LINKER";

/// What a run printed, its output and its errors, for a failed assert.
fn said(ended: &Ended) -> String {
    format!(
        "exit {:?}\n--- stdout\n{}--- stderr\n{}",
        ended.status,
        String::from_utf8_lossy(&ended.stdout),
        String::from_utf8_lossy(&ended.stderr)
    )
}

fn passed(ended: &Ended) -> bool {
    ended.status.is_some_and(|s| s.success())
}

/// On an arm64 Linux host the archive for `aarch64-linux` builds with
/// `cargo zigbuild`, given the zig that `zig env` names; on an
/// Apple-silicon Mac the archive for `aarch64-darwin` builds with `cargo
/// build`, which asks nothing of zig. Each packs `sluice` and `wt-submit`.
#[test]
fn the_cargo_command_of_each_system() {
    support::in_kit(|kit| {
        let linux = Scratch::new(&kit, ARM64_LINUX, ZIG, ZIGBUILD);
        let ended = linux.run(&kit, "aarch64-linux");
        assert!(passed(&ended), "{}", said(&ended));
        assert_eq!(
            linux.calls_of("cargo"),
            ["cargo zigbuild --release --locked -p sluice --target aarch64-unknown-linux-musl"],
            "{:?}",
            linux.calls()
        );
        let zig = linux.bin().join("zig").display().to_string();
        assert!(
            linux
                .calls()
                .contains(&format!("env CARGO_ZIGBUILD_ZIG_PATH={zig}")),
            "{:?}",
            linux.calls()
        );
        assert_eq!(linux.calls_of("readelf").len(), 2, "{:?}", linux.calls());
        assert!(linux.calls_of("otool").is_empty(), "{:?}", linux.calls());
        assert_eq!(linux.packed(&kit, "aarch64-linux"), ["sluice", "wt-submit"]);
        std::fs::remove_dir_all(&linux.root).unwrap();

        let mac = Scratch::new(&kit, APPLE_SILICON, ZIG, ZIGBUILD);
        let ended = mac.run(&kit, "aarch64-darwin");
        assert!(passed(&ended), "{}", said(&ended));
        assert_eq!(
            mac.calls_of("cargo"),
            ["cargo build --release --locked -p sluice --target aarch64-apple-darwin"],
            "{:?}",
            mac.calls()
        );
        assert!(
            mac.calls()
                .contains(&"env CARGO_ZIGBUILD_ZIG_PATH=".to_string()),
            "{:?}",
            mac.calls()
        );
        for asked in ["zig", "cargo-zigbuild", "readelf"] {
            assert!(mac.calls_of(asked).is_empty(), "{:?}", mac.calls());
        }
        assert_eq!(mac.calls_of("otool").len(), 2, "{:?}", mac.calls());
        assert_eq!(mac.packed(&kit, "aarch64-darwin"), ["sluice", "wt-submit"]);
    });
}

/// In a devenv shell, which names Nix's SDK, Nix's clang wrapper as cc and
/// link flags that put Nix's libiconv first, the macOS build runs with
/// Apple's cc, c++ and ar, Apple's cc as its linker, and none of the
/// shell's SDK, deployment target or link flags, so it links the SDK's
/// libraries that xcode-select names.
#[test]
fn a_macos_build_links_with_apples_toolchain_and_not_the_shells() {
    support::in_kit(|kit| {
        let s = Scratch::new(&kit, APPLE_SILICON, ZIG, ZIGBUILD);
        let ended = s.run_in(&kit, "aarch64-darwin", &DEVENVS_SHELL);
        assert!(passed(&ended), "{}", said(&ended));
        let linked: Vec<String> = s
            .calls()
            .into_iter()
            .filter(|c| {
                LINKED_BY
                    .split(' ')
                    .any(|v| c.starts_with(&format!("env {v}=")))
            })
            .collect();
        assert_eq!(
            linked,
            [
                "env SDKROOT=",
                "env DEVELOPER_DIR=",
                "env MACOSX_DEPLOYMENT_TARGET=",
                "env NIX_LDFLAGS=",
                "env CC=/usr/bin/cc",
                "env CXX=/usr/bin/c++",
                "env AR=/usr/bin/ar",
                "env CARGO_TARGET_AARCH64_APPLE_DARWIN_LINKER=/usr/bin/cc",
            ],
            "{:?}",
            s.calls()
        );
        assert_eq!(s.packed(&kit, "aarch64-darwin"), ["sluice", "wt-submit"]);
    });
}

/// Where `otool -L` names a library under /nix/store for a macOS binary,
/// as it did for sluice-a70d071's, dist.sh fails naming the binary and
/// the library, in timber's dist.sh's words, and packs nothing
/// (`every-family-tool-has-a-command-line-for-each-system-and-a-site@1c08e84c50cd`).
#[test]
fn a_macos_binary_that_links_a_nix_library_is_refused() {
    support::in_kit(|kit| {
        let s = Scratch::new(&kit, APPLE_SILICON, ZIG, ZIGBUILD);
        s.write_links(
            "sluice",
            &[
                NIXS_LIBICONV,
                "/System/Library/Frameworks/CoreFoundation.framework/Versions/A/CoreFoundation",
                "/usr/lib/libSystem.B.dylib",
            ],
        );
        let ended = s.run(&kit, "aarch64-darwin");
        assert!(!passed(&ended), "{}", said(&ended));
        assert_eq!(
            String::from_utf8_lossy(&ended.stderr),
            format!(
                "dist: sluice for aarch64-darwin links {NIXS_LIBICONV} where a macOS archive's \
                 binary links only the system's libraries, under /usr/lib and /System\n"
            ),
            "{}",
            said(&ended)
        );
        assert!(!s.archive("aarch64-darwin").exists());
    });
}

/// Where readelf names a program interpreter for a Linux binary, dist.sh
/// fails naming the binary, in timber's dist.sh's words, and packs
/// nothing.
#[test]
fn a_linux_binary_that_asks_for_an_interpreter_is_refused() {
    support::in_kit(|kit| {
        let s = Scratch::new(&kit, X86_64_LINUX, ZIG, ZIGBUILD);
        s.write_interpreter("wt-submit");
        let ended = s.run(&kit, "x86_64-linux");
        assert!(!passed(&ended), "{}", said(&ended));
        assert_eq!(
            String::from_utf8_lossy(&ended.stderr),
            "dist: wt-submit for x86_64-linux asks for a program interpreter, where a Linux \
             archive's binary is static\n",
            "{}",
            said(&ended)
        );
        assert!(s.calls_of("otool").is_empty(), "{:?}", s.calls());
        assert!(!s.archive("x86_64-linux").exists());
    });
}

/// Where the zig that dist.sh would run for `x86_64-linux` answers
/// `0.16.0` and `.prototools` lists `0.17.1`, it fails naming both, runs no
/// cargo and packs nothing.
#[test]
fn a_zig_other_than_the_one_listed_builds_nothing() {
    support::in_kit(|kit| {
        let s = Scratch::new(&kit, X86_64_LINUX, "0.16.0", ZIGBUILD);
        let ended = s.run(&kit, "x86_64-linux");
        assert!(!passed(&ended), "{}", said(&ended));
        let errors = String::from_utf8_lossy(&ended.stderr);
        for release in [ZIG, "0.16.0"] {
            assert!(errors.contains(release), "{}", said(&ended));
        }
        assert!(s.calls_of("cargo").is_empty(), "{:?}", s.calls());
        assert!(!s.tree().join("crates/sluice/dist").exists());
    });
}

/// Where `PATH` holds the cargo-zigbuild release that `.prototools` lists
/// and cargo's home holds another, which `cargo zigbuild` would run first,
/// dist.sh asks the one in cargo's home, fails naming both releases, runs
/// no cargo and packs nothing.
#[test]
fn a_cargo_zigbuild_in_cargos_home_other_than_the_one_listed_builds_nothing() {
    support::in_kit(|kit| {
        let s = Scratch::new(&kit, X86_64_LINUX, ZIG, ZIGBUILD);
        let home_bin = s.cargo_home().join("bin");
        std::fs::create_dir_all(&home_bin).unwrap();
        s.zigbuild_in(&home_bin, "cargo-zigbuild in cargo's home", "0.23.0");
        let ended = s.run(&kit, "x86_64-linux");
        assert!(!passed(&ended), "{}", said(&ended));
        let errors = String::from_utf8_lossy(&ended.stderr);
        for release in [ZIGBUILD, "0.23.0"] {
            assert!(errors.contains(release), "{}", said(&ended));
        }
        assert_eq!(
            s.calls_of("cargo-zigbuild"),
            ["cargo-zigbuild in cargo's home --version"],
            "{:?}",
            s.calls()
        );
        assert!(s.calls_of("cargo").is_empty(), "{:?}", s.calls());
        assert!(!s.tree().join("crates/sluice/dist").exists());
    });
}
