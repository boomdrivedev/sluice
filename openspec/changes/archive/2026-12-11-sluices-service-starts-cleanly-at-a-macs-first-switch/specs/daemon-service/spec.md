## MODIFIED Requirements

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
