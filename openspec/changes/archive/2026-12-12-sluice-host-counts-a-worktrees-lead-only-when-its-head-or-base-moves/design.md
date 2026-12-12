## Context

A followed worktree's line is read by `reader` in
`crates/sluice/src/host_process/worktrees.rs`, on the pool for blocking
work, at the follow's start, at each file event of the repository, at
each new overview document and at the backstop. Each read runs `line`,
which opens the repository with gix, reads the worktree with
`git_read::seen`, and for each branch the overview lists at a revision
runs `ahead`: a lookup of the revision's commit and a walk of the head's
history hidden by it. `seen` takes the head with `head_id`, which peels
it and so opens the head's object. The followers of one folder share one
follow and one read in flight (`one-read-in-flight@46e5af6765be`); the
follow ends with its last follower.

The reads are many because the triggers are: every ref the repository
writes, sluice's own records among them, and every new document of a
round, reads every followed worktree of that repository. See proposal.md
for the profile that found it.

## Goals / Non-Goals

**Goals:**

- A read of a followed worktree's line where its head and each counted
  revision stand walks no history and opens no object
  (`a-read-of-sluices-overview-walks-no-history@c1635c88b06c`).
- A move of the head or of a branch's revision is counted once, at the
  first read after it.
- The line gives `behind` beside `ahead`, as the invariant has sluice
  host keep both.

**Non-Goals:**

- Fewer reads. The triggers stay as
  `residents-learn-of-change-from-events-and-poll-once-a-minute-as-a-backstop@3d0e00e2473a`
  and the spec's "A worktree's line is read from file events and once a
  minute" have them.
- Kept counts that outlive the host process. A count is derived from
  the host's own git state, so the host keeps nothing that a restart
  loses (`the-host-process-keeps-nothing-the-records-do-not-hold@f3fce0cc01d9`):
  a follow that starts counts once.

## Decisions

### 1. Each folder's follow keeps its counts, by the pair it counted

`reader` makes, for its follow, one kept set of counts shared by each of
its reads, and `line` takes it. The set maps a pair, the head's id and a
branch's revision, to its `Lead`: `ahead`, the commits of the head that
the revision does not hold, and `behind`, the commits of the revision
that the head does not hold. For each branch the read is given, `line`
takes the pair's kept lead where the set holds the pair, and otherwise
counts the pair and keeps it. After a read that used at least one
pair, the set holds only the pairs that read used, so it stays as small
as the overview's branch list. A read that used none leaves the set as
it was: one with no head, or one given no branch at a revision, as
before the repository's first document or with a document whose read of
the queue failed. So a document that lists no branch, between two that
list `main` at one revision, has the second count nothing again: a walk
with neither the head nor the revision moved is what
`a-read-of-sluices-overview-walks-no-history@c1635c88b06c` forbids. A
pair whose head and revision are one commit is `0` and `0` with nothing
looked up, as `ahead` does now.

Two branches at one revision share one count, since a pair has one
lead whatever branch names it.

Alternatives considered:

- *A host-wide set keyed by repository, head and revision.* Worktrees at
  one head would share a walk, as places cut from one base do until they
  commit. It needs its own pruning, since no follow owns its entries, and
  the gain is one walk per extra worktree per move. Each follow keeping
  its own ends with the follow and needs no pruning beyond its last read.
- *Keeping each branch's last count by branch name.* A pair is what
  decides a count, and keying by it lets two branches at one revision
  share one and drops a branch the overview no longer lists by itself.

### 2. The head is read from the refs alone

`git_read::seen` takes the head as the id that `HEAD`, or the branch it
names, holds, with gix's `Head::id`, and no longer peels it with
`head_id`. A branch and a detached `HEAD` name a commit, so the id is
the same. With it, a read where nothing moved opens the repository's
config and refs and no object: the revision's commit is looked up, and
the history walked, only for a pair the set does not hold.

Every caller of `seen` reads the head this way: the guard, the
profiles' reads of a worktree and worktrunk's, each of which wants the
commit a branch names and none of which wants an object opened to get it.

Alternative considered: *a separate unpeeled read for the line alone,
`seen` left peeling.* It keeps two reads of one worktree that differ only
where a branch names a tag object, which git never makes of a branch.

### 3. `behind` is counted beside `ahead`, from one move

A pair not held is counted with two walks: the head's history hidden by
the revision for `ahead`, and the revision's history hidden by the head
for `behind`, as `git rev-list --count` counts `at..head` and
`head..at`. Each walk happens once per move. A revision this host holds
no commit of gives no count, and the branch is in neither `ahead` nor
`behind`, as `ahead` omits it now. Such a pair is not kept, so the next
read looks for the commit again, as a fetch may bring it without moving
the head or the revision.

`WorktreeLine::behind` is a map from branch to count beside `ahead`,
read with a default of none, so a client of an older `sluice host` reads
a line without it, and an older client ignores it.

Alternative considered: *keeping `behind` in the host and leaving it off
the line.* The count would be kept for no reader. The invariant keeps
both, and the line is where a reader gets what sluice host keeps of a
worktree.

### 4. A read that fails keeps the counts

A read that fails before it counts, at the repository's open or the
worktree's read, leaves the set as it was; the line keeps the last line
with the failure's words, as now. A read takes the set out for its
count and puts it back once it is done, so a read that panics on the
pool loses the set, and the next read counts each pair once again.

## Risks / Trade-offs

- [A count kept for a pair whose history changed under it] → A commit's
  id names its whole history, so a pair's counts cannot change; only a
  shallow clone deepened by a fetch can show more history for one pair,
  and a sluice host's copies are full clones.
- [A revision this host lacks is looked up at each read] → A lookup of a
  missing id opens no object. It lasts only until a fetch brings the
  commit, which `sluice-host-alone-fetches-and-only-when-an-act-asks`
  makes rare.
- [A worktree far behind its base walks a long history once per base
  move] → Once per move, against each read today; the walk is the same
  gix walk `ahead` already makes.

## Migration Plan

No state changes. A `sluice host` of this change counts each follow
once at its start; one handed over to counts afresh. A client reads
`behind` where the line has it.
