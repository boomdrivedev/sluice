# Spec Delta

## MODIFIED Requirements

### Requirement: A branch's table names its required checks with require

A `[branches."<pattern>"]` table SHALL name the checks that must pass
before work lands on its branches with `require`, a list of checks as
the task runner names them. A table with no `require` SHALL require no
check. A check that the work's own policy drops, and that no task of its
tree gives, asks for no result.

#### Scenario: Two checks on main

- **WHEN** `.config/sluice.toml` holds `[branches.main]` with
  `require = ["#check-static", "headwater:check"]`
- **THEN** a combination on `main` lands only once both checks pass, as
  a branch whose table listed them under `required` did

#### Scenario: The line of a check

- **WHEN** a submission to `main` is refused for a check that `require`
  lists on line 12
- **THEN** the refusal names line 12 of `.config/sluice.toml`

#### Scenario: A check leaves with its task

- **WHEN** `main` requires `a:test` and `old:test`, and a submission
  removes `old:test` from `require` and from the task runner
- **THEN** it lands once `a:test` passes
