# Proposal

## Why

The cloud's page reads a submission, its verdicts and its landing from
sluice's store as they happen (boomdrive-cloud's `design/roadmap.md`, wave 1,
step 8). sluice host commits each of them to a store of a drive since S1, but
every repository goes to the drive `local`, which never syncs, and sluice opens
the store in its own way. This change is S2 of that roadmap. W3 landed the one
way a tool opens its store for a drive and syncs it while `host.toml` names the
drive, so sluice can now sync. sluice cannot tell from the host which drive a
repository belongs to, so the caller of a submit names it.

## What Changes

- `sluice submit` takes `--drive <id>`: the drive that the submission's work
  belongs to. sluice keeps the drive in the submission's record, and never
  guesses it. A submission with no drive goes to the drive `local`. A drive id
  that is not of a drive's form is refused before anything is read.
- sluice host commits each event to the store of each drive that the
  submissions it names carry: a submission's own event to its drive's store,
  and a combination's, a result's and a landing's to the store of each drive
  among its submissions.
- sluice host opens each drive's store through `weir-resident`, in the same
  folder as before. The store syncs with its object in the cloud while an
  account's `host.toml` names its drive, and has no backend otherwise. The
  drive `local` never syncs. The backend follows `host.toml` at the next
  commit, with no restart.
- sluice takes weir's crates at the weir revision that holds
  `fix--weir-resident-keeps-its-rules`, and LiveStore's Rust crates at the
  source and revision that weir's workspace names, in the same commit.
- A proof against the cloud's Worker in its local stage: a submission with a
  drive lands on one attached host, and a second host attached to the same
  drive reads its submission, its combination, its result and its landing
  from the cloud.

## Out of scope

- flume passing the drive. flume passes the drive of the launch that made the
  place in F4, `flume-takes-a-launch-from-its-store-under-a-lease`, the change
  where flume takes launches from the cloud's offer. Until it lands, a
  submission that flume makes carries no drive and stays on the host.
- A drive for a submission taken in from a pull request. Such a submission
  carries no drive, as it carries no trace context, and stays on the host. A
  later change carries the drive through the request.
- The release check that refuses a release which offers a schema version the
  cloud does not speak (`each-tool-offers-only-schema-versions-the-cloud-speaks`).
  C3 names the contract, and its owner is decided where it is built.
- Any reader of the store, and the store in place of the branch's records
  (`a-branchs-records-are-events-in-sluices-store`). This change syncs the
  store and keeps the records as they are.
- A new version of the store's schema. Version 1 stays as C3 pins it, and the
  drive is the store's, not an event's field.

## Capabilities

### New Capabilities

None.

### Modified Capabilities

- `drive-store`: a submission's drive is the one its submit names; each event
  goes to the store of each drive among its submissions; a submission with no
  drive goes to `local`; each drive's store opens through `weir-resident` and
  syncs while `host.toml` names its drive.

## Impact

- `crates/sluice`: the submit command's `--drive`, the host's request that
  carries it, and the accounts' folder, key store and calls' words that the
  host process gives its stores.
- `crates/sluice-core`: the submit's and the group's requests, and the
  submission's record, carry the drive.
- `crates/sluice-store`: a write's events are routed by drive, and each
  drive's store opens through `weir-resident`; its own way to open a store
  goes. A test against the cloud's local stage, and the moon task `store:cloud`
  that runs it.
- Dependencies: `weir-resident` and `weir-attach` join weir's crates at weir's
  revision that holds `fix--weir-resident-keeps-its-rules`. LiveStore's crates
  move to `afterthought/livestore-contrib` at
  `cf7fd4cb121b046e8785303ec9d06faf3b9b75e5`. The flake names their hashes.
- The site's `reference/commands.md` and `reference/state.md`, and the plugin's
  `using-sluice` reference for submit.
- Boom: the decision `a-submissions-drive-is-the-one-its-caller-names`,
  proposed.
- The proof needs the cloud's change `the-cloud-pins-each-tools-store-schema`
  landed, so that the cloud's object accepts sluice's version 1.
