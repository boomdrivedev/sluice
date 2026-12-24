//! What a combination affects, as the leading host reads it before a
//! pool's job starts for it, and again as it lands: no job starts for a
//! check that the combination cannot change, every check runs where the
//! reading rules none out, and no pass lands on what the records say of it
//! alone.

use sluice_conformance::{policy, Harness, Rig, BRANCH};
use sluice_core::records::{Candidate, CheckOutcome, Ended, Event, RunState, State, SystemRun};
use sluice_seams::{Launch, RunRequest};

use super::{candidates, forge_job, lead};

const MACOS: &str = "macos-arm64";
const LINUX: &str = "linux-x64";

/// `a:test` on macOS and `b:test` on Linux.
const APART: [(&str, &str); 2] = [("a:test", MACOS), ("b:test", LINUX)];

/// `a:test` and `b:test`, both on macOS.
const TOGETHER: [(&str, &str); 2] = [("a:test", MACOS), ("b:test", MACOS)];

/// A branch whose records are on its remote, which requires each of
/// `required` on its own system. It trusts `box`, the signer of its lead,
/// which may claim no run, and `forge`, the signer of the pool `forge`,
/// which has a runner for each system and so takes every run.
fn pooled(required: &[(&str, &str)]) -> Harness {
    let require: Vec<String> = required.iter().map(|(c, _)| format!("{c:?}")).collect();
    let systems: String = required
        .iter()
        .map(|(c, s)| format!("{c:?} = [{s:?}]\n"))
        .collect();
    let p = policy(false, "fail", 4)
        .replace(
            "trust = [\"open\", \"sandbox\", \"container\"]\n",
            "trust = [\"box\", \"forge\"]\nremote = \"origin\"\n",
        )
        .replace(
            "require = [\"#gate\"]",
            &format!("require = [{}]", require.join(", ")),
        )
        + &format!("\n[branches.\"bolt/*\".systems_for]\n{systems}")
        + "\n[signers.box]\nssh = \"box ssh-ed25519 AAAA\"\nsystems = []\n\
         \n[signers.forge]\ngithub = { workflow = \".github/workflows/sluice.yml\", ref = \"refs/heads/main\" }\n\
         \n[pools.forge]\ngithub = { workflow = \".github/workflows/sluice.yml\" }\nsigner = \"forge\"\n\
         runners = { linux-x64 = \"ubuntu-24.04\", macos-arm64 = \"macos-15\" }\n\
         \n[systems]\nlinux-x64 = { os = \"linux\", arch = \"x86_64\" }\n\
         macos-arm64 = { os = \"macos\", arch = \"aarch64\" }\n";
    let h = Harness::new(&p);
    h.w().signs_as("box");
    h
}

/// One round of the branch's lead.
fn round(h: &Harness) {
    lead(h).step(BRANCH).unwrap();
}

/// A submission of `changes` from the session `unit`.
fn submit(h: &Harness, unit: &str, changes: &[(&str, Option<&str>)]) -> u64 {
    h.work(unit, unit, changes);
    h.submit(unit)
}

/// The combination under test or judged whose newest submission is `id`.
fn holding(h: &Harness, id: u64) -> Candidate {
    candidates(h)
        .into_iter()
        .find(|c| c.submissions.last() == Some(&id))
        .unwrap_or_else(|| panic!("no combination of #{id}: {:?}", h.sub(id)))
}

/// Each run of the pool's jobs that a claim holds and that no job ran yet,
/// of the combination of `id`.
fn waiting(h: &Harness, id: u64) -> Vec<SystemRun> {
    candidates(h)
        .into_iter()
        .filter(|c| c.submissions.last() == Some(&id))
        .flat_map(|c| c.runs)
        .filter(|r| r.state == RunState::Claimed)
        .collect()
}

/// The claim of `run`.
fn claim(run: &SystemRun) -> String {
    run.claim.clone().expect("a pool's claim").by
}

/// The pool's job of each waiting run of `id`'s combination runs its checks
/// and signs their results.
fn run_jobs(h: &Harness, id: u64) {
    for run in waiting(h, id) {
        forge_job(h, &claim(&run));
    }
}

/// Rounds of the lead, with each job of `id`'s combination run between
/// them, until `id` is out of the queue.
fn see_through(h: &Harness, id: u64) {
    for _ in 0..12 {
        round(h);
        if h.sub(id).state.is_out() {
            return;
        }
        run_jobs(h, id);
    }
    panic!("#{id} never left the queue: {:?}", h.sub(id));
}

/// A first submission landed, so that a verdict covers the branch.
fn covered(h: &Harness) {
    let first = submit(h, "unit/first", &[("c/lib", Some("c2"))]);
    see_through(h, first);
    assert_eq!(h.sub(first).state, State::Landed, "{:?}", h.sub(first));
    round(h);
    assert!(h.doc().verified, "a verdict covers the branch");
}

/// The jobs started since the first `before`.
fn jobs_since(h: &Harness, before: usize) -> Vec<Launch> {
    h.w().launches().split_off(before)
}

/// The systems of `jobs`.
fn systems(jobs: &[Launch]) -> Vec<&str> {
    let mut of: Vec<&str> = jobs.iter().filter_map(|l| l.system.as_deref()).collect();
    of.sort_unstable();
    of
}

/// The requests of the runs started for the combination `id` was tested in.
fn requests_of(h: &Harness, id: u64) -> Vec<RunRequest> {
    let combination = h.sub(id).tested.expect("tested").combination;
    h.w()
        .requests()
        .into_iter()
        .filter(|r| r.revision == combination)
        .collect()
}

/// Whether a result of `check` is signed for the combination `id` was
/// tested in.
fn signed_result(h: &Harness, id: u64, check: &str) -> bool {
    let combination = h.sub(id).tested.expect("tested").combination;
    h.results()
        .iter()
        .any(|r| r.task == check && r.combination == combination)
}

/// The run of `c` given `check`, which no job ran: ended and closed under
/// no claim, the check passed, its end saying that nothing ran and why.
fn ended_with_no_job<'c>(c: &'c Candidate, check: &str) -> &'c SystemRun {
    let run = c
        .runs
        .iter()
        .rfind(|r| r.checks.iter().any(|x| x == check))
        .unwrap_or_else(|| panic!("a run holds {check}: {c:?}"));
    assert_eq!(run.state, RunState::Closed, "{run:?}");
    assert!(run.claim.is_none() && run.place.is_none(), "{run:?}");
    let ended = run.ended.as_ref().expect("ended");
    assert_eq!(ended.outcomes.get(check), Some(&CheckOutcome::Passed));
    assert_eq!(
        ended.why.as_deref(),
        Some("its combination changes nothing it reads, so nothing ran")
    );
    run
}

/// How many times the log says a combination was read unsigned.
fn unsigned_reads(h: &Harness) -> usize {
    h.events()
        .iter()
        .filter(|e| matches!(e, Event::Unsigned { .. }))
        .count()
}

/// How many times the log blames `id`.
fn blames(h: &Harness, id: u64) -> usize {
    h.events()
        .iter()
        .filter(|e| matches!(e, Event::Blamed { id: of, .. } if *of == id))
        .count()
}

/// `id` ended blamed once, for `check` alone, whose pass is not signed, and
/// nothing landed since the branch stood at `tip`, however many rounds
/// follow.
fn blamed_for_unsigned(h: &Harness, id: u64, check: &str, tip: &sluice_seams::Rev) {
    for _ in 0..4 {
        round(h);
    }
    let sub = h.sub(id);
    assert_eq!(sub.state, State::Failed, "{sub:?}");
    let failed: Vec<(&str, bool)> = sub
        .failed
        .iter()
        .map(|f| (f.task.as_str(), f.unsigned_pass.is_some()))
        .collect();
    assert_eq!(failed, [(check, true)], "{sub:?}");
    assert_eq!(unsigned_reads(h), 1, "{:?}", h.events());
    assert_eq!(blames(h, id), 1, "{:?}", h.events());
    assert_eq!(h.tip(), *tip, "nothing lands");
}

/// satisfies: `a-run-runs-the-checks-its-candidate-affects@e25bf2350d01`,
/// `a-verdict-is-the-gate-read-over-the-checks-the-candidate-affects@aff5c2b77526`,
/// `a-landing-reads-its-verdict-again-from-the-signed-runs@0abb63a3b98c`:
/// no job starts on a system whose one check the combination cannot change;
/// the run ends with nothing run, nothing of it is signed, and the work
/// lands once the check that it affects has passed.
#[test]
fn an_unaffected_check_lands_with_no_job() {
    let h = pooled(&APART);
    covered(&h);
    let before = h.w().launches().len();
    let two = submit(&h, "unit/a", &[("a/lib", Some("a2"))]);
    round(&h);
    let jobs = jobs_since(&h, before);
    assert_eq!(systems(&jobs), [MACOS], "one job, for a:test");
    ended_with_no_job(&holding(&h, two), "b:test");
    round(&h);
    assert_eq!(h.sub(two).state, State::Testing, "a:test has yet to pass");

    see_through(&h, two);
    assert_eq!(h.sub(two).state, State::Landed, "{:?}", h.sub(two));
    assert_eq!(jobs_since(&h, before).len(), 1, "no second job");
    assert!(signed_result(&h, two, "a:test"));
    assert!(!signed_result(&h, two, "b:test"), "nothing of it is signed");
    let combination = h.sub(two).tested.expect("tested").combination;
    assert!(
        h.w().read_pairs().iter().any(|(_, to)| *to == combination),
        "the landing's own reading was asked"
    );
    assert_eq!(unsigned_reads(&h), 0, "{:?}", h.events());
}

/// satisfies: `a-run-runs-the-checks-its-candidate-affects@e25bf2350d01`,
/// `every-required-check-has-a-verdict-before-the-branch-moves@f2b8c5b43bf7`:
/// a combination that affects a check on each system starts a job on each,
/// and lands only once both have passed.
#[test]
fn an_affected_check_never_lands_without_its_job() {
    for first in [MACOS, LINUX] {
        let h = pooled(&APART);
        covered(&h);
        let before = h.w().launches().len();
        let two = submit(
            &h,
            "unit/ab",
            &[("a/lib", Some("a2")), ("b/lib", Some("b2"))],
        );
        round(&h);
        let jobs = jobs_since(&h, before);
        assert_eq!(systems(&jobs), [LINUX, MACOS]);
        let (one, other): (Vec<&Launch>, Vec<&Launch>) = jobs
            .iter()
            .partition(|l| l.system.as_deref() == Some(first));
        forge_job(&h, &one[0].claim);
        for _ in 0..4 {
            round(&h);
        }
        assert_eq!(h.sub(two).state, State::Testing, "{first} alone passed");
        forge_job(&h, &other[0].claim);
        for _ in 0..4 {
            round(&h);
        }
        assert_eq!(h.sub(two).state, State::Landed, "{:?}", h.sub(two));
        assert_eq!(jobs_since(&h, before).len(), 2);
        assert!(signed_result(&h, two, "a:test") && signed_result(&h, two, "b:test"));
        assert_eq!(unsigned_reads(&h), 0, "{:?}", h.events());
    }
}

/// satisfies: `a-run-runs-the-checks-its-candidate-affects@e25bf2350d01`,
/// `a-verdict-is-the-gate-read-over-the-checks-the-candidate-affects@aff5c2b77526`:
/// where the reading fails, a job starts for each run with every check it
/// holds, and is given no revision to narrow them by, so each check runs
/// and the work lands on their signed results.
#[test]
fn a_reading_that_fails_runs_every_check() {
    for (required, on) in [(APART, vec![LINUX, MACOS]), (TOGETHER, vec![MACOS])] {
        let h = pooled(&required);
        covered(&h);
        h.w().reads_fail(Some("moon could not be equipped"));
        let before = h.w().launches().len();
        let two = submit(&h, "unit/a", &[("a/lib", Some("a2"))]);
        round(&h);
        assert_eq!(systems(&jobs_since(&h, before)), on);
        see_through(&h, two);
        assert_eq!(h.sub(two).state, State::Landed, "{:?}", h.sub(two));
        let requests = requests_of(&h, two);
        assert_eq!(requests.len(), on.len(), "one run each: {requests:?}");
        for r in &requests {
            assert_eq!(r.since, None, "narrowed by nothing: {r:?}");
        }
        assert!(signed_result(&h, two, "a:test") && signed_result(&h, two, "b:test"));
        assert_eq!(jobs_since(&h, before).len(), on.len(), "no follow-up");
    }
}

/// satisfies: `an-uncovered-revision-runs-every-required-check@77cc01a1885f`:
/// on a revision that no verdict covers, a job starts for each check,
/// whatever the combination changes, and nothing asks what it affects.
#[test]
fn an_uncovered_revision_runs_every_check() {
    let h = pooled(&APART);
    assert!(!h.doc().verified);
    let one = submit(&h, "unit/a", &[("a/lib", Some("a2"))]);
    round(&h);
    assert_eq!(systems(&jobs_since(&h, 0)), [LINUX, MACOS]);
    see_through(&h, one);
    assert_eq!(h.sub(one).state, State::Landed, "{:?}", h.sub(one));
    assert!(signed_result(&h, one, "a:test") && signed_result(&h, one, "b:test"));
    assert_eq!(h.w().read_pairs(), [], "nothing is asked");
}

/// A host that can write the state writes the run of `check` in the
/// combination of `id` ended passed, with nothing run and no signed result
/// behind it, in the words of a run that ended with no job.
fn write_passed(h: &Harness, id: u64, check: &str) {
    let state = h.sluice().seams().state;
    let mut line = sluice_core::line::Line::load(BRANCH, state.read(BRANCH).unwrap()).unwrap();
    let c = line
        .doc
        .candidates
        .iter_mut()
        .find(|c| c.submissions.last() == Some(&id))
        .expect("the combination");
    let r = c
        .runs
        .iter_mut()
        .find(|r| r.checks == [check])
        .expect("the check's run");
    r.state = RunState::Closed;
    r.closed = Some("2026-11-16T09:00:00Z".into());
    r.claim = None;
    r.place = None;
    r.ended = Some(Ended {
        at: "2026-11-16T09:00:00Z".into(),
        outcomes: [(check.to_string(), CheckOutcome::Passed)].into(),
        timed_out: false,
        why: Some("its combination changes nothing it reads, so nothing ran".into()),
        untaken: false,
    });
    let _g = state.lock(BRANCH).unwrap().unwrap();
    assert!(matches!(
        state.write(BRANCH, line.version, line.changes()).unwrap(),
        sluice_seams::Written::Written(_)
    ));
}

/// satisfies: `a-landing-reads-its-verdict-again-from-the-signed-runs@0abb63a3b98c`,
/// `a-pass-no-signed-result-bears-out-blames-its-entry-once-with-why@243197fb1de2`:
/// a run that the records alone say passed with nothing run, of a check
/// that the combination affects, lands nothing: the submission is blamed
/// once, with that check unsigned.
#[test]
fn a_pass_written_for_a_check_the_combination_affects_lands_nothing() {
    let h = pooled(&APART);
    covered(&h);
    let two = submit(
        &h,
        "unit/ab",
        &[("a/lib", Some("a2")), ("b/lib", Some("b2"))],
    );
    round(&h);
    let tip = h.tip();
    write_passed(&h, two, "b:test");
    run_jobs(&h, two);
    round(&h);
    blamed_for_unsigned(&h, two, "b:test", &tip);
}
