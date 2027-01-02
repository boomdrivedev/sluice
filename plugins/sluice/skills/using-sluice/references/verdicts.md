# Verdicts, culprits and conflicts

## Submission states

| state | meaning |
|---|---|
| `queued` | in the queue, not under test |
| `waiting` | an `--after` submission is neither landed nor ahead of it, or a hold on a check keeps it (below) |
| `testing` | in a combination under test |
| `passed` | its combination passed; it lands next |
| `landing` | its landing is written and the branch is being moved |
| `landed` | on the branch; `landed_as` is the landing commit |
| `failed` | blamed for a failure |
| `conflict` | does not merge with what is ahead of it |
| `withdrawn` | taken out, by its agent, a planner, the operator or a resubmission |
| `refused` | the forge refused its landing, for a rule of its own: held with the forge's words, and pushed again at each round until the forge takes it |

`failed` and `conflict` are out of the queue until you submit again.
These ten are all the states there are: `sluice wait --json` and
`sluice status <id> --json` give one of them as `state`, and none is
renamed, removed or added under `sluice/submission@1`. Decided means
`landed`, `failed`, `conflict` or `withdrawn`.

## A landing the forge refused

A forge can refuse a landing for a rule of its own, such as push
protection finding what looks like a secret. sluice holds the landing
with the forge's words, and a wait on any of its submissions ends with
exit `6`, saying the forge refused it, in the forge's words. Each round
of the branch pushes the held landing again, once a minute at most, so
it lands as it is once the forge's rule allows it, with no step of
yours. When the forge refused it for what your work holds, fix that in
your worktree and submit again: the new submission takes the held one
out, and the rest of the landing goes back to the queue. `sluice
withdraw <id>` takes it out too. `sluice status <id>` shows the forge's
newest words.

## A check that holds the branch

A check's key can name a file that the combination does not have as the
check read it. Nobody's work is at fault, so sluice blames nobody and
holds the branch on that check. Each submission the hold keeps is
`waiting`, and so is one queued after it. A failure in the same run is
reported first, and then the branch does not hold for that run.

Its session is told once: `[sluice] #12 waits on main, and nobody is
blamed: ...`, naming the check and the file. The notice asks for no
change to your work: do not edit, withdraw or resubmit for it. It is no
outcome either, so keep your `sluice wait`, or look in `sluice inbox`
later. Confirm the notice with the `sluice confirm` it ends with.

The hold ends once a revision of the branch changes the check's inputs,
and your submission is then tested again with no step of yours. `sluice
status <branch>` shows the hold while it stands.

## Reading a failure

```
failed: tests:t-batch-cards
  on feature/x + #12 + #13 (e20a6f9)
  #12 passed on its own, so the failure is from this submission
  log of tests:t-batch-cards: ~/.local/state/sluice/host/files/5c0e97aa…d1.d/tests:t-batch-cards.log
  log of the run: ~/.local/state/sluice/host/files/5c0e97aa…d1.d/run.out
the agent working in batch-review fixes it there and submits again
```

- sluice blames one submission, and only after every combination ahead of it
  has a result. If the combination ahead passed, the failure is yours.
- `on <combination>`: the exact revision tested, the branch plus every
  submission ahead plus yours. A failure may come from an interaction with
  work ahead of you that passes alone.
- The log is on the host, under
  `~/.local/state/sluice/host/files/`, in one folder for each failed run.
  The last 20 failed combinations of a branch keep their logs.
- `log of the run`: `run.out`, what the whole run printed, the task
  runner's own lines around each test included, kept beside each test's
  own log. Open it when a test's own log doesn't say why. A test that
  printed nothing of its own, as a `[tests] command`'s does, has it as its
  log. `log of the run on <system>` names one for each system a run failed
  on.
- `no log of the run: what it printed was gone before sluice read it`:
  the run's folder was removed before sluice kept its output, as can
  happen after its executor stopped. The submission is blamed all the
  same; reproduce it with `sluice exec <branch> -- <command>`.
- `timed out`: the run hit the branch's `timeout`. Tests that ended before
  it keep their results. A test still running then is named, with its log,
  and nothing is recorded under its key:

  ```
  timed out: scripts/ci:test was running when the time limit ended the run
    on feature/x + #33 (990de53)
    log of scripts/ci:test: ~/.local/state/sluice/host/files/5c0e97aa…d1.d/scripts_ci:test.0.log
    log of the run: ~/.local/state/sluice/host/files/5c0e97aa…d1.d/run.out
  nothing was recorded for scripts/ci:test: if the host was slow, the agent working in ci submits the same head again; if scripts/ci:test never ends, it fixes it there and submits again
  ```

  Read the log. A test that stopped printing is waiting on something that
  never exits; a test still making progress on a busy host only needs the
  same head submitted again.
- `failed by <task>, a task it depends on`: the task runner skipped a
  required test because a task it depends on ran and failed. That task is
  listed under `failed:` with its log, and the test itself never ran, so it
  has no log and is never `not run`. Read the task's log and fix the task:

  ```
  failed: api:integration
    root:integration failed by api:integration, a task it depends on
    on feature/x + #14 (e20a6f9)
    log of api:integration: ~/.local/state/sluice/host/files/5c0e97aa…d1.d/api:integration.log
  the agent working in cards fixes it there and submits again
  ```

  The task's fail is recorded under its own key, with its `hash`, and a
  flake of it is weighed there; nothing is recorded under the test's.
- A test with no result (skipped for another reason, never reached, or
  ended by the time limit) counts as failed and has no `hash` and no
  `failed_by`. One that never started has no log either.

From JSON:

```sh
sluice status 13 --json | jq '{state, result, tested, failed}'
```

`tested.combination` is the revision, `tested.submissions` who was in it,
`failed[].task` and `failed[].log` the tests and their logs, and
`run_logs[].log` where what each failed run printed is kept. A task a
required test depends on that failed it is in `failed[]` with its `hash`
and `log`; the test it failed has `failed_by`, naming the task, and no
`hash`:

```json
[ { "task": "api:integration", "hash": "8c41a0e7d2",
    "log": "~/.local/state/sluice/host/files/5c0e97aa…d1.d/api:integration.log" },
  { "task": "root:integration", "failed_by": ["api:integration"] } ]
```

### A check passed over a quarantined test

On a branch whose policy has a `[quarantine]` table, a failed check whose
report names only quarantined tests among its failed tests passes, and
names them. Its result keeps its fail, and each quarantined test keeps
running and reporting in every run:

```
passed: app:test (quarantined: app::cli::a_refund_is_refused)
```

`--json` gives the check passed with `quarantined` holding its tests. A
check whose report names a failed test that is not quarantined, or no
failed test at all, fails as any check does. A test found flaky that waits
for an approval is not quarantined yet.

Where sluice could not read the list, each failure counts, and the report
says why:

```
failed: app:test
quarantine list not read: this process keeps no store
```

`--json` gives the why as `quarantine_unread`. `sluice status` of the
branch lists each test on the list with its task and state, and each that
waits for an approval of its quarantine.

## Tests a host cannot run as the policy asks

A host takes none of a branch's combinations when its executor cannot
hold the limits the branch's policy states (its `[executor] kind`,
`memory` or `network`), or, on a branch whose policy says `[executor]
docker = true`, when no container engine answers there. It leaves them
for a host that can, and nothing of them runs or is recorded there.
`sluice status` and `sluice wait` say what a combination waits for, and
`--json` carries it as `waiting`:

```
testing feature/x + #12 · 3m10s of 30m · waiting for a host that can run its tests as its policy asks: build-box: no container engine answers: no socket at /var/run/docker.sock
```

A limit reads the same way, in the executor's words:

```
testing feature/x + #12 · 3m10s of 30m · waiting for a host that can run its tests as its policy asks: mac-box: [executor] memory = 8589934592 bytes: the sandbox executor on macOS cannot hold a memory limit
```

So does a host that cannot keep its own credentials from a test, which runs
nothing until it can. `sluice exec` refuses there with the same words. Ask
the person who keeps the host to install what they name:

```
testing feature/x + #12 · 3m10s of 30m · waiting for a host that can run its tests as its policy asks: build-box: this computer cannot keep its credentials from the checks, so it runs none: `bwrap` is missing from sluice's PATH; the system's package `bubblewrap` installs it, and sluice's NixOS module does
```

Where that host is the only one that may run the tests, no waiting helps:
the wait ends with exit `6`, and the submission stays in the queue and
lands once the host is mended. Don't submit it again:

```
held: no host can run its tests as its policy asks, and no wait ends that: build-box: this computer cannot keep its credentials from the checks, so it runs none: …
submission 12 stays in the queue: sluice wait 12 follows it once a host can, and sluice withdraw 12 takes it out
```

So does a wait on a limit that the only host cannot hold. A host that is
full or whose container engine does not answer is waited for.

When no host takes it before the branch's `timeout`, the combination is not
passed, and each test says why:

```
timed out
not run: cli:tools
  cli:tools could not run: no host that could run its tests as its policy asks took them: build-box: no container engine answers: no socket at /var/run/docker.sock
```

Start the engine where sluice runs, as the user it runs as, or serve the
branch from a host whose executor holds its limits, then submit again. A
test that did not pass, after which the engine no longer answers, has no
result: nothing is recorded under its key, nobody is blamed, and the
combination is tested again. A test that passed keeps its result.

```
could not run: cli:tools: after the run, no container engine answers: /var/run/docker.sock refused the connection
```

What a test prints is never read as the engine gone: a test that says it
cannot reach the daemon while the engine still answers is recorded as
failed.

## A test the sandbox refused something

On a branch whose `[executor] kind = "sandbox"`, a test that fails in a
run the sandbox refused something is a fail: it's recorded under its key
and blamed, as any fail is. sluice reads what the sandbox refused from
its own report of the run, never from what the test printed, and says it
beside the fail:

```
sluice's sandbox refused the run network-outbound /private/var/run/mDNSResponder (a name lookup, by bun)
```

The refusal may be the cause, or only beside it. Here a test looked up a
name under `network = "localhost"`, which refuses every lookup. When the
refusal is what failed the test, the cure is the branch's policy (a wider
`network`), the host's `[[caches]]` (a folder the test must write,
declared for every run), or the test (one that needs nothing the sandbox
refuses). When sluice can't read what the sandbox refused a run, it says
so beside the fail:

```
sluice could not read what its sandbox refused the run: log: exited 1 before it was ready
```

On macOS, a test that reached for a credential of the computer is told so
under either executor, by the credential's name alone:

```
the run reached for a credential of this computer, which no check is given: the keys of ssh (by git); a check that needs one gets its own, made for it and only to read, by [[credentials.give]] in the computer's settings
```

A test that ran `sudo` or `su`, or asked the system for administrator
rights, is told so too:

```
the run asked for another user's rights (by bash): a check runs without administrator rights
```

Have it work without root. What needs root belongs to the host's own setup.

A test that connected to a server's socket is told which, and the way to it:

```
sluice's sandbox refused the run network-outbound /private/tmp/db/s (by psql); what lets a check reach it is the line `socket = "/private/tmp/db/s"`, in a [[caches]] of the computer's settings whose `dir` a check may write; a container engine's is given by `docker = true` in [executor] once the branch holds that line: a submission that adds it is tested without it
the run asked for a socket in ~/.config/tool (by tool), which the computer's settings keep from every check: only the person who keeps them opens it, by taking it out of [credentials] deny
the run asked sluice's host process at /private/tmp/sluice-501/host-0123456789.sock (by sluice): no check reaches it and no setting gives it, so run that command outside the run
```

Have the test start a server of its own in `SLUICE_TMP`, or ask the person
who keeps the host for the setting. Run sluice's own commands outside the
run: git works inside one.

The cure is the test: have it make a key of its own, or work without one.
Never move a credential to where the test can read it. If the test truly
needs one that reads, ask the person who keeps the host for a
`[[credentials.give]]` in the host's own settings.

## A failure that is not your code

A test can fail because of the host: docker down, a full disk, a slow
program start, a port held by a stray process. Check the host before you
touch code or resubmit.

A test that needs something on the host, a container engine, a database
or a stack, starts it and waits for it within the branch's timeout. A
repository tells sluice, in `[tests]`, how such a test says it could not:

- `not_run`: exits by which a test says it could not run here, such as
  `[77]`.

A test that could not run has no result. Nothing is recorded under its key,
the combination is tested again, and nobody is blamed:

```
could not run: cli:tools: exited 77, which [tests] not_run names: it could not run here
nothing was recorded for a test that could not run: once the host can run it, run again
```

When a combination's tests could not run three runs in a row, its newest
submission is blamed, and each test is named with why:

```
not run: cli:tools
  cli:tools could not run: exited 77, which [tests] not_run names: it could not run here
the host could not run cli:tools: once it can, the agent working in tools submits again
```

Tests that could not be started are the queue's own fault, never a
submission's. The checkout could not be made, `[tests] toolchain` or the
task runner's setup failed, or the executor turned down a limit the
branch's policy states. Nothing runs and nothing is recorded: the
checkout is released, and any host, this one included, may take the
combination again. Such a run counts toward no runs in a row, so however
often it is tried nobody is blamed and no session is told. The
submissions wait, and `sluice status <branch>` names the host or pool, its
system where the policy names one, the step that failed, its words and
the next try:

```
could not start: 5 runs of main on pool/forge (linux-x64) since 2026-12-23T12:37:10Z, its equip failing, so nobody is blamed and its submissions wait to be tried again at 2026-12-23T13:20:00Z: proto install: could not be run: No such file or directory
could not start: 4 runs of main on build-1 since 2026-12-05T10:00:00Z, its equip failing, so nobody is blamed and its submissions wait to be tried again: toolchain: devenv print-dev-env exited 1: error: flake.lock is not up to date
```

`sluice status <id>` and `sluice wait` name the same line for a submission
that waits for it. Your submission waits with no act of yours: don't
withdraw it or submit it again. The host or pool tries again at the time
the line gives, one to thirty minutes apart, and `sluice wait` goes on
until then.

The cure is the host's or the branch's, so tell the user what the words
name: a tool the host lacks, a full disk, or a toolchain the branch no
longer builds. A submission whose own work breaks the toolchain waits
there too, until it is withdrawn.

sluice tells these apart on its own and records nothing for them: a run
that never started, a `not_run` exit, a test the time limit ended, and,
on a branch with `docker = true`, a test that did not pass after which the
container engine no longer answers. A host failure none of them catches is recorded like any fail, under the
test's key. A later pass on the same key then makes the
test read as flaky, and on a branch with `flaky = "fail"` the same head
fails each time it is submitted:

```
failed: checks:macbook-pro (flaky)
  on main + #63 (a557c99)
  checks:macbook-pro passed in this run and failed on the same inputs at 2026-10-17T15:28:04Z on 88de9be
  log of this run: ~/.local/state/sluice/host/files/77aa01f3…b4.d/checks:macbook-pro.log
  log of the run that failed: ~/.local/state/sluice/host/files/4d1e22b0…c9.d/checks:macbook-pro.log
  main reads a test that passed and failed on the same inputs as failed (flaky = "fail")
the same head lands once a real fix changes what checks:macbook-pro reads; a fail the host caused, not the test, is a fault of sluice
```

No result is ever set aside: every result recorded counts under its key.
Read the log of the run that failed. When that fail looks like the host's
doing (the run timed out, or the host was overloaded or broken then), it
is a fault of sluice, which should have recorded no result for it. Stop,
and tell the user what you found, as a fault of sluice to fix: give the
test, the time of each run, what each log shows and what the host was
doing.

Never change what the test reads only to get it tested again. The fail
stays under its key for any tree that returns to those inputs, and the
change hides a failure sluice should have told apart. When the fail is the
test's own, the test is flaky: fix it in your worktree.

In JSON, such a test's `failed[].flaky` holds `here`, this run's outcome,
and `other`, the result that contradicts it: its `outcome`, `at`,
`branch`, `combination` and, when kept, `log`.

A pull request your submit opened, sent back (blamed, timed out, in
conflict or withdrawn), is marked a draft and waits for your next
submit: nothing else takes it again in your name. Submit again from its
worktree, with a fix or with the same commits after a time-out, and
sluice marks it ready for review and tests it again like any other
submission. A pull request a person opened is tested again only on new
commits, or once it is marked a draft and then ready for review.

On GitHub, the pull request carries the same verdict as a report: one
comment in its conversation, and the `sluice` check's details. A required
test that ended without a pass also gets a check of its own on each system
(`sluice / app:test (linux-x64)`), with its key; one that passed gets none,
so read it in the report or in `sluice status <id> --json`. Each test's row
says whether it ran or was replayed, where, how long it took and how
many tries; a failed test's output is posted only when the branch's policy
sets `log_lines`. A pull request tested together with a blamed one shows
none of that failure: its report says its combination is formed again.
The report decides nothing; read the failure from `sluice submit` or
`sluice status --json` as above.

## Reading a conflict

```
conflict: plugin/lib/plan.py
  conflicts with #12 (agent-1, touches)
the agent working in forecast merges or rebases onto feature/x there and submits again
```

Bring the branch (and, if it has not landed yet, wait for #12, or rebase on
it once it lands) into your worktree, resolve, commit, submit again. Run
`sluice submit --check <branch>` first to see whether it now merges.

## Recent landings and blames for the whole branch

```sh
sluice overview --json | jq '.branches[] | {branch, recent}'
```

`recent` holds the branch's last ten `landed`, `blamed` and `conflict` log
lines exactly as written.
