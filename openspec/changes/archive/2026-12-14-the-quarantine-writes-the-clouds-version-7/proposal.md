# Proposal

## Why

boomdrive-cloud leads each version of each store's schema
(`the-cloud-leads-each-stores-schema`). Its store of sluice already has
a version 6 of its own, marked stable: records written, a host alive,
runs signed. So the quarantine's four events, which sluice wrote as its
own version 6, can never be spoken under that number, and no host can
quarantine a test.

The cloud has published the quarantine's events as version 7, in
`stores/sluice/v7/` of boomdrivedev/schemas at `24b8acb5260d`, beside
`GatesRecorded`, and its `marks.json` marks versions 1 to 7 stable. Its
version 7 differs from sluice's version 6: each event names the
permission `sluice.judge`, a combination is a `revision`, and a
quarantine keeps each approval that its gate counted whole, the entry it
names, its approver, when, and its signature, where sluice's kept the
approvers' ids alone. Version 7 is stable, so sluice takes it as it is
(`a-released-schema-version-never-changes@8d7857bc2a2e`).

## What Changes

- `schema/v7/` holds `stores/sluice/v7/` of boomdrivedev/schemas byte
  for byte. sluice's own `schema/v6/` goes, and the Rust that weir
  writes from the schema follows.
- sluice host writes the quarantine's events in version 7 only, and
  speaks versions 1 to 5 and 7.
- The approvals a host reads come whole: `Approvals::approvals` gives
  each verified approval's artifact, approver, time and signature. A
  branch's gate and the list's gate read the approver from each, and a
  quarantine under the manual gate keeps each approval that the gate
  counted.
- The site's configuration page and the using-sluice skill stop saying
  that no host quarantines a test until the cloud speaks the list.

## Out of scope

- `v7.GatesRecorded` belongs to the change that records each branch's
  gates (`sluices-store-schema-has-each-branchs-gate`). This change
  copies its file and writes no event of it.
- The cloud's version 6, records written, a host alive and runs signed,
  waits for the sluice changes that write those events. sluice's folder
  holds no version 6 until one of them copies it.
- sluice host still binds no reader of Rollway's approvals, so under a
  manual `[quarantine]` table every flaky test waits. A reader waits on
  Rollway's approvals in the drive's store.

## Capabilities

### New Capabilities

None.

### Modified Capabilities

- `drive-store`: version 7 holds the quarantine's events as the cloud
  publishes them, and the quarantine's other requirements name version
  7.
- `test-quarantine`: a quarantine under the manual gate keeps each
  approval that the gate counted whole.

## Impact

`schema/`; `crates/sluice-store` (its events, the list, the table and
`SPOKEN`); `crates/sluice-seams` (`Approvals`, `Approval` and
`QuarantineEvent`); `crates/sluice-core` (the quarantine, a branch's
approvals and the status of the list); `crates/sluice-fakes`;
`crates/sluice-conformance`; the site's configuration page; and the
using-sluice skill's verdicts reference.
