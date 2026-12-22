# Verify

Outcome: **the checks pass and the work holds**. The work was read at
f0fae3868.

## The gate's checks

`sluice exec bolt/sluice-host-answers-each-read-without-waiting-for-a-pass`,
with no command after it, run once, exited 0: 17 tasks passed, 7 of them
replayed from results kept.

| Suite | Result |
|---|---|
| `core:test` | 330 of 330 passed |
| `conformance:test` | 503 of 503 passed |
| `cli:test` | 1648 of 1648 passed |
| `store:test` | 108 passed, 1 skipped |

`cli:dist-x86_64-linux`, `cli:dist-aarch64-linux` and `site:archive` run
only in forge, and were left out.

## OpenSpec

- `openspec instructions apply --change … --json`: `all_done`, 20 of 20
  tasks.
- `openspec validate … --strict`: valid.

## Requirements and scenarios

Read against the code. "Passed" is a test's result in the run above.

| Spec | Requirement | Finding |
|---|---|---|
| resident-reads | A read holds each change before its ask and waits for no pass | Met: `Tasks::kept` takes the last change's stamp once, at its ask. `a_read_waits_for_no_change_after_its_ask` passed; the four reads' test is end to end, see below |
| resident-reads | Each change has its own read of the state it wrote | Met: `Tasks::told` starts `index::state` in a lane of its own, with no way to the forge. Its three tests passed |
| resident-reads | A change waits for the pass in flight while a read does not | Met in the code, which this change leaves as it was for a change; its test is end to end, see below |
| resident-reads | A read past its bound is answered from the last state | Met; the tests of its two new scenarios passed |
| resident-reads | sluice host changes nothing for a read | Met; the tests named in `tasks.rs` and `protection.rs` passed; `a_read_beside_a_host_changes_nothing` is end to end, see below |
| overview-reader | A one-shot read waits for a current reading only so long; a one-shot read reads what a command changed | Met, by `Tasks::kept` and `index::state` |
| host-events | Triggers during a reading join one reading after it | Met: the state read runs beside the reading and moves none of its marks |
| resident-subscriptions | Many asks of one read make one read in flight | Met; `changes_during_a_state_read_make_one_more` passed |
| place-release | A round's releases are one write | Met by `release_round`; both tests passed |
| place-release | A round releases for a bounded time | Met for the lead and for an instance that does not lead; all four tests passed |
| outcome-delivery | A notice's push holds no inbox | Met: `deliver_outcome` lets the hold go for the push; both tests passed |

## Not run here

The end-to-end tests that need the real tools are in `#check-e2e`, a slow
tier that is in no gate, so this stage did not run them:

- `reads_during_a_held_pass_hold_the_change_before_them`
- `a_change_waits_with_lines_while_a_read_beside_it_is_answered`
- `a_read_beside_a_host_changes_nothing`

The first two were read, and assert what their scenarios say. Their
passing rests on the apply stage's tasks 4.1 and 4.2.
