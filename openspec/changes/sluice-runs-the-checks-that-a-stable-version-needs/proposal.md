# Proposal

## Why

The heavy test layers have run nowhere since 2026-12-03, so a version can
become stable without them. They belong at stable's gate and not at a
merge (`main-lands-on-light-checks-and-stable-takes-the-heavy-testing@29da84185f79`),
and sluice, which runs and signs checks, has no way to run one for a version.
The person, 2026-12-22, wants "high-quality, slower, heavier tests when we
needed to (but only when we needed to ...)".

## What Changes

- **sluice tests a version for stable.** It asks timber which checks
  stable's gate names and which revision the version is, and runs each of
  those checks once at that revision, on the machines `[place]` gives.
- **`sluice versions check <version>`** asks for that test before a stable
  move, and `--wait` waits for its result. **`sluice versions`** lists each
  version's checks: passed, failed, running, or waiting and why.
- **Once a night** the host that leads the branch tests the newest version
  on beta, unless it was tested already. The versions between are skipped.
- **A check that passed for a version never runs again for it.** Asking again
  runs only the checks that have not passed.
- **A check no machine may run is named as waiting**, with why. It never
  times out into a result, and never reads as passed.
- **Each pass is signed and recorded** as any other result of sluice's is,
  under the version's own revision, where timber can read it. sluice moves no
  channel and writes nothing of timber's.
- **No merge runs these checks or waits for them.** They are in no branch's
  gate, count nothing toward `parallel`, and blame no submission.

Out of scope, and what each waits on:

- **timber counting these passes at a move.** Today timber counts a verdict
  only where the artifact's provenance carries it (its spec `move-checks`), so
  it does not count one signed after the publish. timber needs a change that
  reads, at the move, the signed run records under the version's revision.
  Until it lands, a stable gate that names a heavy check refuses every move.
- **Each tool's stable gate naming its heavy checks**, with `[place]` and
  `systems_for` putting them on the pool: one configuration chore each for
  sluice, timber and flume, after this change and timber's.
- **Asking from a card or from `timber promote`.** Whoever prepares a stable
  move runs `sluice versions check`; a caller that does it unasked is a change
  of that tool.
- **The heavy checks a critical path needs at a merge**, which wait for the
  unit that reads a change's risk tier.
- **Mending the tests that fail on their first run.** This change deletes and
  skips none.

## Capabilities

### New Capabilities

- `version-checks`: how sluice learns which checks a version needs before it
  becomes stable, when and where it runs them, how it records and shows them,
  and what never waits for them.

### Modified Capabilities

- `reader-tick`: the night's test is a timer beside the two that ask a remote,
  and itself asks none.

## Impact

- `crates/sluice-seams`: one new seam, the versions a repository publishes.
- `crates/sluice-core`: a version's test in the branch's records and log, and
  the round's step that starts, reads and ends its runs.
- `crates/sluice`: the profile that asks `timber`, the `sluice versions`
  commands, the night in the host process, and `sluice job`, which finds a
  claim on a version's run too.
- `crates/sluice-fakes`, `crates/sluice-conformance`: the seam's fake and the
  scenarios.
- The site's commands, state and pools pages, and the two sluice skills.
- No new key of `.config/sluice.toml`, no new crate dependency, and no change
  to the form of a signed record. A branch's records gain one field.
- `timber` must be on the path of `sluice host` in a repository that has
  `.config/timber.toml`. A repository without that file sees no change.
