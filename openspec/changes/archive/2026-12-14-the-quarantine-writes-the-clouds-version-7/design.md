# Design

## Context

See proposal.md for why. What shapes the approach:

- sluice's schema is under `schema/`, with the Rust that
  `weir schema gen` writes in `crates/sluice-store/src/events/`.
  `crates/sluice-store/tests/schema.rs` holds the committed Rust to what
  weir writes, through weir's library at the revision sluice's crates
  take.
- `SPOKEN` in `crates/sluice-store/src/drive.rs` names each version the
  cloud speaks (`each-tool-offers-only-schema-versions-the-cloud-speaks`),
  and weir refuses a commit of any other version.
- The core reads approvals through `Approvals`, a trait beside the
  seams. It gave the member ids whose approvals of an artifact the
  reader verified, which both a manual branch's gate and the list's
  gate read. Every process binds `NoApprovals`, since no reader of
  Rollway's approvals is bound yet.
- `every-approval-is-signed-with-its-approvers-passkey@8ba47b4df9b2`:
  no gate counts a record that carries an approver's name alone. The
  cloud's version 7 keeps each approval a quarantine counted whole.

## Decisions

### 1. The folder is the cloud's, byte for byte

`schema/v7/` is a copy of `stores/sluice/v7/` of boomdrivedev/schemas at
`24b8acb5260d`: its six files, `GatesRecorded` among them. Nothing in it
changes here. `schema/v6/`, sluice's own, goes, since the cloud's
version 6 holds other events and its version 7 holds these. sluice's
folder skips 6: weir writes a schema whose versions have a gap, and the
generated `Event` names each event by the lowest version that holds it.

Not taken: copying the cloud's version 6 as well. Its events are for
later sluice changes, and its Rust would be code that nothing writes.

### 2. sluice host speaks 1 to 5 and 7

The cloud's `marks.json` marks 1 to 7 stable, and sluice's folder holds
1 to 5 and 7, so `SPOKEN` names those. A version 7 event of the
quarantine commits, so a host quarantines a test under the auto gate.
The tests that opened a store speaking 1 to 6 open one speaking what
the host speaks.

### 3. Approvals come whole

`Approvals::approvals(drive, artifact)` gives each verified approval as
`Approval`: its artifact, its approver's member id, when it was
approved, and its armored signature, the fields of the cloud's
`approval`. It takes the place of `approvers`. A manual branch's gate
and `sluice status` read each approval's approver against the branch's
or the list's `approvers`. The list's gate keeps each approval it
counted, whole, in `QuarantineEvent::Quarantined`, and the store writes
it into `v7.TestQuarantined`'s `approvals`. `FakeApprovals` scripts an
approval by its approver alone and gives it a fixed time and signature.

Not taken: a second method beside `approvers`. Two reads of the same
records could disagree, and every reader would bind both.

### 4. The table keeps the approvers

The table `quarantine` keeps the approvers of a quarantine's approvals,
as it kept its approvers before, for `sluice status`. The approvals
themselves stay in the event, which is the record.

## Risks / Trade-offs

- [A quarantine now commits on a host: a test the auto gate finds flaky
  is quarantined, where until now every failure counted.] → That is the
  quarantine's design
  (`a-flaky-test-is-quarantined-by-the-gate-and-keeps-running@5fbb3f7f0039`),
  waiting until now for the cloud's version.
- [`Approvals` changes, so every binding of it changes.] → It has two:
  `NoApprovals` and `FakeApprovals`.

## Migration Plan

None. No host committed a version 6 event of the quarantine, since the
cloud never spoke sluice's version 6, so no store holds one.
