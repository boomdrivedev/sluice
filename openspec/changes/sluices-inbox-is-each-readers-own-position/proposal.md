# Proposal

## Why

`a-reader-keeps-its-own-position@d51065348f25` binds the whole system: a
reader of another store asks for the events after its saved position and
saves its new position in the same transaction as its act on them; the
writer keeps no list of what each reader still owes; a reader with no
storage of its own confirms what it took, and the writer moves that
reader's position. Its own words name sluice's inbox as one of the
inboxes that become positions.

sluice breaks it today. Each decided outcome is a weir delivery in the
branch's `deliveries.jsonl`, owed to one reader and holding every
hand-over and confirmation of it
(`an-outcome-is-owed-to-the-entrys-work-until-its-reader-confirms@7aafe19c8a43`):
a list, kept by the writer, of what each reader still owes. flume host,
which keeps a store of its own, has no read that gives it the outcomes
after a position. It collects each place's outcomes with `sluice inbox`
in the place and confirms each by its key, so sluice keeps flume's
progress for it.

## What Changes

- An outcome is the line of its branch's log that decides it: `landed`,
  `found_landed`, `blamed`, `conflict` or `forge_refused`. Its position is
  its branch, the branch's home and the number of that line in the
  home's log. The log already holds every outcome, and no line of it
  changes once written (`a-log-line-never-changes-once-written@9b13cba4381b`).
- A new read, `sluice outcomes --after <position> --json`, answered by
  `sluice host`, gives every outcome of every branch of the repository
  after a position, and the position at the end of what it read. It
  writes nothing. A reader with storage of its own, such as flume host,
  saves that position with what it does with the outcomes.
- For a reader with no storage of its own, a worktree's branch or a pull
  request's `pull/<n>`, sluice keeps its position on each branch: the
  furthest outcome a `confirmed` line of the branch's log names for that
  reader. `sluice confirm <key>` moves the reader's position to the
  outcome its key names. Confirming an outcome therefore also confirms
  each earlier outcome of that reader on that branch.
- `sluice inbox` hands over each outcome after the positions of the
  readers its worktree reads as. Each `--json` element gains `position`.
- sluice records no weir delivery and keeps no `deliveries.jsonl`. Every
  field of an outcome's `delivery` that `sluice inbox`, `sluice wait`,
  `sluice status` and `sluice submit` give is read from the log and the
  positions: its state, its expiry, its hand-overs and its confirmation.
  No field leaves a document. A delivery let go of is no longer cut to
  its `key` and `state`: it is given whole, `done`.
- An outcome expires after the span of the host that reads it,
  `[deliveries] expire_after` as before, counted from its line's time.
- A queue carried to another home carries no deliveries. The new home's
  log takes the line deciding each carried submission's outcome and each
  `confirmed` line naming it, and positions on the branch name the home.
- sluice no longer depends on `weir-delivery`, nor runs `weir-pack`'s
  delivery cases.

Nothing a client reads goes away. `sluice inbox`, `sluice inbox --new`,
`sluice inbox --confirm`, `sluice confirm <key>`, a wait's hand-over and
the documents' fields keep their names and meanings. One meaning widens:
a confirmation moves a position, so it covers the reader's earlier
outcomes on its branch.

## Capabilities

### New Capabilities

- `outcome-positions`: what an outcome's position is, the position sluice
  keeps for a reader with no storage of its own, and the read of every
  outcome after a position, `sluice outcomes`.

### Modified Capabilities

- `outcome-deliveries`: a decided outcome is its line of the branch's
  log, not a weir delivery; no `deliveries.jsonl`, no weir pack, the span
  of the reading host, a resubmission that moves its reader's position.
- `outcome-confirm`: `sluice confirm` moves its reader's position to the
  outcome its key names; a key the position has passed writes nothing.
- `inbox`: the inbox hands over what lies after its readers' positions,
  records each hand-over as a `handed` line of the log, and gives each
  element its `position`.
- `owed-outcomes`: what a branch shows owed, and each `delivery`, are read
  from the log and the positions; a delivery is never cut short.
- `outcome-delivery`: a hand-over is a `handed` line of the log, and a
  confirmation on receipt moves the reader's position.
- `queue-home`: a carry writes each carried outcome and its
  confirmations in the new home's log, in place of the owed deliveries.
- `resident-reads`: `sluice host` answers `sluice outcomes`, and records
  nothing for it.

## Impact

- `crates/sluice-core/src/owed.rs`: what is owed is read from the
  branches' logs and positions, with no weir call.
- `crates/sluice-core/src/records.rs`, `line.rs`, `home.rs`, `ops.rs`:
  `deliveries.jsonl`, its reads and writes and the carry of deliveries go;
  the position of an outcome and of a reader are read from the log.
- `crates/sluice/src/cli` and `crates/sluice/src/host_process`: the
  `outcomes` command and the host's `outcomes` ask.
- `crates/sluice-conformance`: the weir pack's delivery conformance goes.
- `Cargo.toml`, `crates/sluice-core/Cargo.toml`,
  `crates/sluice-conformance/Cargo.toml`: `weir-delivery` and `weir-pack`
  go where only deliveries use them.
- `crates/sluice/tests/outcomes.rs`, `crates/sluice/tests/cli.rs`: the
  scenarios of the changed requirements.
- `site/src/content/docs/reference/commands.md`,
  `site/src/content/docs/guides/claude-code.md` and
  `plugins/sluice/skills/using-sluice/SKILL.md`: `sluice outcomes`, and a
  confirmation that covers the earlier outcomes of its branch.
- Boom: new versions of the claims this change departs from, and the
  decisions it makes, proposed as claims.

## Out of scope

- flume host reading sluice's outcomes by position, and flume's own
  deliveries becoming positions: flume's change
  `flumes-deliveries-are-each-readers-own-position`, on flume's
  `bolt/flumes-readers-keep-their-own-positions`. Until it lands, flume's
  profile keeps collecting each place with `sluice inbox` and
  `sluice confirm <key>`, which this change keeps working.
- weir's delivery form keeps, for each reader, the items it still owes.
  sluice stops using it here; whether weir gives the family one form of a
  position, which sluice and flume would both call, is a weir change that
  waits on the planner's word.
- A branch's records as events in sluice's store
  (`a-branchs-records-are-events-in-sluices-store@bd11b38b9043`): a
  position here numbers the lines of the branch's log as the records keep
  it today. When the records move into the store, a position numbers the
  store's order instead; that waits on the change that moves them.
- The board plugin's collect and the round's notice keep their ways:
  `sluice inbox --new` and the outbox are unchanged in what they hand
  over.
