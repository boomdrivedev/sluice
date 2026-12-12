//! sluice's versions as a command and the host process compare them in
//! `hello`, so a newer command has an older host process hand over
//! (`a-newer-command-replaces-an-older-host-process`). A sluice's version is
//! its package's, and a sluice whose package names none counts older than
//! every version
//! (`a-tool-reads-its-version-from-the-package-that-installed-it`): it asks
//! no host process to hand over or to end, uses the one that answers as it
//! is, and starts one only where no versioned sluice has run.

use crate::version::Version;

/// Whether `version` is older than `own`: no version is older than every
/// version and as old as another of none; two versions compare by their
/// release numbers.
pub fn older(version: Option<&Version>, own: Option<&Version>) -> bool {
    version < own
}

/// How words name sluice `version`, built from `revision`: `sluice
/// <version>`, or a sluice of no version, naming its revision.
pub fn naming(version: Option<&Version>, revision: &str) -> String {
    match version {
        Some(v) => format!("sluice {v}"),
        None => format!("a sluice of no version (revision {revision})"),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Versions compare as release numbers; no version is older than every
    /// version, and as old as another of none.
    #[test]
    fn versions_compare_as_release_numbers() {
        let v = |text: &str| Version::parse(text).unwrap();
        let (old, new) = (v("0.51.0"), v("0.52.0"));
        assert!(older(Some(&v("0.9.0")), Some(&v("0.10.0"))));
        assert!(!older(Some(&v("0.10.0")), Some(&v("0.9.0"))));
        assert!(older(Some(&v("0.0.0")), Some(&new)));
        assert!(older(Some(&old), Some(&new)));
        assert!(!older(Some(&new), Some(&old)));
        assert!(!older(Some(&new), Some(&new)));
        assert!(
            older(None, Some(&v("0.0.0"))),
            "none is older than every version"
        );
        assert!(older(None, Some(&new)));
        assert!(!older(Some(&old), None), "no version is older than none");
        assert!(!older(None, None), "two nones are as old as each other");
        assert_eq!(naming(Some(&new), "8d41b7c"), "sluice 0.52.0");
        assert_eq!(
            naming(None, "8d41b7c"),
            "a sluice of no version (revision 8d41b7c)"
        );
    }
}
