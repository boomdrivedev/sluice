# Spec Delta

## MODIFIED Requirements

### Requirement: A submission whose required checks all run is taken as before

A submission whose worktree lets every required task run in CI, and
whose tree passes the settings check, SHALL be taken as before, whatever
the branch's own revision marks. When moon cannot be asked in the
worktree, the submission SHALL be taken, with a warning saying why the
check could not be made.

#### Scenario: The submission that lets the task run

- **WHEN** `main`'s revision marks `root:integration` with
  `runInCI: false`, and the submission changes `moon.yml` so it runs in
  CI
- **THEN** the submission is taken, and its combination runs
  `root:integration`

#### Scenario: Every required check runs

- **WHEN** no task `main` requires is kept out of CI in the submitting
  worktree
- **THEN** the submission is taken and answered exactly as before

#### Scenario: moon cannot be asked

- **WHEN** the policy's toolchain fails in the submitting worktree
- **THEN** the submission is taken, and the submit's answer warns that
  it could not check which required tasks moon keeps out of CI, with the
  toolchain's error
