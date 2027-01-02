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
branch's open pull requests SHALL submit every one from a branch of the same
repository that is out of draft and whose head has a word, at least
`reviews` approving reviews and a passing result for every name in `checks`.
To open a pull request, or to mark it ready, SHALL be no word. Every other
one SHALL wait, and no check of sluice's SHALL run for it (136, 137).

#### Scenario: Waiting for QA
- **WHEN** a pull request is out of draft with one approving review and `checks = ["qa/approved"]`, and `qa/approved` has not passed
- **THEN** it is not submitted; when `qa/approved` passes on its head, the next asking submits it

#### Scenario: A draft waits
- **WHEN** a pull request is a draft and every condition holds
- **THEN** it is not submitted until it is marked ready for review

#### Scenario: A pull request opened by hand
- **WHEN** a person opens a pull request into the branch from a branch of the repository, out of draft, where the policy asks for no review and no check
- **THEN** no round submits it or runs a check of sluice's for it, and its `sluice` check reads `waiting: needs a submit or an approval`

#### Scenario: A pull request opened by hand, then approved
- **WHEN** somebody who may push to the repository then approves its head
- **THEN** the next asking submits it in the name of who approved, within the host's `discovery` interval, with no `sluice submit` run for it

#### Scenario: Reviews on an older head do not count
- **WHEN** a pull request's only approving review was given on a commit before its current head
- **THEN** it does not meet `reviews = 1`

### Requirement: An approval counts only from somebody who may push
An approving review SHALL count, toward `reviews` and as a word, only where
its reviewer may push to the repository, as GitHub's own protection counts
it, however sluice reads the review. An approval by anybody else SHALL count
for nothing. Where `reviews` is 0 and a submit offered the head, sluice SHALL
ask nothing of who approved. Where GitHub does not answer whether a reviewer
may push, the pull request SHALL wait, and hold up none outside its group.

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
- **WHEN** `reviews = 0`, a submit offered a pull request's head, and GitHub refuses the query that reads the pull requests whole
- **THEN** the pull request is submitted with none of its reviews read

#### Scenario: A reader approves where no review is asked for
- **WHEN** `reviews = 0`, no submit offered a pull request's head, and somebody who may not push approves it
- **THEN** no round submits it, and its `sluice` check still says it needs a submit or an approval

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
Intake SHALL submit a pull request at the priority that sluice's record of
the submit on its head names, whichever host the submit ran on, and at 0
where there is none. A priority in the description SHALL decide nothing. A
group's pull requests SHALL be submitted at the one priority their submit
named.

#### Scenario: An urgent fix after a bolt
- **WHEN** a bolt is submitted to `main` by a pull request with no priority, then a fix by another with `--priority 5`, before either is under test
- **THEN** the fix is tested first

#### Scenario: Opened by hand
- **WHEN** a person opens a pull request whose description holds the line `<!-- sluice: priority=5 -->`, and somebody who may push approves it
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
A submitted pull request SHALL be withdrawn when its head changes, when it is
moved back to draft, or when it is closed, merged by hand without its head
reaching the branch included. After a new head it SHALL wait for a word for
that head, as well as for its conditions. sluice SHALL also mark a draft one
that its app opened.

#### Scenario: A new commit while queued
- **WHEN** a commit is pushed to a submitted pull request a person opened by hand
- **THEN** its submission is withdrawn, the submissions behind it are tested without it, and it is submitted again only once a submit offers the new head, or somebody who may push approves it, and its conditions hold there

#### Scenario: A new commit on a pull request a submit opened
- **WHEN** a commit that no submit pushed reaches a submitted pull request that `wt submit` opened, such as a fix another submission landed on its branch
- **THEN** its submission is withdrawn, sluice marks the pull request a draft, and no later round submits it until its new head has a word, whatever its conditions

#### Scenario: Closed while queued
- **WHEN** a submitted pull request is closed
- **THEN** its submission is withdrawn

### Requirement: A pull request sent back is not resubmitted unchanged
A pull request whose submission was withdrawn SHALL be submitted again at that
head only on a submit or an approval after it left, whoever withdrew it and
whoever opened the pull request. One blamed, timed out, removed for a conflict
or turned into a draft SHALL also come back once somebody who may push marks
it ready after it left (`sluice-submits-in-a-submitters-name-only-on-that-submitters-act@b495bd37f45c`).

#### Scenario: Blamed, then retried
- **WHEN** a hand-opened pull request's submission is blamed, and somebody who may push marks it draft and then ready again without new commits
- **THEN** the next round submits the same head again

#### Scenario: Blamed, then marked ready by somebody who may only read
- **WHEN** a hand-opened pull request's submission is blamed, and its author, who may not push to the repository, marks it draft and then ready again
- **THEN** no round submits it, and its `sluice` check still says it failed

#### Scenario: Blamed and left alone
- **WHEN** a hand-opened pull request's submission is blamed and nothing changes on it
- **THEN** no later round submits it again

#### Scenario: Withdrawn by the operator, opened by hand
- **WHEN** the operator runs `sluice withdraw` on the submission of a pull request a person opened by hand, and nothing changes on it
- **THEN** no later round submits it again, however long its conditions hold

#### Scenario: Withdrawn by the operator, then retried by its author
- **WHEN** the operator withdrew a hand-opened pull request's submission, and its author marks it draft and then ready again without new commits
- **THEN** no round submits it, and its `sluice` check still says who withdrew it

#### Scenario: Withdrawn by the operator, then approved again
- **WHEN** the operator withdrew a hand-opened pull request's submission, and somebody who may push then approves the same head
- **THEN** the next round submits the same head again once its conditions hold

#### Scenario: Withdrawn by the operator, then a new commit
- **WHEN** the operator withdrew a hand-opened pull request's submission, and its author pushes a new commit
- **THEN** no round submits the new head until a submit offers it or somebody who may push approves it

#### Scenario: Withdrawn by its own agent
- **WHEN** the agent that submitted a pull request runs `sluice withdraw` on its submission, and the pull request stays ready for review, or a person marks it ready again
- **THEN** no round submits that head until a submit offers it again or somebody who may push approves it after the withdrawal

### Requirement: A pull request a submit opened comes back only on its submitter's act
A pull request a submit opened is one whose author is sluice's app. When its
submission leaves the queue without landing, sluice SHALL mark it a draft,
unless a person closed it. No round SHALL submit a drafted one again until it
is ready for review and a submit offered its head, or somebody who may push
approved it, after the submission left. Unless it was withdrawn, a ready mark
at that head by somebody who may push SHALL do as well.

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
- **WHEN** a pull request `wt submit` opened was blamed and marked a draft, and somebody who may push marks it ready for review on GitHub at the same head
- **THEN** the next round submits it once its conditions hold

#### Scenario: Marked ready by a person on a new head
- **WHEN** a commit that no submit pushed reached that pull request, and a person marks it ready for review
- **THEN** no round submits it, and its `sluice` check says it needs a submit or an approval

#### Scenario: Withdrawn by the operator
- **WHEN** the operator runs `sluice withdraw` on the submission of a pull request `wt submit` opened
- **THEN** sluice marks the pull request a draft and no later round submits it on a person's ready mark alone, until a submit offers its head or somebody who may push approves it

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
Intake SHALL take the pull requests that sluice's record of a group act binds
only all together, in one pass and one write, in the group's order, once each
is open, out of draft, has a word and meets its conditions at the head of the
record. Until then each SHALL wait, its state naming those of its group it
waits for. A description's marks SHALL bind none. The group SHALL bind a pull
request only until it is first submitted at that head.

#### Scenario: Two of three are ready

- **WHEN** a group submit of three was refused for want of reviews, leaving three drafts marked as one group, a reviewer approves the first two, and a person marks all three ready for review
- **THEN** none is submitted, and each of the first two says it waits for the third; once the third is approved, the next round submits all three in the group's order and the first combination formed holds all three

#### Scenario: A round between the opens

- **WHEN** a group submit of three was refused for want of reviews, each is then approved, and `sluice run` is running for `main` while a person marks the three ready for review one after another
- **THEN** no round submits the first before the third is ready, and the first combination formed holds all three

#### Scenario: A group written by hand

- **WHEN** a person writes a group's mark into the descriptions of two pull requests, and somebody who may push approves the first
- **THEN** the first is submitted alone once its conditions hold

#### Scenario: One of the group cannot be read

- **WHEN** GitHub refuses to say whether the approver of one of a group may push, and the others meet their conditions
- **THEN** the round names that one and submits none of the group, and each of the others says it waits for it

#### Scenario: One of the group is closed

- **WHEN** one pull request of a group is closed before the group is submitted, and the others are approved and marked ready for review
- **THEN** the others are not submitted and say they wait for it, until a new submit names them again

### Requirement: A new head on one of a submitted group withdraws that one alone
Once a group's pull requests are submitted, by intake or by the act itself, a
new head on one SHALL withdraw that submission alone. One that sluice's app
opened SHALL be marked a draft, and it SHALL wait for a word for its new
head, as any pull request does. The others SHALL stay queued (120, 125).

#### Scenario: Each its own after it is taken

- **WHEN** a group's three pull requests were submitted together and a commit no submit made is pushed to the second
- **THEN** only the second's submission is withdrawn and the second is marked a draft; the first and third are tested without it and land, and no round submits the second until its submitter submits it again, or somebody who may push approves its new head and it is marked ready for review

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

### Requirement: A pull request's submission is the worktree's on the branch it was opened from

A pull request's submission SHALL record the request, `pull/<n>`, as its
work and the branch that the request was opened from as its `from.head`,
and no path and no session of a worktree. The home view, `sluice` with no
command, SHALL show it as the submission of the worktree on that branch,
where sluice lands on that branch nowhere, and of no other worktree
(`a-pull-requests-submission-is-the-worktrees-on-the-branch-it-was-opened-from`).

#### Scenario: The home view on the request's branch

- **WHEN** submission 1 is a pull request's opened from `unit/a`, and
  `sluice` runs in the worktree on `unit/a` and in the one on `unit/b`
- **THEN** the first shows submission 1 as its own, and the second shows
  none
  (`home_shows_a_pull_requests_submission_to_the_worktree_it_was_opened_from`
  in `crates/sluice/tests/in_process/cli.rs`)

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

### Requirement: A pull request waits for a word for its head
A word SHALL be a submit that offered the head into that branch, or an
approval of that head by somebody who may push, as many as `reviews` where it
asks for more than one. A word SHALL stand for that pull request at that head
into that branch alone, whoever opened the pull request, and SHALL stand while the pull
request waits for a review or another system's check. While there is none,
sluice's check SHALL say so (`a-ready-pull-request-is-its-persons-standing-offer@5b5666c28e93`).

#### Scenario: A mark written by hand
- **WHEN** a person opens a ready pull request whose description holds `<!-- sluice: agent=crw-1 -->`, every condition holding, and no submit offered its head
- **THEN** no round submits it, and its `sluice` check reads `waiting: needs a submit or an approval`

#### Scenario: The marks taken out
- **WHEN** a submit offered a pull request's head, and a person then removes every mark of sluice's from its description
- **THEN** the next round submits it once its conditions hold, its submission naming who submitted

#### Scenario: A submit that waits for a review
- **WHEN** `reviews = 1`, a submit offered a pull request's head, and somebody who may push approves it a day later
- **THEN** the next asking submits it in the submitter's name, with no other submit

#### Scenario: A bot's pull request
- **WHEN** a bot opens a ready pull request, `sluice submit main` runs from its branch, and the bot then pushes another commit
- **THEN** the first head is submitted once its conditions hold and withdrawn at the push, and no round submits the second head until it has a word of its own

#### Scenario: Another base
- **WHEN** a submit offered a pull request's head into `main`, and a person sets its base to `bolt/x`, which takes pull requests
- **THEN** no round of `bolt/x` submits it until a submit offers it into `bolt/x`, or somebody who may push approves it after the change of base

#### Scenario: A second pull request at the same head
- **WHEN** a submitted pull request is withdrawn and closed, and somebody opens another from the same branch at the same head
- **THEN** no round submits the second until a submit offers it, or somebody who may push approves it

#### Scenario: Ready marked on a new head
- **WHEN** a pull request's offered head is followed by a commit that no submit pushed, and a person marks it ready for review
- **THEN** no round submits it until that commit has a word

### Requirement: A submit's word is read from sluice's own check
A submit SHALL write its word on the head as a check run of sluice's app,
`sluice / submit into <branch>`, neutral, which holds the pull request, the
head, the branch, who submitted, the priority and the group. The host that
takes the branch's pull requests in SHALL read a submit's word from such a run
alone, whichever host submitted. Nothing in a description SHALL decide who
submitted, the priority or the group (`a-ready-pull-request-is-its-persons-standing-offer@5b5666c28e93`).

#### Scenario: Submitted on another host
- **WHEN** host `b` leads `main`, and `sluice submit main --no-wait` on host `a` opens `#12`, its conditions holding
- **THEN** `b`'s next asking submits `#12`, its submission naming the agent that submitted on `a`

#### Scenario: A check of the same name by another app
- **WHEN** another app posts a check run named `sluice / submit into main` on a hand-opened pull request's head, with the words sluice's own would hold
- **THEN** no round submits the pull request

#### Scenario: What GitHub shows
- **WHEN** `crw-1` submits a head into `main`
- **THEN** the head has a check `sluice / submit into main`, neutral, titled `submitted by crw-1`, and it counts as a pass of nothing

### Requirement: Only a submit offers a request from a branch sluice lands on
For a pull request whose head is on a branch that sluice lands on, such as a
bolt's, neither an approval nor a ready mark SHALL be a word, whoever opened
it. Only a submit SHALL offer it, and its approvals SHALL still count toward
`reviews` (`a-ready-pull-request-is-its-persons-standing-offer@5b5666c28e93`).

#### Scenario: A bolt's pull request approved
- **WHEN** a person opens a ready pull request from `bolt/x`, which sluice lands on, into `main`, and somebody who may push approves it
- **THEN** no round submits it, and its `sluice` check reads `waiting: needs a submit`

#### Scenario: A bolt's pull request submitted
- **WHEN** `sluice submit main --head bolt/x` then runs
- **THEN** the next round submits it

### Requirement: GitHub's timeline says whether a person took a request out
Where a pull request's submission left the queue with no verdict, sluice SHALL
read from GitHub's timeline whether anybody but its app turned the pull
request into a draft, or closed it, after it was submitted and before the
submission left, where it was not marked ready or opened again before then.
One turned into a draft SHALL come back on a ready mark by
somebody who may push. One closed SHALL keep its word. Any other, and one
whose timeline does not say, SHALL be taken as withdrawn.

#### Scenario: Turned into a draft
- **WHEN** a person turns a queued pull request into a draft, its submission is withdrawn, and somebody who may push marks it ready again at the same head
- **THEN** the next round submits it once its conditions hold

#### Scenario: Closed and opened again
- **WHEN** a person closes a queued pull request that a submit offered, its submission is withdrawn, and the person opens it again at the same head, ready for review
- **THEN** the next round submits it once its conditions hold

#### Scenario: Closed and opened again before sluice asked
- **WHEN** a person closes a queued pull request and opens it again between two askings, and its own agent withdraws it later
- **THEN** no round submits it until a submit offers it, or somebody who may push approves it

#### Scenario: The timeline cannot be read
- **WHEN** a person turns a queued pull request into a draft and marks it ready again, and GitHub refuses its timeline
- **THEN** no round submits it until a submit offers it, or somebody who may push approves it

### Requirement: An approval taken back takes its pull request out
A queued pull request SHALL leave the queue, as a withdrawal does, once fewer
approvals of its head count than `reviews`, or once no submit and no approval
offers it. An approval SHALL count while it is not dismissed, no later request
for changes by the same person follows it, and that person may push. The pull
request SHALL stay out of draft, SHALL be blamed for nothing, and SHALL come
back only by a new approval or a submit.

#### Scenario: The only approval dismissed
- **WHEN** `reviews = 0`, an approval alone offered a queued pull request, and it is dismissed
- **THEN** the pull request leaves the queue, stays open and out of draft, its `sluice` check reads `waiting: needs a submit or an approval` and says who took the approval back, and neither a ready mark nor a reopening brings it back

#### Scenario: Changes requested after the approval
- **WHEN** the person who approved a queued pull request then requests changes on it
- **THEN** it leaves the queue as one whose approval was dismissed

#### Scenario: One of two, with one asked for
- **WHEN** `reviews = 1`, two people approved a queued pull request, and one approval is dismissed
- **THEN** the pull request stays in the queue, in its place

#### Scenario: One of two, with two asked for
- **WHEN** `reviews = 2`, and one of the two approvals is dismissed
- **THEN** the pull request leaves the queue, and one new approval brings it back

#### Scenario: A submit with no review asked for
- **WHEN** `reviews = 0`, a submit offered a queued pull request, and an approval of it is dismissed
- **THEN** it stays in the queue and lands, and no review is read before it does

### Requirement: The approvals are counted right before the merge
sluice SHALL read the approvals that a queued pull request's landing rests on
again right before it writes that landing, and before each push of it in a
later round, by the read that intake makes. Where too few count, the pull
request SHALL leave the queue by that same read. Where GitHub does not answer
for one, that pull request SHALL sit out of the landing until GitHub does, and
SHALL NOT go by what was read before.

#### Scenario: Dismissed right before the merge
- **WHEN** the approval is dismissed after sluice last read the pull requests, and its combination has passed
- **THEN** nothing of it lands, and the pull request leaves the queue

#### Scenario: GitHub does not answer right before the merge
- **WHEN** GitHub refuses the read of the approvals before the landing is written, and nothing else is queued
- **THEN** nothing lands until GitHub answers, and it then lands where the approvals still count

#### Scenario: Another behind the one that cannot be read
- **WHEN** `#12` and then `#13` are queued, and GitHub does not answer for `#12` as they are to land
- **THEN** `#13` is tested without `#12` and lands, `#12` stays in the queue, and it lands once GitHub answers and its approvals still count

#### Scenario: The query refused, and the single reads count too few
- **WHEN** GitHub refuses its one query of the pull requests as one is to land, and its read of that one request counts too few approvals
- **THEN** the pull request stays in the queue and is asked for again, and the query, once answered, says whether it lands or leaves

#### Scenario: An approval that one read counts and another does not
- **WHEN** GitHub's one query of the pull requests counts an approval, its read of that one request does not, and the pull request is to land
- **THEN** it lands, as it was queued

#### Scenario: Dismissed after the landing was written
- **WHEN** sluice's host stops between writing a landing and pushing it, and the approval is dismissed before it runs again
- **THEN** the landing is dropped, nothing of it is pushed, and the pull request leaves the queue, its `sluice` check saying who took the approval back

### Requirement: A pull request that sits out holds back its group alone
A queued pull request that sits out of a landing for GitHub's answer SHALL
hold back the others of its group act that are still in the queue, which SHALL
be neither tested, landed nor blamed without it, and no pull request apart
from that act (`a-group-act-takes-every-pull-request-of-it-or-none@bcb40f0d6751`,
`what-sluice-reads-of-one-pull-request-decides-that-request-alone@4313e8bdc663`).

#### Scenario: One of a group that cannot be read
- **WHEN** `#12` and `#13` were submitted as one act, `#14` is queued behind them, and GitHub does not answer for `#12` as they are to land
- **THEN** `#14` is tested without the two and lands, and `#12` and `#13` keep their places and land once GitHub answers and their approvals still count

### Requirement: Too few approvals are counted only by the query
Where GitHub refuses the one query of the pull requests, or the rest of one
pull request's lists, reads of that request alone that count too few approvals
SHALL take no queued pull request out. sluice SHALL ask again until the query
answers, and SHALL go by that.

#### Scenario: Counted too few while the query is refused
- **WHEN** a host starts with a pull request queued that an approval offered, GitHub refuses the query, and its read of that one request does not count the approval
- **THEN** the pull request stays in the queue, nothing of it lands, and it goes on once the query counts the approval

### Requirement: A pull request queued with no word leaves the queue
A host SHALL read the word of each queued pull request that it did not queue
itself once, and SHALL take out of the queue, as a withdrawal does, one whose
head has none.

#### Scenario: Queued by an older sluice
- **WHEN** an older sluice queued a ready pull request that nobody approved, by a submit of its own or with none, and the host that leads its branch starts with this one
- **THEN** it leaves the queue at the first pass, nothing of it lands, and its `sluice` check reads `waiting: needs a submit or an approval`

### Requirement: What a submit posts names no computer
Sluice's record of a submit SHALL name the submitter as its requests do, and
SHALL hold no host's name. Where the submitter's only name is an e-mail
address, a path or a computer's name, the record SHALL name nobody and say
`submitted on one of the team's computers`, and sluice's mark in the
description SHALL name no agent.

#### Scenario: A submitter with a name
- **WHEN** `crw-1` submits a head from host `box-7`
- **THEN** the check's title, text and hidden block name `crw-1` and hold `box-7` nowhere

#### Scenario: A submitter named by an address
- **WHEN** a head is submitted under the name `ann@example.com`
- **THEN** the check is titled `submitted on one of the team's computers`, its block's `by` is `null`, neither it nor the description's marks hold the address, and the head is offered

#### Scenario: A submitter named by its branch
- **WHEN** a head is submitted from `unit/review` with no agent named
- **THEN** the check names the submitter as sluice names it on its requests today
