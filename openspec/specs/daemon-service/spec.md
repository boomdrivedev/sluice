# daemon-service Specification

## Purpose
The service sluice's own nix-darwin and NixOS modules declare to keep
`sluice daemon` running under the host's service manager, off unless the
host turns it on, since a machine runs a daemon by its own choice (135,
137; record 0093 as amended 2026-11-18; rule core.51).

## Requirements

### Requirement: The daemon's service is off unless the host turns it on

Each module SHALL declare `services.sluice.daemon.enable`, false unless
the host sets it. It SHALL be the one option that keeps `sluice daemon`
running, and with it unset the module SHALL add no service. It SHALL
take effect only with `services.sluice.enable` (record 0093 as amended
2026-11-18; rule core.51).

#### Scenario: Unset on nix-darwin

- **WHEN** the nix-darwin system of "The nix-darwin module" enables the
  module and leaves `services.sluice.daemon.enable` unset
- **THEN** `services.sluice.daemon.enable` is false, and
  `launchd.user.agents` names no `sluice` ("The daemon is off unless
  turned on" in `nix/tests/darwin.nix`)

#### Scenario: Unset on NixOS

- **WHEN** the NixOS system of "The NixOS module" enables the module and
  leaves `services.sluice.daemon.enable` unset
- **THEN** `systemd.user.services` names no `sluice`, and alice's
  `linger` is as it was ("The daemon is off unless turned on" in
  `nix/tests/nixos.nix`)

### Requirement: On nix-darwin the daemon is a launchd agent of the primary user

With the daemon on, the nix-darwin module SHALL declare `launchd.user.agents.sluice`. It SHALL run `sluice daemon` once the Nix store is mounted and its program is in place, at load and kept alive, with the user's `HOME` and the profiles' `PATH`. Until then it SHALL wait and say once what it waits for. launchd SHALL end the job's process group when the job ends.

Before: a first switch failed its first start. Now: it waits for sluice. (`the-service-manager-starts-each-resident@9df5246047d7`)

#### Scenario: The agent

- **WHEN** the nix-darwin system enables the module and sets `services.sluice.daemon.enable = true`
- **THEN** `launchd.user.agents.sluice.serviceConfig` runs `/bin/sh -c` with a line that waits for `/nix/store` with `/bin/wait4path`, then waits until `/run/current-system/sw/bin/sluice` is executable, then runs `exec /run/current-system/sw/bin/sluice daemon`, with `RunAtLoad` and `KeepAlive` true, `AbandonProcessGroup` false, `ThrottleInterval` 30, `HOME` `/Users/alice`, and a `PATH` that begins `/etc/profiles/per-user/alice/bin`

#### Scenario: A first switch

- **WHEN** nix-darwin loads the agent at a Mac's first switch, before the switch has put `/run/current-system/sw/bin/sluice` in place
- **THEN** the agent runs no sluice and does not exit, says once in `~/Library/Logs/sluice-daemon.log` that it waits for `/run/current-system/sw/bin/sluice`, and runs `sluice daemon` within two seconds of the switch putting it in place; launchd records no failed start of the agent

#### Scenario: sluice in place

- **WHEN** the agent starts, at a login or a reload, and `/run/current-system/sw/bin/sluice` is in place
- **THEN** it runs `sluice daemon` at once, and says nothing of a wait

### Requirement: On NixOS the daemon is a systemd user unit of the user who runs sluice

With the daemon on, the NixOS module SHALL declare `systemd.user.services.sluice` for `services.sluice.user`, wanted by the default target, and SHALL make that user linger. The unit SHALL run `sluice daemon`, restarted always. Its stop SHALL end every process of the unit.

Before: the unit's stop ended the daemon alone. Now: it ends each process of the unit. (`sluices-runs-end-with-its-host-process@e814b716f3b1`)

#### Scenario: The unit

- **WHEN** the NixOS system enables the module and sets `services.sluice.daemon.enable = true`
- **THEN** `systemd.user.services.sluice` runs `<program> daemon` with `Restart` `always`, `KillMode` `control-group`, `ConditionUser` alice and no start limit, it is wanted by `default.target`, and `users.users.alice.linger` is true

### Requirement: On NixOS a memory kill in the daemon's unit stops nothing

The unit SHALL stop nothing when the kernel's memory killer ends a process in it, and SHALL delegate its cgroup, with the memory controller, to the daemon, which runs in its `host` subgroup and gives each run a cgroup beside it.

Before: one run's memory kill stopped the unit and every run. Now: it ends that run alone.

#### Scenario: The unit's settings

- **WHEN** the NixOS system enables the module and sets `services.sluice.daemon.enable = true`
- **THEN** the unit has `OOMPolicy` `continue`, `Delegate` `memory` and `DelegateSubgroup` `host` ("The daemon on NixOS" in `nix/tests/nixos.nix`)

#### Scenario: A run's memory kill

- **WHEN** the daemon runs in the unit, and the kernel's memory killer ends a process of one of its runs
- **THEN** the unit stays active, and the daemon and its other runs go on (`a_memory_kill_in_a_runs_cgroup_ends_that_run_alone` in `crates/sluice/tests/end_to_end/resident.rs`)

### Requirement: On NixOS the user's activation restarts a changed daemon

The activation of the user who runs sluice SHALL start the service where it does not run. Where the running host process runs another program than the profile's, the activation SHALL ask it to hand over and SHALL NOT restart the unit. It SHALL say a line only where it acted. Another user's activation SHALL do nothing.

Before: the activation restarted the unit, and the runs lost their owner. Now: it asks a hand-over. (`sluices-runs-end-with-its-host-process@e814b716f3b1`)

#### Scenario: Not running

- **WHEN** the activation runs as alice, and the unit has no main process
- **THEN** it starts `sluice.service` without waiting, and says that it started it

#### Scenario: Running another command line

- **WHEN** it runs as alice, and the unit's main process runs another sluice's program
- **THEN** it asks that host process to hand over to the profile's program, restarts nothing, and names the program that ran

#### Scenario: Running the unit's command line

- **WHEN** it runs as alice, and the unit's main process runs the profile's program
- **THEN** it asks nothing and says nothing

#### Scenario: Another user

- **WHEN** it runs as bob
- **THEN** it asks nothing and says nothing

### Requirement: The daemon's service runs the module's sluice

The service SHALL run the system profile's `bin/sluice`, so a new package changes no service. The user's activation SHALL run the `sluice hand-over` of the system that it activates, which has a host process of another sluice start afresh as it. With no package, the service SHALL run the `sluice` that its `PATH` finds, once it finds one.

Before: on nix-darwin the activation ran the former system's sluice. Now: the new system's. (`the-service-manager-starts-each-resident@9df5246047d7`)

#### Scenario: A new package

- **WHEN** a host process of the module's former package runs a combination's checks, and the system is switched to a new package
- **THEN** the service is not restarted, the host process answers with the new version and the same pid, and the checks continue

#### Scenario: No package

- **WHEN** the nix-darwin system sets `services.sluice.package = null` and `services.sluice.daemon.enable = true`
- **THEN** the agent's line waits until its `PATH` finds `sluice`, then runs `exec sluice daemon`, and the activation runs `sluice hand-over` from its `PATH`

#### Scenario: The hand-over on nix-darwin

- **WHEN** the nix-darwin system enables the module with its package and sets `services.sluice.daemon.enable = true`
- **THEN** its activation runs `"$systemConfig/sw/bin/sluice" hand-over` as alice, where `systemConfig` names the system that the activation activates, and the activation's text is the same with another package

#### Scenario: The hand-over at a first switch

- **WHEN** the activation of a Mac's first switch runs its hand-over, and no host process answers
- **THEN** the hand-over says nothing and starts no host process, and the switch prints no line that sluice's program is not found

### Requirement: With the daemon's service on, the settings say that the service manager keeps the daemon

Each module SHALL declare `services.sluice.settings.daemon.managed`, a boolean. Where the host sets `services.sluice.enable` and `services.sluice.daemon.enable`, the module SHALL set it to true, as a default that the host can change (`the-service-manager-starts-each-resident@d0e66e466414`, rule core.51).

Before: the module's file did not say that the service manager keeps `sluice daemon`. Now: it says it with `[daemon] managed`.

#### Scenario: The daemon on

- **WHEN** a system enables the module and sets `services.sluice.daemon.enable = true`
- **THEN** the module's file holds `[daemon]` with `managed = true` ("The daemon says it is managed" in `nix/tests/darwin.nix` and `nix/tests/nixos.nix`)

#### Scenario: The daemon off

- **WHEN** a system enables the module and leaves `services.sluice.daemon.enable` unset
- **THEN** the module's file holds no `[daemon]` table
