# Verify

The work on `change/every-view-of-a-hosts-room-counts-cores-and-memory`
at c2e107740, cut from `bolt/sluice-runs-a-pool-by-its-own-action` at
c239acb81, checked on 2026-12-16 against this change's proposal,
design, specs and tasks, with the bolt at 5f0ec4910.

**The work holds, and the change is archived.** The gate's checks
pass, every task is ticked and its condition holds, the change is valid
under `--strict`, and every requirement and scenario of its four delta
specs is met by the code and by the test it names.

## Checks

| Check | Result |
|---|---|
| `sluice exec bolt/sluice-runs-a-pool-by-its-own-action` on c2e107740, no command after it, the bolt at 5f0ec49 | passed: 7 of 7 tasks, `nix:typecheck`, `root:lint`, `root:format`, `root:fence`, `plugin-board:typecheck`, `core:count` and `cli:count` (31 tests run, 31 passed), 6 of them replayed; 1 result recorded under its key for c2e1077 |
| `openspec instructions apply --change every-view-of-a-hosts-room-counts-cores-and-memory --json` | `all_done`: 30 of 30 tasks complete |
| `openspec validate every-view-of-a-hosts-room-counts-cores-and-memory --strict` | valid |
| each test that the delta specs and tasks name, looked for in the file each one names | 12 of 12 found, `a_hold_is_no_request` in `crates/sluice/src/host_process/protocol.rs` among them |
| `rg -n "sluice\.host\.bound\|slot to an agent\|of [0-9]+ runs"` over the site's docs, `docs/telemetry.md`, `README.md` and the plugins' READMEs | nothing |
| `boom accept --waiting` (7.1) | 2 new versions wait under the cause `a-hosts-room-is-the-gates-allocation-less-the-costs-it-holds@ac139e14d944` |

The gate's tasks do not run the tests that the tasks name in
`--test cli`, `--lib`, `plugin-board:test` and `plugin-herdr:test-sh`,
and this stage ran no suite beyond the gate. The table below reads each
of those tests against its scenario; the apply stage's tasks ran them.

## Requirements and scenarios

| Spec | Requirement | Scenario | Where it is met |
|---|---|---|---|
| exec-checks | The counts say when checks hold the queue back | Held back; Not held back; A build and a check leave less than the even share | `Room::held_by_checks` (`crates/sluice-core/src/overview.rs`), held by `checks_hold_a_queue_back_only_when_they_take_its_room`; `checks_clause` and `held_clause` (`crates/sluice/src/overview.rs`) word it `· held back by 1 agent's checks` or `N agents'`; `the_counts_say_when_agents_checks_hold_the_queue_back`, its clause `testing 1 at once (up to 4) · held back by 1 agent's checks` |
| | The overview's room gives the host's cores and memory | A release build and an agent's checks | `room_line`; `overview_room_gives_the_hosts_cores_and_memory`, its line beginning `host: 9 of 12 cores and 12G of 48G held` |
| | The overview names each branch that checks hold back | A branch held back; A branch with room | `document_held` sets `held_by_checks` through `held_by_checks` on the room it writes as `room`; `the_overview_names_each_branch_checks_hold_back` |
| | The host line leads with the room | A combination, an agent and a wait; More runs than max | `room_line`, with no `R of B runs`; `the_host_line_leads_with_the_room`, which asserts `host: 12 of 12 cores and 0B of 48G held · 12 agents` and no `of 3 runs` |
| herdr-status | The tab-bar segment | Queue; Held back by checks; Held back with runs to spare; Every run of max held and no branch held back; Empty; Another repository's document is unreadable | `keep.jq` keeps `held_by_checks` where it is a number; `branch_line` in `words.jq` reads it and tests no room of its own; `tests/run.sh`'s segment cases, a `held_by_checks` that is no number among them |
| | The popup lists agents' checks | A check under way; A wait for room | `keep.jq` keeps a `room` whose `cores` and `memory` are objects; `host_line` in `words.jq`; `tests/docs/checks.frame` (`host: 9 of 12 cores and 12G of 48G held · 3 queue · 1 agent`) and `tests/run.sh` |
| plugin-board | The band says when checks hold the queue back | Held back; Held back with runs to spare; Room to spare | `branchLine` and `statusLine` in `hooks/board.ts` read `held_by_checks`; `tests/board.test.ts` |
| | The pane shows the host's room | The host line; A wait and an agent's turn | `hostLine` and `heldOf` in `hooks/board.ts`; `tests/board.test.ts` and `tests/register.test.tsx` |
| | The pane counts the hosts' room in cores and memory | Two hosts and one lapsed; Every host lapsed | `hostsLine` sums the live hosts' `holds` and `allocation` and reads no `room`; `tests/board.test.ts` (`2 hosts, 8 of 12 cores and 12G of 48G held, 1 lapsed`; `2 hosts, 2 lapsed`) |
| telemetry | A run's cores and memory are held for its branch | Runs are counted by branch | `HostCount::by_branch` and `Room::running_by_branch` count each branch's runs and the cores and memory they hold, an entry or an ask naming no branch in no row; `the_host_s_running_checks_are_counted_by_branch` asks once with no branch and twice for `main` and once for `bolt/x` at four cores and 2 GiB, on the registry and on the room's own count, and asserts four runs in all and the two rows |
| | The host's room is measured | A run's wait is timed by branch; The room is sent by branch | `measure_room` (`crates/sluice/src/host_process/mod.rs`) sends `running`, `cores.held` and `memory.held`, 0 once after the last run; `a_run_s_wait_for_room_is_measured_by_branch`, `the_host_s_room_is_measured_by_branch` |
| | Times are sent in seconds and memory in bytes | Each is declared as it measures | `sluice_core::BYTES`; `meter_provider`'s view declares `By`; `times_are_sent_in_seconds_and_memory_in_bytes` |
| | The host's allocation is sent beside its room | The allocation on each branch's row | `measure_room` sends `cores.allocation` and `memory.allocation` on each row and no `sluice.host.bound`; `the_host_s_allocation_is_sent_on_each_branch_s_row` |
| | A run's room is held for its branch (removed) | — | The host process takes no hold ask, and `a_hold_is_no_request` holds that an older sluice's `hold` parses as no `Request`, as the removal's reason says |

The Rust, jq and TypeScript forms of the host line agree: each rounds
memory to a tenth of G, M or K, prints a whole number with no decimal,
gives `0B` below a kibibyte, leaves out a part that is zero, and gives
`an agent's next` only while runs wait.

## Tasks

30 of 30 are ticked, and each one's condition holds. Groups 1 to 5 are
met as the table above gives them; 3.1 is held by
`plugin-board:typecheck` in the gate. 5.7 is the telemetry delta as
validated. The docs tasks (1.3, 2.5, 3.5 to 3.6, 4.3 to 4.4, 5.5 to 5.6,
6.1 to 6.4) name no bound in runs, by the search above. 7.1 is the
waiting version above.

## Observations

These bind no requirement of this change and hold nothing back:

- The doc comment of `host_count::Entry::branch` says an entry naming no
  branch "counts toward the bound under none". The room it counts toward
  is the allocation, as `by_branch`'s own comment and the telemetry
  requirement say.
