## MODIFIED Requirements

### Requirement: A subscription follows a worktree

A client SHALL follow a worktree on its subscription with a line `{"worktree": "<folder>"}`, and stop with `{"remove": "<folder>"}`. An `add` of the folder, and a document that ends the folder's documents, SHALL keep its worktree followed. `sluice host` SHALL send one line `{"worktree": {...}}` with `folder`, `repository`, `top`, `branch`, `head`, `ahead`, `behind` and `remotes` when it is asked, and again each time one of them changes. (`reads-go-through-the-resident@69134e5825d7`)

#### Scenario: A worktree followed

- **WHEN** a subscription follows a worktree of a repository whose `main` sluice lands on, on `unit/a`, two commits ahead of `main`, with `origin` at `https://github.com/o/r.git`
- **THEN** the client gets one line whose `branch` is `unit/a`, whose `head` is the worktree's head, whose `ahead` is `{"main": 2}`, whose `behind` is `{"main": 0}`, and whose `remotes` is `{"origin": "https://github.com/o/r.git"}`

#### Scenario: A commit in the worktree

- **WHEN** a subscription follows that worktree, and the worktree commits once
- **THEN** within a second the client gets a line with the new `head` and `ahead` `{"main": 3}`

#### Scenario: The folder's documents added after its worktree

- **WHEN** a subscription follows the worktree of a folder, then reads `{"add": "<folder>"}` for the same folder, and the worktree commits once
- **THEN** the client gets the folder's document, and a line with the new `head`

#### Scenario: A folder in no repository

- **WHEN** a subscription follows a folder that is in no git repository
- **THEN** the client gets one line with that `folder` and `repository` null, and no other line for it

## ADDED Requirements

### Requirement: A worktree's counts are walked only when its head or a branch's revision moves

`sluice host` SHALL keep each followed worktree's `ahead` and `behind` of each branch by the worktree's head and that branch's revision. It SHALL walk the history for a branch again only when the head or that revision moves. A read of the line where neither moved SHALL give the kept counts, walk no history and open no object. A follow that starts, as after a restart, SHALL count once. (`a-read-of-sluices-overview-walks-no-history@c1635c88b06c`)

#### Scenario: Nothing moved

- **WHEN** a subscription follows a worktree two commits ahead of `main`, and the repository's refs change with the worktree's head and `main`'s revision as they were
- **THEN** `sluice host` reads the line again with no object of the repository opened, and the client gets no line
  (`a_line_walks_only_when_its_head_or_a_branchs_revision_moves` in `crates/sluice/src/host_process/worktrees.rs`)

#### Scenario: The head moves

- **WHEN** that worktree commits once
- **THEN** `sluice host` counts it again, and the client gets a line with the new `head`, `ahead` `{"main": 3}` and `behind` `{"main": 0}`
  (`a_line_walks_only_when_its_head_or_a_branchs_revision_moves` in `crates/sluice/src/host_process/worktrees.rs`)

#### Scenario: A branch's revision moves

- **WHEN** `main` moves one commit past the revision the worktree was counted against, a commit that the worktree's head does not hold
- **THEN** `sluice host` counts the worktree against `main` again, and the client gets a line with the same `head` and `ahead`, and `behind` `{"main": 1}`
  (`a_line_walks_only_when_its_head_or_a_branchs_revision_moves` in `crates/sluice/src/host_process/worktrees.rs`)

#### Scenario: A document that lists no branch between two that do

- **WHEN** the repository's next document is one whose read of the queue failed, which lists no branch, and the one after it lists `main` at the revision it had before, with the worktree's head as it was
- **THEN** `sluice host` gives `main`'s counts as it kept them, with no object of the repository opened
  (`a_line_walks_only_when_its_head_or_a_branchs_revision_moves` in `crates/sluice/src/host_process/worktrees.rs`)

#### Scenario: A follow that starts

- **WHEN** `sluice host` starts afresh, and a subscription follows a worktree it never counted
- **THEN** `sluice host` counts it once, and the client gets its `ahead` and `behind`
  (`a_followed_worktree_gets_its_line` in `crates/sluice/tests/end_to_end/resident.rs`)
