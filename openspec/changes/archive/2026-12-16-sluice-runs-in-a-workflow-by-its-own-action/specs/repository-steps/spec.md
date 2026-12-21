## MODIFIED Requirements

### Requirement: Each run job and run build leaves room for the repository's own steps

The run jobs of `sluice.yml` and `sluice-pr.yml`, and each run project's
buildspec in the template `sluice init codebuild` writes, SHALL carry two
`# sluice:` lines after the checks and before the checkout's release,
between which the repository writes its own steps or commands. sluice
SHALL write nothing between them and name no tool there (timber 135).

#### Scenario: The workflows

- **WHEN** `sluice init actions` writes `sluice.yml` and `sluice-pr.yml`
- **THEN** each `checks` job holds `# sluice: your own steps, after the
  checks, in $SLUICE_CHECKOUT` and `# sluice: end of your own steps`,
  with nothing between, after its one step, `boomdrivedev/sluice-action@v1`,
  whose post step frees the checkout after them, and as the job's last
  lines
  (`each_run_job_leaves_room_for_the_repositorys_own_steps` in
  `crates/sluice/src/profiles/github/workflows.rs`)

#### Scenario: The buildspec

- **WHEN** `sluice init codebuild --systems linux-x64` writes its
  template
- **THEN** the run project's buildspec holds `# sluice: your own
  commands, after the checks, in $SLUICE_CHECKOUT` and `# sluice: end of
  your own commands`, with nothing between, among its `post_build`
  phase's commands after the one that exports `SLUICE_CHECKOUT`, and its
  `finally` block runs `sluice job release`
  (`each_run_build_leaves_room_for_the_repositorys_own_commands` in
  `crates/sluice/src/profiles/codebuild/template.rs`)

### Requirement: Setting up keeps the repository's own steps

`sluice init actions` and `sluice init codebuild` SHALL read a file that
differs from what they write only between its `# sluice:` lines as
written, and leave it. `--force` SHALL write sluice's file with each
room's lines carried over, a workflow's by its job and a template's by
its system, saying a room of a system it no longer writes. A run job
that an earlier sluice named `run` SHALL be carried as the job `checks`,
with its `packages: write`.

#### Scenario: A workflow with the repository's own steps

- **WHEN** `.github/workflows/sluice.yml` is as this sluice writes it
  but for two steps of the repository's between the run job's
  `# sluice:` lines
- **THEN** `sluice init actions` says it is as sluice writes it, with
  the repository's own steps, leaves it, and exits 0
  (`init_actions_keeps_the_repositorys_own_steps` in
  `crates/sluice/tests/cli.rs`)

#### Scenario: A workflow an earlier release wrote

- **WHEN** `sluice.yml` and `sluice-pr.yml` are as an earlier sluice
  wrote them, each with a run job named `run` that installs Nix and
  sluice and holds steps of the repository's between its `# sluice:`
  lines, `sluice.yml`'s with `packages: write`, and `sluice init actions
  --force` runs
- **THEN** each workflow written is as this sluice writes it, with
  those steps between its `checks` job's `# sluice:` lines, and
  `sluice.yml`'s `checks` job keeps `packages: write`
  (`init_actions_keeps_the_repositorys_own_steps` in
  `crates/sluice/tests/cli.rs`)

#### Scenario: A template with the repository's own commands

- **WHEN** `.config/sluice-codebuild.yml` holds commands of the
  repository's between the `# sluice:` lines of `linux-x64`'s run
  project, and `sluice init codebuild --systems linux-x64,linux-arm64
  --force` runs
- **THEN** `linux-x64`'s run project holds those commands between its
  lines, and `linux-arm64`'s holds none
  (`init_codebuild_keeps_the_repositorys_own_commands` in
  `crates/sluice/tests/cli.rs`)
