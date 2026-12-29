//! `sluice pool check <branch>`: whether the policy at the branch's
//! revision gives each run of its queue a host or a pool that may run it.
//! It names each pool of hosts by its signer, asking no service, and exits
//! 1 naming what fails: a branch whose trust names no signer that a host
//! signs as, and each required check that may run only in pools of hosts
//! the branch does not trust. A pool on GitHub is `sluice forge check`'s.
//! Of a pool on CodeBuild it reads the projects and the key in AWS, starts nothing, and
//! names each thing that is not as the policy says.

use std::io::Write;

use anyhow::{anyhow, Result};
use base64::engine::general_purpose::STANDARD;
use base64::Engine as _;
use sluice_core::policy::{CheckPlace, KmsKey, Policy, Pool, Rules, CODEBUILD, HOSTS};
use sluice_core::Sluice;

use crate::profiles::codebuild::aws::Reach;
use crate::profiles::codebuild::names::Names;
use crate::profiles::codebuild::start::{POOL_KEY, POOL_PUSH};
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
/// that does not. AWS is reached through `aws`; a host whose settings name
/// none cannot read a pool there.
pub fn check(
    s: &Sluice<'_>,
    aws: Option<&dyn Reach>,
    branch: &str,
    out: &mut dyn Write,
) -> Result<i32> {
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
            CODEBUILD => lines.extend(in_aws(&policy, pool, aws)),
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

/// The lines of one pool on CodeBuild: each thing of its projects in AWS that
/// is not as `policy` says, or that it stands as the policy says.
fn in_aws(policy: &Policy, pool: &Pool, aws: Option<&dyn Reach>) -> Vec<Line> {
    let at = format!("[pools.{}]", pool.name);
    let Some(aws) = aws else {
        return vec![Line::Failed(format!(
            "this host names no [aws], so it cannot read {at}"
        ))];
    };
    match differs(policy, pool, aws) {
        Err(e) => vec![Line::Failed(format!("{at} could not be read: {e:#}"))],
        Ok((names, differs)) if differs.is_empty() => {
            let (pool, region) = (names.pool, names.region);
            vec![Line::Ok(format!(
                "{at} is the pool {pool} in {region}, as the policy says"
            ))]
        }
        Ok((_, differs)) => {
            let line = |what| Line::Failed(format!("{at}: {what}"));
            differs.into_iter().map(line).collect()
        }
    }
}

/// The names of `pool` in AWS, and what is not there as `policy` says. The
/// key itself is read only where it is the pool's, since the role that a host
/// takes may read no other.
fn differs(policy: &Policy, pool: &Pool, aws: &dyn Reach) -> Result<(Names, Vec<String>)> {
    let names = Names::of(&pool.kind)?;
    let signer = policy.signers.get(&pool.signer);
    let signer = signer.ok_or_else(|| anyhow!("the policy has no signer {}", pool.signer))?;
    let KmsKey {
        text: key, public, ..
    } = KmsKey::of(&signer.identity)?;
    let sign = names.sign_machine();
    let mut machines: Vec<String> = pool
        .runners
        .values()
        .map(|r| names.run_machine(r))
        .collect();
    machines.sort();
    machines.dedup();
    let mut asked = machines.clone();
    asked.push(sign.clone());
    let session = aws.session(&names.region, &names.starter())?;
    let projects = session.aws.batch_get_projects(&asked)?;
    let project = |name: &str| projects.iter().find(|p| p.name == name);

    let missing = machines.iter().filter(|name| project(name).is_none());
    let mut differs: Vec<String> = missing
        .map(|name| format!("CodeBuild has no project {name}, which runners names"))
        .collect();
    let Some(signs) = project(&sign) else {
        differs.push(format!("CodeBuild has no project {sign}, which signs"));
        return Ok((names, differs));
    };
    let given = |name: &str| {
        let given = signs.settings.variables.get(name);
        given.map_or("", |v| v.value.as_str())
    };
    if given(POOL_KEY) != key {
        differs.push(format!(
            "[signers.{}] names the key {key}, and {sign} signs with {:?}",
            pool.signer,
            given(POOL_KEY)
        ));
    } else {
        let state = session.aws.key_state(&key)?;
        if state != "Enabled" {
            differs.push(format!("the key {key} is {state}, so it signs nothing"));
        } else if session.aws.public_half(&key)? != STANDARD.decode(public.trim())? {
            differs.push(format!(
                "[signers.{}] public is not the public half of the key {key}",
                pool.signer
            ));
        }
    }
    if let Some(cache) = &policy.cache {
        if given(POOL_PUSH) != cache.push {
            differs.push(format!(
                "[cache] pushes by {:?}, and {sign} by {:?}",
                cache.push,
                given(POOL_PUSH)
            ));
        }
    }
    Ok((names, differs))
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
