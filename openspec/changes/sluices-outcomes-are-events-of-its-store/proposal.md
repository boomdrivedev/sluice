# Proposal

## Why

sluice keeps each outcome of a submission as a delivery in the branch's
records, `deliveries.jsonl`, numbered by a feed of the branch's own and
written again whole with the rest of the branch's state. That is a
second log beside sluice's store, numbered apart from it, in records
that a write replaces; on 2026-12-08 on deneb a like log of flume's was
read as empty and written again from 1, and every reader's position was
lost. The user, that day: "storing these deliveries and overwriting
them means we are not properly using the live store design". The
decision `sluices-outcomes-are-events-of-its-store@585ed9de9fae` makes
each outcome an event of sluice's store for the drive, numbered by the
store's settled order, and keeps no feed of outcomes in a file or a
branch; `an-outcome-is-owed-to-the-entrys-work-until-its-reader-confirms@011b2a80f471`
and `a-reader-keeps-its-own-position@17a93cd4be84` bind it. weir's main
already holds the delivery calls over a store's events
(`a-deliverys-records-name-four-formats@96a18c0cc247`).

## What Changes

- Version 4 of sluice's store schema, in `schema/v4/`, holds a
  delivery's four events in weir's fields: `v4.Delivery`,
  `v4.Handover`, `v4.Confirmation` and `v4.Known`.
- The outcome of a submission from a worktree or a pull request is a
  `v4.Delivery` in the store of the submission's drive, committed by
  `sluice host` with weir's `record`. Its number is its place in that
  store's order. The round's outbox item stays in the branch's records
  until the delivery stands in the store, so a commit that fails is
  tried again and no outcome is lost.
- Each hand-over (`notice`, `inbox`, `wait`, `pull-request`), each
  confirmation (`sluice confirm`, `--as operator`, `inbox --confirm`,
  a wait's `--confirm`, a resubmission, a request's post) and each
  known name is an event of that store. `sluice host` takes a store's
  deliveries one act at a time.
- A reader's position is one place in a store's order, not one for each
  branch: a confirmation passes every earlier delivery of that reader in
  that store, whatever its branch.
- In the store, a key names the repository and the branch as well as
  the submission and its outcome, and a reader names the repository as
  well as the work; what sluice prints keeps `<id>:<outcome>` and the
  work's name, and `sluice confirm <id>:<outcome>` takes the key as a
  notice names it.
- **BREAKING** `sluice outcomes` reads one drive's store: `--drive <id>`
  (`local` where none is given) and `--after <number>`, one number of
  that store's order; its `position` is that number.
- **BREAKING** sluice writes and reads no `deliveries.jsonl`, no feed
  and no position in a branch's records, its live state or its finished
  records; a carry of a queue to another home carries none.
- The branch's log holds no `handed` or `confirmed` line; `sluice host`
  says each hand-over, with where it reached, and each confirmation,
  with who confirmed, on its own log.
- sluice takes weir at the revision that lands
  `bolt/weirs-deliveries-are-events-of-a-store`, and its store passes
  weir's pack of delivery cases.

## Capabilities

### New Capabilities

None.

### Modified Capabilities

- `drive-store`: version 4 holds a delivery's four events; the store of
  each drive the host keeps is read for its deliveries.
- `outcome-deliveries`: an outcome is a delivery event of the store of
  its submission's drive, recorded from the round's outbox; nothing of
  it is kept in the branch's records; the store passes weir's pack.
- `outcome-positions`: a position is one number of a store's order;
  `sluice outcomes` reads one drive's store after a number.
- `outcome-confirm`: a confirmation is an event of the store; a key is
  looked up in the stores; who confirmed is said on the host's log.
- `owed-outcomes`: what a branch owes, and a submission's `delivery`,
  are read from the store, numbered by its order.
- `inbox`: the inbox reads the stores the host keeps, one act at a time
  with the round, and moves one position per store.
- `outcome-delivery`: hand-overs are events of the store; the host's log
  says where each reached.
- `queue-home`: a carry takes no feed and no position.
- `submit-by-name`: a submission by name has no delivery in any store.

## Out of scope

- Carrying the deliveries that a branch's `deliveries.jsonl` holds into
  the store: sluice builds the design and no transition. A submission's
  record keeps its outcome, which `sluice status` and `sluice wait`
  still give.
- An outcome of a submission with the drive `local`, decided by another
  host's round on a branch whose records are on its remote: it is owed
  in that host's store, which nothing reads from here. A host that
  shares a branch with others reads their outcomes through a drive that
  an account's `host.toml` names, whose store syncs.
- The cloud's pin of version 4 and its permission `sluice.deliver`: a
  release of sluice that offers version 4 waits on boomdrive-cloud's pin
  of it (`the-cloud-leads-each-stores-schema`), as versions 2 and 3 did.
- flume's own deliveries and its read of sluice's outcomes: flume's
  change `flumes-deliveries-are-events-of-its-store`. flume reads
  `sluice inbox --json`, whose document only gains fields here.
- A table of deliveries in the store and weir's `prune`: sluice reads
  the delivery events from the store's log and keeps no table of them.

## Impact

- `schema/v4/`, the generated Rust in `crates/sluice-store`, and the
  store's read of its delivery events in order.
- `crates/sluice-core`: the round's outbox, `owed.rs`, the line's
  deliveries and their move to the finished records, the carry in
  `home.rs`; a seam of the deliveries of a drive's store in
  `crates/sluice-seams`, and its fake in `crates/sluice-fakes`.
- `crates/sluice`: `inbox`, `confirm`, `outcomes`, `wait`, `status` and
  the host's answers to them.
- `Cargo.toml`: every weir crate at weir's main `47487cc3`.
- Tests in `crates/sluice-conformance/tests/deliveries.rs`,
  `inbox.rs` and `crates/sluice/tests/outcomes.rs`.
