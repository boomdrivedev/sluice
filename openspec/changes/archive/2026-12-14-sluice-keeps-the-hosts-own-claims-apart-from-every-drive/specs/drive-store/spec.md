# Spec Delta

## ADDED Requirements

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

## MODIFIED Requirements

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
