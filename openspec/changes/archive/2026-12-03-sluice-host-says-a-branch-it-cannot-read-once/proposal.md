## Why

On deneb on 2026-12-03, `sluice host` logged 2,073 lines naming
WilldanGroup/switchboard-kit's `main`, `reading main's branch.json:
unknown variant `testing``, and as many for its bolts. Hosts of sluice
0.93.2 wrote those branches' state, whose runs this release does not
read. Each pass passed the branch by and said so once, `main could not
be read, passed by: …`, as `sluice run` did before the host process
took its passes. Then the host process's task logged every branch the
pass passed by again, at every pass: about ten lines a minute for each
branch while the refusal stood.

That breaks `a-branch-that-cannot-be-read-is-refused-alone@c8d236d40181`:
a run of every branch's rounds passes the refused branch by and says so
once while the refusal stands. The site says the same of the host
process's log (`reference/commands.md`). The spec says it of `sluice
run` alone, and no test reads what the host process's log takes of a
pass, or uses a branch whose state is there but does not read.

## What Changes

- The host process's log takes of a pass the lines the pass said, and
  nothing more. A branch the pass passed by is in the log once while
  its words stand, as the pass said it. The report's `failed` still
  names each branch of each pass for the followers: a bounded `sluice
  run` ends on it, and a wait says it.
- A regression test passes a repository twenty times, its `main`'s
  state holding a run in a state that sluice 0.93.2 wrote. Each pass
  passes `main` by, the log says so once, no pass writes to `main`, and
  a submission on a bolt lands.

Out of scope:

- Reading the state an older release wrote. This change makes a branch
  that this release cannot read cost nothing beyond itself, whatever
  wrote it.
- sluice's client paths, `crates/sluice/src/main.rs` and `asks.rs`,
  which the change `sluices-clients-reach-sluice-host-alone` rewrote.
  This change touches neither.

## Capabilities

### Modified Capabilities

- `branch-refusal`: `sluice host` passes a branch it cannot read by,
  says so once in its log while the words stand, and writes nothing to
  it.

## Impact

- `crates/sluice/src/host_process/pass.rs`: `Report::logged`, what the
  host process's log takes of a pass.
- `crates/sluice/src/host_process/tasks.rs`: the task logs
  `Report::logged` and no line for each branch passed by.
- `crates/sluice-fakes`: `World::put_file`, a state file as a host of
  another release wrote it.
- `crates/sluice/tests/reader_tick.rs`: the regression test.
