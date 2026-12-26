//! A result that no signature can hold.

use std::fmt;

/// The result of one check is larger by itself than a signed statement may
/// be, in the profile's words, which name the check and the size. Nothing
/// was signed, and the same result is refused each time, so the core ends
/// the run with no result and never tries the same again.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct ResultTooLarge(pub String);

impl fmt::Display for ResultTooLarge {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(&self.0)
    }
}

impl std::error::Error for ResultTooLarge {}

/// The [`ResultTooLarge`] that `e` is, or that caused it.
pub fn result_too_large(e: &anyhow::Error) -> Option<&ResultTooLarge> {
    e.chain().find_map(|c| c.downcast_ref::<ResultTooLarge>())
}
