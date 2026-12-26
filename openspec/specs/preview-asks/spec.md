# preview-asks Specification

## Purpose
How `sluice host` takes the cloud's ask of a preview from a drive's store, declines one it cannot run, stops one at the cloud's asking, and ends one at its lease's end.

## Requirements

### Requirement: sluice host reads the asks that name its host

`sluice host` SHALL read each `v8.PreviewRequested` in the store of each drive it serves whose host is this host's id, as the `host.toml` that names the drive gives it, once the store holds it and again each minute. It SHALL take no ask that names another host, and SHALL write nothing of such an ask.

#### Scenario: An ask for this host

- **WHEN** the store of the drive `d1`, which this host's `host.toml` names, comes to hold a `v8.PreviewRequested` naming this host's id, the repository `o/r`, the branch `main` and its revision `R2`
- **THEN** within two seconds `sluice previews --json` in `o/r` lists a preview of `R2`, in the state `waiting`, `starting` or `up`

#### Scenario: An ask for another host

- **WHEN** the store of `d1` holds a `v8.PreviewRequested` of `o/r` on `main` at `R2` naming another host's id
- **THEN** `sluice previews --json` in `o/r` lists no preview of `R2`, and the store of `d1` holds no event after the ask

### Requirement: An ask is taken as a preview of its branch and revision

For an ask it takes, `sluice host` SHALL make the preview that `sluice preview <branch> <revision> --drive <drive>` makes in the repository the ask names, `<drive>` being the drive whose store holds the ask, with the ask's id as the preview's id and the ask's lease's end as its lease. It SHALL find the repository by its name as sluice names it, without regard to ASCII case.

#### Scenario: The ask's preview starts

- **WHEN** the store of `d1` holds a `v8.PreviewRequested` naming this host, the preview id `<id>`, the repository `O/R`, the branch `main`, its landed revision `R2` and the lease's end `12:00`, and the host holds the repository `o/r`
- **THEN** `sluice previews --json` in `o/r` lists the preview of `R2` with the lease `12:00`, and the store of `d1` holds a `v8.PreviewStarted` naming `<id>`, `main` and `R2`

#### Scenario: The ask's preview comes up

- **WHEN** the preview command of an ask's preview exits 0
- **THEN** the store of the ask's drive holds a `v8.PreviewReady` naming the ask's id, after its `v8.PreviewStarted`

### Requirement: An ask's preview waits for room as any preview

An ask's preview SHALL wait for room in the host's bound, never in the reserve, as a preview that `sluice preview` asks for waits. The host's reading of its other asks and its passes SHALL go on while it waits.

#### Scenario: The bound is full

- **WHEN** the host's bound is full and the store of `d1` comes to hold an ask of `R2` naming this host
- **THEN** `sluice previews --json` lists the preview of `R2` as `waiting`, the store holds no `v8.PreviewStarted` of it, and once a run ends and gives room the preview's command starts and the store holds its `v8.PreviewStarted`

### Requirement: An ask makes one preview

An ask SHALL make at most one preview, and the store SHALL hold each of its events once, however often the host reads the ask, and when the host process starts again while the preview waits or runs.

#### Scenario: The host starts again while the preview waits

- **WHEN** an ask's preview waits for room, and `sluice host` is stopped and started again
- **THEN** the started host takes up the same preview, with the same id, names and ports, and the store of the ask's drive holds one `v8.PreviewStarted` of it once it starts

#### Scenario: An ask read again

- **WHEN** an ask's preview is up, and the host reads the store's asks at its next minute
- **THEN** the store holds one `v8.PreviewStarted` and one `v8.PreviewReady` of the ask's id, and no preview command runs again

### Requirement: A host declines an ask it cannot run

Where `sluice preview` would refuse an ask's preview, `sluice host` SHALL commit one `v8.PreviewDeclined` to the store that holds the ask, naming the ask's preview id and repository, the time, and the first thing the host lacks in the refusal's words, at most 500 characters. It SHALL make nothing and take no port for that ask.

#### Scenario: A repository the host does not hold

- **WHEN** the store of `d1` holds an ask naming this host and the repository `o/studio`, which no repository that the host holds with sluice is named
- **THEN** the store of `d1` holds one `v8.PreviewDeclined` of the ask, whose words name `o/studio`

#### Scenario: A revision the branch has not landed

- **WHEN** the store of `d1` holds an ask of `o/r` on `main` at a revision that `main` has not landed
- **THEN** the store holds one `v8.PreviewDeclined` of the ask, whose words say that `main` has not landed it, and no checkout is made

#### Scenario: A revision with no preview table

- **WHEN** the store of `d1` holds an ask of `o/r` on `main` at `R2`, whose `.config/sluice.toml` has no `[preview]` table
- **THEN** the store holds one `v8.PreviewDeclined` of the ask, whose words name the missing table

### Requirement: An ask of a revision whose preview stands is declined

Where a preview of the ask's revision stands on the host under another id, `sluice host` SHALL decline the ask, its words naming the preview that stands, and SHALL leave that preview as it is.

#### Scenario: A caller's preview of the same revision

- **WHEN** a caller's `sluice preview main <R2>` is up, and the store of `d1` comes to hold an ask of `R2` naming this host
- **THEN** the store of `d1` holds one `v8.PreviewDeclined` of the ask naming the standing preview, and the caller's preview is still up with its own id

### Requirement: A failure to take an ask that is no refusal is tried again

A failure to take an ask that is not a refusal of `sluice preview`, such as a git command that fails, SHALL be said on the host's log naming the ask's preview id. It SHALL commit no decline, and the host SHALL take the ask again at its next reading of it.

#### Scenario: A checkout that cannot be made

- **WHEN** the checkout of an ask's preview fails to be made once, and then can be
- **THEN** the host's log names the ask's id and the failure, the store holds no `v8.PreviewDeclined` of it, and after the host's next reading the store holds its `v8.PreviewStarted`

### Requirement: A stop ends the preview its ask made

Once the store holds a `v8.PreviewStopRequested` naming a preview that the host made for an ask, `sluice host` SHALL release that preview as `sluice release` does. The store SHALL then hold the preview's `v8.PreviewEnded` naming `stopped`.

#### Scenario: A stop of an up preview

- **WHEN** an ask's preview is up, and the store of its drive comes to hold a `v8.PreviewStopRequested` naming its id
- **THEN** within two seconds the preview's release command has run, `sluice previews` no longer lists it, and the store holds its `v8.PreviewEnded` naming `stopped`

### Requirement: A stop of a preview that never started ends its ask

Where a stop names an ask whose preview has not started, because the host has not taken the ask or its preview waits for room, `sluice host` SHALL start nothing for it and let go any checkout made for it. The store SHALL hold one `v8.PreviewEnded` naming the ask's id and `stopped`.

#### Scenario: A stop before the ask is taken

- **WHEN** the store of `d1` comes to hold an ask naming this host and a stop of it together
- **THEN** no checkout is made for it, and the store of `d1` holds one `v8.PreviewEnded` of the ask naming `stopped`, and no `v8.PreviewStarted` of it

#### Scenario: A stop while the preview waits

- **WHEN** an ask's preview waits for room in a full bound, and the store comes to hold a stop of it
- **THEN** `sluice previews` no longer lists it, its ports are free, and the store holds one `v8.PreviewEnded` of it naming `stopped` and no `v8.PreviewStarted`

### Requirement: A stop ends only a preview made for an ask

A stop SHALL end only a preview that `sluice host` made for the ask that the stop names. A preview that `sluice preview` made at a caller's asking SHALL be ended by no stop.

#### Scenario: A stop that names a caller's preview

- **WHEN** a caller's `sluice preview main <R2>` is up, and the store of `d1` comes to hold a `v8.PreviewStopRequested` naming that preview's id
- **THEN** the caller's preview is still up, and the store holds no `v8.PreviewEnded` of it

### Requirement: An ask's preview ends at its lease's end

`sluice host` SHALL release an ask's preview once its lease's end has passed, within a minute of it, and the store SHALL hold its `v8.PreviewEnded` naming `expired`. An ask whose lease ended before the host took it SHALL make nothing and have no event.

#### Scenario: A lease that ends while the preview is up

- **WHEN** an ask's preview is up, and its lease's end passes with no stop asked
- **THEN** within a minute of the lease's end its release command has run, and the store holds its `v8.PreviewEnded` naming `expired`

#### Scenario: A lease that ended before the ask was taken

- **WHEN** `sluice host` starts and reads an ask naming this host whose lease's end has passed
- **THEN** no checkout is made for it, and the store holds no event of it after the ask

### Requirement: A stop or a lease's end whose release fails holds the preview

Where the release at a stop or at a lease's end fails, `sluice host` SHALL keep the preview held with its failure, as a release that fails keeps it, SHALL say the failure on its log, and SHALL not run that release again. The store SHALL hold no end of it until `sluice release <preview> --accept-failure` frees it, naming `cleanup_waived`.

#### Scenario: A release command that fails at a stop

- **WHEN** an ask's preview is up, its release command exits 1, and the store comes to hold a stop of it
- **THEN** `sluice previews` lists it with its failed release, the store holds no `v8.PreviewEnded` of it, and after `sluice release <preview> --accept-failure` the store holds one naming `cleanup_waived`
