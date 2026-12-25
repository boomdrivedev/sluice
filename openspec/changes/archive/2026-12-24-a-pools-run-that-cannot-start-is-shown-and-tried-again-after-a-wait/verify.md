# Verify: a-pools-run-that-cannot-start-is-shown-and-tried-again-after-a-wait

Verified on `change/a-pools-run-that-cannot-start-is-shown-and-tried-again-after-a-wait`
at `5052c5115`, on 2026-12-24. The branch holds
`bolt/sluice-starts-only-pool-runs-that-can-help` as of `8681f16eb`. The
work holds.

## The checks

`sluice exec bolt/sluice-starts-only-pool-runs-that-can-help`, run once:
**passed**, exit 0.

- 19 tasks completed, 3 of them replayed from results already kept for
  the same inputs. They are the checks affected since `8681f16eb`.
- No test failed: `cli:test` passed 1764, `conformance:test` 580,
  `core:test` 369, `store:test` 114 and `cli:count` 31.
- `cli:dist-x86_64-linux`, `cli:dist-aarch64-linux`,
  `cli:dist-aarch64-darwin` and `site:archive` were left out, since they
  run only in the pool `forge`.
- The bolt stood at `f22e93977` by then, with two landings that the
  branch does not hold. They merge with it with no conflict, and the
  merged tree was not tested here.

The gate ran no prose check. Vale was run on `reference/state.md` and
`reference/commands.md` as they stand: 0 errors, 0 warnings, 85
suggestions.

## OpenSpec

With the repository's OpenSpec, 1.14.3:

- `openspec validate <change> --strict`: valid.
- `openspec instructions apply --change <change> --json`: 36 of 36 tasks
  done.
- Each test that a task names is in the gate's output as passed.

## The name of the next try's time

`5052c5115` names the field `next_at` in `StartFailure` and
`StartFailureView`, as
`a-recorded-time-is-rfc-3339-in-a-field-named-at@3033ec0a79ec` asks. The
code, the tests, the site's reference and the change's files agree. The
`next` of sluice's other documents, which holds commands, is unchanged.

## Specs

Each requirement was read against the code, and each scenario against
the test below.

### run-outcome

| Requirement | Tests |
|---|---|
| A host whose runs could not start is the queue's fault | `an_equip_that_fails_run_after_run_blames_no_one_and_names_equip`, `an_equip_that_fails_blames_no_one_and_posts_nothing`, `a_hosts_failure_ends_at_its_next_start`, `a_start_that_failed_names_its_step` |
| A pool whose runs could not start is the queue's fault | `a_pools_runs_that_could_not_start_count_toward_nothing`, `status_says_a_pools_fault_and_its_next_try`, `a_refused_launch_fails_the_round_with_nothing_claimed` |
| A pool's fault stands until a run of it starts | `a_pools_fault_stands_until_a_run_of_it_starts`, `a_pools_failure_ends_on_its_own_system_alone`, `a_run_that_ends_with_no_job_leaves_the_pools_fault` |
| A host or pool waits before it tries a branch again | `each_further_failure_in_a_row_waits_twice_as_long`, `a_pool_waits_before_it_gets_a_branchs_run_again`, `a_host_waits_before_it_tries_a_branch_again`, `a_tree_whose_setup_sluice_does_not_list_starts_no_job` |
| A change of the first combination ends the wait | `a_change_of_the_first_combination_ends_the_wait` |
| A wait holds only its own host or pool and system | `a_wait_holds_its_own_host_and_system_until_its_time`, `a_pool_waits_before_it_gets_a_branchs_run_again`, `a_host_waits_before_it_tries_a_branch_again`, `a_run_that_waits_to_be_tried_again_is_not_untaken` |
| An asked run that could not start holds no combination | `an_asked_run_that_could_not_start_holds_no_combination`, `a_combinations_failure_at_setup_holds_no_asked_run`, `a_check_asked_for_while_a_trees_setup_waits_gets_its_job` |
| A submission that waits for a fault names it | `a_submission_is_given_the_faults_it_waits_for`, `a_submissions_status_names_the_fault_it_waits_for`, `status_names_a_setup_that_sluice_does_not_list` |

### actions-pool

| Requirement | Tests |
|---|---|
| A run job hands over the step its start failed at | `job_run_hands_over_the_step_its_start_failed_at`, `a_hand_over_says_whether_its_run_started`, `a_pools_job_says_why_its_trees_setup_cannot_be_read` |
| A setup that could not be installed is a run that could not start | `a_setup_that_could_not_be_installed_is_a_run_that_could_not_start` |

### run-claims

| Requirement | Tests |
|---|---|
| The lead passes over what waits to try a branch again | `a_pool_waits_before_it_gets_a_branchs_run_again`, `a_host_that_waits_to_try_again_holds_no_run_from_the_pool` |

### submission-wait

| Requirement | Tests |
|---|---|
| A wait names the fault its submission waits for | `a_wait_names_the_fault_and_goes_on_waiting` |

## Notes

- `a_change_of_the_first_combination_ends_the_wait` allows two rounds
  after the withdrawal, where the scenario says the next round. In the
  code, `step.rs` forms the chain and then gives runs to pools in one
  round, and the wait reads the first combination as it then stands, so
  the next round is enough. No test asserts the single round.
- `boomdrivedev/sluice-action` does not write `why` and `step` for a
  failed install through this change. The proposal leaves that out of
  scope; until then a failed install reads as a lapsed claim.
