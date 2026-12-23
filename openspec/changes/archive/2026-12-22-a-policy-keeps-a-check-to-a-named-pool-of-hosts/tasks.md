# Tasks

Read the proposal, the design and the delta specs first. Each check
below is written as it runs from the place's root in its development
shell, through sluice as CLAUDE.md's "Running checks" has it. Each is one
test, or the lint of the files a task touches. Where a task edits a line
that cites an older version of a claim that design.md names, it cites
the version named there. Tests with two hosts use two `macos-arm64` hosts,
`deneb`, which signs as `sessions` and leads the branch, and `studio`,
which signs as `studio`, both trusted, `[pools.studio]` holding the
second.

## 1. The policy

- [x] 1.1 `Policy::parse` reads the table as `[runs_on]`, held as `runs_on` on `Policy` and `Rules`; a policy that writes only `[place]` reads the same with the one warning design 6 gives, a refused entry names the table as the file writes it, and a policy that writes both is refused naming both. The tests that write `[place]` for its own sake write `[runs_on]`; verify with `cargo test -p sluice-core --lib policy::tests::the_old_table_place_reads_as_runs_on_with_a_warning`, a new test of check-places' "A policy that writes [place] is read as [runs_on]"
- [x] 1.2 `reads_and_refuses_the_place_table` becomes `reads_and_refuses_the_runs_on_table`, over the same cases under the new name; verify with `cargo test -p sluice-core --lib policy::tests::reads_and_refuses_the_runs_on_table`
- [x] 1.3 `.config/sluice.toml` is unchanged and still reads, its places as they were, with the warning of 1.1 among those its test expects; verify with `cargo test -p sluice-core --lib policy::tests::sluices_own_policy_reads`
- [x] 1.4 `[pools.<name>]` takes the kind `hosts` with an empty table and an `ssh` signer; `runners`, `setup` and any key in `hosts` are refused, naming the pool and the key, and `Pool::starts_jobs()` is false for it alone (design 1); verify with `cargo test -p sluice-core --lib policy::tests::a_pool_of_hosts_is_named_by_its_signer`, a new test of run-claims' "A pool of hosts is the hosts that sign as its signer"
- [x] 1.5 A pool of hosts that signs as a `github` or `kms` signer, and a pool on GitHub that signs as an `ssh` signer, are refused naming the pool, its kind and its signer's; verify with `cargo test -p sluice-core --lib policy::tests::a_pool_signs_as_its_kinds_signer`, extended
- [x] 1.6 `Rules` holds what each signer of the policy stands for, with `admits` and `may_run_on` (design 2), and `places_of` reads `"hosts"` as holding each pool of hosts (design 3); verify with `cargo test -p sluice-core --lib policy::tests::a_checks_places_admit_a_signer`, a new test over a check with no entry, one on `["hosts"]`, one on `["studio"]`, one on a pool on GitHub, no signer, and check-places' scenario "Every host, and one pool of them"
- [x] 1.7 `reference/configuration.md` names the section `[runs_on]`, gives a pool of hosts under `[pools."<name>"]` with an example, says what `"hosts"` holds, that a pool wants a signer of its own, how `[place]` is read and when to rename it, and to land an entry that moves a check with nothing queued behind it; each link to the section's old anchor in the site follows it; verify with `vale site/src/content/docs/reference/configuration.md`, clear of every warning
- [x] 1.8 The `setting-up-sluice` skill's `SKILL.md` writes `[runs_on]`, and says how to keep a check to a machine set aside for checks; verify with `cargo test -p sluice --test plugin_docs every_policy_key_is_named_in_the_setup_references`, taken to look for `[runs_on]`

## 2. Who takes a run

- [x] 2.1 `may_claim` asks `may_run_on` with the signer this host signs as, so `deneb`, idle and leading, claims no run of a check kept to `studio`, `studio` claims it and the submission lands, and either host may claim a check with no entry; verify with `cargo test -p sluice-conformance --test peers a_check_kept_to_a_pool_of_hosts_runs_on_its_machine_alone`, a new test of check-places' "Two hosts of one system, one in the pool" and "A check with no entry"
- [x] 2.2 `launch_on_pools` and `takeable` ask `may_run_on` for this host and for each live host by the signer of its sign of life, and pass over pools that start no job, so the lead counts no room of a host outside the pool, and a run that may also go to a pool on GitHub goes there after its usual start; verify with `cargo test -p sluice-conformance --test peers a_run_waits_for_a_pool_of_hosts_then_goes_to_the_pool_that_starts_jobs`, a new test of run-claims' "A pool of hosts, then a pool that starts a job"
- [x] 2.3 A run kept to `studio` stays open while `studio` is full and `deneb` idle, and `studio` claims it once it has room; verify with `cargo test -p sluice-conformance --test peers a_run_kept_to_a_full_pool_of_hosts_waits_for_its_machine`, a new test of run-claims' "The pool's machine is full"
- [x] 2.4 With no machine of `studio` live and `deneb` live, the run ends at the branch's `timeout` with no outcome, saying `no host that may take it was live`, the combination not passed and nobody blamed; verify with `cargo test -p sluice-conformance --test peers a_run_kept_to_a_pool_with_no_live_machine_is_not_passed_at_the_time_limit`, a new test of run-claims' "The pool's machine is off"
- [x] 2.5 A submit wakes the first pool that starts jobs, and no job is launched on a pool of hosts listed first; verify with `cargo test -p sluice-conformance --test peers a_pool_of_hosts_listed_first_is_sent_no_job`, a new test of run-claims' "A pool of hosts listed first"
- [x] 2.6 A combination that requires a check with no entry and one kept to `studio`, both on `macos-arm64`, opens two runs; verify with `cargo test -p sluice-core --lib step::tests::a_combination_opens_one_run_per_system_and_place`, extended with check-systems' "A pool of hosts on one system"
- [x] 2.7 `guides/pools.md` gains a section on a pool of hosts, a Mac set aside for checks as its example, saying that sluice starts no job for it and what a check kept to it waits for, and it and `guides/executors-and-systems.md` write `[runs_on]`; verify with `vale site/src/content/docs/guides/pools.md site/src/content/docs/guides/executors-and-systems.md`, clear of every warning
- [x] 2.8 A follow-up run that holds a task its first run reached through a tag is held to that run's places (design 4), so a task of `#gate`, kept to `studio`, runs again on `studio` and never on `deneb`; verify with `cargo test -p sluice-conformance --test peers a_follow_up_is_held_to_the_places_of_the_run_it_follows`, a new test of check-places' "A tag's task run again"

## 3. What the gate counts

- [x] 3.1 `verdict::read` takes the checks the run holds and counts a result only where the places of its task admit its signer (design 4): a pass or a fail signed as `sessions` of a check kept to `studio` is missing, never failed, and the same of a check with no entry counts; verify with `cargo test -p sluice-core --lib verdict::tests::a_result_counts_only_from_a_signer_its_places_admit`, a new test of check-places' "A run another host reported" and "A check with no entry", with a task held by name and one reached through a tag
- [x] 3.2 `why_unproven` gives `no result of its key is signed by a signer its [runs_on] admits` where design 4 places it; verify with `cargo test -p sluice-core --lib verdict::tests::an_unproven_replay_says_why_by_its_key`, extended with run-signing's two scenarios
- [x] 3.3 A key that `sessions` passed on another branch whose policy keeps nothing, replayed on `studio` for a check kept to `studio`, runs again there with no replay, and the submission lands; verify with `cargo test -p sluice-conformance --test peers a_pass_from_outside_the_pool_proves_no_replay`, a new test of check-places' "Another host's pass of the same key"
- [x] 3.4 `unsigned_checks` counts a result only where the places of its task admit its signer, and its why names the signer and `[runs_on]`; verify with `cargo test -p sluice-core --lib step::tests::a_landing_counts_no_pass_from_outside_a_checks_places`, a new test of check-places' "A landing reads the results again"
- [x] 3.5 `reference/state.md` lists the new why among those of `unproven`, in its order; verify with `vale site/src/content/docs/reference/state.md`, clear of every warning

## 4. A worktree's run and the commands

- [x] 4.1 `SessionPlan` carries this host's signer, `held` and `left_out` read it, and a worktree's replays are read with the checks its run holds (design 5): `studio` holds `a:test`, and `deneb` leaves it out with `studio`; verify with `cargo test -p sluice-core --lib session::tests::a_sessions_run_holds_the_checks_its_own_host_may_run`, a new test of check-places' "A check kept to a pool of hosts"
- [x] 4.2 `sluice exec` says `left out: a:test runs only in studio` on `deneb` and runs `a:test` on `studio`; verify with `cargo test -p sluice --test cli exec_leaves_out_a_check_kept_to_a_pool_of_other_hosts`, a new test of exec-checks' "A check kept to a pool of hosts"
- [x] 4.3 `sluice pool check` names each pool of hosts by its signer, says whether the branch trusts it, asks no service for it, and fails where a required check may run only in pools of hosts the branch does not trust; verify with `cargo test -p sluice --test cli pool_check_names_a_pool_of_hosts`, a new test of codebuild-pool's "sluice pool check names a pool of hosts"
- [x] 4.4 `reference/commands.md` writes `[runs_on]`, says `sluice exec` leaves out what may not run on its own host, and gives `sluice pool check`'s lines for a pool of hosts; verify with `vale site/src/content/docs/reference/commands.md`, clear of every warning
- [x] 4.5 The `using-sluice` skill's `references/exec.md` says the same of `sluice exec`; verify with `cargo test -p sluice --test plugin_docs every_command_is_named_in_the_skills`
- [x] 4.6 The Purpose of `openspec/specs/check-places/spec.md` cites `a-policy-lists-where-a-check-may-run@840893b4924b`, its other words unchanged; verify with `moon run root:changes`
