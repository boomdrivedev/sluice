# Spec Delta

## MODIFIED Requirements

### Requirement: A forecast takes the round's combinations

A forecast SHALL take each combination a round formed on the branch's
current revision with exactly the submissions ahead of the head up to
it, where this host holds it, and form again only what no such
combination holds or this host lacks. What it reports SHALL be the same
as forming every one again.

#### Scenario: Two combinations formed

- **WHEN** a round has formed the combinations of `#1` and of `#1` and
  `#2` on `main`'s revision, and a third worktree is forecast
- **THEN** the forecast forms one merge, the head on the second
  combination

#### Scenario: A combination this host lacks

- **WHEN** a round on another host formed the combination of `#1` on
  `main`'s revision and kept it in its own clone, and this host holds
  `#1`'s head
- **THEN** a forecast on this host forms `#1` on `main`'s revision again,
  and reports what it would report with that combination

### Requirement: A forecast with no current reader has the host process read

`sluice host` SHALL form each forecast of `sluice submit --check` from the branch and records it keeps, start no reading for it, and call for no ask of a remote. Lacking a revision of the branch, it SHALL say so and exit 3; lacking a submission's head, it SHALL leave it out. The command SHALL fetch nothing and start no `sluice host`.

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

- **WHEN** the host lacks the head of `#4`, queued on `main` from host A, and no reading that `sluice host` keeps brings it
- **THEN** `sluice submit main --check` forms the forecast without `#4`, says `left out #4: its head is on A`, and exits as the rest of its forecast says
- **AND** no remote was asked for it

#### Scenario: The reader could not reach the remote

- **WHEN** the reading of `sluice host`, within its tick, could not ask `main`'s remote and read `main`'s records as last fetched
- **THEN** a forecast of `main` forms on what that reading holds
- **AND** it says on standard error, in the remote's words, that it could not ask the remote
