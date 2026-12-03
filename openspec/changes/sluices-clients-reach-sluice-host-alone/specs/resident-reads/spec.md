# Spec Delta

## ADDED Requirements

### Requirement: sluice host reads a worktree with no git process

`sluice host` SHALL read a worktree's top, its branch, its head, its uncommitted paths, its lock, a branch's history, a revision named in a folder, a remote's address and a repository's hooks folder in its own process. It SHALL NOT start git to read them. (`residents-do-the-network-and-git-work@a2d68cf95ffe`)

#### Scenario: A submit's session with no git

- **WHEN** `sluice host` runs with a `git` on its `PATH` that records each call, and a worktree with one uncommitted file and one untracked file runs `sluice submit main --status --json`
- **THEN** the answer names the worktree's branch, its head and both paths in the entries `git status --porcelain=v1 -z --untracked-files=all` gives, and no git call is recorded

#### Scenario: A place's checkout is clean or not with no git

- **WHEN** `sluice host` releases a held checkout that holds one ignored file, with a `git` on its `PATH` that records each call but `git worktree remove` and `git worktree prune`
- **THEN** it reads the checkout as not clean, as before this change, and records no other git call

### Requirement: git stays a worker only where it reaches a remote or changes the repository

`sluice host` SHALL start git only to fetch, to push, to list a remote's refs, to form a combination's tree, and to add, unlock, remove or prune a worktree. Each such call SHALL run as a worker of `sluice host`, under sluice's one retry policy where it reaches a remote. (`every-call-to-a-remote-runs-under-one-retry-policy@eed044751088`)

#### Scenario: A round's git calls

- **WHEN** `sluice host` runs a round of `main`, kept on a remote, that lands one submission, with a `git` on its `PATH` that records each call
- **THEN** each recorded call is a `fetch`, a `push`, an `ls-remote --refs`, a `merge-tree` or a `worktree` change

### Requirement: A setup command is an ask of sluice host

`sluice forge check`, `sluice init actions`, `sluice init codebuild` and `sluice pool check` SHALL send their folder, their arguments, and `GH_TOKEN`, `GITHUB_TOKEN`, `AWS_PROFILE` and `AWS_REGION` from their environment where set, to `sluice host`. `sluice host` SHALL run the command and send its output and its exit. (`residents-do-the-network-and-git-work@a2d68cf95ffe`, `one-github-client-per-host@786dccccffe1`)

#### Scenario: forge check through sluice host

- **WHEN** `sluice host` serves a repository whose host settings name the app by a credential command, and `sluice forge check main` runs in a worktree with a `git`, a `gh` and the credential command on its `PATH` each recording its call
- **THEN** the command prints the findings that it printed before this change, with the same exit, and no call is recorded in the command's process

#### Scenario: init actions writes its files through sluice host

- **WHEN** `sluice init actions` runs in a working copy whose `origin` names `trunk` as its default branch, with no git on its `PATH`
- **THEN** the workflows are written in the working copy with `refs/heads/trunk` as the signer's ref, and the command exits 0

#### Scenario: pool check with the caller's profile

- **WHEN** `sluice pool check main` runs with `AWS_PROFILE=ops` in its environment and no `--profile`
- **THEN** `sluice host` reads the pools as the profile `ops`, as the command did in its own process before this change
