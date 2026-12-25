# Spec Delta

## MODIFIED Requirements

### Requirement: A landing reads a tag through the tasks its own runs named
A check by name that the combination affects SHALL pass a landing's
reading through a result for the combination that a signer the gate
trusts signed and the gate counts. A tag SHALL pass it through such a
result for each task that the combination's own runs named under it. A
result of a task those runs never named, from another test of the same
combination, SHALL weigh nothing.

#### Scenario: A dependency that failed an earlier test of the same combination
- **WHEN** `bolt/x` requires `#gate`, `a:test` depends on `a:install`, which no tag carries, `#1`'s test of a combination fails `a:install` and its fail is signed, and `#2` submits the same head, whose test of the same combination passes `a:install` unnamed and `a:test`
- **THEN** the landing reads `#gate` passed through `a:test`'s signed pass, `#2` lands, and the log holds no `unsigned` line (`a_dependency_that_failed_an_earlier_test_of_the_combination_leaves_its_pass_signed` in `crates/sluice-conformance/tests/unsigned_pass.rs`)

### Requirement: A landing passes a tag whose runs named no task where the gate reads nothing of the change
Where a combination's runs named no task of a tag, a landing SHALL pass
the tag only where the check's affected reading of the change, from the
branch's revision to the combination, reads no task of it. A verdict
SHALL cover that revision, and the candidate SHALL have been tested on
it; otherwise, or where the reading fails, the tag SHALL read unsigned
(`a-landing-reads-its-verdict-again-from-the-signed-runs@0abb63a3b98c`).

#### Scenario: Work the branch already holds
- **WHEN** a verdict covers `bolt/x`, `#1` changes `a/lib`, `#2`'s head is a merge of `#1`'s head and `bolt/x`, `#2` is formed on `#1`'s candidate, and `#2`'s run starts once `#1` has landed, its combination's tree the tree `#1` landed as
- **THEN** `#2`'s run runs nothing and signs nothing, the landing's reading of its combination reads no check, `#2` lands, and the log holds no `unsigned` line (`work_the_branch_already_holds_lands_with_nothing_run` in `crates/sluice-conformance/tests/unsigned_pass.rs`)

#### Scenario: A file no check reads beyond work the branch holds
- **WHEN** the same, and `#2`'s head also adds `notes.md`, which no required check reads
- **THEN** `#2` lands with nothing run, `notes.md` on `bolt/x`, and the log holds no `unsigned` line (`work_no_check_reads_beyond_what_the_branch_holds_lands_with_nothing_run` in `crates/sluice-conformance/tests/unsigned_pass.rs`)

#### Scenario: A pass naming no task of work the gate reads
- **WHEN** a verdict covers `bolt/x`, `#1` changes `a/lib`, and a host that can write the state writes its run ended passed for `#gate`, naming no task, with no signed result behind it
- **THEN** the landing reads what the combination changes, a check reads it, `#1` is blamed once with `#gate` unsigned, and nothing lands (`a_pass_naming_no_task_of_work_the_gate_reads_stays_unsigned` in `crates/sluice-conformance/tests/unsigned_pass.rs`)

#### Scenario: A reading that fails
- **WHEN** `#2` of the first scenario reaches its landing while the affected reading fails
- **THEN** `#2` is blamed once with `#gate` unsigned, and the same head submitted again once the reading answers lands beside the chain (`a_reading_that_fails_holds_the_pass_unsigned_until_the_entry_is_submitted_again` in `crates/sluice-conformance/tests/unsigned_pass.rs`)

#### Scenario: The reading is asked only of runs that named no task
- **WHEN** the landing reads a candidate whose runs named tasks, each with a signed pass, and one whose runs named none
- **THEN** it asks the reading of the second alone, once, however many tags and checks of it have no signed result (`a_landing_says_why_each_pass_is_not_signed` in `crates/sluice-core/src/step.rs`)

## ADDED Requirements

### Requirement: A landing passes a check that its combination cannot change with no signed result
A landing SHALL pass a check by name that no trusted signer signed a
result of for the combination only where the landing host's own affected
reading says that the combination cannot change it. The landing SHALL
make that reading itself, whatever the records say of the check, on a
revision that a verdict covers. A signed fail, and a replay that no
counted pass proves, SHALL still read unsigned.

#### Scenario: A check whose run started no job
- **WHEN** `#2` changes only `a/lib`, the lead ended the run that holds `b:test` with no job, and `a:test` passed signed
- **THEN** the landing asks what `#2`'s combination changes, `b:test` passes with no signed result, `#2` lands, and the log holds no `unsigned` line (`an_unaffected_check_lands_with_no_job` in `crates/sluice-conformance/tests/run_life/pool_reading.rs`)

#### Scenario: A pass that the records alone hold
- **WHEN** a host that can write the state writes the run of `b:test` ended passed with nothing run, and `#2` changes `b/lib`
- **THEN** the landing's reading names `b:test`, `#2` is blamed once with `b:test` unsigned, and nothing lands (`a_pass_written_for_a_check_the_combination_affects_lands_nothing` in `crates/sluice-conformance/tests/run_life/pool_reading.rs`)

#### Scenario: The landing's reading fails
- **WHEN** the lead ended the run that holds `b:test` with no job, and the affected reading fails at the landing
- **THEN** nothing lands, and `#2` is blamed once with `b:test` unsigned (`a_landing_whose_reading_fails_passes_no_unsigned_check` in `crates/sluice-conformance/tests/run_life/pool_reading.rs`)

#### Scenario: A tag beside an unaffected check
- **WHEN** a run holds `#lint` and `b:test`, both written passed with nothing signed, and the combination affects a task of `#lint` and not `b:test`
- **THEN** `b:test` passes and `#lint` reads unsigned: a check with no signed result bears out no tag (`a_landing_says_why_each_pass_is_not_signed` in `crates/sluice-core/src/step.rs`)
