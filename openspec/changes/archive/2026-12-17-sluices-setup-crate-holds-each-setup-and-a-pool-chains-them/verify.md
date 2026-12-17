# Verify: sluices-setup-crate-holds-each-setup-and-a-pool-chains-them

The checks pass, OpenSpec reads every task done and the change valid,
and the work meets each requirement and scenario of its two delta
specs. The change is archived.

## Checks

`sluice exec bolt/sluice-runs-a-pool-by-its-own-action`, run once at
`7fec07b` against the bolt at `a70d071`, exited 0: `passed: 10 tasks`,
and sluice recorded 10 results under their keys for `7fec07b`.

| Task | Outcome |
|---|---|
| `root:format` | passed, 632 files, none changed |
| `root:lint` | passed |
| `root:licenses` | passed, `licenses ok` |
| `root:fence` | passed, 8 rules, 0 failed |
| `nix:typecheck` | passed, every case holds |
| `nix:lint` | passed |
| `models:typecheck` | passed, no findings |
| `plugin-board:typecheck` | passed |
| `core:count` | passed, 12 tests run, 12 passed |
| `cli:count` | passed, 31 tests run, 31 passed |

moon skipped its dependency install for no internet connection, and no
task failed for it. `root:licenses` warned that `livestore-sync-cf`
names no license field, a crate this change does not touch.

## OpenSpec

- `openspec instructions apply --change sluices-setup-crate-holds-each-setup-and-a-pool-chains-them --json`:
  `all_done`, 13 of 13 tasks complete.
- `openspec validate sluices-setup-crate-holds-each-setup-and-a-pool-chains-them --strict`:
  `Change 'sluices-setup-crate-holds-each-setup-and-a-pool-chains-them' is valid`.

## The specs against the work

Each requirement and scenario of the two delta specs was read against
the code on this branch.

- **known-setups, the crate holds a release of each setup for each
  system.** `crates/sluice-setup/src/lib.rs` holds `PROTO`, `NIX` and
  `DEVENV`, each with its release and one archive for `linux` `x86_64`,
  `linux` `aarch64` and `macos` `aarch64`. proto 0.64.2's three
  addresses under `https://github.com/moonrepo/proto/releases/download/v0.64.2/`,
  Nix 2.36.0's three under `https://releases.nixos.org/nix/nix-2.36.0/`
  and devenv 2.4.0's three store paths, with nixpkgs revision
  `1e69be93f90631933f1b6cb823bc985c152d2575`, carry the SHA-256 each
  scenario names. Only devenv is entered by a command, `devenv
  print-dev-env`. Each constant's comment names where its values came
  from. `each_setup_holds_a_release_for_each_system` asserts every value
  and each SHA-256's 64 lowercase hexadecimal digits.
- **known-setups, proto's release installs a Rust with rustc and
  cargo.** `protos_release_installs_rust_with_rustc_and_cargo` compares
  proto's version with 0.64.2 by its numbers.
- **known-setups, the crate builds with no other sluice crate.**
  `crates/sluice-setup/Cargo.toml` takes `serde`, `toml` and, for its
  tests, `serde_json`, each the workspace's.
  `the_setup_crate_takes_no_other_sluice_crate` reads every table of
  dependencies, a target's among them, and refuses a `sluice` crate or
  one taken by path.
- **known-setups, a chain installs each setup once.** `resolve` walks
  the chain with the setups given so far: a given setup installs
  nothing and names who gave it; any other installs each need not yet
  given, then its own release. `a_chain_installs_each_setup_once` holds
  the four scenarios, `["devenv", "proto"]`, `["nix", "devenv"]`,
  `["devenv", "nix"]` and `["proto"]`, with an unknown name and a name
  given twice refused.
- **known-setups, a setup is installed at the version its tree names
  only where the crate holds it.** `install` reads `.prototools`' top
  level `proto` key through the caller's closure: no file or no key
  takes 0.64.2, `"0.64.2"` takes it, and `"0.63.1"`, `"^0.64"`,
  `"latest"` and `64` are refused naming `proto`, the value,
  `.prototools` and 0.64.2. A file that is not TOML is refused naming
  it. A given setup reads no file.
  `the_trees_version_is_installed_only_where_the_crate_holds_it` holds
  each scenario.
- **known-setups, a chain is entered by one command.** `entering` gives
  none, the one command, or `bash -c` of the script of design.md's
  decision 6, each word single-quoted.
  `a_chain_is_entered_in_order_each_inside_the_ones_before` holds
  `["devenv", "proto"]` and `["proto", "devenv"]` to `devenv
  print-dev-env`, `["nix", "proto"]` to none, the two-command run's
  `export A=1` then `export B=11` under `env -i`, and a failing first
  command's exit 3.
- **actions-pool, `sluice job setup` names the setup a pool's job
  installs.** `setup` in `crates/sluice/src/job.rs` resolves the pool's
  chain through `sluice_setup::resolve`, reading the tree at the
  branch's current revision through the branch seam's `read_file`, and
  prints `{"pool":…,"setup":[…]}` with `--json` or each setup's line
  without it. `job_setup_names_the_pools_setup` holds the claimed run
  (`nix 2.36.0`, `proto 0.64.2`, each archive and SHA-256, the records
  unchanged), the lines, `["devenv", "proto"]` (`devenv 2.4.0, with nix
  2.36.0`, `proto, given by devenv`), the pull request's head
  (`{"pool":"github","setup":[]}`) and the claim of a pool the policy
  does not name.
- **actions-pool, a pool's job on GitHub enters its setup in place of
  the toolchain.** `Pool::entering()` in
  `crates/sluice-core/src/policy.rs` is `sluice_setup::entering` of the
  pool's chain, and `Pool.setup` holds the crate's setups.
  `job_run_on_a_pool_on_github_enters_its_setup_in_place_of_the_toolchain`
  holds `setup = "proto"`, `"devenv"`, `["devenv", "proto"]` and
  `["proto", "devenv"]`; `a_hosts_run_keeps_the_toolchain_where_its_pool_names_a_setup`
  in `crates/sluice/tests/exec.rs` stands for the host's run.
- **actions-pool, `sluice job setup` refuses a version the setup crate
  does not hold.** A refusal of `resolve` goes to telemetry's error,
  prints nothing on standard output and returns `FAILED`.
  `job_setup_refuses_a_version_the_setup_crate_does_not_hold` holds
  both scenarios: `.prototools` naming 0.63.1 under `setup = "proto"`
  exits 1 naming 0.63.1 and 0.64.2, and under `["devenv", "proto"]`
  answers `proto` given by `devenv` and exits 0.

The rest of the tasks hold as their checks state: `.moon/workspace.yml`
names `setup: 'crates/sluice-setup'` and its `moon.yml` the `test` and
`test-files` tasks; task 2.2's two `grep` checks print nothing; the
configuration and commands reference pages say what each setup installs,
the tree's version and its refusal, and the chain; and devenv's store
paths are design.md's decision 3, the design's own, which with
`DEVENV`'s doc comment says that devenv serves only machines that may
run Nix
(`nix-is-installed-on-a-github-hosted-runner-only-to-build-nix-packages@0d6f717edaec`).
