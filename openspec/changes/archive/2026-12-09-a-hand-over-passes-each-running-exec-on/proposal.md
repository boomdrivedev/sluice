# Proposal

## Why

On deneb, a place's `sluice exec` ended with "sluice's host process,
sluice 0.112.4 (pid 3325), ended before the command did" when a newer
sluice took the host over (signal 2026-12-03-boomdrive-ops-1fec15c6/01).
`sluices-runs-end-with-its-host-process@8c04415934c9` says a hand-over
passes the runs on.

A hand-over starts the newer image in place, with the same pid, so the
exec's command went on as its child and its run still counted in the
room. But `sluice host` runs a `sluice exec` as a call of its own on
the client's connection. The new image replaced that call, and the
client's connection closed with the old image. The client said the host
process had ended, and nothing followed the run to its end or recorded
what it finished with.

## What Changes

- **A hand-over passes each `sluice exec` on.** At its next pause, an
  exec that the host process runs stops where it had got: waiting for
  room, or following its run. What it wrote is sent to its client, and
  its run goes on. The host process hands the client's connection to the
  image started afresh, kept open across the start, with a document of
  the exec's request and where it had got. The new image follows the run
  on from there on the same connection: the rest of its output, what it
  records, and its exit. The client reads on and runs nothing again.
- **The hand-over waits for no run.** It waits for each exec to reach
  its next pause, at most `FINISH_FOR`, as it waits for each request it
  took in.
- **A start afresh that fails** follows each exec on in place.
- **An exec followed on is held to the plan it started under.** The new
  image reads the branch's policy at the revision the run started at,
  whatever the branch holds now.

## Capabilities

### New Capabilities

None.

### Modified Capabilities

- `resident-workers`: a hand-over passes a session's exec on to the next
  host process, from where it had got.

## Out of scope

- **`sluice preview`, `sluice equip` and a worktree's `sluice release`.**
  A hand-over still ends their calls, and their clients read their
  connections closed. No change is planned for them yet.
- **An exec that reaches no pause within `FINISH_FOR`,** such as one
  whose place is being made or whose release runs. The image is replaced
  without it, as before.
- **A daemon that takes the host's place.** It is another process, and
  the runs of the host process it replaces end with that process, as
  before.
- **A hand-over from a sluice before this change.** The older image
  hands nothing over, and its execs end as before.

## Impact

- `crates/sluice/src/exec.rs`: `Carried`, where an exec had got, and
  `HandedOver`; the exec's run followed on from `Carried`.
- `crates/sluice/src/host_process/commands.rs`: `Execs`, the execs a
  hand-over waits for and passes on; `take_up`.
- `crates/sluice/src/host_process/mod.rs`: `start_afresh` passes the
  execs on, by `SLUICE_EXECS_FD`; the new image takes them up.
- `crates/sluice/src/lib.rs`: `Pause::handing_over`.
- `crates/sluice-core/src/session.rs`: `session_plan_at`; the session's
  work and its finished run read and written as JSON.
- `crates/sluice-seams/src/lib.rs`: `Place` and `Session` read and
  written as JSON.
- Tests: `a_hand_over_passes_a_running_exec_on` in
  `crates/sluice/tests/end_to_end/resident.rs`, and units in
  `commands.rs` and `mod.rs`.
