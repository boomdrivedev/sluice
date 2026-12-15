## MODIFIED Requirements

### Requirement: sluice pool check names who may run a branch's queue

`sluice pool check <branch>` SHALL say, for a branch whose policy names
signers, which signers' hosts may run its queue, those in its trust a
host can sign as; and SHALL fail, naming the branch, where its trust
names none, since no host can then run its queue (rule core.60; record
0119). Its advice SHALL give that signer `systems = []` only for hosts
that run the queue alone.

#### Scenario: A gate that trusts only the pool's signer

- **WHEN** `main` trusts only `codebuild`, the pool's `kms` signer
- **THEN** `sluice pool check main` says `failed  main's trust names no
  signer a host signs as, so no host can run its queue and it forms
  nothing: trust the signer the hosts that run its queue sign as beside
  the pool's, naming their system where agents run their checks on them,
  or with systems = [] where they only run its queue`, and exits non-zero
  (`pool_check_names_a_branch_whose_queue_no_host_can_run` in
  `crates/sluice/tests/cli.rs`)

#### Scenario: A gate that trusts the hosts' signer beside the pool's

- **WHEN** `main` trusts `box`, an `ssh` signer whose `systems = []`,
  and `codebuild`
- **THEN** `sluice pool check main` says `main's queue is run by a host
  signing as box`
  (`pool_check_says_a_fleet_tests_side_by_side` in
  `crates/sluice/tests/cli.rs`)

## ADDED Requirements

### Requirement: sluice init codebuild says how the hosts that run the queue sign

Once `sluice init codebuild --stack <name>` appends the pool, it SHALL
say that a branch's `trust` names `codebuild` beside the signer of the
hosts that may run its queue, whose `systems` name theirs where agents
run their checks on them and are `systems = []` only where they run the
queue alone
(`a-host-where-agents-run-checks-signs-for-its-own-system@17a997c1608a`).

#### Scenario: The pool appended

- **WHEN** `sluice init codebuild --stack sluice` appends
  `[signers.codebuild]` and `[pools.codebuild]`
- **THEN** it says ``a branch's `trust` names codebuild and the signer
  the hosts that may run its queue sign as, its `systems` naming theirs
  where agents run their checks on them, or `systems = []` where they
  only run its queue, and the branch's `systems` the systems its runs
  need``
  (`init_codebuild_from_a_stack_appends_the_pool` in
  `crates/sluice/tests/cli.rs`)
