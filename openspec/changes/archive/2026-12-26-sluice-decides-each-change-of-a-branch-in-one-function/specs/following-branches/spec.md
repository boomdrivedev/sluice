## RENAMED Requirements

- FROM: `### Requirement: A take asks no remote`
- TO: `### Requirement: A take asks no remote where the clone holds the landing`

## ADDED Requirements

### Requirement: A stopped round leaves no take unmade

A round of a branch that follows a base SHALL read its base's last
landing from the base's records, and make the take that it lacks, once.
So a stop at any moment SHALL leave no take unmade and none made twice.

#### Scenario: A stop before the take

- **WHEN** a landing on `main` at `R` stands, `bolt/x` follows `main`,
  and `sluice host` stops before `bolt/x` holds its take
- **THEN** the next round of `bolt/x` makes the take of `R`, and
  `bolt/x` holds exactly one take of `R`
  (`a_take_is_made_once_by_its_own_branchs_round` in
  `crates/sluice-core/src/step.rs`)

## MODIFIED Requirements

### Requirement: Each landing on a base is taken into each branch that follows it

A landing on `<base>` SHALL wake each branch that follows it, and that
branch's own round, on the host that leads it, SHALL submit `<base>` to
the branch by name at the revision the landing made: a take. A landing
SHALL write in no branch but its own. A take SHALL be recorded as a
submission by name of `<base>`: `from.head` and `from.worktree`
`<base>`, `from.agent` `<base>`, `from.host` the host that made the
take, its head the landing's revision, its policy `auto`.

#### Scenario: A landing on main is taken into a bolt

- **WHEN** `bolt/x` follows `main` and holds a landing of its own that
  `main` lacks, and submission 4 lands on `main` at revision `R`
- **THEN** `sluice status bolt/x --json` lists a queued submission whose
  head is `R` and whose `from` is `{"agent": "main", "worktree": "main",
  "head": "main", "host": <this host>}`

#### Scenario: Two following branches each take the landing

- **WHEN** `bolt/x` and `bolt/y` follow `main`, each with a landing of
  its own, and a submission lands on `main` at `R`
- **THEN** each of `bolt/x` and `bolt/y` holds one queued take of `R`

#### Scenario: A removed branch takes nothing

- **WHEN** `bolt/x` followed `main` and was removed with `sluice branch
  delete bolt/x --into main`, and a submission then lands on `main`
- **THEN** `bolt/x`'s records gain no submission

### Requirement: A take asks no remote where the clone holds the landing

Making a take SHALL ask no remote where the clone holds the revision
that the landing made, and SHALL fetch the base once where it does not.
A round of the following branch whose only new combination or landing is
a take's SHALL ask no remote: it forms the take on the branch as the
host holds it, and pushes the take's landing leased on that revision.

#### Scenario: A take formed and landed with no ask

- **WHEN** `main` and `bolt/x` are kept on `origin`, `bolt/x` follows
  `main` and holds a landing of its own, a submission lands on `main`,
  and the rounds of `bolt/x` on the same clone then form its take, pass
  its checks and land it
- **THEN** `origin` was asked only by `main`'s landing, and `bolt/x` was
  pushed once, from the revision its records held before the take

### Requirement: The gate counts a landing's remote calls with takes on

Each branch's gate SHALL count, over the fakes, the remote calls of a
landing with takes on: no ask beyond the landing's own on the clone that
landed, one push for each take that lands, and one ask for each refused
lease. The host's count under load SHALL hold a following branch, and
the landing at its end SHALL make no call beyond its own for the take.

#### Scenario: Three following branches

- **WHEN** `main`, `bolt/a`, `bolt/b` and `bolt/c` are kept on `origin`,
  each bolt follows `main` with a landing of its own, a submission lands
  on `main`, and each take then lands
- **THEN** the remote was asked only by `main`'s landing, and four
  pushes were made: `main`'s and one for each bolt

#### Scenario: One refused lease

- **WHEN** the same holds, and `bolt/b` was moved on `origin` before its
  take's push
- **THEN** one more ask was made, and `bolt/b`'s take landed with one
  more push

#### Scenario: Under load

- **WHEN** the host's count under load runs with a bolt that follows
  `main` and holds a landing of its own, and its runs end
- **THEN** the landing on `main` and the bolt's take make no fetch
  beyond the landing's own

## REMOVED Requirements

### Requirement: A take is owed until it is written

**Reason**: The branch that follows makes its own takes, from what its
base's records say has landed, so no other branch owes one.

**Migration**: "A stopped round leaves no take unmade" says what a stop
leaves.
