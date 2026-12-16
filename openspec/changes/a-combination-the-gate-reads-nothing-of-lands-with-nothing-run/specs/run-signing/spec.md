## ADDED Requirements

### Requirement: A landing passes a tag whose runs named no task where the gate reads nothing of the change
Where a combination's runs named no task, a landing SHALL pass its tag
only where the check's affected reading of the change, from the
branch's revision to the combination, reads no required check. A
verdict SHALL cover that revision, and the candidate SHALL have been
tested on it; otherwise, or where the reading fails, the tag SHALL read
unsigned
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
- **WHEN** the landing reads a candidate whose runs named tasks, and one whose runs named none
- **THEN** it asks the reading of the second alone, once, and passes its tag where the reading reads nothing (`a_landing_says_why_each_pass_is_not_signed` in `crates/sluice-core/src/step.rs`)
