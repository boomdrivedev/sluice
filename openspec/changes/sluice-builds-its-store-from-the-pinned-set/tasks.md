# Tasks

The base of this change is
`bolt/sluice-builds-its-store-from-the-pinned-set`: each `sluice exec`
below runs against it, from the place's root, as written.

## 1. The store is built from the pinned set

- [x] 1.1 `devenv.yaml` pins boomdrivedev/schemas at `ac3cdcf11df06eff7eb14e14e7c8a3bf4425d736` as the input `schemas` with `flake: false`, its comment saying how the pin moves; `devenv update schemas` writes `devenv.lock`, whose other inputs stay as they are; and `devenv.nix` sets `SLUICE_PUBLISHED_SCHEMAS` to the input's folder (design.md, decision 1). Check: `sluice exec bolt/sluice-builds-its-store-from-the-pinned-set -- sh -c 'diff -r -x marks.json -x v6 schema "$SLUICE_PUBLISHED_SCHEMAS/stores/sluice"'` exits 0 and prints no difference.
- [x] 1.2 `crates/sluice-store/tests/published/mod.rs` gives `stores/sluice/` of the folder that the variable's value names, and an error naming `SLUICE_PUBLISHED_SCHEMAS` and the devenv shell where the value is unset or empty; `tests/schema.rs` takes it as a module (design.md, decision 2). Check: `sluice exec bolt/sluice-builds-its-store-from-the-pinned-set -- cargo test -p sluice-store --test schema outside_the_shell_the_read_names_the_variable`, a new test, passes.
- [x] 1.3 `tests/schema.rs` reads the pinned set and no longer `schema/`, its failure naming `weir schema gen` with the pinned folder, and `crates/sluice-store/src/events/` is what weir writes from the set by the command of design.md, decision 3: `v6.rs` new, `mod.rs` rewritten, and each other file as it was. Check: `sluice exec bolt/sluice-builds-its-store-from-the-pinned-set -- cargo test -p sluice-store --test schema the_generated_rust_is_what_weir_writes` passes.
- [x] 1.4 The test `an_event_added_to_the_schema_alone_fails_the_check` copies the pinned set, `marks.json` with it, adds an event to version 1 of the copy, and finds `mod.rs` and `v1.rs` differing. Check: `sluice exec bolt/sluice-builds-its-store-from-the-pinned-set -- cargo test -p sluice-store --test schema an_event_added_to_the_schema_alone_fails_the_check` passes.
- [x] 1.5 `tests/schema.rs` reads back each example of `v6.RecordsWritten`, `v6.HostAlive` and `v6.RunsSigned`, and holds the fields that each requires and its permission, as the spec gives them. Check: `sluice exec bolt/sluice-builds-its-store-from-the-pinned-set -- cargo test -p sluice-store --test schema version_6`, which runs the new tests `version_6s_examples_read_back` and `version_6s_fields`, passes.
- [x] 1.6 The tests' `example_of` in `crates/sluice-store/src/tables.rs` reads the pinned set through the function of 1.2, which `src/lib.rs` takes under `cfg(test)`. Check: `sluice exec bolt/sluice-builds-its-store-from-the-pinned-set -- cargo test -p sluice-store --lib each_event_writes_its_row` passes.

## 2. sluice speaks each version of the pinned set

- [x] 2.1 `SPOKEN.versions` in `crates/sluice-store/src/drive.rs` is `events::VERSIONS`, and its comment says that the pinned set gives the versions, version 6 among them, which sluice does not write yet (design.md, decision 4). Check: `sluice exec bolt/sluice-builds-its-store-from-the-pinned-set -- cargo test -p sluice-store --test schema sluice_speaks_each_version_of_the_pinned_set`, a new test that holds `SPOKEN.versions` to the version folders of the pinned set, passes.
- [x] 2.2 The two tests of `drive.rs` that open a store of earlier versions read their examples from the pinned set, and the second holds no literal list of the versions spoken. Check: `sluice exec bolt/sluice-builds-its-store-from-the-pinned-set -- cargo test -p sluice-store --lib a_store_of_versions_1_to` passes, running both.

## 3. sluice keeps no schema of its own

- [x] 3.1 The folder `schema/` is deleted, and the comments of `Cargo.toml`, `crates/sluice-store/moon.yml` and `crates/sluice-store/src/lib.rs` name the pinned set in its place. The rule `own-store-schema` in `.config/ast-grep/rules/own-store-schema.yml` fails a JSON file with the key `"x-permission"`, its note saying that a new event is a change of the cloud's schema; its cases are in `.config/ast-grep/tests/own-store-schema-test.yml`; `root:fence` in `moon.yml` has `/**/*.json` among its inputs; and `check-fence.sh`'s comment names both fences (design.md, decision 5). Before the folder is deleted, the scan fails naming its files. Check: `sluice exec bolt/sluice-builds-its-store-from-the-pinned-set -- moon run root:fence` passes once it is deleted.
- [x] 3.2 No task in `crates/sluice-store/moon.yml`, `crates/sluice/moon.yml` or `nix/moon.yml` names `/schema/**/*` among its inputs, and the component `sluice` in `.config/timber.toml` no longer names `schema/**`. Check: `sluice exec bolt/sluice-builds-its-store-from-the-pinned-set -- moon run root:release` passes.
- [x] 3.3 The case "An input outside the component" of `check-release-cases.sh` takes `plugins/**` out of the component's paths and expects it named (design.md, decision 6). Check: `sluice exec bolt/sluice-builds-its-store-from-the-pinned-set -- moon run root:release-cases` passes.

## 4. The store's narrative

- [x] 4.1 A new version of the narrative `sluices-store-and-its-events` is proposed to Boom, with `boom propose` and this change as its provenance. It says that sluice builds the store's events from the set that its devenv shell pins, in place of the sentence and the listing that give sluice's repository a folder `schema/`, and changes nothing else. Check: `boom show sluices-store-and-its-events` lists the proposed version.
