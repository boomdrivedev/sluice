//! What the signed results on one combination say of a check that its run
//! passed: the end of a run and the landing ask the same question here.

use std::collections::{BTreeMap, BTreeSet};

use sluice_seams::{Outcome, Rev};

use super::checks::{gate_of, given_checks, Unaffected};
use crate::policy::{CheckPlace, Rules};
use crate::records::{Candidate, CheckOutcome, FailedTask, ResultKind, ResultLine};
use crate::verdict;

/// What stands, on one combination, for a check that its run passed, as
/// [`SignedResults::stands`] reads it. The end of a run and the landing both
/// ask it, and each takes its own step on the answer.
pub(crate) enum Stands<'r> {
    /// A result the gate counts.
    Counted,
    /// Results by these signers alone, none of whom the policy lists.
    NotTrusted(BTreeSet<&'r str>),
    /// Results by these signers alone, whom the policy lists and the places
    /// of the task do not admit.
    NotAdmitted(BTreeSet<&'r str>),
    /// A counted signer's replay that no counted pass of its key proves.
    UnprovenReplay,
    /// A counted signer's fail alone.
    Failed,
    /// No result at all.
    None,
}

impl Stands<'_> {
    /// Whether a run's end runs the check again: nothing here stands for its
    /// pass, and another run may record what does. A result by a signer the
    /// gate does not count is no reason to, since the same host would sign
    /// the next one alike
    /// (`a-pass-no-signed-result-bears-out-blames-its-entry-once-with-why`).
    pub(crate) fn runs_again(&self) -> bool {
        match self {
            Stands::Counted | Stands::NotTrusted(_) | Stands::NotAdmitted(_) => false,
            Stands::UnprovenReplay | Stands::Failed | Stands::None => true,
        }
    }

    /// Why a landing counts no pass of the check; `None` where it counts
    /// one. `policy` names the branch and the revision its gate was read at,
    /// which trusts `trust`, and `places` are the task's.
    pub(crate) fn why_not(
        &self,
        policy: &str,
        trust: &str,
        places: Option<&BTreeSet<CheckPlace>>,
    ) -> Option<String> {
        let names = |by: &BTreeSet<&str>| by.iter().copied().collect::<Vec<_>>().join(", ");
        Some(match self {
            Stands::Counted => return None,
            Stands::UnprovenReplay => {
                "its signed result on this combination is a replay that no pass a signer \
                 it trusts signed for its key proves"
                    .to_string()
            }
            Stands::Failed => "its signed result on this combination failed".to_string(),
            Stands::NotAdmitted(by) => {
                let runs_in: Vec<String> = places
                    .into_iter()
                    .flatten()
                    .map(|p| p.to_string())
                    .collect();
                format!(
                    "its results on this combination are signed by {}, which its [runs_on] \
                     does not admit: it runs only in {}",
                    names(by),
                    runs_in.join(", ")
                )
            }
            Stands::NotTrusted(by) => format!(
                "its results on this combination are signed by {}, which {policy} \
                 does not trust: it trusts {trust}",
                names(by)
            ),
            Stands::None => format!(
                "no result of it on this combination is signed by a signer {policy} \
                 trusts ({trust})"
            ),
        })
    }
}

/// The signed results that the checks of one combination are read against,
/// under the branch's `rules` and its `list` of quarantined tests; `home` is
/// the host's own system, which a result that names none is read on.
pub(crate) struct SignedResults<'r> {
    pub results: &'r [ResultLine],
    pub combination: &'r Rev,
    pub rules: &'r Rules,
    pub home: Option<&'r str>,
    pub list: &'r verdict::List,
}

impl<'r> SignedResults<'r> {
    /// Whether the places of a result's task admit its signer.
    pub(crate) fn admitted(&self, r: &ResultLine, places: Option<&BTreeSet<CheckPlace>>) -> bool {
        r.signer
            .as_deref()
            .is_some_and(|s| self.rules.admits(places, s))
    }

    pub(crate) fn trusted(&self, r: &ResultLine) -> bool {
        r.signer.as_deref().is_some_and(|s| {
            let confined = r.executor.as_ref().is_some_and(|e| e.confined);
            self.rules
                .trusts_signed(s, confined, r.system_as_read(self.home))
        })
    }

    /// Whether a counted pass of `r`'s key is recorded, on this combination
    /// alone where its runner never caches it.
    pub(crate) fn proven(
        &self,
        r: &ResultLine,
        places: Option<&BTreeSet<CheckPlace>>,
        never_cached: bool,
    ) -> bool {
        self.results.iter().any(|p| {
            p.kind == ResultKind::Ran
                && p.outcome == Outcome::Pass
                && p.task == r.task
                && p.hash == r.hash
                && p.system_as_read(self.home) == r.system_as_read(self.home)
                && (!never_cached || p.combination == *self.combination)
                && self.trusted(p)
                && self.admitted(p, places)
        })
    }

    pub(crate) fn counted(
        &self,
        r: &ResultLine,
        places: Option<&BTreeSet<CheckPlace>>,
        never_cached: bool,
    ) -> bool {
        match (r.kind, r.outcome) {
            (ResultKind::Replayed, _) => self.proven(r, places, never_cached),
            (ResultKind::Ran, Outcome::Pass) => true,
            // A fail whose report names quarantined tests alone counts as a
            // pass, as the run's end read it.
            (ResultKind::Ran, Outcome::Fail) => {
                self.list.excuses(&r.task, r.tests.as_ref()).is_some()
                    || (self.rules.flaky == crate::policy::Flaky::Pass
                        && self.proven(r, places, never_cached))
            }
        }
    }

    /// The results of this combination on a run's `system`, every one where
    /// the run names none.
    pub(crate) fn on(&self, system: Option<&str>) -> Vec<&'r ResultLine> {
        self.results
            .iter()
            .filter(|r| r.combination == *self.combination)
            .filter(|r| system.is_none() || r.system_as_read(self.home) == system)
            .collect()
    }

    /// What of `on`, this combination's results on the run's system, stands
    /// for a pass of `task`, which runs in `places`.
    pub(crate) fn stands(
        &self,
        on: &[&'r ResultLine],
        task: &str,
        places: Option<&BTreeSet<CheckPlace>>,
        never_cached: bool,
    ) -> Stands<'r> {
        let signers = |of: &[&'r ResultLine]| -> BTreeSet<&'r str> {
            of.iter().filter_map(|r| r.signer.as_deref()).collect()
        };
        let of: Vec<&'r ResultLine> = on.iter().copied().filter(|r| r.task == task).collect();
        let signed: Vec<&'r ResultLine> = of.iter().copied().filter(|r| self.trusted(r)).collect();
        let mut mine = signed
            .iter()
            .filter(|r| self.admitted(r, places))
            .peekable();
        if mine.peek().is_none() {
            return match (signed.is_empty(), of.is_empty()) {
                (false, _) => Stands::NotAdmitted(signers(&signed)),
                (true, false) => Stands::NotTrusted(signers(&of)),
                (true, true) => Stands::None,
            };
        }
        let mut replayed = false;
        for r in mine {
            if self.counted(r, places, never_cached) {
                return Stands::Counted;
            }
            replayed |= r.kind == ResultKind::Replayed;
        }
        match replayed {
            true => Stands::UnprovenReplay,
            false => Stands::Failed,
        }
    }
}

/// Why no signed result on `system` bears out the pass of `check`, which the
/// lead found as it read the results for the landing: the same results say it
/// again to whoever asks. `policy` names the gate, as in [`Stands::why_not`].
pub(crate) fn why_unsigned(
    signed: &SignedResults<'_>,
    policy: &str,
    check: &str,
    system: Option<&str>,
) -> String {
    let trust = signed.rules.trust.join(", ");
    let on = signed.on(system);
    let why = |task: &str| {
        let places = signed.rules.places_of_task(task, &signed.rules.require);
        let stands = signed.stands(&on, task, places.as_ref(), false);
        stands.why_not(policy, &trust, places.as_ref())
    };
    let none = || {
        Stands::None
            .why_not(policy, &trust, None)
            .unwrap_or_default()
    };
    if !check.starts_with('#') {
        return why(check).unwrap_or_else(none);
    }
    let tasks: BTreeSet<&str> = on.iter().map(|r| r.task.as_str()).collect();
    let whys = tasks
        .iter()
        .filter_map(|t| Some(format!("{t}: {}", why(t)?)));
    let whys: Vec<String> = whys.collect();
    match whys.is_empty() {
        true => none(),
        false => whys.join("; "),
    }
}

/// What bears out a task's pass as a landing reads it again.
enum Borne {
    /// A signed result that the gate counts.
    Signed,
    /// This host's own reading that the combination cannot change it, with
    /// nothing signed that the gate would count.
    Unaffected,
    /// Nothing, with why.
    Not(String),
}

/// The checks of `c` the signed results do not bear out, by the last run of
/// each run and its follow-ups that read them passed, each as a failed
/// check saying why under `unsigned_pass`: a check passes only through a
/// result a signer the gate trusts signed for this very combination, read
/// as passing, a replay only through a trusted pass signed for its key on
/// its system (`a-replay-counts-only-through-a-trusted-pass-for-its-key`),
/// and either only where the places of its task admit the signer
/// (`a-run-counts-only-through-a-signer-the-gate-trusts@0c24660ec0e1`), each
/// result on the system [`ResultLine::system_as_read`] reads for
/// `home`, the host's own, as a run's end reads it. The pass that proves a
/// replay, or that a fail is read passed for under `flaky = "pass"`, may be
/// on another commit, but for a task that an end of the run or of its
/// follow-ups names as never cached
/// (`a-never-cached-tasks-result-counts-for-the-revision-it-ran-on`).
///
/// A required check by name with no result by a signer the gate trusts and
/// its places admit passes only where `unaffected`, this host's own reading,
/// asked then and at most once, says that the combination cannot change it:
/// nothing ran of it, so nothing is signed, and nothing needs to be. A
/// signed fail and an unproven replay ask nothing. What the records say of
/// why a run ran nothing is never read.
/// A tag passes through each task its own runs named, as such a check, of
/// which a signed result bears out one at least: a result of a task they
/// never named, from another test of the same combination, weighs nothing,
/// as a task a check depends on that failed there and passed unnamed here;
/// and a required check that passed by the reading alone is no such task.
/// Where there is none, the tag passes only where that reading says that
/// the combination cannot change it, or names no required check at all.
/// `policy` names the branch
/// and the revision its gate was read at, `<branch>'s policy at
/// <revision>`, for why. Empty where they bear out every pass.
pub(crate) fn unsigned_checks(
    c: &Candidate,
    results: &[ResultLine],
    rules: &Rules,
    policy: &str,
    home: Option<&str>,
    list: &verdict::List,
    unaffected: &dyn Fn() -> Unaffected,
) -> Vec<FailedTask> {
    // A check the combination drops with its task is asked of no one.
    let rules = &gate_of(c, rules);
    let signed = SignedResults {
        results,
        combination: &c.revision,
        rules,
        home,
        list,
    };
    let trust = rules.trust.join(", ");
    let read = std::cell::OnceCell::new();
    let unaffected = || read.get_or_init(unaffected);
    let mut unsigned = Vec::new();
    for root in (0..c.runs.len()).filter(|n| c.runs[*n].follows.is_none()) {
        let system = c.runs[root].system.clone();
        let mut chain = vec![root];
        let mut cur = root;
        while let Some(next) = c.runs.iter().position(|r| r.follows == Some(cur)) {
            chain.push(next);
            cur = next;
        }
        let mut last: BTreeMap<&String, &CheckOutcome> = BTreeMap::new();
        let mut never_cached: BTreeSet<&str> = BTreeSet::new();
        for &n in &chain {
            if let Some(e) = &c.runs[n].ended {
                last.extend(e.outcomes.iter());
                never_cached.extend(e.never_cached.iter().map(String::as_str));
            }
        }
        let on = signed.on(system.as_deref());
        // What bears out a task's pass. Its places are read from the checks
        // the run was given, as at the run's end.
        let held = given_checks(c, &c.runs[root], rules);
        let borne = |task: &str| -> Borne {
            let places = rules.places_of_task(task, &held);
            let places = places.as_ref();
            let stands = signed.stands(&on, task, places, never_cached.contains(task));
            let Some(why) = stands.why_not(policy, &trust, places) else {
                return Borne::Signed;
            };
            let none_counts = matches!(
                stands,
                Stands::None | Stands::NotTrusted(_) | Stands::NotAdmitted(_)
            );
            let required = rules.require.iter().any(|c| c == task);
            if none_counts && required && unaffected().checks.contains(task) {
                return Borne::Unaffected;
            }
            Borne::Not(why)
        };
        // A tag, through each task its runs named that passed.
        let named: Vec<&String> = last
            .iter()
            .filter(|(check, o)| !check.starts_with('#') && ***o == CheckOutcome::Passed)
            .map(|(check, _)| *check)
            .collect();
        let why = |check: &str| -> Option<String> {
            if !check.starts_with('#') {
                return match borne(check) {
                    Borne::Not(why) => Some(why),
                    Borne::Signed | Borne::Unaffected => None,
                };
            }
            let mut by_signed = false;
            let mut unborne: Vec<String> = Vec::new();
            for t in &named {
                match borne(t) {
                    Borne::Signed => by_signed = true,
                    Borne::Unaffected => {}
                    Borne::Not(why) => unborne.push(format!("{t}: {why}")),
                }
            }
            if !unborne.is_empty() {
                return Some(unborne.join("; "));
            }
            if by_signed || unaffected().nothing_read || unaffected().checks.contains(check) {
                return None;
            }
            Some(match on.iter().any(|r| signed.trusted(r)) {
                true => "its runs named no task of it".to_string(),
                false => format!(
                    "no result of it on this combination is signed by a signer {policy} \
                     trusts ({trust})"
                ),
            })
        };
        for (check, o) in &last {
            if **o != CheckOutcome::Passed {
                continue;
            }
            if let Some(why) = why(check) {
                unsigned.push(FailedTask {
                    task: (*check).clone(),
                    hash: String::new(),
                    log: None,
                    flaky: None,
                    system: system.clone(),
                    not_run: None,
                    failed_by: Vec::new(),
                    failed_by_left_out: 0,
                    unsigned: None,
                    unsigned_pass: Some(why),
                    settings: Vec::new(),
                });
            }
        }
    }
    unsigned
}
