//! `sluice pool check <branch>`: whether the policy at the branch's
//! revision gives each run of its queue a host or a pool that may run it.
//! It names each pool of hosts by its signer, asking no service, and exits
//! 1 naming what fails: a branch whose trust names no signer that a host
//! signs as, and each required check that may run only in pools of hosts
//! the branch does not trust. A pool on GitHub is `sluice forge check`'s.

use std::io::Write;

use anyhow::{anyhow, Result};
use sluice_core::policy::{CheckPlace, Policy, Pool, Rules, HOSTS};
use sluice_core::Sluice;

use crate::FAILED;

/// One thing read of the policy, and how it stands.
enum Line {
    Ok(String),
    Failed(String),
    /// Said, failing nothing.
    Note(String),
}

/// `sluice pool check <branch>`: each pool of the policy at `branch`'s
/// revision, and who may run its queue; 0 where each holds, 1 naming each
/// that does not.
pub fn check(s: &Sluice<'_>, branch: &str, out: &mut dyn Write) -> Result<i32> {
    let tip = s
        .seams()
        .branch
        .fetch(branch)?
        .ok_or_else(|| anyhow!("no branch {branch}"))?;
    let policy = s
        .policy_at(&tip)?
        .ok_or_else(|| anyhow!("{branch}'s revision {tip} has no policy"))?;
    let rules = policy
        .rules_for(branch)?
        .ok_or_else(|| anyhow!("{branch}'s policy names no rules for it"))?
        .clone();
    let mut lines = Vec::new();
    if policy.pools.is_empty() {
        lines.push(Line::Failed(format!("{branch}'s policy names no pool")));
    }
    // A host leads a branch held on its remote only signing as a signer its
    // gate trusts, and a host signs as an `ssh` signer alone
    // (boomdrive-design's ruling of 2026-11-16); a gate that trusts only
    // pools' signers has no lead, and its branch forms nothing.
    let hosts: Vec<&String> = rules
        .trust
        .iter()
        .filter(|t| {
            policy
                .signers
                .get(*t)
                .is_some_and(|s| s.identity.0 == "ssh")
        })
        .collect();
    match (rules.signed, hosts.as_slice()) {
        (true, []) => lines.push(Line::Failed(format!(
            "{branch}'s trust names no signer a host signs as, so no host can run its queue and \
             it forms nothing: trust the signer the hosts that run its queue sign as beside the \
             pool's, naming their system where agents run their checks on them, or with \
             systems = [] where they only run its queue"
        ))),
        (true, signers) => {
            let names: Vec<&str> = signers.iter().map(|s| s.as_str()).collect();
            lines.push(Line::Ok(format!(
                "{branch}'s queue is run by a host signing as {}",
                names.join(" or ")
            )));
        }
        (false, _) => {}
    }
    for pool in &policy.pools {
        match pool.kind.0.as_str() {
            HOSTS => lines.push(of_hosts(branch, &rules, pool)),
            kind => lines.push(Line::Note(format!(
                "[pools.{}] is a {kind} pool: `sluice forge check {branch}` reads it",
                pool.name
            ))),
        }
    }
    lines.extend(kept_untrusted(branch, &policy, &rules));
    let mut failed = false;
    for line in &lines {
        let (tag, what) = match line {
            Line::Ok(w) => ("ok    ", w),
            Line::Failed(w) => {
                failed = true;
                ("failed", w)
            }
            Line::Note(w) => ("note  ", w),
        };
        writeln!(out, "{tag}  {what}")?;
    }
    Ok(if failed { FAILED } else { 0 })
}

/// The line of one pool of hosts: who its machines are, and whether the
/// branch trusts them.
fn of_hosts(branch: &str, rules: &Rules, pool: &Pool) -> Line {
    let (name, signer) = (&pool.name, &pool.signer);
    let is =
        format!("[pools.{name}] is the hosts that sign as {signer}, which claim runs themselves");
    match rules.trusts(signer) {
        true => Line::Ok(format!("{is}; {branch}'s trust lists {signer}")),
        false => Line::Note(format!(
            "{is}; {branch}'s trust does not list {signer}, so they claim no run of it"
        )),
    }
}

/// Each check `branch` requires that may run only in pools of hosts whose
/// signers its trust does not list, since no pass of it then counts
/// (`a-run-counts-only-through-a-signer-the-gate-trusts@0c24660ec0e1`).
fn kept_untrusted(branch: &str, policy: &Policy, rules: &Rules) -> Vec<Line> {
    let untrusted = |place: &CheckPlace| match place {
        CheckPlace::Hosts => None,
        CheckPlace::Pool(name) => policy
            .pools
            .iter()
            .find(|p| p.name == *name && !p.starts_jobs() && !rules.trusts(&p.signer)),
    };
    rules
        .require
        .iter()
        .filter_map(|check| {
            let places = rules.places_of(check)?;
            let pools: Vec<&Pool> = places.iter().map(untrusted).collect::<Option<_>>()?;
            let list = |of: &dyn Fn(&Pool) -> String| {
                pools.iter().map(|p| of(p)).collect::<Vec<_>>().join(", ")
            };
            Some(Line::Failed(format!(
                "{check} runs only in {}, and {branch}'s trust does not list {}, so no pass of \
                 it counts",
                list(&|p| format!("[pools.{}]", p.name)),
                list(&|p| p.signer.clone())
            )))
        })
        .collect()
}
