# Tasks

Work in the place on `fix/main--a-hand-over-passes-each-running-exec-on`,
cut from `main`, the base every `sluice exec` below names. Each commit
cites `sluices-runs-end-with-its-host-process@8c04415934c9`.

## 1. The test proves it on main

- [x] 1.1 `a_hand_over_passes_a_running_exec_on` in `crates/sluice/tests/end_to_end/resident.rs` runs `sluice exec main -- sh <script>` from a session, has another sluice hand the host over while the script waits, and asks that the script goes on, the room counts its run, and the client prints what the script wrote before and after and exits 7, with nothing said of the host process ending. On main it fails with "ended before the command did". True when `sluice exec main -- cargo nextest run -p sluice --features tools --test end_to_end -E 'test(a_hand_over_passes_a_running_exec_on)'` passes.

## 2. An exec stops where it had got

- [x] 2.1 `Pause::handing_over` in `crates/sluice/src/lib.rs`; `Exec` in `crates/sluice/src/exec.rs` checks it at each pause, waiting for room and following its run, and ends with `HandedOver` and `Carried`, where it had got: the plan's revision, the session, the work, the first run where its replays run again, and the place, run, output sent and tasks kept of the run it follows. `Exec::run` follows a `Carried` on from there, the plan read at its revision with `session_plan_at`. True when `cargo nextest run -p sluice --lib --test exec` passes.

## 3. The host process passes it on

- [x] 3.1 `Execs` in `crates/sluice/src/host_process/commands.rs` counts the execs that run; a hand-over waits for each to stop where it had got or end, and keeps each that stopped with its client's connection, whole and not shut down. True when `cargo test -p sluice --lib host_process::commands::tests::a_hand_over_waits_for_each_exec_and_keeps_where_it_had_got host_process::commands::tests::a_command_handed_over_has_what_it_wrote_sent_and_no_output` passes.
- [x] 3.2 `start_afresh` in `crates/sluice/src/host_process/mod.rs` writes the execs passed on to a file no path names, hands it and each connection to the image started afresh by its descriptor, `SLUICE_EXECS_FD`, and follows each on in place where the start fails; the new image takes them up with `take_up`. True when `cargo test -p sluice --lib host_process::tests::the_execs_passed_on_read_back_with_their_connections host_process::tests::a_start_afresh_runs_its_role_with_its_descriptors` passes, and task 1.1's test passes.

## 4. The spec says so

- [x] 4.1 The specs of this change check as they would archive. True when `moon run root:changes` passes.
