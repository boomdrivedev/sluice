# Proposal

## Why

Some checks are too slow to hold a merge and still belong to every merge. sluice
runs such a check at a landed commit only when somebody asks, and nobody asks at
each merge, so a team that leaves its forge's workflows loses the job that ran on
`main` after each push
(`the-policy-names-the-checks-that-run-after-each-merge@a2f57776ffc8`).

## What Changes

- **`after_merge` in a branch's table** lists checks by task or by `#tag`, as
  `require` does. Any `[branches."<pattern>"]` table can have it.
- **The host that leads the branch asks for the list** at the commit of each
  landing, by the ask that `sluice check` writes
  (`sluice-runs-named-checks-at-a-landed-revision-when-asked@0515e460ab50`).
  Landings that land together ask once, at the newest. A new lead writes the ask
  where it is missing.
- **No merge waits** for the list, and a failure of it blames no submission.
- **When merges come faster than the list runs**, each check that runs goes on to
  its end, and the list then runs at the newest merged commit. A check that still
  waits for a machine moves on to that commit.
- **`sluice check --status` has one more state**, `passed over`, with the commit
  that ran in its place.
- **`sluice status <branch>` shows the list**: where it stands at its newest
  commit, and each check that failed after a merge until it passes at a newer
  commit or the list no longer names it.
- **`sluice overview`, the board's `/sluice` pane and the herdr popup** show each
  of those failures under its branch, in the same words.
- **A name that no task has** stops no other check of the list, and the status
  names it.

```toml
# .config/sluice.toml
[branches.main]
require = ["#lint", "#unit"]              # before the merge
after_merge = ["#integration", "#e2e"]    # at the merged commit
```

The person reads the setting's draft documentation, in design.md, before the
change is built, and that reading settles the key's name and its words
(`a-settings-names-are-settled-on-its-draft-documentation@0a38fb85ae53`). Until
then the key is `after_merge`, the name in the accepted decision.

Out of scope:

- The capture of a failure in the drive's inbox. It binds boomdrive-cloud, whose
  own change reads the results from sluice's store
  (`a-check-that-fails-after-a-merge-reaches-the-drives-inbox@cbbaecea1138`).
- An `after_merge` in this repository's own policy, or in any other of the
  family's. This repository's slow tiers need a
  container engine, which no run of sluice's reaches here, so the list waits on
  the change that gives those tiers a machine.
- A schedule for checks too dear for each merge: whoever keeps the schedule runs
  `sluice check`.

## Capabilities

### New Capabilities

- `after-merge-checks`: the checks a branch's policy names to run after each
  merge, when and at which commit they are asked for, what becomes of a commit
  passed over, and how the branch's status shows them.

### Modified Capabilities

- `asked-checks`: a landing asks for the branch's own list; a check that only the
  list asked for moves on while it waits; a status can read `passed_over`.
- `overview`: a branch gives its checks after a merge.
- `plugin-board`: the pane shows a branch's failures after a merge.
- `herdr-status`: the popup and the dashboard show them too.

## Impact

- `crates/sluice-core`: the policy's reader, the asks of the branch's state
  machine and their events, the last step of a round, the answer of a check and
  the status of a branch.
- `crates/sluice`: what `sluice status`, `sluice overview` and `sluice check
  --status` print.
- `plugins/sluice-board` and `plugins/herdr`: the failures under a branch.
- **The published events do not change**: no new event, version, field or value's
  form. The list's ask is a `v8.CheckRequested` that gives `source_branch`, a
  field the schema has for a request that a newer one replaces, and that sluice
  has written as `null` until now.
- **One stored form of a host's own grows**: the document of a branch's state,
  which sluice makes from the events and keeps in its own database, gains optional
  fields. Design D8 names each. No table and no column changes.
- **The order to take it in.** An older sluice refuses a policy that has
  `after_merge`, as any key it does not know. So every computer that reads the
  branch's policy takes the new version first, and only then does a landing add
  the key. The configuration page and the setup skill give this order.
- The site's configuration, commands and state pages, and both skills.
