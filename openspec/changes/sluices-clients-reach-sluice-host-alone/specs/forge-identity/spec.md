# Spec Delta

## ADDED Requirements

### Requirement: forge check runs in sluice host

`sluice forge check [<branch>]` SHALL send its folder, its branch where named, and `GH_TOKEN` or `GITHUB_TOKEN` from its environment where set, to `sluice host`. `sluice host` SHALL read the branch checked out in the folder where none is named, run the check with the app's token that it keeps, and send the findings. The command SHALL start no git, no `gh` and no credential command. (`one-github-client-per-host@786dccccffe1`, `clients-never-fetch-or-start-a-tool@8aa9c57f19b2`)

#### Scenario: The operator's token from the environment

- **WHEN** `GH_TOKEN` is set, and `sluice forge check main` runs
- **THEN** the checks that read the rulesets as the operator read them with that token, and no `gh` is started

#### Scenario: No operator's token

- **WHEN** neither `GH_TOKEN` nor `GITHUB_TOKEN` is set, and `sluice forge check main` runs
- **THEN** each check that needs the operator's token says so and names `GH_TOKEN`, the other checks run, and no `gh` is started
