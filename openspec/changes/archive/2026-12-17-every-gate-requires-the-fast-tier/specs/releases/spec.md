## ADDED Requirements

### Requirement: Every gate requires the fast tier and no slow tier

Every branch's gate SHALL require `#check-static` and `#check-fast`, and
no gate SHALL require `#check-tools` or `#check-e2e`, which agents and
people run by hand with `sluice exec`
(`each-gate-requires-the-layers-that-the-changes-risk-tier-asks-for@635eacb32908`).
`root:release` SHALL fail naming each branch whose gate lacks either
tier or requires a slow one.

#### Scenario: The policy as it lands

- **WHEN** `root:release` reads `.config/sluice.toml`
- **THEN** `bolt/*` and `main` each require `#check-static` and
  `#check-fast`, and neither requires `#check-tools` or `#check-e2e`

#### Scenario: A bolt's gate without the fast tier

- **WHEN** `bolt/*` requires `#check-static` alone
- **THEN** `root:release` fails, naming `bolt/*` and `#check-fast`

#### Scenario: A slow tier in main's gate

- **WHEN** `main` requires `#check-e2e`
- **THEN** `root:release` fails, naming `main` and `#check-e2e`

## RENAMED Requirements

- FROM: `### Requirement: CI tests no landing again and tests whole a push no landing made`
- TO: `### Requirement: CI runs no check, and builds a push no landing made`

## MODIFIED Requirements

### Requirement: Main's gate requires the archives, built on the pool

`main` SHALL require `#check-static` and `#check-fast` on `macos-arm64`,
and each archive's `cli:dist-<system>` on its own system, `linux-x64` or
`linux-arm64`, which only the pool has runners for and deneb's signer,
claiming `macos-arm64` alone, does not claim. It SHALL require no dist
task whose archive the release does not publish. A bolt's gate SHALL
require none of them.

#### Scenario: The policy

- **WHEN** `root:release` reads `.config/sluice.toml`
- **THEN** `main` requires each output's task on a system that
  `[pools.forge]` has a runner for and that `[signers.sessions]` does not
  claim, and `bolt/*` requires none of them

#### Scenario: A dist task deneb could take

- **WHEN** `[signers.sessions]` claims every system
- **THEN** `root:release` fails, naming `sessions` and `linux-x64`

#### Scenario: A macOS archive in main's gate

- **WHEN** `main` requires `cli:dist-aarch64-darwin`
- **THEN** `root:release` fails, naming it as a task whose archive the
  release does not publish

### Requirement: The pool's run job pushes each archive's cache entry

The run job of sluice's pool SHALL push the cache entries of each build
that its checks left, by the repository's own step after the checks,
`boomdrivedev/timber-action/push`, given the checkout that sluice's
action names. Each archive's cache entry is then in timber's store
before the landing, for the publish to take
(`a-publish-with-verdicts-asks-the-build-seam-for-nothing@46d5e8f58815`,
`timbers-action-pushes-a-checks-jobs-cache-entries@537375c8d33a`).

#### Scenario: The run job's own steps

- **WHEN** `root:release` reads `.github/workflows/sluice.yml`
- **THEN** its run job's own steps run `boomdrivedev/timber-action/push`
  with `checkout: ${{ steps.sluice.outputs.checkout }}`

#### Scenario: A push of another checkout

- **WHEN** the push step is given `checkout: .`
- **THEN** `root:release` fails, saying that the push is given no
  checkout of sluice's action

### Requirement: Main's publish job publishes and follows each landing

On each push to `main` that a sluice landing made, `ci.yml`'s job
`publish` SHALL run one step, `boomdrivedev/timber-action`, which
publishes the pushed commit and then follows each version that it
names. It SHALL be the only job granted `id-token: write`, and SHALL run
no step of the build or its tests. The `publish` jobs SHALL run one at a
time, none in progress cancelled
(`mains-ci-job-runs-timber-follow-after-its-publish@5271b38ab406`).

#### Scenario: The workflow

- **WHEN** `root:release` reads `.github/workflows/ci.yml`
- **THEN** `publish` runs only on a push where the `landing` job's
  `result` is not empty, its one step is `boomdrivedev/timber-action`,
  and it is the one job with `id-token: write`
- **AND** its group allows one at a time, with `cancel-in-progress:
  false`

#### Scenario: A test job given the identity

- **WHEN** the `build` job is granted `id-token: write`
- **THEN** `root:release` fails, naming `build`

#### Scenario: A publish by steps of its own

- **WHEN** the `publish` job runs `timber follow` in a step of its own
  before timber's action
- **THEN** `root:release` fails, naming the publish's two steps

#### Scenario: A publish of a landing through the queue alone

- **WHEN** `publish` runs where the `landing` job found a
  `Sluice-Tested` trailer
- **THEN** `root:release` fails, naming `publish`

### Requirement: CI runs no check, and builds a push no landing made

CI SHALL tell a push to main that a landing made by the `Sluice-Result`
trailer of its head commit, through the queue or beside it, and SHALL
NOT read `Sluice-Tested` to tell one. A push whose head has a
`Sluice-Result` SHALL run no build, and goes on to its publish. A push
whose head has none SHALL have its flake built, and is not published.
No job of CI SHALL run a check, which the gate runs
(`sluices-ci-tells-a-landing-by-its-sluice-result@0a2b699855b8`).

#### Scenario: A landing through the queue

- **WHEN** `root:release` runs the `landing` job's step of
  `.github/workflows/ci.yml` on a head with `Sluice-Tested` and
  `Sluice-Result: passed (6 run, 1 replayed)`
- **THEN** the step's `result` is `passed (6 run, 1 replayed)`
- **AND** `build` runs only where `result` is empty, on a condition
  with no `||`

#### Scenario: A landing beside the queue

- **WHEN** `root:release` runs the step on a head with no
  `Sluice-Tested` and a `Sluice-Result` that opens `passed (0 run, 0
  replayed) beside the queue`
- **THEN** the step's `result` is that `Sluice-Result`'s words
- **AND** `publish` runs where `result` is not empty

#### Scenario: A push made by hand

- **WHEN** `root:release` runs the step on a head with no `Sluice-Result`
  and a `Co-Authored-By` trailer
- **THEN** the step's `result` is empty, so `build` runs, and `publish`
  does not

#### Scenario: A landing job that reads Sluice-Tested

- **WHEN** the `landing` job's step reads `Sluice-Tested` in place of
  `Sluice-Result`
- **THEN** `root:release` fails, naming the landing beside the queue

#### Scenario: A test job run for a landing too

- **WHEN** the `build` job's condition adds `|| always()`
- **THEN** `root:release` fails, naming `build` and its `||`

#### Scenario: A check run in CI

- **WHEN** `ci.yml` has a job `fast` that runs `devenv shell -- moon run
  ':#check-fast'`
- **THEN** `root:release` fails, naming `fast` as a job that runs a
  check
