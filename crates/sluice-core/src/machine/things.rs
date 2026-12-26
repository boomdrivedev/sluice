//! The names of what the machine decides on.

use std::fmt;

use super::wire::run_id;
use super::RunRef;

/// A branch of a repository, and the client id of the store that alone
/// keeps it, for a branch with no remote.
#[derive(Clone, Debug, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub struct BranchKey {
    pub repository: String,
    pub owner: Option<String>,
    pub branch: String,
}

impl BranchKey {
    /// A branch that has a remote.
    pub fn with_remote(repository: &str, branch: &str) -> BranchKey {
        BranchKey {
            repository: repository.into(),
            owner: None,
            branch: branch.into(),
        }
    }

    /// A branch with no remote, which the store of the client `owner` alone
    /// keeps.
    pub fn with_no_remote(repository: &str, owner: &str, branch: &str) -> BranchKey {
        BranchKey {
            repository: repository.into(),
            owner: Some(owner.into()),
            branch: branch.into(),
        }
    }
}

impl fmt::Display for BranchKey {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "{} {}", self.repository, self.branch)
    }
}

/// The name of `run` as the store's events say it.
pub fn run_name(run: &RunRef) -> String {
    run_id(run).0
}
