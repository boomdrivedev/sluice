## Context

See proposal.md for why. The decision is
`sluice-takes-each-landing-into-each-branch-that-follows-its-base@19c074ecf19a`;
its budget of remote calls is
`sluice-host-alone-fetches-and-only-when-an-act-asks@bc314639bc63` and
`a-host-fetches-only-for-an-act-even-under-load@19964faff924`.

What sluice has now:

- `Sluice::make_branch` (`crates/sluice-core/src/branches.rs`) makes a
  branch at another's revision and records only that revision as the
  branch's `landed` (`sluice-makes-a-branch-only-from-a-branch-it-lands-on@ab81ea70c0c1`).
  Nothing records which branch it was made from.
- A submission by name (`SubmitHead::Branch`, `crates/sluice-core/src/ops.rs`)
  records `from.head` and `from.worktree` as the branch submitted, is
  delivered by nothing, and is read from records. flume's read-taken
  reads a base place's take as the newest submission to its branch whose
  `from.head` is the base
  (`a-base-place-takes-its-base-in-through-the-merge-queue-at-its-callers-ask@9904332e84d8`).
  The submit path reads the head with `branch.fetch`, which asks the
  remote.
- A round (`crates/sluice-core/src/step.rs`) asks the branch's remote
  in `decide` before it writes a combination the records lack or a
  landing, and again in `perform_landing` before the push. The push is
  `branch.move_to(branch, from, to)`, leased on `from`. A push the remote
  refuses for a branch found elsewhere (`Moved::Elsewhere`) puts the
  landing's submissions back in the queue.
- A landing is confirmed in one `update` of the base's records, in
  `perform_landing`'s `Moved::Moved` arm. Writes of a branch's records
  are all or nothing from the version read, with no lock needed by a
  writer of another branch's records.
- `core:count` (`crates/sluice-core/moon.yml`) and `cli:count`
  (`crates/sluice/moon.yml`) are the gate's counts of remote calls; the
  fakes count asks and fetches (`World::fetches`, `World::calls`) and
  pushes (`World::moves`).

## Goals / Non-Goals

**Goals:**

- A take is written in the landing's own round, from what the host
  already holds, and is never lost to a round that stops.
- A following branch's rounds form, test and land a take with no ask,
  and ask once only where its lease is refused.
- No take moves a branch past a base that already holds it.

**Non-Goals:**

- A change to flume. flume reads the takes as it reads a caller's.
- A new kind of record for a take. A take is a submission by name.
- Any ordering of the bolts on main beyond main's one chain: a bolt that
  conflicts with the bolt landed before it goes back to its fix, and the
  next take keeps it current.

## Decisions

### 1. A branch's records name the branch it was made from

`make_branch` writes `made_from: <from>` into the new branch's records
in the write that sets its `landed`. A branch follows `made_from` unless
the rules for it, at its revision as the host holds it, give
`follow_base = false` (`Rules::follow_base`, default `true`, parsed from
`RulesForm` beside `batch`). The status document gains `follows`, the
base where the branch follows one.

- Not taken: the policy naming each branch's base. A table's pattern,
  `bolt/*`, cannot name the base of one bolt made from another bolt, and
  the decision says the branch follows the branch sluice made it from.
- Not taken: a list of followers in the base's records. Making a branch
  would write a second branch's records under another branch's lock, and
  a landing reads every branch's records with no fetch at little cost.

### 2. A take is a submission by name of the base

A take is written into the following branch's records as the record a
submission by name of `<base>` writes: `from.head`, `from.worktree` and
`from.agent` `<base>`, `from.host` this host, no path and no session,
its head the landing's revision, its number from `allocate_id`. It is
written by a writer of its own in sluice-core, not through `submit`,
since `submit` reads its head with a fetch. On a following branch, the
round treats as a take every submission by name of the base the branch
follows, sluice's or a caller's, so one rule bounds both.

- Not taken: a record kind of its own. flume, `sluice status`, `sluice
  wait` and the inbox already read a submission by name, and the
  decision has the branch's reader read the take as the branch's work.

### 3. The landing owes its takes in the base's records

Before the confirming `update`, the round lists the following branches:
each branch in `State::branches` whose records name the base as
`made_from`, that the host holds (`branch.held`), whose rules do not
give `follow_base = false`, and whose records' `landed` the landing's
revision does not contain. The confirming `update` writes them as the
base's `owed_takes`, each `{branch, head}`. After the write, the round
writes each take into its branch's records and then drops it from
`owed_takes`. Any later round of the base writes what is still owed
before it decides. A take already in its branch's records with that head
is dropped from `owed_takes` and not written again.

- Not taken: writing the takes after the landing with nothing owed. A
  round that stopped between would leave a bolt behind until the base's
  next landing, which may be days away.
- Not taken: one write of both branches. Records are written one branch
  at a time, all or nothing from the version read.

### 4. A round asks no remote for a take

In `decide`, a write is an act needing an ask only where a new
combination or the landing holds a submission that is not a take. In
`perform_landing`, a landing of takes alone pushes with no ask first,
leased on the revision the take was formed on: the branch as the host
holds it, which after sluice's own landing is the records' `landed`.
On `Moved::Elsewhere` for such a landing, the round asks the branch's
remote once (`branch.ask`) after putting the take back in the queue, so
the next round forms it on what the ask brought, and a revision that
lacks `landed` holds the branch as any read does
(`a-round-forms-nothing-on-a-revision-that-lacks-the-last-landing@1f133204aa5e`).
The base's revision is the landing's own commit, which the host holds,
so forming a take fetches no head.

### 5. One take under test, one waiting

When it chooses the chain, the round forms no combination for a take
while another take of the same base is ahead of it in the queue, and
marks it `waiting`. The take writer, finding a take of the base that is
queued or waiting and in no combination, withdraws it `by`
`resubmission` in the same write that adds the new take, and leaves a
take under test as it is.

### 6. No take into a branch its base holds

No take is owed where the landing's revision contains the following
branch's `landed`. A bolt that landed into main holds nothing main
lacks. A take would add a merge commit that main never holds, and
`sluice branch delete <bolt> --into main` would then refuse it as not
landed, at every later landing too. A bolt made from main with no
landing of its own has nothing to take either. It takes main in with
the first landing on main after its own first landing.

- Not taken: taking anyway, which moves a landed bolt past main.
- Not taken: moving the branch to the base's revision with no
  combination, which the decision's "through each one's own chain and
  gate" rules out.

### 7. A take waits while its branch is submitted to its base

When it chooses the chain, the round of a following branch reads the
base's records as the host holds them. While a submission to the base
whose work is the branch, by name or from a worktree on it, is not out
of the base's queue, it marks each take `waiting` and forms none. When
the base lands that submission, its landing withdraws each take still
queued or waiting on the branch `by` `landing`. By decision 6, the
landing owes the branch no new take.

- Not taken: forming the take anyway. It would land on the bolt while
  the bolt's own submission to main is under test of an older head, so
  the bolt would never be contained in main.
- Not taken: refusing a submit of the branch to its base while a take
  is under test. flume refuses it for its places, and sluice refusing
  it for every caller waits on a later change.

### 8. The counts

`core:count` gains two tests over the fakes in `step.rs`'s tests:
`a_landing_with_takes_on_asks_only_for_itself` (main and three bolts on
`origin`, each with a landing of its own, a landing on main and each
take landed: the asks and fetches are the landing's own, and four moves)
and `a_take_whose_lease_is_refused_asks_once` (one bolt moved on the
remote before its take's push: one more ask and one more move). Both are
named in `core:count`'s filter. `cli:count`'s
`under_load_a_repository_asks_its_remote_only_for_an_act` gains a bolt
made from `main` with a landing of its own before the load. After the
landing on main at its end, the bolt's take lands with no call of the
remote beyond the landing's.

### 9. Branches made before this change

Their records hold no `made_from`, so they follow no base. No backfill
and no command to set a base: bolts live days, and those standing now
are taken in by hand until they land.

## Risks / Trade-offs

- [Each landing on a base runs one gate for each following branch] →
  bounded by one take under test on each branch, and every take's runs
  are under the host's bound.
- [A landing reads every branch's records] → reads of records as the
  host holds them, with no fetch. A repository with many branches pays
  them once a landing.
- [Tests that make a branch with `make_branch` and then land on its
  base now see takes] → the apply stage updates each such assertion to
  the take that is now made, or gives the branch's policy
  `follow_base = false` where the test is about something else.
- [`follow_base` in a policy is refused by an older sluice, whose
  `RulesForm` denies unknown keys] → a repository sets it only once its
  hosts run this sluice; the configuration reference says so.
- [A take written into a branch whose records another host leads] →
  written as any submit from this host writes it, all or nothing from
  the version read. The lead forms it.

## Migration Plan

Nothing to migrate. A host that takes this sluice makes takes for the
branches it makes from then on. Rollback is the previous sluice, which
ignores `made_from` and `owed_takes` on read and leaves written takes in
the queues as plain submissions by name.
