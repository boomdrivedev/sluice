# Proposal

## Why

A pool's machine installs the setup that the branch's current revision
names, and then runs the checks of another tree. So the merge that
brings a setup is the one that cannot run. On 2026-12-23 an older branch
took in a `main` that names `setup = "proto"`, and 64 jobs in 27 minutes
ended with "could not start: proto install: could not be run".

Two accepted claims now say where the setup is read:
`a-pool-names-the-setup-of-its-machines@6ba3a963658c`, point 12, and
`a-branchs-gate-is-read-from-its-current-revision@53ce3bf5686b`.

## What Changes

- `sluice job setup` and `sluice job run` read `[pools.<name>] setup`,
  and the version of each setup, from the tree under test: the claimed
  run's combination, or a pull request's head.
- Everything else stays the branch's current revision's: the checks, the
  limits, and the pool's signer and runners. No submission changes the
  checks that judge it.
- `sluice job setup` takes `--head <revision>`. With neither `--claim`
  nor `--head` it reads the commit checked out in the folder it runs in.
  sluice's action checks out a pull request's head there, so a head's
  run gets the head's setup with no change to the action's code.
- Before the host that leads the branch starts a pool's job, it reads the
  setup that the combination names. Where the tree names a setup that
  sluice does not list, or names no such pool, no job starts. sluice
  keeps it as the queue's own fault, with the words, and blames nobody.

Out of scope:

- How a fault of a pool ends, how long the pool waits before the next
  try, and what `sluice wait` and `sluice status <n>` say of it. That is
  the change
  `a-pools-run-that-cannot-start-is-shown-and-tried-again-after-a-wait`,
  on the same bolt. The two land on the bolt in either order, and reach
  `main` together.
- The hand-over of a failed `sluice job setup` by sluice's action, which
  is the change `the-action-hands-over-why-a-setup-failed` in
  `boomdrivedev/sluice-action`.
- A pool's jobs run the sluice that sluice's action installs. So the new
  reading reaches a repository once `boomdrivedev/sluice-action` installs
  a version of sluice that has it, and the repository's policy and
  workflows name that action. That follows this change's release.
- The team's own image for a pool, which sluice does not read yet.
- `[tests] toolchain`, which stays the branch's.

## Capabilities

### New Capabilities

None.

### Modified Capabilities

- `actions-pool`: a pool's setup is read from the tree under test, and a
  tree whose setup sluice cannot read starts no job.

## Impact

- `crates/sluice-core`: `policy.rs`, `lib.rs`, `step.rs`.
- `crates/sluice`: `job.rs`, and `sluice job setup`'s arguments and help
  in `lib.rs`.
- The site's `reference/commands.md`, `reference/configuration.md` and
  `guides/pools.md`.
- `sluice job setup --claim` now needs a claim that holds a run. Its
  answer keeps its form, so sluice's action reads it as before.
