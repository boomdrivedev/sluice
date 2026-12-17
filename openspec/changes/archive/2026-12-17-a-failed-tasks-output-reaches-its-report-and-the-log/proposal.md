# Proposal

## Why

On 2026-12-17, timber's pool runs `pool/forge/73` and `pool/forge/74`
(GitHub Actions runs 50089070585 and 50089085678 on
`boomdrivedev/timber`, under a sluice build of a70d071) each failed one
task, `cli:dist-aarch64-linux` and `cli:dist-x86_64-linux`, with
`outcome: fail` after 112 to 114 ms. Nobody could tell why:

- `sluice job run` printed only `0 passed, 1 failed, 0 without a result;
  its report is in …/out/report.json` in the job's log.
- The `sluice-run` artifact's `report.json` held the task's key, outcome,
  source, time and tries, and its `proof/` only the task's hashed inputs.
- `sluice wait` named the failed check and nothing of where its output
  was.

A host's run keeps what a failed check printed and names it where a wait
does
(`a-failed-checks-output-is-kept-for-the-last-twenty-failed-combinations@6bd9c49fb96a`).
A pool's run ran on a machine that is gone once its job ends, and its run
job handed over no output at all, so the claim's "a status that names a
failed check and no place that holds its output" held for every check a
pool ran. boomdrive-design ruled it a sluice defect, and is proposing a
whole-system invariant for it: every failure a tool reports carries its
cause.

## What Changes

- The run's report that a pool's run job hands its sign job,
  `report.json`, keeps under `output`, for each task that failed or ended
  with no result, its exit code or the signal that ended it where the
  runner gives one, and the end of what it printed: its last 200 lines,
  at most 64 KiB of them. A task that passed keeps none.
- Before the report keeps it, each secret of the run's environment, by
  its variable's name, and each text shaped as a secret is replaced with
  `[redacted]`, as sluice does for output it posts on a pull request.
- `sluice job run` prints each such task after its count: its name, how
  the run read it, its exit, and the lines it printed last, each after
  `  | `, so the job's log shows why, on GitHub, CodeBuild or a host.
- `sluice wait` and `sluice status <id>` name, for a failed check a
  pool's job ran, the job whose log and report hold its output:
  `log of <check>: in the log of pool/<pool>/<n>'s run job, and in its
  report.json`. The pull request's report names the same, in its comment
  and in the check's own text.
- `output` is a field no older sluice knows, which it leaves out: deneb's
  0.133.0 reads the report as before. The sign job signs nothing of it.

## Capabilities

### Modified Capabilities

- `failed-output`: a pool's run keeps each failed task's output in its
  report and prints it in the job's log, with no secret, and a wait names
  the job that holds it.

## Out of scope

- Keeping a pool's failed output on the branch's remote, under
  `refs/sluice/logs/<branch>/`, as a host's run keeps its own there. The
  sign job would push the tails it reads from the report, and the records
  would name where, which changes what a branch's records hold; it waits
  on a change of its own. Until then the job's log and its `sluice-run`
  artifact hold the output for as long as the forge keeps them.
- Any change to the records, the signed statement or a store's schema:
  none of them holds the output.
- The whole-system invariant that every failure a tool reports carries
  its cause, which boomdrive-design proposes to Boom.
