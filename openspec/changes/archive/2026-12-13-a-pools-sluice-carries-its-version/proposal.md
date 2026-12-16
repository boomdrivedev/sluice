## Why

A tool reads its version at run time from the package that installed
its binary, and a sluice pool pins the version of the sluice that wrote
it (`a-tool-reads-its-version-from-the-package-that-installed-it@41afd6e985c5`).
A running sluice reads `sluice.version` beside its executable. Three
gaps remain on `bolt/sluice-is-released-by-timbers-publish` at
`dba55f40e`:

- A pool's sluice has no version. timber packs each release archive in
  the `file` ecosystem as its own bytes, and an archive's bytes never
  hold a version (timber's file-projection spec, "The version is never
  in the bytes"; timber's statement, C.11). The pools' install steps
  download the release that their workflow or stack pins, but write no
  `sluice.version`.
- A run build of the CodeBuild stack decides whether to download again
  by comparing `sluice --version` with `sluice $SLUICE_VERSION`. The
  binary prints `sluice revision <revision>, built by <build>`, so the
  two never match, and every build downloads again.
- `sluice init codebuild --stack` runs from a sluice of no version,
  where `sluice init codebuild` and `sluice pool check` refuse.

The design's answer of 2026-12-13: a file package's version is in
timber's metadata and in what installs it. Whatever installs sluice from
a file package writes the version it installed to `sluice.version`
beside the binary. The flake's `withVersion` and the setup skill's
install from an archive already write the same file. An installer that
records what it installed is the norm for a plain archive, and the
archive holds nothing bespoke. The design agent proposes amendments of
`a-tool-reads-its-version-from-the-package-that-installed-it` and
`no-file-of-a-tree-carries-a-version`, so that their words name the
installer of a file package. This change holds under both versions.

## What Changes

- **Each install in the Actions pool writes the version.** Each step
  that installs sluice in `sluice.yml`, in its run, sign and sign-head
  jobs, and in `sluice-pr.yml`, writes `$SLUICE_VERSION` to
  `sluice.version` in the folder it unpacked the release into, once it
  has unpacked it.
- **Each build of the CodeBuild stack writes the version.** The run
  projects and the sign project write `$SLUICE_VERSION` to
  `$HOME/.local/bin/sluice.version` once they have unpacked the
  release.
- **A run build downloads only for another version.** A run build
  compares the `sluice.version` beside the sluice that an earlier build
  installed with `$SLUICE_VERSION`. It downloads the release again where
  the file is missing or differs, and never reads `sluice --version`.
- **`sluice init codebuild --stack` needs a version.** Run from a sluice
  of no version, it reads no key, writes no policy, exits 2 and says
  that it needs a sluice installed from a release, as `sluice init
  codebuild` does.
- `dist.sh`, the three archives and timber's file projection stay as
  they are.

## Capabilities

### New Capabilities

None.

### Modified Capabilities

- `actions-pool`: each install in the workflows writes the version it
  downloaded beside sluice.
- `codebuild-pool`: each build of the stack writes the version it
  downloaded beside sluice, and a run build downloads only for another
  version. `sluice init codebuild --stack` needs a sluice with a
  version.

## Out of scope

- timber's own archives and their installers, which have the same gap.
  The design agent tells the planner, for timber's bolt
  `timber-is-released-by-its-own-publish`.
- This repository's own `.github/workflows/sluice.yml` and
  `sluice-pr.yml`. `sluice init actions` wrote them at sluice 0.126.0.
  They take the new install steps when the pool's pin moves to a
  release with this change, through `sluice init actions --force`.
- The amendments of the two claims, which are the design agent's.

## Impact

- `crates/sluice/src/profiles/github/workflows/sluice.yml`,
  `sluice-pr.yml`: each install step writes `sluice.version`.
- `crates/sluice/src/profiles/codebuild/templates/stack.yml`: each
  build writes `sluice.version`, and the run builds' check reads it.
- `crates/sluice/src/init.rs`, `crates/sluice/src/lib.rs`:
  `codebuild_stack` takes the host's version and refuses none.
- `crates/sluice/src/version.rs`: its comment names the pools'
  installs.
- `site/src/content/docs/guides/pools.md`,
  `site/src/content/docs/reference/commands.md`: each install from a
  release writes the version.
- A deployed stack written by an older sluice reads as differing in
  `sluice pool check` until it is written and deployed again.
