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
host, every repository's, and the room the host's bound has left,
whether or not it leads any branch. Only that host SHALL write its ref.

#### Scenario: A host's sign of life
- **WHEN** `sluice run` is running on host A with a bound of 4 and one run under test
- **THEN** `refs/sluice/hosts/A` is rewritten at least once per sign-of-life bound and says one run held and room for three

#### Scenario: Another repository's runs leave less room
- **WHEN** host A's bound is 4, one run of `main` is under test, and one run of another repository on host A is running
- **THEN** `refs/sluice/hosts/A` says two runs held and room for two

#### Scenario: The lead shows it is alive
- **WHEN** host A leads `main` and holds a claim on one of its runs
- **THEN** `refs/sluice/hosts/A` is rewritten at least once per
  sign-of-life bound, as every other host's is
  (`a_lead_shows_its_sign_of_life_as_any_claim_holder` in
  `crates/sluice-conformance/tests/run_life.rs`)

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
signer the branch trusts. Among pools, the order the policy lists them
SHALL decide (107).

#### Scenario: The box has room
- **WHEN** a run needs `linux-x64`, and the `box` host signs for `linux-x64`, is trusted by `main`, and has room
- **THEN** the box claims the run and no job starts on the pool (S41)

#### Scenario: The box is full
- **WHEN** the same run is open and the box has no room
- **THEN** the lead starts the run on the first pool the policy lists that runs `linux-x64`

### Requirement: The policy lists pools in order
The policy SHALL accept `[pools.<name>]` tables, each with one kind, a
`github` workflow path or a `codebuild` table naming the region and the
sign project, the `signer` its jobs sign as, and `runners`, for each
system it runs, the runner label of a `github` pool or the run project
of a `codebuild` pool. A pool whose runners name a system its signer
may not claim SHALL be refused. The order written SHALL be the order
pools are tried (107).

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
  in `crates/sluice-conformance/tests/could_not_start.rs`)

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
  `crates/sluice-conformance/tests/could_not_start.rs`)

### Requirement: A live claim's report is written whichever instance leads
The report of a run whose claim holds SHALL be written as the run's end
by its claim holder, whichever instance leads the branch when it
reports (60, 73, 88).

#### Scenario: A new lead and a live claim
- **WHEN** host B takes the lead of `main` while host A, showing its sign of life, holds a claim on a running run
- **THEN** A's claim holds, and A's report is written as the run's end
  (`a_change_of_lead_keeps_a_live_claim` in
  `crates/sluice-conformance/tests/run_life.rs`)

### Requirement: A pool signs as its kind's signer
A `github` pool's `signer` SHALL be a `github` signer and a
`codebuild` pool's a `kms` signer; a pool whose `signer` is of another
kind SHALL be refused, naming the pool, its kind and its signer's.

#### Scenario: A pool signing as another kind of signer
- **WHEN** `[pools.codebuild]` signs as a `github` signer, or `[pools.forge]`, a `github` pool, signs as a `kms` signer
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
  in `crates/sluice-conformance/tests/run_life.rs`)

#### Scenario: A binding let go
- **WHEN** the repository has no work in play, and `sluice host` lets
  its binding go
- **THEN** it rewrites no sign of life for it on its own clock
  (`a_long_pass_keeps_the_hosts_sign_of_life_on_its_own_clock`)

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
  in `crates/sluice/tests/cli.rs`)

#### Scenario: A CodeBuild sign build's empty repository

- **WHEN** the sign build's repository names `origin` and holds nothing
  of it
- **THEN** `sluice job sign --build` and `job record --build` find the
  run the build names and end it under its claim
  (`job_record_build_ends_the_run_with_what_the_key_signed` in
  `crates/sluice/tests/cli.rs`)

#### Scenario: No revision of the branch to read its remote from

- **WHEN** a repository names `origin`, holds no revision of `main`, and
  asks `main`'s remote
- **THEN** no remote is called and `main`'s records read empty; its ask
  of every remote makes one call, and `main`'s records read as origin
  holds them
  (`a_repository_that_holds_nothing_reads_the_records_once_it_asks_every_remote`
  in `crates/sluice/src/profiles/records.rs`)
