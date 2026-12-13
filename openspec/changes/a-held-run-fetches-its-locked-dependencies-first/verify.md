# Verify

The change `a-held-run-fetches-its-locked-dependencies-first`, on
`change/a-held-run-fetches-its-locked-dependencies-first` at
`f604725de`, cut from `bolt/sluice-fetches-a-runs-locked-dependencies-first`
and holding it at `16ab7bbd1`, its head. Verified 2026-12-13.

The work does not hold yet: the gate fails at `root:fence`. Every task
is done, the change is valid, and the code, tests and pages meet each
requirement and scenario of its specs. The branch merges onto the bolt
with no conflict
(`git merge-tree --write-tree HEAD origin/bolt/sluice-fetches-a-runs-locked-dependencies-first`).
Nothing is archived.

## The checks

`sluice exec bolt/sluice-fetches-a-runs-locked-dependencies-first` ran
once on `f604725` and failed, exit 1: "Tasks: 5 completed, 1 failed",
"failed: root:fence". It ran the gate `#check-static` for the projects
the branch affects since `16ab7bb` on the bolt:

- `root:fence` **failed**. Its rule cases passed, 8 of 8. Its scan found 2
  errors, both of `git-remote-calls-rust`, "git's fetch, ls-remote, pull
  or remote update runs outside the files the fence lists":
  - `crates/sluice/src/profiles/checks.rs:1035:45`, the string `"fetch"`
    in `fetch_call(cx, &["cargo", "fetch", "--locked", "--offline"])`;
  - `crates/sluice/src/profiles/checks.rs:1039:31`, the string `"fetch"`
    in `fetch_call(cx, &["cargo", "fetch", "--locked"])`.

  The rule in `.config/ast-grep/rules/git-remote-calls.yml` matches any
  Rust string literal that is exactly `"fetch"`, `"ls-remote"` or
  `"pull"`, so it reads the argument array of cargo's fetch as git's.
  `checks.rs` is not in the rule's `ignores`. The rule's note says a
  file that must make such a call is added to its ignores, saying what
  it calls the remote for.
- `cli:count` passed, 29 tests of 29.
- `core:count` passed, 10 tests of 10.
- `root:format` passed, 583 files formatted and none changed.
- `root:lint` passed.
- `nix:typecheck` passed: "every case holds".

sluice recorded 6 results under their keys for `f604725`. It also said
"sluice's sandbox refused the run network-outbound
/private/var/run/mDNSResponder (a name lookup, by moon) and
network-outbound (by moon)"; that refusal failed no task.

## OpenSpec

- `openspec instructions apply --change a-held-run-fetches-its-locked-dependencies-first --json`
  gives `all_done`: 17 tasks of 17 done, 1.1 to 4.1.
- `openspec validate a-held-run-fetches-its-locked-dependencies-first --strict`
  says the change is valid.
- Each test that the change's ADDED requirements and its new scenario
  name is a function in the file that they name:
  `a_held_run_fetches_its_locked_dependencies_last`,
  `a_held_command_is_fetched_for_first`,
  `a_held_run_under_the_command_runner_fetches_after_the_toolchain`,
  `a_run_that_may_reach_the_network_fetches_nothing`,
  `a_held_run_that_runs_nothing_is_never_fetched_for`,
  `a_fetch_reaches_the_network_only_for_what_the_caches_lack`,
  `a_lock_its_manifests_outgrew_fails_the_fetch`,
  `a_refused_fetch_could_not_start` and
  `the_fetch_gets_a_runs_environment_and_no_offline_word` in
  `crates/sluice/src/profiles/checks.rs`;
  `equip_asks_with_the_policys_network` in `crates/sluice/tests/equip.rs`;
  `sluice_equip_fetches_where_its_policy_holds_runs` in
  `crates/sluice/tests/end_to_end/commands.rs`.
- The decision of task 4.1,
  `the-fetch-asks-cargo-locked-and-offline-first-and-its-refusal-blames-nobody`,
  stands in Boom as proposed at `557c6f434c94` (entry 4783), binding
  sluice, sourced on `every-working-copy-is-equipped-by-one-sequence@690712ac387f`
  and `sluice-runs-no-readiness-command@50cd45991fbf`, with two more
  sources.

## The work against the specs

- `held(network)` in `checks.rs` is the one test of a held run: `Denied`
  and `Localhost` alone. `offline()` and `Equipping`'s fetch both read it.
- `Equip` carries `network`; `Sluice::equip` fills it from the policy's
  `limits.network`; the check seam's `equip` builds its request with it.
  The fake check seam keeps each `Equip` whole, so it needed no change.
- `Equipping` runs `cargo fetch` after the runner's last step, only
  through `Through::Running`, only where the run is held and the place's
  top holds both `Cargo.lock` and `Cargo.toml`. The step asks
  `cargo fetch --locked --offline`, then `cargo fetch --locked` only where
  the first did not pass, at the place's top, with the sequence's
  environment and the toolchain sourced, with no `--target`. The step is
  its last call's, judged by `judged`, now shared from `checks.rs`.
- The site's `commands.md` and `configuration.md` and the plugin's
  `exec.md` and `moon.md` name the step, as tasks 2.11, 2.12 and 3.2 say.

## A note on the requirement the change modifies

The scenarios that "A working copy is equipped by one sequence" carries
over from the main spec name three tests that no longer exist:
`equip_runs_the_sequence_in_order` (in `crates/sluice/tests/checks.rs`,
which is gone), `equip_installs_only_what_is_pinned` and
`equip_under_the_command_runner_runs_the_toolchain_alone`. The main spec
names them the same way on the bolt, so the change did not cause this.
Their behaviour is proven by
`equipping_runs_the_toolchain_then_the_runners_steps_each_to_its_stop`
and `the_command_runner_is_equipped_by_its_toolchain_alone` in
`crates/sluice/src/profiles/checks.rs`, and by
`sluice_equip_equips_a_worktree_in_sluice_host` in
`crates/sluice/tests/end_to_end/commands.rs`. The delta copies the
requirement whole, so it can name those tests in place of the gone ones.

## What goes back to the apply stage

`root:fence` fails on the two `cargo fetch` calls in
`crates/sluice/src/profiles/checks.rs`, lines 1035 and 1039. The fence
reads them as git's fetch. The gate passes only once the fence no longer
reads cargo's fetch as git's, for example by a fix to the rule or its
ignores, with a rule case for the fix.
