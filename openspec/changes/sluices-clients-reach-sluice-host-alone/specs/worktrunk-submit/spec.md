# Spec Delta

## ADDED Requirements

### Requirement: wt submit asks sluice host in its own process

`wt submit` SHALL ask `sluice host` on its socket, in its own process, each thing it asked by starting `sluice`: what stands, a submit, a wait and a release. Its output and its exit SHALL be those of the `sluice` command it asks as. It SHALL start no `sluice`. (`clients-never-fetch-or-start-a-tool@8aa9c57f19b2`, `wt-submit-is-sluice-submit-and-removes-the-worktree-on-landing@96ff9eeebca7`)

#### Scenario: A waiting submit that lands

- **WHEN** `sluice host` serves the repository, and `wt submit main --timeout 9m --json` runs in a worktree whose submission then lands, with a `sluice` and a `wt` on its `PATH` that each record their call
- **THEN** it prints what `sluice submit main --no-wait --json` and `sluice wait` print, exits 0, removes the worktree, and the only call recorded is `wt remove`

#### Scenario: A run again while the submission waits

- **WHEN** a submission of the worktree's head stands on `main`, and `wt submit main --timeout 9m` runs there and times out
- **THEN** it exits 5 as `sluice wait` does, and no `sluice` is started

### Requirement: wt submit reads worktrunk's setting from its file

`wt submit` SHALL read worktrunk's `[merge] remove` from worktrunk's user config file: `$XDG_CONFIG_HOME/worktrunk/config.toml`, else `~/.config/worktrunk/config.toml`. Where the file or the key is missing or cannot be read, it SHALL remove, as worktrunk does. It SHALL start no `wt` to read it.

#### Scenario: Removal turned off

- **WHEN** worktrunk's user config file holds `[merge]` with `remove = false`, and a waiting `wt submit main` lands
- **THEN** the worktree stays, and no `wt` is started

#### Scenario: No config file

- **WHEN** worktrunk's user config file does not exist, and a waiting `wt submit main` lands
- **THEN** the worktree is removed with `wt remove`, and no other `wt` is started
