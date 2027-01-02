# pull-request-status Specification

## Purpose

Shows on each pull request what sluice is doing with it, from waiting
to landed, so its author and reviewers read the queue where they work.

## Requirements

### Requirement: sluice posts one check on the pull request's head
sluice SHALL post a check run named `sluice` on the head of every open
pull request it considers, as its app, and update it when the state
changes: waiting and queued (queued, naming what is missing), testing
(in progress), failed and conflict (failure), landed (success). Once a
result touches the pull request's submission, the check's text SHALL
carry the submission's report. sluice SHALL NOT update a check that
already reads the same, text included.

#### Scenario: What is missing
- **WHEN** a pull request is out of draft and needs one review and `qa/approved`
- **THEN** its `sluice` check is queued and its summary names "1 review" and `qa/approved`

#### Scenario: A check that skipped the draft
- **WHEN** a pull request waits for `qa/approved`, which skipped it as a draft
- **THEN** its `sluice` check is titled `waiting: needs qa/approved (skipped the draft: run it again)`, its block's `waits_for` holds the same words, and its summary says to ask the system that posts `qa/approved` to run it again, to push a new commit, or to take `qa/approved` out of `checks`

#### Scenario: Landed
- **WHEN** a pull request's submission lands
- **THEN** its `sluice` check is success and reads landed, and its text lists every required check of the combination it landed on

#### Scenario: No repeated posts
- **WHEN** two rounds run and nothing about a pull request changed between them
- **THEN** the second round posts nothing on it

### Requirement: A pull request that sits out says that it waits for GitHub
The `sluice` check of a queued pull request that sits out of a landing for
GitHub's answer SHALL be queued, and SHALL say that it waits for GitHub's
answer and since when, in UTC. The others of its group act SHALL say the same,
naming that pull request. The time SHALL stand until GitHub answers, or until
sluice's host starts again.

#### Scenario: GitHub does not answer for one of a group
- **WHEN** `#12` and `#13` were submitted as one act, and at 20:05 UTC on 30 December 2026 GitHub does not answer for `#12` as they are to land
- **THEN** `#12`'s `sluice` check is titled `waiting for GitHub's answer since 2026-12-30 20:05 UTC`, and `#13`'s `waiting for GitHub's answer for #12 since 2026-12-30 20:05 UTC`

#### Scenario: GitHub answers
- **WHEN** GitHub then says that `#12`'s approvals still count
- **THEN** the checks of both show their places in the queue again

### Requirement: A waiting pull request shows its forecast
Each round SHALL forecast every waiting pull request against the branch
and everything queued, running no check, and include the result in its
`sluice` check: that it would merge without conflict behind the queued
submissions, or which pull requests and files it conflicts with.

#### Scenario: A conflict seen early
- **WHEN** a waiting pull request changes a file that a queued pull request changes in a way git cannot merge
- **THEN** its `sluice` check names the queued pull request and the file, and no check of the branch's gate runs for it

### Requirement: sluice keeps no forecast

The branch's records and `sluice overview` SHALL hold no forecast. The host
SHALL keep what it last posted on each request, and SHALL post again only
when that changes
(`a-forecast-goes-to-the-reader-that-can-act-and-sluice-keeps-none`).

#### Scenario: The same forecast in two rounds

- **WHEN** two rounds forecast one waiting pull request alike
- **THEN** the second posts nothing on it, and the branch's records hold no
  forecast

### Requirement: A pull request sluice cannot read gets no forecast
A waiting pull request whose head sluice cannot fetch SHALL get no
forecast: a draft's check SHALL read `waiting: a draft`, and an
out-of-draft one's SHALL name what it is missing, each with no forecast
in its details. A pull request missing nothing whose head sluice cannot
fetch, or one whose conditions sluice cannot read, SHALL have nothing
new posted that round.

#### Scenario: A draft with no head is only a draft
- **WHEN** a draft's head cannot be fetched
- **THEN** its `sluice` check reads `waiting: a draft`, and its details hold no forecast

#### Scenario: Ready but unreadable, nothing new is posted
- **WHEN** a pull request is out of draft with every condition holding and its head cannot be fetched
- **THEN** sluice posts nothing new on it that round, and its earlier check, if any, stands

### Requirement: A pull request sent back gets a comment
When a pull request's submission is blamed for a failure or removed for
a conflict, sluice SHALL comment on the pull request once. The comment
SHALL name the failed checks, or the contested files and pull requests,
and say how to submit again. A blamed submission's comment SHALL link
to the pull request's report.

#### Scenario: Blamed
- **WHEN** a hand-opened pull request's submission is blamed
- **THEN** one comment names the failed checks, links to the report, and says to push a fix and submit it or have it approved, or to mark it draft and ready again

#### Scenario: Blamed, opened by a submit
- **WHEN** a pull request `wt submit` opened is blamed
- **THEN** one comment names the failed checks, links to the report, and says sluice marked it a draft and that the next submit from its branch, an approval, or a ready mark by somebody who may push, submits it again

### Requirement: A landing merges the pull request
A pull request's submission SHALL land by the push of its branch, never
by GitHub's merge, and GitHub SHALL then show the pull request merged
because its head is in the branch.

#### Scenario: Merged by landing
- **WHEN** a pull request's submission lands
- **THEN** GitHub shows the pull request merged, and the branch's new commit is sluice's landing commit with the pull request's head as its second parent

### Requirement: The pull request's conversation carries its report
sluice SHALL post the submission's report as one comment in the pull
request's conversation, as its app. It SHALL do so at the first result
that touches the submission, and edit that same comment as the report
changes, never posting a second. A pull request with no result yet gets
no report comment.

#### Scenario: Edited, not repeated
- **WHEN** a pull request's combination is tested, then lands
- **THEN** the pull request has one report comment, which first lists the checks as they end and then reads landed

#### Scenario: Queued only
- **WHEN** a pull request is queued behind others and none of its combinations has started
- **THEN** it has no report comment, and its `sluice` check says what is ahead

### Requirement: The report heads with the combination
The report SHALL open with:
- the branch, where the submission stands, and the blamed pull request when there is one;
- the combination, linked to the branch revision and the pull requests tested together;
- the run's total time and estimated savings, when they were recorded.

#### Scenario: A blamed pull request
- **WHEN** #12 is blamed for `app:test` failing on the combination of `main`, #10 and #12
- **THEN** its report's head line names #12 as blamed, and links `main`'s revision, #10 and #12

### Requirement: The report lays out each check as a row
The report SHALL give one row per required check. A row SHALL hold the
check's result, name and time, and whether it ran, with its executor
and host, or was replayed. It SHALL note attempts, a flaky reading, why
a check could not run, and why the combination's tree does not bear a
failed check's key out, in the check profile's words (C.6, 20). Failed,
flaky and could-not-run rows SHALL come first. Past 20 rows, the rest
SHALL be in a collapsed section.

#### Scenario: The failed row first
- **WHEN** #12 is blamed for `app:test`, and `app:lint` passed
- **THEN** the first row is `app:test` failed, with its time and executor, and `app:lint` follows

#### Scenario: Many checks
- **WHEN** a combination has 45 required checks, all passed
- **THEN** the report shows 20 rows, and the other 25 in a collapsed section

#### Scenario: A key the tree does not bear out
- **WHEN** #12 is blamed on `a:test` under a key whose manifest does not hash to it
- **THEN** `a:test`'s row reads failed, saying `the combination's tree does not bear its key out: a:test: the manifest under its key does not hash to it`, and its check `sluice / a:test` reads failure with those words in its title and its key in its summary (`a_check_whose_key_the_tree_does_not_bear_out_says_why` in `crates/sluice/src/profiles/github/render.rs`)

### Requirement: A report too long for GitHub keeps what ended without a pass
Where the report would pass the length GitHub takes, it SHALL keep as
many rows that ended without a pass as fit, count the rest of them, and
say how many others passed, and how many of those ran or were replayed.
The table of a combination under test SHALL keep to the same length,
and count the checks it leaves out.

#### Scenario: Too many checks for one report
- **WHEN** a combination has 2,005 required checks, 3 ended without a pass, and a row for each would pass the length GitHub takes
- **THEN** the report shows the 3 rows, says that 2,002 others passed and how many ran and were replayed, and names `sluice status <id> --json`, which lists every check

#### Scenario: Too many tasks under test
- **WHEN** a combination under test has more tasks than one report holds
- **THEN** the report lists those running first, as many as fit, and counts the rest by their state

### Requirement: sluice posts a check for each required check that ended without a pass
sluice SHALL post one check run for each required check that failed, was
flaky, timed out, gave no result or could not run, on each system. Its
name is `sluice / <check> (<system>)`, or `sluice / <check>` when the
policy names no systems. It SHALL be a failure carrying the outcome, the
signer or the host, the key where there is one, and the check's row of
the report. sluice SHALL post none for a required check that passed, was
replayed, runs or waits.

#### Scenario: Every check passed
- **WHEN** a pull request lands and every check of its gate passed, for a gate of 5 tasks or of 450
- **THEN** sluice posts its `sluice` check and the one report comment, and nothing else (`a_landing_makes_as_many_calls_for_any_gate` in `crates/sluice/src/profiles/github/pulls.rs`)

#### Scenario: A build on three systems
- **WHEN** `main` needs `cli:build` on three systems and a pull request's combination failed it on `linux-x64`, passed it on `linux-arm64` and is running it on `macos-arm64`
- **THEN** the pull request's head shows `sluice / cli:build (linux-x64)` as a failure with its key, and no check for the other two

#### Scenario: No systems
- **WHEN** `main`'s policy names no systems and requires `app:test`, which failed
- **THEN** the pull request's head shows `sluice / app:test`

### Requirement: A posted failure follows its check on the same head
Where the required check of a posted failure passes later on the same
head, sluice SHALL change the posted check to a success. Where the
candidate of a posted failure forms again, the check SHALL stay a
failure, since GitHub takes no completed check back to waiting; its
title SHALL read `formed again`, and it SHALL name nothing of the old
candidate.

#### Scenario: Passed later on the same head
- **WHEN** `sluice / app:test` is posted as a failure, and `app:test` passes in a later combination of the same head
- **THEN** `sluice / app:test` becomes a success

#### Scenario: Formed again after a failure
- **WHEN** `sluice / app:test` is posted as a failure, and the pull request's next candidate on the same head forms again
- **THEN** `sluice / app:test` stays a failure titled `formed again`, with no key, host or blame

### Requirement: A completed check is not posted again for a pass
sluice SHALL never post a check that already reads the same. One that
GitHub holds as a success SHALL be posted again only where its task ends
without a pass. One that reads as running or waiting, which only an
earlier sluice posted, SHALL be completed once, when its task ends.

#### Scenario: Checks from an earlier sluice
- **WHEN** an open pull request's head holds 450 checks an earlier sluice posted, 445 completed as successes and 5 reading `testing`, and its combination passes
- **THEN** sluice completes the 5 once each, and posts nothing on the 445 (`checks_from_before_get_no_call_once_completed` in `crates/sluice/src/profiles/github/pulls.rs`)

### Requirement: A pull request tested with a blamed one shows no failure
A pull request whose submission was tested in a combination another
pull request is blamed for SHALL show its `sluice` check as queued, and
its report SHALL say its combination is formed again. sluice SHALL post
no other check for it, and one posted before as a failure SHALL read
`formed again`. The report's
earlier rows SHALL be removed, and the blamed pull request and the
failed checks SHALL NOT be named (20).

#### Scenario: Behind a blamed pull request
- **WHEN** #10 is blamed for `app:test` failing on the combination of #10 and #12
- **THEN** #12's `sluice` check is queued, its report comment says its combination is formed again, neither names #10 or `app:test`, and #12's head has no `sluice / app:test` check

### Requirement: A failed check's output is posted only as the policy asks
The end of a failed check's output SHALL be posted in the report only
when the branch's policy sets `pull_requests.log_lines`. The policy is
read from the branch's revision (56). At most that many lines SHALL be
posted, cleaned of secrets before they are cut, as the output handed over
with a failure is, a secret too short to take out named by its variable.
Otherwise, and where the host's settings do not read, the report SHALL
say where the output is kept.

#### Scenario: Not asked
- **WHEN** `main`'s policy sets no `log_lines` and `app:test` failed
- **THEN** the report names where `app:test`'s output is kept, and posts none of it

#### Scenario: Asked, with a secret in it
- **WHEN** `main`'s policy sets `log_lines = 40` and `app:test`'s output ends with a line holding `GITHUB_TOKEN=ghp_abc123...`
- **THEN** the report posts at most the last 40 lines, and that line reads `[redacted]` in place of the token

### Requirement: A pull request held for its submitter says so
The `sluice` check on a pull request a submit opened, held after its
submission left the queue, SHALL be queued and say it waits for the next
submit from its branch. Its summary SHALL name each act that brings it back:
a submit, an approval by somebody who may push, and, unless it was withdrawn,
a ready mark at that head by somebody who may push.

#### Scenario: A draft sluice made
- **WHEN** sluice marked a pull request `wt submit` opened a draft after it was blamed
- **THEN** its `sluice` check reads "waiting: the next submit" and its summary names the next `sluice submit` from its branch, an approval and marking it ready for review

#### Scenario: A draft sluice made on a new head
- **WHEN** sluice marked a pull request `wt submit` opened a draft after its head moved
- **THEN** its `sluice` check reads "waiting: the next submit", and its summary says that a ready mark alone does not offer the new head

#### Scenario: A draft a person made
- **WHEN** a person marks a hand-opened pull request a draft
- **THEN** its `sluice` check reads "waiting: a draft", as it does today

### Requirement: A pull request withdrawn by the operator says so
The `sluice` check on a pull request opened by hand, whose submission was
withdrawn, by its own agent too, and whose head has had no new word since,
SHALL be queued, name who withdrew it, and say that a submit from its branch,
or an approval by somebody who may push, submits it again.

#### Scenario: Withdrawn by the operator
- **WHEN** the operator withdraws the submission of a pull request a person opened by hand
- **THEN** its `sluice` check reads "waiting: withdrawn by the operator", its summary says the operator withdrew it and that a submit from its branch or a new approval submits it again, and no comment is left

### Requirement: sluice's check names the host that posts it and the pull request's submission there
Every `sluice` check sluice posts on a pull request's head SHALL begin
its summary with `Submission <n> on <host>.` where that host's records
hold a submission of the pull request at that head, and otherwise with
`Waiting to be taken in on <host>.`, `<host>` being the host that posts
it. Its title SHALL stay as the state it shows (137, C.5).

#### Scenario: Queued behind another
- **WHEN** host `b` takes main's pull requests in and holds `#12` as submission 1406, queued behind `#10`'s submission 1405
- **THEN** `#12`'s `sluice` check is titled `queued behind #10`, and its summary begins `Submission 1406 on b.`

#### Scenario: Waiting for a review
- **WHEN** host `b` takes main's pull requests in, and `#13` is out of draft and needs one review
- **THEN** `#13`'s `sluice` check is titled `waiting: needs 1 review`, and its summary begins `Waiting to be taken in on b.`

### Requirement: sluice's check carries the pull request's queue as fields
Every `sluice` check SHALL end its summary with one hidden block,
`<!-- sluice:queue {…} -->`, whose JSON has `host`; `taken_in`;
`submission` and `state`, the submission's number and its record's
state, or `null` while not taken in; `ahead`, each submission ahead of
it in queue order as `{"submission", "pull_request"}`; and `waits_for`,
what it lacks before it is taken in, or taken in again. A changed field
SHALL be posted, and an unchanged block posts nothing (137, C.5; rule
core.32).

#### Scenario: A queued submission's block
- **WHEN** host `b` holds `#12` as submission 1406, queued behind `#10`'s submission 1405
- **THEN** the summary of `#12`'s `sluice` check ends with `<!-- sluice:queue {"host":"b","taken_in":true,"submission":1406,"state":"queued","ahead":[{"submission":1405,"pull_request":10}],"waits_for":[]} -->`

#### Scenario: A queue reordered by priority and after
- **WHEN** host `b` holds `#10`'s submission 1405 under test, then `#12`'s 1406 and `#14`'s 1407 queued, and a planner gives 1407 priority 5
- **THEN** `#12`'s check is titled `queued behind #10, #14` and its block's `ahead` names 1405 and 1407 in that order
- **AND** once 1407 is amended to land after 1406, `#12`'s check is titled `queued behind #10` and `#14`'s `queued behind #10, #12`

#### Scenario: A waiting pull request's block
- **WHEN** host `b` takes main's pull requests in, and `#13` needs one review and `qa/approved`
- **THEN** its block reads `"taken_in":false`, `"submission":null`, `"state":null`, `"ahead":[]` and `"waits_for":["1 review","qa/approved"]`

#### Scenario: The queue ahead moves
- **WHEN** `#10`'s submission 1405 lands and `#12`'s submission 1406 is next on main
- **THEN** `b` posts `#12`'s check again, titled `queued: next on main`, its block's `ahead` empty

#### Scenario: Nothing in it changed
- **WHEN** two rounds on `b` run and neither `#12`'s state nor any field of its block changed between them
- **THEN** the second round posts nothing on `#12`
