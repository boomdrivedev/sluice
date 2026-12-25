//! A fault of the branch's own settings: a list that names a pool that is
//! not there stops only its checks, and its mend lands or the status says
//! the way out; a policy that does not parse names its line and the way out
//! (gate-mend).

use sluice_conformance::{policy, Harness, Rig, BRANCH};
use sluice_core::line::Line;
use sluice_core::policy::POLICY_PATH;
use sluice_core::records::State;
use sluice_seams::Written;

/// The bolt policy that requires `c:test` beside its gate, and lists it in
/// `places`.
fn listed(places: &str) -> String {
    let own = policy(false, "fail", 4).replace("[\"#gate\"]", "[\"a:test\", \"c:test\"]");
    own + &format!("\n[runs_on]\n\"c:test\" = [{places}]\n")
}

/// What the branch's status warns of.
fn warned(h: &Harness) -> Vec<String> {
    h.sluice().status(BRANCH).expect("its status").warnings
}

/// The submission `id`, blamed for nothing and told of nothing.
fn blamed_for_nothing(h: &Harness, id: u64) {
    let sub = h.sub(id);
    assert!(!sub.state.is_out() && sub.failed.is_empty(), "{sub:?}");
    assert!(h.w().delivered().is_empty(), "nobody is told");
}

/// The checks that the runs started so far were given.
fn ran(h: &Harness) -> Vec<String> {
    h.requests().into_iter().flat_map(|r| r.required).collect()
}

/// satisfies: gate-mend, "One of two places is there" and "The change cannot
/// alter the check". A list keeps its other place, so work lands as before,
/// the mend among it, and the status names the pool until then. A check that
/// the list leaves no place needs no run where the landing's reading says
/// that the mend cannot alter it.
#[test]
fn a_mend_of_a_list_that_names_no_pool_lands() {
    let sound = listed("\"hosts\"");

    // One of two places is there.
    let h = Harness::new(&listed("\"forge\", \"hosts\""));
    h.work("unit/a", "agent-a", &[("c/lib", Some("c2"))]);
    let other = h.submit("unit/a");
    h.settle();
    assert_eq!(h.sub(other).state, State::Landed);
    assert!(ran(&h).contains(&"c:test".to_string()));
    let said = warned(&h);
    assert_eq!(said.len(), 1, "{said:?}");
    for word in ["[runs_on] \"c:test\"", "\"forge\""] {
        assert!(said[0].contains(word), "{word}: {said:?}");
    }
    h.work("unit/mend", "agent-m", &[(POLICY_PATH, Some(&sound))]);
    let mend = h.submit("unit/mend");
    h.settle();
    assert_eq!(h.sub(mend).state, State::Landed, "{:?}", h.sub(mend));
    assert_eq!(warned(&h), Vec::<String>::new());

    // No place is left, on a revision that a verdict covers.
    let h = Harness::new(&listed("\"forge\""));
    h.step();
    covered(&h);
    h.work("unit/mend", "agent-m", &[(POLICY_PATH, Some(&sound))]);
    let mend = h.submit("unit/mend");
    h.settle();
    assert_eq!(h.sub(mend).state, State::Landed, "{:?}", h.sub(mend));
    assert!(!ran(&h).contains(&"c:test".to_string()), "it ran nowhere");
    // The next combination runs it where the mended list says.
    h.work("unit/a", "agent-a", &[("c/lib", Some("c2"))]);
    let next = h.submit("unit/a");
    h.settle();
    assert_eq!(h.sub(next).state, State::Landed, "{:?}", h.sub(next));
    assert!(ran(&h).contains(&"c:test".to_string()));
}

/// The branch's revision, written as one that a verdict covers.
fn covered(h: &Harness) {
    let s = h.sluice();
    let state = s.seams().state;
    let mut line = Line::load(BRANCH, state.read(BRANCH).unwrap()).unwrap();
    line.doc.base = Some(h.tip());
    line.doc.verified = true;
    let _lock = state.lock(BRANCH).unwrap().expect("the branch's lock");
    let wrote = state.write(BRANCH, line.version, line.changes()).unwrap();
    assert!(matches!(wrote, Written::Written(_)));
}

/// satisfies: gate-mend, "No place is left" and "The check needs a result":
/// on a revision that nothing covers, the check that has no place left keeps
/// its run open past every limit and blames nobody, and the others run. The
/// status names the check, its list and the command that pushes the mend
/// past the queue; once it is pushed, what waited lands.
#[test]
fn a_mend_that_no_queue_can_land_says_the_way_out() {
    let gone = listed("\"forge\"");
    let sound = listed("\"hosts\"");
    let h = Harness::new(&gone);
    h.work("unit/mend", "agent-m", &[(POLICY_PATH, Some(&sound))]);
    let mend = h.submit("unit/mend");
    h.work("unit/a", "agent-a", &[("a/lib", Some("a2"))]);
    let other = h.submit("unit/a");
    let others_alone = || {
        let ran = ran(&h);
        assert!(
            !ran.is_empty() && ran.iter().all(|c| c == "a:test"),
            "{ran:?}"
        );
    };
    h.settle();
    others_alone();
    blamed_for_nothing(&h, mend);
    blamed_for_nothing(&h, other);
    // Longer than the gate's own 20 minutes.
    h.w().advance(chrono::Duration::hours(2));
    h.settle();
    others_alone();
    blamed_for_nothing(&h, mend);
    blamed_for_nothing(&h, other);

    let said = warned(&h);
    let ways: Vec<&String> = said
        .iter()
        .filter(|w| w.contains("no queue can land"))
        .collect();
    let [way] = &ways[..] else {
        panic!("one way out: {said:?}");
    };
    for word in [
        "c:test",
        "[runs_on] \"c:test\"",
        "\"forge\"",
        "git update-ref refs/heads/bolt/x <commit>",
    ] {
        assert!(way.contains(word), "{word}: {way}");
    }

    h.elsewhere(&[(POLICY_PATH, Some(&sound))]);
    h.settle();
    assert_eq!(h.sub(other).state, State::Landed, "{:?}", h.sub(other));
    assert_eq!(warned(&h), Vec::<String>::new());
}

/// satisfies: gate-mend, "A push past the queue broke it": each command on
/// the branch is refused with the file, the line, who may push the mend and
/// the command, whether or not the rest of the file can be read; what is
/// queued is blamed for nothing, and another branch goes on.
#[test]
fn a_policy_that_does_not_parse_names_the_line_and_the_way_out() {
    let here = policy(false, "fail", 4);
    let on_origin = here.replace(
        "trust = [\"open\", \"sandbox\", \"container\"]\n",
        "trust = [\"box\"]\nremote = \"origin\"\n",
    ) + "\n[signers.box]\nssh = \"box ssh-ed25519 AAAA\"\n";
    let moved = "git update-ref refs/heads/bolt/x <commit>";
    let pushed = "git push origin <commit>:bolt/x";
    let line_of = |text: &str, what: &str| {
        let at = text.lines().position(|l| l.starts_with(what));
        at.expect("the line") + 1
    };
    let key = |own: &str| own.replace("require = ", "requires = ");
    let torn = format!("{here}[torn\n");
    for (own, broken, what, ways) in [
        (&here, key(&here), "requires", vec![moved]),
        (&on_origin, key(&on_origin), "requires", vec![pushed]),
        (
            &here,
            torn,
            "[torn",
            vec!["git push <remote> <commit>:bolt/x", moved],
        ),
    ] {
        let h = Harness::new(own);
        h.w().set_branch("bolt/y", &h.tip());
        h.work("unit/a", "agent-a", &[("a/lib", Some("a2"))]);
        let queued = h.submit("unit/a");
        h.elsewhere(&[(POLICY_PATH, Some(&broken))]);

        let s = h.sluice();
        let line = format!("line {}", line_of(&broken, what));
        for refused in [
            s.status(BRANCH).err().expect("its status is refused"),
            s.step(BRANCH).err().expect("no round runs"),
        ] {
            let words = format!("{refused:#}");
            let who = ["no queue can land the mend", "whoever"];
            for word in [POLICY_PATH, &line].into_iter().chain(who) {
                assert!(words.contains(word), "{word}: {words}");
            }
            for way in &ways {
                assert!(words.contains(way), "{way}: {words}");
            }
        }
        blamed_for_nothing(&h, queued);
        assert!(h.started().is_empty());
        s.step("bolt/y").expect("another branch goes on");
    }
}
