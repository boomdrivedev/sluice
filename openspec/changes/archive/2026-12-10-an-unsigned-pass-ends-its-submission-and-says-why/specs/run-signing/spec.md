## MODIFIED Requirements

### Requirement: A landing reads its verdict from signed results
Before a landing is pushed, the lead SHALL read the combination's result
again from the signed run records, and SHALL land it only when that
reading passes; a verdict written in the branch's state alone SHALL
never land a submission. A combination that does not pass the reading
SHALL read failed, blaming its newest submission once, and SHALL never
be run again for it.

#### Scenario: A forged verdict in the state
- **WHEN** a host writes a passing verdict for a combination into `main`'s state with no signed results behind it
- **THEN** the lead reads the combination's checks as missing, does not land it, and blames its newest submission once, running nothing again (`a_verdict_the_state_alone_holds_lands_nothing` in `crates/sluice-conformance/tests/peers.rs`)

## ADDED Requirements

### Requirement: A landing reads a tag through the tasks its own runs named
A check by name SHALL pass a landing's reading through a result for the
combination that a signer the gate trusts signed and the gate counts. A
tag SHALL pass it through such a result for each task that the
combination's own runs named under it. A result of a task those runs
never named, from another test of the same combination, SHALL weigh
nothing.

#### Scenario: A dependency that failed an earlier test of the same combination
- **WHEN** `bolt/x` requires `#gate`, `a:test` depends on `a:install`, which no tag carries, `#1`'s test of a combination fails `a:install` and its fail is signed, and `#2` submits the same head, whose test of the same combination passes `a:install` unnamed and `a:test`
- **THEN** the landing reads `#gate` passed through `a:test`'s signed pass, `#2` lands, and the log holds no `unsigned` line (`a_dependency_that_failed_an_earlier_test_of_the_combination_leaves_its_pass_signed` in `crates/sluice-conformance/tests/unsigned_pass.rs`)
