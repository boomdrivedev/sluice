# Design

## Context

See proposal.md for why. What shapes the approach:

- `crates/sluice-store/tests/schema.rs` already holds the committed Rust
  to weir's generator through the library `weir-schema`, with no weir
  binary. `store:test`, tagged `check-fast`, runs it, and each branch's
  gate requires `#check-fast`.
- Four places read `schema/` by a path from the crate:
  `tests/schema.rs`, two tests of `src/drive.rs`, and the tests'
  `example_of` in `src/tables.rs`.
- weir, timber and flume each pin boomdrivedev/schemas as an input of
  their devenv shell and name its folder in `<TOOL>_PUBLISHED_SCHEMAS`
  (`weir-pins-the-published-schemas-as-an-input-of-its-shell@8c006c5f9bcb`).
- The gate prints the devenv environment outside its sandbox and sources
  it inside, and the sandbox reads the Nix store, so a check reads the
  pinned folder with no network.

Checked against the pinned commit while this was written: `diff -r` of
`schema/` and `stores/sluice/` finds only `marks.json` and `v6/`, which
sluice's folder lacks. weir at `d9d6029e` reads the published folder with
`marks.json` in it, and writes `v1.rs` to `v5.rs` and `v7.rs` as they are
committed, a new `v6.rs`, and a new `mod.rs`. The crate passes clippy
with them, and each example of version 6 reads and writes back.

## Goals / Non-Goals

**Goals:**

- One source of the store's schema in sluice: the pinned commit.
- A move of the pin that leaves the Rust behind fails the gate, and so
  does a schema file of sluice's own.

**Non-Goals:**

- A new task for the generated Rust. timber and flume run theirs as
  `schema-generated` in `check-static`. sluice's is a test in
  `store:test`, which the same gates require, so a second task would run
  one check twice.
- A table or a materializer for version 6. An event of it is named by no
  materializer, as `v7.GatesRecorded` is today, until the change that
  reads it.

## Decisions

### 1. The pin is an input of the devenv shell, at a commit

`devenv.yaml` gains the input `schemas`,
`github:boomdrivedev/schemas/ac3cdcf11df06eff7eb14e14e7c8a3bf4425d736`,
with `flake: false`. `devenv.lock` holds its hash, and `devenv.nix` sets
`SLUICE_PUBLISHED_SCHEMAS` to the input's folder. A comment beside the
input says how the pin moves: the commit in the URL, then
`devenv update schemas`, then the Rust written again.

This is the family's one way, so sluice takes it with its own variable's
name. The commit is the one that weir and flume pin, and its `marks.json`
marks versions 1 to 7 of sluice's store stable. It is on the repository's
`main`, which departs from
`each-tool-offers-only-schema-versions-the-cloud-speaks@b31e31f4711e`
only in the branch: no `stable` branch exists to pin yet, and the
commit's marks say what that branch would, that production speaks each
version.

Not taken: a byte copy held to the published one by a check, which is a
schema folder of sluice's own and needs the network; a git submodule,
which each worktree would fetch.

### 2. One function finds the pinned folder for every test

`crates/sluice-store/tests/published/mod.rs` gives the folder
`stores/sluice/` of the value of `SLUICE_PUBLISHED_SCHEMAS`. Where the
value is unset or empty, it gives an error that names the variable and
the devenv shell. `tests/schema.rs` takes the file as a module, and
`src/lib.rs` takes it under `cfg(test)` by its path, for the tests of
`drive.rs` and `tables.rs`. No code outside the tests reads the variable,
so the built `sluice` knows nothing of it.

The function takes the variable's value as an argument, so the test of
the unset case changes no process's environment.

### 3. The Rust is written by weir's command, at sluice's own revision

The Rust is written by weir's `weir schema gen`, run from the checkout
that cargo keeps of the revision in `Cargo.toml`, so the generator and
the check are one revision:

```sh
cargo run --locked --manifest-path ~/.cargo/git/checkouts/weir-*/d9d6029/Cargo.toml -p weir -- \
  schema gen "$SLUICE_PUBLISHED_SCHEMAS/stores/sluice" --rust "$PWD/crates/sluice-store/src/events"
```

The failing test's message names `weir schema gen` with the pinned
folder in place of `schema`. sluice gets no program of its own that wraps
the generator.

### 4. sluice speaks what the generated Rust lists

`SPOKEN.versions` is `events::VERSIONS`, the list that weir writes from
the pinned set, in place of a list by hand that leaves version 6 out
(`flume-events-lists-the-versions-the-cloud-speaks-apart-from-those-its-schema-holds@524522e923a4`
has flume do the same, and timber does). `SPOKEN` only decides which
events the host's commit takes. sluice commits no event of version 6, so
speaking it changes no store and no sync.

`makers` stays empty: no event of version 6 names a member as its maker.

A test holds the spoken versions to the version folders of the pinned
set, so it needs no edit when the pin moves. The literal list in
`a_store_of_versions_1_to_5_opens_with_the_quarantine_table` goes.

### 5. `root:fence` fails a schema file of sluice's own

With decisions 1 to 4 no folder of sluice's own can reach the build: Rust
written from one differs from what the pinned set gives, and the test
fails. A folder that nothing reads would still pass, and the claim's
statement names it as a break. So the fence gains an ast-grep rule,
`own-store-schema`: a JSON file with the key `"x-permission"` is an error.
weir refuses an event's file without that key
(`a-stores-schema-holds-one-file-for-each-event-with-its-permission@75985c6e943b`),
so the key marks each store's schema whatever its folder is called. At
this change's base the rule finds the 22 event files of `schema/` and no
other file.

The rule's note says where a new event goes: to the cloud's schema, then
here by a move of the pin.

`root:fence` is in `check-static`, already runs each rule's cases before
the rules, and needs only `/**/*.json` among its inputs.

Not taken: a test or a script that looks for a folder named `schema/`,
which a folder of another name passes; and the generated Rust's check
alone, which an unread folder passes.

### 6. The release case names another path

`check-release-cases.sh` proves that an input outside the component fails
by taking `schema/**` out of the component's paths. It takes `plugins/**`
instead, which the dist tasks read and will go on reading.

## Risks / Trade-offs

- [The tests of the store fail outside the devenv shell] → The error
  names the variable and the shell. `sluice exec` and the gate run in it.
- [The shell needs the published commit from GitHub the first time on a
  host] → devenv fetches it once, outside the sandbox, as it does each
  other input. The commit is public.
- [The generated Rust grows by version 6, which nothing writes yet] →
  The generated module already allows dead code, and the binary drops
  what it does not use but the schema's text that the check reads.
- [A later commit of the `stable` branch could differ from this one] → A
  stable version only grows (`a-released-schema-version-only-grows@7420e75352dd`),
  and a move of the pin fails the gate until the Rust is written again.

## Migration Plan

No store changes on disk, and no event that sluice writes changes. A
revert of the merge brings the folder and the list back.
