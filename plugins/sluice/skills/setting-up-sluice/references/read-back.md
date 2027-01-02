# Reading a policy back

Say what `.config/sluice.toml` does in plain words, the same way every time:
after writing or changing it, before it is committed, and whenever the user
asks what their policy does. Read back only the gate: what each branch
pattern matches, what must pass there, what runs after each merge, whether its
work waits for an approval, and what a pull request into it waits for. `parallel`, `batch`,
`trust` and the rest were explained when they were chosen.

What sluice does with each key is the configuration reference's:
[`[tests]`](https://agentplot.github.io/sluice/reference/configuration/#tests-how-tests-run)
[`require`](https://agentplot.github.io/sluice/reference/configuration/#require),
[`policy`](https://agentplot.github.io/sluice/reference/configuration/#policy)
and [`approvers`](https://agentplot.github.io/sluice/reference/configuration/#approvers).
This page says only how to put it.

## The order

1. One sentence on `[tests]`.
2. One block per `[branches."<pattern>"]` table, in the order the file lists
   them. A block whose branch runs no check leads with the warning (below),
   a manual branch's says it waits for an approval (below), and one whose
   branch has a `pull_requests` table ends with what a pull request into it
   waits for (below). A table that spells its checks `required` gets the
   old word's line (below).
3. The moon notice, when any branch's checks are moon tasks.

```text
[tests] says how the checks run: as moon tasks, each run only when a
submission affects it. It chooses none of them; each branch below does.

dev/*  every branch whose name starts dev/, with no further / (dev/login)
  must pass: the moon tasks tagged check-fast (web:lint, web:test, api:test)

main
  must pass: the moon tasks tagged check-fast and e2e (web:lint, web:test,
  api:test, web:e2e)
  waits for an approval: each submission to main waits, untested, for an
  approval of its head by member-7f3a, then is tested and lands
  nothing reads approvals yet, so nothing can land on main. Set its policy
  to "auto"?
  a pull request into main waits until it is out of draft, has one
  approving review and the check qa/approved passes; then sluice tests it
  with what is ahead of it and lands it

These checks are moon tasks. Every host that runs them needs moon 2.6 or
later: this host has moon 2.7.1, and the repository's workspace is
.moon/workspace.yml.
```

Every pattern, task and version above is the example's: read each from the
policy, from moon and from this host before saying it.

## `[tests]`, in one sentence

Always say it, since nothing in `[tests]` chooses what runs on a branch:

- `runner = "moon"`: "`[tests]` says how the checks run: as moon tasks,
  each run only when a submission affects it. It chooses none of them; each
  branch below does."
- `runner = "command"`: "`[tests]` says how the checks run: `<command>`, the
  same on every branch below. No branch can choose different checks; that
  needs moon."
- No `runner`: "`[tests]` names no runner, so every run fails until it
  does."

## A branch pattern, in words

- A plain name is itself: `main` matches the branch `main` only.
- `*` stands for any run of characters without a `/`: `dev/*` is "every
  branch whose name starts `dev/`, with no further `/`", giving one
  example (`dev/login`, not `dev/a/b`).
- When a branch matches a plain name and a pattern, the plain name gives
  its gate; between two patterns, the one with more characters besides
  `*`.

## The checks

Under `runner = "moon"`, the line `must pass:` lists the branch's
`require`:

- `#tag` is "the moon tasks tagged `tag`", then in parentheses the tasks
  moon lists with that tag: up to eight, then "and N more". Several tags
  share one phrase: "the moon tasks tagged `check-fast` and `e2e`".
- `project:task` is itself: `cli:build`.

List a tag's tasks in the same shell sluice runs moon in (below):

```sh
moon query tasks --tags check-fast | jq -r '.tasks[][].target'   # each target; without jq, read "target" in the JSON
```

When moon can't run on this host, name the tags alone and say their tasks
could not be listed, beside the moon notice.

Under `runner = "command"`, one sentence covers every branch, in place of
each block's `must pass:` line: "`<command>` runs in full on every
submission to each of these branches." A `require` there gets its own
line on its branch: "`#test` is a moon target, which the command runner
never reads: only `<command>` runs."

## After each merge

When the branch's table names checks in `after_merge`, add one line after `must
pass:`, its names in the words of the checks above:

```text
  after each merge: the moon tasks tagged e2e (web:e2e), at the merged commit;
  no merge waits for them
```

Under `runner = "command"`, `after_merge` names the command's one check, which
then runs in full at each merged commit. Say nothing where the table has no
`after_merge`, or an empty one.

## Approvals

When the branch's table writes `policy = "manual"`, follow its `must
pass:` line with one line, the branch's pattern in place of `main`:

```text
  waits for an approval: each submission to main waits, untested, for an
  approval of its head by member-7f3a, then is tested and lands
```

Name each of `approvers` by its member ID, joined as "member-7f3a or
member-91c2". With no `approvers`, or `approvers = []`, say "by any member
of the drive". A new head waits for its own approval, so a submission
whose work changes waits again: say so when the user asks.

When the table also sets `approvals` above one, say that many approvals
of each head, in words, each by a different approver:

```text
  waits for approvals: each submission to main waits, untested, for
  approvals of its head by two of member-7f3a, member-91c2 and
  member-c044, then is tested and lands
```

Join the approvers as "member-7f3a, member-91c2 and member-c044". With no
`approvers`, say "by two members of the drive". An approver who approves
one head twice counts once. With no `approvals`, or `approvals = 1`, keep
the line for one approval.

Nothing reads approvals yet, so sluice refuses each submission to a manual
branch. End the block of each one with this line, and offer the change
before the policy is committed; make it only on the user's word:

```text
  nothing reads approvals yet, so nothing can land on main. Set its policy
  to "auto"?
```

Say nothing of approvals for `policy = "auto"` or no `policy`, even where
the table names `approvers`: the branch's work lands once its checks pass.

## The old word `required`

`required` is the gate's old word for `require`. When a branch's table
writes `required`, end its block with this line, the branch's pattern in
place of `main`:

```text
  spells its checks required, the gate's old word: sluice reads it as
  require and warns of it in sluice status. Rename it to require?
```

Offer the rename before the policy is committed, and rename the key only
on the user's word. A table that writes both `require` and `required` is
refused: say so, and ask which list the branch keeps.

## Pull requests

When the branch has a `[branches."<pattern>".pull_requests]` table, end its
block with one line, the branch's pattern in place of `main`:

```text
  a pull request into main waits until it is out of draft, <its
  conditions>; then sluice tests it with what is ahead of it and lands it
```

Its conditions follow "out of draft" as a list, the last joined by "and":

- `reviews`: "has one approving review", "has 2 approving reviews"; none
  when `reviews` is 0 or absent;
- `checks`: each by the name GitHub shows, "the check qa/approved
  passes", "the checks ci/test and qa/approved pass"; none when there are
  no checks.

With neither, the line is "a pull request into main waits until it is
out of draft; then sluice tests it with what is ahead of it and lands
it". A branch with no table gets no such line: work reaches it straight
from a worktree.

## When a branch runs no check

Under `runner = "moon"`, no test runs on a branch that has no `require`, or
`require = []`. Lead that branch's block with these words, the branch's pattern in place of
`dev/*`, before anything else about it:

```text
⚠ No tests will run on dev/*. Its policy names no check, so every
  submission to it lands untested. Name a check for it, or say that is
  what you want.
```

A required tag that no task carries (`moon query tasks --tags <tag>` lists
none), or a `project:task` that moon doesn't have, is a fault to mend. Every
combination fails the settings check for it, on every branch of the policy,
so nothing lands but the work that mends it. Before you commit, add the task
or take the check out of `require`. Ask the user which when you can't tell.
Where one is still there at the read-back, say so in its branch's block:
"`#suite` matches no task. Nothing else can land until a task carries it or
main stops requiring it."

For a branch on which no test runs, stop, and commit nothing until the user
answers:

- They name a check: add it to the branch's `require`, and read the
  policy back again.
- They say it is meant: write this comment on the branch's table header,
  and commit.

Only an answer to the warning counts. When the user said before the
read-back that a branch needs no tests, still write no comment, show the
warning and ask: they may not have known what leaving it out does.

  ```toml
  [branches."dev/*"] # no checks: lands untested, by choice
  ```

On a later read-back, a table with that comment leads its block with "⚠ No
tests will run on dev/*: every submission to it lands untested, by choice
(the comment on its table)." and asks nothing.

## The moon notice

When any branch's checks are moon tasks, say that every host that runs them
needs moon 2.6 or later, then what this host and repository have:

- this host's moon: the version, or "moon is not installed on this host";
- the workspace: ".moon/workspace.yml", or "the repository has no moon
  workspace, so these checks can't run".

Find moon the way sluice will:

- With `[tests] toolchain` set, inside that shell:
  `devenv shell -- moon --version` for `["devenv", "print-dev-env"]`,
  `nix develop -c moon --version` for `["nix", "print-dev-env"]`.
- Otherwise `moon --version` on `PATH`.
- A `.prototools` that names moon counts as present, since sluice installs
  what it pins before each run: say "the repository's `.prototools` pins
  moon `<version>`, which sluice installs before each run".

Below 2.6, say so: "this host has moon 2.5.1, older than sluice reads, so
sluice refuses to run these checks here until it is upgraded". Never
install or upgrade moon unasked.
