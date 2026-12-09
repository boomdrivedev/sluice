# Design

## Context

See proposal.md for why. This bolt, `bolt/sluice-delivers-each-outcome-through-the-drives-store`,
holds sluice's outcomes as events of each drive's store
(`sluices-outcomes-are-events-of-its-store@585ed9de9fae`) and the fix
`version-4-stays-unspoken`, which left them unrecorded:

- `SPOKEN` in `crates/sluice-store/src/drive.rs` names versions 1, 2
  and 3. `Opening::new` takes it, and weir's check refuses any event
  of a version it does not name, so each `v4.Delivery` the round gives
  fails to commit. The round says so on the host's log and keeps the
  outcome's outbox item for its next round.
- `Stores` keeps a field `spoken`, `SPOKEN` unless
  `Stores::speaking`, which is `#[cfg(test)]` and `pub(crate)`, gives
  another list. Only the store's unit tests call it, with versions 1 to
  4 (`SPEAKS_1_TO_4` in `deliveries.rs` and in `drive.rs`'s tests) or 1
  to 3 (`an_add_to_a_store_that_does_not_speak_version_4_adds_nothing`).
- `crates/sluice/tests/end_to_end/resident.rs` holds
  `a_landing_while_version_4_is_unspoken_records_no_delivery` in place of
  the tests `f4d79a9db` held. The fakes' store checks no version, so
  every unit and seam test of the inbox, a confirmation, a status and
  `sluice outcomes` already runs with deliveries recorded.

boomdrive-cloud's main marks version 4 spoken in
`workers/control-plane/stores/sluice/pin.json`. The pin names sluice at
`f4d79a9db` and version 4's tree `25c1e3cb5f78`, which is the tree of
`schema/v4/` on this bolt.

main has moved past this bolt. Its `1abe0e51b` makes `Stores::new` take
the list of spoken versions as a parameter, which `sluice host` gives as
`SPOKEN` and the version 5 tests give as their own list. It also holds
version 5 of the schema, unspoken.

## Goals / Non-Goals

**Goals:**

- Each build of sluice speaks the versions the cloud's pin on main marks
  spoken, 1 to 4, and no other.
- The store's unit tests open each store as `sluice host` opens it.
- The real `sluice host` is shown to record an outcome in each drive's
  store, keep its number across a restart, read it again after a
  restart, and give it to `sluice outcomes`, `sluice inbox` and `sluice
  confirm`.

**Non-Goals:**

- No change to the round, the reads or the commands. What they print is
  in the specs `outcome-deliveries`, `inbox`, `outcome-confirm`,
  `outcome-positions` and `owed-outcomes`, unchanged here.
- The shape of `Stores::new` on main. That is the take of main into this
  bolt to settle (see Risks).

## Decisions

### 1. `SPOKEN` names versions 1 to 4

`SPOKEN.versions` is `&[1, 2, 3, 4]`. Its comment says that it names
each version boomdrive-cloud's pin on main marks spoken and no other,
citing `each-tool-offers-only-schema-versions-the-cloud-speaks@91d76824b72e`
and `a-tools-store-schema-is-spoken-once-the-clouds-pin-on-main-marks-it@37ee35a78192`,
and it no longer names this change as the one that will add 4.

The decision follows the order that claim gives: the tool's main, then
the cloud's pin, then the cloud's mark, then the tool's release. The
first three steps stand, and the pinned tree is the tree of this bolt's
`schema/v4/`, so a release cut after this change offers exactly what
the cloud speaks.

Not taken: a list of spoken versions for the drive `local` alone.
`version-4-stays-unspoken` refused it, and it would give each store a
different version list now that every store can take version 4.

### 2. The unit tests open each store speaking `SPOKEN`, and `Stores::speaking` goes

Each unit test that gave `SPEAKS_1_TO_4` opens its stores with
`Stores::new` alone, as `sluice host` does. The two `SPEAKS_1_TO_4`
consts go. `an_add_to_a_store_that_does_not_speak_version_4_adds_nothing`
goes with the requirement it proved. That leaves `Stores::speaking` with
no caller, so it goes, and so does the field `spoken`: `Opening::new`
takes `SPOKEN` again, as it did before `version-4-stays-unspoken`.

`a-tool-has-no-mode-that-only-its-tests-use@5c166944dc3e` decides this.
A field that holds one value in every build and every test is a mode
nobody uses.

Not taken: keeping `speaking` and the refusal test as a general proof
that a store refuses an unspoken version. weir's own tests prove its
check, and no requirement of sluice asks it of version 4 any more. main
proves the same for version 5 through its own parameter.

### 3. The tests through the binary that the fix moved out come back as `f4d79a9db` held them

These come back from `f4d79a9db`'s
`crates/sluice/tests/end_to_end/resident.rs`, against today's helpers:

- `delivery_number`.
- `a_landing_is_a_delivery_in_its_drives_store`: one `v4.Delivery`
  under `<repository>:main:<id>:landed` in `sluice_local`, with a
  number in a status that stands across a restart.
- `a_drives_deliveries_are_read_after_the_host_starts_again`:
  `sluice inbox --json` hands over a landing submitted with `--drive
  d1` after a restart, before anything commits to `d1`.
- In `the_drives_store_beside_the_host_process`, the check that each
  drive's store holds its outcome's `v4.Delivery`. That check reads each
  store's events whole and keeps the `v1.` events for the order it
  asserts.

`a_landing_while_version_4_is_unspoken_records_no_delivery` goes. What
it proved no longer happens in any build.

### 4. One new test through the binary follows an outcome's reader

`a_landing_is_read_handed_over_and_confirmed_through_the_host` runs the
real `sluice host` through one landing from a worktree with no drive.
It goes through these steps:

- `sluice outcomes --json` in the repository gives the landing, with
  its `delivery`'s key `<id>:landed`, and a `position` equal to the
  delivery's number in a status.
- `sluice outcomes --after <position> --json` gives no outcome and the
  same position.
- `sluice inbox --json` in the worktree hands the landing over.
- `sluice confirm <id>:landed` there exits 0.
- `sluice inbox --json` then gives no outcome, and a status gives the
  delivery `done`.
- `sluice outcomes --json` still gives the landing, because the read
  holds no position for its reader
  (`sluice-outcomes-reads-every-delivery-after-a-position@835d1815bb15`).
- Once the host stops, `sluice_local` holds, under the key, one
  `v4.Delivery`, a `v4.Handover` by `inbox` and one `v4.Confirmation`
  by the worktree's reader.

The test is one, not one for each command, by
`logic-is-tested-as-units-and-few-tests-run-the-binary@0846785784c9`.
The units over the fakes prove each command's cases (`crates/sluice/tests/outcomes.rs`,
`requests.rs`). This test proves what only the binary shows: the real
store takes each event that those commands commit, and the real host
reads them back.

Not taken: folding these steps into `a_landing_is_a_delivery_in_its_drives_store`.
That test is about the record and its number across a restart. Joining
the two would make one failure hide the other.

### 5. No new claim

Each decision follows from a claim cited above. The change proposes
nothing to Boom.

## Risks / Trade-offs

- [A take of main into this bolt conflicts in `drive.rs` and
  `deliveries.rs`, where main's `1abe0e51b` gives `Stores::new` a list
  of spoken versions and this change removes the field that held it] →
  Resolve by keeping main's parameter. `sluice host` and each test here
  give it `SPOKEN`, and main's version 5 tests keep their own list. No
  behaviour differs between the two shapes.
- [A host upgraded from a release speaking 1 to 3 holds outbox items
  for outcomes decided while it did not speak 4. Its next round records
  them, and pushes each notice no way has handed over, perhaps hours
  after the outcome] → This is what "An outcome's outbox item stays until
  its delivery stands" asks. A late notice is better than an outcome
  nobody is told of. Each delivery still expires after the host's span,
  counted from its recording.
- [The gate does not check `SPOKEN` against the cloud's pin, so a later
  change could name a version the cloud does not speak, as
  `f4d79a9db` did] → This change names only what the pin marks, checked
  by hand against boomdrive-cloud's main. The check in the gate is out of
  scope (proposal.md).
- [The tests through the binary are in the check-tools tier, which no
  gate runs] → Each task names its test, and the verify stage runs the
  repository's whole checks once before the change lands.

## Migration Plan

None beyond the release. Deploying a release cut after this change makes
each host record its outcomes. A rollback to a release that speaks 1 to
3 stops new deliveries again, and keeps each outcome's outbox item for
the release after it. The deliveries already recorded stay in each
store's log, as every event does.
