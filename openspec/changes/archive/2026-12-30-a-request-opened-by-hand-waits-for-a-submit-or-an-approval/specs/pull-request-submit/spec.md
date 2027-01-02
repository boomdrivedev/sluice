# Spec Delta

## ADDED Requirements

### Requirement: A submit that lacks the pull request's head is refused
Where the head a submit would send does not hold the current head of each pull
request open from its branch, into whichever branch it is, the submit SHALL be refused, exit 2, before it edits, pushes,
withdraws or marks anything, but for the submitter's own work.
It SHALL give the count of the commits missing, the first ten by id and
subject, and say to take them in and submit again. A commit that reaches the
branch after that read SHALL refuse the push.

#### Scenario: Another's commit on the branch
- **WHEN** an agent's pull request is open, another person pushes `Fix the lock` to its branch, and the agent, whose worktree lacks that commit, runs `wt submit main --no-wait`
- **THEN** it exits 2 naming that commit's id and `Fix the lock`, and the branch on the remote, the description, the draft mark and the submission are as they were

#### Scenario: The commit taken in
- **WHEN** the agent then merges that commit into the worktree's branch and submits again
- **THEN** the pull request is at the worktree's head, and that head is offered

#### Scenario: Pushed during the submit
- **WHEN** a commit reaches the pull request's branch after the submit read its head and before it pushes
- **THEN** the push is refused, the commit stays on the branch, and no head is offered

#### Scenario: A pull request into another branch
- **WHEN** `unit/x` has a pull request into `bolt/x` with another person's commit on it, and an agent whose worktree lacks that commit submits `unit/x` into `main`
- **THEN** the submit is refused naming that commit, and nothing is pushed

#### Scenario: One of a group
- **WHEN** a group submit names two worktrees, and the second lacks its pull request's head
- **THEN** nothing is pushed for either, and the refusal names the second worktree

### Requirement: A submit with no pull request open overwrites no commit
Where no pull request is open from the branch, the submit SHALL be refused in
the same way where its head lacks what the remote's branch of that name holds
and the branch submitted to does not. A commit that reaches the branch after
that read, or a branch that appears after it, SHALL refuse the push.

#### Scenario: No pull request opened yet, or a closed one
- **WHEN** no pull request is open from `unit/x`, another person's `Fix the lock` is on that branch on the remote, and an agent whose worktree lacks it submits `unit/x`
- **THEN** the submit exits 2 naming that commit, nothing is pushed, and no pull request is opened

#### Scenario: The branch is not on the remote
- **WHEN** the remote holds no branch `unit/x`, and an agent submits it
- **THEN** the branch is pushed, and a pull request is opened from it

### Requirement: A submitter may rebase its own submitted work
A submit whose head lacks the head that its branch holds SHALL go on where
sluice's record of a submit on that head, a refused group act's too, names the
submitter as sluice would now, or names nobody where it may post no name, and
the worktree's own branch held that head. The push SHALL replace that head
alone. Where any of these cannot be read, the submit SHALL be refused.

#### Scenario: A rebased branch
- **WHEN** an agent submits a branch, rebases or amends it in the same worktree, and submits again
- **THEN** the pull request is at the rebased head, and that head is offered

#### Scenario: A rebased branch with a person's commit on it
- **WHEN** an agent submits a branch, a person pushes a commit to it, and the agent rebases its own copy, which lacks that commit, and submits again
- **THEN** the submit is refused, naming the person's commit, and the branch on the remote is as it was

#### Scenario: Amended after its pull request was closed
- **WHEN** an agent's pull request is closed, and the agent amends the branch in the same worktree and submits again
- **THEN** the branch is at the amended head, and a pull request is opened there

#### Scenario: Amended after a refused group submit
- **WHEN** a group submit is refused for want of a review, and the agent amends one of its branches and submits it alone
- **THEN** the pull request is at the amended head, and that head is offered

#### Scenario: A submitter named by an address
- **WHEN** a submitter named `ann@laptop` submits a branch, rebases it in the same worktree and submits again
- **THEN** the pull request is at the rebased head, and GitHub shows that name nowhere

#### Scenario: Two submitters of one name
- **WHEN** two people work on `unit/review` in two repositories with no agent named, the first submits a commit, and the second, whose branch never held it, submits another
- **THEN** the second submit is refused, naming the first one's commit

### Requirement: A submitter with no public name keeps its submission
A submitter whose name sluice may not post SHALL withdraw and amend, from the
worktree whose branch held the head, the submission it made there, though the
submission names its pull request's author. Nobody else SHALL by that.

#### Scenario: Withdrawn by its submitter
- **WHEN** `ann@laptop` submits a branch and runs `sluice withdraw <id> --as ann@laptop` in its worktree
- **THEN** the submission is withdrawn, and the same command as `bob@laptop` is refused

### Requirement: A submit that could not offer its head says so
Where GitHub refuses sluice's record of a submit after the head was pushed,
the submit SHALL fail, saying that the head was pushed and not offered and
that the same submit offers it. It SHALL mark nothing ready for review.

#### Scenario: GitHub refuses the check
- **WHEN** GitHub refuses the check run that a submit posts, and then takes it when the same submit runs again
- **THEN** the first submit fails and no round submits the head, and the second offers it

## MODIFIED Requirements

### Requirement: submit opens or updates a pull request
`sluice submit <branch>` and `wt submit <branch>`, to a branch with
`pull_requests`, SHALL open a pull request into the branch from the agent's
branch, or update the one open from it, SHALL offer the head submitted, and
SHALL mark it ready for review there. They SHALL NOT submit the pull request:
it waits for its conditions like any other (1, 120, 124).

#### Scenario: First submit
- **WHEN** an agent runs `wt submit main` from a worktree on `unit/review` and `main` has `pull_requests`
- **THEN** `unit/review` is on the remote, an open pull request from it into `main` exists, and the output names the pull request and what it waits for

#### Scenario: Submit again
- **WHEN** the agent commits again and runs `wt submit main` from the same worktree
- **THEN** the same pull request now has the new head, and no second pull request is opened

#### Scenario: Submit a draft sluice made
- **WHEN** sluice marked the agent's pull request a draft after it was sent back, and the agent runs `wt submit main`
- **THEN** the pull request is ready for review at the head pushed, and the next round submits it once its conditions hold

#### Scenario: Submitted by the operator's ops
- **WHEN** a pull request an agent opened was sent back, and the operator's ops runs `sluice submit main` from a worktree on the same branch
- **THEN** the pull request is ready for review at the head pushed, the submission the next round makes once its conditions hold names ops as its agent

### Requirement: A pull request carries the priority its submit named
`sluice submit` and `wt submit` SHALL name the submit's `--priority` in
sluice's record on the head, which decides, and among sluice's marks in the
description, for a reader. The description SHALL name none where the submit
names none, or 0. Where the pull request's submission is queued at another
priority and not landing, the submit SHALL withdraw that submission itself,
and it SHALL be taken in again at the priority named.

#### Scenario: Named at a submit
- **WHEN** an agent runs `sluice submit main --no-wait --priority 5`
- **THEN** the pull request's description holds the line `<!-- sluice: priority=5 -->`, and a later submit that names no priority drops it

#### Scenario: Another priority while queued
- **WHEN** an agent's pull request is queued at 0, and the agent runs `sluice submit main --no-wait --priority 5` with nothing committed since
- **THEN** its submission at 0 is withdrawn, and the next round queues the same head at 5

### Requirement: A pull request's description holds its commits' messages whole
The description of a pull request `sluice submit` or `wt submit` opens
or updates, but for one a person wrote, SHALL hold the message of each commit between the branch it
lands on and the head submitted, whole and oldest first, a blank line
between them, followed by sluice's marks, whenever that fits GitHub's
limit of 65,536 characters (C.5 pull request).

#### Scenario: Every message fits
- **WHEN** an agent's branch holds three commits whose messages total a few hundred characters, and the agent runs `wt submit main --no-wait`
- **THEN** the pull request's description is the three messages, whole and oldest first, then the line naming the agent, and holds no line counting more commits

### Requirement: A submit again writes the description for its new head
A submit that updates an open pull request SHALL write its description as
these requirements say for the head it submits, in place of the one it had,
before that head is pushed, and SHALL leave it as it is when it already reads
so. A description that a person wrote or edited SHALL keep its text, and only
sluice's marks in it SHALL be replaced.

#### Scenario: A new commit, submitted again
- **WHEN** an agent's pull request was opened at one commit, the agent commits again with the message `Add the second file`, and runs `wt submit main --no-wait`
- **THEN** the pull request's description holds both messages, oldest first, then the line naming the agent

#### Scenario: Submitted again at the same head
- **WHEN** an agent runs `wt submit main --no-wait` twice with no commit between
- **THEN** the second submit does not edit the pull request's description

#### Scenario: A description a person wrote
- **WHEN** a person opened a pull request from `unit/review` described `Reviewers: start at cards.rs`, and an agent on `unit/review` runs `wt submit main --no-wait` twice
- **THEN** the description still begins `Reviewers: start at cards.rs`, then holds one line naming the agent, and holds no commit's message

#### Scenario: A description a person edited
- **WHEN** a submit opened a pull request, a person rewrote its description, and the agent submits a new commit
- **THEN** the description keeps the person's text, and sluice's marks follow it

### Requirement: A pull request a person opened keeps its title
A submit that updates a pull request a person opened SHALL NOT change its
title or the text of its description, whether or not the submit gives a
subject; it adds sluice's marks and marks the request ready as it does for
any request (120, C.5 pull request).

#### Scenario: A subject on a request opened by hand
- **WHEN** a person opened a pull request from `unit/review` titled `Review cards, first pass`, and an agent on `unit/review` runs `wt submit main --no-wait --subject "Batch review cards"`
- **THEN** the pull request is still titled `Review cards, first pass`, its description keeps the person's text, and it is ready for review at the head submitted
