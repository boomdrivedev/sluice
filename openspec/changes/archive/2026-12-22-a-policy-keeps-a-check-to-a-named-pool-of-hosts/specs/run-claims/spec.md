# Spec Delta

## MODIFIED Requirements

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

## ADDED Requirements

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
