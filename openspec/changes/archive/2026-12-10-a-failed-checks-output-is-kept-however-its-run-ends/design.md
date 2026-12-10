# Design

## Context

See proposal.md for why. This change builds
`a-failed-checks-output-is-kept-for-the-last-twenty-failed-combinations@6bd9c49fb96a`
for every way a run ends, with
`a-run-past-its-time-limit-ends-and-reads-as-failed@9f52ad8b327d`,
`a-run-whose-executor-stopped-has-no-outcome@3f5937285e61`,
`a-candidate-with-no-outcome-in-runs-in-a-row-reads-not-passed@639a26718cf8`
and `sluices-runs-end-with-its-host-process@8c04415934c9`. It makes no new
rule and proposes no claim.

sluice is the one tool of the family that keeps a check's output. Flume's
stages and the plugins read it only through `sluice wait`, `sluice status`
and their `--json`, so no other tool changes.

Where it stands on the bolt's base:

- `Sluice::finish_run` (`crates/sluice-core/src/step.rs`) keeps output only
  where `!v.passed && !v.failed.is_empty()`. A run the time limit ended
  names, in `v.failed`, each moon test the limit cut off; a `[tests]
  command` run, and a moon run the limit ended with no test running, name
  none, so nothing is kept and `sluice wait` prints `timed out` alone.
- `Tests::logs` (`crates/sluice/src/profiles/checks.rs`) answers, for each
  task asked, moon's own log of it or else the run's `out.log`, its last
  64 KiB (`log_tail`). The run's output is never kept beside a task's own.
  It reads the run's `request.json` with `?`, so a run whose folder is gone
  fails the round that asks.
- A run this host holds that it reads `Progress::Lost` (its supervisor
  gone, or its group ended by the host process's stop or restart) ends in
  `lapsed_end`. Under `NOT_RUN_BOUND` it has no outcome; past it,
  `count_not_run` names each check failed with `log: None`, the candidate
  is blamed, and `Sluice::perform_closes` releases its checkout, the run's
  `out.log` with it.
- `State::keep_logs` (`local_files.rs`, `remote_refs.rs`) writes one
  `<task>.log` per task in `.logs/<branch>/<candidate>/` and under
  `refs/sluice/logs/<branch>/<candidate>`, and keeps the last `KEPT_LOGS`
  candidates' folders.
- A wait's `report` (`crates/sluice/src/lib.rs`) prints a blamed
  submission's `log of` rows. `sluice status <id>` prints the submission's
  queue row and no `log of` row; only its `--json` names the logs.

## Goals / Non-Goals

**Goals:**

- One place in the core decides that a run's output is kept: when the
  run's end reads failed, whatever ended it.
- The run's output is kept once per failed run, as `run.out`, and a test
  with no output of its own points at it instead of a second copy.
- A record names where the run's output is, or that it was gone.

**Non-Goals:**

- Another host's lapsed claim. The lapse writes `place: None` on the run
  and keeps no checkout name, so the holder's `release_left`, on its
  return, cannot tell which blamed combination a checkout it releases
  belonged to. Until a later change keeps the checkout's name with the
  lapse, that run's output still goes with its checkout, a departure from
  `a-failed-checks-output-is-kept-for-the-last-twenty-failed-combinations`
  this change leaves standing.
- A non-lead host's own lost run (`Progress::Lost` in the round over this
  host's claims) ends with no outcome and is never read failed there, so it
  keeps nothing, as the claim asks of a run with no failed check.
- A pool's run job: `job.rs` holds no state, and a lost job names its
  workflow run already.
- Reading another host's kept output through `refs/sluice/logs`. A status
  names the path on the host that kept it, as today.
- The outbox's `DecidedRecord::Failed`, the notice and the drive store's
  events. No file of `schema/` changes.

## Decisions

### The run's output and each task's travel together

`Tests::logs(run, tasks)` answers a `RunLogs { run: Option<String>, tasks:
Vec<TaskLog> }` in `crates/sluice-seams/src/lib.rs`: `run` the end of the
run's `out.log`, `None` where the run's folder or its request is gone;
`tasks` only the tasks of `tasks` that printed something of their own
(moon's log of the task). A run whose folder is gone answers `RunLogs {
run: None, tasks: [] }`, never an error.

`State::keep_logs(branch, candidate, &RunLogs) -> Result<RunLogs>` keeps
both and answers where each is, in the same shape. `local_files` writes
`run.out` beside each `<task>.log` and prunes as before; `remote_refs`
pushes `run.out` in the same commit; `records.rs`, `recorded.rs` and
`job.rs` pass the new shape through; the fakes keep `run.out` at
`logs/<branch>/<candidate>/run.out`.

Alternatives: a run's output kept as a pseudo-task in `Vec<TaskLog>` would
put a name that is no test into `failed` and every reader of it; a second
seam call for the run's output would let a caller keep one without the
other. `run.out` is a name no `<task>.log` can take, whatever a `[tests]
command` names its checks.

### A failed test with nothing of its own names `run.out`

The core gives each failed test its own kept file where `tasks` holds one,
and otherwise the kept `run.out`. A `[tests] command` test's `log` now
names `run.out` in place of `<test>.log`; the field and its meaning, where
what it printed is kept, are the same, as the inbox's contract asks.

### One keeping step, after the end reads failed

`finish_run` keeps where `!v.passed && (v.timed_out || !v.failed.is_empty())`,
so a timed-out run keeps its output whether or not it names a test. The
lead's `Progress::Lost` branch for a run this host holds learns from
`lapsed_end` whether the bound named its checks failed, and keeps then,
before `end_run`, while the run's place is still on it and so before
`perform_closes` releases the checkout. Both call one helper on `Sluice`
that asks `Tests::logs`, calls `State::keep_logs`, sets each failed task's
`log` and pushes the run's `RunLog` onto the candidate. The lapse of
another host's claim calls nothing.

The helper's key stays as today: the candidate's id, with `-<system>`
where the candidate has more than one run.

### `run_logs` on the candidate and the submission

`crates/sluice-core/src/records.rs` gains `RunLog { system:
Option<String>, log: Option<String> }`, and `Candidate` and `Submission`
gain `run_logs: Vec<RunLog>`, `serde(default)` and skipped when empty, so
records written before read as having none. `log: None` says the run's
output was gone. `blame` copies the candidate's `run_logs` to the
submission beside `failed`, and wherever a submission's `failed` is
cleared for a new attempt its `run_logs` is cleared too.

### What a wait and a status print

`crates/sluice/src/words.rs` gains the two lines, `log of the run[ on
<system>]: <file>` and `no log of the run[ on <system>]: what it printed
was gone before sluice read it`. One function in
`crates/sluice/src/lib.rs` prints a blamed submission's `log of` rows and
then one of these lines per `run_logs` element. A wait's `report` and
`sluice status <id>` both call it, the status after the submission's
queue row, so a status names where what failed printed is kept as a wait
does. `--json` gives `run_logs` as the record holds it.

Alternative: `sluice status <id>` printing nothing more, and naming the
run's output only under `--json`, would leave a person who reads a
status without the file that says why, which the claim asks a status to
name.

### Telemetry is unchanged

The `OUTPUT` event stays one per failed task, carrying what that task
printed: its own, or the run's where it has none, as before.

## Risks / Trade-offs

- [A folder per failed run grows by one file] → The folder count stays at
  `KEPT_LOGS`, and `run.out` holds at most 64 KiB.
- [The remote push now carries a blob where a `[tests] command` run pushed
  one before] → It is the same blob under another name, so the push is no
  larger.
- [A lost run's `out.log` may end mid-line] → It is kept as it stands,
  `log_tail` read lossily as UTF-8, as every kept output is.
- [A plugin that reads `log of` rows meets `log of the run`] → The herdr
  and Claude Code plugins read the rows as links to a file, which
  `run.out` is.

## Migration Plan

None. Records without `run_logs` read as before, and folders kept before
the change are pruned with the rest.
