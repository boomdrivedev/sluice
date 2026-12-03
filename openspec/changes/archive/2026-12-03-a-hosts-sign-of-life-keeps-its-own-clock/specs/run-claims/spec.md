## ADDED Requirements

### Requirement: A host's sign of life keeps its own clock
`sluice host` SHALL rewrite a host's sign of life on a clock of its own,
at most half the host's sign-of-life bound apart, while the repository
has work in play, whatever a round or a release takes. It SHALL write
it as the host's last round wrote it, with its room and its time read
afresh, one write at a time, so no host lapses a claim of a live host
(`a-claim-lapses-only-when-its-holder-shows-no-sign-of-life`).

#### Scenario: A long release or round
- **WHEN** host A holds a claim on a run of `main`, its sign-of-life
  bound is two minutes, and its pass waits ten minutes on a release or
  a round
- **THEN** `sluice host` on A rewrites `refs/sluice/hosts/A` once a
  minute meanwhile, as A's last round wrote it, and no host lapses A's
  claim (`a_long_pass_keeps_the_hosts_sign_of_life_on_its_own_clock` in
  `crates/sluice/src/host_process/tasks.rs`;
  `a_claim_holds_while_its_holder_shows_its_sign_of_life_between_rounds`
  in `crates/sluice-conformance/tests/run_life.rs`)

#### Scenario: A binding let go
- **WHEN** the repository has no work in play, and `sluice host` lets
  its binding go
- **THEN** it rewrites no sign of life for it on its own clock
  (`a_long_pass_keeps_the_hosts_sign_of_life_on_its_own_clock`)
