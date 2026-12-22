# Tasks

Read the proposal, the design and the delta specs first. Each check below
runs from the place's root in its development shell, as CLAUDE.md's
"Running checks" has it. Each is one test by name, or the lint of the page
a task touches.

Tasks 1.1 and 1.2 are tasks 2.1 and 2.2 of the change
`sluice-records-the-signed-run-of-a-pull-requests-head`, built at the same
time. Keep their names, shape and tests as written here (design 1).

## 1. The report names the tasks that are never cached

- [x] 1.1 `query_tasks` reads `options.cache`, and `Plan`, `Meta` and `RunReport` carry `never_cached`, the targets and their dependencies with `cache: false`, left out of the JSON where empty and read as empty where absent (design 1); verify with `cargo test -p sluice --lib profiles::moon::tests::a_task_with_cache_off_is_named_never_cached`, a new test of moon-runner's "moon names the task"
- [x] 1.2 The command runner's report names its one check as never cached; verify with `cargo test -p sluice --lib profiles::checks::tests::a_command_runners_check_is_never_cached`, a new test

## 2. A result is weighed within its commit

- [x] 2.1 `verdict::read` takes the run's commit, given by `finish_run` and `read_replays`, and gathers for a task in `never_cached` only the results on it (design 2): a fail and a pass on two commits read apart under both values of `flaky`, on one commit they read as `flaky` says with the other result named, and a cached task reads as before; verify with `cargo test -p sluice-core --lib verdict::tests::a_never_cached_check_is_weighed_within_its_commit`, a new test
- [x] 2.2 A replay of such a task is proven by a pass on its own commit alone, and is otherwise unproven with the why of design 3, in its place among the others; verify with `cargo test -p sluice-core --lib verdict::tests::a_replay_of_a_never_cached_check_is_proven_on_its_commit_alone`, a new test
- [x] 2.3 On a branch whose records are on its remote, a run of such a task whose own result does not count reads missing where the only counted pass is on another commit; verify with `cargo test -p sluice-core --lib verdict::tests::a_never_cached_checks_counted_pass_on_another_commit_leaves_it_missing`, a new test
- [x] 2.4 A failed dependency that is never cached is weighed on the run's commit alone, so under `flaky = "pass"` a pass on another commit leaves its check failed by it; verify with `cargo test -p sluice-core --lib verdict::tests::a_never_cached_dependencys_pass_on_another_commit_is_not_weighed`, a new test
- [x] 2.5 `reference/configuration.md` says, under `flaky`, that the results of a test its runner never caches, moon's `cache: false` or a `[tests] command`, are weighed only on the commit they ran on, and why; verify with `vale site/src/content/docs/reference/configuration.md`, clear of every warning
- [x] 2.6 `reference/state.md` lists the new why among those of `unproven`, second (design 3); verify with `vale site/src/content/docs/reference/state.md`, clear of every warning

## 3. A landing keeps to the same rule

- [x] 3.1 `Ended` carries `never_cached`, written by `finish_run` from the report, left out where empty and read as empty where absent (design 4); verify with `cargo test -p sluice-core --lib records::tests::an_end_keeps_its_tests_never_cached_and_an_older_one_has_none`, a new test
- [x] 3.2 `unsigned_checks` takes for a task that an end of the run or of its follow-ups names a pass on the combination alone, for a replay and for a fail under `flaky = "pass"`, and reads a cached task as before; verify with `cargo test -p sluice-core --lib step::tests::a_landing_takes_no_never_cached_pass_of_another_commit`, a new test
- [x] 3.3 `reference/state.md` says what `never_cached` holds where it describes a run's `ended`; verify with `vale site/src/content/docs/reference/state.md`, clear of every warning

## 4. Through the queue and in a worktree

- [x] 4.1 `World::never_caches(task)` makes a task of the fakes one that is never kept in their cache nor answered from it, and the report names it, as it names the command of a world of one command (design 6); verify with `cargo test -p sluice-fakes --lib a_task_never_cached_runs_each_time_and_is_named`, a new test
- [x] 4.2 Under `flaky = "fail"`, a submission whose never cached check passes lands after another commit failed it under the same key, no failure names a flake, and the results hold both under that key; in a second world, the head that failed is submitted again unchanged, which gives the same commit in the fakes (design 6), and its pass reads flaky; verify with `cargo test -p sluice-conformance --test verdicts a_never_cached_check_that_failed_on_another_commit_is_not_flaky`, a new test
- [x] 4.3 Under `flaky = "pass"`, a submission whose never cached check fails is blamed for it, though another commit passed it under the same key; verify with `cargo test -p sluice-conformance --test verdicts a_never_cached_checks_pass_on_another_commit_saves_no_fail`, a new test
- [x] 4.4 A pull request's head, run and signed by a trusted signer, passed a never cached check, and the combination runs it once itself and lands; where the head failed it and the combination passes it, the submission lands under `flaky = "fail"`; verify with `cargo test -p sluice-conformance --test peers a_heads_result_of_a_never_cached_check_counts_for_the_head_alone`, a new test
- [x] 4.5 A worktree's replay of a never cached check is unproven where its only pass is on the worktree's earlier commit, and proven by one on its head; verify with `cargo test -p sluice-core --lib session::tests::a_worktrees_replay_of_a_never_cached_check_counts_on_its_head_alone`, a new test using `World::replays`
- [x] 4.6 `last_result.reused` is false for a recorded run whose passes are all of checks never cached, and as before where one is cached (design 5); verify with `cargo test -p sluice-core --lib session::tests::a_run_of_never_cached_checks_alone_is_not_reused`, a new test
- [x] 4.7 `reference/commands.md` says so at `reused`, and that a submission runs a test its runner never caches again; verify with `vale site/src/content/docs/reference/commands.md`, clear of every warning
