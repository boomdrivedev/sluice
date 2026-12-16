# Design

## Context

This change builds the new words of item 5 of
`sluice-host-alone-fetches-and-only-when-an-act-asks@bc314639bc63`.
See proposal.md for why.

What stands on the bolt this change is cut from:

- `Instance::early_check: Option<Duration>` (`crates/sluice/src/instance.rs`)
  is `Some(interval)` only where `[conflicts] early_check = true`.
  `switched(on, interval, key)` reads it and also reads
  `[clones] refresh`. Each interval is validated whether or not its
  switch is on, and it is 5 minutes where unset, a minute at least
  (`the-refresh-and-the-early-checks-intervals-are-a-minute-at-least@4a31ca7598d5`).
  `changed_tables` names `[conflicts]` where `early_check` differs, and
  the host process takes that change up in place.
- `host_process/conflicts.rs` holds the check's timer. The timer checks
  at each interval's start, and again at once when a change of the
  settings is taken up. For each repository of the host's index,
  `with_work` takes each session's place whose worktree exists and whose
  head the branch's held revision does not contain. The check asks each
  of those branches' remotes once by `Branch::ask`, unless an act's
  answered fetch began within the interval. It then merges each head with
  `Branch::merges` and keeps a `BaseCheck` by `Checkout::checked`. A
  finding that differs from the last, `at` aside, wakes the repository's
  readers by `Tasks::event`.
- `BaseCheck` (`crates/sluice-seams/src/lib.rs`) is
  `{at, branch, onto, head, merges, paths}`. `worktree_json`
  (`crates/sluice/src/lib.rs`) gives it in `sluice status --json`'s
  `worktrees[]` and, through `sessions_json`, in the overview's
  `sessions[]`. `base_check_text` writes the status line.
- The overview is the document that sluice host's socket sends each
  subscription (`host_process/subscription.rs`) and its answer to the
  `overview` ask. A document is sent again only where it changed in a
  part other than its time. flume host subscribes to each repository's
  folder there (flume's `profiles/merge_queue/sluice/subscription.rs`),
  so the finding reaches flume with no new ask.
- `Sluice::follows(branch)` (`crates/sluice-core/src/takes.rs`) gives the
  base a branch follows: its records' `made_from`, where the policy at
  its held revision gives `follow_base`. It reads the records and the
  revision as the host holds them, and asks no remote.
  `State::branches` lists the branches that have records.
- `LocalRefs::merges` (`profiles/local_refs.rs`) runs
  `git merge-tree --write-tree`. Each branch seam that wraps `LocalRefs`
  passes the call on: `branches.rs`, `pushed_refs.rs` and
  `github/pulls.rs`. The fakes merge their own trees.

## Goals / Non-Goals

**Goals:**

- A host that sets nothing runs the check, and `early_check = false`
  stops it.
- A finding names what an agent needs to act: the files, and the commits
  of the branch that changed them.
- No new ask on the socket, and no new read of the history at a read.
- A worktree whose branch sluice's take keeps current is not checked
  twice.

**Non-Goals:**

- No change to which worktrees sluice holds, or to how the check fetches.
- No change to flume. flume reads `sessions[]` under its own claim.

## Decisions

### D1. On where unset, off only where `false`

`switched` takes the switch's default: `[clones] refresh` stays off
where unset, and `[conflicts] early_check` is on where unset. So
`early_check` is `Some(interval)` unless the file holds
`early_check = false`. `early_check_interval` with no `early_check`
gives the interval the check runs at. `read("")` and
`early_check = true` now read alike, so `changed_tables` names no table
between them. A file with `early_check = false` and the file with none
differ in `[conflicts]`.

The module keeps `early_check` an `unset` option, written only where the
host sets it, so sluice's own default holds where the module says
nothing. Its description says `true` is the default, and that `false`
turns the check off.

*Alternatives.* A new key that turns the check off, such as
`skip_early_check`: two keys for one switch, and the old key would still
mean on. The module writing `early_check = true` where unset: a host
with no module would still have the check off, against the decision.

### D2. A worktree at a following branch's head is passed over before the ask

Once in each interval, for each repository that has a place with work,
the check reads the revision of each branch that follows a base. These
are the branches of `State::branches` that have a held revision and that
`Sluice::follows` gives a base. `with_work` gives no work for a place
whose head is one of those revisions. So such a place gets `None`
written, as a place with no work does, and its branch's remote is asked
nothing for it. The set is read only where some place has work, from
the host's copy, with no remote asked.

The test is the head's revision, as the decision words it. A bolt's base
place sits at the bolt's head and runs `sluice exec main`. The take into
the bolt merges `main` in and finds a conflict at its forming
(`a-conflict-is-found-at-forming-and-removes-only-its-entry`). A commit
on top of that head is work that no take checks, so it is checked again.

*Alternatives.* Pass over only where the following branch's base is the
branch the place's last `sluice exec` named: narrower than the decision,
and a place checked against another branch is a reading no tool makes.
Read the worktree's checked-out branch name: a place can be detached, or
on a unit's branch at the bolt's head, and the decision names the head.
Check and then drop the finding: that spends an ask the decision saves.

### D3. The commits: a seam that lists them, read at the check

A new seam method, `Branch::contesting(onto, head, paths, most)`, gives
the commits of `onto` that `head` lacks and that change one of `paths`,
newest first, at most `most`, and the count of the rest. `LocalRefs`
runs `git log --format=%H%x00%s <onto> ^<head> -- <paths>` in the
repository, as `merge_tree` runs git, and counts what it does not keep.
git's own history simplification applies. A landing commit that only
brought a contested change in is passed over, and the commit that made
the change is named. Each wrapping seam passes the call on. The fakes
walk their own commits from `onto`, excluding what `head` holds, and keep
each whose own change touches a path. The submit's stand-in in
`sluice-core/src/ops.rs` is unreachable, as its `merges` is.

`BaseCheck` gains `commits: Vec<ContestingCommit { revision, subject }>`
and `more_commits: usize`. Each is skipped in JSON where it is empty or
0, and read as empty where an older sluice kept the finding. The check
calls `contesting` only where the head does not merge, with `most` 10.
Where `onto`, `head` and `paths` are as the last finding's, it keeps the
last finding's commits and walks nothing, since they follow from those
three. The comparison that keeps a finding's `at` takes `commits` and
`more_commits` in, so a new commit that contests a file is a new finding
and wakes the readers.

The status line becomes
`no longer merges with <branch> at <onto>: <paths>, by <commits>`,
the commits in short form, and `and <n> more` where `more_commits` is
given.

The commits are read at the check, never at a read, so a read of the
overview walks no history
(`a-read-of-sluices-overview-walks-no-history@c1635c88b06c`).

*Alternatives.* Every commit: a long-lived bolt can hold hundreds, and
each overview is sent to each subscriber at each change. Ten is enough
to act on, and `more_commits` says the list is cut. The newest commit
alone: an agent that merges needs to know each change it resolves. The
submissions of the branch's records that landed the change: the decision
names commits, any tool can show a commit with git, and a branch that
no sluice lands on has no records. A walk with gix in the host process:
`git log`'s path limiting and its history simplification are what a
reader of the commits expects, and the check is not a read.

### D4. The socket needs no new ask

The finding is in `sessions[]` of the overview, which is the document
the socket sends each subscription and its answer to `overview`. A
finding that changes wakes the repository's readers, so each
subscription to the repository is sent the new document. One that finds
the same writes nothing and wakes nothing. The end-to-end test follows
the repository's folder on the real socket. It holds worktree `A` by
`sluice exec main`, moves `main` on the test's bare origin by a change
to the same line, and then changes `[conflicts] early_check_interval` in
the host's file. The host process takes the change up in place, and a
change taken up starts a new interval at once, so the check runs with no
wait of a minute.

*Alternatives.* A `base_check` on the subscription's `worktree` line:
flume follows each repository's overview and no place's worktree line,
and the overview already holds the finding for every place of the
repository. A new `findings` ask: a second read of what the overview
gives.

### D5. Claims

The finding's list of commits, D3, is a decision of this change. It is
proposed to Boom as
`the-early-checks-finding-names-ten-of-the-branchs-commits-that-contest-it`,
with `sluice-host-alone-fetches-and-only-when-an-act-asks@bc314639bc63`
as its source. `a-host-fetches-only-for-an-act-even-under-load@19964faff924`
names the refresh of the copies as the one ask on a schedule. Its "Breaks
the rule" counts a call that no act needs while the refresh is off, which
the early check is now by default. A new version is proposed that names
the early check's calls: one in each interval for each branch that a
held worktree with work is checked against, unless the host turns the
check off, and none for a worktree at a following branch's head. It
binds boomdrive, flume and sluice, and only its words for the early
check change.

## Risks / Trade-offs

- [A host that set nothing now fetches each branch a held worktree with
  work is checked against, once in each 5 minutes] → this is the
  decision's budget. The floor, the wait after a refusal, the hold of a
  remote host and the bound of 4 fetches at one time hold for each ask,
  and an ask is skipped where an act fetched within the interval.
  `early_check = false` turns it off.
- [A test that starts sluice host from settings read from text now runs
  the check] → the check runs only for a repository of the index with a
  held worktree with work. The count's tests, `cli:count`, run with the
  new default, and the tests that build an `Instance` by hand keep
  `early_check: None`.
- [A place that never ran `sluice exec` gets no finding] → as before;
  the site says which worktrees the check reads (proposal, Out of scope).
- [`git log` runs once in each interval for each place that does not
  merge] → only where `onto`, `head` or `paths` moved since the last
  finding.
- [An older flume or plugin reads `base_check` with `commits`] → the
  keys are new, and a reader that does not know them passes them over.

## Migration Plan

A host that leaves `[conflicts]` unset runs the check from the release
that holds this change, once its sluice host starts. A host that wants it
off sets `early_check = false` first, by its file or by the module's
`services.sluice.settings.conflicts.early_check`. A rollback to an older
sluice reads `early_check = false` as off and an unset key as off, so
no file needs a change to go back.
