## ADDED Requirements

### Requirement: A host ends the runs whose repository it has no clone of

Where a host holds a run of a branch with a remote, and each look of its
process for ten minutes found no clone of the repository, it SHALL end the
run itself as lost, with no outcome, whoever leads the branch. A host that
restarted SHALL do so for each such run that its store holds. A clone that
is there and does not read is not gone. It SHALL end none while a clone
that it serves cannot be named.

#### Scenario: The only clone goes

- **WHEN** a host that stays connected loses its only clone of a
  repository, and holds a run there
- **THEN** it ends the run, and another host claims its follow-up run
  (`a_run_ends_whose_connected_computer_lost_its_only_clone` in
  `crates/sluice-store/tests/store/two_hosts.rs`)

#### Scenario: A clone that is away for a moment

- **WHEN** the only clone is not found for less than ten minutes, or is
  there and does not read
- **THEN** the run stays the host's, which serves the clone again once it
  is back, with no command run there
  (`a_repository_that_is_back_is_listed_again` in
  `crates/sluice/src/host_process/upkeep.rs`,
  `a_run_ends_whose_connected_computer_lost_its_only_clone` in
  `crates/sluice-store/tests/store/two_hosts.rs`, and
  `a_registered_clone_that_does_not_read_is_still_there` in
  `crates/sluice/src/host_process/registered.rs`)

### Requirement: The policy lists its pools in order

The policy SHALL accept `[pools.<name>]` tables, each of one kind: a
`github` workflow path, or `hosts`, a pool of hosts. Each SHALL name the
`signer` of its runs, and one that starts jobs its `runners`: for each
system, a `github` runner label. A runner for a system its signer may
not claim SHALL be refused. The order written SHALL be the order pools
are tried (107).

#### Scenario: A runner for a system the signer may not claim

- **WHEN** `[pools.forge] signer = "forge"` has a runner for
  `macos-arm64` and `[signers.forge] systems` lacks it
- **THEN** the policy is refused, naming `pools.forge` and `macos-arm64`

#### Scenario: A kind of pool that sluice does not have

- **WHEN** `[pools.build]` names a kind that is neither `github` nor
  `hosts`
- **THEN** the policy is refused, naming the key
  (`a_codebuild_pool_is_refused_as_an_unknown_kind` in
  `crates/sluice-core/src/policy.rs`)

## MODIFIED Requirements

### Requirement: Each host shows it is alive and how much room it has

A host's sign of life SHALL be its live connection to the store of the
drive, and no event. On it each host that can take runs of a branch with
signers and a remote SHALL say the checks running on the host, every
repository's, the gate's allocation of cores and memory, the cores and
memory those checks hold, and the even share a check with no declared
cost takes there, whether or not it leads any branch. Only that host
SHALL say its own.

#### Scenario: A host's sign of life

- **WHEN** `sluice run` is running on host A, whose allocation is twelve
  cores and 48 GiB with `max = 4`, and one run costing eight cores and
  12 GiB is under test
- **THEN** A's sign of life stands while A is connected, and says one
  run held, eight of twelve cores and 12 of 48 GiB
  held, and an even share of three cores

#### Scenario: Another repository's runs leave less room

- **WHEN** host A's allocation is twelve cores with `max = 4` and no
  cost declared, one run of `main` is under test, and one run of another
  repository on host A is running
- **THEN** A's sign of life says two runs held and six of twelve cores
  held

#### Scenario: The lead shows it is alive

- **WHEN** host A leads `main` and holds a claim on one of its runs
- **THEN** A's sign of life stands while A is connected, as every other
  host's does
  (`a_lead_shows_its_sign_of_life_as_any_claim_holder` in
  `crates/sluice-conformance/tests/conformance/run_life.rs`)

### Requirement: A claim lapses with its host's sign of life

A claim SHALL lapse once the lead has not seen its host connected for
the sign-of-life bound, by the lead's own observation from when it last
saw it, never for the length of its run, never because the lead changed,
and never because the reader took the lead. The count SHALL start again
after the lead's own reconnect. A lapsed claim's run SHALL end with no
outcome, its checks held by a follow-up run, and a result reported under
a claim its host no longer holds SHALL NOT be written (60, 73, 77).

#### Scenario: A host stops mid-run

- **WHEN** host A claimed a run of `main` and is switched off
- **THEN** after the sign-of-life bound the claim lapses, the run ends
  with no outcome, and another host claims its follow-up run

#### Scenario: A long run keeps its claim

- **WHEN** a run takes 40 minutes and its host stays connected
- **THEN** the claim holds until the run reports, within the branch's
  `timeout` counted from the run's own start

#### Scenario: A late report

- **WHEN** host A returns after its claim lapsed and tries to report the
  run's result
- **THEN** the result is not written to the branch's state, and the
  combination's outcome is the one its follow-up run reports

### Requirement: A pool signs as its kind's signer

A `github` pool's `signer` SHALL be a `github` signer, and a pool of
hosts' an `ssh` signer, which lists its machines' own keys
(`a-pools-type-decides-its-signers-type@86d32ddbc38a`); a pool whose
`signer` is of another kind SHALL be refused, naming the pool, its kind
and its signer's.

#### Scenario: A pool signing as another kind of signer

- **WHEN** `[pools.forge]`, a `github` pool, signs as an `ssh` signer,
  or `[pools.studio]`, a pool of hosts, signs as a `github` signer
- **THEN** the policy is refused, naming the pool, its kind and its
  signer's (`a_pool_signs_as_its_kinds_signer` in
  `crates/sluice-core/src/policy.rs`)

### Requirement: A host's sign of life keeps its own clock

`sluice host` SHALL keep a host's connection, and say its room on it, on
a clock of its own while the repository has work in play, whatever a
round or a release takes, so no host lapses a claim of a live host
(`a-claim-lapses-only-when-its-holder-shows-no-sign-of-life`).

#### Scenario: A long release or round

- **WHEN** host A holds a claim on a run of `main`, its sign-of-life
  bound is two minutes, and its pass waits ten minutes on a release or a
  round
- **THEN** A's sign of life stands meanwhile, and no host lapses A's
  claim
  (`a_long_pass_keeps_the_hosts_sign_of_life_on_its_own_clock` in
  `crates/sluice/src/host_process/tasks.rs`;
  `a_claim_holds_while_its_holder_shows_its_sign_of_life_between_rounds`
  in `crates/sluice-conformance/tests/conformance/run_life.rs`)

#### Scenario: A binding let go

- **WHEN** the repository has no work in play, and `sluice host` lets
  its binding go
- **THEN** it says no room for it on its own clock
  (`a_long_pass_keeps_the_hosts_sign_of_life_on_its_own_clock`)

## REMOVED Requirements

### Requirement: A pool's job reads its claim's run as the remote holds it

**Reason**: A job of a pool gets its run in the call that starts it, and
reads no record of the branch.

**Migration**: `pool-hand-over`'s "A run in a pool that starts jobs is
two jobs" says what a job gets and reads.

### Requirement: The policy lists pools in order

**Reason**: "The policy lists its pools in order" states it for a
branch's records as they are, without the scenarios that they made
untrue.

**Migration**: Read "The policy lists its pools in order" in this spec.
