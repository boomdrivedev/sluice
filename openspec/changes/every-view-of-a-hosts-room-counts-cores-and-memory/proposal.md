# Proposal

## Why

A host's room is the gate's allocation of cores and memory less the
declared costs of the runs it holds
(`a-hosts-room-is-the-gates-allocation-less-the-costs-it-holds@ac139e14d944`),
and sluice's own room counts it so. Every other view still counts runs
against `[runs] max` as if it were the bound: the board and the herdr
band say checks hold a queue back when the runs reach `max`, while the
command line says it only when no run of the even share fits; their host
lines read `host: 4 of 6 runs`, where twelve one-core checks under a
`max` of 3 read `12 of 3 runs`; the telemetry reports `sluice.host.bound`
against the runs; and the site's guides tell a reader an agent's check
takes one of the runs the host's bound allows. A reader of any of them
is told a different room from the one that decides.

## What Changes

- `sluice overview --json` gives each branch whose queue agents' checks
  hold back `held_by_checks`, how many checks hold it, decided by the one
  test the command line's counts line uses. The board's band and status
  line and the herdr tab-bar segment read it, and test no room of their
  own, so each says a host holds back exactly when the command line does.
- **BREAKING** Every view words that clause `· held back by 1 agent's
  checks`, or `· held back by N agents' checks`, in place of `· 1 slot to
  an agent's checks`: the command line's counts line, the board's band
  and status line, and the herdr tab bar.
- **BREAKING** Every view gives one host line, led by the room:
  `host: 9 of 12 cores and 12G of 48G held · 1 queue · 1 agent`, then
  what waits for room and whose turn is next, as the command line gives
  it, shown while any run holds room or waits. `R of B runs` goes from
  `sluice status`, `sluice overview`, the home view, the board's pane and
  the herdr popup.
- The board's pane counts the hosts serving a remote in cores and
  memory: `2 hosts, 8 of 24 cores and 12G of 96G held, 1 lapsed`, the
  live hosts' holds of their allocations, in place of `room for 3`.
- **BREAKING** sluice's host process reports the room in cores and
  memory: `sluice.host.cores.held` and `sluice.host.memory.held` for each
  branch's runs, and `sluice.host.cores.allocation` and
  `sluice.host.memory.allocation`, the gate's allocation, in place of
  `sluice.host.bound`. Memory is declared in bytes, the unit `By`.
  `sluice.host.running` goes on counting the branch's runs, and
  `sluice.run.waited_for_room` is the wait for room in the allocation.
- The site and the plugins' pages say a check holds its cost of the
  host's allocation: the herdr guide, the walkthrough, the Claude Code
  guide, the telemetry reference and brief, the commands reference, the
  executors guide, the roadmap, the README and the board's and herdr's
  READMEs.

Out of scope:

- The overview document's counts of runs stay for the readers that read
  them: `room` keeps `bound`, `queue`, `sessions` and `reserve`, and
  `hosts[]` keeps `held` and `room`. No view of sluice reads `bound` or
  a host's `room` after this change. No later change is planned to drop
  them.
- `sluice overview`'s line for a host whose sign of life gives no
  allocation, an older sluice's, keeps its `room for N`; it waits on no
  change, and goes once no host runs a sluice older than the allocation.
- Holding a run to its declared memory: the executor's `memory` limit
  stays as it is, until a later change holds a run to its cost.

## Capabilities

### New Capabilities

None.

### Modified Capabilities

- `exec-checks`: the counts line's clause is `held back by N agents'
  checks`, and the overview gives each branch held back `held_by_checks`;
  the host line leads with the cores and memory held of the allocation
  and gives no `R of B runs`.
- `plugin-board`: the band and the status line read `held_by_checks`;
  the pane's host line is the command line's; the pane counts the hosts'
  room in cores and memory.
- `herdr-status`: the tab-bar segment reads `held_by_checks`; the
  popup's host line is the command line's.
- `telemetry`: a run's room is held for its branch in cores and memory;
  the room is measured as cores and memory held of the allocation; memory
  is declared in bytes.

## Impact

- The overview and the command line: `crates/sluice/src/overview.rs`
  (`document_held`, `held_clause`, `room_line`), `crates/sluice/src/home.rs`,
  `crates/sluice/src/lib.rs` (`sluice status <branch>`), and
  `Room::held_by_checks` in `crates/sluice-core/src/overview.rs`, which
  stays the one test.
- The board: `plugins/sluice-board/hooks/board.ts`, `register.tsx`,
  `types/index.d.ts` and its tests.
- herdr: `plugins/herdr/lib/words.jq`, `lib/keep.jq`, the test documents
  under `tests/docs/` and `tests/run.sh`.
- Telemetry: `crates/sluice/src/host_process/mod.rs` (`send_room`,
  `measure_room`), `host_process/room.rs` and `crates/sluice/src/host_count.rs`
  (the cores and memory each branch's runs hold),
  `crates/sluice/src/telemetry.rs` (the unit `By`), and
  `crates/sluice-core/src/lib.rs` (the metrics given in bytes).
- Pages: `site/src/content/docs/guides/herdr.md`, `walkthrough.md`,
  `claude-code.md`, `executors-and-systems.md`,
  `site/src/content/docs/reference/telemetry.md`, `commands.md`,
  `site/src/content/docs/roadmap.md`, `docs/telemetry.md`, `README.md`,
  `plugins/sluice-board/README.md` and `plugins/herdr/README.md`.
- Readers outside sluice: a dashboard that reads `sluice.host.bound`
  reads the allocation's metrics instead; a script that matches the text
  `slot to` or `of N runs` matches the new words.
