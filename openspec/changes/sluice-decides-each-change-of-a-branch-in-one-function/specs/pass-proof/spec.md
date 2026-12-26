## RENAMED Requirements

- FROM: `### Requirement: A branch in one host's own files reads no proof`
- TO: `### Requirement: A branch with no signers or no remote reads no proof`

- FROM: `### Requirement: A standing cause is kept in the branch's record`
- TO: `### Requirement: A standing cause is kept in the branch's records`

## MODIFIED Requirements

### Requirement: A pass the run kept no proof of has no result

On a branch with signers and a remote, where a test ran and passed and
the run kept nothing that proves it ran, sluice SHALL record no result
for it under its key, list it as not run with why, and blame no
submission (114, 16; record 0105; rule core.35).

#### Scenario: Every pass of a run has no proof

- **WHEN** `main` has signers and is on `origin`, a run of #1's
  combination passes `a:test` and `b:test`, and the run kept no proof of
  either
- **THEN** no result is recorded for either test, the branch's log
  records the run with no result and each test not run with why, and #1
  is not blamed (`a_pass_nothing_proves_has_no_outcome_and_runs_again`
  in `crates/sluice-conformance/tests/conformance/unkept_proof.rs`)

#### Scenario: A test that failed on its own beside it

- **WHEN** a run of the combination fails `a:test` and passes `b:test`,
  and the run kept no proof of `b:test`
- **THEN** the combination fails on `a:test` as before, and `b:test` is
  named as could not run, with why
  (`a_check_that_failed_beside_a_pass_nothing_proves_fails_as_before` in
  `crates/sluice-conformance/tests/conformance/unkept_proof.rs`)

### Requirement: Only a pass with no proof is read so

A manifest the combination's tree does not bear out, a test that failed
and a task a check was failed by SHALL be read as before, whether their
manifests were kept or not (108, 139, 149, C.6). A replay whose manifest
was not kept SHALL be said apart, with why, and stay a replay: what
stands for it is read from the signed results (run-signing).

#### Scenario: A replay whose manifest is gone

- **WHEN** a moon run replays `alpha:test`, and its manifest is in
  neither store
- **THEN** `alpha:test` is not among the passes with no proof, and is
  named among the replays with none, its key that of `alpha:test`,
  saying `it was replayed, but nothing the run kept proves its key:
  moon's manifest of it is not in <store>, where moon kept others of the
  run's manifests`
  (`a_replay_whose_manifest_is_gone_is_said_apart_naming_the_store` in
  `crates/sluice/src/profiles/moon.rs`)

#### Scenario: A key the tree does not bear out

- **WHEN** a run on `main`, which has signers and is on `origin`, passes
  `a:test` under a key whose manifest does not hash to it
- **THEN** `a:test` is read as no pass under its key, as before, and #1
  is blamed for it (`a_key_the_tree_does_not_bear_out_is_still_failed`
  in `crates/sluice-conformance/tests/conformance/unkept_proof.rs`)

#### Scenario: A failed test whose manifest is gone

- **WHEN** a moon run fails `gamma:test` and its manifest is not in the
  store
- **THEN** the check profile names `gamma:test` neither proven nor among
  the passes with no proof
  (`a_failed_task_whose_manifest_is_gone_is_not_unkept` in
  `crates/sluice/src/profiles/moon.rs`)

### Requirement: A branch with no signers or no remote reads no proof

A branch with no signers or no remote SHALL read no proof of its runs,
and SHALL be read as before (78).

#### Scenario: Its runs keep no manifest

- **WHEN** `main` has no signers and a run of its combination keeps no
  proof of its passes
- **THEN** the combination passes and lands as before, and the log holds
  no `proof-missing` line (`a_branch_in_one_hosts_files_reads_no_proof`
  in `crates/sluice-conformance/tests/conformance/unkept_proof.rs`)

### Requirement: A standing cause is kept in the branch's records

While a cause stands, the branch's records SHALL keep it, with its host,
why, since when and how many of that host's runs it touched. Nothing a
round, gate, landing or submission decides SHALL read it (rule core.14).

#### Scenario: Three runs touched

- **WHEN** three runs on `fake-host` kept no proof in the same store
- **THEN** the cause names `fake-host`, the reason and three runs
  (`the_cause_is_logged_once_across_runs_and_combinations`)

#### Scenario: The lines and the record read back

- **WHEN** the log holds a `proof-missing` and a `proof-kept` line
- **THEN** each reads back as written
  (`a_missing_proof_and_its_end_are_log_lines` in
  `crates/sluice-core/src/records.rs`)

### Requirement: The end of a cause is logged with how long and how many runs

When a run on a host whose cause stands proves at least one pass and
leaves none without proof, the branch's log SHALL gain a `proof-kept`
line for each of that host's causes, naming the host, why, when it
began, how many seconds it stood and how many runs it touched, and the
branch's records SHALL keep it no longer. A run that passed nothing
SHALL end nothing (record 0105; rule core.28).

#### Scenario: The host keeps proof again

- **WHEN** `build-1`'s cause began at 09:16:40 and touched three runs,
  and its run at 09:46:40 proves its passes
- **THEN** `main`'s log gains
  `{"event":"proof-kept","host":"build-1","why":"<why>","since":"2026-11-09T09:16:40Z","stood":1800,"runs":3}`
  with that run's time, and `proof_missing` no longer names it
  (`a_cause_ends_with_how_long_and_how_many_runs` in
  `crates/sluice-core/src/proof.rs`)

#### Scenario: A run that passed nothing

- **WHEN** a run on `build-1` whose cause stands fails every test
- **THEN** the cause stands and nothing is logged
  (`a_run_that_proved_no_pass_ends_nothing` in
  `crates/sluice-core/src/proof.rs`)

#### Scenario: A cause that comes back

- **WHEN** a cause ended and a later run on the same host keeps no proof
  again
- **THEN** the log gains a new `proof-missing` line
  (`a_cause_ends_with_how_long_and_how_many_runs`)
