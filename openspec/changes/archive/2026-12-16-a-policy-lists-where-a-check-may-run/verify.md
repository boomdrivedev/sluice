# Verify: a-policy-lists-where-a-check-may-run

Verified on `change/a-policy-lists-where-a-check-may-run` at `6047b5396`,
cut from `bolt/sluice-runs-a-pool-by-its-own-action` (at `26287f1`).

**Verdict: the checks pass and the work holds. The change is ready to archive.**

## The gate's checks

`sluice exec bolt/sluice-runs-a-pool-by-its-own-action`, run once, with no
command, on the branch as it stands. It ran the checks that the
worktree's own changes affect since `26287f1`:

| Task | Outcome |
|---|---|
| `root:format` | passed |
| `root:lint` | passed |
| `root:fence` | passed |
| `nix:typecheck` | passed |
| `core:count` | passed |
| `cli:count` | passed (31 tests run, 31 passed) |

`passed: 6 tasks`, `recorded 6 results under their keys for 6047b53`,
exit 0.

## OpenSpec

- `openspec instructions apply --change a-policy-lists-where-a-check-may-run --json`:
  21 of 21 tasks complete, state `all_done`.
- `openspec validate a-policy-lists-where-a-check-may-run --strict`:
  `Change 'a-policy-lists-where-a-check-may-run' is valid`.

## Tasks against the work

Each task's verifying test is in the tree, under the name the task gives:

| Task | Test or check | Where |
|---|---|---|
| 1.1 | `reads_and_refuses_the_place_table` | `crates/sluice-core/src/policy.rs` |
| 1.2 | `a_check_may_run_only_where_every_key_lets_it` | `crates/sluice-core/src/policy.rs` |
| 1.3 | `a_required_check_left_no_place_is_refused` | `crates/sluice-core/src/policy.rs` |
| 1.4 | `sluices_own_policy_reads`, unchanged | `crates/sluice-core/src/policy.rs` |
| 1.5 | `[place]` section and the `[systems]` change | `site/src/content/docs/reference/configuration.md` |
| 1.6 | `every_policy_key_is_named_in_the_setup_references` | `crates/sluice/tests/plugin_docs.rs` |
| 2.1 | `a_combination_opens_one_run_per_system_and_place` | `crates/sluice-core/src/step.rs` |
| 3.1 | `a_host_claims_no_run_its_checks_keep_off_hosts` | `crates/sluice-conformance/tests/peers.rs` |
| 3.2 | `a_run_kept_to_pools_goes_to_its_pool_at_once` | `crates/sluice-conformance/tests/peers.rs` |
| 3.3 | `a_run_goes_only_to_a_pool_its_checks_may_use` | `crates/sluice-conformance/tests/peers.rs` |
| 3.4 | `a_run_no_pool_of_its_places_runs_reads_as_not_passed_at_the_time_limit` | `crates/sluice-conformance/tests/verdicts.rs` |
| 3.5 | `s41_a_box_with_room_comes_before_the_pool`, unchanged | `crates/sluice-conformance/tests/peers.rs` |
| 3.6 | "When a pool takes a run" and "Choosing systems per check" | `site/src/content/docs/guides/` |
| 4.1 | `a_sessions_run_holds_only_the_checks_that_may_run_on_hosts` | `crates/sluice-core/src/session.rs` |
| 4.2 | `exec_leaves_out_the_checks_kept_to_pools` | `crates/sluice/tests/cli.rs` |
| 4.3 | `a_heads_run_holds_only_the_checks_its_pool_may_run` | `crates/sluice-conformance/tests/peers.rs` |
| 4.4 | `job_run_of_a_head_holds_only_the_checks_its_pool_may_run` | `crates/sluice/tests/cli.rs` |
| 4.5 | `sluice exec` and `sluice job run` | `site/src/content/docs/reference/commands.md` |
| 4.6 | `every_command_is_named_in_the_skills` | `crates/sluice/tests/plugin_docs.rs` |
| 5.1, 5.2 | `boom accept --waiting` | Boom, below |

`boom accept --waiting` lists six versions as proposed under the cause
`a-policy-lists-where-a-check-may-run@45e88444965b`:

- `a-check-runs-only-where-every-key-naming-it-lets-it@674d76f8ffcf`
- `a-costs-key-names-a-check-as-the-run-holds-it@9c389198a576`
- `a-combination-opens-one-run-per-system-and-place@09e93069989f`
- `a-pull-requests-head-run-holds-only-the-checks-its-pool-may-run@0eb233ce9060`
- `a-branchs-gate-is-its-policys@644db2454dbc` (task 5.2)
- `work-with-no-gate-run-at-its-head-runs-the-gate-before-the-queue@93a808b0704c` (task 5.2)

## Requirements and scenarios against the work

### check-places

- **The policy lists where a check may run in [place].** `Policy::parse`
  reads `[place]` after `[pools]` into `CheckPlace` lists and copies them
  onto each branch's `Rules`. Keys match through `names`, the same
  matcher `[costs]` uses. The order of a list decides nothing:
  `places_of` gives a set. "The archives in a pool" and "No [place]" are
  asserted in `reads_and_refuses_the_place_table`.
- **A [place] list that names no place sluice knows is refused.**
  `place()` refuses a value that is not a list, an empty list, a name
  that is not a string, a name that is neither `"hosts"` nor a pool
  (the message lists the policy's pools), a name given twice, an empty
  key, and `"hosts"` where `[pools.hosts]` exists. Each message names
  `[place]` and the key. The three scenarios are asserted word by word.
- **A check may run only where every key that names it lets it.**
  `places_of` intersects the lists of every key that names the check.
  It gives `None` where no key names the check. `run_places` intersects
  over a run's checks. "Two keys" and "A task under a tag" are asserted
  in `a_check_may_run_only_where_every_key_lets_it`.
- **A required check left no place is refused.**
  `no_check_left_no_place` refuses a branch for an empty intersection.
  The message names the branch pattern, the check and each key with its
  list. "No place in common" is asserted.
- **A host claims a run only where its checks may run on hosts.**
  `may_claim` requires `may_run_on_hosts`, whatever the host's room.
  `claimable`, `note_declined` and `takeable`'s own branch go through
  `may_claim`. Both scenarios are asserted in
  `a_host_claims_no_run_its_checks_keep_off_hosts`, whether the box
  leads the branch or another host does.
- **A pull request's head run holds only the checks its pool may run.**
  `start_head` takes the pool and filters `require` by `may_run_in_pool`.
  The cost covers only those checks. A gate with no such check is
  `Started::NotRun`. `sluice job run --head` passes the pool that
  `pool_on_github` finds. The scenario is asserted in
  `a_heads_run_holds_only_the_checks_its_pool_may_run`. Its CLI path is
  asserted in `job_run_of_a_head_holds_only_the_checks_its_pool_may_run`.

### check-systems

- **A combination opens one run per system and place.** `open_runs`
  groups the required checks by `places_of`. The group of unplaced
  checks (`None`) sorts first. `runs_by_system` then splits each group
  by system, as before. A policy with no `[place]` has one group, so it
  opens the runs it opened before. "Runs of one combination" and "Two
  places on one system" are asserted in
  `a_combination_opens_one_run_per_system_and_place`.
- **Every result records its system**, and **A host names its system
  alike on every result**: the delta splits the existing requirement,
  with no change in meaning. The two scenarios cite the existing tests
  `a_pass_a_worktrees_run_signs_proves_the_gates_replay_on_its_system`
  and `a_signed_pass_on_no_system_proves_no_replay_on_a_named_one`. Both
  tests are in `crates/sluice-conformance/tests/peers.rs`.

### run-claims

- **Runs go to standing hosts before pools.** In `launch_on_pools`, the
  rooms of this host and of each live host count only where
  `may_run_on_hosts`. The pool chosen is the first that has a runner of
  the run's system and a trusted signer, and that passes
  `may_run_in_pool`. `takeable` uses the same rule for pools, and
  returns false before it counts live hosts for a run kept to pools.
  "The box has room" (S41, unchanged), "Checks that may run only in
  pools" (90-second usual start, started at the first round), "A pool
  the run's checks may not use" and "No pool where the checks may run
  has a runner" (ends with no outcome at `timeout`, nobody blamed) are
  each asserted in their tests.

### exec-checks

- **exec runs only the checks that may run on hosts.**
  `SessionPlan::on_hosts` gives the run's `required` and its cost.
  `SessionPlan::left_out` gives each check whose places do not include
  `hosts`. `sluice exec` prints
  `left out: <check> runs only in <places>` before the opening line and
  gives `left_out` in `--json`. Where every required check is left out,
  it runs nothing and exits `LANDED` (0). A check left out is not in
  `required`, so it is neither run nor replayed, and it adds nothing to
  the cost. The three scenarios are asserted in
  `exec_leaves_out_the_checks_kept_to_pools`.

## Docs

The configuration reference has a `[place]` section after
`[pools."<name>"]`. The `[systems]` section no longer gives a second
name for one system, and it points to `[place]`. The pools and executors
guides, the commands reference, the `setting-up-sluice` skill and the
`using-sluice` skill's `references/exec.md` each say what their task
asks for.

## Findings

None that block the archive.
