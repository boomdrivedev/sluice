# Verify

The work on `change/a-branchs-gate-is-spelled-require-policy-and-approvers`
at 1485e222, cut from `bolt/sluice-gates-a-branch-by-require-policy-and-approvers`
at 480fd070, checked on 2026-12-12 against this change's proposal,
design, its five delta specs (branch-gate, host-caches, landing-beside,
obsolete-combinations, plugin-setup) and tasks.

**The work holds.** The whole checks pass. OpenSpec reads every task
done and the change valid. Each requirement and scenario of the delta
specs is met by the code and by the test or page the table below names,
and each test named passed.

## Checks

| Check | Result |
|---|---|
| `sluice exec bolt/sluice-gates-a-branch-by-require-policy-and-approvers` at 1485e222, the branch's gate, `#check-static` for the projects the change affects | passed: 3 of 3 tasks, `root:format` (565 files, none changed), `root:lint` and `nix:typecheck`; 3 results recorded under their keys for 1485e22; exit 0 |
| `openspec instructions apply --change a-branchs-gate-is-spelled-require-policy-and-approvers --json` | `"state": "all_done"`, 20 of 20 tasks complete |
| `openspec validate a-branchs-gate-is-spelled-require-policy-and-approvers --strict` | `Change 'a-branchs-gate-is-spelled-require-policy-and-approvers' is valid` |
| `sluice exec <base> -- cargo test -p sluice-seams -p sluice-fakes -p sluice-core -p sluice-conformance`, the proofs of tasks 1.1–1.3, 1.5, 2.1, 3.1–3.3, 4.1–4.3 and 5.1 | 732 tests passed in 38 suites, none failed; `--test approvals` 10 of 10, `--test beside` 15 of 15 |
| `sluice exec <base> -- cargo test -p sluice --lib words::tests::a_wait_for_an_approval_reads_as_its_head_and_approvers` (5.2) | 1 passed |
| `sluice exec <base> -- cargo test -p sluice --test cli a_submission_the_runner_could_not_check_is_taken_with_a_warning` (1.4) | 1 passed |
| `sluice exec <base> -- moon run plugin-sluice:validate` (1.6, 4.5) | `✔ Validation passed`, replayed from the cache under key c805089a; moon warned that it could not store the manifest's blob in the shared cache |
| `vale` over `reference/configuration.md`, `reference/commands.md` and the guides `github.md`, `pull-requests.md`, `walkthrough.md`, `parallel-and-batch.md` (1.7, 4.4, 5.3) | 0 errors, 0 warnings, 59 suggestions |
| `treefmt --ci docs/examples/README.md docs/examples/crew/.config/sluice.toml` (1.8) | 0 files changed |

## Requirements and scenarios

| Spec | Requirement | Scenario | Where it is met | Test |
|---|---|---|---|---|
| branch-gate | A branch's table names its required checks with require | Two checks on main | `RulesForm::require`, `Rules::require`; every reader of the old field reads `require` (`step.rs`, `ops.rs`, `session.rs`, `preview.rs`, the profiles) | `a_branchs_gate_names_its_required_checks_with_require`; the conformance suites, whose policies spell `require` |
| | | The line of a check | `Rules::require_lines` from each entry's span; `kept_out` in `ops.rs` reads them | `a_branchs_gate_names_its_required_checks_with_require`, `keeps_the_line_of_a_required_entry_on_one_line`, `keeps_the_line_of_each_entry_of_a_required_array_across_lines` |
| | A branch's policy is auto or manual | No policy written | `Promotion::Auto` by default; `awaiting_of` gives none for auto | `a_branchs_gate_reads_its_policy_and_approvers`; `an_auto_branch_reads_no_approval` |
| | | A value it may not take | `Policy::parse`: `[branches."main"] policy is "held"; it may be "auto" or "manual"` | `a_branchs_gate_reads_its_policy_and_approvers` |
| | A branch names its approvers with approvers | Approvers named | `Rules::approvers`; `awaiting_of` counts only those named | `a_branchs_gate_reads_its_policy_and_approvers`; `an_approval_counts_only_by_an_approver_of_the_gate`; conformance `an_approval_counts_only_by_an_approver_the_gate_names_or_any_where_it_names_none` |
| | | Approvers under auto | read into `Rules::approvers`, no warning; auto asks no approval | `a_branchs_gate_reads_its_policy_and_approvers`; `an_auto_branch_reads_no_approval` |
| | | An empty member id | `[branches."main"] approvers names an empty member id` | `a_branchs_gate_reads_its_policy_and_approvers` |
| | A table that writes required is read as require | A repository's file that writes required | `(None, Some(required))` arm pushes the warning; `Status::warnings` carries `Policy::warnings`, printed by `write_status` and in the JSON | `the_old_word_required_reads_as_require_with_a_warning`; `sluices_own_policy_reads`, which reads this repository's own file with that warning for `bolt/*` and `main` |
| | | Both keys | `(Some, Some)` arm refuses, naming the table, `require` and `required` | `the_old_word_required_reads_as_require_with_a_warning` |
| | A submission to a manual branch waits for an approval of its head | Approved after it was submitted | `order` puts what `awaiting` names in `awaiting_approval`, out of the chain and `waiting`, pinning nothing | `an_entry_awaiting_an_approval_holds_no_other`; conformance `a_submission_to_a_manual_branch_waits_untested_and_holds_no_other` |
| | | Its approval comes | the next round's `awaiting_approval` leaves it out; `order` places it by priority, then by submission | `an_approved_entry_joins_the_chain_at_its_place`; conformance `once_its_head_is_approved_a_waiting_submission_is_tested_and_lands` |
| | | A submission that sets the policy to auto | `decide` reads the gate with `rules_at(branch, tip)`, the branch's revision | conformance `a_submission_that_sets_the_policy_to_auto_waits_under_the_gate_it_changes` |
| | An approval counts only for the head it names and an approver of the gate | An approval of an earlier head | `awaiting_of` asks for the submission's own head | `an_approval_of_another_head_counts_for_nothing`; conformance `an_approval_of_an_earlier_head_counts_for_nothing` |
| | | An approver the gate does not name | `rules.approvers.contains(a)` | `an_approval_counts_only_by_an_approver_of_the_gate`; conformance `an_approval_counts_only_by_an_approver_the_gate_names_or_any_where_it_names_none` |
| | | No approvers named | `rules.approvers.is_empty()` counts any approver | the same two tests |
| | The gate counts the approvals at each round | An approver removed | `decide` reads `awaiting_approval` each round; `drop_withdrawn` drops a combination holding one it names | conformance `an_approver_the_branch_no_longer_names_lets_nothing_through` |
| | Approvals that cannot be read hold the manual branch's round | A read that fails | `Decided::Unapproved` returns before `drop_withdrawn` and any run read, writing nothing; `Status::approvals_unread` | conformance `approvals_that_cannot_be_read_hold_the_manual_branchs_round_alone`, which also lands `bolt/a` meanwhile |
| | A host that reads no approvals says so | The host reads no approvals | `NoApprovals` fails each read with `this host reads no approvals`; the binding in `profiles/mod.rs` gives it to every process | `no_approvals_reads_none_and_says_so`; conformance `a_host_that_reads_no_approvals_holds_every_submission_to_a_manual_branch` |
| | The status says which head waits for an approval and by whom | A waiting submission's row | `Status::awaiting_approval` (`AwaitingApproval { submission, artifact, approvers }`); `words::awaiting_approval`; `status_json` | `status_says_which_head_waits_for_an_approval`; `a_wait_for_an_approval_reads_as_its_head_and_approvers` |
| | An auto branch reads no approval | An auto branch on a host that reads no approvals | `awaiting_of` returns before asking; `status_json` writes neither field when empty | `an_auto_branch_reads_no_approval`; `status_says_which_head_waits_for_an_approval` (its `bolt/a` half) |
| host-caches | A test the policy marks cold is given no cache | A cold test under moon; A run with no cold test; A cold command | unchanged behavior; `cold_tests`' refusal says `named as require names them`; the configuration page's `cold` row | `a_cold_that_is_no_list_is_refused` in `profiles/moon.rs`; `a_cold_test_gets_no_cache` and `a_cold_command_gets_no_cache` are unchanged by this change |
| landing-beside | Work lands beside a manual branch only once approved | Docs on a manual branch with no approval; once approved | `choose_beside` neither reads nor lands what `awaiting` names | conformance `docs_land_beside_a_manual_branch_only_once_approved` |
| obsolete-combinations | A combination holding a submission that waits for an approval is obsolete | Its approval no longer counts | `drop_withdrawn` with `awaiting`, before any run is read | conformance `a_combination_holding_a_submission_whose_approval_no_longer_counts_is_dropped_unread` |
| plugin-setup | The example policies read | The examples parse; An example teaches a branch with no check; An example spells the old word | the four examples spell `require`; the test asserts no warning, naming the example and the warning | `the_plugins_example_policies_read`, `guarding_reads_the_examples_as_parse_does` |
| | The setup reads the policy back in plain words | Two patterns under moon; The command runner | `read-back.md` reads `require` | `plugin-sluice:validate` |
| | The read-back says when the checks need moon | moon is not installed; Required checks under the command runner | `read-back.md`, `profiles/*.md` | `plugin-sluice:validate` |
| | The read-back warns when a branch runs no check | A branch with no required; A tag no task carries | `read-back.md` "no `require`, or `require = []`" | `plugin-sluice:validate` |
| | The read-back says when a branch waits for an approval | A manual branch; The old word | `read-back.md` "Approvals" and "The old word `required`" | `plugin-sluice:validate` |

## Observations

None of these holds the change back.

- With one approver, `sluice status` says `by member-7f3a` where the
  requirement's form reads `by one of <approvers>`. The spec's scenario
  names two, and its line holds word for word. The commands page says
  the one-approver form.
- A round whose approvals cannot be read returns `Step::Stepped` with
  nothing performed, not even the releases and outbox a held round
  performs. Design D4 says such a round "starts, drops, lands and writes
  nothing on the branch", and this reads it so.
- Three files outside the tasks still write `required`: `e2e/e2e.sh`
  (the walkthrough's policy, which the guide now spells `require`),
  `plugins/screenshots-scene.sh` and `docs/plans/phase-1-integrations.md`.
  Each reads, the scripts with the old word's warning, and neither
  script asserts on a warning. The proposal leaves this repository's
  own files to a chore once every host reads `require`, and these can
  go with it.
