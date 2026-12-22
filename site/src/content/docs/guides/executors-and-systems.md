---
title: Executors and systems
description: "sluice on many hosts: one queue on the git remote, hosts that sign the results they run, a box kept warm for the checks, and a test that must pass on Linux and macOS."
sidebar:
  order: 7
---

sluice on one host keeps each branch's queue in the repository's git
directory, and runs every check itself. That stays true until a policy
names signers. This guide moves a branch to many hosts: agents on any
machine submit to one queue, a box you keep running takes the checks,
and an agent can submit and switch its host off. No server takes part:
every host runs the same sluice, and the queue lives on the git remote.

## One host, as today

Nothing here changes a policy with no `[signers]` table. Each host keeps
its own queue, runs its own checks, and a branch's
[`trust`](/reference/configuration/#trust) lists executors, as
before.

## What moves to the remote

A branch with a `remote`, in a policy with signers, keeps its queue on
that remote under `refs/sluice/`
([state](/reference/state/#a-branch-whose-state-is-on-its-remote)).
Every host that submits to the branch reads and writes the same queue.
One host at a time keeps the branch, and another takes it over once the
queue has stood still for that host's
[`[peers] lease`](/reference/configuration/#peers) with work to
do. Runs are claimed: a host with room takes the earliest open run of a
system it runs, and a claim lapses once its host has shown no sign of
life for `[peers] alive`.

Because any host can write the queue, a result counts only when a
signer the branch trusts signed it. A record that only says it came
from a confined container counts for nothing.

## Signers

Give each host that runs checks an SSH key of its own, kept on that
host:

```sh
ssh-keygen -t ed25519 -f ~/.config/sluice/signing -N ""
```

Name it in that host's config, `~/.config/sluice/config.toml`, or where
the host's configuration is managed
([who writes it](/reference/configuration/#who-writes-it)):

```toml
[signing]
signer = "box"
key = "~/.config/sluice/signing"
```

List its public half in the policy, and trust it on the branches it
may decide:

```toml
[signers.box]
ssh = "exec@build-1 ssh-ed25519 AAAA..."
confined = true
systems = ["linux-x64"]

[signers.sessions]
ssh = ".config/sluice.sessions"   # one line per agent host's key
confined = false

[branches."feature/*"]
remote = "origin"
trust = ["sessions", "box"]

[branches.main]
remote = "origin"
trust = ["box"]
confined = true
```

`confined = true` on a signer is a claim you make for it: no agent can
reach the checkouts its runs use, or what they wrote. Say it only of a
host that runs no agents, where each run gets a fresh container.
sluice never works it out.
A branch with `confined = true` counts only results from signers you
said that of.

Agents' hosts sign as `sessions` here. Their results land work on the
feature branches, where reviewers trust them, and never on `main`, whose gate
trusts only the box. A host signs with its own key, and sluice on it
claims only runs of branches that trust its signer.

## A box kept warm

A standing executor is a host whose sluice is moving its queues: its own
process starts when any command of sluice's there finds work, or when
whatever wakes the host runs one. A box that runs no sluice command of
its own keeps [`sluice daemon`](/reference/commands/#sluice-daemon)
running instead, the same process, which never ends for being idle. On
nix-darwin and NixOS, sluice's module keeps it running where you set
`services.sluice.daemon.enable = true`
([who writes the host's config](/reference/configuration/#who-writes-it)). Its build cache stays warm between
runs, so it is the cheapest place for a check. Its config says what it
signs as, how many runs it holds, and which systems it runs:

```toml
[signing]
signer = "box"
key = "~/.config/sluice/signing"

[runs]
max = 4
systems = ["linux-x64"]
```

A box attached to a drive takes the checks of every repository that the
drive registers, with no command run in any of them. No setting lists
those repositories: the box keeps the daemon running, and its config says
where its clones are and how often to fetch them:

```toml
[clones]
root = "~/.local/share/boomdrive/repositories"
refresh = true
refresh_interval = "1m"
```

sluice finds each repository's clone under `root`, and makes none
itself. No command on the box fetches, so `refresh = true` is how it
learns what other machines submit to a branch whose state is on its
remote, within one `refresh_interval`, a minute at least
([`[clones]`](/reference/configuration/#clones)).

sluice's process on the box serves every branch with records in the
repositories it holds, those on the remote included. On a branch another
host keeps, it claims open runs it may take, runs them, signs what they
found and adds it to `refs/sluice/runs/box`. Where `[runs] systems` names
a system the box isn't, it claims no run there, and says so in its log.

Before it claims anything after coming back, a host releases the
checkouts it left behind. A run whose claim lapsed while it was away
has already gone to another host, and the late result is never
written.

## Choosing systems per check

A repository that ships for several systems names them, and a branch
says which each check must pass on:

```toml
[systems]
linux-x64   = { os = "linux", arch = "x86_64" }
macos-arm64 = { os = "macos", arch = "aarch64" }

[branches.main]
systems = ["linux-x64"]

[branches.main.systems_for]
"cli:build" = ["linux-x64", "macos-arm64"]
```

A pass on one system never stands for another. Each combination becomes
one run per system, each run holding only the checks that need it, and
a host takes only runs of its own system. A run that nothing able to
take it was there to take when the branch's `timeout` passes leaves its
combination not passed: no one is blamed, nothing counts against a
host, and the combination is formed again. Name a system only for the checks
that need it: [Parallel and
batch](/guides/parallel-and-batch/#systems-multiply-runs) counts
what each costs.

Each name in `[systems]` is one operating system and one architecture.
To keep a check off your hosts, such as a release build that should
run only on a pool, list where it may run in
[`[runs_on]`](/reference/configuration/#runs_on-where-a-check-may-run),
never under a second name for one system. A combination then opens one
run for each system and each list of where its checks may run, so the
host's checks and the pool's never share a run. The same table keeps a
check to some of your hosts, as [a pool of your own
hosts](/guides/pools/#a-pool-of-your-own-hosts).

## When no box has room

A run waits until a host of its system that the branch trusts has room,
and claims go earliest combination first. A pool takes a run no host
takes, a burst or a system no box runs, in a job of its own, and holds
none of any host's allocation of cores and memory. sluice has two. GitHub Actions starts one
workflow run for each run. A CodeBuild fleet of your own starts one
build on a warm instance for each run. A branch on the fleet trusts its
signer beside the signer the hosts that run the branch's queue sign as.
Hosts that only run the queue sign as a signer with `systems = []`, and
the fleet takes every run. A host where agents run their checks signs as
a signer that names its system, or `sluice exec` refuses its checks. The
fleet then takes only the runs no such host has room for:
[Running checks on a pool](/guides/pools/#test-side-by-side).

## Watching it

`sluice overview` lists the hosts serving a remote, by their last sign
of life: the signer, the system, the runs held, the cores and memory
those runs hold of the host's allocation, and a host whose sign of life
has stood still past `alive`: `host box  box-signer  linux-x64  1 held ·
8 of 12 cores and 12G of 48G held`. `sluice step <branch>` says `elsewhere` on a host that does not run the branch's
queue, and still takes its runs. `sluice status <branch>` reads the queue from the remote.
When the remote is out of reach, it shows the queue as last fetched and
says so.

## Moving a branch that has a queue

The landing that adds `[signers]` moves each branch with a remote. The
first host to take a branch pushes its own queue there as the start.
Another host whose queue wasn't first submits its queued work again, and
`sluice status <old id>` names the new one. Results recorded before the
move were nobody's signature, so each check runs once more under a
signer.
