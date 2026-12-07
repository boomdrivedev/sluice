# Design

## Context

See proposal.md for why. What shapes the approach:

- sluice's store for each drive holds version 1 of its schema, five
  events, each from one kind of line that a write appends to a branch's
  log (`each-event-of-sluices-store-is-one-kind-of-line-of-a-branchs-log`).
  `Recorded`, in `sluice-store`, wraps the records seam: once the records
  take a write, it commits the write's events to the store of each drive
  that the write's submissions carry.
- The cloud speaks sluice's version 1: its pin
  (`workers/control-plane/stores/sluice/pin.json` in boomdrive-cloud)
  marks it spoken at tree `a41c36e5`. A spoken version keeps its tree
  (`a-tools-store-schema-is-spoken-once-the-clouds-pin-on-main-marks-it`).
  flume added events in a version 2 folder that holds only them and its
  shared definitions.
- A preview is no branch's record. The checkout seam keeps it, one record
  for each revision on the host, named `preview/<12 hex digits>`. Its
  state is read from its record and its command's run each time, never
  kept: nothing writes that it came up. A preview decides nothing
  (`a-preview-is-made-only-at-a-landed-revision-and-decides-nothing`).
- `sluice preview`, `sluice previews` and `sluice release` run in `sluice
  host`, on a binding that the host gives the drives' stores. The host's
  pass releases each preview that nobody can use, apart from its rounds,
  and its tick counts such a preview as in play.
- sluice takes weir at `184d9747`. Its generator writes a module for each
  version, and its opening of a store takes no list of the versions the
  cloud speaks.

## Goals / Non-Goals

**Goals:**

- Each preview that sluice starts has a start, an up and an end in the
  store of the drive that its caller named.
- One pattern for both kinds of record: a binding of a seam commits each
  act to the drive's store once the seam's record took it.

**Non-Goals:**

- No reader of the store's previews, and no change to what `sluice
  previews` prints.
- No waiting state and no host in the store.
- No event for a preview made by an earlier sluice.

## Decisions

### 1. Version 2 holds three events of a preview

`schema/v2/` holds `PreviewStarted`, `PreviewUp` and `PreviewEnded`, and a
`shared.schema.json` with the definitions they share. Each event's
permission is `sluice.preview`. `schema/v1/` keeps every byte.

- `v2.PreviewStarted`: `repository`, `branch` (the branch it was asked
  through), `preview` (its id), `revision`, `addresses` (a map of each
  label to its address, filled in) and `started_at`.
- `v2.PreviewUp`: `repository`, `preview` and `up_at`.
- `v2.PreviewEnded`: `repository`, `preview`, `how` and `ended_at`. `how`
  is one of `released`, `failed`, `gone` and `accepted`.

`shared.schema.json` copies `repository`, `branch` and `revision` from
version 1, since an event refers only to its own version's shared file,
and adds `preview`: a UUID, 36 lowercase characters, version 4. `addresses`
is an object whose `additionalProperties` is a text of one character or
more, which weir reads as a map. Each time is a `date-time`.

Alternatives:

- The three events in version 1. Not taken: the cloud speaks version 1,
  so its tree stays.
- One event, `v2.PreviewChanged`, with a state. Not taken: an end names
  how, and a start names what an up and an end do not; one event would
  carry fields that hold nothing in two of its three states. Three events
  follow flume's `StageStarted` and `StageEnded`.
- `ports` and `names` in the start. Not taken: each address holds what a
  person opens, and a port is the host's.

### 2. A preview has an id of its own

The checkout seam makes a UUID of version 4 when it makes a preview's
record, from the system's random source, and the record keeps it. Each
event names the preview by it. A preview's name is unique on one host
only, and one drive's store takes the events of every host attached to
the drive.

Alternatives: the repository and the revision, which two hosts' previews
of one revision share; the name and the host, which puts a host in every
event.

### 3. A preview's drive is the one its caller names

`sluice preview --drive <id>` names the drive, checked by the parser that
`sluice submit --drive` takes. `Request::Preview` carries it to `sluice
host`, and the checkout seam's `preview` keeps it on the record it makes.
A preview with no drive goes to `local`. Asking again gives back the
preview as its record has it, drive included. This is the rule of a
submission's drive (`a-submissions-drive-is-the-one-its-caller-names`),
held for a preview in `a-previews-drive-is-the-one-its-caller-names`.

Alternatives: the drive of a submission on the branch, or one drive for
the host. Not taken: each guesses, which the submission's rule refused
for the same reasons.

### 4. A binding of the checkout seam commits each preview event

`Previewed<C>`, in `sluice-store` beside `Recorded`, wraps the checkout
seam. Each method asks the seam it wraps. Where the seam's record took a
preview's act, it commits that act's event to the store of the preview's
drive:

| The seam's call | Event |
|---|---|
| `preview_run`, which keeps the command's run on the record | `v2.PreviewStarted` |
| `preview_up` that recorded the preview up | `v2.PreviewUp` |
| `release_preview` that released it, given no output | `v2.PreviewEnded`, `released` |
| `release_preview` that released it, given the command's output | `v2.PreviewEnded`, `failed` |
| `release_gone` of a preview that it freed | `v2.PreviewEnded`, `gone` |
| `free` of a preview | `v2.PreviewEnded`, `accepted` |

It reads the preview's record before the call, since a release removes
it. It commits only for a preview whose record holds an id. It commits an
end only where the record held a run and no output of a failed command,
so a preview ends once. A call that fails commits nothing. Each time is
the binding's clock when it commits. A commit that fails is said once
through `Stores::say`, naming the store and the preview, and the call's
answer stands. A binding made outside `sluice host` wraps the seam alone
and commits nothing.

This departs from
`each-event-of-sluices-store-is-one-kind-of-line-of-a-branchs-log`: a
preview's events come from its record, which no branch's log holds. A
preview decides nothing, so no line of a branch's log records it. The
decision `sluices-store-records-a-preview-by-its-start-its-up-and-its-end`
holds the change.

Alternatives:

- A line in the branch's log for each act, read by `written::events` as
  the others are. Not taken: a preview is the host's, not the branch's,
  and its up is no write of the branch.
- A seam of its own that sluice-core calls after each act. Not taken: each
  binding and each fake gains a seam, and the core then holds the store's
  concern, which `Recorded` keeps out of it.

### 5. The first read that sees a preview up records it

The checkout seam gains `preview_up(name, at)`. It keeps `up`, the time,
on the preview's record once, and answers whether it did. sluice-core's
`Sluice::record_previews_up` reads each preview whose record holds a run
and no `up`. Where the run ended with every check passed and none timed
out, the state that reads `up`, it calls `preview_up`. It takes the
branch's lock as `release_unusable_previews` does, never waiting: a
preview whose branch a round holds is left to a later read.

`sluice preview` records ups after its command starts, at each look
while `--wait` waits, and before it prints. `sluice previews` and
`pass::release` record ups beside their release of unusable previews.
`previews_in_play` counts a preview whose run ended well and whose record
holds no `up`, read from its record and its run alone, so the host's tick
takes a pass for it and starts no process to know it.

Alternatives: an up recorded only under `--wait`, which misses a preview
asked without it; a watch of each preview's run, a task for each preview
that the idle host keeps.

### 6. The store's table of previews

`tables::schema()` adds the table `previews`, keyed by `preview`, with
`repository`, `branch`, `revision`, `addresses`, `started_at`, `up_at`,
`ended_at` and `how`, the last three able to hold nothing.
`v2.PreviewStarted` writes the row by its key. `v2.PreviewUp` sets
`up_at`, and `v2.PreviewEnded` sets `ended_at` and `how`, of the row with
that key; with no such row they write nothing. No command reads the
table.

### 7. The record's new fields

The places profile's record of a preview gains `drive`, `id` and `up`,
each left out where it holds nothing. `PreviewPlace` gives the three. A
record that an earlier sluice wrote reads with none of them. The
checkout fake keeps the same, its ids made in order so a test can name
them.

## Risks / Trade-offs

- [A drive's store that syncs pushes a version 2 event before the cloud
  speaks version 2. The object refuses it, and the copy keeps it and the
  events after it] → Only a sluice built from this bolt commits version 2.
  A release of sluice offers it only once boomdrive-cloud's main speaks
  version 2 (`each-tool-offers-only-schema-versions-the-cloud-speaks`).
  A host that runs the bolt's sluice against a store that syncs does so
  to test the cloud's pin.
- [A new table changes the store's schema, so LiveStore materializes the
  state of an existing store again from its event log] → A test opens a
  store that the five tables of version 1 made, with the new schema, and
  reads its rows.
- [A sluice built before this change opens a store that holds version 2
  events, after a rollback] → Removing `host/stores/` loses nothing sluice
  reads, as the site's `reference/state.md` says.
- [A failed preview whose release fails stays started and not up in the
  store until its failure is accepted] → `sluice previews` shows the
  release that failed, and the end comes with the accept.
- [A start, an up and an end take their times from the binding's clock,
  not the core's] → Each time is within one call of the act.

## Migration Plan

Nothing to move. A preview record that an earlier sluice wrote reads as
one with no drive and no id, and makes no event. The host process that a
newer command starts reads every record as it was.
