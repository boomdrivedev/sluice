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

### Requirement: A computer that nobody trusts says so

While no computer that a branch trusts leads it, submit, status, step and
a wait as it begins SHALL say on an untrusted computer which signer it signs as and what is
missing: its table, its key or its place in `trust`. They SHALL give each
line to add whole, with the key's public half alone, and say that a person
pushes it straight to the remote. They SHALL refuse nothing for it
(`a-run-counts-only-through-a-signer-the-gate-trusts@0a385e899361`).

#### Scenario: A new computer

- **WHEN** `main` trusts only `box`, nobody leads it, and a computer that
  signs as `new` submits to it
- **THEN** the submission is taken; submit, `sluice status main` and
  `sluice step main` name `new`, `[signers.new]` and the new `trust`; and
  the status says at the submission that it waits for a computer that `main`
  trusts
  (`a_signer_that_nobody_trusts_is_named_by_submit_status_and_step` in
  `crates/sluice/tests/in_process/cli.rs`)

#### Scenario: Trust lost after the submit

- **WHEN** `main` trusted `box` as its work was queued, its settings then
  trust `other` alone, nobody else leads it, and the computer that signs as
  `box` runs `sluice status main` or `sluice wait main`
- **THEN** each names `box` and the lines to add, and the wait says it once
  (`a_trust_lost_after_the_submit_is_named_by_status_and_wait` in
  `crates/sluice/tests/in_process/cli.rs`)

#### Scenario: Asked again

- **WHEN** that computer submits the same head to `main` again
- **THEN** the submission is given back, and the submit says it again
  (`a_submit_asked_again_names_the_signer_that_nobody_trusts_again` in
  `crates/sluice/tests/in_process/cli.rs`)

#### Scenario: Several worktrees with pull requests

- **WHEN** `main` takes pull requests, and that computer submits two
  worktrees to it as one act
- **THEN** the submit says it once, also where the requests still need a
  review
  (`a_group_submit_of_pull_requests_names_a_signer_that_nobody_trusts` in
  `crates/sluice/tests/in_process/requests.rs`)

#### Scenario: Another computer leads

- **WHEN** a computer that `main` trusts leads it, and one that signs as
  `new` submits
- **THEN** submit and status say nothing of `new`
  (`a_real_lead_elsewhere_keeps_its_words` in
  `crates/sluice/tests/in_process/cli.rs`)

#### Scenario: The lines and the queue

- **WHEN** the lines that would trust the first computer are submitted to
  `main` itself
- **THEN** they wait too, since `main`'s own commit says whom it trusts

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
