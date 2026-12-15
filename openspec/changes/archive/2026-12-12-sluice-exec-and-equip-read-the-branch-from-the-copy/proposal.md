## Why

The decision `sluice-host-alone-fetches-and-only-when-an-act-asks@34b95f7bcec1`,
item 2, names `sluice exec` and an equip among the reads: each reads the
branch and its gate from this host's copy, gives the copy's age, and
asks no remote. Today both ask the branch's remote first. `sluice exec`
and `sluice equip` read the branch with `Branch::fetch`, which asks the
remote before it reads. exec's forecast fetches the submitted heads and
the combinations where this host lacks one. `sluice exec --release`
reads the release command the same way. So each agent's run of its
checks calls the remote. The gate is still read from the branch's
current revision, never a place's
(`a-branchs-gate-is-read-from-its-current-revision@69972742d595`). For
a read, that revision is the one this host's copy holds.

## What Changes

- **exec reads its branch from the copy.** `sluice exec <branch>` reads
  the branch's revision, and the policy and gate at it, from this
  host's copy as last fetched. Its forecast forms on that revision
  from what the copy holds. Where this host lacks a head or a
  combination the forecast needs, exec forms none and runs as before.
  Nothing it runs asks the remote.
- **equip reads its branch from the copy.** `sluice equip <branch>`
  with no `--at` reads the branch's revision and its policy from the
  copy, and asks the remote nothing. `--at` reads nothing of the branch,
  as before.
- **A release reads the copy.** `sluice exec --release` and
  `sluice release` read the release command from the policy at the
  branch's revision in the copy. A held worktree reads its own branch
  there, and an unheld one reads the default branch there.
- **Each says the copy's age.** For a branch on a remote, exec and
  equip say a line, `read <branch> at <revision> from this host's copy:
  <remote> as fetched at <began>`. Where no fetch is kept, the line ends
  with `<remote> never fetched on this host` instead. Where a refusal of
  a later fetch stands, it adds the first line of the remote's words,
  as the overview says them. `--json` adds `copy` to each document:
  `{remote, began, ended, refused}`, as the overview's `copies` gives
  it, or `null` for a branch in this host's own refs and for
  `equip --at`.
- **A branch the copy lacks is refused as such.** Where this host's copy
  of the branch's remote holds no such branch, exec and equip refuse,
  exit 2 and run nothing. The refusal says that this host's copy of
  `<remote>` holds no `<branch>`, with the copy's age.

## Capabilities

### New Capabilities

None.

### Modified Capabilities

- `remote-branch`: exec, equip and a release read a branch on a remote
  from this host's copy and ask the remote nothing. A branch the copy
  lacks is refused naming the copy.
- `exec-checks`: `sluice exec` says the age of the copy it read, and
  `--json` gives it as `copy`. exec's forecast forms from the copy and
  fetches nothing, and is `null` where this host lacks what it forms
  on.
- `equip`: `sluice equip` reads the branch's revision from the copy and
  says the copy's age, and its document gives `copy`.

## Out of scope

- The head ask on sluice host's socket, and sluice's command that
  refreshes a repository: change
  `sluice-host-answers-the-head-of-a-branch-as-the-remote-holds-it-now`,
  on its own bolt. Once that command exists, the refusal of a branch the
  copy lacks can name it as the next step. Until then, the refusal names
  `sluice overview`.
- The acts that fetch, a round that waits on its own host only, and
  the wait's ask once a minute: change
  `sluice-host-fetches-only-for-the-acts-it-names`.
- The bound of 4 fetches and the hold of a whole remote host: change
  `sluice-host-bounds-its-fetches-across-the-whole-host`.
- The refresh of the copies and the early check for conflicts as host
  settings: change
  `sluice-host-refreshes-the-copies-and-checks-for-conflicts-where-the-host-turns-it-on`.
- The count that drives sluice host's own pass, and the check of the
  modules that fetch: chore
  `sluices-count-runs-the-real-pass-and-its-fetch-code-holds-no-dead-path`.
  exec's and equip's tests count their own calls in the tiers, not in
  `cli:count`.
- The host's own writes, which push: a session run's signed results,
  and the `released` events a release logs. Each keeps the fetch of its
  write's lease, as the decision leaves them.
- The age of the copy in `sluice status` and in flume's status.

## Impact

- `crates/sluice-core/src/session.rs`: `session_plan`,
  `session_forecast` and `release_policy` read the copy.
- `crates/sluice-core/src/ops.rs`: `forecast_onto` asks only where its
  caller lets it.
- `crates/sluice-core/src/equip.rs`: `equip` reads the copy.
- `crates/sluice/src/exec.rs`: the copy's line, `copy` in the document,
  the copy carried through a hand-over, and the refusal of a branch the
  copy lacks.
- `crates/sluice/src/equip.rs`: the copy's line, `copy` in the
  document, and the same refusal.
- `crates/sluice/src/overview.rs`: the copy's words, shared with exec
  and equip.
- `crates/sluice/tests/support/`: a test host whose copies a test sets.
- `crates/sluice-fakes/src/lib.rs`: a count of the fetches of the
  submitted heads and the combinations.
- `site/src/content/docs/reference/commands.md`: exec's and equip's
  copy line and `copy`.
