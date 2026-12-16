## ADDED Requirements

### Requirement: The board reads a release only where sluice --version names one

The board SHALL read sluice's release from what `sluice --version`
printed only where the line is `sluice <x.y.z>`, as each release before
this change prints it. A line that names a revision, such as `sluice
revision <revision>, built by rustc 1.99.1 (…) for <target>`, SHALL name
no release, so the board SHALL run with that sluice and say nothing of
its release.

#### Scenario: A sluice that names its revision

- **WHEN** the host's `sluice --version` prints `sluice revision
  8d41b7c, built by rustc 1.99.1 (2026-11-01) for aarch64-apple-darwin`,
  and `.claude-plugin/sluice.json` names `from` `0.115.0` and `before`
  `1.0.0`
- **THEN** the board names no release of it, runs, and says nothing of
  sluice's release ("a sluice that names its revision" in
  `plugins/sluice-board/tests/board.test.ts`)

#### Scenario: A release before the range

- **WHEN** the host's `sluice --version` prints `sluice 0.114.0`
- **THEN** the board says it needs sluice `0.115.0` or later, as before
