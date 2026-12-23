# Proposal

## Why

The cloud defines each schema that it reads, and publishes it in
boomdrivedev/schemas
(`each-schema-the-cloud-reads-is-defined-in-the-cloud-and-published@59acd681838a`).
sluice still builds its store's events from a folder of its own,
`schema/`, a copy made by hand. The copy lacks the cloud's version 6, and
nothing in sluice's gate would see it differ from the published set.
`a-tool-builds-each-schema-only-from-its-pinned-set@1efdfff8b3be` lets a
tool build a schema only from the published set that it pins, and has its
gate fail a schema folder of its own.

## What Changes

- sluice's devenv shell pins boomdrivedev/schemas at
  `ac3cdcf11df06eff7eb14e14e7c8a3bf4425d736`, and names its folder in
  `SLUICE_PUBLISHED_SCHEMAS`, as weir, timber and flume pin it.
- sluice's folder `schema/` goes. Its versions 1 to 5 and 7 are, byte for
  byte, those of `stores/sluice/` at that commit, so no event that sluice
  writes today changes.
- The committed Rust of the store's events is what weir writes from the
  pinned set. It gains the cloud's version 6: `v6.RecordsWritten`,
  `v6.HostAlive` and `v6.RunsSigned`.
- sluice host opens each store speaking each version of the pinned set,
  1 to 7, and sluice keeps no list of versions of its own.
- The gate's `root:fence` fails a store's schema file anywhere in
  sluice's repository.
- The tasks' inputs and the release component's paths no longer name
  `schema/**`.

## Out of scope

- Writing or reading an event of version 6. The changes that keep a
  shared branch's records, a host's sign of life and a host's signed runs
  in the store write them, as `v7.GatesRecorded` waits for the change
  that records each branch's gates.
- Pinning a commit of the `stable` branch, and a check in the gate that
  holds the pin to it
  (`each-tool-offers-only-schema-versions-the-cloud-speaks@b31e31f4711e`).
  boomdrivedev/schemas has no `beta` or `stable` branch yet. The move
  waits on the cloud's change that publishes each schema set to its
  branch.
- Moving weir's pin. sluice's crates stay at weir `d9d6029e`, whose
  generator reads the published folder as it stands, `marks.json`
  included. The move to weir v0.5.0 is a change of its own.

## Capabilities

### New Capabilities

None.

### Modified Capabilities

- `drive-store`: the store's schema is the pinned set's, version 6
  included; sluice speaks each version of the set; the repository keeps
  no schema of its own.
- `releases`: the scenario of an input outside the component names a path
  that the dist tasks still read.

## Impact

- `devenv.yaml`, `devenv.lock` and `devenv.nix`: the pin and the
  variable.
- `crates/sluice-store`: the generated `events/`, `SPOKEN`, and the tests
  that read the schema's files.
- `schema/`: deleted.
- `.config/ast-grep/`, `check-fence.sh` and `moon.yml`: the fence's new
  rule.
- `crates/sluice-store/moon.yml`, `crates/sluice/moon.yml`,
  `nix/moon.yml`, `.config/timber.toml` and `check-release-cases.sh`: no
  `schema/**`.
- A build of sluice reads the committed Rust alone, so the pool's
  archives and the flake's package need neither the pin nor the variable.
- The tests of `sluice-store` that read the schema's files run in the
  devenv shell, which `sluice exec` and the gate already give them.
