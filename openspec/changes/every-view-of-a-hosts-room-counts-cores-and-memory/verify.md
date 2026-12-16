# Verify

The work on `change/every-view-of-a-hosts-room-counts-cores-and-memory`
at 78f812103, cut from `bolt/sluice-runs-a-pool-by-its-own-action` at
c239acb81, checked on 2026-12-16 against this change's proposal,
design, specs and tasks, with the bolt at 5f0ec4910.

**The work falls short in one scenario, and the change is not
archived.** The gate's checks pass, every task is ticked and its
condition holds, and every requirement and scenario that this change
writes or rewords is met by the code and by the test it names. One
scenario fails. The telemetry delta carries "A hold names its branch"
under the requirement "A run's room is held for its branch", which the
delta modifies. That scenario names a test that does not exist, and it
says what the code no longer does. See "What falls short" below.

## Checks

| Check | Result |
|---|---|
| `sluice exec bolt/sluice-runs-a-pool-by-its-own-action` on 78f812103, no command after it, the bolt at 5f0ec49 | passed: 7 of 7 tasks, `nix:typecheck`, `root:lint`, `root:format`, `root:fence`, `plugin-board:typecheck`, `core:count` and `cli:count` (31 tests run, 31 passed); 7 results recorded under their keys for 78f8121 |
| `openspec instructions apply --change every-view-of-a-hosts-room-counts-cores-and-memory --json` | `all_done`: 29 of 29 tasks complete |
| `openspec validate every-view-of-a-hosts-room-counts-cores-and-memory --strict` | valid |
| `vale` on the seven site pages the tasks name (3.3, 2.5, 3.5, 4.3, 5.5, 6.1 to 6.3) | 0 errors, 0 warnings, 69 suggestions |
| `rg -n "slot to\|of [0-9]+ runs\|host's runs" plugins/sluice-board/README.md` (3.6) | nothing |
| `rg -n "slot to\|of [0-9]+ runs\|host's runs\|one of the runs" plugins/herdr/README.md` (4.4) | nothing |
| the `diff` of the `sluice.(host\|run).` rows of `docs/telemetry.md` and the site's telemetry page (5.6) | nothing |
| `rg -n "host's bound" README.md` (6.4) | nothing |
| `boom accept --waiting` (7.1) | 2 new versions wait under the cause `a-hosts-room-is-the-gates-allocation-less-the-costs-it-holds@ac139e14d944`, `a-plugin-shows-what-sluice-decides-and-decides-none-of-it@cbc32d1b1ed1` among them (78f812103) |
| each test that the delta specs name, looked for in the file each one names | 5 of 6 found; `a_hold_names_its_branch_and_an_older_one_none` is not in `crates/sluice/src/host_process/protocol.rs` |

The gate's tasks do not run the tests that the tasks name in
`--test cli`, `--lib`, `plugin-board:test` and `plugin-herdr:test-sh`,
and this stage ran no suite beyond the gate. The table below reads each
of those tests against its scenario. The apply stage's tasks ran them.

## Requirements and scenarios

| Spec | Requirement | Scenario | Where it is met |
|---|---|---|---|
| exec-checks | The counts say when checks hold the queue back | Held back; Not held back; A build and a check leave less than the even share | `Room::held_by_checks` (`crates/sluice-core/src/overview.rs`), unchanged, held by `checks_hold_a_queue_back_only_when_they_take_its_room`; `checks_clause` (`crates/sluice/src/overview.rs`) words it `· held back by 1 agent's checks` or `N agents'`; `the_counts_say_when_agents_checks_hold_the_queue_back` |
| | The overview's room gives the host's cores and memory | A release build and an agent's checks | `room_line` leads with `held_of`; `overview_room_gives_the_hosts_cores_and_memory`, its line beginning `host: 9 of 12 cores and 12G of 48G held` |
| | The overview names each branch that checks hold back | A branch held back; A branch with room | `document_held` sets `held_by_checks` from the room it writes as `room`, through `held_by_checks`; `the_overview_names_each_branch_checks_hold_back` |
| | The host line leads with the room | A combination, an agent and a wait; More runs than max | `room_line`, with no `R of B runs`; `the_host_line_leads_with_the_room` |
| herdr-status | The tab-bar segment | Queue; Held back by checks; Held back with runs to spare; Every run of max held and no branch held back; Empty; Another repository's document is unreadable | `keep.jq` keeps `held_by_checks` where it is a number; `branch_line` reads it, and `held_back` is gone; `tests/run.sh`'s segment cases |
| | The popup lists agents' checks | A check under way; A wait for room | `keep.jq` keeps a `room` whose `cores` and `memory` are objects; `host_line` and `size` in `words.jq`; `tests/docs/checks.frame` and `tests/run.sh`, with a room that has no `cores` shown with no host line |
| plugin-board | The band says when checks hold the queue back | Held back; Held back with runs to spare; Room to spare | `branchLine` and `statusLine` read `held_by_checks`, and `heldBack` is gone; `tests/board.test.ts` |
| | The pane shows the host's room | The host line; A wait and an agent's turn | `hostLine`, `heldOf` and `size` in `hooks/board.ts`; `tests/board.test.ts` and `tests/register.test.tsx` |
| | The pane counts the hosts' room in cores and memory | Two hosts and one lapsed; Every host lapsed | `hostsLine` sums the live hosts' `holds` and `allocation` and reads no `room`; `tests/board.test.ts` |
| telemetry | A run's room is held for its branch | Runs are counted by branch | `HostCount::by_branch` gives `BranchRuns`, an entry with no cost at the even share; `the_host_s_running_checks_are_counted_by_branch` |
| | | **A hold names its branch** | **not met: see below** |
| | The host's room is measured | A run's wait is timed by branch; The room is sent by branch | `measure_room` sends `running`, `cores.held` and `memory.held`, 0 once after the last run; `a_run_s_wait_for_room_is_measured_by_branch`, `the_host_s_room_is_measured_by_branch` |
| | Times are sent in seconds and memory in bytes | Each is declared as it measures | `sluice_core::BYTES`; `meter_provider`'s view declares `By`; `times_are_sent_in_seconds_and_memory_in_bytes` |
| | The host's allocation is sent beside its room | The allocation on each branch's row | `measure_room` sends `cores.allocation` and `memory.allocation` on each row and no `sluice.host.bound`; `the_host_s_allocation_is_sent_on_each_branch_s_row` |

The Rust, jq and TypeScript forms of `size` and of the host line agree:
each rounds to a tenth of G, M or K, prints a whole number with no
decimal, and gives `0B` below a kibibyte. Each leaves out a part that is
zero, and each gives `an agent's next` only while runs wait.

## Tasks

29 of 29 are ticked, and each one's condition holds. Groups 1, 2, 4 and
5 are met as the table above gives them. In group 3, 3.1 is held by
`plugin-board:typecheck` in the gate. The docs tasks (1.3, 2.5, 3.5 to
3.6, 4.3 to 4.4, 5.5 to 5.6, 6.1 to 6.4) pass the checks above. 7.1 is
the waiting version above.

## What falls short

The telemetry delta modifies "A run's room is held for its branch",
and with it carries this scenario as the spec had it:

> **WHEN** a hold naming `main` is written and read, and one an older
> sluice wrote with no branch is read **THEN** the first reads `main`
> and the second none (`a_hold_names_its_branch_and_an_older_one_none`
> in `crates/sluice/src/host_process/protocol.rs`)

The work does not meet it:

- No test of that name exists. 0aac01faa
  (`feat(sluice): sluice host runs a session's checks, previews, equips
  and releases`), already on the bolt, removed it.
- The host process takes no `hold` ask. `a_hold_is_no_request` in the
  same file asserts that an older sluice's `hold`, the one with the
  branch, fails to parse as a `Request`. The second hold is therefore
  refused, not read with no branch.

What the requirement says beside the scenario still holds in the
registry. `host_count::Entry::branch` names the branch, and an older
entry gives `None`, which `by_branch` counts in no row. No test writes
and reads an entry with and without a branch.

The drift predates this change: the main spec has had the scenario since
the hold was removed. This change rewrites the requirement, and its
delta states the scenario again, so archiving it would re-assert a
scenario the code contradicts. The apply stage brings the delta's
scenario to the code: either the registry's entry, written and read with
a branch and read with none from an older sluice, under a test that
exists or one it adds; or the scenario taken out, with the requirement's
registry sentence kept.

Nothing else falls short. Once the scenario reads as the code does and
the test it names passes, the change archives as it stands.
