//! What was read of Git, of a runner or of a forge before a turn, by the
//! revision that it was read at. A reading that the branch has moved from is
//! made again, and nothing is decided on it.

use sluice_seams::Rev;

use super::Refusal;
use crate::line::Line;

/// The readings in a row that may go stale before their message is refused.
pub const READINGS: usize = 5;

/// Where a message's readings were made.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct ReadAt {
    /// The branch's revision that they were made at; none for a branch that
    /// is not there.
    pub tip: Option<Rev>,
    /// The revision that the branch's records held then. The records follow
    /// a push by hand only at the turn that finds it, so a tip that they do
    /// not hold yet is no older than they are.
    pub recorded: Option<Rev>,
    /// Which reading of its message this is, from 1.
    pub reading: usize,
}

impl ReadAt {
    /// Whether the branch that `line` holds has moved since: its records are
    /// at another revision than they were at, and not at the one read.
    pub fn is_stale(&self, line: &Line) -> bool {
        line.doc.base != self.recorded && line.doc.base != self.tip
    }

    /// Refuses a stale reading, which is to be made again; the last that may
    /// be is refused with what kept moving.
    pub fn check(&self, line: &Line) -> Result<(), Refusal> {
        match self.is_stale(line) {
            false => Ok(()),
            true => Err(self.moved(&line.branch)),
        }
    }

    /// The refusal of this reading, which `branch` moved from.
    pub fn moved(&self, branch: &str) -> Refusal {
        match self.reading < READINGS {
            true => Refusal::ReadAgain,
            false => Refusal::KeptMoving(branch.into()),
        }
    }
}
