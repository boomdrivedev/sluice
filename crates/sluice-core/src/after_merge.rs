//! What a branch's own list of checks after a merge came to
//! (`the-policy-names-the-checks-that-run-after-each-merge@a2f57776ffc8`): the
//! commits that it passed over, where it stands, and what failed and has not
//! passed since. Each is read from the branch's records and the results, with
//! nothing asked for, no runner read and nothing fetched
//! (`a-read-of-sluice-changes-nothing@0da3064ddbf7`).

use std::collections::BTreeMap;

use anyhow::Result;
use serde::{Deserialize, Serialize};
use sluice_seams::Rev;

use crate::asked::{Answer, Asked, AskedFor, CheckAnswer, For, Stands};
use crate::line::Line;
use crate::policy::Rules;
use crate::records::AskedChecks;
use crate::Sluice;

/// The list of a branch as its status and the overview give it.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct AfterMerge {
    /// Where each check of the list stands at `revision`.
    pub checks: Vec<CheckAnswer>,
    /// Each check of the list whose newest answer at a commit that the list
    /// asked for it at is a failure, and that has not passed since.
    pub failed: Vec<FailedAfterMerge>,
    /// The newest merged commit, where the list has yet to be asked for.
    pub next: Option<Rev>,
    /// The newest commit that the list was looked at for; none where it never
    /// was.
    pub revision: Option<Rev>,
}

/// A failure after a merge that stands.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct FailedAfterMerge {
    #[serde(flatten)]
    pub check: CheckAnswer,
    /// The commit that it failed at.
    pub revision: Rev,
}

impl Sluice<'_> {
    /// Whether the history of `tip` holds `rev`, as this host holds both. It
    /// never changes, so it is kept by the pair, and a reader that comes again
    /// starts no git for it (`an-idle-tick-starts-no-process`). A commit that
    /// this host lacks is held by none here.
    pub(crate) fn commit_holds(&self, tip: &Rev, rev: &Rev) -> Result<bool> {
        if tip == rev {
            return Ok(true);
        }
        let key = (tip.clone(), rev.clone());
        if let Some(holds) = self.policies.contained.get(&key) {
            return Ok(holds);
        }
        if !self.seams.branch.holds(tip)? || !self.seams.branch.holds(rev)? {
            return Ok(false);
        }
        let holds = self.seams.branch.contains(tip, rev)?;
        self.policies.contained.keep(key, holds);
        Ok(holds)
    }

    /// `answer`, a status, with each check of it that the branch's list
    /// passed over at its commit said to be: nothing answers it there and no
    /// ask of it stands, the commit landed, and the list asked for the check
    /// at an older commit, or there, and then at a newer one.
    pub(crate) fn with_passed_over(&self, line: &Line, mut answer: Answer) -> Result<Answer> {
        let asked = |check: &CheckAnswer| {
            let mut asks = line.doc.after_merge_asks.iter();
            asks.any(|ask| ask.checks.contains(&check.check))
        };
        let of = |c: &&mut CheckAnswer| {
            c.runs.iter().all(|r| r.state == Stands::NotAsked)
                && c.state == Stands::NotAsked
                && asked(c)
        };
        let mut landed = None;
        let at = answer.revision.clone();
        for check in answer.checks.iter_mut().filter(of) {
            let landed = match landed {
                Some(landed) => landed,
                None => *landed.insert(self.is_landed(&answer.branch, &at)?),
            };
            if !landed {
                break;
            }
            let Some(ran_at) = self.passed_over_for(line, &check.check, &at)? else {
                continue;
            };
            check.state = Stands::PassedOver;
            check.ran_at = Some(ran_at);
            for run in &mut check.runs {
                run.state = Stands::PassedOver;
            }
        }
        Ok(answer)
    }

    /// Whether `at` is itself a commit that a landing gave `branch`, and not
    /// one of the work that a landing brought.
    fn is_landed(&self, branch: &str, at: &Rev) -> Result<bool> {
        let Some(tip) = self.seams.branch.held(branch)? else {
            return Ok(false);
        };
        Ok(self.seams.branch.landed_by(&tip, at)?.as_ref() == Some(at))
    }

    /// The first commit after `at` that the list asked for `check` at, where
    /// it asked for it at `at` or before too.
    fn passed_over_for(&self, line: &Line, check: &str, at: &Rev) -> Result<Option<Rev>> {
        let asks = line.doc.after_merge_asks.iter();
        let asks = asks.filter(|ask| ask.checks.iter().any(|c| c == check));
        let mut before = false;
        for ask in asks {
            if self.commit_holds(at, &ask.revision)? {
                before = true;
            } else if self.commit_holds(&ask.revision, at)? {
                return Ok(before.then(|| ask.revision.clone()));
            }
        }
        Ok(None)
    }

    /// What the list of `line`'s branch, by the branch's `rules`, came to;
    /// none where they have no list, and on a branch that is gone.
    pub(crate) fn after_merge(
        &self,
        line: &Line,
        rules: Option<&Rules>,
    ) -> Result<Option<AfterMerge>> {
        let list = match rules {
            Some(rules) if !rules.after_merge.is_empty() => &rules.after_merge,
            _ => return Ok(None),
        };
        let Some(tip) = self.seams.branch.held(&line.branch)? else {
            return Ok(None);
        };
        let due = self.due_list_at(line, &tip)?.map(|due| due.merged);
        // One where the lead read that no name has a task is asked for never.
        let read = line.own.list_read.as_ref();
        let read = read.filter(|r| r.list == *list);
        let none = read.filter(|r| r.has_no_check() && due.as_ref() == Some(&r.merged));
        let newest = line.doc.after_merge_asks.last();
        let revision = match none {
            Some(read) => Some(read.merged.clone()),
            None => newest.map(|ask| ask.revision.clone()),
        };
        let mut checks = Vec::new();
        if let Some(revision) = &revision {
            checks = self.list_at(line, revision, list)?.checks;
            for check in &mut checks {
                if check.state == Stands::NotAsked {
                    check.why = self.why_not_asked(line, revision, &check.check);
                }
            }
        }
        Ok(Some(AfterMerge {
            checks,
            failed: self.failed_after_merge(line, list)?,
            next: due.filter(|_| none.is_none()),
            revision,
        }))
    }

    /// Where each of `checks` stands at `revision`, as a status reads it.
    fn list_at(&self, line: &Line, revision: &Rev, checks: &[String]) -> Result<Answer> {
        let asked = asked_at(line, revision, checks);
        self.answer_from(line, &asked, For::Status)
    }

    /// Why the list asked for nothing by the name `check` at `revision`: this
    /// host read its tasks there, or the ask that stands there leaves it out,
    /// though the list had it.
    fn why_not_asked(&self, line: &Line, revision: &Rev, check: &str) -> Option<String> {
        let at = revision.short();
        let read = line.own.list_read.as_ref();
        let read = read.filter(|r| r.merged == *revision);
        let nothing = read.and_then(|r| r.nothing.as_ref()?.get(check));
        if let Some(kept_out) = nothing {
            return Some(match kept_out.is_empty() {
                true => format!("no task of {at} has {check}"),
                false => format!(
                    "every task of {at} that has {check} is kept out of CI by the runner: {}",
                    kept_out.join(", ")
                ),
            });
        }
        let ask = line.doc.after_merge_asks.last()?;
        if ask.revision != *revision || ask.checks.iter().any(|c| c == check) {
            return None;
        }
        // A name that a later landing added is not one that was left out.
        let then = self.rules_in_force(&line.branch, revision).ok().flatten()?;
        then.after_merge.iter().any(|c| c == check).then(|| {
            format!("no task of {at} has {check}, or the runner keeps each that has it out of CI")
        })
    }

    /// Each check of `list` whose newest answer at a commit that the list
    /// asked for it at is a failure, unless it passed at a commit that holds
    /// that one, whoever asked. A request with `--again` says nothing of it.
    fn failed_after_merge(&self, line: &Line, list: &[String]) -> Result<Vec<FailedAfterMerge>> {
        let mut read: BTreeMap<(Rev, String), CheckAnswer> = BTreeMap::new();
        let mut answer = |at: &Rev, check: &String| -> Result<CheckAnswer> {
            let key = (at.clone(), check.clone());
            if let Some(found) = read.get(&key) {
                return Ok(found.clone());
            }
            let of = self.list_at(line, at, std::slice::from_ref(check))?;
            let of = of.checks.into_iter().next().expect("one answer for one");
            read.insert(key, of.clone());
            Ok(of)
        };
        let names = |a: &&AskedChecks, check: &String| a.checks.iter().any(|c| c.check == *check);
        let mut failed = Vec::new();
        for check in list {
            let asks = line.doc.after_merge_asks.iter().rev();
            let mut found = None;
            for ask in asks.filter(|ask| ask.checks.contains(check)) {
                let kept = line.doc.asked_at(&ask.revision);
                if !kept.is_some_and(|a| names(&a, check)) {
                    continue;
                }
                let of = answer(&ask.revision, check)?;
                if of.state.ended() {
                    found = Some((ask.revision.clone(), of));
                    break;
                }
            }
            let Some((revision, of)) = found.filter(|(_, of)| of.state == Stands::Failed) else {
                continue;
            };
            let mut passed = false;
            let plain = line.doc.asked.iter().filter(|a| !a.again);
            for a in plain.filter(|a| a.revision != revision && names(a, check)) {
                if self.commit_holds(&a.revision, &revision)?
                    && answer(&a.revision, check)?.state == Stands::Passed
                {
                    passed = true;
                    break;
                }
            }
            if !passed {
                failed.push(FailedAfterMerge {
                    check: of,
                    revision,
                });
            }
        }
        Ok(failed)
    }
}

/// What a status reads of `checks` at `revision`: the tasks of a tag are
/// those that its ask recorded there, since only the runner knows them
/// otherwise.
pub(crate) fn asked_at(line: &Line, revision: &Rev, checks: &[String]) -> Asked {
    let entry = line.doc.asked_at(revision);
    let tasks = |check: &String| {
        let asked = entry.and_then(|e| e.checks.iter().find(|x| x.check == *check));
        match asked {
            Some(asked) => asked.tasks.clone(),
            None if check.starts_with('#') => Vec::new(),
            None => vec![check.clone()],
        }
    };
    Asked {
        branch: line.branch.clone(),
        checks: checks
            .iter()
            .map(|check| AskedFor {
                check: check.clone(),
                tasks: tasks(check),
            })
            .collect(),
        revision: revision.clone(),
        by: String::new(),
        again: false,
        request: None,
    }
}
