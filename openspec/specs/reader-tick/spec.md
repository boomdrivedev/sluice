# reader-tick Specification

## Purpose
What one tick of a reader, a pass of `sluice run` or a tick of the overview
watch that reads for its host, reads and starts, so that a reader with
nothing to do costs its host nothing a person can measure (129, 135).

## Requirements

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

### Requirement: An idle tick reads only what tells it whether anything changed

A tick in a repository where nothing is in play SHALL read nothing but the
records' list of branches, each branch's records and each branch's
revision, as the host's own files hold them, and sluice's own state of the
host's places, previews and runs. It SHALL read a branch's records whole
only once their version moved since it last read them, or a write left
part done is found (26, 129).

#### Scenario: Records read again once they moved

- **WHEN** `sluice run` passes three times over an idle `main`, then a
  submission is written to `main`'s records by another process, then it
  passes again
- **THEN** it reads `main`'s records whole at its first pass and at the
  pass after the submission, and only their version between, and the
  submission is queued at that pass as it is today

#### Scenario: A submission written mid-tick is not lost

- **WHEN** a write to `main`'s records is half done, its pending write on
  disk, while a tick reads them
- **THEN** the tick reads the records as that write leaves them, as a read
  of them always has (51)

### Requirement: A tick fetches a branch only to act on it

A tick SHALL read every branch on a remote, and the records the remote
keeps, as the last ask of that remote left them. Only an act SHALL ask
the remote (see "sluice host asks a remote only for an act") (121, 129).

#### Scenario: A branch on a remote moved there and nothing in play

- **WHEN** `main` lands on `origin`, nothing is queued, and another host
  lands on `origin`'s `main`
- **THEN** a watch shows `main` at its revision as last fetched, and the
  next submission asks `origin` before its round forms anything (121)

### Requirement: A branch's policy is read once per revision

A reader SHALL read a branch's policy at a revision once, and SHALL read
it again only once the branch's revision has changed; every round, idle
check, intake and overview of a pass that reads the policy at a revision
already read SHALL take what was read then, its refusal included. A
policy read at no revision a branch still names MAY be forgotten (56,
129).

#### Scenario: Policy read once while the revision stands

- **WHEN** `sluice run --rounds 6` passes over an idle `main` whose
  revision stands
- **THEN** `main`'s policy is read from git once, at its first pass

#### Scenario: Policy read again once the branch moves

- **WHEN** `main` moves to a revision whose policy sets `parallel = 4` while
  a watch is running
- **THEN** the watch's next line shows `main` testing up to 4 at once

#### Scenario: A refused policy stays refused at its revision

- **WHEN** `main`'s revision holds a policy sluice refuses, and `sluice
  run` passes over it three times
- **THEN** each pass says `main` passed by in the same words as today, the
  words said once as today, and the policy is read from git once

### Requirement: A folder's hooks folder is found once

`sluice host` SHALL find the hooks folder of a folder that a request
names one time, and SHALL keep it while it runs. A request that names
the folder while that finding goes SHALL wait for the finding and SHALL
start no git of its own. No git of a finding SHALL start after the
requests that name its folder are answered (129, 135, rule core.31). A
finding that fails SHALL NOT be kept.

#### Scenario: Two requests name one folder at the same time

- **WHEN** a watch's subscription and `sluice run --rounds 1` name one
  repository at the same time, and git on the path counts every start
- **THEN** git starts for the hooks folder only in one finding, and
  `sluice run --rounds 6` after them starts no git

#### Scenario: A finding that fails is found again

- **WHEN** a request names a folder that is in no repository, and the
  folder becomes a repository
- **THEN** the next request that names it finds its hooks folder

### Requirement: A worker that could not start is said once for each cause

Where the host process cannot bind a worker for a repository, it SHALL
log the cause one time. A command's ask SHALL bind the repository
again. Where that binding is refused for the same cause, the host
process SHALL log nothing more. After a worker binds the repository, a
later refusal SHALL be logged again (87, 129).

#### Scenario: Two asks, one cause

- **WHEN** the host's settings name a system that the host is not, a
  `--no-wait` submit queues work in the repository, and `sluice step
  main` runs after it
- **THEN** the host process's log holds `this host claims no run of it`
  for the repository one time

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
a refresh, `sluice step`'s round, and a round that forms a combination,
lands or settles a landing, reads a verdict whose runs ended, waits on a
run another host or system holds, or lacks a head or a combination it
uses. No tick, backstop, wait, watch, look, forecast or read SHALL ask
it, and no timer but the refresh of the copies and the early check
(`sluice-host-alone-fetches-and-only-when-an-act-asks@8b34f363a28c`).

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

### Requirement: The refresh of the copies asks each clone once in each interval, spread across it

Where the host's settings turn on the refresh of the copies, sluice host
SHALL ask each clone under the root one time in each interval, and SHALL
spread the asks across the interval, so they do not start together. A
clone whose last answered fetch an act made within the interval, a
refresh among the acts, SHALL not be asked by the refresh of the copies
in that interval
(`sluice-host-alone-fetches-and-only-when-an-act-asks@8b34f363a28c`,
item 5).

#### Scenario: Four clones in an hour

- **WHEN** the refresh of the copies is on with an interval of 4
  minutes, the root holds four clones, and sluice host runs for an hour
  on a paused clock with no act
- **THEN** each clone's remote is asked 15 times, and no two asks start
  within a minute of each other
  (`the_refresh_asks_each_clone_once_an_interval_spread_across_it` in
  `crates/sluice/src/host_process/clones.rs`)

#### Scenario: A clone an act just fetched

- **WHEN** the refresh of the copies is on with an interval of 5
  minutes, and an act fetches a clone's remote one minute before the
  refresh of the copies would ask it
- **THEN** the refresh of the copies does not ask that clone in that
  interval, and asks it in the next
  (`the_refresh_passes_over_a_clone_an_act_fetched_within_the_interval`
  in `crates/sluice/src/host_process/clones.rs`)

### Requirement: The early check asks each branch it checks against once in each interval

Where the host's settings turn on the early check for conflicts, sluice
host SHALL ask the remote of each branch that a worktree with work is
checked against one time in each interval, and not where an act's
answered fetch of it began within the interval. A branch in this host's own
refs SHALL need no ask. It SHALL ask nothing for a repository with no
such worktree
(`sluice-host-alone-fetches-and-only-when-an-act-asks@8b34f363a28c`,
item 5).

#### Scenario: Two worktrees against one branch for an hour

- **WHEN** the early check is on with an interval of 5 minutes, two
  worktrees with work are held against `main` on `origin`, a third
  repository holds no worktree with work, and sluice host runs for an
  hour on a paused clock with no act
- **THEN** `origin` is asked 12 times, and the third repository's
  remote is asked nothing
  (`the_early_check_asks_each_branch_once_an_interval` in
  `crates/sluice/src/host_process/conflicts.rs`)

### Requirement: The count takes the refresh of the copies and the early check

The count of the calls to a remote under load, `cli:count`, SHALL run
the tests that this spec names for the refresh of the copies and the
early check for conflicts, each on a paused clock, beside the tests it
runs already
(`a-host-fetches-only-for-an-act-even-under-load@19964faff924`).

#### Scenario: The count's filter

- **WHEN** `cli:count` runs
- **THEN** it runs
  `the_refresh_asks_each_clone_once_an_interval_spread_across_it`,
  `the_refresh_passes_over_a_clone_an_act_fetched_within_the_interval`,
  `with_the_refresh_off_no_clone_is_fetched`,
  `the_early_check_asks_each_branch_once_an_interval` and
  `with_the_early_check_off_no_worktree_is_checked`, and each passes
