## ADDED Requirements

### Requirement: A pull request table in a policy with no signers refuses its branch alone

A branch's `pull_requests` table SHALL refuse that branch alone, naming
`[signers]` and `sluice init actions`, in a policy that names no
`[signers]`; the policy's other branches SHALL be read as before (56,
137, S64).

#### Scenario: Pull requests need signers

- **WHEN** main's policy has a `pull_requests` table and `remote =
  "origin"`, names no `[signers]`, and gives `bolt/*` a table too
- **THEN** a `sluice submit main` exits 2 naming main, `[signers]` and
  `sluice init actions`, pushes and opens nothing, and a submission to
  `bolt/x` is tested and lands

#### Scenario: Status shows the refusal

- **WHEN** main is so refused
- **THEN** `sluice status main` prints the refusal, and `sluice
  overview` names main with it

## REMOVED Requirements

### Requirement: A pull request table on records each host keeps refuses its branch alone

**Reason**: "A pull request table in a policy with no signers refuses
its branch alone" states it for a branch's records as they are, without
the scenarios that they made untrue.

**Migration**: Read "A pull request table in a policy with no signers
refuses its branch alone" in this spec.
