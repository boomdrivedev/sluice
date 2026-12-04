## ADDED Requirements

### Requirement: A run with no system noted is read as before

On a host where `/run/current-system` is no link, sluice SHALL read
nothing of the host's system, before a run or after one, and every run
SHALL be read as before. A run that noted no system as it began SHALL
read no switch, whatever the link names after it (84; record 0097).

#### Scenario: No Nix system

- **WHEN** a host has no `/run/current-system`, and a test of `main`'s
  combination fails
- **THEN** the fail is recorded under its key and blamed as before
  (`a_host_nix_does_not_manage_reads_nothing_and_blames_as_before`)

#### Scenario: A run that noted no system

- **WHEN** a run that noted no system as it began ends with a failed
  test, and the link names a system after it
- **THEN** no switch is read
  (`a_run_noted_with_no_system_reads_no_switch` in
  `crates/sluice/src/profiles/checks.rs`)

## REMOVED Requirements

### Requirement: A host whose system Nix doesn't manage is read as before

**Reason**: It read a run an older sluice started, which noted no
system, and no host keeps one since every host's reset
(`an-upgrade-of-flume-or-sluice-starts-with-no-state@3df6bbb4825a`).

**Migration**: None. See "A run with no system noted is read as before".
