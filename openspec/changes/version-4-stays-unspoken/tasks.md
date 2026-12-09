# Tasks

Work in the place on `fix/main--version-4-stays-unspoken`, cut from
`main`, the base every `sluice exec` below names. Each commit cites
`each-tool-offers-only-schema-versions-the-cloud-speaks@91d76824b72e`
and `a-tools-store-schema-is-spoken-once-the-clouds-pin-on-main-marks-it@37ee35a78192`.
No file of `schema/` and no line of `crates/sluice-store/src/events/`
changes.

## 1. sluice speaks versions 1 to 3

- [x] 1.1 `SPOKEN` in `crates/sluice-store/src/drive.rs` names versions 1, 2 and 3 alone, and its comment says that it names each version boomdrive-cloud's pin on main marks spoken, and that `every-host-delivers-sluices-outcomes-through-its-drives-store` names 4 once the cloud marks it. `Stores` opens each store speaking its field `spoken`, `SPOKEN` unless `Stores::speaking` gives others. The unit tests of `crates/sluice-store/src/deliveries.rs` that commit a version 4 event, `a_drives_store_passes_weirs_pack` among them, and `a_store_of_versions_1_to_3_takes_a_delivery` in `drive.rs` open their stores speaking 1 to 4; `an_add_to_a_store_that_does_not_speak_version_4_adds_nothing` adds a `v4.Delivery` and its `v4.Handover` to a store speaking 1 to 3, and reads the refusal naming `sluice_local` and version 4, and nothing added (spec: "An add to a store that does not speak version 4"). Proved by `cargo test -p sluice-store --lib -- deliveries::tests:: drive::tests::a_store_of_versions_1_to_3_takes_a_delivery`.

## 2. The binary shows a host whose stores speak 1 to 3

- [x] 2.1 In `crates/sluice/tests/end_to_end/resident.rs`, `a_landing_while_version_4_is_unspoken_records_no_delivery` runs the real `sluice host`: a landing from a worktree that names no drive is reported by `sluice wait`; `sluice status <id> --json` gives no `delivery`; `sluice inbox --json` in the worktree gives no outcome; the host's log says `<id>:landed` is not yet recorded in `sluice_local`, naming version 4; and `sluice_local` holds `v1.Submitted`, `v1.Combined`, `v1.Judged` and `v1.Landed` alone (spec: "A landing while sluice does not speak version 4"). Proved by `sluice exec main -- cargo test -p sluice --features tools --test end_to_end a_landing_while_version_4_is_unspoken_records_no_delivery`.
- [x] 2.2 The steps through the binary that need a version 4 event committed move to sluice's change `every-host-delivers-sluices-outcomes-through-its-drives-store`, which brings them back from `f4d79a9db` once it names 4 in `SPOKEN`: in `crates/sluice/tests/end_to_end/resident.rs`, `a_landing_is_a_delivery_in_its_drives_store` and its helper `delivery_number`, `a_drives_deliveries_are_read_after_the_host_starts_again`, and the check in `the_drives_store_beside_the_host_process` that each drive's store holds its outcome's `v4.Delivery`, which reads each store's events whole as it did before that check. Each other test through the binary or the host process commits no version 4 event, and the unit, seam and conformance tests of the deliveries run over the fakes' store, which checks no version. Proved by `sluice exec main -- cargo test -p sluice --features tools --test end_to_end resident::the_drives_store_beside_the_host_process`.

## 3. The spec

- [x] 3.1 `outcome-deliveries` records a delivery only where sluice speaks version 4, and says what the host does where it does not. Proved by `moon run root:changes`.
