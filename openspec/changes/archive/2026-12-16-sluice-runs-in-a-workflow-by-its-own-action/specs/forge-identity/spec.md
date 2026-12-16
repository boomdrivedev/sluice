## MODIFIED Requirements

### Requirement: forge check reads a pool on GitHub as sluice init actions sets it up
For a pool on GitHub that the policy names, read whole at the branch's
revision as the host holds it, or at main's for a branch not yet made,
`sluice forge check [<branch>]` SHALL also report whether the pool's
workflow is on the signer's branch as `sluice init actions` would write
it, the app may run workflows, and the pool's signer names that
workflow on that branch, exiting non-zero and naming each that fails.
It SHALL ask for no environment and no key of the app's.

#### Scenario: The workflow and the policy disagree
- **WHEN** `[signers.github]` names `.github/workflows/sluice.yml` on `main` and `main` has no such workflow
- **THEN** `sluice forge check main` exits non-zero and names the workflow and `sluice init actions`, beside the pool's other lines
  (`forge_check_names_a_pools_missing_workflow` in
  `crates/sluice/src/profiles/github/tests.rs`)

#### Scenario: A branch not yet made
- **WHEN** `feature/x` is not made and `main`'s policy puts it on its remote and names a pool on GitHub
- **THEN** `sluice forge check feature/x` names the pool's lines as `main`'s policy names the pool
  (`forge_check_reads_the_pool_the_policy_names` in
  `crates/sluice/tests/profiles/forge.rs`)

#### Scenario: An environment any branch may use
- **WHEN** the repository has an environment named `sluice` with no branch rule, or none, and its pool's workflow, the app's permission and the signer are as `sluice init actions` sets them up
- **THEN** `sluice forge check main` passes the pool, naming no environment
  (`forge_check_asks_for_no_environment` in
  `crates/sluice/src/profiles/github/tests.rs`)
