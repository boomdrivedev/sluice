---
title: Configuration
description: Every table and key of the policy file, the host's own config, and the environment.
sidebar:
  order: 1
---

A repository's policy is one file, `.config/sluice.toml`, checked in.
sluice reads it from the target branch, never from a submission, so a
submission cannot loosen the rules it is tested under.

```toml
[tests]
runner = "moon"
toolchain = ["devenv", "print-dev-env"]

[executor]
kind = "sandbox"
network = "localhost"

[landing]
subject = "chore(land): #{id} {from}"

[branches."feature/*"]
require = ["#suite"]
parallel = 4
batch = false
flaky = "fail"
timeout = "20m"
trust = ["open", "sandbox", "container"]

[branches.main]
require = ["#suite", "#live"]
parallel = 2
batch = true
hold = "5m"
trust = ["confined", "sandbox"]
```

## `[tests]`: how tests run

| key | values | meaning |
|---|---|---|
| `runner` | `"moon"` | Run moon tasks. sluice asks moon which tasks the combination affects and runs only those; a task whose inputs did not change replays its earlier result instead of running. |
| | `"command"` | Run one command; exit 0 passes. Every test runs every time. For a repository without moon. |
| `command` | a command | With `runner = "command"`, the command to run, e.g. `"tests/suite"`. Its one check is named by the command. A command of more than 128 characters, of several lines, or with a path of the computer or a secret in it is named by a shorter form of its words, which the status shows. |
| `release` | a command | The release command: what removes what the tests handed to another process to keep, a container above all. sluice has [ended the servers they left](/guides/worktrees/#what-ends-with-a-release-and-what-stays) by then, so it must not fail for one that is gone. It runs once a checkout is released, under the same executor, toolchain and environment as the tests, ports included. It runs for a worktree too when `sluice release` runs in it, whether or not sluice holds anything for it. In a worktree sluice holds nothing for, the default branch's command runs, with no ports. One that fails holds the checkout; see [`release_retries`](#release_retries). A list, the command first, or a string run by `sh -c`. |
| `toolchain` | a command | Prints the shell the tests run in, e.g. `["devenv", "print-dev-env"]`. It is the first step of [equipping](#equipping-a-checkout) the checkout: it runs there, outside the sandbox, and every later step and the tests run inside it with what it printed. sluice reads nothing from it. A toolchain that fails runs nothing: no result is recorded, the checkout is released, and the combination is tested again, blaming nobody. After three runs in a row whose tests could not run, the combination is not passed, and each test is named with the toolchain's exit and what it printed. |
| `not_run` | an exit or a list of them | Exits by which a test says it could not run here, e.g. `[77]`. A test that exits with one has no result. Unset, every exit but `0` is a fail. A test that needs a container engine, a database or a stack starts it, waits for it within the branch's [`timeout`](#timeout), and exits with one of these when it could not set up. |
| `cold` | a list of tests | Tests that run with none of the host's [caches](#caches), e.g. `["#bench"]` for timings a warm cache would skew. Each is named as `require` names it: a moon target or a `#tag`, or the command with `runner = "command"`. A run that holds one gets no cache directory, no cache socket and none of the caches' variables, and its other tests lose only speed. |

Nothing in `[tests]` chooses what runs on a branch. With
`runner = "command"`, its command runs on every gated branch; with
`runner = "moon"`, each branch's [`require`](#require) names the tasks
that must pass there.

### Equipping a checkout

Before every run, sluice equips the checkout, outside the executor, with
the environment the run starts from. The `toolchain` runs first. Under
moon, `proto install --config-mode upwards` follows where the checkout
holds a `.prototools`, installing the tool versions it lists, then
`moon --version`, which has to say 2.6 or later, then `moon setup`.
Last, `cargo fetch` runs before a run whose policy says
[`network = false` or `"localhost"`](#executor-what-the-tests-may-touch),
where the checkout's top holds a `Cargo.lock` beside its `Cargo.toml`.
It fetches every package the lock names into the cargo home the run's
environment names, which the host declares as a [cache](#caches). It
asks cargo offline first, and with the network only where the caches
lack a package. Every call is `--locked`, so cargo never writes the
lock. Under the `command` runner, the toolchain and the fetch are the
only steps. Equipping stops at the first step that fails,
a fetch among them, and the run never starts.

Every step here, the fetch of a tool that the computer doesn't have yet
among them, is kept from the computer's credentials as
[a test is](#what-no-test-may-reach). On macOS, `proto install` and each
moon command that sluice runs itself differ from a test in one thing: the
system service that checks a certificate answers them, since a plugin
registry's client asks it. It gives them no key, because every key store's
file stays shut to them. The toolchain, `cargo fetch` and the tests don't
reach that service.

moon and proto fetch their own plugins from ghcr.io, under the owner that
`MOON_BUILTIN_REGISTRY_NAMESPACE` and `PROTO_BUILTIN_REGISTRY_NAMESPACE`
name. sluice names the owner only for a tool that it runs itself: moon's
under `runner = "moon"`, and proto's where that checkout also holds a
`.prototools`. Every step and the run then get it as `titon`, the name
their maker publishes under now, on a host and in a pool's job. A value
the host sets wins, and one the `toolchain` prints wins over both. Under
the `command` runner sluice adds neither.

A plugin that `.moon/toolchains.yml` itself names at a registry is fetched
from there, in the run.

A combination that affects none of its branch's required tasks runs
nothing, so it stops after `moon --version`. sluice equips an agent's
worktree before `sluice exec` and a preview's checkout before its
command the same way, and
[`sluice equip`](/reference/commands/#sluice-equip) equips a
worktree sluice did not make.

### moon, as your CI runs it

With `runner = "moon"`, sluice runs moon in its CI mode, as `moon ci`
does, with three differences:

- **The targets.** sluice runs the tasks the branch's `require` names
  that the combination affects, with everything that depends on them, where
  `moon ci` runs every affected task.
- **The change.** sluice hands moon the files that differ between the
  branch's tested revision and the combination, so moon never has to
  guess a base and a head from a CI provider.
- **No sharding.** sluice splits work by system and host, never with
  `--job`.

Things moon's CI mode does that sluice keeps:

- **`runInCI: false`.** A task marked `runInCI: false` or `runInCI:
  skip` is not run, as in moon's own CI. A required task marked so never
  runs, so it reads missing and the branch can't pass while it is
  required. `sluice submit` refuses a submission to such a branch before
  queuing it, naming the task, the tag it's required through, and the
  line of `.config/sluice.toml` that requires it. Whether a task runs in
  CI is read from the submitting worktree, so the repair lands as any
  submission does: one that lets the task run in CI is taken.
  `sluice status` warns of such a task when a submission ahead changed
  `moon.yml` after this one was taken.
- **The cache, by the branch's rules.** moon's cache counts only as the
  branch's `trust` allows, and a replay is never counted as a run.

From moon's run report, sluice keeps each task's time and tries and the
run's time and estimated savings with the results. The pull request's
report shows them, and no result is read from them. sluice doesn't post
moon's own report: it describes one moon run, while sluice's describes
the combination that lands, every pull request in it, and each test on
each system. A repository can still run moon and its reporting in its
own CI workflow beside sluice.

A combination whose tests could not run is tested again and blames
nobody. After three runs in a row in which its tests could not run, its
newest submission is blamed, and each test is named with why. A run
whose tests could not start counts toward none of the three: its
checkout wasn't equipped, or its executor refused it. It blames nobody
however often it's tried, and `sluice status` names the host, the step
that failed and its words. A command
given to `sluice exec` after `--` is not held to `not_run`.

On a branch with signers, a test that passed counts only
where moon's manifest of it is in the store moon keeps it in. sluice
reads the manifest in the store moon's settings give the run and, where
that store lacks it, in the checkout's own `.moon/cache`, which only that
run writes. The same holds for the manifest of each task it depends on.
A test that passed in a run that kept no such manifest in either store
has no result and blames nobody. Its combination is tested again, and
the run counts as one whose tests could not run. Each such test is named
with the key of the manifest that's missing, its own or one it depends
on. sluice also says what the store shows of itself. Either the store
doesn't exist, or the user sluice runs as can't write it or a directory
of it. Otherwise sluice says whether moon kept others of the run's
manifests there. A test whose key
the combination's tree doesn't bear out fails under that key, and its
submission is blamed with why: its manifest names a file the tree
doesn't hold, for one. While a combination is tested again for any of
these reasons,
`sluice status` and `sluice wait` say which host's run had no outcome
and why. The branch's log names the host and the store once, as the
[state page](/reference/state/#the-log) shows.

On a host whose system Nix manages, NixOS or nix-darwin, sluice notes
the system `/run/current-system` links to as a run begins. A test that
did not pass in a run during which the host's system was switched has no
result and blames nobody, whatever the branch asks of the host. Its
combination is tested again in a new checkout, once the old one's
release has run, and the run counts as one whose tests could not run.
`sluice exec` lists such a test as could not run, naming the system
before and after. On any other host, nothing of its system is read.

## `[checkout]`: where a combination is tested

sluice tests each combination in a clean checkout of its own, apart from
every agent's worktree: `git worktree add --detach` at the combination,
`git worktree remove` when its result is read. What runs in it is
sluice's [equipping](#equipping-a-checkout), the toolchain and, under
moon, `proto install`, `moon --version` and `moon setup`, and then the
tests. No git or worktrunk hooks run there. Whatever a test needs before
it runs goes in the toolchain or in a task the test depends on.

There is one way to make a checkout, so no key names it. A `method`,
`"git-worktree"` among them, is refused with the reason.

A checkout holds its combination and nothing restored from another
checkout, and saves nothing when it is released. What its tests build is
shared through the host's [`[[caches]]`](#caches), which every run on
the host is given. A policy whose `[checkout]` still declares a
`[[checkout.cache]]` is refused when sluice reads it, saying what
replaced it: remove it from
`.config/sluice.toml`, and have the host declare the caches its builds
share as [`[[caches]]`](#caches). The caches an earlier sluice saved in
`.git/sluice/.caches/` are removed when the next checkout is made.

| key | values | meaning |
|---|---|---|
| `ports` | e.g. `["web", "db"]` | A port for each name, held for the checkout on this host and checked free, given to the tests as `SLUICE_PORT_WEB`, `SLUICE_PORT_DB`. An agent's worktree gets its ports on its first `sluice exec` and keeps them until `sluice release`. A preview gets a name for each as well, `SLUICE_NAME_WEB`. |
| `ports_from` | a port, default `20000` | Where a checkout's ports are taken from: the lowest run of as many ports as `ports` names from here in which no port is held by another checkout on the host and each is free. A checkout keeps the ports it was given; a change here counts for checkouts made after it. |

## `[executor]`: what the tests may touch

| key | values | meaning |
|---|---|---|
| `kind` | `"open"` | The tests run as a process group, kept from the [computer's credentials](#what-no-test-may-reach) and from nothing else. |
| | `"sandbox"` | The tests may write only their checkout, their scratch directory, the host's declared [cache directories](#caches) and where the task runner keeps what it shares for the run. They may reach the host's declared cache sockets whatever `network` says, and [no other server's socket](#a-servers-socket) (macOS: Seatbelt; Linux: not built yet). |
| | `"container"` | The tests run in a container from the image the policy names. Planned, for a box that runs no agents ([executors and systems](/guides/executors-and-systems/)); not built. |
| `network` | `false`, `"localhost"`, `true` | No network; only 127.0.0.1 and ::1, for tests that start a server and talk to it; or any address. A [server's socket](#a-servers-socket) is no address: `true` opens none. `"localhost"` refuses a name lookup too, so a test that needs `localhost` by name reaches it and one that looks up any other name is refused. |
| `memory` | e.g. `"8G"` | Refused where the executor cannot hold it, never run without it. |
| `docker` | `true` | The tests may reach the host's container engine. A container may mount any path, so such a run is never counted as confined. The engine is looked for where the tests would reach it: at `DOCKER_HOST`, a unix socket or a TCP address, and at the usual sockets. A TCP address is asked plainly, or over TLS as `DOCKER_TLS_VERIFY` and `DOCKER_CERT_PATH` say, as the engine's own client does, and the sandbox lets the tests reach it whatever `network` says. An `ssh://` address and Docker contexts are not read. A host where no container engine answers runs none of the branch's tests. It leaves them for a host that can run them, and `sluice status` says what they wait for. A test that did not pass, after which the engine no longer answers, has no result, and the combination is tested again. A container sees a folder under [`SLUICE_TMP`](#environment) only where the engine's machine shares `/tmp` (`/private/tmp` on macOS) with the host. An engine whose machine shares only the user's home mounts an empty folder in its place. |

Every result records which executor ran it, what it held, and the
executor's grant: what it let the run reach. The sandbox's grant is the
profile it held the run to, with each path named for what it is: the
checkout, its scratch directory, a cache. Checkouts and hosts given the
same profile share one grant. The open executor's is the same for every
run. Results under two grants are never weighed together: a test
that failed under one and passed under another isn't flaky, and a pass
under one proves no replay under another.

A test that fails in a run the sandbox refused something is a fail: it's
recorded under its key and blamed, as any fail is. sluice reads what the
sandbox refused from the sandbox's own report, kept as the run goes,
never from what the test printed or how it failed, and says it beside
the fail: `sluice's sandbox refused the run <what> (by <program>)`. When
sluice can't read what the sandbox refused a run, it says so:
`sluice could not read what its sandbox refused the run: <why>`. The cure
for a refusal that makes a test fail is the policy, the host's
[`[[caches]]`](#caches) or the test.

Under the sandbox with `network = "denied"` or `"localhost"`, the run's
command gets `PROTO_OFFLINE=1`, so moon and the tools proto runs don't look up names
to find out whether they're offline. The fetch of the checkout's locked
crates runs before the run, outside the executor, and isn't told it:
it may reach the network where the caches lack a package. Under the moon runner the sandbox
also lets the run write moon's task archives, the checkout's
`.moon/cache/outputs`, wherever a link there points.

#### What no test may reach

A test is kept from the credentials of the computer it runs on, under any
executor: it reads not an SSH or GPG key, not a cloud's, a registry's or a
forge's sign-in, not a browser's cookies, and nothing in the system's
key store. It reaches no agent that holds keys, `ssh-agent` or
`gpg-agent`, and gets no variable that names one. Nor does it reach
[sluice's own host process](#a-servers-socket). No policy opens one.
The same holds for all else that sluice runs of a repository's own code:
what [equips the checkout](#equipping-a-checkout), a command given to
`sluice exec`, a server kept up in a worktree among them, a
[preview's command](#preview-a-running-copy-of-a-landed-revision) and the
release command. sluice's one list of these folders and files, with the
reason for each, is
[`credentials.rs`](https://github.com/agentplot/sluice/blob/main/crates/sluice/src/credentials.rs).

Toolchains, caches, the checkout and the network are as the policy and
the host say. A dependency that only a signed-in person can fetch isn't
fetched. On macOS, a test can't have a system service or another app
start a program for it either, as `open`, `launchctl` and `osascript` do,
and a tool that starts a sandbox of its own can't: macOS allows none
inside another. Nor can it move, remove or copy whole a folder that holds
one of these, such as `~/.config`.

A test runs without administrator rights, under any executor, since root
reads every one of these. That holds where the computer's user needs
no password for `sudo`, too. On macOS no program that runs as another user
or group starts, except `ps` under the open executor, and no test asks the
system for administrator rights, as `osascript` does. On Linux such a
program starts with the test's own rights, and the test reaches neither the
system bus nor systemd's own sockets. This breaks some tests and setups that
mean no harm:

- an installer that calls `sudo`, such as `playwright install --with-deps`
  or a system package manager;
- on macOS, `top`, `crontab`, `at`, `quota`, `traceroute`, `newgrp` and
  `login`;
- on Linux, `mount`, `fusermount`, `crontab`, `systemctl` and whatever else
  asks the system bus, and a container engine that a test starts itself
  without root, which needs `newuidmap`.

Install what needs root in the host's own setup, before the tests. A test
that needs root itself needs a machine made for the one run, such as a
[pool's](/guides/pools/).

A test ends the processes that it started and signals none outside its own
run, under any executor. A look at whether such a process is there,
`kill -0`, is refused as well, and on macOS so is attaching a debugger to
it or setting its priority. On Linux a run's control groups are there to read
alone, so a tool that sets limits through them can't.

The [release command](#tests-how-tests-run) is a run of its own, and so is
each `sluice exec` in a worktree. On Linux, whatever a run started ends with
it. On macOS, a server that a run left in a session of its own stays up until
sluice [ends it at the release](/guides/worktrees/#what-ends-with-a-release-and-what-stays),
before the release command runs. Until then, a later run can't stop it by its
process ID, as these do:

- `kill "$(cat server.pid)"` in a script;
- `pg_ctl stop` and `nginx -s stop`;
- `devenv processes down`, after `devenv up -d`.

To stop a server sooner, stop it in the run that started it, or ask it, or the
process manager that keeps it, over its own socket or port. A release command
finds no server to stop or to ask, and must not fail for it: end the line with
`|| true`, or drop it. What a container engine keeps is the release command's
to remove, with `docker compose down`.

A test that needs an `ssh-agent` starts one of its own at a
socket in its scratch directory: `ssh-agent -a "$SLUICE_TMP/agent.sock"`.

sluice's own fetches, pushes and signatures are no test, and keep the
keys they need.

The computer's own settings add folders and files of its own, and give one
repository's tests a credential that was made for them:
[`[credentials]`](#credentials). Nothing is ever taken off the list.

sluice, the command that asks for a test and the account they run as can each
have a home of its own. Each place under `~/`, of the list and of `deny`, is
closed in all of them. sluice takes the account's home from the system's own
record of users, such as `/etc/passwd`, never from a variable. A folder that
the command moved by `DOCKER_CONFIG` or an `XDG_` variable is closed where
it is, as is one that sluice's own variables moved. Where the system's record
gives the account no home, tests still run, and `sluice status` warns that
only the other homes are covered. The release's Linux builds read `/etc/passwd` and ask
`nscd`, so an account that only a directory service knows can have no home
there.

So a test that uses ssh, which looks in the account's home whatever `HOME`
says, finds no key, no settings and no `known_hosts` there.

On macOS, a test that reaches for one gets the system's refusal, and
sluice says so beside its fail, by the credential's name and never its
path or content: `the run reached for a credential of this computer, which
no check is given: the keys of ssh (by git)`. It then names
[`[[credentials.give]]`](#credentials), the way to give a test its own.
A refused `sudo` reads `the run asked for another user's rights (by bash): a
check runs without administrator rights`.
On Linux, sluice uses
bubblewrap (`bwrap`), which it finds on its `PATH`: the test finds each
place empty and sees only its own processes, and no report names what it
looked for.

##### Jobs of launchd

On macOS, a test in the sandbox sets none of your launchd jobs going and
reads none, whichever program it asks with. `launchctl` doesn't start there,
launchd itself refuses to tell of a job, and a test finds no service that a
job of yours offers. The refusal comes at once. So a test that needs
`launchctl`, even to read a setting, doesn't pass in the sandbox. The open
executor holds none of this: there a test can't load or change a job, and can
still start one or read it.

A test in the sandbox finds these services, and no other:

| service | why |
|---|---|
| a name that begins with `com.apple.` | compilers, linkers, signing, name lookup, simulators and every program's own start ask macOS's services |
| one inside an app's or a framework's own bundle | it belongs to the program that asks, and is no job of yours |
| `….MachPortRendezvousServer.<pid>` and `org.chromium.crashpad.child_port_handshake.<pid>.…` | a Chromium browser's own processes find each other by them |

Of macOS's own, the two that pass on notifications and the one that registers
an app's jobs are shut, since a job can start by them. A program that posts a
notification goes on, and nobody gets it: sluice doesn't list that among what
the sandbox refused.

macOS has no rule by which sluice could shut all of launchd to a test. What
is left:

- one of macOS's own services starts as a test asks for it, as it does for
  any program, and so does a job of yours that takes a name like those above;
- a job that waits on a port of localhost starts when a test connects to it,
  unless `network` is `false`;
- a job that watches a path starts when a test writes there, where the
  sandbox lets it write, and one that waits at a socket starts where the
  host's settings or `docker = true` give the test that socket;
- what [equips the checkout](#equipping-a-checkout) runs outside the sandbox,
  and is held as an open run is.

##### A server's socket

A server that listens on a unix socket often does what anyone who
connects asks, as the person who runs it. What a test reaches of these:

| socket | the open executor | the sandbox, `network` unset or `true` | the sandbox, `"localhost"` or `false` |
|---|---|---|---|
| sluice's host process | no | no | no |
| one in the host's [`[credentials] deny`](#credentials) | no | no | no |
| an agent's that holds keys | no | no | no |
| one the test makes in a folder it may write | yes | yes | with `"localhost"` |
| a [`[[caches]]`](#caches) `socket` of the host's | yes | yes | yes |
| the one sluice's [branch protection](/guides/walkthrough/#4-branch-protection) asks on | the host's common one | the run's own | the run's own |
| the container engine's | yes | with `docker = true` | with `docker = true` |
| the name resolver's, the system log's and the Nix daemon's | yes | yes | no |
| any other | yes | no | no |

So a command that asks sluice's host process, such as `sluice submit`,
`sluice exec` or `sluice refresh`, fails at once in a run, saying to run it
outside. `sluice release` there finds nothing to release. git still works:
sluice's [branch protection](/guides/walkthrough/#4-branch-protection)
judges each write on a socket of its own, which takes a git transaction and
nothing else. So a test's git writes are judged as yours are: a commit on a
branch of its own passes, and a write to a protected branch is refused.

In the sandbox each run has such a socket to itself, whatever `network`
says. It is there while the run and its release command run, and it judges
writes of the run's own repository and of each one that sluice has a queue
for on this computer, even one cloned inside the checkout: a write to a
protected branch there is refused and counted. One that sluice can't judge,
since the branch's policy or the computer's settings don't read, is refused
too, saying why; outside the sandbox it passes with one warning. A write in
any other repository that the sandbox lets the run write passes, such as one
that a test makes in the checkout or under `SLUICE_TMP`, or one in a build
tool's cache, even where a `core.hooksPath` in your git configuration has sluice's hook run
there. A repository outside the folders that the run may write is kept by the
sandbox itself: git can't lock its branches.

On macOS, sluice says beside a test's fail which socket it was refused, and
the way to it: `sluice's sandbox refused the run network-outbound
/private/tmp/db/s (by psql); what lets a check reach it is the line socket
= "/private/tmp/db/s", in a [[caches]] of the computer's settings whose dir
a check may write; a container engine's is given by docker = true in
[executor] once the branch holds that line: a submission that adds it is
tested without it`. For one that `[credentials] deny` keeps, it names the
place in `deny`.

A database is the usual case. In the host's settings:

```toml
[[caches]]
dir = "~/.cache/checks-db"        # a folder the tests may write
socket = "/private/tmp/db/s"      # the database's socket
```

Every repository's tests on the host then reach that database, so give them
one that holds nothing of yours, or have each run start its own under
`SLUICE_TMP`, which needs no line.

An earlier sluice let a sandboxed test with `network` unset or `true` reach
the container engine without `docker = true`, and every other server too.
Before you update a host whose sandboxed tests use either:

- Land `docker = true` in [`[executor]`](#executor-what-the-tests-may-touch).
  A submission is tested under the policy that its branch holds already, so
  after the update the one that adds the setting runs without the engine, and
  its container tests fail. The earlier sluice takes the setting too. Such a
  run is never counted as confined: where a branch's [`trust`](#trust) is
  `["confined"]` alone, add `"sandbox"` in the same submission.
- Name each other server's socket as a [`[[caches]]`](#caches) `socket` in
  the host's settings, a database's for example, as above.

If the host is updated already, name the engine's own socket, such as
`/var/run/docker.sock`, as a `[[caches]]` `socket` until the setting has
landed. That opens it to the sandboxed tests of every repository on the
host, so take it out after.

##### Where a computer can't keep them

A computer that can't keep its credentials from a run starts none, nor
anything else of a repository's own code: no setup, no preview and no
release command. A Linux host needs `bwrap`, which the system's package
`bubblewrap` installs, and which sluice's NixOS module installs with
sluice. Without it, `sluice exec` refuses with the reason, and
`sluice status` and `sluice wait` show it on each submission that waits
for a host that can. No test is recorded as failed and nobody is blamed. sluice looks
again before each run, so once `bwrap` is there the runs start. A pool's
machine made for one run needs none.

This does not cover:

- **A container engine.** A container may mount any path of the host, a
  credential's too. A run reaches the host's engine with
  [`docker = true`](#executor-what-the-tests-may-touch), and also without
  it under the open executor.
- **What a preview hands off.** `[preview] command` is kept from the
  credentials, but what it hands to a container engine or a process
  manager runs outside sluice. On Linux, a process that the command itself
  leaves running ends with it.
- **A server of yours that runs commands for whoever asks**, such as a
  terminal multiplexer's or a compile server's. The sandbox reaches none
  that the host's settings don't give; an open run reaches each. Name the
  folder of its socket in the host's [`[credentials] deny`](#credentials),
  where no test needs it.
- **On Linux, a socket that is bound again during an open run**, where sluice
  covers it by its own path. One is a socket that `deny` names itself: name its
  folder instead. The other is the socket of sluice's host process, where one
  host process ends and another starts while the run goes on. One that takes up
  a new release in place keeps its socket.
- **What an open run writes.** It can write whatever its user can, the
  files your own programs start from included.
- **A credential in a folder that a tool's own variable moved**, such as
  `CARGO_HOME`. Name the folder in `[credentials] deny`.
- **A token inside an ordinary settings file.** A test can read `nix.conf`,
  `~/.gitconfig`, `NuGet.Config` and `~/.claude.json`, since their tools
  need them. Keep no token in them.
- **On macOS, the environment of your user's other processes.** A test can
  read it, in the sandbox too: macOS gives it to any process of the same
  user that asks, and no sandbox profile closes that. Under the open
  executor `ps` shows it as well, which macOS starts only outside a
  sandbox; a sandboxed test has no `ps`. So keep no secret, such as an
  exported token, in the environment of any process of the user whose tests
  run on that computer. Only a user of its own for the tests closes this.
- **On Linux, a file made or replaced during a run.** sluice covers what is
  there as the run starts, so the run can read a sign-in made after that.

**A computer that keeps a release key** runs every repository's tests in
the sandbox, with no container engine and no network beyond itself. The
open executor can't be made as tight: an open run can write what its user
can, and reach the container engine and other servers' sockets. sluice
builds the sandbox on macOS alone, so keep such a key on a Mac. In the
policy of each repository whose tests run there:

```toml
[executor]
kind = "sandbox"
network = "localhost"   # or false; and no docker = true
```

The sandbox doesn't hide [the environment of that user's other
processes](#what-no-test-may-reach), so never pass the key's secret in a
variable there.

Some executors cannot hold every limit: the open executor cannot keep a
run off the network, and the sandbox on macOS holds no `memory` limit.
The open executor holds `memory` only on Linux, in a `sluice daemon` that
the NixOS module's unit runs: each run gets a cgroup of its own there,
whose `memory.max` is the stated memory, with no swap beyond it. A run
that the kernel's memory killer ends there, at that limit or because the
host ran out of memory, ends alone: the daemon and the other runs go on,
and each check it did not pass has no outcome, naming the kill, and runs
again. Elsewhere the open executor holds no `memory` limit. A pool's runner that GitHub makes for one run
holds `sandbox` and `network` itself, so its run goes ahead under the
open executor
([pools](/guides/pools/#what-a-workflow-run-does)). A host whose
executor cannot hold the policy's limits runs none of the branch's tests
and makes no checkout for them. It leaves them for a host that can. `sluice status` and `sluice wait`
say a combination is waiting for a host that can run its tests as its
policy asks, naming each host that turned it down and why. A wait ends,
exit `6`, where [no host can ever take it](/reference/commands/#no-host-can-run-its-tests). Where no host
takes it within the branch's [`timeout`](#timeout), the combination is
not passed, and each test says why.

## `[preview]`: a running copy of a landed revision

What brings a [preview](/guides/previews/) up. Read from the
revision being previewed, since it describes that revision's stack;
what its command may use and reach, `[executor]` and the time limit,
comes from the branch's current revision. The command is kept from the
[computer's credentials](#what-no-test-may-reach), and what it hands off
is not. With no `[preview]` table,
`sluice preview` refuses the revision.

| key | values | meaning |
|---|---|---|
| `command` | a command | Brings the stack up in the preview's checkout, hands what must stay running to the tools that keep it (a container engine, a process manager), and exits; exit 0 is `up`. A list, the command first, or a string run by `sh -c`. It runs once, under the executor, in a checkout equipped as a combination's is, and ends with its process group. |
| `addresses` | e.g. `{ web = "https://{name.web}.localhost" }` | What a person opens, by label. `{name.<port>}` is the preview's name for a port of `[checkout] ports`, `{port.<port>}` its number. A port not listed is refused. sluice fills them in and never contacts them. |
| `timeout` | e.g. `"10m"` | How long the command may run; the branch's `timeout` when unset. |

```toml
[checkout]
ports = ["web", "api"]

[preview]
command = "moon run app:preview"
addresses = { web = "https://{name.web}.localhost", api = "https://{name.api}.localhost/docs" }
```

`[tests] release` is a preview's release command too: it runs when the
preview is released and removes what the command handed off, routes
included. Each name is one DNS label of at most 63 characters,
`<port>-<revision>--<branch>--<repository>`, cut with a hash when it is
longer, unique among the repository's previews.

## `[landing]`

| key | meaning |
|---|---|
| `subject` | The first line of a landing commit: `{id}` the submission, `{from}` what lands, `{agent}`, `{to}` the branch landed on. `{from}` is the submit's `--subject`, or the title of the pull request it was taken from. With neither, it is the agent's branch, which the commit's `Sluice-From` trailer names either way. The default is the conventional `chore(land): #{id} {from}`. Under it, a subject that is itself a Conventional Commit, such as `feat: a place keeps its launch`, is the first line whole, and any other follows `chore(land): #<number>`. A form of the policy's own holds for every subject. The commit's `Sluice-Submission` trailer holds the submission's number in each case. |

## `[systems]`: what a test runs on

The systems a branch can require a test to pass on, each a name for an
operating system and a processor architecture as the toolchain names
them (`linux` or `macos`; `x86_64` or `aarch64`). A result records the
system it ran on, and a pass on one system never stands for another.

```toml
[systems]
linux-x64   = { os = "linux", arch = "x86_64" }
linux-arm64 = { os = "linux", arch = "aarch64" }
macos-arm64 = { os = "macos", arch = "aarch64" }
```

Every other key that names a system, a branch's `systems` and
`systems_for` and a signer's `systems`, uses these
names, and sluice refuses a name the table lacks.

Each name is one operating system and one architecture. To keep a check
off the hosts, say where it may run in [`[runs_on]`](#runs_on-where-a-check-may-run),
never with a second name for one system.

## `[signers."<name>"]`: who may sign results

On a branch with a `remote`, in a policy with signers, a result counts
only when a signer the branch trusts signed it, whichever host ran it.
Hosts that share a queue need this, and so do a pool and pull requests
([Executors and systems](/guides/executors-and-systems/)). Any other
branch counts the results recorded in its own store, unsigned.

```toml
[signers.box]
ssh = "exec@build-1 ssh-ed25519 AAAA..."
confined = true
systems = ["linux-x64"]

[signers.sessions]
ssh = ".config/sluice.sessions"
```

| key | meaning |
|---|---|
| `ssh` | An SSH public key in `allowed_signers` form, or the path in the repository of a file of them, one per host. A host signs with the private half its own [`[signing]`](#signing) names. |
| `github` | A workflow's own identity on GitHub Actions: `{ workflow = ".github/workflows/sluice.yml", ref = "refs/heads/main" }`, the workflow and the branch it runs from, in the repository the branch's remote is. A result counts only when that workflow on that branch signed it, checked against the roots sluice carries ([Running checks on a pool](/guides/pools/#github-actions)). |
| `kms` | The ARN of a key that stays in AWS, which signs for a [CodeBuild pool](#codebuild-a-pool-in-your-aws-account), with its [`public`](#kms-a-key-that-stays-in-aws) half beside it. |
| `public` | The public half of a `kms` key, in base64. No other signer has one. |
| `confined` | Whether results it signs may count as confined: no agent could reach the checkout or what the test wrote. Say it only of a host that runs no agents; sluice never works it out. The default is `false`. |
| `systems` | The systems its results may say they ran on. The default is every system. An empty list, `systems = []`, claims no run and counts for no result, whatever the run's system. It is for hosts that only run a branch's queue. A branch trusts such a signer so that its hosts may run the queue and none of its checks, as where a pool takes every run. A host where agents run their checks signs as a signer that names its system, or `sluice exec` refuses its checks ([Running checks on a pool](/guides/pools/#when-a-pool-takes-a-run)). |

A signer has exactly one `ssh`, one `github` or one `kms`.

### `ssh`: one key, or a file of them

`ssh` takes one of two forms:

- **A line**, for a signer with one host: `ssh = "build-1 ssh-ed25519
  AAAA..."`.
- **A path** in the repository, for a signer with many hosts:
  `ssh = ".config/sluice.sessions"`. sluice reads the file from the
  branch's current revision, as it reads the policy, so adding a host
  is a landing that adds its line, and a submission can't trust its own
  key. A path the revision doesn't hold stops the branch with an error
  naming it.

Either way, each line is in `ssh-keygen`'s allowed-signers form:

```text
# .config/sluice.sessions: one line per session host
laptop ssh-ed25519 AAAAC3NzaC1lZDI1NTE5AAAA... a developer's laptop
mini   ssh-ed25519 AAAAC3NzaC1lZDI1NTE5AAAA...
```

The first word is a label: sluice shows it and never checks it. Then
the key type and key, and an optional comment. Blank lines and `#`
lines are skipped. Options between the label and the key, such as
`namespaces=` or `valid-after=`, are skipped too, and restrict nothing:
remove a key's line to stop trusting it. Any key on the list signs as
the signer. A host prints its own line with
`echo "$(hostname -s) $(cat ~/.config/sluice/signing.pub)"`.

### `kms`: a key that stays in AWS

| key | meaning |
|---|---|
| `kms` | The ARN of the pool's key for checks. An alias is refused, since it can be pointed at another key. |
| `public` | The key's public half, in base64. sluice checks each signature against it, and asks AWS nothing. |

The outputs of the pool's template give the ARN, and the command that prints
the public half.

## `[pools."<name>"]`: machines for a run no host takes

A pool on GitHub or in AWS starts a machine for a run no host could
take now, none of its system having room or being there at all. A
[pool of hosts](#hosts-a-pool-of-your-own-hosts) starts nothing: it names
some of your own hosts, so a check can be kept to them. Either way, a
pool's results are signed as its signer, which a branch's `trust` names
like any other.

```toml
[signers.github]
github = { workflow = ".github/workflows/sluice.yml", ref = "refs/heads/main" }

[pools.github]
github = { workflow = ".github/workflows/sluice.yml" }
signer = "github"
runners = { linux-x64 = "ubuntu-24.04", macos-arm64 = "macos-15" }
setup = ["proto"]
```

| key | meaning |
|---|---|
| `github` | A pool on GitHub Actions: the workflow sluice starts for each run, which `sluice init actions` writes. Its signer is a `github` signer. While sluice's release is stuck, `action` names the commit of sluice's action that installs its fix build, by its full hash, and `sluice init actions` writes both workflows at it. |
| `codebuild` | A pool on [AWS CodeBuild](#codebuild-a-pool-in-your-aws-account), by its region and its name there. Its signer is a `kms` signer. |
| `hosts` | A [pool of hosts](#hosts-a-pool-of-your-own-hosts), always written `hosts = {}`. Its signer is an `ssh` signer. |
| `signer` | The signer its results are signed as, one `[signers]` names, of the pool's kind. |
| `runners` | For a pool that starts machines, and for each system it takes runs of, by `[systems]`'s names, the runner it asks for. A run of a system it names no runner for waits for a host. |
| `setup` | For a pool that starts machines, the [setup](#setup-the-tools-on-a-pools-machine) of its machines: `proto`, `nix` or `devenv`, or a list of them. With none, its checks run in the job's own environment. |

[Running checks on a pool](/guides/pools/) sets one up.

### `hosts`: a pool of your own hosts

A pool of hosts names the hosts that sign as its signer. Keep a check to
it in [`[runs_on]`](#runs_on-where-a-check-may-run), and only those hosts
run the check. This one is a Mac set aside for tests:

```toml
[signers.studio]
ssh = "studio ssh-ed25519 AAAAC3NzaC1lZDI1NTE5AAAA..."
systems = ["macos-arm64"]

[pools.studio]
hosts = {}
signer = "studio"

[runs_on]
"control-plane:test-*" = ["studio"]

[branches.main]
trust = ["sessions", "studio"]
```

Each machine of the pool runs `sluice host`, signs with a key the signer
lists, and takes runs itself, as any host does. sluice starts no job for
the pool. The pool names no `runners`, since a machine runs the systems
its signer may claim, and no `setup`, since its tools are its own. sluice
refuses each of them, and any key in `hosts`.

Give a pool a signer of its own. Every host that signs as the pool's
signer is one of its machines, so a pool that signs as `sessions`, the
signer of the hosts agents work on, holds those hosts too. A branch counts the
pool's results only where its `trust` names the signer.

### `codebuild`: a pool in your AWS account

A pool on AWS CodeBuild runs your checks in your own AWS account. sluice
starts one build for each run that no host has room for, and a second one
that signs the result.

```toml
[signers.aws]
kms = "arn:aws:kms:us-west-2:111122223333:key/1234abcd-12ab-34cd-56ef-1234567890ab"
public = "MFkwEwYHKoZIzj0CAQYIKoZIzj0DAQcDQgAE..."

[pools.aws]
codebuild = { region = "us-west-2", pool = "acme-pool" }
signer = "aws"
runners = { linux-x64 = "linux-x64", linux-arm64 = "linux-arm64" }
setup = ["proto"]

[branches.main]
trust = ["sessions", "aws"]
```

| key | meaning |
|---|---|
| `codebuild.region` | The AWS region that the pool stands in. |
| `codebuild.pool` | The name that you gave the pool when you set it up in AWS: up to 30 lower-case letters, digits and dashes, a letter first. |
| `signer` | A signer with a `kms` key. No other type of signer can sign for this pool. |
| `runners` | For each system, the last part of a run machine's name. `linux-x64 = "linux-x64"` runs on `acme-pool-run-linux-x64`. For checks that need an image of your own, name its machine, such as `linux-x64 = "linux-x64-java"`. |
| `setup` | The [setups](#setup-the-tools-on-a-pools-machine) of its machines, in the order they are installed. With none, the checks use the tools of the machine's image. |


### `setup`: the tools on a pool's machine

A pool's machine starts fresh, with none of the tools a host has. `setup`
names how its tools get there. sluice's action installs each setup the
pool names before the checks, from the release and SHA-256 sluice holds
for it, and the run enters it in place of
[`[tests] toolchain`](#tests-how-tests-run). A host's run keeps
`toolchain` as the policy writes it.

| setup | the action installs | the run enters it by |
|---|---|---|
| `proto` | proto 0.64.2 | no command: the run keeps the job's `PATH` and `PROTO_HOME`, and [equipping](#equipping-a-checkout) runs `proto install`, which installs the versions `.prototools` lists |
| `nix` | Nix 2.36.0 | no command |
| `devenv` | Nix 2.36.0, then devenv 2.4.0 as nixpkgs builds it | `devenv print-dev-env` |

sluice holds one release of each setup, with its archive and SHA-256 for
Linux on x86_64, Linux on arm64 and macOS on arm64. A repository's
`.prototools` may name proto's version, `proto = "0.64.2"`. sluice
refuses a version it holds no release of, a range among them, and the
action installs nothing. `sluice job setup` says which version
`.prototools` names and which one sluice holds.

`setup` is one name, `setup = "proto"`, or a list of names in the order
the action installs them, `setup = ["nix", "proto"]`, each named once.
The run enters each setup inside the ones before it: the command of
each runs with what the commands before it printed in effect. A pool
that names no setup, or `setup = []`, runs its checks in the job's own
environment, with no toolchain step.

A run takes its pool's `setup` from the tree it tests, a combination or
a pull request's head, and the version `.prototools` names from the same
tree. Every other key of the pool, and the checks, come from the branch's
current revision. So one submission can bring a setup together with the
work that needs it, and no submission changes the checks that judge it.

Where a tree names a setup sluice does not know, or no pool of that name,
sluice starts no job for its combination, which fails the
settings check: the submission that made it so is blamed, and the refusal
names the setup, why and the version of the sluice that judged it. A
submit refuses such a setup in the worktree. Correct the setup, or run a
newer sluice that knows it. Where the branch's own revision names the
setup already, nobody is blamed, work that doesn't mend it waits, and
[`sluice status`](/reference/commands/) names it until work that does
lands.

To rename a pool, add the new table beside the old one and land it. Then
remove the old table in a later submission. A tree that drops a table
the branch still uses names no setup for that pool, so its job can't
start, and it fails the settings check.

A setup that an earlier one gives is entered, and the action doesn't
install it again. devenv's install gives Nix, and its shell gives proto.
With `setup = ["devenv", "proto"]` the action installs Nix and devenv,
and the run uses the proto of devenv's shell, whatever version
`.prototools` names. So name `proto` after `devenv` only where your
devenv shell holds proto.

Name `nix` or `devenv` only for a pool whose checks build Nix packages.
A pool whose checks build none names neither, so its machine installs no
Nix.

Only a pool that starts machines names a setup. sluice refuses a setup it does not know, a name given twice, and a value of
another form, and names the setups it knows. A sluice older than the
release that reads `setup` refuses a pool that names it, as it refuses
every key it does not know. Name it once each host runs a newer sluice.

## `[runs_on]`: where a check may run

A check may run on the branch's hosts and in each of its pools unless
`[runs_on]` lists where it may run. A repository that keeps a release
build off the machines its agents work on lists only its pool for it:

```toml
[pools.github]
github = { workflow = ".github/workflows/sluice.yml" }
signer = "github"
runners = { linux-x64 = "ubuntu-24.04", macos-arm64 = "macos-15" }

[runs_on]
"cli:dist-*" = ["github"]
"#check-static" = ["hosts"]
```

Each key names a check as a [`[costs]`](#costs-what-a-check-costs-a-host)
key does: a task such as `cli:build`, a pattern of tasks such as
`cli:dist-*`, or a tag such as `#check-static`. A key names a check only
as the run holds it. A key that names a task the gate reaches only
through a tag says nothing of where the tag runs, so
`"cli:lint" = ["github"]` leaves a branch that requires `#check-static`
free to run it anywhere. To place a task under a tag, require the task
by name beside the tag, or place the tag.

Each value lists where the check may run: `"hosts"` for the
branch's hosts, and the name of a pool of `[pools]` for that pool.
`"hosts"` is every host whose signer the branch trusts, the machines of
each pool of hosts among them. The order of a list decides nothing. Where several keys name one check, it
may run only where every one of them lets it: under
`"cli:*" = ["hosts", "github"]` and `"cli:dist-*" = ["github"]`,
`cli:dist-x86_64-linux` runs only in `github`, and `cli:build` on the
hosts or in `github`. Under `"cli:*" = ["hosts"]` and
`"cli:test" = ["studio"]`, where `studio` is a pool of hosts, `cli:test`
runs only on that pool's machines.

A check that no key names runs on a host first. Where no host of its
system has room, it runs in the first pool the policy writes with a
runner for its system. A check that may run only in pools that start
machines goes at once to the first of them with a runner for its system,
with no wait for a host. A check kept to a pool of hosts waits for one of
that pool's machines, up to the branch's `timeout`, whatever room any
other host has. A combination opens one run for each system and each list of
where its checks may run, so a host's checks and a pool's checks never
wait on each other. `sluice exec` runs only the checks
that may run on its own host, of that host's system, and says which it
leaves out.

A branch on a remote counts a result of a check only from a signer that
the check's list admits: `"hosts"` admits each `ssh` signer, and a pool
the signer it names. A result by any other signer is missing, never a
failure, and the check runs again where it may. So a change that moves a
check to a pool also stops counting the passes other hosts gave it. Land
such a change with nothing queued behind it: a combination behind it that
already passed the check on another host is blamed once, and passes when
it is submitted again.

sluice refuses, naming `[runs_on]` and the check:

- a value that isn't a list of names, or an empty list;
- a list that names one place twice;
- a list that names `"hosts"` in a policy with a pool named `hosts`,
  which could mean either;
- a key that names no check.

A list may name a pool that the policy doesn't have. sluice reads the
list without that name, and `sluice status` names the fault. A check left
with no place runs nowhere, and nobody is blamed for it.

sluice also refuses a policy whose branch requires a check that the keys
naming it leave no place in common, naming the branch, the check and
each of those keys: the check could run nowhere.

The table was once named `[place]`. sluice reads a policy that writes
`[place]` as if it wrote `[runs_on]`, and `sluice status` warns of the old
name. It refuses a policy that writes both. A sluice older than the
release that reads `[runs_on]` refuses a policy that writes it, as it
refuses every table it does not know. So rename the table only once every
host that reads the policy, and any fix build your pool's jobs install,
runs a sluice that reads the new name.

## `[branches."<pattern>"]`: rules per target branch

One table per pattern of branch names. Every branch that matches one is
protected: only sluice moves it.

### `require`

The moon targets that must pass for a submission to land on this branch,
run only where the combination affects them. A repository that tags
every test `suite` requires `#suite`; a slower tag such as `#live` can be
required on `main` and not on feature branches. With `runner = "command"` the
command is the only test and `require` is left out.

With `runner = "moon"`, a tag that no task carries, or a target that isn't
a task, fails the settings check, and the submission that made it so is
blamed. sluice makes the check on every combination before its tests run,
and `sluice submit` makes it on the worktree
([refused at submit](/reference/commands/#refused-at-submit)). It reads
the policy, moon's own list of the tasks, `sluice.yml`, `sluice-pr.yml`
and each workflow that a pool names, all from the tree about to land. It
fails a tree when:

- the policy is missing, doesn't parse, or has no `[branches]` table that
  names the branch;
- no task gives a check that any `[branches]` table of the policy
  requires, the tables of other branches among them;
- moon refuses to list the tasks;
- a workflow that a pool names is missing, isn't YAML, or [lacks what
  sluice needs](/guides/pools/#what-sluice-needs-of-the-workflow) to start
  a run in it;
- `sluice.yml` or `sluice-pr.yml` isn't what `sluice init actions`
  [writes](/guides/pools/#what-sluice-needs-of-the-workflow);
- a branch's table requires a check that no signer in its [`trust`](#trust)
  can give.

The last three refuse only what a submission brings. When the branch
already has the fault, a submission that leaves it alone isn't refused,
and nobody is blamed or warned. For the last two, sluice also passes what
the branch that yours [follows](#follow_base) already has. A newer sluice
on a host so refuses no submission for what landed before it.

No setting turns the check off, and no key names it. A submission that
removes a task and its entry in `require` together passes it. sluice then
asks for no result of that check, and the report lists it as `not asked
for`. When the branch itself already requires a check that nothing gives,
nobody is blamed: the submissions
[wait](/reference/commands/#a-required-check-that-no-task-gives) until
work that mends it lands.

A branch with no `require` passes the settings check and runs no tests, so
every submission to it lands untested. The [Claude Code
plugin](/guides/claude-code/)'s setup skill warns of such a branch when it
reads the policy back.

`required` is the old word for `require`. A table that still writes
`required` is read as if it wrote `require`, and `sluice status` warns
that the table spells its required checks `required`. Rename the key to
clear the warning. A table that writes both is refused, naming the table
and both keys.

### `after_merge`

The checks that run after each merge into this branch, at the merged commit: a
list of tasks and tags, named as [`require`](#require) names them. The default
is none.

```toml
[branches.main]
require = ["#lint", "#unit"]              # before the merge
after_merge = ["#integration", "#e2e"]    # at the merged commit
```

Use it for a check that is too slow to hold a merge and still belongs to every
merge, such as an end-to-end suite. No merge waits for these checks. A failed
one undoes no merge and blames no submission.

The checks run where [`[runs_on]`](#runs_on-where-a-check-may-run) lets them, on
the systems that [`systems_for`](#branchespatternsystems_for) names, and only
once the queue's own runs have their room. Each result is signed and kept under
the merged commit, as one of
[`sluice check`](/reference/commands/#sluice-check) is.

When merges come faster than the checks run, a check that runs goes on to its
end. The list then runs at the newest merged commit, and the commits between
read as `passed over`. A check that no machine can run holds nothing up: it
moves on to the newest commit with the rest.

`sluice status <branch>` shows where the list stands. It also shows each failed
check until that check passes at a newer commit, or until you take it off the
list. sluice starts no fix.

A name that no task has stops no merge and no other check. The status shows it
as not asked.

#### Coming from an older sluice

A sluice older than the release that reads `after_merge` refuses the whole
policy. Take it in this order:

1. Install the new sluice on every computer that submits to the branch, merges
   into it or runs its checks, and in your pool's jobs where they install a
   version of their own.
2. Start `sluice host` again on each, and check `sluice --version` there.
3. Land the change that adds `after_merge`.

To go back to an older sluice, land the removal of the key first.

### `policy`

When work lands on this branch.

| value | work lands |
|---|---|
| `"auto"` | once its required checks pass. The default. |
| `"manual"` | once the approvals it asks for name its head and its required checks pass. |

Under `"manual"`, each submission waits, untested, for the approvals of
its head that [`approvals`](#approvals) asks for, one unless set, by the
branch's [`approvers`](#approvers), or by any member of the drive where
the branch names none. Its wait holds no other submission. Once approved, it takes its place in the queue by priority,
then by submission, and lands once its required checks pass. Work that no
required check reads lands beside the queue only once approved.

An approval names one head. A submission at a new head waits for an
approval of that head, whatever an earlier head's approval said. sluice
counts the approvals at each round, so work whose approval no longer
counts, such as one by an approver the branch no longer names, waits
again, untested, and its combination is dropped.

Approvals are Rollway's: a member approves a head in Rollway, signed with
their own key, and sluice checks that signature. Nothing reads approvals
yet, so nothing can land on a manual branch: `sluice submit` refuses each
submission to one, and `sluice status` warns of it, both with the line of
`.config/sluice.toml` that sets the policy. Work whose own policy sets any
branch to `"manual"` is taken with a warning.

When a round can't read the approvals, it starts, drops and
lands nothing on the branch, and `sluice status` says why.

The policy is read from the branch, so a submission that sets `policy`
to `"auto"` still waits for an approval under the gate it changes.

### `approvers`

The member IDs whose approval counts on a manual branch, such as
`["member-7f3a", "member-91c2"]`. Without `approvers`, or with an empty
list, any member of the drive may approve. sluice refuses an empty member
ID. [`approvals`](#approvals) asks for no more approvals than the
approvers named here. Under `policy = "auto"`, `approvers` is read and
changes nothing of the branch's landings.

### `approvals`

How many approvals a manual branch asks for before a submission is
tested and lands: an integer of at least 1. The default is 1.

| value | a submission is tested and lands once |
|---|---|
| none, or `1` | one approval of its head counts. |
| `2` or more | that many approvals of its head count, each by a different approver. |

```toml
[branches.main]
require   = ["#check-static"]
policy    = "manual"
approvers = ["member-7f3a", "member-91c2", "member-c044"]
approvals = 2
```

Here each submission to `main` waits, untested, until two of the
three approvers approve its head. An approver who approves the same
head twice counts once. Without `approvers`, any members of the drive
may give the approvals.

sluice refuses:

- `approvals` larger than the number of approvers the branch names,
  each member ID counted once;
- `approvals` less than 1;
- `approvals` on a branch whose `policy` is `"auto"` or that writes no
  `policy`: that branch asks for no approval.

The number is read from the branch, as `policy` is, so a submission
that changes `approvals` waits under the number it changes. When a
landing raises the number, a submission under test with fewer
approvals waits again, untested.

`approvals` counts approvals in the drive. GitHub's approving reviews
of a pull request are counted apart, by
[`reviews`](#branchespatternpull_requests).

### `parallel`

How many queued submissions are tested at the same time.

Say three agents submit A, B and C to `feature/x`, in that order. sluice
tests three combinations: `feature/x + A`, `feature/x + A + B`, and
`feature/x + A + B + C`. With `parallel = 4`, all three are tested at once,
on the bet that they will pass. If they do, A, B and C land one after
another with no waiting. If `feature/x + A + B` fails, B is blamed, A lands,
and C is tested again as `feature/x + A + C`. The higher the number, the
faster a queue drains when things pass, and the more work is thrown away
when something fails. After a failure sluice tests fewer at once, and
builds back up to this number as things pass. With `batch = true`,
`parallel` is the largest batch instead. (GitHub's merge queue calls
this "maximum pull requests to build"; Mergify calls it "speculative
checks".) [Parallel and batch](/guides/parallel-and-batch/) shows
both over time and says which to choose.

### `batch`

Whether to test every combination or only the longest.

| value | sluice tests | good for |
|---|---|---|
| `false` | every combination: `+A`, `+A+B`, `+A+B+C`, up to `parallel` at once | fast tests, and a host with room for several runs; each submission lands about one run after it was submitted, and a failure names its submission at once |
| `true` | only the longest, `+A+B+C`, one run at a time; if it passes, all three land together; if it fails, the shorter ones are tested to find which submission broke it | slow tests, where running fewer combinations matters more than landing or blaming quickly |

With `true`, the branch tests nothing else while a batch is under test,
unless it has a [`hold`](#hold). Submissions that arrive meanwhile wait,
and the next batch is whatever queued up: no timer collects one. A branch can't test several batches
at once; several branches can, sharing the host's
[`[runs] max`](#runs).

### `hold`

How long a combination that passed may wait to land while a longer one
holding it is still under test, for example `"5m"`. Unset or `"0s"`,
nothing waits: what passed lands at once.

Say A is under test when B and C arrive ten seconds later. Without a
hold, A lands alone when it passes and B and C land in a second move of
the branch. With `hold = "5m"`, A waits for `+A+B+C`; when that passes,
all three land in one move. If it fails, A lands at once with whatever
else passed ahead of the failure. A never waits longer than the hold
from its own pass. Set it on a branch whose every move starts a build or
a deployment, such as `main`, to how far apart submissions may arrive
and still land together. With `batch = true`, a branch with a hold also
tests the longest combination beside one already under test, so B and
C are not left waiting behind A. `sluice status` names what a held
submission waits for and when its hold runs out.

### `flaky`

A test that has both passed and failed on identical code. `"fail"`
treats it as failing, so the submission is blamed; `"pass"` lets it
through.

Under `"fail"`, a submit names such a test `failed: <test> (flaky)`. It
says whether the test passed or failed in this run, when and on which
combination the same inputs did otherwise, and where that run's log is
kept. The same inputs fail whenever they're tested, since no result is
ever set aside: the same head lands once a real fix changes what the
test reads. When the test itself is flaky, that fix is to the test. A
fail the host caused, not the test, is a fault of sluice, which is
fixed in sluice so that such a run records no result, as a run the
time limit or the sandbox ended records none. A change to what the test
reads made only to have it tested again leaves the fail under its key
for any tree that returns to those inputs.

A test's results are weighed together only under one
[grant](#executor-what-the-tests-may-touch). A result recorded before
sluice recorded grants is weighed only with others recorded before it,
so each test runs once more under its first grant before a replay of it
counts.

A test that its runner never caches, a moon task with `cache: false` or
the one test of a `[tests] command`, can read more than its files, as a
check of commit messages reads the history. The same files can then
rightly fail on one commit and pass on the next. So its results are
weighed only with others on the commit they ran on. A fail on one commit
and a pass on another don't make it flaky, and a pass on another commit
never stands for it. A pass and a fail on one commit still read as
`flaky` says.

### `timeout`

How long one combination's tests may run, for example `"20m"`; an hour
when unset. It times the tests' command, from its start: sluice makes
and [equips](#equipping-a-checkout) the checkout before it. A run that
hits it is ended with everything it started, recorded as timed out, and
its submission is blamed. Tests that ended before it keep their results. A
test still running has none, so nothing is recorded under its key: on a
host that was slow, the same head submitted again is tested afresh.

### `release_retries`

How many more times a combination's checkout whose release failed is
tried, one try a round, before sluice stops and says it is held; `3`
when unset, so four tries in all, and `0` holds it after the first.
Read from the branch's current revision, as the rest of its rules are.
A held checkout never holds the branch: the queue goes on in other
checkouts. `sluice status <branch>` lists it, and `sluice release
sluice/try/<branch>/<id>` runs its release again or, with
`--accept-failure`, frees it without
([commands](/reference/commands/#checkouts-held-because-their-release-failed)).
A preview's release is tried the same number of times.

### `follow_base`

Whether a branch sluice made from another follows it. A branch made
with `sluice branch create <branch> --from <other>` follows `<other>`:
after each landing on `<other>`, sluice takes that landing into the
branch through the branch's own queue and checks
([commands](/reference/commands/#sluice-branch)). The run of such a take
goes last on the host while nobody waits for it. A submission to the
branch gives it its turn, and after an hour each second part of the room
that frees is a take's
([the host's allocation](/guides/parallel-and-batch/#the-hosts-allocation)).
`true` when
unset. With `follow_base = false`, the branch follows nothing: sluice
takes nothing into it, and `sluice status <branch> --json` gives no
`follows`. Read from the policy at the branch's own revision, as the
rest of its rules are. A branch sluice didn't make follows nothing,
whatever its table says.

A sluice from before this key refuses a policy that holds it, as it
refuses every key it doesn't know. Set it once every host that lands on
the repository runs a sluice that reads it.

### `trust`

Which results satisfy this branch.

On a branch with a `remote`, in a policy with `[signers]`,
`trust` lists signer names: a result counts only when one of them signed
it. Without `trust`, such a branch trusts no signer, and its policy's
author names them.

The settings check asks one thing of `trust` on such a branch
([`require`](#require)). For each check that the branch requires, and each
system the check must pass on, `trust` lists a signer that can give that
result. Such a signer may claim the system. It signs for a pool with a
runner of the system, or for your hosts, and `[runs_on]` lets the check
run there. Under `confined`, it has `confined = true` too.

A submission that brings a check no such signer can give is refused. The
refusal names the branch's table, the check, its system and the signers
that could give it. sluice refuses no submission for a check that the
branch's policy already leaves without a signer.

[`[runs_on]`](#runs_on-where-a-check-may-run) speaks for every branch, so
its list may name a pool that only some of them trust. sluice starts no run
of a branch in a pool it doesn't trust, and another place on the list runs
the check.

On any other branch, `trust` lists `"confined"` (no
agent could reach the run) and executors (`"open"`, `"sandbox"`,
`"container"`), and the results sluice starts here count unsigned. A
branch without `trust` accepts every run sluice starts; one whose executor can never
satisfy it starts nothing and says why.

A result moon replays from its cache counts only when a run the branch
trusts recorded a pass for the same inputs on the same system. When
none has, the test runs again without the cache. `"cache"`, which once
let any replay count, is ignored, and `sluice status` warns of it.

A test that makes files asks more of an earlier pass, on a branch that
[pushes them](#cache-the-push-of-a-runs-files). The earlier run must have
pushed its files, and its result must have been signed at most 7 days ago.
Otherwise the test runs again without the cache, and pushes them. sluice asks
this when a run ends and again when the work lands. A pass that grew too old
between the two runs that test once more, and blames nobody. A run of the
combination itself counts whatever its age.

### `confined`

On a branch with a `remote`, in a policy with `[signers]`,
`confined = true` counts only results whose signer has `confined = true`.
On any other branch, list `"confined"` in `trust` instead; sluice refuses
`confined` there.

### `systems`

The systems every required test must pass on, by the names of
[`[systems]`](#systems-what-a-test-runs-on). Each system is one more run
per combination. Without `systems`, a test takes one pass from any
system.

### `[branches."<pattern>".systems_for]`

The systems one test must pass on, in place of `systems`:

```toml
[branches.main]
systems = ["linux-x64"]

[branches.main.systems_for]
"cli:build" = ["linux-x64", "linux-arm64", "macos-arm64"]
```

A combination of `main` then passes only when `cli:build` passed on all
three and every other required test passed on `linux-x64`. On a
`macos-arm64` host, `sluice exec main` runs `cli:build` alone, and
leaves out each other test, which runs only on `linux-x64`.
[Parallel and batch](/guides/parallel-and-batch/#systems-multiply-runs)
counts the runs this costs.

### `remote`

The git remote the branch lives on, such as `"origin"`. A round that
forms a combination or lands one fetches the branch from it first, and
tests on what the remote holds. A
landing is a push that the remote takes only if its branch has not moved
since the combination was formed. The local branch is then moved to
match. A push the remote refuses because someone else pushed is
reported, and the next round tests again on the new revision. Beside
the branch, sluice pushes only the commits that hosts exchange and the
ref that names the branch's lead, under `refs/sluice/`
([state](/reference/state/#a-branch-on-a-remote)). A branch without
`remote` is a local branch, and a `remote` the repository has no remote
of that name for lands nothing and says so. A branch must be on its
remote before anything is submitted to it: `sluice branch create
<branch> --from main` makes one there, such as a feature branch, and a submission
to a branch the remote lacks is refused saying so. A host with no local
copy of the branch, only a fetched `origin/<branch>`, reads `remote` from
the policy there. The guide [sluice on GitHub](/guides/github/)
sets one up.

### `[branches."<pattern>".pull_requests]`

Turns pull requests on for the branch: work reaches it as pull requests
on its `remote`. A pull request joins the queue only once it is out of
draft and meets these conditions on its latest commit.

```toml
[signers.box]
ssh = ".config/sluice.boxes" # one line per host's key

[branches.main]
remote = "origin"
trust = ["box"]

[branches.main.pull_requests]
reviews = 1                  # approving reviews on the current head
checks = ["qa/approved"]     # checks other systems post, by name
log_lines = 40               # post the end of a failed test's output
```

| key | meaning |
|---|---|
| `reviews` | How many approving reviews the pull request needs on its latest commit; a review given on an earlier commit doesn't count, nor does one by somebody who may not push to the repository. The default is 0: a pull request then still waits for [a submit or one approval](/guides/pull-requests/#a-submit-or-an-approval) of its latest commit. |
| `checks` | Checks other systems post on the pull request's latest commit, by the name GitHub shows, each of which must have passed. The default is none. |
| `log_lines` | How many of the last lines of a failed test's output the pull request's report posts, scrubbed of what looks like a secret. At least 1. Without it, the report says where the output is kept on the host instead. |

The conditions are read from the branch itself, so a pull request that
changes `.config/sluice.toml` can't loosen its own. They decide when
sluice takes a pull request, never what it tests: that is `require`.
The table needs `remote`, and sluice refuses a policy that has it
without one. It needs
[`[signers]`](#signersname-who-may-sign-results) too, and the host that
runs the branch's queue takes its pull requests in. In a policy with no
`[signers]`, sluice refuses the branch alone, and reads every other
branch:

```text
main takes pull requests, which only the host that keeps it on origin takes in, and its state is each host's own: name [signers] in .config/sluice.toml so its state is kept on origin, as `sluice init actions` names a pool's signer (137)
```

A submit to it exits 2 before anything is pushed or opened, and status,
a step and the overview show it. Without the table, `sluice submit` puts
work straight into the queue. The guide [Pull requests](/guides/pull-requests/) sets
it up.

No key covers operator approval: that is the caller's business, and
a tool submits only once the work is approved.

## `[quarantine]`: flaky tests that keep running

A test that failed and then passed on a retry, in a run sluice counts, is
flaky. With this table, sluice puts it on the repository's list of
flaky tests and quarantines it there. A quarantined test keeps running in
every run of its task, and sluice keeps its result in each. A failed
check whose report names only quarantined tests among its failed tests
fails no required check: it reads passed, with those tests named, and
its result keeps its fail.

```toml
[quarantine]
policy = "manual"            # "auto" where unwritten
approvers = ["member-7f3a"]  # any member of the drive where empty
passes_to_release = 20       # 20 where unwritten
```

| key | meaning |
|---|---|
| `policy` | `"auto"` quarantines a flaky test in the round that finds it. `"manual"` quarantines it once an approval of its quarantine counts. The default is `"auto"`. |
| `approvers` | The member IDs whose approval of a quarantine counts under `"manual"`. Without it, or with an empty list, any member of the drive may approve. |
| `passes_to_release` | How many runs of the default branch in a row a quarantined test passes before it leaves the list, 1 or more. A run in which it fails or is flaky starts the count again. The default is 20. |

The table takes no `require`, and sluice refuses any key or value it
doesn't take, naming it in `[quarantine]`.

The repository has one list, and its gate is the table on the default
branch, the branch the repository's HEAD names. A branch's own table
turns the list on for that branch's checks: on a branch with no table,
every failure counts and nothing goes on the list. Each reading takes
the table from the branch's current revision, so a submission can't
change the gate that judges it. Where the default branch has no table,
a flaky test waits, and `sluice status` says the list has no gate.

The list lives in sluice's store of the drive that registers the
repository, else the drive `local`. When sluice can't read it, each
failure counts, and the result says why.

### A task's test report

sluice reads a task's test report from a JUnit XML file that the task
declares among its moon `outputs`. A test that failed every try failed,
and one that failed and then passed on a retry is flaky. A report that
doesn't parse, or names more than 100 failed tests, names no test, and
its task's failure counts. sluice reads a declared file only when the
run wrote it, never one an earlier run left in the checkout. Under
`runner = "command"`, sluice reads no report.

For cargo-nextest, give a profile a JUnit path and retries, run the
tests under it, and declare the file:

```toml
# .config/nextest.toml
[profile.ci]
retries = 2

[profile.ci.junit]
path = "junit.xml"
```

```yaml
# crates/app/moon.yml
tasks:
  test:
    command: 'cargo nextest run --profile ci -p app'
    outputs: ['/target/nextest/ci/junit.xml']
```

### The list's records

The list's records are events of the drive's store. The host that runs
the default branch's queue decides on the list, and a host that finds a flaky
test and doesn't lead it asks for the test's quarantine. A quarantine's
record keeps each approval that its gate counted as the approval's own
record holds it: the test it approves, its approver, when it was
approved, and its signature.

## `[costs]`: what a check costs a host

A check's cost is the cores and memory it counts against a host's
allocation, the host's [`[runs]`](#runs) `cores` and `memory`. A run
starts only while the costs the host already holds, with the run's own,
fit the allocation, so a release build and a format check needn't count
the same.

```toml
[costs]
"#check-static" = { cores = 1 }
"cli:dist-*" = { cores = 8, memory = "12G" }
"app:e2e" = { cores = 4, memory = "6G" }
```

Each key names a check as a branch's `require` names it: a task such as
`cli:build`, a pattern of tasks such as `cli:dist-*`, whose `*` matches
any run of characters but `/`, or a tag such as `#check-static`. Each
value gives `cores`, a whole number of at least 1, and may give
`memory`, a size such as `"12G"`. Where several keys name one check, it
takes the largest cores of theirs and the largest memory. sluice refuses
a cost with no `cores`, cores below 1, a size that doesn't read or a key
it doesn't take, naming `[costs]` and the check.

A run costs the largest cores and the largest memory of its checks: a
run of `#check-static` and `cli:dist-aarch64-linux` above costs eight
cores and 12G. A check that no key names takes the host's even share,
its `cores` divided by `[runs] max`, never less than one core, and no
memory. So a run of `#check-static` and a check with no cost, on a host
of twelve cores with `max = 3`, costs four cores. A cost of more cores
or memory than a host's allocation counts there as the whole of it: the
run starts once the host holds none of that part, and gets all its
cores. For an agent's or a preview's run, which never takes the
reserve, the allocation is what `[runs] reserved` leaves. sluice hands
each run the cores of its cost as `SLUICE_JOBS`, to moon as
`--concurrency`, and to the nix builds the run asks for as
[`NIX_CONFIG`](#environment).

A key names a check only as the run holds it. sluice costs a run before
its checkout exists, so it can't see the tasks a tag holds. A key that
names a task the gate reaches only through a tag gives that tag no cost.
To cost a heavy task under a tag, require the task by name beside the
tag, or cost the tag for its heaviest task.

A repository whose tests bring up a stack of containers declares the
stack's memory as its check's cost, so a host holds no more stacks at
once than fit its memory. Nothing but moon and nix keeps a run to its
cores, and nothing keeps it to its memory: the cost only counts.

To set a cost, read
[`sluice costs <branch>`](/reference/commands/#sluice-costs) on a
host that measures your checks. It shows each check's cost beside the
cores, the peak memory and the wall time its last results there used.
Give a check a little more than it used, since sluice reads its
processes once a second and misses a spike shorter than that. A host
that hides its processes' environments, as macOS does, measures no check
under moon.

## `[cache]`: the push of a run's files

This table names the one command that pushes the files a run's tests made
to your cache, for every branch.

```toml
[cache]
push = "scripts/push-cache {folder}"
```

`push` is the table's one key. `{folder}` stands for the folder that holds
the run's files, so write it where your command takes that folder.

sluice refuses a `[cache]` with no `push`, a `push` that isn't a string or
has no `{folder}`, and any other key, naming `[cache]` and the key.

Every run of the branch whose checks made files ends with this push, once,
on a computer and in a [pool](/guides/pools/#github-actions) alike. sluice
first signs the run's result, then pushes, and only then records the run. The
folder holds:

- each file that a passed check of the run made, named by the check's key.
  With moon, that is the archive of a task that declares `outputs`, without
  the log that moon keeps in it. What the check printed stays on the machine
  that ran it, so a check restored from the cache shows no log. Where moon
  keeps outputs by digest (`experiments.casOutputsCache`) and writes no
  archive, sluice packs one from the files moon keeps. A check with a file that
  is missing from moon's store, or isn't the one moon recorded, has no result,
  and sluice names the file.
- `signed-result.json`, the run's signed result, which names each file with
  its SHA-256.

On a computer, the command is the one that the policy names at the branch's
current revision, and it runs in a checkout of that revision. In a pool it's
the one named at the commit that the workflow runs from, `GITHUB_SHA`, in a
checkout of that commit. So name the push on your default branch as well as on
each branch that pushes. A submission that changes the command changes no push
of its own run. The branch keeps testing other work while a run pushes.

A push has 15 minutes, and a run's files can be 2 GiB together. A push that
exits with another status than 0, takes longer, or has more to push gives the
run no result: nothing of it is recorded as passed, and its tests run again.
After three such runs in a row, the combination fails, and the submission
shows what the command said.

These runs push nothing:

- a run whose passed checks made no file
- a run of a branch whose policy names no push
- a run of a branch whose results count unsigned, with no `remote` or signer
- `sluice exec` in your own worktree
- a pull request's own run on its head

A sluice older than the release that reads `[cache]` refuses the whole
policy for it, as it refuses every table it does not know. Add the table
only once every host that reads the policy, and any fix build your pool's
jobs install, runs a newer sluice.

## The host's config: `~/.config/sluice/config.toml`

The cores and memory a host's runs share, who sluice pushes as, what it signs
its results as and which caches every run shares are the host's own
settings, never a repository's. So is where its telemetry goes. They live in one file on the host,
`$XDG_CONFIG_HOME/sluice/config.toml`, which is
`~/.config/sluice/config.toml` where `XDG_CONFIG_HOME` is unset, and
every repository on the host reads the same file. sluice never writes
it. A command reads it as it starts, so a change counts from the next
command. Without the file, every setting has its default.

sluice's host process looks at the file between its passes, and takes a
change up before each repository's next pass, with nothing to restart.
Its log says which tables it took up. A run already testing keeps what
it started with: its cores, its caches and what its executor lets it
touch. A new allocation holds the runs that start after it. A file that is
gone, doesn't read, or names a key that doesn't read leaves the host
process on the settings it holds. It says so once in its log, with the
file and the reason, and reads the file again once it changes again. To
go back to the defaults, write an empty file. A key changed in place, at
the path the file names, counts once the file next changes or the host
process next starts.

The host process can't swap its telemetry in place, so it takes a change
of `[telemetry]` up by handing its repositories to a fresh host process
it starts itself, with nothing to restart. Runs already testing keep
what they started with. Its log says the file and the tables as it
hands over, and the fresh host process reads the file itself.
[`sluice daemon`](/reference/commands/#sluice-daemon) starts
afresh in its own process instead, keeping its process ID, so whatever
keeps it running keeps the new one, and it keeps running. A change whose settings don't bind, or whose fresh host process
doesn't start, leaves it on the settings it holds, and it says so once,
with the file and the reason. A `sluice run` still kept running follows
the host process, and starts itself afresh for a change of `[telemetry]`
alone.

```toml
[runs]
cores = 12       # default: what the host gives sluice; the cores sluice may use
memory = "48G"   # default: what the host gives sluice; the memory sluice may use
max = 2          # default: a quarter of the cores; divides them into the even share
reserved = 1     # default: 0; even shares of cores agents' own runs never use

[forge]
app_id = 123456                  # the GitHub App sluice pushes as
key = "~/.config/sluice/app.pem" # its private key on this host, or in its place
# credential = ["/opt/forge/bin/token-helper", "--app", "sluice"]  # a command that gives its token
discovery = "60s"                # default: 60s; how often it asks for pull requests

[signing]
signer = "box"                   # the policy's name for this host's key
key = "~/.config/sluice/signing" # an SSH private key on this host

[peers]
lease = "5m"   # how long a quiet host keeps a branch
alive = "2m"   # how often this host shows it is alive

[deliveries]
expire_after = "168h"  # default: 168h; how long an outcome is owed before it shows expired

[daemon]
managed = true         # default: false; the service manager keeps sluice daemon running

[[caches]]                       # a cache every run on the host shares
dir = "~/.cache/sccache"

[telemetry]
send = true                          # default: false; whether sluice sends its telemetry
collector = "http://localhost:4318"  # a receiver on the host; needed where send = true

[telemetry.attributes]
"deployment.environment" = "prod"

[clones]
root = "~/.local/share/boomdrive/repositories"  # the folder of the host's clones
refresh = true          # default: false; fetch each clone once an interval
refresh_interval = "5m" # default: 5m; a minute at least

[conflicts]
early_check = true          # default: true; check each worktree with work against its branch
early_check_interval = "5m" # default: 5m; a minute at least

[credentials]
deny = ["~/.config/acme/deploy-key"]     # no test reaches it, beside sluice's own list

[[credentials.give]]                     # a credential made for one repository's tests
repository = "~/code/acme"
file = "~/.config/acme/registry-reads"
variable = "ACME_REGISTRY_FILE"

[aws]
profile = "acme-builds"  # the profile that starts a CodeBuild pool's builds
```

| table | what it sets | a host needs it when |
|---|---|---|
| [`[runs]`](#runs) | How many runs share the host's cores at once, how many of its cores they use, and how many runs are kept for submissions. | Always; each key has a default. |
| [`[runs] systems`](#runs-systems) | The systems the host runs. | It runs only some of the systems a policy names. |
| [`[forge]`](#forge) | The GitHub App sluice pushes as, its key or a command that gives its token, and how often sluice asks GitHub for a branch's pull requests. | It lands on a branch whose remote is on GitHub. |
| [`[signing]`](#signing) | The signer the host signs its results as, and its key. | It runs checks for a branch with signers. |
| [`[peers]`](#peers) | How long a quiet host keeps a branch, how often this host shows it is alive, and its name among the hosts. | It shares a branch's queue with other hosts. |
| [`[deliveries]`](#deliveries) | How long an outcome is owed to its worktree before it shows as expired. | Its agents confirm their outcomes sooner or later than in a week. |
| [`[daemon]`](#daemon) | Whether the host's service manager keeps `sluice daemon` running, so no command starts sluice's host process. | A service manager keeps `sluice daemon` running for the user. |
| [`[[caches]]`](#caches) | The caches every run on the host shares. | Its builds share a cache, a compile server's or the task runner's. |
| [`[telemetry]`](#telemetry) | Whether sluice sends its telemetry, where, as what, which signals and how much of a failure. | It sends sluice's telemetry. |
| [`[clones]`](#clones) | The folder of the host's clone of each repository, and whether sluice fetches each clone there once an interval. | Its people read the copies with no network, or want them fresh while no command fetches them. |
| [`[conflicts]`](#conflicts) | Whether sluice checks each worktree with work against its branch once an interval, and tells it when it no longer merges. | It turns the check off, or checks at another interval. |
| [`[credentials]`](#credentials) | More of the host's files that no test reaches, and the credentials made for one repository's tests. | It keeps a credential where sluice's list doesn't look, or a repository's tests need one that reads. |
| [`[aws]`](#aws) | How the host reaches AWS, to start builds. | It runs the queue of a branch whose policy names a CodeBuild pool. |

### Who writes it

Whoever administers the host writes the file, or whatever manages the
host's configuration does. A host is set up one of three ways.

**A host you administer yourself.** You write the file. Make its
directory, and add the tables the host needs:

```sh
mkdir -p ~/.config/sluice
$EDITOR ~/.config/sluice/config.toml
```

Keep the keys it names, `[forge] key` and `[signing] key`, on the host
with mode `0600`. A host that hands sluice the app's token by a command,
`[forge] credential`, keeps no key of the app's on the host.

**A host under configuration management.** When Nix, Ansible, an MDM or
another tool manages the host's configuration, the file is that tool's.
It is read-only, or a link into the tool's own store, or the tool writes
it again each time it applies the configuration. Change it where the
host's configuration is managed, and apply it from there: an edit on the
host is refused, or lost at the next apply. Nothing need restart sluice
when the managed file changes: sluice's host process takes the change up
before its next pass. A `->` in the listing marks
a link, and a mode with no `w` marks a read-only file:

```sh
ls -ld ~/.config/sluice ~/.config/sluice/config.toml
```

A key file stays out of any store everyone on the host may read, as
Nix's store is: sluice refuses a key anyone but its owner may read. Put
the key on the host by the tool's own way of handling secrets, or by
hand with mode `0600`, and let the managed file name its path. The
caches' `env` reaches every run exactly as written, and the agents'
shells need the same values: set both from the same managed
configuration, so they agree.

On nix-darwin and NixOS, sluice's own flake gives a module that writes
the file, `darwinModules.sluice` or `nixosModules.sluice`:

```nix
imports = [ inputs.sluice.darwinModules.sluice ]; # nixosModules.sluice on NixOS
services.sluice = {
  enable = true;
  # user = "alice";  # on NixOS: the user who runs sluice
  # daemon.enable = true;  # keep `sluice daemon` running, which nothing needs
  settings = {
    runs = { max = 3; cores = 12; };
    forge = { app_id = 123456; key = "~/.config/sluice/app.pem"; };
    caches = [ { dir = "~/.cache/sccache"; } ];
  };
};
```

`services.sluice.settings` holds the tables below, each key named as the
file names it. A key you leave out stays out of the file, so sluice's
default holds. A key the module does not know goes into the file as you
wrote it, and sluice refuses it if sluice does not know it either. Name
each key file by its path on the host, from `/` or under `~/`.
Evaluation fails on a key under the Nix store, on a key's text, and on
a Nix path such as `./app.pem`, which would copy the key into the store.
`forge.credential` takes the command that gives the app's token, in
place of `forge.key`, as a list of strings: its program, then each
argument, such as
`[ "/opt/forge/bin/token-helper" "--app" "sluice" ]`. A string in its
place fails evaluation, and so does an argument that holds a GitHub
token's text, since the file is in the store.
The module links `~/.config/sluice/config.toml` to the file it writes,
for nix-darwin's primary user, or on NixOS for `services.sluice.user`.
A file already there that is no link moves once, to
`config.toml.before-nix`. The module puts sluice in the system profile:
set `services.sluice.package` to install your own build, or to `null`
to install none. It writes nothing else and installs no service, since
sluice needs none, unless you turn the daemon on.

`services.sluice.daemon.enable = true` keeps
[`sluice daemon`](/reference/commands/#sluice-daemon) running for
the same user, for a machine that runs queues for other hosts and runs
no sluice command itself. On nix-darwin it's a launchd agent of the
primary user, and what it says before it holds the host goes to
`~/Library/Logs/sluice-daemon.log`. The agent waits until the switch has
put sluice in place, which a Mac's first switch does last, and says so
once in that log. On NixOS it's a systemd user unit of
`services.sluice.user`, who lingers, so it runs from boot with no one
logged in. A switch to a new package doesn't restart it: the daemon
starts afresh as the new sluice and keeps its tests, as
[`sluice hand-over`](/reference/commands/#sluice-hand-over) has it
do. A switch that changes the service itself, such as its environment,
does restart it on macOS, and a restart ends the tests it runs. Run
[`sluice drain`](/reference/commands/#sluice-drain) before such a switch:
it returns once no test runs, and the restart opens the host again.
It's off unless you set it, and nothing needs it. A host that moves sluice's state folder with
`XDG_STATE_HOME` in its users' shells gives the service the same
variable, in `launchd.user.agents.sluice.serviceConfig.EnvironmentVariables`
or `systemd.user.services.sluice.environment`, so the daemon and the
user's commands reach one host process. A configuration may import the module twice, itself
and through another flake's module that imports it: it declares
`services.sluice` once.

**Several hosts as peers.** Hosts that submit to one branch on a remote,
or run its checks, each have a file of their own, set up on each host in
one of the two ways above. Each holds what is that host's alone: its own
signer and key in `[signing]`, the systems it runs in `[runs] systems`,
its own bound in `[runs]`, and `[peers] name` where the host attached to
the drive under another name than its host name. Each host that lands a branch on GitHub names the app in its own
`[forge]`, with the app's key on that host. What the hosts share is the
branch's policy, whose [`[signers]`](#signersname-who-may-sign-results)
list each host's public key. The guide
[Executors and systems](/guides/executors-and-systems/) sets them
up.

### `[runs]`

`cores` and `memory` are the gate's allocation on the host: the cores
and memory every run sluice starts here shares, whatever repository or
branch it's for. Submissions' runs, the runs agents start in their own
worktrees with `sluice exec` and previews' commands all count against
it, across every repository on the host. Every sluice on the host reads
one count of what its runs hold from the host's state. A run starts only
while what the host holds, with the run's own cost, fits the allocation
in cores and in memory, and waits otherwise. sluice reads nothing of how
busy the host is: what runs beside it, the agents' sessions among it, is
yours to leave room for when you set `cores` and `memory`.

`cores` is how many of the host's logical CPUs sluice may use. Without
it, sluice uses what the host gives it. On Linux that is the process's
CPU affinity or its cgroup's quota, as systemd and container engines
set, and every core where the host sets neither.

`memory` is how much of the host's memory sluice may use, a size such as
`"48G"`. Without it, sluice uses what the host gives it: on Linux the
cgroup's memory limit, and all the host's memory where the host sets
none.

A Mac never limits what sluice may use, so there the runs going at once
may take every core and all the memory. Set `cores` and `memory` to
leave the rest for the agents' sessions and whatever else runs beside
sluice: on a Mac of eighteen cores and 64G, `cores = 12` and
`memory = "48G"` leave six cores and 16G. sluice refuses to start, with
the setting named, when `cores` is below 1, when `memory` reads as no
size or as none, or when either is more than the host has. It refuses
too when the host already limits sluice by its affinity, quota or memory
limit: that limit is then what sluice may use, so leave the setting out.

`max` divides the allocation's cores into the even share: the cost a
check takes when its repository's [`[costs]`](#costs-what-a-check-costs-a-host)
declares none, `cores` divided by `max`,
never less than one core, and no memory. With `cores = 12` and
`max = 3`, a run of such checks holds four cores, and three of them fill
the host. With no `max`, it's a quarter of the cores, never less than
one, so a lower `cores` lowers the default too; set `max` to keep the
even share where you want it. sluice hands each run the cores of its
cost as `SLUICE_JOBS`, to moon as `--concurrency`, and to the nix builds
the run asks for as [`NIX_CONFIG`](#environment).

A check with no declared cost counts no memory. Nothing but moon and nix
keeps to a run's cores, and an executor's `memory` limit holds the run's own
processes, never the containers they ask a container engine for.

`reserved` keeps that many even shares of cores for submissions: an
agent's run in its worktree waits rather than take them, and a
submission's run starts whenever the rest has room. The reserve is a
floor: once submissions' runs hold it or more, it keeps nothing more,
and the room that frees goes by turns between submissions' runs and
agents'. A take that nobody waits for goes after both
([`follow_base`](#follow_base)), and it may start in the reserve while
only agents' runs wait. With the default, 0,
agents' runs may hold the whole allocation. A `reserved` at or above
`max` leaves agents nothing, and sluice refuses to start with the
setting named. `sluice overview --json` shows the allocation, what holds
it and the reserve as `room`, and its counts line says when agents' runs
hold back a submission that would otherwise start. What the host records
of its runs and ports is on the [state page](/reference/state/).

### `[forge]`

The app sluice pushes as, for every branch whose `remote` is on GitHub.
sluice makes a token from the key for each repository when it needs
one, keeps it in memory, and gives it only to its own fetches and
pushes. An agent's own git gets nothing from it, so a ruleset whose only
bypass is the app refuses an agent's push to the branch. `key` is a
path on the host, with `~` for the home directory; sluice refuses a key
file that anyone but its owner may read, and names the mode it needs,
`0600`. Without `[forge]`, sluice pushes with the host's own git
credentials, and `sluice status` says the branch has no identity of its
own, unless the host is attached to the cloud. The guide [Give sluice its own GitHub
identity](/guides/github-app/) sets it up, and
[`sluice forge check`](/reference/commands/#sluice-forge-check)
says whether it is set up right.

On a host attached to the cloud, where an account's `host.toml` names a
drive, sluice with no `[forge]` pushes as the cloud's app. For each
repository, sluice asks the cloud for a token through the `host.toml`
whose drive registers the repository, and that file's host key signs the
ask. The host keeps no key of the app's. sluice holds the token in memory
for that repository alone, and asks again five minutes before its end.
`sluice status` names the cloud's GitHub app as the branch's identity. A
repository that no attached drive registers fails its push or fetch, and
so does every repository of a host the cloud removed. The failure names
the repository, in the cloud's words or in sluice's. A `[forge]` table
on an attached host wins: sluice pushes as the app it names.

`credential` names a command that gives the app's token, in place of
`key`, for a host whose own tool keeps the app's key. A table names
`key` or `credential`, never both, and sluice refuses one that names
both or neither. Write the command as a list: its program, then each
argument.

```toml
[forge]
app_id = 123456
credential = ["/opt/forge/bin/token-helper", "--app", "sluice"]
```

sluice runs the command with no shell, so a string in its place is
refused. Name the program by its full path, under `~/`, or by a name
the `PATH` finds. sluice asks the command as git asks a credential
helper. It runs the command with `get` after its arguments, and writes
`protocol=https`, `host=github.com` and `path=<owner>/<repository>` on
its standard input. It reads `password`, the token, and
`password_expiry_utc`, the token's end in seconds since 1970, from its
standard output, and passes over every other line. sluice holds the
token in memory for that repository alone, and asks again five minutes
before its end. A token given with no end is held until GitHub refuses
it.

When GitHub refuses the command's token, sluice runs the command with
`erase` and the refused token, then with `get` for a fresh one. It
never tries the refused token again, and a `get` that gives it back is
no fresh token. A command that exits non-zero, prints no `password`, or
gives nothing in thirty seconds fails the call that needed the token.
The failure names the command and gives what it wrote on its standard
error, with anything shaped as a GitHub token replaced by `[redacted]`.
Where the command wrote more than 64 KiB there, the failure gives its
whole lines within the first 64 KiB. sluice asks GitHub once, with each
token the command gives, which repositories it reaches. It refuses a
token that doesn't reach the repository, and names what it reaches in a
refusal's report. `sluice forge check` with a command checks that the command
gives a token, that the token is the app's that `app_id` names, and that
it may push. GitHub shows a token's other grants to nobody holding only
the token, so check the app's other permissions where its key is kept.

`discovery` is how often sluice asks GitHub for the open pull requests
into a branch that takes them while nothing on the host changes, a
duration such as `"60s"` or `"2m"`. The default is `"60s"` and the
least is `"10s"`: sluice refuses a shorter one, naming `discovery`. A
submit on the host, a landing, or a change to the branch's queue asks
at once whatever it is set to. What it sets is how soon sluice sees what
happens on GitHub alone: a pull request opened by hand, a review, or
another system's check. A shorter one sees those sooner and spends more
of the app's allowance of calls, which every repository the app is
installed on shares. Between two askings, sluice asks GitHub nothing.

### `[runs] systems`

The systems this host runs, by the policy's
[`[systems]`](#systems-what-a-test-runs-on) names. Without it, the host
runs the one system it is. sluice's host process claims no run of a
repository whose policy names, for a system this lists, an operating
system and architecture the host isn't, and says so in its log.

### `[signing]`

The signer this host signs its results as, `signer`, one of the
policy's [`[signers]`](#signersname-who-may-sign-results), and the path
of its SSH private key, `key`, whose public half the policy lists.
sluice refuses a key file anyone but its owner may read, as it does
`[forge] key`. A host with no `[signing]` records no result on a branch
with signers, and says so on every run. Make the key
with `ssh-keygen -t ed25519 -f ~/.config/sluice/signing -N ""`.

### `[peers]`

How long a branch on a remote stays with the host that runs its queue, and how
long a host may be away before its claims lapse. Both matter between hosts of one drive
that syncs. The same
for every branch the host serves, and never a branch's: a policy that
sets either is refused.

| key | meaning |
|---|---|
| `lease` | How long this host waits, having not seen the host that runs a branch's queue connected to the store, before it takes the queue over. It counts by its own clock, never by the time another host wrote, and the count begins again when this host itself connects again. The default is `"5m"`. |
| `alive` | How long a host may be away from the store before its claims lapse. `sluice host` stays connected to the drive's store while it runs, however long a round or a release takes. A claim on a run lapses once its host has not been connected for this long, and another host runs it. It must be shorter than `lease`. The default is `"2m"`. |
| `name` | What this host is called among the hosts that share a queue: as the one that runs a branch's queue, and on the runs it claims. The default is the host's own name. On a drive that syncs it must be the name that this computer attached under, because the cloud refuses any other; `sluice status` then gives the setting to write. Where two hosts share a name, attach one again under a name of its own. |

### `[deliveries]`

How long an outcome the host's rounds decide is owed to the worktree or
pull request that submitted it before it shows as expired. An outcome
stays owed, and every `sluice inbox` in its worktree hands it over
again, until its agent confirms it with `sluice confirm <key>`. Past
`expire_after` it is still owed: `sluice inbox` says it has expired,
and `sluice status <branch>` lists it under its worktree, for the
operator to confirm with `sluice confirm <key> --as operator` where the
worktree is gone. The span is fixed by the host whose round decides the
outcome.

| key | meaning |
|---|---|
| `expire_after` | A duration such as `"168h"`, `"72h"` or `"90m"`, at least a second. The default is `"168h"`, a week. A value that is no such duration is refused, naming `[deliveries] expire_after`. |

### `[daemon]`

Whether the host's service manager, launchd or systemd, keeps
[`sluice daemon`](/reference/commands/#sluice-daemon) running
for the user who runs sluice. Where it does, no sluice command starts
the host process of its own. A command that finds no host process
answering fails at once, and says that the service manager runs
`sluice daemon`, naming the socket, this setting and the host
process's log. Where it does not, the first command that changes
something starts the host process. A read, such as `sluice status`,
starts none in either case: where none answers, it says so and exits
`3`.

Before you restart the service, run
[`sluice drain`](/reference/commands/#sluice-drain), so the restart ends no
test. A `sluice exec` or `sluice preview` that waits for room as the service
stops says so once, waits up to three minutes for the next host process,
and asks it the same. Where no service manager keeps the daemon, such a
command fails as the host process stops, and starts none.

sluice's own nix-darwin and NixOS modules set `managed = true` where
the host sets `services.sluice.daemon.enable`. A host that keeps
`sluice daemon` running under a service of its own sets it here.

| key | meaning |
|---|---|
| `managed` | `true` where the host's service manager keeps `sluice daemon` running. The default is `false`. A value that is no boolean is refused, naming `[daemon] managed`. |

### `[telemetry]`

Whether sluice sends its telemetry, where, as what, which signals and
how much of a failure. sluice sends OTLP over HTTP, protobuf, to a
collector, as the [telemetry reference](/reference/telemetry/)
describes. A host with no `[telemetry]` sends nothing unless a command
asks. sluice's host process takes a change of the table up by handing
its repositories to a fresh host process it starts itself, as
[the host's config](#the-hosts-config-configsluiceconfigtoml) says.

```toml
[telemetry]
send = true
collector = "http://localhost:4318"
logs = "tail"
logs_tail_bytes = 4096

[telemetry.attributes]
"deployment.environment" = "prod"
```

| key | meaning |
|---|---|
| `send` | Whether sluice sends its telemetry, `true` or `false`. The default is `false`: sluice sends nothing. `true` needs a `collector`. |
| `collector` | The collector sluice sends to, an `http://` address: a host, a port and at most a path, such as `"http://localhost:4318"`. sluice sends to its `/v1/traces`, `/v1/metrics` and `/v1/logs`. Name a receiver on the host, which forwards over TLS: sluice sends plain HTTP, and refuses an `https://` address. A table with `send = true` names one. Unset, the table sends nothing, and a command's own `--otel` sends where `OTEL_EXPORTER_OTLP_ENDPOINT` says, else to `http://localhost:4318`. |
| `service` | The service sluice reports as, its `service.name`. The default is `"sluice"`. |
| `traces` | Whether sluice sends traces, `true` or `false`. The default is `true`. |
| `metrics` | Whether sluice sends metrics, `true` or `false`. The default is `true`. |
| `logs` | How much of a failed check's output sluice sends as logs. `"off"` sends no logs at all. `"summary"` sends which task failed and where its output is kept, never the output. `"tail"` sends the output's end, scrubbed of what reads as a secret. The default is `"summary"`. |
| `logs_tail_bytes` | At `logs = "tail"`, the most of a failed check's output sluice sends, in bytes, from 1 to 65536. The default is 8192. |
| `attributes` | More resource attributes on everything sluice sends, each a string, such as `"deployment.environment" = "prod"`. The default is none. |

Everything sluice sends carries `service.name`, `service.version`, the
release, and `host.name`, the host's own name. An `attributes` entry
`host.name` names the host in its place.

sluice refuses to start on a `[telemetry]` it cannot read, naming the
table and the key: a key it does not know, a `collector` that is no
`http://` address or names no host, `send = true` with no `collector`,
or an empty `service`. It refuses a
`logs` other than `off`, `summary` or `tail`, and a `logs_tail_bytes`
below 1 or above 65536. It refuses an attribute with no name, and one
named `service.name` or `service.version`, which `service` and the
release name. A sluice too old to know `[telemetry]` refuses the file, as it
refuses any table it does not know.

A command's own choice holds for that command alone, over the table.
`--otel` or `SLUICE_OTEL=1` sends where `send` is unset or `false`, and
`--otel=false` or `SLUICE_OTEL=0` sends nothing where `send = true`.
`--otel-service-name`, `--otel-logs` and `--otel-logs-limit` choose
`service`, `logs` and `logs_tail_bytes` the same way, as do
`SLUICE_OTEL_SERVICE_NAME`, `SLUICE_OTEL_LOGS` and
`SLUICE_OTEL_LOGS_LIMIT`. sluice holds a limit above 65536 to 65536.

OpenTelemetry's variables only turn telemetry or a signal off, or name
the collector where the table names none:

- `OTEL_SDK_DISABLED=true` turns telemetry off, and
  `OTEL_TRACES_EXPORTER`, `OTEL_METRICS_EXPORTER` or
  `OTEL_LOGS_EXPORTER` at `none` turns that signal off. None of them
  turns on a signal the table turns off.
- Where the table names a `collector`, sluice reads none of the caller's
  `OTEL_EXPORTER_OTLP_*`: a session's endpoint, headers and protocol
  never take sluice's telemetry. A table names none only where it does
  not send, and there, for a command's own `--otel`, they name the
  collector, its headers and its protocol.
- Where the host has a `[telemetry]`, sluice reads neither
  `OTEL_RESOURCE_ATTRIBUTES` nor `OTEL_SERVICE_NAME`.

A host with no `[telemetry]` reads the environment as a command is given
it, `OTEL_EXPORTER_OTLP_*`, `OTEL_RESOURCE_ATTRIBUTES` and
`OTEL_SERVICE_NAME` among it.

### `[[caches]]`

The caches the host keeps for every build on it: a compile server's
cache, or the task runner's cache shared by every worktree. Every run
sluice starts on the host is given them, under any executor: a
submission's run, an agent's `sluice exec` and a preview's command
alike. An agent's shell and a run on the host then reach the same
caches.

```toml
[[caches]]                       # a compile server's cache
dir = "~/.cache/sccache"
socket = "~/.cache/sccache/server.sock"
env = { RUSTC_WRAPPER = "sccache", SCCACHE_DIR = "/Users/me/.cache/sccache", SCCACHE_SERVER_UDS = "/Users/me/.cache/sccache/server.sock" }

[[caches]]                       # moon's shared worktree cache
dir = "~/.moon/cache/shared"
env = { MOON_CACHE_SHARED_WORKTREE_CACHE = "true", MOON_EXPERIMENT_CAS_OUTPUTS_CACHE = "true" }
```

| key | meaning |
|---|---|
| `dir` | The directory the cache keeps, outside every checkout: an absolute path, or one under `~/`. A sandboxed run may write it. |
| `socket` | The socket of the cache's server, where it has one, written the same way. A sandboxed run may connect to it whatever the policy's `network` says, and to [no other server's](#a-servers-socket): name here the socket of any server on the host that sandboxed tests need. |
| `env` | The variables the cache's clients read, each a string. Every run gets them exactly as written: sluice expands nothing in them, so write the same values into the agents' shells. |

A repository's policy declares no cache. The caches are the host's, and
every repository on the host shares them. A run that holds a test the
policy marks [`cold`](#tests-how-tests-run) gets none of them.

sluice starts, ends and locks nothing of a cache, and names no cache's
tool. You run a cache's server, as you run the container engine. When
the server is down, a run goes on without it, and what the run's tools
do then is theirs.

sluice refuses to start when a cache has no `dir`, a key it does not
know, a `dir` or `socket` that is neither absolute nor under `~/`, or an
`env` value that is not a string. It names the cache by its place among
the `[[caches]]`, and the key. It refuses a variable it sets for every
run itself: `PATH`, `HOME`, `USER`, `LOGNAME`, `SHELL`, `TMPDIR`,
`LANG`, `TERM`, `PROTO_HOME`, `MOON_HOME`,
`MOON_BUILTIN_REGISTRY_NAMESPACE`, `PROTO_BUILTIN_REGISTRY_NAMESPACE`,
`NIX_CONFIG`, `DEVENV_CORES`, `DEVENV_MAX_JOBS`, `LC_*` and `SLUICE_*`. It
refuses one variable set by two caches.

A shared cache lies outside every checkout, so one checkout never
writes another's. sluice refuses a run whose checkout is a cache's
`dir`, lies inside one or holds one, before anything of the run starts.

Share moon's cache through moon's own shared worktree setting, as
above. moon then shares what it built among every worktree on the host,
and keeps each worktree's run report and task states in the worktree,
where sluice reads them. Where it keeps what it shares is moon's to
say: in the base checkout's `.moon/cache` when the repository has a
base checkout holding `.moon`, otherwise in `cache/shared` under moon's
home, `MOON_HOME` or `~/.moon`. moon's home is the one moon's command
sees in a run, with `[tests] toolchain` sourced: a toolchain that sets
`MOON_HOME` moves it. A sandboxed run may write where moon keeps it,
wherever the repository moves moon's home and whatever `dir` says, and
sluice reads there the manifest by which a host proves a task's key.
The cache's `dir` need not name it.

What a signed run hands over was made in its own checkout. On a branch whose
results are signed, a run with a check that declares `outputs` has moon's
shared worktree setting off, `cache.unstable_sharedWorktreeCache` in
`.moon/workspace.yml` and `MOON_CACHE_SHARED_WORKTREE_CACHE` alike, whatever
the toolchain and `[[caches]]` say. moon keeps the run's archives, manifests
and blobs in that checkout's `.moon/cache`, where a folder stands in for
each link to a shared one. Every check of such a run, and every task they
depend on, runs in it.

`MOON_CACHE_DIR` moves nothing of moon's. moon 2.6.1 reads no such
variable: it sets it for the tasks it runs, naming the workspace's own
cache.

### `[clones]`

The folder that holds the host's one clone of each repository, and
whether sluice keeps those copies fresh while no command fetches them.
sluice fetches a repository only when a command needs what its remote
holds, such as a submission or a landing. A copy that no command fetched
grows old: the overview's `copies` gives how old. A host whose people
read the copies with no network, or want them fresh, turns on the
refresh.

```toml
[clones]
root = "~/.local/share/boomdrive/repositories"
refresh = true
refresh_interval = "5m"
```

| key | meaning |
|---|---|
| `root` | The folder of the host's clones, each a bare repository at `<root>/<owner>/<name>/<name>.git`: an absolute path, or `~` or a path under `~/`, read at the home. flume host's `[host] clones` takes the same value, so one value names both. The default is none. Any other value is refused, naming `[clones] root`. |
| `refresh` | `true` to fetch each clone under `root` once in each `refresh_interval`. The default is `false`: sluice fetches no clone on a schedule. `true` with no `root` is refused, naming both keys. |
| `refresh_interval` | How often the refresh fetches each clone, a duration such as `"5m"` or `"10m"`, a minute at least. The default is `"5m"`. A shorter one, or one that is no duration, is refused, naming `[clones] refresh_interval` and `1m`. |

`root` is also where sluice finds each repository that the host's drives
register. On a host attached to a drive, an account's `host.toml` lists
the drive's repositories. sluice's host process serves each one whose
clone under `root` has sluice, as it serves a repository you ran a
command in. It finds the clone by the repository's name in any case, or
by an earlier name where the repository was renamed and no clone has the
new one. No setting lists the repositories to serve. The host process
looks again when a `host.toml` or `[clones]` changes, and each minute,
so a clone made later is served with nothing to restart. Where the
drives register a repository and `root` isn't set, the host process
serves none of them, and its log says so once, naming `[clones] root`.

At the start of each interval, the refresh lists the clones under the
root and spreads its fetches across the interval, so no two start
together. With four clones and an interval of four minutes, it fetches
one each minute. Each fetch is the one a command makes, of every branch
and of sluice's refs, through the one fetch each repository has. A
command that asks while it runs, or within ten seconds of its start,
gets its answer, and a refused fetch holds back the next for the wait
after a refusal. The refresh passes over a clone that a command fetched
within the interval, and fetches it in the next. A clone it can't open
is said once in the host process's log, and the next clone is fetched
on time. The refresh makes no clone, and passes over anything under the
root that is no bare repository at that path.

The refresh runs while sluice's host process runs, and keeps no host
process running of its own: one that is no daemon still ends once it's
idle. A host that turns the refresh on keeps
[`sluice daemon`](/reference/commands/#sluice-daemon) running
under its service manager, as [`[daemon]`](#daemon) says. The host
process takes a change of `[clones]` up with nothing to restart, and
counts the next interval from it. sluice's nix-darwin and NixOS modules
write the table from `services.sluice.settings.clones`, each key unset
unless the host sets it.

### `[conflicts]`

Whether sluice tells each worktree with work, before it submits, that its
head no longer merges with its branch. The check is on unless the host
turns it off. With it off, a conflict shows only when the submission's
combination is formed.

```toml
[conflicts]
early_check = true
early_check_interval = "5m"
```

| key | meaning |
|---|---|
| `early_check` | Whether to check each worktree with work once in each `early_check_interval`. The default is `true`. `false` turns the check off: sluice checks no worktree, and fetches nothing for it. |
| `early_check_interval` | How often the check runs, a duration such as `"5m"` or `"15m"`, a minute at least. The default is `"5m"`. A shorter one, or one that is no duration, is refused, naming `[conflicts] early_check_interval` and `1m`. |

The check reads the worktrees sluice holds: each one that ran
[`sluice exec <branch>`](/reference/commands/#sluice-exec), against
the branch it named, until `sluice release` releases it, as
[Worktrees sluice holds](/reference/commands/#worktrees-sluice-holds)
says. Of those, it checks each whose folder is there and whose head has a
commit the branch lacks, as this host's copy holds the branch. A worktree
that never ran `sluice exec` isn't checked.

The check passes over a worktree whose head is the head of a branch that
follows a base, as this host's copy holds that branch: a bolt's own
worktree, for one. sluice's
[take of each landing on the base](/reference/commands/#sluice-branch)
into that branch checks it already. That worktree gets no finding, and
sluice fetches nothing for it. Once it commits on top of that head, the
next interval checks it.

At each interval, sluice fetches each branch it checks against once, the
fetch a submission's would be. So a host that sets nothing fetches each
branch that a held worktree with work is checked against, once in each
`early_check_interval`. It passes over a branch a command fetched
within the interval, and a branch in this host's own refs needs no fetch. It then merges
each worktree's head onto the branch as fetched, as a combination is
formed, and keeps whether it merges and, where it doesn't, the files in
conflict and the branch's commits that changed each of them, newest
first and ten at most. `sluice status --json`'s `worktrees[]` and
`sluice overview --json`'s `sessions[]` give it as the worktree's
`base_check`, and `sluice status` says on the worktree's line that it no
longer merges with its branch, naming the files and the commits. A watch prints a new
finding. Each check replaces the last, and a release removes it.

The check changes nothing: it writes no ref, no commit and nothing of
any branch's state, submits nothing and runs nothing in the worktree.
It decides no submission either. A submit still forms its own
combination after its own fetch, and finds a conflict there whatever the
check said.

Like the refresh of [`[clones]`](#clones), the check runs while sluice's
host process runs and keeps none running of its own, so a host that
leaves it on keeps `sluice daemon` running under its service manager. The
host process takes a change of `[conflicts]` up with nothing to restart.
sluice's nix-darwin and NixOS modules write the table from
`services.sluice.settings.conflicts`, each key unset unless the host sets
it.

### `[credentials]`

No test on the host reaches what is on
[sluice's own list](#what-no-test-may-reach). This table adds to them.

| key | values | meaning |
|---|---|---|
| `deny` | a list of paths | Files and folders that no test reaches either, each an absolute path or one under `~/`, which is closed in [each home](#what-no-test-may-reach). Unset, none. |

A folder in `deny` closes the unix sockets in it too, under any executor.
So a tool of yours that takes orders on a socket in its state folder is
kept from the tests of every repository on the host by one line in the
host's own file, with no change in any repository:

```toml
[credentials]
deny = ["~/.local/state/acme-keeper"]
```

Name the folder, not the socket. On Linux, sluice covers what is there as a
run starts, so the folder has to exist by then. A socket named by its own path
is covered there only until its server removes it and binds it again: a test
under the open executor that is still running then reaches the new one. No
test can use a tool whose socket is there.

Each `[[credentials.give]]` gives one repository's tests a credential
that was made for them:

| key | values | meaning |
|---|---|---|
| `repository` | a path | The repository's folder, or its bare repository. Its tests alone get the variable. |
| `file` | a path | The credential's file. sluice never reads it. |
| `variable` | a name | The variable that gives those tests the file's path. |

Give only a credential that reads, such as a registry's read-only token.
The file isn't kept from other repositories' tests, which can read it as
they can any other file of the host.

sluice refuses a `deny` that holds the whole home. It refuses a `file`
that lies in its own list or in `deny`, or that holds anything on them, so
nothing here opens one. Both are judged in the account's home as well as in
sluice's own, and sluice's host process does not start with settings that it
refuses. It refuses a `variable` that sluice or a
[`[[caches]]`](#caches) sets. A run is refused
too, with the same reason, where the home of the command that asks for it is
what a `deny` holds, or where the given `file` is kept in that home.

### `[aws]`

How this host reaches AWS, to start the builds of a
[CodeBuild pool](#codebuild-a-pool-in-your-aws-account). A host without this
table starts none, and leaves those runs to other pools and hosts.

```toml
[aws]
profile = "acme-builds"
```

| key | meaning |
|---|---|
| `profile` | A profile of `~/.aws/config`. Where unset, sluice uses the machine's own identity, as an EC2 instance has one. It never reads `AWS_PROFILE`. |

The profile needs one right: to take the pool's role `acme-pool-starter`.
Don't name an administrator's profile here. It could change the pool itself.

## Environment

| variable | set by | meaning |
|---|---|---|
| `SLUICE_AGENT` | the agent | The agent's name, recorded on its submissions and shown in `sluice status`. |
| `SLUICE_CHECKOUT` | sluice, for a run | The absolute path of the checkout under test. |
| `SLUICE_TMP` | sluice, for a run | A scratch directory of the run's own, for sockets, pid files and data directories, so parallel checkouts never collide. It is in a directory of the user's own under `/tmp` ([state](/reference/state/)). Its path is one length for every checkout of every repository on the host: 45 bytes on macOS for user 501, 38 on Linux for user 1000. A socket a tool keeps a few folders down fits under the 104 bytes macOS allows: `$SLUICE_TMP/x/sessions/work/x-client.sock` is 75. An agent's worktree keeps one across its runs, until the host empties `/tmp`, as it may when it restarts. The next run makes it again, empty, so keep nothing there the tests can't make again. A container sees a folder under it only where the container engine's machine shares `/tmp` with the host, as [`docker`](#executor-what-the-tests-may-touch) says. |
| `SLUICE_RUN_STATE` | sluice, for a run | Where the host's `XDG_STATE_HOME` is, set only where it isn't `~/.local/state`, so git's branch protection in a run finds sluice's host process. A test that sets its own `XDG_STATE_HOME` or `HOME` isn't affected. |
| `SLUICE_RUN_DOOR` | sluice, for a sandboxed run | Where git's branch protection in the run asks sluice's host process: the host's common socket and the run's own, joined by `:`. A test that starts a host process of its own isn't affected. |
| `SLUICE_PLACE` | sluice, for a run | A short name of the checkout's own, for labelling what the tests start, so the release command finds it. |
| `SLUICE_PORT_<NAME>` | sluice, for a run | The port given for each name in `[checkout] ports`, upper-cased, `-` written `_`. |
| `SLUICE_NAME_<NAME>` | sluice, for a preview | The preview's name for each port: one DNS label, unique among the repository's previews, for a proxy to route to the port. |
| `SLUICE_BRANCH` | sluice, for a preview | The branch the preview was asked for through. |
| `SLUICE_REVISION` | sluice, for a preview | The full revision the preview holds. |
| `SLUICE_PREVIEW` | sluice, for a preview | The preview's id. Every process its command starts inherits it, and [the release](/guides/previews/) ends each that still has it. |
| `SLUICE_RUN_ID` | sluice, for a run on macOS | An id of the run's own; a preview has `SLUICE_PREVIEW` instead. Every process its command starts inherits it, and [the release](/guides/worktrees/#what-ends-with-a-release-and-what-stays) ends each that still has it. |
| `SLUICE_JOBS` | sluice, for a run | The cores the run may use: the cores sluice may use, `[runs] cores` where set and else what the host gives it, divided by `[runs] max`, the bound every repository on the host shares, and never less than one. |
| `NIX_CONFIG` | sluice, for a run | `cores` of the run's cores and `max-jobs = 1`, so the builds the run asks the nix daemon for run one at a time on the run's cores. The daemon takes both from any client, trusted or not, so the host's daemon needs no setting for them. A task that passes `--cores` or `--max-jobs` to nix sets its own. |
| `DEVENV_CORES`, `DEVENV_MAX_JOBS` | sluice, for a run | The same for devenv, which sets nix's `cores` and `max-jobs` itself over `NIX_CONFIG`: the run's cores, at most 255, and `1`. |
| each `[[caches]]` `env` | the host's config, for every run | The variables a cache's clients read, exactly as the host's [`[[caches]]`](#caches) declares them: for a submission's run, an agent's `sluice exec` and a preview's command, under any executor. Nothing else of sluice's own environment reaches a run. |
| `SLUICE_OTEL` | the caller, for one command | `1`, `true`, `yes` or `on` turns telemetry on for the command, and `0`, `false`, `no` or `off` turns it off, over the host's [`[telemetry] send`](#telemetry); see [telemetry](/reference/telemetry/). |
| `SLUICE_FORGE_API` | tests | Where the `[forge]` app's API calls go instead of `https://api.github.com`: a fake one. |
