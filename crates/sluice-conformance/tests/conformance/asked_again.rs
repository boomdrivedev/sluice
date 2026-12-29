//! `sluice check --again`, and a pool whose workflow pushes nothing, on a
//! branch that pushes its runs' files
//! (`sluice-runs-named-checks-at-a-landed-revision-when-asked@6318db541193`).

use std::time::Duration;

use sluice_conformance::{policy, Harness, Rig, BRANCH};
use sluice_core::policy::POLICY_PATH;
use sluice_core::records::{AskedChecks, ResultLine, RunState, State};
use sluice_core::{Answer, Asked, Peer, Sluice, Stands};
use sluice_seams::{Outcome, Rev};

use crate::pushes::{cache, on_remote_policy, pushing, under, until, work_on_a};
use crate::signed_results::{lands, named, work};

/// An ask of `check` at `at`, with `--again` or not, as it is written.
fn ask(h: &Harness, at: &Rev, check: &str, again: bool) -> Answer {
    let s = h.sluice();
    let read = s.read_ask(BRANCH, at.as_str(), &[check.to_string()]);
    let asked = read.unwrap().expect("the ask is taken");
    s.ask_checks(&Asked { again, ..asked }).unwrap()
}

/// How the one check of `answer` stands now, as its wait reads it.
fn stands(h: &Harness, answer: &Answer) -> Stands {
    h.sluice().answer(&answer.asked()).unwrap().checks[0].state
}

/// The same, once it ended.
fn ends(h: &Harness, answer: &Answer) -> Stands {
    until(h, "the ask ends", || stands(h, answer).ended());
    stands(h, answer)
}

/// The entry of the request that `answer` names.
fn entry(h: &Harness, answer: &Answer) -> AskedChecks {
    let id = answer.request.as_ref().expect("a request of its own");
    let doc = h.doc();
    let entry = doc.asked.iter().find(|a| a.id == *id);
    entry.expect("its entry").clone()
}

/// The runs started for `at` that take no saved answer.
fn afresh(h: &Harness, at: &Rev) -> usize {
    let of = |r: &&sluice_seams::RunRequest| r.revision == *at && !r.replay;
    h.requests().iter().filter(of).count()
}

/// The passes of `a:test` that runs by `--again` recorded.
fn passes_again(h: &Harness) -> Vec<ResultLine> {
    let of = |r: &ResultLine| r.again && r.task == "a:test" && r.outcome == Outcome::Pass;
    h.results().into_iter().filter(of).collect()
}

/// `sluice-runs-named-checks-at-a-landed-revision-when-asked@6318db541193`:
/// each request with `--again` is an entry of its own, beside a pass and
/// beside a run under way, with one run that takes no saved answer. A lead
/// that finds it planned plans none, and its wait ends by its own run.
#[test]
fn each_request_again_is_one_run_whoever_leads() {
    let h = pushing();
    let first = work_on_a(&h);
    let at = lands(&h, first);
    let plain = ask(&h, &at, "a:test", false);
    assert_eq!(ends(&h, &plain), Stands::Passed);
    assert_eq!(plain.request, None);

    // Beside that pass, and then beside a run under way.
    h.w().hold_runs(true);
    let one = ask(&h, &at, "a:test", true);
    assert_eq!(stands(&h, &one), Stands::Waiting);
    until(&h, "it runs", || stands(&h, &one) == Stands::Running);
    let two = ask(&h, &at, "a:test", true);
    assert_ne!(one.request, two.request);
    until(&h, "it runs too", || stands(&h, &two) == Stands::Running);
    assert_eq!(
        stands(&h, &plain),
        Stands::Passed,
        "a plain ask reads its own"
    );
    for request in [&one, &two] {
        let entry = entry(&h, request);
        assert!(entry.again);
        assert_eq!(entry.runs.len(), 1);
        assert!(entry.runs[0].no_replay);
    }
    h.w().hold_runs(false);
    h.w().complete_all();
    assert_eq!(ends(&h, &one), Stands::Passed);
    assert_eq!(ends(&h, &two), Stands::Passed);
    assert_eq!(afresh(&h, &at), 2);
    assert_eq!(passes_again(&h).len(), 2);
    assert!(passes_again(&h)
        .iter()
        .all(|r| r.made.as_ref().unwrap().pushed));

    // One whose run is planned, and that no computer has taken: another host
    // leads, plans none, and runs that one.
    h.w().no_room();
    let three = ask(&h, &at, "a:test", true);
    h.step();
    assert_eq!(entry(&h, &three).runs[0].state, RunState::Open);
    let b = || -> Sluice<'_> {
        h.w().be_host("b");
        h.w().signs_as("box");
        h.sluice().as_peer(Peer {
            name: "b".into(),
            repository: "this-repository".into(),
            lease: Duration::from_secs(300),
            alive: Duration::from_secs(120),
            signer: Some("box".into()),
            systems: None,
            expire_after: sluice_core::EXPIRE_AFTER,
            version: None,
        })
    };
    for _ in 0..8 {
        b().step(BRANCH).unwrap();
        h.w().advance(chrono::Duration::minutes(6));
    }
    assert_eq!(h.doc().lead.as_deref(), Some("b"));
    let answer = b().answer(&three.asked()).unwrap();
    assert_eq!(answer.checks[0].state, Stands::Passed, "{answer:?}");
    assert_eq!(entry(&h, &three).runs.len(), 1);
    assert_eq!(afresh(&h, &at), 3);
}

/// `a-flaky-key-reads-as-the-policy-says-whatever-came-first@7671dffad8d1`: a
/// pass or a fail by `--again` is held by no key. The key reads as it did
/// before to a plain ask, to a combination, and to the runner's saved answer.
#[test]
fn a_run_again_changes_how_no_key_reads() {
    // It passed, and a run again fails.
    let h = pushing();
    let first = work_on_a(&h);
    let at = lands(&h, first);
    let names = named(&h, &at);
    let plain = ask(&h, &at, "a:test", false);
    assert_eq!(ends(&h, &plain), Stands::Passed);
    h.w().flaky("a:test", &[Outcome::Fail]);
    let again = ask(&h, &at, "a:test", true);
    assert_eq!(ends(&h, &again), Stands::Failed);
    assert_eq!(stands(&h, &plain), Stands::Passed);
    let away = work(&h, "away", "a/lib", "a3");
    lands(&h, away);
    let back = work(&h, "back", "a/lib", "a2");
    let back = lands(&h, back);
    assert_eq!(
        named(&h, &back)["a:test"],
        names["a:test"],
        "its saved pass"
    );
    let page = work(&h, "page", "docs/one", "1");
    assert_eq!(named(&h, &lands(&h, page)), named(&h, &back));

    // It passed and failed, which `flaky = "fail"` reads as failed, and a run
    // again passes.
    let h = pushing();
    let first = work_on_a(&h);
    let at = lands(&h, first);
    h.w().flaky("a:test", &[Outcome::Fail]);
    let plain = ask(&h, &at, "a:test", false);
    assert_eq!(ends(&h, &plain), Stands::Failed);
    let away = work(&h, "away", "a/lib", "a3");
    lands(&h, away);
    let fails = |name: &str| {
        let id = work(&h, name, "a/lib", "a2");
        until(&h, "it ends", || h.sub(id).state.is_out());
        assert_eq!(h.sub(id).state, State::Failed, "{name}");
    };
    fails("before");
    let again = ask(&h, &at, "a:test", true);
    assert_eq!(ends(&h, &again), Stands::Passed);
    assert_eq!(stands(&h, &plain), Stands::Failed);
    fails("after");
}

/// `a-landing-commit-names-the-signed-result-of-each-check-that-makes-files@1ba0b71e8f78`:
/// a page that lands after a pass by `--again` names that pass in place of
/// the copied one, and the next copies it; work that changes the check names
/// its own run.
#[test]
fn a_repair_takes_the_place_of_a_copied_signed_result() {
    let h = pushing();
    let first = work_on_a(&h);
    let at = lands(&h, first);
    let before = named(&h, &at);
    h.w().advance(chrono::Duration::hours(1));
    let again = ask(&h, &at, "a:test", true);
    assert_eq!(ends(&h, &again), Stands::Passed);
    let [pass] = &passes_again(&h)[..] else {
        panic!("one pass by --again");
    };
    let repair = pass.made.as_ref().expect("its files").signed.clone();
    assert_ne!(repair, before["a:test"]);

    for (name, path) in [("one", "docs/one"), ("two", "docs/two")] {
        let page = work(&h, name, path, "1");
        let landed = lands(&h, page);
        assert!(h.message(&landed).contains("beside the queue"));
        let named = named(&h, &landed);
        assert_eq!(named["a:test"], repair, "{name}");
        assert_eq!(named["b:test"], before["b:test"], "{name}");
    }

    let again = ask(&h, &h.tip(), "a:test", true);
    assert_eq!(ends(&h, &again), Stands::Passed);
    let own = work(&h, "own", "a/lib", "a3");
    let landed = lands(&h, own);
    let named = named(&h, &landed);
    let repairs: Vec<String> = passes_again(&h)
        .into_iter()
        .map(|r| r.made.unwrap().signed)
        .collect();
    assert!(!repairs.contains(&named["a:test"]), "its own run's");
    assert_eq!(named["b:test"], before["b:test"]);
}

/// `a-landing-commit-names-the-signed-result-of-each-check-that-makes-files@1ba0b71e8f78`,
/// `each-required-check-of-a-landing-is-satisfied-by-trusted-results@58d621bb6377`:
/// where the gate's checks run in places that have nothing in common, a check
/// that a tag holds is found by the places of its tag: its landing names its
/// own run, and a pass by `--again` takes the place of the copied trailer.
#[test]
fn a_tags_check_is_found_by_the_places_of_its_tag() {
    let pools = "\n[pools.east]\nhosts = {}\nsigner = \"box\"\n\
                 \n[pools.west]\nhosts = {}\nsigner = \"box\"\n\
                 \n[runs_on]\n\"#gate\" = [\"east\"]\n\"c:site\" = [\"west\"]\n";
    let policy = on_remote_policy(false, &(cache() + pools));
    let h = under(&policy.replace("[\"#gate\"]\n", "[\"#gate\", \"c:site\"]\n"));
    h.w().tagged_task("c:site", "c/", "site");
    for check in ["a:test", "b:test", "c:site"] {
        h.w().makes_files(check);
    }
    let first = work_on_a(&h);
    let before = named(&h, &lands(&h, first));
    let checks: Vec<&str> = before.keys().map(String::as_str).collect();
    assert_eq!(checks, ["a:test", "b:test", "c:site"]);
    assert_eq!(h.sub(first).attempt, 1);

    let change = work(&h, "change", "a/lib", "a3");
    let at = lands(&h, change);
    let after = named(&h, &at);
    assert_ne!(after["a:test"], before["a:test"], "its own run's");
    assert_eq!(after["b:test"], before["b:test"], "copied");
    assert_eq!(after["c:site"], before["c:site"], "copied");

    h.w().advance(chrono::Duration::hours(1));
    let again = ask(&h, &at, "a:test", true);
    assert_eq!(ends(&h, &again), Stands::Passed);
    let repair = passes_again(&h).pop().expect("a pass by --again");
    let page = work(&h, "page", "docs/one", "1");
    let page = named(&h, &lands(&h, page));
    assert_eq!(page["a:test"], repair.made.expect("its files").signed);
    assert_eq!(page["c:site"], before["c:site"]);
}

/// The branch, which pushes its runs' files where `more` names it, with a pool
/// alone for its checks, whose workflow runs from `main`.
fn with_pool(more: &str) -> Harness {
    let p = policy(false, "fail", 4).replace(
        "trust = [\"open\", \"sandbox\", \"container\"]\n",
        "trust = [\"box\", \"forge\"]\nremote = \"origin\"\nsystems = [\"macos-arm64\"]\n",
    ) + "\n[signers.box]\nssh = \"box ssh-ed25519 AAAA\"\n\
         \n[signers.forge]\ngithub = { workflow = \".github/workflows/sluice.yml\", ref = \"refs/heads/main\" }\n\
         \n[pools.forge]\ngithub = { workflow = \".github/workflows/sluice.yml\" }\nsigner = \"forge\"\n\
         runners = { macos-arm64 = \"macos-15\" }\n\
         \n[systems]\nmacos-arm64 = { os = \"macos\", arch = \"aarch64\" }\n"
        + more;
    let h = Harness::new(&p).as_peer(Peer {
        name: "a".into(),
        repository: "this-repository".into(),
        lease: Duration::from_secs(300),
        alive: Duration::from_secs(120),
        signer: Some("box".into()),
        systems: None,
        expire_after: sluice_core::EXPIRE_AFTER,
        version: None,
    });
    h.w().be_host("a");
    h.w().signs_as("box");
    h.w().no_room();
    h
}

/// `a-run-takes-the-same-steps-on-every-machine@3b672e481dce`: a pool whose
/// workflow runs from a policy that names no push is given no run of a check
/// that makes files. What the combination waits for names the pool, the branch
/// and the file; the next round after that file names the push starts the job.
#[test]
fn a_pool_whose_commit_names_no_push_gets_no_run_that_makes_files() {
    // The policy of `main`, with the push or without it.
    let main = |h: &Harness, push: bool| {
        let policy = h.file(&h.tip(), POLICY_PATH).unwrap().replace(&cache(), "");
        let policy = policy
            + if push {
                "\n[cache]\npush = \"other {folder}\"\n"
            } else {
                ""
            };
        let at = h
            .w()
            .work(&h.tip(), &[(POLICY_PATH, Some(policy.as_str()))]);
        h.w().set_branch("main", &at);
    };
    let waits = |h: &Harness| -> Vec<(String, String)> {
        let views = h.sluice().overview(None).unwrap();
        let view = views.into_iter().find(|v| v.branch == BRANCH).unwrap();
        view.candidates
            .into_iter()
            .flat_map(|c| c.waiting)
            .collect()
    };
    let h = with_pool(&cache());
    h.w().makes_files("a:test");
    main(&h, false);
    work_on_a(&h);
    for _ in 0..3 {
        h.step();
        assert!(h.w().launches().is_empty(), "no job starts");
        let why = "it runs from main, whose .config/sluice.toml names no [cache] push";
        assert_eq!(waits(&h), [("forge".to_string(), why.to_string())]);
    }
    main(&h, true);
    h.step();
    assert_eq!(h.w().launches().len(), 1);
    assert!(waits(&h).is_empty());

    // A run that makes no file goes to it, and so does each run of a branch
    // that pushes nothing.
    for (more, makes) in [(cache(), false), (String::new(), true)] {
        let h = with_pool(&more);
        if makes {
            h.w().makes_files("a:test");
        }
        main(&h, false);
        work_on_a(&h);
        h.step();
        assert_eq!(h.w().launches().len(), 1, "{more:?}");
        assert!(waits(&h).is_empty());
    }
    // A check asked for says the same of it.
    let h = with_pool(&cache());
    h.w().makes_files("a:test");
    main(&h, false);
    let asked = ask(&h, &h.tip(), "a:test", false);
    h.step();
    let answer = h.sluice().answer(&asked.asked()).unwrap();
    let why = answer.checks[0].runs[0].why.clone().unwrap();
    assert!(
        why.starts_with("the pool forge takes none of it: "),
        "{why}"
    );
}
