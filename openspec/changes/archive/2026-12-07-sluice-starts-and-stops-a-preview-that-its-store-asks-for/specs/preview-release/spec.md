## MODIFIED Requirements

### Requirement: sluice never ends a usable preview on its own

No round, `sluice run`, `sluice step`, submission or landing SHALL release a preview whose checkout exists and whose command did not fail, however long it has been held. An ask's preview SHALL be released only at its caller's `sluice release`, at a stop that its drive's store holds, or at its lease's end.

#### Scenario: The branch moves on

- **WHEN** a preview of R1 is up and the branch lands R2 and R3
- **THEN** R1's preview is still up and still lists R1

#### Scenario: A caller's preview has no lease

- **WHEN** a caller's `sluice preview main <R1>` is up, and three hours pass with the host's passes running
- **THEN** R1's preview is still up and lists no lease

### Requirement: The host's previews are listed

`sluice previews` SHALL list every preview on the host for the repository with its name, branch, revision, addresses, state, the time it was made and, for an ask's preview, its lease's end; `--json` SHALL print one document on stdout. A failed preview, its checkout and ports already let go, SHALL stay listed with its output until its caller releases it.

#### Scenario: Reconciling after a crash

- **WHEN** a caller restarts and runs `sluice previews --json`
- **THEN** it sees R0's and R2's previews and can release R0's, whose card
  is gone (S32)

#### Scenario: An ask's preview lists its lease

- **WHEN** an ask's preview of `R2` with the lease's end `2026-12-08T12:00:00Z` is up, beside a caller's preview of `R1`
- **THEN** `sluice previews --json` gives R2's preview the `lease` `2026-12-08T12:00:00Z` and R1's none, and `sluice previews` prints R2's lease's end beside its state
