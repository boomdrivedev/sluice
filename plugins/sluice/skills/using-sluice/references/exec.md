# `sluice exec`, `sluice equip` and `sluice release`

## Which form

| you want | run | what it does |
|---|---|---|
| a fast loop while editing | `sluice exec <branch> -- moon run <project:task>` (or `-- npm test`) | your command with the worktree's ports, `SLUICE_TMP`, the host's even share of cores and the branch's limits; moon's cache applies; uncommitted edits count; nothing recorded |
| the quick checks before you end | `sluice exec <branch> -- <the repository's own command>`, once for each | the format, the lint and the type check of each project you changed, and of no other, and the tests of what you changed; a formatter runs by itself; the merge queue runs every check that the merge requires |
| the gate's verdict, only when your task is to verify a change | `sluice exec <branch>`, committed first so it is recorded | the branch's required tasks your own changes affect since your worktree left the branch, your uncommitted and untracked files included, and their dependents (`moon query tasks --affected --downstream deep`, every required task if `.moon/` or a `moon.yml` of yours changed); a task sluice passed on the same files is replayed, and a replay sluice holds no pass for runs again; recorded when the worktree is clean |
| to know whether that saves the submission work | read the branch's `trust` | reused only on a branch that trusts `"open"` that has not moved since; otherwise feedback only |

Affected-only is the whole gate: a task's key is the task and a hash of its
inputs, so a task your change does not touch has the key it passed under
when the branch's tip landed, and the submission's gate already holds that
result. The submission computes the affected set the same way, since the
branch's verified revision. Your run lets moon answer a task from its
cache, as the submission's run does, and the replay stands only where
sluice holds a pass the branch's gate counts for its key. A replay with no
such pass runs again in the same `sluice exec`. A replay is never recorded
as a run.

## `sluice exec <branch>`

```console
$ sluice exec feature/x
running the checks the worktree's own changes affect since 1a2b3c4 on feature/x, now at c41e8f2
ports: SLUICE_PORT_DB=20001 SLUICE_PORT_WEB=20000
…what the tests print…
passed: 2 tasks (1 replayed)
recorded 1 result under its key for 8d41b6c
```

- Runs the tests your own changes affect since your worktree left the
  branch: your commits since the last commit you share with it, and every
  file you hold beyond your head, uncommitted edits and untracked files
  included. What the branch landed since is not yours. The first line
  names where you left it, and the branch's revision where it has moved
  on. A worktree with nothing of its own runs no test and exits 0. It
  reads the branch's policy, never your worktree's.
- Replays a test sluice passed on the same files, counted in the pass
  line, `passed: 2 tasks (1 replayed)`. A replay sluice holds no pass for,
  as one of a run that was not recorded, runs again in the same command:
  `replayed with no result sluice recorded: <task>, …; running them
  again`.
- Counts its cost against the host's allocation (`[runs] cores` and
  `memory` in `~/.config/sluice/config.toml`) while it runs, and waits
  while the host is full, saying `waiting: the host is full`. Its cost is
  the largest the branch's `[costs]` gives the checks it runs, or the even
  share, the allocation's cores divided by `[runs] max`, for a check given
  none, and for a command after `--`; it is given those cores as
  `SLUICE_JOBS`. The allocation counts every repository's runs on the
  host, queues and agents alike, so another repository's runs can make it
  wait. It never takes the cores `[runs] reserved` keeps for submissions.
- Takes turns with the host's other worktrees while it waits. Once a run
  of your worktree starts, your worktree's other waiting runs go behind
  every other worktree's, so starting more runs at once in one worktree,
  from any of its folders, starts none of them sooner. `sluice status`
  lists the runs that wait, the first to start first, as
  `waiting 1: <worktree> → <branch>`. Above them it lists the combinations
  that wait, as `combination 1: <branch> of <repository>`, each with since
  when and why it waits: its turn, or a take that nobody waits for, which
  goes last.
- Leaves out each required test the branch's `[runs_on]` does not let run
  on this host, one kept to a pool this host is no machine of, saying `left out: <test> runs only in <pools>` before the tests
  run; the queue runs it there, on your submission's combination. It runs
  and costs only the tests that may run on this host, and where
  every required test is left out it runs none and exits 0. `--json`
  gives them as `left_out`, each `{check, places}`.
- Holds the branch's executor, memory, network and time limit while it
  runs.
- Gives the worktree the same ports on every run (`SLUICE_PORT_<NAME>`) and
  a scratch directory, `SLUICE_TMP`.
- With a clean worktree, each result is recorded under its key as an `open`
  run, whatever executor held it: the worktree is the agent's, so the run is
  never confined. A later submission reuses it only on a branch that trusts
  `"open"`.
  Otherwise it says `not recorded: worktree is not clean`.
- On a branch with signers, refuses the tests where
  this host signs as a signer the branch trusts that may not claim this
  host's system, its `systems = []` or naming others: the branch's gate
  would count none of their passes. Nothing runs or is recorded; it says
  so and what to change, a signer whose `systems` name this host's, and
  exits `2`. A command after `--` still runs.

`sluice exec <branch> --release` releases the worktree once the run ends.

`sluice exec <branch> -- <command>` runs any command the same way and exits
with its code. It records nothing.

A test that could not run (it exited as `[tests] not_run` names, or it
could not be started) is listed as `could not run: <test>: <why>` and
recorded nowhere. A command after `--` is not held to `not_run`.

Under the sandbox, a test that fails in a run the sandbox refused
something is recorded as failed, and exec says what was refused after
the run's lines:

```console
sluice's sandbox refused the run file-write-create /Users/me/.cache/tool/lock (by tool)
```

When the refusal is what failed the test, the cure is the branch's
policy, the host's `[[caches]]` or the test. A command after `--` is
never read so. When sluice can't read what the sandbox refused the run,
it says so after the run's lines:

```console
sluice could not read what its sandbox refused the run: log: exited 1 before it was ready
```

A required test the task runner skipped because a task it depends on ran
and failed is failed by that task. The task is listed under `failed:`, the
test on the line beneath, and the task's fail is recorded under its key
when the worktree is clean. The test never ran: fix the task.

```console
failed: api:integration
  root:integration failed by api:integration, a task it depends on
recorded 1 result under its key for 8d41b6c
```

`--json` prints one document on stdout:
`{branch, tasks[{task,hash,outcome,recorded}], dependencies[{task,hash,outcome,recorded}], failed_by[{task,by}], missing, not_run[{task,reason}], timed_out, ports, forecast, exit}`;
the run's output goes to stderr. `dependencies` holds each task that failed
a required test, `failed_by` each test so failed with the tasks (`by`) that
failed it; neither is in `missing`, which lists only the required tests
left without a result.

Exit codes: `0` all passed, `1` a test failed, was not run, could not run
or timed out, `2` refused, `130` Ctrl-C (which ends the run).

## `sluice equip`

Every checkout, worktree and preview sluice runs anything in is equipped
first, by the branch's policy: the toolchain `[tests] toolchain` names,
then, under moon, `proto install --config-mode upwards` where the working
copy holds a `.prototools`, `moon --version` (2.6 or later) and
`moon setup`; and, before a run whose policy says `[executor] network =
false` or `"localhost"`, `cargo fetch` where the working copy's top holds
`Cargo.lock` beside `Cargo.toml` (offline first, the network only for
what the caches lack, always `--locked`); stopping at the first that
fails. Under the `command` runner, the toolchain and the fetch are the
only steps. `sluice exec` does it before your checks or your command, so
it needs no `sluice equip` first.

`sluice equip <branch>` does that and nothing else, in the worktree it runs
in:

```console
$ sluice equip feature/x
equipping /src/app-x for feature/x at c41e8f2
toolchain: passed
proto install: passed
moon --version: passed
moon setup: failed
  exited 1: error: no such toolchain
```

- Run it in a worktree sluice did not make, before moon runs there by
  hand: a fresh clone, or a worktree a tool made for an agent. A tool that
  makes worktrees for agents runs it in each, so each is ready as sluice's
  own checkouts are.
- From any folder of the worktree, it equips the worktree's top, where its
  `.prototools` is.
- It reads the policy at the branch's current revision. `--at <revision>`
  reads the policy there instead, whether or not that policy names the
  branch, for a worktree made on a base the branch has not landed.
- It holds nothing: no ports, no record of the worktree, no part of the
  host's allocation, and it never waits for room. Nothing is left for
  `sluice release` after it.

`--json` prints one document on stdout:
`{branch, revision, steps[{step,passed,words}]}`; a refusal prints
`{error{kind,message,next}}` and no steps.

Exit codes: `0` every step passed, or there was none, `1` a step failed,
its words beneath it, `2` refused.

## Release

What a run hands off, a stack of containers above all, stays up between
runs. `sluice release` in the worktree ends what your runs left running, on
macOS in sessions of their own too, runs the policy's `[tests] release`
command and frees the ports. The worktree stays. On macOS it names what still
runs there and that no `sluice exec` started. It may be a person's or another
agent's: end only what you started yourself, by its number, and leave the
worktree in place while the others run. See [servers.md](servers.md).

- `wt submit` releases before worktrunk removes the worktree.
- On plain git, run `sluice release` before `git worktree remove`.
- A worktree removed without release is released by the next `sluice exec`
  or round on the host.
- `sluice status` (no argument) lists every worktree sluice holds ports or
  runs for.
- `sluice release` asks sluice's host process, and only one that answers.
  Where none answers, it says `no sluice host answers: nothing was
  released` and exits `0`: a host process never ends while it holds a
  worktree, so there is nothing to free.

`sluice exec`, `sluice equip` and `sluice release` in the worktree run in
sluice's host process, as a submit, `sluice amend`, `sluice withdraw`,
`sluice confirm`, `sluice release <preview>` and the branch commands do:
the command sends its folder and prints the answer, and exits `3`,
changing nothing, where the host process does not answer. Run the
command again; it starts the host process where none runs. A worktree's
`sluice release` alone starts none, as the list above says.
