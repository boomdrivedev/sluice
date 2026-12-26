//! The things that a decision reads, and whether it stands, over plain data.
//! A thing has one last event:
//! that of the last standing decision with a change that names it. A
//! decision names each thing that it read by that event, and it stands where
//! each still is the last
//! (`a-decision-stands-only-if-nothing-that-it-read-has-changed@9321e3199972`).
//!
//! The rule compares ids alone. It does not check that a decision read
//! enough, and one that read nothing stands. The cloud judges by the same
//! rule, so no two copies of a store judge apart.

use std::collections::BTreeSet;
use std::fmt;

use serde::{Deserialize, Serialize};
use sluice_events::v8;

use super::wire::run_id;
use super::RunRef;
use crate::line::Line;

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

    /// The branch that `decided` is of, or none where it holds facts of a
    /// computer.
    pub fn of(decided: &v8::Decided) -> Option<BranchKey> {
        Some(BranchKey {
            repository: decided.repository.0.clone(),
            owner: decided.owner.0.clone(),
            branch: decided.branch.0.clone()?,
        })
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

/// A thing that a decision reads: of a branch, or [`Thing::Numbers`], of a
/// repository.
#[derive(Clone, Debug, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum Thing {
    Queue,
    Lead,
    Numbers,
    Work(String),
    Submission(i64),
    Combination(String),
    Run(String),
    Claim(String),
    Act(String),
}

impl Thing {
    /// Whether it is the claim of a run.
    pub fn is_claim(&self) -> bool {
        matches!(self, Thing::Claim(_))
    }

    /// The thing of an entry of a decision's reading, and the event that
    /// the decision saw as its last.
    pub fn of(read: &v8::Read) -> (Thing, Option<&str>) {
        let (thing, event) = match read {
            v8::Read::Queue { event } => (Thing::Queue, event),
            v8::Read::Lead { event } => (Thing::Lead, event),
            v8::Read::Numbers { event } => (Thing::Numbers, event),
            v8::Read::Work { event, work } => (Thing::Work(work.0.clone()), event),
            v8::Read::Sub { event, submission } => (Thing::Submission(submission.0), event),
            v8::Read::Comb { combination, event } => {
                (Thing::Combination(combination.0.clone()), event)
            }
            v8::Read::Run { event, run } => (Thing::Run(run.0.clone()), event),
            v8::Read::Claim { event, run } => (Thing::Claim(run.0.clone()), event),
            v8::Read::Act { act, event } => (Thing::Act(act.0.clone()), event),
        };
        (thing, event.0.as_deref())
    }

    /// The entry of a decision that read this thing, with `event` its last.
    pub fn read(&self, event: Option<String>) -> v8::Read {
        let event = v8::EventIdOrNone(event);
        match self {
            Thing::Queue => v8::Read::Queue { event },
            Thing::Lead => v8::Read::Lead { event },
            Thing::Numbers => v8::Read::Numbers { event },
            Thing::Work(work) => v8::Read::Work {
                event,
                work: v8::Work(work.clone()),
            },
            Thing::Submission(submission) => v8::Read::Sub {
                event,
                submission: v8::Submission(*submission),
            },
            Thing::Combination(combination) => v8::Read::Comb {
                combination: v8::Id(combination.clone()),
                event,
            },
            Thing::Run(run) => v8::Read::Run {
                event,
                run: v8::Id(run.clone()),
            },
            Thing::Claim(run) => v8::Read::Claim {
                event,
                run: v8::Id(run.clone()),
            },
            Thing::Act(act) => v8::Read::Act {
                act: v8::Id(act.clone()),
                event,
            },
        }
    }

    /// The thing's kind, as the event spells it.
    pub fn kind(&self) -> &'static str {
        match self {
            Thing::Queue => "queue",
            Thing::Lead => "lead",
            Thing::Numbers => "numbers",
            Thing::Work(_) => "work",
            Thing::Submission(_) => "sub",
            Thing::Combination(_) => "comb",
            Thing::Run(_) => "run",
            Thing::Claim(_) => "claim",
            Thing::Act(_) => "act",
        }
    }

    /// The thing's own name beside its kind, empty for one that its branch
    /// or its repository has alone.
    pub fn name(&self) -> String {
        match self {
            Thing::Queue | Thing::Lead | Thing::Numbers => String::new(),
            Thing::Submission(submission) => submission.to_string(),
            Thing::Work(name)
            | Thing::Combination(name)
            | Thing::Run(name)
            | Thing::Claim(name)
            | Thing::Act(name) => name.clone(),
        }
    }

    /// The thing's key among all things of a store, as a thing of
    /// `decided`'s branch.
    pub fn key_of(&self, decided: &v8::Decided) -> Key {
        self.key(
            &decided.repository.0,
            decided.owner.0.as_deref(),
            decided.branch.0.as_deref(),
        )
    }

    /// The thing's key as a thing of `branch`.
    pub fn key_in(&self, branch: &BranchKey) -> Key {
        self.key(
            &branch.repository,
            branch.owner.as_deref(),
            Some(&branch.branch),
        )
    }

    /// The count of numbers is the repository's, so its key names no branch,
    /// but it names the owner of a branch with no remote, which counts apart.
    fn key(&self, repository: &str, owner: Option<&str>, branch: Option<&str>) -> Key {
        let branch = match self {
            Thing::Numbers => None,
            _ => branch,
        };
        Key {
            repository: repository.into(),
            owner: owner.unwrap_or_default().into(),
            branch: branch.unwrap_or_default().into(),
            entity: self.kind(),
            name: self.name(),
        }
    }
}

/// What names one thing among all things of a store. The owner and the
/// branch are empty where the thing has none: the schema gives neither an
/// id nor a branch that is empty.
#[derive(Clone, Debug, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub struct Key {
    pub repository: String,
    pub owner: String,
    pub branch: String,
    pub entity: &'static str,
    pub name: String,
}

/// A thing that a decision read and that had changed by its place in the
/// store's order.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct Changed {
    /// The thing's kind, as the event spells it.
    pub entity: String,
    /// Its own name, empty for one that its branch or repository has alone.
    pub name: String,
    /// The event that the decision named, or none.
    pub read: Option<String>,
    /// The event that was the thing's last, or none.
    pub last: Option<String>,
}

/// Each thing that `decided` read and that has changed since, where `last`
/// gives the last event of a thing. The decision stands where there is
/// none.
pub fn changed<E>(
    decided: &v8::Decided,
    mut last: impl FnMut(&Key) -> Result<Option<String>, E>,
) -> Result<Vec<Changed>, E> {
    let mut changed = Vec::new();
    for read in &decided.read {
        let (thing, event) = Thing::of(read);
        let last = last(&thing.key_of(decided))?;
        if last.as_deref() != event {
            changed.push(Changed {
                entity: thing.kind().into(),
                name: thing.name(),
                read: event.map(Into::into),
                last,
            });
        }
    }
    Ok(changed)
}

/// The key of each thing that `decided` becomes the last event of where it
/// stands, once each. The schema's description of each named change says
/// which, after "Becomes the last event of:".
pub fn advanced(decided: &v8::Decided) -> BTreeSet<Key> {
    let changes = decided.changes.iter();
    let things = changes.flat_map(|change| advanced_by(change, decided));
    things.map(|thing| thing.key_of(decided)).collect()
}

/// The things of one kind that `decided` read.
fn read_of(decided: &v8::Decided, kind: &str) -> Vec<Thing> {
    let read = decided.read.iter().map(|read| Thing::of(read).0);
    read.filter(|thing| thing.kind() == kind).collect()
}

/// The things that one change of `decided` becomes the last event of.
fn advanced_by(change: &v8::Change, decided: &v8::Decided) -> Vec<Thing> {
    use v8::Change as C;
    let sub = |submission: &v8::Submission| Thing::Submission(submission.0);
    let comb = |combination: &v8::Id| Thing::Combination(combination.0.clone());
    let run = |run: &v8::Id| Thing::Run(run.0.clone());
    match change {
        C::Submitted {
            submission, work, ..
        } => vec![Thing::Numbers, Thing::Work(work.0.clone()), sub(submission)],
        C::Withdrawn { submission, .. } => {
            let mut things = read_of(decided, "work");
            things.push(sub(submission));
            things
        }
        C::Amended { submission, .. } => vec![sub(submission)],
        C::Conflicted { submission, .. } | C::Blamed { submission, .. } => {
            vec![Thing::Queue, sub(submission)]
        }
        C::Combined {
            combination,
            runs,
            submissions,
            ..
        } => {
            let mut things = vec![Thing::Queue, comb(combination)];
            things.extend(submissions.iter().map(sub));
            things.extend(runs.iter().map(|planned| run(&planned.run)));
            things
        }
        C::CombinationDropped { combination, .. } => {
            let mut things = vec![Thing::Queue, comb(combination)];
            things.extend(read_of(decided, "run"));
            things
        }
        C::RunOpened {
            combination,
            run: opened,
            ..
        } => {
            // A run of an ask for checks has no combination.
            let of = combination.0.clone().map(Thing::Combination);
            of.into_iter().chain([run(opened)]).collect()
        }
        C::RunClaimed { run: claimed, .. } => {
            vec![run(claimed), Thing::Claim(claimed.0.clone())]
        }
        C::RunDispatched { run: of, .. }
        | C::RunStarted { run: of, .. }
        | C::RunEnded { run: of, .. }
        | C::RunLost { run: of, .. }
        | C::RunClosed { run: of }
        | C::RunUnplaceable { run: of, .. } => vec![run(of)],
        C::ClaimLapsed { run, .. } => vec![Thing::Claim(run.0.clone())],
        C::Judged { combination, .. } => {
            let mut things = vec![Thing::Queue, comb(combination)];
            things.extend(read_of(decided, "run"));
            things.extend(read_of(decided, "sub"));
            things
        }
        C::LandingStarted { commits, .. } | C::Landed { commits, .. } => {
            let mut things = vec![Thing::Queue];
            things.extend(commits.iter().map(|commit| sub(&commit.submission)));
            things
        }
        C::LandingDropped { .. } => {
            let mut things = vec![Thing::Queue];
            things.extend(read_of(decided, "sub"));
            things
        }
        C::LandingRefused { .. }
        | C::BranchMoved { .. }
        | C::BranchCreated { .. }
        | C::BranchSetAside { .. }
        | C::BranchHeld { .. }
        | C::BranchAccepted { .. }
        | C::KeyHeld { .. }
        | C::KeyHoldEnded { .. }
        | C::AskFailed { .. } => vec![Thing::Queue],
        C::LeadTaken { .. } => vec![Thing::Lead, Thing::Queue],
        C::LeadKept { .. } => vec![Thing::Lead],
        C::ChecksAsked { runs, .. } => {
            let mut things = vec![Thing::Queue];
            things.extend(runs.iter().map(|planned| run(&planned.run)));
            things
        }
        C::ActStarted { act, .. } | C::ActEnded { act, .. } => vec![Thing::Act(act.0.clone())],
        // Each of these is a fact, and no decision rests on it.
        C::RunDeclined { .. }
        | C::ResultRecorded { .. }
        | C::ResultSigned { .. }
        | C::ReleaseDecided { .. }
        | C::PlaceReleased { .. }
        | C::ReleaseFailed { .. }
        | C::CopyBehind { .. }
        | C::CopyLevelled { .. }
        | C::WriteRefused { .. }
        | C::WriteRefusalEnded { .. }
        | C::ProofMissing { .. }
        | C::ProofKept { .. }
        | C::StartFailed { .. }
        | C::StartedAgain { .. }
        | C::ReadRefused { .. }
        | C::ReadAgain { .. }
        | C::HostAlive { .. }
        | C::SessionChecked { .. }
        | C::OutcomeNotDelivered { .. } => Vec::new(),
    }
}

/// The things that `change` rests on, where `line` is the branch as it stands
/// before it. The schema's description of each named change says which, after
/// "Reads:".
pub(super) fn reads_of(change: &v8::Change, line: &Line) -> Vec<Thing> {
    use v8::Change as C;
    let sub = |submission: &v8::Submission| Thing::Submission(submission.0);
    let comb = |combination: &v8::Id| Thing::Combination(combination.0.clone());
    let runs = |combination: &v8::Id| -> Vec<Thing> {
        let count = line.owner(&combination.0).map_or(0, |o| o.runs.len());
        let of = |run| RunRef {
            owner: combination.0.clone(),
            run,
        };
        (0..count)
            .map(|run| Thing::Run(run_id(&of(run)).0))
            .collect()
    };
    match change {
        C::Submitted { work, .. } => vec![Thing::Numbers, Thing::Work(work.0.clone())],
        C::Withdrawn { submission, .. } => {
            let id = u64::try_from(submission.0).unwrap_or_default();
            let work = line.subs.get(&id).map(|s| s.from.worktree.clone());
            work.map(Thing::Work)
                .into_iter()
                .chain([sub(submission)])
                .collect()
        }
        C::Amended { submission, .. } => vec![sub(submission)],
        C::Conflicted { submission, .. } | C::Blamed { submission, .. } => {
            vec![Thing::Queue, sub(submission)]
        }
        C::Combined { submissions, .. } => {
            let mut things = vec![Thing::Queue];
            things.extend(submissions.iter().map(sub));
            things
        }
        C::CombinationDropped { combination, .. } => {
            let mut things = vec![Thing::Queue, comb(combination)];
            things.extend(runs(combination));
            things
        }
        // A run of an ask for checks has no combination: what it rests on is
        // that no other run took its place.
        C::RunOpened {
            combination, run, ..
        } => match &combination.0 {
            Some(id) => vec![Thing::Combination(id.clone())],
            None => vec![Thing::Run(run.0.clone())],
        },
        C::RunClaimed { run, .. } => {
            vec![Thing::Run(run.0.clone()), Thing::Claim(run.0.clone())]
        }
        C::RunDispatched { run, .. }
        | C::RunStarted { run, .. }
        | C::RunLost { run, .. }
        | C::RunClosed { run }
        | C::RunUnplaceable { run, .. } => vec![Thing::Run(run.0.clone())],
        C::RunEnded { run, .. } | C::ClaimLapsed { run, .. } => {
            vec![Thing::Claim(run.0.clone())]
        }
        // An agent's own run has no claim.
        C::ResultSigned { run, .. } => run.0.clone().map(Thing::Claim).into_iter().collect(),
        C::Judged { combination, .. } => {
            let mut things = vec![Thing::Queue, comb(combination)];
            things.extend(runs(combination));
            let formed = line.candidate(&combination.0);
            let holds = formed.map(|c| c.submissions.clone()).unwrap_or_default();
            things.extend(holds.into_iter().filter_map(numbered));
            things
        }
        C::LandingStarted { commits, .. } => {
            let mut things = vec![Thing::Queue, Thing::Lead];
            things.extend(commits.iter().map(|commit| sub(&commit.submission)));
            things
        }
        C::LandingDropped { .. } => {
            let mut things = vec![Thing::Queue];
            let intent = line.doc.landing.iter().flat_map(|intent| &intent.ids);
            things.extend(intent.copied().filter_map(numbered));
            things
        }
        C::LandingRefused { .. }
        | C::Landed { .. }
        | C::BranchMoved { .. }
        | C::BranchCreated { .. }
        | C::BranchSetAside { .. }
        | C::BranchHeld { .. }
        | C::BranchAccepted { .. }
        | C::KeyHeld { .. }
        | C::KeyHoldEnded { .. }
        | C::ChecksAsked { .. }
        | C::AskFailed { .. } => vec![Thing::Queue],
        C::LeadTaken { .. } => vec![Thing::Lead, Thing::Queue],
        C::LeadKept { .. } | C::ActStarted { .. } => vec![Thing::Lead],
        C::ActEnded { act, .. } => vec![Thing::Act(act.0.clone())],
        // The result stands in the event that ends its run, which reads the
        // run's claim, or in one before it, whose maker names the claim: the
        // change itself names no run. Each other one is a fact, which rests
        // on nothing.
        C::ResultRecorded { .. }
        | C::SessionChecked { .. }
        | C::RunDeclined { .. }
        | C::ReleaseDecided { .. }
        | C::PlaceReleased { .. }
        | C::ReleaseFailed { .. }
        | C::CopyBehind { .. }
        | C::CopyLevelled { .. }
        | C::WriteRefused { .. }
        | C::WriteRefusalEnded { .. }
        | C::ProofMissing { .. }
        | C::ProofKept { .. }
        | C::StartFailed { .. }
        | C::StartedAgain { .. }
        | C::ReadRefused { .. }
        | C::ReadAgain { .. }
        | C::HostAlive { .. }
        | C::OutcomeNotDelivered { .. } => Vec::new(),
    }
}

/// The submission `id`, as a thing.
fn numbered(id: u64) -> Option<Thing> {
    i64::try_from(id).ok().map(Thing::Submission)
}

#[cfg(test)]
mod tests {
    use std::collections::BTreeMap;
    use std::convert::Infallible;

    use serde_json::{json, Value};

    use super::*;

    fn decided(owner: Value, read: Value, changes: Value) -> v8::Decided {
        serde_json::from_value(json!({
            "id": "0190b1c2-0001-7c3e-9e21-4f0d6b7c8a91", "repository": "o/r",
            "branch": "main", "owner": owner, "computer": "studio",
            "at": "2026-12-25T09:26:00Z", "read": read, "changes": changes,
        }))
        .unwrap()
    }

    fn changed_from(decided: &v8::Decided, last: &BTreeMap<Key, String>) -> Vec<Changed> {
        changed(decided, |key| Ok::<_, Infallible>(last.get(key).cloned())).unwrap()
    }

    fn names(decided: &v8::Decided) -> Vec<(&'static str, String)> {
        let keys = advanced(decided).into_iter();
        keys.map(|key| (key.entity, key.name)).collect()
    }

    #[test]
    fn a_decision_that_read_nothing_stands() {
        let kept = decided(
            Value::Null,
            json!([]),
            json!([{"change": "LeadKept", "host": "a"}]),
        );
        assert!(changed_from(&kept, &BTreeMap::new()).is_empty());
    }

    #[test]
    fn a_decision_stands_while_each_thing_that_it_read_is_as_it_was() {
        let read = json!([{"entity": "queue", "event": "e1"}, {"entity": "run", "run": "c/0", "event": null}]);
        let dropped = decided(
            Value::Null,
            read,
            json!([{"change": "LandingRefused", "at": "2026-12-25T09:26:00Z", "words": "no"}]),
        );
        let main = BranchKey::with_remote("o/r", "main");
        let mut last = BTreeMap::from([(Thing::Queue.key_in(&main), "e1".to_string())]);
        assert!(changed_from(&dropped, &last).is_empty());
        // Another branch's queue is another thing.
        let other = BranchKey::with_remote("o/r", "bolt/x");
        last.insert(Thing::Queue.key_in(&other), "e2".into());
        assert!(changed_from(&dropped, &last).is_empty());
        last.insert(Thing::Run("c/0".into()).key_in(&main), "e3".into());
        assert_eq!(
            changed_from(&dropped, &last),
            [Changed {
                entity: "run".into(),
                name: "c/0".into(),
                read: None,
                last: Some("e3".into()),
            }]
        );
    }

    #[test]
    fn a_claim_and_its_run_are_two_things() {
        let lapsed = json!([{"change": "ClaimLapsed", "host": "a", "run": "c/0"}]);
        assert_eq!(
            names(&decided(Value::Null, json!([]), lapsed)),
            [("claim", "c/0".to_string())]
        );
        let claimed = json!([{"change": "RunClaimed", "by": "a", "place": null, "run": "c/0"}]);
        assert_eq!(
            names(&decided(Value::Null, json!([]), claimed)),
            [("claim", "c/0".to_string()), ("run", "c/0".to_string())]
        );
    }

    #[test]
    fn the_numbers_are_the_repositorys_and_apart_for_an_owner() {
        let main = BranchKey::with_remote("o/r", "main");
        let bolt = BranchKey::with_remote("o/r", "bolt/x");
        let own = BranchKey::with_no_remote("o/r", "k3v9x2", "try");
        assert_eq!(Thing::Numbers.key_in(&main), Thing::Numbers.key_in(&bolt));
        assert_ne!(Thing::Numbers.key_in(&main), Thing::Numbers.key_in(&own));
        assert_ne!(Thing::Queue.key_in(&main), Thing::Queue.key_in(&bolt));
    }

    /// Each example of the published schema reads, and becomes the last
    /// event of just what the description of each of its changes names.
    #[test]
    fn each_change_advances_what_its_description_names() {
        let shared: Value = serde_json::from_str(v8::SCHEMA.shared.unwrap()).unwrap();
        let described: BTreeMap<String, String> = shared["$defs"]["change"]["oneOf"]
            .as_array()
            .unwrap()
            .iter()
            .map(|change| {
                let name = change["properties"]["change"]["const"].as_str().unwrap();
                let words = change["description"].as_str().unwrap();
                let after = words.split("Becomes the last event of:").nth(1);
                (name.to_string(), after.unwrap_or_default().to_string())
            })
            .collect();
        let (_, file) = v8::SCHEMA
            .files
            .iter()
            .find(|(n, _)| *n == "Decided")
            .unwrap();
        let file: Value = serde_json::from_str(file).unwrap();
        for example in file["examples"].as_array().unwrap() {
            let decided: v8::Decided = serde_json::from_value(example.clone()).unwrap();
            for change in example["changes"].as_array().unwrap() {
                let name = change["change"].as_str().unwrap();
                let words = &described[name];
                let mut alone = decided.clone();
                alone.changes = vec![serde_json::from_value(change.clone()).unwrap()];
                let kinds: BTreeSet<&str> = advanced(&alone).iter().map(|k| k.entity).collect();
                for (kind, word) in [
                    ("queue", "queue"),
                    ("lead", "lead"),
                    ("numbers", "numbers"),
                    ("sub", "submission"),
                    ("comb", "combination"),
                    ("claim", "claim"),
                    ("act", "act"),
                ] {
                    if kinds.contains(kind) {
                        assert!(words.contains(word), "{name} advances a {kind}: {words}");
                    }
                }
                assert_eq!(
                    kinds.is_empty(),
                    words.trim().trim_end_matches('.') == "none",
                    "{name}: {words}"
                );
            }
        }
    }
}
