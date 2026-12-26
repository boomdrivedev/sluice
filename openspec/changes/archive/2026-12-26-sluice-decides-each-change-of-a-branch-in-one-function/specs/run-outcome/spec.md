## MODIFIED Requirements

### Requirement: A test that could not run records no result

When a test's program could not be started, when it exits with a code
that the branch's `[tests] not_run` lists, or when it did not pass in a
run after which the host finds that the container engine the branch's
policy asks for no longer answers (114; the `host-requirements` spec),
sluice SHALL record no result for it under its key. It SHALL list the
test as not run, with the reason, and read every other test of the run
as before.

#### Scenario: An exit the policy names

- **WHEN** `[tests] not_run = [77]` and a test exits 77
- **THEN** no result is recorded for the test, and the run lists it as
  not run with "exited 77"

#### Scenario: Any other exit

- **WHEN** `[tests] not_run = [77]` and a test exits 1
- **THEN** the test's result is a fail under its key, as before

#### Scenario: A program that cannot start

- **WHEN** a run's program cannot be started on the host
- **THEN** every test of the run is listed as not run with the error,
  and none has a result

#### Scenario: An engine gone after the run

- **WHEN** `main`'s policy says `docker = true`, a test passes and
  another fails, and the container engine no longer answers when the
  host looks after the run
- **THEN** the pass is recorded, and nothing for the failed test, and
  the run lists it as not run, saying the container engine no longer
  answers; when the host looks, and where, is the `host-requirements`
  spec's

### Requirement: The operator may set aside a recorded result

`sluice set-aside <task> --at <time> --reason <text>` SHALL find exactly
one recorded result by its test and time, or say which ones match, and
SHALL record the set-aside, with the reason and who set it aside, beside
the results. The result's own line SHALL stay. From then on no branch
SHALL read the result, so a key holding a fail that was set aside and a
pass reads passed.

#### Scenario: A fail a stalled host produced

- **WHEN** `cli:tools`'s key holds a fail and a later pass, and the
  operator sets the fail aside with a reason
- **THEN** the key reads passed, and the fail is still recorded

#### Scenario: Two results match

- **WHEN** two results of `cli:tools` were recorded at the time given
- **THEN** nothing is set aside, and both are listed with their hashes

### Requirement: A test the time limit ended has no result

When a branch's time limit ends a running run, its limit counted from
the run's own `running` (run-life), sluice SHALL keep the result of
every test whose end the task runner recorded before the limit, and
SHALL record no result under the key of a test whose end it did not,
whatever the runner reported of that test (time-limit-1 66). It SHALL
name each such test as left without a result, keep its log, and read the
submission as timed out. A run that never ran is never timed out (87;
run-life).

#### Scenario: A test running when the limit came

- **WHEN** a combination's run passes `a:test` and is ended by the time
  limit while `b:test` runs
- **THEN** a pass for `a:test` is recorded, and nothing for `b:test`,
  and the submission is blamed as timed out with `b:test` named and its
  log kept

#### Scenario: A test that caught the signal and exited

- **WHEN** moon reports a test failed with the exit it took on the
  signal, and its run record is from after the limit
- **THEN** the test has no result and is named as the limit ended it

#### Scenario: A test that failed before the limit

- **WHEN** a test fails and its run record is from before the limit, in
  a run the limit then ended
- **THEN** its fail is recorded under its key, as before

#### Scenario: The same head once the host keeps up

- **WHEN** the same head is submitted again after the limit ended its
  run, and `b:test` passes
- **THEN** the submission lands, and no test reads as flaky

#### Scenario: A run that waited before it ran

- **WHEN** a run waited for room longer than the branch's time limit and
  then ran within it
- **THEN** it is not timed out
  (`a_run_that_waited_for_room_has_its_whole_limit` in
  `crates/sluice-conformance/tests/conformance/run_life.rs`)

### Requirement: A run whose tests could not be started is recorded with why

When a host has claimed a combination's run and cannot start its tests,
sluice SHALL list every test of the run as not run with the error's
words, record nothing under any test's key, release the checkout it
made, blame no submission, and write the run's record in the branch's
state saying why. The run SHALL be open again for any host (16, 114).

#### Scenario: The toolchain fails to enter

- **WHEN** `main`'s `[tests] toolchain` exits 1 in a combination's
  checkout, printing `error: flake.lock is not up to date`
- **THEN** the branch's log records the run with no result, each of its
  tests not run with the toolchain's exit and those words, the checkout
  is released, and no result is recorded

#### Scenario: The checkout cannot be made

- **WHEN** the checkout of a claimed run cannot be made
- **THEN** the run is recorded with no result and the error's words, it
  is open again with no host holding it, nobody is blamed, and it counts
  toward no runs in a row (60; record 0118)
  (`a_run_whose_checkout_cannot_be_made_is_recorded_with_why`,
  `a_claimed_run_whose_combination_the_remote_no_longer_holds_never_began`
  in `crates/sluice-conformance/tests/conformance/could_not_start.rs`)

#### Scenario: The executor turns the run down at its start

- **WHEN** a host claimed a run and its executor refuses, at the start,
  a limit the branch's policy states
- **THEN** the run is recorded with no result, each test not run with
  the executor's words

#### Scenario: Another host takes the run

- **WHEN** a host that signs `main`'s runs could not start a run's
  tests, and another host that signs them serves `main`
- **THEN** the run is open with no host holding it, and the other host
  may claim it at its next round

#### Scenario: The host's last run is taken

- **WHEN** a claimed run is not started because the host's bound on runs
  is full
- **THEN** the run is open again as today, with no record of a run with
  no result, and it counts toward nothing

### Requirement: The run keeps why it had no outcome

The combination's run in the branch's records SHALL keep the host whose
run had no outcome and each test it left not run with why, from that run
until the run's next result.

#### Scenario: A pass with no proof

- **WHEN** a run of a combination on a branch with signers and a remote
  keeps no proof of its passes
- **THEN** the combination's run names the host and each test with why,
  until its next run has a result
  (`a_pass_nothing_proves_has_no_outcome_and_runs_again` in
  `crates/sluice-conformance/tests/conformance/unkept_proof.rs`)

### Requirement: A test that did not pass in a run the sandbox refused something records no result

After a run in which a test did not pass and its time limit did not end,
sluice SHALL read what the sandbox refused the run. Where it refused
anything, each test that failed, was failed by a task it depends on, or
was left without a result SHALL be not run, naming what was refused,
with nothing recorded under its key and nobody blamed. A pass SHALL
stand (114, 139, 149).

#### Scenario: A refused run

- **WHEN** a run of `main`'s combination has `a:test`, which fails, and
  `b:test`, which passes, and the sandbox reports refusing the run
  `network-outbound /private/var/run/mDNSResponder`
- **THEN** `b:test`'s pass is recorded under its key, `a:test` is listed
  as not run, saying sluice's sandbox refused the run a name lookup, no
  result is recorded for it, no submission is blamed, and the
  combination is tested again

#### Scenario: No refusal

- **WHEN** a test fails in a run the sandbox reports refusing nothing
- **THEN** the fail is recorded under its key and blamed, as before, as
  the next run of the combination in the scenario above is

#### Scenario: A test failed by a task the run was refused

- **WHEN** a required test is skipped for a task it depends on that
  failed, in a run the sandbox reports refusing something
- **THEN** neither the test nor the task has a result, and nothing is
  recorded under the task's key

#### Scenario: A refusal in every run

- **WHEN** the sandbox refuses every run of a combination something, and
  a test fails in each
- **THEN** after as many runs in a row as the deployment states, the
  combination is not passed and its session is told the test could not
  run, naming what the sandbox refused
  (`a_refusal_in_every_run_reads_not_passed_at_the_bound_naming_it`)

### Requirement: A host whose runs could not start is the queue's fault

For each host whose runs of a branch could not start, the branch's state
SHALL keep the step that failed, `equip`, `runner` or `executor`, its
words, since when and how many runs, for each system, until that host
starts a run of the branch. sluice SHALL log it once as it begins and
again when its step changes, log its end, show it in `sluice status`,
and warn the operator as it begins
(`a-run-whose-gate-never-started-blames-no-one`).

#### Scenario: Equipping fails

- **WHEN** `main`'s toolchain fails to enter run after run on a host
- **THEN** `start_failures` of `sluice status main --json` names the
  host, step `equip` and the toolchain's words, the log holds one
  `start-failed` line, and `sluice status main` says nobody is blamed
  and names the step
  (`an_equip_that_fails_run_after_run_blames_no_one_and_names_equip` in
  `crates/sluice-conformance/tests/conformance/could_not_start.rs`,
  `an_equip_that_fails_blames_no_one_and_posts_nothing` in
  `crates/sluice/tests/in_process/requests.rs`)

#### Scenario: The host starts a run again

- **WHEN** the host whose runs could not start starts a run of the
  branch
- **THEN** its entry leaves `start_failures`, and a `started-again` line
  gives the step, since when, how long and how many runs
  (`a_hosts_failure_ends_at_its_next_start` in
  `crates/sluice-core/src/start_failures.rs`)

#### Scenario: The step a start failed at

- **WHEN** a run's `moon setup` exits 1, and another run asks a memory
  limit of the open executor
- **THEN** the first start fails at `equip` and the second at
  `executor`, each in the words a start that failed says
  (`a_start_that_failed_names_its_step` in
  `crates/sluice/src/profiles/checks.rs`)

### Requirement: A result of a test its runner never caches counts for its commit alone

sluice SHALL weigh a result of a test that its runner never caches only
with results of that test's key on the same commit. A fail on one commit
and a pass on another SHALL NOT make either flaky. A pass and a fail on
one commit SHALL read as the branch's `flaky` says. A result of a test
that its runner caches SHALL be weighed across commits, as before
(`a-never-cached-tasks-result-counts-for-the-revision-it-ran-on@5ef2c0fd8f59`).

#### Scenario: A message reworded as the check asks

- **WHEN** `a:live`, which is never cached, failed on the combination of
  `#1`, `#2` gives it the same key on another commit, where it passes,
  and the branch has `flaky = "fail"`
- **THEN** `#2` lands, no test reads as flaky, and both results are
  recorded under the runner's one key
  (`a_never_cached_check_that_failed_on_another_commit_is_not_flaky` in
  `crates/sluice-conformance/tests/conformance/verdicts.rs`)

#### Scenario: An earlier pass saves no fail

- **WHEN** `a:live` passed on another commit under the same key, fails
  on this combination, and the branch has `flaky = "pass"`
- **THEN** the submission is blamed for `a:live`
  (`a_never_cached_checks_pass_on_another_commit_saves_no_fail` in
  `crates/sluice-conformance/tests/conformance/verdicts.rs`)

#### Scenario: An earlier pass on another branch

- **WHEN** `a:live` passed for a bolt's combination, fails under the
  same key for `main`'s, and `main` has `flaky = "pass"`
- **THEN** `main`'s submission fails, and where the same commit then
  passes it, the two read as `main`'s `flaky` says
  (`a_never_cached_checks_pass_on_another_branch_saves_no_fail` in
  `crates/sluice-conformance/tests/conformance/verdicts.rs`)

#### Scenario: Both on one commit

- **WHEN** `a:live` failed and passed on one commit
- **THEN** it reads failed as flaky under `flaky = "fail"`, naming the
  other result, and passed under `flaky = "pass"`
  (`a_never_cached_check_is_weighed_within_its_commit` in
  `crates/sluice-core/src/verdict.rs`)

#### Scenario: A cached test

- **WHEN** `a:test`, which its runner caches, failed on one commit and
  passes on another under the same key
- **THEN** it reads as the branch's `flaky` says
  (`a_never_cached_check_is_weighed_within_its_commit` and
  `s7_a_flaky_key_reads_as_the_bolt_policy_says`)
