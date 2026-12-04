# Spec Delta

## MODIFIED Requirements

### Requirement: The session start reads the protected branches through sluice host

At session start in a folder inside a git worktree, the plugin SHALL read the protected branches with one `sluice protect --list --json`, which `sluice host` answers from the policy committed at the folder's head. It SHALL start no git and no `sluice --version`. In a folder in no git worktree, found with the shell's built-ins, it SHALL say nothing and start no `sluice`. Where `sluice protect --list` says that no sluice host runs, and the worktree holds `.config/sluice.toml`, the note SHALL say that the repository lands work through sluice, that no sluice host runs to read which branches it protects, and that the session lands its work through sluice and never merges or pushes onto a branch that sluice lands on.

#### Scenario: Session start

- **WHEN** a session starts in a worktree of a repository protecting `main` and `bolt/*`
- **THEN** its context names `main` and `bolt/*`

#### Scenario: Outside git

- **WHEN** a session starts in a folder that is in no git worktree
- **THEN** the plugin adds no note

#### Scenario: A sluice that cannot list

- **WHEN** a session starts in a worktree, and the `sluice` on the `PATH` refuses `protect --list`
- **THEN** the note says the installed sluice is older than the plugin, and names the setting-up-sluice skill

#### Scenario: No sluice host runs

- **WHEN** a session starts in a worktree of a repository with `.config/sluice.toml`, and `sluice protect --list --json` says that no sluice host runs and exits 3
- **THEN** the note says that no sluice host runs to read the protected branches, and that the session lands its work through sluice
