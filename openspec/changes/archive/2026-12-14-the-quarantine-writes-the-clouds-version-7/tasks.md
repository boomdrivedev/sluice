# Tasks

The base of this change is `bolt/the-gate-quarantines-flaky-tests`:
each `sluice exec` below runs against it, from the place's root, as
written.

## 1. The cloud's version 7

- [x] 1.1 `schema/v7/` holds `stores/sluice/v7/` of boomdrivedev/schemas at `24b8acb5260d` byte for byte (`diff -r` of the two folders prints nothing), `schema/v6/` is gone, and `crates/sluice-store/src/events/` is what weir writes from the schema, `v6.rs` gone and `v7.rs` written (design.md, decision 1). Check: `sluice exec bolt/the-gate-quarantines-flaky-tests -- cargo test -p sluice-store --test schema the_generated_rust_is_what_weir_writes` passes.
- [x] 1.2 `crates/sluice-store/tests/schema.rs` reads each quarantine event's examples of version 7 back, and holds its required fields, the permission `sluice.judge`, and the four fields of each approval `v7.TestQuarantined` keeps. Check: `sluice exec bolt/the-gate-quarantines-flaky-tests -- cargo test -p sluice-store --test schema the_quarantines_fields` passes.

## 2. Approvals come whole

- [x] 2.1 In `crates/sluice-seams/src/lib.rs`, `Approvals::approvals(drive, artifact)` gives each verified `Approval`, its artifact, approver, time and signature, in place of `approvers`; `NoApprovals` fails each read as before, and a branch's gate (`crates/sluice-core/src/approvals.rs`) and the status of the list (`crates/sluice-core/src/ops.rs`) read each approval's approver (design.md, decision 3). `FakeApprovals` gives each approval it scripts the time `FakeApprovals::AT` and the signature `FakeApprovals::SIGNATURE`. Check: `cargo test -p sluice-fakes --lib fake_approvals_answer_as_scripted` passes.
- [x] 2.2 `QuarantineEvent::Quarantined` carries `approvals`, those of the entry that the list's gate counted, each whole, built by `crates/sluice-core/src/quarantine.rs`. Check: `cargo test -p sluice-core --lib under_manual_an_approval_by_an_approver_quarantines_it` passes.
- [x] 2.3 A round under a manual `[quarantine]` table whose entry two members approved, one of them the table's approver, quarantines the test keeping that approver's approval alone, whole. Check: `sluice exec bolt/the-gate-quarantines-flaky-tests -- cargo test -p sluice-conformance --test quarantine a_manual_quarantine_keeps_each_approval_it_counted_whole` passes.

## 3. sluice host writes version 7

- [x] 3.1 `crates/sluice-store/src/quarantine.rs` and `written.rs` write the list's events as `v7.TestFlaky`, `v7.TestQuarantined`, `v7.QuarantinedTestRan` and `v7.TestReleased`, the quarantine's with each approval whole, and `SPOKEN` in `crates/sluice-store/src/drive.rs` is 1 to 5 and 7 (design.md, decision 2). Check: `sluice exec bolt/the-gate-quarantines-flaky-tests -- cargo test -p sluice-store --lib the_list_is_the_repositorys_rows_alone` passes.
- [x] 3.2 `crates/sluice-store/src/tables.rs` materializes the quarantine's events of version 7, its row naming the approver of each approval (design.md, decision 4). Check: `sluice exec bolt/the-gate-quarantines-flaky-tests -- cargo test -p sluice-store --lib found_quarantined_and_released_make_one_row` passes.

## 4. Words

- [x] 4.1 In `site/src/content/docs/reference/configuration.md`, "The list's records" says the list's records are version 7 of sluice's store's schema as boomdrive-cloud defines it, and that a quarantine's record keeps each approval its gate counted, in place of "Until the cloud speaks the list"; `plugins/sluice/skills/using-sluice/references/verdicts.md` no longer says that no host quarantines a test until version 6 is spoken. Check: `sluice exec bolt/the-gate-quarantines-flaky-tests -- vale site/src/content/docs/reference/configuration.md` reports no warning.

## 5. Specs

- [x] 5.1 The delta specs of `drive-store` and `test-quarantine` say what this change makes true. Check: `sluice exec bolt/the-gate-quarantines-flaky-tests -- moon run root:changes` passes.
