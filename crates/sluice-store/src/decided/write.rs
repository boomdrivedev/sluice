//! The write of a decision: checked whole, and then committed as one event.
//! Nothing is cut to fit: a decision past a bound is refused, and its maker
//! decides less at once.

use std::collections::BTreeSet;
use std::fmt;

use livestore_schema::EventInput;
use sluice_events::{v8, Event};
use weir_resident::queues::Confirm;
use weir_resident::store::OpenStore;

use super::guard::{BranchKey, Changed};
use super::read::became;

/// The most checks that the runs of one combination or one ask hold
/// together. The schema bounds each run's list and says this sum in words.
pub const CHECKS_OF_ONE: usize = 200;

/// Why a decision was not written, or not known to be.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum NotWritten {
    /// It is of a branch with no remote that another store keeps.
    Owner { owner: String, client: String },
    /// It names no branch, and holds a change that is of one.
    NoBranch,
    /// The runs that one change plans hold too many checks together.
    Checks { of: String, checks: usize },
    /// A verdict names one check in two of its lists.
    Twice { combination: String, check: String },
    /// The store's schema refuses it.
    Schema(String),
    /// The store took none of it, its size among the reasons.
    Store(String),
    /// The store shut before it ordered the event, or its tables did not
    /// read, so what became of it is not known.
    Unknown(String),
}

impl fmt::Display for NotWritten {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            NotWritten::Owner { owner, client } => write!(
                f,
                "the branch has no remote and is kept by the store {owner} alone, and this is {client}"
            ),
            NotWritten::NoBranch => {
                f.write_str("the decision names no branch, and holds a change of one")
            }
            NotWritten::Checks { of, checks } => write!(
                f,
                "the runs of {of} hold {checks} checks, past the most of {CHECKS_OF_ONE}"
            ),
            NotWritten::Twice { combination, check } => write!(
                f,
                "the verdict of {combination} names {check} in two of its lists"
            ),
            NotWritten::Schema(why) => write!(f, "the store's schema refuses the decision: {why}"),
            NotWritten::Store(why) => write!(f, "the store did not take the decision: {why}"),
            NotWritten::Unknown(why) => {
                write!(f, "what became of the decision is not known: {why}")
            }
        }
    }
}

impl std::error::Error for NotWritten {}

/// What became of a decision that was written.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Written {
    Stands,
    /// Something that it read had changed, so it changed nothing. Its maker
    /// reads again and decides again.
    PassedOver(Vec<Changed>),
}

/// When a decision of `branch` stands: at its commit for a branch with no
/// remote, which one host alone writes, and once the store's order has it
/// for every other.
pub fn stands(branch: &BranchKey) -> Confirm {
    match branch.owner {
        Some(_) => Confirm::OnCommit,
        None => Confirm::OnSync,
    }
}

/// The store's input of `decided`, checked, for the store of the client
/// `client`. The size of the whole event is the store's own check, at its
/// commit.
pub fn input(decided: v8::Decided, client: &str) -> Result<EventInput, NotWritten> {
    if let Some(owner) = &decided.owner.0 {
        if owner != client {
            return Err(NotWritten::Owner {
                owner: owner.clone(),
                client: client.into(),
            });
        }
    }
    if decided.branch.0.is_none() && !decided.changes.iter().all(is_of_a_computer) {
        return Err(NotWritten::NoBranch);
    }
    decided.changes.iter().try_for_each(within)?;
    let event = Event::Decided(decided);
    let input = event.input();
    input.map_err(|refused| NotWritten::Schema(refused.to_string()))
}

/// Whether `change` can be a fact of a computer and of no branch.
fn is_of_a_computer(change: &v8::Change) -> bool {
    use v8::Change as C;
    matches!(
        change,
        C::HostAlive { .. }
            | C::StartFailed { .. }
            | C::StartedAgain { .. }
            | C::ReadRefused { .. }
            | C::ReadAgain { .. }
            | C::ProofMissing { .. }
            | C::ProofKept { .. }
    )
}

/// The bounds of `change` that the schema says in words alone.
fn within(change: &v8::Change) -> Result<(), NotWritten> {
    let planned = |of: &v8::Id, runs: &[v8::PlannedRun]| {
        let checks: usize = runs.iter().map(|run| run.checks.len()).sum();
        match checks > CHECKS_OF_ONE {
            true => Err(NotWritten::Checks {
                of: of.0.clone(),
                checks,
            }),
            false => Ok(()),
        }
    };
    match change {
        v8::Change::Combined {
            combination, runs, ..
        } => planned(combination, runs),
        v8::Change::ChecksAsked { ask, runs, .. } => planned(ask, runs),
        v8::Change::Judged {
            combination,
            failed,
            quarantined,
            uncounted,
            unproven,
            ..
        } => {
            // One check can fail on two systems, so only its lists are
            // compared.
            let lists: [BTreeSet<&str>; 4] = [
                failed.iter().map(|c| c.task.0.as_str()).collect(),
                quarantined.iter().map(|c| c.check.0.as_str()).collect(),
                uncounted.iter().map(|c| c.check.0.as_str()).collect(),
                unproven.iter().map(|c| c.check.0.as_str()).collect(),
            ];
            let mut seen = BTreeSet::new();
            match lists
                .into_iter()
                .flatten()
                .find(|check| !seen.insert(*check))
            {
                Some(check) => Err(NotWritten::Twice {
                    combination: combination.0.clone(),
                    check: check.into(),
                }),
                None => Ok(()),
            }
        }
        _ => Ok(()),
    }
}

/// Commits `decided` to `store` as one event. It is then on this host's
/// disk, and whether it stands is asked once its [`stands`] says.
pub async fn commit(store: &OpenStore, decided: v8::Decided) -> Result<(), NotWritten> {
    let input = input(decided, store.client_id())?;
    let committed = store.commit(vec![input]).await;
    committed.map_err(|error| NotWritten::Store(error.to_string()))
}

/// Commits `decided`, waits until it stands or was passed over, and says
/// which. The wait for the store's order has no limit of its own: a caller
/// with one drops it.
pub async fn write(store: &OpenStore, decided: v8::Decided) -> Result<Written, NotWritten> {
    let id = decided.id.0.clone();
    let waits = decided.owner.0.is_none();
    commit(store, decided).await?;
    if waits {
        let settled = store.settled().await;
        settled.map_err(|ended| NotWritten::Unknown(ended.to_string()))?;
    }
    let tables = store
        .tables()
        .ok_or_else(|| NotWritten::Unknown("the store is shut".into()))?;
    match became(&tables, &id).map_err(NotWritten::Unknown)? {
        Some(became) if became.applied() => Ok(Written::Stands),
        Some(became) => Ok(Written::PassedOver(became.why)),
        None => Err(NotWritten::Unknown("the tables hold no such event".into())),
    }
}
