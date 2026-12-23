# Design

## Context

See proposal.md for why and for the `--json` form, and `specs/asked-checks` for
what. What shapes the approach:

- **A run belongs to a combination today.** Claims, polling, dispatch, release
  and `sluice job` all walk `BranchDoc.candidates[].runs`. A combination holds
  submissions and lands. An asked check does neither.
- **A change holds its repository's passes.** `host_process/changes.rs` makes a
  change under the repository's lock, so no round runs while one is made.
- **A fetch brings no tags.** `sluice host` fetches the branches and sluice's
  own refs with `--no-tags`, so a host can lack a tag that the remote holds.
- **`tasks_of` answers a name that no task has as its own one task**, and lists
  under a tag the tasks that moon keeps out of its CI mode, which no run runs.
- Commands start no tool and fetch nothing
  (`clients-never-fetch-or-start-a-tool@8aa9c57f19b2`), so `sluice host` does
  both.

## Goals / Non-Goals

**Goals:** the run machinery reused whole; the merge path unchanged where no
check is asked for; one answer form for people's tools.

**Non-Goals:** a clock, a list of revisions to test, or any reading of another
tool; a delivery to an agent's inbox; stopping a run to make room for a merge.

## Decisions

**1. An ask is a record of its own in the branch's records.** `BranchDoc` gains
`asked: Vec<AskedChecks>`, one entry for each revision, absent where empty:

```rust
pub struct AskedChecks {
    pub id: String,             // "a<n>", from the branch's place counter
    pub revision: Rev,
    pub checks: Vec<AskedCheck>,
    pub runs: Vec<SystemRun>,
    pub failed: BTreeMap<usize, Vec<FailedTask>>, // by the run's index
    pub run_logs: BTreeMap<usize, String>,        // by the run's index
    pub not_run_runs: u32,      // runs in a row with no result
    pub published: bool,        // its revision is fetchable by its id
    pub error: Option<String>,  // what stopped the last round's step of it
}
pub struct AskedCheck {
    pub check: String,          // the name or tag, as asked
    pub tasks: Vec<String>,     // what it has at the revision
    pub at: String,
    pub by: String,             // the host that asked
    pub wanted: bool,           // asked, and no round has opened its runs
}
```

The runs are `SystemRun`s, so their states, claims, follow-ups and ends are
those of `run-life` and `run-claims`. The record names its revision as a
combination does, so a signed record's form does not change. An ask at a
revision that has an entry adds to it. An entry whose every run closed is ended;
the last 20 ended ones are kept, for a wait that reads its end and for the logs
they name. The passes need no entry: they stay in the signed records.

The branch's log gains no new kind of line, which an older sluice could not
read. The runs log the lines any run does, under the revision.

*Not taken:* a `Candidate` with no submissions. `newest()`, blame, the chain,
landing, `parallel` and the overview each assume at least one, and each would
need a guard that a later change could forget.

**2. Whoever looks for a run finds an asked one too.** `Line` gains one way to
walk every run with its owner (the id, the revision, the runs) and one to reach
a run by owner id and index. The walks that are about runs and not about the
queue move to it: a claim's holder in `job.rs`, `start_claimed`, `end_claimed`,
`perform_dispatches`, `execute`, `perform_starts`, `release_round`, `untried`,
`left_in_play`, `left_places`, `waits_on`, `has_work`, `in_play`, `keep_lead`,
`note_declined`, and the fetch of the revisions a host lacks in `decide` and
`execute`. Two show what a miss costs: without `left_places` a checkout is
released under its run, and without `keep_lead` another host takes the branch
during a long asked run. So each walk has a test of its own. Forming, blaming,
judging and landing keep walking `candidates`.

A queue that changes its home takes `asked` with it, runs and claims as they
stand. The move waits for no asked run, since nothing is formed while a move is
written, and a merge would wait too. A run with no claim to carry, one of a
branch kept in the host's own files, ends with no result, is opened again in the
new home and counts toward nothing.

**3. The ask is made in two parts.** First, outside the repository's lock,
`sluice host` asks the branch's remote, reads the revision, and asks the runner
which tasks each name has there. That can take a runner minutes on a cold
checkout, and a round must not wait for it. Then, as a change, it writes the
entry. The write is what `sluice submit` makes: the lead's round finds it, on
this host or another.

**4. The revision.** A tag is asked of the branch's remote by its own ref, since
the copy may lack it or hold an old one; a branch kept in the host's own files
reads the host's tags. Anything else is read as a commit, whole or shortened to
what is unique. A branch's name is refused, since it names another commit
tomorrow. The commit must be one the branch's revision contains, by the seam's
`contains`; a refusal names the branches of the policy that do hold it.
`--branch` names the branch, and left out it is the repository's
default branch. A version made on a bolt needs it named.

**5. A name's tasks.** The ask of `tasks_of` says whether it wants only what a
run runs: then a name that no task has, and one whose every task the runner
keeps out of its CI mode, answer no tasks, and each is refused with its own
words. `sluice costs` asks as it does today. A runner that cannot say which
tasks it has, as the command runner, answers each name as its own one task, and
nothing is refused there.

**6. What an ask opens.** For each check, on each system the policy asks it on,
in this order:

- a live run of the entry holds each of its tasks there: joined;
- each of its tasks holds a trusted pass at the revision, on that system, that
  is no worktree's: answered from the record;
- otherwise a run is opened.

The passes are read from the results of the revision, by the reading a
combination's verdict uses, so a replay counts through a trusted pass for its
key, and no list of the ask's own is kept. A key with a pass and a fail there
reads as `flaky` says. Where that is failed, it is answered from the record as
failed and `flaky`: no further run can change it. Two names that share only
some tasks can run those tasks twice; the two are two checks.

The lead's round opens the runs, by the grouping by system and place that
`open_runs` makes, over the asked checks. A follow-up run holds single tasks,
and keeps the places, systems and cost of the name each was asked by, so a task
under a tag kept to a pool never starts on a host.

**7. The step comes last in a round, and its failure is its own.** After the
queue's decide and perform, the lead's round reads the ended runs of `asked`,
opens what is missing, and claims or dispatches. It also runs on a round the
queue ends early: a branch held, a landing the forge refused, approvals not
readable. Another host's `execute` claims the queue's runs first, then asked
ones. The step's error is logged and kept with the entry, never returned.

An asked run is claimed only where the round left no combination's run waiting
for room that this host may take. Its part of the host's room is of a new kind,
`RunKind::Asked`: held where its cost fits what is left after what the reserve
keeps and what each waiting combination and session is owed, of any repository.
Refused, it is owed nothing. The share, which puts first the repository with the
fewest runs, does not count it, so an asked run moves no other run of its
repository back. It does not read `window`. The host's registry writes it as a
session's entry marked `asked`, which an older sluice on the host reads as a
session's, and the overview counts its room there.

A run that has started is not stopped for a merge, so on a host it occupies its
cost until it ends, as a session's does. Keeping heavy checks on a pool is what
`[place]` is for.

**8. A run at a landed revision judges that revision alone.** It runs every
check it holds, with no affected reading. Of what a combination's end does, an
asked run's does these: it records and signs the results, keeps the output of a
failure, and follows up a check with no result, within the same bound. It does
not do these:

- *hold the branch on a key that the tree does not bear out*, which would stop
  merges: the check has no result, saying so;
- *read or add to the list of quarantined tests*, which is a gate's: a fail is a
  fail, so the answer agrees with the signed record that a reader finds;
- *read `parallel`, blame, or count on a submission*.

A failure's output is kept as a combination's is, by path on the host that read
it, and beside it on the remote. The last twenty of each are kept, so an ask
drops no combination's. A pool's job hands over none for a check that
failed, so its entry keeps the address of the job, which the host that records
it already reads.

**9. Waiting is a state, not an end.** `poll` ends a combination's run that no
machine may take at the branch's time limit. An asked one stays open with
`no_executor` set. The reason is worked out when it is shown, the first that
holds: no host leads the branch; the `[place]` keys leave no place; no machine
may take it, naming the system and places, a pool with no runner or no trusted
signer, and each host that turned it down; its pool has not started the job; or
there is no room. A run is `running` only once it started. A started run keeps
the branch's `timeout`. An entry whose every open run has no machine is not work
in play: the look at an idle repository, once a minute, reads it.

"No host leads the branch" is read from the records: no lead is written, or the
lead has shown no sign of life for the lease by this host's own observation and
this host may not take the branch.

**10. The command.** `sluice check` is a change that `sluice host` makes, and
starts a host where none answers, as `sluice submit` does. `--wait` then follows
the entry by a read that asks for nothing, so a check that fails while it waits
ends the wait and does not run again. The words of each change of state go to
standard error; standard output holds the answer. `--timeout` without `--wait`
is a usage error.

The pages of `examples/` become the fixtures that the command's test compares
its output with, so the form cannot move without them.

**11. What a reader finds.** Under every signer's `refs/sluice/runs/<signer>`,
the records at `<revision>/…`, the revision being the landed commit. It is not
the combination that the landing commit's `Sluice-Tested` names: work landed
beside it can make its files differ.

## Risks / Trade-offs

- [A failed check asked for again runs again, and a pass then makes it flaky]
  → the rule's own words. The answer says `flaky`, so a caller that takes the
  careful reading can.
- [A pool runs the sluice its action installs, and one from before this change
  finds no asked run under its claim] → the job fails naming the claim, and the
  run ends with no result, said with why. A tool places its heavy checks on a
  pool only once its action installs a sluice with this change.
- [An older sluice that leads the branch drops `asked` when it writes] → the
  check is asked for again; its results are in the signed records.
- [An ask that no machine will ever take stays] → it costs a look a minute,
  bars nothing, and every ask of it says why it waits.
- [Asked logs beside the logs of failed combinations] → each kind keeps its own
  last 20, so asked checks put out no combination's log.

## Migration Plan

Nothing changes in a repository until someone asks. To go back to an older
sluice, let the asks under way end; their signed results stay readable.
