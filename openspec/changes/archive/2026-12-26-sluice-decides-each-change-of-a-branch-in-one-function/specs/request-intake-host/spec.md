## ADDED Requirements

### Requirement: The host that leads a branch takes its pull requests in

A branch's pull requests SHALL be taken in only where it has signers and
a remote, by the host that leads it, under intake's lock. No other host
SHALL ask GitHub for the branch's open pull requests, and no host SHALL
keep, read or push an intake mark, `refs/sluice/intake/<branch>` (58,
72, 137; rule core.33).

#### Scenario: A branch that another host leads

- **WHEN** another host keeps main and its lease has not passed
- **THEN** a `sluice wait` on this host asks GitHub nothing about main's
  open pull requests

#### Scenario: A policy with no signers

- **WHEN** main's policy names no `[signers]` and gives main a
  `pull_requests` table, and `sluice step main` runs on host A
- **THEN** main is refused naming `[signers]`, and A asks GitHub nothing
  about main's open pull requests

#### Scenario: The host that keeps it takes them in

- **WHEN** host `a` keeps main, and a person opens `#12` into main with
  every condition holding
- **THEN** `a`'s next pass submits `#12`, and nothing is pushed to
  `refs/sluice/intake/main`

#### Scenario: A host that stopped

- **WHEN** host `a`, which kept main, stopped, and the lease has passed
  with `#12` waiting
- **THEN** `b` keeps main and takes `#12` in

#### Scenario: A mark on the remote is read by nothing

- **WHEN** the remote holds `refs/sluice/intake/main` naming host `c`,
  and host `a` keeps main
- **THEN** `a` takes main's pull requests in, and no fetch of main
  brings that ref

### Requirement: A withdrawal for a hand-over holds no pull request

No submission SHALL be withdrawn for a hand-over. A withdrawal whose
record names `withdrawn.handed_over_to` SHALL hold no pull request: the
host that keeps the branch SHALL take it in again at its head, with no
draft. Any other withdrawal SHALL hold one, whatever its words (120;
record 0088 as amended;
`an-upgrade-of-flume-or-sluice-starts-with-no-state@3df6bbb4825a`).

#### Scenario: An older operator's withdrawal

- **WHEN** a submission of `pull/12`, opened by `sluice submit`, was
  withdrawn by the operator before withdrawals named a host
- **THEN** `pull/12` waits for its submitter's act as before

#### Scenario: A hand-over's words with no host named

- **WHEN** a submission of `pull/12` was withdrawn by `b takes main's
  pull requests in`, and its record names no `handed_over_to`
- **THEN** `pull/12` waits for its submitter's act, as after any other
  withdrawal (`a_hand_overs_withdrawal_holds_no_request` in
  `crates/sluice/src/profiles/github/pulls.rs`)

## REMOVED Requirements

### Requirement: One host takes a branch's pull requests in

**Reason**: "The host that leads a branch takes its pull requests in"
states it for a branch's records as they are, without the scenarios that
they made untrue.

**Migration**: Read "The host that leads a branch takes its pull
requests in" in this spec.

### Requirement: A withdrawal an older sluice wrote for a hand-over holds no pull request

**Reason**: "A withdrawal for a hand-over holds no pull request" states
it for a branch's records as they are, without the scenarios that they
made untrue.

**Migration**: Read "A withdrawal for a hand-over holds no pull request"
in this spec.
