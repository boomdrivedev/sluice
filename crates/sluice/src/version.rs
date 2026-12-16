//! sluice's version, which the package that installed it names and no file
//! of the tree carries
//! (`a-tool-reads-its-version-from-the-package-that-installed-it`,
//! `no-file-of-a-tree-carries-a-version`): the file `sluice.version` in the
//! folder of the running executable, the path resolved through every link.
//! The flake's `withVersion` writes it, as the installer of a release's
//! archive does: the setup skill's install, and each pool's install of the
//! release its workflow or stack pins. A release's archive itself holds no
//! version, as timber packs a file as its own bytes. A sluice whose package
//! writes none has no version. `sluice` and `wt-submit` read the same file, since one package
//! installs both.

use std::fmt;
use std::path::Path;
use std::sync::OnceLock;

/// The file beside the executable that names its version.
pub const FILE: &str = "sluice.version";

/// A release of sluice: three release numbers, compared in order.
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub struct Version([u64; 3]);

impl Version {
    /// The release `major.minor.patch`.
    pub const fn new(major: u64, minor: u64, patch: u64) -> Version {
        Version([major, minor, patch])
    }

    /// `text` as three release numbers, dot-separated, each digits alone;
    /// `None` for anything else.
    pub fn parse(text: &str) -> Option<Version> {
        let number = |p: &str| {
            let digits = !p.is_empty() && p.bytes().all(|b| b.is_ascii_digit());
            digits.then(|| p.parse().ok()).flatten()
        };
        let mut parts = text.split('.');
        let numbers = [
            number(parts.next()?)?,
            number(parts.next()?)?,
            number(parts.next()?)?,
        ];
        parts.next().is_none().then_some(Version(numbers))
    }
}

impl fmt::Display for Version {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        let [major, minor, patch] = self.0;
        write!(f, "{major}.{minor}.{patch}")
    }
}

/// The version that the package of the executable at `exe` names: the one
/// line of `sluice.version` in the folder that `exe` resolves to through
/// every link, a trailing newline allowed. No file, or anything else in
/// it, is no version.
pub fn beside(exe: &Path) -> Option<Version> {
    let exe = std::fs::canonicalize(exe).ok()?;
    let text = std::fs::read_to_string(exe.parent()?.join(FILE)).ok()?;
    Version::parse(text.strip_suffix('\n').unwrap_or(&text))
}

/// The running sluice's version, read once per process.
pub fn own() -> Option<&'static Version> {
    static OWN: OnceLock<Option<Version>> = OnceLock::new();
    OWN.get_or_init(|| std::env::current_exe().ok().and_then(|exe| beside(&exe)))
        .as_ref()
}

#[cfg(test)]
mod tests {
    use super::*;

    /// An executable in `dir`, `sluice`, with `version` beside it where
    /// one is given.
    fn executable(dir: &Path, version: Option<&str>) -> std::path::PathBuf {
        std::fs::create_dir_all(dir).unwrap();
        let exe = dir.join("sluice");
        std::fs::write(&exe, "").unwrap();
        if let Some(version) = version {
            std::fs::write(dir.join(FILE), version).unwrap();
        }
        exe
    }

    /// The version is read beside the executable, and beside the file a
    /// link resolves to, never beside the link.
    #[test]
    fn a_version_is_read_beside_the_executable_through_links() {
        crate::in_kit(|kit, _| {
            let exe = executable(&kit.state().join("package"), Some("9.8.7\n"));
            assert_eq!(beside(&exe), Version::parse("9.8.7"));
            assert_eq!(beside(&exe).unwrap().to_string(), "9.8.7");

            let elsewhere = kit.state().join("bin");
            std::fs::create_dir_all(&elsewhere).unwrap();
            std::fs::write(elsewhere.join(FILE), "1.2.3\n").unwrap();
            let link = elsewhere.join("sluice");
            std::os::unix::fs::symlink(&exe, &link).unwrap();
            assert_eq!(beside(&link), Version::parse("9.8.7"));
        });
    }

    /// Only one line of three release numbers is a version.
    #[test]
    fn anything_but_three_release_numbers_is_no_version() {
        crate::in_kit(|kit, _| {
            for (i, text) in ["9.8", "9.8.7.6", "v9.8.7", "9.8.7-pre.1", "", "9.8.7\n\n"]
                .into_iter()
                .enumerate()
            {
                let exe = executable(&kit.state().join(i.to_string()), Some(text));
                assert_eq!(beside(&exe), None, "{text:?}");
            }
            let exe = executable(&kit.state().join("none"), None);
            assert_eq!(beside(&exe), None, "no file");
            assert_eq!(beside(&kit.state().join("missing")), None, "no executable");
            assert!(Version::parse("0.10.0") > Version::parse("0.9.0"));
        });
    }
}
