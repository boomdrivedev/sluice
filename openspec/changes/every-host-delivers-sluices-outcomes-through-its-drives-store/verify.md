# Verify

The change `every-host-delivers-sluices-outcomes-through-its-drives-store`
on `change/every-host-delivers-sluices-outcomes-through-its-drives-store`
at `d42bc5395`, cut from
`bolt/sluice-delivers-each-outcome-through-the-drives-store` at
`b8077d4d8`. The work holds: the gate's checks pass, OpenSpec reads
every task done and the change valid, and the tests each task names pass
through sluice.

## The gate's checks

`sluice exec bolt/sluice-delivers-each-outcome-through-the-drives-store`
ran once, on the branch as it stands, and exited 0. It ran the
`#check-static` tasks the change affects since `b8077d4`:

| Task | Outcome |
|---|---|
| `nix:typecheck` | passed, "every case holds" |
| `root:format` | passed, 548 files, 0 changed |
| `root:lint` | passed |

sluice recorded the 3 results under their keys for `d42bc53`.

## OpenSpec

- `openspec instructions apply --change every-host-delivers-sluices-outcomes-through-its-drives-store --json`
  gives `"state": "all_done"`, 6 tasks of 6 complete.
- `openspec validate every-host-delivers-sluices-outcomes-through-its-drives-store --strict`
  gives "Change 'every-host-delivers-sluices-outcomes-through-its-drives-store' is valid", exit 0.

## The tests each task names

Run through sluice against the bolt, once each:

- `sluice exec bolt/sluice-delivers-each-outcome-through-the-drives-store -- cargo test -p sluice-store --lib -- drive::tests:: deliveries::tests::`:
  25 passed, 0 failed. Among them
  `drive::tests::a_store_of_versions_1_to_3_takes_a_delivery` (1.1) and
  every `deliveries::tests::` test, `a_drives_store_passes_weirs_pack`
  among them (1.2).
- `sluice exec bolt/sluice-delivers-each-outcome-through-the-drives-store -- cargo test -p sluice --features tools --test end_to_end -- resident::the_drives_store_beside_the_host_process resident::a_landing_is_a_delivery_in_its_drives_store resident::a_drives_deliveries_are_read_after_the_host_starts_again resident::a_landing_is_read_handed_over_and_confirmed_through_the_host`:
  4 passed, 0 failed (2.1 to 2.4).

## Tasks against the work

- **1.1** `SPOKEN` in `crates/sluice-store/src/drive.rs` names
  `&[1, 2, 3, 4]`. Its comment names the two claims and no longer names
  this change. `a_store_of_versions_1_to_3_takes_a_delivery` opens its
  stores with `Stores::new` alone. `drive.rs`'s `SPEAKS_1_TO_4` and
  `a_landing_while_version_4_is_unspoken_records_no_delivery` with its
  doc comment are gone.
- **1.2** Each unit test in `crates/sluice-store/src/deliveries.rs`
  opens its stores with `Stores::new` alone. `SPEAKS_1_TO_4` and
  `an_add_to_a_store_that_does_not_speak_version_4_adds_nothing` are
  gone, and so are `Stores::speaking` and the field `spoken`.
  `Opening::new` takes `SPOKEN`. No tracked file calls `speaking(` or
  names `SPEAKS_1_TO`.
- **2.1** `the_drives_store_beside_the_host_process` reads each store's
  events whole, checks for a `v4.Delivery`, and keeps the `v1.` events
  for the order it asserts. The body is the same as `f4d79a9db`'s.
- **2.2** `delivery_number` and `a_landing_is_a_delivery_in_its_drives_store`
  are the same as `f4d79a9db`'s, line for line.
- **2.3** `a_drives_deliveries_are_read_after_the_host_starts_again` is
  the same as `f4d79a9db`'s, line for line.
- **2.4** `a_landing_is_read_handed_over_and_confirmed_through_the_host`
  does each step the task lists, in the task's order, and checks the
  store's three events under the full key after the host stops.

No file of `schema/` and no line of `crates/sluice-store/src/events/`
changes. The diff touches `drive.rs`, `deliveries.rs`, `resident.rs` and
the change's own folder.

## Specs against the work

`outcome-deliveries`:

- **A decided outcome is recorded once as a delivery** (modified) drops
  the condition "and sluice speaks version 4". Its earlier three
  scenarios are unchanged. The new scenario "A landing through the real
  sluice host" is `a_landing_is_a_delivery_in_its_drives_store`. "A
  submission that names a drive" through the real host is
  `the_drives_store_beside_the_host_process`.
- **A delivery stays in its store whatever its submission's state**
  (modified) keeps its two scenarios. "A landing read, handed over and
  confirmed through the real sluice host" is
  `a_landing_is_read_handed_over_and_confirmed_through_the_host`, with
  the reader `<repository>:unit/a`, the branch of the test's session `a`.
  "A drive's deliveries after the host starts again" is
  `a_drives_deliveries_are_read_after_the_host_starts_again`.
- **A delivery is recorded only where sluice speaks version 4**
  (removed). No code or test holds it now. The log line in
  `crates/sluice-core/src/step.rs` that says an outcome "is not yet
  recorded" stays, since "An outcome's outbox item stays until its
  delivery stands" still needs it for any store that cannot be written.

## The premise

boomdrive-cloud's `main:workers/control-plane/stores/sluice/pin.json`
pins sluice at `f4d79a9db` and marks versions 1 to 4 spoken. Each
version's tree in the pin is the tree of `schema/v<n>/` at `d42bc5395`:
v1 `a41c36e5`, v2 `6d962072`, v3 `d3260297`, v4 `25c1e3cb`. `SPOKEN`
names exactly those versions.

## Claims

Each claim the change cites stands accepted in Boom:
`each-tool-offers-only-schema-versions-the-cloud-speaks@91d76824b72e`,
`a-tools-store-schema-is-spoken-once-the-clouds-pin-on-main-marks-it@37ee35a78192`,
`a-tool-has-no-mode-that-only-its-tests-use@5c166944dc3e`,
`sluice-outcomes-reads-every-delivery-after-a-position@835d1815bb15`,
`logic-is-tested-as-units-and-few-tests-run-the-binary@0846785784c9`,
`sluices-outcomes-are-events-of-its-store@585ed9de9fae`.
