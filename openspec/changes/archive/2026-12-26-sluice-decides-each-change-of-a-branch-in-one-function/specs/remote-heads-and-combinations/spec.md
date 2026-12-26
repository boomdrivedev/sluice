## MODIFIED Requirements

### Requirement: A submit pushes its head only for another lead

A submit SHALL keep its head in the submitting host's own clone. It
SHALL push the head to the branch's remote, under
`refs/sluice/heads/<oid>`, before the submission is written, only where
the branch's records name another host as its lead, or where the
branch's policy does not accept this host as its lead. A branch with no
signers or no remote SHALL have no head pushed.

#### Scenario: The host that leads submits

- **WHEN** `main` has signers and is on `origin`, host A leads `main`,
  no other host shows a sign of life, and a session on A submits to
  `main`
- **THEN** the submission is written, and origin holds no
  `refs/sluice/heads/` ref of its head

#### Scenario: Another host leads

- **WHEN** `main`'s records name host B as its lead, and a session on
  host A submits to `main`
- **THEN** origin holds `refs/sluice/heads/<oid>` of the head before the
  submission is written

#### Scenario: A host the branch does not accept as its lead

- **WHEN** `bolt/x` has signers and is on `origin`, its policy trusts
  only `box`, host S signs as no one, and a session on S submits to
  `bolt/x` while no host leads it
- **THEN** origin holds `refs/sluice/heads/<oid>` of the head before the
  submission is written

### Requirement: A combination is pushed only before another machine may run it

The lead SHALL keep each combination it forms in its own clone. It SHALL
push one, under `refs/sluice/combinations/<branch>/<id>`, only before a
run of it is open to the claim of another host, one the branch accepts
for the run's system that shows a sign of life within the bound, or is
claimed for a pool. While such a run is open, the lead's round SHALL
push its combination once such a host shows a sign of life.

#### Scenario: One host alone

- **WHEN** `main` has signers and is on `origin`, host A leads `main`
  and has room, no other host shows a sign of life, the policy names no
  pool, and A tests and lands `#4`
- **THEN** origin's `main` moves to the landing, and no ref under
  `refs/sluice/heads/` or `refs/sluice/combinations/` was pushed

#### Scenario: Another live host with room

- **WHEN** A leads `main` with no room, and host B, which `main` accepts
  for the run's system, shows a sign of life with room
- **THEN** A pushes the combination before the run is open to claims,
  and B claims the run and makes its checkout at the combination

#### Scenario: A pool's run

- **WHEN** no live host has room for a run of `main`'s combination, and
  the lead claims it for the forge's pool
- **THEN** the combination is on origin before the pool's job is
  dispatched

#### Scenario: A host that shows a sign of life later

- **WHEN** A opened a run it had no room for while no other host showed
  a sign of life, and host B, which may claim it, then shows one
- **THEN** A's next round of `main` pushes the combination, while the
  run is still open
