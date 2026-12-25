# Spec Delta

## ADDED Requirements

### Requirement: The lead passes over what waits to try a branch again

While a pool waits to try a branch again on a system, the lead SHALL
start no job of it for the branch's runs on that system, and SHALL give
such a run to the next pool in the policy's order that may take it.
While a host waits, the lead SHALL count none of that host's room for
those runs, so a pool may take them at once
(`a-pool-gets-a-run-only-when-no-live-host-has-room@2ae0b07cff0f`).

#### Scenario: A second pool

- **WHEN** the policy lists `[pools.forge]` and then `[pools.github]`,
  each with a runner for `linux-x64`, and `forge` waits on `linux-x64`
- **THEN** the lead starts the open run on `linux-x64` on `github`

#### Scenario: One pool alone

- **WHEN** `forge` is the one pool that runs `linux-x64`, it waits, and
  no host may take the run
- **THEN** the run stays open, and the lead starts it on `forge` at the
  first round after the wait

#### Scenario: A host with room that waits

- **WHEN** the box, which has room, could not start a run on `linux-x64`
  and waits, and `forge` runs `linux-x64`
- **THEN** the lead starts the run on `forge` at its next round, without
  the wait of the pool's usual start
