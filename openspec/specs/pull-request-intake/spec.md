# pull-request-intake Specification

## Purpose

Decides which pull requests into a branch sluice submits to its queue,
and when: a pull request waits until it is out of draft and every
condition the branch's policy names holds on its head.

## Requirements

### Requirement: A branch turns pull requests on in its policy
A branch's policy SHALL accept a `[branches."<pattern>".pull_requests]`
table with `reviews`, a count of approving reviews, default 0, and
`checks`, a list of check names other systems post, default empty;
sluice's own checks are read from its results, never listed there. The
table SHALL be refused on a branch with no `remote`. The conditions
SHALL be read from the branch's revision.

#### Scenario: Pull requests need a remote
- **WHEN** a branch's policy has a `pull_requests` table and no `remote`
- **THEN** the policy is refused with a message naming the branch and `remote`

#### Scenario: A pull request cannot loosen its own conditions
- **WHEN** a pull request changes `.config/sluice.toml` to lower `reviews`
- **THEN** its conditions are still the ones on the branch's revision

#### Scenario: sluice's own check in checks
- **WHEN** `checks` names a check sluice itself posts on a request's head
- **THEN** the policy is refused, naming the check and saying sluice reads its own checks from its results
  (`a_pull_request_table_naming_sluices_own_check_is_refused` in
  `crates/sluice-core/src/policy.rs`)

### Requirement: A pull request is submitted when it is ready
On the host that takes a branch's pull requests in, each asking of the
branch's open pull requests SHALL submit every open pull request into
the branch, from a branch of the same repository, that a person opened
or a submit submitted, that is out of draft and whose head has at least
`reviews` approving reviews and a passing result for every name in
`checks`. Every other open pull request SHALL wait, and no check of
sluice's SHALL run for it (136, 137).

#### Scenario: Waiting for QA
- **WHEN** a pull request is out of draft with one approving review and `checks = ["qa/approved"]`, and `qa/approved` has not passed
- **THEN** it is not submitted; when `qa/approved` passes on its head, the next asking submits it

#### Scenario: A draft waits
- **WHEN** a pull request is a draft and every condition holds
- **THEN** it is not submitted until it is marked ready for review

#### Scenario: A pull request opened by hand
- **WHEN** a person opens a pull request into the branch from a branch of the repository, out of draft, with every condition holding
- **THEN** the next asking submits it, within the host's `discovery` interval, with no `sluice submit` run for it

#### Scenario: Reviews on an older head do not count
- **WHEN** a pull request's only approving review was given on a commit before its current head
- **THEN** it does not meet `reviews = 1`

### Requirement: An approval counts only from somebody who may push
An approving review SHALL count toward `reviews` only where its reviewer
may push to the repository, as GitHub's own protection counts it, however
sluice reads the review. An approval by anybody else SHALL count for
nothing. Where `reviews` is 0, sluice SHALL ask nothing of who approved.
Where GitHub does not answer whether a reviewer may push, the pull
request SHALL wait, and hold up none outside its group.

#### Scenario: An approval by somebody who may only read
- **WHEN** `reviews = 1` and a pull request's only approving review on its head is by somebody who may not push to the repository
- **THEN** it is not submitted, and its `sluice` check says it needs 1 review

#### Scenario: An approval by somebody who may push
- **WHEN** somebody who may push to the repository then approves the same head
- **THEN** the next asking submits it

#### Scenario: Reviews in two parts
- **WHEN** a pull request has more reviews than one query gives, and an approval in a further part is by somebody who may not push
- **THEN** it counts for nothing, as in the first part

#### Scenario: The query is refused
- **WHEN** GitHub refuses the query that reads the pull requests whole, and each is read alone
- **THEN** an approval by somebody who may not push counts for nothing

#### Scenario: Whether a reviewer may push is refused
- **WHEN** GitHub refuses to say whether one pull request's reviewer may push, and another pull request meets its conditions
- **THEN** the round names the first, which is not submitted, and submits the other

#### Scenario: A policy that asks for no review
- **WHEN** `reviews = 0` and GitHub refuses the query that reads the pull requests whole
- **THEN** a pull request is submitted with none of its reviews read

### Requirement: A pull request no person opened waits for a submit
A pull request whose author is a bot, or that GitHub names no author of,
SHALL NOT be submitted by intake until `sluice submit` submits it,
whatever its conditions. sluice's check on it SHALL say that it waits for
a submit. A pull request that a submit opened or updated SHALL wait for
its conditions alone
(`a-ready-pull-request-is-its-persons-standing-offer`).

#### Scenario: A bot's pull request
- **WHEN** a bot opens a pull request into the branch from a branch of the repository, out of draft, with every condition holding
- **THEN** no round submits it, and its `sluice` check reads `waiting: a submit`

#### Scenario: A bot's pull request, submitted
- **WHEN** `sluice submit main` then runs from that pull request's branch
- **THEN** the next round submits it once its conditions hold

#### Scenario: One that sluice's app opened
- **WHEN** a submit opened a pull request as sluice's app, and its conditions hold
- **THEN** the next round submits it

#### Scenario: An author GitHub no longer names
- **WHEN** a ready pull request's author is an account that GitHub no longer names, and no submit submitted the pull request
- **THEN** no round submits it

### Requirement: A check that skipped a draft counts for nothing
A check named in `checks` that ended skipped or neutral SHALL count as
passed on a commit that no pull request held as a draft, and for nothing
on one that a pull request did, whenever it was posted: the pull request
then waits for that system's next result
(`a-check-that-skipped-a-draft-counts-for-nothing`).

#### Scenario: A check that skipped the draft
- **WHEN** `qa/approved` ended skipped or neutral on a draft's head, and the pull request is marked ready for review at that head
- **THEN** it is not submitted, also where no pass ran while it was a draft

#### Scenario: The check runs again
- **WHEN** `qa/approved` then runs again on that head and passes
- **THEN** the next asking submits it

#### Scenario: Never a draft
- **WHEN** a pull request was never a draft and `qa/approved` ended skipped on its head
- **THEN** the check counts as passed, and the next asking submits it

### Requirement: GitHub says whether a commit stood in a draft
sluice SHALL read whether a commit stood in a draft from GitHub alone,
and only where a check in `checks` skipped: a pull request whose head it
is, open or closed, is a draft, or was marked ready for review at or
after the commit was pushed, as its branch's activity says. Where GitHub
does not say, or cannot be read, the commit SHALL be taken as one that
did.

#### Scenario: A commit pushed after the draft
- **WHEN** a commit is pushed after the pull request was marked ready for review, and `qa/approved` ends skipped on it
- **THEN** the check counts as passed

#### Scenario: GitHub does not say when the commit arrived
- **WHEN** a pull request that was a draft waits on a check that skipped, and its branch's activity on GitHub does not name its head
- **THEN** it waits

### Requirement: A pull request is queued at the priority its submit named
Intake SHALL submit a pull request at the priority its description
names, whichever host the submit ran on, and at 0 where it names none.
A group's pull requests SHALL be submitted at the one priority their
submit named; where a person's edit makes them differ, at the highest.

#### Scenario: An urgent fix after a bolt
- **WHEN** a bolt is submitted to `main` by a pull request with no priority, then a fix by another with `--priority 5`, before either is under test
- **THEN** the fix is tested first

#### Scenario: Opened by hand
- **WHEN** a person opens a pull request whose description names no priority
- **THEN** its submission has priority 0

#### Scenario: A group taken in later
- **WHEN** a group submit with `--priority 5` was refused for want of reviews, and its pull requests are then approved and marked ready for review
- **THEN** the next round submits them all at priority 5

### Requirement: Pull requests from forks are never submitted
A pull request whose head is in another repository SHALL never be
submitted, whatever its conditions.

#### Scenario: A fork's pull request
- **WHEN** a pull request from a fork is out of draft and every condition holds
- **THEN** it is never submitted

### Requirement: A changed pull request leaves the queue
A submitted pull request SHALL be withdrawn when its head changes, when
it is moved back to draft, or when it is closed, merged by hand without
its head reaching the branch included. After a new head, a pull request
opened by hand SHALL wait for its conditions on that head; one a submit
opened SHALL be marked a draft and wait for its submitter's act.

#### Scenario: A new commit while queued
- **WHEN** a commit is pushed to a submitted pull request a person opened by hand
- **THEN** its submission is withdrawn, the submissions behind it are tested without it, and it is submitted again only once its conditions hold on the new head

#### Scenario: A new commit on a pull request a submit opened
- **WHEN** a commit that no submit pushed reaches a submitted pull request that `wt submit` opened, such as a fix another submission landed on its branch
- **THEN** its submission is withdrawn, sluice marks the pull request a draft, and no later round submits it, whatever its conditions

#### Scenario: Closed while queued
- **WHEN** a submitted pull request is closed
- **THEN** its submission is withdrawn

### Requirement: A pull request sent back is not resubmitted unchanged
A pull request opened by hand whose submission was blamed for a failure,
removed for a conflict, or withdrawn by the operator or a planner SHALL
be submitted again only on a new head, or after it is moved to draft and
back to ready for review on the same head.

#### Scenario: Blamed, then retried
- **WHEN** a hand-opened pull request's submission is blamed, and its author marks it draft and then ready again without new commits
- **THEN** the next round submits the same head again

#### Scenario: Blamed and left alone
- **WHEN** a hand-opened pull request's submission is blamed and nothing changes on it
- **THEN** no later round submits it again

#### Scenario: Withdrawn by the operator, opened by hand
- **WHEN** the operator runs `sluice withdraw` on the submission of a pull request a person opened by hand, and nothing changes on it
- **THEN** no later round submits it again, however long its conditions hold

#### Scenario: Withdrawn by the operator, then retried by its author
- **WHEN** the operator withdrew a hand-opened pull request's submission, and its author marks it draft and then ready again without new commits
- **THEN** the next round submits the same head again once its conditions hold

#### Scenario: Withdrawn by the operator, then a new commit
- **WHEN** the operator withdrew a hand-opened pull request's submission, and its author pushes a new commit
- **THEN** the next round submits the new head once its conditions hold

### Requirement: A pull request a submit opened comes back only on its submitter's act
A pull request a submit opened or updated is one whose description
names its agent. When its submission is withdrawn, blamed, timed out or
removed for a conflict, sluice SHALL mark it a draft. No round SHALL
submit it again until a submit marks it ready for review, or a person
does on GitHub, after the submission left. That holds on any head,
the one sent back included.

#### Scenario: Refused, then its branch moves
- **WHEN** a pull request `wt submit` opened is removed for a conflict, and another submission lands a fix on its branch so its head moves
- **THEN** it is a draft, no round submits it, and nothing lands in its agent's name

#### Scenario: Blamed, then submitted again on the same head
- **WHEN** a pull request `wt submit` opened is blamed, and its agent runs `wt submit` again with no new commits
- **THEN** the next round submits the same head and its checks run again

#### Scenario: Timed out, then submitted again on the same head
- **WHEN** a pull request `wt submit` opened is blamed because the branch's time limit ended its run, and its agent runs `wt submit` again with no new commits
- **THEN** the next round submits the same head and its checks run again

#### Scenario: Marked ready by a person
- **WHEN** a pull request `wt submit` opened was sent back and marked a draft, and a person marks it ready for review on GitHub
- **THEN** the next round submits it once its conditions hold

#### Scenario: Withdrawn by the operator
- **WHEN** the operator runs `sluice withdraw` on the submission of a pull request `wt submit` opened
- **THEN** sluice marks the pull request a draft and no later round submits it until a submit or a person marks it ready

#### Scenario: Held when it cannot be marked a draft
- **WHEN** a pull request `wt submit` opened is sent back and GitHub refuses to mark it a draft
- **THEN** no round submits it, its `sluice` check says it waits for the next submit, and each later round tries the draft again

### Requirement: A pull request sluice cannot read holds no other
When a round cannot fetch an open pull request's head, or cannot read
its reviews, checks or timeline, draft or ready, it SHALL NOT submit it
that round, and SHALL go on to the branch's other pull requests,
submitting, forecasting and posting each as it would have been. It
SHALL read that pull request again each round until it can be read or
it is closed, and SHALL say what failed, naming `pull/<n>`, as a
standing intake failure is said (128).

#### Scenario: GitHub serves no head for one of two pull requests
- **WHEN** two pull requests are open into `main`, out of draft, every condition holding, and GitHub serves no head for the first, whose branch is gone, and `sluice step main` runs
- **THEN** its warning names the first and the failed fetch, and the second is submitted, its combination formed and its state posted

#### Scenario: Read again until GitHub serves its head
- **WHEN** a pull request's head could not be fetched for ten passes, and later its branch is pushed again so GitHub serves its head
- **THEN** each `sluice step` until then names it in a warning, main's log holds one `read-refused` line marked `intake` for it, and the first round after submits it

#### Scenario: Closed, it is no longer read
- **WHEN** a pull request whose head could not be fetched is closed
- **THEN** no later round names it

#### Scenario: A draft whose head cannot be fetched
- **WHEN** a draft's head cannot be fetched and another pull request is ready with every condition holding, and `sluice step main` runs
- **THEN** its warning names the draft, and the other pull request is submitted

#### Scenario: Reviews that cannot be read
- **WHEN** the policy names `reviews = 1`, GitHub answers an error for one pull request's reviews, another pull request has its review, and `sluice step main` runs
- **THEN** its warning names the first and the failed read, the first is not submitted, and the second is submitted

### Requirement: A failure that is no one pull request's still ends intake
A failure that is no single pull request's, such as listing the
branch's pull requests or reading its records, SHALL end that branch's
intake for the round, said as a standing intake failure is said, and
the round SHALL still land what is queued.

#### Scenario: GitHub's list of pull requests fails
- **WHEN** GitHub answers an error for the list of `main`'s open pull requests, and `sluice step main` runs
- **THEN** its warning says intake of `main` failed, no pull request is submitted or withdrawn, and a submission already queued is still tested and landed

### Requirement: A group's pull requests are taken together

Intake SHALL take the pull requests a group's marks bind only all
together, in one pass and one write, in the group's order, once every
one of them is open, out of draft and meets its conditions on the head
it was marked at. Until then each SHALL wait, its state naming the pull
requests of its group it waits for. The group SHALL bind a pull request
only until it is first submitted at that head.

#### Scenario: Two of three are ready

- **WHEN** a group submit of three was refused for want of reviews, leaving three drafts marked as one group, a reviewer approves the first two, and a person marks all three ready for review
- **THEN** none is submitted, and each of the first two says it waits for the third; once the third is approved, the next round submits all three in the group's order and the first combination formed holds all three

#### Scenario: A round between the opens

- **WHEN** `sluice run` is running for `main` while three pull requests marked as one group are opened by hand, their conditions all holding
- **THEN** no round submits the first before the third is open, and the first combination formed holds all three

#### Scenario: One of the group cannot be read

- **WHEN** GitHub refuses to say whether the approver of one of a group may push, and the others meet their conditions
- **THEN** the round names that one and submits none of the group, and each of the others says it waits for it

#### Scenario: One of the group is closed

- **WHEN** one pull request of a group is closed before the group is submitted, and a person has marked the others ready for review
- **THEN** the others are not submitted and say they wait for it, until a new submit names them again

### Requirement: A new head on one of a submitted group withdraws that one alone

Once a group's pull requests are submitted, by intake or by the act
itself, a new head on one SHALL withdraw that submission alone; one a
submit opened SHALL be marked a draft and wait for its submitter's act,
as any pull request a submit opened does, and the others SHALL stay
queued (120, 125).

#### Scenario: Each its own after it is taken

- **WHEN** a group's three pull requests were submitted together and a commit no submit made is pushed to the second
- **THEN** only the second's submission is withdrawn and the second is marked a draft; the first and third are tested without it and land, and no round submits the second until its submitter submits it again or a person marks it ready for review

### Requirement: A pull request whose head the branch holds is not withdrawn
A submitted pull request that leaves the open pull requests because the
branch, as that pass fetched it, holds its head SHALL NOT be withdrawn:
its work landed, by whichever landing took it, and the round lands its
submission as that landing (122, 5).

#### Scenario: Landed by another queue while queued
- **WHEN** a submitted pull request is under test, and another queue of the branch, a second copy of the repository, lands its head, so GitHub calls it merged
- **THEN** its submission is not withdrawn: it is landed as that queue's landing commit, its run ended, nothing more lands of it, and `sluice wait` on it exits 0

### Requirement: A standing intake failure is said once for each cause and host
A cause of an intake failure, what intake asked and the words it was
refused with, SHALL be said by the host process once while it stands on
that host, at the pass that logs it on the branch, and never again
until it has ended, whether the process restarted or not, which is read
from what the records seam keeps and from no process's memory. A
`sluice step` SHALL print every warning its round's intake met, each
time (128; rules core.11, core.14, core.28).

#### Scenario: Forty passes refused alike
- **WHEN** GitHub refuses main's list of pull requests with the same words for forty passes of the host process, which restarts once among them
- **THEN** the host process's log says it once, and main's log holds one `read-refused` line marked `intake` for it

#### Scenario: A step beside them
- **WHEN** that refusal stands and `sluice step main` runs twice
- **THEN** each step prints the warning on stderr, and main's log gains no line for it

#### Scenario: A submit's own intake
- **WHEN** that refusal stands and `sluice submit main --no-wait` runs on the host that keeps main
- **THEN** the submit prints the warning on its stderr, and main's log gains no line for it

### Requirement: A run on a pull request's head counts toward its combination

A run of `sluice-pr.yml` on a pull request's head, signed by
`sluice.yml`'s sign job on the branch the forge signer names, SHALL be
recorded under its keys and systems as any run is, and a combination
that shares a key on a system SHALL read that result without running the
check again (15, 113). A head run signed by a signer the branch does not
trust SHALL count for nothing.

#### Scenario: Passed before it was ready (S40)

- **WHEN** a pull request's head passed `cli:build` on three systems on
  the pool, and it is submitted behind one submission that changes no
  input of `cli:build`
- **THEN** its combination reads the three passes by key and runs only
  the checks the submission ahead changes
  (`s40_a_pull_requests_head_runs_count_by_key` in
  `crates/sluice-conformance/tests/conformance/peers.rs`)

#### Scenario: A head run by a signer the branch does not trust

- **WHEN** a pull request's head was run and signed by a signer `main`
  does not trust
- **THEN** its combination runs every required check as if the head had
  never been run
  (`a_head_run_by_an_untrusted_signer_counts_for_nothing` in
  `crates/sluice-conformance/tests/conformance/peers.rs`)

### Requirement: A pull request table in a policy with no signers refuses its branch alone

A branch's `pull_requests` table SHALL refuse that branch alone, naming
`[signers]` and `sluice init actions`, in a policy that names no
`[signers]`; the policy's other branches SHALL be read as before (56,
137, S64).

#### Scenario: Pull requests need signers

- **WHEN** main's policy has a `pull_requests` table and `remote =
  "origin"`, names no `[signers]`, and gives `bolt/*` a table too
- **THEN** a `sluice submit main` exits 2 naming main, `[signers]` and
  `sluice init actions`, pushes and opens nothing, and a submission to
  `bolt/x` is tested and lands

#### Scenario: Status shows the refusal

- **WHEN** main is so refused
- **THEN** `sluice status main` prints the refusal, and `sluice
  overview` names main with it
