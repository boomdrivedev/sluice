# Design

## Context

See proposal.md for the reason. What the code does today, on the head
d6453c276:

- `unsubmitted` in `crates/sluice/src/profiles/github/pulls.rs` lets a
  request through where a person opened it or its description names an
  agent. `submits`, `marked_priority` and `Group::of` read the same text to
  decide who submitted, the place in the queue and the group.
- `opening` replaces the description and pushes with `push_branch`, which
  forces the branch to the worktree's head, whatever the branch held.
- Every submit to such a branch already needs the app on its own host:
  `opening` calls `self.forge(branch)`, which refuses a host with no
  `[forge]` table.
- `posted_all` and the one query (`REQUESTS`) already give every check run
  that sluice's app posted on a head, told apart by the app's id in
  `read_runs`. A run of the same name by another app is another system's.
- Intake runs only on the host that leads the branch. A request it takes in
  is submitted from the place `pull/<n>`, whose session gives the agent.

Rules: `a-ready-pull-request-is-its-persons-standing-offer@5b5666c28e93`,
`sluice-alone-lands-a-branch-whose-team-lands-by-pull-request@c406bf2a1a72`,
`sluice-submits-in-a-submitters-name-only-on-that-submitters-act@b495bd37f45c`,
`a-group-act-takes-every-pull-request-of-it-or-none@bcb40f0d6751`.

## Goals / Non-Goals

**Goals:**

- One place that says whether a head was offered, which no author of a
  request can write, and which each host reads alike.
- No read of GitHub that intake does not make today, but for a request that
  waits with no word, for a queued one whose word a host has not read yet, and
  for one read of the requests before a merge that rests on approvals.

**Non-Goals:**

- A record of requests in sluice's store, or a change to a published schema.
- Proof of which person ran a submit. The rule asks for a submit on one of
  the team's hosts.

## Decisions

### 1. The word is sluice's own check on the head

A submit posts a check run on the head, named `sluice / submit into
<branch>`, ended neutral, titled `submitted by <who>`. Its summary ends
with one hidden block:

`<!-- sluice:submit {"request":12,"head":"…","into":"main","by":"crw-1","priority":0,"group":null,"offers":true} -->`

`group` is `{"id":"…","place":1,"of":3}` for one of a group. The host that
takes the requests in reads it with the reads it makes already, and only
from a run that sluice's app posted. A word counts where its `request`,
`head` and `into` are the request's own: a check stands on a commit, and a
second request from the same branch can have the same commit.

Everybody who can read the repository reads this check. `by` is the name
that the submitter has on requests today, and never an e-mail address, a path
or a computer's name. A name is one of these where it holds an `@` between
two parts, where it begins as a path does (`/`, `~`, `.` before a slash, a
drive's letter, `file:`), or where it is the host's name, with its domain or
without. A slash alone makes no path, since a submitter with no name of its
own goes by its branch. Then `by` is null, the title and the text say
`submitted on one of the team's computers`, sluice's mark in the description
names no agent either, and the submission names the request's author, as one
with no agent does today. The record names no host, since nothing reads it.

Reasons for this over a signed offer:

- **The hosts that submit are not the hosts that sign.** A branch's signers
  are the hosts whose results count. A laptop that only submits is none of
  them, and to list it so that it may submit would let its results count.
- **It asks nothing new.** Each host that submits holds the app's credential
  already. An offer needs a key on each, a place on the remote, a fetch of
  it before each intake, and a new stored form.
- **The trust is the one that holds today.** Who holds the app's credential
  can already push the branch and mark the request ready. A request's author
  cannot post as the app.
- **It ends by itself.** A check run is on one commit, so a new head has
  none, and the branch in its name keeps two bases of one head apart.

Taken alternatives, and why not:

- *A signed offer, checked against the branch's signers*: as above.
- *A field in the `sluice` check's own block*: the leading host writes that
  whole check at each change, so a submit on another host could lose its
  word to a write made at the same moment. The block is also printed under
  `--json`. A run of its own has submits as its only writers.
- *The host's own files*: another host reads none of them.

The name starts with `sluice / `, so `read_runs` keeps it and a policy that
lists it in `checks` is refused already. The report changes only failed runs
to `formed again`, and this one is neutral, also for an older sluice.

### 2. When the word is written

Under intake's lock: the refusals, the description, the push, the withdrawal
of the older submission, the word, then the ready mark. The commit must be
on GitHub before a check can stand on it, and the word must stand before the
ready mark, so another host never sees the head ready with no word. Another
host can see the pushed head before the word, and mark the request a draft.
So after the word the submit reads the request once and marks it ready where
it is a draft. A post that fails ends the submit with the error, which says
that the head was pushed and not offered; the same submit again mends it.

A group act writes each word with `"offers":false` first. Once every
condition holds, it writes them again with `"offers":true` before it marks
any ready. An act that is refused, or that ends on an error, leaves
`"offers":false`. The record still binds the group, so that no round takes
one of them alone, and each needs an approval as its word. A submission that
one of them had at that head before the act does not unbind it. One made
before the act is known by its record, which names no group act, or by its
time, which is before the one in the group's id.

### 3. What a word is, for one request

`word(p, posted, reviews, left)` gives who offered the head, or nothing:

1. A submit's record on the head that offers it into the request's branch.
2. Else approvals of the head by those who may push, `max(1, reviews)` of
   them, in the name of the last to approve. Not for a request from a
   branch that sluice lands on: the branch's policy at the request's head
   names that branch (`rules_in_force`). An approval given before the
   request's base last changed is no word, since GitHub keeps a review
   through a new base: else the author of a request approved into one branch
   could turn it to another. The query and the timeline give the change of
   base (`BASE_REF_CHANGED_EVENT`, `base_ref_changed`).

`lacks` names a missing word first: `a submit or an approval`, or `a submit`
for a branch sluice lands on. Where the head lacks reviews that the
policy asks for, `1 review` already names the approval, so the word is named
beside it only for a branch that sluice lands on. The title is `waiting: needs a submit or
an approval`, with any missing check after it.

The session of `pull/<n>` takes its agent from the word, and intake takes
the priority and the group from the submit's record. A request that an
approval alone offers has priority 0, but for one of a refused group, whose
record names its priority.

### 4. When a word ends

Where the request's latest submission left the queue at this head:

| It left because | What brings it back |
|---|---|
| it was withdrawn, whoever withdrew it and whoever opened the request | a submit, or an approval, after it left |
| it was blamed, timed out or in conflict | the same, or a ready mark after it left, by somebody who may push |
| somebody turned the request into a draft | the same as blamed |
| somebody closed the request | nothing more: its word stands once it is open again |

For a branch that sluice lands on, a submit takes the place of the approval
and of the ready mark.

Intake withdraws as the request's own agent when a request is drafted or
closed, so sluice's records read alike for the first row and the last two.
GitHub's timeline tells them apart, and no record is needed: the last
`converted_to_draft` or `closed` event by anybody but sluice's app, after the
submission was made and not after it left, says which row holds. Where there
is none, it was withdrawn. The first row, the strictest, also holds where the
timeline cannot be read, names no actor, or goes back less far than the
submission. sluice's own draft mark is the app's, so it never reads as a
person's.

The last act between those two times decides, and a ready mark or a
`reopened` event is one too. A request closed and opened again between two
askings never left the queue by it, so what took it out later is a
withdrawal.

**An approval that is taken back.** The count of approvals decides: those of
this head, by people who may push, that stand now. A dismissed approval,
whoever dismissed it, one that a later request for changes by the same person
follows, and one whose giver may no longer push do not count.

- Where a submit is the word and the policy asks for no review, an approval
  that goes changes nothing. Where the policy asks for reviews, a count below
  them takes the request out, also where a submit is the word.
- Where enough approvals still count, the request stays in, in its place.
- The count is read at each asking that reads the request, and once more right
  before the landing is written, after the round's last ask of the branch's
  remote. A landing of an earlier round, one that the forge refused, whose push
  had no answer or whose host stopped, is asked for again before each push of
  it, and dropped where one of it may not land; its passes stand. Once the
  branch holds the landing nothing takes it back but a revert.
- That last read is intake's own: the one query, or each request alone where
  GitHub refuses that. So an approval that only one of the two counts is never
  counted by one and not by the other. What it finds is what intake then acts
  on: a request with no word leaves the queue at the next intake, which does
  not weigh a second read against the first. An approval given again between
  the two is lost, and one more brings the request back.
- Where GitHub does not answer for a request, that request alone sits out
  (`what-sluice-reads-of-one-pull-request-decides-that-request-alone`). The
  round decides again without it, as it does for one that waits for a manual
  gate's approval, and the others are formed, tested and landed. Each intake
  that asks GitHub reads it again, and names it in the branch's log and
  `sluice status` while it cannot. Where nothing else is queued, its
  combination and passes stand and wait for the answer.
- It leaves as a withdrawal does, and so does the treatment of the combination
  it stands in. There is no blame, no comment and no draft mark. Its check
  reads as one with no word does, and its summary says `Ann took the approval
  back. It waits for a new approval or a submit.` Only these two bring it back.

Nothing is stored of why it left. A request whose submission was withdrawn as
its own agent, whose word can only have been approvals or whose policy asks
for them, and whose approvals count to too few now, reads as one whose
approval was taken back. The one query gives each person's last review alone,
and only of those who may push, so the words name who took it back where the
reviews say so, and else say that nothing offers the commit.

**A request queued before this version.** A process reads the word of each
queued submission once, where it did not queue it itself, and takes out one
with none. What a process read is kept in its memory alone.

Time is GitHub's for each act, as it is today. A submit's act is the ready
mark that sluice's app made after the submission left: only a submit makes
one, and `mark_ready` makes it again until GitHub's time is late enough. So
the record holds no time, and no clock of a second host is compared. A
review gives its `submitted_at`. A ready mark by a person counts where
GitHub says that they may push, asked only for a request that a submission
left.

`Reading::readied` keeps its form. It holds the ready marks that count for
the request's latest submission, and is read again when that submission
moves, as now.

### 5. Which request sluice marks a draft

Today a mark in the description says that a submit opened a request. The
author now says it: GitHub names sluice's app. sluice marks such a request a
draft when it is sent back or withdrawn, or its head moves with no word, and
not when a person closed it and opened it again. The draft shows
the wait and is not what holds it. One that a person opened stays as it is
and waits by its check, also where a submit updated it.

### 6. A submit that lacks the request's head

`opening` fetches the head of each request open from the branch, into
whichever branch it is, since the push moves them all, and asks whether the
submitted head holds it. Where none is open, it fetches the branch itself from
the remote and asks the same of that, but for what the branch submitted to
holds already. Where one does not, the act is refused before
the first description or push, with the count and the first ten commits by
id and subject, and the way on: take them in, then submit again. The push
carries the head it read as its lease (`push`'s `lease`), or the branch's
absence, so a commit that arrives between the read and the push refuses the
push. A branch that sluice
lands on is submitted as its remote holds it, so it is not asked.

The refusal protects commits that somebody else pushed. So a submitter may
rebase or amend its own work: where the head submitted does not hold the
request's, the submit still goes on if all of these hold.

1. The request's present head carries a submit's record, of whichever request
   and branch, and of a group act that was refused too.
2. That record's `by` is the submitter's name now, or null where the public may
   not read that name.
3. The worktree's own branch held that head, as its reflog says.

The push then has that head as its lease. The third is there because a
submitter with no name of its own goes by its branch: two people on one
branch would have one name, and the first two alone would let one overwrite
what the other submitted. A commit pushed past sluice has no record, so it is
never overwritten. Where any of the three cannot be read, the submit is
refused.

A submission whose record names nobody is in its request's author's name. Its
submitter withdraws or amends it all the same, from the worktree: where the
session's name is one the public may not read, its branch is the request's and
held the head, and the record there names nobody, the act is its own.

### 7. A description that a person wrote

A person wrote it where the request's author is not sluice's app, or where
GitHub's history of the text holds an edit by anybody but the app
(`userContentEdits` in GraphQL, asked only when a submit would change the
text of a request that the app opened). Then the text stays and only sluice's
marks are replaced; where text and marks pass GitHub's limit, the text stays
alone. The last editor alone does not say it, since a submit that adds its
marks becomes the last editor.

### 8. What is read of a request that waits for a word

The one query reads each ready request at each asking while it waits. A
request with no word is now one of these, a bot's too, since a check or an
approval on it moves what it lacks. Where GitHub refuses that query, its
reviews, its timeline and sluice's checks are read alone; the kept copy of sluice's checks
is then not enough, since another host may have posted since.

## Risks / Trade-offs

- [Requests that are open and ready when a host takes this version wait] →
  The release's notes say it first, with the act that offers each: a submit
  from its branch, or an approval of its head by somebody who may push; for a
  branch that sluice lands on, a submit. The guide says it too.
- [A host with an older sluice submits and writes no word] → The request
  waits, its check says for what, and a submit from a newer host offers it.
  The notes say to update each host that submits.
- [The host that leads a branch has an older sluice] → It still lands a request
  with no word. The notes say to update the host that leads first.
- [Everything that an older sluice queued has no record, what an agent
  submitted too] → Each that enough approvals do not offer leaves the queue at
  the first pass of the new one, and one new submit or an approval offers it.
  The notes say to let the queue empty before the update.
- [An agent rebases or amends work that an older sluice submitted] → Its head
  has no record, so the submit is refused, naming the agent's own commits. The
  notes give the way on: take that head in, as with `git merge`, and submit.
- [GitHub does not answer the read before a merge] → That request sits out, and
  the rest is tested again without it. It then lands behind them, tested again
  too. Nothing is tested again where it is alone in the queue.
- [An approval taken back between the last read and the push that follows it in
  the same round] → It lands. A landing that a later round pushes is read again.
- [A branch on the remote with no pull request, pushed past sluice by the agent
  itself and then rebased] → No record says whose it is, so the submit is
  refused, naming the commits, as with a request.
- [Who holds the app's credential can post a word] → That holder can push the
  branch today. The credential is given only to the team's hosts.
- [One more check shows on each submitted head] → It is neutral, says who
  submitted, and counts as no pass.
- [GitHub's query may lag behind a post of a moment before] → The request
  reads as waiting for one interval and is taken at the next asking.
- [A submitter that rebased its own work in another worktree, or whose name
  the record does not hold, is refused] → The refusal names the commits and
  the way on. The stricter answer overwrites nothing.
- [GitHub's timeline and the host's log keep two clocks] → A draft or a close
  that does not read as before the submission left counts as a withdrawal,
  which asks for one more submit or approval.

## Migration Plan

No state is converted and no stored form changes. A host that goes back to
the version before it reads the description again, whose marks are still
written.
