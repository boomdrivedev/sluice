# branch-lead Specification

## Purpose

Has one host at a time advance a branch, and lets the remote refuse the
late push of a host that lost the lead.

## Requirements

### Requirement: Each decision of the lead reads the lead

Each decision of the lead SHALL read the lead's last event, except the
end of a run, which reads the run's claim. So a former lead's decision
SHALL not stand, and that host SHALL read who leads
(`one-lead-advances-a-branch-at-a-time@49c042012573`).

#### Scenario: A host wakes

- **WHEN** a host that led `main` wakes after another took the lead, and
  judges a combination
- **THEN** its decision does not stand, and it reads that the other
  leads

### Requirement: The lead keeps its branch by its live connection

A lead SHALL keep its branch while it is connected to the store that the
branch's events are in and can push to the branch's remote. It SHALL
write no event to keep it.

#### Scenario: A long run

- **WHEN** a run of `main` takes four leases, and the lead stays
  connected
- **THEN** no other host takes `main`, and the store gains no event of
  its lead

### Requirement: How another host takes the lead

A host that would take the lead SHALL measure the lease on its own
clock, from when it last saw the lead connected and able to push. Its
own reconnect SHALL start the count again. It SHALL use no other host's
time, ask the former lead nothing, and take no branch that has nothing
to do. On a branch with signers and a remote, only a host whose
signature the branch accepts SHALL take the lead. Any host SHALL be able
to submit.

#### Scenario: A clock that is an hour ahead

- **WHEN** the lead's clock is an hour ahead
- **THEN** another host takes the lead one lease after it last saw the
  lead connected, and not before

#### Scenario: A host with no accepted signature

- **WHEN** the only live host signs with a key that `main` does not list
- **THEN** it submits, and does not take the lead

### Requirement: A ref on the remote names the lead

On a branch with a remote, `refs/sluice/lead/<branch>` SHALL name the
lead's copy of the store, its host and a count that each change of lead
raises. A change of lead SHALL go in this order: its event stands, the
ref moves, the new lead reads the branch, it acts. The ref SHALL go with
its branch (`a-ref-on-the-remote-names-a-branchs-lead@0b2ac5d04332`).

#### Scenario: A take

- **WHEN** `studio` takes `main` from `box`
- **THEN** `studio`'s event stands, then the ref names `studio` with the
  next count, then `studio` reads `main`, and only then does it act

#### Scenario: The branch is removed

- **WHEN** sluice removes `bolt/x`
- **THEN** its lead ref is gone too

### Requirement: A landing moves the branch and the lead ref together

Each landing SHALL move the branch and its lead ref in one atomic push,
over its own count alone. A new lead SHALL write the ref only over a
lower count than its own. A push refused at the lead ref SHALL mean that
the lead is lost. It SHALL be no refusal of the work, by sluice or the
forge.

#### Scenario: The lead sleeps in a landing

- **WHEN** `box` sleeps before its push, `studio` takes the lead, and
  `box` wakes and pushes
- **THEN** the remote refuses the push whole, `main` has not moved, and
  `box` says that it lost the lead and blames nobody

### Requirement: Another store refuses and names the holder

A host whose store does not sync with the lead's SHALL refuse a submit,
a pool's start and a landing, and name the holder. A person SHALL move
the lead by a command. That command SHALL say that open submissions stay
behind in the old store, and SHALL name each one where the old store is
on the same computer.

#### Scenario: A second laptop

- **WHEN** a second host with a store of its own submits to `main`
- **THEN** the submit is refused, and names the host that leads `main`
  and the command that moves the lead

#### Scenario: The move

- **WHEN** a person moves the lead of `main` between two stores of one
  computer while `#4` and `#5` are open
- **THEN** the command names `#4` and `#5` as staying in the old store,
  and moves the lead

### Requirement: With the cloud away

Where the store syncs and the cloud is out of reach, a run under way
SHALL go on. A branch with a remote SHALL get no new claim, lead or
landing, and a submission SHALL wait and say once why. All SHALL go on
by itself once the cloud answers. A branch with no remote, and a store
that does not sync, SHALL land as always.

#### Scenario: A submit with the cloud away

- **WHEN** the cloud is out of reach, and a submission is made to `main`
- **THEN** the submit says once that it waits for the cloud, and is
  decided once the cloud answers

#### Scenario: A branch with no remote

- **WHEN** the cloud is out of reach, and a submission is made to a
  branch with no remote
- **THEN** it is tested and lands
