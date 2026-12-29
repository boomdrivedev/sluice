# Spec Delta

## ADDED Requirements

### Requirement: A branch that names no push is warned where the default branch names one

Where the policy at the default branch names a push and that of the branch
that a submission goes to names none, `sluice submit` SHALL take the
submission with a warning. The warning SHALL name the branch's
`.config/sluice.toml`, and say that a pass of a check that makes files
there answers nothing on the default branch.

#### Scenario: A bolt cut before the line

- **WHEN** `main`'s policy names `[cache] push`, `bolt/x`'s names none, and
  work is submitted to `bolt/x`
- **THEN** the submission is taken, and the warning names `[cache] push`
  and `bolt/x`'s `.config/sluice.toml`

#### Scenario: Both name it

- **WHEN** both policies name a push
- **THEN** no warning is said
