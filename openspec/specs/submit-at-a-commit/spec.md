# submit-at-a-commit Specification

## Purpose

A person or a tool that tested, read or signed one commit submits that commit,
and never another one that was made since. The submit names the commit, and
sluice takes it or takes nothing.

## Requirements

### Requirement: A submit can name the commit that it is for

`sluice submit --match-head-commit <commit>` SHALL submit that commit or
nothing. The commit that is compared SHALL be the one that the submission
records, at each reading of the head that sluice makes as it takes the submit.
For a branch that sluice lands on, that is the remote's commit. Without the
option, a submit SHALL take the head as sluice reads it.

#### Scenario: A commit made as the submit is taken

- **GIVEN** `unit/a` at the commit that the submit names
- **WHEN** the branch moves and `unit/a` gets another commit, between two
  readings of the submit
- **THEN** the submit is refused, naming the commit that it is for and the new
  one, and nothing is queued

#### Scenario: The branch alone moves

- **WHEN** the branch moves as the submit is taken, and `unit/a` stays at the
  commit that the submit names
- **THEN** the submission holds that commit

#### Scenario: A worktree on a branch that sluice lands on

- **GIVEN** `bolt/y` at one commit on its remote, and a worktree on `bolt/y` at
  another
- **WHEN** a submit from that worktree names the worktree's commit
- **THEN** it is refused, and names the remote's commit as the head

#### Scenario: The branch merged in

- **WHEN** the head is the commit named with a merge of the branch on top
- **THEN** the submit is refused

### Requirement: A submit for another commit changes nothing

Where the head is another commit, sluice SHALL refuse the submit with exit 2
and name both commits in full. It SHALL queue, push and open nothing, and
withdraw no earlier submission. The command that it proposes SHALL hold no
commit. Under `--json`, `error.heads` SHALL list each such head with `given`,
`expected_revision` and `head_revision`, and its `worktree` in an act of
several. No other refusal SHALL have `heads`.

#### Scenario: An earlier submission stays

- **GIVEN** a submission from `unit/a` in the queue
- **WHEN** a submit from `unit/a` names a commit that is not its head
- **THEN** it exits 2, and the earlier submission is queued as it was

#### Scenario: To a branch that takes pull requests

- **WHEN** a submit to `main`, which takes pull requests, names a commit that is
  not the head
- **THEN** no branch is pushed, no pull request is opened or changed, and the
  submission of an open one stays in the queue

### Requirement: Several worktrees have one commit each

With several worktrees, `--match-head-commit` SHALL be given once for each, in
their order, or not at all, and any other count SHALL exit 64. Where one
worktree is at another commit, sluice SHALL refuse the act whole.

#### Scenario: One of two is at another commit

- **WHEN** two worktrees are submitted with a commit each, and the second is at
  another
- **THEN** the refusal names the second worktree and both its commits, and
  neither is queued

### Requirement: The commit is named by its id

The commit SHALL be given whole, or by four or more of its first characters.
Any other text SHALL exit 64. A shortened commit SHALL be read as the one
commit on this host that begins with it, never as a tag or a branch. Where more
than one does, or none, sluice SHALL refuse the submit and name the head.

#### Scenario: Two commits begin alike

- **GIVEN** the head and another commit, which begin with the same four
  characters
- **WHEN** a submit names those four
- **THEN** it is refused, and proposes no submit

### Requirement: A submit asked again answers for the commit that it took

Where a caller's own number made a submission before, a submit under it SHALL
give that submission back where it holds the commit named, whatever the
worktree holds by then. Where it holds another, sluice SHALL refuse, and the
item of `error.heads` SHALL name that `submission`.

#### Scenario: The worktree moved on since

- **GIVEN** a submission made under a launch's number, and a later commit in its
  worktree
- **WHEN** the same number is submitted again for the first commit
- **THEN** the answer is that submission, with the first commit

### Requirement: Every submit answers with the commit that it took

A submit SHALL name the commit that it took: in words, shortened, as
`commit <commit>` on the line of its submission or of its pull request, and as
`head_revision` under `--no-wait --json`.

#### Scenario: In words and in a document

- **WHEN** `sluice submit main --no-wait` runs, in words and under `--json`
- **THEN** the words end their first line with `· commit <commit>`, and the
  document's `head_revision` is that commit in full

### Requirement: The end of a request names the commit that ended

Where a wait on a pull request that another host takes in ends as landed or
sent back, `head_revision` SHALL be the commit that landed or was sent back,
whatever commit the submit offered. While the request is undecided, it SHALL
be the commit offered. Each item of an act of several SHALL do the same.

#### Scenario: A later commit lands

- **GIVEN** a waiting submit that offered one commit, to a branch that another
  host leads
- **WHEN** another commit is pushed to the request, and that one lands
- **THEN** the document's `head_revision` is the commit that landed
  (`a_waiting_submit_names_the_commit_that_landed_on_another_host` in
  `crates/sluice/tests/in_process/requests.rs`)

### Requirement: An older host process refuses a submit that names a commit

On sluice host's socket, a submit that names a commit SHALL be asked as
`submit-commit`, and any other as `submit`. The fields and the answer are the
same. A host process that does not know `submit-commit` answers with an error
and submits nothing. sluice host SHALL refuse a `submit` that names a commit,
and a `submit-commit` that names none.

#### Scenario: A host process from before the option

- **WHEN** a host process that knows `submit` alone is asked for a submit that
  names a commit
- **THEN** it reads no request that it knows, and its answer is an error, never
  a submission
  (`an_older_host_process_refuses_a_submit_that_names_a_commit` in
  `crates/sluice/src/asks.rs`)

#### Scenario: The commit under the other name

- **WHEN** a program asks sluice host for a `submit` with `match_head_commit`
- **THEN** the answer is an error that names `submit-commit`, and nothing is
  submitted
  (`a_submit_names_its_commit_under_its_own_name_alone` in
  `crates/sluice/src/host_process/mod.rs`)

### Requirement: wt submit keeps to the commit named

`wt submit --match-head-commit <commit>` SHALL follow a submission that stands
only where the worktree's head is that commit. Otherwise it SHALL submit, and
sluice SHALL refuse it as any submit.

#### Scenario: Another commit stands

- **GIVEN** a submission queued at the worktree's head
- **WHEN** `wt submit main --match-head-commit <commit>` names another commit
- **THEN** it exits 2 with sluice's refusal, and follows and removes nothing
