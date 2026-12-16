# Verify: a-hosts-room-is-counted-in-cores-and-memory-against-declared-costs

Verified on 2026-12-16 at `6e32b4571`, the head of
`change/a-hosts-room-is-counted-in-cores-and-memory-against-declared-costs`,
cut from `bolt/sluice-runs-a-pool-by-its-own-action` (merge base
`e375c5837`, 43 commits).

## The gate's checks

`sluice exec bolt/sluice-runs-a-pool-by-its-own-action` (sluice 0.133.0),
run once with no command: the bolt's gate, `#check-static`, for what the
head touched. 6 tasks ran and passed, `cli:count`'s 31 tests among them;
sluice recorded the 6 results under their keys for `6e32b45`. Exit 0.

## OpenSpec (2.1.0)

- `openspec instructions apply --change a-hosts-room-is-counted-in-cores-and-memory-against-declared-costs --json`:
  state `all_done`, 56 of 56 tasks complete, none remaining.
- `openspec validate a-hosts-room-is-counted-in-cores-and-memory-against-declared-costs --strict`:
  "Change 'a-hosts-room-is-counted-in-cores-and-memory-against-declared-costs' is valid".
- Task 9.1, read by its own check, `boom accept --waiting`: the seven
  invariants wait as proposed, one batch under the cause
  `a-hosts-room-is-the-gates-allocation-less-the-costs-it-holds@ac139e14d944`:
  `a-cost-larger-than-the-allocation-takes-the-whole-allocation@00c20958bc38`,
  `no-run-passes-the-one-room-is-owed-to@dde808f0924b`,
  `the-reserve-is-even-shares-of-the-allocations-cores@2586c2a6cdb9`,
  `each-part-of-the-allocation-follows-one-rule@8a6ea474fed7`,
  `a-costs-key-names-a-check-as-the-run-holds-it@217d5a66c94b`,
  `a-pools-usual-start-is-the-median-of-its-last-twenty-starts@62778a71695e`,
  `a-checks-figures-are-read-from-its-own-processes@694ea71ef83b`.

## Outcome

**Not archived.** The gate passes and OpenSpec's checks pass, but the
work falls short of the change's specs in four places, so the change
goes back to its apply stage.

## Shortfalls: the apply stage's work

1. **A session's or a preview's run that costs more than the allocation
   less the reserve never starts** (run-bound, "A cost larger than the
   allocation takes the whole allocation": such a run "starts once the
   host holds none of that part"; design 5 turned down exactly this
   endless wait for `sluice exec`). `costs::resolve` cuts a cost to the
   whole allocation, but a session or preview is held only where its cost
   fits what is free less the reserve (`sessions_room`,
   `crates/sluice/src/host_process/room.rs:559-568`), and the registry
   admits it only against the allocation less the reserve
   (`room.rs:671-673`). With `[runs] reserved` of 1 or more it never
   fits: on 8 cores, `max = 2`, `reserved = 1` (a reserve of 4 cores), an
   agent's `sluice exec` of a check declaring 6 or 12 cores says
   `waiting: the host is full` until it is stopped, and while it waits
   first no later session starts. No test has a session or preview
   costing more than the allocation less the reserve.

2. **On a host that hides its processes' environments, no recorded
   result keeps the run's CPU time and peak memory** (check-costs, "A
   host that hides its processes' environments measures no check under
   moon": "The run's result SHALL then keep the run's CPU time and peak
   memory"; scenarios "A macOS host" and "One refused read"). The
   supervisor writes them only to the run's `result.json`
   (`crates/sluice/src/runs.rs:1518`), which is removed with the run's
   directory (`runs.rs:870`, `runs.rs:1034`); `Moon::figures`
   (`crates/sluice/src/profiles/moon.rs:446`) carries only each check's
   `unmeasured` reason onward, so neither the result line, `sluice
   status --json`, nor a pool's signed result ever holds the run's
   figures. `site/src/content/docs/reference/commands.md:655` says "Each
   such result keeps the run's own figures".

3. **The site's commands reference still describes the host's room in
   counts of the bound** (exec-checks, "The overview's room gives the
   host's cores and memory"; standing-executor, "The overview shows
   hosts and their room"; run-bound, the allocation). In
   `site/src/content/docs/reference/commands.md`: `sluice exec`
   "counts against the host's bound … waiting while the bound is full"
   (322-324), and the same at 375 and 483; the held-back clause "Each
   check takes a run of the host's bound, so when the bound is full"
   (494-497), where the CLI now reads room for a run of the even share;
   the `host:` line's example and words (890, 894-897) without the cores
   and memory held; the overview's `room` row (971), which gives no
   `cores` or `memory` and calls `reserve` "the part of the bound"; no
   row for each host's `allocation` and `holds`; `sluice preview`
   "counts against the host's bound … waiting while the bound is full"
   (1112-1113). `site/src/content/docs/guides/executors-and-systems.md:171-173`
   lists each host's runs held and room left with no cores or memory.

4. **The delta leaves two of run-bound's requirements saying every run
   is given the cores divided by the bound.** "What sluice may use is
   what the host gives it" (its scenarios: "every run is given three
   cores", "every run is given six cores") and "The keeper states the
   cores sluice may use where the host gives no limit" ("each run's share
   is `cores` divided by the bound"; "every run is given four cores:
   `SLUICE_JOBS=4`") stand unmodified, so once archived they contradict
   the added "Each run is given the cores of its cost" and the removal of
   "Each run is given the cores sluice may use divided by the bound". The
   delta should modify them to say a run of no declared cost takes the
   even share.

## Notes: not shortfalls

- Test gaps, the code being right: exec-checks "Room", "Another
  repository's submission" and "An agent waits on another repository's
  queue", and standing-executor's text line `8 of 12 cores and 12G of
  48G held`, have no test of their exact case; the command runner's
  figures joined onto its check's result (`checks.rs:3127-3132`);
  `Moon::tasks_of_by`, which turns a gate's tag into its tasks for
  `sluice costs`; `--concurrency 8` end to end; "A release build on a
  small host" beyond `costs::resolve`; the lead's real store of waits
  (`RemoteRefs::pool_waits`, `keep_pool_waits`).
- `sluice costs` shows a declared cost as declared
  (`crates/sluice/src/costs.rs:129`), not cut to this host's
  allocation; the spec says "the cost it takes". It differs only where a
  cost is larger than the host's allocation.
- A session's run is costed on the gate's entries as the run holds them
  (`crates/sluice-core/src/session.rs:57-62`), as design 3 and the
  proposed `a-costs-key-names-a-check-as-the-run-holds-it@217d5a66c94b`
  decide; `plugins/sluice/skills/using-sluice/references/exec.md` says
  "the checks it runs", which a reader may take for the affected ones.
- `launch_on_pools` reads only a host's `system`, never its `systems`,
  and does not pass over a host that declined the run
  (`crates/sluice-core/src/step.rs:5279-5296`). Both stand as before
  this change: the held fix `fix/main--one-reading-of-which-hosts-can-take-a-run`
  owns which hosts can take a run, as the design's Context says.
- The herdr band's held-back test (`plugins/herdr/lib/words.jq:171-173`)
  counts runs, as the board's does (`plugins/sluice-board/hooks/board.ts:335-340`);
  the proposal leaves the board's reading to a later change, and herdr's
  is the same kind.
- `Sluice::session_capacity` and `Room::for_sessions` still count runs;
  only conformance tests call them.
- Cosmetic: `AtBound`'s words, "the host is at its bound"
  (`crates/sluice-seams/src/lib.rs:1711`), are never shown to a waiting
  user; `crates/sluice/src/instance.rs:84` says `reserved` "keeps that
  many runs of the bound"; `seconds_between`'s doc line sits above
  `pool_of` (`step.rs:6990-6991`).

## Requirement by requirement

The tables below come from a read of the code and tests at `6e32b4571`;
no test suite was run beyond the gate's checks above.

### run-bound

| Requirement / scenario | Verdict | Evidence |
|---|---|---|
| Renamed: The bound is the host's → The gate's allocation is the host's, across every repository | Met | the source requirement stands in `openspec/specs/run-bound/spec.md` |
| The gate's allocation is the host's, across every repository | Met | `crates/sluice/src/host_process/room.rs` (free = allocation less holds, cores and memory); `crates/sluice/src/host_count.rs` admission |
| Scenario: Three repositories share a bound of three (S60) | Met | `three_repositories_share_the_hosts_bound_and_each_combination_is_tested` |
| Scenario: Another repository's agent run holds the bound | Met | `session_runs_hold_the_bound`, `another_repositorys_run_leaves_less_of_the_hosts_bound` |
| Scenario: Twelve static checks at once | Met | `twelve_static_checks_go_at_once` |
| Scenario: Memory is full before the cores | Met | `memory_fills_before_the_cores` |
| The host's count is kept in the host process | Met | each registry entry records its cost; an entry with none counts as the even share |
| Scenario: A killed run frees its part of the bound | Met | `an_entry_whose_hold_and_run_are_free_counts_nothing_and_goes` |
| Scenario: A finished run waiting for its result to be read | Met, unchanged mechanism | an entry counts while its supervisor holds the lock |
| Scenario: A run that outlived the host process | Met | `a_new_room_counts_the_runs_still_supervised` |
| Scenario: A release build that outlived the host process | Met | `a_release_build_that_outlived_its_host_process_holds_its_cost` |
| Scenario: A record that names no cost | Met | `an_entry_with_no_cost_counts_as_the_even_share` |
| Nothing but the count decides | Met | `the_decision_reads_only_the_entries_and_the_limit` |
| Scenario: A busy host under its bound | Met | the same test |
| A combination's run starts first, taking turns with sessions' runs | Met | `room.rs`; the reserve is `reserved` even shares of cores |
| Scenario: Turns on a bound of two (S75) | Met | `s75_turns_on_a_bound_of_two` |
| Scenario: The reserve | Met | `the_reserve_is_never_a_sessions` |
| A check waiting for room says why | Met | `room.rs:91` `waiting: the host is full`, used by `exec` and `preview` |
| Scenario: A full host | Met | `exec_waits_for_room`, `exec_waits_on_a_start_refused_at_the_bound`, the previews' waits |
| Scenario: A free run owed to a combination | Met | `exec_waits_for_a_combinations_run` |
| Removed: Each run is given the cores sluice may use divided by the bound | Met | a run is given `part.cost().cores` (`crates/sluice/src/profiles/checks.rs:2080`); `Instance::jobs()` is the even share, used only for equipping, the affected reading and a release (design 2) |
| Each run is given the cores of its cost | Met | `a_run_is_given_the_cores_of_its_cost` (`SLUICE_JOBS`), `moon_runs_its_targets_on_the_runs_share_of_the_cores` |
| Scenario: Six cores each (S60) | Met | `even_share(18, 3) == 6`; the S60 instance test |
| Scenario: A release build | Met | `SLUICE_JOBS=8` in `a_run_is_given_the_cores_of_its_cost` |
| Scenario: A max above the cores | Met | `even_share(16, 32) == 1` |
| A cost larger than the allocation takes the whole allocation | **Not met for sessions and previews under a reserve** | see Shortfall 1 |
| Scenario: A release build on a small host | Met for a combination's run, tested only through `costs::resolve` | `a_cost_resolves_on_the_hosts_allocation` |
| No run passes the one room is owed to | Met | `room.rs` `owed_of` |
| Scenario: A release build waits first | Met | `a_release_build_waiting_first_is_not_passed`, `nothing_under_test_is_stopped_for_the_share` |
| The memory sluice may use is what the host gives it, else what the keeper states | Met | `instance.rs` `the_memory_sluice_may_use` |
| Scenario: A Mac keeps memory for its agents | Met | the same test |
| Scenario: Nothing stated | Met | the same test |
| Scenario: A Linux host whose cgroup limits sluice | Met | the same test |
| Stated memory sluice cannot honour is refused | Met | `instance.rs:1212-1223`; `stated_memory_sluice_cannot_honour` checks the words |
| Scenario: More memory than the host has | Met | `[runs] memory = "96G" is more than this host's 64G` |
| Scenario: Not a size | Met | `[runs] memory = "lots" is not a size such as "48G"; this host has 64G` |
| Scenario: Stated memory on a host that already limits sluice | Met | `… already gives sluice 32G of its 128G by its cgroup's limit … memory is for a host that gives none` |

### check-costs

| Requirement / scenario | Verdict | Evidence |
|---|---|---|
| The policy declares a check's cost in `[costs]` | Met | `crates/sluice-core/src/policy.rs` `costs()`; `policy::tests::reads_and_refuses_the_costs_table` |
| Scenario: Two costs | Met | the same test |
| Scenario: A cost with no cores | Met | the same test |
| Scenario: No cores | Met | the same test: `[costs] cores for cli:build must be at least 1, not 0` |
| A check takes the largest cost whose key names it | Met | `crates/sluice-core/src/costs.rs` `keys_naming`, `of_check`; `costs::tests::a_run_costs_the_largest_of_its_checks` |
| Scenario: A pattern names a task of the gate | Met | the same test |
| Scenario: A task under a tag | Met | the same test |
| A run costs the largest of its checks | Met | `costs.rs` `declared`, `resolve`; `Rules::cost_of` |
| Scenario: Static checks and a release build | Met | `a_run_costs_the_largest_of_its_checks` |
| Scenario: A check with no cost | Met | the same, and `a_cost_resolves_on_the_hosts_allocation` |
| Scenario: An agent's checks | Met as the design reads it | `crates/sluice-core/src/session.rs:57-62` costs a session's run on the gate's entries as the run holds them (design 3); `session::tests::a_sessions_run_costs_its_checks` |
| Each check's result keeps its CPU time and peak memory | Met | `crates/sluice/src/runs.rs` one reading a second; a replay keeps none (`records.rs`); rows give `cpu_ms`, `peak_memory`, `unmeasured` |
| Scenario: A build's figures | Met | cli `status_gives_each_checks_cpu_time_and_peak_memory` |
| Scenario: A replay | Met | the same test |
| A check's figures are its own processes' | Met | `crates/sluice/src/runs/figures.rs` |
| Scenario: Two tasks at once | Met | `runs::tests::a_runs_checks_are_measured_by_their_own_processes`, `figures::tests::a_childs_environment_is_judged_by_its_read` |
| Scenario: A command on any host | Met in code; the join onto the check's result untested | `crates/sluice/src/profiles/checks.rs:3127-3132` |
| A host that hides its processes' environments measures no check under moon | **Not met** | see Shortfall 1 |
| Scenario: A macOS host | **Not met** | the checks' rows and reason are right (`status_gives_the_reason_a_check_has_no_figures`); the run's figures are kept by no result (Shortfall 1) |
| Scenario: One refused read | Met for the checks; the run's figures as in Shortfall 1 | `a_host_that_hides_environments_keeps_the_runs_figures_alone` (the supervisor's file only) |
| Scenario: A process that ends as it is read | Met | `a_process_that_ends_as_it_is_read_decides_nothing` |
| A pool's result carries its figures under its signature | Met | `crates/sluice/src/job.rs`, `signing/statement.rs`; run_life `a_pools_figures_are_recorded_and_never_read` |
| Scenario: A pool's build | Met | the same test |
| Scenario: A pool that hides its processes' environments | Met for the checks' reasons | the same test |
| `sluice costs` shows each declared cost beside what it measured | Met | `crates/sluice/src/costs.rs`, `host_process/results.rs` |
| Scenario: A release build measured | Met | cli `costs_shows_each_declared_cost_beside_what_it_measured` |
| Scenario: A check with no cost | Met | cli `costs_shows_the_even_share_and_a_check_never_measured` |
| Scenario: Never measured | Met | the same test |
| Scenario: A host that hides its processes' environments | Met | cli `costs_gives_the_reason_a_host_measured_no_check` |
| Measurements decide nothing | Met | nothing outside display reads the figures; `a_check_that_uses_more_than_it_declares_is_counted_at_its_cost` |
| Scenario: A check that uses more than it declares | Met | the same test |

### run-claims

| Requirement / scenario | Verdict | Evidence |
|---|---|---|
| Each host shows it is alive and how much room it has | Met | `beat()` in `crates/sluice-core/src/step.rs` writes `allocation`, `holds`, `share` beside `held`, `bound` |
| Scenario: A host's sign of life | Met | `another_repositorys_runs_leave_less_room_in_a_hosts_sign_of_life` |
| Scenario: Another repository's runs leave less room | Met | the same test |
| Scenario: The lead shows it is alive | Met | `a_lead_shows_its_sign_of_life_as_any_claim_holder` |
| The lead reads a host's room against the run's cost on that host | Met | a beat with no `allocation` is no room; `sluice-core/src/costs.rs` `fits` |
| Scenario: Room for the cores but not the build | Met | `a_host_with_room_for_cores_but_not_the_build_has_no_room` |
| Scenario: Room for the build | Met | the same test |
| Scenario: An older host's sign of life | Met | `an_older_hosts_sign_of_life_has_no_room` |
| A run waits a pool's usual start before the pool takes it | Met | `launch_on_pools` in `step.rs`; waits kept in this host's own files (`remote_refs.rs`) |
| Scenario: The box frees within the pool's start | Met | `a_run_waits_the_pools_usual_start_while_the_box_is_full` |
| Scenario: The box stays full | Met | the same test |
| Scenario: A pool with no recorded start | Met | `a_run_goes_to_the_pool_at_once_with_no_host_or_no_start` |
| Scenario: No host of the run's system | Met | the same test |
| Scenario: A new lead | Met | `a_new_lead_measures_the_pools_wait_afresh` |
| A pool's usual start is the median of its last twenty starts | Met | `BranchDoc::note_pool_start`, `usual_start` (`records.rs`); noted where the lead's poll writes a pool's run running |
| Scenario: Three starts | Met | `a_pools_usual_start_is_the_median_of_its_last_twenty` |
| Scenario: The twenty-first start | Met | the same test |

### exec-checks and standing-executor

| Requirement / scenario | Verdict | Evidence |
|---|---|---|
| exec-checks: The overview gives the host's room | Met | room built from the host's room in `crates/sluice-core/src/step.rs` (`room`), `cores.reserve` = `reserved` even shares as in `host_process/room.rs`; a session admitted only where its cost fits free less the reserve (`room.rs`); tests `the_reserve_is_never_a_sessions`, `memory_fills_before_the_cores`, cli `exec_never_takes_the_reserve` |
| Scenario: Room | Met in code; no test of its exact numbers | `overview_shows_an_agents_check_and_the_hosts_room`, `overview_room_gives_the_hosts_cores_and_memory` cover nearby cases |
| Scenario: Another repository's check | Met | `overview_names_a_commands_check_and_counts_another_repositorys` |
| Scenario: Another repository's submission | Met in code; tested at the seam only | sluice-fakes `the_host_count_holds_other_repositories_runs` |
| Scenario: An agent waits on another repository's queue | Met in code; words tested | `room.rs:91` `waiting: the host is full`; `exec_waits_for_room`, `exec_never_takes_the_reserve` |
| exec-checks: The counts say when checks hold the queue back | Met | `crates/sluice-core/src/overview.rs:882-889`, `crates/sluice/src/overview.rs:747-765` |
| Scenario: Held back | Met | `checks_hold_a_queue_back_only_when_they_take_its_room`, cli `the_counts_say_when_agents_checks_hold_the_queue_back` |
| Scenario: Not held back | Met | the same two tests |
| exec-checks: The overview's room gives the host's cores and memory | Met | `crates/sluice-core/src/overview.rs:836-867`, `crates/sluice/src/overview.rs:190-206` |
| Scenario: A release build and an agent's checks | Met | `overview_room_gives_the_hosts_cores_and_memory`: cores `{12, 8, 1, 0, 4}`, memory 48G/12G/0, `· 9 of 12 cores and 12G of 48G held` |
| standing-executor: The overview shows hosts and their room | Met | `HostView` `allocation`, `holds` (`crates/sluice-core/src/overview.rs`), text `crates/sluice/src/overview.rs:461-470` |
| Scenario: A host gone quiet | Met | `the_overview_shows_hosts_their_room_and_a_lapse` |
| Scenario: A host's cores and memory | Met in code; text line not tested | the same test asserts `allocation` and `holds` |
