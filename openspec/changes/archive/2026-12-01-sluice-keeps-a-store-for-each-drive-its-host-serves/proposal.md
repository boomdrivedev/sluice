# Proposal

## Why

Each tool keeps its own store for each drive
(`each-tool-keeps-its-own-store-for-each-drive`), and the cloud's page will
read a submission, its verdicts and its landing from sluice's store as they
happen (boomdrive-cloud's `design/roadmap.md`, wave 1, step 8). sluice has no
store yet. This change is S1 of that roadmap: sluice gets its store's schema,
and `sluice host` commits each submission, verdict and landing to the store
of the drive that the repository belongs to. W1 landed weir's generator, so
sluice can now write its schema and generate its Rust from it.

## What Changes

- sluice's store has a schema in sluice's repository, at `schema/`: closed
  JSON Schema, one folder for each version, as weir reads it. Version 1 holds
  five events, each the store's form of one kind of line in a branch's log:
  `v1.Submitted`, `v1.Combined`, `v1.Judged`, `v1.Blamed` and `v1.Landed`.
  Each names the one permission it needs.
- A new crate, `sluice-store`, holds the Rust that `weir schema gen` writes
  from the schema, the store's own tables, and the one way sluice opens a
  drive's store and commits to it. A test holds the committed Rust to what
  weir's generator writes from the schema.
- `sluice host` commits an event to the drive's store for each submission,
  combination under test, result, blame and landing that it writes to a
  branch's records, once the write stands. A write that is refused or
  changes nothing commits nothing.
- A host that is not attached serves one drive, its own, named `local`.
  `sluice host` keeps that drive's store as `sluice_local` in its own folder,
  and it is the one process on the host that leads it. The store has no
  backend.
- The branch's records stay as they are, and every reader still reads them.
  The store sits beside them.
- sluice moves to Rust 1.99.1, which LiveStore's Rust client needs, and takes
  weir's crates at the revision where W1 landed.

## Out of scope

- Syncing the store through the cloud. It waits on W3
  (`weir-opens-a-tools-store-and-syncs-it-while-attached`) and S2
  (`sluices-store-syncs-a-landing-live`).
- Which drive a repository of an attached host belongs to. `host.toml` names
  an attached host's drives, and it waits on W2
  (`weir-keeps-a-hosts-attachment-and-signs-its-requests`) and F2
  (`flume-host-attach-attaches-the-host`). sluice reads it in S2.
- The one way that every tool opens its store for a drive: its store id, its
  folder and its leader. W3 builds it, and S2 moves sluice to it.
- Each end's check of an event against its version's limits at run time. W3
  builds the tool's check.
- The cloud's TypeScript from sluice's schema, and the pin of the schema by
  revision. They wait on C3 (`the-cloud-pins-each-tools-store-schema`).
- Any reader of the store, and the store in place of the branch's records
  (`a-branchs-records-are-events-in-sluices-store`). A later change makes the
  store the records. No change of wave 1 does it.
- Withdrawals, conflicts, a forge's refusal of a landing, and a queue carried
  to another home. A later version of the schema adds them.

## Capabilities

### New Capabilities

- `drive-store`: sluice's store for each drive that its host serves: the
  schema's events, the Rust generated from it, when `sluice host` commits an
  event, and where the store is kept on the host.

### Modified Capabilities

None. No requirement of a capability changes: every reader still reads the
branch's records, and `sluice host` keeps its store as part of its own state.

## Impact

- New: `schema/v1/` (the store's schema), `crates/sluice-store` (a crate and
  the moon project `store`), its generated Rust in
  `crates/sluice-store/src/events/`.
- `crates/sluice`: the binding that `sluice host` makes of a repository
  commits through the drive's store, and the host process opens the store
  and shuts it when it ends or hands over.
- Dependencies: LiveStore's Rust client from livestore-contrib at
  `a5346d4ac60f9046f39a10353dbe199e20703e39`, the revision weir's tests build
  against, and weir's crates, `weir-schema` among them, from
  `boomdrivedev/weir` at `1170d080929c3fc2471d14c8b3a00ac59cceaf5f`.
- Toolchain: `.prototools` and `rust-toolchain.toml` name Rust 1.99.1.
- The flake's package names the hashes of the new git dependencies.
- The site's `reference/state.md` names the store's folder.
