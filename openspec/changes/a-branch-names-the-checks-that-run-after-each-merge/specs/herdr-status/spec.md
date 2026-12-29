# Spec Delta

## ADDED Requirements

### Requirement: The popup shows what failed after a merge

The popup and the dashboard SHALL show under a branch's heading, headed FAILED AFTER
A MERGE, each check in `after_merge.failed` of that branch: its name, the short
commit it failed at and why, and beneath it the command that gives its log. A
branch with such a check SHALL be shown with nothing queued. No row SHALL run a
check.

#### Scenario: A failed check

- **WHEN** the overview gives `main` a failure of `#e2e` at `4f1c9ae`, whose `why` is `app:e2e failed`
- **THEN** under `main`'s heading the popup shows FAILED AFTER A MERGE, then `✗ #e2e at 4f1c9ae · app:e2e failed`, then `sluice status main has its log`

#### Scenario: An idle branch

- **WHEN** `main` has nothing queued, no recent event and such a failure
- **THEN** the popup shows `main` with that row

#### Scenario: Nothing failed

- **WHEN** `after_merge.failed` is empty, or an older sluice gives no `after_merge`
- **THEN** the popup shows no FAILED AFTER A MERGE heading, and draws as before
