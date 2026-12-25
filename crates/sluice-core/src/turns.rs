//! A turn of a branch's queue over the records that sluice keeps today: the
//! branch is read, [`Machine`] decides on what was read, and the event it
//! answers is written into the records in one commit.

use anyhow::{anyhow, bail, Result};
use weir_decide::{Decide, Message};

use crate::line::Line;
use crate::machine::{Branch, BranchName, Change, Machine, Refusal, Request, Turn};
use crate::Sluice;

/// What a turn decided, and the branch with it.
pub(crate) struct Turned {
    /// Each change that it made, in order; none where nothing changed.
    pub changes: Vec<Change>,
    /// The branch as the turn leaves it.
    pub line: Line,
}

impl Sluice<'_> {
    /// Decide `request` over `line`, as `branch` was read, and write each
    /// change that it makes into `line`.
    fn decide_on(
        &self,
        branch: &str,
        line: &mut Line,
        request: Request,
    ) -> Result<std::result::Result<Vec<Change>, Refusal>> {
        let state = Branch {
            turn: Turn {
                at: self.now(),
                // Each write of a branch's records takes the version after
                // the one that it read, so no two events have one id.
                id: format!("{branch}@{}", line.version + 1),
                host: self.peer.name.clone(),
            },
            line: line.clone(),
        };
        let name = BranchName(branch.into());
        let decision = match Machine.decide(&name, &state, &Message::Request(request)) {
            Ok(decision) => decision,
            Err(refusal) => return Ok(Err(refusal)),
        };
        let mut changes = Vec::new();
        for event in decision.events() {
            event.apply(line);
            changes.extend(event.changes.iter().cloned());
        }
        Ok(Ok(changes))
    }

    /// What `request` comes to on `branch` as it reads now, with nothing
    /// written and no lock taken: one that is refused, or that changes
    /// nothing, is answered from this alone.
    pub(crate) fn weigh(
        &self,
        branch: &str,
        request: Request,
    ) -> Result<std::result::Result<Turned, Refusal>> {
        let mut line = self.read_line(branch)?;
        let decided = self.decide_on(branch, &mut line, request)?;
        Ok(decided.map(|changes| Turned { changes, line }))
    }

    /// One turn of `branch`, whose lock the caller holds: `request` is made
    /// from the branch as it is read, decided on that read, and written in
    /// one commit. A commit that the records refuse, since another write
    /// came first, is made again from a new read.
    pub(crate) fn turn(
        &self,
        branch: &str,
        mut request: impl FnMut(&Line) -> Result<Request>,
    ) -> Result<std::result::Result<Turned, Refusal>> {
        self.update(branch, |line| {
            let request = request(line)?;
            let decided = self.decide_on(branch, line, request)?;
            Ok(decided.map(|changes| Turned {
                changes,
                line: line.clone(),
            }))
        })
    }
}

/// A request was refused for what another kind of request is refused for,
/// which the function never does.
pub(crate) fn not_its_own<T>(branch: &str, refusal: &Refusal) -> Result<T> {
    bail!(anyhow!("{refusal}").context(format!("deciding a request of {branch}")))
}
