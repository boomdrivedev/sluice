# Tasks

Each command runs in the place's dev environment, and each `cargo`
command in the host's room, as CLAUDE.md's Running checks has it. A new
test names, in its comment, the claims that its scenario cites.

## 1. The tests of what may land, first

- [x] 1.1 `crates/sluice-conformance/tests/run_life/pool_reading.rs` is new, a module of the test program `run_life`, so it links no program of its own. Its helpers give a branch on its remote that trusts `box` and the pool's signer `forge`, a covered revision, a pool with a runner for `linux-x64` and `macos-arm64` that takes every run, and a pool's job that runs and signs (after `with_pool` and `forge_job` in `run_life.rs`, and `covered` in `unsigned_pass.rs`). It holds four tests of the specs' scenarios: `an_unaffected_check_lands_with_no_job`, `an_affected_check_never_lands_without_its_job`, `a_reading_that_fails_runs_every_check` and `an_uncovered_revision_runs_every_check`. `a_reading_that_fails_runs_every_check` puts both checks on one system as well, and asserts that the job's request gives no revision to narrow by. Before any other task, the first and third fail, on the needless job and on the narrowed request, and the second and fourth pass; verify by that outcome of `cargo test -p sluice-conformance --test run_life pool_reading`
- [x] 1.2 The same file gains the landing's tests, which write a run ended in the state as `forge_passed` in `unsigned_pass.rs` does: `a_pass_written_for_a_check_the_combination_affects_lands_nothing`, which passes before the change and after it; verify with `cargo test -p sluice-conformance --test run_life a_pass_written_for_a_check_the_combination_affects_lands_nothing`

## 2. One reading, by check

- [x] 2.1 `Sluice::unaffected` in `crates/sluice-core/src/step.rs` gives the required checks that a combination cannot change, and whether the reading named none at all (design, decision 1). It asks nothing on a revision that no verdict covers, or for a candidate formed on another; it rules out nothing on `Reads::Every`; and a reading that fails is an error for its caller to read. A new unit test covers each, for a check by name and for a tag; verify with `cargo test -p sluice-core --lib the_checks_a_combination_cannot_change_are_read_by_name_and_by_tag`
- [x] 2.2 A check that no task of the combination's tree gives is never among them, by name or by tag, and one whose only task is kept out of CI is, where the reading does not name that task; verify with `cargo test -p sluice-core --lib a_check_no_task_gives_is_never_unaffected`, a new test of run-claims' "A check that the combination takes away"

## 3. The landing reads each check

- [x] 3.1 `unsigned_checks` takes the reading of 2.1, asked at most once for a candidate, in place of `reads_nothing`, which goes. A check by name with no result by a signer that the gate trusts and its places admit passes only where it is unaffected; a signed fail and an unproven replay stay unsigned and ask nothing (design, decision 5). `a_landing_says_why_each_pass_is_not_signed` is extended with each case, and with the count of asks; verify with `cargo test -p sluice-core --lib a_landing_says_why_each_pass_is_not_signed`
- [x] 3.2 A tag is borne out only by named tasks that have a signed result. Where there are none, it passes only where it is unaffected or the reading named no required check. The same test gains run-signing's "A tag beside an unaffected check"; verify with `cargo test -p sluice-core --lib a_landing_says_why_each_pass_is_not_signed`
- [x] 3.3 The landings of work that the gate reads nothing of stand as they were, with their tests unchanged; verify with `cargo test -p sluice-conformance --test unsigned_pass`

## 4. No job for a check that the combination cannot change

- [x] 4.1 `launch_on_pools` asks the reading once for each combination, after the pool is chosen and before the claim. It ends a run whose every check is unaffected, with no claim and no place, each check passed, and design decision 2's `why`. A run given no check by name, and an asked run, are not read; verify with `cargo test -p sluice-conformance --test run_life an_unaffected_check_lands_with_no_job`
- [x] 4.2 A run that follows no other and holds both kinds is claimed with the affected checks alone, and the others are ended in a new run of the same system, opened and ended in the log. Nothing opens a run for them again; verify with `cargo test -p sluice-conformance --test run_life a_pools_job_holds_only_the_checks_its_combination_affects`, a new test
- [x] 4.3 A tag whose tasks the combination cannot change starts no job and lands beside one that it can; verify with `cargo test -p sluice-conformance --test run_life a_tag_its_combination_cannot_change_lands_with_no_job`, a new test
- [x] 4.4 A combination that affects each check, and one on a revision that no verdict covers, start every job, and the second asks no reading; verify with `cargo test -p sluice-conformance --test run_life -- an_affected_check_never_lands_without_its_job an_uncovered_revision_runs_every_check`
- [x] 4.5 On a reading that fails, the lead logs a warning, sets the candidate's `every_check` and claims the run whole, and `start_run` gives no `since` for a candidate with `every_check`. The comment of `every_check` in `crates/sluice-core/src/records.rs` names both causes (design, decision 4); verify with `cargo test -p sluice-conformance --test run_life a_reading_that_fails_runs_every_check`
- [x] 4.6 A combination whose run ended with no job, and whose landing's reading fails, lands nothing and is blamed once, naming the check unsigned; verify with `cargo test -p sluice-conformance --test run_life a_landing_whose_reading_fails_passes_no_unsigned_check`, a new test

## 5. Follow-ups and the job's report

- [x] 5.1 A follow-up bound for a pool is ended with no job where its combination affects none of its checks, and is claimed whole where it affects one; verify with `cargo test -p sluice-conformance --test run_life a_follow_up_its_combination_cannot_change_starts_no_job`, a new test of both
- [x] 5.2 A follow-up with `no_replay` is not read, and its job runs its check with no replay; verify with `cargo test -p sluice-conformance --test run_life a_follow_up_of_an_unproven_replay_keeps_its_job`, a new test
- [x] 5.3 A run job's report that passed, named no task and has nothing signed leaves its given check with no outcome, and a job of a follow-up holds it. `end_read` is not changed; verify with `cargo test -p sluice-conformance --test run_life a_run_jobs_report_never_passes_an_unsigned_check`, a new test

## 6. The site and the specs

- [x] 6.1 `site/src/content/docs/guides/pools.md` says, under "When a pool takes a run", that sluice first reads which tests the combination can change, starts no job where there is none and leaves the rest out of the job, and runs every test where that reading fails or the branch's revision has no result; verify with `vale site/src/content/docs/guides/pools.md`, clear of every warning, by hand, since no task reads a site page (`no-task-reads-markdown`)
- [x] 6.2 `site/src/content/docs/reference/state.md` says, where it describes `unsigned_pass`, that a test with no signed result passes where the landing reads that the combination cannot change it, by name or by tag, and, where it describes a run's `ended`, that `why` also says that nothing ran for that reason; verify with `vale site/src/content/docs/reference/state.md`, clear of every warning, by hand as 6.1 is
- [x] 6.3 Each spec delta names the tests as they were written, and the change validates as it would archive; verify with `moon run root:changes`
