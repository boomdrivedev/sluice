# Spec Delta

## Purpose

What each client of `sluice host` starts and opens. A command, `wt-submit`, the hooks and the plugins reach `sluice host` only through its socket or one subscription, and read git, the forge and AWS only through it.

## ADDED Requirements

### Requirement: A command opens no repository on a host that sluice host serves

Each `sluice` command but `sluice job`, `sluice supervise` and `sluice credential` SHALL reach `sluice host` through its socket. It SHALL NOT open a repository, run git, run `gh`, run a credential command or call the forge or AWS. It MAY start `sluice host` where none answers and no service manager keeps one. (`clients-never-fetch-or-start-a-tool@8aa9c57f19b2`)

#### Scenario: Every command with no git on its path

- **WHEN** `sluice host` serves a repository, and each command of sluice but `sluice job`, `sluice supervise` and `sluice credential` runs in a worktree of it with a `git`, a `gh` and a `wt` on its `PATH` that each record their call
- **THEN** no call is recorded

#### Scenario: A usage refused before the repository

- **WHEN** `sluice submit --check` names two worktrees, with no git on its `PATH`
- **THEN** it refuses the usage in the words it used before, and opens no repository

### Requirement: A pool's job keeps its own programs

`sluice job run`, `job sign`, `job record` and `job release` SHALL run on a pool's machine with no `sluice host`, and SHALL run git and their checks themselves. `sluice supervise` SHALL run only as a worker of `sluice host`, and `sluice credential` only under git that a worker of `sluice host` runs.

#### Scenario: A pool's job

- **WHEN** a pool's machine runs `sluice job run` for a combination, and no `sluice host` runs there
- **THEN** the job fetches the combination with git and runs its checks, and starts no `sluice host`

### Requirement: The processes an agent's session starts are measured

A measure SHALL count the processes started each minute on deneb under one agent's session that commits, pushes and runs Bash calls, with main's sluice and plugins and with this change's. It SHALL say how it counted. The change's count SHALL be the lower, and no client of the change's run SHALL start git, `gh` or `wt`.

#### Scenario: The two counts

- **WHEN** one agent's session on deneb commits five times, pushes after each commit and runs twenty Bash calls, once under main's sluice and plugins and once under this change's
- **THEN** the measure gives each run's processes started each minute, by program, the change's count is the lower, and the change's run starts no git, `gh` or `wt` from a client
