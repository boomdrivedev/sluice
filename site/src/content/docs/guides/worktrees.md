---
title: Worktrees beside sluice
description: Where people and agents look at and work on a repository whose branches sluice lands on, and how each worktree keeps up with what landed.
sidebar:
  order: 3
---

sluice lands on a branch and moves it. It never touches the worktrees
around it, other than the checkouts it makes for combinations and the
worktrees it runs checks in. This page is how the rest keep up.

## One working copy per branch

sluice is set up in a repository whose git directory stands apart from
its working copies, one per branch, so every person and every agent works
and submits from a working copy of their own. The git directory stays
bare in the repository's folder, and `main` is a worktree like any other:

```
project/
├── .git            # a file: gitdir: ./project.git
├── project.git/    # the git directory, bare
├── main/           # a worktree on main
└── unit-x/         # a worktree per branch, named for it
```

From a fresh clone:

```sh
mkdir project && cd project
git clone --bare https://github.com/acme/project.git project.git
printf 'gitdir: ./project.git\n' > .git

# A bare clone maps no remote branches: give it the usual refspec, then fetch.
git config remote.origin.fetch '+refs/heads/*:refs/remotes/origin/*'
git fetch origin

# Worktrees record relative paths, so the whole folder can move (git 2.48+).
git config worktree.useRelativePaths true

git worktree add main main
git -C main branch --set-upstream-to=origin/main
```

The `.git` file lets a tool started in `project/` find the repository.
Once sluice lands on `main`, switch `main/` to a detached checkout, as the
next section says.

For a clone you already have, ask the Claude Code plugin to set sluice up
in it. In a plain clone, the repository's one working copy, it offers this
layout before anything else, and goes on in the plain clone only if you
tell it to. The commit that adds `.config/sluice.toml` then says you chose
to keep it. In a clone that already has other worktrees, it makes the same
offer and names the same costs. It then goes on with the repository as it
is, without waiting for an answer, and lays it out whenever you ask.
Laying it out keeps the git directory in the folder as `project.git`, and
moves the working copy into `project/main` on its branch, uncommitted
changes and all. A worktree outside the folder keeps
working.

Before anything moves, Claude names what it costs:

- every process with its working directory or a file open in the folder:
  a dev server, a shell, an editor, another agent. Nothing moves until
  each has let the folder go, and each starts again from `main/`. An
  editor that only watches the folder shows in no listing, so close the
  folder in every editor.
- what stays under the old path: Claude Code's prompt recall, and the
  folder's trust and permission answers, which Claude asks again once for
  `main/`.

What it carries: the folder's Claude Code sessions, to the path Claude
Code keeps for `main/`, and its project memory, to the git directory's,
overwriting nothing. The session doing the setup moves itself when you
type `/cd project/main`. A session started in a subfolder of the clone
keeps its own path, and `claude --resume <session-id>` finds it from
anywhere.

## Never check out a branch sluice lands on

A branch sluice lands on is one with a queue, or one your policy gives a
gate under `[branches]`. Don't check one out in any worktree: not
`main`, not a feature branch agents land on.

sluice moves the branch under such a worktree. Its index and files stay
as they were, so after a landing `git status` there shows every landed
change as undone and staged. A commit from it would undo the landing, and
the protection hook refuses one.

A branch that lives on a remote is the remote's. This host's branch of
that name is sluice's copy of it, and every round on this host that
reads a landing sets the copy to that landing, whichever host landed it.
So it moves under such a worktree on every host, not only the one that
landed. When a round can't set it, as while git holds its lock, the next
round tries again, and meanwhile `sluice status <branch>` says so above
the queue:

```console
$ sluice status feature/payments
feature/payments at c43609b · 2 in the queue · testing 1 at once (up to 4)
this host's feature/payments is at 10e4791, behind the landing c43609b: git holds the lock on refs/heads/feature/payments
```

The protection hook judges a write by the branch's own value on this
host, never by the remote's. A `git reset --hard` to where the branch
stands, and git's packing of its refs, pass. A write that moves it is
refused, and git's error starts with sluice's lines naming the command,
the revision the branch holds and the one the write would set. Bring
the worktree level with `git merge --abort` or `git reset --hard`.

A branch with no remote is this host's alone, so the hook refuses git's
deletion or rename of it too, and names the command that deletes it once
its work has landed: [`sluice branch delete`](/reference/commands/#sluice-branch).
This host's copy of a remote's branch can go once no submission needs it.

Only the one that ran the command is told the command. sluice's records
hold what its host process found itself: the branch, the two commits, the
kind of the policy's rule that refused, and whether git wrote, in a sandboxed run
or outside one. sluice logs git's writes once for each host and counts the
rest, so a script or a timer that sets this host's branch itself shows
once, with how many of its writes were refused. `sluice status <branch>`
and `sluice overview` show it until a day passes with none:

```console
$ sluice status main
main at c43609b · 0 in the queue · testing 0 at once (up to 4)
sluice refused writes to main in the last day, by programs that are not sluice:
  git, under a [branches] table that names the branch
    on build-1: 2024 times, first 2026-10-30T05:50:23Z, last 2026-11-02T16:01:20Z, from 10e4791 to 8079db3
sluice sets each host's main to each landing itself: stop what writes it
```

`sluice status`, `sluice overview` and `sluice protect` warn of such a
worktree, and nothing else changes: the landing goes through. To fix
one, switch it to a detached checkout once its changes are committed
elsewhere or gone:

```sh
git -C ~/code/repo/main switch --detach origin/main
```

## Looking at a branch

Use a detached worktree: a real directory with its own files, whose
checkout names a commit instead of a branch. A landing leaves it exactly
where it was, and you move it when you want to:

```sh
git -C ~/code/repo worktree add --detach ~/code/repo/main origin/main
git -C ~/code/repo fetch origin
git -C ~/code/repo/main switch --detach origin/main
```

One such worktree can show anything: `origin/main`, a feature branch, an agent's
branch. Git refuses to check out a branch that another worktree has
checked out, and every agent's worktree has its own, so a detached
checkout is also the only way to look at those. Building and installing
from it works as from any checkout:

```sh
cargo install --path crates/sluice --locked
```

## Working on a branch

Work on a branch of your own in a worktree of your own, and submit it.
Keep it current yourself, when it suits you: at the start of a task,
when a forecast says your work would conflict, or after a landing you
want to build on. `sluice submit main --check` forecasts it, and `sluice
exec` forecasts it before every run. The Claude Code board and the herdr
plugin forecast it each time the branch or the queue moves. A conflict
is then known while it is a few lines, not an hour of work on a base the
branch has left.

```sh
git fetch origin
git rebase origin/main        # or: git merge origin/main
```

Start a new worktree from the remote's branch, not the local one, which
lags on a host that didn't land:

```sh
wt switch --create my-change --base origin/main
```

A stale base never makes a landing wrong. sluice tests the combination
of the branch's current revision and the submissions ahead of yours,
whatever your branch was cut from. Keeping current only spares you
conflicts.

## Following the queue

A tool that keeps worktrees for agents reads the queue
from `sluice overview --json`, or follows `sluice overview --json
--watch`, which prints the document again whenever it changes:

- a new `landed` line in a branch's `recent` says the branch moved;
- a `conflict` or `blamed` line names the submission, and its
  `from.path` names the worktree it came from, or `from.head` the
  branch a pull request was opened from;
- a worktree in `sessions` with `holds_queued_branch` is one that
  has a branch sluice lands on checked out.

sluice sends no word of a landing to the agents themselves. Each one
learns of its own submission's outcome, and every other change is in the
overview for whatever keeps the agents to read.

## What ends with a release, and what stays

A checkout that sluice made for a combination is released once its tests
have ended. An agent's worktree is released by `sluice release`, which
`wt submit` runs. On macOS, each release first ends every process that a run
there left in a session of its own, however long ago it started: a server, a
watcher, a process manager. sluice asks each to end, waits up to ten seconds,
then kills it. Then the release command runs. On Linux whatever a run started
ends with the run itself.

| what | at the release |
|---|---|
| a process that a test, or a command under `sluice exec`, started | ends, and is said by its number and its program |
| a process that another combination, worktree or preview started | goes on |
| a container | goes on until [the release command](/reference/configuration/#tests-how-tests-run) removes it |
| sluice's own host process and its checks, whoever woke it | goes on; `sluice host --stop` stops it |
| what a person started in the worktree by hand | goes on, and `sluice release` names it |

sluice finds a run's processes by the `SLUICE_RUN_ID` they inherited, by the
process groups it wrote down while the run's command ran, and by what those
processes started. It never goes by a name, a port or a folder. A process that
clears its environment and leaves its group within a tenth of a second can
escape, once the process that started it has ended. Where one still has a
combination's checkout as its working folder, sluice's log names it before the
checkout goes.

**A program that a check is first to wake ends with the check's place**, for
everybody who uses it: a compiler's cache such as `sccache`, a build tool's
daemon, a file watcher, a terminal multiplexer's server, or the machine a
container engine runs in. No setting spares one. There are two ways to keep
others from losing it:

- Run the program without its daemon in checks, such as
  `gradle --no-daemon`.
- Have the computer start it before any check does, for example as a service
  that starts at login. A check then finds it running, and it stays.

The release names what it ended, by number and program:
`ending what was left running: 4101 java`.

**A release command finds those processes ended.** `kill` by a pid file,
`devenv processes down`, or a call that asks a server to stop gets no answer,
and must not fail for it: a failed release holds the checkout or the
worktree. End such a line with `|| true`, or drop it. Work that needs the
server up, such as saving its data, belongs in the server's own answer to
`SIGTERM`.

No landing waits for a server that a check left. A round waits one second for
it, then lands, and later rounds end it; until then no run of the branch
starts on that host.

A process that still runs after it was killed, or that sluice may not end,
holds the checkout or the worktree, and the release names it.
`--accept-failure` frees it all the same and names what still runs.

A worktree has one release at a time. Another `sluice release` of it while
one runs is refused at once and changes nothing: ask again once the first has
ended. Where its release command hangs, `sluice release --accept-failure`
ends that command and frees the worktree's ports without it.

What nobody started through sluice goes on. Where such a process still has
the worktree as its working folder, the release says so:

```console
$ sluice release --worktree ../unit-x
released /work/project/unit-x: its runs ended, the release command run, its ports free
still running in /work/project/unit-x, started by no run that sluice knows: 4101 node. They may be a person's, another agent's or your own helpers: end only what you started yourself, and leave the worktree in place while the others run
```

sluice can't tell whose they are. End only what you started, and keep the
worktree until the others have ended or their owner says so. `wt submit`
removes the worktree once its work has landed, whatever still runs there.

It leaves out the shell or the agent that asks. It doesn't see a process that
only has a file of the worktree open from another folder.
