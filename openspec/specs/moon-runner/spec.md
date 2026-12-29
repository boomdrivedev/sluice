# moon-runner Specification

## Purpose
How the moon runner runs a combination's checks, in moon's CI mode so a
repository's own CI settings hold, and what it reads back from moon for
each task and for the run.

## Requirements

### Requirement: moon runs a combination's checks in its CI mode

The moon runner SHALL run a combination's checks with moon's CI mode on.
The targets SHALL stay the branch's required checks, narrowed to those
the combination affects (36). A task whose project marks it
`runInCI: false` SHALL NOT be run, and SHALL read as missing (27).

#### Scenario: A task kept out of CI

- **WHEN** a branch requires `#check-fast`, and `app:serve` carries that tag with `runInCI: false`
- **THEN** a combination's run does not run `app:serve`, and its result reads missing

#### Scenario: Only what is affected

- **WHEN** a combination changes files only under `app/`
- **THEN** the run runs the required checks of `app` and of what depends on it, and no other

### Requirement: sluice warns of a required check moon keeps out of CI

When a branch's required checks include a task marked
`runInCI: false`, `sluice status` and a waiting `sluice submit` SHALL
name the task and say it is never run, so the branch can never pass
while it is required.

#### Scenario: The warning

- **WHEN** `main` requires `#check-fast` and `app:serve` in it is marked `runInCI: false`
- **THEN** `sluice status main` names `app:serve` as required and never run

### Requirement: moon's times are read with each result

The moon runner SHALL read from moon's run report, for each task, how
long it took and how many times it was tried. For the run, it SHALL
read how long the run took, moon's estimate of the time it saved, and
the files moon took as changed. A replayed task's time SHALL be what
moon says restoring it took. A task moon gives no time for SHALL have
none.

#### Scenario: A retried task

- **WHEN** moon ran `app:test` twice, the second time passing, in 2m 3s in all
- **THEN** its result is recorded as passed, with 2m 3s and 2 attempts

#### Scenario: The run's estimate

- **WHEN** moon's report gives the run 4m 12s and a comparison estimate of 9m 40s
- **THEN** the combination's record holds both, and its report shows 5m 28s saved

### Requirement: A submission is refused when its branch requires a check moon keeps out of CI

`sluice submit` SHALL refuse a submission when the branch's required
checks, read from the branch's current revision (56), include a task
that moon, in the submitting worktree, marks `runInCI: false` or
`runInCI: skip`. The refusal SHALL name each such task and the line of
`.config/sluice.toml` that requires it, with the tag when the task is
required through one, and say how to go on. Nothing SHALL be queued, and
on a branch that takes pull requests nothing SHALL be pushed.

#### Scenario: A required task kept out of CI

- **WHEN** `main`'s policy requires `root:integration` on line 59 of
  `.config/sluice.toml`, and the submitting worktree's `moon.yml` marks
  `root:integration` with `runInCI: false`
- **THEN** `sluice submit main` is refused naming `root:integration` and
  line 59, `sluice status main` lists no new submission, and the submit
  exits 2

#### Scenario: A task kept out through a required tag

- **WHEN** `main` requires `#check-fast` on line 39, and `app:serve`
  carries that tag with `runInCI: false`
- **THEN** `sluice submit main` is refused naming `app:serve` as
  required through `#check-fast` on line 39

#### Scenario: A branch that takes pull requests

- **WHEN** `main` takes pull requests and requires a task the submitting
  worktree keeps out of CI
- **THEN** `sluice submit main` is refused the same way, the worktree's
  branch is not pushed, and no request is opened or marked ready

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

### Requirement: A run's report names the tasks its runner never caches

A run's report SHALL name each of its checks, and each task that one
depends on, that its runner never caches: under moon a task with `cache:
false`, and under the command runner its one check. A report that names
none SHALL read as one whose every task is cached. A task that only
depends on one SHALL NOT be named.

#### Scenario: moon names the task

- **WHEN** `moon query tasks` gives `alpha:live` the option `cache:
  false`, and `alpha:test` depends on it
- **THEN** the run's report names `alpha:live` as never cached, and not
  `alpha:test`
  (`a_task_with_cache_off_is_named_never_cached` in
  `crates/sluice/src/profiles/moon.rs`)

#### Scenario: The command runner

- **WHEN** a branch runs its checks with the command runner
- **THEN** the run's report names its one check as never cached
  (`a_command_runners_check_is_never_cached` in
  `crates/sluice/src/profiles/checks.rs`)

### Requirement: A check makes files where its moon task declares outputs

Under the moon runner a check SHALL make files where its task declares
outputs at the revision that is read, whatever moon archives of it. Its
file SHALL be moon's archive of the task, without what the task printed. Of
a run's own result, sluice SHALL read that from the manifest that its key is
the hash of.

#### Scenario: An archive of a task's log alone

- **WHEN** `cli:lint` declares no outputs, and moon keeps an archive of its
  log
- **THEN** its result names no file, and no landing commit has a trailer
  for it

#### Scenario: An archive that holds the task's log

- **WHEN** `cli:build` made a file and printed a line, and moon's archive
  holds both
- **THEN** the file that its pass names, on a computer and in a pool, pushed
  or not, holds what it made and nothing that it printed, and moon's own
  archive keeps its log
  (`a_checks_file_holds_nothing_of_what_it_printed` in
  `crates/sluice/src/profiles/moon.rs`)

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
