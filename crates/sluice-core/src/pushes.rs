//! The pushes that this host makes to a branch's remote. The store is told
//! what the remote said to each of them, and tells the other hosts of a
//! repository to which this one can not push. No event says any of it.

use anyhow::Result;
use sluice_seams::{Holder, Landed, Moved, Over, RemoteSaid, Rev, Taken};

use crate::Sluice;

impl Sluice<'_> {
    /// Notes what the remote said to a push to `branch`: a push that was not
    /// answered, or that failed whole, did not reach it.
    fn said<T>(
        &self,
        branch: &str,
        answer: Result<T>,
        of: impl FnOnce(&T) -> Option<RemoteSaid>,
    ) -> Result<T> {
        let said = answer.as_ref().map_or(Some(RemoteSaid::Unreached), of);
        if let Some(said) = said {
            if self.seams.branch.remote(branch)?.is_some() {
                self.seams.state.remote_said(branch, said)?;
            }
        }
        answer
    }

    /// Has the lead ref of `branch` name `by`.
    pub(crate) fn push_lead(&self, branch: &str, by: &Holder, over: Over<'_>) -> Result<Taken> {
        let answer = self.seams.branch.take_lead(branch, by, over);
        self.said(branch, answer, |taken| {
            Some(match taken {
                Taken::Named => RemoteSaid::LeadMoved,
                Taken::Held(_) => RemoteSaid::Answered,
                Taken::Refused(_) => RemoteSaid::LeadRefused,
                Taken::Unanswered(_) => RemoteSaid::Unreached,
            })
        })
    }

    /// The answer to a push that moves `branch` and its lead ref in one.
    pub(crate) fn push_moved(&self, branch: &str, answer: Result<Landed>) -> Result<Landed> {
        self.said(branch, answer, |landed| {
            Some(match landed {
                Landed::Moved => RemoteSaid::LeadMoved,
                // A refusal of the branch's move is the remote's answer.
                Landed::Elsewhere(_) | Landed::Lost(_) | Landed::Refused(_) => RemoteSaid::Answered,
                Landed::Unanswered(_) => RemoteSaid::Unreached,
            })
        })
    }

    /// Makes `branch` at `at`.
    pub(crate) fn push_new(&self, branch: &str, at: &Rev) -> Result<Moved> {
        let answer = self.seams.branch.make(branch, at);
        self.said(branch, answer, |_| Some(RemoteSaid::Answered))
    }

    /// Pushes a submitted head, where the remote lacks it.
    pub(crate) fn push_head(&self, branch: &str, head: &Rev) -> Result<()> {
        self.published(branch, self.seams.state.publish_head(branch, head))
    }

    /// Pushes the combination `id` at `rev`, where the remote lacks it.
    pub(crate) fn push_combination(&self, branch: &str, id: &str, rev: &Rev) -> Result<()> {
        self.published(branch, self.seams.state.publish_candidate(branch, id, rev))
    }

    /// Takes a submitted head from the remote, where it is there.
    pub(crate) fn drop_head(&self, branch: &str, head: &Rev) -> Result<()> {
        let answer = self.seams.state.unpublish_head(branch, head);
        // One that is not there was not asked for, so an answer says nothing.
        self.said(branch, answer, |()| None)
    }

    /// Takes the combination `id` from the remote, where it is there.
    pub(crate) fn drop_combination(&self, branch: &str, id: &str) -> Result<()> {
        let answer = self.seams.state.unpublish_candidate(branch, id);
        self.said(branch, answer, |()| None)
    }

    /// What is there already was not pushed, so the remote said nothing.
    fn published(&self, branch: &str, answer: Result<bool>) -> Result<()> {
        let answered = |pushed: &bool| pushed.then_some(RemoteSaid::Answered);
        self.said(branch, answer, answered).map(|_| ())
    }
}
