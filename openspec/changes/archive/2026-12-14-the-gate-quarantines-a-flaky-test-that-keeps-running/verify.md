# Verify

The verify stage of `the-gate-quarantines-a-flaky-test-that-keeps-running`,
on `change/the-gate-quarantines-a-flaky-test-that-keeps-running` at
`c3b2ef6b7`, against its base `bolt/the-gate-quarantines-flaky-tests`.

## The gate's checks

`sluice exec bolt/the-gate-quarantines-flaky-tests`, run once with no
command after it, ran the checks the repository names for what the head
touched: `#check-static` (each affected project's format, lint and
typecheck) and `root:licenses` (`.config/sluice.toml`).

It ran the checks the worktree's changes affect since `eb74446` on the
bolt, seven tasks, and each passed: `root:format`, `root:lint`,
`root:licenses`, `root:fence`, `nix:typecheck`, `core:count` and
`cli:count`. It said `passed: 7 tasks`, recorded 7 results under their
keys for `c3b2ef6`, and exited 0.

The gate runs no test (the user's ruling of 2026-12-03, quoted in
`.config/sluice.toml`), and this stage runs no wider suite. Each test that
the tasks name was run by the apply stage through the `sluice exec`
command its task gives; this stage checked that each one is where its
task puts it (below).

## OpenSpec

- `openspec instructions apply --change the-gate-quarantines-a-flaky-test-that-keeps-running --json`:
  30 tasks, 30 complete, 0 remaining.
- `openspec validate the-gate-quarantines-a-flaky-test-that-keeps-running --strict`:
  `Change 'the-gate-quarantines-a-flaky-test-that-keeps-running' is valid`,
  exit 0.

## The tasks

Every unit and conformance test that a task names is defined in the
file the task names, 75 in all: `sluice-seams` (2), `sluice`'s JUnit
reader (7), the moon profile (5), `profiles/mod.rs` (1), `remote_refs.rs`
(1), `words.rs` (4), `sluice-core`'s `records.rs` (3), `policy.rs` (5),
`verdict.rs` (9), `session.rs` (1), `quarantine.rs` (11),
`verdict_view.rs` (2), `ops.rs` (1), `sluice-store`'s `schema.rs` (3),
`written.rs` (1), `tables.rs` (5), `drive.rs` (1), `quarantine.rs` (4),
`sluice-fakes` (2), and `sluice-conformance/tests/quarantine.rs` (7).

Group 9's claims are in Boom, each proposed by the apply stage, binding
sluice, with the sources the tasks give:

- `a-runners-own-figures-are-shown-and-never-read@a4bbe8eb7a5d`, a
  proposed version amending `15463dbdf7a0`, sourced on
  `a-flaky-test-is-quarantined-by-the-gate-and-keeps-running@5fbb3f7f0039`
  (entry 5113);
- `a-tasks-test-report-is-the-junit-file-it-declares-among-its-outputs@e4eee825d794`
  (decision 1, entry 5114);
- `a-repository-has-one-quarantine-list-gated-by-its-default-branch@6394e00b9ced`
  (decisions 4 and 6, entry 5115);
- `a-failed-result-is-passed-over-only-where-each-failed-test-is-quarantined@388b836bf1c8`
  (decision 7, entry 5116);
- `a-quarantined-test-is-released-after-its-passes-in-a-row-on-the-default-branch@c51d60b3d483`
  (decision 8, entry 5117).

Each of the last four names both
`a-flaky-test-is-quarantined-by-the-gate-and-keeps-running@5fbb3f7f0039`
and `a-quarantined-test-runs-and-reports-and-fails-no-required-check@658bf90823a0`
among its sources. None is accepted yet; that is the person's act.

## The specs against the work

### test-quarantine

- **A task's report is the JUnit file it declares as an output.**
  `query_tasks` keeps each `outputFiles` key ending in `.xml` and never
  reads `outputGlobs` (`crates/sluice/src/profiles/moon.rs`). Once a moon
  run ends, `Moon::tests` reads each ran task's reports in the place,
  skipping a file last modified before the run's start and leaving a
  replay and a task with no report with none; it is called for the run's
  tasks and dependencies under the moon runner alone
  (`crates/sluice/src/profiles/checks.rs`), so the `command` runner reads
  none. Held.
- **A report says which tests failed, were flaky or passed.**
  `crates/sluice/src/profiles/moon/junit.rs` names a case
  `<classname>::<name>`, or `<name>` where `classname` is empty or
  absent; `<failure>`/`<error>` fail, `<flakyFailure>`/`<flakyError>`
  without them are flaky, `<skipped>` is skipped, and any other passed.
  A test in two reports reads as its worst. Held.
- **A report that cannot be read leaves its task unread.** A file that
  does not parse, has another root, or names more than 100 failed tests
  gives `TaskTests::Unread { why }`, naming no test; the outcome stays
  the runner's. Held.
- **A result records its tests with its outcome.** `ResultLine::of`
  records the failed and flaky names, or `unread`, for a ran result and
  none for a replay (`crates/sluice-core/src/records.rs`); `RunResult`
  carries the same `tests`, filled by the pool's sign job and written
  into and read back from the signed statement
  (`crates/sluice/src/signing/statement.rs`, `job.rs`,
  `profiles/remote_refs.rs`). Held.
- **The quarantine table spells the list's gate.** `[quarantine]` takes
  `policy` (`auto` default), `approvers` and `passes_to_release` (20
  default), and refuses any other key, `require` included, naming it in
  `[quarantine]` (`crates/sluice-core/src/policy.rs`). The list's gate is
  read from the default branch's held revision (`Sluice::list_gate` in
  `step.rs`). Held. The table is read by hand from a map of its keys
  rather than through a closed `QuarantineForm` as task 5.1 words it;
  what the spec asks, each key and value refused by name, holds.
- **A flaky test is put on the list.** `quarantine::events`
  (`crates/sluice-core/src/quarantine.rs`) gives a `TestFlaky` for each
  flaky test of each counted ran result that the list holds neither
  flaky nor quarantined, naming task, branch and combination; a branch
  with no table gives nothing; a released test found flaky again is put
  back. The round counts only ran results its trusted executor or
  signer gives. Held.
- **Under auto a flaky test is quarantined at once.** Under `auto` each
  test found flaky in the commit, or held flaky, gets a
  `TestQuarantined` with no approver in the same commit. Held.
- **Under manual a flaky test waits for an approval.** Under `manual` an
  entry is quarantined only by approvers that `Approvals::approvers`
  gives for its entry and the gate counts (any member where `approvers`
  is empty); a failed read leaves it waiting, and the host binds
  `NoApprovals`, so every such test waits. Held.
- **A quarantined failure fails no required check.** Under
  `List::Read`, a counted ran fail whose recorded tests name at least one
  failed test, each quarantined for its task, reads as a pass of its key
  and the check names them in `Verdict::quarantined`; the result line
  keeps its fail (`crates/sluice-core/src/verdict.rs`). The landing's
  reading again counts it the same way (`unsigned_checks` in `step.rs`),
  and a session's run reads the list through `read_quarantine`
  (`session.rs`), which `sluice exec` says as
  `passed: <task> (quarantined: ...)` and exits as passed (`exec.rs`).
  `sluice exec` runs in the host process, whose binding holds the stores,
  so it reads the same list as the round. Held.
- **Every other failure counts.** A fail with no report, an unread
  report, no failed test named, or a failed test not quarantined for its
  task is not excused (`List::excuses`); a test found flaky and waiting
  is not in `List::Read`. An excused fail proves no replay, since the
  replay's proof reads the raw outcome. Held.
- **A list that cannot be read lets each failure count.** A list read
  that fails gives `List::Unread(why)`, which excuses nothing and, where
  a check failed, sets `quarantine_unread`; the round logs
  `QuarantineUnread`. A branch with no table reads `List::Off`. Held.
- **A quarantined test keeps running and reporting.** Nothing filters a
  target or passes a skip to the runner; for each quarantined test of
  each ran task the commit records a `QuarantinedTestRan`, `absent` where
  the report does not hold it, naming branch and combination. Held.
- **A quarantined test is released after its passes.** On the default
  branch a pass adds one, a fail or flake sets 0 and `absent` leaves the
  count; a `TestReleased` follows once the count reaches
  `passes_to_release`. The store's materializer counts the same way
  (`crates/sluice-store/src/tables.rs`). Held.
- **Status shows the list.** `Sluice::quarantine_view` (`ops.rs`) lists
  each row with task and state, each manual wait, and a list with no
  gate; `sluice status` says each wait through `words::quarantine_wait`,
  with `<who>` from the helper that a submission's wait uses, and
  `--json` gives `quarantine`. Held.

### drive-store

- **Version 6 holds the quarantine's events.** `schema/v6/` holds the four
  events, each with `x-permission` `sluice.quarantine` and the required
  fields the spec lists; no file of `schema/v1/` to `schema/v5/` and no
  line of `events/v1.rs` to `v5.rs` changed against the base. `SPOKEN`
  still names 1 to 5, as design.md decision 4 has it. Held.
- **The quarantine's events go to the drive that registers the
  repository.** `StoreQuarantine::store_drive` takes the drive whose
  `host.toml` registers the repository, else `local`, and reads that
  store alone (`crates/sluice-store/src/quarantine.rs`); a failed commit
  is said on the host's log naming the store and the round goes on
  (`commit_to_list` in `step.rs`). Held.
- **The store keeps a row of each test on a list** and **counts a
  quarantined test's passes toward its release.** The `quarantine` table
  and its four materializers in `tables.rs`, a released test found again
  `flaky` with 0 passes, and `toward_release` false leaving the passes.
  Held.

### verdict-report

- **A check that passed over quarantined failures says so.** The round
  logs `Quarantined` for each check passed over; `verdict_view` gives the
  check passed with `quarantined`; `sluice wait` and `sluice status <n>`
  say `passed: <task> (quarantined: ...)`, and `--json` gives
  `quarantined` on the check. Held.
- **A verdict that could not read the list says so.** `sluice wait` and
  `sluice status <n>` say `quarantine list not read: <why>`, and
  `--json` gives `quarantine_unread`. Held.

## Outcome

The gate's checks pass, OpenSpec reads every task done and the change
valid, and the work meets each requirement and scenario of its three
specs. The change is archived.
