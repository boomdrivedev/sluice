//! What another tool names in the middle of work, such as a test. Such a name
//! stops nothing: one that the store's forms can not hold is made into one
//! that they can where it enters, and only names that this gave are compared.

use sha2::{Digest, Sha256};
use weir_words::{Held, Known};

/// The most characters of a name.
pub const NAME: usize = 500;

/// The characters of the digest's start that ends a changed name, with the
/// space before it.
const DIGEST: usize = 9;

/// `raw` as the store keeps it. One that fits stays as it is. In another each
/// path and each secret has its stand-in, each line break is a space, and the
/// start of the whole raw name's digest follows, so two names stay two. A name
/// that this gave comes out unchanged.
pub fn name(raw: &str) -> String {
    if raw.trim().is_empty() {
        return "unnamed".into();
    }
    let breaks = |c: char| c.is_control() || matches!(c, '\u{2028}' | '\u{2029}');
    let held = [Held::Secret, Held::Path];
    let fits = raw.chars().count() <= NAME
        && !raw.contains(breaks)
        && !raw.starts_with('/')
        && !held.into_iter().any(|held| weir_words::holds(raw, held));
    if fits {
        return raw.into();
    }
    let clean = weir_words::clean(raw, &Known::default()).words;
    let clean = clean.replace(breaks, " ");
    let clean = clean.trim_start_matches('/');
    let short: String = clean.chars().take(NAME - DIGEST).collect();
    let digest = Sha256::digest(raw.as_bytes());
    let start: String = digest[..4].iter().map(|b| format!("{b:02x}")).collect();
    format!("{short} {start}")
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_name_is_one_that_the_store_takes_and_two_stay_two() {
        let long = "x".repeat(NAME + 1);
        let longer = "x".repeat(NAME + 2);
        let of = [
            "reads[/Users/ann/x.csv]",
            "reads[/Users/ann/y.csv]",
            "/x",
            "a\nb",
            "a\r\nb",
            &long,
            &longer,
        ];
        let named: Vec<String> = of.iter().map(|raw| name(raw)).collect();
        for (n, raw) in named.iter().zip(of) {
            assert_ne!(n, raw);
            assert_eq!(*n, name(n), "it stays as it is");
            assert!(n.chars().count() <= NAME && !n.contains('\n') && !n.starts_with('/'));
        }
        let two: std::collections::BTreeSet<_> = named.iter().collect();
        assert_eq!(two.len(), of.len(), "{named:?}");
        assert!(named[0].starts_with("reads[<path>] "), "{named:?}");
        let most = "x".repeat(NAME);
        for fits in ["t::own", "of_aB3aB3aB3aB3aB3aB3aB3aB3aB3aB3aB3aB3", &most] {
            assert_eq!(name(fits), fits);
        }
        assert_eq!(name(""), "unnamed");
    }
}
