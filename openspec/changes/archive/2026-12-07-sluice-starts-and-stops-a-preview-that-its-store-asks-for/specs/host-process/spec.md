## MODIFIED Requirements

### Requirement: The host process ends once nothing is in play and nothing follows it

The host process SHALL end once no repository it holds has work in play and nothing follows it, unless it is a daemon or a `host.toml` attaches it to a drive. Work in play is a submission queued or under test, a checkout to release or a preview to drop. A follower is a watch, a wait or a `sluice run`. A run waiting for room or holding it from its count to its start keeps it too. It SHALL end at its next tick once its state folder is gone. A command that meets it ending SHALL start another (135).

#### Scenario: The queue empties

- **WHEN** the one submission queued on a host lands, and nothing
  follows the host process
- **THEN** the host process has ended within two ticks of the landing

#### Scenario: A watch keeps it

- **WHEN** `sluice overview --json --watch` runs in a repository with
  nothing queued
- **THEN** the host process runs for as long as the watch does, and ends
  within two ticks of the watch's end

#### Scenario: The state folder is removed

- **WHEN** a host process runs with work in play and its state folder is
  deleted
- **THEN** it has ended within two ticks, and its socket is gone

#### Scenario: A daemon's queues empty

- **WHEN** the one submission queued on a host whose host process is
  `sluice daemon` lands, and nothing follows it
- **THEN** the daemon still runs three ticks after the landing
  (`an_idle_daemon_keeps_running` in `crates/sluice/tests/host_process.rs`)

#### Scenario: An attached host's queues empty

- **WHEN** the one submission queued on a host whose account's `host.toml` names the drive `d1` lands, and nothing follows the host process, which is no daemon
- **THEN** the host process still runs three ticks after the landing, and ends within two ticks once that `host.toml` is removed
