//! The closed list of the acts that a decision can begin: each call to the
//! outside that can wait. weir runs them beside the queue, and their ends
//! come back to the function as messages
//! (`a-call-that-can-wait-never-holds-a-queue@86cf773b3995`).

use sluice_seams::{Contested, Rev, RunHandle};

use super::RunRef;

/// What an act is to do.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Job {
    /// Merge a submission's head onto what stands before it, in the clone
    /// alone.
    Merge(Merge),
    /// Make a run's place, and start its checks there.
    Run {
        /// The run.
        run: RunRef,
        /// The place.
        place: String,
    },
    /// Push a landing, leased on the revision it was decided on.
    Push {
        /// That revision.
        from: Rev,
        /// The revision that lands.
        to: Rev,
    },
    /// Fetch the branch, and the heads that are lacking here.
    Fetch,
    /// Start a pool's job for a run.
    Dispatch {
        /// The run.
        run: RunRef,
        /// The pool.
        pool: String,
        /// The run's title at the forge, by which it is found again.
        title: String,
    },
    /// Post a check run on a head.
    CheckRun {
        /// The head.
        head: Rev,
        /// The check run's name.
        name: String,
        /// What it says.
        says: String,
    },
    /// Post a comment on a pull request.
    Comment {
        /// The request's number.
        request: u64,
        /// What tells the comment from every other, in its text.
        mark: String,
        /// Its text.
        text: String,
    },
    /// Let a run's place go.
    Release {
        /// The run, where the place was one's.
        run: Option<RunRef>,
        /// The place.
        place: String,
    },
}

/// The merge that forms the next combination of a branch's queue.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Merge {
    /// The branch's revision that the combination stands on.
    pub on: Rev,
    /// Each submission before it in the combination, in order, with the
    /// revision that holds the work up to it.
    pub ahead: Vec<(u64, Rev)>,
    /// The submission.
    pub submission: u64,
    /// Its head.
    pub head: Rev,
}

impl Merge {
    /// The revision that the head is merged onto.
    pub fn onto(&self) -> &Rev {
        self.ahead.last().map_or(&self.on, |(_, rev)| rev)
    }

    /// The submissions of the combination, in order.
    pub fn submissions(&self) -> Vec<u64> {
        let ahead = self.ahead.iter().map(|(id, _)| *id);
        ahead.chain([self.submission]).collect()
    }
}

/// What an act came to.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Outcome {
    /// A merge made this revision.
    Merged(Rev),
    /// A merge met a conflict.
    Conflict {
        /// The files that both sides changed.
        paths: Vec<String>,
        /// The submissions that it meets.
        with: Vec<Contested>,
    },
    /// A run's checks began.
    Started {
        /// What the runner knows the run by.
        handle: RunHandle,
        /// When they began.
        since: String,
    },
    /// The branch holds this revision: a push moved it there, or a fetch
    /// read it.
    Holds(Option<Rev>),
    /// The forge or the remote took it, and names it so, where it names it.
    Taken(Option<String>),
    /// It was done, and has nothing to say.
    Done,
    /// It was refused, with these words.
    Refused(String),
}
