# run-claims Specification

## Purpose
Decides which host runs which combination's checks when many hosts
serve one branch: a host takes a run by recording a claim, earliest
first, up to its own bound, and a claim lapses when its host stops
(75 to 77, 81, 107).

## Requirements

### Requirement: A run is taken only by a recorded claim
The lead SHALL open combinations within the branch's `parallel` window
and assign them to no host. A host SHALL run a combination's checks only
after its claim on that run is written to the branch's state, and only
while the host's bound has room, counting every check running on the
host, whatever repository it serves (71, 75).

#### Scenario: Two hosts reach for one run
- **WHEN** hosts A and B both try to claim the same run from the same version of `main`'s state
- **THEN** exactly one claim is written, and only that host runs the checks

#### Scenario: A full host claims nothing
- **WHEN** host A's bound is full
- **THEN** host A claims no run, whatever the window allows

#### Scenario: A host full with another repository's runs claims nothing
- **WHEN** host A's bound is 2 and two runs of another repository are running on it
- **THEN** host A claims no run of `main`, whatever the window allows

### Requirement: Runs are claimed earliest first
A host SHALL NOT claim a later open combination of a chain while an
earlier open combination of that chain is unclaimed (76).

#### Scenario: The first combination first
- **WHEN** combinations #1 and #1+#2 of `main` are open and neither is claimed
- **THEN** a host with room for one run claims #1

### Requirement: Each host shows it is alive and how much room it has
Each host running sluice for a repository whose branch's records are on
its remote SHALL rewrite `refs/sluice/hosts/<host>` on that remote at
the cadence of its sign-of-life bound, with the checks running on the
host, every repository's, the gate's allocation of cores and memory,
the cores and memory those checks hold, and the even share a check with
no declared cost takes there, whether or not it leads any branch. Only
that host SHALL write its ref.

#### Scenario: A host's sign of life
- **WHEN** `sluice run` is running on host A, whose allocation is twelve cores and 48 GiB with `max = 4`, and one run costing eight cores and 12 GiB is under test
- **THEN** `refs/sluice/hosts/A` is rewritten at least once per sign-of-life bound and says one run held, eight of twelve cores and 12 of 48 GiB held, and an even share of three cores

#### Scenario: Another repository's runs leave less room
- **WHEN** host A's allocation is twelve cores with `max = 4` and no cost declared, one run of `main` is under test, and one run of another repository on host A is running
- **THEN** `refs/sluice/hosts/A` says two runs held and six of twelve cores held

#### Scenario: The lead shows it is alive
- **WHEN** host A leads `main` and holds a claim on one of its runs
- **THEN** `refs/sluice/hosts/A` is rewritten at least once per
  sign-of-life bound, as every other host's is
  (`a_lead_shows_its_sign_of_life_as_any_claim_holder` in
  `crates/sluice-conformance/tests/conformance/run_life.rs`)

### Requirement: A claim lapses with its host's sign of life
A claim SHALL lapse once a reader has seen its host's sign of life
unchanged for the sign-of-life bound, by the reader's own observation
from when it first read that sign of life, never for the length of its
run, never because the lead changed, and never because the reader took
the lead. A lapsed claim's run SHALL end with no outcome, its checks
held by a follow-up run, and a result reported under a claim its host
no longer holds SHALL NOT be written (60, 73, 77).

#### Scenario: A host stops mid-run
- **WHEN** host A claimed a run of `main` and is switched off
- **THEN** after the sign-of-life bound the claim lapses, the run ends with no outcome, and another host claims its follow-up run

#### Scenario: A long run keeps its claim
- **WHEN** a run takes 40 minutes and its host keeps rewriting its sign of life
- **THEN** the claim holds until the run reports, within the branch's `timeout` counted from the run's own start

#### Scenario: A late report
- **WHEN** host A returns after its claim lapsed and tries to report the run's result
- **THEN** the result is not written to the branch's state, and the combination's outcome is the one its follow-up run reports

### Requirement: A returning host releases its checkouts before it claims
A host SHALL claim nothing while a checkout it made belongs to a
combination that has a result or is obsolete, or to a claim it no longer
holds; it SHALL release those first (25, 34, 81).

#### Scenario: Back after a lapse
- **WHEN** host A returns with a checkout left from a lapsed claim, and the run has since passed on host B
- **THEN** host A releases that checkout, running its release command, before it claims any run

### Requirement: Runs go to standing hosts before pools
The lead SHALL start a run on a pool only when no live host able to take
it has room by its last sign of life: one of the run's system, whose
signer the branch trusts, on which every check of the run may run.
Among pools that start a job, the lead SHALL take the first the policy
lists that runs the run's system and where every check of the run may
run (107;
`a-pool-gets-a-run-only-when-no-live-host-has-room@2ae0b07cff0f`).

#### Scenario: The box has room
- **WHEN** a run needs `linux-x64`, and the `box` host signs for `linux-x64`, is trusted by `main`, and has room
- **THEN** the box claims the run and no job starts on the pool (S41)

#### Scenario: The box is full
- **WHEN** the same run is open and the box has no room
- **THEN** the lead starts the run on the first pool the policy lists that runs `linux-x64`

#### Scenario: Checks that may run only in pools
- **WHEN** a run needs `linux-x64`, `[runs_on]` lets its checks run only in `forge`, `forge`'s usual start is 90 seconds, and the box has room
- **THEN** the box claims nothing, and the lead starts the run on `forge` at its first round

#### Scenario: A pool the run's checks may not use
- **WHEN** the policy lists `[pools.forge]` before `[pools.github]`, each with a runner for `linux-x64`, and `[runs_on]` lets the run's checks run only in `github`
- **THEN** the lead starts the run on `github`, and no job starts on `forge`

#### Scenario: No pool where the checks may run has a runner
- **WHEN** a run needs `macos-arm64`, `[runs_on]` lets its checks run only in `github`, and `github` has no runner for `macos-arm64`
- **THEN** the run stays open, and once the branch's `timeout` has passed since it opened it ends with no outcome, the combination not passed and no submission blamed

#### Scenario: A pool of hosts, then a pool that starts a job
- **WHEN** `[runs_on]` lets a run's checks run in `studio`, a pool of hosts, and in `github`, whose usual start is 90 seconds, `studio`'s one machine is full, and a trusted host of the same system outside the pool has room
- **THEN** the lead counts no room of the other host, and starts the run on `github` once 90 seconds have passed with no room on `studio`'s machine

### Requirement: The policy lists pools in order
The policy SHALL accept `[pools.<name>]` tables, each of one kind: a
`github` workflow path, a `codebuild` table of its region and sign
project, or `hosts`, a pool of hosts. Each SHALL name the `signer` of
its runs, and one that starts jobs its `runners`: for each system, a
`github` runner label or a `codebuild` run project. A runner for a
system its signer may not claim SHALL be refused. The order written
SHALL be the order pools are tried (107).

#### Scenario: A runner for a system the signer may not claim
- **WHEN** `[pools.forge] signer = "forge"` has a runner for `macos-arm64` and `[signers.forge] systems` lacks it
- **THEN** the policy is refused, naming `pools.forge` and `macos-arm64`

#### Scenario: A CodeBuild pool
- **WHEN** `[pools.codebuild]` has `codebuild = { region = "us-east-1", sign = "sluice-sign" }`, `signer = "codebuild"`, a `kms` signer, and `runners = { linux-x64 = "sluice-run-linux-x64" }`
- **THEN** the policy reads a pool of kind `codebuild` whose run for `linux-x64` goes to the project `sluice-run-linux-x64`
  (`a_codebuild_pool_names_its_region_sign_project_and_runners` in
  `crates/sluice-core/src/policy.rs`)

### Requirement: A claimed run's checkout is made at its combination

A host SHALL make a claimed run's checkout at its combination however
the claim reached it: a round's own start, a claim it read after its
round fetched the branch's combinations, or a pool's job. Where the host
lacks the combination, it SHALL first fetch the combination's own ref,
`refs/sluice/combinations/<branch>/<id>`, from the branch's remote, and
no other; a host that holds it SHALL fetch nothing for it (82, C.6;
record 0118).

#### Scenario: A pool's job on a machine that lacks the combination

- **WHEN** the lead launches a run of `bolt/x` on the forge's pool, and
  the pool's machine starts the claimed run holding none of its
  combination
- **THEN** the machine fetches the combination by its own ref, makes the
  checkout at it, and starts its tests
  (`a_pools_job_makes_its_place_at_a_combination_only_the_remote_holds`
  in `crates/sluice-conformance/tests/conformance/could_not_start.rs`)

#### Scenario: A combination only the remote holds

- **WHEN** host B opened combinations `c7` and `c8` of `main`, and host
  A, holding neither, fetches `c7`
- **THEN** host A holds `c7` alone, and a checkout made at it holds it
  (`a_combination_only_the_remote_holds_is_fetched_and_a_place_made_at_it`
  in `crates/sluice/tests/remote_refs.rs`)

#### Scenario: A host that holds the combination

- **WHEN** host `a` claims a run of a combination its round fetched
- **THEN** it starts the run's tests with no fetch of the combination
  of its own
  (`a_host_that_holds_the_combination_fetches_nothing_more` in
  `crates/sluice-conformance/tests/conformance/could_not_start.rs`)

### Requirement: A live claim's report is written whichever instance leads
The report of a run whose claim holds SHALL be written as the run's end
by its claim holder, whichever instance leads the branch when it
reports (60, 73, 88).

#### Scenario: A new lead and a live claim
- **WHEN** host B takes the lead of `main` while host A, showing its sign of life, holds a claim on a running run
- **THEN** A's claim holds, and A's report is written as the run's end
  (`a_change_of_lead_keeps_a_live_claim` in
  `crates/sluice-conformance/tests/conformance/run_life.rs`)

### Requirement: A pool signs as its kind's signer
A `github` pool's `signer` SHALL be a `github` signer, a `codebuild`
pool's a `kms` signer and a pool of hosts' an `ssh` signer, which lists
its machines' own keys
(`a-pools-type-decides-its-signers-type@86d32ddbc38a`); a pool whose
`signer` is of another kind SHALL be refused, naming the pool, its kind
and its signer's.

#### Scenario: A pool signing as another kind of signer
- **WHEN** `[pools.codebuild]` signs as a `github` signer, `[pools.forge]`, a `github` pool, signs as a `kms` signer, or `[pools.studio]`, a pool of hosts, signs as a `github` signer
- **THEN** the policy is refused, naming the pool, its kind and its signer's
  (`a_pool_signs_as_its_kinds_signer` in
  `crates/sluice-core/src/policy.rs`)

### Requirement: A host's sign of life keeps its own clock
`sluice host` SHALL rewrite a host's sign of life on a clock of its own,
at most half the host's sign-of-life bound apart, while the repository
has work in play, whatever a round or a release takes. It SHALL write
it as the host's last round wrote it, with its room and its time read
afresh, one write at a time, so no host lapses a claim of a live host
(`a-claim-lapses-only-when-its-holder-shows-no-sign-of-life`).

#### Scenario: A long release or round
- **WHEN** host A holds a claim on a run of `main`, its sign-of-life
  bound is two minutes, and its pass waits ten minutes on a release or
  a round
- **THEN** `sluice host` on A rewrites `refs/sluice/hosts/A` once a
  minute meanwhile, as A's last round wrote it, and no host lapses A's
  claim (`a_long_pass_keeps_the_hosts_sign_of_life_on_its_own_clock` in
  `crates/sluice/src/host_process/tasks.rs`;
  `a_claim_holds_while_its_holder_shows_its_sign_of_life_between_rounds`
  in `crates/sluice-conformance/tests/conformance/run_life.rs`)

#### Scenario: A binding let go
- **WHEN** the repository has no work in play, and `sluice host` lets
  its binding go
- **THEN** it rewrites no sign of life for it on its own clock
  (`a_long_pass_keeps_the_hosts_sign_of_life_on_its_own_clock`)

### Requirement: The lead reads a host's room against the run's cost on that host

The lead SHALL read a live host's room from its last sign of life, its
allocation less the cores and memory it holds, and SHALL count the host
as having room for a run only where the run's cost on that host, its
declared cost or that host's even share, fits in both. Its own room it
SHALL read from its own count. A sign of life that gives no allocation
SHALL count as no room
(`a-pool-gets-a-run-only-when-no-live-host-has-room@1ae7e9f4251b`).

#### Scenario: Room for the cores but not the build

- **WHEN** a run of `main` costs eight cores, and the box, which can
  take it, holds six of its twelve cores by its last sign of life
- **THEN** the lead counts the box as having no room for the run

#### Scenario: Room for the build

- **WHEN** the same run is open and the box holds four of its twelve
  cores and none of its memory
- **THEN** the box claims the run, and no job starts on a pool

#### Scenario: An older host's sign of life

- **WHEN** a live host that can take a run shows a sign of life that
  gives no allocation
- **THEN** the lead counts that host as having no room for the run

### Requirement: A run waits a pool's usual start before the pool takes it

While a live host that can take a run is full, the lead SHALL give the
run to the pool it would take only once no such host has had room for
it for longer than that pool's usual start, on the lead's own clock
from its last round that found room, or else from its first round that
saw the run open. A run no live host can take, or bound for a pool with
no usual start, SHALL go at once.

#### Scenario: The box frees within the pool's start

- **WHEN** `main`'s pool's usual start is 90 seconds, the box, which can
  take a run, is full when the run opens, and a run on the box ends 40
  seconds later
- **THEN** no job starts on the pool, and the box claims the run

#### Scenario: The box stays full

- **WHEN** the pool's usual start is 90 seconds and the box stays full
- **THEN** the lead starts the run on the pool at its first round more
  than 90 seconds after it first saw the run open

#### Scenario: A pool with no recorded start

- **WHEN** the box is full and `main`'s records hold no start of the pool
- **THEN** the lead starts the run on the pool at once

#### Scenario: No host of the run's system

- **WHEN** a run needs `linux-x64` and no live host that can take it is
  `linux-x64` or lists it among its systems
- **THEN** the lead starts the run on the pool at once, whatever the
  pool's usual start

#### Scenario: A new lead

- **WHEN** host B takes `main` from host A while a run waits for the
  pool's usual start
- **THEN** host B measures the wait from its own first round that saw
  the run open, and gives the run to the pool no sooner than that

### Requirement: A pool's usual start is the median of its last twenty starts

A branch's records SHALL keep, for each pool, the time from dispatch to
start of its last twenty runs on that branch, written as the lead writes
each pool's run running. The pool's usual start SHALL be their median,
the lower of the two middle times where they are even in number. A pool
none of whose runs the branch recorded starting SHALL have none.

#### Scenario: Three starts

- **WHEN** `main`'s records hold three runs of the pool `forge` that
  started 60, 300 and 90 seconds after their dispatch
- **THEN** the pool `forge`'s usual start on `main` is 90 seconds

#### Scenario: The twenty-first start

- **WHEN** `main`'s records hold twenty starts of the pool `forge` and
  the lead writes another of its runs running
- **THEN** the records hold the newest twenty, the oldest gone

### Requirement: A pool's job reads its claim's run as the remote holds it

`sluice job run`, `job sign` and `job record` SHALL each ask every
remote of the job's repository once before they read anything, and
SHALL read the branch, its records and the run their claim holds from
what that ask brought, never from a copy no ask filled. A refused ask
SHALL fail the command
(`a-head-and-a-candidate-are-fetchable-by-every-host-that-can-act-on-them@31f5f6683fe2`).

#### Scenario: Each job on a machine that holds nothing yet

- **WHEN** the lead dispatches a run of `main` under `pool/forge/1`, and
  the run job, the sign job and its record each run in a checkout that
  holds none of the remote's records
- **THEN** `sluice job run` finds the run and keeps its report, `job
  sign` signs its keys, and `job record` writes the run ended and
  closed under the claim
  (`a_pools_jobs_find_the_run_of_main_their_claim_holds_on_a_machine_that_holds_nothing`
  in `crates/sluice/tests/in_process/cli.rs`)

#### Scenario: A CodeBuild sign build's empty repository

- **WHEN** the sign build's repository names `origin` and holds nothing
  of it
- **THEN** `sluice job sign --build` and `job record --build` find the
  run the build names and end it under its claim
  (`job_record_build_ends_the_run_with_what_the_key_signed` in
  `crates/sluice/tests/in_process/cli.rs`)

#### Scenario: No revision of the branch to read its remote from

- **WHEN** a repository names `origin`, holds no revision of `main`, and
  asks `main`'s remote
- **THEN** no remote is called and `main`'s records read empty; its ask
  of every remote makes one call, and `main`'s records read as origin
  holds them
  (`a_repository_that_holds_nothing_reads_the_records_once_it_asks_every_remote`
  in `crates/sluice/src/profiles/records.rs`)

### Requirement: A pool of hosts is the hosts that sign as its signer

A `[pools.<name>]` table with `hosts = {}` SHALL name a pool of hosts,
whose machines are the hosts that sign as its `signer`. `hosts` SHALL
take no key, and the pool no `runners` and no `setup`: a machine's
systems are those its signer may claim, and its tools its own. A policy
that writes any of them SHALL be refused, naming the pool and the key.

#### Scenario: A Mac set aside for checks

- **WHEN** `[signers.studio]` lists one `ssh` key and
  `systems = ["macos-arm64"]`, and `[pools.studio]` has `hosts = {}` and
  `signer = "studio"`
- **THEN** the policy reads a pool of hosts whose machine is the host
  that signs with that key as `studio`

#### Scenario: Runners on a pool of hosts

- **WHEN** `[pools.studio]` has `hosts = {}`, `signer = "studio"` and
  `runners = { macos-arm64 = "macos-15" }`
- **THEN** the policy is refused, naming `[pools.studio]` and `runners`

#### Scenario: A key hosts does not take

- **WHEN** `[pools.studio]` has `hosts = { max = 4 }`
- **THEN** the policy is refused, naming `[pools.studio]`, `hosts` and
  `max`

### Requirement: sluice starts no job for a pool of hosts

A machine of a pool of hosts SHALL claim runs itself, as any host does,
and sluice SHALL dispatch no job to the pool and wake none for a
submission. A submission SHALL wake the first pool the policy lists that
starts a job.

#### Scenario: A pool of hosts listed first

- **WHEN** the policy lists `[pools.studio]`, a pool of hosts, before
  `[pools.forge]`, and a submission is made
- **THEN** `forge` is woken, no job is dispatched to `studio`, and
  `studio`'s machine claims the runs it may take

### Requirement: A check kept to a pool of hosts waits for that pool's machines

A run whose checks may run only in pools of hosts SHALL stay open until
a machine of one of them claims it, whatever room any other host has.
Where the branch's `timeout` passes first, the run SHALL end with no
outcome, the combination not passed and no submission blamed.

#### Scenario: The pool's machine is full

- **WHEN** a run is kept to `studio`, whose one machine is full, and the
  host that leads the branch, of the same system, is idle
- **THEN** the run stays open, and `studio`'s machine claims it once it
  has room

#### Scenario: The pool's machine is off

- **WHEN** a run is kept to `studio`, no machine of it is live, another
  trusted host of the same system is, and the branch's `timeout` passes
- **THEN** the run ends with no outcome, saying that no host that may
  take it was live, the combination is not passed and nobody is blamed

### Requirement: A pool's job starts only for a check that its combination can change

Before the lead claims a combination's run for a pool that starts jobs,
it SHALL read which of the run's checks the combination affects since the
branch's revision. Where it affects none, the lead SHALL start no job. It
SHALL write the run ended and closed, each check passed, saying that
nothing ran and why
(`a-run-runs-the-checks-its-candidate-affects@e25bf2350d01`).

#### Scenario: A system whose checks the combination cannot change

- **WHEN** a verdict covers `bolt/x`, which requires `a:test` on
  `macos-arm64` and `b:test` on `linux-x64`, each bound for the pool
  `forge`, and `#2` changes only `a/lib`
- **THEN** one job starts, for `a:test`, the run of `linux-x64` ends with
  `b:test` passed and nothing run, no result of `b:test` is signed for
  the combination, and `#2` lands once `a:test` passes
  (`an_unaffected_check_lands_with_no_job` in
  `crates/sluice-conformance/tests/conformance/run_life/pool_reading.rs`)

#### Scenario: A system whose check the combination can change

- **WHEN** the same, and `#2` changes `a/lib` and `b/lib`
- **THEN** a job starts on each system, and `#2` lands only once both
  checks have passed
  (`an_affected_check_never_lands_without_its_job` in
  `crates/sluice-conformance/tests/conformance/run_life/pool_reading.rs`)

#### Scenario: A tag whose tasks the combination cannot change

- **WHEN** `bolt/x` requires `#gate` on `macos-arm64` and `#lint` on
  `linux-x64`, and `#2` changes a file that a task of `#gate` reads and
  no task of `#lint` does
- **THEN** no job starts on `linux-x64`, and `#2` lands once `#gate`
  passes
  (`a_tag_its_combination_cannot_change_lands_with_no_job` in
  `crates/sluice-conformance/tests/conformance/run_life/pool_reading.rs`)

### Requirement: A pool's job holds only the checks that its combination can change

Where a run that follows no other holds some checks that its combination
affects and some that it does not, the lead SHALL claim the run for the
pool with the first alone. It SHALL write the others in a run of their
own, of the same system, ended with no job.

#### Scenario: Two checks on one system

- **WHEN** a verdict covers `bolt/x`, which requires `a:test` and
  `b:test`, both on `macos-arm64` and bound for the pool `forge`, and
  `#2` changes only `a/lib`
- **THEN** one job starts and holds `a:test` alone, `b:test` ends passed
  in a run of its own with nothing run, no second job starts, and `#2`
  lands
  (`a_pools_job_holds_only_the_checks_its_combination_affects` in
  `crates/sluice-conformance/tests/conformance/run_life/pool_reading.rs`)

### Requirement: A pool's job runs every check where the reading rules none out

Where the affected reading fails, or no verdict covers the branch's
revision, the lead SHALL start the job of each run bound for a pool with
every check that the run holds
(`an-uncovered-revision-runs-every-required-check@77cc01a1885f`). After a
reading that failed, the job SHALL run each of them and narrow none by a
reading of its own.

#### Scenario: A reading that fails

- **WHEN** a verdict covers `bolt/x`, which requires `a:test` on
  `macos-arm64` and `b:test` on `linux-x64`, `#2` changes only `a/lib`,
  and the affected reading fails
- **THEN** a job starts on each system, each runs its check, and `#2`
  lands on their signed results
  (`a_reading_that_fails_runs_every_check` in
  `crates/sluice-conformance/tests/conformance/run_life/pool_reading.rs`)

#### Scenario: A revision that no verdict covers

- **WHEN** no verdict covers `bolt/x`, and `#1` changes only `a/lib`
- **THEN** a job starts on each system, and nothing asks what the
  combination affects
  (`an_uncovered_revision_runs_every_check` in
  `crates/sluice-conformance/tests/conformance/run_life/pool_reading.rs`)

### Requirement: A check that no task of the tree gives is never read as unaffected

The lead SHALL read a required check as one that the combination cannot
change only where a task of the combination's own tree gives it, and the
reading names none of those tasks.

#### Scenario: A check that the combination takes away

- **WHEN** `bolt/x` requires `a:test` and `z:test`, and no task of
  `#2`'s tree gives `z:test`
- **THEN** `z:test` is not read as unaffected, whatever `#2` changes, and
  its run keeps its job
  (`a_check_no_task_gives_is_never_unaffected` in
  `crates/sluice-core/src/step.rs`)

### Requirement: The lead passes over what waits to try a branch again

While a pool waits to try a branch again on a system, the lead SHALL
start no job of it for the branch's runs on that system, and SHALL give
such a run to the next pool in the policy's order that may take it.
While a host waits, the lead SHALL count none of that host's room for
those runs, so a pool may take them at once
(`a-pool-gets-a-run-only-when-no-live-host-has-room@2ae0b07cff0f`).

#### Scenario: A second pool

- **WHEN** the policy lists `[pools.forge]` and then `[pools.github]`,
  each with a runner for `linux-x64`, and `forge` waits on `linux-x64`
- **THEN** the lead starts the open run on `linux-x64` on `github`

#### Scenario: One pool alone

- **WHEN** `forge` is the one pool that runs `linux-x64`, it waits, and
  no host may take the run
- **THEN** the run stays open, and the lead starts it on `forge` at the
  first round after the wait

#### Scenario: A host with room that waits

- **WHEN** the box, which has room, could not start a run on `linux-x64`
  and waits, and `forge` runs `linux-x64`
- **THEN** the lead starts the run on `forge` at its next round, without
  the wait of the pool's usual start
