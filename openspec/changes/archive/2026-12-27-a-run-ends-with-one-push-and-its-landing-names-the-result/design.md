# Design

## Context

See proposal.md for why. What stands today:

- `crates/sluice/src/job.rs`: `sluice job sign` pushes (`push_files`) and
  then writes the statement. `sluice job bundle` checks the bundle that
  sluice's action made. The action uploads it afterwards.
- `crates/sluice-core/src/step.rs`, `finish_run`: a host reads its run's
  report, signs through `state.signed` and records the end, all in one step
  of the branch's round. It names no file and pushes nothing.
- `crates/sluice-core/src/verdict.rs`, `read`, says which result proves
  which check, at a run's end and again at the landing (`Request::Prove`).
- `crates/sluice-core/src/text.rs` writes a landing commit's trailers.
- `crates/sluice-core/src/asked.rs` and `machine/asks.rs` hold one entry
  of asked checks for each revision.
- The store's schema is boomdrive-cloud's, and reaches sluice by the pin of
  boomdrivedev/schemas in `devenv.yaml`.

"A branch pushes" below means: its policy names a push, and its gate counts
signed results (`Rules::signed`). "A check makes files" means: its task
declares outputs.

## Goals / Non-Goals

**Goals:**

- One function each for: whether a pass answers, what a landing commit
  names, and which checks a missing trailer runs. Each takes plain values,
  asks nothing, and is tested in milliseconds.
- The same files folder, command and signed bytes on a computer and in a
  sign job, by the same code.

**Non-Goals:**

- A second way to push for one kind of machine.
- A kind of result that knows of timber. sluice names a command alone.
- A change of what a gate requires, or of how a key reads.

## Decisions

### D1. Three additions to version 8, taken by the pin

`RunFinished.files_pushed` (boolean or null), `CheckRequested.run_again`
(boolean) and the value `push_failed` of `RunLost.reason`. The two fields
are not required, so an event without them reads: no `files_pushed` is not
pushed, no `run_again` is not asked again. sluice writes both on each new
event. The generated Rust holds them as optional values, and
`machine/log/read.rs` maps them once.

The code can be written before the set is published. In
`workers/control-plane` of a checkout of the boomdrive-cloud commit that
holds them with its checks passed, `node scripts/schemas.ts <folder>`
writes the set as it is published. `weir schema gen <folder>/stores/sluice`
gives the Rust, and `SLUICE_PUBLISHED_SCHEMAS=<folder>` lets the tests of
`sluice-events` read it. The folder lies outside the repository, and no
schema file is committed. The change is handed in once `devenv.yaml` names
the published commit and the committed Rust is what weir writes from it.
Where a byte differs, the code follows the published set.

### D2. One module takes the files, writes the folder and runs the push

`crates/sluice/src/run_push.rs` holds what both machines do:

- `folder(files, signed) -> Result<Folder>`: the files, each named by its
  check's key, and `signed-result.json` in the stored form (D3). It holds
  each file to the digest that the statement names, and refuses more than
  2 GiB before it copies a byte.
- `push(programs, command, folder, checkout, within) -> Pushed`, `Done` or
  `Failed(words)`: `/bin/sh -c` with `{folder}` replaced, as
  `job.rs:push_files` does today, for at most 15 minutes, the time that a
  push of a branch has.

`sluice host` and `sluice job bundle` call it. `push_files` goes.

*Not taken:* a third job command, `sluice job push`. An action that does
not call it would hand over a result that no push stands behind, while the
lead reads from the policy that there was one. `sluice job bundle` is a
step that each action has, so a push that lacks its folder or its
credential fails the job, where people see it.

### D3. The stored form is written from the record's own type

`signing::runs::stored(&SignedRun) -> Vec<u8>` gives the bytes: for a
forge's signer the bundle with its `dsseEnvelope`, for a host the envelope,
as a `serde_json::Value` whose maps are sorted, with no space. The push
writes these bytes, and the lead hashes these bytes. In a sign job
`bundled_run` reads the action's bundle into a `SignedRun` first, so what
the lead can record is what is pushed. `signing::runs::name(&SignedRun)`
is the SHA-256 of them.

`runs::split` puts the results that name files into the first statement. A
push folder holds one signed result, as timber's push takes it.

### D4. A host's run ends in two steps, and no round waits

`finish_run` reads a finished run's report. Where the branch pushes and the
run's proven passes made files, it does not sign. It asks the check seam:
`Tests::end(run, ending) -> Ending`, which is `Going`, `Pushed(Vec<SignedRun>)`
or `Failed(words)`. The first call starts one worker of `sluice host`, and
each later round reads how far it is, as it reads a run that is going. The
worker:

1. takes the files, by a copy under the run's own executor with one folder
   to write;
2. signs, by the function that `state.signed` calls today;
3. pushes, in a checkout of the branch's current revision, outside the
   executor;
4. writes `pushed.json`, with the signed results, into the run's folder.

A host that stops before step 4 finds no `pushed.json`, and does the steps
again: the signature that was made is on no record. A push of files that
the registry has already is no fault of the push. The run stays claimed and
reads as running, and its time limit does not count, since its checks
ended.

Where the branch does not push, or no pass made a file, the run ends as
today, in one step. Its results still name their files and digests, and
`files_pushed` is false or null.

*Not taken:* the push inside the round, which holds the branch for as long
as a registry takes (`a-call-that-can-wait-never-holds-a-queue`). *Not
taken:* an act of the record, as a landing's push is. The end of the run is
its record, and a repeated push does no harm.

### D5. `push failed` is one more way a run ends

`machine/runs.rs`: `How::PushFailed { words }` beside `ResultRefused`, with
the same count toward the runs in a row. `log/write.rs` writes it as
`RunLostReason::PushFailed`, and `log/read.rs` reads it into the same
change. Its words are those of the command's standard error, cut as other
words are.

### D6. Which checks make files

`TasksHeld` gains `makes_files`, the tasks of a check that declare outputs.
The moon profile reads `outputFiles` and `outputGlobs`, which it has from
moon's own listing. The lead asks it where it reads the gate's tasks at a
revision, and keeps the answer by revision.

For a result, `Proof` gains `makes_files` too, read from the `outputs` of
the hash manifest under the key. The manifest is what the key is the hash
of, so a run job cannot say it of a check that has none, and a sign job
needs no moon. A proven pass that makes files and left none is `unkept`.

### D7. What a result line says of its files

`ResultLine` gains `made: Option<Made>`, with `files`, `pushed: bool` and
`signed: String`, the name of D3, and `again: bool`. The reading of the
events fills them: the files from the signed statement, `pushed` from the
end of its run, `again` from the ask that its run is of. No file and no
statement holds them a second time.

### D8. One function says whether a pass answers

In `verdict.rs`:

```rust
pub fn answers(r: &ResultLine, makes_files: bool, for_revision: &Rev, now: &str, rules: &Rules) -> Result<(), NoAnswer>
```

It is true for a check that makes no file, and on a branch that does not
push. Else the pass has to name files, be pushed, and be at most 7 days old
by its signature where it was made for another revision. A line of `--again`
never answers and never weighs in how a key reads. `read` and
`Request::Prove` both ask it, so a run's end and a landing say the same.

At the run's end, a replay with no pass that answers is unproven, as today,
and the follow-up runs that check alone with no replay.

At the landing, a pass can have become too old since. `Prove` then leaves
the combination standing and opens one follow-up of the check with no
replay. It fails no combination and blames nobody: nothing about the work
changed.

### D9. One function writes a landing's trailers

`crates/sluice-core/src/machine/landing/signed.rs`:

```rust
pub enum Names { Results(BTreeMap<(String, String), String>), None, LaterEntry }
pub fn names(land: &LandingOf) -> Result<Names, Lacks>
```

`LandingOf` is plain: whether the entry lands on a later one's verdict, whether the
branch pushes, the required checks that make files with their systems, the
results that count for its combination, the trailers of the branch's
revision, the checks that this host read as unchanged from it, what the
earlier commits of the same push name, and the passes of `--again`. In this
order:

1. It lands on a later entry's verdict: `later-entry`, on every branch.
2. The branch does not push, or requires no check that makes files: `none`.
3. For each check and system: the last signed of the results that count,
   an equal time decided by the greater hash; else, only for a check that
   this host read as unchanged, the newest pass by `--again` of the check,
   system and key of the copied result, at most 7 days old, or the trailer
   of the branch's revision. A copy that differs from what an earlier commit
   of the same push names is none.
4. One that has none of these is `Lacks`, and nothing lands.

That no result counts never says that the work cannot change the check. So
the landing host asks the runner which of those checks the change from the
branch's revision to the combination alters, by the files that differ
between the two trees, and a reading that fails copies nothing. A run's own
reading does not serve: it was taken against the revision that the branch
had then, and work ahead may have landed since. A check that `Lacks` runs
for the combination, which lands once it passed.

A check that a tag holds counts by the places of that tag, `Asked::places`,
and never by those common to the whole gate, which may be none. The key of a copied result is found by its
hash in the branch's records. Where they do not hold it, the copy stands.

`text.rs` writes the names as trailers after `Sluice-Judged-At`, and reads
them back. Both messages take the `Names`. Work beside the queue calls the
same function with no result of its own.

### D10. A missing trailer makes its check affected

`landing::signed::missing(before, checks) -> Vec<String>`: the required
checks that make files with no trailer at the revision. Every place that
narrows by the affected reading asks it:

- `next_beside` gives nothing while it is not empty, so the work takes the
  queue.
- `Unaffected` never holds one of them, at a pool's start, at a run's end
  and at the landing.
- A run gets them as `RunRequest::always`, checks that run whatever the
  reading says, and the moon profile adds them to those that it runs. A run
  sent to a pool has the same list in its inputs, as the key `always`,
  which is left out where it is empty.

*Not taken:* a run with no `since`, which would start each check that the
gate requires. The rule asks for the missing ones alone.

### D11. A pool that does not push

The lead knows a run's workflow commit from the `head_sha` that GitHub gives with
the run. `Launcher::handed` returns it, and the lead reads the policy there:
`files_pushed` is true where it names the pool and a push. Before a start,
`launch_on_pools` reads the policy at the revision of the branch that the
workflow is started on. Where the branch pushes, the run holds a check that
makes files and that policy names no push, the pool takes no such run, as
one that cannot be asked takes none, and the reason is the submission's
wait.

### D12. `--again` is an ask of its own

`CheckAsk` and `Asked` gain `again`. A request with it has a
`check_request_id` made from its own event id, and so its own entry
`AskedChecks { again: true }`, apart from the one of its revision. Its
checks are always wanted once. The runs name the request, so a later lead
finds them planned and plans none. They have `no_replay`. The answer of the
ask, and its `--wait`, read this entry alone.

Its results are `ResultLine`s with `again`, which D8 leaves out and D9
reads.

### D13. The keys of pushed files are held by two policies

`sluice job sign` proves the report under the policy at the run's base, as
today, and again under the `[tests]` of the policy at `GITHUB_SHA` where a
result names a file. A result that either refuses is left out with its
files. The base can be any branch's, and a runner of one command bears out
every key.

### D14. moon's archives stay in the run's checkout

For a run of a branch that pushes, `.moon/cache/outputs` is a folder of the
checkout. After the equip steps and before the checks, the supervisor
replaces a link there with a folder, and the sandbox opens nothing outside
for it. So no other run writes a file that this run pushes. A run that finds
no archive for a saved result runs the task, which is slower and right.

### D15. What a test costs

The rules of D8, D9, D10 and D12 are tested in their functions, by tables
of plain values. The fault of each reader has one test at the lowest level
that can show it. The conformance suite walks the loop once for each path:
a computer, a pool, a landing beside, `--again`. No test proves anything by
load or by a clock that runs. The apply stage times the package tests after
a one-line edit, before and after, and says both.

## Risks / Trade-offs

- [A registry that is slow or refuses stops each run that made files] → The
  words are on the submission, nobody is blamed, and three in a row end the
  retries.
- [An action that gives `sluice job bundle` no folder or no credential
  fails its jobs] → Only where the policy names a push. The words name the
  argument.
- [A sluice of an earlier version writes a landing with no trailer] → A
  release refuses it. The upgrade page says to move every computer of a
  repository at once.
- [An earlier sluice cannot read an event with the new fields] → The same.
- [The first landing after `[cache] push` runs every check that makes files]
  → Once for each branch. It is what makes the trailers whole.
- [A run writes no archive to the shared folder, so worktrees replay less]
  → Accepted in the decision on the push.

## Migration Plan

1. The set with the three additions is published, and the pin moves.
2. Every computer of a repository takes this sluice at once.
3. The repository's workflow takes the action that gives `--files`.
4. `[cache] push` lands on the default branch, then on each open bolt. The
   first landing of each names every result.

To go back before step 4 needs nothing. After it, taking the line out makes
each landing say `none`.
