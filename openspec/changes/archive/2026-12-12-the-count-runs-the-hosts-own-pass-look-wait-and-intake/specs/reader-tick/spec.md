## ADDED Requirements

### Requirement: The cloud's asks of previews wait out a refusal

sluice host SHALL take none of the cloud's asks of a repository's
previews while a refused ask of the repository's remote holds asks of it
back, within the wait after the refusal, and SHALL take them once the
wait passes, when a preview's own fetch asks the remote again
(`sluice-host-alone-fetches-and-only-when-an-act-asks@34b95f7bcec1`,
item 4).

#### Scenario: A refusal's wait

- **WHEN** an ask of `origin` is refused, and the cloud has asked for a
  preview of the repository
- **THEN** the repository's remote holds asks back within the wait
  after the refusal, so no ask of the preview is taken, and holds
  nothing back once the wait passes, the refusal still standing until
  an ask is answered
  (`a_refused_ask_holds_asks_back_for_its_wait` in
  `crates/sluice/src/profiles/branches.rs`)

### Requirement: The count drives sluice host's own code

The count under load SHALL drive sluice host's own scheduler, pass,
look, wait and pull request intake, never a stand-in for one, and SHALL
make each call to the remote through a fetcher of sluice host's own, so
that it counts calls and not asks
(`a-host-fetches-only-for-an-act-even-under-load@19964faff924`;
`sluice-host-alone-fetches-and-only-when-an-act-asks@34b95f7bcec1`,
item 13).

#### Scenario: A pass that asks

- **WHEN** sluice host's pass is made to ask the remote at each pass
- **THEN** the count fails within the first floor of its load
  (`under_load_a_repository_asks_its_remote_only_for_an_act` in
  `crates/sluice/src/host_process/tasks.rs`)

## MODIFIED Requirements

### Requirement: A refused ask waits, and leaves each branch read as last fetched

When an ask of a remote is refused, every branch on that remote SHALL be
read as last fetched and said to be so, in the remote's words, or in
sluice's own where the ask failed for a cause of sluice's, until an ask
is answered. The remote SHALL go unasked for one floor, each further
refusal in a row doubling the wait, to a minute at most, and an answered
ask SHALL set it back to the floor. An act within the wait SHALL get the
refusal (80, 133).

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

#### Scenario: An ask that fails for a cause of sluice's

- **WHEN** an ask of `origin` fails before the remote answers, for a
  cause of sluice's own
- **THEN** the failure stands in its own words, as a refusal of the
  remote's does, and holds an ask back for the floor; once the floor
  passes, nothing is held back, and once an ask is answered, nothing
  stands
  (`a_refusal_of_sluices_own_keeps_its_words` in
  `crates/sluice/src/profiles/fetches.rs`)

### Requirement: sluice host asks a remote only for an act

sluice host SHALL ask a repository's remote only for an act: a submit,
the intake of a pull request, `sluice step`'s round, and a round that
forms a combination, lands or settles a landing, reads a verdict whose
runs ended, waits on a run another host or system holds, or lacks a head
or a combination it uses. No tick, backstop, wait, watch, look, forecast
or read SHALL ask it
(`sluice-host-alone-fetches-and-only-when-an-act-asks@34b95f7bcec1`).

#### Scenario: Ten minutes under load

- **WHEN** `main` and its records are on a remote, with two submissions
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
