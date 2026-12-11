# Proposal

## Why

On 2026-12-11 at 03:22:59Z the operator withdrew atlas-kit's
submission 50 on its bolt
`bolt/atlas-gateway-takes-switchboards-modules-by-switchboards-own-command`,
on chuck-herdr-alpha (sluice 0.122.0). The host then released 605
checkouts one at a time, about 4.2 s each. After each, it pushed the
bolt's records, `refs/sluice/state/<bolt>`, to GitHub, with a
`log.jsonl` of 41,799 lines and 10.7 MB. Meanwhile the host answered
nothing else of atlas-kit: reads timed out at about 33 s, and submits
were lost. At 03:39:12Z it had released 235 of the 605.

The records on GitHub show why. The withdrawn submission's one
combination had been run 605 times: from 13:47 on 2026-12-10, each run
passed, was read `unsigned`, and was run again. Each run had closed, and
its checkout had been released as it closed. A withdrawal drops a
combination that holds a withdrawn submission
(`obsolete-combinations`), and it listed the checkout of every run of
it, closed ones too. So the round released 604 checkouts that were gone
already, and one that was not. Each release was its own write of the
records, and so its own push of the whole state. The round held the
branch's lock and the repository's worker throughout, so every read
waited its whole bound for a round that never ended, and every change
waited for the lock.

## What Changes

- A dropped obsolete combination lists only the checkouts of its runs not
  yet closed, as a landing and the chain's drop already do. A closed
  run's checkout was released as the run closed, and is never released
  again.
- The checkouts a round releases together are released first, and what
  became of all of them is written in one write of the branch's records:
  one push, where the records are on the remote, not one for each
  checkout. Closing the runs whose checkouts were freed is in that same
  write.
- A round tries releases for ten seconds at most, from its first, and
  always tries one. The checkouts it did not try stay listed for its next
  round. A round that left checkouts so starts and claims no run, as a
  host claims no run while a checkout it left stands
  (`a-host-claims-no-run-while-a-place-it-left-stands`); the rounds after
  it release the rest, then start. So a long release never keeps a
  repository's reads and changes waiting for more than one round.

## Capabilities

### New Capabilities

None.

### Modified Capabilities

- `place-release`: a round's releases are one write, and a round
  releases for a bounded time.
- `obsolete-combinations`: only the checkouts of an obsolete
  combination's runs not yet closed are released.

## Out of scope

- The run loop that made 605 runs. A combination whose pass is read
  `unsigned` is tested again with no bound
  (`a-landing-reads-its-verdict-again-from-the-signed-runs`), and the bound
  on runs in a row with no outcome
  (`a-candidate-with-no-outcome-in-runs-in-a-row-reads-not-passed`) does
  not count such runs. It waits on a change of its own, not yet proposed.
- Compacting a branch's log. A line of the log never changes once
  written, and a reader reads the whole log in order
  (`a-log-line-never-changes-once-written`), so no write drops lines from
  it. The cost of each write carrying the whole log goes with the move of
  a branch's records into sluice's store
  (`a-branchs-records-are-events-in-sluices-store`), where a write appends
  events and pushes no whole state. The design says what the log holds.
- Releasing candidates' checkouts apart from the rounds, as the host
  releases gone sessions' places and unusable previews. A round releases
  an obsolete run's checkout before it starts another run, and this change
  keeps that order.
- Nothing changes on atlas-kit's host or repository. The release under
  way there ends as it is; the bolt's records keep their lines.

## Impact

- `crates/sluice-core/src/release.rs`: releases tried together and
  written in one write (`try_releases`, `write_releases`), the bound
  `RELEASING_FOR`; `release_made` and `release_held` go through the same
  path.
- `crates/sluice-core/src/step.rs`: `drop_withdrawn` lists only open
  runs' checkouts; `perform_closes`, `perform_releases` and the instance
  that does not keep the branch release together and for the bound; a
  round that left checkouts starts and claims nothing.
- `crates/sluice-fakes/src/lib.rs`: `release_takes`, a release that
  takes time on the world's clock.
- Tests in `crates/sluice-core/src/step.rs` and
  `crates/sluice/src/host_process/tasks.rs`.
