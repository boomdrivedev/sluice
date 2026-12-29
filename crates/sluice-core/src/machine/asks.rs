//! The checks asked for at landed revisions
//! (`sluice-runs-named-checks-at-a-landed-revision-when-asked@b46bad36b85c`):
//! which of them are wanted, and the runs that answer them.

use std::collections::{BTreeMap, BTreeSet};

use sluice_seams::Rev;

use super::checks::system_runs;
use super::forming::Gate;
use super::{Change, Draft, Refusal};
use crate::asked::{asked_on, AskedFor, ReadFrom, Standing};
use crate::policy::CheckPlace;
use crate::records::{AskedCheck, AskedChecks, ResultLine, SystemRun};
use crate::told::Words;

/// Checks are asked for at a revision that the branch landed.
#[derive(Clone, Debug)]
pub struct Ask {
    /// The gate in force.
    pub gate: Gate,
    /// The revision.
    pub revision: Rev,
    /// The checks.
    pub checks: Vec<AskedFor>,
    /// Who asks.
    pub by: String,
    /// The results at the revision, and every one of their keys.
    pub results: Vec<ResultLine>,
    /// Each check runs once more, with `--again`.
    pub again: bool,
}

/// Each check that no run of the revision holds and that no result there
/// answers is wanted; nothing changes where none is. With `--again` each one
/// is, by a request of its own
/// (`sluice-runs-named-checks-at-a-landed-revision-when-asked@6318db541193`).
pub(super) fn ask(draft: &mut Draft, ask: &Ask) -> Result<(), Refusal> {
    // A branch that no round has read yet takes an ask, which has one read it.
    if draft.line.doc.base.is_some() {
        ask.gate.check(&draft.line)?;
    }
    let entry = draft.line.doc.asked_at(&ask.revision).cloned();
    let entry = entry.filter(|_| !ask.again);
    let from = ReadFrom {
        branch: &draft.line.branch,
        rules: &ask.gate.rules,
        home: ask.gate.home.as_deref(),
        revision: &ask.revision,
        results: &ask.results,
        entry: entry.as_ref(),
        host: &draft.turn.host,
        unpushing: Vec::new(),
        judged: false,
    };
    let already = |check: &str| {
        let checks = entry.iter().flat_map(|e| &e.checks);
        checks.into_iter().any(|x| x.wanted && x.check == check)
    };
    // One that no machine was found for is looked at afresh by the ask's
    // round.
    let unanswered = |c: &AskedFor| {
        asked_on(from.rules, &c.check).into_iter().any(|s| {
            matches!(
                from.standing(&c.check, &c.tasks, s),
                Standing::Unanswered(_)
            )
        })
    };
    // Its request would count for nothing, and the answer says so.
    let held = |c: &AskedFor| entry.as_ref().is_some_and(|e| e.holds_or_passed(&c.tasks));
    // What the branch's own list alone waits for or runs would move on with
    // the list, so somebody else says that they want it here.
    let settled = |c: &AskedFor| {
        let mut on = asked_on(from.rules, &c.check).into_iter();
        on.all(|s| matches!(from.standing(&c.check, &c.tasks, s), Standing::Settled(_)))
    };
    let joins = |c: &AskedFor| {
        let of_list = entry
            .as_ref()
            .is_some_and(|e| e.goes_with_the_list(&c.check, &c.tasks));
        of_list && !settled(c)
    };
    let wanted = ask
        .checks
        .iter()
        .filter(|c| ask.again || (!already(&c.check) && unanswered(c) && !held(c)) || joins(c));
    let checks: Vec<AskedCheck> = wanted
        .map(|c| AskedCheck {
            check: c.check.clone(),
            tasks: c.tasks.clone(),
            at: draft.turn.at.clone(),
            by: match draft.named() {
                true => ask.by.clone(),
                false => draft.turn.host.clone(),
            },
            wanted: !held(c),
            listed: false,
            others: true,
        })
        .collect();
    if checks.is_empty() {
        return Ok(());
    }
    let id = match entry {
        Some(entry) => entry.id,
        // Each request with `--again` is one ask, by the event that makes it.
        None if ask.again => super::event_id(&[draft.turn.id.as_bytes(), b"asked again"]),
        None => plain_id(draft, &ask.revision),
    };
    draft.change(Change::ChecksAsked {
        ask: id,
        revision: ask.revision.clone(),
        again: ask.again,
        checks,
    });
    Ok(())
}

/// The id of the ask of all that is asked at `revision`, `--again` apart: one
/// ask, whichever hosts ask, and whether the branch's list or somebody else
/// does.
fn plain_id(draft: &Draft, revision: &Rev) -> String {
    if !draft.named() {
        return format!("a{}", draft.line.doc.next_place);
    }
    let of = [&draft.turn.repository, &draft.line.branch, &revision.0];
    let of = of.map(|part| part.as_bytes());
    super::event_id(&[b"asked", of[0], of[1], of[2]])
}

/// Who asks for the checks of a branch's own list, as the ask names them.
pub const THE_LIST: &str = "sluice";

/// The branch's `after_merge` is asked for at its newest merged commit
/// (`the-policy-names-the-checks-that-run-after-each-merge@a2f57776ffc8`).
#[derive(Clone, Debug)]
pub struct AskList {
    /// The gate in force, read at the branch's current revision.
    pub gate: Gate,
    /// The merged commit.
    pub merged: Rev,
    /// Each name of the list that has a task there, with its tasks.
    pub checks: Vec<AskedFor>,
}

/// One ask at the newest merged commit, where the list was asked for there by
/// none yet and no run of the list is under way at an older one.
pub(super) fn ask_list(draft: &mut Draft, ask: &AskList) -> Result<(), Refusal> {
    ask.gate.check(&draft.line)?;
    let doc = &draft.line.doc;
    let newest = doc.merged.as_ref() == Some(&ask.merged);
    if !newest || doc.list_asked_at(&ask.merged) || doc.list_goes() || ask.checks.is_empty() {
        return Ok(());
    }
    let entry = doc.asked_at(&ask.merged);
    let checks = ask
        .checks
        .iter()
        .map(|c| AskedCheck {
            check: c.check.clone(),
            tasks: c.tasks.clone(),
            at: draft.turn.at.clone(),
            by: THE_LIST.into(),
            wanted: !entry.is_some_and(|e| e.holds_or_judged(&c.tasks)),
            listed: true,
            others: false,
        })
        .collect();
    let id = match entry {
        Some(entry) => entry.id.clone(),
        None => plain_id(draft, &ask.merged),
    };
    draft.change(Change::ChecksAsked {
        ask: id,
        revision: ask.merged.clone(),
        again: false,
        checks,
    });
    Ok(())
}

/// The runs that an ask wants are opened.
#[derive(Clone, Debug)]
pub struct OpenAsked {
    /// The gate in force.
    pub gate: Gate,
    /// The ask's id.
    pub ask: String,
    /// The results at its revision, and every one of their keys.
    pub results: Vec<ResultLine>,
}

/// A run for each check and each system that the policy asks it on, where no
/// run holds it and no result answers it, in runs grouped by place and
/// system as a combination's are.
pub(super) fn open_asked(draft: &mut Draft, open: &OpenAsked) -> Result<(), Refusal> {
    open.gate.check(&draft.line)?;
    let Some(entry) = draft.line.doc.asked.iter().find(|a| a.id == open.ask) else {
        return Ok(());
    };
    if !entry.checks.iter().any(|c| c.wanted) {
        return Ok(());
    }
    let entry: AskedChecks = entry.clone();
    let rules = &open.gate.rules;
    let home = open.gate.home.as_deref();
    let from = ReadFrom {
        branch: &draft.line.branch,
        rules,
        home,
        revision: &entry.revision,
        results: &open.results,
        entry: Some(&entry),
        host: &draft.turn.host,
        unpushing: Vec::new(),
        judged: false,
    };
    type Lacking = (BTreeMap<String, Vec<String>>, Vec<String>);
    let mut groups: BTreeMap<Option<BTreeSet<CheckPlace>>, Lacking> = BTreeMap::new();
    for c in entry.checks.iter().filter(|c| c.wanted) {
        for system in asked_on(rules, &c.check) {
            let standing = from.standing(&c.check, &c.tasks, system);
            if !matches!(standing, Standing::Unanswered(_)) {
                continue;
            }
            let (by, any) = groups.entry(rules.places_of(&c.check)).or_default();
            match system {
                Some(s) => by.entry(s.to_string()).or_default().push(c.check.clone()),
                None => any.push(c.check.clone()),
            }
        }
    }
    let runs = groups
        .into_values()
        .flat_map(|(by, any)| system_runs(home, by, any))
        .map(|run| SystemRun {
            no_replay: entry.again,
            ..run
        })
        .collect();
    let runs = draft.opened(runs);
    draft.change(Change::AskOpened {
        ask: entry.id.clone(),
    });
    for run in runs {
        draft.change(Change::RunOpened {
            owner: entry.id.clone(),
            opened: Box::new(run),
        });
    }
    Ok(())
}

/// How the last step that a round took for the asks of a branch went.
#[derive(Clone, Debug)]
pub struct AsksStepped {
    /// Why it failed; none where it did not.
    pub failed: Option<Words>,
}

pub(super) fn asks_stepped(draft: &mut Draft, stepped: &AsksStepped) {
    let told: Vec<String> = draft
        .line
        .doc
        .asked
        .iter()
        .filter(|a| a.error.as_deref() != stepped.failed.as_deref())
        .filter(|a| match stepped.failed {
            // One whose runs are not opened yet still waits for them.
            None => !a.checks.iter().any(|c| c.wanted),
            Some(_) => !a.ended(),
        })
        .map(|a| a.id.clone())
        .collect();
    for ask in told {
        draft.change(Change::AskFailed {
            ask,
            error: stepped.failed.clone(),
        });
    }
}
