# Spec Delta

## MODIFIED Requirements

### Requirement: A one-shot read waits for a current reading only so long

A one-shot read SHALL wait, within the round's retry bound and a tick, only for `sluice host` to read the state that a change before its ask wrote. It SHALL start no reading of its own. Past that bound, and where no change waits to be read, `sluice host` SHALL answer from the state that it last kept, fetching nothing. Where that state is not current, it SHALL say on standard error when it last read the repository. (`reads-go-through-the-resident@69134e5825d7`)

#### Scenario: A host process held in a slow look

- **WHEN** the repository's remote does not answer, so the reading of it by `sluice host` does not end, and `sluice status main` runs
- **THEN** it prints `main`'s queue at once as `sluice host` holds it, and exits 0
- **AND** the status ran no git and read no file of the records

### Requirement: A one-shot read reads what a command changed

A one-shot read SHALL NOT be answered as current from a reading, or a
read of the state, that the host process began before a command of
sluice's on the host changed the repository's queues or branches, where
that change came before the read's ask. A look and a change's own state
read write no reader's document. After either, the overview and the home
view SHALL render the records as the host holds them.

#### Scenario: A one-shot overview after a branch is removed

- **WHEN** the host process read the repository within its tick, and
  `sluice branch delete bolt/x` then removes `bolt/x`, whose records
  stay, and `sluice overview` runs
- **THEN** it shows `bolt/x` gone, as `sluice status bolt/x` says it is,
  never at its last revision as the reading before the removal had it
