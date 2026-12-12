# Verify: sluice-exec-and-equip-read-the-branch-from-the-copy

Verified at `24c3b2645` on
`change/sluice-exec-and-equip-read-the-branch-from-the-copy`, cut from
`bolt/sluice-host-fetches-only-for-its-acts` at `dcf902d`.

**Outcome: not archived.** The checks pass, OpenSpec passes and every
scenario is met. One defect in the code the change wrote goes back to
the apply stage (Findings, F1).

## The checks

`sluice exec bolt/sluice-host-fetches-only-for-its-acts`, run once,
with no command after it: **passed**, exit 0.

| Task | Outcome |
| --- | --- |
| `nix:typecheck` | passed, every case holds |
| `root:format` | passed, 564 files, 0 changed |
| `root:lint` | passed |
| `cli:count` | passed, 7 tests, 7 passed |

sluice recorded the 4 results under their keys for `24c3b26`.

The run's forecast said
`would conflict: crates/sluice-core/src/equip.rs, crates/sluice-core/src/session.rs, crates/sluice-fakes/src/lib.rs with bolt/sluice-host-fetches-only-for-its-acts`.
The bolt is now at `9326cc3`, past this branch's base `dcf902d`, and
the head does not merge cleanly onto it in those 3 files.

The gate does not run the tests that the tasks name as proof
(`cli:test`, `core:test`). The brief runs no wider suite, so the
verify stage did not run them.

## OpenSpec

- `openspec instructions apply --change sluice-exec-and-equip-read-the-branch-from-the-copy --json`:
  `state: all_done`, 14 of 14 tasks done.
- `openspec validate sluice-exec-and-equip-read-the-branch-from-the-copy --strict`:
  `Change 'sluice-exec-and-equip-read-the-branch-from-the-copy' is valid`.

## Requirements and scenarios

Each scenario was checked against the code and against the test that
it names.

### remote-branch

| Requirement / scenario | Met by |
| --- | --- |
| exec, equip and a release read a branch on a remote as this host last fetched it | `Branch::held` in `Sluice::session_plan`, `Sluice::equip` (no `at`) and `Sluice::release_policy` |
| The remote moved on since this host last fetched it | `exec_reads_the_branch_and_its_gate_as_last_fetched` (requests `#gate`, `world.fetches()` unmoved); `equip_reads_the_branchs_policy_as_last_fetched` (revision `R1`, toolchain of `R1`, nothing fetched) |
| A release reads the release command as last fetched | `a_release_reads_the_release_command_as_last_fetched`: `exec --release`, then `release` of the unheld worktree, each `sh one.sh`, nothing fetched |
| A branch this host never fetched is refused by exec and equip | `exec::not_held`, from exec and equip; `exec_refuses_a_branch_this_host_never_fetched`, `equip_refuses_a_branch_this_host_never_fetched`: exact words, exit 2, next `sluice overview`, nothing run or equipped, nothing fetched |
| A branch missing on its remote is refused, naming how to make it (A bolt not yet made) | `no_branch` is unchanged for a submit (`lib.rs`); a session run refuses with `not_held` |

### exec-checks

| Requirement / scenario | Met by |
| --- | --- |
| exec says how old this host's copy of the branch is: a branch on a remote | `exec_says_how_old_the_copy_is`: the first line, and `copy` in full |
| A refusal that stands | the same test: the first line of the refusal, and the run goes on |
| A branch in this host's own refs | the same test: no line, `copy` `null` |
| A run carried through a hand-over | `Carried::copy`, `#[serde(default)]`, written as `copy` in the document; `where_an_exec_had_got_reads_back_as_written` covers a carried copy and an older document with none |
| exec's forecast forms on what this host last fetched | `forecast_onto(.., fetch)`, with `session_forecast` passing `false` |
| Another host's submission this host lacks | `exec_forms_no_forecast_on_work_this_host_lacks`: `forecast` `null`, checks ran, `fetches()` and `state_fetches()` unmoved |
| Work this host holds | the same test: `would conflict: a/lib with #1 (agent-b, unit/b)`, nothing fetched |

### equip

| Requirement / scenario | Met by |
| --- | --- |
| equip says how old this host's copy of the branch is: a branch on a remote | `equip_says_how_old_the_copy_is`: the line after `equipping`, and `copy` in the document |
| At a revision named | the same test: `copy` `null`, no line |
| sluice equip equips the working copy it runs in | as-last-fetched by `equip_reads_the_branchs_policy_as_last_fetched`; the scenarios carried unchanged keep their tests (`equip_reads_the_policy_at_the_revision_named`, `equip_at_a_revision_equips_whatever_its_branches_name`, `equip_reads_the_branchs_policy`) |
| sluice equip answers its steps in one document | `document` gives `copy`; `every_step_passed_exits_0`, `a_failed_step_is_printed_with_its_words` |

The scenario "From a folder inside the worktree" cites
`equip_runs_at_the_top_of_the_worktree` in
`crates/sluice/tests/equip_tools.rs`. Neither that file nor that test
exists, on this branch or at its base, and `openspec/specs/equip/spec.md`
already cites it. The change carries the scenario unchanged, so this
gap is older than the change and is not one of its findings.

The site's `sluice exec`, `sluice equip` and `sluice release` sections
say each behavior above (tasks 3.7, 4.4).

## Findings

**F1. `copy_of` took `opening`'s doc comment.**
`crates/sluice/src/exec.rs:1330`: `copy_of` was inserted between
`opening`'s doc comment and `fn opening`. So `copy_of`'s rustdoc starts
with `opening`'s text, "What a run says it runs, first: a command, the
replays it runs again, …", before its own, and `fn opening`
(`exec.rs:1384`) has no doc comment. The fix is to move those 4 lines
back above `fn opening`.

In the same file, the change's edit of the release doc comment left
2 lines unwrapped: `exec.rs:1077`, 120 columns, and `exec.rs:1084`,
101 columns.
