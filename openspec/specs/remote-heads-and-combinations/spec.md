# remote-heads-and-combinations Specification

## Purpose
When sluice host pushes a submitted head or a combination to a branch's
remote, so another machine can build it, what a host does with a head
only another host holds, and when a head or a combination leaves the
remote.

## Requirements

### Requirement: A submit pushes its head only for another lead

A submit SHALL keep its head in the submitting host's own clone. It
SHALL push the head to the branch's remote, under
`refs/sluice/heads/<oid>`, before the submission is written, only where
the branch's records name another host as its lead, or where the
branch's policy does not accept this host as its lead. A branch with no
signers or no remote SHALL have no head pushed.

#### Scenario: The host that leads submits

- **WHEN** `main` has signers and is on `origin`, host A leads `main`,
  no other host shows a sign of life, and a session on A submits to
  `main`
- **THEN** the submission is written, and origin holds no
  `refs/sluice/heads/` ref of its head

#### Scenario: Another host leads

- **WHEN** `main`'s records name host B as its lead, and a session on
  host A submits to `main`
- **THEN** origin holds `refs/sluice/heads/<oid>` of the head before the
  submission is written

#### Scenario: A host the branch does not accept as its lead

- **WHEN** `bolt/x` has signers and is on `origin`, its policy trusts
  only `box`, host S signs as no one, and a session on S submits to
  `bolt/x` while no host leads it
- **THEN** origin holds `refs/sluice/heads/<oid>` of the head before the
  submission is written

### Requirement: A host pushes its heads to another lead

At its round of a branch that another host leads, a host SHALL push the
head of each live submission it made to that branch that the remote
does not hold. A head the remote holds, by this host's push or by its
last fetch, SHALL be pushed no more.

#### Scenario: Back after another host took the branch

- **WHEN** host A submitted `#4` to `main` while it led `main`, A was
  switched off, host B took `main` after the lease, and A starts again
- **THEN** A's first round of `main` pushes `#4`'s head to origin, and
  B's next round forms a combination holding `#4`

#### Scenario: Pushed once

- **WHEN** A has pushed `#4`'s head, and A's rounds of `main` go on while
  B leads it
- **THEN** none of them pushes `#4`'s head again

### Requirement: A lead waits for a head it cannot fetch

A lead that lacks a submission's head after its ask SHALL form no
combination holding that submission, and SHALL blame, withdraw and
remove nothing for it. It SHALL test and land the submissions ahead of
it. `sluice status` of the branch SHALL say the submission waits for its
head, naming the host that submitted it.

#### Scenario: A head only a host that is off holds

- **WHEN** host B leads `main`, `#3` was submitted on B, `#4` was
  submitted on host A, which is off and never pushed `#4`'s head, and
  `#5` was submitted on B after `#4`
- **THEN** B tests and lands `#3`, forms no combination holding `#4`,
  blames no one, and `sluice status main` on B says `#4` waits for its
  head from A, with `#5` queued behind it

#### Scenario: The head arrives

- **WHEN** A then starts and pushes `#4`'s head
- **THEN** B's next round that asks origin forms the combination of `#4`
  and tests it

### Requirement: A combination is pushed only before another machine may run it

The lead SHALL keep each combination it forms in its own clone. It SHALL
push one, under `refs/sluice/combinations/<branch>/<id>`, only before a
run of it is open to the claim of another host, one the branch accepts
for the run's system that shows a sign of life within the bound, or is
claimed for a pool. While such a run is open, the lead's round SHALL
push its combination once such a host shows a sign of life.

#### Scenario: One host alone

- **WHEN** `main` has signers and is on `origin`, host A leads `main`
  and has room, no other host shows a sign of life, the policy names no
  pool, and A tests and lands `#4`
- **THEN** origin's `main` moves to the landing, and no ref under
  `refs/sluice/heads/` or `refs/sluice/combinations/` was pushed

#### Scenario: Another live host with room

- **WHEN** A leads `main` with no room, and host B, which `main` accepts
  for the run's system, shows a sign of life with room
- **THEN** A pushes the combination before the run is open to claims,
  and B claims the run and makes its checkout at the combination

#### Scenario: A pool's run

- **WHEN** no live host has room for a run of `main`'s combination, and
  the lead claims it for the forge's pool
- **THEN** the combination is on origin before the pool's job is
  dispatched

#### Scenario: A host that shows a sign of life later

- **WHEN** A opened a run it had no room for while no other host showed
  a sign of life, and host B, which may claim it, then shows one
- **THEN** A's next round of `main` pushes the combination, while the
  run is still open

### Requirement: A host claims only a combination it can fetch

A host other than the lead SHALL claim a run only of a combination it
holds after its ask. A run whose combination neither the host nor the
remote holds SHALL stay open, and that host's round SHALL claim nothing
of it.

#### Scenario: A combination the lead has not pushed

- **WHEN** host A leads `main` and opened a run whose combination is not
  on origin, and host B, which may claim it and has room, steps `main`
- **THEN** B claims nothing of that run, and it stays open

### Requirement: A forecast leaves out a submission whose head it lacks

A forecast that lacks the head of another host's submission SHALL leave
that submission out of what it forms, and SHALL name it with the host
that holds its head: `left out #<id>: its head is on <host>`, and with
`--json`, `left_out`, each item's `id` and `host`. It SHALL fail for no
such submission.

#### Scenario: Another host's head not pushed

- **WHEN** host A leads `main` and holds `#4`'s head, which origin does
  not hold, and `sluice submit main --check` runs on host B
- **THEN** it forms the forecast without `#4`, says `left out #4: its
  head is on A`, and exits as the rest of its forecast says

### Requirement: A head or a combination leaves the remote once nothing needs it

A head SHALL be removed from the remote once its submission has left the
queue and no combination holding it is open, and a combination once no
run of it is open to a claim. A removal SHALL call the remote only for a
ref this host pushed or its last fetch found there.

#### Scenario: Gone once landed

- **WHEN** a submission whose head A pushed lands, and no open
  combination holds it
- **THEN** its `refs/sluice/heads/<oid>` and each combination ref that
  held it are gone from origin

#### Scenario: Nothing pushed, nothing removed

- **WHEN** A tests and lands `#4`, whose head and combination it never
  pushed
- **THEN** no call to origin removes a head or a combination
