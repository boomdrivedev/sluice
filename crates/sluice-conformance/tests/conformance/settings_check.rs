//! The settings check: sluice reads its own settings in each combination
//! before its checks run, and in each submission before it is queued
//! (`a-candidate-whose-tree-gives-no-readable-gate-fails-the-settings-check`).
//! A tree whose policy cannot be read, or that requires a check no task
//! gives, is blamed on the submission that made it so.

use std::time::Duration;

use sluice_conformance::{policy, Harness, Rig, BRANCH};
use sluice_core::policy::POLICY_PATH;
use sluice_core::records::{Beside, Event, State, SETTINGS_CHECK};
use sluice_core::settings::TRUST_RULE;
use sluice_core::{
    Accepted, Peer, Requester, Sluice, SubmitHead, SubmitRefusal, SubmitRequest, Unsigned,
};
use sluice_seams::SettingsRefusal;

/// A workflow of sluice's, which the tests have the check seam refuse by what
/// it holds.
const WORKFLOW: &str = ".github/workflows/sluice.yml";

/// A policy that does not parse: `requires` is no key of a gate.
fn unparsed() -> String {
    policy(false, "fail", 4).replace("require = ", "requires = ")
}

/// What submission `id`, blamed for the settings check alone, was refused
/// for.
fn blamed(h: &Harness, id: u64) -> Vec<SettingsRefusal> {
    let sub = h.sub(id);
    assert_eq!(sub.state, State::Failed, "{sub:?}");
    match &sub.failed[..] {
        [f] => {
            assert_eq!((f.task.as_str(), f.hash.as_str()), (SETTINGS_CHECK, ""));
            f.settings.clone()
        }
        failed => panic!("one failure of the settings check, not {failed:?}"),
    }
}

/// The head of `unit` with `changes`, queued with no settings check, as a
/// sluice that makes none at a submit queues it.
fn queued_unread(h: &Harness, unit: &str, changes: &[(&str, Option<&str>)]) -> u64 {
    let head = h.work(unit, unit, changes);
    h.work(unit, unit, &[("note", Some(unit))]);
    h.w().submits_unread(&head);
    let id = h.submit(unit);
    h.work(unit, unit, changes);
    id
}

/// The combinations a run was opened for.
fn opened(h: &Harness) -> Vec<sluice_seams::Rev> {
    h.events()
        .into_iter()
        .filter_map(|e| match e {
            Event::Opened { combination, .. } => Some(combination),
            _ => None,
        })
        .collect()
}

/// satisfies: settings-check, "The second of three" and "A policy that does
/// not parse": of three tested in parallel, the second leaves a policy that
/// does not parse. It is blamed with no checkout made and no run opened for
/// it, the first lands, and the third is tested without it and lands.
#[test]
fn a_policy_that_does_not_parse_blames_its_submission_and_starts_nothing() {
    let h = Harness::bolt();
    let before = h.tip();
    h.work("unit/1", "agent-1", &[("a/lib", Some("a2"))]);
    h.work("unit/3", "agent-3", &[("c/lib", Some("c2"))]);
    let one = h.submit("unit/1");
    let two = queued_unread(&h, "unit/2", &[(POLICY_PATH, Some(&unparsed()))]);
    let three = h.submit("unit/3");
    h.settle();

    let why = blamed(&h, two);
    assert_eq!(why.len(), 1, "{why:?}");
    assert_eq!(why[0].file, POLICY_PATH);
    assert_eq!(why[0].gate.as_deref(), Some("bolt/*"));
    assert!(why[0].why.contains("requires"), "{why:?}");
    let tested = h.sub(two).tested.expect("its combination");
    assert_eq!(tested.submissions, [one, two]);
    assert!(!opened(&h).contains(&tested.combination));
    assert!(!h.started().contains(&tested.combination));

    assert_eq!(h.sub(one).state, State::Landed);
    assert_eq!(h.sub(three).state, State::Landed);
    assert!(!h.sub(three).tested.unwrap().submissions.contains(&two));
    // A checkout for each run started, and none for the refused.
    assert_eq!(h.made_places().len(), h.started().len());
    assert_ne!(h.tip(), before);
    let kept = h.file(&h.tip(), POLICY_PATH);
    assert_eq!(kept, Some(policy(false, "fail", 4)));
    let told: Vec<_> = h.delivered_to("unit/2");
    assert_eq!(told.len(), 1, "{told:?}");
}

/// A rig under `bolt`'s policy, its one submission leaving `content` at
/// `path`, removed where it is `None`; settled, with the submission.
fn submitted(h: &Harness, path: &str, content: Option<&str>) -> u64 {
    let id = queued_unread(h, "unit/bad", &[(path, content)]);
    h.settle();
    id
}

/// A task `task` that a tree has only while it holds `path`.
fn given_by(h: &Harness, task: &str, tag: &str, path: &'static str) {
    h.w().tagged_task(task, path, tag);
    h.w().drops_when(task, move |tree| !tree.contains_key(path));
}

/// satisfies: settings-check, "No policy", "The branch's table is removed",
/// "Two patterns that tie for another branch", "An input is removed" and "A
/// gate that requires nothing": each such tree fails with no run opened,
/// whatever its gate requires.
#[test]
fn a_tree_that_gives_no_gate_fails_whatever_its_gate_requires() {
    let gated = policy(false, "fail", 4);
    let open = gated.replace("require = [\"#gate\"]\n", "require = []\n");
    assert_ne!(gated, open);
    for own in [&gated, &open] {
        let renamed = own.replace("\"bolt/*\"", "trunk");
        let tied = format!("{own}\n[branches.\"release/a*\"]\n\n[branches.\"release/*b\"]\n");
        let cases: [(&str, Option<&str>, &[&str]); 5] = [
            (POLICY_PATH, None, &["the tree has no .config/sluice.toml"]),
            (POLICY_PATH, Some(&unparsed()), &["requires"]),
            (
                POLICY_PATH,
                Some(&renamed),
                &["no [branches] table names bolt/x"],
            ),
            (
                POLICY_PATH,
                Some(&tied),
                &["release/ab", "release/a*", "release/*b"],
            ),
            (
                WORKFLOW,
                Some("no input"),
                &["it takes no input combination"],
            ),
        ];
        for (path, content, words) in cases {
            let h = Harness::new(own);
            let workflow = SettingsRefusal {
                file: WORKFLOW.into(),
                why: "it takes no input combination".into(),
                ..SettingsRefusal::default()
            };
            h.w().refuses_workflow(workflow, "no input");
            let before = h.tip();
            let id = submitted(&h, path, content);
            let why = blamed(&h, id);
            assert_eq!(why.len(), 1, "{path}: {why:?}");
            assert_eq!(why[0].file, path);
            for word in words {
                assert!(why[0].why.contains(word), "{word}: {why:?}");
            }
            assert!(opened(&h).is_empty(), "{path}");
            assert!(h.made_places().is_empty(), "{path}");
            assert_eq!(h.tip(), before);
        }
    }
}

/// satisfies: settings-check, "A tag no task carries", "Several refusals",
/// "The gate and the task land together" and "On a host": the run's own
/// checkout is asked for every gate's entries, no task of it starts, and
/// nothing is recorded under a check's key.
#[test]
fn a_required_check_no_task_gives_blames_its_submission() {
    let h = Harness::bolt();
    let wants = policy(false, "fail", 4).replace(
        "[\"#gate\"]",
        "[\"#gate\", \"#check-openspec\", \"z:test\"]",
    );
    let id = submitted(&h, POLICY_PATH, Some(&wants));
    let why = blamed(&h, id);
    let line = 1 + wants
        .lines()
        .position(|l| l.starts_with("require"))
        .unwrap();
    let said: Vec<String> = why.iter().map(ToString::to_string).collect();
    assert_eq!(
        said,
        [
            format!(
                "{POLICY_PATH} line {line}, the gate of bolt/*, #check-openspec: \
                 no task of the tree has the tag check-openspec"
            ),
            format!(
                "{POLICY_PATH} line {line}, the gate of bolt/*, z:test: \
                 the tree has no task z:test"
            ),
        ]
    );
    let asked = h.w().asked_lists();
    assert_eq!(asked[0].1.entries, ["#gate", "#check-openspec", "z:test"]);
    assert!(h.started().is_empty(), "no task of it started");
    assert!(h.results().is_empty(), "{:?}", h.results());
    assert_eq!(h.made_places().len(), 1);
    assert!(h.live_places().is_empty(), "its checkout is released");
    let refused: Vec<_> = h
        .events()
        .into_iter()
        .filter(|e| matches!(e, Event::Result { failed, .. } if *failed == [SETTINGS_CHECK]))
        .collect();
    assert_eq!(refused.len(), 1);

    // With the tasks beside them, it lands.
    let h = Harness::bolt();
    given_by(&h, "docs:openspec", "check-openspec", "openspec/ci");
    let wants = policy(false, "fail", 4).replace("[\"#gate\"]", "[\"#gate\", \"#check-openspec\"]");
    let both = [
        (POLICY_PATH, Some(wants.as_str())),
        ("openspec/ci", Some("1")),
    ];
    h.work("unit/both", "agent-both", &both);
    let id = h.submit("unit/both");
    h.settle();
    assert_eq!(h.sub(id).state, State::Landed);
}

/// satisfies: settings-check, "On a host" and "Another branch's gate": two
/// submissions whose combination requires a check whose task the first
/// removed blame the newer, and a task that only another gate requires is
/// named with that gate.
#[test]
fn a_combination_that_removes_anothers_task_blames_the_newest() {
    let own = policy(false, "fail", 4);
    let h = Harness::new(&own);
    h.w().tagged_task("old:test", "old/", "old");
    h.w()
        .drops_when("old:test", |tree| tree.contains_key("old/gone"));
    h.work("unit/removes", "agent-1", &[("old/gone", Some("1"))]);
    let wants = own.replace("[\"#gate\"]", "[\"#gate\", \"old:test\"]");
    h.work("unit/wants", "agent-2", &[(POLICY_PATH, Some(&wants))]);
    let removes = h.submit("unit/removes");
    let adds = h.submit("unit/wants");
    h.settle();
    assert_eq!(h.sub(removes).state, State::Landed);
    let why = blamed(&h, adds);
    assert_eq!(why.len(), 1, "{why:?}");
    assert_eq!(why[0].entry.as_deref(), Some("old:test"));
    assert_eq!(h.sub(adds).tested.unwrap().submissions, [removes, adds]);
    // Alone, on the branch as it was, it would have passed.
    let h = Harness::new(&own);
    h.w().tagged_task("old:test", "old/", "old");
    let id = submitted(&h, POLICY_PATH, Some(&wants));
    assert_eq!(h.sub(id).state, State::Landed);

    // Only the gate of another branch requires it.
    let other = format!("{own}\n[branches.main]\nrequire = [\"site:archive\"]\n");
    let h = Harness::new(&other);
    h.w().tagged_task("site:archive", "site/", "site");
    h.w()
        .drops_when("site:archive", |tree| tree.contains_key("site/gone"));
    let id = submitted(&h, "site/gone", Some("1"));
    let why = blamed(&h, id);
    assert_eq!(why.len(), 1, "{why:?}");
    assert_eq!(why[0].gate.as_deref(), Some("main"));
    assert_eq!(why[0].entry.as_deref(), Some("site:archive"));
}

/// satisfies: settings-check, "A project file the runner refuses" and "The
/// runner is not there".
#[test]
fn a_list_the_runner_refuses_is_blamed_and_one_it_cannot_start_is_not() {
    let h = Harness::bolt();
    let broken = |tree: &sluice_fakes::Tree| tree.get("a/moon.yml").is_some_and(|t| t == "{");
    let words = "a/moon.yml: expected a mapping";
    h.w().refuses_list_when(words, broken);
    let id = submitted(&h, "a/moon.yml", Some("{"));
    let why = blamed(&h, id);
    assert_eq!(why.len(), 1, "{why:?}");
    assert!(why[0].why.contains(words), "{why:?}");
    assert!(h.started().is_empty());

    let h = Harness::bolt();
    h.w().list_fails(Some("no moon on the PATH"));
    h.work("unit/a", "agent-a", &[("a/lib", Some("a2"))]);
    let id = h.submit("unit/a");
    for _ in 0..6 {
        h.step();
    }
    let sub = h.sub(id);
    assert!(!sub.state.is_out() && sub.failed.is_empty(), "{sub:?}");
    let doc = h.doc();
    assert_eq!(doc.start_failures.len(), 1, "{:?}", doc.start_failures);
    assert!(doc.start_failures[0].words.contains("no moon on the PATH"));
    assert_eq!(doc.candidates[0].not_run_runs, 0);
    h.w().list_fails(None);
    h.pass_waits();
    h.settle();
    assert_eq!(h.sub(id).state, State::Landed);
    assert!(h.doc().start_failures.is_empty());
}

/// satisfies: settings-check, "One command" and "Its settings are still
/// read".
#[test]
fn a_command_runner_is_asked_for_no_list() {
    let command = policy(false, "fail", 4).replace("runner = \"fake\"", "runner = \"command\"");
    let h = Harness::new(&command);
    let id = submitted(&h, "a/lib", Some("a2"));
    assert_eq!(h.sub(id).state, State::Landed);
    assert!(h.w().asked_lists().is_empty());
    assert_eq!(h.started().len(), 1, "the command runs as before");

    let id = submitted(&h, POLICY_PATH, Some(&unparsed()));
    let why = blamed(&h, id);
    assert!(why[0].why.contains("requires"), "{why:?}");
    assert!(h.w().asked_lists().is_empty());
}

/// The bolt policy with its records on `origin`, its runs for a system no
/// host here is, taken by the forge's pool.
fn on_a_pool() -> String {
    policy(false, "fail", 4).replace(
        "trust = [\"open\", \"sandbox\", \"container\"]\n",
        "trust = [\"box\", \"forge\"]\nremote = \"origin\"\nsystems = [\"linux-x64\"]\n",
    ) + "\n[signers.box]\nssh = \"box ssh-ed25519 AAAA\"\nsystems = [\"linux-x64\"]\n\
         \n[signers.forge]\ngithub = { workflow = \".github/workflows/sluice.yml\", ref = \"refs/heads/main\" }\n\
         \n[pools.forge]\ngithub = { workflow = \".github/workflows/sluice.yml\" }\nsigner = \"forge\"\n\
         runners = { linux-x64 = \"ubuntu-24.04\" }\n\
         \n[systems]\nlinux-x64 = { os = \"linux\", arch = \"x86_64\" }\n"
}

/// The host that leads the branch, signing as `box`, with no room of its
/// own, so its pool takes the runs.
fn lead(h: &Harness) -> Sluice<'_> {
    h.w().no_room();
    signer(h)
}

/// This host, `this-host`, as the signer `box`.
fn signer(h: &Harness) -> Sluice<'_> {
    h.w().signs_as("box");
    h.sluice().as_peer(Peer {
        name: "this-host".into(),
        repository: "this-repository".into(),
        lease: Duration::from_secs(300),
        alive: Duration::from_secs(120),
        signer: Some("box".into()),
        systems: None,
        expire_after: sluice_core::EXPIRE_AFTER,
        version: None,
    })
}

/// The pool's job of the last launch ends its run for a refusal of
/// `#gate`, as its record writes it.
fn job_refuses(h: &Harness) {
    job_refuses_for(
        h,
        SettingsRefusal {
            file: POLICY_PATH.into(),
            gate: Some("bolt/*".into()),
            entry: Some("#gate".into()),
            why: "as the job read it".into(),
            ..SettingsRefusal::default()
        },
    );
}

/// The pool's job of the last launch ends its run for `refused`.
fn job_refuses_for(h: &Harness, refused: SettingsRefusal) {
    let claim = h.w().launches().last().expect("a launch").claim.clone();
    let ended = lead(h)
        .end_claimed(
            BRANCH,
            &claim,
            &[],
            &[],
            "the tree fails the settings check",
            Unsigned::Settings(vec![refused]),
        )
        .unwrap();
    assert!(ended, "the claim held its run");
}

/// satisfies: settings-check, "The host reads the same" and "The host reads
/// otherwise".
#[test]
fn a_pools_refusal_blames_only_once_the_leading_host_reads_it() {
    // The leading host reads the same: its own words are what is blamed.
    let h = Harness::new(&on_a_pool());
    for task in ["a:test", "b:test", "c:test"] {
        h.w().drops_when(task, |tree| tree.contains_key("gone"));
    }
    h.work("unit/a", "agent-a", &[("gone", Some("1"))]);
    let id = h.submit("unit/a");
    lead(&h).step(BRANCH).unwrap();
    assert_eq!(h.w().launches().len(), 1);
    assert!(h.w().asked_lists().is_empty(), "the job asks for the list");
    job_refuses(&h);
    assert!(h.sub(id).failed.is_empty(), "its word alone blames nobody");
    lead(&h).step(BRANCH).unwrap();
    let why = blamed(&h, id);
    assert_eq!(why.len(), 1, "{why:?}");
    assert_eq!(why[0].why, "no task of the tree has the tag gate");

    // It reads otherwise, as where an older sluice in the job does not know
    // the setup: the tree has no fault, so nobody is blamed however often it
    // happens, and the pool is tried again at waits that grow, its fault
    // naming the setup and the version of the sluice that refused.
    let h = Harness::new(&on_a_pool());
    h.work("unit/a", "agent-a", &[("a/lib", Some("a2"))]);
    let id = h.submit("unit/a");
    lead(&h).step(BRANCH).unwrap();
    for n in 1..=2 * sluice_core::step::NOT_RUN_BOUND {
        job_refuses_for(
            &h,
            SettingsRefusal {
                file: POLICY_PATH.into(),
                entry: Some("[pools.forge] setup".into()),
                why: "[pools.forge] setup names nix, which sluice does not know".into(),
                sluice: Some("0.9.1".into()),
                ..SettingsRefusal::default()
            },
        );
        lead(&h).step(BRANCH).unwrap();
        let sub = h.sub(id);
        assert!(!sub.state.is_out() && sub.failed.is_empty(), "{sub:?}");
        assert_eq!(h.doc().candidates[0].not_run_runs, 0);
        assert_eq!(h.w().launches().len(), n as usize, "none while it waits");
        let status = h.sluice().status(BRANCH).unwrap();
        let [fault] = &status.start_failures[..] else {
            panic!("one fault: {:?}", status.start_failures);
        };
        assert_eq!(
            (fault.host.as_str(), fault.step.as_str(), fault.runs),
            ("pool/forge", "setup", n.into())
        );
        assert!(
            fault.words.contains("names nix") && fault.words.contains("sluice 0.9.1"),
            "{fault:?}"
        );
        let wait = h.doc().start_failures[0].wait;
        assert_eq!(wait, Some((60 << (n - 1)).min(1800)), "it grows");
        h.pass_waits();
        lead(&h).step(BRANCH).unwrap();
        assert_eq!(h.w().launches().len(), 1 + n as usize, "tried again");
    }
    assert!(h.w().delivered().is_empty(), "nobody is told");
}

/// A pool's job whose sluice refuses a release rule in a tree the hosts
/// passed, as an older one that writes the workflows otherwise, starts its
/// run: the hosts alone judge those rules. So does one that refuses a
/// workflow the branch's own revision holds as it is. A refusal of any other
/// kind still ends it.
#[test]
fn a_pools_job_leaves_the_release_rules_to_the_hosts() {
    use sluice_core::Started;
    // The rule refused, what the refused file holds, and whether the run
    // starts: the work leaves `a2` in it, where the branch holds `a1`.
    for (rule, content, starts) in [
        (Some("a-rule".to_string()), "a2", true),
        (None, "a2", false),
        (None, "a1", true),
    ] {
        let h = Harness::new(&on_a_pool());
        let change = match content {
            "a1" => ("b/lib", Some("b2")),
            work => ("a/lib", Some(work)),
        };
        h.work("unit/a", "agent-a", &[change]);
        h.submit("unit/a");
        lead(&h).step(BRANCH).unwrap();
        let claim = h.w().launches().last().expect("a launch").claim.clone();
        let refusal = SettingsRefusal {
            file: "a/lib".into(),
            why: "it is not as this sluice writes it".into(),
            rule: rule.clone(),
            ..SettingsRefusal::default()
        };
        h.w().refuses_workflow(refusal, content);
        h.w().be_host("runner");
        let started = h.sluice().start_claimed(BRANCH, &claim, &mut Vec::new());
        match (starts, started.unwrap()) {
            (true, Some(Started::Running(_))) => {}
            (false, Some(Started::Refused(why))) => assert_eq!(why.len(), 1, "{why:?}"),
            (_, other) => panic!("{rule:?}, {content}: {other:?}"),
        }
    }
}

/// `a-run-whose-gate-never-started-blames-no-one`, of the leading host's
/// own reading: where it cannot start the runner to read what a pool's job
/// refused, the run counts toward nothing and nobody is blamed, however
/// many rounds go by. The first reading it makes decides, and ends the
/// fault it was shown under.
#[test]
fn a_refusal_the_leading_host_cannot_read_blames_nobody() {
    let h = Harness::new(&on_a_pool());
    h.work("unit/a", "agent-a", &[("a/lib", Some("a2"))]);
    let id = h.submit("unit/a");
    lead(&h).step(BRANCH).unwrap();
    job_refuses(&h);
    h.w().list_fails(Some("no moon on the PATH"));
    for _ in 0..2 * sluice_core::step::NOT_RUN_BOUND {
        lead(&h).step(BRANCH).unwrap();
        let sub = h.sub(id);
        assert!(!sub.state.is_out() && sub.failed.is_empty(), "{sub:?}");
        assert_eq!(h.doc().candidates[0].not_run_runs, 0);
        assert_eq!(h.w().launches().len(), 1, "nothing is tried on its word");
    }
    let shown = h.doc().start_failures;
    assert_eq!(shown.len(), 1, "{shown:?}");
    assert!(shown[0].next_at.is_none(), "each round reads it again");
    h.w().list_fails(None);
    lead(&h).step(BRANCH).unwrap();
    let shown = h.doc().start_failures;
    assert_eq!(shown.len(), 1, "its own fault is over: {shown:?}");
    assert_eq!(shown[0].host, "pool/forge", "it read otherwise");
    assert_eq!(h.doc().candidates[0].not_run_runs, 0);
    h.pass_waits();
    lead(&h).step(BRANCH).unwrap();
    assert_eq!(h.w().launches().len(), 2, "and is tried again");
}

/// satisfies: settings-check, "Settings a pool is not needed for".
#[test]
fn a_policy_that_does_not_parse_starts_no_pool_job() {
    let h = Harness::new(&on_a_pool());
    let unparsed = on_a_pool().replace("require = ", "requires = ");
    let id = queued_unread(&h, "unit/a", &[(POLICY_PATH, Some(&unparsed))]);
    for _ in 0..3 {
        lead(&h).step(BRANCH).unwrap();
    }
    let why = blamed(&h, id);
    assert!(why[0].why.contains("requires"), "{why:?}");
    assert!(h.w().launches().is_empty(), "no job started");
}

/// satisfies: settings-check, "The pool alone": a combination whose gate's
/// check only a pool may run, and that does not trust that pool's signer,
/// fails with no run opened and no job started, and blames the submission
/// that made it so, with the rule.
#[test]
fn a_gate_that_does_not_trust_its_pool_blames_its_submission() {
    let placed = on_a_pool() + "\n[runs_on]\n\"#gate\" = [\"forge\"]\n";
    let h = Harness::new(&placed);
    let before = h.tip();
    let untrusted = placed.replace("trust = [\"box\", \"forge\"]", "trust = [\"box\"]");
    assert_ne!(untrusted, placed);
    let id = queued_unread(&h, "unit/a", &[(POLICY_PATH, Some(&untrusted))]);
    for _ in 0..3 {
        lead(&h).step(BRANCH).unwrap();
    }
    let why = blamed(&h, id);
    assert_eq!(why.len(), 1, "{why:?}");
    assert_eq!(why[0].file, POLICY_PATH);
    assert_eq!(why[0].gate.as_deref(), Some("bolt/*"));
    assert_eq!(why[0].entry.as_deref(), Some("trust"));
    for word in ["that can: forge", "#gate"] {
        assert!(why[0].why.contains(word), "{word}: {why:?}");
    }
    assert_eq!(why[0].rule.as_deref(), Some(TRUST_RULE));
    assert_eq!(opened(&h), [], "no run opened");
    assert!(h.w().launches().is_empty(), "no job started");
    assert_eq!(h.tip(), before);

    // One that leaves the gate alone goes to the pool.
    h.work("unit/b", "agent-b", &[("a/lib", Some("a2"))]);
    let other = h.submit("unit/b");
    lead(&h).step(BRANCH).unwrap();
    assert_eq!(h.w().launches().len(), 1);
    assert!(!h.sub(other).state.is_out(), "{:?}", h.sub(other));
}

/// A branch whose gate requires `require`, and `old:test`, a task under
/// `old/` that a tree has until it holds `old/gone`.
fn with_old_test(policy: &str, require: &str) -> Harness {
    let h = Harness::new(&policy.replace("[\"#gate\"]", require));
    h.w().tagged_task("old:test", "old/", "old");
    h.w()
        .drops_when("old:test", |tree| tree.contains_key("old/gone"));
    h
}

/// The bolt policy with its records on `origin`, its runs counted through
/// the signer `box`.
fn signed() -> String {
    policy(false, "fail", 4).replace(
        "trust = [\"open\", \"sandbox\", \"container\"]\n",
        "trust = [\"box\"]\nremote = \"origin\"\n",
    ) + "\n[signers.box]\nssh = \"box ssh-ed25519 AAAA\"\n"
}

/// The place `unit`'s head submitted from the computer that signs as `box`,
/// which [`signed`] trusts: no warning is of who may lead the branch.
fn submit_signed(h: &Harness, unit: &str) -> Accepted {
    signer(h)
        .submit(&SubmitRequest {
            head: SubmitHead::Worktree(h.place(unit)),
            branch: BRANCH.into(),
            after: Vec::new(),
            priority: 0,
            subject: None,
            trace: None,
            drive: None,
        })
        .expect("submit runs")
        .expect("accepted")
}

/// Step as the signer until a step changes nothing.
fn settle_signed(h: &Harness) {
    for _ in 0..64 {
        let v = h.w().version(BRANCH);
        let places = h.w().made_places().len();
        signer(h).step(BRANCH).expect("a step runs");
        if v == h.w().version(BRANCH) && places == h.w().made_places().len() {
            return;
        }
    }
    panic!("{BRANCH} never settled");
}

/// satisfies: settings-check, "The entry and the task leave together": no
/// result of the dropped check is asked for, the list is asked only for
/// what the combination drops, and a check that a landing ahead brought
/// into the gate is left out the same way.
#[test]
fn a_check_dropped_with_its_task_asks_for_no_result() {
    let own = policy(false, "fail", 4);
    let h = with_old_test(&own, "[\"#gate\", \"old:test\"]");
    let both = [
        (POLICY_PATH, Some(own.as_str())),
        ("old/gone", Some("1")),
        ("a/lib", Some("a2")),
    ];
    h.work("unit/drops", "agent-1", &both);
    let id = h.submit("unit/drops");
    h.step();
    assert_eq!(h.doc().candidates[0].not_asked, ["old:test"]);
    h.settle();
    assert_eq!(h.sub(id).state, State::Landed);
    let asked: Vec<Vec<String>> = h
        .w()
        .asked_lists()
        .into_iter()
        .map(|(_, listing)| listing.entries)
        .collect();
    assert_eq!(asked, [vec!["old:test"], vec!["#gate"]]);
    let required: Vec<Vec<String>> = h.requests().into_iter().map(|r| r.required).collect();
    assert_eq!(required, [["#gate"]]);
    assert!(h.results().iter().all(|r| r.task != "old:test"));

    // #1 brings `new:test` into the gate, and #2, on top of it, drops both.
    let h = Harness::new(&own);
    h.w().tagged_task("new:test", "new/", "new");
    h.w()
        .drops_when("new:test", |tree| !tree.contains_key("new/lib"));
    let wants = own.replace("[\"#gate\"]", "[\"#gate\", \"new:test\"]");
    let brings = [(POLICY_PATH, Some(wants.as_str())), ("new/lib", Some("1"))];
    let first = h.work("unit/brings", "agent-1", &brings);
    let drops = [(POLICY_PATH, Some(own.as_str())), ("new/lib", None)];
    let head = h.w().work(&first, &drops);
    h.w().session("unit/drops", "agent-2", &head);
    let one = h.submit("unit/brings");
    let two = h.submit("unit/drops");
    h.settle();
    assert_eq!(h.sub(one).state, State::Landed);
    assert_eq!(h.sub(two).state, State::Landed, "{:?}", h.sub(two));
    assert_eq!(h.file(&h.tip(), "new/lib"), None);
}

/// satisfies: settings-check, "The entry leaves and the task stays" and "The
/// task leaves and the entry stays".
#[test]
fn a_check_dropped_alone_still_needs_its_pass() {
    let own = policy(false, "fail", 4);
    let gate = "[\"#gate\", \"old:test\"]";
    let drops = [(POLICY_PATH, Some(own.as_str())), ("old/lib", Some("bad"))];
    for fails in [false, true] {
        let h = with_old_test(&own, gate);
        if fails {
            h.fails_with("old:test", "old/lib", "bad");
        }
        h.work("unit/drops", "agent-1", &drops);
        let id = h.submit("unit/drops");
        h.settle();
        assert_eq!(h.requests()[0].required, ["#gate", "old:test"]);
        let sub = h.sub(id);
        if fails {
            assert_eq!(sub.state, State::Failed);
            assert_eq!(sub.failed[0].task, "old:test");
        } else {
            assert_eq!(sub.state, State::Landed);
            let ran = h.results().iter().any(|r| r.task == "old:test");
            assert!(ran, "its pass was asked for");
        }
    }

    let h = with_old_test(&own, gate);
    let id = submitted(&h, "old/gone", Some("1"));
    let why = blamed(&h, id);
    assert_eq!(why.len(), 1, "{why:?}");
    assert_eq!(why[0].entry.as_deref(), Some("old:test"));
}

/// satisfies: settings-check, "The entry and the task leave together": a gate
/// whose one check leaves with its task runs nothing in its place, and a
/// landing on a signed branch finds nothing unsigned.
#[test]
fn a_gate_whose_last_check_leaves_lands_on_a_signed_branch() {
    for own in [policy(false, "fail", 4), signed()] {
        let h = with_old_test(&own, "[\"old:test\"]");
        h.w().signs_as("box");
        let none = own.replace("[\"#gate\"]", "[]");
        let both = [(POLICY_PATH, Some(none.as_str())), ("old/gone", Some("1"))];
        h.work("unit/drops", "agent-1", &both);
        let id = h.submit("unit/drops");
        settle_signed(&h);
        assert_eq!(h.sub(id).state, State::Landed, "{:?}", h.sub(id));
        for r in h.requests() {
            assert!(r.required.is_empty(), "{:?}", r.required);
        }
        assert!(h.results().is_empty(), "nothing ran in its place");
        let unsigned = |e: &Event| matches!(e, Event::Unsigned { .. });
        assert!(!h.events().iter().any(unsigned));
    }
}

/// The dropped checks of a combination cannot be read while the runner
/// cannot be started: it opens no run in that round, blames nobody, keeps
/// the host's failure to start, and the next round reads it again.
#[test]
fn a_dropped_check_that_cannot_be_read_waits() {
    let own = policy(false, "fail", 4);
    let h = with_old_test(&own, "[\"#gate\", \"old:test\"]");
    let both = [(POLICY_PATH, Some(own.as_str())), ("old/gone", Some("1"))];
    h.work("unit/drops", "agent-1", &both);
    let id = h.submit("unit/drops");
    h.w().list_fails(Some("no moon on the PATH"));
    for n in 1..=2 {
        h.step();
        assert!(opened(&h).is_empty());
        assert_eq!(h.w().asked_lists().len(), n, "read again each round");
        let sub = h.sub(id);
        assert!(!sub.state.is_out() && sub.failed.is_empty(), "{sub:?}");
        let failures = h.doc().start_failures;
        assert_eq!(failures.len(), 1);
        assert!(failures[0].words.contains("no moon on the PATH"));
    }
    h.w().list_fails(None);
    h.settle();
    assert_eq!(h.sub(id).state, State::Landed);
    assert!(h.doc().start_failures.is_empty());
}

/// The branch requires `#gone`, which no task has until a tree holds
/// `gone/task`, as a push past the queue left it.
fn faulty(entries: &str) -> Harness {
    let own = policy(false, "fail", 4).replace("[\"#gate\"]", entries);
    let h = Harness::new(&own);
    given_by(&h, "gone:test", "gone", "gone/task");
    given_by(&h, "lost:test", "lost", "lost/task");
    h
}

/// Each line of the log that begins or ends the branch's wait: the entries
/// it names, and the submissions as it begins, or whether it names the
/// revision that ended it.
fn waits(h: &Harness) -> Vec<(Vec<String>, Result<Vec<u64>, bool>)> {
    let names = |entries: Vec<sluice_core::records::HeldEntry>| {
        entries.into_iter().map(|e| e.check).collect::<Vec<_>>()
    };
    h.events()
        .into_iter()
        .filter_map(|e| match e {
            Event::GateHeld { entries, ids, .. } => Some((names(entries), Ok(ids))),
            Event::GateHoldEnded { entries, revision } => {
                Some((names(entries), Err(revision.is_some())))
            }
            _ => None,
        })
        .collect()
}

/// A submission from `unit`, changing `path`.
fn submits(h: &Harness, unit: &str, path: &str, content: &str) -> u64 {
    h.work(unit, unit, &[(path, Some(content))]);
    h.submit(unit)
}

/// The submissions that wait on the branch's own fault, each blamed for
/// nothing and told of nothing.
fn waiting(h: &Harness) -> Vec<u64> {
    let ids = h.doc().gate_held.map(|g| g.ids).unwrap_or_default();
    for id in &ids {
        let sub = h.sub(*id);
        assert_eq!(sub.state, State::Waiting, "{sub:?}");
        assert!(sub.failed.is_empty(), "{sub:?}");
    }
    ids
}

/// satisfies: settings-check, "A push past the queue": two submissions wait
/// and nobody is blamed, on a branch that tests each combination and on one
/// that tests the deepest first, and later rounds start no run for either.
#[test]
fn a_branch_that_names_a_check_nothing_gives_blames_no_one() {
    for batch in [false, true] {
        let own = policy(batch, "fail", 4).replace("[\"#gate\"]", "[\"#gate\", \"#gone\"]");
        let h = Harness::new(&own);
        given_by(&h, "gone:test", "gone", "gone/task");
        let one = submits(&h, "unit/1", "a/lib", "a2");
        let two = submits(&h, "unit/2", "b/lib", "b2");
        let tip = h.tip();
        h.settle();
        let mut ids = waiting(&h);
        ids.sort_unstable();
        assert_eq!(ids, [one, two], "batch {batch}");
        let held = h.doc().gate_held.expect("the branch waits");
        assert_eq!(held.at, tip);
        let entry = &held.entries[..];
        assert_eq!(entry.len(), 1);
        assert_eq!(entry[0].check, "#gone");
        let named = "which the gate of bolt/* requires (.config/sluice.toml line ";
        assert!(entry[0].why.contains(named), "{entry:?}");
        assert!(h.started().is_empty());
        assert!(h.w().delivered().is_empty(), "nobody is told of a failure");
        let begins = waits(&h);
        assert_eq!(begins.len(), 1, "{begins:?}");
        assert_eq!(begins[0].0, ["#gone"]);

        let runs = opened(&h).len();
        let version = h.w().version(BRANCH);
        for _ in 0..4 {
            h.step();
        }
        assert_eq!(opened(&h).len(), runs, "no further run");
        assert_eq!(h.w().version(BRANCH), version);
        assert_eq!(h.tip(), tip);
    }
}

/// satisfies: settings-check, "A submission that adds a fault of its own".
#[test]
fn a_fault_of_its_own_is_blamed_on_a_held_branch() {
    let h = faulty("[\"#gate\", \"#gone\"]");
    let one = submits(&h, "unit/1", "a/lib", "a2");
    h.settle();
    assert_eq!(waiting(&h), [one]);
    let wants =
        policy(false, "fail", 4).replace("[\"#gate\"]", "[\"#gate\", \"#gone\", \"#nope\"]");
    let two = submits(&h, "unit/2", POLICY_PATH, &wants);
    h.settle();
    let why = blamed(&h, two);
    assert_eq!(why.len(), 1, "its own fault alone: {why:?}");
    assert_eq!(why[0].entry.as_deref(), Some("#nope"));
    assert_eq!(waiting(&h), [one]);
}

/// satisfies: settings-check, "The task is added" and "The entry is
/// dropped": work that mends the gate lands past what waits, the wait ends,
/// logged once, and what waited is tested on the new revision.
#[test]
fn work_that_mends_the_gate_lands_and_ends_the_hold() {
    let dropped = policy(false, "fail", 4);
    for (path, content) in [("gone/task", "1"), (POLICY_PATH, dropped.as_str())] {
        let h = faulty("[\"#gate\", \"#gone\"]");
        let seven = submits(&h, "unit/7", "a/lib", "a2");
        h.settle();
        assert_eq!(waiting(&h), [seven]);
        let nine = submits(&h, "unit/9", path, content);
        h.settle();
        assert_eq!(h.sub(nine).state, State::Landed, "{path}");
        let tested = h.sub(nine).tested.unwrap();
        assert_eq!(tested.submissions, [nine], "without what waits");
        assert!(h.doc().gate_held.is_none());
        let gone = vec!["#gone".to_string()];
        assert_eq!(
            waits(&h),
            [(gone.clone(), Ok(vec![seven])), (gone, Err(true))]
        );
        assert_eq!(h.sub(seven).state, State::Landed);
        assert_ne!(h.sub(seven).tested.unwrap().on, tested.on);
    }
}

/// satisfies: settings-check, "Work that mends the gate lands and ends the
/// wait": the wait keeps what nothing gives yet, and what still fails for
/// it; and it ends once nothing is left to wait.
#[test]
fn a_hold_keeps_only_what_nothing_gives() {
    let h = faulty("[\"#gate\", \"#gone\", \"#lost\"]");
    let one = submits(&h, "unit/1", "a/lib", "a2");
    // It gives `#lost` itself, so only `#gone` stands in its way.
    let two = submits(&h, "unit/2", "lost/task", "1");
    h.settle();
    let mut ids = waiting(&h);
    ids.sort_unstable();
    assert_eq!(ids, [one, two]);
    assert_eq!(h.doc().gate_held.unwrap().entries.len(), 2);
    h.elsewhere(&[("lost/task", Some("0"))]);
    h.settle();
    let held = h.doc().gate_held.expect("it waits on the other");
    let left: Vec<_> = held.entries.iter().map(|e| e.check.as_str()).collect();
    assert_eq!(left, ["#gone"]);
    assert_eq!(held.at, h.tip());
    assert!(waiting(&h).contains(&one));
    assert_eq!(waits(&h).len(), 1, "it has not ended");
    for id in waiting(&h) {
        h.sluice()
            .withdraw(id, &Requester::Operator)
            .unwrap()
            .unwrap();
    }
    h.settle();
    assert!(h.doc().gate_held.is_none());
    let all = waits(&h);
    assert_eq!(all.len(), 2);
    assert_eq!(all[1], (vec!["#gone".to_string()], Err(false)));

    // The branch mends one of two, and one submission drops the other: it
    // waits no more, and lands.
    let h = faulty("[\"#gate\", \"#gone\", \"#lost\"]");
    let one = submits(&h, "unit/1", "a/lib", "a2");
    let drops = policy(false, "fail", 4).replace("[\"#gate\"]", "[\"#gate\", \"#gone\"]");
    let two = submits(&h, "unit/2", POLICY_PATH, &drops);
    h.settle();
    let mut ids = waiting(&h);
    ids.sort_unstable();
    assert_eq!(ids, [one, two]);
    h.elsewhere(&[("gone/task", Some("1"))]);
    h.settle();
    assert_eq!(h.sub(two).state, State::Landed);
    assert_eq!(h.sub(one).state, State::Landed, "tested once it landed");
    assert!(h.doc().gate_held.is_none());
}

/// `unit`'s worktree at a head with `changes`, which a list asked there
/// reads.
fn in_worktree(h: &Harness, unit: &str, changes: &[(&str, Option<&str>)]) -> std::path::PathBuf {
    let head = h.work(unit, unit, changes);
    let at = format!("/work/{unit}");
    h.w().at_path(unit, &at);
    h.w().worktree_at(&at, &head);
    at.into()
}

/// What a submit refused for the settings check named, each as its entry
/// and why, and whether it said the head lacks the branch's revision.
fn refused_for(refusal: &SubmitRefusal) -> (Vec<(Option<String>, String)>, bool) {
    match refusal {
        SubmitRefusal::Settings { refusals, behind } => {
            let each = refusals.iter().map(|r| (r.entry.clone(), r.why.clone()));
            (each.collect(), *behind)
        }
        other => panic!("refused for another reason: {other:?}"),
    }
}

/// satisfies: settings-check, "Refused in the worktree" and "Two worktrees
/// in one act": a tree that requires a check no task gives, one the runner
/// refuses and one whose policy does not parse are refused before the
/// queue, and the other worktree of the act with them; nothing is queued or
/// published. The check is made before the runner is asked what it keeps
/// out of CI.
#[test]
fn a_submission_whose_tree_fails_is_refused_before_the_queue() {
    let h = Harness::bolt();
    h.w().refuses_list_when("a/moon.yml: not YAML", |tree| {
        tree.contains_key("a/moon.yml")
    });
    let wants = policy(false, "fail", 4).replace("[\"#gate\"]", "[\"#gate\", \"#nope\"]");
    let nope = in_worktree(&h, "unit/nope", &[(POLICY_PATH, Some(&wants))]);
    let good = in_worktree(&h, "unit/good", &[("b/lib", Some("b2"))]);
    let refusal = h.try_submit("unit/nope", &[], 0).unwrap_err();
    let says = (
        Some("#nope".to_string()),
        "no task of the tree has the tag nope".to_string(),
    );
    assert_eq!(refused_for(&refusal), (vec![says.clone()], false));
    let asked: Vec<String> = h.w().asked_lists().into_iter().map(|(at, _)| at).collect();
    assert_eq!(asked[0], nope.display().to_string());
    assert!(h.w().asked_kept_out().is_empty());

    let refused = h
        .try_submit_group(&["unit/good", "unit/nope"], &[], 0)
        .unwrap_err();
    let named: Vec<&str> = refused.iter().map(|(w, _)| w.as_str()).collect();
    assert_eq!(named, ["unit/nope"]);
    assert_eq!(refused_for(&refused[0].1).0, [says]);
    let asked: Vec<String> = h.w().asked_lists().into_iter().map(|(at, _)| at).collect();
    assert!(asked.contains(&good.display().to_string()), "{asked:?}");

    in_worktree(&h, "unit/runner", &[("a/moon.yml", Some("{"))]);
    let refusal = h.try_submit("unit/runner", &[], 0).unwrap_err();
    let (why, _) = refused_for(&refusal);
    assert_eq!((why.len(), &why[0].0), (1, &None));
    assert!(why[0].1.ends_with("a/moon.yml: not YAML"), "{why:?}");

    in_worktree(&h, "unit/policy", &[(POLICY_PATH, Some(&unparsed()))]);
    // The branch moves on, which the refusal of a head without it says.
    h.elsewhere(&[("c/lib", Some("c2"))]);
    let refusal = h.try_submit("unit/policy", &[], 0).unwrap_err();
    let (why, behind) = refused_for(&refusal);
    assert!(why[0].1.contains("requires"), "{why:?}");
    assert!(behind);

    assert_eq!(h.version(), 0);
    assert!(h.w().published().is_empty());
    assert!(h.sluice().status(BRANCH).unwrap().submissions.is_empty());
    h.try_submit("unit/good", &[], 0).expect("accepted");
}

/// satisfies: settings-check, "No runner in the worktree", "A branch by
/// name" and "A submit to such a branch": a runner that cannot be started
/// takes the submission with a warning that says why; a branch by name has
/// its settings alone read, no list asked and no warning; and a tree with
/// only the branch's own fault is taken with a warning that names the gate
/// and the entry.
#[test]
fn a_submission_that_cannot_be_checked_is_taken_with_a_warning() {
    let h = Harness::bolt();
    h.w().list_fails(Some("no devenv"));
    in_worktree(&h, "unit/a", &[("a/lib", Some("a2"))]);
    let accepted = h.try_submit("unit/a", &[], 0).expect("accepted");
    match &accepted.warnings[..] {
        [w] => assert!(w.contains("not read") && w.contains("no devenv"), "{w}"),
        other => panic!("warned {other:?}"),
    }
    in_worktree(&h, "unit/b", &[(POLICY_PATH, Some(&unparsed()))]);
    let refusal = h.try_submit("unit/b", &[], 0).unwrap_err();
    assert!(refused_for(&refusal).0[0].1.contains("requires"));

    // By name: the settings alone, whatever the runner would say.
    let wants = policy(false, "fail", 4).replace("[\"#gate\"]", "[\"#gate\", \"#nope\"]");
    let asked = h.w().asked_lists().len();
    h.w().init("bolt/y", &[(POLICY_PATH, &wants)]);
    let accepted = h.try_submit_by_name("bolt/y").expect("accepted");
    assert!(accepted.warnings.is_empty(), "{:?}", accepted.warnings);
    let other = wants.replace("\"bolt/*\"", "\"bolt/z\"");
    h.w().init("bolt/z", &[(POLICY_PATH, &other)]);
    let refusal = h.try_submit_by_name("bolt/z").unwrap_err();
    let (why, behind) = refused_for(&refusal);
    assert!(
        why[0].1.contains("no [branches] table names bolt/x"),
        "{why:?}"
    );
    assert!(behind);
    assert_eq!(h.w().asked_lists().len(), asked);

    let h = faulty("[\"#gate\", \"#gone\"]");
    in_worktree(&h, "unit/a", &[("a/lib", Some("a2"))]);
    let accepted = h.try_submit("unit/a", &[], 0).expect("accepted");
    assert_eq!(
        accepted.warnings,
        [
            "no task of bolt/x has the tag gone, which the gate of bolt/* requires \
             (.config/sluice.toml line 7): the submission waits until work lands that adds the \
             task or stops requiring it"
        ]
    );
    // A fault of the work's own beside the branch's is refused alone.
    let more = policy(false, "fail", 4).replace("[\"#gate\"]", "[\"#gate\", \"#gone\", \"#nope\"]");
    in_worktree(&h, "unit/c", &[(POLICY_PATH, Some(&more))]);
    let (why, _) = refused_for(&h.try_submit("unit/c", &[], 0).unwrap_err());
    let entries: Vec<Option<&str>> = why.iter().map(|(e, _)| e.as_deref()).collect();
    assert_eq!(entries, [Some("#nope")]);
}

/// A branch that requires `old:test`'s tag, whose task a tree has until it
/// holds `docs/gone`, a path no check reads; covered by a result, one
/// submission having landed through the queue.
fn covered() -> Harness {
    let own = policy(false, "fail", 4).replace("[\"#gate\"]", "[\"#gate\", \"#old\"]");
    let h = Harness::new(&own);
    h.w().tagged_task("old:test", "old/", "old");
    h.w()
        .drops_when("old:test", |tree| tree.contains_key("docs/gone"));
    h.w().refuses_workflow(workflow_refusal(None), "no input");
    submits(&h, "unit/first", "c/lib", "c2");
    h.settle();
    assert!(h.doc().verified);
    h
}

/// satisfies: landing-beside: work no required check reads, whose tree gives
/// no task for a required check or whose workflow sluice cannot start, does
/// not land beside the queue. It takes the queue, where its combination is
/// refused and it is blamed.
#[test]
fn work_whose_tree_fails_takes_the_queue() {
    for (path, content, why) in [
        ("docs/gone", "x", "no task of the tree has the tag old"),
        (
            ".github/workflows/sluice.yml",
            "no input",
            "it takes no input combination",
        ),
    ] {
        let h = covered();
        let before = h.tip();
        let id = queued_unread(&h, "unit/docs", &[(path, Some(content))]);
        h.settle();
        let refused = blamed(&h, id);
        assert!(refused[0].why.contains(why), "{refused:?}");
        assert_eq!(h.sub(id).beside, None);
        assert_eq!(h.tip(), before);
        // Docs beside it, whose tree passes, land beside the queue.
        let docs = submits(&h, "unit/guide", "docs/guide.md", "guide");
        h.settle();
        assert_eq!(h.sub(docs).beside, Some(Beside::Landed));
    }
}

/// The refusal of [`WORKFLOW`] for what it holds, by the rule `rule` where
/// it is one's.
fn workflow_refusal(rule: Option<&str>) -> SettingsRefusal {
    SettingsRefusal {
        file: WORKFLOW.into(),
        why: "it takes no input combination".into(),
        rule: rule.map(str::to_string),
        ..SettingsRefusal::default()
    }
}

/// Whether the branch's log blames anyone, or says that it waits.
fn blames_or_waits(h: &Harness) -> bool {
    let events = h.events();
    let of = |e: &Event| matches!(e, Event::Blamed { .. } | Event::GateHeld { .. });
    events.iter().any(of) || h.doc().gate_held.is_some()
}

/// satisfies: settings-check, "Another file is changed", "A change leaves it
/// broken" and "A change mends it": where the branch's own revision holds a
/// workflow the check refuses, work on another file is taken with no
/// warning, runs and lands, and blames nobody; work that leaves the file
/// refused otherwise is refused at the submit, and blamed in the queue where
/// an older sluice took it; and work that mends it lands.
#[test]
fn a_landed_workflow_blames_no_change_of_another_file() {
    let h = Harness::bolt();
    for content in ["no input", "still no input"] {
        h.w().refuses_workflow(workflow_refusal(None), content);
    }
    h.elsewhere(&[(WORKFLOW, Some("no input"))]);

    in_worktree(&h, "unit/a", &[("a/lib", Some("a2"))]);
    let accepted = h.try_submit("unit/a", &[], 0).expect("accepted");
    assert!(accepted.warnings.is_empty(), "{:?}", accepted.warnings);
    h.settle();
    assert_eq!(h.sub(accepted.id).state, State::Landed);
    assert_eq!(opened(&h).len(), 1, "its run opened");
    assert!(!blames_or_waits(&h));

    let leaves = [(WORKFLOW, Some("still no input"))];
    in_worktree(&h, "unit/b", &leaves);
    let (why, _) = refused_for(&h.try_submit("unit/b", &[], 0).unwrap_err());
    assert_eq!(why, [(None, workflow_refusal(None).why)]);
    let id = queued_unread(&h, "unit/c", &leaves);
    h.settle();
    assert_eq!(blamed(&h, id), [workflow_refusal(None)]);

    in_worktree(&h, "unit/d", &[(WORKFLOW, Some("its inputs"))]);
    let mends = h.try_submit("unit/d", &[], 0).expect("accepted");
    h.settle();
    assert_eq!(h.sub(mends.id).state, State::Landed);
}

/// satisfies: settings-check, "Another line of the policy" and "A second
/// gap": on a signed branch whose policy has a gate with a check no signer it
/// trusts can give, a change of a comment lands, and one that brings a second
/// such check is blamed for that one alone.
#[test]
fn a_landed_gap_blames_no_change_of_another_line() {
    let gate = |require: &str| {
        signed() + &format!("\n[branches.main]\nremote = \"origin\"\nrequire = [{require}]\n")
    };
    let own = gate("\"a:test\"");
    let h = Harness::new(&own);
    h.w().signs_as("box");
    let comment = format!("# ours\n{own}");
    let id = queued_unread(&h, "unit/a", &[(POLICY_PATH, Some(&comment))]);
    settle_signed(&h);
    assert_eq!(h.sub(id).state, State::Landed, "{:?}", h.sub(id));
    assert!(!blames_or_waits(&h));

    let second = gate("\"a:test\", \"b:test\"");
    let id = queued_unread(&h, "unit/b", &[(POLICY_PATH, Some(&second))]);
    settle_signed(&h);
    let why = blamed(&h, id);
    assert_eq!(why.len(), 1, "{why:?}");
    assert_eq!(why[0].gate.as_deref(), Some("main"));
    assert_eq!(why[0].rule.as_deref(), Some(TRUST_RULE));
    assert!(why[0].why.contains("b:test"), "{why:?}");
    assert!(!why[0].why.contains("a:test"), "{why:?}");
}

/// satisfies: settings-check, "A bolt takes main": a branch that follows
/// `main` takes a workflow of `main`'s that is refused for its form alone,
/// and lands the take; the same work on a branch that follows none is
/// blamed.
#[test]
fn a_take_of_a_landed_workflow_blames_nobody() {
    let refusal = workflow_refusal(Some("a-rule"));
    let own = policy(false, "fail", 4) + "\n[branches.main]\nrequire = [\"#gate\"]\n";
    let h = Harness::new(&own);
    h.w().refuses_workflow(refusal.clone(), "another form");
    h.w().set_branch("main", &h.tip());
    h.w().delete_branch(BRANCH);
    let made = h.sluice().make_branch(BRANCH, "main").unwrap();
    assert!(made.is_ok(), "{made:?}");
    let form = [(WORKFLOW, Some("another form"))];
    h.w().hand_commit("main", &form);
    let take = h.try_submit_by_name("main").expect("accepted");
    assert!(take.warnings.is_empty(), "{:?}", take.warnings);
    h.settle();
    assert_eq!(h.sub(take.id).state, State::Landed, "{:?}", h.sub(take.id));
    let landed = h.file(&h.tip(), WORKFLOW);
    assert_eq!(landed.as_deref(), Some("another form"));
    assert!(!blames_or_waits(&h));

    let h = Harness::new(&own);
    h.w().refuses_workflow(refusal.clone(), "another form");
    let id = queued_unread(&h, "unit/a", &form);
    h.settle();
    assert_eq!(blamed(&h, id), [refusal]);
}

/// satisfies: settings-check, "A host takes a newer sluice", and
/// landing-beside: where the branch's own workflow is one this sluice
/// refuses, work that only changes docs, which no required check reads,
/// lands beside the queue; and work that brings such a workflow, no more
/// read by a check, takes the queue and is blamed there.
#[test]
fn a_refused_workflow_never_lands_beside() {
    let refusal = workflow_refusal(Some("a-rule"));
    let h = covered();
    let id = submits(&h, "unit/old", WORKFLOW, "an older form");
    h.settle();
    assert_eq!(h.sub(id).state, State::Landed);
    // The host takes a newer sluice, which writes the file otherwise.
    for content in ["an older form", "another form"] {
        h.w().refuses_workflow(refusal.clone(), content);
    }
    let docs = submits(&h, "unit/docs", "docs/guide.md", "guide");
    h.settle();
    assert_eq!(h.sub(docs).beside, Some(Beside::Landed));

    let (before, started) = (h.tip(), h.started().len());
    let id = queued_unread(&h, "unit/form", &[(WORKFLOW, Some("another form"))]);
    h.settle();
    assert_eq!(blamed(&h, id), [refusal]);
    assert_eq!(h.sub(id).beside, None);
    assert_eq!((h.tip(), h.started().len()), (before, started));
}

/// satisfies: landing-beside: docs whose tree passes the settings check land
/// beside the queue at the first round that reads them, the tasks listed
/// once, in the checkout the affected reading asks of, with no run and no
/// place made.
#[test]
fn docs_whose_tree_passes_still_land_beside() {
    let h = covered();
    let (started, places) = (h.started().len(), h.made_places().len());
    let (lists, pairs) = (h.w().asked_lists().len(), h.w().read_pairs().len());
    let docs = submits(&h, "unit/docs", "docs/guide.md", "guide");
    h.step();
    let sub = h.sub(docs);
    assert_eq!(sub.state, State::Landed, "{sub:?}");
    assert_eq!(sub.beside, Some(Beside::Landed));
    assert_eq!(
        (h.started().len(), h.made_places().len()),
        (started, places)
    );
    let read = h.w().read_pairs().split_off(pairs);
    let listed = h.w().asked_lists().split_off(lists);
    assert_eq!(read.len(), 1, "{read:?}");
    assert_eq!(listed.len(), 1, "{listed:?}");
    assert_eq!(
        listed[0].0, read[0].1 .0,
        "the tree read is the tree listed"
    );
    assert_eq!(listed[0].1.entries, ["#gate", "#old"]);
}

/// satisfies: settings-check, "Work cut before the workflows were written
/// again", "Work cut before a gap was mended", "Work cut before a pool's
/// workflow was mended", "Work cut before, with an edit of its own", "The old
/// text written back" and "A combination": work cut while the branch held a
/// fault, which the branch has mended since, is taken with no warning and
/// lands with the branch's newer text. Work so cut that changes the faulty
/// file and leaves it refused is refused at the submit, and so is work that
/// takes the branch in and writes the old text back; and a combination that
/// holds the old text is blamed.
#[test]
fn work_cut_before_a_landing_is_refused_for_nothing_it_left_alone() {
    struct Case {
        policy: String,
        path: &'static str,
        /// What the branch held, what an edit leaves and what it holds since.
        old: String,
        edited: String,
        new: String,
        rule: Option<&'static str>,
    }
    let workflow = |rule: Option<&'static str>| Case {
        policy: policy(false, "fail", 4),
        path: WORKFLOW,
        old: "an older form".into(),
        edited: "an older form, edited".into(),
        new: "this sluice's form".into(),
        rule,
    };
    let gate = |rest: &str| signed() + "\n[branches.main]\nremote = \"origin\"\n" + rest;
    let gap = Case {
        policy: gate("require = [\"a:test\"]\n"),
        path: POLICY_PATH,
        old: gate("require = [\"a:test\"]\n"),
        edited: gate("require = [\"a:test\", \"b:test\"]\n"),
        new: gate("require = [\"a:test\"]\ntrust = [\"box\"]\n"),
        rule: Some(TRUST_RULE),
    };
    // One the check refuses for its form, one that cannot take a run, which
    // no rule of a release names, and a gap in a gate's trust.
    for case in [workflow(Some("a-rule")), workflow(None), gap] {
        let h = Harness::new(&case.policy);
        for content in [&case.old, &case.edited] {
            h.w().refuses_workflow(workflow_refusal(case.rule), content);
        }
        let refused = |why: &[SettingsRefusal]| {
            assert_eq!(why.len(), 1, "{why:?}");
            assert_eq!(why[0].file, case.path);
            assert_eq!(why[0].rule.as_deref(), case.rule);
        };
        let refused_at_submit = |unit: &str| match h.try_submit(unit, &[], 0) {
            Err(SubmitRefusal::Settings { refusals, behind }) => {
                refused(&refusals);
                behind
            }
            other => panic!("{unit}: {other:?}"),
        };
        h.elsewhere(&[(case.path, Some(&case.old))]);
        in_worktree(&h, "unit/a", &[("a/lib", Some("a2"))]);
        in_worktree(&h, "unit/edits", &[(case.path, Some(&case.edited))]);
        let cut = h.w().work(&h.tip(), &[("b/lib", Some("b2"))]);
        let tip = h.elsewhere(&[(case.path, Some(&case.new))]);

        let accepted = submit_signed(&h, "unit/a");
        assert!(accepted.warnings.is_empty(), "{:?}", accepted.warnings);
        assert!(refused_at_submit("unit/edits"), "it lacks the landing");
        // The branch taken in, the old text kept over the branch's.
        let back = h.w().merge_ours(&cut, &tip, "take the branch in");
        assert_eq!(h.file(&back, case.path).as_ref(), Some(&case.old));
        h.w().session("unit/back", "unit/back", &back);
        h.w().at_path("unit/back", "/work/unit/back");
        h.w().worktree_at("/work/unit/back", &back);
        assert!(!refused_at_submit("unit/back"), "it holds the landing");

        settle_signed(&h);
        let sub = h.sub(accepted.id);
        assert_eq!(sub.state, State::Landed, "{sub:?}");
        assert_eq!(h.file(&h.tip(), case.path).as_ref(), Some(&case.new));
        assert_eq!(h.file(&h.tip(), "a/lib").as_deref(), Some("a2"));
        assert!(!blames_or_waits(&h));

        let id = queued_unread(&h, "unit/old", &[(case.path, Some(&case.old))]);
        settle_signed(&h);
        refused(&blamed(&h, id));
    }
}

/// satisfies: settings-check, "Only a fault the branch holds now makes its
/// work wait", each scenario, for a required check no task gives and a setup
/// sluice does not know: held by the branch's current revision, the work is
/// taken with a warning that names the fault and what ends it, and waits,
/// blamed for nothing; brought by the work, it is refused at the submit and
/// blamed in the queue; and held only where the head was cut, it is refused,
/// to take the branch in first. A policy that does not parse is the same
/// where the work brings it; where the branch holds it, its status is
/// refused with the fault, and what is queued is blamed for nothing and
/// tested once a push mends the policy.
#[test]
fn only_a_fault_the_branch_holds_now_makes_work_wait() {
    let pool = |setup: &str| {
        signed()
            + "\n[signers.forge]\ngithub = { workflow = \"w.yml\", ref = \"refs/heads/main\" }\n\
               \n[pools.forge]\ngithub = { workflow = \"w.yml\" }\nsigner = \"forge\"\n\
               runners = { linux-x64 = \"ubuntu-24.04\" }\n"
            + setup
            + "\n[systems]\nlinux-x64 = { os = \"linux\", arch = \"x86_64\" }\n"
    };
    let gone = signed().replace("[\"#gate\"]", "[\"#gate\", \"#gone\"]");
    let faults = [
        (
            signed(),
            gone,
            "has the tag gone",
            "adds the task or stops requiring it",
        ),
        (
            pool(""),
            pool("setup = \"bun\"\n"),
            "setup names bun",
            "names a setup that sluice knows",
        ),
    ];
    let refused = |h: &Harness, unit: &str, says: &str| {
        let (why, behind) = refused_for(&h.try_submit(unit, &[], 0).unwrap_err());
        assert_eq!(why.len(), 1, "{why:?}");
        assert!(why[0].1.contains(says), "{says}: {why:?}");
        behind
    };
    let brought = |sound: &str, fault: &str, says: &str| {
        let h = Harness::new(sound);
        let brings = [(POLICY_PATH, Some(fault))];
        in_worktree(&h, "unit/brings", &brings);
        assert!(!refused(&h, "unit/brings", says));
        let id = queued_unread(&h, "unit/queued", &brings);
        settle_signed(&h);
        let why = blamed(&h, id);
        assert_eq!(why.len(), 1, "{why:?}");
        assert!(why[0].why.contains(says), "{says}: {why:?}");
        assert!(h.doc().gate_held.is_none());
    };
    for (sound, fault, says, ends) in &faults {
        // The branch holds it.
        let h = Harness::new(fault);
        in_worktree(&h, "unit/a", &[("a/lib", Some("a2"))]);
        let accepted = submit_signed(&h, "unit/a");
        let [warning] = &accepted.warnings[..] else {
            panic!("one warning: {:?}", accepted.warnings);
        };
        assert!(warning.contains(says), "{warning}");
        let until = format!("waits until work lands that {ends}");
        assert!(warning.contains(&until), "{warning}");
        settle_signed(&h);
        assert_eq!(waiting(&h), [accepted.id]);
        assert!(h.w().delivered().is_empty(), "nobody is told");
        let held = h.sluice().status(BRANCH).unwrap().gate_held;
        let held = held.expect("the status says what it waits for");
        assert_eq!(held.ids, [accepted.id]);
        let [entry] = &held.entries[..] else {
            panic!("one fault: {held:?}");
        };
        assert!(entry.why.contains(says), "{entry:?}");
        assert_eq!(entry.mended_by(), *ends);

        // The work brings it.
        brought(sound, fault, says);

        // The branch held it when the work was cut.
        let h = Harness::new(fault);
        in_worktree(&h, "unit/a", &[("a/lib", Some("a2"))]);
        h.elsewhere(&[(POLICY_PATH, Some(sound))]);
        assert!(refused(&h, "unit/a", says), "to take the branch in first");
        assert_eq!(h.version(), 0, "nothing is queued");
    }

    let sound = signed();
    let broken = sound.replace("require = ", "requires = ");
    brought(&sound, &broken, "requires");
    // The branch's own policy does not parse.
    let h = Harness::new(&sound);
    in_worktree(&h, "unit/7", &[("a/lib", Some("a2"))]);
    let seven = h.submit("unit/7");
    h.elsewhere(&[(POLICY_PATH, Some(&broken))]);
    for _ in 0..3 {
        let e = signer(&h).step(BRANCH).expect_err("no round runs");
        assert!(format!("{e:#}").contains("requires"), "{e:#}");
    }
    let e = h
        .sluice()
        .status(BRANCH)
        .expect_err("its status is refused");
    assert!(format!("{e:#}").contains("requires"), "{e:#}");
    let sub = h.sub(seven);
    assert!(!sub.state.is_out() && sub.failed.is_empty(), "{sub:?}");
    assert!(!blames_or_waits(&h) && h.started().is_empty());
    h.elsewhere(&[(POLICY_PATH, Some(&sound))]);
    settle_signed(&h);
    assert_eq!(h.sub(seven).state, State::Landed);
    assert!(!blames_or_waits(&h));
}
