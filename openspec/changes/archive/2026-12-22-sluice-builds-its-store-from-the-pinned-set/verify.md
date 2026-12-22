# Verify: sluice-builds-its-store-from-the-pinned-set

The checks pass, OpenSpec reads every task done and the change valid, and
the work meets each requirement and scenario of its two delta specs. The
checks that `sluice exec` chose ran no test of `sluice-store`, so the
tests that `tasks.md` names were run apart from them, as below.

## Checks

`sluice exec bolt/sluice-builds-its-store-from-the-pinned-set`, run once
at `b498d7c` against the bolt at `0cf9b0d`, exited 0: `passed: 11 tasks`,
and sluice recorded 11 results under their keys for `b498d7c`.

| Task | Outcome |
|---|---|
| `cli:count` | 31 tests run, 31 passed |
| `core:count` | 12 run, 12 passed |
| `root:fence` | 9 rules' cases passed, and the scan passed |
| `root:format`, `root:lint`, `root:licenses`, `root:commits` | passed |
| `nix:lint`, `nix:typecheck` | passed |
| `models:typecheck`, `plugin-board:typecheck` | passed |

The bolt on `origin` is at `0cf9b0d`, 486 commits behind this branch, and
its policy requires `#check-static` alone. The policy on this branch
requires `#check-fast` too. So the run had no `store:test`, `cli:test` or
other task of `#check-fast` alone, and design.md's statement that each
branch's gate runs the store's test does not hold for the bolt as it
stands.

The checks that `tasks.md` names, and the store's quarantine tests, each
run through `sluice exec` against the bolt:

| Command | Outcome |
|---|---|
| `cargo test -p sluice-store --test schema` | 17 passed |
| `cargo test -p sluice-store --lib`, `each_event_writes_its_row` and `a_store_of_versions_1_to` | 4 passed |
| `cargo test -p sluice-store --lib quarantin` | 7 passed |
| `moon run root:release` | passed, replayed from moon's cache |
| `moon run root:release-cases` | every case holds, replayed from moon's cache |

Not run: the whole of `store:test`, `cli:test`, `conformance:test` and the
rest of `#check-fast`, and the slow tiers.

## OpenSpec

With the shell's OpenSpec, 1.14.3:

- `openspec instructions apply --change sluice-builds-its-store-from-the-pinned-set --json`:
  12 tasks, 12 complete, 0 remaining.
- `openspec validate sluice-builds-its-store-from-the-pinned-set --strict`:
  the change is valid.

## The specs, against the work

- **drive-store, the store is built from the pinned set.** `devenv.yaml`
  and `devenv.lock` pin `ac3cdcf`, and `devenv.nix` names its folder in
  `SLUICE_PUBLISHED_SCHEMAS`. A `diff -r` of the deleted `schema/` and the
  pinned `stores/sluice/` finds only `marks.json` and `v6/`, which
  `schema/` lacked. `outside_the_shell_the_read_names_the_variable` holds
  the unset and the empty value.
- **drive-store, the committed Rust is what weir writes.**
  `the_generated_rust_is_what_weir_writes` and
  `an_event_added_to_the_schema_alone_fails_the_check` hold it, through
  weir's library at the crates' revision. The scenarios that name the
  command `weir schema gen` are held by that library; the command itself
  was not run here.
- **drive-store, versions 1 to 5 and 7.** The tests of each version's
  examples and fields in `tests/schema.rs` read the pinned set and pass.
  The code that writes the quarantine's events is as it was. No test of
  the store alone commits a `v7.TestQuarantined` with the scenario's
  `member-7f3a`; that scenario stands from before this change.
- **drive-store, version 6.** `version_6s_examples_read_back` and
  `version_6s_fields` hold its examples, required fields and permissions,
  and that each event is closed.
- **drive-store, each version is spoken.** `SPOKEN.versions` is
  `events::VERSIONS`, and `sluice_speaks_each_version_of_the_pinned_set`
  holds it to the set's folders, 6 among them.
- **drive-store, no schema of sluice's own.** `schema/` is gone and
  `root:fence` passes. `check-fence.sh`, run over a copy of this branch
  with `schema/v8/Withdrawn.schema.json` added, exits 1 and names that
  file under `own-store-schema`.
- **releases, an input outside the component.** The case takes
  `plugins/**` out of the component's paths and expects the task and
  `plugins/**` named. No task or path names `schema/**` any more.

The narrative `sluices-store-and-its-events` has the proposed version
`3326be38584e`, with this change as its provenance. It changes the
paragraph and the listing on `schema/`, and adds the claim
`a-tool-builds-each-schema-only-from-its-pinned-set` to what it includes.
