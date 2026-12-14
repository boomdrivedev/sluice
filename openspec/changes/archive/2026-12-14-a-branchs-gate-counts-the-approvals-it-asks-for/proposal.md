# Proposal

## Why

A manual gate moves an artifact once the number of approvals that it
asks for name the artifact, and a gate that sets no number asks for one
(`a-manual-gate-asks-for-a-number-of-approvals-one-unless-set@882eb460356b`).
Every promotion in the family passes one gate shape
(`every-tools-policy-spells-a-gate-with-require-policy-and-approvers@cbc088199b9d`),
so a branch's gate takes the same number as stable's channel in timber.
sluice's manual branch lands a head once one approval names it, and no
branch can ask for the yes of two people unless it takes pull requests
and counts GitHub's reviews.

## What Changes

- A branch's table in `.config/sluice.toml` can set the number of
  approvals that its manual gate asks for, with a new key, `approvals`,
  an integer of at least one. A table that sets none asks for one, as a
  manual branch asks today.
- The gate counts the approvals that name a submission's head, one from
  each approver: an approver who approves the head twice counts once.
  A submission to a manual branch waits, untested, until that many
  approvals that the gate counts name its head. Its wait holds no other
  submission, as today.
- sluice refuses a table whose `approvals` is larger than the number of
  approvers that it names, counting each member id once, or is less
  than one. A table that names no approvers counts any member of the
  drive, and takes any number.
- sluice refuses `approvals` on a branch whose policy is `"auto"`,
  written or by default: an auto gate asks for no approval.
- The gate counts at each round, against the number in the branch's
  current revision. A landing that raises the number drops a
  combination under test that holds a submission with fewer approvals,
  and the submission waits again.
- `sluice status` says of a submission that waits on a gate asking for
  more than one approval how many it waits for, how many it has and
  from whom, and how many more it waits for and from whom. Its JSON
  gives each waiting submission the number asked for, `approvals`, and
  the approvers counted so far, `approved_by`. A gate that asks for one
  reads as it does today.
- The site's configuration reference gains `### approvals`, written
  from the draft documentation in design.md, and its `policy`,
  `approvers` and status sections say the number. The setup skill's
  read-back says the number.

The key's name, its values and its words are settled when the person
reads the setting's draft documentation in design.md, before the change
is built (`a-settings-names-are-settled-on-its-draft-documentation@0a38fb85ae53`).
Until then the key is `approvals`, the name of the research talk that
gave the decision.

Out of scope:

- Approvers named as teams of the account, written `@<name>`
  (`every-gate-names-its-approvers-as-members@807ba36cf18c`,
  `a-gate-counts-an-approval-only-from-its-teams@57c8d11f9248`). sluice
  names approvers by member id, and this change bounds the number by the
  member ids that a table names. The change that names approvers as
  teams bounds the number by the members of those teams, which it reads
  from the account's ledger; no change plans it yet.
- The reader of Rollway's approvals. The host still binds
  `NoApprovals`, so every submission to a manual branch waits whatever
  its number, until the change that binds a reader of Rollway's store
  lands; no change plans it yet.
- The card that asks a person for a yes, on the drive's rail, which says
  how many approvals an artifact has and how many more it waits for. It
  is Rollway's and the console's, not sluice's.
- timber's channels, which take the same setting in timber's own change.
- GitHub's reviews on a pull request, `pull_requests.reviews`, which
  count apart from the drive's approvals and do not change.

## Capabilities

### New Capabilities

None.

### Modified Capabilities

- `branch-gate`: a branch's table names the number of approvals that its
  manual gate asks for; the gate counts that many approvals of a head,
  one from each approver, at each round; sluice refuses a number larger
  than the approvers named, less than one, or on an auto branch; and
  `sluice status` says how many approvals a waiting head has and how
  many more it waits for.
- `landing-beside`: on a manual branch, work that no required check
  reads lands beside the queue only once the approvals that the gate
  asks for name its head.
- `obsolete-combinations`: a combination under test is obsolete once a
  submission it holds no longer has the approvals that its gate asks
  for.
- `plugin-setup`: the read-back says how many approvals a manual branch
  asks for, and from whom.

## Impact

- `crates/sluice-core/src/policy.rs`: the branch table's form reads
  `approvals`, `Rules` gains the number, and the three refusals.
- `crates/sluice-core/src/approvals.rs`: the count of a head's approvals
  against the number, and each waiting submission's counted approvers.
- `crates/sluice-core/src/ops.rs`: `AwaitingApproval` gains the number
  and the counted approvers; `step.rs` and the forecast in `ops.rs`
  read the waiting set as before.
- `crates/sluice/src/words.rs` and `crates/sluice/src/lib.rs`: the
  status line and its JSON.
- `crates/sluice-conformance/tests/approvals.rs`: the scenarios of a
  gate that asks for two approvals.
- `site/src/content/docs/reference/configuration.md` and
  `commands.md`; `plugins/sluice/skills/setting-up-sluice/references/read-back.md`.
- No event, table or schema of sluice's store changes, and no seam
  changes: `Approvals` already gives every approver of an artifact.
