//! What the signed results on one combination say of a check that its run
//! passed: the end of a run and the landing ask the same question here.

use std::collections::BTreeSet;

use sluice_seams::{Outcome, Rev};

use crate::policy::{CheckPlace, Rules};
use crate::records::{ResultKind, ResultLine};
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
