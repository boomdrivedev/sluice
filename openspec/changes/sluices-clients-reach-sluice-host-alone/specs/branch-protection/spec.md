# Spec Delta

## ADDED Requirements

### Requirement: The hook's script starts sluice only to decide

The hook's script SHALL start the installed `sluice` only in git's `prepared` state, the one that decides. It SHALL read its input and find its own folder with shell built-ins, and start no other program but the hook it chains. In every other state it SHALL read its whole input and start nothing but that chained hook. (`clients-never-fetch-or-start-a-tool@8aa9c57f19b2`, `the-hook-runs-the-sluice-that-installed-it@10c9c99ccc85`)

#### Scenario: One commit

- **WHEN** a worktree of a repository sluice protects commits once on `unit/a`, the hook installed and no hook chained
- **THEN** the hook's script starts one `sluice` for the commit's ref transaction, and no `cat` and no `dirname`

#### Scenario: A chained hook in every state

- **WHEN** a hook was in place before sluice's, and a worktree commits once
- **THEN** the chained hook runs in each state with the whole transaction on its input, as before this change

### Requirement: sluice host finds a repository's hooks folder with no git

`sluice host` SHALL find a repository's hooks folder, as git finds it through `core.hooksPath`, and whether a worktree tracks it, in its own process. It SHALL NOT start git to find them. (`residents-do-the-network-and-git-work@a2d68cf95ffe`)

#### Scenario: A hooks folder that core.hooksPath names

- **WHEN** a repository's `core.hooksPath` names a folder outside its worktrees, and `sluice protect` runs there with a `git` on the `PATH` of `sluice host` that records each call
- **THEN** sluice's hook is installed in that folder, and no git call is recorded
