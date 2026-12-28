//! `sluice exec` over the fakes: what it tells before it runs, what it
//! refuses, what it records of a check that did not pass, and its run
//! stopped. Its main path through the real `sluice host` is
//! `tests/end_to_end/commands.rs`'s.

use crate::support;
use std::cell::Cell;
use std::sync::{Arc, Mutex};

use clap::Parser;
use sluice::profiles::github::workflows;
use sluice::{run, Cli, Pause, CONFLICT, FAILED, LANDED, STOPPED};
use sluice_core::records::ResultLine;
use sluice_fakes::Fakes;
use sluice_seams::Outcome;

const BRANCH: &str = "bolt/concurrent-units";

const POLICY: &str = "[branches.\"bolt/*\"]\nrequire = [\"#gate\"]\nparallel = 4\n";

/// A pause that goes on `rounds` times, then stops.
struct Rounds {
    n: Cell<usize>,
    rounds: usize,
}

impl Pause for Rounds {
    fn pause(&self) -> bool {
        self.n.set(self.n.get() + 1);
        assert!(self.n.get() < 50, "waited too long");
        self.n.get() <= self.rounds
    }
}

/// `bolt/concurrent-units` under `policy`, holding `a/lib` and `b/lib`,
/// read by the checks `a:test` and `b:test`.
fn setup(policy: &str) -> Fakes {
    let f = Fakes::new();
    f.world.init(
        BRANCH,
        &[
            (".config/sluice.toml", policy),
            ("a/lib", "1"),
            ("b/lib", "1"),
        ],
    );
    f.world.task("a:test", "a/");
    f.world.task("b:test", "b/");
    f
}

/// The worktree `unit/a` holding `changes` on the branch's tip.
fn work(f: &Fakes, changes: &[(&str, Option<&str>)]) {
    let head = f.world.work(&f.world.tip(BRANCH), changes);
    f.world.session("unit/a", "agent-a", &head);
}

/// `sluice exec <args>` in `unit/a` over the fakes, pausing as `pause`
/// says: its exit and what it said.
fn exec_with(f: &Fakes, pause: &dyn Pause, args: &[&str]) -> (i32, String) {
    let host = support::FakeHost::new(f.world.clone(), 0);
    exec_on(f, &host, pause, BRANCH, args)
}

/// `sluice exec <branch> <args>` in `unit/a` over the fakes, on `host`,
/// which also says where each branch lives, pausing as `pause` says: its
/// exit and what it said.
fn exec_on(
    f: &Fakes,
    host: &support::FakeHost,
    pause: &dyn Pause,
    branch: &str,
    args: &[&str],
) -> (i32, String) {
    let cli = Cli::try_parse_from(
        ["sluice", "exec", branch, "--worktree", "unit/a"]
            .into_iter()
            .chain(args.iter().copied()),
    )
    .unwrap();
    let mut out = Vec::new();
    let code = run(cli, f.seams(), host, host, &(), &f.clock, pause, &mut out).unwrap();
    (code, String::from_utf8(out).unwrap())
}

/// A pause that goes on long enough for any run here.
fn rounds() -> Rounds {
    Rounds {
        n: Cell::new(0),
        rounds: 50,
    }
}

/// `main` kept on `origin` under a policy requiring `#gate`, holding
/// `a/lib`, read by the check `a:test`, and the worktree `unit/a` holding
/// a change of `a/lib` on it. This host last fetched `main` at its tip,
/// which it returns.
fn on_origin() -> (Fakes, sluice_seams::Rev) {
    let f = Fakes::new();
    let r1 = f.world.init(
        "main",
        &[
            (
                ".config/sluice.toml",
                "[branches.main]\nrequired = [\"#gate\"]\n",
            ),
            ("a/lib", "1"),
        ],
    );
    f.world.task("a:test", "a/");
    f.world.on_remote("main");
    let head = f.world.work(&r1, &[("a/lib", Some("2"))]);
    f.world.session("unit/a", "agent-a", &head);
    (f, r1)
}

fn exec(f: &Fakes, args: &[&str]) -> (i32, String) {
    exec_with(f, &rounds(), args)
}

fn json(out: &str) -> serde_json::Value {
    serde_json::from_str(out).unwrap_or_else(|e| panic!("{e}: {out}"))
}

/// Each result the runs recorded: `(task, outcome)`, sorted.
fn recorded(f: &Fakes) -> Vec<(String, Outcome)> {
    let lines: Vec<ResultLine> =
        sluice_core::records::parse_lines(f.world.results_log().as_bytes()).unwrap();
    let mut got: Vec<(String, Outcome)> = lines.into_iter().map(|l| (l.task, l.outcome)).collect();
    got.sort_by(|a, b| a.0.cmp(&b.0));
    got
}

/// Before it runs, exec says whether the head would form if submitted now;
/// a conflict is told first and the run goes on, and `--json` carries the
/// forecast (`a-forecast-forms-what-a-submit-would-and-changes-nothing`).
#[test]
fn exec_tells_a_conflict_before_it_runs_and_runs_anyway() {
    let f = setup(POLICY);
    work(&f, &[("a/lib", Some("mine"))]);
    let (code, out) = exec(&f, &["--json", "--", "true"]);
    assert_eq!(code, LANDED, "{out}");
    assert_eq!(json(&out)["forecast"]["conflict"], serde_json::Value::Null);
    assert!(!out.contains("would conflict"), "{out}");

    // The branch moves on, changing what the head changed.
    f.world.hand_commit(BRANCH, &[("a/lib", Some("theirs"))]);
    let (code, out) = exec(&f, &["--json", "--", "true"]);
    assert_eq!(code, LANDED, "{out}");
    assert_eq!(
        json(&out)["forecast"]["conflict"]["paths"],
        serde_json::json!(["a/lib"])
    );
    let (code, out) = exec(&f, &["--", "true"]);
    assert_eq!(code, LANDED, "{out}");
    assert!(
        out.starts_with(&format!("would conflict: a/lib with {BRANCH}\n")),
        "{out}"
    );
}

/// `sluice-host-alone-fetches-and-only-when-an-act-asks@34b95f7bcec1`,
/// item 2: exec reads a branch on a remote, and the gate at it, as this
/// host last fetched it, and fetches nothing, though the remote has moved
/// on to a policy that requires another check
/// (`a-branchs-gate-is-read-from-its-current-revision@69972742d595`).
#[test]
fn exec_reads_the_branch_and_its_gate_as_last_fetched() {
    let (f, r1) = on_origin();
    f.world.hand_commit(
        "main",
        &[(
            ".config/sluice.toml",
            Some("[branches.main]\nrequired = [\"#full\"]\n"),
        )],
    );
    let fetches = f.world.fetches();
    let host = support::FakeHost::new(f.world.clone(), 0);
    let (code, out) = exec_on(&f, &host, &rounds(), "main", &[]);
    assert_eq!(code, LANDED, "{out}");
    assert!(
        out.contains(&format!("since {} on main\n", r1.short())),
        "held to the revision last fetched: {out}"
    );
    let requests = f.world.requests();
    assert_eq!(requests.len(), 1, "{requests:?}");
    assert_eq!(requests[0].required, ["#gate"], "the gate last fetched");
    assert_eq!(f.world.fetches(), fetches, "nothing is fetched");
}

/// `sluice-host-alone-fetches-and-only-when-an-act-asks@34b95f7bcec1`,
/// item 2: exec's forecast forms on the submissions as this host last
/// fetched them, and fetches nothing. Where this host lacks a queued
/// submission's head, as another host's would be lacked, the forecast leaves
/// it out, by its number, and the checks run. Where it holds it, a conflict
/// with it is said first.
#[test]
fn exec_leaves_out_of_its_forecast_the_work_this_host_lacks() {
    let (f, _) = on_origin();
    let host = support::FakeHost::new(f.world.clone(), 0);
    let theirs = f
        .world
        .work(&f.world.tip("main"), &[("a/lib", Some("theirs"))]);
    f.world.session("unit/b", "agent-b", &theirs);
    let cli = Cli::try_parse_from([
        "sluice",
        "submit",
        "main",
        "--worktree",
        "unit/b",
        "--no-wait",
    ])
    .unwrap();
    let mut out = Vec::new();
    let code = run(
        cli,
        f.seams(),
        &host,
        &host,
        &(),
        &f.clock,
        &rounds(),
        &mut out,
    )
    .unwrap();
    assert_eq!(code, LANDED, "{}", String::from_utf8_lossy(&out));

    f.world.lack(&theirs, true);
    let fetched = f.world.fetches();
    let (code, out) = exec_on(&f, &host, &rounds(), "main", &["--json"]);
    assert_eq!(code, LANDED, "{out}");
    let forecast = &json(&out)["forecast"];
    assert_eq!(forecast["left_out"][0]["id"], 1, "{out}");
    assert_eq!(forecast["conflict"], serde_json::Value::Null, "{out}");
    assert_eq!(f.world.requests().len(), 1, "the checks ran");
    assert_eq!(f.world.fetches(), fetched, "nothing is fetched");

    f.world.lack(&theirs, false);
    let (code, out) = exec_on(&f, &host, &rounds(), "main", &[]);
    assert_eq!(code, LANDED, "{out}");
    assert!(
        out.contains("would conflict: a/lib with #1 (agent-b, unit/b)\n"),
        "{out}"
    );
    assert_eq!(f.world.fetches(), fetched, "nothing is fetched");
}

/// `sluice-host-alone-fetches-and-only-when-an-act-asks@34b95f7bcec1`,
/// item 2: for a branch on a remote, exec says first which revision it
/// read from this host's copy and how old the copy is, in the overview's
/// words, with the first line of a refusal that stands, and goes on;
/// `--json` gives the copy as `copy`. A branch in this host's own refs has
/// no copy: no line, and `copy` is `null`.
#[test]
fn exec_says_how_old_the_copy_is() {
    let (f, r1) = on_origin();
    let fetched = sluice::profiles::fetches::CopyAge {
        remote: "origin".into(),
        began: Some("2026-12-12T09:58:02Z".into()),
        ended: Some("2026-12-12T09:58:04Z".into()),
        refused: None,
    };
    let mut host = support::FakeHost::new(f.world.clone(), 0);
    host.copies = vec![fetched.clone()];
    let line = format!(
        "read main at {} from this host's copy: origin as fetched at 2026-12-12T09:58:02Z",
        r1.short()
    );
    let (code, out) = exec_on(&f, &host, &rounds(), "main", &["--", "true"]);
    assert_eq!(code, LANDED, "{out}");
    assert_eq!(out.lines().next(), Some(line.as_str()), "{out}");
    let (code, out) = exec_on(&f, &host, &rounds(), "main", &["--json", "--", "true"]);
    assert_eq!(code, LANDED, "{out}");
    assert_eq!(
        json(&out)["copy"],
        serde_json::json!({
            "remote": "origin",
            "began": "2026-12-12T09:58:02Z",
            "ended": "2026-12-12T09:58:04Z",
            "refused": null,
        })
    );

    host.copies = vec![sluice::profiles::fetches::CopyAge {
        refused: Some("remote: Repository not found.\nfatal: could not read".into()),
        ..fetched
    }];
    let (code, out) = exec_on(&f, &host, &rounds(), "main", &["--", "true"]);
    assert_eq!(code, LANDED, "the run goes on: {out}");
    assert_eq!(
        out.lines().next(),
        Some(
            format!("{line} · its last fetch was refused: remote: Repository not found.").as_str()
        ),
        "{out}"
    );

    let f = setup(POLICY);
    work(&f, &[("a/lib", Some("2"))]);
    let host = support::FakeHost::new(f.world.clone(), 0);
    let (code, out) = exec_on(&f, &host, &rounds(), BRANCH, &["--", "true"]);
    assert_eq!(code, LANDED, "{out}");
    assert!(!out.contains("from this host's copy"), "{out}");
    let (code, out) = exec_on(&f, &host, &rounds(), BRANCH, &["--json", "--", "true"]);
    assert_eq!(code, LANDED, "{out}");
    assert_eq!(json(&out)["copy"], serde_json::Value::Null, "{out}");
}

/// `sluice-host-alone-fetches-and-only-when-an-act-asks@34b95f7bcec1`,
/// item 2: a branch on a remote that this host never fetched, a bolt
/// another host pushed after this host's last fetch, is refused naming
/// this host's copy and how old it is, with nothing fetched to tell and
/// nothing run; a branch in this host's own refs that is not there is
/// refused as no branch.
#[test]
fn exec_refuses_a_branch_this_host_never_fetched() {
    let (f, r1) = on_origin();
    f.world.on_remote("bolt/x");
    f.world.set_branch("bolt/x", &r1);
    let mut host = support::FakeHost::new(f.world.clone(), 0);
    host.copies = vec![sluice::profiles::fetches::CopyAge {
        remote: "origin".into(),
        began: Some("2026-12-12T09:58:02Z".into()),
        ended: Some("2026-12-12T09:58:04Z".into()),
        refused: None,
    }];
    let fetches = f.world.fetches();
    let (code, out) = exec_on(&f, &host, &rounds(), "bolt/x", &[]);
    assert_eq!(code, CONFLICT, "{out}");
    assert_eq!(
        out,
        "refused: this host's copy of origin holds no bolt/x: \
         origin as fetched at 2026-12-12T09:58:02Z\n"
    );
    let (code, out) = exec_on(&f, &host, &rounds(), "bolt/x", &["--json"]);
    assert_eq!(code, CONFLICT, "{out}");
    assert_eq!(
        json(&out)["error"]["next"],
        serde_json::json!(["sluice overview"])
    );
    assert!(f.world.requests().is_empty(), "nothing runs");
    assert_eq!(f.world.fetches(), fetches, "nothing is fetched");

    let (code, out) = exec_on(&f, &host, &rounds(), "bolt/none", &[]);
    assert_eq!(code, CONFLICT, "{out}");
    assert_eq!(out, "refused: no branch bolt/none\n");
}

/// The tests are refused, and a command runs
/// (`a-run-that-needs-an-engine-goes-only-to-a-host-with-one`): on a host
/// whose container engine does not answer, the tests of a branch that asks
/// for one are refused in the words of where the host looked, a socket or a
/// TCP address, and nothing runs or is recorded; a command after `--` runs.
#[test]
fn exec_refuses_the_tests_of_a_branch_whose_engine_does_not_answer() {
    let f = setup(&format!("{POLICY}\n[executor]\ndocker = true\n"));
    work(&f, &[("a/lib", Some("2"))]);
    for why in [
        "no container engine answers: no socket at /scratch/e.sock",
        "no container engine answers: tcp://127.0.0.1:2375 refused the connection",
    ] {
        f.world.engine_unmet(Some(why));
        let (code, out) = exec(&f, &[]);
        assert_eq!(code, CONFLICT, "{out}");
        assert!(
            out.contains(&format!(
                "refused: {why}; {BRANCH}'s tests ask for one ([executor] docker = true)"
            )),
            "{out}"
        );
        assert!(!out.contains("running the checks"), "{out}");
        assert!(f.world.requests().is_empty(), "nothing runs");
        assert_eq!(f.world.results_log(), "", "nothing is recorded");
    }
    let (code, out) = exec(&f, &["--", "true"]);
    assert_eq!(code, LANDED, "{out}");
}

/// A host that cannot keep its credentials from a run runs nothing of a
/// session's, the branch's tests or a command after `--`, and says why
/// (`a-check-never-reaches-a-credential-of-its-host@5f51beec0f93`).
#[test]
fn exec_runs_nothing_on_a_host_that_cannot_hold_a_run() {
    let f = setup(POLICY);
    work(&f, &[("a/lib", Some("2"))]);
    let why = "this computer cannot keep its credentials from the checks, so it runs none";
    f.world.unheld(Some(why));
    for args in [&[][..], &["--", "true"]] {
        let (code, out) = exec(&f, args);
        assert_eq!(code, CONFLICT, "{out}");
        assert_eq!(out, format!("refused: {why}\n"));
        assert!(f.world.requests().is_empty(), "nothing runs");
        assert_eq!(f.world.results_log(), "", "nothing is recorded");
    }
    f.world.unheld(None);
    let (code, out) = exec(&f, &["--", "true"]);
    assert_eq!(code, LANDED, "{out}");
}

/// A test that says docker is down: the engine is read from the host after
/// the run, and never from what a check printed; while the engine answers
/// then, a check's fail is recorded under its key beside the pass.
#[test]
fn a_check_that_fails_while_the_engine_answers_is_recorded_as_failed() {
    let f = setup(&format!("{POLICY}\n[executor]\ndocker = true\n"));
    f.world.fails_with("a:test", "a/lib", "broken");
    work(&f, &[("a/lib", Some("broken")), ("b/lib", Some("2"))]);
    let (code, out) = exec(&f, &[]);
    assert_eq!(code, FAILED, "{out}");
    assert!(out.contains("failed: a:test"), "{out}");
    assert!(!out.contains("could not run"), "{out}");
    assert!(!f.world.engine_looks().is_empty(), "the engine was read");
    assert_eq!(
        recorded(&f),
        [
            ("a:test".to_string(), Outcome::Fail),
            ("b:test".to_string(), Outcome::Pass)
        ]
    );
}

/// A test that says the host was switched
/// (`a-run-the-hosts-system-switched-under-has-no-outcome`): the host's
/// system is read from its link after the run, and never from what a check
/// printed; while it stood, a check's fail is recorded under its key.
#[test]
fn a_check_that_fails_while_the_system_stood_is_recorded_as_failed() {
    let f = setup(POLICY);
    f.world.nix_system(Some("/nix/store/aaa-darwin-system"));
    f.world.fails_with("a:test", "a/lib", "broken");
    work(&f, &[("a/lib", Some("broken")), ("b/lib", Some("2"))]);
    let (code, out) = exec(&f, &[]);
    assert_eq!(code, FAILED, "{out}");
    assert!(out.contains("failed: a:test"), "{out}");
    assert!(!out.contains("could not run"), "{out}");
    assert!(!f.world.system_looks().is_empty(), "the system was read");
    assert_eq!(
        recorded(&f),
        [
            ("a:test".to_string(), Outcome::Fail),
            ("b:test".to_string(), Outcome::Pass)
        ]
    );
}

/// The store refuses the event of an agent's own run: the command says so in
/// the store's words, and its exit is that of the checks, passed or failed.
/// Once the store takes events again, the same run is recorded.
#[test]
fn a_run_that_the_store_refuses_ends_as_its_checks_did() {
    let refused = "not recorded: the disk is full\n";
    for (outcome, exit) in [(Outcome::Pass, LANDED), (Outcome::Fail, FAILED)] {
        let f = setup(POLICY);
        work(&f, &[("a/lib", Some("2"))]);
        if outcome == Outcome::Fail {
            f.world.fails_with("a:test", "a/lib", "2");
        }
        f.world.refuse_facts(Some("the disk is full"));
        let (code, out) = exec(&f, &[]);
        assert_eq!(code, exit, "{out}");
        assert!(out.contains(refused), "{out}");
        assert!(!out.contains("recorded 1 result"), "{out}");
        assert_eq!(recorded(&f), []);

        // Nothing proves a pass that the runner kept, so the check runs again.
        f.world.refuse_facts(None);
        let (code, out) = exec(&f, &[]);
        assert_eq!(code, exit, "{out}");
        assert_eq!(recorded(&f), [("a:test".to_string(), outcome)]);
    }
}

/// `a-keys-results-are-weighed-only-under-one-grant`: a pass is recorded under
/// one grant, and the host's executor then has another. The check runs again,
/// its pass is recorded beside the old one, and the next replay counts.
#[test]
fn a_pass_under_a_new_grant_is_recorded_beside_the_old() {
    let f = setup(POLICY);
    work(&f, &[("a/lib", Some("2"))]);
    f.world.grant(Some("open:1"));
    exec(&f, &[]);
    f.world.grant(Some("open:2"));
    let (code, out) = exec(&f, &[]);
    assert_eq!(code, LANDED, "{out}");
    assert!(out.contains("running them again"), "{out}");
    assert!(out.contains("recorded 1 result under its key"), "{out}");
    let pass = ("a:test".to_string(), Outcome::Pass);
    assert_eq!(recorded(&f), [pass.clone(), pass]);

    let (code, out) = exec(&f, &[]);
    assert_eq!(code, LANDED, "{out}");
    assert!(!out.contains("running them again"), "{out}");
}

/// The store cannot say what it holds when the run ends: what the checks
/// found is told, and the command says why nothing was recorded.
#[test]
fn a_run_whose_store_cannot_be_read_ends_as_its_checks_did() {
    let f = setup(POLICY);
    work(&f, &[("a/lib", Some("2"))]);
    f.world.fail_results(Some("the store is locked"));
    let (code, out) = exec(&f, &[]);
    assert_eq!(code, LANDED, "{out}");
    assert!(out.contains("passed: 1 task\n"), "{out}");
    assert!(out.contains("not recorded: the store is locked\n"), "{out}");
    assert_eq!(recorded(&f), []);
}

/// `a-replay-counts-only-through-a-trusted-pass-for-its-key`: nothing proves a
/// replay while the store cannot be read, so the check runs, and what it then
/// gives is its outcome.
#[test]
fn a_replay_that_the_store_cannot_prove_is_no_pass() {
    let f = setup(POLICY);
    work(&f, &[("a/lib", Some("2"))]);
    let (code, out) = exec(&f, &[]);
    assert_eq!(code, LANDED, "{out}");
    f.world.fail_results(Some("the store is locked"));
    f.world.fails_with("a:test", "a/lib", "2");
    let (code, out) = exec(&f, &[]);
    assert!(out.contains("running them again"), "{out}");
    assert!(out.contains("failed: a:test\n"), "{out}");
    assert_eq!(code, FAILED, "{out}");
}

/// One event holds 200 checks at most. Where the store takes the first event
/// of a longer run and refuses the next, the command says how much stands.
#[test]
fn a_run_recorded_in_part_says_so() {
    let f = setup(POLICY);
    for n in 0..201 {
        f.world.task(&format!("a:{n:03}"), "a/");
    }
    work(&f, &[("a/lib", Some("2"))]);
    f.world.refuses_events(Some(
        |e| matches!(e, sluice_events::Event::AgentRunFinished(e) if e.check_results.len() < 200),
    ));
    let (code, out) = exec(&f, &[]);
    assert_eq!(code, LANDED, "{out}");
    let told = "not all recorded, 200 results stand: the store refused an event: it is too large\n";
    assert!(out.contains(told), "{out}");
    assert_eq!(recorded(&f).len(), 200);
}

/// What a command said, readable while it goes on, and what is done once it
/// said that it runs replays again.
struct Told {
    said: Arc<Mutex<Vec<u8>>>,
    again: Box<dyn Fn()>,
}

impl std::io::Write for Told {
    fn write(&mut self, bytes: &[u8]) -> std::io::Result<usize> {
        self.said.lock().unwrap().extend(bytes);
        if String::from_utf8_lossy(bytes).contains("running them again") {
            (self.again)();
        }
        Ok(bytes.len())
    }

    fn flush(&mut self) -> std::io::Result<()> {
        Ok(())
    }
}

/// The checks of `unit/a`, where `a:test` has a pass under another grant alone
/// and `b:test` never ran: the first is replayed and runs again.
fn with_a_replay_and_a_run() -> Arc<Fakes> {
    let f = setup(POLICY);
    work(&f, &[("a/lib", Some("2"))]);
    f.world.grant(Some("open:1"));
    exec(&f, &[]);
    f.world.grant(Some("open:2"));
    work(&f, &[("a/lib", Some("2")), ("b/lib", Some("2"))]);
    Arc::new(f)
}

/// `sluice exec` in `unit/a`, pausing as `pause` says, and doing `again` once
/// it says that it runs replays again.
fn exec_told(
    f: &Fakes,
    pause: &dyn Pause,
    said: &Arc<Mutex<Vec<u8>>>,
    again: impl Fn() + 'static,
) -> i32 {
    let host = support::FakeHost::new(f.world.clone(), 0);
    let cli = Cli::try_parse_from(["sluice", "exec", BRANCH, "--worktree", "unit/a"]).unwrap();
    let mut told = Told {
        said: said.clone(),
        again: Box::new(again),
    };
    run(
        cli,
        f.seams(),
        &host,
        &host,
        &(),
        &f.clock,
        pause,
        &mut told,
    )
    .unwrap()
}

/// The store takes nothing while its cloud is away, for however long that is.
/// What the checks found is told and left on the worktree before the store is
/// given anything, that of the run before the run again too.
#[test]
fn what_the_checks_found_is_told_before_the_store_is_given_it() {
    let f = with_a_replay_and_a_run();
    let said: Arc<Mutex<Vec<u8>>> = Arc::default();
    let given = Arc::new(Mutex::new(Vec::new()));
    let (world, seen, notes) = (f.clone(), said.clone(), given.clone());
    f.world.before_facts(move || {
        let said = String::from_utf8(seen.lock().unwrap().clone()).unwrap();
        let places = sluice_seams::Checkout::session_places(&world.checkout).unwrap();
        let last = places[0].last_result.as_ref().map(|l| l.outcome);
        notes.lock().unwrap().push((said, last));
    });
    let code = exec_told(&f, &rounds(), &said, || ());
    assert_eq!(code, LANDED);
    let given = given.lock().unwrap();
    assert_eq!(given.len(), 2, "{given:?}");
    for (said, last) in given.iter() {
        assert!(said.contains("passed: 2 tasks\n"), "{said}");
        assert_eq!(*last, Some(sluice_seams::RunOutcome::Pass));
    }
    let said = String::from_utf8(said.lock().unwrap().clone()).unwrap();
    assert!(
        said.contains("recorded 2 results under their keys"),
        "{said}"
    );
    let places = sluice_seams::Checkout::session_places(&f.checkout).unwrap();
    assert!(places[0].last_result.as_ref().unwrap().recorded);
}

/// The run again of a replay is stopped: what the run before it ran itself is
/// recorded all the same, and the worktree's last result says that it stopped.
#[test]
fn a_stopped_run_again_leaves_what_the_run_before_it_ran() {
    let f = with_a_replay_and_a_run();
    let said: Arc<Mutex<Vec<u8>>> = Arc::default();
    let stop = Rounds {
        n: Cell::new(0),
        rounds: 0,
    };
    let world = f.world.clone();
    let code = exec_told(&f, &stop, &said, move || world.hold_runs(true));
    let said = String::from_utf8(said.lock().unwrap().clone()).unwrap();
    assert_eq!(code, STOPPED, "{said}");
    assert!(said.contains("stopped: the run again was ended"), "{said}");
    let pass = |task: &str| (task.to_string(), Outcome::Pass);
    assert_eq!(recorded(&f), [pass("a:test"), pass("b:test")]);
    let places = sluice_seams::Checkout::session_places(&f.checkout).unwrap();
    let last = places[0].last_result.as_ref().unwrap();
    assert_eq!(last.outcome, sluice_seams::RunOutcome::Stopped);
}

/// A pause whose caller stops as soon as it may be answered.
struct Parts {
    answer: std::sync::mpsc::Sender<sluice::host_process::protocol::Output>,
    did: Cell<bool>,
}

impl Pause for Parts {
    fn pause(&self) -> bool {
        true
    }

    fn may_part(&self, answer: sluice::host_process::protocol::Output) {
        self.answer.send(answer).unwrap();
        self.did.set(true);
    }

    fn parted(&self) -> bool {
        self.did.get()
    }
}

/// The store does not answer when the checks have ended, and the caller stops:
/// its answer is there while the store still holds the command, with the exit
/// of the checks and, under `--json`, their document. The results are recorded
/// once the store takes them, and the worktree is left as it is by then.
#[test]
fn a_caller_that_stops_while_the_store_is_away_has_the_checks_exit() {
    let wait = std::time::Duration::from_secs(20);
    for (outcome, exit) in [(Outcome::Pass, LANDED), (Outcome::Fail, FAILED)] {
        let f = Arc::new(setup(POLICY));
        work(&f, &[("a/lib", Some("2"))]);
        if outcome == Outcome::Fail {
            f.world.fails_with("a:test", "a/lib", "2");
        }
        let (cloud, away) = std::sync::mpsc::channel::<()>();
        let away = Mutex::new(away);
        f.world.before_facts(move || {
            let _ = away.lock().unwrap().recv();
        });
        let (answer, answered) = std::sync::mpsc::channel();
        let on = f.clone();
        let command = std::thread::spawn(move || {
            let host = support::FakeHost::new(on.world.clone(), 0);
            let args = ["sluice", "exec", BRANCH, "--worktree", "unit/a"];
            let args = args.into_iter().chain(["--json", "--release"]);
            let cli = Cli::try_parse_from(args).unwrap();
            let pause = Parts {
                answer,
                did: Cell::new(false),
            };
            let mut out = Vec::new();
            let ended = run(
                cli,
                on.seams(),
                &host,
                &host,
                &(),
                &on.clock,
                &pause,
                &mut out,
            );
            assert!(ended.unwrap_err().is::<sluice::exec::Parted>());
            assert!(out.is_empty(), "nothing more is said");
        });
        let given = answered.recv_timeout(wait).expect("answered");
        assert!(!command.is_finished(), "the store holds it still");
        assert_eq!(recorded(&f), []);
        assert_eq!(given.code, exit);
        let doc = json(&given.stdout);
        assert_eq!(doc["exit"], exit, "{doc}");
        assert_eq!(doc["tasks"][0]["recorded"], false, "{doc}");
        let words = doc["not_recorded_yet"].as_str().unwrap();
        assert!(words.starts_with("not recorded yet: "), "{words}");
        assert!(words.contains("the worktree is not released"), "{words}");

        cloud.send(()).unwrap();
        command.join().unwrap();
        assert_eq!(recorded(&f), [("a:test".to_string(), outcome)]);
        assert!(f.world.session_releases().is_empty());
        let places = sluice_seams::Checkout::session_places(&f.checkout).unwrap();
        assert!(!places[0].last_result.as_ref().unwrap().recorded);
    }
}

/// Ctrl-C on a session's checks, or a client killed while its checks run,
/// exec's part: a run stopped while it goes, as `sluice host` stops it when
/// its client's side closes or its client is gone, is ended, its slot given
/// back, nothing recorded, and the worktree's last result says that it
/// stopped. The host's part is `host_process::commands`'s units.
#[test]
fn a_stopped_run_is_ended_and_left_on_the_worktree_as_stopped() {
    let f = setup(POLICY);
    f.world.hold_runs(true);
    work(&f, &[("a/lib", Some("2"))]);
    let stop = Rounds {
        n: Cell::new(0),
        rounds: 0,
    };
    let (code, out) = exec_with(&f, &stop, &[]);
    assert_eq!(code, STOPPED, "{out}");
    assert!(
        out.ends_with("stopped: the run was ended; nothing recorded\n"),
        "{out}"
    );
    assert_eq!(f.world.results_log(), "");
    assert!(f.world.events().is_empty(), "{:?}", f.world.events());
    assert_eq!(
        sluice_seams::Tests::running(&f.tests).unwrap().sessions,
        0,
        "the run's slot is held"
    );
    let cli = Cli::try_parse_from(["sluice", "status", "--json"]).unwrap();
    let mut out = Vec::new();
    let host = support::FakeHost::new(f.world.clone(), 0);
    let pause = Rounds {
        n: Cell::new(0),
        rounds: 0,
    };
    run(cli, f.seams(), &host, &(), &(), &f.clock, &pause, &mut out).unwrap();
    let doc = json(&String::from_utf8(out).unwrap());
    let last = doc["worktrees"]
        .as_array()
        .and_then(|w| w.iter().find(|w| w["worktree"] == "unit/a"))
        .map(|w| w["last_result"].clone())
        .unwrap_or_else(|| panic!("no unit/a in {doc}"));
    assert_eq!(last["outcome"], "stopped", "{doc}");
}

/// `main` kept on `origin` under `policy`, its records there, holding
/// `a/lib`, read by the check `a:test`, and the worktree `unit/a` holding
/// a change of `a/lib` on it; this host on `os`/`arch`, signing as
/// `signer`.
fn signed_on_origin(
    policy: &str,
    signer: &str,
    (os, arch): (&str, &str),
) -> (Fakes, support::FakeHost) {
    let f = Fakes::new();
    let r1 = f
        .world
        .init("main", &[(".config/sluice.toml", policy), ("a/lib", "1")]);
    f.world.task("a:test", "a/");
    f.world.on_remote("main");
    f.world.platform(os, arch);
    f.world.signs_as(signer);
    let head = f.world.work(&r1, &[("a/lib", Some("2"))]);
    f.world.session("unit/a", "agent-a", &head);
    let mut host = support::FakeHost::new(f.world.clone(), 0);
    host.peer.signer = Some(signer.into());
    (f, host)
}

/// `a-host-where-agents-run-checks-signs-for-its-own-system@17a997c1608a`:
/// on a host signing as a signer `main` trusts with `systems = []`, the
/// checks are refused, nothing run or recorded, saying so and what to
/// change, and with `--json` in one error document; a command after `--`
/// runs and records nothing.
#[test]
fn exec_refuses_the_checks_of_a_host_whose_signer_claims_no_system() {
    let policy = "[branches.main]\nrequired = [\"#gate\"]\ntrust = [\"lead\"]\n\
                  remote = \"origin\"\n\n[signers.lead]\nssh = \"lead ssh-ed25519 AAAA\"\n\
                  systems = []\n";
    let (f, host) = signed_on_origin(policy, "lead", ("linux", "x86_64"));
    let words = "this host signs as lead, which main's policy lets claim no system \
                 (systems = []), so main's gate would count none of its passes; a host where \
                 agents run their checks signs as a signer that names its system \
                 ([signing] signer)";
    let (code, out) = exec_on(&f, &host, &rounds(), "main", &[]);
    assert_eq!(code, CONFLICT, "{out}");
    assert_eq!(out, format!("refused: {words}\n"));
    assert!(f.world.requests().is_empty(), "nothing runs");
    assert_eq!(f.world.results_log(), "", "nothing is recorded");

    let (code, out) = exec_on(&f, &host, &rounds(), "main", &["--json"]);
    assert_eq!(code, CONFLICT, "{out}");
    let doc = json(&out);
    assert_eq!(doc["error"]["kind"], "refused", "{out}");
    assert_eq!(doc["error"]["message"], words, "{out}");

    let (code, out) = exec_on(&f, &host, &rounds(), "main", &["--", "true"]);
    assert_eq!(code, LANDED, "{out}");
    assert_eq!(f.world.requests().len(), 1, "the command ran");
    assert_eq!(f.world.results_log(), "", "nothing is recorded");
}

/// `a-host-where-agents-run-checks-signs-for-its-own-system@17a997c1608a`:
/// on a macOS host signing as a signer `main` trusts whose `systems` name
/// only `linux-x64`, the checks are refused, nothing run or recorded,
/// naming what the signer may claim, this host's system and what to change.
#[test]
fn exec_refuses_the_checks_of_a_host_whose_signer_names_another_system() {
    let policy = "[branches.main]\nrequired = [\"#gate\"]\ntrust = [\"box\"]\n\
                  remote = \"origin\"\n\n[signers.box]\nssh = \"box ssh-ed25519 AAAA\"\n\
                  systems = [\"linux-x64\"]\n\n[systems]\n\
                  linux-x64 = { os = \"linux\", arch = \"x86_64\" }\n\
                  macos-arm64 = { os = \"macos\", arch = \"aarch64\" }\n";
    let (f, host) = signed_on_origin(policy, "box", ("macos", "aarch64"));
    let (code, out) = exec_on(&f, &host, &rounds(), "main", &[]);
    assert_eq!(code, CONFLICT, "{out}");
    assert_eq!(
        out,
        "refused: this host signs as box, which main's policy lets claim only linux-x64, \
         not macos-arm64, the system this host is, so main's gate would count none of its \
         passes; name macos-arm64 in [signers.box] systems, or sign as a signer that names \
         it ([signing] signer)\n"
    );
    assert!(f.world.requests().is_empty(), "nothing runs");
    assert_eq!(f.world.results_log(), "", "nothing is recorded");
}

/// `a-pool-names-the-setup-of-its-machines`: a host's run keeps `[tests]
/// toolchain` where the branch's pool on GitHub names a setup, which only
/// that pool's runs enter.
#[test]
fn a_hosts_run_keeps_the_toolchain_where_its_pool_names_a_setup() {
    let policy = "[tests]\nrunner = \"fake\"\ntoolchain = [\"devenv\", \"print-dev-env\"]\n\n\
                  [branches.main]\nrequired = [\"#gate\"]\ntrust = [\"box\", \"github\"]\n\
                  remote = \"origin\"\n\n[signers.box]\nssh = \"box ssh-ed25519 AAAA\"\n\
                  systems = [\"linux-x64\"]\n\n[signers.github]\n\
                  github = { workflow = \".github/workflows/sluice.yml\", ref = \"refs/heads/main\" }\n\n\
                  [pools.github]\ngithub = { workflow = \".github/workflows/sluice.yml\" }\n\
                  signer = \"github\"\nrunners = { macos-arm64 = \"macos-15\" }\nsetup = \"proto\"\n\n\
                  [systems]\nlinux-x64 = { os = \"linux\", arch = \"x86_64\" }\n\
                  macos-arm64 = { os = \"macos\", arch = \"aarch64\" }\n";
    let (f, host) = signed_on_origin(policy, "box", ("linux", "x86_64"));
    let written = workflows::pool_of(policy).unwrap().files();
    for (name, text) in &written {
        let path = format!("{}/{name}", workflows::DIR);
        f.world.hand_commit("main", &[(&path, Some(text))]);
    }
    let (code, out) = exec_on(&f, &host, &rounds(), "main", &[]);
    assert_eq!(code, LANDED, "{out}");
    let requests = f.world.requests();
    let run = requests.last().expect("the checks ran");
    assert_eq!(
        run.tests.get("toolchain"),
        Some(&sluice_seams::Setting::List(vec![
            "devenv".into(),
            "print-dev-env".into()
        ])),
        "the host's run is equipped with [tests] toolchain"
    );
}
