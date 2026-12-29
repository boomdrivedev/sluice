# Spec Delta

## MODIFIED Requirements

### Requirement: A pool signs as its kind's signer

A `github` pool's `signer` SHALL be a `github` signer, a `codebuild`
pool's a `kms` signer, and a pool of hosts' an `ssh` signer, which lists its
machines' own keys (`a-pools-type-decides-its-signers-type@37b660681d7e`); a pool whose
`signer` is of another kind SHALL be refused, naming the pool, its kind
and its signer's.

#### Scenario: A pool signing as another kind of signer

- **WHEN** `[pools.forge]`, a `github` pool, signs as an `ssh` signer,
  `[pools.studio]`, a pool of hosts, signs as a `github` signer,
  `[pools.aws]`, a `codebuild` pool, signs as an `ssh` or a `github`
  signer, or either of the first two signs as a `kms` signer
- **THEN** the policy is refused, naming the pool, its kind and its
  signer's (`a_pool_signs_as_its_kinds_signer` in
  `crates/sluice-core/src/policy.rs`)

### Requirement: The policy lists its pools in order

The policy SHALL accept `[pools.<name>]` tables, each of one kind: a
`github` workflow path, `codebuild`, a pool in AWS, or `hosts`, a pool of
hosts. Each SHALL name the `signer` of its runs, and one that starts jobs
its `runners`: for each system, a `github` runner label or the name of a
`codebuild` run machine. A runner for a system its signer may
not claim SHALL be refused. The order written SHALL be the order pools
are tried (107).

#### Scenario: A runner for a system the signer may not claim

- **WHEN** `[pools.forge] signer = "forge"` has a runner for
  `macos-arm64` and `[signers.forge] systems` lacks it
- **THEN** the policy is refused, naming `pools.forge` and `macos-arm64`

#### Scenario: A kind of pool that sluice does not have

- **WHEN** `[pools.build]` names a kind that is none of `github`,
  `codebuild` and `hosts`
- **THEN** the policy is refused, naming the key
  (`a_pool_of_an_unknown_kind_is_refused` in
  `crates/sluice-core/src/policy.rs`)
