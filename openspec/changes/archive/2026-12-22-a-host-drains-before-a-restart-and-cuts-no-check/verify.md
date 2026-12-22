# Verify: a-host-drains-before-a-restart-and-cuts-no-check

The checks pass, OpenSpec reads every task done and the change valid, and
the work meets each requirement and scenario of its four delta specs, read
against the code and its tests. The two end-to-end tests of tasks 5.1 and
5.2 are in no gate and were not run at this stage.

## Checks

`sluice exec bolt/sluice-finishes-a-hosts-checks-before-a-restart`, run
once at `46aeddd` against the bolt at `114cd93`, exited 0: `passed: 18
tasks`, and sluice recorded 18 results under their keys for `46aeddd`.

| Task | Outcome |
|---|---|
| `cli:test` | 1671 tests run, 1671 passed |
| `cli:count` | 31 run, 31 passed |
| `cli:aws` | 2 run, 2 passed |
| `core:test` | 327 run, 327 passed |
| `core:count` | 12 run, 12 passed |
| `conformance:test` | 502 run, 502 passed |
| `store:test` | 108 run, 108 passed, 1 skipped |
| `fakes:test` | 27 run, 27 passed |
| `forge-fake:test` | 9 run, 9 passed |
| `seams:test` | 8 run, 8 passed |
| `forge:test` | 2 run, 2 passed |
| `root:format`, `root:lint`, `root:fence`, `root:commits`, `root:changes` | passed |
| `nix:typecheck` | passed |
| `plugin-sluice:validate` | passed, with one warning: the plugin names no version |

Every unit test that `tasks.md` names is among those that passed.
`a_drain_before_the_services_restart_cuts_no_check` and
`a_hand_over_keeps_a_drained_host_drained` stand in
`crates/sluice/tests/end_to_end/resident.rs`, in the `check-tools` tier.
They were read here, not run; their tasks are ticked by the apply stage.
The three site pages were read, and `vale` was not run on them again.

## OpenSpec

- `openspec instructions apply --change a-host-drains-before-a-restart-and-cuts-no-check --json`:
  `all_done`, 15 of 15 tasks complete.
- `openspec validate a-host-drains-before-a-restart-and-cuts-no-check --strict`:
  `Change 'a-host-drains-before-a-restart-and-cuts-no-check' is valid`.

## The specs against the work

- **host-drain, a drained host starts no check.** `Room::ask` in
  `host_process/room.rs` refuses each kind of run with `Why::Drained`,
  its wait recorded, before it reads any room. A part held before is
  taken by its start. `a_drained_room_starts_no_run_of_any_kind`, over two
  repositories, and `a_part_held_before_the_drain_starts` hold it.
- **host-drain, a drain cuts no check and has no time limit.** `follow` in
  `drain.rs` stops nothing and sets no limit. It ends only once no run
  stands and each command whose run started has its answer.
  `a_drained_host_still_lands_what_passed` holds the landing.
- **host-drain, `sluice drain` names each check it waits for.** The list
  is the registry's entries, a held part among them, read under the
  room's lock. `a_drain_names_each_check_until_none_is_left`,
  `a_drain_counts_a_part_held_and_not_started` and
  `a_drain_names_a_check_of_no_branch` hold its lines.
- **host-drain, a drain names the previews that stay up.**
  `a_drain_names_the_previews_that_stay_up` holds one that is up, and one
  whose command still runs, which counts as a check.
- **host-drain, who waits may stop waiting.**
  `a_drain_stopped_says_the_host_stays_drained` holds exit 130 and its
  words, and `a_drain_that_does_not_wait_answers_at_once` holds
  `--no-wait`. A second drain closes nothing again and follows the same
  list.
- **host-drain, `sluice undrain` opens the host.** `Shared::open` wakes
  each waiting command and tells each waiting combination's repository.
  `an_opened_room_starts_what_waited`, `a_drain_ends_when_the_host_is_opened`
  (exit 1) and `an_undrain_of_an_open_host_says_so` hold it.
- **host-drain, a restart opens the host.** `drain::start` removes a file
  that names no boot. A signal and `sluice host --stop` write none.
  `a_start_after_a_stop_opens_the_host` holds it; the service's life end
  to end is the test of task 5.1.
- **host-drain, a take-over keeps a drained host drained.** An idle end,
  each start afresh and an end for a daemon write this boot in `kept`, and
  the next image reads it before its socket answers.
  `each_end_keeps_the_drain_or_not`, `a_start_after_a_kept_drain_is_drained`,
  `a_kept_drain_of_another_boot_opens_the_host` and
  `a_drain_goes_on_after_a_hand_over` hold it; the real hand-over is the
  test of task 5.2.
- **host-drain, the drained state is in the host's state.** The file is
  written before the room closes and removed before it opens; a failure
  answers exit 3 and leaves the host as it was.
  `a_drain_is_written_before_the_room_closes` and
  `a_drain_that_cannot_be_written_leaves_the_host_open` hold it.
- **host-drain, a drained host shows no free room.** `beat` in
  `sluice-core`'s `step.rs` gives `drained`, no `allocation`, and a bound
  equal to `held`; `run-claims` already counts a sign of life with no
  allocation as no room. `a_drained_hosts_sign_of_life_shows_no_room` and
  `a_drained_lead_asks_a_pool_for_its_run` hold it.
- **host-drain, the overview says that the host is drained.**
  `the_overview_gives_when_the_host_was_drained` holds `room.drained`, and
  the sign of life's test holds `hosts[]`.
- **host-drain, the drain commands reach the host process as every change
  does.** `asks::host` answers both before any repository is read, through
  the client that starts a host process or refuses under `[daemon]
  managed`. `a_drain_names_a_check_of_no_branch` holds the document, and
  `a_drain_whose_host_process_ended_never_says_none_is_left` the error,
  which exits 3.
- **run-bound, a check waiting for room says why.**
  `a_waiting_check_says_the_drain_once` holds the words, said once. The
  delta keeps both standing scenarios.
- **exec-checks, the host line says that the host is drained.**
  `the_host_line_says_the_host_is_drained` holds both scenarios.
- **host-clients, a check that waits outlives the service's restart.**
  `relay` answers `NotStarted` only while the run waits, and the client
  asks the next host process under `managed` alone. The four
  `a_waiting_check_…` tests of task 4.1 hold the scenarios.

The reference pages and the two skills say what the commands do as built.

## Noted, not blocking

A daemon that cannot read its own executable's path names no program as it
takes a host process's place, so the drain reads that end as `sluice host
--stop` and the host opens. No scenario covers that case.
