# Spec Delta

## MODIFIED Requirements

### Requirement: A session is told which branches are protected

At session start in a repository whose policy protects branches, in a
folder of a worktree that no submitter claims, the plugin SHALL add one
short note naming them and the submit command, and saying that an agent
the session starts to work in a worktree submits its own work through
sluice from there, never the user.

#### Scenario: Session start

- **WHEN** a session starts in a worktree of a repository protecting `main`
- **THEN** its context says `main` lands through `sluice submit main`

#### Scenario: Agents the session starts

- **WHEN** a session starts in a repository protecting `main`
- **THEN** its context says an agent it starts in a worktree submits its own work through sluice from that worktree, and that the user is never asked to run `sluice submit`

### Requirement: The session start reads the protected branches through sluice host

At session start in a folder inside a git worktree, the plugin SHALL read the protected branches with one `sluice protect --list --json`, which `sluice host` answers from the policy committed at the folder's head. It SHALL start no git and no `sluice --version`. In a folder in no git worktree, found with the shell's built-ins, it SHALL say nothing and start no `sluice`.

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

## ADDED Requirements

### Requirement: With no sluice host, the note says how work lands

Where `sluice protect --list` says that no sluice host runs, and the worktree holds `.config/sluice.toml`, the note SHALL say that the repository lands work through sluice, that no sluice host runs to read which branches it protects, and that the session lands its work through sluice and never merges or pushes onto a branch that sluice lands on.

#### Scenario: No sluice host runs to read the branches

- **WHEN** a session starts in a worktree of a repository with `.config/sluice.toml`, and `sluice protect --list --json` exits 3 saying that no sluice host runs
- **THEN** the note says that the repository lands work through sluice, that no sluice host runs to read the protected branches, and that the session never merges or pushes onto a branch that sluice lands on

### Requirement: In a claimed worktree the note names its submitter

`sluice protect --list --json` in a claimed worktree SHALL give its
claim as `submitter`, with its socket and branch. At session start there,
the note SHALL name the protected branches, tell the session to run
`sluice inbox` first as in any worktree, say that only the submitter at
that socket submits the branch and that the session commits its work and
never submits it, and name no submit or wait command.

#### Scenario: Session start in a claimed worktree

- **WHEN** a session starts in a worktree on `change/x` of a repository protecting `main`, claimed for the socket `S`
- **THEN** its context names `main`, tells the session to run `sluice inbox` first, says that only the submitter at `S` submits `change/x`, and tells the session to commit its work and never to submit it, and it holds no `sluice submit`, `wt submit` or `sluice wait`

#### Scenario: The read gives the claim

- **WHEN** `sluice protect --list --json` runs in that worktree
- **THEN** its document holds `protected` as before, and `submitter` with `S` and `change/x`; in a worktree no submitter claims it holds no `submitter`
