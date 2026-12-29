//! What a combination affects, as the leading host reads it before a
//! pool's job starts for it, and again as it lands: no job starts for a
//! check that the combination cannot change, every check runs where the
//! reading rules none out, and no pass lands on what the records say of it
//! alone.

use sluice_conformance::{policy, Harness, Rig, BRANCH};
use sluice_core::policy::POLICY_PATH;
use sluice_core::records::{Candidate, CheckOutcome, Ended, Event, RunState, State, SystemRun};
use sluice_core::{JobRead, JobStart, SignedResult, Unsigned};
use sluice_seams::{Launch, NotRun, Outcome, RunReport, RunRequest, StartFailed};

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

/// settings-check's "Another branch's gate", where the work changes nothing
/// its checks read, so no job starts to make the settings check: the
/// leading host makes it in the job's place, and the work is refused all
/// the same. Where that host cannot start the runner nobody is blamed, and
/// the runs wait.
#[test]
fn work_that_no_job_starts_for_is_refused_for_its_settings() {
    let h = pooled(&APART);
    h.w().task("site:archive", "site/");
    let gated = h.file(&h.tip(), POLICY_PATH).expect("its policy")
        + "\n[branches.main]\nrequire = [\"site:archive\"]\n";
    h.elsewhere(&[(POLICY_PATH, Some(&gated))]);
    covered(&h);
    h.w()
        .drops_when("site:archive", |tree| tree.contains_key("site/gone"));
    let before = (h.w().launches().len(), h.tip());
    // Queued as a sluice that makes no settings check at a submit does.
    let gone = [("site/gone", Some("1"))];
    let head = h.work("unit/bad", "unit/bad", &gone);
    h.work("unit/bad", "unit/bad", &[("note", Some("1"))]);
    h.w().submits_unread(&head);
    let id = h.submit("unit/bad");
    h.work("unit/bad", "unit/bad", &gone);

    h.w().list_fails(Some("no moon on the PATH"));
    for _ in 0..3 {
        round(&h);
    }
    let sub = h.sub(id);
    assert!(!sub.state.is_out() && sub.failed.is_empty(), "{sub:?}");
    h.w().list_fails(None);
    for _ in 0..4 {
        round(&h);
    }
    let sub = h.sub(id);
    assert_eq!(sub.state, State::Failed, "{sub:?}");
    let refused: Vec<_> = sub.failed.iter().flat_map(|f| &f.settings).collect();
    assert_eq!(refused.len(), 1, "{sub:?}");
    assert_eq!(refused[0].gate.as_deref(), Some("main"));
    assert_eq!(refused[0].entry.as_deref(), Some("site:archive"));
    assert_eq!(h.w().launches().len(), before.0, "no job started for it");
    assert_eq!(h.tip(), before.1, "nothing lands");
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
        never_cached: Vec::new(),
        settings: Vec::new(),
        unproven: Vec::new(),
        quarantine_unread: None,
        files_pushed: None,
    });
    let _g = state.lock(BRANCH).unwrap().unwrap();
    h.w().rewrite(BRANCH, line.version, line.changes());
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

/// satisfies: `a-landing-reads-its-verdict-again-from-the-signed-runs@0abb63a3b98c`,
/// `a-pass-no-signed-result-bears-out-blames-its-entry-once-with-why@243197fb1de2`:
/// a run ended with no job rests on the landing's own reading. Where that
/// fails, nothing lands, and the submission is blamed once, with the check
/// unsigned.
#[test]
fn a_landing_whose_reading_fails_passes_no_unsigned_check() {
    let h = pooled(&APART);
    covered(&h);
    let two = submit(&h, "unit/a", &[("a/lib", Some("a2"))]);
    round(&h);
    let tip = h.tip();
    ended_with_no_job(&holding(&h, two), "b:test");
    h.w().reads_fail(Some("moon could not be equipped"));
    run_jobs(&h, two);
    round(&h);
    blamed_for_unsigned(&h, two, "b:test", &tip);
}

/// satisfies: `a-run-runs-the-checks-its-candidate-affects@e25bf2350d01`: of
/// two checks on one system, the pool's job holds the one that the
/// combination affects. The other ends passed in a run of its own of that
/// system, opened and ended in the log, and no run is opened for it again.
#[test]
fn a_pools_job_holds_only_the_checks_its_combination_affects() {
    let h = pooled(&TOGETHER);
    covered(&h);
    let before = h.w().launches().len();
    let two = submit(&h, "unit/a", &[("a/lib", Some("a2"))]);
    round(&h);
    let c = holding(&h, two);
    let held: Vec<&[String]> = c.runs.iter().map(|r| r.checks.as_slice()).collect();
    assert_eq!(held, [["a:test"], ["b:test"]]);
    assert_eq!(c.runs[0].state, RunState::Claimed);
    let own = ended_with_no_job(&c, "b:test");
    assert_eq!(own.follows, None);
    assert_eq!(own.system.as_deref(), Some(MACOS));

    see_through(&h, two);
    assert_eq!(h.sub(two).state, State::Landed, "{:?}", h.sub(two));
    assert_eq!(jobs_since(&h, before).len(), 1, "no second job");
    let requests = requests_of(&h, two);
    assert_eq!(requests.len(), 1, "{requests:?}");
    assert_eq!(requests[0].required, ["a:test"]);
    let combination = &c.revision;
    let of = |event: &Event| match event {
        Event::Opened {
            combination: c,
            run,
            ..
        } if c == combination => Some(("opened", *run)),
        Event::Ended {
            combination: c,
            run,
            ..
        } if c == combination => Some(("ended", *run)),
        _ => None,
    };
    let mut life: Vec<(&str, usize)> = h.events().iter().filter_map(of).collect();
    life.sort_unstable();
    assert_eq!(
        life,
        [("ended", 0), ("ended", 1), ("opened", 0), ("opened", 1)],
        "each run opened once and ended once"
    );
    assert_eq!(unsigned_reads(&h), 0, "{:?}", h.events());
}

/// satisfies: `a-run-runs-the-checks-its-candidate-affects@e25bf2350d01`,
/// `a-verdict-is-the-gate-read-over-the-checks-the-candidate-affects@aff5c2b77526`:
/// a tag none of whose tasks the combination can change starts no job, and
/// lands beside one that it can, on their own systems and on one.
#[test]
fn a_tag_its_combination_cannot_change_lands_with_no_job() {
    for lint in [LINUX, MACOS] {
        let h = pooled(&[("#gate", MACOS), ("#lint", lint)]);
        h.w().tagged_task("d:lint", "d/", "lint");
        covered(&h);
        let before = h.w().launches().len();
        let two = submit(&h, "unit/a", &[("a/lib", Some("a2"))]);
        round(&h);
        assert_eq!(systems(&jobs_since(&h, before)), [MACOS]);
        ended_with_no_job(&holding(&h, two), "#lint");
        see_through(&h, two);
        assert_eq!(h.sub(two).state, State::Landed, "{:?}", h.sub(two));
        assert_eq!(jobs_since(&h, before).len(), 1, "one job, for #gate");
        assert!(signed_result(&h, two, "a:test"));
        assert!(!signed_result(&h, two, "d:lint"));
        assert_eq!(unsigned_reads(&h), 0, "{:?}", h.events());
    }
}

/// The run of `check` that a job holds for `id`, ended by its job's record
/// with `signed`, and nothing else, signed.
fn end_job(h: &Harness, id: u64, check: &str, signed: &[SignedResult]) {
    let run = waiting(h, id)
        .into_iter()
        .find(|r| r.checks.iter().any(|c| c == check))
        .unwrap_or_else(|| panic!("a job holds {check}: {:?}", holding(h, id)));
    assert!(lead(h)
        .end_claimed(
            BRANCH,
            &claim(&run),
            signed,
            &[],
            "its job signed nothing of it",
            Unsigned::Uncounted,
        )
        .unwrap());
}

/// On a branch a verdict covers, `#1`, which changes `b/lib`, landed ahead
/// of `#2`, which changes `a/lib`, with each job of `#2`'s combination,
/// formed on `#1`'s, still to end.
/// What `#2` changes since `#1` could not be read before that, so a job
/// started for each of its checks.
/// Returns `#2` and the jobs started by then.
fn work_ahead_landed(h: &Harness) -> (u64, usize) {
    covered(h);
    h.w().reads_only_from(Some(&h.tip()));
    let one = submit(h, "unit/b", &[("b/lib", Some("b2"))]);
    let two = submit(h, "unit/a", &[("a/lib", Some("a2"))]);
    round(h);
    h.w().reads_only_from(None);
    run_jobs(h, one);
    for _ in 0..3 {
        round(h);
    }
    assert_eq!(h.sub(one).state, State::Landed, "{:?}", h.sub(one));
    assert!(h.doc().verified);
    let c = holding(h, two);
    assert_eq!(c.submissions, [two], "#1 left it as it landed");
    assert_eq!(c.on, h.tip(), "its combination stands on what #1 landed");
    (two, h.w().launches().len())
}

/// satisfies: `a-run-runs-the-checks-its-candidate-affects@e25bf2350d01`: a
/// follow-up of checks that only work ahead changed, once that work has
/// landed, ends with no job. One that holds a check the combination still
/// affects is claimed whole, and its job runs every check it holds.
#[test]
fn a_follow_up_its_combination_cannot_change_starts_no_job() {
    let h = pooled(&APART);
    let (two, before) = work_ahead_landed(&h);
    end_job(&h, two, "b:test", &[]);
    round(&h);
    round(&h);
    let c = holding(&h, two);
    let follow = ended_with_no_job(&c, "b:test");
    assert!(follow.follows.is_some(), "{follow:?}");
    see_through(&h, two);
    assert_eq!(h.sub(two).state, State::Landed, "{:?}", h.sub(two));
    assert_eq!(jobs_since(&h, before).len(), 0, "no job for it");
    assert!(!signed_result(&h, two, "b:test"));
    assert_eq!(unsigned_reads(&h), 0, "{:?}", h.events());

    let h = pooled(&TOGETHER);
    let (two, before) = work_ahead_landed(&h);
    end_job(&h, two, "b:test", &[]);
    round(&h);
    round(&h);
    let held = waiting(&h, two);
    assert_eq!(held.len(), 1, "{held:?}");
    assert!(held[0].follows.is_some());
    assert_eq!(held[0].checks, ["a:test", "b:test"], "claimed whole");
    see_through(&h, two);
    assert_eq!(h.sub(two).state, State::Landed, "{:?}", h.sub(two));
    assert_eq!(jobs_since(&h, before).len(), 1);
    assert!(signed_result(&h, two, "a:test") && signed_result(&h, two, "b:test"));
}

/// `a:test` and `b:test` on macOS, and on Linux `docs:lint`, which reads
/// `docs/` alone, on a branch that a verdict covers. `batch` tests the
/// deepest combination first.
fn with_docs(batch: bool) -> Harness {
    let h = pooled(&[("a:test", MACOS), ("b:test", MACOS), ("docs:lint", LINUX)]);
    h.w().task("docs:lint", "docs/");
    if batch {
        let policy = h.file(&h.tip(), POLICY_PATH).expect("its policy");
        let batch = policy.replace("batch = false", "batch = true");
        assert_ne!(batch, policy);
        h.elsewhere(&[(POLICY_PATH, Some(&batch))]);
    }
    covered(&h);
    h
}

/// Each run of `id`'s combination that is open, by its checks.
fn open_runs(h: &Harness, id: u64) -> Vec<Vec<String>> {
    let runs = holding(h, id).runs.into_iter();
    runs.filter(|r| r.state == RunState::Open)
        .map(|r| r.checks)
        .collect()
}

/// satisfies: `a-run-runs-the-checks-its-candidate-affects@e25bf2350d01`,
/// `nothing-lands-untested-in-the-combination-it-lands-in@e21fee43160f`: of
/// two submissions in a row, the second a text file alone, a job starts for
/// the check that the text is read by, and none for the check that only the
/// first one changes. That run waits, passed by nothing, until the first one
/// has landed, and the second then lands with no other job.
#[test]
fn work_behind_another_starts_no_job_for_a_check_that_only_the_other_changes() {
    let h = with_docs(false);
    let before = h.w().launches().len();
    let one = submit(&h, "unit/a", &[("a/lib", Some("a2"))]);
    let two = submit(&h, "unit/docs", &[("docs/page", Some("words"))]);
    round(&h);
    assert_eq!(holding(&h, two).submissions, [one, two]);
    assert_eq!(systems(&jobs_since(&h, before)), [LINUX, MACOS]);
    assert_eq!(waiting(&h, one)[0].checks, ["a:test"]);
    assert_eq!(waiting(&h, two)[0].checks, ["docs:lint"]);

    run_jobs(&h, two);
    for _ in 0..4 {
        round(&h);
    }
    assert_eq!(open_runs(&h, two), [["a:test"]], "it waits");
    assert_eq!(h.sub(two).state, State::Testing, "nothing passed it");
    assert_eq!(jobs_since(&h, before).len(), 2);

    see_through(&h, one);
    see_through(&h, two);
    for id in [one, two] {
        assert_eq!(h.sub(id).state, State::Landed, "{:?}", h.sub(id));
    }
    assert_eq!(jobs_since(&h, before).len(), 2, "no third job");
    assert!(signed_result(&h, one, "a:test") && signed_result(&h, two, "docs:lint"));
    assert!(!signed_result(&h, two, "a:test"), "nothing of it is signed");
    assert_eq!(unsigned_reads(&h), 0, "{:?}", h.events());
}

/// satisfies: `a-run-runs-the-checks-its-candidate-affects@e25bf2350d01`,
/// `every-required-check-has-a-verdict-before-the-branch-moves@0db17da10d2f`:
/// where the submission ahead fails, or leaves the queue, the ones behind it
/// are read again against what then stands before them. Each check that the
/// third one changes runs in its new combination, and the second lands with
/// no job for the check that only the first one changed.
#[test]
fn work_behind_one_that_fails_is_read_again() {
    for leaves in [false, true] {
        let h = with_docs(false);
        h.w().fails_with("a:test", "a/lib", "broken");
        let one = submit(&h, "unit/a", &[("a/lib", Some("broken"))]);
        let two = submit(&h, "unit/docs", &[("docs/page", Some("words"))]);
        let more = [("a/more", Some("1")), ("docs/more", Some("1"))];
        let three = submit(&h, "unit/more", &more);
        round(&h);
        assert_eq!(open_runs(&h, two), [["a:test"]]);
        assert_eq!(waiting(&h, three).len(), 2, "it changes both itself");
        let before = h.w().launches().len();
        if leaves {
            let by = sluice_core::ops::Requester::Operator;
            h.sluice().withdraw(one, &by).unwrap().unwrap();
        }
        see_through(&h, one);
        assert_ne!(h.sub(one).state, State::Landed);
        see_through(&h, two);
        see_through(&h, three);
        for id in [two, three] {
            assert_eq!(h.sub(id).state, State::Landed, "{:?}", h.sub(id));
        }
        assert_eq!(
            systems(&jobs_since(&h, before)),
            [LINUX, LINUX, MACOS],
            "no a:test of the second"
        );
        assert!(signed_result(&h, two, "docs:lint") && !signed_result(&h, two, "a:test"));
        assert!(signed_result(&h, three, "docs:lint") && signed_result(&h, three, "a:test"));
        assert_eq!(unsigned_reads(&h), 0, "{:?}", h.events());
    }
}

/// satisfies: `a-run-runs-the-checks-its-candidate-affects@e25bf2350d01`: a
/// job starts at once for work behind another where what it changes since the
/// other cannot be read.
#[test]
fn work_behind_another_that_cannot_be_read_starts_its_jobs() {
    let h = with_docs(false);
    h.w().reads_only_from(Some(&h.tip()));
    let one = submit(&h, "unit/a", &[("a/lib", Some("a2"))]);
    let two = submit(&h, "unit/docs", &[("docs/page", Some("words"))]);
    round(&h);
    h.w().reads_only_from(None);
    let mut held: Vec<_> = waiting(&h, two).into_iter().map(|r| r.checks).collect();
    held.sort_unstable();
    assert_eq!(held, [["a:test"], ["docs:lint"]]);
    run_jobs(&h, two);
    see_through(&h, one);
    see_through(&h, two);
    assert_eq!(h.sub(two).state, State::Landed, "{:?}", h.sub(two));
    assert!(signed_result(&h, two, "a:test"));
}

/// satisfies: `deepest-first-blames-only-after-the-skipped-candidates-have-verdicts@74b9f341039e`:
/// where the deepest combination is tested first, nothing tests the one ahead
/// of it, so a job starts for each check that the two change, and both land.
#[test]
fn the_deepest_combination_runs_what_the_one_ahead_of_it_changes() {
    let h = with_docs(true);
    let before = h.w().launches().len();
    let one = submit(&h, "unit/a", &[("a/lib", Some("a2"))]);
    let two = submit(&h, "unit/docs", &[("docs/page", Some("words"))]);
    round(&h);
    assert_eq!(systems(&jobs_since(&h, before)), [LINUX, MACOS]);
    assert_eq!(waiting(&h, two).len(), 2, "both are of the deepest");
    see_through(&h, two);
    for id in [one, two] {
        assert_eq!(h.sub(id).state, State::Landed, "{:?}", h.sub(id));
    }
    assert!(signed_result(&h, two, "a:test") && signed_result(&h, two, "docs:lint"));
}

/// satisfies: `a-run-whose-gate-never-started-blames-no-one@37faf01a03a0`,
/// `a-run-runs-the-checks-its-candidate-affects@e25bf2350d01`: a pool that
/// waits after a start that failed is passed over before anything reads what
/// the combination changes. Once the wait is over, the run whose checks it
/// cannot change ends with no job, which ends no fault of the pool and
/// begins none.
#[test]
fn a_run_that_ends_with_no_job_leaves_the_pools_fault() {
    let h = pooled(&APART);
    let (two, before) = work_ahead_landed(&h);
    let failed = StartFailed {
        step: StartFailed::EQUIP.into(),
        words: "proto install: could not be run".into(),
    };
    let run = waiting(&h, two)
        .into_iter()
        .find(|r| r.checks == ["b:test"])
        .expect("a job holds b:test");
    let read = JobRead {
        start: JobStart::Failed(&failed),
        signature: None,
        ..JobRead::default()
    };
    let uncounted = Unsigned::Uncounted;
    assert!(lead(&h)
        .end_read(
            BRANCH,
            &claim(&run),
            &[],
            &[],
            "no outcome",
            uncounted,
            read
        )
        .unwrap());
    let begun = h.doc().start_failures;
    assert_eq!(begun.len(), 1, "{begun:?}");
    assert_eq!(
        (begun[0].host.as_str(), begun[0].system.as_deref()),
        ("pool/forge", Some(LINUX))
    );

    let asked = h.w().read_pairs().len();
    for _ in 0..2 {
        round(&h);
        let c = holding(&h, two);
        let follow = c.runs.last().expect("its follow-up");
        assert_eq!(follow.checks, ["b:test"]);
        assert_eq!(follow.state, RunState::Open, "the pool waits: {follow:?}");
    }
    assert_eq!(h.w().read_pairs().len(), asked, "nothing is read for it");

    h.pass_waits();
    round(&h);
    ended_with_no_job(&holding(&h, two), "b:test");
    assert!(
        h.w().read_pairs().len() > asked,
        "read once the pool is chosen"
    );
    assert_eq!(h.doc().start_failures, begun, "no start, and no failure");
    see_through(&h, two);
    assert_eq!(h.sub(two).state, State::Landed, "{:?}", h.sub(two));
    assert_eq!(jobs_since(&h, before).len(), 0, "no job for it");
    assert_eq!(h.doc().start_failures, begun, "it stands past the landing");
    assert!(
        !h.events()
            .iter()
            .any(|e| matches!(e, Event::StartedAgain { .. })),
        "{:?}",
        h.events()
    );
}

/// satisfies: `a-replay-counts-only-through-a-trusted-pass-for-its-key`: a
/// follow-up that holds a check for a replay nothing proved keeps its job,
/// though its combination no longer changes the check, and that job runs it
/// with no replay.
#[test]
fn a_follow_up_of_an_unproven_replay_keeps_its_job() {
    let h = pooled(&APART);
    let (two, before) = work_ahead_landed(&h);
    let replayed = SignedResult {
        check: "b:test".into(),
        outcome: Outcome::Pass,
        replayed: true,
    };
    end_job(&h, two, "b:test", &[replayed]);
    round(&h);
    round(&h);
    let jobs = jobs_since(&h, before);
    assert_eq!(systems(&jobs), [LINUX], "a job for the follow-up");
    see_through(&h, two);
    assert_eq!(h.sub(two).state, State::Landed, "{:?}", h.sub(two));
    let again = requests_of(&h, two)
        .into_iter()
        .rfind(|r| r.required == ["b:test"])
        .expect("b:test run");
    assert!(!again.replay, "{again:?}");
    assert!(signed_result(&h, two, "b:test"));
}

/// satisfies: `a-run-whose-executor-stopped-has-no-outcome@3f5937285e61`,
/// `a-run-counts-only-through-a-signer-the-gate-trusts@0c24660ec0e1`: a run
/// job's report that passed, names no task and has nothing signed says
/// nothing of the check that the run was given: it has no outcome, a job of
/// a follow-up holds it, and nothing lands before it passes signed.
#[test]
fn a_run_jobs_report_never_passes_an_unsigned_check() {
    let h = pooled(&[("a:test", MACOS)]);
    covered(&h);
    let tip = h.tip();
    let before = h.w().launches().len();
    let two = submit(&h, "unit/a", &[("a/lib", Some("a2"))]);
    round(&h);
    let report = RunReport {
        detail: None,
        kept_out: Vec::new(),
        tasks: Vec::new(),
        executor: sluice_seams::Enforced {
            kind: "open".into(),
            confined: false,
            processors: None,
            memory: None,
            network: None,
            docker: false,
            grant: None,
        },
        missing: Vec::new(),
        not_run: Vec::new(),
        dependencies: Vec::new(),
        failed_by: Vec::new(),
        timed_out: false,
        never_cached: Vec::new(),
        refusals_unread: None,
        refused: None,
    };
    let why = "its run named no check";
    let job = claim(&waiting(&h, two)[0]);
    let read = JobRead {
        report: Some(&report),
        at: None,
        start: JobStart::Started,
        signature: None,
        files_pushed: None,
    };
    assert!(lead(&h)
        .end_read(BRANCH, &job, &[], &[], why, Unsigned::PlannedNone, read)
        .unwrap());
    let c = holding(&h, two);
    let ended = c.runs[0].ended.as_ref().expect("ended");
    assert_eq!(
        ended.outcomes.get("a:test"),
        Some(&CheckOutcome::None { why: why.into() })
    );

    for _ in 0..4 {
        round(&h);
    }
    let held = waiting(&h, two);
    assert_eq!(held.len(), 1, "a job of a follow-up holds it: {held:?}");
    assert_eq!(held[0].follows, Some(0));
    assert_eq!(held[0].checks, ["a:test"]);
    assert_eq!(jobs_since(&h, before).len(), 2);
    assert_eq!(h.tip(), tip, "nothing lands");

    see_through(&h, two);
    assert_eq!(h.sub(two).state, State::Landed, "{:?}", h.sub(two));
    assert!(signed_result(&h, two, "a:test"));
}

/// satisfies: `a-check-the-run-did-not-judge-has-no-outcome`: a pool's job
/// that signed one check of a tag, and whose report says that another did
/// not finish, passes no combination. Its follow-up holds that check, and a
/// check that is no task of the tag is held by none.
#[test]
fn a_tag_with_a_check_that_its_job_never_finished_lands_nothing() {
    let report = |timed_out: bool| -> RunReport {
        serde_json::from_value(serde_json::json!({
            "tasks": [], "missing": ["a:test", "d:lint"], "not_run": [],
            "dependencies": [], "failed_by": [], "timed_out": timed_out,
            "detail": null, "kept_out": [], "refusals_unread": null,
            "executor": {
                "kind": "open", "confined": false, "processors": null, "memory": null,
                "network": null, "docker": false, "grant": null,
            },
        }))
        .unwrap()
    };
    for (timed_out, held) in [(false, vec!["a:test"]), (true, vec!["#gate", "a:test"])] {
        let h = pooled(&[("#gate", MACOS)]);
        h.w().tagged_task("d:lint", "d/", "lint");
        covered(&h);
        let tip = h.tip();
        let two = submit(&h, "unit/a", &[("a/lib", Some("a2"))]);
        round(&h);
        let report = report(timed_out);
        let read = JobRead {
            report: Some(&report),
            at: None,
            start: JobStart::Started,
            signature: None,
            files_pushed: None,
        };
        let signed = [SignedResult {
            check: "b:test".into(),
            outcome: Outcome::Pass,
            replayed: false,
        }];
        let job = claim(&waiting(&h, two)[0]);
        let why = "its job signed nothing of it";
        assert!(lead(&h)
            .end_read(BRANCH, &job, &signed, &[], why, Unsigned::Uncounted, read)
            .unwrap());
        for _ in 0..2 {
            round(&h);
        }
        assert_eq!(h.tip(), tip, "nothing lands");
        let follow = waiting(&h, two);
        assert_eq!(follow.len(), 1, "{follow:?}");
        assert_eq!(follow[0].follows, Some(0));
        assert_eq!(follow[0].checks, held);
    }
}

/// satisfies: `a-check-the-run-did-not-judge-has-no-outcome`: a pool's job
/// that signed a check of one tag and handed over no report says nothing of
/// the other tag that it was given: nothing lands, nobody is blamed, and a
/// follow-up holds that tag. The third such end in a row tells the submitter.
#[test]
fn a_tag_that_no_report_tells_of_has_no_outcome() {
    let h = pooled(&[("#gate", MACOS), ("#e2e", MACOS)]);
    h.w().tagged_task("a:e2e", "a/", "e2e");
    covered(&h);
    let tip = h.tip();
    let two = submit(&h, "unit/a", &[("a/lib", Some("a2"))]);
    round(&h);
    let signed = [SignedResult {
        check: "a:test".into(),
        outcome: Outcome::Pass,
        replayed: false,
    }];
    end_job(&h, two, "#e2e", &signed);
    for _ in 0..2 {
        round(&h);
    }
    assert_eq!(h.tip(), tip, "nothing lands");
    assert_eq!(blames(&h, two), 0, "{:?}", h.events());
    let follow = waiting(&h, two);
    assert_eq!(follow.len(), 1, "{follow:?}");
    assert!(follow[0].checks.contains(&"#e2e".to_string()), "{follow:?}");
    // A job that never hands over its report is tried three times, not for
    // ever.
    for _ in 0..2 {
        end_job(&h, two, "#e2e", &signed);
        for _ in 0..2 {
            round(&h);
        }
    }
    assert_eq!(h.tip(), tip, "nothing lands");
    let sub = h.sub(two);
    assert_eq!(sub.state, State::Failed, "{sub:?}");
    let of = |f: &sluice_core::records::FailedTask| f.task == "#e2e" && f.not_run.is_some();
    assert!(sub.failed.iter().any(of), "{:?}", sub.failed);
    assert!(waiting(&h, two).is_empty());
}

/// Ends the job that holds `id`'s one waiting run by a report that says
/// `a:test` has no result, with `left` of what its sign job left out.
fn end_without_result(h: &Harness, id: u64, left: &[NotRun]) {
    let report: RunReport = serde_json::from_value(serde_json::json!({
        "tasks": [], "missing": ["a:test"], "not_run": [], "dependencies": [],
        "failed_by": [], "timed_out": false, "detail": null, "kept_out": [],
        "refusals_unread": null,
        "executor": {
            "kind": "open", "confined": false, "processors": null, "memory": null,
            "network": null, "docker": false, "grant": null,
        },
    }))
    .unwrap();
    let read = JobRead {
        report: Some(&report),
        at: None,
        start: JobStart::Started,
        signature: None,
        files_pushed: None,
    };
    let job = claim(&waiting(h, id)[0]);
    let why = "its job signed nothing of it";
    assert!(lead(h)
        .end_read(BRANCH, &job, &[], left, why, Unsigned::Uncounted, read)
        .unwrap());
}

/// satisfies:
/// `a-candidate-with-no-outcome-in-runs-in-a-row-reads-not-passed@639a26718cf8`:
/// a check that each job of a pool leaves with no result is sent to it three
/// times and no more, and its submission is then sent back.
#[test]
fn a_check_that_three_jobs_leave_with_no_result_starts_no_fourth() {
    let h = pooled(&[("a:test", MACOS)]);
    covered(&h);
    let (tip, before) = (h.tip(), h.w().launches().len());
    let two = submit(&h, "unit/a", &[("a/lib", Some("a2"))]);
    for jobs in 1..=3 {
        round(&h);
        round(&h);
        assert_eq!(jobs_since(&h, before).len(), jobs);
        end_without_result(&h, two, &[]);
    }
    for _ in 0..4 {
        round(&h);
    }
    assert_eq!(jobs_since(&h, before).len(), 3, "no fourth job");
    assert_eq!(h.sub(two).state, State::Failed, "{:?}", h.sub(two));
    assert_eq!(h.tip(), tip, "nothing lands");
}

/// satisfies: `a-key-the-tree-does-not-bear-out-holds-the-branch@d74300f9b9c3`:
/// where a pool's sign job says that the key of a check names a file that the
/// combination does not hold, the branch waits and names the file, the
/// submission is not blamed, and no other job starts for it.
#[test]
fn a_file_that_a_pools_job_finds_missing_holds_the_branch() {
    let h = pooled(&[("a:test", MACOS)]);
    covered(&h);
    let (tip, before) = (h.tip(), h.w().launches().len());
    let two = submit(&h, "unit/a", &[("a/lib", Some("a2"))]);
    round(&h);
    let left = NotRun {
        task: "a:test".into(),
        reason: "its key names a/gen.txt, which the tree does not hold".into(),
        key: Some("9f86d081".into()),
        file: Some("a/gen.txt".into()),
    };
    end_without_result(&h, two, &[left]);
    for _ in 0..4 {
        round(&h);
    }
    let hold = h.doc().key_held.expect("the branch holds");
    assert_eq!(
        (hold.check.as_str(), hold.file.as_str()),
        ("a:test", "a/gen.txt")
    );
    assert_eq!(hold.ids, [two]);
    assert!(!h.sub(two).state.is_out(), "{:?}", h.sub(two));
    assert_eq!(jobs_since(&h, before).len(), 1, "one job alone");
    assert_eq!(h.tip(), tip, "nothing lands");
}
