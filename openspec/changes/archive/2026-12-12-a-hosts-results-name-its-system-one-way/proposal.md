# Proposal

## Why

On deneb, under sluice 0.126.0, on 2026-12-13, submission #55 on
`bolt/sluice-is-released-by-timbers-publish` failed `#check-static` in
23 seconds. Each task was refused because "its signed result on this
combination is a replay that no pass a signer it trusts signed for its
key proves". timber's #44 on `bolt/timber-is-released-by-its-own-publish`
failed the same way. Both bolts' policies name `[systems]` and give their
`sessions` signer `systems = ["macos-arm64"]`.

The agent's `sluice exec` had run and passed each key. Its signed record
claims no system, and its subjects are spelled `<task>@`. The gate's run
of the combination on the same host replayed the same keys, and its record
claims `macos-arm64`. A replay counts only through a trusted pass for its
key on its system
(`a-replay-counts-only-through-a-trusted-pass-for-its-key@36c75975cce1`),
so a pass on no system never proves a replay on `macos-arm64`. On a branch
whose policy names a system for its hosts, every replay of a key that
only `sluice exec` ran was refused.

The two runs read the host's system in two ways. The gate's run records
the system that the branch's policy names for the host. `sluice exec`
recorded none, because a host's own reading of its results treats a line
with no system as its own. A signed record is read on every host, so no
other host can read it that way.

`a-run-counts-only-through-a-signer-the-gate-trusts@40b9459a228e` already
counted the exec's record. A result signed by `sessions` with no system
is one that `sessions` may claim, because its list of systems is not
empty (`a-claim-counts-only-when-its-signer-may-make-it@e1caead038ec`).
Only the system of the pass and the system of the replay disagreed.

The readings disagreed too. A run's own reading read a signed line with
no system as on the reading host's system, as it reads a line of the
host's own files. The landing read the same line exactly as signed. So
the gate's run read each replay as proven and asked for no follow-up, and
the landing then read the combination as not signed and blamed it, with
nothing run again. On a host that `sluice exec` had already passed, the
next `sluice exec` read the old records the same way. It replayed each
key and recorded nothing, so the work could never land. A pass that one
host signed on no system also stood, in a run's reading, for a replay on
whichever system another host was.

## What Changes

- `sluice exec` records each result it ran with the system that the
  branch's policy at the plan's revision names for the host. This is the
  same reading that the gate's run uses. A host for which the policy
  names no system records no system, as before, and its signed records
  stay under `any`.
- A pass that `sluice exec` signs therefore proves the gate's replay of
  the same key on the same host.
- Every reading of a signed result reads it on the system its signer
  claimed, and on no system where the signer claimed none, whichever host
  reads it. One owner, `ResultLine::system_as_read`, gives that reading,
  and a run's end and the landing both call it, so the two give one
  verdict on a replay. design.md, decision 1, says why a session run
  records its system and why the readers do not read an unnamed system as
  the host's own, citing
  `a-replay-counts-only-through-a-trusted-pass-for-its-key@36c75975cce1`.
  A replay that only a pass on no system backs is unproven where the run
  is on a named system, and its follow-up runs the key with no replay and
  records it on that system. A line of a host's own files that names no
  system is still read as that host's own.

Out of scope:

- The landing's reading of a replay does not change. A pass on no system
  still proves no replay on a named system
  (`a-replay-counts-only-through-a-trusted-pass-for-its-key@36c75975cce1`,
  archived change `2026-10-21-peers`, task 9.2).
- Signed lines that were recorded with no system stay as they are. Nothing
  writes them again, except the run that their unproven replays follow up.
- A pool's sign job claims the system of the run it signs: the system the
  gate opened that run for, or none. It reads no host's system, because
  it signs on a machine other than the runner. For a run that names a
  system, it claims what the gate's own run claims. No later change waits
  on this one.

## Capabilities

### Modified Capabilities

- `check-systems`: a result recorded by `sluice exec` and a result of the
  gate's run name the system the same way.
- `run-signing`: every reading of a signed result reads it on the system
  its signer claimed.

## Impact

- `crates/sluice-core/src/session.rs`: `record_session` writes the
  host's system, read by `home_system` at the plan's revision.
- `crates/sluice-core/src/records.rs`: `ResultLine::system_as_read`, the
  one reading of a result's system.
- `crates/sluice-core/src/verdict.rs` and `crates/sluice-core/src/step.rs`:
  `read` and `unsigned_checks` read each result's system through it, and
  the landing passes the host's system as the run's end does.
- `crates/sluice-conformance/tests/peers.rs`: a pass that a worktree's
  run signs proves the gate's replay of the key on its system, and a
  signed pass on no system proves no replay on a named one.
- `site/src/content/docs/reference/state.md`: how a signed result names
  its system.
