## MODIFIED Requirements

### Requirement: A wait records nothing of a submission by name

A wait, a waiting submit or `sluice wait <n>` that reports a submission
by name SHALL record nothing and SHALL NOT say it stays owed.

#### Scenario: A wait in a bare clone reports it and marks nothing

- **WHEN** submission 33 of repository `o/r`, `bolt/x` by name, lands on
  `main`, and `sluice wait 33` runs in the repository's git directory
- **THEN** it reports 33 landed and exits 0, says nothing of 33 staying
  owed, and no store holds a delivery under `o/r:main:33:landed`
