## ADDED Requirements

### Requirement: A read of the branch that a round could not make is logged

When a round cannot read the branch's revision from the branch's remote,
the branch's log SHALL gain a `read-refused` line naming the host, the
remote, the ref asked for, and what git said of the refusal, whole and
unchanged. sluice's own note on the refused credentials SHALL NOT be
part of it (133).

#### Scenario: A fetch of the branch is refused

- **WHEN** a round on `build-1` fetches `main` from `origin` and git
  says `remote: Repository not found.` then `fatal: repository
  'https://github.com/acme/app.git/' not found`
- **THEN** `main`'s log gains
  `{"event":"read-refused","host":"build-1","remote":"origin","asked":"refs/heads/main","said":"remote:
  Repository not found.\nfatal: repository
  'https://github.com/acme/app.git/' not found"}` with its time

#### Scenario: The note on the credentials stays out of the line

- **WHEN** the refusal stood after sluice tried a fresh credential, and
  sluice's error names each refused credential and its age
- **THEN** the line's `said` holds git's words alone, and the round's
  error still names the credentials

### Requirement: The host keeps a standing refusal until the log holds it

While a refusal stands, the host SHALL keep its causes, its first time
and its count of rounds in its own state, apart from the branch's
records. A line that could not be written when it happened, because the
store of the branch's records could not be read or written, SHALL be
written in the host's first write to the branch's records after, at the
time it happened, and once written SHALL NOT be written again (73, 133).

#### Scenario: Nothing is decided from the kept refusal

- **WHEN** a host keeps a standing refusal of `main`
- **THEN** no round, gate, landing or submission reads it, and only
  `sluice status` and the next write of the log do

#### Scenario: The remote refuses and the store answers

- **WHEN** `main` is on `origin`, and a round cannot fetch `main`
- **THEN** that round writes the `read-refused` line before it fails

## MODIFIED Requirements

### Requirement: The end of a refusal is logged with how long and how many rounds

When a round on a host whose refusal stands reads the branch again, the
log SHALL gain a `read-again` line naming the host, the remote, when the
refusal began, how many seconds it stood and how many of that host's
rounds it refused. A round that never reached the remote, its branch's
lock held elsewhere, SHALL count as no round (133).

#### Scenario: The remote answers again

- **WHEN** `build-1`'s rounds were refused from 09:16:40 for twelve
  rounds, and its round at 09:46:40 reads `main` from `origin`
- **THEN** `main`'s log gains
  `{"event":"read-again","host":"build-1","remote":"origin","since":"2026-10-26T09:16:40Z","stood":1800,"rounds":12}`
  with the time of that round

#### Scenario: A refusal starts again after it ended

- **WHEN** a read succeeds and a later round is refused again with the
  same words
- **THEN** the log gains a new `read-refused` line, and a new
  `read-again` when that one ends

### Requirement: The round that could not read does nothing else

A round that could not read the branch SHALL form, start and land
nothing, and SHALL end as it does today, its error saying why to whoever
ran it, beside the log and never in its place. Checks already running
SHALL keep running (133; record 0017).

#### Scenario: A waiting submit meets a refusal

- **WHEN** `sluice submit main` waits and the round it runs cannot fetch
  `main`
- **THEN** it prints why the fetch failed as it does today, and the
  branch's log holds the `read-refused` line too

### Requirement: The host keeps a standing intake refusal apart from the round's

While an intake refusal stands, the host SHALL keep its causes, its
first time and its count of intakes in its own state beside, and apart
from, its refusal of the branch's remote, and SHALL write a line not
written when it happened in its first write to the branch's records
after. No round, gate, landing or submission SHALL read it; only `sluice
status` and the next write of the log do (73, 133; rule core.14).

#### Scenario: Kept apart

- **WHEN** `build-1`'s intake of main is refused and its rounds' fetch
  of main is refused too
- **THEN** each refusal is kept, logged and ended on its own

## REMOVED Requirements

### Requirement: A read the round could not make is logged on the branch

**Reason**: "A read of the branch that a round could not make is logged"
states it for a branch's records as they are, without the scenarios that
they made untrue.

**Migration**: Read "A read of the branch that a round could not make is
logged" in this spec.

### Requirement: The host keeps a standing refusal until it can be written

**Reason**: "The host keeps a standing refusal until the log holds it"
states it for a branch's records as they are, without the scenarios that
they made untrue.

**Migration**: Read "The host keeps a standing refusal until the log
holds it" in this spec.
