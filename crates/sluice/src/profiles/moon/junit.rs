//! A task's JUnit report, read as the rerun convention spells it, which
//! cargo-nextest writes for its retries as Maven Surefire does: the one
//! thing sluice reads inside a task, for the quarantine of a flaky test
//! (`a-flaky-test-is-quarantined-by-the-gate-and-keeps-running@5fbb3f7f0039`).
//!
//! Each `<testcase>` is a test, named `<classname>::<name>`, or `<name>`
//! where its `classname` is empty or absent. A case holding `<failure>` or
//! `<error>` failed; one holding `<flakyFailure>` or `<flakyError>` and
//! neither of those is flaky; one holding `<skipped>` is skipped; any other
//! passed. A test named in two reports of one task, or twice in one, reads
//! as its worst: failed, then flaky, then passed.
//!
//! Nothing else of a report is read, and what is read is cleaned here, before
//! any list, event or answer holds it: of each secret that the run was given
//! ([`Scrub::scrub_name`]), so tests that differ in such a secret alone are
//! one test, and then of what the store can not hold, such as a path of this
//! computer ([`sluice_core::told::name`])
//! (`no-tool-repeats-a-secret-or-a-private-name@05fee066a88b`). So are the
//! words of why a report was not read, which can quote it.
//!
//! A report that does not parse, has a root other than `<testsuites>` or
//! `<testsuite>`, or names more than [`MAX_FAILED`] failed tests leaves its
//! task's tests unread, with why, naming no test.

use std::collections::BTreeMap;

use sluice_seams::TaskTests;

use crate::scrub::Scrub;

/// The most failed tests a task's reports may name and be read: the bound
/// keeps a result small, and a run with more failures is not one a
/// quarantine can pass.
pub const MAX_FAILED: usize = 100;

/// A test's state in a report, worst last.
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
enum State {
    Skipped,
    Passed,
    Flaky,
    Failed,
}

/// Read a task's reports, each `(path, content)`, together, cleaned by
/// `scrub`, which knows the secrets that their run was given.
pub fn read<'a>(reports: impl IntoIterator<Item = (&'a str, &'a str)>, scrub: &Scrub) -> TaskTests {
    let mut tests = BTreeMap::new();
    for (path, content) in reports {
        if let Err(why) = read_one(path, content, scrub, &mut tests) {
            return TaskTests::Unread {
                why: scrub.scrub(&why),
            };
        }
    }
    let mut read = (Vec::new(), Vec::new(), Vec::new());
    for (name, state) in tests {
        match state {
            State::Failed => read.0.push(name),
            State::Flaky => read.1.push(name),
            State::Passed => read.2.push(name),
            State::Skipped => {}
        }
    }
    if read.0.len() > MAX_FAILED {
        return TaskTests::Unread {
            why: format!(
                "its report names {} failed tests, more than the {MAX_FAILED} a report may name",
                read.0.len()
            ),
        };
    }
    TaskTests::Read {
        failed: read.0,
        flaky: read.1,
        passed: read.2,
    }
}

/// Add each test of one report to `tests`, each at its worst.
fn read_one(
    path: &str,
    content: &str,
    scrub: &Scrub,
    tests: &mut BTreeMap<String, State>,
) -> Result<(), String> {
    let doc = roxmltree::Document::parse(content)
        .map_err(|e| format!("{path} does not parse as XML: {e}"))?;
    let root = doc.root_element().tag_name().name();
    if root != "testsuites" && root != "testsuite" {
        return Err(format!(
            "{path} is not a JUnit report: its root is <{root}>, not <testsuites> or <testsuite>"
        ));
    }
    for case in doc
        .root_element()
        .descendants()
        .filter(|n| n.has_tag_name("testcase"))
    {
        let name = case.attribute("name").unwrap_or_default();
        let name = match case.attribute("classname").filter(|c| !c.is_empty()) {
            Some(class) => format!("{class}::{name}"),
            None => name.to_string(),
        };
        let holds = |tags: &[&str]| {
            case.children()
                .any(|c| c.is_element() && tags.contains(&c.tag_name().name()))
        };
        let state = if holds(&["failure", "error"]) {
            State::Failed
        } else if holds(&["flakyFailure", "flakyError"]) {
            State::Flaky
        } else if holds(&["skipped"]) {
            State::Skipped
        } else {
            State::Passed
        };
        let name = sluice_core::told::name(&scrub.scrub_name(&name));
        let at = tests.entry(name).or_insert(state);
        *at = (*at).max(state);
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    fn suite(cases: &str) -> String {
        format!(
            r#"<?xml version="1.0" encoding="UTF-8"?>
<testsuites name="nextest-run" tests="1" failures="0" errors="0">
  <testsuite name="app" tests="1" disabled="0" errors="0" failures="0">
    {cases}
  </testsuite>
</testsuites>"#
        )
    }

    fn read_of(cases: &str) -> TaskTests {
        let report = suite(cases);
        read(
            [("app/target/junit/app.xml", report.as_str())],
            &Scrub::shapes(),
        )
    }

    /// What cleans the reports of a run that was given `value` as a secret.
    fn given(value: &str) -> Scrub {
        let given = [("APP_PASSWORD".to_string(), value.to_string())];
        Scrub::with(std::iter::empty(), given.into_iter())
    }

    fn of(failed: &[&str], flaky: &[&str], passed: &[&str]) -> TaskTests {
        let names = |n: &[&str]| n.iter().map(|s| s.to_string()).collect();
        TaskTests::Read {
            failed: names(failed),
            flaky: names(flaky),
            passed: names(passed),
        }
    }

    /// A case that failed and then passed on a retry is flaky.
    #[test]
    fn a_test_that_passed_on_a_retry_is_flaky() {
        let tests = read_of(
            r#"<testcase classname="app::cli" name="a_refund_is_refused" time="0.1">
                 <flakyFailure message="first try" type="test failure">panicked</flakyFailure>
                 <system-out>ok</system-out>
               </testcase>
               <testcase classname="app::cli" name="totals_add_up"/>"#,
        );
        assert_eq!(
            tests,
            of(
                &[],
                &["app::cli::a_refund_is_refused"],
                &["app::cli::totals_add_up"]
            )
        );
        let error = read_of(
            r#"<testcase classname="app::cli" name="a_refund_is_refused">
                 <flakyError type="error">aborted</flakyError>
               </testcase>"#,
        );
        assert_eq!(error, of(&[], &["app::cli::a_refund_is_refused"], &[]));
    }

    /// A name with a path of this computer in it is the one that the list of
    /// quarantined tests holds, so that the list excuses its failure.
    #[test]
    fn a_name_with_a_path_is_the_one_that_the_list_holds() {
        let raw = "app::cli::reads[/Users/ann/x.csv]";
        let failure = read_of(
            r#"<testcase classname="app::cli" name="reads[/Users/ann/x.csv]">
                 <failure type="test failure">panicked</failure>
               </testcase>"#,
        );
        let listed = sluice_core::told::name(raw);
        assert!(listed.contains("<path>"), "{listed}");
        assert_eq!(failure, of(&[&listed], &[], &[]));
    }

    /// A test named for a secret that its run was given is in every list
    /// without it, in its class too, and has one name in each run, also where
    /// each run is given another value: the digest that ends a changed name
    /// is of the name without it.
    #[test]
    fn a_name_holds_no_secret_that_its_run_was_given() {
        let named = |value: &str| {
            let report = suite(&format!(
                r#"<testcase classname="app::{value}" name="logs_in"><failure/></testcase>
                   <testcase classname="app" name="opens[{value}]"><flakyFailure/></testcase>
                   <testcase classname="app" name="reads[/Users/ann/x.csv {value}]"/>"#
            ));
            read([("app.xml", report.as_str())], &given(value))
        };
        let first = named("made-up-by-this-test");
        let path = sluice_core::told::name("app::reads[/Users/ann/x.csv [redacted]]");
        assert_eq!(
            first,
            of(
                &["app::[redacted]::logs_in"],
                &["app::opens[[redacted]]"],
                &[&path]
            )
        );
        assert_eq!(named("another-made-up-value"), first);
    }

    /// Tests that differ in a secret alone are one test, which reads as its
    /// worst.
    #[test]
    fn two_names_that_a_secret_alone_parts_are_one_test() {
        let report = suite(
            r#"<testcase classname="app" name="opens[made-up-one]"/>
               <testcase classname="app" name="opens[made-up-two]"><failure/></testcase>"#,
        );
        let env = [("A_TOKEN", "made-up-one"), ("B_TOKEN", "made-up-two")];
        let env = env.map(|(k, v)| (k.to_string(), v.to_string()));
        let scrub = Scrub::with(std::iter::empty(), env.into_iter());
        let tests = read([("app.xml", report.as_str())], &scrub);
        assert_eq!(tests, of(&["app::opens[[redacted]]"], &[], &[]));
    }

    /// Why a report was not read quotes no secret of the run's.
    #[test]
    fn why_a_report_is_unread_holds_no_secret() {
        let value = "made-up-by-this-test";
        for report in [
            format!("<{value}/>"),
            format!("<testsuites><a></{value}></testsuites>"),
        ] {
            match read([("app.xml", report.as_str())], &given(value)) {
                TaskTests::Unread { why } => {
                    assert!(why.contains("app.xml") && !why.contains(value), "{why}")
                }
                read => panic!("{read:?}"),
            }
        }
    }

    /// A case holding a `<failure>`, with its retries' `<rerunFailure>`s, or
    /// an `<error>`, failed.
    #[test]
    fn a_test_that_failed_every_try_failed() {
        let tests = read_of(
            r#"<testcase classname="app::cli" name="totals_add_up">
                 <failure message="assertion failed" type="test failure">panicked</failure>
                 <rerunFailure type="test failure">panicked</rerunFailure>
                 <rerunFailure type="test failure">panicked</rerunFailure>
               </testcase>
               <testcase classname="app::cli" name="it_aborts">
                 <error type="SIGSEGV">signal 11</error>
               </testcase>
               <testcase classname="app::cli" name="both">
                 <failure/>
                 <flakyFailure/>
               </testcase>"#,
        );
        assert_eq!(
            tests,
            of(
                &[
                    "app::cli::both",
                    "app::cli::it_aborts",
                    "app::cli::totals_add_up"
                ],
                &[],
                &[]
            )
        );
    }

    /// A case with an empty or no `classname` is named by its name alone.
    #[test]
    fn a_test_with_no_classname_is_named_by_its_name() {
        let tests = read_of(
            r#"<testcase name="it_starts"/>
               <testcase classname="" name="it_stops"/>
               <testcase classname="app" name="it_runs"/>"#,
        );
        assert_eq!(
            tests,
            of(&[], &[], &["app::it_runs", "it_starts", "it_stops"])
        );
    }

    /// A skipped case is in none of the lists.
    #[test]
    fn a_skipped_test_is_neither_failed_nor_flaky() {
        let tests = read_of(
            r#"<testcase classname="app" name="ignored"><skipped/></testcase>
               <testcase classname="app" name="runs"/>"#,
        );
        assert_eq!(tests, of(&[], &[], &["app::runs"]));
    }

    /// A test in two reports reads as its worst: failed over flaky over
    /// passed.
    #[test]
    fn a_test_in_two_reports_reads_as_its_worst() {
        let first = suite(
            r#"<testcase classname="app" name="a"/>
               <testcase classname="app" name="b"><flakyFailure/></testcase>
               <testcase classname="app" name="c"><flakyFailure/></testcase>
               <testcase classname="app" name="d"><skipped/></testcase>"#,
        );
        let second = suite(
            r#"<testcase classname="app" name="a"><flakyFailure/></testcase>
               <testcase classname="app" name="b"><failure/></testcase>
               <testcase classname="app" name="c"/>
               <testcase classname="app" name="d"/>"#,
        );
        let tests = read(
            [("one.xml", first.as_str()), ("two.xml", second.as_str())],
            &Scrub::shapes(),
        );
        assert_eq!(tests, of(&["app::b"], &["app::a", "app::c"], &["app::d"]));
        let single = suite(r#"<testsuite name="app"><testcase name="x"/></testsuite>"#);
        let root = r#"<testsuite name="app"><testcase name="y"><failure/></testcase></testsuite>"#;
        assert_eq!(
            read(
                [("a.xml", single.as_str()), ("b.xml", root)],
                &Scrub::shapes()
            ),
            of(&["y"], &[], &["x"])
        );
    }

    /// A file that does not parse, or whose root is neither root JUnit
    /// gives, leaves the task unread, saying why and naming the file.
    #[test]
    fn a_file_that_is_not_junit_is_unread() {
        let good = suite(r#"<testcase classname="app" name="a"><failure/></testcase>"#);
        let other = r#"<?xml version="1.0"?><coverage line-rate="0.9"/>"#;
        match read(
            [("app.xml", good.as_str()), ("cov.xml", other)],
            &Scrub::shapes(),
        ) {
            TaskTests::Unread { why } => {
                assert!(
                    why.contains("cov.xml") && why.contains("<coverage>"),
                    "{why}"
                )
            }
            read => panic!("{read:?}"),
        }
        match read(
            [("app.xml", "<testsuites><testcase></testsuites>")],
            &Scrub::shapes(),
        ) {
            TaskTests::Unread { why } => {
                assert!(why.starts_with("app.xml does not parse as XML"), "{why}")
            }
            read => panic!("{read:?}"),
        }
    }

    /// A report naming more failed tests than the bound is unread; one at
    /// the bound is read.
    #[test]
    fn a_report_with_more_than_100_failures_is_unread() {
        let cases = |n: usize| {
            (0..n)
                .map(|i| format!(r#"<testcase classname="app" name="t{i}"><failure/></testcase>"#))
                .collect::<String>()
        };
        match read_of(&cases(MAX_FAILED)) {
            TaskTests::Read { failed, .. } => assert_eq!(failed.len(), MAX_FAILED),
            read => panic!("{read:?}"),
        }
        match read_of(&cases(MAX_FAILED + 1)) {
            TaskTests::Unread { why } => assert!(why.contains("101 failed tests"), "{why}"),
            read => panic!("{read:?}"),
        }
    }
}
