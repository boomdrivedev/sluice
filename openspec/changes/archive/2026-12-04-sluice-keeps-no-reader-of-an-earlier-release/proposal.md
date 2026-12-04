# Proposal

## Why

`an-upgrade-of-flume-or-sluice-starts-with-no-state@3df6bbb4825a`: flume
and sluice hold no code that reads, migrates or rewrites the state of an
earlier release. Every host was reset, so no host keeps the state an
earlier sluice wrote. sluice still holds readers of that state, each kept
so an upgrade could carry what an earlier release left. They read
nothing now, and they make each part they sit in harder to follow.

## What Changes

- **BREAKING** A pull request's check that carries no fields is no longer
  read by its title. A host that follows a request another host takes in
  reads it from the fields of sluice's check on its head alone. A check
  with no fields reads as open.
- **BREAKING** A withdrawal that names no host in `handed_over_to` is no
  longer taken for a hand-over by its words, `<host> takes <branch>'s pull
  requests in`, as sluice 0.60.0 to 0.70.2 wrote it. It holds the pull
  request as any other withdrawal does.
- The host's record of a running check says nothing of an older sluice.
  An entry that names no branch is one admitted for no branch.
- **BREAKING** A checkout's record names its scratch. A record that names
  none does not read, and its scratch is kept as an unreadable record's
  is. sluice keeps no scratch under the repository's `sluice/.tmp/`: it
  gives no run a scratch there, moves none from there to the user's
  directory, and sweeps nothing there.
- **BREAKING** A policy whose `[checkout]` names `method`, `"git-worktree"`
  among them, is refused before anything is made, as any other method was.
- A run's request names when the run started. A moon run's request names
  the store where moon keeps its manifests. A request without them does
  not read. A run with no dependencies to read through, as one its time
  limit ended, reads a skipped target through nothing.

Nothing takes the place of what is removed.

## Capabilities

### New Capabilities

None.

### Modified Capabilities

- `request-intake-host`: a check with no fields is not read by its words;
  a hand-over's withdrawal is told only by the host its record names.
- `checkout`: a named method, `"git-worktree"` among them, is refused; a
  policy's `method` is read as no earlier setting.
- `place-scratch`: no checkout keeps its scratch under the repository's
  `sluice/.tmp/`, and the sweep reaches only the user's directory.
- `host-requirements`: a run that noted no system is read as one on a
  host Nix doesn't manage, with no word of an older sluice.
- `run-bound`: the host's record of running checks is counted by this
  sluice's host processes, with no word of an older sluice.

## Impact

- `crates/sluice/src/profiles/github/pulls.rs`: the reading of a check by
  its title, and the reading of a withdrawal by its words, go.
- `crates/sluice/src/host_count.rs` and `crates/sluice/src/host_process/room.rs`:
  the entries of an older sluice go from the documentation and the tests.
- `crates/sluice/src/profiles/places.rs` and its tests: the scratch under
  `sluice/.tmp/`, its move, a record that names no scratch, and the method
  read as before go.
- `crates/sluice/src/profiles/checks.rs` and `crates/sluice/src/profiles/moon.rs`:
  a run's request that names no start or no store does not read.
- `crates/sluice-core/src/policy.rs`: a test drops the method it read.
- The site: the configuration, state and pull-request pages drop what they
  say of an older sluice's checks, scratch and method.

## Out of scope

Other readers of an earlier release's state stand outside the parts this
change names. Each goes in a change of its own:

- a withdrawal's `handed_over_to`, which no release writes now, and its
  reading in the core and in the pull-request profile;
- the removal of `<common>/sluice/.caches/`, which an earlier sluice
  saved, when a checkout is made, and the `caches` a checkout's record
  reads and ignores;
- a submission recorded with no subject, a branch's records with no
  revision it must contain, and the other records an older sluice wrote,
  each in its own part of the core.
