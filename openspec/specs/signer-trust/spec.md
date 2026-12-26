# signer-trust Specification

## Purpose

Says whose results a branch's gate trusts, with a remote and without
one, so that a name or a row in a store never stands for a signature.

## Requirements

### Requirement: A trust list names whose results count

A gate with signers, a remote and a `trust` list SHALL trust the results
of the signers in that list, signed with a key held for that signer. A
gate with signers and a remote but no `trust` list SHALL trust nothing
until the policy names one
(`a-run-counts-only-through-a-signer-the-gate-trusts@0a385e899361`).

#### Scenario: No list

- **WHEN** `main` has a remote and the policy has signers, and `main`
  names no `trust`
- **THEN** no result counts for `main`

### Requirement: The policy lists each key of a signer

A signer's key SHALL be one that the policy lists for it. A signer's
name SHALL prove nothing
(`a-run-is-taken-only-by-its-system-and-a-listed-key@5f0f60b45b6c`).

#### Scenario: The name with another key

- **WHEN** a result names the signer `box`, and the policy does not list
  its key for `box`
- **THEN** the result counts as missing

### Requirement: Another host's unsigned result counts for nothing

An unsigned result that another host recorded SHALL count for nothing,
whatever store holds it.

#### Scenario: One drive, no signers

- **WHEN** two hosts share a drive, `main` has no signers, and the host
  that does not lead records an unsigned pass
- **THEN** the pass counts for nothing

### Requirement: Pools that start jobs, and pull requests, need signers and a remote

A pool that starts jobs, and pull requests, SHALL need signers and a
remote, and no account. sluice SHALL refuse a pull request table on any
other branch, for that branch alone, and say what to add.

#### Scenario: A drive with no account

- **WHEN** a host with no account leads `main`, which has signers, a
  remote and a `github` pool
- **THEN** it takes in `main`'s pull requests and starts the pool's jobs

#### Scenario: No signers

- **WHEN** `bolt/x` has a pull request table and no signers
- **THEN** `bolt/x` is refused, the refusal names the tables to add, and
  `main` goes on

### Requirement: A laptop needs no key

With no remote, sluice SHALL ask no key of the host that takes a run,
also where the policy has `[signers]`. The leading host's own runs SHALL
count
(`sluice-needs-no-key-account-or-network-to-land-on-a-branch-with-no-remote@b0952948c130`).

#### Scenario: Signers and no remote

- **WHEN** a policy has `[signers]`, `main` has no remote, and the host
  has no key
- **THEN** a submission is tested on that host and lands
