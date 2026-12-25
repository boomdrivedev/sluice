# Verify

Outcome: **the checks pass and the work holds**. The work was read at
4508d7700.

## The gate's checks

`sluice exec bolt/a-version-becomes-stable-only-after-its-heavy-tests`,
with no command after it, run once, exited 0: 18 tasks passed.

| Suite | Result |
|---|---|
| `core:test` | 331 of 331 passed |
| `conformance:test` | 524 of 524 passed |
| `cli:test` | 1663 of 1663 passed |
| `store:test` | 108 passed, 1 of them leaky, and 1 skipped |

`cli:dist-x86_64-linux`, `cli:dist-aarch64-linux` and `site:archive` run
only in forge, and were left out.

## OpenSpec

Run at the repository's pinned release, 1.14.3:

- `openspec instructions apply --change … --json`: 20 of 20 tasks done.
- `openspec validate … --strict`: valid.

`vale` over the two pages of task 2.10: 0 errors.

## Requirements and scenarios

Read against the code. Each test named passed in the run above. Those of
`asked.rs` are in `crates/sluice-conformance/tests`.

| Requirement of `asked-checks` | Finding |
|---|---|
| sluice check asks for named checks at a landed revision | Met: `check_asks_for_named_checks_at_a_landed_revision` |
| The revision is one that the branch holds | Met: `an_ask_opens_only_what_has_not_passed`, `a_tag_the_copy_lacks_is_read_from_the_remote` |
| A name that no task has is refused | Met: `a_name_no_run_runs_has_no_tasks`, `an_ask_opens_only_what_has_not_passed`; the tasks are read at the asked revision (`read_ask`) |
| The ask is written to the branch's records | Met: `another_host_asks_and_another_runs_it`, `a_move_takes_the_asked_checks_with_it` |
| An asked check is not started twice | Met: `an_ask_opens_only_what_has_not_passed` |
| A failed check runs again when asked again | Met: `an_ask_opens_only_what_has_not_passed`, for both values of `flaky` |
| Asked checks run where the policy lets them | Met: `an_asked_check_goes_where_place_says` |
| Each result is signed under the asked revision | Met: `a_pools_job_signs_an_asked_check_under_its_revision`, `only_a_pass_reads_as_passed` |
| No merge waits for an asked check | Met: `no_merge_waits_for_an_asked_check`, `an_asked_run_takes_only_what_the_queue_leaves` |
| A check that no machine may run waits | Met: `a_check_no_machine_may_run_waits_and_never_passes` |
| Only a pass reads as passed | Met: `only_a_pass_reads_as_passed`, `a_tag_whose_pool_jobs_are_lost_is_read_by_its_tasks`, `a_pools_report_tells_how_its_asked_run_ended` |
| A waited ask exits by its checks | Met: `check_waits_and_exits_by_its_checks`; see below for two checks |
| The answer is one document for a tool | Met: `check_prints_the_example_of_each_state`; the fixtures equal this change's `examples/`; see below for two systems |
| sluice asks no one why | Met: `nothing_but_an_ask_starts_an_asked_check` |

## Met by reading alone

No test holds these two scenarios as they are written:

- "Two systems that differ", `failed` beside `running`. The test's pair is
  `passed` beside `waiting`. `CheckAnswer::of` takes the state of the first
  run that failed, and gives each run its own.
- "One fails first", of two checks waited for. The test waits for one.
  `check::follow` ends once every run of every check ended, and its steps
  only read.

## Not run here

`sluice_check_runs_a_check_at_a_landed_revision`, in
`crates/sluice/tests/end_to_end/resident.rs`, did not run in the gate. It
was read, and it asks the real `sluice host` for a check with `--wait`,
again from the record, and for one that is refused.

## Noted, and holding nothing back

In `crates/sluice/src/lib.rs`, `CHECK_AFTER_HELP` was put between
`WAIT_AFTER_HELP` and its doc comment, so the comment on `sluice wait
--help` now stands over the wrong constant.
