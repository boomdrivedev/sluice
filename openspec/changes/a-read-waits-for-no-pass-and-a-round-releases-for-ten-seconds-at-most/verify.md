# Verify

Outcome: **not archived**. The gate's checks fail on two tests, both
outside the tests that tasks.md names. The change goes back to its apply
stage. The work was read at 1cb5945d3.

## The gate's checks

`sluice exec bolt/sluice-host-answers-each-read-without-waiting-for-a-pass`,
with no command after it, exited 1: 15 tasks completed, 2 failed
(`cli:test` and `conformance:test`). A first call was made by mistake
from the change's own folder. sluice refused it (exit 3, "does not appear
to be a git repository") before it ran any check, so the checks ran once.

### 1. `conformance:test`

`an_equip_that_fails_run_after_run_blames_no_one_and_names_equip`, at
`crates/sluice-conformance/tests/could_not_start.rs:448`:

> tried past the runs in a row

Its five rounds no longer make more than `2 * NOT_RUN_BOUND` (6)
checkouts. From the code, not from a run on the base: a start that fails
once the round's release step has run leaves its checkout, and the round
starts nothing more, so a round with two failing starts makes fewer
checkouts than before. design.md accepts this ("Many failing starts
release one checkout a round"). The test still counts the rounds of the
old behaviour.

### 2. `cli:test`

`status_lists_the_queue`, at `crates/sluice/tests/cli.rs:1632`. Every time
under `OWED` is one second later than the test expects:

| Line | Printed | Expected |
|---|---|---|
| `2:failed` owed until | 2026-10-18T09:00:16Z | 09:00:15Z |
| `2:failed` handed over | 2026-10-11T09:00:17Z | 09:00:16Z |
| `1:landed` owed until | 2026-10-18T09:00:18Z | 09:00:17Z |
| `1:landed` handed over | 2026-10-11T09:00:19Z | 09:00:18Z |

One more tick of the test's clock passes before the first of them. The
cause was not traced: apply finds whether a round now reads the clock or
writes once more than it needs to, before it changes the expected times.

### Not run

Each suite stopped at its first failure, so more may fail behind these:
388 of 503 tests of `conformance:test` and 349 of 1648 of `cli:test` did
not run. The whole of `core:test` (330) passed.

## OpenSpec

- `openspec instructions apply --change … --json`: `all_done`, 18 of 18
  tasks.
- `openspec validate … --strict`: valid.
- `openspec archive`: not run, since the checks fail.

## Requirements and scenarios

Read against the code, with each named test's result in the run above.

| Spec | Requirement | Finding |
|---|---|---|
| resident-reads | A read holds each change before its ask and waits for no pass | Code meets it. `a_read_waits_for_no_change_after_its_ask` passed; `reads_during_a_held_pass_hold_the_change_before_them` not run here |
| resident-reads | Each change has its own read of the state it wrote | Met; its three tests passed |
| resident-reads | A change waits for the pass in flight while a read does not | No code changed for it, as designed; `a_change_waits_with_lines_while_a_read_beside_it_is_answered` not run here |
| resident-reads | A read past its bound is answered from the last state | Met; both new scenarios' tests passed |
| resident-reads | sluice host changes nothing for a read | Met in the code; `a_kept_reading_waits_for_a_changes_state_read`, `a_kept_reading_makes_no_reading_and_no_task` and `what_each_request_does_with_the_hook` passed; `a_read_beside_a_host_changes_nothing` not run here |
| overview-reader | Both requirements | Met in the code, by `Tasks::kept` |
| host-events | Triggers during a reading join one reading after it | Met in the code: the state read has a lane of its own |
| resident-subscriptions | Many asks of one read make one read in flight | Met; `changes_during_a_state_read_make_one_more` passed |
| place-release | A round's releases are one write | Met; both tests passed |
| place-release | A round releases for a bounded time | Met for the lead, its tests passed; for an instance that does not lead, the code meets it, but `an_instance_that_does_not_lead_has_one_time_for_every_release` did not run, behind failure 1 |
| outcome-delivery | A notice's push holds no inbox | Met; both tests passed |

The end-to-end tests are in the slow tiers, which are in no gate, so this
stage did not run them. Their results rest on the apply stage's tasks 4.1
and 4.2.

## For the apply stage

1. Settle the two tests above, each by its cause.
2. Run the whole of `cargo test -p sluice-conformance` and of
   `cargo test -p sluice` with `--no-fail-fast`, so that what stands
   behind the first failures is seen.
