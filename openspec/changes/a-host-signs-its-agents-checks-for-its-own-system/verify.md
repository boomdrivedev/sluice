# Verify: a-host-signs-its-agents-checks-for-its-own-system

Verified on `change/a-host-signs-its-agents-checks-for-its-own-system` at
`19bcebd2f`, against `bolt/a-host-signs-for-its-own-system`.

## Outcome

Not archived. The checks pass and OpenSpec accepts the change, and every
requirement and scenario is met, but one defect in the work goes back to
the apply stage (Findings, 1).

## The gate's checks

`sluice exec bolt/a-host-signs-for-its-own-system`, run once with no
command: **passed**, 6 tasks, exit 0, `recorded 6 results under their keys
for 19bcebd`.

## OpenSpec

- `openspec instructions apply --change a-host-signs-its-agents-checks-for-its-own-system --json`:
  `state: all_done`, 11 of 11 tasks complete.
- `openspec validate a-host-signs-its-agents-checks-for-its-own-system --strict`:
  `Change 'a-host-signs-its-agents-checks-for-its-own-system' is valid`.

## Requirements and scenarios

### run-signing

- **sluice exec refuses an agent's checks on a host whose signer may not
  claim its system** (added): met.
  - A signer that may claim no system: `exec_refuses_the_checks_of_a_host_whose_signer_claims_no_system`
    asserts `CONFLICT` (2), the spec's words, no run requested and an empty
    results log.
  - A signer that names another system: `exec_refuses_the_checks_of_a_host_whose_signer_names_another_system`
    asserts the second form for `box`, `linux-x64` and `macos-arm64`, nothing
    run or recorded.
  - The refusal for scripts: the same test reads `--json` as
    `{"error": {"kind": "refused", "message": …}}` with the words after
    `refused: `.
  - A command runs: the same test runs `-- true`, exit `LANDED` (0), one
    request, nothing recorded.
  - A signer that names this host's system, a host the policy names no
    system for, and what exec never refuses for it:
    `a_session_is_refused_only_where_a_trusted_signer_may_not_claim_the_hosts_system`
    in `crates/sluice-core/src/session.rs` covers each row of design
    decision 2's table, an untrusted signer, a host with no signer and a
    branch whose records are the host's own.
  - `Exec::exec` asks `session_uncounted` only where no command is given,
    after the engine's refusal and before the copy line; `Exec::resume`
    asks nothing.
- **A claim counts only when its signer may make it** (modified) and
  **Every host reads a signed result on the system its record claims**
  (added): the requirement is split as the proposal says, its scenarios
  kept and cited to tests already on the bolt; no code changes for them.

### codebuild-pool

- **sluice pool check names who may run a branch's queue** (modified):
  met. `crates/sluice/src/pool.rs` gives the new advice;
  `pool_check_names_a_branch_whose_queue_no_host_can_run` asserts it.
- **sluice init codebuild says how the hosts that run the queue sign**
  (added): met. `crates/sluice/src/init.rs` prints the line;
  `init_codebuild_from_a_stack_appends_the_pool` asserts it.

### Site, plugins and Boom

- The commands reference, configuration reference, pools guide and
  executors-and-systems guide, and the setup skill and exec reference, say
  what tasks 2.3 to 3.5 ask.
- `boom show exec-refuses-the-checks-of-a-host-whose-signer-may-not-claim-its-system`
  lists the decision proposed, binding sluice, sourced on
  `a-host-where-agents-run-checks-signs-for-its-own-system@17a997c1608a` and
  `a-signer-with-no-systems-claims-no-run@6c05029bd8c1`, its origin this
  change's `design.md`.

## Findings

1. **`uncounted_text` sits inside `copy_line`'s doc comment.** In
   `crates/sluice/src/exec.rs`, the new `fn uncounted_text` was placed
   between `copy_line`'s doc comment ("The line that says `branch` was read
   at `revision` from this host's `copy`, and how old the copy is, in the
   overview's words.") and `pub(crate) fn copy_line`. So `uncounted_text`'s
   doc opens with `copy_line`'s description, and `copy_line` has no doc
   comment. Move `uncounted_text`, with its own doc, out from between
   them, so each function carries its own doc comment.
