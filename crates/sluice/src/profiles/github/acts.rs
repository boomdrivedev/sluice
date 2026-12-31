//! What intake writes to a forge as acts of the branch: each check run and
//! each comment begins with an event of the branch's queue and ends with one
//! (`an-act-with-no-recorded-end-is-looked-at-before-it-is-repeated@a7a4a351f5bc`).
//! Whoever posts one first reads what the forge holds, by the check's name
//! or by the marker in a comment, so one that a stopped host left is found.

use std::cell::RefCell;

use anyhow::{anyhow, Result};
use chrono::{DateTime, Utc};
use sluice_core::machine::act::Begin;
use sluice_core::Sluice;
use sluice_seams::{ActCame, ActKind};

use super::app::Repo;
use super::forge::{
    Check, Comment, Forge, Listed, Posted, Posting, Pull, Request, Review, Timeline,
};

/// A forge whose check runs and comments are acts of a branch.
pub(super) struct Acting<'a> {
    pub forge: &'a dyn Forge,
    pub sluice: &'a Sluice<'a>,
    pub branch: &'a str,
}

impl Acting<'_> {
    /// `call` as an act on `target`; `id` gives the forge's id of what it
    /// made.
    fn act<T>(
        &self,
        kind: ActKind,
        target: String,
        id: impl Fn(&T) -> Option<String>,
        call: impl Fn() -> Result<T>,
    ) -> Result<T> {
        let answer = RefCell::new(None);
        let begin = Begin { kind, target };
        self.sluice.act(self.branch, &begin, &|| {
            let called = call();
            let came = match &called {
                Ok(made) => ActCame {
                    forge_id: id(made),
                    ..ActCame::done()
                },
                Err(e) if sluice_seams::unanswered(e) => ActCame::unknown(format!("{e:#}")),
                Err(e) => ActCame::failed(format!("{e:#}")),
            };
            *answer.borrow_mut() = Some(called);
            Ok(came)
        })?;
        let answer = answer.into_inner();
        answer.unwrap_or_else(|| {
            let on = &begin.target;
            Err(anyhow!(
                "{on} was being written already; the next pass reads it"
            ))
        })
    }
}

impl Forge for Acting<'_> {
    fn login(&self, repo: &Repo) -> Result<String> {
        self.forge.login(repo)
    }

    fn open_pulls(&self, repo: &Repo) -> Result<Vec<Pull>> {
        self.forge.open_pulls(repo)
    }

    fn pulls(&self, repo: &Repo, base: &str) -> Result<Vec<Pull>> {
        self.forge.pulls(repo, base)
    }

    fn listed(&self, repo: &Repo) -> Result<Listed> {
        self.forge.listed(repo)
    }

    fn requests(&self, repo: &Repo, base: &str) -> Result<Vec<Request>> {
        self.forge.requests(repo, base)
    }

    fn pull(&self, repo: &Repo, number: u64) -> Result<Option<Pull>> {
        self.forge.pull(repo, number)
    }

    fn reviews(&self, repo: &Repo, number: u64) -> Result<Vec<Review>> {
        self.forge.reviews(repo, number)
    }

    fn checks(&self, repo: &Repo, rev: &str) -> Result<Vec<Check>> {
        self.forge.checks(repo, rev)
    }

    fn timeline(&self, repo: &Repo, number: u64) -> Result<Timeline> {
        self.forge.timeline(repo, number)
    }

    fn login_may_push(&self, repo: &Repo, login: &str) -> Result<bool> {
        self.forge.login_may_push(repo, login)
    }

    fn described_by_another(&self, repo: &Repo, number: u64) -> Result<bool> {
        self.forge.described_by_another(repo, number)
    }

    fn at_head(&self, repo: &Repo, head_ref: &str, rev: &str) -> Result<Vec<Pull>> {
        self.forge.at_head(repo, head_ref, rev)
    }

    fn arrived(&self, repo: &Repo, branch: &str, rev: &str) -> Result<Option<DateTime<Utc>>> {
        self.forge.arrived(repo, branch, rev)
    }

    fn posted_all(&self, repo: &Repo, rev: &str) -> Result<Vec<Posted>> {
        self.forge.posted_all(repo, rev)
    }

    fn post_named(
        &self,
        repo: &Repo,
        rev: &str,
        name: &str,
        existing: Option<u64>,
        posting: &Posting,
    ) -> Result<u64> {
        self.act(
            ActKind::CheckRun,
            rev.to_string(),
            |id: &u64| Some(id.to_string()),
            || self.forge.post_named(repo, rev, name, existing, posting),
        )
    }

    fn comment_list(&self, repo: &Repo, number: u64) -> Result<Vec<Comment>> {
        self.forge.comment_list(repo, number)
    }

    fn comment(&self, repo: &Repo, number: u64, body: &str) -> Result<u64> {
        self.act(
            ActKind::Comment,
            format!("pull/{number}"),
            |id: &u64| Some(id.to_string()),
            || self.forge.comment(repo, number, body),
        )
    }

    fn edit_comment(&self, repo: &Repo, id: u64, body: &str) -> Result<()> {
        self.act(
            ActKind::Comment,
            format!("comment/{id}"),
            |(): &()| Some(id.to_string()),
            || self.forge.edit_comment(repo, id, body),
        )
    }

    fn open(
        &self,
        repo: &Repo,
        base: &str,
        head_ref: &str,
        title: &str,
        body: &str,
        draft: bool,
    ) -> Result<Pull> {
        self.forge.open(repo, base, head_ref, title, body, draft)
    }

    fn edit(&self, repo: &Repo, number: u64, title: Option<&str>, body: &str) -> Result<()> {
        self.forge.edit(repo, number, title, body)
    }

    fn set_draft(&self, repo: &Repo, number: u64, draft: bool) -> Result<()> {
        self.forge.set_draft(repo, number, draft)
    }
}
