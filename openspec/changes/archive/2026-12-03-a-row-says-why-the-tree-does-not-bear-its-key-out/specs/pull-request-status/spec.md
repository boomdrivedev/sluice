## MODIFIED Requirements

### Requirement: The report lays out each check as a row
The report SHALL give one row per required check. A row SHALL hold the
check's result, name and time, and whether it ran, with its executor
and host, or was replayed. It SHALL note attempts, a flaky reading, why
a check could not run, and why the combination's tree does not bear a
failed check's key out, in the check profile's words (C.6, 20). Failed,
flaky and could-not-run rows SHALL come first. Past 20 rows, the rest
SHALL be in a collapsed section.

#### Scenario: The failed row first
- **WHEN** #12 is blamed for `app:test`, and `app:lint` passed
- **THEN** the first row is `app:test` failed, with its time and executor, and `app:lint` follows

#### Scenario: Many checks
- **WHEN** a combination has 45 required checks, all passed
- **THEN** the report shows 20 rows, and the other 25 in a collapsed section

#### Scenario: A key the tree does not bear out
- **WHEN** #12 is blamed on `a:test` under a key whose manifest does not hash to it
- **THEN** `a:test`'s row reads failed, saying `the combination's tree does not bear its key out: a:test: the manifest under its key does not hash to it`, and its check `sluice / a:test` reads failure with those words in its title and its key in its summary (`a_check_whose_key_the_tree_does_not_bear_out_says_why` in `crates/sluice/src/profiles/github/render.rs`)
