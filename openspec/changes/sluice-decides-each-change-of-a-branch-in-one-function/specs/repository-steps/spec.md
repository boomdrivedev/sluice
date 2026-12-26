## ADDED Requirements

### Requirement: Each run job leaves room for the repository's own steps

The run jobs of `sluice.yml` and `sluice-pr.yml` SHALL carry two `#
sluice:` lines after the checks and before the checkout's release,
between which the repository writes its own steps. sluice SHALL write
nothing between them and name no tool there (timber 135).

#### Scenario: The workflows

- **WHEN** `sluice init actions` writes `sluice.yml` and `sluice-pr.yml`
- **THEN** each `checks` job holds `# sluice: your own steps, after the
  checks, in $SLUICE_CHECKOUT` and `# sluice: end of your own steps`,
  with nothing between, after its one step,
  `boomdrivedev/sluice-action@v1`, whose post step frees the checkout
  after them, and as the job's last lines
  (`each_run_job_leaves_room_for_the_repositorys_own_steps` in
  `crates/sluice/src/profiles/github/workflows.rs`)

### Requirement: sluice init actions keeps the repository's own steps

`sluice init actions` SHALL read a file that differs from what it writes
only between its `# sluice:` lines as written, and leave it. `--force`
SHALL write sluice's file with the lines of each job's room carried
over. The room of a run job that an earlier sluice named `run` SHALL be
carried to the job `checks`, and none of its permissions.

#### Scenario: A workflow with the repository's own steps

- **WHEN** `.github/workflows/sluice.yml` is as this sluice writes it
  but for two steps of the repository's between the run job's `#
  sluice:` lines
- **THEN** `sluice init actions` says it is as sluice writes it, with
  the repository's own steps, leaves it, and exits 0
  (`init_actions_keeps_the_repositorys_own_steps` in
  `crates/sluice/tests/in_process/cli.rs`)

#### Scenario: A workflow an earlier release wrote

- **WHEN** `sluice.yml` and `sluice-pr.yml` are as an earlier sluice
  wrote them, each with a run job named `run` that installs Nix and
  sluice and holds steps of the repository's between its `# sluice:`
  lines, `sluice.yml`'s with `packages: write`, and `sluice init actions
  --force` runs
- **THEN** each workflow written is as this sluice writes it, with those
  steps between its `checks` job's `# sluice:` lines, and `sluice.yml`'s
  `checks` job has `contents: read` alone
  (`init_actions_keeps_the_repositorys_own_steps` in
  `crates/sluice/tests/in_process/cli.rs`)

### Requirement: A reading of the workflows accepts the repository's own steps

`sluice forge check` SHALL read `sluice.yml` on the signer's branch with
the lines between its `# sluice:` lines taken out, passing one otherwise
as this sluice writes it and saying it holds the repository's own steps
(record 0119).

#### Scenario: A workflow on the signer's branch

- **WHEN** `sluice.yml` on `main` is as this sluice writes it but for a
  step of the repository's between the run job's `# sluice:` lines
- **THEN** `sluice forge check main` passes it, saying it is as sluice
  init actions writes it, with the repository's own steps

### Requirement: The repository's own steps stay inside the run job's steps

Where the lines between a pair of `# sluice:` lines, read as YAML, are
not entries of the run job's steps alone, `sluice init actions` SHALL
leave the file and exit 1, `--force` or not, and `sluice forge check`
SHALL fail it, each naming the line (core.62).

#### Scenario: A line that gives the run job an environment

- **WHEN** the lines between the run job's `# sluice:` lines in
  `sluice.yml` end with `    environment: sluice`
- **THEN** `sluice init actions --force` leaves the workflow, names that
  line as leaving the run job's steps and exits 1, and `sluice forge
  check main` fails naming it
  (`init_actions_refuses_own_steps_that_leave_the_run_job` in
  `crates/sluice/tests/in_process/cli.rs`)

#### Scenario: A string that swallows sluice's lines

- **WHEN** a step between the `# sluice:` lines opens a quoted string
  that closes in a line of sluice's after them
- **THEN** the reading names the line that opened it as leaving its
  place (`a_line_that_leaves_the_room_is_named` in
  `crates/sluice/src/own_steps.rs`)

## MODIFIED Requirements

### Requirement: The repository's own steps run in the checkout the checks ran in

`sluice job run` SHALL name the checkout it kept in the file
`--checkout` gives, and the job SHALL name it to the repository's own
steps as `SLUICE_CHECKOUT`, holding what the checks left, until `sluice
job release` releases it after them (timber 135, 139; 88).

#### Scenario: A kept checkout

- **WHEN** `sluice job run --event <event> --out <dir> --checkout
  <file>` keeps its run's report
- **THEN** `<file>`'s first line is the path of the checkout the run's
  checks ran in, which still holds what they wrote, and its release has
  not run (`job_run_keeps_its_checkout_for_the_jobs_own_steps` in
  `crates/sluice/tests/in_process/cli.rs`)

## REMOVED Requirements

### Requirement: Each run job and run build leaves room for the repository's own steps

**Reason**: It names a build of CodeBuild, which sluice does not have.

**Migration**: "Each run job leaves room for the repository's own steps"
states it for the workflows.

### Requirement: Setting up keeps the repository's own steps

**Reason**: "sluice init actions keeps the repository's own steps"
states it for the one kind of pool that starts jobs, one on GitHub.

**Migration**: Read "sluice init actions keeps the repository's own
steps" in this spec.

### Requirement: A reading of the setup accepts the repository's own steps

**Reason**: "A reading of the workflows accepts the repository's own
steps" states it for the one kind of pool that starts jobs, one on
GitHub.

**Migration**: Read "A reading of the workflows accepts the repository's
own steps" in this spec.

### Requirement: The repository's own steps stay among the run job's steps

**Reason**: "The repository's own steps stay inside the run job's steps"
states it for the one kind of pool that starts jobs, one on GitHub.

**Migration**: Read "The repository's own steps stay inside the run
job's steps" in this spec.
