//! An event that the store does not take.

use std::fmt;

/// The store refused the event at `at` of a commit, in its own `words`, and
/// wrote none of the commit. The same event is refused each time, as one that
/// is too large, so nobody waits for it.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct EventRefused {
    /// The event's place in the commit, from 0.
    pub at: usize,
    /// The store's words.
    pub words: String,
}

impl fmt::Display for EventRefused {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "the store refused an event: {}", self.words)
    }
}

impl std::error::Error for EventRefused {}

/// The [`EventRefused`] that `e` is, or that caused it.
pub fn event_refused(e: &anyhow::Error) -> Option<&EventRefused> {
    e.chain().find_map(|c| c.downcast_ref::<EventRefused>())
}
