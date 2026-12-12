# Proposal

## Why

`main`'s tree names `0.0.0`, and CI's release job writes the version
with `set-version.sh` into a commit off `main`, tags it, and builds the
binaries again. The accepted rules forbid each step: no file of a tree
carries a version, a version's tag names a commit that `main` landed, a
binary names its revision and its build, git-cliff names each version
in timber's publish, and a release commit holds only git-cliff's outputs
(design.md lists the claims). So each landing of `main` is released by
timber's publish, from the archives that `main`'s gate built. Without a
version in the binary, the host process's hand-over and the pools'
download pin need one from elsewhere: the ruling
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
- **Main's gate builds the three archives.** `cli:dist-aarch64-darwin`,
  `cli:dist-x86_64-linux` and `cli:dist-aarch64-linux` each pack
  `sluice` and `wt-submit` for their system. `main` alone requires them,
  each on its system. All three run on sluice's own Actions pool on
  GitHub's runners, never on deneb. The pool's run job pushes each
  build's cache entry to timber's store.
- **timber's publish releases each landing.** `.config/timber.toml`
  declares the component `sluice` and its three archives, and accepts a
  version on the pool's verdicts of them. CI's new `publish` job runs
  `timber publish` and then `timber follow` on each landing of `main`.
  Its GitHub release follows `beta`.
- **BREAKING** sluice's CI makes no version, no tag and no release of its
  own. Its `version`, `binaries` and `release` jobs go, with
  `set-version.sh`, `next-version.sh` and `check-next-version.sh`.
  `root:release` now checks the release's wiring, and `root:next-version`
  goes. `cliff.toml` stays for timber's publish and names no output, so
  sluice takes no release commit.
- The board reads a release only from a `sluice --version` line that
  names one. The setup skill reads a line that names a revision as a
  sluice newer than every release that names its version. The skill's
  release install writes the tag's version beside the binaries.

## Capabilities

### New Capabilities

- `versioning`: what sluice's tree, its binary and its packages say of
  sluice's version. The tree carries none, the binary names its revision
  and its build, a running sluice reads its version from its package,
  and only timber's publish names, tags and releases a version.
- `releases`: how a landing of `main` becomes a release of sluice. Main's
  gate builds the archives on the pool, the pool pushes their cache
  entries, timber's policy names the component and what accepts a
  version, CI's `publish` job publishes and follows, and the GitHub
  release follows `beta`.

### Modified Capabilities

- `release-version`: retired. Each of its requirements describes the
  release that sluice's own CI made. `versioning` and `releases` replace
  them.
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
  check`, and the `cli:dist-<system>` tasks); `flake.nix` and
  `nix/tests`; `.github/workflows/ci.yml`, `sluice.yml` and
  `sluice-pr.yml`; `.config/sluice.toml` and a new
  `.config/timber.toml`; `rust-toolchain.toml` and `devenv.nix`; root
  scripts and `moon.yml`; `cliff.toml`; the three plugin manifests; the
  board's release reading; the setup skill; `README.md` and the site's
  pages.
- Clients: a host process of a release before this change reads the new
  hello as it reads any hello. The overview's `host_process.version` is
  null where the host process has no version.
- What must stand before the first publish. The planner orders them:
  - ops registers sluice with the drive, and sets the repository's
    variables for the store;
  - the pool's live trial, `sluices-actions-pool-is-proven-live`, has
    passed;
  - sluice's pool runs under the open executor with the policy's
    toolchain (`a-pools-runner-holds-the-sandbox-as-the-runs-own-machine@54ff29c383d8`);
  - for the GitHub release, timber's setup writes the job that applies
    an installation, with `boomdrivedev/timber-action`.
- Other repositories: the Boomdrive set takes sluice through
  `withVersion`, with the version of its pin's tag. It writes that
  version into the herdr manifest it copies, since the tree's manifest
  says `unversioned`. That is the set's own change. boom's, flume's and
  weir's changes of this name follow the same pattern of release.

Out of scope: `stable`'s policy. It stays as timber gives it, until a
change has `stable` require the verdict of sluice's slower suite, which
main's CI runs after the landing
(`beta-takes-each-landing-and-stable-waits-where-others-take-it@aafdb71b8de2`).
The bolt does not land until sluice releases through timber's publish.
