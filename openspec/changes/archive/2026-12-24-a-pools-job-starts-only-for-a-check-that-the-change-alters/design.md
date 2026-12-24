# Design

## Context

See proposal.md for the motivation, and for how a host's unaffected check
passes today. All the code named here is in
`crates/sluice-core/src/step.rs`.

- `open_runs` opens a combination's runs with every check, and
  `launch_on_pools` claims an open run for a pool. The job starts through
  `start_claimed` and `start_run`. `start_run` gives the runner the
  branch's revision (`since`), and the runner narrows by it.
- `end_read` ends a pool's run from what its job signed. A given check
  with nothing signed has no outcome, and `follow_up` opens a run that
  holds it. A follow-up with checks of its own gives no `since`, so it
  runs them all.
- `choose_landing` reads each pass again in `unsigned_checks`.
  `reads_nothing`, its one use of the affected reading, answers for the
  whole gate, and only for a tag whose runs named no task.
- The check seam gives both queries this needs, and neither runs a check:
  `Tests::reads`, the tasks that a change affects, and `Tests::tasks_of`,
  the tasks that a check holds in a tree.
- Every candidate of the chain is formed on the branch's revision. When
  work ahead of it lands, `on` moves to the new revision, so the same
  reading then covers less.

## Goals / Non-Goals

**Goals:**

- One function reads which required checks a combination cannot change,
  and both the start of a job and the landing call it.
- A wrong or missing answer can only start a job or hold a landing. It
  can never land work.

**Non-Goals:**

- No new field in the records, no new event and no new key of the policy.
- No kept answer between the start and the landing. The landing asks
  again, since another host may lead by then.

## Decisions

### 1. One reading, by check, on the leading host

`Sluice::unaffected(line, candidate, base, rules, tests)` replaces
`reads_nothing`. It gives `Result<Unaffected>`, which holds the required
checks that the combination cannot change, and whether the reading named
no required check at all.

1. It rules out nothing, and asks nothing, unless a verdict covers the
   branch's revision (`line.doc.verified`), the candidate's `on` is that
   revision, and the policy names its tests.
2. It asks `Tests::reads` once, for the pair from `base` to the
   combination, over the whole `require`. `Reads::Every` rules out
   nothing.
3. It asks `Tests::tasks_of` at the combination with `run_alone` set. A
   check is unaffected where it holds at least one task, those kept out
   of CI among them, and the reading names none of them.

Step 3 is what keeps a deleted check from passing: the moon runner's
reading does not name a task that the tree lacks, so its absence from the
answer alone proves nothing.

*Alternative: ask `Tests::reads` once for each check.* Each ask makes a
worktree and equips moon, so the cost grows with the gate.

### 2. The reading is made as the pool is chosen

`launch_on_pools` asks after it has found the pool, and just before it
writes the claim. A run that a host takes, or that waits for one, asks
nothing. The answer is kept for the call by candidate, so a combination
with runs on two systems asks once. Asked runs, and a run given no check
by name, are not read.

For a run that follows no other, with `given` its checks:

- none unaffected: claimed as today;
- all unaffected: the run is ended with no claim;
- some of each: the run keeps the affected checks and is claimed, and a
  new run of the same system, with `follows` unset, holds the others and
  is ended. Its `opened` event is logged as any run's is.

A run is ended here through `end_run`, with each check `Passed` and
`why` set to `its combination changes nothing it reads, so nothing ran`.
It has no place, so `end_run` closes it in the same write. The next round
judges the combination as it judges any whose runs have ended. The checks
stay in the runs, so `lacking_runs` opens nothing for them again.

*Alternative: leave unaffected checks out in `open_runs`.* A host would
then be asked to read every combination, those its own hosts run too, and
`lacking_runs` would open runs for the checks left out.

### 3. A follow-up is skipped whole or run whole

A follow-up bound for a pool is read too. Without it, a check that work
ahead changed keeps its needless job once that work has landed. It is
ended with no job only where every check it holds is unaffected.
Otherwise it keeps them all, as run-life has it. It is never split: a
chain has one follower for each run, so a second would not be read.

A follow-up with `no_replay` set is not read. Its check has a signed
replay that nothing proved, which the landing would refuse.

### 4. After a reading that failed, the job narrows nothing

The job would narrow by its own reading, on the pool's machine, and leave
checks with nothing signed. So on a reading that failed, the lead logs a
warning, sets the candidate's `every_check`, and claims the run whole.
`start_run` gives no `since` for a candidate with `every_check`.

`every_check` is already written for a candidate opened on a revision
that no verdict covers, and `RunOwner` already says of it that the runs
run every check they hold. This makes that so. Its comment in
`records.rs` gains the second cause. One result: a candidate opened on an
uncovered revision runs every check even where work ahead lands and
covers the revision before the run starts. That costs more in that one
case, and it is the stricter reading.

### 5. The landing reads each check that has no signed result

`unsigned_checks` takes a way to ask for `Unaffected`, asked at most once
for each candidate, in place of `reads_nothing`.

- **A check by name** passes through its signed result first. The reading
  is asked only where no result of it for the combination is by a signer
  that the gate trusts and its places admit. A signed fail or an unproven
  replay never asks.
- **A tag** passes through the tasks its runs named that a signed result
  bears out. A named check that passed by the reading alone is no such
  task. Where none is left, the tag passes only if it is itself
  unaffected, or the reading named no required check at all, as today.
- A task that is not in `require`, named by a run with nothing signed for
  it, stays unsigned.

The records are never asked why a run ran nothing, so a forged end gains
nothing. The affected reading decides, on the host that lands.

A landing whose reading fails reads the pass unsigned and blames the
entry once. That is what the accepted claims have:
`a-landing-reads-its-verdict-again-from-the-signed-runs@0abb63a3b98c`
lists it, and
`a-pass-no-signed-result-bears-out-blames-its-entry-once-with-why@243197fb1de2`
opens no run for it. "Every required check runs" is for a reading that
fails before the job.

### 6. The run job's report stays out of it

`end_read` does not change. A given check with nothing signed has no
outcome, and `Unsigned::PlannedNone` still counts only for a run given no
check by name.

### 7. No claim is proposed

The change restores accepted claims, and the unit's brief says that no
new words are needed. One sentence in the body of
`a-landing-reads-its-verdict-again-from-the-signed-runs@0abb63a3b98c`
reads narrower than this change: "A check by name passes that reading
through a result for the combination that a trusted signer signed". It
does not speak of a check that the candidate does not affect.
`a-verdict-is-the-gate-read-over-the-checks-the-candidate-affects@aff5c2b77526`
does, and lists such a check, not run, as no breach. This change reads
the first by the second.

## Risks / Trade-offs

- [The runner's reading misses an input, and a check that would fail is
  left out] → A tag on a host, and work that lands beside the queue,
  already rest on the same reading. A change to moon's own settings reads
  as every check.
- [The reading answers before the job and fails at the landing, and an
  entry is blamed for it] → The entry says why, and the same head
  submitted again lands. No work lands wrongly.
- [The reading makes a worktree and equips moon, during the round] → It
  is made once for each combination bound for a pool, and it replaces two
  jobs for each system. Work beside the queue is read the same way.
- [An older sluice takes over the lead between the two readings] → It
  reads a check by name with no signed result as unsigned, and blames its
  entry. Upgrade the hosts that may lead a branch together.

## Migration Plan

Nothing in the records or the policy changes form. A combination under
test at the upgrade keeps its runs, and only a run not yet claimed is
read. To roll back, install the earlier version once no combination
holds a run that ended with no job.
