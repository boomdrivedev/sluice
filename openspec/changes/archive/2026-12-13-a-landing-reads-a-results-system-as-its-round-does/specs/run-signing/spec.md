## ADDED Requirements

### Requirement: A landing reads a result's system as its round does
A landing's reading of the signed run records SHALL read a result's
system as the round's verdict reads it: a result that names no system
as on the lead's own system. A pass the round counted for a replay
SHALL count for the landing too.
(`a-landing-reads-its-verdict-again-from-the-signed-runs@cdb88f15118b`,
`a-replay-counts-only-through-a-trusted-pass-for-its-key@36c75975cce1`)

#### Scenario: A replay proven by a pass that names no system
- **WHEN** a combination's run on `macos-arm64` replays `a:test`, and the only trusted pass for its key names no system
- **THEN** a lead on `macos-arm64` reads `a:test` as passed and lands the combination, and a lead on `linux-x64` reads it as a replay that no trusted pass proves
  (`a_landing_reads_a_pass_naming_no_system_as_the_round_does` in
  `crates/sluice-core/src/step.rs`)
