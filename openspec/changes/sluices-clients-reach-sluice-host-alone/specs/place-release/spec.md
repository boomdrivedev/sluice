# Spec Delta

## MODIFIED Requirements

### Requirement: A worktree sluice holds nothing for is released by the policy's release command

`sluice release` in a worktree of the repository that sluice holds no
ports, runs or record for SHALL have `sluice host` run the release
command named by the policy of the repository's default branch, read at
its current revision. It SHALL run it at the worktree's top as a held
worktree's release runs it: under the executor the policy's limits
choose, entering the toolchain alone, with a scratch its own record
names and no ports (95, 34, 56; rules core.10, core.30, core.46).

#### Scenario: A release that leaves a mark

- **WHEN** `sluice host` serves the repository, and a worktree on
  `unit/a`, in which `sluice exec` never ran, is released with
  `sluice release`, and `main`'s policy names a release command that
  writes the folder it runs in to a mark file
- **THEN** the mark names the worktree, the command says the worktree
  was released and exits 0, and `sluice status` lists no worktree held
  (`an_unheld_worktrees_release_runs_its_release_command` in
  `crates/sluice/tests/exec.rs`)

### Requirement: Nothing to release only where no release command is named

In a worktree sluice holds nothing for, `sluice release` SHALL say
`nothing to release` and exit 0 only where the default branch's policy
names no release command, or where the folder is in no worktree of the
repository. Where the default branch or its policy cannot be read, the
release SHALL fail, exit 1, naming the branch and the words it was
refused with, and run nothing (rule core.10). `sluice host` SHALL read
the policy; the command SHALL read nothing.

#### Scenario: A policy that cannot be read

- **WHEN** `sluice host` serves the repository, `main`'s policy names a
  key sluice does not know, and `sluice release` runs in a worktree
  sluice holds nothing for
- **THEN** the command exits 1 naming `main`, and nothing is run
  (`an_unheld_worktrees_release_runs_its_release_command`)

#### Scenario: A policy that names no release command

- **WHEN** `sluice host` serves the repository, and `sluice release`
  runs in a worktree sluice holds nothing for, under a policy that names
  no release command
- **THEN** it says `nothing to release` and exits 0
  (`equip_adopts_nothing` in `crates/sluice/tests/equip_tools.rs`)

## ADDED Requirements

### Requirement: A worktree's release with no sluice host frees nothing

Where no `sluice host` answers, `sluice release` of a worktree SHALL say that no sluice host answers and that nothing was released, and exit 0. It SHALL start no `sluice host`, open no repository, run no git, fetch nothing, ask no token and run no release command. (`a-worktrees-release-that-frees-nothing-writes-nothing-and-starts-no-host-process@654dbdd80fb0`, `clients-never-fetch-or-start-a-tool@8aa9c57f19b2`)

#### Scenario: No host answers

- **WHEN** no `sluice host` runs for the host's state folder, and `sluice release` runs in a worktree whose policy keeps `main` on a remote and names a release command, with a `git` on its `PATH` that records each call
- **THEN** it says no sluice host answers and nothing was released, exits 0, no git call is recorded, the release command did not run, and no `sluice host` runs after it
