# Design

## Context

See proposal.md for why. The change keeps
`a-host-claims-no-run-while-a-place-it-left-stands@f8be9df479a4`,
`a-failed-release-holds-its-place-and-never-its-branch@93765c6b99be`,
`a-place-whose-working-copy-is-gone-is-released-once-and-freed@8f15fe78307a`
and `a-candidates-place-is-released-at-its-verdict-and-a-sessions-place-never@7136e3b52ce6`
as they stand, and proposes one claim to Boom,
`a-long-release-keeps-no-ask-waiting-past-one-round@9ee46bab6762`.

Where it stands on main:

- `Sluice::drop_withdrawn` (`crates/sluice-core/src/step.rs`) lists the
  place of every run of this host's of an obsolete combination. The
  landing's and the chain's drops list `Sluice::unclosed(c)`, the places
  of runs not yet closed.
- `Sluice::release_made` (`crates/sluice-core/src/release.rs`) releases
  one place and writes its outcome, so `perform_releases` and
  `release_left` write the records once for each place, and
  `perform_closes` twice, once for the release and once to close the run.
  On a branch whose records are on its remote, each write is a push of
  the whole state (`remote_refs.rs`, `State::write`).
- A round holds the branch's lock from its start to its end
  (`step_locked`), and runs on the repository's worker. A read after a
  change waits, up to `read_for()`, 33 s, for a reading begun after the
  change (`Tasks::kept`); a change waits for the branch's lock.

## Decisions

1. **Only open runs' places.** `drop_withdrawn` lists `unclosed(c)`, as the
   other drops do. A closed run's place was released as the run closed
   (`perform_closes` closes a run only once its place is freed), so it is
   never listed again.
2. **Tried together, written once.** `try_releases` runs each place's
   release through the checkout seam and writes nothing; `write_releases`
   writes what became of all of them in one `update`, with what the
   caller writes beside them, such as the runs it closes. `release_made`
   and `release_held` go through the same two, so every release of a
   candidate's place has one path. A process stopped part way through a
   release writes what it released before that place, and nothing of
   that place, as before.
3. **A bound on time, not on count.** A round tries releases for
   `RELEASING_FOR`, ten seconds, from its first, read on the core's clock,
   and always tries the first. What starves a repository's other asks is
   how long the round holds its lock and its worker; a release takes from
   milliseconds to a release command's minutes, so a count would bound
   nothing. Ten seconds sits well within the 30 s a command waits and the
   33 s a read waits, leaving room for the round's own fetch and pushes.
   The places not tried stay in the records' `release`, or among this
   host's places, for the next round, which the scheduler takes at its
   tick while the branch has places to release.
4. **No start and no claim while places it left stand.** A round whose
   recovery left places ends there; one whose own releases left places
   starts nothing, its claims waiting for the round that has tried each;
   an instance that does not keep the branch claims nothing. A held
   place bars nothing, as before. A round whose closes left places lands
   nothing that round, so no run's record goes with its candidate before
   it closes.

Rejected: releasing candidates' places apart from the rounds, as
`pass::release` releases gone sessions' places and unusable previews. A
round must release an obsolete run's place before it starts another run
in its room, and the release apart runs beside the rounds, so the rounds
would have to wait on it, which is the same bound with a second path.

## The claim proposed

`a-long-release-keeps-no-ask-waiting-past-one-round@9ee46bab6762`, an
invariant proposed to Boom with this change, since no claim held it: a
round releases places for 10 seconds at most and writes what became of
them in one write, so a long release keeps no read or change of its
repository waiting past one round.

## What the log holds

The bolt's `log.jsonl`, read through `gh` at
`4aa51f3e832294dc7a16966ca5ef707aa8a9db44` (03:44:04Z), held 41,869
lines, 10,758,047 bytes:

| Event | Lines |
|---|---|
| `ran` | 35,408 |
| `released` | 907 |
| `opened`, `claimed`, `testing`, `running` | 605 each |
| `ended`, `detail`, `result`, `closed`, `unsigned` | 601 to 603 each |
| `replayed` | 111 |
| all others | 13 |

85% of it is `ran`, about 58 lines a run, one for each task of the gate,
over 605 runs of one combination. The log grew from the run loop, not
from a branch's ordinary life: a bolt's other combinations ran a handful
of times. 303 places were `released` twice, once as their run closed and
once again after the withdrawal.

So the log should not be compacted:

- `a-log-line-never-changes-once-written@9b13cba4381b` holds that no
  write changes or removes a line, and a reader reads the whole log in
  order. Compaction would break it, and a change to it is a person's.
- What made each push cost 4 s is that a write of a remote branch's
  records rewrites the whole log as a new blob and pushes the state's
  commit. `a-branchs-records-are-events-in-sluices-store@bd11b38b9043`,
  accepted, replaces that with events in sluice's store, where a write
  appends and pushes no whole state.
- What would keep a branch's log near its ordinary size is the bound the
  run loop lacks, which is out of scope here.
