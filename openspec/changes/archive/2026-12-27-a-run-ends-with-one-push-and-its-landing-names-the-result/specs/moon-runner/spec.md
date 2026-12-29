# Spec Delta

## ADDED Requirements

### Requirement: A check makes files where its moon task declares outputs

Under the moon runner a check SHALL make files where its task declares
outputs at the revision that is read, whatever moon archives of it. Its
file SHALL be moon's archive of the task. Of a run's own result, sluice
SHALL read that from the manifest that its key is the hash of.

#### Scenario: An archive of a task's log alone

- **WHEN** `cli:lint` declares no outputs, and moon keeps an archive of its
  log
- **THEN** its result names no file, and no landing commit has a trailer
  for it

#### Scenario: A sign job

- **WHEN** a sign job, which runs no moon, reads the report of a run that
  passed `cli:build`
- **THEN** it reads from the manifest whether `cli:build` declares outputs

#### Scenario: The command runner

- **WHEN** the runner is one command
- **THEN** no check makes files, and each landing commit says `none` or
  `later-entry`

### Requirement: A run that pushes keeps moon's archives in its own checkout

On a branch that pushes its runs' files, moon SHALL keep the archives of a
run in a folder of the run's own checkout, which no worktree and no other
run can write. Where the repository's toolchain links that folder to one
that is shared, sluice SHALL put a folder of the checkout's own in its
place before the checks start.

#### Scenario: A shared folder

- **WHEN** the toolchain links `.moon/cache/outputs` to a folder that all
  worktrees share, and a run for `main` starts
- **THEN** the run writes its archives in its own checkout, the shared
  folder is as it was, and the sandbox does not open it
