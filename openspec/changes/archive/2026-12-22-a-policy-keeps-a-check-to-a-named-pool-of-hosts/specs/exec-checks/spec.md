# Spec Delta

## RENAMED Requirements

- FROM: `### Requirement: exec runs only the checks that may run on hosts`
- TO: `### Requirement: exec runs only the checks that may run on its host`

## MODIFIED Requirements

### Requirement: exec runs only the checks that may run on its host

`sluice exec <branch>` SHALL leave out each required check that the
branch's policy does not let run on this host, and SHALL say so on its own
line, `left out: <check> runs only in <places>`, before its checks run.
`--json` SHALL give `left_out`, each check left out with the places it
may run in. A check left out SHALL be neither run nor replayed, and SHALL
not count against the host's room.

#### Scenario: A release build kept off the host

- **WHEN** `main` requires `#check-static` and `cli:dist-x86_64-linux`,
  `[runs_on]` gives `"cli:dist-*" = ["github"]`, and a worktree's own
  changes affect both
- **THEN** `sluice exec main` says `left out: cli:dist-x86_64-linux runs
  only in github`, runs `#check-static`, and runs no task of
  `cli:dist-x86_64-linux`

#### Scenario: The document for scripts

- **WHEN** `sluice exec main --json` runs under the same policy
- **THEN** its document's `left_out` gives `cli:dist-x86_64-linux` with
  the places `["github"]`

#### Scenario: Every check left out

- **WHEN** `main` requires `cli:dist-x86_64-linux` alone, and `[runs_on]`
  gives `"cli:dist-*" = ["github"]`
- **THEN** `sluice exec main` says the check is left out, runs no check
  and exits 0

#### Scenario: A check kept to a pool of hosts

- **WHEN** `[runs_on]` gives `"a:test" = ["studio"]`, a pool of hosts
- **THEN** `sluice exec main` on a host that signs as another signer says
  `left out: a:test runs only in studio` and runs no task of it, and on
  a host that signs as `studio`'s signer runs `a:test`

### Requirement: exec runs only the checks of its host's system

`sluice exec <branch>` SHALL leave out each other required check that
the gate requires only on systems other than the one the policy names
for this host, and SHALL say so on its own line, `left out: <check>
runs only on <systems>`, before its checks run. `--json` SHALL give it
in `left_out` with those `systems`. Such a check SHALL be neither run,
replayed nor recorded, and the run SHALL exit by the checks it holds
(`a-branchs-gate-is-its-policys@c9ed6f99ab85`).

#### Scenario: A check kept to another system

- **WHEN** `main` requires `#check-static` on `macos-arm64` and
  `cli:dist-x86_64-linux` on `linux-x64` alone by `systems_for`, no
  `[runs_on]` key names either, and `sluice exec main` runs on a
  `macos-arm64` host whose worktree's own changes affect both
- **THEN** it says `left out: cli:dist-x86_64-linux runs only on
  linux-x64`, runs and records `#check-static` alone, and exits by it;
  `--json` gives `cli:dist-x86_64-linux` with the systems `["linux-x64"]`

#### Scenario: A check on the host's system

- **WHEN** the same `main` requires `cli:dist-x86_64-linux` on
  `linux-x64` and `macos-arm64`
- **THEN** `sluice exec main` on the `macos-arm64` host runs it, and
  leaves out no check
