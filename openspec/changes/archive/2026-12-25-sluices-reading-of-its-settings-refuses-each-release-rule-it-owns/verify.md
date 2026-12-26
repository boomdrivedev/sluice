# Verify

The change `sluices-reading-of-its-settings-refuses-each-release-rule-it-owns`,
on its branch at `67e6d1016`, which holds
`bolt/sluice-reads-its-own-settings-in-each-tree` at `b749ce94b`, the bolt's
head. Verified 2026-12-25.

The checks pass and the work holds.

## The checks

`sluice exec bolt/sluice-reads-its-own-settings-in-each-tree` ran once and
ended with exit 0: 23 tasks passed, 22 of them replayed. Among them:

- `seams:test`: 10 passed.
- `core:test`: 384 passed.
- `conformance:test`: 630 passed.
- `cli:test`: 1818 passed.
- `store:test`: 114 passed, 1 skipped.
- `root:format`, `root:lint`, `nix:typecheck`, `root:licenses`,
  `root:changes`, `root:commits`, `root:release` and `root:release-cases`
  passed.

## OpenSpec

By OpenSpec 1.14.3, the release `devenv.nix` pins:

- `openspec instructions apply --json` reads 32 of 32 tasks done, state
  `all_done`.
- `openspec validate --strict` says the change is valid, with exit 0.

## Requirements

Read against the code and its tests, with no requirement or scenario found
unmet. Each test named here passed in the run above.

- "A pool's workflow can take a run": `of_a_pool` in
  `crates/sluice/src/profiles/github/readable.rs`, held by
  `a_pools_workflow_is_refused_for_each_thing_a_round_needs`.
- "Each workflow of a tree can be read" and "No workflow runs a check by
  steps of its own": `refusals` in `readable.rs` and the table in
  `steps.rs`, held by `each_workflow_is_read_for_a_check_of_its_own`,
  `a_step_that_runs_a_check_is_known_by_its_command`,
  `each_runner_names_what_starts_its_checks`,
  `the_guide_lists_each_command_that_runs_a_check` and
  `a_workflow_with_a_check_of_its_own_never_lands_beside`.
- "The pool's two workflows are what sluice init actions writes" and "A
  workflow of sluice's name with no pool is held to the same form":
  `pool_of` and `Pool::files` in `workflows.rs`, held by
  `the_two_workflows_are_what_init_actions_writes`.
- "A gate trusts the signer of each pool its checks are sent to" and "A
  signer the gate trusts can give each required check": `untrusted` and
  `could_give` in `crates/sluice-core/src/settings.rs`, held by
  `a_gate_trusts_the_signer_of_each_pool_its_checks_are_sent_to`,
  `a_signer_the_gate_trusts_can_give_each_required_check`,
  `a_pool_of_hosts_is_read_by_what_its_signer_may_claim` and
  `a_gate_that_does_not_trust_its_pool_blames_its_submission`.
- "A refusal of a release rule names the rule": `SettingsRefusal` in
  `crates/sluice-seams/src/lib.rs` and `settings_mend` in `words.rs`, held
  by `a_refusal_ends_with_its_rule`,
  `a_submit_refused_by_a_release_rule_names_the_rule` and
  `a_blamed_release_rule_is_reported_with_its_name`. That a pool's job
  refuses no tree by such a rule is `SettingsRead::past_rules`, held by
  `a_pools_job_leaves_the_release_rules_to_the_hosts`.
- "The settings check judges sluice's own rules alone": held by
  `the_settings_check_opens_sluices_files_alone`, and on this repository's
  own files by `this_repositorys_own_workflows_are_read`.

This repository's workflows and `.config/sluice.toml` are the bolt's byte
for byte.

## Not run here

- The tests of `end_to_end`, some of whose worlds task 5.4 covers, are in
  the slow tier and in no gate. Whether they pass under the new refusals is
  not shown.
- The `vale` checks of the documentation tasks (2.5, 3.5, 4.3, 6.5 and 6.6)
  are in no task of this gate.

## Before a host takes this version

No setting turns the check off, so a repository whose workflows run a check
by a step lands nothing once its hosts run this sluice. The design's
Migration Plan has each served repository looked through first.
