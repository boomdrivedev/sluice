# Proposal

## Why

boomdrive-cloud now speaks version 4 of sluice's store: its pin on main,
`workers/control-plane/stores/sluice/pin.json`, marks version 4 spoken
(boomdrive-cloud `56f930ac3`), pinned at sluice's `f4d79a9db` with the
tree `25c1e3cb5f78`, the tree of `schema/v4/` on this bolt. `SPOKEN` in
`crates/sluice-store/src/drive.rs` still names versions 1 to 3 alone, as
`version-4-stays-unspoken` left it, so weir refuses each delivery event
and no host records an outcome: `sluice inbox`, `sluice confirm`,
`sluice outcomes` and a status's `delivery` have nothing to read. The
cloud's mark is the step before a tool's release offers a version
(`a-tools-store-schema-is-spoken-once-the-clouds-pin-on-main-marks-it@37ee35a78192`),
so sluice may now offer it
(`each-tool-offers-only-schema-versions-the-cloud-speaks@91d76824b72e`).

## What Changes

- `SPOKEN` names versions 1, 2, 3 and 4, each a version the cloud's pin
  on main marks spoken. Every host records each decided outcome as one
  `v4.Delivery` in the store of its submission's drive, and commits each
  hand-over, confirmation and known name there.
- The store's unit tests open each store as `sluice host` opens it,
  speaking `SPOKEN`. The list of versions that only they gave,
  `Stores::speaking`, and the test of a store that speaks 1 to 3 go.
- The tests through the binary that `version-4-stays-unspoken` moved out
  come back as `f4d79a9db` held them: `a_landing_is_a_delivery_in_its_drives_store`
  with its helper `delivery_number`, `a_drives_deliveries_are_read_after_the_host_starts_again`,
  and the check in `the_drives_store_beside_the_host_process` that each
  drive's store holds its outcome's `v4.Delivery`. The test of a landing
  that records no delivery goes.
- One new test through the binary follows an outcome's reader through
  the real `sluice host`: `sluice outcomes` gives the landing and its
  position, `sluice inbox` hands it over, `sluice confirm` confirms it,
  and the store holds each of those events
  (`sluice-outcomes-reads-every-delivery-after-a-position@835d1815bb15`).

## Capabilities

### New Capabilities

None.

### Modified Capabilities

- `outcome-deliveries`: an outcome is recorded as a delivery on every
  host, with no condition on the versions sluice speaks; the requirement
  for a host that does not speak version 4 goes; and a scenario follows
  one landing through `sluice outcomes`, `sluice inbox` and `sluice
  confirm` on the real `sluice host`.

## Out of scope

- A check in sluice's gate that reads the cloud's pin and refuses a
  `SPOKEN` that names a version the pin does not mark spoken, as
  `each-tool-offers-only-schema-versions-the-cloud-speaks@91d76824b72e`
  asks of each tool's gate. No tool of the family has one: boom names
  its spoken versions in `crates/boom/src/ledger.rs` as sluice does here.
  It waits on a change for the family that no repository has proposed
  yet.
- Version 5 of the store, a worktree's claim, which main holds unspoken
  and which `a-worktree-refuses-a-submission-from-any-but-its-named-submitter`
  rules on. Its version stays unspoken until the cloud's pin marks it.
- No file of `schema/` and no line of `crates/sluice-store/src/events/`
  changes; the cloud pinned version 4 at the tree this bolt holds.
- No change to how a round records, pushes or retries an outcome, how
  `sluice inbox`, `sluice confirm` or `sluice outcomes` read, or what
  any of them prints. Each already does what `outcome-deliveries`,
  `inbox`, `outcome-confirm` and `outcome-positions` say once the store
  takes version 4's events.

## Impact

- `crates/sluice-store/src/drive.rs`: `SPOKEN` and its comment; the
  field `spoken` and `Stores::speaking` go; the unit test
  `a_store_of_versions_1_to_3_takes_a_delivery` opens its stores
  speaking `SPOKEN`.
- `crates/sluice-store/src/deliveries.rs`: the unit tests open their
  stores speaking `SPOKEN`; `an_add_to_a_store_that_does_not_speak_version_4_adds_nothing`
  goes.
- `crates/sluice/tests/end_to_end/resident.rs`: the tests above come
  back, one is new, and `a_landing_while_version_4_is_unspoken_records_no_delivery`
  goes.
- Every host that runs a release cut after this change records its
  outcomes in its drives' stores, and a drive's store that a `host.toml`
  names syncs them to its object in the cloud, which needs
  `sluice.deliver`.
