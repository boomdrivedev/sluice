## MODIFIED Requirements

### Requirement: A one-shot read waits for a current reading only so long

A one-shot read SHALL wait, within the round's retry bound and a tick, only for a reading of `sluice host` that began after a command's last change to the repository. It SHALL start no reading of its own. Past that bound, and where no change waits to be read, `sluice host` SHALL answer from the state that it last kept, fetching nothing. Where that state is not current, it SHALL say on standard error when it last read the repository. (`reads-go-through-the-resident@69134e5825d7`)

#### Scenario: A host process held in a slow look

- **WHEN** the repository's remote does not answer, so the reading of it by `sluice host` does not end, and `sluice status main` runs
- **THEN** it prints `main`'s queue as `sluice host` last kept it, says when `sluice host` last read the repository, and exits 0
- **AND** the status ran no git and read no file of the records

