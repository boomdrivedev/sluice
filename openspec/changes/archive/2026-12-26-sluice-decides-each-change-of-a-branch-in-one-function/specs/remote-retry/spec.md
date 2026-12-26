## ADDED Requirements

### Requirement: A push with no answer is settled by reading its ref

A push whose answer git did not read, the connection cut or a server
error after the push was sent, SHALL NOT be pushed again. sluice SHALL
read the ref it pushed: when the remote holds what the push set, or no
ref for a removal, the push is done; otherwise it fails, saying the push
went unanswered and what the remote holds (122; ADR 0017).

#### Scenario: A landing whose answer was lost, made

- **WHEN** a landing's push meets `RPC failed; HTTP 502` after the push
  was sent, and the remote's branch then holds the landing
- **THEN** one push was made, and the submission reads landed

#### Scenario: A landing whose answer was lost, not made

- **WHEN** a landing's push meets `RPC failed; HTTP 502` after the push
  was sent, and the remote's branch still holds the revision the landing
  expected
- **THEN** one push was made, the round fails saying the push went
  unanswered and where the branch is, and the next round settles the
  landing (122)

#### Scenario: A head pushed with its answer lost

- **WHEN** a submission's head is pushed under `refs/sluice/heads/`, the
  connection is cut after the push was sent, and the remote's ref holds
  the pushed commit
- **THEN** one push was made, and the head stands

## MODIFIED Requirements

### Requirement: A push is tried again only with the first's lease

A push SHALL be tried again only when the remote never judged it, with
the refspec and the lease of the first try: a landing, a branch made or
removed, a session's branch or head pushed for a submit, and the ref
that names the lead alike (45, 46, 104, 105, C.5, C.6).

#### Scenario: The branch moved between the tries

- **WHEN** a landing's first push is refused on its token, and the
  branch moves on the remote before the next try
- **THEN** the next try is refused as the branch having moved, the
  submission is not landed, and the next round forms the chain again on
  the revision found

#### Scenario: A server error before the push was sent

- **WHEN** a landing's push meets `The requested URL returned error:
  503` while git asks the remote for its refs, and the next try is
  accepted
- **THEN** the submission reads landed

### Requirement: A sluice under sluice's own fetch fetches nothing

A fetch SHALL name the repository's fetch lock it holds to its git. A
sluice run under a fetch of sluice's own of the repository, as the
protection's hook its git runs is, SHALL take no fetch lock and fetch
nothing while that lock is held, reading the refs as that fetch leaves
them, so no sluice process waits on a lock its own ancestor holds
(record 0110; rule core.29).

#### Scenario: A hook under sluice's own fetch

- **WHEN** a round's fetch of `bolt/x` holds the repository's fetch
  lock, and its git's transaction runs the protection's hook, which
  refuses a move of `bolt/y`, which is on the same remote
- **THEN** the hook takes no fetch lock, fetches nothing and ends, and
  so does the round

## REMOVED Requirements

### Requirement: A push whose answer was not read is settled by reading its ref

**Reason**: "A push with no answer is settled by reading its ref" states
it for a branch's records as they are, without the scenarios that they
made untrue.

**Migration**: Read "A push with no answer is settled by reading its
ref" in this spec.
