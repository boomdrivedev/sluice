## Context

A host's run keeps what a failed check printed. The round asks the check
seam for the run's output and each failed task's own (`Tests::logs`),
keeps them under `.logs/<branch>/`, and on a branch whose records are on
its remote under `refs/sluice/logs/<branch>/`, and names the kept file in
the submission's `failed[].log`, which `sluice wait` prints
(`a-failed-checks-output-is-kept-for-the-last-twenty-failed-combinations@6bd9c49fb96a`).

A pool's run takes another path. `sluice job run`, in the run job, reads
the run's report from the check seam (`Tests::progress`) and writes it as
`report.json` for the sign job, which signs the keys the combination's
tree bears out and records the run's end
(`a-launched-run-runs-in-one-job-and-is-signed-in-another@f2ca38c4e15a`).
No round reads that run's folder, which is gone with the job's machine,
so nothing of what a check printed reached the report, the job's log, the
records or a wait.

## Goals / Non-Goals

**Goals:**

- A pool's failed task's cause reaches the run's report and the job's
  log, bounded, with its exit.
- Where sluice shows a failed verdict of a pool's run, `sluice wait`,
  `sluice status <id>` and the pull request's report, the cause is
  reachable: where to read it.
- No secret of the task's environment reaches the report or the log
  (`no-tool-repeats-a-secret-or-a-private-name@433b1dd18c29`).
- A report an older sluice reads, deneb's 0.133.0 among them, reads as
  before.

**Non-Goals:**

- Keeping a pool's output on the branch's remote. It changes what the
  records hold, and waits on its own change (proposal, out of scope).
- Reading the output for anything: it is shown, never read as an
  outcome (`a-runners-own-figures-are-shown-and-never-read@a4bbe8eb7a5d`).

## Decisions

### 1. The output is a field of the run's report, and of nothing else

`RunReport` gains `output`, a list of `TaskOutput`: the task, its `exit`
or `signal`, its `tail`, and whether the tail was `cut` from a longer
output or is the run's own output (`run_output`). It is a list beside
`tasks`, not a field of each `TaskResult`, because a check left without a
result, in `missing` or `not_run`, has no `TaskResult` and still has a
cause to show.

The check profile fills it when it reads a finished run
(`Checks::progress`), from the run's own files, so every reader of a
finished run's report gets it: `sluice job run` writes it to
`report.json`, and a host's round and `sluice exec` read it and use
nothing of it yet. The sign job signs no part of it: the signed statement
holds keys, outcomes and the executor's claims alone, and the records
hold nothing of it.

`report.json` is a file a run job hands its sign job, with no schema
version, in no store and in no schema set. The field is
`#[serde(default, skip_serializing_if = "Vec::is_empty")]`, and
`RunReport` has never denied unknown fields, so 0.133.0 reads a report
that holds it, leaving it out, and this sluice reads one written before
it with none. A report where every task passed has no `output` key, as
before. No record, statement or store event changes, so no versioned
schema does (`a-released-schema-version-only-grows@7420e75352dd`).

Path not taken: the tail in the signed statement, so a run's record on
the signer's ref carried it. A statement is read on every host and kept
forever, and the output is neither proof nor needed to judge; it would
also make the statement's size follow what a check printed.

### 2. The bound is the last 200 lines, at most 64 KiB of them

The tail is the task's last 200 lines; where those exceed 64 KiB, the
last 64 KiB of them, from the start of a line that starts within them,
else from a character's start.

64 KiB is the most of one task's output a host keeps (`LOG_LIMIT`, and the
claim's "at most 64 KiB for each task"), so a pool's report never keeps
more of a task than a host does. 200 lines holds what a failure's cause
usually is, a compiler's error, a test's assertion with its diff, or a
panic with its backtrace, and is what a person reads in a job's log
without paging. Lines bound what a person reads, and bytes bound what the
report and the log carry when a task prints a few very long lines; the
lesser of the two keeps both small. A report of many failed tasks keeps
each one's own tail.

### 3. The tail is the output as the runner kept it

The tail is read as `Tests::logs` reads a host's. A moon task's is its
own output, moon's `stdout.log` then `stderr.log` of it, or, where the
task printed nothing of its own that moon kept, the run's own output,
marked `run_output`. A `[tests] command` run's one task is its command,
so the run's output is its own; the run's supervisor writes the
command's two streams to one file, so its tail has them in the order
they came. A command the time limit ended has no result and keeps its
tail too, as a moon task the limit cut off does. moon captures a task's two streams apart and
keeps them in two files, so a moon task's tail is its stdout then its
stderr, as moon kept them: their order across the two is moon's, and
sluice cannot restore it. Where moon kept nothing, as for a task that
failed before it started, the run's own output holds moon's own words of
why, in the order they came.

### 4. The exit is the runner's

A moon task's `exit` is the code moon's run report gives for its last
`task-execution`. moon reports no signal, so `signal` stays empty for a
moon task. A `[tests] command` run's task takes the command's exit code
or the signal that ended it, as the supervisor's `result.json` records
them. A check left without a result, or one the run did not judge, has
the exit its runner gave it, often none.

### 5. Secrets are replaced before the tail is cut, and the log adds the forge's masks

Before it is cut, the end of what the task printed is passed through the
scrub sluice already uses for a failed check's output posted on a pull
request (`crate::scrub::Scrub`): the value of each variable of the run's
environment whose name says it is secret (`TOKEN`, `SECRET`, `KEY`,
`PASS`, `AUTH`, `CREDENTIAL`, `HEADERS`), at least 8 characters long, and
each text shaped as a secret, a GitHub token, an AWS key, a Slack token,
an Anthropic key, a JWT, a bearer token or a private key, becomes
`[redacted]`. The environment is the run's request's, the whole
environment the command and every task it runs started with. The scrub
reads 16 × 64 KiB of the end before the tail is cut from it, so a secret
is replaced whole and no part of one is left at the tail's start.

The report and the printed log carry the same scrubbed tail. On GitHub,
the runner also masks each secret the workflow names, and each value
added with `add-mask`, in everything the job prints, so the job's log
has both. `report.json`, an artifact, has only sluice's scrub, which
lowers the chance a secret leaves and does not rule it out, as its own
module says; the run job holds no secret of sluice's, and a task's
environment holds only what the job's own steps give it.

Each printed line goes after `  | `, so no line a task printed starts a
line of the job's log, and the runner reads none as a `::` command. The
combination's code already runs in that job, so a command it printed
would gain it nothing it lacks.

### 6. A wait names the job, from what the records already hold

A pool's job reports its results as its claim, `pool/<pool>/<n>`, the
host its result lines name. Where a submission's failed check has no
`log`, and its row on the combination names a pool's claim as its host,
`sluice wait` and `sluice status <id>` print
`log of <check>: in the log of pool/<pool>/<n>'s run job, and in its
report.json`, and the pull request's report names the same, in a list
after its kept logs and in the check's own text. sluice's GitHub workflow
names each run `sluice <claim>`, so the claim finds it among the
repository's runs. Nothing new is written to the records: the words are
drawn from the result lines a wait already reads.

The words name no forge, since a CodeBuild pool's job holds the same log
and report under the same claim
(`sluices-pages-and-output-name-nothing-of-ours@3edc768090cf`).

## Risks / Trade-offs

- [The job's log and artifact last only as long as the forge keeps them,
  90 days by default on GitHub] → the remote's logs ref is the follow-up
  the proposal names.
- [A secret whose variable's name does not say it is one, and whose text
  has no secret's shape, is not replaced] → the same limit as the pull
  request's output and telemetry; on GitHub the runner's masks still apply
  to the log.
- [A host's round now reads the failed tasks' logs twice, once for the
  report and once to keep them] → only for a run that failed, from files
  already on the host.
