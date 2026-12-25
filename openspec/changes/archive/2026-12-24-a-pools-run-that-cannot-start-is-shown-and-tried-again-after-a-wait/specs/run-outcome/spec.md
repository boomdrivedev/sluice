# Spec Delta

## MODIFIED Requirements

### Requirement: A host whose runs could not start is the queue's fault

For each host whose runs of a branch could not start, the branch's
state SHALL keep the step that failed, `equip`, `runner` or `executor`,
its words, since when and how many runs, for each system, until that
host starts a run of the branch. sluice SHALL log it once as it begins
and again when its step changes, log its end, show it in `sluice
status`, and warn the operator as it begins
(`a-run-whose-gate-never-started-blames-no-one`).

#### Scenario: Equipping fails

- **WHEN** `main`'s toolchain fails to enter run after run on a host
- **THEN** `branch.json`'s `start_failures` names the host, step `equip`
  and the toolchain's words, the log holds one `start-failed` line, and
  `sluice status main` says nobody is blamed and names the step
  (`an_equip_that_fails_run_after_run_blames_no_one_and_names_equip` in
  `crates/sluice-conformance/tests/could_not_start.rs`,
  `an_equip_that_fails_blames_no_one_and_posts_nothing` in
  `crates/sluice/tests/requests.rs`)

#### Scenario: The host starts a run again

- **WHEN** the host whose runs could not start starts a run of the
  branch
- **THEN** its entry leaves `start_failures`, and a `started-again` line
  gives the step, since when, how long and how many runs
  (`a_hosts_failure_ends_at_its_next_start` in
  `crates/sluice-core/src/start_failures.rs`)

#### Scenario: The step a start failed at

- **WHEN** a run's `moon setup` exits 1, and another run asks a memory
  limit of the open executor
- **THEN** the first start fails at `equip` and the second at
  `executor`, each in the words a start that failed says
  (`a_start_that_failed_names_its_step` in
  `crates/sluice/src/profiles/checks.rs`)

## ADDED Requirements

### Requirement: A pool whose runs could not start is the queue's fault

For each pool that could not start a run of a branch, the branch's state
SHALL keep the fault as it keeps a host's, under `pool/<pool>` and the
run's system, with the step that failed and its words. sluice SHALL log
it, show it in `sluice status` and warn the operator as it does a
host's. The run SHALL blame no submission and count toward no runs in a
row (`a-run-whose-gate-never-started-blames-no-one@37faf01a03a0`).

#### Scenario: Equipping fails on the pool, run after run

- **WHEN** five runs in a row of `main + #1` on `linux-x64` end in the
  pool `forge`, each run job saying that `proto install` could not be
  run, at the step `equip`
- **THEN** `start_failures` holds one entry, `pool/forge` on
  `linux-x64`, with the step `equip`, those words and 5 runs, the log
  holds one `start-failed` line, #1 is not blamed, and the combination
  counts no runs in a row

#### Scenario: The operator's words

- **WHEN** that fault stands and `sluice status main` runs
- **THEN** it says that 5 runs of `main` could not start on `pool/forge`
  (`linux-x64`), since when, at which step, with its words, that nobody
  is blamed, and when the next try is

#### Scenario: The forge refuses the pool's dispatch

- **WHEN** the forge answers the dispatch of `forge`'s job with 404
- **THEN** the round fails with the forge's words, as before, and
  `start_failures` names `pool/forge` with the step `dispatch` and those
  words

### Requirement: A pool's fault stands until a run of it starts

A pool's fault on a system SHALL stand until the end of a job of that
pool on that system says that its run started, whatever the run came to.
The start of the job SHALL NOT end the fault, since the machine's setup
follows it. A job that hands over no report and no why SHALL neither
begin nor end a fault. It is a lapsed claim. A run that ends with no
job, since its combination changes nothing it reads, SHALL neither begin
nor end one.

#### Scenario: A run that started and failed

- **WHEN** `pool/forge`'s fault on `linux-x64` stands, and a later job of
  it on `linux-x64` hands over a report in which `a:test` failed
- **THEN** the entry leaves `start_failures`, and a `started-again` line
  names `pool/forge`, `linux-x64`, the step, since when and how many runs

#### Scenario: A job that starts and cannot start its run

- **WHEN** the fault stands and the next job's machine starts
- **THEN** the run reads `running` from that start, and the fault still
  stands until the job's end is recorded

#### Scenario: Another system's run

- **WHEN** `pool/forge`'s faults on `linux-x64` and `linux-arm64` stand,
  and a run on `linux-arm64` starts
- **THEN** the fault on `linux-arm64` ends, and the one on `linux-x64`
  stands

#### Scenario: A job that says nothing

- **WHEN** a job of `forge` hands over no report and no why
- **THEN** no fault begins or ends, and the run counts toward the runs in
  a row

#### Scenario: A run that ends with no job

- **WHEN** `pool/forge`'s fault on `linux-x64` stands, its wait is over,
  and the open run there holds only `b:test`, which the combination
  cannot change
- **THEN** the run ends passed with no job, and the fault stands as it
  was, with no `started-again` line

### Requirement: A host or pool waits before it tries a branch again

After a run that could not start, the same host or pool SHALL take no
run of that branch on that system for one minute. Each further failure
in a row SHALL make the wait twice as long, up to thirty minutes. A
failure of a run claimed before the wait began SHALL leave the wait as
it is. Under the wait it SHALL take no later combination either
(`runs-are-claimed-earliest-first@cb97d91bee10`).

#### Scenario: The waits in a row

- **WHEN** each run of `main` on `linux-x64` fails to start in `forge`
- **THEN** the pool's jobs are dispatched 1, 2, 4, 8, 16, 30 and 30
  minutes after the failure before each, and none between

#### Scenario: A host

- **WHEN** a host's toolchain fails to enter, and rounds go on
- **THEN** the host makes no checkout for a run of the branch until one
  minute has passed, and then makes one

#### Scenario: A later combination

- **WHEN** `main + #1`'s run waits, and `main + #1 + #2`'s run on the
  same system is open
- **THEN** the pool or host that waits takes neither

#### Scenario: Two jobs that were on their way

- **WHEN** two jobs of `forge` on `linux-x64` were claimed before either
  failed, and both could not start
- **THEN** the fault counts 2 runs, and the next try is one minute after
  the first failure

#### Scenario: A tree whose setup cannot be read

- **WHEN** #1's tree names `setup = "bun"` for the pool `github`, which
  sluice does not list, and the host that leads `main` reaches its run on
  `linux-x64`
- **THEN** the fault of `pool/github` on `linux-x64` has the step `setup`
  and a wait of one minute, no round claims the run for the pool or reads
  the tree's setup before that minute has passed, and the round after it
  counts a second run and begins a wait of two minutes

### Requirement: A change of the first combination ends the wait

A change of the first combination in the branch's queue SHALL end each
wait of the branch, so the host or pool may try at the next round. The
fault SHALL stand, and a further failure SHALL count as one more in a
row.

#### Scenario: The first submission is withdrawn

- **WHEN** `forge` waits 16 minutes on `linux-x64`, and #1, the first in
  the queue, is withdrawn
- **THEN** the next round gives the new first combination's run on
  `linux-x64` to `forge`, the fault still shown

#### Scenario: A submission joins behind

- **WHEN** #2 is submitted behind #1 while `forge` waits, and the first
  combination stays `main + #1`
- **THEN** the wait goes on

### Requirement: A wait holds only its own host or pool and system

While a host or pool waits, a run of the branch for another system, and
a run of another branch, SHALL go on. Another host or pool that may take
the run that waits SHALL take it. The wait SHALL NOT end an open run as
one that no live executor may take.

#### Scenario: Another system

- **WHEN** `forge` waits on `linux-x64`, and `main + #1` has an open run
  on `linux-arm64`
- **THEN** `forge` gets the run on `linux-arm64` at the next round

#### Scenario: Another host

- **WHEN** host A waits after a start that failed, and host B may take
  the run
- **THEN** host B claims it at its next round

#### Scenario: A wait longer than the time limit

- **WHEN** `main`'s time limit is 10 minutes, and a run stays open for 16
  minutes since the one pool that may take it waits
- **THEN** the run is not ended as untaken, and the pool gets it when the
  wait ends

### Requirement: An asked run that could not start holds no combination

A wait that an asked check's run began SHALL hold asked runs alone, since
no merge waits for an asked check. A wait that a combination's run began
SHALL hold the branch's asked runs on that system too, but for one at the
step `setup`, since each tree names its own setup.

#### Scenario: A check asked for at an old revision

- **WHEN** `app:tools`, asked for at a revision landed last month, could
  not start in `forge` on `linux-x64`, and `main + #1` has an open run on
  `linux-x64`
- **THEN** `forge` gets the run of `main + #1` at the next round, and the
  asked run waits its minute

#### Scenario: The queue's own wait

- **WHEN** `main + #1`'s run could not start in `forge` on `linux-x64`,
  at the step `equip`, and an asked run for `forge` on `linux-x64` is open
- **THEN** no job starts for the asked run until the wait ends

#### Scenario: The setup of the queue's own tree

- **WHEN** `main + #1`'s run could not start in `github` on `linux-x64`,
  at the step `setup`, since its tree names `bun`, and an asked run for
  `github` on `linux-x64` is open
- **THEN** the asked run's job starts at the next round, while the run of
  `main + #1` waits

### Requirement: A submission that waits for a fault names it

`sluice status <n>` SHALL name, for an undecided submission, each of the
queue's faults on a system where its combination has no run under way
and no result, a pass with nothing run among them, with the step, its words and the next try. For one with
no combination under test, it SHALL name each. Its `--json` SHALL carry
them under `start_failures`, each entry as `sluice status <branch>
--json` gives it, with the next try's time under `next_at` while a wait
stands.

#### Scenario: A submission under test

- **WHEN** #1's run on `linux-x64` waits for `forge`, whose next try is
  at 13:20Z, and `sluice status 1` runs
- **THEN** it names `pool/forge` (`linux-x64`), the step, its words and
  13:20Z, and `sluice status 1 --json` carries an entry under
  `start_failures` with `host`, `system`, `step`, `words`, `since`,
  `runs` and `next_at`

#### Scenario: A submission behind it

- **WHEN** #2 is queued behind #1 with no combination under test
- **THEN** `sluice status 2` names the same fault and the same next try

#### Scenario: A submission whose run goes on elsewhere

- **WHEN** #1 needs `linux-x64` alone, `forge`'s fault on `linux-x64`
  stands, and a host runs #1's combination
- **THEN** `sluice status 1` names no fault

#### Scenario: A submission whose checks there have nothing to run

- **WHEN** #1 changes nothing that its checks on `linux-x64` read, so
  they passed with no job, and `forge`'s fault on `linux-x64` stands
- **THEN** `sluice status 1` names no fault

#### Scenario: Decided

- **WHEN** #1 has landed and the fault still stands
- **THEN** `sluice status 1` names no fault
