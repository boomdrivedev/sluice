//! Each example of `docs/codebuild-pool.md` is read by the code that uses it,
//! and all of them are of one run.

use std::collections::BTreeMap;

use serde_json::Value;
use sluice_core::policy::KeyArn;

use super::names::{self, Names};
use super::proof;
use super::start::{self, OfRun, OfSign, RunFile, Variables};

const PAGE: &str = include_str!("../../../../../docs/codebuild-pool.md");

/// The example of the page in the block fenced as `json <name>`.
fn example(name: &str) -> &'static str {
    let open = format!("```json {name}\n");
    let (_, rest) = PAGE
        .split_once(&open)
        .unwrap_or_else(|| panic!("the page has no block {name}"));
    let (text, _) = rest.split_once("\n```").expect("the block ends");
    text
}

fn texts(name: &str) -> BTreeMap<String, String> {
    serde_json::from_str(example(name)).unwrap_or_else(|e| panic!("{name}: {e}"))
}

/// The variables of a build of `project` that was started with `start`.
fn variables(project: &str, start: &str, given: &[&str]) -> Variables {
    let (mut all, start) = (texts(project), texts(start));
    let names: Vec<&str> = start.keys().map(String::as_str).collect();
    let mut given = given.to_vec();
    given.sort_unstable();
    assert_eq!(names, given, "a start gives these and no more");
    all.extend(start);
    all
}

#[test]
fn the_documents_of_the_codebuild_pool_parse() {
    let run = variables("project-run", "start-run", &start::OF_A_RUN);
    let sign = variables("project-sign", "start-sign", &start::OF_A_SIGN);
    let (run, sign) = (
        OfRun::read(&run).ok().unwrap(),
        OfSign::read(&sign).unwrap(),
    );

    let bytes = example("run").as_bytes().to_vec();
    let file = RunFile::read(bytes.clone(), &run.sha256).unwrap();
    assert_eq!(RunFile::of(file.run).unwrap().bytes, bytes);
    assert_eq!((&run.sha256, &run.claim), (&sign.sha256, &sign.claim));

    let key = KeyArn::read(&sign.key).unwrap();
    let of = Names::with(&key, run.own.region().into(), run.own.pool.clone());
    let start = of.start(&sign.repository, &run.claim);
    let named: Value = serde_json::from_str(example("names")).unwrap();
    let machine = of.run_machine("linux-x64");
    let [first, ..] = start.signs();
    assert_eq!(
        named,
        serde_json::json!({
            "start": start.run(),
            "run": of.execution(&machine, start.run()),
            "sign": of.execution(&of.sign_machine(), &first),
        })
    );
    assert_eq!(run.own.machine(), machine);
    assert_eq!(sign.own.machine(), of.sign_machine());
    assert_eq!(
        (&run.own.bucket, &sign.own.bucket),
        (&of.bucket(), &of.bucket())
    );
    assert_eq!(sign.run, start.run_file());
    let host = format!("https://{}.s3.us-west-2.amazonaws.com/", of.bucket());
    for (address, key) in [(&run.run, start.run_file()), (&run.source, start.source())] {
        assert!(address.starts_with(&format!("{host}{key}?")), "{address}");
    }
    assert_eq!(sign.run_build, run.own.build);
    let asked = proof::Of {
        pool: &sign.own.pool,
        builds: &of.builds(),
        claim: &sign.claim,
        sha256: &sign.sha256,
    };
    assert_eq!(proof::project_of(&sign.run_build, &asked).unwrap(), machine);

    for text in [
        format!("`runs/<the build's ARN>/{}`", names::RUN_ZIP),
        format!("`runs/<the build's ARN>/{}`", names::SIGNED_RESULT),
        format!("metadata `{}`", super::POLICY),
    ] {
        assert!(PAGE.contains(&text), "{text}");
    }
}
