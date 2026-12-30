# Spec Delta

## MODIFIED Requirements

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

- **WHEN** host `a` keeps main, a person opens `#12` into main, and
  somebody who may push approves it, every condition holding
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
