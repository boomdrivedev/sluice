# Spec Delta

## MODIFIED Requirements

### Requirement: A forecast with no current reader has the host process read

`sluice host` SHALL form each forecast of `sluice submit --check` from the branch and the records as it keeps them. It SHALL start no reading for the forecast and SHALL call for no ask of a remote. Where it lacks a revision that the forecast needs, it SHALL say what is missing, and exit 3. The command SHALL fetch nothing, and SHALL start no `sluice host`.

Before: the command formed the forecast. Now: `sluice host` forms it. (`reads-go-through-the-resident@69134e5825d7`, `a-read-of-sluice-changes-nothing`)

#### Scenario: No reader on the host

- **WHEN** no `sluice host` runs and `main` is on a remote
- **THEN** `sluice submit main --check` says that no sluice host runs, exits 3, and starts none
- **AND** the command fetches nothing

#### Scenario: Another host's submission

- **WHEN** `#9` was submitted to `main` from another host, and the last reading of `sluice host` fetched its work
- **THEN** `sluice submit main --check` forecasts against `#9`, and does not fail

#### Scenario: A reader whose read lacks the branch

- **WHEN** `sluice host` keeps its tick and its last reading names no revision of `main`, which is on a remote
- **THEN** `sluice submit main --check` forms on `main` and its records as `sluice host` holds them, and the command fetches nothing

#### Scenario: Work still missing after the reading afresh

- **WHEN** the host lacks the head of `#4`, queued on `main`, and no reading that `sluice host` keeps brings it
- **THEN** `sluice submit main --check` says it could not read what a forecast of `main` forms from, and names the work queued on `main`
- **AND** it exits 3, and no remote was asked for it

#### Scenario: The reader could not reach the remote

- **WHEN** the reading of `sluice host`, within its tick, could not ask `main`'s remote and read `main`'s records as last fetched
- **THEN** a forecast of `main` forms on what that reading holds
- **AND** it says on standard error, in the remote's words, that it could not ask the remote

### Requirement: A branch a current reading brings no revision of is no branch

A forecast whose kept reading is current, refused by no remote, and
holds no revision of the branch, or of `--head`'s branch, on the host,
at its own ref or a remote's, SHALL refuse that branch as no branch,
exit 2, as a forecast refuses a branch that does not exist (64).

#### Scenario: No such branch once the reading is current

- **WHEN** the host process's kept reading is current, and the host
  holds no revision of `bolt/gone` at any ref
- **THEN** `sluice submit main --check --head bolt/gone --json` prints an
  error document whose message is `no branch bolt/gone to forecast`, and
  exits 2

#### Scenario: A remote refused the reading

- **WHEN** the host process's kept reading could not ask `main`'s
  remote, and the host holds no revision of `bolt/y` at any ref
- **THEN** `sluice submit main --check --head bolt/y` says it could not
  read what a forecast of `main` forms from, naming `bolt/y`, and exits 3
