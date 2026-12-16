# Verify: a-host-signs-its-agents-checks-for-its-own-system

Verified on `change/a-host-signs-its-agents-checks-for-its-own-system` at
`d2b072095`, against `bolt/a-host-signs-for-its-own-system`.

## Outcome

Archived. The checks pass, OpenSpec accepts the change, and the work
meets every requirement and scenario.

## The gate's checks

`sluice exec bolt/a-host-signs-for-its-own-system`, run once with no
command: **passed**, 6 tasks (1 replayed), exit 0, `recorded 5 results
under their keys for d2b0720`. Among them `root:format`, `root:lint`,
`nix:typecheck` and `cli:count` (29 tests run, 29 passed).

## OpenSpec

- `openspec instructions apply --change a-host-signs-its-agents-checks-for-its-own-system --json`:
  `state: all_done`, 12 of 12 tasks complete.
- `openspec validate a-host-signs-its-agents-checks-for-its-own-system --strict`:
  `Change 'a-host-signs-its-agents-checks-for-its-own-system' is valid`.

## Requirements and scenarios

### run-signing

- **sluice exec refuses an agent's checks on a host whose signer may not
  claim its system** (added): met.
  - A signer that may claim no system: `exec_refuses_the_checks_of_a_host_whose_signer_claims_no_system`
    in `crates/sluice/tests/exec.rs` asserts `CONFLICT` (2), the spec's
    words, no run requested and an empty results log.
  - A signer that names another system: `exec_refuses_the_checks_of_a_host_whose_signer_names_another_system`
    asserts the second form for `box`, `linux-x64` and `macos-arm64`,
    nothing run or recorded.
  - The refusal for scripts: the first test reads `--json` as
    `{"error": {"kind": "refused", "message": …}}`, the message the words
    after `refused: `.
  - A command runs: the first test runs `-- true`, exit `LANDED` (0), one
    request, nothing recorded.
  - A signer that names this host's system, a host the policy names no
    system for, and what exec never refuses for it:
    `a_session_is_refused_only_where_a_trusted_signer_may_not_claim_the_hosts_system`
    in `crates/sluice-core/src/session.rs` covers each row of design
    decision 2's table, a signer `main` does not trust, a host with no
    signer and a branch whose records are the host's own.
  - `Sluice::session_uncounted` reads the plan's rules as the gate does,
    through `Rules::may_claim` with `home_system(&plan.base)`, and looks
    only at a signer the branch trusts. `Exec::exec` asks it only where no
    command is given, after the engine's refusal and before the copy line.
    `Exec::resume` does not ask it.
- **A claim counts only when its signer may make it** (modified) and
  **Every host reads a signed result on the system its record claims**
  (added): the requirement is split as the proposal says, and its
  scenarios are kept and cited to tests already on the bolt. No code
  changes for them.

### codebuild-pool

- **sluice pool check names who may run a branch's queue** (modified):
  met. `crates/sluice/src/pool.rs` gives the new advice, and
  `pool_check_names_a_branch_whose_queue_no_host_can_run` asserts it. The
  side-by-side scenario's words are unchanged.
- **sluice init codebuild says how the hosts that run the queue sign**
  (added): met. `crates/sluice/src/init.rs` prints the line, and
  `init_codebuild_from_a_stack_appends_the_pool` asserts it.

### Site, plugins and Boom

- The commands reference, configuration reference, pools guide and
  executors-and-systems guide, and the setup skill and exec reference,
  say what tasks 2.3 to 3.5 ask.
- `crates/sluice/src/exec.rs`: `uncounted_text` and `copy_line` each
  carry their own doc comment (task 2.5), which fixes the one finding of
  the previous verify.
- `boom show exec-refuses-the-checks-of-a-host-whose-signer-may-not-claim-its-system`
  lists the decision proposed, binding sluice, sourced on
  `a-host-where-agents-run-checks-signs-for-its-own-system@17a997c1608a` and
  `a-signer-with-no-systems-claims-no-run@6c05029bd8c1`, its origin this
  change's `design.md`. It waits for a person's acceptance.

## Findings

None.
