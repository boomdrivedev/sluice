# Proposal

## Why

When a computer is full, a landing on `main` waits behind takes: the
submissions that sluice makes itself to carry a base's landing into each
branch that follows the base, and that nobody waits for. In a week of
1,835 runs of eight repositories on one host, 12 of the 77 runs on one
repository's `main` waited over a minute for room behind takes into older
branches. A branch is also refused at its base for a take that has not
started, so its person waits for a run that is itself last in line. The
rules that settle both were accepted on 2026-12-29:

- `a-freed-part-goes-to-the-repository-with-the-fewest-runs-under-test@8aa62d48b80f`
- `a-candidates-run-starts-first-and-takes-turns-with-sessions-runs@42f2dbfed30a`
- `a-branchs-submission-to-its-base-and-a-take-into-it-never-run-at-once@f166d61f3617`

## What Changes

What sluice does already, and this change keeps: a freed part goes to the
repository with the fewest runs under test, and among equals to the
longest wait; a combination and a session take turns; worktrees take
turns in the sessions' line; no run is stopped for room; a take waits
while its branch's own submission is in the base's queue.

What is new:

- A run that holds only takes that sluice made, on a branch where nobody
  waits, goes last on the whole host: after each combination and each
  session's or preview's run that waits.
- A submission that waits on the branch gives such a run its ordinary
  turn, also against the sessions.
- A take that has waited for over an hour gets each second part that
  frees. The hour counts from the first landing that the branch lacks, so
  a newer landing never starts it again.
- sluice starts no job of a pool for such a take while a live host can
  run it.
- sluice refuses a branch's own submission to its base only while a take
  is under test. While the take only waits for room, the submission is
  taken, and the take waits behind it.
- `sluice status` names each combination that waits for room, in the
  order in which they start, and why it waits. Today it gives only their
  count.
- A test replays a recorded day of six repositories, 221 runs, through
  today's order and the new one, and prints the waiting times of each.

## Out of scope

- The herdr sidebar's and the session board's own view of who waits: they
  show the counts that they show now. A later change to those plugins can
  read the new list from the overview.
- The order of the submissions within one branch, which stays as it is.
- flume, which relays sluice's refusal and keeps no check of its own.

## Capabilities

### New Capabilities

None.

### Modified Capabilities

- `run-bound`: takes that nobody waits for go last, get each second part
  after an hour, and take no turn from a session.
- `following-branches`: the refusal of a branch's own submission stands
  only while a take is under test, and a take's run goes by the room's
  order.
- `branch-decisions`: the same refusal, as the branch's queue decides it.
- `pool-choice`: no pool's job starts for a take that goes last while a
  live host can run it.
- `host-process`: the status lists the combinations that wait, with why.

## Impact

- `crates/sluice/src/host_process/room.rs`: the order.
- `crates/sluice-seams`, `crates/sluice-core` (`takes.rs`, `step.rs`,
  `ops.rs`) and `crates/sluice-fakes`: which run goes last, since when,
  and which take refuses a submission.
- `crates/sluice/src/overview.rs`, `host_process/protocol.rs` and
  `lib.rs`: `sluice status` and `room.combinations` in the JSON
  documents. The field is added, and none changes.
- The site's command reference and guides, and the `using-sluice` skill.
- No event, no record and no setting changes.
