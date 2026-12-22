# Spec Delta

## ADDED Requirements

### Requirement: A run's report names the tasks its runner never caches

A run's report SHALL name each of its checks, and each task that one
depends on, that its runner never caches: under moon a task with `cache:
false`, and under the command runner its one check. A report that names
none SHALL read as one whose every task is cached. A task that only
depends on one SHALL NOT be named.

#### Scenario: moon names the task

- **WHEN** `moon query tasks` gives `alpha:live` the option `cache:
  false`, and `alpha:test` depends on it
- **THEN** the run's report names `alpha:live` as never cached, and not
  `alpha:test`
  (`a_task_with_cache_off_is_named_never_cached` in
  `crates/sluice/src/profiles/moon.rs`)

#### Scenario: The command runner

- **WHEN** a branch runs its checks with the command runner
- **THEN** the run's report names its one check as never cached
  (`a_command_runners_check_is_never_cached` in
  `crates/sluice/src/profiles/checks.rs`)
