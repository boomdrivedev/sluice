# landing-takes Specification

## Purpose

Takes each landing into the branches that follow the landed one, by the
host that leads each of them and with as few calls to the remote as it
can.

## Requirements

### Requirement: The following branch's lead makes the take

A landing's event SHALL wake the queue of each following branch, on
whichever host leads it. Where such a branch has no live lead, the host
that landed SHALL take the lead and make the take. Where that branch has
signers and does not accept that host's signature, the take SHALL wait
for a host that it accepts
(`sluice-takes-each-landing-into-each-branch-that-follows-its-base@8412dd3852ce`).

#### Scenario: Two hosts

- **WHEN** `box` lands on `main`, and `studio` leads `bolt/x`
- **THEN** `studio` makes the take of `main` into `bolt/x`

#### Scenario: Nobody leads it

- **WHEN** no live host leads `bolt/x`
- **THEN** `box` takes the lead of `bolt/x` and makes the take

#### Scenario: A signature it does not accept

- **WHEN** nobody leads `bolt/x`, and it does not accept `box`'s
  signature
- **THEN** the take waits, and the status says for whom

### Requirement: A take goes through its own branch's queue

A take SHALL go through the following branch's own queue and gate, with
the policy `auto`. It SHALL use the commits that the landing left in the
clone, and fetch only where the clone lacks them. It SHALL ask no remote
beyond its own push, and one fetch where that push's lease is refused.

#### Scenario: On the host that landed

- **WHEN** the clone holds the landing's commits
- **THEN** the take makes no fetch

#### Scenario: On another host

- **WHEN** `studio`'s clone lacks the landing's commits
- **THEN** the take makes one fetch

### Requirement: A take that fails is its branch's own work

A take that conflicts or fails SHALL go back as the following branch's
own work, and that branch's reader SHALL read it.

#### Scenario: A conflict

- **WHEN** `main`'s landing conflicts with `bolt/x`
- **THEN** the conflict is a submission of `bolt/x`, and the reader of
  `bolt/x` gets it

### Requirement: The calls of a landing with takes are bounded

A take's push SHALL be leased from the revision that sluice last landed
there. Beyond the landing's own calls, a landing with takes SHALL make
at most one push for each take that lands and for each run of it that
another machine takes, one push of the lead ref and one read for each
change of lead, and one fetch for each refused lease or commit that a
clone lacks.

#### Scenario: Three following branches

- **WHEN** a landing on `main` is taken into three branches with nothing
  else moving
- **THEN** the count is three pushes beyond the landing's own calls, and
  no fetch

#### Scenario: A lease refused

- **WHEN** someone pushed to `bolt/x` past the queue
- **THEN** the take makes one fetch, and one push more
