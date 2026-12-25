# host-clients

## MODIFIED Requirements

### Requirement: A read starts no sluice host

The home view, `sluice status`, `sluice overview` with or without `--watch`, `sluice submit --check`, `sluice submit --status`, `sluice inbox`, `sluice protect --list`, `sluice check --status`, `sluice forge check` and `sluice pool check` SHALL reach `sluice host` only where one answers. Where none answers, each SHALL start none, SHALL make no folder of the host's state, and SHALL exit 3. (`a-read-of-sluice-changes-nothing`, `the-service-manager-starts-each-resident`)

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
