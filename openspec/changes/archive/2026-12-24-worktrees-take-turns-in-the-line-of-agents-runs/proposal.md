# Proposal

## Why

On 2026-12-23 at 06:47Z, 17 runs of 11 worktrees waited for room on one
host. One worktree had six of them. The host starts the run that has
waited longest first, so that worktree took six turns while others waited
for one.

The invariant
`a-candidates-run-starts-first-and-takes-turns-with-sessions-runs@4a62f61f7359`
now says that sessions' runs wait in one line, where worktrees take turns.
Its text on the line is that of version `189f67a968b4`, which this work
was planned from.

## What Changes

- After a run of a worktree starts, the other waiting runs of that
  worktree go to the end of the host's line, in their own order. With six
  runs of one worktree and one each of two others waiting, the two others
  start within the next three.
- A run asked for in any folder of a worktree counts as that worktree's.
  Each preview counts as a worktree of its own.
- A run whose start the host refuses keeps its place in the line. Today it
  joins the end.
- `sluice status` lists the runs that wait in the line, in its order, and
  its `--json` and `sluice overview --json` give the same list.
- The site and the skill that teaches `sluice exec` say who starts next.

A merge's check still starts first and takes turns with agents' runs as
it does today. The host's room, the runs it holds at a time, the reserve
and what each run costs stay as they are.

## Capabilities

### New Capabilities

None.

### Modified Capabilities

- `run-bound`: worktrees take turns in the line of sessions' and previews'
  runs; which worktree a run counts for; a refused start keeps its place.
- `host-process`: `sluice status` and the two JSON documents give the line
  in its order.

## Out of scope

- How long a combination's run keeps its place, and the order among the
  branches of one repository. The fix
  `a-repository-keeps-its-place-in-the-line-while-its-pass-runs` of `main`
  changes both, in the same file and the same spec.
- The list in the text of `sluice overview`, on the board and in herdr.
  They keep the count of the runs that wait. No change is planned for it.

## Impact

- `crates/sluice/src/host_process/room.rs`, `commands.rs`, `protocol.rs`
  and `mod.rs`, and `exec.rs`, `preview.rs`, `overview.rs` and `lib.rs`.
- The tests' own host in `crates/sluice/tests/support`.
- `room` gains one key, `in_line`, in `sluice status --json` and
  `sluice/overview@1`. No key changes or goes.
