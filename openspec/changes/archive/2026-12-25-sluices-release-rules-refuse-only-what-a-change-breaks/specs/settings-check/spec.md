# Spec Delta

## ADDED Requirements

### Requirement: sluice reads no workflow but its own and a pool's

Of the files in `.github/workflows`, the settings check SHALL read
`sluice.yml`, `sluice-pr.yml` and each workflow that a GitHub pool of
the tree's policy names, and no other. It SHALL neither fail a tree nor
warn for what another workflow holds or runs.

#### Scenario: A check in a workflow of the repository's own

- **WHEN** a submission adds `.github/workflows/ci.yml`, whose job runs
  `moon run app:test`, to a repository with a pool, or to one with none
- **THEN** the submit takes it with no word of that file, and it lands
  once its checks pass

#### Scenario: A workflow of the repository's own that is not YAML

- **WHEN** a submission breaks the YAML of `.github/workflows/docs.yml`,
  which no pool names
- **THEN** the settings check does not fail its tree

#### Scenario: A check among the repository's own steps

- **WHEN** a step between `sluice.yml`'s `# sluice:` lines runs
  `moon run app:lint`
- **THEN** the settings check does not fail the tree for it

### Requirement: A tree is compared with what has landed

The settings check SHALL compare a tree with the current revisions of
the branch the work lands on and, as the host holds it, of the branch
that one follows, and compare again once either moves. At a submit, a
pull request's too, it SHALL also count the newest revision of the
branch that the head holds, their merge base, as the branch's own. A
combination SHALL be compared with the current ones alone. One that is
missing or cannot be read SHALL count for nothing.

#### Scenario: The followed branch cannot be read

- **WHEN** `bolt/x` follows `main`, the host holds no revision of
  `main`, and a submission to `bolt/x` leaves a `sluice.yml` of an older
  sluice as `bolt/x` holds it
- **THEN** the settings check does not fail its tree

#### Scenario: The branch moves

- **WHEN** a combination passes since its `sluice.yml` is the one `main`
  holds, and `main` then takes in a rewritten `sluice.yml` before the
  same combination is read again
- **THEN** the combination is compared with `main`'s new revision

#### Scenario: Work cut before the workflows were written again

- **WHEN** an older sluice wrote `main`'s `sluice.yml`, work cut from
  `main` changes another file, `main` then lands both workflows as the
  judging sluice writes them, and the work is submitted
- **THEN** the submit takes it with no warning, and it lands with
  `main`'s `sluice.yml` as `main` holds it

#### Scenario: Work cut before a gap was mended

- **WHEN** `main`'s gate has a check that no trusted signer can give,
  work cut from `main` changes another file, `main` then lands the
  signer in `trust`, and the work is submitted
- **THEN** the submit takes it with no warning

#### Scenario: Work cut before a pool's workflow was mended

- **WHEN** `main`'s pool names a workflow that is not YAML, work cut
  from `main` changes another file, `main` then lands one that can take
  a run, and the work is submitted
- **THEN** the submit takes it with no warning

#### Scenario: Work cut before, with an edit of its own

- **WHEN** work cut from `main` before `main` wrote its workflows again
  changes one line of `sluice.yml` outside the repository's own steps,
  and is submitted
- **THEN** the submit is refused, naming `.github/workflows/sluice.yml`
  and `sluice init actions --force`

#### Scenario: The old text written back

- **WHEN** that work takes `main` with its new `sluice.yml` in, then
  writes the old text back, and is submitted
- **THEN** the submit is refused, naming `.github/workflows/sluice.yml`
  and `sluice init actions --force`

#### Scenario: A pull request's submit

- **WHEN** `main` takes pull requests, and work cut before it wrote its
  workflows again, which leaves them alone, is submitted
- **THEN** its pull request is opened

#### Scenario: No commit in common

- **WHEN** a head that shares no commit with `main` holds a `sluice.yml`
  that neither landed revision holds and that sluice does not write
- **THEN** the submit is refused, naming that file

#### Scenario: A combination

- **WHEN** `main` holds the workflows as the judging sluice writes them,
  and a combination holds the `sluice.yml` that `main` held before
- **THEN** the combination fails the settings check

### Requirement: A workflow of sluice's is refused only where a change touches it

The settings check SHALL pass `sluice.yml` or `sluice-pr.yml` where, at
a landed revision that holds it to the form too, the file is the same
and sluice writes the same text for it from the policy. The repository's
own steps and the run job's `packages: write` SHALL not count. A refusal
to write from a policy, in the same words, SHALL count as the same text.

#### Scenario: A host takes a newer sluice

- **WHEN** an older sluice wrote `main`'s `sluice.yml`, and a submission
  to `main` changes another file
- **THEN** the settings check does not fail its tree, and it lands

#### Scenario: A line of an older file changed by hand

- **WHEN** `main` is so, and a submission changes one line of
  `sluice.yml` outside the repository's own steps
- **THEN** its combination fails the settings check, naming
  `.github/workflows/sluice.yml` and `sluice init actions --force`

#### Scenario: An older file written again

- **WHEN** `main` is so, and a submission brings both files as
  `sluice init actions --force` of the judging sluice writes them
- **THEN** the settings check does not fail its tree

#### Scenario: The repository's own steps in an older file

- **WHEN** `main` is so, and a submission edits a step between the
  `# sluice:` lines of `sluice.yml`
- **THEN** the settings check does not fail its tree

#### Scenario: Own steps that leave their job

- **WHEN** `main` is so, and a submission ends the lines between the
  `# sluice:` lines with `environment: production` at the job's own
  indentation
- **THEN** its combination fails the settings check, naming that line

#### Scenario: New runners and an older file

- **WHEN** `main` is so, and a submission adds `linux-arm64` to
  `[pools.forge] runners` and leaves `sluice-pr.yml` as it was
- **THEN** its combination fails the settings check, naming
  `sluice-pr.yml`

#### Scenario: A bolt takes main

- **WHEN** `bolt/x` follows `main`, its `sluice.yml` is older than
  `main`'s, `main`'s is not what the judging sluice writes, and a take
  of `main` brings `main`'s file and policy
- **THEN** the settings check does not fail the take's tree

#### Scenario: A pool added beside a file that sluice did not hold

- **WHEN** `main` names no pool and holds no `sluice-pr.yml`, and a
  submission adds a GitHub pool that names `sluice.yml` and brings no
  `sluice-pr.yml`
- **THEN** its combination fails the settings check, naming
  `sluice-pr.yml`

#### Scenario: A policy sluice writes no workflow from

- **WHEN** `main`'s `[pools.forge]` names an `action` that is no full
  hash, and a submission changes another file
- **THEN** the settings check does not fail its tree

### Requirement: The refusal of a workflow says what judged it and what mends it

A refusal of `sluice.yml` or `sluice-pr.yml` SHALL name the version of
the sluice that judged it, where its package names one, and
`sluice init actions`, the command that writes the file again. It SHALL
be so for a file that is missing, one that is not YAML, one that
differs, and one whose own steps leave their job.

#### Scenario: A line that differs

- **WHEN** sluice 0.138.0 refuses a `sluice.yml` for a line changed by
  hand
- **THEN** the refusal's line names the file, the line, what it holds,
  what sluice writes there, `sluice init actions --force` and
  `judged by sluice 0.138.0`

#### Scenario: A workflow that no longer parses

- **WHEN** a submission breaks the YAML of
  `.github/workflows/sluice-pr.yml`, which names sluice's action
- **THEN** its combination fails the settings check with one refusal of
  that file, which names the line the YAML breaks at and
  `sluice init actions --force`

### Requirement: A pool's workflow the branch holds broken blames no one

The settings check SHALL not fail a tree for a pool's workflow that
cannot take a run where, at a landed revision of the branch's own, a
GitHub pool of the policy names the same workflow and the file is the
same, the repository's own steps aside. A submission that makes such a file
unable to take a run, or changes one and leaves it so, SHALL fail.

#### Scenario: Another file is changed

- **WHEN** `main`'s pool names a workflow that is not YAML, and a
  submission changes another file
- **THEN** the submission lands, and nobody is blamed or told of a
  failure

#### Scenario: A change breaks it

- **WHEN** `main`'s pool names a workflow that can take a run, and a
  submission breaks its YAML
- **THEN** its combination fails the settings check, naming the file and
  the version of the sluice that judged it

#### Scenario: A change leaves it broken

- **WHEN** `main`'s pool names a workflow that lacks the input `claim`,
  and a submission changes that file and does not add the input
- **THEN** its combination fails the settings check, naming the file and
  `claim`

#### Scenario: A change mends it

- **WHEN** `main`'s pool names a workflow that is not YAML, and a
  submission brings one that can take a run
- **THEN** the settings check does not fail its tree, and it lands

#### Scenario: Only the followed branch holds it so

- **WHEN** `bolt/x` follows `main`, `main`'s pool names a workflow that
  is not YAML, `bolt/x`'s own is one that can take a run, and a take of
  `main` brings `main`'s
- **THEN** the take's combination fails the settings check, naming the
  file

#### Scenario: A pool turned to such a file

- **WHEN** `main` holds a workflow that is not YAML and that no pool
  names, and a submission adds a GitHub pool that names it
- **THEN** its combination fails the settings check, naming the file

### Requirement: A gap in a gate's trust that has landed blames no one

The settings check SHALL not fail a tree for a check that no trusted
signer can give where a landed revision has the same gap: the same gate,
check and system. It SHALL refuse each other gap of the tree, and name
no gap that has landed.

#### Scenario: Another line of the policy

- **WHEN** `main`'s policy has such a gap, and a submission changes a
  comment or the `[costs]` table of `.config/sluice.toml`
- **THEN** the settings check does not fail its tree, and it lands

#### Scenario: A second gap

- **WHEN** `main`'s gate has such a gap for `#suite`, and a submission
  requires `cli:dist` on a system that no trusted signer can give
- **THEN** its combination fails the settings check, naming `cli:dist`
  and its system and not `#suite`

#### Scenario: A bolt takes main's gap

- **WHEN** `bolt/x` follows `main`, `main`'s policy has such a gap, and
  a take of `main` merges it with `bolt/x`'s own edit of the policy
- **THEN** the settings check does not fail the take's tree for the gap

### Requirement: A check may name a pool that only some branches trust

The settings check SHALL not fail a tree because `[runs_on]` names, for
a check that a gate requires, a pool whose signer the gate does not
trust, where a signer that it trusts can give the check. sluice SHALL
start no run of that branch in that pool.

#### Scenario: Hosts and a pool

- **WHEN** `[runs_on]` gives `"#check-fast" = ["hosts", "forge"]`,
  `main` trusts `sessions` and `forge`, and `bolt/*` trusts `sessions`
  alone, whose hosts have the check's system
- **THEN** the settings check does not fail the tree, and a run of
  `bolt/x` goes to a host

#### Scenario: The pool alone

- **WHEN** `[runs_on]` gives `"cli:dist-*" = ["forge"]`, and a submission
  has `bolt/*`, which trusts `sessions` alone, require
  `cli:dist-x86_64-linux`
- **THEN** its combination fails the settings check, naming the gate
  `bolt/*`, `trust`, `cli:dist-x86_64-linux` and `forge`

### Requirement: Only a fault the branch holds now makes its work wait

A submission SHALL wait, blamed for nothing, on a required check that no
task gives, or on a policy that sluice cannot read, only where the
branch's own current revision holds that fault. The warning at the
submit and `sluice status` SHALL name the fault, and what ends it where
work can. One whose own tree brings the fault in SHALL be refused at the
submit, and blamed in the queue.

#### Scenario: The branch holds the fault

- **WHEN** `main` requires `#gone`, which no task gives, and work that
  leaves that alone is submitted
- **THEN** it is taken with a warning that names `#gone` and says that it
  waits until work lands that adds the task or stops requiring it

#### Scenario: The work brings the fault

- **WHEN** `main` has no such fault, and work requires `#nope`, which no
  task gives, or leaves a policy that does not parse
- **THEN** the submit is refused, naming the fault, and the same work
  already in the queue is blamed for it

#### Scenario: The branch held it when the work was cut

- **WHEN** work cut from `main` while it required `#gone` leaves that
  alone, `main` then drops `#gone`, and the work is submitted
- **THEN** the submit is refused, naming `#gone`, and says to take `main`
  in first

#### Scenario: The branch's own policy does not parse

- **WHEN** #7 is queued, and a push past the queue leaves `main` a policy
  that does not parse
- **THEN** `sluice status main` is refused with what the policy fails to
  parse for, #7 is blamed for nothing, and it is tested once a push mends
  the policy

## MODIFIED Requirements

### Requirement: A pool's workflow can take a run

The settings check SHALL read, in the tree, the workflow that each
GitHub pool of its policy names. It SHALL fail a tree where that file is
missing, is not YAML, or lacks what sluice needs to start a run in it
and find the run's result: the inputs sluice sends and no other required
one, the claim in the run's title, a step of sluice's action, and the
sign job by its name. One that the branch holds so already
SHALL blame no submission that leaves it.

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
  two `# sluice:` lines, and names sluice's action by the full hash that
  `[pools.forge]` names as `action`
- **THEN** the settings check does not fail it for either

### Requirement: The pool's two workflows are what sluice init actions writes

Where a GitHub pool of a tree's policy names
`.github/workflows/sluice.yml`, the settings check SHALL hold that file
and `sluice-pr.yml` to the form: it SHALL fail a tree where a submission
leaves either missing, or other than `sluice init actions` writes it
from that policy. The repository's own steps between the two `# sluice:`
lines, and `packages: write` in the `checks` job, SHALL not count.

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

- **WHEN** a submission ends the lines between the `# sluice:` lines
  with `environment: production` at the job's own indentation
- **THEN** its combination fails the settings check, naming that line as
  leaving the `checks` job's steps

#### Scenario: Runners that no longer match

- **WHEN** a submission adds `linux-arm64` to `[pools.forge] runners`
  and leaves `sluice-pr.yml` as it was
- **THEN** its combination fails the settings check, naming
  `sluice-pr.yml` and the line of its runners

#### Scenario: The action at another commit

- **WHEN** a submission has `sluice.yml` name sluice's action at a
  commit, and `[pools.forge]` names no `action`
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

- **WHEN** a submission removes `[pools.forge]` and changes a line of
  the `sluice-pr.yml` it leaves, which names sluice's action
- **THEN** its combination fails the settings check, naming that file
  and the line that differs

#### Scenario: Another tool's file

- **WHEN** a tree with no pool holds a `sluice.yml` that does not name
  sluice's action
- **THEN** the settings check does not fail it, whatever it holds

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
  `main`, `trust`, `#suite`, the signers that the policy names and the
  rule `a-run-counts-only-through-a-signer-the-gate-trusts`

#### Scenario: A system no trusted signer claims

- **WHEN** a submission has `main` require `cli:dist` on `linux-x64`,
  `main` trusts `sessions`, whose `systems` are `["macos-arm64"]`, and
  the pool with a runner for `linux-x64` signs as `forge`, which `main`
  does not trust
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

- **WHEN** a worktree that changed a line of `sluice-pr.yml` by hand is
  submitted
- **THEN** the submit exits 2, and the refusal's line ends with
  `(sluice-runs-in-a-workflow-by-its-own-action)`

#### Scenario: As JSON

- **WHEN** the same worktree is submitted with `--json`
- **THEN** its entry of `error.settings` holds `file`, `line`, `why` and
  `rule`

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

The settings check SHALL open `.config/sluice.toml`, sluice's own two
workflows and those a pool names, and no other file of the tree. It
SHALL read no file of timber's policy, and SHALL refuse no gate for the
layers of tests that it requires or leaves out.

#### Scenario: A gate with one layer

- **WHEN** `main` requires `#check-static` alone, and tasks of the tree
  carry `check-fast`
- **THEN** the settings check does not fail the tree for it

#### Scenario: timber's policy beside sluice's

- **WHEN** a submission leaves `.config/timber.toml` unable to parse
- **THEN** the settings check does not open it and does not fail the
  tree for it

## REMOVED Requirements

### Requirement: Each workflow of a tree can be read

**Reason**: sluice judges its own workflows and a pool's, and a
repository's others are none of its business. A newer sluice would
otherwise stop a repository that merges today.
**Migration**: none. A broken `sluice.yml` or `sluice-pr.yml` is refused
by "The refusal of a workflow says what judged it and what mends it",
and a pool's by "A pool's workflow can take a run".

### Requirement: No workflow runs a check by steps of its own

**Reason**: the rule binds the family's repositories alone, and
`timber check` holds it where a repository asks for it.
**Migration**: a repository of the family asks for the rule in its own
`timber check` task, once timber has it.

### Requirement: A gate trusts the signer of each pool its checks are sent to

**Reason**: `[runs_on]` speaks for every branch, so it may name a pool
that `main` trusts and a bolt does not. The bolt's checks then run on
the hosts.
**Migration**: none. A check that only an untrusted pool could run is
refused by "A signer the gate trusts can give each required check".
