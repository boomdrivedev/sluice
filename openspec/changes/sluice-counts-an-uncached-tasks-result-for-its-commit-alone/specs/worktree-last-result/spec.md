# Spec Delta

## ADDED Requirements

### Requirement: A run whose passes are all of tests never cached is not reused

`last_result.reused` SHALL be false for a run in which the runner caches
none of the tests that passed, since a submission's combination runs each
of them again. A run in which it caches at least one SHALL say what it
said before.

#### Scenario: No test is cached

- **WHEN** a recorded run in a worktree passes `a:live` alone, which is
  never cached, under an executor that `main`'s gate trusts
- **THEN** `recorded` is true and `reused` is false
  (`a_run_of_never_cached_checks_alone_is_not_reused` in
  `crates/sluice-core/src/session.rs`)

#### Scenario: One test is cached

- **WHEN** the same run also passes `a:test`, which is cached
- **THEN** `reused` is true
  (`a_run_of_never_cached_checks_alone_is_not_reused`)
