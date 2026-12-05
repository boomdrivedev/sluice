# Design

## Context

See proposal.md, Why. The claims this design rests on:

- `a-reader-keeps-its-own-position@d51065348f25`, the rule it builds.
- `a-log-line-never-changes-once-written@9b13cba4381b`: a branch's log is
  only appended to, and a reader reads it whole and in order. Each
  outcome is already one of its lines: `landed` and `found_landed`,
  `blamed`, `conflict`, `forge_refused`.
- `a-branchs-entries-from-every-host-are-in-one-order@515a97c6f410`: one
  order per branch, none across branches.
- `a-hand-over-confirms-nothing-by-itself@88aae81f24e9` and
  `the-round-pushes-an-outcome-at-most-once@a0cf3c266a25`, which stand.
- `a-starting-session-collects-its-owed-outcomes-first@2140815ad691`,
  which stands: a session still collects with `sluice inbox`.

Today, `crates/sluice-core/src/owed.rs` reads what each reader is owed
from `deliveries.jsonl` with weir's `owed`, and records each hand-over and
confirmation there through `weir-delivery`, beside a `handed` or
`confirmed` line of the log. The log therefore already holds every
hand-over and every confirmation since sluice took weir's form
(2026-11-08); the deliveries file holds the same facts again, as a list
kept for each reader.

Readers of outcomes today:

| Reader | Storage of its own | Reads by |
|---|---|---|
| An agent's session in a worktree | none | `sluice inbox`, `sluice confirm <key>` |
| The board plugin, in that session | none | `sluice inbox --new` |
| flume host, for each place | its store | `sluice inbox --json` in the place, `sluice confirm <key>` |
| A pull request | the forge keeps the post | the driver's post, confirmed on receipt |
| A wait or a waiting submit | none | its report, `--confirm` |

The other tool that does this is flume, whose deliveries become positions
in its own change, `flumes-deliveries-are-each-readers-own-position`, on
flume's `bolt/flumes-readers-keep-their-own-positions`. That change reads
sluice's outcomes through the read this one adds. Both tools used weir's
delivery form, and both leave it.

## Goals / Non-Goals

**Goals:**

- A reader with storage of its own reads sluice's outcomes after its own
  position, through sluice host, and sluice records nothing for it.
- sluice keeps no record, for any reader, of the outcomes it still owes;
  what is owed is read from the log.
- Every request, command and field a client uses today keeps its name
  and meaning.

**Non-Goals:**

- Changing flume's profile; flume's change does that.
- A form of position that weir gives every tool.
- Moving a branch's records into sluice's store.

## Decisions

### D1. An outcome's position is its line in its branch's log

A position is a branch, the branch's home (`here` or the remote's name)
and a line number of that home's log of the branch, counted from 1. An
outcome's position is the line that decides it.

- *A sequence of sluice's drive store.* The store's events have no
  conflict and no refusal (`each-event-of-sluices-store-is-one-kind-of-line-of-a-branchs-log@fea4cc0ec8c3`),
  and a branch's records are not yet the store's events. Rejected for
  now; the proposal's Out of scope names when it changes.
- *A number written on each outcome line.* Lines already written carry
  none, and the line's own place in the log already orders it. Rejected.

### D2. A reader's position is one line for each branch

A reader across a repository holds one line for each branch, as a
consumer holds one offset for each partition. Each branch's log is its
own order; no order spans branches, so one number for the repository
would have to be made up. `position` in a document is a list of
`{branch, home, line}`.

### D3. A new command, `sluice outcomes`, reads every outcome after a position

`sluice outcomes --after <position> --json` gives every outcome of every
branch of the repository after the position, each its submission's
record with `key`, `reader` where it has one, `notice` and `position`,
and the position at the end of what it read. It filters by no reader:
flume host routes each outcome to its place, and a submission by name is
given too, since flume follows a base place's branch that way. It holds
no branch's lock and writes nothing, like a status. The reader keeps
`position` as it was given, and gives it back as the JSON text of
`--after`.

- *`sluice inbox --after`.* The inbox is a worktree's readers' and
  records hand-overs; this read is every reader's and records nothing.
  One name for two reads would hide the difference. Rejected.
- *A position written as `main:40`.* A list of branches with their homes
  reads the same in a document and on a command line, and needs no rule
  for branch names. Rejected.

A branch the position does not name is read from its first line. A
reader that wants to start now reads once and keeps only the position.

### D4. sluice keeps a position for a reader with no storage, as its confirmations

For a worktree's branch and a request's `pull/<n>`, the position on a
branch is the furthest outcome that a `confirmed` line of that branch's
log names for the reader. No file is added: the log already holds every
confirmation, and a confirm keeps writing one `confirmed` line.

- *A `positions.json` in the branch's live state.* It would say again
  what the log says, and need a move of data at the switch. Rejected.
- *Keeping weir's deliveries.* They are the list the rule forbids.
  Rejected.

A confirmation moves the position to the outcome its key names, so it
also passes each earlier outcome of that reader on that branch, as a
consumer's commit covers every offset before it. On one branch a
worktree's outcomes come in the order it submitted, and a new submit
withdraws and confirms an earlier blame or conflict, so only an earlier
landing left unconfirmed is newly covered.

### D5. A key still names what a confirm moves to

`sluice confirm <key>` stays: a key names an outcome, and the outcome's
line is the position. flume's profile, the board and the session note
keep confirming by key. `--as operator`, a resubmission, `--confirm` and
a request's post each write the `confirmed` line they write today.

- *`sluice confirm <position>`.* Every client would change. Rejected.

### D6. Hand-overs stay lines of the log

`handed` lines stay. `sluice inbox --new`, a delivery's `handed`, and
the round's rule that it pushes no outcome already handed over read
them. They are the writer's own history of what it did, not a list of
what a reader owes; nothing is removed from them when a reader moves on.

### D7. A delivery is read, not kept

Every field of a `delivery` is read from the log and the positions:

| Field | Read from |
|---|---|
| `key` | the submission's number and outcome |
| `reader` | the submission's `from.worktree`, or `pull/<n>` |
| `state` | `done` where the reader's position passed it; else `expired` past `expires_at`; else `owed` |
| `recorded_at` | the time of the outcome's line |
| `expires_at` | `recorded_at` plus the reading host's `[deliveries] expire_after` |
| `handed` | the `handed` lines naming its key |
| `confirmed` | the time of the `confirmed` line that moved the position past it, or `null` |
| `known` | whether any branch's log holds a `confirmed` line for the reader |

A finished submission's delivery is given whole. The span is the reading
host's, since nothing records the deciding host's span; the default is
the same.

### D8. A carry takes the carried outcomes and their confirmations

A move to another home writes, in the new home's log, the line deciding
each carried submission's outcome and each `confirmed` line naming it,
so positions read on the new home hand over what was owed and nothing
that was confirmed. A position naming a home the branch has left reads
the current home from its first line.

### D9. sluice leaves weir's delivery form

`weir-delivery` goes, with `weir-pack` where only the delivery cases use
it, the conformance of deliveries in `crates/sluice-conformance`, and
every read and write of `deliveries.jsonl`, the carry's included. A
`deliveries.jsonl` left by an earlier release is read by nothing.

### D10. Claims

The change departs from three claims, whose new versions it proposes:

- `an-outcome-is-owed-to-the-entrys-work-until-its-reader-confirms@7aafe19c8a43`:
  an outcome is no weir delivery; it is the line that decides it, owed
  until its reader's position passes it.
- the term `owed@d0879cde3698`: a submission's outcome while it lies
  after its reader's position.
- `an-expired-outcome-stays-shown-until-its-reader-confirms@536e6d77b895`:
  its body reads expiry through weir's `owed`; sluice reads it from the
  line's time and the reading host's span.

D1, D3 and D4 are proposed as decisions.

## Risks / Trade-offs

- [A session confirms a later outcome before it acts on an earlier one
  of the same branch, and the earlier is passed] → The inbox prints
  outcomes in branch and line order, and the docs and the skill say that
  a confirmation covers the earlier outcomes of its branch.
- [An outcome decided before 2026-11-08 has no `confirmed` line, so its
  reader is owed it again] → The migration's by-hand step below.
- [Each inbox reads every branch's log whole to find positions] → It
  reads them whole today; the host keeps its readings, and tables kept
  at a position come with the store.
- [A reader with storage whose position names a home its branch left may
  take a carried outcome again] → A carry is an operator's rare move; the
  outcome comes again under its key.
- [flume's profile, which reads `delivery.key` and `delivery.state`,
  sees a delivery read rather than kept] → The fields keep their names
  and meanings (D7).

## Migration Plan

1. Land on `bolt/sluices-readers-keep-their-own-positions` and release
   as every change does. No data moves: positions come from the
   `confirmed` lines every confirmation since 2026-11-08 wrote.
2. After the release is on deneb, an agent of ops runs `sluice status
   <branch>` on each branch with an `OWED` section, and confirms with
   `sluice confirm <key> --as operator` each outcome owed to a worktree
   that no longer exists.
3. `deliveries.jsonl` files are left; an operator may remove them.
4. Rollback: install the earlier release. It reads `deliveries.jsonl`,
   which this release stopped writing, so an outcome decided in between
   has no delivery there; its session reads it with `sluice wait <id>`.
