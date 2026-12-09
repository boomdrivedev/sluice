# Proposal

## Why

sluice's main offers a version of its store's schema that the cloud does
not speak. `bolt/sluices-outcomes-are-events-of-its-store` landed as
`f4d79a9db` with `SPOKEN` in `crates/sluice-store/src/drive.rs` naming
versions 1, 2, 3 and 4. boomdrive-cloud's pin on main marks 1 to 3
spoken, and sluice's `ci.yml` cut v0.120.0 from that main. That breaks
`each-tool-offers-only-schema-versions-the-cloud-speaks@91d76824b72e`,
and the order that
`a-tools-store-schema-is-spoken-once-the-clouds-pin-on-main-marks-it@37ee35a78192`
gives a version: the tool's main, then the cloud's pin, then the
cloud's mark, then the tool's release.

## What Changes

- `SPOKEN` names versions 1, 2 and 3 alone. `schema/v4/` and the Rust
  generated from it stay. weir's commit checks each event against
  `SPOKEN`, so it refuses each version 4 event, naming the version, and
  no store records a delivery, a hand-over, a confirmation or a known
  name.
- `sluice host` does what the round already does where a delivery's
  commit fails: it says so on its log, naming the store, the submission
  and version 4, and leaves the outcome's outbox item for its next
  round. A wait still reports the submission's outcome from its record.
  No notice is pushed, `sluice inbox` hands nothing over, and a status
  gives no `delivery`.
- `Stores` takes the versions it opens each store speaking as a value,
  `SPOKEN` unless `Stores::speaking` gives others. Each unit test that
  commits a version 4 event opens its store speaking 1 to 4, so the
  store's deliveries stay proved, with weir's pack among them. The
  fakes' store and the conformance suite check no version, so every
  version stays open to them.
- Each test through the binary or the host process that needs a
  version 4 event committed moves to sluice's later change
  `every-host-delivers-sluices-outcomes-through-its-drives-store`, which
  names 4 in `SPOKEN` once the cloud's pin marks it. tasks.md names each
  one. A test through the binary proves what a host does while its
  stores speak 1 to 3.

## Capabilities

### New Capabilities

None.

### Modified Capabilities

- `outcome-deliveries`: an outcome is recorded as a delivery only where
  the versions that sluice gives as spoken name 4; otherwise nothing is
  recorded, the host's log names version 4, and the outbox item stays.

## Out of scope

- Naming 4 in `SPOKEN`, and each step through the binary that needs a
  delivery recorded: sluice's change
  `every-host-delivers-sluices-outcomes-through-its-drives-store`, which
  waits on boomdrive-cloud's mark of version 4 in its pin.
- A list of versions for the drive `local` alone that names 4. A version
  that the cloud's pin does not mark can change or go, and `local`'s log
  keeps each event committed to it, so a delivery committed there before
  the mark could keep a shape that later changes. The change
  `a-worktree-refuses-a-submission-from-any-but-its-named-submitter`
  rules the same for version 5.
- A notice pushed with no delivery recorded. The round pushes a notice
  only once its delivery stands, since only the store says what was
  handed over, as `sluices-outcomes-are-events-of-its-store`'s design,
  decision 4, gives it.
- v0.120.0, which offers version 4. Withdrawing a release is the
  operator's call; the next release cut from main offers 1 to 3.
- No file of `schema/v1/` to `schema/v4/` and no line of the generated
  Rust changes.

## Impact

- `crates/sluice-store/src/drive.rs`: `SPOKEN`, and `Stores`'s
  `spoken` and `speaking`.
- `crates/sluice-store/src/deliveries.rs` and `drive.rs`: the unit
  tests that commit a version 4 event speak 1 to 4, and a new one shows
  an add to a store that speaks 1 to 3 refused.
- `crates/sluice/tests/end_to_end/resident.rs`: the steps that need a
  delivery recorded go, and one test shows a landing that records none.
