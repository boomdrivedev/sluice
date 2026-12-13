## Context

Two code paths read a result's system when sluice decides whether a replay
counts.

- **A run's end.** `verdict::read` in `crates/sluice-core/src/verdict.rs`
  reads the run's report. It read a line with no system as the reading
  host's own system, `r.system.as_deref().or(unnamed)`, both to place the
  line on a system and to check its signer's claim.
- **The landing.** `unsigned_checks` in `crates/sluice-core/src/step.rs`
  reads the combination again from the signed results
  (`a-landing-reads-its-verdict-again-from-the-signed-runs`). It compared
  `p.system` exactly.

`record_session` in `crates/sluice-core/src/session.rs` wrote each pass
of `sluice exec` with no system. On a branch whose policy names a system
for its hosts, #55's run ended with its replays proven by those passes. So
no follow-up ran them again with no replay, and the landing then refused
them.

## Goals / Non-Goals

**Goals:**

- One reading of a result's system, with one owner that the run's end and
  the landing both call, so the two never disagree on a replay
  (`a-replay-counts-only-through-a-trusted-pass-for-its-key@36c75975cce1`).
- A pass that `sluice exec` signs proves the gate's replay of the same key
  on the same host.

**Non-Goals:**

- A loosened landing. A pass on no system proves no replay on a named
  system (archived change `2026-10-21-peers`, task 9.2).
- A rewrite of signed records that name no system. A signer's records are
  only ever added to.

## Decisions

### 1. A session run records its system, and a signed result is read as signed

`sluice exec` records the system that `home_system` reads at the plan's
revision. This is the same reading that the gate's run records. Every
reading of a signed result places it on the system its signer claimed, and
on no system where the signer claimed none.

`a-replay-counts-only-through-a-trusted-pass-for-its-key@36c75975cce1`
lets a replay count only through a pass for its key *on its system*. The
system that a signed pass ran on is known only from its signer's claim.
The system is a claim in the signed record, and it counts only when its
signer may make it
(`a-claim-counts-only-when-its-signer-may-make-it@e1caead038ec`). A signed
record is read on every host, and the landing may be on a host other than
the one that signed. So "the host's own" system is the reader's system,
not the signer's. Only the signer's claim says which system a signed pass
is on, so the run that wrote the pass has to record it.

**Alternative: both read an unnamed system as the host's own.** The
landing would read a signed pass that names no system as on the landing
host's system, as the run's end did. This was rejected for three reasons:

- A pass that one host signed with no system would stand for a replay on
  whatever system the reading host is. A pass on `linux-x64` would prove a
  replay on `macos-arm64`
  (`a-pass-on-one-system-never-stands-for-another@d3e870c68add`).
- The signer's claim check would run on a system that nobody claimed.
- It loosens `proven` in the landing, which this fix leaves as task 9.2
  of `2026-10-21-peers` made it.

A line of a host's own files that names no system is still read as that
host's own system. Only the host that wrote such a line reads it, and
every line written before systems names none.

### 2. `ResultLine::system_as_read` is the one owner

`ResultLine::system_as_read(host)` in `crates/sluice-core/src/records.rs`
returns the system that a result is read on. It returns the claimed
system for a signed line, and the system named by the line, or else
`host`, for a line of the host's own files. `verdict::read` calls it with
the host's system to place a line and to check its signer's claim.
`unsigned_checks` calls it with the same host system, read by
`home_system` at the branch's revision, to filter the combination's
results, to prove a replay or a flaky fail, and to check a signer's claim.
Neither reader compares a result's system any other way.

### 3. Existing records heal through the follow-up

Passes that an older `sluice exec` signed with no system stay on their
signer's ref. With decision 1, a run's end on a named system reads a
replay that only such a pass backs as unproven. Its follow-up then runs
the key with no replay and records it on the host's system. A
`sluice exec` that replays such a key runs it again in the same way. So
the bolts that #55 and timber's #44 stopped on land on their next try,
with nothing rewritten.

## Risks / Trade-offs

- A key whose only signed pass names no system runs once more on each
  named system before its replays count there. This is the cost of
  decision 1, and it is paid once for each key.
- A pool's run that names no system is still claimed by its sign job on no
  system, as it was. Its passes prove only replays that also name no
  system. No later change waits on this.
