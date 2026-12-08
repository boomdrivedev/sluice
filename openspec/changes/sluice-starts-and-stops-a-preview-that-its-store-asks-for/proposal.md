# Proposal

## Why

A member starts a preview from the drawer of a landed bolt or a bolt in
flight, on a host they pick, and stops it there
(`a-preview-starts-from-the-drawer-of-landed-work-or-a-bolt`). sluice
starts a preview for the cloud only when an event in its store asks,
under the preview's own lease, and stops only a preview that the cloud
asked for (`sluice-starts-a-preview-only-at-the-clouds-asking`). Today
sluice's store records a preview's start, up and end, and holds no ask:
nothing that the cloud writes starts or stops a preview, and a host that
cannot run one has no way to say why. boomdrive-cloud's change
`a-bolts-drawer-offers-a-preview-launch` writes the ask and the stop and
waits on this unit for version 3 of sluice's store, whose shape its
design, decision 1, gives (`the-cloud-leads-each-stores-schema`).

## What Changes

- Version 3 of sluice's store schema, in `schema/v3/`, holds three events,
  in the cloud's names and fields: `v3.PreviewAsked` and
  `v3.PreviewStopAsked`, which the drive writes under
  `boomdrive.preview.ask`, and `v3.PreviewDeclined`, which a host writes
  under `sluice.preview`, naming what it lacks. Versions 1 and 2 keep
  their trees.
- `sluice host` serves the store of each drive that an account's
  `host.toml` names from its start, not only from its first commit, and
  follows the asks in it that name this host.
- An ask is taken as a `sluice preview` of its branch and revision is:
  the preview is made under the ask's id, belongs to the ask's drive and
  keeps the ask's lease, waits for room in the host's bound as any
  preview, and records its start, up and end in the drive's store as
  version 2 gives them.
- A host that cannot run an ask declines it once, naming the first thing
  it lacks: no repository of that name, a branch or a revision it cannot
  preview, a policy with no preview, or a preview of the revision already
  standing under another id.
- A stop ends the preview its ask made. A preview made for an ask ends at
  its lease's end. Each ends as `released`, as a release at its caller's
  asking does. A stop of an ask whose preview never started ends it too,
  so each ask that a host takes up ends with an answer.
- `sluice host` does not end idle while an account's `host.toml` attaches
  it to a drive, so an ask reaches it and a lease ends on time.
- The store keeps a table of the asks, sluice's own, and `sluice
  previews` lists the lease of a preview made for an ask.

## Out of scope

- The cloud's side: the drawer, the drive's moves `askPreview` and
  `stopPreview`, the permission `boomdrive.preview.ask`, the cloud's pin
  of versions 2 and 3, and the tables a member's page reads. That is
  boomdrive-cloud's change `a-bolts-drawer-offers-a-preview-launch`,
  whose task 1.1 waits on this change on sluice's main.
- A release of sluice that offers versions 2 and 3 before the cloud's
  main speaks them: no release check refuses it yet, as for version 1
  (`each-tool-offers-only-schema-versions-the-cloud-speaks`).
- A live test of an ask through the cloud: it waits until the cloud's
  main speaks version 3, and then extends `store:cloud`.
- What starts `sluice host` on a host once it is attached: the service
  manager does (`the-service-manager-starts-each-resident`), and `flume
  host attach` is flume's.
- Renewing a lease, a second preview of one revision on one host, and a
  check that the host writing a decline is the host the ask named, each
  of which the cloud's change leaves out too.

## Capabilities

### New Capabilities

- `preview-asks`: how `sluice host` takes the cloud's ask of a preview,
  declines one it cannot run, stops one at the cloud's asking, and ends
  one at its lease's end.

### Modified Capabilities

- `drive-store`: the schema holds version 3; `sluice host` serves each
  attached drive's store from its start; the store keeps a table of the
  asks; a stopped ask whose preview never started has an end.
- `preview-release`: a preview made for an ask ends at a stop the store
  asks or at its lease's end; `sluice previews` lists its lease.
- `host-process`: the host process does not end idle while a `host.toml`
  attaches it to a drive.

## Impact

- `schema/v3/`: `PreviewAsked`, `PreviewStopAsked`, `PreviewDeclined` and
  `shared.schema.json`.
- `crates/sluice-store`: the Rust weir writes for version 3; the store's
  `Event` and its table of asks; the stores opened from the host's start
  for each attached drive, with the host's id that each drive's
  `host.toml` gives; a watch of a drive's open asks; a decline committed.
- `crates/sluice-seams`: a preview's record keeps its lease, and
  `Checkout::preview` takes the ask's id and lease.
- `crates/sluice-core`: `Sluice::make_preview` takes them; a preview whose
  lease has ended is released by the release apart from the passes.
- `crates/sluice`: the host process's asks module, which follows each
  served drive's asks, wakes the repository each names, and takes,
  declines, stops and ends them; `sluice preview`'s run given an ask; the
  scheduler's wake at a lease's end; the idle end that an attachment
  holds off; `sluice previews` listing a lease.
- `crates/sluice-fakes`: the checkout fake keeps an ask's id and lease.
- The site's `reference/state.md` and `reference/commands.md`, and the
  plugin's `using-sluice` reference for previews.
- Boom: the decision that sluice takes a preview's ask from its store,
  and new versions of `an-idle-host-process-ends` and
  `sluices-store-records-a-preview-by-its-start-its-up-and-its-end`,
  proposed.
