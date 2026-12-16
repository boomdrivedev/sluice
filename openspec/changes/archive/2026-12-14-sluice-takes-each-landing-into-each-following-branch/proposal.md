## Why

A branch that sluice made from another, a bolt made from `main` above
all, falls behind its base with each landing there, and nothing brings
the base in but an agent's fix or a caller's ask. On 2026-12-13 and
2026-12-14, four bolts of boomdrive-cloud waited on a person after
their fixes were spent on main's drift. The person decided that sluice
takes each landing on a base into each branch that follows it
(`sluice-takes-each-landing-into-each-branch-that-follows-its-base@19c074ecf19a`,
which amends the version the brief names, `@e931cf8ee889`, and keeps
its statement), and the count of remote calls holds that work to the
landing's own act
(`a-host-fetches-only-for-an-act-even-under-load@19964faff924`).

## What Changes

- `sluice branch create <branch> --from <base>` records `<base>` in the
  new branch's records, as the branch it was made from. A branch so
  made follows that base. A branch's policy can say it follows no base
  with `follow_base = false` in its `[branches."<pattern>"]` table.
  `sluice status <branch> --json` gives `follows`, the base the branch
  follows, where it follows one.
- After each landing on a base, sluice takes the base's new revision
  into each branch that follows it, in the landing's own round: one
  submission by name of `<base>` to each following branch, at the
  revision the landing made. The takes are owed in the base's records
  in the write that records the landing, so a round that stops before
  writing them writes them at the base's next round.
- A take asks no remote. The base's revision is the landing's own, and
  each following branch's revision is its records' last landing. The
  following branch's rounds form, test and land the take through its
  own chain and gate, with no agent, and ask no remote for it. The
  take's landing push is leased on the revision its records hold. Only
  a refused lease asks the remote, once, and the take is formed again
  on what the ask brought.
- Each following branch holds at most one take under test and at most
  one take waiting. A newer landing on the base withdraws the waiting
  take as a resubmission and puts its own in its place.
- No take is made into a branch whose revision the base's new revision
  already contains. A take waits while the branch's own submission to
  its base is in the base's chain. When that submission lands, the take
  is withdrawn, so a branch that landed into its base is never moved
  past it.
- A take that conflicts or is blamed stays in the following branch's
  records as that branch's own work, delivered to no one, read by the
  branch's reader as any submission by name is.
- A take's runs are combination runs under the host's bound.
- The suite counts a landing's remote calls with takes on, in
  `core:count` and in the host's count under load (`cli:count`), which
  every branch's gate runs.
- The site's command and configuration references and the setup skill
  say what a following branch is and how its policy opts out.

Out of scope, each waiting on its own later change or on nothing:

- A branch made before this change has no record of its base, so it
  follows none. No later change backfills it: bolts made before it are
  taken in by hand until they land, and every branch made after it
  follows its base.
- flume's reading of takes is already the accepted
  `a-base-place-takes-its-base-in-through-the-merge-queue-at-its-callers-ask@9904332e84d8`;
  flume reads sluice's takes as it reads a caller's, and needs no
  change here.
- A take under test when its branch's own work is submitted to the
  base. flume refuses that submit while a take is open
  (`a-base-place-takes-its-base-in-through-the-merge-queue-at-its-callers-ask@9904332e84d8`);
  sluice refusing it for every caller waits on a later change, if one
  is asked for.
- A caller's own take, `sluice submit <branch> --head <base>`, keeps the
  resubmission rule of every submission by name.

## Capabilities

### New Capabilities

- `following-branches`: which branch follows which base, and how its
  policy opts out; the take each landing on a base makes into each
  following branch, owed in the base's records and asking no remote;
  how a following branch's rounds form, test and land a take, its lease
  and its one ask on a refused lease; the bound of one take under test
  and one waiting; the branch that its base contains; a take's outcome
  as the branch's own work; and the count of a landing's remote calls
  with takes on.

### Modified Capabilities

None.

## Impact

- `crates/sluice-core/src/records.rs`: a branch's records gain the
  branch it was made from, and a base's records gain the takes it owes.
- `crates/sluice-core/src/branches.rs`: `make_branch` records the base.
- `crates/sluice-core/src/policy.rs`: `follow_base` in a branch's
  table.
- `crates/sluice-core/src/step.rs`: a confirmed landing owes and writes
  its takes; a round forms and lands a take with no ask, and asks once
  on a refused lease; the bound of takes on a branch; the wait on the
  branch's own submission to its base.
- `crates/sluice-core/src/ops.rs`: a take written as a submission by
  name of the base; `follows` in the status document.
- `crates/sluice/src/host_process/tasks.rs`: the count under load with a
  following branch.
- `crates/sluice-core/moon.yml`, `crates/sluice/moon.yml`: the count
  tasks' filters name the new counts.
- Site: `site/src/content/docs/reference/commands.md` and
  `site/src/content/docs/reference/configuration.md`. Plugin:
  `plugins/sluice/skills/setting-up-sluice/SKILL.md`.
- flume needs no change. Each landing on a base with following branches
  runs one gate on each of them, bounded by one take under test on
  each.
