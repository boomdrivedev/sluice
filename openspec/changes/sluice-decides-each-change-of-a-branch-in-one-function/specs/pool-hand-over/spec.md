## Purpose

Brings the signed result of a pool's run to the host that leads the
branch through a registry, with no job that both runs code of the branch
and holds a credential that writes.

## ADDED Requirements

### Requirement: A run in a pool that starts jobs is two jobs

A pool that starts a job for each run SHALL start two. The run job SHALL
run the checks and get its inputs in the call that starts it. It SHALL
hold no key, signing identity, app's key or credential that writes, and
SHALL neither read nor write the branch's record. One job SHALL never
both run the checks and sign
(`a-pools-run-hands-over-through-the-drives-registry@002bfd75f72e`).

#### Scenario: The start

- **WHEN** the lead starts a run on a `github` pool
- **THEN** the call holds the run, its combination, its checks, its
  system and its claim, and the run job reads no record

#### Scenario: What a check can read

- **WHEN** a check in the run job reads its environment and its files
- **THEN** it finds no key and no credential that writes

### Requirement: The run job hands over an artifact of its run

The run job SHALL hand its report and the files that its run left to the
sign job as one artifact of their workflow run. The artifact SHALL end
after one day.

#### Scenario: The next job

- **WHEN** the run job ended with success
- **THEN** the sign job reads the report and the files from the
  artifact, as data

### Requirement: The sign job runs nothing of the combination

The sign job SHALL run on a machine made for it that ran no check. It
SHALL run no file of the combination's tree, its runner included, hold
no app's key and write no record. It SHALL work out from the tree which
keys the run can bear, and drop each file and result that bears none,
naming each with why.

#### Scenario: A result for a check that was not asked

- **WHEN** the run job's report holds a pass of a check that its run did
  not hold
- **THEN** the signed result leaves it out and says why

#### Scenario: A file with no key

- **WHEN** the artifact holds a file that no key of the run names
- **THEN** the file is not pushed

### Requirement: The registry holds the signed result

The sign job SHALL leave the signed result in the drive's registry,
under the workflow run's id, its attempt and the run's system. The host
that leads the branch SHALL take it from there and record it. A run that
is started again SHALL leave a result of its own.

#### Scenario: A second attempt

- **WHEN** the workflow run is started again and passes
- **THEN** the registry holds one result for each attempt, and the lead
  reads the one of the attempt that ended

### Requirement: A drive with no account names a registry

A drive with no account SHALL name an OCI registry in the pool's policy.
Where none is named and the drive has no account, sluice SHALL refuse
the pool, and say which key to add.

#### Scenario: No registry

- **WHEN** a drive has no account, and its `github` pool names no
  registry
- **THEN** the policy is refused for that pool, and the refusal names
  the key

### Requirement: Only a whole run is signed

A signer SHALL sign only once each step of the run and the push of its
files succeeded. A step that failed SHALL void the run: nothing is
signed, its claim lapses and the run opens again. A check that failed
SHALL be a result. It SHALL fail no step, and SHALL be signed as a fail.

#### Scenario: A step fails

- **WHEN** the setup step of the run job fails
- **THEN** nothing is signed, and the run opens again with nobody blamed

#### Scenario: A check fails

- **WHEN** `a:test` fails in the run job
- **THEN** the step succeeds, and the fail is signed

### Requirement: A sign job whose combination is decided signs nothing

Where the combination of a sign job has a result already, the sign job
SHALL say which result gave it, sign nothing and not fail.

#### Scenario: The host was first

- **WHEN** a host's run decided the combination before the pool's sign
  job began
- **THEN** the job ends with success, and its log names the result that
  decided it

### Requirement: A pull request's own run is never signed

The run of a pull request's own head SHALL show its checks, hold no
secret, push no file and be signed and recorded by nobody. The commands
that sign and record SHALL take a claimed run alone. `sluice init
actions` SHALL write no job and no trigger that signs one. Its work,
once in a combination, SHALL be run and signed as any other.

#### Scenario: A pull request from a fork

- **WHEN** a fork opens a pull request to `main`
- **THEN** its checks show on the pull request, and nothing of that run
  is signed, pushed or recorded

#### Scenario: A sign command with no claim

- **WHEN** the sign command gets a run that no claim names
- **THEN** it refuses the run, and says that it takes a claimed run
  alone

### Requirement: The repository's own steps are the run job's

A repository's own steps after sluice's action SHALL be steps of the run
job. sluice's settings check SHALL refuse a workflow whose run job asks
for `packages: write` or `id-token: write`, and name the job and the
permission.

#### Scenario: A step of its own

- **WHEN** a repository adds a step after sluice's action
- **THEN** the step runs in the run job

#### Scenario: A permission that writes

- **WHEN** the run job of `sluice.yml` asks for `packages: write`
- **THEN** the settings check refuses the workflow, and names the job
  and the permission
