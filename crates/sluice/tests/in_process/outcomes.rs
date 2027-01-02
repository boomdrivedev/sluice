//! A submission's outcome as its reader is handed it
//! (`an-outcome-is-owed-to-the-entrys-work-until-its-reader-confirms`),
//! over the fakes: `sluice inbox`, `sluice confirm`, a wait's
//! hand-over and a status's `delivery`, in the words and documents the
//! commands give. A session whose agent the fakes deliver nothing to
//! stands for one in no pane; one they deliver to, for one in a pane
//! that took the round's notice.

use crate::support;
use std::cell::Cell;
use std::time::Duration;

use clap::Parser;
use serde_json::Value;
use sluice::profiles::github::forge::Status;
use sluice::profiles::github::render;
use sluice::{run, Cli, Pause, CONFLICT, FAILED, INTERNAL, LANDED, WAITING};
use sluice_core::policy::POLICY_PATH;
use sluice_fakes::Fakes;

const BRANCH: &str = "bolt/x";

const POLICY: &str = "[branches.\"bolt/*\"]\nrequire = [\"#gate\"]\ntrust = [\"open\"]\n";

thread_local! {
    /// How long this test's host owes an outcome once recorded, the
    /// host's `[deliveries] expire_after`.
    static SPAN: Cell<Duration> = const { Cell::new(sluice_core::EXPIRE_AFTER) };
}

/// From now, this test's host owes an outcome for `span` once recorded.
fn owing_for(span: Duration) {
    SPAN.with(|s| s.set(span));
}

struct Rounds(Cell<usize>);

impl Pause for Rounds {
    fn pause(&self) -> bool {
        self.0.set(self.0.get() + 1);
        assert!(self.0.get() < 50, "waited too long");
        true
    }
}

/// `bolt/x` gated on one task over `src/`, which fails on a file named
/// `broken`.
fn setup() -> Fakes {
    let f = Fakes::new();
    f.world
        .init(BRANCH, &[(POLICY_PATH, POLICY), ("src/lib", "lib")]);
    f.world.task("src:test", "src/");
    f.world
        .fails_when("src:test", |t| t.contains_key("src/broken"));
    f
}

/// `sluice <args>` over the fakes: its exit and what it said.
fn sluice(f: &Fakes, args: &[&str]) -> (i32, String) {
    let cli = Cli::try_parse_from(std::iter::once("sluice").chain(args.iter().copied())).unwrap();
    let mut out = Vec::new();
    let code = run(
        cli,
        f.seams(),
        &{
            let mut host = support::FakeHost::new(f.world.clone(), 0);
            // This host's outcomes owed for the span set.
            host.peer.expire_after = SPAN.with(Cell::get);
            host
        },
        &(),
        &(),
        &f.clock,
        &Rounds(Cell::new(0)),
        &mut out,
    )
    .unwrap();
    (code, String::from_utf8(out).unwrap())
}

fn json(out: &str) -> Value {
    serde_json::from_str(out).unwrap_or_else(|e| panic!("{e}: {out}"))
}

/// A session `unit/<name>` whose agent is its branch, its head one commit
/// writing `src/<file>`. Its agent takes no notice, as one in no pane.
fn session(f: &Fakes, name: &str, file: &str) -> String {
    let worktree = format!("unit/{name}");
    let head = f.world.work(
        &f.world.tip(BRANCH),
        &[(&format!("src/{file}"), Some(name))],
    );
    f.world.session(&worktree, &worktree, &head);
    f.world.not_delivering(&worktree);
    worktree
}

/// [`session`], its agent taking the round's notice, as one in a pane.
fn in_a_pane(f: &Fakes, name: &str, file: &str) -> String {
    let worktree = format!("unit/{name}");
    let head = f.world.work(
        &f.world.tip(BRANCH),
        &[(&format!("src/{file}"), Some(name))],
    );
    f.world.session(&worktree, &worktree, &head);
    worktree
}

/// A `--no-wait` submit from `worktree`: its number.
fn submit(f: &Fakes, worktree: &str) -> u64 {
    let (code, out) = sluice(
        f,
        &[
            "submit",
            BRANCH,
            "--worktree",
            worktree,
            "--no-wait",
            "--json",
        ],
    );
    assert_eq!(code, 0, "{out}");
    json(&out)["id"].as_u64().unwrap()
}

fn status(f: &Fakes, id: u64) -> Value {
    let (code, out) = sluice(f, &["status", &id.to_string(), "--json"]);
    assert_eq!(code, 0, "{out}");
    json(&out)
}

/// Rounds of `bolt/x` until submission `id` is decided, and one more.
fn decide(f: &Fakes, id: u64) -> Value {
    for _ in 0..20 {
        sluice(f, &["step", BRANCH]);
        let state = status(f, id)["state"].as_str().unwrap_or("").to_string();
        if ["landed", "failed", "conflict"].contains(&state.as_str()) {
            sluice(f, &["step", BRANCH]);
            return status(f, id);
        }
    }
    panic!("never decided: {}", status(f, id));
}

/// The ways each hand-over of submission `n`'s outcome took.
fn handed(f: &Fakes, n: u64) -> Vec<String> {
    status(f, n)["delivery"]["handed"]
        .as_array()
        .map(|all| {
            all.iter()
                .map(|h| h["by"].as_str().unwrap_or_default().to_string())
                .collect()
        })
        .unwrap_or_default()
}

fn inbox(f: &Fakes, worktree: &str, args: &[&str]) -> (i32, String) {
    let mut a = vec!["inbox", "--worktree", worktree];
    a.extend(args);
    sluice(f, &a)
}

fn confirm(f: &Fakes, worktree: &str, args: &[&str]) -> (i32, String) {
    let mut a = vec!["confirm", "--worktree", worktree];
    a.extend(args);
    sluice(f, &a)
}

/// Each outcome collected is handed over and stays owed: under `--json`,
/// one document of the records handed over, each with its `delivery` as the
/// run leaves it, and no `delivered`; collected again, the same record,
/// until it is confirmed, then none
/// (`an-outcome-is-owed-to-the-entrys-work-until-its-reader-confirms`).
#[test]
fn inbox_json_lists_each_record_until_it_is_confirmed() {
    let f = setup();
    let a = session(&f, "a", "a");
    let n = submit(&f, &a);
    decide(&f, n);
    for times in 1..=2 {
        let (code, out) = inbox(&f, &a, &["--json"]);
        assert_eq!(code, 0, "{out}");
        let v = json(&out);
        let outcomes = v["outcomes"].as_array().unwrap();
        assert_eq!(outcomes.len(), 1, "{v}");
        assert_eq!(outcomes[0]["id"], n);
        assert_eq!(outcomes[0]["state"], "landed");
        assert!(outcomes[0].get("delivered").is_none(), "{v}");
        assert!(outcomes[0].get("delivered_to").is_none(), "{v}");
        let delivery = &outcomes[0]["delivery"];
        assert_eq!(delivery["key"], format!("{n}:landed").as_str(), "{v}");
        assert_eq!(delivery["state"], "owed", "{v}");
        assert_eq!(delivery["handed"].as_array().unwrap().len(), times, "{v}");
        assert_eq!(
            delivery["handed"],
            status(&f, n)["delivery"]["handed"],
            "{v}"
        );
        assert!(v.get("unread").is_none(), "{v}");
    }
    let (code, out) = confirm(&f, &a, &[&format!("{n}:landed")]);
    assert_eq!(code, 0, "{out}");
    let (code, out) = inbox(&f, &a, &["--json"]);
    assert_eq!(code, 0, "{out}");
    assert_eq!(json(&out), serde_json::json!({ "outcomes": [] }));
}

/// A notice already pushed, and a new outcome with an older one owed:
/// `sluice inbox --new` hands over only what no way has handed its reader:
/// nothing of a landing the round pushed into the worktree's pane; and,
/// once a plain collect has handed that landing over by `inbox`, the
/// worktree's next blame alone.
#[test]
fn inbox_new_hands_over_only_what_no_way_has_handed_over() {
    let f = setup();
    let a = in_a_pane(&f, "a", "a");
    let n = submit(&f, &a);
    assert_eq!(decide(&f, n)["state"], "landed");
    assert_eq!(handed(&f, n), ["notice"]);

    let (code, out) = inbox(&f, &a, &["--new"]);
    assert_eq!((code, out.as_str()), (0, ""));
    assert_eq!(handed(&f, n), ["notice"]);

    let (code, out) = inbox(&f, &a, &[]);
    assert_eq!(code, 0, "{out}");
    assert_eq!(handed(&f, n), ["notice", "inbox"]);

    let head = f
        .world
        .work(&f.world.tip(BRANCH), &[("src/broken", Some("x"))]);
    f.world.session(&a, &a, &head);
    f.world.not_delivering(&a);
    let m = submit(&f, &a);
    assert_eq!(decide(&f, m)["state"], "failed");
    assert!(handed(&f, m).is_empty(), "{}", status(&f, m));
    let (code, said) = inbox(&f, &a, &["--new"]);
    assert_eq!(code, 0, "{said}");
    assert!(
        said.lines()
            .next()
            .unwrap_or_default()
            .contains(&format!("#{m} failed")),
        "{said}"
    );
    assert!(!said.contains(&format!("#{n} landed")), "{said}");
    assert_eq!(
        said.lines().last(),
        Some(format!("Confirm it once you have acted on it: sluice confirm {m}:failed").as_str()),
        "{said}"
    );
    assert_eq!(handed(&f, m), ["inbox"]);
    assert_eq!(handed(&f, n), ["notice", "inbox"]);
}

/// A blame is delivered with its failed checks and logs: a blame is
/// collected naming its failed check, then in the words `sluice wait`
/// reports it with, then the line naming its key. Its wait is read from no
/// worktree, so it hands nothing over before the collect.
#[test]
fn inbox_delivers_a_blame_as_sluice_wait_reports_it() {
    let f = setup();
    let b = session(&f, "b", "broken");
    let n = submit(&f, &b);
    assert_eq!(decide(&f, n)["state"], "failed");
    let (code, waited) = sluice(&f, &["wait", &n.to_string()]);
    assert_eq!(code, FAILED, "{waited}");
    assert!(handed(&f, n).is_empty(), "{}", status(&f, n));

    let (code, said) = inbox(&f, &b, &[]);
    assert_eq!(code, 0, "{said}");
    let (first, rest) = said.split_once('\n').unwrap();
    for word in [&format!("#{n}") as &str, "failed", "src:test"] {
        assert!(first.contains(word), "{word} not in {said}");
    }
    assert_eq!(
        rest,
        format!("{waited}Confirm it once you have acted on it: sluice confirm {n}:failed\n")
    );
    assert_eq!(handed(&f, n), ["inbox"]);
}

/// What a failed check printed last is handed over with its blame: the
/// `notice` of `sluice inbox --json` and of `sluice wait --json` ends with
/// it, and a wait's words do. The status, the read past a position and the
/// stored delivery keep the one line, and so do all of them where the
/// output is not on this computer.
#[test]
fn a_blame_is_handed_over_with_what_its_check_printed() {
    support::in_kit(|kit| {
        let f = setup();
        f.world
            .keeps_outputs_in(&kit.state().join("outputs").display().to_string());
        let b = session(&f, "b", "broken");
        let n = submit(&f, &b);
        let failed = decide(&f, n);
        let line =
            format!("[sluice] #{n} failed on {BRANCH}: src:test. sluice wait {n} shows why.");
        assert_eq!(failed["notice"], line.as_str(), "{failed}");
        let elsewhere = collected_one(&f, &b, &["--json"]);
        assert_eq!(elsewhere["notice"], line.as_str(), "{elsewhere}");

        let at = std::path::PathBuf::from(failed["failed"][0]["log"].as_str().unwrap());
        std::fs::create_dir_all(at.parent().unwrap()).unwrap();
        std::fs::write(&at, "checking\ngreeting: no name given\n").unwrap();
        let printed = "The end of what src:test printed:\nchecking\ngreeting: no name given";
        let told = format!("{line}\n{printed}");
        let (_, out) = inbox(&f, &b, &["--json"]);
        assert_eq!(json(&out)["outcomes"][0]["notice"], told.as_str(), "{out}");
        let (code, out) = sluice(&f, &["wait", &n.to_string(), "--json"]);
        assert_eq!(code, FAILED, "{out}");
        assert_eq!(json(&out)["notice"], told.as_str(), "{out}");
        let (code, out) = sluice(&f, &["wait", &n.to_string()]);
        assert_eq!(code, FAILED, "{out}");
        assert!(out.ends_with(&format!("{printed}\n")), "{out}");

        assert_eq!(status(&f, n)["notice"], line.as_str());
        let (_, out) = sluice(&f, &["outcomes", "--json"]);
        assert_eq!(json(&out)["outcomes"][0]["notice"], line.as_str(), "{out}");
    });
}

/// Another worktree's outcomes are not delivered: another
/// worktree's outcome is not this session's to collect, and stays
/// owed with no hand-over.
#[test]
fn inbox_delivers_nothing_of_another_worktrees_outcome() {
    let f = setup();
    let a = session(&f, "a", "a");
    let b = session(&f, "b", "b");
    let n = submit(&f, &a);
    decide(&f, n);
    let (code, out) = inbox(&f, &b, &[]);
    assert_eq!((code, out.as_str()), (0, ""));
    assert_eq!(status(&f, n)["delivery"]["state"], "owed");
    assert!(handed(&f, n).is_empty());
}

/// A waiting submit hands over its landing: a `sluice submit
/// --json` that waits and reports its landing hands it over by
/// `wait`, in the record it prints and in the branch's records, and
/// the landing stays owed, so a later collect in that worktree
/// hands it over again (`a-hand-over-confirms-nothing-by-itself`).
#[test]
fn a_waiting_submit_hands_its_landing_over_and_inbox_hands_it_over_again() {
    let f = setup();
    let a = session(&f, "a", "a");
    let (code, out) = sluice(&f, &["submit", BRANCH, "--worktree", &a, "--json"]);
    assert_eq!(code, LANDED, "{out}");
    let record = json(&out);
    assert_eq!(record["state"], "landed", "{record}");
    assert!(record.get("delivered").is_none(), "{record}");
    assert_eq!(record["delivery"]["state"], "owed", "{record}");
    assert_eq!(record["delivery"]["handed"][0]["by"], "wait", "{record}");
    let n = record["id"].as_u64().unwrap();
    assert_eq!(handed(&f, n), ["wait"]);
    let (code, out) = inbox(&f, &a, &["--json"]);
    assert_eq!(code, 0, "{out}");
    assert_eq!(json(&out)["outcomes"][0]["id"], n, "{out}");
    assert_eq!(handed(&f, n), ["wait", "inbox"]);
}

/// A wait that confirms on receipt: `sluice wait <id> --confirm` in the
/// submitting worktree, reporting a blame the rounds decided, hands it over
/// and confirms it there, and a later collect prints nothing
/// (`a-hand-over-confirms-nothing-by-itself`).
#[test]
fn a_wait_that_confirms_on_receipt_leaves_inbox_nothing() {
    let f = setup();
    let b = session(&f, "b", "broken");
    let n = submit(&f, &b);
    assert_eq!(decide(&f, n)["state"], "failed");
    let (code, out) = sluice(
        &f,
        &[
            "wait",
            &n.to_string(),
            "--worktree",
            &b,
            "--confirm",
            "--json",
        ],
    );
    assert_eq!(code, FAILED, "{out}");
    let record = json(&out);
    assert_eq!(record["delivery"]["state"], "done", "{record}");
    assert_eq!(handed(&f, n), ["wait"]);
    let (code, out) = inbox(&f, &b, &[]);
    assert_eq!((code, out.as_str()), (0, ""));
}

/// A wait on another's submission marks nothing: a blame waited on
/// from another worktree is reported and left owed, for its own
/// session to collect.
#[test]
fn a_wait_from_another_worktree_marks_nothing() {
    let f = setup();
    let a = session(&f, "a", "a");
    let b = session(&f, "b", "broken");
    let n = submit(&f, &b);
    assert_eq!(decide(&f, n)["state"], "failed");
    let (code, out) = sluice(&f, &["wait", &n.to_string(), "--worktree", &a, "--json"]);
    assert_eq!(code, FAILED, "{out}");
    let record = json(&out);
    assert!(record.get("delivered").is_none(), "{record}");
    assert_eq!(record["delivery"]["state"], "owed", "{record}");
    assert!(handed(&f, n).is_empty(), "{}", status(&f, n));
    let (_, out) = inbox(&f, &b, &["--json"]);
    assert_eq!(json(&out)["outcomes"][0]["id"], n, "{out}");
}

/// A wait reads an outcome already delivered: a landing the pane took and
/// its worktree confirmed is reported by a later wait in its worktree with
/// its delivery as it stood, and the wait records nothing.
#[test]
fn a_wait_reports_an_outcome_the_pane_took_as_it_stands() {
    let f = setup();
    let a = in_a_pane(&f, "a", "a");
    let n = submit(&f, &a);
    assert_eq!(decide(&f, n)["state"], "landed");
    assert_eq!(handed(&f, n), ["notice"]);
    let (code, out) = confirm(&f, &a, &[&format!("{n}:landed")]);
    assert_eq!(code, 0, "{out}");
    let stood = status(&f, n)["delivery"].clone();
    let (code, out) = sluice(&f, &["wait", &n.to_string(), "--worktree", &a, "--json"]);
    assert_eq!(code, LANDED, "{out}");
    assert_eq!(json(&out)["delivery"], stood, "{out}");
    assert_eq!(status(&f, n)["delivery"], stood);
}

/// A wait that runs out of time before its submission is decided marks
/// nothing, and the outcome, once decided, is collected still.
#[test]
fn a_wait_that_runs_out_of_time_marks_nothing() {
    let f = setup();
    let a = session(&f, "a", "a");
    let n = submit(&f, &a);
    f.world.hold_runs(true);
    let (code, out) = sluice(
        &f,
        &[
            "wait",
            &n.to_string(),
            "--worktree",
            &a,
            "--timeout",
            "1s",
            "--json",
        ],
    );
    assert_eq!(code, WAITING, "{out}");
    let record = json(&out);
    assert!(
        record["state"] == "queued" || record["state"] == "testing",
        "{record}"
    );
    assert!(record.get("delivery").is_none(), "{record}");
    f.world.hold_runs(false);
    f.world.complete_all();
    assert_eq!(decide(&f, n)["state"], "landed");
    assert!(handed(&f, n).is_empty(), "{}", status(&f, n));
    let (_, out) = inbox(&f, &a, &["--json"]);
    assert_eq!(json(&out)["outcomes"][0]["id"], n, "{out}");
}

/// A landing pushed and not confirmed, a landing confirmed and let go of,
/// and a queued submission: `sluice status <n> --json` gives a queued
/// submission no `delivery`; landed and pushed into its pane, its
/// `delivery` with its key, its number in the branch's feed, reader,
/// `owed`, times, the hand-over by `notice`, `confirmed` null and its
/// reader not known, and no `delivered`; confirmed, `done` with its time;
/// moved to the finished records by the branch's next write, given whole;
/// and a withdrawn submission none
/// (a-delivery-moves-to-the-finished-records-with-its-submission).
#[test]
fn status_json_gives_a_decided_submissions_delivery_and_none_before() {
    let f = setup();
    let a = in_a_pane(&f, "a", "a");
    let n = submit(&f, &a);
    let queued = status(&f, n);
    assert_eq!(queued["state"], "queued", "{queued}");
    assert!(queued.get("delivery").is_none(), "{queued}");
    assert_eq!(decide(&f, n)["state"], "landed");
    let key = format!("{n}:landed");
    let record = status(&f, n);
    let d = &record["delivery"];
    assert_eq!(d["key"], key.as_str(), "{record}");
    assert_eq!(d["number"], 1, "{record}");
    assert_eq!(d["reader"], "unit/a", "{record}");
    assert_eq!(d["state"], "owed", "{record}");
    assert!(d["recorded_at"].is_string(), "{record}");
    assert!(d["expires_at"].is_string(), "{record}");
    let handed = d["handed"].as_array().unwrap();
    assert_eq!(handed.len(), 1, "{record}");
    assert_eq!(handed[0]["by"], "notice", "{record}");
    assert!(handed[0]["at"].is_string(), "{record}");
    assert_eq!(d["confirmed"], Value::Null, "{record}");
    assert_eq!(d["known"], false, "{record}");
    assert!(record.get("delivered").is_none(), "{record}");
    assert!(record.get("delivered_to").is_none(), "{record}");

    let (code, out) = confirm(&f, &a, &[&key]);
    assert_eq!(code, 0, "{out}");
    let done = status(&f, n);
    assert_eq!(done["delivery"]["state"], "done", "{done}");
    assert!(done["delivery"]["confirmed"].is_string(), "{done}");
    assert_eq!(done["delivery"]["known"], true, "{done}");

    // The branch's next write, a submit's, moves the landing and its
    // delivery to the finished records, where a status gives it whole.
    let c = session(&f, "c", "c");
    let w = submit(&f, &c);
    let finished = status(&f, n);
    assert_eq!(finished["delivery"], done["delivery"], "{finished}");
    assert_eq!(finished["delivery"]["number"], 1, "{finished}");
    assert_eq!(finished["delivery"]["handed"], d["handed"], "{finished}");

    // Withdrawn by its worktree's next submission while queued.
    let head = f.world.work(&f.world.tip(BRANCH), &[("src/c", Some("c2"))]);
    f.world.session(&c, &c, &head);
    let again = submit(&f, &c);
    assert_ne!(again, w);
    let withdrawn = status(&f, w);
    assert_eq!(withdrawn["state"], "withdrawn", "{withdrawn}");
    assert!(withdrawn.get("delivery").is_none(), "{withdrawn}");
}

/// A second session of `worktree`, its head one more commit on the branch's
/// tip writing `src/<file>`, as its agent takes notices or not as before.
fn again(f: &Fakes, worktree: &str, file: &str) {
    let head = f.world.work(
        &f.world.tip(BRANCH),
        &[(&format!("src/{file}"), Some(file))],
    );
    f.world.session(worktree, worktree, &head);
}

/// The keys `sluice inbox --json` in `worktree` hands over.
fn inbox_keys(f: &Fakes, worktree: &str) -> Vec<String> {
    let (code, out) = inbox(f, worktree, &["--json"]);
    assert!(code == 0 || code == 3, "{out}");
    json(&out)["outcomes"]
        .as_array()
        .unwrap()
        .iter()
        .map(|o| o["delivery"]["key"].as_str().unwrap().to_string())
        .collect()
}

/// Confirming a later delivery confirms the earlier, since a later
/// confirmation passes an earlier delivery: `sluice confirm` moves its
/// reader's position in the store to that delivery, so it passes the
/// reader's earlier deliveries there, whatever their branch
/// (`a-reader-keeps-its-own-position`).
#[test]
fn confirming_a_later_delivery_confirms_the_earlier() {
    let f = setup();
    let a = session(&f, "a", "a");
    let first = submit(&f, &a);
    assert_eq!(decide(&f, first)["state"], "landed");
    again(&f, &a, "a2");
    let second = submit(&f, &a);
    assert_eq!(decide(&f, second)["state"], "landed");
    let (one, two) = (format!("{first}:landed"), format!("{second}:landed"));
    assert_eq!(inbox_keys(&f, &a), [one.clone(), two.clone()]);
    let d = status(&f, second)["delivery"].clone();
    assert!(
        d["number"].as_u64() > status(&f, first)["delivery"]["number"].as_u64(),
        "{d}"
    );

    let (code, out) = confirm(&f, &a, &[&two]);
    assert_eq!(code, 0, "{out}");
    assert!(out.contains(&format!("confirmed {two}")), "{out}");
    assert!(inbox_keys(&f, &a).is_empty());
    let passed = status(&f, first);
    assert_eq!(passed["delivery"]["state"], "done", "{passed}");
    assert!(passed["delivery"]["confirmed"].is_string(), "{passed}");
}

/// Confirmed twice, or a delivery a later confirmation passed: a `sluice
/// confirm` at or before its reader's position writes nothing, says
/// where the position stands, the key, branch and number of its delivery,
/// and exits 0 (`a-reader-keeps-its-own-position`).
#[test]
fn a_confirmation_at_or_before_the_position_says_where_it_stands() {
    use sluice_seams::State as _;
    let f = setup();
    let a = session(&f, "a", "a");
    let first = submit(&f, &a);
    decide(&f, first);
    again(&f, &a, "a2");
    let second = submit(&f, &a);
    decide(&f, second);
    let (one, two) = (format!("{first}:landed"), format!("{second}:landed"));
    let number = status(&f, second)["delivery"]["number"].as_u64().unwrap();
    let (code, out) = confirm(&f, &a, &[&two]);
    assert_eq!(code, 0, "{out}");
    let at = status(&f, second)["delivery"]["confirmed"]
        .as_str()
        .unwrap()
        .to_string();
    let version = f.state.read(BRANCH).unwrap().version;

    for key in [&two, &one] {
        let (code, out) = confirm(&f, &a, &[key]);
        assert_eq!(code, 0, "{out}");
        assert_eq!(
            out.trim_end(),
            format!(
                "{key} adds nothing: unit/a's position stands at {two} on {BRANCH}, \
                 number {number}, since {at}"
            )
        );
        let (code, out) = confirm(&f, &a, &[key, "--json"]);
        assert_eq!(code, 0, "{out}");
        let v = json(&out);
        assert_eq!(v["confirmed"][0]["first"], false, "{v}");
        assert_eq!(v["confirmed"][0]["position"]["key"], two.as_str(), "{v}");
        assert_eq!(v["confirmed"][0]["position"]["branch"], BRANCH, "{v}");
        assert_eq!(v["confirmed"][0]["position"]["number"], number, "{v}");
    }
    assert_eq!(
        f.state.read(BRANCH).unwrap().version,
        version,
        "nothing written"
    );
}

/// A landing confirmed, confirmed twice, another worktree's blame and a
/// removed worktree's blame: a worktree confirms its landing by its key,
/// and its inbox prints nothing of it then; confirmed again, it says when
/// it was and writes nothing; another worktree's blame is refused, naming
/// its reader, and stays owed until the operator confirms it
/// (`an-outcome-is-owed-to-the-entrys-work-until-its-reader-confirms`).
#[test]
fn confirm_confirms_a_landing_by_its_key_and_says_when_again() {
    let f = setup();
    let a = session(&f, "a", "a");
    let n = submit(&f, &a);
    decide(&f, n);
    let key = format!("{n}:landed");

    let (code, said) = confirm(&f, &a, &[&key]);
    assert_eq!(code, 0, "{said}");
    for word in [key.as_str(), &format!("#{n}"), BRANCH, "landed"] {
        assert!(said.contains(word), "{word} not in {said}");
    }
    assert_eq!(inbox(&f, &a, &[]), (0, String::new()));
    let record = status(&f, n);
    assert_eq!(record["delivery"]["state"], "done", "{record}");
    let at = record["delivery"]["confirmed"]
        .as_str()
        .unwrap_or_else(|| panic!("confirmed: {record}"))
        .to_string();

    // Confirmed twice.
    let (code, out) = confirm(&f, &a, &[&key, "--json"]);
    assert_eq!(code, 0, "{out}");
    let v = json(&out);
    assert_eq!(v["confirmed"][0]["key"], key.as_str(), "{v}");
    assert_eq!(v["confirmed"][0]["first"], false, "{v}");
    assert_eq!(v["confirmed"][0]["at"], at.as_str(), "{v}");
    assert_eq!(v["confirmed"][0]["position"]["key"], key.as_str(), "{v}");
    let (_, out) = confirm(&f, &a, &[&key]);
    assert_eq!(
        out.trim_end(),
        format!("{key} adds nothing: unit/a's position stands at {key} on {BRANCH}, number {}, since {at}", record["delivery"]["number"])
    );

    // Another worktree's blame.
    let b = session(&f, "b", "broken");
    let m = submit(&f, &b);
    assert_eq!(decide(&f, m)["state"], "failed");
    let blame = format!("{m}:failed");
    let (code, out) = confirm(&f, &a, &[&blame]);
    assert_eq!(code, CONFLICT, "{out}");
    assert!(out.contains("unit/b"), "{out}");
    assert!(out.contains("--as operator"), "{out}");
    assert_eq!(status(&f, m)["delivery"]["state"], "owed");
    let (code, out) = confirm(&f, &a, &[&blame, "--json"]);
    assert_eq!(code, CONFLICT, "{out}");
    let v = json(&out);
    assert_eq!(v["error"]["kind"], "refused", "{v}");
    assert_eq!(
        v["error"]["next"],
        serde_json::json!([format!("sluice confirm {blame} --as operator")]),
        "{v}"
    );

    // Confirmed by the operator for its own reader.
    let (code, out) = sluice(&f, &["confirm", &blame, "--as", "operator"]);
    assert_eq!(code, 0, "{out}");
    assert_eq!(status(&f, m)["delivery"]["state"], "done");

    // A key no branch holds.
    let (code, out) = confirm(&f, &a, &["99:landed"]);
    assert_eq!(code, FAILED, "{out}");
    assert!(out.contains("99:landed"), "{out}");
    assert!(out.contains("sluice inbox"), "{out}");
}

/// A confirmation's document, and a key no store holds is not found: under
/// `--json`, a first confirmation gives its key, branch, reader, time and
/// `first` true; a key no store holds is the error document, `not_found`,
/// naming `sluice inbox`, exit 1; several keys exit by the worst of them, a
/// refusal's 2 over a key not found; and while a store the host keeps does
/// not read, a key no store read holds exits 3, over a refusal, since
/// whether the key is there is not known.
#[test]
fn confirm_json_gives_a_first_confirmation_and_the_worst_of_its_exits() {
    let f = setup();
    let a = session(&f, "a", "a");
    let n = submit(&f, &a);
    decide(&f, n);
    let key = format!("{n}:landed");
    let (code, out) = confirm(&f, &a, &[&key, "--json"]);
    assert_eq!(code, 0, "{out}");
    let v = json(&out);
    let confirmed = v["confirmed"].as_array().unwrap();
    assert_eq!(confirmed.len(), 1, "{v}");
    assert_eq!(confirmed[0]["key"], key.as_str(), "{v}");
    assert_eq!(confirmed[0]["branch"], BRANCH, "{v}");
    assert_eq!(confirmed[0]["reader"], "unit/a", "{v}");
    assert!(confirmed[0]["at"].is_string(), "{v}");
    assert_eq!(confirmed[0]["first"], true, "{v}");

    let (code, out) = confirm(&f, &a, &["99:landed", "--json"]);
    assert_eq!(code, FAILED, "{out}");
    let v = json(&out);
    assert_eq!(v["error"]["kind"], "not_found", "{v}");
    assert!(
        v["error"]["message"]
            .as_str()
            .unwrap_or_default()
            .contains("99:landed"),
        "{v}"
    );
    assert_eq!(
        v["error"]["next"],
        serde_json::json!(["sluice inbox"]),
        "{v}"
    );

    let b = session(&f, "b", "broken");
    let m = submit(&f, &b);
    assert_eq!(decide(&f, m)["state"], "failed");
    let blame = format!("{m}:failed");
    for keys in [["99:landed", blame.as_str()], [blame.as_str(), "99:landed"]] {
        let (code, out) = confirm(&f, &a, &keys);
        assert_eq!(code, CONFLICT, "{out}");
        let (_, out) = confirm(&f, &a, &[keys[0], keys[1], "--json"]);
        assert_eq!(json(&out)["error"]["kind"], "refused", "{out}");
    }

    // A store the host keeps that does not read.
    f.world.keep_store("d1");
    f.world
        .fail_store_reads("d1", Some("its event log is locked"));
    let (code, out) = confirm(&f, &a, &["99:landed"]);
    assert_eq!(code, INTERNAL, "{out}");
    let (code, out) = confirm(&f, &a, &["99:landed", &blame, "--json"]);
    assert_eq!(code, INTERNAL, "{out}");
    assert_eq!(json(&out)["error"]["kind"], "internal", "{out}");
    f.world.fail_store_reads("d1", None);
    assert_eq!(status(&f, m)["delivery"]["state"], "owed");
}

/// A round of `branch`'s lead, which answers what was asked and what is asked
/// from now on, and ends no run.
fn led(f: &Fakes, branch: &str) {
    f.world.hold_runs(true);
    let (code, out) = sluice(f, &["step", branch]);
    assert_eq!(code, 0, "{out}");
    f.world.hold_runs(false);
}

/// A session `name` that submits a commit writing `src/<file>`, then a
/// commit writing `src/<more>` on top of it: its first submission, which
/// the second withdrew, and the second, which carries the first's work.
fn resubmitted(f: &Fakes, name: &str, file: &str, more: &str) -> (String, u64, u64) {
    let a = session(f, name, file);
    let first = submit(f, &a);
    led(f, BRANCH);
    let held = f.seams().driver.session(&a).unwrap().head;
    let head = f
        .world
        .work(&held, &[(&format!("src/{more}"), Some("more"))]);
    f.world.session(&a, &a, &head);
    f.world.not_delivering(&a);
    let second = submit(f, &a);
    assert_eq!(status(f, first)["state"], "withdrawn");
    (a, first, second)
}

/// A wait on a submission its session's next submit withdrew follows the
/// submission that carries its work, says so, and ends with its own
/// submission landed by that one's landing, never with that one's record;
/// the withdrawn one's record stands as it is
/// (`a-wait-reports-its-own-submissions-end-and-never-anothers`).
#[test]
fn a_wait_follows_the_resubmission_that_carries_its_work() {
    let f = setup();
    let (_, first, second) = resubmitted(&f, "a", "a", "more");
    let (code, said) = sluice(&f, &["wait", &first.to_string(), "--timeout", "60s"]);
    assert_eq!(code, LANDED, "{said}");
    assert!(
        said.contains(&format!(
            "#{first} withdrawn by resubmission: #{second} carries its work, so this wait follows it"
        )),
        "{said}"
    );
    let landed_as = status(&f, second)["landed_as"]
        .as_str()
        .unwrap()
        .to_string();
    assert!(
        said.contains(&format!(
            "landed as {}: {BRANCH} holds its work, by #{second}'s landing",
            &landed_as[..7]
        )),
        "{said}"
    );
    assert_eq!(status(&f, first)["state"], "withdrawn");

    // Under --json, its own record, naming what carried its work.
    let (_, first, second) = resubmitted(&f, "b", "b", "more-b");
    let (code, out) = sluice(
        &f,
        &["wait", &first.to_string(), "--timeout", "60s", "--json"],
    );
    assert_eq!(code, LANDED, "{out}");
    let doc = json(&out);
    assert_eq!(doc["id"], first, "{doc}");
    assert_eq!(doc["state"], "landed", "{doc}");
    assert_eq!(doc["landed_elsewhere"], true, "{doc}");
    assert_eq!(doc["landed_as"], status(&f, second)["landed_as"], "{doc}");
    assert_eq!(
        doc["carried_by"],
        serde_json::json!({ "id": second, "state": "landed" }),
        "{doc}"
    );
    assert_eq!(status(&f, first)["state"], "withdrawn");
}

/// A wait on a withdrawn submission started only once the resubmission
/// carrying its work has landed ends with its own submission landed by that
/// one's landing and names it, never with the commit a fast-forward would
/// give, its own head
/// (`a-wait-reports-its-own-submissions-end-and-never-anothers`).
#[test]
fn a_wait_started_after_the_resubmission_landed_names_it() {
    let f = setup();
    let (_, first, second) = resubmitted(&f, "a", "a", "more");
    decide(&f, second);
    let landed_as = status(&f, second)["landed_as"]
        .as_str()
        .unwrap()
        .to_string();
    let (code, said) = sluice(&f, &["wait", &first.to_string(), "--timeout", "60s"]);
    assert_eq!(code, LANDED, "{said}");
    assert!(
        said.contains(&format!(
            "landed as {}: {BRANCH} holds its work, by #{second}'s landing",
            &landed_as[..7]
        )),
        "{said}"
    );
    let (code, out) = sluice(
        &f,
        &["wait", &first.to_string(), "--timeout", "60s", "--json"],
    );
    assert_eq!(code, LANDED, "{out}");
    let doc = json(&out);
    assert_eq!(doc["landed_elsewhere"], true, "{doc}");
    assert_eq!(doc["landed_as"], landed_as.as_str(), "{doc}");
    assert_ne!(doc["landed_as"], doc["head"], "{doc}");
    assert_eq!(
        doc["carried_by"],
        serde_json::json!({ "id": second, "state": "landed" }),
        "{doc}"
    );
}

/// A wait on a submission whose resubmission, which carried its work, is
/// blamed ends with its own submission withdrawn, exit 4, naming the
/// resubmission and how it ended, never with the resubmission's failure as
/// its own (`a-wait-reports-its-own-submissions-end-and-never-anothers`).
#[test]
fn a_wait_exits_withdrawn_when_what_carried_its_work_failed() {
    let f = setup();
    let (_, first, second) = resubmitted(&f, "a", "a", "broken");
    let (code, out) = sluice(
        &f,
        &["wait", &first.to_string(), "--timeout", "60s", "--json"],
    );
    assert_eq!(code, sluice::WITHDRAWN, "{out}");
    let doc = json(&out);
    assert_eq!(doc["id"], first, "{doc}");
    assert_eq!(doc["state"], "withdrawn", "{doc}");
    assert_eq!(
        doc["carried_by"],
        serde_json::json!({ "id": second, "state": "failed" }),
        "{doc}"
    );
    let (code, said) = sluice(&f, &["wait", &first.to_string(), "--timeout", "60s"]);
    assert_eq!(code, sluice::WITHDRAWN, "{said}");
    assert!(
        said.contains(&format!(
            "#{first} withdrawn by resubmission: #{second}, which carried its work, failed\n\
             sluice status {second}"
        )),
        "{said}"
    );
}

/// A wait out of time while it follows the resubmission that carries its
/// work prints its own submission's record, naming what it follows as it
/// stands, and how to wait on its own again.
#[test]
fn a_wait_out_of_time_while_it_follows_prints_its_own_record() {
    let f = setup();
    let (_, first, second) = resubmitted(&f, "a", "a", "more");
    f.world.hold_runs(true);
    let (code, out) = sluice(
        &f,
        &["wait", &first.to_string(), "--timeout", "2s", "--json"],
    );
    assert_eq!(code, WAITING, "{out}");
    let doc = json(&out);
    assert_eq!(doc["id"], first, "{doc}");
    assert_eq!(doc["state"], "withdrawn", "{doc}");
    assert_eq!(doc["carried_by"]["id"], second, "{doc}");
    let state = &doc["carried_by"]["state"];
    assert!(state == "queued" || state == "testing", "{doc}");
    let (code, said) = sluice(&f, &["wait", &first.to_string(), "--timeout", "2s"]);
    assert_eq!(code, WAITING, "{said}");
    assert!(
        said.contains(&format!("still waiting: sluice wait {first}")),
        "{said}"
    );
}

/// A wait that followed the resubmission carrying its work to its landing
/// hands over nothing of the resubmission's landing: it stays owed for its
/// own delivery, which the worktree's inbox then hands over.
#[test]
fn a_wait_leaves_the_resubmissions_landing_pending() {
    let f = setup();
    let (a, first, second) = resubmitted(&f, "a", "a", "more");
    let (code, out) = sluice(
        &f,
        &[
            "wait",
            &first.to_string(),
            "--worktree",
            &a,
            "--timeout",
            "60s",
        ],
    );
    assert_eq!(code, LANDED, "{out}");
    assert_eq!(status(&f, second)["state"], "landed");
    assert!(handed(&f, second).is_empty(), "{}", status(&f, second));
    let (_, out) = inbox(&f, &a, &["--json"]);
    assert_eq!(json(&out)["outcomes"][0]["id"], second, "{out}");
    assert_eq!(handed(&f, second), ["inbox"]);
}

/// A worktree on no branch names no session's work, and its submit is
/// refused, saying so.
#[test]
fn a_detached_worktree_is_refused() {
    let f = setup();
    let a = session(&f, "a", "a");
    f.world.detach(&a);
    let (code, out) = sluice(&f, &["submit", BRANCH, "--worktree", &a, "--no-wait"]);
    assert_eq!(code, CONFLICT, "{out}");
    assert!(out.contains("detached"), "{out}");
}

/// A worktree on no branch has submitted nothing, and collects nothing, its
/// own landing among it.
#[test]
fn inbox_in_a_detached_worktree_delivers_nothing() {
    let f = setup();
    let a = session(&f, "a", "a");
    let n = submit(&f, &a);
    decide(&f, n);
    f.world.detach(&a);
    let (code, out) = inbox(&f, &a, &[]);
    assert_eq!((code, out.as_str()), (0, ""));
    assert!(handed(&f, n).is_empty());
}

/// A day's span: on a host whose span is a day, a landing's delivery
/// expires a day after it is recorded.
#[test]
fn a_hosts_span_of_a_day_owes_a_landing_for_a_day() {
    owing_for(Duration::from_secs(24 * 60 * 60));
    let f = setup();
    let a = session(&f, "a", "a");
    let n = submit(&f, &a);
    let d = decide(&f, n)["delivery"].clone();
    let at = |field: &str| {
        chrono::DateTime::parse_from_rfc3339(d[field].as_str().unwrap_or_default())
            .unwrap_or_else(|e| panic!("{field}: {e}: {d}"))
    };
    assert_eq!(
        at("expires_at") - at("recorded_at"),
        chrono::Duration::hours(24),
        "{d}"
    );
}

/// An expired outcome says so: on a host whose span is a second, a blame no
/// carrier handed over expires still owed, and `sluice inbox` in its
/// worktree hands it over all the same, its last line saying when it
/// expired and naming its key
/// (`an-expired-outcome-stays-shown-until-its-reader-confirms`).
#[test]
fn inbox_says_an_expired_outcome_is_still_owed() {
    owing_for(Duration::from_secs(1));
    let f = setup();
    let b = session(&f, "b", "broken");
    let n = submit(&f, &b);
    assert_eq!(decide(&f, n)["state"], "failed");
    f.world.advance(chrono::Duration::seconds(2));
    let record = status(&f, n);
    assert_eq!(record["delivery"]["state"], "expired", "{record}");
    let expires_at = record["delivery"]["expires_at"].as_str().unwrap();
    let (code, said) = inbox(&f, &b, &[]);
    assert_eq!(code, 0, "{said}");
    assert!(
        said.lines()
            .next()
            .unwrap_or_default()
            .contains(&format!("#{n} failed")),
        "{said}"
    );
    assert_eq!(
        said.lines().last(),
        Some(
            format!(
                "Expired at {expires_at}, still owed. Confirm it once you have acted on it: \
                 sluice confirm {n}:failed"
            )
            .as_str()
        ),
        "{said}"
    );
    assert_eq!(handed(&f, n), ["inbox"]);
    assert_eq!(status(&f, n)["delivery"]["state"], "expired");
}

/// An expired blame of a removed worktree, and one owed landing: a branch's
/// status shows, after its queue, what its readers are owed. On a host
/// whose span is a second, a blame the round handed to its pane, of a
/// worktree removed before it confirmed anything, is shown under its reader
/// marked `never confirmed`, expired, with its hand-over by `notice`; under
/// `--json`, a landing handed over by `inbox` to a worktree that confirmed
/// an earlier outcome is its reader's one delivery, owed, and the reader
/// known; nothing owed shows no section
/// (`an-expired-outcome-stays-shown-until-its-reader-confirms`).
#[test]
fn status_shows_an_expired_blame_with_its_reader_never_confirmed() {
    owing_for(Duration::from_secs(1));
    let f = setup();
    let b = in_a_pane(&f, "b", "broken");
    let n = submit(&f, &b);
    assert_eq!(decide(&f, n)["state"], "failed");
    assert_eq!(handed(&f, n), ["notice"]);
    f.world.remove_worktree(&b);
    f.world.advance(chrono::Duration::seconds(2));
    let (code, said) = sluice(&f, &["status", BRANCH]);
    assert_eq!(code, 0, "{said}");
    let owed = said
        .split_once("OWED\n")
        .unwrap_or_else(|| panic!("no OWED section: {said}"))
        .1;
    let mut lines = owed.lines();
    assert_eq!(lines.next(), Some("  unit/b · never confirmed"), "{said}");
    let row = lines.next().unwrap_or_default();
    let expires_at = status(&f, n)["delivery"]["expires_at"]
        .as_str()
        .unwrap()
        .to_string();
    for word in [
        format!("{n}:failed"),
        format!("#{n}"),
        format!("expired at {expires_at}"),
        "notice at".to_string(),
    ] {
        assert!(row.contains(&word), "{word} not in {said}");
    }
    assert_eq!(status(&f, n)["delivery"]["state"], "expired");

    // One owed landing, to a reader that confirmed an earlier outcome.
    owing_for(sluice_core::EXPIRE_AFTER);
    let f = setup();
    let a = session(&f, "a", "a");
    let first = submit(&f, &a);
    decide(&f, first);
    let (code, out) = confirm(&f, &a, &[&format!("{first}:landed")]);
    assert_eq!(code, 0, "{out}");
    let (_, out) = sluice(&f, &["status", BRANCH]);
    assert!(!out.contains("OWED"), "{out}");
    let (_, out) = sluice(&f, &["status", BRANCH, "--json"]);
    assert_eq!(json(&out)["owed"], serde_json::json!([]), "{out}");

    let head = f.world.work(&f.world.tip(BRANCH), &[("src/a", Some("a2"))]);
    f.world.session(&a, &a, &head);
    f.world.not_delivering(&a);
    let n = submit(&f, &a);
    decide(&f, n);
    let (code, out) = inbox(&f, &a, &[]);
    assert_eq!(code, 0, "{out}");
    for all in [false, true] {
        let mut args = vec!["status", BRANCH, "--json"];
        if all {
            args.push("--all");
        }
        let (_, out) = sluice(&f, &args);
        let v = json(&out);
        let owed = v["owed"].as_array().unwrap();
        assert_eq!(owed.len(), 1, "{v}");
        assert_eq!(owed[0]["reader"], "unit/a", "{v}");
        assert_eq!(owed[0]["known"], true, "{v}");
        let d = &owed[0]["deliveries"];
        assert_eq!(d.as_array().unwrap().len(), 1, "{v}");
        assert_eq!(d[0]["key"], format!("{n}:landed").as_str(), "{v}");
        assert_eq!(d[0]["id"], n, "{v}");
        assert_eq!(d[0]["state"], "owed", "{v}");
        assert!(d[0]["expires_at"].is_string(), "{v}");
        assert_eq!(d[0]["handed"][0]["by"], "inbox", "{v}");
    }
}

/// `sluice inbox --json` with `args` in `worktree`, which hands over one
/// outcome: that outcome, holding the fields every element holds whatever
/// its state (the contract a caller reads, which only gains fields).
fn collected_one(f: &Fakes, worktree: &str, args: &[&str]) -> Value {
    let (code, out) = inbox(f, worktree, args);
    assert_eq!(code, 0, "{out}");
    let v = json(&out);
    assert!(v.get("unread").is_none(), "{v}");
    let outcomes = v["outcomes"].as_array().unwrap();
    assert_eq!(outcomes.len(), 1, "{v}");
    let e = outcomes[0].clone();
    assert!(e["id"].is_u64(), "{e}");
    assert_eq!(e["branch"], BRANCH, "{e}");
    assert!(e.get("delivered").is_none(), "{e}");
    let delivery = &e["delivery"];
    assert_eq!(
        delivery["key"],
        format!("{}:{}", e["id"], e["state"].as_str().unwrap()).as_str(),
        "{e}"
    );
    assert_eq!(delivery["reader"], e["from"]["worktree"], "{e}");
    let handed = delivery["handed"].as_array().unwrap();
    assert_eq!(handed.last().unwrap()["by"], "inbox", "{e}");
    let notice = e["notice"].as_str().unwrap();
    assert!(
        notice.starts_with(&format!("[sluice] #{} ", e["id"])),
        "{e}"
    );
    assert_eq!(notice.lines().count(), 1, "{e}");
    e
}

/// Every field of a collected outcome's `delivery` that the contract
/// names, its key `<id>:<outcome>` and its reader the work alone, as sluice
/// prints them, whatever the store holds.
fn holds_the_delivery_fields(e: &Value, key: &str, reader: &str) {
    let d = &e["delivery"];
    assert_eq!(d["key"], key, "{e}");
    assert_eq!(d["reader"], reader, "{e}");
    assert!(d["number"].as_u64().is_some_and(|n| n > 0), "{e}");
    assert_eq!(d["state"], "owed", "{e}");
    assert!(
        d["recorded_at"].is_string() && d["expires_at"].is_string(),
        "{e}"
    );
    assert_eq!(
        d["handed"]
            .as_array()
            .and_then(|h| h.last())
            .map(|h| &h["by"]),
        Some(&Value::from("inbox")),
        "{e}"
    );
    assert!(d["confirmed"].is_null() && d["known"].is_boolean(), "{e}");
}

/// The JSON document is a contract: a landing, a blame and a conflict, each
/// collected as its record with `notice`, its `delivery` with every field
/// the contract names, and by its state `landed_as`; `result` and
/// `failed[].task`; `conflict.paths` and `conflict.with[].id`. Where the
/// folder names no pane and no path, as one with no files checked out, the
/// host's log says the hand-over reached the agent.
#[test]
fn inbox_json_holds_the_contracts_fields_for_each_outcome() {
    let f = setup();
    let a = session(&f, "a", "a");
    let b = session(&f, "b", "broken");
    let d = session(&f, "d", "same");
    let c = "unit/c".to_string();
    let head = f
        .world
        .work(&f.world.tip(BRANCH), &[("src/same", Some("c"))]);
    f.world.session(&c, &c, &head);
    f.world.not_delivering(&c);
    let ids: Vec<u64> = [&a, &b, &d, &c].iter().map(|w| submit(&f, w)).collect();
    let (na, nb, nd, nc) = (ids[0], ids[1], ids[2], ids[3]);
    for n in &ids {
        decide(&f, *n);
    }

    let e = collected_one(&f, &a, &["--json"]);
    assert_eq!(
        (e["id"].as_u64(), &e["state"]),
        (Some(na), &"landed".into())
    );
    assert_eq!(e["landed_as"], status(&f, na)["landed_as"], "{e}");
    assert!(e["notice"].as_str().unwrap().contains("landed"), "{e}");
    holds_the_delivery_fields(&e, &format!("{na}:landed"), &a);
    let said = f.world.said().join("\n");
    assert!(
        said.contains(&format!(
            "#{na} {na}:landed: handed over by inbox, reaching {a}"
        )),
        "{said}"
    );

    let e = collected_one(&f, &b, &["--json"]);
    assert_eq!(
        (e["id"].as_u64(), &e["state"]),
        (Some(nb), &"failed".into())
    );
    assert_eq!(e["result"], "failed", "{e}");
    assert_eq!(e["failed"][0]["task"], "src:test", "{e}");
    assert!(e["notice"].as_str().unwrap().contains("failed"), "{e}");
    holds_the_delivery_fields(&e, &format!("{nb}:failed"), &b);

    let e = collected_one(&f, &c, &["--json"]);
    assert_eq!(
        (e["id"].as_u64(), &e["state"]),
        (Some(nc), &"conflict".into())
    );
    assert_eq!(
        e["conflict"]["paths"],
        serde_json::json!(["src/same"]),
        "{e}"
    );
    assert_eq!(e["conflict"]["with"][0]["id"], nd, "{e}");
    assert!(e["notice"].as_str().unwrap().contains("conflicts"), "{e}");
    holds_the_delivery_fields(&e, &format!("{nc}:conflict"), &c);
}

/// The round does not push what the command delivered: a session
/// whose push was refused collects its outcome by `sluice
/// inbox`, and no later round pushes it; its delivery holds that
/// one hand-over (`the-round-pushes-an-outcome-at-most-once`).
#[test]
fn inbox_delivers_what_a_refused_push_left_and_no_round_pushes_it() {
    let f = setup();
    let a = session(&f, "a", "a");
    let n = submit(&f, &a);
    let v = decide(&f, n);
    assert_eq!(v["state"], "landed", "{v}");
    assert!(handed(&f, n).is_empty(), "{v}");
    let refused = f.world.undelivered().len();
    assert_eq!(refused, 1, "the refused push");
    let (code, out) = inbox(&f, &a, &[]);
    assert_eq!(code, 0, "{out}");
    assert!(out.starts_with(&format!("[sluice] #{n} landed")), "{out}");
    for _ in 0..2 {
        sluice(&f, &["step", BRANCH]);
    }
    assert_eq!(f.world.undelivered().len(), refused, "no round pushed it");
    assert!(f.world.delivered().is_empty());
    assert_eq!(handed(&f, n), ["inbox"]);
}

/// A caller that never waits collects a failure, and a landing: a caller in
/// no pane that never waits collects its blame by `sluice inbox --json`
/// twice, owed each time, then `--confirm` confirms it, and the next
/// collect gives nothing; its push is tried once whatever rounds follow; a
/// landing the same (`the-round-pushes-an-outcome-at-most-once`).
#[test]
fn a_caller_that_never_waits_collects_a_failure_and_a_landing_by_inbox() {
    let f = setup();
    let none = |w: &str| {
        let (code, out) = inbox(&f, w, &["--json"]);
        assert_eq!(code, 0, "{out}");
        assert_eq!(json(&out), serde_json::json!({ "outcomes": [] }));
    };
    let tries = |n: u64| {
        f.world
            .undelivered()
            .iter()
            .filter(|x| x.submission == n)
            .count()
    };

    let b = session(&f, "b", "broken");
    let n = submit(&f, &b);
    assert!(status(&f, n)["from"].get("session").is_none());
    assert_eq!(decide(&f, n)["state"], "failed");
    assert_eq!(tries(n), 1);
    for _ in 0..2 {
        sluice(&f, &["step", BRANCH]);
    }
    assert_eq!(tries(n), 1, "no further attempt");
    for _ in 0..2 {
        let e = collected_one(&f, &b, &["--json"]);
        assert_eq!(e["id"], n, "{e}");
        assert_eq!(e["state"], "failed", "{e}");
        assert_eq!(e["failed"][0]["task"], "src:test", "{e}");
        assert_eq!(e["delivery"]["state"], "owed", "{e}");
        assert_eq!(e["delivery"]["confirmed"], Value::Null, "{e}");
    }
    let e = collected_one(&f, &b, &["--confirm", "--json"]);
    assert_eq!(e["delivery"]["state"], "done", "{e}");
    assert!(e["delivery"]["confirmed"].is_string(), "{e}");
    none(&b);

    let a = session(&f, "a", "a");
    let n = submit(&f, &a);
    assert_eq!(decide(&f, n)["state"], "landed");
    let e = collected_one(&f, &a, &["--json"]);
    assert_eq!(e["state"], "landed", "{e}");
    assert_eq!(e["landed_as"], f.world.tip(BRANCH).0.as_str(), "{e}");
    assert_eq!(e["delivery"]["state"], "owed", "{e}");
    let e = collected_one(&f, &a, &["--confirm", "--json"]);
    assert_eq!(e["delivery"]["state"], "done", "{e}");
    none(&a);
}

/// `bolt/w`, a branch sluice lands on, with one commit writing `src/<file>`
/// off `bolt/x`: its head.
fn bolt_w(f: &Fakes, file: &str, content: &str) -> sluice_seams::Rev {
    let head = f.world.work(
        &f.world.tip(BRANCH),
        &[(&format!("src/{file}"), Some(content))],
    );
    f.world.set_branch("bolt/w", &head);
    head
}

/// `bolt/x`'s submissions of `bolt/w` by name.
fn by_name(f: &Fakes) -> Vec<Value> {
    let (_, out) = sluice(f, &["status", BRANCH, "--json", "--all"]);
    json(&out)["submissions"]
        .as_array()
        .cloned()
        .unwrap_or_default()
        .into_iter()
        .filter(|x| x["from"]["head"] == "bolt/w" && x["from"]["worktree"] == "bolt/w")
        .collect()
}

/// A branch submitted by name, wherever the command runs, answers as any
/// submit that does not wait, its head the branch's revision, and its
/// record the branch as its agent, its work and its head, and this host,
/// with no path and no session
/// (`a-submission-by-name-is-the-branchs-own-work`).
#[test]
fn a_branch_by_name_is_its_revision_and_no_worktrees() {
    let f = setup();
    let head = bolt_w(&f, "w", "w");
    let (code, out) = sluice(
        &f,
        &["submit", BRANCH, "--head", "bolt/w", "--no-wait", "--json"],
    );
    assert_eq!(code, 0, "{out}");
    let v = crate::cli::submitted_json(&out);
    let n = v["id"].as_u64().unwrap();
    assert_eq!(
        v,
        serde_json::json!({
            "id": n, "head_revision": head, "branch": BRANCH, "ahead": [],
            "wait": format!("sluice wait {n} --branch {BRANCH}"),
        })
    );
    let record = status(&f, n);
    assert_eq!(record["head"], head.0.as_str(), "{record}");
    let from = &record["from"];
    assert_eq!(from["worktree"], "bolt/w", "{from}");
    assert_eq!(from["head"], "bolt/w", "{from}");
    assert_eq!(from["agent"], "bolt/w", "{from}");
    assert!(from.get("path").is_none(), "{from}");
    assert!(from.get("session").is_none(), "{from}");
}

/// A forecast of `bolt/w` and its submit by name read one head and one
/// work: the forecast's `head` is the revision the submit then sends, and
/// it leaves out the earlier submission by name, which the submit withdraws
/// as a resubmission
/// (`a-new-submission-from-a-place-withdraws-its-earlier-entry`).
#[test]
fn the_forecast_names_what_the_submit_sends() {
    let f = setup();
    bolt_w(&f, "w", "w");
    let (_, out) = sluice(
        &f,
        &["submit", BRANCH, "--head", "bolt/w", "--no-wait", "--json"],
    );
    let first = json(&out)["id"].as_u64().unwrap();
    let fix = f
        .world
        .work(&f.world.tip("bolt/w"), &[("src/w", Some("fixed"))]);
    f.world.set_branch("bolt/w", &fix);
    let (code, out) = sluice(
        &f,
        &["submit", BRANCH, "--check", "--head", "bolt/w", "--json"],
    );
    assert_eq!(code, 0, "{out}");
    let forecast = json(&out);
    assert_eq!(forecast["head"], fix.0.as_str(), "{forecast}");
    assert_eq!(forecast["ahead"], serde_json::json!([]), "{forecast}");
    let (code, out) = sluice(
        &f,
        &["submit", BRANCH, "--head", "bolt/w", "--no-wait", "--json"],
    );
    assert_eq!(code, 0, "{out}");
    let v = json(&out);
    assert_eq!(v["ahead"], serde_json::json!([]), "{v}");
    let n = v["id"].as_u64().unwrap();
    assert_eq!(status(&f, n)["head"], forecast["head"]);
    led(&f, BRANCH);
    let withdrawn = status(&f, first);
    assert_eq!(withdrawn["state"], "withdrawn", "{withdrawn}");
    assert_eq!(withdrawn["withdrawn"]["by"], "resubmission", "{withdrawn}");
}

/// A submit by name that waits runs the rounds while it waits, says
/// `submission <n> to <target> from <branch>`, reports the landing and
/// exits 0. It hands over nothing: no notice is tried, and the submission
/// gives no `delivery`.
#[test]
fn a_waiting_submit_by_name_lands() {
    let f = setup();
    let at = bolt_w(&f, "w", "w");
    let (code, said) = sluice(&f, &["submit", BRANCH, "--head", "bolt/w"]);
    assert_eq!(code, LANDED, "{said}");
    let at = at.short();
    let to = format!(" to {BRANCH} from bolt/w · nothing queued ahead · commit {at}");
    let n: u64 = said
        .lines()
        .next()
        .unwrap_or_default()
        .strip_prefix("submission ")
        .and_then(|l| l.strip_suffix(to.as_str()))
        .unwrap_or_else(|| panic!("{said}"))
        .parse()
        .unwrap();
    let record = status(&f, n);
    assert_eq!(record["state"], "landed", "{record}");
    let landed = record["landed_as"].as_str().unwrap();
    assert!(
        said.contains(&format!("passed · landed as {}", &landed[..7])),
        "{said}"
    );
    assert_eq!(f.world.tip(BRANCH).0, landed);
    assert!(record.get("delivery").is_none(), "{record}");
    assert!(f.world.delivered().is_empty() && f.world.undelivered().is_empty());
}

/// A submit by name with `--subject` lands with the subject as its landing
/// commit's first line, never the branch's own commit message; the record
/// keeps the subject.
#[test]
fn a_subject_names_the_landing_by_name() {
    let f = setup();
    bolt_w(&f, "w", "w");
    let (code, out) = sluice(
        &f,
        &[
            "submit",
            BRANCH,
            "--head",
            "bolt/w",
            "--subject",
            "The w work",
        ],
    );
    assert_eq!(code, LANDED, "{out}");
    let record = status(&f, 1);
    assert_eq!(record["subject"], "The w work", "{record}");
    let landed = sluice_seams::Rev::new(record["landed_as"].as_str().unwrap());
    let first = f.world.message(&landed);
    assert_eq!(
        first.lines().next(),
        Some("chore(land): #1 The w work"),
        "{first}"
    );
}

/// A check failing on `bolt/w`'s work: the waiting submit by name exits 1
/// and names a fix landed on `bolt/w`, then the submit by name again, never
/// an agent working in it; `sluice status <n>` names the same.
#[test]
fn a_failure_by_name_names_its_way_on() {
    let f = setup();
    bolt_w(&f, "broken", "broken");
    let (code, said) = sluice(&f, &["submit", BRANCH, "--head", "bolt/w"]);
    assert_eq!(code, FAILED, "{said}");
    let way = format!(
        "once a fix lands on bolt/w, sluice submit {BRANCH} --head bolt/w submits it again"
    );
    assert!(said.contains(&way), "{said}");
    assert!(!said.contains("agent working"), "{said}");
    let n = by_name(&f)[0]["id"].as_u64().unwrap();
    let (code, said) = sluice(&f, &["status", &n.to_string()]);
    assert_eq!(code, 0, "{said}");
    assert!(said.contains(&way), "{said}");
    assert!(!said.contains("agent working"), "{said}");
}

/// `bolt/w`, cut before a landing on `bolt/x` that changed the same
/// file: the waiting submit by name exits 2, and its way on merges
/// `bolt/x` at its revision before the submit by name again; its status
/// gives the inbox's notice and its `conflict.paths`, and the session's
/// landing its notice too.
#[test]
fn a_conflict_by_name_names_its_way_on() {
    let f = setup();
    bolt_w(&f, "same", "w");
    let a = session(&f, "a", "same");
    let (code, out) = sluice(&f, &["submit", BRANCH, "--worktree", &a]);
    assert_eq!(code, LANDED, "{out}");
    let tip = f.world.tip(BRANCH);
    let (code, said) = sluice(&f, &["submit", BRANCH, "--head", "bolt/w"]);
    assert_eq!(code, CONFLICT, "{said}");
    assert!(said.contains("conflict: src/same"), "{said}");
    let way = format!(
        "once a fix that merges {BRANCH} at {} lands on bolt/w, sluice submit {BRANCH} --head \
         bolt/w submits it again",
        &tip.0[..7]
    );
    assert!(said.contains(&way), "{said}");
    assert!(!said.contains("agent working"), "{said}");
    let n = by_name(&f)[0]["id"].as_u64().unwrap();
    let (_, said) = sluice(&f, &["status", &n.to_string()]);
    assert!(said.contains(&way), "{said}");
    let e = status(&f, n);
    assert_eq!(
        e["conflict"]["paths"],
        serde_json::json!(["src/same"]),
        "{e}"
    );
    let notice = e["notice"]
        .as_str()
        .unwrap_or_else(|| panic!("no notice: {e}"));
    assert!(
        notice.starts_with(&format!("[sluice] #{n} conflicts on {BRANCH}")),
        "{e}"
    );
    assert!(notice.contains("in src/same"), "{e}");
    let landed = status(&f, 1);
    assert!(
        landed["notice"]
            .as_str()
            .is_some_and(|w| w.starts_with(&format!("[sluice] #1 landed on {BRANCH} as "))),
        "{landed}"
    );
}

/// `bolt/w` by name, blamed: queued, it has no notice; decided, a
/// branch's status and its own give it the inbox's notice, its
/// `failed` and the revision of `bolt/x` it was tested on; it gives
/// no `delivery`, no notice is tried, no inbox takes it, and `sluice
/// confirm` finds nothing owed under its key, as its reader or as
/// the operator (`a-submission-by-name-is-the-branchs-own-work`).
#[test]
fn a_failure_by_name_is_told_by_status_and_owed_to_no_one() {
    let f = setup();
    bolt_w(&f, "broken", "broken");
    let tip = f.world.tip(BRANCH);
    let (code, out) = sluice(
        &f,
        &["submit", BRANCH, "--head", "bolt/w", "--no-wait", "--json"],
    );
    assert_eq!(code, 0, "{out}");
    let n = json(&out)["id"].as_u64().unwrap();
    let queued = status(&f, n);
    assert!(queued.get("notice").is_none(), "{queued}");
    decide(&f, n);
    let notice = format!("[sluice] #{n} failed on {BRANCH}: src:test. sluice wait {n} shows why.");
    let e = by_name(&f).into_iter().find(|x| x["id"] == n).unwrap();
    assert_eq!(e["state"], "failed", "{e}");
    assert_eq!(e["notice"], notice.as_str(), "{e}");
    assert_eq!(e["failed"][0]["task"], "src:test", "{e}");
    assert_eq!(e["tested"]["on"], tip.0.as_str(), "{e}");
    let one = status(&f, n);
    assert_eq!(one["notice"], notice.as_str(), "{one}");
    assert!(one.get("delivery").is_none(), "{one}");
    assert!(f.world.delivered().is_empty() && f.world.undelivered().is_empty());
    // A worktree on bolt/w.
    f.world.session("bolt/w", "bolt/w", &f.world.tip("bolt/w"));
    let (_, out) = inbox(&f, "bolt/w", &["--json"]);
    assert_eq!(json(&out), serde_json::json!({ "outcomes": [] }));
    let key = format!("{n}:failed");
    for (worktree, args) in [
        (Some("bolt/w"), vec![key.as_str()]),
        (None, vec![key.as_str(), "--as", "operator"]),
    ] {
        let (code, out) = match worktree {
            Some(w) => confirm(&f, w, &args),
            None => sluice(&f, &[&["confirm"][..], &args].concat()),
        };
        assert_eq!(code, FAILED, "{out}");
        assert!(
            out.contains(&format!("no outcome is owed under {key}")),
            "{out}"
        );
    }
}

/// A `--no-wait` submit from `worktree` to `branch`: its number.
fn submit_on(f: &Fakes, branch: &str, worktree: &str) -> u64 {
    let (code, out) = sluice(
        f,
        &[
            "submit",
            branch,
            "--worktree",
            worktree,
            "--no-wait",
            "--json",
        ],
    );
    assert_eq!(code, 0, "{out}");
    json(&out)["id"].as_u64().unwrap()
}

/// Rounds of `branch` until submission `id` is decided, and one more.
fn decide_on(f: &Fakes, branch: &str, id: u64) -> Value {
    for _ in 0..20 {
        sluice(f, &["step", branch]);
        let state = status(f, id)["state"].as_str().unwrap_or("").to_string();
        if ["landed", "failed", "conflict"].contains(&state.as_str()) {
            sluice(f, &["step", branch]);
            return status(f, id);
        }
    }
    panic!("never decided: {}", status(f, id));
}

/// `bolt/x` with a landing from `unit/a`, and `bolt/y`, made at `bolt/x`'s
/// first revision, with a blame from `unit/b`: each submission's number.
fn two_branches(f: &Fakes) -> (u64, u64) {
    f.world.set_branch("bolt/y", &f.world.tip(BRANCH));
    let a = session(f, "a", "a");
    let landed = submit(f, &a);
    assert_eq!(decide(f, landed)["state"], "landed");
    let b = session(f, "b", "broken");
    let blamed = submit_on(f, "bolt/y", &b);
    assert_eq!(decide_on(f, "bolt/y", blamed)["state"], "failed");
    (landed, blamed)
}

/// `a-reader-keeps-its-own-position`: a reader's position is one number
/// of the store, so a later confirmation of `unit/a`'s landing on `bolt/y`
/// passes its earlier blame on `bolt/x`, and `bolt/x`'s status shows
/// nothing owed.
#[test]
fn status_owes_nothing_a_later_confirmation_on_another_branch_passed() {
    let f = setup();
    f.world.set_branch("bolt/y", &f.world.tip(BRANCH));
    let a = session(&f, "a", "broken");
    let blamed = submit(&f, &a);
    assert_eq!(decide(&f, blamed)["state"], "failed");
    let (_, out) = sluice(&f, &["status", BRANCH]);
    assert!(out.contains("OWED"), "{out}");
    again(&f, &a, "a2");
    let landed = submit_on(&f, "bolt/y", &a);
    assert_eq!(decide_on(&f, "bolt/y", landed)["state"], "landed");
    assert!(
        status(&f, landed)["delivery"]["number"].as_u64()
            > status(&f, blamed)["delivery"]["number"].as_u64()
    );

    let (code, out) = confirm(&f, &a, &[&format!("{landed}:landed")]);
    assert_eq!(code, 0, "{out}");
    let (code, out) = sluice(&f, &["status", BRANCH]);
    assert_eq!(code, 0, "{out}");
    assert!(!out.contains("OWED"), "{out}");
    let (_, out) = sluice(&f, &["status", BRANCH, "--json"]);
    assert_eq!(json(&out)["owed"], serde_json::json!([]), "{out}");
    assert_eq!(status(&f, blamed)["delivery"]["state"], "done");
}

/// `sluices-outcomes-are-events-of-its-store`: a landing on `bolt/x` and,
/// after it, a blame on `bolt/y`, both naming no drive, are numbered in the
/// order of the one store that holds them.
#[test]
fn two_outcomes_of_two_branches_are_numbered_in_their_stores_order() {
    let f = setup();
    let (landed, blamed) = two_branches(&f);
    let number = |id: u64| status(&f, id)["delivery"]["number"].as_u64();
    assert!(number(landed).is_some(), "{}", status(&f, landed));
    assert!(number(blamed) > number(landed), "{}", status(&f, blamed));
}

/// Each element of `sluice outcomes --json`'s `outcomes`, by its
/// submission's number and branch.
fn read_ids(doc: &Value) -> Vec<(u64, String)> {
    doc["outcomes"]
        .as_array()
        .unwrap()
        .iter()
        .map(|o| {
            (
                o["id"].as_u64().unwrap(),
                o["branch"].as_str().unwrap().to_string(),
            )
        })
        .collect()
}

/// `sluice outcomes` gives every delivery past a position, each its
/// submission's record: a read with no `--after` gives every delivery of
/// the repository in `sluice_local`, whatever its branch, in the store's
/// order, each its submission's record with its notice and its delivery,
/// numbered by the store, and the position at the end of what it read, one
/// number; a read past that position gives only what was decided since
/// (`sluice-outcomes-reads-every-delivery-after-a-position`).
#[test]
fn outcomes_gives_every_delivery_past_a_position() {
    let f = setup();
    let (landed, blamed) = two_branches(&f);

    let (code, out) = sluice(&f, &["outcomes", "--json"]);
    assert_eq!(code, 0, "{out}");
    let first = json(&out);
    assert_eq!(
        read_ids(&first),
        [(landed, BRANCH.to_string()), (blamed, "bolt/y".to_string())]
    );
    let l = &first["outcomes"][0];
    assert_eq!(l["state"], "landed", "{l}");
    assert!(
        l["notice"]
            .as_str()
            .unwrap()
            .contains(&format!("#{landed}")),
        "{l}"
    );
    assert_eq!(l["delivery"]["key"], format!("{landed}:landed"), "{l}");
    assert_eq!(l["delivery"]["reader"], "unit/a", "{l}");
    let b = &first["outcomes"][1];
    assert_eq!(b["state"], "failed", "{b}");
    assert!(b["failed"].to_string().contains("src:test"), "{b}");
    assert_eq!(b["delivery"]["key"], format!("{blamed}:failed"), "{b}");
    assert_eq!(b["delivery"]["reader"], "unit/b", "{b}");
    assert!(
        b["delivery"]["number"].as_u64() > l["delivery"]["number"].as_u64(),
        "one store numbers both: {first}"
    );
    let position = first["position"].as_u64().expect("a number");
    assert_eq!(Some(position), b["delivery"]["number"].as_u64(), "{first}");

    let c = session(&f, "c", "broken");
    let third = submit(&f, &c);
    assert_eq!(decide(&f, third)["state"], "failed");
    let (code, out) = sluice(
        &f,
        &["outcomes", "--after", &position.to_string(), "--json"],
    );
    assert_eq!(code, 0, "{out}");
    let next = json(&out);
    assert_eq!(read_ids(&next), [(third, BRANCH.to_string())]);
    let at = next["position"].as_u64().expect("a number");
    assert!(at > position, "{next}");
    assert_eq!(next["outcomes"][0]["delivery"]["number"], at, "{next}");
    let (code, out) = sluice(&f, &["outcomes", "--after", &at.to_string(), "--json"]);
    assert_eq!(code, 0, "{out}");
    let none = json(&out);
    assert_eq!(none["outcomes"], serde_json::json!([]), "{none}");
    assert_eq!(none["position"], at, "{none}");
}

/// A read past a position moves nothing: two reads with no `--after` give
/// the same landing, write nothing to the branch's records or the store,
/// record no hand-over and no confirmation, and leave it owed, so `sluice
/// inbox` in its worktree then hands it over
/// (`sluice-outcomes-reads-every-delivery-after-a-position`).
#[test]
fn a_read_past_a_position_moves_nothing() {
    use sluice_seams::State as _;
    let f = setup();
    let a = session(&f, "a", "a");
    let n = submit(&f, &a);
    assert_eq!(decide(&f, n)["state"], "landed");
    let version = f.state.read(BRANCH).unwrap().version;
    let events = f.world.store_events("local");

    let (code, once) = sluice(&f, &["outcomes", "--json"]);
    assert_eq!(code, 0, "{once}");
    let (code, twice) = sluice(&f, &["outcomes", "--json"]);
    assert_eq!(code, 0, "{twice}");
    assert_eq!(
        json(&once),
        json(&twice),
        "the same deliveries for the same position"
    );
    assert_eq!(read_ids(&json(&once)), [(n, BRANCH.to_string())]);
    assert_eq!(
        f.state.read(BRANCH).unwrap().version,
        version,
        "nothing written"
    );
    assert_eq!(f.world.store_events("local"), events, "nothing committed");
    let d = &status(&f, n)["delivery"];
    assert_eq!(d["state"], "owed", "{d}");
    assert_eq!(d["handed"], serde_json::json!([]), "{d}");
    assert_eq!(d["confirmed"], Value::Null, "{d}");
    assert_eq!(inbox_keys(&f, &a), [format!("{n}:landed")]);
}

/// A position that is not a number is refused: a `--after` that is not a
/// whole number, the list of branches of the earlier form among them, or a
/// `--drive` that is no drive, `host` among them, is refused naming the option and what it
/// could not read, with the error document under `--json`, exit 2, and
/// nothing read (`sluice-outcomes-reads-every-delivery-after-a-position`).
#[test]
fn a_position_that_does_not_read_is_refused() {
    let f = setup();
    let a = session(&f, "a", "a");
    let n = submit(&f, &a);
    decide(&f, n);
    let refused = |args: &[&str], option: &str| {
        let json_args: Vec<&str> = args.iter().copied().chain(["--json"]).collect();
        let (code, out) = sluice(&f, &json_args);
        assert_eq!(code, CONFLICT, "{args:?}: {out}");
        let doc = json(&out);
        assert_eq!(doc["error"]["kind"], "refused", "{args:?}: {doc}");
        let message = doc["error"]["message"].as_str().unwrap();
        assert!(
            message.starts_with(&format!("{option}: ")),
            "{args:?}: {doc}"
        );
        assert!(
            doc.get("outcomes").is_none(),
            "{args:?}: nothing read: {doc}"
        );
        let (code, out) = sluice(&f, args);
        assert_eq!(code, CONFLICT, "{args:?}: {out}");
        assert!(out.contains(&format!("{option}: ")), "{args:?}: {out}");
        assert!(!out.contains("position:"), "{args:?}: nothing read: {out}");
    };
    for after in [
        "main:4",
        "[{\"branch\":\"main\",\"number\":4}]",
        "-1",
        "4.5",
        "",
    ] {
        refused(&["outcomes", &format!("--after={after}")], "--after");
    }
    for drive in ["no drive", "d/1", "", "host"] {
        refused(&["outcomes", &format!("--drive={drive}")], "--drive");
    }
}

/// `sluice outcomes` reads the repository it runs in: a delivery of another
/// repository in the same store is none of its outcomes, though the read's
/// position passes it (`sluice-outcomes-reads-every-delivery-after-a-position`).
#[test]
fn outcomes_gives_nothing_of_another_repository() {
    use sluice_seams::Deliveries as _;
    let f = setup();
    let a = session(&f, "a", "a");
    let n = submit(&f, &a);
    assert_eq!(decide(&f, n)["state"], "landed");
    f.deliveries
        .add(
            "local",
            &[sluice_seams::StoreEvent {
                name: "Delivery".into(),
                args: serde_json::json!({
                    "format": "weir-delivery/3",
                    "key": format!("o/s:{BRANCH}:3:landed"),
                    "readers": ["o/s:unit/a"],
                    "message": "[sluice] #3 landed.",
                    "recorded_at": "2026-10-11T09:00:00Z",
                    "expires_at": "2026-10-18T09:00:00Z",
                }),
            }],
        )
        .unwrap();
    let (code, out) = sluice(&f, &["outcomes", "--json"]);
    assert_eq!(code, 0, "{out}");
    let doc = json(&out);
    assert_eq!(read_ids(&doc), [(n, BRANCH.to_string())]);
    let last = f.world.store_events("local").last().unwrap().number;
    assert_eq!(doc["position"], last, "{doc}");
}

/// `sluice outcomes --drive <id>` reads that drive's store alone, and with
/// no `--drive`, `local`'s.
#[test]
fn outcomes_reads_the_store_of_the_drive_it_names() {
    let f = setup();
    let a = session(&f, "a", "a");
    let (code, out) = sluice(
        &f,
        &[
            "submit",
            BRANCH,
            "--worktree",
            &a,
            "--no-wait",
            "--json",
            "--drive",
            "d1",
        ],
    );
    assert_eq!(code, 0, "{out}");
    let named = json(&out)["id"].as_u64().unwrap();
    assert_eq!(decide(&f, named)["state"], "landed");
    let b = session(&f, "b", "b");
    let unnamed = submit(&f, &b);
    assert_eq!(decide(&f, unnamed)["state"], "landed");

    let (code, out) = sluice(&f, &["outcomes", "--drive", "d1", "--json"]);
    assert_eq!(code, 0, "{out}");
    assert_eq!(read_ids(&json(&out)), [(named, BRANCH.to_string())]);
    let (code, out) = sluice(&f, &["outcomes", "--json"]);
    assert_eq!(code, 0, "{out}");
    assert_eq!(read_ids(&json(&out)), [(unnamed, BRANCH.to_string())]);
}

/// A drive of which this host keeps no store reads as empty, the position
/// as it was given; one whose store cannot be opened gives nothing, names
/// the store and why, keeps the position given, and exits 3.
#[test]
fn a_drive_with_no_store_here_reads_as_empty() {
    let f = setup();
    let (code, out) = sluice(&f, &["outcomes", "--drive", "d9", "--after", "4", "--json"]);
    assert_eq!(code, 0, "{out}");
    let doc = json(&out);
    assert_eq!(doc["outcomes"], serde_json::json!([]), "{doc}");
    assert_eq!(doc["position"], 4, "{doc}");

    f.world.keep_store("d2");
    f.world
        .fail_store_reads("d2", Some("its event log is locked"));
    let (code, out) = sluice(&f, &["outcomes", "--drive", "d2", "--after", "4", "--json"]);
    assert_eq!(code, INTERNAL, "{out}");
    let doc = json(&out);
    assert_eq!(doc["outcomes"], serde_json::json!([]), "{doc}");
    assert_eq!(doc["position"], 4, "{doc}");
    assert_eq!(doc["unread"][0]["store"], "sluice_d2", "{doc}");
    assert!(
        doc["unread"][0]["error"]
            .as_str()
            .unwrap()
            .contains("its event log is locked"),
        "{doc}"
    );
}

/// Without `--json`, `sluice outcomes` prints each delivery past the
/// position as its notice, in the store's order, then `position:` and the
/// number `--after` takes.
#[test]
fn outcomes_prints_each_notice_then_the_position() {
    let f = setup();
    let (landed, blamed) = two_branches(&f);
    let (code, out) = sluice(&f, &["outcomes"]);
    assert_eq!(code, 0, "{out}");
    let lines: Vec<&str> = out.lines().collect();
    assert_eq!(lines.len(), 3, "{out}");
    assert!(
        lines[0].starts_with(&format!("[sluice] #{landed} ")),
        "{out}"
    );
    assert!(
        lines[1].starts_with(&format!("[sluice] #{blamed} ")),
        "{out}"
    );
    let position: u64 = lines[2]
        .strip_prefix("position: ")
        .and_then(|n| n.parse().ok())
        .unwrap_or_else(|| panic!("{out}"));
    let (_, again) = sluice(&f, &["outcomes", "--after", &position.to_string()]);
    assert_eq!(again, format!("position: {position}\n"));
}

/// A branch that cannot be read keeps its place, and `sluice outcomes` with
/// no sluice host reads nothing: with `bolt/y`'s records unreadable, a read
/// gives each delivery whose branch it could read, names `bolt/y` under
/// `unread`, gives as its position the number just before `bolt/y`'s first
/// delivery, so a later read gives it again, and exits 3; and `sluice
/// outcomes` is a read that `sluice host` answers, so a client with no host
/// running starts none, says so and exits 3, as every read does
/// (`sluice-outcomes-reads-every-delivery-after-a-position`).
#[test]
fn an_unreadable_branch_keeps_its_place_in_the_position() {
    let f = setup();
    let (landed, blamed) = two_branches(&f);
    let c = session(&f, "c", "c");
    let third = submit(&f, &c);
    assert_eq!(decide(&f, third)["state"], "landed");
    let blamed_at = status(&f, blamed)["delivery"]["number"].as_u64().unwrap();
    f.world
        .fail_state_reads("bolt/y", Some("remote: Repository not found."));

    let (code, out) = sluice(&f, &["outcomes", "--json"]);
    assert_eq!(code, INTERNAL, "{out}");
    let doc = json(&out);
    assert_eq!(
        read_ids(&doc),
        [(landed, BRANCH.to_string()), (third, BRANCH.to_string())]
    );
    assert_eq!(doc["unread"][0]["branch"], "bolt/y", "{doc}");
    assert!(
        doc["unread"][0]["error"]
            .as_str()
            .unwrap()
            .contains("Repository not found"),
        "{doc}"
    );
    assert_eq!(doc["position"], blamed_at - 1, "{doc}");
    let (code, out) = sluice(&f, &["outcomes"]);
    assert_eq!(code, INTERNAL, "{out}");
    assert!(
        out.contains(&format!("position: {}", blamed_at - 1)),
        "{out}"
    );

    let cli = Cli::try_parse_from(["sluice", "outcomes", "--json"]).unwrap();
    let request = sluice::asks::read_request(&cli, std::path::Path::new("/w/a"))
        .expect("sluice outcomes is a read");
    assert!(
        sluice::host_process::reads::is_read(&request),
        "sluice host answers it as a read, which starts no host: {request:?}"
    );
    assert!(matches!(
        request,
        sluice::host_process::protocol::Request::Outcomes {
            json: true,
            after: None,
            drive: None,
            ..
        }
    ));
}

/// What a pull request shows of submission `id`: its comment, and each of
/// its checks with where it stands.
fn pull_report(f: &Fakes, id: u64) -> (String, Vec<(String, Status)>) {
    let s = sluice_core::Sluice::new(f.seams(), &f.clock);
    let view = s.verdict_of(BRANCH, id).unwrap().expect("a report");
    let names = std::collections::BTreeMap::new();
    let scrub = sluice::scrub::Scrub::new(std::iter::empty());
    let cx = render::Context {
        names: &names,
        repo_url: "https://github.com/o/r".into(),
        log_lines: None,
        read_log: &|_| None,
        scrub: &scrub,
    };
    let checks = view.rows.iter().map(|row| {
        let name = sluice_forge::check_name(&row.task, row.system.as_deref());
        (name, render::row_check(row, &cx).status)
    });
    (render::report(&view, &cx), checks.collect())
}

/// satisfies: settings-check, "What its sender reads", and verdict-report,
/// "A gate that names nothing": a submission blamed for the settings check
/// is reported with its file and line, its gate, its entry and why by a
/// waiting submit, `sluice status <id>`, the pull request's report and
/// their JSON; none names a required check as failed, or offers a run again
/// of unchanged work.
#[test]
fn a_blamed_settings_check_is_reported_with_its_entries() {
    let f = setup();
    let wants = POLICY.replace("[\"#gate\"]", "[\"#gate\", \"#nope\"]");
    let head = f
        .world
        .work(&f.world.tip(BRANCH), &[(POLICY_PATH, Some(&wants))]);
    f.world.session("unit/a", "unit/a", &head);
    let fault = ".config/sluice.toml line 2, the gate of bolt/*, #nope: \
                 no task of the tree has the tag nope";

    let (code, waited) = sluice(&f, &["submit", BRANCH, "--worktree", "unit/a"]);
    assert_eq!(code, FAILED, "{waited}");
    let at = status(&f, 1)["tested"]["combination"]
        .as_str()
        .unwrap()
        .to_string();
    assert!(
        waited.ends_with(&format!(
            "failed: settings check\n  {fault}\n  on {BRANCH} + #1 ({})\n\
             the agent working in unit/a adds the task or stops requiring it, in the same work, \
             and submits again\n",
            &at[..7]
        )),
        "{waited}"
    );
    let (code, told) = sluice(&f, &["status", "1"]);
    assert_eq!(code, 0, "{told}");
    assert!(
        told.contains(&format!("failed: settings check\n  {fault}\n")),
        "{told}"
    );
    let (shown, posted) = pull_report(&f, 1);
    assert_eq!(
        posted,
        [("sluice / settings check".to_string(), Status::Failure)]
    );
    let rows: Vec<&str> = shown.lines().filter(|l| l.starts_with("| 🟥")).collect();
    assert_eq!(
        rows,
        [format!("| 🟥 | `settings check` |  | Failed | {fault} |")],
        "{shown}"
    );
    for text in [&waited, &told, &shown] {
        for not in [
            "src:test",
            "failed: #",
            "not run",
            "same head",
            "log of",
            "0 ran",
        ] {
            assert!(!text.contains(not), "{not} in {text}");
        }
    }

    let refusal = serde_json::json!([{
        "file": ".config/sluice.toml",
        "line": 2,
        "gate": "bolt/*",
        "entry": "#nope",
        "why": "no task of the tree has the tag nope",
    }]);
    let (code, waited) = sluice(&f, &["wait", "1", "--json"]);
    assert_eq!(code, FAILED, "{waited}");
    let record = status(&f, 1);
    for doc in [&json(&waited), &record] {
        let failed = doc["failed"].as_array().unwrap();
        assert_eq!(failed.len(), 1, "{doc}");
        assert_eq!(failed[0]["task"], "settings check", "{doc}");
        assert_eq!(failed[0]["settings"], refusal, "{doc}");
    }
    let checks = record["checks"].as_array().unwrap();
    assert_eq!(checks.len(), 1, "{record}");
    assert_eq!(checks[0]["result"], "failed", "{record}");
    assert_eq!(checks[0]["settings"], refusal, "{record}");
}

/// satisfies: settings-check, "A refusal of a release rule names the rule":
/// a submission blamed for a rule of a release is reported with the rule by
/// a waiting submit, `sluice status <id>`, the pull request's report and
/// their JSON.
#[test]
fn a_blamed_release_rule_is_reported_with_its_name() {
    const PR: &str = ".github/workflows/sluice-pr.yml";
    const OURS: &str = "jobs: { checks: { runs-on: ours } }";
    let f = setup();
    let refusal = sluice_seams::SettingsRefusal {
        file: PR.into(),
        line: Some(1),
        why: "it is not as sluice writes it".into(),
        rule: Some(sluice::profiles::github::readable::FORM.into()),
        ..Default::default()
    };
    let head = f.world.work(&f.world.tip(BRANCH), &[(PR, Some(OURS))]);
    f.world.session("unit/a", "unit/a", &head);
    // Queued by a sluice that did not know the rule.
    assert_eq!(submit(&f, "unit/a"), 1);
    f.world.refuses_workflow(refusal.clone(), OURS);
    let fault = refusal.to_string();
    let rule = "(sluice-runs-in-a-workflow-by-its-own-action)";
    assert!(fault.ends_with(rule), "{fault}");

    let (code, waited) = sluice(&f, &["wait", "1"]);
    assert_eq!(code, FAILED, "{waited}");
    let (code, told) = sluice(&f, &["status", "1"]);
    assert_eq!(code, 0, "{told}");
    let said = format!("failed: settings check\n  {fault}\n");
    for text in [&waited, &told] {
        assert!(text.contains(&said), "{text}");
    }
    let (shown, _) = pull_report(&f, 1);
    let row = format!("| 🟥 | `settings check` |  | Failed | {fault} |");
    assert!(shown.lines().any(|l| l == row), "{shown}");

    let settings = serde_json::json!([refusal]);
    assert!(settings[0]["rule"].is_string(), "{settings}");
    let (code, waited) = sluice(&f, &["wait", "1", "--json"]);
    assert_eq!(code, FAILED, "{waited}");
    let record = status(&f, 1);
    for doc in [&json(&waited), &record] {
        assert_eq!(doc["failed"][0]["settings"], settings, "{doc}");
    }
    assert_eq!(record["checks"][0]["settings"], settings, "{record}");
}

/// satisfies: verdict-report, "A check removed with its task": a landed
/// submission that removes a required check with its task lists it as not
/// asked for, neither passed nor failed, in the wait's words, the status and
/// the pull request's report, whose own check of it is neutral.
#[test]
fn a_dropped_check_is_reported_as_not_asked_for() {
    let f = Fakes::new();
    let had = POLICY.replace("[\"#gate\"]", "[\"#gate\", \"old:test\"]");
    f.world
        .init(BRANCH, &[(POLICY_PATH, &had), ("src/lib", "lib")]);
    f.world.task("src:test", "src/");
    f.world.tagged_task("old:test", "old/", "old");
    f.world
        .drops_when("old:test", |tree| tree.contains_key("src/gone"));
    let head = f.world.work(
        &f.world.tip(BRANCH),
        &[(POLICY_PATH, Some(POLICY)), ("src/gone", Some("1"))],
    );
    f.world.session("unit/a", "unit/a", &head);

    let (code, waited) = sluice(&f, &["submit", BRANCH, "--worktree", "unit/a"]);
    assert_eq!(code, LANDED, "{waited}");
    let says =
        "not asked for: old:test: the tree's policy drops it and no task gives it".to_string();
    let (_, told) = sluice(&f, &["status", "1"]);
    for text in [&waited, &told] {
        let of: Vec<&str> = text.lines().filter(|l| l.contains("old:test")).collect();
        assert_eq!(of, [&says], "{text}");
    }
    let (shown, posted) = pull_report(&f, 1);
    assert_eq!(
        posted,
        [
            ("sluice / src:test".to_string(), Status::Success),
            ("sluice / old:test".to_string(), Status::Neutral),
        ]
    );
    let of: Vec<&str> = shown.lines().filter(|l| l.contains("old:test")).collect();
    assert_eq!(
        of,
        ["| ⬜ | `old:test` |  | Not asked for | the tree's policy drops it and no task gives it |"],
        "{shown}"
    );
    let record = status(&f, 1);
    let results: Vec<(&str, &str)> = record["checks"]
        .as_array()
        .unwrap()
        .iter()
        .map(|c| (c["task"].as_str().unwrap(), c["result"].as_str().unwrap()))
        .collect();
    assert_eq!(results, [("src:test", "passed"), ("old:test", "not-asked")]);
    assert!(record["failed"].as_array().is_none_or(Vec::is_empty));
}
