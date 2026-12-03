# Spec Delta

## ADDED Requirements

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
