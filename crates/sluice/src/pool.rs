//! `sluice pool check <branch>`: each CodeBuild pool the policy at the
//! branch's revision names, read back from AWS as the host reaches it: who
//! it reaches AWS as; each run project on a reserved-capacity fleet of its
//! system's environment, its buildspec as `sluice init codebuild` writes
//! it for this release, the repository's own commands aside, and its
//! timeout longer than the branch's; the sign project's buildspec; and the
//! key's spec, usage and public half against the policy's. It exits 1
//! naming each that fails, and says, failing nothing, where the branch
//! does not test side by side at the fleets' size. A pool of hosts it names
//! by its signer, asking no service: it exits 1 naming each required check
//! that may run only in pools of hosts the branch does not trust. A GitHub
//! pool is `sluice forge check`'s.

use std::collections::BTreeMap;
use std::io::Write;
use std::sync::Arc;

use anyhow::{anyhow, Result};
use base64::Engine as _;
use sluice_core::policy::{CheckPlace, Policy, Pool, Rules, HOSTS};
use sluice_core::Sluice;
use sluice_seams::Setting;

use crate::own_steps::Reading;
use crate::profiles::codebuild::aws::{Aws, Fleet, Project};
use crate::profiles::codebuild::sdk::{Chain, Sdk};
use crate::profiles::codebuild::template::{self, System};
use crate::profiles::codebuild::{self as codebuild};
use crate::FAILED;

/// One thing read back, and how it stands.
enum Line {
    Ok(String),
    Failed(String),
    /// Said, failing nothing.
    Note(String),
}

/// The variable a buildspec names the repository its builds clone by.
const REPOSITORY: &str = "SLUICE_REPOSITORY: \"";

/// The repository a run buildspec clones, as `sluice init codebuild`
/// writes it.
fn repository_of(buildspec: &str) -> Option<String> {
    let at = buildspec.find(REPOSITORY)? + REPOSITORY.len();
    let rest = &buildspec[at..];
    Some(rest[..rest.find('"')?].to_string())
}

/// How `had` differs from `wants`: its first line that differs.
fn differs(had: &str, wants: &str) -> String {
    let (a, b): (Vec<&str>, Vec<&str>) = (had.lines().collect(), wants.lines().collect());
    let n = (0..a.len().max(b.len()))
        .find(|i| a.get(*i) != b.get(*i))
        .unwrap_or(0);
    let line = |l: Option<&&str>| match l {
        Some(l) => format!("{:?}", l.trim()),
        None => "nothing".into(),
    };
    format!(
        "its line {} is {}, where sluice writes {}",
        n + 1,
        line(a.get(n)),
        line(b.get(n))
    )
}

/// `sluice pool check <branch>`: each pool of the policy at `branch`'s
/// revision read back, the CodeBuild ones from AWS as `chain` reaches it,
/// against what `version`, this sluice's, writes; 0 where each holds, 1
/// naming each that does not. With no version, it reads nothing and says
/// it needs a sluice installed from a release.
pub fn check(
    s: &Sluice<'_>,
    version: Option<&crate::version::Version>,
    branch: &str,
    chain: &Chain,
    out: &mut dyn Write,
) -> Result<i32> {
    let Some(version) = version else {
        writeln!(out, "{}", crate::init::needs_a_release("pool check"))?;
        return Ok(crate::init::NEEDS_A_RELEASE);
    };
    let version = &version.to_string();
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
    // (`no-host-signs-as-a-key-service-signer`; boomdrive-design's ruling of
    // 2026-11-16); a gate that trusts only pools' signers has no lead, and
    // its branch forms nothing.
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
            "codebuild" => lines.extend(fleet(&policy, &rules, pool, chain, version)?),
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

/// The lines of one CodeBuild pool, its buildspecs read against what sluice
/// `version` writes.
fn fleet(
    policy: &Policy,
    rules: &Rules,
    pool: &Pool,
    chain: &Chain,
    version: &str,
) -> Result<Vec<Line>> {
    let at = format!("[pools.{}]", pool.name);
    let (region, sign) = codebuild::table(&pool.kind)?;
    let calls: Arc<dyn Aws> = Arc::new(Sdk::new(
        chain.clone(),
        &region,
        Arc::new(crate::retry::Policy::command().recording_where_set()),
    ));
    let mut lines = Vec::new();
    match calls.caller_identity() {
        Ok(who) => lines.push(Line::Ok(format!("{at} is reached in {region} as {who}"))),
        Err(e) => {
            lines.push(Line::Failed(format!(
                "{at}: AWS in {region} answers nothing: {e:#}"
            )));
            return Ok(lines);
        }
    }
    let mut names: Vec<String> = pool.runners.values().cloned().collect();
    names.push(sign.clone());
    let projects: BTreeMap<String, Project> = match calls.batch_get_projects(&names) {
        Ok(p) => p.into_iter().map(|p| (p.name.clone(), p)).collect(),
        Err(e) => {
            lines.push(Line::Failed(format!(
                "{at}: its projects could not be read: {e:#}"
            )));
            return Ok(lines);
        }
    };
    let arns: Vec<String> = projects.values().filter_map(|p| p.fleet.clone()).collect();
    let fleets: BTreeMap<String, Fleet> = match arns.is_empty() {
        true => BTreeMap::new(),
        false => match calls.batch_get_fleets(&arns) {
            Ok(f) => f.into_iter().map(|f| (f.arn.clone(), f)).collect(),
            Err(e) => {
                lines.push(Line::Failed(format!(
                    "{at}: its fleets could not be read: {e:#}"
                )));
                BTreeMap::new()
            }
        },
    };
    let mut repository = None;
    let mut most = Vec::new();
    for (system, name) in &pool.runners {
        let Some(project) = projects.get(name) else {
            lines.push(Line::Failed(format!(
                "{name}, {at}'s run project for {system}, is no project of CodeBuild's in {region}"
            )));
            continue;
        };
        let Some(sys) = policy
            .systems
            .get(system)
            .and_then(|s| System::linux(system, &s.os, &s.arch))
        else {
            lines.push(Line::Failed(format!(
                "{at} runs {system} on {name}, and CodeBuild runs no Linux fleet for it"
            )));
            continue;
        };
        let environment = match sys.arch {
            template::Arch::X86_64 => "LINUX_EC2",
            template::Arch::Aarch64 => "ARM_EC2",
        };
        match project.fleet.as_ref().and_then(|f| fleets.get(f)) {
            Some(f) if f.environment == environment && project.environment == environment => {
                lines.push(Line::Ok(format!(
                    "{name} runs {system} on the reserved-capacity fleet {}, {environment}",
                    f.name
                )));
                most.push(f.max_capacity.or(f.base_capacity).unwrap_or(1));
            }
            Some(f) => lines.push(Line::Failed(format!(
                "{name} runs {system} on the fleet {}, {}, where {system} is {environment}",
                f.name, f.environment
            ))),
            None => lines.push(Line::Failed(format!(
                "{name} runs {system} on no reserved-capacity fleet: a run project names the \
                 fleet of its system"
            ))),
        }
        let had = project.buildspec.clone().unwrap_or_default();
        let repo = repository_of(&had);
        let wants =
            template::buildspecs(version, repo.as_deref().unwrap_or("OWNER/REPOSITORY"), &sys).0;
        // Read as `sluice init codebuild` reads its template, the
        // repository's own commands aside, and failed where they leave the
        // buildspec's `post_build` commands.
        let ended = |s: &str| format!("{}\n", s.trim_end());
        match template::read_buildspec(&ended(&had), &ended(&wants), system) {
            Ok(reading @ Reading::AsWritten { .. }) => lines.push(Line::Ok(format!(
                "{name}'s buildspec is as sluice {} writes it, cloning {}{}",
                version,
                repo.as_deref().unwrap_or_default(),
                template::holds(&reading)
            ))),
            Ok(Reading::Leaves(l)) => lines.push(Line::Failed(format!(
                "{name}'s buildspec: its {l} leaves its post_build commands, where the \
                 repository's own commands go: move it between its `# sluice:` lines"
            ))),
            Ok(Reading::Differs(d)) => {
                let shown = |l: &Option<String>| match l {
                    Some(l) => format!("{:?}", l.trim()),
                    None => "nothing".into(),
                };
                lines.push(Line::Failed(format!(
                    "{name}'s buildspec is not as sluice init codebuild writes it for sluice {}: \
                     its line {} is {}, where sluice writes {}",
                    version,
                    d.line,
                    shown(&d.had),
                    shown(&d.wants)
                )))
            }
            Err(e) => lines.push(Line::Failed(format!(
                "{name}'s buildspec could not be read: {e:#}"
            ))),
        }
        repository = repository.or(repo.map(|r| (r, sys.clone())));
        let limit = rules.timeout.map(|t| t.as_secs().div_ceil(60));
        match (project.timeout_minutes, limit) {
            (Some(m), Some(l)) if (m as u64) > l => lines.push(Line::Ok(format!(
                "{name} may take {m} minutes, longer than the branch's timeout of {l}"
            ))),
            (Some(m), Some(l)) => lines.push(Line::Failed(format!(
                "{name} may take {m} minutes, no longer than the branch's timeout of {l}: \
                 CodeBuild would stop a run sluice still waits on"
            ))),
            (m, None) => lines.push(Line::Ok(format!(
                "{name} may take {} minutes; the branch names no timeout",
                m.map_or("CodeBuild's".into(), |m| m.to_string())
            ))),
            (None, Some(l)) => lines.push(Line::Failed(format!(
                "{name} names no timeout, and the branch's is {l} minutes"
            ))),
        }
    }
    match (projects.get(&sign), &repository) {
        (None, _) => lines.push(Line::Failed(format!(
            "{sign}, {at}'s sign project, is no project of CodeBuild's in {region}"
        ))),
        (Some(project), Some((repo, sys))) => {
            let had = project.buildspec.clone().unwrap_or_default();
            let wants = template::buildspecs(version, repo, sys).1;
            match had.trim_end() == wants.trim_end() {
                true => lines.push(Line::Ok(format!(
                    "{sign}'s buildspec is as sluice {} writes it",
                    version
                ))),
                false => lines.push(Line::Failed(format!(
                    "{sign}'s buildspec is not as sluice init codebuild writes it for sluice {}: {}",
                    version,
                    differs(&had, &wants)
                ))),
            }
        }
        (Some(_), None) => lines.push(Line::Failed(format!(
            "{sign}'s buildspec could not be read against a run project's"
        ))),
    }
    lines.push(key(policy, pool, calls.as_ref()));
    let fleets_most = most.iter().min().copied();
    if rules.batch || fleets_most.is_some_and(|m| rules.parallel as i32 != m) {
        let m = fleets_most.map_or("the fleets' maximum".into(), |m| m.to_string());
        lines.push(Line::Note(format!(
            "a branch on a fleet tests side by side: batch = false, with parallel = {m}, the \
             fleets' maximum, where it tests with batch = {} and parallel = {}",
            rules.batch, rules.parallel
        )));
    }
    Ok(lines)
}

/// The key the pool's signer names, read back from KMS against the half
/// the policy lists.
fn key(policy: &Policy, pool: &sluice_core::policy::Pool, calls: &dyn Aws) -> Line {
    let at = format!("[signers.{}]", pool.signer);
    let Some(signer) = policy.signers.get(&pool.signer) else {
        return Line::Failed(format!("{at} is named by no signer"));
    };
    let Setting::Tables(t) = &signer.identity.1 else {
        return Line::Failed(format!("{at} names no kms key"));
    };
    let text = |f: &str| match t.first().and_then(|t| t.get(f)) {
        Some(Setting::Text(v)) => v.clone(),
        _ => String::new(),
    };
    let (arn, listed) = (text("key"), text("public"));
    match calls.get_public_key(&arn) {
        Err(e) => Line::Failed(format!("the key {arn} could not be read: {e:#}")),
        Ok(k) if k.spec != "ECC_NIST_P256" || k.usage != "SIGN_VERIFY" => Line::Failed(format!(
            "the key {arn} is {} with the usage {}, where a kms signer's is ECC_NIST_P256 with \
             SIGN_VERIFY",
            k.spec, k.usage
        )),
        Ok(k) if base64::engine::general_purpose::STANDARD.encode(&k.der) != listed.trim() => {
            Line::Failed(format!(
                "the key {arn}'s public half is not the one {at} lists: the policy lists \
                 another key's"
            ))
        }
        Ok(_) => Line::Ok(format!(
            "the key {arn} is ECC_NIST_P256, SIGN_VERIFY, and its public half is the one {at} \
             lists"
        )),
    }
}
