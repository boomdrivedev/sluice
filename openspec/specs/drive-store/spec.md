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

### Requirement: Each submission written is a submitted event

Once `sluice host` writes a new submission to a branch's records, the drive's store SHALL hold one `v1.Submitted` event for it. The event SHALL name the repository, the branch, the submission's number, its head, its work, its agent, its subject where it has one, its submissions to wait for, its priority, its attempt and when it was submitted.

#### Scenario: A submit

- **WHEN** an agent runs `sluice submit main` in a worktree of the repository `o/r`, and the submission is written as number 4
- **THEN** the store holds one `v1.Submitted` event naming `o/r`, `main`, number 4, the submission's head, the worktree's branch as its work and the agent

#### Scenario: A pull request taken in

- **WHEN** `sluice host` takes in pull request 12 of `o/r` as a submission to `main`
- **THEN** the store's `v1.Submitted` event for it names `pull/12` as its work

### Requirement: Each combination put under test is a combined event

Once `sluice host` writes that a combination is under test, the drive's store SHALL hold a `v1.Combined` event for it. The event SHALL name the repository, the branch, the combination's revision, the numbers of the submissions it holds, and when.

#### Scenario: Two submissions combined

- **WHEN** submissions 4 and 5 on `main` are combined, and the combination is put under test
- **THEN** the store holds a `v1.Combined` event naming the combination's revision and submissions 4 and 5

### Requirement: Each result of a combination is a judged event

Once `sluice host` writes the result of a combination, the drive's store SHALL hold one `v1.Judged` event for it. The event SHALL name the repository, the branch, the combination's revision, the result as sluice words it (`passed`, `failed`, `timed out` or `not passed`), the names of the checks that failed, and when.

#### Scenario: A combination passes

- **WHEN** the combination of submissions 4 and 5 on `main` passes
- **THEN** the store holds one `v1.Judged` event naming the combination, the result `passed` and no failed check, after the `v1.Combined` event of that combination

#### Scenario: A combination fails

- **WHEN** the combination of submission 6 on `main` fails on the check `cli:test`
- **THEN** the store holds one `v1.Judged` event naming the combination, the result `failed` and the check `cli:test`

### Requirement: Each blame is a blamed event

Once `sluice host` writes that a submission is blamed for a combination's failure, the drive's store SHALL hold one `v1.Blamed` event naming the repository, the branch, the submission's number, the combination and when.

#### Scenario: A submission blamed

- **WHEN** submission 6 on `main` is blamed for its combination's failure
- **THEN** the store holds one `v1.Blamed` event naming submission 6 and that combination, after the `v1.Judged` event of that combination

### Requirement: Each landing is a landed event

Once `sluice host` writes a landing, the drive's store SHALL hold one `v1.Landed` event naming the repository, the branch, the numbers of the submissions landed, the branch's revision after it, how it landed and when. How it landed SHALL be `tested` for a combination that passed, `beside` for work landed beside the chain, and `elsewhere` for work that the branch already held.

#### Scenario: A combination lands

- **WHEN** the passed combination of submissions 4 and 5 lands on `main` at revision `r`
- **THEN** the store holds one `v1.Landed` event naming submissions 4 and 5, revision `r` and `tested`

#### Scenario: Work the branch already held

- **WHEN** a round finds that `main` already holds the work of submission 7, landed at revision `r` by a landing that sluice did not make
- **THEN** the store holds one `v1.Landed` event naming submission 7, revision `r` and `elsewhere`

### Requirement: An event is committed only once its write stands

`sluice host` SHALL commit a write's events to the drive's store only after the branch's records took the write, and in the order that the write adds them to the branch's log. A write that the records refuse SHALL commit nothing, and so SHALL a write that changes nothing.

#### Scenario: A write refused

- **WHEN** a round's write of a branch's records is refused, because the records were written since the round read them
- **THEN** the store holds no event of that write

#### Scenario: A whole life in order

- **WHEN** a submission is written, put under test in a combination that passes, and landed
- **THEN** the store's events for it are `v1.Submitted`, `v1.Combined`, `v1.Judged` and `v1.Landed`, in that order

### Requirement: The branch's records stay the queue's records

The branch's records SHALL stay what every reader of sluice reads of the
queue, and what decides each round. A commit to the drive's store that
fails SHALL leave the write of the records standing, and `sluice host`
SHALL say the failure in its log, naming the store and the branch. The
round SHALL go on. A delivery is the one event whose commit is tried
again: its outcome's outbox item stays until it stands.

#### Scenario: A store that cannot be written

- **WHEN** the folder of the drive's store cannot be written, and a
  submission is queued on `main`
- **THEN** the submission lands, `sluice status` reads it landed, and
  the host's log names the store and `main`

### Requirement: A submission with no drive goes to the drive local

A submission with no drive SHALL go to the drive `local`, the host's own, whose store is `sluice_local`. Each drive's store SHALL be named `sluice_<drive>` and kept in the host process's folder, at `$XDG_STATE_HOME/sluice/host/stores/sluice_<drive>/`. The store of `local` SHALL have no backend: nothing of it leaves the host.

#### Scenario: Two repositories, one store

- **WHEN** a submission with no drive lands in the repository `o/a` and another in `o/b`
- **THEN** the store in `host/stores/sluice_local/` holds the events of both, each naming its own repository

#### Scenario: A drive's own folder

- **WHEN** a submission that names the drive `d1` lands, and another with no drive lands
- **THEN** `host/stores/sluice_d1/` holds the events of the first, and `host/stores/sluice_local/` holds the events of the second

### Requirement: sluice host is the one process that opens the store

Only `sluice host` SHALL open a drive's store on a host. While a store is open, its folder's lock SHALL refuse a second opening. `sluice host` SHALL hold each store open for as long as it runs, and SHALL open it again where `host.toml` gives its drive another backend. Before it ends, and before it hands over to a newer sluice, it SHALL shut each store, so that the process after it finds every event that it committed.

#### Scenario: A hand-over keeps every event

- **WHEN** a submission is written, a newer sluice's command has the host process hand over, and the submission then lands
- **THEN** the store holds the submission's `v1.Submitted` event and its `v1.Landed` event

#### Scenario: A second host process opens no store

- **WHEN** `sluice host` runs and holds the drive's store, and a second `sluice host` starts on the same state folder
- **THEN** the second ends at once, and the first still commits each event of the next landing

### Requirement: The store holds only what its events name

An event of sluice's store SHALL hold only the fields that its schema names. It SHALL hold no path on the host, no session, no trace context, no task's output and no file of the repository.

#### Scenario: A submission from a worktree

- **WHEN** an agent submits from a worktree at `/home/a/work/o-r.feature`, in a session that the driver names
- **THEN** the store's `v1.Submitted` event for it holds neither the worktree's path nor the session

#### Scenario: A preview whose command fails

- **WHEN** a preview's command prints `boom` and exits 1, in its checkout on the host
- **THEN** no event of the preview holds its checkout's path, its ports' variables or `boom`

### Requirement: A submission's drive is the one its submit names

`sluice submit --drive <id>` SHALL record `<id>` as the drive of each submission that it makes, from a worktree, by name or as one act of several worktrees, and the submission's record SHALL keep it. sluice SHALL take a submission's drive from no other source. A submit with no `--drive` SHALL make submissions with no drive. A submission carried to another home SHALL keep its drive.

#### Scenario: A submit that names a drive

- **WHEN** an agent runs `sluice submit main --drive 7c9e6679-7425-40de-944b-e07fc1f90ae7 --no-wait` from a worktree
- **THEN** the submission's record names the drive `7c9e6679-7425-40de-944b-e07fc1f90ae7`

#### Scenario: A submit that names no drive

- **WHEN** an agent runs `sluice submit main --no-wait` from a worktree
- **THEN** the submission's record names no drive

#### Scenario: Several worktrees as one act

- **WHEN** an agent runs `sluice submit main --drive d1 --worktree ../a --worktree ../b --no-wait`
- **THEN** each of the two submissions' records names the drive `d1`

### Requirement: A drive that is not of a drive's form is refused

`sluice submit` SHALL refuse a `--drive` that is empty or that holds a character other than a letter, a digit, `-` or `_`. It SHALL exit 64 and name the drive given, before it reads the branch or makes a submission. `--drive` given with `--check` or `--status` SHALL be a usage error that exits 64.

#### Scenario: A drive with a slash

- **WHEN** an agent runs `sluice submit main --drive a/b`
- **THEN** it exits 64, its words name `a/b`, and the branch's records hold no new submission

#### Scenario: A drive with a status

- **WHEN** an agent runs `sluice submit main --drive d1 --status`
- **THEN** it exits 64, and nothing is read

### Requirement: Each event goes to the store of each drive its submissions carry

`sluice host` SHALL commit a submission's `v1.Submitted` and `v1.Blamed` events to the store of the submission's drive. It SHALL commit a `v1.Combined`, `v1.Judged` or `v1.Landed` event once to the store of each drive that a submission of its combination or its landing carries. Each store SHALL hold its events in the order of the branch's log.

#### Scenario: One drive

- **WHEN** submissions 4 and 5 each name the drive `d1`, and are tested together in one combination that passes and lands
- **THEN** the store `sluice_d1` holds both `v1.Submitted` events, then one `v1.Combined`, one `v1.Judged` and one `v1.Landed`, and the store `sluice_local` holds none of them

#### Scenario: Two drives in one combination

- **WHEN** submission 4 names the drive `d1` and submission 5 names no drive, and they are tested together in one combination that passes and lands
- **THEN** `sluice_d1` holds the `v1.Submitted` of 4, and `sluice_local` holds the `v1.Submitted` of 5, and each store holds the combination's `v1.Combined`, its `v1.Judged` and its `v1.Landed` once

### Requirement: A drive's store syncs while an account's host.toml names its drive and lists the store

A drive's store SHALL sync with its object in the cloud while a `host.toml` in flume's accounts folder, `$XDG_CONFIG_HOME/flume/accounts/<account>/host.toml`, names the drive and lists `sluice` among the drive's `stores`. The drive `local` SHALL never sync. `sluice host` SHALL take a change of `host.toml` once the file changes and at the drive's next commit, with no restart.

#### Scenario: A landing reaches the cloud

- **WHEN** a host whose `host.toml` names the drive `d1` and lists `sluice` among its stores lands a submission that names `d1`, with the cloud's Worker in its local stage
- **THEN** a second host attached to `d1` reads the submission's `v1.Submitted`, `v1.Combined`, `v1.Judged` and `v1.Landed` from its own copy of `sluice_d1`, and neither host's store folder holds a sync token

#### Scenario: The host attaches while sluice host runs

- **WHEN** `sluice_d1` is open with no backend, an account's `host.toml` that names `d1` and lists `sluice` among its stores is then written, and a write commits to `sluice_d1`
- **THEN** `sluice_d1` syncs with its object in the cloud from that commit on

#### Scenario: The host attaches with nothing to commit

- **WHEN** `sluice_d1` is open with no backend, and an account's `host.toml` that names `d1` and lists `sluice` among its stores is then written, with no write after it
- **THEN** within two seconds `sluice_d1` holds the cloud's object as its backend

### Requirement: A store that no host.toml lists stays on the host alone

A drive's store SHALL have no backend while no `host.toml` names the drive, and while the `host.toml` that names it does not list `sluice` among the drive's `stores` or gives the drive no `stores`. Such a store SHALL open, and take each commit, on the host alone.

#### Scenario: A drive that no host.toml names

- **WHEN** a submission that names `d1` lands on a host with no `host.toml`
- **THEN** `sluice_d1` holds its events and has no backend, and nothing of it leaves the host

#### Scenario: A drive whose host.toml does not list the store

- **WHEN** an account's `host.toml` names one drive whose `stores` lists `sluice`, one whose `stores` lists `flume` alone, one whose `stores` is empty and one with no `stores`
- **THEN** sluice serves the store of each, the first with the cloud's object as its backend and the other three with none, and each takes its commits (`a_host_toml_is_read_with_its_drives_stores_and_without` in `crates/sluice-store/src/drive.rs`)

### Requirement: A host.toml that does not read holds a drive's store closed

Where no `host.toml` that reads names a drive, and an account's `host.toml` does not read, `sluice host` SHALL open no store of that drive. It SHALL say on its log the file and why, and the write SHALL stand. It SHALL try again at the drive's next commit. The drive `local` SHALL read no `host.toml`.

#### Scenario: A later format

- **WHEN** an account's `host.toml` names the format `weir-attachment/2`, and a submission that names `d1` is queued on `main`
- **THEN** the submission lands, and the host's log names that `host.toml` and the store `sluice_d1`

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

### Requirement: Version 7 holds the quarantine's events

Version 7 of the pinned set's `stores/sluice/` SHALL hold
`v7.TestFlaky`, `v7.TestQuarantined`, `v7.QuarantinedTestRan` and
`v7.TestReleased`, each naming the permission `sluice.judge`, closed,
and naming the repository, the task and the test. sluice host
SHALL write the quarantine's events in version 7 alone.

#### Scenario: weir reads the six versions

- **WHEN** `weir schema gen "$SLUICE_PUBLISHED_SCHEMAS/stores/sluice" --rust <folder>` runs in the devenv shell, with weir at the revision that sluice's crates take
- **THEN** it exits 0, the Rust it writes holds the events of versions 1 to 6 as before, and it holds the four quarantine events of version 7

#### Scenario: Each quarantine event's examples read as its schema gives them

- **WHEN** a test reads each example that a quarantine event's file of version 7 gives through the event's generated Rust type, and writes it back
- **THEN** each example comes back as the same JSON value

#### Scenario: The quarantine's fields

- **WHEN** the files of version 7 are read
- **THEN** `v7.TestFlaky` requires `repository`, `task`, `test`, `branch`, `combination` and `found_at`; `v7.TestQuarantined` requires `repository`, `task`, `test`, `approvals` and `quarantined_at`, and each approval its `artifact`, `approver`, `at` and `signature`; `v7.QuarantinedTestRan` requires `repository`, `task`, `test`, `branch`, `combination`, `result`, `toward_release` and `ran_at`, where `result` is `passed`, `failed`, `flaky` or `absent`; and `v7.TestReleased` requires `repository`, `task`, `test`, `passes` and `released_at`

#### Scenario: A quarantine's event keeps its approvals whole

- **WHEN** sluice host commits the quarantine of `app:test` `app::cli::a_refund_is_refused` on an approval by `member-7f3a`
- **THEN** the store holds a `v7.TestQuarantined` whose `approvals` hold that approval's entry, approver, time and signature, and the test's row names `member-7f3a`

### Requirement: The quarantine's events go to the drive that registers the repository

`sluice host` SHALL commit each quarantine event of a repository to the
store of the drive whose `host.toml` registers the repository, else to
the store of the drive `local`, and SHALL read the repository's list
from that store alone. A commit that fails SHALL be said on the host's
log, naming the store, and the round SHALL go on.

#### Scenario: A repository no drive registers

- **WHEN** no `host.toml` registers `acme/shop`, and a round of `acme/shop` finds a flaky test
- **THEN** the store `sluice_local` holds its `v7.TestFlaky`

### Requirement: The store keeps a row of each test on a list

The store SHALL keep one row for each repository, task and test that a
`v7.TestFlaky` named: its state, `flaky`, `quarantined` or `released`,
when it was found and on which branch, when it was quarantined and by
which approvers, how many runs toward its release in a row it has
passed, and when it was released. A `v7.TestFlaky` of a released test
SHALL make its row `flaky` again, with no passes.

#### Scenario: Found, quarantined and released

- **WHEN** the store holds a `v7.TestFlaky`, a `v7.TestQuarantined` and a `v7.TestReleased` of `app:test` `app::cli::a_refund_is_refused`
- **THEN** its row is `released`, and holds the time of each

#### Scenario: Found again after its release

- **WHEN** the row of a released test has 20 passes, and the store takes a `v7.TestFlaky` of it
- **THEN** its row is `flaky` with 0 passes

### Requirement: The store counts a quarantined test's passes toward its release

A `v7.QuarantinedTestRan` whose `toward_release` is true SHALL add one
to its row's passes where its `result` is `passed`, set them to 0 where
it is `failed` or `flaky`, and leave them where it is `absent`. One
whose `toward_release` is false SHALL leave them as they are.

#### Scenario: A failure toward its release starts the passes again

- **WHEN** a quarantined test's row has 2 passes, and the store takes a `v7.QuarantinedTestRan` of it with `toward_release` true and `result` `failed`
- **THEN** its row has 0 passes and is still `quarantined`

#### Scenario: A run of another branch counts nothing

- **WHEN** a quarantined test's row has 2 passes, and the store takes a `v7.QuarantinedTestRan` of it with `toward_release` false and `result` `failed`
- **THEN** its row still has 2 passes

### Requirement: sluice's store of the host belongs to no drive and never syncs

`sluice host` SHALL keep sluice's store of the host, `sluice_host`, in
`host/stores/sluice_host/`, opened by it alone and speaking the versions
every store speaks. The store of the host SHALL have no backend and
SHALL read no `host.toml`, whatever drives the host's `host.toml` files
name, so nothing of it leaves the host. It SHALL hold the host's own
facts alone, and no event of a drive.

#### Scenario: An attached host

- **WHEN** an account's `host.toml` names the drive `d1`, `sluice_d1` syncs, and a worktree is claimed
- **THEN** `host/stores/sluice_host/` holds the claim's `v5.WorktreeClaimed`, and the store of the host has no backend

#### Scenario: A host.toml that does not read

- **WHEN** an account's `host.toml` names the format `weir-attachment/2`, and a worktree is claimed
- **THEN** the claim is taken, and `host/stores/sluice_host/` holds its `v5.WorktreeClaimed`

#### Scenario: The store of the host after a restart

- **WHEN** a worktree is claimed, and `sluice host` stops and starts again
- **THEN** `host/stores/sluice_host/` holds the claim's `v5.WorktreeClaimed` once, and the claim stands

### Requirement: No read of the host's drives takes the store of the host for a drive

`sluice host` SHALL list no drive `host` among the drives whose stores it
keeps or serves: each read of what is owed, and each drive a `host.toml`
names, SHALL leave out the store of the host. A write of any drive's
event to the drive `host` SHALL fail with words that name the store of
the host, and the write SHALL stand.

#### Scenario: The stores kept for what is owed

- **WHEN** `host/stores/` holds `sluice_host`, `sluice_local` and `sluice_d1`, and `sluice host` reads what is owed
- **THEN** it reads the drives `d1` and `local`, and no drive `host`

#### Scenario: A host.toml that names a drive host

- **WHEN** an account's `host.toml` names the drives `d1` and `host`, and `sluice host` starts
- **THEN** it serves the store of `d1`, serves no drive `host`, and the store of the host has no backend

#### Scenario: A record that names the drive host

- **WHEN** a write of a branch's records adds a submission whose record names the drive `host`, as a submission carried from another home keeps its drive
- **THEN** the write stands, the store of the host holds none of its events, and the host's log names the store of the host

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

`sluice host` SHALL open each store speaking each version that the pinned set's `stores/sluice/` holds, and sluice SHALL keep no list of versions of its own.

#### Scenario: The spoken versions

- **WHEN** a test reads the versions that `sluice host` speaks beside the version folders of the pinned set's `stores/sluice/`
- **THEN** they are the same, version 6 among them

### Requirement: Version 6 holds a shared branch's records, a host's sign of life and its signed runs

Version 6 of the pinned set's `stores/sluice/` SHALL hold `v6.RecordsWritten`, naming the permission `sluice.record`, `v6.HostAlive`, naming `sluice.alive`, and `v6.RunsSigned`, naming `sluice.sign`, each closed.

#### Scenario: weir reads version 6

- **WHEN** `weir schema gen "$SLUICE_PUBLISHED_SCHEMAS/stores/sluice" --rust <folder>` runs in the devenv shell, with weir at the revision that sluice's crates take
- **THEN** it exits 0, and the Rust it writes holds `v6.RecordsWritten`, `v6.HostAlive` and `v6.RunsSigned`

#### Scenario: Each event's examples of version 6 read as its schema gives them

- **WHEN** a test reads each example that a file of version 6 gives through the event's generated Rust type, and writes it back
- **THEN** each example comes back as the same JSON value

#### Scenario: Version 6's fields

- **WHEN** the files of version 6 are read
- **THEN** `v6.RecordsWritten` requires `repository`, `branch`, `write`, `put`, `append`, `remove` and `written_at`; `v6.HostAlive` requires `repository`, `host`, `held`, `bound` and `at`; and `v6.RunsSigned` requires `repository`, `signer`, `signed_at` and `records`
