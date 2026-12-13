# Verify

The change `a-held-run-fetches-its-locked-dependencies-first`, on
`change/a-held-run-fetches-its-locked-dependencies-first` at
`e65824854`, cut from `bolt/sluice-fetches-a-runs-locked-dependencies-first`
and holding it at `16ab7bbd1`, its head. Verified 2026-12-13.

The work holds: the gate passes, every task is done, the change is valid,
and the code, tests and pages meet each requirement and scenario of its
specs. The change is archived.

## The checks

`sluice exec bolt/sluice-fetches-a-runs-locked-dependencies-first` ran
once on `e658248` and passed, exit 0: "passed: 6 tasks (4 replayed)". It
ran the gate `#check-static` for the projects the branch affects since
`16ab7bb` on the bolt:

- `root:fence` passed. Its rule cases passed, 8 of 8, among them the
  cases that a list whose first string is `cargo` runs nothing and that
  git's `-C cargo fetch` is still git's. Its scan found nothing.
- `cli:count` passed, 29 tests of 29.
- `core:count` passed, from moon's cache.
- `root:format` passed, 583 files formatted and none changed.
- `root:lint` passed, from moon's cache.
- `nix:typecheck` passed: "every case holds".

sluice replayed `root:fence`, which it held no result for, and ran it
again; it passed. sluice recorded 2 results under their keys for
`e658248`.

## OpenSpec

- `openspec instructions apply --change a-held-run-fetches-its-locked-dependencies-first --json`
  gives 18 tasks of 18 done, 1.1 to 4.1, 2.13 among them.
- `openspec validate a-held-run-fetches-its-locked-dependencies-first --strict`
  says the change is valid.
- Each test that the change's specs name is a function in the file they
  name: `a_held_run_fetches_its_locked_dependencies_last`,
  `a_held_command_is_fetched_for_first`,
  `a_held_run_under_the_command_runner_fetches_after_the_toolchain`,
  `a_run_that_may_reach_the_network_fetches_nothing`,
  `a_held_run_that_runs_nothing_is_never_fetched_for`,
  `a_fetch_reaches_the_network_only_for_what_the_caches_lack`,
  `a_lock_its_manifests_outgrew_fails_the_fetch`,
  `a_refused_fetch_could_not_start`,
  `the_fetch_gets_a_runs_environment_and_no_offline_word`,
  `equipping_runs_the_toolchain_then_the_runners_steps_each_to_its_stop`,
  `a_working_copy_that_pins_nothing_installs_nothing` and
  `the_command_runner_is_equipped_by_its_toolchain_alone` in
  `crates/sluice/src/profiles/checks.rs`;
  `equip_asks_with_the_policys_network` in `crates/sluice/tests/equip.rs`;
  `sluice_equip_equips_a_worktree_in_sluice_host` and
  `sluice_equip_fetches_where_its_policy_holds_runs` in
  `crates/sluice/tests/end_to_end/commands.rs`.
- The gate runs none of these tests; each task's own check names its
  test, and the apply stage ticked each.
- The decision of task 4.1,
  `the-fetch-asks-cargo-locked-and-offline-first-and-its-refusal-blames-nobody`,
  stands in Boom as proposed at `557c6f434c94` (entry 4783), binding
  sluice, sourced on `every-working-copy-is-equipped-by-one-sequence@690712ac387f`
  and `sluice-runs-no-readiness-command@50cd45991fbf`, with two more
  sources. No version of it is accepted yet.

## The work against the specs

- **One sequence.** `Equipping` in `checks.rs` runs the toolchain, the
  runner's steps, and then the fetch, which `next` gives only after the
  runner's last step and only through `Through::Running`. Under the
  command runner the runner has no steps, so the toolchain and the fetch
  are the steps.
- **Which runs are held.** `held(network)` is true for `Denied` and
  `Localhost` alone. `offline()` and `Equipping`'s fetch both read it.
  The fetch runs only where the place's top holds both `Cargo.lock` and
  `Cargo.toml`.
- **Offline first.** `fetch` asks `cargo fetch --locked --offline`, and
  `cargo fetch --locked` only where that call did not pass. Neither names
  `--target`. The step is its last call's, judged by `judged`, which
  `moon.rs` now imports from `checks.rs`.
- **A failed fetch.** A refusal, or a cargo that could not be run, fails
  the step `cargo fetch`. `Equipping::ready` then fails the start at
  equip with the step's name and words, so the run never starts and
  nobody is blamed.
- **Its environment.** `fetch_call` runs at the place's top with the
  sequence's environment alone and the toolchain sourced. `PROTO_OFFLINE`
  is added to the run's own command, never to that environment.
- **`sluice equip`.** `Equip` carries `network`; `Sluice::equip` fills it
  from the policy's `limits.network`; the check seam's `equip` builds its
  request with it. The step's name, `cargo fetch`, is what it prints and
  what its `--json` document lists.
- **The fence.** Each rule of `git-remote-calls.yml` that reads an
  argument list leaves out a `fetch`, `ls-remote` or `pull` that follows
  `cargo` as the list's first string. Its comments say so and cite
  `every-working-copy-is-equipped-by-one-sequence@690712ac387f`.
- **The pages.** The site's `commands.md` and `configuration.md` and the
  plugin's `exec.md` and `moon.md` name the step, as tasks 2.11, 2.12
  and 3.2 say.
