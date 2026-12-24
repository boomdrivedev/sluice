# Design

## Context

See proposal.md for the motivation. What the code does today:

- `setup` in `crates/sluice/src/job.rs` answers `sluice job setup`. It
  reads the policy and the pins at `base_of`, the branch's current
  revision, and reads no record.
- `pool_toolchain` in the same file reads the same policy for `sluice job
  run`, and `Entering` puts the setup's command in place of `[tests]
  toolchain`.
- `Policy::parse` refuses a whole policy for one setup that sluice does
  not know (`setups` in `crates/sluice-core/src/policy.rs`).
- `perform_dispatches` in `crates/sluice-core/src/step.rs` starts a
  claimed run's job, by the policy at the branch's revision.
- sluice's action runs `sluice job setup --branch <b>`, with `--claim`
  for a claimed run and nothing more for a pull request's head. It runs
  it in a clone whose `HEAD` is that head (`clonePlan` in the action's
  `clone.ts`).

Claims that bind this change:
`a-pool-names-the-setup-of-its-machines@6ba3a963658c`,
`a-branchs-gate-is-read-from-its-current-revision@53ce3bf5686b`,
`a-run-whose-gate-never-started-blames-no-one@37faf01a03a0` and
`a-tools-action-reads-the-policy-from-the-tool`. The change departs from
none, and it proposes no claim: the first two already state the rule.

## Goals / Non-Goals

**Goals:**

- One reading of a tree's setup, used by the host that leads, by `sluice
  job setup` and by `sluice job run`, so the three never disagree.

**Non-Goals:**

- A judgement of the tree's policy. The setup's reading refuses nothing
  else in the file.
- A stop before the job for a pull request's head. GitHub starts that job
  itself, so `sluice job setup` is the first that can say so.

## Decisions

### 1. Which part comes from which tree

| Read | From |
|---|---|
| which pool: its kind, signer and runners | the branch's current revision |
| the checks, limits, places, costs and `[tests]` | the branch's current revision |
| `[pools.<name>] setup` of the pool with that name | the tree under test |
| the version of each setup, such as `.prototools`' `proto` | the tree under test |

The tree under test is the combination of the run that the claim holds, a
landed revision for a check asked for there, or a pull request's head.
Only a pool of the kind `github` has a setup. For any other kind, nothing
is read from the tree, and the run keeps `[tests]` as now.

### 2. A narrow reader

`policy::setup_in(text, pool)` in `sluice-core` parses the file as TOML
and reads the one key `pools.<pool>.setup` through `setups`, which has
the list's rules and words already. A table with no `setup` gives none.
No table of that name is refused with "names no pool <pool>".

Not taken: `Policy::parse` of the tree's file. A key that this sluice
does not know, anywhere in the file, would then stop the run, though it
says nothing of the machine's tools. Whether a tree gives a readable gate
is the settings check's question
(`a-candidate-whose-tree-gives-no-readable-gate-fails-the-settings-check`).

`Sluice::setup_at(rev, pool)` in `sluice-core` reads the file of `rev`
and calls it. It answers the setups, or why they cannot be read, with the
revision: "the policy at <rev> names no pool github", "[pools.github]
setup names bun, which sluice does not know; …". No policy file is a why
too. A read that failed is an error, as in `policy_at`.

### 3. sluice job setup

`Setup` gains `--head <revision>`, which excludes `--claim`. The order:

1. The pool, from the branch's current revision, by `pool_on_github`, as
   now. A pool that the branch does not name is refused as now.
2. The tree. With `--claim`, the combination that `held_under` finds in
   the branch's records, fetched by its own ref as `claimed` does. No run
   under the claim: say so and exit 1. With `--head`, that revision. With
   neither, `Host::revision("HEAD")`.
3. The setups by `setup_at`, and their releases by `sluice_setup::resolve`
   with the same tree's files. A why goes to standard error and exits 1,
   with nothing on standard output, as now.

The default closes the pull request's case for the action as it is, and
`--head` is the same word that `run`, `sign` and `record` take.

Not taken: the branch's revision as the default. The action would go on
installing the branch's setup for a head, with nothing to show it.

Not taken: `--head` as required without `--claim`. The action's call for
a head would fail until the action passes it.

### 4. sluice job run

`pool_toolchain` takes the claim or the head, finds the tree as above and
enters its setups. It needs no default: `run` always has one of the two.
Where no run is held under the claim, it answers as now, and
`start_claimed` says why. Where the tree's setup cannot be read, the
command hands over `why`, "could not start: " and the words, through
`no_report`, and starts nothing. Where the tree of `run_job` has a `step`
beside `why` (the change named in the proposal), the step is `setup`.

`Entering` wraps the start alone, so the run is still given the branch's
checks, limits and runner settings.

### 5. The host that leads reads it before the job

In `perform_dispatches`, where the pool answers that no job of the claim
is there and before the launch, for a pool of the kind `github`:
`fetch_lacking` brings the combination, then `setup_at` reads it. On a
why, nothing is launched. In one write, under the same check of the claim
that a refused dispatch makes:

- the run ends with no outcome, for "could not start: " and the words, as
  a refused dispatch ends it (`with_none`, `end_run`), which counts
  toward no runs in a row and blames nobody
- `start_failures::note` keeps the fault under `pool/<pool>`, step
  `setup`

The operator is warned where the fault begins, in `not_started`'s words.
The round goes on: it does not fail, and other runs get their jobs.

`note` is called in the form that the branch holds. Where the other
change of this bolt is there already, it takes the run's system and the
queue's first combination, and the wait follows from it. Where it is not
yet, the entry is keyed by `pool/<pool>` alone, and that change adds the
rest when it lands.

The reading is of names alone. The version of a setup stays the job's to
refuse, by the sluice that installs it: the host's sluice can be older
than the action's and hold another release.

Not taken: a check in `launch_on_pools`, before the claim. The run would
stay open with no record of its own that says why.

Not taken: a failure of the submission. The claim has a run that could
not start blame no one. Its submitter withdraws it, as for work that
breaks the equipping.

## Risks / Trade-offs

- [A tree that renames the pool's table cannot run in the pool] → The
  claim's point 12 says so. The words name the pool, and
  `reference/configuration.md` says to add the new table first and remove
  the old one after it lands.
- [A check asked for at an old revision takes that revision's setup, and
  may fail to start] → The claim accepts it. The fault says which
  revision and why.
- [A submission names a setup that the branch did not ask for] → It names
  only a setup of sluice's list, by sluice's digest, and its tree already
  gives the commands that its checks run.
- [The host that leads is older than the setup that a tree names] → It
  refuses the name, as it would refuse that policy once landed. The words
  list the setups it knows, and a newer sluice on the host cures it.
- [Until the other change of this bolt is there, a tree that names an
  unknown setup is read again at each round, and its fault has no end] →
  No job starts, so each try costs one write. The bolt reaches `main`
  with both changes.
- [An older action installs an older sluice, which reads the branch] →
  Nothing changes for it until it installs a newer one.

## Migration Plan

Nothing to migrate in the records or the policy. Rolling back sluice, or
the action's version of it, brings the branch's reading back.
