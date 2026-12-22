# Spec Delta

## ADDED Requirements

### Requirement: A result of a test its runner never caches counts for its commit alone

sluice SHALL weigh a result of a test that its runner never caches only
with results of that test's key on the same commit. A fail on one commit
and a pass on another SHALL NOT make either flaky. A pass and a fail on
one commit SHALL read as the branch's `flaky` says. A result of a test
that its runner caches SHALL be weighed across commits, as before
(`a-never-cached-tasks-result-counts-for-the-revision-it-ran-on@600c4f3747d4`).

#### Scenario: A message reworded as the check asks

- **WHEN** `a:live`, which is never cached, failed on the combination of
  `#1`, `#2` gives it the same key on another commit, where it passes, and
  the branch has `flaky = "fail"`
- **THEN** `#2` lands, no test reads as flaky, and `results.jsonl` holds
  both results under the runner's one key
  (`a_never_cached_check_that_failed_on_another_commit_is_not_flaky` in
  `crates/sluice-conformance/tests/verdicts.rs`)

#### Scenario: An earlier pass saves no fail

- **WHEN** `a:live` passed on another commit under the same key, fails on
  this combination, and the branch has `flaky = "pass"`
- **THEN** the submission is blamed for `a:live`
  (`a_never_cached_checks_pass_on_another_commit_saves_no_fail` in
  `crates/sluice-conformance/tests/verdicts.rs`)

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

### Requirement: A pass of a test never cached is taken for no other commit

A combination SHALL run a required test that its runner never caches
itself. sluice SHALL NOT count for it a pass recorded on another commit, a
pull request's head and a worktree's head among them. A fail recorded on
such a head SHALL NOT count against the combination.

#### Scenario: A head that passed

- **WHEN** a pull request's head passed `a:live`, its result signed by a
  signer that the branch trusts
- **THEN** the combination runs `a:live` once itself and lands on that
  result (`a_heads_result_of_a_never_cached_check_counts_for_the_head_alone`
  in `crates/sluice-conformance/tests/peers.rs`)

#### Scenario: A head that failed

- **WHEN** the head's signed result of `a:live` is a fail, the
  combination's own run passes it, and the branch has `flaky = "fail"`
- **THEN** the submission lands, and no test reads as flaky
  (`a_heads_result_of_a_never_cached_check_counts_for_the_head_alone`)

#### Scenario: A run whose own result does not count

- **WHEN** a combination's run passes `a:live` signed by a signer that the
  branch does not trust, and a trusted signer's pass is on another commit
- **THEN** `a:live` reads missing, not passed
  (`a_never_cached_checks_counted_pass_on_another_commit_leaves_it_missing`
  in `crates/sluice-core/src/verdict.rs`)

#### Scenario: A worktree's run

- **WHEN** a runner answers `a:live` from its cache in `sluice exec`, and
  its only recorded pass is on the worktree's earlier commit
- **THEN** the replay counts for nothing, and `sluice exec` runs `a:live`
  again
  (`a_worktrees_replay_of_a_never_cached_check_counts_on_its_head_alone`
  in `crates/sluice-core/src/session.rs`)
