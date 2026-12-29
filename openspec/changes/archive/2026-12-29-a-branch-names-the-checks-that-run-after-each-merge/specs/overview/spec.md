# Spec Delta

## ADDED Requirements

### Requirement: A branch gives what failed after a merge

In `sluice overview --json`, a branch whose policy names checks that run after a
merge SHALL have `after_merge`, in the form that `sluice status <branch> --json`
gives it. Any other branch SHALL have no `after_merge` field. Without `--json`,
the overview SHALL name under the branch each check that failed after a merge and
stands, with its commit and why.

#### Scenario: A failure that stands

- **WHEN** `#e2e` of `main`'s list failed at `4f1c9ae`, and has passed at no newer commit
- **THEN** `after_merge.failed` of `main` names `#e2e` and that commit, and the overview's text names both under `main`

#### Scenario: No list

- **WHEN** the policy names no check after a merge for `main`
- **THEN** `main` has no `after_merge` field
