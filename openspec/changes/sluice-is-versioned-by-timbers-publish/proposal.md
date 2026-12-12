# Proposal

## Why

`main`'s tree names `0.0.0`, and CI's release job writes the version
with `set-version.sh` into a commit off `main`, tags it, and builds the
binaries again. The accepted rules forbid each step: no file of a tree
carries a version, a version's tag names a commit that `main` landed, a
binary names its revision and its build, git-cliff names each version
in timber's publish, and a release commit holds only git-cliff's outputs
(design.md lists the claims). Without a version in the binary, the host
process's hand-over and the pools' download pin need one from elsewhere:
the ruling
`a-tool-reads-its-version-from-the-package-that-installed-it@41afd6e985c5`
says it comes from the package.

## What Changes

- **No file of the tree carries a version.** `Cargo.toml`'s workspace
  and each crate name none. The two Claude Code plugin manifests name
  none. The herdr manifest, whose `version` herdr requires, gives
  `unversioned`. `root:versions` holds the tree to this.
- **BREAKING** `sluice --version` prints `sluice revision <revision>,
  built by <compiler> for <target>`, timber's form, and no version.
- **A running sluice reads its version from its package**: the file
  `sluice.version` beside its executable. A sluice whose package names
  none has no version.
- **The flake's package names no version.** It gives its build the
  revision. `withVersion "<x.y.z>"` gives the same binaries with
  `sluice.version` beside them, for an installer that takes a version's
  tag.
- **A command's hello gives its version, its revision and its build.** A
  sluice of no version counts older than every version. It uses a host
  process as it is, asks none to hand over, ends none, and starts one
  only where `host/newest` names no version. The overview's
  `host_process` names the revision and the build.
- **The pools pin the version of the sluice that wrote them**, read from
  its package. `sluice init actions`, `sluice init codebuild` and
  `sluice pool check` refuse to run from a sluice of no version.
- **BREAKING** sluice releases nothing itself. CI's `version`,
  `binaries` and `release` jobs go, with `set-version.sh`,
  `next-version.sh`, `check-next-version.sh`, `check-release.sh` and the
  tasks `root:release` and `root:next-version`. `cliff.toml` stays for
  timber's publish and names no output, so sluice takes no release
  commit.
- The board reads a release only from a `sluice --version` line that
  names one. The setup skill reads a line that names a revision as a
  sluice newer than every release that names its version. The skill's
  release install writes the tag's version beside the binaries.

## Capabilities

### New Capabilities

- `versioning`: what sluice's tree, its binary and its packages say of
  sluice's version. The tree carries none, the binary names its revision
  and its build, a running sluice reads its version from its package,
  and timber's publish names and tags each version.

### Modified Capabilities

- `release-version`: retired. Each of its requirements describes the
  release that sluice's own CI made. `versioning` replaces them.
- `host-process`: a command's hello gives its version, revision and
  build. A sluice of no version counts older than every version. The
  overview's `host_process` names the revision and the build.
- `actions-pool`: `sluice init actions` refuses a sluice of no version.
- `codebuild-pool`: `sluice init codebuild` and `sluice pool check`
  refuse a sluice of no version.
- `plugin-board`: the board runs with a sluice whose `--version` names
  its revision.
- `plugin-setup`: the skill reads a `--version` that names a revision,
  and its release install writes the version.

## Impact

- Code: `crates/sluice` (a new `build.rs`, `--version`, the version that
  the package gives, the hello, `host/newest`, telemetry, `init`, `pool
  check`); `flake.nix` and `nix/tests`; `.github/workflows/ci.yml`; root
  scripts and `moon.yml`; `cliff.toml` and `devenv.nix` comments; the
  three plugin manifests; the board's release reading; the setup skill;
  `README.md` and the site's command and state pages.
- Clients: a host process of a release before this change reads the new
  hello as it reads any hello. The overview's `host_process.version` is
  null where the host process has no version.
- Other repositories: the Boomdrive set takes sluice through
  `withVersion`, with the version of its pin's tag. It writes that
  version into the herdr manifest it copies, since the tree's manifest
  says `unversioned`. That is the set's own change.

Out of scope: declaring sluice to timber, in `.config/timber.toml`, with
its component, its per-system binaries as outputs and its GitHub release
installation, and main's job that runs `timber publish` and
`timber follow`. Until that lands, sluice makes no release. The planner
decides whether that work joins this change or is a later change on
`bolt/sluice-is-released-by-timbers-publish`. The bolt does not land
until sluice releases through timber's publish.
