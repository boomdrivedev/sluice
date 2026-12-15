## MODIFIED Requirements

### Requirement: sluice host asks a remote only for an act

sluice host SHALL ask a repository's remote only for an act: a submit,
a refresh, `sluice step`'s round, and a round that forms a combination,
lands or settles a landing, reads a verdict whose runs ended, waits on a
run another host or system holds, or lacks a head or a combination it
uses. No tick, backstop, wait, watch, look, forecast or read SHALL ask
it (`sluice-host-alone-fetches-and-only-when-an-act-asks@8b34f363a28c`).

#### Scenario: Ten minutes under load

- **WHEN** `main` is on a remote with one submission under test in a run
  this host holds and one queued behind it, a watch and a wait follow
  the repository, another branch's records cannot be read, and for ten
  minutes a file event comes every 100 milliseconds, and a read, a status
  and a forecast every second
- **THEN** the remote is asked nothing, and once the run ends, the round
  that lands asks it
  (`under_load_a_repository_asks_its_remote_only_for_an_act` in
  `crates/sluice/src/host_process/tasks.rs`)
