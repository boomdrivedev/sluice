## MODIFIED Requirements

### Requirement: A command opens no repository on a host that sluice host serves

Each `sluice` command but `sluice job`, `sluice supervise` and `sluice
credential` SHALL reach `sluice host` through its socket. It SHALL NOT
open a repository, run git, run `gh`, run a credential command or call
the forge. A command that changes something MAY start `sluice host`
where none answers and no service manager keeps one; a read SHALL NOT.
(`clients-never-fetch-or-start-a-tool@8aa9c57f19b2`,
`a-read-of-sluice-changes-nothing`)

#### Scenario: A command answered by sluice host

- **WHEN** `sluice host` serves a repository, and `sluice status --json`
  runs in a worktree of it
- **THEN** it prints the status that `sluice host` answers, with the
  exit it gives

#### Scenario: A usage refused before the repository

- **WHEN** `sluice submit --check` names two worktrees
- **THEN** it refuses the usage in the words it used before, and asks
  `sluice host` nothing

### Requirement: A pool's job keeps its own programs

`sluice job setup`, `job run`, `job sign`, `job push` and `job release`
SHALL run on a pool's machine with no `sluice host`, and SHALL run git
and their checks themselves. `sluice supervise` SHALL run only as a
worker of `sluice host`, and `sluice credential` only under git that a
worker of `sluice host` runs.

#### Scenario: A pool's job

- **WHEN** a pool's machine runs `sluice job run` for a combination, and
  no `sluice host` runs there
- **THEN** the job fetches the combination with git and runs its checks,
  and starts no `sluice host`
