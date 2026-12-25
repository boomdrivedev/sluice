# Verify

The change `sluices-release-rules-refuse-only-what-a-change-breaks`, on its
branch at `d50ad174b`, against
`bolt/sluice-reads-its-own-settings-in-each-tree` at `3f182c19f`. Verified
2026-12-25.

The checks pass and the work holds.

## The checks

`sluice exec bolt/sluice-reads-its-own-settings-in-each-tree`, with no
command after it, ran once on the committed tree and ended with exit 0:
23 tasks passed, 14 of them replayed from an earlier pass on the same
inputs. None was red. `root:lint`, red in the last whole gate and mended in
`e699108a0`, ran anew and passed.

| Task | Result | Tests |
|---|---|---|
| `cli:test` | passed, ran | 1818 passed |
| `cli:count` | passed, ran | 31 passed |
| `cli:aws` | passed, ran | 2 passed |
| `nix:typecheck` | passed, ran | |
| `root:changes` | passed, ran | |
| `root:commits` | passed, ran | |
| `root:fence` | passed, ran | 9 passed |
| `root:format` | passed, ran | |
| `root:lint` | passed, ran | |
| `conformance:test` | passed, replayed | 635 passed |
| `core:test` | passed, replayed | 388 passed |
| `core:count` | passed, replayed | 12 passed |
| `fakes:test` | passed, replayed | 29 passed |
| `forge:test` | passed, replayed | 2 passed |
| `forge-fake:test` | passed, replayed | 9 passed |
| `seams:test` | passed, replayed | 10 passed |
| `setup:test` | passed, replayed | 10 passed |
| `store:test` | passed, replayed | 114 passed, 1 skipped |
| `nix:test` | passed, replayed | |
| `plugin-sluice:validate` | passed, replayed | |
| `root:licenses` | passed, replayed | |
| `root:release` | passed, replayed | |
| `root:release-cases` | passed, replayed | |

Left out by the gate, since they run only in the pool `forge`:
`cli:dist-x86_64-linux`, `cli:dist-aarch64-linux`,
`cli:dist-aarch64-darwin` and `site:archive`.

The gate does not run the tests of `end_to_end`, and this stage did not run
them. Task 7.1 records the build's own run of them. The planner names three
that fail on `main` too, and nothing was mended for them:
`remote::the_records_on_a_remote_against_real_git`,
`resident::a_status_is_read_from_the_host_process` and
`commands::exec::sluice_exec_runs_a_sessions_checks_in_sluice_host`.

## OpenSpec

By OpenSpec 1.14.3, the release `devenv.nix` pins:

- `openspec instructions apply --json` reads 38 of 38 tasks done, state
  `all_done`.
- `openspec validate --strict` says the change is valid, with exit 0.

## The code, read by a second reader

- A head that brings a fault is refused at the submit, whatever revision it
  was cut from. `check_settings` in `crates/sluice-core/src/ops.rs` alone
  gives a `cut_from`, and a fault passes by it only where the file, or the
  gate, check and system, is what that revision holds. A file edited and
  left broken, and the old text written back once the branch was taken in,
  are both refused.
- What the queue makes of a head is judged beside the current revisions
  alone. Every other caller of `settings_at` passes no `cut_from`: the
  round, the start of a run, the landing beside the queue, the run ended
  with no job and the refused dispatch. The kept readings are keyed by it,
  so a round never takes a submit's.
- A branch whose own policy does not parse is still refused alone, as
  `a-branch-that-cannot-be-read-is-refused-alone@c8d236d40181` has it. No
  round runs, its status is refused with the fault, and queued work is
  blamed for nothing.
- A merge base that cannot be read is logged at debug and counts for
  nothing, so it stops no submit. So does a followed branch that the host
  cannot find or does not hold.

One limit, which is no fault of the work: where the merge base is found but
a file at that revision cannot be read from the repository's objects, the
submit ends with that error. The head descends from that revision, so this
takes a damaged repository.

## Requirements

Read against the code and its tests, with no requirement or scenario found
unmet. Each test named here passed in the gate above.

- "sluice reads no workflow but its own and a pool's" and "The settings
  check judges sluice's own rules alone": `Held::of` in
  `crates/sluice/src/profiles/github/readable.rs`, held by
  `only_the_workflows_sluice_writes_are_read` and
  `the_settings_check_opens_sluices_files_alone`. The reading of steps,
  `steps.rs`, is gone, with `names_in` and the crate's own `shlex`.
- "A tree is compared with what has landed": `settings_at` in
  `crates/sluice-core/src/lib.rs` and `cut_from` in `ops.rs`, held by
  `a_reading_is_made_again_once_a_landed_revision_moves`,
  `a_submit_is_read_beside_the_revision_its_head_was_cut_from`,
  `work_cut_before_a_landing_is_refused_for_nothing_it_left_alone` and
  `work_cut_before_a_landing_opens_its_request`.
- "A workflow of sluice's is refused only where a change touches it":
  `form_of` in `readable.rs` and `beside` in `workflows.rs`, held by
  `a_workflow_is_refused_only_where_a_change_touches_it`,
  `a_file_is_the_landed_one_but_for_the_repositorys_own`,
  `a_take_of_a_landed_workflow_blames_nobody` and
  `a_refused_workflow_never_lands_beside`.
- "The refusal of a workflow says what judged it and what mends it", "The
  pool's two workflows are what sluice init actions writes" and "A workflow
  of sluice's name with no pool is held to the same form": `form_of`,
  `off_form` and `left` in `readable.rs`, held by
  `the_two_workflows_are_what_init_actions_writes` and
  `a_submit_refused_by_a_release_rule_names_the_rule`.
- "A pool's workflow the branch holds broken blames no one" and "A pool's
  workflow can take a run": `refusals` and `of_a_pool` in `readable.rs`,
  held by `a_pools_workflow_the_branch_holds_broken_blames_no_one`,
  `a_pools_workflow_is_refused_for_each_thing_a_round_needs` and
  `a_landed_workflow_blames_no_change_of_another_file`.
- "A gap in a gate's trust that has landed blames no one", "A check may name
  a pool that only some branches trust" and "A signer the gate trusts can
  give each required check": `gaps`, `untrusted` and `could_give` in
  `crates/sluice-core/src/settings.rs`, held by
  `a_landed_gap_blames_no_one`,
  `a_landed_gap_blames_no_change_of_another_line`,
  `a_check_may_name_a_pool_only_some_branches_trust` and
  `a_pool_of_hosts_is_read_by_what_its_signer_may_claim`.
- "Only a fault the branch holds now makes its work wait": `part_refusals`
  in `crates/sluice-core/src/step/settings_check.rs`, which reads the
  branch's tip alone, held by
  `only_a_fault_the_branch_holds_now_makes_work_wait`.
- "A refusal of a release rule names the rule": `past_rules` in
  `settings.rs` and `SettingsRefusal` in `crates/sluice-seams/src/lib.rs`,
  held by `a_submit_refused_by_a_release_rule_names_the_rule`,
  `a_blamed_release_rule_is_reported_with_its_name` and
  `a_pools_job_leaves_the_release_rules_to_the_hosts`.
- The three removed requirements: no code, test or page of theirs is left.
