# Pull requests

**Choose it when** the team lands on the branch through pull requests
today, so it keeps them, or when work should get a pull request on GitHub
before it lands: for review, for other systems' checks (QA, CI, a
deployment), or so each landing has a page. Needs
[remote-branches](remote-branches.md) and the [github-app](github-app.md).

## Keys

```toml
[signers.box]
ssh = ".config/sluice.boxes"   # one line per host's key; see peers.md

[branches.main]
remote = "origin"
require = ["#check-fast", "#check-tools"]    # what sluice tests
trust = ["box"]                              # the signers whose runs count

[branches.main.pull_requests]
reviews = 1                  # approving reviews on the latest commit
checks = ["qa/approved"]     # checks other systems post, by the name GitHub shows
log_lines = 40               # optional: post the end of a failed test's output
```

- `reviews` and `checks` decide when sluice takes a pull request, never what
  it tests: that is `require`.
- `reviews` counts approvals only from those who may push to the repository.
  With `reviews = 0`, a pull request still waits for a submit or one such
  approval of its latest commit.
- They are read from the branch itself, so a pull request cannot loosen its
  own.
- A check that ends skipped or neutral counts as passed, but not on a
  commit that was in a draft: sluice waits for that system to run it again.
  Name a system that skips drafts only if it checks them once ready.
- The table needs `remote`; sluice refuses it without one.
- The policy needs `[signers]` ([peers](peers.md)): the host that leads the
  branch takes its pull requests in, and signers say which hosts may.
  Without them sluice refuses that branch alone, a submit to it exiting 2 before anything is
  pushed or opened: `main takes pull requests, which only the host that keeps it on origin takes in, and its state is each host's own: name [signers] in .config/sluice.toml so its state is kept on origin, as `sluice init actions` names a pool's signer (137)`.
- `log_lines` posts that many last lines of a failed test's output in the
  pull request's report, scrubbed of what looks like a secret. Leave it out
  unless the tests' output is safe for every reader of the repository: the
  report then says where the output is kept on the host.

## How it behaves

- `sluice submit` / `wt submit` push the worktree's branch and open or update
  its pull request instead of queueing the head.
- A pull request waits while it is a draft, while nobody offered its latest
  commit, or while it misses a review or check, then joins the queue. It
  never waits inside the queue.
- A submit from its branch offers the commit it pushes, and so does an
  approval of the latest commit by somebody who may push to the repository
  (as many as `reviews`, where that is more than one). Opening it or
  marking it ready offers nothing, whoever opened it, a bot included:
  `waiting: needs a submit or an approval`. From a branch that sluice lands
  on, only a submit does: `waiting: needs a submit`.
- An offer is for that commit into that branch, and stands while the pull
  request waits for its reviews and checks. A new commit needs its own.
- A submit's offer is a neutral check that sluice's app posts on the commit,
  `sluice / submit into <branch>`. The marks in a description decide nothing.
- A submit from a worktree that lacks commits of the pull request, or of its
  branch on the remote where none is open, is refused, exit 2, and pushes
  nothing: take them in and submit again. An agent may
  rebase or amend what it submitted itself from the same worktree.
- A description that a person wrote or edited keeps its text.
- One a submit opened names its agent in its description. Sent back
  (blamed, timed out, in conflict, withdrawn), or moved by commits no submit
  pushed, sluice marks it a draft: `waiting: the next submit`. The next
  submit from its branch brings it back, the same commits included, and so
  does an approval by somebody who may push once it is ready for review.
  Blamed, timed out or in conflict, a ready mark at the same commit by
  somebody who may push is enough.
- One a person opened, sent back, is taken again the same way, and stays out
  of draft. Withdrawn, whoever withdrew it, only a new submit or a new
  approval brings it back, and its check names who withdrew it:
  `waiting: withdrawn by the operator`.
- An approval that is dismissed, that a request for changes by the same person
  follows, or whose author may no longer push stops counting. With fewer left
  than `reviews`, or with no approval and no submit, the pull request leaves
  the queue, stays out of draft, and waits for a new approval or a submit.
  sluice counts once more right before it merges. One that GitHub doesn't
  answer for waits, with the rest of its group act, and the others merge
  without them. Its check says since when it waits for GitHub's answer.
- Where several hosts reach the branch, the host that leads it takes its
  pull requests in. Every other host asks GitHub nothing
  of them and withdraws nothing, and `sluice status` there shows the
  requests it follows, with the host that leads the branch.
- What the host that leads the branch couldn't ask GitHub is said:
  `sluice step` prints each on stderr, `sluice: warning: taking in main's
  pull requests: pull/41: …`, every step, and `sluice status` says it above
  the queue until a pass asks and meets nothing (`intake_refused` in
  `--json`). The branch's log holds each cause once, marked `intake`.
- sluice posts one check named `sluice` with the state (`waiting: …`,
  `queued behind …`, `testing …`, `failed: …`, `conflict: …`, `landed as …`)
  and comments when it sends one back.
- Once a combination has a result, sluice posts its report: one comment in
  the conversation, edited as it changes, the same text as the `sluice`
  check's details. A required test that ended without a pass also gets a
  check of its own on each system (`sluice / app:test (linux-x64)`); one
  that passed, was replayed, runs or waits gets none. Don't require these
  checks in a ruleset.
- The app needs Checks and Pull requests read and write; `sluice forge
  check` says so.
- Pull requests from forks are never taken.
- Pull requests already open when the host moves to this sluice wait once for
  a submit or an approval. Those in the queue leave it and wait too, also what
  an agent submitted through the older sluice, unless approvals offer them:
  each needs one new submit. Let the queue empty before the update. Update the
  host that leads the branch first, since an older sluice there merges what nobody offered,
  then each host that submits: an older one offers nothing. An agent that
  rebases or amends what it submitted before the update is refused: it merges
  the pull request's branch into its worktree and submits again.

## Who notices them

sluice starts its own host process when work arrives, which reads open
pull requests at each pass and moves the queue, and ends once nothing is
in play; nothing is installed for it. A pull request opened by hand has
nobody waiting on it: the host process notices it while it lives, or once
the next command of sluice's starts it. A watch kept going, `sluice
overview --json --watch`, keeps it noticing.

## GitHub settings

- Leave GitHub's merge queue off.
- Required approvals and status checks move from the ruleset, or branch
  protection, into `[branches.main.pull_requests]`: read them from GitHub,
  write them as `reviews` and `checks`, then remove them there on the
  user's word.
- No setting lets GitHub's merge button land while sluice only tests:
  what the button lands was never tested with what landed just before it.
  Asked for one, say there is none, and why, and offer this table.
- Turn on "dismiss stale pull request approvals" if new commits need a new
  review.
- The repository's own CI may keep running on pull requests; name its job in
  `checks` if it must pass first.

Reference: <https://agentplot.github.io/sluice/guides/pull-requests/>.
