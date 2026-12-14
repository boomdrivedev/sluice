## Why

A landing reads its verdict again from the signed run records
(`a-landing-reads-its-verdict-again-from-the-signed-runs@cdb88f15118b`),
and a replay counts only through a trusted pass for its key on its
system (`a-replay-counts-only-through-a-trusted-pass-for-its-key@36c75975cce1`).
The round and the landing read a result's system differently:

- The round's verdict reads a result that names no system as on the
  host's own system (`verdict::read`, its `unnamed`). `sluice exec`
  records its runs with no system, and so did every run of a branch
  before its policy named systems.
- The landing's reading compares the systems as written. A replay on
  `macos-arm64` is not proven by a pass that names no system.

`bolt/sluice-is-released-by-timbers-publish` is the first branch whose
policy gives its signer a system: `sessions` claims `macos-arm64`. Its
rounds now record `macos-arm64`, and the passes behind their replays
name none. Submissions #68 and #69 passed their rounds, every check a
replay that a pass of `sessions` proves by the round's reading. The
landing then read each check unsigned, "a replay that no pass a signer
it trusts signed for its key proves", and failed the combination, which
is never run again. Every submission to the bolt whose replays were run
before the policy named systems fails so, and so will `main` once the
bolt lands.

## What Changes

- **A landing reads a result's system as the round does.** The landing's
  reading of the signed results reads a result that names no system as
  on the lead's own system, as the round's verdict reads it. A pass the
  round counted for a replay counts for the landing too.
- One function, `verdict::system_of`, holds the reading. The round's
  verdict and the landing's reading both call it.

## Capabilities

### New Capabilities

None.

### Modified Capabilities

- `run-signing`: a landing reads a result's system as the round's
  verdict reads it.

## Out of scope

- `sluice exec` naming its system in the runs it records, which the
  capability `check-systems` asks of every recorded result. The runs
  recorded before a policy named systems name none, whatever sluice
  records from now on, so the landing reads them as the round does.
- The bolt's landings of #68 and #69. They need the lead on deneb to run
  a sluice with this change.

## Impact

- `crates/sluice-core/src/verdict.rs`: `system_of`, called by `read`.
- `crates/sluice-core/src/step.rs`: `choose_landing` passes the host's
  own system to `unsigned_checks`, which reads each result's system
  through `system_of`.
