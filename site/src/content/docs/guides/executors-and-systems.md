---
title: Executors and systems
description: "sluice on many hosts: one queue that they share, hosts that sign the results they run, a box kept warm for the checks, and a test that must pass on Linux and macOS."
sidebar:
  order: 7
---

sluice on one host keeps each branch's queue in a store on that host, and
runs every check itself. This guide moves a branch to many hosts: agents
on any machine submit to one queue, a box you keep running takes the
checks, and an agent can submit and switch its host off. Every host runs
the same sluice, and they share the queue through a drive that syncs.

## One host

Nothing here changes a policy with no `[signers]` table on one host. The
host keeps its own queue, runs its own checks, and a branch's
[`trust`](/reference/configuration/#trust) lists executors.

## What the hosts share

Attach each host to the same drive, and let the drive register the
repository. The queue of each of its branches is then in the drive's
store, which syncs
([state](/reference/state/#a-branch-on-a-remote)). Every host that
submits to the branch reads and writes the same queue. A host attached to
no drive, or to another, has a store of its own, and a submit there to a
branch that another store's host leads is refused and names that host.

One host at a time leads a branch on a remote, and another takes it over
once the lead has said nothing for
[`[peers] lease`](/reference/configuration/#peers) with work to do. Runs
are claimed: a host with room takes the earliest open run of a system it
runs, and a claim lapses once its host has not been connected to the
drive's store for `[peers] alive`. The remote holds the branch, the commits that the hosts
exchange under `refs/sluice/`, and a ref that names the lead.

A branch in a policy with signers counts a result only when a signer the
branch trusts signed it, whichever host ran it. A record that only says it
came from a confined container counts for nothing.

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
learns what others push to the remote, within one `refresh_interval`, a
minute at least
([`[clones]`](/reference/configuration/#clones)).

sluice's process on the box serves every branch of the repositories it
holds. On a branch another host leads, it claims open runs it may take,
runs them, and adds the results it signed to the store. Where `[runs] systems` names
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
none of any host's allocation of cores and memory. GitHub Actions
starts one workflow run for each:
[Running checks on a pool](/guides/pools/).

## Watching it

`sluice overview` lists the hosts serving a remote, by what each last
said over its connection to the drive's store: the signer, the system, the runs held, the cores and memory
those runs hold of the host's allocation, and a host that has not
been connected for longer than `alive`: `host box  box-signer  linux-x64  1 held ·
8 of 12 cores and 12G of 48G held`. `sluice step <branch>` says
`elsewhere` on a host that does not lead the branch, and still takes its
runs. Where nobody leads the branch and it doesn't trust the host's signer,
the step, `sluice submit` and `sluice status` name the signer and print the
lines to add. The branch's own commit says whom it trusts, so for the first
host a person pushes those lines straight to the remote. `sluice status <branch>` shows the same queue on every host of the
drive. Where the cloud is out of reach, it says what waits for it.
`sluice branch lead <branch>` says which host leads.

## When a result isn't counted

A signed result counts only in the repository it names, by the address of the
branch's remote. A check whose result isn't counted runs again.

- **The repository has no address.** Where the remote is a path, or the branch
  is on no remote, a result counts only on the computer whose own key signed it.
- **The repository has a new address.** A result signed under an earlier address
  of the same repository counts no more, and each check runs once more.
- **Git goes to another repository.** Where `insteadOf`, `pushInsteadOf` or
  `pushurl` in git's settings sends a fetch or a push to another repository than
  the remote's address, the computer signs nothing for the branch and counts
  nothing, and sluice says both addresses and the setting. SSH in place of HTTPS
  is no difference.
- **sluice has just started.** After each start, sluice first fetches the remote
  whole, once for all its branches, and then signs and counts results. Until
  that fetch succeeds it does neither. What you only look at reads the copy.
- **SSH can't say the host.** An alias such as `git@github-work:` is read through
  SSH's own settings, with `ssh -G`, and is no difference where it's the same
  host. A computer with no `ssh` needs none where git, or your GitHub App, goes
  to the same host over HTTPS. Only where nothing gives the host does the
  computer sign nothing and count nothing. Then write the host itself, and give the repository its key with
  `git config core.sshCommand "ssh -i <key> -o IdentitiesOnly=yes"`.
- **An SSH address is at an IP address or `localhost`.** Another computer can have
  another server there, so the computer signs nothing and counts nothing. Write
  the forge's name in the remote, as in `git@git.example.com:acme/shop`, or in
  SSH's settings where `HostName` is the IP address: `HostName git.example.com`.
- **SSH has a port of its own.** Another port than 22 is another server, and is
  part of the address: `https://git.example.com:7999/acme/shop`. So a forge with
  SSH on a port of its own is another repository there than at its HTTPS address:
  name the same one of the two on every computer.

`git remote get-url origin` and `git remote get-url --push --all origin` show
where git goes, and `ssh -G <host>` shows the host and port of an alias. With a
GitHub App, sluice goes to the repository's HTTPS address, whatever the remote's.

## Moving a branch that has a queue

Adding `[signers]` leaves the queue where it is. A result that nobody
signed counts no more, so each check runs once more under a signer.

A repository moves to another drive only while its queues are empty: land
or withdraw what is open, then have the new drive register it. Where two
hosts led one branch from stores that don't sync, `sluice branch lead
<branch> --from <host>` moves the lead to this host. It names each
submission that stays behind in the other host's store, to submit here
again.
