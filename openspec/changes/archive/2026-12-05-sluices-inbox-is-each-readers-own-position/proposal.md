# Proposal

## Why

`a-reader-keeps-its-own-position@d51065348f25` binds the whole system: a
reader of another store asks for the events after its saved position and
saves its new position in the same transaction as its act on them; the
writer keeps no list of what each reader still owes; a reader with no
storage of its own confirms what it took, and the writer moves that
reader's position. Its own words name sluice's inbox as one of the
inboxes that become positions.

flume's and sluice's inboxes share one delivery form and one crate in
weir
(`flumes-and-sluices-inboxes-share-one-delivery-form-and-one-crate-in-weir@c0504f1551bb`,
proposed). weir's form moves to positions in weir's change
`weirs-deliveries-are-owed-past-each-readers-position`
(`a-delivery-is-owed-to-a-reader-while-it-lies-past-the-readers-position@3e1f6cbd223e`,
proposed): one numbered feed per deliverer; a reader is owed each
delivery naming it past its position; a reader with storage keeps its
own position; a reader with no storage confirms the last delivery it
took, by key, and the deliverer holds its position; positions move
forward only; a hand-over moves nothing.

sluice takes weir's form at a revision before that change. Each
confirmation marks one key, so sluice keeps, for each reader, the
deliveries it still owes. flume host keeps a store of its own, but no
read gives it sluice's deliveries past a position. It collects each
place with `sluice inbox` in the place and confirms each key, so sluice
keeps flume's progress for it.

## What Changes

- sluice takes weir's delivery form at the revision of weir's main that
  lands `weirs-deliveries-are-owed-past-each-readers-position`. Every weir
  crate moves to that revision together.
- Each branch's deliveries are one feed. A delivery takes the next number
  in its branch's feed when the round records it.
- A new read, `sluice outcomes --after <position> --json`, answered by
  `sluice host`, gives every delivery of every branch past a position,
  each with its submission's record, and the position at the end of what
  it read. It records nothing, and sluice holds no position for its
  reader. A reader with storage of its own, such as flume host, saves the
  position with what it does with the deliveries.
- For a reader with no storage of its own, a worktree's branch or a pull
  request's `pull/<n>`, sluice holds a position on each branch.
  `sluice confirm <key>` moves it forward to the number of the delivery
  its key names, so it also passes each earlier delivery of that reader
  on that branch. A key at or before the position adds nothing and says
  where the position is. `--confirm`, a request's post, a resubmission
  and `--as operator` move it the same way.
- `sluice inbox` hands over each delivery past the positions of the
  readers its worktree reads as. A `delivery` in every document gains
  `number`, and is `done` once its reader's position reaches it.
- A delivery moves to the branch's finished records with its submission,
  where a read past a position and the inbox still find it. It no longer
  waits in the live records for its reader to confirm it.
- A queue carried to another home carries the branch's whole feed under
  its numbers, the positions sluice holds and the feed's next number.

`sluice inbox`, `--new`, `--confirm`, `sluice confirm <key>`, a wait's
hand-over and every field of the documents keep their names and meanings.
One meaning widens: a confirmation moves a position, so it covers the
reader's earlier deliveries on its branch.

## Capabilities

### New Capabilities

- `outcome-positions`: each branch's feed of deliveries and their
  numbers, the position sluice holds for a reader with no storage of its
  own, and the read past a position, `sluice outcomes`.

### Modified Capabilities

- `outcome-deliveries`: a delivery takes the next number in its branch's
  feed; it moves to the finished records with its submission; a
  resubmission moves its reader's position.
- `outcome-confirm`: `sluice confirm` moves its reader's position forward
  to the delivery its key names; a key at or before the position adds
  nothing and says where the position is; the operator's confirm does
  the same.
- `inbox`: the inbox hands over what lies past its readers' positions,
  and `--confirm` moves each to the last delivery it took.
- `owed-outcomes`: what a branch shows owed lies past its readers'
  positions; each `delivery` gives its `number`, and a finished one is
  given whole.
- `outcome-delivery`: no outcome past a reader's position is pushed
  again, and a confirmation on receipt moves the reader's position.
- `queue-home`: a carry takes the branch's feed, its positions and its
  next number.
- `resident-reads`: `sluice host` answers `sluice outcomes`.

## Impact

- `Cargo.toml`: every weir crate at the revision of weir's main that
  lands `weirs-deliveries-are-owed-past-each-readers-position`.
- `crates/sluice-core/src/owed.rs`, `line.rs`, `records.rs`, `home.rs`,
  `ops.rs`: deliveries numbered in each branch's feed, positions held
  through weir's calls, deliveries moved with their submissions, the
  carry of the feed.
- `crates/sluice/src/cli` and `crates/sluice/src/host_process`: the
  `outcomes` command and the host's `outcomes` ask.
- `crates/sluice-conformance`: deliveries read through weir's form at
  its new revision.
- `crates/sluice/tests/outcomes.rs`: the scenarios of the changed
  requirements.
- `site/src/content/docs/reference/commands.md`, `reference/state.md`,
  `guides/claude-code.md` and `plugins/sluice/skills/using-sluice/SKILL.md`.
- Boom: new versions of the claims this change departs from, and the
  decisions it makes, proposed as claims.

## Out of scope

- weir's form itself, its records and its calls: weir's change
  `weirs-deliveries-are-owed-past-each-readers-position`. This change's
  code waits until that change lands on weir's main.
- flume host reading sluice's deliveries past its own position, and
  flume's own deliveries as positions: flume's change
  `flumes-deliveries-are-each-readers-own-position`, on flume's
  `bolt/flumes-readers-keep-their-own-positions`. Until it lands, flume's
  profile keeps collecting each place with `sluice inbox` and
  `sluice confirm <key>`, which this change keeps working.
- A branch's records as events in sluice's store
  (`a-branchs-records-are-events-in-sluices-store@bd11b38b9043`): the
  feed is kept with the branch's records as they are kept today. Moving
  it into the store waits on the change that moves the records.
- The board plugin's collect and the round's notice keep their ways:
  `sluice inbox --new` and the outbox hand over what they hand over today.
