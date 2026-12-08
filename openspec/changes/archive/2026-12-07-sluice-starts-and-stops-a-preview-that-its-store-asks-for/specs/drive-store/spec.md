## ADDED Requirements

### Requirement: Version 3 of the store's schema holds a preview's ask, its stop and its decline

The folder `schema/v3/` SHALL hold `v3.PreviewAsked` and `v3.PreviewStopAsked`, each naming the permission `boomdrive.preview.ask`, and `v3.PreviewDeclined`, naming `sluice.preview`, each closed and with the fields that the cloud gives it. Versions 1 and 2 SHALL keep every file of `schema/v1/` and `schema/v2/` as it is.

#### Scenario: weir reads the three versions

- **WHEN** `weir schema gen schema --rust <folder>` runs at the root of sluice's repository, with weir at the revision that sluice's crates take
- **THEN** it exits 0, the Rust it writes holds the events of versions 1 and 2 as before, and it holds `v3.PreviewAsked`, `v3.PreviewStopAsked` and `v3.PreviewDeclined`

#### Scenario: Each ask event's examples read as its schema gives them

- **WHEN** a test reads each example that a file of `schema/v3/` gives through the event's generated Rust type, and writes it back
- **THEN** each example comes back as the same JSON value

#### Scenario: An ask's fields

- **WHEN** the files of `schema/v3/` are read
- **THEN** `v3.PreviewAsked` requires `preview`, `repository`, `branch`, `revision`, `host`, `member`, `asked_at` and `expires_at`; `v3.PreviewStopAsked` requires `preview`, `repository`, `member` and `asked_at`; and `v3.PreviewDeclined` requires `preview`, `repository`, `lacks` and `declined_at`

### Requirement: sluice host serves the store of each drive a host.toml names

`sluice host` SHALL open the store of each drive that an account's `host.toml` names when it starts and when a `host.toml` of the accounts folder changes, before any submission or preview names the drive, and SHALL hold it open and syncing for as long as it runs. A drive that no `host.toml` names SHALL open at its first commit, as before.

#### Scenario: An attached host with nothing queued

- **WHEN** `sluice host` starts on a host whose account's `host.toml` names the drive `d1`, and no submission or preview names `d1`
- **THEN** `host/stores/sluice_d1/` is open, its lock held by the host process

#### Scenario: A host.toml written while sluice host runs

- **WHEN** `sluice host` runs, and an account's `host.toml` that names the drive `d2` is then written
- **THEN** within two seconds `host/stores/sluice_d2/` is open, with no restart and no commit to it

### Requirement: The store keeps each ask with what became of it

The store of a drive SHALL keep one row of each ask, by its preview's id: its repository, branch, revision, host, member, ask's time and lease's end, and, once its events come, its stop's time, its decline's time and words, its start's time and its end's time. Each SHALL keep its first write. An event of a preview that no ask named SHALL write no row of the asks.

#### Scenario: An ask taken and stopped

- **WHEN** the store of `d1` holds an ask of a preview, its `v2.PreviewStarted`, a stop of it and its `v2.PreviewEnded`
- **THEN** the store's row of the ask names its repository, branch, revision, host, member, ask's time and lease's end, and holds the stop's, the start's and the end's times, with no decline

#### Scenario: A preview no ask named

- **WHEN** a caller's `sluice preview main <R2> --drive d1` starts and is released
- **THEN** the store of `d1` holds no row of the asks

#### Scenario: A second stop

- **WHEN** the store holds two stops of one ask, at 10:30 and at 10:40
- **THEN** the ask's row holds the stop's time 10:30

## MODIFIED Requirements

### Requirement: A preview's events go to the store of its drive

`sluice host` SHALL commit each event of a preview to the store of the preview's drive alone, in the order of its acts, and those of a preview with no drive to `sluice_local`. An ask's preview SHALL belong to the drive whose store holds the ask. A preview whose command never started, and one made by an earlier sluice whose record holds no id, SHALL have no event, but for the end of an ask's preview stopped before it started.

#### Scenario: A preview that names a drive

- **WHEN** a caller runs `sluice preview main <R2> --drive d1`, the preview comes up and its caller releases it
- **THEN** `host/stores/sluice_d1/` holds its `v2.PreviewStarted`, `v2.PreviewUp` and `v2.PreviewEnded`, and `host/stores/sluice_local/` holds none of them

#### Scenario: A preview that names no drive

- **WHEN** a caller runs `sluice preview main <R2>` and its command starts
- **THEN** `host/stores/sluice_local/` holds its `v2.PreviewStarted`

#### Scenario: A preview that never started

- **WHEN** a caller is stopped while its preview waits for room in the host's bound, and the preview is then released
- **THEN** no store holds an event of that preview

#### Scenario: An ask's preview

- **WHEN** the store of `d1` holds an ask naming this host, and its preview comes up
- **THEN** `host/stores/sluice_d1/` holds its `v2.PreviewStarted` and `v2.PreviewUp`, and `host/stores/sluice_local/` holds none of them

### Requirement: A drive's store syncs while an account's host.toml names its drive

A drive's store SHALL sync with its object in the cloud while a `host.toml` in flume's accounts folder, `$XDG_CONFIG_HOME/flume/accounts/<account>/host.toml`, names the drive. It SHALL have no backend while no `host.toml` names it. The drive `local` SHALL never sync. `sluice host` SHALL take a change of `host.toml` once the file changes and at the drive's next commit, with no restart.

#### Scenario: A landing reaches the cloud

- **WHEN** a host whose `host.toml` names the drive `d1` lands a submission that names `d1`, with the cloud's Worker in its local stage
- **THEN** a second host attached to `d1` reads the submission's `v1.Submitted`, `v1.Combined`, `v1.Judged` and `v1.Landed` from its own copy of `sluice_d1`, and neither host's store folder holds a sync token

#### Scenario: A drive that no host.toml names

- **WHEN** a submission that names `d1` lands on a host with no `host.toml`
- **THEN** `sluice_d1` holds its events and has no backend, and nothing of it leaves the host

#### Scenario: The host attaches while sluice host runs

- **WHEN** `sluice_d1` is open with no backend, an account's `host.toml` that names `d1` is then written, and a write commits to `sluice_d1`
- **THEN** `sluice_d1` syncs with its object in the cloud from that commit on

#### Scenario: The host attaches with nothing to commit

- **WHEN** `sluice_d1` is open with no backend, and an account's `host.toml` that names `d1` is then written, with no write after it
- **THEN** within two seconds `sluice_d1` holds the cloud's object as its backend

### Requirement: A preview let go is an ended event

Once sluice lets a preview go, the store of its drive SHALL hold one `v2.PreviewEnded` event naming the repository, the preview's id, how it ended and when. How SHALL be `released` for a release at its caller's asking, at a stop or at its lease's end, `failed` for a release because its command failed, timed out or was lost, `gone` for a free because its checkout was gone, and `accepted` for a free with `--accept-failure`. A release that fails SHALL end nothing.

#### Scenario: Released at its caller's asking

- **WHEN** a preview of `R2` is up and its caller runs `sluice release` of it
- **THEN** the store holds `v2.PreviewStarted`, `v2.PreviewUp` and `v2.PreviewEnded` naming `released`, in that order

#### Scenario: A command that fails

- **WHEN** a preview's command exits 1, and sluice releases the preview for it
- **THEN** the store holds `v2.PreviewStarted` and then `v2.PreviewEnded` naming `failed`

#### Scenario: A checkout removed by hand

- **WHEN** a preview's checkout is removed with `git worktree remove`, and the next `sluice previews` frees it
- **THEN** the store holds a `v2.PreviewEnded` event for it naming `gone`

#### Scenario: A release that fails, then accepted

- **WHEN** a preview's release command fails, and the operator then runs `sluice release <preview> --accept-failure`
- **THEN** the store holds no `v2.PreviewEnded` event for the failed release, and one naming `accepted` once it is freed

#### Scenario: An ask's preview at its lease's end

- **WHEN** an ask's preview is up and its lease's end passes
- **THEN** the store holds its `v2.PreviewStarted`, `v2.PreviewUp` and `v2.PreviewEnded` naming `released`, in that order
