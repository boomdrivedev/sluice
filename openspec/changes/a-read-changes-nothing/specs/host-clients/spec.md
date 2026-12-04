# Spec Delta

## MODIFIED Requirements

### Requirement: A command opens no repository on a host that sluice host serves

Each `sluice` command but `sluice job`, `sluice supervise` and `sluice credential` SHALL reach `sluice host` through its socket. It SHALL NOT open a repository, run git, run `gh`, run a credential command or call the forge or AWS. A command that changes something MAY start `sluice host` where none answers and no service manager keeps one; a read SHALL NOT. (`clients-never-fetch-or-start-a-tool@8aa9c57f19b2`, `a-read-of-sluice-changes-nothing`)

#### Scenario: A command answered by sluice host

- **WHEN** `sluice host` serves a repository, and `sluice status --json` runs in a worktree of it
- **THEN** it prints the status that `sluice host` answers, with the exit it gives

#### Scenario: A usage refused before the repository

- **WHEN** `sluice submit --check` names two worktrees
- **THEN** it refuses the usage in the words it used before, and asks `sluice host` nothing

## ADDED Requirements

### Requirement: A read starts no sluice host

The home view, `sluice status`, `sluice overview` with or without `--watch`, `sluice submit --check`, `sluice submit --status`, `sluice inbox`, `sluice protect --list`, `sluice forge check` and `sluice pool check` SHALL reach `sluice host` only where one answers. Where none answers, each SHALL start none, SHALL make no folder of the host's state, and SHALL exit 3. (`a-read-of-sluice-changes-nothing`, `the-service-manager-starts-each-resident`)

#### Scenario: Each read with no host

- **WHEN** no `sluice host` runs for the host's state folder, the repository's hooks folder holds a hook that names another sluice, and each read runs in a worktree of the repository
- **THEN** each says that no sluice host runs and exits 3, no `sluice host` runs after it, the host's state folder holds what it held, and the repository's hooks and refs are as they were
  (`a_read_with_no_host_starts_none_and_changes_nothing` in `crates/sluice/tests/end_to_end/commands.rs`)

#### Scenario: An older host that answers

- **WHEN** a `sluice host` of an older sluice answers, and `sluice status main` runs
- **THEN** the older host hands over to the status's sluice, as for each command, and where it ends instead, the status starts none and says that no sluice host runs

#### Scenario: A change with no host

- **WHEN** no `sluice host` runs, and a waiting-free submit of a worktree's head to `main` runs
- **THEN** a `sluice host` is running, and it holds the submission

### Requirement: A read with no host says that none runs

A read that no `sluice host` answers SHALL say on standard error that no sluice host runs and that a read starts none, and SHALL name `sluice daemon`. With `--json`, the one document on its output SHALL be the error document. Where the host's settings say `[daemon] managed`, its words SHALL name the service manager, the socket and the setting. (`a-read-of-sluice-changes-nothing`)

#### Scenario: A read's words

- **WHEN** no `sluice host` runs, and `sluice status main` runs
- **THEN** its standard error says that no sluice host runs and names `sluice daemon`, and its output holds nothing

#### Scenario: Under a service manager

- **WHEN** the host's settings say `[daemon] managed = true`, no `sluice host` answers, and `sluice overview` runs
- **THEN** it says that the service manager runs `sluice daemon`, naming the socket and the setting, exits 3, and starts none

#### Scenario: A read for a reader of JSON

- **WHEN** no `sluice host` runs, and `sluice status main --json` runs
- **THEN** its output is one error document whose message says that no sluice host runs, and whose `next` names `sluice daemon`
