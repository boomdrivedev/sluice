# Spec Delta

## MODIFIED Requirements

### Requirement: sluice daemon is the host process kept running

`sluice daemon` SHALL run as its user's sluice host process, in the
foreground, moving every repository its index names or the host's drives
register as the host process does. It SHALL never end because no queue
has work in play or nothing follows it. It SHALL end only when it is
stopped, when its state folder is gone, or when it cannot take the
host's place. sluice SHALL work as before with no daemon running (135,
137; rule core.31).

#### Scenario: Idle, it keeps running

- **WHEN** `sluice daemon` runs on a host with nothing queued in any
  repository and nothing following it, for three ticks
- **THEN** it still runs, and the host process that answers at the
  socket has the daemon's pid
  (`an_idle_daemon_keeps_running` in `crates/sluice/tests/host_process.rs`)

#### Scenario: A submission to an idle daemon

- **WHEN** `sluice daemon` runs idle, and `sluice submit main --no-wait`
  runs in a repository whose `main` holds a policy
- **THEN** the daemon lands the submission, and no other host process
  starts
  (`a_daemon_lands_a_submission_with_no_other_host_process` in
  `crates/sluice/tests/host_process.rs`)

### Requirement: A daemon moves what other machines submit

A daemon SHALL move work in play that another machine writes to the
records of a repository its index names or the host's drives register, a
branch whose records are on its remote among it, with no command run on
the daemon's machine (129, 137).

#### Scenario: A gate box lands another machine's submission

- **WHEN** a branch's records are on its remote, its policy's signers
  name the daemon's host, the daemon's host runs `sluice daemon` and no
  other command, and another host submits to the branch
- **THEN** the daemon's host tests and lands the submission
  (`a_daemon_lands_what_another_host_submits` in
  `crates/sluice/tests/peers.rs`)
