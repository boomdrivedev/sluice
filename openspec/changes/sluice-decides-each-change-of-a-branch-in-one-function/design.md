# Design

## Context

The design stands already, and this page does not repeat it. Paths below begin at `~/Code/boomdrive/trackers/` unless they say otherwise.

| File | What it settles |
|---|---|
| `sluice-fixes/rebuild/one-agent-brief.md` | the parts, how the work goes, what finished means |
| `sluice-fixes/whole-design/shape.md` | the homes of facts, the form of an event, the machine, several computers, no cloud, the switch |
| `sluice-fixes/whole-design/changes.md` | each named change, its fields, what it reads and advances |
| `sluice-fixes/whole-design/rulings.md` | rulings 1 to 20 on what the reviews left open; ruling 8 mends changes.md on numbers |
| `sluice-fixes/whole-design/must-hold.md` | the person's questions |
| `sluice-fixes/whole-design/flume-asks.md` | what the subscription carries |
| `sluice-fixes/whole-design/inventory.md` | the 435 facts of today and their homes |
| `sluice-fixes/rebuild/alike-with-flume.md` | what weir owns, and what both tools do the same way |
| `sluice-fixes/rebuild/cases-the-rebuild-must-answer.md` | the cases of D10, D11 and of `branch-reads` and `telemetry` |
| `invariants/sluice/final/details-for-the-specification.md` | the 143 points of the table below |

Today `crates/sluice-core/src/step.rs` holds a round whole: it locks the branch, recovers, decides and performs. `ops.rs` decides submits, amends and withdrawals apart from it. The seam `State` hides three homes of the record. weir's main has the queues (`weir-resident`) and the types of a decision (`weir-decide`).

## Goals / Non-Goals

**Goals:** the parts A to Z of the brief whole, each of the 143 points but PRF-25 in a requirement with its test, and part V run for real.

**Non-Goals:** the later pieces that proposal.md names. No conversion of an earlier record, no second way beside the first, and no test layer removed or made weaker.

## Decisions

### D1. The function is `sluice-core/src/machine/`, one module for each family of messages

It has the shape of `flume-core/src/machine/`, so that one reader can follow both. It implements `weir_decide::Decide` with a branch as the thing. It uses no seam, no clock and no process, and a lint holds it to that. The time and new ids come with the message. Not taken: a crate of its own, which would split the types of `sluice-core` for a border that the lint already holds.

### D2. weir runs the queues, and sluice writes none of its own

sluice host opens one `Queues` for each store of a drive. A branch with a remote confirms at the sync, and one with none at the commit. What sluice lacks in weir is asked of Flume's agent, the one writer of weir's shared code. Two asks are known: one event that begins several acts, and how the function gets the time and the id of a new act.

### D3. Part A decides over today's records

The function gives the named changes of changes.md from its first day. In part A, one adapter writes them into today's record in one commit. Part E replaces that adapter by the store's events and removes it. So parts A, B and C2 stand with no published form, and the function does not change at part E. The adapter never reaches main.

### D4. Readings are made before a turn, with the revision they were made on

A merge, the list of a tree's tasks, the reading of what a change affects and the state of the remote are acts or reads outside the turn. Their answer comes as a message with its revision. A stale one gives "read again", five times at most, as in Flume.

### D5. A bound refuses or makes smaller, and never cuts

The bounds are those of the schema. Until the form is there, they are constants beside the named changes, and part E takes them from the generated types.

### D6. A rule over a branch and its base is asked of the base's queue

The one such rule today is the turn between a take and the branch's own submission to its base.

### D7. One table of acts

Each kind of act has its limit, what it counts against and how it is looked at: a push by the ref, a dispatch by the run's title, a comment and a check run by the forge's list, a merge by nothing, since it leaves nothing outside the clone and is made again. The limits are those that the calls have today.

### D8. One function says what proves a check

A run's end, a landing, a status and the settings check call it. It takes the results, the gate at the current revision and the reading, and gives for each check: proven, by what; missing, with why; or failed. It holds the points PRF-01 to PRF-16 and PRF-20.

### D9. A pass that nothing bears out: the accepted claim stands

`a-pass-no-signed-result-bears-out-blames-its-entry-once-with-why@aab0aa9dc7fd` is accepted, and blames the newest submission for such a pass at its landing. Point PRF-14 can be read as against it. Where a claim and another document disagree, the claim wins. So the requirement here speaks of the results of checks alone, and `run-signing` keeps its requirement of today. A task asks boomdrive-design whether the claim gets a new version.

### D10. A list that names a pool that is not there

The list is read without that pool, never with a place that it does not name. A check with no place left keeps its run open and blames nobody. The mend then lands by the landing's own reading where that proves the check. Where it does not, no queue can land the mend, and the status says who may push it past the queue and how. Not taken: running the check where the mended tree lists it, since a gate is read from the branch's current revision alone (`a-branchs-gate-is-read-from-its-current-revision`).

### D11. A change is refused only for what it brings: departs from an accepted claim

`a-candidate-whose-tree-gives-no-readable-gate-fails-the-settings-check@61672927766c` fails each candidate that leaves such a fault. The requirement in `gate-mend` departs from it for two faults that the branch's own revision holds already: two patterns that match equally closely, and tasks that the runner cannot list. A blamed author cannot mend what they did not bring. A task proposes the new version, and the code waits until it is accepted.

### D12. The hand-over's form is one file in this repository

sluice-action reads it at a named commit. The file holds the start's inputs, the artifact's layout, the signed result's name and media type, and what the sign job drops.

### D13. The store's new form is taken from a branch until it is published

The cloud's agent writes it on the branch `change/the-store-holds-each-decision-of-sluice-as-one-event` of the cloud's repository. The build names a set that weir makes of a commit of it, by the environment variable `SLUICE_PUBLISHED_SCHEMAS` in an override that is not committed. No copy of a schema is committed.

### D14. An old branch moves to `ended/<name>`, with a number where that is taken

The new name keeps the old one readable. The move on the remote is one atomic push that makes the new ref and removes the old one, leased on the old one's revision.

### D15. The work at 7cbcb0436 is brought in before part A

It conflicts with today's branch in `step.rs`, `ops.rs`, the seams, the fakes and one conformance file. Part A replaces the first two, so its behaviour is brought in first, with its tests, and part A then keeps those tests passing. The build writes here whether it merged or carried it over.

### D16. Old requirements change with the part that replaces them

The new capabilities state the points as they hold at the end. A requirement of today that a part replaces is changed or removed as a delta in that part's group. Not taken: every such delta now. The two pieces of finished work change some of the same specs, and a delta written against today's text would not archive after they come in.

## How the work goes

- Every build and test runs through `sluice exec` as CLAUDE.md says, one at a time, and waits while `uptime` shows a load above 60. Work that a task asks of the Mac Studio goes to boomdrive-ops by one line, with the commit and the command.
- The brief asks for the whole gate at the end of each part. It is not a task, since no task runs the repository's whole checks. Run it once a group is done, and write its commit under "State of the work".
- At the end of each part, tell boomdrive-planner by `crew tell`, with the commit and the counts of `bin/rebuild.py`.
- A test never touches the sluice that runs on the computer, its daemon, its queues or its store. It uses a repository, a home and a daemon of its own, and ends only what it started, by its process id.
- An accepted rule that cannot be kept, a published form that has to change, or something that a person sees that would change goes to boomdrive-design at once, one question at a time with a proposal. Other work goes on meanwhile.

## Risks / Trade-offs

- [The published set comes late] → parts A, B and C2 need none of it, and part E builds against the cloud agent's branch.
- [weir's checked writer comes late] → part E starts with the tables and the reads, and takes the writer by revision.
- [`step.rs` is taken apart while its tests hold it] → each family of messages moves with its tests, and the conformance suite passes after each task.
- [One branch that lives for long] → it takes in its base at each part's end.
- [The trial at GitHub waits on a person] → its script is written as soon as part B stands, and nothing else waits on it.
- [A run can be done twice when a lead changes] → accepted: a landing never is.

## State of the work

The build fills these in, so that another agent can go on from the branch alone.

| What | State |
|---|---|
| One test program for each crate: the commit and its parent | not made |
| The work at 7cbcb0436: merged or carried over | not brought in |
| Beside Flume: the differences and their reasons | not compared |
| Asks at a settle, counted | not counted |
| Counts of the old form, by `rebuild.py` | not counted |
| Runs of the trial | not started |
| Events of a day | not counted |

## The points and their tests

Point PRF-25 and two points of the fourth reader are out of scope, as proposal.md says. "The brief" marks a requirement that comes from the brief or a rule and from no point.

| Requirement | Points | Tests |
|---|---|---|
| **branch-decisions** | | |
| One queue decides each branch | DEC-12, LEAD-01 | sluice-conformance: `a_branch_never_waits_for_the_turn_of_another`, `two_commands_of_one_branch_are_decided_in_turn` |
| One function gives a change or a refusal | the brief | sluice-core: `the_same_state_and_message_give_the_same_decision`, `a_refusal_gives_its_reason_and_no_change` |
| A reading that went stale is made again | the brief | sluice-core: `a_stale_reading_is_asked_for_again`, `five_stale_readings_refuse_the_message` |
| The queue goes on while a decision waits to stand | DEC-11 | sluice-conformance: `a_fallen_event_has_each_message_after_it_decided_again`, `no_answer_or_act_comes_before_its_event_stands` |
| A decision that is too large is made smaller | DEC-06, DEC-07 | sluice-core: `a_landing_past_its_bound_lands_what_fits`, `only_words_a_person_reads_are_cut_with_a_count` |
| The branch it follows decides a rule over both | DEC-13 | sluice-core: `the_followed_branch_decides_a_rule_over_both`, `a_queue_goes_on_while_it_asks_another` |
| Submissions keep their order | NUM-10 | sluice-core: `a_submission_under_test_is_not_overtaken`, `a_submission_keeps_its_place_when_its_host_stops` |
| A stop at any moment loses nothing | the brief | sluice-conformance: `the_restart_cases_hold_on_sluices_function_and_acts` |
| **outside-acts** | | |
| Each act has a begin, an end and a time limit | DEC-14 | sluice-conformance: `an_act_past_its_limit_ends_as_timed_out`, `an_acts_begin_is_recorded_before_it_runs` |
| Each try of an act has an id of its own | the brief | sluice-conformance: `a_push_made_again_has_a_new_id_with_its_own_begin_and_end`, `a_restart_keeps_the_id_of_an_act_with_no_end` |
| An act with no end is looked at before anything is done again | DEC-14, LEAD-13 | sluice-conformance: `a_new_lead_finishes_an_act_with_no_end`, `a_landing_is_never_done_twice` |
| What is owed is read from the record | DEC-15 | sluice-core: `what_is_owed_is_worked_out_from_the_record`, `a_submission_with_an_owed_act_can_be_withdrawn` |
| A push names what it was decided on | RC-01, RC-02 | sluice-conformance: `a_push_carries_the_lease_it_was_decided_on`, `a_push_is_sent_again_only_where_the_remote_never_judged_it` |
| A push with no read answer is settled by the branch | RC-03 | sluice-conformance: `a_push_with_no_read_answer_is_settled_by_reading_the_branch` |
| A landing that the forge refused waits for its submitters | OUT-09 | sluice-conformance: `a_landing_the_forge_refused_waits_with_its_words` |
| A read of the remote that failed is recorded once | RC-04, RC-05 | sluice-conformance: `a_refused_read_is_recorded_once_for_its_cause_and_host`, `a_refused_read_never_records_a_token` |
| **landing-proof** | | |
| The gate is the current revision's | PRF-01 | sluice-core: `a_landing_reads_the_gate_of_the_current_revision` |
| Two things prove a check | PRF-02, PRF-09 | sluice-core: `a_recorded_verdict_alone_proves_no_check` |
| The reading counts only from a proven revision | PRF-03, PRF-04 | sluice-core: `a_reading_counts_only_from_a_covered_revision`, `a_reading_proves_a_tag_only_where_it_names_no_check` |
| A check that no task gives does not pass | PRF-05 | sluice-core: `a_check_that_no_task_gives_never_passes_with_no_result` |
| A result proves what it names | PRF-06, PRF-07 | sluice-core: `a_tag_needs_a_trusted_result_for_each_task_its_runs_named`, `a_task_the_runs_never_named_weighs_nothing` |
| The reading clears no fail and no unproven replay | PRF-08 | sluice-core: `a_reading_clears_no_signed_fail`, `a_reading_clears_no_unproven_replay` |
| A landing verifies each signature again | PRF-10, PRF-11 | sluice-conformance: `a_landing_verifies_each_signature_again`, `a_signature_is_verified_with_no_service` |
| A result that the gate does not trust is missing | PRF-12, PRF-13 | sluice-core: `an_untrusted_result_is_missing_and_never_a_fail`, `a_run_nobody_takes_blames_nobody` |
| Of the results, only a trusted fail blames work | PRF-14 | sluice-core: `only_a_trusted_fail_of_an_affected_check_blames` |
| A result outlives its branch | PRF-15, PRF-16 | sluice-conformance: `a_result_outlives_its_branch`, `two_signers_record_at_once` |
| [runs_on] narrows who counts for a check | PRF-20 | sluice-core: `runs_on_narrows_which_signer_counts` |
| **submission-end** | | |
| A landed or withdrawn submission is finished | OUT-06 | sluice-core: `a_finished_submission_takes_no_amend_or_withdrawal` |
| A finished submission leaves the live rows | OUT-07 | sluice-core: `a_finished_submission_leaves_the_live_rows_once_nothing_names_it` |
| A blamed or conflicting submission stays its submitter's | OUT-08 | sluice-core: `a_blamed_submission_can_be_withdrawn_or_replaced` |
| **gate-mend** | | |
| A list that names a pool that is not there blames nobody and stops only its checks | a case to answer | sluice-core: `a_list_reads_without_a_pool_that_is_not_there`, `a_check_with_no_place_left_runs_nowhere_and_blames_nobody` |
| The mend of such a list can land | a case to answer | sluice-conformance: `a_mend_of_a_list_that_names_no_pool_lands`, `a_mend_that_no_queue_can_land_says_the_way_out` |
| A change is refused only for a fault that it brings | a case to answer | sluice-core: `a_fault_the_branch_holds_blames_no_change`, `a_fault_the_change_brings_refuses_it` |
| A policy that does not parse says the way out | a case to answer | sluice-conformance: `a_policy_that_does_not_parse_names_the_line_and_the_way_out` |
| **telemetry** | | |
| A signal that cannot be sent is said once | a case to answer | sluice: `a_signal_that_cannot_be_sent_is_said_in_one_line` |
| **signer-trust** | | |
| A trust list names whose results count | PRF-17, PRF-18 | sluice-core: `a_trust_list_names_whose_results_count`, `signers_with_no_trust_list_trust_nothing` |
| A key is held for a signer in two ways | PRF-19 | sluice-core: `a_signers_name_proves_nothing`, `a_pools_key_is_read_from_the_ledgers_copy` |
| Another host's unsigned result counts for nothing | PRF-21 | sluice-core: `another_hosts_unsigned_result_counts_for_nothing` |
| Pools that start jobs, and pull requests, need signers and a remote | PRF-22, PRF-23 | sluice-conformance: `pull_requests_and_a_pool_need_no_account`, `a_pull_request_table_with_no_signers_is_refused_alone` |
| A laptop needs no key | PRF-24, the fourth reader | sluice-core: `a_branch_with_no_remote_asks_no_key` |
| A host that cannot confine a check signs no pass | the fourth reader | sluice-core: `a_host_that_cannot_confine_signs_no_pass` |
| **pool-hand-over** | | |
| A run in a pool that starts jobs is two jobs | POOL-14, POOL-15, POOL-24 | sluice-conformance: `a_run_job_gets_its_inputs_in_its_start`, `a_run_job_reads_and_writes_no_record` |
| The run job hands over an artifact of its run | the brief | sluice: `a_run_job_leaves_its_report_and_files_as_one_artifact` |
| The sign job runs nothing of the combination | POOL-16, POOL-18 | sluice: `a_sign_job_runs_no_file_of_the_tree`, `a_sign_job_drops_what_the_run_cannot_bear` |
| The registry holds the signed result | POOL-17 | sluice-conformance: `the_lead_records_a_signed_result_from_the_registry`, `each_attempt_leaves_a_result_of_its_own` |
| A drive with no account names a registry | the brief | sluice-core: `a_pool_with_no_account_and_no_registry_is_refused` |
| Only a whole run is signed | POOL-19, POOL-20 | sluice-conformance: `a_failed_step_voids_the_run`, `a_failed_check_is_signed_as_a_fail` |
| A sign job whose combination is decided signs nothing | the brief | sluice: `a_sign_job_of_a_decided_combination_says_so_and_does_not_fail` |
| A pull request's own run is never signed | POOL-21 | sluice: `init_actions_writes_nothing_that_signs_a_pull_requests_run`, `the_sign_command_takes_a_claimed_run_alone` |
| The repository's own steps are the run job's | POOL-22, POOL-23 | sluice-core: `a_run_job_that_asks_to_write_is_refused`; sluice: `a_repositorys_own_steps_are_the_run_jobs` |
| **pool-choice** | | |
| A host with room comes before a pool | POOL-01, POOL-02, POOL-13 | sluice-core: `a_run_waits_a_pools_usual_start_for_a_host`, `the_pool_takes_what_no_host_can` |
| Which run a host may take | POOL-03 | sluice-core: `a_host_takes_only_a_run_that_its_gate_would_count` |
| The start of a pool's job is its claim | POOL-06 | sluice-core: `a_pools_job_start_is_its_claim` |
| How the lead counts room | POOL-09, POOL-10 | sluice-core: `a_host_that_declined_counts_for_nothing`, `a_pool_that_can_grow_counts_as_room_for_its_usual_start` |
| Which pool the lead takes | POOL-11, POOL-12 | sluice-core: `the_first_pool_that_can_take_the_run_takes_it`, `a_run_for_pools_alone_waits_for_no_host` |
| **owed-deliveries** | | |
| An outcome is owed to its work | OUT-01, OUT-02 | sluice-conformance: `the_next_lead_records_an_owed_delivery` |
| A delivery that fails is tried again | OUT-03 | sluice-conformance: `a_delivery_whose_commit_fails_is_tried_each_minute` |
| A reader takes an outcome once | OUT-04 | sluice-conformance: `an_outcome_sent_twice_has_one_key_and_ends_when_confirmed` |
| What an old store owes stays owed there | OUT-05 | sluice-conformance: `a_moved_branch_leaves_what_is_owed_in_its_old_store` |
| **listener-feed** | | |
| Each connection gives the whole, then each change | READ-13 | sluice-conformance: `a_connection_gives_the_whole_then_each_change`, `an_outcome_comes_after_the_position_given` |
| The subscriber keeps its own position | READ-14, READ-15 | sluice-conformance: `sluice_host_keeps_no_position_of_a_subscriber`, `a_quiet_subscriber_asks_nothing` |
| **branch-reads** | | |
| A read shows every change before it | READ-01, READ-03 | sluice-conformance: `a_read_holds_the_askers_own_last_change` |
| A read waits for no pass, run or remote | READ-02, READ-10, READ-12 | sluice-conformance: `a_read_waits_for_no_pass_run_or_remote`, `a_wait_fetches_nothing`; sluice: `a_read_that_finds_no_sluice_host_starts_none` |
| A fact from outside comes with its age | READ-04 | sluice-conformance: `a_fact_from_outside_comes_with_its_age` |
| A host answers from its copy while others are away | READ-05, READ-06, READ-07 | sluice-conformance: `a_host_answers_from_its_copy_with_the_cloud_away` |
| A decision not yet ordered reads as waiting | the fourth reader | sluice-conformance: `a_decision_not_yet_ordered_reads_as_waiting` |
| A read that finds no submission gives the age of its copy | a case to answer | sluice: `a_read_that_finds_no_submission_gives_the_age_and_the_refresh` |
| Something that lasts says so every ten seconds | READ-11 | sluice: `a_wait_that_lasts_gives_a_line_every_ten_seconds`, `a_client_bounds_the_wait_for_a_line` |
| A branch that is gone still answers | READ-16 | sluice-conformance: `a_branch_that_is_gone_still_answers` |
| An ask joins a read in flight | READ-17 | sluice-conformance: `an_ask_after_a_change_waits_for_a_later_read` |
| History is read only when asked for | READ-08, READ-09 | sluice-store: `a_status_reads_live_and_recent_rows_alone`, `only_an_ask_for_history_reads_history` |
| **decision-events** | | |
| The store's events are the one record | REC-01, REC-13 | sluice-store: `one_host_and_several_write_one_form_of_record` |
| One event holds a whole decision | DEC-01, DEC-02 | sluice-core: `a_decision_is_one_event_with_what_it_read` |
| A decision stands only on what still holds | REC-02, DEC-03, DEC-05 | sluice-store: `of_two_decisions_from_one_state_one_stands`, `claims_of_two_runs_both_stand` |
| Which events stand at their commit | REC-03 | sluice-store: `an_event_of_a_branch_with_no_remote_stands_at_its_commit` |
| An event never changes and is never lost apart from its disk | REC-04, REC-05, the fourth reader | sluice-store: `an_event_passed_over_stays_with_why` |
| sluice writes only what it decided | REC-08, REC-12 | sluice-store: `a_state_is_worked_out_at_the_read` |
| What one host alone needs stays there | REC-07, REC-10 | sluice-store: `what_one_host_needs_never_reaches_the_drives_store` |
| Where commits and long texts are | REC-09, REC-11 | sluice-store: `a_long_text_is_named_by_digest_and_place` |
| Every list of an event has a bound | DEC-08, DEC-09 | sluice-store: `the_largest_decision_fits_the_stores_limit`, `a_version_it_does_not_know_stops_sluice` |
| A person's ask is an event of its own | DEC-10 | sluice-store: `an_ask_on_the_page_is_decided_by_the_queue` |
| The decisions of a day are counted | the brief | sluice-store: `a_quiet_day_writes_signs_of_life_alone` |
| **run-records** | | |
| A run's end is one event | DEC-04, POOL-07 | sluice-store: `a_runs_end_reads_its_claim_alone`, `no_result_stands_under_a_lapsed_claim` |
| No check starts before its claim stands | POOL-04, POOL-05 | sluice-conformance: `no_check_starts_before_its_claim_stands`, `a_claiming_host_writes_its_runs_state` |
| Each host that can take runs shows that it is alive | POOL-08 | sluice-conformance: `an_idle_host_writes_its_sign_of_life_with_its_room` |
| **submission-numbers** | | |
| One count for the branches with a remote | NUM-02, NUM-03 | sluice-store: `a_first_number_follows_the_highest_landing`, `two_hosts_never_give_one_number` |
| A branch with no remote counts apart | NUM-04 | sluice-store: `a_branch_with_no_remote_counts_apart` |
| A number is read in the drive that the command names | NUM-05 | sluice-conformance: `a_number_is_read_in_the_named_drive_alone` |
| A number on two branches names neither alone | NUM-06, NUM-07, NUM-08 | sluice-conformance: `a_number_on_two_branches_is_refused_with_both`, `a_submits_answer_gives_the_wait_with_its_branch` |
| **failed-check-output** | | |
| The last twenty failed combinations keep their output | NUM-11, NUM-12 | sluice-conformance: `the_last_twenty_failed_combinations_keep_their_output`, `a_failed_check_is_named_with_its_output` |
| A failure is read through sluice | READ-18 | sluice-conformance: `a_failures_output_is_read_through_sluice` |
| **branch-lead** | | |
| Each decision of the lead reads the lead | LEAD-02 | sluice-store: `a_former_leads_decision_does_not_stand` |
| The lead keeps its branch by an event of its own | LEAD-03 | sluice-conformance: `a_lead_keeps_its_branch_once_a_lease` |
| How another host takes the lead | LEAD-04, LEAD-05 | sluice-conformance: `the_lease_is_measured_on_the_takers_clock`, `a_host_the_branch_does_not_accept_never_leads` |
| A ref on the remote names the lead | LEAD-06, LEAD-07 | sluice-conformance: `a_change_of_lead_goes_event_ref_read_act`, `a_removed_branch_leaves_no_lead_ref` |
| A landing moves the branch and the lead ref together | LEAD-08, LEAD-09 | sluice-conformance: `a_late_push_of_a_former_lead_is_refused_whole`, `a_push_refused_at_the_lead_ref_blames_nobody` |
| Another store refuses and names the holder | LEAD-10, the fourth reader | sluice-conformance: `another_store_is_refused_and_told_who_leads`; sluice: `a_move_of_the_lead_names_what_stays_behind` |
| With the cloud away | LEAD-11, LEAD-12 | sluice-conformance: `a_branch_with_a_remote_waits_for_the_cloud_and_says_so_once`, `a_branch_with_no_remote_lands_with_the_cloud_away` |
| **landing-takes** | | |
| The following branch's lead makes the take | TAKE-01, TAKE-02 | sluice-conformance: `a_take_is_made_by_the_following_branchs_lead`, `a_take_waits_for_a_host_its_branch_accepts` |
| A take goes through its own branch's queue | TAKE-03, the fourth reader | sluice-conformance: `a_take_uses_the_commits_in_the_clone` |
| A take that fails is its branch's own work | TAKE-04 | sluice-conformance: `a_take_that_fails_is_its_branchs_own_work` |
| The calls of a landing with takes are bounded | RC-06, RC-07, RC-08, RC-09 | sluice-conformance: `a_landing_with_takes_makes_only_the_calls_it_needs` |
| **saved-commits** | | |
| flume asks, and sluice host pushes | part H | sluice-conformance: `a_saved_commit_goes_under_its_launch_and_lease`, `a_saved_commit_moves_no_branch` |
| sluice host fetches one saved commit | part H | sluice-conformance: `one_saved_commit_is_fetched_alone`, `a_saved_commit_that_is_gone_is_said_apart` |
| Saved commits go once their work has ended | part H | sluice-conformance: `any_host_removes_the_saved_commits_of_ended_work` |
| **taken-branch-names** | | |
| A taken name is freed by moving the old branch aside | part N | sluice-conformance: `a_taken_name_moves_the_old_branch_aside` |
| A branch in use is never moved aside | part N | sluice-conformance: `a_branch_in_use_is_never_moved_aside` |
| The refusal of a taken name gives the command | part N | sluice: `a_refused_name_gives_the_command_that_frees_it` |
| **record-start** | | |
| No record is in a ref or a file | REC-06 | sluice-conformance: `refs_sluice_holds_only_its_five_kinds` |
| The old signed runs stay as history | REC-14 | sluice-conformance: `the_old_signed_runs_are_never_read_or_written` |
| The first start finds no earlier state | the brief | sluice: `an_earlier_record_is_named_and_never_read` |
| An older sluice stops at the mark | the brief | sluice-conformance: `an_older_sluice_refuses_at_the_mark` |
| A repository moves drives only with empty queues | NUM-01, NUM-09 | sluice-conformance: `a_repository_moves_only_with_empty_queues`, `a_wait_on_a_number_of_another_drive_says_so` |

## The accepted rules

| Rule | Where it is kept |
|---|---|
| `each-branchs-queue-is-a-state-machine-built-from-its-events@5dd71e94416f` | `branch-decisions` |
| `one-lead-advances-a-branch-at-a-time@49c042012573` | `branch-lead` |
| `each-required-check-of-a-landing-is-satisfied-by-trusted-results@58d621bb6377` | `landing-proof` |
| `a-run-counts-only-through-a-signer-the-gate-trusts@0a385e899361` | `signer-trust` |
| `a-run-is-taken-only-by-its-system-and-a-listed-key@5f0f60b45b6c` | `signer-trust`, `pool-choice` |
| `a-decision-stands-only-if-nothing-that-it-read-has-changed@9321e3199972` | `decision-events` |
| `sluice-acts-on-no-decision-that-the-store-can-still-pass-over@ce43a7472fa2` | `branch-decisions` |
| `what-an-event-of-sluices-store-says-never-changes@53d03144f634` | `decision-events` |
| `a-branchs-records-are-events-in-sluices-store@863b834af166` | `decision-events` |
| `a-check-never-reaches-a-credential-of-its-host@5f51beec0f93` | its own piece; the pool's half in `pool-hand-over` |
| `a-crash-a-restart-or-a-new-lead-drops-nothing-that-the-store-recorded@0526831bc14f` | `branch-decisions`, `outside-acts` |
| `sluice-needs-no-key-account-or-network-to-land-on-a-branch-with-no-remote@b0952948c130` | `signer-trust`, `branch-lead` |
| `a-repository-moves-to-another-drive-only-with-empty-queues@4d604cbacd3e` | `record-start` |
| `each-decision-of-a-branch-is-one-event@034eacc11e84` | `decision-events` |
| `a-ref-on-the-remote-names-a-branchs-lead@0b2ac5d04332` | `branch-lead` |
| `a-branchs-records-are-in-the-store-of-the-drive-that-registers-its-repository@242be8dbd01a` | `decision-events`, `submission-numbers` |
| `sluice-takes-each-landing-into-each-branch-that-follows-its-base@8412dd3852ce` | `landing-takes` |
