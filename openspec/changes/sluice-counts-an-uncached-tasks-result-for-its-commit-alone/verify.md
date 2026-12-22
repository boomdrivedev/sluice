# Verify

Verified at `e6e426a`, against `bolt/sluice-counts-a-pull-requests-signed-run`
at `b45b4b8`. The checks pass and the code does what the change says. The
change itself no longer matches the accepted claims, so it is not archived
and goes back to its apply stage.

## Checks

`sluice exec bolt/sluice-counts-a-pull-requests-signed-run`, with no
command, passed: 17 tasks, 17 results recorded for `e6e426a`. One earlier
call was made from the change's folder. sluice refused it before any check
ran, as that folder is not a repository's root.

## OpenSpec

Run with the repository's pinned OpenSpec, 1.14.3.

- `openspec instructions apply --json`: `all_done`, 18 of 18 tasks.
- `openspec validate --strict`: the change is valid.

## Requirements

Each test below passed in the run of the checks.

| Requirement | Finding |
|---|---|
| run-outcome: a result counts for its commit alone | Met. `verdict::read` filters by commit where it gathers results. The scenarios' tests and `s7_a_flaky_key_reads_as_the_bolt_policy_says` pass |
| run-outcome: a pass is taken for no other commit | Met as written. Its two scenarios of a pull request's head must go (finding 1). The missing result and the worktree's run hold |
| run-signing: a landing takes no result from another commit | Met. `unsigned_checks` reads the names from every end of the run and its follow-ups |
| run-signing: a replay says so | Met. The why stands second, in the code and in `reference/state.md` |
| failed-dependency: weighed under the dependency's key | Met. Dependencies go through the same filter |
| moon-runner: the report names the tasks | Met, for moon and for the command runner |
| worktree-last-result: not reused | Met |

Vale is not on the path outside the development shell and was not run by
itself here. The gate's `root:lint` passed.

## Findings

### 1. The change still counts a pull request's head among its cases

The person accepted that a pull request's own run counts for no merge, and
that sluice neither signs nor records one
(`a-pull-requests-head-run-counts-for-no-merge@44a73a522223`). The change
still describes a head's signed and recorded result. To take out:

- `proposal.md`: "a pull request's head among them" under What Changes,
  and the item under Out of scope on what a head has signed and recorded.
- `design.md`: "or a pull request's head" in Context. Decisions 1 and 6
  also lean on the change
  `sluice-records-the-signed-run-of-a-pull-requests-head`. State
  `never_cached` and the fake as this change's own.
- `specs/run-outcome/spec.md`: the scenarios "A head that passed" and "A
  head that failed". In the requirement above them, "a pull request's head
  and", and the sentence on a fail recorded on such a head. A worktree's
  head stays.
- `tasks.md`: task 4.4, and the introduction's paragraph on that other
  change.
- `crates/sluice-conformance/tests/peers.rs`: the test
  `a_heads_result_of_a_never_cached_check_counts_for_the_head_alone`, and
  the imports that it alone uses.

### 2. The change cites an amended version of its rule

The rule is now
`a-never-cached-tasks-result-counts-for-the-revision-it-ran-on@5ef2c0fd8f59`.
`@600c4f3747d4` is cited in `proposal.md`, `design.md`,
`specs/run-outcome/spec.md`, `specs/run-signing/spec.md` and the comments
of two tests in `crates/sluice-conformance/tests/verdicts.rs`. The code
meets the new version as it stands.
