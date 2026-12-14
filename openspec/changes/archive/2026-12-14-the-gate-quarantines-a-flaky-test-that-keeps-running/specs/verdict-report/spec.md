# Spec Delta

## ADDED Requirements

### Requirement: A check that passed over quarantined failures says so

The report SHALL list a required check whose failed result the gate read
as a pass, its failed tests each quarantined, as passed, with its key,
the result's fail and each quarantined test that failed. `sluice wait`
and `sluice status <n>` SHALL say `passed: <task> (quarantined:
<test>, ...)` of it, and `--json` SHALL give the tests as `quarantined`
on the check.

#### Scenario: One quarantined test failed

- **WHEN** a combination's `app:test` failed with `app::cli::a_refund_is_refused`, a quarantined test, its only failed test
- **THEN** `sluice status <n>` says `passed: app:test (quarantined: app::cli::a_refund_is_refused)`, and its `--json` gives the check passed with `quarantined` holding that test

### Requirement: A verdict that could not read the list says so

Where a required check failed on a branch whose policy has a
`[quarantine]` table, and the round could not read the list, `sluice
wait` and `sluice status <n>` SHALL say `quarantine list not read:
<why>`, and `--json` SHALL give it as `quarantine_unread`.

#### Scenario: The store cannot be read

- **WHEN** `app:test` fails on `main`, whose policy has `[quarantine]`, and the store that keeps the list cannot be read
- **THEN** `sluice status <n>` says `failed: app:test` and `quarantine list not read:` with why
