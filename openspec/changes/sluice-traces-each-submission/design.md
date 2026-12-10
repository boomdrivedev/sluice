# Design

## Context

See proposal.md for why. This change is cut from
`bolt/sluice-traces-each-submission`, at main's `5c42b8271`. What stands
there:

- A submission's record keeps `trace`, the `TRACEPARENT` its submit was
  started under (`a-round-links-to-each-submissions-trace-context@f58dbd4a7604`),
  and its time under test, `under_test_ms` and `under_test_since`, and
  `runs_with_no_outcome`. Every write keeps the time under test before
  it reads its changes (`Sluice::carry` in `crates/sluice-core/src/lib.rs`).
- After a write stands, `carry` sends the life of each submission the
  write ended, `Line::ended` in `crates/sluice-core/src/line.rs`: one
  whose state now ends, `State::ends` (landed, refused, failed, conflict,
  withdrawn), and was read in none. `Sluice::send_life` hands the facts,
  `life::Life`, to a function the binary sets in
  `crates/sluice-core/src/life.rs` once traces go, and sends the end's
  three metrics. The binary's `telemetry::life_span` builds
  `sluice.submission` with a span id the SDK makes, its parent the kept
  trace, its start the record's `submitted`.
- A round derives each live submission's state in `derive_states`
  (`crates/sluice-core/src/step.rs`), in the write of its `decide`. Its
  `perform` starts a combination's runs in a later write. A conflict is
  found by `form`, inside `decide`. A blame is written by `blame`. A
  landing the forge refuses moves its submissions from `landing` to
  `refused`, and each round pushes it again. A run that decided nothing
  counts one on each submission of its combination, `Line::count_no_outcome`.
- One place makes a submission's record: `admit` in `ops.rs`, which
  `submit` and `submit_group` call for a worktree's submit, an act of
  several worktrees and a pull request taken in alike. A carry copies a
  record whole into the queue's new home.
- flume, for its own steps, names each span in the place's held state as
  the span opens, from an id source the engine is given, and sends each
  span once, from the write that records its end
  (`crates/flume-core/src/telemetry.rs` on flume's main).

## Goals / Non-Goals

**Goals:**

- One trace runs from the agent's command that submitted the work,
  through the submission's life, to each of its steps, with each way
  back on the step it came in.
- Each step's span is sent as the step ends, so a submission that waits
  for days shows the steps it finished.
- The record keeps what the spans are built from, whether or not
  telemetry is on, and nothing sluice decides reads it.

**Non-Goals:**

- No change to a round's spans, their links or a command's span.
- No span for a check of a combination beneath a submission's gate: a
  round's `sluice.start` and `sluice.verdict` already hold its checks,
  and link to the submission's trace.
- No new metric. The three metrics of a submission's end keep their
  keys.

## Decisions

### 1. The life runs from the submission to its landing or withdrawal

The life ends where the submission lands or is withdrawn, as the queue's
terminal states are in the drive's model (boomdrive `models/queue.allium`)
and as `each-step-is-a-span-of-the-tool-that-keeps-it@0c76ac19c11d` has
it. A blame and a conflict are ways back to the submitter's code, events
on the gate's and the combine's spans, and the life stays open until the
submission that replaces the work withdraws it, or its submitter does. A
refused push is a way back to the land itself, since each round pushes
the held landing again, so it ends nothing. `State::ends` names landed
and withdrawn alone, and `Line::ended` finds those ends.

This departs from `each-entrys-life-is-one-span@1656769e8558`, whose body
ends an entry where it is refused, blamed or dropped for a conflict. The
decision is newer and binds the whole system, so this change follows it
and a new version of that claim is proposed to Boom (task 6.1).

The life names `sluice.sent_back`, `blamed` or `conflicting`, where a
way back sent its work back, and is an error only where it was blamed,
as a blame alone was before. Its time waiting runs from its submission
to its end, or to the way back that sent it back, less its time under
test, so the time its submitter spends on the work is in no measure of
the queue (decision 7).

The metrics of a submission's end move with the life, to the same write,
by `sluice.outcome` `landed` or `withdrawn`, so sluice has one end of a
submission. `sluice.culprits` and `sluice.conflicts` still count blames
and conflicts.

Not taken: keeping the ends as they are and hanging the steps under that
life. A held landing is pushed again and lands, so its life would end
before its landing, and the steps after it would have no parent that is
still open.

### 2. A submission names its own span as it is made

The write that makes a submission keeps `span` on its record: a
`TRACEPARENT` naming the submission's own span, in the trace of the
context it kept where that reads, else in a new trace. A step's span is
sent as the step ends, days before the life may end, so its parent's id
must be known from the start. This is flume's design for a place's
spans: the record names a span as it opens, and the write that records
its end sends it.

The core has no random source and names no telemetry backend. The
binary sets, once as each command starts and whatever its telemetry
settings say, a function in `life.rs` that names a submission's span
from the context it kept: it reads that context with
`telemetry::traceparent`, so the W3C reading stays in one place, and
makes the new ids from the system's random source, as a preview's id is
made. `admit` asks it once for each submission it makes, so each
submission of one act names a span of its own. Where none is set,
the record names no span.

Only the life's span is named ahead. A step's span id is made as the
span is sent, since nothing refers to a step before it ends; flume names
each stage's span ahead because it hands it to the stage's agent.

Not taken: sending every step at the life's end from times kept on the
record, which shows nothing of a submission that waits for days and
grows its record with each pass through a step; and ids derived from the
record's facts, which a carry's new number would change and no reader of
the record could see.

### 3. A submission's step is read from its state, after intake

| The submission | Its step |
|---|---|
| made, and no round has read it | `intake` |
| `testing` | `gate` |
| `passed`, `landing` or `refused` | `land` |
| `queued` or `waiting`, once a round has read it | `combine` |
| `failed` or `conflict` (sent back), `landed` or `withdrawn` | none |

`step` on the record holds the step's name, since when it stands there,
and the ways back that left it there (decision 6). `admit` makes the
record in `intake`, since its `submitted`. The first round that reads a
submission takes it in: `derive_states`, where each round reads every
live submission, and `choose_beside`, where a round that lands work
beside the chain has read every live submission in no candidate and
does nothing else, each take every submission in intake in. Every write then keeps each live submission's step as its
state reads, in `carry` beside its time under test: a step that changed
is started at the write's time. A record that holds no step, written
before this change, is given the step its state reads, since that write.

A round's `decide` takes a submission in, and its `perform` starts the
runs in a later write, so a submission that goes through the chain
stands in `combine` between the two and has a span for each of the four
steps. Work no required check reads lands beside the chain from
`intake` to `land`, with no combine or gate, as it runs nothing.

Not taken: intake as the submit command's own act, which is done before
the record exists and which the command's own span already times
(`a-command-nests-its-span-under-its-callers-trace-context@3c522f4c2cec`);
and intake until every `after` submission has landed, as the drive's
model's `RoundTakesIn` reads, since sluice's `waiting` is any submission
out of the chain, which is the combine's wait.

### 4. The write that ends a step sends its span

`Line` finds the steps a write ended as it finds the lives it ended: each
submission whose step as written is not its step as read, by name or by
since. After the write stands, `carry` hands each, as `life::Step`, to a
second function the binary sets beside the life's once traces go. The
binary builds `sluice.submission.<step>` from the step's since to the
write's time, its parent the span the record names, its links the span
current where the write was made. A record that names no span sends no
step. Whichever process's write ended a step sends it once, as with a
life.

The life's own span is built with the trace and span ids its record
names, its parent the kept trace's span where that reads. Where the
record names none, its span id is made as it is sent, as before.

### 5. The steps' spans are `sluice.submission.<step>`

The step names are the drive's model's: intake, combine, gate and land.
`sluice.land` is already a round's span, the move of the branch, and two
spans of one name would mix in every query by name, so each step's span
is named beneath the life's: `sluice.submission.intake`,
`sluice.submission.combine`, `sluice.submission.gate` and
`sluice.submission.land`. Each holds `sluice.repository`,
`sluice.branch`, `sluice.submission` and `sluice.next`: the next step,
`landed` or `withdrawn`, or the way back that sent it back.

Not taken: `sluice.<step>`, for the clash above, and flume's bare step
names, since every span of sluice's starts with `sluice.`.

### 6. Each way back is an event, kept on its step until it is sent

The events take the drive's model's names for its failures, so a reader
of the model finds a failure by its name: `blamed` (gate),
`conflicting` (combine), `a refused push` (land) and `a check with no
outcome` (gate). No event carries the forge's words
(`each-place-is-one-trace-and-no-telemetry-carries-words-or-paths@0146f79f1ccc`).

- A way back that sends the work back, `blamed` or `conflicting`, is
  written where it happens, `blame` and `form`, as `sent_back` on the
  record, its name and the write's time. The step it ended is sent with
  the event at its end, and `blamed` makes that span an error. Where
  `form` finds a conflict in the write that takes the submission in, the
  write ends its intake and a combine of no length, which holds the
  event, so the event is on the step that the model gives it.
- A way back that leaves the work in its step, `a refused push` or
  `a check with no outcome`, is kept on the record's `step` as its name,
  its first time and how many times it came, and is one event at its
  first time with `sluice.times`. A held landing is pushed again at each
  round for as long as the forge refuses it, so one entry for each
  refusal would grow the record every round.

Not taken: one event for each time, for the record's growth; and a cap
on the events, a number with no reason.

### 7. Time is counted to the way back

A submission's time under test stops once it is sent back or ends: a
deeper combination that still holds a blamed submission counts nothing
more for it. Its time waiting is its time from its submission to its end,
or to `sent_back`'s time, less its time under test. A submission that is
never sent back waits and is tested for its whole life, as before.

### Claims this change relies on

- `each-step-is-a-span-of-the-tool-that-keeps-it@0c76ac19c11d`: the life
  and its four steps, and each way back an event on its step.
- `a-command-nests-its-span-under-its-callers-trace-context@3c522f4c2cec`
  and `a-round-links-to-each-submissions-trace-context@f58dbd4a7604`: the
  trace a submission keeps, unchanged.
- `metrics-grow-with-branches-not-submissions@e5066c0d5111`: the end's
  metrics keep their keys; only the outcomes they carry change.
- `a-check-the-run-did-not-judge-has-no-outcome@afcbb0ecbf56`: a check
  with no outcome is an event and never an error.
- `sluices-telemetry-is-the-hosts-own-setting@2ce1494ed8ea`: the record's
  span, step and ways back are kept whatever telemetry is, and nothing
  sluice decides reads them.
- It departs from `each-entrys-life-is-one-span@1656769e8558`, as
  decision 1 says.

## Risks / Trade-offs

- [A blamed submission that nobody replaces or withdraws never sends its
  life] → its gate's span, with `blamed`, is sent at the blame, so the
  way back is seen at once; the life follows its withdrawal.
- [A backend's views of `sluice.submission` by `sluice.outcome` `failed`,
  `conflict` or `refused` go empty] → the proposal marks it breaking, and
  the site's reference names `sluice.sent_back` and the steps' events.
- [The SDK makes its own ids where a builder's trace or span id is
  ignored] → the life's scenario checks the span id the record names, and
  the steps' scenario checks each step's parent is that span.
- [A submission written before this change sends no steps] → only the
  few live as the release is taken; their lives are sent as before.

## Migration Plan

None. A record read with no `span`, `step` or `sent_back` takes none, and
every write keeps the step from then on. An older sluice that reads a
newer record ignores the three fields and drops them as it writes it,
which changes nothing it decides.
