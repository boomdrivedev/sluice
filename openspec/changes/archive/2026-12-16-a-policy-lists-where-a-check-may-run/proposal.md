# Proposal

## Why

A policy can say which system a check runs on, but not whether it may
run on the branch's hosts or only in a pool. A repository that wants a
heavy check, such as a release build, kept off the machine its agents
work on has had one way to do that: a second name for the same system,
which only the pool's runners claim. One system then has two names, and
a reader of the policy cannot see why. The person chose the fix on
2026-12-15 (`a-policy-lists-where-a-check-may-run@45e88444965b`): a
policy's `[place]` lists, for a check, where it may run, and the lead
honours it when it gives a run to a host or a pool
(`a-pool-gets-a-run-only-when-no-live-host-has-room@1ae7e9f4251b`).

## What Changes

- A policy gains `[place]`: for a check, by its task, a pattern of
  tasks or its `#tag`, the list of places where it may run, each the
  name of a pool of the policy or `"hosts"` for the branch's hosts. A
  list that is empty, names a place the policy lacks, or names one
  twice is refused, naming `[place]` and the check.
- A check may run only where every `[place]` key that names it lets it.
  A check no key names may run anywhere: on a host first, then in the
  pools in the order the policy lists them. A required check that its
  keys leave no place is refused, naming the branch, the check and the
  keys.
- A combination opens one run per system and place: checks of one
  system whose places differ go into separate runs, so a host's checks
  and a pool's checks never wait on each other's place.
- A host claims a run only where every check of it may run on hosts. The
  lead gives a run only to a pool where every check of it may run, the
  first such pool in the policy's order, and gives a run whose checks
  may run only in pools to that pool at once, with no wait for a host.
- `sluice exec` runs only the required checks that may run on hosts,
  and says each it leaves out and where that check may run. A pull
  request's head run on the branch's pool on GitHub runs only the
  checks that may run in that pool.
- A check keeps its real system name: the site's reference and guides
  show `[place]`, never a second name for one system, as the way to keep
  a check off the hosts, and the `setting-up-sluice` skill gives
  `[place]`.

Out of scope:

- Refusing a policy that gives two names to one operating system and
  one architecture. Such a policy keeps reading as it does today: each
  name is a system, and a host is the first of its own by name. No later
  change is planned for it.
- Showing a run's places in `sluice status` or `sluice overview`. A run
  that no host or pool where its checks may run takes shows as waiting
  for an executor, as a run of a system no host runs does today. No
  later change is planned for it.

## Capabilities

### New Capabilities

- `check-places`: where a check may run, from the policy's `[place]`;
  how several keys combine; and that every run sluice starts, on a host,
  in a pool, in a worktree or on a pull request's head, holds only
  checks that may run there.

### Modified Capabilities

- `check-systems`: "A combination opens one run per system" becomes one
  run per system and place. "Every result records its system" is split
  in two, its meaning unchanged, its sentences on how a host names its
  system becoming "A host names its system alike on every result", so
  the spec this change writes passes strict validation.
- `run-claims`: "Runs go to standing hosts before pools" counts only the
  hosts and pools where a run's checks may run, and gives a run whose
  checks may run only in pools to its pool at once.
- `exec-checks`: `sluice exec` leaves out the required checks that may
  not run on hosts, and says so.

## Impact

- `crates/sluice-core/src/policy.rs`: `[place]` read and refused,
  carried on each branch's gate beside `[costs]`.
- `crates/sluice-core/src/step.rs`: the runs a combination opens, a
  host's claim, `takeable`, and the lead's choice of a pool.
- `crates/sluice-core/src/session.rs` and `crates/sluice/src/exec.rs`:
  the checks a worktree's run holds, and the words and `--json` field
  for the checks left out.
- `crates/sluice-core/src/step.rs` `start_head`, through
  `crates/sluice/src/job.rs`: the checks of a pull request's head run.
- No record, sign of life or event changes shape: a run's places are
  read from its checks and the policy at its combination's base.
- Site: `reference/configuration.md`, `reference/commands.md`,
  `guides/pools.md`, `guides/executors-and-systems.md`. Plugin: the
  `setting-up-sluice` skill.
- A policy that writes no `[place]` reads and runs as it does today.
