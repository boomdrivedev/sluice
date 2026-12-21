# Tasks

## 1. The specs

- [x] 1.1 The change's deltas hold the ruling: the telemetry's allocation once for the host, the board's room for each host, and memory not declared on every view; verify with `moon run root:changes`, which passes

## 2. Telemetry

- [x] 2.1 `measure_room` sends `sluice.host.cores.allocation` and `sluice.host.memory.allocation` once each time it measures the room, with no repository and no branch, whether or not a run holds room, and neither on a branch's row (design 1); verify with `cargo test -p sluice --lib host_process::tests::the_host_s_allocation_is_sent_once_for_the_host`, a new test of telemetry's scenario "The allocation once for the host", and `cargo test -p sluice --lib host_process::tests::an_idle_host_s_allocation_is_sent`, a new test of "An idle host's allocation"
- [x] 2.2 Each branch's row gives its runs and the cores and memory they hold alone; verify with `cargo test -p sluice --lib host_process::tests::the_host_s_room_is_measured_by_branch`, the existing test taken to telemetry's scenario "The room is sent by branch" as it now reads
- [x] 2.3 The units' test sends the allocation as the host process does, with no attribute; verify with `cargo test -p sluice --lib telemetry::tests::times_are_sent_in_seconds_and_memory_in_bytes`
- [x] 2.4 `site/src/content/docs/reference/telemetry.md` and `docs/telemetry.md` say the allocation is the host's, sent once with no repository and no branch, read by `host.name`; verify with `vale site/src/content/docs/reference/telemetry.md`, clear of every warning, and `diff <(rg '^  \| .sluice\.(host|run)\.' docs/telemetry.md) <(rg '^  \| .sluice\.(host|run)\.' site/src/content/docs/reference/telemetry.md)`, which prints nothing

## 3. Memory not declared on the command line

- [x] 3.1 `held_of` in `crates/sluice/src/words.rs` words a room whose memory held is none `C of A cores held, memory not declared` (design 3); verify with `cargo test -p sluice --lib words::tests::memory_held_by_no_check_is_not_declared`
- [x] 3.2 The host line of `sluice status` says memory is not declared where the runs hold none; verify with `sluice exec bolt/sluice-runs-a-pool-by-its-own-action -- cargo test -p sluice --test cli a_room_that_holds_no_memory_says_it_is_not_declared`, a new test of exec-checks' "Checks that declare no memory", and `sluice exec bolt/sluice-runs-a-pool-by-its-own-action -- cargo test -p sluice --test cli the_host_line_leads_with_the_room`, its "More runs than max" taken to the new words
- [x] 3.3 `sluice overview`'s line for each host serving a remote says memory is not declared where its runs hold none; verify with `sluice exec bolt/sluice-runs-a-pool-by-its-own-action -- cargo test -p sluice --test cli overview_says_a_hosts_memory_is_not_declared`, a new test of standing-executor's "A host whose runs declare no memory"
- [x] 3.4 `site/src/content/docs/reference/commands.md` says the host line reads `memory not declared` where no check it holds declares memory; verify with `vale site/src/content/docs/reference/commands.md`, clear of every warning

## 4. The board

- [x] 4.1 `heldOf` words a room whose memory held is none as `held_of` does, so `hostLine` says it (design 3); verify with `sluice exec bolt/sluice-runs-a-pool-by-its-own-action -- moon run plugin-board:test`, with `tests/board.test.ts` holding plugin-board's scenario "Memory not declared"
- [x] 4.2 `hostLines` gives each host serving the remote a line of its own, `host <name> · …`, `host <name> · lapsed` or `host <name>`, the pane draws each under its last line, and nothing sums a host's room with another's (design 2); verify with `sluice exec bolt/sluice-runs-a-pool-by-its-own-action -- moon run plugin-board:test`, with `tests/board.test.ts` holding plugin-board's scenarios "Two hosts and one lapsed", "Two live hosts, never summed", "A host whose runs declare no memory" and "Every host lapsed"
- [x] 4.3 `site/src/content/docs/guides/claude-code.md` and `plugins/sluice-board/README.md` give a line for each host and the words for memory not declared; verify with `vale site/src/content/docs/guides/claude-code.md`, clear of every warning, and `rg -n "[0-9] hosts," plugins/sluice-board/README.md site/src/content/docs/guides/claude-code.md`, which finds nothing

## 5. herdr

- [x] 5.1 herdr's `held_of` words a room whose memory held is none as `held_of` does, so the popup's host line says it (design 3); verify with `sluice exec bolt/sluice-runs-a-pool-by-its-own-action -- moon run plugin-herdr:test-sh`, with `tests/run.sh` holding herdr-status' scenario "Memory not declared"
- [x] 5.2 `site/src/content/docs/guides/herdr.md` and `plugins/herdr/README.md` give the host line's words for memory not declared; verify with `vale site/src/content/docs/guides/herdr.md`, clear of every warning
