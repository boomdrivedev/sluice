# drive-store Specification

## Purpose
sluice's store for each drive that its host serves: the events of its schema,
the Rust that weir generates from the schema, when `sluice host` commits an
event, and where the store is kept on the host.

## Requirements

### Requirement: sluice's store is built from the published set that the shell pins

The schema of sluice's store SHALL be `stores/sluice/` of the commit of boomdrivedev/schemas that `devenv.yaml` pins, whose folder the devenv shell SHALL name in `SLUICE_PUBLISHED_SCHEMAS`. Its version 1 SHALL hold five events, each naming the one permission it needs: `v1.Submitted` (`sluice.submit`), `v1.Combined` (`sluice.test`), `v1.Judged` (`sluice.judge`), `v1.Blamed` (`sluice.judge`) and `v1.Landed` (`sluice.land`). Each SHALL be closed.

#### Scenario: weir reads sluice's schema

- **WHEN** `weir schema gen "$SLUICE_PUBLISHED_SCHEMAS/stores/sluice" --rust <folder>` runs in the devenv shell, with weir at the revision that sluice's crates take
- **THEN** it exits 0, and the Rust it writes holds the events `v1.Submitted`, `v1.Combined`, `v1.Judged`, `v1.Blamed` and `v1.Landed`

#### Scenario: Each event's examples read as its schema gives them

- **WHEN** a test reads each example that an event's file gives through the event's generated Rust type, and writes it back
- **THEN** each example comes back as the same JSON value

#### Scenario: Outside the devenv shell

- **WHEN** a test reads the schema with `SLUICE_PUBLISHED_SCHEMAS` unset, or empty
- **THEN** it fails, naming `SLUICE_PUBLISHED_SCHEMAS` and the devenv shell

### Requirement: The committed Rust is what weir writes from the schema

The Rust of sluice's events SHALL be committed in the repository as `weir schema gen` writes it from the pinned set, and no one SHALL edit it by hand. A test SHALL fail where the committed Rust differs from what weir's generator writes, naming each file that differs.

#### Scenario: The schema and the Rust alike

- **WHEN** the test of the generated Rust runs over the pinned set and the committed Rust
- **THEN** it passes

#### Scenario: An event added to the schema alone

- **WHEN** a new event's file is added to version 1 of a copy of the pinned set, the committed Rust is left as it was, and the check runs over the copy
- **THEN** it fails, naming `v1.rs`

### Requirement: A submission with no drive goes to the drive local

The outcome of a submission with no drive SHALL go to the drive `local`,
the host's own, whose store is `sluice_local`. Each drive's store SHALL
be named `sluice_<drive>`, the drive's id whole after the first underscore
(`a-store-of-a-drive-is-named-by-its-store-and-its-drive`), and kept in the host process's folder, at
`$XDG_STATE_HOME/sluice/host/stores/sluice_<drive>/`. The store of
`local` SHALL have no backend: nothing of it leaves the host.

#### Scenario: Two repositories, one store

- **WHEN** a submission with no drive lands in the repository `o/a` and
  another in `o/b`
- **THEN** the store in `host/stores/sluice_local/` holds the delivery
  of both, each naming its own repository

#### Scenario: A drive's own folder

- **WHEN** a submission that names the drive `d1` lands, and another
  with no drive lands
- **THEN** `host/stores/sluice_d1/` holds the delivery of the first, and
  `host/stores/sluice_local/` holds the delivery of the second

### Requirement: sluice host is the one process that opens the store

Only `sluice host` SHALL open a drive's store on a host. While a store
is open, its folder's lock SHALL refuse a second opening. `sluice host`
SHALL hold each store open for as long as it runs, and SHALL open it
again where `host.toml` gives its drive another backend. Before it ends,
and before it hands over to a newer sluice, it SHALL shut each store, so
that the process after it finds every event that it committed.

#### Scenario: A hand-over keeps every event

- **WHEN** a submission is written, a newer sluice's command has the
  host process hand over, and the submission then lands
- **THEN** the store holds the event of the submission and the event of
  its landing

#### Scenario: A second host process opens no store

- **WHEN** `sluice host` runs and holds the drive's store, and a second
  `sluice host` starts on the same state folder
- **THEN** the second ends at once, and the first still commits each
  event of the next landing

### Requirement: The store holds only what its events name

An event of sluice's store SHALL hold only the fields that its schema
names. It SHALL hold no path on the host, no session, no trace context,
no task's whole output and no file of the repository. Words from outside
SHALL be cleaned of secrets and paths, then cut to 2,000 characters.

#### Scenario: A submission from a worktree

- **WHEN** an agent submits from a worktree at
  `/home/a/work/o-r.feature`, in a session that the driver names
- **THEN** the event of the submission holds neither the worktree's path
  nor the session

#### Scenario: A preview whose command fails

- **WHEN** a preview's command prints `boom` and exits 1, in its
  checkout on the host
- **THEN** its `v8.PreviewEnded` holds `boom` as its `error_message`, and
  no event of the preview holds its checkout's path or its ports'
  variables

### Requirement: A submission's drive is the one its submit names

`sluice submit --drive <id>` SHALL record `<id>` as the drive of each
submission that it makes, from a worktree, by name or as one act of
several worktrees, and the submission's record SHALL keep it. sluice
SHALL take a submission's drive from no other source. A submit with no
`--drive` SHALL make submissions with no drive.

#### Scenario: A submit that names a drive

- **WHEN** an agent runs `sluice submit main --drive
  7c9e6679-7425-40de-944b-e07fc1f90ae7 --no-wait` from a worktree
- **THEN** the submission's record names the drive
  `7c9e6679-7425-40de-944b-e07fc1f90ae7`

#### Scenario: A submit that names no drive

- **WHEN** an agent runs `sluice submit main --no-wait` from a worktree
- **THEN** the submission's record names no drive

#### Scenario: Several worktrees as one act

- **WHEN** an agent runs `sluice submit main --drive d1 --worktree ../a
  --worktree ../b --no-wait`
- **THEN** each of the two submissions' records names the drive `d1`

### Requirement: A drive that is not of a drive's form is refused

`sluice submit` SHALL refuse a `--drive` that is empty or that holds a character other than a letter, a digit, `-` or `_`, or that is `host`, since `sluice_host` is the store of the host and one store's name names one store (`a-store-of-a-drive-is-named-by-its-store-and-its-drive`). `sluice preview` SHALL refuse the same. It SHALL exit 64 and name the drive given, before it reads the branch or makes a submission. `--drive` given with `--check` or `--status` SHALL be a usage error that exits 64.

#### Scenario: A drive with a slash

- **WHEN** an agent runs `sluice submit main --drive a/b`
- **THEN** it exits 64, its words name `a/b`, and the branch's records hold no new submission

#### Scenario: The drive host

- **WHEN** an agent runs `sluice submit main --drive host`
- **THEN** it exits 64, its words name `host` and `sluice_host`, and the
  branch's records hold no new submission (`a_drive_is_of_a_drives_form`
  in `crates/sluice/tests/in_process/cli.rs`)

#### Scenario: A drive with a status

- **WHEN** an agent runs `sluice submit main --drive d1 --status`
- **THEN** it exits 64, and nothing is read

### Requirement: A drive's store syncs while an account's host.toml names its drive and lists the store

A drive's store SHALL sync with its object in the cloud while a
`host.toml` in flume's accounts folder,
`$XDG_CONFIG_HOME/flume/accounts/<account>/host.toml`, names the drive
and lists `sluice` among the drive's `stores`. The drive `local` SHALL
never sync. `sluice host` SHALL take a change of `host.toml` once the
file changes and at the drive's next commit, with no restart.

#### Scenario: A landing reaches the cloud

- **WHEN** a host whose `host.toml` names the drive `d1` and lists
  `sluice` among its stores lands a submission of a repository that `d1`
  registers, with the cloud's Worker in its local stage
- **THEN** a second host attached to `d1` reads the submission, its
  combination, its result and its landing from its own copy of
  `sluice_d1`, and neither host's store folder holds a sync token

#### Scenario: The host attaches while sluice host runs

- **WHEN** `sluice_d1` is open with no backend, an account's `host.toml`
  that names `d1` and lists `sluice` among its stores is then written,
  and a write commits to `sluice_d1`
- **THEN** `sluice_d1` syncs with its object in the cloud from that
  commit on

#### Scenario: The host attaches with nothing to commit

- **WHEN** `sluice_d1` is open with no backend, and an account's
  `host.toml` that names `d1` and lists `sluice` among its stores is
  then written, with no write after it
- **THEN** within two seconds `sluice_d1` holds the cloud's object as
  its backend

### Requirement: A store that no host.toml lists stays on the host alone

A drive's store SHALL have no backend while no `host.toml` names the
drive, and while the `host.toml` that names it does not list `sluice`
among the drive's `stores` or gives the drive no `stores`. Such a store
SHALL open, and take each commit, on the host alone.

#### Scenario: A drive that no host.toml names

- **WHEN** a submission that names `d1` lands on a host with no
  `host.toml`
- **THEN** `sluice_d1` holds its delivery and has no backend, and
  nothing of it leaves the host

#### Scenario: A drive whose host.toml does not list the store

- **WHEN** an account's `host.toml` names one drive whose `stores` lists
  `sluice`, one whose `stores` lists `flume` alone, one whose `stores`
  is empty and one with no `stores`
- **THEN** sluice serves the store of each, the first with the cloud's
  object as its backend and the other three with none, and each takes
  its commits (`a_host_toml_is_read_with_its_drives_stores_and_without`
  in `crates/sluice-store/src/drive.rs`)

### Requirement: A host.toml that does not read holds a drive's store closed

Where no `host.toml` that reads names a drive, and an account's
`host.toml` does not read, `sluice host` SHALL open no store of that
drive. It SHALL say on its log the file and why, and SHALL try again at
the drive's next commit. A delivery for that drive SHALL stay owed
meanwhile. The drive `local` SHALL read no `host.toml`.

#### Scenario: A later format

- **WHEN** an account's `host.toml` names the format
  `weir-attachment/2`, and a submission that names `d1` is queued on
  `main`, whose repository no drive registers
- **THEN** the submission lands, its delivery stays owed, and the host's
  log names that `host.toml` and the store `sluice_d1`

### Requirement: Version 8 of the store's schema holds a preview's events

Version 8 of the store's schema SHALL hold six events of a preview, each closed and with the fields that the cloud gives it: `v8.PreviewRequested` and `v8.PreviewStopRequested`, each naming the permission `boomdrive.preview.ask`, and `v8.PreviewDeclined`, `v8.PreviewStarted`, `v8.PreviewReady` and `v8.PreviewEnded`, each naming `boomdrive.host.report`. sluice SHALL read and write no older form of them.

#### Scenario: The forms are the cloud's

- **WHEN** a test reads the six files of sluice's own schemas
- **THEN** each is, byte for byte, the file that the cloud publishes

#### Scenario: Who asked

- **WHEN** the files of `v8.PreviewRequested` and `v8.PreviewStopRequested` are read
- **THEN** each requires `requested_by_member_id`, the first also `requested_host_id` and `expires_at`, and each takes a null `host`, since the cloud writes it

### Requirement: Each preview started is a started event

Once sluice starts a preview's command, the store of the preview's drive SHALL hold one `v8.PreviewStarted` event for it. The event SHALL name the repository, the branch the preview was asked through, its revision, its id, each of its addresses by its label, and when its command started.

#### Scenario: A preview's command starts

- **WHEN** a caller runs `sluice preview main <R2>` in the repository `o/r`, whose policy at `R2` names the address `web`, and its command starts
- **THEN** the store holds one `v8.PreviewStarted` event naming `o/r`, `main`, `R2`, the preview's id and the address `web` filled in as `sluice preview` prints it

#### Scenario: Asked again

- **WHEN** a caller asks for the preview of `R2` a second time, after its command started
- **THEN** the store still holds one `v8.PreviewStarted` event for it

### Requirement: A preview read up is a ready event

Once sluice first reads that a preview's command exited 0, the store of its drive SHALL hold one `v8.PreviewReady` event naming the repository, the preview's id and when sluice read it so. `sluice preview`, `sluice previews` and the host's own pass SHALL each record it, whichever reads it first. A preview whose command exited 0 and whose up is not recorded SHALL be in play for the host's tick, and so SHALL one of which the store lacks an event: each pass SHALL write what the store lacks of it.

#### Scenario: Up with no command run after it

- **WHEN** a caller runs `sluice preview main <R2>` without `--wait`, it returns while the command runs, the command then exits 0, and no command of sluice runs after it
- **THEN** the store holds one `v8.PreviewReady` event for the preview after the host's next pass, after its `v8.PreviewStarted`

#### Scenario: Read up twice

- **WHEN** a preview's command exits 0, and `sluice previews` then runs twice
- **THEN** the store holds one `v8.PreviewReady` event for the preview

#### Scenario: A failed command is never up

- **WHEN** a preview's command exits 1
- **THEN** the store holds no `v8.PreviewReady` event for the preview

#### Scenario: A ready that the store refused

- **WHEN** a preview's command exits 0 while the drive's store takes no event, and the store then takes events again
- **THEN** after the host's next pass the store holds the preview's `v8.PreviewStarted` and one `v8.PreviewReady`, though the host process started again since

### Requirement: A preview let go is an ended event

Once sluice lets a preview go, the store of its drive SHALL hold one `v8.PreviewEnded` event naming the repository, the branch, the preview's id, when it ended and why. A release that fails SHALL end nothing.

#### Scenario: Released at its caller's asking

- **WHEN** a preview of `R2` is up and its caller runs `sluice release` of it
- **THEN** the store holds `v8.PreviewStarted`, `v8.PreviewReady` and `v8.PreviewEnded` naming `stopped`, in that order

#### Scenario: A release that fails, then accepted

- **WHEN** a preview's release command fails, and the operator then runs `sluice release <preview> --accept-failure`
- **THEN** the store holds no `v8.PreviewEnded` event for the failed release, and one naming `cleanup_waived` once it is freed

### Requirement: A preview's end says why

The reason of a preview's end SHALL be `stopped` for a release by name or a member's stop, `expired` at its lease's end, `host_restarted` where its command was lost with the host process that ran it, `command_failed` where its command failed otherwise, `checkout_missing` where its checkout was gone, and `cleanup_waived` for a free with `--accept-failure`.

#### Scenario: A command that fails

- **WHEN** a preview's command exits 1, and sluice releases the preview for it
- **THEN** the store holds `v8.PreviewStarted` and then `v8.PreviewEnded` naming `command_failed`

#### Scenario: A checkout removed by hand

- **WHEN** a preview's checkout is removed with `git worktree remove`, and the next `sluice previews` frees it
- **THEN** the store holds a `v8.PreviewEnded` event for it naming `checkout_missing`

#### Scenario: An ask's preview at its lease's end

- **WHEN** an ask's preview is up and its lease's end passes
- **THEN** the store holds its `v8.PreviewStarted`, `v8.PreviewReady` and `v8.PreviewEnded` naming `expired`, in that order

### Requirement: A failed command's end holds its last words

The end of a failed command SHALL hold what the command said last. All that it printed SHALL be cleaned of secrets and paths before anything is cut.

#### Scenario: A secret that a cut would split

- **WHEN** a preview's command prints a private key of 10,000 characters and then fails with `no such file`
- **THEN** the `error_message` of its `v8.PreviewEnded` holds `no such file` and no part of the key

### Requirement: No end of a preview is lost

A preview's record SHALL say why it ends before anything of the preview goes, and SHALL stay until the store holds the end. A later pass SHALL finish a release that the host stopped in, and SHALL write an end that the store refused, for the same reason.

#### Scenario: A host that stops in the middle of a release

- **WHEN** a person releases a preview, the host stops once the preview's checkout is gone, and starts again
- **THEN** the store holds one `v8.PreviewEnded` of it naming `stopped`

#### Scenario: A host that stops once the release command ended

- **WHEN** a person releases a preview that is up, and the host stops once the release command ended, and starts again
- **THEN** its next pass finishes the release, and the store holds one `v8.PreviewEnded` of the preview naming `stopped`

#### Scenario: A checkout that can't be removed

- **WHEN** a person releases a preview whose checkout is a locked worktree, the release fails, and the worktree is then unlocked
- **THEN** the next pass removes the checkout, and the store holds one `v8.PreviewEnded` of the preview naming `stopped`

#### Scenario: A caller's end that the store refused

- **WHEN** a caller's preview is released while the drive's store takes no event, and the host process then starts again
- **THEN** after its next pass the store holds one `v8.PreviewEnded` of the preview

### Requirement: A preview's events go to the store of its drive

`sluice host` SHALL commit each event of a preview to the store of the preview's drive alone, in the order of its acts, and those of a preview with no drive to `sluice_local`. An ask's preview SHALL belong to the drive whose store holds the ask. A preview whose command never started, and one made by an earlier sluice whose record holds no id, SHALL have no event, but for the end of an ask's preview stopped before it started.

#### Scenario: A preview that names a drive

- **WHEN** a caller runs `sluice preview main <R2> --drive d1`, the preview comes up and its caller releases it
- **THEN** `host/stores/sluice_d1/` holds its `v8.PreviewStarted`, `v8.PreviewReady` and `v8.PreviewEnded`, and `host/stores/sluice_local/` holds none of them

#### Scenario: A preview that names no drive

- **WHEN** a caller runs `sluice preview main <R2>` and its command starts
- **THEN** `host/stores/sluice_local/` holds its `v8.PreviewStarted`

#### Scenario: A preview that never started

- **WHEN** a caller is stopped while its preview waits for room in the host's bound, and the preview is then released
- **THEN** no store holds an event of that preview

#### Scenario: An ask's preview

- **WHEN** the store of `d1` holds an ask naming this host, and its preview comes up
- **THEN** `host/stores/sluice_d1/` holds its `v8.PreviewStarted` and `v8.PreviewReady`, and `host/stores/sluice_local/` holds none of them

### Requirement: A store that fails holds up no preview

A commit of a preview's event that fails SHALL leave the preview as its record has it, and `sluice host` SHALL say the failure on its log, naming the store and the preview. The preview's command, its state and its release SHALL go on as with no store. The next pass SHALL try the store again, and after each further refusal a later pass, once a wait has passed that doubles up to ten minutes. The repository SHALL not be in play for it meanwhile.

#### Scenario: A store that cannot be written

- **WHEN** the folder of the drive's store cannot be written, and a caller runs `sluice preview main <R2> --wait`
- **THEN** it prints the state `up` and exits 0, and the host's log names the store and the preview

#### Scenario: A store that refuses for an hour

- **WHEN** the store of a released preview refuses its end for an hour
- **THEN** `sluice host` tries it fewer than twenty times in that hour, and writes the end within ten minutes once the store takes it

### Requirement: sluice host serves the store of each drive a host.toml names

`sluice host` SHALL open the store of each drive that an account's `host.toml` names when it starts and when a `host.toml` of the accounts folder changes, before any submission or preview names the drive, and SHALL hold it open, and syncing where the file lists `sluice` among the drive's stores, for as long as it runs. A drive that no `host.toml` names SHALL open at its first commit, as before.

#### Scenario: An attached host with nothing queued

- **WHEN** `sluice host` starts on a host whose account's `host.toml` names the drive `d1`, and no submission or preview names `d1`
- **THEN** `host/stores/sluice_d1/` is open, its lock held by the host process

#### Scenario: A host.toml written while sluice host runs

- **WHEN** `sluice host` runs, and an account's `host.toml` that names the drive `d2` is then written
- **THEN** within two seconds `host/stores/sluice_d2/` is open, with no restart and no commit to it

### Requirement: The store keeps each ask with what became of it

The store of a drive SHALL keep one row of each ask, by its preview's id: its repository, branch, revision, host, member, ask's time and lease's end, and, once its events come, its stop's time, its decline's time and words, its start's time and its end's time. Each SHALL keep its first write. An event of a preview that no ask named SHALL write no row of the asks.

#### Scenario: An ask taken and stopped

- **WHEN** the store of `d1` holds an ask of a preview, its `v8.PreviewStarted`, a stop of it and its `v8.PreviewEnded`
- **THEN** the store's row of the ask names its repository, branch, revision, host, member, ask's time and lease's end, and holds the stop's, the start's and the end's times, with no decline

#### Scenario: A preview no ask named

- **WHEN** a caller's `sluice preview main <R2> --drive d1` starts and is released
- **THEN** the store of `d1` holds no row of the asks

#### Scenario: A second stop

- **WHEN** the store holds two stops of one ask, at 10:30 and at 10:40
- **THEN** the ask's row holds the stop's time 10:30

### Requirement: Version 4 of the store's schema holds a delivery's four events

Version 4 of the pinned set's `stores/sluice/` SHALL hold
`v4.Delivery`, `v4.Handover`, `v4.Confirmation` and `v4.Known`, each naming the permission
`sluice.deliver`, each closed and holding the fields that
`weir-delivery` gives the event, its `format` first, and no number.

#### Scenario: weir reads the four versions

- **WHEN** `weir schema gen "$SLUICE_PUBLISHED_SCHEMAS/stores/sluice" --rust <folder>` runs in the devenv shell, with weir at the revision that sluice's crates take
- **THEN** it exits 0, the Rust it writes holds the events of versions
  1, 2 and 3 as before, and it holds `v4.Delivery`, `v4.Handover`,
  `v4.Confirmation` and `v4.Known`

#### Scenario: Each delivery event's examples read as its schema gives them

- **WHEN** a test reads each example that a file of version 4 gives
  through the event's generated Rust type, and through
  `weir-delivery`'s JSON spelling, and writes it back
- **THEN** each example comes back as the same JSON value both ways

#### Scenario: A delivery event's fields

- **WHEN** the files of version 4 are read
- **THEN** `v4.Delivery` requires `format`, `key`, `readers`, `message`,
  `recorded_at` and `expires_at`; `v4.Handover` requires `format`,
  `key`, `reader`, `by` and `at`; `v4.Confirmation` requires `format`,
  `key`, `reader` and `at`; `v4.Known` requires `format`, `reader` and
  `known_at`; and none holds `number`

### Requirement: sluice host reads the deliveries of each store it keeps

`sluice host` SHALL read the delivery events of the store of each drive
whose folder `host/stores/` holds, opening a store that is not open, for
each read of what is owed: an inbox, a confirmation, a status, a wait
and `sluice outcomes`. It SHALL read them in the store's order, each
with its number there.

#### Scenario: A drive's deliveries after a restart

- **WHEN** submission 12 from `unit-a`, submitted with `--drive d1`,
  which no `host.toml` names, lands, `sluice host` stops and starts
  again, and `sluice inbox` runs in `unit-a`'s worktree
- **THEN** it hands over 12's landing

### Requirement: Version 5 of the store's schema holds a claim and its release

Version 5 of the pinned set's `stores/sluice/` SHALL hold
`v5.WorktreeClaimed` and `v5.WorktreeReleased`, each naming the permission `sluice.claim`, each
closed.

#### Scenario: weir reads the five versions

- **WHEN** `weir schema gen "$SLUICE_PUBLISHED_SCHEMAS/stores/sluice" --rust <folder>` runs in the devenv shell, with weir at the revision that sluice's crates take
- **THEN** it exits 0, the Rust it writes holds the events of versions 1 to 4 as before, and it holds `v5.WorktreeClaimed` and `v5.WorktreeReleased`

#### Scenario: Each claim event's examples read as its schema gives them

- **WHEN** a test reads each example that a file of version 5 gives through the event's generated Rust type, and writes it back
- **THEN** each example comes back as the same JSON value

#### Scenario: A claim's fields

- **WHEN** the files of version 5 are read
- **THEN** `v5.WorktreeClaimed` requires `worktree`, `branch`, `socket` and `claimed_at`, and `v5.WorktreeReleased` requires `worktree`, `socket`, `why` and `released_at`, where `why` is `released` or `removed`

### Requirement: The store keeps each worktree's claim

sluice's store of the host SHALL keep one row for each worktree a
claim named: its branch, its socket and its claim's time, and, once the
claim ends, its end's time and why. A new claim of the worktree SHALL
replace the row. A release SHALL end only a claim for the socket it
names.

#### Scenario: Claimed and released

- **WHEN** the store holds a claim of `W` for `S`, then a release of `W` for `S`
- **THEN** the row of `W` names `S`, its branch and its claim's time, and holds the release's time and `released`

#### Scenario: A release for another socket

- **WHEN** the store holds a claim of `W` for `S`, then a release of `W` for `T`
- **THEN** the row of `W` names `S`, and holds no end

#### Scenario: Claimed again

- **WHEN** the store holds a claim of `W` for `S`, its release, and a later claim of `W` for `S` on another branch
- **THEN** the row of `W` names the later branch and holds no end

### Requirement: The quarantine's events go to the drive that registers the repository

`sluice host` SHALL commit each quarantine event of a repository to the
store of the drive whose `host.toml` registers the repository, else to
the store of the drive `local`, and SHALL read the repository's list
from that store alone. A commit that fails SHALL be said on the host's
log, naming the store, and the round SHALL go on.

#### Scenario: A repository no drive registers

- **WHEN** no `host.toml` registers `acme/shop`, and a round of `acme/shop` finds a flaky test
- **THEN** the store `sluice_local` holds its `v8.FlakyTestFound`

### Requirement: The store keeps a row of each test on a list

The store SHALL keep one row for each repository, task and test that a
`v8.FlakyTestFound` or a `v8.TestQuarantineRequested` named, and apart
for each computer whose default branch has no remote: its state, where
and when it was found, when it was quarantined and by which approvers,
its passes in a row, and when it was released. Either event of a
released test SHALL make its row `flaky` again, with no passes.

#### Scenario: Found, quarantined and released

- **WHEN** the store holds a `v8.FlakyTestFound`, a `v8.TestQuarantined` and a `v8.TestReleased` of `app:test` `app::cli::a_refund_is_refused`, each of the default branch's lead
- **THEN** its row is `released`, and holds the time of each

#### Scenario: Found again after its release

- **WHEN** the row of a released test has 20 passes, and the store takes a `v8.FlakyTestFound` of it
- **THEN** its row is `flaky` with 0 passes

### Requirement: The store counts a quarantined test's passes toward its release

A `v8.RunFinished` of the default branch SHALL add one to the passes of
each quarantined test that a check's result names in
`quarantined_tests_passed`, and set to 0 those of each that it names in
`quarantined_tests_failed`. A test in neither list SHALL keep its
passes, but start at 0 again where the failed list holds 50 names, since
it can have been cut. A result with a `not_counted_reason`, and a run of
another branch, SHALL change nothing. The end of one run SHALL count
once.

#### Scenario: A failure toward its release starts the passes again

- **WHEN** a quarantined test's row has 2 passes, and the store takes a `v8.RunFinished` of `main`, the default branch, that names it in `quarantined_tests_failed`
- **THEN** its row has 0 passes and is still `quarantined`

#### Scenario: A failure that a cut list may hold

- **WHEN** a quarantined test's row has 2 passes, and the store takes a `v8.RunFinished` of `main` whose result of its check names 50 other tests in `quarantined_tests_failed` and the test in neither list
- **THEN** its row has 0 passes

#### Scenario: A run of another branch counts nothing

- **WHEN** a quarantined test's row has 2 passes, and the store takes a `v8.RunFinished` of `bolt/x` that names it in `quarantined_tests_failed`
- **THEN** its row still has 2 passes

### Requirement: sluice's store of the host belongs to no drive and never syncs

`sluice host` SHALL keep sluice's store of the host, `sluice_host`, in
`host/stores/sluice_host/`, opened by it alone and speaking the versions
every store speaks with version 1 of `sluice-host-store`. The store of
the host SHALL have no backend and SHALL read no `host.toml`, whatever
drives the host's `host.toml` files name, so nothing of it leaves the
host. It SHALL hold the host's own facts alone, and no event of a drive.

#### Scenario: An attached host

- **WHEN** an account's `host.toml` names the drive `d1`, `sluice_d1`
  syncs, and a worktree is claimed
- **THEN** `host/stores/sluice_host/` holds the claim's
  `v5.WorktreeClaimed`, and the store of the host has no backend

#### Scenario: A host.toml that does not read

- **WHEN** an account's `host.toml` names the format
  `weir-attachment/2`, and a worktree is claimed
- **THEN** the claim is taken, and `host/stores/sluice_host/` holds its
  `v5.WorktreeClaimed`

#### Scenario: The store of the host after a restart

- **WHEN** a worktree is claimed, and `sluice host` stops and starts
  again
- **THEN** `host/stores/sluice_host/` holds the claim's
  `v5.WorktreeClaimed` once, and the claim stands

### Requirement: The drive host is refused

`sluice submit`, `sluice preview` and `sluice outcomes` SHALL refuse
`--drive host`, since `host` names sluice's store of the host and no
drive, as each refuses a drive that is not of a drive's form: with the
same exit, words that name `host` and the store of the host, and nothing
read or made.

#### Scenario: A submit to the drive host

- **WHEN** an agent runs `sluice submit main --drive host --no-wait`
- **THEN** it exits 64, its words name `host` and the store of the host, and the branch's records hold no new submission

#### Scenario: A preview of the drive host

- **WHEN** a caller runs `sluice preview main <R2> --drive host`
- **THEN** it exits 64, its words name `host`, no checkout is made and no port is taken

#### Scenario: The outcomes of the drive host

- **WHEN** `sluice outcomes --drive host --json` runs
- **THEN** it prints the error document naming `--drive` and `host`, exits 2, and reads no store

### Requirement: sluice's repository keeps no schema of its own

sluice's repository SHALL hold no file of a store's schema. `root:fence`, which every branch's gate runs, SHALL fail where a JSON file of the repository holds the key `x-permission`, which each event's file of a store's schema holds, naming the file (`a-tool-builds-each-schema-only-from-its-pinned-set@1efdfff8b3be`).

#### Scenario: The tree as it lands

- **WHEN** `root:fence` runs over sluice's repository
- **THEN** it passes, and the repository holds no folder `schema/`

#### Scenario: A schema folder of sluice's own

- **WHEN** a commit adds `schema/v8/Withdrawn.schema.json`, an event's file that names the permission `sluice.submit`, and `root:fence` runs
- **THEN** it fails, naming that file

### Requirement: sluice host speaks each version of the pinned set

`sluice host` SHALL open each store speaking each version that the
pinned set's `stores/sluice/` holds, and sluice SHALL keep no list of
versions of its own.

#### Scenario: The spoken versions

- **WHEN** a test reads the versions that `sluice host` speaks beside
  the version folders of the pinned set's `stores/sluice/`
- **THEN** they are the same, version 8 among them

### Requirement: Version 6 holds three events that sluice reads and never writes

Version 6 of the pinned set's `stores/sluice/` SHALL hold
`v6.RecordsWritten`, naming the permission `sluice.record`,
`v6.HostAlive`, naming `sluice.alive`, and `v6.RunsSigned`, naming
`sluice.sign`, each closed. sluice SHALL read a store that holds them,
and SHALL write none of them.

#### Scenario: weir reads version 6

- **WHEN** `weir schema gen "$SLUICE_PUBLISHED_SCHEMAS/stores/sluice"
  --rust <folder>` runs in the devenv shell, with weir at the revision
  that sluice's crates take
- **THEN** it exits 0, and the Rust it writes holds `v6.RecordsWritten`,
  `v6.HostAlive` and `v6.RunsSigned`

#### Scenario: Each event's examples of version 6 read as its schema gives them

- **WHEN** a test reads each example that a file of version 6 gives
  through the event's generated Rust type, and writes it back
- **THEN** each example comes back as the same JSON value

#### Scenario: Version 6's fields

- **WHEN** the files of version 6 are read
- **THEN** `v6.RecordsWritten` requires `repository`, `branch`, `write`,
  `put`, `append`, `remove` and `written_at`; `v6.HostAlive` requires
  `repository`, `host`, `held`, `bound` and `at`; and `v6.RunsSigned`
  requires `repository`, `signer`, `signed_at` and `records`

### Requirement: A store that LiveStore shuts by itself is opened again

Where LiveStore shuts a store by itself, a drive's or the host's, the host
process SHALL say so with the cause, and SHALL open the store again from its
log at the next call that needs it. It looks at the store of each drive that
a `host.toml` names once a minute, and follows its asks again. A store that
closes again SHALL wait longer each time, up to ten minutes. Meanwhile each
call to it SHALL fail at once with the cause, and one cause SHALL be said
once.

#### Scenario: The leader of a store stops

- **WHEN** an event makes LiveStore shut the store of a drive, and a later
  event is committed to it
- **THEN** the log names the store and the cause, and the store holds the
  events from before and the later one
  (`a_store_that_livestore_shut_by_itself_is_opened_again` in
  `crates/sluice-store/src/drive.rs`)

### Requirement: A branch's events are in the store of the drive that registers its repository

Each decision of a branch SHALL be in the store of the drive whose
`host.toml` registers the branch's repository, else in the store of the
drive `local`. A submission's own drive SHALL choose the store of its
delivery alone, and never the store of its branch's decisions
(`a-branchs-records-are-in-the-store-of-the-drive-that-registers-its-repository@242be8dbd01a`).

#### Scenario: A repository that a drive registers

- **WHEN** the drive `d1` registers `acme/shop`, and submissions 4 and 5
  of `main` name the drive `d1` and no drive
- **THEN** `sluice_d1` holds every decision about both, and
  `sluice_local` holds none of them

#### Scenario: A repository that no drive registers

- **WHEN** no `host.toml` registers `acme/shop`, and a submission to
  `main` lands
- **THEN** `sluice_local` holds each decision about it

### Requirement: A repository whose drive is not known goes to no store

Where no `host.toml` that reads registers a repository, and an account's
`host.toml` does not read or names a drive whose repositories the cloud
has not sent yet, sluice SHALL refuse each read of the repository's
branches and each submission to them. The refusal SHALL name the file,
and why it does not read or the drive whose repositories are not sent.
Nothing of the repository SHALL go to the store of the drive `local`
meanwhile.

#### Scenario: The drive's repositories are not sent yet

- **WHEN** a host's one `host.toml` names the drive `d1` and holds no
  list of its repositories, and a head is submitted to `main` of
  `acme/shop`
- **THEN** the submission is refused with that file and `d1` in its
  words, and `sluice_local` is not made
  (`a_repository_whose_drive_is_not_known_goes_to_no_store` in
  `crates/sluice-store/tests/store/moves.rs`)

#### Scenario: The file then registers the repository

- **WHEN** the file then registers `acme/shop` to `d1`, and the head is
  submitted again
- **THEN** it lands, and `sluice_d1` holds its decisions

### Requirement: Version 8 holds one event for each thing that happens on a branch

Version 8 of the pinned set's `stores/sluice/` SHALL hold 55 events, each
closed and named for the one thing that happened
(`each-thing-that-happens-on-a-branch-is-one-event@3c31686ac9bd`). No
event SHALL hold a list of changes. A decision that changes several
things SHALL be several events, in one order. sluice host SHALL write
what happens on a branch in version 8 alone.

#### Scenario: A submission that lands

- **WHEN** a submission is made, tested and landed on `main`
- **THEN** the drive's store holds its `v8.WorkSubmitted`,
  `v8.CombinationFormed`, `v8.RunPlanned`, `v8.RunClaimed`,
  `v8.RunStarted`, `v8.RunFinished`, `v8.LandingStarted` and
  `v8.LandingCompleted`, in that order, and no event of versions 1 and 6

#### Scenario: A combination that fails

- **WHEN** a combination fails, and submission 6 is blamed for it
- **THEN** the store holds its `v8.CombinationFailed` and then the
  `v8.SubmissionRejected` of submission 6

#### Scenario: A stop between two events of a decision

- **WHEN** the store holds the `v8.CombinationFailed`, and the lead stops
  before the `v8.SubmissionRejected`
- **THEN** the next lead writes the `v8.SubmissionRejected`, once

### Requirement: The store alone holds a branch's state

The events of a drive's store SHALL be the one place of a branch's
state, and its tables SHALL be worked out from them. sluice SHALL keep no
file and no ref beside the store that says what was decided of a branch.
An event SHALL name what a run printed by its SHA-256 and the host that
has the file, and SHALL hold of a signed result its statement, each
signature and all that proves it.

#### Scenario: The tables are gone

- **WHEN** the tables of `sluice_d1` are lost and its events are not
- **THEN** `sluice status` gives each branch as before

### Requirement: The events of submissions and combinations

Version 8 SHALL hold ten events of a submission and five of a
combination. A submission SHALL leave the queue by one event alone, or by
the `v8.LandingCompleted` of a landing that holds it.

#### Scenario: Their names

- **WHEN** the files of version 8 are read
- **THEN** they hold `SubmissionNumberingStarted`, `WorkSubmitted`,
  `WithdrawalRequested`, `SubmissionWithdrawn`, `ReorderRequested`,
  `ReorderRefused`, `SubmissionReordered`, `SubmissionRejected`,
  `MergeConflictFound` and `SubmissionAlreadyLanded`
- **AND** `CombinationFormed`, `CombinationDiscarded`,
  `RequiredChecksRemoved`, `CombinationFailed` and `SettingsErrorFound`

### Requirement: The events of runs

Version 8 SHALL hold ten events of runs. A run of the queue SHALL end
once, in a `v8.RunFinished` or a `v8.RunLost`. An agent's own run SHALL
be one `v8.AgentRunFinished`, written at its end.

#### Scenario: Their names

- **WHEN** the files of version 8 are read
- **THEN** they hold `RunPlanned`, `ChecksSkipped`, `RunClaimed`,
  `RunDeclined`, `RunStarted`, `CheckResultsRecorded`, `RunFinished`,
  `RunLost`, `RunResultSigned` and `AgentRunFinished`

#### Scenario: A host that stops under a run

- **WHEN** a host claims a run, stops, and starts again with the run's
  process gone
- **THEN** the store holds one `v8.RunLost` of that run and no
  `v8.RunFinished`

### Requirement: The events of landings, of the branch and of its lead

Version 8 SHALL hold four events of a landing, ten of the branch itself
and one of its lead. Each `v8.LandingStarted` SHALL be ended by one
`v8.LandingCompleted` or one `v8.LandingCancelled`.

#### Scenario: Their names

- **WHEN** the files of version 8 are read
- **THEN** they hold `LandingStarted`, `LandingPushRejected`,
  `LandingCancelled` and `LandingCompleted`
- **AND** `BranchProblemFound`, `BranchProblemFixed`, `BranchMoved`,
  `LandingMissing`, `MissingLandingRestored`,
  `MissingLandingAcceptRequested`, `MissingLandingAccepted`,
  `BranchCreated`, `BranchArchived` and `BranchDeleted`
- **AND** `LeadAcquired`

#### Scenario: A push that the remote refuses

- **WHEN** the remote refuses a landing's push for a rule of its own, and
  takes it a minute later
- **THEN** the store holds the landing's `v8.LandingStarted`, one
  `v8.LandingPushRejected` and its `v8.LandingCompleted`

### Requirement: The events of asked checks, outside calls, previews, gates and tests

Version 8 SHALL hold four events of asked checks and calls outside, six
of a preview, one of the gates and four of a flaky test.

#### Scenario: Their names

- **WHEN** the files of version 8 are read
- **THEN** they hold `CheckRequested`, `CheckRequestDelayed`,
  `ExternalCallStarted` and `ExternalCallFinished`
- **AND** `PreviewRequested`, `PreviewDeclined`, `PreviewStarted`,
  `PreviewReady`, `PreviewStopRequested` and `PreviewEnded`
- **AND** `BranchGatesChanged`, `FlakyTestFound`,
  `TestQuarantineRequested`, `TestQuarantined` and `TestReleased`

### Requirement: No event is a sign of life

The store SHALL hold no event of a host that is alive or connected, and
none that keeps a lead. The live connection to the store SHALL say who is
connected.

#### Scenario: A quiet day

- **WHEN** two hosts serve a drive for a day, and nothing is submitted
- **THEN** the drive's store gains no event after each branch's lead

### Requirement: What one computer alone can use is in its own store

What one computer alone can use SHALL be in no event of a drive's store.
Version 1 of `sluice-host-store` SHALL hold six events of it, each
closed: `v1.SubmitterRecorded`, `v1.CheckoutReleaseFailed`,
`v1.CheckoutReleased`, `v1.HostProblemFound`, `v1.HostProblemFixed` and
`v1.RefWriteRefused`. They SHALL stand in `sluice_host`, beside the
claims of worktrees.

#### Scenario: Where a submission was made

- **WHEN** an agent submits from a worktree in a session
- **THEN** `sluice_host` holds a `v1.SubmitterRecorded` with the worktree
  and the session, and the drive's store holds neither

#### Scenario: A read of the remote that fails

- **WHEN** five reads of `origin` in a row fail on one computer in the
  same words, and the sixth succeeds
- **THEN** its `sluice_host` holds one `v1.HostProblemFound` and then one
  `v1.HostProblemFixed`, and the drive's store holds no event of it

### Requirement: The store of the host decides nothing of a branch

Only `sluice host` SHALL write and read `sluice_host`. Nothing in it
SHALL decide what is tested or landed. A write to it that fails SHALL be
said once in `sluice status`, and the branch's work SHALL go on.

#### Scenario: A store of the host that cannot be written

- **WHEN** the folder of `sluice_host` cannot be written, and a
  submission is queued on `main`
- **THEN** the submission lands, and `sluice status` says once that the
  store cannot be written

### Requirement: No read or write takes the store of the host for a drive's

`sluice host` SHALL list no drive `host` among the drives whose stores
it keeps or serves: each read of what is owed, and each drive a
`host.toml` names, SHALL leave out the store of the host. A write of any
drive's event to the drive `host` SHALL fail with words that name the
store of the host.

#### Scenario: The stores kept for what is owed

- **WHEN** `host/stores/` holds `sluice_host`, `sluice_local` and
  `sluice_d1`, and `sluice host` reads what is owed
- **THEN** it reads the drives `d1` and `local`, and no drive `host`

#### Scenario: A host.toml that names a drive host

- **WHEN** an account's `host.toml` names the drives `d1` and `host`,
  and `sluice host` starts
- **THEN** it serves the store of `d1`, serves no drive `host`, and the
  store of the host has no backend

### Requirement: A quarantine's event keeps each approval whole

A `v8.TestQuarantined` SHALL hold, for each approval that the gate
counted, its approver, when it was approved, the SHA-256 of the entry
that it approves and its signature, and none where the quarantine was automatic.

#### Scenario: A quarantine on a member's approval

- **WHEN** sluice host commits the quarantine of `app:test` `app::cli::a_refund_is_refused` on an approval by `member-7f3a`
- **THEN** the store holds a `v8.TestQuarantined` whose `approvals` hold that approval's entry, approver, time and signature, and the test's row names `member-7f3a`

### Requirement: A decision on the list counts only from the default branch's lead

A `v8.FlakyTestFound`, a `v8.TestQuarantined` or a `v8.TestReleased`
SHALL change nothing unless the copy of the store that wrote it leads
the event's branch, the default branch, in its `lead_term`. A
`v8.TestQuarantineRequested` SHALL count from any host.

#### Scenario: A decision of an earlier lead

- **WHEN** the lead of `main` was taken in term 8, and the store takes a `v8.TestQuarantined` with `lead_term` 7 of a test whose row is `flaky`
- **THEN** its row is still `flaky`

### Requirement: The end of a run says whether its files were pushed

sluice SHALL write `files_pushed` on each `v8.RunFinished`: true where the
run's push wrote its files and its signed result, false where the run has
files and no push wrote them, and null where no result names a file. A
`v8.RunFinished` with no `files_pushed` SHALL read as not pushed.

#### Scenario: An event with no word of it

- **WHEN** a store holds a `v8.RunFinished` with no `files_pushed`, whose
  signed result names a file
- **THEN** the store reads as it is, and the run reads as not pushed

### Requirement: A request for a check says whether it asks again

sluice SHALL write `run_again` on each `v8.CheckRequested`, true where it
was asked with `--again`. Such a request SHALL have a `check_request_id` of
its own, which the `v8.RunPlanned` of its runs name. A `v8.CheckRequested`
with no `run_again` SHALL read as not asked again.

#### Scenario: The request and its run

- **WHEN** `sluice check 4f1c9ae --check cli:build --again` is planned
- **THEN** the store holds a `v8.CheckRequested` with `run_again` true, and
  one `v8.RunPlanned` of its `check_request_id` with `ignore_cache` true

### Requirement: A failed push is a run lost for it

sluice SHALL write a run whose push did not finish as one `v8.RunLost` with
the reason `push_failed`, what the command said in `error_message`, no
`failed_step`, and the hash of what the checks printed as on any end. It
SHALL write no `v8.RunResultSigned` of that run.

#### Scenario: A push that exits 1

- **WHEN** a host's push says "quota exceeded" and exits 1
- **THEN** the store holds one `v8.RunLost` of the run with `push_failed`
  and those words, no `v8.RunFinished` and no `v8.RunResultSigned` of it
