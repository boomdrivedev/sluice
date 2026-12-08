# Design

## Context

See proposal.md for why. What shapes the approach:

- Today `Line` (`crates/sluice-core/src/line.rs`) holds a branch's
  deliveries, read from `deliveries.jsonl` and `.finished/deliveries.jsonl`
  and written back with the branch's records. `Line::push_outcome`
  records a delivery with weir's `record` in the same write that decides
  the outcome and queues the round's outbox item; `perform_outbox`
  (`step.rs`) pushes the notice and records the hand-over with `deliver`,
  then drops the item. `Line::hand`, `Line::confirm_resubmitted`,
  `Owed::hand` and `Sluice::confirm` (`owed.rs`) record hand-overs and
  confirmations in the same records, and `home.rs` carries the feed to a
  new home. No feed counter exists: `record` numbers a delivery from the
  whole feed it is given.
- `inbox`, `confirm`, `outcomes`, `status` and a wait are answered inside
  `sluice host` (`host_process/reads.rs`, `changes.rs`), whose binding
  holds the host's `Stores` (`crates/sluice-store/src/drive.rs`). Only
  `sluice host` opens a drive's store
  (`a-tool-opens-its-store-for-a-drive-through-weir-resident`).
  `Recorded` commits a write's events to the store of each drive its
  submissions name, and `Stores::events` reads a store's events in its
  log's order.
- `sluice-store` depends on `sluice-core`, not the reverse, and the CLI
  tests in `crates/sluice/tests/outcomes.rs` and the conformance suite run
  `sluice::run` over `sluice_fakes::Fakes`, with no host process and no
  store.
- weir's main, `47487cc3`, lands `bolt/weirs-deliveries-are-events-of-a-store`:
  `weir-delivery` holds the four events `Delivery`, `Handover`,
  `Confirmation` and `Known` of the formats `weir-delivery/3`,
  `weir-handover/1`, `weir-confirmation/3` and `weir-known/1`, none with a
  number; every call takes the store's events as `Numbered`, each with
  its number in the store's order; `read_after` serves a reader with
  storage of its own; and the trait `weir_delivery::Store` (`read`,
  `add`) is what `weir_pack::conform_deliveries` holds a deliverer's
  store to. A tool's store version `N` names them `v<N>.Delivery` and so
  on (weir's `delivery-records` spec,
  `weir-delivery-alone-spells-a-deliverys-records@714e5d3e55eb`).
- One store of a drive holds the events of every repository and branch
  the host serves (`a-store-of-a-drive-is-named-by-its-store-and-its-drive`),
  and a submission's number is its branch's, so `12` can be a submission
  of `main` and of `bolt/x` at once (`number-lookup`).
- flume's change `flumes-deliveries-are-events-of-its-store` makes
  flume's deliveries events of flume's store, with the same crate. The
  one owner of a delivery's form and calls is `weir-delivery`; sluice and
  flume each hold the four events in their own store
  (`flumes-and-sluices-inboxes-share-one-delivery-form-and-one-crate-in-weir`).

## Goals / Non-Goals

**Goals:**

- Each outcome, hand-over, confirmation and known name is an event of
  the store of its submission's drive, and nothing of them is in a
  branch's records.
- An outcome is never lost to a store commit that failed or a host that
  stopped between the round's write and the commit.
- `sluice inbox --json`'s document keeps its fields and their meanings.

**Non-Goals:**

- A table of deliveries in the store, or weir's `prune`: the delivery
  calls read the four kinds of event from the store's log.
- Reading or carrying an earlier sluice's `deliveries.jsonl`.
- A way for one host to read another's `sluice_local`.

## Decisions

### 1. Version 4 holds weir's four events under `sluice.deliver`

`schema/v4/` holds `Delivery`, `Handover`, `Confirmation` and `Known`,
each closed, each with `format` first and the fields `weir-delivery`
gives, so `weir_delivery::json` reads a v4 event's arguments as they
stand. Each names one permission, `sluice.deliver`, since `sluice host`
commits every one of them, a confirmation too, on the word of the
command that asked. The cloud's pin of version 4 adds the permission
(`the-cloud-leads-each-stores-schema`).

Alternatives: a field of sluice's own in an event, such as the
repository or the branch, is not taken: it breaks
`weir-delivery-alone-spells-a-deliverys-records`. A permission for each
event, such as `sluice.confirm`, is not taken: no member and no other
tool commits these events today.

### 2. A key and a reader in the store name the repository

A delivery's key in the store is `<repository>:<branch>:<id>:<outcome>`
and its reader `<repository>:<work>`, the work a worktree's branch or
`pull/<n>`. A git branch name holds no `:`, nor does an id or an
outcome, so each reads back from the right, whatever the repository's
name holds. Everything sluice prints keeps the key `<id>:<outcome>` and
the reader the work alone: a notice, `sluice confirm`'s words, and
`key` and `reader` in each `delivery` document.

Alternatives: the key `<id>:<outcome>` alone is not taken, since weir's
`record` returns the delivery that stands under a held key
(`a-second-record-under-a-held-key-returns-the-delivery-that-stands`)
and `main`'s 12 would swallow `bolt/x`'s, or another repository's.
Printing the store's key is not taken: it changes every notice, the
command that confirms it, and the document flume reads.

### 3. A seam of a drive's deliveries, beside the other seams

`sluice-seams` gains a trait `Deliveries`: the drives whose stores the
host keeps, a read of one drive's delivery events in its store's order,
each its name, its arguments as JSON and its number, an add of events to
one drive's store, all or none, a hold of one drive's deliveries for one
act, and a line said on the host's log. The seam speaks JSON, not weir's
types, so it is built before weir moves (decision 10). `Seams` carries
it, so `sluice-core` keeps its direction of dependency.
`sluice-store` implements it over `Stores`: the read is the store's log
narrowed to the four `v4` names, each event's number its sequence number
in the leader's log; the add commits the events as one commit. The fakes
implement it in memory, one store for each drive, a store shareable
between two hosts' fakes as a drive that syncs is, and keep each line
said, so the conformance suite reads the host's log. An adapter in
`sluice-core` over the seam and one drive implements
`weir_delivery::Store`, spelling each event through
`weir_delivery::json`; the pack and every call take it.

Alternatives: `sluice-core` reading `Stores` itself is not taken: it
turns the crates' dependency round, and leaves the fakes' tests with no
store. A table of the deliveries is not taken (Non-Goals): the log
already holds every event in order.

### 4. The round's outbox is the commit's retry

`push_outcome` keeps queueing the outbox item in the write that decides
the outcome, and records nothing. `perform_outbox`, for each item, under
the hold of the submission's drive's deliveries: records the delivery
with `record` and adds what it gives; on a failed add, says it on the
host's log, leaves the item and goes to the next; then pushes as today,
adds the hand-over that `deliver` gives, and drops the item from the
branch's records. A round that runs again finds the key held and adds
nothing, and pushes only where no hand-over and no confirmation stand
(`the-round-pushes-an-outcome-at-most-once`). The item keeps its
submission from the finished records until then
(`a-finished-submission-leaves-the-live-records-unchanged-in-form`).

Alternatives: committing after the write and letting a failure pass, as
for version 1's events, is not taken: the event would be the outcome's
only record, and it would be lost. A list of outcomes still to commit
beside the store is not taken (`a-reader-keeps-its-own-position`); the
outbox item is the round's own work, gone once done, and holds no number
and no position.

### 5. The host that runs the round records the delivery

The round's host, the one that performs the outbox, records the
delivery in its copy of the store of the submission's drive. A drive
that an account's `host.toml` names syncs, so its outcomes reach each
host attached to it. `local` is the host's own drive, and never syncs
(`a-host-that-is-not-attached-serves-one-drive-named-local`).

Alternatives: the submitting host taking the outcome up from the
branch's records is not taken: it is a second way an outcome becomes a
delivery, every host reading every remote branch for its own
submissions, where a drive's sync is already the one way a store's
events reach another host (`every-tools-records-for-a-drive-are-its-livestore-store`).

### 6. One act at a time for each store

The hold of a drive's deliveries is a lock in `sluice host` for each
drive. A read of the events, weir's call and the add of what it gives
happen under it, and so do the round's push between `record` and its
hand-over, and an inbox's read, print and hand-overs. This takes the
place of the branch's lock for deliveries: `The command and the round
never both deliver one outcome` holds across branches of one store, and
two confirmations never both read one position. Only `sluice host` opens
a store, so a lock in its process is enough.

### 7. A position is one number of one store, read and confirmed there

A reader's position in a store is weir's: the number of the delivery
its newest confirmation names there. `sluice inbox` and `sluice status`
read weir's `pending` over each store's events and keep the deliveries
of the repository and, for an inbox, of the worktree's readers.
`sluice confirm <id>:<outcome>` finds, in each store, the deliveries
whose key holds the worktree's repository and that `<id>:<outcome>`, and
whose reader the worktree reads as; it confirms each with `confirm`.
`sluice outcomes --drive <id> --after <n>` is `read_after` over that
drive's events, keeping the repository's deliveries; its `position` is
`read_after`'s `last`, or the number before the first delivery whose
branch it could not read
(`sluice-outcomes-reads-every-delivery-after-a-position@835d1815bb15`).
The read is of the repository it runs in, since each element is its
submission's record, read from that repository's branches.

### 8. Where a hand-over reached, and who confirmed, go on the host's log

A `v4.Handover` holds the way, `by`, and no place; a `v4.Confirmation`
holds no `by`. `sluice host` says on its own log, through the seam's
line, which `sluice-store` sends where `Stores::say` sends a store's
failure, where each hand-over reached (the pane, the request, the path or the
agent) and who confirmed (the reader, `operator`, `resubmission`, a
wait, a post). The branch's log keeps its `pending` line, which is the
round's own, and writes no `handed` and no `confirmed` line; it still
reads those lines in a log an earlier sluice wrote.

Against `an-outcome-is-owed-to-the-entrys-work-until-its-reader-confirms@011b2a80f471`,
which breaks "a hand-over ... kept ... in a file or on the host, beside
sluice's store": the host's log is the process's account of its acts,
which no read of sluice reads and nothing counts from, not a record of a
hand-over. The store holds no path and no session
(`drive-store`: "The store holds only what its events name").

### 9. Every store the host keeps is read

A read of what is owed reads each store whose folder `host/stores/`
holds, opening a store that is not open. A drive that no `host.toml`
names opens at its first commit today, so after a restart its
deliveries would be unread until then. A store that cannot be opened is
named in the read's `unread` with its words.

### 10. weir at its main

Every weir crate moves from `184d9747` to `47487cc3` in one step, since
`weir-pack`'s cases and `weir-delivery`'s calls move together and every
weir crate is taken at one revision. `weir-delivery/3` has no `Record`,
no `upgrade` and no number in a delivery, so the move and the end of the
line's feed are one task: the schema and the seam come first, and the
core moves onto the seam as weir moves. The landings between the two
revisions change `weir-resident` and `weir-schema` too (a store's sync
health, the check of each event before it commits, the generated event
list); that task builds with them and writes the generated Rust again
where the generator's output changed.

## Risks / Trade-offs

- [Outcomes owed in a `deliveries.jsonl` at the upgrade are never handed
  over] → `sluice status <branch> --all` and `sluice wait <id>` still give
  each decided submission from its record; the proposal names this out of
  scope.
- [A remote branch shared by hosts with no attached drive: one host's
  round leaves another's submitter's outcome in its own `sluice_local`]
  → said in the proposal; such hosts attach to a drive. The notice to a
  session on another host was never pushed from here either.
- [A synced store's local event takes a new number when the store's copy
  rebases, so a number `sluice outcomes` gave may move] → a confirmation
  names a key, not a number, so a held position never moves; a reader
  with its own number may be handed a delivery again, which
  `a-reader-keeps-its-own-position` allows and LiveStore's settled order
  bounds.
- [Each read walks every delivery event of each store] → the walk is
  linear (`pending` reads each event once); a table and `prune` wait for
  a store that is slow to read.
- [The round holds a store's lock across a push into a pane] → the push
  is bounded by the driver's own time limit; an inbox of that store waits
  for it, as it waited for the branch's lock before.
- [Moving weir brings unrelated changes] → the task that moves it runs
  the store's check of its generated Rust and weir's pack through the
  seam before any other delivery task.

## Migration Plan

1. Land with sluice's next release; `sluice host` hands over to the new
   process as for any release, and opens each kept store.
2. Each outcome decided from then on is in the store. Earlier ones stay
   in the submissions' records; their `deliveries.jsonl` is left on disk,
   unread.
3. Rollback: an earlier sluice reads its `deliveries.jsonl` as it stood
   and sees no outcome decided under this one; the store keeps its
   version 4 events, which the earlier sluice's schema does not name and
   LiveStore passes over with a warning, its default for an unknown
   event.
