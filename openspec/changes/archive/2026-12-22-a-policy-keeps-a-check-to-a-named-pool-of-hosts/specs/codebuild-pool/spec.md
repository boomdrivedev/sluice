# Spec Delta

## ADDED Requirements

### Requirement: sluice pool check names a pool of hosts

`sluice pool check <branch>` SHALL say, for each pool of hosts the policy
at the branch's revision names, that its machines are the hosts that sign
as its signer and claim runs themselves, and whether the branch's `trust`
lists that signer, and SHALL ask AWS and GitHub nothing for it. It SHALL
fail, naming the check, the pool and its signer, where the branch
requires a check that may run only in pools of hosts whose signers its
`trust` does not list, since no pass of it then counts.

#### Scenario: A pool the branch trusts

- **WHEN** `main` trusts `sessions` and `studio`, and `[pools.studio]` is
  a pool of hosts that signs as `studio`
- **THEN** `sluice pool check main` names `[pools.studio]` as the hosts
  that sign as `studio`, and exits zero

#### Scenario: A check kept to a pool the branch does not trust

- **WHEN** `main` trusts `sessions` alone and requires `a:test`, which
  `[runs_on]` keeps to `studio`
- **THEN** `sluice pool check main` fails, naming `a:test`,
  `[pools.studio]` and `studio`

#### Scenario: A pool only another branch uses

- **WHEN** `main` trusts `sessions` alone, and no check it requires is
  kept to `studio`
- **THEN** `sluice pool check main` says that `main`'s trust does not
  list `studio`, and does not fail for it
