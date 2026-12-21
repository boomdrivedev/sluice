# Design

## Context

See proposal.md for why. The claim each view shows is
`a-hosts-room-is-the-gates-allocation-less-the-costs-it-holds@ac139e14d944`;
boomdrive-design's ruling on batch 263, under it, sets three things the
views do: the telemetry reports a host's allocation once for each host,
never on each branch's row; the board shows room for each host and never
sums room across hosts, since a run fits on one host or waits; and where
no check of a host declares memory, the views say memory is not declared,
never that it is free. The spec holds the ruling's words; no claim is
proposed for them.

Where the code stands:

- `measure_room` (`crates/sluice/src/host_process/mod.rs`) sends, for
  each repository and branch, `sluice.host.running`,
  `sluice.host.cores.held` and `sluice.host.memory.held`, then
  `sluice.host.cores.allocation` and `sluice.host.memory.allocation`
  beside them on the same row.
- The board's `hostsLine` (`plugins/sluice-board/hooks/board.ts`) sums the
  `holds` and `allocation` of every live host into the pane's last line,
  `2 hosts, 12 of 28 cores and 20G of 112G held`.
- `held_of` (`crates/sluice/src/words.rs`), the board's `heldOf` and
  herdr's `held_of` (`plugins/herdr/lib/words.jq`) word a room `C of A
  cores and M of N held` whatever the memory held, so twelve one-core
  checks read `12 of 12 cores and 0B of 48G held`. `room_line` and
  `sluice overview`'s line for each host call `held_of`; the board's
  `hostLine` and herdr's `host_line` call theirs.
- A run holds memory only where a check of it declares memory:
  `sluice_core::costs::declared` gives a run the largest memory its
  checks declare, and `resolve` gives it that memory, cut to the
  allocation, which is never none (`[runs] memory` refuses a setting that
  gives sluice no memory).

## Goals / Non-Goals

**Goals:**

- Telemetry a reader sums over branches without counting a host's
  allocation more than once.
- A board that shows each host's room alone.
- No view that tells a reader memory is free where the gate counts none.

**Non-Goals:**

- Any change to how the room decides, or to the overview document.
- Counting the memory of checks that declare none.

## Decisions

### 1. The allocation is sent once for the host, at each sending

`measure_room` sends `sluice.host.cores.allocation` and
`sluice.host.memory.allocation` once each time it measures the room,
while metrics go, with no attribute of its own: the resource's
`host.name` names the host. A branch's row gives its runs and the cores
and memory they hold, and no allocation. The allocation is sent whether
or not any run holds room, so a reader has the allocation of an idle
host too. `A metric carries only its repository, branch and outcome`
says so: the allocation is the host's, and carries none of them, which
`metrics-grow-with-branches-not-submissions@e5066c0d5111` allows.

Alternatives:

- Send the allocation only with a row. Not taken: an idle host's
  allocation goes unreported, and a host with one row a reader reads as
  a branch's allocation.
- Name the host in a metric attribute, `sluice.host`. Not taken: the
  resource's `host.name` names it on every signal already, and a metric
  attribute beyond the repository, the branch and the outcome is what
  `metrics-grow-with-branches-not-submissions` refuses.

### 2. The board gives each host serving the remote a line of its own

`hostsLine` becomes `hostLines`: a line for each host in the order the
overview's `hosts[]` gives them, `host <name> · C of A cores and M of N
held` in the words `held_of` gives, `host <name> · lapsed` for a host
whose sign of life has lapsed, and `host <name>` alone for an older
sluice's whose sign of life gives no allocation. The pane draws them
under its last line, which keeps `N worktrees held · P previews` alone.
Nothing sums any host's room with another's.

Alternatives:

- One line naming each host, `box 8 of 12 cores …, gone lapsed`. Not
  taken: it wraps past two hosts, and each host's room reads apart as
  `sluice overview` gives it.
- The words of `sluice overview`'s host line, with the signer, the
  systems and the runs held. Not taken: the pane shows the room, and a
  reader who wants the rest has `sluice overview`.

### 3. Memory held is "not declared" where no check the host holds declares it

`held_of`, `heldOf` and herdr's `held_of` word a room whose memory held
is none as `C of A cores held, memory not declared`, and any other as
`C of A cores and M of N held`. Every view that words a room calls one of
the three, so the host line of `sluice status` and `sluice overview`,
`sluice overview`'s line for each host serving a remote, the board's
pane and its host lines, and herdr's popup each say it. Since a run holds
memory only where a check of it declares memory, none held is exactly
when no check the host holds declares memory.

Alternative: read whether any check of a repository's policy declares
memory, and say "not declared" only where none does. Not taken: the host
process holds the runs of every repository on the host and reads no
policy, while the overview reads its own repository's alone, so a host's
line would depend on which repository asked. A host that holds only
checks that declare no memory counts none of what they use, whatever its
policies declare for other checks, so "not declared" is true of it.

## Risks / Trade-offs

- [A dashboard that read the allocation by repository or branch goes
  empty] → the telemetry reference says the allocation is the host's,
  read by `host.name`, and the change is marked breaking.
- [A host that holds a check declaring memory and one declaring none
  shows the declared memory alone] → as the room counts it; out of
  scope, as the proposal says.
- [A script that matches `0B of` or `N hosts,`] → the text is for
  people; the overview document's `room` and `hosts[]` are unchanged.

## Migration Plan

The metrics and the words change at once on every view, since the
plugins come from sluice's own flake at sluice's version
(`plugins-come-from-the-tools-flake@78305fd0bae0`). A collector receives
the allocation with no attributes with no change of its own. Rolling
back to an older sluice gives the old rows and words again.
