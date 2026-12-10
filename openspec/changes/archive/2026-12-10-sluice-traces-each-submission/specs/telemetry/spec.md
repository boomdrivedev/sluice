## MODIFIED Requirements

### Requirement: A submission keeps its time under test

Every write of a branch's records SHALL keep on each submission's
record `under_test_ms`, the milliseconds a combination on the branch's
revision holding it was under test, combinations that overlap counted
once, and `under_test_since`, since when one is; a submission's time
SHALL stop once it is sent back or ends. They SHALL be kept whether or
not telemetry is on, and nothing sluice decides SHALL read them
(`each-entrys-life-is-one-span`).

#### Scenario: Combinations that overlap count once

- **WHEN** a submission's own combination and a deeper one holding it
  go under test at 12:00, the first is judged at 12:04 and the deeper
  one at 12:10
- **THEN** its record holds 600000 ms under test and no
  `under_test_since`
  (`a_submission_s_time_under_test_counts_overlapping_combinations_once`
  in `crates/sluice-core/src/line.rs`)

#### Scenario: A submission's time stops at its end

- **WHEN** a submission under test since 12:00 is withdrawn at 12:03
- **THEN** its record holds 180000 ms under test and no
  `under_test_since` (`a_submission_s_time_under_test_stops_at_its_end`
  in `crates/sluice-core/src/line.rs`)

#### Scenario: A submission's time stops where it is sent back

- **WHEN** a submission's own combination and a deeper one holding it
  go under test at 12:00, and it is blamed at 12:04 while the deeper one
  is still under test
- **THEN** its record holds 240000 ms under test and no
  `under_test_since`
  (`a_submission_s_time_under_test_stops_where_it_is_sent_back` in
  `crates/sluice-core/src/line.rs`)

#### Scenario: Every write keeps it

- **WHEN** a submission's combination goes under test, the clock
  advances four minutes, and the round that reads its verdict writes
- **THEN** its record holds 240000 ms under test
  (`every_write_keeps_a_submission_s_time_under_test` in
  `crates/sluice-core/src/step.rs`)

### Requirement: A submission's life is a span

While telemetry sends traces, the write that lands or withdraws a
submission SHALL send its life, `sluice.submission`, from its submission
to that write, as the span its record names, else one of its own, its
parent the trace it kept. It SHALL name its repository, branch, number,
head, work, agent, outcome, seconds waiting and under test, runs with no
outcome and `sluice.sent_back`, the way back that sent it back, and link
to the span that ended it. Only a blame SHALL make it an error.

#### Scenario: A submission's life in the trace it was submitted under

- **WHEN** telemetry sends traces, a submission is made under
  `TRACEPARENT` `00-<t>-<s>-01` and lands, and another is made under
  none and lands
- **THEN** a `sluice.submission` span is sent for each, as the span its
  record's `span` names: the first in trace `<t>` with parent `<s>`, the
  second the root of a trace of its own, each starting at its
  submission, with `sluice.outcome` `landed` and
  `sluice.waited_seconds` and `sluice.tested_seconds` that sum to its
  length
  (`a_submission_s_life_is_a_span_in_the_trace_it_was_submitted_under`
  in `crates/sluice/tests/telemetry_logs.rs`)

#### Scenario: A life names how it ended

- **WHEN** a life is sent for a submission blamed and then withdrawn,
  and one for a submission withdrawn from the queue after two runs with
  no outcome
- **THEN** the first span's status is an error, with `sluice.outcome`
  `withdrawn` and `sluice.sent_back` `blamed`, and the second's is not,
  with `sluice.outcome` `withdrawn`, no `sluice.sent_back` and
  `sluice.no_outcome` 2
  (`a_life_names_how_it_ended_and_its_runs_with_no_outcome` in
  `crates/sluice/src/telemetry.rs`)

#### Scenario: A record that names no span

- **WHEN** a life is sent for a submission whose record names no span,
  submitted under `00-<t>-<s>-01`
- **THEN** its `sluice.submission` span is in trace `<t>` with parent
  `<s>` and a span id of its own
  (`a_life_whose_record_names_no_span_takes_one_of_its_own` in
  `crates/sluice/src/telemetry.rs`)

### Requirement: A submission's end is measured

While telemetry sends metrics, the write that lands or withdraws a
submission SHALL add one to `sluice.submissions.ended` and send its
seconds waiting with no combination of it under test, up to its end or
the way back that sent it back, `sluice.submission.waited`, and under
test, `sluice.submission.tested`, each with `sluice.repository`,
`sluice.branch` and `sluice.outcome`, `landed` or `withdrawn`, and
nothing that names its head, its submitter or its trace.

#### Scenario: Each end is found once

- **WHEN** a write moves submissions from `queued` to `landed`, from
  `testing` to `withdrawn`, from `failed` to `withdrawn`, from `testing`
  to `failed`, from `landing` to `refused` and from `queued` to
  `conflict`, and writes one made `landed`
- **THEN** it names the first three and the last as ended, and no other
  (`a_write_names_the_submissions_it_ends` in
  `crates/sluice-core/src/line.rs`)

#### Scenario: A submission sent back waits no longer

- **WHEN** a submission made at 12:00 is under test from 12:01, is
  blamed at 12:04 and is withdrawn at 15:00
- **THEN** its life's time waiting is 60 seconds and its time under
  test 180 seconds
  (`a_submission_s_wait_stops_where_it_is_sent_back` in
  `crates/sluice-core/src/line.rs`)

#### Scenario: Ends are measured by how they ended

- **WHEN** one submission lands, one is blamed and then withdrawn, and
  one is withdrawn from the queue
- **THEN** sluice reports `sluice.submissions.ended`,
  `sluice.submission.waited` and `sluice.submission.tested` for each,
  with `sluice.outcome` `landed`, `withdrawn` and `withdrawn`, the one
  withdrawn from the queue tested 0 seconds, each naming the repository
  and the branch and no field outside `METRIC_KEYS`
  (`a_submission_s_end_is_measured` in
  `crates/sluice/tests/telemetry.rs`)

## ADDED Requirements

### Requirement: A submission names its own span

The write that makes a submission SHALL keep on its record `span`, a
`TRACEPARENT` that names the submission's own span: in the trace of the
context it kept where that reads, else in a new trace, with a span id
of its own, whether or not telemetry is on. Each submission of one act
SHALL name a span of its own, and a carry SHALL keep it. No write SHALL
name a span for a record that holds none, and nothing sluice decides
SHALL read it.

#### Scenario: Each submission names its own span in its submit's trace

- **WHEN** with telemetry off, `sluice submit` is started under
  `00-<t>-<s>-01`, a submit of two worktrees as one act under it, and a
  submit under none
- **THEN** the first submission's record holds a `span` in trace `<t>`
  whose span id is not `<s>`, each of the act's two holds one in trace
  `<t>` with a span id of its own, and the last's holds one in a trace
  other than `<t>`
  (`a_submission_names_its_own_span` in `crates/sluice/tests/cli.rs`)

### Requirement: A submission's record keeps the step it stands in

Every write of a branch's records SHALL keep on each live submission's
record `step`, the step it stands in and since when: `intake` from its
submission to the first round that reads it, then `gate` while it is
testing, `land` while it is passed, landing or refused, and `combine`
otherwise. A submission sent back or ended SHALL hold no step. It SHALL
be kept whether or not telemetry is on, and nothing sluice decides SHALL
read it.

#### Scenario: A submission's step follows it through the queue

- **WHEN** a submission is made at 12:00, the round that reads it writes
  at 12:01, its combination starts at 12:02 and passes at 12:05, and it
  lands at 12:06
- **THEN** its record holds the step `intake` since 12:00, then
  `combine` since 12:01, `gate` since 12:02 and `land` since 12:05, and
  no step once it has landed
  (`a_submission_s_step_follows_it_through_the_queue` in
  `crates/sluice-core/src/step.rs`)

#### Scenario: A round that lands work beside the chain takes in what it read

- **WHEN** on a branch whose revision a verdict covers, a submission no
  required check reads and then one a required check reads are made at
  12:00, and the round that reads them writes at 12:01 and lands the
  first beside the chain
- **THEN** the first holds no step once it has landed, and the second's
  record holds the step `combine` since 12:01
  (`a_round_that_lands_beside_takes_in_what_it_read` in
  `crates/sluice-core/src/step.rs`)

### Requirement: Each step of a submission is a span

While telemetry sends traces, the write that moves a submission out of
a step SHALL send that step's span, `sluice.submission.<step>`, the step
`intake`, `combine`, `gate` or `land`, from the time its record holds
for the step to that write, beneath the span its record names. It SHALL hold its
repository, branch and number, and `sluice.next`, the step or end that
came next, and link to the span that ended it. A record that names no
span SHALL send no step's span.

#### Scenario: A landed submission's steps beneath its life

- **WHEN** telemetry sends traces and a submission made under
  `00-<t>-<s>-01` is tested, passes and lands
- **THEN** one `sluice.submission.intake`, `sluice.submission.combine`,
  `sluice.submission.gate` and `sluice.submission.land` span is sent for
  it, in that order, each in trace `<t>` with its `sluice.submission`
  span as its parent, each starting where the one before it ended, the
  first at its submission and the last at its landing, with
  `sluice.next` `combine`, `gate`, `land` and `landed`
  (`a_submission_s_steps_are_spans_beneath_its_life` in
  `crates/sluice/tests/telemetry_logs.rs`)

### Requirement: A way back is an event on its step's span

Each way back SHALL be an event on its step's span, named as the drive's
model names it: `blamed` and `a check with no outcome` on the gate,
`conflicting` on the combine, `a refused push` on the land. One that
sends the submission back SHALL end its step, and only `blamed` SHALL
make the span an error; a conflict found as its round takes it in ends
a combine of no length. One that leaves it in its step SHALL be one
event at its first time, with `sluice.times`, how many times it came.

#### Scenario: A step's span holds its ways back

- **WHEN** a gate's span is sent for a submission blamed after one run
  with no outcome, and a land's span for a landing the forge refused
  three times from 12:06
- **THEN** the gate's span holds `a check with no outcome` with
  `sluice.times` 1 and `blamed` at its end, and its status is an error;
  the land's holds `a refused push` at 12:06 with `sluice.times` 3, and
  its status is not an error
  (`a_step_s_span_holds_its_ways_back` in
  `crates/sluice/src/telemetry.rs`)

#### Scenario: A conflict found as a round takes a submission in

- **WHEN** the round that reads a submission made at 12:00 finds it in
  conflict and writes at 12:01
- **THEN** that write ends its `intake` from 12:00 to 12:01 with
  `sluice.next` `combine`, and its `combine` from 12:01 to 12:01 with
  `sluice.next` `conflicting`, holding `conflicting`
  (`a_conflict_as_a_round_takes_a_submission_in_ends_a_combine_of_no_length`
  in `crates/sluice-core/src/line.rs`)

### Requirement: A submission's record keeps its ways back

Every write SHALL keep on a submission's step each way back that left
it in that step, with its first time and how many times it came, and on
its record `sent_back`, the way back that sent it back and when. They
SHALL be kept whether or not telemetry is on, and nothing sluice decides
SHALL read them.

#### Scenario: Each way back is kept where it came

- **WHEN** a submission's combination runs once with no outcome and is
  blamed at 12:04, another submission is found in conflict by the round
  that takes it in at 12:01, and a third's landing is refused by the
  forge at 12:06 and again at 12:07
- **THEN** the first's record holds `sent_back` `blamed` at 12:04 and no
  step; the second's holds `sent_back` `conflicting` at 12:01 and no
  step; and the third's step is `land`, holding `a refused push` first
  at 12:06, 2 times
  (`each_way_back_is_kept_where_it_came` in
  `crates/sluice-core/src/step.rs`)
