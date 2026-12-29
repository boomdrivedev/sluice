//! When two names of a ref are one ref on a host. git keeps a loose ref as a
//! file, so where a file system joins two spellings of a name, a write of the
//! one moves the other
//! (`the-protection-refuses-a-change-of-a-guarded-refs-value@0e772c166197`).

use unicode_normalization::UnicodeNormalization as _;

/// Which spellings of a ref's name the file system that keeps it joins.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum Spelling {
    /// None: each name is a ref of its own.
    #[default]
    Exact,
    /// The forms in which Unicode writes one letter: `é` as one character, or
    /// as `e` and its accent.
    Forms,
    /// Those forms, and a large letter with its small one.
    Letters,
}

impl Spelling {
    /// Whether two names that differ can be one ref.
    pub fn joins(self) -> bool {
        self != Spelling::Exact
    }

    /// The one text of every name that is `name` here.
    pub fn key(self, name: &str) -> String {
        match self {
            Spelling::Exact => name.to_string(),
            Spelling::Forms => name.nfd().collect(),
            Spelling::Letters => name.nfd().flat_map(small).nfd().collect(),
        }
    }

    /// Whether `a` and `b` are one name here.
    pub fn same(self, a: &str, b: &str) -> bool {
        a == b || (self.joins() && self.key(a) == self.key(b))
    }

    /// The branch that the ref `reference` is here, `None` for a ref that is
    /// no branch: the folders of a ref's name are joined as its last part is.
    pub fn branch(self, reference: &str) -> Option<&str> {
        let mut parts = reference.splitn(3, '/');
        let (refs, heads, branch) = (parts.next()?, parts.next()?, parts.next()?);
        (self.same(refs, "refs") && self.same(heads, "heads")).then_some(branch)
    }
}

/// `c` as each letter that a file system joins with it is written: small,
/// through its large form, so that `ß` and `SS` are one, and each form of a
/// sigma. The dotless `ı` stays a letter of its own.
fn small(c: char) -> impl Iterator<Item = char> {
    let own = (c == 'ı').then_some(c);
    let folded = own.is_none().then(|| {
        c.to_lowercase()
            .flat_map(char::to_uppercase)
            .flat_map(char::to_lowercase)
    });
    own.into_iter().chain(folded.into_iter().flatten())
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Each pair is one name on macOS's file system, as each was found there,
    /// and two where names are exact.
    #[test]
    fn names_that_differ_in_letters_are_one() {
        for (a, b) in [
            ("main", "Main"),
            ("bolt/x", "BOLT/X"),
            ("caf\u{e9}", "CAFE\u{301}"),
            ("stra\u{df}e", "STRASSE"),
            ("\u{df}", "\u{1e9e}"),
            ("\u{3c3}", "\u{3c2}"),
            ("s", "\u{17f}"),
            ("\u{fb01}", "fi"),
            ("\u{1fb3}", "\u{3b1}\u{3b9}"),
            ("i\u{307}", "\u{130}"),
        ] {
            assert!(Spelling::Letters.same(a, b), "{a:?} {b:?}");
            assert!(!Spelling::Exact.same(a, b), "{a:?} {b:?}");
        }
        for (a, b) in [
            ("main", "main2"),
            ("\u{131}", "i"),
            ("main", "ma\u{200c}in"),
            ("main", "m\u{430}in"),
        ] {
            assert!(!Spelling::Letters.same(a, b), "{a:?} {b:?}");
        }
    }

    /// Where the forms alone are joined, a large letter is not its small one.
    #[test]
    fn two_forms_of_a_letter_are_one_and_two_letters_are_not() {
        assert!(Spelling::Forms.same("caf\u{e9}", "cafe\u{301}"));
        assert!(!Spelling::Forms.same("caf\u{e9}", "CAF\u{c9}"));
    }

    /// A ref is a branch by the folders that it is kept in.
    #[test]
    fn a_ref_is_a_branch_by_its_folders() {
        for name in [
            "refs/Heads/main",
            "REFS/heads/main",
            "refs/head\u{17f}/main",
        ] {
            assert_eq!(Spelling::Letters.branch(name), Some("main"), "{name}");
            assert_eq!(Spelling::Exact.branch(name), None, "{name}");
        }
        assert_eq!(Spelling::Exact.branch("refs/heads/bolt/x"), Some("bolt/x"));
        assert_eq!(Spelling::Letters.branch("refs/tags/v1"), None);
        assert_eq!(Spelling::Letters.branch("HEAD"), None);
    }
}
