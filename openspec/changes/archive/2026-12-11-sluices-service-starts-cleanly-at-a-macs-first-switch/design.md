# Design

## Context

See proposal.md, Why. The order that causes it is nix-darwin's, in its
`system.activationScripts.script` at the revision the flake locks
(`ff0e21a4`):

1. The script sets `systemConfig` to the system it activates.
2. `etc` links `/etc/static` and `/etc/profiles/per-user/<user>`.
3. `userLaunchd` copies each changed user agent's plist and loads it.
   An agent with `RunAtLoad` starts here.
4. `postActivation` runs, sluice's link and hand-over among it.
5. The script links `/run/current-system` to `$systemConfig`. No step
   of a module runs after this.

sluice's agent runs `/run/current-system/sw/bin/sluice daemon`, and the
activation runs `/run/current-system/sw/bin/sluice hand-over`. Each runs
before step 5, so each runs the former system's sluice. At a first
switch there is none. The agent's line names no package on purpose: a
new package then changes no plist, nix-darwin reloads no agent, and the
daemon's runs are not ended (sluice-host-owns-its-workers, D5). This
design keeps that.

The NixOS module is not affected. Its user's activation runs after the
system's activation has linked `/run/current-system`.

## Goals / Non-Goals

**Goals:**

- At a first switch, the agent's first start runs `sluice daemon` once
  the switch has put sluice in place. launchd records no failed start,
  and the daemon's log holds no error.
- The activation's hand-over runs the sluice of the system that the
  switch activates, on every switch.
- The plist and the activation's text stay the same for every package.

**Non-Goals:**

- A start of the agent from the activation. launchd starts it at load,
  and the line waits.
- A change to `sluice hand-over` or to `sluice daemon`. Each already does
  what this design needs: a hand-over that no host process answers says
  nothing and starts none (`the_host_process_hands_over`).

## Decisions

D1 and D2 are the decision
`sluices-agent-on-a-mac-starts-once-the-switch-has-put-sluice-in-place@9f30f71b601e`,
proposed to Boom.

### D1. The agent's line waits until its program is in place

The line waits for the store as before. Then, where its program is not
in place, it says one line and checks again once a second until it is.
Then it runs `exec <program> daemon`. With the module's package, the line
is:

```sh
/bin/wait4path /nix/store && if ! [ -x /run/current-system/sw/bin/sluice ]; then echo 'sluice daemon: waiting for /run/current-system/sw/bin/sluice, which a switch puts in place'; until [ -x /run/current-system/sw/bin/sluice ]; do sleep 1; done; fi && exec /run/current-system/sw/bin/sluice daemon
```

With no package, the check is `command -v sluice >/dev/null`, the line
says `sluice daemon: waiting for sluice on the PATH`, and it runs
`exec sluice daemon`. The module builds both from one check and one
phrase. `sleep` is found on the agent's `PATH`, which holds `/bin`.

The line's one message goes to the daemon's log, since the agent sends
its output there. It tells a reader why the agent runs and no daemon
answers yet. Each check is a shell builtin, and the wait costs one
`sleep` a second only while the program is absent. The daemon starts
within about a second of step 5.

The wait also covers a login before the boot's `activate-system` job has
linked `/run/current-system` again.

Not taken:

- `/bin/wait4path /run/current-system/sw/bin/sluice`. `wait4path` checks
  its path again only when a file system is mounted. A link that the
  switch moves mounts nothing, so it would wait until the next mount.
- launchd's `KeepAlive` `PathState` or `WatchPaths`. With `PathState`,
  the job is kept alive only while the path exists, which changes what
  `KeepAlive` promises. launchd does not say how it watches a path that
  is reached through a link that changes. A shell check can be tested
  in the repository; launchd's watch cannot.
- The package's store path, as Flume's agent runs. A new package then
  changes the plist, and nix-darwin's reload ends the daemon's runs.
- The primary user's profile: the package in
  `users.users.<user>.packages`, and the agent running
  `/etc/profiles/per-user/<user>/bin/sluice`, which step 2 links before
  step 3. It needs no wait, but the module would add a file under
  `/etc`, which `sluices-flake-module-writes-the-hosts-own-settings-alone@546d3a54bf3e`
  forbids. It also moves sluice out of the system profile, where the
  module and the site say it is, and off the `PATH` of the Mac's other
  users. Flume's, timber's and Boomdrive's modules each install into the
  system profile. sluice would be the one that does not.
- The line as it was, with launchd's throttle starting it again thirty
  seconds later. That is the failed start that this change ends.

### D2. The activation hands over to `$systemConfig/sw/bin/sluice`

With the module's package, the activation's line runs
`"$systemConfig/sw/bin/sluice" hand-over`, double-quoted so that the
activation's shell expands it, as alice with the same `HOME` and `PATH`
as before and `|| true` after it. `systemConfig` is the variable of step
1. `postActivation` runs in the same script, so the path is the new
system's `sw/bin/sluice`, in the store before the activation starts. The
text holds no store path, so the activation's text is the same for every
package. `sluice hand-over` resolves its own executable through links,
so the daemon starts afresh as the new package's store path.

On a first switch the agent is still waiting at step 4, so no host
process answers, and the hand-over says nothing. On a later switch the
daemon of the former sluice starts afresh as the new one, keeping its
runs.

With no package, the line runs the `sluice` that its `PATH` finds, as
before. The host installs that sluice in its own way, and the module
does not know where.

Not taken:

- `${config.system.path}/bin/sluice` or `${cfg.package}/bin/sluice`.
  Each runs the same program, but names a store path, so the
  activation's text changes with each package.
- A step after step 5. nix-darwin has none.

### D3. The family's agents each run a program that is in place

Flume's module runs `flume host` from its package's store path.
Boomdrive's set replaces that line with its signed copy of flume, which
it makes in `extraActivation`, before step 3. Boomdrive's cache servers
run store paths. Each of those programs is in place when nix-darwin
loads its agent. sluice's agent is the one agent of the family that runs
a path that the switch puts in place later. It does that so that a new
package changes no agent. With D1, sluice's agent also starts only once
its program is in place, and no other tool changes. The hand-over is
sluice's alone: Flume's host process is reloaded with its agent and
keeps no runs.

### D4. The tests

`nix/tests/darwin.nix` holds the line's text and the activation's line
for each case. It also holds that the whole activation sets
`systemConfig` before the hand-over's line, so a change in nix-darwin's
script fails a case here.

The wait itself is run in `nix/tests/agent.sh`, beside
`nix/tests/activate.sh`. `nix/check.sh test` evaluates the two lines,
with the package and with none, from new attributes of
`nix/tests/default.nix`, into scratch files, and runs `agent.sh` with
them. Each case runs a line by `sh -c` in a scratch folder. It replaces
`/bin/wait4path /nix/store` with `true`, since Linux has no
`wait4path`, and the program's path with a scratch link. The program is
a stand-in script that writes its arguments to a file. The cases:

- The program in place: the stand-in runs with `daemon` at once, and the
  line says nothing.
- A first switch: the scratch link names a folder with no program, then
  is moved to one with it. Before the move, the line still runs, has
  said its one line, and has run nothing. Within two seconds after the
  move, the stand-in has run with `daemon`, and the line exits with the
  stand-in's status.
- No package: the `PATH` holds no `sluice`, then a folder of it gets
  one. The line runs it with `daemon`.

Not taken: the cases in `activate.sh`. That file runs `activate.sh`'s
commands; the agent's line is the module's text, evaluated by Nix.

## Risks / Trade-offs

- [A switch that fails before step 5 leaves an agent waiting] → The log
  names what it waits for, and the next switch that completes puts sluice
  in place. Before, the agent failed again every thirty seconds in that
  case.
- [A host with no package whose `PATH` never finds `sluice` waits
  without end] → The log says once that it waits for sluice on the
  `PATH`. Before, it said that `sluice` was not found every thirty
  seconds.
- [The former system had sluice with the daemon off, and the daemon is
  turned on] → The agent starts the former sluice at once at step 3. The
  hand-over at step 4 moves it to the new one, but only where it already
  answers. Otherwise the next command of the new sluice has it hand
  over, as every newer command does.
- [The wait checks once a second] → It does so only while its program is
  absent, which is the length of one switch.

## Migration Plan

The switch that takes this change changes the agent's line, so
nix-darwin reloads the agent once. The daemon ends with its runs, as a
reload always ended it. The reloaded agent finds the former sluice still
in place and starts it, and the activation's hand-over then moves it to
the new sluice. Later switches change no plist. A switch back to an
earlier sluice reloads the agent once again.
