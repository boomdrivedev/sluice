## MODIFIED Requirements

### Requirement: A landing reads its verdict from signed results
Before a landing is pushed, the lead SHALL read the combination's result
again from the signed run records, and SHALL land it only when that
reading passes; a verdict written in the branch's state alone SHALL
never land a submission. A combination that does not pass the reading
SHALL read failed, blaming its newest submission once, and SHALL never
be run again for it. The reading SHALL read a result's system as the
round's verdict reads it: a result that names no system as on the
lead's own system, so that a pass the round counted for a replay counts
for the landing too.

#### Scenario: A forged verdict in the state
- **WHEN** a host writes a passing verdict for a combination into `main`'s state with no signed results behind it
- **THEN** the lead reads the combination's checks as missing, does not land it, and blames its newest submission once, running nothing again (`a_verdict_the_state_alone_holds_lands_nothing` in `crates/sluice-conformance/tests/peers.rs`)

#### Scenario: A replay proven by a pass that names no system
- **WHEN** a combination's run on `macos-arm64` replays `a:test`, and the only trusted pass for its key names no system
- **THEN** a lead on `macos-arm64` reads `a:test` as passed and lands the combination, and a lead on `linux-x64` reads it as a replay that no trusted pass proves
  (`a_landing_reads_a_pass_naming_no_system_as_the_round_does` in
  `crates/sluice-core/src/step.rs`)
