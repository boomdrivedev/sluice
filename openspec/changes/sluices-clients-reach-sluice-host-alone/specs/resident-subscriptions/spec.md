# Spec Delta

## ADDED Requirements

### Requirement: A subscription follows a worktree

A client SHALL follow a worktree on its subscription with a line `{"worktree": "<folder>"}`, and stop with `{"remove": "<folder>"}`. An `add` of the folder, and a document that ends the folder's documents, SHALL keep its worktree followed. `sluice host` SHALL send one line `{"worktree": {...}}` with `folder`, `repository`, `top`, `branch`, `head`, `ahead` and `remotes` when it is asked, and again each time one of them changes. (`reads-go-through-the-resident@69134e5825d7`)

#### Scenario: A worktree followed

- **WHEN** a subscription follows a worktree of a repository whose `main` sluice lands on, on `unit/a`, two commits ahead of `main`, with `origin` at `https://github.com/o/r.git`
- **THEN** the client gets one line whose `branch` is `unit/a`, whose `head` is the worktree's head, whose `ahead` is `{"main": 2}`, and whose `remotes` is `{"origin": "https://github.com/o/r.git"}`

#### Scenario: A commit in the worktree

- **WHEN** a subscription follows that worktree, and the worktree commits once
- **THEN** within a second the client gets a line with the new `head` and `ahead` `{"main": 3}`

#### Scenario: The folder's documents added after its worktree

- **WHEN** a subscription follows the worktree of a folder, then reads `{"add": "<folder>"}` for the same folder, and the worktree commits once
- **THEN** the client gets the folder's document, and a line with the new `head`

#### Scenario: A folder in no repository

- **WHEN** a subscription follows a folder that is in no git repository
- **THEN** the client gets one line with that `folder` and `repository` null, and no other line for it

### Requirement: A worktree is followed only in a repository sluice serves

`sluice host` SHALL follow a folder only in a repository that sluice serves: one its index lists, or whose records list a branch, or where a revision it holds has the policy. A folder in any other repository SHALL get one line with `set_up` false, which ends its follow. `sluice host` SHALL note that repository nowhere and ask its remote nothing for the follow. (`a-refused-read-ends-no-watch@ea8e09104f65`, `residents-do-the-network-and-git-work@a2d68cf95ffe`)

#### Scenario: A folder in a repository with no sluice

- **WHEN** a subscription follows a folder of a git repository that has no policy and no records
- **THEN** the client gets one line with that `repository` and `set_up` false, and no other line for it, and the host's index does not list the repository

### Requirement: A worktree's read that fails ends no follow

A read of a followed worktree that fails SHALL end no follow. `sluice host` SHALL send the last line with `error`, the failure's words, and read again at the next event or its backstop. Only a folder that no folder up from it holds a repository in SHALL read as one with `repository` null. (`a-refused-read-ends-no-watch@ea8e09104f65`)

#### Scenario: A read that fails

- **WHEN** a subscription follows a worktree, and a read of it fails while its branch's file holds no commit id
- **THEN** the client gets the last line with `error` in the failure's words, and once the branch's file holds a commit again, a line with the new `head` and no `error`

### Requirement: A worktree's line is read from file events and once a minute

`sluice host` SHALL read a followed worktree again when a file event comes for its repository's refs, its `packed-refs`, its config or the worktree's `HEAD`. `sluice host` SHALL also read it at its one backstop, once a minute, and SHALL hold no timer for one worktree. It SHALL send a line only where the read differs from the last line sent. (`residents-learn-of-change-from-events-and-poll-once-a-minute-as-a-backstop@93e1b76a8138`)

#### Scenario: A branch moved by another worktree

- **WHEN** a subscription follows a worktree on `unit/a`, and `main` lands a submission from another worktree
- **THEN** the client gets a line with the new `ahead` of `main`, and its `head` unchanged

#### Scenario: An event missed

- **WHEN** the system refuses a watch of the repository, and the worktree commits once
- **THEN** within a minute and a second the client gets a line with the new `head`

#### Scenario: Nothing changed

- **WHEN** a subscription follows a worktree, and a minute passes with no change to it
- **THEN** the client gets no line for it

### Requirement: The watch command follows a worktree named on its input

`sluice overview --json --watch --stdin` SHALL take a line `worktree <folder>` on its input, and follow that worktree on its subscription. It SHALL print each `worktree` line it gets as one line with `worktree` in it. `remove <folder>` SHALL stop it. (`one-subscription-per-plugin@57eb4dfbd366`)

#### Scenario: A worktree on the watch's input

- **WHEN** `sluice overview --json --watch --stdin` reads `add <repository>` and `worktree <worktree>`
- **THEN** it prints the repository's overview and the worktree's line, and holds one connection to `sluice host`
