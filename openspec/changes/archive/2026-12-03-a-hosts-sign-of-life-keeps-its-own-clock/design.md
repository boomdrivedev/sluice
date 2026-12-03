## Context

A claim lapses only when its holder shows no sign of life for the bound
(`a-claim-lapses-only-when-its-holder-shows-no-sign-of-life`). A host
showed its sign of life only in a round: the lead in each round of its
own, every other host in each round that claims runs. `sluice host`'s
worker passes a repository on one lane: the release of the abandoned
checkouts and the unusable previews first, then one branch's round at a
time. Nothing showed the sign of life while a release command or a round
ran, so a pass longer than the bound lapsed this host's live claims at
another host's lead.

The family keeps liveness on a clock of its own. Boomdrive's runner
pings every 30 seconds, and no message of its work is a heartbeat.
boomdrive-cloud's planning renews a lease at half its length while its
host lives (`planning-renews-a-taken-lease-while-its-host-is-alive`).
This change gives sluice's sign of life the same shape.

## Goals / Non-Goals

**Goals:**

- A host's sign of life at most half the bound apart while its
  repository has work in play, whatever a round or a release takes.
- A release of the places nobody can use that holds no round.

**Non-Goals:**

- The release of a combination's checkout at its verdict, which a round
  makes under its branch's lock. It stays in the round.
- `crates/sluice/src/host_process/mod.rs`, which the change
  `sluices-clients-reach-sluice-host-alone` rewrites.

## Decisions

### D1. The core keeps what a round showed; the host process shows it again

A round's sign of life names the system that the branch's policy gives
this host. A sign of life between rounds must name the same system, or
a lead counts the host's room for another system. So the core keeps, in
a `SignOfLife` that the worker holds across its passes, the system that
the last round showed. `Sluice::show_alive_again` writes the sign of
life again with that system, and with its room and its time read
afresh. It writes nothing before a round has shown one.

Considered: rewrite the last bytes of the sign of life with a new time.
Its room would stand stale, and the host process would build the core's
document. Considered: read each branch's policy again for its system at
each show. That is git reads on a clock, beside the pass.

### D2. A keeper beside the worker, on tokio's clock

The worker starts a keeper task when it binds its repository and ends it
when it lets the binding go. The keeper shows the sign of life through a
core call on the pool for blocking work, at half the bound from one
start to the next. The binding is `Sync`, so the keeper and the release
share it with the worker's lane. A worker that panics ends its keeper.

The keeper shows the sign of life only while the work that it keeps is
in play: the last pass or step ended with work in play, or a round has
shown the sign of life since. An idle repository's binding, held for a
watch, starts no push (`an-idle-tick-starts-no-process`).

Each round still shows its sign of life. Considered: only the keeper.
The core's rounds would then show none without `sluice host`, and its
own tests of a round's sign of life would lose their subject.

Where `sluice host` passes only when asked, the host has no clock of
its own beside its passes (design D14 of
`sluice-host-runs-on-a-tokio-edge`), so the worker starts no keeper
there.

### D3. One beat at a time on each remote

A round's sign of life and the keeper's can come at once. Each is a
forced push of one ref. Two at once can refuse one of them, and a
refused write of a round's sign of life fails the round. So the remote's
profile writes one sign of life at a time.

### D4. The release apart from the pass

Each pass begins a release where none is under way: a core call beside
the worker's lane, which the pass waits for in no way. The release takes
each place's branch lock as before, so it never runs beside that
branch's round, and a long release holds only the rounds of its own
branch. A round of the pass's sluice releases none of these places
itself (`Sluice::releasing_apart`), so no place is released twice at
once.

What the release frees waits for the next pass, which tells it first.
While it waits, it keeps the worker, so a pass tells it. What a release
freed that no pass told is logged when the binding is let go.

A step's round releases what it finds, as `sluice step` says. It runs
one release at a time with the release apart, through one lock.

Where `sluice host` passes only when asked, each pass releases first
itself, so a pass that a command asks for tells what it released, as
before.

Considered: release in the worker's lane before each pass, as its own
work. A long release would still hold every round of the repository.

## Risks / Trade-offs

- A release that frees a place tells it one pass later, three seconds
  at most while work is in play.
- A failure to list the places to release no longer fails the pass. The
  pass says it as a warning, and the next release tries again.
