//! The CLI over the fakes: the walkthrough's output and exits.

/// The parts of the tests' support that these tests take.
mod support {
    pub mod aws;
    pub mod aws_here;
    pub mod fake_host;
    pub mod folders;
    pub mod http;
    pub mod kit;

    pub use fake_host::*;
    pub use folders::*;
    pub use kit::*;
}

use std::cell::{Cell, RefCell};
use std::time::Duration;

use clap::Parser;
use sluice::{run, Cli, Pause, CONFLICT, FAILED, LANDED};
use sluice_core::policy::POLICY_PATH;
use sluice_fakes::Fakes;
use sluice_seams::{Changes, Outcome, Rev, State};

/// The fakes' host process on this thread sends `doc` to its subscribers,
/// whatever the records hold, until the guard is dropped.
pub fn host_sends(doc: &serde_json::Value) -> Sends {
    host_sends_on(doc);
    Sends
}

/// The fakes' host process on this thread sends `doc` from now on.
pub fn host_sends_on(doc: &serde_json::Value) {
    support::fake_host::SENDS.with(|s| *s.borrow_mut() = Some(doc.clone()));
}

/// The document the fakes' host process on this thread last sent a
/// subscriber; `None` before the first.
pub fn sent() -> Option<serde_json::Value> {
    support::fake_host::SENT.with(|s| s.borrow().clone())
}

/// While it lives, the fakes' host process sends the document a test set.
pub struct Sends;

impl Drop for Sends {
    fn drop(&mut self) {
        support::fake_host::SENDS.with(|s| *s.borrow_mut() = None);
    }
}

/// The fakes' host process on this thread ends at its next ask, killed:
/// it lets the reader's place go, answers that ask with nothing, and the
/// next ask finds one started again, which takes the place afresh.
pub fn end_host_process() {
    support::fake_host::ENDS.with(|e| e.set(true));
}

const BRANCH: &str = "bolt/concurrent-units";

/// A branch's status names its queue's home under its first line; every
/// branch of these fakes is kept in this host's own files, its policy
/// naming no signer.
const HOME: &str = "its queue is in this host's own files";

const POLICY: &str = "[branches.\"bolt/*\"]\nrequire = [\"#gate\"]\nparallel = 4\ntrust = [\"open\", \"sandbox\", \"container\"]\n";

struct Rounds(Cell<usize>);

impl Pause for Rounds {
    fn pause(&self) -> bool {
        self.0.set(self.0.get() + 1);
        assert!(self.0.get() < 50, "waited too long");
        true
    }
}

fn setup() -> Fakes {
    let f = Fakes::new();
    f.world.init(
        BRANCH,
        &[
            (".config/sluice.toml", POLICY),
            ("plugin/lib/plan.py", "plan"),
            ("tests/t_cards.py", "cards"),
        ],
    );
    f.world.task("tests:t-batch-cards", "tests/");
    f.world.task("plugin:test", "plugin/");
    f
}

fn sluice(f: &Fakes, args: &[&str]) -> (i32, String) {
    sluice_under(f, None, args)
}

/// `sluice <args>` over the fakes, started under `caller`'s trace context:
/// its exit and what it said.
fn sluice_under(
    f: &Fakes,
    caller: Option<sluice::telemetry::Caller>,
    args: &[&str],
) -> (i32, String) {
    let cli = Cli::try_parse_from(std::iter::once("sluice").chain(args.iter().copied())).unwrap();
    sluice_cli(f, Cli { caller, ..cli })
}

/// `cli` run over the fakes: its exit and what it said.
fn sluice_cli(f: &Fakes, cli: Cli) -> (i32, String) {
    let mut out = Vec::new();
    let code = settled(|| {
        run(
            cli,
            f.seams(),
            &support::FakeHost::new(f.world.clone(), 0),
            &(),
            &(),
            &f.clock,
            &Rounds(Cell::new(0)),
            &mut out,
        )
    })
    .unwrap();
    (code, String::from_utf8(out).unwrap())
}

/// The version of sluice the fakes' host is, unless a test names another.
fn fakes() -> String {
    support::FAKES_VERSION.to_string()
}

/// The fakes' host on this thread is a sluice of `version` while `run`
/// runs, `None` for a sluice whose package names no version; then of the
/// fakes' version again.
fn as_sluice_of<T>(version: Option<&str>, run: impl FnOnce() -> T) -> T {
    let version = version.map(|v| {
        &*Box::leak(Box::new(
            sluice::version::Version::parse(v).expect("a version"),
        ))
    });
    support::VERSION.with(|c| c.set(version));
    let ran = run();
    support::VERSION.with(|c| c.set(Some(&support::FAKES_VERSION)));
    ran
}

/// What a pool's setup or check says from a sluice of no version, as
/// `sluice <command>`.
fn needs_a_release(command: &str) -> String {
    format!(
        "sluice {command} needs a sluice installed from a release: this sluice's package names \
         no version (revision {})",
        sluice::REVISION
    )
}

/// The error `sluice <args>` stops with, in its words.
fn sluice_err(f: &Fakes, args: &[&str]) -> String {
    let cli = Cli::try_parse_from(std::iter::once("sluice").chain(args.iter().copied())).unwrap();
    let mut out = Vec::new();
    let e = settled(|| {
        run(
            cli,
            f.seams(),
            &support::FakeHost::new(f.world.clone(), 0),
            &(),
            &(),
            &f.clock,
            &Rounds(Cell::new(0)),
            &mut out,
        )
    })
    .expect_err("an error");
    format!("{e:#}")
}

/// `command`, a sluice run in this process.
fn settled<T>(command: impl FnOnce() -> T) -> T {
    command()
}

/// What a waiting command says while it waits, a submission's state or
/// its combination's progress, left out where a test reads the outcome it
/// ends with.
fn outcome(out: &str) -> Vec<&str> {
    out.lines()
        .filter(|l| {
            !(l.starts_with('#') || l.starts_with("testing ") && !l.contains(" tasks to run, "))
        })
        .collect()
}

fn work(f: &Fakes, worktree: &str, agent: &str, changes: &[(&str, Option<&str>)]) {
    let head = f.world.work(&f.world.tip(BRANCH), changes);
    f.world.session(worktree, agent, &head);
}

#[test]
fn submit_waits_and_lands() {
    let f = setup();
    work(
        &f,
        "unit/touches",
        "crw-1-unit-1",
        &[("plugin/lib/plan.py", Some("touched"))],
    );
    let (code, out) = sluice(&f, &["submit", BRANCH, "--worktree", "unit/touches"]);
    let tip = f.world.tip(BRANCH);
    assert_eq!(code, LANDED);
    let lines: Vec<&str> = out.lines().collect();
    // While it waits, it says its combination and how long it has run.
    assert!(
        lines[1].starts_with(&format!("testing {BRANCH} + #1 · "))
            && lines[1].ends_with(" of 1h00m"),
        "{out}"
    );
    assert_eq!(
        [&lines[..1], &lines[2..]].concat(),
        [
            format!("submission 1 to {BRANCH} · nothing queued ahead"),
            format!("testing {BRANCH} + #1 · 2 tasks to run, 0 replayed"),
            format!("passed · landed as {}", &tip.0[..7]),
        ]
    );
}

/// satisfies: `a-landing-the-forge-refused-is-held-with-its-words-for-its-submitters`:
/// a waiting submit whose landing the forge refuses while it waits exits 6
/// with the forge's words; a wait's document is the submission's record
/// with the refusal; `sluice status <n>` gives the refused submission's row
/// with the words, and a submission queued behind it waits behind the held
/// landing; and every document of a held submission, the wait's, `sluice
/// status <n> --json`'s, `sluice status <branch> --all --json`'s and the
/// inbox's, gives `refused` and the refusal's `notice`.
#[test]
fn a_landing_the_forge_refused_is_told_with_its_words() {
    let f = setup();
    let words = "remote: error: GH013: Repository rule violations found for refs/heads/main.";
    f.world.forge_refuses(BRANCH, Some(words));
    work(
        &f,
        "unit/touches",
        "crw-1-unit-1",
        &[("plugin/lib/plan.py", Some("touched"))],
    );
    let (code, out) = sluice(&f, &["submit", BRANCH, "--worktree", "unit/touches"]);
    assert_eq!(code, sluice::REFUSED, "{out}");
    assert!(
        out.contains(&format!("held: the forge refused its landing: {words}")),
        "{out}"
    );

    let (code, out) = sluice(&f, &["wait", "1", "--json"]);
    assert_eq!(code, sluice::REFUSED, "{out}");
    let doc: serde_json::Value = serde_json::from_str(&out).unwrap();
    assert_eq!(doc["id"], 1, "{doc}");
    held_record(&doc, words);

    work(
        &f,
        "unit/cards",
        "crw-1-unit-2",
        &[("tests/t_cards.py", Some("cards 2"))],
    );
    let (code, out) = sluice(
        &f,
        &["submit", BRANCH, "--worktree", "unit/cards", "--no-wait"],
    );
    assert_eq!(code, 0, "{out}");
    sluice(&f, &["step", BRANCH]);
    let (code, out) = sluice(&f, &["status", "1"]);
    assert_eq!(code, 0, "{out}");
    let row = out
        .lines()
        .find(|l| l.trim_start().starts_with("#1 "))
        .unwrap_or_else(|| panic!("#1's row: {out}"));
    assert!(
        row.ends_with(&format!("held: the forge refused its landing: {words}")),
        "{row}"
    );
    let (_, out) = sluice(&f, &["status", "2"]);
    let row = out
        .lines()
        .find(|l| l.trim_start().starts_with("#2 "))
        .unwrap_or_else(|| panic!("#2's row: {out}"));
    assert!(
        row.ends_with("waits behind the landing the forge refused of #1 unit/touches"),
        "{row}"
    );

    // Every document of #1's record carries the refusal and its notice,
    // and its delivery under `1:refused`; #2, queued, has neither.
    let (code, out) = sluice(&f, &["status", "1", "--json"]);
    assert_eq!(code, 0, "{out}");
    let one: serde_json::Value = serde_json::from_str(&out).unwrap();
    held_record(&one, words);
    assert_eq!(one["delivery"]["key"], "1:refused", "{one}");
    let (code, out) = sluice(&f, &["status", "2", "--json"]);
    assert_eq!(code, 0, "{out}");
    let two: serde_json::Value = serde_json::from_str(&out).unwrap();
    assert!(two.get("refused").is_none(), "{two}");
    assert!(two.get("notice").is_none(), "{two}");
    let (code, out) = sluice(&f, &["status", BRANCH, "--all", "--json"]);
    assert_eq!(code, 0, "{out}");
    let all: serde_json::Value = serde_json::from_str(&out).unwrap();
    let one = all["submissions"]
        .as_array()
        .and_then(|subs| subs.iter().find(|s| s["id"] == 1))
        .unwrap_or_else(|| panic!("#1 among the submissions: {all}"));
    held_record(one, words);
    let (code, out) = sluice(&f, &["inbox", "--worktree", "unit/touches", "--json"]);
    assert_eq!(code, 0, "{out}");
    let inbox: serde_json::Value = serde_json::from_str(&out).unwrap();
    let outcomes = inbox["outcomes"].as_array().unwrap();
    assert_eq!(outcomes.len(), 1, "{inbox}");
    assert_eq!(outcomes[0]["id"], 1, "{inbox}");
    held_record(&outcomes[0], words);
    assert_eq!(outcomes[0]["delivery"]["key"], "1:refused", "{inbox}");
}

/// satisfies: `a-key-the-tree-does-not-bear-out-holds-the-branch@96f536086318`:
/// `sluice inbox --json` gives a submission that a hold keeps, whose session
/// could not be prompted, `waiting`, with the hold's notice and its delivery
/// under the hold's key; the inbox's text gives the notice and the command
/// that confirms it.
#[test]
fn a_hold_on_a_key_is_given_by_the_inbox() {
    let f = Fakes::new();
    f.world.init(
        "main",
        &[
            (
                POLICY_PATH,
                "[tests]\nrunner = \"fake\"\n\n[branches.main]\nrequire = [\"#gate\"]\n\
                 trust = [\"box\"]\nremote = \"origin\"\n\n\
                 [signers.box]\nssh = \"box ssh-ed25519 AAAA\"\n",
            ),
            ("a/lib", "a1"),
        ],
    );
    f.world.task("a:test", "a/");
    f.world.signs_as("box");
    f.world.lacks("a:test", Some("a/settings"));
    f.world.not_delivering("agent-a");
    let head = f.world.work(&f.world.tip("main"), &[("a/lib", Some("a2"))]);
    f.world.session("unit/a", "agent-a", &head);
    let (code, out) = sluice(&f, &["submit", "main", "--worktree", "unit/a", "--no-wait"]);
    assert_eq!(code, 0, "{out}");
    f.world.be_host("a");
    for _ in 0..4 {
        pool_lead(&f).step("main").unwrap();
    }

    let (code, out) = sluice(&f, &["inbox", "--worktree", "unit/a", "--json"]);
    assert_eq!(code, 0, "{out}");
    let inbox = json(&out);
    let outcomes = inbox["outcomes"].as_array().unwrap();
    assert_eq!(outcomes.len(), 1, "{inbox}");
    let one = &outcomes[0];
    assert_eq!(
        (&one["id"], &one["state"]),
        (&1.into(), &"waiting".into()),
        "{one}"
    );
    let notice = one["notice"].as_str().unwrap();
    assert!(
        notice
            .starts_with("[sluice] #1 waits on main, and nobody is blamed: a:test read a/settings"),
        "{notice}"
    );
    let key = one["delivery"]["key"].as_str().unwrap();
    assert!(key.starts_with("1:held-"), "{one}");
    assert_eq!(one["delivery"]["state"], "owed", "{one}");

    let (code, out) = sluice(&f, &["inbox", "--worktree", "unit/a"]);
    assert_eq!(code, 0, "{out}");
    assert!(out.starts_with(notice), "{out}");
    assert!(out.contains(&format!("sluice confirm {key}")), "{out}");
}

/// `doc`, a refused submission's document, as every document of its record
/// gives it: `state` `refused`, `refused` with the forge's `words` and when,
/// and the notice of the refusal, naming it and the words.
fn held_record(doc: &serde_json::Value, words: &str) {
    assert_eq!(doc["state"], "refused", "{doc}");
    assert_eq!(doc["refused"]["words"], words, "{doc}");
    assert!(doc["refused"]["at"].is_string(), "{doc}");
    let notice = doc["notice"]
        .as_str()
        .unwrap_or_else(|| panic!("a notice: {doc}"));
    assert!(
        notice.starts_with(&format!("[sluice] #{}'s landing", doc["id"])),
        "{notice}"
    );
    assert!(notice.contains(words), "{notice}");
}

/// `a-hand-over-confirms-nothing-by-itself`: a waiting submit under
/// `--confirm-landing`, as `wt submit` gives it where the worktree goes
/// once it lands, hands its landing over by `wait` and confirms it on
/// receipt; a blame it reports is handed over and stays owed.
#[test]
fn a_waiting_submit_confirms_its_landing_on_receipt_and_leaves_a_blame_owed() {
    let f = setup();
    // In no pane: the round hands nothing over by notice.
    f.world.not_delivering("crw-1-unit-1");
    f.world.not_delivering("crw-1-unit-2");
    work(
        &f,
        "unit/touches",
        "crw-1-unit-1",
        &[("plugin/lib/plan.py", Some("touched"))],
    );
    let (code, out) = sluice(
        &f,
        &[
            "submit",
            BRANCH,
            "--worktree",
            "unit/touches",
            "--confirm-landing",
        ],
    );
    assert_eq!(code, LANDED, "{out}");
    let (_, out) = sluice(&f, &["status", "1", "--json"]);
    let d = &json(&out)["delivery"];
    assert_eq!(d["key"], "1:landed", "{d}");
    assert_eq!(d["state"], "done", "{d}");
    assert_eq!(d["handed"][0]["by"], "wait", "{d}");
    assert!(d["confirmed"].is_string(), "{d}");

    f.world
        .fails_with("tests:t-batch-cards", "tests/t_cards.py", "broken");
    work(
        &f,
        "unit/broken",
        "crw-1-unit-2",
        &[("tests/t_cards.py", Some("broken"))],
    );
    let (code, out) = sluice(
        &f,
        &[
            "submit",
            BRANCH,
            "--worktree",
            "unit/broken",
            "--confirm-landing",
        ],
    );
    assert_eq!(code, FAILED, "{out}");
    let (_, out) = sluice(&f, &["status", "2", "--json"]);
    let d = &json(&out)["delivery"];
    assert_eq!(d["state"], "owed", "{d}");
    assert_eq!(d["handed"][0]["by"], "wait", "{d}");
    assert!(d["confirmed"].is_null(), "{d}");
}

/// A wait from a worktree whose submission has landed ends at once with
/// its landing, and runs no round, which would start the submission queued
/// behind it.
#[test]
fn a_wait_on_a_landed_submission_runs_no_round() {
    let f = setup();
    work(&f, "unit/a", "agent-a", &[("plugin/a", Some("a"))]);
    let (code, out) = sluice(&f, &["submit", BRANCH, "--worktree", "unit/a"]);
    assert_eq!(code, LANDED, "{out}");
    work(&f, "unit/b", "agent-b", &[("tests/b", Some("b"))]);
    sluice(&f, &["submit", BRANCH, "--worktree", "unit/b", "--no-wait"]);
    let (code, out) = sluice(&f, &["wait", BRANCH, "--worktree", "unit/a"]);
    assert_eq!(code, LANDED, "{out}");
    assert_eq!(state_of(&f, 2), "queued");
}

#[test]
fn submit_fails_and_names_the_combination() {
    let f = setup();
    f.world
        .fails_with("tests:t-batch-cards", "tests/t_cards.py", "broken");
    work(
        &f,
        "unit/touches",
        "crw-1-unit-1",
        &[("plugin/lib/plan.py", Some("touched"))],
    );
    // Behind #1, so tested on top of it.
    work(
        &f,
        "unit/batch-review",
        "crw-1-unit-2",
        &[
            ("tests/t_cards.py", Some("broken")),
            ("plugin/notes", Some("n")),
        ],
    );
    let (_, _) = sluice(
        &f,
        &["submit", BRANCH, "--worktree", "unit/touches", "--no-wait"],
    );
    let (code, out) = sluice(&f, &["submit", BRANCH, "--worktree", "unit/batch-review"]);
    assert_eq!(code, FAILED);
    let lines = outcome(&out);
    assert_eq!(
        lines[0],
        format!("submission 2 to {BRANCH} · 1 queued ahead (#1)")
    );
    assert!(lines[1].starts_with(&format!("testing {BRANCH} + #1 + #2 · ")));
    assert_eq!(lines[2], "failed: tests:t-batch-cards");
    assert!(lines[3].starts_with(&format!("  on {BRANCH} + #1 + #2 (")));
    assert_eq!(
        lines[4],
        "  #1 passed on its own, so the failure is from this submission"
    );
    // Where the failed task's output is kept, and what it holds.
    let at = lines[5]
        .strip_prefix("  log of tests:t-batch-cards: ")
        .unwrap_or_else(|| panic!("{}", lines[5]));
    assert!(f
        .world
        .kept_log(at)
        .unwrap()
        .contains("tests:t-batch-cards failed"));
    assert!(lines[6].starts_with("  log of the run: "), "{}", lines[6]);
    assert_eq!(
        lines[7],
        "the agent working in unit/batch-review fixes it there and submits again"
    );
}

/// `a-failed-checks-output-is-kept-for-the-last-twenty-failed-combinations`:
/// a waiting submit and a status of the submission name where the failed
/// run's output is kept, after the failed test's own log; their `--json`,
/// and the worktree's inbox, give it as `run_logs`.
#[test]
fn a_failed_runs_output_is_named_by_wait_and_status() {
    let f = setup();
    f.world
        .fails_with("tests:t-batch-cards", "tests/t_cards.py", "broken");
    work(
        &f,
        "unit/batch-review",
        "crw-1-unit-2",
        &[("tests/t_cards.py", Some("broken"))],
    );
    let (code, out) = sluice(&f, &["submit", BRANCH, "--worktree", "unit/batch-review"]);
    assert_eq!(code, FAILED, "{out}");
    // The run's log, after the failed test's own.
    let run_log = |out: &str| -> String {
        let lines: Vec<&str> = out.lines().collect();
        let own = lines
            .iter()
            .position(|l| l.starts_with("  log of tests:t-batch-cards: "))
            .unwrap_or_else(|| panic!("{out}"));
        let run = lines
            .iter()
            .position(|l| l.starts_with("  log of the run: "))
            .unwrap_or_else(|| panic!("{out}"));
        assert!(own < run, "{out}");
        lines[run]["  log of the run: ".len()..].to_string()
    };
    let at = run_log(&out);
    assert!(at.ends_with("run.out"), "{at}");
    assert!(f.world.kept_log(&at).unwrap().ends_with(" printed\n"));
    let (_, out) = sluice(&f, &["status", "1"]);
    assert_eq!(run_log(&out), at, "{out}");

    let (_, out) = sluice(&f, &["status", "1", "--json"]);
    let doc = json(&out);
    assert!(doc["failed"][0]["log"].is_string(), "{doc}");
    assert_eq!(doc["run_logs"][0]["log"], at.as_str(), "{doc}");
    assert_eq!(doc["run_logs"].as_array().map(Vec::len), Some(1), "{doc}");
    let (code, out) = sluice(&f, &["inbox", "--worktree", "unit/batch-review", "--json"]);
    assert_eq!(code, 0, "{out}");
    let inbox = json(&out);
    let outcome = inbox["outcomes"]
        .as_array()
        .and_then(|o| o.iter().find(|o| o["id"] == 1))
        .unwrap_or_else(|| panic!("#1 in the inbox: {inbox}"));
    assert_eq!(outcome["run_logs"], doc["run_logs"], "{inbox}");
}

/// `a-check-the-run-did-not-judge-has-no-outcome`: a check the host could
/// not run is blamed on no one, and its way on names the agent working in
/// the worktree.
#[test]
fn a_check_the_host_could_not_run_is_submitted_again_by_the_agent_in_its_worktree() {
    let f = setup();
    f.world
        .cannot_run("tests:t-batch-cards", Some("no emulator on this host"));
    work(&f, "unit/a", "agent", &[("tests/t_cards.py", Some("x"))]);
    let (code, out) = sluice(&f, &["submit", BRANCH, "--worktree", "unit/a"]);
    assert_eq!(code, FAILED, "{out}");
    assert_eq!(
        out.lines().last(),
        Some(
            "the host could not run tests:t-batch-cards: once it can, the agent working in \
             unit/a submits again"
        ),
        "{out}"
    );
}

/// A failure on a system the gate names says which system.
#[test]
fn a_failure_names_its_system() {
    let f = Fakes::new();
    f.world.init(
        BRANCH,
        &[
            (
                ".config/sluice.toml",
                &format!(
                    "[systems]\nlinux-x64 = {{ os = \"linux\", arch = \"x86_64\" }}\n\n{}\
                     systems = [\"linux-x64\"]\n",
                    POLICY.replace(
                        "require = [\"#gate\"]",
                        "require = [\"tests:t-batch-cards\"]"
                    )
                ),
            ),
            ("tests/t_cards.py", "cards"),
        ],
    );
    f.world.task("tests:t-batch-cards", "tests/");
    f.world
        .fails_with("tests:t-batch-cards", "tests/t_cards.py", "broken");
    work(
        &f,
        "unit/a",
        "agent-a",
        &[("tests/t_cards.py", Some("broken"))],
    );
    let (code, out) = sluice(&f, &["submit", BRANCH, "--worktree", "unit/a"]);
    assert_eq!(code, FAILED);
    assert!(
        out.contains("failed: tests:t-batch-cards (linux-x64)\n"),
        "{out}"
    );
    assert!(
        out.contains("  log of tests:t-batch-cards (linux-x64): "),
        "{out}"
    );
    let (_, out) = sluice(&f, &["status", BRANCH, "--all"]);
    assert!(out.contains("tests:t-batch-cards (linux-x64) on "), "{out}");
    let (_, out) = sluice(&f, &["status", BRANCH, "--all", "--json"]);
    let v: serde_json::Value = serde_json::from_str(&out).unwrap();
    assert_eq!(v["submissions"][0]["failed"][0]["system"], "linux-x64");
}

/// `a-flaky-key-reads-as-the-policy-says-whatever-came-first`: a test read
/// as failed only because its inputs failed before
/// says it is flaky: that it passed in this run, when and on which
/// combination the same inputs failed, how the branch reads that, and
/// where both runs' logs are kept; and that the same head lands once the
/// operator sets the fail aside, or a real fix changes what the test
/// reads, never by a change to its inputs only to have it tested again.
/// `--json` carries the same, with when and on which host each run was,
/// and so does the overview's combination while it is listed.
#[test]
fn a_flaky_failure_says_so() {
    let f = setup();
    f.world
        .flaky("tests:t-batch-cards", &[Outcome::Fail, Outcome::Pass]);
    work(
        &f,
        "unit/batch-review",
        "crw-1-unit-2",
        &[("tests/t_cards.py", Some("flaky"))],
    );
    let (code, first) = sluice(&f, &["submit", BRANCH, "--worktree", "unit/batch-review"]);
    assert_eq!(code, FAILED, "{first}");
    let line = |out: &str, prefix: &str| -> String {
        out.lines()
            .find_map(|l| l.strip_prefix(prefix))
            .unwrap_or_else(|| panic!("no {prefix:?} in {out}"))
            .to_string()
    };
    let failed_on = line(&first, &format!("  on {BRANCH} + #1 ("));
    let failed_on = failed_on.trim_end_matches(')');
    let failed_log = line(&first, "  log of tests:t-batch-cards: ");

    // The same head again: the test runs, passes, and its key now holds
    // a pass and a fail, which the default policy reads as failed.
    let (code, out) = sluice(&f, &["submit", BRANCH, "--worktree", "unit/batch-review"]);
    assert_eq!(code, FAILED, "{out}");
    let (_, json) = sluice(&f, &["status", "2", "--json"]);
    let v: serde_json::Value = serde_json::from_str(&json).unwrap();
    let flaky = &v["failed"][0]["flaky"];
    assert_eq!(flaky["here"], "pass", "{json}");
    // When and where each run was, from the lines recorded before the
    // verdict: this run's `ran` line, and the run it contradicts.
    let last_ran = |f: &Fakes| {
        let log = String::from_utf8(f.world.files(BRANCH)["log.jsonl"].clone()).unwrap();
        log.lines()
            .rev()
            .map(|l| serde_json::from_str::<serde_json::Value>(l).unwrap())
            .find(|l| l["event"] == "ran" && l["task"] == "tests:t-batch-cards")
            .unwrap()
    };
    let ran = last_ran(&f);
    assert_eq!(ran["outcome"], "pass", "{ran}");
    assert_eq!(flaky["at"], ran["at"], "{json}");
    assert_eq!(flaky["host"], "fake-host", "{json}");
    assert_eq!(flaky["other"]["host"], "fake-host", "{json}");
    assert_eq!(flaky["other"]["outcome"], "fail", "{json}");
    assert_eq!(flaky["other"]["log"], failed_log.as_str(), "{json}");
    assert!(
        flaky["other"]["combination"]
            .as_str()
            .unwrap()
            .starts_with(failed_on),
        "{json}"
    );
    let (_, status) = sluice(&f, &["status", BRANCH, "--all"]);
    assert!(
        status.contains(&format!("tests:t-batch-cards (flaky) on {failed_on}")),
        "{status}"
    );
    let at = flaky["other"]["at"].as_str().unwrap();
    let this_log = v["failed"][0]["log"].as_str().unwrap();
    let run_log = v["run_logs"][0]["log"].as_str().unwrap();

    let lines = outcome(&out);
    assert_eq!(
        lines[0],
        format!("submission 2 to {BRANCH} · nothing queued ahead")
    );
    // The same combination as #1's: only this test of it is counted.
    assert_eq!(
        lines[1],
        format!("testing {BRANCH} + #2 · 1 tasks to run, 1 replayed")
    );
    assert_eq!(lines[2], "failed: tests:t-batch-cards (flaky)");
    assert!(lines[3].starts_with(&format!("  on {BRANCH} + #2 (")));
    assert_eq!(
        lines[4..],
        [
            format!(
                "  tests:t-batch-cards passed in this run and failed on the same inputs \
                 at {at} on {failed_on}"
            ),
            format!("  log of this run: {this_log}"),
            format!("  log of the run that failed: {failed_log}"),
            format!("  log of the run: {run_log}"),
            format!(
                "  {BRANCH} reads a test that passed and failed on the same inputs as failed \
                 (flaky = \"fail\")"
            ),
            "the same head lands once a real fix changes what tests:t-batch-cards reads; a \
             fail the host caused, not the test, is a fault of sluice"
                .to_string(),
        ],
        "{out}"
    );

    // A combination whose failure waits on one ahead of it to be blamed is
    // listed in the overview, with when and where each run was: on a branch
    // whose window has room for both.
    let f = setup();
    f.world
        .flaky("tests:t-batch-cards", &[Outcome::Fail, Outcome::Pass]);
    work(
        &f,
        "unit/batch-review",
        "crw-1-unit-2",
        &[("tests/t_cards.py", Some("flaky"))],
    );
    let (code, out) = sluice(&f, &["submit", BRANCH, "--worktree", "unit/batch-review"]);
    assert_eq!(code, FAILED, "{out}");
    f.world.hold_runs(true);
    work(
        &f,
        "unit/ahead",
        "crw-1-unit-1",
        &[("plugin/ahead", Some("a"))],
    );
    sluice(
        &f,
        &["submit", BRANCH, "--worktree", "unit/ahead", "--no-wait"],
    );
    sluice(
        &f,
        &[
            "submit",
            BRANCH,
            "--worktree",
            "unit/batch-review",
            "--no-wait",
        ],
    );
    sluice(&f, &["step", BRANCH]);
    f.world.complete(&tested(&f, 3));
    sluice(&f, &["step", BRANCH]);
    let (_, ov) = sluice(&f, &["overview", "--json"]);
    let ov: serde_json::Value = serde_json::from_str(&ov).unwrap();
    let c = ov["branches"][0]["candidates"]
        .as_array()
        .unwrap()
        .iter()
        .find(|c| c["submissions"] == serde_json::json!([2, 3]))
        .unwrap_or_else(|| panic!("{ov:#}"));
    let listed = &c["failed"][0]["flaky"];
    assert_eq!(c["state"], "failed", "{c:#}");
    assert_eq!(listed["here"], "pass", "{c:#}");
    assert_eq!(listed["at"], last_ran(&f)["at"], "{c:#}");
    assert_eq!(listed["host"], "fake-host", "{c:#}");
    assert_eq!(listed["other"]["host"], "fake-host", "{c:#}");
}

/// A submission whose run its time limit ended names the test the limit
/// cut off, with its log, says nothing was recorded for it and gives the
/// way on; the same head lands once the test ends in time, with nothing
/// under its key to read as flaky.
#[test]
fn a_timed_out_submission_names_the_test_the_limit_ended() {
    let f = setup();
    f.world.hangs("tests:t-batch-cards");
    work(
        &f,
        "unit/batch-review",
        "crw-1-unit-2",
        &[("tests/t_cards.py", Some("slow"))],
    );
    let (code, out) = sluice(&f, &["submit", BRANCH, "--worktree", "unit/batch-review"]);
    assert_eq!(code, FAILED, "{out}");
    let lines: Vec<&str> = out.lines().collect();
    assert!(
        lines.contains(
            &"timed out: tests:t-batch-cards was running when the time limit ended the run"
        ),
        "{out}"
    );
    assert!(
        lines
            .iter()
            .any(|l| l.starts_with("  log of tests:t-batch-cards: ")),
        "{out}"
    );
    assert!(
        lines.iter().any(|l| l.starts_with("  log of the run: ")),
        "{out}"
    );
    assert_eq!(
        lines.last().copied(),
        Some(
            "nothing was recorded for tests:t-batch-cards: if the host was slow, the agent \
             working in unit/batch-review submits the same head again; if tests:t-batch-cards \
             never ends, it fixes it there and submits again"
        ),
        "{out}"
    );
    assert!(!out.contains("not run:"), "{out}");

    f.world.ends_in_time("tests:t-batch-cards");
    let (code, out) = sluice(&f, &["submit", BRANCH, "--worktree", "unit/batch-review"]);
    assert_eq!(code, 0, "{out}");
    assert!(!out.contains("flaky"), "{out}");
}

/// A submission failed on a test read flaky against an earlier fail names
/// that fail and when it was recorded, says that the same head lands once a
/// real fix changes what the test reads and that a fail the host caused is
/// a fault of sluice, and names no command that sets a result aside and no
/// step of the operator's.
#[test]
fn a_flaky_failure_names_no_operators_step() {
    let f = setup();
    f.world
        .flaky("tests:t-batch-cards", &[Outcome::Fail, Outcome::Pass]);
    work(
        &f,
        "unit/batch-review",
        "crw-1-unit-2",
        &[("tests/t_cards.py", Some("flaky"))],
    );
    let submit = ["submit", BRANCH, "--worktree", "unit/batch-review"];
    assert_eq!(sluice(&f, &submit).0, FAILED);
    let (code, out) = sluice(&f, &submit);
    assert_eq!(code, FAILED, "the key reads flaky: {out}");
    let (_, json) = sluice(&f, &["status", "2", "--json"]);
    let v: serde_json::Value = serde_json::from_str(&json).unwrap();
    let at = v["failed"][0]["flaky"]["other"]["at"].as_str().unwrap();
    assert!(
        out.contains(&format!(
            "tests:t-batch-cards passed in this run and failed on the same inputs at {at}"
        )),
        "{out}"
    );
    assert!(
        out.contains("the same head lands once a real fix changes what tests:t-batch-cards reads"),
        "{out}"
    );
    assert!(
        out.contains("a fail the host caused, not the test, is a fault of sluice"),
        "{out}"
    );
    for word in [
        "set-aside",
        "set it aside",
        "sets the other result aside",
        "operator",
    ] {
        assert!(!out.contains(word), "{word}: {out}");
    }
}

#[test]
fn a_conflict_exits_two_and_check_says_so_first() {
    let f = setup();
    work(
        &f,
        "unit/touches",
        "crw-1-unit-1",
        &[("plugin/lib/plan.py", Some("one"))],
    );
    sluice(
        &f,
        &["submit", BRANCH, "--worktree", "unit/touches", "--no-wait"],
    );
    work(
        &f,
        "unit/forecast",
        "crw-1-unit-3",
        &[("plugin/lib/plan.py", Some("two"))],
    );

    let (code, out) = sluice(
        &f,
        &["submit", "--check", BRANCH, "--worktree", "unit/forecast"],
    );
    assert_eq!(code, CONFLICT);
    assert_eq!(
        out,
        "would conflict: plugin/lib/plan.py with #1 (crw-1-unit-1, unit/touches)\n"
    );

    let (code, out) = sluice(&f, &["submit", BRANCH, "--worktree", "unit/forecast"]);
    assert_eq!(code, CONFLICT);
    assert_eq!(
        out,
        format!(
            "submission 2 to {BRANCH} · 1 queued ahead (#1)\n\
             conflict: plugin/lib/plan.py\n  conflicts with #1 (crw-1-unit-1, unit/touches)\n\
             the agent working in unit/forecast merges or rebases onto {BRANCH} there and \
             submits again\n"
        )
    );
}

/// `a-forecast-forms-what-a-submit-would-and-changes-nothing`:
/// `--check --head` forecasts a branch no worktree holds, a bolt's, and
/// `--json` says what it was formed from: the head, the branch's revision
/// and the submissions ahead.
#[test]
fn check_forecasts_a_branch_with_no_worktree() {
    let f = setup();
    work(
        &f,
        "unit/touches",
        "crw-1-unit-1",
        &[("plugin/lib/plan.py", Some("one"))],
    );
    sluice(
        &f,
        &["submit", BRANCH, "--worktree", "unit/touches", "--no-wait"],
    );
    let tip = f.world.tip(BRANCH);
    let bolt = f.world.work(&tip, &[("plugin/lib/plan.py", Some("two"))]);
    f.world.set_branch("bolt/y", &bolt);

    let (code, out) = sluice(&f, &["submit", BRANCH, "--check", "--head", "bolt/y"]);
    assert_eq!(code, CONFLICT);
    assert_eq!(
        out,
        "would conflict: plugin/lib/plan.py with #1 (crw-1-unit-1, unit/touches)\n"
    );

    let (code, out) = sluice(
        &f,
        &["submit", BRANCH, "--check", "--head", "bolt/y", "--json"],
    );
    assert_eq!(code, CONFLICT);
    let v: serde_json::Value = serde_json::from_str(&out).unwrap();
    assert_eq!(
        v["conflict"]["paths"],
        serde_json::json!(["plugin/lib/plan.py"])
    );
    assert_eq!(v["conflict"]["with"][0]["id"], 1);
    assert_eq!(v["head"], bolt.as_str());
    assert_eq!(v["onto"], tip.as_str());
    assert_eq!(v["ahead"], serde_json::json!([1]));

    let (code, out) = sluice(
        &f,
        &["submit", BRANCH, "--check", "--head", "bolt/none", "--json"],
    );
    assert_eq!(code, CONFLICT);
    let v: serde_json::Value = serde_json::from_str(&out).unwrap();
    assert_eq!(v["error"]["message"], "no branch bolt/none to forecast");
}

/// A live reader of the fakes' repository, its tick `tick` seconds, whose
/// read just ended found `BRANCH` at `R`, a revision on the host the branch
/// is not at, with `#4` queued on it, `#1`'s work; while the records hold
/// `#1` queued on the branch's tip. The reader, its document, `R`, and
/// `#1`'s head.
fn reader_of_four(f: &Fakes, tick: u64) -> (Sends, serde_json::Value, String, Rev) {
    let tip = f.world.tip(BRANCH);
    let one = f.world.work(&tip, &[("plugin/lib/plan.py", Some("one"))]);
    f.world.session("unit/touches", "crw-1-unit-1", &one);
    sluice(
        f,
        &["submit", BRANCH, "--worktree", "unit/touches", "--no-wait"],
    );
    let (_, out) = sluice(f, &["overview", "--json"]);
    let mut doc = json(&out);
    let r = f.world.work(&tip, &[("plugin/r", Some("r"))]);
    let b = &mut doc["branches"][0];
    b["revision"] = r.as_str().into();
    b["submissions"][0]["id"] = 4.into();
    doc["tick"] = tick.into();
    let lead = host_sends(&doc);
    (lead, doc, r.as_str().to_string(), one)
}

/// A read that names no revision of the branch, as a reader's that could
/// not ask its remote, is no read to form on: beside that reader keeping
/// its tick, the forecast forms on the branch and its records as the host
/// holds them since the host process's reading, and fetches nothing nor
/// reads the records afresh itself.
#[test]
fn a_forecast_beside_a_reader_with_no_revision_forms_as_the_host_holds_it() {
    let f = setup();
    f.world.on_remote(BRANCH);
    let (_reader, mut doc, _, _) = reader_of_four(&f, 3);
    doc["branches"][0]
        .as_object_mut()
        .unwrap()
        .remove("revision");
    host_sends_on(&doc);
    work(
        &f,
        "unit/forecast",
        "crw-1-unit-3",
        &[("plugin/lib/plan.py", Some("two"))],
    );
    let (fetches, reads) = (f.world.fetches(), f.world.state_reads());
    let (code, out) = sluice(
        &f,
        &[
            "submit",
            "--check",
            BRANCH,
            "--worktree",
            "unit/forecast",
            "--json",
        ],
    );
    assert_eq!(code, CONFLICT, "{out}");
    let v = json(&out);
    assert_eq!(v["onto"], f.world.tip(BRANCH).as_str(), "{v}");
    assert_eq!(v["ahead"], serde_json::json!([1]), "{v}");
    assert_eq!(f.world.fetches(), fetches, "the forecast fetched");
    assert_eq!(f.world.state_reads(), reads, "the forecast read afresh");
}

/// Where the host lacks `#4`'s head, the reader's read is no read to form
/// on, and the host holds too little to form on either: the forecast asks
/// a reading afresh once and, where the head is still not on the host, says
/// so as a read it could not make, fetching nothing.
#[test]
fn a_forecast_lacking_a_head_is_a_read_it_could_not_make() {
    let f = setup();
    let (_reader, _, _, one) = reader_of_four(&f, 3);
    f.world.lack(&one, true);
    work(
        &f,
        "unit/forecast",
        "crw-1-unit-3",
        &[("plugin/lib/plan.py", Some("two"))],
    );
    let (fetches, reads) = (f.world.fetches(), f.world.state_reads());
    let cli = Cli::try_parse_from([
        "sluice",
        "submit",
        "--check",
        BRANCH,
        "--worktree",
        "unit/forecast",
    ])
    .unwrap();
    let mut out = Vec::new();
    let host = support::FakeHost::new(f.world.clone(), 0);
    let e = settled(|| {
        run(
            cli,
            f.seams(),
            &host,
            &(),
            &(),
            &f.clock,
            &Rounds(Cell::new(0)),
            &mut out,
        )
    })
    .unwrap_err();
    assert_eq!(
        format!("{e:#}"),
        format!(
            "could not read what a forecast of {BRANCH} forms from: the host process's reading \
             did not bring the work queued on {BRANCH} or a combination formed on it to this host"
        )
    );
    assert!(out.is_empty(), "{}", String::from_utf8_lossy(&out));
    assert_eq!(f.world.fetches(), fetches, "the forecast fetched");
    assert_eq!(f.world.state_reads(), reads, "the forecast read afresh");
}

#[test]
fn a_dirty_place_is_refused_with_exit_two() {
    let f = setup();
    work(&f, "unit/a", "agent", &[("plugin/x", Some("x"))]);
    f.world.dirty("unit/a", &["plugin/scratch.py"]);
    let (code, out) = sluice(&f, &["submit", BRANCH, "--worktree", "unit/a"]);
    assert_eq!(code, CONFLICT);
    assert_eq!(
        out,
        "refused: unit/a holds changes beyond its commits:\n  plugin/scratch.py\n\
         the agent working in unit/a commits or removes them and submits again\n"
    );
}

/// A refusal's way on names the agent working in the worktree under
/// `--json` as in text, and what moves it on is the same command.
#[test]
fn a_refusal_under_json_names_the_agent_and_keeps_its_next() {
    let f = setup();
    work(&f, "unit/a", "agent", &[("plugin/x", Some("x"))]);
    f.world.dirty("unit/a", &["plugin/scratch.py"]);
    let (code, out) = sluice(&f, &["submit", BRANCH, "--worktree", "unit/a", "--json"]);
    assert_eq!(code, CONFLICT, "{out}");
    let v: serde_json::Value = serde_json::from_str(&out).unwrap();
    assert_eq!(
        v["error"]["message"],
        "unit/a holds changes beyond its commits:\n  plugin/scratch.py\n\
         the agent working in unit/a commits or removes them and submits again"
    );
    assert_eq!(
        v["error"]["next"],
        serde_json::json!([format!("sluice submit {BRANCH}")])
    );
}

/// `a-submit-is-refused-while-its-gate-requires-a-check-the-runner-never-runs`:
/// a branch requiring a check the task runner in the worktree keeps out of
/// CI refuses the submission with exit 2, naming the check, the tag that
/// requires it and its line of the policy, and the way on; nothing is
/// queued or published.
#[test]
fn a_submission_whose_gate_requires_a_check_kept_out_of_ci_is_refused_with_exit_two() {
    let f = setup();
    f.world.keeps_out("plugin:test");
    work(&f, "unit/a", "agent", &[("tests/t_cards.py", Some("x"))]);
    f.world.at_path("unit/a", "/work/unit-a");
    let (code, out) = sluice(&f, &["submit", BRANCH, "--worktree", "unit/a"]);
    assert_eq!(code, CONFLICT);
    assert_eq!(
        out,
        format!(
            "refused: {BRANCH} requires plugin:test through #gate (.config/sluice.toml line 2), \
             which the task runner in this worktree keeps out of CI, so it is never run and \
             {BRANCH} cannot pass while it is required\n\
             the agent working in unit/a lets it run in CI there, or drops it from {BRANCH}'s \
             policy in the same submission that lets it run, and submits again\n"
        )
    );
    assert!(f.world.published().is_empty());
    let (_, status) = sluice(&f, &["status", BRANCH, "--json"]);
    let v: serde_json::Value = serde_json::from_str(&status).unwrap();
    assert_eq!(v["submissions"], serde_json::json!([]), "{status}");

    let (code, out) = sluice(
        &f,
        &[
            "submit",
            BRANCH,
            "--worktree",
            "unit/a",
            "--no-wait",
            "--json",
        ],
    );
    assert_eq!(code, CONFLICT, "{out}");
    let v: serde_json::Value = serde_json::from_str(&out).unwrap();
    assert_eq!(v["error"]["kind"], "refused");
    assert!(v["error"]["message"]
        .as_str()
        .unwrap()
        .starts_with(&format!("{BRANCH} requires plugin:test through #gate")));
    assert_eq!(
        v["error"]["next"],
        serde_json::json!([format!("sluice status {BRANCH}")])
    );
}

/// satisfies: settings-check, "Refused in the worktree": a submit whose tree
/// requires checks no task gives exits 2 with the file and line, the gate,
/// the entry and why of each, and says to take the branch in once the head
/// lacks its revision; `--json` holds each refusal, and a group's names its
/// worktree. The branch's status lists no submission.
#[test]
fn a_submit_refused_by_the_settings_check_names_the_entry() {
    let f = setup();
    let wants = POLICY.replace("[\"#gate\"]", "[\"#gate\", \"#nope\", \"gone:test\"]");
    work(&f, "unit/a", "agent", &[(POLICY_PATH, Some(&wants))]);
    f.world.at_path("unit/a", "/work/unit-a");
    let head = f.seams().driver.session("unit/a").unwrap().head;
    f.world.worktree_at("/work/unit-a", &head);
    let faults = "refused: unit/a fails the settings check:\n  \
                  .config/sluice.toml line 2, the gate of bolt/*, #nope: \
                  no task of the tree has the tag nope\n  \
                  .config/sluice.toml line 2, the gate of bolt/*, gone:test: \
                  the tree has no task gone:test\n";
    let mends = "the agent working in unit/a adds the task or stops requiring it, in the same \
                 work, and submits again\n";
    let (code, out) = sluice(&f, &["submit", BRANCH, "--worktree", "unit/a"]);
    assert_eq!(code, CONFLICT);
    assert_eq!(out, format!("{faults}{mends}"));
    let (_, status) = sluice(&f, &["status", BRANCH, "--json"]);
    assert_eq!(json(&status)["submissions"], serde_json::json!([]));

    f.world.hand_commit(BRANCH, &[("later", Some("x"))]);
    let (code, out) = sluice(&f, &["submit", BRANCH, "--worktree", "unit/a"]);
    assert_eq!(code, CONFLICT);
    assert_eq!(
        out,
        format!(
            "{faults}unit/a lacks the latest of {BRANCH}: take {BRANCH} in first, which may be \
             all it needs\n{mends}"
        )
    );

    let (code, out) = sluice(&f, &["submit", BRANCH, "--worktree", "unit/a", "--json"]);
    assert_eq!(code, CONFLICT);
    let error = &json(&out)["error"];
    assert_eq!(error["kind"], "refused");
    assert_eq!(
        error["next"],
        serde_json::json!([format!("sluice submit {BRANCH}")])
    );
    let refusal = |entry: &str, why: &str| {
        serde_json::json!({
            "file": ".config/sluice.toml",
            "line": 2,
            "gate": "bolt/*",
            "entry": entry,
            "why": why,
        })
    };
    let mut each = vec![
        refusal("#nope", "no task of the tree has the tag nope"),
        refusal("gone:test", "the tree has no task gone:test"),
    ];
    assert_eq!(error["settings"], serde_json::json!(each));

    work(&f, "unit/b", "agent-b", &[("plugin/b", Some("b"))]);
    let both = [
        "submit",
        BRANCH,
        "--worktree",
        "unit/b",
        "--worktree",
        "unit/a",
        "--json",
    ];
    let (code, out) = sluice(&f, &both);
    assert_eq!(code, CONFLICT);
    let error = &json(&out)["error"];
    assert_eq!(error["worktrees"], serde_json::json!(["unit/a"]));
    for one in &mut each {
        one["worktree"] = "unit/a".into();
    }
    assert_eq!(error["settings"], serde_json::json!(each));
}

/// satisfies: settings-check, "At the submit", "As JSON", "What mends it" and
/// "A line that differs": a submit whose `sluice-pr.yml` has a line changed
/// by hand exits 2, its line naming the file, the version of the sluice that
/// judged it and the command that writes the file again, and ending with the
/// rule, which `--json` gives as `rule`; and it is told of no task to add.
#[test]
fn a_submit_refused_by_a_release_rule_names_the_rule() {
    const PR: &str = ".github/workflows/sluice-pr.yml";
    const RULE: &str = "sluice-runs-in-a-workflow-by-its-own-action";
    let runners = [("linux-x64".to_string(), "ubuntu-24.04".to_string())];
    let written = sluice::profiles::github::workflows::sluice_pr(&runners.into());
    let pr = written.replace("fail-fast: false", "fail-fast: true");
    let line = 1 + pr.lines().position(|l| l.contains("fail-fast")).unwrap();
    let f = setup();
    refuse_workflow(&f, PR, &pr);
    work(&f, "unit/a", "agent", &[(PR, Some(&pr))]);
    let submit = ["submit", BRANCH, "--worktree", "unit/a", "--json"];
    let host = support::FakeHost {
        peer: sluice_core::Peer {
            version: Some("0.138.0".into()),
            ..sluice_core::Peer::default()
        },
        ..support::FakeHost::new(f.world.clone(), 0)
    };
    let judged = |args: &[&str]| {
        let cli = Cli::try_parse_from([&["sluice"], args].concat()).unwrap();
        let (mut out, pause) = (Vec::new(), Rounds(Cell::new(0)));
        let code = run(cli, f.seams(), &host, &(), &(), &f.clock, &pause, &mut out).unwrap();
        (code, String::from_utf8(out).unwrap())
    };
    let why = "it holds \"fail-fast: true\", where sluice writes \"fail-fast: false\"; sluice \
               init actions --force writes it again and keeps your own steps";

    let (code, out) = judged(&submit[..4]);
    assert_eq!(code, CONFLICT, "{out}");
    assert_eq!(
        out,
        format!(
            "refused: unit/a fails the settings check:\n  {PR} line {line}: {why} (judged by \
             sluice 0.138.0) ({RULE})\nthe agent working in unit/a writes the workflows with \
             sluice init actions --force and submits again\n"
        )
    );
    assert!(!out.contains("task"), "{out}");

    let (code, doc) = judged(&submit);
    assert_eq!(code, CONFLICT, "{doc}");
    assert_eq!(
        json(&doc)["error"]["settings"],
        serde_json::json!([{
            "file": PR,
            "line": line,
            "why": why,
            "sluice": "0.138.0",
            "rule": RULE,
        }])
    );
}

/// From now the check seam refuses a tree that holds `text` at `path` for
/// what sluice's own reading of that workflow refuses.
fn refuse_workflow(f: &Fakes, path: &str, text: &str) {
    let tree = sluice_fakes::Files::from([(path, text)]);
    let of = sluice_seams::WorkflowsOf {
        tree: sluice_seams::TreeRead {
            pools: Vec::new(),
            tree: &tree,
        },
        own: None,
        cut_from: None,
        followed: None,
    };
    let refused = sluice::profiles::github::readable::refusals(&of).unwrap();
    assert!(!refused.is_empty());
    for refusal in refused {
        f.world.refuses_workflow(refusal, text);
    }
}

/// When the task runner cannot be asked, the submission is taken, with a
/// warning saying why it was not checked; under `--json --no-wait`, the
/// warning is the document's.
#[test]
fn a_submission_the_runner_could_not_check_is_taken_with_a_warning() {
    let f = setup();
    f.world
        .kept_out_fails(Some("[tests] toolchain exited 1: no devenv"));
    work(&f, "unit/a", "agent", &[("tests/t_cards.py", Some("x"))]);
    f.world.at_path("unit/a", "/work/unit-a");
    let (code, out) = sluice(&f, &["submit", BRANCH, "--worktree", "unit/a", "--no-wait"]);
    assert_eq!(code, 0, "{out}");
    assert_eq!(
        out,
        format!(
            "submission 1 to {BRANCH} · nothing queued ahead\n\
             warning: could not check which of {BRANCH}'s required checks the task runner in \
             this worktree keeps out of CI, so the submission was taken unchecked: \
             [tests] toolchain exited 1: no devenv\n\
             sluice wait 1 --branch {BRANCH} follows it\n"
        )
    );

    work(
        &f,
        "unit/b",
        "agent-b",
        &[("plugin/lib/plan.py", Some("y"))],
    );
    f.world.at_path("unit/b", "/work/unit-b");
    let (code, out) = sluice(
        &f,
        &[
            "submit",
            BRANCH,
            "--worktree",
            "unit/b",
            "--no-wait",
            "--json",
        ],
    );
    assert_eq!(code, 0, "{out}");
    let v: serde_json::Value = serde_json::from_str(&out).unwrap();
    assert_eq!(v["id"], 2);
    let warnings = v["warnings"].as_array().expect("warnings");
    assert_eq!(warnings.len(), 1, "{out}");
    assert!(warnings[0].as_str().unwrap().contains("no devenv"), "{out}");
}

/// The message of the commit submission `id` landed as.
fn landing_message(f: &Fakes, id: u64) -> String {
    let (_, out) = sluice(f, &["status", &id.to_string(), "--json"]);
    let landed = json(&out)["landed_as"]
        .as_str()
        .expect("landed")
        .to_string();
    f.world.message(&sluice_seams::Rev::new(landed))
}

/// `a-landing-writes-one-commit-per-entry-naming-its-work-and-its-verdict`:
/// a subject on a branch with no pull requests names its landing. The
/// submission is taken with no warning of its subject and lands, its
/// landing commit's first line the subject, `Sluice-From` still naming the
/// agent and the branch; under `--json --no-wait`, the document carries no
/// warning either.
#[test]
fn a_subject_on_a_branch_with_no_pull_requests_names_its_landing() {
    let f = setup();
    work(
        &f,
        "unit/review",
        "agent",
        &[("tests/t_cards.py", Some("x"))],
    );
    let subject = ["--subject", "Batch review cards"];
    let args = [
        &["submit", BRANCH, "--worktree", "unit/review"][..],
        &subject,
    ]
    .concat();
    let (code, out) = sluice(&f, &args);
    assert_eq!(code, LANDED, "{out}");
    assert!(!out.contains("warning:"), "{out}");
    let m = landing_message(&f, 1);
    assert_eq!(m.lines().next(), Some("chore(land): #1 Batch review cards"));
    assert!(m.contains("\nSluice-From: agent (unit/review)\n"), "{m}");

    work(
        &f,
        "unit/b",
        "agent-b",
        &[("plugin/lib/plan.py", Some("y"))],
    );
    let args = [
        &[
            "submit",
            BRANCH,
            "--worktree",
            "unit/b",
            "--no-wait",
            "--json",
        ][..],
        &subject,
    ]
    .concat();
    let (code, out) = sluice(&f, &args);
    assert_eq!(code, 0, "{out}");
    let v = json(&out);
    assert_eq!(v["id"], 2);
    assert_eq!(v.get("warnings"), None, "{out}");
}

/// `a-landing-writes-one-commit-per-entry-naming-its-work-and-its-verdict`:
/// a Conventional subject is its landing's first line whole, and the
/// trailers hold the submission's number.
#[test]
fn a_conventional_subject_is_its_landings_first_line() {
    let f = setup();
    work(
        &f,
        "unit/review",
        "agent",
        &[("tests/t_cards.py", Some("x"))],
    );
    let (code, out) = sluice(
        &f,
        &[
            "submit",
            BRANCH,
            "--worktree",
            "unit/review",
            "--subject",
            "feat: a place keeps its launch",
        ],
    );
    assert_eq!(code, LANDED, "{out}");
    let m = landing_message(&f, 1);
    assert_eq!(m.lines().next(), Some("feat: a place keeps its launch"));
    let (_, trailers) = m.trim_end().rsplit_once("\n\n").unwrap();
    assert!(
        trailers.starts_with("Sluice-Submission: 1\nSluice-From: agent (unit/review)\n"),
        "{m}"
    );
}

/// `a-landing-writes-one-commit-per-entry-naming-its-work-and-its-verdict`:
/// with no subject, a landing commit is named by its branch.
#[test]
fn with_no_subject_a_landing_is_named_by_its_branch() {
    let f = setup();
    work(
        &f,
        "unit/review",
        "agent",
        &[("tests/t_cards.py", Some("x"))],
    );
    let (code, out) = sluice(&f, &["submit", BRANCH, "--worktree", "unit/review"]);
    assert_eq!(code, LANDED, "{out}");
    let m = landing_message(&f, 1);
    assert_eq!(m.lines().next(), Some("chore(land): #1 unit/review"));
    assert!(m.contains("\nSluice-From: agent (unit/review)\n"), "{m}");
}

/// `several-heads-submitted-as-one-act-are-taken-all-or-none`,
/// `a-landing-writes-one-commit-per-entry-naming-its-work-and-its-verdict`:
/// a group given a subject for each worktree queues its submissions in
/// order, each landing named by its own subject.
#[test]
fn a_subject_for_each_names_each_landing() {
    let f = setup();
    work(&f, "unit/a", "agent-a", &[("plugin/a", Some("a"))]);
    work(&f, "unit/b", "agent-b", &[("tests/b", Some("b"))]);
    let (code, out) = sluice(
        &f,
        &[
            "submit",
            BRANCH,
            "--no-wait",
            "--worktree",
            "unit/a",
            "--worktree",
            "unit/b",
            "--subject",
            "Batch review cards",
            "--subject",
            "Card filters",
        ],
    );
    assert_eq!(code, 0, "{out}");
    assert_eq!(queued(&f).len(), 2);
    for id in [1, 2] {
        assert_eq!(sluice(&f, &["wait", &id.to_string()]).0, LANDED);
    }
    for (id, subject, from) in [
        (1, "Batch review cards", "agent-a (unit/a)"),
        (2, "Card filters", "agent-b (unit/b)"),
    ] {
        let m = landing_message(&f, id);
        assert_eq!(
            m.lines().next(),
            Some(format!("chore(land): #{id} {subject}").as_str())
        );
        assert!(m.contains(&format!("\nSluice-From: {from}\n")), "{m}");
    }
}

/// Under `--json`, a refusal is one error document on stdout, naming
/// what moves it on; the exit is a refusal's still.
#[test]
fn a_refusal_under_json_is_an_error_document() {
    let f = setup();
    work(&f, "unit/a", "agent", &[("plugin/x", Some("x"))]);
    f.world.dirty("unit/a", &["plugin/scratch.py"]);
    let (code, out) = sluice(&f, &["submit", BRANCH, "--worktree", "unit/a", "--json"]);
    assert_eq!(code, CONFLICT, "{out}");
    let v: serde_json::Value = serde_json::from_str(&out).unwrap();
    assert_eq!(v["error"]["kind"], "refused");
    assert!(v["error"]["message"]
        .as_str()
        .unwrap()
        .starts_with("unit/a holds changes beyond its commits"));
    assert_eq!(
        v["error"]["next"],
        serde_json::json!([format!("sluice submit {BRANCH}")])
    );

    let (code, out) = sluice(
        &f,
        &[
            "submit",
            "bolt/none",
            "--worktree",
            "unit/a",
            "--check",
            "--json",
        ],
    );
    assert_eq!(code, CONFLICT, "{out}");
    let v: serde_json::Value = serde_json::from_str(&out).unwrap();
    assert_eq!(v["error"]["message"], "no branch bolt/none");
    assert_eq!(
        v["error"]["next"],
        serde_json::json!([
            "sluice branch create bolt/none --from main",
            "sluice overview"
        ])
    );
}

/// What is asked about and does not exist is `not_found` under `--json`.
#[test]
fn nothing_found_under_json_is_an_error_document() {
    let f = setup();
    let (code, out) = sluice(&f, &["status", "9999", "--json"]);
    assert_eq!(code, 1);
    let v: serde_json::Value = serde_json::from_str(&out).unwrap();
    assert_eq!(v["error"]["kind"], "not_found");
    assert_eq!(v["error"]["message"], "no submission 9999");
    assert_eq!(v["error"]["next"], serde_json::json!(["sluice overview"]));

    work(&f, "unit/a", "agent", &[("plugin/x", Some("x"))]);
    let (code, out) = sluice(
        &f,
        &[
            "submit",
            BRANCH,
            "--worktree",
            "unit/a",
            "--status",
            "--json",
        ],
    );
    assert_eq!(code, 1);
    let v: serde_json::Value = serde_json::from_str(&out).unwrap();
    assert_eq!(v["error"]["kind"], "not_found");

    let (code, out) = exec(&f, &[BRANCH, "--worktree", "nowhere", "--json"]);
    assert_eq!(code, CONFLICT);
    let v: serde_json::Value = serde_json::from_str(&out).unwrap();
    assert_eq!(v["error"]["kind"], "refused");
}

fn home(f: &Fakes, worktree: &str) -> serde_json::Value {
    let (code, out) = sluice(f, &["--worktree", worktree, "--json"]);
    assert_eq!(code, 0, "{out}");
    serde_json::from_str(&out).unwrap()
}

/// With no command: the worktree's own submission, found by the path it
/// was submitted from, the branches' counts and what to run next.
#[test]
fn home_shows_the_worktrees_submission_by_its_path() {
    let f = setup();
    work(&f, "unit/a", "agent-a", &[("plugin/a", Some("a"))]);
    f.world.at_path("unit/a", "/w/a");
    let v = home(&f, "unit/a");
    assert_eq!(v["schema"], "sluice/home@1");
    assert_eq!(v["worktree"]["path"], "/w/a");
    assert_eq!(v["submission"], serde_json::Value::Null);

    sluice(&f, &["submit", BRANCH, "--worktree", "unit/a", "--no-wait"]);
    let v = home(&f, "unit/a");
    assert_eq!(v["submission"]["id"], 1);
    assert_eq!(v["submission"]["state"], "queued");
    // No round has read the branch, and its gate is read where this host
    // holds it all the same, from the branch's current revision
    // (`a-branchs-gate-is-read-from-its-current-revision`).
    assert_eq!(
        v["branches"],
        serde_json::json!([{"branch": BRANCH, "depth": 1, "testing": 0, "parallel": 4}])
    );
    assert_eq!(
        v["next"],
        serde_json::json!(["sluice status 1", "sluice withdraw 1 --as agent-a"])
    );

    // A submission with no path is no worktree's, whatever its branch.
    work(&f, "unit/b", "agent-b", &[("plugin/b", Some("b"))]);
    sluice(&f, &["submit", BRANCH, "--worktree", "unit/b", "--no-wait"]);
    assert_eq!(home(&f, "unit/b")["submission"], serde_json::Value::Null);
}

/// Once out of the queue, a submission is still the worktree's, found
/// through the branch's recent lines: landed, or failed with its log.
#[test]
fn home_finds_a_landed_or_failed_submission_through_recent() {
    let f = setup();
    f.world
        .fails_with("tests:t-batch-cards", "tests/t_cards.py", "broken");
    work(&f, "unit/a", "agent-a", &[("plugin/a", Some("a"))]);
    f.world.at_path("unit/a", "/w/a");
    assert_eq!(
        sluice(&f, &["submit", BRANCH, "--worktree", "unit/a"]).0,
        LANDED
    );
    let v = home(&f, "unit/a");
    assert_eq!(v["submission"]["state"], "landed");
    assert_eq!(v["submission"]["landed_as"], f.world.tip(BRANCH).0);
    assert_eq!(v["next"][0], format!("sluice submit {BRANCH}"));

    work(
        &f,
        "unit/b",
        "agent-b",
        &[("tests/t_cards.py", Some("broken"))],
    );
    f.world.at_path("unit/b", "/w/b");
    assert_eq!(
        sluice(&f, &["submit", BRANCH, "--worktree", "unit/b"]).0,
        FAILED
    );
    let v = home(&f, "unit/b");
    assert_eq!(v["submission"]["state"], "failed");
    assert_eq!(v["submission"]["failed"][0]["task"], "tests:t-batch-cards");
    assert!(v["submission"]["failed"][0]["log"].is_string());
    assert_eq!(
        v["next"],
        serde_json::json!([format!("sluice submit {BRANCH}")])
    );

    let (code, out) = sluice(&f, &["--worktree", "unit/b"]);
    assert_eq!(code, 0);
    assert!(
        out.contains(&format!("#2 unit/b to {BRANCH} · failed\n")),
        "{out}"
    );
    assert!(out.contains("  failed tests:t-batch-cards: "), "{out}");
}

/// `an-entry-is-shown-by-its-number-and-its-subject`: the home view names
/// its submission by its subject, or its branch where its submit gave none;
/// `--json` carries the subject, null where there is none, its other fields
/// as before.
#[test]
fn home_names_its_submission_with_its_subject() {
    let f = setup();
    work(&f, "unit/forecast", "agent-f", &[("plugin/a", Some("a"))]);
    f.world.at_path("unit/forecast", "/w/f");
    f.world.hold_runs(true);
    sluice(
        &f,
        &["submit", BRANCH, "--worktree", "unit/forecast", "--no-wait"],
    );
    sluice(&f, &["step", BRANCH]);
    let text = |f: &Fakes| sluice(f, &["--worktree", "unit/forecast"]).1;
    let out = text(&f);
    assert!(
        out.contains(&format!("\n#1 unit/forecast to {BRANCH} · testing\n")),
        "{out}"
    );
    let v = home(&f, "unit/forecast");
    assert_eq!(v["submission"]["subject"], serde_json::Value::Null);

    give_subject(&f, 1, "Forecast concurrent units");
    let out = text(&f);
    assert!(
        out.contains(&format!(
            "\n#1 Forecast concurrent units to {BRANCH} · testing\n"
        )),
        "{out}"
    );
    let v = home(&f, "unit/forecast");
    assert_eq!(
        v["submission"],
        serde_json::json!({
            "id": 1, "branch": BRANCH, "state": "testing", "failed": [],
            "landed_as": null, "subject": "Forecast concurrent units",
        })
    );
    assert_eq!(
        v["next"],
        serde_json::json!(["sluice status 1", "sluice withdraw 1 --as agent-f"])
    );
}

/// A pull request's submission names no worktree's path, but the branch it
/// was opened from: the worktree on that branch is shown it
/// (`a-pull-requests-submission-is-the-worktrees-on-the-branch-it-was-opened-from`).
#[test]
fn home_shows_a_pull_requests_submission_to_the_worktree_it_was_opened_from() {
    let f = setup();
    work(&f, "unit/a", "agent-a", &[("plugin/a", Some("a"))]);
    f.world.at_path("unit/a", "/w/a");
    work(&f, "unit/b", "agent-b", &[("plugin/b", Some("b"))]);
    f.world.at_path("unit/b", "/w/b");
    work(&f, "pull/9", "agent-a", &[("plugin/a", Some("a"))]);
    f.world.opened_from("pull/9", "unit/a");
    sluice(&f, &["submit", BRANCH, "--worktree", "pull/9", "--no-wait"]);

    let v = home(&f, "unit/a");
    assert_eq!(v["submission"]["id"], 1);
    assert_eq!(v["submission"]["state"], "queued");
    assert_eq!(v["next"][0], "sluice status 1");
    assert_eq!(home(&f, "unit/b")["submission"], serde_json::Value::Null);
}

/// Outside any worktree sluice can submit from, it says so and who
/// submits, shows the queues and points at the overview.
#[test]
fn home_outside_a_worktree_says_so() {
    let f = setup();
    let v = home(&f, "nowhere");
    assert_eq!(v["worktree"], serde_json::Value::Null);
    assert_eq!(v["next"], serde_json::json!(["sluice overview"]));
    let (_, out) = sluice(&f, &["--worktree", "nowhere"]);
    assert!(
        out.starts_with(
            "not in a worktree sluice can submit from: the agent working in a worktree submits \
             its work from there\n"
        ),
        "{out}"
    );
}

#[test]
fn status_lists_the_queue() {
    let f = setup();
    f.world
        .fails_with("tests:t-batch-cards", "tests/t_cards.py", "broken");
    work(
        &f,
        "unit/touches",
        "crw-1-unit-1",
        &[("plugin/lib/plan.py", Some("touched"))],
    );
    work(
        &f,
        "unit/batch-review",
        "crw-1-unit-2",
        &[("tests/t_cards.py", Some("broken"))],
    );
    sluice(
        &f,
        &["submit", BRANCH, "--worktree", "unit/touches", "--no-wait"],
    );
    sluice(
        &f,
        &[
            "submit",
            BRANCH,
            "--worktree",
            "unit/batch-review",
            "--no-wait",
        ],
    );
    sluice(&f, &["run", "--rounds", "6"]);
    f.world.hold_runs(true);
    work(
        &f,
        "unit/forecast",
        "crw-1-unit-3",
        &[("plugin/other.py", Some("x"))],
    );
    sluice(
        &f,
        &["submit", BRANCH, "--worktree", "unit/forecast", "--no-wait"],
    );
    sluice(&f, &["step", BRANCH]);

    // By default only the queue, with its count and what is left out.
    let (code, out) = sluice(&f, &["status", BRANCH]);
    assert_eq!(code, 0);
    let tip = f.world.tip(BRANCH);
    let header = format!(
        "{BRANCH} at {} · 1 in the queue · testing 1 at once (up to 4)",
        &tip.0[..7]
    );
    // The combination under test, with how long it has run.
    let lines: Vec<&str> = out.lines().collect();
    assert_eq!(lines[0], header);
    assert_eq!(lines[1], HOME, "{out}");
    assert!(
        lines[2].starts_with(&format!("  testing {BRANCH} + #3 unit/forecast · ")),
        "{out}"
    );
    // After the queue, what is owed, since nobody confirmed #1's landing or
    // #2's blame. The round records each delivery as it runs its outbox, just
    // before it pushes the notice, so each is owed from the tick before its
    // hand-over.
    assert_eq!(
        lines[3..],
        [
            format!("  #3 unit/forecast  testing   crw-1-unit-3  unit/forecast   {BRANCH} + #3"),
            format!("2 no longer in the queue: sluice status {BRANCH} --all"),
            "OWED".to_string(),
            "  unit/batch-review · never confirmed".to_string(),
            "    2:failed #2  owed until 2026-10-18T09:00:16Z · handed over by notice at \
             2026-10-11T09:00:17Z"
                .to_string(),
            "  unit/touches · never confirmed".to_string(),
            "    1:landed #1  owed until 2026-10-18T09:00:18Z · handed over by notice at \
             2026-10-11T09:00:19Z"
                .to_string(),
            "confirm one with: sluice confirm <key>, in its worktree, or sluice confirm <key> \
             --as operator"
                .to_string(),
        ],
        "{out}"
    );

    let (code, out) = sluice(&f, &["status", BRANCH, "--all"]);
    assert_eq!(code, 0);
    let lines: Vec<&str> = out.lines().collect();
    assert_eq!(lines[0], header);
    assert_eq!(lines[1], HOME, "{out}");
    assert!(lines[2].starts_with(&format!("  testing {BRANCH} + #3 unit/forecast · ")));
    assert_eq!(
        lines[3],
        "  #1 unit/touches       landed    crw-1-unit-1  unit/touches"
    );
    assert!(lines[4].starts_with(
        "  #2 unit/batch-review  failed    crw-1-unit-2  unit/batch-review   tests:t-batch-cards on "
    ));
    assert_eq!(
        lines[5],
        format!(
            "  #3 unit/forecast      testing   crw-1-unit-3  unit/forecast       {BRANCH} + #3"
        )
    );

    // `--json` lists the queue, `--all` the history, the landed #1 read
    // from the finished records.
    let (_, json) = sluice(&f, &["status", BRANCH, "--json"]);
    let v: serde_json::Value = serde_json::from_str(&json).unwrap();
    assert_eq!(v["submissions"].as_array().unwrap().len(), 1);
    assert_eq!(v["depth"], 1);
    let (_, json) = sluice(&f, &["status", BRANCH, "--json", "--all"]);
    let v: serde_json::Value = serde_json::from_str(&json).unwrap();
    assert_eq!(v["submissions"].as_array().unwrap().len(), 3);
    assert_eq!(v["submissions"][0]["state"], "landed");
    assert_eq!(v["submissions"][1]["state"], "failed");
    assert!(f.world.files(BRANCH).contains_key(".finished/1.json"));
    assert!(!f.world.files(BRANCH).contains_key("submissions/1.json"));
}

/// `status <branch>` reads the branch at the revision its records last
/// saw, as the overview does, and asks the branch itself nothing: a
/// commit made since is shown by the next round.
#[test]
fn status_reads_the_revision_the_records_saw() {
    let f = setup();
    work(&f, "unit/a", "agent-a", &[("plugin/a", Some("a"))]);
    sluice(&f, &["submit", BRANCH, "--worktree", "unit/a", "--no-wait"]);
    sluice(&f, &["step", BRANCH]);
    let seen = f.world.tip(BRANCH);
    f.world.hand_commit(BRANCH, &[("plugin/b", Some("b"))]);
    let (_, out) = sluice(&f, &["status", BRANCH, "--json"]);
    let v: serde_json::Value = serde_json::from_str(&out).unwrap();
    assert_eq!(v["at"], seen.0);
}

/// `a-refused-remote-read-is-logged-once-per-cause-and-host`: while this
/// host's rounds of the branch are refused, status says what could not be
/// read, from where, since when, for how many rounds and what git said, on
/// as many lines as git said it; once a round reads the remote again it
/// says nothing of it. A state read answered from what was last fetched
/// still says so.
#[test]
fn status_shows_this_hosts_refusal_while_it_stands() {
    let f = setup();
    sluice(&f, &["step", BRANCH]);
    let said = "remote: Repository not found.\n\
                fatal: repository 'https://github.com/acme/app.git/' not found";
    f.world.refuse_reads(BRANCH, Some(said));
    for _ in 0..3 {
        assert!(f.sluice().step(BRANCH).is_err());
    }
    let kept: serde_json::Value =
        serde_json::from_str(&f.world.refusal(BRANCH).expect("a refusal kept")).unwrap();
    let since = kept["since"].as_str().unwrap();
    let (code, out) = sluice(&f, &["status", BRANCH]);
    assert_eq!(code, 0);
    assert!(
        out.contains(&format!(
            "this host could not read refs/heads/{BRANCH} from origin since {since}, 3 rounds: \
             remote: Repository not found.\n  \
             fatal: repository 'https://github.com/acme/app.git/' not found\n"
        )),
        "{out}"
    );
    let (_, out) = sluice(&f, &["status", BRANCH, "--json"]);
    let v: serde_json::Value = serde_json::from_str(&out).unwrap();
    assert_eq!(
        v["refused"],
        serde_json::json!({
            "remote": "origin",
            "asked": format!("refs/heads/{BRANCH}"),
            "said": said,
            "since": since,
            "rounds": 3,
        })
    );

    f.world.refuse_reads(BRANCH, None);
    f.sluice().step(BRANCH).unwrap();
    let (_, out) = sluice(&f, &["status", BRANCH]);
    assert!(!out.contains("could not read"), "{out}");
    let (_, out) = sluice(&f, &["status", BRANCH, "--json"]);
    let v: serde_json::Value = serde_json::from_str(&out).unwrap();
    assert!(v.get("refused").is_none(), "{v}");

    f.world
        .refuse_state_reads(BRANCH, Some("error: RPC failed; HTTP 503"));
    let (_, out) = sluice(&f, &["status", BRANCH]);
    assert!(
        out.contains("origin could not be reached: this is the state last fetched from it"),
        "{out}"
    );
    let (_, out) = sluice(&f, &["status", BRANCH, "--json"]);
    assert_eq!(
        serde_json::from_str::<serde_json::Value>(&out).unwrap()["stale"],
        "origin"
    );
}

/// `a-finished-submission-leaves-the-live-records-unchanged-in-form`: a
/// landed submission leaves the live records in the write that tells its
/// outcome, is read by its number, still counts as landed for an `after`,
/// still counts toward its worktree's attempts, and is refused a change
/// as before.
#[test]
fn a_landed_submission_moves_to_the_finished_records() {
    let f = setup();
    work(&f, "unit/a", "agent-a", &[("plugin/a", Some("a"))]);
    assert_eq!(
        sluice(&f, &["submit", BRANCH, "--worktree", "unit/a"]).0,
        LANDED
    );
    let files = f.world.files(BRANCH);
    assert!(files.contains_key(".finished/1.json"), "{:?}", files.keys());
    assert!(!files.contains_key("submissions/1.json"));
    assert_eq!(
        std::str::from_utf8(&files["finished.jsonl"]).unwrap(),
        "{\"id\":1,\"state\":\"landed\",\"worktree\":\"unit/a\"}\n"
    );
    let (_, out) = sluice(&f, &["status", "1", "--json"]);
    let v: serde_json::Value = serde_json::from_str(&out).unwrap();
    assert_eq!(v["state"], "landed");

    work(&f, "unit/b", "agent-b", &[("plugin/b", Some("b"))]);
    assert_eq!(
        sluice(
            &f,
            &["submit", BRANCH, "--worktree", "unit/b", "--after", "1"]
        )
        .0,
        LANDED
    );
    work(&f, "unit/a", "agent-a", &[("plugin/c", Some("c"))]);
    sluice(&f, &["submit", BRANCH, "--worktree", "unit/a", "--no-wait"]);
    let (_, out) = sluice(&f, &["status", "3", "--json"]);
    let v: serde_json::Value = serde_json::from_str(&out).unwrap();
    assert_eq!(v["attempt"], 2);

    assert_eq!(
        sluice(&f, &["withdraw", "1", "--as", "agent-b"]),
        (
            2,
            "refused: #1 is not agent-b's to withdraw: ask --as agent-a, its agent, \
             or --as operator\n"
                .into()
        )
    );
    assert_eq!(
        sluice(&f, &["amend", "1", "--priority", "2"]),
        (
            2,
            "refused: #1 is landed, past changing: sluice status 1\n".into()
        )
    );
    let (_, out) = sluice(&f, &["status", BRANCH]);
    assert!(
        out.contains(&format!(
            "2 no longer in the queue: sluice status {BRANCH} --all"
        )),
        "{out}"
    );
}

/// A branch that does not exist and has no records is said to be none,
/// with the branches that have records, and exits 1.
#[test]
fn status_of_an_unknown_branch_says_so() {
    let f = setup();
    let (code, out) = sluice(&f, &["status", "nosuch"]);
    assert_eq!(code, FAILED);
    assert_eq!(out, "no branch nosuch, and no branch has records here\n");

    work(&f, "unit/a", "agent-a", &[("plugin/a", Some("a"))]);
    sluice(&f, &["submit", BRANCH, "--worktree", "unit/a", "--no-wait"]);
    let (code, out) = sluice(&f, &["status", "nosuch", "--json"]);
    assert_eq!(code, FAILED);
    let v: serde_json::Value = serde_json::from_str(&out).unwrap();
    assert_eq!(v["error"]["kind"], "not_found");
    assert_eq!(
        v["error"]["message"],
        format!("no branch nosuch; branches with records: {BRANCH}")
    );
    assert_eq!(
        v["error"]["next"],
        serde_json::json!([format!("sluice status {BRANCH}"), "sluice overview"])
    );

    let (code, out) = sluice(&f, &["status", BRANCH]);
    assert_eq!(code, 0);
    assert!(!out.contains("no longer in the queue"), "{out}");
}

/// `cache` in `trust` is read as absent, and `sluice status` says so.
#[test]
fn status_warns_of_cache_in_trust() {
    let f = Fakes::new();
    f.world.init(
        BRANCH,
        &[
            (
                ".config/sluice.toml",
                &POLICY.replace("\"container\"]", "\"container\", \"cache\"]"),
            ),
            ("plugin/lib/plan.py", "plan"),
        ],
    );
    let (code, out) = sluice(&f, &["status", BRANCH]);
    assert_eq!(code, 0);
    assert!(
        out.contains(
            "warning: [branches.\"bolt/*\"] trust lists \"cache\", which no longer counts"
        ),
        "{out}"
    );
    let (_, out) = sluice(&f, &["status", BRANCH, "--json"]);
    let v: serde_json::Value = serde_json::from_str(&out).unwrap();
    assert_eq!(v["warnings"].as_array().unwrap().len(), 1);
    let (_, out) = sluice(&setup(), &["status", BRANCH, "--json"]);
    let v: serde_json::Value = serde_json::from_str(&out).unwrap();
    assert_eq!(v["warnings"], serde_json::json!([]));
}

/// A policy that still declares a checkout cache is refused when `sluice
/// status` reads it, an error the binary prints and exits non-zero on,
/// naming what replaced it.
#[test]
fn status_refuses_a_checkout_cache() {
    let f = Fakes::new();
    f.world.init(
        BRANCH,
        &[
            (
                ".config/sluice.toml",
                &format!(
                    "{POLICY}\n[[checkout.cache]]\nkey = [\"Cargo.lock\"]\npaths = [\"target\"]\n"
                ),
            ),
            ("plugin/lib/plan.py", "plan"),
        ],
    );
    let cli = Cli::try_parse_from(["sluice", "status", BRANCH]).unwrap();
    let mut out = Vec::new();
    let host = support::FakeHost::new(f.world.clone(), 0);
    let e = run(
        cli,
        f.seams(),
        &host,
        &(),
        &(),
        &f.clock,
        &Rounds(Cell::new(0)),
        &mut out,
    )
    .unwrap_err();
    let e = format!("{e:#}");
    assert!(
        e.contains("[checkout] declares a cache")
            && e.contains("ADR 0049")
            && e.contains("[[caches]]"),
        "{e}"
    );
}

/// A landed #1, a blamed #2 and #3 under test, as `status_lists_the_queue`
/// leaves them.
fn three_submissions(f: &Fakes) {
    f.world
        .fails_with("tests:t-batch-cards", "tests/t_cards.py", "broken");
    work(
        f,
        "unit/touches",
        "crw-1-unit-1",
        &[("plugin/lib/plan.py", Some("touched"))],
    );
    work(
        f,
        "unit/batch-review",
        "crw-1-unit-2",
        &[("tests/t_cards.py", Some("broken"))],
    );
    sluice(
        f,
        &["submit", BRANCH, "--worktree", "unit/touches", "--no-wait"],
    );
    sluice(
        f,
        &[
            "submit",
            BRANCH,
            "--worktree",
            "unit/batch-review",
            "--no-wait",
        ],
    );
    sluice(f, &["run", "--rounds", "6"]);
    f.world.hold_runs(true);
    work(
        f,
        "unit/forecast",
        "crw-1-unit-3",
        &[("plugin/other.py", Some("x"))],
    );
    sluice(
        f,
        &["submit", BRANCH, "--worktree", "unit/forecast", "--no-wait"],
    );
    sluice(f, &["step", BRANCH]);
}

#[test]
fn overview_shows_every_branch_at_a_glance() {
    let f = setup();
    three_submissions(&f);

    let (code, json) = sluice(&f, &["overview", "--json"]);
    assert_eq!(code, 0);
    let v: serde_json::Value = serde_json::from_str(&json).unwrap();
    assert_eq!(v["schema"], "sluice/overview@1");
    assert_eq!(v["host"], "fake-host");
    assert_eq!(v["repository"], "/fake/repo.git");
    assert!(v["at"].is_string());
    assert_eq!(v["sessions"], serde_json::json!([]));
    assert_eq!(v["previews"], serde_json::json!([]));
    // The one combination under test counts against the bound.
    assert_eq!(v["room"]["queue"], 1);
    assert_eq!(v["room"]["sessions"], 0);
    let branches = v["branches"].as_array().unwrap();
    assert_eq!(branches.len(), 1);
    let b = &branches[0];
    assert_eq!(b["branch"], BRANCH);
    assert_eq!(b["at"], f.world.tip(BRANCH).0);
    assert_eq!(b["parallel"], 4);
    // A branch whose policy names no remote names none.
    assert!(b.get("remote").is_none(), "{json}");
    assert_eq!(b["depth"], 1);
    assert!(b["version"].as_u64().unwrap() > 0);
    // Only the submission still in play, as `status <id> --json` has it.
    let subs = b["submissions"].as_array().unwrap();
    assert_eq!(subs.len(), 1);
    assert_eq!(subs[0]["id"], 3);
    assert_eq!(subs[0]["state"], "testing");
    assert_eq!(subs[0]["from"]["worktree"], "unit/forecast");
    let testing: Vec<&serde_json::Value> = b["candidates"]
        .as_array()
        .unwrap()
        .iter()
        .filter(|c| c["state"] == "testing")
        .collect();
    assert_eq!(testing.len(), 1);
    assert_eq!(testing[0]["submissions"], serde_json::json!([3]));
    assert_eq!(testing[0]["targets"], serde_json::json!(["#gate"]));
    assert!(testing[0]["started"].is_string());
    // The log's own lines: #1 landed, #2 blamed.
    let recent = b["recent"].as_array().unwrap();
    let events: Vec<&str> = recent
        .iter()
        .map(|r| r["event"].as_str().unwrap())
        .collect();
    assert!(events.contains(&"landed"));
    assert!(events.contains(&"blamed"));
    let blamed = recent.iter().find(|r| r["event"] == "blamed").unwrap();
    assert_eq!(blamed["id"], 2);
    assert_eq!(blamed["schema"], "sluice/log@1");

    let (code, text) = sluice(&f, &["overview"]);
    assert_eq!(code, 0);
    let lines: Vec<&str> = text.lines().collect();
    let tip = f.world.tip(BRANCH);
    assert_eq!(
        lines[0],
        format!(
            "{BRANCH} at {} · 1 in the queue · testing 1 at once (up to 4)",
            &tip.0[..7]
        )
    );
    assert!(lines[1].starts_with(&format!("  testing {BRANCH} + #3 unit/forecast · ")));
}

/// The overview names the worktree each submission its recent lines name
/// came from, the landed #1 read from the finished records.
#[test]
fn overview_names_where_recent_submissions_came_from() {
    let f = setup();
    three_submissions(&f);
    assert!(f.world.files(BRANCH).contains_key(".finished/1.json"));

    let (_, json) = sluice(&f, &["overview", "--json"]);
    let v: serde_json::Value = serde_json::from_str(&json).unwrap();
    let b = &v["branches"][0];
    let mut named: Vec<u64> = b["recent"]
        .as_array()
        .unwrap()
        .iter()
        .flat_map(|r| {
            r["ids"]
                .as_array()
                .cloned()
                .unwrap_or_else(|| vec![r["id"].clone()])
        })
        .map(|id| id.as_u64().unwrap())
        .collect();
    named.sort_unstable();
    assert_eq!(named, [1, 2], "{json}");
    assert_eq!(
        b["recent_from"],
        serde_json::json!({"1": "unit/touches", "2": "unit/batch-review"}),
        "{json}"
    );
}

/// `an-entry-is-shown-by-its-number-and-its-subject`: the overview names
/// the subject of each submission its recent lines name whose submit gave
/// one, once it has moved to the finished records too, beside where each
/// came from; none before anything lands.
#[test]
fn overview_names_the_subjects_of_recent_submissions() {
    let f = setup();
    work(&f, "unit/a", "agent-a", &[("plugin/a", Some("a"))]);
    work(&f, "unit/b", "agent-b", &[("plugin/b", Some("b"))]);
    for w in ["unit/a", "unit/b"] {
        sluice(&f, &["submit", BRANCH, "--worktree", w, "--no-wait"]);
    }
    give_subject(&f, 2, "Batch review cards");
    let branch = |f: &Fakes| json(&sluice(f, &["overview", "--json"]).1)["branches"][0].clone();
    let b = branch(&f);
    assert_eq!(b["recent"], serde_json::json!([]));
    assert_eq!(b["recent_subjects"], serde_json::json!({}));

    sluice(&f, &["run", "--rounds", "6"]);
    // Landed together, #2 moved to the finished records, #1 not yet.
    let files = f.world.files(BRANCH);
    assert!(files.contains_key(".finished/2.json"), "{:?}", files.keys());
    assert!(files.contains_key("submissions/1.json"));
    let b = branch(&f);
    assert_eq!(b["recent"][0]["ids"], serde_json::json!([1, 2]), "{b}");
    assert_eq!(
        b["recent_subjects"],
        serde_json::json!({"2": "Batch review cards"}),
        "{b}"
    );
    assert_eq!(
        b["recent_from"],
        serde_json::json!({"1": "unit/a", "2": "unit/b"}),
        "{b}"
    );
}

/// `an-entry-is-shown-by-its-number-and-its-subject`: the overview's text
/// names each submission of a landing, a blame, a conflict and a
/// combination under test by its subject, or where it came from where its
/// submit gave none.
#[test]
fn overview_names_each_submission_with_its_subject() {
    let f = setup();
    f.world
        .fails_with("tests:t-batch-cards", "tests/t_cards.py", "broken");
    let submit = |w: &str| sluice(&f, &["submit", BRANCH, "--worktree", w, "--no-wait"]);
    let recent = |f: &Fakes| -> Vec<String> {
        sluice(f, &["overview"])
            .1
            .lines()
            .filter(|l| l.starts_with("  20"))
            .map(|l| {
                l.split_once("  ")
                    .unwrap()
                    .1
                    .split_once("  ")
                    .unwrap()
                    .1
                    .to_string()
            })
            .collect()
    };

    work(&f, "unit/a", "agent-a", &[("plugin/a", Some("a"))]);
    work(&f, "unit/b", "agent-b", &[("plugin/b", Some("b"))]);
    submit("unit/a");
    submit("unit/b");
    give_subject(&f, 2, "Batch review cards");
    sluice(&f, &["run", "--rounds", "6"]);
    let to = &f.world.tip(BRANCH).0[..7];
    assert_eq!(
        recent(&f),
        [format!("landed #1 unit/a, #2 Batch review cards as {to}")]
    );

    work(
        &f,
        "unit/c",
        "agent-c",
        &[("tests/t_cards.py", Some("broken"))],
    );
    submit("unit/c");
    give_subject(&f, 3, "Fix the forecast's dates");
    sluice(&f, &["run", "--rounds", "6"]);
    let blamed = recent(&f);
    assert!(
        blamed[0].starts_with("blamed #3 Fix the forecast's dates on "),
        "{blamed:?}"
    );
    sluice(&f, &["withdraw", "3", "--as", "agent-c"]);

    f.world.hold_runs(true);
    work(
        &f,
        "unit/d",
        "agent-d",
        &[("plugin/lib/plan.py", Some("one"))],
    );
    work(
        &f,
        "unit/e",
        "agent-e",
        &[("plugin/lib/plan.py", Some("two"))],
    );
    submit("unit/d");
    submit("unit/e");
    give_subject(&f, 5, "Herdr popup");
    sluice(&f, &["step", BRANCH]);
    let (_, out) = sluice(&f, &["overview"]);
    assert_eq!(
        recent(&f)[0],
        "conflict #5 Herdr popup on plugin/lib/plan.py",
        "{out}"
    );
    assert!(
        out.lines()
            .any(|l| l.starts_with(&format!("  testing {BRANCH} + #4 unit/d · "))),
        "{out}"
    );
}

/// The overview names each combination's revision it was formed on, the
/// branch's revision as its read found it, and the landed submissions a
/// queued one's `after` names: `#1` and `#2` under test as one combination,
/// and `#5` queued, after `#3`, which landed.
#[test]
fn the_overview_names_each_combinations_base_and_the_landed_afters() {
    let f = setup();
    for w in ["a", "b", "c"] {
        let worktree = format!("unit/{w}");
        work(&f, &worktree, w, &[(&format!("plugin/{w}"), Some(w))]);
        let (code, out) = sluice(
            &f,
            &["submit", BRANCH, "--worktree", &worktree, "--no-wait"],
        );
        assert_eq!(code, 0, "{out}");
    }
    // #1 and #2 wait on each other, so #3 is tested and lands alone.
    let amend = |id: &str, after: &str| {
        assert_eq!(sluice(&f, &["amend", id, "--after", after]).0, 0);
    };
    amend("1", "2");
    amend("2", "1");
    let landed = |id: &str| json(&sluice(&f, &["status", id, "--json"]).1)["state"] == "landed";
    for _ in 0..10 {
        if landed("3") {
            break;
        }
        sluice(&f, &["step", BRANCH]);
    }
    assert!(landed("3") && !landed("1"));
    f.world.hold_runs(true);
    amend("1", "3");
    sluice(&f, &["step", BRANCH]);
    for (w, after) in [("d", None), ("e", Some("3"))] {
        let worktree = format!("unit/{w}");
        work(&f, &worktree, w, &[(&format!("plugin/{w}"), Some(w))]);
        let mut args = vec!["submit", BRANCH, "--worktree", &worktree, "--no-wait"];
        args.extend(after.iter().flat_map(|a| ["--after", *a]));
        assert_eq!(sluice(&f, &args).0, 0);
    }

    let (code, out) = sluice(&f, &["overview", "--json"]);
    assert_eq!(code, 0, "{out}");
    let b = &json(&out)["branches"][0];
    let tip = f.world.tip(BRANCH);
    assert_eq!(b["revision"], tip.as_str(), "{b}");
    assert_eq!(b["after_landed"], serde_json::json!([3]), "{b}");
    let both = b["candidates"]
        .as_array()
        .unwrap()
        .iter()
        .find(|c| c["submissions"] == serde_json::json!([1, 2]))
        .unwrap_or_else(|| panic!("#1 and #2 under test as one combination: {b}"));
    assert_eq!(both["on"], tip.as_str(), "{b}");
    assert_eq!(both["state"], "testing", "{b}");
}

/// A combination under test carries its run's tasks, as a round kept them,
/// and its text line says how many have ended.
#[test]
fn overview_shows_a_combinations_tasks() {
    use sluice_seams::{Rev, TaskProgress, TaskState};
    let f = setup();
    three_submissions(&f);
    let (_, json) = sluice(&f, &["overview", "--json"]);
    let v: serde_json::Value = serde_json::from_str(&json).unwrap();
    let c = &v["branches"][0]["candidates"]
        .as_array()
        .unwrap()
        .iter()
        .find(|c| c["state"] == "testing")
        .unwrap()
        .clone();
    assert!(c.get("tasks").is_none());
    let task = |target: &str, state: TaskState, exit: Option<i32>| TaskProgress {
        target: target.into(),
        state,
        started: exit.map(|_| "2026-10-18T12:00:00Z".into()),
        ended: exit.map(|_| "2026-10-18T12:01:48Z".into()),
        exit,
    };
    f.world.says_tasks(
        &Rev::new(c["revision"].as_str().unwrap()),
        &[
            task("tests:t-cards", TaskState::Passed, Some(0)),
            task("tests:t-batch-cards", TaskState::Running, None),
            task("plugin:test", TaskState::Waiting, None),
        ],
    );
    sluice(&f, &["step", BRANCH]);

    let (_, json) = sluice(&f, &["overview", "--json"]);
    let v: serde_json::Value = serde_json::from_str(&json).unwrap();
    let c = v["branches"][0]["candidates"]
        .as_array()
        .unwrap()
        .iter()
        .find(|c| c["state"] == "testing")
        .unwrap()
        .clone();
    assert_eq!(
        c["tasks"],
        serde_json::json!([
            {"target": "tests:t-cards", "state": "passed",
             "started": "2026-10-18T12:00:00Z", "ended": "2026-10-18T12:01:48Z", "exit": 0},
            {"target": "tests:t-batch-cards", "state": "running"},
            {"target": "plugin:test", "state": "waiting"},
        ])
    );
    let (_, text) = sluice(&f, &["overview"]);
    assert!(
        text.lines().any(|l| l.starts_with(&format!(
            "  testing {BRANCH} + #3 unit/forecast · 1/3 tasks · running tests:t-batch-cards · "
        ))),
        "{text}"
    );
}

/// `a-runs-output-is-timed-as-it-arrives`: `status` says how far a
/// combination under test has got, a line under the branch's counts, the
/// rows as they were.
#[test]
fn status_shows_a_combinations_progress() {
    use sluice_core::Clock;
    use sluice_seams::{Rev, TaskProgress, TaskState};
    let f = setup();
    three_submissions(&f);
    let (_, before) = sluice(&f, &["status", BRANCH]);
    assert!(
        before.lines().any(
            |l| l == format!("  testing {BRANCH} + #3 unit/forecast").as_str()
                || l.starts_with(&format!("  testing {BRANCH} + #3 unit/forecast · "))
        ),
        "{before}"
    );
    let (_, json) = sluice(&f, &["status", "3", "--json"]);
    let rev = Rev::new(
        serde_json::from_str::<serde_json::Value>(&json).unwrap()["tested"]["combination"]
            .as_str()
            .unwrap(),
    );
    let started = (f.clock.now() - chrono::Duration::minutes(4))
        .to_rfc3339_opts(chrono::SecondsFormat::Secs, true);
    let task = |target: &str, state: TaskState, started: Option<&str>| TaskProgress {
        target: target.into(),
        state,
        started: started.map(String::from),
        ended: None,
        exit: (state == TaskState::Passed).then_some(0),
    };
    f.world.says_tasks(
        &rev,
        &[
            task("tests:t-cards", TaskState::Passed, None),
            task("tests:t-batch-cards", TaskState::Running, Some(&started)),
            task("plugin:test", TaskState::Waiting, None),
        ],
    );
    sluice(&f, &["step", BRANCH]);

    let head = format!(
        "  testing {BRANCH} + #3 unit/forecast · 1/3 tasks · running tests:t-batch-cards 4m"
    );
    let (_, text) = sluice(&f, &["status", BRANCH]);
    let lines: Vec<&str> = text.lines().collect();
    let at = lines
        .iter()
        .position(|l| l.starts_with(&head))
        .unwrap_or_else(|| panic!("{text}"));
    assert!(lines[at].contains(" · "), "{text}");
    assert!(
        lines[at + 1..]
            .iter()
            .any(|l| l.starts_with("  #3 unit/forecast  testing ")
                && l.ends_with(&format!("{BRANCH} + #3"))),
        "{text}"
    );
    let (_, text) = sluice(&f, &["status", "3"]);
    assert!(text.lines().any(|l| l.starts_with(&head)), "{text}");
    // A submission in no combination under test has no line.
    let (_, text) = sluice(&f, &["status", "1"]);
    assert!(!text.contains("  testing "), "{text}");
}

/// Submission `id` as if its submit gave `subject`, written on its live
/// record, since no submit here takes one yet.
fn give_subject(f: &Fakes, id: u64, subject: &str) {
    edit_record(f, id, |doc| doc["subject"] = subject.into());
}

/// Submission `id`'s record on `BRANCH`, changed by `edit`, as another
/// version of sluice would have written it.
fn edit_record(f: &Fakes, id: u64, edit: impl FnOnce(&mut serde_json::Value)) {
    let state = f.seams().state;
    let _lock = state.wait_lock(BRANCH).unwrap();
    let read = state.read(BRANCH).unwrap();
    let path = format!("submissions/{id}.json");
    let mut doc: serde_json::Value = serde_json::from_slice(&read.files[&path]).unwrap();
    edit(&mut doc);
    let mut changes = sluice_seams::Changes::default();
    changes
        .put
        .insert(path, serde_json::to_vec_pretty(&doc).unwrap());
    assert!(matches!(
        state.write(BRANCH, read.version, changes).unwrap(),
        sluice_seams::Written::Written(_)
    ));
}

/// The column a row's state begins at.
fn state_column(row: &str) -> usize {
    [" queued ", " testing ", " waiting ", " landed ", " failed "]
        .iter()
        .find_map(|w| row.find(w))
        .unwrap_or_else(|| panic!("no state in {row}"))
}

/// `an-entry-is-shown-by-its-number-and-its-subject`: each row begins with
/// its number and its subject, or its branch where its submit gave none,
/// padded so the columns after line up; a combination names each of its
/// submissions once, a row's own number standing alone.
#[test]
fn status_names_each_submission_with_its_subject() {
    let f = setup();
    work(&f, "unit/review", "agent-r", &[("plugin/a", Some("a"))]);
    work(&f, "unit/forecast", "agent-f", &[("plugin/b", Some("b"))]);
    for w in ["unit/review", "unit/forecast"] {
        sluice(&f, &["submit", BRANCH, "--worktree", w, "--no-wait"]);
    }
    give_subject(&f, 1, "Batch review cards");
    f.world.hold_runs(true);
    sluice(&f, &["step", BRANCH]);

    let (_, out) = sluice(&f, &["status", BRANCH]);
    let lines: Vec<&str> = out.lines().collect();
    let one = lines
        .iter()
        .find(|l| l.starts_with("  #1 "))
        .unwrap_or_else(|| panic!("{out}"));
    let two = lines
        .iter()
        .find(|l| l.starts_with("  #2 "))
        .unwrap_or_else(|| panic!("{out}"));
    assert!(
        one.starts_with("  #1 Batch review cards  testing   agent-r  unit/review   "),
        "{out}"
    );
    assert!(one.ends_with(&format!("   {BRANCH} + #1")), "{out}");
    assert!(two.starts_with("  #2 unit/forecast       "), "{out}");
    assert_eq!(state_column(one), state_column(two), "{out}");
    assert!(
        lines.iter().any(|l| l.starts_with(&format!(
            "  testing {BRANCH} + #1 Batch review cards + #2 unit/forecast · "
        ))),
        "{out}"
    );

    // One submission's status names the combination the same way.
    let (_, out) = sluice(&f, &["status", "2"]);
    assert!(
        out.lines().any(|l| l.starts_with(&format!(
            "  testing {BRANCH} + #1 Batch review cards + #2 unit/forecast"
        ))),
        "{out}"
    );
    assert!(
        out.lines()
            .any(|l| l.starts_with("  #2 unit/forecast  testing ")
                && l.ends_with(&format!("{BRANCH} + #1 Batch review cards + #2"))),
        "{out}"
    );
}

/// A subject is shown on its row's one line, each run of control
/// characters a space, and kept as given under `--json`.
#[test]
fn status_shows_a_subject_on_one_line() {
    let f = setup();
    work(&f, "unit/review", "agent-r", &[("plugin/a", Some("a"))]);
    sluice(
        &f,
        &["submit", BRANCH, "--worktree", "unit/review", "--no-wait"],
    );
    give_subject(&f, 1, "Batch review\ncards\u{1b}[31m");
    let (_, out) = sluice(&f, &["status", BRANCH]);
    assert!(
        out.lines()
            .any(|l| l.starts_with("  #1 Batch review cards [31m  queued ")),
        "{out}"
    );
    assert!(!out.contains('\u{1b}'), "{out}");
    let v = json(&sluice(&f, &["status", "1", "--json"]).1);
    assert_eq!(v["subject"], "Batch review\ncards\u{1b}[31m");
}

/// `an-entry-is-shown-by-its-number-and-its-subject`: a waiting submission
/// names what it waits on by its subject, a landed one's read from the
/// finished index, or the history's records under `--all`.
#[test]
fn status_names_what_a_submission_waits_on() {
    let f = setup();
    f.world
        .fails_with("tests:t-batch-cards", "tests/t_cards.py", "broken");
    work(&f, "unit/review", "agent-r", &[("plugin/a", Some("a"))]);
    sluice(
        &f,
        &["submit", BRANCH, "--worktree", "unit/review", "--no-wait"],
    );
    give_subject(&f, 1, "Batch review cards");
    sluice(&f, &["run", "--rounds", "6"]);
    assert!(f.world.files(BRANCH).contains_key(".finished/1.json"));
    work(
        &f,
        "unit/b",
        "agent-b",
        &[("tests/t_cards.py", Some("broken"))],
    );
    assert_eq!(
        sluice(&f, &["submit", BRANCH, "--worktree", "unit/b"]).0,
        FAILED
    );
    work(&f, "unit/cards", "agent-c", &[("plugin/c", Some("c"))]);
    sluice(
        &f,
        &[
            "submit",
            BRANCH,
            "--worktree",
            "unit/cards",
            "--after",
            "2,1",
            "--no-wait",
        ],
    );
    sluice(&f, &["step", BRANCH]);
    for args in [&["status", BRANCH][..], &["status", BRANCH, "--all"]] {
        let (_, out) = sluice(&f, args);
        let row = out
            .lines()
            .find(|l| l.starts_with("  #3 "))
            .unwrap_or_else(|| panic!("{out}"));
        assert!(
            row.ends_with("   after #2 unit/b, #1 Batch review cards"),
            "{out}"
        );
    }
    let (_, out) = sluice(&f, &["status", BRANCH, "--all"]);
    assert!(
        out.lines()
            .any(|l| l.starts_with("  #1 Batch review cards  landed ")),
        "{out}"
    );
}

/// `the-overview-orders-branches-by-the-default-branchs-policy`: the
/// branches in the order the default branch's policy writes their tables,
/// read at its own revision when it has no records; every other branch is
/// still gated by its own policy.
#[test]
fn overview_orders_branches_as_the_policy_names_them() {
    let f = Fakes::new();
    // The repository's HEAD names release before bolt/*; the bolt branches'
    // own policies name them the other way round.
    f.world.init(
        "main",
        &[(
            ".config/sluice.toml",
            "[branches.release]\nrequire = []\n[branches.\"bolt/*\"]\nrequire = []\n",
        )],
    );
    let theirs = "[branches.\"bolt/*\"]\nrequire = []\n[branches.release]\nrequire = []\n";
    for b in ["bolt/b", "release", "bolt/a"] {
        f.world.init(b, &[(".config/sluice.toml", theirs)]);
        let head = f.world.work(&f.world.tip(b), &[("work", Some(b))]);
        let worktree = format!("w/{b}");
        f.world.session(&worktree, "agent", &head);
        let (code, _) = sluice(&f, &["submit", b, "--worktree", &worktree, "--no-wait"]);
        assert_eq!(code, 0, "submitting to {b}");
    }

    let (_, json) = sluice(&f, &["overview", "--json"]);
    let v: serde_json::Value = serde_json::from_str(&json).unwrap();
    let order: Vec<&str> = v["branches"]
        .as_array()
        .unwrap()
        .iter()
        .map(|b| b["branch"].as_str().unwrap())
        .collect();
    assert_eq!(order, ["release", "bolt/a", "bolt/b"]);
    let (_, text) = sluice(&f, &["overview"]);
    let heads: Vec<&str> = text
        .lines()
        .filter(|l| !l.starts_with(' '))
        .map(|l| l.split(' ').next().unwrap())
        .collect();
    assert_eq!(heads, ["release", "bolt/a", "bolt/b"]);
}

/// `the-overview-orders-branches-by-the-default-branchs-policy`: the
/// default branch's policy orders the overview at the revision its view
/// reads it at, the one this host holds, and not at the revision its
/// records last saw, never fetching.
#[test]
fn overview_orders_branches_by_the_revision_this_host_holds() {
    let f = Fakes::new();
    // The revision main's records last saw names release before bolt/*;
    // the one this host holds names them the other way round.
    let saw = f.world.init(
        "main",
        &[(
            POLICY_PATH,
            "[branches.main]\nrequire = []\n[branches.release]\nrequire = []\n\
             [branches.\"bolt/*\"]\nrequire = []\n",
        )],
    );
    let theirs = "[branches.\"bolt/*\"]\nrequire = []\n[branches.release]\nrequire = []\n";
    for b in ["release", "bolt/a"] {
        f.world.init(b, &[(POLICY_PATH, theirs)]);
    }
    for b in ["main", "release", "bolt/a"] {
        let head = f.world.work(&f.world.tip(b), &[("work", Some(b))]);
        let worktree = format!("w/{b}");
        f.world.session(&worktree, "agent", &head);
        let (code, out) = sluice(&f, &["submit", b, "--worktree", &worktree, "--no-wait"]);
        assert_eq!(code, 0, "submitting to {b}: {out}");
    }
    {
        let _lock = f.state.lock("main").unwrap().unwrap();
        let read = f.state.read("main").unwrap();
        let mut doc: serde_json::Value =
            serde_json::from_slice(&read.files["branch.json"]).unwrap();
        doc["base"] = saw.0.clone().into();
        let mut put = std::collections::BTreeMap::new();
        put.insert("branch.json".to_string(), serde_json::to_vec(&doc).unwrap());
        let changes = Changes {
            put,
            ..Changes::default()
        };
        f.state.write("main", read.version, changes).unwrap();
    }
    let holds = f.world.work(
        &saw,
        &[(
            POLICY_PATH,
            Some(
                "[branches.main]\nrequire = []\n[branches.\"bolt/*\"]\nrequire = []\n\
                 [branches.release]\nrequire = []\n",
            ),
        )],
    );
    f.world.set_branch("main", &holds);

    let (code, json) = sluice(&f, &["overview", "--json"]);
    assert_eq!(code, 0, "{json}");
    let v: serde_json::Value = serde_json::from_str(&json).unwrap();
    let branches = v["branches"].as_array().unwrap();
    let main = &branches[0];
    assert_eq!(main["branch"], "main", "{json}");
    assert_eq!(main["at"], saw.0.as_str(), "{json}");
    assert_eq!(main["revision"], holds.0.as_str(), "{json}");
    let order: Vec<&str> = branches
        .iter()
        .map(|b| b["branch"].as_str().unwrap())
        .collect();
    assert_eq!(order, ["main", "bolt/a", "release"]);
    let (_, text) = sluice(&f, &["overview"]);
    let heads: Vec<&str> = text
        .lines()
        .filter(|l| !l.starts_with(' '))
        .map(|l| l.split(' ').next().unwrap())
        .collect();
    assert_eq!(heads, ["main", "bolt/a", "release"]);
}

/// `a-branch-that-cannot-be-read-is-refused-alone`: a branch whose policy
/// the overview could not read is shown with the refusal, in the words it
/// was refused with, and hides no other branch; nothing of it is read from
/// the policy it was refused.
#[test]
fn overview_shows_a_branch_whose_policy_is_refused_and_every_other() {
    let f = setup();
    three_submissions(&f);
    // A bolt with records, which last saw a revision whose policy the
    // core has since come to refuse.
    let stale = "bolt/stale";
    let policy = "[branches.\"bolt/*\"]\nrequire = []\n";
    f.world.init(stale, &[(".config/sluice.toml", policy)]);
    let head = f.world.work(&f.world.tip(stale), &[("work", Some("w"))]);
    f.world.session("w/stale", "agent", &head);
    let (code, _) = sluice(&f, &["submit", stale, "--worktree", "w/stale", "--no-wait"]);
    assert_eq!(code, 0);
    let cached =
        format!("{policy}[[checkout.cache]]\nkey = [\"Cargo.lock\"]\npaths = [\"target\"]\n");
    let at = f.world.work(
        &f.world.tip(stale),
        &[(".config/sluice.toml", Some(cached.as_str()))],
    );
    f.world.set_branch(stale, &at);
    {
        let _lock = f.state.lock(stale).unwrap().unwrap();
        let read = f.state.read(stale).unwrap();
        let mut doc: serde_json::Value =
            serde_json::from_slice(&read.files["branch.json"]).unwrap();
        doc["base"] = at.0.clone().into();
        let mut put = std::collections::BTreeMap::new();
        put.insert("branch.json".to_string(), serde_json::to_vec(&doc).unwrap());
        let changes = Changes {
            put,
            ..Changes::default()
        };
        f.state.write(stale, read.version, changes).unwrap();
    }

    let (code, json) = sluice(&f, &["overview", "--json"]);
    assert_eq!(code, 0, "{json}");
    let v: serde_json::Value = serde_json::from_str(&json).unwrap();
    let branches = v["branches"].as_array().unwrap();
    let names: Vec<&str> = branches
        .iter()
        .map(|b| b["branch"].as_str().unwrap())
        .collect();
    assert_eq!(names, [BRANCH, stale]);
    let read = &branches[0];
    assert!(read.get("unread").is_none(), "{json}");
    assert_eq!(read["depth"], 1);
    assert_eq!(read["parallel"], 4);
    let refused = &branches[1];
    let words = refused["unread"].as_str().unwrap();
    assert!(
        words.starts_with(&format!("{stale}'s policy at {}: ", at.0))
            && words.contains("[checkout] declares a cache")
            && words.contains("Remove [[checkout.cache]] from .config/sluice.toml"),
        "{words}"
    );
    assert!(refused["parallel"].is_null(), "{json}");
    assert_eq!(refused["candidates"], serde_json::json!([]));

    let (code, text) = sluice(&f, &["overview"]);
    assert_eq!(code, 0, "{text}");
    assert!(
        text.starts_with(&format!(
            "{BRANCH} at {} · 1 in the queue",
            f.world.tip(BRANCH).short()
        )),
        "{text}"
    );
    assert!(
        text.contains(&format!("\n{stale} could not be read: {words}\n")),
        "{text}"
    );

    // The home view counts the same branches, the refused one with its
    // refusal.
    let v = home(&f, "unit/forecast");
    let counts = v["branches"].as_array().unwrap();
    assert_eq!(counts[0]["depth"], 1);
    assert!(counts[0].get("unread").is_none(), "{v}");
    assert_eq!(counts[1]["unread"], words);
    let (code, text) = sluice(&f, &["--worktree", "unit/forecast"]);
    assert_eq!(code, 0, "{text}");
    assert!(
        text.contains(&format!("\n{stale} could not be read: {words}\n")),
        "{text}"
    );
}

#[test]
fn overview_of_a_repository_with_no_records_says_so() {
    let f = setup();
    let (code, text) = sluice(&f, &["overview"]);
    assert_eq!(code, 0);
    assert_eq!(text, "no branch has records here\n");
    let (_, json) = sluice(&f, &["overview", "--json"]);
    let v: serde_json::Value = serde_json::from_str(&json).unwrap();
    assert_eq!(v["branches"], serde_json::json!([]));
}

/// A pause that does `between(n)` before the `n`th wait, and stops after
/// `rounds` of them.
struct Between<'a> {
    n: Cell<usize>,
    rounds: usize,
    between: &'a dyn Fn(usize),
}

impl Pause for Between<'_> {
    fn pause(&self) -> bool {
        let n = self.n.get() + 1;
        self.n.set(n);
        if n > self.rounds {
            return false;
        }
        (self.between)(n);
        true
    }
}

#[test]
fn overview_watch_prints_a_line_at_start_and_on_each_change() {
    let f = setup();
    // The host process's passes start its combination, which stays.
    f.world.hold_runs(true);
    work(
        &f,
        "unit/touches",
        "crw-1-unit-1",
        &[("plugin/lib/plan.py", Some("touched"))],
    );
    let between = |n: usize| {
        if n == 2 {
            sluice(
                &f,
                &["submit", BRANCH, "--worktree", "unit/touches", "--no-wait"],
            );
        }
    };
    let pause = Between {
        n: Cell::new(0),
        rounds: 4,
        between: &between,
    };
    let cli = Cli::try_parse_from(["sluice", "overview", "--json", "--watch"]).unwrap();
    let mut out = Vec::new();
    let code = run(
        cli,
        f.seams(),
        &support::FakeHost::new(f.world.clone(), 0),
        &(),
        &(),
        &f.clock,
        &pause,
        &mut out,
    )
    .unwrap();
    assert_eq!(code, sluice::STOPPED);
    let out = String::from_utf8(out).unwrap();
    let lines: Vec<&str> = out.lines().collect();
    // At the start, then once for the submission; the fake clock moves on
    // at every read, and the time alone prints nothing.
    assert_eq!(lines.len(), 2, "{out}");
    let first: serde_json::Value = serde_json::from_str(lines[0]).unwrap();
    let second: serde_json::Value = serde_json::from_str(lines[1]).unwrap();
    assert_eq!(first["branches"], serde_json::json!([]));
    assert_eq!(second["branches"][0]["depth"], 1);
}

#[test]
fn watch_needs_json() {
    assert!(Cli::try_parse_from(["sluice", "overview", "--watch"]).is_err());
}

// ---------------------------------------------------------------------------
// One reader of the repository's queues on the host
// ---------------------------------------------------------------------------

/// The overview as a reader read it of queues no test's records hold:
/// `#7` under test on the branch.
fn seven_testing() -> serde_json::Value {
    let g = setup();
    g.world.hold_runs(true);
    work(&g, "unit/r", "agent-r", &[("plugin/r", Some("r"))]);
    sluice(&g, &["submit", BRANCH, "--worktree", "unit/r", "--no-wait"]);
    sluice(&g, &["step", BRANCH]);
    let (_, out) = sluice(&g, &["overview", "--json"]);
    let mut doc = json(&out);
    let b = &mut doc["branches"][0];
    assert_eq!(b["submissions"][0]["state"], "testing", "{b}");
    b["submissions"][0]["id"] = 7.into();
    b["submissions"][0]["tested"]["submissions"] = serde_json::json!([7]);
    b["candidates"][0]["submissions"] = serde_json::json!([7]);
    doc
}

/// A watch that finds no reader becomes it, and writes each document it
/// prints, whole: at its start, and once the submission is queued.
#[test]
fn watch_with_no_reader_writes_each_document() {
    let f = setup();
    // The host process's passes start its combination, which stays.
    f.world.hold_runs(true);
    work(
        &f,
        "unit/touches",
        "crw-1-unit-1",
        &[("plugin/lib/plan.py", Some("touched"))],
    );
    let written = RefCell::new(Vec::new());
    let between = |n: usize| {
        written.borrow_mut().push(sent());
        if n == 2 {
            sluice(
                &f,
                &["submit", BRANCH, "--worktree", "unit/touches", "--no-wait"],
            );
        }
    };
    let pause = Between {
        n: Cell::new(0),
        rounds: 4,
        between: &between,
    };
    let (code, out) = sluice_with(&f, &pause, &["overview", "--json", "--watch"]);
    assert_eq!(code, sluice::STOPPED);
    let lines: Vec<serde_json::Value> = out.lines().map(json).collect();
    assert_eq!(lines.len(), 2, "{out}");
    let written = written.into_inner();
    assert_eq!(written[0].as_ref(), Some(&lines[0]));
    assert_eq!(written[2].as_ref(), Some(&lines[1]));
    assert_eq!(lines[1]["schema"], "sluice/overview@1");
    assert_eq!(lines[1]["branches"][0]["depth"], 1);
}

/// A watch that finds a live reader follows its document: what it prints
/// is what the reader wrote, which no records here hold.
#[test]
fn watch_follows_the_readers_document() {
    let f = setup();
    let doc = seven_testing();
    let _reader = host_sends(&doc);
    let pause = Between {
        n: Cell::new(0),
        rounds: 2,
        between: &|_| {},
    };
    let (code, out) = sluice_with(&f, &pause, &["overview", "--json", "--watch"]);
    assert_eq!(code, sluice::STOPPED);
    let lines: Vec<serde_json::Value> = out.lines().map(json).collect();
    assert_eq!(lines, [doc], "{out}");
}

/// A follower prints the reader's document again each time it changes,
/// and never for its time alone.
#[test]
fn watch_follows_each_change_once() {
    let f = setup();
    let testing = seven_testing();
    let mut landed = testing.clone();
    let b = &mut landed["branches"][0];
    b["depth"] = 0.into();
    b["submissions"] = serde_json::json!([]);
    b["candidates"] = serde_json::json!([]);
    b["recent"] = serde_json::json!([{
        "at": "2026-10-11T09:05:00Z", "event": "landed", "ids": [7], "to": "f00d",
    }]);
    let mut later = landed.clone();
    later["at"] = "2026-10-11T09:10:00Z".into();
    let _reader = host_sends(&testing);
    let between = |n: usize| match n {
        1 => host_sends_on(&landed),
        2 => host_sends_on(&later),
        _ => {}
    };
    let pause = Between {
        n: Cell::new(0),
        rounds: 3,
        between: &between,
    };
    let (_, out) = sluice_with(&f, &pause, &["overview", "--json", "--watch"]);
    let lines: Vec<serde_json::Value> = out.lines().map(json).collect();
    assert_eq!(lines, [testing, landed], "{out}");
}

/// The overview as a reader read it of queues no test's records hold:
/// `#1` under test on the branch from a head of its own, `done` of its
/// five tasks ended.
fn one_testing(done: usize) -> serde_json::Value {
    use sluice_seams::{TaskProgress, TaskState};
    let g = setup();
    g.world.hold_runs(true);
    work(&g, "unit/r", "agent-r", &[("plugin/r", Some("r"))]);
    sluice(&g, &["submit", BRANCH, "--worktree", "unit/r", "--no-wait"]);
    sluice(&g, &["step", BRANCH]);
    let tasks: Vec<TaskProgress> = (0..5)
        .map(|i| {
            let state = match i {
                i if i < done => TaskState::Passed,
                i if i == done => TaskState::Running,
                _ => TaskState::Waiting,
            };
            TaskProgress {
                target: format!("t{i}:test"),
                state,
                started: None,
                ended: None,
                exit: state.ended().then_some(0),
            }
        })
        .collect();
    g.world.says_tasks(&tested(&g, 1), &tasks);
    // A round keeps what the runner says beside the records.
    sluice(&g, &["step", BRANCH]);
    let (_, out) = sluice(&g, &["overview", "--json"]);
    json(&out)
}

/// A wait that finds no reader: the host process it reaches is the reader,
/// and writes the whole overview, every branch's, not only the wait's own.
#[test]
fn a_wait_with_no_reader_has_the_host_process_write_the_whole_overview() {
    let f = setup();
    let other = "bolt/other";
    f.world.init(other, &[(".config/sluice.toml", POLICY)]);
    work(&f, "unit/a", "agent-a", &[("plugin/a", Some("a"))]);
    let head = f
        .world
        .work(&f.world.tip(other), &[("plugin/b", Some("b"))]);
    f.world.session("unit/b", "agent-b", &head);
    f.world.hold_runs(true);
    sluice(&f, &["submit", other, "--worktree", "unit/b", "--no-wait"]);
    f.world.hold_runs(false);
    sluice(&f, &["submit", BRANCH, "--worktree", "unit/a", "--no-wait"]);
    let (code, out) = sluice(&f, &["wait", "2"]);
    assert_eq!(code, LANDED, "{out}");
    let doc = sent().expect("the reader's document");
    assert_eq!(doc["schema"], "sluice/overview@1");
    let mut branches: Vec<&str> = doc["branches"]
        .as_array()
        .unwrap()
        .iter()
        .map(|b| b["branch"].as_str().unwrap())
        .collect();
    branches.sort();
    assert_eq!(branches, [BRANCH, other], "{doc}");
}

/// A wait that finds a live reader says its combination's progress from
/// the reader's document, which no records here hold.
#[test]
fn wait_follows_the_readers_progress() {
    let f = setup();
    f.world.hold_runs(true);
    work(&f, "unit/a", "agent-a", &[("plugin/a", Some("a"))]);
    sluice(&f, &["submit", BRANCH, "--worktree", "unit/a", "--no-wait"]);
    let _reader = host_sends(&one_testing(3));
    let pause = Between {
        n: Cell::new(0),
        rounds: 2,
        between: &|_| {},
    };
    let (code, out) = sluice_with(&f, &pause, &["wait", "1"]);
    assert_eq!(code, sluice::STOPPED, "{out}");
    let lines: Vec<&str> = out.lines().collect();
    assert_eq!(lines.len(), 2, "{out}");
    assert!(
        lines[0].starts_with(&format!(
            "testing {BRANCH} + #1 · 3/5 tasks · running t3:test"
        )),
        "{out}"
    );
    assert_eq!(lines[1], "still waiting: sluice wait 1");
}

/// `doc`'s first submission of the branch given the work of `f`'s
/// submission `id`: its head, its submitter and when it was submitted, so
/// the reader's document holds that one submission as its reader read it,
/// whatever else it says of it.
fn as_the_work_of(f: &Fakes, id: u64, mut doc: serde_json::Value) -> serde_json::Value {
    let own = json(&sluice(f, &["status", &id.to_string(), "--json"]).1);
    let held = &mut doc["branches"][0]["submissions"][0];
    for key in ["head", "from", "submitted"] {
        held[key] = own[key].clone();
    }
    doc
}

/// Out of time, a follower's `--json` is its record as the document that
/// `sluice host` sends holds it, which here says `testing` as no record
/// here does.
#[test]
fn wait_out_of_time_prints_the_readers_record() {
    let f = setup();
    f.world.hold_runs(true);
    work(&f, "unit/a", "agent-a", &[("plugin/a", Some("a"))]);
    sluice(&f, &["submit", BRANCH, "--worktree", "unit/a", "--no-wait"]);
    let doc = as_the_work_of(&f, 1, one_testing(3));
    let _reader = host_sends(&doc);
    let (code, out) = sluice(&f, &["wait", "1", "--timeout", "2s", "--json"]);
    assert_eq!(code, sluice::WAITING, "{out}");
    let held = &doc["branches"][0]["submissions"][0];
    assert_eq!(json(&out), *held);
    assert_eq!(held["state"], "testing");
}

/// `a-wait-reports-its-own-submissions-end-and-never-anothers`: a reader's
/// document that gives a follower's number to other work, another head
/// from another worktree, holds another submission: out of time, the
/// wait's `--json` is its own record, read from its records, never
/// the other's.
#[test]
fn a_wait_out_of_time_takes_no_other_works_record_from_the_reader() {
    let f = setup();
    f.world.hold_runs(true);
    work(&f, "unit/a", "agent-a", &[("plugin/a", Some("a"))]);
    sluice(&f, &["submit", BRANCH, "--worktree", "unit/a", "--no-wait"]);
    let doc = one_testing(3);
    let _reader = host_sends(&doc);
    let (code, out) = sluice(&f, &["wait", "1", "--timeout", "2s", "--json"]);
    assert_eq!(code, sluice::WAITING, "{out}");
    let other = &doc["branches"][0]["submissions"][0];
    let own = json(&sluice(&f, &["status", "1", "--json"]).1);
    assert_ne!(own["head"], other["head"]);
    let waited = json(&out);
    assert_eq!(
        (
            &waited["head"],
            &waited["from"]["worktree"],
            &waited["state"]
        ),
        (
            &own["head"],
            &own["from"]["worktree"],
            &serde_json::json!("queued")
        ),
        "its own record, as the wait read it: {out}"
    );
    assert_eq!(waited["from"]["worktree"], "unit/a");
}

/// Once the reader's document no longer holds a follower's submission,
/// the wait reads its record once and says how it ended.
#[test]
fn followed_wait_reports_its_landing() {
    let f = setup();
    work(&f, "unit/a", "agent-a", &[("plugin/a", Some("a"))]);
    sluice(&f, &["submit", BRANCH, "--worktree", "unit/a", "--no-wait"]);
    let (_, queued) = sluice(&f, &["overview", "--json"]);
    let _reader = host_sends(&json(&queued));
    let between = |n: usize| {
        if n == 3 {
            // The reader's rounds land it, and its document says so.
            for _ in 0..8 {
                f.sluice().step(BRANCH).unwrap();
            }
            let (_, now) = sluice(&f, &["overview", "--json"]);
            let now = json(&now);
            assert_eq!(now["branches"][0]["submissions"], serde_json::json!([]));
            host_sends_on(&now);
        }
    };
    let pause = Between {
        n: Cell::new(0),
        rounds: 10,
        between: &between,
    };
    let (code, out) = sluice_with(&f, &pause, &["wait", "1"]);
    assert_eq!(code, LANDED, "{out}");
    // It waited on the document, and ran no round of its own.
    assert_eq!(pause.n.get(), 3, "{out}");
    let tip = f.world.tip(BRANCH);
    assert!(
        out.ends_with(&format!("passed · landed as {}\n", &tip.0[..7])),
        "{out}"
    );
}

/// A follower's submission withdrawn ends its wait as a wait that read the
/// records would.
#[test]
fn followed_wait_reports_its_withdrawal() {
    let f = setup();
    f.world.hold_runs(true);
    work(&f, "unit/a", "agent-a", &[("plugin/a", Some("a"))]);
    sluice(&f, &["submit", BRANCH, "--worktree", "unit/a", "--no-wait"]);
    let (_, queued) = sluice(&f, &["overview", "--json"]);
    let _reader = host_sends(&json(&queued));
    let between = |n: usize| match n {
        1 => {
            sluice(&f, &["withdraw", "1"]);
        }
        2 => {
            let (_, now) = sluice(&f, &["overview", "--json"]);
            host_sends_on(&json(&now));
        }
        _ => {}
    };
    let pause = Between {
        n: Cell::new(0),
        rounds: 10,
        between: &between,
    };
    let (code, out) = sluice_with(&f, &pause, &["wait", "1", "--json"]);
    assert_eq!(code, sluice::WITHDRAWN, "{out}");
    assert_eq!(json(&out)["state"], "withdrawn");
    assert_eq!(pause.n.get(), 2, "{out}");
}

// ---------------------------------------------------------------------------
// A read the reader could not make
// ---------------------------------------------------------------------------

/// The words git fails to read the records with on a loaded host.
const UNREADABLE: &str = "fatal: unable to read 4b825dc6: Resource temporarily unavailable";

/// Queues whose records a watch reads at each tick: submission 1, queued.
fn one_queued() -> Fakes {
    let f = setup();
    work(&f, "unit/a", "agent-a", &[("plugin/a", Some("a"))]);
    sluice(&f, &["submit", BRANCH, "--worktree", "unit/a", "--no-wait"]);
    f
}

/// The error document a failing overview prints, with `words`.
fn failure(words: &str) -> serde_json::Value {
    sluice::told::document(sluice::told::Kind::Internal, words, &[])
}

/// `doc` is the error document a failing overview prints, its message
/// holding `words` whole.
fn assert_failure(doc: &serde_json::Value, words: &str) {
    assert_eq!(doc["error"]["kind"], "internal", "{doc}");
    let message = doc["error"]["message"].as_str().unwrap_or_default();
    assert!(message.contains(words), "{doc}");
    assert_eq!(doc["error"]["next"], serde_json::json!([]), "{doc}");
}

/// A watch that is the reader and cannot list the records writes the
/// failure as the reader's document, and the overview once it reads it.
#[test]
fn a_watchs_read_fails_and_then_succeeds() {
    let f = one_queued();
    // The host process's passes start its combination, which stays.
    f.world.hold_runs(true);
    let written = RefCell::new(Vec::new());
    let between = |n: usize| {
        written.borrow_mut().push(sent().expect("a document"));
        match n {
            1 => f.world.fail_state_list(Some(UNREADABLE)),
            2 => f.world.fail_state_list(None),
            _ => {}
        }
    };
    let pause = Between {
        n: Cell::new(0),
        rounds: 3,
        between: &between,
    };
    let (code, out) = sluice_with(&f, &pause, &["overview", "--json", "--watch"]);
    assert_eq!(code, sluice::STOPPED, "{out}");
    let written = written.into_inner();
    assert_eq!(written[0]["branches"][0]["depth"], 1, "{}", written[0]);
    assert_failure(&written[1], UNREADABLE);
    assert_eq!(written[2]["schema"], "sluice/overview@1", "{}", written[2]);
    assert_eq!(written[2]["branches"][0]["depth"], 1, "{}", written[2]);
}

/// A failure that stands with the same words is written once by the host
/// process: what the test put in its place after the first stands, and the
/// watch, which prints what the document holds, printed the failure once.
#[test]
fn a_standing_failure_is_written_once() {
    let f = one_queued();
    // The host process's passes start its combination, which stays.
    f.world.hold_runs(true);
    let put = serde_json::json!({ "put": "by the test" });
    let between = |n: usize| match n {
        1 => f.world.fail_state_list(Some(UNREADABLE)),
        2 => {
            assert_failure(&sent().expect("a document"), UNREADABLE);
            host_sends_on(&put);
        }
        _ => {}
    };
    // Five ticks after the first fail.
    let pause = Between {
        n: Cell::new(0),
        rounds: 5,
        between: &between,
    };
    let (code, out) = sluice_with(&f, &pause, &["overview", "--json", "--watch"]);
    assert_eq!(code, sluice::STOPPED, "{out}");
    assert_eq!(pause.n.get(), 6, "{out}");
    assert_eq!(sent(), Some(put.clone()));
    let lines: Vec<serde_json::Value> = out.lines().map(json).collect();
    assert_eq!(lines.len(), 3, "{out}");
    assert_failure(&lines[1], UNREADABLE);
    assert_eq!(lines[2], put, "{out}");
}

/// A watch whose repository is gone ends at its next read, as a failing
/// overview does, with the read's words.
#[test]
fn a_watch_ends_once_its_repository_is_removed() {
    let f = one_queued();
    let gone = "fatal: not a git repository: '/fake/repo.git'";
    let between = |n: usize| {
        if n == 1 {
            f.world.repository_gone(true);
            f.world.fail_state_list(Some(gone));
        }
    };
    let pause = Between {
        n: Cell::new(0),
        rounds: 5,
        between: &between,
    };
    let cli = Cli::try_parse_from(["sluice", "overview", "--json", "--watch"]).unwrap();
    let mut out = Vec::new();
    let host = support::FakeHost::new(f.world.clone(), 0);
    let e = run(cli, f.seams(), &host, &(), &(), &f.clock, &pause, &mut out).unwrap_err();
    // `main` prints it as the error document and exits 3.
    assert_failure(&failure(&format!("{e:#}")), gone);
    assert_eq!(pause.n.get(), 1);
    let out = String::from_utf8(out).unwrap();
    assert_eq!(out.lines().count(), 1, "{out}");
}

/// The reader's document cannot be written: the watch's subscription
/// closes before `sluice host` sends one document; the watch subscribes
/// again at its next tick, prints the overview, and goes on.
#[test]
fn a_watch_survives_a_failed_write_of_the_readers_document() {
    let f = one_queued();
    // The host process's passes start its combination, which stays.
    f.world.hold_runs(true);
    end_host_process();
    let pause = Between {
        n: Cell::new(0),
        rounds: 3,
        between: &|_| {},
    };
    let (code, out) = sluice_with(&f, &pause, &["overview", "--json", "--watch"]);
    assert_eq!(code, sluice::STOPPED, "{out}");
    let lines: Vec<serde_json::Value> = out.lines().map(json).collect();
    let last = lines.last().unwrap_or_else(|| panic!("no line: {out}"));
    assert_eq!(last["branches"][0]["depth"], 1, "{out}");
}

/// A follower prints the reader's failure once, as any document the reader
/// writes, and the overview after it.
#[test]
fn a_follower_prints_the_readers_failure() {
    let f = setup();
    let doc = seven_testing();
    let _reader = host_sends(&doc);
    let between = |n: usize| match n {
        1 => host_sends_on(&failure("HTTP 503")),
        3 => host_sends_on(&doc),
        _ => {}
    };
    let pause = Between {
        n: Cell::new(0),
        rounds: 4,
        between: &between,
    };
    let (code, out) = sluice_with(&f, &pause, &["overview", "--json", "--watch"]);
    assert_eq!(code, sluice::STOPPED, "{out}");
    let lines: Vec<serde_json::Value> = out.lines().map(json).collect();
    assert_eq!(lines, [doc.clone(), failure("HTTP 503"), doc], "{out}");
}

/// A watch stopped while a failure stands ends as a stopped watch does.
#[test]
fn a_watch_stopped_while_a_failure_stands() {
    let f = one_queued();
    f.world.fail_state_list(Some(UNREADABLE));
    let pause = Between {
        n: Cell::new(0),
        rounds: 9,
        between: &|_| {},
    };
    let (code, out) = sluice_with(&f, &pause, &["overview", "--json", "--watch"]);
    assert_eq!(code, sluice::STOPPED, "{out}");
    assert_eq!(pause.n.get(), 10, "{out}");
    let lines: Vec<serde_json::Value> = out.lines().map(json).collect();
    assert_eq!(lines.len(), 1, "{out}");
    assert_failure(&lines[0], UNREADABLE);
}

/// `a-branch-that-cannot-be-read-is-refused-alone`: a wait that is the
/// reader and cannot read another branch's records writes the overview
/// with that branch unread, in the words it was refused with, once while
/// the refusal stands, and goes on waiting on its own submission.
#[test]
fn a_reader_wait_shows_a_branch_it_could_not_read() {
    let f = setup();
    f.world.hold_runs(true);
    let other = "bolt/other";
    f.world.init(other, &[(".config/sluice.toml", POLICY)]);
    for n in 1..=3 {
        let (path, worktree) = (format!("plugin/{n}"), format!("unit/{n}"));
        let head = f.world.work(&f.world.tip(other), &[(&path, Some("n"))]);
        f.world.session(&worktree, "agent", &head);
        sluice(&f, &["submit", other, "--worktree", &worktree, "--no-wait"]);
    }
    work(&f, "unit/a", "agent-a", &[("plugin/a", Some("a"))]);
    sluice(&f, &["submit", BRANCH, "--worktree", "unit/a", "--no-wait"]);
    f.world.fail_state_reads(other, Some(UNREADABLE));
    let put = serde_json::json!({ "put": "by the test" });
    let written = RefCell::new(None);
    let between = |n: usize| {
        if n == 1 {
            *written.borrow_mut() = sent();
            host_sends_on(&put);
        }
    };
    let pause = Between {
        n: Cell::new(0),
        rounds: 3,
        between: &between,
    };
    let (code, out) = sluice_with(&f, &pause, &["wait", "4"]);
    assert_eq!(code, sluice::STOPPED, "{out}");
    let doc = written.into_inner().expect("a document");
    assert_eq!(doc["schema"], "sluice/overview@1", "{doc}");
    let part = |name: &str| {
        doc["branches"]
            .as_array()
            .unwrap()
            .iter()
            .find(|b| b["branch"] == name)
            .cloned()
            .unwrap_or_else(|| panic!("{name} in {doc}"))
    };
    let own = part(BRANCH);
    assert!(own.get("unread").is_none(), "{doc}");
    assert_eq!(own["submissions"][0]["id"], 4, "{doc}");
    let unread = part(other);
    assert_eq!(unread["unread"], UNREADABLE, "{doc}");
    assert_eq!(unread["submissions"], serde_json::json!([]), "{doc}");
    // Written once while the refusal stands.
    assert_eq!(sent(), Some(put));
    assert!(out.ends_with("still waiting: sluice wait 4\n"), "{out}");
    let (_, status) = sluice(&f, &["status", "4", "--json"]);
    assert_eq!(json(&status)["state"], "testing");
}

/// Submissions 1 to 7 queued on the branch, each from a worktree of its
/// own.
fn seven_queued(f: &Fakes) {
    for n in 1..=7 {
        let (path, worktree) = (format!("plugin/{n}"), format!("unit/{n}"));
        work(f, &worktree, "agent", &[(&path, Some("n"))]);
        sluice(f, &["submit", BRANCH, "--worktree", &worktree, "--no-wait"]);
    }
}

/// A follower wait reads nothing from the reader's failure, and no record
/// in its place: its own records, which say `#7` withdrawn, would have
/// ended it.
#[test]
fn a_follower_wait_passes_over_the_readers_failure() {
    let f = setup();
    f.world.hold_runs(true);
    seven_queued(&f);
    let doc = seven_testing();
    let _reader = host_sends(&doc);
    let between = |n: usize| {
        if n == 1 {
            sluice(&f, &["withdraw", "7"]);
            host_sends_on(&failure("HTTP 503"));
        }
    };
    let pause = Between {
        n: Cell::new(0),
        rounds: 3,
        between: &between,
    };
    let (code, out) = sluice_with(&f, &pause, &["wait", "7"]);
    assert_eq!(code, sluice::STOPPED, "{out}");
    let lines: Vec<&str> = out.lines().collect();
    assert_eq!(lines.len(), 2, "{out}");
    assert!(
        lines[0].starts_with(&format!("testing {BRANCH} + #7 · ")),
        "{out}"
    );
    assert_eq!(lines[1], "still waiting: sluice wait 7");
}

/// Out of time while the reader's document is its failure, a follower's
/// `--json` is its record as the last overview it read held it.
#[test]
fn a_follower_wait_out_of_time_on_a_failure() {
    let f = setup();
    f.world.hold_runs(true);
    seven_queued(&f);
    let doc = as_the_work_of(&f, 7, seven_testing());
    let _reader = host_sends(&doc);
    let step = Then(Cell::new(0), |n| {
        if n == 1 {
            sluice(&f, &["withdraw", "7"]);
            host_sends_on(&failure("HTTP 503"));
        }
        true
    });
    let (code, out) = sluice_with(&f, &step, &["wait", "7", "--timeout", "30s", "--json"]);
    assert_eq!(code, sluice::WAITING, "{out}");
    assert!(step.0.get() > 1, "{out}");
    let held = &doc["branches"][0]["submissions"][0];
    assert_eq!(json(&out), *held);
    assert_eq!(held["state"], "testing");
}

// ---------------------------------------------------------------------------
// A repository with no sluice
// ---------------------------------------------------------------------------

/// A repository sluice was never set up in: `main` holds no policy, and no
/// branch has records.
fn never_set_up() -> Fakes {
    let f = Fakes::new();
    f.world.init("main", &[("README", "scratch")]);
    f
}

/// The overview a reader writes where the repository has no sluice: none
/// of its branches, and `"set_up": false`.
fn no_sluice_doc() -> serde_json::Value {
    let mut doc = seven_testing();
    doc["branches"] = serde_json::json!([]);
    doc["set_up"] = false.into();
    doc
}

/// A watch where sluice was never set up prints the overview saying so,
/// writes it as the reader's document, and ends at its first tick.
#[test]
fn a_watch_ends_where_sluice_was_never_set_up() {
    let f = never_set_up();
    let pause = Between {
        n: Cell::new(0),
        rounds: 5,
        between: &|_| {},
    };
    let (code, out) = sluice_with(&f, &pause, &["overview", "--json", "--watch"]);
    assert_eq!(code, 0, "{out}");
    assert_eq!(pause.n.get(), 0, "{out}");
    let lines: Vec<serde_json::Value> = out.lines().map(json).collect();
    assert_eq!(lines.len(), 1, "{out}");
    assert_eq!(lines[0]["schema"], "sluice/overview@1", "{out}");
    assert_eq!(lines[0]["branches"], serde_json::json!([]), "{out}");
    assert_eq!(lines[0]["set_up"], false, "{out}");
    assert_eq!(
        sent().map(|d| sluice::overview::untimed(&d)),
        Some(sluice::overview::untimed(&lines[0]))
    );
}

/// A repository set up with nothing submitted has sluice: its watch goes
/// on, and no document says otherwise.
#[test]
fn a_watch_goes_on_where_sluice_is_set_up_with_nothing_submitted() {
    let f = setup();
    let pause = Between {
        n: Cell::new(0),
        rounds: 4,
        between: &|_| {},
    };
    let (code, out) = sluice_with(&f, &pause, &["overview", "--json", "--watch"]);
    assert_eq!(code, sluice::STOPPED, "{out}");
    assert_eq!(pause.n.get(), 5, "{out}");
    let lines: Vec<serde_json::Value> = out.lines().map(json).collect();
    assert_eq!(lines.len(), 1, "{out}");
    assert_eq!(lines[0]["branches"], serde_json::json!([]), "{out}");
    assert!(lines[0].get("set_up").is_none(), "{out}");
}

/// A policy on a remote's tracking branch as last fetched, and on no
/// branch of the host's own, is sluice set up.
#[test]
fn a_watch_goes_on_where_the_policy_is_only_on_a_remotes_branch() {
    let f = never_set_up();
    let fetched = f
        .world
        .work(&f.world.tip("main"), &[(POLICY_PATH, Some(POLICY))]);
    f.world.set_tracking("origin/main", Some(&fetched));
    let pause = Between {
        n: Cell::new(0),
        rounds: 2,
        between: &|_| {},
    };
    let (code, out) = sluice_with(&f, &pause, &["overview", "--json", "--watch"]);
    assert_eq!(code, sluice::STOPPED, "{out}");
    let lines: Vec<serde_json::Value> = out.lines().map(json).collect();
    assert_eq!(lines.len(), 1, "{out}");
    assert!(lines[0].get("set_up").is_none(), "{out}");
    let own = f.world.tree(&f.world.tip("main"));
    assert!(!own.contains_key(POLICY_PATH));
}

/// Records are sluice there, whatever the branches hold: the watch
/// goes on.
#[test]
fn a_watch_goes_on_over_records_with_no_policy() {
    let f = one_queued();
    f.world.hand_commit(BRANCH, &[(POLICY_PATH, None)]);
    assert!(!f.world.holds_path(POLICY_PATH).unwrap());
    let pause = Between {
        n: Cell::new(0),
        rounds: 2,
        between: &|_| {},
    };
    let (code, out) = sluice_with(&f, &pause, &["overview", "--json", "--watch"]);
    assert_eq!(code, sluice::STOPPED, "{out}");
    let lines: Vec<serde_json::Value> = out.lines().map(json).collect();
    assert_eq!(lines.len(), 1, "{out}");
    assert_eq!(lines[0]["branches"][0]["branch"], BRANCH, "{out}");
    assert!(lines[0].get("set_up").is_none(), "{out}");
}

/// A check of the branches that fails is a read the reader could not
/// make: its words are the document, and the watch checks again at its
/// next tick, ending once it finds no policy.
#[test]
fn a_failed_check_of_the_branches_is_a_read_refused() {
    let f = never_set_up();
    f.world.fail_ref_list(Some(UNREADABLE));
    let written = RefCell::new(Vec::new());
    let between = |n: usize| {
        written.borrow_mut().push(sent().expect("a document"));
        if n == 1 {
            f.world.fail_ref_list(None);
        }
    };
    let pause = Between {
        n: Cell::new(0),
        rounds: 5,
        between: &between,
    };
    let (code, out) = sluice_with(&f, &pause, &["overview", "--json", "--watch"]);
    assert_eq!(code, 0, "{out}");
    assert_eq!(pause.n.get(), 1, "{out}");
    let lines: Vec<serde_json::Value> = out.lines().map(json).collect();
    assert_eq!(lines.len(), 2, "{out}");
    assert_failure(&lines[0], UNREADABLE);
    assert_eq!(written.into_inner(), [lines[0].clone()]);
    assert_eq!(lines[1]["set_up"], false, "{out}");
    assert_eq!(
        sent().map(|d| sluice::overview::untimed(&d)),
        Some(sluice::overview::untimed(&lines[1]))
    );
}

/// A follower ends on the reader's document saying the repository has no
/// sluice, reading nothing itself: every read here would fail.
#[test]
fn a_follower_ends_on_a_document_saying_the_repository_has_no_sluice() {
    let f = setup();
    let doc = seven_testing();
    let ended = no_sluice_doc();
    f.world.fail_state_list(Some(UNREADABLE));
    f.world.fail_ref_list(Some(UNREADABLE));
    let _reader = host_sends(&doc);
    let between = |n: usize| {
        if n == 1 {
            host_sends_on(&ended);
        }
    };
    let pause = Between {
        n: Cell::new(0),
        rounds: 5,
        between: &between,
    };
    let (code, out) = sluice_with(&f, &pause, &["overview", "--json", "--watch"]);
    assert_eq!(code, 0, "{out}");
    assert_eq!(pause.n.get(), 1, "{out}");
    let lines: Vec<serde_json::Value> = out.lines().map(json).collect();
    assert_eq!(lines, [doc, ended], "{out}");
}

/// Once sluice is set up, a watch that ended leaves nothing that ends the
/// next: it reads the queues again and goes on.
#[test]
fn a_watch_goes_on_once_sluice_is_set_up_after_one_ended() {
    let f = never_set_up();
    let once = Between {
        n: Cell::new(0),
        rounds: 5,
        between: &|_| {},
    };
    let (code, out) = sluice_with(&f, &once, &["overview", "--json", "--watch"]);
    assert_eq!(code, 0, "{out}");
    assert_eq!(sent().expect("a document")["set_up"], false);
    f.world.hand_commit("main", &[(POLICY_PATH, Some(POLICY))]);
    let pause = Between {
        n: Cell::new(0),
        rounds: 2,
        between: &|_| {},
    };
    let (code, out) = sluice_with(&f, &pause, &["overview", "--json", "--watch"]);
    assert_eq!(code, sluice::STOPPED, "{out}");
    let lines: Vec<serde_json::Value> = out.lines().map(json).collect();
    assert_eq!(lines.len(), 1, "{out}");
    assert!(lines[0].get("set_up").is_none(), "{out}");
    assert_eq!(
        sent().map(|d| sluice::overview::untimed(&d)),
        Some(sluice::overview::untimed(&lines[0]))
    );
}

/// A watch that starts during the first reading: `sluice host` holds the
/// repository again after a watch ended on `"set_up": false`, and sends no
/// document until its first reading ends; a watch that starts meanwhile
/// prints nothing until then, and does not end.
#[test]
fn a_watch_that_starts_during_the_first_reading_waits_for_it() {
    let f = setup();
    let doc = seven_testing();
    // No document yet: the first reading of this holding is under way.
    host_sends_on(&serde_json::Value::Null);
    let between = |n: usize| {
        if n == 2 {
            host_sends_on(&doc);
        }
    };
    let pause = Between {
        n: Cell::new(0),
        rounds: 3,
        between: &between,
    };
    let (code, out) = sluice_with(&f, &pause, &["overview", "--json", "--watch"]);
    assert_eq!(code, sluice::STOPPED, "{out}");
    let lines: Vec<serde_json::Value> = out.lines().map(json).collect();
    assert_eq!(lines, [doc], "{out}");
}

#[test]
fn amend_and_withdraw() {
    let f = setup();
    f.world.hold_runs(true);
    work(&f, "unit/a", "agent-a", &[("plugin/a", Some("a"))]);
    work(&f, "unit/b", "agent-b", &[("plugin/b", Some("b"))]);
    sluice(&f, &["submit", BRANCH, "--worktree", "unit/a", "--no-wait"]);
    sluice(&f, &["submit", BRANCH, "--worktree", "unit/b", "--no-wait"]);
    assert_eq!(
        sluice(&f, &["amend", "2", "--priority", "1"]),
        (0, "amended #2\n".into())
    );
    sluice(&f, &["step", BRANCH]);
    assert_eq!(
        sluice(&f, &["amend", "2", "--after", "1"]),
        (
            2,
            "refused: #2 is under test; its order is fixed: sluice status 2 follows it, \
             or sluice withdraw 2 takes it out\n"
                .into()
        )
    );
    assert_eq!(
        sluice(&f, &["withdraw", "1", "--as", "agent-b"]),
        (
            2,
            "refused: #1 is not agent-b's to withdraw: ask --as agent-a, its agent, \
             or --as operator\n"
                .into()
        )
    );
    assert_eq!(
        sluice(&f, &["withdraw", "1", "--as", "agent-a"]),
        (0, "withdrew #1\n".into())
    );
    // It left the queue by withdrawal, so asking again is no change; still
    // not another's to ask.
    assert_eq!(
        sluice(&f, &["withdraw", "1", "--as", "agent-a"]),
        (0, "#1 was already withdrawn\n".into())
    );
    assert_eq!(sluice(&f, &["withdraw", "1", "--as", "agent-b"]).0, 2);
    assert_eq!(
        sluice(&f, &["amend", "1", "--priority", "2"]),
        (
            2,
            "refused: #1 is withdrawn, past changing: sluice status 1\n".into()
        )
    );
    assert_eq!(
        sluice(&f, &["withdraw", "99"]),
        (
            2,
            "refused: no submission 99: sluice overview lists the queues\n".into()
        )
    );
    work(&f, "unit/c", "agent-c", &[("plugin/c", Some("c"))]);
    sluice(&f, &["submit", BRANCH, "--worktree", "unit/c", "--no-wait"]);
    assert_eq!(
        sluice(&f, &["amend", "3", "--after", "7"]).1,
        format!("refused: --after names no queued submission: #7; sluice status {BRANCH} lists the queue\n")
    );
}

fn json(out: &str) -> serde_json::Value {
    serde_json::from_str(out).unwrap_or_else(|e| panic!("{e}: {out}"))
}

/// `--json` on amend and withdraw: one document each, and a refusal is
/// the error document with the commands its text names.
#[test]
fn amend_and_withdraw_under_json() {
    let f = setup();
    f.world.hold_runs(true);
    work(&f, "unit/a", "agent-a", &[("plugin/a", Some("a"))]);
    work(&f, "unit/b", "agent-b", &[("plugin/b", Some("b"))]);
    sluice(&f, &["submit", BRANCH, "--worktree", "unit/a", "--no-wait"]);
    sluice(&f, &["submit", BRANCH, "--worktree", "unit/b", "--no-wait"]);
    let (code, out) = sluice(
        &f,
        &["amend", "2", "--priority", "3", "--after", "1", "--json"],
    );
    assert_eq!(code, 0);
    assert_eq!(
        json(&out),
        serde_json::json!({"id": 2, "after": [1], "priority": 3})
    );

    let (code, out) = sluice(
        &f,
        &["amend", "1", "--priority", "1", "--as", "agent-b", "--json"],
    );
    assert_eq!(code, 2);
    assert_eq!(
        json(&out),
        serde_json::json!({"error": {
            "kind": "refused",
            "message": "#1 is not agent-b's to change: ask --as agent-a, its agent, or --as operator",
            "next": ["sluice amend 1 --as agent-a", "sluice amend 1 --as operator"],
        }})
    );
    let (code, out) = sluice(&f, &["amend", "99", "--json"]);
    assert_eq!(code, 2);
    assert_eq!(
        json(&out)["error"]["next"],
        serde_json::json!(["sluice overview"])
    );

    sluice(&f, &["step", BRANCH]);
    let (code, out) = sluice(&f, &["amend", "1", "--priority", "1", "--json"]);
    assert_eq!(code, 2);
    assert_eq!(
        json(&out)["error"]["next"],
        serde_json::json!(["sluice status 1", "sluice withdraw 1"])
    );

    let (code, out) = sluice(&f, &["withdraw", "1", "--as", "agent-b", "--json"]);
    assert_eq!(code, 2);
    assert_eq!(
        json(&out)["error"]["next"],
        serde_json::json!([
            "sluice withdraw 1 --as agent-a",
            "sluice withdraw 1 --as operator"
        ])
    );
    let (code, out) = sluice(&f, &["withdraw", "1", "--as", "agent-a", "--json"]);
    assert_eq!(code, 0);
    assert_eq!(
        json(&out),
        serde_json::json!({"id": 1, "state": "withdrawn"})
    );
    let (code, out) = sluice(&f, &["withdraw", "1", "--as", "agent-a", "--json"]);
    assert_eq!(code, 0);
    assert_eq!(
        json(&out),
        serde_json::json!({"id": 1, "state": "withdrawn", "already": true})
    );
    // Once a round has moved it to the finished records, the same.
    sluice(&f, &["step", BRANCH]);
    let (code, out) = sluice(&f, &["withdraw", "1", "--as", "agent-a", "--json"]);
    assert_eq!(code, 0);
    assert_eq!(json(&out)["already"], true);
    let (code, out) = sluice(&f, &["withdraw", "1", "--as", "agent-b", "--json"]);
    assert_eq!(code, 2);
    assert_eq!(json(&out)["error"]["kind"], "refused");
    let (code, out) = sluice(&f, &["withdraw", "99", "--json"]);
    assert_eq!(code, 2);
    assert_eq!(
        json(&out)["error"]["message"],
        "no submission 99: sluice overview lists the queues"
    );
}

/// A landed submission left the queue by landing, so it is never
/// withdrawn, however often it is asked.
#[test]
fn a_landed_submission_is_not_withdrawn() {
    let f = setup();
    work(&f, "unit/a", "agent-a", &[("plugin/a", Some("a"))]);
    assert_eq!(
        sluice(&f, &["submit", BRANCH, "--worktree", "unit/a"]).0,
        LANDED
    );
    assert_eq!(
        sluice(&f, &["withdraw", "1"]),
        (
            2,
            "refused: #1 is landed, out of the queue already: sluice status 1\n".into()
        )
    );
    let (code, out) = sluice(&f, &["withdraw", "1", "--json"]);
    assert_eq!(code, 2);
    assert_eq!(
        json(&out),
        serde_json::json!({"error": {
            "kind": "refused",
            "message": "#1 is landed, out of the queue already: sluice status 1",
            "next": ["sluice status 1"],
        }})
    );
}

/// `sluice step --json`: the round's outcome as one document.
#[test]
fn step_under_json() {
    let f = setup();
    work(&f, "unit/a", "agent-a", &[("plugin/a", Some("a"))]);
    sluice(&f, &["submit", BRANCH, "--worktree", "unit/a", "--no-wait"]);
    let (code, out) = sluice(&f, &["step", BRANCH, "--json"]);
    assert_eq!(code, 0);
    assert_eq!(
        json(&out),
        serde_json::json!({
            "branch": BRANCH, "outcome": "stepped", "released": [], "previews_released": [],
            "releases": [],
        })
    );
    assert_eq!(
        sluice(&f, &["step", BRANCH]),
        (0, format!("{BRANCH}: stepped\n"))
    );
}

/// satisfies: `one-lead-advances-a-branch-at-a-time`: where host `a`,
/// accepted by `main` on `origin`, runs a branch's queue, a step on this
/// host says `elsewhere`, as its line and its document's `outcome`, and
/// nowhere `led`.
#[test]
fn step_on_a_host_that_does_not_run_the_queue_says_elsewhere() {
    let f = Fakes::new();
    f.world.init(
        "main",
        &[(
            POLICY_PATH,
            "[tests]\nrunner = \"fake\"\n\n[branches.main]\nrequire = []\n\
             trust = [\"box\"]\nremote = \"origin\"\n\
             \n[signers.box]\nssh = \"box ssh-ed25519 AAAA\"\n",
        )],
    );
    f.world.be_host("a");
    f.world.signs_as("box");
    pool_lead(&f).step("main").unwrap();
    f.world.be_host("b");
    let led = |out: &str| {
        out.split(|c: char| !c.is_alphanumeric())
            .any(|w| w == "led")
    };
    let (code, out) = sluice(&f, &["step", "main"]);
    assert_eq!(code, 0, "{out}");
    assert!(
        out.lines().any(|l| {
            l
            == "main: elsewhere: another host runs the branch's queue, and its lease has not passed"
        }),
        "{out}"
    );
    assert!(!led(&out), "{out}");
    let (code, out) = sluice(&f, &["step", "main", "--json"]);
    assert_eq!(code, 0, "{out}");
    assert_eq!(json(&out)["outcome"], "elsewhere", "{out}");
    assert!(!led(&out), "{out}");
}

// ---------------------------------------------------------------------------
// sluice run, a follower of the host process
// ---------------------------------------------------------------------------

/// `sluice run --rounds 1` exits 0 after one pass of the host process,
/// which forms the submission's combination, and the landing a later pass
/// makes is what a run prints.
#[test]
fn sluice_run_follows_the_host_process() {
    let f = one_queued();
    f.world.hold_runs(true);
    let (code, out) = sluice(&f, &["run", "--rounds", "1"]);
    assert_eq!(code, 0, "{out}");
    assert_eq!(state_of(&f, 1), "testing");
    assert_eq!(f.world.started().len(), 1, "one combination formed");
    f.world.complete_all();
    f.world.fail_next_release();
    let (code, out) = sluice(&f, &["run", "--rounds", "3"]);
    assert_eq!(code, 0, "{out}");
    assert_eq!(state_of(&f, 1), "landed");
    // What the host process's pass said, printed as the pass printed it.
    assert!(out.contains("could not release sluice/try/"), "{out}");
    assert_eq!(f.world.started().len(), 1, "no second combination");
}

/// `sluice run` started by hand says once on stderr that nothing needs it
/// and that `sluice daemon` keeps the host process running on a machine
/// that chooses to, and `sluice --help` names no `run`.
#[test]
fn sluice_run_says_nothing_needs_it() {
    let err = stderr_said(|| {
        let f = one_queued();
        let (code, out) = sluice(&f, &["run", "--rounds", "2"]);
        assert_eq!(code, 0, "{out}");
        let help = <Cli as clap::CommandFactory>::command()
            .render_long_help()
            .to_string();
        assert!(
            !help.lines().any(|l| l.trim_start().starts_with("run ")),
            "{help}"
        );
    });
    let said: Vec<&str> = err.lines().filter(|l| l.starts_with("sluice: ")).collect();
    assert_eq!(
        said,
        [
            "sluice: sluice starts its own host process; nothing needs `sluice run`, and \
             `sluice daemon` keeps it running on a machine that chooses to"
        ],
        "{err}"
    );
}

/// `sluice --help` names `daemon`, saying it keeps sluice's host process
/// running on a machine that chooses to and that nothing needs it, and
/// `sluice daemon --help` says nothing needs it.
#[test]
fn the_help_names_sluice_daemon() {
    let help = <Cli as clap::CommandFactory>::command()
        .render_long_help()
        .to_string();
    let line = help
        .lines()
        .find(|l| l.trim_start().starts_with("daemon "))
        .unwrap_or_else(|| panic!("no daemon: {help}"));
    assert!(line.contains("host process running"), "{line}");
    assert!(line.contains("on a machine that chooses to"), "{line}");
    assert!(line.contains("nothing needs it"), "{line}");
    let own = match Cli::try_parse_from(["sluice", "daemon", "--help"]) {
        Err(e) => e.to_string(),
        Ok(_) => panic!("--help parses to an error carrying the help"),
    };
    assert!(own.contains("nothing needs `sluice daemon`"), "{own}");
}

/// Submission `id`'s state, as its record says.
fn state_of(f: &Fakes, id: u64) -> serde_json::Value {
    let (_, out) = sluice(f, &["status", &id.to_string(), "--json"]);
    json(&out)["state"].clone()
}

/// The queue emptied while a run went on: the one submission withdrawn
/// while its combination's run goes on and nothing else queued, the host
/// process's next pass runs a round for the branch, which ends the run and
/// releases its checkout.
#[test]
fn a_driver_ends_a_withdrawn_submissions_run_with_nothing_queued() {
    let f = one_queued();
    f.world.hangs("plugin:test");
    f.world.hold_runs(true);
    let (code, out) = sluice(&f, &["step", BRANCH]);
    assert_eq!(code, 0, "{out}");
    assert_eq!(state_of(&f, 1), "testing");
    assert_eq!(f.world.live_runs(), 1);
    let place = f.world.made_places()[0].clone();
    let (code, out) = sluice(&f, &["withdraw", "1", "--as", "agent-a"]);
    assert_eq!(code, 0, "{out}");
    let (code, out) = sluice(&f, &["run", "--rounds", "1"]);
    assert_eq!(code, 0, "{out}");
    assert_eq!(f.world.live_runs(), 0, "the run goes on");
    assert_eq!(f.world.released_places(), [place]);
    assert!(f.world.live_places().is_empty());
    let (_, status) = sluice(&f, &["status", BRANCH, "--json"]);
    assert!(!status.contains("\"combination\""), "{status}");
}

/// Nothing under test and nothing queued: with every submission landed,
/// the host process's pass runs no round for the branch and reads no
/// revision of it: a round's read of the branch, refused, would be said
/// and fail the pass.
#[test]
fn a_driver_runs_no_round_for_a_branch_with_nothing_in_play() {
    let f = setup();
    work(&f, "unit/a", "agent-a", &[("plugin/a", Some("a"))]);
    let (code, out) = sluice(&f, &["submit", BRANCH, "--worktree", "unit/a"]);
    assert_eq!(code, LANDED, "{out}");
    f.world.refuse_reads(BRANCH, Some(UNREADABLE));
    let (code, out) = sluice(&f, &["run", "--rounds", "1"]);
    assert_eq!((code, out.as_str()), (0, ""));
    f.world.refuse_reads(BRANCH, None);
    work(&f, "unit/b", "agent-b", &[("plugin/b", Some("b"))]);
    sluice(&f, &["submit", BRANCH, "--worktree", "unit/b", "--no-wait"]);
    f.world.refuse_reads(BRANCH, Some(UNREADABLE));
    let (code, out) = sluice(&f, &["run", "--rounds", "1"]);
    assert_ne!(code, 0, "a round ran for the queued: {out}");
}

// ---------------------------------------------------------------------------
// sluice exec
// ---------------------------------------------------------------------------

/// A pause that runs `then` on its first call, and stops the wait when
/// `stop` says so.
struct Then<F: Fn(usize) -> bool>(Cell<usize>, F);

impl<F: Fn(usize) -> bool> Pause for Then<F> {
    fn pause(&self) -> bool {
        self.0.set(self.0.get() + 1);
        assert!(self.0.get() < 50, "waited too long");
        (self.1)(self.0.get())
    }
}

fn exec_with(f: &Fakes, reserved: usize, pause: &dyn Pause, args: &[&str]) -> (i32, String) {
    let cli =
        Cli::try_parse_from(["sluice", "exec"].into_iter().chain(args.iter().copied())).unwrap();
    let mut out = Vec::new();
    let host = support::FakeHost::new(f.world.clone(), reserved);
    let code = run(cli, f.seams(), &host, &(), &(), &f.clock, pause, &mut out).unwrap();
    (code, String::from_utf8(out).unwrap())
}

fn exec(f: &Fakes, args: &[&str]) -> (i32, String) {
    exec_with(f, 0, &Rounds(Cell::new(0)), args)
}

/// A `sluice exec` beside the test, on a thread of its own over the same
/// world and room: it stands at a pause until the test has it look again.
struct Beside {
    go: std::sync::mpsc::Sender<()>,
    paused: std::sync::mpsc::Receiver<()>,
    thread: std::thread::JoinHandle<(i32, String)>,
}

/// The pause of a [`Beside`]: it says that it pauses, and is stopped where
/// its test ends.
struct Stands {
    go: std::sync::mpsc::Receiver<()>,
    paused: std::sync::mpsc::Sender<()>,
}

impl Pause for Stands {
    fn pause(&self) -> bool {
        self.paused.send(()).is_ok() && self.go.recv().is_ok()
    }
}

impl Beside {
    /// `sluice exec <branch> --worktree <worktree>`, up to its first pause.
    fn exec(f: &Fakes, worktree: &str) -> Beside {
        // The room is made by the first command that asks for it.
        let bound = sluice_seams::Tests::bound(&f.tests).unwrap();
        let room = support::fake_room(bound, 0);
        let tops = support::TOPS.with(|t| t.borrow().clone());
        let world = f.world.clone();
        let args = [BRANCH, "--worktree", worktree].map(str::to_string);
        let (go, gone) = std::sync::mpsc::channel();
        let (pauses, paused) = std::sync::mpsc::channel();
        let thread = std::thread::spawn(move || {
            support::ROOM.with(|r| *r.borrow_mut() = Some(room));
            support::TOPS.with(|t| *t.borrow_mut() = tops);
            let stands = Stands {
                go: gone,
                paused: pauses,
            };
            let args: Vec<&str> = args.iter().map(String::as_str).collect();
            exec_with(&Fakes::of(world), 0, &stands, &args)
        });
        let beside = Beside { go, paused, thread };
        assert!(beside.paused.recv().is_ok(), "it ended before a pause");
        beside
    }

    /// It looks once more, up to its next pause: whether it still runs.
    fn looks(&self) -> bool {
        self.go.send(()).is_ok() && self.paused.recv().is_ok()
    }

    /// It looks until it ends: its exit and what it said.
    fn ends(self) -> (i32, String) {
        let looks = (0..50).take_while(|_| self.looks()).count();
        assert!(looks < 50, "waited too long");
        self.thread.join().expect("the exec beside")
    }
}

/// The arguments: a branch, and a command after `--`.
#[test]
fn exec_takes_a_branch_and_a_command() {
    assert!(Cli::try_parse_from(["sluice", "exec"]).is_err());
    let cli =
        Cli::try_parse_from(["sluice", "exec", BRANCH, "--", "moon", "run", ":test"]).unwrap();
    match cli.command {
        Some(sluice::Command::Exec {
            branch,
            command,
            worktree,
            json,
            release,
            carried,
        }) => {
            assert!(!release);
            assert!(carried.is_none(), "no command line carries a run");
            assert_eq!(branch, BRANCH);
            assert_eq!(command, ["moon", "run", ":test"]);
            assert_eq!(worktree, ".");
            assert!(!json);
        }
        other => panic!("{other:?}"),
    }
}

/// A place that is no worktree is refused, and nothing runs.
#[test]
fn exec_outside_a_worktree_is_refused() {
    let f = setup();
    let (code, out) = exec(&f, &[BRANCH, "--worktree", "nowhere"]);
    assert_eq!(code, CONFLICT);
    assert!(
        out.starts_with("refused: nowhere is not a worktree"),
        "{out}"
    );
    assert!(f.world.started().is_empty());
    let (code, out) = exec(&f, &["bolt/none", "--worktree", "nowhere"]);
    assert_eq!(code, CONFLICT, "{out}");
}

/// The checks the worktree's own changes affect since it left the branch
/// run in the worktree's adopted place, count against the bound only while
/// they run, and the exit is theirs.
#[test]
fn exec_runs_the_affected_checks_against_the_branch() {
    let f = setup();
    work(
        &f,
        "unit/a",
        "agent-a",
        &[("plugin/lib/plan.py", Some("p2"))],
    );
    let base = f.world.tip(BRANCH);
    let (code, out) = exec(&f, &[BRANCH, "--worktree", "unit/a"]);
    assert_eq!(code, LANDED, "{out}");
    let req = f.world.requests().pop().unwrap();
    assert_eq!(req.place.name, "session/unit/a");
    assert_eq!(req.since, Some(base.clone()));
    assert!(req.replay, "a check sluice passed is replayed");
    assert_eq!(f.world.observed().len(), 1, "only the affected check ran");
    assert_eq!(f.world.adopted_places(), ["session/unit/a"]);
    assert_eq!(
        sluice_seams::Tests::running(&f.tests).unwrap().sessions,
        0,
        "the run is no longer counted"
    );
    let lines: Vec<&str> = out.lines().collect();
    assert_eq!(
        lines[0],
        format!(
            "running the checks the worktree's own changes affect since {} on {BRANCH}",
            base.short()
        )
    );
    let n = lines.len();
    assert_eq!(lines[n - 2], "passed: 1 task");
    assert!(lines[n - 1].starts_with("recorded 1 result under its key for "));

    // A new edit the check fails on: no pass is recorded for these files,
    // so nothing is replayed, the check runs, and its fail is the exit.
    work(
        &f,
        "unit/a",
        "agent-a",
        &[("plugin/lib/plan.py", Some("p3"))],
    );
    f.world
        .fails_with("plugin:test", "plugin/lib/plan.py", "p3");
    let (code, out) = exec(&f, &[BRANCH, "--worktree", "unit/a"]);
    assert_eq!(code, FAILED, "{out}");
    assert!(out.contains("failed: plugin:test\n"), "{out}");
}

/// With the bound full, exec waits, and starts when a run ends.
#[test]
fn exec_waits_for_room() {
    let f = setup();
    f.world.host_limit(1);
    f.world.session_run("/w/other", true);
    work(
        &f,
        "unit/a",
        "agent-a",
        &[("plugin/lib/plan.py", Some("p2"))],
    );
    let world = f.world.clone();
    let pause = Then(Cell::new(0), move |n| {
        if n == 1 {
            assert!(world.started().is_empty(), "started into a full bound");
            world.kill_session("/w/other");
        }
        true
    });
    let (code, out) = exec_with(&f, 0, &pause, &[BRANCH, "--worktree", "unit/a"]);
    assert_eq!(code, LANDED, "{out}");
    assert!(out.contains("waiting: the host is full\n"), "{out}");
    assert_eq!(f.world.started().len(), 1);
}

/// exec-checks' "An agent waits on another repository's queue": on an
/// allocation of two even shares (`max = 2`), none reserved and no cost
/// declared, while two other repositories each have one combination's run
/// running, `sluice exec` says `waiting: the host is full` and starts once
/// one of them ends.
#[test]
fn exec_waits_on_another_repositorys_queue() {
    let f = setup();
    f.world.host_allocation(8, 16 << 30, 2);
    f.world.other_runs(2);
    work(
        &f,
        "unit/a",
        "agent-a",
        &[("plugin/lib/plan.py", Some("p2"))],
    );
    let world = f.world.clone();
    let pause = Then(Cell::new(0), move |n| {
        if n == 1 {
            assert!(world.started().is_empty(), "started into a full host");
            world.other_runs(1);
        }
        true
    });
    let (code, out) = exec_with(&f, 0, &pause, &[BRANCH, "--worktree", "unit/a"]);
    assert_eq!(code, LANDED, "{out}");
    assert!(out.contains("waiting: the host is full\n"), "{out}");
    assert_eq!(f.world.started().len(), 1, "{out}");
}

/// exec-checks' "Another repository's submission": while another
/// repository on the host has one combination's run running, the
/// overview's `room.queue` counts it, and no branch of this repository
/// shows it under test.
#[test]
fn overview_counts_another_repositorys_combination_in_the_room_alone() {
    let f = setup();
    f.world.host_allocation(12, 48 << 30, 3);
    f.world.other_runs(1);
    // This repository's own submission, queued and in no run.
    work(&f, "unit/a", "a", &[("plugin/a", Some("a"))]);
    let (code, out) = sluice(&f, &["submit", BRANCH, "--worktree", "unit/a", "--no-wait"]);
    assert_eq!(code, 0, "{out}");
    let (code, out) = sluice(&f, &["overview", "--json"]);
    assert_eq!(code, 0, "{out}");
    let doc = json(&out);
    assert_eq!(doc["room"]["queue"], 1, "{doc}");
    assert_eq!(doc["room"]["cores"]["queue"], 4, "{doc}");
    let branches = doc["branches"].as_array().unwrap();
    assert_eq!(branches.len(), 1, "{doc}");
    for b in branches {
        assert!(
            b["candidates"].as_array().is_none_or(|c| c.is_empty()),
            "{b}"
        );
        assert!(
            b["submissions"]
                .as_array()
                .is_none_or(|s| s.iter().all(|s| s["state"] != "testing")),
            "{b}"
        );
    }
}

/// An agent's check waiting while a combination's run waits too says
/// `a combination's run starts first` once the host has a free run, which
/// the combination's run takes; the agent's check starts in the next run
/// to come free.
#[test]
fn exec_waits_for_a_combinations_run() {
    let f = setup();
    f.world.host_limit(1);
    f.world.hold_runs(true);
    f.world.session_run("/w/other", true);
    work(
        &f,
        "unit/a",
        "agent-a",
        &[("plugin/lib/plan.py", Some("p2"))],
    );
    work(&f, "unit/q", "agent-q", &[("plugin/q", Some("q"))]);
    sluice(&f, &["submit", BRANCH, "--worktree", "unit/q", "--no-wait"]);
    // The round finds the host full: the combination's run waits.
    sluice(&f, &["step", BRANCH]);
    assert!(f.world.started().is_empty());
    let pause = Then(Cell::new(0), |n| {
        match n {
            1 => f.world.kill_session("/w/other"),
            2 => {
                // The combination's round asks for the free run, and takes it.
                sluice(&f, &["step", BRANCH]);
                assert_eq!(f.world.started().len(), 1, "the combination's run");
            }
            3 => {
                // Runs end from now, the agent's own among them.
                f.world.hold_runs(false);
                f.world.complete_all();
                sluice(&f, &["step", BRANCH]);
            }
            _ => {}
        }
        true
    });
    let (code, out) = exec_with(&f, 0, &pause, &[BRANCH, "--worktree", "unit/a"]);
    assert_eq!(code, LANDED, "{out}");
    assert!(out.contains("waiting: the host is full\n"), "{out}");
    assert!(
        out.contains("waiting: a combination's run starts first\n"),
        "{out}"
    );
    assert_eq!(
        f.world.started().len(),
        2,
        "the combination's, then the agent's"
    );
}

/// A session's check waits behind a combination: the overview's room names
/// the runs waiting by kind and whose turn the next contested run is, and
/// its host process; `sluice status` with no target says the same room.
#[test]
fn the_overview_names_the_runs_waiting_and_the_turn() {
    let f = one_queued();
    f.world.host_limit(1);
    f.world.hold_runs(true);
    sluice(&f, &["step", BRANCH]);
    assert_eq!(f.world.started().len(), 1, "the combination's run holds it");
    work(
        &f,
        "unit/a",
        "agent-a",
        &[("plugin/lib/plan.py", Some("p2"))],
    );
    let seen = RefCell::new(None);
    let said = RefCell::new(String::new());
    let pause = Then(Cell::new(0), |n| {
        match n {
            1 => {
                *seen.borrow_mut() = Some(overview_doc(&f, 0));
                *said.borrow_mut() = sluice(&f, &["status"]).1;
            }
            2 => {
                f.world.hold_runs(false);
                f.world.complete_all();
                sluice(&f, &["step", BRANCH]);
            }
            _ => {}
        }
        true
    });
    let (code, out) = exec_with(&f, 0, &pause, &[BRANCH, "--worktree", "unit/a"]);
    assert_eq!(code, LANDED, "{out}");
    let doc = seen.into_inner().expect("read while the check waited");
    assert_eq!(
        doc["room"]["waiting"],
        serde_json::json!({ "queue": 0, "sessions": 1 }),
        "{doc}"
    );
    assert_eq!(doc["room"]["turn"], "queue", "{doc}");
    assert_eq!(doc["host_process"]["pid"], std::process::id(), "{doc}");
    assert_eq!(doc["host_process"]["version"], fakes(), "{doc}");
    assert_eq!(doc["host_process"]["revision"], sluice::REVISION, "{doc}");
    assert_eq!(doc["host_process"]["build"], sluice::BUILD, "{doc}");
    let said = said.into_inner();
    let line = said
        .lines()
        .find(|l| l.starts_with("host: "))
        .unwrap_or_else(|| panic!("a host line: {said}"));
    assert!(line.ends_with(" · 1 queue · waiting: 1 agent"), "{line}");
}

/// A start the check seam refuses at the host's bound, another
/// repository's run having taken the last one after the count was read,
/// waits as one the count refused, says so once, and starts on the next
/// try, before another worktree's that came to wait at the refusal.
#[test]
fn exec_waits_on_a_start_refused_at_the_bound() {
    let f = setup();
    f.world.host_limit(1);
    f.world.hold_runs(true);
    for (worktree, agent) in [("unit/a", "agent-a"), ("unit/b", "agent-b")] {
        work(&f, worktree, agent, &[("plugin/lib/plan.py", Some(agent))]);
    }
    f.world.refuse_next_start();
    let other: RefCell<Option<Beside>> = RefCell::new(None);
    let places = || -> Vec<String> {
        let requests = f.world.requests();
        requests.into_iter().map(|r| r.place.name).collect()
    };
    let pause = Then(Cell::new(0), |n| {
        match n {
            1 => {
                assert!(f.world.started().is_empty(), "its start was refused");
                *other.borrow_mut() = Some(Beside::exec(&f, "unit/b"));
                assert!(f.world.started().is_empty(), "it goes behind");
            }
            2 => {
                assert!(other.borrow().as_ref().unwrap().looks());
                assert_eq!(f.world.started().len(), 1);
                assert_eq!(places().last().unwrap(), "session/unit/a");
                f.world.complete_all();
            }
            _ => {}
        }
        true
    });
    let (code, out) = exec_with(&f, 0, &pause, &[BRANCH, "--worktree", "unit/a"]);
    assert_eq!(code, LANDED, "{out}");
    assert_eq!(
        out.matches("waiting: the host is full\n").count(),
        1,
        "{out}"
    );
    f.world.hold_runs(false);
    let (code, out) = other.take().expect("the other's exec").ends();
    assert_eq!(code, LANDED, "{out}");
    assert_eq!(f.world.started().len(), 2);
    assert_eq!(places().last().unwrap(), "session/unit/b");
}

/// `room.in_line` of a document of `sluice <args>`, the worktree and the
/// branch of each run in it.
fn in_line(f: &Fakes, args: &[&str]) -> Vec<(String, String)> {
    let (code, out) = sluice(f, args);
    assert_eq!(code, 0, "{out}");
    let doc = json(&out);
    let runs = doc["room"]["in_line"].as_array().expect("a list").clone();
    runs.iter()
        .map(|run| {
            assert_eq!(run["repository"], "/fake/repo.git", "{run}");
            let of = |key: &str| run[key].as_str().unwrap().to_string();
            (of("worktree"), of("branch"))
        })
        .collect()
}

/// `sluice status` lists the runs that wait for room, the first to start
/// first, and `sluice status --json` and `sluice overview --json` give the
/// same: after a run of a worktree starts, its next stands behind another
/// worktree's.
#[test]
fn the_status_lists_the_line_in_its_order() {
    let f = setup();
    f.world.host_limit(1);
    f.world.session_run("/w/other", true);
    f.world.hold_runs(true);
    for (worktree, agent) in [("/w/a", "agent-a"), ("/w/b", "agent-b")] {
        work(&f, worktree, agent, &[("plugin/lib/plan.py", Some(agent))]);
    }
    let listed = || -> Vec<String> {
        let (_, text) = sluice(&f, &["status"]);
        let lines = text.lines().skip_while(|l| !l.starts_with("host: "));
        lines.skip(1).map(str::to_string).collect()
    };
    assert!(listed().is_empty(), "none waits");
    assert!(in_line(&f, &["status", "--json"]).is_empty());
    let [first, second, other] = ["/w/a", "/w/a", "/w/b"].map(|w| Beside::exec(&f, w));
    f.world.kill_session("/w/other");
    assert!(first.looks());
    assert_eq!(f.world.started().len(), 1);
    assert_eq!(
        listed(),
        [
            format!("waiting 1: /w/b → {BRANCH}"),
            format!("waiting 2: /w/a → {BRANCH}"),
        ]
    );
    let left = [("/w/b", BRANCH), ("/w/a", BRANCH)];
    let left = left.map(|(w, b)| (w.to_string(), b.to_string()));
    assert_eq!(in_line(&f, &["status", "--json"]), left);
    assert_eq!(in_line(&f, &["overview", "--json"]), left);
    f.world.hold_runs(false);
    f.world.complete_all();
    for exec in [first, other, second] {
        let (code, out) = exec.ends();
        assert_eq!(code, LANDED, "{out}");
    }
    assert!(listed().is_empty(), "none waits");
}

/// Two runs asked from two folders of one worktree are that worktree's in
/// the host's line: another worktree's run starts between them.
#[test]
fn execs_of_two_folders_of_a_worktree_count_as_one() {
    let f = setup();
    f.world.host_limit(1);
    f.world.session_run("/w/other", true);
    f.world.hold_runs(true);
    support::TOPS.with(|t| {
        for folder in ["/w/a/app", "/w/a/lib"] {
            t.borrow_mut().insert(folder.into(), "/w/a".into());
        }
    });
    let folders = ["/w/a/app", "/w/a/lib", "/w/b"];
    for folder in folders {
        work(&f, folder, folder, &[("plugin/lib/plan.py", Some(folder))]);
    }
    let [app, lib, other] = folders.map(|w| Beside::exec(&f, w));
    let waiting = in_line(&f, &["status", "--json"]);
    let worktrees: Vec<&str> = waiting.iter().map(|(w, _)| w.as_str()).collect();
    assert_eq!(worktrees, ["/w/a", "/w/a", "/w/b"]);
    let last = || f.world.requests().pop().unwrap().place.name;

    f.world.kill_session("/w/other");
    assert!(lib.looks() && other.looks());
    assert!(f.world.started().is_empty(), "the first asked is first");
    assert!(app.looks());
    // Everything but the line keeps the folder.
    assert_eq!(last(), "session//w/a/app");
    f.world.complete_all();
    assert_eq!(app.ends().0, LANDED);

    assert!(lib.looks());
    assert_eq!(f.world.started().len(), 1, "the other worktree is next");
    assert!(other.looks());
    assert_eq!(last(), "session//w/b");
    f.world.complete_all();
    assert_eq!(other.ends().0, LANDED);

    assert!(lib.looks());
    assert_eq!(last(), "session//w/a/lib");
    f.world.complete_all();
    assert_eq!(lib.ends().0, LANDED);
}

/// A session run never uses what the reserve keeps; stopped while waiting,
/// nothing ran and nothing is recorded.
#[test]
fn exec_never_takes_the_reserve() {
    let f = setup();
    f.world.host_limit(2);
    f.world.session_run("/w/other", true);
    work(
        &f,
        "unit/a",
        "agent-a",
        &[("plugin/lib/plan.py", Some("p2"))],
    );
    let pause = Then(Cell::new(0), |_| false);
    let (code, out) = exec_with(&f, 1, &pause, &[BRANCH, "--worktree", "unit/a"]);
    assert_eq!(code, sluice::STOPPED);
    assert!(
        out.ends_with("waiting: the host is full\nstopped: nothing ran\n"),
        "{out}"
    );
    assert!(f.world.started().is_empty());
    assert_eq!(f.world.results_log(), "");
    // Without the reserve, the room is taken.
    let (code, _) = exec(&f, &[BRANCH, "--worktree", "unit/a"]);
    assert_eq!(code, LANDED);
}

/// With the host full and an agent's check holding a run, a branch with a
/// submission queued and room in its window says so on its counts line, in
/// the overview, `sluice status` and the home view; once the check ends,
/// none of them does.
#[test]
fn the_counts_say_when_agents_checks_hold_the_queue_back() {
    let f = setup();
    f.world.host_limit(2);
    f.world.session_run("/w/agent", true);
    work(
        &f,
        "unit/touches",
        "crw-1-unit-1",
        &[("plugin/lib/plan.py", Some("touched"))],
    );
    work(
        &f,
        "unit/cards",
        "crw-1-unit-2",
        &[("tests/t_cards.py", Some("cards 2"))],
    );
    f.world.hold_runs(true);
    for w in ["unit/touches", "unit/cards"] {
        sluice(&f, &["submit", BRANCH, "--worktree", w, "--no-wait"]);
    }
    sluice(&f, &["run", "--rounds", "2"]);
    let clause = "testing 1 at once (up to 4) · held back by 1 agent's checks";

    let (_, text) = sluice(&f, &["overview"]);
    assert!(text.lines().next().unwrap().ends_with(clause), "{text}");
    let line = text
        .lines()
        .find(|l| l.starts_with("host: "))
        .unwrap_or_else(|| panic!("a host line: {text}"));
    assert_eq!(
        line,
        "host: 8 of 8 cores held, memory not declared · 1 queue · 1 agent · waiting: 1 combination"
    );
    let (_, text) = sluice(&f, &["status", BRANCH]);
    assert!(text.lines().next().unwrap().ends_with(clause), "{text}");
    let (_, text) = sluice(&f, &[]);
    assert!(
        text.contains(&format!("{BRANCH}: 2 in the queue · {clause}\n")),
        "{text}"
    );

    f.world.kill_session("/w/agent");
    for args in [&["overview"][..], &["status", BRANCH], &[]] {
        let (_, text) = sluice(&f, args);
        assert!(!text.contains("checks"), "{text}");
    }
}

/// exec-checks' "The overview names each branch that checks hold back":
/// with the host full, an agent's check holding a run and a submission of
/// `main` queued with room in its window, `main`'s entry of `branches[]`
/// gives `held_by_checks: 1` ("A branch held back"); with room for a run
/// of the even share beside the agent's check, no entry gives it ("A
/// branch with room").
#[test]
fn the_overview_names_each_branch_checks_hold_back() {
    let held_by_checks = |doc: &serde_json::Value| -> Vec<(String, serde_json::Value)> {
        doc["branches"]
            .as_array()
            .unwrap()
            .iter()
            .filter(|b| b.get("held_by_checks").is_some())
            .map(|b| {
                (
                    b["branch"].as_str().unwrap().to_string(),
                    b["held_by_checks"].clone(),
                )
            })
            .collect()
    };

    // A branch held back.
    let f = setup();
    f.world.host_limit(2);
    f.world.session_run("/w/agent", true);
    work(
        &f,
        "unit/touches",
        "crw-1-unit-1",
        &[("plugin/lib/plan.py", Some("touched"))],
    );
    work(
        &f,
        "unit/cards",
        "crw-1-unit-2",
        &[("tests/t_cards.py", Some("cards 2"))],
    );
    f.world.hold_runs(true);
    for w in ["unit/touches", "unit/cards"] {
        sluice(&f, &["submit", BRANCH, "--worktree", w, "--no-wait"]);
    }
    sluice(&f, &["run", "--rounds", "2"]);
    let (code, out) = sluice(&f, &["overview", "--json"]);
    assert_eq!(code, 0, "{out}");
    assert_eq!(
        held_by_checks(&json(&out)),
        vec![(BRANCH.to_string(), serde_json::json!(1))],
        "{out}"
    );

    // A branch with room: the agent's check holds one run of three, and
    // the submission queued has room in its window.
    let f = setup();
    f.world.host_limit(3);
    f.world.session_run("/w/agent", true);
    work(
        &f,
        "unit/touches",
        "crw-1-unit-1",
        &[("plugin/lib/plan.py", Some("touched"))],
    );
    sluice(
        &f,
        &["submit", BRANCH, "--worktree", "unit/touches", "--no-wait"],
    );
    let (code, out) = sluice(&f, &["overview", "--json"]);
    assert_eq!(code, 0, "{out}");
    let doc = json(&out);
    assert_eq!(doc["room"]["sessions"], 1, "{out}");
    assert!(held_by_checks(&doc).is_empty(), "{out}");
}

/// The overview's document, as a fake host with `reserved` reads it.
fn overview_doc(f: &Fakes, reserved: usize) -> serde_json::Value {
    let cli = Cli::try_parse_from(["sluice", "overview", "--json"]).unwrap();
    let mut out = Vec::new();
    let host = support::FakeHost::new(f.world.clone(), reserved);
    let pause = Rounds(Cell::new(0));
    run(cli, f.seams(), &host, &(), &(), &f.clock, &pause, &mut out).unwrap();
    serde_json::from_slice(&out).unwrap()
}

/// While an agent's check runs, its worktree's entry carries the tasks its
/// `sluice exec` keeps, and `room` counts it against the bound; keeping
/// them moves no branch's version. Once it ends the run is gone, and its
/// result lists its tasks and says it is reused.
#[test]
fn overview_shows_an_agents_check_and_the_hosts_room() {
    use sluice_seams::{TaskProgress, TaskState};
    let f = setup();
    f.world.host_limit(3);
    work(
        &f,
        "unit/a",
        "agent-a",
        &[("plugin/lib/plan.py", Some("p2"))],
    );
    let head = sluice_seams::Driver::session(&f.driver, "unit/a")
        .unwrap()
        .head;
    f.world.hold_runs(true);
    let task = |state| TaskProgress {
        target: "plugin:test".into(),
        state,
        started: None,
        ended: None,
        exit: None,
    };
    let seen = RefCell::new(None);
    let text = RefCell::new(String::new());
    let version = f.world.version(BRANCH);
    let pause = Then(Cell::new(0), |n| {
        match n {
            1 => f.world.says_tasks(&head, &[task(TaskState::Running)]),
            2 => {
                *seen.borrow_mut() = Some(overview_doc(&f, 1));
                *text.borrow_mut() = sluice(&f, &["overview"]).1;
                f.world.complete(&head);
            }
            _ => {}
        }
        true
    });
    let (code, out) = exec_with(&f, 0, &pause, &[BRANCH, "--worktree", "unit/a"]);
    assert_eq!(code, LANDED, "{out}");

    let during = seen.into_inner().expect("read while the check ran");
    let w = &during["sessions"][0];
    assert_eq!(w["worktree"], "unit/a");
    assert!(w["run"]["started"].is_string());
    assert!(w["run"].get("command").is_none());
    assert_eq!(w["run"]["tasks"][0]["target"], "plugin:test");
    assert_eq!(w["run"]["tasks"][0]["state"], "running");
    // Its counts of runs; its cores and memory are
    // `overview_room_gives_the_hosts_cores_and_memory`'s.
    let mut room = during["room"].clone();
    for key in ["cores", "memory"] {
        room.as_object_mut().unwrap().remove(key);
    }
    assert_eq!(
        room,
        serde_json::json!({
            "bound": 3, "queue": 0, "sessions": 1, "reserve": 1,
            "waiting": {"queue": 0, "sessions": 0}, "turn": "queue",
            "repositories": {}, "in_line": [],
        })
    );
    assert_eq!(
        f.world.version(BRANCH),
        version,
        "no branch's version moved"
    );
    let text = text.into_inner();
    assert!(
        text.contains(&format!("\nchecking unit/a → {BRANCH} 0/1 since ")),
        "{text}"
    );
    assert!(!text.contains("testing unit/a"), "{text}");

    let after = overview_doc(&f, 0);
    let w = &after["sessions"][0];
    assert!(w.get("run").is_none());
    assert_eq!(after["room"]["sessions"], 0);
    let last = &w["last_result"];
    assert_eq!(last["recorded"], true);
    assert_eq!(last["reused"], true);
    assert_eq!(last["tasks"][0]["target"], "plugin:test");
    assert_eq!(last["tasks"][0]["state"], "passed");
}

/// A run of a command names its command and lists no tasks; a session run
/// in another repository on the host counts only in `room`.
#[test]
fn overview_names_a_commands_check_and_counts_another_repositorys() {
    let f = setup();
    work(
        &f,
        "unit/a",
        "agent-a",
        &[("plugin/lib/plan.py", Some("p2"))],
    );
    f.world.session_run("/elsewhere/agent", true);
    f.world.hold_runs(true);
    let seen = RefCell::new(None);
    let pause = Then(Cell::new(0), |n| {
        if n == 1 {
            *seen.borrow_mut() = Some(overview_doc(&f, 0));
            f.world.complete_all();
        }
        true
    });
    exec_with(
        &f,
        0,
        &pause,
        &[BRANCH, "--worktree", "unit/a", "--", "make", "e2e"],
    );
    let during = seen.into_inner().unwrap();
    let sessions = during["sessions"].as_array().unwrap();
    assert_eq!(sessions.len(), 1, "{sessions:?}");
    assert_eq!(sessions[0]["run"]["command"], "make e2e");
    assert!(sessions[0]["run"].get("tasks").is_none());
    assert_eq!(during["room"]["sessions"], 2);
    // A command's result says nothing of what it is worth.
    let after = overview_doc(&f, 0);
    let last = &after["sessions"][0]["last_result"];
    assert_eq!(last["kind"], "command");
    assert!(last.get("reused").is_none() && last.get("tasks").is_none());
}

/// `a-replay-counts-only-through-a-trusted-pass-for-its-key`,
/// `a-session-run-is-recorded-only-when-its-worktree-holds-exactly-its-head`:
/// a check's passes are reused only when recorded under an executor the
/// gate trusts; one with uncommitted changes is not kept.
#[test]
fn a_finished_check_says_whether_it_is_reused() {
    let f = setup();
    work(
        &f,
        "unit/a",
        "agent-a",
        &[("plugin/lib/plan.py", Some("p2"))],
    );
    f.world.dirty("unit/a", &["scratch"]);
    exec(&f, &[BRANCH, "--worktree", "unit/a"]);
    let last = &overview_doc(&f, 0)["sessions"][0]["last_result"];
    assert_eq!(last["outcome"], "pass");
    assert_eq!(last["recorded"], false);
    assert_eq!(last["reused"], false);
    assert_eq!(last["tasks"].as_array().unwrap().len(), 1);

    // A gate that trusts only confined runs takes none of the session's.
    let f = Fakes::new();
    f.world.init(
        BRANCH,
        &[
            (
                ".config/sluice.toml",
                "[branches.\"bolt/*\"]\nrequire = [\"#gate\"]\ntrust = [\"confined\"]\n",
            ),
            ("plugin/lib/plan.py", "plan"),
        ],
    );
    f.world.task("plugin:test", "plugin/");
    work(
        &f,
        "unit/a",
        "agent-a",
        &[("plugin/lib/plan.py", Some("p2"))],
    );
    exec(&f, &[BRANCH, "--worktree", "unit/a"]);
    let last = &overview_doc(&f, 0)["sessions"][0]["last_result"];
    assert_eq!(last["recorded"], true);
    assert_eq!(last["reused"], false);
}

/// The watch prints again when a check starts and when one of its tasks
/// moves, and not when nothing of it does.
#[test]
fn overview_watch_prints_when_a_checks_task_moves() {
    use sluice_seams::{HostRun, TaskProgress, TaskState};
    let f = setup();
    work(
        &f,
        "unit/a",
        "agent-a",
        &[("plugin/lib/plan.py", Some("p2"))],
    );
    exec(&f, &[BRANCH, "--worktree", "unit/a"]);
    let running = [TaskProgress {
        target: "plugin:test".into(),
        state: TaskState::Running,
        started: None,
        ended: None,
        exit: None,
    }];
    let between = |n: usize| match n {
        1 => f.world.begin_host_run(HostRun {
            worktree: "unit/a".into(),
            branch: BRANCH.into(),
            started: "2026-10-20T09:00:00Z".into(),
            command: None,
            tasks: Vec::new(),
        }),
        2 | 3 => f.world.session_tasks("unit/a", &running),
        _ => {}
    };
    let pause = Between {
        n: Cell::new(0),
        rounds: 3,
        between: &between,
    };
    let cli = Cli::try_parse_from(["sluice", "overview", "--json", "--watch"]).unwrap();
    let mut out = Vec::new();
    let host = support::FakeHost::new(f.world.clone(), 0);
    run(cli, f.seams(), &host, &(), &(), &f.clock, &pause, &mut out).unwrap();
    let out = String::from_utf8(out).unwrap();
    let docs: Vec<serde_json::Value> = out
        .lines()
        .map(|l| serde_json::from_str(l).unwrap())
        .collect();
    assert_eq!(docs.len(), 3, "{out}");
    assert!(docs[0]["sessions"][0].get("run").is_none());
    assert!(docs[1]["sessions"][0]["run"].get("tasks").is_none());
    assert_eq!(
        docs[2]["sessions"][0]["run"]["tasks"][0]["state"],
        "running"
    );
}

/// A run past the branch's time limit is reported as timed out, and
/// recorded as neither a pass nor a fail.
#[test]
fn exec_past_its_time_limit_is_timed_out_and_unrecorded() {
    let f = Fakes::new();
    f.world.init(
        BRANCH,
        &[
            (
                ".config/sluice.toml",
                &format!("{POLICY}timeout = \"1m\"\n"),
            ),
            ("plugin/lib/plan.py", "plan"),
        ],
    );
    f.world.task("plugin:test", "plugin/");
    f.world.hangs("plugin:test");
    work(
        &f,
        "unit/a",
        "agent-a",
        &[("plugin/lib/plan.py", Some("p2"))],
    );
    let (code, out) = exec(&f, &[BRANCH, "--worktree", "unit/a"]);
    assert_eq!(code, FAILED);
    assert!(out.ends_with("timed out\n"), "{out}");
    assert_eq!(f.world.results_log(), "");
}

/// A command runs in the adopted place in place of the runner's checks,
/// with its words quoted for `sh -c`, its worktree equipped by the runner
/// the policy names; it gives its exit, and records nothing, clean worktree
/// or not.
#[test]
fn exec_runs_a_command_and_records_nothing() {
    let f = setup();
    work(
        &f,
        "unit/a",
        "agent-a",
        &[("plugin/lib/plan.py", Some("p2"))],
    );
    let (code, out) = exec(
        &f,
        &[BRANCH, "--worktree", "unit/a", "--", "moon", "run", "a b's"],
    );
    assert_eq!(code, LANDED, "{out}");
    assert_eq!(out, "running moon run 'a b'\\''s'\n");
    let req = f.world.requests().pop().unwrap();
    assert!(req.required.is_empty());
    assert_eq!(req.command.as_deref(), Some("moon run 'a b'\\''s'"));
    // `[tests]` is the policy's, which names no runner here.
    assert_eq!(req.tests.get("runner"), None);
    assert_eq!(req.tests.get("command"), None);
    assert_eq!(f.world.results_log(), "");
}

fn result_lines(f: &Fakes) -> Vec<sluice_core::records::ResultLine> {
    sluice_core::records::parse_lines(f.world.results_log().as_bytes()).unwrap()
}

/// `a-session-run-is-recorded-only-when-its-worktree-holds-exactly-its-head`:
/// a clean worktree's run of the checks writes one record per check it
/// ran, with its executor and host, on its head from its worktree; a dirty
/// worktree's run writes none and says so.
#[test]
fn exec_records_a_clean_run_and_not_a_dirty_one() {
    let f = setup();
    work(
        &f,
        "unit/a",
        "agent-a",
        &[
            ("plugin/lib/plan.py", Some("p2")),
            ("tests/t_cards.py", Some("c2")),
        ],
    );
    let head = sluice_seams::Driver::session(&f.driver, "unit/a")
        .unwrap()
        .head;
    let (code, out) = exec(&f, &[BRANCH, "--worktree", "unit/a"]);
    assert_eq!(code, LANDED, "{out}");
    assert!(
        out.contains(&format!(
            "recorded 2 results under their keys for {}\n",
            head.short()
        )),
        "{out}"
    );
    let lines = result_lines(&f);
    assert_eq!(lines.len(), 2);
    for l in &lines {
        assert_eq!(l.kind, sluice_core::records::ResultKind::Ran);
        assert_eq!(l.combination, head);
        assert_eq!(l.branch, BRANCH);
        assert_eq!(l.worktree.as_deref(), Some("unit/a"));
        assert_eq!(l.host.as_deref(), Some("fake-host"));
        let e = l.executor.as_ref().unwrap();
        assert_eq!((e.kind.as_str(), e.confined), ("open", false));
    }

    // An edit not committed is the worktree's own, read beyond its head,
    // and its run records nothing.
    f.world.dirty("unit/a", &["notes.txt"]);
    let (code, out) = exec(&f, &[BRANCH, "--worktree", "unit/a"]);
    assert_eq!(code, LANDED, "{out}");
    assert_eq!(f.world.requests().pop().unwrap().beyond, ["notes.txt"]);
    assert!(
        out.contains("not recorded: worktree is not clean\n"),
        "{out}"
    );
    assert_eq!(result_lines(&f).len(), 2);
}

/// `--json`: one document on stdout, in `sluice status --json`'s field
/// names, with each check's key, outcome and whether it was recorded; the
/// human output goes to stderr.
#[test]
fn exec_json_is_one_document() {
    let f = setup();
    work(
        &f,
        "unit/a",
        "agent-a",
        &[("plugin/lib/plan.py", Some("p2"))],
    );
    let (code, out) = exec(&f, &[BRANCH, "--worktree", "unit/a", "--json"]);
    assert_eq!(code, LANDED);
    let doc: serde_json::Value =
        serde_json::from_str(&out).unwrap_or_else(|e| panic!("{e}: {out}"));
    assert_eq!(out.lines().count(), 1, "{out}");
    assert_eq!(doc["branch"], BRANCH);
    assert_eq!(doc["exit"], 0);
    assert_eq!(doc["timed_out"], false);
    assert_eq!(doc["ports"], serde_json::json!({}));
    let tasks = doc["tasks"].as_array().unwrap();
    assert_eq!(tasks.len(), 1);
    assert_eq!(tasks[0]["task"], "plugin:test");
    assert_eq!(tasks[0]["outcome"], "pass");
    assert_eq!(tasks[0]["recorded"], true);
    assert!(tasks[0]["hash"].is_string());

    f.world.dirty("unit/a", &["notes.txt"]);
    let (_, out) = exec(&f, &[BRANCH, "--worktree", "unit/a", "--json"]);
    let doc: serde_json::Value = serde_json::from_str(&out).unwrap();
    assert_eq!(doc["tasks"][0]["recorded"], false);
}

/// Starts `branch` with `files` under `policy`, and beside a pool of its on
/// GitHub the two workflows as sluice writes them for it.
fn init_pooled(f: &Fakes, branch: &str, policy: &str, files: &[(&str, &str)]) {
    use sluice::profiles::github::workflows::{pool_of, Pool, DIR};
    let pool = pool_of(policy).unwrap();
    let written: Vec<(String, String)> = match pool {
        Pool::Named { .. } => pool
            .files()
            .into_iter()
            .map(|(name, text)| (format!("{DIR}/{name}"), text))
            .collect(),
        Pool::Unnamed { .. } => Vec::new(),
    };
    let mut all = vec![(POLICY_PATH, policy)];
    all.extend_from_slice(files);
    all.extend(written.iter().map(|(p, t)| (p.as_str(), t.as_str())));
    f.world.init(branch, &all);
}

/// The fakes with a pool `github` and `bolt/*` requiring `require`, its
/// `[runs_on]` keeping `cli:dist-*` to the pool; `cli:lint`, tagged
/// `check-static`, and `cli:dist-x86_64-linux` each read `cli/`.
fn placed(require: &str) -> Fakes {
    let f = Fakes::new();
    let policy = format!(
        "[signers.forge]\ngithub = {{ workflow = \".github/workflows/sluice.yml\", \
         ref = \"refs/heads/main\" }}\n\n[systems]\nlinux-x64 = {{ os = \"linux\", arch = \"x86_64\" }}\n\n\
         [pools.github]\ngithub = {{ workflow = \".github/workflows/sluice.yml\" }}\n\
         signer = \"forge\"\nrunners = {{ linux-x64 = \"ubuntu-24.04\" }}\n\n\
         [branches.\"bolt/*\"]\nrequire = {require}\n\n[runs_on]\n\"cli:dist-*\" = [\"github\"]\n"
    );
    init_pooled(&f, BRANCH, &policy, &[("cli/main.rs", "1")]);
    f.world.tagged_task("cli:lint", "cli/", "check-static");
    f.world.untagged_task("cli:dist-x86_64-linux", "cli/");
    f
}

/// exec-checks' "A release build kept off the host", "The document for
/// scripts" and "Every check left out"
/// (`a-policy-lists-where-a-check-may-run@840893b4924b`): `sluice exec`
/// leaves out the required checks the policy keeps to pools, saying so
/// before its checks run, runs the rest, and gives each left out in
/// `--json`; with every check left out, it runs none and exits 0.
#[test]
fn exec_leaves_out_the_checks_kept_to_pools() {
    // A release build kept off the host.
    let f = placed("[\"#check-static\", \"cli:dist-x86_64-linux\"]");
    work(&f, "unit/a", "agent-a", &[("cli/main.rs", Some("2"))]);
    let (code, out) = exec(&f, &[BRANCH, "--worktree", "unit/a"]);
    assert_eq!(code, LANDED, "{out}");
    let lines: Vec<&str> = out.lines().collect();
    assert_eq!(
        lines[0], "left out: cli:dist-x86_64-linux runs only in github",
        "{out}"
    );
    assert!(lines[1].starts_with("running the checks"), "{out}");
    let req = f.world.requests().pop().unwrap();
    assert_eq!(req.required, ["#check-static"]);
    let ran: Vec<String> = f.world.observed().into_iter().map(|(t, _, _)| t).collect();
    assert_eq!(ran, ["cli:lint"], "no task of the archive ran");

    // The document for scripts.
    let f = placed("[\"#check-static\", \"cli:dist-x86_64-linux\"]");
    work(&f, "unit/a", "agent-a", &[("cli/main.rs", Some("2"))]);
    let (code, out) = exec(&f, &[BRANCH, "--worktree", "unit/a", "--json"]);
    assert_eq!(code, LANDED, "{out}");
    let doc: serde_json::Value =
        serde_json::from_str(&out).unwrap_or_else(|e| panic!("{e}: {out}"));
    assert_eq!(
        doc["left_out"],
        serde_json::json!([{"check": "cli:dist-x86_64-linux", "places": ["github"]}])
    );

    // Every check left out.
    let f = placed("[\"cli:dist-x86_64-linux\"]");
    work(&f, "unit/a", "agent-a", &[("cli/main.rs", Some("2"))]);
    let (code, out) = exec(&f, &[BRANCH, "--worktree", "unit/a"]);
    assert_eq!(code, LANDED, "{out}");
    assert!(
        out.starts_with("left out: cli:dist-x86_64-linux runs only in github\n"),
        "{out}"
    );
    assert!(f.world.requests().is_empty(), "no check ran");
    assert!(f.world.observed().is_empty());
    let (code, out) = exec(&f, &[BRANCH, "--worktree", "unit/a", "--json"]);
    assert_eq!(code, LANDED, "{out}");
    let doc: serde_json::Value =
        serde_json::from_str(&out).unwrap_or_else(|e| panic!("{e}: {out}"));
    assert_eq!(doc["exit"], 0);
    assert_eq!(doc["left_out"][0]["check"], "cli:dist-x86_64-linux");
}

/// The fakes on a macOS host, `branch` on its remote requiring `require`
/// and trusting the signers `trust`, with `[pools.studio]` the hosts that
/// sign as `studio` and `[runs_on]` keeping `a:test` to them. `a:test`
/// reads `a/`.
fn studio(branch: &str, require: &str, trust: &str) -> Fakes {
    let f = Fakes::new();
    let policy = format!(
        "[tests]\nrunner = \"fake\"\n\n\
         [systems]\nmacos-arm64 = {{ os = \"macos\", arch = \"aarch64\" }}\n\n\
         [signers.sessions]\nssh = \"deneb ssh-ed25519 AAAA\"\n\n\
         [signers.studio]\nssh = \"studio ssh-ed25519 BBBB\"\n\n\
         [pools.studio]\nhosts = {{}}\nsigner = \"studio\"\n\n\
         [branches.\"{branch}\"]\nrequire = {require}\nsystems = [\"macos-arm64\"]\n\
         remote = \"origin\"\ntrust = {trust}\n\n[runs_on]\n\"a:test\" = [\"studio\"]\n"
    );
    f.world.init(
        branch,
        &[(".config/sluice.toml", policy.as_str()), ("a/lib", "1")],
    );
    f.world.platform("macos", "aarch64");
    f.world.untagged_task("a:test", "a/");
    f
}

/// exec-checks' "A check kept to a pool of hosts"
/// (`a-policy-lists-where-a-check-may-run@840893b4924b`): `sluice exec` on a
/// host that signs as another signer says the check runs only in the pool
/// and runs no task of it, and on a machine of the pool runs it.
#[test]
fn exec_leaves_out_a_check_kept_to_a_pool_of_other_hosts() {
    let exec_as = |signer: &str| {
        let f = studio(BRANCH, "[\"a:test\"]", "[\"sessions\", \"studio\"]");
        f.world.signs_as(signer);
        work(&f, "unit/a", "agent-a", &[("a/lib", Some("2"))]);
        let host = support::FakeHost {
            peer: sluice_core::Peer {
                signer: Some(signer.into()),
                ..sluice_core::Peer::default()
            },
            ..support::FakeHost::new(f.world.clone(), 0)
        };
        let cli = Cli::try_parse_from(["sluice", "exec", BRANCH, "--worktree", "unit/a"]).unwrap();
        let mut out = Vec::new();
        let pause = Rounds(Cell::new(0));
        let code = run(cli, f.seams(), &host, &(), &(), &f.clock, &pause, &mut out).unwrap();
        let ran: Vec<String> = f.world.observed().into_iter().map(|(t, _, _)| t).collect();
        (code, String::from_utf8(out).unwrap(), ran)
    };
    let (code, out, ran) = exec_as("sessions");
    assert_eq!(code, LANDED, "{out}");
    assert!(
        out.starts_with("left out: a:test runs only in studio\n"),
        "{out}"
    );
    assert!(ran.is_empty(), "{ran:?}");

    let (code, out, ran) = exec_as("studio");
    assert_eq!(code, LANDED, "{out}");
    assert!(!out.contains("left out"), "{out}");
    assert_eq!(ran, ["a:test"]);
}

/// codebuild-pool's "sluice pool check names a pool of hosts": the pool is
/// named by its signer, with whether the branch trusts it, and the check
/// fails only where the branch requires one kept to pools of hosts it does
/// not trust. No service is asked: the fakes' host reaches none.
#[test]
fn pool_check_names_a_pool_of_hosts() {
    let check = |require: &str, trust: &str| {
        let f = studio("main", require, trust);
        sluice(&f, &["pool", "check", "main"])
    };
    let is = "[pools.studio] is the hosts that sign as studio, which claim runs themselves";

    // A pool the branch trusts.
    let (code, said) = check("[\"a:test\"]", "[\"sessions\", \"studio\"]");
    assert_eq!(code, 0, "{said}");
    assert!(
        said.contains(&format!("ok      {is}; main's trust lists studio")),
        "{said}"
    );

    // A check kept to a pool the branch does not trust.
    let (code, said) = check("[\"a:test\"]", "[\"sessions\"]");
    assert_eq!(code, FAILED, "{said}");
    assert!(
        said.contains(
            "failed  a:test runs only in [pools.studio], and main's trust does not list studio, \
             so no pass of it counts"
        ),
        "{said}"
    );

    // A pool only another branch uses.
    let (code, said) = check("[\"b:test\"]", "[\"sessions\"]");
    assert_eq!(code, 0, "{said}");
    assert!(
        said.contains(&format!("note    {is}; main's trust does not list studio")),
        "{said}"
    );
}

/// The fakes on a macOS host, `bolt/*` requiring `#check-static` on
/// `macos-arm64`, its `systems`, and `cli:dist-x86_64-linux` as `keep`
/// says, a table the policy ends in, with a pool `forge` that has a runner
/// for each system. `cli:lint`, tagged `check-static`, and
/// `cli:dist-x86_64-linux` each read `cli/`, and the archive fails
/// wherever it runs here, as weir's `dist.sh` refuses a host of another
/// system.
fn kept(keep: &str) -> Fakes {
    let f = Fakes::new();
    let policy = format!(
        "[signers.forge]\ngithub = {{ workflow = \".github/workflows/sluice.yml\", \
         ref = \"refs/heads/main\" }}\n\n[systems]\n\
         macos-arm64 = {{ os = \"macos\", arch = \"aarch64\" }}\n\
         linux-x64 = {{ os = \"linux\", arch = \"x86_64\" }}\n\n\
         [pools.forge]\ngithub = {{ workflow = \".github/workflows/sluice.yml\" }}\n\
         signer = \"forge\"\n\
         runners = {{ macos-arm64 = \"macos-15\", linux-x64 = \"ubuntu-24.04\" }}\n\n\
         [branches.\"bolt/*\"]\nrequire = [\"#check-static\", \"cli:dist-x86_64-linux\"]\n\
         systems = [\"macos-arm64\"]\n\n{keep}"
    );
    init_pooled(&f, BRANCH, &policy, &[("cli/main.rs", "1")]);
    f.world.platform("macos", "aarch64");
    f.world.tagged_task("cli:lint", "cli/", "check-static");
    f.world.untagged_task("cli:dist-x86_64-linux", "cli/");
    f.world.fails_when("cli:dist-x86_64-linux", |_| true);
    f
}

/// What `sluice exec` of a worktree whose change affects both checks says
/// and does on [`kept`]'s host under `keep`: `cli:dist-x86_64-linux` is
/// left out, named by `named`, and given in `--json` as `doc`; neither run
/// nor recorded, and the run exits by `cli:lint` alone, passed or failed.
fn left_out_by(keep: &str, named: &str, doc: serde_json::Value) {
    let f = kept(keep);
    work(&f, "unit/a", "agent-a", &[("cli/main.rs", Some("2"))]);
    let (code, out) = exec(&f, &[BRANCH, "--worktree", "unit/a"]);
    assert_eq!(code, LANDED, "{out}");
    let lines: Vec<&str> = out.lines().collect();
    assert_eq!(lines[0], named, "{out}");
    assert!(lines[1].starts_with("running the checks"), "{out}");
    assert_eq!(
        f.world.requests().pop().unwrap().required,
        ["#check-static"]
    );
    let ran: Vec<String> = f.world.observed().into_iter().map(|(t, _, _)| t).collect();
    assert_eq!(ran, ["cli:lint"], "no task of the archive ran");
    let recorded: Vec<String> = result_lines(&f).into_iter().map(|l| l.task).collect();
    assert_eq!(recorded, ["cli:lint"], "nothing recorded for the archive");

    let f = kept(keep);
    work(&f, "unit/a", "agent-a", &[("cli/main.rs", Some("2"))]);
    let (code, out) = exec(&f, &[BRANCH, "--worktree", "unit/a", "--json"]);
    assert_eq!(code, LANDED, "{out}");
    let json: serde_json::Value =
        serde_json::from_str(&out).unwrap_or_else(|e| panic!("{e}: {out}"));
    assert_eq!(json["left_out"], serde_json::json!([doc]));

    // The held check's fail is the run's.
    let f = kept(keep);
    f.world.fails_when("cli:lint", |_| true);
    work(&f, "unit/a", "agent-a", &[("cli/main.rs", Some("2"))]);
    let (code, out) = exec(&f, &[BRANCH, "--worktree", "unit/a"]);
    assert_eq!(code, FAILED, "{out}");
    assert!(out.starts_with(&format!("{named}\n")), "{out}");
    let ran: Vec<String> = f.world.observed().into_iter().map(|(t, _, _)| t).collect();
    assert_eq!(ran, ["cli:lint"], "{out}");
}

/// `a-branchs-gate-is-its-policys@644db2454dbc`, exec-checks' "A check
/// kept to another system": a worktree's run on a macOS host leaves out
/// `cli:dist-x86_64-linux`, which the gate requires on `linux-x64` alone
/// by `systems_for` and no `[runs_on]` names, as weir's and flume's main
/// keep their Linux archives and site: it says so with the system it runs
/// on, runs and records nothing of it, and exits by the checks it held.
#[test]
fn exec_leaves_out_a_check_its_gate_requires_only_on_another_system() {
    left_out_by(
        "[branches.\"bolt/*\".systems_for]\n\"cli:dist-x86_64-linux\" = [\"linux-x64\"]\n",
        "left out: cli:dist-x86_64-linux runs only on linux-x64",
        serde_json::json!({"check": "cli:dist-x86_64-linux", "systems": ["linux-x64"]}),
    );

    // Every check left out: none runs, and the run exits 0.
    let f = kept(
        "[branches.\"bolt/*\".systems_for]\n\"cli:dist-x86_64-linux\" = [\"linux-x64\"]\n\
         \"#check-static\" = [\"linux-x64\"]\n",
    );
    work(&f, "unit/a", "agent-a", &[("cli/main.rs", Some("2"))]);
    let (code, out) = exec(&f, &[BRANCH, "--worktree", "unit/a"]);
    assert_eq!(code, LANDED, "{out}");
    assert_eq!(
        out.lines().collect::<Vec<_>>(),
        [
            "left out: #check-static runs only on linux-x64",
            "left out: cli:dist-x86_64-linux runs only on linux-x64",
            "ran nothing: every required check runs only on another system",
        ],
        "{out}"
    );
    assert!(f.world.requests().is_empty(), "no check ran");
    assert_eq!(f.world.results_log(), "");
}

/// exec-checks' "A release build kept off the host" on the same host: a
/// check `[runs_on]` sends to the pool, as flume's `site:release =
/// ["forge"]`, reads as one its gate requires on another system, named
/// with its pool.
#[test]
fn exec_leaves_out_a_check_kept_to_a_pool_as_one_kept_to_another_system() {
    left_out_by(
        "[runs_on]\n\"cli:dist-x86_64-linux\" = [\"forge\"]\n",
        "left out: cli:dist-x86_64-linux runs only in forge",
        serde_json::json!({"check": "cli:dist-x86_64-linux", "places": ["forge"]}),
    );
}

/// exec-checks' "A check on the host's system": a check the gate requires
/// on systems that hold the host's own is held and run as before, its fail
/// the run's.
#[test]
fn exec_runs_a_check_its_gate_requires_on_the_hosts_system() {
    for keep in [
        "[branches.\"bolt/*\".systems_for]\n\
         \"cli:dist-x86_64-linux\" = [\"linux-x64\", \"macos-arm64\"]\n",
        "[branches.\"bolt/*\".systems_for]\n\"cli:dist-x86_64-linux\" = [\"macos-arm64\"]\n",
    ] {
        let f = kept(keep);
        work(&f, "unit/a", "agent-a", &[("cli/main.rs", Some("2"))]);
        let (code, out) = exec(&f, &[BRANCH, "--worktree", "unit/a", "--json"]);
        let json: serde_json::Value =
            serde_json::from_str(&out).unwrap_or_else(|e| panic!("{e}: {out}"));
        assert_eq!(
            code, FAILED,
            "{keep}: the archive's fail is the run's: {out}"
        );
        assert_eq!(json["left_out"], serde_json::json!([]), "{keep}");
        assert_eq!(
            f.world.requests().pop().unwrap().required,
            ["#check-static", "cli:dist-x86_64-linux"],
            "{keep}"
        );
        let mut ran: Vec<String> = f.world.observed().into_iter().map(|(t, _, _)| t).collect();
        ran.sort();
        assert_eq!(ran, ["cli:dist-x86_64-linux", "cli:lint"], "{keep}");
    }
}

/// A worktree's own changes are read from where its head left the branch,
/// so what the branch landed since is none of its own, and the run opens
/// saying where the branch is now; a worktree that holds nothing of its
/// own runs no check, and exits 0.
#[test]
fn exec_reads_only_the_worktrees_own_changes() {
    let f = setup();
    work(
        &f,
        "unit/a",
        "agent-a",
        &[("plugin/lib/plan.py", Some("p2"))],
    );
    let since = f.world.tip(BRANCH);
    let now = f
        .world
        .hand_commit(BRANCH, &[("tests/t_cards.py", Some("c2"))]);
    let (code, out) = exec(&f, &[BRANCH, "--worktree", "unit/a"]);
    assert_eq!(code, LANDED, "{out}");
    assert_eq!(
        out.lines().next(),
        Some(
            format!(
                "running the checks the worktree's own changes affect since {} on {BRANCH}, \
                 now at {}",
                since.short(),
                now.short()
            )
            .as_str()
        ),
        "{out}"
    );
    assert_eq!(f.world.observed().len(), 1, "its own change's check: {out}");

    let ran = f.world.observed().len();
    work(&f, "unit/b", "agent-b", &[]);
    let (code, out) = exec(&f, &[BRANCH, "--worktree", "unit/b"]);
    assert_eq!(code, LANDED, "{out}");
    assert_eq!(f.world.observed().len(), ran, "no check ran: {out}");
}

/// check-costs' "A build's figures" and "A replay": `sluice status <n>
/// --json` gives a check that ran the CPU time and peak memory its
/// processes measured, in bytes, beside its time, and a check answered from
/// an earlier pass neither.
#[test]
fn status_gives_each_checks_cpu_time_and_peak_memory() {
    let f = setup();
    f.world.takes("plugin:test", 60_000, 1);
    f.world.measures(
        "plugin:test",
        sluice_seams::CheckFigures {
            cpu_ms: Some(240_000),
            peak_memory: Some(3 << 30),
            ..Default::default()
        },
    );
    work(
        &f,
        "unit/a",
        "agent-a",
        &[("plugin/lib/plan.py", Some("a"))],
    );
    let (code, out) = sluice(&f, &["submit", BRANCH, "--worktree", "unit/a"]);
    assert_eq!(code, LANDED, "{out}");
    let row = |id: &str, task: &str| {
        let (_, out) = sluice(&f, &["status", id, "--json"]);
        let doc = json(&out);
        doc["checks"]
            .as_array()
            .and_then(|rows| rows.iter().find(|r| r["task"] == task))
            .unwrap_or_else(|| panic!("{task}'s row: {doc}"))
            .clone()
    };
    let built = row("1", "plugin:test");
    assert_eq!(built["cpu_ms"], 240_000, "{built}");
    assert_eq!(built["peak_memory"], 3_u64 << 30, "{built}");
    assert_eq!(built["took_ms"], 60_000, "{built}");
    assert!(built.get("unmeasured").is_none(), "{built}");

    // #3 takes plugin:test's files back to what #1 passed: its pass is
    // replayed.
    for (worktree, agent, plan) in [("unit/b", "agent-b", "b"), ("unit/c", "agent-c", "a")] {
        work(&f, worktree, agent, &[("plugin/lib/plan.py", Some(plan))]);
        let (code, out) = sluice(&f, &["submit", BRANCH, "--worktree", worktree]);
        assert_eq!(code, LANDED, "{out}");
    }
    let replayed = row("3", "plugin:test");
    assert_eq!(replayed["replayed"], true, "{replayed}");
    assert!(replayed.get("cpu_ms").is_none(), "{replayed}");
    assert!(replayed.get("peak_memory").is_none(), "{replayed}");
}

/// check-costs' "A macOS host": where a run's host hid its processes'
/// environments, `sluice status <n> --json` gives each check's row no
/// `cpu_ms` or `peak_memory`, the reason it has none, and the run's own
/// figures as `run_cpu_ms` and `run_peak_memory`.
#[test]
fn status_gives_the_reason_a_check_has_no_figures() {
    let f = setup();
    let hidden = "this host hides other processes' environments";
    for task in ["plugin:test", "tests:t-batch-cards"] {
        f.world.measures(
            task,
            sluice_seams::CheckFigures {
                unmeasured: Some(hidden.into()),
                run_cpu_ms: Some(300_000),
                run_peak_memory: Some(5 << 30),
                ..Default::default()
            },
        );
    }
    work(
        &f,
        "unit/a",
        "agent-a",
        &[("plugin/lib/plan.py", Some("a"))],
    );
    let (code, out) = sluice(&f, &["submit", BRANCH, "--worktree", "unit/a"]);
    assert_eq!(code, LANDED, "{out}");
    let (_, out) = sluice(&f, &["status", "1", "--json"]);
    let doc = json(&out);
    let rows = doc["checks"].as_array().unwrap();
    assert_eq!(rows.len(), 2, "{doc}");
    for row in rows {
        assert!(row.get("cpu_ms").is_none(), "{row}");
        assert!(row.get("peak_memory").is_none(), "{row}");
        assert_eq!(row["unmeasured"], hidden, "{row}");
        assert_eq!(row["run_cpu_ms"], 300_000, "{row}");
        assert_eq!(row["run_peak_memory"], 5u64 << 30, "{row}");
    }
}

/// A world whose branch requires `plugin:test` and `tests:t-batch-cards`
/// by name, `[costs]` giving `plugin:*` eight cores and 12 GiB, on a host
/// whose allocation is twelve cores with `max = 3`: an even share of four.
fn costed() -> Fakes {
    let f = Fakes::new();
    f.world.init(
        BRANCH,
        &[
            (
                ".config/sluice.toml",
                &POLICY
                    .replace(
                        "require = [\"#gate\"]",
                        "require = [\"plugin:test\", \"tests:t-batch-cards\"]",
                    )
                    .replace(
                        "trust = [\"open\", \"sandbox\", \"container\"]\n",
                        "trust = [\"open\", \"sandbox\", \"container\"]\n\n\
                     [costs]\n\"plugin:*\" = { cores = 8, memory = \"12G\" }\n",
                    ),
            ),
            ("plugin/lib/plan.py", "plan"),
            ("tests/t_cards.py", "cards"),
        ],
    );
    f.world.task("tests:t-batch-cards", "tests/");
    f.world.task("plugin:test", "plugin/");
    f.world.host_allocation(12, 48 << 30, 3);
    f
}

/// `n` submissions, each landing a change to `plugin:test`'s files.
fn land_plugin_changes(f: &Fakes, n: usize) {
    for i in 0..n {
        let worktree = format!("unit/{i}");
        work(
            f,
            &worktree,
            &format!("agent-{i}"),
            &[("plugin/lib/plan.py", Some(&format!("p{i}")))],
        );
        let (code, out) = sluice(f, &["submit", BRANCH, "--worktree", &worktree]);
        assert_eq!(code, LANDED, "{out}");
    }
}

/// The row of `check` in `sluice costs`' document `doc`.
fn cost_row<'a>(doc: &'a serde_json::Value, check: &str) -> &'a serde_json::Value {
    doc["checks"]
        .as_array()
        .and_then(|checks| checks.iter().find(|c| c["check"] == check))
        .unwrap_or_else(|| panic!("{check} in {doc}"))
}

/// check-costs' "A release build measured": `sluice costs` shows a check
/// declared at eight cores and 12 GiB by `plugin:*`, beside the 7.5 cores
/// and 10 GiB its last four results on this host measured.
#[test]
fn costs_shows_each_declared_cost_beside_what_it_measured() {
    let f = costed();
    f.world.takes("plugin:test", 60_000, 1);
    f.world.measures(
        "plugin:test",
        sluice_seams::CheckFigures {
            cpu_ms: Some(450_000),
            peak_memory: Some(10 << 30),
            ..Default::default()
        },
    );
    land_plugin_changes(&f, 4);
    let (code, out) = sluice(&f, &["costs", BRANCH]);
    assert_eq!(code, 0, "{out}");
    assert!(
        out.contains("plugin:test: costs 8 cores and 12 GiB by plugin:*\n"),
        "{out}"
    );
    assert!(
        out.contains("  plugin:test: measured 7.5 cores, 10 GiB at most, 1m, over 4 results\n"),
        "{out}"
    );
    let (code, out) = sluice(&f, &["costs", BRANCH, "--json"]);
    assert_eq!(code, 0, "{out}");
    let doc = json(&out);
    let row = cost_row(&doc, "plugin:test");
    assert_eq!(
        row["cost"],
        serde_json::json!({"cores": 8, "memory": 12_u64 << 30}),
        "{row}"
    );
    assert_eq!(row["keys"], serde_json::json!(["plugin:*"]), "{row}");
    assert_eq!(
        row["tasks"],
        serde_json::json!([{
            "task": "plugin:test",
            "measured": {
                "cores": 7.5,
                "peak_memory": 10_u64 << 30,
                "took_ms": 60_000,
                "results": 4,
            },
        }]),
        "{row}"
    );
}

/// check-costs' "sluice costs shows each declared cost beside what it
/// measured" gives the cost a check takes on this host: on an allocation of
/// six cores and 8 GiB with `max = 3`, a check `plugin:*` declares at eight
/// cores and 12 GiB takes the whole allocation, as a submission's run of it
/// is counted, and says what its key declares; on twelve cores and 48 GiB
/// it takes what it declares and gives no `declared`.
#[test]
fn costs_shows_a_cost_cut_to_this_hosts_allocation() {
    let f = costed();
    let (code, out) = sluice(&f, &["costs", BRANCH, "--json"]);
    assert_eq!(code, 0, "{out}");
    let doc = json(&out);
    let row = cost_row(&doc, "plugin:test");
    assert!(row.get("declared").is_none(), "{row}");
    f.world.host_allocation(6, 8 << 30, 3);
    let (code, out) = sluice(&f, &["costs", BRANCH]);
    assert_eq!(code, 0, "{out}");
    assert!(
        out.contains(
            "plugin:test: costs 6 cores and 8 GiB by plugin:*, which declares \
             8 cores and 12 GiB, more than this host's allocation\n"
        ),
        "{out}"
    );
    assert!(
        out.contains("tests:t-batch-cards: takes the even share, 2 cores\n"),
        "{out}"
    );
    let (code, out) = sluice(&f, &["costs", BRANCH, "--json"]);
    assert_eq!(code, 0, "{out}");
    let doc = json(&out);
    let row = cost_row(&doc, "plugin:test");
    assert_eq!(
        (&row["cost"], &row["declared"]),
        (
            &serde_json::json!({"cores": 6, "memory": 8_u64 << 30}),
            &serde_json::json!({"cores": 8, "memory": 12_u64 << 30})
        ),
        "{row}"
    );
    assert_eq!(row["keys"], serde_json::json!(["plugin:*"]), "{row}");
    assert_eq!(doc["share"], 2, "{doc}");
}

/// check-costs' "A check with no cost" and "Never measured": a check no
/// key of `[costs]` names takes no declared cost and this host's even share
/// of four cores, and a check with no result on this host shows its cost
/// and says it has none measured here.
#[test]
fn costs_shows_the_even_share_and_a_check_never_measured() {
    let f = costed();
    let (code, out) = sluice(&f, &["costs", BRANCH]);
    assert_eq!(code, 0, "{out}");
    assert!(
        out.contains("plugin:test: costs 8 cores and 12 GiB by plugin:*\n  plugin:test: no result measured here\n"),
        "{out}"
    );
    assert!(
        out.contains("tests:t-batch-cards: takes the even share, 4 cores\n"),
        "{out}"
    );
    let (code, out) = sluice(&f, &["costs", BRANCH, "--json"]);
    assert_eq!(code, 0, "{out}");
    let doc = json(&out);
    let cards = cost_row(&doc, "tests:t-batch-cards");
    assert!(cards.get("cost").is_none(), "{cards}");
    assert_eq!(cards["share"], 4, "{cards}");
    let plugin = cost_row(&doc, "plugin:test");
    assert!(plugin.get("share").is_none(), "{plugin}");
    assert_eq!(
        plugin["tasks"],
        serde_json::json!([{"task": "plugin:test"}]),
        "{plugin}"
    );
}

/// check-costs' "A host that hides its processes' environments": where
/// every result this host holds of a task carries no figures, for the
/// reason that this host hides other processes' environments, `sluice
/// costs` shows the check's cost and gives that reason in place of what it
/// measured.
#[test]
fn costs_gives_the_reason_a_host_measured_no_check() {
    let f = costed();
    let hidden = "this host hides other processes' environments";
    f.world.measures(
        "plugin:test",
        sluice_seams::CheckFigures {
            unmeasured: Some(hidden.into()),
            ..Default::default()
        },
    );
    land_plugin_changes(&f, 2);
    let (code, out) = sluice(&f, &["costs", BRANCH]);
    assert_eq!(code, 0, "{out}");
    assert!(
        out.contains(&format!(
            "plugin:test: costs 8 cores and 12 GiB by plugin:*\n  plugin:test: no figures: {hidden}\n"
        )),
        "{out}"
    );
    let (code, out) = sluice(&f, &["costs", BRANCH, "--json"]);
    assert_eq!(code, 0, "{out}");
    let doc = json(&out);
    assert_eq!(
        cost_row(&doc, "plugin:test")["tasks"],
        serde_json::json!([{"task": "plugin:test", "unmeasured": hidden}]),
        "{doc}"
    );
}

/// exec-checks' "The overview's room gives the host's cores and memory": on
/// an allocation of twelve cores and 48 GiB with `max = 3` and none
/// reserved, a combination's run costing eight cores and 12 GiB under test
/// and an agent's checks costing one core running, the overview's `room`
/// gives the cores and memory each holds beside its counts of runs, and the
/// host line of `sluice status` begins with the 9 of 12 cores and 12G of
/// 48G held.
#[test]
fn overview_room_gives_the_hosts_cores_and_memory() {
    let f = Fakes::new();
    f.world.init(
        BRANCH,
        &[
            (
                ".config/sluice.toml",
                &format!("{POLICY}\n[costs]\n\"#gate\" = {{ cores = 8, memory = \"12G\" }}\n"),
            ),
            ("plugin/lib/plan.py", "plan"),
            ("tests/t_cards.py", "cards"),
        ],
    );
    f.world.task("tests:t-batch-cards", "tests/");
    f.world.task("plugin:test", "plugin/");
    f.world.host_allocation(12, 48 << 30, 3);
    f.world.hold_runs(true);
    work(
        &f,
        "unit/a",
        "agent-a",
        &[("plugin/lib/plan.py", Some("a"))],
    );
    sluice(&f, &["submit", BRANCH, "--worktree", "unit/a", "--no-wait"]);
    sluice(&f, &["step", BRANCH]);
    f.world.session_run_costing(
        "unit/agent",
        sluice_seams::Cost {
            cores: 1,
            memory: 0,
        },
    );
    let (code, out) = sluice(&f, &["overview", "--json"]);
    assert_eq!(code, 0, "{out}");
    let room = &json(&out)["room"];
    assert_eq!(
        (&room["bound"], &room["queue"]),
        (&3.into(), &1.into()),
        "{room}"
    );
    assert_eq!(
        room["cores"],
        serde_json::json!({"allocation": 12, "queue": 8, "sessions": 1, "reserve": 0, "share": 4}),
        "{room}"
    );
    assert_eq!(
        room["memory"],
        serde_json::json!({"allocation": 48_u64 << 30, "queue": 12_u64 << 30, "sessions": 0}),
        "{room}"
    );
    let (code, out) = sluice(&f, &["status"]);
    assert_eq!(code, 0, "{out}");
    let line = out
        .lines()
        .find(|l| l.starts_with("host: "))
        .unwrap_or_else(|| panic!("a host line: {out}"));
    assert!(
        line.starts_with("host: 9 of 12 cores and 12G of 48G held"),
        "{line}"
    );
}

/// exec-checks' "The host line leads with the room": twelve agents' checks
/// of one core each under a `max` of 3 give `host: 12 of 12 cores held,
/// memory not declared · 12 agents`, and no count of runs against `max`
/// ("More runs than max"); a combination's run holding eight cores and 12 GiB of twelve
/// and 48 GiB, an agent's checks one core and a second combination waiting
/// give `host: 9 of 12 cores and 12G of 48G held · 1 queue · 1 agent ·
/// waiting: 1 combination` ("A combination, an agent and a wait").
#[test]
fn the_host_line_leads_with_the_room() {
    let host_line = |f: &Fakes| -> String {
        let (code, out) = sluice(f, &["status"]);
        assert_eq!(code, 0, "{out}");
        out.lines()
            .find(|l| l.starts_with("host: "))
            .unwrap_or_else(|| panic!("a host line: {out}"))
            .to_string()
    };
    let one_core = sluice_seams::Cost {
        cores: 1,
        memory: 0,
    };

    // More runs than max, first: the host process's room is the test
    // thread's, and the wait below stays in it.
    let f = setup();
    f.world.host_allocation(12, 48 << 30, 3);
    for n in 0..12 {
        f.world
            .session_run_costing(&format!("unit/agent-{n}"), one_core);
    }
    let line = host_line(&f);
    assert_eq!(
        line,
        "host: 12 of 12 cores held, memory not declared · 12 agents"
    );
    assert!(!line.contains("of 3 runs"), "{line}");

    // A combination, an agent and a wait.
    let f = Fakes::new();
    f.world.init(
        BRANCH,
        &[
            (
                ".config/sluice.toml",
                &format!("{POLICY}\n[costs]\n\"#gate\" = {{ cores = 8, memory = \"12G\" }}\n"),
            ),
            ("plugin/lib/plan.py", "plan"),
            ("tests/t_cards.py", "cards"),
        ],
    );
    f.world.task("tests:t-batch-cards", "tests/");
    f.world.task("plugin:test", "plugin/");
    f.world.host_allocation(12, 48 << 30, 3);
    f.world.hold_runs(true);
    f.world.session_run_costing("unit/agent", one_core);
    work(
        &f,
        "unit/a",
        "agent-a",
        &[("plugin/lib/plan.py", Some("a"))],
    );
    work(&f, "unit/b", "agent-b", &[("tests/t_cards.py", Some("b"))]);
    for w in ["unit/a", "unit/b"] {
        sluice(&f, &["submit", BRANCH, "--worktree", w, "--no-wait"]);
    }
    sluice(&f, &["step", BRANCH]);
    assert_eq!(f.world.live_runs(), 1, "the second combination waits");
    assert_eq!(
        host_line(&f),
        "host: 9 of 12 cores and 12G of 48G held · 1 queue · 1 agent · waiting: 1 combination"
    );
}

/// exec-checks' "Checks that declare no memory": an agent's checks costing
/// one core and declaring no memory, on an allocation of twelve cores and
/// 48 GiB, give `host: 1 of 12 cores held, memory not declared · 1 agent`,
/// and never the memory of the allocation as free.
#[test]
fn a_room_that_holds_no_memory_says_it_is_not_declared() {
    let f = setup();
    f.world.host_allocation(12, 48 << 30, 3);
    f.world.session_run_costing(
        "unit/agent",
        sluice_seams::Cost {
            cores: 1,
            memory: 0,
        },
    );
    let (code, out) = sluice(&f, &["status"]);
    assert_eq!(code, 0, "{out}");
    let line = out
        .lines()
        .find(|l| l.starts_with("host: "))
        .unwrap_or_else(|| panic!("a host line: {out}"));
    assert_eq!(
        line,
        "host: 1 of 12 cores held, memory not declared · 1 agent"
    );
    assert!(!line.contains("of 48G"), "{line}");
}

/// exec-checks' "Room": on an allocation of twelve cores and 48 GiB with
/// `max = 3` and none reserved, no cost declared, two combinations of the
/// branch under test and one agent's checks running, the overview's `room`
/// is `{bound: 3, queue: 2, sessions: 1, reserve: 0}`, beside the four
/// cores of the even share each run holds and no memory.
#[test]
fn overview_room_counts_two_combinations_and_an_agents_checks() {
    let f = setup();
    f.world.host_allocation(12, 48 << 30, 3);
    f.world.hold_runs(true);
    for w in ["a", "b"] {
        let worktree = format!("unit/{w}");
        work(&f, &worktree, w, &[(&format!("plugin/{w}"), Some(w))]);
        let (code, out) = sluice(
            &f,
            &["submit", BRANCH, "--worktree", &worktree, "--no-wait"],
        );
        assert_eq!(code, 0, "{out}");
    }
    sluice(&f, &["step", BRANCH]);
    assert_eq!(f.world.live_runs(), 2, "two combinations under test");
    f.world.session_run("unit/agent", true);
    let (code, out) = sluice(&f, &["overview", "--json"]);
    assert_eq!(code, 0, "{out}");
    let room = &json(&out)["room"];
    let counts: serde_json::Map<String, serde_json::Value> =
        ["bound", "queue", "sessions", "reserve"]
            .into_iter()
            .map(|k| (k.to_string(), room[k].clone()))
            .collect();
    assert_eq!(
        serde_json::Value::Object(counts),
        serde_json::json!({"bound": 3, "queue": 2, "sessions": 1, "reserve": 0}),
        "{room}"
    );
    assert_eq!(
        room["cores"],
        serde_json::json!({"allocation": 12, "queue": 8, "sessions": 4, "reserve": 0, "share": 4}),
        "{room}"
    );
    assert_eq!(
        room["memory"],
        serde_json::json!({"allocation": 48_u64 << 30, "queue": 0, "sessions": 0}),
        "{room}"
    );
}

/// standing-executor's "A host whose runs declare no memory": where the
/// box's last sign of life gives an allocation of twelve cores and 48 GiB
/// and one run holding four cores and no memory, `sluice overview` says its
/// memory is not declared, never `0B of 48G`.
#[test]
fn overview_says_a_hosts_memory_is_not_declared() {
    let f = setup();
    let beat = serde_json::json!({
        "host": "box",
        "signer": "box",
        "system": "x86_64-linux",
        "systems": ["x86_64-linux"],
        "held": 1,
        "bound": 3,
        "allocation": {"cores": 12, "memory": 48_u64 << 30},
        "holds": {"cores": 4, "memory": 0},
        "share": 4,
        "at": "2026-12-16T12:00:00Z",
    });
    sluice_seams::State::beat(&f.state, "box", beat.to_string().as_bytes()).unwrap();
    let (code, out) = sluice(&f, &["overview"]);
    assert_eq!(code, 0, "{out}");
    assert!(
        out.lines().any(|l| l
            == "host box  box  x86_64-linux  1 held · 4 of 12 cores held, memory not declared"),
        "{out}"
    );
    assert!(!out.contains("0B of 48G"), "{out}");
}

/// standing-executor's "A host's cores and memory": where the box's last
/// sign of life, in the shape its round writes, gives an allocation of twelve
/// cores and 48 GiB and one run holding eight cores and 12 GiB, `sluice
/// overview` shows the box with one run held and 8 of 12 cores and 12G of
/// 48G held, and `--json` gives its `allocation` and `holds`.
#[test]
fn overview_shows_a_hosts_cores_and_memory_held() {
    let f = setup();
    let beat = serde_json::json!({
        "host": "box",
        "signer": "box",
        "system": "x86_64-linux",
        "systems": ["x86_64-linux"],
        "held": 1,
        "bound": 3,
        "allocation": {"cores": 12, "memory": 48_u64 << 30},
        "holds": {"cores": 8, "memory": 12_u64 << 30},
        "share": 4,
        "at": "2026-12-16T12:00:00Z",
    });
    sluice_seams::State::beat(&f.state, "box", beat.to_string().as_bytes()).unwrap();
    let (code, out) = sluice(&f, &["overview"]);
    assert_eq!(code, 0, "{out}");
    assert!(
        out.lines().any(|l| l
            == "host box  box  x86_64-linux  1 held · 8 of 12 cores and 12G of 48G held"),
        "{out}"
    );
    let (code, out) = sluice(&f, &["overview", "--json"]);
    assert_eq!(code, 0, "{out}");
    let host = &json(&out)["hosts"][0];
    assert_eq!(host["host"], "box", "{host}");
    assert_eq!(host["held"], 1, "{host}");
    assert_eq!(
        (&host["allocation"], &host["holds"]),
        (
            &serde_json::json!({"cores": 12, "memory": 48_u64 << 30}),
            &serde_json::json!({"cores": 8, "memory": 12_u64 << 30})
        ),
        "{host}"
    );
}

/// `a-replay-counts-only-through-a-trusted-pass-for-its-key`: a clean
/// worktree's second run on the files its first passed replays its checks
/// and records nothing more; a change runs the check it affects and
/// replays the rest, and `--json` gives `since` and each check's
/// `replayed`; a replay that no recorded pass proves is said, run again
/// and recorded.
#[test]
fn exec_replays_what_it_passed_and_runs_what_changed() {
    let f = setup();
    let both = |plan: &str| {
        work(
            &f,
            "unit/a",
            "agent-a",
            &[
                ("plugin/lib/plan.py", Some(plan)),
                ("tests/t_cards.py", Some("c2")),
            ],
        )
    };
    both("p2");
    let since = f.world.tip(BRANCH);
    let (code, out) = exec(&f, &[BRANCH, "--worktree", "unit/a"]);
    assert_eq!(code, LANDED, "{out}");
    assert!(out.contains("passed: 2 tasks\n"), "{out}");
    let recorded = result_lines(&f).len();
    assert_eq!(recorded, 2, "{out}");

    let (code, out) = exec(&f, &[BRANCH, "--worktree", "unit/a"]);
    assert_eq!(code, LANDED, "{out}");
    assert!(out.contains("passed: 2 tasks (2 replayed)"), "{out}");
    assert_eq!(result_lines(&f).len(), recorded, "a replay is no run");

    both("p3");
    let (code, out) = exec(&f, &[BRANCH, "--worktree", "unit/a", "--json"]);
    assert_eq!(code, LANDED, "{out}");
    let doc: serde_json::Value =
        serde_json::from_str(&out).unwrap_or_else(|e| panic!("{e}: {out}"));
    assert_eq!(doc["since"], since.0.as_str(), "{doc}");
    let task = |name: &str| {
        doc["tasks"]
            .as_array()
            .unwrap()
            .iter()
            .find(|t| t["task"] == name)
            .unwrap_or_else(|| panic!("no {name} in {doc}"))
            .clone()
    };
    assert_eq!(
        (
            task("plugin:test")["replayed"].clone(),
            task("plugin:test")["recorded"].clone()
        ),
        (false.into(), true.into()),
        "{doc}"
    );
    assert_eq!(
        (
            task("tests:t-batch-cards")["replayed"].clone(),
            task("tests:t-batch-cards")["recorded"].clone()
        ),
        (true.into(), false.into()),
        "{doc}"
    );

    both("p4");
    f.world.replays("plugin:test");
    let (code, out) = exec(&f, &[BRANCH, "--worktree", "unit/a"]);
    assert_eq!(code, LANDED, "{out}");
    assert!(
        out.contains("replayed with no result sluice recorded: plugin:test; running them again\n"),
        "{out}"
    );
}

/// The check a branch requires, a task that runs nothing of its own.
const FAILED_CHECK: &str = "root:integration";

/// The task it depends on, which no gate requires.
const FAILED_DEP: &str = "api:integration";

/// `root:integration`, required by name, depends on `api:integration`,
/// which fails on `api/lib` = `broken`; the worktree `unit/a` holds that.
fn failed_by_its_dependency() -> Fakes {
    let f = Fakes::new();
    let policy = POLICY.replace(
        "require = [\"#gate\"]",
        &format!("require = [\"{FAILED_CHECK}\"]"),
    );
    f.world.init(
        BRANCH,
        &[
            (".config/sluice.toml", policy.as_str()),
            ("api/lib", "fine"),
            ("root/lib", "noop"),
        ],
    );
    f.world.task(FAILED_DEP, "api/");
    f.world.task(FAILED_CHECK, "root/");
    f.tests.depends_on(FAILED_CHECK, FAILED_DEP);
    f.world.fails_with(FAILED_DEP, "api/lib", "broken");
    work(&f, "unit/a", "agent-a", &[("api/lib", Some("broken"))]);
    f
}

/// `a-task-that-failed-a-check-fails-it-under-its-own-key`: a session's run
/// in which the check a branch requires was failed by a task it depends on
/// names the task failed and the check failed by it, never as not run, and
/// exits 1; the task's fail is recorded under its key and nothing under
/// the check's, and the worktree's last result is failed.
#[test]
fn exec_names_a_check_failed_by_its_dependency() {
    let f = failed_by_its_dependency();
    let head = sluice_seams::Driver::session(&f.driver, "unit/a")
        .unwrap()
        .head;
    let (code, out) = exec(&f, &[BRANCH, "--worktree", "unit/a"]);
    assert_eq!(code, FAILED, "{out}");
    assert!(out.contains("failed: api:integration\n"), "{out}");
    assert!(
        out.contains("  root:integration failed by api:integration, a task it depends on\n"),
        "{out}"
    );
    assert!(!out.contains("not run:"), "{out}");
    assert!(!out.contains("passed:"), "{out}");
    assert!(
        out.contains(&format!(
            "recorded 1 result under its key for {}\n",
            head.short()
        )),
        "{out}"
    );
    let lines = result_lines(&f);
    assert_eq!(lines.len(), 1, "{lines:?}");
    let l = &lines[0];
    assert_eq!(l.task, FAILED_DEP);
    assert_eq!(l.outcome, Outcome::Fail);
    assert!(!l.hash.is_empty());
    assert_eq!(l.kind, sluice_core::records::ResultKind::Ran);
    assert_eq!(l.combination, head);
    assert_eq!(l.worktree.as_deref(), Some("unit/a"));
    let last = &overview_doc(&f, 0)["sessions"][0]["last_result"];
    assert_eq!(last["outcome"], "fail", "{last}");
    assert_eq!(last["recorded"], true, "{last}");
    assert_eq!(last["reused"], false, "{last}");
}

/// `a-task-that-failed-a-check-fails-it-under-its-own-key`:
/// `sluice exec --json` gives the task a check was failed by in
/// `dependencies`, with its key, its fail and that it was recorded, and
/// the check in `failed_by`, never in `missing`; the exit is 1.
#[test]
fn exec_json_gives_dependencies_and_failed_by() {
    let f = failed_by_its_dependency();
    let (code, out) = exec(&f, &[BRANCH, "--worktree", "unit/a", "--json"]);
    assert_eq!(code, FAILED, "{out}");
    let doc: serde_json::Value =
        serde_json::from_str(&out).unwrap_or_else(|e| panic!("{e}: {out}"));
    assert_eq!(out.lines().count(), 1, "{out}");
    assert_eq!(doc["exit"], 1);
    assert_eq!(
        doc["failed_by"],
        serde_json::json!([{"task": FAILED_CHECK, "by": [FAILED_DEP]}])
    );
    let deps = doc["dependencies"].as_array().unwrap();
    assert_eq!(deps.len(), 1, "{doc}");
    assert_eq!(deps[0]["task"], FAILED_DEP);
    assert_eq!(deps[0]["outcome"], "fail");
    assert_eq!(deps[0]["recorded"], true);
    assert!(
        deps[0]["hash"].as_str().is_some_and(|h| !h.is_empty()),
        "{doc}"
    );
    assert_eq!(doc["missing"], serde_json::json!([]));
    assert_eq!(doc["tasks"], serde_json::json!([]));
}

/// `a-task-that-failed-a-check-fails-it-under-its-own-key`: `sluice wait`
/// for a submission blamed for a check failed by a task it depends on
/// names the task failed, then the check failed by it, and where the
/// task's log is kept; it never names the check not run, nor gives a log
/// of a check that never ran.
#[test]
fn wait_names_the_task_a_check_was_failed_by() {
    let f = failed_by_its_dependency();
    sluice(&f, &["submit", BRANCH, "--worktree", "unit/a", "--no-wait"]);
    let (code, out) = sluice(&f, &["wait", "1"]);
    assert_eq!(code, FAILED, "{out}");
    let lines = outcome(&out);
    let at = lines
        .iter()
        .position(|l| *l == "failed: api:integration")
        .unwrap_or_else(|| panic!("{out}"));
    assert_eq!(
        lines[at + 1],
        "  root:integration failed by api:integration, a task it depends on"
    );
    assert!(
        lines[at + 2].starts_with(&format!("  on {BRANCH} + #1 (")),
        "{out}"
    );
    let log = lines
        .iter()
        .find_map(|l| l.strip_prefix("  log of api:integration: "))
        .unwrap_or_else(|| panic!("{out}"));
    assert!(f
        .world
        .kept_log(log)
        .unwrap()
        .starts_with("api:integration failed"));
    assert!(!out.contains("not run:"), "{out}");
    assert!(!out.contains("log of root:integration"), "{out}");
    assert_eq!(
        lines.last(),
        Some(&"the agent working in unit/a fixes it there and submits again"),
        "{out}"
    );
}

/// `a-landing-reads-its-verdict-again-from-the-signed-runs`: `sluice wait`
/// for a submission blamed for a pass no signed result bears out names the
/// check not signed and why, naming the branch's policy, and says that
/// sluice does not run the same combination again, with the way on.
#[test]
fn wait_says_why_a_pass_is_not_signed_and_what_to_do() {
    use sluice_core::records::{CandidateState, CheckOutcome, Ended, RunState};
    let f = Fakes::new();
    f.world.init(
        BRANCH,
        &[
            (
                POLICY_PATH,
                "[tests]\nrunner = \"fake\"\n\n[branches.\"bolt/*\"]\nrequire = [\"#gate\"]\n\
                 trust = [\"box\"]\nremote = \"origin\"\n\
                 \n[signers.box]\nssh = \"box ssh-ed25519 AAAA\"\n",
            ),
            ("a/lib", "a1"),
        ],
    );
    f.world.task("a:test", "a/");
    f.world.be_host("a");
    f.world.signs_as("box");
    f.world.hold_runs(true);
    work(&f, "unit/a", "agent-a", &[("a/lib", Some("a2"))]);
    let (code, out) = sluice(&f, &["submit", BRANCH, "--worktree", "unit/a", "--no-wait"]);
    assert_eq!(code, 0, "{out}");
    pool_lead(&f).step(BRANCH).unwrap();
    // A host that can write the state writes the run ended passed, with no
    // signed result behind it.
    let state = f.sluice().seams().state;
    let mut line = sluice_core::line::Line::load(BRANCH, state.read(BRANCH).unwrap()).unwrap();
    for c in &mut line.doc.candidates {
        c.state = CandidateState::Passed;
        for r in &mut c.runs {
            r.state = RunState::Ended;
            r.ended = Some(Ended {
                at: "2026-11-16T09:00:00Z".into(),
                outcomes: r
                    .checks
                    .iter()
                    .map(|c| (c.clone(), CheckOutcome::Passed))
                    .collect(),
                timed_out: false,
                why: None,
                untaken: false,
                never_cached: Vec::new(),
                settings: Vec::new(),
            });
            r.place = None;
            r.run = None;
        }
    }
    {
        let _g = state.lock(BRANCH).unwrap().unwrap();
        assert!(matches!(
            state.write(BRANCH, line.version, line.changes()).unwrap(),
            sluice_seams::Written::Written(_)
        ));
    }
    f.world.complete_all();
    pool_lead(&f).step(BRANCH).unwrap();
    let (code, out) = sluice(&f, &["wait", "1"]);
    assert_eq!(code, FAILED, "{out}");
    let lines = outcome(&out);
    let at = lines
        .iter()
        .position(|l| *l == "not signed: #gate")
        .unwrap_or_else(|| panic!("{out}"));
    let tip = f.world.tip(BRANCH);
    assert_eq!(
        lines[at + 1],
        format!(
            "  #gate: no signed result the gate counts bears out its pass: no result of it on \
             this combination is signed by a signer {BRANCH}'s policy at {} trusts (box)",
            tip.short()
        ),
        "{out}"
    );
    assert!(!out.contains("not run:"), "{out}");
    assert_eq!(
        lines.last(),
        Some(
            &"sluice does not run the same combination again, which signs nothing new: \
              once a host that signs as a signer the branch's policy trusts can run it, \
              or the policy trusts the signer that ran it, the agent working in unit/a \
              submits again"
        ),
        "{out}"
    );
}

/// `a-task-that-failed-a-check-fails-it-under-its-own-key`:
/// `sluice wait --json` and `sluice status --json` give the record's
/// `failed` as it is: the task that ran and failed with a non-empty `hash`
/// and its `log`, the shape a tool reads as a check that ran and failed,
/// and the check it failed with `failed_by` and no `hash`.
#[test]
fn the_record_names_a_failed_check_with_its_key() {
    let f = failed_by_its_dependency();
    let (code, out) = sluice(&f, &["submit", BRANCH, "--worktree", "unit/a"]);
    assert_eq!(code, FAILED, "{out}");
    let (code, out) = sluice(&f, &["wait", "1", "--json"]);
    assert_eq!(code, FAILED, "{out}");
    let doc = json(&out);
    let failed = doc["failed"].as_array().unwrap();
    assert_eq!(failed.len(), 2, "{doc}");
    let dep = failed.iter().find(|e| e["task"] == FAILED_DEP).unwrap();
    assert!(dep["hash"].as_str().is_some_and(|h| !h.is_empty()), "{doc}");
    assert!(dep["log"].is_string(), "{doc}");
    assert!(dep.get("failed_by").is_none(), "{doc}");
    let check = failed.iter().find(|e| e["task"] == FAILED_CHECK).unwrap();
    assert_eq!(check["failed_by"], serde_json::json!([FAILED_DEP]));
    assert!(
        check.get("hash").is_none() && check.get("log").is_none(),
        "{doc}"
    );
    let (_, out) = sluice(&f, &["status", "1", "--json"]);
    assert_eq!(json(&out)["failed"], doc["failed"]);
}

/// A record written before `failed_by`, as sluice 0.66.0 wrote one, its
/// `failed` naming the required check with no `hash` and nothing of the
/// task it depends on, reads as it did: the check not run, its log given,
/// and its `--json` as it is.
#[test]
fn an_older_record_reads_as_before() {
    let f = failed_by_its_dependency();
    let (code, out) = sluice(&f, &["submit", BRANCH, "--worktree", "unit/a"]);
    assert_eq!(code, FAILED, "{out}");
    let older = serde_json::json!([{"task": FAILED_CHECK, "log": "logs/run.log"}]);
    edit_record(&f, 1, |doc| doc["failed"] = older.clone());
    let (code, out) = sluice(&f, &["wait", "1"]);
    assert_eq!(code, FAILED, "{out}");
    let lines = outcome(&out);
    assert!(lines.contains(&"not run: root:integration"), "{out}");
    assert!(
        lines.contains(&"  log of root:integration: logs/run.log"),
        "{out}"
    );
    assert!(!out.contains("failed:"), "{out}");
    assert!(!out.contains("failed by"), "{out}");
    let (_, out) = sluice(&f, &["status", "1", "--json"]);
    assert_eq!(json(&out)["failed"], older);
}

// ---------------------------------------------------------------------------
// sluice release
// ---------------------------------------------------------------------------

const RELEASING: &str = "[tests]\nrelease = \"sh release.sh\"\n\n";

fn setup_releasing() -> Fakes {
    let f = Fakes::new();
    f.world.init(
        BRANCH,
        &[
            (".config/sluice.toml", &format!("{RELEASING}{POLICY}")),
            ("plugin/lib/plan.py", "plan"),
        ],
    );
    f.world.task("plugin:test", "plugin/");
    f
}

fn release(f: &Fakes, args: &[&str]) -> (i32, String) {
    let cli = Cli::try_parse_from(
        ["sluice", "release"]
            .into_iter()
            .chain(args.iter().copied()),
    )
    .unwrap();
    let mut out = Vec::new();
    let host = support::FakeHost::new(f.world.clone(), 0);
    let code = run(
        cli,
        f.seams(),
        &host,
        &(),
        &(),
        &f.clock,
        &Rounds(Cell::new(0)),
        &mut out,
    )
    .unwrap();
    (code, String::from_utf8(out).unwrap())
}

/// `a-release-command-runs-under-its-checks-executor-and-may-run-again`:
/// the worktree's runs leave its place equipped; `sluice release` releases
/// it under the release command its branch's policy states now, and a
/// release runs the policy's release command each time it is asked, held
/// or not.
#[test]
fn release_runs_the_policys_release_command_once() {
    let f = setup_releasing();
    work(
        &f,
        "unit/a",
        "agent-a",
        &[("plugin/lib/plan.py", Some("p2"))],
    );
    exec(&f, &[BRANCH, "--worktree", "unit/a"]);
    exec(&f, &[BRANCH, "--worktree", "unit/a"]);
    assert!(
        f.world.session_releases().is_empty(),
        "released between runs"
    );
    assert_eq!(f.world.adopted_places(), ["session/unit/a"]);

    // The policy's release command changed after the last run: the new
    // one is the one that runs.
    f.world.hand_commit(
        BRANCH,
        &[(
            ".config/sluice.toml",
            Some(&format!(
                "[tests]\nrelease = \"sh teardown.sh\"\n\n{POLICY}"
            )),
        )],
    );
    let (code, out) = release(&f, &["--worktree", "unit/a"]);
    assert_eq!(code, 0);
    assert_eq!(
        out,
        "released unit/a: its runs ended, the release command run, its ports free\n"
    );
    assert_eq!(
        f.world.session_releases(),
        [(
            "session/unit/a".to_string(),
            Some("sh teardown.sh".to_string())
        )]
    );
    assert!(f.world.adopted_places().is_empty());

    // Released again: sluice holds nothing for it now, and the release
    // command runs all the same, read from the default branch.
    let (code, out) = release(&f, &["--worktree", "unit/a"]);
    assert_eq!(
        (code, out.as_str()),
        (
            0,
            "released unit/a: its runs ended, the release command run, its ports free\n"
        )
    );
    assert_eq!(f.world.session_releases().len(), 2);
    let (code, out) = release(&f, &["--worktree", "unit/a", "--json"]);
    assert_eq!(code, 0);
    assert_eq!(
        json(&out),
        serde_json::json!({"worktree": "unit/a", "released": true})
    );
    assert_eq!(
        f.world.session_releases()[1..],
        [
            (
                "session/unit/a".to_string(),
                Some("sh teardown.sh".to_string())
            ),
            (
                "session/unit/a".to_string(),
                Some("sh teardown.sh".to_string())
            )
        ]
    );
    assert!(f.world.adopted_places().is_empty());
    // A folder that is no worktree of the repository has nothing to
    // release.
    let (code, out) = release(&f, &["--worktree", "unit/none"]);
    assert_eq!((code, out.as_str()), (0, "nothing to release\n"));
}

/// With the branch gone, the release command the last run carried runs,
/// and the output says so.
#[test]
fn release_falls_back_to_the_last_runs_command_and_says_so() {
    let f = setup_releasing();
    work(
        &f,
        "unit/a",
        "agent-a",
        &[("plugin/lib/plan.py", Some("p2"))],
    );
    exec(&f, &[BRANCH, "--worktree", "unit/a"]);
    f.world.delete_branch(BRANCH);
    let (code, out) = release(&f, &["--worktree", "unit/a"]);
    assert_eq!(code, 0);
    let lines: Vec<&str> = out.lines().collect();
    assert_eq!(
        lines[0],
        format!(
            "{BRANCH} cannot be read (no branch {BRANCH}): running the release command saved with the last run"
        )
    );
    assert_eq!(
        f.world.session_releases(),
        [("session/unit/a".to_string(), None)]
    );
}

/// `sluice-host-alone-fetches-and-only-when-an-act-asks@34b95f7bcec1`,
/// item 2: a release reads the release command at the branch's revision
/// as this host last fetched it, and fetches nothing, though the remote
/// has moved on to another: `sluice exec --release` of the worktree's own
/// place, then `sluice release` of the worktree once sluice holds nothing
/// for it, by the default branch's policy.
#[test]
fn a_release_reads_the_release_command_as_last_fetched() {
    let policy = |release: &str| {
        format!("[tests]\nrelease = \"{release}\"\n\n[branches.main]\nrequired = [\"#gate\"]\n")
    };
    let f = Fakes::new();
    let r1 = f.world.init(
        "main",
        &[
            (".config/sluice.toml", &policy("sh one.sh")),
            ("plugin/lib/plan.py", "plan"),
        ],
    );
    f.world.task("plugin:test", "plugin/");
    f.world.on_remote("main");
    let head = f.world.work(&r1, &[("plugin/lib/plan.py", Some("p2"))]);
    f.world.session("unit/a", "agent-a", &head);
    f.world.hand_commit(
        "main",
        &[(".config/sluice.toml", Some(&policy("sh two.sh")))],
    );
    let fetches = f.world.fetches();
    let one = ("session/unit/a".to_string(), Some("sh one.sh".to_string()));

    let (code, out) = exec(&f, &["main", "--worktree", "unit/a", "--release"]);
    assert_eq!(code, LANDED, "{out}");
    assert_eq!(f.world.session_releases(), std::slice::from_ref(&one));
    assert!(f.world.adopted_places().is_empty());

    let (code, out) = release(&f, &["--worktree", "unit/a"]);
    assert_eq!(code, 0, "{out}");
    assert_eq!(f.world.session_releases(), [one.clone(), one]);
    assert_eq!(f.world.fetches(), fetches, "nothing is fetched");
}

/// A release of a worktree sluice holds nothing for that fails exits 1
/// with its words and says that sluice holds nothing for it, so `sluice
/// release` runs its release command again.
#[test]
fn an_unheld_release_that_fails_says_so_and_holds_nothing() {
    let f = setup_releasing();
    work(
        &f,
        "unit/a",
        "agent-a",
        &[("plugin/lib/plan.py", Some("p2"))],
    );
    f.world.release_fails(Some("emulator still answers"));
    let (code, out) = release(&f, &["--worktree", "unit/a"]);
    assert_eq!(code, 1, "{out}");
    assert!(out.starts_with("could not release unit/a: "), "{out}");
    assert!(out.contains("emulator still answers"), "{out}");
    assert!(
        out.ends_with(
            "sluice holds nothing for it: `sluice release` runs its release command again\n"
        ),
        "{out}"
    );
    assert!(f.world.adopted_places().is_empty());
}

/// A release of a worktree sluice holds nothing for, where the
/// default branch's policy cannot be read, exits 1 naming the branch,
/// and runs nothing.
#[test]
fn an_unheld_release_under_a_policy_that_cannot_be_read_runs_nothing() {
    let f = setup_releasing();
    work(
        &f,
        "unit/a",
        "agent-a",
        &[("plugin/lib/plan.py", Some("p2"))],
    );
    f.world.hand_commit(
        BRANCH,
        &[(
            ".config/sluice.toml",
            Some(&format!(
                "[tests]\nnot_a_key = true\nrelease = \"sh release.sh\"\n\n{POLICY}"
            )),
        )],
    );
    let (code, out) = release(&f, &["--worktree", "unit/a"]);
    assert_eq!(code, 1, "{out}");
    assert!(out.contains(&format!("{BRANCH} cannot be read (")), "{out}");
    assert!(out.contains("so its release command is not known"), "{out}");
    assert!(f.world.session_releases().is_empty());
}

/// `sluice release --json`: the worktree, and that it was released; what
/// it says beside goes to stderr.
#[test]
fn release_under_json() {
    let f = setup_releasing();
    work(
        &f,
        "unit/a",
        "agent-a",
        &[("plugin/lib/plan.py", Some("p2"))],
    );
    exec(&f, &[BRANCH, "--worktree", "unit/a"]);
    let (code, out) = release(&f, &["--worktree", "unit/a", "--json"]);
    assert_eq!(code, 0);
    assert_eq!(
        json(&out),
        serde_json::json!({"worktree": "unit/a", "released": true})
    );
    assert_eq!(f.world.session_releases().len(), 1);
}

/// `sluice exec --release` releases once its run ends, and the exit is
/// the run's.
#[test]
fn exec_release_releases_after_the_run() {
    let f = setup_releasing();
    work(
        &f,
        "unit/a",
        "agent-a",
        &[("plugin/lib/plan.py", Some("p2"))],
    );
    let (code, out) = exec(&f, &[BRANCH, "--worktree", "unit/a", "--release"]);
    assert_eq!(code, LANDED, "{out}");
    assert!(
        out.ends_with("released unit/a: its runs ended, the release command run, its ports free\n"),
        "{out}"
    );
    assert_eq!(
        f.world.session_releases(),
        [(
            "session/unit/a".to_string(),
            Some("sh release.sh".to_string())
        )]
    );
}

/// `a-candidates-place-is-released-at-its-verdict-and-a-sessions-place-never`:
/// a submission from a worktree that ran `sluice exec` lands, and no round
/// releases the worktree's place; nor does `sluice wait`, which follows a
/// submission made without waiting to its landing and leaves the worktree
/// held, with its ports, unremoved.
#[test]
fn a_landing_leaves_a_sessions_place_alone() {
    let f = setup_releasing();
    work(
        &f,
        "unit/a",
        "agent-a",
        &[("plugin/lib/plan.py", Some("p2"))],
    );
    exec(&f, &[BRANCH, "--worktree", "unit/a"]);
    let (code, _) = sluice(&f, &["submit", BRANCH, "--worktree", "unit/a"]);
    assert_eq!(code, LANDED);
    assert_eq!(f.world.adopted_places(), ["session/unit/a"]);
    assert!(f.world.session_releases().is_empty());

    work(
        &f,
        "unit/b",
        "agent-b",
        &[("plugin/lib/plan.py", Some("p3"))],
    );
    exec(&f, &[BRANCH, "--worktree", "unit/b"]);
    let held = || {
        let (_, out) = sluice(&f, &["status", "--json"]);
        let doc: serde_json::Value = serde_json::from_str(&out).unwrap();
        doc["worktrees"]
            .as_array()
            .unwrap()
            .iter()
            .find(|w| w["worktree"] == "unit/b")
            .cloned()
            .unwrap_or_else(|| panic!("unit/b is not held: {doc}"))
    };
    let ports = held()["ports"].clone();
    let (code, out) = sluice(&f, &["submit", BRANCH, "--worktree", "unit/b", "--no-wait"]);
    assert_eq!(code, 0, "{out}");
    let (code, out) = sluice(&f, &["wait", "2"]);
    assert_eq!(code, LANDED, "{out}");
    assert_eq!(
        f.world.adopted_places(),
        ["session/unit/a", "session/unit/b"]
    );
    assert!(f.world.session_releases().is_empty());
    let after = held();
    assert_eq!(after["ports"], ports, "{after}");
    assert_eq!(after["removed"], false, "{after}");
}

// ---------------------------------------------------------------------------
// A worktree removed unreleased, and the worktrees held
// ---------------------------------------------------------------------------

const GONE: &str = "freed unit/a: it no longer exists; its release ran once from its scratch directory; its runs ended, its ports free";

/// `a-place-whose-working-copy-is-gone-is-released-once-and-freed`: the
/// next `sluice exec` on the host runs the release a removed worktree's
/// runs stored, once, frees its place, says so first, and logs it `gone`
/// in the branch's records with its release run; no release is built from
/// the policy, and the worktree it runs in is left alone.
#[test]
fn the_next_exec_frees_a_removed_worktrees_place() {
    let f = setup_releasing();
    work(
        &f,
        "unit/a",
        "agent-a",
        &[("plugin/lib/plan.py", Some("p2"))],
    );
    work(
        &f,
        "unit/b",
        "agent-b",
        &[("plugin/lib/plan.py", Some("p3"))],
    );
    exec(&f, &[BRANCH, "--worktree", "unit/a"]);
    f.world.remove_worktree("unit/a");

    let (code, out) = exec(&f, &[BRANCH, "--worktree", "unit/b"]);
    assert_eq!(code, LANDED, "{out}");
    assert_eq!(out.lines().next(), Some(GONE), "{out}");
    assert!(f.world.session_releases().is_empty(), "a release was built");
    assert_eq!(f.world.gone_releases(), ["session/unit/a"]);
    assert_eq!(f.world.freed_places(), ["session/unit/a"]);
    assert_eq!(f.world.adopted_places(), ["session/unit/b"]);
    let snap = sluice_seams::State::read(&f.state, BRANCH).unwrap();
    let log = sluice_core::line::Line::read_log(&snap).unwrap();
    assert!(
        log.iter().any(|l| matches!(
            &l.event,
            sluice_core::records::Event::Gone { place, worktree: Some(w), ran: true, failed: None }
                if place == "session/unit/a" && w == "unit/a"
        )),
        "{log:?}"
    );

    // Freed once: the next run names it no more, and runs nothing of it.
    let (_, out) = exec(&f, &[BRANCH, "--worktree", "unit/b"]);
    assert!(!out.contains("unit/a"), "{out}");
    assert_eq!(f.world.freed_places().len(), 1);
    assert_eq!(f.world.gone_releases().len(), 1);
}

/// `a-place-whose-working-copy-is-gone-is-released-once-and-freed`: the
/// next round, `sluice step` or a pass of `sluice run`, frees it as well
/// and says so.
#[test]
fn the_next_round_frees_a_removed_worktrees_place() {
    for args in [&["step", BRANCH][..], &["run", "--rounds", "1"][..]] {
        let f = setup_releasing();
        work(
            &f,
            "unit/a",
            "agent-a",
            &[("plugin/lib/plan.py", Some("p2"))],
        );
        exec(&f, &[BRANCH, "--worktree", "unit/a"]);
        f.world.remove_worktree("unit/a");
        let (code, out) = sluice(&f, args);
        assert_eq!(code, 0, "{out}");
        assert_eq!(out.lines().next(), Some(GONE), "{args:?}: {out}");
        assert!(f.world.adopted_places().is_empty(), "{args:?}");
    }
}

/// `a-candidates-place-is-released-at-its-verdict-and-a-sessions-place-never`:
/// a worktree that still exists is never released by a round or a run,
/// however long since its last run.
#[test]
fn a_worktree_that_exists_is_held_however_old_its_last_run() {
    let f = setup_releasing();
    work(
        &f,
        "unit/a",
        "agent-a",
        &[("plugin/lib/plan.py", Some("p2"))],
    );
    exec(&f, &[BRANCH, "--worktree", "unit/a"]);
    f.world.advance(chrono::Duration::days(90));
    sluice(&f, &["step", BRANCH]);
    sluice(&f, &["run", "--rounds", "3"]);
    work(
        &f,
        "unit/b",
        "agent-b",
        &[("plugin/lib/plan.py", Some("p3"))],
    );
    exec(&f, &[BRANCH, "--worktree", "unit/b"]);
    assert!(f.world.session_releases().is_empty());
    assert_eq!(
        f.world.adopted_places(),
        ["session/unit/a", "session/unit/b"]
    );
}

/// `sluice status` with no argument lists every worktree sluice holds,
/// with its branch, its ports and the time of its last run; `--json` is
/// one document of the same.
#[test]
fn status_lists_the_worktrees_held() {
    let f = setup_releasing();
    let (code, out) = sluice(&f, &["status"]);
    assert_eq!(code, 0);
    assert_eq!(out, "no worktree holds ports or runs here\n");

    work(
        &f,
        "unit/a",
        "agent-a",
        &[("plugin/lib/plan.py", Some("p2"))],
    );
    exec(&f, &[BRANCH, "--worktree", "unit/a"]);
    let (code, out) = sluice(&f, &["status"]);
    assert_eq!(code, 0);
    let lines: Vec<&str> = out.lines().collect();
    assert_eq!(lines[0], "worktrees held until released:", "{out}");
    assert!(
        lines[1].starts_with("  unit/a  bolt/concurrent-units  last run 2026-10-11T09:"),
        "{out}"
    );
    assert_eq!(
        lines[2],
        "release one with: sluice release --worktree <worktree>"
    );

    // A removed worktree is listed as such until a run or round frees it.
    f.world.remove_worktree("unit/a");
    let (_, out) = sluice(&f, &["status"]);
    assert!(
        out.contains("(removed: the next run or round runs its stored release once and frees it)"),
        "{out}"
    );
    assert!(f.world.session_releases().is_empty(), "status released");

    let (code, out) = sluice(&f, &["status", "--json"]);
    assert_eq!(code, 0);
    let doc: serde_json::Value = serde_json::from_str(&out).unwrap();
    let w = &doc["worktrees"][0];
    assert_eq!(w["worktree"], "unit/a");
    assert_eq!(w["branch"], BRANCH);
    assert!(w["ports"].is_object());
    assert!(w["last_run"]
        .as_str()
        .unwrap()
        .starts_with("2026-10-11T09:"));
    assert_eq!(w["removed"], true);
}

/// `a-sessions-place-keeps-its-last-runs-result`: `sluice status --json`'s
/// `worktrees[]` and `sluice overview --json`'s `sessions[]` carry the
/// same `last_result`, beside the fields they had; `sluice status` says
/// it on the worktree's line; a watch prints again when a run ends.
#[test]
fn status_and_overview_carry_a_worktrees_last_result() {
    let f = setup_releasing();
    work(
        &f,
        "unit/a",
        "agent-a",
        &[("plugin/lib/plan.py", Some("p2"))],
    );
    let head = sluice_seams::Driver::session(&f.driver, "unit/a")
        .unwrap()
        .head;
    exec(&f, &[BRANCH, "--worktree", "unit/a"]);
    let (_, out) = sluice(&f, &["status", "--json"]);
    let doc: serde_json::Value = serde_json::from_str(&out).unwrap();
    let w = doc["worktrees"][0].clone();
    let last = &w["last_result"];
    assert_eq!(last["head"], head.0, "{w}");
    assert_eq!(last["kind"], "checks", "{w}");
    assert_eq!(last["outcome"], "pass", "{w}");
    assert_eq!(last["recorded"], true, "{w}");
    assert!(last["at"].is_string(), "{w}");
    assert!(w["last_run"].is_string() && w["ports"].is_object(), "{w}");
    assert_eq!(w["removed"], false, "{w}");
    let (_, out) = sluice(&f, &["overview", "--json"]);
    let doc: serde_json::Value = serde_json::from_str(&out).unwrap();
    assert_eq!(doc["sessions"][0], w, "{doc}");
    let (_, out) = sluice(&f, &["status"]);
    assert!(
        out.contains(&format!("last result passed on {}, recorded", head.short())),
        "{out}"
    );

    // A watch prints again when a run ends; this one unclean.
    let between = |n: usize| {
        if n == 2 {
            f.world.dirty("unit/a", &["scratch"]);
            exec(&f, &[BRANCH, "--worktree", "unit/a"]);
        }
    };
    let pause = Between {
        n: Cell::new(0),
        rounds: 4,
        between: &between,
    };
    let cli = Cli::try_parse_from(["sluice", "overview", "--json", "--watch"]).unwrap();
    let mut out = Vec::new();
    run(
        cli,
        f.seams(),
        &support::FakeHost::new(f.world.clone(), 0),
        &(),
        &(),
        &f.clock,
        &pause,
        &mut out,
    )
    .unwrap();
    let out = String::from_utf8(out).unwrap();
    let lines: Vec<&str> = out.lines().collect();
    assert_eq!(lines.len(), 2, "{out}");
    let second: serde_json::Value = serde_json::from_str(lines[1]).unwrap();
    assert_eq!(
        second["sessions"][0]["last_result"]["recorded"], false,
        "{second}"
    );
    let (_, out) = sluice(&f, &["status"]);
    assert!(out.contains("last result passed on"), "{out}");
    assert!(out.contains(", not recorded"), "{out}");
}

/// A result that cannot be kept on the worktree changes neither the run's
/// exit nor what it says; the warning is on stderr, and the worktree lists
/// no result.
#[test]
fn a_result_not_kept_changes_nothing_of_the_run() {
    let run = |keeping_fails: bool| {
        let f = setup_releasing();
        work(
            &f,
            "unit/a",
            "agent-a",
            &[("plugin/lib/plan.py", Some("p2"))],
        );
        f.world.keeping_fails(keeping_fails);
        let ran = exec(&f, &[BRANCH, "--worktree", "unit/a"]);
        let (_, out) = sluice(&f, &["status", "--json"]);
        let doc: serde_json::Value = serde_json::from_str(&out).unwrap();
        (ran, doc["worktrees"][0]["last_result"].clone())
    };
    let (kept, listed) = run(false);
    assert_eq!(kept.0, 0, "{}", kept.1);
    assert!(listed.is_object(), "{listed}");
    let (unkept, listed) = run(true);
    assert_eq!(unkept, kept, "the run's exit and output");
    assert!(listed.is_null(), "{listed}");
}

/// `a-worktree-on-a-branch-sluice-lands-on-is-reported-and-never-moved`:
/// a worktree that has checked out a branch sluice lands on, by its
/// records or by a gate its policy gives it, is named in overview's
/// `sessions[]`, in `sluice status` and by `sluice protect`'s output; a
/// detached one and one on a branch of its own are not, and the landing
/// goes through.
#[test]
fn a_worktree_holding_a_branch_sluice_lands_on_is_warned_of() {
    let f = setup();
    let other = "bolt/no-records";
    f.world.init(other, &[(".config/sluice.toml", POLICY)]);
    f.world.check_out("/w/main-like", Some(BRANCH));
    f.world.check_out("/w/bolt", Some(other));
    f.world.check_out("/w/view", Some(BRANCH));
    f.world.check_out("/w/view", None);
    work(
        &f,
        "unit/mine",
        "agent-a",
        &[("plugin/lib/plan.py", Some("p2"))],
    );
    f.world.init("unit/mine", &[("plugin/lib/plan.py", "p2")]);
    f.world.check_out("/w/unit", Some("unit/mine"));

    let (code, _) = sluice(&f, &["submit", BRANCH, "--worktree", "unit/mine"]);
    assert_eq!(code, LANDED, "a held branch never stops a landing");

    let (_, json) = sluice(&f, &["overview", "--json"]);
    let v: serde_json::Value = serde_json::from_str(&json).unwrap();
    let held: Vec<(&str, &str)> = v["sessions"]
        .as_array()
        .unwrap()
        .iter()
        .filter_map(|w| Some((w["worktree"].as_str()?, w["holds_queued_branch"].as_str()?)))
        .collect();
    assert_eq!(held, vec![("/w/bolt", other), ("/w/main-like", BRANCH)]);
    assert!(v["sessions"][0].get("ports").is_none());

    let (_, text) = sluice(&f, &["overview"]);
    assert!(
        text.contains(&format!("warning: /w/main-like has {BRANCH} checked out")),
        "{text}"
    );
    assert!(!text.contains("worktrees held"), "{text}");

    let (code, out) = sluice(&f, &["status"]);
    assert_eq!(code, 0);
    assert!(
        out.contains(&format!(
            "warning: /w/main-like has {BRANCH} checked out: sluice moves {BRANCH} under it"
        )),
        "{out}"
    );
    let (_, out) = sluice(&f, &["status", "--json"]);
    let doc: serde_json::Value = serde_json::from_str(&out).unwrap();
    assert_eq!(doc["worktrees"].as_array().unwrap().len(), 2);
}

/// A session's place whose worktree holds a branch sluice lands on carries
/// `holds_queued_branch` on its own entry, not a second one.
#[test]
fn a_held_place_is_one_entry() {
    let f = setup_releasing();
    work(
        &f,
        "unit/a",
        "agent-a",
        &[("plugin/lib/plan.py", Some("p2"))],
    );
    exec(&f, &[BRANCH, "--worktree", "unit/a"]);
    f.world.check_out("unit/a", Some(BRANCH));
    let (_, out) = sluice(&f, &["status", "--json"]);
    let doc: serde_json::Value = serde_json::from_str(&out).unwrap();
    let w = doc["worktrees"].as_array().unwrap();
    assert_eq!(w.len(), 1, "{out}");
    assert_eq!(w[0]["holds_queued_branch"], BRANCH);
    assert!(w[0]["ports"].is_object());
}

/// `sluice` with a pause of the test's own.
fn sluice_with(f: &Fakes, pause: &dyn Pause, args: &[&str]) -> (i32, String) {
    let cli = Cli::try_parse_from(std::iter::once("sluice").chain(args.iter().copied())).unwrap();
    let mut out = Vec::new();
    let host = support::FakeHost::new(f.world.clone(), 0);
    let code = settled(|| run(cli, f.seams(), &host, &(), &(), &f.clock, pause, &mut out)).unwrap();
    (code, String::from_utf8(out).unwrap())
}

/// The combination submission `id` is under test in.
fn tested(f: &Fakes, id: u64) -> sluice_seams::Rev {
    let (_, out) = sluice(f, &["status", &id.to_string(), "--json"]);
    sluice_seams::Rev::new(json(&out)["tested"]["combination"].as_str().unwrap())
}

/// `sluice wait` runs rounds to the outcome, as a waiting submit does; a
/// submission already decided returns at once, and no round runs.
#[test]
fn wait_runs_to_the_outcome() {
    let f = setup();
    work(&f, "unit/a", "agent-a", &[("plugin/a", Some("a"))]);
    sluice(&f, &["submit", BRANCH, "--worktree", "unit/a", "--no-wait"]);
    let (code, out) = sluice(&f, &["wait", "1"]);
    assert_eq!(code, LANDED, "{out}");
    let tip = f.world.tip(BRANCH);
    assert_eq!(out.lines().next(), Some("#1 queued"), "{out}");
    assert!(
        out.ends_with(&format!("passed · landed as {}\n", &tip.0[..7])),
        "{out}"
    );

    work(&f, "unit/b", "agent-b", &[("plugin/b", Some("b"))]);
    sluice(&f, &["submit", BRANCH, "--worktree", "unit/b", "--no-wait"]);
    let (code, out) = sluice(&f, &["wait", "1", "--json"]);
    assert_eq!(code, LANDED);
    assert_eq!(json(&out)["state"], "landed");
    // No round ran: #2 is still queued.
    let (_, out) = sluice(&f, &["status", "2", "--json"]);
    assert_eq!(json(&out)["state"], "queued");
}

/// A report waited on from another worktree names the agent working in
/// the one the submission came from as who moves it on, and sends its
/// reader into no worktree; a step that is the operator's, setting a fail
/// aside, still names the operator.
#[test]
fn a_report_waited_on_elsewhere_names_the_agent_in_the_worktree_it_came_from() {
    let f = setup();
    f.world
        .fails_with("tests:t-batch-cards", "tests/t_cards.py", "broken");
    work(
        &f,
        "unit/a",
        "agent-a",
        &[("tests/t_cards.py", Some("broken"))],
    );
    work(&f, "unit/b", "agent-b", &[("plugin/b", Some("b"))]);
    sluice(&f, &["submit", BRANCH, "--worktree", "unit/a", "--no-wait"]);
    let (code, out) = sluice(&f, &["wait", "1", "--worktree", "unit/b"]);
    assert_eq!(code, FAILED, "{out}");
    assert_eq!(
        out.lines().last(),
        Some("the agent working in unit/a fixes it there and submits again"),
        "{out}"
    );
    for word in ["your worktree", "inside"] {
        assert!(!out.contains(word), "{word}: {out}");
    }

    let f = setup();
    f.world
        .flaky("tests:t-batch-cards", &[Outcome::Fail, Outcome::Pass]);
    work(
        &f,
        "unit/a",
        "agent-a",
        &[("tests/t_cards.py", Some("flaky"))],
    );
    work(&f, "unit/b", "agent-b", &[("plugin/b", Some("b"))]);
    let submit = ["submit", BRANCH, "--worktree", "unit/a", "--no-wait"];
    sluice(&f, &submit);
    assert_eq!(sluice(&f, &["wait", "1", "--worktree", "unit/b"]).0, FAILED);
    sluice(&f, &submit);
    let (code, out) = sluice(&f, &["wait", "2", "--worktree", "unit/b"]);
    assert_eq!(code, FAILED, "{out}");
    for word in ["your worktree", "inside", "set-aside", "operator"] {
        assert!(!out.contains(word), "{word}: {out}");
    }
}

/// A blamed submission's way on, its check read flaky against a fail
/// recorded earlier, names that fail and when it was recorded, and no step
/// of the operator's and no command that sets a result aside.
#[test]
fn a_flaky_reports_way_on_names_no_operators_step() {
    let f = setup();
    f.world
        .flaky("tests:t-batch-cards", &[Outcome::Fail, Outcome::Pass]);
    work(
        &f,
        "unit/a",
        "agent-a",
        &[("tests/t_cards.py", Some("flaky"))],
    );
    let submit = ["submit", BRANCH, "--worktree", "unit/a", "--no-wait"];
    sluice(&f, &submit);
    assert_eq!(sluice(&f, &["wait", "1"]).0, FAILED);
    sluice(&f, &submit);
    let (code, out) = sluice(&f, &["wait", "2"]);
    assert_eq!(code, FAILED, "{out}");
    let (_, json) = sluice(&f, &["status", "2", "--json"]);
    let v: serde_json::Value = serde_json::from_str(&json).unwrap();
    let at = v["failed"][0]["flaky"]["other"]["at"].as_str().unwrap();
    assert!(
        out.contains(&format!("failed on the same inputs at {at}")),
        "{out}"
    );
    let way_on = out.lines().last().unwrap_or_default();
    assert_eq!(
        way_on,
        "the same head lands once a real fix changes what tests:t-batch-cards reads; a fail \
         the host caused, not the test, is a fault of sluice",
        "{out}"
    );
    for word in ["set-aside", "set it aside", "operator"] {
        assert!(!out.contains(word), "{word}: {out}");
    }
}

/// The exits tell a blame, a conflict and a withdrawal apart, for `wait`
/// and a waiting submit alike.
#[test]
fn wait_and_submit_tell_the_outcomes_apart() {
    let f = setup();
    f.world
        .fails_with("tests:t-batch-cards", "tests/t_cards.py", "broken");
    work(
        &f,
        "unit/a",
        "agent-a",
        &[("tests/t_cards.py", Some("broken"))],
    );
    sluice(&f, &["submit", BRANCH, "--worktree", "unit/a", "--no-wait"]);
    let (code, out) = sluice(&f, &["wait", "1"]);
    assert_eq!(code, FAILED, "{out}");
    assert!(out.contains("failed: tests:t-batch-cards"), "{out}");

    work(
        &f,
        "unit/b",
        "agent-b",
        &[("plugin/lib/plan.py", Some("one"))],
    );
    work(
        &f,
        "unit/c",
        "agent-c",
        &[("plugin/lib/plan.py", Some("two"))],
    );
    sluice(&f, &["submit", BRANCH, "--worktree", "unit/b", "--no-wait"]);
    sluice(&f, &["submit", BRANCH, "--worktree", "unit/c", "--no-wait"]);
    let (code, out) = sluice(&f, &["wait", "3", "--json"]);
    assert_eq!(code, CONFLICT, "{out}");
    assert_eq!(json(&out)["state"], "conflict");

    f.world.hold_runs(true);
    work(&f, "unit/d", "agent-d", &[("plugin/d", Some("d"))]);
    sluice(&f, &["submit", BRANCH, "--worktree", "unit/d", "--no-wait"]);
    let withdraw = |n: usize| {
        if n == 1 {
            sluice(&f, &["withdraw", "4"]);
        }
    };
    let pause = Between {
        n: Cell::new(0),
        rounds: 5,
        between: &withdraw,
    };
    let (code, out) = sluice_with(&f, &pause, &["wait", "4", "--json"]);
    assert_eq!(code, sluice::WITHDRAWN, "{out}");
    assert_eq!(json(&out)["state"], "withdrawn");

    work(&f, "unit/e", "agent-e", &[("plugin/e", Some("e"))]);
    let withdraw = |n: usize| {
        if n == 1 {
            sluice(&f, &["withdraw", "5"]);
        }
    };
    let pause = Between {
        n: Cell::new(0),
        rounds: 5,
        between: &withdraw,
    };
    let (code, out) = sluice_with(&f, &pause, &["submit", BRANCH, "--worktree", "unit/e"]);
    assert_eq!(code, sluice::WITHDRAWN, "{out}");
}

/// At its timeout, `wait` returns the record as it stands and exits 5,
/// and the submission stays in the queue; stopped with Ctrl-C, one
/// document still.
#[test]
fn wait_returns_at_its_timeout_with_the_record() {
    let f = setup();
    f.world.hold_runs(true);
    work(&f, "unit/a", "agent-a", &[("plugin/a", Some("a"))]);
    sluice(&f, &["submit", BRANCH, "--worktree", "unit/a", "--no-wait"]);
    let (code, out) = sluice(&f, &["wait", "1", "--timeout", "10s", "--json"]);
    assert_eq!(code, sluice::WAITING, "{out}");
    let v = json(&out);
    assert_eq!(
        (v["id"].as_u64(), v["state"].as_str()),
        (Some(1), Some("testing"))
    );
    let (_, out) = sluice(&f, &["status", "1", "--json"]);
    assert_eq!(json(&out)["state"], "testing");

    let (code, out) = sluice(&f, &["wait", "1", "--timeout", "10s"]);
    assert_eq!(code, sluice::WAITING, "{out}");
    assert!(out.contains(&format!("testing {BRANCH} + #1 · ")), "{out}");
    assert!(out.ends_with("still waiting: sluice wait 1\n"), "{out}");

    let stop = Then(Cell::new(0), |_| false);
    let (code, out) = sluice_with(&f, &stop, &["wait", "1", "--json"]);
    assert_eq!(code, sluice::STOPPED);
    assert_eq!(json(&out)["state"], "testing");
}

/// A wait whose time is up before its first pass, as on a host so busy
/// that its start takes its whole limit, still takes that pass: its round
/// starts the queued submission's run, and out of time its record is as
/// that pass left it, never as it stood before the wait moved anything.
#[test]
fn a_wait_out_of_time_at_its_start_takes_its_first_pass() {
    let f = setup();
    f.world.hold_runs(true);
    work(&f, "unit/a", "agent-a", &[("plugin/a", Some("a"))]);
    sluice(&f, &["submit", BRANCH, "--worktree", "unit/a", "--no-wait"]);
    assert_eq!(state_of(&f, 1), "queued");
    let (code, out) = sluice(&f, &["wait", "1", "--timeout", "0s", "--json"]);
    assert_eq!(code, sluice::WAITING, "{out}");
    assert_eq!(json(&out)["state"], "testing", "{out}");
    assert_eq!(f.world.started().len(), 1, "{out}");
}

/// A branch names this worktree's last submission to it; nothing
/// submitted, or no such submission, is not found.
#[test]
fn wait_finds_what_it_waits_on() {
    let f = setup();
    work(&f, "unit/a", "agent-a", &[("plugin/a", Some("a"))]);
    work(&f, "unit/b", "agent-b", &[("plugin/b", Some("b"))]);
    work(&f, "unit/c", "agent-c", &[("plugin/c", Some("c"))]);
    sluice(&f, &["submit", BRANCH, "--worktree", "unit/a", "--no-wait"]);
    sluice(&f, &["submit", BRANCH, "--worktree", "unit/b", "--no-wait"]);
    let (code, out) = sluice(&f, &["wait", BRANCH, "--worktree", "unit/a", "--json"]);
    assert_eq!(code, LANDED, "{out}");
    assert_eq!(json(&out)["id"], 1);

    let (code, out) = sluice(&f, &["wait", BRANCH, "--worktree", "unit/c", "--json"]);
    assert_eq!(code, FAILED);
    assert_eq!(json(&out)["error"]["kind"], "not_found");
    assert_eq!(
        json(&out)["error"]["message"],
        format!("nothing submitted from unit/c to {BRANCH}")
    );

    let (code, out) = sluice(&f, &["wait", "9999", "--json"]);
    assert_eq!(code, FAILED);
    assert_eq!(json(&out)["error"]["message"], "no submission 9999");
}

/// A pause a wait never takes once a read or a round failed as the forge
/// could not answer: the retry policy read again for it.
struct Unpaused;

impl Pause for Unpaused {
    fn pause(&self) -> bool {
        panic!("the wait paused to read again")
    }
}

/// A round of the host process's whose call the forge could not answer for
/// the retry policy's time is said once on stderr, in its words, and
/// `sluice wait` goes on following: the round after lands the submission,
/// and the wait reports it, exit 0.
#[test]
fn a_round_the_forge_could_not_answer_is_said_once_and_the_wait_goes_on() {
    let err = stderr_said(|| {
        let f = setup();
        work(&f, "unit/a", "agent-a", &[("plugin/a", Some("a"))]);
        sluice(&f, &["submit", BRANCH, "--worktree", "unit/a", "--no-wait"]);
        f.world.unanswer_starts(1);
        let stop = Then(Cell::new(0), |n| n < 40);
        let (code, out) = sluice_with(&f, &stop, &["wait", "1"]);
        assert_eq!(code, LANDED, "{out}");
        let tip = f.world.tip(BRANCH);
        assert!(
            out.ends_with(&format!("passed · landed as {}\n", &tip.0[..7])),
            "{out}"
        );
    });
    let said: Vec<&str> = err
        .lines()
        .filter(|l| l.starts_with(&format!("sluice: {BRANCH}: ")))
        .collect();
    assert_eq!(said.len(), 1, "{err}");
    assert!(said[0].ends_with(": 503 Service Unavailable"), "{err}");
    assert!(!err.contains("could not read #"), "{err}");
}

/// Ctrl-C while a wait's call to a remote is between tries ends the retry
/// policy's pauses, and the call fails as its last try did; the wait stops
/// at once, as a wait stopped by Ctrl-C does, never as one that could not
/// read, and the submission stays queued. cargo-nextest runs the test in a
/// process of its own, which Ctrl-C reaches whole.
#[test]
fn a_wait_stopped_between_tries_is_a_stopped_wait() {
    let f = setup();
    work(&f, "unit/a", "agent-a", &[("plugin/a", Some("a"))]);
    sluice(&f, &["submit", BRANCH, "--worktree", "unit/a", "--no-wait"]);
    f.world.unanswer_starts(1);
    sluice::stop_on_interrupt().unwrap();
    nix::sys::signal::raise(nix::sys::signal::Signal::SIGINT).unwrap();
    let mut waited = None;
    let err = stderr_said(|| waited = Some(sluice_with(&f, &Unpaused, &["wait", "1"])));
    assert!(!err.contains("could not read"), "{err}");
    let (code, out) = waited.unwrap();
    assert_eq!(
        f.world.unanswered_starts_left(),
        0,
        "the round's call was made"
    );
    assert_eq!(code, sluice::STOPPED, "{out}");
    assert!(out.ends_with("still waiting: sluice wait 1\n"), "{out}");
    let (_, out) = sluice(&f, &["status", "1", "--json"]);
    assert!(
        !["failed", "landed", "withdrawn"].contains(&json(&out)["state"].as_str().unwrap()),
        "{out}"
    );
}

/// Pull request 7 into the branch, from any worktree, waiting; its forge
/// answers 5xx to as many finds and follows as each count holds, each as a
/// retry policy spent after five minutes of them answers it. It keeps the
/// subject of each open.
struct Pull7 {
    finds: Cell<usize>,
    follows: Cell<usize>,
    subjects: RefCell<Vec<Option<String>>>,
}

impl Pull7 {
    fn new(finds: usize, follows: usize) -> Pull7 {
        Pull7 {
            finds: Cell::new(finds),
            follows: Cell::new(follows),
            subjects: RefCell::default(),
        }
    }

    /// A read of the pull request, answered 5xx while `left` holds any.
    fn read(left: &Cell<usize>) -> anyhow::Result<()> {
        if left.get() == 0 {
            return Ok(());
        }
        left.set(left.get() - 1);
        let e: anyhow::Error =
            sluice_seams::Unanswered("GET /repos/o/r/pulls/7: 503 Service Unavailable".into())
                .into();
        Err(e.context(sluice::retry::Spent {
            tries: 9,
            lasted: std::time::Duration::from_secs(300),
        }))
    }
}

impl sluice::PullRequests for Pull7 {
    fn branches(&self, _: sluice_core::Seams<'_>) -> anyhow::Result<Vec<String>> {
        Ok(Vec::new())
    }

    fn intake(
        &self,
        _: sluice_core::Seams<'_>,
        _: &dyn sluice_core::Clock,
        _: &str,
    ) -> anyhow::Result<sluice::Intake> {
        Ok(sluice::Intake {
            takes: true,
            asked: true,
            causes: Vec::new(),
        })
    }

    fn open(
        &self,
        _: sluice_core::Seams<'_>,
        _: &dyn sluice_core::Clock,
        _: &sluice_core::SubmitHead,
        _: &str,
        subject: Option<&str>,
        _: i64,
    ) -> anyhow::Result<Result<sluice::Opened, sluice_core::SubmitRefusal>> {
        self.subjects.borrow_mut().push(subject.map(String::from));
        Ok(Ok(sluice::Opened {
            number: 7,
            said: "opened #7".into(),
            copy: None,
            submission: None,
        }))
    }

    fn find(
        &self,
        _: sluice_core::Seams<'_>,
        _: &dyn sluice_core::Clock,
        _: &str,
        _: &str,
    ) -> anyhow::Result<Option<u64>> {
        Pull7::read(&self.finds)?;
        Ok(Some(7))
    }

    /// Pull request 7 is into the branch, and no other is.
    fn holds(
        &self,
        _: sluice_core::Seams<'_>,
        _: &dyn sluice_core::Clock,
        branch: &str,
        n: u64,
    ) -> anyhow::Result<bool> {
        Ok(branch == BRANCH && n == 7)
    }

    fn follow(
        &self,
        _: sluice_core::Seams<'_>,
        _: &dyn sluice_core::Clock,
        _: &str,
        _: u64,
    ) -> anyhow::Result<sluice::Followed> {
        Pull7::read(&self.follows)?;
        Ok(sluice::Followed::Open {
            title: "waiting".into(),
            lines: Vec::new(),
            taken_in_by: None,
            queue: None,
            submission: None,
            names: Default::default(),
            head: None,
            draft: false,
        })
    }
}

/// The branch, taking pull requests.
fn pulls_setup() -> Fakes {
    let f = Fakes::new();
    // A signer named, so `bolt/*`'s records are kept on its remote and the
    // host that keeps it takes its pull requests in.
    let policy = "[signers.a]\nssh = \".config/sluice.signers\"\n\n".to_string()
        + &POLICY
            .replace(
                "[branches.\"bolt/*\"]\n",
                "[branches.\"bolt/*\"]\nremote = \"origin\"\n",
            )
            .replace(
                "trust = [\"open\", \"sandbox\", \"container\"]\n",
                "trust = [\"a\"]\n",
            )
        + "\n[branches.\"bolt/*\".pull_requests]\n";
    f.world.init(
        BRANCH,
        &[(".config/sluice.toml", &policy), ("plugin/a", "a")],
    );
    f.world.task("plugin:test", "plugin/");
    f
}

/// `sluice <args>` over the fakes, its pull requests from `pulls`.
fn sluice_pulls(
    f: &Fakes,
    pulls: &dyn sluice::PullRequests,
    pause: &dyn Pause,
    args: &[&str],
) -> (i32, String) {
    let cli = Cli::try_parse_from(std::iter::once("sluice").chain(args.iter().copied())).unwrap();
    let mut out = Vec::new();
    let host = support::FakeHost::new(f.world.clone(), 0);
    let code =
        settled(|| run(cli, f.seams(), &host, &(), pulls, &f.clock, pause, &mut out)).unwrap();
    (code, String::from_utf8(out).unwrap())
}

/// A pull request's subject is one line. An empty one, or one of two
/// lines, is a command line sluice cannot read, which pushes, opens and
/// queues nothing.
#[test]
fn a_subject_is_one_line() {
    let f = pulls_setup();
    work(&f, "unit/b1", "agent-1", &[("plugin/one", Some("1"))]);
    let pulls = Pull7::new(0, 0);
    let one = ["--worktree", "unit/b1", "--subject"];
    for (subject, why) in [
        ("", "--subject is empty"),
        ("  ", "--subject is empty"),
        ("one\ntwo", "a subject is one line"),
        ("one\r\ntwo", "a subject is one line"),
    ] {
        let args = [&["submit", BRANCH][..], &one, &[subject]].concat();
        let (code, out) = sluice_pulls(&f, &pulls, &Rounds(Cell::new(0)), &args);
        assert_eq!(code, sluice::USAGE, "{args:?}: {out}");
        assert!(out.contains(why), "{args:?}: {out}");
    }
    assert!(pulls.subjects.borrow().is_empty());
    assert!(queued(&f).is_empty());
}

/// A group takes one subject per worktree, in their order, or none; one
/// subject for two worktrees, or any other count, is refused before
/// anything is pushed, opened or queued, saying what to give.
#[test]
fn one_subject_for_two_worktrees_is_refused() {
    let give = "give one --subject per --worktree, in their order, or none";
    for f in [setup(), pulls_setup()] {
        work(&f, "unit/b1", "agent-1", &[("plugin/one", Some("1"))]);
        work(&f, "unit/b2", "agent-2", &[("plugin/two", Some("2"))]);
        let pulls = Pull7::new(0, 0);
        let two = ["--worktree", "unit/b1", "--worktree", "unit/b2"];
        for (args, said) in [
            (
                [&two[..], &["--subject", "Both"]].concat(),
                "1 subject for 2 worktrees",
            ),
            (
                [
                    &two[..],
                    &["--subject", "a", "--subject", "b", "--subject", "c"],
                ]
                .concat(),
                "3 subjects for 2 worktrees",
            ),
            (
                vec!["--worktree", "unit/b1", "--subject", "a", "--subject", "b"],
                "2 subjects for 1 worktree",
            ),
        ] {
            let args = [&["submit", BRANCH, "--no-wait"][..], &args].concat();
            let (code, out) = sluice_pulls(&f, &pulls, &Rounds(Cell::new(0)), &args);
            assert_eq!(code, sluice::USAGE, "{args:?}: {out}");
            assert_eq!(out, format!("sluice submit: {said}; {give}\n"), "{args:?}");
        }
        assert!(pulls.subjects.borrow().is_empty());
        assert!(queued(&f).is_empty());
    }
}

/// The subject reaches the pull request a submit opens, as written; a
/// submit with none gives none.
#[test]
fn a_subject_is_handed_to_the_pull_request_opened() {
    let f = pulls_setup();
    work(&f, "unit/b1", "agent-1", &[("plugin/one", Some("1"))]);
    let pulls = Pull7::new(0, 0);
    let submit = |rest: &[&str]| {
        let args = [
            &["submit", BRANCH, "--worktree", "unit/b1", "--no-wait"][..],
            rest,
        ]
        .concat();
        let (code, out) = sluice_pulls(&f, &pulls, &Rounds(Cell::new(0)), &args);
        assert_eq!(code, 0, "{out}");
    };
    submit(&["--subject", "Batch review cards"]);
    submit(&[]);
    assert_eq!(
        *pulls.subjects.borrow(),
        [Some("Batch review cards".to_string()), None]
    );
}

/// A subject titles what a submit opens: neither a forecast nor a
/// worktree's status takes one.
#[test]
fn a_subject_takes_neither_check_nor_status() {
    for flag in ["--check", "--status"] {
        let e =
            Cli::try_parse_from(["sluice", "submit", BRANCH, "--subject", "x", flag]).unwrap_err();
        assert_eq!(e.kind(), clap::error::ErrorKind::ArgumentConflict);
        let said = e.to_string();
        assert!(said.contains("--subject") && said.contains(flag), "{said}");
    }
}

/// Following a pull request, a find or a follow the forge could not
/// answer for the retry policy's time ends `sluice wait` and a waiting
/// submit at once: each says it could not read the pull request, with how
/// long it was tried, and exits 3, never that it closed or failed, and
/// never reads again of its own.
#[test]
fn following_a_pull_request_the_forge_could_not_answer_says_it_could_not_read() {
    let f = pulls_setup();
    let (code, out) = sluice_pulls(&f, &Pull7::new(0, 1), &Unpaused, &["wait", BRANCH]);
    assert_eq!(code, sluice::INTERNAL, "{out}");
    assert_eq!(
        out,
        format!("could not read #7: sluice wait {BRANCH} --pull-request 7\n")
    );
    let (code, out) = sluice_pulls(
        &f,
        &Pull7::new(0, 1),
        &Unpaused,
        &["wait", BRANCH, "--json"],
    );
    assert_eq!(code, sluice::INTERNAL, "{out}");
    let v = json(&out);
    assert_eq!(v["error"]["kind"], "internal");
    assert_eq!(
        v["error"]["next"],
        serde_json::json!([format!("sluice wait {BRANCH} --pull-request 7")])
    );
    let message = v["error"]["message"].as_str().unwrap();
    assert_eq!(
        message,
        "could not read #7 for 5m00s, so whether it landed is not known: \
         GET /repos/o/r/pulls/7: 503 Service Unavailable"
    );

    work(&f, "unit/a", "agent-a", &[("plugin/a", Some("b"))]);
    let (code, out) = sluice_pulls(
        &f,
        &Pull7::new(0, 1),
        &Unpaused,
        &["submit", BRANCH, "--worktree", "unit/a"],
    );
    assert_eq!(code, sluice::INTERNAL, "{out}");
    assert_eq!(
        out,
        format!("opened #7\ncould not read #7: sluice wait {BRANCH} --pull-request 7\n")
    );

    let (code, out) = sluice_pulls(
        &f,
        &Pull7::new(1, 0),
        &Unpaused,
        &["wait", BRANCH, "--worktree", "unit/a"],
    );
    assert_eq!(code, sluice::INTERNAL, "{out}");
    assert_eq!(
        out,
        format!(
            "could not read the pull request from unit/a into {BRANCH}: sluice wait {BRANCH}\n"
        )
    );
}

/// `a-pull-requests-wait-is-named-by-its-number`: a wait that could not
/// read its pull request names itself again. `sluice wait <branch> --json`
/// in a worktree whose request it finds, every follow of it answered as a
/// forge that could not answer, names as the command to run again the wait
/// that follows the request by its number, never `sluice wait <branch>`,
/// which reads the folder it runs in.
#[test]
fn a_pull_requests_wait_that_could_not_read_names_itself_again() {
    let f = pulls_setup();
    work(&f, "unit/a", "agent-a", &[("plugin/a", Some("b"))]);
    let (code, out) = sluice_pulls(
        &f,
        &Pull7::new(0, usize::MAX),
        &Unpaused,
        &["wait", BRANCH, "--worktree", "unit/a", "--json"],
    );
    assert_eq!(code, sluice::INTERNAL, "{out}");
    let v = json(&out);
    assert_eq!(v["error"]["kind"], "internal", "{out}");
    assert_eq!(
        v["error"]["next"],
        serde_json::json!([format!("sluice wait {BRANCH} --pull-request 7")]),
        "{out}"
    );
}

/// `a-pull-requests-wait-is-named-by-its-number`: a pull request is into a
/// branch, so `--pull-request` with a submission's number as the target is
/// a command line sluice cannot read, and it follows nothing.
#[test]
fn a_wait_by_pull_request_with_a_number_exits_64() {
    let f = pulls_setup();
    let pulls = Pull7::new(0, 0);
    let wait = ["wait", "12", "--pull-request", "12"];
    for args in [wait.to_vec(), [&wait[..], &["--json"]].concat()] {
        let (code, out) = sluice_pulls(&f, &pulls, &Unpaused, &args);
        assert_eq!(code, sluice::USAGE, "{args:?}: {out}");
        assert_eq!(
            out,
            "sluice wait: --pull-request names a pull request into a branch, as sluice wait \
             <branch> --pull-request <n>\n",
            "{args:?}"
        );
    }
}

/// `a-pull-requests-wait-is-named-by-its-number`: every follow of pull
/// request 7 fails as a forge that could not answer does, and `sluice wait
/// <branch> --pull-request 7` exits 3, naming itself as the command to run
/// again, in words and as the error document's `next`.
#[test]
fn a_wait_by_pull_request_that_could_not_read_names_itself_again() {
    let f = pulls_setup();
    let wait = ["wait", BRANCH, "--pull-request", "7"];
    let again = format!("sluice wait {BRANCH} --pull-request 7");
    let (code, out) = sluice_pulls(&f, &Pull7::new(0, usize::MAX), &Unpaused, &wait);
    assert_eq!(code, sluice::INTERNAL, "{out}");
    assert_eq!(out, format!("could not read #7: {again}\n"));
    let args = [&wait[..], &["--json"]].concat();
    let (code, out) = sluice_pulls(&f, &Pull7::new(0, usize::MAX), &Unpaused, &args);
    assert_eq!(code, sluice::INTERNAL, "{out}");
    let v = json(&out);
    assert_eq!(v["error"]["kind"], "internal", "{out}");
    assert_eq!(v["error"]["next"], serde_json::json!([again]), "{out}");
}

/// `a-pull-requests-wait-is-named-by-its-number`: `sluice wait --help`
/// gives the wait by pull request among its examples, exit 1 for no such
/// pull request into the branch, and exit 64 for `--pull-request` with a
/// submission's number.
#[test]
fn wait_help_names_a_wait_by_pull_request() {
    let help = Cli::try_parse_from(["sluice", "wait", "--help"])
        .unwrap_err()
        .to_string();
    for said in [
        "$ sluice wait main --pull-request 41   pull request 41 into main, from any folder",
        "every branch read; or no such pull\n       request into the branch",
        "each branch is named; or\n       --pull-request with a submission's number",
    ] {
        assert!(help.contains(said), "{said:?} in {help}");
    }
}

/// A waiting command says its combination's progress each time the count
/// ended or the tasks running move, never at every round.
#[test]
fn wait_says_progress_when_it_moves() {
    use sluice_seams::{TaskProgress, TaskState};
    let f = setup();
    f.world.hold_runs(true);
    work(&f, "unit/a", "agent-a", &[("plugin/a", Some("a"))]);
    sluice(&f, &["submit", BRANCH, "--worktree", "unit/a", "--no-wait"]);
    let task = |target: &str, state: TaskState| TaskProgress {
        target: target.into(),
        state,
        started: None,
        ended: None,
        exit: state.ended().then_some(0),
    };
    let between = |n: usize| match n {
        1 => f.world.says_tasks(
            &tested(&f, 1),
            &[
                task("a:test", TaskState::Running),
                task("b:test", TaskState::Waiting),
            ],
        ),
        3 => f.world.says_tasks(
            &tested(&f, 1),
            &[
                task("a:test", TaskState::Passed),
                task("b:test", TaskState::Running),
            ],
        ),
        5 => {
            f.world.hold_runs(false);
            f.world.complete_all();
        }
        _ => {}
    };
    let pause = Between {
        n: Cell::new(0),
        rounds: 10,
        between: &between,
    };
    let (code, out) = sluice_with(&f, &pause, &["wait", "1"]);
    assert_eq!(code, LANDED, "{out}");
    let said: Vec<&str> = out
        .lines()
        .filter(|l| l.starts_with(&format!("testing {BRANCH} + #1 · ")))
        .filter(|l| !l.contains(" tasks to run, "))
        .collect();
    assert_eq!(said.len(), 3, "{out}");
    assert!(
        said[1].contains(" · 0/2 tasks · running a:test · "),
        "{out}"
    );
    assert!(
        said[2].contains(" · 1/2 tasks · running b:test · "),
        "{out}"
    );
}

// ---------------------------------------------------------------------------
// A checkout held because its release failed
// ---------------------------------------------------------------------------

const RELEASE_FAILS: &str = "usage: scripts/preview up";

/// A submission landed while every release fails, and rounds until its
/// checkout is held; the checkout's name.
fn held_checkout(f: &Fakes) -> String {
    f.world.release_fails(Some(RELEASE_FAILS));
    work(
        f,
        "unit/a",
        "agent-a",
        &[("plugin/lib/plan.py", Some("p2"))],
    );
    let (code, out) = sluice(f, &["submit", BRANCH, "--worktree", "unit/a"]);
    assert_eq!(code, LANDED, "{out}");
    for _ in 0..4 {
        sluice(f, &["step", BRANCH]);
    }
    let place = format!("sluice/try/{BRANCH}/1");
    assert!(f.world.live_places().contains(&place));
    place
}

/// `a-failed-release-holds-its-place-and-never-its-branch`: `sluice release
/// <name>` runs a held checkout's release once more: failing again, it
/// exits 1 saying what failed and the checkout stays; once it succeeds,
/// the checkout is gone.
#[test]
fn release_by_name_releases_a_held_checkout() {
    let f = setup();
    let place = held_checkout(&f);
    let tries = f.world.release_attempts().len();

    let (code, out) = sluice(&f, &["release", &place]);
    assert_eq!(code, FAILED, "{out}");
    assert!(
        out.starts_with(&format!("could not release {place}: ")) && out.contains(RELEASE_FAILS),
        "{out}"
    );
    assert!(out.contains("--accept-failure"), "{out}");
    assert_eq!(f.world.release_attempts().len(), tries + 1);
    assert!(f.world.live_places().contains(&place));

    f.world.release_fails(None);
    let (code, out) = sluice(&f, &["release", &place, "--json"]);
    assert_eq!(code, LANDED, "{out}");
    assert_eq!(
        json(&out),
        serde_json::json!({"place": place, "released": true, "accepted": false, "failed": null})
    );
    assert!(!f.world.live_places().contains(&place));
}

/// `--accept-failure` frees a held checkout with no release run.
#[test]
fn release_accepting_the_failure_frees_a_held_checkout() {
    let f = setup();
    let place = held_checkout(&f);
    let tries = f.world.release_attempts().len();
    let (code, out) = sluice(&f, &["release", &place, "--accept-failure"]);
    assert_eq!(code, LANDED, "{out}");
    assert_eq!(
        out,
        format!(
            "freed {place} without its release command: its runs ended, its checkout removed, its ports free\n"
        )
    );
    assert_eq!(f.world.release_attempts().len(), tries, "its release ran");
    assert_eq!(f.world.freed_places(), std::slice::from_ref(&place));
    assert!(!f.world.live_places().contains(&place));
}

/// A name that names no checkout here is nothing to release.
#[test]
fn release_of_an_unknown_checkout_is_nothing() {
    let f = setup();
    for name in [
        format!("sluice/try/{BRANCH}/7"),
        "sluice/try/nothing".to_string(),
    ] {
        let (code, out) = sluice(&f, &["release", &name]);
        assert_eq!((code, out.as_str()), (LANDED, "nothing to release\n"));
    }
}

/// `a-failed-release-holds-its-place-and-never-its-branch`: a worktree
/// whose release fails exits 1 with what failed and keeps its place;
/// `--accept-failure` then frees the place with no release run and leaves
/// the worktree.
#[test]
fn release_accepting_the_failure_frees_a_worktrees_place() {
    let f = setup_releasing();
    work(
        &f,
        "unit/a",
        "agent-a",
        &[("plugin/lib/plan.py", Some("p2"))],
    );
    exec(&f, &[BRANCH, "--worktree", "unit/a"]);
    f.world.release_fails(Some(RELEASE_FAILS));
    let (code, out) = release(&f, &["--worktree", "unit/a"]);
    assert_eq!(code, FAILED, "{out}");
    assert!(
        out.starts_with("could not release unit/a: ") && out.contains(RELEASE_FAILS),
        "{out}"
    );
    assert_eq!(f.world.adopted_places(), ["session/unit/a"]);

    let (code, out) = release(&f, &["--worktree", "unit/a", "--accept-failure", "--json"]);
    assert_eq!(code, LANDED, "{out}");
    assert_eq!(
        json(&out),
        serde_json::json!({"worktree": "unit/a", "released": true, "accepted": true})
    );
    assert!(f.world.adopted_places().is_empty());
    assert_eq!(f.world.freed_places(), ["session/unit/a"]);
    assert!(f.world.session_releases().is_empty());
    assert!(sluice_seams::Driver::session(&f.driver, "unit/a").is_ok());
    let snap = sluice_seams::State::read(&f.state, BRANCH).unwrap();
    let log = sluice_core::line::Line::read_log(&snap).unwrap();
    assert!(
        log.iter().any(|l| matches!(
            &l.event,
            sluice_core::records::Event::Released { place, accepted: Some(a), .. }
                if place == "session/unit/a" && a.contains(RELEASE_FAILS)
        )),
        "{log:?}"
    );
}

/// The fakes' setup with `release_retries = 1`.
fn setup_one_retry() -> Fakes {
    let f = Fakes::new();
    f.world.init(
        BRANCH,
        &[
            (
                ".config/sluice.toml",
                &format!("{POLICY}release_retries = 1\n"),
            ),
            ("plugin/lib/plan.py", "plan"),
        ],
    );
    f.world.task("plugin:test", "plugin/");
    f
}

/// `a-failed-release-holds-its-place-and-never-its-branch`: a waiting
/// submit says each failed try of a checkout's release and the hold, once,
/// on the round that held it; the waits after say nothing of it. `sluice
/// status <branch>` lists it held with what failed and its tries, and how
/// to release it; `--json` as `held_checkouts`.
#[test]
fn a_waiting_submit_says_a_held_checkout_once() {
    let f = setup_one_retry();
    let first = format!("sluice/try/{BRANCH}/1");
    f.world.place_release_fails(&first, Some(RELEASE_FAILS));
    let mut said = Vec::new();
    for (unit, file) in [("unit/a", "p2"), ("unit/b", "p3"), ("unit/c", "p4")] {
        work(&f, unit, unit, &[("plugin/lib/plan.py", Some(file))]);
        let (code, out) = sluice(&f, &["submit", BRANCH, "--worktree", unit]);
        assert_eq!(code, LANDED, "{out}");
        said.push(out);
    }
    let tried = |out: &str| {
        out.lines()
            .filter(|l| l.starts_with(&format!("could not release {first} (try 1 of 2): ")))
            .count()
    };
    let held = |out: &str| {
        out.lines()
            .filter(|l| l.starts_with(&format!("{first} is held: its release failed 2 times: ")))
            .count()
    };
    assert_eq!(tried(&said[0]), 1, "{}", said[0]);
    assert!(said[0].contains(RELEASE_FAILS), "{}", said[0]);
    assert_eq!(held(&said[1]), 1, "{}", said[1]);
    assert!(
        said[1].contains(&format!(
            "`sluice release {first} --accept-failure` frees it without"
        )),
        "{}",
        said[1]
    );
    assert!(!said[2].contains(&first), "{}", said[2]);
    assert_eq!(
        f.world
            .release_attempts()
            .iter()
            .filter(|p| **p == first)
            .count(),
        2
    );

    let (code, out) = sluice(&f, &["status", BRANCH]);
    assert_eq!(code, 0);
    assert!(
        out.contains("held checkouts, whose release failed:\n"),
        "{out}"
    );
    assert!(
        out.contains(&format!("  {first}  2 tries, held, last at ")),
        "{out}"
    );
    assert!(
        out.contains(&format!(
            "    | the release command of {first} ended exit status: 2: {RELEASE_FAILS}"
        )),
        "{out}"
    );
    assert!(
        out.contains("sluice release <checkout> --accept-failure"),
        "{out}"
    );
    let (_, out) = sluice(&f, &["status", BRANCH, "--json"]);
    let doc = json(&out);
    let held = doc["held_checkouts"]
        .as_array()
        .expect("held checkouts are listed");
    assert_eq!(held.len(), 1, "{doc}");
    assert_eq!(held[0]["place"], first);
    assert_eq!(held[0]["tries"], 2);
    assert_eq!(held[0]["stopped"], true);
    assert!(held[0]["failed"].as_str().unwrap().contains(RELEASE_FAILS));
    assert!(held[0]["at"].is_string());
}

/// `a-place-whose-working-copy-is-gone-is-released-once-and-freed`: a
/// waiting submit says once that a removed worktree was freed and that its
/// stored release ran, or what that release printed when it failed; the
/// waits after say nothing of it and run nothing of it.
#[test]
fn a_waiting_submit_says_a_removed_worktree_was_freed_once() {
    for fails in [false, true] {
        let f = setup_releasing();
        work(
            &f,
            "unit/a",
            "agent-a",
            &[("plugin/lib/plan.py", Some("p2"))],
        );
        exec(&f, &[BRANCH, "--worktree", "unit/a"]);
        f.world.remove_worktree("unit/a");
        if fails {
            f.world
                .place_release_fails("session/unit/a", Some(RELEASE_FAILS));
        }
        work(
            &f,
            "unit/b",
            "agent-b",
            &[("plugin/lib/plan.py", Some("p3"))],
        );
        let (code, out) = sluice(&f, &["submit", BRANCH, "--worktree", "unit/b"]);
        assert_eq!(code, LANDED, "{out}");
        let said = match fails {
            false => GONE.to_string(),
            true => format!(
                "freed unit/a: it no longer exists; its release failed once from its scratch directory: \
                 the release command of session/unit/a ended exit status: 2: {RELEASE_FAILS}; \
                 its runs ended, its ports free"
            ),
        };
        assert_eq!(out.lines().filter(|l| *l == said).count(), 1, "{out}");
        work(
            &f,
            "unit/c",
            "agent-c",
            &[("plugin/lib/plan.py", Some("p4"))],
        );
        let (code, out) = sluice(&f, &["submit", BRANCH, "--worktree", "unit/c"]);
        assert_eq!(code, LANDED, "{out}");
        assert!(!out.contains("unit/a"), "{out}");
        assert!(f.world.session_releases().is_empty());
        assert_eq!(f.world.gone_releases(), ["session/unit/a"]);
    }
}

/// `sluice status` marks a worktree whose release failed, with what
/// failed, until it is released or its failure accepted.
#[test]
fn status_marks_a_worktree_whose_release_failed() {
    let f = setup_releasing();
    work(
        &f,
        "unit/a",
        "agent-a",
        &[("plugin/lib/plan.py", Some("p2"))],
    );
    exec(&f, &[BRANCH, "--worktree", "unit/a"]);
    f.world.release_fails(Some(RELEASE_FAILS));
    release(&f, &["--worktree", "unit/a"]);
    let (_, out) = sluice(&f, &["status"]);
    assert!(
        out.contains("    its release failed (1 try): sluice release runs it again"),
        "{out}"
    );
    assert!(out.contains(RELEASE_FAILS), "{out}");
    let (_, out) = sluice(&f, &["status", "--json"]);
    let doc = json(&out);
    let failed = &doc["worktrees"][0]["release_failed"];
    assert_eq!(failed["tries"], 1, "{doc}");
    assert_eq!(failed["stopped"], true, "{doc}");
}

/// The lines of `text` from the one that starts with `head` on.
fn from_line<'a>(text: &'a str, head: &str) -> Vec<&'a str> {
    text.lines().skip_while(|l| !l.starts_with(head)).collect()
}

/// `a-failed-release-holds-its-place-and-never-its-branch`: `sluice
/// overview` says nothing of a checkout its next round tries again, which
/// `--json` lists with `stopped` false; once its tries are spent it names
/// it under its branch's line, with the last line of what failed and the
/// two commands, and `--json` lists it held.
#[test]
fn overview_names_a_held_checkout_under_its_branch() {
    let f = setup_one_retry();
    let first = format!("sluice/try/{BRANCH}/1");
    f.world.place_release_fails(&first, Some(RELEASE_FAILS));
    work(
        &f,
        "unit/a",
        "unit/a",
        &[("plugin/lib/plan.py", Some("p2"))],
    );
    let (code, out) = sluice(&f, &["submit", BRANCH, "--worktree", "unit/a"]);
    assert_eq!(code, LANDED, "{out}");

    let (_, text) = sluice(&f, &["overview"]);
    assert!(!text.contains(&first), "{text}");
    let (_, out) = sluice(&f, &["status", BRANCH]);
    assert!(out.contains("tried again by the next round"), "{out}");
    let (_, out) = sluice(&f, &["overview", "--json"]);
    let held = &json(&out)["branches"][0]["held_checkouts"];
    assert_eq!(held[0]["place"], first, "{held}");
    assert_eq!(held[0]["stopped"], false, "{held}");
    assert_eq!(held[0]["tries"], 1, "{held}");

    work(
        &f,
        "unit/b",
        "unit/b",
        &[("plugin/lib/plan.py", Some("p3"))],
    );
    let (code, out) = sluice(&f, &["submit", BRANCH, "--worktree", "unit/b"]);
    assert_eq!(code, LANDED, "{out}");
    let (_, text) = sluice(&f, &["overview"]);
    let lines = from_line(&text, &format!("{BRANCH} at "));
    assert!(
        lines[1].starts_with(&format!("  {first} is held: its release failed 2 times: "))
            && lines[1].ends_with(RELEASE_FAILS),
        "{text}"
    );
    assert_eq!(
        lines[2],
        format!(
            "    sluice release {first} runs it again; \
             sluice release {first} --accept-failure frees it without"
        ),
        "{text}"
    );
    let (_, out) = sluice(&f, &["overview", "--json"]);
    let doc = json(&out);
    let held = doc["branches"][0]["held_checkouts"]
        .as_array()
        .expect("held checkouts are listed");
    assert_eq!(held.len(), 1, "{doc}");
    assert_eq!(held[0]["place"], first);
    assert_eq!(held[0]["tries"], 2);
    assert_eq!(held[0]["stopped"], true);
    assert!(held[0]["failed"].as_str().unwrap().contains(RELEASE_FAILS));
    assert!(held[0]["at"].is_string());
    assert!(held[0].get("host").is_none(), "{doc}");
}

/// A worktree `unit/a` of `BRANCH` whose `sluice release` failed once,
/// which holds it, and its path as the overview names it.
fn held_worktree(f: &Fakes) -> String {
    work(
        f,
        "unit/a",
        "agent-a",
        &[("plugin/lib/plan.py", Some("p2"))],
    );
    exec(f, &[BRANCH, "--worktree", "unit/a"]);
    f.world.release_fails(Some(RELEASE_FAILS));
    release(f, &["--worktree", "unit/a"]);
    f.world.release_fails(None);
    let (_, out) = sluice(f, &["overview", "--json"]);
    let doc = json(&out);
    assert_eq!(
        doc["sessions"][0]["release_failed"]["stopped"], true,
        "{doc}"
    );
    doc["sessions"][0]["worktree"].as_str().unwrap().to_string()
}

/// A held worktree is named under its branch's line, with what failed and
/// `sluice release --worktree <path>`.
#[test]
fn overview_names_a_held_worktree_under_its_branch() {
    let f = setup_releasing();
    work(
        &f,
        "unit/b",
        "agent-b",
        &[("plugin/lib/plan.py", Some("p3"))],
    );
    let (code, out) = sluice(&f, &["submit", BRANCH, "--worktree", "unit/b"]);
    assert_eq!(code, LANDED, "{out}");
    let path = held_worktree(&f);
    let (_, text) = sluice(&f, &["overview"]);
    let lines = from_line(&text, &format!("{BRANCH} at "));
    assert!(
        lines[1].starts_with(&format!(
            "  worktree {path} is held: its release failed once: "
        )) && lines[1].ends_with(RELEASE_FAILS),
        "{text}"
    );
    assert_eq!(
        lines[2],
        format!(
            "    sluice release --worktree {path} runs it again; \
             sluice release --worktree {path} --accept-failure frees it without"
        ),
        "{text}"
    );
    assert!(!text.contains("no records"), "{text}");
}

/// A held worktree of a branch with no records is named under a line of
/// its own for that branch.
#[test]
fn overview_names_a_held_worktree_of_a_branch_with_no_records() {
    let f = setup_releasing();
    let path = held_worktree(&f);
    let (code, text) = sluice(&f, &["overview"]);
    assert_eq!(code, 0);
    let lines = from_line(&text, &format!("{BRANCH} · no records"));
    assert!(lines.len() > 2, "{text}");
    assert!(
        lines[1].starts_with(&format!("  worktree {path} is held: ")),
        "{text}"
    );
    assert!(
        lines[2].starts_with(&format!(
            "    sluice release --worktree {path} runs it again"
        )),
        "{text}"
    );
}

// ---------------------------------------------------------------------------
// A branch read without its last landing is held
// ---------------------------------------------------------------------------

/// Land one submission on `BRANCH`, then have the branch read at the
/// revision it was made at: that revision, and the landing it lacks.
fn read_behind(f: &Fakes) -> (String, String) {
    let made = f.world.tip(BRANCH);
    work(f, "unit/a", "agent-a", &[("plugin/a", Some("a"))]);
    let (code, out) = sluice(f, &["submit", BRANCH, "--worktree", "unit/a"]);
    assert_eq!(code, LANDED, "{out}");
    let landing = f.world.tip(BRANCH);
    f.world.set_branch(BRANCH, &made);
    (made.0, landing.0)
}

/// `sluice-branch-exits-0-1-or-2`: `sluice branch accept` exits 0 when
/// recorded, 1 for no such branch and 2 on a refusal, naming it, as create
/// and delete do.
#[test]
fn branch_accept_exits_as_create_and_delete() {
    let f = setup();
    let (made, landing) = read_behind(&f);
    f.world
        .set_branch(BRANCH, &sluice_seams::Rev::new(landing.clone()));
    assert_eq!(
        sluice(&f, &["branch", "accept", BRANCH, &landing]),
        (
            CONFLICT,
            format!(
                "refused: {BRANCH} is not held; it reads {landing}, which holds its last landing\n"
            )
        )
    );
    f.world
        .set_branch(BRANCH, &sluice_seams::Rev::new(made.clone()));
    sluice(&f, &["step", BRANCH]);
    assert_eq!(
        sluice(&f, &["branch", "accept", BRANCH, &landing]),
        (
            CONFLICT,
            format!("refused: {BRANCH} is held at {made}, not at {landing}\n")
        )
    );
    let (code, out) = sluice(&f, &["branch", "accept", BRANCH, &landing, "--json"]);
    assert_eq!(code, CONFLICT);
    assert_eq!(
        json(&out),
        serde_json::json!({"error": {
            "kind": "refused",
            "message": format!("{BRANCH} is held at {made}, not at {landing}"),
            "next": [format!("sluice status {BRANCH}")],
        }})
    );
    assert_eq!(
        sluice(&f, &["branch", "accept", "bolt/none", &made]),
        (FAILED, "no branch bolt/none\n".to_string())
    );

    let (code, out) = sluice(&f, &["branch", "accept", BRANCH, &made[..7], "--json"]);
    assert_eq!(code, 0, "{out}");
    assert_eq!(
        json(&out),
        serde_json::json!({ "branch": BRANCH, "accepted": made, "lacked": landing })
    );
    assert_eq!(
        sluice(&f, &["step", BRANCH]),
        (0, format!("{BRANCH}: stepped\n"))
    );
}

#[test]
fn branch_accept_says_what_it_recorded() {
    let f = setup();
    let (made, landing) = read_behind(&f);
    sluice(&f, &["step", BRANCH]);
    assert_eq!(
        sluice(&f, &["branch", "accept", BRANCH, &made]),
        (
            0,
            format!(
                "accepted {BRANCH} at {made}, which lacks the landing {landing}; \
                 the next round forms the queue on it\n"
            )
        )
    );
}

/// The line a held branch is said with.
fn held_text(read: &str, lacks: &str) -> String {
    format!(
        "held: {BRANCH} reads {}, which lacks the landing {}; put the landing back on \
         {BRANCH}, or run sluice branch accept {BRANCH} {}",
        &read[..7],
        &lacks[..7],
        &read[..7]
    )
}

/// `a-round-forms-nothing-on-a-revision-that-lacks-the-last-landing`:
/// `sluice step` says the branch is held, with both revisions and the two
/// ways out; under `--json`, the outcome `held` and the hold.
#[test]
fn step_says_a_branch_is_held() {
    let f = setup();
    let (made, landing) = read_behind(&f);
    assert_eq!(
        sluice(&f, &["step", BRANCH]),
        (0, format!("{}\n", held_text(&made, &landing)))
    );
    let (code, out) = sluice(&f, &["step", BRANCH, "--json"]);
    assert_eq!(code, 0);
    let v = json(&out);
    assert_eq!(v["outcome"], "held");
    assert_eq!(
        (&v["held"]["read"], &v["held"]["lacks"]),
        (&serde_json::json!(made), &serde_json::json!(landing))
    );
    assert!(v["held"]["since"].is_string());
}

/// `sluice run` says a hold once, not on every pass, and again for another
/// revision read lacking the landing.
#[test]
fn run_says_a_hold_once() {
    let f = setup();
    let (made, landing) = read_behind(&f);
    work(&f, "unit/b", "agent-b", &[("plugin/b", Some("b"))]);
    sluice(&f, &["submit", BRANCH, "--worktree", "unit/b", "--no-wait"]);
    // Read at another revision lacking it after the second pass.
    let beside = f.world.work(
        &sluice_seams::Rev::new(made.clone()),
        &[("plugin/c", Some("c"))],
    );
    let world = f.world.clone();
    let at = beside.clone();
    let pause = Then(Cell::new(0), move |n| {
        if n == 2 {
            world.set_branch(BRANCH, &at);
        }
        true
    });
    let (code, out) = sluice_with(&f, &pause, &["run", "--rounds", "5"]);
    assert_eq!(code, 0);
    let held: Vec<&str> = out.lines().filter(|l| l.starts_with("held: ")).collect();
    assert_eq!(
        held,
        [held_text(&made, &landing), held_text(&beside.0, &landing)],
        "{out}"
    );
}

/// `sluice status <branch>` and `sluice overview` show the hold above the
/// queue, and under `held` in JSON, for as long as it lasts.
#[test]
fn status_and_overview_show_a_hold_while_it_lasts() {
    let f = setup();
    let (made, landing) = read_behind(&f);
    work(&f, "unit/b", "agent-b", &[("plugin/b", Some("b"))]);
    sluice(&f, &["submit", BRANCH, "--worktree", "unit/b", "--no-wait"]);
    sluice(&f, &["step", BRANCH]);
    let held = held_text(&made, &landing);

    let (code, out) = sluice(&f, &["status", BRANCH]);
    assert_eq!(code, 0);
    let lines: Vec<&str> = out.lines().collect();
    assert_eq!(
        lines,
        [
            format!(
                "{BRANCH} at {} · 1 in the queue · testing 0 at once (up to 4)",
                &landing[..7]
            ),
            HOME.to_string(),
            held.clone(),
            "  #2 unit/b  queued    agent-b  unit/b".to_string(),
            format!("1 no longer in the queue: sluice status {BRANCH} --all"),
            // #1's landing, which nobody confirmed.
            "OWED".to_string(),
            "  unit/a · never confirmed".to_string(),
            "    1:landed #1  owed until 2026-10-18T09:00:20Z · handed over by notice at \
             2026-10-11T09:00:21Z, wait at 2026-10-11T09:00:26Z"
                .to_string(),
            "confirm one with: sluice confirm <key>, in its worktree, or sluice confirm <key> \
             --as operator"
                .to_string(),
        ],
        "{out}"
    );
    let v = json(&sluice(&f, &["status", BRANCH, "--json"]).1);
    assert_eq!(
        (&v["held"]["read"], &v["held"]["lacks"]),
        (&serde_json::json!(made), &serde_json::json!(landing))
    );

    let (_, out) = sluice(&f, &["overview"]);
    let lines: Vec<&str> = out.lines().collect();
    assert!(lines[0].starts_with(&format!("{BRANCH} at ")), "{out}");
    assert_eq!(lines[1], format!("  {held}"), "{out}");
    let v = json(&sluice(&f, &["overview", "--json"]).1);
    assert_eq!(v["branches"][0]["held"]["read"], serde_json::json!(made));
    assert_eq!(
        v["branches"][0]["held"]["lacks"],
        serde_json::json!(landing)
    );

    // The landing is put back: the next round ends the hold.
    f.world.set_branch(BRANCH, &sluice_seams::Rev::new(landing));
    sluice(&f, &["step", BRANCH]);
    let (_, out) = sluice(&f, &["status", BRANCH]);
    assert!(!out.contains("held: "), "{out}");
    let v = json(&sluice(&f, &["status", BRANCH, "--json"]).1);
    assert!(v["held"].is_null(), "{v}");
    let v = json(&sluice(&f, &["overview", "--json"]).1);
    assert!(v["branches"][0].get("held").is_none(), "{v}");
}

/// satisfies: settings-check, "Status": a branch that waits on a check
/// nothing gives says the gate, the entry, the submissions that wait and
/// what lets them land, in one line and under `gate_held` in JSON, for as
/// long as it waits.
#[test]
fn status_names_the_gate_and_the_entry_a_branch_waits_on() {
    let f = setup();
    let wants = POLICY.replace("[\"#gate\"]", "[\"#gate\", \"#gone\"]");
    f.world.hand_commit(BRANCH, &[(POLICY_PATH, Some(&wants))]);
    work(&f, "unit/a", "agent-a", &[("plugin/a", Some("a"))]);
    work(&f, "unit/b", "agent-b", &[("plugin/b", Some("b"))]);
    for unit in ["unit/a", "unit/b"] {
        sluice(&f, &["submit", BRANCH, "--worktree", unit, "--no-wait"]);
    }
    for _ in 0..4 {
        sluice(&f, &["step", BRANCH]);
    }
    let (code, out) = sluice(&f, &["status", BRANCH]);
    assert_eq!(code, 0, "{out}");
    let held: Vec<&str> = out.lines().filter(|l| l.starts_with("held: ")).collect();
    let says = format!(
        "held: no task of {BRANCH} has the tag gone, which the gate of bolt/* requires \
         (.config/sluice.toml line 2); nobody is blamed and #1 and #2 wait, and work that \
         adds the task or stops requiring it lands"
    );
    assert_eq!(held, [says], "{out}");
    let v = json(&sluice(&f, &["status", BRANCH, "--json"]).1);
    let held = &v["gate_held"];
    assert_eq!(
        held["entries"],
        serde_json::json!([{"gate": "bolt/*", "entry": "#gone", "line": 2}])
    );
    assert_eq!(held["ids"], serde_json::json!([1, 2]));
    assert_eq!(held["at"], serde_json::json!(f.world.tip(BRANCH)));

    // A push that drops the entry ends it.
    f.world.hand_commit(BRANCH, &[(POLICY_PATH, Some(POLICY))]);
    sluice(&f, &["step", BRANCH]);
    let (_, out) = sluice(&f, &["status", BRANCH]);
    assert!(!out.contains("held: "), "{out}");
    let v = json(&sluice(&f, &["status", BRANCH, "--json"]).1);
    assert!(v["gate_held"].is_null(), "{v}");
}

/// A waiting `sluice wait` and `sluice submit` say a hold once in their
/// text; their `--json` record is the submission's, as before.
#[test]
fn a_waiting_submission_says_its_branchs_hold_once() {
    let f = setup();
    let (made, landing) = read_behind(&f);
    let held = held_text(&made, &landing);
    work(&f, "unit/b", "agent-b", &[("plugin/b", Some("b"))]);
    sluice(&f, &["submit", BRANCH, "--worktree", "unit/b", "--no-wait"]);

    let (code, out) = sluice(&f, &["wait", "2", "--timeout", "10s"]);
    assert_eq!(code, sluice::WAITING, "{out}");
    assert_eq!(out.lines().filter(|l| *l == held).count(), 1, "{out}");
    assert!(out.ends_with("still waiting: sluice wait 2\n"), "{out}");
    let (code, out) = sluice(&f, &["wait", "2", "--timeout", "10s", "--json"]);
    assert_eq!(code, sluice::WAITING, "{out}");
    let v = json(&out);
    assert_eq!(
        (v["id"].as_u64(), v["state"].as_str()),
        (Some(2), Some("queued"))
    );
    assert!(v.get("held").is_none(), "{v}");

    // A waiting submit, stopped after a few rounds.
    work(&f, "unit/c", "agent-c", &[("plugin/c", Some("c"))]);
    let stop = Then(Cell::new(0), |n| n < 4);
    let (code, out) = sluice_with(&f, &stop, &["submit", BRANCH, "--worktree", "unit/c"]);
    assert_eq!(code, sluice::STOPPED, "{out}");
    assert_eq!(out.lines().filter(|l| *l == held).count(), 1, "{out}");
    work(&f, "unit/d", "agent-d", &[("plugin/d", Some("d"))]);
    let stop = Then(Cell::new(0), |n| n < 4);
    let (code, out) = sluice_with(
        &f,
        &stop,
        &["submit", BRANCH, "--worktree", "unit/d", "--json"],
    );
    assert_eq!(code, sluice::STOPPED, "{out}");
    assert_eq!(json(&out)["state"], "queued");
}

/// What `body` says on stderr on this thread, kept as `sluice host` keeps
/// what a read it answers says.
fn stderr_said(body: impl FnOnce()) -> String {
    let ((), lines) = sluice::telemetry::capturing(body);
    lines.iter().map(|l| format!("{l}\n")).collect()
}

/// The lines of `err` saying what failed after a landing.
fn after_the_landing(err: &str) -> Vec<&str> {
    err.lines()
        .filter(|l| l.starts_with("sluice: after the landing: "))
        .collect()
}

/// `a-landing-stands-once-the-branch-holds-its-work`: a release that fails
/// after the landing, in the round a waiting submit ran, leaves the
/// submission landed: the round goes on, so nothing fails after the
/// landing; the failed try is said, then the outcome as for any landing,
/// exit 0. The next round releases the place.
#[test]
fn a_release_failing_after_the_landing_leaves_it_landed() {
    let err = stderr_said(|| {
        let f = setup();
        work(&f, "unit/a", "agent-a", &[("plugin/a", Some("a"))]);
        f.world.fail_next_release();
        let (code, out) = sluice(&f, &["submit", BRANCH, "--worktree", "unit/a"]);
        assert_eq!(code, LANDED, "{out}");
        let tip = f.world.tip(BRANCH);
        assert_eq!(
            outcome(&out).last().copied(),
            Some(format!("passed · landed as {}", &tip.0[..7]).as_str()),
            "{out}"
        );
        let place = format!("sluice/try/{BRANCH}/1");
        assert!(
            out.contains(&format!(
                "could not release {place} (try 1 of 4): the release command of {place} failed\n"
            )),
            "{out}"
        );
        assert_eq!(f.world.live_places().len(), 1);
        sluice(&f, &["step", BRANCH]);
        assert!(f.world.live_places().is_empty());
    });
    assert!(after_the_landing(&err).is_empty(), "{err}");
}

/// `a-landing-stands-once-the-branch-holds-its-work`: pushing the outcome
/// fails after the landing, in the host process's round `sluice wait`
/// follows: landed, exit 0, and nothing said of what failed after it,
/// which is the host process's.
#[test]
fn a_push_failing_after_the_landing_leaves_it_landed() {
    let err = stderr_said(|| {
        let f = setup();
        work(&f, "unit/a", "agent-a", &[("plugin/a", Some("a"))]);
        sluice(&f, &["submit", BRANCH, "--worktree", "unit/a", "--no-wait"]);
        f.world.crash_after_next_notify();
        let (code, out) = sluice(&f, &["wait", "1"]);
        assert_eq!(code, LANDED, "{out}");
        let tip = f.world.tip(BRANCH);
        assert!(
            out.ends_with(&format!("passed · landed as {}\n", &tip.0[..7])),
            "{out}"
        );
    });
    assert!(after_the_landing(&err).is_empty(), "{err}");
}

/// `a-landing-stands-once-the-branch-holds-its-work`: under `--json`, a
/// landing whose release then fails is one document, the submission's
/// record, landed; the failed try is on stderr, and nothing failed
/// the round.
#[test]
fn a_landing_whose_release_fails_is_one_document_under_json() {
    let err = stderr_said(|| {
        let f = setup();
        work(&f, "unit/a", "agent-a", &[("plugin/a", Some("a"))]);
        sluice(&f, &["submit", BRANCH, "--worktree", "unit/a", "--no-wait"]);
        f.world.fail_next_release();
        let (code, out) = sluice(&f, &["wait", "1", "--json"]);
        assert_eq!(code, LANDED, "{out}");
        let v = json(&out);
        assert_eq!(v["state"], "landed");
        assert_eq!(v["landed_as"], f.world.tip(BRANCH).0);
    });
    assert!(after_the_landing(&err).is_empty(), "{err}");
    let place = format!("sluice/try/{BRANCH}/1");
    assert!(
        err.contains(&format!("could not release {place} (try 1 of 4): ")),
        "{err}"
    );
}

/// `a-landing-stands-once-the-branch-holds-its-work`: the host process's
/// round a waiting submit follows moves the branch and fails writing that
/// it landed: the submission is reported landed as the landing's commit,
/// and the next round records it so.
#[test]
fn a_landing_the_round_did_not_record_is_reported_landed() {
    let err = stderr_said(|| {
        let f = setup();
        work(&f, "unit/a", "agent-a", &[("plugin/a", Some("a"))]);
        // Between the submit's rounds, another process records the landing
        // and stops before the move; the submit's next round makes the move,
        // and its write confirming it fails.
        let between = |n: usize| {
            if n == 1 {
                f.world.crash(sluice_fakes::Crash::BeforeMove);
                assert!(f.sluice().step(BRANCH).is_err());
                f.world.crash_next_write();
            }
        };
        let pause = Between {
            n: Cell::new(0),
            rounds: 5,
            between: &between,
        };
        let (code, out) = sluice_with(&f, &pause, &["submit", BRANCH, "--worktree", "unit/a"]);
        assert_eq!(code, LANDED, "{out}");
        let tip = f.world.tip(BRANCH);
        assert!(
            out.ends_with(&format!("passed · landed as {}\n", &tip.0[..7])),
            "{out}"
        );
        let (_, out) = sluice(&f, &["status", "1", "--json"]);
        assert_eq!(json(&out)["state"], "landing");
        sluice(&f, &["step", BRANCH]);
        let (_, out) = sluice(&f, &["status", "1", "--json"]);
        assert_eq!(
            (
                json(&out)["state"].as_str(),
                json(&out)["landed_as"].as_str()
            ),
            (Some("landed"), Some(tip.0.as_str()))
        );
    });
    assert!(after_the_landing(&err).is_empty(), "{err}");
}

/// A round of the host process's that fails before the branch moved is
/// said once on stderr, in its words, and the waiting submit goes on: the
/// submission is not reported landed by it, and the round after, finishing
/// the landing, lands it.
#[test]
fn a_round_failing_before_the_landing_is_said_and_the_wait_goes_on() {
    let err = stderr_said(|| {
        let f = setup();
        work(&f, "unit/a", "agent-a", &[("plugin/a", Some("a"))]);
        let between = |n: usize| {
            if n == 1 {
                f.world.crash(sluice_fakes::Crash::BeforeMove);
            }
        };
        let pause = Between {
            n: Cell::new(0),
            rounds: 5,
            between: &between,
        };
        let (code, out) = sluice_with(&f, &pause, &["submit", BRANCH, "--worktree", "unit/a"]);
        assert_eq!(code, LANDED, "{out}");
        assert_eq!(out.matches("landed as").count(), 1, "{out}");
        let (_, out) = sluice(&f, &["status", "1", "--json"]);
        assert_eq!(json(&out)["state"], "landed");
    });
    let said = err
        .lines()
        .filter(|l| {
            l.starts_with(&format!("sluice: {BRANCH}: ")) && l.contains("crashed before moving")
        })
        .count();
    assert_eq!(said, 1, "{err}");
}

// ---------------------------------------------------------------------------
// A group submit: several heads submitted as one act
// ---------------------------------------------------------------------------

/// The setup's branch, testing only the deepest combination.
fn setup_batched() -> Fakes {
    let f = setup();
    let policy = POLICY.replace("parallel = 4\n", "parallel = 4\nbatch = true\n");
    let tip = f.world.tip(BRANCH);
    let at = f
        .world
        .work(&tip, &[(".config/sluice.toml", Some(&policy))]);
    f.world.set_branch(BRANCH, &at);
    f
}

/// `sluice submit <BRANCH> --worktree <w>...` for `worktrees`, then `rest`.
fn submit_group(f: &Fakes, worktrees: &[&str], rest: &[&str]) -> (i32, String) {
    let mut args = vec!["submit", BRANCH];
    for w in worktrees {
        args.extend(["--worktree", w]);
    }
    args.extend(rest);
    sluice(f, &args)
}

/// The combinations runs were started on, as lists of submissions.
fn tested_combinations(f: &Fakes) -> Vec<Vec<u64>> {
    let snapshot = sluice_seams::State::read(&f.state, BRANCH).unwrap();
    sluice_core::line::Line::read_log(&snapshot)
        .unwrap()
        .into_iter()
        .filter_map(|l| match l.event {
            sluice_core::records::Event::Testing { submissions, .. } => Some(submissions),
            _ => None,
        })
        .collect()
}

/// The submissions in the branch's records, as `status --json` lists them.
fn queued(f: &Fakes) -> Vec<serde_json::Value> {
    let (_, out) = sluice(f, &["status", BRANCH, "--json", "--all"]);
    json(&out)["submissions"]
        .as_array()
        .cloned()
        .unwrap_or_default()
}

/// `a-round-links-to-each-submissions-trace-context`: with telemetry off,
/// a submit started under a caller's context keeps its `TRACEPARENT` as
/// the submission's `trace`, each submission of an act of two worktrees
/// keeps the same, and a submit started under none keeps none.
#[test]
fn a_submission_keeps_the_trace_it_was_submitted_under() {
    let f = setup();
    work(&f, "unit/a", "agent-1", &[("plugin/one", Some("1"))]);
    work(&f, "unit/b1", "agent-2", &[("plugin/two", Some("2"))]);
    work(&f, "unit/b2", "agent-3", &[("tests/three", Some("3"))]);
    work(&f, "unit/c", "agent-4", &[("plugin/four", Some("4"))]);
    let traceparent = "00-4bf92f3577b34da6a3ce929d0e0e4736-00f067aa0ba902b7-01";
    let caller = sluice::telemetry::Caller::read([("TRACEPARENT", traceparent)]);
    assert!(caller.is_some());
    for (caller, worktrees) in [
        (caller.clone(), &["--worktree", "unit/a"][..]),
        (
            caller,
            &["--worktree", "unit/b1", "--worktree", "unit/b2"][..],
        ),
        (None, &["--worktree", "unit/c"][..]),
    ] {
        let args = [&["submit", BRANCH, "--no-wait"][..], worktrees].concat();
        let (code, out) = sluice_under(&f, caller, &args);
        assert_eq!(code, LANDED, "{args:?}: {out}");
    }
    let s = sluice_core::Sluice::new(f.seams(), &f.clock);
    let kept: Vec<(u64, Option<String>)> = s
        .status(BRANCH)
        .unwrap()
        .submissions
        .into_iter()
        .map(|sub| (sub.id, sub.trace))
        .collect();
    let given = Some(traceparent.to_string());
    assert_eq!(
        kept,
        [
            (1, given.clone()),
            (2, given.clone()),
            (3, given),
            (4, None)
        ]
    );
}

/// `each-step-is-a-span-of-the-tool-that-keeps-it`: with telemetry off, a
/// submit started under a caller's context names its submission's own span
/// in the caller's trace, with a span id that is not the caller's; each
/// submission of an act of two worktrees under it names one of its own in
/// that trace; and a submit started under none names one in a trace of its
/// own.
#[test]
fn a_submission_names_its_own_span() {
    let f = setup();
    work(&f, "unit/a", "agent-1", &[("plugin/one", Some("1"))]);
    work(&f, "unit/b1", "agent-2", &[("plugin/two", Some("2"))]);
    work(&f, "unit/b2", "agent-3", &[("tests/three", Some("3"))]);
    work(&f, "unit/c", "agent-4", &[("plugin/four", Some("4"))]);
    let (trace, caller_span) = ("4bf92f3577b34da6a3ce929d0e0e4736", "00f067aa0ba902b7");
    let traceparent = format!("00-{trace}-{caller_span}-01");
    let caller = sluice::telemetry::Caller::read([("TRACEPARENT", traceparent.as_str())]);
    assert!(caller.is_some());
    for (caller, worktrees) in [
        (caller.clone(), &["--worktree", "unit/a"][..]),
        (
            caller,
            &["--worktree", "unit/b1", "--worktree", "unit/b2"][..],
        ),
        (None, &["--worktree", "unit/c"][..]),
    ] {
        let args = [&["submit", BRANCH, "--no-wait"][..], worktrees].concat();
        let (code, out) = sluice_under(&f, caller, &args);
        assert_eq!(code, LANDED, "{args:?}: {out}");
    }
    let s = sluice_core::Sluice::new(f.seams(), &f.clock);
    let named: Vec<(u64, String, String)> = s
        .status(BRANCH)
        .unwrap()
        .submissions
        .into_iter()
        .map(|sub| {
            let span = sub
                .span
                .unwrap_or_else(|| panic!("#{} names no span", sub.id));
            let read = sluice::telemetry::traceparent(&span)
                .unwrap_or_else(|| panic!("#{}'s span {span} does not read", sub.id));
            (
                sub.id,
                read.trace_id().to_string(),
                read.span_id().to_string(),
            )
        })
        .collect();
    assert_eq!(named.iter().map(|n| n.0).collect::<Vec<_>>(), [1, 2, 3, 4]);
    for (id, in_trace, _) in &named[..3] {
        assert_eq!(in_trace, trace, "#{id}");
    }
    assert_ne!(named[3].1, trace, "#4 is in a trace of its own");
    let spans: std::collections::BTreeSet<&str> = named.iter().map(|n| n.2.as_str()).collect();
    assert_eq!(spans.len(), 4, "each names a span of its own: {named:?}");
    assert!(!spans.contains(caller_span), "{named:?}");
}

/// `a-submissions-drive-is-the-one-its-caller-names`: a submit that names
/// a drive gives it to its submission's record, and to each of a group of
/// two alike; one that names none gives none.
#[test]
fn a_submit_keeps_its_drive() {
    let f = setup();
    work(&f, "unit/a", "agent-1", &[("plugin/one", Some("1"))]);
    work(&f, "unit/b1", "agent-2", &[("plugin/two", Some("2"))]);
    work(&f, "unit/b2", "agent-3", &[("tests/three", Some("3"))]);
    work(&f, "unit/c", "agent-4", &[("plugin/four", Some("4"))]);
    let drive = "7c9e6679-7425-40de-944b-e07fc1f90ae7";
    for args in [
        &["--drive", drive, "--worktree", "unit/a"][..],
        &[
            "--drive",
            "d1",
            "--worktree",
            "unit/b1",
            "--worktree",
            "unit/b2",
        ],
        &["--worktree", "unit/c"],
    ] {
        let args = [&["submit", BRANCH, "--no-wait"][..], args].concat();
        let (code, out) = sluice(&f, &args);
        assert_eq!(code, LANDED, "{args:?}: {out}");
    }
    let s = sluice_core::Sluice::new(f.seams(), &f.clock);
    let kept: Vec<(u64, Option<String>)> = s
        .status(BRANCH)
        .unwrap()
        .submissions
        .into_iter()
        .map(|sub| (sub.id, sub.drive))
        .collect();
    assert_eq!(
        kept,
        [
            (1, Some(drive.to_string())),
            (2, Some("d1".to_string())),
            (3, Some("d1".to_string())),
            (4, None)
        ]
    );
}

/// A drive that is not of a drive's form, as weir's store holds it, is a
/// command line sluice cannot read: it exits 64 with weir's words, which
/// name the drive, and nothing is read or queued.
#[test]
fn a_drive_is_of_a_drives_form() {
    let f = setup();
    work(&f, "unit/a", "agent", &[("plugin/one", Some("1"))]);
    for drive in ["a/b", "", "a b", "host"] {
        let args = [
            "submit",
            BRANCH,
            "--no-wait",
            "--worktree",
            "unit/a",
            "--drive",
            drive,
        ];
        let words = match Cli::try_parse_from(std::iter::once("sluice").chain(args)) {
            Ok(_) => panic!("{args:?} read"),
            Err(e) => e.to_string(),
        };
        let named = format!("the drive `{drive}` is not a drive's id");
        assert!(words.contains(&named), "{named} in {words}");
        if drive == "host" {
            assert!(words.contains("`sluice_host`"), "sluice_host in {words}");
        }
    }
    assert!(queued(&f).is_empty());
}

/// Three worktrees: three submissions numbered in the order given, each
/// named with its worktree, and nothing run; one worktree answers as a
/// submit always has; under `--json`, one document of them all.
#[test]
fn a_group_is_numbered_in_the_order_given() {
    let f = setup();
    work(&f, "unit/b1", "agent-1", &[("plugin/one", Some("1"))]);
    work(&f, "unit/b2", "agent-2", &[("plugin/two", Some("2"))]);
    work(&f, "unit/b3", "agent-3", &[("tests/three", Some("3"))]);
    let (code, out) = submit_group(&f, &["unit/b1", "unit/b2", "unit/b3"], &["--no-wait"]);
    assert_eq!(code, LANDED, "{out}");
    assert_eq!(
        out,
        format!(
            "submission 1 to {BRANCH} from unit/b1 · nothing queued ahead\n\
             sluice wait 1 --branch {BRANCH} follows it\n\
             submission 2 to {BRANCH} from unit/b2 · 1 queued ahead (#1)\n\
             sluice wait 2 --branch {BRANCH} follows it\n\
             submission 3 to {BRANCH} from unit/b3 · 2 queued ahead (#1, #2)\n\
             sluice wait 3 --branch {BRANCH} follows it\n"
        )
    );
    assert!(f.world.started().is_empty(), "submitting runs nothing");
    for (s, after) in queued(&f).iter().zip([[0u64; 0]; 3]) {
        assert_eq!(s["after"], serde_json::json!(after), "{s}");
    }

    work(&f, "unit/b4", "agent-4", &[("plugin/four", Some("4"))]);
    let (code, out) = submit_group(&f, &["unit/b4"], &["--no-wait"]);
    assert_eq!(code, LANDED);
    assert_eq!(
        out,
        format!(
            "submission 4 to {BRANCH} · 3 queued ahead (#1, #2, #3)\n\
             sluice wait 4 --branch {BRANCH} follows it\n"
        )
    );

    work(&f, "unit/b5", "agent-5", &[("plugin/five", Some("5"))]);
    work(&f, "unit/b6", "agent-6", &[("plugin/six", Some("6"))]);
    let (code, out) = submit_group(&f, &["unit/b5", "unit/b6"], &["--no-wait", "--json"]);
    assert_eq!(code, LANDED, "{out}");
    assert_eq!(
        json(&out),
        serde_json::json!({
            "branch": BRANCH,
            "submissions": [
                {
                    "id": 5, "worktree": "unit/b5", "ahead": [1, 2, 3, 4],
                    "wait": format!("sluice wait 5 --branch {BRANCH}"),
                },
                {
                    "id": 6, "worktree": "unit/b6", "ahead": [1, 2, 3, 4, 5],
                    "wait": format!("sluice wait 6 --branch {BRANCH}"),
                },
            ],
        })
    );
}

/// All or none: one worktree holding more than its commits, or one named
/// twice, refuses the act, naming it, and queues nothing for any; under
/// `--json`, the refused document naming each refused worktree.
#[test]
fn a_group_is_queued_whole_or_not_at_all() {
    let f = setup();
    work(&f, "unit/b1", "agent-1", &[("plugin/one", Some("1"))]);
    work(&f, "unit/b2", "agent-2", &[("plugin/two", Some("2"))]);
    f.world.dirty("unit/b2", &["plugin/scratch.py"]);
    let (code, out) = submit_group(&f, &["unit/b1", "unit/b2"], &[]);
    assert_eq!(code, CONFLICT, "{out}");
    assert_eq!(
        out,
        "refused: unit/b2 holds changes beyond its commits:\n  plugin/scratch.py\n\
         the agent working in unit/b2 commits or removes them and submits again\n\
         nothing submitted: the 2 worktrees are submitted together or not at all\n"
    );
    assert!(queued(&f).is_empty());

    let (code, out) = submit_group(&f, &["unit/b1", "unit/b2"], &["--json"]);
    assert_eq!(code, CONFLICT, "{out}");
    let v = json(&out);
    assert_eq!(v["error"]["kind"], "refused");
    assert_eq!(v["error"]["worktrees"], serde_json::json!(["unit/b2"]));
    assert!(v["error"]["message"]
        .as_str()
        .unwrap()
        .starts_with("unit/b2 holds changes beyond its commits"));
    assert_eq!(
        v["error"]["next"],
        serde_json::json!([format!(
            "sluice submit {BRANCH} --worktree unit/b1 --worktree unit/b2"
        )])
    );

    let (code, out) = submit_group(&f, &["unit/b1", "unit/b1"], &[]);
    assert_eq!(code, CONFLICT, "{out}");
    assert!(
        out.starts_with("refused: unit/b1 is named twice\n"),
        "{out}"
    );
    assert!(queued(&f).is_empty());
}

/// Several worktrees take neither `--check` nor `--status`: a command line
/// sluice cannot read, which writes nothing.
#[test]
fn several_worktrees_take_neither_check_nor_status() {
    let f = setup();
    work(&f, "unit/b1", "agent-1", &[("plugin/one", Some("1"))]);
    work(&f, "unit/b2", "agent-2", &[("plugin/two", Some("2"))]);
    for flag in ["--check", "--status"] {
        let (code, out) = submit_group(&f, &["unit/b1", "unit/b2"], &[flag]);
        assert_eq!(code, sluice::USAGE, "{out}");
        assert!(out.contains(&format!("{flag} takes one worktree")), "{out}");
    }
    assert!(queued(&f).is_empty());
}

/// `a-submission-by-name-is-the-branchs-own-work`: a submit by name reads
/// no worktree, so `--head` with `--worktree`, with `--status` or with two
/// subjects is a command line sluice cannot read, saying why, which
/// submits nothing; `--check --head` still forecasts, as before.
#[test]
fn head_takes_no_worktree_and_no_status() {
    let f = setup();
    f.world.set_branch("bolt/w", &f.world.tip(BRANCH));
    work(&f, "unit/a", "agent-a", &[("plugin/a", Some("a"))]);
    let head = ["submit", BRANCH, "--head", "bolt/w", "--no-wait"];
    for (args, said) in [
        (
            vec!["--worktree", "unit/a"],
            "--head names what is submitted, from anywhere in the repository; give no \
             --worktree with it",
        ),
        (
            vec!["--status"],
            "--status reads a worktree's last submission; a branch's are in sluice status \
             <target> --all",
        ),
        (
            vec!["--subject", "a", "--subject", "b"],
            "--head submits one branch; give one --subject with it, or none",
        ),
    ] {
        let args = [&head[..], &args].concat();
        let (code, out) = sluice(&f, &args);
        assert_eq!(code, sluice::USAGE, "{args:?}: {out}");
        assert_eq!(out, format!("sluice submit: {said}\n"), "{args:?}");
    }
    assert!(queued(&f).is_empty());
    let (code, out) = sluice(
        &f,
        &[
            "submit",
            BRANCH,
            "--check",
            "--head",
            "bolt/w",
            "--worktree",
            "unit/a",
        ],
    );
    assert_eq!(code, LANDED, "{out}");
    assert_eq!(
        out,
        format!("no conflict with {BRANCH} or anything queued\n")
    );
    assert!(queued(&f).is_empty());
}

/// Only a branch sluice lands on is submitted by name: a branch that does
/// not exist, the target itself and a branch no table names are each
/// refused, exit 2, naming why, with nothing written; under `--json`, as
/// the error document.
#[test]
fn head_takes_only_a_branch_sluice_lands_on() {
    let f = setup();
    f.world.set_branch("unit/a", &f.world.tip(BRANCH));
    for (head, said) in [
        (
            "bolt/gone",
            "refused: no branch bolt/gone to submit".to_string(),
        ),
        (
            BRANCH,
            format!("refused: {BRANCH} is not submitted to itself"),
        ),
        (
            "unit/a",
            "refused: unit/a is no branch sluice lands on: a branch of a worktree's own is \
             submitted from that worktree"
                .to_string(),
        ),
    ] {
        let (code, out) = sluice(&f, &["submit", BRANCH, "--head", head, "--no-wait"]);
        assert_eq!(code, CONFLICT, "{head}: {out}");
        assert_eq!(out.lines().next(), Some(said.as_str()), "{head}: {out}");
        let (code, out) = sluice(
            &f,
            &["submit", BRANCH, "--head", head, "--no-wait", "--json"],
        );
        assert_eq!(code, CONFLICT, "{head}: {out}");
        let doc = json(&out);
        let message = said.strip_prefix("refused: ").unwrap();
        assert_eq!(doc["error"]["message"], message, "{doc}");
    }
    assert!(queued(&f).is_empty());
}

/// `a-submission-by-name-is-the-branchs-own-work`: a branch submitted by
/// name is said by its name, `submission <n> to <target> from <branch> ·
/// <ahead>`, and under `--no-wait --json` answered as any submit that does
/// not wait; its head is the branch's revision and its record names no
/// worktree and no session.
#[test]
fn head_takes_a_branch_by_name_and_says_it() {
    let f = setup();
    let w = f
        .world
        .work(&f.world.tip(BRANCH), &[("plugin/w", Some("w"))]);
    f.world.set_branch("bolt/w", &w);
    let (code, out) = sluice(&f, &["submit", BRANCH, "--head", "bolt/w", "--no-wait"]);
    assert_eq!(code, 0, "{out}");
    assert_eq!(
        out,
        format!(
            "submission 1 to {BRANCH} from bolt/w · nothing queued ahead\n\
             sluice wait 1 --branch {BRANCH} follows it\n"
        )
    );
    let v = f.world.work(&w, &[("plugin/v", Some("v"))]);
    f.world.set_branch("bolt/v", &v);
    let (code, out) = sluice(
        &f,
        &["submit", BRANCH, "--head", "bolt/v", "--no-wait", "--json"],
    );
    assert_eq!(code, 0, "{out}");
    assert_eq!(
        json(&out),
        serde_json::json!({
            "id": 2, "branch": BRANCH, "ahead": [1],
            "wait": format!("sluice wait 2 --branch {BRANCH}"),
        })
    );
    let subs = queued(&f);
    assert_eq!(subs[0]["head"], w.0.as_str());
    assert_eq!(subs[1]["head"], v.0.as_str());
    assert_eq!(subs[1]["from"]["worktree"], "bolt/v");
    assert_eq!(subs[1]["from"]["head"], "bolt/v");
    assert!(subs[1]["from"].get("path").is_none(), "{}", subs[1]);
    assert!(subs[1]["from"].get("session").is_none(), "{}", subs[1]);
}

/// `several-heads-submitted-as-one-act-are-taken-all-or-none`: on a branch
/// that batches, a waiting act of three is tested once as one combination
/// of all three and lands in one move, in the order given; it reports each
/// one's outcome in that order and exits 0. Under `--json`, one document
/// of their records.
#[test]
fn a_waiting_group_lands_together_and_reports_each_in_order() {
    let f = setup_batched();
    work(&f, "unit/b1", "agent-1", &[("plugin/one", Some("1"))]);
    work(&f, "unit/b2", "agent-2", &[("plugin/two", Some("2"))]);
    work(&f, "unit/b3", "agent-3", &[("tests/three", Some("3"))]);
    let (code, out) = submit_group(&f, &["unit/b1", "unit/b2", "unit/b3"], &[]);
    assert_eq!(code, LANDED, "{out}");
    assert_eq!(tested_combinations(&f), vec![vec![1, 2, 3]]);
    assert_eq!(f.world.moves().len(), 1, "one move");
    let lines = outcome(&out);
    let at = |header: &str| {
        lines
            .iter()
            .position(|l| *l == header)
            .unwrap_or_else(|| panic!("{header:?} in {out}"))
    };
    let heads = [
        at("submission 1 from unit/b1:"),
        at("submission 2 from unit/b2:"),
        at("submission 3 from unit/b3:"),
    ];
    assert!(heads.windows(2).all(|w| w[0] < w[1]), "{out}");
    let history = f.world.first_parents(BRANCH);
    for (k, h) in heads.iter().enumerate() {
        let end = heads.get(k + 1).copied().unwrap_or(lines.len());
        let landed = format!("passed · landed as {}", &history[2 - k].0[..7]);
        assert!(lines[*h..end].contains(&landed.as_str()), "{landed}: {out}");
    }

    work(&f, "unit/b4", "agent-4", &[("plugin/four", Some("4"))]);
    work(&f, "unit/b5", "agent-5", &[("plugin/five", Some("5"))]);
    let (code, out) = submit_group(&f, &["unit/b4", "unit/b5"], &["--json"]);
    assert_eq!(code, LANDED, "{out}");
    let v = json(&out);
    assert_eq!(v["branch"], BRANCH);
    let subs = v["submissions"].as_array().unwrap();
    assert_eq!(subs.len(), 2);
    for (s, (id, w)) in subs.iter().zip([(4, "unit/b4"), (5, "unit/b5")]) {
        assert_eq!(
            (s["id"].as_u64(), s["worktree"].as_str()),
            (Some(id), Some(w))
        );
        assert_eq!(s["state"], "landed");
    }
}

/// `a-conflict-is-found-at-forming-and-removes-only-its-entry`: the middle
/// one conflicting with the first is set aside alone, reported with its
/// file and the submission it is contested with; the others land, and the
/// act exits 2, the middle one's exit. The middle one blamed alone exits 1.
#[test]
fn a_waiting_group_exits_with_the_first_that_did_not_land() {
    let f = setup();
    work(
        &f,
        "unit/b1",
        "agent-1",
        &[("plugin/lib/plan.py", Some("one"))],
    );
    work(
        &f,
        "unit/b2",
        "agent-2",
        &[("plugin/lib/plan.py", Some("two"))],
    );
    work(&f, "unit/b3", "agent-3", &[("tests/three", Some("3"))]);
    let (code, out) = submit_group(&f, &["unit/b1", "unit/b2", "unit/b3"], &[]);
    assert_eq!(code, CONFLICT, "{out}");
    let lines = outcome(&out);
    let two = lines
        .iter()
        .position(|l| *l == "submission 2 from unit/b2:")
        .unwrap_or_else(|| panic!("{out}"));
    assert_eq!(
        lines[two..two + 5],
        [
            "submission 2 from unit/b2:",
            "conflict: plugin/lib/plan.py",
            "  conflicts with #1 (agent-1, unit/b1)",
            &format!(
                "the agent working in unit/b2 merges or rebases onto {BRANCH} there and submits \
                 again"
            ),
            "submission 3 from unit/b3:",
        ],
        "{out}"
    );
    assert!(
        lines[..two]
            .iter()
            .any(|l| l.starts_with("passed · landed as ")),
        "{out}"
    );
    assert!(
        lines[two..]
            .iter()
            .any(|l| l.starts_with("passed · landed as ")),
        "{out}"
    );
    assert!(tested_combinations(&f).iter().all(|c| !c.contains(&2)));

    f.world
        .fails_with("tests:t-batch-cards", "tests/t_cards.py", "broken");
    work(&f, "unit/b4", "agent-4", &[("plugin/four", Some("4"))]);
    work(
        &f,
        "unit/b5",
        "agent-5",
        &[("tests/t_cards.py", Some("broken"))],
    );
    work(&f, "unit/b6", "agent-6", &[("plugin/six", Some("6"))]);
    let (code, out) = submit_group(&f, &["unit/b4", "unit/b5", "unit/b6"], &["--json"]);
    assert_eq!(code, FAILED, "{out}");
    let states: Vec<String> = json(&out)["submissions"]
        .as_array()
        .unwrap()
        .iter()
        .map(|s| s["state"].as_str().unwrap().to_string())
        .collect();
    assert_eq!(states, ["landed", "failed", "landed"]);
}

/// Each is its own submission once queued: one withdrawn leaves alone,
/// the other lands without it, and `sluice wait` on either reports that
/// one alone.
#[test]
fn each_of_a_group_is_withdrawn_and_waited_on_alone() {
    let f = setup();
    work(&f, "unit/b1", "agent-1", &[("plugin/one", Some("1"))]);
    work(&f, "unit/b2", "agent-2", &[("plugin/two", Some("2"))]);
    submit_group(&f, &["unit/b1", "unit/b2"], &["--no-wait"]);
    assert_eq!(sluice(&f, &["withdraw", "1", "--as", "agent-1"]).0, 0);
    let (code, out) = sluice(&f, &["wait", "2"]);
    assert_eq!(code, LANDED, "{out}");
    assert!(!out.contains("#1"), "{out}");
    assert!(tested_combinations(&f).iter().all(|c| !c.contains(&1)));
    let (code, out) = sluice(&f, &["wait", "1", "--json"]);
    assert_eq!(code, sluice::WITHDRAWN, "{out}");
    assert_eq!(json(&out)["id"], 1);
}

/// `entries-are-ordered-by-priority-then-by-submission`: a group's
/// `--after` is every one's, so both wait for it and come in the order
/// given; a later submission of higher priority may come ahead of a group,
/// whose submissions keep their order.
#[test]
fn a_group_keeps_its_order_behind_after_and_priority() {
    let f = setup();
    f.world.hold_runs(true);
    work(&f, "unit/x", "agent-x", &[("plugin/x", Some("x"))]);
    sluice(&f, &["submit", BRANCH, "--worktree", "unit/x", "--no-wait"]);
    work(&f, "unit/b1", "agent-1", &[("plugin/one", Some("1"))]);
    work(&f, "unit/b2", "agent-2", &[("plugin/two", Some("2"))]);
    submit_group(&f, &["unit/b1", "unit/b2"], &["--no-wait", "--after", "1"]);
    for s in &queued(&f)[1..] {
        assert_eq!(s["after"], serde_json::json!([1]), "{s}");
    }
    work(&f, "unit/c", "agent-c", &[("tests/c", Some("c"))]);
    sluice(
        &f,
        &[
            "submit",
            BRANCH,
            "--worktree",
            "unit/c",
            "--no-wait",
            "--priority",
            "5",
        ],
    );
    sluice(&f, &["step", BRANCH]);
    assert_eq!(
        tested_combinations(&f),
        vec![vec![4], vec![4, 1], vec![4, 1, 2], vec![4, 1, 2, 3]]
    );
}

/// `several-heads-submitted-as-one-act-are-taken-all-or-none`: rounds run
/// beside the act, between its numbering and its write, form nothing of
/// it; the first combination formed holds all three, in the order given.
#[test]
fn a_round_beside_a_group_forms_none_of_it_alone() {
    let f = setup_batched();
    work(&f, "unit/b1", "agent-1", &[("plugin/one", Some("1"))]);
    work(&f, "unit/b2", "agent-2", &[("plugin/two", Some("2"))]);
    work(&f, "unit/b3", "agent-3", &[("tests/three", Some("3"))]);
    f.world.after_allocating(|world, _| {
        let beside = Fakes::of(world.clone());
        assert_eq!(sluice(&beside, &["step", BRANCH]).0, 0);
    });
    let (code, out) = submit_group(&f, &["unit/b1", "unit/b2", "unit/b3"], &["--no-wait"]);
    assert_eq!(code, LANDED, "{out}");
    assert!(tested_combinations(&f).is_empty());
    sluice(&f, &["step", BRANCH]);
    assert_eq!(tested_combinations(&f), vec![vec![1, 2, 3]]);
}

/// Stopped with Ctrl-C, a waiting act exits 130 with its document as it
/// stands: every submission still queued. Run again at the same heads, it
/// is the same act, given back, and follows the same submissions
/// (`a-submit-at-its-live-entrys-head-gives-that-entry-back`).
#[test]
fn a_waiting_group_stopped_says_where_each_stands() {
    struct Stop;
    impl Pause for Stop {
        fn pause(&self) -> bool {
            false
        }
    }
    let f = setup();
    f.world.hold_runs(true);
    work(&f, "unit/b1", "agent-1", &[("plugin/one", Some("1"))]);
    work(&f, "unit/b2", "agent-2", &[("plugin/two", Some("2"))]);
    let args = [
        "submit",
        BRANCH,
        "--worktree",
        "unit/b1",
        "--worktree",
        "unit/b2",
        "--json",
    ];
    let (code, out) = sluice_with(&f, &Stop, &args);
    assert_eq!(code, sluice::STOPPED, "{out}");
    let v = json(&out);
    let ids: Vec<u64> = v["submissions"]
        .as_array()
        .unwrap()
        .iter()
        .map(|s| s["id"].as_u64().unwrap())
        .collect();
    assert_eq!(ids, [1, 2]);
    assert!(v["submissions"]
        .as_array()
        .unwrap()
        .iter()
        .all(|s| s["state"] != "landed"));
    let (code, out) = sluice_with(
        &f,
        &Stop,
        &[
            "submit",
            BRANCH,
            "--worktree",
            "unit/b1",
            "--worktree",
            "unit/b2",
        ],
    );
    assert_eq!(code, sluice::STOPPED, "{out}");
    for id in [1, 2] {
        assert!(
            out.contains(&format!("still waiting: sluice wait {id}")),
            "{out}"
        );
    }
    assert_eq!(
        out.matches("this head was submitted already").count(),
        2,
        "{out}"
    );
}

/// `a-remote-branchs-host-ref-is-a-copy-sluice-levels-and-never-reads`:
/// `sluice status <branch>` shows this host's copy left behind its landing
/// above the queue, and under `copy` in JSON, until a round levels it;
/// then nothing of it.
#[test]
fn status_shows_this_hosts_copy_behind_while_it_lasts() {
    let f = setup();
    f.world.on_remote(BRANCH);
    let made = f.world.tip(BRANCH);
    work(&f, "unit/a", "agent-a", &[("plugin/a", Some("a"))]);
    let (code, out) = sluice(&f, &["submit", BRANCH, "--worktree", "unit/a"]);
    assert_eq!(code, LANDED, "{out}");
    let landing = f.world.tip(BRANCH);
    let lock = format!("git holds the lock on refs/heads/{BRANCH}");
    f.world.set_copy(BRANCH, Some(&made));
    f.world.fail_levels(1, &lock);
    sluice(&f, &["step", BRANCH]);

    let (code, out) = sluice(&f, &["status", BRANCH]);
    assert_eq!(code, 0);
    let lines: Vec<&str> = out.lines().collect();
    assert_eq!(
        lines[..3],
        [
            format!(
                "{BRANCH} at {} · 0 in the queue · testing 0 at once (up to 4)",
                &landing.0[..7]
            ),
            HOME.to_string(),
            format!(
                "this host's {BRANCH} is at {}, behind the landing {}: {lock}",
                &made.0[..7],
                &landing.0[..7]
            ),
        ],
        "{out}"
    );
    let v = json(&sluice(&f, &["status", BRANCH, "--json"]).1);
    assert_eq!(
        (&v["copy"]["at"], &v["copy"]["lacks"], &v["copy"]["why"]),
        (
            &serde_json::json!(made),
            &serde_json::json!(landing),
            &serde_json::json!(lock)
        ),
        "{v}"
    );
    assert!(v["copy"]["since"].is_string(), "{v}");

    sluice(&f, &["step", BRANCH]);
    assert_eq!(f.world.copy_of(BRANCH), Some(landing));
    let (_, out) = sluice(&f, &["status", BRANCH]);
    assert!(!out.contains(&format!("this host's {BRANCH}")), "{out}");
    let v = json(&sluice(&f, &["status", BRANCH, "--json"]).1);
    assert!(v["copy"].is_null(), "{v}");
}

/// A revision whose first seven digits are `short`.
fn rev_of(short: &str) -> Rev {
    Rev::new(format!("{short:0<40}"))
}

/// The timer's cause on `build-1`, as 148's example names it.
const TIMER: &str = "git -C /home/me/app update-ref refs/heads/main <revision> <revision>";

/// A cause of refused writes as the branch's state keeps it.
fn cause(
    host: &str,
    command: &str,
    times: u64,
    first: &str,
    last: &str,
    to: Option<&str>,
) -> serde_json::Value {
    serde_json::json!({
        "host": host,
        "ref": format!("refs/heads/{BRANCH}"),
        "command": command,
        "times": times,
        "first": first,
        "last": last,
        "from": rev_of("10e4791"),
        "to": to.map(rev_of),
    })
}

/// The branch's state given `causes` of refused writes, as the hook's
/// writes would have left them, its document made by a round first.
fn refused_writes(f: &Fakes, causes: &[serde_json::Value]) {
    sluice(f, &["step", BRANCH]);
    let state = f.seams().state;
    let _lock = state.wait_lock(BRANCH).unwrap();
    let read = state.read(BRANCH).unwrap();
    let mut doc: serde_json::Value = serde_json::from_slice(&read.files["branch.json"]).unwrap();
    doc["refused_writes"] = causes.into();
    let mut changes = Changes::default();
    changes.put.insert(
        "branch.json".to_string(),
        serde_json::to_vec_pretty(&doc).unwrap(),
    );
    assert!(matches!(
        state.write(BRANCH, read.version, changes).unwrap(),
        sluice_seams::Written::Written(_)
    ));
}

/// The world's clock set to `at`; it moves a second on each ask after.
fn clock_at(f: &Fakes, at: &str) {
    use sluice_core::Clock;
    let at = chrono::DateTime::parse_from_rfc3339(at).unwrap();
    let now = f.clock.now();
    f.world.advance(at.with_timezone(&chrono::Utc) - now);
}

/// `a-refused-write-is-logged-once-per-cause-and-counted-in-the-live-records`:
/// status says, above the queue, which writes sluice's protection refused
/// in the last day, by command, with its host, how many times, the first,
/// the last and the last write's revisions, and then, on a branch kept on
/// a remote, that sluice sets each host's copy itself; `--json` carries
/// each cause whole under `refused_writes`.
#[test]
fn status_shows_the_writes_its_protection_refused() {
    let f = setup();
    f.world.on_remote(BRANCH);
    let timer = cause(
        "build-1",
        TIMER,
        2024,
        "2026-10-30T05:50:23Z",
        "2026-11-02T16:01:20Z",
        Some("8079db3"),
    );
    refused_writes(&f, std::slice::from_ref(&timer));
    clock_at(&f, "2026-11-02T17:00:00Z");

    let (code, out) = sluice(&f, &["status", BRANCH]);
    assert_eq!(code, 0, "{out}");
    let lines: Vec<&str> = out.lines().collect();
    assert_eq!(
        lines[1..6],
        [
            HOME.to_string(),
            format!(
                "sluice refused writes to {BRANCH} in the last day, by commands that are not sluice's:"
            ),
            format!("  {TIMER}"),
            "    on build-1: 2024 times, first 2026-10-30T05:50:23Z, last 2026-11-02T16:01:20Z, \
             from 10e4791 to 8079db3"
                .to_string(),
            format!(
                "sluice sets each host's {BRANCH} to each landing itself: stop what runs these"
            ),
        ],
        "{out}"
    );
    let v = json(&sluice(&f, &["status", BRANCH, "--json"]).1);
    assert_eq!(v["refused_writes"], serde_json::json!([timer]), "{v}");
}

/// With no cause standing, status says nothing of refused writes, and
/// `--json` carries `refused_writes` empty.
#[test]
fn status_says_nothing_of_no_refused_writes() {
    let f = setup();
    sluice(&f, &["step", BRANCH]);

    let (code, out) = sluice(&f, &["status", BRANCH]);
    assert_eq!(code, 0, "{out}");
    assert!(!out.contains("refused"), "{out}");
    let v = json(&sluice(&f, &["status", BRANCH, "--json"]).1);
    assert_eq!(v["refused_writes"], serde_json::json!([]), "{v}");
}

/// On a branch kept in this host's own repository, status's last line of
/// its refused writes is the refusal's own: only sluice moves it.
#[test]
fn status_tells_a_local_branchs_refused_writes_what_to_do() {
    let f = setup();
    let commit = format!("git commit -m 'fix the build' on {BRANCH}");
    refused_writes(
        &f,
        &[cause(
            "build-1",
            &commit,
            1,
            "2026-11-02T16:01:20Z",
            "2026-11-02T16:01:20Z",
            Some("8079db3"),
        )],
    );
    clock_at(&f, "2026-11-02T17:00:00Z");

    let (_, out) = sluice(&f, &["status", BRANCH]);
    let lines: Vec<&str> = out.lines().collect();
    assert_eq!(
        lines[3..6],
        [
            format!("  {commit}"),
            "    on build-1: 1 time, first 2026-11-02T16:01:20Z, last 2026-11-02T16:01:20Z, \
             from 10e4791 to 8079db3"
                .to_string(),
            format!("only sluice moves {BRANCH}: submit the change to sluice instead"),
        ],
        "{out}"
    );
    assert!(!out.contains("each landing itself"), "{out}");
}

/// A refused deletion is named as one: status says `deleting it` where a
/// move names its revision, and `--json` gives its `to` as null.
#[test]
fn status_names_a_refused_deletion() {
    let f = setup();
    let delete = format!("git branch -D {BRANCH}");
    refused_writes(
        &f,
        &[cause(
            "build-1",
            &delete,
            1,
            "2026-11-02T16:01:20Z",
            "2026-11-02T16:01:20Z",
            None,
        )],
    );
    clock_at(&f, "2026-11-02T17:00:00Z");

    let (_, out) = sluice(&f, &["status", BRANCH]);
    assert!(
        out.contains(&format!(
            "  {delete}\n    on build-1: 1 time, first 2026-11-02T16:01:20Z, \
             last 2026-11-02T16:01:20Z, from 10e4791, deleting it\n"
        )),
        "{out}"
    );
    let v = json(&sluice(&f, &["status", BRANCH, "--json"]).1);
    assert!(v["refused_writes"][0]["to"].is_null(), "{v}");
    assert_eq!(v["refused_writes"][0]["command"], delete.as_str(), "{v}");
}

/// Five causes standing on the branch, refused last in the order of
/// their numbers, set down out of that order; the third's command is a
/// line longer than a hundred characters, and a second line.
fn five_causes(f: &Fakes) -> Vec<serde_json::Value> {
    let long = format!(
        "git -C /home/me/{} update-ref refs/heads/main <revision>\nand more",
        "a".repeat(80)
    );
    let causes: Vec<serde_json::Value> = [3, 1, 5, 2, 4]
        .into_iter()
        .map(|n| {
            let command = match n {
                3 => long.clone(),
                n => format!("git branch -f {BRANCH} unit/{n}"),
            };
            cause(
                &format!("build-{n}"),
                &command,
                n,
                "2026-11-02T10:00:00Z",
                &format!("2026-11-02T1{n}:00:00Z"),
                Some("8079db3"),
            )
        })
        .collect();
    refused_writes(f, &causes);
    clock_at(f, "2026-11-02T17:00:00Z");
    causes
}

/// The overview shows, under the branch's line, the three causes refused
/// last, newest first, each command cut as status cuts it after a hundred
/// characters, and then how many more and where they are.
#[test]
fn the_overview_shows_three_and_how_many_more() {
    let f = setup();
    five_causes(&f);

    let (code, out) = sluice(&f, &["overview"]);
    assert_eq!(code, 0, "{out}");
    let lines: Vec<&str> = out.lines().collect();
    let cut: String = format!(
        "git -C /home/me/{} update-ref refs/heads/main <revision>",
        "a".repeat(80)
    )
    .chars()
    .take(100)
    .collect();
    assert_eq!(
        lines[1..5],
        [
            format!(
                "  sluice refused 5 writes on build-5, last 2026-11-02T15:00:00Z: \
                 git branch -f {BRANCH} unit/5"
            ),
            format!(
                "  sluice refused 4 writes on build-4, last 2026-11-02T14:00:00Z: \
                 git branch -f {BRANCH} unit/4"
            ),
            format!("  sluice refused 3 writes on build-3, last 2026-11-02T13:00:00Z: {cut}…"),
            format!("  and 2 more: sluice status {BRANCH}"),
        ],
        "{out}"
    );
}

/// `sluice overview --json` gives the branch every standing cause, newest
/// first, each whole as the branch's state keeps it.
#[test]
fn the_overviews_document_carries_every_cause() {
    let f = setup();
    let causes = five_causes(&f);

    let v = json(&sluice(&f, &["overview", "--json"]).1);
    let newest_first: Vec<&serde_json::Value> =
        [2, 4, 0, 3, 1].iter().map(|&i| &causes[i]).collect();
    assert_eq!(
        v["branches"][0]["refused_writes"],
        serde_json::json!(newest_first),
        "{v}"
    );
}

/// `a-refused-write-is-logged-once-per-cause-and-counted-in-the-live-records`:
/// a cause is shown until a day passes with none of its writes refused:
/// neither status nor the overview, in words or in `--json`, gives it a
/// day after its last.
#[test]
fn neither_status_nor_the_overview_shows_a_cause_a_day_after_its_last() {
    let f = setup();
    refused_writes(
        &f,
        &[cause(
            "build-1",
            TIMER,
            2,
            "2026-11-02T15:00:00Z",
            "2026-11-02T16:01:20Z",
            Some("8079db3"),
        )],
    );
    clock_at(&f, "2026-11-03T16:01:10Z");
    let (_, out) = sluice(&f, &["status", BRANCH]);
    assert!(out.contains(TIMER), "{out}");
    let (_, out) = sluice(&f, &["overview"]);
    assert!(out.contains(TIMER), "{out}");

    clock_at(&f, "2026-11-03T16:01:20Z");
    let (_, out) = sluice(&f, &["status", BRANCH]);
    assert!(!out.contains("refused"), "{out}");
    let v = json(&sluice(&f, &["status", BRANCH, "--json"]).1);
    assert_eq!(v["refused_writes"], serde_json::json!([]), "{v}");
    let (_, out) = sluice(&f, &["overview"]);
    assert!(!out.contains("refused"), "{out}");
    let v = json(&sluice(&f, &["overview", "--json"]).1);
    assert_eq!(
        v["branches"][0]["refused_writes"],
        serde_json::json!([]),
        "{v}"
    );
}

/// `POLICY` with its bolts kept on `origin`, and a table for `main`, which
/// a tree submitted to `main` holds, or the settings check refuses it.
fn bolt_and_main_on_origin() -> String {
    POLICY.replace("parallel = 4\n", "parallel = 4\nremote = \"origin\"\n")
        + "\n[branches.main]\nrequire = [\"#gate\"]\nremote = \"origin\"\n"
}

/// `a-submit-pushes-nothing-to-a-branch-sluice-lands-on`: a submit from a
/// worktree that has checked out a bolt kept on a remote submits the
/// remote's revision and says how this host's copy stands to it, in text
/// and under `copy` in JSON; level, it says nothing of it. Each submit
/// after the first is at the same head, so it gives that submission back
/// (`a-submit-at-its-live-entrys-head-gives-that-entry-back`).
#[test]
fn submit_from_a_bolt_says_how_its_copy_stands() {
    let f = Fakes::new();
    let on_origin = bolt_and_main_on_origin();
    f.world.init(
        BRANCH,
        &[
            (".config/sluice.toml", on_origin.as_str()),
            ("plugin/lib/plan.py", "plan"),
        ],
    );
    f.world.task("plugin:test", "plugin/");
    f.world.on_remote(BRANCH);
    f.world
        .init("main", &[(".config/sluice.toml", on_origin.as_str())]);
    let made = f.world.tip(BRANCH);
    work(&f, "unit/a", "agent-a", &[("plugin/a", Some("a"))]);
    let (code, out) = sluice(&f, &["submit", BRANCH, "--worktree", "unit/a"]);
    assert_eq!(code, LANDED, "{out}");
    let landing = f.world.tip(BRANCH);
    f.world.set_copy(BRANCH, Some(&made));
    f.world.session(BRANCH, "ops", &made);

    let (code, out) = sluice(&f, &["submit", "main", "--worktree", BRANCH, "--no-wait"]);
    assert_eq!(code, 0, "{out}");
    let (m, l) = (&made.0[..7], &landing.0[..7]);
    assert_eq!(
        out,
        format!(
            "submission 2 to main · nothing queued ahead\n\
             this host's {BRANCH} is at {m}, behind origin's {l}; submitted {l}\n\
             sluice wait 2 --branch main follows it\n"
        )
    );
    let (_, out) = sluice(
        &f,
        &[
            "submit",
            "main",
            "--worktree",
            BRANCH,
            "--no-wait",
            "--json",
        ],
    );
    let v = json(&out);
    assert_eq!(
        v["copy"],
        serde_json::json!({
            "branch": BRANCH, "copy": made, "remote": "origin", "at": landing, "how": "behind",
        }),
        "{v}"
    );
    assert_eq!(f.world.copy_of(BRANCH), Some(made));

    f.world.session(BRANCH, "ops", &landing);
    let (_, out) = sluice(&f, &["submit", "main", "--worktree", BRANCH, "--no-wait"]);
    assert_eq!(
        out,
        "submission 2 to main · nothing queued ahead\n\
         this head was submitted already: this is its submission, and nothing new was queued\n\
         sluice wait 2 --branch main follows it\n"
    );
    let (_, out) = sluice(
        &f,
        &[
            "submit",
            "main",
            "--worktree",
            BRANCH,
            "--no-wait",
            "--json",
        ],
    );
    assert!(json(&out).get("copy").is_none(), "{out}");
}

/// A waiting submit under `--json` ends with the submission's record,
/// which carries how this host's copy differed from what it submitted;
/// level, the record alone.
#[test]
fn a_waiting_submit_from_a_bolt_carries_its_copy_under_json() {
    let f = Fakes::new();
    let on_origin = bolt_and_main_on_origin();
    f.world.init(
        BRANCH,
        &[
            (".config/sluice.toml", on_origin.as_str()),
            ("plugin/lib/plan.py", "plan"),
        ],
    );
    f.world.task("plugin:test", "plugin/");
    f.world.on_remote(BRANCH);
    f.world
        .init("main", &[(".config/sluice.toml", on_origin.as_str())]);
    let made = f.world.tip(BRANCH);
    work(&f, "unit/a", "agent-a", &[("plugin/a", Some("a"))]);
    let (code, out) = sluice(&f, &["submit", BRANCH, "--worktree", "unit/a"]);
    assert_eq!(code, LANDED, "{out}");
    let landing = f.world.tip(BRANCH);
    f.world.set_copy(BRANCH, Some(&made));
    f.world.session(BRANCH, "ops", &made);

    let (_, out) = sluice(&f, &["submit", "main", "--worktree", BRANCH, "--json"]);
    let v = json(&out);
    assert_eq!(
        (v["id"].as_u64(), &v["head"]),
        (Some(2), &serde_json::json!(landing)),
        "{v}"
    );
    assert_eq!(
        v["copy"],
        serde_json::json!({
            "branch": BRANCH, "copy": made, "remote": "origin", "at": landing, "how": "behind",
        }),
        "{v}"
    );
    // A group's document carries it on the record of the place it is of.
    let own = f.world.work(&f.world.tip("main"), &[("m/a", Some("a"))]);
    f.world.session("unit/m", "agent-m", &own);
    let args = [
        "submit",
        "main",
        "--worktree",
        BRANCH,
        "--worktree",
        "unit/m",
    ];
    let (_, out) = sluice(&f, &[&args[..], &["--json"]].concat());
    let v = json(&out);
    let subs = v["submissions"].as_array().expect("a group's records");
    assert_eq!(subs[0]["copy"]["how"], "behind", "{v}");
    assert!(subs[1].get("copy").is_none(), "{v}");

    work(&f, "unit/b", "agent-b", &[("plugin/b", Some("b"))]);
    let (code, out) = sluice(&f, &["submit", BRANCH, "--worktree", "unit/b"]);
    assert_eq!(code, LANDED, "{out}");
    let level = f.world.tip(BRANCH);
    f.world.session(BRANCH, "ops", &level);
    let (_, out) = sluice(&f, &["submit", "main", "--worktree", BRANCH, "--json"]);
    let v = json(&out);
    assert_eq!(v["head"], serde_json::json!(level), "{v}");
    assert!(v.get("copy").is_none(), "{v}");
}

/// `--status --json` names `sends`, what a submit from the worktree would
/// send now; from a worktree on its own branch, its head.
#[test]
fn status_sends_the_worktrees_head_from_its_own_branch() {
    let f = setup();
    let head = f
        .world
        .work(&f.world.tip(BRANCH), &[("plugin/a", Some("a"))]);
    f.world.session("unit/a", "agent-a", &head);
    let (code, out) = sluice(&f, &["submit", BRANCH, "--worktree", "unit/a", "--no-wait"]);
    assert_eq!(code, 0, "{out}");
    let (code, out) = sluice(
        &f,
        &[
            "submit",
            BRANCH,
            "--worktree",
            "unit/a",
            "--status",
            "--json",
        ],
    );
    assert_eq!(code, 0, "{out}");
    let v = json(&out);
    assert_eq!(
        (v["id"].as_u64(), v["state"].as_str()),
        (Some(1), Some("queued")),
        "{v}"
    );
    assert_eq!(v["sends"], serde_json::json!(head), "{v}");
    assert_eq!(v["head"], v["sends"], "{v}");
}

/// `a-submit-pushes-nothing-to-a-branch-sluice-lands-on`: from a worktree
/// on a branch sluice lands on, its copy behind, `sends` is the remote's
/// revision, the submission's `head`, not the worktree's; and reading it
/// moves nothing.
#[test]
fn status_sends_the_remotes_revision_from_a_bolt() {
    let f = Fakes::new();
    let on_origin = bolt_and_main_on_origin();
    f.world.init(
        BRANCH,
        &[
            (".config/sluice.toml", on_origin.as_str()),
            ("plugin/lib/plan.py", "plan"),
        ],
    );
    f.world.task("plugin:test", "plugin/");
    f.world.on_remote(BRANCH);
    f.world
        .init("main", &[(".config/sluice.toml", on_origin.as_str())]);
    let made = f.world.tip(BRANCH);
    work(&f, "unit/a", "agent-a", &[("plugin/a", Some("a"))]);
    let (code, out) = sluice(&f, &["submit", BRANCH, "--worktree", "unit/a"]);
    assert_eq!(code, LANDED, "{out}");
    let landing = f.world.tip(BRANCH);
    f.world.set_copy(BRANCH, Some(&made));
    f.world.session(BRANCH, "ops", &made);

    let (code, out) = sluice(&f, &["submit", "main", "--worktree", BRANCH, "--no-wait"]);
    assert_eq!(code, 0, "{out}");
    let (code, out) = sluice(
        &f,
        &["submit", "main", "--worktree", BRANCH, "--status", "--json"],
    );
    assert_eq!(code, 0, "{out}");
    let v = json(&out);
    assert_eq!(v["sends"], serde_json::json!(landing), "{v}");
    assert_eq!(v["head"], v["sends"], "{v}");
    assert_ne!(v["sends"], serde_json::json!(made), "{v}");
    assert_eq!(f.world.copy_of(BRANCH), Some(made));
    assert_eq!(f.world.tip(BRANCH), landing);
}

// ---------------------------------------------------------------------------
// A branch that cannot be read is refused alone
// ---------------------------------------------------------------------------

mod refused_alone {
    use super::*;

    /// The branch whose records cannot be read, listed before [`BRANCH`].
    const REFUSED: &str = "bolt/b";

    /// Another bolt, listed after `bolt/b`.
    const OTHER: &str = "bolt/c";

    /// Submission 1 queued on [`BRANCH`] and 2 on `bolt/b`; with
    /// `refused`, every read of `bolt/b`'s records then fails with
    /// [`UNREADABLE`].
    fn queued(refused: bool) -> Fakes {
        let f = setup();
        f.world.init(REFUSED, &[(".config/sluice.toml", POLICY)]);
        work(&f, "unit/a", "agent-a", &[("plugin/a", Some("a"))]);
        sluice(&f, &["submit", BRANCH, "--worktree", "unit/a", "--no-wait"]);
        let head = f
            .world
            .work(&f.world.tip(REFUSED), &[("plugin/b", Some("b"))]);
        f.world.session("unit/b", "agent-b", &head);
        sluice(
            &f,
            &["submit", REFUSED, "--worktree", "unit/b", "--no-wait"],
        );
        if refused {
            f.world.fail_state_reads(REFUSED, Some(UNREADABLE));
        }
        f
    }

    /// A wait on a submission to another branch finds it past the branch
    /// that cannot be read and follows it to its landing.
    #[test]
    fn a_wait_follows_its_submission_past_a_branch_that_cannot_be_read() {
        let f = queued(true);
        let (code, out) = sluice(&f, &["wait", "1", "--json"]);
        assert_eq!(code, LANDED, "{out}");
        let v = json(&out);
        assert_eq!(
            (v["id"].clone(), v["state"].clone()),
            (1.into(), "landed".into())
        );
    }

    /// Status, amend and withdraw answer for a submission on another branch
    /// as when the branch that cannot be read reads, and say nothing of it.
    /// Each submission's span is a trace id of its own, drawn at its
    /// submit, so the two worlds' answers are compared with it left out.
    #[test]
    fn status_amend_and_withdraw_answer_as_when_every_branch_reads() {
        let answers = |f: &Fakes| -> Vec<(i32, String)> {
            [
                &["status", "1"][..],
                &["status", "1", "--json"],
                &["amend", "1", "--priority", "1"],
                &["amend", "1", "--priority", "2", "--json"],
                &["withdraw", "1"],
            ]
            .iter()
            .map(|args| {
                let (code, out) = sluice(f, args);
                let out: Vec<&str> = out
                    .lines()
                    .map(|l| {
                        if l.trim_start().starts_with("\"span\": ") {
                            "  \"span\": <its own>,"
                        } else {
                            l
                        }
                    })
                    .collect();
                (code, out.join("\n"))
            })
            .collect()
        };
        let past = answers(&queued(true));
        assert_eq!(past, answers(&queued(false)));
        for (code, out) in &past {
            assert_eq!(*code, 0, "{out}");
            assert!(!out.contains(REFUSED), "{out}");
        }
    }

    /// A number on the branch that cannot be read is on none of the
    /// branches read: said so with the branch and its words, never no
    /// submission, exit 3; under `--json`, the internal error document.
    #[test]
    fn a_number_on_the_branch_that_cannot_be_read_names_it() {
        let f = queued(true);
        let named = format!("{REFUSED} could not be read: {UNREADABLE}");
        let (code, out) = sluice(&f, &["wait", "2"]);
        assert_eq!(code, sluice::INTERNAL, "{out}");
        assert_eq!(
            out,
            format!("submission 2 is on none of the branches sluice could read\n{named}\n")
        );

        let (code, out) = sluice(&f, &["status", "2", "--json"]);
        assert_eq!(code, sluice::INTERNAL, "{out}");
        let v = json(&out);
        assert_eq!(v["error"]["kind"], "internal", "{v}");
        assert_eq!(
            v["error"]["message"],
            format!("submission 2 is on none of the branches sluice could read; {named}")
        );
        assert_eq!(v["error"]["next"], serde_json::json!(["sluice overview"]));

        for args in [&["amend", "2", "--priority", "1"][..], &["withdraw", "2"]] {
            let (code, out) = sluice(&f, args);
            assert_eq!(code, sluice::INTERNAL, "{args:?}: {out}");
            assert!(out.ends_with(&format!("{named}\n")), "{args:?}: {out}");
            assert!(!out.contains("no submission"), "{args:?}: {out}");
        }
    }

    /// With every branch read, a number on none is still no submission,
    /// exit 1.
    #[test]
    fn a_number_on_no_branch_when_every_branch_reads_is_no_submission() {
        let f = queued(false);
        let (code, out) = sluice(&f, &["wait", "9999"]);
        assert_eq!(code, FAILED, "{out}");
        assert_eq!(out, "no submission 9999\n");
    }

    /// The line `sluice run` says a branch it passed by with.
    fn passed_by(words: &str) -> String {
        format!("{REFUSED} could not be read, passed by: {words}")
    }

    /// A submission from `worktree` to `branch`, on its tip.
    fn submit_to(f: &Fakes, branch: &str, worktree: &str, path: &str) {
        let head = f.world.work(&f.world.tip(branch), &[(path, Some("n"))]);
        f.world.session(worktree, "agent", &head);
        let (code, out) = sluice(f, &["submit", branch, "--worktree", worktree, "--no-wait"]);
        assert_eq!(code, 0, "{out}");
    }

    /// [`queued`], with another bolt's submission queued as well.
    fn two_bolts_queued() -> Fakes {
        let f = queued(true);
        f.world.init(OTHER, &[(".config/sluice.toml", POLICY)]);
        submit_to(&f, OTHER, "unit/c", "plugin/c");
        f
    }

    /// The state of submission `id`, as `sluice status <id>` reads it.
    fn state_of(f: &Fakes, id: u64) -> String {
        let (_, out) = sluice(f, &["status", &id.to_string(), "--json"]);
        json(&out)["state"].as_str().unwrap_or_default().to_string()
    }

    /// `a-branch-that-cannot-be-read-is-refused-alone`: `sluice run` passes
    /// by the branch it cannot read, says so once while the same words
    /// stand, and lands every other branch's work; its last round having
    /// passed the branch by, it exits 3 as a step of that branch would.
    #[test]
    fn sluice_run_passes_a_branch_by_and_lands_the_rest() {
        let f = two_bolts_queued();
        let (code, out) = sluice(&f, &["run", "--rounds", "3"]);
        assert_eq!(code, sluice::INTERNAL, "{out}");
        let said: Vec<&str> = out
            .lines()
            .filter(|l| l.starts_with(&format!("{REFUSED} ")))
            .collect();
        assert_eq!(said, [passed_by(UNREADABLE)], "{out}");
        assert_eq!(state_of(&f, 1), "landed", "{out}");
        assert_eq!(state_of(&f, 3), "landed", "{out}");
    }

    /// A branch read on one pass and refused again on the next is said
    /// again, and the run, refused on its last round, exits 3.
    #[test]
    fn sluice_run_says_a_branch_refused_anew_again() {
        let f = two_bolts_queued();
        let between = |n: usize| match n {
            1 => f.world.fail_state_reads(REFUSED, None),
            2 => f.world.fail_state_reads(REFUSED, Some(UNREADABLE)),
            _ => {}
        };
        let pause = Between {
            n: Cell::new(0),
            rounds: 3,
            between: &between,
        };
        let (code, out) = sluice_with(&f, &pause, &["run", "--rounds", "3"]);
        assert_eq!(code, sluice::INTERNAL, "{out}");
        let said = out.lines().filter(|l| *l == passed_by(UNREADABLE)).count();
        assert_eq!(said, 2, "{out}");
    }

    /// A bounded run whose last round read the branch it passed by before
    /// exits 0, having said it once.
    #[test]
    fn sluice_run_read_by_its_last_round_exits_0() {
        let f = two_bolts_queued();
        let between = |n: usize| {
            if n == 1 {
                f.world.fail_state_reads(REFUSED, None);
            }
        };
        let pause = Between {
            n: Cell::new(0),
            rounds: 3,
            between: &between,
        };
        let (code, out) = sluice_with(&f, &pause, &["run", "--rounds", "3"]);
        assert_eq!(code, 0, "{out}");
        let said = out.lines().filter(|l| *l == passed_by(UNREADABLE)).count();
        assert_eq!(said, 1, "{out}");
    }

    /// A fakes' host whose config names the systems it runs.
    struct Naming {
        host: support::FakeHost,
        systems: Vec<String>,
    }

    impl sluice::exec::Host for Naming {
        fn reserved(&self) -> usize {
            self.host.reserved()
        }

        fn programs(&self) -> anyhow::Result<sluice::programs::Programs> {
            self.host.programs()
        }

        fn host_process(&self) -> &dyn sluice::host_process::HostProcess {
            self.host.host_process()
        }

        fn peer(&self) -> sluice_core::Peer {
            sluice_core::Peer {
                systems: Some(self.systems.clone()),
                ..self.host.peer()
            }
        }

        fn worktree(&self, dir: &str) -> anyhow::Result<String> {
            self.host.worktree(dir)
        }

        fn lock_sessions(&self) -> anyhow::Result<Box<dyn std::any::Any>> {
            self.host.lock_sessions()
        }

        fn begin_session(
            &self,
            held: &dyn std::any::Any,
            run: &sluice::sessions::SessionRun,
        ) -> anyhow::Result<()> {
            self.host.begin_session(held, run)
        }

        fn end_session(&self, worktree: &str) -> anyhow::Result<()> {
            self.host.end_session(worktree)
        }

        fn session_tasks(
            &self,
            worktree: &str,
            tasks: &[sluice_seams::TaskProgress],
        ) -> anyhow::Result<()> {
            self.host.session_tasks(worktree, tasks)
        }

        fn run_dir(&self, run: &sluice_seams::RunHandle) -> Option<std::path::PathBuf> {
            self.host.run_dir(run)
        }

        fn end_run(&self, run: &sluice_seams::RunHandle) -> anyhow::Result<()> {
            self.host.end_run(run)
        }

        fn revision(&self, rev: &str) -> anyhow::Result<Option<String>> {
            self.host.revision(rev)
        }

        fn name(&self) -> String {
            self.host.name()
        }

        fn repository(&self) -> anyhow::Result<String> {
            self.host.repository()
        }

        fn repository_gone(&self, repository: &str) -> bool {
            self.host.repository_gone(repository)
        }

        fn tips(&self) -> anyhow::Result<Vec<sluice_seams::Rev>> {
            self.host.tips()
        }

        fn holds_policy(&self, tips: &[sluice_seams::Rev]) -> anyhow::Result<bool> {
            self.host.holds_policy(tips)
        }

        fn default_branch(&self) -> anyhow::Result<Option<sluice_core::overview::OrderFrom>> {
            self.host.default_branch()
        }
    }

    /// `a-branch-that-cannot-be-read-is-refused-alone`: on a host whose
    /// config names its systems, `sluice run` checks them against every
    /// branch's policy it can read, passes by the one whose policy this
    /// sluice refuses, runs the rest's rounds, and exits 3 for the branch it
    /// passed by.
    #[test]
    fn sluice_run_on_a_host_naming_its_systems_runs_past_a_refused_policy() {
        let f = queued(false);
        f.world.hand_commit(
            BRANCH,
            &[(
                POLICY_PATH,
                Some(&format!(
                    "{POLICY}\n[systems]\nlinux-x64 = {{ os = \"linux\", arch = \"x86_64\" }}\n"
                )),
            )],
        );
        f.world.hand_commit(
            REFUSED,
            &[(
                POLICY_PATH,
                Some(&format!(
                    "{POLICY}\n[[checkout.cache]]\nkey = [\"Cargo.lock\"]\npaths = [\"target\"]\n"
                )),
            )],
        );
        let host = Naming {
            host: support::FakeHost::new(f.world.clone(), 0),
            systems: vec!["linux-x64".into()],
        };
        let cli = Cli::try_parse_from(["sluice", "run", "--rounds", "1"]).unwrap();
        let mut out = Vec::new();
        let code = run(
            cli,
            f.seams(),
            &host,
            &(),
            &(),
            &f.clock,
            &Rounds(Cell::new(0)),
            &mut out,
        )
        .unwrap();
        let out = String::from_utf8(out).unwrap();
        assert_eq!(code, sluice::INTERNAL, "{out}");
        assert!(
            out.lines().any(|l| l.starts_with(&passed_by(""))
                && l.contains("Remove [[checkout.cache]] from .config/sluice.toml")),
            "{out}"
        );
        assert_eq!(f.world.started().len(), 1, "{BRANCH}'s run started: {out}");
    }
}

/// What `sluice run` reads of a branch's policy and records from pass to
/// pass over the fakes.
mod read_once {
    use std::cell::Cell;
    use std::path::Path;

    use clap::Parser;
    use sluice::profiles::local_files::LocalFiles;
    use sluice::{run, Cli, Pause};
    use sluice_core::policy::POLICY_PATH;
    use sluice_core::{Seams, Sluice, SubmitHead, SubmitRequest};
    use sluice_fakes::Fakes;
    use sluice_seams::State as _;

    use super::support;
    use super::{setup, work, Between, Rounds, BRANCH};

    /// `sluice <args>` over `seams`, `pause` between its passes.
    fn on(f: &Fakes, seams: Seams<'_>, pause: &dyn Pause, args: &[&str]) -> (i32, String) {
        let cli =
            Cli::try_parse_from(std::iter::once("sluice").chain(args.iter().copied())).unwrap();
        let mut out = Vec::new();
        let host = support::FakeHost::new(f.world.clone(), 0);
        let code = run(cli, seams, &host, &(), &(), &f.clock, pause, &mut out).unwrap();
        (code, String::from_utf8(out).unwrap())
    }

    /// A submission of `worktree`'s work on the tip, queued.
    fn queue(f: &Fakes, worktree: &str, path: &str) {
        work(f, worktree, "agent", &[(path, Some("n"))]);
        let (code, out) =
            super::sluice(f, &["submit", BRANCH, "--worktree", worktree, "--no-wait"]);
        assert_eq!(code, 0, "{out}");
    }

    /// How many times `sluice run --rounds <rounds>` read the policy from
    /// git, over a branch whose submission's run never ends, so every
    /// pass runs a round.
    fn policy_reads_over(rounds: &str) -> usize {
        let f = setup();
        f.world.hangs("plugin:test");
        f.world.hangs("tests:t-batch-cards");
        queue(&f, "unit/a", "plugin/lib/plan.py");
        let before = f.world.reads_of(POLICY_PATH);
        let (_, out) = on(
            &f,
            f.seams(),
            &Rounds(Cell::new(0)),
            &["run", "--rounds", rounds],
        );
        assert!(!out.contains("could not be read"), "{out}");
        f.world.reads_of(POLICY_PATH) - before
    }

    /// The policy is read once while the revision stands: six passes whose
    /// rounds read the policy at one revision read it from git as often as
    /// one pass does.
    #[test]
    fn the_policy_is_read_once_while_the_revision_stands() {
        let one = policy_reads_over("1");
        assert!(one >= 1, "a round reads the policy");
        assert_eq!(policy_reads_over("6"), one);
    }

    /// How a run of `rounds` passes over a branch whose revision holds a
    /// policy sluice refuses went, and how many times it read the policy.
    fn refused_over(rounds: &str) -> (i32, String, usize) {
        let f = setup();
        queue(&f, "unit/a", "plugin/lib/plan.py");
        f.world
            .hand_commit(BRANCH, &[(POLICY_PATH, Some("[branches.\"bolt/*\"\n"))]);
        let before = f.world.reads_of(POLICY_PATH);
        let (code, out) = on(
            &f,
            f.seams(),
            &Rounds(Cell::new(0)),
            &["run", "--rounds", rounds],
        );
        (code, out, f.world.reads_of(POLICY_PATH) - before)
    }

    /// A refused policy stays refused at its revision: three passes say the
    /// branch passed by in one pass's words, once, and read the policy from
    /// git as often as one pass does.
    #[test]
    fn a_refused_policy_stays_refused_at_its_revision() {
        let (code, one, reads) = refused_over("1");
        assert_eq!(code, sluice::INTERNAL, "{one}");
        let said = format!("{BRANCH} could not be read, passed by: ");
        let words: Vec<&str> = one.lines().filter(|l| l.starts_with(&said)).collect();
        assert_eq!(words.len(), 1, "{one}");
        let (code, three, again) = refused_over("3");
        assert_eq!(code, sluice::INTERNAL, "{three}");
        let lines: Vec<&str> = three.lines().filter(|l| l.starts_with(&said)).collect();
        assert_eq!(lines, words, "{three}");
        assert_eq!(again, reads);
    }

    /// The fakes, with the records in local files under `dir`.
    fn with_files<'a>(f: &'a Fakes, files: &'a LocalFiles) -> Seams<'a> {
        Seams {
            state: files,
            ..f.seams()
        }
    }

    /// The fakes over local files under a scratch directory holding one
    /// landed submission of the branch.
    fn landed_on_files(kit: &weir_resident::kit::Kit, name: &str) -> (Fakes, std::path::PathBuf) {
        let f = setup();
        let dir = support::folder(kit, name);
        let files = LocalFiles::new(dir.as_path());
        work(&f, "unit/a", "agent", &[("plugin/lib/plan.py", Some("a"))]);
        let (code, out) = on(
            &f,
            with_files(&f, &files),
            &Rounds(Cell::new(0)),
            &["submit", BRANCH, "--worktree", "unit/a"],
        );
        assert_eq!(code, sluice::LANDED, "{out}");
        (f, dir)
    }

    /// A submission of `worktree`'s work, written to the records under
    /// `dir` by another process.
    fn submit_elsewhere(f: &Fakes, dir: &Path, worktree: &str, path: &str) {
        work(f, worktree, "agent-b", &[(path, Some("b"))]);
        let files = LocalFiles::new(dir);
        let s = Sluice::new(with_files(f, &files), &f.clock);
        s.submit(&SubmitRequest {
            head: SubmitHead::Worktree(worktree.into()),
            branch: BRANCH.into(),
            after: vec![],
            priority: 0,
            subject: None,
            trace: None,
            drive: None,
        })
        .unwrap()
        .unwrap();
    }

    /// The state of the branch's submission `id` in the records under
    /// `dir`.
    fn state_of(f: &Fakes, dir: &Path, id: u64) -> String {
        let files = LocalFiles::new(dir);
        let (_, out) = on(
            f,
            with_files(f, &files),
            &Rounds(Cell::new(0)),
            &["status", &id.to_string(), "--json"],
        );
        super::json(&out)["state"]
            .as_str()
            .unwrap_or_default()
            .to_string()
    }

    /// Records are read again once they moved: between three idle passes
    /// the branch's records change on disk under their version, which no
    /// write of sluice's does, and are not walked again; once another
    /// process's submission moves their version, the next pass reads them
    /// whole and queues it, as it always has.
    #[test]
    fn records_are_read_again_once_they_moved() {
        support::in_kit(|kit| {
            let (f, dir) = landed_on_files(&kit, "tick-records");
            let records = dir
                .as_path()
                .join("sluice")
                .join(BRANCH)
                .join("branch.json");
            let kept = std::fs::read(&records).unwrap();
            let between = |n: usize| match n {
                1 => std::fs::write(&records, "not the records\n").unwrap(),
                3 => {
                    std::fs::write(&records, &kept).unwrap();
                    submit_elsewhere(&f, dir.as_path(), "unit/b", "tests/t_cards.py");
                }
                _ => {}
            };
            let pause = Between {
                n: Cell::new(0),
                rounds: 8,
                between: &between,
            };
            let files = LocalFiles::new(dir.as_path());
            let (code, out) = on(
                &f,
                with_files(&f, &files),
                &pause,
                &["run", "--rounds", "9"],
            );
            assert_eq!(code, 0, "walked while their version stood: {out}");
            assert!(!out.contains("could not be read"), "{out}");
            assert_eq!(state_of(&f, dir.as_path(), 2), "landed", "{out}");
        });
    }

    /// Every file under `from`, copied to `to`.
    fn copy(from: &Path, to: &Path) {
        std::fs::create_dir_all(to).unwrap();
        for e in std::fs::read_dir(from).unwrap() {
            let e = e.unwrap();
            let at = to.join(e.file_name());
            match e.file_type().unwrap().is_dir() {
                true => copy(&e.path(), &at),
                false => {
                    std::fs::copy(e.path(), &at).unwrap();
                }
            }
        }
    }

    /// The files of a branch's records under `dir`, by path, leaving out
    /// the version, the lock and anything dotted.
    fn branch_files(dir: &Path) -> std::collections::BTreeMap<String, String> {
        let mut out = std::collections::BTreeMap::new();
        fn visit(at: &Path, base: &Path, out: &mut std::collections::BTreeMap<String, String>) {
            for e in std::fs::read_dir(at).unwrap() {
                let e = e.unwrap();
                let name = e.file_name().to_string_lossy().into_owned();
                if name.starts_with('.') || (at == base && (name == "version" || name == "lock")) {
                    continue;
                }
                match e.file_type().unwrap().is_dir() {
                    true => visit(&e.path(), base, out),
                    false => {
                        let rel = e.path().strip_prefix(base).unwrap().display().to_string();
                        out.insert(rel, std::fs::read_to_string(e.path()).unwrap());
                    }
                }
            }
        }
        visit(dir, dir, &mut out);
        out
    }

    /// A submission written mid-tick is not lost: a write of a submission
    /// to the branch's records stopped with its pending write on disk, none
    /// of its files changed; the next pass reads the records as that write
    /// leaves them, and the submission lands.
    #[test]
    fn a_submission_written_mid_tick_is_not_lost() {
        support::in_kit(|kit| {
            let (f, dir) = landed_on_files(&kit, "tick-pending");
            let branch = dir.as_path().join("sluice").join(BRANCH);
            let between = |n: usize| {
                if n != 1 {
                    return;
                }
                // The write as another process made it, in a copy of the
                // records, left pending here.
                let elsewhere = support::folder(&kit, "tick-pending-elsewhere");
                copy(dir.as_path(), elsewhere.as_path());
                submit_elsewhere(&f, elsewhere.as_path(), "unit/b", "tests/t_cards.py");
                let written = elsewhere.as_path().join("sluice").join(BRANCH);
                let (was, now) = (branch_files(&branch), branch_files(&written));
                let put: std::collections::BTreeMap<&String, &String> = now
                    .iter()
                    .filter(|(p, t)| was.get(*p) != Some(*t))
                    .collect();
                let remove: Vec<&String> = was.keys().filter(|p| !now.contains_key(*p)).collect();
                let version: u64 = std::fs::read_to_string(written.join("version"))
                    .unwrap()
                    .trim()
                    .parse()
                    .unwrap();
                let pending = serde_json::json!({
                    "version": version,
                    "put": put,
                    "append": {},
                    "lengths": {},
                    "remove": remove,
                });
                std::fs::write(branch.join(".pending.json"), pending.to_string()).unwrap();
            };
            let pause = Between {
                n: Cell::new(0),
                rounds: 6,
                between: &between,
            };
            let files = LocalFiles::new(dir.as_path());
            let (code, out) = on(
                &f,
                with_files(&f, &files),
                &pause,
                &["run", "--rounds", "7"],
            );
            assert_eq!(code, 0, "{out}");
            assert!(!branch.join(".pending.json").exists(), "{out}");
            assert_eq!(state_of(&f, dir.as_path(), 2), "landed", "{out}");
            assert!(files.read(BRANCH).unwrap().version > 0);
        });
    }
}

/// `a-check-the-run-did-not-judge-has-no-outcome`: a combination tested
/// again after a run that left a check not run says on which host and why,
/// in `status`, its `--json` and `wait --json`, until its next run has
/// a result.
#[test]
fn status_and_wait_say_why_a_combinations_last_run_had_no_outcome() {
    let why = "the engine is down";
    let f = Fakes::new();
    f.world.init(
        BRANCH,
        &[
            (".config/sluice.toml", POLICY),
            ("plugin/lib/plan.py", "plan"),
        ],
    );
    f.world.task("plugin:test", "plugin/");
    f.world.cannot_run("plugin:test", Some(why));
    work(&f, "unit/a", "agent-a", &[("plugin/a", Some("a"))]);
    sluice(&f, &["submit", BRANCH, "--worktree", "unit/a", "--no-wait"]);

    let said =
        format!("its last run, on this-host, had no outcome: plugin:test could not run: {why}");
    let testing = |text: &str| {
        text.lines()
            .find(|l| l.starts_with(&format!("  testing {BRANCH} + #1 ")))
            .map(str::to_string)
    };
    for _ in 0..8 {
        sluice(&f, &["step", BRANCH]);
        let (_, text) = sluice(&f, &["status", BRANCH]);
        if testing(&text).is_some_and(|l| l.contains("had no outcome")) {
            break;
        }
    }
    let (_, text) = sluice(&f, &["status", BRANCH]);
    assert!(testing(&text).is_some_and(|l| l.ends_with(&said)), "{text}");
    let lost = serde_json::json!([{
        "host": "this-host",
        "not_run": [{ "task": "plugin:test", "reason": why }],
    }]);
    let (_, one) = sluice(&f, &["status", "1", "--json"]);
    assert_eq!(json(&one)["lost"], lost, "{one}");
    let (code, out) = sluice(&f, &["wait", "1", "--timeout", "2s", "--json"]);
    assert_eq!(code, sluice::WAITING, "{out}");
    assert_eq!(json(&out)["lost"], lost, "{out}");

    // Its next run has a result: nothing is said of the one that had none.
    f.world.cannot_run("plugin:test", None);
    let (code, out) = sluice(&f, &["wait", "1", "--timeout", "60s"]);
    assert_eq!(code, 0, "{out}");
    let (_, text) = sluice(&f, &["status", BRANCH]);
    assert!(!text.contains("had no outcome"), "{text}");
    let (_, one) = sluice(&f, &["status", "1", "--json"]);
    let one = json(&one);
    assert_eq!(one["state"], "landed", "{one}");
    assert!(one.get("lost").is_none(), "{one}");
}

/// `a-run-that-needs-an-engine-goes-only-to-a-host-with-one`: a
/// combination whose run this host turned down for its container engine
/// says so in `status`, its `--json` and `wait --json`, naming the host
/// and why; one that waits for nothing says nothing of it.
#[test]
fn status_and_wait_say_a_combination_waits_for_a_host_whose_engine_answers() {
    let why = "no container engine answers: no socket at /var/run/docker.sock";
    let f = Fakes::new();
    f.world.init(
        BRANCH,
        &[
            (
                ".config/sluice.toml",
                &format!("{POLICY}\n[executor]\ndocker = true\n"),
            ),
            ("plugin/lib/plan.py", "plan"),
        ],
    );
    f.world.task("plugin:test", "plugin/");
    f.world.engine_unmet(Some(why));
    work(&f, "unit/a", "agent-a", &[("plugin/a", Some("a"))]);
    sluice(&f, &["submit", BRANCH, "--worktree", "unit/a", "--no-wait"]);
    sluice(&f, &["step", BRANCH]);

    let said =
        format!("waiting for a host that can run its tests as its policy asks: this-host: {why}");
    let (_, text) = sluice(&f, &["status", BRANCH]);
    assert!(
        text.lines()
            .any(|l| l.starts_with(&format!("  testing {BRANCH} + #1 ")) && l.ends_with(&said)),
        "{text}"
    );
    let (_, one) = sluice(&f, &["status", "1", "--json"]);
    let one = json(&one);
    let combination = one["tested"]["combination"].clone();
    assert_eq!(one["waiting"], serde_json::json!({ "this-host": why }));
    let (_, out) = sluice(&f, &["status", BRANCH, "--json"]);
    assert_eq!(
        json(&out)["waiting"],
        serde_json::json!([{
            "submissions": [1],
            "combination": combination,
            "waiting": { "this-host": why },
        }])
    );
    let (code, out) = sluice(&f, &["wait", "1", "--timeout", "2s", "--json"]);
    assert_eq!(code, sluice::WAITING, "{out}");
    assert_eq!(
        json(&out)["waiting"],
        serde_json::json!({ "this-host": why })
    );

    // Its engine answers: the run is taken, and nothing waits.
    f.world.engine_unmet(None);
    f.world.hold_runs(true);
    sluice(&f, &["step", BRANCH]);
    let (_, text) = sluice(&f, &["status", BRANCH]);
    assert!(!text.contains("waiting for a host"), "{text}");
    let (_, out) = sluice(&f, &["status", BRANCH, "--json"]);
    assert_eq!(json(&out)["waiting"], serde_json::json!([]));
}

/// `a-number-two-branches-hold-names-neither-alone`: a number more than one
/// branch holds names none of them alone; a lookup by it is refused naming
/// each, and `wait`, `status`, `amend` and `withdraw` take `--branch` to
/// name one.
mod number_on_two_branches {
    use super::*;

    /// The first branch that holds the number.
    const A: &str = "bolt/a";

    /// The second, listed after `bolt/a`.
    const B: &str = "bolt/b";

    /// A branch whose records cannot be read, listed after both.
    const C: &str = "bolt/c";

    /// The number both branches hold.
    const N: &str = "26";

    /// `branch` made, under the bolts' policy.
    fn branch(f: &Fakes, name: &str) {
        f.world.init(
            name,
            &[(".config/sluice.toml", POLICY), ("plugin/lib/plan.py", "p")],
        );
    }

    /// A submission from `worktree` to `branch`, on its tip, numbered `n`.
    fn submit_as(f: &Fakes, n: u64, branch: &str, worktree: &str) {
        let head = f.world.work(
            &f.world.tip(branch),
            &[(&format!("plugin/{worktree}"), Some("n"))],
        );
        f.world
            .session(worktree, &format!("agent-{worktree}"), &head);
        f.world.numbers_from(n);
        let (code, out) = sluice(f, &["submit", branch, "--worktree", worktree, "--no-wait"]);
        assert_eq!(code, 0, "{out}");
    }

    /// Submission 26 queued on `bolt/a` and on `bolt/b`.
    fn both_queued() -> Fakes {
        let f = setup();
        branch(&f, A);
        branch(&f, B);
        submit_as(&f, 26, A, "unit/a");
        submit_as(&f, 26, B, "unit/b");
        f
    }

    /// [`both_queued`], with `bolt/c` holding a submission of its own and
    /// every read of its records failing with [`UNREADABLE`].
    fn both_and_unread() -> Fakes {
        let f = both_queued();
        branch(&f, C);
        submit_as(&f, 40, C, "unit/c");
        f.world.fail_state_reads(C, Some(UNREADABLE));
        f
    }

    /// `branch`'s submission 26, as `sluice status 26 --branch` shows it.
    fn on(f: &Fakes, branch: &str) -> serde_json::Value {
        let (code, out) = sluice(f, &["status", N, "--branch", branch, "--json"]);
        assert_eq!(code, 0, "{out}");
        let v = json(&out);
        assert_eq!(v["branch"], branch, "{v}");
        v
    }

    /// Amend, withdraw and status given the branch act on and show that
    /// branch's submission, and leave the other as it was.
    #[test]
    fn each_command_given_the_branch_acts_on_that_branchs_submission() {
        let f = both_queued();
        let (code, out) = sluice(&f, &["amend", N, "--branch", B, "--priority", "5"]);
        assert_eq!((code, out.as_str()), (0, "amended #26\n"));
        let (code, out) = sluice(&f, &["withdraw", N, "--branch", A]);
        assert_eq!((code, out.as_str()), (0, "withdrew #26\n"));

        let b = on(&f, B);
        assert_eq!(
            (b["state"].clone(), b["priority"].clone()),
            ("queued".into(), 5.into())
        );
        let a = on(&f, A);
        assert_eq!(
            (a["state"].clone(), a["priority"].clone()),
            ("withdrawn".into(), 0.into())
        );

        let (code, out) = sluice(&f, &["status", N, "--branch", B]);
        assert_eq!(code, 0, "{out}");
        assert!(out.contains(B) && !out.contains(A), "{out}");
    }

    /// A wait given the branch follows that branch's submission to its
    /// landing, never the other's, which the host process moves as its own.
    #[test]
    fn a_wait_given_the_branch_follows_it_to_its_landing() {
        let f = both_queued();
        let (code, out) = sluice(&f, &["wait", N, "--branch", B, "--json"]);
        assert_eq!(code, LANDED, "{out}");
        let v = json(&out);
        assert_eq!(
            (v["id"].clone(), v["branch"].clone(), v["state"].clone()),
            (26.into(), B.into(), "landed".into())
        );
        assert_eq!(on(&f, A)["branch"], A);
    }

    /// Given the branch, a command reads it alone, and names no other
    /// branch that cannot be read.
    #[test]
    fn another_branch_that_cannot_be_read_is_not_named() {
        let f = both_and_unread();
        for args in [
            &["status", N, "--branch", A][..],
            &["status", N, "--branch", A, "--json"],
        ] {
            let (code, out) = sluice(&f, args);
            assert_eq!(code, 0, "{args:?}: {out}");
            assert!(out.contains(A), "{args:?}: {out}");
            assert!(!out.contains(C) && !out.contains(B), "{args:?}: {out}");
        }
    }

    /// The branch named holds no such number: no submission there, with the
    /// exit no submission has, and its status next.
    #[test]
    fn a_branch_named_holding_no_such_number_is_no_submission_there() {
        let f = both_queued();
        for args in [
            &["status", "27", "--branch", A][..],
            &["wait", "27", "--branch", A],
        ] {
            let (code, out) = sluice(&f, args);
            assert_eq!(
                (code, out.as_str()),
                (FAILED, "no submission 27 on bolt/a\n"),
                "{args:?}"
            );
        }
        let (code, out) = sluice(&f, &["status", "27", "--branch", A, "--json"]);
        assert_eq!(code, FAILED, "{out}");
        let v = json(&out);
        assert_eq!(v["error"]["kind"], "not_found", "{v}");
        assert_eq!(v["error"]["message"], "no submission 27 on bolt/a");
        assert_eq!(
            v["error"]["next"],
            serde_json::json!(["sluice status bolt/a"])
        );

        for args in [
            &["amend", "27", "--branch", A, "--priority", "1"][..],
            &["withdraw", "27", "--branch", A],
        ] {
            let (code, out) = sluice(&f, args);
            assert_eq!(code, 2, "{args:?}: {out}");
            assert_eq!(
                out, "refused: no submission 27 on bolt/a: sluice status bolt/a lists its queue\n",
                "{args:?}"
            );
        }
    }

    /// The branch named cannot be read: the number is on none of the
    /// branches sluice could read, that branch named alone, exit 3.
    #[test]
    fn a_branch_named_that_cannot_be_read_is_named() {
        let f = both_and_unread();
        let (code, out) = sluice(&f, &["wait", N, "--branch", C]);
        assert_eq!(code, sluice::INTERNAL, "{out}");
        assert_eq!(
            out,
            format!(
                "submission 26 is on none of the branches sluice could read\n\
                 {C} could not be read: {UNREADABLE}\n"
            )
        );
    }

    /// Submission 26 queued on `bolt/a`, and submission 26 landed on
    /// `bolt/b`.
    fn queued_and_landed() -> Fakes {
        let f = setup();
        branch(&f, A);
        branch(&f, B);
        submit_as(&f, 26, B, "unit/b");
        let (code, out) = sluice(&f, &["wait", N, "--json"]);
        assert_eq!(code, LANDED, "{out}");
        submit_as(&f, 26, A, "unit/a");
        f
    }

    /// The refusal's first line, for `ask`.
    fn refusal(ask: &str) -> String {
        format!(
            "refused: submission 26 is on more than one branch: bolt/a, bolt/b; name one with \
             --branch, as {ask} 26 --branch bolt/a"
        )
    }

    /// The branches' records' versions, which a write or a round moves.
    fn versions(f: &Fakes) -> (u64, u64) {
        (f.world.version(A), f.world.version(B))
    }

    /// A withdrawal of a number two branches hold is refused naming both,
    /// exit 2, and both are as they were.
    #[test]
    fn a_number_two_branches_hold_is_refused_naming_both() {
        let f = queued_and_landed();
        let before = versions(&f);
        let (code, out) = sluice(&f, &["withdraw", N]);
        assert_eq!(code, 2, "{out}");
        assert_eq!(out, format!("{}\n", refusal("sluice withdraw")));
        assert_eq!(versions(&f), before);
        assert_eq!(on(&f, A)["state"], "queued");
        assert_eq!(on(&f, B)["state"], "landed");
    }

    /// Status and amend are refused the same way, exit 2, and no priority
    /// changes.
    #[test]
    fn status_and_amend_are_refused_the_same_way() {
        let f = both_queued();
        let before = versions(&f);
        for (ask, args) in [
            ("sluice status", &["status", N][..]),
            ("sluice amend", &["amend", N, "--priority", "5"]),
        ] {
            let (code, out) = sluice(&f, args);
            assert_eq!(code, 2, "{args:?}: {out}");
            assert_eq!(out, format!("{}\n", refusal(ask)), "{args:?}");
        }
        assert_eq!(versions(&f), before);
        assert_eq!(on(&f, A)["priority"], 0);
        assert_eq!(on(&f, B)["priority"], 0);
    }

    /// A branch that could not be read is named beside those that hold the
    /// number, with its words, a line of its own.
    #[test]
    fn the_refusal_names_a_branch_that_could_not_be_read() {
        let f = both_and_unread();
        let (code, out) = sluice(&f, &["status", N]);
        assert_eq!(code, 2, "{out}");
        assert_eq!(
            out,
            format!(
                "{}\n{C} could not be read: {UNREADABLE}\n",
                refusal("sluice status")
            )
        );
    }

    /// Under `--json`, the refused document, its message the lines joined
    /// by `; `, and next the command once per branch.
    #[test]
    fn under_json_the_refusal_names_a_command_per_branch() {
        let f = both_and_unread();
        let (code, out) = sluice(&f, &["withdraw", N, "--json"]);
        assert_eq!(code, 2, "{out}");
        let v = json(&out);
        assert_eq!(v["error"]["kind"], "refused", "{v}");
        let first = refusal("sluice withdraw");
        assert_eq!(
            v["error"]["message"],
            format!(
                "{}; {C} could not be read: {UNREADABLE}",
                first.strip_prefix("refused: ").unwrap()
            )
        );
        assert_eq!(
            v["error"]["next"],
            serde_json::json!([
                "sluice withdraw 26 --branch bolt/a",
                "sluice withdraw 26 --branch bolt/b"
            ])
        );
    }

    /// A wait on a number two branches hold is refused, exits 64, never a
    /// conflict's 2, and runs no round.
    #[test]
    fn a_wait_refused_exits_64_and_runs_no_round() {
        let f = both_queued();
        let before = versions(&f);
        let (code, out) = sluice(&f, &["wait", N, "--json"]);
        assert_eq!(code, sluice::USAGE, "{out}");
        let v = json(&out);
        assert_eq!(v["error"]["kind"], "refused", "{v}");
        assert_eq!(
            v["error"]["next"],
            serde_json::json!([
                "sluice wait 26 --branch bolt/a",
                "sluice wait 26 --branch bolt/b"
            ])
        );
        assert_eq!(versions(&f), before);
        assert!(f.world.started().is_empty(), "a round ran");
        let (code, out) = sluice(&f, &["wait", N]);
        assert_eq!(
            (code, out),
            (sluice::USAGE, format!("{}\n", refusal("sluice wait")))
        );
    }

    /// `sluice wait --help` says 64 is also a number more than one branch
    /// holds, given with no `--branch`.
    #[test]
    fn wait_help_says_64_for_a_number_two_branches_hold() {
        let help = Cli::try_parse_from(["sluice", "wait", "--help"])
            .unwrap_err()
            .to_string();
        assert!(
            help.contains(
                "64   a command line sluice cannot read; or the number is on more than\n       \
                 one branch and no --branch names one: each branch is named"
            ),
            "{help}"
        );
    }

    /// A waiting submit given a number another branch holds follows its own
    /// branch's submission to its landing, never the other's, which the
    /// host process moves as its own.
    #[test]
    fn a_waiting_submit_follows_its_own_branch_to_its_landing() {
        let f = setup();
        branch(&f, A);
        branch(&f, B);
        submit_as(&f, 1, A, "unit/a");
        let head = f
            .world
            .work(&f.world.tip(B), &[("plugin/unit/b", Some("n"))]);
        f.world.session("unit/b", "agent-unit/b", &head);
        f.world.numbers_from(1);
        let (code, out) = sluice(&f, &["submit", B, "--worktree", "unit/b", "--json"]);
        assert_eq!(code, LANDED, "{out}");
        let v = json(&out);
        assert_eq!(
            (v["id"].clone(), v["branch"].clone(), v["state"].clone()),
            (1.into(), B.into(), "landed".into())
        );
        let (_, out) = sluice(&f, &["status", "1", "--branch", A, "--json"]);
        assert_eq!(json(&out)["branch"], A, "{out}");
    }

    /// A command given the branch names it in every command it suggests for
    /// the submission, in its text and its `next`.
    #[test]
    fn a_hint_names_the_branch_the_command_was_given() {
        let f = setup();
        branch(&f, A);
        branch(&f, B);
        submit_as(&f, 26, B, "unit/b");
        f.world.hold_runs(true);
        sluice(&f, &["step", B]);
        submit_as(&f, 26, A, "unit/a");

        let args = ["amend", N, "--branch", B, "--priority", "5"];
        let (code, out) = sluice(&f, &args);
        assert_eq!(code, 2, "{out}");
        assert_eq!(
            out,
            "refused: #26 is under test; its order is fixed: sluice status 26 --branch bolt/b \
             follows it, or sluice withdraw 26 --branch bolt/b takes it out\n"
        );
        let (_, out) = sluice(&f, &[&args[..], &["--json"]].concat());
        assert_eq!(
            json(&out)["error"]["next"],
            serde_json::json!([
                "sluice status 26 --branch bolt/b",
                "sluice withdraw 26 --branch bolt/b"
            ])
        );

        // Another's to change: asked again as its agent, on its branch.
        let (code, out) = sluice(
            &f,
            &["withdraw", N, "--branch", A, "--as", "someone", "--json"],
        );
        assert_eq!(code, 2, "{out}");
        assert_eq!(
            json(&out)["error"]["next"],
            serde_json::json!([
                "sluice withdraw 26 --branch bolt/a --as agent-unit/a",
                "sluice withdraw 26 --branch bolt/a --as operator"
            ])
        );
        assert_eq!(on(&f, A)["priority"], 0);
        assert_eq!(on(&f, A)["state"], "queued");
    }

    /// `--branch` goes with a number; with a branch, or with `status` and
    /// no target, it is a command line sluice cannot read.
    #[test]
    fn branch_with_a_branch_target_is_a_usage_error() {
        let f = both_queued();
        let (code, out) = sluice(&f, &["wait", "main", "--branch", A]);
        assert_eq!(code, sluice::USAGE, "{out}");
        assert_eq!(
            out,
            "sluice wait: --branch names the branch of a submission's number; main is a branch\n"
        );
        let (code, out) = sluice(&f, &["status", B, "--branch", A, "--json"]);
        assert_eq!(code, sluice::USAGE, "{out}");
        assert_eq!(
            out,
            "sluice status: --branch names the branch of a submission's number; bolt/b is a \
             branch\n"
        );
        let (code, out) = sluice(&f, &["status", "--branch", A]);
        assert_eq!(code, sluice::USAGE, "{out}");
        assert!(
            out.starts_with("sluice status: --branch names the branch"),
            "{out}"
        );
    }

    /// `sluice <args>` as run in the worktree on `worktree`, which
    /// `sluice host` gives a status, an amend or a withdrawal as the
    /// folder its client ran in.
    fn sluice_in(f: &Fakes, worktree: &str, args: &[&str]) -> (i32, String) {
        let cli =
            Cli::try_parse_from(std::iter::once("sluice").chain(args.iter().copied())).unwrap();
        sluice_cli(
            f,
            Cli {
                worktree: worktree.into(),
                ..cli
            },
        )
    }

    /// Status, amend and withdraw of a number two branches hold, run in the
    /// worktree that submitted one of them, act on that one, and leave the
    /// other as it was.
    #[test]
    fn a_worktree_takes_its_own_submission_of_the_number() {
        let f = both_queued();
        let (code, out) = sluice_in(&f, "unit/b", &["status", N, "--json"]);
        assert_eq!(code, 0, "{out}");
        assert_eq!(json(&out)["branch"], B, "{out}");
        let (code, out) = sluice_in(&f, "unit/a", &["status", N]);
        assert_eq!(code, 0, "{out}");
        assert!(out.contains(A) && !out.contains(B), "{out}");

        let (code, out) = sluice_in(&f, "unit/b", &["amend", N, "--priority", "5"]);
        assert_eq!((code, out.as_str()), (0, "amended #26\n"));
        let (code, out) = sluice_in(&f, "unit/a", &["withdraw", N]);
        assert_eq!((code, out.as_str()), (0, "withdrew #26\n"));

        let b = on(&f, B);
        assert_eq!(
            (b["state"].clone(), b["priority"].clone()),
            ("queued".into(), 5.into())
        );
        let a = on(&f, A);
        assert_eq!(
            (a["state"].clone(), a["priority"].clone()),
            ("withdrawn".into(), 0.into())
        );
    }

    /// A wait on a number two branches hold, run in the worktree that
    /// submitted one of them, follows that one to its landing.
    #[test]
    fn a_wait_in_the_worktree_follows_its_own_submission() {
        let f = both_queued();
        let (code, out) = sluice(&f, &["wait", N, "--worktree", "unit/b", "--json"]);
        assert_eq!(code, LANDED, "{out}");
        let v = json(&out);
        assert_eq!(
            (v["id"].clone(), v["branch"].clone(), v["state"].clone()),
            (26.into(), B.into(), "landed".into())
        );
    }

    /// On a branch that takes pull requests, the worktree's own submission
    /// is the request's opened from its branch, as the inbox reads it: a
    /// wait and a status in that worktree take it, and in another worktree
    /// are refused naming both branches.
    #[test]
    fn a_pull_requests_submission_is_the_worktree_it_was_opened_from() {
        let f = setup();
        branch(&f, A);
        branch(&f, B);
        submit_as(&f, 26, A, "unit/a");
        let head = f
            .world
            .work(&f.world.tip(B), &[("plugin/pull-9", Some("n"))]);
        f.world.session("pull/9", "agent-unit/b", &head);
        f.world.opened_from("pull/9", "unit/b");
        let head = f.world.tip(B);
        f.world.session("unit/b", "agent-unit/b", &head);
        f.world.numbers_from(26);
        let (code, out) = sluice(&f, &["submit", B, "--worktree", "pull/9", "--no-wait"]);
        assert_eq!(code, 0, "{out}");

        let (code, out) = sluice_in(&f, "unit/b", &["status", N, "--json"]);
        assert_eq!(code, 0, "{out}");
        assert_eq!(json(&out)["branch"], B, "{out}");
        let (code, out) = sluice_in(&f, "unit/c", &["status", N]);
        assert_eq!(code, 2, "{out}");
        assert_eq!(out, format!("{}\n", refusal("sluice status")));
        let (code, out) = sluice(&f, &["wait", N, "--worktree", "unit/b", "--json"]);
        assert_eq!(code, LANDED, "{out}");
        assert_eq!(json(&out)["branch"], B, "{out}");
    }

    /// A worktree's own submission names a refusal's branch where it holds
    /// a number it changes; the refusal names that branch in each command
    /// it gives.
    #[test]
    fn a_refusal_in_the_worktree_names_its_own_branch() {
        let f = both_queued();
        let (code, out) = sluice_in(&f, "unit/a", &["withdraw", N, "--as", "someone", "--json"]);
        assert_eq!(code, 2, "{out}");
        assert_eq!(
            json(&out)["error"]["next"],
            serde_json::json!([
                "sluice withdraw 26 --branch bolt/a --as agent-unit/a",
                "sluice withdraw 26 --branch bolt/a --as operator"
            ])
        );
        assert_eq!(on(&f, A)["state"], "queued");
    }

    /// Run in a worktree that submitted neither, or in a folder no driver
    /// names a session of, a number two branches hold is refused naming
    /// both, as before, and nothing is done.
    #[test]
    fn a_worktree_that_submitted_neither_is_refused_naming_both() {
        let f = both_queued();
        let head = f.world.tip(A);
        f.world.session("unit/c", "agent-unit/c", &head);
        let before = versions(&f);
        for worktree in ["unit/c", "/nowhere"] {
            for (ask, args) in [
                ("sluice status", &["status", N][..]),
                ("sluice amend", &["amend", N, "--priority", "5"]),
                ("sluice withdraw", &["withdraw", N]),
            ] {
                let (code, out) = sluice_in(&f, worktree, args);
                assert_eq!(code, 2, "{worktree} {args:?}: {out}");
                assert_eq!(out, format!("{}\n", refusal(ask)), "{worktree} {args:?}");
            }
            let (code, out) = sluice(&f, &["wait", N, "--worktree", worktree]);
            assert_eq!(
                (code, out),
                (sluice::USAGE, format!("{}\n", refusal("sluice wait")))
            );
        }
        assert_eq!(versions(&f), before);
    }

    /// A worktree that submitted the number on both branches names neither
    /// alone, and is refused naming both.
    #[test]
    fn a_worktree_that_submitted_it_on_both_is_refused_naming_both() {
        let f = setup();
        branch(&f, A);
        branch(&f, B);
        submit_as(&f, 26, A, "unit/a");
        submit_as(&f, 26, B, "unit/a");
        let (code, out) = sluice_in(&f, "unit/a", &["status", N]);
        assert_eq!(code, 2, "{out}");
        assert_eq!(out, format!("{}\n", refusal("sluice status")));
    }

    /// Where another branch cannot be read, the worktree's own submission
    /// names no branch alone, since the branch it cannot read may hold the
    /// number from it too; the refusal names that branch, as before.
    #[test]
    fn a_branch_that_cannot_be_read_keeps_the_refusal() {
        let f = both_and_unread();
        let (code, out) = sluice_in(&f, "unit/b", &["status", N]);
        assert_eq!(code, 2, "{out}");
        assert_eq!(
            out,
            format!(
                "{}\n{C} could not be read: {UNREADABLE}\n",
                refusal("sluice status")
            )
        );
    }

    /// A submit that does not wait names its submission with its branch
    /// and gives the command that follows it from any folder, in its text
    /// and under `--json`; that command follows it to its landing whatever
    /// other branch holds its number.
    #[test]
    fn a_submits_answer_gives_the_wait_that_names_its_branch() {
        let f = setup();
        branch(&f, A);
        branch(&f, B);
        submit_as(&f, 26, A, "unit/a");
        let head = f
            .world
            .work(&f.world.tip(B), &[("plugin/unit/b", Some("n"))]);
        f.world.session("unit/b", "agent-unit/b", &head);
        f.world.numbers_from(26);
        let (code, out) = sluice(
            &f,
            &["submit", B, "--worktree", "unit/b", "--no-wait", "--json"],
        );
        assert_eq!(code, 0, "{out}");
        let v = json(&out);
        assert_eq!(
            v,
            serde_json::json!({
                "id": 26, "branch": B, "ahead": [], "wait": "sluice wait 26 --branch bolt/b",
            })
        );

        let head = f
            .world
            .work(&f.world.tip(A), &[("plugin/unit/c", Some("n"))]);
        f.world.session("unit/c", "agent-unit/c", &head);
        f.world.numbers_from(27);
        let (code, out) = sluice(&f, &["submit", A, "--worktree", "unit/c", "--no-wait"]);
        assert_eq!(code, 0, "{out}");
        assert_eq!(
            out,
            "submission 27 to bolt/a · 1 queued ahead (#26)\n\
             sluice wait 27 --branch bolt/a follows it\n"
        );

        let wait: Vec<&str> = v["wait"].as_str().unwrap().split(' ').skip(1).collect();
        let (code, out) = sluice(&f, &[&wait[..], &["--json"]].concat());
        assert_eq!(code, LANDED, "{out}");
        let v = json(&out);
        assert_eq!(
            (v["id"].clone(), v["branch"].clone(), v["state"].clone()),
            (26.into(), B.into(), "landed".into())
        );
    }
}

/// A run handed over counts its passes: a `sluice run --rounds 3` that
/// followed one pass of the host process and handed over what it carries
/// follows on from what it handed over, and ends after two passes more,
/// saying again nothing it said.
#[test]
fn a_run_handed_over_keeps_following_and_counts_its_passes() {
    use sluice::subscriber::Runner;
    use sluice::{Driven, Following};
    let f = one_queued();
    f.world.hold_runs(true);
    let host = support::FakeHost::new(f.world.clone(), 0);
    let s = sluice_core::Sluice::new(f.seams(), &f.clock);
    let here = sluice::host_process::Here {
        s: &s,
        host: &host,
        pulls: &(),
        clock: &f.clock,
    };
    let pause = Rounds(Cell::new(0));
    let mut out = Vec::new();

    let mut following = Following::new(Some(3));
    following.start().unwrap();
    let folder = std::path::PathBuf::from(".");
    let tick = following.tick();
    let mut runner = Runner::new(&host.process, Some(&here), folder.clone(), tick);
    let first = following
        .next(&mut runner, &f.clock, &pause, &mut out)
        .unwrap();
    assert_eq!(first, Driven::Next);
    let doc = sluice::hand_over::HandOver {
        settings: String::new(),
        tables: vec!["[telemetry]".into()],
        passes: following.passes(),
        told: following.told(),
    };
    assert_eq!((doc.passes, doc.told), (1, true));

    let mut afresh = Following::handed(Some(3), &doc);
    let mut runner = Runner::new(&host.process, Some(&here), folder, tick);
    let next = afresh
        .next(&mut runner, &f.clock, &pause, &mut out)
        .unwrap();
    assert_eq!(next, Driven::Next);
    let last = afresh
        .next(&mut runner, &f.clock, &pause, &mut out)
        .unwrap();
    assert_eq!(last, Driven::Ended(0));
    assert_eq!(afresh.passes(), 3);
    assert!(afresh.told(), "it says again nothing it said");
}

/// `main` on `origin`, its runs for `macos-arm64`, which this world's
/// hosts are not, taken by the `forge` pool on GitHub Actions; `a/` holds
/// `a:test`, tagged `gate`.
const POOLED: &str = "[tests]\nrunner = \"fake\"\n\n[checkout]\n\n\
    [branches.main]\nrequire = [\"#gate\"]\nparallel = 4\ntimeout = \"20m\"\n\
    trust = [\"box\", \"forge\"]\nremote = \"origin\"\nsystems = [\"macos-arm64\"]\n\
    \n[signers.box]\nssh = \"box ssh-ed25519 AAAA\"\n\
    \n[signers.forge]\ngithub = { workflow = \".github/workflows/sluice.yml\", ref = \"refs/heads/main\" }\n\
    \n[pools.forge]\ngithub = { workflow = \".github/workflows/sluice.yml\" }\nsigner = \"forge\"\n\
    runners = { macos-arm64 = \"macos-15\" }\n\
    \n[systems]\nlinux-x64 = { os = \"linux\", arch = \"x86_64\" }\n\
    macos-arm64 = { os = \"macos\", arch = \"aarch64\" }\n";

/// A world whose `main` holds `projects`, each `<p>/lib` with its check
/// `<p>:test`, and one submission changing each, whose run the lead, host
/// `a` with no room of its own, claimed for the pool and dispatched; the
/// world's host is then `runner`, the pool's job's. The claim is answered.
fn pooled(f: &Fakes, projects: &[&str]) -> String {
    pooled_as(f, POOLED, projects)
}

/// [`pooled`], under `policy`.
fn pooled_as(f: &Fakes, policy: &str, projects: &[&str]) -> String {
    let libs: Vec<(String, String)> = projects
        .iter()
        .map(|p| (format!("{p}/lib"), format!("{p}1")))
        .collect();
    let files: Vec<(&str, &str)> = libs.iter().map(|(p, c)| (p.as_str(), c.as_str())).collect();
    init_pooled(f, "main", policy, &files);
    for p in projects {
        f.world.task(&format!("{p}:test"), &format!("{p}/"));
    }
    let changes: Vec<(String, String)> = projects
        .iter()
        .map(|p| (format!("{p}/lib"), format!("{p}2")))
        .collect();
    let changes: Vec<(&str, Option<&str>)> = changes
        .iter()
        .map(|(p, c)| (p.as_str(), Some(c.as_str())))
        .collect();
    let head = f.world.work(&f.world.tip("main"), &changes);
    pooled_head(f, "main", &head).claim
}

/// `head` submitted to `branch`, whose run the lead, host `a` with no room
/// of its own, claimed for the pool and dispatched; the world's host is
/// then `runner`, the pool's job's. The one job launched is answered.
fn pooled_head(f: &Fakes, branch: &str, head: &Rev) -> sluice_seams::Launch {
    submit_pooled(f, branch, head);
    let launches = f.world.launches();
    assert_eq!(launches.len(), 1, "the pool's job dispatched");
    f.world.be_host("runner");
    launches[0].clone()
}

/// `head` submitted to `branch`, and one round of its lead, host `a` with
/// no room of its own, on it.
fn submit_pooled(f: &Fakes, branch: &str, head: &Rev) {
    f.world.session("unit/a", "agent-a", head);
    f.world.be_host("a");
    f.world.signs_as("box");
    f.world.no_room();
    let lead = pool_lead(f);
    lead.submit(&sluice_core::SubmitRequest {
        head: sluice_core::SubmitHead::Worktree("unit/a".into()),
        branch: branch.into(),
        after: Vec::new(),
        priority: 0,
        subject: None,
        trace: None,
        drive: None,
    })
    .unwrap()
    .expect("accepted");
    lead.step(branch).unwrap();
}

/// Host `a`, which leads `main` and has no room of its own.
fn pool_lead(f: &Fakes) -> sluice_core::Sluice<'_> {
    f.sluice().as_peer(sluice_core::Peer {
        name: "a".into(),
        repository: "this-repository".into(),
        lease: Duration::from_secs(300),
        alive: Duration::from_secs(120),
        signer: Some("box".into()),
        systems: None,
        expire_after: sluice_core::EXPIRE_AFTER,
        version: None,
    })
}

/// The runs of `main`'s first combination, as its records hold them.
fn pooled_runs(f: &Fakes) -> Vec<sluice_core::records::SystemRun> {
    runs_on(f, "main")
}

/// The runs of `branch`'s first combination, as its records hold them.
fn runs_on(f: &Fakes, branch: &str) -> Vec<sluice_core::records::SystemRun> {
    let snap = f.sluice().seams().state.read(branch).unwrap();
    let doc = sluice_core::line::Line::load(branch, snap).unwrap().doc;
    doc.candidates[0].runs.clone()
}

/// satisfies: `a-launched-run-runs-in-one-job-and-is-signed-in-another`: a
/// pool's run job runs the run's checks and writes its report, and records
/// nothing; a claim that holds no run of the branch starts nothing, and
/// says why.
#[test]
fn job_run_writes_its_report_and_records_nothing() {
    support::in_kit(|kit| {
        let f = Fakes::new();
        let claim = pooled(&f, &["a"]);
        // The lead writes the run running from its run job's start, before
        // the job reads its records.
        f.world.be_host("a");
        let since = "2026-11-16T03:00:00Z".to_string();
        f.world.move_job(
            &claim,
            sluice_seams::Job::Running {
                since: since.clone(),
            },
        );
        pool_lead(&f).step("main").unwrap();
        f.world.be_host("runner");
        let runs = pooled_runs(&f);
        assert_eq!(runs[0].state, sluice_core::records::RunState::Running);
        assert_eq!(runs[0].running.as_deref(), Some(since.as_str()));
        let version = f.world.version("main");
        let results = f.world.results_log();
        let out = support::folder(&kit, "job-run");
        let dir = out.as_path().join("sluice-run");
        let (code, said) = sluice(
            &f,
            &[
                "job",
                "run",
                "--claim",
                &claim,
                "--branch",
                "main",
                "--out",
                dir.to_str().unwrap(),
                "--checkout",
                out.as_path().join("sluice-checkout").to_str().unwrap(),
            ],
        );
        assert_eq!(code, 0, "{said}");
        assert!(said.contains("1 passed, 0 failed"), "{said}");
        let report: sluice_seams::RunReport =
            serde_json::from_slice(&std::fs::read(dir.join("report.json")).unwrap()).unwrap();
        assert_eq!(report.tasks.len(), 1);
        assert_eq!(report.tasks[0].task, "a:test");
        assert_eq!(report.tasks[0].outcome, Outcome::Pass);
        let keys = std::fs::read_to_string(dir.join("proof/keys")).unwrap();
        assert!(keys.starts_with("a:test "), "{keys}");
        assert_eq!(f.world.version("main"), version, "no state written");
        assert_eq!(f.world.results_log(), results, "nothing recorded");
        assert_eq!(pooled_runs(&f), runs, "the run as the lead left it");

        // A claim that holds no run of the branch starts nothing, and says why.
        let none = out.as_path().join("none");
        let (code, said) = sluice(
            &f,
            &[
                "job",
                "run",
                "--claim",
                "pool/forge/99",
                "--branch",
                "main",
                "--out",
                none.to_str().unwrap(),
                "--checkout",
                out.as_path().join("none-checkout").to_str().unwrap(),
            ],
        );
        assert_eq!(code, sluice::INTERNAL, "{said}");
        let why = std::fs::read_to_string(none.join("why")).unwrap();
        assert!(
            why.contains("no run of main waits for its job under pool/forge/99"),
            "{why}"
        );
        assert!(!none.join("report.json").exists());
        assert!(
            !out.as_path().join("none-checkout").exists(),
            "no checkout made, no file"
        );
    });
}

/// `POOLED` with its pool on GitHub, naming `setup`, a line of its table.
fn setup_on_github(setup: &str) -> String {
    POOLED.replace("[pools.forge]", "[pools.github]").replace(
        "signer = \"forge\"\n",
        &format!("signer = \"forge\"\n{setup}"),
    )
}

/// satisfies: `a-pool-names-the-setup-of-its-machines@6ba3a963658c`:
/// `sluice job setup` answers each setup that the combination its claim
/// holds names for the claim's pool, in order, with each release it
/// installs, its archives and their SHA-256 as sluice's setup crate holds
/// them, the command that enters it, or the earlier setup that gives it,
/// and writes nothing; a pool the branch's policy does not name on GitHub,
/// and a claim that holds no run, each print nothing on standard output,
/// say why and exit 1.
#[test]
fn job_setup_names_the_pools_setup() {
    let on_github = setup_on_github;
    let f = Fakes::new();
    let claim = pooled_as(&f, &on_github("setup = [\"nix\", \"proto\"]\n"), &["a"]);
    let version = f.world.version("main");
    let results = f.world.results_log();
    let (code, said) = job_setup(&f, "main", &["--claim", &claim, "--json"]);
    assert_eq!(code, 0, "{said}");
    assert_eq!(said.lines().count(), 1, "one JSON document: {said}");
    let answer: serde_json::Value = serde_json::from_str(&said).unwrap();
    assert_eq!(answer["pool"], "github", "{said}");
    let systems = [
        ("linux", "x86_64"),
        ("linux", "aarch64"),
        ("macos", "aarch64"),
    ];
    let setup = answer["setup"].as_array().unwrap();
    assert_eq!(setup.len(), 2, "{said}");
    for (s, (name, version)) in setup.iter().zip([("nix", "2.36.0"), ("proto", "0.64.2")]) {
        assert_eq!(s["name"], name, "{said}");
        assert_eq!(
            s["given_by"],
            serde_json::Value::Null,
            "{name} is given by none"
        );
        assert_eq!(
            s["entering"],
            serde_json::Value::Null,
            "{name} is entered by none"
        );
        let installs = s["installs"].as_array().unwrap();
        assert_eq!(installs.len(), 1, "{name}: {said}");
        assert_eq!(installs[0]["name"], name);
        assert_eq!(installs[0]["version"], version);
        let archives = installs[0]["archives"].as_array().unwrap();
        let at: Vec<(&str, &str)> = archives
            .iter()
            .map(|a| (a["os"].as_str().unwrap(), a["arch"].as_str().unwrap()))
            .collect();
        assert_eq!(at, systems, "{name}");
        for a in archives {
            let url = a["url"].as_str().unwrap();
            assert!(
                url.starts_with("https://") && url.contains(version),
                "{url}"
            );
            let sha256 = a["sha256"].as_str().unwrap();
            assert!(
                sha256.len() == 64
                    && sha256
                        .bytes()
                        .all(|b| matches!(b, b'0'..=b'9' | b'a'..=b'f')),
                "{sha256}"
            );
        }
    }
    // Each release as sluice's setup crate holds it.
    assert_eq!(
        answer["setup"],
        serde_json::to_value(sluice_setup::resolve(&["nix", "proto"], |_| None).unwrap()).unwrap()
    );
    let (code, said) = job_setup(&f, "main", &["--claim", &claim]);
    assert_eq!(code, 0, "{said}");
    assert_eq!(
        said, "nix 2.36.0\nproto 0.64.2\n",
        "one setup to a line, in install order"
    );
    assert_eq!(f.world.version("main"), version, "no state written");
    assert_eq!(f.world.results_log(), results, "nothing recorded");

    // A setup that an earlier one gives: devenv installs Nix and itself,
    // and its shell gives proto.
    let f = Fakes::new();
    let claim = pooled_as(&f, &on_github("setup = [\"devenv\", \"proto\"]\n"), &["a"]);
    let (code, said) = job_setup(&f, "main", &["--claim", &claim, "--json"]);
    assert_eq!(code, 0, "{said}");
    let answer: serde_json::Value = serde_json::from_str(&said).unwrap();
    let setup = answer["setup"].as_array().unwrap();
    let installs: Vec<(&str, &str)> = setup[0]["installs"]
        .as_array()
        .unwrap()
        .iter()
        .map(|i| (i["name"].as_str().unwrap(), i["version"].as_str().unwrap()))
        .collect();
    assert_eq!(setup[0]["name"], "devenv");
    assert_eq!(installs, [("nix", "2.36.0"), ("devenv", "2.4.0")]);
    assert_eq!(
        setup[0]["entering"],
        serde_json::json!(["devenv", "print-dev-env"])
    );
    assert!(
        setup[0]["installs"][1]["archives"][0]["store_path"]
            .as_str()
            .unwrap()
            .starts_with("/nix/store/"),
        "{said}"
    );
    assert_eq!(
        setup[1],
        serde_json::json!({
            "name": "proto",
            "given_by": "devenv",
            "installs": [],
            "entering": null,
        })
    );
    let (code, said) = job_setup(&f, "main", &["--claim", &claim]);
    assert_eq!(code, 0, "{said}");
    assert_eq!(
        said,
        "devenv 2.4.0, with nix 2.36.0\nproto, given by devenv\n"
    );

    // A combination that names no setup.
    let f = Fakes::new();
    let claim = pooled_as(&f, &on_github(""), &["a"]);
    let (code, said) = job_setup(&f, "main", &["--claim", &claim, "--json"]);
    assert_eq!(code, 0, "{said}");
    assert_eq!(said, "{\"pool\":\"github\",\"setup\":[]}\n");
    let (code, said) = job_setup(&f, "main", &["--claim", &claim]);
    assert_eq!((code, said.as_str()), (0, ""), "no setup, no line");

    // A claim of a pool the policy does not name on GitHub, and a claim
    // that holds no run of the branch.
    for (claim, why) in [
        (
            "pool/other/4",
            "main's policy names no pool other on GitHub",
        ),
        (
            "pool/github/9",
            "no run of main is held under pool/github/9",
        ),
    ] {
        let ((code, said), lines) =
            sluice::telemetry::capturing(|| job_setup(&f, "main", &["--claim", claim, "--json"]));
        assert_eq!(code, sluice::FAILED, "{said}");
        assert_eq!(said, "", "nothing on standard output");
        assert!(lines.iter().any(|l| l.contains(why)), "{lines:?}");
    }
}

/// satisfies: `a-pool-names-the-setup-of-its-machines@6ba3a963658c`, point
/// 12: a pull request's head names its own job's setup, whatever the
/// branch names: `--head`'s, or with neither `--head` nor `--claim` the
/// commit checked out where the command runs, as sluice's action makes it.
/// The two are never given together.
#[test]
fn job_setup_of_a_head_reads_the_heads_tree() {
    let proto = setup_on_github("setup = \"proto\"\n");
    let none = setup_on_github("");
    for (branch, head, lines, document) in [
        (
            &proto,
            &none,
            "",
            Some("{\"pool\":\"github\",\"setup\":[]}\n"),
        ),
        (&none, &proto, "proto 0.64.2\n", None),
    ] {
        let f = Fakes::new();
        let base = f.world.init("main", &[(POLICY_PATH, branch.as_str())]);
        let head = f.world.work(&base, &[(POLICY_PATH, Some(head.as_str()))]);
        let named = job_setup(&f, "main", &["--head", head.as_str()]);
        assert_eq!(named, (0, lines.to_string()));
        if let Some(document) = document {
            let said = job_setup(&f, "main", &["--head", head.as_str(), "--json"]);
            assert_eq!(said, (0, document.to_string()));
        }
        f.world.session(".", "agent-a", &head);
        assert_eq!(job_setup(&f, "main", &[]), named, "the commit checked out");
    }
    let both = ["--head", "c1", "--claim", "pool/github/4"];
    let args = [&["sluice", "job", "setup", "--branch", "main"], &both[..]].concat();
    assert!(Cli::try_parse_from(args).is_err(), "one or the other");
}

/// satisfies: `a-pool-names-the-setup-of-its-machines@6ba3a963658c`, points
/// 6 and 12: where the tree under test names a version of a setup the pool
/// installs that sluice's setup crate holds no release of, `sluice job
/// setup` prints nothing on standard output, says which setup, version and
/// file, the tree's revision and the version the crate holds, and exits 1,
/// so sluice's action installs nothing; a setup an earlier one gives reads
/// no version, and the branch's own `.prototools` decides nothing.
#[test]
fn job_setup_refuses_a_version_the_setup_crate_does_not_hold() {
    // A combination whose tree names `tree`'s version of proto, on a
    // branch that names `branch`'s.
    let claimed = |setup: &str, branch: &str, tree: &str| {
        let f = Fakes::new();
        let names = |version: &str| format!("proto = \"{version}\"\n");
        f.world.init(
            "main",
            &[
                (POLICY_PATH, setup_on_github(setup).as_str()),
                (".prototools", names(branch).as_str()),
                ("a/lib", "a1"),
            ],
        );
        f.world.task("a:test", "a/");
        let head = f.world.work(
            &f.world.tip("main"),
            &[
                (".prototools", Some(names(tree).as_str())),
                ("a/lib", Some("a2")),
            ],
        );
        let launch = pooled_head(&f, "main", &head);
        (f, launch)
    };
    let (f, launch) = claimed("setup = \"proto\"\n", "0.64.2", "0.63.1");
    let version = f.world.version("main");
    let ((code, said), lines) = sluice::telemetry::capturing(|| {
        job_setup(&f, "main", &["--claim", &launch.claim, "--json"])
    });
    assert_eq!(code, sluice::FAILED, "{said}");
    assert_eq!(said, "", "nothing on standard output");
    let tree = format!("the tree at {}", launch.combination);
    assert!(
        lines.iter().any(|l| l.contains(&tree)
            && l.contains(".prototools names proto 0.63.1")
            && l.contains("sluice holds proto 0.64.2")),
        "{lines:?}"
    );
    assert_eq!(f.world.version("main"), version, "no state written");

    // The branch's own version, which sluice does not hold, decides nothing.
    let (f, launch) = claimed("setup = \"proto\"\n", "0.63.1", "0.64.2");
    let said = job_setup(&f, "main", &["--claim", &launch.claim]);
    assert_eq!(said, (0, "proto 0.64.2\n".to_string()));

    // The same version, of a proto that devenv gives.
    let (f, launch) = claimed("setup = [\"devenv\", \"proto\"]\n", "0.64.2", "0.63.1");
    let (code, said) = job_setup(&f, "main", &["--claim", &launch.claim, "--json"]);
    assert_eq!(code, 0, "{said}");
    let answer: serde_json::Value = serde_json::from_str(&said).unwrap();
    assert_eq!(answer["setup"][1]["name"], "proto", "{said}");
    assert_eq!(answer["setup"][1]["given_by"], "devenv", "{said}");
}

/// satisfies: `a-pool-names-the-setup-of-its-machines@6ba3a963658c`: on a
/// pool on GitHub, `sluice job run` starts its run with the setups that the
/// tree under test names, the claim's combination or a head, whatever the
/// branch names, in place of `[tests] toolchain`, each entered
/// inside the ones before it by the setup crate's one command for the
/// chain; a pool that names `proto`, or no setup, has no toolchain step,
/// one that names `devenv`, alone or with `proto` before or after it,
/// enters by `devenv print-dev-env` alone; a CodeBuild pool's run keeps
/// `[tests]` as the policy writes it.
#[test]
fn job_run_on_a_pool_on_github_enters_its_setup_in_place_of_the_toolchain() {
    support::in_kit(|kit| {
        let policy = |toolchain: &str, setup: &str| {
            POOLED
                .replace(
                    "runner = \"fake\"\n",
                    &format!("runner = \"fake\"\ntoolchain = {toolchain}\n"),
                )
                .replace("[pools.forge]", "[pools.github]")
                .replace(
                    "signer = \"forge\"\n",
                    &format!("signer = \"forge\"\n{setup}"),
                )
        };
        let devenv = "[\"devenv\", \"print-dev-env\"]";
        for (n, (toolchain_is, setup, entered)) in [
            (devenv, "setup = \"proto\"\n", None),
            (devenv, "", None),
            (
                "[\"direnv\", \"export\", \"bash\"]",
                "setup = \"devenv\"\n",
                words(&["devenv", "print-dev-env"]),
            ),
            (
                "[\"direnv\", \"export\", \"bash\"]",
                "setup = [\"devenv\", \"proto\"]\n",
                words(&["devenv", "print-dev-env"]),
            ),
            (
                "[\"direnv\", \"export\", \"bash\"]",
                "setup = [\"proto\", \"devenv\"]\n",
                words(&["devenv", "print-dev-env"]),
            ),
        ]
        .into_iter()
        .enumerate()
        {
            let f = Fakes::new();
            let claim = pooled_as(&f, &policy(toolchain_is, setup), &["a"]);
            assert!(claim.starts_with("pool/github/"), "{claim}");
            let out = support::folder(&kit, &format!("job-run-setup-{n}"));
            job_run(&f, &claim, out.as_path());
            assert_eq!(last_toolchain(&f), entered, "{setup:?}");

            // A pull request's head on the branch's one pool on GitHub.
            let head = f.world.tip("main");
            let (code, said) = head_run(&f, &head, &out.as_path().join("head"));
            assert_eq!(code, 0, "{said}");
            assert_eq!(last_toolchain(&f), entered, "a head, {setup:?}");
        }

        // A tree that names devenv, on a branch that names proto or none:
        // a submission's combination, and a pull request's head.
        for (n, branch) in ["setup = \"proto\"\n", ""].into_iter().enumerate() {
            let direnv = "[\"direnv\", \"export\", \"bash\"]";
            let brings = policy(direnv, "setup = \"devenv\"\n");
            let f = Fakes::new();
            let branch = policy(direnv, branch);
            let base = f
                .world
                .init("main", &[(POLICY_PATH, branch.as_str()), ("a/lib", "a1")]);
            f.world.task("a:test", "a/");
            let changes = [(POLICY_PATH, Some(brings.as_str())), ("a/lib", Some("a2"))];
            let head = f.world.work(&base, &changes);
            let out = support::folder(&kit, &format!("job-run-brings-{n}"));
            let launch = pooled_head(&f, "main", &head);
            assert_eq!(
                job_setup(&f, "main", &["--claim", &launch.claim]),
                (0, "devenv 2.4.0, with nix 2.36.0\n".to_string())
            );
            job_run(&f, &launch.claim, out.as_path());
            assert_eq!(last_toolchain(&f), words(&["devenv", "print-dev-env"]));

            let (code, said) = head_run(&f, &head, &out.as_path().join("head"));
            assert_eq!(code, 0, "{said}");
            assert_eq!(last_toolchain(&f), words(&["devenv", "print-dev-env"]));
            assert_eq!(f.world.started().last(), Some(&head));
        }

        // A CodeBuild pool's run keeps `[tests]` as the policy writes it.
        let aws = support::aws::FakeAws::new();
        let key = aws.with_key("alias/sluice-sign");
        let f = Fakes::new();
        let on_codebuild = on_codebuild(&support::aws::public(&key)).replace(
            "runner = \"fake\"\n",
            &format!("runner = \"fake\"\ntoolchain = {devenv}\n"),
        );
        let claim = pooled_as(&f, &on_codebuild, &["a"]);
        let out = support::folder(&kit, "job-run-setup-codebuild");
        job_run(&f, &claim, out.as_path());
        assert_eq!(last_toolchain(&f), words(&["devenv", "print-dev-env"]));
    });
}

/// What the last run started has for `[tests] toolchain`.
fn last_toolchain(f: &Fakes) -> Option<sluice_seams::Setting> {
    let requests = f.world.requests();
    let request = requests.last().expect("a run started");
    request.tests.get("toolchain").cloned()
}

/// `[tests] toolchain` as a list of words.
fn words(argv: &[&str]) -> Option<sluice_seams::Setting> {
    Some(sluice_seams::Setting::List(
        argv.iter().map(|w| w.to_string()).collect(),
    ))
}

/// `sluice job setup` on `branch` with `args` after it.
fn job_setup(f: &Fakes, branch: &str, args: &[&str]) -> (i32, String) {
    sluice(f, &[&["job", "setup", "--branch", branch], args].concat())
}

/// `sluice job run` of the pull request's head `head` on `main`, its
/// report and its checkout's name under `out`.
fn head_run(f: &Fakes, head: &Rev, out: &std::path::Path) -> (i32, String) {
    sluice(
        f,
        &[
            "job",
            "run",
            "--head",
            head.as_str(),
            "--branch",
            "main",
            "--system",
            "macos-arm64",
            "--out",
            out.join("sluice-run").to_str().unwrap(),
            "--checkout",
            out.join("sluice-checkout").to_str().unwrap(),
        ],
    )
}

/// [`setup_on_github`] with `[tests] toolchain` of devenv's shell.
fn setup_beside_toolchain(setup: &str) -> String {
    setup_on_github(setup).replace(
        "runner = \"fake\"\n",
        "runner = \"fake\"\ntoolchain = [\"devenv\", \"print-dev-env\"]\n",
    )
}

/// satisfies: `a-run-whose-gate-never-started-blames-no-one@37faf01a03a0`,
/// `a-pool-names-the-setup-of-its-machines@6ba3a963658c`: where the tree
/// under test names a setup sluice does not know, `sluice job setup` prints
/// nothing on standard output, names it and the setups sluice knows, and
/// exits 1, and `sluice job run` starts nothing and hands over why its run
/// could not start and the step `setup`, for a pull request's head and for
/// a claim's run.
#[test]
fn a_pools_job_says_why_its_trees_setup_cannot_be_read() {
    support::in_kit(|kit| {
        let policy = setup_on_github("setup = \"proto\"\n");
        let f = Fakes::new();
        let base = f
            .world
            .init("main", &[(POLICY_PATH, policy.as_str()), ("a/lib", "a1")]);
        f.world.task("a:test", "a/");
        let head = f.world.work(&base, &[("a/lib", Some("a2"))]);
        let launch = pooled_head(&f, "main", &head);
        let unknown = setup_on_github("setup = \"bun\"\n");
        let bun = f
            .world
            .work(&head, &[(POLICY_PATH, Some(unknown.as_str()))]);
        let why = format!(
            "the policy at {bun} is refused: [pools.github] setup names bun, which sluice does \
             not know; the setups sluice knows are proto, nix and devenv"
        );
        // The claim's run, of a combination that a newer sluice, which
        // knows the setup, started the job of.
        {
            let state = f.seams().state;
            let _lock = state.wait_lock("main").unwrap();
            let snap = state.read("main").unwrap();
            let mut line = sluice_core::line::Line::load("main", snap).unwrap();
            line.doc.candidates[0].revision = bun.clone();
            assert!(matches!(
                state.write("main", line.version, line.changes()).unwrap(),
                sluice_seams::Written::Written(_)
            ));
        }
        let version = f.world.version("main");

        for under_test in [["--head", bun.as_str()], ["--claim", &launch.claim]] {
            let ((code, said), lines) =
                sluice::telemetry::capturing(|| job_setup(&f, "main", &under_test));
            assert_eq!(code, sluice::FAILED, "{said}");
            assert_eq!(said, "", "nothing on standard output");
            assert!(lines.iter().any(|l| l.contains(&why)), "{lines:?}");

            let out = support::folder(&kit, &format!("job-run-bun{}", under_test[0]));
            let dir = out.as_path().join("sluice-run");
            let mut args = vec!["job", "run", "--branch", "main"];
            args.extend(under_test);
            let file = out.as_path().join("sluice-checkout");
            args.extend(["--out", dir.to_str().unwrap()]);
            args.extend(["--checkout", file.to_str().unwrap()]);
            let (code, said) = sluice(&f, &args);
            assert_eq!(code, sluice::INTERNAL, "{said}");
            assert_eq!(
                std::fs::read_to_string(dir.join("why")).unwrap(),
                format!("could not start: {why}")
            );
            assert_eq!(
                std::fs::read_to_string(dir.join("step")).unwrap(),
                "setup\n"
            );
            assert!(!dir.join("report.json").exists(), "no report kept");
            assert!(!file.exists(), "no checkout made");
        }
        assert!(f.world.requests().is_empty(), "no check ran");
        assert_eq!(f.world.version("main"), version, "no state written");
    });
}

/// Each warning that `run` gave the operator, in its words.
fn warnings(run: impl FnOnce()) -> Vec<String> {
    use tracing_subscriber::layer::{Context, SubscriberExt as _};
    #[derive(Clone, Default)]
    struct Warned(std::sync::Arc<std::sync::Mutex<Vec<String>>>);
    struct Words(String);
    impl tracing::field::Visit for Words {
        fn record_debug(&mut self, field: &tracing::field::Field, value: &dyn std::fmt::Debug) {
            if field.name() == "message" {
                self.0 = format!("{value:?}");
            }
        }
    }
    impl<S: tracing::Subscriber> tracing_subscriber::Layer<S> for Warned {
        fn on_event(&self, event: &tracing::Event<'_>, _: Context<'_, S>) {
            if *event.metadata().level() == tracing::Level::WARN {
                let mut words = Words(String::new());
                event.record(&mut words);
                self.0.lock().unwrap().push(words.0);
            }
        }
    }
    let warned = Warned::default();
    let subscriber = tracing_subscriber::registry().with(warned.clone());
    tracing::subscriber::with_default(subscriber, run);
    let said = warned.0.lock().unwrap().clone();
    said
}

/// satisfies: `a-run-whose-gate-never-started-blames-no-one@37faf01a03a0`:
/// `sluice status main` names the fault of a check asked for at a landed
/// revision whose tree names a setup sluice does not list: the pool, the step `setup`, the setup and
/// those sluice knows, blaming nobody, and when the pool tries again, a
/// minute after it; the operator was warned of it.
#[test]
fn status_names_a_setup_that_sluice_does_not_list() {
    let policy = setup_on_github("setup = \"proto\"\n");
    let f = Fakes::new();
    let named = setup_on_github("setup = \"bun\"\n");
    let landed = f
        .world
        .init("main", &[(POLICY_PATH, named.as_str()), ("a/lib", "a1")]);
    f.world.task("a:test", "a/");
    f.world
        .hand_commit("main", &[(POLICY_PATH, Some(policy.as_str()))]);
    f.world.be_host("a");
    f.world.signs_as("box");
    f.world.no_room();
    let lead = pool_lead(&f);
    let checks = ["#gate".to_string()];
    let asked = lead
        .read_ask("main", landed.as_str(), &checks)
        .unwrap()
        .expect("the ask is taken");
    lead.ask_checks(&asked).unwrap();
    let warned = warnings(|| lead.step("main").map(|_| ()).unwrap());
    assert!(f.world.launches().is_empty(), "no job started");
    let names = "[pools.github] setup names bun, which sluice does not know; the setups \
                 sluice knows are proto, nix and devenv";

    let (code, out) = sluice(&f, &["status", "main"]);
    assert_eq!(code, 0, "{out}");
    let line = out
        .lines()
        .find(|l| l.contains("could not start: 1 run of main on pool/github"))
        .unwrap_or_else(|| panic!("{out}"));
    assert!(
        line.contains("its setup failing, so nobody is blamed") && line.contains(names),
        "{line}"
    );
    let v = json(&sluice(&f, &["status", "main", "--json"]).1);
    assert_eq!(v["start_failures"][0]["host"], "pool/github", "{v}");
    assert_eq!(v["start_failures"][0]["step"], "setup", "{v}");
    let (fault, says) = the_fault(&f);
    assert_eq!(fault["system"], "macos-arm64", "{fault}");
    let says = says.replace("its submissions wait", "its asked checks wait");
    assert_eq!(line, says, "its system and its next try");
    let time = |key: &str| {
        let at = fault[key].as_str().expect("a time");
        chrono::DateTime::parse_from_rfc3339(at)
            .unwrap()
            .timestamp()
    };
    assert_eq!(time("next_at") - time("since"), 60, "a minute's wait");
    assert!(f.world.delivered().is_empty(), "nobody is told");
    assert!(
        warned
            .iter()
            .any(|w| w.contains("could not start on pool/github") && w.contains(names)),
        "{warned:?}"
    );
}

/// satisfies: `a-branchs-gate-is-read-from-its-current-revision@53ce3bf5686b`,
/// `a-pool-names-the-setup-of-its-machines@6ba3a963658c`, point 12: a tree
/// that names a new setup, and also another `require` and another runner,
/// gets that setup alone: its job starts on the branch's runner, and its
/// run is given the checks the branch requires.
#[test]
fn a_tree_that_brings_a_setup_changes_no_part_of_its_gate() {
    support::in_kit(|kit| {
        let policy = setup_on_github("");
        let brings = setup_on_github("setup = \"devenv\"\n")
            .replace("require = [\"#gate\"]", "require = [\"a:other\"]")
            .replace("macos-15", "macos-26");
        let f = Fakes::new();
        let base = f
            .world
            .init("main", &[(POLICY_PATH, policy.as_str()), ("a/lib", "a1")]);
        f.world.task("a:test", "a/");
        f.world.untagged_task("a:other", "a/");
        let changes = [(POLICY_PATH, Some(brings.as_str())), ("a/lib", Some("a2"))];
        let head = f.world.work(&base, &changes);
        let launch = pooled_head(&f, "main", &head);
        assert_eq!(launch.runner, "macos-15", "the branch's runner");
        let out = support::folder(&kit, "job-run-own-gate");
        job_run(&f, &launch.claim, out.as_path());
        assert_eq!(last_toolchain(&f), words(&["devenv", "print-dev-env"]));
        let requests = f.world.requests();
        assert_eq!(requests.last().unwrap().required, ["#gate"]);
    });
}

/// satisfies: `a-pool-names-the-setup-of-its-machines@6ba3a963658c`, point
/// 12: a bolt whose policy names its pool with no setup takes in a `main`
/// that names proto, and the first job of that combination starts, is
/// answered proto, and starts its run with no toolchain step, with no run
/// before it that could not start.
#[test]
fn an_older_branch_takes_in_a_setup_and_its_first_run_starts() {
    support::in_kit(|kit| {
        let with_bolts = |setup: &str| {
            let policy = setup_beside_toolchain(setup);
            let at = policy.find("[branches.main]").unwrap();
            let end = at + policy[at..].find("\n\n").unwrap() + 2;
            let bolts = policy[at..end].replace("branches.main", "branches.\"bolt/*\"");
            format!("{}{bolts}{}", &policy[..end], &policy[end..])
        };
        let f = Fakes::new();
        let older = f.world.init(
            "main",
            &[
                (POLICY_PATH, with_bolts("").as_str()),
                ("a/lib", "a1"),
                ("b/lib", "b1"),
            ],
        );
        f.world.task("a:test", "a/");
        f.world.set_branch("bolt/x", &older);
        let brings = with_bolts("setup = \"proto\"\n");
        let newer = f.world.hand_commit(
            "main",
            &[(POLICY_PATH, Some(brings.as_str())), ("a/lib", Some("a2"))],
        );
        f.world.set_branch("unit/takes-main", &older);
        let head = f
            .world
            .merge_onto("unit/takes-main", &newer, "take main in");

        let launch = pooled_head(&f, "bolt/x", &head);
        let (code, said) = job_setup(&f, "bolt/x", &["--claim", &launch.claim]);
        assert_eq!((code, said.as_str()), (0, "proto 0.64.2\n"));
        let out = support::folder(&kit, "job-run-older-branch");
        let ran = job_run_on(&f, "bolt/x", &launch.claim, out.as_path());
        assert!(ran.join("report.json").exists());
        assert_eq!(last_toolchain(&f), None, "no toolchain step");

        let runs = runs_on(&f, "bolt/x");
        assert_eq!(runs.len(), 1, "no run before it: {runs:?}");
        assert_eq!(runs[0].ended, None);
        let snap = f.sluice().seams().state.read("bolt/x").unwrap();
        let doc = sluice_core::line::Line::load("bolt/x", snap).unwrap().doc;
        assert!(doc.start_failures.is_empty(), "{:?}", doc.start_failures);
    });
}

/// satisfies: `a-policy-lists-where-a-check-may-run@840893b4924b`: `sluice
/// job run --head` runs a pull request's head in the branch's one pool on
/// GitHub, `forge`, as `sluice job setup` finds it, holding only the
/// required checks that may run there: `main` requires `#gate` and
/// `a:test`, and `[runs_on]` keeps `#gate` to the hosts.
#[test]
fn job_run_of_a_head_holds_only_the_checks_its_pool_may_run() {
    support::in_kit(|kit| {
        let f = Fakes::new();
        let policy = POOLED.replace("require = [\"#gate\"]", "require = [\"#gate\", \"a:test\"]")
            + "\n[runs_on]\n\"#gate\" = [\"hosts\"]\n";
        f.world
            .init("main", &[(POLICY_PATH, policy.as_str()), ("a/lib", "a1")]);
        f.world.task("a:test", "a/");
        let head = f.world.work(&f.world.tip("main"), &[("a/lib", Some("a2"))]);
        let out = support::folder(&kit, "job-run-head-place");
        let (code, said) = sluice(
            &f,
            &[
                "job",
                "run",
                "--head",
                head.as_str(),
                "--branch",
                "main",
                "--system",
                "macos-arm64",
                "--out",
                out.as_path().join("run").to_str().unwrap(),
                "--checkout",
                out.as_path().join("checkout").to_str().unwrap(),
            ],
        );
        assert_eq!(code, 0, "{said}");
        let requests = f.world.requests();
        let request = requests.last().expect("the head's run");
        assert_eq!(request.required, ["a:test"]);
        assert_eq!(request.system.as_deref(), Some("macos-arm64"));
    });
}

/// satisfies: `a-pools-job-releases-its-checkout-before-it-ends`: `sluice
/// job run` keeps the checkout it made for the job's own steps, with its
/// ports and scratch, its release not run, and names it in `--checkout`'s
/// file, the checkout's path then its place's name; a run whose checks
/// failed keeps its checkout the same.
#[test]
fn job_run_keeps_its_checkout_for_the_jobs_own_steps() {
    support::in_kit(|kit| {
        let f = Fakes::new();
        let claim = pooled(&f, &["a"]);
        let out = support::folder(&kit, "job-run-keep");
        let dir = out.as_path().join("sluice-run");
        let file = out.as_path().join("sluice-checkout");
        let args = [
            "job",
            "run",
            "--claim",
            &claim,
            "--branch",
            "main",
            "--out",
            dir.to_str().unwrap(),
            "--checkout",
            file.to_str().unwrap(),
        ];
        let (code, said) = sluice(&f, &args);
        assert_eq!(code, 0, "{said}");
        let place = f
            .world
            .made_places()
            .last()
            .cloned()
            .expect("a checkout made");
        let path = format!("/fake/places/{place}");
        assert_eq!(
            std::fs::read_to_string(&file).unwrap(),
            format!("{path}\n{place}\n"),
            "the file names the checkout and its place"
        );
        assert!(
            said.contains(&format!("kept its checkout {place} at {path}")),
            "{said}"
        );
        assert!(f.world.release_attempts().is_empty(), "its release not run");
        assert!(
            f.world.live_places().contains(&place),
            "the checkout stands, with its ports and scratch"
        );
        assert!(!f.world.released_places().contains(&place));
        assert!(
            dir.join("report.json").exists(),
            "what the run wrote is kept"
        );
        assert!(!dir.join("why").exists());

        // A run whose check failed keeps its checkout too.
        let f = Fakes::new();
        let claim = pooled(&f, &["a"]);
        f.world.fails_with("a:test", "a/lib", "a2");
        let dir = out.as_path().join("failed-run");
        let file = out.as_path().join("failed-checkout");
        let args = [
            "job",
            "run",
            "--claim",
            &claim,
            "--branch",
            "main",
            "--out",
            dir.to_str().unwrap(),
            "--checkout",
            file.to_str().unwrap(),
        ];
        let (code, said) = sluice(&f, &args);
        assert_eq!(code, 0, "{said}");
        assert!(said.contains("0 passed, 1 failed"), "{said}");
        let place = f.world.made_places().last().cloned().unwrap();
        assert!(std::fs::read_to_string(&file)
            .unwrap()
            .ends_with(&format!("\n{place}\n")));
        assert!(f.world.live_places().contains(&place));
        assert!(f.world.release_attempts().is_empty());
    });
}

/// satisfies: `a-pools-job-releases-its-checkout-before-it-ends`,
/// `a-release-ends-everything-started-in-its-place`: a job stopped while
/// its run goes ends the run's process group, runs the release, says it
/// kept no report, writes no `--checkout` file, and exits.
#[test]
fn job_run_stopped_releases_its_checkout() {
    support::in_kit(|kit| {
        struct Stop;
        impl Pause for Stop {
            fn pause(&self) -> bool {
                false
            }
        }
        let f = Fakes::new();
        let claim = pooled(&f, &["a"]);
        f.world.hold_runs(true);
        let out = support::folder(&kit, "job-run-stopped");
        let dir = out.as_path().join("sluice-run");
        let (code, said) = sluice_with(
            &f,
            &Stop,
            &[
                "job",
                "run",
                "--claim",
                &claim,
                "--branch",
                "main",
                "--out",
                dir.to_str().unwrap(),
                "--checkout",
                out.as_path().join("sluice-checkout").to_str().unwrap(),
            ],
        );
        assert_eq!(code, sluice::STOPPED, "{said}");
        let place = f
            .world
            .made_places()
            .last()
            .cloned()
            .expect("a checkout made");
        assert!(said.contains("no report: the job was stopped"), "{said}");
        assert!(
            said.contains(&format!("released its checkout {place}")),
            "{said}"
        );
        assert_eq!(f.world.live_runs(), 0, "its run ended");
        assert_eq!(
            f.world.release_attempts(),
            std::slice::from_ref(&place),
            "its release ran"
        );
        assert!(!f.world.live_places().contains(&place));
        assert!(!dir.join("report.json").exists());
        let why = std::fs::read_to_string(dir.join("why")).unwrap();
        assert!(
            why.contains("the job was stopped before its run ended"),
            "{why}"
        );
        assert!(
            !out.as_path().join("sluice-checkout").exists(),
            "stopped, it names no checkout"
        );
    });
}

/// `sluice job run` under `claim` on `main`, keeping its report in
/// `dir` and naming its checkout in `file`.
fn job_run_keeping(f: &Fakes, claim: &str, dir: &std::path::Path, file: &std::path::Path) {
    let (code, said) = sluice(
        f,
        &[
            "job",
            "run",
            "--claim",
            claim,
            "--branch",
            "main",
            "--out",
            dir.to_str().unwrap(),
            "--checkout",
            file.to_str().unwrap(),
        ],
    );
    assert_eq!(code, 0, "{said}");
}

/// satisfies: `a-pools-job-releases-its-checkout-before-it-ends`: after the
/// repository's own steps, `sluice job release` releases the checkout
/// `sluice job run` kept, by the release the policy names, its ports and
/// scratch freed, and removes the file; a release that fails is said in
/// its output and in the hand-over's `why` beside the report, keeps the
/// file, and exits 1.
#[test]
fn job_release_releases_the_kept_checkout() {
    support::in_kit(|kit| {
        let f = Fakes::new();
        let claim = pooled(&f, &["a"]);
        let out = support::folder(&kit, "job-release");
        let dir = out.as_path().join("sluice-run");
        let file = out.as_path().join("sluice-checkout");
        job_run_keeping(&f, &claim, &dir, &file);
        let place = f.world.made_places().last().cloned().unwrap();
        assert!(f.world.live_places().contains(&place));
        let (code, said) = sluice(
            &f,
            &[
                "job",
                "release",
                "--checkout",
                file.to_str().unwrap(),
                "--out",
                dir.to_str().unwrap(),
            ],
        );
        assert_eq!(code, 0, "{said}");
        assert!(
            said.contains(&format!("released its checkout {place}")),
            "{said}"
        );
        assert_eq!(
            f.world.release_attempts(),
            std::slice::from_ref(&place),
            "its release ran"
        );
        assert!(f.world.released_places().contains(&place));
        assert!(
            !f.world.live_places().contains(&place),
            "gone, ports and scratch freed"
        );
        assert_eq!(f.world.live_runs(), 0);
        assert!(!file.exists(), "the file is removed");
        assert!(dir.join("report.json").exists());
        assert!(!dir.join("why").exists());

        // A release that fails: said, beside the report, the file kept, and
        // the run's outcome stands.
        let f = Fakes::new();
        let claim = pooled(&f, &["a"]);
        let dir = out.as_path().join("failed-run");
        let file = out.as_path().join("failed-checkout");
        job_run_keeping(&f, &claim, &dir, &file);
        f.world.release_fails(Some("the stack would not stop"));
        let (code, said) = sluice(
            &f,
            &[
                "job",
                "release",
                "--checkout",
                file.to_str().unwrap(),
                "--out",
                dir.to_str().unwrap(),
            ],
        );
        assert_eq!(code, FAILED, "{said}");
        assert!(
            said.contains("was not released") && said.contains("the stack would not stop"),
            "{said}"
        );
        assert!(dir.join("report.json").exists(), "the report stands");
        let why = std::fs::read_to_string(dir.join("why")).unwrap();
        assert!(
            why.contains("was not released") && why.contains("the stack would not stop"),
            "{why}"
        );
        assert!(file.exists(), "kept for another try");
    });
}

/// `sluice job release` with no file releases nothing, says so and exits 0.
#[test]
fn job_release_with_nothing_kept_releases_nothing() {
    support::in_kit(|kit| {
        let f = Fakes::new();
        pooled(&f, &["a"]);
        let out = support::folder(&kit, "job-release-none");
        let file = out.as_path().join("sluice-checkout");
        let (code, said) = sluice(
            &f,
            &["job", "release", "--checkout", file.to_str().unwrap()],
        );
        assert_eq!(code, 0, "{said}");
        assert!(said.contains("nothing is released"), "{said}");
        assert!(f.world.release_attempts().is_empty());
    });
}

/// `main` on `origin`, its runs for `linux-x64`, which this world's hosts
/// are not, taken by the CodeBuild pool `codebuild`, whose `kms` signer
/// lists `public`.
fn on_codebuild(public: &str) -> String {
    format!(
        "[tests]\nrunner = \"fake\"\n\n[checkout]\n\n\
         [branches.main]\nrequire = [\"#gate\"]\nparallel = 4\ntimeout = \"20m\"\n\
         trust = [\"box\", \"codebuild\"]\nremote = \"origin\"\nsystems = [\"linux-x64\"]\n\
         \n[signers.box]\nssh = \"box ssh-ed25519 AAAA\"\n\
         \n[signers.codebuild]\nkms = {{ key = \"{key}\", public = \"{public}\" }}\nsystems = [\"linux-x64\"]\n\
         \n[pools.codebuild]\ncodebuild = {{ region = \"us-east-1\", sign = \"sluice-sign\" }}\nsigner = \"codebuild\"\n\
         runners = {{ linux-x64 = \"sluice-run-linux-x64\" }}\n\
         \n[systems]\nlinux-x64 = {{ os = \"linux\", arch = \"x86_64\" }}\n\
         macos-arm64 = {{ os = \"macos\", arch = \"aarch64\" }}\n",
        key = support::aws::KEY
    )
}

/// The run build of `claim`'s run on `main` the CodeBuild fake holds, its
/// hand-over the zip of `ran` as CodeBuild recorded it; its ARN.
fn run_build(aws: &support::aws::FakeAws, claim: &str, ran: &std::path::Path) -> String {
    let zip = support::aws_here::zip_of(ran);
    aws.put_object(
        "sluice-hand-over",
        "sluice-run-linux-x64/1/sluice-run.zip",
        &zip,
    );
    aws.put_build(
        "sluice-run-linux-x64",
        "SUCCEEDED",
        &[
            ("SLUICE_CLAIM", claim),
            ("SLUICE_BRANCH", "main"),
            ("SLUICE_SYSTEM", "linux-x64"),
        ],
        Some((
            "arn:aws:s3:::sluice-hand-over/sluice-run-linux-x64/1/sluice-run.zip",
            &support::aws_here::sha256(&zip),
        )),
    )
}

/// satisfies: `a-launched-run-runs-in-one-job-and-is-signed-in-another`:
/// the sign build keeps a run build's hand-over only where its SHA-256 is
/// the one CodeBuild recorded, signs what the tree bears out with the
/// pool's key, and otherwise signs nothing and the run ends with no
/// outcome saying so, nobody blamed; a build no pool's run project made,
/// one not ended, and one naming no claim are refused.
#[test]
fn job_sign_keeps_a_hand_over_only_as_codebuild_recorded_it() {
    support::in_kit(|kit| {
        use sluice_core::records::{CheckOutcome, RunState};
        let aws = support::aws::FakeAws::new();
        let key = aws.with_key("alias/sluice-sign");
        aws.point_here();
        let f = Fakes::new();
        let claim = pooled_as(&f, &on_codebuild(&support::aws::public(&key)), &["a"]);
        let out = support::folder(&kit, "job-sign-build");
        let ran = job_run(&f, &claim, out.as_path());
        let arn = run_build(&aws, &claim, &ran);

        // As CodeBuild recorded it: what the tree bears out is signed.
        let sign = out.as_path().join("sign");
        let (code, said) = sluice(
            &f,
            &[
                "job",
                "sign",
                "--build",
                &arn,
                "--out",
                sign.to_str().unwrap(),
            ],
        );
        assert_eq!(code, 0, "{said}");
        assert!(said.contains("signed 1 keys"), "{said}");
        assert!(sign.join("run/report.json").exists());
        let envelope: sluice::signing::dsse::Envelope =
            serde_json::from_slice(&std::fs::read(sign.join("record.json")).unwrap()).unwrap();
        assert_eq!(envelope.signatures[0].keyid, support::aws::KEY);
        let half = sluice::signing::kms::public_half(&support::aws::public(&key)).unwrap();
        sluice::signing::kms::verify(&envelope, support::aws::KEY, &half).unwrap();
        let statement = sluice::signing::statement::Statement::from_envelope(&envelope).unwrap();
        assert_eq!(statement.predicate.claim.as_deref(), Some(claim.as_str()));
        assert_eq!(statement.predicate.claims.system, "linux-x64");
        assert_eq!(statement.predicate.results[0].check, "a:test");
        let ops = aws.operations();
        assert!(ops.contains(&"BatchGetBuilds".to_string()), "{ops:?}");
        assert!(ops.contains(&"Sign".to_string()), "{ops:?}");

        // Another build's object in its place: nothing signed.
        let forged = out.as_path().join("forged");
        std::fs::create_dir_all(&forged).unwrap();
        std::fs::write(forged.join("report.json"), b"{}").unwrap();
        aws.put_object(
            "sluice-hand-over",
            "sluice-run-linux-x64/1/sluice-run.zip",
            &support::aws_here::zip_of(&forged),
        );
        let differs = out.as_path().join("differs");
        let (code, said) = sluice(
            &f,
            &[
                "job",
                "sign",
                "--build",
                &arn,
                "--out",
                differs.to_str().unwrap(),
            ],
        );
        assert_eq!(code, 0, "{said}");
        assert!(said.contains("is not what CodeBuild recorded"), "{said}");
        assert!(!differs.join("record.json").exists());
        assert!(!differs.join("run/report.json").exists());
        // Builds a sign build refuses.
        let stray = aws.put_build(
            "someone-elses-project",
            "SUCCEEDED",
            &[("SLUICE_CLAIM", &claim), ("SLUICE_BRANCH", "main")],
            None,
        );
        let running = aws.put_build(
            "sluice-run-linux-x64",
            "IN_PROGRESS",
            &[("SLUICE_CLAIM", &claim), ("SLUICE_BRANCH", "main")],
            None,
        );
        let unclaimed = aws.put_build("sluice-run-linux-x64", "SUCCEEDED", &[], None);
        for (build, said) in [
            (&stray, "names for no system"),
            (&running, "has not ended"),
            (&unclaimed, "names no SLUICE_CLAIM"),
        ] {
            let dir = out.as_path().join("refused");
            let e = sluice_err(
                &f,
                &[
                    "job",
                    "sign",
                    "--build",
                    build,
                    "--out",
                    dir.to_str().unwrap(),
                ],
            );
            assert!(e.contains(said), "{build}: {e}");
            assert!(!dir.join("record.json").exists());
        }

        let (code, said) = sluice(
            &f,
            &[
                "job",
                "record",
                "--build",
                &arn,
                "--from",
                differs.to_str().unwrap(),
            ],
        );
        assert_eq!(code, 0, "{said}");
        let runs = pooled_runs(&f);
        assert_eq!(runs[0].state, RunState::Closed);
        let ended = runs[0].ended.as_ref().expect("ended");
        let why = ended.why.clone().unwrap_or_default();
        assert!(why.contains("is not what CodeBuild recorded"), "{why}");
        assert!(ended
            .outcomes
            .values()
            .all(|o| matches!(o, CheckOutcome::None { .. })));
        assert!(f.world.results_log().is_empty(), "nothing recorded");
    });
}

/// satisfies: `a-signers-run-records-are-only-added-to`,
/// `a-claim-lapses-only-when-its-holder-shows-no-sign-of-life`: the sign
/// build's record of both passes, signed by the pool's key, is added among
/// `codebuild`'s runs, and the run reads ended and closed under its claim
/// in one write; recorded again under a claim that no longer holds the
/// run, nothing is written. The sign build's repository is an empty one
/// naming `origin` alone, as the stack makes it, which holds nothing of
/// the remote until the sign asks every remote.
#[test]
fn job_record_build_ends_the_run_with_what_the_key_signed() {
    support::in_kit(|kit| {
        use sluice_core::records::{CheckOutcome, RunState};
        let aws = support::aws::FakeAws::new();
        let key = aws.with_key("alias/sluice-sign");
        aws.point_here();
        let f = Fakes::new();
        let claim = pooled_as(&f, &on_codebuild(&support::aws::public(&key)), &["a", "b"]);
        let out = support::folder(&kit, "job-record-build");
        let ran = job_run(&f, &claim, out.as_path());
        let arn = run_build(&aws, &claim, &ran);
        f.world.holds_nothing_yet("runner");
        let sign = out.as_path().join("sign");
        let (code, said) = sluice(
            &f,
            &[
                "job",
                "sign",
                "--build",
                &arn,
                "--out",
                sign.to_str().unwrap(),
            ],
        );
        assert_eq!(code, 0, "{said}");
        assert!(said.contains("signed 2 keys"), "{said}");
        let record = std::fs::read(sign.join("record.json")).unwrap();

        let version = f.world.version("main");
        let results = f.world.results_log();
        let (code, said) = sluice(
            &f,
            &[
                "job",
                "record",
                "--build",
                &arn,
                "--from",
                sign.to_str().unwrap(),
            ],
        );
        assert_eq!(code, 0, "{said}");
        assert!(said.contains(&format!("ended {claim}'s run")), "{said}");
        assert!(said.contains("2 of 2 signed results passed"), "{said}");
        assert_eq!(f.world.version("main"), version + 1, "one write");
        let adds = f.world.signed_adds();
        assert_eq!(adds.len(), 1, "one envelope among the signer's runs");
        assert_eq!(adds[0].0, "codebuild", "refs/sluice/runs/codebuild");
        let combination = pooled_combination(&f);
        assert!(
            adds[0].1.starts_with(&format!("{combination}/linux-x64/")),
            "{}",
            adds[0].1
        );
        assert_eq!(adds[0].2, record);
        let envelope: sluice::signing::dsse::Envelope = serde_json::from_slice(&adds[0].2).unwrap();
        let half = sluice::signing::kms::public_half(&support::aws::public(&key)).unwrap();
        sluice::signing::kms::verify(&envelope, support::aws::KEY, &half).unwrap();
        let statement = sluice::signing::statement::Statement::from_envelope(&envelope).unwrap();
        let mut checks: Vec<&str> = statement
            .predicate
            .results
            .iter()
            .map(|r| r.check.as_str())
            .collect();
        checks.sort();
        assert_eq!(checks, ["a:test", "b:test"]);
        let run = pooled_runs(&f)[0].clone();
        assert_eq!(run.state, RunState::Closed);
        let ended = run.ended.expect("ended");
        for check in ["a:test", "b:test"] {
            assert_eq!(
                ended.outcomes.get(check),
                Some(&CheckOutcome::Passed),
                "{ended:?}"
            );
        }
        assert_eq!(f.world.results_log(), results, "nothing of this host's");

        // Its claim no longer holds the run: refused, with nothing written.
        let version = f.world.version("main");
        let (code, said) = sluice(
            &f,
            &[
                "job",
                "record",
                "--build",
                &arn,
                "--from",
                sign.to_str().unwrap(),
            ],
        );
        assert_eq!(code, FAILED, "{said}");
        assert!(said.contains("no longer holds a run"), "{said}");
        assert_eq!(f.world.version("main"), version, "nothing written");
        assert_eq!(f.world.signed_adds().len(), 1);
    });
}

/// `sluice job run` under `claim` on `main`, its directory under `out`.
fn job_run(f: &Fakes, claim: &str, out: &std::path::Path) -> std::path::PathBuf {
    job_run_on(f, "main", claim, out)
}

/// `sluice job run` under `claim` on `branch`, its directory under `out`.
fn job_run_on(f: &Fakes, branch: &str, claim: &str, out: &std::path::Path) -> std::path::PathBuf {
    let dir = out.join("sluice-run");
    let (code, said) = sluice(
        f,
        &[
            "job",
            "run",
            "--claim",
            claim,
            "--branch",
            branch,
            "--out",
            dir.to_str().unwrap(),
            "--checkout",
            out.join("sluice-checkout").to_str().unwrap(),
        ],
    );
    assert_eq!(code, 0, "{said}");
    dir
}

/// `sluice job run` of `claim`, where no task of its combination's tree
/// gives `#gate`: its directory, holding the refusal in place of a report.
fn job_run_refused(f: &Fakes, claim: &str, out: &std::path::Path) -> std::path::PathBuf {
    f.world.drops_when("a:test", |_| true);
    let dir = out.join("sluice-run");
    let checkout = out.join("sluice-checkout");
    let (code, said) = sluice(
        f,
        &[
            "job",
            "run",
            "--claim",
            claim,
            "--branch",
            "main",
            "--out",
            dir.to_str().unwrap(),
            "--checkout",
            checkout.to_str().unwrap(),
        ],
    );
    assert_eq!(code, sluice::INTERNAL, "{said}");
    assert!(
        said.contains("no report: the tree fails the settings check"),
        "{said}"
    );
    assert!(f.world.started().is_empty(), "no task started");
    assert!(!dir.join("report.json").exists());
    assert!(!checkout.exists(), "no checkout kept for the job's steps");
    assert!(f.world.live_places().is_empty(), "its checkout released");
    let why = std::fs::read_to_string(dir.join("why")).unwrap();
    assert!(
        why.contains("no task of the tree has the tag gate"),
        "{why}"
    );
    assert_eq!(settings_of(&dir), ["#gate"]);
    dir
}

/// The checks the refusals `dir` hands over name.
fn settings_of(dir: &std::path::Path) -> Vec<String> {
    let bytes = std::fs::read(dir.join("settings.json")).unwrap();
    let refused: Vec<sluice_seams::SettingsRefusal> = serde_json::from_slice(&bytes).unwrap();
    refused.into_iter().filter_map(|r| r.entry).collect()
}

/// `main`'s one pooled run, ended by its record for a settings refusal the
/// job handed over: it keeps the refusal, and no check of it is decided.
fn ended_with_settings(f: &Fakes) {
    use sluice_core::records::{CheckOutcome, RunState};
    let run = pooled_runs(f)[0].clone();
    assert_eq!(run.state, RunState::Closed);
    let ended = run.ended.expect("ended");
    let entries: Vec<_> = ended
        .settings
        .iter()
        .map(|r| (r.gate.as_deref(), r.entry.as_deref()))
        .collect();
    assert_eq!(entries, [(Some("main"), Some("#gate"))]);
    assert_eq!(ended.outcomes.len(), 1, "{ended:?}");
    assert!(
        matches!(ended.outcomes["#gate"], CheckOutcome::None { .. }),
        "{ended:?}"
    );
    assert!(f.world.signed_adds().is_empty(), "nothing signed is kept");
}

/// satisfies: settings-check, "In a pool": a pool's job whose tree requires
/// a check no task gives starts no task and hands the refusal over in place
/// of a report; its sign job signs nothing for it, and its record ends the
/// run with the refusal and no outcome of a check.
#[test]
fn job_run_hands_over_a_settings_refusal() {
    support::in_kit(|kit| {
        let f = Fakes::new();
        let claim = pooled(&f, &["a"]);
        let out = support::folder(&kit, "job-run-settings");
        let ran = job_run_refused(&f, &claim, out.as_path());
        let sign = out.as_path().join("sluice-sign");
        let (code, said) = sluice(
            &f,
            &[
                "job",
                "sign",
                "--claim",
                &claim,
                "--branch",
                "main",
                "--from",
                ran.to_str().unwrap(),
                "--out",
                sign.to_str().unwrap(),
            ],
        );
        assert_eq!(code, 0, "{said}");
        assert!(said.contains("nothing to sign: the tree fails"), "{said}");
        assert!(!sign.join("subjects").exists());
        let (code, said) = sluice(
            &f,
            &[
                "job",
                "record",
                "--claim",
                &claim,
                "--branch",
                "main",
                "--from",
                out.as_path().to_str().unwrap(),
            ],
        );
        assert_eq!(code, 0, "{said}");
        ended_with_settings(&f);
    });
}

/// satisfies: settings-check, "In a pool": a CodeBuild run build hands the
/// refusal over as a job on GitHub does, its sign build signs nothing with
/// the pool's key, and its record ends the run with it.
#[test]
fn a_codebuild_job_hands_over_a_settings_refusal() {
    support::in_kit(|kit| {
        let aws = support::aws::FakeAws::new();
        let key = aws.with_key("alias/sluice-sign");
        aws.point_here();
        let f = Fakes::new();
        let claim = pooled_as(&f, &on_codebuild(&support::aws::public(&key)), &["a"]);
        let out = support::folder(&kit, "job-build-settings");
        let ran = job_run_refused(&f, &claim, out.as_path());
        let arn = run_build(&aws, &claim, &ran);
        let sign = out.as_path().join("sign");
        let sign = sign.to_str().unwrap();
        let (code, said) = sluice(&f, &["job", "sign", "--build", &arn, "--out", sign]);
        assert_eq!(code, 0, "{said}");
        assert!(said.contains("nothing to sign: the tree fails"), "{said}");
        let from = std::path::Path::new(sign);
        assert!(!from.join("record.json").exists());
        assert_eq!(settings_of(&from.join("run")), ["#gate"]);
        let signs = aws.operations().iter().filter(|o| *o == "Sign").count();
        assert_eq!(signs, 0, "the key is not used");
        let (code, said) = sluice(&f, &["job", "record", "--build", &arn, "--from", sign]);
        assert_eq!(code, 0, "{said}");
        ended_with_settings(&f);
    });
}

/// satisfies: `a-launched-run-runs-in-one-job-and-is-signed-in-another`:
/// the sign job signs only what the combination's tree bears out.
#[test]
fn job_sign_signs_only_what_the_tree_bears_out() {
    support::in_kit(|kit| {
        let f = Fakes::new();
        let claim = pooled(&f, &["a", "b"]);
        let out = support::folder(&kit, "job-sign");
        let ran = job_run(&f, &claim, out.as_path());
        let report: sluice_seams::RunReport =
            serde_json::from_slice(&std::fs::read(ran.join("report.json")).unwrap()).unwrap();
        let key_of = |task: &str| {
            report
                .tasks
                .iter()
                .find(|t| t.task == task)
                .unwrap_or_else(|| panic!("{task} in the report"))
                .hash
                .clone()
        };
        let (a, _) = (key_of("a:test"), key_of("b:test"));
        // b:test's key is one the combination's tree does not bear out.
        f.world.forges("b:test");
        let starts = f.world.run_starts().len();
        let version = f.world.version("main");
        let results = f.world.results_log();
        let sign = out.as_path().join("sluice-sign");
        let (code, said) = sluice(
            &f,
            &[
                "job",
                "sign",
                "--claim",
                &claim,
                "--branch",
                "main",
                "--from",
                out.as_path().to_str().unwrap(),
                "--out",
                sign.to_str().unwrap(),
            ],
        );
        assert_eq!(code, 0, "{said}");
        assert!(said.contains("not signed: b:test"), "{said}");
        assert!(said.contains("signs 1 keys"), "{said}");
        let subjects = std::fs::read_to_string(sign.join("subjects")).unwrap();
        assert_eq!(subjects, format!("{a}  a:test@macos-arm64\n"));
        let run: sluice::signing::statement::Run =
            serde_json::from_slice(&std::fs::read(sign.join("predicate.json")).unwrap()).unwrap();
        assert_eq!(run.results.len(), 1);
        assert_eq!(run.results[0].check, "a:test");
        assert_eq!(run.claim.as_deref(), Some(claim.as_str()));
        assert_eq!(run.claims.system, "macos-arm64");
        assert_eq!(run.combination, pooled_combination(&f));
        assert_eq!(
            std::fs::read_to_string(sign.join("predicate-type")).unwrap(),
            sluice::signing::statement::RUN_PREDICATE
        );
        assert_eq!(f.world.run_starts().len(), starts, "nothing of it ran");
        assert_eq!(f.world.version("main"), version, "no state written");
        assert_eq!(f.world.results_log(), results, "nothing recorded");

        // Every key refused: no subjects, so nothing is signed.
        f.world.forges("a:test");
        let (code, said) = sluice(
            &f,
            &[
                "job",
                "sign",
                "--claim",
                &claim,
                "--branch",
                "main",
                "--from",
                ran.to_str().unwrap(),
                "--out",
                sign.to_str().unwrap(),
            ],
        );
        assert_eq!(code, 0, "{said}");
        assert!(said.contains("no key the tree bears out"), "{said}");
        assert!(!sign.join("subjects").exists());
    });
}

/// The revision of `main`'s first combination.
fn pooled_combination(f: &Fakes) -> Rev {
    let snap = f.sluice().seams().state.read("main").unwrap();
    sluice_core::line::Line::load("main", snap)
        .unwrap()
        .doc
        .candidates[0]
        .revision
        .clone()
}

/// `sluice job sign` under `claim` on `main`, from `from`, into `out`'s
/// `sluice-sign`; and the bundle `actions/attest` would make of what it
/// wrote, its signatures aside.
fn job_sign(f: &Fakes, claim: &str, from: &std::path::Path, out: &std::path::Path) -> String {
    use base64::Engine as _;
    let sign = out.join("sluice-sign");
    let (code, said) = sluice(
        f,
        &[
            "job",
            "sign",
            "--claim",
            claim,
            "--branch",
            "main",
            "--from",
            from.to_str().unwrap(),
            "--out",
            sign.to_str().unwrap(),
        ],
    );
    assert_eq!(code, 0, "{said}");
    let run: sluice::signing::statement::Run =
        serde_json::from_slice(&std::fs::read(sign.join("predicate.json")).unwrap()).unwrap();
    let statement = sluice::signing::statement::Statement::of(run);
    let payload =
        base64::engine::general_purpose::STANDARD.encode(serde_json::to_vec(&statement).unwrap());
    serde_json::json!({
        "mediaType": "application/vnd.dev.sigstore.bundle.v0.3+json",
        "dsseEnvelope": {
            "payloadType": "application/vnd.in-toto+json",
            "payload": payload,
            "signatures": [],
        },
    })
    .to_string()
}

/// `sluice job record` under `claim` on `main`, with `bundle` where given.
fn job_record(f: &Fakes, claim: &str, bundle: Option<&std::path::Path>) -> (i32, String) {
    let mut args = vec!["job", "record", "--claim", claim, "--branch", "main"];
    if let Some(b) = bundle {
        args.extend(["--bundle", b.to_str().unwrap()]);
    }
    sluice(f, &args)
}

/// A pool on GitHub whose job left its run's report and its bundle in the
/// folder given, as the host that leads the branch downloads them.
struct LeftBy(std::path::PathBuf);

impl sluice::profiles::checks::Launcher for LeftBy {
    fn launch(&self, _: &sluice_seams::Launch) -> anyhow::Result<()> {
        Ok(())
    }

    fn job(
        &self,
        _: &(String, sluice_seams::Setting),
        _: &std::collections::BTreeMap<String, String>,
        _: &str,
        _: Option<&str>,
    ) -> anyhow::Result<sluice_seams::Job> {
        Ok(sluice_seams::Job::None)
    }

    fn wake(
        &self,
        _: &(String, sluice_seams::Setting),
        _: &str,
        _: Option<&str>,
    ) -> anyhow::Result<()> {
        Ok(())
    }

    fn handed(
        &self,
        _: &(String, sluice_seams::Setting),
        _: &(String, sluice_seams::Setting),
        _: &str,
        _: Option<&str>,
        _: &std::path::Path,
    ) -> anyhow::Result<Option<sluice::profiles::checks::Handed>> {
        Ok(Some(sluice::profiles::checks::Handed {
            report: Some(self.0.join("sluice-run")),
            bundle: Some(self.0.join("bundle.json")),
            refused: None,
            at: Some("https://github.com/o/r/actions/runs/7".into()),
        }))
    }
}

/// satisfies: `sluice-runs-named-checks-at-a-landed-revision-when-asked`,
/// `the-leading-host-records-a-pools-signed-result`: a pool's job runs an
/// asked check at the revision it was asked at, and signs it under that
/// revision where a combination's would be; its record, or the leading
/// host's, ends the run, and keeps the job's address where a check failed.
#[test]
fn a_pools_job_signs_an_asked_check_under_its_revision() {
    support::in_kit(|kit| {
        use sluice_core::records::{CheckOutcome, RunState};
        let entry = |f: &Fakes| {
            let snap = f.sluice().seams().state.read("main").unwrap();
            let doc = sluice_core::line::Line::load("main", snap).unwrap().doc;
            assert!(doc.candidates.is_empty(), "no combination");
            doc.asked[0].clone()
        };
        for (name, fails, by_lead) in [
            ("asked-passed", false, false),
            ("asked-failed", true, false),
            ("asked-by-lead", true, true),
        ] {
            let f = Fakes::new();
            let files = [(POLICY_PATH, POOLED), ("a/lib", "a1"), ("b/lib", "b1")];
            f.world.init("main", &files);
            f.world.task("a:test", "a/");
            f.world.task("b:test", "b/");
            if fails {
                f.world.fails_with("b:test", "b/lib", "b1");
            }
            f.world.be_host("a");
            f.world.signs_as("box");
            f.world.no_room();
            let lead = pool_lead(&f);
            let revision = f.world.tip("main");
            let checks = ["#gate".to_string()];
            let asked = lead
                .read_ask("main", revision.as_str(), &checks)
                .unwrap()
                .expect("the ask is taken");
            lead.ask_checks(&asked).unwrap();
            lead.step("main").unwrap();
            let launches = f.world.launches();
            assert_eq!(launches.len(), 1, "the pool's job dispatched");
            assert_eq!(launches[0].combination, revision);
            let claim = launches[0].claim.clone();
            f.world.be_host("runner");

            let out = support::folder(&kit, name);
            let ran = job_run(&f, &claim, out.as_path());
            let kept = std::fs::read_to_string(out.as_path().join("sluice-checkout")).unwrap();
            let place = f.world.made_places().last().cloned().unwrap();
            assert!(kept.ends_with(&format!("\n{place}\n")), "{kept}");
            let bundle = out.as_path().join("bundle.json");
            std::fs::write(&bundle, job_sign(&f, &claim, &ran, out.as_path())).unwrap();
            let signed: sluice::signing::statement::Run = serde_json::from_slice(
                &std::fs::read(out.as_path().join("sluice-sign/predicate.json")).unwrap(),
            )
            .unwrap();
            assert_eq!(signed.combination, revision);
            assert_eq!(signed.results.len(), 2);

            match by_lead {
                true => {
                    let checks = sluice::profiles::checks::Checks::new(
                        std::path::Path::new("/nonexistent/repo.git"),
                        "sluice".into(),
                        sluice::instance::Instance::from_file(None, 4).unwrap(),
                        sluice::programs::Programs::of_command().unwrap(),
                    )
                    .with_pool("github", Box::new(LeftBy(out.as_path().to_path_buf())));
                    f.world.be_host("a");
                    let said = sluice::job::record_ended(&pool_lead(&f), &checks, "main").unwrap();
                    assert!(said[0].starts_with("ended pool/forge/"), "{said:?}");
                }
                false => {
                    let (code, said) = sluice::caller::as_caller(in_a_workflow_run("7"), || {
                        let from = ran.to_str().unwrap();
                        let bundle = bundle.to_str().unwrap();
                        let job = ["job", "record", "--claim", &claim, "--branch", "main"];
                        let left = ["--bundle", bundle, "--from", from];
                        sluice(&f, &[&job[..], &left[..]].concat())
                    });
                    assert_eq!(code, 0, "{said}");
                }
            }
            let adds = f.world.signed_adds();
            assert_eq!(adds.len(), 1);
            assert_eq!(adds[0].0, "forge");
            let at = format!("{revision}/macos-arm64/");
            assert!(adds[0].1.starts_with(&at), "{}", adds[0].1);

            let e = entry(&f);
            assert_eq!(e.runs[0].state, RunState::Closed);
            let ended = e.runs[0].ended.clone().expect("ended");
            assert_eq!(ended.outcomes["a:test"], CheckOutcome::Passed);
            let failed = ended.outcomes["b:test"] == CheckOutcome::Failed;
            assert_eq!(failed, fails, "{ended:?}");
            assert!(e.ended(), "nothing of it is left to run");
            let log = e.run_logs.get(&0).map(String::as_str);
            let address = "https://github.com/o/r/actions/runs/7";
            assert_eq!(log, fails.then_some(address));
        }
    });
}

/// run-signing's "A run that names its files counts as the same run without
/// them": a pool's bundle whose passed check names a file, pushed, ends the
/// run with the outcomes it holds, and is added to its signer's runs byte
/// for byte.
#[test]
fn job_record_takes_a_run_that_names_its_files() {
    support::in_kit(|kit| {
        use base64::Engine as _;
        use sluice::signing::statement::{Run, Statement};
        use sluice_core::records::{CheckOutcome, RunState};
        let base64 = base64::engine::general_purpose::STANDARD;
        let f = Fakes::new();
        let claim = pooled(&f, &["a", "b"]);
        let out = support::folder(&kit, "job-record-files");
        let ran = job_run(&f, &claim, out.as_path());
        let mut bundle: serde_json::Value =
            serde_json::from_str(&job_sign(&f, &claim, &ran, out.as_path())).unwrap();
        let payload = &mut bundle["dsseEnvelope"]["payload"];
        let signed = base64.decode(payload.as_str().unwrap()).unwrap();
        let mut run: Run = serde_json::from_value(
            serde_json::from_slice::<serde_json::Value>(&signed).unwrap()["predicate"].take(),
        )
        .unwrap();
        for r in &mut run.results {
            if r.check == "a:test" {
                r.files.insert(format!("{}.tar.gz", r.key), "e8".repeat(32));
            } else {
                r.outcome = sluice_seams::Outcome::Fail;
            }
        }
        run.pushed = Some(true);
        let statement = Statement::of(run);
        assert_eq!(statement.subject.len(), 3, "two checks and one file");
        *payload = base64
            .encode(serde_json::to_vec(&statement).unwrap())
            .into();
        let bytes = serde_json::to_vec_pretty(&bundle).unwrap();
        let path = out.as_path().join("bundle.json");
        std::fs::write(&path, &bytes).unwrap();

        let (code, said) = job_record(&f, &claim, Some(&path));
        assert_eq!(code, 0, "{said}");
        let adds = f.world.signed_adds();
        assert_eq!(adds.len(), 1);
        assert_eq!(adds[0].0, "forge");
        assert_eq!(adds[0].2, bytes, "byte for byte");
        let run = pooled_runs(&f)[0].clone();
        assert_eq!(run.state, RunState::Closed);
        let ended = run.ended.expect("ended");
        assert_eq!(ended.outcomes.get("a:test"), Some(&CheckOutcome::Passed));
        assert_eq!(ended.outcomes.get("b:test"), Some(&CheckOutcome::Failed));
    });
}

/// satisfies: `a-claim-lapses-only-when-its-holder-shows-no-sign-of-life`:
/// a record under a lapsed claim is refused.
#[test]
fn job_record_under_a_lapsed_claim_is_refused() {
    support::in_kit(|kit| {
        use sluice_core::records::{CheckOutcome, RunState};
        // Under the claim that holds the run: the bundle among the pool's
        // signer's runs, and the run ended from it and closed in one write.
        let f = Fakes::new();
        let claim = pooled(&f, &["a"]);
        let out = support::folder(&kit, "job-record");
        let ran = job_run(&f, &claim, out.as_path());
        let bundle = out.as_path().join("bundle.json");
        std::fs::write(&bundle, job_sign(&f, &claim, &ran, out.as_path())).unwrap();
        let version = f.world.version("main");
        let (code, said) = job_record(&f, &claim, Some(&bundle));
        assert_eq!(code, 0, "{said}");
        assert_eq!(f.world.version("main"), version + 1, "one write");
        let adds = f.world.signed_adds();
        assert_eq!(adds.len(), 1);
        assert_eq!(adds[0].0, "forge");
        let combination = pooled_combination(&f);
        assert!(
            adds[0]
                .1
                .starts_with(&format!("{combination}/macos-arm64/")),
            "{}",
            adds[0].1
        );
        assert_eq!(adds[0].2, std::fs::read(&bundle).unwrap());
        let run = pooled_runs(&f)[0].clone();
        assert_eq!(run.state, RunState::Closed);
        let ended = run.ended.expect("ended");
        assert_eq!(
            ended.outcomes.get("a:test"),
            Some(&CheckOutcome::Passed),
            "{ended:?}"
        );

        // A claim that lapsed: refused, with nothing written.
        let f = Fakes::new();
        let claim = pooled(&f, &["a"]);
        let out = support::folder(&kit, "job-record-lapsed");
        let ran = job_run(&f, &claim, out.as_path());
        let bundle = out.as_path().join("bundle.json");
        std::fs::write(&bundle, job_sign(&f, &claim, &ran, out.as_path())).unwrap();
        f.world.be_host("a");
        f.world.move_job(
            &claim,
            sluice_seams::Job::Ended {
                recorded: false,
                why: None,
            },
        );
        pool_lead(&f).step("main").unwrap();
        f.world.be_host("runner");
        let lapsed = pooled_runs(&f)[0].clone();
        assert_eq!(
            lapsed.state,
            RunState::Closed,
            "the lead ended the lapsed claim"
        );
        let version = f.world.version("main");
        let (code, said) = job_record(&f, &claim, Some(&bundle));
        assert_eq!(code, sluice::FAILED, "{said}");
        assert!(said.contains("no longer holds a run of main"), "{said}");
        assert_eq!(f.world.version("main"), version, "nothing written");
        assert!(f.world.signed_adds().is_empty(), "no bundle added");
        assert_eq!(pooled_runs(&f)[0], lapsed);

        // With no bundle, after a run job that kept no report: ended with no
        // outcome, for why the run job gave.
        let f = Fakes::new();
        let claim = pooled(&f, &["a"]);
        let out = support::folder(&kit, "job-record-none");
        let ran = out.as_path().join("sluice-run");
        std::fs::create_dir_all(&ran).unwrap();
        std::fs::write(ran.join("why"), "the runner had no room for the run").unwrap();
        let (code, said) = sluice(
            &f,
            &[
                "job",
                "record",
                "--claim",
                &claim,
                "--branch",
                "main",
                "--from",
                out.as_path().to_str().unwrap(),
            ],
        );
        assert_eq!(code, 0, "{said}");
        let run = pooled_runs(&f)[0].clone();
        assert_eq!(run.state, RunState::Closed);
        assert_eq!(
            run.ended.unwrap().outcomes["#gate"],
            CheckOutcome::None {
                why: "the runner had no room for the run".into()
            }
        );
        assert!(f.world.signed_adds().is_empty());
    });
}

/// GitHub's names for the workflow run a job runs in, as each of its jobs
/// is given them.
fn in_a_workflow_run(id: &str) -> std::collections::BTreeMap<String, String> {
    [
        ("GITHUB_SERVER_URL", "https://github.com"),
        ("GITHUB_REPOSITORY", "o/r"),
        ("GITHUB_RUN_ID", id),
    ]
    .into_iter()
    .map(|(k, v)| (k.to_string(), v.to_string()))
    .collect()
}

/// `rounds` rounds of a pool's run of `main`'s one submission whose sign
/// job, in the workflow run `<n>` of the `n`th dispatch, records its run
/// from a run job's directory holding `why` and `step`, or nothing; the
/// lead steps after each record, once any wait the record began is over.
/// The claims dispatched, in order.
fn records_with_no_report(
    f: &Fakes,
    kit: &weir_resident::kit::Kit,
    why: Option<&str>,
    step: Option<&str>,
    rounds: usize,
) -> Vec<String> {
    pooled(f, &["a"]);
    for _ in 0..rounds {
        records_one(f, kit, why, step);
        lead_steps_past_the_wait(f);
    }
    f.world.launches().into_iter().map(|l| l.claim).collect()
}

/// The run of the pool's newest job recorded, as [`records_with_no_report`]
/// has it, with no round of the lead after it.
fn records_one(f: &Fakes, kit: &weir_resident::kit::Kit, why: Option<&str>, step: Option<&str>) {
    let n = f.world.launches().len().to_string();
    let claim = f.world.launches().last().expect("dispatched").claim.clone();
    // Each record's own, whatever other world of the test has its own first.
    static RECORDS: std::sync::atomic::AtomicUsize = std::sync::atomic::AtomicUsize::new(0);
    let nth = RECORDS.fetch_add(1, std::sync::atomic::Ordering::Relaxed);
    let from = support::folder(kit, &format!("job-record-{nth}"));
    let ran = from.join("sluice-run");
    for (file, words) in [("why", why), ("step", step)] {
        if let Some(words) = words {
            std::fs::create_dir_all(&ran).unwrap();
            std::fs::write(ran.join(file), words).unwrap();
        }
    }
    let from = from.to_str().unwrap();
    let args = [
        "job", "record", "--claim", &claim, "--branch", "main", "--from", from,
    ];
    let (code, said) = sluice::caller::as_caller(in_a_workflow_run(&n), || sluice(f, &args));
    assert_eq!(code, 0, "{said}");
}

/// A round of `main`'s lead, once the pool's wait is over.
fn lead_steps_past_the_wait(f: &Fakes) {
    support::pass_waits(f, "main");
    f.world.be_host("a");
    pool_lead(f).step("main").unwrap();
    f.world.be_host("runner");
}

/// `main`'s submission `id`, as its records hold it.
fn main_sub(f: &Fakes, id: u64) -> sluice_core::records::Submission {
    let snap = f.sluice().seams().state.read("main").unwrap();
    let line = sluice_core::line::Line::load("main", snap).unwrap();
    line.subs.get(&id).cloned().expect("a live submission")
}

/// A pool's run that its sign job's record ends after a run job that
/// handed over no report and no why, three times, reads the combination
/// failed, and is dispatched no more.
fn reads_failed_at_the_bound(f: &Fakes, claims: &[String], said: &str) {
    assert_eq!(claims.len(), 3, "three dispatches: {claims:?}");
    for _ in 0..2 {
        f.world.be_host("a");
        pool_lead(f).step("main").unwrap();
    }
    assert_eq!(f.world.launches().len(), 3, "none past the bound");
    let sub = main_sub(f, 1);
    assert_eq!(sub.state, sluice_core::records::State::Failed);
    assert!(!sub.failed.is_empty());
    for t in &sub.failed {
        assert!(t.hash.is_empty(), "no key: it has no result: {t:?}");
        let words = t.not_run.as_deref().expect("named not run");
        assert!(words.contains(said), "{t:?}");
        assert!(
            words.contains("its log is at https://github.com/o/r/actions/runs/3"),
            "where GitHub keeps the last run's log: {t:?}"
        );
    }
    assert!(f.world.results_log().is_empty(), "nothing under any key");
    assert!(f.world.signed_adds().is_empty(), "nothing signed");
}

/// satisfies: `a-pools-job-start-is-its-claim-and-a-lost-job-lapses`,
/// `a-candidate-with-no-outcome-in-runs-in-a-row-reads-not-passed`: a
/// pool's run that its sign job's record ends after a run job that handed
/// over no report and no why is a lapsed claim, and counts toward the runs
/// in a row: at the bound the combination reads failed, each check named
/// with the record's words and where GitHub keeps the log, nothing under a
/// key, and no job dispatched again (timber #257 and #258 on 2026-12-21,
/// whose macOS run job's `sluice job setup` exited 134, dispatched 330
/// times).
#[test]
fn a_pools_runs_recorded_with_no_report_count_toward_the_runs_in_a_row() {
    support::in_kit(|kit| {
        let f = Fakes::new();
        let claims = records_with_no_report(&f, &kit, None, None, 3);
        reads_failed_at_the_bound(&f, &claims, "the run job kept no report");
    });
}

/// satisfies: `a-run-whose-executor-stopped-has-no-outcome`,
/// `a-candidate-with-no-outcome-in-runs-in-a-row-reads-not-passed`: a
/// pool's run whose run job says its run started and was lost counts
/// toward the runs in a row as a host's lost run does.
#[test]
fn a_pools_runs_recorded_lost_count_toward_the_runs_in_a_row() {
    support::in_kit(|kit| {
        let f = Fakes::new();
        let lost = "the run's executor stopped before it reported";
        let claims = records_with_no_report(&f, &kit, Some(lost), None, 3);
        reads_failed_at_the_bound(&f, &claims, lost);
    });
}

/// satisfies: `a-run-whose-gate-never-started-blames-no-one`,
/// `a-candidate-with-no-outcome-in-runs-in-a-row-reads-not-passed`: a
/// pool's run whose run job says its tests could not start counts toward
/// nothing, round after round, and blames no one, as a host's does. It is
/// the pool's fault, logged once, with the step and the words it handed
/// over.
#[test]
fn a_pools_runs_that_could_not_start_count_toward_nothing() {
    support::in_kit(|kit| {
        let f = Fakes::new();
        let why = format!("could not start: {PROTO_FAILS}");
        let claims = records_with_no_report(&f, &kit, Some(&why), Some("equip"), 5);
        assert!(claims.len() > 5, "tried past the runs in a row: {claims:?}");
        let sub = main_sub(&f, 1);
        assert_ne!(sub.state, sluice_core::records::State::Failed);
        assert!(sub.failed.is_empty(), "{:?}", sub.failed);
        assert!(f.world.delivered().is_empty(), "nobody is blamed or told");
        assert!(f.world.results_log().is_empty(), "nothing under any key");
        let snap = f.sluice().seams().state.read("main").unwrap();
        let doc = sluice_core::line::Line::load("main", snap).unwrap().doc;
        assert!(
            doc.candidates.iter().all(|c| c.not_run_runs == 0),
            "none counts toward the runs in a row"
        );
        let ended = doc.candidates[0].runs[4].ended.clone().expect("ended");
        assert_eq!(
            ended.outcomes["#gate"],
            sluice_core::records::CheckOutcome::None { why },
            "the record keeps why it had no outcome"
        );
        let [fault] = &doc.start_failures[..] else {
            panic!("{:?}", doc.start_failures)
        };
        assert_eq!(
            (fault.host.as_str(), fault.system.as_deref()),
            ("pool/forge", Some("macos-arm64"))
        );
        assert_eq!(
            (fault.step.as_str(), fault.words.as_str(), fault.runs),
            ("equip", PROTO_FAILS, 5)
        );
        assert_eq!(start_failed_lines(&f), 1, "logged once");
    });
}

/// What `proto install` says on a pool's machine that lacks it.
const PROTO_FAILS: &str = "proto install: could not be run: No such file or directory";

/// How many `start-failed` lines `main`'s log holds.
fn start_failed_lines(f: &Fakes) -> usize {
    let snapshot = sluice_seams::State::read(&f.state, "main").unwrap();
    let log = sluice_core::line::Line::read_log(&snapshot).unwrap();
    let failed = |e| matches!(e, sluice_core::records::Event::StartFailed { .. });
    log.into_iter().filter(|l| failed(l.event.clone())).count()
}

/// actions-pool's "A setup's archive has another digest" and "A job that
/// stopped before it could say why": a run job that hands over the step
/// `setup` could not start its run, time after time, so nobody is blamed
/// and the status names the pool, the step and its words; one that hands
/// over neither is a lapsed claim, which counts.
#[test]
fn a_setup_that_could_not_be_installed_is_a_run_that_could_not_start() {
    support::in_kit(|kit| {
        let doc = |f: &Fakes| {
            let snap = f.sluice().seams().state.read("main").unwrap();
            sluice_core::line::Line::load("main", snap).unwrap().doc
        };
        let f = Fakes::new();
        let digest = "the archive of proto 0.64.2 has another SHA-256";
        let why = format!("could not start: {digest}");
        records_with_no_report(&f, &kit, Some(&why), Some("setup"), 4);
        let (code, said) = sluice(&f, &["status", "main"]);
        assert_eq!(code, 0, "{said}");
        let line = said
            .lines()
            .find(|l| l.starts_with("could not start: 4 runs of main on pool/forge "))
            .unwrap_or_else(|| panic!("{said}"));
        assert!(line.contains("its setup failing"), "{line}");
        assert!(line.ends_with(digest), "{line}");
        assert!(main_sub(&f, 1).failed.is_empty(), "nobody is blamed");
        assert_eq!(doc(&f).candidates[0].not_run_runs, 0);

        let f = Fakes::new();
        records_with_no_report(&f, &kit, None, None, 1);
        assert!(doc(&f).start_failures.is_empty(), "a lapsed claim");
        assert_eq!(doc(&f).candidates[0].not_run_runs, 1);
        let ended = doc(&f).candidates[0].runs[0].ended.clone().unwrap();
        assert!(format!("{ended:?}").contains("the run job kept no report"));
    });
}

/// actions-pool's "Equipping fails in the run job" and "The checkout cannot
/// be made", and a machine with no room: the run job's directory names the
/// step its start failed at beside why, and it exits 3.
#[test]
fn job_run_hands_over_the_step_its_start_failed_at() {
    support::in_kit(|kit| {
        let lacks = "fatal: invalid reference: 05b3ce00";
        type Fails<'a> = &'a dyn Fn(&Fakes);
        let cases: [(&str, String, Fails<'_>); 3] = [
            ("equip", format!("could not start: {PROTO_FAILS}"), &|f| {
                f.world.start_fails(Some(PROTO_FAILS))
            }),
            ("checkout", format!("could not start: {lacks}"), &|f| {
                f.world.checkout_fails(Some(lacks))
            }),
            ("room", "the runner had no room for the run".into(), &|f| {
                f.world.refuse_next_start()
            }),
        ];
        for (step, why, fails) in cases {
            let f = Fakes::new();
            let claim = pooled(&f, &["a"]);
            fails(&f);
            let out = support::folder(&kit, &format!("job-run-{step}"));
            let dir = out.join("sluice-run");
            let checkout = out.join("sluice-checkout");
            let args = [
                "job",
                "run",
                "--claim",
                &claim,
                "--branch",
                "main",
                "--out",
                dir.to_str().unwrap(),
                "--checkout",
                checkout.to_str().unwrap(),
            ];
            let (code, said) = sluice(&f, &args);
            assert_eq!(code, 3, "{step}: {said}");
            let read = |file: &str| std::fs::read_to_string(dir.join(file)).unwrap();
            assert_eq!(read("step"), format!("{step}\n"));
            assert_eq!(read("why").trim_end(), why, "{step}");
            assert!(!dir.join("report.json").exists(), "{step}");
        }
    });
}

/// `main`'s one fault, as `sluice status main --json` gives it, and its
/// line in words, which ends its wait at `next_at`.
fn the_fault(f: &Fakes) -> (serde_json::Value, String) {
    let doc = json(&sluice(f, &["status", "main", "--json"]).1);
    let all = doc["start_failures"].as_array().expect("its faults");
    assert_eq!(all.len(), 1, "{doc}");
    let of = |key: &str| all[0][key].as_str().unwrap().to_string();
    let runs = all[0]["runs"].as_u64().unwrap();
    let many = if runs == 1 { "run" } else { "runs" };
    let system = all[0]["system"].as_str();
    let on = system.map(|s| format!(" ({s})")).unwrap_or_default();
    let line = format!(
        "could not start: {runs} {many} of main on {}{on} since {}, its {} failing, so nobody is \
         blamed and its submissions wait to be tried again at {}: {}",
        of("host"),
        of("since"),
        of("step"),
        of("next_at"),
        of("words"),
    );
    (all[0].clone(), line)
}

/// The run of the pool's newest job recorded as one that `proto install`
/// kept from starting.
fn proto_fails(f: &Fakes, kit: &weir_resident::kit::Kit) {
    let why = format!("could not start: {PROTO_FAILS}");
    records_one(f, kit, Some(&why), Some("equip"));
}

/// run-outcome's "The operator's words": `sluice status <branch>` says a
/// pool's fault with its system, its step, its words and its next try, and
/// `--json` gives them with no wait of its own; a host's too, and with no
/// time once its wait is over.
#[test]
fn status_says_a_pools_fault_and_its_next_try() {
    support::in_kit(|kit| {
        let f = Fakes::new();
        let why = format!("could not start: {PROTO_FAILS}");
        records_with_no_report(&f, &kit, Some(&why), Some("equip"), 4);
        proto_fails(&f, &kit);
        let (fault, line) = the_fault(&f);
        assert_eq!(fault["host"], "pool/forge");
        assert_eq!(fault["system"], "macos-arm64");
        assert_eq!(fault["step"], "equip");
        assert_eq!(fault["words"], PROTO_FAILS);
        assert_eq!(fault["runs"], 5);
        for key in ["wait", "first", "asked"] {
            assert!(fault.get(key).is_none(), "{key}: {fault}");
        }
        let (code, said) = sluice(&f, &["status", "main"]);
        assert_eq!(code, 0, "{said}");
        assert!(said.lines().any(|l| l == line), "{line}\n{said}");
    });

    let f = setup();
    f.world.start_fails(Some(PROTO_FAILS));
    work(&f, "unit/a", "agent-a", &[("plugin/a", Some("a"))]);
    sluice(&f, &["submit", BRANCH, "--worktree", "unit/a", "--no-wait"]);
    sluice(&f, &["step", BRANCH]);
    let doc = json(&sluice(&f, &["status", BRANCH, "--json"]).1);
    let fault = &doc["start_failures"][0];
    assert!(fault.get("system").is_none(), "{fault}");
    let next = fault["next_at"].as_str().unwrap();
    let ends = |at: &str| format!("wait to be tried again{at}: {PROTO_FAILS}");
    let said = sluice(&f, &["status", BRANCH]).1;
    assert!(said.contains(&ends(&format!(" at {next}"))), "{said}");
    support::pass_waits(&f, BRANCH);
    let doc = json(&sluice(&f, &["status", BRANCH, "--json"]).1);
    assert!(doc["start_failures"][0].get("next_at").is_none(), "{doc}");
    let said = sluice(&f, &["status", BRANCH]).1;
    assert!(said.contains(&ends("")), "{said}");
}

/// run-outcome's "A submission that waits for a fault names it": the
/// submission under test and the one behind it, with no combination yet,
/// each name the fault under their own line, and under `start_failures` in
/// `--json`, which is left out where there is none.
#[test]
fn a_submissions_status_names_the_fault_it_waits_for() {
    support::in_kit(|kit| {
        let f = Fakes::new();
        pooled(&f, &["a"]);
        let doc = json(&sluice(&f, &["status", "1", "--json"]).1);
        assert!(doc.get("start_failures").is_none(), "{doc}");
        proto_fails(&f, &kit);
        let head = f.world.work(&f.world.tip("main"), &[("b/lib", Some("b2"))]);
        f.world.session("unit/b", "agent-b", &head);
        f.world.be_host("a");
        let asked = sluice_core::SubmitRequest {
            head: sluice_core::SubmitHead::Worktree("unit/b".into()),
            branch: "main".into(),
            after: Vec::new(),
            priority: 0,
            subject: None,
            trace: None,
            drive: None,
        };
        pool_lead(&f).submit(&asked).unwrap().expect("accepted");
        f.world.be_host("runner");
        let (fault, line) = the_fault(&f);
        for id in ["1", "2"] {
            let (code, said) = sluice(&f, &["status", id]);
            assert_eq!(code, 0, "{said}");
            let lines: Vec<&str> = said.lines().collect();
            let own = lines.iter().position(|l| l.contains(&format!("#{id} ")));
            let named = lines.iter().position(|l| *l == line);
            assert!(own.is_some() && own < named, "#{id}: {said}");
            let count = lines.iter().filter(|l| **l == line).count();
            assert_eq!(count, 1, "#{id}: {said}");
            let doc = json(&sluice(&f, &["status", id, "--json"]).1);
            assert_eq!(doc["start_failures"], serde_json::json!([fault]));
        }
    });
}

/// submission-wait's "The fault begins and is tried again", "Out of time"
/// and "The pool starts a run": a wait prints the fault its submission waits
/// for once for each next try, and goes on waiting; out of time under
/// `--json`, its document carries the fault; and it ends with the
/// submission landed, its document naming none.
#[test]
fn a_wait_names_the_fault_and_goes_on_waiting() {
    support::in_kit(|kit| {
        for as_json in [false, true] {
            let kit = &kit;
            let f = Fakes::new();
            // Its run plans no task here, so it lands with nothing signed.
            pooled_as(&f, &pooled_requiring_none(), &["a"]);
            let lines = std::cell::RefCell::new(Vec::new());
            let each = |n: usize| {
                match n {
                    1 => {
                        proto_fails(&f, kit);
                        lines.borrow_mut().push(the_fault(&f).1);
                    }
                    // The wait over and nothing tried yet: no line more.
                    3 => support::pass_waits(&f, "main"),
                    5 => {
                        lead_steps_past_the_wait(&f);
                        proto_fails(&f, kit);
                        lines.borrow_mut().push(the_fault(&f).1);
                    }
                    8 => {
                        lead_steps_past_the_wait(&f);
                        let name = format!("a-wait-{as_json}");
                        records_signing_nothing(&f, kit, &name, HandedOver::Report);
                        for _ in 0..3 {
                            lead_steps_past_the_wait(&f);
                        }
                    }
                    _ => {}
                }
                true
            };
            let pause = Meanwhile(Cell::new(0), each);
            let mut args = vec!["wait", "1"];
            if as_json {
                args.push("--json");
            }
            let (code, said) = sluice_with(&f, &pause, &args);
            assert_eq!(code, LANDED, "{said}");
            let expected = lines.into_inner();
            assert_eq!(expected.len(), 2);
            assert_ne!(expected[0], expected[1]);
            if as_json {
                assert!(json(&said).get("start_failures").is_none(), "{said}");
                continue;
            }
            let faults: Vec<&str> = said
                .lines()
                .filter(|l| l.starts_with("could not start: "))
                .collect();
            assert_eq!(faults, expected, "{said}");
        }

        let f = Fakes::new();
        pooled(&f, &["a"]);
        proto_fails(&f, &kit);
        let (code, said) = sluice(&f, &["wait", "1", "--timeout", "2s", "--json"]);
        assert_eq!(code, sluice::WAITING, "{said}");
        let (fault, _) = the_fault(&f);
        assert!(fault["next_at"].is_string(), "{fault}");
        assert_eq!(json(&said)["start_failures"], serde_json::json!([fault]));
    });
}

/// [`POOLED`] requiring no check by name, its runs the pool's alone.
fn pooled_requiring_none() -> String {
    let policy = POOLED
        .replace("require = [\"#gate\"]\n", "")
        .replace("ed25519 AAAA\"\n", "ed25519 AAAA\"\nsystems = []\n");
    assert!(!policy.contains("#gate") && policy.contains("systems = []"));
    policy
}

/// What a pool's run job hands over to a sign job that signs nothing.
#[derive(Clone, Copy, Debug)]
enum HandedOver {
    Nothing,
    /// The report of its run.
    Report,
    /// A report that passed and names no task, whatever its run did.
    NoTask,
}

/// The newest pool's job of `main` run and recorded, handing over `what`
/// with nothing signed, in the folder `name`; and the lead's round after.
fn records_signing_nothing(f: &Fakes, kit: &weir_resident::kit::Kit, name: &str, what: HandedOver) {
    let claim = f.world.launches().last().expect("dispatched").claim.clone();
    let out = support::folder(kit, name);
    if !matches!(what, HandedOver::Nothing) {
        let report = job_run(f, &claim, out.as_path()).join("report.json");
        if matches!(what, HandedOver::NoTask) {
            let mut ran: sluice_seams::RunReport =
                serde_json::from_slice(&std::fs::read(&report).unwrap()).unwrap();
            ran.tasks.clear();
            std::fs::write(&report, serde_json::to_vec(&ran).unwrap()).unwrap();
        }
    }
    let from = out.as_path().to_str().unwrap();
    let args = [
        "job", "record", "--claim", &claim, "--branch", "main", "--from", from,
    ];
    let (code, said) = sluice(f, &args);
    assert_eq!(code, 0, "{said}");
    f.world.be_host("a");
    pool_lead(f).step("main").unwrap();
    f.world.be_host("runner");
}

/// Where `main`'s one submission stands, landed or live.
fn first_state(f: &Fakes) -> sluice_core::records::State {
    pool_lead(f).state(1).unwrap().expect("submitted").state
}

/// satisfies: `a-run-whose-executor-stopped-has-no-outcome@3f5937285e61`,
/// `a-candidate-with-no-outcome-in-runs-in-a-row-reads-not-passed@639a26718cf8`:
/// on a gate that requires no check by name, a pool's job that signed
/// nothing is no pass where it kept no report, where nothing of its report
/// is signed, or where a command suite's report names no command: it is
/// sent again up to the bound, and then the combination reads failed.
#[test]
fn a_pools_job_that_signed_nothing_for_an_empty_gate_is_sent_again_up_to_the_bound() {
    support::in_kit(|kit| {
        use sluice_core::records::State;
        for (n, (command, what)) in [
            (true, HandedOver::Nothing),
            (true, HandedOver::Report),
            (true, HandedOver::NoTask),
            (false, HandedOver::Nothing),
        ]
        .into_iter()
        .enumerate()
        {
            let f = Fakes::new();
            if command {
                f.world.runs_one_command("true");
            }
            pooled_as(&f, &pooled_requiring_none(), &["a"]);
            for round in 0..3 {
                let sent = f.world.launches().len();
                assert_eq!(sent, round + 1, "{command} {what:?}: one job a run");
                records_signing_nothing(&f, &kit, &format!("signed-nothing-{n}-{round}"), what);
                assert_ne!(first_state(&f), State::Landed, "{command} {what:?}");
            }
            f.world.be_host("a");
            pool_lead(&f).step("main").unwrap();
            assert_eq!(f.world.launches().len(), 3, "{command} {what:?}: no more");
            assert_eq!(first_state(&f), State::Failed, "{command} {what:?}");
        }
    });
}

/// satisfies: `a-verdict-is-the-gate-read-over-the-checks-the-candidate-affects@aff5c2b77526`:
/// on a gate that requires nothing, a pool's run whose runner planned no
/// task has nothing to sign, and its work lands after that one run.
#[test]
fn a_pools_run_that_plans_no_task_lands_after_one_run() {
    support::in_kit(|kit| {
        let f = Fakes::new();
        pooled_as(&f, &pooled_requiring_none(), &["a"]);
        records_signing_nothing(&f, &kit, "planned-none", HandedOver::Report);
        f.world.be_host("a");
        pool_lead(&f).step("main").unwrap();
        assert_eq!(first_state(&f), sluice_core::records::State::Landed);
        assert_eq!(f.world.launches().len(), 1, "one job");
    });
}

/// satisfies: `a-pools-job-start-is-its-claim-and-a-lost-job-lapses`,
/// `a-launched-run-runs-in-one-job-and-is-signed-in-another`,
/// `a-head-and-a-candidate-are-fetchable-by-every-host-that-can-act-on-them`:
/// the run job, the sign job and its record each run on a pool's machine
/// whose checkout holds nothing of the remote yet, as a GitHub runner's
/// does; each asks every remote first, finds the run of `main` that its
/// claim holds, and the run is ended and closed under it.
#[test]
fn a_pools_jobs_find_the_run_of_main_their_claim_holds_on_a_machine_that_holds_nothing() {
    support::in_kit(|kit| {
        use sluice_core::records::{CheckOutcome, RunState};
        let f = Fakes::new();
        let claim = pooled(&f, &["a"]);
        let out = support::folder(&kit, "job-holds-nothing");
        f.world.holds_nothing_yet("runner");
        let ran = job_run(&f, &claim, out.as_path());
        let report: sluice_seams::RunReport =
            serde_json::from_slice(&std::fs::read(ran.join("report.json")).unwrap()).unwrap();
        assert_eq!(report.tasks.len(), 1);
        assert_eq!(report.tasks[0].task, "a:test");

        // The sign job's machine is another, holding nothing either.
        f.world.holds_nothing_yet("runner");
        let bundle = out.as_path().join("bundle.json");
        std::fs::write(&bundle, job_sign(&f, &claim, &ran, out.as_path())).unwrap();
        f.world.holds_nothing_yet("runner");
        let (code, said) = job_record(&f, &claim, Some(&bundle));
        assert_eq!(code, 0, "{said}");
        assert!(said.contains(&format!("ended {claim}'s run")), "{said}");
        let run = pooled_runs(&f)[0].clone();
        assert_eq!(run.state, RunState::Closed);
        assert_eq!(
            run.ended.expect("ended").outcomes.get("a:test"),
            Some(&CheckOutcome::Passed)
        );
    });
}

/// satisfies: `a-launched-run-runs-in-one-job-and-is-signed-in-another`,
/// `a-check-the-run-did-not-judge-has-no-outcome`: on a branch whose gate
/// is a tag, a check of the run job's report that `sluice job sign` left
/// out is left without a result when the run ends, and its follow-up holds
/// it, never read as passed under the tag.
#[test]
fn job_record_leaves_a_key_the_tree_does_not_bear_out_without_a_result() {
    support::in_kit(|kit| {
        use sluice_core::records::{CandidateState, CheckOutcome, RunState};
        let f = Fakes::new();
        let claim = pooled(&f, &["a", "b"]);
        let out = support::folder(&kit, "job-record-left-out");
        let ran = job_run(&f, &claim, out.as_path());
        // b:test's key is one the combination's tree does not bear out.
        f.world.forges("b:test");
        let bundle = out.as_path().join("bundle.json");
        std::fs::write(&bundle, job_sign(&f, &claim, &ran, out.as_path())).unwrap();
        let (code, said) = sluice(
            &f,
            &[
                "job",
                "record",
                "--claim",
                &claim,
                "--branch",
                "main",
                "--bundle",
                bundle.to_str().unwrap(),
                "--from",
                ran.to_str().unwrap(),
            ],
        );
        assert_eq!(code, 0, "{said}");
        assert!(said.contains("left without a result: b:test"), "{said}");
        let run = pooled_runs(&f)[0].clone();
        assert_eq!(run.state, RunState::Closed);
        let ended = run.ended.expect("ended");
        assert_eq!(ended.outcomes.get("a:test"), Some(&CheckOutcome::Passed));
        assert_eq!(
            ended.outcomes.get("b:test"),
            Some(&CheckOutcome::None {
                why: "b:test: the manifest under its key does not hash to it".into()
            }),
            "{ended:?}"
        );

        // The lead reads the run undecided: its follow-up holds b:test alone,
        // and the combination is not passed.
        f.world.be_host("a");
        pool_lead(&f).step("main").unwrap();
        let runs = pooled_runs(&f);
        let follow = runs
            .iter()
            .find(|r| r.follows == Some(0))
            .expect("a follow-up of the run");
        assert_eq!(follow.checks, ["b:test".to_string()]);
        let snap = f.sluice().seams().state.read("main").unwrap();
        let doc = sluice_core::line::Line::load("main", snap).unwrap().doc;
        assert_ne!(doc.candidates[0].state, CandidateState::Passed);
    });
}

/// satisfies: `a-run-whose-executor-stopped-has-no-outcome@3f5937285e61`,
/// `a-run-is-taken-only-by-its-system-and-a-listed-key@56bd1a310bb0`: a
/// pool's run whose report names a task the run was not given ends with no
/// outcome for it, whether the run was given its check by name or by a tag,
/// whose tasks are read from the combination's tree. Its follow-up holds
/// the check it was given alone (weir's #138 on 2026-12-22, whose
/// linux-arm64 follow-ups held linux-x64's archive).
#[test]
fn a_pools_follow_up_holds_only_the_checks_its_run_was_given() {
    support::in_kit(|kit| {
        use sluice_core::records::CheckOutcome;
        for (n, require) in ["a:test", "#gate"].into_iter().enumerate() {
            let f = Fakes::new();
            f.world.tagged_task("a:dist-x86_64-linux", "a/", "dist");
            f.world.reports_too("a:dist-x86_64-linux");
            let policy = POOLED.replace("\"#gate\"", &format!("\"{require}\""));
            let claim = pooled_as(&f, &policy, &["a"]);
            let out = support::folder(&kit, &format!("job-record-beyond-{n}"));
            let ran = job_run(&f, &claim, out.as_path());
            let report: sluice_seams::RunReport =
                serde_json::from_slice(&std::fs::read(ran.join("report.json")).unwrap()).unwrap();
            assert_eq!(report.tasks.len(), 2, "the report names both");
            // The combination's tree bears out neither key, so the sign job
            // signs nothing.
            f.world.forges("a:test");
            f.world.forges("a:dist-x86_64-linux");
            let (code, said) = sluice(
                &f,
                &[
                    "job",
                    "record",
                    "--claim",
                    &claim,
                    "--branch",
                    "main",
                    "--from",
                    ran.to_str().unwrap(),
                ],
            );
            assert_eq!(code, 0, "{said}");
            let ended = pooled_runs(&f)[0].ended.clone().expect("ended");
            assert!(
                matches!(ended.outcomes["a:test"], CheckOutcome::None { .. }),
                "{ended:?}"
            );
            assert!(
                !ended.outcomes.contains_key("a:dist-x86_64-linux"),
                "{require}: {ended:?}"
            );

            f.world.be_host("a");
            pool_lead(&f).step("main").unwrap();
            let runs = pooled_runs(&f);
            let follow = runs
                .iter()
                .find(|r| r.follows == Some(0))
                .expect("a follow-up of the run");
            assert!(follow.checks.contains(&"a:test".to_string()));
            assert!(
                follow.checks.iter().all(|c| c == "a:test" || c == require),
                "{require}: {:?}",
                follow.checks
            );
        }
    });
}

/// satisfies: `a-task-that-failed-a-check-fails-it-under-its-own-key`: a
/// task that a pool's run reports as having failed a check it was given
/// stays in the run's outcomes, whether the check was given by name or by a
/// tag, so the submission is told what failed.
#[test]
fn a_pools_run_keeps_the_fail_of_a_task_its_check_depends_on() {
    support::in_kit(|kit| {
        use sluice_core::records::CheckOutcome;
        for (n, require) in ["a:test", "#gate"].into_iter().enumerate() {
            let f = Fakes::new();
            f.world.untagged_task("a:install", "a/");
            f.tests.depends_on("a:test", "a:install");
            f.world.fails_when("a:install", |_| true);
            let policy = POOLED.replace("\"#gate\"", &format!("\"{require}\""));
            let claim = pooled_as(&f, &policy, &["a"]);
            let out = support::folder(&kit, &format!("job-record-failed-by-{n}"));
            let ran = job_run(&f, &claim, out.as_path());
            let bundle = out.as_path().join("bundle.json");
            std::fs::write(&bundle, job_sign(&f, &claim, &ran, out.as_path())).unwrap();
            let (code, said) = sluice(
                &f,
                &[
                    "job",
                    "record",
                    "--claim",
                    &claim,
                    "--branch",
                    "main",
                    "--bundle",
                    bundle.to_str().unwrap(),
                    "--from",
                    ran.to_str().unwrap(),
                ],
            );
            assert_eq!(code, 0, "{said}");
            let ended = pooled_runs(&f)[0].ended.clone().expect("ended");
            assert_eq!(
                ended.outcomes.get("a:install"),
                Some(&CheckOutcome::Failed),
                "{require}: {ended:?}"
            );
        }
    });
}

/// A working copy holding `policy` as its policy, for `sluice init`: a
/// folder of the kit's of its own.
fn copy_with(kit: &weir_resident::kit::Kit, policy: &str) -> std::path::PathBuf {
    let name = (0..)
        .map(|n| format!("init-actions-{n}"))
        .find(|name| !kit.state().join(name).exists())
        .unwrap();
    let dir = support::folder(kit, &name);
    std::fs::create_dir_all(dir.as_path().join(".config")).unwrap();
    std::fs::write(dir.as_path().join(POLICY_PATH), policy).unwrap();
    dir
}

/// `sluice init actions` in `dir`, `--force` where asked.
fn init_actions(f: &Fakes, dir: &std::path::Path, force: bool) -> (i32, String) {
    let mut args = vec!["init", "actions", "--worktree", dir.to_str().unwrap()];
    if force {
        args.push("--force");
    }
    sluice(f, &args)
}

const INIT_POLICY: &str = "[tests]\nrunner = \"moon\"\n\n# The queue's gate.\n\
    [branches.main]\nrequire = [\"#gate\"]\nremote = \"origin\"\n";

/// `sluice init actions` sets the pool up: it writes both workflows and
/// the policy's pool and signer, both named `github`, says what to set on
/// GitHub, the app's permission to run workflows and no environment or key
/// of the app's, and run again changes nothing. Where the repository's
/// root holds `.prototools`, the pool names `setup = "proto"`
/// (`a-pool-names-the-setup-of-its-machines`).
#[test]
fn init_actions_writes_both_workflows_and_the_pool() {
    support::in_kit(|kit| {
        use sluice::profiles::github::workflows;
        let f = setup();
        let dir = copy_with(&kit, INIT_POLICY);
        let (code, said) = init_actions(&f, dir.as_path(), false);
        assert_eq!(code, 0, "{said}");
        let read = |name: &str| {
            std::fs::read_to_string(dir.as_path().join(".github/workflows").join(name)).unwrap()
        };
        let runners = std::collections::BTreeMap::from([(
            "linux-x64".to_string(),
            "ubuntu-24.04".to_string(),
        )]);
        assert_eq!(read("sluice.yml"), workflows::sluice());
        assert_eq!(read("sluice-pr.yml"), workflows::sluice_pr(&runners));
        let policy = std::fs::read_to_string(dir.as_path().join(POLICY_PATH)).unwrap();
        assert!(
            policy.starts_with(INIT_POLICY),
            "the file's own lines untouched: {policy}"
        );
        let p = sluice_core::policy::Policy::parse(&policy).expect("the policy parses");
        assert_eq!(p.pools.len(), 1);
        assert_eq!(p.pools[0].name, "github");
        assert_eq!(p.pools[0].signer, "github");
        assert_eq!(p.pools[0].runners, runners);
        assert!(p.signers.contains_key("github"));
        assert!(said.contains("Actions, read and write"), "{said}");
        assert!(said.contains("trust` names github"), "{said}");
        for named in [
            "environment",
            "SLUICE_APP_KEY",
            "SLUICE_APP_ID",
            "private key",
        ] {
            assert!(!said.contains(named), "{named}: {said}");
        }

        assert!(said.contains("[systems], naming linux-x64,"), "{said}");

        // Again: nothing changes.
        let (code, said) = init_actions(&f, dir.as_path(), false);
        assert_eq!(code, 0, "{said}");
        assert!(said.contains("sluice.yml: as sluice writes it"), "{said}");
        assert!(said.contains("names its pool on GitHub already"), "{said}");
        assert_eq!(
            std::fs::read_to_string(dir.as_path().join(POLICY_PATH)).unwrap(),
            policy
        );

        // A policy naming linux-x64 and macos-arm64, and a system GitHub hosts
        // no runner for, in a repository whose root holds `.prototools`: a
        // runner for each it hosts, the other named, the signer's workflow
        // on main, where it runs from, and the pool's setup proto.
        let systems = format!(
            "{INIT_POLICY}\n[systems]\nlinux-x64 = {{ os = \"linux\", arch = \"x86_64\" }}\n\
             macos-arm64 = {{ os = \"macos\", arch = \"aarch64\" }}\n\
             riscv = {{ os = \"linux\", arch = \"riscv64\" }}\n"
        );
        let dir = copy_with(&kit, &systems);
        std::fs::write(dir.as_path().join(".prototools"), "moon = \"1.41.0\"\n").unwrap();
        let (code, said) = init_actions(&f, dir.as_path(), false);
        assert_eq!(code, 0, "{said}");
        let policy = std::fs::read_to_string(dir.as_path().join(POLICY_PATH)).unwrap();
        assert!(policy.starts_with(&systems), "{policy}");
        assert_eq!(policy.matches("[systems]").count(), 1, "{policy}");
        assert!(
            policy.contains(
                "[signers.github]\ngithub = { workflow = \".github/workflows/sluice.yml\", ref = \
                 \"refs/heads/main\" }\n"
            ),
            "{policy}"
        );
        let p = sluice_core::policy::Policy::parse(&policy).expect("the policy parses");
        assert_eq!(p.pools[0].name, "github");
        assert_eq!(
            p.pools[0].runners,
            std::collections::BTreeMap::from([
                ("linux-x64".to_string(), "ubuntu-24.04".to_string()),
                ("macos-arm64".to_string(), "macos-15".to_string()),
            ])
        );
        let setup: Vec<&str> = p.pools[0].setup.iter().map(|s| s.name).collect();
        assert_eq!(setup, ["proto"]);
        assert!(
            said.contains("[pools.github] names setup = \"proto\""),
            "{said}"
        );
        assert!(
            said.contains("GitHub hosts no runner for riscv (linux riscv64)"),
            "{said}"
        );
        assert!(!said.contains("[systems], naming"), "{said}");

        // A policy naming `[signers.github]` and no pool on GitHub, or a
        // `[pools.github]` of another kind, is refused, and nothing written.
        for (named, why) in [
            (
                "\n[signers.github]\ngithub = { workflow = \".github/workflows/sluice.yml\", \
                 ref = \"refs/heads/main\" }\n",
                "names [signers.github] and no pool on GitHub",
            ),
            (
                "\n[pools.github]\ncodebuild = { project = \"sluice-run\" }\nsigner = \"aws\"\n",
                "names [pools.github], which is no pool on GitHub",
            ),
        ] {
            let policy = format!("{INIT_POLICY}{named}");
            let dir = copy_with(&kit, &policy);
            let said = sluice_err(
                &f,
                &[
                    "init",
                    "actions",
                    "--worktree",
                    dir.as_path().to_str().unwrap(),
                ],
            );
            assert!(said.contains(why), "{why}: {said}");
            assert!(!dir.as_path().join(".github").exists(), "{said}");
            assert_eq!(
                std::fs::read_to_string(dir.as_path().join(POLICY_PATH)).unwrap(),
                policy
            );
        }
    });
}

/// Where the repository's root holds no `.prototools`, the pool `sluice
/// init actions` appends names no setup, so its checks run in the job's
/// own environment (`a-pool-names-the-setup-of-its-machines`).
#[test]
fn init_actions_names_no_setup_where_nothing_is_pinned() {
    support::in_kit(|kit| {
        let f = setup();
        let dir = copy_with(&kit, INIT_POLICY);
        assert!(!dir.as_path().join(".prototools").exists());
        let (code, said) = init_actions(&f, dir.as_path(), false);
        assert_eq!(code, 0, "{said}");
        let policy = std::fs::read_to_string(dir.as_path().join(POLICY_PATH)).unwrap();
        assert!(!policy.contains("setup"), "{policy}");
        let p = sluice_core::policy::Policy::parse(&policy).expect("the policy parses");
        assert_eq!(p.pools[0].name, "github");
        assert!(p.pools[0].setup.is_empty(), "{policy}");
        assert!(!said.contains("setup"), "{said}");
    });
}

/// `sluice init actions` from a sluice whose package names no version
/// writes both workflows and the pool, as a sluice of a version writes
/// them, since they name sluice's action and no release of sluice's
/// (`sluice-runs-in-a-workflow-by-its-own-action`).
#[test]
fn init_actions_writes_from_a_sluice_of_no_version() {
    support::in_kit(|kit| {
        use sluice::profiles::github::workflows;
        let f = setup();
        let dir = copy_with(&kit, INIT_POLICY);
        let (code, said) = as_sluice_of(None, || init_actions(&f, dir.as_path(), false));
        assert_eq!(code, 0, "{said}");
        assert!(!said.contains("needs a sluice installed"), "{said}");
        let runners = std::collections::BTreeMap::from([(
            "linux-x64".to_string(),
            "ubuntu-24.04".to_string(),
        )]);
        for (name, wants) in [
            ("sluice.yml", workflows::sluice()),
            ("sluice-pr.yml", workflows::sluice_pr(&runners)),
        ] {
            let written =
                std::fs::read_to_string(dir.as_path().join(".github/workflows").join(name))
                    .unwrap();
            assert_eq!(written, wants, "{name}");
            assert!(
                written.contains("uses: boomdrivedev/sluice-action@v1"),
                "{written}"
            );
        }
        let policy = std::fs::read_to_string(dir.as_path().join(POLICY_PATH)).unwrap();
        assert!(policy.contains("\n[pools.github]\n"), "{policy}");
    });
}

/// A workflow that differs is left unless forced.
#[test]
fn init_actions_leaves_a_differing_workflow_unless_forced() {
    support::in_kit(|kit| {
        use sluice::profiles::github::workflows;
        let f = setup();
        let dir = copy_with(&kit, INIT_POLICY);
        let at = dir.as_path().join(".github/workflows");
        std::fs::create_dir_all(&at).unwrap();
        let edited = workflows::sluice().replace("name: sluice\n", "name: ours\n");
        std::fs::write(at.join("sluice.yml"), &edited).unwrap();
        let line = edited.lines().position(|l| l == "name: ours").unwrap() + 1;
        let (code, said) = init_actions(&f, dir.as_path(), false);
        assert_eq!(code, FAILED, "{said}");
        assert!(
            said.contains(&format!("sluice.yml: left as it is; line {line} holds \"name: ours\", where sluice writes \"name: sluice\"; --force writes it")),
            "{said}"
        );
        assert_eq!(
            std::fs::read_to_string(at.join("sluice.yml")).unwrap(),
            edited
        );
        assert!(at.join("sluice-pr.yml").exists(), "the other is written");

        let (code, said) = init_actions(&f, dir.as_path(), true);
        assert_eq!(code, 0, "{said}");
        assert_eq!(
            std::fs::read_to_string(at.join("sluice.yml")).unwrap(),
            workflows::sluice()
        );
    });
}

/// `sluice.yml` as this sluice writes it, with `lines` between its
/// `checks` job's `# sluice:` lines.
fn with_own_steps(lines: &str) -> String {
    use sluice::profiles::github::workflows;
    let open = format!("      {}\n", workflows::ROOM_OPEN);
    workflows::sluice().replacen(&open, &format!("{open}{lines}"), 1)
}

/// Two steps of the repository's, after the checks, in their checkout.
const OWN_STEPS: &str = "      - name: Push what the checks built\n\
    \x20       working-directory: ${{ env.SLUICE_CHECKOUT }}\n\
    \x20       run: ./push \"$STORE\"\n\
    \x20       env:\n\
    \x20         STORE: ${{ secrets.STORE_KEY }}\n\
    \x20     - run: echo pushed\n";

/// `sluice.yml` and `sluice-pr.yml` as an earlier sluice wrote them, for
/// `linux-x64` on `ubuntu-24.04`: each with a run job named `run` that
/// installs Nix and sluice, and `sluice.yml` with `sign` and `sign-head`.
const EARLIER_SLUICE: &str = include_str!("profiles/github/earlier-sluice.yml");
const EARLIER_SLUICE_PR: &str = include_str!("profiles/github/earlier-sluice-pr.yml");

/// A workflow as sluice writes it but for steps between its `checks` job's
/// `# sluice:` lines is said so and left. The workflows an earlier sluice
/// wrote, each with a run job named `run` holding the same steps,
/// `sluice.yml`'s with `packages: write`, are left unless forced; forced,
/// each is written as this sluice writes it, with those steps carried into
/// its `checks` job's room and `sluice.yml`'s `checks` job keeping
/// `packages: write`.
#[test]
fn init_actions_keeps_the_repositorys_own_steps() {
    support::in_kit(|kit| {
        use sluice::profiles::github::workflows;
        let f = setup();
        let dir = copy_with(&kit, INIT_POLICY);
        let (code, said) = init_actions(&f, dir.as_path(), false);
        assert_eq!(code, 0, "{said}");
        let at = dir.as_path().join(".github/workflows/sluice.yml");
        let pr_at = dir.as_path().join(".github/workflows/sluice-pr.yml");
        let ours = with_own_steps(OWN_STEPS);
        std::fs::write(&at, &ours).unwrap();
        let (code, said) = init_actions(&f, dir.as_path(), false);
        assert_eq!(code, 0, "{said}");
        assert!(
            said.contains("sluice.yml: as sluice writes it, with the repository's own steps"),
            "{said}"
        );
        assert_eq!(std::fs::read_to_string(&at).unwrap(), ours, "left");

        let open = format!("      {}\n", workflows::ROOM_OPEN);
        let with_steps = |w: &str| {
            assert_eq!(w.matches(&open).count(), 1, "{w}");
            w.replacen(&open, &format!("{open}{OWN_STEPS}"), 1)
        };
        let run = "  run:\n    if: github.event_name == 'workflow_dispatch'\n    \
                   runs-on: ${{ inputs.runner }}\n    permissions:\n      contents: read\n";
        assert_eq!(EARLIER_SLUICE.matches(run).count(), 1, "{EARLIER_SLUICE}");
        let earlier =
            with_steps(EARLIER_SLUICE).replacen(run, &format!("{run}      packages: write\n"), 1);
        let earlier_pr = with_steps(EARLIER_SLUICE_PR);
        for w in [&earlier, &earlier_pr] {
            assert!(w.contains("\n  run:\n"), "{w}");
            assert!(w.contains("cachix/install-nix-action@"), "{w}");
            assert!(w.contains("- name: Install sluice\n"), "{w}");
        }
        std::fs::write(&at, &earlier).unwrap();
        std::fs::write(&pr_at, &earlier_pr).unwrap();
        let (code, said) = init_actions(&f, dir.as_path(), false);
        assert_eq!(code, FAILED, "{said}");
        for name in ["sluice.yml", "sluice-pr.yml"] {
            assert!(
                said.contains(&format!("{name}: left as it is; line 1 holds")),
                "{said}"
            );
        }
        assert_eq!(std::fs::read_to_string(&at).unwrap(), earlier, "left");
        assert_eq!(std::fs::read_to_string(&pr_at).unwrap(), earlier_pr, "left");

        let (code, said) = init_actions(&f, dir.as_path(), true);
        assert_eq!(code, 0, "{said}");
        assert!(
            said.contains(
                "sluice.yml: written, with the repository's own steps and the run job's \
                 packages: write"
            ),
            "{said}"
        );
        assert!(
            said.contains("sluice-pr.yml: written, with the repository's own steps\n"),
            "{said}"
        );
        assert!(!said.contains("are not carried"), "{said}");
        let checks = "  checks:\n    if: github.event_name == 'workflow_dispatch'\n    \
                      runs-on: ${{ inputs.runner }}\n    permissions:\n      contents: read\n";
        assert_eq!(ours.matches(checks).count(), 1, "{ours}");
        assert_eq!(
            std::fs::read_to_string(&at).unwrap(),
            ours.replacen(checks, &format!("{checks}      packages: write\n"), 1)
        );
        let runners = std::collections::BTreeMap::from([(
            "linux-x64".to_string(),
            "ubuntu-24.04".to_string(),
        )]);
        assert_eq!(
            std::fs::read_to_string(&pr_at).unwrap(),
            with_steps(&workflows::sluice_pr(&runners))
        );
    });
}

/// satisfies: `a-launched-run-runs-in-one-job-and-is-signed-in-another`: a
/// line between the `checks` job's `# sluice:` lines that gives the job an
/// environment, a key of the job, leaves the workflow as it is, named,
/// exit 1, `--force` or not, and so does that line in the run job an
/// earlier sluice named `run`.
#[test]
fn init_actions_refuses_own_steps_that_leave_the_run_job() {
    support::in_kit(|kit| {
        let f = setup();
        let dir = copy_with(&kit, INIT_POLICY);
        let (code, said) = init_actions(&f, dir.as_path(), false);
        assert_eq!(code, 0, "{said}");
        let at = dir.as_path().join(".github/workflows/sluice.yml");
        let leaving = with_own_steps(&format!("{OWN_STEPS}    environment: sluice\n"));
        let line = leaving
            .lines()
            .position(|l| l == "    environment: sluice")
            .unwrap()
            + 1;
        std::fs::write(&at, &leaving).unwrap();
        for force in [false, true] {
            let (code, said) = init_actions(&f, dir.as_path(), force);
            assert_eq!(code, FAILED, "{said}");
            assert!(
                said.contains(&format!(
                    "sluice.yml: left as it is; line {line}, \"environment: sluice\" leaves the run job's steps"
                )),
                "{said}"
            );
            assert_eq!(std::fs::read_to_string(&at).unwrap(), leaving, "left");
        }
        // An earlier sluice's, its run job named `run`, forced: left all
        // the same, naming its own line.
        let open = format!("      {}\n", sluice::profiles::github::workflows::ROOM_OPEN);
        let earlier = EARLIER_SLUICE.replacen(
            &open,
            &format!("{open}{OWN_STEPS}    environment: sluice\n"),
            1,
        );
        let line = earlier
            .lines()
            .position(|l| l == "    environment: sluice")
            .unwrap()
            + 1;
        std::fs::write(&at, &earlier).unwrap();
        let (code, said) = init_actions(&f, dir.as_path(), true);
        assert_eq!(code, FAILED, "{said}");
        assert!(
            said.contains(&format!(
                "sluice.yml: left as it is; line {line}, \"environment: sluice\" leaves"
            )),
            "{said}"
        );
        assert_eq!(std::fs::read_to_string(&at).unwrap(), earlier, "left");
    });
}

/// satisfies: `a-launched-run-runs-in-one-job-and-is-signed-in-another`:
/// `packages: write` after `contents: read` in the `checks` job, its token
/// writing the repository's packages, reads as sluice writes it and
/// `--force` keeps it, over an earlier sluice's run job too; in the sign
/// job, or `id-token: write` in its place, the workflow differs.
#[test]
fn init_actions_takes_the_run_jobs_packages_write_alone() {
    support::in_kit(|kit| {
        let f = setup();
        let dir = copy_with(&kit, INIT_POLICY);
        let (code, said) = init_actions(&f, dir.as_path(), false);
        assert_eq!(code, 0, "{said}");
        let at = dir.as_path().join(".github/workflows/sluice.yml");
        let written = std::fs::read_to_string(&at).unwrap();
        let checks = "  checks:\n    if: github.event_name == 'workflow_dispatch'\n    \
                      runs-on: ${{ inputs.runner }}\n    permissions:\n      contents: read\n";
        assert_eq!(written.matches(checks).count(), 1, "{written}");
        let packages = written.replacen(checks, &format!("{checks}      packages: write\n"), 1);
        std::fs::write(&at, &packages).unwrap();
        let (code, said) = init_actions(&f, dir.as_path(), false);
        assert_eq!(code, 0, "{said}");
        assert!(
            said.contains("sluice.yml: as sluice writes it, with the run job's packages: write"),
            "{said}"
        );
        // Forced, the line is kept, and over an earlier sluice's run job,
        // carried into `checks`.
        let (code, said) = init_actions(&f, dir.as_path(), true);
        assert_eq!(code, 0, "{said}");
        assert_eq!(std::fs::read_to_string(&at).unwrap(), packages);
        let run = "  run:\n    if: github.event_name == 'workflow_dispatch'\n    \
                   runs-on: ${{ inputs.runner }}\n    permissions:\n      contents: read\n";
        let earlier = EARLIER_SLUICE.replacen(run, &format!("{run}      packages: write\n"), 1);
        assert_ne!(earlier, EARLIER_SLUICE);
        std::fs::write(&at, &earlier).unwrap();
        let (code, said) = init_actions(&f, dir.as_path(), true);
        assert_eq!(code, 0, "{said}");
        assert_eq!(std::fs::read_to_string(&at).unwrap(), packages);

        // `id-token: write` there instead differs.
        let identity = written.replacen(checks, &format!("{checks}      id-token: write\n"), 1);
        std::fs::write(&at, &identity).unwrap();
        let (code, said) = init_actions(&f, dir.as_path(), false);
        assert_eq!(code, FAILED, "{said}");
        assert!(said.contains("holds \"id-token: write\""), "{said}");
        // In the sign job, `packages: write` differs too.
        let sign = "    runs-on: ubuntu-latest\n    permissions:\n      contents: read\n";
        assert_eq!(written.matches(sign).count(), 1, "the sign job");
        let signs = written.replacen(sign, &format!("{sign}      packages: write\n"), 1);
        std::fs::write(&at, &signs).unwrap();
        let (code, said) = init_actions(&f, dir.as_path(), false);
        assert_eq!(code, FAILED, "{said}");
        assert!(said.contains("holds \"packages: write\""), "{said}");
    });
}

/// A working copy holding `policy`, its origin `acme/widgets` on GitHub,
/// for `sluice init codebuild`: its repository written as the files gix
/// reads a remote's address from, with no git started.
fn codebuild_copy(kit: &weir_resident::kit::Kit, policy: &str) -> std::path::PathBuf {
    let dir = copy_with(kit, policy);
    let git = dir.as_path().join(".git");
    for sub in ["objects", "refs/heads", "refs/tags"] {
        std::fs::create_dir_all(git.join(sub)).unwrap();
    }
    std::fs::write(git.join("HEAD"), "ref: refs/heads/main\n").unwrap();
    std::fs::write(
        git.join("config"),
        "[core]\n\trepositoryformatversion = 0\n\tbare = false\n\
         [remote \"origin\"]\n\turl = https://github.com/acme/widgets.git\n\
         \tfetch = +refs/heads/*:refs/remotes/origin/*\n",
    )
    .unwrap();
    dir
}

/// `sluice init codebuild` in `dir`, with `more` after it.
fn init_codebuild(f: &Fakes, dir: &std::path::Path, more: &[&str]) -> (i32, String) {
    let mut args = vec!["init", "codebuild", "--worktree", dir.to_str().unwrap()];
    args.extend(more);
    sluice(f, &args)
}

/// A repository with no pool gets the template for the systems given, one
/// fleet and one run project each, naming the release that writes it and
/// the repository its builds clone; how to deploy it, the secret to fill
/// and `sluice init codebuild --stack` said; with no systems given, each
/// `[systems]` names that CodeBuild runs on Linux, the others said.
#[test]
fn init_codebuild_writes_the_stack() {
    support::in_kit(|kit| {
        use sluice::profiles::codebuild::template::{self, System};
        let f = setup();
        let dir = codebuild_copy(&kit, INIT_POLICY);
        let (code, said) = init_codebuild(&f, dir.as_path(), &["--systems", "linux-x64"]);
        assert_eq!(code, 0, "{said}");
        let written =
            std::fs::read_to_string(dir.as_path().join(".config/sluice-codebuild.yml")).unwrap();
        let x64 = System::linux("linux-x64", "linux", "x86_64").unwrap();
        assert_eq!(
            written,
            template::render(&fakes(), "acme/widgets", std::slice::from_ref(&x64))
        );
        assert_eq!(written.matches("Type: AWS::CodeBuild::Fleet").count(), 1);
        assert!(written.contains("RunLinuxX64:") && !written.contains("RunLinuxArm64:"));
        assert!(
            said.contains("written, a fleet and a run project for linux-x64"),
            "{said}"
        );
        assert!(
            said.contains("aws cloudformation deploy --template-file .config/sluice-codebuild.yml"),
            "{said}"
        );
        assert!(
            said.contains("aws secretsmanager put-secret-value --secret-id sluice-app-key"),
            "{said}"
        );
        assert!(
            said.contains("sluice init codebuild --stack sluice"),
            "{said}"
        );
        assert!(
            said.contains(
                "--parameter-overrides StartPrincipal=<the ARN the hosts that may run the branch's \
                 queue reach AWS as>"
            ),
            "{said}"
        );
        assert!(
            said.contains(
                "name the profile that assumes the stack's start role as [aws] profile on each host \
                 that may run the branch's queue"
            ),
            "{said}"
        );
        assert!(
            !said
                .to_lowercase()
                .split(|c: char| !c.is_alphanumeric())
                .any(|w| ["lead", "leads", "leading", "led"].contains(&w)),
            "{said}"
        );
        assert_eq!(
            std::fs::read_to_string(dir.as_path().join(POLICY_PATH)).unwrap(),
            INIT_POLICY,
            "the policy is the stack's to name"
        );
        let (code, said) = init_codebuild(&f, dir.as_path(), &["--systems", "linux-x64"]);
        assert_eq!(code, 0, "{said}");
        assert!(
            said.contains("sluice-codebuild.yml: as sluice writes it"),
            "{said}"
        );

        // The policy's systems: each CodeBuild runs on Linux, and the others
        // named.
        let systems = format!(
            "{INIT_POLICY}\n[systems]\nlinux-x64 = {{ os = \"linux\", arch = \"x86_64\" }}\n\
             linux-arm64 = {{ os = \"linux\", arch = \"aarch64\" }}\n\
             macos-arm64 = {{ os = \"macos\", arch = \"aarch64\" }}\n"
        );
        let dir = codebuild_copy(&kit, &systems);
        let (code, said) = init_codebuild(&f, dir.as_path(), &[]);
        assert_eq!(code, 0, "{said}");
        let written =
            std::fs::read_to_string(dir.as_path().join(".config/sluice-codebuild.yml")).unwrap();
        assert!(written.contains("RunLinuxX64:") && written.contains("RunLinuxArm64:"));
        assert!(
            said.contains("a fleet and a run project for linux-arm64, linux-x64"),
            "{said}"
        );
        assert!(
            said.contains(
                "CodeBuild runs no Linux fleet for macos-arm64 (macos aarch64); it is left out"
            ),
            "{said}"
        );
        let e = sluice_err(
            &f,
            &[
                "init",
                "codebuild",
                "--worktree",
                dir.as_path().to_str().unwrap(),
                "--systems",
                "macos-arm64",
            ],
        );
        assert!(
            e.contains("CodeBuild runs no Linux fleet for macos-arm64"),
            "{e}"
        );
    });
}

/// The stack that `sluice init codebuild` writes downloads the release of
/// the version that the writing sluice's package names, and its
/// description names that sluice
/// (`a-tool-reads-its-version-from-the-package-that-installed-it`).
#[test]
fn init_codebuild_pins_the_version_its_package_names() {
    support::in_kit(|kit| {
        let f = setup();
        let dir = codebuild_copy(&kit, INIT_POLICY);
        let (code, said) = as_sluice_of(Some("9.8.7"), || {
            init_codebuild(&f, dir.as_path(), &["--systems", "linux-x64"])
        });
        assert_eq!(code, 0, "{said}");
        let written =
            std::fs::read_to_string(dir.as_path().join(".config/sluice-codebuild.yml")).unwrap();
        for words in [
            "written by sluice 9.8.7",
            "SLUICE_VERSION: \"9.8.7\"",
            "/releases/download/v$SLUICE_VERSION/",
        ] {
            assert!(written.contains(words), "{words:?} in {written}");
        }
    });
}

/// `sluice init codebuild`, with `--stack` or without, and `sluice pool
/// check` from a sluice whose package names no version write no stack or
/// policy and read no pool, exit 2, and say they need a sluice installed
/// from a release, naming its revision.
#[test]
fn pool_setup_refuses_a_sluice_of_no_version() {
    support::in_kit(|kit| {
        let f = setup();
        let dir = codebuild_copy(&kit, INIT_POLICY);
        let (code, said) = as_sluice_of(None, || {
            init_codebuild(&f, dir.as_path(), &["--systems", "linux-x64"])
        });
        assert_eq!(code, 2, "{said}");
        assert!(said.contains(&needs_a_release("init codebuild")), "{said}");
        assert!(
            !dir.as_path().join(".config/sluice-codebuild.yml").exists(),
            "a stack written"
        );
    });
    support::in_kit(|kit| {
        let aws = support::aws::FakeAws::new();
        aws.with_key("alias/sluice-sign");
        aws.point_here();
        let f = setup();
        let dir = codebuild_copy(&kit, INIT_POLICY);
        let (code, said) = as_sluice_of(None, || {
            init_codebuild(
                &f,
                dir.as_path(),
                &["--stack", "sluice", "--region", "us-east-1"],
            )
        });
        assert_eq!(code, 2, "{said}");
        assert!(
            said.contains(&needs_a_release("init codebuild --stack")),
            "{said}"
        );
        assert!(aws.operations().is_empty(), "{:?}", aws.operations());
        assert_eq!(
            std::fs::read_to_string(dir.as_path().join(POLICY_PATH)).unwrap(),
            INIT_POLICY,
            "the policy written"
        );
    });
    let (aws, key) = fleet_deployed();
    let f = Fakes::new();
    let policy = fleet_policy(&support::aws::public(&key), "");
    f.world.init("main", &[(POLICY_PATH, policy.as_str())]);
    let (code, said) = as_sluice_of(None, || sluice(&f, &["pool", "check", "main"]));
    assert_eq!(code, 2, "{said}");
    assert!(said.contains(&needs_a_release("pool check")), "{said}");
    assert!(aws.operations().is_empty(), "{:?}", aws.operations());
}

/// A template already there: one that differs is left, said how, exit 1,
/// and written with `--force`.
#[test]
fn init_codebuild_leaves_a_differing_template_unless_forced() {
    support::in_kit(|kit| {
        use sluice::profiles::codebuild::template::{self, System};
        let f = setup();
        let dir = codebuild_copy(&kit, INIT_POLICY);
        let x64 = System::linux("linux-x64", "linux", "x86_64").unwrap();
        let wants = template::render(&fakes(), "acme/widgets", std::slice::from_ref(&x64));
        let edited = wants.replace("    Default: 4\n", "    Default: 12\n");
        assert_ne!(edited, wants);
        std::fs::write(dir.as_path().join(".config/sluice-codebuild.yml"), &edited).unwrap();
        let (code, said) = init_codebuild(&f, dir.as_path(), &[]);
        assert_eq!(code, FAILED, "{said}");
        assert!(
            said.contains("sluice-codebuild.yml: left as it is; line ")
                && said.contains(
                    "holds \"Default: 12\", where sluice writes \"Default: 4\"; --force writes it"
                ),
            "{said}"
        );
        assert_eq!(
            std::fs::read_to_string(dir.as_path().join(".config/sluice-codebuild.yml")).unwrap(),
            edited
        );
        let (code, said) = init_codebuild(&f, dir.as_path(), &["--force"]);
        assert_eq!(code, 0, "{said}");
        assert_eq!(
            std::fs::read_to_string(dir.as_path().join(".config/sluice-codebuild.yml")).unwrap(),
            wants
        );
    });
}

/// A template whose linux-x64 run project holds commands of the
/// repository's between its `# sluice:` lines reads as sluice writes it;
/// forced for linux-x64 and linux-arm64, linux-x64's run project holds them
/// and linux-arm64's none; forced for linux-arm64 alone, linux-x64's are
/// said and not carried; and the deploy command names RunPolicies.
#[test]
fn init_codebuild_keeps_the_repositorys_own_commands() {
    support::in_kit(|kit| {
        use sluice::profiles::codebuild::template::{self, System};
        let f = setup();
        let dir = codebuild_copy(&kit, INIT_POLICY);
        let at = dir.as_path().join(".config/sluice-codebuild.yml");
        let (code, said) = init_codebuild(&f, dir.as_path(), &["--systems", "linux-x64"]);
        assert_eq!(code, 0, "{said}");
        assert!(
            said.contains("RunPolicies=<the ARNs of the managed policies your own commands"),
            "{said}"
        );
        let open = format!("                {}\n", template::ROOM_OPEN);
        let own = "                - ./push \"$SLUICE_CHECKOUT\"\n";
        let written = std::fs::read_to_string(&at).unwrap();
        assert_eq!(written.matches(&open).count(), 1, "{written}");
        let ours = written.replacen(&open, &format!("{open}{own}"), 1);
        std::fs::write(&at, &ours).unwrap();
        let (code, said) = init_codebuild(&f, dir.as_path(), &["--systems", "linux-x64"]);
        assert_eq!(code, 0, "{said}");
        assert!(
            said.contains(
                "sluice-codebuild.yml: as sluice writes it, with the repository's own commands"
            ),
            "{said}"
        );
        assert_eq!(std::fs::read_to_string(&at).unwrap(), ours, "left");

        let (code, said) = init_codebuild(
            &f,
            dir.as_path(),
            &["--systems", "linux-x64", "linux-arm64", "--force"],
        );
        assert_eq!(code, 0, "{said}");
        assert!(
            said.contains("written, a fleet and a run project for linux-x64, linux-arm64, with the repository's own commands"),
            "{said}"
        );
        let both = std::fs::read_to_string(&at).unwrap();
        let x64 = System::linux("linux-x64", "linux", "x86_64").unwrap();
        let arm = System::linux("linux-arm64", "linux", "aarch64").unwrap();
        let rendered = template::render(&fakes(), "acme/widgets", &[x64, arm]);
        assert_eq!(both, rendered.replacen(&open, &format!("{open}{own}"), 1));
        let arm_at = both.find("  # system linux-arm64\n").unwrap();
        assert!(
            both[..arm_at].contains(&format!("{open}{own}")),
            "linux-x64's commands in its own room"
        );
        assert!(
            !both[arm_at..].contains(own),
            "linux-arm64's room holds none"
        );

        let (code, said) =
            init_codebuild(&f, dir.as_path(), &["--systems", "linux-arm64", "--force"]);
        assert_eq!(code, 0, "{said}");
        assert!(
            said.contains("the repository's own commands of the run project for linux-x64, which it no longer writes, are not carried"),
            "{said}"
        );
        assert!(!std::fs::read_to_string(&at).unwrap().contains(own));
    });
}

/// A deployed stack: the stack's key read by its alias, and the signer,
/// its ARN and public half, and the pool, its region, sign project and run
/// project, appended to the policy, its own lines untouched; again,
/// nothing changes; a key of another spec refused, with nothing written.
#[test]
fn init_codebuild_from_a_stack_appends_the_pool() {
    support::in_kit(|kit| {
        let aws = support::aws::FakeAws::new();
        let key = aws.with_key("alias/sluice-sign");
        aws.point_here();
        let f = setup();
        let dir = codebuild_copy(&kit, INIT_POLICY);
        let (code, said) = init_codebuild(
            &f,
            dir.as_path(),
            &["--stack", "sluice", "--region", "us-east-1"],
        );
        assert_eq!(code, 0, "{said}");
        assert!(said.contains(support::aws::KEY), "{said}");
        assert!(said.contains("sluice pool check"), "{said}");
        assert!(
            said.contains(
                "a branch's `trust` names codebuild and the signer the hosts that may run its queue \
                 sign as, its `systems` naming theirs where agents run their checks on them, or \
                 `systems = []` where they only run its queue, and the branch's `systems` the \
                 systems its runs need"
            ),
            "{said}"
        );
        assert_eq!(aws.operations(), ["GetPublicKey"]);
        let asked: serde_json::Value = serde_json::from_str(&aws.requests()[0].body).unwrap();
        assert_eq!(asked["KeyId"], "alias/sluice-sign");
        let policy = std::fs::read_to_string(dir.as_path().join(POLICY_PATH)).unwrap();
        assert!(
            policy.starts_with(INIT_POLICY),
            "its own lines untouched: {policy}"
        );
        let p = sluice_core::policy::Policy::parse(&policy).expect("the policy parses");
        let signer = &p.signers["codebuild"];
        assert_eq!(signer.identity.0, "kms");
        let sluice_seams::Setting::Tables(t) = &signer.identity.1 else {
            panic!("{:?}", signer.identity)
        };
        assert_eq!(
            t[0]["key"],
            sluice_seams::Setting::Text(support::aws::KEY.into())
        );
        assert_eq!(
            t[0]["public"],
            sluice_seams::Setting::Text(support::aws::public(&key))
        );
        assert_eq!(p.pools.len(), 1);
        let pool = &p.pools[0];
        assert_eq!(
            (pool.name.as_str(), pool.signer.as_str()),
            ("codebuild", "codebuild")
        );
        assert_eq!(pool.kind.0, "codebuild");
        let sluice_seams::Setting::Tables(t) = &pool.kind.1 else {
            panic!("{:?}", pool.kind)
        };
        assert_eq!(
            t[0]["region"],
            sluice_seams::Setting::Text("us-east-1".into())
        );
        assert_eq!(
            t[0]["sign"],
            sluice_seams::Setting::Text("sluice-sign".into())
        );
        assert_eq!(
            pool.runners,
            std::collections::BTreeMap::from([(
                "linux-x64".to_string(),
                "sluice-run-linux-x64".to_string()
            )])
        );

        let (code, said) = init_codebuild(
            &f,
            dir.as_path(),
            &["--stack", "sluice", "--region", "us-east-1"],
        );
        assert_eq!(code, 0, "{said}");
        assert!(
            said.contains("names [signers.codebuild] and [pools.codebuild] already"),
            "{said}"
        );
        assert_eq!(
            std::fs::read_to_string(dir.as_path().join(POLICY_PATH)).unwrap(),
            policy
        );

        // A key of another spec: refused, the policy as it was.
        aws.held.lock().unwrap().spec = Some("RSA_2048".into());
        let other = codebuild_copy(&kit, INIT_POLICY);
        let e = sluice_err(
            &f,
            &[
                "init",
                "codebuild",
                "--worktree",
                other.as_path().to_str().unwrap(),
                "--stack",
                "sluice",
                "--region",
                "us-east-1",
            ],
        );
        assert!(e.contains("RSA_2048") && e.contains("ECC_NIST_P256"), "{e}");
        assert_eq!(
            std::fs::read_to_string(other.as_path().join(POLICY_PATH)).unwrap(),
            INIT_POLICY
        );
    });
}

/// `main` on `origin` trusting the CodeBuild pool `codebuild`, its key's
/// public half `public`, and `box`, the signer the hosts that may run its
/// queue sign as, which may claim no system, testing as `rules` say.
fn fleet_policy(public: &str, rules: &str) -> String {
    format!(
        "[tests]\nrunner = \"fake\"\n\n[checkout]\n\n\
         [branches.main]\nrequire = [\"#gate\"]\n{rules}timeout = \"45m\"\n\
         trust = [\"box\", \"codebuild\"]\nremote = \"origin\"\nsystems = [\"linux-x64\"]\n\
         \n[signers.box]\nssh = \"box ssh-ed25519 AAAA\"\nsystems = []\n\
         \n[signers.codebuild]\nkms = {{ key = \"{key}\", public = \"{public}\" }}\nsystems = [\"linux-x64\"]\n\
         \n[pools.codebuild]\ncodebuild = {{ region = \"us-east-1\", sign = \"sluice-sign\" }}\nsigner = \"codebuild\"\n\
         runners = {{ linux-x64 = \"sluice-run-linux-x64\" }}\n\
         \n[systems]\nlinux-x64 = {{ os = \"linux\", arch = \"x86_64\" }}\n",
        key = support::aws::KEY
    )
}

/// A fake AWS holding the stack `sluice` for `acme/widgets`, its fleet
/// growing to ten, the tests' host pointed at it.
fn fleet_deployed() -> (support::aws::FakeAws, p256::ecdsa::SigningKey) {
    let aws = support::aws::FakeAws::new();
    let key = aws.with_key("alias/sluice-sign");
    aws.deploy("sluice", "acme/widgets", 10);
    aws.point_here();
    (aws, key)
}

/// A branch that tests one combination at a time: with `batch = true` and
/// `parallel = 3` beside a fleet growing to ten, `sluice pool check` says
/// a branch on a fleet tests side by side, `batch = false` with
/// `parallel = 10`, and exits 0 where every other line passes.
#[test]
fn pool_check_says_a_fleet_tests_side_by_side() {
    let (aws, key) = fleet_deployed();
    let f = Fakes::new();
    let policy = fleet_policy(&support::aws::public(&key), "batch = true\nparallel = 3\n");
    f.world.init("main", &[(POLICY_PATH, policy.as_str())]);
    let (code, said) = sluice(&f, &["pool", "check", "main"]);
    assert_eq!(code, 0, "{said}");
    assert!(!said.contains("failed"), "{said}");
    for line in [
        "ok      main's queue is run by a host signing as box",
        "ok      [pools.codebuild] is reached in us-east-1 as arn:aws:sts::111122223333:assumed-role/sluice-start/host",
        "ok      sluice-run-linux-x64 runs linux-x64 on the reserved-capacity fleet sluice-linux-x64, LINUX_EC2",
        "ok      sluice-run-linux-x64's buildspec is as sluice",
        "ok      sluice-run-linux-x64 may take 90 minutes, longer than the branch's timeout of 45",
        "ok      sluice-sign's buildspec is as sluice",
        "is ECC_NIST_P256, SIGN_VERIFY, and its public half is the one [signers.codebuild] lists",
        "note    a branch on a fleet tests side by side: batch = false, with parallel = 10, the fleets' maximum",
    ] {
        assert!(said.contains(line), "{line}\n{said}");
    }
    let ops = aws.operations();
    for op in [
        "GetCallerIdentity",
        "BatchGetProjects",
        "BatchGetFleets",
        "GetPublicKey",
    ] {
        assert!(ops.iter().any(|o| o == op), "{op}: {ops:?}");
    }

    // Side by side at the fleets' size: nothing to say.
    let f = Fakes::new();
    let policy = fleet_policy(
        &support::aws::public(&key),
        "batch = false\nparallel = 10\n",
    );
    f.world.init("main", &[(POLICY_PATH, policy.as_str())]);
    let (code, said) = sluice(&f, &["pool", "check", "main"]);
    assert_eq!(code, 0, "{said}");
    assert!(!said.contains("note"), "{said}");
}

/// satisfies: `no-host-signs-as-a-key-service-signer`: with `main` trusting
/// the pool's signer alone, `sluice pool check main` says no host can run
/// its queue and exits 1.
#[test]
fn pool_check_names_a_branch_whose_queue_no_host_can_run() {
    let (_aws, key) = fleet_deployed();
    let f = Fakes::new();
    let policy = fleet_policy(
        &support::aws::public(&key),
        "batch = false\nparallel = 10\n",
    )
    .replace(
        "trust = [\"box\", \"codebuild\"]",
        "trust = [\"codebuild\"]",
    );
    f.world.init("main", &[(POLICY_PATH, policy.as_str())]);
    let (code, said) = sluice(&f, &["pool", "check", "main"]);
    assert_eq!(code, FAILED, "{said}");
    assert!(
        said.contains(
            "failed  main's trust names no signer a host signs as, so no host can run its queue \
             and it forms nothing: trust the signer the hosts that run its queue sign as beside \
             the pool's, naming their system where agents run their checks on them, or with \
             systems = [] where they only run its queue"
        ),
        "{said}"
    );
    assert_eq!(said.matches("failed").count(), 1, "{said}");
}

/// A key the policy does not list: the key KMS answers differs from the
/// half `[signers.codebuild]` lists, and `sluice pool check` names the key
/// and exits 1.
#[test]
fn pool_check_names_a_key_the_policy_does_not_list() {
    let (_aws, _key) = fleet_deployed();
    let another = p256::ecdsa::SigningKey::random(&mut rand_core::OsRng);
    let f = Fakes::new();
    let policy = fleet_policy(
        &support::aws::public(&another),
        "batch = false\nparallel = 10\n",
    );
    f.world.init("main", &[(POLICY_PATH, policy.as_str())]);
    let (code, said) = sluice(&f, &["pool", "check", "main"]);
    assert_eq!(code, FAILED, "{said}");
    assert!(
        said.contains(&format!(
            "failed  the key {}'s public half is not the one [signers.codebuild] lists",
            support::aws::KEY
        )),
        "{said}"
    );
    assert_eq!(said.matches("failed").count(), 1, "{said}");
}

/// The deployed run project's buildspec with `lines` between its
/// `# sluice:` lines.
fn run_buildspec_with(aws: &support::aws::FakeAws, lines: &str) {
    use sluice::profiles::codebuild::template;
    let mut held = aws.held.lock().unwrap();
    let project = held
        .projects
        .iter_mut()
        .find(|p| p["name"] == "sluice-run-linux-x64")
        .unwrap();
    let had = project["source"]["buildspec"].as_str().unwrap().to_string();
    let open = format!("      {}\n", template::ROOM_OPEN);
    assert_eq!(had.matches(&open).count(), 1, "{had}");
    project["source"]["buildspec"] =
        serde_json::Value::String(had.replacen(&open, &format!("{open}{lines}"), 1));
}

/// A run project's buildspec as sluice writes it but for a command of the
/// repository's between its `# sluice:` lines passes, said so.
#[test]
fn pool_check_reads_a_buildspec_with_the_repositorys_own_commands() {
    let (aws, key) = fleet_deployed();
    run_buildspec_with(&aws, "      - ./push \"$SLUICE_CHECKOUT\"\n");
    let f = Fakes::new();
    let policy = fleet_policy(
        &support::aws::public(&key),
        "batch = false\nparallel = 10\n",
    );
    f.world.init("main", &[(POLICY_PATH, policy.as_str())]);
    let (code, said) = sluice(&f, &["pool", "check", "main"]);
    assert_eq!(code, 0, "{said}");
    assert!(
        said.contains(&format!(
            "ok      sluice-run-linux-x64's buildspec is as sluice {} writes it, cloning acme/widgets, with the repository's own commands",
            fakes()
        )),
        "{said}"
    );
    assert!(!said.contains("failed"), "{said}");
}

/// A line between a run project's `# sluice:` lines at the buildspec's top
/// level, outside its commands, fails, naming the run project and the line.
#[test]
fn pool_check_names_own_commands_that_leave_the_buildspec() {
    let (aws, key) = fleet_deployed();
    run_buildspec_with(&aws, "      - ./push\nartifacts:\n");
    let line = aws.held.lock().unwrap().projects[0]["source"]["buildspec"]
        .as_str()
        .unwrap()
        .lines()
        .position(|l| l == "artifacts:")
        .unwrap()
        + 1;
    let f = Fakes::new();
    let policy = fleet_policy(
        &support::aws::public(&key),
        "batch = false\nparallel = 10\n",
    );
    f.world.init("main", &[(POLICY_PATH, policy.as_str())]);
    let (code, said) = sluice(&f, &["pool", "check", "main"]);
    assert_eq!(code, FAILED, "{said}");
    assert!(
        said.contains(&format!(
            "failed  sluice-run-linux-x64's buildspec: its line {line}, \"artifacts:\" leaves its post_build commands"
        )),
        "{said}"
    );
    assert_eq!(said.matches("failed").count(), 1, "{said}");
}

/// A pool on GitHub the policy names, under any name, is kept, and the
/// policy left as it is. Where the pool names no setup and the repository's
/// root holds `.prototools`, `sluice init actions` says that its checks run
/// in the job's own environment until it names `setup = "proto"`; where it
/// names one, or nothing is pinned, it says nothing of a setup
/// (`a-pool-names-the-setup-of-its-machines`).
#[test]
fn init_actions_keeps_a_pool_the_policy_names() {
    support::in_kit(|kit| {
        let f = setup();
        let named = format!(
            "{INIT_POLICY}\n[systems]\nmacos-arm64 = {{ os = \"macos\", arch = \"aarch64\" }}\n\
             \n[signers.ci]\ngithub = {{ workflow = \".github/workflows/sluice.yml\", ref = \"refs/heads/main\" }}\n\
             \n[pools.ci]\ngithub = {{ workflow = \".github/workflows/sluice.yml\" }}\nsigner = \"ci\"\n\
             runners = {{ macos-arm64 = \"macos-15-large\" }}\n"
        );
        let notice = "[pools.ci] names no setup, so its checks run in the job's own environment \
                      until it names setup = \"proto\"";
        for (policy, pinned, said_so) in [
            (named.clone(), false, false),
            (named.clone(), true, true),
            (format!("{named}setup = \"proto\"\n"), true, false),
        ] {
            let dir = copy_with(&kit, &policy);
            if pinned {
                std::fs::write(dir.as_path().join(".prototools"), "moon = \"1.41.0\"\n").unwrap();
            }
            let (code, said) = init_actions(&f, dir.as_path(), false);
            assert_eq!(code, 0, "{said}");
            assert_eq!(
                std::fs::read_to_string(dir.as_path().join(POLICY_PATH)).unwrap(),
                policy,
                "the policy as it was"
            );
            assert!(said.contains("names its pool on GitHub already"), "{said}");
            assert_eq!(said.contains(notice), said_so, "{policy}\n{said}");
            let pr = std::fs::read_to_string(dir.as_path().join(".github/workflows/sluice-pr.yml"))
                .unwrap();
            assert!(
                pr.contains("include: [{system: macos-arm64, runner: macos-15-large}]"),
                "{pr}"
            );
        }
    });
}

/// satisfies: `a-pull-requests-head-run-counts-by-its-key`: a pull
/// request's head run, run and signed with no claim, has its bundle added
/// among the pool's signer's runs, and no state is written.
#[test]
fn job_record_of_a_head_adds_its_bundle_with_no_claim() {
    support::in_kit(|kit| {
        use base64::Engine as _;
        let f = Fakes::new();
        pooled(&f, &["a"]);
        let head = f.world.tip("main");
        let out = support::folder(&kit, "job-head");
        let ran = out.as_path().join("sluice-run");
        let sign = out.as_path().join("sluice-sign");
        let checkout = out.as_path().join("sluice-checkout");
        let version = f.world.version("main");
        for args in [
            vec![
                "job",
                "run",
                "--head",
                head.as_str(),
                "--branch",
                "main",
                "--system",
                "macos-arm64",
                "--out",
                ran.to_str().unwrap(),
                "--checkout",
                checkout.to_str().unwrap(),
            ],
            vec![
                "job",
                "sign",
                "--head",
                head.as_str(),
                "--branch",
                "main",
                "--system",
                "macos-arm64",
                "--from",
                ran.to_str().unwrap(),
                "--out",
                sign.to_str().unwrap(),
            ],
        ] {
            let (code, said) = sluice(&f, &args);
            assert_eq!(code, 0, "{said}");
        }
        let run: sluice::signing::statement::Run =
            serde_json::from_slice(&std::fs::read(sign.join("predicate.json")).unwrap()).unwrap();
        assert_eq!(run.claim, None);
        assert_eq!(run.combination, head);
        let payload = base64::engine::general_purpose::STANDARD
            .encode(serde_json::to_vec(&sluice::signing::statement::Statement::of(run)).unwrap());
        let bundle = out.as_path().join("bundle.json");
        std::fs::write(
            &bundle,
            serde_json::json!({
                "dsseEnvelope": { "payloadType": "application/vnd.in-toto+json", "payload": payload, "signatures": [] },
            })
            .to_string(),
        )
        .unwrap();
        let (code, said) = sluice(
            &f,
            &[
                "job",
                "record",
                "--head",
                head.as_str(),
                "--branch",
                "main",
                "--bundle",
                bundle.to_str().unwrap(),
            ],
        );
        assert_eq!(code, 0, "{said}");
        let adds = f.world.signed_adds();
        assert_eq!(adds.len(), 1);
        assert_eq!(adds[0].0, "forge");
        assert!(
            adds[0].1.starts_with(&format!("{head}/macos-arm64/")),
            "{}",
            adds[0].1
        );
        assert_eq!(f.world.version("main"), version, "no state written");
    });
}

/// A one-shot overview beside a current reading prints the records as
/// `sluice host` holds them after its reading, whatever a reader's file of
/// an earlier release says beside them, and writes no reader's file.
#[test]
fn a_one_shot_overview_beside_a_reader_prints_its_document() {
    let f = setup();
    let (_, out) = sluice(&f, &["overview", "--json"]);
    assert_eq!(json(&out)["branches"], serde_json::json!([]));
    let mut doc = seven_testing();
    doc["tick"] = 3600.into();
    let _reader = host_sends(&doc);
    let (code, out) = sluice(&f, &["overview", "--json"]);
    assert_eq!(code, 0, "{out}");
    assert_eq!(json(&out)["branches"], serde_json::json!([]), "{out}");
    let (code, text) = sluice(&f, &["overview"]);
    assert_eq!(code, 0, "{text}");
    assert!(!text.contains("#7"), "{text}");
    drop(doc);
}

/// The home view counts the branches from the records as `sluice host`
/// holds them, whatever a reader's file says beside them.
#[test]
fn the_home_view_beside_a_reader_counts_from_its_document() {
    let f = setup();
    assert_eq!(home(&f, "nowhere")["branches"], serde_json::json!([]));
    let mut doc = seven_testing();
    doc["tick"] = 3600.into();
    let _reader = host_sends(&doc);
    let v = home(&f, "nowhere");
    assert_eq!(v["branches"], serde_json::json!([]), "{v}");
    drop(doc);
}

/// `main` and `bolt/*` gated, in this host's own files or, `remote`
/// true, on origin, `main` at its first revision.
fn bolts(remote: bool) -> Fakes {
    let on = if remote { "remote = \"origin\"\n" } else { "" };
    let f = Fakes::new();
    f.world.init(
        "main",
        &[(
            ".config/sluice.toml",
            &format!(
                "[branches.main]\nrequire = [\"#gate\"]\n{on}\n\
                 [branches.\"bolt/*\"]\nrequire = [\"#gate\"]\n{on}"
            ),
        )],
    );
    f.world.task("app:test", "");
    if remote {
        f.world.on_remote("main");
    }
    f
}

/// `sluice-makes-a-branch-only-from-a-branch-it-lands-on`,
/// `sluice-removes-a-branch-only-once-its-work-landed-elsewhere`: a bolt is
/// made once at `main`'s revision, takes a submission and lands it; it is
/// refused removal until its work has landed into `main`, then removed, and
/// its records stay to answer its status, which says it is gone and where
/// it last was, and the overview shows it with its landing, in this host's
/// own files. A bolt made, landed on and removed on its remote is
/// `tests/end_to_end/remote.rs`'s.
#[test]
fn a_bolt_is_made_landed_on_and_deleted() {
    {
        let f = bolts(false);
        let main = f.world.tip("main");
        let (code, out) = sluice(&f, &["branch", "create", "bolt/x", "--from", "main"]);
        assert_eq!(code, 0, "{out}");
        assert_eq!(f.world.tip("bolt/x"), main);
        let (code, out) = sluice(&f, &["branch", "create", "bolt/x", "--from", "main"]);
        assert_ne!(code, 0, "{out}");
        assert!(out.contains("bolt/x is already there"), "{out}");

        let head = f.world.work(&main, &[("a.txt", Some("a"))]);
        f.world.session("unit/a", "agent-a", &head);
        let (code, out) = sluice(&f, &["submit", "bolt/x", "--worktree", "unit/a"]);
        assert_eq!(code, LANDED, "{out}");
        let bolt = f.world.tip("bolt/x");
        assert_ne!(bolt, main);
        let (code, out) = sluice(&f, &["branch", "delete", "bolt/x", "--into", "main"]);
        assert_ne!(code, 0, "{out}");
        assert!(out.contains("has not landed into main"), "{out}");

        f.world.session("land", "ops", &bolt);
        let (code, out) = sluice(&f, &["submit", "main", "--worktree", "land"]);
        assert_eq!(code, LANDED, "{out}");
        let (code, out) = sluice(&f, &["branch", "delete", "bolt/x"]);
        assert_eq!(code, 0, "{out}");
        assert!(!f.world.branches().contains(&"bolt/x".to_string()));

        let (code, out) = sluice(&f, &["status", "bolt/x", "--all", "--json"]);
        assert_eq!(code, 0, "{out}");
        let doc = json(&out);
        assert_eq!(doc["gone"], true, "{doc}");
        assert_eq!(doc["submissions"][0]["state"], "landed", "{doc}");
        let gone = format!("bolt/x is gone, last at {}", &bolt.0[..7]);
        let (_, out) = sluice(&f, &["status", "bolt/x"]);
        assert!(out.starts_with(&gone), "{out}");
        let (_, out) = sluice(&f, &["overview"]);
        assert!(out.contains(&gone) && out.contains("landed #1"), "{out}");
        let (_, out) = sluice(&f, &["overview", "--json"]);
        let doc = json(&out);
        let named = |b: &str| {
            doc["branches"]
                .as_array()
                .unwrap()
                .iter()
                .find(|v| v["branch"] == b)
                .unwrap_or_else(|| panic!("the overview names {b}: {doc}"))
                .clone()
        };
        assert_eq!(named("bolt/x")["gone"], true, "{doc}");
        assert!(named("main").get("gone").is_none(), "{doc}");
        let (_, out) = sluice(&f, &["status", "main", "--json"]);
        assert_eq!(json(&out)["gone"], false, "{out}");
    }
}

/// `sluice-takes-each-landing-into-each-branch-that-follows-its-base@19c074ecf19a`:
/// a bolt made from `main` follows it, as its status gives; `main`, which
/// sluice did not make, follows nothing; and once the policy at the bolt's
/// revision gives `follow_base = false` for `bolt/*`, the bolt follows
/// nothing either.
#[test]
fn a_branch_made_from_another_follows_it() {
    let f = bolts(false);
    let (code, out) = sluice(&f, &["branch", "create", "bolt/x", "--from", "main"]);
    assert_eq!(code, 0, "{out}");
    let (code, out) = sluice(&f, &["status", "bolt/x", "--json"]);
    assert_eq!(code, 0, "{out}");
    assert_eq!(json(&out)["follows"], "main", "{out}");
    let (code, out) = sluice(&f, &["status", "main", "--json"]);
    assert_eq!(code, 0, "{out}");
    assert!(json(&out).get("follows").is_none(), "{out}");

    f.world.hand_commit(
        "bolt/x",
        &[(
            ".config/sluice.toml",
            Some(
                "[branches.main]\nrequire = [\"#gate\"]\n\n\
                 [branches.\"bolt/*\"]\nrequire = [\"#gate\"]\nfollow_base = false\n",
            ),
        )],
    );
    let (code, out) = sluice(&f, &["status", "bolt/x", "--json"]);
    assert_eq!(code, 0, "{out}");
    assert!(json(&out).get("follows").is_none(), "{out}");
}

/// `sluice-takes-each-landing-into-each-branch-that-follows-its-base@19c074ecf19a`:
/// `bolt/x`, made from `main`, lands a change to `src/lib.rs`, and a change
/// to `src/lib.rs` that conflicts with it lands on `main`. The round of
/// `bolt/x` finds its take of `main` in conflict: its status, with `--all`
/// as for every submission out of the queue, gives the take as `conflict`
/// naming `src/lib.rs`, as the branch's own work, with no delivery, and the
/// inbox of `main`'s checkout hands over nothing of it.
#[test]
fn a_take_that_conflicts_is_its_branchs_own_work() {
    let f = bolts(false);
    let main = f.world.tip("main");
    let (code, out) = sluice(&f, &["branch", "create", "bolt/x", "--from", "main"]);
    assert_eq!(code, 0, "{out}");
    let head = f.world.work(&main, &[("src/lib.rs", Some("bolt"))]);
    f.world.session("unit/a", "agent-a", &head);
    let (code, out) = sluice(&f, &["submit", "bolt/x", "--worktree", "unit/a"]);
    assert_eq!(code, LANDED, "{out}");
    let head = f.world.work(&main, &[("src/lib.rs", Some("main"))]);
    f.world.session("unit/b", "agent-b", &head);
    let (code, out) = sluice(&f, &["submit", "main", "--worktree", "unit/b"]);
    assert_eq!(code, LANDED, "{out}");

    let (code, out) = sluice(&f, &["step", "bolt/x"]);
    assert_eq!(code, 0, "{out}");
    let (code, out) = sluice(&f, &["status", "bolt/x", "--all", "--json"]);
    assert_eq!(code, 0, "{out}");
    let doc = json(&out);
    let take = doc["submissions"]
        .as_array()
        .and_then(|subs| subs.iter().find(|s| s["from"]["head"] == "main"))
        .unwrap_or_else(|| panic!("the take of main among bolt/x's submissions: {doc}"))
        .clone();
    assert_eq!(take["state"], "conflict", "{take}");
    assert_eq!(take["from"]["worktree"], "main", "{take}");
    assert_eq!(
        take["conflict"]["paths"],
        serde_json::json!(["src/lib.rs"]),
        "{take}"
    );
    let id = take["id"].as_u64().unwrap().to_string();
    let (code, out) = sluice(&f, &["status", &id, "--branch", "bolt/x", "--json"]);
    assert_eq!(code, 0, "{out}");
    let one = json(&out);
    assert_eq!(one["state"], "conflict", "{one}");
    assert!(one.get("delivery").is_none(), "{one}");

    f.world.session("main", "main", &f.world.tip("main"));
    let (code, out) = sluice(&f, &["inbox", "--worktree", "main", "--json"]);
    assert_eq!(code, 0, "{out}");
    assert_eq!(json(&out)["outcomes"], serde_json::json!([]), "{out}");
}

/// `a-branchs-submission-to-its-base-and-a-take-into-it-never-run-at-once@1b6be39ada65`:
/// `bolt/x`, made from `main`, lands work of its own, and a landing on
/// `main` is taken into it, queued. `sluice submit main --head bolt/x`
/// exits 2 naming the take and when a submission of `bolt/x` is taken;
/// with `--json`, the error document gives a wait on the take and the
/// branch's status as the way on. Nothing is queued on `main`.
#[test]
fn a_submit_while_its_take_is_open_names_the_take() {
    let f = bolts(false);
    let main = f.world.tip("main");
    let (code, out) = sluice(&f, &["branch", "create", "bolt/x", "--from", "main"]);
    assert_eq!(code, 0, "{out}");
    let head = f.world.work(&main, &[("src/lib.rs", Some("bolt"))]);
    f.world.session("unit/a", "agent-a", &head);
    let (code, out) = sluice(&f, &["submit", "bolt/x", "--worktree", "unit/a"]);
    assert_eq!(code, LANDED, "{out}");
    let head = f.world.work(&main, &[("src/lib.rs", Some("main"))]);
    f.world.session("unit/b", "agent-b", &head);
    let (code, out) = sluice(&f, &["submit", "main", "--worktree", "unit/b"]);
    assert_eq!(code, LANDED, "{out}");
    let (code, out) = sluice(&f, &["status", "bolt/x", "--json"]);
    assert_eq!(code, 0, "{out}");
    let doc = json(&out);
    let take = doc["submissions"]
        .as_array()
        .and_then(|subs| subs.iter().find(|s| s["from"]["head"] == "main"))
        .unwrap_or_else(|| panic!("the take of main among bolt/x's submissions: {doc}"))
        .clone();
    assert_eq!(take["state"], "queued", "{take}");
    let id = take["id"].as_u64().unwrap();
    let line = format!(
        "bolt/x takes main in as #{id}, queued: a submission of bolt/x to main is taken once \
         #{id} is decided"
    );

    let (code, out) = sluice(&f, &["submit", "main", "--head", "bolt/x"]);
    assert_eq!(code, CONFLICT, "{out}");
    assert_eq!(out, format!("refused: {line}\n"));
    let (code, out) = sluice(&f, &["submit", "main", "--head", "bolt/x", "--json"]);
    assert_eq!(code, CONFLICT, "{out}");
    assert_eq!(
        json(&out),
        serde_json::json!({"error": {
            "kind": "refused",
            "message": line,
            "next": [format!("sluice wait {id} --branch bolt/x"), "sluice status bolt/x"],
        }}),
        "{out}"
    );
    let (code, out) = sluice(&f, &["status", "main", "--all", "--json"]);
    assert_eq!(code, 0, "{out}");
    let queued = json(&out)["submissions"]
        .as_array()
        .map(|subs| subs.iter().any(|s| s["from"]["worktree"] == "bolt/x"));
    assert_eq!(queued, Some(false), "{out}");
}

/// A bolt made here and deleted with nothing submitted to it here, as when
/// every submission to it was made in another copy of the repository, so
/// its records hold the revision it was made at alone: `sluice status`
/// answers it, plain and with `--all`, saying it is gone and its queue
/// empty, and the overview names it gone, apart from the branches it
/// lands on, in this host's own files and on its remote alike; a branch
/// with neither records nor a revision is still no branch.
#[test]
fn a_bolt_deleted_with_nothing_submitted_here_answers_its_status() {
    for remote in [false, true] {
        let f = bolts(remote);
        let (code, out) = sluice(&f, &["branch", "create", "bolt/x", "--from", "main"]);
        assert_eq!(code, 0, "remote {remote}: {out}");
        let (code, out) = sluice(&f, &["branch", "delete", "bolt/x"]);
        assert_eq!(code, 0, "remote {remote}: {out}");

        let (code, out) = sluice(&f, &["status", "bolt/x"]);
        assert_eq!(code, 0, "remote {remote}: {out}");
        assert!(
            out.starts_with("bolt/x is gone\n"),
            "remote {remote}: {out}"
        );
        assert!(
            out.contains("nothing in the queue"),
            "remote {remote}: {out}"
        );
        for args in [
            &["status", "bolt/x", "--json"][..],
            &["status", "bolt/x", "--all", "--json"],
        ] {
            let (code, out) = sluice(&f, args);
            assert_eq!(code, 0, "remote {remote}: {out}");
            let doc = json(&out);
            assert_eq!(doc["gone"], true, "remote {remote}: {doc}");
            assert_eq!(
                doc["submissions"],
                serde_json::json!([]),
                "remote {remote}: {doc}"
            );
        }
        let (_, out) = sluice(&f, &["overview", "--json"]);
        let doc = json(&out);
        let bolt = doc["branches"]
            .as_array()
            .unwrap()
            .iter()
            .find(|b| b["branch"] == "bolt/x")
            .unwrap_or_else(|| panic!("remote {remote}: the overview names bolt/x: {doc}"))
            .clone();
        assert_eq!(bolt["gone"], true, "remote {remote}: {doc}");
        let (_, out) = sluice(&f, &["overview"]);
        assert!(
            out.contains("gone, nothing queued or recent: bolt/x\n"),
            "remote {remote}: {out}"
        );
        assert!(!out.contains("bolt/x at"), "remote {remote}: {out}");

        let (code, out) = sluice(&f, &["status", "bolt/never"]);
        assert_eq!(code, 1, "remote {remote}: {out}");
        assert!(
            out.contains("no branch bolt/never; branches with records: bolt/x"),
            "remote {remote}: {out}"
        );
    }
}

/// `a-submit-pushes-nothing-to-a-branch-sluice-lands-on`: `bolt/x`, named
/// from the repository with no worktree on it, is submitted to `main` at
/// origin's revision, two landings ahead of this host's copy: no ref of it
/// moves, here or on origin, and nothing is said of this host's copy. The
/// forecast of it names the same head. Submitted again at that head, it
/// is the same submission, given back
/// (`a-submit-at-its-live-entrys-head-gives-that-entry-back`).
#[test]
fn a_branch_by_name_is_submitted_at_its_remotes_revision() {
    let f = bolts(true);
    let (code, out) = sluice(&f, &["branch", "create", "bolt/x", "--from", "main"]);
    assert_eq!(code, 0, "{out}");
    // Made on origin, as the pushed refs profile makes it.
    f.world.on_remote("bolt/x");
    let made = f.world.tip("bolt/x");
    for n in ["a", "b"] {
        let head = f.world.work(&f.world.tip("bolt/x"), &[(n, Some(n))]);
        f.world.session(&format!("unit/{n}"), n, &head);
        let (code, out) = sluice(
            &f,
            &["submit", "bolt/x", "--worktree", &format!("unit/{n}")],
        );
        assert_eq!(code, LANDED, "{out}");
    }
    let remote = f.world.tip("bolt/x");
    assert_ne!(remote, made);
    // This host's bolt/x stands where it was before both landings.
    f.world.set_copy("bolt/x", Some(&made));
    let main = f.world.tip("main");

    let (code, out) = sluice(
        &f,
        &["submit", "main", "--check", "--head", "bolt/x", "--json"],
    );
    assert_eq!(code, 0, "{out}");
    assert_eq!(json(&out)["head"], remote.0.as_str(), "{out}");

    let (code, said) = sluice(&f, &["submit", "main", "--head", "bolt/x", "--no-wait"]);
    assert_eq!(code, 0, "{said}");
    let line = said
        .strip_prefix("submission ")
        .and_then(|l| l.split_once(" to main from bolt/x · nothing queued ahead\n"))
        .filter(|(n, rest)| *rest == format!("sluice wait {n} --branch main follows it\n"));
    let id: u64 = line.and_then(|(n, _)| n.parse().ok()).expect(&said);
    assert!(!said.contains("this host's"), "{said}");
    let (_, out) = sluice(&f, &["status", "main", "--json"]);
    let subs = json(&out)["submissions"].clone();
    assert_eq!(subs[0]["head"], remote.0.as_str(), "{subs}");
    assert_eq!(subs[0]["from"]["head"], "bolt/x", "{subs}");

    let (code, out) = sluice(
        &f,
        &["submit", "main", "--head", "bolt/x", "--no-wait", "--json"],
    );
    assert_eq!(code, 0, "{out}");
    assert_eq!(
        json(&out),
        serde_json::json!({
            "id": id, "branch": "main", "ahead": [],
            "wait": format!("sluice wait {id} --branch main"),
            "already_submitted": true,
        })
    );
    assert_eq!(f.world.tip("bolt/x"), remote, "nothing moved on origin");
    assert_eq!(f.world.copy_of("bolt/x"), Some(made), "nor written here");
    assert_eq!(f.world.tip("main"), main);
}

/// `rounds-alone-push-a-held-landing-once-a-minute-at-most`: `sluice push`
/// and `sluice set-aside` are no commands sluice knows, so the command line
/// is refused before anything runs or is written, and exits as any line
/// sluice cannot read does (`tests/usage.rs`).
#[test]
fn push_and_set_aside_are_no_commands() {
    for args in [
        &["sluice", "push", "main"][..],
        &[
            "sluice",
            "set-aside",
            "cli:tools",
            "--at",
            "2026-10-17T13:05:32Z",
            "--reason",
            "x",
        ],
    ] {
        let e = Cli::try_parse_from(args).unwrap_err();
        assert_eq!(e.kind(), clap::error::ErrorKind::InvalidSubcommand, "{e}");
        assert!(
            e.to_string()
                .contains(&format!("unrecognized subcommand '{}'", args[1])),
            "{e}"
        );
    }
}

/// satisfies: `a-wait-reports-its-own-submissions-end-and-never-anothers`,
/// `a-carried-submission-keeps-its-number-where-the-new-home-holds-none`:
/// host b's own queue holds #1 while the branch's policy names no signers;
/// a landing brings signers and `remote = "origin"`, and host a, with no
/// records of its own, has #1 on origin. `sluice wait 1 --json` on b
/// follows b's #1 as b's host process moves the queue, which carries it to
/// origin under the next number: the wait follows it there, never origin's
/// own #1, until it lands, exits as a landing, and its document is the
/// record it has now, naming `was` 1 and `carried_from` this host's
/// own files.
#[test]
fn a_wait_follows_its_submission_to_its_queues_new_home() {
    let f = setup();
    f.world.be_host("b");
    work(&f, "unit/y", "agent-y", &[("plugin/y", Some("y"))]);
    f.world.from_host("unit/y", "b");
    let (code, out) = sluice(&f, &["submit", BRANCH, "--worktree", "unit/y", "--no-wait"]);
    assert_eq!(code, 0, "{out}");
    assert_eq!(state_of(&f, 1), "queued");
    let signed = POLICY.replace(
        "trust = [\"open\", \"sandbox\", \"container\"]\n",
        "trust = [\"box\"]\nremote = \"origin\"\n",
    ) + "\n[signers.box]\nssh = \"box ssh-ed25519 AAAA\"\n";
    f.world
        .hand_commit(BRANCH, &[(POLICY_PATH, Some(signed.as_str()))]);
    f.world.numbers_from(1);
    f.world.be_host("a");
    work(&f, "unit/x", "agent-x", &[("tests/x", Some("x"))]);
    f.world.from_host("unit/x", "a");
    let (code, out) = sluice(
        &f,
        &[
            "submit",
            BRANCH,
            "--worktree",
            "unit/x",
            "--no-wait",
            "--json",
        ],
    );
    assert_eq!(code, 0, "{out}");
    assert_eq!(json(&out)["id"], 1, "origin's own #1: {out}");

    f.world.be_host("b");
    f.world.signs_as("box");
    let host = support::FakeHost {
        peer: sluice_core::Peer {
            signer: Some("box".into()),
            ..sluice_core::Peer::default()
        },
        ..support::FakeHost::new(f.world.clone(), 0)
    };
    let cli =
        Cli::try_parse_from(["sluice", "wait", "1", "--json", "--worktree", "unit/y"]).unwrap();
    let mut out = Vec::new();
    let code = run(
        cli,
        f.seams(),
        &host,
        &(),
        &(),
        &f.clock,
        &Rounds(Cell::new(0)),
        &mut out,
    )
    .unwrap();
    let out = String::from_utf8(out).unwrap();
    assert_eq!(code, LANDED, "{out}");
    let last = out.rfind("\n{").map_or(0, |at| at + 1);
    let doc = json(&out[last..]);
    assert_eq!(doc["state"], "landed", "{doc}");
    assert_eq!(doc["was"], 1, "{doc}");
    assert_eq!(doc["carried_from"], "here", "{doc}");
    assert_ne!(doc["id"], 1, "never origin's own #1: {doc}");
    assert_eq!(doc["from"]["worktree"], "unit/y", "{doc}");
}

/// `main` on `origin`, its heavy checks in no gate: `#check-tools` and
/// `#check-e2e` run in the pool `forge` alone, whose runners `RUNNERS` and
/// systems `SYSTEMS` name.
const CHECKED: &str = "[tests]\nrunner = \"fake\"\n\n[checkout]\n\n\
    [branches.main]\nrequire = [\"#gate\"]\nparallel = 4\ntimeout = \"20m\"\n\
    trust = [\"box\", \"forge\"]\nremote = \"origin\"\nsystems = [\"linux-x64\"]\n\
    \n[branches.main.systems_for]\n\"#check-e2e\" = SYSTEMS\n\
    \n[signers.box]\nssh = \"box ssh-ed25519 AAAA\"\nsystems = [\"linux-x64\"]\n\
    \n[signers.forge]\ngithub = { workflow = \".github/workflows/sluice.yml\", ref = \"refs/heads/main\" }\n\
    \n[pools.forge]\ngithub = { workflow = \".github/workflows/sluice.yml\" }\nsigner = \"forge\"\n\
    runners = { RUNNERS }\n\
    \n[runs_on]\n\"#check-tools\" = [\"forge\"]\n\"#check-e2e\" = [\"forge\"]\n\
    \n[systems]\nlinux-x64 = { os = \"linux\", arch = \"x86_64\" }\n\
    linux-arm64 = { os = \"linux\", arch = \"aarch64\" }\n";

/// When the ask of each example is made.
const ASKED_AT: &str = "2026-12-22T21:04:11Z";

/// The world of [`CHECKED`] at [`ASKED_AT`], led by host `a`, and `main`'s
/// revision in it.
fn checked(systems: &str) -> (Fakes, Rev) {
    let f = Fakes::new();
    let policy = CHECKED
        .replace("SYSTEMS", systems)
        .replace("RUNNERS", "linux-x64 = \"ubuntu-24.04\"");
    f.world
        .init("main", &[(POLICY_PATH, &policy), ("lib", "1")]);
    f.world.task("cli:test", "lib");
    f.world.tagged_task("cli:tools", "lib", "check-tools");
    f.world.tagged_task("cli:e2e", "lib", "check-e2e");
    f.world.tagged_task("site:e2e", "lib", "check-e2e");
    f.world.be_host("a");
    f.world.signs_as("box");
    f.world.no_room();
    pool_lead(&f).step("main").unwrap();
    at(&f, ASKED_AT);
    let revision = f.world.tip("main");
    (f, revision)
}

/// The world's clock moved on to `when`.
fn at(f: &Fakes, when: &str) {
    let when: chrono::DateTime<chrono::Utc> = when.parse().unwrap();
    f.world.advance(when - f.world.now());
}

/// A result of `task` at `revision` that the pool's job signed.
fn from_the_pool(f: &Fakes, revision: &Rev, task: &str, passed: bool, when: &str, took_ms: u64) {
    use sluice_core::records::{to_line, ResultKind, ResultLine, RESULT_SCHEMA};
    let line = ResultLine {
        schema: RESULT_SCHEMA.into(),
        at: when.into(),
        kind: ResultKind::Ran,
        task: task.into(),
        hash: format!("{task}-key"),
        outcome: match passed {
            true => Outcome::Pass,
            false => Outcome::Fail,
        },
        host: Some("pool/forge/1".into()),
        executor: Some(sluice_seams::Enforced {
            kind: "open".into(),
            confined: false,
            processors: None,
            memory: None,
            network: None,
            docker: false,
            grant: None,
        }),
        branch: "main".into(),
        combination: revision.clone(),
        worktree: None,
        system: Some("linux-x64".into()),
        signer: Some("forge".into()),
        took_ms: Some(took_ms),
        attempts: None,
        tests: None,
        figures: Default::default(),
    };
    // The fakes sign a line as the host that records it does.
    f.world.signs_as("forge");
    let s = f.sluice();
    let recorded = s.seams().state.record_results(&to_line(&line));
    recorded.expect("the result records");
    f.world.signs_as("box");
}

/// The pool's job that holds the last run dispatched ended: what it signed
/// of `results`, and why a check of it has none, with whatever else its
/// report says.
fn job_ends(f: &Fakes, results: &[(&str, bool)], why: &str, timed_out: bool) {
    let claim = f.world.launches().last().expect("dispatched").claim.clone();
    let signed: Vec<sluice_core::SignedResult> = results
        .iter()
        .map(|(check, passed)| sluice_core::SignedResult {
            check: check.to_string(),
            outcome: match passed {
                true => Outcome::Pass,
                false => Outcome::Fail,
            },
            replayed: false,
        })
        .collect();
    let report: sluice_seams::RunReport = serde_json::from_value(serde_json::json!({
        "tasks": [], "missing": [], "not_run": [], "dependencies": [], "failed_by": [],
        "timed_out": timed_out, "detail": null, "kept_out": [], "refusals_unread": null,
        "executor": {
            "kind": "open", "confined": false, "processors": null, "memory": null,
            "network": null, "docker": false, "grant": null,
        },
    }))
    .unwrap();
    let read = sluice_core::JobRead {
        report: Some(&report),
        at: Some("https://github.com/acme/widget/actions/runs/18234567890"),
        start: sluice_core::JobStart::Started,
    };
    let uncounted = sluice_core::Unsigned::Uncounted;
    assert!(pool_lead(f)
        .end_read("main", &claim, &signed, &[], why, uncounted, read)
        .unwrap());
}

/// The pauses of a waiting command, each doing what `each` does for its
/// number, from 1; the command is stopped where it answers `false`.
struct Meanwhile<F>(Cell<usize>, F);

impl<F: Fn(usize) -> bool> Pause for Meanwhile<F> {
    fn pause(&self) -> bool {
        self.0.set(self.0.get() + 1);
        assert!(self.0.get() < 50, "waited too long");
        (self.1)(self.0.get())
    }
}

/// The world's clock, which no read moves on.
struct Stopped<'a>(&'a Fakes);

impl sluice_core::Clock for Stopped<'_> {
    fn now(&self) -> chrono::DateTime<chrono::Utc> {
        self.0.world.now()
    }
}

/// `sluice check <args>` over the fakes, `each` done at each pause of its
/// wait: its exit, what it printed, and each line it said beside it.
fn check(f: &Fakes, args: &[&str], each: impl Fn(usize) -> bool) -> (i32, String, Vec<String>) {
    let args = ["sluice", "check"].iter().chain(args).copied();
    let cli = Cli::try_parse_from(args).unwrap();
    let mut out = Vec::new();
    let (code, said) = sluice::telemetry::capturing(|| {
        run(
            cli,
            f.seams(),
            &support::FakeHost::new(f.world.clone(), 0),
            &(),
            &(),
            &Stopped(f),
            &Meanwhile(Cell::new(0), each),
            &mut out,
        )
    });
    (code.unwrap(), String::from_utf8(out).unwrap(), said)
}

/// satisfies: `sluice-runs-named-checks-at-a-landed-revision-when-asked`:
/// `sluice check` asks for the checks it names at the revision it names,
/// by a commit or a tag, and prints where each stands; and it refuses,
/// asking for nothing, what the branch does not hold or no task has.
#[test]
fn check_asks_for_named_checks_at_a_landed_revision() {
    let none = |_| -> bool { panic!("it does not wait") };
    let entries = |f: &Fakes| {
        let snap = f.sluice().seams().state.read("main").unwrap();
        let doc = sluice_core::line::Line::load("main", snap).unwrap().doc;
        doc.asked
    };
    let (f, revision) = checked("[\"linux-x64\"]");
    f.world.tag("v0.42.0", &revision);
    let short = revision.short();
    from_the_pool(&f, &revision, "cli:tools", true, ASKED_AT, 372_000);
    let named = ["--check", "#check-tools", "--check", "#check-e2e"];

    // By a tag, on the repository's default branch.
    let (code, out, _) = check(&f, &[&["v0.42.0"], &named[..]].concat(), none);
    assert_eq!(code, 0, "{out}");
    let head = format!("v0.42.0 is {short}, landed on main\n");
    assert_eq!(
        out,
        head + "  #check-tools  linux-x64  pool forge  passed   6m12s\n\
                \x20 #check-e2e    linux-x64              waiting\n\
                \x20   the next round of main opens its run\n"
    );
    let asked = entries(&f);
    assert_eq!(asked.len(), 1);
    assert_eq!(asked[0].revision, revision);
    let of: Vec<&str> = asked[0].checks.iter().map(|c| c.check.as_str()).collect();
    assert_eq!(of, ["#check-e2e"], "one that passed is asked of no machine");

    // Once the lead took it, by a commit cut short: its pool, and why it
    // does not run yet. A second ask of it starts nothing.
    pool_lead(&f).step("main").unwrap();
    let args = [short, "--branch", "main", "--check", "#check-e2e"];
    let (code, out, _) = check(&f, &args, none);
    assert_eq!(code, 0, "{out}");
    assert_eq!(
        out,
        format!(
            "{short}, landed on main\n  #check-e2e  linux-x64  pool forge  waiting\n    \
             the pool forge has not started its job\n"
        )
    );
    pool_lead(&f).step("main").unwrap();
    assert_eq!(f.world.launches().len(), 1);

    // What it refuses: nothing is written, and what would ask is named.
    let version = f.world.version("main");
    let other = f.world.work(&revision, &[("lib", Some("2"))]);
    f.world.init("bolt/x", &[(POLICY_PATH, POLICY)]);
    for (args, words) in [
        (
            [other.as_str(), "--check", "cli:e2e"],
            "main does not hold ",
        ),
        (
            ["v9", "--check", "cli:e2e"],
            "v9 names no commit that main holds",
        ),
        (["main", "--check", "cli:e2e"], "main is a branch"),
        ([revision.as_str(), "--check", "#soak"], "has #soak"),
    ] {
        let (code, out, _) = check(&f, &args, none);
        assert_eq!(code, CONFLICT, "{out}");
        assert!(out.starts_with("refused: ") && out.contains(words), "{out}");
    }
    let (code, out, _) = check(
        &f,
        &[revision.as_str(), "--branch", "gone", "--check", "cli:e2e"],
        none,
    );
    assert_eq!(
        (code, out.as_str()),
        (CONFLICT, "refused: there is no branch gone\n")
    );
    assert_eq!(f.world.version("main"), version, "nothing was asked for");

    // A line it cannot read: no check, or a time to wait and no wait.
    for args in [
        &["check", "v0.42.0"][..],
        &["check", "--check", "#check-e2e"],
        &[
            "check",
            "v0.42.0",
            "--check",
            "#check-e2e",
            "--timeout",
            "9m",
        ],
    ] {
        let args = std::iter::once(&"sluice").chain(args);
        let e = Cli::try_parse_from(args).expect_err("no line it can read");
        assert_ne!(e.exit_code(), 0, "the binary exits 64 for it: {e}");
    }
}

/// The example of `state`, its revision `revision`, which the fakes name as
/// they do.
fn example(state: &str, revision: &Rev) -> serde_json::Value {
    let path = format!(
        "{}/tests/docs/check/{state}.json",
        env!("CARGO_MANIFEST_DIR")
    );
    let text = std::fs::read_to_string(path).unwrap();
    let mut doc: serde_json::Value = serde_json::from_str(&text).unwrap();
    assert_eq!(doc["revision"].as_str().unwrap().len(), 40);
    doc["revision"] = revision.as_str().into();
    doc
}

/// satisfies: `sluice-runs-named-checks-at-a-landed-revision-when-asked`:
/// `sluice check --json` prints, for each state, the document that the site
/// shows for it, value for value: the form that other tools read.
#[test]
fn check_prints_the_example_of_each_state() {
    let doc = |out: &str| -> serde_json::Value {
        assert_eq!(out.lines().count(), 1, "one line: {out}");
        serde_json::from_str(out).unwrap()
    };
    let none = |_| -> bool { panic!("it does not wait") };
    let e2e = |r: &Rev| {
        [
            r.to_string(),
            "--check".into(),
            "#check-e2e".into(),
            "--json".into(),
        ]
    };
    let args = |a: &'_ [String; 4]| -> Vec<String> { a.to_vec() };
    let ask = |f: &Fakes, r: &Rev| {
        let given = args(&e2e(r));
        let given: Vec<&str> = given.iter().map(String::as_str).collect();
        let (code, out, _) = check(f, &given, none);
        assert_eq!(code, 0, "{out}");
        doc(&out)
    };
    let waited = |f: &Fakes, r: &Rev, each: &dyn Fn(usize) -> bool| {
        let given = args(&e2e(r));
        let mut given: Vec<&str> = given.iter().map(String::as_str).collect();
        given.push("--wait");
        let (code, out, _) = check(f, &given, each);
        assert_eq!(code, FAILED, "{out}");
        doc(&out)
    };

    let (f, r) = checked("[\"linux-x64\"]");
    from_the_pool(&f, &r, "cli:tools", true, "2026-12-22T21:10:23Z", 372_000);
    let given = [r.as_str(), "--check", "#check-tools", "--json"];
    let (code, out, _) = check(&f, &given, none);
    assert_eq!(code, 0, "{out}");
    assert_eq!(doc(&out), example("passed", &r));

    // Running, by the pool's own word of when it started.
    let (f, r) = checked("[\"linux-x64\"]");
    ask(&f, &r);
    pool_lead(&f).step("main").unwrap();
    let running = sluice_seams::Job::Running {
        since: "2026-12-22T21:04:49Z".into(),
    };
    f.world.move_job(&f.world.launches()[0].claim, running);
    at(&f, "2026-12-22T21:04:50Z");
    pool_lead(&f).step("main").unwrap();
    assert_eq!(ask(&f, &r), example("running", &r));

    // Waiting, on a system the pool has no runner for.
    let (f, r) = checked("[\"linux-arm64\"]");
    ask(&f, &r);
    pool_lead(&f).step("main").unwrap();
    assert_eq!(ask(&f, &r), example("waiting", &r));

    // Failed, as a wait reads it.
    let (f, r) = checked("[\"linux-x64\"]");
    let ended = "2026-12-22T21:15:51Z";
    let shown = waited(&f, &r, &|n| {
        if n == 2 {
            // Each read of the clock moves it on by a second.
            at(&f, "2026-12-22T21:15:50Z");
            from_the_pool(&f, &r, "cli:e2e", false, ended, 700_000);
            from_the_pool(&f, &r, "site:e2e", true, ended, 90_000);
            job_ends(&f, &[("cli:e2e", false), ("site:e2e", true)], "", false);
        }
        pool_lead(&f).step("main").unwrap();
        true
    });
    assert_eq!(shown, example("failed", &r));

    // One system passed and the other waits: the check waits, for the
    // first of its runs in that state.
    let (f, r) = checked("[\"linux-x64\", \"linux-arm64\"]");
    from_the_pool(&f, &r, "cli:e2e", true, ended, 700_000);
    from_the_pool(&f, &r, "site:e2e", true, ended, 90_000);
    ask(&f, &r);
    pool_lead(&f).step("main").unwrap();
    let shown = ask(&f, &r);
    let one = &shown["checks"][0];
    assert_eq!(one["state"], "waiting");
    assert_eq!(one["runs"][0]["state"], "passed");
    assert_eq!(one["runs"][0]["took_ms"], 790_000);
    assert_eq!(one["runs"][1]["system"], "linux-arm64");
    assert_eq!(one["why"], one["runs"][1]["why"]);

    // The time limit, and no result as often as sluice tries one again:
    // each a failure that no signed record tells of.
    let (f, r) = checked("[\"linux-x64\"]");
    let shown = waited(&f, &r, &|n| {
        if n == 2 {
            job_ends(&f, &[("cli:e2e", true)], "", true);
        }
        pool_lead(&f).step("main").unwrap();
        true
    });
    let one = &shown["checks"][0];
    assert_eq!(
        (&one["state"], &one["cause"]),
        (&"failed".into(), &"time_limit".into())
    );
    assert_eq!(one["why"], "its run went past main's time limit of 20m");

    let (f, r) = checked("[\"linux-x64\"]");
    let shown = waited(&f, &r, &|_| {
        let held = f.world.launches().len();
        if held > 0 {
            let snap = f.sluice().seams().state.read("main").unwrap();
            let line = sluice_core::line::Line::load("main", snap).unwrap();
            let open = line.runs().any(|(_, _, r)| r.state.held());
            if open {
                job_ends(&f, &[], "its machine stopped", false);
            }
        }
        pool_lead(&f).step("main").unwrap();
        true
    });
    assert_eq!(f.world.launches().len(), 3);
    let one = &shown["checks"][0];
    assert_eq!(
        (&one["state"], &one["cause"]),
        (&"failed".into(), &"no_result".into())
    );
    assert_eq!(one["runs"][0]["failed"][0]["task"], "cli:e2e");
    let why = one["why"].as_str().unwrap();
    assert!(why.ends_with("its machine stopped"), "{why}");

    // A refusal is sluice's error document.
    let given = [r.as_str(), "--check", "#soak", "--json"];
    let (code, out, _) = check(&f, &given, none);
    assert_eq!(code, CONFLICT);
    let refused = doc(&out);
    assert_eq!(refused["error"]["kind"], "refused");
    let message = refused["error"]["message"].as_str().unwrap();
    assert!(message.ends_with("has #soak"), "{message}");
}

/// satisfies: `a-read-of-sluice-changes-nothing`: `sluice check --status`
/// prints where each named check stands, in the form that an ask prints, and
/// exits 0 wherever that is; it asks for none and writes nothing; and each
/// command that its refusal names is a status too.
#[test]
fn check_status_says_where_checks_stand() {
    let none = |_| -> bool { panic!("it does not wait") };
    let (f, revision) = checked("[\"linux-x64\"]");
    f.world.tag("v0.42.0", &revision);
    let short = revision.short();
    from_the_pool(&f, &revision, "cli:tools", true, ASKED_AT, 372_000);
    let stands = |named: &str, checks: &[&str]| {
        let mut args = vec![named, "--status"];
        checks.iter().for_each(|c| args.extend(["--check", c]));
        let before = f.world.version("main");
        let (code, out, _) = check(&f, &args, none);
        assert_eq!(code, 0, "{out}");
        assert_eq!(f.world.version("main"), before, "a status wrote");
        out
    };

    // Nobody asked: a task's pass reads, and a tag's tasks are not known.
    assert_eq!(
        stands("v0.42.0", &["cli:tools", "#check-e2e"]),
        format!(
            "v0.42.0 is {short}, landed on main\n\
             \x20 cli:tools   linux-x64  pool forge  passed     6m12s\n\
             \x20 #check-e2e  linux-x64              not asked\n"
        )
    );
    pool_lead(&f).step("main").unwrap();
    assert!(f.world.launches().is_empty(), "a status asked for a check");

    // Asked for: it waits, with why; it runs; and it failed, each time.
    let (code, _, _) = check(&f, &[short, "--check", "#check-e2e"], none);
    assert_eq!(code, 0);
    let out = stands(short, &["#check-e2e"]);
    assert!(out.starts_with(&format!("{short}, landed on main\n")));
    let waits = "waiting\n    the next round of main opens its run\n";
    assert!(out.ends_with(waits), "{out}");
    pool_lead(&f).step("main").unwrap();
    let since = ASKED_AT.to_string();
    let running = sluice_seams::Job::Running { since };
    f.world.move_job(&f.world.launches()[0].claim, running);
    pool_lead(&f).step("main").unwrap();
    let out = stands(short, &["#check-e2e"]);
    assert!(out.ends_with("pool forge  running\n"), "{out}");
    from_the_pool(&f, &revision, "cli:e2e", false, ASKED_AT, 700_000);
    from_the_pool(&f, &revision, "site:e2e", true, ASKED_AT, 90_000);
    job_ends(&f, &[("cli:e2e", false), ("site:e2e", true)], "", false);
    for _ in 0..2 {
        let out = stands(short, &["#check-e2e"]);
        assert!(out.contains("failed"), "{out}");
        assert!(out.contains("\n    cli:e2e failed\n"), "{out}");
        assert!(out.contains("\n    its log: https://github.com/"), "{out}");
        pool_lead(&f).step("main").unwrap();
    }
    assert_eq!(f.world.launches().len(), 1);

    // What it refuses, and the command that would answer.
    let other = f.world.work(&revision, &[("lib", Some("2"))]);
    let first = f.world.init("bolt/x", &[(POLICY_PATH, POLICY)]);
    // An ask there gives the branch its records, by which it is found.
    let args = [first.as_str(), "--check", "cli:e2e", "--branch", "bolt/x"];
    assert_eq!(check(&f, &args, none).0, 0);
    f.world.set_branch("bolt/x", &other);
    f.world.tag_on_remote("v0.43.0", &revision);
    for (named, words) in [
        (other.as_str(), "main does not hold "),
        ("main", "main is a branch"),
        ("v0.43.0", "a status asks no remote: name the commit"),
    ] {
        let args = [named, "--check", "#check-e2e", "--status"];
        let (code, out, _) = check(&f, &args, none);
        assert_eq!(code, CONFLICT, "{out}");
        assert!(out.starts_with("refused: ") && out.contains(words), "{out}");
    }
    let args = [
        other.as_str(),
        "--check",
        "#check-e2e",
        "--status",
        "--json",
    ];
    let (code, out, _) = check(&f, &args, none);
    assert_eq!(code, CONFLICT, "{out}");
    let refused: serde_json::Value = serde_json::from_str(&out).unwrap();
    assert_eq!(refused["error"]["kind"], "refused");
    assert_eq!(
        refused["error"]["next"],
        serde_json::json!([format!(
            "sluice check {other} --check '#check-e2e' --branch bolt/x --status"
        )])
    );

    // It follows nothing, so it takes no wait.
    let line = [
        "sluice",
        "check",
        short,
        "--check",
        "#check-e2e",
        "--status",
    ];
    for more in [
        &["--wait"][..],
        &["--timeout", "9m"],
        &["--wait", "--timeout", "9m"],
    ] {
        let e = Cli::try_parse_from(line.iter().chain(more)).expect_err("no line it can read");
        assert_ne!(e.exit_code(), 0, "the binary exits 64 for it: {e}");
    }
    let help = Cli::try_parse_from(["sluice", "check", "--help"]).unwrap_err();
    let help = help.to_string();
    for told in [
        "--check '#check-e2e' --status",
        "with --status,\n       wherever the checks stand",
        "no sluice host answers",
    ] {
        assert!(help.contains(told), "{told:?} is not in {help}");
    }
}

/// satisfies: `a-read-of-sluice-changes-nothing`: `sluice check --status
/// --json` prints, for each state, the document that the site shows for it,
/// value for value: that of `sluice check --json`.
#[test]
fn check_status_prints_the_example_of_each_state() {
    let none = |_| -> bool { panic!("it does not wait") };
    let printed = |f: &Fakes, args: &[&str]| -> serde_json::Value {
        let (code, out, _) = check(f, args, none);
        assert_eq!(code, 0, "{out}");
        assert_eq!(out.lines().count(), 1, "one line: {out}");
        serde_json::from_str(&out).unwrap()
    };
    let ask = |f: &Fakes, r: &Rev| printed(f, &[r.as_str(), "--check", "#check-e2e", "--json"]);
    let status = |f: &Fakes, r: &Rev, check: &str| {
        printed(f, &[r.as_str(), "--check", check, "--status", "--json"])
    };

    let (f, r) = checked("[\"linux-x64\"]");
    assert_eq!(status(&f, &r, "#check-e2e"), example("not_asked", &r));

    // Running, by the pool's own word of when it started.
    ask(&f, &r);
    pool_lead(&f).step("main").unwrap();
    let running = sluice_seams::Job::Running {
        since: "2026-12-22T21:04:49Z".into(),
    };
    f.world.move_job(&f.world.launches()[0].claim, running);
    at(&f, "2026-12-22T21:04:50Z");
    pool_lead(&f).step("main").unwrap();
    assert_eq!(status(&f, &r, "#check-e2e"), example("running", &r));

    // Failed, by what its job signed.
    let ended = "2026-12-22T21:15:51Z";
    at(&f, "2026-12-22T21:15:50Z");
    from_the_pool(&f, &r, "cli:e2e", false, ended, 700_000);
    from_the_pool(&f, &r, "site:e2e", true, ended, 90_000);
    job_ends(&f, &[("cli:e2e", false), ("site:e2e", true)], "", false);
    pool_lead(&f).step("main").unwrap();
    assert_eq!(status(&f, &r, "#check-e2e"), example("failed", &r));

    // Passed: a tag that was asked for, whose tasks its ask recorded.
    let (f, r) = checked("[\"linux-x64\"]");
    let (code, _, _) = check(&f, &[r.as_str(), "--check", "#check-tools"], none);
    assert_eq!(code, 0);
    from_the_pool(&f, &r, "cli:tools", true, "2026-12-22T21:10:23Z", 372_000);
    assert_eq!(status(&f, &r, "#check-tools"), example("passed", &r));

    // Waiting, on a system the pool has no runner for.
    let (f, r) = checked("[\"linux-arm64\"]");
    ask(&f, &r);
    pool_lead(&f).step("main").unwrap();
    assert_eq!(status(&f, &r, "#check-e2e"), example("waiting", &r));
}

/// satisfies: `sluice-runs-named-checks-at-a-landed-revision-when-asked`:
/// `sluice check --wait` follows its checks to their end and exits by them,
/// asking for none of them again; `--timeout` stops the wait and not the
/// checks; and it says each change, and why a check waits.
#[test]
fn check_waits_and_exits_by_its_checks() {
    for (passes, exit) in [(true, LANDED), (false, FAILED)] {
        let (f, r) = checked("[\"linux-x64\"]");
        let given = [r.as_str(), "--check", "#check-tools", "--wait"];
        let (code, out, said) = check(&f, &given, |n| {
            match n {
                2 => {
                    let running = sluice_seams::Job::Running {
                        since: ASKED_AT.into(),
                    };
                    f.world.move_job(&f.world.launches()[0].claim, running);
                }
                3 => {
                    from_the_pool(&f, &r, "cli:tools", passes, ASKED_AT, 372_000);
                    job_ends(&f, &[("cli:tools", passes)], "", false);
                }
                _ => {}
            }
            pool_lead(&f).step("main").unwrap();
            true
        });
        assert_eq!(code, exit, "{out}");
        let on = "#check-tools on linux-x64 is";
        let end = match passes {
            true => format!("{on} passed, pool forge"),
            false => format!("{on} failed, pool forge: cli:tools failed"),
        };
        assert_eq!(
            said,
            [
                format!("{on} waiting: the next round of main opens its run"),
                format!("{on} waiting, pool forge: the pool forge has not started its job"),
                format!("{on} running, pool forge"),
                end,
            ]
        );
        assert_eq!(f.world.launches().len(), 1, "a failure is not run again");
        assert!(
            out.starts_with(&format!("{}, landed on main\n", r.short())),
            "{out}"
        );
        if !passes {
            let log = "its log: https://github.com/acme/widget/actions/runs/18234567890";
            assert!(out.contains(log), "{out}");
        }
    }

    // Out of time, with a machine for none of it: the check goes on, and
    // the wait says why it waits.
    let (f, r) = checked("[\"linux-arm64\"]");
    let given = [
        r.as_str(),
        "--check",
        "#check-e2e",
        "--wait",
        "--timeout",
        "9m",
    ];
    let (code, out, said) = check(&f, &given, |_| {
        f.world.advance(chrono::Duration::minutes(4));
        pool_lead(&f).step("main").unwrap();
        true
    });
    assert_eq!(code, sluice::WAITING, "{out}");
    let why = "no machine may run it now: it may run only in the pool forge, which has no \
               runner for linux-arm64";
    assert!(said.last().unwrap().ends_with(why), "{said:?}");
    assert!(out.contains(why), "{out}");

    // Stopped, it says where they stand and asks for nothing more.
    let (code, _, _) = check(&f, &given, |_| false);
    assert_eq!(code, sluice::STOPPED);
}
