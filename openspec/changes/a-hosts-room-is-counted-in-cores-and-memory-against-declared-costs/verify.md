# Verify: a-hosts-room-is-counted-in-cores-and-memory-against-declared-costs

Verified on 2026-12-16 at `2300b0bac`, the head of
`change/a-hosts-room-is-counted-in-cores-and-memory-against-declared-costs`,
cut from `bolt/sluice-runs-a-pool-by-its-own-action` (merge base
`e375c5837`, 46 commits). The worktree also held uncommitted edits to
four site pages, none of them this stage's:
`site/src/content/docs/guides/executors-and-systems.md`,
`site/src/content/docs/guides/parallel-and-batch.md`,
`site/src/content/docs/reference/commands.md` and
`site/src/content/docs/reference/configuration.md`.

## The gate's checks

`sluice exec bolt/sluice-runs-a-pool-by-its-own-action` (sluice 0.133.0),
run once with no command, on the worktree as it stood: the bolt's gate,
`#check-static`, for what the head touched. 6 tasks ran and passed
(`nix:typecheck`, `root:lint`, `core:count`, `root:format`,
`root:fence`, `cli:count` with its 31 tests). Exit 0. sluice recorded
none of them: "not recorded: worktree is not clean", the four
uncommitted site pages above.

## OpenSpec (2.1.0)

- `openspec instructions apply --change a-hosts-room-is-counted-in-cores-and-memory-against-declared-costs --json`:
  62 of 62 tasks complete, none remaining.
- `openspec validate a-hosts-room-is-counted-in-cores-and-memory-against-declared-costs --strict`:
  "Change 'a-hosts-room-is-counted-in-cores-and-memory-against-declared-costs' is valid".
- Tasks 9.1 and 9.2, read by their own check, `boom accept --waiting`:
  seven new versions wait under the cause
  `a-hosts-room-is-the-gates-allocation-less-the-costs-it-holds@ac139e14d944`,
  `a-cost-larger-than-the-allocation-takes-the-whole-allocation@1386c72144b0`
  among them, proposed and amending `00c20958bc38` to cut a session's or
  a preview's cost to the allocation less the reserve.

## Outcome

**Not archived.** The gate passes and OpenSpec's checks pass, but the
committed work falls short of the change's specs in two places, so the
change goes back to its apply stage.

## Shortfalls: the apply stage's work

1. **The site's reference and guides still describe the host's room in
   counts of the bound, at the branch's head.** (exec-checks, "The
   overview's room gives the host's cores and memory"; standing-executor,
   "The overview shows hosts and their room"; run-bound, "The gate's
   allocation is the host's" and "A cost larger than the allocation
   takes the whole allocation".) The edits that would fix it are in the
   worktree but not committed, so the branch does not hold them. At
   `2300b0bac`, `site/src/content/docs/reference/commands.md` says
   `sluice exec` "counts against the host's bound … waiting while the
   bound is full" (its table row and its section), the held-back clause
   "Each check takes a run of the host's bound", the `host:` line with no
   cores or memory held, the overview's `room` row with no `cores` or
   `memory` and `reserve` as "the part of the bound", no `hosts[]` row
   with `allocation` and `holds`, and `sluice preview` "counts against
   the host's bound". `site/src/content/docs/guides/executors-and-systems.md`
   lists each host's runs held and room left with no cores or memory.
   Neither the reference nor
   `site/src/content/docs/guides/parallel-and-batch.md` or
   `site/src/content/docs/reference/configuration.md` says that an
   agent's or a preview's cost is cut to the allocation less the
   reserve. The uncommitted edits cover each of these. Commit them, with
   the configuration page's new sentence wrapped as its paragraph is.

2. **The delta leaves two of run-bound's requirements saying every run
   is given the cores divided by the bound.** In
   `openspec/specs/run-bound/spec.md`, "What sluice may use is what the
   host gives it" (its scenarios: "every run is given three cores",
   "every run is given six cores") and "The keeper states the cores
   sluice may use where the host gives no limit" ("each run's share is
   `cores` divided by the bound"; "every run is given four cores:
   `SLUICE_JOBS=4`"; "every run is given four cores") stand unmodified
   in the change's run-bound delta. Once archived they contradict the
   added "Each run is given the cores of its cost" and the removal of
   "Each run is given the cores sluice may use divided by the bound".
   The delta should modify them to say a run of no declared cost takes
   the even share, the cores sluice may use divided by the bound.

## Notes: not shortfalls

- Test gaps, the code being right: exec-checks "Room", "Another
  repository's submission" and "An agent waits on another repository's
  queue", and standing-executor's text line `8 of 12 cores and 12G of
  48G held`, have no test of their exact case; the command runner's
  figures joined onto its check's result (`crates/sluice/src/profiles/checks.rs:3127-3133`);
  `--concurrency 8` end to end; "A release build on a small host" beyond
  `costs::resolve`; the lead's real store of waits
  (`RemoteRefs::pool_waits`, `keep_pool_waits`).
- `sluice costs` shows a declared cost as declared
  (`crates/sluice/src/costs.rs`), not cut to this host's allocation; the
  spec says "the cost it takes". It differs only where a cost is larger
  than the host's allocation.
- A session's run is costed on the gate's entries as the run holds them
  (`crates/sluice-core/src/session.rs:57`), as design 3 and the proposed
  `a-costs-key-names-a-check-as-the-run-holds-it@217d5a66c94b` decide.
- `launch_on_pools` reads only a host's `system`, never its `systems`,
  and does not pass over a host that declined the run
  (`crates/sluice-core/src/step.rs`). Both stand as before this change:
  the held fix `fix/main--one-reading-of-which-hosts-can-take-a-run`
  owns which hosts can take a run, as the design's Context says.
- The herdr band's held-back test (`plugins/herdr/lib/words.jq`) counts
  runs, as the board's does (`plugins/sluice-board/hooks/board.ts`); the
  proposal leaves the board's reading to a later change, and herdr's is
  the same kind.
- `Sluice::session_capacity` and `Room::for_sessions` still count runs;
  only conformance tests call them.
- Cosmetic: `AtBound`'s words, "the host is at its bound"
  (`crates/sluice-seams/src/lib.rs`), are never shown to a waiting user;
  `crates/sluice/src/instance.rs:84` says `reserved` "keeps that many
  runs of the bound".

## Requirement by requirement

The tables below come from a read of the code and tests at `2300b0bac`;
no test suite was run beyond the gate's checks above.

### run-bound

| Requirement / scenario | Verdict | Evidence |
|---|---|---|
| Renamed: The bound is the host's → The gate's allocation is the host's, across every repository | Met | the source requirement stands in `openspec/specs/run-bound/spec.md` |
| The gate's allocation is the host's, across every repository | Met in code; the site at the head still says the bound (Shortfall 1) | `crates/sluice/src/host_process/room.rs` (free = allocation less holds, cores and memory); `crates/sluice/src/host_count.rs` admission |
| Scenario: Three repositories share a bound of three (S60) | Met | `three_repositories_share_the_hosts_bound_and_each_combination_is_tested` |
| Scenario: Another repository's agent run holds the bound | Met | `session_runs_hold_the_bound`, `another_repositorys_run_leaves_less_of_the_hosts_bound` |
| Scenario: Twelve static checks at once | Met | `twelve_static_checks_go_at_once` |
| Scenario: Memory is full before the cores | Met | `memory_fills_before_the_cores` |
| The host's count is kept in the host process | Met | each registry entry records its cost; an entry with none counts as the even share |
| Scenario: A killed run frees its part of the bound | Met | `an_entry_whose_hold_and_run_are_free_counts_nothing_and_goes` |
| Scenario: A finished run waiting for its result to be read | Met | an entry counts while its supervisor holds the lock |
| Scenario: A run that outlived the host process | Met | `a_new_room_counts_the_runs_still_supervised` |
| Scenario: A release build that outlived the host process | Met | `a_release_build_that_outlived_its_host_process_holds_its_cost` |
| Scenario: A record that names no cost | Met | `an_entry_with_no_cost_counts_as_the_even_share` |
| Nothing but the count decides | Met | `the_decision_reads_only_the_entries_and_the_limit` |
| Scenario: A busy host under its bound | Met | the same test |
| A combination's run starts first, taking turns with sessions' runs | Met | `room.rs`; the reserve is `reserved` even shares of cores |
| Scenario: Turns on a bound of two (S75) | Met | `s75_turns_on_a_bound_of_two` |
| Scenario: The reserve | Met | `the_reserve_is_never_a_sessions` |
| A check waiting for room says why | Met | `room.rs` `waiting: the host is full`, used by `exec` and `preview` |
| Scenario: A full host | Met | `exec_waits_for_room`, `exec_waits_on_a_start_refused_at_the_bound`, the previews' waits |
| Scenario: A free run owed to a combination | Met | `exec_waits_for_a_combinations_run` |
| Removed: Each run is given the cores sluice may use divided by the bound | Met in code; two unmodified requirements still say it (Shortfall 2) | a run is given its part's cost (`crates/sluice/src/profiles/checks.rs`); `Instance::jobs()` is the even share, used only for equipping, the affected reading and a release (design 2) |
| Each run is given the cores of its cost | Met | `a_run_is_given_the_cores_of_its_cost` (`SLUICE_JOBS`), `moon_runs_its_targets_on_the_runs_share_of_the_cores` |
| Scenario: Six cores each (S60) | Met | `even_share(18, 3) == 6`; the S60 instance test |
| Scenario: A release build | Met | `SLUICE_JOBS=8` in `a_run_is_given_the_cores_of_its_cost` |
| Scenario: A max above the cores | Met | `even_share(16, 32) == 1` |
| A cost larger than the allocation takes the whole allocation | Met | `Room::cost_of` resolves on `allocation_for(kind)`, the allocation less the reserve for a session or a preview, and the registry admits against the same part (`room.rs:320-334`, `room.rs:672`); the part handed to the run carries the cut cost (`room.rs:950-966`) |
| Scenario: A release build on a small host | Met for a combination's run, tested only through `costs::resolve` | `a_cost_resolves_on_the_hosts_allocation` |
| Scenario: An agent's check larger than the room beside the reserve | Met | `host_process::room::tests::a_sessions_cost_larger_than_its_part_takes_all_of_it`, six and twelve cores, in the room and through the registry |
| No run passes the one room is owed to | Met | `room.rs` `owed_of` |
| Scenario: A release build waits first | Met | `a_release_build_waiting_first_is_not_passed`, `nothing_under_test_is_stopped_for_the_share` |
| The memory sluice may use is what the host gives it, else what the keeper states | Met | `instance.rs` `the_memory_sluice_may_use` |
| Scenario: A Mac keeps memory for its agents | Met | the same test |
| Scenario: Nothing stated | Met | the same test |
| Scenario: A Linux host whose cgroup limits sluice | Met | the same test |
| Stated memory sluice cannot honour is refused | Met | `instance.rs`; `stated_memory_sluice_cannot_honour` checks the words |
| Scenario: More memory than the host has | Met | `[runs] memory = "96G" is more than this host's 64G` |
| Scenario: Not a size | Met | `[runs] memory = "lots" is not a size such as "48G"; this host has 64G` |
| Scenario: Stated memory on a host that already limits sluice | Met | `… already gives sluice 32G of its 128G by its cgroup's limit … memory is for a host that gives none` |
| Unmodified: What sluice may use is what the host gives it | **Contradicts the delta** | Shortfall 2 |
| Unmodified: The keeper states the cores sluice may use where the host gives no limit | **Contradicts the delta** | Shortfall 2 |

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
| Scenario: An agent's checks | Met as the design reads it | `crates/sluice-core/src/session.rs:57` costs a session's run on the gate's entries as the run holds them (design 3); `session::tests::a_sessions_run_costs_its_checks` |
| Each check's result keeps its CPU time and peak memory | Met | `crates/sluice/src/runs.rs` one reading a second; a replay keeps none (`records.rs`); rows give `cpu_ms`, `peak_memory`, `unmeasured` |
| Scenario: A build's figures | Met | cli `status_gives_each_checks_cpu_time_and_peak_memory` |
| Scenario: A replay | Met | the same test |
| A check's figures are its own processes' | Met | `crates/sluice/src/runs/figures.rs` |
| Scenario: Two tasks at once | Met | `runs::tests::a_runs_checks_are_measured_by_their_own_processes`, `figures::tests::a_childs_environment_is_judged_by_its_read` |
| Scenario: A command on any host | Met in code; the join onto the check's result untested | `crates/sluice/src/profiles/checks.rs:3127-3133` |
| A host that hides its processes' environments measures no check under moon | Met | `Moon::figures` gives each ran check `unmeasured` with the run's `run_cpu_ms` and `run_peak_memory` (`crates/sluice/src/profiles/moon.rs:446-466`), carried by `CheckFigures` (`crates/sluice-seams/src/lib.rs`); `profiles::moon::tests::a_tasks_figures_join_its_result` reads them on each check and its line |
| Scenario: A macOS host | Met | cli `status_gives_the_reason_a_check_has_no_figures`: no `cpu_ms` or `peak_memory`, the reason, `run_cpu_ms` and `run_peak_memory` |
| Scenario: One refused read | Met | `a_host_that_hides_environments_keeps_the_runs_figures_alone`, and `Moon::figures` as above |
| Scenario: A process that ends as it is read | Met | `a_process_that_ends_as_it_is_read_decides_nothing` |
| A pool's result carries its figures under its signature | Met | `crates/sluice/src/job.rs`, `signing/statement.rs`; run_life `a_pools_figures_are_recorded_and_never_read` |
| Scenario: A pool's build | Met | the same test |
| Scenario: A pool that hides its processes' environments | Met | the same test, its hidden case carrying `run_cpu_ms` and `run_peak_memory` |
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
| A pool's usual start is the median of its last twenty starts | Met | `BranchDoc::note_pool_start`, `usual_start` (`records.rs`) |
| Scenario: Three starts | Met | `a_pools_usual_start_is_the_median_of_its_last_twenty` |
| Scenario: The twenty-first start | Met | the same test |

### exec-checks and standing-executor

| Requirement / scenario | Verdict | Evidence |
|---|---|---|
| exec-checks: The overview gives the host's room | Met in code; the site at the head does not say it (Shortfall 1) | room built from the host's room in `crates/sluice-core/src/step.rs` (`room`), `cores.reserve` = `reserved` even shares as in `host_process/room.rs`; tests `the_reserve_is_never_a_sessions`, `memory_fills_before_the_cores`, cli `exec_never_takes_the_reserve` |
| Scenario: Room | Met in code; no test of its exact numbers | `overview_shows_an_agents_check_and_the_hosts_room`, `overview_room_gives_the_hosts_cores_and_memory` cover nearby cases |
| Scenario: Another repository's check | Met | `overview_names_a_commands_check_and_counts_another_repositorys` |
| Scenario: Another repository's submission | Met in code; tested at the seam only | sluice-fakes `the_host_count_holds_other_repositories_runs` |
| Scenario: An agent waits on another repository's queue | Met in code; words tested | `waiting: the host is full`; `exec_waits_for_room`, `exec_never_takes_the_reserve` |
| exec-checks: The counts say when checks hold the queue back | Met in code; the site at the head gives the old reading (Shortfall 1) | `crates/sluice-core/src/overview.rs`, `crates/sluice/src/overview.rs` |
| Scenario: Held back | Met | `checks_hold_a_queue_back_only_when_they_take_its_room`, cli `the_counts_say_when_agents_checks_hold_the_queue_back` |
| Scenario: Not held back | Met | the same two tests |
| exec-checks: The overview's room gives the host's cores and memory | Met in code; the site's `room` row at the head gives neither (Shortfall 1) | `crates/sluice-core/src/overview.rs`, `crates/sluice/src/overview.rs` |
| Scenario: A release build and an agent's checks | Met | `overview_room_gives_the_hosts_cores_and_memory`: cores `{12, 8, 1, 0, 4}`, memory 48G/12G/0, `· 9 of 12 cores and 12G of 48G held` |
| standing-executor: The overview shows hosts and their room | Met in code; the site at the head does not say it (Shortfall 1) | `HostView` `allocation`, `holds` (`crates/sluice-core/src/overview.rs`), text in `crates/sluice/src/overview.rs` |
| Scenario: A host gone quiet | Met | `the_overview_shows_hosts_their_room_and_a_lapse` |
| Scenario: A host's cores and memory | Met in code; text line not tested | the same test asserts `allocation` and `holds` |
