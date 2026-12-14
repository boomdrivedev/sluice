# Verify: a-branchs-gate-counts-the-approvals-it-asks-for

Verified on `change/a-branchs-gate-counts-the-approvals-it-asks-for` at
`4f6b891`, cut from `bolt/a-gate-counts-the-approvals-it-asks-for` at
`eb7444615`.

## Checks

`sluice exec bolt/a-gate-counts-the-approvals-it-asks-for`, run once,
exited 0: `passed: 6 tasks`, `recorded 6 results under their keys for
4f6b891`. The tasks the repository named for what the head touched:

| task | outcome |
|---|---|
| `root:fence` | passed |
| `root:format` | passed |
| `root:lint` | passed |
| `nix:typecheck` | passed |
| `core:count` | passed |
| `cli:count` | passed (29 run, 29 passed, 1 leaky, 900 skipped) |

## OpenSpec

- `openspec instructions apply --change a-branchs-gate-counts-the-approvals-it-asks-for --json`:
  state `all_done`, 10 of 10 tasks complete.
- `openspec validate a-branchs-gate-counts-the-approvals-it-asks-for --strict`:
  `Change 'a-branchs-gate-counts-the-approvals-it-asks-for' is valid`.

## Tasks against the work

| task | where it is done |
|---|---|
| 1.1 | `crates/sluice-core/src/policy.rs`: `RulesForm.approvals`, `Rules.approvals` (1 by default), the three refusals in D1's order with D1's words, distinct ids counted; `Rules` cites `a-manual-gate-asks-for-a-number-of-approvals-one-unless-set@882eb460356b`; test `a_branchs_gate_reads_its_number_of_approvals`. |
| 1.2 | `plugins/sluice/skills/setting-up-sluice/references/read-back.md` `## Approvals`: "by two of member-7f3a, member-91c2 and member-c044", "by two members of the drive", the one-approval line kept. |
| 2.1 | `crates/sluice-core/src/approvals.rs`: `awaiting_of` and `awaiting_approval` return `BTreeMap<u64, Vec<String>>`, counted approvers a sorted set; `step.rs` and the forecast in `ops.rs` take the keys; test `a_gate_counts_one_approval_from_each_approver_up_to_its_number`, named and unnamed approvers. |
| 2.2 | `crates/sluice-conformance/tests/approvals.rs`: `a_submission_lands_once_the_approvals_its_gate_asks_for_name_its_head`, citing `…@882eb460356b`. |
| 2.3 | same file: `the_number_raised_drops_a_combination_with_fewer_approvals` and `the_number_lowered_by_a_submission_holds_it_under_the_number_it_changes`, each citing `a-branchs-gate-is-read-from-its-current-revision@69972742d595`. |
| 2.4 | same file: `work_beside_a_branch_that_asks_for_two_lands_once_two_approve`. |
| 2.5 | `site/src/content/docs/reference/configuration.md`: `### approvals` after `### approvers` as D5 writes it; the `"manual"` row and prose; `### approvers` bounds `approvals`. The `#branchespatternpull_requests` anchor exists and is linked from `commands.md` too. |
| 3.1 | `crates/sluice-core/src/ops.rs`: `AwaitingApproval.approvals` and `.approved_by`, empty where unread; `status_says_which_head_waits_for_an_approval` updated; new `status_gives_the_approvals_a_head_has_and_the_number_it_asks_for`. |
| 3.2 | `crates/sluice/src/words.rs`: `awaiting_approval` keeps the one-approval line, writes D4's line otherwise; tests `a_wait_for_more_than_one_approval_reads_as_what_it_has_and_what_it_waits_for` and the JSON in `a_wait_for_an_approval_reads_as_its_head_and_approvers`. |
| 3.3 | `site/src/content/docs/reference/commands.md` `## A submission waiting for an approval`: the two-approval lines with one and none counted, and the JSON's `approvals` and `approved_by`. |

## Requirements and scenarios against the work

Each scenario is held by the test named, read against the scenario's
words in this stage. The gate's six tasks ran the tests its selection
chose; the conformance suite in `crates/sluice-conformance` was not
among them, and this stage ran no wider suite.

### branch-gate

| requirement / scenario | held by |
|---|---|
| A branch names the number…: Two of three approvers | `policy::tests::a_branchs_gate_reads_its_number_of_approvals`; conformance `a_submission_lands_once_the_approvals_its_gate_asks_for_name_its_head` |
| No number set | `a_branchs_gate_reads_its_number_of_approvals` (reads 1, no warning); the existing one-approval conformance tests |
| A number less than one | `a_branchs_gate_reads_its_number_of_approvals` (`approvals is 0; it must be at least 1`) |
| Larger than the approvers named: Three of two | same test (`approvals is 3, more than the 2 approvers it names`) |
| An approver named twice | same test (`approvals is 2, more than the 1 approver it names`) |
| Any member of the drive | same test (reads 3 with no approvers); conformance test's third part, landing after three members |
| On an auto branch: Approvals under auto | same test, D1's words |
| Approvals with no policy written | same test, `[branches."bolt/*"]` |
| The status says how many…: One of two, None yet, Any member of the drive | `words::tests::a_wait_for_more_than_one_approval_reads_as_what_it_has_and_what_it_waits_for`, each line verbatim |
| Waits for an approval of its head: Approved after it was submitted, Its approval comes, A submission that sets the policy to auto | conformance `a_submission_to_a_manual_branch_waits_untested_and_holds_no_other`, `once_its_head_is_approved_a_waiting_submission_is_tested_and_lands`, `a_submission_that_sets_the_policy_to_auto_waits_under_the_gate_it_changes` |
| Its second approval comes | conformance `a_submission_lands_once_…`, second part |
| A submission that lowers the number | conformance `the_number_lowered_by_a_submission_holds_it_under_the_number_it_changes` |
| An approval counts only…: earlier head, approver not named, no approvers named | conformance `an_approval_of_an_earlier_head_counts_for_nothing`, `an_approval_counts_only_by_an_approver_the_gate_names_or_any_where_it_names_none`; `approvals::tests`, updated to the map |
| One approver twice | `approvals::tests::a_gate_counts_one_approval_from_each_approver_up_to_its_number`; conformance `a_submission_lands_once_…`, first part |
| Counts at each round: An approver removed | conformance `an_approver_the_branch_no_longer_names_lets_nothing_through` |
| The number raised | conformance `the_number_raised_drops_a_combination_with_fewer_approvals` |
| Which head waits and by whom: A waiting submission's row | `words::tests::a_wait_for_an_approval_reads_as_its_head_and_approvers` (`approvals: 1`, `approved_by: []`); `ops::tests::status_says_which_head_waits_for_an_approval` |
| A waiting submission's JSON with one of two | same words test (`approvals` 2, `approved_by` `["member-91c2"]`); `ops::tests::status_gives_the_approvals_a_head_has_and_the_number_it_asks_for` |

### landing-beside

| scenario | held by |
|---|---|
| Docs on a manual branch with no approval; once approved | conformance `docs_land_beside_a_manual_branch_only_once_approved` |
| Docs on a branch that asks for two approvals | conformance `work_beside_a_branch_that_asks_for_two_lands_once_two_approve` |

### obsolete-combinations

| scenario | held by |
|---|---|
| Its approval no longer counts | conformance `a_combination_holding_a_submission_whose_approval_no_longer_counts_is_dropped_unread` |
| The gate asks for more approvals than it has | conformance `the_number_raised_drops_a_combination_with_fewer_approvals`: no run read, no candidate holds it, it waits, then lands on a second approval |

### plugin-setup

| scenario | held by |
|---|---|
| A manual branch; The old word | `read-back.md`, unchanged lines |
| A manual branch that asks for two approvals | `read-back.md` `## Approvals`, the new paragraph and its example |

## Findings

None. The work meets every task, requirement and scenario of the
change, and the checks the repository named for its head pass.
