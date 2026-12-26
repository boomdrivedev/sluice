## RENAMED Requirements

- FROM: `### Requirement: Version 6 holds a shared branch's records, a host's sign of life and its signed runs`
- TO: `### Requirement: Version 6 holds three events that sluice reads and never writes`

## ADDED Requirements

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
has the file, or none where the registry has it, and a forge's signed
bundle by its SHA-256.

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

## MODIFIED Requirements

### Requirement: A submission with no drive goes to the drive local

The outcome of a submission with no drive SHALL go to the drive `local`,
the host's own, whose store is `sluice_local`. Each drive's store SHALL
be named `sluice_<drive>` and kept in the host process's folder, at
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
no task's output and no file of the repository, but for what a failed
preview's command said last, cleaned of secrets and paths and cut, in its
end's `error_message`.

#### Scenario: A submission from a worktree

- **WHEN** an agent submits from a worktree at
  `/home/a/work/o-r.feature`, in a session that the driver names
- **THEN** the event of the submission holds neither the worktree's path
  nor the session

#### Scenario: A preview whose command fails

- **WHEN** a preview's command prints `boom` and its checkout's path, and
  exits 1, in its checkout on the host
- **THEN** no event of the preview holds that path or its ports'
  variables, and `boom` is in the `error_message` of its
  `v8.PreviewEnded` alone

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

### Requirement: Each preview started is a started event

Once sluice starts a preview's command, the store of the preview's drive
SHALL hold one `v8.PreviewStarted` event for it. The event SHALL name the
repository, the branch the preview was asked through, its revision, its
id, each of its addresses by its label, and when its command started.

#### Scenario: A preview's command starts

- **WHEN** a caller runs `sluice preview main <R2>` in the repository
  `o/r`, whose policy at `R2` names the address `web`, and its command
  starts
- **THEN** the store holds one `v8.PreviewStarted` event naming `o/r`,
  `main`, `R2`, the preview's id and the address `web` filled in as
  `sluice preview` prints it

#### Scenario: Asked again

- **WHEN** a caller asks for the preview of `R2` a second time, after its
  command started
- **THEN** the store still holds one `v8.PreviewStarted` event for it

### Requirement: A preview read up is an up event

Once sluice first reads that a preview's command exited 0, the store of
its drive SHALL hold one `v8.PreviewReady` event naming the repository,
the preview's id and when sluice read it so. `sluice preview`, `sluice
previews` and the host's own pass SHALL each record it, whichever reads
it first. A preview whose command exited 0 and whose up is not recorded
SHALL be in play for the host's tick.

#### Scenario: Up with no command run after it

- **WHEN** a caller runs `sluice preview main <R2>` without `--wait`, it
  returns while the command runs, the command then exits 0, and no
  command of sluice runs after it
- **THEN** the store holds one `v8.PreviewReady` event for the preview
  after the host's next pass, after its `v8.PreviewStarted`

#### Scenario: Read up twice

- **WHEN** a preview's command exits 0, and `sluice previews` then runs
  twice
- **THEN** the store holds one `v8.PreviewReady` event for the preview

#### Scenario: A failed command is never up

- **WHEN** a preview's command exits 1
- **THEN** the store holds no `v8.PreviewReady` event for the preview

### Requirement: A preview let go is an ended event

Once sluice lets a preview go, the store of its drive SHALL hold one
`v8.PreviewEnded` event naming the repository, the preview's id, when,
and its `reason`: `stopped` at its caller's asking or at a stop,
`expired` at its lease's end, `command_failed`, `host_restarted` where
its command stopped with the host, `checkout_missing`, or
`cleanup_waived` for a free with `--accept-failure`. A release that fails
SHALL end nothing.

#### Scenario: Released at its caller's asking

- **WHEN** a preview of `R2` is up and its caller runs `sluice release`
  of it
- **THEN** the store holds `v8.PreviewStarted`, `v8.PreviewReady` and
  `v8.PreviewEnded` naming `stopped`, in that order

#### Scenario: A command that fails

- **WHEN** a preview's command exits 1, and sluice releases the preview
  for it
- **THEN** the store holds `v8.PreviewStarted` and then
  `v8.PreviewEnded` naming `command_failed`

#### Scenario: A checkout removed by hand

- **WHEN** a preview's checkout is removed with `git worktree remove`,
  and the next `sluice previews` frees it
- **THEN** the store holds a `v8.PreviewEnded` event for it naming
  `checkout_missing`

#### Scenario: A release that fails, then accepted

- **WHEN** a preview's release command fails, and the operator then runs
  `sluice release <preview> --accept-failure`
- **THEN** the store holds no `v8.PreviewEnded` event for the failed
  release, and one naming `cleanup_waived` once it is freed

#### Scenario: An ask's preview at its lease's end

- **WHEN** an ask's preview is up and its lease's end passes
- **THEN** the store holds its `v8.PreviewStarted`, `v8.PreviewReady` and
  `v8.PreviewEnded` naming `expired`, in that order

### Requirement: A preview's events go to the store of its drive

`sluice host` SHALL commit each event of a preview to the store of the
preview's drive alone, in the order of its acts, and those of a preview
with no drive to `sluice_local`. An ask's preview SHALL belong to the
drive whose store holds the ask. A preview whose command never started
SHALL have no event, but for the end of an ask's preview stopped before
it started.

#### Scenario: A preview that names a drive

- **WHEN** a caller runs `sluice preview main <R2> --drive d1`, the
  preview comes up and its caller releases it
- **THEN** `host/stores/sluice_d1/` holds its `v8.PreviewStarted`,
  `v8.PreviewReady` and `v8.PreviewEnded`, and
  `host/stores/sluice_local/` holds none of them

#### Scenario: A preview that names no drive

- **WHEN** a caller runs `sluice preview main <R2>` and its command
  starts
- **THEN** `host/stores/sluice_local/` holds its `v8.PreviewStarted`

#### Scenario: A preview that never started

- **WHEN** a caller is stopped while its preview waits for room in the
  host's bound, and the preview is then released
- **THEN** no store holds an event of that preview

#### Scenario: An ask's preview

- **WHEN** the store of `d1` holds an ask naming this host, and its
  preview comes up
- **THEN** `host/stores/sluice_d1/` holds its `v8.PreviewStarted` and
  `v8.PreviewReady`, and `host/stores/sluice_local/` holds none of them

### Requirement: The store keeps each ask with what became of it

The store of a drive SHALL keep one row of each `v8.PreviewRequested`, by
its preview's id: its repository, branch, revision, host, member, ask's
time and lease's end, and, once its events come, its stop's time, its
decline's time and words, its start's time and its end's time. Each SHALL
keep its first write. An event of a preview that no ask named SHALL write
no row of the asks.

#### Scenario: An ask taken and stopped

- **WHEN** the store of `d1` holds an ask of a preview, its
  `v8.PreviewStarted`, a stop of it and its `v8.PreviewEnded`
- **THEN** the store's row of the ask names its repository, branch,
  revision, host, member, ask's time and lease's end, and holds the
  stop's, the start's and the end's times, with no decline

#### Scenario: A preview no ask named

- **WHEN** a caller's `sluice preview main <R2> --drive d1` starts and is
  released
- **THEN** the store of `d1` holds no row of the asks

#### Scenario: A second stop

- **WHEN** the store holds two stops of one ask, at 10:30 and at 10:40
- **THEN** the ask's row holds the stop's time 10:30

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

## REMOVED Requirements

### Requirement: Each submission written is a submitted event

**Reason**: Version 8 has an event for each thing that happens on a
branch, by its own name, so sluice writes no event of version 1.

**Migration**: None. Every copy of a store is emptied.

### Requirement: Each combination put under test is a combined event

**Reason**: Version 8 has an event for each thing that happens on a
branch, by its own name, so sluice writes no event of version 1.

**Migration**: None. Every copy of a store is emptied.

### Requirement: Each result of a combination is a judged event

**Reason**: Version 8 has an event for each thing that happens on a
branch, by its own name, so sluice writes no event of version 1.

**Migration**: None. Every copy of a store is emptied.

### Requirement: Each blame is a blamed event

**Reason**: Version 8 has an event for each thing that happens on a
branch, by its own name, so sluice writes no event of version 1.

**Migration**: None. Every copy of a store is emptied.

### Requirement: Each landing is a landed event

**Reason**: Version 8 has an event for each thing that happens on a
branch, by its own name, so sluice writes no event of version 1.

**Migration**: None. Every copy of a store is emptied.

### Requirement: An event is committed only once its write stands

**Reason**: The event is the record itself, so there is no other write
that it follows.

**Migration**: `decision-events`' "A decision stands only on what still
holds" and "Which events stand at their commit" say when an event
stands.

### Requirement: The branch's records stay the queue's records

**Reason**: The events of the store are a branch's records.

**Migration**: `decision-events`' "The store's events are the one
record" states it, and `owed-deliveries` says how a delivery is tried
again.

### Requirement: Each event goes to the store of each drive its submissions carry

**Reason**: A branch's events are in one store, whatever drives its
submissions name.

**Migration**: "A branch's events are in the store of the drive that
registers its repository" says which, and "A submission's drive is the
one its submit names" says what its drive is for.

### Requirement: No read of the host's drives takes the store of the host for a drive

**Reason**: "No read or write takes the store of the host for a drive's"
states it for a branch's records as they are, without the scenarios that
they made untrue.

**Migration**: Read "No read or write takes the store of the host for a
drive's" in this spec.
