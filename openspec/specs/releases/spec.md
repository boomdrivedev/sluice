# releases Specification

## Purpose
How a landing of `main` becomes a release of sluice and of its site:
main's gate builds each archive on sluice's Actions pool, the pool pushes
each build's cache entry to timber's store, timber's policy names the
components and what accepts a version, timber's one workflow publishes
and follows each landing, the GitHub release and the site's Worker
follow `beta`, and `.github/workflows` holds the pool's two workflows
and timber's alone.

## Requirements

### Requirement: sluice and its site are the components of timber's policy

`.config/timber.toml` SHALL declare two components: `sluice`, prefix `v`,
whose outputs are `sluice-x86_64-linux.tar.gz`,
`sluice-aarch64-linux.tar.gz` and `sluice-aarch64-darwin.tar.gz`, each
made by `cli:dist-<system>`; and `site`, prefix `site-v`, whose output
is `sluice-site.tar.gz`, made by `site:archive`. Each output SHALL be packed as `file`, and each
component's paths SHALL be its tasks' inputs. `root:release` SHALL fail
naming each break of these.

#### Scenario: The tree as it lands

- **WHEN** `root:release` reads `.config/timber.toml` and the tasks of
  `cli` and `site`
- **THEN** it passes: each output's task is a task of its project, and
  each of its inputs is among its component's paths

#### Scenario: A task that moon lacks

- **WHEN** `[build.outputs."sluice-x86_64-linux.tar.gz"]` names
  `task = "cli:dist-x86-linux"`
- **THEN** `root:release` fails, naming the output and the task
  ("a task moon lacks" in `check-release-cases.sh`)

#### Scenario: An input outside the component

- **WHEN** a dist task reads `schema/**` and the component's paths leave
  it out
- **THEN** `root:release` fails, naming the task and `schema/**`

#### Scenario: An input outside the site

- **WHEN** `site:archive` reads `docs/diagrams/sluice.py` and the site's
  paths leave it out
- **THEN** `root:release` fails, naming the task, the diagram and the
  component `site`

#### Scenario: An unknown archive among the outputs

- **WHEN** the component's outputs name `sluice-x86_64-darwin.tar.gz`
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

#### Scenario: A Linux binary that asks for an interpreter

- **WHEN** `readelf -l` names a program interpreter for the `wt-submit`
  that `dist.sh` built for `x86_64-linux`
- **THEN** it fails with `wt-submit for x86_64-linux asks for a program
  interpreter, where a Linux archive's binary is static`, and packs
  nothing

### Requirement: A macOS archive links only the system's libraries

`cli:dist-aarch64-darwin` SHALL link `sluice` and `wt-submit` by Apple's
toolchain against the SDK that xcode-select names, never by a shell's
compiler, SDK or link flags, so that each links no library outside
`/usr/lib` and `/System` and runs on a Mac with no Nix
(`every-family-tool-has-a-command-line-for-each-system-and-a-site@1c08e84c50cd`).
It SHALL fail naming each binary and each library outside them, in the
words of timber's `dist.sh`, and pack nothing.

#### Scenario: A macOS build in a devenv shell

- **WHEN** `dist.sh` runs for `aarch64-darwin` in a devenv shell, whose
  `SDKROOT` and `DEVELOPER_DIR` name Nix's SDK, whose `cc` is Nix's
  clang wrapper and whose `NIX_LDFLAGS` put Nix's libiconv on the link
  line
- **THEN** cargo runs with `/usr/bin/cc` as its linker and its C
  compiler, `/usr/bin/c++` and `/usr/bin/ar`, and with no `SDKROOT`,
  `DEVELOPER_DIR`, `MACOSX_DEPLOYMENT_TARGET` or `NIX_LDFLAGS`
  ("a_macos_build_links_with_apples_toolchain_and_not_the_shells" in
  `crates/sluice/tests/dist.rs`)

#### Scenario: A macOS binary that links a Nix library

- **WHEN** `otool -L` names
  `/nix/store/…-libiconv-115.100.1/lib/libiconv.2.dylib` for the
  `sluice` that `dist.sh` built for `aarch64-darwin`
- **THEN** it fails with `sluice for aarch64-darwin links
  /nix/store/…/libiconv.2.dylib where a macOS archive's binary links
  only the system's libraries, under /usr/lib and /System`, and packs
  nothing

### Requirement: Every gate requires the archives, built on the pool

Every branch's gate, `main`'s and each bolt's, SHALL require each
archive's `cli:dist-<system>` on its own system, `linux-x64`,
`linux-arm64` or, for the macOS archive, `pool-macos-arm64`, the pool's
Mac, and `site:archive` on `linux-x64`, which only the pool has runners
for and deneb's signer does not claim, and SHALL trust `forge`
(`a-bolts-merge-builds-the-same-files-as-a-merge-into-main@5ae057099787`).
`main` SHALL run `#check-static` and `#check-fast` on `macos-arm64`, and
require no dist task whose archive the release does not publish.

#### Scenario: The policy

- **WHEN** `root:release` reads `.config/sluice.toml`
- **THEN** `main` and `bolt/*` each require each output's task, the
  site's among them, on a system that `[pools.forge]` has a runner for
  and that `[signers.sessions]` does not claim, and each trusts `forge`

#### Scenario: A bolt's gate without an archive

- **WHEN** `bolt/*` requires no `site:archive`
- **THEN** `root:release` fails, naming `bolt/*`, `site:archive` and
  `sluice-site.tar.gz`

#### Scenario: A bolt's archive on no system of its own

- **WHEN** `bolt/*` sends `cli:dist-x86_64-linux` to no system of its own
- **THEN** `root:release` fails, naming `bolt/*`,
  `cli:dist-x86_64-linux` and `linux-x64`

#### Scenario: A bolt's gate that trusts no forge

- **WHEN** `bolt/*` trusts `sessions` alone
- **THEN** `root:release` fails, naming `bolt/*` and `forge`

#### Scenario: A dist task deneb could take

- **WHEN** `[signers.sessions]` claims every system
- **THEN** `root:release` fails, naming `sessions` and `linux-x64`

#### Scenario: The macOS archive on deneb's system

- **WHEN** `main` sends `cli:dist-aarch64-darwin` to `macos-arm64`,
  which is deneb
- **THEN** `root:release` fails, naming `main`,
  `cli:dist-aarch64-darwin` and `pool-macos-arm64`

#### Scenario: A bolt's gate without the macOS archive

- **WHEN** `bolt/*` requires no `cli:dist-aarch64-darwin`
- **THEN** `root:release` fails, naming `bolt/*`,
  `cli:dist-aarch64-darwin` and `sluice-aarch64-darwin.tar.gz`

#### Scenario: An unpublished archive in main's gate

- **WHEN** `main` requires `cli:dist-x86_64-darwin`
- **THEN** `root:release` fails, naming it as a task whose archive the
  release does not publish

### Requirement: Main's gate builds the flake's package on its hosts

`main` SHALL require `nix:build`, which builds the flake's package for
the host's system and runs its `sluice`, on its hosts alone, on a
system the pool has no runner for: no pool's setup installs Nix
(`nix-is-installed-on-a-github-hosted-runner-only-to-build-nix-packages@0d6f717edaec`).
`root:release` SHALL fail where main requires no `nix:build`, or where
the pool has a runner for its system.

#### Scenario: The policy as it lands

- **WHEN** `root:release` reads `.config/sluice.toml`
- **THEN** `main` requires `nix:build` on `macos-arm64`, which
  `[pools.forge]` has no runner for

#### Scenario: The flake's package on the pool

- **WHEN** `[pools.forge]` gives `macos-arm64` a runner
- **THEN** `root:release` fails, naming the pool, `macos-arm64` and
  `nix:build`

### Requirement: The pool's checks job pushes each archive's cache entry

The checks job of sluice's pool SHALL push the cache entries of each build
that its checks left, by the repository's own step after the checks,
`boomdrivedev/timber-action/push`, given the checkout that sluice's
action names. Each archive's cache entry is then in timber's store
before the landing, for the publish to take
(`a-publish-with-verdicts-asks-the-build-seam-for-nothing@46d5e8f58815`,
`timbers-action-pushes-a-checks-jobs-cache-entries@537375c8d33a`).

#### Scenario: The checks job's own steps

- **WHEN** `root:release` reads `.github/workflows/sluice.yml`
- **THEN** its checks job's own steps run `boomdrivedev/timber-action/push`
  with `checkout: ${{ steps.sluice.outputs.checkout }}`

#### Scenario: A push of another checkout

- **WHEN** the push step is given `checkout: .`
- **THEN** `root:release` fails, saying that the push is given no
  checkout of sluice's action

### Requirement: A version is accepted on the pool's verdicts of the archives

`.config/timber.toml`'s `[acceptance]` SHALL require main's provenance
of every artifact and a verdict of each archive's task by `forge`, the
workflow identity of `.github/workflows/sluice.yml` on `main`, which
claims only those verdicts. `main`, the workflow identity of
`.github/workflows/timber.yml` on `main`, SHALL claim provenance and
promotions and no verdict. main's provenance tells each archive's
output, so each is asked its own task's verdict alone.

#### Scenario: The acceptance

- **WHEN** `root:release` reads both policies
- **THEN** `[acceptance]` requires main's provenance and a verdict of
  each output's task, `site:archive` among them, by `forge`, whose
  workflow and branch are those of sluice's `[signers.forge]`

#### Scenario: Another workflow as the verdicts' signer

- **WHEN** timber's `[signers.forge]` names `.github/workflows/ci.yml`
- **THEN** `root:release` fails, naming `forge` and both workflows

#### Scenario: An acceptance that asks no provenance

- **WHEN** timber's `[acceptance]` requires no provenance by `main`
- **THEN** `root:release` fails, saying that it requires no provenance
  by main

#### Scenario: Another workflow as main's signer

- **WHEN** timber's `[signers.main]` names `.github/workflows/ci.yml`
- **THEN** `root:release` fails, naming `main` and both workflows

### Requirement: timber's one workflow publishes and follows each landing

`.github/workflows/timber.yml`, which `timber init actions` writes, SHALL
run on each push of `main` and on the cloud's dispatch, in one job whose
one step is `boomdrivedev/timber-action`. It publishes the pushed commit
and follows each version it names, or applies the installation a
dispatch names. The job SHALL be granted `id-token: write`, and its runs
SHALL go one at a time, none cancelled
(`every-merge-and-each-deploy-runs-one-timber-workflow@9bd399a55c1e`).

#### Scenario: The workflow

- **WHEN** `root:release` reads `.github/workflows/timber.yml`
- **THEN** it runs on a push of `main`, its one job is `timber`, whose
  one step is `boomdrivedev/timber-action`, granted `id-token: write`,
  with `cancel-in-progress: false`

#### Scenario: A publish by steps of its own

- **WHEN** the job runs `timber follow` in a step of its own before
  timber's action
- **THEN** `root:release` fails, naming the job's two steps

#### Scenario: A second job

- **WHEN** `timber.yml` has a job `build` beside `timber`
- **THEN** `root:release` fails, naming both jobs

#### Scenario: A job without the identity

- **WHEN** the job is granted no `id-token: write`
- **THEN** `root:release` fails, naming the identity it signs with

### Requirement: The workflows are the pool's and timber's alone

`.github/workflows` SHALL hold `sluice.yml` and `sluice-pr.yml`, which
`sluice init actions` writes, and `timber.yml`, and no other file. No
workflow runs a check, builds a package or deploys a site by steps of
its own: the gate runs the checks and builds, and timber publishes and
applies. `root:release` SHALL fail naming each other file, and each of
the three that is missing
(`a-workflow-runs-the-repositorys-tasks-with-the-tools-the-tree-pins@4b443d003ef9`).

#### Scenario: The tree as it lands

- **WHEN** `root:release` reads `.github/workflows`
- **THEN** it holds `sluice.yml`, `sluice-pr.yml` and `timber.yml`, and
  `root:release` passes

#### Scenario: A fourth workflow

- **WHEN** a change adds `.github/workflows/ci.yml`
- **THEN** `root:release` fails, naming `ci.yml` and the three
  workflows the folder holds alone

#### Scenario: A workflow missing

- **WHEN** `.github/workflows/sluice-pr.yml` is removed
- **THEN** `root:release` fails, naming `sluice-pr.yml`

### Requirement: The GitHub release follows beta

`.config/timber.toml` SHALL declare the installation `github` of
`sluice`. It SHALL follow `beta`, be applied by GitHub Actions, and
target `github_release`, with the credential `sluice-releases` and the
two Linux archives and the macOS one as its assets. So each version that
`beta` takes, and each `stable` version after it, has the archives that
the pools download on Linux and on macOS, and that a person installs on
a Mac.

#### Scenario: The installation

- **WHEN** `root:release` reads `.config/timber.toml`
- **THEN** `github` names `channel = "beta"`, `runs = { ci =
  "github-actions" }`, and `target.github_release` with each output as
  an asset

### Requirement: The site's Worker follows beta

`.config/timber.toml` SHALL declare the installation `live` of `site`.
It SHALL follow `beta`, be applied by GitHub Actions with the setup
`proto`, and deploy the archive `sluice-site.tar.gz` through timber's
`cloudflare_workers`, with the credential `cloudflare-sites`, to the Worker that `site/wrangler.jsonc`
names, `sluice-site`, whose custom domain is `sluice.boomdrive.dev`
(`boomdrives-own-sites-deploy-to-cloudflare-workers-through-timber@239a34727949`).

#### Scenario: The installation

- **WHEN** `root:release` reads `.config/timber.toml`
- **THEN** `live` names `channel = "beta"`, `runs = { ci =
  "github-actions" }`, and `target.cloudflare_workers` alone, with
  `archive = "sluice-site.tar.gz"`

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

- **WHEN** `bolt/*` requires no `#check-fast`
- **THEN** `root:release` fails, naming `bolt/*` and `#check-fast`

#### Scenario: A slow tier in main's gate

- **WHEN** `main` requires `#check-e2e`
- **THEN** `root:release` fails, naming `main` and `#check-e2e`
