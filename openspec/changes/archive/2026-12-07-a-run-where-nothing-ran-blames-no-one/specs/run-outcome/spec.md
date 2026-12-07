## REMOVED Requirements

### Requirement: A run that could not be started counts toward the runs in a row

**Reason**: a run whose tests could not be started never began, and no
submission caused it. Counted toward the runs in a row, its third try
blamed the newest submission for a run where nothing ran
(`a-run-whose-gate-never-started-blames-no-one`).

**Migration**: "A run that could not be started counts toward nothing"
says what holds. A run that started and left a test not run counts as
before.

## ADDED Requirements

### Requirement: A run that could not be started counts toward nothing

A run whose tests could not be started never began. It SHALL count
toward no runs in a row, however many times it is tried. It SHALL blame
no submission, tell no session and post nothing on a pull request, and
its follow-up SHALL be open to any host
(`a-run-whose-gate-never-started-blames-no-one`).

#### Scenario: An equip that fails run after run

- **WHEN** `main`'s toolchain fails to enter in five runs in a row of a
  combination of two submissions, and then enters
- **THEN** neither submission is blamed or told, the combination counts
  no runs in a row, and once its toolchain enters both land
  (`an_equip_that_fails_run_after_run_blames_no_one_and_names_equip` in
  `crates/sluice-conformance/tests/could_not_start.rs`)

#### Scenario: Pull requests

- **WHEN** two pull requests into `main` are submitted and equipping
  their combination fails in six rounds
- **THEN** no comment, report or failed check is posted on either, both
  wait, and both land once equipping succeeds
  (`an_equip_that_fails_blames_no_one_and_posts_nothing` in
  `crates/sluice/tests/requests.rs`)

#### Scenario: Causes mixed

- **WHEN** a combination's first run could not start, its second left
  `a:test` exiting a `[tests] not_run` code, its third could not start,
  and its next two left `a:test` the same way
- **THEN** only the runs that left `a:test` not run count, and the last
  leaves the combination not passed, `a:test` named with the `not_run`
  reason
  (`starts_that_fail_count_toward_nothing_beside_checks_that_could_not_run`
  in `crates/sluice-conformance/tests/could_not_start.rs`)

### Requirement: A host whose runs could not start is the queue's fault

For each host whose runs of a branch could not start, the branch's
state SHALL keep the step that failed, `equip`, `runner` or `executor`,
its words, since when and how many runs, until that host starts a run
of the branch. sluice SHALL log it once as it begins and again when its
step changes, log its end, show it in `sluice status`, and warn the
operator as it begins (`a-run-whose-gate-never-started-blames-no-one`).

#### Scenario: Equipping fails

- **WHEN** `main`'s toolchain fails to enter run after run on a host
- **THEN** `branch.json`'s `start_failures` names the host, step `equip`
  and the toolchain's words, the log holds one `start-failed` line, and
  `sluice status main` says nobody is blamed and names the step
  (`an_equip_that_fails_run_after_run_blames_no_one_and_names_equip` in
  `crates/sluice-conformance/tests/could_not_start.rs`,
  `an_equip_that_fails_blames_no_one_and_posts_nothing` in
  `crates/sluice/tests/requests.rs`)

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
