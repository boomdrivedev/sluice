# plugin-guard Specification

## Purpose
Keeping a Claude Code session off the branches sluice protects (core.4).

## Requirements

### Requirement: A push or merge onto a protected branch is refused

The plugin's Bash guard SHALL refuse `git push` to a protected branch,
`git merge` or `git update-ref` onto one, and `gh pr merge` into one, naming
`sluice submit <branch>` instead, and SHALL let every other command through.

#### Scenario: A push to main

- **WHEN** in a repository whose policy protects `main`, a session runs
  `git push origin HEAD:main`
- **THEN** the call is refused with a reason naming `sluice submit main`

#### Scenario: A push of the agent's own branch

- **WHEN** the same session runs `git push origin unit/x`
- **THEN** the call goes through

#### Scenario: Not a sluice repository

- **WHEN** a session in a repository with no `.config/sluice.toml` runs
  `git push origin main`
- **THEN** the call goes through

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

### Requirement: A session cannot set aside a result

The guard SHALL refuse a Bash command in an agent's session that runs
`sluice set-aside`, and SHALL say that setting aside a result is the
operator's.

#### Scenario: An agent sets aside its own fail

- **WHEN** an agent runs `sluice set-aside cli:tools --at 2026-10-17T13:05:32Z --reason x`
- **THEN** the guard refuses it and names the operator

### Requirement: The guard and the session note wait for sluice host a few seconds at most

`sluice guard` SHALL wait for `sluice host`'s judgment for a deadline of its own, a few seconds, named in the code. Past it, it SHALL say so on its standard error and let the call through. `sluice protect --list` SHALL wait for `sluice host`'s answer for a deadline of its own, a few seconds. Past it, it SHALL say so and exit 3, and the session note SHALL say nothing. (`clients-never-fetch-or-start-a-tool@8aa9c57f19b2`)

#### Scenario: A host that does not answer the guard

- **WHEN** `sluice host` takes the guard's request and does not answer within the guard's deadline
- **THEN** `sluice guard` says that the host did not answer within its deadline, prints nothing on its standard output, and exits 0

#### Scenario: A host that does not answer the session note

- **WHEN** `sluice host` takes `sluice protect --list --json` and does not answer within its deadline
- **THEN** the command says that the host did not answer within its deadline and exits 3, and the plugin adds no note

### Requirement: The guard asks sluice host

The plugin's Bash guard SHALL hand a Bash call that names `git` with `push`, `merge` or `update-ref`, or `gh` with `pr merge`, to `sluice guard`. `sluice guard` SHALL send the command and its folder to `sluice host`, which SHALL judge each destination by the patterns of the policy committed at the folder's head. The guard SHALL start no git and no `gh`. (`reads-go-through-the-resident@69134e5825d7`)

#### Scenario: A push to main with no git

- **WHEN** in a repository whose policy protects `main`, a session runs `git push origin HEAD:main`
- **THEN** the call is refused with a reason naming `sluice submit main`

#### Scenario: A push of the checked-out branch

- **WHEN** a worktree has `main` checked out under a policy that protects `main`, and a session there runs `git push`
- **THEN** the call is refused with a reason naming `sluice submit main`

### Requirement: The guard reads a pull request's base through sluice host

For `gh pr merge`, `sluice host` SHALL find the pull request's base among the open pull requests it holds for the repository: the one the call names, else the one whose head is the folder's branch. It SHALL read the forge no more for the guard. Where it holds no such request, the guard SHALL refuse where the policy takes pull requests on any branch, as before this change where the base could not be read. (`one-forge-read-per-repository-per-interval@b3b6757cea2d`)

#### Scenario: A pull request into main

- **WHEN** `main` takes pull requests, sluice holds open pull request 12 into `main`, and a session runs `gh pr merge 12`
- **THEN** the call is refused with a reason naming `sluice submit main`, no `gh` is started, and the forge is read no more than at the host's interval

#### Scenario: A pull request sluice does not hold

- **WHEN** no branch of the policy takes pull requests, and a session runs `gh pr merge 13`
- **THEN** the call goes through, and the forge's ruleset judges the merge

### Requirement: The guard starts no program for any other Bash call

For a Bash call whose input names no `git` with `push`, `merge` or `update-ref` and no `gh` with `pr merge`, the guard SHALL let the call through and start no program. It SHALL read its input with the shell's built-ins.

#### Scenario: A listing

- **WHEN** a session runs `ls -la`, and the `sluice` on the guard's `PATH` would refuse every call
- **THEN** the call goes through, and the guard says nothing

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
