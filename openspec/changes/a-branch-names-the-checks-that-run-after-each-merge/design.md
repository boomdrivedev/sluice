# Design

## Context

See proposal.md for why. What stands today, and shapes the approach:

- `sluice check` writes one `v8.CheckRequested` for each check. All plain asks at
  one revision are one ask with one id (`machine/asks.rs`). The last step of a
  round, `asked_step`, opens, claims and follows up its runs after everything the
  round does for the queue, and its failure fails no round.
- A branch's state is what its events give, and one function decides each change
  of it (`the-state-of-each-thing-comes-from-its-events-and-one-function-decides-it@b9d4bdbf4131`).
  `machine/record.rs` applies a change, for the deciding host and for the reader
  of the store alike.
- The published schema of `v8.CheckRequested` has `source_branch`: "The branch
  that the commit is on; a newer request from it takes the place of one that
  still waits". sluice writes `null` there today, and reads it nowhere.
- `CheckRequested` holds no lead's term, so a reader cannot refuse a late one by
  its term.
- A round with nothing to do ends before its last step (`has_acts`, `has_work`),
  and the records keep the last 20 ended asks (`KEPT_ASKED`).
- `tasks_of` makes a tree of the revision and runs moon each time.

Rules this work keeps, beside the two source claims:
`a-branchs-gate-is-read-from-its-current-revision@68a6f06fcc5b`,
`a-run-is-taken-only-by-a-written-claim@678ec5ad62ac`,
`a-run-counts-only-through-a-signer-the-gate-trusts@0a385e899361`,
`only-a-branchs-lead-decides-for-the-branch`,
`every-policy-table-that-names-checks-matches-its-keys-one-way@ead980996c17`,
`an-idle-tick-starts-no-process`, `a-read-of-sluice-changes-nothing`,
`what-an-event-of-sluices-store-says-never-changes@53d03144f634` and
`sluices-pages-and-output-name-nothing-of-ours`.

## Goals / Non-Goals

**Goals:**

- The list is a second asker of the checks that `sluice check` asks for. No
  second way to open, place, claim, sign or read a run.
- What the list did is read from the events alone, by any host.

**Non-Goals:**

- The board's band, its status line and herdr's tab bar stay as they are: they
  count what the queue waits for. A failure after a merge is a row in the pane and
  the popup.
- `sluice check --again` stays a person's act. The list never uses it, and its
  results move nothing of the list.

## Decisions

### D1. `after_merge` is a list in `Rules`, checked for its form alone

`RulesForm` and `Rules` gain `after_merge`, each name once, in the order written.
A name goes through the check that `require`'s names go through
(`held_by_the_store`), and under the command runner the suite's command is named
by `command_check`, as there. `Gates::of`, the settings check, the quarantine's
reading and every reader of `require` leave it alone, so it is in no gate and in
no record of one. `[runs_on]`, `[costs]`, `systems` and `systems_for` need no
change: they are read by a check's name.

A `[runs_on]` that leaves a check of the list no place refuses nothing: the check
waits, naming the keys, as an asked one does.

Not taken: a settings check that fails a tree whose list names a check that
nothing gives. It would hold a merge for a check that no merge waits for. The
status says it instead (D6).

### D2. The list's ask is `CheckRequested` with `source_branch`

The list's ask gives `source_branch`, the branch itself, and `requested_by`
`sluice`. Everything else is as `sluice check` writes it, with the same id for the
revision, so a person's ask and the list's at one commit are one ask and share
runs. No event is new, and no schema version is needed.

`AskedCheck` gains two marks, both kept through `Change::ChecksAsked`, its form
and its reading: `listed`, the list asked for it here, and `others`, somebody else
did. Reading a request:

- from the list: it sets `listed`. The check is wanted only where no run of the
  ask holds it or has judged it, passed or failed;
- from anybody else: it sets `others`, and wants the check as it does today.

`ask` writes a person's request where the check is only `listed` and has no
result, also when it is wanted or a run holds it. Today such a request writes
nothing, and the check would then move on with the list.

Not taken: a new event for the list, such as `AfterMergeAsked`. A schema version
grows only through the cloud's published set, and the field for this is there.

### D3. When the lead asks

The branch's state gains `merged`, the revision that the newest landing of
sluice's own gave the branch. `landed` in `record.rs` sets it, for a tested
landing, one beside the queue and a take. `set_aside` clears it. A branch made or
accepted, a move from outside and a landing found elsewhere leave it, which is
what tells a merge from any other `landed` revision.

A new part of the round, just before the last step, on the lead alone:

1. The list is that of `rules.after_merge` at the branch's current revision. It
   is **owed** where it is not empty, the current revision holds `merged`, and no
   ask at `merged` has a `listed` check.
2. Where a run of the list is **going**, it asks nothing. A run is going where a
   machine took it and it has not closed, or where it ended with a check to be
   tried again. The retry of such a run is going too while it is open and a
   machine may take it, as the lead last looked (`Look`), also where that machine
   has no room yet. A retry that no machine may take, and any other run that is
   open and that nobody took, is not going.
3. Else it reads the tasks of each name at `merged` (`run_alone`, as `sluice
   check` does), and makes one request, `Request::AskList`, whose decision checks
   1 and 2 once more and writes the event of each name that has a task.

An owed list with nothing going is work: `has_acts` and `has_work` count it, so a
quiet branch and a new lead come to it. An owed list that waits for a going run
needs no mark, since that run is work already.

Whether it is owed is told by the records and by the policy at the revision they
last saw, `base`, which a round brings up to date before the lead asks. The
branch itself is read only where the list is owed, to learn that the branch is
there. So on a branch with no list, or with one whose names have no task, an idle
pass reads the branch no more often than before (`an-idle-tick-starts-no-process`).

The part is run `aside`, as the last step is: a runner that cannot list the tasks
is logged and fails no round, and is asked again a minute later at the earliest.
`sluice host` remembers in memory, by branch, merged commit and list, which names
had no task, so a list with no name to ask for costs one read of moon and no
more. That memory is a copy of what a read gives again, and a host that starts
afresh reads it once more (`the-host-process-keeps-nothing-the-records-do-not-hold`).

Not taken: the ask in the landing's own decision. It would make the write of a
landing wait for a run of moon.

### D4. What the newer ask takes the place of

In `record.rs`, a request of the list at a revision that no `listed` ask has yet
takes the place of what still waits. In each older plain ask, each check that is
`listed` and not `others` is wanted no more, and leaves each open run that nobody
claimed. A run left with no check closes with no end, so nothing of it is tried
again. A check given up so is `listed` there no more, unless a run of it goes on,
so that it is not taken for one that the results answered with no run (D6). A run that a machine took is not touched. Nor is a retry that a machine may
take, since the lead makes no request while one is open (D3). One that no machine
may take is left as any run that nobody claimed.

The order of the events decides a race. A claim that stands before the newer
request keeps its run, which goes on to its end. One after it finds no open run
and is passed over, as a second claim is today, and the host starts nothing on a
claim the store passed over
(`sluice-acts-on-no-decision-that-the-store-can-still-pass-over`).

A request of the list for a revision other than `merged`, as the reader holds it,
is passed over: a late one of a lead that was replaced can then not call the list
back to an older commit.

A list that the policy dropped whole asks for nothing newer, so nothing takes the
place of what waits. No host claims a run whose every check is `listed`, not
`others`, and named by the list no more, and such a run keeps no branch busy
(`Look` marks it as one that no machine may take).

### D5. Passed over

The state keeps the list's last 200 asks, each its revision and names, in order,
apart from the asks that are pruned. Older ones stay only for a failure (D6), and
nothing here reads them, since the asks after them are gone. For a check with no
result that counts and no ask that stands at commit X, a status reads:

- Y, the oldest of those asks that names the check at another commit that holds X;
- P, one before Y that names the check at X or at a commit that X holds.

Where both are there, and X is itself a landed commit (`Branch::landed_by` of the
branch and X answers X), the check is `passed_over` with `ran_at` Y. Else it is `not_asked`. The commits are read as the host holds them,
with no fetch.

`Stands` gains `PassedOver`, after `NotAsked` in the order that a check's state is
taken from its runs, and `CheckAnswer` gains `ran_at`. Only a status gives it. An
ask makes the check wanted, so its answer reads as any ask's.

Not taken: an event for each commit passed over. It would say what the order of
the asks says already.

### D6. The status

`Status` gains `after_merge`, `None` where the branch's policy has no list. It is
built from the records and the results, through `answer_from`, which `sluice check
--status` uses:

- **Where it stands.** The answer for the list's names at the newest ask of the
  list, and `next`, `merged` where the list is owed there. A name with no result
  and no ask at that commit is `not_asked`. Its `why` is that no task of the
  commit has it, or that the runner keeps its tasks out of CI. That is known where
  the ask there has another name of the list, or from the memory of D3.
- **Failures.** For each name of the list, the newest ask of the list with an
  ended answer. Where that is a failure, it stands unless a kept plain ask at a
  commit that holds that one passed the check. The newest ask's own failure shows
  in both places, so a reader finds every failure in one. A check that is asked
  for once more at such a commit stands there as its last ended run left it until
  the new run ends, so a second ask hides no failure and brings none back.

One function of the branch's records, `list_answers`, names the asks that a
check's newest answer is read from. The status reads the results of those alone,
and pruning keeps them.

`prune_asked` keeps every ask that this can be read from. The records do not say
which answer is a pass: that is read from the results by the policy, and a run
that passed can have a key that failed elsewhere. Nor do they say which commit
holds which. So for each check that the list asked for it keeps:

- the newest ask of the list with an answer on every system of the check, by its
  runs or by the results alone, and each newer one that failed on one system. An
  ask that passed on one system and waits on another, or was given up there, has
  no answer and takes the place of none;
- each plain ask with an answer that was made since the list was last asked for at
  an older merge than the oldest of those. One made before that was made before
  the commit landed, so its own commit does not hold it. Where somebody else has a
  part in that older ask, its place says nothing, and the one before it is taken.

So a failure outlives twenty later asks, with its log, and so does the pass that
cleared it, and the status picks. They go as the list gets newer answers.

A failure stands until the check passes, however often the list is asked for
since. So as the list lets go of its asks before the last 200 (D5), it keeps of
those older ones, for each check with no answer on every system since, the newest
that its answer is read from and the one with an answer on every system. That is
two asks for each name at most. It keeps one with a run still to end too.

Not taken: a failure that goes after 200 asks of the list. The claim has it stand
until the check passes or leaves the list, and a check that waits for a machine
would lose its failure with no pass.

In words, after the queue's rows:

```console
$ sluice status main
main at 91ac3f0 · 0 in the queue · testing 0 at once (up to 2)
after each merge, at b7d2e94:
  #integration  macos-arm64  host studio  passed   4m02s
  #e2e          linux-x64    pool forge   running
  next at 91ac3f0, once these end
failed after a merge, and not passed since:
  #soak  at 4f1c9ae  app:soak failed
    | /home/me/.local/state/sluice/logs/app-soak.log
```

As JSON, `after_merge` is `null`, or:

```json
{
  "checks": [
    {"check": "#e2e", "runs": [{"started_at": "2026-12-29T10:04:11Z", "pool": "forge", "state": "running", "system": "linux-x64"}], "state": "running", "tasks": ["app:e2e"]}
  ],
  "failed": [
    {"cause": "failed", "check": "#e2e", "revision": "4f1c9ae2b7d05c3e8a61f94d20b8e7c3a5d6f018", "runs": [{"cause": "failed", "failed": [{"task": "app:e2e"}], "pool": "forge", "state": "failed", "system": "linux-x64", "why": "app:e2e failed"}], "state": "failed", "tasks": ["app:e2e"], "why": "app:e2e failed"}
  ],
  "next": "91ac3f05d8e27b6c4a1f03e9d75b82c6f4e0a913",
  "revision": "b7d2e94c1f8a3650be47d92c08f1a5e63d7b4c20"
}
```

`checks` and each of `failed` have the form of an entry of `sluice check --json`'s
`checks`, and `failed` adds `revision`. `revision` and `next` are `null` where
there is none.

### D7. The overview, the pane and the popup

`BranchView` gains `after_merge`, the same document as the status's, left out
where the branch's policy has no list, so an older plugin reads the overview as
before. The board's pane and the herdr popup draw its `failed` alone, under the
branch's heading and after RELEASE FAILED, in the same words:

```console
main at 91ac3f0 · 0 submissions · 0 combinations under test (up to 2 at once)
  FAILED AFTER A MERGE
    ✗ #e2e at 4f1c9ae · app:e2e failed
        sluice status main has its log
```

`#e2e` is the check, `4f1c9ae` the commit, and what follows its `why`. A branch
with such a failure is drawn with nothing queued, as one with a held place is. No
row runs anything.

The overview is read about once a second, so its part of the list costs nothing
where nothing changed: a branch with no list reads nothing more, and what a commit
holds, which never changes, is kept in memory by its pair of commits, so a tick
starts no git for it (`an-idle-tick-starts-no-process`).

Not taken: each step of the list in the pane. The status gives it, and the pane is
for what somebody acts on.

### D8. What is stored

- **The store's events: unchanged.** D2 gives `source_branch` a value in an event
  whose published form has it. A reader of the store that took it to be always
  `null` meets a branch's name there for the first time.
- **The document of a branch's state grows.** It is the body of a row of
  `queue_documents`, in the host's own database, made from the events alone, and
  the state page describes it. It gains `merged`, `after_merge_asks` (the list's
  last 200 asks and the older ones of D6, each `revision` and `checks`), and in
  each of `asked[].checks[]`, `listed` and `others`. Each is left out where it is empty or
  false.
- A document that an earlier sluice wrote reads with none of them: nothing merged
  yet, and each check asked for by somebody other than the list. The landing that
  adds `after_merge` is the first that needs them, and it writes them. So no table
  is made again and nothing is migrated.
- An older sluice that reads a document with them passes them over. If it writes
  the document, they are lost, and the next landing under a newer one writes them
  again.
- The table, its columns, the results, the signed lines and the policy's other
  keys keep their forms. The printed documents of `sluice status`, `sluice
  overview` and `sluice check` each only gain what D5, D6 and D7 name.

Not taken: a table of the list's asks. It would change the schema of every host's
database for little more than 200 short lines of one document.

### D9. The draft documentation

The configuration reference gains this section after `### require`, as written
here. It is the setting's draft documentation
(`a-settings-names-are-settled-on-its-draft-documentation@0a38fb85ae53`). The
drive's design agent read it for the build, and the person approved the page and
the name `after_merge` on 29 December 2026. The order for an older sluice stands last, under a heading of
its own, so that it stops no new reader.

> ### `after_merge`
>
> The checks that run after each merge into this branch, at the merged commit: a
> list of tasks and tags, named as [`require`](#require) names them. The default
> is none.
>
> ```toml
> [branches.main]
> require = ["#lint", "#unit"]              # before the merge
> after_merge = ["#integration", "#e2e"]    # at the merged commit
> ```
>
> Use it for a check that is too slow to hold a merge and still belongs to every
> merge, such as an end-to-end suite. No merge waits for these checks. A failed
> one undoes no merge and blames no submission.
>
> The checks run where [`[runs_on]`](#runs_on-where-a-check-may-run) lets them, on
> the systems that [`systems_for`](#branchespatternsystems_for) names, and only
> once the queue's own runs have their room. Each result is signed and kept under
> the merged commit, as one of
> [`sluice check`](/reference/commands/#sluice-check) is.
>
> When merges come faster than the checks run, a check that runs goes on to its
> end. The list then runs at the newest merged commit, and the commits between
> read as `passed over`. A check that no machine can run holds nothing up: it
> moves on to the newest commit with the rest.
>
> `sluice status <branch>` shows where the list stands. It also shows each failed
> check until that check passes at a newer commit, or until you take it off the
> list. sluice starts no fix.
>
> A name that no task has stops no merge and no other check. The status shows it
> as not asked.
>
> #### Coming from an older sluice
>
> A sluice older than the release that reads `after_merge` refuses the whole
> policy. Take it in this order:
>
> 1. Install the new sluice on every computer that submits to the branch, merges
>    into it or runs its checks, and in your pool's jobs where they install a
>    version of their own.
> 2. Start `sluice host` again on each, and check `sluice --version` there.
> 3. Land the change that adds `after_merge`.
>
> To go back to an older sluice, land the removal of the key first.

## Risks / Trade-offs

- [An older sluice on another host reads the list's ask as anybody's, and starts a
  check at an older commit] → An older sluice refuses a policy that has
  `after_merge`, so it leads and claims nothing on such a branch.
- [A check whose runs always wait for room moves on at each merge and runs at no
  commit while the queue is full] → It is what the claim asks, "only after the
  queue has taken its own". The status shows it as waiting, with why.
- [A failure read by walking the asks costs a read of results for each] → Only the
  asks that hold a check of the list are read, and `prune_asked` bounds them to
  twenty, one for each check, and for a check whose failure is the list's last
  answer each commit that somebody else had it pass at since or before.
- [The list's checks that also stand in `require` run twice] → The second run is at
  the merged commit, another revision, and the runner's cache answers what it can.
- [A person drops a branch's list while its check runs] → The run goes to its end,
  its result is recorded, and the status shows nothing of it.

## Migration Plan

1. Every computer that reads the branch's policy takes the new sluice: each that
   submits, leads, merges or runs checks, and a pool's jobs where they install
   their own version.
2. `sluice host` starts again on each.
3. A landing adds `after_merge`.

A computer left behind refuses the policy, so it submits and merges nothing on
that branch until it takes the new version. No repository of the family adds the
key in this change. To go back, a landing removes the key first, and the older
sluice comes after it. The events that the list wrote read in
an older sluice as asks of `sluice check`.
