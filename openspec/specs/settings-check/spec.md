# settings-check Specification

## Purpose
sluice's own reading of its settings in a tree before that tree lands: the policy, the workflows that run its action, and each required check against the task runner's list. It keeps a landing from leaving a branch that sluice cannot run, or a gate that passes on a check nothing gives.

## Requirements

### Requirement: The settings check reads a tree as a round does

The settings check SHALL read a tree's `.config/sluice.toml` whole, by
the reading each round makes of the branch's own. It SHALL fail a tree
that has no such file, and one whose file a round would refuse, with
the words the round refuses it with.

#### Scenario: A policy that does not parse

- **WHEN** a submission to `main` writes `requires = ["a:test"]` in
  `[branches.main]`
- **THEN** its combination fails the settings check, naming
  `.config/sluice.toml`, the table and `requires`, and `main` does not
  move

#### Scenario: No policy

- **WHEN** a submission removes `.config/sluice.toml`
- **THEN** its combination fails the settings check, which says that the
  tree has no `.config/sluice.toml`

### Requirement: A tree gives its branch a gate

The settings check SHALL fail a tree whose policy gives the branch the
work lands on no gate: no `[branches]` table matches it, two patterns
match it equally closely, or a round would refuse the table that matches
it.

#### Scenario: The branch's table is removed

- **WHEN** a submission to `main` renames `[branches.main]` to
  `[branches.trunk]` and no other table matches `main`
- **THEN** its combination fails the settings check, which says that no
  `[branches]` table names `main`

#### Scenario: Two patterns match it equally

- **WHEN** a submission to `bolt/a-x` leaves `[branches."bolt/a*"]` and
  `[branches."bolt/*x"]` as the closest tables
- **THEN** its combination fails the settings check, naming `bolt/a-x`
  and both patterns

#### Scenario: Pull requests on records each host keeps

- **WHEN** a submission to `main`, whose records each host keeps in its
  own files, adds `[branches.main.pull_requests]`
- **THEN** its combination fails the settings check with the words a
  round refuses that table with

### Requirement: Each other table of a tree gives a gate

The settings check SHALL fail a tree where a round would refuse any
table of `[branches]` for a branch it matches, or where some branch is
matched equally closely by two patterns and by none more closely. The
refusal SHALL name the patterns and one such branch.

#### Scenario: Two patterns that tie for another branch

- **WHEN** a submission to `main` adds `[branches."release/a*"]` beside
  `[branches."release/*b"]`
- **THEN** its combination fails the settings check, naming both
  patterns and `release/ab`

#### Scenario: A closer pattern settles the tie

- **WHEN** a tree holds `[branches."release/a*"]`,
  `[branches."release/*b"]` and `[branches."release/a*b"]`
- **THEN** the settings check does not fail it for those tables

#### Scenario: Patterns no branch matches together

- **WHEN** a tree holds `[branches."bolt/*"]` and `[branches."fix/*"]`
- **THEN** the settings check does not fail it for those tables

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
  two `# sluice:` lines, and names sluice's action by a full hash
- **THEN** the settings check does not fail it for either

### Requirement: A tree's pools are ones the judging sluice can start

The settings check SHALL fail a tree whose policy names, for a pool, a
setup that the sluice that judges it does not know. A combination whose
run goes to a pool that its own tree does not name SHALL fail the
settings check with no job started. A fault outside the tree, as of a
pool's machine or its forge, SHALL fail no tree: the run is one that
could not start, blames no one and is tried again.

#### Scenario: A setup the judging sluice does not know

- **WHEN** a worktree's head names `setup = "bun"` for the pool
  `github`, which the sluice there does not know, and is submitted
- **THEN** the submit is refused, naming `.config/sluice.toml`,
  `[pools.github] setup`, `bun`, the setups that sluice knows and that
  sluice's version, and nothing is queued

#### Scenario: A pool the tree no longer names

- **WHEN** a combination's run goes to the pool `github`, and its tree
  renames `[pools.github]` to `[pools.actions]`
- **THEN** no job starts, its newest submission is blamed for the entry
  `[pools.github]`, and the queue goes on without it

### Requirement: Each workflow sluice writes can be read

Where the tree holds `.github/workflows/sluice.yml` or
`.github/workflows/sluice-pr.yml` and the file names sluice's action,
the settings check SHALL fail a tree where that file is not YAML or no
step of a job of it runs the action. It SHALL read no other workflow
than these and those that a pool names.

#### Scenario: A workflow that no longer parses

- **WHEN** a submission breaks the YAML of
  `.github/workflows/sluice-pr.yml`
- **THEN** its combination fails the settings check, naming that file
  and the line the YAML breaks at

#### Scenario: Another tool's workflow

- **WHEN** a submission breaks the YAML of `.github/workflows/docs.yml`,
  which no pool names
- **THEN** the settings check does not fail its tree

### Requirement: A gate requires only checks that a task gives

The settings check SHALL ask the task runner for the tree's own list of
tasks, and SHALL fail a tree where a gate of its policy requires a tag
that no task carries, or a task that is not in the list. It SHALL start
no task. A task that the work does not affect gives its check.

#### Scenario: A tag no task carries

- **WHEN** submission #412 to `main` adds `#check-openspec` to `main`'s
  `require` and no task of its tree has that tag
- **THEN** #412 is refused, and the words name `.config/sluice.toml`,
  the gate of `main`, `#check-openspec` and that no task of the tree has
  the tag `check-openspec`

#### Scenario: The gate and the task land together

- **WHEN** a submission adds `#check-openspec` to `main`'s `require` and
  a task with that tag
- **THEN** the settings check does not fail it, and it lands once its
  checks pass

#### Scenario: Another branch's gate

- **WHEN** a submission to `main` removes the task `site:archive`, which
  only the gate of `bolt/*` requires
- **THEN** it is refused, naming the gate `bolt/*` and `site:archive`

#### Scenario: A check the work does not affect

- **WHEN** a submission changes only docs, and each required check has a
  task that does not read them
- **THEN** the settings check does not fail its tree

### Requirement: A tree whose tasks cannot be listed fails

Where the task runner ran and refused to list the tree's tasks, the
settings check SHALL fail the tree with the runner's words. Where the
runner could not be started, the run SHALL be recorded as one that could
not start, and nobody SHALL be blamed for it.

#### Scenario: A project file the runner refuses

- **WHEN** a submission leaves `app/moon.yml` so that moon refuses to
  list the tasks
- **THEN** its combination fails the settings check with moon's words

#### Scenario: The runner is not there

- **WHEN** a host has no moon to start for a combination's run
- **THEN** the run is recorded as one that could not start, and no
  submission is blamed

### Requirement: A command runner names no checks

Where the tree's policy names the command runner, the settings check
SHALL read the settings and ask for no list of tasks.

#### Scenario: One command

- **WHEN** a submission to a branch whose runner is `sh run-tests.sh`
  changes a source file
- **THEN** no task list is asked for, and the command runs as before

#### Scenario: Its settings are still read

- **WHEN** a submission to such a branch leaves `.config/sluice.toml`
  unable to parse
- **THEN** its combination fails the settings check

### Requirement: A submission is checked before it enters the queue

A submit SHALL make the settings check in the worktree, by the head it
submits, and SHALL refuse a tree that fails: nothing is queued, and on a
branch that takes pull requests nothing is pushed or opened. Of several
worktrees in one act, each SHALL be checked, and one refusal SHALL
refuse the act.

#### Scenario: Refused in the worktree

- **WHEN** a worktree's head requires `#nope` for `main`, which no task
  has, and its agent submits it to `main`
- **THEN** the submit exits 2, naming the file and line, the gate
  `main`, `#nope` and why, and `sluice status main` lists no new
  submission

#### Scenario: A branch that takes pull requests

- **WHEN** the same head is submitted to a `main` that takes pull
  requests
- **THEN** it is refused the same way, the worktree's branch is not
  pushed, and no request is opened

#### Scenario: Two worktrees in one act

- **WHEN** a group submit names two worktrees and the second one's tree
  fails
- **THEN** neither is queued, and the refusal names the second

### Requirement: A submission the runner cannot check is taken with a warning

Where the task runner cannot be started in the submitting worktree, or
the submission names a branch and has no worktree, a submit SHALL read
the settings alone and take the submission. For a runner that could not
be started it SHALL warn that the required checks were not read. The
combination is checked either way.

#### Scenario: No runner in the worktree

- **WHEN** moon cannot be started in the worktree and the tree's
  settings can be read
- **THEN** the submission is taken with a warning that says why its
  required checks were not read

#### Scenario: A branch by name

- **WHEN** a branch is submitted by name and its policy does not parse
- **THEN** the submit is refused, naming the file and why

### Requirement: Each combination is checked before its checks run

sluice SHALL make the settings check in each combination before any
check of it runs, whether a host or a pool runs it. A combination that
fails SHALL run none of its checks.

#### Scenario: On a host

- **WHEN** two submissions pass in their own worktrees, and their
  combination requires a check whose task the first one removed
- **THEN** the host starts no task of that combination, and it fails the
  settings check

#### Scenario: In a pool

- **WHEN** a pool's job takes the run of such a combination
- **THEN** the job runs no task of it, and the combination fails the
  settings check

#### Scenario: Settings a pool is not needed for

- **WHEN** a combination's policy does not parse and only a pool may run
  its checks
- **THEN** it fails the settings check with no job started

### Requirement: No setting changes the settings check

sluice SHALL make the settings check whatever a policy requires, and no
key of a policy or of a host's config SHALL turn it off. `sluice status`
and the policy SHALL list it as no required check.

#### Scenario: A gate that requires nothing

- **WHEN** a branch's table has no `require`, and a submission leaves
  the tree with a policy that does not parse
- **THEN** its combination fails the settings check

### Requirement: A failed settings check blames one submission

A combination that fails the settings check SHALL be a failed
combination: the newest submission of the first failed one is blamed,
its sender is told, and later combinations are formed without it. The
failure SHALL be recorded as the settings check's, with each file, gate,
entry and why, and the version of the sluice that judged it.

#### Scenario: The second of three

- **WHEN** #1, #2 and #3 are tested in parallel and #2 leaves a policy
  that does not parse
- **THEN** #2 is blamed, #1 lands, and #3 is tested again without #2

#### Scenario: Several refusals

- **WHEN** a tree requires two checks that no task gives
- **THEN** the refusal names both, each with its gate and line

#### Scenario: What the sender is told

- **WHEN** a submission is refused so
- **THEN** its waiting submit and `sluice status` give the settings
  check, the file, the gate, the entry and why, and offer no run again
  of unchanged work

### Requirement: A pool's refusal blames only once a host reads the same

A pool's job that finds a required check no task gives SHALL hand over
what it read. The host that leads the branch SHALL make the reading
itself, in that combination, and SHALL blame a submission only where it
reads the same. Where it does not, the tree has no fault: the run SHALL
be one that could not start, which blames no one, counts toward no bound
and is tried again once the pool's wait is over. The fault of the pool
SHALL hold what the job refused and the version of the sluice that did.

#### Scenario: The host reads the same

- **WHEN** a pool's job hands over that no task gives `#check-openspec`,
  and the leading host's reading of that combination says so too
- **THEN** the combination's newest submission is blamed

#### Scenario: The host reads otherwise

- **WHEN** a pool's job hands over such a refusal and the leading host's
  reading finds a task for each required check
- **THEN** nobody is blamed, however often it happens, and the pool gets
  the run again after waits of 1, 2, 4, 8, 16 and 30 minutes

#### Scenario: An older sluice in the pool's job

- **WHEN** a combination names `setup = "nix"` for the pool `forge`,
  which the leading host's sluice knows and the job's, 0.9.1, does not
- **THEN** nobody is blamed, and `sluice status main` names `pool/forge`,
  the step `setup`, `nix` and sluice 0.9.1

### Requirement: A check dropped with its task asks for no result

Where the branch's gate requires a check that the combination's own
policy no longer requires for the branch, and no task of the
combination's tree gives it, sluice SHALL ask for no result for it, and
the combination lands on its other checks. The host that leads the
branch SHALL make this reading itself.

#### Scenario: The entry and the task leave together

- **WHEN** a submission removes `old:test` from `main`'s `require` and
  removes the task
- **THEN** no result of `old:test` is asked for, and it lands once
  `main`'s other required checks pass

#### Scenario: The entry leaves and the task stays

- **WHEN** a submission removes `old:test` from `main`'s `require` and
  the task stays
- **THEN** the combination still needs a pass of `old:test`, as `main`'s
  gate requires it

#### Scenario: The task leaves and the entry stays

- **WHEN** a submission removes the task `old:test`, and `main` still
  requires it
- **THEN** the combination fails the settings check

### Requirement: A branch that names a check nothing gives blames no one

Where a combination fails only for entries that a gate of the branch's
own policy names already, and that no task of the branch's own tree
gives, sluice SHALL blame no submission. The combination's submissions
SHALL wait, and none SHALL be tested again while the branch stays so. The
same holds for a setup of a pool that sluice does not know, where the
branch's own policy names it already: sluice SHALL read the branch's
gate without it, and refuse no work for it.

#### Scenario: A push past the queue

- **WHEN** a person's push leaves `main` requiring `#gone`, which no task
  has, and two submissions are queued that do not change that
- **THEN** both wait, neither is blamed or told of a failure, and later
  rounds start no run for either

#### Scenario: A submission that adds a fault of its own

- **WHEN** `main` is so, and a submission also requires `#nope`, which no
  task has
- **THEN** that submission is blamed for `#nope`

#### Scenario: A submit to such a branch

- **WHEN** `main` is so and a worktree whose tree has only that fault is
  submitted
- **THEN** the submission is taken, with a warning that names the gate
  and the entry

#### Scenario: A setup of the branch's own that sluice does not know

- **WHEN** `main` itself names `setup = "bun"` for the pool `github`,
  which sluice does not know, and #7, which does not change it, is queued
- **THEN** #7 waits, no job starts for it, and nobody is blamed or told

### Requirement: The status names the gate and the entry a branch waits on

While a branch waits so, `sluice status` SHALL name the gate, the entry,
the submissions that wait and what lets them land, and its JSON SHALL
carry the same. The branch's log SHALL have one line as the wait begins
and one as it ends. It SHALL name a setup of the branch's own policy that
sluice does not know until a revision of the branch mends it, whether a
submission waits on it or not.

#### Scenario: Status

- **WHEN** `main` waits on `#gone` with #7 and #8
- **THEN** `sluice status main` says that no task of `main` has the tag
  `gone`, which the gate of `main` requires, that #7 and #8 wait, and
  that work which gives the task or drops the entry lands

### Requirement: Work that mends the gate lands and ends the wait

While a branch waits on a check nothing gives, a submission whose tree
gives a task for it, or whose policy drops it, SHALL be tested and land
as any other. So SHALL one that names a setup sluice knows, while a
branch waits on one that it does not. The wait SHALL end at the first revision of the branch
whose tree gives or drops the entry, and the submissions that waited
SHALL be tested on it.

#### Scenario: The task is added

- **WHEN** `main` waits on `#gone` with #7, and #9 adds a task tagged
  `gone`
- **THEN** #9 is tested and lands without #7, the wait ends, and #7 is
  tested on the new revision

#### Scenario: The entry is dropped

- **WHEN** `main` waits on `#gone` with #7, and #9 removes `#gone` from
  `main`'s `require`
- **THEN** #9 lands with no result asked for `#gone`, and #7 is tested
  after it

#### Scenario: The setup is mended

- **WHEN** `main` waits on `setup = "bun"` with #7, and #9 names `proto`
  in its place
- **THEN** #9 is tested and lands without #7, the wait ends, and #7 is
  tested on the new revision

### Requirement: A mend that drops the pool waits for a host

Where the branch's own policy names, for a pool, a setup that sluice does
not know, a combination whose tree gives that pool no setup either SHALL
send no run to that pool. Its run SHALL blame no one and SHALL stay open
for a host that the branch's policy lets take it. `sluice status` SHALL
say that work which names a setup sluice knows lands.

#### Scenario: The pool is removed or renamed

- **WHEN** `main` names `setup = "bun"` for the pool `github`, and #9
  removes `[pools.github]` or renames it to `[pools.actions]`
- **THEN** no job starts for #9, it is not blamed, and its run waits for
  a host, from which it lands

### Requirement: Work beside the queue is checked in the tree it makes

Before work lands beside the queue, sluice SHALL make the settings check
in the tree that the work makes on the branch, where it reads what the
work affects. Work whose tree fails SHALL take the queue.

#### Scenario: A workflow no check reads

- **WHEN** no required check reads `.github/workflows/`, and a
  submission removes the input `claim` from the pool's workflow
- **THEN** it does not land beside the queue, and its combination fails
  the settings check

#### Scenario: Docs

- **WHEN** a submission changes only docs and the tree it makes passes
- **THEN** it lands beside the queue as before
