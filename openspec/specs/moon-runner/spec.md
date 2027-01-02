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

### Requirement: A project's own settings affect that project's checks

The moon runner SHALL read a changed `moon.yml` of a project as
affecting every task of that project and what depends on them, and no
other task (36; `a-projects-own-moon-yml-affects-that-projects-checks`).
It SHALL read a change to `.moon/`, to the toolchain's files
or to the branch's policy, `.config/sluice.toml`, as affecting every
required check. One reading SHALL serve a combination's run and the
reading that lands work beside the chain (140).

#### Scenario: No moon.yml changed

- **WHEN** a combination changes no `moon.yml`
- **THEN** the runner does not ask moon for its projects

#### Scenario: A project's moon.yml

- **WHEN** a combination changes `b/moon.yml` alone, and `c:test`
  depends on `b:test`
- **THEN** the run runs `b:test` and `c:test`, and does not run `a:test`
  (`a_projects_moon_yml_runs_its_project_and_its_dependents` in
  `crates/sluice/src/profiles/moon.rs`)

#### Scenario: The workspace's settings or the branch's policy

- **WHEN** a combination changes `.moon/workspace.yml` or
  `.config/sluice.toml`
- **THEN** the run runs every required check
  (`the_workspaces_settings_and_the_policy_run_every_check` in
  `crates/sluice/src/profiles/moon.rs`)

#### Scenario: Work beside the chain

- **WHEN** a submission changes `docs/moon.yml`, a project whose tasks
  no required check names or depends on
- **THEN** it lands beside the chain with nothing run
  (`a_moon_yml_no_check_reads_lands_beside` in
  `crates/sluice/src/profiles/moon.rs`)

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

### Requirement: Work with no worktree to ask is taken unasked

A runner that is a command SHALL keep no required check out. A pull
request opened by hand, with no worktree to ask, SHALL be taken with no
question of the runner, and a forecast SHALL ask none
(`a-submit-is-refused-while-its-gate-requires-a-check-the-runner-never-runs`).

#### Scenario: A pull request opened by hand

- **WHEN** a person opens a pull request into `main` on the forge, and its
  tree keeps a required task out of CI
- **THEN** it is taken in, and its combination is tested as any other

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
file SHALL be moon's archive of the task, without what the task printed, or
the archive that sluice packs where moon wrote none. Of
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

### Requirement: A check that moon keeps by digest has an archive that sluice packs

Where moon wrote no archive of a check and keeps its files by digest
(`experiments.casOutputsCache`), the check's file SHALL be an archive that
sluice makes from moon's manifest of the check's key and the bytes that it
names, both in the checkout's own cache
(`a-pass-names-the-digest-of-each-file-its-check-made@57ec1c98b5a8`).

#### Scenario: A repository that keeps its outputs by digest alone

- **WHEN** `cli:build` passed, and moon keeps its manifest and its bytes and
  no archive
- **THEN** its pass names `<its key>.tar.gz` with the digest of the archive
  that sluice packs, and the push at the run's end, on a computer and in a
  pool, gets that same archive
  (`a_pass_names_the_files_that_moon_keeps_by_digest` in
  `crates/sluice/src/profiles/moon.rs`)

#### Scenario: An archive and a manifest

- **WHEN** moon keeps both an archive and a manifest of `cli:build`
- **THEN** the check's file is moon's archive, without the log

### Requirement: sluice takes a file by a manifest only as the manifest names it

sluice SHALL hold each file to the SHA-256 and the size that moon's manifest
gives it as it reads it. It SHALL take nothing under `.moon/`, and write
nothing in moon's store. A check whose files cannot be taken so SHALL have no
outcome, with why.

#### Scenario: Bytes that are missing or differ

- **WHEN** moon's store lacks the bytes of one file that the manifest names,
  or holds others
- **THEN** `cli:build` has no outcome, with the file and the key said, nothing
  of it is pushed, and the run's other checks keep theirs
  (`a_missing_or_different_blob_is_refused_by_file_and_hash` in
  `crates/sluice/src/profiles/moon/by_digest.rs`)

#### Scenario: A manifest in another form

- **WHEN** moon's manifest has a field that sluice does not know, or lacks one
  that it does
- **THEN** `cli:build` has no outcome, since its manifest is unreadable, in a
  form that sluice does not know
  (`a_manifest_in_another_form_is_unreadable_and_says_so` in
  `crates/sluice/src/profiles/moon/by_digest.rs`)

#### Scenario: A link among the outputs

- **WHEN** the manifest names a link to one of its files, or a link to
  anything else
- **THEN** the first is packed as the file that it leads to, and the second is
  refused by name
  (`a_link_packs_as_its_file_or_is_refused_by_name` in
  `crates/sluice/src/profiles/moon/by_digest.rs`)

### Requirement: An archive that sluice packs has the bytes of Timber's pack

An archive that sluice packs SHALL hold its files sorted by path, each with
one owner, one time and the mode 0755 where the file runs and 0644 where it
does not, so the same files give the same bytes on every computer and those
that Timber packs (its spec `moon-cache-projection`). A test in each repository
SHALL hold the same digest for the same files.

#### Scenario: Two computers

- **WHEN** two computers keep the same files of a key, whose manifests give
  other times, other permissions and another order
- **THEN** both archives have the digest that Timber's test holds
  (`the_same_files_pack_to_the_bytes_that_timber_packs` in
  `crates/sluice/src/profiles/moon/by_digest.rs`)

### Requirement: A run that signs files keeps all of moon's cache in its own checkout

On a branch whose results are signed, a run with a check that makes files
SHALL have moon keep its archives, manifests and blobs in the run's own
checkout, so what it hands over was made there
(`a-pass-names-the-digest-of-each-file-its-check-made@57ec1c98b5a8`). Before
the checks start, sluice SHALL turn moon's shared worktree setting off,
whatever the repository and the host say, and put a folder in the place of
each link from moon's cache to a shared one.

#### Scenario: A shared store

- **WHEN** the toolchain turns moon's shared worktree setting on, the shared
  store holds a manifest of `cli:build`'s key, and a run for `main` starts
- **THEN** the run builds `cli:build` itself, and its pass names the bytes
  that a run with no shared store names
  (`a_run_that_signs_takes_no_file_of_the_shared_store` in
  `crates/sluice/tests/end_to_end/commands.rs`)

#### Scenario: A shared folder

- **WHEN** the toolchain links `.moon/cache/outputs` to a folder that all
  worktrees share, and a run for `main` that builds `cli:build` starts
- **THEN** the run writes its archives in its own checkout, the shared
  folder is as it was, and the sandbox does not open it
  (`a_run_that_signs_files_keeps_them_in_its_checkout` in
  `crates/sluice/src/profiles/checks.rs`)

### Requirement: sluice signs no file of a shared store

sluice SHALL take a check's files from the run's own checkout alone. A check
whose files moon keeps outside it SHALL have no outcome, with the folder and
the settings that share it said.

#### Scenario: Files in the shared store alone

- **WHEN** `cli:build` passed, and moon's manifest of it is in the shared
  store and not in the checkout
- **THEN** `cli:build` has no outcome, the reason names the store,
  `cache.unstable_sharedWorktreeCache` and `MOON_CACHE_SHARED_WORKTREE_CACHE`,
  and nothing of it is handed over
  (`files_in_a_shared_store_are_refused_naming_the_setting` in
  `crates/sluice/src/profiles/moon.rs`)

#### Scenario: Files in the checkout and in the shared store

- **WHEN** `cli:build` passed, and the checkout and the shared store each hold
  a manifest of its key
- **THEN** the pass names the files that the checkout holds
  (`a_pass_names_the_files_that_the_checkout_holds` in
  `crates/sluice/src/profiles/moon.rs`)
