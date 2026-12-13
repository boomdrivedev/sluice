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

- **WHEN** `main` and `release` keep their records on `origin` and a
  round's ask of `origin` is refused
- **THEN** the watch's line shows both branches as last fetched, each
  saying it could not refresh, in the remote's words

#### Scenario: Refusals in a row

- **WHEN** `origin` refuses each ask, and acts keep asking it
- **THEN** it is asked again one floor after the end of the first
  refusal, two floors after the end of the second, four after the end
  of the third, and a minute after the end of each one after, and once
  it answers, one floor after its answer began
  (`refusals_in_a_row_double_the_wait_to_a_minute` in
  `crates/sluice/src/profiles/fetches.rs`)

#### Scenario: A refusal that takes long to come

- **WHEN** `origin` takes 30 seconds to refuse an ask, and acts ask it
  again 5 seconds and then 10 seconds after the refusal came
- **THEN** the act 5 seconds after gets the refusal and no call is
  made, and the act 10 seconds after makes one call
  (`a_refusals_wait_counts_from_its_end` in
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
the intake of a pull request, `sluice step`'s round, a round that writes
a combination the records lack or a landing, the push of a landing, and
the ask of a round that waits on a verdict that another host or system
signs or on a claim that another host holds. No tick, backstop, look,
watch, wait, end of a wait, forecast or read SHALL ask it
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

## ADDED Requirements

### Requirement: A round that waits on this host asks nothing

A round SHALL ask no remote where its combinations wait only on runs
that this host holds, on a hold until a deeper combination's verdict, or
behind another combination in the chain. The verdict of a run that this
host holds SHALL be read with no ask; the round asks only where that
verdict has it write a combination or a landing
(`a-host-fetches-only-for-an-act-even-under-load@19964faff924`).

#### Scenario: A combination behind one under test

- **WHEN** `main` is on `origin`, a combination passed behind one under
  test in a run this host holds, and rounds of `main` run every second
  for ten minutes
- **THEN** no round asks `origin` until the run ends, and the round that
  lands after it asks `origin` once
  (`a_round_behind_a_combination_under_test_asks_nothing` in
  `crates/sluice-core/src/step.rs`)

#### Scenario: A combination under a hold

- **WHEN** `main` is on `origin`, and a passed submission waits under a
  hold to land with a deeper combination under test in a run this host
  holds
- **THEN** no round asks `origin` while the hold stands, and the round
  that lands once the hold runs out asks `origin` once
  (`a_round_under_a_hold_asks_nothing_until_it_lands` in
  `crates/sluice-core/src/step.rs`)

#### Scenario: A failed verdict of this host's run

- **WHEN** `main` is on `origin`, a run this host holds fails its
  combination, and the round that reads the verdict forms the queue
  again without the blamed submission
- **THEN** that round asks `origin` once, before it writes the new
  combination, and no round before it asks
  (`a_round_asks_only_where_its_own_verdict_has_it_form` in
  `crates/sluice-core/src/step.rs`)

### Requirement: A round that waits on another host or system asks once a minute

A round whose combinations wait on a run that another host holds, or
that only a system this host does not run may take, SHALL ask the
remote only where this host last fetched it a minute ago or more. A
round that would lapse another host's claim SHALL ask once when the
claim's bound passes, and SHALL lapse it only where that ask shows no
newer sign of life. Where the ask is refused, it SHALL lapse nothing
(`a-claim-lapses-only-when-its-holder-shows-no-sign-of-life@d68023230433`).

#### Scenario: Another host's run

- **WHEN** `main` keeps its records on `origin`, its one combination is
  under test in a run that another host holds, and rounds of `main` run
  every second for ten minutes
- **THEN** `origin` is called one time in each minute of the ten, and
  no more
  (`a_round_waiting_on_another_hosts_verdict_asks_once_a_minute` in
  `crates/sluice-core/src/step.rs`)

#### Scenario: sluice host starts again within the minute

- **WHEN** this host's fetch of `origin` was answered, and sluice host
  starts again 20 seconds later, with `main`'s one combination under
  test in a run that another host holds
- **THEN** `main`'s rounds call `origin` no sooner than a minute after
  that fetch began
  (`an_ask_older_than_its_age_makes_no_call` in
  `crates/sluice/src/profiles/fetches.rs`)

#### Scenario: A claim whose bound passes

- **WHEN** another host holds a run of `main`, its sign of life stays
  unchanged, and rounds of `main` run every second
- **THEN** the round at which the bound passes asks `origin` once and
  lapses the claim, and where the ask brings a newer sign of life, it
  lapses nothing and no round asks again for the claim until the bound
  passes once more
  (`a_round_asks_once_when_a_claims_bound_passes` in
  `crates/sluice-core/src/step.rs`)

#### Scenario: The claim's ask is refused

- **WHEN** another host's claim on a run of `main` passes its bound, and
  the round's ask of `origin` is refused
- **THEN** the round lapses nothing, and writes this host's sign of life
  as a round that does not act writes it
  (`a_refused_ask_lapses_no_claim` in `crates/sluice-core/src/step.rs`)

### Requirement: A look, a watch and the end of a wait fetch nothing and push nothing

A look, a watch's opening, a wait's step and the end of a wait SHALL
call no remote and push nothing. The reading each makes SHALL be a look,
which runs no round, and the worker's passes at its own tick SHALL go on
as before. Where sluice host passes only when asked, a follower's ask
SHALL be a pass, as before
(`a-read-of-sluice-changes-nothing@0da3064ddbf7`).

#### Scenario: A wait and a watch while work is in play

- **WHEN** a worker holds a repository with a combination under test in
  a run this host holds, and between two of the worker's ticks a watch
  opens and a wait takes a step and then ends
- **THEN** each reading they make is a look, and no pass begins until
  the worker's next tick
  (`a_reads_reading_is_a_look_and_runs_no_round` in
  `crates/sluice/src/host_process/tasks.rs`)

#### Scenario: A look at a held landing

- **WHEN** a repository's one work is a landing the forge refused, and
  sluice host looks at it
- **THEN** the look pushes nothing and asks `origin` nothing, and the
  worker's pass at the minute's backstop has the branch's round push it
  (`a_look_pushes_no_held_landing` in
  `crates/sluice/src/host_process/index.rs`;
  `a_held_landing_has_the_backstop_take_a_pass` in
  `crates/sluice/src/host_process/tasks.rs`)
