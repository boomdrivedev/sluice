# Proposal

## Why

The drive finds the step where work waits longest from one span for
each step, kept by the tool that keeps that step's record, with each way
back an event on that span
(`each-step-is-a-span-of-the-tool-that-keeps-it@0c76ac19c11d`). The
merge queue is the step it measures first. sluice keeps it, in four
steps: intake, combine, gate and land. sluice sends one span for a
submission's life today, `sluice.submission`, and no span for any of its
steps. That span also ends where the work is blamed, dropped for a
conflict or refused at the forge. The decision has it run from intake to
landing or withdrawal, and have each of those three as a way back.

## What Changes

- **BREAKING** (telemetry only): a submission's life, `sluice.submission`,
  ends at its landing or its withdrawal, and never where it is blamed,
  dropped for a conflict or refused at the forge. Its `sluice.outcome` is
  `landed` or `withdrawn`. It names `sluice.sent_back`, `blamed` or
  `conflicting`, where a way back sent its work back to its submitter.
  It is an error only where it was blamed. Its seconds waiting stop
  where it was sent back.
- The metrics of a submission's end, `sluice.submissions.ended`,
  `sluice.submission.waited` and `sluice.submission.tested`, are sent at
  that same end, by `sluice.outcome` `landed` or `withdrawn`.
- A submission names its own span as it is made: its record keeps
  `span`, a `TRACEPARENT` that names it in the trace its submit was
  started under, else in a trace of its own.
- A submission's record keeps the step it stands in, `step`: `intake`
  from its submission until the first round that reads it, then
  `combine`, `gate` or `land` as its state reads, and none once it is
  sent back or ends. The record also keeps each way back that left it in
  its step, and `sent_back`, the way back that sent it back and when.
- Each step is a span beneath the submission's life, from the write that
  moved the submission into that step to the write that moved it out:
  `sluice.submission.intake`, `sluice.submission.combine`,
  `sluice.submission.gate` and `sluice.submission.land`. Each span names
  the step or end that came next in `sluice.next`. The write that ends a
  step sends its span, as the write that ends a life sends that life.
- Each way back is an event on its step's span, named as the drive's
  model names it: `blamed` on the gate, `conflicting` on the combine,
  `a refused push` on the land, `a check with no outcome` on the gate.
- The site's telemetry reference says all of this.
- The new version of `each-entrys-life-is-one-span` and the design's
  decisions are proposed to Boom.

## Capabilities

### New Capabilities

None.

### Modified Capabilities

- `telemetry`: a submission's life and the metrics of its end move to
  its landing or withdrawal; a submission's time under test stops once
  it is sent back; and new requirements give a submission its own span,
  keep its step on its record, make each step a span beneath its life,
  and make each way back an event on its step's span.

## Out of scope

- The `span` fields of the drive's model of the merge queue, in
  boomdrive's `models/queue.allium`, which name `sluice.form`,
  `sluice.verdict` and `sluice.land` for the steps and none for intake.
  That model is boomdrive's, and it changes there to name this change's
  spans once this change lands.
- The steps of the drive that other tools keep: the intent, the plan,
  the publish and the promotion (millpond, the cloud's planning and
  timber), and flume's place and stages. Each is its own tool's change.
- A round's spans and their links. A round stays a trace of its own,
  and its `sluice.start` and `sluice.verdict` still link to the trace each
  submission kept
  (`a-round-links-to-each-submissions-trace-context@f58dbd4a7604`).
- What sluice decides. Nothing sluice decides reads `span`, `step` or
  `sent_back`, and no round, landing or outcome changes.
- sluice's own design model, `models/submission.allium`, which models a
  submission's states and no telemetry.
- A submission written before this change names no span, so it sends no
  step's span, and its life is sent as before, with a span of its own
  made as it ends. Nothing writes a span into an older record.

## Impact

- `crates/sluice-core/src/records.rs`: the submission's record gains
  `span`, `step` and `sent_back`; `State::ends` names landed and withdrawn
  alone.
- `crates/sluice-core/src/ops.rs`: a submission is made with its span and
  in intake.
- `crates/sluice-core/src/line.rs` and `crates/sluice-core/src/lib.rs`:
  every write keeps each submission's step, its ways back and its time
  under test, and sends each step it ended and each life it ended.
- `crates/sluice-core/src/step.rs`: a round takes in each submission it
  reads, and records each way back where it happens.
- `crates/sluice-core/src/life.rs`: the facts of a step's span, and the
  function that names a submission's span.
- `crates/sluice/src/telemetry.rs`: the life's span under the span its
  record names, and each step's span beneath it.
- Tests in `crates/sluice-core/src/`, `crates/sluice/src/telemetry.rs`,
  `crates/sluice/tests/telemetry.rs`, `crates/sluice/tests/telemetry_logs.rs`
  and `crates/sluice/tests/cli.rs`.
- `site/src/content/docs/reference/telemetry.md`.
- A backend that groups `sluice.submission` by `sluice.outcome` sees
  `landed` and `withdrawn` alone, and finds blames and conflicts through
  `sluice.sent_back` and the steps' events.
