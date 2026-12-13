# Proposal

## Why

Each tool of the family is licensed MIT OR Apache-2.0, and each user
chooses one of the two licenses
(`each-tool-is-licensed-mit-or-apache-2-0@8a2fd4e35b19`). sluice's tree
carries the MIT license alone: `LICENSE`, the Cargo workspace's
`license`, the flake's `meta.license` and the two Claude Code plugins'
manifests each say MIT. The copyright line names "agentplot", which is
no legal person and which
`each-tools-copyright-line-names-madswan-llc@f5f6a713e4c7` replaces with
MadSwan LLC. No file says how a contribution comes in, which
`a-contribution-comes-in-with-a-dco-sign-off@5e27eb48c1c2` asks of
`CONTRIBUTING.md`. No check reads the licenses of the crates that
sluice's build takes, so a crate under GPL-3.0, or one with no license,
could bind sluice's license unseen
(`a-tools-dependencies-leave-its-license-free@76620f367e51`).

boom made this change first, and boomdrive, flume, headwater, millpond
and rollway took it. This change takes the same two license files, the
same cargo-deny release and boom's `deny.toml` list, and the check is a
task of its own, `root:licenses`, as boomdrive's, headwater's and
rollway's are.

## What Changes

- `LICENSE` becomes `LICENSE-MIT`, the MIT license under the line
  `Copyright (c) 2026 MadSwan LLC`, 2026 the year of the tree's first
  commit; `LICENSE-APACHE` holds the Apache License, Version 2.0, as the
  Apache Software Foundation gives it. Both are boom's files byte for
  byte, and `treefmt.nix` excludes both by name.
- Each manifest states `MIT OR Apache-2.0`: the Cargo workspace's
  `license`, which each of the eight crates takes; the `meta.license` of
  the flake's package, with `mit` and `asl20`; the manifests of the
  plugins `sluice` and `sluice-board`; and `site/package.json`.
- The README's license section and its badge name the two licenses and
  MadSwan LLC. `CONTRIBUTING.md` states the Developer Certificate of
  Origin 1.1 and `git commit -s`. CLAUDE.md and `.moon/workspace.yml`
  name `root:licenses` among the gate's tasks.
- `root:licenses` runs cargo-deny's license check over the workspace,
  for every target and every feature, against the list `deny.toml`
  holds, and is tagged `check-static`, so each branch's gate fails a
  crate with no license or with only licenses off the list
  (`the-gates-use-cargo-deny-ast-grep-and-gitleaks@d190027a7162`).
  `root:licenses-cases` proves the list against scratch crates on it and
  off it.
- `devenv.nix` pins cargo-deny 0.20.2, nixpkgs' build, and
  `root:toolchain` holds it to that pin
  (`tools-at-their-pinned-versions@274efe1244ff`).
- `deny.toml` takes boom's list with CC0-1.0, which flume's list holds
  too, and allows MPL-2.0 for the crate `uluru` alone. The choice is
  proposed to Boom as
  `sluices-license-check-allows-mpl-2-0-only-for-a-crate-it-names@a35f8d7d8fab`.

## Capabilities

### New Capabilities

- `dependency-licenses`: the gate fails a crate of sluice's build whose
  license would bind sluice's.

### Modified Capabilities

None.

## Out of scope

- The licenses of the site's packages, which build pages and are not in
  sluice's binary, and those of the flake's inputs, each tool's own,
  whose gate reads its own dependencies. No later change waits on them.
- A notice of each dependency's license beside sluice's released
  binaries. No tool of the family ships one, and none is added here.
- Signing off the commits of sluice's own sessions: the sign-off is for
  a contribution from outside MadSwan LLC, as boom's `CONTRIBUTING.md`
  has it.
- The herdr plugin's `herdr-plugin.toml`, whose format has no license
  field.
- `.claude/skills/openspec-*`, OpenSpec's own skills as the pinned
  openspec writes them, keep the `license: MIT` that OpenSpec gives
  them.
- The `author` "agentplot" of the plugins' manifests and the
  marketplace's `owner`, which name no copyright holder.

## Impact

- `LICENSE` to `LICENSE-MIT`, `LICENSE-APACHE`, `README.md`,
  `CONTRIBUTING.md`, `CLAUDE.md`.
- `Cargo.toml`, `flake.nix`,
  `plugins/sluice/.claude-plugin/plugin.json`,
  `plugins/sluice-board/.claude-plugin/plugin.json`,
  `site/package.json`.
- `deny.toml`, `check-licenses-cases.sh`, `moon.yml`,
  `.moon/workspace.yml`, `devenv.nix`, `check-toolchain.sh`,
  `treefmt.nix`.
- No change to sluice's behavior, its records, its socket or its
  module.
