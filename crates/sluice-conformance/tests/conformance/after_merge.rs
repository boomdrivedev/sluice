//! The checks that a branch's policy names after each merge
//! (`the-policy-names-the-checks-that-run-after-each-merge@a2f57776ffc8`): the
//! lead asks for them at the merged commit, no merge waits for one, and the
//! branch's status shows what they came to.

use std::collections::BTreeMap;
use std::time::Duration;

use sluice_conformance::{policy, Harness, Rig, BRANCH};
use sluice_core::policy::POLICY_PATH;
use sluice_core::records::{AskedChecks, Beside, Event, RunState, State};
use sluice_core::{
    AfterMerge, Asked, CheckAnswer, Peer, Sluice, Stands, Step, SubmitHead, SubmitRequest,
};
use sluice_seams::{Holder, Outcome, Rev};

/// The bolt with its records on `origin`, hosts of `linux-x64` signing as
/// `box`, `b:gpu` asked on `macos-arm64` alone, and `list`, the line of its
/// `after_merge`.
fn listing(list: &str) -> String {
    policy(false, "fail", 4).replace(
        "trust = [\"open\", \"sandbox\", \"container\"]\n",
        &format!(
            "trust = [\"box\"]\nremote = \"origin\"\nsystems = [\"linux-x64\"]\n{list}\n\
             \n[branches.\"bolt/*\".systems_for]\n\"b:gpu\" = [\"macos-arm64\"]\n"
        ),
    ) + "\n[signers.box]\nssh = \"box ssh-ed25519 AAAA\"\n\n[systems]\n\
         linux-x64 = { os = \"linux\", arch = \"x86_64\" }\n\
         macos-arm64 = { os = \"macos\", arch = \"aarch64\" }\n"
}

const E2E: &str = "after_merge = [\"#e2e\"]";
const E2E_AND_GPU: &str = "after_merge = [\"#e2e\", \"b:gpu\"]";

/// The three projects under `policy`, with checks that no branch requires:
/// `a:e2e` under the tag `e2e`, `b:gpu` and `c:load`.
fn rig(policy: &str) -> Harness {
    let h = Harness::new(policy);
    h.w().tagged_task("a:e2e", "a/", "e2e");
    h.w().tagged_task("b:gpu", "b/", "gpu");
    h.w().tagged_task("c:load", "c/", "load");
    h.w().signs_as("box");
    h
}

/// [`rig`], whose clock goes on by [`a_minute`] and its like alone.
fn paused(policy: &str) -> Harness {
    let h = rig(policy);
    h.w().stop_clock();
    h
}

/// The host `name`, which runs `systems`.
fn host<'a>(h: &'a Harness, name: &str, systems: &str) -> Sluice<'a> {
    h.w().be_host(name);
    h.sluice().as_peer(Peer {
        name: name.into(),
        repository: "this-repository".into(),
        lease: Duration::from_secs(300),
        alive: Duration::from_secs(120),
        signer: Some("box".into()),
        systems: Some(vec![systems.into()]),
        expire_after: sluice_core::EXPIRE_AFTER,
        version: None,
    })
}

fn on<'a>(h: &'a Harness, name: &str) -> Sluice<'a> {
    host(h, name, "linux-x64")
}

/// The one machine that may run `b:gpu`.
fn mac(h: &Harness) -> Sluice<'_> {
    host(h, "mac", "macos-arm64")
}

/// Rounds of `a`, which leads, until one changes nothing.
fn settle(h: &Harness) {
    for _ in 0..64 {
        let before = (h.w().version(BRANCH), h.w().made_places().len());
        on(h, "a").step(BRANCH).expect("a round runs");
        if before == (h.w().version(BRANCH), h.w().made_places().len()) {
            return;
        }
    }
    panic!("{BRANCH} never settled");
}

/// Rounds of `a` until submission `id` landed: its commit on the branch.
fn landed(h: &Harness, id: u64) -> Rev {
    for _ in 0..10 {
        let sub = h.sub(id);
        if sub.state == State::Landed {
            return sub.landed_as.expect("the commit it landed as");
        }
        on(h, "a").step(BRANCH).expect("a round runs");
    }
    panic!("#{id} did not land: {:?}", h.sub(id));
}

fn submits(h: &Harness, unit: &str, changes: &[(&str, Option<&str>)]) -> u64 {
    h.work(unit, unit, changes);
    h.submit(unit)
}

/// [`submits`], from a session on `a`: the host that work is submitted on is
/// the one that tells its outcome, so `a`'s rounds tell this one's.
fn submits_on_a(h: &Harness, unit: &str, changes: &[(&str, Option<&str>)]) -> u64 {
    let a = on(h, "a");
    h.work(unit, unit, changes);
    h.w().from_host(unit, "a");
    let request = SubmitRequest {
        head: SubmitHead::Worktree(h.place(unit)),
        branch: BRANCH.into(),
        after: Vec::new(),
        priority: 0,
        subject: None,
        trace: None,
        drive: None,
    };
    a.submit(&request).unwrap().expect("accepted").id
}

/// Work with `changes` merged by `a`, what its merge asks for left to the
/// next round or run in this one: the merged commit.
fn merges(h: &Harness, unit: &str, changes: &[(&str, Option<&str>)]) -> Rev {
    let id = submits(h, unit, changes);
    landed(h, id)
}

/// Merge `n`, which changes what `a:e2e` reads.
fn merge(h: &Harness, n: u32) -> Rev {
    let text = format!("a{n}0");
    merges(h, &format!("unit/{n}"), &[("a/lib", Some(&text))])
}

/// Merge `n`, whose list then runs until it is told to end.
fn merge_held(h: &Harness, n: u32) -> Rev {
    let text = format!("a{n}0");
    let id = submits(h, &format!("unit/{n}"), &[("a/lib", Some(&text))]);
    on(h, "a").step(BRANCH).unwrap();
    assert_eq!(h.sub(id).state, State::Testing);
    h.w().hold_runs(true);
    let at = landed(h, id);
    settle(h);
    h.w().hold_runs(false);
    at
}

/// Each ask of the list that the records keep, in order.
fn lists(h: &Harness) -> Vec<(Rev, Vec<String>)> {
    let asks = h.doc().after_merge_asks.into_iter();
    asks.map(|ask| (ask.revision, ask.checks)).collect()
}

/// The commits of [`lists`].
fn listed(h: &Harness) -> Vec<Rev> {
    lists(h).into_iter().map(|(at, _)| at).collect()
}

/// What was asked for at `at`.
fn entry(h: &Harness, at: &Rev) -> AskedChecks {
    h.doc().asked_at(at).expect("an ask there").clone()
}

/// How `check` stands at `at`, as `sluice check --status` reads it: as the
/// host holds the branch.
fn status_at(h: &Harness, at: &Rev, check: &str) -> CheckAnswer {
    let s = on(h, "a").holding();
    let answer = s.checks_status(BRANCH, at.as_str(), &[check.to_string()]);
    answer.unwrap().expect("the branch holds it").checks[0].clone()
}

fn stands(h: &Harness, at: &Rev, check: &str) -> Stands {
    status_at(h, at, check).state
}

/// Somebody asks for `check` at `at`.
fn ask(h: &Harness, at: &Rev, check: &str, again: bool) {
    let s = on(h, "a");
    let asked = s.read_ask(BRANCH, at.as_str(), &[check.to_string()]);
    let asked = asked.unwrap().expect("the ask is taken");
    s.ask_checks(&Asked { again, ..asked }).unwrap();
}

/// The branch's status of its list, which has one.
fn after_merge(h: &Harness) -> AfterMerge {
    let status = on(h, "a").status(BRANCH).unwrap();
    status.after_merge.expect("a branch with a list")
}

/// The failures that stand on the branch, by check and commit.
fn failed(h: &Harness) -> Vec<(String, Rev)> {
    let failed = after_merge(h).failed.into_iter();
    failed.map(|f| (f.check.check, f.revision)).collect()
}

/// How often `task` ran, a pass that the runner's cache gave apart.
fn ran(h: &Harness, task: &str) -> usize {
    let observed = h.w().observed();
    observed.iter().filter(|(name, _, _)| name == task).count()
}

/// `a` finds nothing in play, and reads no revision of the branch to learn it.
fn is_idle(h: &Harness) {
    let read = h.w().revision_reads();
    assert!(!on(h, "a").in_play(BRANCH).unwrap());
    assert_eq!(h.w().revision_reads(), read, "an idle pass read the branch");
}

fn a_minute(h: &Harness) {
    h.w().advance(chrono::Duration::seconds(60));
}

/// satisfies: after-merge-checks, "The list is no part of the gate": a list
/// that names a check no task gives, and one that `[runs_on]` leaves no place,
/// fail no settings check.
#[test]
fn a_list_after_a_merge_fails_no_settings_check() {
    let pool = "\n[signers.forge]\ngithub = { workflow = \".github/workflows/sluice.yml\", ref = \"refs/heads/main\" }\n\
                \n[pools.forge]\ngithub = { workflow = \".github/workflows/sluice.yml\" }\nsigner = \"forge\"\n\
                runners = { linux-x64 = \"ubuntu-24.04\" }\n\
                \n[runs_on]\n\"c:load\" = [\"forge\"]\n\"c:*\" = [\"hosts\"]\n";
    let trusted = |list: &str| {
        listing(list).replace("trust = [\"box\"]", "trust = [\"box\", \"forge\"]") + pool
    };
    for list in ["[\"#nothing\", \"no:task\"]", "[\"c:load\"]"] {
        let h = rig(&trusted(""));
        let listed = trusted(&format!("after_merge = {list}"));
        let at = merges(&h, "unit/list", &[(POLICY_PATH, Some(&listed))]);
        assert_eq!(h.tip(), at, "{list}");
        // And the next merge is judged under it.
        let next = merge(&h, 1);
        assert_eq!(h.tip(), next, "{list}");
    }
}

/// satisfies: after-merge-checks, "The lead asks for the list at the merged
/// commit", "The list is read from the branch's current revision", "Merges
/// that land together ask once".
#[test]
fn the_list_is_asked_for_at_each_merged_commit() {
    // Nothing is, on a branch where no work landed.
    let h = rig(&listing("after_merge = [\"#e2e\", \"c:load\"]"));
    settle(&h);
    h.elsewhere(&[("c/lib", Some("c9"))]);
    settle(&h);
    assert!(lists(&h).is_empty() && h.doc().asked.is_empty());

    // A landing does, whole.
    let one = merge(&h, 1);
    settle(&h);
    let names = |of: &[&str]| -> Vec<String> { of.iter().map(|c| c.to_string()).collect() };
    let both = names(&["#e2e", "c:load"]);
    assert_eq!(lists(&h), [(one.clone(), both.clone())]);
    assert_eq!(stands(&h, &one, "#e2e"), Stands::Passed);
    assert_eq!(stands(&h, &one, "c:load"), Stands::Passed);

    // So does a landing beside the queue.
    h.w().hold_runs(true);
    submits(&h, "unit/b", &[("b/lib", Some("b2"))]);
    on(&h, "a").step(BRANCH).unwrap();
    let docs = submits(&h, "unit/docs", &[("docs/guide.md", Some("guide"))]);
    let beside = landed(&h, docs);
    assert_eq!(h.sub(docs).beside, Some(Beside::Landed));
    settle(&h);
    assert_eq!(lists(&h).last(), Some(&(beside, both.clone())));
    h.w().hold_runs(false);
    h.w().complete_all();
    settle(&h);

    // The landing that takes a name off asks for it no more, and the one that
    // adds a name asks for it, each at its own commit.
    let less = listing("after_merge = [\"c:load\"]");
    let two = merges(&h, "unit/less", &[(POLICY_PATH, Some(&less))]);
    settle(&h);
    assert_eq!(lists(&h).last(), Some(&(two, names(&["c:load"]))));
    let more = listing("after_merge = [\"c:load\", \"#e2e\"]");
    let three = merges(&h, "unit/more", &[(POLICY_PATH, Some(&more))]);
    settle(&h);
    let last = (three, names(&["c:load", "#e2e"]));
    assert_eq!(lists(&h).last(), Some(&last));

    // Three that land together ask once, at the newest.
    let h = rig(&listing(E2E).replace("batch = false", "batch = true"));
    let ids: Vec<u64> = ["a", "b", "c"]
        .iter()
        .map(|p| {
            submits(
                &h,
                &format!("unit/{p}"),
                &[(&format!("{p}/lib"), Some("2"))],
            )
        })
        .collect();
    settle(&h);
    assert_eq!(h.moves(), 1, "landed in one move");
    let last = h.sub(ids[2]).landed_as.unwrap();
    assert_eq!(last, h.tip());
    assert_eq!(listed(&h), [last]);

    // No list, and nothing is asked for.
    for none in ["", "after_merge = []"] {
        let h = rig(&listing(none));
        merge(&h, 1);
        settle(&h);
        assert!(lists(&h).is_empty() && h.doc().asked.is_empty(), "{none}");
        is_idle(&h);
    }
}

/// satisfies: after-merge-checks, "The lead asks for the list at the merged
/// commit", "A host that does not lead"; "A lead writes the ask that is
/// missing".
#[test]
fn a_new_lead_writes_the_lists_missing_ask() {
    // `a` landed, and stopped before it asked.
    let h = rig(&listing(E2E));
    h.w().tasks_unread("#e2e", Some("the runner went away"));
    let one = merge(&h, 1);
    settle(&h);
    h.w().tasks_unread("#e2e", None);
    assert_eq!(h.doc().merged, Some(one.clone()));
    assert!(on(&h, "b").in_play(BRANCH).unwrap(), "b looks once");
    assert_eq!(on(&h, "b").step(BRANCH).unwrap(), Step::Led);
    assert!(lists(&h).is_empty(), "b does not lead");
    assert!(!on(&h, "b").in_play(BRANCH).unwrap(), "a is to ask for it");

    // `b` takes the branch over, with nothing else in its queue.
    h.w().flaky("a:e2e", &[Outcome::Fail]);
    h.w().advance(chrono::Duration::minutes(6));
    assert!(on(&h, "b").in_play(BRANCH).unwrap());
    assert_eq!(on(&h, "b").step(BRANCH).unwrap(), Step::Stepped);
    for _ in 0..3 {
        on(&h, "b").step(BRANCH).unwrap();
    }
    assert_eq!(h.doc().lead.as_deref(), Some("b"));
    assert_eq!(listed(&h), std::slice::from_ref(&one));
    assert_eq!(stands(&h, &one, "#e2e"), Stands::Failed);
    assert_eq!(ran(&h, "a:e2e"), 1);

    // It starts again, and asks no second time for what its records hold.
    h.w().restarts("b");
    for _ in 0..3 {
        on(&h, "b").step(BRANCH).unwrap();
    }
    assert_eq!(listed(&h), [one]);
    assert_eq!(ran(&h, "a:e2e"), 1);
    assert!(!on(&h, "b").in_play(BRANCH).unwrap());
}

/// satisfies: after-merge-checks, "A check of the list that runs goes on to
/// its end", "A waiting check of the list moves on to the newest commit",
/// "What somebody else asked for stays at its commit".
#[test]
fn the_list_runs_next_at_the_newest_merge() {
    // It runs at the first of four.
    let h = rig(&listing(E2E));
    let a = merge_held(&h, 1);
    assert_eq!(stands(&h, &a, "#e2e"), Stands::Running);
    let [b, c, d] = [2, 3, 4].map(|n| merge(&h, n));
    settle(&h);
    assert_eq!(h.tip(), d);
    assert_eq!(listed(&h), std::slice::from_ref(&a));
    assert_eq!(stands(&h, &a, "#e2e"), Stands::Running);
    h.w().complete_all();
    settle(&h);
    assert_eq!(listed(&h), [a.clone(), d.clone()]);
    assert_eq!(stands(&h, &a, "#e2e"), Stands::Passed);
    assert_eq!(stands(&h, &d, "#e2e"), Stands::Passed);
    for between in [&b, &c] {
        assert!(h.doc().asked_at(between).is_none());
    }
    assert_eq!(ran(&h, "a:e2e"), 2);
    // Nothing landed since, so nothing is asked for again.
    a_minute(&h);
    settle(&h);
    assert_eq!(listed(&h).len(), 2);
    assert_eq!(ran(&h, "a:e2e"), 2);

    // A check that no machine may run waits, and holds nothing up.
    let h = rig(&listing(E2E_AND_GPU));
    let a = merge(&h, 1);
    settle(&h);
    assert_eq!(stands(&h, &a, "#e2e"), Stands::Passed);
    assert_eq!(stands(&h, &a, "b:gpu"), Stands::Waiting);
    let b = merge(&h, 2);
    settle(&h);
    assert_eq!(listed(&h), [a.clone(), b.clone()]);
    assert_eq!(stands(&h, &b, "#e2e"), Stands::Passed);
    assert_eq!(stands(&h, &b, "b:gpu"), Stands::Waiting);
    assert!(entry(&h, &a).ended(), "it waits at the first no longer");

    // Somebody asks for it there too, so there it stays.
    ask(&h, &b, "b:gpu", false);
    settle(&h);
    let c = merge(&h, 3);
    settle(&h);
    assert_eq!(listed(&h).last(), Some(&c));
    assert_eq!(stands(&h, &b, "b:gpu"), Stands::Waiting);
    assert_eq!(stands(&h, &c, "b:gpu"), Stands::Waiting);

    // A machine comes, and runs it at each of those and not at the first.
    for _ in 0..4 {
        mac(&h).step(BRANCH).unwrap();
        settle(&h);
    }
    assert_eq!(stands(&h, &b, "b:gpu"), Stands::Passed);
    assert_eq!(stands(&h, &c, "b:gpu"), Stands::Passed);
    let of_gpu = |r: &&sluice_seams::RunRequest| r.required == ["b:gpu"];
    let requests = h.requests();
    let at: Vec<&Rev> = requests
        .iter()
        .filter(of_gpu)
        .map(|r| &r.revision)
        .collect();
    assert_eq!(at.len(), 2, "{at:?}");
    assert!(!at.contains(&&a), "not where it was given up");
}

/// satisfies: after-merge-checks, "A check of the list that runs goes on to
/// its end", "A waiting check of the list moves on to the newest commit": a
/// run of the list that was lost is tried again at its commit while a machine
/// may take it, and moves on once none may.
#[test]
fn a_lost_run_of_the_list_is_tried_again_at_its_commit() {
    for comes_back in [true, false] {
        let h = paused(&listing("after_merge = [\"b:gpu\"]"));
        let a = merge(&h, 1);
        settle(&h);
        let rounds_of_mac = || {
            for _ in 0..4 {
                mac(&h).step(BRANCH).unwrap();
                settle(&h);
            }
        };
        h.w().hold_runs(true);
        rounds_of_mac();
        h.w().hold_runs(false);
        assert_eq!(stands(&h, &a, "b:gpu"), Stands::Running);
        let b = merge(&h, 2);
        settle(&h);
        assert_eq!(listed(&h), std::slice::from_ref(&a));

        // The one machine for it loses it, and does not take the retry yet.
        h.w().lose(&a);
        mac(&h).step(BRANCH).unwrap();
        settle(&h);
        settle(&h);
        let runs = entry(&h, &a).runs;
        assert_eq!(runs.len(), 2);
        assert_eq!((runs[1].state, runs[1].follows), (RunState::Open, Some(0)));
        assert_eq!(listed(&h), std::slice::from_ref(&a));

        match comes_back {
            true => {
                rounds_of_mac();
                assert_eq!(stands(&h, &a, "b:gpu"), Stands::Passed);
                assert_eq!(listed(&h), [a, b.clone()]);
            }
            false => {
                // It shows no sign of life, so no machine may take the retry.
                for _ in 0..5 {
                    a_minute(&h);
                    settle(&h);
                }
                assert_eq!(listed(&h), [a.clone(), b.clone()]);
                assert!(entry(&h, &a).ended());
                assert_eq!(stands(&h, &a, "b:gpu"), Stands::PassedOver);
                rounds_of_mac();
                assert_eq!(entry(&h, &a).runs.len(), 2, "none more there");
            }
        }
        assert_eq!(stands(&h, &b, "b:gpu"), Stands::Passed);
    }
}

/// satisfies: after-merge-checks, "The list runs as asked checks do", "The
/// list is no part of the gate".
#[test]
fn no_merge_waits_for_the_list() {
    // A merge while the list runs, and a `sluice check` that joins the run.
    let h = rig(&listing(E2E));
    let a = merge_held(&h, 1);
    let started = h.started().len();
    ask(&h, &a, "#e2e", false);
    settle(&h);
    assert_eq!(h.started().len(), started, "no second run");
    assert_eq!(entry(&h, &a).runs.len(), 1);
    merge(&h, 2);
    assert_eq!(stands(&h, &a, "#e2e"), Stands::Running);
    h.w().complete_all();
    settle(&h);
    assert_eq!(stands(&h, &a, "#e2e"), Stands::Passed);
    let signed = h.results().into_iter();
    let signed = signed.filter(|r| r.task == "a:e2e" && r.combination == a);
    let signers: Vec<Option<String>> = signed.map(|r| r.signer).collect();
    assert_eq!(signers, [Some("box".to_string())]);

    // Somebody asked first, before the lead could look at the list.
    for (outcome, comes_to) in [
        (Outcome::Pass, Stands::Passed),
        (Outcome::Fail, Stands::Failed),
    ] {
        let h = paused(&listing(E2E));
        h.w().flaky("a:e2e", &[outcome]);
        h.w().tasks_unread("#e2e", Some("the runner went away"));
        let a = merge(&h, 1);
        h.w().tasks_unread("#e2e", None);
        ask(&h, &a, "#e2e", false);
        settle(&h);
        assert!(lists(&h).is_empty());
        assert_eq!(stands(&h, &a, "#e2e"), comes_to);
        a_minute(&h);
        settle(&h);
        assert_eq!(listed(&h), std::slice::from_ref(&a));
        assert_eq!(ran(&h, "a:e2e"), 1);
        assert_eq!(stands(&h, &a, "#e2e"), comes_to);
        let failure = [("#e2e".to_string(), a)];
        let stand = match outcome {
            Outcome::Fail => &failure[..],
            _ => &[],
        };
        assert_eq!(failed(&h), stand);
    }

    // Room for one: the combination's run starts, and the list's after it.
    let h = paused(&listing(E2E));
    h.w().tasks_unread("#e2e", Some("the runner went away"));
    let a = merge(&h, 1);
    h.w().tasks_unread("#e2e", None);
    settle(&h);
    a_minute(&h);
    h.w().hold_runs(true);
    h.w().host_limit(1);
    let before = h.started().len();
    let two = submits(&h, "unit/2", &[("a/lib", Some("a20"))]);
    settle(&h);
    assert_eq!(h.started().len(), before + 1);
    assert_eq!(h.sub(two).state, State::Testing);
    assert_eq!(listed(&h), std::slice::from_ref(&a));
    assert_eq!(entry(&h, &a).runs[0].state, RunState::Open);
    h.w().hold_runs(false);
    h.w().complete_all();
    let two = landed(&h, two);
    settle(&h);
    assert_eq!(stands(&h, &two, "#e2e"), Stands::Passed);

    // A failure undoes nothing, blames nobody and tells nobody.
    let h = rig(&listing(E2E));
    h.w().flaky("a:e2e", &[Outcome::Fail]);
    let one = submits_on_a(&h, "unit/1", &[("a/lib", Some("a10"))]);
    let a = landed(&h, one);
    settle(&h);
    assert_eq!(stands(&h, &a, "#e2e"), Stands::Failed);
    let started = h.started().len();
    settle(&h);
    assert_eq!(h.started().len(), started, "nothing is started for it");
    let sub = h.sub(one);
    assert_eq!((sub.state, sub.failed.len()), (State::Landed, 0));
    assert_eq!(h.delivered_to("unit/1").len(), 1, "its landing alone");
    let blamed = |e: &Event| matches!(e, Event::Blamed { .. });
    assert!(!h.events().iter().any(blamed));
    let next = merge(&h, 2);
    assert_eq!(h.tip(), next);
}

/// satisfies: after-merge-checks, "A name of the list that no task has stops
/// no other".
#[test]
fn a_name_no_task_has_stops_no_other_of_the_list() {
    let list = "after_merge = [\"#typo\", \"#e2e\", \"c:load\"]";
    let h = rig(&listing(list));
    h.w().keeps_out("c:load");
    let one = merge(&h, 1);
    settle(&h);
    assert_eq!(lists(&h), [(one.clone(), vec!["#e2e".to_string()])]);
    assert_eq!(stands(&h, &one, "#e2e"), Stands::Passed);
    // The next merge gives them their tasks.
    h.w().tagged_task("a:typo", "a/", "typo");
    h.w().lets_run("c:load");
    let two = merge(&h, 2);
    settle(&h);
    let all = ["#typo", "#e2e", "c:load"].map(str::to_string).to_vec();
    assert_eq!(lists(&h).last(), Some(&(two, all)));

    // With no name to ask for, the runner is read once for each merge.
    let reads = |list: &str| {
        let h = rig(&listing(list));
        merge(&h, 1);
        settle(&h);
        let read = h.w().tasks_asked();
        for _ in 0..5 {
            a_minute(&h);
            settle(&h);
        }
        assert_eq!(h.w().tasks_asked(), read, "{list}: read again");
        assert!(lists(&h).is_empty() && h.doc().asked.is_empty());
        is_idle(&h);
        read
    };
    assert_eq!(reads("after_merge = [\"#typo\"]"), reads("") + 1);

    // A runner that cannot name them fails no round, and is asked again a
    // minute later at the earliest.
    let h = paused(&listing(E2E));
    h.w().tasks_unread("#e2e", Some("the runner went away"));
    let one = merge(&h, 1);
    settle(&h);
    let read = h.w().tasks_asked();
    let rounds = |later: i64| {
        h.w().advance(chrono::Duration::seconds(later));
        for _ in 0..3 {
            on(&h, "a").step(BRANCH).expect("no round fails");
        }
        h.w().tasks_asked() - read
    };
    assert_eq!(rounds(0), 0);
    assert_eq!(rounds(59), 0);
    assert_eq!(rounds(1), 1);
    h.w().tasks_unread("#e2e", None);
    rounds(59);
    assert!(lists(&h).is_empty());
    rounds(1);
    settle(&h);
    assert_eq!(listed(&h), std::slice::from_ref(&one));
    assert_eq!(stands(&h, &one, "#e2e"), Stands::Passed);
}

/// satisfies: after-merge-checks, "A waiting check of the list moves on to the
/// newest commit": once the branch has no list, what waits of it starts
/// nowhere, and one that somebody else asked for does.
#[test]
fn a_dropped_list_starts_nothing_more() {
    for asked_too in [false, true] {
        let h = rig(&listing("after_merge = [\"b:gpu\"]"));
        let one = merge(&h, 1);
        settle(&h);
        assert_eq!(entry(&h, &one).runs[0].state, RunState::Open);
        if asked_too {
            ask(&h, &one, "b:gpu", false);
        }
        let none = listing("");
        merges(&h, "unit/none", &[(POLICY_PATH, Some(&none))]);
        settle(&h);
        assert_eq!(listed(&h), std::slice::from_ref(&one));
        for _ in 0..3 {
            mac(&h).step(BRANCH).unwrap();
            settle(&h);
        }
        assert_eq!(ran(&h, "b:gpu"), usize::from(asked_too));
        assert!(!on(&h, "a").in_play(BRANCH).unwrap());
        let status = on(&h, "a").status(BRANCH).unwrap();
        assert_eq!(status.after_merge, None);
    }
}

/// satisfies: after-merge-checks, "A removed branch takes its waiting list
/// with it".
#[test]
fn a_removed_branch_takes_its_waiting_list() {
    let main = "\n[branches.main]\nrequire = [\"#gate\"]\ntimeout = \"20m\"\n\
                trust = [\"box\"]\nremote = \"origin\"\n";
    let h = rig(&(listing(E2E_AND_GPU) + main));
    let made = on(&h, "a").make_branch("main", BRANCH).unwrap();
    made.expect("main is made");
    h.w().flaky("a:e2e", &[Outcome::Fail]);
    let one = merge(&h, 1);
    settle(&h);
    assert_eq!(stands(&h, &one, "b:gpu"), Stands::Waiting);
    assert_eq!(failed(&h), [("#e2e".to_string(), one.clone())]);

    // Its work is in main, and the check that waits refuses nothing.
    let s = on(&h, "a");
    let from = s.seams().branch.fetch("main").unwrap().unwrap();
    let by = Holder {
        client: "one".into(),
        host: "one".into(),
        take: 1,
    };
    s.seams().branch.move_to("main", &by, &from, &one).unwrap();
    assert_eq!(s.remove_branch(BRANCH, "main").unwrap(), Ok(one.clone()));
    // No host has anything left to do for it, and a pass over it starts nothing.
    for _ in 0..3 {
        assert!(!mac(&h).in_play(BRANCH).unwrap());
        mac(&h).round(BRANCH).unwrap();
        assert!(!on(&h, "a").in_play(BRANCH).unwrap());
        on(&h, "a").round(BRANCH).unwrap();
    }
    assert_eq!(ran(&h, "b:gpu"), 0);
    assert_eq!(on(&h, "a").status(BRANCH).unwrap().after_merge, None);

    // The name begins anew.
    let made = on(&h, "a").make_branch(BRANCH, "main").unwrap();
    assert_eq!(made, Ok(one));
    settle(&h);
    let doc = h.doc();
    assert!(doc.merged.is_none() && doc.asked.is_empty());
    let nothing = AfterMerge {
        checks: Vec::new(),
        failed: Vec::new(),
        next: None,
        revision: None,
    };
    assert_eq!(after_merge(&h), nothing);
    mac(&h).step(BRANCH).unwrap();
    assert_eq!(ran(&h, "b:gpu"), 0);
}

/// satisfies: after-merge-checks, "A commit between two runs of the list reads
/// passed over"; asked-checks, "The answer is one document for a tool", "A
/// check with no result and no ask is not asked".
#[test]
fn a_commit_between_two_runs_of_the_list_reads_passed_over() {
    let h = rig(&listing(E2E_AND_GPU));
    let first = h.tip();
    let a = merge_held(&h, 1);
    let head = h.work("unit/2", "unit/2", &[("a/lib", Some("a20"))]);
    let id = h.submit("unit/2");
    let b = landed(&h, id);
    assert_ne!(head, b, "a merge commit");
    let d = merge(&h, 3);
    // Until the list runs at the newest, it has passed nothing over.
    assert_eq!(stands(&h, &b, "#e2e"), Stands::NotAsked);
    h.w().complete_all();
    settle(&h);
    assert_eq!(listed(&h), [a.clone(), d.clone()]);

    let (version, fetches) = (h.version(), h.w().fetches());
    let between = status_at(&h, &b, "#e2e");
    assert_eq!(between.state, Stands::PassedOver);
    assert_eq!(between.ran_at, Some(d.clone()));
    assert!(!between.runs.is_empty());
    assert!(between.runs.iter().all(|r| r.state == Stands::PassedOver));
    // The one that waited at the first moved on.
    let moved = status_at(&h, &a, "b:gpu");
    assert_eq!(moved.state, Stands::PassedOver);
    assert_eq!(moved.ran_at, Some(d.clone()));
    // One with a result, one that waits, one the list never named, a commit
    // from before the list, and one that no landing made.
    assert_eq!(stands(&h, &a, "#e2e"), Stands::Passed);
    assert_eq!(stands(&h, &d, "b:gpu"), Stands::Waiting);
    assert_eq!(stands(&h, &b, "c:load"), Stands::NotAsked);
    assert_eq!(stands(&h, &first, "#e2e"), Stands::NotAsked);
    assert_eq!(status_at(&h, &head, "#e2e").state, Stands::NotAsked);
    assert_eq!(status_at(&h, &head, "#e2e").ran_at, None);
    assert_eq!((h.version(), h.w().fetches()), (version, fetches));

    // Asked for there after all, it runs there.
    ask(&h, &b, "#e2e", false);
    assert_eq!(stands(&h, &b, "#e2e"), Stands::Waiting);
    settle(&h);
    let asked = status_at(&h, &b, "#e2e");
    assert_eq!((asked.state, asked.ran_at), (Stands::Passed, None));
}

/// satisfies: after-merge-checks, "The status shows where the list stands",
/// "A name of the list that no task has stops no other".
#[test]
fn a_status_says_where_the_list_stands() {
    let list = "after_merge = [\"#e2e\", \"c:load\", \"#typo\", \"c:slow\"]";
    let h = rig(&listing(list));
    h.w().tagged_task("c:slow", "c/", "slow");
    h.w().keeps_out("c:slow");
    let shown = |of: &AfterMerge| -> BTreeMap<String, (Stands, Option<String>)> {
        let of = of.checks.iter();
        of.map(|c| (c.check.clone(), (c.state, c.why.clone())))
            .collect()
    };
    let nothing = after_merge(&h);
    assert_eq!((nothing.revision, nothing.next), (None, None));
    assert!(nothing.checks.is_empty());

    // One runs, one passed and two have no task to run.
    h.w().flaky("a:e2e", &[Outcome::Pass]);
    let a = merge(&h, 1);
    settle(&h);
    let b = merge_held(&h, 2);
    h.w().complete_all();
    settle(&h);
    assert_eq!(listed(&h), [a, b.clone()]);
    let c = merge_held(&h, 3);
    let (version, read) = (h.version(), h.w().tasks_asked());
    let status = after_merge(&h);
    assert_eq!(status.revision, Some(c.clone()));
    assert_eq!(status.next, None);
    let names: Vec<&str> = status.checks.iter().map(|x| x.check.as_str()).collect();
    assert_eq!(names, ["#e2e", "c:load", "#typo", "c:slow"], "in its order");
    let checks = shown(&status);
    assert_eq!(checks["#e2e"].0, Stands::Running);
    let at = c.short();
    let typo = format!("no task of {at} has #typo");
    assert_eq!(checks["#typo"], (Stands::NotAsked, Some(typo)));
    let kept_out =
        format!("every task of {at} that has c:slow is kept out of CI by the runner: c:slow");
    assert_eq!(checks["c:slow"], (Stands::NotAsked, Some(kept_out)));

    // Merges wait for it.
    let d = merge(&h, 4);
    settle(&h);
    let status = after_merge(&h);
    assert_eq!(status.revision, Some(c.clone()));
    assert_eq!(status.next, Some(d.clone()));
    assert_eq!(shown(&status)["#e2e"].0, Stands::Running);
    // Another process of this host knows what the records say.
    h.w().restarts("a");
    let either =
        format!("no task of {at} has #typo, or the runner keeps each that has it out of CI");
    assert_eq!(shown(&after_merge(&h))["#typo"].1, Some(either));

    // The next merge gives the name its task.
    h.w().tagged_task("a:typo", "a/", "typo");
    h.w().complete_all();
    settle(&h);
    let status = after_merge(&h);
    assert_eq!((status.revision, status.next), (Some(d), None));
    assert_eq!(shown(&after_merge(&h))["#typo"], (Stands::Passed, None));
    assert!(h.version() > version && h.w().tasks_asked() > read);
    let (version, read) = (h.version(), h.w().tasks_asked());
    after_merge(&h);
    assert_eq!((h.version(), h.w().tasks_asked()), (version, read));

    // A list with no task at all is not asked for, and says so.
    let h = rig(&listing("after_merge = [\"#typo\"]"));
    let a = merge(&h, 1);
    settle(&h);
    let status = after_merge(&h);
    assert_eq!((status.revision, status.next), (Some(a), None));
    assert_eq!(status.checks[0].state, Stands::NotAsked);
    assert!(status.checks[0].why.is_some());

    // And a branch with no list has no such part.
    let h = rig(&listing(""));
    merge(&h, 1);
    assert_eq!(on(&h, "a").status(BRANCH).unwrap().after_merge, None);
}

/// Thirty asks of another check, each at a commit of its own, that end.
fn thirty_asks(h: &Harness, of: &str) {
    for n in 0..30 {
        let text = format!("{of}{n}0");
        let at = h.elsewhere(&[("c/lib", Some(&text))]);
        settle(h);
        ask(h, &at, "c:load", false);
        settle(h);
    }
}

/// satisfies: after-merge-checks, "A failure after a merge stands on the
/// branch".
#[test]
fn a_failure_after_a_merge_stands_until_it_passes() {
    // It fails at the first, waits at the second and passes at the third.
    let h = rig(&listing(E2E_AND_GPU));
    let gpu = |h: &Harness| {
        for _ in 0..3 {
            mac(h).step(BRANCH).unwrap();
            settle(h);
        }
    };
    let changes = |h: &Harness, n: u32| {
        let text = format!("b{n}0");
        let at = merges(h, &format!("unit/{n}"), &[("b/lib", Some(&text))]);
        settle(h);
        at
    };
    h.w().flaky("b:gpu", &[Outcome::Fail]);
    let a = changes(&h, 1);
    gpu(&h);
    let at_a = [("b:gpu".to_string(), a.clone())];
    assert_eq!(failed(&h), at_a);
    let of = after_merge(&h).failed.remove(0).check;
    assert_eq!(of.why.as_deref(), Some("b:gpu failed"));
    assert!(of.runs[0].failed[0].log.is_some(), "{of:?}");
    let b = changes(&h, 2);
    assert_eq!(stands(&h, &b, "b:gpu"), Stands::Waiting);
    assert_eq!(failed(&h), at_a);
    let c = changes(&h, 3);
    gpu(&h);
    assert_eq!(stands(&h, &c, "b:gpu"), Stands::Passed);
    assert_eq!(failed(&h), []);

    // A run with `--again` changes nothing of it.
    let h = rig(&listing(E2E));
    h.w().flaky("a:e2e", &[Outcome::Fail]);
    let a = merge(&h, 1);
    settle(&h);
    ask(&h, &a, "#e2e", true);
    settle(&h);
    assert_eq!(ran(&h, "a:e2e"), 2);
    assert_eq!(failed(&h), [("#e2e".to_string(), a)]);

    // Nor does a pass at an older commit.
    let h = rig(&listing(E2E));
    let first = h.tip();
    h.w().flaky("a:e2e", &[Outcome::Fail]);
    let a = merge(&h, 1);
    settle(&h);
    let at_a = [("#e2e".to_string(), a.clone())];
    assert_eq!(failed(&h), at_a);
    ask(&h, &first, "#e2e", false);
    settle(&h);
    assert_eq!(stands(&h, &first, "#e2e"), Stands::Passed);
    assert_eq!(failed(&h), at_a);

    // Nor do thirty other asks that ended since.
    thirty_asks(&h, "c");
    assert!(h.doc().asked.len() < 30, "older asks were let go of");
    assert_eq!(failed(&h), at_a);
    let of = after_merge(&h).failed.remove(0).check;
    assert!(of.runs[0].failed[0].log.is_some(), "{of:?}");

    // A pass that somebody else asked for, at a commit that holds it, does.
    let newer = h.elsewhere(&[("a/lib", Some("mended"))]);
    settle(&h);
    ask(&h, &newer, "#e2e", false);
    settle(&h);
    assert_eq!(stands(&h, &newer, "#e2e"), Stands::Passed);
    assert_eq!(failed(&h), []);

    // And for good, though the check then fails where somebody else asks for
    // it, and thirty more asks end.
    h.w().flaky("a:e2e", &[Outcome::Fail]);
    let since = h.elsewhere(&[("a/lib", Some("broken"))]);
    settle(&h);
    ask(&h, &since, "#e2e", false);
    settle(&h);
    assert_eq!(stands(&h, &since, "#e2e"), Stands::Failed);
    thirty_asks(&h, "d");
    assert!(h.doc().asked.len() < 30, "older asks were let go of");
    assert_eq!(failed(&h), []);

    // The list names it no more.
    let h = rig(&listing(E2E));
    h.w().flaky("a:e2e", &[Outcome::Fail]);
    merge(&h, 1);
    settle(&h);
    assert_eq!(failed(&h).len(), 1);
    let less = listing("after_merge = [\"c:load\"]");
    merges(&h, "unit/less", &[(POLICY_PATH, Some(&less))]);
    settle(&h);
    assert_eq!(failed(&h), []);
}

/// satisfies: after-merge-checks, "A failure after a merge stands on the
/// branch": a check of two systems that failed on one stands failed while it
/// waits there at a newer commit, though it passed on the other and thirty
/// other asks ended since.
#[test]
fn a_failure_on_one_system_stands_until_it_passes_there() {
    let both = "\"#e2e\" = [\"linux-x64\", \"macos-arm64\"]\n\"b:gpu\"";
    let h = rig(&listing(E2E).replace("\"b:gpu\"", both));
    let rounds_of_mac = || {
        for _ in 0..3 {
            mac(&h).step(BRANCH).unwrap();
            settle(&h);
        }
    };
    let a = merge(&h, 1);
    settle(&h);
    h.w().flaky("a:e2e", &[Outcome::Fail]);
    rounds_of_mac();
    let at_a = [("#e2e".to_string(), a.clone())];
    assert_eq!(failed(&h), at_a);

    let b = merge(&h, 2);
    settle(&h);
    assert_eq!(listed(&h), [a.clone(), b.clone()]);
    let of_b = status_at(&h, &b, "#e2e");
    let states: Vec<Stands> = of_b.runs.iter().map(|r| r.state).collect();
    assert_eq!(states, [Stands::Passed, Stands::Waiting]);
    assert_eq!(failed(&h), at_a);
    thirty_asks(&h, "c");
    assert!(h.doc().asked.len() < 30, "older asks were let go of");
    assert_eq!(failed(&h), at_a);

    h.w().flaky("a:e2e", &[Outcome::Pass]);
    rounds_of_mac();
    assert_eq!(stands(&h, &b, "#e2e"), Stands::Passed);
    assert_eq!(failed(&h), []);
}

/// satisfies: after-merge-checks, "A failure after a merge stands on the
/// branch": a run of the list that passed under a key that failed elsewhere
/// reads as failed, and the pass that cleared it still does after thirty other
/// asks ended.
#[test]
fn a_flaky_failure_that_was_cleared_does_not_come_back() {
    let h = rig(&listing(E2E));
    h.w().flaky("a:e2e", &[Outcome::Fail]);
    let before = h.elsewhere(&[("a/lib", Some("a10"))]);
    settle(&h);
    ask(&h, &before, "#e2e", false);
    settle(&h);
    assert_eq!(stands(&h, &before, "#e2e"), Stands::Failed);
    h.elsewhere(&[("a/lib", Some("other"))]);
    settle(&h);

    // The merge brings the same inputs, and the check passes on them.
    let a = merge(&h, 1);
    settle(&h);
    let of_a = status_at(&h, &a, "#e2e");
    assert_eq!(of_a.state, Stands::Failed);
    assert!(of_a.runs[0].flaky, "{of_a:?}");
    assert_eq!(ran(&h, "a:e2e"), 2);
    assert_eq!(failed(&h), [("#e2e".to_string(), a)]);

    let newer = h.elsewhere(&[("a/lib", Some("mended"))]);
    settle(&h);
    ask(&h, &newer, "#e2e", false);
    settle(&h);
    assert_eq!(stands(&h, &newer, "#e2e"), Stands::Passed);
    assert_eq!(failed(&h), []);
    thirty_asks(&h, "c");
    assert!(h.doc().asked.len() < 30, "older asks were let go of");
    assert_eq!(failed(&h), []);
}

/// satisfies: after-merge-checks, "A failure stands while its check runs once
/// more": somebody asks for a check where the list's run of it failed, and the
/// failure stands with its log until the new run ends.
#[test]
fn a_failure_stands_while_the_check_runs_once_more() {
    let h = rig(&listing(E2E).replace("flaky = \"fail\"", "flaky = \"pass\""));
    // An older pass of the list never shows through.
    let before = merge(&h, 1);
    settle(&h);
    assert_eq!(stands(&h, &before, "#e2e"), Stands::Passed);
    h.w().flaky("a:e2e", &[Outcome::Fail]);
    let a = merge(&h, 2);
    settle(&h);
    let as_it_failed = |h: &Harness| {
        assert_eq!(failed(h), [("#e2e".to_string(), a.clone())]);
        let of = after_merge(h).failed.remove(0).check;
        assert_eq!(of.state, Stands::Failed);
        assert_eq!(of.why.as_deref(), Some("a:e2e failed"));
        assert!(of.runs[0].failed[0].log.is_some(), "{of:?}");
    };
    as_it_failed(&h);

    h.w().flaky("a:e2e", &[Outcome::Pass]);
    ask(&h, &a, "#e2e", false);
    assert_eq!(stands(&h, &a, "#e2e"), Stands::Waiting);
    as_it_failed(&h);
    h.w().hold_runs(true);
    settle(&h);
    assert_eq!(stands(&h, &a, "#e2e"), Stands::Running);
    as_it_failed(&h);
    h.w().hold_runs(false);
    h.w().complete_all();
    settle(&h);
    assert_eq!(stands(&h, &a, "#e2e"), Stands::Passed);
    assert_eq!(failed(&h), []);
}
