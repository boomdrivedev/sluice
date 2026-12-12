# Proposal

## Why

Every promotion in the family passes one gate, and each tool's policy
file spells it with the keys `require`, `policy` and `approvers`
(`every-tools-policy-spells-a-gate-with-require-policy-and-approvers@cbc088199b9d`,
`gate@071a151d092e`). sluice's branch tables still spell the required
checks `required`, and name no promotion policy and no approvers. So a
branch's gate reads apart from a channel's in timber, and no branch can
wait for an approval: a branch whose policy is `manual` lands work only
at a head that one of its approvers approved
(`promotion-policy@f4be8621a512`, `approver@1740f16fe7e9`,
`an-approval-lets-through-only-the-artifact-it-names@65f106971a42`,
`a-landing-is-never-a-persons-act@8915e4e81ed3`).

## What Changes

- A branch's table in `.config/sluice.toml` spells its gate with
  `require`, `policy` and `approvers`. `require` lists the required
  checks, as `required` did. `policy` is `"auto"` or `"manual"`, and
  `"auto"` where the table writes none. `approvers` lists member ids;
  none, or an empty list, lets any member of the drive approve.
- A table that still writes `required` is read as if it wrote `require`,
  and `sluice status` warns that the gate's word is `require`. A table
  that writes both is refused, naming both. No repository's file is
  refused for the old word.
- A submission to a manual branch waits outside the branch's chain until
  an approval that the gate counts names its head: an approval by one of
  the branch's approvers, or by any member where the branch names none.
  Its wait holds no other submission. Once approved, it takes its place
  in the chain and lands once its required checks pass.
- The gate counts approvals at each round. A combination under test that
  holds a submission whose head no counted approval names is obsolete,
  as one that holds a withdrawn submission is. Work that no required
  check reads lands beside the queue on a manual branch only once an
  approval names its head.
- sluice reads approvals through a new trait of its seams crate,
  `Approvals`, beside `Deliveries`: the member ids whose verified
  approvals name an artifact in a drive. The host binds `NoApprovals`,
  which reads none and says so. When the approvals cannot be read, the
  round starts, drops and lands nothing on the manual branch, and
  `sluice status` says why.
- `sluice status` says of each waiting submission which head waits for
  an approval and by whom, in its text and its JSON.
- The site's configuration reference, its guides, the plugin's setup
  skill and its example policies spell the gate with `require`, and the
  reference describes `policy` and `approvers`.

Out of scope:

- The reader of Rollway's approvals. sluice reads `BoltApproved` from
  Rollway's store and checks each signature against the host's copy of
  its account's ledger
  (`a-bolts-landing-policy-is-auto-or-manual-and-its-approval-is-signed@0d07577fe5e1`,
  `every-approval-is-signed-with-its-approvers-passkey@8ba47b4df9b2`,
  `each-account-has-one-ledger-of-its-keys-and-its-stores-heads@89231d1144ef`).
  It waits on version 2 of Rollway's schema in its published copy
  (boomdrive-cloud's change
  `rollways-store-holds-a-bolts-landing-policy-and-its-signed-approval`),
  on Rollway's command that writes `BoltApproved`, and on a host's copy
  of the ledger (boomdrive-cloud's change
  `each-accounts-timber-ledger-is-one-object-every-host-syncs`). No
  change plans sluice's reader yet. Until a reader is bound, every
  submission to a manual branch waits.
- A bolt's own policy, which Rollway keeps and which stands over its
  branch's. It needs the same reader of Rollway's store, and waits on
  the same changes.
- This repository's own `.config/sluice.toml` and every other
  repository's file. Each is changed to `require` by a chore once the
  hosts that land on it run a sluice that reads `require`: a host's
  sluice before this change refuses the key, and the gate is read from
  the branch's own revision
  (`a-branchs-gate-is-read-from-its-current-revision@69972742d595`).

## Capabilities

### New Capabilities

- `branch-gate`: a branch's gate as `.config/sluice.toml` spells it,
  with `require`, `policy` and `approvers`; the old word `required`; a
  manual branch's wait for an approval of each submission's head; the
  approvals that sluice reads; and what `sluice status` says of a wait.

### Modified Capabilities

- `landing-beside`: on a manual branch, work that no required check
  reads lands beside the queue only once an approval names its head.
- `obsolete-combinations`: a combination under test that holds a
  submission that waits for an approval is obsolete.
- `host-caches`: `[tests] cold` names tests as the gate's `require`
  names them.
- `plugin-setup`: the setup's example policies spell `require` and read
  with no warning, and the read-back reads `require`, `policy` and
  `approvers`.

## Impact

- `crates/sluice-core/src/policy.rs`: the branch table's form and
  `Rules` (`require`, `policy`, `approvers`), the old word's warning,
  and the example policies' test.
- `crates/sluice-core`: `order.rs` admits an entry of a manual branch
  only once it is approved; `line.rs`, `step.rs` and `ops.rs` read the
  approvals and drop, land and show accordingly; `lib.rs`'s `Seams`.
- `crates/sluice-seams/src/lib.rs`: the `Approvals` trait and
  `NoApprovals`.
- `crates/sluice-fakes`: `FakeApprovals`; `crates/sluice-conformance`:
  the manual branch's scenarios.
- `crates/sluice/src/profiles/mod.rs`: the binding gives `NoApprovals`;
  `crates/sluice/src/words.rs`: the wait's words.
- `site/src/content/docs`: the configuration reference and the guides
  that show a policy; `plugins/sluice/skills/setting-up-sluice` and its
  example policies; `docs/examples`.
- No event, table or schema of sluice's store changes.
