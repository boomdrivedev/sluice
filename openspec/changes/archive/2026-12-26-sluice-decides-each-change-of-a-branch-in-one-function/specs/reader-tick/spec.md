## ADDED Requirements

### Requirement: A tick with nothing in play starts no process

In a repository where nothing is in play, no submission queued or under
test, no place to release and no preview to drop, a pass of the host
process after its first, at its own tick or a follower's ask, SHALL
start no process, no git, credential helper or other command (129, 135).
A follower SHALL start none of its own.

#### Scenario: sluice run in a set-up repository with nothing queued

- **WHEN** a repository's `main` holds `.config/sluice.toml`, its
  records hold one landed submission and nothing queued, and git on the
  path counts every start
- **THEN** `sluice run --rounds 6` starts git exactly as many times as
  `sluice run --rounds 1`, the host process's starts counted with its
  own

#### Scenario: A watch of a set-up repository with nothing queued

- **WHEN** the same repository is watched by `sluice overview --json
  --watch`, which the host process reads for, with git on the path
  counting every start
- **THEN** once the watch has printed its first line, git starts no more
  while it goes on watching

#### Scenario: A branch on a remote

- **WHEN** `main` lands on `origin`, nothing is queued, and git counts
  every start
- **THEN** `sluice run --rounds 6` starts git exactly as many times as
  `sluice run --rounds 1`, and fetches nothing

#### Scenario: A branch that takes pull requests between discoveries

- **WHEN** `main` takes pull requests, none is open, the host's
  discovery interval is a minute, and `sluice run --rounds 6` passes
  within it
- **THEN** it starts git exactly as many times as `sluice run --rounds
  1` and asks GitHub nothing after its first pass

#### Scenario: Held worktrees are named without git

- **WHEN** a worktree has `main` checked out and a watch follows the
  host process, with git counting every start
- **THEN** each line the watch prints names that worktree under
  `sessions` as before, and git starts no more after its first line

### Requirement: A tick with nothing in play reads only what tells it of a change

A tick in a repository where nothing is in play SHALL read nothing but
the records' list of branches, the version of each branch's records and
each branch's revision, as the host holds them, and sluice's own state
of the host's places, previews and runs. It SHALL read a branch's
records whole only once their version moved since it last read them (26,
129).

#### Scenario: Records read again once they moved

- **WHEN** `sluice run` passes three times over an idle `main`, then a
  submission is written to `main`'s records by another process, then it
  passes again
- **THEN** it reads `main`'s records whole at its first pass and at the
  pass after the submission, and only their version between, and the
  submission is queued at that pass as it is today

### Requirement: sluice host reads a repository when another host writes of it

`sluice host` SHALL read a repository when its drive's store brings an
event of another host that names it, and each repository of a drive in
the cloud when who is connected changes, without waiting for the
minute's look
(`residents-learn-of-change-from-events-and-poll-once-a-minute-as-a-backstop@3d0e00e2473a`).
Events that come together SHALL make one reading. This host's own events
SHALL wake no reading, and a reading SHALL ask no remote.

#### Scenario: Work submitted on another host

- **WHEN** host A submits to `main` while host B, on the same drive, has
  nothing in play
- **THEN** B reads the clones of that repository as the event comes in,
  and of no other, and A hears nothing of its own event
  (`work_submitted_on_one_computer_is_news_to_the_other_alone` in
  `crates/sluice-store/tests/store/two_hosts.rs`)

#### Scenario: A host comes back with hundreds of events

- **WHEN** 300 events of another host that name one repository come in
  together
- **THEN** the repository is read once for all of them
  (`an_event_of_another_host_has_its_idle_repository_read_at_once` in
  `crates/sluice/src/host_process/tasks.rs`)

#### Scenario: A lead goes away

- **WHEN** the host that leads `main` is connected no more while its work
  waits
- **THEN** the other host hears of it at the change of who is connected,
  with no event (`a_lead_that_went_away_is_news_with_no_event` in
  `crates/sluice-store/tests/store/two_hosts.rs`), and leads `main` as the
  lease ends (`a_lead_that_left_is_followed_as_its_lease_ends` in
  `crates/sluice/src/host_process/tasks.rs`)

## MODIFIED Requirements

### Requirement: A refused ask waits, and leaves each branch read as last fetched

When an ask of a remote is refused, every branch on that remote SHALL be
read as last fetched and said to be so, in the remote's words, or in
sluice's own where the ask failed for a cause of sluice's, until an ask
is answered. The remote SHALL go unasked for one floor counted from the
end of the refused call, each further refusal in a row doubling the
wait, to a minute at most, and an answered ask SHALL set it back to the
floor. An act within the wait SHALL get the refusal (80, 133).

#### Scenario: The remote refuses an act's ask

- **WHEN** `main` and `release` have signers and are on `origin` and a
  round's ask of `origin` is refused
- **THEN** the watch's line shows both branches as last fetched, each
  saying it could not refresh, in the remote's words

#### Scenario: Refusals in a row

- **WHEN** `origin` refuses each ask, and acts keep asking it
- **THEN** it is asked again one floor after the end of the first
  refusal, two floors after the end of the second, four after the end of
  the third, and a minute after the end of each one after, and once it
  answers, one floor after its answer began
  (`refusals_in_a_row_double_the_wait_to_a_minute` in
  `crates/sluice/src/profiles/fetches.rs`)

#### Scenario: A refusal that takes long to come

- **WHEN** `origin` takes 30 seconds to refuse an ask, and acts ask it
  again 5 seconds and then 10 seconds after the refusal came
- **THEN** the act 5 seconds after gets the refusal and no call is made,
  and the act 10 seconds after makes one call
  (`a_refusals_wait_counts_from_its_end` in
  `crates/sluice/src/profiles/fetches.rs`)

#### Scenario: An ask that fails for a cause of sluice's

- **WHEN** an ask of `origin` fails before the remote answers, for a
  cause of sluice's own
- **THEN** the failure stands in its own words, as a refusal of the
  remote's does, and holds an ask back for the floor; once the floor
  passes, nothing is held back, and once an ask is answered, nothing
  stands (`a_refusal_of_sluices_own_keeps_its_words` in
  `crates/sluice/src/profiles/fetches.rs`)

### Requirement: sluice host asks a remote only for an act

sluice host SHALL ask a repository's remote only for an act: a submit, a
refresh, the intake of a pull request, `sluice step`'s round, a round
that writes a combination the records lack or a landing, the push of a
landing, and the ask of a round that waits on a verdict that another
host or system signs or on a claim that another host holds. No tick,
backstop, look, watch, wait, end of a wait, forecast or read SHALL ask
it (`sluice-host-alone-fetches-and-only-when-an-act-asks@8b34f363a28c`).

#### Scenario: Ten minutes under load

- **WHEN** `main` has signers and is on a remote, with two submissions
  under test in runs this host holds, as `main`'s `parallel = 2` lets
  it, one queued behind them and a pull request the intake took in; a
  watch and a wait follow the repository; another branch's records
  cannot be read; and for ten minutes a file event comes every 100
  milliseconds, and each second a read, a look, a status, a forecast and
  a wait's step on each queued submission
- **THEN** no remote is called
  (`under_load_a_repository_asks_its_remote_only_for_an_act` in
  `crates/sluice/src/host_process/tasks.rs`)

#### Scenario: The landing asks a remote that refuses slowly

- **WHEN** the runs under test end while the remote refuses each call,
  each call taking twenty seconds, for three minutes, and then answers
- **THEN** the round that lands calls the remote, no two calls are under
  way at once, each begins a floor or more after the last began, and
  nothing lands while it refuses; once it answers and the wait passes,
  the landing is made
  (`under_load_a_repository_asks_its_remote_only_for_an_act` in
  `crates/sluice/src/host_process/tasks.rs`)

### Requirement: Asks within the floor make one call

An ask SHALL fetch every branch of the remote, the submitted heads, the
combinations and the refs that name the branches' leads in one call. An
ask while a call is under way, or within the floor of 10 seconds after
one began, SHALL get that call's answer and make none
(`a-remote-is-asked-once-a-tick-and-an-idle-one-once-a-minute@9a7d29380509`).

#### Scenario: Twenty acts within a floor

- **WHEN** twenty acts ask `origin` within one floor, then acts ask it a
  floor apart
- **THEN** the twenty make one call, and each act a floor apart one
  (`acts_within_a_floor_make_one_call` in
  `crates/sluice/src/profiles/fetches.rs`;
  `an_ask_fetches_every_branch_and_the_records_in_one_call` in
  `crates/sluice/src/profiles/pushed_refs.rs`)

#### Scenario: A head that comes within the floor

- **WHEN** another host pushes a submitted head within the floor of this
  host's last ask
- **THEN** the first round past the floor brings it, in one call
  (`a_head_that_comes_within_the_floor_is_fetched_at_the_floors_end` in
  `crates/sluice/src/host_process/tasks.rs`)

#### Scenario: Reads between asks

- **WHEN** a host reads `main` on `origin` and the list of branches,
  every 100 milliseconds for ten minutes
- **THEN** none of them calls `origin` (`reads_call_no_remote` in
  `crates/sluice/src/profiles/branch_git/tests.rs`)

### Requirement: A round that waits on another host or system asks once a minute

A round whose combinations wait on a run that another host holds, or
that only a system this host does not run may take, SHALL ask the remote
only where this host last fetched it a minute ago or more. A round that
would lapse another host's claim SHALL ask once when the claim's bound
passes, and SHALL lapse it only where that ask shows no newer sign of
life. Where the ask is refused, it SHALL lapse nothing
(`a-claim-lapses-only-when-its-holder-shows-no-sign-of-life@d68023230433`).

#### Scenario: Another host's run

- **WHEN** `main` has signers and is on `origin`, its one combination is
  under test in a run that another host holds, and rounds of `main` run
  every second for ten minutes
- **THEN** `origin` is called one time in each minute of the ten, and no
  more (`a_round_waiting_on_another_hosts_verdict_asks_once_a_minute` in
  `crates/sluice-core/src/step.rs`)

#### Scenario: sluice host starts again within the minute

- **WHEN** this host's fetch of `origin` was answered, and sluice host
  starts again 20 seconds later, with `main`'s one combination under
  test in a run that another host holds
- **THEN** `main`'s rounds call `origin` no sooner than a minute after
  that fetch began (`an_ask_older_than_its_age_makes_no_call` in
  `crates/sluice/src/profiles/fetches.rs`)

#### Scenario: A claim whose bound passes

- **WHEN** another host holds a run of `main`, it is not connected, and
  rounds of `main` run every second
- **THEN** the round at which the bound passes asks `origin` once and
  lapses the claim, and where the host is connected again by then, it
  lapses nothing and no round asks again for the claim until the bound
  passes once more (`a_round_asks_once_when_a_claims_bound_passes` in
  `crates/sluice-core/src/step.rs`)

#### Scenario: The claim's ask is refused

- **WHEN** another host's claim on a run of `main` passes its bound, and
  the round's ask of `origin` is refused
- **THEN** the round lapses nothing, and this host shows that it is
  alive as it does in a round that does not act
  (`a_refused_ask_lapses_no_claim` in `crates/sluice-core/src/step.rs`)

## REMOVED Requirements

### Requirement: An idle tick starts no process

**Reason**: "A tick with nothing in play starts no process" states it
for a branch's records as they are, without the scenarios that they made
untrue.

**Migration**: Read "A tick with nothing in play starts no process" in
this spec.

### Requirement: An idle tick reads only what tells it whether anything changed

**Reason**: "A tick with nothing in play reads only what tells it of a
change" states it for a branch's records as they are, without the
scenarios that they made untrue.

**Migration**: Read "A tick with nothing in play reads only what tells
it of a change" in this spec.
