# Spec Delta

## ADDED Requirements

### Requirement: exec runs only the checks that may run on hosts

`sluice exec <branch>` SHALL leave out each required check that the
branch's policy lets run only in pools, and SHALL say so on its own
line, `left out: <check> runs only in <places>`, before its checks run.
`--json` SHALL give `left_out`, each check left out with the places it
may run in. A check left out SHALL be neither run nor replayed, and SHALL
not count against the host's room.

#### Scenario: A release build kept off the host

- **WHEN** `main` requires `#check-static` and `cli:dist-x86_64-linux`,
  `[place]` gives `"cli:dist-*" = ["github"]`, and a worktree's own
  changes affect both
- **THEN** `sluice exec main` says `left out: cli:dist-x86_64-linux runs
  only in github`, runs `#check-static`, and runs no task of
  `cli:dist-x86_64-linux`

#### Scenario: The document for scripts

- **WHEN** `sluice exec main --json` runs under the same policy
- **THEN** its document's `left_out` gives `cli:dist-x86_64-linux` with
  the places `["github"]`

#### Scenario: Every check left out

- **WHEN** `main` requires `cli:dist-x86_64-linux` alone, and `[place]`
  gives `"cli:dist-*" = ["github"]`
- **THEN** `sluice exec main` says the check is left out, runs no check
  and exits 0
