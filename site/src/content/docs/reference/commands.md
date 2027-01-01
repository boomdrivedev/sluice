---
title: Commands
description: The sluice command line, and wt submit.
sidebar:
  order: 2
---

| Command | |
|---|---|
| `sluice` | Where this worktree stands: its submission, each branch's queue, its place, and what to run next. `--json` for a status line. |
| `sluice submit <branch>` | Queue this worktree's head and wait for the outcome; to a branch with pull requests, open one for it instead. `--no-wait` returns once queued or opened; `--status` reports where the last submission from this worktree stands; `--check` only reports whether it would conflict, and `--check --head <branch>` whether a branch no worktree holds would; `--after 2,5` lands it after those; `--json` for scripts. `--head <branch>` without `--check` submits that branch, one sluice lands on, in place of this worktree's head, from anywhere in the repository ([below](#submitting-a-branch-by-name)). `--match-head-commit <commit>` submits that commit or nothing ([below](#submitting-one-commit)). `--subject <text>`, one line saying what lands, titles the pull request it opens and names its landing commit. Under the default [landing subject](/reference/configuration/#landing), a Conventional Commit, such as `feat: batch review cards`, is the commit's first line whole. Any other subject follows `chore(land): #<number>`. `--drive <id>` names the drive that the submission's work belongs to, as its caller names it, and the submission keeps it; with no `--drive`, it has none, and `--drive host` is refused ([the drive's store](/reference/state/#the-drives-store)). `--worktree <path>` given more than once submits each worktree's head as one act, in that order, with one `--subject` per `--worktree` or none ([below](#submitting-several-worktrees-as-one-act)). |
| `sluice wait <id>` | Wait for a submission's outcome, following sluice's host process, which runs the rounds, as a waiting submit does; `sluice wait <branch>` for this worktree's last submission to it. It runs no round of its own. `--timeout 9m` returns after that long with the submission as it stands, and exits `5`; however short the time, the wait first reads what one pass of the host process left; `--json` prints its record. sluice's host process reads the queue of every repository it holds, and every wait and watch follows what it read ([below](#who-runs-the-rounds)). |
| `sluice inbox` | Hand over every outcome still owed to this worktree's submissions, printing each with the key to confirm it by. Each is handed over again by every inbox until it, or a later outcome of the worktree in the same store, is confirmed. Run once when a session starts again, or by a tool that submits without waiting. `--confirm` confirms each on receipt, `--new` hands over only what nothing has yet, and `--json` is for scripts ([below](#sluice-inbox)). |
| `sluice outcomes` | Every outcome of this repository in one drive's store past a position, for a tool that keeps its own position in a store of its own, such as flume host: the outcomes in the store's order, and the position, one number, to save with what it does with them. `--drive <id>` names the drive, `local` where none is given, and `--drive host` is refused ([the drive's store](/reference/state/#the-drives-store)); `--after <number>` reads past the position an earlier read gave, and `--json` is for scripts. It records nothing ([below](#sluice-outcomes)). |
| `sluice confirm <key>...` | Confirm an outcome once it has been acted on, by the key its notice and `sluice inbox` give it, such as `12:landed`, so it and the worktree's earlier outcomes in its store are handed over no more. `--as operator` confirms another worktree's, such as one removed before it confirmed. `--json` for scripts ([below](#sluice-confirm)). |
| `sluice status <branch>` | The queue: each submission still in it, by its number and its subject, its agent, its worktree and its state, with how many are in it. Each combination under test says how far it has got. `--all` for every submission the branch has had. It asks sluice's host process for a reading of the repository, starting it where none answers, and answers from the host process's last reading: every branch, its queue and its policy as this host holds them since, with nothing fetched by the status itself ([below](#one-shot-reads)). It reads the queue from the store, and the policy at the branch's revision as this host holds it: this host's own branch, or for a branch on a remote what the host process last fetched of it. For a branch on a remote, a round sets this host's own branch of that name to each landing. When it couldn't, status says above the queue which revision this host's branch holds, the landing it lacks and why, until a round sets it. `--json` carries the same under `copy`. While this host's rounds can't read the branch from its remote, status says so above the queue. It says what they couldn't read, from which remote, since when and for how many rounds. Below that is what git said, on as many lines as git said it. It says so until a round reads the remote again. `--json` carries the same under `refused`: `remote`, `asked`, `said`, `since` and `rounds`. Above the queue it also lists the writes sluice's protection refused in the last day, by command, with the host, how many times, the first and the last. A command shows until a day passes with none of its writes refused. `--json` carries them under `refused_writes`, as the overview's fields give them. While this host can't take in the branch's pull requests, status says so above the queue: `this host could not take in <branch>'s pull requests since <time>, <n> rounds: <asked>: <what GitHub said>`, until a pass asks GitHub and meets nothing. `--json` carries the same under `intake_refused`: `remote`, `asked`, `said`, `since` and `rounds`. When another host runs the branch's queue, and so takes its pull requests in, status lists after the queue each one this host follows. It follows those a submit here opened or updated, and those a wait or status here asked about. Their heading names the host that runs the branch's queue, or says that no host keeps it yet. Each row names the pull request's number and title. Then it gives the submission that sluice's check on its head names, and where it stands on that host, or what it waits for there: `#41 Add the export · submission 1406 there · queued behind #38`. Whichever process on the host asks, each is read from GitHub at most once in a quarter of `[forge] discovery`. One found merged or closed shows once, as `landed` or `closed without landing`, and then leaves the list. `--json` carries the same under `taken_in_by`, `{"host"}`, the host that runs the branch's queue, or `null` where none does yet, as a wait gives it, and `pull_requests`, each row with `pull_request`, `title`, `from` (the branch it's opened from), `head`, `draft`, `state` (the check's title, or `waiting` where none stands), `queue` (the check's [`sluice:queue` block](/guides/pull-requests/#what-sluice-posts), or `null`) and `read_at`. A branch [deleted](#sluice-branch) still answers: its first line says `<branch> is gone`, with the revision it was last seen at, and `--json` gives `gone`, `true` there and `false` otherwise. For a branch that follows another, `--json` gives `follows`, the branch it follows, and leaves it out for every other branch ([below](#sluice-branch)). A branch that sluice holds nothing of, where there is no such branch, exits 1. It lists the checkouts held because their release failed, each with what failed and how many times it was tried. After the queue, an `OWED` section lists what the branch's outcomes still owe: each worktree or pull request owed one, marked `never confirmed` where nothing has been confirmed under its name, and under it each outcome by its key and submission, owed until or expired at its expiry, with each time it was handed over and how. Nothing is listed where nothing is owed. `--json` carries the same under `owed`, `[]` where nothing is owed: each `reader`, `known`, and `deliveries`, each with `key`, `id`, `state` (`owed` or `expired`), `expires_at` and `handed`. Below the queue's first line, status says whether the branch lives on a remote or on this host: `its queue is on origin`, or `its queue is in this host's own files`. The queue itself is in [the drive's store](/reference/state/#the-drives-store) either way. `--json` carries the same under `home`: `at`, the remote's name or `here`. While a decision of the branch waits for the cloud to order it, status says what waits and since when, as `#12's landing waits for the store since <time>, and is not shown yet`, and `--json` carries it under `waits`: `since` and `what`. While submissions wait on a required check that no task of the branch gives, status names it, its gate and the submissions, and `--json` carries them under `gate_held` ([below](#a-required-check-that-no-task-gives)). `sluice status <id>` for one. Under `--json`, each submission is its record, and a landed, failed or conflicting one carries `notice`, the one line [`sluice inbox`](#sluice-inbox) prints for it; `sluice status <id> --json` adds its `delivery`, and `checks`, a row for each check of the combination it was last tested in, read from that combination's results alone. `sluice status` alone lists every worktree sluice holds ports or runs for. `--json` for tools. |
| `sluice overview` | Every branch's queue at a glance: the combinations under test, the submissions still queued, the latest landings, blames and conflicts, and the worktrees and previews held. `--json` for tools: it also gives each branch's `revision`, as the read found it, and `after_landed`, the landed submissions a queued one's `--after` names, and each combination's `on`, the branch's revision it was formed on. `--json --watch` prints it again each time it changes. `--json --watch --stdin` watches the folders that the lines of its input name, `add <folder>` and `remove <folder>`, and prints each folder's document with its `folder`; one line, `worktree <folder>`, follows that folder's worktree and prints its `worktree` line at each change ([below](#sluice-overview)). A read of the queue it couldn't make is printed as one line, the error document with what it was refused. It ends only when it's stopped, when its repository is gone, or where the repository has no sluice: no state, and no branch here or a remote's as last fetched holding `.config/sluice.toml`. Its last line is then the overview with `"set_up": false`, and it exits `0`; nothing is fetched to tell. sluice's host process reads the queue for every watch and wait, which follow it on a subscription. `sluice overview` alone is answered by the host process, and the command reads nothing itself ([below](#one-shot-reads)). |
| `sluice refresh [<branch>]` | Bring this host's copy of the repository's remotes up through sluice's host process, in place of a `git fetch`, and print each remote's copy with its age. With a branch, print the branch as its remote holds it now. Refreshes within 10 seconds of a fetch share it. `--remote <name>` asks that remote alone, and `--json` is for scripts ([below](#sluice-refresh)). |
| `sluice step <branch>` | One round of a branch's work, then exit: for cron, CI or a hook. sluice's host process runs it between its passes, as it runs every round, and the step prints what it did ([below](#who-runs-the-rounds)). Says `elsewhere` when another host runs the branch's queue, and `held` when the revision it reads lacks the branch's last landing ([below](#sluice-branch)). Each thing its intake couldn't ask GitHub is said on stderr, every step: `sluice: warning: taking in <branch>'s pull requests: <asked>: <what GitHub said>`, where `asked` is the branch's pull requests or `pull/<n>`. `--json` for scripts. |
| `sluice daemon` | Keep sluice's host process running, on a machine that chooses to; nothing needs it. It runs in the foreground and never ends for being idle, for a machine that runs queues for other hosts and no sluice command itself ([below](#sluice-daemon)). |
| `sluice hand-over` | Have sluice's host process start afresh as this sluice, keeping the tests it runs, where it runs another sluice; it starts none ([below](#sluice-hand-over)). |
| `sluice drain` | Close this host to new tests before a restart of the machine or of the service, name each test that still runs, and exit once none is left. `--no-wait` exits at once; `--json` prints one document ([below](#sluice-drain)). |
| `sluice undrain` | Open a drained host again, where no restart follows. `--json` prints one document ([below](#sluice-undrain)). |
| `sluice mark-earlier [<remote>…]` | Mark each record that an earlier sluice left of a branch, so that sluice refuses the branch there: in this clone, and on each remote that the default branch's policy names or that this clone fetched a record from. It names every other remote and leaves it, since that can be another team's; give its name to mark it too. It names each remote that refuses, and then exits other than `0`. A step of [the upgrade to the drive's store](/guides/upgrade-to-the-store/). |
| `sluice host --stop` | Stop sluice's host process for this state folder, which ends its runs, and return once the process has exited. Where none runs, it returns at once and starts none. |
| `sluice amend <id>` | Reorder a queued submission (`--after`, `--priority`) until it is under test. `--branch <branch>` names the branch its number is on, where more than one branch holds it ([below](#sluice-wait)). `--json` for scripts. |
| `sluice withdraw <id>` | Take a submission out of the queue. One already withdrawn is said so, and exits `0`; one landed is refused. Where another host runs the branch's queue, or the submission is landing, the withdrawal is only asked for, and it can still land: `sluice wait <id>` tells its end. `--branch <branch>` names the branch its number is on, where more than one branch holds it ([below](#sluice-wait)). `--json` for scripts. |
| `sluice protect` | Install the branch-protection hook; `--remove` takes it out. Warns of a worktree that has checked out a protected branch. `--list` installs nothing and prints the patterns of the branches the policy committed at this folder's head protects, each on its own line, which the Claude Code plugin's session note reads. `--json` for scripts. |
| `sluice exec <branch>` | Run the tests the worktree's own changes affect since it left the branch, its uncommitted and untracked files included, in the worktree, counting its cost against the host's allocation, with the worktree's ports and the branch's limits. `-- <command>` runs a command instead. `--json` for scripts. |
| `sluice equip <branch>` | Make this worktree ready for the branch's runner, as sluice makes every checkout ready before it runs anything there: the toolchain, then under moon the tool versions `.prototools` lists installed, moon's version checked and `moon setup`. It holds nothing. `--at <revision>` reads the policy at that revision; `--json` for scripts ([below](#sluice-equip)). |
| `sluice release` | Release this worktree: end what its runs left running, run the policy's release command, and free its ports. It names [what a person still runs there](/guides/worktrees/#what-ends-with-a-release-and-what-stays). The worktree stays. In a worktree sluice holds nothing for, it runs the default branch's release command all the same ([below](#worktrees-sluice-holds)). Where no host process answers, it frees nothing, says so and exits `0`. `--accept-failure` frees its ports and ends its runs without running the release command. `--json` for scripts. |
| `sluice check <revision> --check <name>` | Run named checks at a revision a branch has landed, when you ask: a slow check that no gate requires, on a version before you release it. `--check` is given once for each task or tag. `--branch <branch>` names the branch, the repository's default branch where it is left out. `--wait` follows the checks to their end and exits by them, `--timeout 9m` stops that wait, and `--json` is for tools. `--status` says where the checks stand and asks for none ([below](#sluice-check)). |
| `sluice preview <branch> <revision>` | Bring up a revision the branch has landed in a checkout of its own, at addresses a person opens, until it is released. `--drive <id>` names the drive that the preview belongs to, and its events go to that drive's store; with no `--drive`, it has none, and `--drive host` is refused ([the drive's store](/reference/state/#the-drives-store)). `--wait` returns once its command has ended; `--json` for scripts. |
| `sluice previews` | Every preview on the host, with its addresses and state, as sluice's host process answers it ([below](#changes)). In a repository with no queue on this host, it says so and starts none. `--json` for scripts. |
| `sluice release <name>` | Release a preview, by its name or its revision: its release command runs, its checkout goes, its ports and names are free. Given a checkout held because its release failed, `sluice/try/<branch>/<n>`, run its release once more. `--accept-failure` frees either without running the release command. `--json` for scripts. |
| `sluice branch create <branch> --from <branch>` | Make a branch sluice lands on, such as a feature branch, at another such branch's current revision: on its remote when its policy names one. The branch made follows the one it was made from ([below](#sluice-branch)). `--json` for scripts. |
| `sluice branch delete <branch>` | Delete it once its work has landed into `main`, or the branch `--into` names, and nothing is queued on it. `--json` for scripts. |
| `sluice branch set-aside <branch>` | Move a branch whose work ended aside, to `ended/<branch>`, with every commit on it, so a new branch can take its name. `--json` for scripts. |
| `sluice branch lead <branch>` | Say which host runs the branch's queue. `--from <host>` moves the queue to this host from that one, whose store doesn't sync with this one's. The operator's to do, never an agent's. `--json` for scripts. |
| `sluice branch accept <branch> <revision>` | Accept the revision a held branch is read at, which lacks its last landing, as the one it stands on: the next round forms the queue on it. The operator's to do, never an agent's. `--json` for scripts. |
| `sluice forge check [<branch>]` | Whether sluice's own identity on GitHub is set up so only sluice may move the branch there, and, for a pool on GitHub Actions, whether it is set up as `sluice init actions` sets it up. `--json` for scripts. |
| `sluice init actions` | Set up a pool on GitHub Actions in this working copy: write its two workflows and append its signer and pool to the policy where it names none ([below](#sluice-init-actions)). `--force` writes a workflow that differs. |
| `sluice job setup`, `run`, `release`, `sign`, `push` | A pool's job, run by sluice's action in the workflows that `sluice init actions` writes; you don't run them yourself ([below](#sluice-job)). |
| `sluice pool check <branch>` | Whether the branch's policy gives its queue what runs it: a trusted signer that a host signs as, and a trusted pool for each check kept to pools of hosts. It names each pool, and what differs of one on AWS CodeBuild ([below](#sluice-pool-check)). |

## Forecasting a conflict

`sluice submit <branch> --check` forms the combination the worktree's
head would land in were it submitted now, behind every submission
queued on the branch, and says whether it would conflict. It queues
nothing and changes nothing. A feature branch that no worktree holds
is forecast with `--head`; the submissions made from that branch are
left out, as submitting it again would withdraw them:

```console
$ sluice submit main --check --head feature/runner
would conflict: docs/architecture/builds.md with #217 (client-design, design/runner-credential)
```

It exits `0` with no conflict, `2` with one or on a refusal. `--json`
prints `conflict`, null or `{paths, with}`, and what the forecast was
formed from: `head`, the revision forecast; `onto`, the branch's
revision; `ahead`, the submissions formed ahead of it, in order; and
`left_out`, each submission it left out, `{id, host}`. A tool forecasts
again only when one of them has moved. A forecast takes the combinations
the queue has already formed on the branch's revision, so it costs one
merge behind them; a combination another host formed and kept, it forms
again.

A submission whose head is still on the host that submitted it, since
another host formed nothing of it yet, is left out, and the forecast
says so: `left out #4: its head is on build-2`.

A forecast asks the remote nothing. Where a watch or a wait on the host
is reading the queue and keeping up, it takes the branch, the
submissions queued on it and a `--head` branch from what was last read.
Otherwise it asks sluice's host process for a reading, starting it
where none answers, and forms on the branch, its queue and the work
queued from other hosts as that reading brought them to this host
([below](#one-shot-reads)). Where the reading did not bring something
it forms from, it asks for a reading once more. A revision of the
branch still missing it says as a read it could not make, and exits
`3`; a head still missing it leaves out. Where the reading
could not ask the branch's remote, it says so on stderr in the remote's
words and forms on what was last fetched.

```json
{"conflict":{"paths":["docs/architecture/builds.md"],"with":[{"id":217,"from":{"agent":"client-design","worktree":"design/runner-credential"}}]},"head":"4f0c2a1…","onto":"9b7e3d0…","ahead":[217],"left_out":[]}
```

## Submitting a branch by name

`sluice submit <branch> --head <branch>` without `--check` submits a
branch sluice lands on, such as a feature branch, to another, in place
of the worktree's head. It runs anywhere in the repository: a worktree
on any branch, the main checkout, or a bare repository's git directory.
It reads nothing of the folder it runs in, so what a worktree holds
beyond its commits refuses nothing.

```console
$ sluice submit main --head feature/runner
submission 52 to main from feature/runner · 1 queued ahead (#51) · commit a933498
testing main + #51 + #52 · 12s of 45m
testing main + #51 + #52 · 4 tasks to run, 9 replayed
passed · landed as b7d2e94
```

It submits the branch as its policy holds it: the remote's revision
where the policy names a remote, and this host's own branch otherwise.
It pushes nothing, moves no branch on this host, and says nothing of
this host's copy of a branch on a remote. `--check --head` with the same
branch forecasts that same revision, and leaves out the submissions the
submit would withdraw, so the forecast says what the submit would meet.

It takes `--after`, `--priority`, `--no-wait`, `--json` and one
`--subject`, as any submit does. `--no-wait --json` answers
`{"id","branch","head_revision","ahead"}`. With no subject, the landing commit names the
branch. `--head` with `--worktree`, with `--status` or with more than
one `--subject` exits `64` before anything is read. It refuses, exits
`2` and writes nothing for a branch that doesn't exist, `no branch
feature/gone to submit`, and for the branch it would land on, `main is
not submitted to itself`. It refuses a branch no `[branches]` table
names at its revision as well:

```console
$ sluice submit main --head cards
refused: cards is no branch sluice lands on: a branch of a worktree's own is submitted from that worktree
```

The submission is the branch's own work. Its record names the branch as
both `from.worktree` and `from.head`, with no `path` and no `session`
([the state](/reference/state/#a-submission)). A submission by
name and one from a worktree that has checked out the branch are one
work. Each withdraws the other's earlier submission to the same branch,
and its `attempt` counts both.

Its outcome goes to no session. No round types a notice for it or logs
it `pending`, no `sluice inbox` collects it, in any worktree, it is owed
to no one, and `sluice confirm` finds nothing under its key. `sluice
wait <id>` reports it and records nothing. `sluice status main --all --json` gives it with the words an
inbox would: the submission whose `from.head` is the branch, with its
`notice`, its `failed` or `conflict`, and `tested.on`. A waiting submit
by name runs sluice's rounds as any waiting submit does, and exits by
the outcome. The way on of one that failed is its caller's, and
`sluice status <id>` names it too:

```console
$ sluice wait 53
testing main + #53 · 4 tasks to run, 9 replayed
failed: cli:test
  on main + #53 (e20a6f9)
  log of cli:test: ~/.local/state/sluice/host/files/9f3b27c4…e2.d/cli:test.log
  log of the run: ~/.local/state/sluice/host/files/9f3b27c4…e2.d/run.out
once a fix lands on feature/runner, sluice submit main --head feature/runner submits it again
```

For a conflict, the fix that lands on the branch first merges the target
at the revision the submission was tested on, as `once a fix that merges
main at c41e8f2 lands on feature/runner` says.

To a branch that takes pull requests, the submit opens or updates the
pull request from the branch, ready for review, and titles it by
`--subject` or the branch's name. It pushes nothing. sluice takes the
pull request in as any other and posts its outcome on it.

## Submitting one commit

sluice reads the head as it takes the submit. Another commit can be made
between your look at the head and that moment. `--match-head-commit
<commit>` names the commit you tested, read or signed, as `gh pr merge`
does. sluice submits that commit or nothing:

```console
$ sluice submit main --match-head-commit 4f1c9ae
refused: this submit is for commit 4f1c9ae2b7d05c83e91f6a4408d2c75be3a19f60, and the head of runner is commit 8d2e07b65a1f4c39d0e8b7726f5a90c41e3db812
```

The refusal exits `2` and names both commits. Nothing is queued, pushed or
opened, and an earlier submission of the worktree stays in the queue as it
was. Any other commit is refused, one that only merges the branch in too.

sluice compares the commit that the submission records. It reads the head
again each time the branch moves while it takes the submit, and it compares
again each time. For a branch that sluice lands on, that commit is the
remote's, not this host's copy.

Give the commit by its id, whole or shortened to four characters or more.
A name such as `HEAD` exits `64`. sluice refuses a shortened id that more
than one commit begins with, or that none on this host does. That refusal
names the head and proposes no submit.

With several worktrees, give the option once for each, in their order. One
that's at another commit refuses them all, and any other count exits `64`.
The option goes with `--head`, `--subject` and `--no-wait`, and not with
`--check`. With `--status`, sluice refuses where a submit would be refused.

Under `--json`, `error.heads` lists each head that is another commit:

```json
{"error":{"kind":"refused","message":"this submit is for commit 4f1c9ae…, and the head of runner is commit 8d2e07b…","next":["sluice submit main"],"heads":[{"given":"4f1c9ae","expected_revision":"4f1c9ae2b7d05c83e91f6a4408d2c75be3a19f60","head_revision":"8d2e07b65a1f4c39d0e8b7726f5a90c41e3db812"}]}}
```

`given` is the commit as you named it, and `expected_revision` is `null`
where that names no one commit. An item of several worktrees also has its
`worktree`. An item has `submission` where a tool's own number for this submit
already made that submission, which holds another commit. No other refusal
has `heads`, so a program that finds it knows that the head moved. The
commands in `next` leave the old commit out: read the new one first.

Every submit answers with the commit it took: `· commit 8d2e07b` in words,
and `head_revision` with `--no-wait --json`. Where another host takes the
pull request in, a submit that waits ends with the `head_revision` that
landed or was sent back. That's another commit where somebody pushed to the
pull request since.

A sluice host from before this option refuses the submit and exits `3`, with
nothing submitted. A program that asks on sluice host's socket sends
`submit-commit` in place of `submit`, with the commits in
`match_head_commit`.

## Refused at submit

`sluice submit` refuses a submission before queuing anything, and exits
`2`, when the worktree holds changes beyond its commits, is on no
branch, or names with `--after` a submission the branch doesn't hold.
It also refuses one when the branch requires a task that the task
runner, in the worktree, keeps out of CI, such as a moon task marked
`runInCI: false`. That task never runs, so the branch can't pass while
it's required.

```console
$ sluice submit main
refused: main requires root:integration (.config/sluice.toml line 59), which the task runner in this worktree keeps out of CI, so it is never run and main cannot pass while it is required
the agent working in integration lets it run in CI there, or drops it from main's policy in the same submission that lets it run, and submits again
```

A task required through a tag names the tag: `main requires app:serve
through #check-fast`. The branch's required tasks are read from the
branch, and whether a task runs in CI from the worktree, so the
submission that lets the task run is taken. To a branch with pull
requests, nothing is pushed and no pull request is opened. When the task
runner can't be asked, its toolchain failing for one, the submission is
taken with a warning saying why, and `--json --no-wait` carries it as
`warnings`.

Before that, `sluice submit` makes the settings check. At the worktree's
head it reads the policy, `sluice.yml`, `sluice-pr.yml` and each workflow
that a pool names, and no other workflow. It then asks the task runner, in
the worktree, for a task for each check that the policy requires. It exits `2` when the policy
doesn't parse, when no `[branches]` table names the branch, when a pool
names a setup this sluice does not know, or when no task gives a required
check:

```console
$ sluice submit main
refused: export fails the settings check:
  .config/sluice.toml line 12, the gate of main, #nope: no task of the tree has the tag nope (judged by sluice 0.138.0)
the agent working in export adds the task or stops requiring it, in the same work, and submits again
```

Each line names the file and its line, the gate, the required check, why,
and the version of the sluice that judged it. A line that ends with a rule's
name in parentheses breaks that rule, one of sluice's for a release.
`sluice.yml` or `sluice-pr.yml` breaks one when it isn't what
`sluice init actions`
[writes](/guides/pools/#what-sluice-needs-of-the-workflow). A branch's
table breaks one when its [`trust`](/reference/configuration/#trust)
lists no signer that can give a check it requires:

```console
$ sluice submit main
refused: export fails the settings check:
  .config/sluice.toml, the gate of bolt/*, trust: no signer it lists can give cli:dist-x86_64-linux on linux-x64; the policy's signers that can: forge (judged by sluice 0.138.0) (a-run-counts-only-through-a-signer-the-gate-trusts)
  .github/workflows/sluice.yml line 51: it holds "runs-on: ours", where sluice writes "runs-on: ubuntu-latest"; sluice init actions --force writes it again and keeps your own steps (judged by sluice 0.138.0) (sluice-runs-in-a-workflow-by-its-own-action)
the agent working in export mends the settings and submits again
```

A fault of either kind that has already landed on the branch, or on the
branch it follows, refuses nothing. sluice refuses only a submission that
brings the fault, or that changes the file and leaves it wrong. The same
holds for a pool's workflow that the branch itself already holds broken.

A submit also passes a fault that the branch had where the work was cut
from it. Work cut before the branch mended a fault, and that leaves the
faulty file or table alone, needs no take of the branch.

When the head lacks the branch's latest revision, the refusal says
to take the branch in first, since the table or the task may have landed
since. Under `--json`, `error.settings` lists each refusal with its
`file`, `line`, `gate`, `entry`, `why` and `sluice`, that version, its `rule`
where it breaks one, and its `worktree` in an act of several. To a branch
with pull requests, nothing is pushed or opened.

Two kinds of submission are taken with a warning, which `--json
--no-wait` carries under `warnings`. The combination is checked either
way:

- The task runner can't start in the worktree. The warning says why, and
  that the required checks weren't read.
- The branch's own revision already requires the check that nothing
  gives, or names the setup this sluice does not know. The warning names
  the check and its gate, or the setup, and the submission waits ([below](#a-required-check-that-no-task-gives)).

For a branch submitted by name there's no worktree to ask in, so sluice
reads its settings alone.

### Refused: commits on the pull request's branch

To a branch with pull requests, a submit replaces what the pull request's
branch holds. When the worktree lacks commits that somebody else pushed
there, sluice refuses the submit and exits `2`. It pushes nothing, and
leaves the description, the draft mark and the submission as they were:

```console
$ sluice submit main
refused: export lacks 1 commit of pull request #41, which this submit would take off its branch:
  8079db3 Fix the lock
the agent working in export takes it into its branch and submits again
```

Where no pull request is open from the branch, sluice compares the worktree
with the branch on the remote and refuses the same way: `export lacks 1 commit
that its branch on the remote holds`. The commits may be the agent's own, from
before it rebased a branch that it pushed itself. The last line then gives the
push that replaces exactly them:

```console
If it is your own from before a rebase: `git push --force-with-lease=export:8079db3e1f0c4a5b9d2e7f6a1c3b5d8e0f2a4c6b origin HEAD:export`, then submit again.
```

The refusal counts the commits and names the first ten. Merge the pull
request's branch into the worktree's, then submit again. In an act of
several worktrees, one refused so refuses them all, and nothing is pushed
for any.

An agent may rebase or amend work that it submitted itself: the submit
goes on when the pull request's latest commit was submitted in the same
name, and this worktree's branch held it. A commit that arrives while the
submit runs is kept too. The push is refused, and the same submit then says
what the worktree lacks.

A submission of a branch to the base it follows, by name or from a
worktree on it, is refused while a take of that base into the branch is
under test. A take that only waits for room refuses nothing
([below](#sluice-branch)).

A branch that sluice lands on has a name of at most 255 characters. A
submit to a longer one is refused and says how long the name is.

Where a host whose store doesn't sync with this one's runs the branch's queue,
the submit is refused and names it. Submit there, or have the operator
move the queue here with
[`sluice branch lead <branch> --from <host>`](#sluice-branch):

```console
$ sluice submit main
refused: box leads main, and its store does not sync with this one: submit there, or move the lead here: sluice branch lead main --from box
```

## A worktree's submitter

A submitter is a program that serves its own socket and submits a
worktree's work for the agents in it, as `flume host` does for each of
its worktrees. It claims the worktree with one line on `sluice host`'s
socket, after its hello:

```json
{"ask":"claim","worktree":"/w/change--x","branch":"change/x","socket":"/tmp/flume-501/host-0a1b2c3d4e.sock"}
```

`sluice host` opens a connection to that socket and closes it having
written nothing. It takes the claim only when the operating system
reports that the process serving the socket is the process that sent the
claim, and answers `"ok"`. Otherwise it answers `{"error": …}` with
words that say what failed. The folder is no worktree's top, a claim for
another socket holds the worktree, no process serves the socket, or the
sender doesn't serve it. A claim from the socket that already holds the
worktree gives it its new branch. A submitter listens on its own socket:
where a service manager listens on it, the operating system reports the
service manager, and no claim from the submitter is taken.

The submitter ends its claim with:

```json
{"ask":"release-claim","worktree":"/w/change--x","socket":"/tmp/flume-501/host-0a1b2c3d4e.sock"}
```

`sluice host` takes it from the process serving that socket alone. It
drops by itself the claim of a worktree that's been removed. A claim is
kept in `sluice host`'s state for this host
([the drive's store](/reference/state/#the-drives-store)), and no
file in the worktree and no setting of git holds it.

While a claim stands, `sluice host` takes a submission from the claimed
worktree only from the process serving the claim's socket. So it takes
one that names the worktree with `--worktree`, from any folder, or names
its branch with `--head`. Any other submits nothing, however it's run,
by `sluice submit`, `wt submit` or a script, and exits `7`:

```console
$ sluice submit main
refused: only the submitter at /tmp/flume-501/host-0a1b2c3d4e.sock submits change/x, from /w/change--x; nothing was submitted
```

Where no process serves the socket, the refusal adds `, and no process
serves /tmp/flume-501/host-0a1b2c3d4e.sock now`. It names no command to
run. Of several worktrees submitted as one act, none is queued, and a
line names each claim refused. Under `--json`, the error document is of
kind `claimed`, with an empty `next` and a `submitter` naming the
socket, the worktree and the branch. `sluice submit --check` and
`sluice submit --status` are reads, and stay open to every caller. A
worktree that no claim names submits as before.

## Submitting several worktrees as one act

`--worktree` given more than once submits each worktree's head to the
branch as one act, in the order given:

```console
$ sluice submit main --worktree ../feature-a --worktree ../feature-b --worktree ../feature-c
submission 41 to main from ../feature-a · nothing queued ahead · commit 761f22b
submission 42 to main from ../feature-b · 1 queued ahead (#41) · commit 92cfceb
submission 43 to main from ../feature-c · 2 queued ahead (#41, #42) · commit 0286dd5
```

sluice queues all of them or none. When a worktree holds changes beyond
its commits, is named twice, or keeps out of CI a task the branch
requires, or the branch refuses the act, the answer names each refused
worktree and why, queues nothing, and exits `2`.
sluice writes the submissions to the store in one write. No
round, waiting submit or `sluice wait` ever reads some of them queued and
not the rest, so no combination holds one of them before every one is
queued. Each is queued after the one before it. `--after` and
`--priority` apply to every one alike, and a later submission of higher
priority may still come between them, as it may between any two.

The act takes one `--subject` per `--worktree`, in their order, or
none. The first subject is the first worktree's, and each names its
own submission's landing commit, or titles its own pull request:

```console
$ sluice submit main --worktree ../feature-a --worktree ../feature-b --subject "Runner credentials" --subject "Runner cache"
```

One subject for several worktrees, or any count but one each or none,
exits `64` before anything is pushed or queued.

Once queued, each is a submission of its own. It is blamed alone, set
aside for a conflict alone, withdrawn alone and handed its own outcome, and
`sluice wait <id>` waits on it alone. One that fails or conflicts holds
back none of the others.

A waiting act follows sluice's host process, which runs the rounds,
until every one is decided. It then
reports each one's outcome in the order given, each under `submission
<id> from <worktree>:`, a conflict with its files and the submission it
is contested with:

```console
$ sluice submit main --worktree ../feature-a --worktree ../feature-b
submission 44 to main from ../feature-a · nothing queued ahead · commit 98fbc42
submission 45 to main from ../feature-b · 1 queued ahead (#44) · commit fb64435
#44 queued
testing main + #44 + #45 · 12s of 45m
submission 44 from ../feature-a:
testing main + #44 · 12 tasks to run, 0 replayed
passed · landed as b7d2e94
submission 45 from ../feature-b:
conflict: docs/architecture/builds.md
  conflicts with #44 (ops, feature/runner)
the agent working in feature/docs merges or rebases onto main there and submits again
```

It exits `0` when every one landed, and otherwise with the exit of the
first, in the order given, that did not land: `2` above. Stopped with
Ctrl-C, it exits `130` and the submissions stay queued. `--no-wait`
exits `0` once all are queued.

Under `--json` it prints one document however it ends,
`{"branch","submissions"}`, one item per worktree in the order given,
each with its `worktree`. With `--no-wait` an item holds `id`, `ahead` and
`head_revision`, and `warnings` when it was taken unchecked; waiting, it is the submission's record, as `sluice status <id>
--json` prints it but for its `notice`. A refusal's error document lists the refused
worktrees under `worktrees`. `--check` and `--status` take one worktree,
and exit `64` given more.

To a branch that takes pull requests, the act pushes each branch and
opens or updates its pull request, then takes every pull request or none.
When each meets its reviews and checks, sluice marks every one ready for
review and queues all of them at once, each said with its submission,
`submission 61 to main from #51 · nothing queued ahead`, and each item
under `--json` holding its `pull_request` too. When any falls short, it
queues none, leaves every one a draft, names each short with what it
lacks, and exits `2`; run it again once they're reviewed. Once queued, new
commits that no submit pushed make that one a draft until its worktree
submits again or somebody who may push approves them, and the rest land. The [pull requests
guide](/guides/pull-requests/#several-pull-requests-as-one-act)
says more.

## `sluice exec`

An agent runs its tests while it works with `sluice exec`, in its own
worktree. The run counts its cost against the host's allocation of
cores and memory for as long as it runs, waiting while the host is full,
and never uses the cores `[runs] reserved` keeps for submissions. Its
cost is the largest
[`[costs]`](/reference/configuration/#costs-what-a-check-costs-a-host)
cost of the gate's checks it runs, or the even share where one declares
none. A cost larger than the allocation less the reserve counts as all
of that, so the run starts once no other agent's or preview's run holds
a core and submissions' runs hold no more than the reserve. It gets the
worktree's ports, the same on every run, runs under the branch's executor, memory,
network and time limit, and ends with its process group. The tests are
the branch's required tests, read from the branch's own policy, never
the worktree's, that the worktree's own changes affect, with the tasks
that depend on them. Its own changes are the files that differ between
where its head left the branch and the worktree as it stands. Where it
left the branch is the last commit the two share. The files are its
commits since then, and every file it holds beyond its head, uncommitted
edits and untracked files git does not ignore among them. What the
branch landed since is none of its own. A
change to the runner's own configuration among them, under moon a
`moon.yml` or `.moon/`, runs every required test, and so does a head
that shares no history with the branch. A worktree with nothing of its
own runs no test and exits `0`.

exec reads the branch's revision, and the policy and gate at it, as this
host last fetched the branch, and fetches nothing. For a branch on a
remote, its first line says which revision it read and how old this
host's copy of the remote is, in the words of
[`sluice overview`](#sluice-overview). It says when the last fetch of the
remote began, or that this host never fetched it, with the first line of
the remote's words while a refusal of a later fetch stands. A branch in this
host's own refs has no copy, and exec says no such line. The round that
lands the work reads the gate again after its own fetch, so nothing
lands on a gate exec read before the branch moved on.

exec runs only the required tests that may run on this host, of this
host's system. It leaves out a test the policy's
[`[runs_on]`](/reference/configuration/#runs_on-where-a-check-may-run)
does not let run here, one kept to a pool that this host is no machine of,
and says `left out: <test> runs only in <pools>`
on its own line before the tests run. It leaves out a test the branch
requires only on other systems, by its
[`systems` or `systems_for`](/reference/configuration/#branchespatternsystems_for),
and says `left out: <test> runs only on <systems>`. It runs and records
no task of a test it leaves out, counts no cost of it against the host,
and exits by the tests it ran. The queue runs it where it may.
Where every required test is left out, exec runs none and exits `0`.

```console
$ sluice exec main
left out: cli:dist-x86_64-linux runs only in github
left out: site:archive runs only on linux-x64
running the checks the worktree's own changes affect since c41e8f2 on main
```

The line that starts the run names the commit its changes are read
from, and the branch's revision where the branch has moved on past it.
A head with no commit in common with the branch says `running every
required check: the worktree's head shares no history with <branch>`.

```console
$ sluice exec feature/concurrent-units
read feature/concurrent-units at c41e8f2 from this host's copy: origin as fetched at 2026-12-12T09:58:02Z
running the checks the worktree's own changes affect since 1a2b3c4 on feature/concurrent-units, now at c41e8f2
ports: SLUICE_PORT_DB=20001 SLUICE_PORT_WEB=20000
…what the tests print…
passed: 2 tasks (1 replayed)
recorded 1 result under its key for 8d41b6c
```

The runner may answer a test from its cache, as it may in a
combination's run. Such a replay stands only where sluice holds a pass
the branch's gate counts for the test's key, held to the run's limits,
grant and system, as a combination's replay is. A test sluice passed on
the same files is so replayed, and the pass line counts it: `passed: 2
tasks (1 replayed)`. A test its runner never caches, such as a moon task
with `cache: false`, counts
[only on the commit it ran on](/reference/configuration/#flaky), so a
submission runs it again. Where the runner replays a test sluice holds no
such pass for, as one a run of an unclean worktree passed, exec says
`replayed with no result sluice recorded: <test>, …; running them
again`. It then runs those tests again in the worktree, with no replay,
waiting for room on the host as the first run did. Their
results stand in place of the replays, recorded as the first run's are,
and the summary, the exit and `--json` are of the two runs together. A
replay is never recorded as a run.

When the worktree holds exactly its head, with nothing modified, staged
or untracked, each test's result is recorded under its key as an open
run. A later submission's combination with the same key reads the
result on a branch that trusts open runs. Its runner replays the test
when the host's [`[[caches]]`](/reference/configuration/#caches)
share the runner's cache among the host's worktrees, the same condition
as between combinations. A worktree holding anything more runs the same
tests, records nothing, and says `not recorded: worktree is not clean`.

Before it runs, exec forecasts the head against the branch, as `sluice
submit --check` does, and says when it would conflict: `would conflict:
<files> with <what>`. It forms the forecast on the branch's revision it
read and on the submissions and combinations as this host last fetched
them, and fetches nothing. Where this host lacks the work of a queued
submission or a combination, as another host's that it never fetched,
exec forms no forecast and says nothing of one. The run goes on either
way, its exit is the run's, and nothing of the forecast is recorded.
`--json` carries it as `forecast`, in `--check --json`'s shape, or null
for a detached worktree and where this host could not form it. Beside
it, `copy` gives this host's copy of the branch's remote as `sluice
overview`'s `copies` gives each, `{remote, began, ended, refused}`, or
null for a branch in this host's own refs.

Where the branch is on a remote and this host's copy of the remote holds
no such branch, exec refuses, runs nothing and exits `2`, naming `sluice
overview` as the next step. A bolt another host made since this host
last fetched is such a branch. It fetches nothing to tell, so it can't say
whether the remote holds the branch: the next act that fetches, a
`sluice submit` among them, brings the branch to this host.

```console
$ sluice exec bolt/x
refused: this host's copy of origin holds no bolt/x: origin as fetched at 2026-12-12T09:58:02Z
```

On a branch with signers, exec refuses the tests where
this host signs as a signer the branch trusts that may not claim this
host's system. Such a signer's `systems` is empty, or names systems and
not the one the policy names for this host. The branch's gate would count
none of their passes, so exec runs nothing, records nothing and exits
`2`. It names the signer, what it may claim and what to change: a host
where agents run their tests signs as a signer whose `systems` name its
own ([`[signers]`](/reference/configuration/#signersname-who-may-sign-results)).
A command after `--` records nothing, so it runs.

```console
$ sluice exec main
refused: this host signs as box, which main's policy lets claim only linux-x64, not macos-arm64, the system this host is, so main's gate would count none of its passes; name macos-arm64 in [signers.box] systems, or sign as a signer that names it ([signing] signer)
```

A test that could not run is listed as `could not run: <test>: <why>`
and has no result, so nothing is recorded under its key. A test could
not run when its program could not be started or when it exits with a
code `[tests] not_run` names. A test that fails in a run the sandbox
refused something is a fail, recorded under its key, and exec says what
the sandbox refused after the run's lines:

```console
sluice's sandbox refused the run file-write-create /Users/me/.cache/tool/lock (by tool)
```

When a task a required test depends on runs and fails, and the task
runner skips the test for it, that task fails the test. exec lists the
task under
`failed:`, with the tests that failed on their own, and beneath it says
which test the task failed. It records the task's fail under its
key, as it records a test's, and exits `1`. It never names the skipped
test as not run: it never ran, and the task is the one to fix.

```console
$ sluice exec main
running the checks the worktree's own changes affect since c41e8f2 on main
…what the tests print…
failed: api:integration
  root:integration failed by api:integration, a task it depends on
recorded 1 result under its key for 8d41b6c
```

Under `--json`, `since` is the full revision the worktree's own changes
are read from, or `null` for a head that shares no history with the
branch, and for a command. `tasks` gives each test as `{task, hash,
outcome, recorded, replayed}`, `replayed` true for a test the runner
answered from its cache. `dependencies` gives each task that failed a
test as `tasks` gives a test, and `failed_by` gives each test a task
failed, `{task, by}`, `by` naming the tasks. Neither is in `missing`,
which lists only the required tests the run left without a result.
`left_out` gives each test the run left out as `{check, places}`,
`places` the pools it may run in, or as `{check, systems}`, `systems`
the systems the branch requires it on, or `[]` where it left out none.

`sluice exec <branch> -- <command>` runs any command the same way, with
`SLUICE_CHECKOUT`, `SLUICE_TMP` and the ports in its environment, and
exits with the command's exit code. It records nothing, and is not held
to `not_run`. Before the command, sluice equips the worktree as it
equips a combination's checkout, by the runner the branch's policy
names ([`sluice equip`](#sluice-equip)). Under moon, the command runs
once `moon setup` has, though it runs in place of moon's tasks. When a
step fails, the command never starts, and exec exits `3`, naming the
step and what it printed.

sluice's host process runs the tests or the command, as it runs a
combination's: `sluice exec` sends it the worktree, the arguments and
the variables of its own environment that a run keeps, `PATH`, `HOME`
and the locale among them, and prints what the run writes as it comes.
The run takes those variables, so it finds what the agent's own shell
finds. It also sends where the command's own credentials lie, by
`DOCKER_CONFIG`, `SSH_AUTH_SOCK` and the `XDG_` variables of its folders:
the run is [kept from them](/reference/configuration/#what-no-test-may-reach)
there, and gets none of those variables for it. Ctrl-C on `sluice exec`,
or the command killed, ends the run, gives its cores and memory back and
leaves the worktree's last result `stopped`; a `sluice exec` stopped while it waits for room is counted
nowhere. When sluice's host process stops, the run ends with it, and
`sluice exec` says that sluice's host process ended and exits `3`.

A `sluice exec` or a `sluice preview` that waits for room says why, once:

- `waiting: the host is full`: it starts once a run frees enough of the
  host's cores and memory.
- `waiting: a combination's run starts first`: the next room goes to a
  combination.
- `waiting: the host is drained; sluice undrain opens it`: the host was
  closed to new tests before a restart, by [`sluice
  drain`](#sluice-drain). It starts by itself once the host opens.

The runs that wait for room, of every repository on the host, wait in one
order, and the first starts first. Worktrees take turns. A run goes last
when it first waits, and once a run of a worktree starts, the worktree's
other waiting runs go last, in their own order. So a worktree with six
runs waiting starts one, and then each other worktree that waits starts
one before its second. A run asked for in any folder of a worktree is
that worktree's, and each preview takes a turn of its own. A run that got
its room and could not start, because another run had taken that room,
keeps its place. A combination's run is not among them: it starts first,
and takes turns with them. A combination that holds only takes that
nobody waits for goes after them all. Once its hour is over, each second
part of the room that frees is such a take's ([below](#sluice-branch)).
[`sluice status`](#worktrees-sluice-holds) lists the runs that wait, in
their order.

Where the host's settings say
[`[daemon] managed = true`](/reference/configuration/#daemon), a command
that waits for room as sluice's host process stops waits for the next one
too. It says `sluice: the host process restarts; this check waits for the
next one`, and asks it the same. It fails where none answers within three
minutes. Elsewhere it exits `3` as the host process stops, as a command
whose run started does everywhere.

Run suites through `sluice exec` so the agents on one host take turns
in its room rather than all running at once. A quick, narrow call,
such as a type check or one unit test, can run directly.

While it runs, `sluice overview` shows it as a check on the worktree,
never as a submission: how many of its tasks have ended under the moon
runner, or the command it runs, and when it started. When agents' checks
hold room, the host has none left for a run of the even share, and a
branch has a submission queued with fewer combinations under test than
its window, the branch's counts line says how many agents' checks hold
its queue back: `testing 2 at once (up to 3) · held back by 1 agent's
checks`. `sluice overview --json` gives that branch `held_by_checks`,
the same number.

What a run starts and hands to another process, a container above all,
stays up between runs, so the next run finds it. `sluice release`
[ends it](/guides/worktrees/#what-ends-with-a-release-and-what-stays).
`wt submit` releases the worktree before worktrunk removes it; on
plain git, run `sluice release` before `git worktree remove`.

## `sluice equip`

Before sluice runs anything in a working copy, a combination's checkout,
an agent's worktree or a preview's checkout, it equips that working copy
by the branch's policy, in this order:

1. [`[tests] toolchain`](/reference/configuration/#tests-how-tests-run),
   where the policy names one, whose output is the environment of every
   step after it.
2. Under the moon runner, `proto install --config-mode upwards`, where
   the working copy holds a `.prototools`: the tool versions it lists,
   installed.
3. `moon --version`, which has to say moon 2.6 or later.
4. `moon setup`.
5. `cargo fetch`, before a run whose policy says
   [`[executor] network = false` or `"localhost"`](/reference/configuration/#executor-what-the-tests-may-touch),
   where the working copy's top holds a `Cargo.lock` beside its
   `Cargo.toml`: every package the lock names, for every platform,
   fetched into the cargo home the run's environment names. sluice asks
   cargo offline first, and with the network only where the caches lack
   a package, so a warm cache costs no network call. Every call is
   `--locked`, so cargo fetches no package the lock doesn't name and
   never writes the lock.

Under the `command` runner, the toolchain and the fetch are the only
steps. Each step runs outside the executor, with the environment a run
of the branch's tests starts from and nothing else of the caller's. The
fetch isn't told it's offline, as the run's command is. The first step
that fails ends the sequence. A fetch that fails, the registry refusing
it or a lock its manifests outgrew, is a step that failed like any
other. A combination whose checkout could not be
equipped could not start: its tests are not run, each named with the
step and what it printed, and nobody is blamed. It counts toward no
runs in a row, and `sluice status <branch>` names the host and the
step until that host starts a run of the branch
([below](#runs-that-could-not-start)).

`sluice equip <branch>` runs those steps, through `moon setup`, in the
worktree it runs in, and nothing else. Where the policy it reads says
`network = false` or `"localhost"`, it runs the fetch too, so a worktree
a tool makes for an agent gets its crates before the agent's first run
kept off the network. Run it in a worktree sluice did not make, before
anything runs moon there by hand: a fresh clone, or a worktree a tool
made for an agent. A tool that makes worktrees for agents runs it in
each, so each one is ready as sluice's own checkouts are. Run from any folder of the worktree, it equips the worktree's top,
where its `.prototools` is.

```console
$ sluice equip main
equipping /home/me/wt/unit-a for main at c41e8f2
read main at c41e8f2 from this host's copy: origin as fetched at 2026-12-12T09:58:02Z
toolchain: passed
proto install: passed
moon --version: passed
moon setup: failed
  exited 1: error: no such toolchain
```

Each step gets its own line, saying how it went. A failed step's words
follow it, indented: sluice's reason, `exited 1` here, then what the
step printed. Under the `command` runner with no toolchain, it says
there is nothing to equip.

It reads the policy at the branch's current revision as this host last
fetched the branch, and fetches nothing. For a branch on a remote, the
line after `equipping` says which revision it read from this host's copy
of the remote and how old the copy is, as [`sluice exec`](#sluice-exec)
says it. `--at <revision>`
reads the policy at that revision instead, whether or not its
`[branches]` tables name the branch. The revision need not be one the
branch has landed, so a worktree made from another revision is equipped
as its own policy says.

`--json` prints one document on stdout and nothing on stderr:

```console
$ sluice equip main --at 2eb676c --json
{"branch":"main","copy":null,"revision":"2eb676c8e45d…","steps":[{"step":"toolchain","passed":true,"words":""},{"step":"proto install","passed":true,"words":""},{"step":"moon --version","passed":true,"words":"moon 2.6.1"},{"step":"moon setup","passed":true,"words":""}]}
```

`steps` lists each step as it ran: its name, whether it passed, and its
words, what it printed, its output then its error stream. Where the
policy keeps runs off the network, `steps` ends with `cargo fetch`. The
toolchain's words are its error stream alone, since its output is the
environment. `revision` names in full the revision whose policy was
read. `copy` gives this host's copy of the branch's remote that it read,
as `sluice exec`'s `copy` does. It is null for a branch in this host's
own refs, and under `--at`, which reads nothing of the branch.

It exits `0` when every step passed, or when there was none, and `1`
when one failed. It refuses, runs nothing and exits `2` for a branch it
can't read, a revision that is no commit here or holds no
`.config/sluice.toml`, and a folder in no worktree. Without `--at`, it
refuses a branch whose policy names no `[branches]` table for it. It
refuses a branch on a remote that this host's copy holds none of, as
`sluice exec` refuses it, with nothing fetched: `refused: this host's
copy of origin holds no bolt/x: origin as fetched at
2026-12-12T09:58:02Z`. Under
`--json` a refusal is the error document, with no `steps`.

It holds nothing: no ports, no record of the worktree and no room on
the host, and it never waits for room. Nothing of its own
is left once it answers, so `sluice release` there runs the policy's
release command, as in any worktree sluice holds nothing for.

sluice's host process runs the steps, with the variables of the
command's own environment that a run keeps, and `sluice equip` prints
each step as it ends. So a worktree is equipped with no toolchain and no
runner on the command's own `PATH`, where the toolchain puts them there.

## `sluice costs`

`sluice costs <branch>` shows what each check of the branch's gate costs
this host, beside what its tasks used in their last results here. Read
it to set a repository's
[`[costs]`](/reference/configuration/#costs-what-a-check-costs-a-host)
from what its checks use.

```console
$ sluice costs main
main at c41e8f2: a check with no cost takes this host's even share, 4 cores
#check-static: costs 1 core by #check-static
  root:fmt: measured 0.9 cores, 210.4 MiB at most, 12s, over 20 results
  root:licenses: no result measured here
cli:dist-aarch64-linux: costs 8 cores and 12 GiB by cli:dist-*
  cli:dist-aarch64-linux: measured 7.5 cores, 10 GiB at most, 6m 12s, over 4 results
cli:test: takes the even share, 4 cores
  cli:test: no figures: this host hides other processes' environments
```

Each check is named as the branch's `require` names it, with the cost it
takes on this host and the keys of `[costs]` that give it, or the even
share it takes on this host where no key names it. A cost larger than
this host's allocation is cut to the allocation, as a submission's run
of the check is counted, and it says what the keys declare:

```console
cli:dist-aarch64-linux: costs 6 cores and 8 GiB by cli:dist-*, which declares 8 cores and 12 GiB, more than this host's allocation
```

Beneath each check is each of its tasks: a task is its own one, and a
tag holds each task moon tags with it at the branch's revision. For each task, over its last twenty results on
this host that carry figures, it gives:

- cores, its CPU time over its wall time, the median of them;
- the largest peak memory, the most its processes held at once;
- the median wall time;
- how many results.

Replays measured nothing, so they're left out, and so are results other
hosts and pools signed, which are no measure of this host. A task with
no result here says so.

sluice reads a run's processes about once a second while it runs, and
keeps each check's CPU time and peak memory with its result: `cpu_ms`
and `peak_memory` on each check's row of `sluice status <n> --json`.
Under the moon runner, a process counts toward the task its
`MOON_TARGET` names, or the nearest of its parents' that names one. A
host that hides its processes' environments, as macOS does, shows
sluice no process's `MOON_TARGET`, so there it measures no check under
moon. Each such result keeps the reason its check has none,
`unmeasured`, and the run's own figures, every process of the run
counted, as `run_cpu_ms` and `run_peak_memory`. `sluice costs` gives
that reason in place of what it measured. Read
the costs of moon's checks on a Linux host. Under the `command` runner,
the run is its one check, measured on every host.

It reads the gate and `[costs]` at the branch's current revision as this
host last fetched the branch, and fetches nothing. It asks sluice's host
process for the results, starting it where none answers.

`--json` prints one document on stdout:

```console
$ sluice costs main --json
{"branch":"main","checks":[{"check":"cli:dist-aarch64-linux","cost":{"cores":8,"memory":12884901888},"keys":["cli:dist-*"],"tasks":[{"measured":{"cores":7.5,"peak_memory":10737418240,"results":4,"took_ms":372000},"task":"cli:dist-aarch64-linux"}]},{"check":"cli:test","share":4,"tasks":[{"task":"cli:test","unmeasured":"this host hides other processes' environments"}]}],"revision":"c41e8f2a91d0…","share":4}
```

`share` is this host's even share in cores. A check with a cost gives
`cost`, the cores and the memory in bytes it takes on this host, and
`keys`, and where its keys declare more than this host's allocation,
`declared`, what they declare. A check with none
gives `share` instead. Each task gives `measured`, with `cores`,
`peak_memory` in bytes, `took_ms` and `results`, or `unmeasured` with
the reason its results carry no figures, or neither where it has no
result here.

It exits `0`, and refuses and exits `2` for a branch this host's copy
doesn't hold and for one whose policy names no `[branches]` table for
it. What it shows decides nothing: each run counts against the host at
the cost its policy declares, whatever it measured.

## Worktrees sluice holds

A worktree keeps its ports and what its runs left running until it is
released, however long since its last run: sluice cannot tell an agent
that is thinking from one that is gone. `sluice status` with no argument
lists every worktree it holds in the repository, with its branch, its
last run, how that run ended and its ports, so a person or a tool can
release one with `sluice release --worktree <path>`. `--json` gives the
same as one document, a `worktrees` list with `worktree`, `branch`,
`last_run`, `ports`, `removed`, once a run there has ended,
`last_result`, and, once the early check found one, `base_check`.

```console
$ sluice status
worktrees held until released:
  /home/me/wt/unit-a  feature/concurrent-units  last run 2026-10-14T09:12:40Z  last result passed on 1a2b3c4, recorded  SLUICE_PORT_DB=20001 SLUICE_PORT_WEB=20000
  /home/me/wt/unit-b  feature/concurrent-units  last run 2026-10-11T16:03:05Z  last result command failed on 5d6e7f8  SLUICE_PORT_DB=20003 SLUICE_PORT_WEB=20002  no longer merges with feature/concurrent-units at 9a8b7c6: src/lib.rs, README.md, by 3c4d5e6, 7f8a9b0
release one with: sluice release --worktree <worktree>
```

After the worktrees come the `host:` line, as [`sluice
overview`](#sluice-overview) prints it, each combination that waits for
room on the host, and each `sluice exec` and preview that does. Both
lists hold the runs of every repository on the host, the first to start
first:

```console
host: 16 of 16 cores held, memory not declared · 1 queue, 3 agents · waiting: 2 combinations, 3 agents
combination 1: main of /home/me/shop/.git · since 2026-12-29T14:02:10Z · 1 run of its repository under test
combination 2: bolt/x of /home/me/shop/.git · since 2026-12-29T13:40:00Z · takes main in and nobody waits for it: it goes last until 2026-12-29T14:40:00Z
waiting 1: /home/me/wt/unit-b → feature/concurrent-units
waiting 2: preview/2eb676c8e45d of /home/me/shop/.git → main
waiting 3: /home/me/wt/unit-a → feature/concurrent-units
```

A `combination` line names the branch and its repository, says since when
the run waits, and then says why:

- `<n> runs of its repository under test`: it waits for its turn. The
  repository with the fewest runs under test is first.
- `takes <base> in and nobody waits for it: it goes last until <time>`:
  it holds only takes that sluice made. Every other run that could start
  goes before it, until the time it gives.
- `takes <base> in: each second part goes to it`: that time has passed, so
  each second part of the room that frees goes to such a take.
- `its repository's pass has run for 5 minutes: no room is kept for it`:
  it keeps its place, and others start meanwhile.

A `waiting` line names the worktree that asked, or the preview and its
repository, and the branch. `--json` gives the two lists as
`room.combinations` and `room.in_line`, with the fields of [`sluice
overview --json`](#sluice-overview).

`last_result` says how the last `sluice exec` in the worktree ended:

| field | |
|---|---|
| `at` | when it ended; `last_run` is when it started. A run under way, or one whose `sluice exec` was killed, has no `last_result` |
| `head` | the worktree's commit it ran on, in full |
| `kind` | `checks`, or `command` for `sluice exec <branch> -- <command>` |
| `outcome` | `pass`, `fail`, `timed_out`, `lost` (the run stopped without saying how it ended) or `stopped` (ended by its caller) |
| `recorded` | its results are kept for their keys, so a submission of `head` reuses them. Never true for a command, or for a run with files changed and not committed. Never true when a commit or an edit was made while it ran: it names the commit it started on. Never true for a run that timed out, was lost or was stopped |
| `tasks` | for a run of the checks that reported, each task as it ended: `target` and `state`, `passed`, `failed` or `replayed` |
| `reused` | for a run of the checks that reported: true when `recorded` is, every check passed, the branch's gate trusts the executor it ran under, and the runner caches at least one of the tests that passed. A submission of `head` then replays the results of its cached tests rather than running them again. It runs a test the runner never caches again, so `reused` is false when every test that passed is one |

The next run replaces it, and `sluice release` removes it with the rest.
A worktree's head is ready to submit when `kind` is `checks`, `outcome`
is `pass`, `recorded` is true and `head` is the worktree's head now. Its
files may have changed since; that is for the reader to check, since
sluice reads nothing from the worktree to list it.

Unless the host's settings turn it off, sluice host runs the
[early check for conflicts](/reference/configuration/#conflicts).
It checks each worktree it holds whose head has work its branch lacks,
once in each interval, and keeps what it found as the worktree's
`base_check`. Where the head no longer merges with the branch,
`sluice status` says so at the end of the worktree's line. It names the
branch's revision it merged onto, the files in conflict, and, after
`by`, the short form of each of the branch's commits that changed them,
with `and <n> more` where the finding names only ten:

| field | |
|---|---|
| `at` | when a check found it; a later check that finds the same keeps it |
| `branch` | the branch it checked against, the one the worktree's last `sluice exec` named |
| `onto` | the branch's revision it merged onto, as this host fetched it, in full |
| `head` | the worktree's commit it merged, in full |
| `merges` | whether `head` merges onto `onto`, as a combination of the two would be formed |
| `paths` | where it doesn't merge, the files in conflict; left out where it merges |
| `commits` | where it doesn't merge, the commits of `onto` that `head` lacks and that changed one of `paths`, newest first and ten at most, each with its `revision` in full and its `subject`, the first line of its message; left out where it merges |
| `more_commits` | how many more such commits there are than `commits` names; left out where there are none |

Each check replaces the last, a worktree with no work left or whose
folder is gone loses it at the next check, and `sluice release` removes
it with the rest. It decides nothing: a submission still finds a
conflict at its own forming, whatever the check said.

A worktree sluice holds nothing for, one where no `sluice exec` ran or
one already released, is released all the same. `sluice release` there
runs the release command the policy of the repository's default branch
names, at the branch's revision as this host last fetched it, in the
worktree and with no ports, and sluice keeps nothing for
the worktree after. It exits `0` when the command passed and `1` with
what the command printed when it failed, and says `nothing to release`
only when the policy names no release command. So a driver that removes
the worktree after `sluice release` ends what the worktree's own
commands started, whether or not they ran under `sluice exec`.

A worktree's `sluice release` asks sluice's host process, and only one
that answers: it starts none. Where none answers, it says `no sluice
host answers: nothing was released`, or with `--json` prints
`{"worktree", "released": false, "reason"}` with those words, and exits
`0`. It frees nothing, runs no release command, reads no repository and
starts no git. A host process never ends while it holds a worktree's
ports or runs, so nothing held is left behind; a worktree whose folder is
gone is released by the next host process.

A worktree that has checked out a branch sluice lands on is named
too, whether sluice holds anything for it or not. sluice moves that
branch under it and leaves its files as they were, so `git status`
there shows each landing undone. `sluice status`, `sluice overview` and
`sluice protect` warn of it, and in `--json` its entry carries
`holds_queued_branch`, the branch. Nothing else changes: the landing
goes through, and the worktree is left as it is. Look at the branch from
a detached worktree instead; see
[worktrees beside sluice](/guides/worktrees/).

```console
$ sluice status
no worktree holds ports or runs here
warning: /home/me/repo/main has main checked out: sluice moves main under it and leaves its files behind; look at it from a worktree switched with git switch --detach
```

A worktree removed without a release is no agent's. The next `sluice
exec` on the host, or the next round, releases it from what sluice
holds for it. The release command its last run stored runs once, in its
scratch directory, with its ports and the environment its runs had.
Neither the toolchain nor the policy is read again, since the directory
they would run in is gone.
Whatever that command does, the worktree's runs end, its ports are free,
and it is never tried again. A release that tears a stack down by name
or port still does. One that reads files from the worktree finds none
and fails, and what it would have removed is left for a person to find.
That command says so first. The branch's log says it is `gone`, with how
its release went, once:

```console
$ sluice exec feature/concurrent-units
freed /home/me/wt/unit-c: it no longer exists; its release ran once from its scratch directory; its runs ended, its ports free
running the checks the worktree's own changes affect since 1a2b3c4 on feature/concurrent-units, now at c41e8f2
…
```

When its release fails, sluice says `its release failed once from its
scratch directory:` and what it printed; when its runs stored none, `it
had no release to run`.

Until then, `sluice status` lists it as removed.

A worktree's `sluice release` whose release command fails exits `1`
with what the command printed. The worktree keeps its ports, and
`sluice status` lists it with what failed until a `sluice release`
succeeds. No round releases it: `sluice release --accept-failure` frees
its ports and ends its runs without the release command, and leaves the
worktree. In `--json` its entry carries `release_failed`: `failed`,
`tries`, `at` and `stopped`.

## Checkouts held because their release failed

When a combination's checkout can't be released, its release command
failing, the checkout stays, held. The branch's record names it with what
failed and how many times it was tried. The next rounds try it again, one
try a round, as many times as the branch's
[`release_retries`](/reference/configuration/#release_retries)
allows, then stop and say it is held. A held checkout never holds its
branch: the same rounds land what passed, deliver outcomes and test the
next combinations in other checkouts. `sluice step` says each try that
failed in the round it asks for, and a waiting submit or `sluice wait`
each try in its branch's rounds, and the hold once:

```console
could not release sluice/try/main/48 (try 2 of 4): the release command of /home/me/repo/.git/sluice/.places/sluice+2Ftry+2Fmain+2F48 ended exit status: 2: usage: scripts/preview up
sluice/try/main/48 is held: its release failed 4 times: … `sluice release sluice/try/main/48` runs it again; `sluice release sluice/try/main/48 --accept-failure` frees it without
```

`sluice status <branch>` lists the branch's held checkouts, and
`--json` as `held_checkouts`, each with `place`, `failed`, `tries`, `at`,
`stopped` (tried no more) and, on a branch on a remote, the `host` that
made it:

```console
$ sluice status main
main at b7d2e94 · 0 in the queue · testing 0 at once (up to 2)
held checkouts, whose release failed:
  sluice/try/main/48  4 tries, held, last at 2026-10-23T09:14:02Z
    | the release command of /home/me/repo/.git/sluice/.places/sluice+2Ftry+2Fmain+2F48 ended exit status: 2: usage: scripts/preview up
release one with: sluice release <checkout>, or without its release command: sluice release <checkout> --accept-failure
```

Once you have fixed what the release needed, `sluice release
sluice/try/main/48` runs it once more, whatever its tries; it exits `1`
and stays held if it fails again. `sluice release sluice/try/main/48
--accept-failure` gives up on it: its runs end, the checkout sluice made
is removed, whether or not git still lists it as a worktree, and its
ports are free. The release command is not run, so whatever it would
have removed is left. A checkout is released on the
host that made it. A held checkout doesn't keep its host from claiming:
the host claims runs of its branch as any other does, in other
checkouts. The held one keeps its ports and disk until it is released.

A checkout is gone when someone deleted its directory, or when git no
longer lists its directory as a worktree, as git leaves one whose removal
it stopped part way. Held or not, a gone checkout has the release its run
stored run once from its scratch directory by the next round. sluice
removes what is left of its directory, the checkout is freed whatever the
release did, and it is logged `gone`.

A held checkout also shows wherever you watch the queue, on every host.
[`sluice overview`](#sluice-overview) names it under its branch.
[herdr](/guides/herdr/) and the
[Claude Code board](/guides/claude-code/) show it under `RELEASE
FAILED`. Each says what failed and gives the commands that release it.
They show a worktree or a preview held because its release failed the
same way. A checkout the next round still tries shows only in `sluice status`.

## `sluice overview`

`sluice overview` shows every branch of the repository that has a
queue. It starts nothing, releases nothing and writes nothing: sluice's
host process answers it ([one-shot reads](#one-shot-reads)).

```console
$ sluice overview
feature/concurrent-units at c41e8f2 · 2 in the queue · testing 1 at once (up to 4)
  sluice/try/feature/concurrent-units/9 is held: its release failed 4 times: usage: scripts/preview up
    sluice release sluice/try/feature/concurrent-units/9 runs it again; sluice release sluice/try/feature/concurrent-units/9 --accept-failure frees it without
  testing feature/concurrent-units + #13 Batch review cards + #14 forecast · 3/5 tasks · running tests:t-cards 2m10s · 6m02s of 15m
  2026-10-16T09:15:02Z  landed #12 Fix the forecast's dates as c41e8f2
  2026-10-16T09:11:40Z  blamed #11 sidebar on 9a03c1e
checking /home/me/wt/unit-a → feature/concurrent-units 3/8 since 2026-10-16T09:17:02Z
host: 10 of 16 cores and 8G of 64G held · 1 queue · 1 agent
2 worktrees held · 0 previews
```

The `host:` line says the cores and memory the host's runs hold of its
allocation, then how many runs hold them, the combinations under test as
`queue` and the agents' checks as `agent`. While any wait for room it
says how many, `waiting: 1 combination, 2 agents`, ending `an agent's
next` where the next contested run is an agent's check's. A count of
none is left out. While the host is [drained](#sluice-drain) it ends
` · drained`, and `sluice overview` prints it even with nothing running. It counts no runs against `[runs] max`:
the allocation is the room, and runs that cost less than the even share
may outnumber `max`. A run holds memory only where a check of it
declares some in `[costs]`, so where the runs hold none it reads
`host: 12 of 12 cores held, memory not declared`, never that the
allocation's memory is free. `sluice status` with no branch gives the
same words, and so does the overview for each host serving the remote.

The overview names each submission by its number and the subject its
submit gave it, or, where it gave none, the branch it was submitted
from. A line
names a submission so once; the same number again on that line stands
alone. `sluice status` and `sluice` with no command name them the same
way. A subject is shown on one line: each run of line breaks or other
control characters in it is shown as one space.

Under a branch's line come the checkouts, worktrees and previews of
that branch [held because their release failed](#checkouts-held-because-their-release-failed).
Each says how many times its release failed and the last line of what
failed, then gives the commands that run its release again or free it
without.
A checkout another host made is held on that host, and its commands are
given to run there. One whose branch has no state comes after the
branches, under `<branch> · no records`.

After them comes each check that failed [after a merge](#the-checks-after-each-merge)
and hasn't passed since, with the commit it failed at and what failed:

```console
  #check-e2e failed after the merge at 4f1c9ae: cli:e2e failed
    sluice status main has its log
```

After them come the writes sluice's protection refused on the branch in
the last day, the three refused last, each with how many times, the
host, the last time and the command. Where more were refused, a last
line says how many and to run `sluice status <branch>` for them all.

When another host runs the branch's queue, the branch's lines
end with the pull requests this host follows, as `sluice status
<branch>` lists them: a heading naming the host that runs its queue, then each
request beneath it, such as `#41 Add the export · submission 1406 there · queued
behind #38`. sluice's host process reads each from GitHub at most once
in a quarter of `[forge] discovery`, and `sluice overview`, alone or
watching, shows them as this host last kept them, asking GitHub nothing
itself.

A branch [deleted](#sluice-branch) keeps its record, and the overview
shows it as `<branch> is gone, last at <revision>`, the revision it was
last seen at, with its latest landings under it. One with nothing
queued, under test or recent, and nothing of it held, is named on one
line after the branches instead, `gone, nothing queued or recent:` and
each such branch.

A branch whose policy, revision or state couldn't be read is shown as
`<branch> could not be read:` and what refused it, in its own words,
such as a policy sluice no longer accepts. Every other branch is shown
as usual. The overview fails whole only when it can't list the
branches' state at all.

`--json` prints one document, `sluice/overview@1`, for a pane, a status
line or a script. Fields are only ever added to it.

| field | |
|---|---|
| `schema`, `host`, `repository`, `at` | the schema, the host's name, the repository's git directory, and when it was read |
| `branches[]` | each branch with a queue: `branch`, `at` (its revision as last seen), `version` (moves on every write), `window`, `parallel`, `remote` and `depth` (submissions still queued, waiting, testing, passed or landing). `remote` is the name of the git remote the branch's policy lands it on, as the policy writes it, never its URL; a branch kept in this host's repository has none. The branches come in the order the default branch's policy names them |
| `branches[].candidates[]` | each combination: `id`, `submissions`, `revision`, `state`, `started`, `limit` (seconds), `targets` (the tests the branch requires), `executor`, `ran`, `replayed`, and `failed`, each failed test with where its output is kept |
| `branches[].candidates[].failed[].flaky` | a test read as failed because its inputs both passed and failed. `here` is what this run gave, `at` when its result was recorded and `host` the host that ran it. `other` is the result it contradicts: its `outcome`, `at`, `host`, `branch`, `combination` and `log`. A submission's `failed` in `sluice status <id> --json` gives the same. Records written before `at` and `host` leave them out |
| `branches[].candidates[].tasks[]` | while a combination is under test with the moon runner, each of its tasks: `target`, `state` (`waiting`, `running`, `passed`, `failed` or `replayed`), and, once known, `started`, `ended` and `exit`; left out when nothing has been said of them |
| `branches[].submissions[]` | each submission still queued, as `sluice status <id> --json` prints it |
| `branches[].recent[]` | the branch's last ten `landed`, `blamed` and `conflict` lines of its log, oldest first, exactly as written |
| `branches[].recent_from` | each submission the recent lines name, a landing's `ids`, a blame's `id` and a conflict's `id` and `with`, mapped to the worktree it came from, as its `from.worktree` says, a pull request's as `pull/<n>`: `{"12": "fix-a", "13": "pull/41"}`. It's `{}` when the branch has no recent lines |
| `branches[].recent_subjects` | the subject each submission `recent_from` names was given at its submit, as written, whether it is still queued or has moved to the finished records: `{"12": "Batch review cards"}`. A submission whose submit gave none has no key, and a reader names it by `recent_from`. It's `{}` when no recent submission has a subject |
| `branches[].recent_paths` | the folder each submission `recent_from` names was submitted from, as its `from.path` says, for one still in the live records, a blamed or a conflicting one: `{"13": "/work/app/fix-a"}`. A landed submission, and a pull request's, have no key |
| `branches[].recent_failed` | the checks each blamed submission the recent lines name failed, in its record's order, for one still in the live records: `{"13": ["cli:test", "core:test"]}`. It's `{}` when the recent lines name no blame |
| `branches[].home` | whether the branch lives on a remote or on this host, as `sluice status <branch> --json` gives it: `at`, the remote's name or `here` |
| `branches[].waits` | while a decision of the branch waits for the cloud to order it: `since`, when it began to wait, and `what`, such as `#12's landing`. It isn't in the other fields yet. Left out otherwise |
| `branches[].gone` | `true` where the branch is gone from this host: its record stays, and the host holds no revision of it, as after [`sluice branch delete`](#sluice-branch). `sluice status <branch>` answers it all the same. Left out otherwise |
| `branches[].held_by_checks` | while agents' checks hold the branch's queue back, the number of them its counts line names: the host has no room for a run of the even share, an agent's check holds some, and the branch has a submission queued with fewer combinations under test than its window. Left out otherwise, so a reader says a queue is held back exactly when the counts line does |
| `branches[].after_merge` | on a branch whose table has an [`after_merge`](/reference/configuration/#after_merge) list, where the list stands and what of it failed, as `sluice status <branch> --json` [gives it](#the-checks-after-each-merge). Left out for a branch with no list |
| `branches[].held` | while the branch is held ([`sluice branch`](#sluice-branch)): `read`, the revision it is read at, `lacks`, the landing that revision lacks, and `since`; left out otherwise |
| `branches[].held_checkouts[]` | the branch's checkouts whose release failed, as `sluice status <branch> --json` lists them: `place`, `failed`, `tries`, `at`, `stopped` (tried no more: held) and, on a branch on a remote, the `host` that made it. Every host of the drive lists them. It's `[]` when there are none |
| `branches[].refused_writes[]` | the writes sluice's protection refused on the branch in the last day, one for each `command` and host, the last refused first, as `sluice status <branch> --json` lists them. Each has `host`, `ref`, `command`, `times`, `first` and `last`, and the last refused write's `from` and `to` (`null` for a deletion). `command` is what wrote and which type of rule refused it, in the host process's words, such as `git, under a [branches] table that names the branch`, and holds no word of the command that ran; `to` is zeros where the write named no commit that the host holds. `times` is how many of its writes were refused. Every host of the drive lists them. It's `[]` when there are none. A tool that watches the host reads them here, or from `sluice status <branch> --json` |
| `branches[].taken_in_by` | when another host runs the branch's queue and this host follows any of its pull requests: `{"host"}`, the host that runs it, which takes its pull requests in, or `null` where no host keeps it yet, as `sluice status <branch> --json` gives it. Left out otherwise |
| `branches[].pull_requests[]` | beside `taken_in_by`, each pull request this host follows into the branch whose submission its own queue doesn't hold, as `sluice status <branch> --json` lists them: `pull_request`, `title`, `from` (the branch it's opened from), `head`, `draft`, `state` (the check's title, `waiting` where none stands, or `landed` or `closed without landing` once found so), `queue` (the check's [`sluice:queue` block](/guides/pull-requests/#what-sluice-posts), or `null`) and `read_at`, when a process on the host last read it from GitHub. A watch's documents carry them as this host last kept them, and `read_at` says how old each is. Left out with `taken_in_by` |
| `branches[].unread` | when the branch's policy, revision or record couldn't be read: what refused it, in its own words. Nothing else of the branch is read, so its other fields are empty; left out otherwise |
| `sessions[]` | the worktrees held, each with how its last run ended (`last_result`) and what the early check last found (`base_check`), and those that have checked out a branch sluice lands on (`holds_queued_branch`), as `sluice status --json` lists them |
| `sessions[].run` | while a `sluice exec` runs in the worktree: `started`, `command` for a run of a command, and `tasks`, as a combination's, while the moon runner says them |
| `previews[]` | the previews on the host, as `sluice previews --json` lists them |
| `set_up` | `false` on a watch's last line, where the repository has no sluice: no branch has a queue, and no branch here or a remote's as last fetched holds `.config/sluice.toml`. Left out otherwise |
| `room` | the host's room: `bound` (`[runs] max`), `queue` (the combinations under test, and those about to start), `sessions` (every `sluice exec` and preview command running on the host) and `reserve` (the even shares of cores `[runs] reserved` keeps from `sluice exec` and previews). `cores` gives the host's cores: `allocation` (the cores sluice may use), `queue` and `sessions` (the cores those runs hold, each at its cost), `reserve` (the cores kept from `sluice exec` and previews) and `share` (the even share, the cores a check with no cost takes). `memory` gives its memory in bytes: `allocation`, `queue` and `sessions`. A host process older than costs gives neither. `waiting` gives the runs waiting for room by kind, as sluice's host process holds them: `queue`, the repositories with a combination that asked for room and has not started, until a pass of its repository no longer asks for it, and `sessions`, every `sluice exec` and preview command waiting. `turn` is whose the next run a combination and an agent's check both want is: `queue` or `sessions`. `repositories` gives each repository on the host with a run under test or waiting, by its git directory: `under_test`, its runs holding room of any kind, and `waiting`, its runs waiting. `in_line` lists every `sluice exec` and preview command that waits, the first to start first, each with its `repository`, by its git directory, its `worktree`, or its preview's name, and its `branch`. `combinations` lists every combination that waits, the first to start first, each with its `repository`, by its git directory, its `branch`, `asked_at`, when it came to wait, `under_test`, its repository's runs under test, and `why`: `turn` (it waits for its turn), `goes_last` (it holds only takes that nobody waits for), `second_part` (such a take past its hour, to which each second part goes) or `long_pass` (its repository's pass has run for five minutes, so no room is kept for it). Such a take also has `takes`, the branch it takes in, and `hour_ends_at`, when its hour ends. A host process older than this list gives none. A run that frees goes to the repository with a combination waiting and the fewest under test. Among equals it goes to the one that has waited longest, and so it does among the branches of one repository. A take that nobody waits for goes last ([`sluice branch`](#sluice-branch)). `drained` is when the host was [drained](#sluice-drain), left out while it's not. Where no host process answers, nothing waits, `turn` is `queue`, and `repositories`, `in_line` and `combinations` are empty |
| `hosts[]` | for a repository with a branch on a remote, each host of the drive serving it, by what it last said over its connection to the drive's store: `host`, `signer`, `system`, `held` (the runs it holds), `room` (the runs of its `[runs] max` it has room for), `allocation` and `holds` (its gate's allocation and what its runs hold of it, each `{cores, memory}`, memory in bytes), `drained` (`true` while it's [drained](#sluice-drain), when it gives no `allocation` or `holds` and has room for no run; left out otherwise), `lapsed` (it has not been connected for longer than `alive`, so none of its room is free) and `at` (when it was last seen connected). |
| `copies[]` | this host's copy of each of the repository's remotes, which sluice host fetches only when an act needs it: `remote`, and `began` and `ended`, when its last answered fetch began and ended, `null` where none is kept. The copy's age is the time since `began`. `refused` holds the remote's words while a later fetch's refusal stands, and is `null` otherwise. sluice host keeps them in its own state, so a restart keeps them |
| `host_process` | sluice's host process that answers, which runs the rounds and holds the room: its `version`, `null` where its package names none; the `revision` and the `build` it names in [`--version`](#sluice---version); its `pid` and `since`, when it started; and `daemon`, `true` where it is [`sluice daemon`](#sluice-daemon). `null` where none answers. `host` stays the host's name |

A combination's `tasks` say how far its tests have got and decide
nothing: its result is still read from the finished run. Each round
updates them, about every 3 seconds while a submission waits, from
what moon writes as each task ends, and they go once the combination
is no longer under test. They are kept on the host that runs the
combination, so another host shows none. The `command` runner has one
test, the run itself, and gives none.

`sluice status` and a waiting submit say a combination's progress as
the text form does. It counts the tasks that have ended and names up to
three running ones, longest first, with how long each has run. Then it
gives the combination's time against its limit. A running task's time
starts when moon printed that it had started, which the run notes as
its output arrives. Where no tasks are kept, the text gives the
combination's time alone.

A check's `run` comes from the host's own state, written by its `sluice
exec` as each task ends, and goes when the run ends; its `last_result`
then says what it is worth. Like a combination's tasks, it decides
nothing.

The branches come in the order of the `[branches]` tables of the
policy on the default branch, the branch the repository's HEAD names.
A pattern's branches stand together where the pattern does, in name
order, and branches no table names come last. Each branch's gate is
still its own policy's.

`--json --watch` prints the document as one line at once, and again
each time anything in it but `at` changes, until stopped. It follows
sluice's host process on a subscription of its folder, and reads
nothing itself. The host process reads the queue about once a second
while a watch follows it. `--json --watch --stdin` serves the folders
that its input names on one subscription: an input line `add <folder>`
adds a folder, and `remove <folder>` removes it. Each line it prints is
one folder's document with `folder` in it.

When the early check finds that a worktree's `base_check` changed, the
host process sends each subscription to the repository a new document,
and a check that finds what the last found sends none. So a tool that
follows the repository, as flume does, reads each worktree's finding in
the document's `sessions[]`, with no ask of its own.

An input line `worktree <folder>` follows the worktree that holds the
folder, and `remove <folder>` ends the follow; an `add` of the same
folder keeps it. For it the watch prints a
line `{"worktree": {...}}` at once, and again each time the worktree
changes: a commit, a checkout, a remote set, or a landing that moves a
branch it counts against. The line holds:

| Field | What it is |
|---|---|
| `folder` | The folder named on the input. |
| `repository` | The repository's common git folder, absolute, with no links. `null` for a folder in no repository, whose one line ends its follow. |
| `set_up` | Whether sluice serves the repository. `false` for a folder in no repository, or in one with no policy and no state, whose one line ends its follow. |
| `top` | The worktree's top. `null` in a bare repository or its git folder. |
| `branch` | The branch checked out. `null` for a detached head. |
| `head` | The commit of the head. `null` where the branch has no commit yet. |
| `ahead` | For each branch the overview lists at a revision, how many commits of the head aren't on that revision. |
| `behind` | For each branch the overview lists at a revision, how many commits of that revision aren't on the head. |
| `remotes` | Each remote's address as it's configured, before any `insteadOf`. |
| `error` | Present only where the last read failed, in its words. The other fields stay as the last read that didn't fail gave them, and the host process reads again at the next change or within a minute. A read that fails ends no follow. |

The host process reads the worktree's line itself, with no git, at each change of
the repository's refs, `HEAD`s or `config`, and once a minute. It
counts `ahead` and `behind` of a branch again only once the head or that
branch's revision has moved, so a read where neither moved walks no
history. A line the same as the last one isn't printed again.

The watch ends when its input ends and it serves no folder and follows
no worktree, or when it is stopped, and exits `3` where the host process
ends under it. A reader finds what happened since its last line by
comparing `recent`. A branch's revision is the one it was last seen at,
never fetched, so a branch on a remote costs it nothing to watch.

The watch ends where the repository has no sluice: no branch has state,
and no branch here, nor any remote's as last fetched, holds
`.config/sluice.toml`. Its last line is the overview with `"set_up":
false`, and it exits `0`. Nothing is fetched to tell, and a policy
written in a worktree but committed on no branch doesn't count. A
repository set up with nothing submitted yet is watched as usual.
Every watch of the repository prints that same last line and ends too.

A submission's `from.path` names the worktree it came from, so a pane
or a session can find its own submissions in the document.

## `sluice` with no command

`sluice` alone shows where this worktree stands, cut from the overview
to the worktree by the path it submits from, or, for a pull request, by
the branch it was opened from: its latest submission
still queued, or else the latest the branches' recent lines name; each
branch's counts; its place; and the commands that follow. Like the
overview it reads the state alone and writes nothing, so a status line
may run it every few seconds.

```console
$ sluice
worktree cards (agent-2) at /home/me/shop.cards
#14 Forecast concurrent units to feature/concurrent-units · testing
feature/concurrent-units: 2 in the queue · testing 1 at once (up to 4)
place: SLUICE_PORT_WEB=20000 · last run 2026-10-16T09:16:44Z
next: sluice status 14
next: sluice withdraw 14 --as agent-2
```

`--json` prints one line, `sluice/home@1`, whose fields are only ever
added to: `worktree` (`path`, `branch`, `agent`), `submission` (`id`,
`branch`, `state`, `failed` with each test's `log`, `landed_as`, and
`subject`, the submit's words as written, or null where it gave none),
`branches[]` (`branch`, `depth`, `testing`, `parallel`, the overview's
counts, and `unread` as the overview gives it), `place` (`ports`, `last_run`) and `next`. Outside a worktree
sluice can submit from, `worktree`, `submission` and `place` are null.
A submission from before `from.path` was recorded names no worktree and
is not shown. A pull request still waiting for review or checks has no
submission yet; `sluice submit <branch> --status` follows it.

## `sluice check`

`sluice check <revision> --check <name>` runs named checks at a revision
that a branch has landed. It's for a check that is too slow for a merge,
such as an end-to-end suite, wanted for one revision when you ask. The
revision is a commit, whole or shortened, or a tag. Each `--check` names
a task, or a tag of the runner's with its `#`:

```console
$ sluice check v0.42.0 --check '#check-tools' --check '#check-e2e' --wait
v0.42.0 is 4f1c9ae, landed on main
  #check-tools  linux-x64  pool forge  passed   6m12s
  #check-e2e    linux-x64  pool forge  passed  11m40s
```

| Flag | What it does |
|---|---|
| `--check <name>` | A check to run there. Give it once for each; at least one is needed. |
| `--branch <branch>` | The branch that holds the revision. Left out, it's the repository's default branch. |
| `--wait` | Follow the checks until each has ended, and exit by them. Each change is said on stderr. |
| `--timeout <time>` | With `--wait`, stop waiting after this long, as `90s`, `9m` or `1h30m`. The checks go on. |
| `--again` | Run each named check once more, even where it passed there or runs there now ([below](#run-a-check-again)). It takes no `--status`. |
| `--status` | Say where each check stands there, and ask for none. It takes no `--wait` and no `--timeout` ([below](#where-a-check-stands)). |
| `--json` | Print one document, in the form below. |

The ask is written to the store, and the host that runs the
branch's queue starts the runs. They run under the policy the branch has
now, where [`[runs_on]`](/reference/configuration/#runs_on-where-a-check-may-run) lets each check
run and on the systems
[`systems_for`](/reference/configuration/#branchespatternsystems_for)
names for it. Each result is signed and recorded under the revision.

Only an ask starts these checks. You make one with `sluice check`, and a
landing asks for the checks that the branch's
[`after_merge`](/reference/configuration/#after_merge) names. No tag and no
clock asks for any. No merge waits for them. A combination's run takes room before them, and
a failure blames no submission. Nothing takes an ask back: once asked,
the checks run to their end, whether or not anyone waits.

Nothing runs twice unless you give `--again`. A check that is running at the
revision is joined, and one with a trusted pass there is answered from its
record. One that failed runs again when you ask again. A wait asks once, so
a check that fails while you wait isn't run again. A test its runner never
caches is answered [only from its results at the
revision](/reference/configuration/#flaky).

A check that no machine may run now is answered as waiting, with why:

```console
$ sluice check v0.42.0 --check '#check-e2e'
v0.42.0 is 4f1c9ae, landed on main
  #check-e2e  linux-arm64  waiting
    no machine may run it now: it may run only in the pool forge, which has no runner for linux-arm64
```

sluice refuses a revision the branch doesn't hold, the name of a branch
in place of a revision, and a name that no task of the revision has. It
asks for nothing then, not even the other checks named.

### Run a check again

A check's files can go missing after it passed: your cache dropped them, or
a tool refuses the landing for want of them. With `--again`, the check runs
once more at that revision and [pushes its
files](/reference/configuration/#cache-the-push-of-a-runs-files) again:

```sh
sluice check 4f1c9ae --check cli:build --again --wait
```

Each command with `--again` is a request of its own, with one run for each
system. The run takes no saved answer of the task runner, and it is signed
and recorded as any other. `--wait` follows that run and exits by it, not by
the earlier pass.

Its result changes nothing that sluice decides. No merge, no replay and no
plain `sluice check` reads it, whether it passed or failed. It does one thing:
for 7 days, a landing that would copy the check's
[`Sluice-Signed-Result`](/reference/state/#the-signed-results-a-landing-names)
names the new run instead. A commit that has landed keeps its trailers, so the
next landing is the one that names it.

### Where a check stands

With `--status`, `sluice check` says where each check stands at the
revision and asks for none. It's a [one-shot read](#one-shot-reads): it
starts no run and no host process, and asks no remote and no task runner.

```console
$ sluice check 4f1c9ae --check '#check-tools' --check '#check-e2e' --status
4f1c9ae, landed on main
  #check-tools  linux-x64  pool forge  passed     6m12s
  #check-e2e    linux-x64              not asked
```

It reads the results that count for the branch and what was asked for on it.
A task with a trusted pass or fail at the revision reads as `passed` or
`failed`, even though nobody asked for it. A check with neither a result
nor an ask that stands reads as `not asked`.

On a branch with an [`after_merge`](/reference/configuration/#after_merge)
list, a merged commit between two runs of the list reads as `passed over`,
with the commit that runs in its place:

```console
$ sluice check 4f1c9ae --check '#check-e2e' --status
4f1c9ae, landed on main
  #check-e2e  linux-x64  passed over
    b7d2e94 runs in its place
```

A commit also reads so where the check waited and moved on to a newer one. sluice
knows this of the list's last 200 asks. To run the check there after all, ask
for it without `--status`.

Only the task runner knows which tasks a tag has, so sluice knows them
once the tag was asked for at the revision. A tag never asked for there
reads as `not asked`, with no tasks, even where each of its tasks passed.
Name the tasks to read those. A name that no task has reads as `not
asked` too, so check how you spelled it. Without `--status`, sluice
refuses such a name.

A status reads the branch and its tags as this host holds them. It
refuses a tag that only the remote has: name the commit instead. A
revision that landed since the host last asked the remote is refused too,
until [`sluice refresh`](#sluice-refresh) brings the host's copy of the
branch up.

| exit | meaning |
|---|---|
| `0` | asked or answered; with `--wait`, every check passed; with `--status`, wherever the checks stand |
| `1` | with `--wait`, every check ended and one or more failed |
| `2` | refused: the revision, a check or the branch; nothing was asked for |
| `3` | sluice itself failed; with `--status`, or no host process answers |
| `5` | `--timeout` ran out; the checks go on |
| `64` | a command line sluice can't read, such as one with no `--check`, or `--status` with `--wait` or `--again` |
| `130` | the wait was stopped with Ctrl-C; the checks go on |

With `--json`, the output is one document on one line. A refusal prints
[the error document](#exit-codes) instead.

| Key | What it holds |
|---|---|
| `branch` | The branch that holds the revision. |
| `revision` | The commit, whole, whatever you named it by. |
| `checks` | One entry for each check, in the order asked. |
| `request` | With `--again` alone: the id of this request. |

Each entry of `checks`:

| Key | What it holds |
|---|---|
| `check` | The task or tag, as asked. |
| `tasks` | The tasks it has at the revision, sorted. The signed records name these and never a tag. Empty for a tag that is `not_asked` because nobody asked for it there. |
| `state` | `passed`, `failed`, `running`, `waiting` or, with `--status` alone, `not_asked` or `passed_over`: `failed` where any of its runs failed, else `running` where one runs, else `waiting` where one waits, else `not_asked` or `passed_over` where one is, else `passed`. |
| `ran_at` | With `passed_over` alone: the commit, whole, that runs in this one's place. |
| `why` | Why it waits or failed, in words: that of the first of its runs. |
| `cause` | How it failed, as a word, from that same run. |
| `runs` | One entry for each system the policy asks the check on, or one where it names none. |

Each entry of `runs`:

| Key | What it holds | When it is there |
|---|---|---|
| `system` | The system, by the policy's name. | The policy names one. |
| `state` | Where this run stands, by the same words. `not_asked`: no result of the check counts at the revision, and no ask for it stands. `passed_over`: the same, at a merged commit that the branch's `after_merge` went past. | Always |
| `why` | Why it waits or failed, in words. | `waiting`, `failed` |
| `cause` | `failed`: a task failed, as a signed record says. `time_limit`: the branch's `timeout` ended the run. `no_result`: the run gave no result as often as sluice tries one again. | `failed` |
| `asked_at` | When it was asked for. | `waiting`, `running` |
| `started_at` | When it started. | `running` |
| `ended_at` | When its result was recorded, or it ended with none. | `passed`, `failed` |
| `took_ms` | How long its tasks took together, in milliseconds. | The runner gave it. |
| `pool` or `host` | The pool, or else the host, that has it or ran it. | A machine took it. |
| `signer` | Who signed the result, by the policy's name. | The result is signed. |
| `failed` | Each task that failed: its `task`, and its own `log` where one is kept. | A task failed. |
| `log` | Where what the run printed is kept: a path on `host`, or the address of the job in `pool`. | `failed`, where it is kept |
| `flaky` | `true`: a pass and a fail stand for the same inputs. The branch's `flaky` says whether it passed. | They do. |
| `replayed` | `true`: every result is the runner's replay of a trusted pass, signed as a replay. | It is. |

A run that ended by `time_limit` or `no_result` can leave no signed
record. sluice keeps how it ended for the last 20 asks that ended, and for
the last result of each check of an `after_merge` list.

A tool that reads the document takes no notice of a key it doesn't know,
and reads a state it doesn't know as not passed. `passed` is by the
signers the branch's policy trusts; a tool that trusts fewer reads
`signer`. The examples here are spread over lines.

Passed:

```json
{
  "branch": "main",
  "checks": [
    {
      "check": "#check-tools",
      "runs": [
        {
          "ended_at": "2026-12-22T21:10:23Z",
          "pool": "forge",
          "signer": "forge",
          "state": "passed",
          "system": "linux-x64",
          "took_ms": 372000
        }
      ],
      "state": "passed",
      "tasks": ["cli:tools"]
    }
  ],
  "revision": "4f1c9ae2b7d05c3e8a61f94d20b8e7c3a5d6f018"
}
```

Failed:

```json
{
  "branch": "main",
  "checks": [
    {
      "cause": "failed",
      "check": "#check-e2e",
      "runs": [
        {
          "cause": "failed",
          "ended_at": "2026-12-22T21:15:51Z",
          "failed": [
            {
              "log": "https://github.com/acme/widget/actions/runs/18234567890",
              "task": "cli:e2e"
            }
          ],
          "log": "https://github.com/acme/widget/actions/runs/18234567890",
          "pool": "forge",
          "signer": "forge",
          "state": "failed",
          "system": "linux-x64",
          "took_ms": 700000,
          "why": "cli:e2e failed"
        }
      ],
      "state": "failed",
      "tasks": ["cli:e2e", "site:e2e"],
      "why": "cli:e2e failed"
    }
  ],
  "revision": "4f1c9ae2b7d05c3e8a61f94d20b8e7c3a5d6f018"
}
```

Running:

```json
{
  "branch": "main",
  "checks": [
    {
      "check": "#check-e2e",
      "runs": [
        {
          "asked_at": "2026-12-22T21:04:11Z",
          "pool": "forge",
          "started_at": "2026-12-22T21:04:49Z",
          "state": "running",
          "system": "linux-x64"
        }
      ],
      "state": "running",
      "tasks": ["cli:e2e", "site:e2e"]
    }
  ],
  "revision": "4f1c9ae2b7d05c3e8a61f94d20b8e7c3a5d6f018"
}
```

Waiting:

```json
{
  "branch": "main",
  "checks": [
    {
      "check": "#check-e2e",
      "runs": [
        {
          "asked_at": "2026-12-22T21:04:11Z",
          "state": "waiting",
          "system": "linux-arm64",
          "why": "no machine may run it now: it may run only in the pool forge, which has no runner for linux-arm64"
        }
      ],
      "state": "waiting",
      "tasks": ["cli:e2e", "site:e2e"],
      "why": "no machine may run it now: it may run only in the pool forge, which has no runner for linux-arm64"
    }
  ],
  "revision": "4f1c9ae2b7d05c3e8a61f94d20b8e7c3a5d6f018"
}
```

Not asked for, which only `--status` answers:

```json
{
  "branch": "main",
  "checks": [
    {
      "check": "#check-e2e",
      "runs": [
        {
          "state": "not_asked",
          "system": "linux-x64"
        }
      ],
      "state": "not_asked",
      "tasks": []
    }
  ],
  "revision": "4f1c9ae2b7d05c3e8a61f94d20b8e7c3a5d6f018"
}
```

Passed over, which only `--status` answers:

```json
{
  "branch": "main",
  "checks": [
    {
      "check": "#check-e2e",
      "ran_at": "b7d2e94c1f8a3650be47d92c08f1a5e63d7b4c20",
      "runs": [
        {
          "state": "passed_over",
          "system": "linux-x64"
        }
      ],
      "state": "passed_over",
      "tasks": []
    }
  ],
  "revision": "4f1c9ae2b7d05c3e8a61f94d20b8e7c3a5d6f018"
}
```

## The checks after each merge

On a branch whose table has an
[`after_merge`](/reference/configuration/#after_merge) list,
`sluice status <branch>` shows where the list stands, after the queue:

```console
$ sluice status main
main at 91ac3f0 · 0 in the queue · testing 0 at once (up to 2)
nothing in the queue
after each merge, at b7d2e94:
  #check-integration  linux-x64  host build-1  passed   4m02s
  #check-e2e          linux-x64  pool forge    running
  next at 91ac3f0, once these end
failed after a merge, and not passed since:
  #check-e2e  at 4f1c9ae  cli:e2e failed
    | https://github.com/acme/widget/actions/runs/18234567890
```

The first part gives each check of the list at the newest commit that sluice
asked for it at, as [`sluice check`](#where-a-check-stands) shows it. A name
that no task has reads as `not asked`, with why. `next at` names the newest
merged commit, where the list has yet to be asked for there.

The second part gives each check whose last result after a merge is a failure:
the commit, what failed, and where its output is kept. A failure stands until
the check passes at a commit that holds the failed one, whoever asked, or until
you take the check off the list. Where you ask for the check once more at that
commit, the failure stands until the new run ends. A run with `--again` changes
nothing here.

With `--json`, the branch's document gives both under `after_merge`, which is
`null` for a branch with no list:

| Key | What it holds |
|---|---|
| `revision` | The newest commit that the list was asked for at. `null` before the first merge with a list. |
| `checks` | Each check of the list at `revision`, in the form that [`sluice check --json`](#sluice-check) gives each of its `checks`. |
| `next` | The newest merged commit, where the list has yet to be asked for there. `null` otherwise. |
| `failed` | Each failure that stands, in that same form, with the commit it failed at as `revision`. |

```json
{
  "after_merge": {
    "checks": [
      {
        "check": "#check-e2e",
        "runs": [
          {
            "asked_at": "2026-12-22T21:30:20Z",
            "pool": "forge",
            "started_at": "2026-12-22T21:31:04Z",
            "state": "running",
            "system": "linux-x64"
          }
        ],
        "state": "running",
        "tasks": ["cli:e2e", "site:e2e"]
      }
    ],
    "failed": [
      {
        "cause": "failed",
        "check": "#check-e2e",
        "revision": "4f1c9ae2b7d05c3e8a61f94d20b8e7c3a5d6f018",
        "runs": [
          {
            "cause": "failed",
            "ended_at": "2026-12-22T21:15:51Z",
            "failed": [
              {
                "log": "https://github.com/acme/widget/actions/runs/18234567890",
                "task": "cli:e2e"
              }
            ],
            "log": "https://github.com/acme/widget/actions/runs/18234567890",
            "pool": "forge",
            "signer": "forge",
            "state": "failed",
            "system": "linux-x64",
            "took_ms": 700000,
            "why": "cli:e2e failed"
          }
        ],
        "state": "failed",
        "tasks": ["cli:e2e", "site:e2e"],
        "why": "cli:e2e failed"
      }
    ],
    "next": "91ac3f05d8e27b6c4a1f03e9d75b82c6f4e0a913",
    "revision": "b7d2e94c1f8a3650be47d92c08f1a5e63d7b4c20"
  }
}
```

## `sluice preview`

A preview is a running copy of a revision a branch has landed, for a
person to try: the repository's own stack, brought up by the policy's
[`[preview]` command](/reference/configuration/#preview-a-running-copy-of-a-landed-revision)
in a checkout of its own, with a port and a name for each of
`[checkout] ports`. It is held until something asks for its release. The
[previews guide](/guides/previews/) says what it is for and how a
tool of your own drives it.

```console
$ sluice preview feature/concurrent-units 2eb676c
preview/2eb676c8e45d of feature/concurrent-units at 2eb676c: starting
  api  http://localhost:20001/docs
  web  https://web-2eb676c--feature-concurrent-units--shop.localhost
  ports: SLUICE_PORT_API=20001 SLUICE_PORT_WEB=20000
```

Only a revision in the branch's history is previewed: the head of a
submission still queued, or a combination under test, is refused. The
addresses are printed as soon as the command starts, filled in from the
policy's templates. The command counts the even share against the
host's allocation while it runs, waiting while the host is full and
never using the cores `[runs] reserved` keeps for submissions; once it
has ended, the preview counts against nothing. Ctrl-C while it waits
leaves the preview to be started by the next `sluice preview` of that
revision.

sluice's host process runs the command, as it runs a combination's
tests, and the command stays up after `sluice preview` returns, until
its release or its failure ends it.

Before the command, sluice equips the preview's checkout as it equips a
combination's ([`sluice equip`](#sluice-equip)): under moon, it installs
the tool versions `.prototools` lists, checks moon's version and runs
`moon setup` first. When a step fails, the command never starts, and
`sluice preview` exits `3`, naming the step and what it printed.

Asking again for a revision that has a preview gives that preview, its
names, ports and state unchanged, and starts nothing, so a caller that
cannot tell whether it asked can ask. A revision has one preview on the
host, whichever branch it was asked for through.

`--drive <id>` names the drive that the preview belongs to, as its
caller names it: letters, digits, `-` and `_`, as `sluice submit
--drive` takes. The preview keeps it, and its start, its up and its end
go to that drive's store. With no `--drive`, the preview has none, and
they go to the host's own drive, `local`
([the drive's store](/reference/state/#the-drives-store)).
Asking again gives the preview with the drive it was made with. A drive
of another form is refused, exiting `64`, before anything is made.

A preview is `waiting` for room, `starting` while its command runs,
`up` once the command exited 0, or `failed`. A failed preview is
released at once, with what its command printed kept, and stays listed
until it is released. `--wait` returns once the command has ended and
exits 1 for a failure. `--json` prints one document:

```console
$ sluice preview feature/concurrent-units 2eb676c --wait --json
{"name":"preview/2eb676c8e45d","branch":"feature/concurrent-units","revision":"2eb676c8e45d…","state":"up","made":"2026-10-14T09:12:40Z","checkout":"/home/me/shop/.git/sluice/.previews/preview+2F2eb676c8e45d","addresses":{"api":"http://localhost:20001/docs","web":"https://web-2eb676c--feature-concurrent-units--shop.localhost"},"names":{"SLUICE_NAME_API":"api-2eb676c--feature-concurrent-units--shop","SLUICE_NAME_WEB":"web-2eb676c--feature-concurrent-units--shop"},"ports":{"SLUICE_PORT_API":"20001","SLUICE_PORT_WEB":"20000"},"exit":0}
```

A failed preview's document carries `output`, the end of what its
command printed. Nothing of a preview is recorded as a test result, and
no submission waits on it.

A preview that the cloud asked for through a drive's store carries
`lease`, the time its lease ends, and the text prints `until <time>`
after its state. `sluice host` releases it at that time, or sooner when
the cloud asks it to stop
([the drive's store](/reference/state/#the-drives-store)). A
preview asked for by `sluice preview` has no lease, and the document has
no `lease`. Asking with `sluice preview` for a revision whose preview the
cloud asked for gives that preview, its lease included.

`sluice previews` lists the host's previews the same way, as a list
with `--json`. It first releases any preview whose command failed, and
any whose checkout someone removed by hand. For the latter, the release
its command's run stored runs once in its scratch directory, with its
ports and names; the preview is freed whatever that did, and never
tried again. `sluice release <preview>` releases one: its command's run
ends, the release command runs in the checkout, the checkout is removed
and its ports and names are free. No round, step or landing ever
releases a preview that is up. A preview whose release command fails is
tried again as a combination's checkout is, then held; `sluice previews`
shows what failed, and `--json` carries it as `release_failed`.

## `wt submit`

`wt-submit` is installed beside `sluice`, and
[worktrunk](https://github.com/max-sixty/worktrunk) runs any `wt-<name>`
on the `PATH` as `wt <name>`. It is a driver: it calls `sluice submit`
for the worktree it is run in, waits, and on landing removes the
worktree and its branch as `wt merge` did, following worktrunk's
`[merge] remove`. `--no-remove` keeps them. [sluice with
worktrunk](/guides/worktrunk/) has the move from `wt merge`.

```console
$ wt submit feature/concurrent-units
submission 12 to feature/concurrent-units · nothing queued ahead · commit 7b52009
testing feature/concurrent-units + #12 · 4s of 15m
testing feature/concurrent-units + #12 · 31/33 tasks · running tests:t-cards 1m10s, tests:e2e 40s · 1m52s of 15m
testing feature/concurrent-units + #12 · 32/33 tasks · running tests:t-cards 1m31s · 2m13s of 15m
testing feature/concurrent-units + #12 · 2 tasks to run, 31 replayed
passed · landed as b7d2e94
```

While it waits, it says its combination's progress again each time the
count of ended tasks or the running tasks change, as `sluice overview`
shows them.

Submitting again from the same worktree withdraws that worktree's earlier
submission. A submit from the same worktree and session at the same
head, with the same `--after`, `--priority`, `--subject` and `--drive`,
while that submission is queued, waiting, testing, passed, landing or
refused, is the same submit asked twice. It changes nothing, answers
with that submission's number, and says `this head was submitted
already`. Under `--no-wait --json`, its
document holds `"already_submitted": true`. That document names the
submission too, by `submission_id`, the id that the drive's events use, and
`head_revision`, the commit that it holds. Once the submission was
blamed, had a conflict, landed or was withdrawn, the same head is a new
submission, tested afresh.

### To a branch with pull requests

When the branch's policy has a
[`pull_requests` table](/reference/configuration/#branchespatternpull_requests),
`sluice submit` and `wt submit` don't queue the worktree's head.
sluice's host process pushes the worktree's branch to the branch's
remote and opens a pull request from it, ready for review, or updates
the one already open from that branch; the submit itself pushes
nothing and calls GitHub for nothing ([changes](#changes)). The submit
offers the commit pushed, which a pull request [waits
for](/guides/pull-requests/#a-submit-or-an-approval), and is refused where
the worktree [lacks commits of the pull
request](#refused-commits-on-the-pull-requests-branch). `--subject` titles the pull request, and the branch's name
titles it where the submit gives none. It waits for its conditions like
any other, and sluice submits it once they hold:

```console
$ wt submit main --subject "Batch review cards"
pushed batch-review · opened #41: Batch review cards · commit d23ac2b
waiting: needs 1 review, qa/approved
  forecast: merges without conflict behind #38, #40
queued behind #38, #40
testing main + #38 + #40 + #41
testing main + #38 + #40 + #41 · 2 tasks to run, 0 replayed
passed · landed as b7d2e94
```

A waiting submit prints each state the pull request reaches, following
sluice's host process while it waits, and exits as any submit does. On a pull
request, `#41` is the pull request's number. `wt submit` removes the
worktree only when the pull request lands; sent back, the worktree
stays for the fix.

`--no-wait` returns once the pull request is open and sluice has read
it once, and exits `0`. When its conditions held then, sluice queued it
at the commits pushed. The submit answers with that submission, as a
submit that doesn't wait does on any branch, with the pull request
beside it:

```console
$ wt submit main --no-wait --subject "Batch review cards"
pushed batch-review · opened #41: Batch review cards · commit d23ac2b
submission 12 to main from #41 · nothing queued ahead
wait: sluice wait main --pull-request 41
$ wt submit main --no-wait --json
{"id":12,"head_revision":"8d2e07b65a1f4c39d0e8b7726f5a90c41e3db812","branch":"main","ahead":[],"pull_request":41,"wait":"sluice wait main --pull-request 41"}
```

Otherwise it answers with the pull request and what it waits for, as
`wt submit main --status` reports it later: under `--json`,
`{"pull_request":41,"branch":"main","state":"waiting: needs 1 review","head_revision":"8d2e07b…","wait":"sluice wait main --pull-request 41"}`,
with no `id`. Either way, `wait` is the command that follows the pull
request by its number, from any folder and on any host, and the words
end with it: `wait: sluice wait main --pull-request 41`.

A pull request a submit opened is the agent's. When its submission
leaves the queue without landing, blamed, in conflict, withdrawn, or on
commits no submit pushed, sluice marks it a draft, and no round takes it
again in the agent's name until a submit, or an approval by somebody who
may push to the repository. The next submit marks it ready for review at
the commits it pushes, the same ones included, and sluice takes them
like any others. After a run the time limit ended, with no new commits:

```console
$ wt submit main
pushed batch-review · updated #41: Batch review cards · commit 4eaf81e · marked ready for review
queued behind #38
testing main + #38 + #41
testing main + #38 + #41 · 2 tasks to run, 0 replayed
passed · landed as c41f0a2
```

A submit of new commits while the pull request is still in the queue
withdraws its submission there, and the new commits wait for their
conditions; the submit says `withdrew its submission 12`.

## `sluice branch`

sluice makes and deletes the branches it lands on, so nothing else has
to write them. No round acts on a branch meanwhile, and each is one move from what it read, refused when the
branch was elsewhere.

`sluice branch create <branch> --from <other>` makes the branch at the
other branch's current revision, fetched from its remote when it has
one. Both must be branches sluice lands on: the policy at that revision
gives each a gate, and the new branch lives where that policy's
`remote` says. A name longer than 255 characters is refused. So is a name
that is taken, and the refusal gives the command that frees it:

```console
$ sluice branch create bolt/x --from main
refused: bolt/x is already there, at 6ac0084; `sluice branch set-aside bolt/x` moves it aside with every commit on it, and frees the name
```

Under `--json`, `error.frees_name` is that command. Where something still
uses the branch, the refusal names it, and `error.in_use` holds it: its
open `submissions`, the `worktree` on it or the `host` that runs its queue.

`sluice branch set-aside <branch>` moves a branch whose work ended aside,
here and on its remote, to `ended/<branch>`, or `ended/<branch>-2` and so
on where that is taken. Every commit on it is kept. It is refused while
the branch has an open submission, a worktree or a live lead on another
host. `--json` gives `branch`, `set_aside_as` and `at`:

```console
$ sluice branch set-aside bolt/x
moved bolt/x aside to ended/bolt/x, at 6ac0084; the name bolt/x is free
```

The branch made follows `<other>`, and `sluice status <branch> --json`
gives `"follows": "<other>"`. A branch deleted and made again from
another follows that one. Its policy can say it follows nothing, with
[`follow_base = false`](/reference/configuration/#follow_base) in
its table. A branch sluice didn't make follows nothing.

After each landing on a branch that another follows, a round of the
branch that follows it, on the host that runs that branch's queue, takes the
landing in. The take is one submission by
name of the base to that branch, at the revision the landing made, its
agent `sluice`, its worktree and its head the base, as `sluice status
<branch> --json` lists it. sluice asks no remote to make it. It goes through the
following branch's own queue and checks, and lands there as any
submission does; no agent is told of it. sluice takes nothing into a
branch whose work the base already holds, such as a bolt that landed
into `main`, whatever takes of `main` landed on it since, or a bolt with
no landing of its own yet. A branch holds at most one
take of its base under test and one waiting: a newer landing on the
base withdraws the waiting take `by` `resubmission`, and its own take
waits in that one's place.

Nobody waits for such a take, so its run goes last on the host: every
other run that could start in the room goes first, an agent's test among
them. A submission to the branch, queued or under test, gives the take
its ordinary turn, and a take that you ask for has it from the start.
Once an hour has passed since the first landing that the branch lacks,
each second part of the room that frees goes to such a take, the one
that waited longest first. A newer landing doesn't start the hour again,
and a take that ran does, however it ended. A host that can run the take
keeps it: no [pool](/guides/pools/) starts a job for it.

While the branch's own work is in its base's queue, submitted by name,
from a worktree on it or by a pull request opened from it, its takes
wait, and sluice tests and lands none of them.
When the base lands that work, sluice withdraws each take still waiting
`by` `landing`, since the base then holds everything the branch does.
When the work leaves the base's queue any other way, such as blamed,
the takes go on.

While a take of the base into the branch is under test, sluice refuses a
submission of the branch's own work to its base, by name or from a
worktree on it. A take is under test from the start of its run until it
is decided. The submit exits `2` and queues nothing, naming the take by
its number and its state:

```console
$ sluice submit main --head bolt/x
refused: bolt/x takes main in as #5, testing: a submission of bolt/x to main is taken once #5 is decided
```

With `--json`, the error document names each such take under
`error.takes`:

```json
{
  "error": {
    "kind": "refused",
    "message": "bolt/x takes main in as #5, testing: a submission of bolt/x to main is taken once #5 is decided",
    "next": ["sluice wait 5 --branch bolt/x", "sluice status bolt/x"],
    "takes": [{ "number": 5, "state": "testing" }]
  }
}
```

| Key of a take | What it holds |
|---|---|
| `number` | its number on the branch |
| `state` | its state, in the word that `sluice status` gives it |
| `worktree` | in an act of several alone: the worktree or the branch that was refused for it |

No other refusal has `takes`, so a program that finds it knows that the
same submit is taken later, and reads no sentence for it. Its `kind`
and its exit code are those of any refusal.

The same submit is taken once the take is decided: landed, conflicting,
blamed or withdrawn. `sluice wait 5 --branch bolt/x` follows the take
until then. A submission that replaces the branch's own one already in
the base's queue is taken, since the take waits behind that one and goes
on waiting behind the new one.

A take that only waits for room refuses nothing: the submission is
taken, and the take waits behind it. A pull request opened from the
branch is taken in while a take is under test too, and the take then goes
back to waiting behind it.

A take that you ask for into a branch that is over, since its base holds
all of its work, is refused. It exits `2` and queues nothing:

```console
$ sluice submit bolt/x --head main
refused: bolt/x is over: main holds all of its work. Make a new branch from main: sluice branch create <branch> --from main
```

A take's landing asks no remote either: sluice pushes
it leased on the revision of the branch it was tested on. Where the
remote refuses that push because someone moved the branch there, sluice
asks the remote once, and tests the take again on the revision the ask
brought. A take that conflicts, or whose combination is blamed, stays
in the branch's record as the branch's own work: `sluice status <branch>
--all` and `sluice status <id>` give it to whatever reads them, and no
inbox hands it over.

`sluice branch delete <branch>` deletes it, only when:

- no submission on it is still queued or under test;
- no landing on it is unfinished;
- no other host runs its queue;
- `main`, or the branch `--into` names, holds its work: its revision is
  in that branch's history, or all it holds beyond that history is
  sluice's own takes of that branch, and merging it there changes no
  file.

The deletion is leased on the revision it read, so a landing since,
from any host, refuses it. Its record stays: `sluice status <branch>`
still answers, its first line `<branch> is gone`, with its queue and,
with `--all`, every submission it had, and `sluice overview` names it
as gone.

```console
$ sluice branch delete feature/payments
refused: #12 still queued on feature/payments; wait for them to land, or withdraw them
```

A branch is held when the revision a round reads it at lacks the last
landing sluice recorded there. A hand that moved it back does that, and
so does a branch that landed in this host's own refs gaining a `remote`
whose copy is older. While it is held, no combination is formed and
nothing lands; tests already running go on, and their results are read
once the hold ends. `sluice step`, `sluice status <branch>`, `sluice
overview` and a waiting submit or `sluice wait` say so, naming both
revisions:

```console
$ sluice step feature/payments
held: feature/payments reads 10e4791, which lacks the landing c43609b; put the landing back on feature/payments, or run sluice branch accept feature/payments 10e4791
```

The hold ends by itself on the first round that reads the branch at a
revision holding the landing again, as when the landing is pushed back
to the remote. A commit on top of the landing never holds the branch:
the queue is formed on it as it stands.

`sluice branch accept <branch> <revision>` is the other way out: the
operator accepts the revision read as the one the branch stands on,
naming it as `held` names it, whole or by seven characters or more. It
is logged, every later read must contain it, and the next round forms
the queue on it. It moves no branch, and is refused unless the branch
is held at that revision and still read there. A branch sluice makes
stands on the revision it was made at, so a branch deleted and made
again owes nothing to the landings of the one deleted.

```console
$ sluice branch accept feature/payments 10e4791
accepted feature/payments at 10e4791a2b5c6d7e8f90a1b2c3d4e5f6a7b8c9d0, which lacks the landing c43609b8e1f2a3b4c5d6e7f8a9b0c1d2e3f4a5b6; the next round forms the queue on it
```

`sluice branch lead <branch>` says which host runs the queue of a branch on a remote.
`--from <host>` moves the queue to this host from one whose store doesn't
sync with this one's, such as a second laptop that landed on the branch
from a store of its own. Hosts of one drive that syncs hand the queue over
by themselves. What is open in the other store stays there, and the
command names it, to submit here again:

```console
$ sluice branch lead main
box leads main, by take 3
$ sluice branch lead main --from box
main is led by this host, moved from box
#4, #5 stay in box's store, and land from there no more: submit the work here again
```

`--json` gives `lead`, with `host`, `store` and `take`, or `null` where no
host runs the queue. With `--from` it gives `moved_from`, `take` and `left_there`,
the submissions that stay. The move is refused where the branch's policy
lists no key of this host's, and where another host runs the queue than the one
named. It's the operator's to do.

Each exits `0` when done, `1` when a branch they name doesn't exist,
and `2` on a refusal. A round that holds a branch is no failure:
`sluice step` exits `0`, saying `held`.

## `sluice forge check`

Checks what the host's
[`[forge]`](/reference/configuration/#forge) table needs for a
branch whose `remote` is on GitHub. The key reads and the app makes a
token for the repository. The app may write the repository's contents
and its workflows.
Every ruleset on the branch lets the app through and nobody else. The branch is the one checked out where it
runs unless it is named. It says each thing it checked, and exits `1`
when any fails, naming which.

GitHub shows who may bypass a ruleset only to the ruleset's admins, so
the check reads the rulesets with your own token: the `GH_TOKEN`, else
the `GITHUB_TOKEN`, of the command's environment. It asks `gh` for
none: where neither is set, the check of each ruleset fails and says to
set `GH_TOKEN`. Everything else it reads as the app.

The check runs in sluice's host process, as `sluice init actions` and
`sluice pool check` do: the command sends its folder, its arguments, and
its `GH_TOKEN` and `GITHUB_TOKEN` where they are set, and prints what the
host process says. The host process reads the repository, runs the
`[forge]` credential command and calls GitHub; the command itself opens no repository and starts no `git` and no `gh`.

```console
$ sluice forge check main
ok      [forge] key /home/me/.config/sluice/app.pem reads
ok      app 123456 makes a token for acme/widgets
ok      the app may write acme/widgets's contents
ok      the app may write acme/widgets's workflows
failed  ruleset "main" on main lets more than the app through: RepositoryRole 5
```

Where `[forge]` names a `credential` command in place of a key, the
check runs the command and reads what GitHub shows the token's holder.
The command gives a token for the repository. The token is the app's
that `app_id` names, by the bot GitHub says holds it. The token may
push, by GitHub's answer to the first thing git asks for a push. Then
it checks the rulesets as with a key. GitHub shows a token's other
grants, workflows, checks and pull requests, to nobody holding only the
token. The check leaves them to wherever the app's key is kept.

```console
$ sluice forge check main
ok      [forge] credential /opt/forge/bin/token-helper --app sluice gives a token for acme/widgets
ok      the token is app 123456's
ok      the token may push to acme/widgets
ok      ruleset "main" on main lets only app 123456 through
```

[Protecting main on GitHub](/guides/github-app/) sets
it up.

Where the branch's policy names a pool on GitHub Actions, the check
also reads it as `sluice init actions` sets it up: the signer verifies
the pool's workflow at its ref; the workflow on that branch is as this
sluice writes it; and the app may run workflows. It asks for no
environment and no key of the app's, since the pool's jobs hold none.

```console
ok      the signer github verifies .github/workflows/sluice.yml at refs/heads/main
failed  main holds no .github/workflows/sluice.yml: sluice init actions writes it, to land on main
ok      the app may run acme/widgets's workflows
```

The pool's workflow names sluice's action and no release of sluice's,
so a sluice of any version reads it.

## A landing the forge refused

A landing the forge refuses, for a rule on the branch or push
protection finding what looks like a secret, is held: nothing is formed
on the branch for it, and each of its submissions is `refused`, with
the forge's words. A round of the branch pushes the held landing again,
as the same landing, before it forms anything, once a minute at most
since this host last pushed it, even with submissions waiting behind
it. So once the forge's rule allows it, it lands as the same landing
with no tests run again, and nobody has to push it. Where the held
landing is the branch's one work, its round comes once a minute at
most too.

Refused again in the same words, it stays held, and nothing more is
written. Refused in other words, it is held with them: the branch's log
gains one more `forge_refused` line, and `sluice status`, `sluice inbox`
and a wait show the newest words. The submissions behind it wait.

A submission's fixed head from the same worktree, or `sluice withdraw`,
takes its submission out. The landing is then dropped, no round pushes
it again, and the rest of its submissions go back to the queue and are
formed again on the branch.

## No host can run its tests

A wait ends with exit `6` where waiting can't bring a result: this
computer can't keep its credentials from a test, or can't hold a limit of
the branch's policy, and no other host and no pool may run the tests:

```console
held: no host can run its tests as its policy asks, and no wait ends that: build-box: this computer cannot keep its credentials from the checks, so it runs none: …
submission 12 stays in the queue: sluice wait 12 follows it once a host can, and sluice withdraw 12 takes it out
```

Your worktree and the submission stay as they are, and the submission
lands once the computer is mended. A computer that is full, drained or
without its container engine is waited for. So is every other host whose
key the branch trusts, even one that is offline.

## A check that holds the branch

A test's key names the files the test read. Where it names a file that
the combination doesn't have as the test read it, nobody's work is at
fault: a check that ran before it changed the file, say, or git ignores
it. sluice keeps no result for that test and blames nobody for it.

A failure comes first. Where another test of the same run failed on
files the combination has, or the time limit ended the run, sluice
blames a submission for that failure as for any other, and the branch
doesn't hold. The submissions behind it are tested again without it.

Where nothing failed so, the branch holds on the test. The combination's
submissions stay in the queue, `waiting`, and aren't tested again while
the hold stands. A submission made meanwhile is tested once, so work
that puts the test right can land. One that meets the same test joins
the hold, and one submitted `--after` a held one waits with it.

sluice tells the session of each submission the hold keeps waiting, once
for each hold:

```text
[sluice] #12 waits on main, and nobody is blamed: root:format read src/lib.rs, which its combination does not have as root:format read it. It is tested again once a revision of main changes root:format's inputs. sluice status main shows the hold.
```

The notice asks for no change to the submission's work, and it's no
outcome: a `sluice wait` goes on waiting. While the hold keeps the
submission, `sluice inbox` in its worktree hands the notice over until
`sluice confirm` confirms it. With `--json`, the submission's `state` is
`waiting`, and its `delivery` has the hold's key, such as
`12:held-20261222T101500Z`. Once the hold ends, no inbox hands the
notice over. A submission by name has no session, so nobody is told for
it. A pull request's `sluice` check
[says it](/guides/pull-requests/#what-sluice-posts).

`sluice host` says each hold once on its log, naming the repository, the
branch, the test and the file, and `sluice status <branch>` shows the
hold while it stands.

The hold ends once a revision of the branch changes the test's inputs,
whether sluice or something else moved the branch there. It ends too
when none of the submissions it holds is left in the queue. Each
submission it kept then goes back to the queue and is tested.

## A submission waiting for an approval

On a branch whose [`policy`](/reference/configuration/#policy) is
`"manual"`, a submission waits, untested, until an approval of its head
counts. `sluice status <branch>` says which head waits and who may
approve it: one of the branch's
[`approvers`](/reference/configuration/#approvers), or any member
of the drive where the branch names none. Its row reads `waiting`, and
the submissions behind it are tested and land past it:

```console
$ sluice status main
main at b7d2e94 · 2 in the queue · testing 1 at once (up to 2)
#4 waits for an approval of abc1234 by one of member-7f3a, member-91c2
  #4 retry-docs  waiting   agent-1  retry-docs
  #5 cache-keys  testing   agent-2  cache-keys   main + #5
```

A branch that names one approver says `by member-7f3a`, and one that
names none says `by a member of the drive`.

A branch whose
[`approvals`](/reference/configuration/#approvals) asks for more
than one says how many approvals a head has and by whom, and how many
more it waits for and from whom. Here `main` asks for two of three
approvers, `#4` has one and `#6` has none:

```console
$ sluice status main
main at b7d2e94 · 3 in the queue · testing 1 at once (up to 2)
#4 waits for 2 approvals of abc1234 and has 1, by member-7f3a: 1 more from member-91c2, member-c044
#6 waits for 2 approvals of 4d8e2a1 and has none: 2 more from member-7f3a, member-91c2, member-c044
  #4 retry-docs  waiting   agent-1  retry-docs
  #5 cache-keys  testing   agent-2  cache-keys   main + #5
  #6 log-format  waiting   agent-3  log-format
```

A branch that names no approvers says `from any member of the drive`,
or `from any other member of the drive` once a head has one.

When the approvals can't be read, the branch's rounds start, drop and
land nothing until they can, and `sluice status` says why under the
branch, with every queued submission waiting.

Nothing reads approvals yet, so `sluice submit` refuses each submission
to a manual branch and exits 2. `sluice status` warns of the branch in
the same words, and what was queued there before waits:

```console
$ sluice status main
main at b7d2e94 · 2 in the queue · testing 0 at once (up to 2)
warning: nothing reads approvals yet, so nothing can land here: main's policy is "manual" (.config/sluice.toml line 3); set policy = "auto" there: no queue can land the mend; whoever the rules of origin let push to main pushes the mend past the queue: git push origin <commit>:main
the approvals could not be read: this host reads no approvals
#4 waits for an approval of abc1234 by one of member-7f3a, member-91c2
#5 waits for an approval of 9f2c1e0 by one of member-7f3a, member-91c2
  #4 retry-docs  waiting   agent-1  retry-docs
  #5 cache-keys  waiting   agent-2  cache-keys
```

With `--json`, `awaiting_approval` lists each waiting submission with
its `submission` number, `artifact`, its full head, and the branch's
`approvers`, empty where any member may approve. Each also has
`approvals`, the number of approvals the branch asks for, and
`approved_by`, the approvers counted for its head so far.
`approvals_unread` holds the words of a read that failed. A branch with neither, such as
any whose policy is `"auto"`, has neither field:

```json
{
  "awaiting_approval": [
    {
      "submission": 4,
      "artifact": "abc1234e5f60718293a4b5c6d7e8f90a1b2c3d4e",
      "approvers": ["member-7f3a", "member-91c2"],
      "approvals": 1,
      "approved_by": []
    }
  ],
  "approvals_unread": "this host reads no approvals"
}
```

## A required check that no task gives

A branch's own policy can require a check that no task of its tree
gives, as when a hand pushed it there. Every combination of the branch
then fails the settings check, and nobody is blamed for it. The
submissions wait, and `sluice status <branch>` says for what:

```console
$ sluice status main
main at b7d2e94 · 2 in the queue · testing 0 at once (up to 2)
its queue is on origin
held: no task of main has the tag gone, which the gate of main requires (.config/sluice.toml line 12); nobody is blamed and #7 and #8 wait, and work that adds the task or stops requiring it lands
```

With `--json`, `gate_held` holds the checks under `entries`, each with
its `check` and `why`, the words above, and the submissions that wait
under `ids`. It's `null` when none waits.

The same holds for a `setup` of the branch's own policy that sluice does
not know: work without a mend waits, and work that names a setup sluice
knows lands. `sluice status` names it above the queue until then, and its
entry under `gate_held` has the key as its `check`. Work that removes
or renames the pool instead isn't blamed, but no job of that pool can test
it: its run waits for a host that the policy lets take it.

A submission that adds the task or stops requiring it is tested and
lands as any other. The wait ends at the branch's first revision that
does either, and sluice then tests the submissions that waited.

## Quarantined tests

On a branch whose policy has a
[`[quarantine]`](/reference/configuration/#quarantine-flaky-tests-that-keep-running)
table, `sluice status <branch>` lists each test on the repository's list
of flaky tests, with its task and state: `found flaky`, `quarantined` or
`released`. Under a `"manual"` gate, a test found flaky waits for an
approval of its quarantine. `sluice status` names the quarantine by the
first 12 characters of its ID, and who may approve it as a submission's
wait names them:

```console
$ sluice status main
main at b7d2e94 · 1 in the queue · testing 1 at once (up to 2)
quarantine: app:test app::cli::a_refund_is_refused found flaky
quarantine: app:test app::cli::totals_add_up quarantined
app:test app::cli::a_refund_is_refused waits for an approval of quarantine 0d42e3a1c66b by member-7f3a
  #5 cache-keys  testing   agent-2  cache-keys   main + #5
```

A gate that names several approvers says `by one of member-7f3a,
member-91c2`, and one that names none says `by a member of the drive`.
Where the default branch's policy has no table, the list has no gate,
and status says so: `the list of quarantined tests has no gate: main's
policy has no [quarantine] table, so each test found flaky waits`. When
sluice can't read the list, status says `quarantine list not read:
<why>`.

With `--json`, `quarantine` holds `tests`, each test's row with its
`task`, `test`, `state`, where it was found, its `approvers` and its
`passes` toward release, and `waits`, each with its `task`, `test`,
`entry`, the full ID an approval names, and `approvers`. `gate` says
whether the list has one, `default_branch` names the branch whose table
it is, and `unread` holds why sluice couldn't read the list. A branch
whose policy has no table has no `quarantine` field.

`sluice wait`, `sluice status <id>` and `sluice exec` say a check whose
failure named quarantined tests alone as passed, with those tests. The
result keeps its fail, and the tests keep running:

```console
$ sluice status 14
passed: app:test (quarantined: app::cli::a_refund_is_refused)
passed · landed as 4e1f0a9
```

`sluice status <id> --json` gives the check in `checks` as `passed`, with
`quarantined` holding its tests, and a wait's document and `sluice exec
--json` give `quarantined`, each check's `task` and `tests`. Where sluice
couldn't read the list, every failure counts, and each says why:

```console
$ sluice status 15
failed: app:test
quarantine list not read: sluice_local could not be read: it is not open
```

Under `--json`, `quarantine_unread` holds why.

## `sluice init actions`

Sets up a pool on GitHub Actions in the working copy it runs in, or
`--worktree <path>`, from a sluice of any version. It writes
`.github/workflows/sluice.yml`, a pool's run in two jobs, and
`sluice-pr.yml`, which runs a pull request's head on each of the pool's
systems. Each job is one step of sluice's own action,
`boomdrivedev/sluice-action@v3` in each `checks` job, followed by the
room for your own steps, and `boomdrivedev/sluice-action/sign@v3` in the
`sign` job. No workflow installs Nix or sluice, runs a command of
sluice's, names a release of sluice's or names an environment: each
release of the action names the sluice it installs.

Where the policy names no pool on GitHub, it appends `[signers.github]`,
whose workflow runs from the remote's default branch, and
`[pools.github]`, with a runner for each system `[systems]` names that
GitHub hosts and `setup = ["proto"]` where the repository's root holds
`.prototools`, leaving the file's own lines as they were. It names each
system GitHub hosts no runner for, and a policy with no `[systems]`
gains `linux-x64`. It refuses a policy that names `[signers.github]` and
no pool on GitHub, or a `[pools.github]` of another kind. A policy that
names a pool on GitHub under any name keeps it; where that pool names no
setup and the root holds `.prototools`, it says that the pool's checks
run in the job's own environment until it names `setup = ["proto"]`.

A workflow that differs from what it writes is left as it is, naming the
first line that differs, and it exits `1`; `--force` writes it. Either
way, the steps between a `checks` job's `# sluice:` lines are your own
and kept. Over a workflow whose run job is named `run`, `--force` carries
that job's own steps into `checks`. Then it says what to set on GitHub: the app's permission to
run workflows, and the landing of the files.

```console
$ sluice init actions
.github/workflows/sluice.yml: written
.github/workflows/sluice-pr.yml: written
.config/sluice.toml: [signers.github] and [pools.github] appended; a branch's `systems` names the systems its runs need, and `trust` names github
.config/sluice.toml: [pools.github] names setup = ["proto"], for the tools .prototools pins

Then, on GitHub:
  - give sluice's app the permission to run workflows: Actions, read and write
  - land these files on main, where the workflow runs from
```

[Running checks on a pool](/guides/pools/#github-actions) walks
through it.

## `sluice pool check`

Reads the policy at the branch's revision. It asks no service but AWS, and that
only for a pool there. It fails
where the branch's `trust` names no signer a host signs as, since no host
can then lead the branch, and where the policy names no pool. For a
[pool of hosts](/reference/configuration/#hosts-a-pool-of-your-own-hosts)
it names the signer its machines sign as, and says whether the branch's
`trust` lists it. It fails where the branch requires a test that may run
only in pools of hosts the branch does not trust, since no result of the
test would count. It names the test, the pool and its signer. A pool on
GitHub Actions is [`sluice forge check`](#sluice-forge-check)'s. It says
each thing it read and exits `1` when any fails, naming which.

For a pool on [AWS CodeBuild](/guides/pools/#aws-codebuild) it reads the pool's
projects, as this host's [`[aws]`](/reference/configuration/#aws) reaches them,
and starts nothing. It fails where a run machine that `runners` names isn't
there, where the sign machine has another key than the signer's `kms`, and where
`[cache]` names another push than the pool's own. It also fails where the key
isn't enabled, and where the signer's `public` isn't the key's public half. On a
host with no `[aws]` it says so,
and fails for the pool:

```console
$ sluice pool check main
ok      main's queue is run by a host signing as box
failed  [pools.aws]: CodeBuild has no project acme-pool-run-linux-arm64, which runners names
failed  [pools.aws]: [cache] pushes by "weir push {folder}", and acme-pool-sign by "timber push {folder}"
```

For a pool of hosts the branch trusts, one it doesn't, and a test kept to
the second:

```console
$ sluice pool check main
ok      main's queue is run by a host signing as box
ok      [pools.studio] is the hosts that sign as studio, which claim runs themselves; main's trust lists studio
note    [pools.lab] is the hosts that sign as lab, which claim runs themselves; main's trust does not list lab, so they claim no run of it
failed  a:test runs only in [pools.lab], and main's trust does not list lab, so no pass of it counts
```

## `sluice job`

sluice's action, in the workflows `sluice init actions` writes, runs
these; you don't run them yourself. `<event>` is the file at
`GITHUB_EVENT_PATH`, the event that started the workflow run. It holds the
whole run: its claim, its branch and the revision it is judged at, the
combination, the checks and the system. No job reads or writes a record of
the branch. The two builds of a pool on
[AWS CodeBuild](/guides/pools/#aws-codebuild) run `sluice job run --codebuild`
and `sluice job sign --codebuild`.

- `sluice job setup --event <event>`, before the checks, prints each
  [setup](/reference/configuration/#setup-the-tools-on-a-pools-machine)
  that the tree under test names for the run's pool, in the order of
  their install, each on its own line. The tree is the run's combination,
  and it names each setup's version too. Each line names the release the
  setup installs, with each setup it needs that no earlier one gives, or
  the earlier setup that gives it.

  `--sign` beside `--event` names what the sign job installs: the setup
  and the versions at the commit that the workflow runs from,
  `GITHUB_SHA`.

  `--head <revision> --branch <branch>`, in place of `--event`, reads a
  pull request's head, for the branch's one pool on GitHub. With
  `--branch` alone, it reads the commit checked out in the folder it runs
  in, which in a pull request's job is that head. A tree that names no
  setup prints no line, and exits `0`. It writes nothing. sluice's action
  runs it to learn what to install, and reads no policy itself.

  ```console
  $ sluice job setup --event "$GITHUB_EVENT_PATH"
  devenv 2.4.0, with nix 2.36.0
  proto, given by devenv
  ```

  `--json` prints one document on one line: the pool, and for each setup
  its `name`, `given_by`, the earlier setup that gives it or `null`,
  `installs`, each release it installs with its `name`, `version` and
  `archives`, and `entering`, the command that enters it or `null`. Each
  archive names its system by `os` and `arch`, where to get it, a `url`
  or a Nix `store_path`, and its `sha256`. Every setup has each key. A
  tree that names no setup prints `{"pool":"github","setup":[]}`.

  ```console
  $ sluice job setup --event "$GITHUB_EVENT_PATH" --json
  {"pool":"github","setup":[{"name":"proto","given_by":null,"installs":[{"name":"proto","version":"0.64.2","archives":[{"os":"linux","arch":"x86_64","url":"https://github.com/moonrepo/proto/releases/download/v0.64.2/proto_cli-x86_64-unknown-linux-gnu.tar.xz","sha256":"2148571ecd36f85fb76a671515dccd73d187cc628c487d987b27f645d964c8a2"},{"os":"linux","arch":"aarch64","url":"https://github.com/moonrepo/proto/releases/download/v0.64.2/proto_cli-aarch64-unknown-linux-gnu.tar.xz","sha256":"9259e0b72944ab1780fcbe9149dc806865e85b857e83332d7e8442e0f5409aa1"},{"os":"macos","arch":"aarch64","url":"https://github.com/moonrepo/proto/releases/download/v0.64.2/proto_cli-aarch64-apple-darwin.tar.xz","sha256":"5bbcae319320c61aecf4a3a2f448b30e86b239ba4bca256677262048846e1fab"}]}],"entering":null}]}
  ```

  Where the branch's policy names no such pool on GitHub, it prints
  nothing on its standard output, says why and exits `1`. It does the
  same where the tree names no such pool or a setup sluice does not know. It does so too where the
  pool installs proto and the tree's `.prototools` names a version of
  proto that sluice holds no release of.

  ```console
  $ sluice job setup --event "$GITHUB_EVENT_PATH"
  sluice: main's policy names no pool other on GitHub
  $ sluice job setup --head c41e8f2a9d0b6e3f7a1c5d8e2b4f6a0c9e7d1b3a --branch main
  sluice: the policy at c41e8f2a9d0b6e3f7a1c5d8e2b4f6a0c9e7d1b3a is refused: [pools.github] setup names bun, which sluice does not know; the setups sluice knows are proto, nix and devenv
  $ sluice job setup --head 7d2f90c1b8e4a63f5d0c9b7e2a1f8d6c4b3e5a90 --branch main
  sluice: the tree at 7d2f90c1b8e4a63f5d0c9b7e2a1f8d6c4b3e5a90: .prototools names proto 0.63.1, and sluice holds proto 0.64.2 alone; name 0.64.2 there, or no version
  ```

A job's machine runs no `sluice host`, and its checkout holds none of
sluice's refs. So each of these but `release` first fetches every remote
of its checkout once, and then reads the branch and the combination from
what that fetch brought. A remote that refuses
the fetch fails the command, with exit `3`.

- `sluice job run --event <event> --out <dir> --checkout <file>`, in the
  run job, runs the checks and leaves in `<dir>` what the job hands to the
  sign job: `hand-over.json`, how the run ended, `proof/`, what proves its
  keys, and `files/`, the files its passed checks made, where the policy's
  [`[cache]`](/reference/configuration/#cache-the-push-of-a-runs-files)
  names a push. It holds no key. `--head <revision> --branch <branch>
  --system <system>`, in place of `--event` and `--out`, runs a pull
  request's head in the branch's one pool on GitHub, and hands nothing
  over. A head's run holds only the required tests that may run in that
  pool. Whatever its run came to, it keeps the checkout it made, with its
  ports and scratch, for the job's own steps after it, and names it in
  `<file>`: the checkout's path on the first line and its place's name on
  the second. Where it made no checkout it writes no file. Stopped, by
  Ctrl-C or by the pool's SIGTERM, it releases the checkout at once and
  writes no file. With `--event` it exits `0` once `hand-over.json` says
  how the run ended, a failed check and a run that could not start among
  the ends, and `3` where the run was lost and left none. With `--head` it
  exits `1` where a check did not pass and `3` where the run could not
  start. Where the branch asks nothing of the pool on that system, it says
  so in one line, runs nothing and exits `0`. Where a check failed, the
  output ends with each failed check's name and the last lines that it
  printed: 80 at most for each, and 400 in all, the names among them, shared
  evenly. A check that the time limit ended is among them, and one that
  failed because of a task it depends on is named with that task. Checks
  with no output of their own stand together over the end of the run's. The
  words are cleaned of secrets as those in a pull request's report are.
  Where sluice can't tell which secrets to take out, it leaves the output out
  and says so. A line that GitHub's runner would obey, such as `::error::`,
  gets a space: `: :error::`. A run that could not start names the step that failed: `equip`,
  `runner`, `executor`, `checkout`, `room`, `setup` or `start`. The run
  enters the setup that the tree under test names for the pool, in place
  of `[tests] toolchain`. It enters `devenv` by `devenv print-dev-env`,
  and `proto` and `nix` by no command, with the job's `PATH` and
  `PROTO_HOME` kept. A tree that names no setup runs its checks in the
  job's own environment, with no
  toolchain step. Where the tree names no such pool, or a setup sluice
  does not know, the run starts nothing. It could not start, at the step
  `setup`, with the same words as `sluice job setup`, and nobody is
  blamed.

  `--own-machine` says the machine was made for this one run and is gone
  after it. That machine holds the policy's `sandbox` itself, so the
  checks and the checkout's release command run under the open executor,
  and each result is recorded as an open run's. It holds the policy's
  `network = "denied"` or `"localhost"` too, since it holds no identity
  and no secret, and nothing the checks reach outlives the run. So the
  checks run with the network open and aren't told they're offline. A
  policy that names a memory limit is refused before anything runs, since
  the open executor can't hold it. sluice's
  action passes `--own-machine` to `sluice job run` and
  `sluice job release` on a GitHub-hosted runner, where
  `RUNNER_ENVIRONMENT` is `github-hosted`, and on no other. A self-hosted
  runner can run job after job, so its run keeps the executor the policy
  names.
- `sluice job run --codebuild`, in a build of a pool on AWS CodeBuild, runs the
  checks of the run that the build was started with, and takes no other option.
  It reads the run and its source at the addresses in its variables, and refuses
  a run with another SHA-256 than the start names. Then it removes each variable
  of AWS, of the pool and of the start from its environment, makes a repository
  of the two commits, and installs the setups that the tree under test names for
  the pool. It runs the checks on its own machine, as `--own-machine` says. Once
  each process of the checks ended, it writes `sluice-run.zip` to the pool's
  bucket, under the build's own ARN. It exits `0` for a check that failed and
  for a setup that it couldn't install, since the build that signs also signs that
  file. It fails where the run was lost, and where that file is there already.
- `sluice job release --checkout <file>`, after the job's own steps,
  whatever they came to, releases the checkout `<file>` names, by the
  release the policy names, its ports and scratch freed, and removes
  `<file>`. A release that fails is said in its output, and exits `1`.
  Where `<file>` does not exist it releases nothing, says so and exits
  `0`. `--own-machine` means what it means to `sluice job run`: the
  release command runs under the open executor, as the run's checks did.
  Without it, the release command runs under the executor the policy
  names.
- `sluice job sign --event <event> --from <zip> --out <dir>`, in the sign
  job, takes what the run job left, keeps only the results whose keys the
  combination's tree bears out, and names each it drops and why. It runs
  nothing of the combination, and pushes nothing. It writes what sluice's
  action signs, and leaves the files of the passed checks in the folder
  `files/` of `<dir>`. The policy at the commit that the workflow runs from,
  `GITHUB_SHA`, has to bear out the key of each file too. A run
  that could not start is signed too, with why. A hand-over it can't read, or
  a revision that isn't on the branch, fails the job, and nothing is signed.
- `sluice job sign --codebuild`, in the build of that pool that signs, takes no
  other option and runs no file of the repository. It checks with AWS that the
  build that ran the checks ran as its project says, and at GitHub that the
  commit under test is the run's. The policy at the default branch's newest
  commit must name the pool, its key, the runner and the push. It keeps the
  results that the tree bears out, signs them with the pool's key, and verifies
  the signature with the policy's `public`. Then it pushes the files that they
  name with the pool's own push command, with no shell, and leaves
  `signed-result.json` in the bucket last. Each refusal names the step and what
  differed, and leaves nothing.
- `sluice job bundle --event <event> --bundle <file> --files <folder>`, in the
  sign job, reads the bundle that sluice's action made. Then it pushes the
  run's files and its signed result, where `[cache]` names a push at the commit that the
  workflow runs from. The job leaves the bundle as the artifact
  `sluice-signed` only after that. It fails where the bundle is of another
  run, or where the proof of its signature has more than 64,000 characters,
  the most that the store records. It fails too where a file isn't the one
  that the bundle names, or where the push fails. `--files` takes the folder `files/` that
  `sluice job sign` left. A run that made files needs it where the policy
  names a push.

Only `run` and `release` take `--own-machine`, since the others run no
check and no release command.

## Runs that could not start

A host or pool that couldn't start a run of a branch is the queue's own
fault, and nobody is blamed. It waits before it tries the branch on that
system again: a minute at first, then twice as long after each further
failure, up to thirty minutes. `sluice status <branch>` says each such
fault above the queue: how many runs, on which host or pool and system,
since when, the step that failed, when the next try is, and the step's
words:

```
could not start: 5 runs of main on pool/forge (linux-x64) since 2026-12-23T12:37:10Z, its equip failing, so nobody is blamed and its submissions wait to be tried again at 2026-12-23T13:20:00Z: proto install: could not be run: No such file or directory
```

Once the wait is over, and until the next try, status gives no time.
`--json` carries the faults under `start_failures`, each with `host`,
`step`, `words`, `since` and `runs`. It has `system` where the policy
names one, `asked` where the runs were of checks asked for, and `next_at`,
the time of the next try, while the wait stands.

`sluice status <id>` prints the faults its submission waits for under the
submission's own line: those on a system where its combination has no
run under way and no pass, or every one while no combination of it is
under test. A submission already decided waits for none. A waiting submit
and `sluice wait` print them too, once, and again when a fault, its step,
its words or its next try changes, and they go on waiting. Under
`--json`, the submission's document carries them as `start_failures`, and
leaves it out where there are none.

## `sluice wait`

`sluice wait <id>` waits for a submission's outcome as a waiting submit
does. It follows sluice's host process, which runs the rounds, starting
it where none runs, and runs none of its own; it ends with the same
outcome and exit. A round the host process could not run on the
submission's branch is said once on stderr, in its words, and the wait
goes on. A submission whose branch took its work is reported landed,
whatever the round failed after it. A submission already decided is
reported at once, and nothing runs. `sluice wait <branch>` waits for this worktree's last submission
to that branch, the one `sluice submit <branch> --status` reports.

`sluice wait <branch> --pull-request <n>` follows pull request `<n>`
into the branch, from any folder of the repository and on any host. It
follows the pull request as `sluice wait <branch>` follows the one its
worktree opened, with the same outcomes, exits and documents, and its
number is the same on every host from the submit to the landing. Where
the branch takes no pull requests, or GitHub holds no pull request `<n>`
into it, the wait follows nothing, says `no pull request #<n> into
<branch>` and exits `1`. Given a submission's number in place of a
branch, it exits `64`. A wait by pull request run anywhere but the
worktree that opened the request hands nothing over: its outcome stays
owed there, and `sluice inbox` in that worktree collects it.

sluice finds a submission by its number on any branch it can read,
whatever other branch it cannot. A branch whose policy, revision or
record sluice cannot read holds up no wait on another branch. When the
number is on none of the branches sluice could read, and some branch
could not be read, it says so and exits `3`. It names each branch it
could not read, with the words its read was refused with. Whether the
submission exists is then not known, so it never says there is no such
submission. Under `--json`, it prints the error document, kind
`internal`. `sluice status <id>`, `sluice amend` and `sluice withdraw`
find a submission, and say they could not, the same way:

```console
$ sluice wait 250
submission 250 is on none of the branches sluice could read
feature/cache could not be read: [checkout] declares a cache, which sluice no longer keeps: …
```

A number names a submission only where one branch holds it. The branches
on a remote share one count in the drive's store. A branch on no remote
takes its numbers from a count of the host's own branches, so two branches
can hold one number. A wait on such a number is refused, and
runs no round. It names each branch that holds the number, then each
branch it could not read, with why, and exits `64`, since its `2` is a
conflict. `--branch <branch>` names the one meant, and the wait then
reads that branch alone. `sluice status <id>`, `sluice amend <id>` and
`sluice withdraw <id>` are refused the same way, exit `2`, and take
`--branch` too. Under `--json`, the error document's `next` gives the
command once with each branch:

```console
$ sluice withdraw 26
refused: submission 26 is on more than one branch: feature/a, feature/b; name one with --branch, as sluice withdraw 26 --branch feature/a
$ sluice withdraw 26 --branch feature/b
withdrew #26
```

With `--timeout`, as `90s`, `9m` or `1h30m`, it returns once that long
has passed and exits `5`, with the submission as it stands. The
submission stays in the queue. An agent whose tool calls end before a
result comes submits without waiting, then waits in steps, for as long
as `sluice wait` exits `5`:

```console
$ sluice submit main --no-wait --json
{"id":12,"head_revision":"8d2e07b65a1f4c39d0e8b7726f5a90c41e3db812","branch":"main","ahead":[]}
$ sluice wait 12 --timeout 9m --json
```

Under `--json`, it prints one document however it ends, out of time
and stopped with Ctrl-C included: the submission's record, as `sluice
status <id> --json` prints it but for its `notice`. Read the outcome
from its `state` and the exit. A landed or withdrawn submission leaves `sluice status
<branch>`'s listing, so searching that listing for an outcome never
finds one.

Without `--json`, it prints the submission's state as it changes and,
while its combination is under test, how far it has got:

```console
$ sluice wait 12
#12 queued
testing main + #12 · 3s of 45m
testing main + #12 · 7/12 tasks · running sluice:e2e 25m03s, site:prose 40s · 26m10s of 45m
testing main + #12 · 12 tasks to run, 0 replayed
passed · landed as b7d2e94
```

A submission blamed for a required test that a task it depends on
failed names the task failed, then the test it failed, and where the
task's log is kept. The test is never named as not run and has no log,
since it never ran. Read the task's log and fix the task:

```console
$ sluice wait 14
#14 queued
testing main + #14 · 3 tasks to run, 0 replayed
failed: api:integration
  root:integration failed by api:integration, a task it depends on
  on main + #14 (e20a6f9)
  log of api:integration: ~/.local/state/sluice/host/files/8c41a0e7…d2.d/api:integration.log
  log of the run: ~/.local/state/sluice/host/files/8c41a0e7…d2.d/run.out
the agent working in cards fixes it there and submits again
```

Under `--json`, the record's `failed` holds both: the task with its
`hash` and `log`, and the test with `failed_by`, as [the submission's
record](/reference/state/#a-submission) says.

After the `log of` rows, `log of the run` names `run.out`, the file that
holds what the whole run printed. It holds the task runner's own lines
around each test, up to the time limit or until its executor stopped.
Open it when a test's own log doesn't say why it
failed. A test that printed nothing of its own, as a `[tests] command`'s
test, has that same file as its `log`. A run on a system the branch's
policy names says `log of the run on <system>`, one line for each
system it failed on. A run whose output was gone before sluice read it,
its folder removed, says `no log of the run: what it printed was gone
before sluice read it`, and the submission is blamed all the same.
`sluice status <id>` names the same files after the submission's row:

```console
$ sluice status 14
main at c41e8f2 · 0 in the queue · testing 0 at once (up to 4)
  #14 cards  failed    agent-2  cards   api:integration on e20a6f9
  log of api:integration: ~/.local/state/sluice/host/files/8c41a0e7…d2.d/api:integration.log
  log of the run: ~/.local/state/sluice/host/files/8c41a0e7…d2.d/run.out
```

Under `--json`, the record's `run_logs` holds each failed run's, with its
`log`, and its `system` where the policy names systems. A run whose
output was gone has no `log`.

A wait reports its own submission, and never another's outcome as its
own. Its own is the number given, the submission a waiting submit made,
or, for `sluice wait <branch>`, the worktree's last. It's landed once
its branch holds its work, by whatever landing took it, its own queue's
or another's: `landed as 4e1a07c: main holds its work, by a landing not
its own`, exit `0`, with `landed_elsewhere` in its record. A submission
withdrawn though its work landed still reads withdrawn in `sluice
status <id>`, and the wait reports it landed all the same.

A later submission from its worktree, or its pull request, may carry
its work, as when its session submits again on top of it. The wait then
says so and follows that one, printing how far that one has got:

```console
$ sluice wait 12
#12 withdrawn by resubmission: #13 carries its work, so this wait follows it
testing main + #13 · 3s of 45m
landed as b7d2e94: main holds its work, by #13's landing
```

It ends with its own submission all the same. It's landed once `#13`
lands, exit `0`. It's withdrawn, exit `4`, once `#13` is blamed, in
conflict, or withdrawn with nothing carrying its work on, or once the
pull request is closed or sent back: `#12 withdrawn by resubmission:
#13, which carried its work, failed`, then `sluice status 13`. Out of
time or stopped, it prints `still waiting: sluice wait 12`. Under
`--json`, its document is its own submission's record, with
`carried_by` naming what it followed and how that stands:
`{"id":13,"state":"landed"}`, or `{"pull_request":41,"state":"closed"}`
for a pull request with no submission on this host. The outcome of
what it followed is that submission's own: the wait hands it over to no
one, and it reaches its session as any outcome does.

A pull request read closed is read against its branch as a round reads
it, from its remote, before the wait calls it closed without landing.
One another queue landed is landed, exit `0`, even where no command on
this host has fetched the branch since. A branch it can't read ends the
wait as one that couldn't read, exit `3`.

To a branch with pull requests, `sluice wait <branch>` follows the
worktree's pull request as a waiting `sluice submit` does. Once sluice
has queued the pull request at its latest commits, it follows that
submission as `sluice wait <id>` does: out of time or stopped, it
prints the submission's record under `--json`, and `still waiting:
sluice wait 12` without. Until then, its document under `--json` is
the one `sluice submit --status --json` prints,
`{"pull_request","branch","state","wait"}`, the state saying what the
pull request waits for, and `wait` the command that follows it by its
number from any folder, `sluice wait main --pull-request 41`. Out of
time or stopped before then, it prints that document under `--json`,
and without it says:

```console
still open: #41; sluice wait main --pull-request 41
```

Once its submission is decided, it prints the submission's record. Its own submission is the first it reads of the
pull request. When sluice takes the pull request in again on a new
head, as when the branch moves under it, the wait follows the new
head's submission and ends with its own, as above.

When another host takes the branch's pull requests in, the wait takes
none in and runs no rounds of that branch. sluice's host process
follows the pull request on GitHub for it instead, reading it and
sluice's check on its head at most once in a quarter of `[forge]
discovery`. It prints the check's title
and summary as they change. Above them it prints where the pull request
stands, again only when that changes:

```console
$ sluice wait main
#41 is submission 1406 on b, taken in by b
queued behind #38
  In main's queue; it lands once its combination passes.
```

The submission and the host after `is` are what sluice's check on the
pull request's head names, and the host after `taken in by` is the one
that runs `main`'s queue. The two differ, as in `#41 is submission 1406 on b,
taken in by c`, between a new host's taking the queue over and its first post.
Before the host takes the pull request in, it reads `#41 waits to be
taken in by b`. Where no host keeps `main` yet, it says so.

Its documents under `--json` gain two fields: the one `--status`
prints, the one a `--no-wait` submit prints and the one at its timeout.
`taken_in_by` is `{"host":"b"}`, the host that runs the branch's queue, and
`null` where none does yet. `queue` is the fields of the check's
[`sluice:queue` block](/guides/pull-requests/#what-sluice-posts),
and `null` where the check carries none:

```json
{"pull_request":41,"branch":"main","state":"queued behind #38","wait":"sluice wait main --pull-request 41","taken_in_by":{"host":"b"},"queue":{"host":"b","taken_in":true,"submission":1406,"state":"queued","ahead":[{"submission":1405,"pull_request":38}],"waits_for":[]}}
```

`queue.submission` is the pull request's number in the queue of the host
that takes it in. On this host, that number may name another
submission, or none, so a wait on it here follows the wrong work. Follow
the pull request with its `wait` instead.

It reports what GitHub shows with the words
and exit of a submission's outcome. Merged is `passed · landed as
b7d2e94`, exit `0`. Sent back is as the check names it, `failed: …`
with exit `1` or `conflict: …` with exit `2`. Closed without landing is
closed. Where the check's summary carries its `sluice:queue` block,
the block's `state` decides: `failed` or `conflict` is sent back and
`landed` is landed, even while GitHub still shows a run an earlier
failure completed. A check with no block is
sent back when it failed. Under `--json` it prints
`{"pull_request","branch","state","title"}`, the state `landed`,
`failed` or `conflict`.

While the pull request is open, the wait reads where it stands from the
words of sluice's check, and never from the color GitHub keeps for the
check. Once a check has failed, GitHub shows it failed for good, while
sluice posts its new words on it as the pull request is held, taken in
again and tested. A pull request held for the next submit, its check
saying `waiting: the next submit`, is sent back while it is a draft,
with exit `1`. Once a submit marks it ready for review, or somebody who
may push does after a failure or a conflict, it waits for the host that takes the branch's pull requests in to take it
in again. The wait then prints `waiting to be taken in by` and that
host's name, and goes on following it.

On a host where another takes the branch's pull requests in, `sluice
submit <branch> --status --json` prints a pull request landed or sent
back as it prints a decided submission's record. It names its `state`,
`landed`, `failed` or `conflict`, the check's `title` and `summary`, and
its `head`, `draft` and `sends`. It exits `0`, as `--status` does
wherever it finds the worktree's pull request. While the pull request
is open and out of draft, the `state` says whether anybody has offered its
latest commit as of now, though sluice's check may still say otherwise. One
that lacks nothing else reads `waiting to be taken in by` and that host's
name.

A submission that landed beside the queue ends with `landed as 4e1a07c
beside the queue: no required check reads its changes`, exit `0`, and
under `--json` its record has `"beside": true`. While one waits behind
another submission though no check reads it on the branch as it is,
its line says `waits behind #13: its checks read this change` or
`conflicts with #13's work`, and its record has `"beside": {"behind":
13, "why": "read"}` or `"why": "conflict"`.

A wait in the worktree a submission came from, or a pull request was
opened from, reports that submission's outcome to the session working
there, so it hands the outcome over once its report is written, as
[`sluice inbox`](#sluice-inbox) does, and the outcome stays owed until
it is confirmed. `--confirm` confirms it on receipt, for a caller that
keeps what it is given. Under `--json`, the record it prints carries its
`delivery` as the wait leaves it. A wait on another worktree's
submission or pull request hands nothing over, and nor does one that
ends out of time or stopped. A submission by name came from no worktree, and nor did a
pull request from a branch sluice lands on, so a wait on either hands
nothing over, wherever it runs. In a bare repository or a git directory,
which has no files checked out, a wait hands over only what one in a
worktree on the branch its `HEAD` names would. Where it runs in no herdr
pane, the log's `handed` line names the agent there, `SLUICE_AGENT`,
else the branch. An outcome already confirmed is reported as it stands.
When the wait can't record the hand-over, it says so on stderr, and
`sluice inbox` hands the outcome over.

## `sluice inbox`

`sluice inbox`, run in a worktree, hands over each outcome still owed to
the worktree's submissions: decided, and not yet confirmed by the agent
working there. It hands over every submission from the worktree's
branch, on any branch, that landed, was blamed or conflicts. A pull
request opened from that branch counts as the branch's where no
`[branches]` table names the branch. No worktree pushes a branch sluice
lands on, so a pull request from one is no worktree's, and nor is a
[submission by name](#submitting-a-branch-by-name): no `sluice inbox`
collects either. A withdrawn submission, and one still queued or under
test, is not collected, except the notice of a
[hold](#a-check-that-holds-the-branch) while it keeps a submission
waiting. `--worktree <path>` collects for another
worktree.

In a bare repository or a git directory, which has no files checked
out, `sluice inbox` collects only what a worktree on the branch its
`HEAD` names would, even where that branch has no commit yet. Where its
`HEAD` names no branch, it collects nothing.

Each outcome is an event of the store of its submission's drive,
numbered by its place in that store's order
([state](/reference/state/#outcomes-owed)). sluice holds one
position in each store for each worktree and each pull request: the
number of the last outcome confirmed there, whatever its branch. An
outcome is owed while its number lies past its worktree's position in
its store, so a confirmation also covers the worktree's earlier outcomes
in that store, on any branch. The notice a round types
into the session's herdr pane, a `sluice wait` or waiting submit in the
worktree that reports it, and `sluice inbox` each hand it over, and none
of them confirms it: a session that stops before it acts on an outcome
is handed it again by its next `sluice inbox`. Each hand-over is an
event of the outcome's store, and [the host's log](/reference/state/#the-log)
says where it reached: the herdr pane where the command runs in one,
else the worktree's path, else, in a bare repository or a git directory,
the agent, `SLUICE_AGENT`, else the branch. Once the agent has acted on
an outcome, `sluice confirm <key>` confirms it, and no inbox hands it,
or an earlier outcome of the worktree in that store, over again. A
blame or a conflict submitted again from the same worktree is confirmed
by that submit, since submitting again acts on it. The outcomes come in
the order of each store, so a session confirms each one after it acts on
it, in that order.

A session that starts again, after a restart or on another host, runs
`sluice inbox` once, in place of keeping a `sluice wait` for each
submission it made. So does a tool that submits with `--no-wait` and
never waits: it runs `sluice inbox` when it next looks.

```console
$ sluice inbox
[sluice] #12 landed on main as b7d2e94.
testing main + #12 · 12 tasks to run, 0 replayed
passed · landed as b7d2e94
Confirm it once you have acted on it: sluice confirm 12:landed

[sluice] #13 failed on feature/cards: cli:test. sluice wait 13 shows why.
testing feature/cards + #13 · 3 tasks to run, 0 replayed
failed: cli:test
  on feature/cards + #13 (e20a6f9)
  log of cli:test: ~/.local/state/sluice/host/files/5c0e97aa…d1.d/cli:test.log
  log of the run: ~/.local/state/sluice/host/files/5c0e97aa…d1.d/run.out
the agent working in cards fixes it there and submits again
The end of what cli:test printed:
greeting: no name given
Confirm it once you have acted on it: sluice confirm 13:failed
```

Each outcome opens with its notice, the words a round types into the
pane, then what `sluice wait <id>` prints for it, then a last sentence
naming its key. Where a check failed on this computer, the words hold
the newest lines it printed, at most 20 lines and 2 KB for all of the
submission's failed checks, with each secret sluice knows replaced by
`[redacted]`. The round types them into the pane after its notice too.
A check that ran elsewhere, as in a pool, adds none. An outcome nobody confirmed within the host's
[`[deliveries] expire_after`](/reference/configuration/#deliveries),
a week where unset, has expired, and is still owed: its last line opens
`Expired at 2026-11-15T10:02:00Z, still owed.` A blank line comes
between outcomes, and nothing at all is printed when nothing is owed.

`--confirm` confirms on receipt in the same call: it moves the
worktree's position in each store to the last outcome it hands over
from it, and prints no line naming a key. It is for a caller that keeps
what it is given for readers of its own. `--new` hands over only the outcomes nothing has
handed over yet, no notice typed into the pane and no inbox or wait
that printed them: for a harness that collects on each new outcome.

While it prints and records a store's outcomes, it holds that store's
outcomes, as a round does while it records and pushes one, so no round
pushes the same outcome into the pane meanwhile. It
prints before it records: one stopped between the two leaves the
outcome owed with no hand-over by it, and the next `sluice inbox` hands
it over again in the same words.

Under `--json`, it prints one document. `outcomes` holds each outcome
as the submission's record that `sluice wait <id> --json` prints, with
`delivery` as this run leaves it, and `notice`, the one line, followed
for a failure by what its checks printed last. It is `[]` when nothing
is owed:

```json
{
  "outcomes": [
    {
      "schema": "sluice/submission@1",
      "id": 12,
      "branch": "main",
      "head": "4f0c1d2e9a",
      "from": { "agent": "cards", "worktree": "cards",
                "path": "/home/me/wt/cards" },
      "submitted": "2026-10-28T09:12:03Z",
      "after": [],
      "priority": 0,
      "attempt": 1,
      "state": "landed",
      "tested": { "combination": "9ab3d07c11", "on": "c41e8f2d90", "submissions": [12] },
      "result": "passed",
      "landed_as": "b7d2e94f03",
      "notice": "[sluice] #12 landed on main as b7d2e94.",
      "delivery": {
        "key": "12:landed", "number": 4, "reader": "cards", "state": "owed",
        "recorded_at": "2026-10-28T09:40:12Z", "expires_at": "2026-11-04T09:40:12Z",
        "handed": [{ "by": "inbox", "at": "2026-10-28T10:02:41Z" }],
        "confirmed": null, "known": true
      }
    }
  ]
}
```

A script may rely on these fields of each element: `id`, `branch`,
`state` (`landed`, `failed` or `conflict`), `notice`, `delivery`,
`from.worktree` and `from.path`. A landed one has `landed_as`. A failed
one has `result`, `failed` or `timed out` when the time limit ended it,
and `failed`, each with its `task` and, where it was kept, its `log`. Its
`run_logs` gives each failed run's `log`, where what the run printed is
kept, left out where that was gone. A
conflicting one has `conflict`, with its `paths` and `with`, each with
the `id` of a submission it conflicts with. A later sluice keeps these
names and what they mean, and only adds fields.

`delivery` is where the outcome stands: its `key`, its `number` in its
store's order, its `reader` (the
worktree's branch, or `pull/<n>` for a pull request), its `state`
(`owed`, `expired`, or `done` once the reader's position reaches it),
when it was recorded and when it expires,
each time it was `handed` over and how, `confirmed` (when, or `null`)
and `known` (whether anything has been confirmed under its reader's
name). `sluice status <id> --json`, `sluice wait --json` and a waiting
submit's give it too, whether or not its submission has left the
queue. A submission by name, a withdrawn one and one not decided have
none.

A branch whose records it cannot read, or a store, stops no other: it
hands over what it could read, says which branch or store it could not
and why on stderr, `sluice: could not read feature/cards's records: …`
or `sluice: could not read sluice_d1: …`, and exits `3`. Under `--json`,
the document adds `unread`, each `{"branch","error"}` or
`{"store","error"}`, present only then.

It exits `0` whether anything was owed or not, and `3` when a branch's
records or a store could not be read or sluice itself failed. A worktree on no
branch has submitted nothing: `sluice inbox` there prints nothing, or
`{"outcomes":[]}` under `--json`, and exits `0`.

## `sluice outcomes`

`sluice outcomes`, run anywhere in the repository, gives every outcome
of the repository in one drive's store past a position. It is for a
tool that keeps its own position in a store of its own, such as flume
host.
`--drive <id>` names the drive, and with none it reads the host's own,
`local`. A position is one number of that store's order: the number of
the last of the store's outcome events that a read took in. `--after
<number>` gives the position an earlier read gave, and with no `--after`
the store is read from its first event.

It records nothing: no hand-over, no confirmation, and no position for
its reader, so the same position gives the same outcomes. The reader
saves the position the read gives with what it does with the outcomes,
and gives it back as `--after` next time. It filters by no reader. A
session in a worktree collects its own with [`sluice inbox`](#sluice-inbox)
and confirms them with [`sluice confirm`](#sluice-confirm), whose
position sluice holds.

```console
$ sluice outcomes
[sluice] #12 landed on main as b7d2e94.
[sluice] #13 failed on feature/cards: cli:test. sluice wait 13 shows why.
position: 7
```

It prints each outcome's notice, in the store's order, whatever its
branch, then one line, `position:` and the number. Under `--json`, it
prints one document. `outcomes` holds each outcome as the submission's
record that `sluice wait <id> --json` prints, with its `notice` and its
[`delivery`](#sluice-inbox), whose `key`, `reader` and `number` name it.
`position` is the number:

```json
{
  "outcomes": [
    { "id": 13, "branch": "feature/cards", "state": "failed",
      "notice": "[sluice] #13 failed on feature/cards: cli:test. sluice wait 13 shows why.",
      "delivery": { "key": "13:failed", "number": 7, "reader": "cards", "state": "owed" } }
  ],
  "position": 7
}
```

A `--after` that isn't a whole number, such as a list of branches, is
refused, and so is a `--drive` that is no drive.
The refusal names the option and what it couldn't read, with the error
document under `--json`, and exits `2`; nothing is read. A drive of which this host
keeps no store reads as empty: `outcomes` is `[]` and `position` the
number given. A store that can't be opened gives nothing, keeps the
number given, says which store and why on stderr, and exits `3`. An
outcome whose branch's records it can't read stops no other. It gives
each outcome whose branch it could read. Its `position` is the number
before the first outcome it couldn't give, so a later read gives that
one again. It says which branch and why on stderr, and exits `3`. Under `--json` the
document adds `unread`, each `{"branch","error"}` or `{"store","error"}`,
present only then. It starts no host process: where none answers, it
says that no sluice host runs and exits `3`. It exits `0` when it read
the store and each outcome's branch.

## `sluice confirm`

`sluice confirm <key>...`, run in a worktree, confirms each outcome of
the repository its key names, in whichever store holds it, once its
agent has acted on it. The key is the one its notice and `sluice inbox`
give it: `12:landed`, `13:failed` or `14:conflict`. It moves the
worktree's position in that store to the outcome's number. A confirmed
outcome, and each earlier outcome of the worktree in that store, on any
branch, is handed over no more, by any inbox, notice or wait.

```console
$ sluice confirm 12:landed
confirmed 12:landed (#12 landed on main)
$ sluice confirm 12:landed
12:landed adds nothing: cards's position stands at 12:landed on main, number 4, since 2026-10-28T10:40:12Z
```

A key at or before the worktree's position, confirmed again or passed
by a later confirmation, writes nothing. It says where the position
stands, the key, branch and number of its outcome and since when, and
exits `0`. An expired outcome is confirmed as an owed one. A key no
store holds for the repository is not found, with `sluice inbox` to list
the keys, and exits `1`.
A key whose outcome is owed to another worktree is refused, naming it,
and exits `2`: `sluice confirm <key> --as operator` confirms it for that
worktree, as for one removed before it confirmed, and the host's log
names the operator as who confirmed. A store it could not read is named
on stderr, and a key not found exits `3`, since it may be there. Given
several keys, it answers each in order and exits with the worst: `3`
over `2` over `1`.

Under `--json`, it prints one document, `confirmed`, each key's `key`,
`branch`, `reader`, `at` and `first`, `true` where this call confirmed
it. Where `first` is `false`, `position` gives the `key`, `branch` and
`number` of the outcome the position stands at, and `at` the time it moved there. A key refused or not found gives the error document, with its
`kind` and `next`.

## `sluice daemon`

sluice starts its own host process when work arrives and lets it end
once nothing is in play, so nothing needs `sluice daemon`. A machine
that runs queues for other hosts, and runs no sluice command itself,
may keep it running instead. `sluice daemon` is that host process, in
the foreground, and it never ends for being idle. It moves every
repository in the host's index, and every one that the host's drives
register and the host keeps a clone of under
[`[clones] root`](/reference/configuration/#clones), though no command
ran there. The work that other hosts of the drive submit is among what it
moves. Started in a repository that
has sluice, it adds that repository to the index, as every command
does.

- Started while a host process that ends when idle runs, it has that
  process end and takes its place. The tests that process ran end with
  it, and the daemon runs them again. Where that process hasn't ended
  within the time a hand-over is given, seventy seconds, it exits `3`
  naming the host process's log.
- Started while another `sluice daemon` runs, it says once on stderr
  which one it waits for, and takes its place once that one ends.
- A newer sluice's command has it start afresh in its own process as
  that command's sluice, keeping its process ID, so whatever keeps it
  running keeps the new one.
- `SIGTERM` or `SIGINT` stops it: each repository's round finishes, the
  tests it started end, and it exits `0`. A test it ended has no
  outcome, and the next host process runs it again. Run
  [`sluice drain`](#sluice-drain) first, and the stop ends no test.
- Its service manager stops it with its whole process group. A new
  sluice is no reason to restart it: `sluice hand-over` has it start
  afresh as the new sluice and keep its tests.
- Where a service manager keeps it running, the host's settings say
  [`[daemon] managed = true`](/reference/configuration/#daemon).
  No command then starts a host process of its own: a command that
  finds none answering fails at once, naming the service manager.

Once it holds the host, what it says goes to `host/log` in
[sluice's state](/reference/state/#the-hosts-log), as the host process's
does. That log is turned over at 16 MiB, and the four before it are kept.

## `sluice --version`

`sluice --version` names the revision sluice was built from and the
build that made it, and no version:

```console
$ sluice --version
sluice revision 8d41b7c0e5a2f3d9b6c1e4a7f0d3b8c2e5f1a9d4, built by rustc 1.91.0 (f8297e351 2025-10-28) for aarch64-apple-darwin
```

A sluice's version is its package's. It reads the file `sluice.version`
beside its executable, the path resolved through every link: one line
that holds three numbers, such as `0.127.0`. The flake's `withVersion`
writes that file, as each install from a release's archive does: the
setup skill's and sluice's action's. A release's
archive holds no version itself. A sluice built from source, or installed from the flake alone,
has no version, and every command runs from it all the same.

Each command says its version, its revision and its build to the host
process, and the overview's `host_process` gives the host process's. A
sluice of no version counts as older than every version, and as old as
another of none.

## `sluice hand-over`

Every test that sluice's host process runs is its child, and ends when
the host process ends. A host process asked to hand over starts afresh
in its own process instead, keeping its process ID, so its tests go on.
`sluice hand-over` asks it, where the host process that answers runs
another sluice than this one: it has that process start afresh as this
sluice, waits for it to answer, and says so on one line:

```console
$ sluice hand-over
sluice: the host process 4127, which ran /nix/store/…-sluice-0.98.0/bin/sluice, started afresh as /nix/store/…-sluice-0.99.0/bin/sluice
```

It says nothing where the host process runs this sluice already, or
where none answers, and it starts none. A service manager's activation
runs it after it installs a new sluice, in place of a restart, which
would end the tests. A newer sluice's command does the same by itself.
It exits `3` naming the host process's log where the host process does
not start afresh within seventy seconds.

A sluice older than the newest sluice that has run as the host's
process asks no host process to hand over or to end, and uses the one
that answers as it is. A host process refuses its ask, naming both. A
sluice of no version is older than every version, so it hands over only
a host process of no version. Where no host process answers, it starts
none where a sluice of a version has run as the host's process, as
`host/newest` in [sluice's state](/reference/state/) records,
and exits `3`:

```console
sluice: a sluice of no version (revision 8d41b7c0e5a2f3d9b6c1e4a7f0d3b8c2e5f1a9d4) starts no host process: sluice 0.127.0 has run as this host's process (/nix/store/…-sluice-0.127.0/bin/sluice). Run sluice 0.127.0 or newer, or remove /Users/me/.local/state/sluice/host/newest to run its host process.
```

## `sluice drain`

A stop of sluice's host process ends the tests it runs. `sluice drain`
closes the host to new tests and waits until each one that runs has ended,
so a restart ends none. Run it before you restart the machine, or the
service that keeps `sluice daemon`:

```console
$ sluice drain
the host is drained: it starts no check until `sluice undrain` or a restart
waiting for 2 checks:
  acme/shop main · a combination's checks in sluice/try/main/4 · 4m 12s
  acme/site feature/menu · an agent's check in unit/menu · 12s
waiting for 1 check:
  acme/shop main · a combination's checks in sluice/try/main/4 · 4m 40s
no check is left on this host
$ systemctl --user restart sluice    # or restart the machine
$ sluice overview                    # the tests that waited now run
```

A new version of sluice needs no drain:
[`sluice hand-over`](#sluice-hand-over) keeps the tests that run. This
version needs an empty queue instead, where the sluice before it kept
its queue in files or refs: [Upgrade to the drive's
store](/guides/upgrade-to-the-store/) gives the steps.

The drain covers the whole host, every repository on it, and runs from any
folder. It ends no test and has no time limit. A run that has its room and
is about to start counts as running. The command prints the list again each
time it changes. A preview that's up is named apart, as `stays up`, and the
drain doesn't wait for it; the restart may end what it runs.

While the host is drained, sluice still queues what's submitted and lands
what has passed. No combination's run, `sluice exec` or preview's command
starts: each waits, and starts once the host opens. Another host or a pool
of the branch may take the queue's runs meanwhile.

The host opens at the restart: a host process that starts after a stop, a
kill or a restart of the machine takes tests. A drained host stays drained
through a hand-over, when `sluice daemon` takes over from a host process that
ends when idle, and when that host process ends for being idle.

Run `sluice drain` in a shell, never through `sluice exec`: the drain would
wait for the run that holds it.

| exit | when |
|---|---|
| `0` | no test is left, or `--no-wait` was given: the host is drained |
| `1` | `sluice undrain` opened the host while the command waited |
| `3` | the host couldn't be drained, which leaves it open, or the host process ended while the command waited, and its tests ended with it |
| `130` | Ctrl-C ended the wait. The host stays drained, and its tests run on |

`--no-wait` closes the host, names the tests that run and exits. A second
`sluice drain` waits for the same tests.

`--json` prints one document as the command ends: `drained`, when the host
was drained, `null` once it was opened; `waiting_for`, the tests that still
run; and `previews`, those that stay up:

```json
{
  "drained": "2026-12-20T12:00:00Z",
  "previews": [
    { "branch": "main", "name": "preview/4be1a09c77d2", "repository": "acme/shop", "revision": "4be1a09c77d2" }
  ],
  "waiting_for": [
    {
      "branch": "main",
      "kind": "combination",
      "place": "sluice/try/main/4",
      "repository": "acme/shop",
      "started": "2026-12-20T11:55:48Z"
    }
  ]
}
```

`kind` is `combination`, `agent`, `preview`, or `asked` for a
[`sluice check`](#sluice-check). `branch` is `null` for a test
that an older sluice started and whose record names none, and `place` is
`null` for a run about to start.

## `sluice undrain`

`sluice undrain` opens a drained host, where you drained it and no restart
follows. What waited starts at once, as room allows:

```console
$ sluice undrain
the host takes checks again
```

On a host that isn't drained it says so and changes nothing. Both exit `0`.
It exits `3` where the host couldn't be opened, which leaves it drained.
`--json` prints `{"opened": true}`, or `false` where the host was open. An
agent never runs it unasked: whoever drained the host is about to restart
it.

## `sluice refresh`

`sluice refresh` brings this host's copy of the repository's remotes up
through sluice's host process, in place of a `git fetch`. The host
process is the one fetcher of each repository on the host, and nothing
else on the host fetches. It asks each remote and prints each one's copy
as the [overview](#sluice-overview) gives it: when its last answered
fetch began, and the remote's words while a refusal stands.

```console
$ sluice refresh
origin as fetched at 2026-12-12T10:00:00Z
upstream never fetched on this host
```

`--remote <name>` asks that remote alone, which must be one of the
repository's. With a branch, `sluice refresh <branch>` gives the branch
as its remote holds it now. It asks the remote the branch's policy
names, or the one `--remote` names, and prints the branch's revision
there before the copy:

```console
$ sluice refresh main
main on origin at 4f0c2a1 · origin as fetched at 2026-12-12T10:00:00Z
$ sluice refresh bolt/gone --remote origin
origin has no branch bolt/gone · origin as fetched at 2026-12-12T10:00:00Z
```

Where the branch's policy keeps it in this host's own refs and no
`--remote` is given, the refresh reads the host's own branch and fetches
nothing: `main is this host's own branch, at 4f0c2a1: nothing was
fetched`. With `--remote`, it reads the branch on that remote whatever
its policy says, in a repository with no queue on this host too.

The host process makes one fetch for many asks. A refresh within 10
seconds of a fetch of the remote gets that fetch's answer and fetches
nothing of its own, so twenty refreshes and a submit within those
seconds make one fetch. After the remote refuses a fetch, the host
process asks it again only after the wait the
[one-shot reads](#one-shot-reads) give. A refresh in that wait fetches
nothing, and answers with the copy as last fetched, its age and the
remote's words.

A refresh waits for no round. The host process answers it while a round
runs, and a refresh during a round's fetch shares that fetch. Until it
answers, the host process says every ten seconds that it's fetching:

```console
waiting: sluice host is fetching for the refresh (10s since it was asked)
```

A refresh writes no state and starts no round. Like a
[change](#changes), it starts the host process where none answers.

With `--json`, its output is one document, whatever its exit. For a
branch, it gives `branch`, `remote`, `revision`, `began`, `ended` and
`refused`:

```json
{"began":"2026-12-12T10:00:00Z","branch":"main","ended":"2026-12-12T10:00:02Z","refused":null,"remote":"origin","revision":"4f0c2a1d9e8b7c6a5f4e3d2c1b0a9f8e7d6c5b4a"}
```

`revision` is `null` where the remote has no such branch. `remote`,
`began`, `ended` and `refused` are `null` for a branch the host keeps in
its own refs. With no branch, the document is `{"copies": [...]}`, each
remote's copy with `remote`, `began`, `ended` and `refused`, as the
overview gives them.

| exit | meaning |
|---|---|
| `0` | each remote asked answered, and the branch, where one is named, is there |
| `1` | the remote answered, and it has no such branch |
| `2` | refused: the repository has no such remote, and nothing was fetched |
| `3` | a remote's refusal stands, its words on stderr, or sluice itself failed |

While a refusal stands, the refresh still prints the copy as last
fetched and its age, with the first of the remote's words:

```console
$ sluice refresh main
main on origin at 9b1d3e0 · origin as fetched at 2026-12-12T09:58:10Z · its last fetch was refused: fatal: unable to access 'https://github.com/acme/app/'
sluice: the last fetch of origin was refused: fatal: unable to access 'https://github.com/acme/app/': Could not resolve host: github.com
```

It exits `3`, so `sluice refresh main && git merge origin/main` merges
no old copy. Under `--json`, `refused` holds the remote's words.

Another tool's resident asks the same on sluice host's socket, after its
hello, as a [worktree's submitter](#a-worktrees-submitter) claims a
worktree:

```json
{"ask":"refresh","folder":"/w/app","branch":"main","json":true}
```

It names `remote` too, where it asks one. The host process answers with
`{"output": {"stdout", "stderr", "code"}}`: what the command prints, its
lines on stderr and its exit. A host process of an older release
answers with an error that names its version.

## Exit codes

| exit | meaning |
|---|---|
| `0` | landed, whatever failed after the landing: what failed is on stderr, after `sluice: after the landing:` |
| `1` | failed: this submission was blamed |
| `2` | a conflict, or a refusal |
| `4` | withdrawn, and none of its work landed |
| `5` | `sluice wait --timeout` ran out; the submission stays queued |
| `6` | the forge refused its landing: held, with the forge's words, and pushed again by a round once a minute at most, even with submissions waiting behind it, until the forge takes it or one of its submissions is withdrawn ([above](#a-landing-the-forge-refused)). Under `--json`, the submission's record carries `refused`, the forge's `words` and `at`. Also where [no host can run its tests](#no-host-can-run-its-tests): it stays queued. Under `--json`, stderr says which host and what it lacks |
| `7` | refused: the worktree or the branch is claimed, and only its submitter submits it; nothing was submitted ([above](#a-worktrees-submitter)). Under `--json`, the error is of kind `claimed` |
| `130` | stopped with Ctrl-C; the submission stays queued |

A submission has landed once its branch holds its work, and nothing that
fails after that changes it. A waiting submit or `sluice wait` whose
round moves the branch and then fails, releasing the combination's
checkout or handing the outcome over, prints the landing and exits `0`. What
failed is on stderr, on its own line:

```console
passed · landed as b7d2e94
sluice: after the landing: the release command of … ended exit status: 1: usage: scripts/preview up
```

Under `--json`, stdout holds the submission's record alone, its `state`
`landed`. When the round stopped before recording the landing, the
record is the one the next round writes.

Every command, not only submit, exits `3` when sluice itself fails (a
repository it cannot open, a record it cannot read), with the cause on
stderr. A waiting submit or `sluice wait` does so only while the
submission has not landed. `sluice wait`, `sluice status`, `sluice
amend` and `sluice withdraw` find a submission by its number. Each exits
`3` as well when the number is on none of the branches it could read
while some branch could not be read, and names each such branch with
why. Each says there is no such submission, exit `1`, only when every
branch was read. Each refuses a number more than one branch holds,
naming each branch, until `--branch <branch>` names one: `sluice wait`
exits `64` for it, and the others `2`. A round sluice's host process
could not run never ends a wait (see [Who runs the rounds](#who-runs-the-rounds)). A command exits `64` when it cannot read its
command line: an unknown command, flag or value, or a missing argument. `64` is kept apart from
`2`, so a mistyped flag is never taken for a conflict. `--help` and
`--version` exit `0`.

sluice tries a call to a remote again when the remote never answered it:
a connection not made, a server error such as a 5xx, a token refused.
That holds for every call, a git fetch or push or a call to GitHub's
API, and sluice pauses longer before each try. It tries for five minutes in a waiting submit or
`sluice wait`, ending sooner at `--timeout` or Ctrl-C, and for thirty
seconds in any other command. A push whose answer was lost is never
pushed again: sluice reads the branch on the remote, and what it holds
says whether the push was made. A check run, a comment or a pull request
whose answer was lost is looked for on GitHub before it is made again,
so it is never made twice. A workflow's run is never started twice. A
run whose start went unanswered shows as started in the branch's log,
with GitHub's words, and sluice starts it again only when no job for it
appears.

A waiting submit or `sluice wait` whose read GitHub still cannot answer
once those five minutes are spent exits `3` as well, saying it could not
read and how long it tried, apart from any outcome:

```console
could not read #77: sluice wait main --pull-request 77
sluice: could not read #77 for 5m03s, so whether it landed is not known: GET /repos/o/r/pulls/77: 503 Service Unavailable
```

Under `--json`, stdout holds the error document, with that command in its
`next`. Whether the submission landed is not known then: only its record
says, and the command in `next` reads it again. An outcome only ever comes
from the submission's record.

With `--json`, a command that cannot do what it was asked still prints
JSON on stdout, one document in place of the one it would have printed:

```json
{"error":{"kind":"refused","message":"no branch feature/none","next":["sluice branch create feature/none --from main","sluice overview"]}}
```

`kind` says why:

| `kind` | exit | meaning |
|---|---|---|
| `refused` | `2` | sluice won't do what it was asked |
| `claimed` | `7` | only the submitter of a claimed worktree or branch submits it |
| `not_found` | `1` | what it was asked about doesn't exist |
| `unanswered` | `3` | a push that the command made got no answer, and the remote may hold it all the same |
| `internal` | `3` | sluice itself failed, a push that the remote refused among it |

The cause of an exit `3` is on stderr as well. `next` holds the commands
that move it on, and is empty when there are none.

A `refused` submission of a branch to its base, while a take of the base
into the branch is under test, also has [`takes`](#sluice-branch): the same
submit is taken once they are decided. An error can hold more keys than a
reader knows, and the reader passes over them.

An `unanswered` error also names the `ref` that was pushed to and the
`head` that the remote may hold there:

```json
{"error":{"head":"4f1c2aa…","kind":"unanswered","message":"pushing refs/sluice/heads/4f1c2aa… to origin failed: error: RPC failed; HTTP 502; the push went unanswered, and origin has no refs/sluice/heads/4f1c2aa…; origin may hold refs/sluice/heads/4f1c2aa… at 4f1c2aa… all the same","next":[],"ref":"refs/sluice/heads/4f1c2aa…"}}
```

A `sluice submit` that ends so hasn't submitted its work. Run the same
submit again: it makes nothing twice, whether or not the first push
reached the remote. Where the remote holds what was pushed when sluice
reads it back, the push was made, and the submit goes on with no error.

The smaller commands print one line each under `--json`, and anything
else they say goes to stderr:

| Command | Document |
|---|---|
| `sluice step` | `{"branch","outcome","released","previews_released","releases"}`: `outcome` is `stepped`, `busy`, `elsewhere`, `untrusted`, `contended` or `held`; `released` and `previews_released` name the worktrees and previews the round freed because they were gone or released because their command failed, and `releases` each combination's checkout whose release failed, was held or found gone, with `release` (`failed`, `held` or `gone`), `failed` and `tries`. A worktree or checkout found gone carries `ran`, whether its stored release ran, and `failed`, what it printed when it failed; a preview found gone carries them under `gone`. A held round adds `held`, with `read`, `lacks` and `since`. An `untrusted` one adds `untrusted`, the words that name this computer's signer and the lines that the branch's policy lacks |
| `sluice branch` | `{"branch","created","from"}`, `{"branch","deleted","into"}` or `{"branch","accepted","lacked"}` |
| `sluice amend` | `{"id","after","priority"}`, as the submission now stands |
| `sluice withdraw` | `{"id","state":"withdrawn"}`, with `"already":true` when it was withdrawn before. While the withdrawal is only asked for, as during the push that lands it or where another host runs the branch's queue, `state` is the one that the submission has, with `"asked":true`, and it can still land: `sluice wait` tells its end |
| `sluice release` | `{"worktree","released"}`, or `{"preview","released"}` for a preview; `released` is `false` when the policy names no release command, the folder is in no worktree, or the release failed. Where no host process answers a worktree's release, `{"worktree","released":false,"reason"}`. With `--accept-failure` it adds `accepted`, and a release that failed adds `failed`. For a held checkout, `{"place","released","accepted","failed"}` |
| `sluice protect` | `{"protection":"installed","changed","held"}`: `changed` is `false` when the hook was in place already, and `held` lists each worktree that has checked out a protected branch; with `--remove`, `{"protection":"removed","changed"}`; with `--list`, `{"protected","pull_requests"}`, the patterns of every `[branches]` table and of those that take pull requests |
| `sluice forge check` | `{"branch","ok","checks"}`, each check with its `ok` and `message` |

A submit following a pull request exits `1` as well when the pull
request is closed without landing.

`sluice preview` exits `0` once its command has started, or with
`--wait` once the preview is up; `1` with `--wait` when its command
failed; `2` when the revision or the branch is refused; `130` when
stopped while it waits.

`sluice release` exits `1` when the release it ran failed, saying what
failed, or when the policy that names its release command could not be
read, naming the branch, and `0` otherwise, nothing to release included.

`sluice exec` exits `0` when every test passed, `1` when one failed, was
not run, could not run or timed out, `2` on a refusal, and `130` when stopped with
Ctrl-C, which ends the run. With a command, it exits with the command's
code.

`sluice equip` exits `0` when every step passed, or there was none, `1`
when one failed, and `2` on a refusal.

## One-shot reads

`sluice status` in each form, `sluice overview` without `--watch`,
`sluice` with no command, `sluice branch lead` without `--from`, a forecast, `sluice submit --status`,
`sluice inbox`, `sluice outcomes` and `sluice check --status` are
answered by sluice's host process. The command sends
its folder and its arguments to the host process, and prints what the
host process answers, with its exit code. It runs no git, and reads no
record and no result. The answer holds every change that a command of
sluice's made before the read was asked. The host process reads what a
change wrote at once, beside the round in flight, and asks no remote for
it. A read waits for that alone: for no round, no pass over the
repository's branches, no remote and no change made after it was asked.
So a status during a long round, a long release or a long step is
answered at once. A command that changes something still waits for the
round in flight, and says every ten seconds until then where it stands.
The host process reads every branch, its queue, the pull requests it
follows and the results it needs as it holds them. Many reads of one
thing that come while one is in flight share it.

A read changes nothing. It starts no host process, and the host process
puts back no branch protection hook for it, notes nothing in its index,
starts no reading and asks no remote for it. `sluice inbox` records
only that it handed each outcome over, so the round pushes no notice of
an outcome its reader already got. It waits for no notice being pushed:
an outcome whose notice is on its way to the session is handed over by
both, under the same key. `sluice overview --watch`, `sluice
protect --list`, `sluice forge check` and `sluice pool check` are reads
too.

No reading asks the repository's remote. The host process asks it only
for an act that needs what the remote holds: a submit, a
[refresh](#sluice-refresh), `sluice step`'s round, and a round about to
write a combination or a landing, or to push a landing. A round that
waits on a result another host or system gives asks once a minute, and
once more when the bound of another host's claim on a run passes. A
round that waits on this host's own tests, on a hold or on another
combination asks nothing. A round pushes a landing the forge refused
again once a minute at most, even with submissions waiting behind it.
Each ask fetches every branch and sluice's refs on the remote in one
call, and the asks within 10 seconds of a call share it. Every other
read shows each branch on the remote as the
last ask fetched it, so a branch only another host moves is shown at the
revision of this host's last act. Its queue is read from the store, and
is as new as the store. After the remote refuses an ask, it is asked again
no sooner than 10 seconds after the refusal ended, then 20, then 40,
then once a minute, until it answers. Where the remote's words name a
longer wait, such as `Retry-After: 300` or `try again in 5 minutes`, it
is asked again no sooner than that, past the minute. A remote host that
refuses the sign-in or the rate, as git's `Authentication failed`,
`error: 429` or `rate limit` say, holds back every repository on it
until the refused one's wait ends. Each of the user's sluice host
processes on the host honours it. An act's ask of a held repository
makes no call. The act reads the repository as last fetched, and gets
the remote's refusal. sluice's words below it name the remote host, the
refused repository and when the hold ends. A refusal of one repository,
such as `Repository not found`, holds back that repository alone. At
most 4 reads of a remote, fetches and listings of every repository, run
at one time on the host, across the user's sluice host processes. A
fifth waits for one to end, for as long as a try may take. A push waits
for none. The host process keeps when it last asked each remote and how
many asks in a row the remote refused. So a host process that starts
again keeps the wait after a refusal, and the 10 seconds after a call.
A watch, a wait and a look take no pass, and fetch and push nothing:
the reading each makes, at a watch's opening, at a wait's step and at
its end, is a look, which runs no round. A repository that only a watch
follows, and that no command of sluice's has changed on this host, is
read by looks alone.

The host process waits for the read of a change for about half a minute
at most. Only a host whose own files are not read in that time meets the
bound. Past it, where that read failed, or where the host process last
read the repository more than a minute ago, it answers from the
repository as it holds it all the same, and says on stderr when it last
read it:

```console
sluice: warning: sluice's host process last read it at 2026-11-13T09:14:02Z; this reads the repository as the host holds it
```

Where no host process answers, a read starts none. It says so on
stderr, and exits `3`; with `--json`, its output is the error document,
whose `next` names `sluice daemon`:

```console
sluice: no sluice host runs, and a read starts none: `sluice daemon` keeps one running, and a command that changes something starts one
```

Where a service manager keeps `sluice daemon`
([`[daemon] managed`](/reference/configuration/#daemon)), it
names the service manager instead. Where the host process ends before
it answers, the command says that sluice's host process did not answer,
and exits `3`. A host process of another release that does not know the
read answers with an error that names its version and the sluice to run.

## Changes

sluice's host process makes each change: a submit, `sluice amend`,
`sluice withdraw`, `sluice confirm`, `sluice release` of a preview or of
a checkout held because its release failed, `sluice branch create`,
`accept`, `delete`, `set-aside` and `lead --from`, `sluice check` without `--status`, and
`sluice protect`. It answers `sluice
previews` the same way, since listing the previews frees each one whose
checkout is gone. Neither `sluice previews` nor `sluice wait` starts a
queue. In a repository whose queue the host process doesn't hold, the
listing says `no previews: this repository has no queue on this host`
and exits `0`, printing `[]` with `--json`, and a wait says there is
nothing to wait for and exits `1`. Neither changes anything there. A
submit, `sluice exec`, `sluice preview` or another change starts the
queue. The command sends
its folder, its arguments, `SLUICE_AGENT`, the terminal pane it runs in
and `TRACEPARENT` to the host process, starting it where none answers,
and prints what the host process answers, with its exit code, as a
[one-shot read](#one-shot-reads) does. The command runs no git for the
change, calls GitHub for nothing and writes nothing of its own. The
host process reads the worktree's head from its folder and writes the
submission, so the submission names the agent and the pane the command
ran in. For a branch with pull requests, it pushes the worktree's
branch and opens, updates and marks the pull request ready. A waiting
submit, and a wait on a pull request or on worktrees submitted as one
act, follow the host process, which reads GitHub for each step.

The host process puts the branch protection's hook back in place, for
its own `sluice`, in each repository a command names, and installs it
for a submit, a wait, a step and `sluice run`; no command does it in
its own process. The hook sends each update git makes to the host
process that installed it, whichever environment git runs in, and never
has it hand over. That host process judges the update, and the hook refuses
it where no answer comes within ten seconds. A hook that a second sluice on
the computer installed, with folders of its own, stays as it is: `sluice
protect` fails there and names the other's state folder. `sluice exec`, `sluice preview`, `sluice equip` and `sluice release` in
a worktree run in the command itself, as do `sluice forge check`,
`sluice pool check`, `sluice init` and `sluice credential`, which may
call GitHub.

A change waits for its repository's round in flight and the changes
asked before it. Until it answers, the host process says every ten
seconds where the change stands, which `sluice submit` prints on stderr
as it comes:

```console
waiting: sluice host makes the submit once the pass in flight and the changes asked before it on this repository end (10s since it was asked)
waiting: sluice host is making the submit (20s since it was asked)
```

So a client of another tool that bounds its wait for each message, never
for the whole answer, waits as long as the host process works. A client that
leaves stops nothing: the change is made, and the host process's log
says its answer did not reach its client.

Where no host process answers, the command says that sluice's host
process did not answer, exits `3`, and changes nothing. Where a submit
was asked and the connection ends before its answer, the submission may
have been made. The submit says its state is unknown, never refused. It
names `sluice status <branch>` as the read that says whether it was, and
exits `3`. Under `--json`, the error's `next` holds that command. A
host process of another release answers with an error that names its
version and the sluice to run.

## Who runs the rounds

A round is one pass of sluice's work for a branch: read the queue, start
tests if there is room, read finished tests, blame a failure, land what
passed. A decision stands only where nothing it read has changed since, so
two rounds never decide the same thing.

- **On one machine**, sluice's own host process runs them. The first
  command that needs the host's queues moved, a submit among them,
  starts it, and it ends once no repository it holds has work in play
  and nothing follows it: nothing needs to be installed or kept running. A machine may keep
  [`sluice daemon`](#sluice-daemon) running instead, the same host
  process, which never ends for being idle. It holds every repository on
  the host that has sluice, each in a task of its own, so a branch one
  repository cannot read holds up no round of another, and it holds the
  host's room, its allocation of cores and memory, in one place. It takes up a change of the host's
  settings file between its passes, and hands a change of `[telemetry]`
  to a fresh host process it starts itself, so nothing restarts it
  ([configuration](/reference/configuration/)). `sluice daemon`
  starts afresh in its own process instead, keeping its process ID, and
  keeps running. A waiting `sluice submit`,
  `wt submit` or `sluice wait` follows it and runs no round, and
  `sluice step` asks it for one round of a branch. A command that
  changes something and finds no host process answering starts it
  again, so a crash or a sleeping laptop loses nothing. A status, an
  overview, a forecast and every other [read](#one-shot-reads) start
  none.
  For a branch with pull requests, each round first reads its open pull
  requests on GitHub.
- **On many hosts**, one host at a time runs the queue of a branch on a remote. A
  round on another host of the same drive says `elsewhere` and leaves the
  branch alone. Where no host runs it and the branch's policy doesn't trust
  the host's signer, the step says `untrusted`, with the lines that the
  policy lacks. Once that host has read nothing new of the other for its
  [`[peers] lease`](/reference/configuration/#peers), with work to do, its
  next round takes the queue over, and a late push of the other host is refused.
  Each host measures the lease by its own clock, never by comparing
  clocks. A submission in a store that syncs goes on with its submitter's
  host switched off: any other host of the drive lands it.
  [Executors and systems](/guides/executors-and-systems/) sets
  one up.

The host process passes by a branch it cannot read, one whose policy,
revision or record it cannot read or whose round fails, and goes on with
every other branch's round. It says so once in its log, `host/log` in
[sluice's state](/reference/state/), with the words it was
refused with, and again only when those words change or when the branch
is refused again after a pass that read it. A wait on that branch says
it once on stderr, and goes on waiting:

```console
sluice: feature/cache: [checkout] declares a cache, which sluice no longer keeps: …
```
