# Design

## Context

See proposal.md for why. What shapes the approach:

- A run's report today is moon's run report: one result for each task,
  `(task, hash)` and its outcome, with the runner's own figures beside
  it (`TaskResult` in `crates/sluice-seams/src/lib.rs`). Nothing reads a
  test inside a task.
- `verdict::read` (`crates/sluice-core/src/verdict.rs`) reads each
  required check by its key across the recorded results: a pass only
  passes, a fail only fails, and both read as the branch's `flaky`
  (`a-flaky-key-reads-as-the-policy-says-whatever-came-first@7671dffad8d1`).
  It is called by the round (`step.rs`), by the landing's reading again,
  and by a session's run (`session.rs`).
- The core reaches the drive's stores through traits beside the five
  seams, `Deliveries` and `Approvals`, carried in `Seams`. Only
  `sluice host` opens a store, through `sluice_store::Stores`; every
  other process binds `NoStores` and `NoApprovals`, and the host itself
  binds `NoApprovals` until a reader of Rollway's approvals comes.
- The store's schema is versions 1 to 5 under `schema/`, with the Rust
  that `weir schema gen` writes in `crates/sluice-store/src/events/`.
  `SPOKEN` names the versions that boomdrive-cloud's pin on main marks
  spoken, and weir refuses a commit of any other version.
- A branch's gate is read from the branch's current revision
  (`a-branchs-gate-is-read-from-its-current-revision@69972742d595`), and
  the overview's order from the default branch's
  (`the-overview-orders-branches-by-the-default-branchs-policy`).
- `a-runners-own-figures-are-shown-and-never-read@15463dbdf7a0` says
  sluice never reads what a tool reports beyond a run's key, outcome and
  executor as an outcome, a replay or a flake. The later decision
  `a-flaky-test-is-quarantined-by-the-gate-and-keeps-running@5fbb3f7f0039`
  has sluice read each required task's JUnit report.

## Goals / Non-Goals

**Goals:**

- Make `a-flaky-test-is-quarantined-by-the-gate-and-keeps-running@5fbb3f7f0039`
  and `a-quarantined-test-runs-and-reports-and-fails-no-required-check@658bf90823a0`
  hold in sluice: detect, record, quarantine through the one gate shape,
  read the list in every verdict, keep each quarantined test's results,
  and release it.
- A list that cannot be read never turns a fail into a pass.

**Non-Goals:**

- No change to how a key reads, a replay counts, or a run's figures
  show. A key is never read flaky from a report.
- No skip of any test, and no flag or filter given to a runner.
- No transition code: a branch with no `[quarantine]` table reads
  exactly as before (`build-the-design-not-the-transition`).

## Decisions

### 1. A task's report is a JUnit file it declares among its outputs

Under moon, the plan keeps, for each target, the files that
`moon query tasks` lists under the task's `outputFiles` (a map whose
keys are paths from the workspace root, as moon 2.6.1 gives
`{"app/target/junit/app.xml": {"optional": false}}`) whose names end in
`.xml`; a glob among its outputs, under `outputGlobs`, names no report.
`Task` in `crates/sluice/src/profiles/moon.rs` keeps them as `reports`. Once
the run ends, the moon profile reads each such file in the place, for
each task that ran (never a replay), and only where the file was last
modified at or after the run's start, so a file an earlier run left in a
reused place is no report. The command runner reads none.

A task declares its report the way moon already knows what a task
writes, so a repository says it once, beside the task, and nothing new
in `.config/sluice.toml` names a path. For cargo-nextest, the task runs
a profile whose `[profile.<name>.junit] path` writes the file, and lists
it in `outputs`.

Not taken: a `[tests] junit` path pattern in the policy, which repeats
in sluice's file what each task's own config holds and cannot name a
report per task; reading every XML file the place holds, which cannot
tell which task wrote it.

### 2. Reading JUnit as the rerun convention spells it

sluice reads the report with `roxmltree`, already in `Cargo.lock`. Its
root is `<testsuites>` or `<testsuite>`. Each `<testcase>` is a test,
named `<classname>::<name>`, or `<name>` where `classname` is empty or
absent. A case holding `<failure>` or `<error>` failed; one holding
`<flakyFailure>` or `<flakyError>` and neither of those is flaky; one
holding `<skipped>` is skipped; any other passed. cargo-nextest writes
these elements for its retries, as Maven Surefire's rerun format does.
Several declared files are read together, and a test in two of them
reads as its worst: failed, then flaky, then passed.

A report that does not parse, has another root, or names more than 100
failed tests is unread, with why, and names no test. The bound keeps a
result small; a run with more than 100 failures is not one a quarantine
can pass.

### 3. A result carries its tests

`TaskResult` gains `tests: Option<TaskTests>`: `None` where the task has
no report; otherwise the names of its failed, flaky and passed tests, or
`unread` with why. (`Tests` is already the seam a profile binds, so the
type takes another name.) It rides the run's report, so a pool's run job
hands it to its sign job with the rest.

`ResultLine` gains `tests: Option<RecordedTests>`, recording the failed
and flaky names, or `unread`, and never the passed ones, so a result
line stays small; a line written before it reads with none. On a branch
whose results are signed, a result is a `RunResult` of the run's
in-toto statement (`crates/sluice/src/signing/statement.rs`), so
`RunResult` gains the same `tests`: the pool's sign job fills it from
the run's report (`job.rs`), the remote's records write it into the
statement and read it back into the line (`profiles/remote_refs.rs`),
and the signature covers it with the outcome (the decision's "records
each flaky test, signed"). The verdict reads only what is recorded
(`every-check-run-is-recorded-before-the-verdict-is-read`).

The passed names live only in the run's report, for the round's record
of each quarantined test's result (decision 8).

### 4. The list is the repository's, in version 6 of the store

The list is kept where the decision puts it: sluice's store of the
drive whose `host.toml` registers the repository
(`Accounts::holding` with `registers`), else `local`. One list serves
every branch of the repository: a test flaky on main is flaky on a bolt.

`schema/v6/` holds four events, each with the permission
`sluice.quarantine`, each naming `repository`, `task` and `test`:

| Event | Adds |
|---|---|
| `TestFlaky` | `branch`, `combination`, `found_at` |
| `TestQuarantined` | `approvers` (empty under auto), `quarantined_at` |
| `QuarantinedTestRan` | `branch`, `combination`, `result` (`passed`, `failed`, `flaky`, `absent`), `toward_release`, `ran_at` |
| `TestReleased` | `passes`, `released_at` |

The table `quarantine`, keyed by repository, task and test, keeps the
state (`flaky`, `quarantined`, `released`), the times, the approvers and
the passes in a row toward release. `toward_release` is set by the host
(decision 8), so the materializer needs no policy.

`SPOKEN` stays at 1 to 5: boomdrive-cloud's pin on main marks no
version 6 yet
(`each-tool-offers-only-schema-versions-the-cloud-speaks`,
`a-tools-store-schema-is-spoken-once-the-clouds-pin-on-main-marks-it`).
Until a later change names 6, each commit of a version 6 event is
refused and said on the host's log, the list stays empty, and each
failure counts. The store's own tests open a store speaking 1 to 6, as
the tests of version 5 did before it was spoken.

Not taken: the list in the branch's records, beside the results. The
decision puts it in the drive's store, where Boom's context map reads
quarantined tests, and its option 3 refused a list outside the drive.

### 5. A trait beside the seams reaches the list

`sluice_seams` gains `Quarantine`, carried in `Seams` as `quarantine`
beside `deliveries` and `approvals`, bound per repository:

- `drive()`: the drive whose store keeps the list, for an approval's
  read;
- `default_branch()`: the repository's default branch, its HEAD, whose
  policy gives the list's gate;
- `list()`: each row of the repository's list, failing with why where
  the store cannot be read;
- `add(events)`: commit version 6 events to the list's store, all or
  none.

`sluice host` binds `sluice_store::StoreQuarantine` over its `Stores`;
every other process binds `NoQuarantine`, whose `list` fails with "this
process keeps no store" and whose `add` refuses. `sluice-fakes` gains a
fake list the conformance suite drives. Every place that builds `Seams`
gives one.

### 6. The `[quarantine]` table spells the list's gate

```toml
[quarantine]
policy = "manual"            # "auto" where unwritten
approvers = ["member-7f3a"]  # any member of the drive where empty
passes_to_release = 20       # 20 where unwritten
```

The table is top-level, since the list is the repository's. It has the
one gate shape's `policy` and `approvers`
(`every-tools-policy-spells-a-gate-with-require-policy-and-approvers@cbc088199b9d`).
It takes no `require`: what a quarantine requires is a counted run that
marked the test flaky, and the table refuses any other key. Where the
number of approvals a manual gate asks for comes to the branch's gate
(`a-manual-gate-asks-for-a-number-of-approvals-one-unless-set@882eb460356b`),
the quarantine's gate counts approvals through the same code.

Two readings of the table, each from its own revision:

- **Whether a branch's gate reads the list**: the table in the branch's
  own current revision, so no candidate changes the gate that judges it
  (`a-branchs-gate-is-read-from-its-current-revision@69972742d595`).
- **The list's gate**, `policy`, `approvers` and `passes_to_release`:
  the table in the default branch's current revision, as the overview's
  order is. One list has one gate, so an auto bolt cannot quarantine a
  test past a manual main. Where the repository has no default branch,
  or its policy has no table, a test found flaky waits, and
  `sluice status` says the list has no gate.

The recommended policy's tiers put a flaky test's quarantine at `auto`
for `standard` and `manual` for `critical`
(`the-recommended-policy-gives-three-risk-tiers@8468a35d85ba`). sluice
reads no tier yet, so a repository writes the policy its highest tier
asks for.

Not taken: a `quarantine` table in each `[branches."<pattern>"]`, which
gives one list several gates.

### 7. The verdict reads the list

`verdict::read` takes the list as one of three: `Off` (the branch's
policy has no table), `Read` (the quarantined tests, by task), or
`Unread(why)`. Under `Read`, a ran fail whose `tests` name at least one
failed test, each quarantined for its task, is read as a pass of its
key, and the check that reads passed names those tests in a new
`quarantined` list of the verdict. Every other fail reads as before,
and so does every fail under `Off` and `Unread`. Under `Unread`, a
verdict that failed a check carries `quarantine_unread`.

An excused fail proves no replay, since a replay counts only through a
trusted ran pass
(`a-replay-counts-only-through-a-trusted-pass-for-its-key`); moon
answers no failed task from its cache anyway. A key holding a pass and
an excused fail reads as passed, not flaky: the fail is the quarantined
test's, which the quarantine already names.

The round reads the list once, before the verdict, and logs
`Quarantined { combination, task, tests }` for each check it passed
over and `QuarantineUnread { combination, why }` to the branch's log, so
a submission's report reads them from the records alone, as it reads
`Unproven`. A session's run reads the list the same way, so
`sluice exec` and the gate agree.

This is the one place a report's content decides a check. It reads
which tests failed, never the runner's time or tries, and never reads a
key as flaky. `a-runners-own-figures-are-shown-and-never-read` gets a
new version saying so (tasks, group 8).

### 8. The round puts tests on the list, quarantines and releases them

After a combination's verdict, on a branch whose policy has a table,
the round makes one commit to the list's store with, in order:

1. `TestFlaky` for each flaky test of each ran result the gate counts
   that the list holds neither flaky nor quarantined;
2. `QuarantinedTestRan` for each quarantined test of each ran task:
   `passed`, `failed` or `flaky` as the run's report gives it, `absent`
   where it does not, with `toward_release` true where the branch is
   the default branch;
3. `TestQuarantined` for each test the list holds flaky, by no approver
   where the list's gate is auto, and where it is manual by the
   approvers that `Approvals::approvers(drive, entry)` gives and the
   gate counts;
4. `TestReleased` for each quarantined test whose passes, with this
   commit's results counted, reach `passes_to_release`.

A failed commit is said on the host's log, naming the store, and the
round goes on: the branch's records decide the round, never the store
(as the drive-store spec has it for every event).

An entry, the artifact a quarantine's approval names, is the lowercase
hex SHA-256 of `<repository>\n<task>\n<test>`; status shows its first
12 characters. A read of approvals that fails leaves each manual entry
waiting and says why in `sluice status`, as a manual branch does.

### 9. Status and report words

A branch's `sluice status` whose policy has a table lists the list's
entries, `<task> <test>` and its state, and each manual wait as the
spec says; `--json` gives `quarantine`. A submission's report, `sluice
wait` and `sluice status <n>` give `passed: <task> (quarantined: ...)`
and `quarantine list not read: <why>` from the logged events. The words
live in `crates/sluice/src/words.rs`.

## Risks / Trade-offs

- [A report is written inside the run, by code the change touches, so a
  change could write one naming only quarantined tests.] → The report
  is as trusted as the outcome beside it: both come from the run the
  gate trusts, under its executor and signer. A fail is passed over
  only where the report names a failed test, so an empty or missing
  report never passes.
- [A failure the report does not name, such as a process the leak check
  catches after the tests, is passed over with the quarantined tests it
  failed beside.] → Accepted: the report names what its runner judged.
  The fail stays recorded, and its quarantined test's result is kept.
- [A test that flakes once in many runs can pass `passes_to_release`
  runs before its fix merges, and be released.] → A later flake finds
  it again, and planning plans its fix from the first finding. A
  repository raises `passes_to_release`.
- [Until boomdrive-cloud marks version 6 spoken, no host quarantines
  anything.] → Each failure counts meanwhile, which is the claim's own
  answer for a list that cannot be read; a later sluice change names 6.
- [`Seams` gains a field, so every builder of it changes.] → A
  mechanical change; `NoQuarantine` serves each builder outside the
  host.
- [A large report.] → Only failed and flaky names are recorded, at most
  100 failed; passed names never leave the round.

## Migration Plan

None. A repository turns the quarantine on by writing `[quarantine]`
and declaring each task's JUnit file among its outputs; removing the
table turns it off, and every failure counts again.
