# Proposal

## Why

A member starts a preview from the drawer of a landed bolt or a bolt in
flight, on a host they pick, and the drawer shows the preview's address
with Open and Stop, while the board shows only that a preview is up
(`a-preview-starts-from-the-drawer-of-landed-work-or-a-bolt`, in the
narrative `timber-deploys-the-cloud`). The cloud reads sluice's work from
sluice's store for the drive (`each-tool-keeps-its-own-store-for-each-drive`),
and today that store holds submissions, combinations, results, blames and
landings, and nothing of a preview. So the cloud cannot tell that a
preview is up, at which revision, or at which address. A preview still
decides nothing
(`a-preview-is-made-only-at-a-landed-revision-and-decides-nothing`): the
store records it for the person to open, and no gate, round or submission
reads it.

## What Changes

- Version 2 of sluice's store schema, in `schema/v2/`, holds three events
  of a preview: `v2.PreviewStarted`, once sluice starts the preview's
  command, naming its repository, its branch, its revision, its addresses
  and its id; `v2.PreviewUp`, once sluice reads that its command ended
  well; and `v2.PreviewEnded`, once sluice lets the preview go, naming how:
  `released`, `failed`, `gone` or `accepted`. Version 1 keeps its tree,
  since the cloud speaks it
  (`a-tools-store-schema-is-spoken-once-the-clouds-pin-on-main-marks-it`).
- `sluice preview` takes `--drive <id>`: the drive the preview belongs to,
  as its caller names it. The preview's record keeps it, and sluice never
  guesses it. A preview with no drive goes to the drive `local`. A drive
  that is not of a drive's form is refused before anything is made, as a
  submit refuses it.
- The preview's record keeps an id that sluice makes when it makes the
  preview, and the time sluice first read it up.
- `sluice host` commits each preview event to the store of the preview's
  drive once the preview's record took the act. Whichever of `sluice
  preview`, `sluice previews` and the host's own pass first reads a
  preview's command ended well records it up, and a preview whose up is
  not recorded yet is in play for the host's tick.
- The store keeps a table of previews, sluice's own, from the three
  events.

## Out of scope

- The cloud's pin of version 2, which marks it spoken: boomdrive-cloud's
  change for this bolt. A release of sluice offers version 2 only once the
  cloud's main speaks it
  (`each-tool-offers-only-schema-versions-the-cloud-speaks`). The release
  check that refuses a release otherwise stays out of scope, as it was for
  version 1.
- sluice starting and stopping a preview at the cloud's asking, under the
  preview's own lease (`sluice-starts-a-preview-only-at-the-clouds-asking`),
  and the drawer's Open and Stop that read these events. A later change of
  this family carries the cloud's ask, and with it the drive and the host
  that the member picks. Until it lands, a preview's drive is the one that
  its caller of `sluice preview` names.
- A preview that waits for room in the host's bound, and the host that
  runs a preview: no event of version 2 names either.
- sluice's move to weir's main, whose opening takes the versions the cloud
  speaks (`flume-events-lists-the-versions-the-cloud-speaks-apart-from-those-its-schema-holds`).
  sluice stays at its weir revision, whose generator writes version 2.

## Capabilities

### New Capabilities

None.

### Modified Capabilities

- `drive-store`: the schema holds versions 1 and 2; each preview's start,
  up and end is an event in the store of its drive, committed once its
  record took the act; a preview's up is recorded by the first read that
  sees it.
- `preview`: `sluice preview --drive <id>` names the preview's drive, the
  record keeps it, and a drive not of a drive's form is refused.

## Impact

- `schema/v2/`: `PreviewStarted`, `PreviewUp`, `PreviewEnded` and
  `shared.schema.json`.
- `crates/sluice-store`: the Rust weir writes for version 2, the store's
  `Event` and its table of previews, and a binding of the checkout seam
  that commits each preview event to its drive's store.
- `crates/sluice-seams`: a preview's record keeps its drive, its id and
  when it was read up, and the checkout seam records a preview up.
- `crates/sluice-core`: a preview's drive passed to its making; a
  preview's up recorded at each read and pass; a preview whose up is not
  recorded is in play.
- `crates/sluice`: `sluice preview --drive`, the host's request that
  carries it, and the binding that gives the checkout seam the stores.
- `crates/sluice-fakes`: the checkout fake's preview record keeps the drive,
  the id and the up.
- The site's `reference/commands.md` and `reference/state.md`, and the
  plugin's `using-sluice` reference for previews.
- Boom: the decision `a-previews-drive-is-the-one-its-caller-names`, and a
  new version of `each-event-of-sluices-store-is-one-kind-of-line-of-a-branchs-log`,
  proposed.
