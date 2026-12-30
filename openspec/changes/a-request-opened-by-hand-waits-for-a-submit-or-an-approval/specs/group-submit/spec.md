# Spec Delta

## MODIFIED Requirements

### Requirement: Under pull requests the act opens every pull request
To a branch that takes pull requests, the act SHALL push each worktree's
branch and open its pull request from the branch's own repository, or update
the open one, each recorded by sluice as one of the group with its place and
the group's size; one the act opens SHALL be a draft. A refused worktree SHALL
push nothing for any. The act SHALL then read each one's conditions, the
reviews and checks the branch's policy names, on the head it pushed (125, C.5).

#### Scenario: Three pull requests

- **WHEN** `main` takes pull requests with no conditions and `sluice submit main --worktree ../b1 --worktree ../b2 --worktree ../b3 --no-wait` runs
- **THEN** the three branches are on the remote, each has an open pull request into `main`, ready for review at its head and marked 1, 2 and 3 of 3 of one group, three submissions from those pull requests are queued in the order given, and the output names each submission with its pull request and exits 0

### Requirement: Under pull requests the act queues none when one falls short
When any pull request falls short of its conditions, the act SHALL offer no
head, queue nothing and mark none ready for review. It SHALL leave every pull
request of the act a draft at its head, SHALL name each one short of its
conditions with its worktree and what it lacks, SHALL say the others are
drafts as well, and SHALL exit 2. Under `--json` it SHALL print the refused
error document naming each such worktree.

#### Scenario: One short of a review

- **WHEN** `main` takes pull requests with `reviews = 1`, the pull requests of `../b1` and `../b3` are open at the heads their worktrees hold, each with an approving review there, `../b2`'s has none, and the act runs over the three
- **THEN** no submission is queued, none of the three is ready for review, each is a draft at its head, the output names `../b2`'s pull request and that it needs 1 review, and it exits 2

#### Scenario: A refused act offers nothing

- **WHEN** `reviews = 0` and `checks = ["qa/approved"]`, an act over two worktrees is refused since `qa/approved` has not passed, it then passes on both, and a person marks both ready for review
- **THEN** no round submits either, and each one's `sluice` check says it needs a submit or an approval, until the act runs again or somebody who may push approves both

#### Scenario: One that was submitted before

- **WHEN** one of a refused act had a submission at its head that was withdrawn before the act, and somebody who may push then approves that one alone
- **THEN** no round submits it, its `sluice` check says it waits for its group, and once each of the group has a word one round submits them all

### Requirement: Under pull requests a new head on one of the act holds that one alone
Once the act's submissions are queued, a new head on one of its pull requests
SHALL withdraw that pull request's submission alone, and sluice SHALL mark it
a draft where its app opened it; the act's other submissions SHALL stay
queued, be tested without it, and land. That pull request SHALL be submitted
again only once its new head has a word, a submit or an approval by somebody
who may push, never because its head moved (120, 125).

#### Scenario: A commit pushed to the second of three

- **WHEN** three pull requests were queued by one act, and a commit no submit made is pushed to the second's branch
- **THEN** the second's submission is withdrawn and its pull request is a draft; the first and third are not withdrawn, are tested without the second, and land; and no round submits the second again

#### Scenario: Its submitter submits it again

- **WHEN** after that the second's worktree runs `sluice submit main --no-wait`
- **THEN** its pull request is ready for review at the new head, marked one of no group, and is submitted alone once its conditions hold
