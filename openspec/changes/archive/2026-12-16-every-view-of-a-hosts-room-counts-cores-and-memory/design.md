# Design

## Context

See proposal.md for why. The claim this change carries to every view is
`a-hosts-room-is-the-gates-allocation-less-the-costs-it-holds@ac139e14d944`;
the change that built it on the command line,
`a-hosts-room-is-counted-in-cores-and-memory-against-declared-costs`,
left the board's host line and the telemetry counting runs. The views
share one design under
`each-act-has-one-design-on-every-page@286ddbd5e8f7`.

Where the code stands:

- `Room::held_by_checks` (`crates/sluice-core/src/overview.rs`) is the
  command line's test: a session run holds room, the cores left are
  fewer than the even share, and the branch has a submission queued with
  room in its window. `held_back` and `held_clause`
  (`crates/sluice/src/overview.rs`) word it `· 1 slot to an agent's
  checks` for `sluice overview`, `sluice status <branch>` (`lib.rs`) and
  the home view (`home.rs`). The document `sluice overview --json` prints
  (`document_held`) carries `room` and each branch's view, and no answer
  of that test.
- The board's `heldBack` (`plugins/sluice-board/hooks/board.ts`) and
  herdr's `held_back` (`plugins/herdr/lib/words.jq`) test the room
  themselves, as runs against `room.bound`. Each words the clause as the
  command line did.
- `room_line` (`crates/sluice/src/overview.rs`) gives the host line,
  `host: R of B runs · Q queue · S agents · waiting: … · an agent's next
  · C of A cores and M of N held`, `held_of` and `size`
  (`crates/sluice/src/words.rs`) the cores and memory. The board's
  `hostLine` and herdr's `host_line` give `host: R of B runs · Q queue · S
  agents` alone. herdr's `keep.jq` keeps a document's `room` only where
  `room.bound` is a number.
- The board's last line sums each host's `room`, `bound - held` from its
  sign of life, as `room for N` (`hostsLine`). Each host's `allocation`
  and `holds` are in the document already.
- `send_room` and `measure_room` (`crates/sluice/src/host_process/mod.rs`)
  send `sluice.host.running`, each branch's runs from
  `Room::running_by_branch` (`host_process/room.rs`, through
  `HostCount::by_branch` in `crates/sluice/src/host_count.rs` where the
  room keeps a registry), and `sluice.host.bound`, `[runs] max`, on each
  branch's row. Each registry entry records the cost it was held at; an
  entry that records none counts as the even share. `meter_provider`
  (`crates/sluice/src/telemetry.rs`) declares `s` on the metrics
  `sluice_core::SECONDS` names, and no other unit.

## Goals / Non-Goals

**Goals:**

- One test of when checks hold a queue back, made by sluice, which every
  view reads and none repeats.
- One host line, in one set of words, on the command line, the board's
  pane and herdr's popup, led by the cores and memory held of the
  allocation.
- Telemetry a reader can set against the allocation, branch by branch.

**Non-Goals:**

- Any change to how the room decides: `Room::held_by_checks`, the room's
  order and the costs stand as they are.
- A view of the even share, the reserve or the costs of each run.

## Decisions

### 1. sluice answers whether checks hold a branch back; the views read it

`document_held` gives each branch view `held_by_checks`, the count of
agents' checks `Room::held_by_checks` answers for that branch, from the
same `Room` it writes as `room`, and leaves the key off a branch it
answers none for. The command line's clause comes from the same call. The
board's band and status line and herdr's tab-bar segment read the key
and test no room: the board's `heldBack` and herdr's `held_back` go.

Alternative: each view tests `room.cores` and the even share itself, in
TypeScript and in jq. Not taken: three copies of one test drift, as the
board and the band kept counting runs once the command line counted
cores, and each view would need the even share, the reserve and the
window rule in its own code.

### 2. The clause says what holds the queue back, not a slot

Every view words it `· held back by 1 agent's checks`, or `· held back
by N agents' checks`. A slot is one run of a bound in runs, and a host
now holds back for want of cores, whatever the count of runs.

Alternative: keep `· 1 slot to an agent's checks`. Not taken: it tells a
reader a run's slot is what the check took.

### 3. One host line, led by the room

`room_line` gives `host: C of A cores and M of N held`, then `Q queue`,
`S agent(s)`, `waiting: …` and `an agent's next`, each left out while
zero, and drops `R of B runs`. The board's `hostLine` and herdr's
`host_line` give the same words from the document's `room`: its `cores`
and `memory`, its counts, its `waiting` and its `turn`. Each formats
memory as `size` does, G, M or K to one decimal place and a whole number
without it. The line shows while any run holds room or waits, as
`room_line` does; the board and herdr show it on a wait too. herdr's
`keep.jq` keeps a `room` whose `cores` and `memory` are objects, in place
of testing `bound`.

Alternatives:

- The views take the command line's line as it stood, `R of B runs` and
  the cores at its end. Not taken: costs let more runs go than `max`, so
  it reads `12 of 3 runs`, and it puts a bound in runs before the room
  that decides.
- The document carries the line's words, and the views print them. Not
  taken: the views word every other line from the document's numbers,
  each against the same scenarios, and a line of words in the document
  is a second form of what it already gives.

### 4. The board's last line sums the live hosts' cores and memory

`hostsLine` gives `N hosts, C of A cores and M of T held`, then `, L
lapsed`: the sums of `holds` and `allocation` of the hosts that have not
lapsed and give them, as `sluice overview` gives each host's line. A
lapsed host adds nothing, as `sluice overview` shows none of its room.
With no such host the line gives the counts alone. It reads no host's
`room`.

Alternatives: a line per host, as `sluice overview` gives; not taken,
the pane's last line is one line, and `sluice overview` gives each host
to a reader who asks. The room left, `room for 16 cores and 84G`; not
taken, every view says what is held of the allocation, and one set of
words reads the same everywhere.

### 5. Telemetry gives the cores and memory each branch holds, and the allocation

`Room::running_by_branch` gives each row its runs and the cores and
memory they hold; `HostCount::by_branch` sums its live entries' costs,
an entry with none at the even share, as the room counts it. The host
process sends, for each row:

| Metric | Unit | What |
|---|---|---|
| `sluice.host.running` | none | the branch's runs, as today |
| `sluice.host.cores.held` | none | the cores they hold |
| `sluice.host.memory.held` | `By` | the memory they hold |
| `sluice.host.cores.allocation` | none | the gate's allocation's cores, the same on each row |
| `sluice.host.memory.allocation` | `By` | the gate's allocation's memory, the same on each row |

A row whose runs ended reads 0 held once, beside the allocation, as
`running` reads 0 once. `sluice.host.bound` goes. `sluice_core` gains
`BYTES`, the metrics given in bytes, beside `SECONDS`, and
`meter_provider` declares `By`, OpenTelemetry's own name for bytes, on
them by a view, as it declares `s`. Counts declare no unit (rule
core.66), so cores declare none.

Alternatives:

- Keep `sluice.host.bound` beside the new metrics. Not taken: it is
  `[runs] max`, and `running` read against it gives a room that decides
  nothing.
- Send the room left on each row. Not taken: what is left is the host's,
  not a branch's; a reader sums each branch's held against the
  allocation, as it summed `running` against `bound`.
- Drop `sluice.host.running`. Not taken: the count of a branch's runs is
  still true and read, and it is no bound.

### 6. Every page that names the bound in runs says the allocation

The herdr guide and the walkthrough, and every other
page that speaks of a check taking one of the host's runs or the host's
bound: the Claude Code guide's board, the telemetry reference and its
brief in `docs/telemetry.md`, the commands reference's counts line, host
line and `sluice daemon`, the executors guide's pools, the roadmap, the
README's `sluice exec`, and the board's and herdr's READMEs. Each says a
check holds its cost of the host's allocation of cores and memory, and
gives the views' new words.

### 7. The change's own decision is proposed to Boom

Decision 1 is a rule beyond the claim it builds: a plugin shows what
sluice decides as the overview gives it, and decides none of it itself.
The last task proposes it to Boom as a general invariant of the plugins.
The words and metric names of decisions 2 to 5 are this change's, cheap
to change, and stay here.

## Risks / Trade-offs

- [A dashboard that reads `sluice.host.bound` goes empty] → the
  telemetry reference names the allocation's metrics in its place, and
  the change is marked breaking.
- [A script that matches `slot to` or `of N runs` in sluice's text] →
  the text is for people; `held_by_checks` and `room` in the JSON are for
  scripts, and stay or are added.
- [herdr reads another host's document from an older sluice, with no
  `held_by_checks` and no `cores`] → that host's branches say nothing of
  checks, and `keep.jq` drops its `room`, so its host line is left out
  rather than counted in runs.
- [Three renderers of the host line drift in words] → one set of
  scenario words in exec-checks, plugin-board and herdr-status, each
  view's tests holding it.

## Migration Plan

`held_by_checks` and the new metrics are added; `room` and `hosts[]`
keep every field they had. The text of the counts line and the host line
changes at once on every view, since the plugins come from sluice's own
flake at sluice's version (`plugins-come-from-the-tools-flake@78305fd0bae0`).
A collector receives the new metrics with no change of its own; a
dashboard of `sluice.host.bound` moves to the allocation's. Rolling back to
an older sluice gives the old words and metrics again.
