## Why

sluice's CI decides whether to test a push to main by its head's
`Sluice-Tested` trailer. `Sluice-Tested` names a tested tree, not a
landing, and a landing beside the queue has none
(`a-landing-beside-names-its-own-verdict-passed-with-nothing-run`). So
CI builds and tests a landing beside again, as if it were a push made
by hand, and holds its release behind those runs.

The same read skipped crew's #81 (e259d0da), which sluice landed beside
the queue: crew's release job, run 49439048057, said "e259d0da... has
no Sluice-Tested trailer: no landing of sluice's, so nothing is
published". boomdrive-design ruled on 2026-12-15 that no tool or job
adds a trailer for this and no job parses "covered by", and that
whether a head landed is timber's to judge
(`publish-refuses-a-revision-that-has-not-landed`). sluice's CI asks
another question, whether to test a push that no landing made, and this
change answers that one alone.

## What Changes

- **CI tells a landing by its `Sluice-Result`.** The `landing` job reads
  the head commit's `Sluice-Result` trailer, which every landing writes,
  through the queue or beside it
  (`a-landing-writes-one-commit-per-entry-naming-its-work-and-its-verdict`),
  and gives its words as its output `result`. It reads no
  `Sluice-Tested`: no job needs the tested tree.
- **A landing is tested no more.** `build`, `fast`, `linux` and
  `conventional` run only where `result` is empty, and `binaries` goes
  on without them where it is not. A push with no `Sluice-Result` is
  built and tested whole before its release, as now.
- **`root:release` runs the job's step.** `check-release.sh` runs the
  `landing` job's script on three heads, a landing through the queue, a
  landing beside it with no `Sluice-Tested` and a push made by hand, and
  holds each test job and `binaries` to the step's result.
- **The workflow's comments say what a landing carries** through the
  queue and beside it.

## Capabilities

### New Capabilities

None.

### Modified Capabilities

- `release-version`: CI tells a push to main that a landing made by
  its head's `Sluice-Result`, tests it no more, and tests whole a push
  with none.

## Out of scope

- **Publishing.** Whether a landing is published is timber's to judge,
  and a publish job moves to `boomdrivedev/timber-action`'s push mode
  (`timber-action-publishes-and-follows-a-push-of-the-default-branch@97fbc40fe1fa`,
  proposed) once the person accepts it and the action is released.
  sluice's CI publishes nothing to timber today; this change waits on
  neither.
- **crew's release job and Boomdrive's publish job,** which read
  `Sluice-Tested` to decide a publish. They are their repositories' own
  work under the same ruling.
- **sluice's landing commits.** sluice writes no new trailer, and a
  landing beside still writes no `Sluice-Tested`.

## Impact

- `.github/workflows/ci.yml`: the `landing` job, the conditions of
  `build`, `fast`, `linux`, `conventional` and `binaries`, and the
  comments of the workflow and those jobs.
- `check-release.sh`, and `moon.yml`'s `root:release` comment and
  inputs, which now name `tests/git-fence.sh` and its configuration.
- Claims: `a-landing-beside-names-its-own-verdict-passed-with-nothing-run`,
  `a-landing-commit-holds-the-tested-tree`,
  `a-landing-writes-one-commit-per-entry-naming-its-work-and-its-verdict`,
  `work-no-required-check-reads-lands-beside-the-chain`; one new
  decision proposed to Boom (tasks 2.1).

## Touches

```
.github/workflows/ci.yml
check-release.sh
moon.yml
openspec/changes/ci-tells-a-landing-by-its-sluice-result/**
openspec/specs/release-version/spec.md
```
