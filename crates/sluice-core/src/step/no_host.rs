//! Whether a submission waits for a run that no host can take, so that a
//! wait on it ends in place of waiting for ever.

use super::*;

/// Why a submission waits for a run that no host can take: this host, the
/// one that could have taken it, and what it lacks.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct NoHost {
    pub host: String,
    pub why: String,
}

impl std::fmt::Display for NoHost {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        write!(f, "{}: {}", self.host, self.why)
    }
}

impl Sluice<'_> {
    /// Why no waiting brings submission `id` of `branch` its result, naming
    /// this host with what it lacks: a run that it needs is open, this host
    /// turned it down, and, looked at again now, still lacks what no waiting
    /// gives it, and no other host and no pool can take the run. A
    /// submission with no combination under test needs those ahead of it. `None`
    /// wherever a host may still take the run: this one once it has room or
    /// its container engine answers, a pool, and another host, connected or
    /// not, whatever it said of the run, since what it said is not looked at
    /// again here. Writes nothing.
    pub fn no_host_can_run(&self, branch: &str, id: u64) -> Result<Option<NoHost>> {
        let line = self.read_line(branch)?;
        // One formed and not under test yet waits for those ahead of it, as
        // a submission with none does.
        let tried = |c: &Candidate| c.state.pins() && c.submissions.contains(&id);
        let own = line.doc.candidates.iter().any(tried);
        let needed = line.doc.candidates.iter().filter(|c| !own || tried(c));
        let me = &self.peer.name;
        let turned_down: Vec<(&Candidate, &SystemRun)> = needed
            .filter(|c| c.state.under_test())
            .flat_map(|c| c.runs.iter().map(move |r| (c, r)))
            .filter(|(_, r)| r.state == RunState::Open && r.claim.is_none())
            .filter(|(_, r)| r.declined.contains_key(me))
            .collect();
        if turned_down.is_empty() {
            return Ok(None);
        }
        let Some(tip) = self.seams.branch.held(branch)? else {
            return Ok(None);
        };
        let Some(policy) = self.policy_at(&tip)? else {
            return Ok(None);
        };
        let Some(rules) = policy.rules_for(branch)?.cloned() else {
            return Ok(None);
        };
        // An engine can be started while the wait goes on. What the executor
        // cannot hold, and the hold that keeps the host's credentials from a
        // run, stay as they are until a person changes the host.
        let lasting = Limits {
            docker: false,
            ..policy.limits.clone()
        };
        let Some(why) = self.seams.tests.unmet(&lasting)? else {
            return Ok(None);
        };
        for (c, run) in turned_down {
            if !self.others_may_take(&policy, &rules, c, run)? {
                return Ok(Some(NoHost {
                    host: me.clone(),
                    why: Words::of(&why).to_string(),
                }));
            }
        }
        Ok(None)
    }

    /// Whether a pool, or a host other than this one, may take `run` of `c`
    /// now or later. One that is asleep shows nothing, so each key by which
    /// the gate would count the run stands for a host, but the one that this
    /// host signs with.
    fn others_may_take(
        &self,
        policy: &Policy,
        rules: &Rules,
        c: &Candidate,
        run: &SystemRun,
    ) -> Result<bool> {
        if !rules.signed {
            return Ok(false);
        }
        let system = run.system.as_deref();
        let checks = placed_checks(c, run, rules);
        let trusted = |signer: &str| {
            let claims = rules.claims.get(signer);
            claims.is_some_and(|(confined, _)| !rules.confined || *confined)
                && rules.may_claim(signer, system)
        };
        let starts = policy.pools.iter().filter(|p| p.starts_jobs());
        let mut pools = starts.filter(|p| {
            trusted(&p.signer)
                && rules.may_run_in_pool(&checks, &p.name)
                && match system {
                    Some(s) => p.runners.contains_key(s),
                    None => !p.runners.is_empty(),
                }
        });
        if pools.next().is_some() {
            return Ok(true);
        }
        let counts = |signer: &str| trusted(signer) && rules.may_run_on(&checks, Some(signer));
        let own = self.peer.signer.as_deref();
        let mut listed = policy.signers.iter().filter(|(name, _)| counts(name));
        if listed.any(|(name, s)| {
            s.is_hosts() && (Some(name.as_str()) != own || policy.may_be_several(name))
        }) {
            return Ok(true);
        }
        // A host that signs with this one's own key.
        let beats = self.seams.state.beats()?;
        Ok(beats.iter().any(|(host, (_, beat))| {
            host != &self.peer.name
                && !host.starts_with("pool/")
                && beat.signer.as_deref().is_some_and(counts)
        }))
    }
}
