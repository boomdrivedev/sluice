# Tasks

The base of this change is `main`: each `sluice exec` below runs
against it, from the place's root, as written.

## 1. The incident, in the conformance suite

- [ ] 1.1 `crates/sluice-conformance/tests/unsigned_pass.rs` holds `work_the_branch_already_holds_lands_with_nothing_run` and `work_no_check_reads_beyond_what_the_branch_holds_lands_with_nothing_run`, each read unsigned once before the fix, as submission 468 was. Check: `sluice exec main -- cargo test -p sluice-conformance --test unsigned_pass` passes.

## 2. The landing's reading

- [ ] 2.1 In `crates/sluice-core/src/step.rs`, `Sluice::reads_nothing` asks the check's affected reading of the change from the branch's revision to a candidate's combination, only on a revision a verdict covers and on which the candidate was tested, and reads a failed reading as reading something; `choose_landing` hands it to `unsigned_checks`, asked at most once for a candidate, and `unsigned_checks` passes a tag whose runs named no task where it reads nothing. Check: `cargo test -p sluice-core --lib a_landing_says_why_each_pass_is_not_signed` passes.
- [ ] 2.2 A forged pass naming no task, of work the gate reads, stays unsigned, and a reading that fails holds the pass unsigned until the head is submitted again. Check: `sluice exec main -- cargo test -p sluice-conformance --test unsigned_pass` passes.

## 3. Words

- [ ] 3.1 `site/src/content/docs/reference/state.md` says that a test whose runs ran nothing passes with nothing run where the gate reads nothing of what its combination changes. Check: `sluice exec main -- vale site/src/content/docs/reference/state.md` reports no warning.

## 4. Specs

- [ ] 4.1 The delta spec of `run-signing` says what this change makes true. Check: `openspec validate a-combination-the-gate-reads-nothing-of-lands-with-nothing-run --strict` passes.
