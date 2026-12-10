# Proposal

## Why

`a-failed-checks-output-is-kept-for-the-last-twenty-failed-combinations`
holds that what a failed check printed is kept, so a person reads why it
failed from where a wait or a status names it, and never goes with its
checkout. sluice keeps it only for a run that ended on its own with a
check failed. A run the time limit ended with no test named keeps
nothing: `sluice wait` says `timed out` and names no output. A run read
failed after its executor stopped, or after the host process's stop or
restart ended it, keeps nothing either, and its output goes with its
checkout. Where a failed test printed nothing of its own, the run's
output is kept in its place, but where it did, the run's output, which
holds the runner's own lines around it, is kept nowhere.

## What Changes

- A run read failed keeps the run's own output, its last 64 KiB, beside
  what each failed check printed of its own, on the host that ran it
  before its checkout is released, and on the branch's remote where its
  records are there. A failed check that printed nothing of its own names
  the run's output as its log, as it does today.
- A run the time limit ended keeps its output whether or not it names a
  test that the limit ended, a `[tests] command` run's included.
- A run whose executor stopped before it reported, its supervisor gone or
  its group ended by the host process's stop or restart, keeps what it
  printed until it stopped once it is read failed, past the runs in a row
  with no outcome. A run whose directory is gone keeps nothing, and says
  so.
- `sluice wait` and `sluice status <id>` name where each failed run's
  output is kept, `log of the run`, beside each failed test's `log of`
  row. The submission's record gains `run_logs`, so `--json` and
  `sluice inbox --json` give it; no field is renamed or removed.
- A passed run keeps none, and a branch still keeps the output of its
  last twenty failed combinations alone.

Out of scope:

- A run whose claim another host lapsed: its output is on the host that
  held it, and the lapse forgets the run's checkout, so that host cannot
  tell which failed combination a checkout it releases on its return
  belonged to. It waits on a later change, not yet proposed, that keeps
  the checkout's name with the lapse.
- A pool's job that ended with no record already names its workflow run,
  where the forge keeps its log (`actions-pool`), and is unchanged.
- Reading the output that another host kept from this host, through
  `refs/sluice/logs` (`remote-records`), is unchanged; a status still
  names the path on the host that kept it.
- The notice the culprit's session is handed and the drive store's
  events carry no run output; no file of `schema/` changes.

## Capabilities

### New Capabilities

- `failed-output`: what a failed run keeps of what it printed, the run's
  output and each failed check's, whichever way the run ended, and where
  a wait or a status names it.

### Modified Capabilities

- `remote-records`: the output a failed combination pushes under
  `refs/sluice/logs/<branch>/<run>` holds the run's output beside each
  task's.

## Impact

- `crates/sluice-seams/src/lib.rs`: `Tests::logs` answers the run's
  output beside each task's, and nothing for a run whose directory is
  gone; `State::keep_logs` keeps both and says where each is.
- `crates/sluice/src/profiles/checks.rs`, `local_files.rs`,
  `remote_refs.rs`, `records.rs`, `crates/sluice/src/job.rs`,
  `crates/sluice-store/src/recorded.rs`, `crates/sluice-fakes/src/lib.rs`
  and the stubs in `crates/sluice-core/src/ops.rs`: the seams' new shape.
- `crates/sluice-core/src/step.rs`: a run read failed keeps its output
  when it timed out with no test named, and when it was lost past the
  bound; `crates/sluice-core/src/records.rs`: `run_logs` on a candidate
  and a submission.
- `crates/sluice/src/lib.rs`: `sluice wait` and `sluice status <id>` say
  `log of the run`.
- `site/src/content/docs/reference/state.md`,
  `site/src/content/docs/guides/walkthrough.md` and
  `site/src/content/docs/reference/commands.md`: the run's output beside
  each test's.
