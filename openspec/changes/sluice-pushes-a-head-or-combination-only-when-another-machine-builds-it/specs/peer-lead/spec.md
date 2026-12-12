# Spec Delta

## MODIFIED Requirements

### Requirement: A submission goes on without its submitter's host
A submission to a branch whose state is on the remote SHALL write its
entry to the remote's state, its head pushed where
remote-heads-and-combinations says, then wake a host or pool able to
advance the branch. Once its head is on the remote or held by the lead,
it SHALL reach its outcome with no host of its submitter running
whenever one is (111).

#### Scenario: Submit and close the laptop
- **WHEN** a session on a host that `main` does not accept as its lead submits to `main`, and its host is switched off straight after
- **THEN** another host or a pool's job advances `main`, the submission lands, and its session reads it landed when its host returns

#### Scenario: The lead's own submission waits for its host
- **WHEN** host A leads `main`, a session on A submits `#4` to `main`, and A is switched off before a run of a combination holding `#4` opens to another host or a pool
- **THEN** host B takes `main` after the lease, `#4` waits for its head from A, and once A starts again and pushes it, B tests `#4` and lands it

#### Scenario: A waiting submit runs rounds
- **WHEN** a session runs `sluice submit main` and waits, and no other host is leading `main`
- **THEN** the waiting submit takes `main` and runs rounds while its host is up, as any lead does
