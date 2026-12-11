# Proposal

## Why

On a Mac's first switch to a system with `services.sluice.daemon.enable`,
sluice's launchd agent fails its first start. nix-darwin loads its user
agents, and runs `postActivation`, before it links `/run/current-system`
to the new system, which is the last step of every activation. The
agent runs at load, and its line runs
`/run/current-system/sw/bin/sluice`, which is not there yet: the start
exits 127, the log says the program is not found, and launchd starts the
agent again thirty seconds later (`ThrottleInterval`). The activation's
`sluice hand-over` runs the same path, so the switch also prints that
the program is not found. On a later switch the same order makes the
hand-over run the former system's sluice, so the daemon is not handed
to the new one.

The service manager starts each resident
(`the-service-manager-starts-each-resident@9df5246047d7`). On a Mac it
must start sluice's once the switch has put sluice in place, with no
failed start.

## What Changes

- **The agent waits for its program.** The agent's line waits until its
  program is in place, and only then runs `sluice daemon`. With the
  module's package, it waits for `/run/current-system/sw/bin/sluice`.
  With no package, it waits until its `PATH` finds `sluice`. When the
  program is not there at first, the line says once in the daemon's log
  what it waits for. The line still names no package, so a new package
  changes no agent.
- **The activation hands over to the new system's sluice.** With the
  module's package, the activation runs `sluice hand-over` from
  `$systemConfig/sw/bin/sluice`, the system profile of the system that
  the switch activates, in place of `/run/current-system/sw/bin/sluice`.
  On a first switch no host process answers it, so it says nothing. On a
  later switch, a daemon of the former sluice starts afresh as the new
  one and keeps its runs.
- The site's configuration reference says that the agent waits for the
  switch to put sluice in place, and that a new package is a hand-over,
  not a restart.
- The decision is proposed to Boom as
  `sluices-agent-on-a-mac-starts-once-the-switch-has-put-sluice-in-place@9f30f71b601e`.

## Capabilities

### New Capabilities

None.

### Modified Capabilities

- `daemon-service`: on nix-darwin, the agent waits until its program is
  in place before it runs `sluice daemon`, and the activation's
  hand-over runs the sluice of the system that the switch activates.

## Out of scope

- The NixOS module. Its user's activation runs after the system's
  activation links `/run/current-system`, so its unit and its `keep`
  step already find the new sluice.
- The activation's hand-over with no package. It runs the `sluice` that
  its `PATH` finds, as before: the host installs that sluice in its own
  way, and the module does not know where.
- Flume's and Boomdrive's launchd agents. Each runs a program that is in
  place when nix-darwin loads it: a store path, or Boomdrive's signed
  copy, made before the agents load. No change waits on this one.
- A reload of the agent ends the daemon's runs. The switch that takes
  this change reloads the agent once, since its line changes.

## Impact

- `nix/modules/darwin.nix`: the agent's line and the activation's
  hand-over line, and the module's comment.
- `nix/tests/darwin.nix`: the cases "The daemon on nix-darwin", "The
  daemon with no package" and "A new package changes no agent".
- `site/src/content/docs/reference/configuration.md`: the paragraph on
  `services.sluice.daemon.enable`.
