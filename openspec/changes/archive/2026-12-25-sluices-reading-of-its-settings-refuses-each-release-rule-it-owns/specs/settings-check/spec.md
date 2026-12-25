# Spec Delta

## MODIFIED Requirements

### Requirement: A pool's workflow can take a run

The settings check SHALL read, in the tree, the workflow that each
GitHub pool of its policy names. It SHALL fail a tree where that file is
missing, is not YAML, or lacks what sluice needs to start a run in it
and find the run's result: the inputs sluice sends and no other required
one, the claim in the run's title, a step of sluice's action, and the
sign job by its name.

#### Scenario: An input is removed

- **WHEN** a submission removes the input `combination` from the
  workflow that `[pools.forge]` names
- **THEN** its combination fails the settings check, naming that
  workflow's path, `[pools.forge]` and `combination`

#### Scenario: The workflow is missing

- **WHEN** a submission names a workflow in `[pools.forge]` that the
  tree does not hold
- **THEN** its combination fails the settings check, naming the path and
  `[pools.forge]`

#### Scenario: The repository's own steps

- **WHEN** a workflow holds steps of the repository's own between its
  two `# sluice:` lines, none of which runs a check, and names sluice's
  action by the full hash that `[pools.forge]` names as `action`
- **THEN** the settings check does not fail it for either

## REMOVED Requirements

### Requirement: Each workflow sluice writes can be read

**Reason**: The settings check now reads every workflow of the tree, and
holds the two that sluice writes to what `sluice init actions` writes.
**Migration**: See "Each workflow of a tree can be read" and "The pool's
two workflows are what sluice init actions writes".

## ADDED Requirements

### Requirement: Each workflow of a tree can be read

The settings check SHALL read each file in `.github/workflows` whose
name ends in `.yml` or `.yaml`, and SHALL fail a tree where one is not
YAML, naming the file and the line it breaks at. It SHALL read no folder
below that one, since GitHub runs no workflow from there.

#### Scenario: A workflow that no longer parses

- **WHEN** a submission breaks the YAML of
  `.github/workflows/sluice-pr.yml`
- **THEN** its combination fails the settings check, naming that file
  and the line the YAML breaks at

#### Scenario: A workflow sluice does not write

- **WHEN** a submission breaks the YAML of `.github/workflows/docs.yml`,
  which no pool names
- **THEN** its combination fails the settings check, naming that file
  and the line, since sluice cannot tell whether it runs a check

#### Scenario: Another file beside the workflows

- **WHEN** `.github/workflows` holds `README.md` and a folder `old` with
  a broken `ci.yml`
- **THEN** the settings check does not fail the tree for either

### Requirement: The pool's two workflows are what sluice init actions writes

Where a GitHub pool of a tree's policy names
`.github/workflows/sluice.yml`, the settings check SHALL fail a tree
where that file or `sluice-pr.yml` is missing, or differs from what
`sluice init actions` writes from that policy. The repository's own
steps between the two `# sluice:` lines, and `packages: write` in the
`checks` job, SHALL not count as a difference.

#### Scenario: A line changed by hand

- **WHEN** a submission changes `runs-on` of `sluice.yml`'s `sign` job
- **THEN** its combination fails the settings check, naming
  `.github/workflows/sluice.yml`, the line, what it holds, what sluice
  writes there, `sluice init actions --force`, and the rule
  `sluice-runs-in-a-workflow-by-its-own-action`

#### Scenario: A step outside the room

- **WHEN** a submission adds a step to the `sign` job, or moves one of
  its own above the first `# sluice:` line
- **THEN** its combination fails the settings check, naming the first
  line that differs

#### Scenario: A line that leaves the room

- **WHEN** the lines between the `# sluice:` lines end with
  `environment: production` at the job's own indentation
- **THEN** its combination fails the settings check, naming that line as
  leaving the `checks` job's steps

#### Scenario: Runners that no longer match

- **WHEN** a submission adds `linux-arm64` to `[pools.forge] runners`
  and leaves `sluice-pr.yml` as it was
- **THEN** its combination fails the settings check, naming
  `sluice-pr.yml` and the line of its runners

#### Scenario: The action at another commit

- **WHEN** `sluice.yml` names sluice's action at a commit and
  `[pools.forge]` names no `action`
- **THEN** its combination fails the settings check, naming the line,
  that commit and `boomdrivedev/sluice-action@v1`

#### Scenario: Steps of the repository's own

- **WHEN** both files are as `sluice init actions` writes them but for a
  push step between `sluice.yml`'s `# sluice:` lines and the `checks`
  job's `packages: write`
- **THEN** the settings check does not fail the tree

### Requirement: A workflow of sluice's name with no pool is held to the same form

Where no GitHub pool names `.github/workflows/sluice.yml`, and the tree
holds `sluice.yml` or `sluice-pr.yml` there naming sluice's action, the
settings check SHALL hold that file to what `sluice init actions` writes
for the tree. A file of either name that does not name the action is not
sluice's, and SHALL not be held to it.

#### Scenario: A pool removed and its workflow left

- **WHEN** a submission removes `[pools.forge]` and leaves a
  `sluice-pr.yml` that names sluice's action and was changed by hand
- **THEN** its combination fails the settings check, naming that file
  and the line that differs

#### Scenario: Another tool's file

- **WHEN** a tree with no pool holds a `sluice.yml` that does not name
  sluice's action and runs no check
- **THEN** the settings check does not fail it

### Requirement: No workflow runs a check by steps of its own

The settings check SHALL fail a tree where a step of a job in
`.github/workflows` runs a check by a command or an action of its own,
naming the file, the job, the step, the command and the rule
`a-workflow-runs-the-repositorys-tasks-with-the-tools-the-tree-pins`.
The steps between the `# sluice:` lines SHALL count too. The site's
guide SHALL list the commands and the actions that it knows.

#### Scenario: The task runner in a job

- **WHEN** a submission adds `.github/workflows/ci.yml`, whose job
  `test` runs `moon run app:test`
- **THEN** its combination fails the settings check, naming the file,
  `jobs.test.steps[0]` and `moon run`

#### Scenario: A test by its own command

- **WHEN** a job's step runs the lines `set -eu` and
  `cargo test --workspace`
- **THEN** its combination fails the settings check, naming the step and
  `cargo test`

#### Scenario: A command behind a shell

- **WHEN** a step runs `devenv shell -- moon ci`
- **THEN** its combination fails the settings check, naming `moon ci`

#### Scenario: The policy's one command

- **WHEN** a policy names the command runner with `sh run-tests.sh`, and
  a workflow's step runs `sh run-tests.sh`
- **THEN** its combination fails the settings check, naming the step and
  that command

#### Scenario: A check among the repository's own steps

- **WHEN** a step between `sluice.yml`'s `# sluice:` lines runs
  `moon run app:lint`
- **THEN** its combination fails the settings check, naming the step and
  `moon run`

#### Scenario: Words that run nothing

- **WHEN** a step runs `echo "moon run app:test"` below the comment
  `# cargo test`, and another runs `npm install eslint`
- **THEN** the settings check does not fail the tree for either

#### Scenario: A job that builds a package

- **WHEN** a job runs `nix build .#app`
- **THEN** the settings check does not fail the tree for it

### Requirement: A gate trusts the signer of each pool its checks are sent to

On a branch whose state is on its remote, the settings check SHALL fail
a tree where `[runs_on]` names a pool for a check that the gate requires
and the gate's `trust` does not list the pool's signer. A list of
`"hosts"` names no pool of hosts. The refusal SHALL name the gate,
`trust`, the pool, its signer, the check and the rule
`a-run-counts-only-through-a-signer-the-gate-trusts`.

#### Scenario: A pool's signer left out

- **WHEN** `[runs_on]` gives `"cli:dist-*" = ["forge"]`, `bolt/*` requires
  `cli:dist-x86_64-linux`, and its `trust` lists `sessions` alone
- **THEN** the combination fails the settings check, naming the gate
  `bolt/*`, `trust`, the pool `forge` and `cli:dist-x86_64-linux`

#### Scenario: A pool that the gate sends nothing to

- **WHEN** a gate trusts its hosts alone, its checks run on their
  system, and no `[runs_on]` entry of its checks names the policy's pool
- **THEN** the settings check does not fail the tree, since sluice
  starts no run of that branch in a pool it does not trust

#### Scenario: A pool of hosts beside the branch's own

- **WHEN** a policy names the pool of hosts `farm`, `[runs_on]` gives
  `"#check-fast" = ["hosts"]`, and `main` requires `#check-fast` and
  trusts its own hosts' signer alone
- **THEN** the settings check does not fail the tree for `farm`

### Requirement: A signer the gate trusts can give each required check

On a branch whose state is on its remote, the settings check SHALL fail
a tree where a check that the gate requires could pass, on a system it
must pass on, only by a signer that the gate does not trust, or by none.
Such a signer is one of hosts, those of a pool of hosts among them, or of
a pool with a runner of the system, that may claim the system, where
`[runs_on]` lets the check run.

#### Scenario: A signed branch that trusts no one

- **WHEN** a submission names `[signers]` for the first time, and
  `main`, whose state is on its remote, requires `#suite` and has no
  `trust`
- **THEN** its combination fails the settings check, naming the gate
  `main`, `trust`, `#suite` and the signers that the policy names

#### Scenario: A system no trusted signer claims

- **WHEN** `main` requires `cli:dist` on `linux-x64`, trusts `sessions`,
  whose `systems` are `["macos-arm64"]`, and the pool with a runner for
  `linux-x64` signs as `forge`, which `main` does not trust
- **THEN** its combination fails the settings check, naming `cli:dist`,
  `linux-x64` and `forge`

#### Scenario: A gate that requires nothing

- **WHEN** a signed branch has no `trust` and no `require`
- **THEN** the settings check does not fail the tree for it

#### Scenario: State each host keeps

- **WHEN** a policy names no `[signers]`, and its gate's `trust` lists
  `sandbox`
- **THEN** the settings check does not read the gate for a signer

### Requirement: A refusal of a release rule names the rule

A refusal of a rule of a release that sluice owns SHALL name the file,
the entry and the rule, by the name of the rule's claim, wherever the
settings check is reported: the submit, the waiting submit,
`sluice status`, the pull request's report, and their JSON as `rule`.
Any other refusal SHALL name no rule. A pool's job SHALL refuse no tree
by such a rule, since the hosts judge them before it starts.

#### Scenario: At the submit

- **WHEN** a worktree whose `ci.yml` runs `moon run app:test` is
  submitted
- **THEN** the submit exits 2, and the refusal's line ends with
  `(a-workflow-runs-the-repositorys-tasks-with-the-tools-the-tree-pins)`

#### Scenario: As JSON

- **WHEN** the same worktree is submitted with `--json`
- **THEN** its entry of `error.settings` holds `file`, `entry`, `why`
  and `rule`

#### Scenario: Another sluice in the pool's job

- **WHEN** the hosts pass a combination whose `sluice.yml` is as their
  sluice writes it, and the sluice in the pool's job writes a line of it
  otherwise
- **THEN** the job runs the combination's checks

#### Scenario: What mends it

- **WHEN** a submission is refused because `sluice.yml` differs from
  what sluice writes
- **THEN** the words on how to go on name `sluice init actions --force`,
  and speak of no task to add

### Requirement: The settings check judges sluice's own rules alone

The settings check SHALL open `.config/sluice.toml` and the workflows,
and no other file of the tree. It SHALL read no file of timber's policy,
and SHALL refuse no gate for the layers of tests that it requires or
leaves out.

#### Scenario: A gate with one layer

- **WHEN** `main` requires `#check-static` alone, and tasks of the tree
  carry `check-fast`
- **THEN** the settings check does not fail the tree for it

#### Scenario: timber's policy beside sluice's

- **WHEN** a submission leaves `.config/timber.toml` unable to parse
- **THEN** the settings check does not open it and does not fail the
  tree for it
