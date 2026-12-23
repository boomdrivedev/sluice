# Design

## Context

`Room` in `crates/sluice/src/host_process/room.rs` is the one value that
decides whether a run starts. It keeps the waits of sessions and previews
in `session_waits`, a list in the order they came, and `ask` lets only the
first of them hold a part. A `SessionWait` has the repository and the
branch, and no worktree.

The ask already carries a place: `PartAsk.place` is set by `exec.rs` to
the folder that the agent asks from, made canonical, and by `preview.rs`
to the preview's name. `Running::hold` in `commands.rs` drops it.

`exec.rs` and `preview.rs` ask through a `Holding`, let it go once the
part is held, and only then start the run. A start refused with `AtBound`
asks with a new `Holding`, whose wait joins the end of the line.

## Goals / Non-Goals

**Goals:**

- The room alone keeps the line and its turns, under its one lock.
- The order needs no memory of a worktree that no longer waits.

**Non-Goals:**

- A line that outlives its host process. After a hand-over each waiting
  `sluice exec` asks again, so the new line is in the order of those asks,
  as today. The invariant allows it.
- A limit on how many runs one worktree may have in the line.

## Decisions

### D1. Each wait has a number, and the lowest is first

A `SessionWait` gains `worktree`, a string, and `number`. `wait` and
`wait_at` take the worktree and give the wait the room's next number. The
line is the waits by number. A turn gives each other wait of the worktree
a new number, in their order, so they stand behind every wait that was
there. `since` stays as it is: it times the wait for telemetry and orders
nothing.

Two waits are of one worktree where both `repository` and `worktree` are
the same. A preview's name holds only its revision, so two repositories
may have one name.

- Not taken: the worktree whose last run started longest ago goes first.
  The room would have to remember worktrees that no longer wait.
- Not taken: the worktree with the fewest runs going goes first, as the
  share between repositories does. With two runs at a time a worktree
  mostly has none going, so its oldest run would go first again.
- Not taken: one wait for each worktree, the second refused. An agent
  would ask again and again.

### D2. The turn is taken as the part is held

`ask` moves the worktree's other waits in the same call that holds the
part, not when the run's supervisor starts. Between the two, a second free
part could otherwise go to the same worktree.

The wait leaves the line, the others move and the turn between the kinds
changes only once the part is held for certain, which is after
`HostCount::admit` took it. Today the wait is let go before that. Where
another room over the same registry took the room meanwhile, the run then
loses its place.

### D3. A refused start gives the place back

`Held` keeps the `SessionWait` whose part it is, with its number, until
the run starts or its asker lets go. `give_back` puts that wait back in
the line at its number. The number is lower than that of each run behind
it, so it stands before them all. The other runs of its worktree stay
where the turn put them, and move again when it holds its next part, so a
worktree that came meanwhile still goes before them. `started` drops the
kept wait, and `let_go` drops it from the line and from `Held` alike.

`exec.rs` and `preview.rs` keep one `Holding` until the run has started,
and ask it again after `AtBound`. So `Waiting` in `commands.rs` keeps its
waiter when a part is held. It still tells the room's change then, since
another wait is now first. Its next ask puts its stage back to
`At::Waiting`, as a new `Holding` does today. The wait is let go when the
`Holding` drops: after the start, on Ctrl-C, on an error and on a
hand-over.

`session_wait` then only renews a wait that stands. An ask with a wait
that was let go is refused and joins nothing.

The check seam's own `hold` for a session (`Shared::hold`, and its copy in
the tests' host) waits and lets go under one lock. It gives an empty
worktree, and nothing ever sees its wait.

### D4. The worktree is the top of the working copy

`exec.rs` gives as `PartAsk.place` what `Host::working_copy` gives for the
folder: the canonical top of the git worktree that holds it. Where it
gives none, the folder itself stands. The rest of `exec.rs` keeps the
folder: the run's place, its record and its last result are kept by it,
and this change moves none of them. `Running::hold` hands the place to the
room.

### D5. The status reads the line from the room

`RoomView` gains `in_line`, a list of `{repository, worktree, branch}`
read under the same lock as the counts, empty from a host process that
gives none. `held_by_the_process` puts it in `room`, so `sluice status
--json` and `sluice overview --json` both give it, and
`room_and_process` gives an empty list where no host process answers.
`worktree` is a preview's name for a preview. `branch` is left out where
an ask named none, which neither command does.

A new function beside `room_line` renders the lines, and `sluice status`
with no target prints them after the host's line. A preview's line names
its repository, since its name alone does not. Combinations are not in the
list: the share between repositories orders them, and `turn` says whose
the next run is.

- Not taken: the key `line`. The repository's words keep it from the
  documents a user reads, and `in_line` says what the entries are.

### D6. The share between repositories stays as it is

`a-freed-part-goes-to-the-repository-with-the-fewest-runs-under-test`
says that the order a repository keeps is that of its candidates, so the
turns may change the order of one repository's agents. `run-bound`'s
requirement on that share speaks of combinations' runs alone and needs no
edit. The fix of `main` named in the proposal rewrites it, and a delta
here would put the older text back at the archive. A requirement of its
own holds the point.

## Risks / Trade-offs

- The fix of `main` rewrites parts of `room.rs` that this change edits. →
  This change leaves `queue_waits`, `line`, `ahead_of` and the lapse
  alone. What is left is a merge of text when the bolt takes `main`.
- A run whose start fails for another cause than the bound has used its
  worktree's turn. → Its command ends with the error, and the next run of
  the worktree waits one turn.
- `sluice status` shows the paths of other repositories' worktrees on the
  host. → `room.repositories` names those repositories by path already.
- Finding the worktree's top opens the repository once more. → It is read
  once for each run, before the run waits.
