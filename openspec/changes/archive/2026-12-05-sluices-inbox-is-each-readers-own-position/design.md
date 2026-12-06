# Design

## Context

See proposal.md, Why. The claims this design rests on:

- `a-reader-keeps-its-own-position@d51065348f25`, accepted: the rule it
  builds.
- `flumes-and-sluices-inboxes-share-one-delivery-form-and-one-crate-in-weir`:
  the user's choice of one shared inbox, accepted at `4a7559e71597`; its
  new version `c0504f1551bb`, proposed, moves the form's rules to
  positions.
- `a-delivery-is-owed-to-a-reader-while-it-lies-past-the-readers-position@3e1f6cbd223e`,
  proposed, superseding `a-delivery-is-owed-until-its-reader-confirms-it`:
  one numbered feed per deliverer; a reader is owed each delivery naming
  it past its position; a reader with storage keeps its own; a reader
  with no storage confirms the last delivery it took, by key, and the
  deliverer holds its position; forward only; a hand-over moves nothing.
- `a-deliverys-expiry-is-fixed-when-recorded-and-an-expired-one-stays-shown`,
  `an-answer-of-what-is-owed-says-whether-the-readers-name-is-known` and
  `the-delivery-calls-are-functions-over-records-and-times`, which stand.
- `a-branchs-entries-from-every-host-are-in-one-order@515a97c6f410`: one
  order per branch, none across branches.

weir's change `weirs-deliveries-are-owed-past-each-readers-position`
builds the form in `weir-delivery` and `weir-pack`. Its record formats
and calls are weir's; this design names what sluice asks of them, not
how weir spells them.

Today `crates/sluice-core/src/owed.rs` reads what each reader is owed
from `deliveries.jsonl` with weir's `owed`, and records each hand-over and
confirmation there through `weir-delivery`, at weir `fb6e9003`. Readers:

| Reader | Storage of its own | Reads by |
|---|---|---|
| An agent's session in a worktree | none | `sluice inbox`, `sluice confirm <key>` |
| The board plugin, in that session | none | `sluice inbox --new` |
| flume host, for each place | its store | `sluice inbox --json` in the place, `sluice confirm <key>` |
| A pull request | none; the forge keeps the post | the driver's post, confirmed on receipt |
| A wait or a waiting submit | none | its report, `--confirm` |

flume's change `flumes-deliveries-are-each-readers-own-position` moves
flume host to a reader with storage, through the read this change adds.

## Goals / Non-Goals

**Goals:**

- sluice's deliveries take weir's form at the revision that moves it to
  positions, with no form of sluice's own.
- A reader with storage reads sluice's deliveries past its own position
  through sluice host, and sluice holds nothing for it.
- Every request, command and field a client uses today keeps its name
  and meaning.

**Non-Goals:**

- weir's records, calls and pack: weir's change.
- flume's profile: flume's change.
- Moving the feed into sluice's store.

## Decisions

### D1. sluice takes weir's form at weir's new revision

Every weir crate moves together, as `Cargo.toml` keeps them, to the
revision of weir's main that lands
`weirs-deliveries-are-owed-past-each-readers-position`. sluice records,
numbers, hands over and confirms through `weir-delivery`'s calls, and
stores the records they return; it decides no rule of the form. The
branch's store keeps passing `weir-pack`'s delivery cases at that
revision.

- *A position of sluice's own, a line of the branch's log.* Two forms of
  one thing in the family, against the user's choice of one shared
  inbox. Rejected by the design agent's ruling.

### D2. Each branch's deliveries are one feed

The deliverer whose feed weir numbers is the branch's queue. Its
deliveries are recorded under the branch's lock, its records may live on
another home or host than another branch's, and its entries are in one
order with no order across branches. A number is the next in the
branch's feed and never taken again.

- *One feed for the repository.* It needs a counter that every branch's
  write takes under one lock, which sluice does not have and which would
  join the branches' writes. Rejected.

### D3. `sluice outcomes` reads every delivery past a position

`sluice outcomes --after <position> --json`, answered by sluice host's
`outcomes` ask, gives every delivery of every branch past the position,
in branch then number order, each its submission's record with its
`notice` and `delivery`, and `position`, a list of `{branch, number}` at
the end of what it read. It filters by no reader: flume host routes each
to its place. It holds no branch's lock, records no hand-over and holds
no position: the reader saves `position` with its act and gives it back
whole as the JSON text of `--after`. A branch the position does not name
is read from its first delivery; a reader that wants to start now reads
once and keeps only the position.

- *`sluice inbox --after`.* The inbox is a worktree's readers' and
  records hand-overs; this read is every reader's and records nothing.
  Rejected.

### D4. sluice holds the positions of readers with no storage

A worktree's branch and a request's `pull/<n>` have no storage of their
own, so sluice holds one position for each on each branch, kept with
the branch's deliveries as weir's records spell it. Each way that
confirms names the last delivery the reader took, by its key, and moves
the position forward to that delivery's number: `sluice confirm`,
`--as operator`, `sluice inbox --confirm`, a wait's `--confirm`, `wt
submit` removing a landed worktree, a resubmission, and a request's
post. A confirmation at or before the position adds nothing and says
where it is. A confirmation passes the reader's earlier deliveries on
its branch. On one branch a worktree's deliveries come in the order it
submitted, and a new submit confirms an earlier blame or conflict, so
only an earlier landing left unconfirmed is newly covered.

### D5. A delivery moves to the finished records with its submission

A delivery is done only for a reader whose position sluice holds. A
reader with storage, as flume host will be, never confirms in sluice, so
its deliveries would never be done and would stay in the live records
for good. A delivery therefore leaves the live state in the write that
moves its submission to the finished records, whatever its reader's
position, and is kept there in number order, where the inbox, `sluice
outcomes` and a status read it. A blamed or conflicting submission stays
live, and its delivery with it.

- *A delivery leaves once done, as today.* Grows the live records
  without end once a reader keeps its own position. Rejected.
- *A delivery leaves once expired.* An expiry moves nothing under weir's
  form, and an expired delivery stays shown. Rejected.

### D6. A carry takes the feed whole

A move to another home writes there every delivery of the branch's feed,
live or finished, under its number, the positions sluice holds and the
feed's next number. Numbers survive the move, so a reader's own saved
position means the same on the new home.

### D7. What stays

Hand-overs stay weir's records and move nothing. `sluice inbox --new`
hands over only deliveries past the position that no way handed over.
An expiry is fixed when the delivery is recorded, by the recording
host's span, and an expired delivery stays shown. A reader's name is
known once it confirmed under it. Every document's `delivery` keeps its
fields and gains `number`; a finished one is given whole.

### D8. Claims

The change departs from three accepted claims, whose new versions it
proposes:

- `an-outcome-is-owed-to-the-entrys-work-until-its-reader-confirms@7aafe19c8a43`:
  owed until the entry's work confirms the key becomes owed while it lies
  past its reader's position, in its branch's feed.
- the term `owed@d0879cde3698`: a submission's outcome, a weir delivery,
  while it lies past its reader's position.
- `an-expired-outcome-stays-shown-until-its-reader-confirms@536e6d77b895`:
  its body says sluice removes a delivery only once each reader confirmed
  it; a delivery moves to the finished records with its submission (D5).

D2, D3 and D5 are proposed as decisions.

## Risks / Trade-offs

- [The weir claims this design takes are proposed, not accepted] → The
  code stage is held until weir's change lands on weir's main; a ruling
  that changes them comes back to this change before it is built.
- [weir's calls and records differ from what the tasks name] → Each
  task names behaviour; the task that bumps weir adapts sluice to the
  calls weir's change lands.
- [A session confirms a later delivery before it acts on an earlier one
  of the same branch] → The inbox gives deliveries in branch and number
  order, and the docs and the skill say a confirmation covers the earlier
  deliveries of its branch.
- [A read past a position reads the finished deliveries too] → They are
  kept in number order, so a read reads only those past the position.

## Migration Plan

1. weir's change lands on weir's main. This change's code stage starts
   then, with the weir bump as its first code task.
2. Deliveries and confirmations written under the earlier form are read
   as weir's change reads records written before it: numbered in their
   file's order, and each reader's position at the last delivery it
   confirmed. Where weir's change leaves that to the tool, an agent of
   ops writes it by hand on each host at the deploy; no code of this
   change carries it.
3. Release and deploy as every change does. flume's profile keeps
   collecting each place with `sluice inbox` and `sluice confirm <key>`
   until flume's change moves it to `sluice outcomes`.
4. Rollback: install the earlier release with weir's earlier revision.
   It reads the earlier form's records; deliveries recorded under this
   release are read as weir's earlier crate reads them, or an agent of
   ops restores the deliveries file from before the deploy.
