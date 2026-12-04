# Design

## Context

`pass::pass` passes a branch by when its read or its round fails, and
`tell_passed` says it in the pass's lines once while the same words
stand (branch-refusal, "sluice run says a branch passed by once while
it stands"). The pass's `Report` carries those lines and, apart from
them, `failed`: each branch passed by in this pass with its words, for
a follower's bound and a wait.

`Task::pass` in `host_process/tasks.rs` wrote each line to the host
process's log, then wrote each entry of `failed` too, as
`<repository>: <branch>: <words>`. A branch that cannot be read counts
as in play, so its repository passes at every tick, and the second
loop logged it at every tick.

On deneb, the state of switchboard-kit's `main` and bolts was written
by hosts of sluice 0.93.2, whose runs are `starting`, `testing`,
`passed` and `failed`. This release reads `open`, `claimed`, `running`,
`ended` and `closed`. The seam read answers the files; `Line::load`
fails on `branch.json`. Every path that writes a branch's state reads
it through `Line::load` first, so no write reaches it.

## Goals / Non-Goals

**Goals:**

- The host process's log says a branch passed by once while its words
  stand (`a-branch-that-cannot-be-read-is-refused-alone@c8d236d40181`).
- A test of a branch whose state is there and does not read, at the
  host process's pass, proving that it is refused alone, said once,
  never written, and holds up no other branch.

**Non-Goals:**

- Reading state that an older release wrote.
- Changing when a pass says a branch again. The words changing still
  say it again, as the spec and the site say. The words of a parse
  failure name its line and column, which move when another host writes
  the state; each such write is said once.

## Decisions

### D1. The log takes the pass's lines alone

`Report::logged(repository)` is each of the pass's lines with its
repository, and `Task::pass` logs exactly that. `failed` stays in the
report for the followers and goes to no log line.

Alternative: keep the second loop and skip a branch whose words were
logged before. Rejected: the pass already decides when a branch is
said, in `Kept::passed`, and a second record of what was said in the
task would be a second owner of that decision.

### D2. The test sits at the pass, over the fakes

The regression test runs `pass::pass` twenty times in
`crates/sluice/tests/reader_tick.rs`, beside the other tests of what a
pass reads, and reads `Report::logged` as the host process's log takes
it. `World::put_file` puts `branch.json` as a host of 0.93.2 wrote it,
moving the version as that host's write would. The existing
conformance tests refuse the seam read itself (`fail_state_reads`); this
one has the read answer and the state not parse, which is what deneb
met.
