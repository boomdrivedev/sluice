# resident-reads Specification

## Purpose
`sluice host` answers each read of sluice's state from the state that it keeps. A read command sends its folder to `sluice host` and prints the answer. It reads nothing itself. `sluice host` answers only the requests of its own release.

## Requirements

### Requirement: sluice host answers each read from the state that it keeps

`sluice host` SHALL answer a status, an overview without `--watch`, the home view, a forecast, `sluice inbox`, `sluice outcomes` and a wait's record. Each answer SHALL be the command's output on standard output and standard error, and its exit code. The client SHALL print the answer and SHALL exit with that code. (`reads-go-through-the-resident@69134e5825d7`)

#### Scenario: A status in text and in JSON

- **WHEN** `#4` is queued on `main`, and `sluice status main` and `sluice status main --json` run
- **THEN** each prints `main`'s queue with `#4`, as a status printed it before this change, and exits 0

#### Scenario: The home view

- **WHEN** a worktree submitted `#4` to `main`, and `sluice` runs in that worktree with no command
- **THEN** it prints the worktree's home view with `#4`, and exits 0

#### Scenario: Outcomes after a position

- **WHEN** `#4`, submitted from a worktree, landed on `main`, and `sluice outcomes --json` runs in the repository with no git on its `PATH`
- **THEN** it prints a document whose `outcomes` holds `#4`'s landing, and exits 0

### Requirement: A read command sends its folder and reads nothing

A read command SHALL send its folder to `sluice host`. `sluice host` SHALL find the repository, the worktree, the branch and the head from the folder. The read command SHALL NOT run git. It SHALL NOT read a file of the repository, of the records or of the results.

Before: a read command found its repository with git, and read the records itself. Now: `sluice host` does both. (`reads-go-through-the-resident@69134e5825d7`)

#### Scenario: A status with no git

- **WHEN** `sluice host` runs, `#4` is queued on `main`, and `sluice status main --json` runs with no git on its `PATH`
- **THEN** it prints `main`'s queue with `#4`, and exits 0

#### Scenario: A folder in no repository

- **WHEN** `sluice status main` runs in a folder that is in no git repository
- **THEN** it prints the error that a status printed there before this change, and exits with the same code

### Requirement: A read past its bound is answered from the last state

Where `sluice host` has not read a change's state within the read's bound, or that read failed, it SHALL answer from the state that it last kept. It SHALL say on standard error when it last read the repository. Where no `sluice host` answers, the read command SHALL start none, SHALL say that no sluice host runs, and SHALL exit 3. (`reads-go-through-the-resident@69134e5825d7`)

#### Scenario: A host process held in a slow reading

- **WHEN** the remote of `main` does not answer, so the reading of the repository does not end, and `sluice status main` runs
- **THEN** it is answered at once with `main`'s queue as `sluice host` holds it, and exits 0

#### Scenario: The host's own files are not read in time

- **WHEN** a command told of a change, and the read of its state does not end within the read's bound
- **THEN** a status prints `main`'s queue as `sluice host` last kept it, says when that was, and exits 0
  (`a_read_past_its_bound_answers_from_the_held_state` in `crates/sluice/src/host_process/tasks.rs`)

#### Scenario: A state read that fails

- **WHEN** the read of a change's state fails
- **THEN** a status that waits for it is answered then, not at its bound, as not current, and the host's log names the repository and the failure
  (`a_failed_state_read_ends_the_reads_wait` in `crates/sluice/src/host_process/tasks.rs`)

#### Scenario: No host process answers

- **WHEN** a process holds the socket of `sluice host`, answers `hello`, and closes the connection when `sluice status main` asks `status`
- **THEN** the status says that sluice's host process did not answer, reads no record, and exits 3

### Requirement: sluice host answers another tool on its socket

Any process that speaks the protocol on the socket of `sluice host` SHALL get the same answers as a sluice command. It SHALL NOT need to start a sluice command to read sluice's state. (`flume-has-a-resident@49876bc5c73c`)

#### Scenario: A client of another tool

- **WHEN** a test client, which is no sluice command, says `hello` on the socket and asks `status` of `main` for a worktree's folder
- **THEN** it gets the output that `sluice status main` prints, and no sluice command was started

### Requirement: sluice host names its version to a request that it does not know

`sluice host` SHALL answer a request that it does not know with an error. The error SHALL name the client's version and the version of `sluice host`, and SHALL say to run sluice of that version. `sluice host` SHALL NOT answer `read`, `follow` or `room`. A newer command SHALL have an older `sluice host` hand over before it asks.

Before: `sluice host` answered each request of each earlier release. Now: it answers only the requests that a command of its own release sends.

#### Scenario: An older one-shot read

- **WHEN** a client says `hello` as sluice 0.97.0 to a newer `sluice host`, and asks `read` of a repository
- **THEN** it gets an error that names 0.97.0 and the version of `sluice host`, and says to run sluice of that version
- **AND** `sluice host` read nothing for it

#### Scenario: An older watch

- **WHEN** a client says `hello` as sluice 0.97.0 to a newer `sluice host`, and asks `follow` of a repository as a watch
- **THEN** it gets the same error, and `sluice host` writes no file under `readers/` for that repository

#### Scenario: A newer command at an older host process

- **WHEN** an older `sluice host` that does not know `status` answers a newer `sluice status main` with an error
- **THEN** the status names the version of that `sluice host`, reads no record, and exits 3

### Requirement: A read gives one version of a branch's records whole

A read of a branch's records in the host's own files SHALL give one
version of the records whole, also while a round writes them. It SHALL
NOT fail because a write moved a file during the read. It SHALL NOT give
files of two versions (131, core.41).

#### Scenario: A status while a round lands

- **WHEN** a round lands a submission on `main` and moves it to the
  finished records while `sluice status main --json --all` reads them
- **THEN** the status gives `main`'s submissions at one version, the
  landed one once, and exits 0
  (`a_read_beside_writes_is_one_version_whole` in
  `crates/sluice/tests/in_process/local_files.rs`)

### Requirement: sluice host reads a worktree with no git process

`sluice host` SHALL read a worktree's top, its branch, its head, its uncommitted paths, its lock, a branch's history, a revision named in a folder, a remote's address and a repository's hooks folder in its own process. It SHALL NOT start git to read them. (`residents-do-the-network-and-git-work@a2d68cf95ffe`)

#### Scenario: A submit's session

- **WHEN** a worktree with one uncommitted file and one untracked file runs `sluice submit main --status --json`
- **THEN** the answer names the worktree's branch, its head and both paths in the entries `git status --porcelain=v1 -z --untracked-files=all` gives

#### Scenario: A place's checkout is clean or not

- **WHEN** `sluice host` releases a held checkout that holds one ignored file
- **THEN** it reads the checkout as not clean, as before this change

### Requirement: git stays a worker only where it reaches a remote or changes the repository

`sluice host` SHALL start git only to fetch, to push, to list a remote's refs, to form a combination's tree, and to add, unlock, remove or prune a worktree. Each such call SHALL run as a worker of `sluice host`, under sluice's one retry policy where it reaches a remote. (`every-call-to-a-remote-runs-under-one-retry-policy@eed044751088`)

#### Scenario: A round that lands

- **WHEN** `sluice host` runs a round of `main`, kept on a remote, that lands one submission
- **THEN** `main` on the remote moves to the submission's landing, and the round's place is released

### Requirement: A setup command is an ask of sluice host

`sluice forge check`, `sluice init actions`, `sluice init codebuild` and `sluice pool check` SHALL send their folder, their arguments, and `GH_TOKEN`, `GITHUB_TOKEN`, `AWS_PROFILE` and `AWS_REGION` from their environment where set, to `sluice host`. `sluice host` SHALL run the command and send its output and its exit. (`residents-do-the-network-and-git-work@a2d68cf95ffe`, `one-github-client-per-host@786dccccffe1`)

#### Scenario: forge check through sluice host

- **WHEN** `sluice host` serves a repository whose host settings name the app by a credential command, and `sluice forge check main` runs in a worktree
- **THEN** the command prints the findings that it printed before this change, with the same exit

#### Scenario: init actions writes its files through sluice host

- **WHEN** `sluice init actions` runs in a working copy whose `origin` names `trunk` as its default branch
- **THEN** the workflows are written in the working copy with `refs/heads/trunk` as the signer's ref, and the command exits 0

#### Scenario: pool check with the caller's profile

- **WHEN** `sluice pool check main` runs with `AWS_PROFILE=ops` in its environment and no `--profile`
- **THEN** `sluice host` reads the pools as the profile `ops`, as the command did in its own process before this change

### Requirement: sluice host changes nothing for a read

For a read, `sluice host` SHALL install and put back no hook, SHALL note no repository in its index, SHALL make no task of a repository, SHALL make no reading due, SHALL take no pass and SHALL call for no ask of a remote. It SHALL write no record and no ref for a read, but the hand-over that `sluice inbox` records. A command that changes something SHALL keep what it does. (`a-read-of-sluice-changes-nothing`, `the-round-pushes-an-outcome-at-most-once@a0cf3c266a25`)

#### Scenario: A read beside a hook of another sluice

- **WHEN** `sluice host` runs, the repository's hooks folder holds sluice's hook naming a sluice at another path, and `sluice status main`, `sluice overview --json` and `sluice submit main --check` run
- **THEN** the hook names the other sluice as before, the repository's refs are as they were, and the host's index holds what it held
  (`a_read_beside_a_host_changes_nothing` in `crates/sluice/tests/end_to_end/commands.rs`)

#### Scenario: A read takes no hook's part

- **WHEN** `sluice host` answers a status, an overview, the home view, a forecast, an inbox, `sluice submit --status` or a subscription's watch folder
- **THEN** it writes no hook for it, while a submit, a wait and a step install the hook and every other change puts it back
  (`what_each_request_does_with_the_hook` in `crates/sluice/src/host_process/protection.rs`)

#### Scenario: A read makes no reading of its own

- **WHEN** `sluice host` holds a repository whose last reading began after the last command's change, and a one-shot read asks for it
- **THEN** the read is answered from that reading at once, and no reading begins for it
- **AND** where the host holds no task of the repository, the read makes none
  (`a_kept_reading_makes_no_reading_and_no_task` in `crates/sluice/src/host_process/tasks.rs`)

#### Scenario: A read after a change

- **WHEN** a command told `sluice host` of a change, and a one-shot read asks before the read of the state that the change wrote ends
- **THEN** the read waits for that state read, within its bound, and is answered from it, and no reading begins for the read
  (`a_kept_reading_waits_for_a_changes_state_read` in `crates/sluice/src/host_process/tasks.rs`)

### Requirement: A listing of previews or a wait starts no queue

`sluice previews` and `sluice wait` SHALL start no queue. Where the host serves no queue of the repository, `sluice host` SHALL note nothing, put back no hook, make none of the queue's state and take no pass for either. `sluice previews` SHALL say that the repository has no queue on this host and exit 0, and `--json` SHALL print `[]`. `sluice wait` SHALL say that there is nothing to wait for and exit 1. (`a-read-of-sluice-changes-nothing`)

#### Scenario: A listing and a wait in a repository with no queue

- **WHEN** `sluice host` runs, its index lists no repository, no drive of the host registers one, and `sluice previews`, `sluice previews --json` and `sluice wait main` run in a worktree of a repository with a policy
- **THEN** the listing says `no previews: this repository has no queue on this host` and exits 0, its JSON is `[]`, and the wait says that there is nothing to wait for and exits 1
- **AND** the index, sluice's state in the repository, the hook and the refs are as they were
  (`a_listing_or_a_wait_starts_no_queue` in `crates/sluice/tests/end_to_end/commands.rs`)

#### Scenario: What a listing and a wait say

- **WHEN** `sluice host` answers a listing or a wait of a repository that its index does not list and its drives do not register, with `--json` or without
- **THEN** the wait's error document is of kind `not_found`, and names `sluice submit <branch>` where the wait names a branch
- **AND** a repository that the index lists is answered as before, and one that the host serves for a drive that registers it is answered the same way
  (`a_listing_or_a_wait_of_a_repository_with_no_queue_says_so` in `crates/sluice/src/host_process/no_queue.rs`)

#### Scenario: An index that cannot be read

- **WHEN** `sluice host` cannot read its index as it answers a listing or a wait
- **THEN** the command starts no queue, says what could not be read, and exits 3
  (`an_index_that_cannot_be_read_starts_no_queue` in `crates/sluice/src/host_process/no_queue.rs`)

### Requirement: A read holds each change before its ask and waits for no pass

`sluice host` SHALL answer a status, an overview, the home view, a forecast, an inbox and an outcomes read with every change that it made or was told of before the ask. The read SHALL wait for no round or pass of the queue, no settle and no call to a remote. (`a-read-holds-each-change-before-its-ask-and-waits-for-no-pass@02f08bc0be1a`)

#### Scenario: Four reads during a long pass

- **WHEN** a submission under test is withdrawn, the pass that follows is held for 25 seconds by one checkout's release command, and `sluice status main`, `sluice overview`, `sluice submit main --check` and `sluice inbox` run during it
- **THEN** each answers before the release command ends, with no warning of when the repository was last read, and the status and the overview show the submission withdrawn
  (`reads_during_a_held_pass_hold_the_change_before_them` in `crates/sluice/tests/end_to_end/resident.rs`)

#### Scenario: A change after the ask

- **WHEN** a read waits for the state that one change wrote, and a command tells `sluice host` of another change
- **THEN** the read is answered once the first change's state is read, and waits for nothing of the second
  (`a_read_waits_for_no_change_after_its_ask` in `crates/sluice/src/host_process/tasks.rs`)

### Requirement: Each change has its own read of the state it wrote

`sluice host` SHALL read the state of a repository at once after each change that it made or was told of, beside the pass in flight. That read SHALL ask no remote and no forge. Changes that come during it SHALL make one more after it, however many they are. A read's ask SHALL start none. (`a-read-holds-each-change-before-its-ask-and-waits-for-no-pass@02f08bc0be1a`, `one-read-in-flight@46e5af6765be`)

#### Scenario: A change during a pass

- **WHEN** a pass of a repository is in flight and does not end, and a command tells `sluice host` of a change
- **THEN** the state is read once while the pass is in flight, and a status that comes after the change is answered as current
  (`a_changes_state_is_read_beside_the_pass_in_flight` in `crates/sluice/src/host_process/tasks.rs`)

#### Scenario: Five changes during a state read

- **WHEN** the read of one change's state is in flight, and five commands tell of changes before it ends
- **THEN** one more state read follows it, and no third
  (`changes_during_a_state_read_make_one_more` in `crates/sluice/src/host_process/tasks.rs`)

#### Scenario: A branch with pull requests

- **WHEN** a change is told of in a repository whose `main` takes pull requests and is on a remote
- **THEN** the state read after it starts no fetch, no listing of the remote and no push, and calls the forge for nothing
  (`a_changes_state_read_asks_no_remote_and_no_forge` in `crates/sluice/src/host_process/index.rs`)

### Requirement: A change waits for the pass in flight while a read does not

A change SHALL wait for the pass in flight and for the changes asked before it. Until its answer, its client SHALL get a line every ten seconds that says where the change stands. A read that comes meanwhile SHALL wait for neither the pass nor that change. (`sluice-host-sends-a-line-every-ten-seconds-while-it-makes-a-change@82eea48f0777`)

#### Scenario: A submit and a status during a long pass

- **WHEN** a pass is held for 25 seconds, a submit asks while it is held, and a status asks after the submit
- **THEN** the submit's client gets a line that says it waits for the pass in flight, the status is answered before the submit is, and the submit is answered once the pass ends
  (`a_change_waits_with_lines_while_a_read_beside_it_is_answered` in `crates/sluice/tests/end_to_end/resident.rs`)
