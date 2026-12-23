# Verify

The work on `change/a-policy-keeps-a-check-to-a-named-pool-of-hosts` at
d34819e, cut from
`bolt/a-check-runs-only-on-the-machines-set-aside-for-it` at 114cd93,
checked on 2026-12-22 against this change's proposal, design, tasks and
six delta specs.

**The work holds.** Every requirement and scenario is met by the code,
every task is done, and the gate's checks passed.

## Checks

| Check | Result |
|---|---|
| `sluice exec bolt/a-check-runs-only-on-the-machines-set-aside-for-it`, run once on d34819e | exit 0, `passed: 18 tasks`, 18 results recorded under their keys: core:test 330 tests, conformance:test 509, cli:test 1645, store:test 108, fakes:test 27, forge-fake:test 9 and forge:test 2, none failed, with root:lint, root:format, root:specs, root:changes, root:commits, root:fence, nix:typecheck, plugin-sluice:validate, cli:aws and the count tasks |
| Left out of that run | `cli:dist-x86_64-linux`, `cli:dist-aarch64-linux` and `site:archive`, which the policy runs only in `forge` |
| `openspec instructions apply --change a-policy-keeps-a-check-to-a-named-pool-of-hosts --json` | `all_done`, 27 of 27 tasks |
| `openspec validate a-policy-keeps-a-check-to-a-named-pool-of-hosts --strict` | valid, by the 1.14.3 that `devenv.nix` pins |
| `vale` on the five site pages the tasks name | 0 errors, 0 warnings, 89 suggestions |

Each test a task names is in the gate's log as passed. The Linux archives
and the site's archive were not built here.

`plugin-sluice:validate` prints `Validation failed (--strict treats
warnings as errors)` and passes: its one warning is a manifest that names
no version, which `plugins/validate.sh` allows, and this change does not
touch the manifest.

## Requirements and scenarios

Tests are in core:test, conformance:test (`peers.rs`, `verdicts.rs`) and
cli:test.

### check-places

| Requirement | Where it is met | Tests |
|---|---|---|
| The policy lists where a check may run in [runs_on] | `runs_on` in `policy.rs`, `Policy::runs_on`, `Rules::runs_on` | `reads_and_refuses_the_runs_on_table`; a pool of hosts in `a_checks_places_admit_a_signer` |
| A [runs_on] list that names no place sluice knows is refused | `runs_on` in `policy.rs` | `reads_and_refuses_the_runs_on_table` |
| A check may run only where every key that names it lets it | `Rules::places_of`, which reads `"hosts"` as holding each pool of hosts | `a_check_may_run_only_where_every_key_lets_it`; `a_checks_places_admit_a_signer` for "Every host, and one pool of them" |
| A required check left no place is refused | `no_check_left_no_place` | `a_required_check_left_no_place_is_refused` |
| A host claims a run only where its checks may run on it | `Sluice::may_claim`, by `Rules::may_run_on` and the signer this host signs as | `a_host_claims_no_run_its_checks_keep_off_hosts`; `a_check_kept_to_a_pool_of_hosts_runs_on_its_machine_alone`, for both new scenarios |
| A worktree's run holds only the checks that may run on its host | `SessionPlan::signer` and `SessionPlan::elsewhere` | `a_sessions_run_holds_the_checks_its_own_host_may_run`; `exec_leaves_out_a_check_its_gate_requires_only_on_another_system`; `exec_leaves_out_a_check_kept_to_a_pool_as_one_kept_to_another_system` |
| A pull request's head run holds only the checks its pool may run | `Rules::may_run_in_pool`, as before | `a_heads_run_holds_only_the_checks_its_pool_may_run`; `job_run_of_a_head_holds_only_the_checks_its_pool_may_run` |
| A policy that writes [place] is read as [runs_on] | `Policy::parse`; the warning is in `Policy::warnings`, which `sluice status` shows | `the_old_table_place_reads_as_runs_on_with_a_warning`, which reads one policy under both names as equal but for the warning; `sluices_own_policy_reads` |
| A follow-up run keeps the places of the run it follows | `placed_checks` in `step.rs`, read by the claim, the lead's count, `takeable` and a run's end; the landing reads the first run's checks | `a_follow_up_is_held_to_the_places_of_the_run_it_follows` |
| A pass counts only from a signer its check's places admit | `Rules::admits` in `verdict::read` and `unsigned_checks` | `a_pass_from_outside_the_pool_proves_no_replay`; `a_result_counts_only_from_a_signer_its_places_admit`; `a_landing_counts_no_pass_from_outside_a_checks_places` |

### run-claims

| Requirement | Where it is met | Tests |
|---|---|---|
| Runs go to standing hosts before pools | `launch_on_pools`, by `may_run_on` for this host and each sign of life's signer | `a_run_waits_for_a_pool_of_hosts_then_goes_to_the_pool_that_starts_jobs`; `a_run_kept_to_pools_goes_to_its_pool_at_once`; `a_run_goes_only_to_a_pool_its_checks_may_use`; `a_run_waits_the_pools_usual_start_while_the_box_is_full`; `a_run_no_pool_of_its_places_runs_reads_as_not_passed_at_the_time_limit` |
| The policy lists pools in order | `Policy::parse`, `pool_of_hosts` | `a_codebuild_pool_names_its_region_sign_project_and_runners`, and the policy tests of `runners` |
| A pool signs as its kind's signer | `POOL_SIGNERS` holds `("hosts", "ssh")` | `a_pool_signs_as_its_kinds_signer` |
| A pool of hosts is the hosts that sign as its signer | `pool_of_hosts`, `Rules::stands` | `a_pool_of_hosts_is_named_by_its_signer` |
| sluice starts no job for a pool of hosts | `Pool::starts_jobs`, asked by the submit's wake, `launch_on_pools`, `takeable` and `job_pool` | `a_pool_of_hosts_listed_first_is_sent_no_job` |
| A check kept to a pool of hosts waits for that pool's machines | `takeable` and the time limit of an open run | `a_run_kept_to_a_full_pool_of_hosts_waits_for_its_machine`; `a_run_kept_to_a_pool_with_no_live_machine_is_not_passed_at_the_time_limit` |

### The other four

| Spec, requirement | Where it is met | Tests |
|---|---|---|
| exec-checks, exec runs only the checks that may run on its host | `exec.rs`, by `SessionPlan::left_out` | `exec_leaves_out_the_checks_kept_to_pools`; `exec_leaves_out_a_check_kept_to_a_pool_of_other_hosts` |
| exec-checks, exec runs only the checks of its host's system | unchanged but for the table's name | `exec_leaves_out_a_check_its_gate_requires_only_on_another_system` |
| check-systems, a combination opens one run per system and place | `open_runs`, unchanged | `a_combination_opens_one_run_per_system_and_place` |
| run-signing, a replay says its key passed only where its check may not run | `why_unproven` in `verdict.rs`, after the signer and before the limits | `an_unproven_replay_says_why_by_its_key`; the log's line in `a_pass_from_outside_the_pool_proves_no_replay` |
| codebuild-pool, sluice pool check names a pool of hosts | `of_hosts` and `kept_untrusted` in `pool.rs` | `pool_check_names_a_pool_of_hosts`, all three scenarios |

## Design

The seven decisions are built as written. The records, signs of life and
events keep their shape. `.config/sluice.toml` is unchanged and still
writes `[place]`, as decision 6 has it. No source file outside the
parser, its tests and the pages that explain the old name says `[place]`;
the standing specs take the new name with the archive.
