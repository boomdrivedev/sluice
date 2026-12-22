# Proposal

## Why

On 2026-12-22 a file of Boom's cleanup was not formatted. The format
check failed and rewrote the file, and a check after it read the
rewritten file. That check's key then named a file that the combination
does not have, so sluice held the branch. Nobody was told of the format
failure for 40 minutes. sluice takes the submissions a hold keeps out of
the order in which it looks for one to blame, so the failure beside the
hold was never reported. sluice also tells no session of a hold: only
`sluice status <branch>` shows it.

The decision
`a-key-the-tree-does-not-bear-out-holds-the-branch@96f536086318` settles
both. sluice reports first each check that failed on files that the
combination has. It tells each session whose submission waits, and the
branch's operator, of a hold.

## What Changes

- A run that holds a failed check beside a check whose key names a file
  the combination does not have reports the failure. The submission it
  blames is told as for any failure, and the branch does not hold.
- The branch holds only where no check of the run failed so. A run that
  its time limit ended is a failure, as it is today.
- The session of each submission that a hold keeps waiting is told once
  of that hold: the check, the file, that nobody is blamed, and what
  ends it. A submission queued after a held one waits on the hold too,
  and is told.
- A session that could not be prompted finds the notice in `sluice
  inbox` while the hold stands.
- `sluice host` says the hold once on its log, for the branch's
  operator. `sluice status <branch>` shows it, as today.
- A submission from a pull request has no session. Its `sluice` check on
  the request says that it waits on the hold.
- The site says each of these.

## Capabilities

### New Capabilities

None.

### Modified Capabilities

- `key-hold`: a failure of the same run is reported before a hold, and
  each waiting submission's session and the operator are told of a hold.

## Out of scope

- What flume does with a hold: showing it on each place whose work
  waits, and telling whoever launched a place whose session has ended.
  The decision gives both to flume, and they wait on flume's own change.
- The format checks that rewrite a tracked file.
  `a-check-leaves-each-tracked-file-as-it-found-it@70d70824d076` has each
  repository change its own check.
- A notice that a hold ended. Each submission goes back to its tests, and
  its outcome is told as any is.
- A hold for a run on a pool, whose keys are read as they are today.

## Impact

- `crates/sluice-core`: `step.rs`, `records.rs`, `notice.rs`, `owed.rs`.
- `crates/sluice-seams`: `Decided` gains one kind of notice.
- `crates/sluice`: the pull request driver's words for it.
- Tests in `crates/sluice-conformance/tests/key_hold.rs`,
  `crates/sluice-core` and `crates/sluice`.
- `site/src/content/docs/reference/commands.md` and `state.md`.
- flume reads `sluice inbox` and knows no notice of a waiting submission.
  Until its own change it passes the notice over, names it in its status,
  and leaves it unconfirmed. It takes every other outcome as before.
- No key of the policy or of the host's settings changes.
