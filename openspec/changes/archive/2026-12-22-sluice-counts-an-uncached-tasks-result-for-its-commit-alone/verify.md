# Verify

Verified at `4218bb8`, against `bolt/sluice-counts-a-pull-requests-signed-run`
at `b45b4b8`. The checks pass, OpenSpec takes the change, and the work
meets each requirement. Nothing is left for the apply stage.

## Checks

`sluice exec bolt/sluice-counts-a-pull-requests-signed-run`, with no
command, ran once and passed: 17 tasks, 10 of them replayed, and 7 results
recorded for `4218bb8`. It left out `cli:dist-x86_64-linux`,
`cli:dist-aarch64-linux` and `site:archive`, which run only in forge.

## OpenSpec

Run with the repository's pinned OpenSpec, 1.14.3.

- `openspec instructions apply --json`: `all_done`, 17 of 17 tasks.
- `openspec validate --strict`: the change is valid.

## Requirements

Each test that the specs name for the change exists, and passes in the
output of the checks.

| Requirement | Finding |
|---|---|
| run-outcome: a result counts for its commit alone | Met. `verdict::read` filters by commit where it gathers results, so the pass, the fail and the flaky reading follow |
| run-outcome: a pass is taken for no other commit | Met. The check reads missing, and a worktree's replay is unproven |
| run-signing: a landing takes no result from another commit | Met. `unsigned_checks` reads the names from every end of the run and its follow-ups |
| run-signing: a replay says so | Met. The why stands second, in the code and in `reference/state.md` |
| failed-dependency: weighed under the dependency's key | Met. Dependencies go through the same filter |
| moon-runner: the report names the tasks | Met, for moon and for the command runner |
| worktree-last-result: not reused | Met |

`verdict::read` and `unsigned_checks` are the only two places that weigh
results by key, and both keep the rule. Vale gives no error and no warning
on the three pages of the site that the change edits.

## Claims

The change cites the accepted versions of the claims that it rests on. It
describes no signed or recorded result of a pull request's head, as
`a-pull-requests-head-run-counts-for-no-merge@44a73a522223` asks.
