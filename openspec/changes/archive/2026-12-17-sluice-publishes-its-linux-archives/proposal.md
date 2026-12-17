## Why

Since main dc1d5bc, main's gate builds `cli:dist-aarch64-darwin` on
deneb, `macos-arm64`, signed as `sessions`, because GitHub's macOS
runners took none of the pool's runs for hours. sluice's publish takes
each archive from the cache entry its build pushed to timber's store,
`ghcr.io/boomdrivedev/timber`
(`each-cache-entry-a-branchs-newest-landing-names-stays-in-timbers-store@6084665790f2`).
The pool's run job pushes the Linux entries. deneb pushes none: it signs
in to the cloud's registry as itself and gets no token for ghcr.io
(`a-host-signs-in-to-the-registry-with-its-key-and-a-job-with-githubs-token@9eb29a4551c0`,
`docker-credential-timber-signs-in-to-the-clouds-registry@6f2fe340fbd2`),
and that registry is not live. `.config/timber.toml` also accepts the
macOS verdict only from `forge`. So every publish refuses on
`sluice-aarch64-darwin.tar.gz`.

The user chose, 2026-12-17: "Publish sluice's Linux archives now; Mac
comes back with the cloud's registry".

## What Changes

- **timber's policy names the two Linux archives alone.** The component's
  outputs and projections, `[build.outputs]`, `[signers.forge]`'s
  checks, `[acceptance]` and the `github` installation's assets lose
  `sluice-aarch64-darwin.tar.gz` and `cli:dist-aarch64-darwin`.
- **main's gate builds no macOS archive.** `[branches.main]`'s `required`
  and `systems_for` lose `cli:dist-aarch64-darwin`, so deneb spends no
  build at each landing on an archive nothing publishes. `[systems]`
  keeps both macOS names.
- **`root:release` holds the release to its Linux archives.** It fails
  where the component names an output that is none of them, or where
  main's gate requires a dist task whose archive the release does not
  publish.
- **The install pages say sluice publishes no macOS archive.** The
  README, the site's home page and roadmap, and the setup skill install
  the release archive on Linux, and on a Mac by nix or cargo.

## Capabilities

### New Capabilities

None.

### Modified Capabilities

- `releases`: the component's outputs, main's gate and the GitHub
  release name the two Linux archives alone.
- `plugin-setup`: the skill installs the release archive on Linux, and
  on a Mac with neither nix nor Rust proposes nix first.

## Out of scope

- **The macOS archive's return.** Design queues the unit that brings it
  back.
- **The workflows.** `.github/workflows/` is unchanged; the pool's
  macOS runner, `pool-macos-arm64`, stays in `[pools.forge]`.
- **`cli:dist-aarch64-darwin` itself,** which stays a task of cli that a
  person or an agent can run on a Mac.

## Impact

- `.config/timber.toml`, `.config/sluice.toml` and their comments.
- `check-release.sh`, `check-release-cases.sh`.
- `crates/sluice-core/src/policy.rs`'s `sluices_own_policy_reads`.
- `README.md`, `site/src/content/docs/index.mdx`,
  `site/src/content/docs/roadmap.md`,
  `site/src/content/docs/reference/configuration.md`,
  `plugins/sluice/skills/setting-up-sluice/SKILL.md`.
- Claims: departs from
  `every-family-tool-has-a-command-line-for-each-system-and-a-site@008d87057759`
  for macOS; rests on
  `a-host-signs-in-to-the-registry-with-its-key-and-a-job-with-githubs-token@9eb29a4551c0`,
  `docker-credential-timber-signs-in-to-the-clouds-registry@6f2fe340fbd2`
  and
  `each-cache-entry-a-branchs-newest-landing-names-stays-in-timbers-store@6084665790f2`.

## Touches

```
.config/timber.toml
.config/sluice.toml
check-release.sh
check-release-cases.sh
crates/sluice-core/src/policy.rs
README.md
site/src/content/docs/index.mdx
site/src/content/docs/roadmap.md
site/src/content/docs/reference/configuration.md
plugins/sluice/skills/setting-up-sluice/SKILL.md
openspec/changes/sluice-publishes-its-linux-archives/**
openspec/specs/releases/spec.md
openspec/specs/plugin-setup/spec.md
```
