## Why

A pool names the setup of its machines, and sluice's action installs
each setup "from the release and digest that sluice's setup crate holds"
(`a-pool-names-the-setup-of-its-machines@0f8ba9b0548e`,
`a-tool-runs-in-a-workflow-only-as-one-step-of-its-own-action@f003ba29d660`).
No such crate exists. sluice knows only the setups' names, and each
action keeps its own pins: sluice-action's `action/setups.json` holds
proto 0.64.2, timber-action's holds proto 0.63.1. The two lists have
already drifted, which `a-rule-two-tools-apply-has-one-owner@9141538ac2c2`
forbids. timber is to compile the list in at a named revision of sluice,
so the list must be a crate that builds alone.

A pool's chain of setups is read today, but entered only by its last
setup with a command. A setup that an earlier one gives is not marked,
so an action would install it twice. The decision asks for each setup
to be entered inside the ones before it, and for one an earlier setup
gives to be entered, not installed again.

## What Changes

- A new crate, `sluice-setup`, holds each setup sluice knows, `proto`,
  `nix` and `devenv`: its name, its release, the SHA-256 of its archive
  for Linux on x86_64, Linux on arm64 and macOS on arm64, the command
  that enters it, the setups its install needs and gives, and the file
  where a tree names its version. It builds with no other sluice crate.
- proto's release is 0.64.2, whose Rust plugin installs rustc and cargo,
  with the digests that sluice-action's `action/setups.json` holds. Nix's
  is 2.36.0. devenv's is 2.4.0, nixpkgs's build at a named revision.
- The crate resolves a chain: each setup is installed with the setups
  its install needs that no earlier setup gives, or is given by an
  earlier one and only entered. In `["devenv", "proto"]`, proto is given
  by devenv's shell.
- The crate reads a manager's version from the tree, `proto = "…"` in
  `.prototools`, and refuses a version whose digests it does not hold.
- The crate composes the chain's entering commands into one command,
  each run inside what the ones before it printed.
- sluice's policy reads a pool's `setup` against the crate's list, and
  keeps no list of its own.
- **BREAKING** for the action that reads it: `sluice job setup` answers
  each setup of the pool, in order, with what it installs, each release's
  version and archives with their digests, the command that enters it,
  or the earlier setup that gives it. It refuses, naming it, a version
  the tree names that the crate does not hold. sluice-action's release
  pins an older sluice, so no released action reads the new answer.
- `sluice job run` on a pool on GitHub enters the whole chain, through
  the crate's one command, in place of `[tests] toolchain`.
- The site's configuration and commands references say what each setup
  installs and how a chain is entered.

Out of scope:

- sluice-action reading the new answer, installing `nix` and `devenv`
  from it, and dropping its `action/setups.json`. That is a change in
  `boomdrivedev/sluice-action` that moves its pin of sluice's release to
  one that holds this change, so it waits on this change's landing on
  main and the release that follows.
- timber compiling the crate in at a named revision of sluice, and
  timber-action dropping its own `action/setups.json`. That is a change
  in `boomdrivedev/timber` and `boomdrivedev/timber-action`, which waits
  on this change's landing on main.
- sluice's own `.config/sluice.toml`, whose pool names no setup.

## Capabilities

### New Capabilities

- `known-setups`: the setups sluice knows, each one's release and the
  digest of each archive, how a chain of them is installed and entered,
  and the manager's version a tree names, held by one crate that builds
  alone.

### Modified Capabilities

- `actions-pool`: `sluice job setup` answers each setup with its
  releases and digests, or the setup that gives it, and refuses a version
  the crate does not hold; `sluice job run` enters a pool's whole chain,
  each setup inside the ones before it.

## Impact

- New: `crates/sluice-setup` (its `Cargo.toml`, `moon.yml`,
  `src/lib.rs`), a member of the workspace's `Cargo.toml` and a project
  of `.moon/workspace.yml`; `Cargo.lock`.
- `crates/sluice-core/Cargo.toml` and `src/policy.rs`: the pool's setup
  read against the crate, `Setup` and `Pool::entering` from it.
- `crates/sluice/Cargo.toml` and `src/job.rs`: `sluice job setup`'s
  answer and refusal; `pool_toolchain`.
- The `moon.yml` of each project whose crate takes `sluice-setup`,
  directly or through `sluice-core`: `dependsOn` and task inputs.
- Tests: `crates/sluice-setup/src/lib.rs`,
  `crates/sluice-core/src/policy.rs`, `crates/sluice/tests/cli.rs`.
- Site: `site/src/content/docs/reference/configuration.md`,
  `site/src/content/docs/reference/commands.md`.
- No new dependency outside the workspace's: the crate takes `serde`,
  `serde_json` and `toml`, which `deny.toml` already allows.
