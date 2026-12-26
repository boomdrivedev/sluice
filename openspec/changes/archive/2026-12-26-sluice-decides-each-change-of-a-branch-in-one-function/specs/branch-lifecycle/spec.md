## MODIFIED Requirements

### Requirement: sluice deletes a branch once its work has landed

`sluice branch delete <branch> [--into <other>]` SHALL delete the
branch, leased on the revision it read, only when no submission on it is
still in a chain, no landing on it is unfinished, and either that
revision is in the history of `<other>`'s current revision, `main` when
omitted, or the branch is over for `<other>` (following-branches). A
pushed branch's local branch and remote-tracking ref SHALL go with it,
and so SHALL the ref that names its lead. Its records SHALL stay
readable.

#### Scenario: A bolt not landed into main is kept

- **WHEN** `bolt/x` holds a landing `main` does not contain
- **THEN** the delete exits 2 saying `bolt/x` has not landed into `main`

#### Scenario: A landed bolt is deleted

- **WHEN** `bolt/x`'s revision is in `main`'s history and nothing is
  queued on it
- **THEN** `bolt/x` is gone, and `sluice status bolt/x` still lists its
  submissions

#### Scenario: A landed bolt that took main in afterwards is deleted

- **WHEN** `main` holds `bolt/x`'s last landing of its own, and all
  `bolt/x` holds beyond it is takes of `main`
- **THEN** `sluice branch delete bolt/x --into main` deletes `bolt/x`

#### Scenario: A queued submission keeps the bolt

- **WHEN** a submission on `bolt/x` is queued or under test
- **THEN** the delete exits 2 naming it
