## MODIFIED Requirements

### Requirement: An idle tick starts no process

In a repository where nothing is in play, no submission queued or under
test, no place to release and no preview to drop, a pass of the host
process after its first, at its own tick or a follower's ask, SHALL start
no process, no git, credential helper or other command (129, 135). A
follower SHALL start none of its own.

#### Scenario: sluice run in a set-up repository with nothing queued

- **WHEN** a repository's `main` holds `.config/sluice.toml`, its records
  hold one landed submission and nothing queued, and git on the path
  counts every start
- **THEN** `sluice run --rounds 6` starts git exactly as many times as
  `sluice run --rounds 1`, the host process's starts counted with its own

#### Scenario: A watch of a set-up repository with nothing queued

- **WHEN** the same repository is watched by `sluice overview --json
  --watch`, which the host process reads for, with git on the path
  counting every start
- **THEN** once the watch has printed its first line, git starts no more
  while it goes on watching

#### Scenario: A branch on a remote with its records on the host

- **WHEN** `main` lands on `origin`, its records are in the host's own
  files, nothing is queued, and git counts every start
- **THEN** `sluice run --rounds 6` starts git exactly as many times as
  `sluice run --rounds 1`, and fetches nothing

#### Scenario: A branch that takes pull requests between discoveries

- **WHEN** `main` takes pull requests, none is open, the host's discovery
  interval is a minute, and `sluice run --rounds 6` passes within it
- **THEN** it starts git exactly as many times as `sluice run --rounds 1`
  and asks GitHub nothing after its first pass

#### Scenario: Held worktrees are named without git

- **WHEN** a worktree has `main` checked out and a watch follows the host
  process, with git counting every start
- **THEN** each line the watch prints names that worktree under
  `sessions` as before, and git starts no more after its first line

### Requirement: A tick fetches a branch only to act on it

A tick SHALL read every branch on a remote, and the records the remote
keeps, as the last ask of that remote left them. Only an act SHALL ask
the remote (see "sluice host asks a remote only for an act") (121, 129).

#### Scenario: A branch on a remote moved there and nothing in play

- **WHEN** `main` lands on `origin`, nothing is queued, and another host
  lands on `origin`'s `main`
- **THEN** a watch shows `main` at its revision as last fetched, and the
  next submission asks `origin` before its round forms anything (121)

## REMOVED Requirements

### Requirement: A refused ask leaves each branch read as last fetched

**Reason**: No tick asks, so no next pass asks again; an act's ask that
the remote refused waits one floor, doubled at each refusal in a row,
to a minute at most (see "A refused ask waits, and leaves each branch
read as last fetched")
(`a-remote-is-asked-once-a-tick-and-an-idle-one-once-a-minute@9a7d29380509`).

**Migration**: None.

### Requirement: A remote's records are asked for in one fetch

**Reason**: An ask now brings every branch with the records, in one
call that every act within the floor joins (see "Asks within the floor
make one call"), and no pass, look or round asks of its own
(`sluice-host-alone-fetches-and-only-when-an-act-asks@6356e2d574f7`).

**Migration**: None: the one call fetches all that the tick's ask did.

### Requirement: A remote's records are asked for once a minute where nothing is in play

**Reason**: No tick and no minute's backstop asks a remote
(`a-remote-is-asked-once-a-tick-and-an-idle-one-once-a-minute@9a7d29380509`).

**Migration**: A host whose person reads its copies with no network
turns on the refresh of the copies, a later change
(`sluice-host-refreshes-the-copies-where-the-host-turns-it-on`).

### Requirement: A change or a watch's opening has the remote asked at once

**Reason**: A watch's opening, a wait's opening, a forecast and a
command's change are no acts, and ask nothing; a submit asks for itself
(`a-remote-is-asked-once-a-tick-and-an-idle-one-once-a-minute@9a7d29380509`).

**Migration**: None.

## ADDED Requirements

### Requirement: A refused ask waits, and leaves each branch read as last fetched

When an ask of a remote is refused, every branch on that remote SHALL be
read as last fetched and said to be so, in the remote's words. The
remote SHALL go unasked for one floor, each further refusal in a row
doubling the wait, to a minute at most, and an answered ask SHALL set it
back to the floor. An act within the wait SHALL get the refusal (80,
133).

#### Scenario: The remote refuses an act's ask

- **WHEN** `main` and `release` keep their records on `origin` and a
  round's ask of `origin` is refused
- **THEN** the watch's line shows both branches as last fetched, each
  saying it could not refresh, in the remote's words

#### Scenario: Refusals in a row

- **WHEN** `origin` refuses each ask, and acts keep asking it
- **THEN** it is asked again one floor after the first refusal, two
  floors after the second, four after the third, and a minute after
  each one after, and once it answers, one floor after its answer
  (`refusals_in_a_row_double_the_wait_to_a_minute` in
  `crates/sluice/src/profiles/fetches.rs`)

### Requirement: sluice host asks a remote only for an act

sluice host SHALL ask a repository's remote only for an act: a submit,
`sluice step`'s round, and a round that forms a combination, lands or
settles a landing, reads a verdict whose runs ended, waits on a run
another host or system holds, or lacks a head or a combination it uses.
No tick, backstop, wait, watch, look, forecast or read SHALL ask it
(`sluice-host-alone-fetches-and-only-when-an-act-asks@6356e2d574f7`).

#### Scenario: Ten minutes under load

- **WHEN** `main` is on a remote with one submission under test in a run
  this host holds and one queued behind it, a watch and a wait follow
  the repository, another branch's records cannot be read, and for ten
  minutes a file event comes every 100 milliseconds, and a read, a status
  and a forecast every second
- **THEN** the remote is asked nothing, and once the run ends, the round
  that lands asks it
  (`under_load_a_repository_asks_its_remote_only_for_an_act` in
  `crates/sluice/src/host_process/tasks.rs`)

### Requirement: Asks within the floor make one call

An ask SHALL fetch every branch of the remote, its records, the
submitted heads, the combinations, the signed runs and the hosts' signs
of life in one call. An ask while a call is under way, or within the
floor of 10 seconds after one began, SHALL get that call's answer and
make none
(`a-remote-is-asked-once-a-tick-and-an-idle-one-once-a-minute@9a7d29380509`).

#### Scenario: Twenty acts within a floor

- **WHEN** twenty acts ask `origin` within one floor, then acts ask it a
  floor apart
- **THEN** the twenty make one call, and each act a floor apart one
  (`acts_within_a_floor_make_one_call` in
  `crates/sluice/src/profiles/fetches.rs`;
  `an_ask_fetches_every_branch_and_the_records_in_one_call` in
  `crates/sluice/src/profiles/pushed_refs.rs`)

#### Scenario: Reads between asks

- **WHEN** a host reads `main` and its records on `origin`, the runs,
  the signs of life and the list of branches, every 100 milliseconds for
  ten minutes
- **THEN** none of them calls `origin`
  (`reads_call_no_remote` in `crates/sluice/src/profiles/records.rs`)

### Requirement: An ask sets the remote's HEAD where the host has none

Where the host has no `refs/remotes/<remote>/HEAD`, an ask SHALL read the
remote's HEAD, with `git ls-remote --symref`, one time in each hour at
most for the repository, and SHALL point that ref at the branch it names,
as `git remote set-head` does, since a fetch with refspecs of its own
sets none
(`sluice-host-alone-fetches-and-only-when-an-act-asks@6356e2d574f7`).

#### Scenario: A clone with no HEAD of its remote

- **WHEN** a host's clone has no `refs/remotes/origin/HEAD`, and acts ask
  `origin` for more than an hour
- **THEN** the first ask reads `origin`'s HEAD and sets the ref to
  `origin/main`, and no ask within the hour after reads it again
  (`the_remotes_head_is_read_once_an_hour_where_unset` in
  `crates/sluice/src/profiles/pushed_refs.rs`)

### Requirement: The gate counts the calls to a remote under load

Every branch's gate SHALL run the tests that count a repository's calls
to its remote on a paused clock, those this spec names, as the
`cli:count` task tagged `check-static`
(`a-host-fetches-only-for-an-act-even-under-load@c0d95988d7a2`).

#### Scenario: A landing runs the count

- **WHEN** a submission to `main` is tested by its gate
- **THEN** the gate's run includes `cli:count`, which runs every test
  whose name the count's filter takes
