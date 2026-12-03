## ADDED Requirements

### Requirement: The report says why the tree does not bear a check's key out

The report SHALL list a required check failed under a key the
combination's tree does not bear out as failed, with that key and the
check profile's words for why, as the blamed submission's record keeps
them (C.6, 20). No other check SHALL carry such words.

#### Scenario: A key the tree does not bear out

- **WHEN** a submission is blamed on `a:test` under a key whose manifest does not hash to it
- **THEN** the report lists `a:test` failed with its key, and with the check profile's words `a:test: the manifest under its key does not hash to it`, and no other check with words of its own (`the_report_says_why_the_tree_does_not_bear_a_key_out` in `crates/sluice-conformance/tests/unkept_proof.rs`)
