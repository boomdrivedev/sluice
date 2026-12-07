## ADDED Requirements

### Requirement: Version 2 of the store's schema holds a preview's events

The folder `schema/v2/` SHALL hold three events, each naming the permission `sluice.preview`: `v2.PreviewStarted`, `v2.PreviewUp` and `v2.PreviewEnded`. Each SHALL be closed. Version 1 SHALL keep its five events and every file of `schema/v1/` as it is, since the cloud speaks it.

#### Scenario: weir reads both versions

- **WHEN** `weir schema gen schema --rust <folder>` runs at the root of sluice's repository, with weir at the revision that sluice's crates take
- **THEN** it exits 0, the Rust it writes holds the five events of version 1 as before, and it holds `v2.PreviewStarted`, `v2.PreviewUp` and `v2.PreviewEnded`

#### Scenario: Each preview event's examples read as its schema gives them

- **WHEN** a test reads each example that a preview event's file gives through the event's generated Rust type, and writes it back
- **THEN** each example comes back as the same JSON value

### Requirement: Each preview started is a started event

Once sluice starts a preview's command, the store of the preview's drive SHALL hold one `v2.PreviewStarted` event for it. The event SHALL name the repository, the branch the preview was asked through, its revision, its id, each of its addresses by its label, and when its command started.

#### Scenario: A preview's command starts

- **WHEN** a caller runs `sluice preview main <R2>` in the repository `o/r`, whose policy at `R2` names the address `web`, and its command starts
- **THEN** the store holds one `v2.PreviewStarted` event naming `o/r`, `main`, `R2`, the preview's id and the address `web` filled in as `sluice preview` prints it

#### Scenario: Asked again

- **WHEN** a caller asks for the preview of `R2` a second time, after its command started
- **THEN** the store still holds one `v2.PreviewStarted` event for it

### Requirement: A preview read up is an up event

Once sluice first reads that a preview's command exited 0, the store of its drive SHALL hold one `v2.PreviewUp` event naming the repository, the preview's id and when sluice read it so. `sluice preview`, `sluice previews` and the host's own pass SHALL each record it, whichever reads it first. A preview whose command exited 0 and whose up is not recorded SHALL be in play for the host's tick.

#### Scenario: Up with no command run after it

- **WHEN** a caller runs `sluice preview main <R2>` without `--wait`, it returns while the command runs, the command then exits 0, and no command of sluice runs after it
- **THEN** the store holds one `v2.PreviewUp` event for the preview after the host's next pass, after its `v2.PreviewStarted`

#### Scenario: Read up twice

- **WHEN** a preview's command exits 0, and `sluice previews` then runs twice
- **THEN** the store holds one `v2.PreviewUp` event for the preview

#### Scenario: A failed command is never up

- **WHEN** a preview's command exits 1
- **THEN** the store holds no `v2.PreviewUp` event for the preview

### Requirement: A preview let go is an ended event

Once sluice lets a preview go, the store of its drive SHALL hold one `v2.PreviewEnded` event naming the repository, the preview's id, how it ended and when. How SHALL be `released` for a release at its caller's asking, `failed` for a release because its command failed, timed out or was lost, `gone` for a free because its checkout was gone, and `accepted` for a free with `--accept-failure`. A release that fails SHALL end nothing.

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

### Requirement: A preview's events go to the store of its drive

`sluice host` SHALL commit each event of a preview to the store of the preview's drive alone, in the order of its acts, and those of a preview with no drive to `sluice_local`. A preview whose command never started, and one made by an earlier sluice whose record holds no id, SHALL have no event.

#### Scenario: A preview that names a drive

- **WHEN** a caller runs `sluice preview main <R2> --drive d1`, the preview comes up and its caller releases it
- **THEN** `host/stores/sluice_d1/` holds its `v2.PreviewStarted`, `v2.PreviewUp` and `v2.PreviewEnded`, and `host/stores/sluice_local/` holds none of them

#### Scenario: A preview that names no drive

- **WHEN** a caller runs `sluice preview main <R2>` and its command starts
- **THEN** `host/stores/sluice_local/` holds its `v2.PreviewStarted`

#### Scenario: A preview that never started

- **WHEN** a caller is stopped while its preview waits for room in the host's bound, and the preview is then released
- **THEN** no store holds an event of that preview

### Requirement: A store that fails holds up no preview

A commit of a preview's event that fails SHALL leave the preview as its record has it, and `sluice host` SHALL say the failure on its log, naming the store and the preview. The preview's command, its state and its release SHALL go on as with no store.

#### Scenario: A store that cannot be written

- **WHEN** the folder of the drive's store cannot be written, and a caller runs `sluice preview main <R2> --wait`
- **THEN** it prints the state `up` and exits 0, and the host's log names the store and the preview

## MODIFIED Requirements

### Requirement: The store holds only what its events name

An event of sluice's store SHALL hold only the fields that its schema names. It SHALL hold no path on the host, no session, no trace context, no task's output and no file of the repository.

#### Scenario: A submission from a worktree

- **WHEN** an agent submits from a worktree at `/home/a/work/o-r.feature`, in a session that the driver names
- **THEN** the store's `v1.Submitted` event for it holds neither the worktree's path nor the session

#### Scenario: A preview whose command fails

- **WHEN** a preview's command prints `boom` and exits 1, in its checkout on the host
- **THEN** no event of the preview holds its checkout's path, its ports' variables or `boom`
