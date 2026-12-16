# Proposal

## Why

A host's room is the gate's allocation of cores and memory less the
declared costs of the runs it holds
(`a-hosts-room-is-the-gates-allocation-less-the-costs-it-holds@ac139e14d944`).
boomdrive-design's ruling on batch 263, under that claim, finds three
views that misread it:

- The telemetry sends the allocation on each branch's row, so a reader
  that sums a metric over its rows counts one host's allocation once per
  branch.
- The board's pane sums the held and the allocation of every live host
  on one line, `2 hosts, 12 of 28 cores and 20G of 112G held`. A run fits
  on one host or waits, so room summed across hosts is room no run can
  take.
- Where no check a host holds declares memory, every view reads the
  memory held as `0B of 48G held`, which tells a reader the memory is
  free when the gate counts none of it.

The ruling: telemetry reports a host's allocation once for each host,
never on each branch's row; the board shows room for each host and never
sums room across hosts; where no check of a host declares memory, the
views say memory is not declared, never that it is free. A test holds
each.

## What Changes

- **BREAKING** sluice's host process sends `sluice.host.cores.allocation`
  and `sluice.host.memory.allocation` once at each sending, with no
  repository and no branch: the resource's `host.name` names the host.
  Each branch's row keeps `sluice.host.running`,
  `sluice.host.cores.held` and `sluice.host.memory.held`.
- **BREAKING** The board's pane gives each host serving the remote a line
  of its own, `host box · 8 of 12 cores and 12G of 48G held`, or `host
  gone · lapsed`, in place of the one line that summed them, and sums no
  room across hosts.
- **BREAKING** Where the runs a host holds hold no memory, every view
  words the room `9 of 12 cores held, memory not declared` in place of
  `9 of 12 cores and 0B of 48G held`: the host line of `sluice status`
  and `sluice overview`, `sluice overview`'s line for each host serving a
  remote, the board's pane and herdr's popup.
- The telemetry reference and brief, the Claude Code guide, the commands
  reference and the board's README give the new rows and words.

Out of scope:

- The overview document: `room` and `hosts[]` keep every key they give.
  The views word "not declared" from the memory held, which the document
  already gives.
- Telling a check that declares no memory apart from one that declares
  some on a host that holds both: the views give the memory the declaring
  checks hold, as the room counts it. No later change is planned.

## Capabilities

### New Capabilities

None.

### Modified Capabilities

- `telemetry`: the allocation is sent once for the host, with no
  repository and no branch; each branch's row gives its runs and what
  they hold alone.
- `plugin-board`: the pane gives each host serving the remote its own
  line and sums none; its host lines say memory is not declared where
  none is held.
- `exec-checks`: the host line says memory is not declared where none is
  held.
- `herdr-status`: the popup's host line says memory is not declared
  where none is held.
- `standing-executor`: `sluice overview`'s line for each host says memory
  is not declared where its runs hold none.

## Impact

- Telemetry: `measure_room` in `crates/sluice/src/host_process/mod.rs`
  and its tests; `times_are_sent_in_seconds_and_memory_in_bytes` in
  `crates/sluice/src/telemetry.rs`.
- The command line: `held_of` in `crates/sluice/src/words.rs`, which
  `room_line` and the hosts' lines in `crates/sluice/src/overview.rs`
  call; `crates/sluice/tests/cli.rs`.
- The board: `heldOf`, `hostLine` and `hostsLine` in
  `plugins/sluice-board/hooks/board.ts`, the pane in `register.tsx`, and
  their tests.
- herdr: `held_of` in `plugins/herdr/lib/words.jq` and `tests/run.sh`.
- Pages: `site/src/content/docs/reference/telemetry.md`,
  `docs/telemetry.md`, `site/src/content/docs/guides/claude-code.md`,
  `site/src/content/docs/reference/commands.md`,
  `site/src/content/docs/guides/executors-and-systems.md` and
  `plugins/sluice-board/README.md`.
- Readers outside sluice: a dashboard that read the allocation by
  repository or branch reads it by `host.name`; a script that matches `0B
  of` or the board's `N hosts,` matches the new words.
