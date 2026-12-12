## MODIFIED Requirements

### Requirement: The branch's state is one ref written only from the version read
A branch's state SHALL be one commit under `refs/sluice/state/<branch>`,
its tree the branch's state documents and its id the version. Every
write SHALL push a new commit leased on the commit read, and a write
whose lease fails SHALL be refused and reported as written since, and
SHALL fetch the ref again as a part of the write, so the next read
reads what the remote holds (62, 63).

#### Scenario: Two hosts write from one version
- **WHEN** two hosts read `refs/sluice/state/main` at the same commit and both push a write
- **THEN** exactly one push is accepted, and the other host reads its write as refused and reads the state again

### Requirement: A round that read the state last fetched advances nothing
While the remote's refusal of the last ask stands, a round of a branch
whose state is on that remote SHALL form, start and land nothing, and
SHALL fail saying the read failed. Every other read SHALL still show the
state last fetched and say it could not refresh it (80, 133).

#### Scenario: A round with the state's fetch refused
- **WHEN** `main`'s state is on `origin`, a fetch made earlier being kept on the host, and a round's ask of `origin` is refused
- **THEN** the round forms, starts and lands nothing and fails saying the read failed, while `sluice status main` shows the state last fetched and says it could not refresh it
