//! The settings check: sluice reads its own settings in each combination
//! before its checks run, and in each submission before it is queued
//! (`a-candidate-whose-tree-gives-no-readable-gate-fails-the-settings-check`).
//! A tree whose policy cannot be read, or that requires a check no task
//! gives, is blamed on the submission that made it so.

use sluice_conformance::{policy, Harness, Rig};
use sluice_core::policy::POLICY_PATH;
use sluice_core::records::{Event, State, SETTINGS_CHECK};
use sluice_seams::SettingsRefusal;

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
    h.work("unit/2", "agent-2", &[(POLICY_PATH, Some(&unparsed()))]);
    h.work("unit/3", "agent-3", &[("c/lib", Some("c2"))]);
    let one = h.submit("unit/1");
    let two = h.submit("unit/2");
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
    let told: Vec<_> = h.delivered_to("agent-2");
    assert_eq!(told.len(), 1, "{told:?}");
}

/// A rig under `bolt`'s policy, its one submission leaving `content` at
/// `path`, removed where it is `None`; settled, with the submission.
fn submitted(h: &Harness, path: &str, content: Option<&str>) -> u64 {
    h.work("unit/bad", "agent-bad", &[(path, content)]);
    let id = h.submit("unit/bad");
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
    const WORKFLOW: &str = ".github/workflows/sluice.yml";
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
