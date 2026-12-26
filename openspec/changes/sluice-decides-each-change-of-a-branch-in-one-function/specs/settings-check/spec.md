## ADDED Requirements

### Requirement: A tree gives the branch it lands on a gate

The settings check SHALL fail a tree whose policy gives the branch the
work lands on no gate: no `[branches]` table matches it, two patterns
match it equally closely, or a round would refuse the table that matches
it.

#### Scenario: The branch's table is removed

- **WHEN** a submission to `main` renames `[branches.main]` to
  `[branches.trunk]` and no other table matches `main`
- **THEN** its combination fails the settings check, which says that no
  `[branches]` table names `main`

#### Scenario: Two patterns match it equally

- **WHEN** a submission to `bolt/a-x` leaves `[branches."bolt/a*"]` and
  `[branches."bolt/*x"]` as the closest tables
- **THEN** its combination fails the settings check, naming `bolt/a-x`
  and both patterns

#### Scenario: Pull requests with no signers

- **WHEN** a submission to `main`, whose policy names no `[signers]`,
  adds `[branches.main.pull_requests]`
- **THEN** its combination fails the settings check with the words a
  round refuses that table with

### Requirement: A trusted signer can give each check that the gate requires

On a branch with signers and a remote, the settings check SHALL fail a
tree where a check that the gate requires could pass, on a system it
must pass on, only by a signer that the gate does not trust, or by none.
Such a signer is one of hosts, those of a pool of hosts among them, or
of a pool with a runner of the system, that may claim the system, where
`[runs_on]` lets the check run.

#### Scenario: A signed branch that trusts no one

- **WHEN** a submission names `[signers]` for the first time, and
  `main`, which has signers and a remote, requires `#suite` and has no
  `trust`
- **THEN** its combination fails the settings check, naming the gate
  `main`, `trust`, `#suite`, the signers that the policy names and the
  rule `a-run-counts-only-through-a-signer-the-gate-trusts`

#### Scenario: A system no trusted signer claims

- **WHEN** a submission has `main` require `cli:dist` on `linux-x64`,
  `main` trusts `sessions`, whose `systems` are `["macos-arm64"]`, and
  the pool with a runner for `linux-x64` signs as `forge`, which `main`
  does not trust
- **THEN** its combination fails the settings check, naming `cli:dist`,
  `linux-x64` and `forge`

#### Scenario: A gate that requires nothing

- **WHEN** a signed branch has no `trust` and no `require`
- **THEN** the settings check does not fail the tree for it

#### Scenario: A policy with no signers

- **WHEN** a policy names no `[signers]`, and its gate's `trust` lists
  `sandbox`
- **THEN** the settings check does not read the gate for a signer

## MODIFIED Requirements

### Requirement: The pool's two workflows are what sluice init actions writes

Where a GitHub pool of a tree's policy names
`.github/workflows/sluice.yml`, the settings check SHALL hold that file
and `sluice-pr.yml` to the form: it SHALL fail a tree where a submission
leaves either missing, or other than `sluice init actions` writes it
from that policy. The repository's own steps between the two `# sluice:`
lines SHALL not count.

#### Scenario: A line changed by hand

- **WHEN** a submission changes `runs-on` of `sluice.yml`'s `sign` job
- **THEN** its combination fails the settings check, naming
  `.github/workflows/sluice.yml`, the line, what it holds, what sluice
  writes there, `sluice init actions --force`, and the rule
  `sluice-runs-in-a-workflow-by-its-own-action`

#### Scenario: A step outside the room

- **WHEN** a submission adds a step to the `sign` job, or moves one of
  its own above the first `# sluice:` line
- **THEN** its combination fails the settings check, naming the first
  line that differs

#### Scenario: A line that leaves the room

- **WHEN** a submission ends the lines between the `# sluice:` lines
  with `environment: production` at the job's own indentation
- **THEN** its combination fails the settings check, naming that line as
  leaving the `checks` job's steps

#### Scenario: Runners that no longer match

- **WHEN** a submission adds `linux-arm64` to `[pools.forge] runners`
  and leaves `sluice-pr.yml` as it was
- **THEN** its combination fails the settings check, naming
  `sluice-pr.yml` and the line of its runners

#### Scenario: The action at another commit

- **WHEN** a submission has `sluice.yml` name sluice's action at a
  commit, and `[pools.forge]` names no `action`
- **THEN** its combination fails the settings check, naming the line,
  that commit and `boomdrivedev/sluice-action@v3`

#### Scenario: Steps of the repository's own

- **WHEN** both files are as `sluice init actions` writes them but for a
  step between `sluice.yml`'s `# sluice:` lines
- **THEN** the settings check does not fail the tree

### Requirement: A workflow of sluice's is refused only where a change touches it

The settings check SHALL pass `sluice.yml` or `sluice-pr.yml` where, at
a landed revision that holds it to the form too, the file is the same
and sluice writes the same text for it from the policy. The repository's
own steps SHALL not count. A refusal to write from a policy, in the same
words, SHALL count as the same text.

#### Scenario: A host takes a newer sluice

- **WHEN** an older sluice wrote `main`'s `sluice.yml`, and a submission
  to `main` changes another file
- **THEN** the settings check does not fail its tree, and it lands

#### Scenario: A line of an older file changed by hand

- **WHEN** `main` is so, and a submission changes one line of
  `sluice.yml` outside the repository's own steps
- **THEN** its combination fails the settings check, naming
  `.github/workflows/sluice.yml` and `sluice init actions --force`

#### Scenario: An older file written again

- **WHEN** `main` is so, and a submission brings both files as `sluice
  init actions --force` of the judging sluice writes them
- **THEN** the settings check does not fail its tree

#### Scenario: The repository's own steps in an older file

- **WHEN** `main` is so, and a submission edits a step between the `#
  sluice:` lines of `sluice.yml`
- **THEN** the settings check does not fail its tree

#### Scenario: Own steps that leave their job

- **WHEN** `main` is so, and a submission ends the lines between the `#
  sluice:` lines with `environment: production` at the job's own
  indentation
- **THEN** its combination fails the settings check, naming that line

#### Scenario: New runners and an older file

- **WHEN** `main` is so, and a submission adds `linux-arm64` to
  `[pools.forge] runners` and leaves `sluice-pr.yml` as it was
- **THEN** its combination fails the settings check, naming
  `sluice-pr.yml`

#### Scenario: A bolt takes main

- **WHEN** `bolt/x` follows `main`, its `sluice.yml` is older than
  `main`'s, `main`'s is not what the judging sluice writes, and a take
  of `main` brings `main`'s file and policy
- **THEN** the settings check does not fail the take's tree

#### Scenario: A pool added beside a file that sluice did not hold

- **WHEN** `main` names no pool and holds no `sluice-pr.yml`, and a
  submission adds a GitHub pool that names `sluice.yml` and brings no
  `sluice-pr.yml`
- **THEN** its combination fails the settings check, naming
  `sluice-pr.yml`

#### Scenario: A policy sluice writes no workflow from

- **WHEN** `main`'s `[pools.forge]` names an `action` that is no full
  hash, and a submission changes another file
- **THEN** the settings check does not fail its tree

## REMOVED Requirements

### Requirement: A tree gives its branch a gate

**Reason**: "A tree gives the branch it lands on a gate" states it for a
branch's records as they are, without the scenarios that they made
untrue.

**Migration**: Read "A tree gives the branch it lands on a gate" in this
spec.

### Requirement: A signer the gate trusts can give each required check

**Reason**: "A trusted signer can give each check that the gate
requires" states it for a branch's records as they are, without the
scenarios that they made untrue.

**Migration**: Read "A trusted signer can give each check that the gate
requires" in this spec.
