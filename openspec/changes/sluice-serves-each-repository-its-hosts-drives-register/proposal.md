# Proposal

## Why

`sluice host` serves a repository only once a command of sluice's ran in
it there, since only a command adds it to the host's index. A machine set
aside for checks runs no command, so it takes no run of any repository.
The accepted invariant
`one-sluice-serves-every-repository-on-a-host@c122dfd48228` has a host
serve each repository that a command asks about and each that its drives
register.

## What Changes

- `sluice host` serves each repository that an account's `host.toml`
  registers to a drive the file names, where the host keeps a clone of
  it that has sluice, as it serves one that a command ran in. It looks
  at its queues, claims and runs its checks within the host's room, and
  finds it for the cloud's ask of a preview.
- The clone is the host's one clone under `[clones] root`. The runner
  makes it (`a-connected-host-clones-each-repository-registered-to-its-drives@95c962e424ad`);
  sluice makes none.
- A repository registered while `sluice host` runs is served with no
  restart and no command. One that no drive registers any more is served
  only where the host's index lists it. A preview the cloud asked for
  there stands until its stop or its lease's end, when the host releases
  it.
- A host with no `[clones] root` whose drives register repositories says
  so once in its log, naming the key.
- `sluice previews` and `sluice wait` in a registered repository are
  answered as in one that the index lists.
- No setting of the host names a repository, and serving one calls no
  remote.

Out of scope:

- A new way for a host to learn what another machine submitted. sluice
  asks a remote only for an act, or at the refresh of the copies where
  the host turns it on
  (`a-remote-is-asked-once-a-tick-and-an-idle-one-once-a-minute@9a7d29380509`).
  So a machine that runs no command turns on `[clones] refresh`, a
  setting that stands today, while a branch's records are refs on its
  remote. The changes that keep those records in the drive's store bring
  them by the store's sync; the first is
  `sluice-keeps-a-branchs-records-and-signs-of-life-in-its-store-alone`.
- Which checks a machine takes. The sibling change on this bolt,
  `a-policy-keeps-a-check-to-a-named-pool-of-hosts`, does that. This
  change waits on nothing of it.
- Making, fetching anew or removing a clone, which stays the runner's.

## Capabilities

### New Capabilities

- `registered-repositories`: which repositories `sluice host` serves
  because the host's drives register them, how it finds the clone of
  each, and how it follows a change of what is registered.

### Modified Capabilities

- `host-daemon`: `sluice daemon` moves each repository that the host's
  drives register beside each that its index names, and the work that
  other machines submit to either.
- `resident-reads`: a listing of previews or a wait finds no queue only
  where the host serves none of the repository, by its index or its
  drives.

## Impact

- `crates/sluice-store/src/drive.rs`: the registered repositories of the
  host's accounts, read beside `Accounts::holding`.
- `crates/sluice/src/host_process/`: a new `registered.rs`; `index.rs`,
  `mod.rs` and `upkeep.rs`, which list and scan what the host serves.
- Site: `reference/configuration.md`, `reference/commands.md`,
  `reference/state.md` and `guides/executors-and-systems.md`.
- No record, event, setting or socket message changes shape, and no
  dependency is added. A host attached to no account serves what it
  serves today.
- An attached host serves every registered repository it has cloned, so
  a person's machine takes runs of repositories no command ran in there,
  where its signer is one their policies trust.
