//! A branch sluice made from another follows it: each landing on the base
//! is taken into it, through its own queue and gate, with no agent and no
//! call to a remote beyond the landing's own
//! (`sluice-takes-each-landing-into-each-branch-that-follows-its-base@19c074ecf19a`,
//! `a-host-fetches-only-for-an-act-even-under-load@19964faff924`).

use anyhow::Result;
use sluice_seams::Rev;
use tracing::warn;

use crate::line::Line;
use crate::policy::Rules;
use crate::records::BranchDoc;
use crate::Sluice;

/// The base a branch follows: the branch its records say sluice made it
/// from, where its rules at its revision give `follow_base`; `None` for a
/// branch sluice did not make, one whose rules opt out, and one with no
/// rules there.
pub(crate) fn followed(doc: &BranchDoc, rules: Option<&Rules>) -> Option<String> {
    doc.made_from
        .clone()
        .filter(|_| rules.is_some_and(|r| r.follow_base))
}

impl Sluice<'_> {
    /// The base `branch` follows: its records' `made_from`, read as the
    /// host holds them, where the rules for it at its revision as the host
    /// holds it give `follow_base`; `None` otherwise, and for a branch the
    /// host holds no revision of. It asks no remote and fetches nothing.
    pub fn follows(&self, branch: &str) -> Result<Option<String>> {
        let line = Line::load(branch, self.seams.state.read_held(branch)?)?;
        self.follows_by(branch, &line.doc)
    }

    /// [`Sluice::follows`], of `branch`'s records `doc` as read.
    fn follows_by(&self, branch: &str, doc: &BranchDoc) -> Result<Option<String>> {
        if doc.made_from.is_none() {
            return Ok(None);
        }
        let Some(at) = self.seams.branch.held(branch)? else {
            return Ok(None);
        };
        Ok(followed(doc, self.rules_at(branch, &at)?.as_ref()))
    }

    /// The branches a landing on `base` at `revision` is taken into: each
    /// branch with records whose `made_from` is `base`, that the host holds
    /// a revision of, that follows `base` ([`Sluice::follows`]), and whose
    /// records' `landed` `revision` does not contain, since a branch its
    /// base holds has nothing the base lacks
    /// (`sluice-takes-each-landing-into-each-branch-that-follows-its-base@19c074ecf19a`).
    /// It reads the records and revisions as the host holds them, asking no
    /// remote and fetching nothing. A branch whose records or rules cannot
    /// be read is passed over with a warning naming it, and so is every
    /// branch where the records cannot be listed: none of them stops the
    /// landing.
    pub fn following(&self, base: &str, revision: &Rev) -> Result<Vec<String>> {
        let branches = match self.seams.state.branches() {
            Ok(b) => b,
            Err(e) => {
                warn!(
                    sluice.branch = base,
                    "the branches could not be listed, so {base}'s landing at {revision} is \
                     taken into none of them: {e:#}"
                );
                return Ok(Vec::new());
            }
        };
        let mut takers = Vec::new();
        for branch in branches.into_iter().filter(|b| b != base) {
            match self.takes_in(&branch, base, revision) {
                Ok(true) => takers.push(branch),
                Ok(false) => {}
                Err(e) => warn!(
                    sluice.branch = %branch,
                    "whether {branch} follows {base} could not be read, so {base}'s landing \
                     at {revision} is not taken into it: {e:#}"
                ),
            }
        }
        Ok(takers)
    }

    /// Whether `base`'s landing at `revision` is taken into `branch`, as
    /// [`Sluice::following`] lists it.
    fn takes_in(&self, branch: &str, base: &str, revision: &Rev) -> Result<bool> {
        let line = Line::load(branch, self.seams.state.read_held(branch)?)?;
        if line.doc.made_from.as_deref() != Some(base)
            || self.follows_by(branch, &line.doc)?.as_deref() != Some(base)
        {
            return Ok(false);
        }
        let Some(landed) = &line.doc.landed else {
            return Ok(false);
        };
        Ok(!self.seams.branch.contains(revision, landed)?)
    }
}

#[cfg(test)]
mod tests {
    use chrono::{DateTime, TimeZone, Utc};
    use sluice_fakes::Fakes;
    use sluice_seams::Rev;

    use crate::policy::POLICY_PATH;
    use crate::{Clock, Seams, Sluice};

    struct Noon;

    impl Clock for Noon {
        fn now(&self) -> DateTime<Utc> {
            Utc.with_ymd_and_hms(2026, 12, 14, 12, 0, 0).unwrap()
        }
    }

    /// A sluice of this crate over the fakes.
    fn sluice(f: &Fakes) -> Sluice<'_> {
        let seams = Seams {
            checkout: &f.checkout,
            tests: &f.tests,
            branch: &f.branch,
            driver: &f.driver,
            state: &f.state,
            deliveries: &f.deliveries,
            approvals: &f.approvals,
        };
        Sluice::new(seams, &Noon)
    }

    /// A policy giving `main`, `release` and every bolt a gate.
    const POLICY: &str = "[branches.main]\n\n[branches.release]\n\n[branches.\"bolt/*\"]\n";

    /// [`POLICY`], its bolts following no base.
    const NO_FOLLOWING: &str = "[branches.main]\n\n[branches.release]\n\n\
                                [branches.\"bolt/*\"]\nfollow_base = false\n";

    /// A landing of `branch`'s own, `changes` committed on it and recorded
    /// as the revision every read of it must contain: its revision.
    fn landed_on(f: &Fakes, s: &Sluice<'_>, branch: &str, changes: &[(&str, Option<&str>)]) -> Rev {
        let tip = f.world.hand_commit(branch, changes);
        let _lock = s.seams.state.lock(branch).unwrap().expect("the lock");
        s.update(branch, |l| {
            l.doc.landed = Some(tip.clone());
            Ok(())
        })
        .unwrap();
        tip
    }

    /// `sluice-takes-each-landing-into-each-branch-that-follows-its-base@19c074ecf19a`:
    /// of five bolts, only the one made from `main` with a landing of its
    /// own `main` lacks, that the host holds and whose policy lets it
    /// follow, takes `main`'s new revision in; the listing fetches nothing.
    #[test]
    fn the_branches_that_follow_a_base_are_listed() {
        let f = Fakes::new();
        let main = f.world.init("main", &[(POLICY_PATH, POLICY), ("a", "1")]);
        f.world.set_branch("release", &main);
        let s = sluice(&f);
        for bolt in ["bolt/x", "bolt/y", "bolt/w", "bolt/v"] {
            assert_eq!(s.make_branch(bolt, "main").unwrap(), Ok(main.clone()));
        }
        assert_eq!(
            s.make_branch("bolt/z", "release").unwrap(),
            Ok(main.clone())
        );
        landed_on(&f, &s, "bolt/x", &[("x", Some("1"))]);
        landed_on(
            &f,
            &s,
            "bolt/y",
            &[(POLICY_PATH, Some(NO_FOLLOWING)), ("y", Some("1"))],
        );
        landed_on(&f, &s, "bolt/z", &[("z", Some("1"))]);
        let w = landed_on(&f, &s, "bolt/w", &[("w", Some("1"))]);
        f.world.set_branch("kept/w", &w);
        assert_eq!(s.remove_branch("bolt/w", "kept/w").unwrap(), Ok(w));
        let to = f.world.hand_commit("main", &[("a", Some("2"))]);
        for branch in ["main", "release", "bolt/x", "bolt/y", "bolt/z", "bolt/v"] {
            f.world.on_remote(branch);
        }
        let fetches = f.world.fetches();
        assert_eq!(s.following("main", &to).unwrap(), ["bolt/x"]);
        assert_eq!(f.world.fetches(), fetches, "the listing fetched");
        assert_eq!(s.following("release", &main).unwrap(), ["bolt/z"]);
        assert_eq!(s.follows("bolt/y").unwrap(), None);
        assert_eq!(s.follows("bolt/z").unwrap().as_deref(), Some("release"));
    }
}
