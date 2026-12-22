# Proposal

## Why

One change to a repository makes every read of it wait. After a submit,
a withdrawal or a branch's removal, `sluice host` answers a status only
from a reading that began after the change. No reading can begin while a
pass of the queue runs, and a pass asks remotes, lands, releases
checkouts and pushes notices, so it can take minutes. On 2026-12-21, on
a client's host with fourteen branches in play, each read of one
repository waited its most, 33 seconds, for 17 to 33 minutes at a time,
and then answered as not current. A resident's answer to a read holds
every change before its ask, and waits for no round, no pass, no settle
and no remote
(`a-read-holds-each-change-before-its-ask-and-waits-for-no-pass@02f08bc0be1a`).

One round can also release checkouts for several times ten seconds. Each
step of a round that releases takes ten seconds of its own and makes its
own write, so a change of the repository waits longer than the rule
allows (`a-long-release-keeps-no-ask-waiting-past-one-round@8c5938363245`).

## What Changes

- Each change that `sluice host` makes or is told of has its own read of
  the repository's state, begun at once, beside the pass in flight. It
  asks no remote and no forge.
- A status, an overview, the home view, a forecast, `sluice inbox` and
  `sluice outcomes` wait for that read alone, and only for the changes
  asked before them. The read's ask starts nothing.
- The wait of half a minute stays as a bound for a host whose own files
  cannot be read in time. Past it, or where the state read failed, the
  read is answered from the state last kept, with when that was read.
- `sluice inbox` no longer waits while a round pushes a notice into a
  session, which can take ten seconds for each notice. The round pushes
  with the store of the outcomes free, and records what became of the
  push after it.
- A round of a branch releases checkouts one time, for ten seconds at
  most from the first, always trying the first. It writes what became of
  all of them, and the runs it closes, in one write. This holds for the
  instance that leads the branch and for each other one.
- Each checkout a round did not try stays listed for the next round.
  Until a round has tried each, the host starts and claims no run of the
  branch.
- A change still waits for the pass in flight and the changes asked
  before it, and its client gets a line every ten seconds until the
  answer
  (`sluice-host-sends-a-line-every-ten-seconds-while-it-makes-a-change@82eea48f0777`).
  `sluice host` does this now. This change tests it beside a read that is
  answered at once.

Out of scope:

- A pass that asks fewer remotes, or keeps a branch's records off its
  remote. It waits on the bolt `sluice-keeps-a-branchs-records-in-its-store`,
  which lands apart from this change.
- `sluice wait` and `sluice refresh`, which wait for the queue or the
  remote as acts. They wait on no change.
- `sluice submit --status`, which takes a pull request's submissions in
  and is answered as a change, and `sluice forge check` and
  `sluice pool check`, which ask a remote. They wait on no change.
- A watch's and a subscription's documents, which still come after each
  reading. They wait on no change.
- flume host's status, which has its own rule in flume. It waits on
  flume's own change.

## Capabilities

### New Capabilities

None.

### Modified Capabilities

- `resident-reads`: a read holds each change before its ask and waits
  for no pass; its bound is met only where the host's own files are not
  read in time; a change still waits, with a line every ten seconds.
- `overview-reader`: a one-shot read waits only for the state read of a
  change before its ask.
- `host-events`: a change's own state read runs beside the reading in
  flight.
- `resident-subscriptions`: a change's own state read is one kind of
  read, with one in flight.
- `place-release`: a round has one time for releasing and one write, and
  a read waits for no round.
- `outcome-delivery`: a notice's push holds no inbox.

## Impact

- `crates/sluice/src/host_process/tasks.rs`: the state read of a change,
  its marks, and what a one-shot read waits for.
- `crates/sluice/src/host_process/mod.rs`, `index.rs` and `pass.rs`: the
  state read itself.
- `crates/sluice-core/src/step.rs` and `release.rs`: one release for
  each round, and the push of a notice outside the hold.
- `crates/sluice-seams/src/lib.rs`: what the hold of a drive's
  deliveries promises.
- Tests in those crates, and in
  `crates/sluice/tests/end_to_end/resident.rs`.
- `site/src/content/docs/reference/commands.md`, "One-shot reads".
- No command, option, exit code, record format or socket message
  changes. flume needs no change.
