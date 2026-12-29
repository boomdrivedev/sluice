//! Whether a build is the run that it says: what the sign build asks AWS of
//! the build that ran the checks, before it reads one byte that the build
//! left (`a-confined-executor-is-started-with-names-alone@64f5ab7b5ac8`).
//!
//! A build that a start changed runs something else under a run machine's
//! name, so each setting of the build is held to its project's.

use std::collections::BTreeSet;

use anyhow::{bail, Result};

use super::aws::{Build, Project, Variable};
use super::start;

/// The run that the sign build signs for.
pub struct Of<'a> {
    pub pool: &'a str,
    /// What the ARN of a build of the pool's account and region begins with.
    pub builds: &'a str,
    pub claim: &'a str,
    pub sha256: &'a str,
}

/// The project that `arn`, a run build of the pool, says it is of.
pub fn project_of<'a>(arn: &'a str, of: &Of<'_>) -> Result<&'a str> {
    if !arn.starts_with(of.builds) {
        bail!("the build {arn} is not of this pool's account and region");
    }
    let machine = start::machine_of(arn);
    let run = format!("{}-run-", of.pool);
    if machine.strip_prefix(&run).is_none_or(str::is_empty) {
        bail!(
            "the build {arn} is of {machine}, which is no run machine of {}",
            of.pool
        );
    }
    Ok(machine)
}

/// The runner of `build`, where it ran the run of `of` as its project,
/// `project`, says, and refused by the setting that differs where it did not.
pub fn judged(build: &Build, project: &Project, of: &Of<'_>) -> Result<String> {
    let machine = project_of(&build.arn, of)?;
    if build.project != machine || project.name != machine {
        bail!(
            "the build {} says that it is of {}, and its project of {}",
            build.arn,
            build.project,
            project.name
        );
    }
    if build.status != "SUCCEEDED" {
        bail!("the build {} is {}, not SUCCEEDED", build.arn, build.status);
    }
    if build.session {
        bail!("the build {} was open to a person's session", build.arn);
    }
    let (ran, own) = (&build.settings.each, &project.settings.each);
    for name in ran.keys().chain(own.keys()).collect::<BTreeSet<_>>() {
        if ran.get(name) != own.get(name) {
            bail!(
                "the build ran with another {name} than its project's: {:?}, not {:?}",
                ran.get(name).map_or("", String::as_str),
                own.get(name).map_or("", String::as_str)
            );
        }
    }

    let (ran, own) = (&build.settings.variables, &project.settings.variables);
    for name in ran.keys().chain(own.keys()).collect::<BTreeSet<_>>() {
        let of_start = start::OF_A_RUN.contains(&name.as_str());
        if own.contains_key(name) && of_start {
            bail!("the project itself sets {name}, which a start gives");
        }
        if !of_start && ran.get(name) != own.get(name) {
            bail!("the build's variable {name} is not its project's");
        }
    }
    for (name, own) in [(start::CLAIM, of.claim), (start::RUN_SHA256, of.sha256)] {
        match ran.get(name) {
            Some(Variable { value, kind }) if kind == "PLAINTEXT" && value == own => {}
            given => bail!(
                "the build ran with the {name} {:?}, and this one was started with {own:?}",
                given.map_or("", |v| &v.value)
            ),
        }
    }
    let runner = machine.strip_prefix(&format!("{}-run-", of.pool));
    Ok(runner.unwrap_or_default().into())
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::profiles::codebuild::aws::Settings;

    const BUILDS: &str = "arn:aws:codebuild:us-west-2:111122223333:build/";
    const CLAIM: &str = "pool/aws/12-4f2c9e1b7a30";

    fn of(sha256: &str) -> Of<'_> {
        Of {
            pool: "acme-pool",
            builds: BUILDS,
            claim: CLAIM,
            sha256,
        }
    }

    fn plain(value: &str) -> Variable {
        Variable {
            value: value.into(),
            kind: "PLAINTEXT".into(),
        }
    }

    /// A build of the run machine that a start changed in nothing.
    fn ran(sha256: &str) -> (Build, Project) {
        let name = "acme-pool-run-linux-x64";
        let settings = [
            "image",
            "role",
            "commands",
            "source",
            "type",
            "size",
            "privileged",
            "cache",
            "fleet",
        ];
        let project = Project {
            name: name.into(),
            arn: format!("arn:aws:codebuild:us-west-2:111122223333:project/{name}"),
            settings: Settings {
                each: settings.map(|s| (s.into(), format!("the {s}"))).into(),
                variables: [("POOL_NAME".to_string(), plain("acme-pool"))].into(),
            },
        };
        let mut build = Build {
            arn: format!("{BUILDS}{name}:1-a"),
            project: name.into(),
            status: "SUCCEEDED".into(),
            settings: project.settings.clone(),
            ..Build::default()
        };
        for (name, value) in [
            (start::CLAIM, CLAIM),
            (start::RUN, "https://aws.fake/run.json"),
            (start::RUN_SHA256, sha256),
            (start::SOURCE, "https://aws.fake/source.pack"),
        ] {
            build.settings.variables.insert(name.into(), plain(value));
        }
        (build, project)
    }

    #[test]
    fn a_run_build_that_a_start_changed_is_refused() {
        let sha256 = "0".repeat(64);
        let (build, project) = ran(&sha256);
        assert_eq!(judged(&build, &project, &of(&sha256)).unwrap(), "linux-x64");

        let refused = |change: &dyn Fn(&mut Build), says: &str| {
            let mut build = build.clone();
            change(&mut build);
            let said = judged(&build, &project, &of(&sha256)).expect_err(says);
            assert!(said.to_string().contains(says), "{says}: {said}");
        };
        for setting in project.settings.each.keys() {
            let other = |b: &mut Build| {
                b.settings.each.insert(setting.clone(), "another".into());
            };
            refused(&other, &format!("another {setting}"));
            refused(&|b| drop(b.settings.each.remove(setting)), setting);
        }
        refused(
            &|b| drop(b.settings.each.insert("more".into(), "x".into())),
            "another more",
        );
        let set = |name: &'static str, value: Variable| {
            move |b: &mut Build| drop(b.settings.variables.insert(name.into(), value.clone()))
        };
        refused(&set("LD_PRELOAD", plain("/x")), "variable LD_PRELOAD");
        refused(&set("POOL_NAME", plain("other")), "variable POOL_NAME");
        let secret = Variable {
            value: "acme-pool".into(),
            kind: "SECRETS_MANAGER".into(),
        };
        refused(&set("POOL_NAME", secret), "variable POOL_NAME");
        refused(
            &|b| drop(b.settings.variables.remove("POOL_NAME")),
            "variable POOL_NAME",
        );
        let other = plain("pool/aws/13-4f2c9e1b7a30");
        refused(&set(start::CLAIM, other), start::CLAIM);
        refused(&set(start::RUN_SHA256, plain("1")), start::RUN_SHA256);
        refused(&|b| b.session = true, "a person's session");
        for status in ["FAILED", "STOPPED", "TIMED_OUT", "IN_PROGRESS"] {
            refused(&|b| b.status = status.into(), status);
        }
        refused(&|b| b.project = "acme-pool-sign".into(), "acme-pool-sign");
        for (from, to) in [
            ("acme-pool-run-linux-x64", "other-pool-run-linux-x64"),
            ("acme-pool-run-linux-x64", "acme-pool-sign"),
            ("acme-pool-run-linux-x64", "acme-pool-run-"),
            ("111122223333", "444455556666"),
            ("us-west-2", "eu-west-1"),
        ] {
            refused(&|b| b.arn = b.arn.replace(from, to), "the build arn:aws");
        }

        let mut of_start = project.clone();
        of_start
            .settings
            .variables
            .insert(start::CLAIM.into(), plain(CLAIM));
        let said = judged(&build, &of_start, &of(&sha256)).unwrap_err();
        assert!(said.to_string().contains("which a start gives"), "{said}");
    }
}
