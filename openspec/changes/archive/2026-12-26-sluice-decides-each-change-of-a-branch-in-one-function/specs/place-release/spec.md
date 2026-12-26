## MODIFIED Requirements

### Requirement: The overview's document carries a branch's held checkouts

`sluice overview --json` SHALL give each branch `held_checkouts`, every
checkout its state names whose release failed, each with `place`,
`failed`, `tries`, `at`, `stopped` and, on a branch with signers and a
remote, `host`, as `sluice status <branch> --json` lists them. It SHALL
read them from the branch's state alone, so each host's overview shows
them, and SHALL leave the list empty when there are none (123, 26, 61).

#### Scenario: A held checkout in the document

- **WHEN** `main`'s checkout `sluice/try/main/48` has had its release
  fail four times with `usage: scripts/preview up` and is tried no more
- **THEN** `sluice overview --json` lists under `main` a
  `held_checkouts` entry with `place` `sluice/try/main/48`, `tries` 4,
  `stopped` true and `failed` ending `usage: scripts/preview up`

#### Scenario: Another host's overview

- **WHEN** `main` has signers and a remote, host `deneb` holds
  `sluice/try/main/48`, and the overview is read on host `vega`
- **THEN** `vega`'s document lists the same entry with `host` `deneb`

#### Scenario: Nothing held

- **WHEN** no release of `main` has failed
- **THEN** `main`'s `held_checkouts` is an empty list

### Requirement: A pool's job releases its checkout before it ends

`sluice job run` SHALL keep the checkout it made for the job's own
steps, naming it in `--checkout`'s file, or, stopped, release it at
once. `sluice job release` SHALL release it after the repository's own
steps, on every pool, whatever they came to, by the release the policy
names, freeing its ports and scratch. A release that fails SHALL be said
in its output, exiting 1, and decide nothing of the run's outcome
(core.10; record 0016; 123).

#### Scenario: A run that passed

- **WHEN** `sluice job run --event <event> --checkout <file>` keeps its
  run's report
- **THEN** the checkout stands with its ports and scratch held, its
  release has not run, and `<file>` names it
  (`job_run_keeps_its_checkout_for_the_jobs_own_steps` in
  `crates/sluice/tests/in_process/cli.rs`)

#### Scenario: The release after the repository's own steps

- **WHEN** `sluice job release --checkout <file>` runs after that run,
  and `main`'s policy names a release command
- **THEN** the release command has run in the checkout, the checkout is
  gone, its ports and scratch are free and `<file>` is gone; and where
  the release fails, it is said in the output, the report stands, and
  the command exits 1 (`job_release_releases_the_kept_checkout` in
  `crates/sluice/tests/in_process/cli.rs`)

#### Scenario: Nothing kept

- **WHEN** `sluice job release --checkout <file>` runs where `<file>`
  does not exist
- **THEN** it releases nothing, says so and exits 0
  (`job_release_with_nothing_kept_releases_nothing` in
  `crates/sluice/tests/in_process/cli.rs`)

#### Scenario: A job stopped while its run goes

- **WHEN** `sluice job run` is stopped while its run's checks run
- **THEN** it ends the run's process group, runs the release, says it
  kept no report, writes no `--checkout` file, and exits
  (`job_run_stopped_releases_its_checkout` in
  `crates/sluice/tests/in_process/cli.rs`)

#### Scenario: The templates release last

- **WHEN** `sluice init actions` writes its workflows
- **THEN** each run job's last lines are its `# sluice:` lines, after
  its one step, sluice's action, whose post step frees the checkout
  after every other step of the job, and the workflows name no step of
  their own after the repository's
  (`each_run_job_leaves_room_for_the_repositorys_own_steps` in
  `crates/sluice/src/profiles/github/workflows.rs`)

## REMOVED Requirements

### Requirement: A reused machine's next job starts with nothing of an earlier job's running

**Reason**: No pool that starts jobs reuses a machine: GitHub makes one
for each job.

**Migration**: A pool of hosts releases each checkout as any host does.
