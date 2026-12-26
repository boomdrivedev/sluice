## MODIFIED Requirements

### Requirement: An engine gone after a run leaves its failed tests without a result

After a run of a branch whose policy says `docker = true` in which a
test did not pass, the host SHALL look at the engine again. Where it no
longer answers, each test that did not pass SHALL have no result,
nothing recorded under its key and nobody blamed, with the reason, and
the combination SHALL be tested again. A test failed by a task it
depends on did not pass, and the task SHALL have no result either (149).
A test that passed SHALL keep its result (114, 139).

#### Scenario: The engine stopped during the run

- **WHEN** a run has one test that passes and one that stops the engine
  and fails
- **THEN** the passing test's result is recorded under its key, the
  failing test is listed as not run, saying the container engine no
  longer answers, with no result, and no submission is blamed

#### Scenario: A test failed by a task it depends on

- **WHEN** a run fails `api:integration`, moon skips `root:integration`,
  which depends on it, and the container engine no longer answers when
  the host looks after the run
- **THEN** no result is recorded for `api:integration`,
  `root:integration` is listed as not run, saying the container engine
  no longer answers, and no submission is blamed
  (`an_engine_gone_leaves_a_check_failed_by_a_dependency_unjudged` in
  `crates/sluice-conformance/tests/conformance/engine.rs`)

#### Scenario: The engine still answers

- **WHEN** a test fails and the engine still answers after the run
- **THEN** the fail is recorded under its key and blamed as before

#### Scenario: Every test passed

- **WHEN** every test of the run passed and the engine stopped
  afterwards
- **THEN** every result is recorded under its key, and the engine is not
  looked at

#### Scenario: The time limit ended the run

- **WHEN** the time limit ended a run of `docker = true`
- **THEN** the run is read as the time limit says, and the engine is not
  looked at

### Requirement: A switch of the host's system during a run leaves its failed tests without a result

On a host whose system Nix manages, the executor SHALL note the system
the host runs as a run begins. After a run in which a test did not pass
and its time limit did not end, it SHALL read the system again. Where it
changed, each test that did not pass SHALL have no result, nothing
recorded under its key and nobody blamed, with the reason, and a test
that passed SHALL keep its result, whatever the policy asks of the host
(84, 114, 139; record 0097).

#### Scenario: The system was switched during the run

- **WHEN** a run of `main`'s combination has `a:test`, which fails, and
  `b:test`, which passes, and the system the host runs moved from
  `/nix/store/aaa-darwin-system` to `/nix/store/bbb-darwin-system`
  between the run's start and its end
- **THEN** `b:test`'s result is recorded under its key, `a:test` is
  listed as not run, saying the host's system was switched during the
  run, from `/nix/store/aaa-darwin-system` to
  `/nix/store/bbb-darwin-system`, no result is recorded for `a:test`,
  and no submission is blamed
  (`a_check_failed_after_the_hosts_system_was_switched_has_no_outcome_and_a_pass_stands`
  in `crates/sluice-conformance/tests/conformance/could_not_run.rs`)

#### Scenario: The system stood

- **WHEN** a test fails and the host runs the system it ran as the run
  began
- **THEN** the fail is recorded under its key and blamed as before, as
  the next run of the combination in the scenario above is

#### Scenario: Every test passed

- **WHEN** every test of a run passed and the host's system was switched
  during it
- **THEN** every result is recorded under its key, and the system is not
  read after the run
  (`a_run_whose_checks_all_passed_never_reads_the_system`)

#### Scenario: The time limit ended the run

- **WHEN** the time limit ended a run during which the host's system was
  switched
- **THEN** the run is read as the time limit says, and the system is not
  read after the run
  (`a_run_its_time_limit_ended_never_reads_the_system`)

#### Scenario: A policy that asks no engine

- **WHEN** `main`'s policy does not say `docker = true`, a test fails,
  and the host's system was switched during the run
- **THEN** the test is listed as not run, saying the host's system was
  switched during the run, and no submission is blamed
  (`a_switch_is_read_whatever_the_policy_asks_of_the_host`)

#### Scenario: The engine gone too

- **WHEN** `main`'s policy says `docker = true`, a test fails, the
  host's system was switched during the run, and the container engine no
  longer answers after it
- **THEN** the test is listed as not run, saying the host's system was
  switched during the run, and the engine is not looked at
  (`a_switch_and_an_engine_gone_name_the_switch`)
