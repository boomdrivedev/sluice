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
  waits with no word.

**Non-Goals:**

- A record of requests in sluice's store, or a change to a published schema.
- Proof of which person ran a submit. The rule asks for a submit on one of
  the team's hosts.

## Decisions

### 1. The word is sluice's own check on the head

A submit posts a check run on the head, named `sluice / submit into
<branch>`, ended neutral, titled `submitted by <who>`. Its summary ends
with one hidden block:

`<!-- sluice:submit {"head":"…","into":"main","by":"crw-1","host":"a","priority":0,"group":null,"offers":true} -->`

`group` is `{"id":"…","place":1,"of":3}` for one of a group. The host that
takes the requests in reads it with the reads it makes already, and only
from a run that sluice's app posted. A word counts where its `head` and
`into` are the request's.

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
one of them alone, and each needs an approval as its word.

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
| the operator, a planner or another agent withdrew it | a submit, or an approval, after it left |
| it was blamed, timed out or in conflict | the same, or a ready mark after it left, by somebody who may push |
| its own agent withdrew it, or it was turned into a draft | the same as blamed |
| it was closed, and sluice did not open it | nothing more: its word stands once it is open again |

For a branch that sluice lands on, a submit alone. The records do not say
which of the last two rows a withdrawal is, since intake withdraws as the
agent. So a request that sluice opened follows the third row, and any other
the fourth, as each does today.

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
draft when it is sent back or its head moves with no word. The draft shows
the wait and is not what holds it. One that a person opened stays as it is
and waits by its check, also where a submit updated it.

### 6. A submit that lacks the request's head

`opening` fetches each open request's head, as intake does, and asks whether
the submitted head holds it. Where one does not, the act is refused before
the first description or push, with the count and the first ten commits by
id and subject, and the way on: take them in, then submit again. The push
carries the request's head as its lease (`push`'s `lease`), so a commit that
arrives between the read and the push refuses the push. A branch that sluice
lands on is submitted as its remote holds it, so it is not asked.

An agent that rebased or amended a submitted branch is refused too, since
its head no longer holds the request's. It merges the request's head and
submits again. No option passes this by: that would be the overwrite that
the refusal ends.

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
reviews and sluice's checks are read alone; the kept copy of sluice's checks
is then not enough, since another host may have posted since.

## Risks / Trade-offs

- [Requests that are open and ready when a host takes this version wait] →
  The notes and the guide say to submit or approve them once.
- [A host with an older sluice submits and writes no word] → The request
  waits, its check says for what, and a submit from a newer host offers it.
  The notes say to update each host that submits.
- [Who holds the app's credential can post a word] → That holder can push the
  branch today. The credential is given only to the team's hosts.
- [One more check shows on each submitted head] → It is neutral, says who
  submitted, and counts as no pass.
- [GitHub's query may lag behind a post of a moment before] → The request
  reads as waiting for one interval and is taken at the next asking.
- [An agent's rebased branch is refused] → The refusal names the commits and
  the way on.

## Migration Plan

No state is converted and no stored form changes. A host that goes back to
the version before it reads the description again, whose marks are still
written.
