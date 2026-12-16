## MODIFIED Requirements

### Requirement: A landing reads a tag through the tasks its own runs named
A check by name SHALL pass a landing's reading through a result for the
combination that a signer the gate trusts signed and the gate counts. A
tag SHALL pass it through such a result for each task that the
combination's own runs named under it. A result of a task those runs
never named, from another test of the same combination, SHALL weigh
nothing. Where the combination's runs named no task, a tag SHALL pass it
only where the check's affected reading, asked by the landing of the
change from the branch's revision, which a verdict covers and on which
the candidate was tested, to the combination, reads none of the required
checks: the runs ran nothing, so nothing is signed, and the pass stands
with nothing run, as work no required check reads lands beside the
chain (`work-no-required-check-reads-lands-beside-the-chain@c4cefd406af2`).
Otherwise such a tag SHALL read unsigned. The landing SHALL ask that
reading at most once for a candidate, and never of one whose runs named
a task.

#### Scenario: A dependency that failed an earlier test of the same combination
- **WHEN** `bolt/x` requires `#gate`, `a:test` depends on `a:install`, which no tag carries, `#1`'s test of a combination fails `a:install` and its fail is signed, and `#2` submits the same head, whose test of the same combination passes `a:install` unnamed and `a:test`
- **THEN** the landing reads `#gate` passed through `a:test`'s signed pass, `#2` lands, and the log holds no `unsigned` line (`a_dependency_that_failed_an_earlier_test_of_the_combination_leaves_its_pass_signed` in `crates/sluice-conformance/tests/unsigned_pass.rs`)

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
- **WHEN** `#2` of the second scenario reaches its landing while the affected reading fails
- **THEN** `#2` is blamed once with `#gate` unsigned, and the same head submitted again once the reading answers lands beside the chain (`a_reading_that_fails_holds_the_pass_unsigned_until_the_entry_is_submitted_again` in `crates/sluice-conformance/tests/unsigned_pass.rs`)

#### Scenario: The reading is asked only of runs that named no task
- **WHEN** the landing reads a candidate whose runs named tasks, and one whose runs named none
- **THEN** it asks the reading of the second alone, once, and passes its tag where the reading reads nothing (`a_landing_says_why_each_pass_is_not_signed` in `crates/sluice-core/src/step.rs`)
