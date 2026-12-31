# Proposal

## Why

On a branch that takes pull requests, sluice tests and lands a ready
request that a person opened, and it takes a request for a submitted one
when its description carries sluice's mark. Anybody who may open a request
can do the first, and its author can write the second. The rule
`a-ready-pull-request-is-its-persons-standing-offer@5b5666c28e93` is
signed: nobody's request goes to a branch they may not push to, unless
somebody who may says so.

## What Changes

- **BREAKING** A ready request waits until a submit offered its head into
  that branch, or somebody who may push approved that head. To open it or
  to mark it ready is no longer enough, whoever opened it.
- A submit's word is sluice's own: a check run that sluice's app posts on
  the head, with the head, the branch it goes into and who submitted. The
  host that takes the branch's requests in reads it from there, whichever
  host submitted. The marks in a description stay for a reader, and decide
  nothing: not who submitted, not the priority and not the group.
- A new head, or another base, has no word. A request that waits for a
  review or another system's check keeps the word it has.
- **BREAKING** A withdrawn request comes back only on a new submit or a new
  approval, whoever withdrew it and whoever opened it. One blamed, timed out,
  in conflict or turned into a draft also comes back once somebody who may
  push marks it ready.
- A request from a branch that sluice lands on, such as a bolt's, is
  offered only by a submit.
- **BREAKING** A submit whose worktree does not hold the request's current
  head is refused, names the commits that it lacks, and pushes nothing. A
  submitter may still rebase or amend the work that it submitted itself.
- A submit keeps a description that a person wrote, and adds its marks.
- A group act that is refused offers none of its requests.
- What a submit posts for the public names no computer, no path and no e-mail
  address.
- The guide and the setting-up skill say all of this.

Out of scope: `sluice submit --draft` and a bolt's request that opens as a
draft, which wait on the change that builds
`a-bolts-pull-request-opens-as-a-draft-at-its-first-merged-unit@9a1c61a393cb`;
and the claim `sluices-store-records-a-pull-request-and-the-checks-on-it`,
which waits on its own change to the published schemas. This change changes
no stored form.

## Capabilities

### New Capabilities

None.

### Modified Capabilities

- `pull-request-intake`: what a request waits for, where a word is read,
  when it ends, and what the priority and the group are read from.
- `pull-request-submit`: a submit offers the head; it is refused where its
  worktree lacks the request's head; it keeps a person's description.
- `group-submit`: a refused act offers nothing, its group is sluice's own
  record, and a new head waits for a new word.
- `pull-request-status`: what the check and the comment say of the way on.
- `request-intake-host`: a request opened by hand, on the host that leads.
- `forge-reads`: a request that waits for a word is read at each asking.
- `worktrunk-submit`: a request that waits for a word does not stand.
- `plugin-setup`: what the setup tells a team of requests opened by hand.

## Impact

- `crates/sluice/src/profiles/github/`: `pulls.rs`, `rest.rs`,
  `request_refs.rs`; `crates/sluice/src/profiles/pushed_refs.rs`.
- `crates/sluice-forge` and `crates/sluice-forge-fake`: when a review was
  given, who marked a request ready, made it a draft or closed it, and
  whether a person wrote a description.
- `crates/sluice-core/src/ops.rs`: one more refusal of a submit.
- The guide `pull-requests.md`, the setting-up skill and its reference page.
- GitHub shows one more check on a submitted head, ended neutral.
- No new permission of the app, and no change to a stored form.
