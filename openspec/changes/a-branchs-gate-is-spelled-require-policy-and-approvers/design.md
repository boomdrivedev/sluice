# Design

## Context

See proposal.md, Why. A branch's gate is read from the branch's current
revision (`a-branchs-gate-is-read-from-its-current-revision@69972742d595`)
by `Policy::parse` in `crates/sluice-core/src/policy.rs`. Its form,
`RulesForm`, denies unknown keys, so a host's sluice refuses a policy
that names a key it does not know. Every repository of the family writes
`required` in its branch tables, this one among them.

A round of a branch orders its live submissions into one chain with
`order::order` (`crates/sluice-core/src/order.rs`): by priority, then by
submission, each only once its `after` entries are landed or ahead of
it. An entry that waits on its `after` is left out of the chain and
holds no other entry (`a-waiting-entry-holds-no-other-entry@860efbabce8b`).
The round then drops every combination that holds a withdrawn submission
before it reads any run (`Step::drop_withdrawn`), lands work that no
required check reads beside the chain (`Step::choose_beside`), and forms
and lands the rest in chain order.

An approval is Rollway's record. A member approves a head with the event
`BoltApproved` in Rollway's store, signed with their passkey or security
key, and sluice reads it there and checks its signature against the
host's copy of the account's ledger
(`a-bolts-landing-policy-is-auto-or-manual-and-its-approval-is-signed@0d07577fe5e1`,
`every-approval-is-signed-with-its-approvers-passkey@8ba47b4df9b2`,
`each-account-has-one-ledger-of-its-keys-and-its-stores-heads@89231d1144ef`).
None of Rollway's command that writes the event, the published schema
that holds it, and a host's copy of the ledger is there yet. sluice
keeps no approval of its own: the record of an approval is Rollway's
(`each-tool-keeps-its-own-store-for-each-drive@3d26d6705874`).

timber's sibling change, `a-channels-gate-is-spelled-require-policy-and-approvers`,
spells a channel's gate with the same keys, refuses its old key
`on_each_publish`, and refuses `approvers` under an auto channel.

## Goals / Non-Goals

**Goals:**

- A branch's table reads `require`, `policy` and `approvers`, and every
  repository's file that writes `required` still reads.
- The core holds every rule of a manual branch: who waits, what an
  approval lets through, and what happens when approvals cannot be read.
  A reader of Rollway's approvals binds to it with no change to the
  core.

**Non-Goals:**

- Reading Rollway's store, checking a signature, or reading a bolt's own
  policy. The host binds no reader of approvals here (D5).
- Any change to sluice's store, its events or its records. A wait for an
  approval is read at each round and written nowhere.
- `[branches.<pattern>.pull_requests] reviews`. It counts approving
  reviews on the forge before a pull request is submitted. A review is
  no approval: it is not signed with the member's key, and the gate
  counts no record that carries a name alone.

## Decisions

D2 and D3 with D4 are each a decision proposed to Boom, named in their
sections.

### D1. A branch's table spells `require`, `policy` and `approvers`

`RulesForm` gains `require` (a list of checks, each with its span, as
`required` had), `policy` (a string) and `approvers` (a list of
strings). `Rules` names the policy file's words: `required` and
`required_lines` become `require` and `require_lines`, and it gains
`policy: Promotion`, an enum of `Auto` and `Manual`, and
`approvers: Vec<String>`.

- `policy` absent reads `Auto`. Any value other than `"auto"` and
  `"manual"` is refused:
  `[branches."main"] policy is "held"; it may be "auto" or "manual"`.
- `approvers` absent and `approvers = []` both read as no approvers:
  any member of the drive approves (`approver@1740f16fe7e9`). An empty
  member id is refused: `[branches."main"] approvers names an empty
  member id`. A member id is compared with an approval's `approver`
  exactly, as Rollway writes it (`a-stores-gate-records-use-the-gates-words@af2c8eac28d3`).
- `approvers` under `policy = "auto"` is read with no warning. A bolt's
  own policy stands over its branch's
  (`every-tools-policy-spells-a-gate-with-require-policy-and-approvers@cbc088199b9d`,
  item 3), so an auto branch's approvers are who approve a bolt set to
  manual that lands there. The narrative `every-promotion-passes-one-gate@2ab2bf277c7c`
  writes `main` so. Until a reader of a bolt's own policy is bound, they
  change nothing of the branch's landings.

`Policy::guarding` reads `remote` alone and passes over every other key,
so it is unchanged.

Not taken:

- Refusing `approvers` under auto, as timber's sibling change refuses it
  under an auto channel. A channel has one policy; a landing has its
  branch's and its bolt's, and the accepted narrative writes an auto
  `main` with approvers.

### D2. `required` is read as `require`, with a warning

A table that writes `required` and no `require` is read as if it wrote
`require` with the same list and lines. `Policy::warnings`, which
`sluice status` shows, gets one line for it:
`[branches."main"] spells its required checks required; the gate's word
is require`. A table that writes both is refused, naming the table and
both keys.

Every repository of the family writes `required`. The gate is read from
each branch's own revision, so a refusal stops every landing on every
branch the moment a host runs the new sluice, before any file can
change. A repository's policy file is a client of sluice's format, and a
change keeps its clients working.

This is the decision
`a-branchs-required-is-read-as-require-with-a-warning@70477907e66f`,
proposed to Boom.

Not taken:

- Refusing `required`, as timber's sibling change refuses
  `on_each_publish`. No repository writes `on_each_publish`, and every
  repository writes `required`.
- Reading both words with no warning. A reader of the file then learns
  two words for one key, and no file moves to the gate's word.

### D3. A submission to a manual branch waits outside the chain until an approval names its head

`order::order` takes, beside `after`, the entries that the gate holds
for an approval. Such an entry joins neither the chain nor `waiting`; it
goes to a new set of `Order`, `awaiting_approval`, and holds no other
entry. Once an approval that the gate counts names its head, it joins
the chain at its place by priority, then by submission
(`entries-are-ordered-by-priority-then-by-submission@0b89e50a40f1`). An
entry whose `after` names one that awaits an approval waits on its
`after`, as it does for any entry not yet ahead. `order::chain` and
`Line::order` pass the set through, and `ops.rs`' forecast of a submit
(the probe of `Sluice::forecast`) passes it too.

The gate counts an approval for a submission where the approvals of its
head, in its drive's store, name an approver among the branch's
`approvers`, or any approver where it names none
(`an-approval-lets-through-only-the-artifact-it-names@65f106971a42`). A
submission's drive is the one its submit named, else `local`
(`a-submissions-drive-is-the-one-its-caller-names`). A new head is a
new artifact, and waits for its own approval.

The gate is read from the branch's current revision, so a submission
that sets the branch's policy to `auto` waits under the gate it
changes.

This and D4 are the decision
`a-manual-branchs-submission-waits-outside-the-chain-until-an-approval-names-its-head@c7c5a90c0d75`,
proposed to Boom.

Not taken:

- Testing an unapproved submission in the chain and holding its passed
  combination until an approval comes. A branch moves only to a passed
  combination in chain order
  (`a-branch-moves-only-to-a-passed-candidate-in-chain-order@9bc1c2d0f567`),
  so every combination behind it waits on the approval too, and its
  runs are made again each time the work ahead of it changes. A merge
  queue takes a change in once it is approved, as GitHub's does.
- Recording an approval, or a submission's wait, in sluice's records. It
  is a second copy of Rollway's record, which can disagree with it.

### D4. The gate counts the approvals at each round

A round of a manual branch reads the approvals of the head of each
queued submission, at its start, after it reads the branch's records and
gate. Then:

- `drop_withdrawn` drops a combination under test that holds a withdrawn
  submission or one that awaits an approval, before any run is read. It
  is obsolete as `obsolete-combinations` says, and its runs are ended and
  its checkouts released as any obsolete combination's are.
- `choose_beside` lands no submission that awaits an approval: work that
  no required check reads lands beside a manual branch only once
  approved.
- `arrange` forms the chain with the set, so nothing that awaits an
  approval is formed, tested or landed.

When a read fails, the round returns before it reads any run, and
starts, drops, lands and writes nothing on the branch. The next round
reads the approvals again. It holds no other branch
(`a-branch-that-cannot-be-read-is-refused-alone@c8d236d40181`).
An approval that cannot be read is no approval, and a combination that
passed lands only once its approvals are read again.

An auto branch's round reads no approval.

Not taken:

- Reading approvals only once, as a submission joins the chain. An
  approver that a landing on the branch removes, or a key that the
  ledger revokes, then still lets a combination land.

### D5. sluice reads approvals through `Approvals`, and the host binds `NoApprovals`

`crates/sluice-seams` gains a trait beside `Deliveries`, and like it no
sixth seam: what the host reads of its drives' stores.

```rust
pub trait Approvals {
    /// The member ids whose approvals of `artifact`, a full commit id,
    /// in `drive`'s store the reader verified: each signed with a key
    /// that the host's copy of the ledger holds for its approver. Fails,
    /// saying why, where it cannot read them.
    fn approvers(&self, drive: &str, artifact: &str) -> Result<Vec<String>>;
}
```

The reader verifies each signature; the core checks each approver
against the branch's `approvers`. `Seams` gains `approvals`.

`NoApprovals` is the binding of a host that reads no approvals. Each call
fails with `this host reads no approvals`, so a manual branch's round on
it holds (D4) and `sluice status` says why. `crates/sluice/src/profiles/mod.rs`
binds it for every process. `crates/sluice-fakes` gains `FakeApprovals`,
which a test scripts with each drive's approvals of each artifact, or a
read that fails.

The reader of Rollway's store binds here with no change to the core. It
opens Rollway's store for a read and shuts it, as a Rollway command does
(`a-rollway-command-opens-its-store-only-to-read-or-write-it`).

Not taken:

- Answering `NoApprovals` with no approvers. Every submission then
  waits with no word of why, and a member who approved in Rollway reads
  a wait for an approval that they gave.

### D6. `sluice status` says which head waits, and why approvals are unread

`Status` gains `awaiting_approval`, a list of `{submission, artifact,
approvers}`, `artifact` the full head and `approvers` the branch's
list, and `approvals_unread`, the words of a read that failed. Where the
read failed, `awaiting_approval` lists each queued submission. The text
says, of each, `#4 waits for an approval of abc1234 by one of
member-7f3a, member-91c2`, or `by a member of the drive` where the
branch names none, and, under the branch,
`the approvals could not be read: <why>`. `Sluice::status` reads the
approvals through the same `Approvals` as the round.

### D7. The documentation spells the gate's words

The site's configuration reference replaces its `required` section with
`require`, and adds `policy` and `approvers`, each with what it does
and the warning for `required`. Every guide and example that shows a
policy, the plugin's setup skill and its four example policies, and
`docs/examples` spell `require`.

## Risks / Trade-offs

- [A manual branch never lands while the host binds `NoApprovals`] →
  No repository's file sets `policy = "manual"` until a reader is bound.
  `sluice status` says the host reads no approvals.
- [A host's sluice before this change refuses a file that writes
  `require`] → This repository's file and every other one keep
  `required` in this change (Migration Plan).
- [A read of approvals at each round costs each round of a manual
  branch one read for each queued head] → An auto branch reads none.
  The reader opens the drive's store once a round for every head it
  reads.
- [The warning for `required` shows on every repository's status until
  its file changes] → It names the key and the word to write, and the
  rename is one line.

## Migration Plan

This change lands with every repository's file as it is. Once every
host that lands on a repository runs a sluice that reads `require`, a
chore in that repository renames `required` to `require` in its
`.config/sluice.toml`. The rename lands through the gate that the file
holds before it, which reads it with the warning. This repository's own
file and `sluices_own_policy_reads` change in that chore here. Rolling
back sluice before a repository's chore lands needs nothing; after it,
the older sluice refuses that repository's file until the chore is
reverted.
