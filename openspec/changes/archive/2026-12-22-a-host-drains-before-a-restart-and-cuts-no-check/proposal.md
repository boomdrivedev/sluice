# Proposal

## Why

A check that sluice runs is a child of sluice's host process, and ends
when that process ends. On 2026-12-20 a restart of sluice's service
ended a check that was under way, and its work was lost. sluice hands
over to a new version with no such loss, but a machine's restart or a
changed service setting stops the service, and nobody can first ask
sluice to let its checks finish.

## What Changes

- **`sluice drain` closes a host to new checks and waits for those that
  run.** sluice starts no more checks on the host, and lets each check
  that already runs go to its end. The command names each check it still
  waits for, and says when none is left. It has no time limit and ends no
  check. Ctrl-C stops the waiting alone, and the host stays drained.
  `--no-wait` closes the host, names what runs and returns. `--json` is
  for scripts.
- **`sluice undrain` opens the host again.** So does the host's restart:
  a host process that starts after a stop takes checks.
- **Work asked for meanwhile waits.** A submission, a `sluice exec` and a
  `sluice preview` are taken as ever, say once that the host is drained,
  and start when the host opens. None is refused. Agents keep working.
- **A waiting check survives the service's restart.** Where the service
  manager keeps `sluice daemon` running, a `sluice exec` or `sluice
  preview` whose run has not started waits for the next host process and
  asks it again. Today it fails when the service stops.
- **A drained host stays drained through a hand-over.** A new version
  takes over with no wait for a drain, and keeps a drained host drained.
  So does `sluice daemon` taking the place of a drained host process, and
  the end of an idle one.
- **Other hosts and pools may take the work.** A drained host shows no
  free room, so a check it cannot start may run on another host or in a
  pool of the branch.
- `sluice overview` and `sluice status` say that a host is drained.
- The site and the Claude Code plugin's skills say when to drain a host.

## Capabilities

### New Capabilities

- `host-drain`: closing a host to new checks, waiting for those that run,
  opening it again, and what keeps or ends the drained state.

### Modified Capabilities

- `run-bound`: a check waiting for room says that the host is drained.
- `exec-checks`: the host line says that the host is drained.
- `host-clients`: a check that waits when the service stops asks the next
  host process.

## Out of scope

- Draining by sluice's nix-darwin and NixOS modules at a switch. A deploy
  runs `sluice drain` itself before it restarts the service. No later
  change is planned for it.
- A time limit on the wait, or a drain that ends checks. The rule
  `a-drained-host-starts-no-run-and-cuts-none@f8d464d8bf22` allows
  neither. `sluice host --stop` stays the way to stop sluice on purpose.
- Work that is no check: `sluice equip`, a release command, a landing.
  sluice does it as before on a drained host, and the drain does not wait
  for it.
- A preview that is up. It stays up, and the drain names it beside the
  checks.

## Impact

- `crates/sluice/src/host_process/` (`room.rs`, `mod.rs`, `protocol.rs`,
  `commands.rs`, `client.rs`, and a new `drain.rs`),
  `crates/sluice/src/lib.rs`, `main.rs`, `overview.rs` and
  `profiles/checks.rs`.
- `crates/sluice-seams/src/lib.rs` (`HostRoom`),
  `crates/sluice-core/src/step.rs` and `overview.rs`: the room a drained
  host shows.
- Tests in those crates and in
  `crates/sluice/tests/end_to_end/resident.rs`.
- `site/src/content/docs/reference/commands.md`, `configuration.md` and
  `state.md`; `plugins/sluice/skills/using-sluice` and
  `setting-up-sluice`.
- No new dependency and no change of a policy or a host's settings.
