## Why

herdr's sidebar, the agents' status lines and crew follow worktrees on
sluice host's subscription many times a minute. Each follow reads its
worktree's line again at each file event of the repository's refs, each
new overview document and the backstop, and each read walks the
worktree's history against every branch of the overview to count its
commits ahead. On 2026-12-12 a profile of sluice host in a burst of 304%
of a core found those walks, with thousands of file opens and the
inflation of loose objects. The invariant
`a-read-of-sluices-overview-walks-no-history@c1635c88b06c` has sluice
host keep each worktree's count of commits ahead of and behind its base
by the worktree's head and its base, and walk the history again only when
one of them moves, so a read changes nothing and costs nothing
(`a-read-of-sluice-changes-nothing@0da3064ddbf7`). The reads stay
triggered as
`residents-learn-of-change-from-events-and-poll-once-a-minute-as-a-backstop@3d0e00e2473a`
has them; each read is what gets cheap.

## What Changes

- **A follow keeps its counts.** Each followed worktree keeps, for each
  branch the overview lists at a revision, its count ahead and its count
  behind, by the worktree's head and that revision. A read of the line
  walks the history for a branch only where the head or that branch's
  revision differs from the kept pair; otherwise it gives the kept
  counts. A follow that starts, as after a restart, counts once.
- **A read opens no object.** The line's read takes the worktree's head
  from its refs alone, with no object looked up, so a read where nothing
  moved opens no object at all.
- **The line gives `behind`.** The worktree line gains `behind`: for each
  branch the overview lists at a revision, how many commits of that
  revision are not on the head. `ahead` is unchanged. The field is added;
  a client that ignores it reads the line as before.

## Capabilities

### New Capabilities

None.

### Modified Capabilities

- `resident-subscriptions`: the worktree line gives `behind` beside
  `ahead`, and a followed worktree's counts are walked only when its head
  or a branch's revision moves.

## Out of scope

- How often a line is read: the file events, the new documents and the
  backstop stay as they are. Fewer reads is no later change's; the reads
  are cheap once the counts are kept.
- The herdr and board plugins' use of `behind`: neither shows it yet,
  and a later change that shows how far a worktree is behind its base
  reads it from the line.
- Sharing kept counts between follows of different folders: each
  folder's follow keeps its own.

## Impact

- `crates/sluice/src/host_process/worktrees.rs`: the follow's kept
  counts, `line` taking and keeping them, and the count behind.
- `crates/sluice/src/host_process/protocol.rs`: `WorktreeLine::behind`.
- `crates/sluice/src/profiles/git_read.rs`: `seen` reads the head from
  the refs, unpeeled.
- `site/src/content/docs/reference/commands.md`: `behind` in the
  worktree line's fields, and the counts kept between moves.
