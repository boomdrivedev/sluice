# Verify

The work on `change/sluice-reads-a-signed-run-that-names-its-files` at
806f0d2, cut from `bolt/sluice-reads-a-run-that-names-its-files` at
b45b4b8, checked on 2026-12-22 against this change's proposal, design,
tasks and two delta specs.

**The gate fails, so the change is not archived.** One check,
`root:fence`, refuses a line of a test that this change adds. Every
requirement and scenario is met by the code.

## What fails

`root:fence`, in its own words:

```
error[git-remote-calls-rust]: git's fetch, ls-remote, pull or remote update runs outside the files the fence lists
     ┌─ crates/sluice-core/src/policy.rs:2095:30
2095 │                 &["[cache]", "pull"],
     │                  ------------^^^^^^-
```

The line is in `reads_and_refuses_the_cache_table` (task 3.1). It holds
the words that the refusal of `pull = "x"` must say, and calls no remote.
The rule reads a list with `"pull"` in it as a git command's arguments.
The test has to say it another way. The file has no place in the rule's
ignores, since it makes no such call.

## Checks

| Check | Result |
|---|---|
| `sluice exec bolt/sluice-reads-a-run-that-names-its-files`, on 806f0d2 | exit 1: 15 tasks completed, `root:fence` failed, 16 results recorded. cli:test 1710 tests, conformance:test 519, core:test 349, store:test 110, cli:count 31, fakes:test 27, core:count 12, forge-fake:test 9, cli:aws 2 and forge:test 2, none failed, with root:lint, root:format, root:changes, root:commits and nix:typecheck |
| Left out of that run | `cli:dist-x86_64-linux`, `cli:dist-aarch64-linux` and `site:archive`, which the policy runs only in `forge` |
| `openspec instructions apply --change sluice-reads-a-signed-run-that-names-its-files --json` | `all_done`, 11 of 11 tasks |
| `openspec validate sluice-reads-a-signed-run-that-names-its-files --strict` | valid, by the 1.14.3 that `devenv.nix` pins |
| `vale` on `reference/state.md` and `reference/configuration.md` | 0 errors, 0 warnings, 27 suggestions |

The gate's command was first started in this change's folder, where
sluice exited 3, unable to open a repository there, and ran no check. The
run above, from the place's root, is the only one that ran checks.

Each test a task names is in the gate's log as passed.

## Requirements and scenarios

### run-signing

| Requirement | Where it is met | Tests |
|---|---|---|
| Run records are signed statements | `Statement::of`, with a subject per check and per file | `a_keyless_bundle_holds_the_runs_statement`, `a_kms_envelope_holds_the_runs_statement` |
| A signed run names each file of a check by the check's key | `Run::files_checked`, `is_file_of`, `is_sha256` | `a_run_that_names_its_files_reads_whole`; `files_and_the_push_in_another_form_are_refused` for another check's key and for a name or digest in another form |
| A signed run's subjects are its checks and their files | `Statement::of`, compared whole in `Statement::checked` | `each_file_is_a_subject_after_its_check`; `subjects_that_say_other_than_the_results_are_refused`, all three scenarios |
| Only a check that ran and passed names files | `Run::files_checked` | `files_and_the_push_in_another_form_are_refused`, all three scenarios |
| A signed run says whether it pushed its files | `Run::pushed`, `Run::files_checked` | `each_file_is_a_subject_after_its_check` for true and false; `files_and_the_push_in_another_form_are_refused` for the two refusals |
| A run that names its files counts as the same run without them | `verify` in `remote_refs.rs` and `bundled_run` in `job.rs` read neither member; both signers write neither | `a_run_that_names_its_files_counts_as_one_that_names_none`; `job_record_takes_a_run_that_names_its_files`; `a_run_with_no_files_says_nothing_of_them` |

Every reader, for an SSH, a keyless and a KMS signer and for `sluice job
record`, goes through `Statement::checked`. A host leaves out a run that
it refuses, with the refusal's words in its warning.

### cache-push

| Requirement | Where it is met | Tests |
|---|---|---|
| The policy names the push to the cache in [cache] | `cache` in `policy.rs`, `Policy::cache` | `reads_and_refuses_the_cache_table`, all five scenarios: it passes, and holds the line that `root:fence` refuses |
| A policy that names a push gates as one that names none | `Policy::cache` is on no branch's `Rules`, and nothing runs it | `a_policy_that_names_a_push_gates_as_one_that_names_none` |

## Design

The nine decisions are built as written. The example's two files moved
with their bytes unchanged.
