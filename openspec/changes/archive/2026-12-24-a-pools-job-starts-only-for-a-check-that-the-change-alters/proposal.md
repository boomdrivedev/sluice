# Proposal

## Why

A combination's run goes to a pool with every check its gate requires on
that system. Nobody has read which of them the combination can change:
that reading is made inside the job. weir's #174 changed two workflow
files, and no Linux archive reads them. sluice started one GitHub job for
each of two systems, which found nothing to run and signed nothing. A
second pair then built both archives whole, and #174 landed. boom's #107
did the same. Each such submission costs two needless jobs, and a build
of an unchanged archive for each system. It breaks
`a-run-runs-the-checks-its-candidate-affects@e25bf2350d01`.

## How a host's check that the change cannot alter passes today

It depends on how the gate names the check. The unit's brief says that it
costs nothing on a host, and that holds for a tag alone.

- **A tag** passes with nothing run for it. The run's end reads the tag
  passed. The landing then reads it through the tasks that the run named,
  or, where it named none, asks the affected reading itself
  (`Sluice::reads_nothing`): the tag passes where no required check reads
  the change.
- **A check by name** passes only because a second run is started for it.
  The first run leaves it out, so it ends with no outcome, and a
  follow-up holds it alone and runs it, affected or not. On a host the
  tool's cache often answers that second run. A probe of this branch's
  code, with `a:test` and `b:test` required by name and a change to `a/`
  alone, showed two runs, the second for `b:test`.

On a pool both end in the second way, since a tag with nothing signed for
it has no outcome either. So the pool takes the way of a host's tag: the
leading host's own affected reading, which the landing makes again.

## What Changes

- **The leading host reads what a combination affects before a pool's job
  starts.** It starts no job for a run whose every check the combination
  cannot change. It writes that run ended, each check passed with nothing
  run, and says why.
- **A job holds only the checks the combination can change.** Where a run
  holds both kinds, the others go in a run of their own, ended with no
  job.
- **Where nothing can be ruled out, everything runs.** No check is left
  out where the reading fails, where no verdict covers the branch's
  revision, or where no task of the tree gives the check. After a reading
  that failed, the job narrows nothing itself.
- **The landing makes the reading again, for each check.** A check with
  no signed result passes only where the landing host's own reading says
  that the combination cannot change it. What the records say of it
  counts for nothing.
- **A run job's report never says so.** The combination's code ran beside
  it. A check that a job signed nothing for has no outcome, as today.
- The site's pages on pools and on the state say each of these.

## Capabilities

### New Capabilities

None.

### Modified Capabilities

- `run-claims`: the lead reads what a combination affects before it
  claims a run for a pool that starts jobs.
- `run-signing`: a landing passes a check with no signed result where its
  own reading says that the combination cannot change it, by name and by
  tag.
- `run-life`: a follow-up run bound for a pool may need no job.
- `actions-pool`: a run job's report never says that a check is
  unaffected.

## Out of scope

- **The second run that a host starts for an unaffected check by name.**
  It breaks the same claim, on a host's own room and not on a pool's job.
  It waits on a change of its own, which is not yet planned.
- **A refusal of a tree whose gate names a check that no task gives**
  (`a-gate-never-passes-on-a-check-that-nothing-gives@a785fedf622d`).
  This change only keeps such a check from being read as unaffected.
- **A check asked for by name at a landed revision** (`sluice check`). It
  runs because someone asked, whatever the revision changed.

## Impact

- `crates/sluice-core/src/step.rs`: `launch_on_pools`, `start_run`,
  `reads_nothing`, `choose_landing` and `unsigned_checks`.
- `crates/sluice-core/src/records.rs`: the words of `every_check`; no
  field is added.
- Tests in `crates/sluice-conformance/tests/` and in `step.rs`.
- `site/src/content/docs/guides/pools.md` and
  `site/src/content/docs/reference/state.md`.
