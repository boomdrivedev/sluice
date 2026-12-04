# Spec Delta

## MODIFIED Requirements

### Requirement: A one-shot read waits for a current reading only so long

A one-shot read SHALL wait, within the round's retry bound and a tick, only for a reading of `sluice host` that began after a command's last change to the repository. It SHALL start no reading of its own. Past that bound, and where no change waits to be read, `sluice host` SHALL answer from the state that it last kept, fetching nothing. Where that state is not current, it SHALL say on standard error when it last read the repository.

Before: past the bound, the command read the records itself. Now: `sluice host` answers. (`reads-go-through-the-resident@69134e5825d7`, `a-read-of-sluice-changes-nothing`)

#### Scenario: A host process held in a slow look

- **WHEN** the repository's remote does not answer, so the reading of it by `sluice host` does not end, and `sluice status main` runs
- **THEN** it prints `main`'s queue as `sluice host` last kept it, says when `sluice host` last read the repository, and exits 0
- **AND** the status ran no git and read no file of the records

### Requirement: A one-shot read is answered from the host process's last reading

`sluice status` in each form, `sluice overview` without `--watch` and the home view SHALL be answered by `sluice host` from the reading that it keeps, where one answers. The read SHALL start no `sluice host`. No read command SHALL fetch, read the records or the results, or write the reader's document.

Before: the command read the records and the results itself. Now: `sluice host` answers. (`reads-go-through-the-resident@69134e5825d7`, `a-read-of-sluice-changes-nothing`)

#### Scenario: A one-shot overview beside a current reading

- **WHEN** `sluice host` read the repository within its tick, `main` is on a remote, and `sluice overview --json` runs
- **THEN** it prints the reader's document of that reading, the remote is asked nothing, and the command read no record and no result

#### Scenario: A status with no host process

- **WHEN** no `sluice host` runs on a bare install, `main` is on a remote with `#4` queued, and `sluice status main --json` runs
- **THEN** it prints the error document that says no sluice host runs, exits 3, and no `sluice host` runs after it
- **AND** the status fetched nothing and read no record

#### Scenario: A status during a long round

- **WHEN** a pass of the repository by `sluice host` started to land a combination a minute ago, and `sluice status main` runs
- **THEN** `sluice host` answers at once from the state that it keeps, with nothing fetched
