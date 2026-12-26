# registered-repositories Specification

## Purpose
Has `sluice host` serve each repository that the host's drives register,
though no command of sluice's ever ran in it there, so a machine set
aside for checks takes the checks of every one
(`one-sluice-serves-every-repository-on-a-host@c122dfd48228`).

## Requirements

### Requirement: sluice host serves each repository its drives register

`sluice host` SHALL serve each repository that an account's `host.toml`
registers to a drive the file names, where the host's clone of it has
sluice: records, or a policy at a revision the host holds. It SHALL
serve it as it serves a repository that a command of sluice's ran in,
whether or not one ever ran there. A repository that a command ran in
SHALL be served as before, registered or not.
(`one-sluice-serves-every-repository-on-a-host@c122dfd48228`)

#### Scenario: A machine where no command ran

- **WHEN** a host's `host.toml` registers `acme/atlas` to the drive
  `d1`, its `[clones] root` holds the clone, `[clones] refresh` is on,
  and it runs `sluice daemon`, started in no repository, and no other
  command
- **AND** another host submits to `acme/atlas`'s `main`, which has
  signers and a remote and whose policy trusts the daemon's signer
- **THEN** the daemon's host runs the submission's checks and lands it
- **AND** the host's index lists no repository

#### Scenario: A clone that no drive registers

- **WHEN** the clone root holds clones of `acme/atlas` and `acme/other`,
  both with a policy, the host's index is empty, and `host.toml`
  registers `acme/atlas` alone
- **THEN** the host serves `acme/atlas` and does not serve `acme/other`

#### Scenario: A repository in the index too

- **WHEN** the index lists the clone of `acme/atlas`, and a drive
  registers `acme/atlas`
- **THEN** the host serves it once

#### Scenario: A registered repository with no sluice

- **WHEN** a drive registers `acme/plain`, whose clone holds no policy
  at any revision and no records
- **THEN** the host does not serve it

### Requirement: A registered repository is found at the host's one clone of it

`sluice host` SHALL find a registered repository at the host's one clone under `[clones] root`, `<root>/<owner>/<name>/<name>.git`, its name read in any case. Where no clone stands under the registered name, it SHALL take the clone under one of the earlier names that `host.toml` gives. A registered repository with no clone SHALL be passed over, holding no other back. (`flume-hosts-clone-is-the-hosts-one-clone-of-a-repository@687b55780d3a`)

#### Scenario: A repository renamed on its forge

- **WHEN** `host.toml` registers `acme/atlas` with the earlier name `acme/maps`, and the root holds a clone at `acme/maps/maps.git` alone
- **THEN** the host serves the clone at `acme/maps/maps.git`

#### Scenario: Clones under both names

- **WHEN** `host.toml` registers `acme/atlas` with the earlier name `acme/maps`, and the root holds a clone under each name
- **THEN** the host serves the clone at `acme/atlas/atlas.git` alone, for that registration

#### Scenario: A repository not cloned yet

- **WHEN** `host.toml` registers `acme/atlas` and `acme/new`, and the root holds a clone of `acme/atlas` alone
- **THEN** the host serves `acme/atlas`

### Requirement: A host with no clone root says it finds no registered repository

Where a `host.toml` registers a repository and the host's settings name no `[clones] root`, `sluice host` SHALL say once in its log that it serves none of the registered repositories for lack of `[clones] root`, and SHALL serve the repositories of its index as before. No setting of the host SHALL list the repositories that sluice serves.

#### Scenario: No root set

- **WHEN** `host.toml` registers `acme/atlas`, the settings hold no `[clones]`, and `sluice host` scans what it serves three times
- **THEN** its log names `[clones] root` once, and each repository in its index is served

### Requirement: A change of what the drives register is taken up with no restart

`sluice host` SHALL serve a repository from when a `host.toml` comes to register it, with no restart and no command. It SHALL look again as a `host.toml` changes, as it takes up a change of `[clones]`, and each minute, so a clone made, or a policy that arrives, after the registration is found within a minute.

#### Scenario: A repository registered while it runs

- **WHEN** `sluice host` runs, the root holds a clone of `acme/atlas` with a policy, and `host.toml` is then changed to register `acme/atlas`
- **THEN** the host serves it, its process the same

#### Scenario: A clone made after the registration

- **WHEN** `host.toml` registers `acme/atlas`, and its clone is made under the root while `sluice host` runs
- **THEN** the host serves it at its next look, a minute later at most

### Requirement: A repository no drive registers any more is no longer served for its drive

Once no `host.toml` registers a repository, `sluice host` SHALL serve it only where its index lists it. What is in play there then SHALL go on to its end, and once nothing is, the host SHALL look at it no more. A preview that the cloud asked for there SHALL stand until its stop or its lease's end. The host SHALL remove nothing else of the clone.

#### Scenario: A repository taken off its drive

- **WHEN** the host serves `acme/atlas` for its drive alone, and `host.toml` is changed to register it no longer
- **THEN** the host's next scan does not list it, and its clone stands as it was

#### Scenario: A run in play as its drive drops it

- **WHEN** a submission to `acme/atlas` is under test, served for its drive alone, and `host.toml` is changed to register `acme/atlas` no longer
- **THEN** the host takes the submission to its end
- **AND** where another host then submits to `acme/atlas`, the host neither looks at it nor runs its checks, at the minute's backstop or at a change of the clone's files

#### Scenario: A watch of one its drive dropped

- **WHEN** `sluice watch` follows `acme/atlas`, and `host.toml` is changed to register it no longer
- **THEN** the watch goes on, told nothing of a repository gone, and the host starts no new work there for it

#### Scenario: One a command ran in

- **WHEN** the index lists `acme/atlas`, and `host.toml` is changed to register it no longer
- **THEN** the host serves it still

### Requirement: A preview the cloud asked for outlives its repository's drive

Where a repository served for its drive alone leaves it while a preview that the host made for the cloud's ask stands there, `sluice host` SHALL release that preview at its stop or its lease's end, though the host process started again since. Until then it SHALL NOT decline the ask, and SHALL start no other work there for the preview's sake. It SHALL decline an ask there for which it made nothing. (`sluice-starts-a-preview-only-at-the-clouds-asking`)

#### Scenario: An asked preview that is up as its drive drops the repository

- **WHEN** a preview the cloud asked for in `acme/atlas` is up, served for its drive alone, and `host.toml` is changed to register `acme/atlas` no longer
- **THEN** the preview stands, and the drive's store holds no `v8.PreviewDeclined` of its ask
- **AND** within a minute of its lease's end its release command has run, and the store holds its `v8.PreviewEnded` naming `expired`

#### Scenario: A stop that reaches a host started after the repository left

- **WHEN** a preview the cloud asked for in `acme/atlas` is up, `acme/atlas` is taken off its drive, `sluice host` is stopped and started again, and the store comes to hold a `v8.PreviewStopRequested` naming the preview
- **THEN** the host releases the preview, and the store holds its `v8.PreviewEnded` naming `stopped`

#### Scenario: A new ask of a repository its drive dropped

- **WHEN** a preview the cloud asked for in `acme/atlas` is up, `host.toml` registers `acme/atlas` no longer, and the store comes to hold another ask of `acme/atlas`
- **THEN** the store holds one `v8.PreviewDeclined` of the new ask, and the preview that is up stands

### Requirement: A host.toml that does not read takes no repository away

Where a `host.toml` that `sluice host` read before no longer reads, the host SHALL go on serving each repository that the file registered when it last read, and SHALL say the file and why once in its log for each cause. A `host.toml` that is gone SHALL register nothing.

#### Scenario: A file that stops reading

- **WHEN** the host serves `acme/atlas` for the drive of `acct-1`'s `host.toml`, and that file is replaced by one that does not read
- **THEN** the host serves `acme/atlas` still, and its log names the file once

#### Scenario: A file removed

- **WHEN** the host serves `acme/atlas` for the drive of `acct-1`'s `host.toml`, and that file is removed
- **THEN** the host serves `acme/atlas` no longer, unless its index lists it

### Requirement: Finding a registered repository changes nothing and calls no remote

Finding the registered repositories SHALL start no process, call no remote, make no clone, and write nothing to a clone, to `host.toml` or to the host's index. What another host submitted SHALL reach a registered repository as it reaches any other the host serves: when the host's copy of its remote moves. (`a-host-fetches-only-for-an-act-even-under-load@63287dfe65c7`, `an-idle-tick-starts-no-process@a6aea1a5c1c6`)

#### Scenario: The refresh left off

- **WHEN** `host.toml` registers `acme/atlas`, cloned under the root, the refresh of the copies is off, and the host finds it ten times with no act
- **THEN** no process starts, and the index, the clone and `host.toml` hold what they held
