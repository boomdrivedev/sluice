# Verify: sluice-exec-and-equip-read-the-branch-from-the-copy

Verified at `a7cc41e` on
`change/sluice-exec-and-equip-read-the-branch-from-the-copy`, which
holds `bolt/sluice-host-fetches-only-for-its-acts` at `9326cc3`.

**Outcome: archived.** The checks pass, OpenSpec passes, and every
requirement and scenario is met by the work.

## The checks

`sluice exec bolt/sluice-host-fetches-only-for-its-acts`, run once,
with no command after it: **passed**, exit 0, `passed: 5 tasks`.

| Task | Outcome |
| --- | --- |
| `nix:typecheck` | passed |
| `root:fence` | passed, 8 tests, 8 passed |
| `root:format` | passed, 570 files, 0 changed |
| `root:lint` | passed |
| `cli:count` | passed, 9 tests, 9 passed |

sluice recorded the 5 results under their keys for `a7cc41e`. The run
said no forecast of a conflict with the bolt.

The gate does not run the tests that the tasks name as proof
(`cli:test`, `core:test`). The brief runs no wider suite, so the
verify stage did not run them.

## OpenSpec

- `openspec instructions apply --change sluice-exec-and-equip-read-the-branch-from-the-copy --json`:
  `state: all_done`, 15 of 15 tasks done.
- `openspec validate sluice-exec-and-equip-read-the-branch-from-the-copy --strict`:
  `Change 'sluice-exec-and-equip-read-the-branch-from-the-copy' is valid`.

## Requirements and scenarios

Each scenario was checked against the code and against the test that
it names.

### remote-branch

| Requirement / scenario | Met by |
| --- | --- |
| exec, equip and a release read a branch on a remote as this host last fetched it | `Branch::held` in `Sluice::session_plan`, `Sluice::equip` (no `at`) and `Sluice::release_policy` (`crates/sluice-core`) |
| The remote moved on since this host last fetched it | `exec_reads_the_branch_and_its_gate_as_last_fetched`: held to `R1`, requests `#gate`, `world.fetches()` unmoved; `equip_reads_the_branchs_policy_as_last_fetched`: revision `R1`, `R1`'s toolchain, nothing fetched |
| A release reads the release command as last fetched | `a_release_reads_the_release_command_as_last_fetched`: `exec --release`, then `release` of the unheld worktree, each `sh one.sh`, nothing fetched |
| A branch this host never fetched is refused by exec and equip | `exec::not_held`, called by exec and equip; `exec_refuses_a_branch_this_host_never_fetched`, `equip_refuses_a_branch_this_host_never_fetched`: exact words, exit 2, next `sluice overview`, nothing run or equipped, nothing fetched |
| A branch missing on its remote is refused, naming how to make it (A bolt not yet made) | `crate::no_branch` still answers a submit's `SubmitRefusal::NoBranch` (`crates/sluice/src/lib.rs`); a session run refuses with `not_held` |

### exec-checks

| Requirement / scenario | Met by |
| --- | --- |
| exec says how old this host's copy of the branch is: A branch on a remote | `exec_says_how_old_the_copy_is`: the first line, and `copy` in full |
| A refusal that stands | the same test: the first line of the remote's words, and the run goes on |
| A branch in this host's own refs | the same test: no line, `copy` `null` |
| A run carried through a hand-over | `Carried::copy`, `#[serde(default)]`, given as `copy` in the document; `where_an_exec_had_got_reads_back_as_written` covers a carried copy and an older document with none |
| exec's forecast forms on what this host last fetched | `forecast_onto(.., fetch)`, with `session_forecast` passing `false` and `forecast_head` passing `!self.held` |
| Another host's submission this host lacks | `exec_forms_no_forecast_on_work_this_host_lacks`: `forecast` `null`, the checks ran, `world.fetches()` unmoved |
| Work this host holds | the same test: `would conflict: a/lib with #1 (agent-b, unit/b)`, nothing fetched |

### equip

| Requirement / scenario | Met by |
| --- | --- |
| equip says how old this host's copy of the branch is: A branch on a remote | `equip_says_how_old_the_copy_is`: the line after `equipping`, and `copy` in the document |
| At a revision named | the same test: `copy` `null`, no line |
| sluice equip equips the working copy it runs in | as last fetched by `equip_reads_the_branchs_policy_as_last_fetched`; the scenarios carried unchanged keep their tests (`equip_reads_the_policy_at_the_revision_named`, `equip_at_a_revision_equips_whatever_its_branches_name`, `equip_reads_the_branchs_policy`) |
| sluice equip answers its steps in one document | `document` gives `copy`; `every_step_passed_exits_0`, `a_failed_step_is_printed_with_its_words` |

The scenario "From a folder inside the worktree" cites
`equip_runs_at_the_top_of_the_worktree` in
`crates/sluice/tests/equip_tools.rs`. Neither that file nor that test
exists, on this branch or at its base, and `openspec/specs/equip/spec.md`
already cites it. The change carries the scenario unchanged, so this
gap is older than the change and is not one of its findings.

The site's `sluice exec`, `sluice equip` and `sluice release` sections
say each behavior above (tasks 3.7, 4.4).

Task 3.8 holds: `grep -n '^ *///.\{78,\}' crates/sluice/src/exec.rs`
prints 3 lines, each holding a claim's name, and `opening`'s doc ends
with `/// past it.` directly above `fn opening`.

## Notes

The proposal's Impact still lists `crates/sluice-fakes/src/lib.rs`,
"a count of the fetches of the submitted heads and the combinations".
The branch no longer changes that file: the base counts
`State::fetch_work` in `world.fetches()`, as design D5 and task 2.1
say. The line is history in the proposal and binds no work.
