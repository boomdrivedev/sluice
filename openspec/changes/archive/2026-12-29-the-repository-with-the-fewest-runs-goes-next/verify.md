# Verify

By reading, the work meets the change. **No test and no gate check has a
verdict on it**: they are owed on the Mac Studio, on the bolt's newest head,
and the list is below. Written on 29 December 2026, at `cfcf1490a`, against
`bolt/sluice-29-december` at `ae8f3e1`.

## The checks

`sluice exec bolt/sluice-29-december` was started once, and this stage ended
it by its own process ID while it still compiled (exit 143). No check of it
is known to have passed or failed. It was ended by the person's word, passed
on by boomdrive-ops: no test and no whole gate runs on this computer, and a
stage that verifies judges by reading. Format, lint and type check are parts
of that gate, so this stage has no verdict on them either.

## OpenSpec

- `openspec instructions apply --json`: `all_done`, 21 of 21 tasks. A tick
  says that the code and its test are written, not that the test passed.
- `openspec validate --strict`: the change is valid.

## The requirements, by reading

Each test that a task or a scenario names stands in the tree.

| Spec | Where it is met |
|---|---|
| `run-bound`, the order | `room.rs`, `Room::ask`: a take that goes last gets only what `left_to_takes` leaves, less each waiting branch's combination and the sessions' line beyond the reserve. `ranked` orders by the runs under test and then the wait. A take moves no `turn`. |
| `run-bound`, a turn for work that waits | `nobody_waits_for` in `takes.rs` asks that each submission not out of the queue is a take whose agent is `sluice`. `Room::ask` writes `last` anew at each ask and keeps the wait's moment. |
| `run-bound`, each second part | `second` is set as another run is held while a take past its hour waits, and cleared as such a take is held. While it is set, combinations and sessions leave free what that take is owed. |
| `run-bound`, the hour | `lacks_since` reads the branch's log and the base's as the host holds them. A log cut short gives a later moment, never an earlier one. |
| `run-bound`, the recorded day | `day.jsonl` holds 221 runs of six repositories: 57 of `main`, 55 other submissions, 109 takes. The test replays both orders with one run at once and with two, prints the waits and asserts what the spec says. |
| `pool-choice` | `launch_on_pools` passes such a run by once `could` is true, before a pool is chosen. With no live host that can take it, the run goes on to the pools. |
| `host-process` | `Room::combinations` gives the order and `why`, `view_of` carries it, and `lines_of_combinations` prints it between the host's line and the sessions'. Where no host process answers, the list is empty. |
| `branch-decisions`, `following-branches` | `under_test` counts a take that passed, lands or was refused its landing, and one with a run claimed or started. Both checks of `ops.rs` read it through `takes_under_test`. |

The site's pages and the skill's two references agree with the code.

## Shown by the code alone

Neither keeps the change back.

- No new test reads `room.combinations` as empty where no host process
  answers. `room_and_process` sets the empty list there.
- A take whose claimed run found no room, and so ended with nothing started,
  refuses no submission: `under_test` reads it so. The test of a full host
  has a run that was never claimed.

## The runs that are owed

On the Mac Studio, on the bolt's newest head:

1. The bolt's whole gate, `#check-static` and `#check-fast`, among them the
   tests of `sluice`, `sluice-core`, `sluice-conformance`, `sluice-fakes` and
   `sluice-seams`, `root:lint` and `plugin-sluice:validate`.
2. Of these, `a_recorded_day_waits_less_for_main_with_takes_last` first: its
   assertions rest on the recorded day's figures, which reading cannot show.
3. `vale` on the four pages of the site that the tasks name.
