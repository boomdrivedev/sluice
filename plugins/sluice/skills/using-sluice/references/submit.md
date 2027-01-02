# Submitting

Full reference: <https://agentplot.github.io/sluice/reference/commands/>.

## Flags

| flag | effect |
|---|---|
| `--check` | Only forecast: would the head conflict with the branch and everything queued? Writes nothing. Prints `no conflict with <branch> or anything queued` or `would conflict: <paths> with #<id> (<agent>, <worktree>)`. |
| `--no-wait` | Return once queued (or once the pull request is open). |
| `--status` | Where this worktree's last submission, or its pull request, stands. |
| `--after 2,5` | Land only after those submissions. |
| `--priority N` | Higher goes first, ahead of lower-priority submissions not yet under test; the default is 0. |
| `--subject <text>` | One line saying what lands: the title of the pull request the submit opens, or of one it opened before, and the name of its landing commit. With several worktrees, once for each, in their order, or not at all. |
| `--match-head-commit <commit>` | Submit that commit or nothing: see "Refused: the head is another commit". Whole, or four characters or more of it. With several worktrees, once for each, in their order. |
| `--drive <id>` | The drive that the submission's work belongs to, as you name it: letters, digits, `-` and `_`. The submission keeps it, and its events go to that drive's store; with no `--drive`, it has none and they stay on the host. With several worktrees, every one's alike. |
| `--worktree <path>` | Submit from another worktree than the current directory. Given more than once, every worktree's head as one act, in that order: see below. |
| `--json` | One JSON document: the submission record when it finishes; `{id,head_revision,branch,ahead,wait}` with `--no-wait`, its `head_revision` the commit it took and its `wait` the command that follows it from any folder, `sluice wait <id> --branch <branch>`, and `{id,head_revision,branch,ahead,pull_request,wait}` for a pull request sluice queued at once; `{"conflict":null}` or `{"conflict":{paths,with}}` with `--check`; `{pull_request,branch,state,head_revision,wait}` for a pull request still waiting for its conditions, or its `head` and `draft` under `--status`, and `taken_in_by`, `{host}` naming the host that leads the branch, and `queue` where another host leads the branch and takes its pull requests in; under `--status`, with `sends`, the revision a submit from the worktree would send now; `{branch,submissions}` for several worktrees. A pull request's `wait` is the command that follows it by its number from any folder: start it in the background. |
| `--timeout 9m` | `wt submit` only: submit, then wait at most that long, exit `5` when it runs out; run again, follow the submission already made. See "Who moves the queue". |

## Refused: the head is another commit

```
refused: this submit is for commit 4f1c9ae2b7d05c83e91f6a4408d2c75be3a19f60, and the head of export is commit 8d2e07b65a1f4c39d0e8b7726f5a90c41e3db812
```

You gave `--match-head-commit`, and the head was another commit as sluice took
the submit. Nothing was queued or pushed, and an earlier submission of the
worktree is as it was; exit `2`. Use the option where you, a check or a person
looked at one commit: another commit made since is never submitted unseen.

Look at the new commit first. Then submit again, with the new commit in the
option. The command under `error.next` leaves the option out, so it takes
whatever the head is by then. `--json` lists each such head under
`error.heads`, with `given`, `expected_revision`, `head_revision` and, for
several worktrees, `worktree`. No other refusal has `heads`.

`more than one commit begins with 4f1c` means the shortened commit is too
short: give it whole. `no commit here begins with 4f1c9ae` means this host
doesn't hold that commit.

## Refused: the settings check

```
refused: export fails the settings check:
  .config/sluice.toml line 12, the gate of main, #nope: no task of the tree has the tag nope (judged by sluice 0.138.0)
the agent working in export adds the task or stops requiring it, in the same work, and submits again
```

sluice read its own settings at your head and can't use them. Nothing was
queued, and on a pull-request branch nothing was pushed. No setting turns the
check off, and submitting again unchanged is refused again. What to do depends
on the words:

- `no task of the tree has the tag nope`, or `the tree has no task app:nope`:
  your work requires a check that nothing gives, or removed the task of one
  that's required. Add the task, or stop requiring the check in
  `.config/sluice.toml`, in the same work. Removing a check from the policy
  changes what guards the branch: if that isn't your change to make, keep the
  task or tell the user.
- The policy doesn't parse, or no `[branches]` table names the branch: mend
  `.config/sluice.toml` where the refusal points.
- A line that ends with a rule's name in parentheses breaks that rule, one of
  sluice's for a release:
  - `(sluice-runs-in-a-workflow-by-its-own-action)`: your work
    changed `sluice.yml` or `sluice-pr.yml`, or the settings they're written
    from, and the file isn't what sluice writes. Run
    `sluice init actions --force`, which keeps your own steps between the
    `# sluice:` lines, and commit both files. Where one of your steps
    `leaves the checks job's steps`, move it between those lines yourself.
    If you didn't mean to change the file, put it back as the branch has it.
  - `(a-run-counts-only-through-a-signer-the-gate-trusts)`: your work
    has a gate require a check that no signer in its `trust` can give. The
    line names the check, its system and the signers that could. `trust` says whose
    results count, so tell the user which signer is missing, unless changing
    it is your work.
- `[pools.github] setup names bun, which sluice does not know`: name a setup
  that sluice knows. If a newer sluice knows it, this host's sluice, whose
  version the refusal gives, has to be updated first: tell the user.
- `unit/a lacks the latest of main: take main in first`: the table or the task
  may have landed since you branched. Merge the branch, then submit again.

`--json` lists each refusal under `error.settings`, with its `file`, `line`,
`gate`, `entry`, `why` and `sluice`, the version that judged it, and its `rule`
where it breaks one.

A `warning:` that says the task runner could not be started means that the
submission was taken with its required checks unread; its combination is
checked all the same. A `warning:` that says `the submission waits until work
lands that adds the task or stops requiring it` means that the branch itself
has the fault: you're not blamed, and submitting again changes nothing. The
work that mends it lands as any other.

Two submissions that each pass can fail together, as when one removes the task
the other requires. The later one is then blamed for `settings check`, with
the same lines. Take the branch in and mend it the same way.

## Refused: a required task kept out of CI

```
refused: main requires root:integration (.config/sluice.toml line 59), which the task runner in this worktree keeps out of CI, so it is never run and main cannot pass while it is required
the agent working in integration lets it run in CI there, or drops it from main's policy in the same submission that lets it run, and submits again
```

The branch requires a task the task runner, in your worktree, never runs
in CI (moon's `runInCI: false` or `skip`), so no combination can pass.
Nothing was queued, and on a pull-request branch nothing was pushed. A task
required through a tag names it: `requires app:serve through #check-fast`.
The way on is a commit in your worktree that lets the task run in CI, or
that drops it from the policy together with such a commit; the submission
that does is taken. Submitting again unchanged is refused again. When the
runner can't be asked (its toolchain fails), the submission is taken with a
`warning:` line, `warnings` under `--json --no-wait`, and the run reads the
task missing as before.

## Refused: the pull request holds commits you lack

```
refused: export lacks 1 commit of pull request #41, which this submit would take off its branch:
  8079db3 Fix the lock
the agent working in export takes it into its branch and submits again
```

Somebody pushed to your pull request's branch, and your worktree doesn't
have it. Where no pull request is open, the refusal says `that its branch on
the remote holds` and means the same. Nothing was pushed, and the pull request and its submission are as
they were; exit `2`. Fetch the pull request's branch, merge it into yours,
and submit again. Never force the push yourself: it would drop their work.

One exception: no pull request is open, and the commits it names are your own,
from before you rebased a branch that you pushed yourself. Don't merge them
back. The refusal's last line, `If they are your own from before a rebase:`,
gives the exact push: run it as written in that worktree, then submit again.

You may rebase or amend work that you submitted from this worktree: that
submit goes on. It is refused when somebody else's commit is on top, or when
the work was submitted under another name or from another repository.

A push refused because a commit arrived during the submit leaves that commit
on the branch: submit again, and the refusal above names it.

## Refused: a take of the base is under test

```
refused: bolt/x takes main in as #5, testing: a submission of bolt/x to main is taken once #5 is decided
```

The branch follows the branch you submitted it to, its base, and a take of
the base into it is under test: the submission sluice made to carry the
base's last landing into the branch, which goes through the branch's own
queue. A take that only waits for room refuses nothing: your submission is
taken, and the take waits behind it.
The submission of the branch to its base, by name (`--head bolt/x`) or from
a worktree on it, waits for that take to be decided, so the base never tests
a head of the branch the take is about to move. Nothing was queued. The way
on is `sluice wait <id> --branch <branch>` (`sluice wait 5 --branch bolt/x`),
then the same submit again. A submission that replaces the branch's own one
already in the base's queue is taken: the take waits behind it.

`--json` lists each such take under `error.takes`, with its `number` and its
`state`. No other refusal has `takes`: where it's there, the answer is "not
yet", and the same submit is taken once the takes are decided.

## Refused: the branch is over

```
refused: bolt/x is over: main holds all of its work. Make a new branch from main: sluice branch create <branch> --from main
```

You submitted the base to a branch that follows it, and the base holds all
of that branch's work already, so there is nothing to bring up to date.
Nothing was queued. Go on in a new branch, made with the command the
refusal gives.

## What a waiting submit prints

```
submission 12 to feature/x · 1 queued ahead (#11) · commit 7b52009
testing feature/x + #11 + #12 · 3s of 15m
testing feature/x + #11 + #12 · 30/33 tasks · running tests:t-cards 1m10s, tests:e2e 40s · 1m52s of 15m
testing feature/x + #11 + #12 · 4 tasks to run, 29 replayed
passed · landed as b7d2e94
```

While it waits it prints a line each time its combination's tasks move:
how many have ended of how many, up to three running with how long each
has run, and the combination's time against its limit. `sluice status
<branch>` and `sluice status <id>` show the same line.

`N tasks to run, M replayed`: with moon, only affected tasks run, and a task
whose inputs did not change may replay its earlier result, when the branch
trusts `"cache"`.

A change no required check reads, such as docs, lands at once without
waiting for the combinations under test, which keep their results and
land after it untested again:

```text
landed as 4e1a07c beside the queue: no required check reads its changes
```

Under `--json` its record has `"beside": true`. When a combination's
checks would read it, or it conflicts with a submission ahead, it takes
the queue and says `waits behind #13: its checks read this change` or
`conflicts with #13's work`; its record has `"beside": {"behind": 13,
"why": "read"}`. A change to `.config/sluice.toml` or to the runner's
own settings always takes the queue.

## Several worktrees as one act

Submit a set as one act when its heads must be queued together, such as
approved feature branches landing on `main`. Submitted one by one, a round between
the submits can test the first alone, and land it before the rest are
queued.

```sh
sluice submit main --worktree ../feature-a --worktree ../feature-b --worktree ../feature-c
sluice submit main --worktree ../feature-a --worktree ../feature-b --no-wait --json
# {"branch":"main","submissions":[{"id":41,"head_revision":"4f1c9ae…","worktree":"../feature-a","ahead":[]},{"id":42,"head_revision":"8d2e07b…","worktree":"../feature-b","ahead":[41]}]}
```

- All or none: a refused worktree (uncommitted changes, named twice) is
  named with why, nothing is queued, exit `2`.
- In order: each is queued after the one before; `--after` and
  `--priority` apply to every one alike.
- Then each is its own submission. One that fails or conflicts is sent
  back alone and the others land; wait on each with `sluice wait <id>
  --timeout 9m --json`, as on any submission.
- A waiting act reports each one's outcome in order and exits `0` when
  all landed, otherwise with the exit of the first that did not. Under
  `--json`, one document: `{branch,submissions}`, each item that
  submission's record plus its `worktree`.
- `--check` and `--status` take one worktree (exit `64` with more).
- `--subject` is given once per worktree, in their order, or not at all
  (exit `64` otherwise); each names its own submission.
- On a branch that takes pull requests, each item of `submissions` for a
  pull request still open gives its `wait`, `sluice wait main
  --pull-request 41`, and a waiting act stopped or out of time says
  `still open: #41; sluice wait main --pull-request 41` for each.

## Who moves the queue

A round is one pass of sluice's work on a branch: read the queue, start
tests if there is room, read finished tests, blame a failure, land what
passed. sluice's own host process runs them, for every repository on the
host: a submit, waiting or not, tells it of the submission, starting it
where none runs, and it ends once no queue has work. Nothing needs to be
installed or kept running for it, though a machine that runs queues for
other hosts may keep `sluice daemon` running, which never ends for being
idle.

- A waiting `sluice submit` / `wt submit` follows the host process to the
  outcome, and runs no round.
- `sluice wait <id>` does the same for a submission made with
  `--no-wait`; `--timeout 9m` returns after that long, exit `5`, with the
  submission's record under `--json`, for a caller whose calls are capped.
  It removes no worktree. A round the host process could not run is said
  once on stderr, and the wait goes on.
- `wt submit <branch> --timeout 9m --json` does the same under worktrunk,
  from submit to landing: run in the background again while it exits `5`,
  it submits once, as `--no-wait` does, its answer on stderr, then follows
  that submission as `sluice wait <branch>` does, with the same output,
  document and exits. Run again where the worktree's submission stands
  (queued, under test, passed or landed, of the revision `sends` names, a
  submit from the worktree would send now) or its pull request is open and
  ready there, it submits nothing and follows it. Once it lands, it
  releases and removes the worktree, at once when it had already landed;
  `--no-remove` keeps it. `wt submit <branch> --no-wait` run again where
  one stands answers with it, as `--status` prints it, submits nothing and
  removes nothing. Only a new head submits again: where one stands,
  `--after` or `--priority` exits `64` and names `sluice amend <id>`.
  `--timeout` with `--no-wait`, `--check` or `--status` exits `64` and
  submits nothing. A new commit, or a submission blamed, in conflict or
  withdrawn, is submitted again.
- `sluice step <branch>`: one round, asked of the host process, then
  exit. On a branch with pull requests, it takes the branch's open pull
  requests in first, those opened by hand among them.

## Branches on GitHub

With `remote = "origin"` on the branch, every round fetches the branch
first, and a landing is a push that only succeeds if the branch has not
moved (always a fast-forward of what it tested on). "landed" is reported only once GitHub accepted the push. A refused
push is logged as `refused` and the next round tests again on the new tip.

## Pull requests

With `[branches.main.pull_requests]`:

```
$ wt submit main --subject "Batch review cards"
pushed batch-review · opened #41: Batch review cards · commit d23ac2b
waiting: needs 1 review, qa/approved
  forecast: merges without conflict behind #38, #40
queued behind #38, #40
testing main + #38 + #40 + #41
passed · landed as b7d2e94
```

- `--no-wait --json` answers with the pull request's `wait`, the command
  to start in the background, again for as long as it exits `5`, from any
  folder of the repository:

  ```
  $ sluice submit main --no-wait --json
  {"id":12,"head_revision":"8d2e07b…","branch":"main","ahead":[],"pull_request":41,"wait":"sluice wait main --pull-request 41"}
  $ sluice submit main --no-wait --json
  {"pull_request":41,"branch":"main","state":"waiting: needs 1 review","head_revision":"8d2e07b…","wait":"sluice wait main --pull-request 41"}
  $ sluice wait main --pull-request 41 --timeout 9m --json
  ```

  The first answer is a pull request sluice queued at once, and the
  second one still waiting for its conditions. In words, the answer ends
  with `wait: sluice wait main --pull-request 41`.
- Where another host leads the branch and takes its pull requests in, the
  answer gives `taken_in_by` and `queue` too. `queue.submission` is the
  number on the host that takes the request in, never one to hand to
  `sluice wait`: on this host it may name another submission, or none.
  Follow the pull request with its `wait`.
- Its title is the `--subject`, or your branch's name with none. A later
  `--subject` retitles a pull request sluice opened, never one a person
  opened; a submit with none leaves the title as it is.
- The pull request waits while it is a draft or misses a review or a check
  the policy names, then joins the queue. Your submit offers the commit it
  pushed, and that holds while it waits: don't submit again.
- `waiting: needs a submit or an approval` means that nobody offered its
  latest commit, as on a pull request opened by hand: submit it from its
  branch. From a branch that sluice lands on it reads `needs a submit`.
- Text that a person wrote in the description stays; your submit adds its
  marks beneath.
- `needs qa/approved (skipped the draft: run it again)` means that system
  skipped the commit while it was in a draft, which counts for nothing.
  Have it run its check again on the pull request, or push a new commit.
- A submit of new commits replaces its submission in the queue
  (`withdrew its submission 12`), and the new commits wait for their
  conditions.
- Sent back (blamed, timed out, in conflict, withdrawn), or moved by
  commits no submit pushed, it is a draft until your next submit, whose
  line ends `marked ready for review`; the check reads
  `waiting: the next submit`. The same commits submitted again are
  tested again.
- sluice posts a `sluice` check on its latest commit with the state, and a
  comment when it sends one back.
- A submit following a pull request exits `1` when it is closed without
  landing.
- Never press GitHub's merge button on such a branch.

## Landing commits

One merge commit per submission: first parent the branch, second parent your
head. Its first line names the work: the submit's `--subject`, the title of the
pull request it was taken from, or your branch with neither. By default:

- A Conventional Commit, such as `feat: batch review cards`, is the first line
  whole. Give one where the landing is to read as a feature or a fix.
- Any other subject, and a branch's name, follows `chore(land)` and the
  submission's number: `chore(land): #12 Batch review cards`.

A policy's own `[landing] subject` holds for every subject. Trailers record the
submission's number, who submitted it, what was tested and the revision whose
gate judged it:

```
Sluice-Submission: 12
Sluice-From: agent-1 (touches)
Sluice-Tested: 9ab3d07c11
Sluice-Result: passed (2 run, 31 replayed)
Sluice-Judged-At: c41e8f2d907a3b5e1c6f84d2a0b9e7c3f5182d6a
Sluice-Signed-Result: cli:build@linux-x64 sha256:9f2b6c41d7e80a35c1f4e96b2d70a8835e1c94f6b07d2a3e8c5f1b6490d7e2a4
```

`Sluice-Judged-At` is, in full, the revision of the branch whose checks and
policy your work was judged by: the one the landing moved the branch from.
Submissions that landed together name the same one, so read it there and
never from the commit's first parent.

A change that landed beside the queue names no combination, since none
was run. Its result is its own, passed with nothing run, followed by the
result that covers the revision it landed on, by the revision of the
branch that result landed as and its own words:

```
Sluice-Submission: 15
Sluice-From: agent-4 (guide)
Sluice-Result: passed (0 run, 0 replayed) beside the queue: no required check reads its changes; covered by the result at b7d2e94f031c5a8e6d2f40b9a7c3e1d58f6a2b47, passed (2 run, 31 replayed)
Sluice-Judged-At: b7d2e94f031c5a8e6d2f40b9a7c3e1d58f6a2b47
Sluice-Signed-Result: cli:build@linux-x64 sha256:9f2b6c41d7e80a35c1f4e96b2d70a8835e1c94f6b07d2a3e8c5f1b6490d7e2a4
```

A tool that reads a branch's head as passed reads the first word of
`Sluice-Result`, which is `passed` on every landing.

`Sluice-Signed-Result` names, by its hash, the signed result of each required
check that makes files, on each system. `none` says there is nothing to name,
and `later-entry` that a later landing of the same push names them.

The plain `sluice submit` leaves your worktree and branch in place, and
so does `sluice wait`; `wt submit` removes them on landing (`--no-remove`
keeps them), whether it waited from the start, under `--timeout` in
rounds, or was run again to follow a `--no-wait` submission. A
`--no-wait` run removes nothing. Never remove a landed worktree by hand:
run `wt submit <branch>` again in it.
