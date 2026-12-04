# Spec Delta

## ADDED Requirements

### Requirement: A watch changes nothing

A subscription whose every folder is a watch SHALL start no `sluice host`: where none answers, the watch command SHALL say that no sluice host runs and exit 3. A watch's opening SHALL call for no ask of a remote. For a watch, `sluice host` SHALL note no repository in its index. (`a-read-of-sluice-changes-nothing`)

#### Scenario: A watch with no host

- **WHEN** no `sluice host` runs, and `sluice overview --json --watch --stdin` runs
- **THEN** it says that no sluice host runs, exits 3, and starts none

### Requirement: A repository that only a watch follows is read by looks alone

A repository that a watch follows and that no change noted SHALL be read by looks alone: `sluice host` SHALL bind no worker for it, take no pass of it, and ask its remote nothing. Once a change notes the repository, `sluice host` SHALL serve it as any other. While something follows a repository, `sluice host` SHALL keep watching its files. (`a-read-of-sluice-changes-nothing`)

#### Scenario: A watch of a repository no change noted

- **WHEN** `sluice host` runs, and a watch follows a repository that no change noted, whose `main` holds a submission under test
- **THEN** the watch gets the repository's overview, and `sluice host` takes no pass of it and asks its remote nothing
  (`a_watch_of_an_unserved_repository_takes_looks_alone` in `crates/sluice/src/host_process/tasks.rs`)

#### Scenario: A change notes the repository

- **WHEN** a watch follows a repository that no change noted, and a change of sluice's then runs there
- **THEN** `sluice host` serves the repository, and its readings ask the remote as for any repository it serves
