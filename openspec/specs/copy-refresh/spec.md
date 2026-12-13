# copy-refresh Specification

## Purpose
Lets a host keep its copies of every repository fresh for a person who
reads them with no network: the host's settings name the root of its
clones, and turn on the refresh of the copies, a fetch of each clone
under it at an interval
(`sluice-host-alone-fetches-and-only-when-an-act-asks@8b34f363a28c`,
items 1 and 5).

## Requirements

### Requirement: The host's settings name the clone root

`[clones] root` of the host's settings SHALL name the folder that holds
the host's one clone of each repository: an absolute path, or `~` or a
path under `~/`, read at the home, as flume host reads its
`[host] clones`. Any other value SHALL be refused naming `[clones] root`
and the forms it takes. Where unset, the host SHALL name no root.

#### Scenario: A root under the home

- **WHEN** the host's settings hold `[clones] root =
  "~/.local/share/boomdrive/repositories"` on a host whose home is
  `/Users/alice`
- **THEN** sluice reads the root `/Users/alice/.local/share/boomdrive/repositories`
  (`the_clone_root_is_read_at_the_home` in
  `crates/sluice/src/instance.rs`)

#### Scenario: A root that is no absolute path

- **WHEN** the host's settings hold `[clones] root = "repositories"`
- **THEN** sluice refuses the settings, naming `[clones] root` and saying
  it is an absolute path or one under `~/`
  (`a_clone_root_that_is_no_absolute_path_is_refused` in
  `crates/sluice/src/instance.rs`)

### Requirement: A clone is a bare repository under the root

A clone under the root SHALL be a bare repository at
`<root>/<owner>/<name>/<name>.git`, its `HEAD` a file and its `objects`
and `refs` folders, as flume host finds the host's clone of
`<owner>/<name>`. A folder or file under the root that is no such clone
SHALL be passed over, and nothing under the root SHALL be made, moved or
removed by the refresh of the copies.

#### Scenario: A plain folder beside a clone

- **WHEN** the root holds a bare repository at `acme/atlas/atlas.git`, a
  plain folder at `acme/other/other.git`, and a file at `acme/notes`
- **THEN** the clones under the root are `acme/atlas` alone, and the
  root holds the same entries after the refresh of the copies
  (`the_clones_under_the_root_are_its_bare_repositories` in
  `crates/sluice/src/host_process/clones.rs`)

### Requirement: The refresh of the copies is off unless the host turns it on

`[clones] refresh = true` SHALL turn on the refresh of the copies, and
`[clones] refresh_interval` SHALL give its interval, a duration such as
`"5m"`, 5 minutes where unset. Where `refresh` is unset or false, sluice
host SHALL fetch no clone on a schedule. `refresh = true` with no
`[clones] root` SHALL be refused, naming both keys.

#### Scenario: The refresh left unset

- **WHEN** the root holds three clones and the host's settings name the
  root alone, and sluice host runs for an hour on a paused clock with no
  act
- **THEN** no clone's remote is asked
  (`with_the_refresh_off_no_clone_is_fetched` in
  `crates/sluice/src/host_process/clones.rs`)

#### Scenario: A refresh with no root

- **WHEN** the host's settings hold `[clones] refresh = true` and no
  `root`
- **THEN** sluice refuses the settings, naming `[clones] refresh` and
  `[clones] root`
  (`a_refresh_with_no_root_is_refused` in
  `crates/sluice/src/instance.rs`)

### Requirement: An interval is a minute or more

`[clones] refresh_interval` SHALL be a duration of one minute or more. A
shorter duration, or a value that is no duration, SHALL be refused,
naming the key and the least it takes.

#### Scenario: An interval of thirty seconds

- **WHEN** the host's settings hold `[clones] refresh_interval = "30s"`
- **THEN** sluice refuses the settings, naming
  `[clones] refresh_interval` and `1m`
  (`an_interval_under_a_minute_is_refused` in
  `crates/sluice/src/instance.rs`)

### Requirement: The refresh of the copies fetches as an act's ask does

Each fetch of the refresh of the copies SHALL be the fetch an act's ask makes of the
clone's remote: one call for its branches and sluice's records, through
the repository's one fetcher. An ask within the floor SHALL join it, a
refusal's wait SHALL hold it back, and the age of the copy SHALL move
with it. A refused fetch SHALL leave the copy as last fetched, its
refusal shown in the overview's `copies`.

#### Scenario: The remote refuses the refresh

- **WHEN** the refresh of the copies is on and a clone's `origin`
  refuses its fetch
- **THEN** the copy reads as last fetched, `sluice overview --json` in
  the clone gives `origin`'s copy with the remote's words as `refused`,
  and an act that asks within the wait gets that refusal with no call
  (`a_refused_refresh_holds_back_the_clone_as_an_act_does` in
  `crates/sluice/src/host_process/clones.rs`)

#### Scenario: The age of the copy moves

- **WHEN** the refresh of the copies fetches a clone's `origin` and the
  remote answers
- **THEN** `sluice overview --json` in the clone gives `origin`'s copy
  with `began` that fetch's start
  (`a_refresh_moves_the_age_of_the_copy` in
  `crates/sluice/src/host_process/clones.rs`)

### Requirement: A change of the refresh of the copies is taken up between passes

sluice host SHALL take up a change of `[clones]` as it takes up every
change of the host's settings, with nothing restarted by hand: the root,
the refresh of the copies and its interval count from the change.

#### Scenario: The refresh turned on

- **WHEN** sluice host runs with the refresh of the copies off, and the host's file is
  changed to hold `[clones] root` with one clone under it and
  `refresh = true`
- **THEN** within one interval of the change, the clone's remote is
  asked once
  (`the_refresh_turned_on_is_taken_up` in
  `crates/sluice/src/host_process/clones.rs`)
