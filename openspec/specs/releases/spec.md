# releases Specification

## Purpose
How a landing of `main` becomes a release of sluice: main's gate builds
each system's archive on sluice's Actions pool, the pool pushes each
build's cache entry to timber's store, timber's policy names the
component and what accepts a version, CI's `publish` job publishes and
follows each landing, and the GitHub release follows `beta`.

## Requirements

### Requirement: sluice is one component of timber's policy

`.config/timber.toml` SHALL declare one component, `sluice`, with the tag
prefix `v`. Its outputs SHALL be `sluice-x86_64-linux.tar.gz` and
`sluice-aarch64-linux.tar.gz` alone, each packed as `file` and made by
`cli:dist-<system>`. Its paths SHALL be the inputs of those tasks.
`root:release` SHALL fail where an output's task is no task of `cli`,
where a path that the tasks read is not among the component's paths, or
where the component names another output.

#### Scenario: The tree as it lands

- **WHEN** `root:release` reads `.config/timber.toml` and the tasks of
  `cli`
- **THEN** it passes: each output's task is a task of `cli`, and each of
  its inputs is among the component's paths

#### Scenario: A task that moon lacks

- **WHEN** `[build.outputs."sluice-x86_64-linux.tar.gz"]` names
  `task = "cli:dist-x86-linux"`
- **THEN** `root:release` fails, naming the output and the task
  ("a task moon lacks" in `check-release-cases.sh`)

#### Scenario: An input outside the component

- **WHEN** a dist task reads `schema/**` and the component's paths leave
  it out
- **THEN** `root:release` fails, naming the task and `schema/**`

#### Scenario: A macOS archive among the outputs

- **WHEN** the component's outputs name `sluice-aarch64-darwin.tar.gz`
- **THEN** `root:release` fails, naming it as none of the release's
  archives

### Requirement: Each archive is built on its own system

`cli:dist-<system>` SHALL build `sluice` and `wt-submit`, `--release
--locked`, for its system's target, with `cargo build` on macOS and
with `cargo zigbuild` on Linux, and pack them into
`sluice-<system>.tar.gz` as its moon output. The Linux binaries SHALL be
static, built against musl. Each task SHALL refuse to run on another
system, naming both. Each SHALL fail unless the binary it packed prints
its revision line.

#### Scenario: Another system

- **WHEN** `moon run cli:dist-x86_64-linux` runs on an Apple-silicon Mac
- **THEN** it exits non-zero, naming `x86_64-linux` and the host's
  system, and packs nothing

#### Scenario: A Linux archive

- **WHEN** `cli:dist-x86_64-linux` runs on an `x86_64` Linux runner that
  proto alone set up from `.prototools`
- **THEN** `sluice-x86_64-linux.tar.gz` holds `sluice` and `wt-submit`,
  each linked statically, and `sluice --version` prints its revision
  line

#### Scenario: An arm64 Linux archive

- **WHEN** `cli:dist-aarch64-linux` runs on an arm64 Linux runner that
  proto alone set up from `.prototools`
- **THEN** `sluice-aarch64-linux.tar.gz` holds `sluice` and `wt-submit`,
  each linked statically, and `sluice --version` prints its revision
  line

#### Scenario: The cargo command of each system

- **WHEN** `dist.sh` runs for `aarch64-linux` on an arm64 Linux host, and
  for `aarch64-darwin` on an Apple-silicon Mac
- **THEN** the first runs `cargo zigbuild --release --locked -p sluice
  --target aarch64-unknown-linux-musl`, giving cargo-zigbuild the zig
  that `zig env` names, and the second runs `cargo build --release
  --locked -p sluice --target aarch64-apple-darwin`, which asks nothing
  of zig, and each packs `sluice` and `wt-submit`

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

### Requirement: A version is accepted on the pool's verdicts of the archives

`.config/timber.toml`'s `[acceptance]` SHALL require main's provenance
of every artifact and a verdict of each `cli:dist-<system>` by the
signer `forge`, the workflow identity of `.github/workflows/sluice.yml`
on `main`, which claims only those verdicts. The signer `main`, the
workflow identity of `.github/workflows/ci.yml` on `main`, claims
provenance and promotions and no verdict. main's counted provenance
tells each archive's output, so each is asked its own task's verdict
alone.

#### Scenario: The acceptance

- **WHEN** `root:release` reads both policies
- **THEN** `[acceptance]` requires main's provenance and a verdict of
  each output's task by `forge`, whose workflow and branch are those of
  sluice's `[signers.forge]`

#### Scenario: Another workflow as the verdicts' signer

- **WHEN** timber's `[signers.forge]` names `.github/workflows/ci.yml`
- **THEN** `root:release` fails, naming `forge` and both workflows

#### Scenario: An acceptance that asks no provenance

- **WHEN** timber's `[acceptance]` requires no provenance by `main`
- **THEN** `root:release` fails, saying that it requires no provenance
  by main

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

### Requirement: The GitHub release follows beta

`.config/timber.toml` SHALL declare the installation `github` of
`sluice`. It SHALL follow `beta`, be applied by GitHub Actions, and
target `github_release`, with the credential `sluice-releases` and the
two Linux archives as its assets. So each version that `beta` takes, and
each `stable` version after it, has the archives that the pools download
on Linux.

#### Scenario: The installation

- **WHEN** `root:release` reads `.config/timber.toml`
- **THEN** `github` names `channel = "beta"`, `runs = { ci =
  "github-actions" }`, and `target.github_release` with each output as
  an asset

### Requirement: The Linux archives link with the zig that .prototools lists

`cli:dist-x86_64-linux` and `cli:dist-aarch64-linux` SHALL compile the
C code of sluice's crates and link each binary with the zig and the
cargo-zigbuild releases that `.prototools` lists, on a host and on a
pool set up by proto alike. Each SHALL fail, naming both releases and
building nothing, where the zig or the cargo-zigbuild it would run is
another release
(`the-linux-archives-build-with-zig-from-the-trees-pins@abbffdfad5ef`).

#### Scenario: A zig other than the one listed

- **WHEN** `.prototools` lists `zig = "0.17.1"`, and the zig that
  `dist.sh` would run for `x86_64-linux` answers `0.16.0`
- **THEN** it exits non-zero, naming `0.17.1` and `0.16.0`, runs no
  cargo, and packs nothing

#### Scenario: A cargo-zigbuild in cargo's home other than the one listed

- **WHEN** `PATH` holds the cargo-zigbuild release that `.prototools`
  lists, and cargo's home holds another release, which `cargo zigbuild`
  would run first
- **THEN** `dist.sh` exits non-zero, naming both releases, runs no
  cargo, and packs nothing

#### Scenario: The tools of a host that runs the gate

- **WHEN** `moon run root:toolchain` runs in the devenv shell
- **THEN** it says zig and cargo-zigbuild are the releases
  `.prototools` lists, and fails naming the tool where either is
  another release

### Requirement: The devenv shell gives no musl C compiler

The devenv shell SHALL give no C compiler, archiver or linker for a musl
target, so a host links a Linux archive with zig as a pool does. On
Linux, the shell SHALL give bindgen nixpkgs' libclang, as sluice's
package does
(`sluices-package-takes-bindgens-libclang-from-nixpkgs-on-linux-alone@7edf9966c4ff`),
and on macOS nothing for bindgen. On a pool set up by proto alone,
bindgen SHALL take the runner's libclang.

#### Scenario: A Linux host's shell

- **WHEN** the devenv shell is entered on an `x86_64` Linux host
- **THEN** it sets no `CC_x86_64_unknown_linux_musl`,
  `AR_x86_64_unknown_linux_musl` or
  `CARGO_TARGET_X86_64_UNKNOWN_LINUX_MUSL_LINKER`, and `LIBCLANG_PATH`
  names a libclang in the Nix store

#### Scenario: An Apple-silicon Mac's shell

- **WHEN** the devenv shell is entered on an Apple-silicon Mac
- **THEN** it sets no musl compiler, archiver or linker variable and no
  `LIBCLANG_PATH`

#### Scenario: A pool's machine

- **WHEN** `cli:dist-aarch64-linux` runs on an `ubuntu-24.04-arm` runner
  that proto alone set up
- **THEN** bindgen loads the runner's libclang, and the archive builds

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
