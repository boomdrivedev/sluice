# Verify: sluice-traces-each-submission

Verified on `change/sluice-traces-each-submission` at `b51dafed7`, cut
from `bolt/sluice-traces-each-submission` (`5c42b8271`), on 2026-12-10.

**Outcome: the whole checks pass and the work holds. The change is
archived.**

## The whole checks

`sluice exec bolt/sluice-traces-each-submission`, the bolt's gate
(`#check-static`), run once: **passed**, exit 0.

| Task | Outcome |
|---|---|
| `nix:typecheck` | passed: "every case holds" |
| `root:format` | passed: 555 files formatted, 0 changed |
| `root:lint` | passed |

sluice recorded the three results under their keys for `b51dafe`.

## OpenSpec

- `openspec instructions apply --change sluice-traces-each-submission --json`:
  16 tasks, 16 complete, 0 remaining, state `all_done`.
- `openspec validate sluice-traces-each-submission --strict`: "Change
  'sluice-traces-each-submission' is valid", exit 0.
- `sh check-changes.sh`: this change passes `openspec validate --strict`
  and archives cleanly onto a scratch copy of the specs.

## The scenarios' tests

Each scenario names its test, and each named test exists where the
scenario says. Each was run and passes:

- `cargo test -p sluice-core --lib`, in the place's dev environment:
  222 passed. Among them the eleven tests the core's scenarios name:
  `records::…a_submission_s_span_step_and_ways_back_read_as_written`,
  `step::…a_submission_s_step_follows_it_through_the_queue`,
  `step::…a_round_that_lands_beside_takes_in_what_it_read`,
  `step::…each_way_back_is_kept_where_it_came`,
  `step::…every_write_keeps_a_submission_s_time_under_test`,
  `line::…a_submission_s_time_under_test_stops_where_it_is_sent_back`,
  `line::…a_submission_s_time_under_test_stops_at_its_end`,
  `line::…a_submission_s_time_under_test_counts_overlapping_combinations_once`,
  `line::…a_write_names_the_submissions_it_ends`,
  `line::…a_submission_s_wait_stops_where_it_is_sent_back` and
  `line::…a_conflict_as_a_round_takes_a_submission_in_ends_a_combine_of_no_length`.
- `sluice exec bolt/sluice-traces-each-submission -- cargo test -p sluice --lib`
  with `telemetry::tests::a_life_names_how_it_ended_and_its_runs_with_no_outcome`,
  `telemetry::tests::a_life_whose_record_names_no_span_takes_one_of_its_own`
  and `telemetry::tests::a_step_s_span_holds_its_ways_back`: 3 passed.
- `sluice exec … -- cargo test -p sluice --test cli a_submission_names_its_own_span`:
  passed.
- `sluice exec … -- cargo test -p sluice --test telemetry a_submission_s_end_is_measured`:
  passed.
- `sluice exec … -- cargo test -p sluice --test telemetry_logs`, once
  for `a_submission_s_life_is_a_span_in_the_trace_it_was_submitted_under`
  and once for `a_submission_s_steps_are_spans_beneath_its_life`: each
  passed. Each test of this file sets the process's global trace
  dispatcher, so the two fail together in one `cargo test` process. The
  suite's own tasks run them under nextest, one process for each test,
  as the tasks of this change name them.
- `sluice exec … -- cargo test -p sluice-conformance --test beside`:
  15 passed.

## The requirements against the work

| Requirement | Holds |
|---|---|
| A submission keeps its time under test | yes: `Line::under_test` leaves out a submission `State::is_out` names |
| A submission's life is a span | yes: `life_span` builds it with the ids the record's `span` names (`NamedIds`), names `sluice.sent_back`, and is an error only for `blamed` |
| A submission's end is measured | yes: `State::ends` is `landed` and `withdrawn` alone; `send_life` sends the three metrics with `Submission::waited_seconds` |
| A submission names its own span | yes: `admit` asks `life::span_of`; the binary sets `telemetry::submission_span` in `run`, `submit_run` and the host process's `run_in`, whatever telemetry says |
| A submission's record keeps the step it stands in | yes: `admit` makes the record in `intake`; `derive_states`, and `choose_beside` where it writes a landing beside, call `Line::take_in`, which leaves out a submission `landing`, so one landed beside goes from intake to land and one read and not landed stands in `combine` from that round; `keep_steps` keeps every other step as the state reads |
| Each step of a submission is a span | yes: `Line::keep_steps` and `steps_ended`, sent by `carry` once the write stands; `step_span` sends nothing for a record with no `span` |
| A way back is an event on its step's span | yes: ways back kept on the step are one event at the first time with `sluice.times`; `blamed` and `conflicting` are events at the step's end; a conflict found as a round takes a submission in ends a combine of no length |
| A submission's record keeps its ways back | yes: `blame` and `form` write `sent_back`; the forge's refusal and `count_no_outcome` keep their way back on `land` and `gate` |

Task 6.1's four claims stand proposed in Boom, each from this change's
`design.md`: `each-entrys-life-is-one-span` at `d4edf49573cc` (amends
`1656769e8558`), `a-submission-names-its-own-span-as-it-is-made` at
`e88d07db8e20`, `a-submissions-intake-ends-at-the-first-round-that-reads-it`
at `59b3258226b0`, and
`a-way-back-that-leaves-work-in-its-step-is-one-event-with-its-count`
at `16829f809199`. Each waits for a person's acceptance.

The site's telemetry reference says the life, the four steps, their
events and the record's `span`, `step` and `sent_back`, as task 5.1
lists.

## Not findings

- `proposal.md`'s Impact list does not name
  `crates/sluice/src/host_process/mod.rs`, where the host process also
  sets the function that names each span.
- A landing the forge refuses again in the same words is now written at
  each round, to count `a refused push` on its land step. This is
  decision 6's choice, and the requirement's `sluice.times` needs it.
- In `design.md`, decision 3's paragraph holds one line longer than
  the rest are wrapped to.
- `sh check-changes.sh` refuses three other open changes,
  `a-places-scratch-fits-a-socket`, `sluice-host-makes-each-change` and
  `the-git-hook-asks-sluice-host`, each for a modified requirement that
  would drop a scenario of the current spec. None is this change's, and
  `root:changes` is not in the gate.
