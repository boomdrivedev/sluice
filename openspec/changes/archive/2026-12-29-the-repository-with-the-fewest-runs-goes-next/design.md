# Design

## Context

See proposal.md for why. The rules, by version:

- the order: `a-freed-part-goes-to-the-repository-with-the-fewest-runs-under-test@8aa62d48b80f`
- the turns: `a-candidates-run-starts-first-and-takes-turns-with-sessions-runs@42f2dbfed30a`
- the take and the submission: `a-branchs-submission-to-its-base-and-a-take-into-it-never-run-at-once@f166d61f3617`

How the host gives out room today, in `crates/sluice/src/host_process/room.rs`:

- `Room::ask` answers one ask at a time under one mutex. The asker is
  `Asker::Queue` (a combination's round), `Asker::Session` (a session or a
  preview) or `Asker::Asked` (a check asked for at a landed revision).
- `Room::line` orders the repositories whose combination waits: the
  fewest runs under test, then the longest wait. `Room::ahead_of` puts the
  branches of one repository in the order of their waits. `Room::turn`
  gives contested room to the combinations and the sessions in turns.
  `session_waits` is the line where worktrees take turns.
- `Room::owed_of` gives each run in the order its cost, and all that is
  left to the first that does not fit. So no run passes the one that is
  first.
- A combination's round asks through the seam, `Tests::hold(RunKind::Queue,
  branch, cost)`, from `choose_starts`, `perform_starts` and the claims of
  a host that does not lead, all in `crates/sluice-core/src/step.rs`. The
  ask says nothing of what the combination holds, so the room cannot tell
  a take from other work.

What `sluice status` says today of who waits: the host's line with
`waiting: 2 combinations, 3 agents`, and then one `waiting <n>:` line for
each session's or preview's run. It names no combination that waits.

The take and the submission today, in `crates/sluice-core/src/takes.rs`:
`takes_wait` holds each take while the branch's own submission is in the
base's queue, and `takes_open` refuses that submission while any take is
open, queued ones too. The rule now refuses only while one is under test.

## Goals / Non-Goals

**Goals:**

- One order, in one function of the room, that each ask and each wake
  reads.
- What decides that a take goes last comes from the branch's records, so a
  host process that starts again decides the same
  (`the-host-process-keeps-nothing-the-records-do-not-hold`).
- A person sees from `sluice status` alone why a combination waits.

**Non-Goals:**

- A new event, record or setting. The hour is a constant, as the rule
  gives it.
- A change of how a round forms or lands a take.

## Decisions

### D1. The core says that a run goes last, and the room says when it starts

The core knows what a combination holds and the room knows who waits. A
combination goes last where both hold:

- each submission in it is a take that sluice made: `takes` is the base
  that the branch follows, and `from.agent` is `sluice`, which sluice
  writes and a caller's take never carries, since that one names the
  caller's harness or the branch;
- each submission of the branch that is not out of the queue is such a
  take. Any other one means that somebody waits, whatever its state.

`takes.rs` gains `made_by_sluice(s, base)` and `Sluice::goes_last(line,
rules, submissions) -> Result<Option<GoesLast>>`, where `GoesLast` is `{
base, since }`. Each site that asks room for a combination's run calls it.

A take that a caller asked for takes its ordinary turn. An ask that sluice
answers with its own open take leaves that take as it is, so it keeps its
place.

- Not taken: a flag on the submission. A submission that joins the branch
  later changes the answer, and a new field is a change of the store's
  schema.

### D2. A second call of the seam carries it

`Tests` gains `hold_take(branch, goes_last, cost) -> Result<Option<Part>>`,
beside `hold`. Its part is of the kind `RunKind::Queue`, so the count, the
reserve and the registry see a combination's run. In the room it is a new
asker, `Asker::Take { repository, base, since, due }`. `Shared` works out
`due`, the moment on the room's clock at which the hour is over, from
`since` and the wall clock.

- Not taken: a fourth `RunKind`. The kind is what a run is counted as, and
  a take counts as a combination.
- Not taken: a new parameter of `hold`. Some sixty callers would each say
  that their run is no take.

### D3. The hour counts from the first landing that the branch lacks

The rule: from the first landing on the base after the last take of that
branch that ran. `Sluice::goes_last` reads it from two logs that the host
holds, and asks no remote:

1. In the branch's log, newest first, the last combination with a
   `running` line that holds a take of the base, other than the takes of
   the combination that asks. That take's head is the landing that it took
   in, whether it landed, failed or conflicted.
2. In the base's log, newest first, the oldest landing above that head.
   Its time is `since`.

Where no take of the branch ran, `since` is the time of the landing that
the branch's first take in the log carries. Where the log that the host
reads starts later than the landing sought, `since` is the oldest landing
that it holds, so the hour can end late and never early. Where neither
gives a time, `since` is the take's own `submitted`.

The combination's own takes are left out in step 1 because a run that
ended with no outcome runs again: it would otherwise look for a landing
after its own.

- Not taken: the wait's own start in the room. A newer landing replaces
  the waiting take, and a restart of the host process forgets the wait, so
  a busy base would start the hour again for ever.
- Not taken: the `submitted` of the first waiting take alone. The lead of
  the branch may make it long after the landing.

### D4. The room's order

For a part that frees, at one moment:

1. The take past its hour whose `since` is oldest, where `second` is set.
2. The combinations that do not go last, and the sessions' line, by the
   turn, as today. Among the combinations, the share and then the wait.
3. The takes that go last, once nothing of 2 waits that could take the
   part: those past their hour first, the oldest `since` first, and then
   the others by the share and the wait.

`second: bool` is new beside `turn`. It is set as a run of 2 is held while
a take past its hour waits, and cleared as a take past its hour is held.
So the first contested part after the hour goes to the other run, the next
one to the take, and never two in a row to takes while another run waits.
A take's hold leaves `turn` as it was, "whoever has the next turn".

In `Room::ask`:

- A combination and a session leave free what the first take past its hour
  is owed, while `second` is set. A session so refused says
  `waiting: a combination's run starts first`.
- A take leaves free what each waiting combination of 2 is owed, one for
  each branch and not only one for each repository, and what the sessions'
  line is owed of the room beyond the reserve. So a take can start in the
  reserve while only sessions wait.
- Each of these goes through `owed_of`, so a take never starts in room
  that a larger run before it waits for.
- A combination whose repository's pass has run for five minutes is owed
  nothing here either.

`QueueWait` gains `asked_at`, the wall time of the wait's start, and
`last: Option<Last { base, since, due }>`. Each ask writes `last` anew, so
a submission that joins the branch gives the wait its ordinary turn at the
next ask, and the wait keeps its moment.

A check asked for at a landed revision still leaves room to every
combination that waits, takes among them, and moves neither turn.

`second` is memory of the room, as `turn` is. After a restart it starts
unset, which costs a take one part.

- Not taken: an order by a number for each class. The hour and the turn
  change places from part to part, so a sort alone cannot say it.

### D5. Who is told that room frees

`Room::owed` and `Room::startable` read the order of D4, so a freed part
wakes the repository of a take only where a take is next. The end of a
session's wait, by its start or by its command's end, can now let a take
start. So `Shared` tells the repository that `startable` names there too,
where a take waits. The hour's end alone frees nothing and wakes nobody:
the next part that frees is judged with the hour over.

### D6. A pool starts nothing for a take that goes last

In `launch_on_pools`, a run whose combination goes last is passed by as
soon as a live host can take it, which the loop knows as `could`, before
any pool is chosen and however long it waits. It holds after the hour too.
Where no live host can take the run, a pool takes it as today, since it
would never run otherwise.

### D7. A submission is refused only while a take is under test

`takes_open` becomes `takes_under_test`. A take is under test where its
state is `passed`, `landing` or `refused`, or a run of the combination
that holds it is claimed or running, or started and is over. A take that
is queued, formed, or open for want of room is not, whatever its state
word is: on a branch with signers a combination opens before any host has
room, and reads `testing`. Nor is one whose claimed run found no room, and
so ended with nothing started.

A claimed run holds its room, or its pool's job, and starts in the same
act. So it does not only wait for room, and it refuses.

The round of the branch already does the rest: with the submission in the
base's queue it forms no take, drops a combination that holds one, and
withdraws the take once the base landed the submission. A take whose run
starts between the check and the submission's write goes back to waiting
at that next round, as it does for a pull request.

The refusal's words stay, with `testing` where they said `queued`:
`refused: bolt/x takes main in as #5, testing: a submission of bolt/x to main is taken once #5 is decided`.

- Not taken: the word of the state alone, for the reason above.

### D8. The status says why each combination waits

`RoomView` gains `combinations`, empty from an older host process. Each
entry, in the order of D4:

| field | |
|---|---|
| `repository`, `branch` | whose run waits |
| `asked_at` | when it came to wait |
| `under_test` | its repository's runs under test |
| `why` | `turn`, `goes_last`, `second_part` or `long_pass` |
| `takes`, `hour_ends_at` | the base, and when each second part becomes its own; for a take that goes last |

The times are stored and never worked out from the clock at the read, so
the overview's document changes only as the room does. `sluice status`
prints a line for each, after the host's line and before the sessions':

```console
host: 8 of 8 cores held, memory not declared · 2 queue · waiting: 2 combinations, 1 agent
combination 1: main of /home/me/shop/.git · since 2026-12-29T14:02:10Z · 1 run of its repository under test
combination 2: bolt/x of /home/me/shop/.git · since 2026-12-29T13:40:00Z · takes main in and nobody waits for it: it goes last until 2026-12-29T14:40:00Z
waiting 1: /home/me/wt/unit-b → main
```

Past the hour the third line ends `takes main in: each second part goes to
it`. For a long pass it ends `its repository's pass has run for 5 minutes:
no room is kept for it`.

### D9. The measure: a recorded day through both orders

`day.jsonl` in this change holds 221 runs of one day, 2026-12-26: the macOS
runs that six repositories' own logs recorded. Each line has the moment the
run was ready, how long it took, its repository and branch under neutral
names, and whether it held only takes that nobody waited for. The moment is
the later of its newest submission and its opening, as the log gives them.
Task 6.1 moves the file to `crates/sluice/src/host_process/room/`.

The test feeds it to two rooms by a clock that the test moves, with no
process and no real time. One room asks for each take as an ordinary
combination, which is today's order. The other asks as D2 has it. The room
itself has no mode for the test (`a-tool-has-no-mode-that-only-its-tests-use`).
Each run takes one even share. The logs give no cost and no session's
wait, so the day holds none.

It prints, for each order and for `main`, other submissions and takes: the
count, the mean, the median, the ninetieth percentile, the longest wait
and how many waited over a minute. A simulation outside the tree, written
to see whether the measure says anything, gave the figures below with two
runs at once. They are the simulation's; the test prints its own:

| | order | mean | 9 of 10 under | longest | over a minute |
|---|---|---|---|---|---|
| `main` (57) | today | 48 s | 114 s | 888 s | 7 |
| | new | 16 s | 50 s | 186 s | 5 |
| other submissions (55) | today | 27 s | 0 s | 767 s | 3 |
| | new | 3 s | 0 s | 82 s | 1 |
| takes (109) | today | 345 s | 857 s | 1348 s | 73 |
| | new | 373 s | 903 s | 1308 s | 73 |

The test holds what the rules promise and not these numbers: `main`'s mean
and longest wait are no longer than today's, each run starts, and no two
parts in a row go to takes past their hour while another run waits. It
runs the day with one run at once and with two, since at one the takes
pass their hour.

## Risks / Trade-offs

- [Takes wait longer, so a branch meets its base later] → the hour bounds
  it, and a submission on the branch ends the wait at once.
- [A stream of small checks keeps a take waiting for its whole hour] → so
  the rule has it, and `sluice status` gives the time at which it ends.
- [Reading two logs at each ask of a take] → only where a combination
  holds nothing but takes that sluice made, and each scan ends at the line
  that it seeks.
- [A take is dropped as its run is about to start, since a submission came]
  → the run's work is lost, and it is the case that a pull request has
  today.
- [The recorded day holds no session] → the turns with sessions are proved
  by unit tests of their own.

## Migration Plan

Nothing is converted. An older command that reads a newer host process
ignores `combinations`, and a newer one reads an older process's room with
none.
