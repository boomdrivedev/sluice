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

## Goals / Non-Goals

**Goals:** one function decides each change of a branch, each branch has its one queue, and the store is the one record.

**Non-Goals:** the later pieces that proposal.md names; the saving of a place's unfinished commits on the remote; a change refused only for a fault that it brings; a host that signs no pass because it cannot confine a check; and the proof on two computers and at GitHub, which comes after the merge. No conversion of an earlier record, no second way beside the first, and no test layer removed or made weaker.

## Decisions

### D1. The function is `sluice-core/src/machine/`, one module for each family of messages

It has the shape of `flume-core/src/machine/`, so that one reader can follow both. It implements `weir_decide::Decide` with a branch as the thing. It uses no seam, no clock and no process, and a lint holds it to that. The time and new ids come with the message. Not taken: a crate of its own, which would split the types of `sluice-core` for a border that the lint already holds.

### D2. weir runs the queues and the acts, and sluice writes none of its own

sluice host opens one `Queues` for each store of a drive. A branch with a remote confirms at the sync, and one with none at the commit.

- A round or a command decides on the branch as it read it, through the function, and its events go to the queue as one message, `Commit`. The queue refuses the message where the branch moved since the read, and the round decides again on what it then finds. So what the round read stands when its events do.
- The id of a request is the id of its last event. A request that is made again finds that event and gets the same answer.
- A fact, such as what an act came to, names no read, so it is never refused for a branch that moved.

### D3. The state is read from the store's events, and from nothing else

The tables hold each branch's state as the function left it, one document for each part of it. The materializer applies an event with the same code that the function decides with. An event that another one overtook is passed over, and stays in the store with why. Bounds come from the generated types of the store's form.

### D4. Readings are made before a turn, with the revision they were made on

A merge, the list of a tree's tasks, the reading of what a change affects and the state of the remote are acts or reads outside the turn. Their answer comes as a message with its revision. A stale one gives "read again", five times at most, as in Flume.

### D5. A bound refuses or makes smaller, and never cuts

The bounds are those of the store's form. Words that a person reads are cut with a count of what is left out. A name is never cut: a branch above 255 characters is refused at the submit. A run with more than 200 results records them in events before its end, which rest on the same claim. A number above the highest that JSON holds exactly is written as that number.

### D6. A branch reads its base's records for the one rule over both

The one such rule is that a take of the base and the branch's own submission to its base never run at once (`a-branchs-submission-to-its-base-and-a-take-into-it-never-run-at-once@ae42972515e6`). Each side reads the other's records:

- **The take.** The following branch's round reads the base's records before it takes the base in. The take waits while the branch is in the base's queue, and also where those records cannot be read.
- **The submission.** A submission to the base reads the takes that the branch holds open, and is refused with their names while there is one.

This departs from the accepted claim `sluice-host-decides-each-branchs-events-in-turn@32835848068d`. By the claim, the base's queue decides such a rule: the other queue asks it and goes on, and between two hosts the ask and the answer are events of the store. The final version 8 of the store has no event for the ask or for the answer. The claim stands, and its part for two branches is later work.

One window is open until then. A take can be written between the read and the write of a submission. It is short on one host. Between two hosts whose copies of the store have not synced, it lasts until they do. The next round of the following branch reads the base's records, and the take waits. No work is lost: the submission lands the head that it names, and the take stays in its branch.

### D7. One table of acts

Each kind of act has its limit and its way to be looked at. That an act begins is an event, and so is its end. What it means for the branch, such as that a landing landed, is a later decision on what the outside holds.

- A push is looked at by the ref: at its start the act did not happen, at or past its goal it did.
- A dispatch, a comment and a check run that were left open end as unknown. The next round looks at the outside, as any round does, and makes a new act where one is still owed.
- A merge changes nothing outside the clone, so it is no act of the record, and is made again.
- The notice to a submitter is no act: its delivery is an event of its own with its key.
- A landing that the forge refused is pushed again each minute, and each push is two events.

### D8. One function says what proves a check

`sluice-core/src/machine/signed.rs` says it for a run's end and for the landing, on what `verdict::read` says of the check's key. A check that fails or is in quarantine is said as that alone. Of the others, one with an unproven pass comes before one whose result does not count. A bundle that cannot be read holds the branch, and blames nobody.

A signed result of a pool lies in the registry, and the event names its bundle by the digest. The lead verifies the whole bundle before it records the result, and keeps the bytes. A landing reads its own disk first, then the registry. A registry that does not answer makes the landing wait, with why. The sign job signs each attempt, since it reads no store, and the lead leaves out a result whose run no longer holds its claim.

### D9. A pass that nothing bears out: the accepted claim stands

`a-pass-no-signed-result-bears-out-blames-its-entry-once-with-why@aab0aa9dc7fd` is accepted, and blames the newest submission for such a pass at its landing. PRF-14 speaks of the results of checks alone. boomdrive-design confirmed both.

### D10. A list that names a pool that is not there

The list is read without that pool, never with a place that it does not name. A check with no place left keeps its run open and blames nobody. The mend then lands by the landing's own reading where that proves the check. Where it does not, no queue can land the mend, and the status says who may push it past the queue and how. Not taken: running the check where the mended tree lists it, since a gate is read from the branch's current revision alone (`a-branchs-gate-is-read-from-its-current-revision`).

### D12. The hand-over's form is one file in this repository

sluice-action reads it at a named commit. The file holds the start's inputs, the artifact's layout, the signed result's name and media type, and what the sign job drops.

### D13. Each event of the store is named for what happened

Version 8 of the store has 55 events, and each says one thing that happened on a branch (`each-thing-that-happens-on-a-branch-is-one-event@3c31686ac9bd`). None holds a list of changes. A decision that changes several things is several events, committed together in a fixed order. A stop can still leave the first of them alone, so each step is decided from the state, and the next lead writes what the log lacks. The function's own `Change` type stays as it is: `machine/log/` writes a decision as events and reads events back as changes, and it is the only place that knows both.

| Of | Events |
|---|---|
| submissions (10) | SubmissionNumberingStarted, WorkSubmitted, WithdrawalRequested, SubmissionWithdrawn, ReorderRequested, ReorderRefused, SubmissionReordered, SubmissionRejected, MergeConflictFound, SubmissionAlreadyLanded |
| combinations (5) | CombinationFormed, CombinationDiscarded, RequiredChecksRemoved, CombinationFailed, SettingsErrorFound |
| runs and results (10) | RunPlanned, ChecksSkipped, RunClaimed, RunDeclined, RunStarted, CheckResultsRecorded, RunFinished, RunLost, RunResultSigned, AgentRunFinished |
| landings (4) | LandingStarted, LandingPushRejected, LandingCancelled, LandingCompleted |
| the branch (10) | BranchProblemFound, BranchProblemFixed, BranchMoved, LandingMissing, MissingLandingRestored, MissingLandingAcceptRequested, MissingLandingAccepted, BranchCreated, BranchArchived, BranchDeleted |
| the lead (1) | LeadAcquired |
| asked checks and calls outside (4) | CheckRequested, CheckRequestDelayed, ExternalCallStarted, ExternalCallFinished |
| previews (6) | PreviewRequested, PreviewDeclined, PreviewStarted, PreviewReady, PreviewStopRequested, PreviewEnded |
| gates and flaky tests (5) | BranchGatesChanged, FlakyTestFound, TestQuarantineRequested, TestQuarantined, TestReleased |

The store is the only record: no file and no ref beside it holds what was decided of a branch. The commits, the lead ref and what a run printed stay where D15 and D17 say, and an event names them.

No event is a sign of life. The live connection says who is connected, through the trait `Connections` of sluice-seams. A store that is not reached gives "not known", and never "nobody". A connect that the cloud refuses gives the cloud's words, and is of the computer, not of a branch.

The published set does not hold these forms yet, so `crates/sluice-events/schemas/` holds version 8 and `schemas-host/` the events of D17 until it does. The two folders go with the pin that has them.

### D14. An old branch moves to `ended/<name>`, with a number where that is taken

The new name keeps the old one readable. The move on the remote is one atomic push that makes the new ref and removes the old one, leased on the old one's revision.

### D15. The lead is an event, and a ref on the remote stops a late push

- A host takes the lead by an event. Then `refs/sluice/lead/<branch>` names it, then it reads the branch, and only then it acts.
- Each landing moves the branch and that ref in one atomic push, so a former lead's late push is refused whole.
- `sluice branch lead` moves the lead between stores that do not sync with each other. What stays behind is named by number only where the old store is on this computer.
- A host that does not lead takes over once the lease passed on its own clock and the branch has something for a lead to do. An outcome that the lead still owes is such a thing.

### D16. A branch with a remote waits for the store's order

A host acts on a decision once the store has ordered it. While one waits, every read shows the branch as it stood before, and `waits` says since when and for what. sluice says once that it waits, and goes on by itself. After a restart in that time, the time is counted from the restart.

### D17. What one computer alone needs stays there

- The store of the host, `sluice_host`, never syncs, and it alone holds paths. Version 1 of `sluice-host-store` gives it six events: SubmitterRecorded, CheckoutReleaseFailed, CheckoutReleased, HostProblemFound, HostProblemFixed and RefWriteRefused. The claims of worktrees stay in it as they are.
- Only `sluice host` writes and reads it. It decides nothing of what is tested or landed, so a write there that fails is said once in `sluice status`, and the branch's work goes on.
- Its tables hold what stands: a problem that is fixed and a checkout that was let go have no row, and a refused write has one for a day. Who made a submission stays, since no event of this store says that its outcome was told. An event that is told again changes nothing.
- A problem's `landed_revision` is that of when it was found. Status reads from git where the branch stands now.
- Since when another host is connected or missed, how many tries met a problem, when a run began to wait for a pool, when a delivery last failed and how far a run's tasks are is held in memory.
- A check's output is kept once, by its digest, on the computer that ran it.
- The words of an event hold no path of a computer: they say `<path>`, and words are compared as they are kept.

### D18. The following branch makes its takes

The round of a branch that follows another reads what its base landed and submits the take to its own queue, with the policy `auto`. It withdraws a take that nothing needs any more. A landing writes in no other branch.

### D19. A name is freed in one push

`sluice branch set-aside` moves the old branch as D14 says. The event stands once the push is known to have ended well. A branch with an open submission, a worktree or a lead is refused, with which of them holds it. The refusal of a taken name gives the command in `error.frees_name`.

### D20. An earlier record is named and never read

sluice host leaves a mark that an earlier sluice refuses, and names the record that it found once. A repository with an open submission does not move to another drive.

### Small choices

- Each combination that a round forms is an event, so a batch of three says three combinations.
- An outcome of a submission that names a drive is delivered by the lead. Any other is delivered by the host that it was made on, whose sessions alone reach whoever asked.
- A failed delivery is tried again after a minute.
- Two clones of a repository on one computer share the queue of a branch with a remote. A branch with no remote has a queue of its own in each clone.
- A repository has in the store the name that the drive registers, whatever its remote is spelled as.
- A submission's head is pushed at the submit only where another computer forms the combinations.
- A status reads the live rows, the last 1,000 lines of the log and the index of the finished submissions. An ask for history reads the rest.
- No command names a promotion policy, so each submission is `auto`.
- The form of a job of a pool that is not on GitHub Actions stays its own unit.

## Risks / Trade-offs

- [A run can be done twice when a lead changes] → accepted: a landing never is.
- [An act that ended while its process stopped can be made again] → a push is looked at first, a comment and a check run are found again by the round, and a job of a pool is asked for by its claim.
- [Hosts with stores that do not sync] → one of them leads, and the others are refused with its name.

## State of the work

| What | State |
|---|---|
| One test program for each crate: the commit and its parent | f956fa4ee, after 3df65d754 |
| The work at 7cbcb0436: merged or carried over | merged |
| Timing of one test program, on the Mac Studio with another run beside it | An edit in sluice-core: 53.5 to 67.5 s before, 29.6 to 36.2 s after, three times each. A whole build: 334 s before, 314 s after, once each. An edit of one test file: 1.3 to 2.4 s before, 2.2 to 4.0 s after. The target folder: 21 GB before, 16 GB after. |
| Beside Flume: the differences and their reasons | both take weir's queues, its writer, its feed and its restart cases. A round of sluice reads much of the outside, so its events come to the queue as one message that is refused where the branch moved; Flume's messages are decided in the queue. A branch with a remote waits for the store's order; no thing of Flume's does. |
| Asks at a settle, counted | on sluice's side alone; Flume's half is Flume's change |
| Withdrawn work can land: open, mended with the new events (D13) | A refused landing that is pushed again, and a landing that a stopped process left, are pushed though a withdrawal was ordered first. The event that starts the push again rests on each submission of the landing, stands before the push, and keeps the words of the refusal. A round first waits, for a limited time, until the store has ordered what this computer wrote; `move_lead` waits so too. The restart gets a test |
| An old number can be given again: open, mended with the new events (D13) | The first number of a new store also follows each submission and outcome that a store on this computer names, read after the first pull. Until then it follows the landings on every branch of the remote |
| Events of a day | Twenty submissions landed one after another on a remote: 283 events, 41 of them signs of life, so 12 for each landing and one or two for the rest. A quiet day with a round each five minutes: 288 events, each a sign of life |
| Counts of the old form, by `rebuild.py` | The queue in Git refs: 6 lines. Two in `earlier.rs` find the record of an earlier sluice, which is named and never read (D20). Four name the copies that a fetch brings of the refs that stay: heads, combinations and the lead. Signs of life and signed runs in Git refs: 0. The queue in files: 3 lines. Two are in `earlier.rs`, and one is the text of the published schema of version 6. Writes of a whole state file: 12, all in `runs.rs`, the small files by which a run and its supervisor speak on one computer, which hold no state of a branch. The two old homes of the queue: 0. The branch that this change starts from has 10, 6, 11, 23 and 58. |

## The points and their tests

Points PRF-25, DEC-10 and DEC-13 and three points of the fourth reader are out of scope, as proposal.md and the non-goals say. "The brief" marks a requirement that comes from the brief or a rule and from no point.

| Requirement | Points | Tests |
|---|---|---|
| **branch-decisions** | | |
| One queue decides each branch | DEC-12, LEAD-01 | sluice-conformance: `a_branch_never_waits_for_the_turn_of_another`, `two_commands_of_one_branch_are_decided_in_turn` |
| One function gives a change or a refusal | the brief | sluice-core: `the_same_state_and_message_give_the_same_decision`, `a_refusal_gives_its_reason_and_no_change` |
| A reading that went stale is made again | the brief | sluice-core: `a_stale_reading_is_asked_for_again`, `five_stale_readings_refuse_the_message` |
| The queue goes on while a decision waits to stand | DEC-11 | sluice-conformance: `a_fallen_event_has_each_message_after_it_decided_again`, `no_answer_or_act_comes_before_its_event_stands` |
| A decision that is too large is made smaller | DEC-06, DEC-07 | sluice-core: `a_landing_past_its_bound_lands_what_fits`, `only_words_a_person_reads_are_cut_with_a_count` |
| A take and a submission to the base never run at once | the claim | sluice-core: `a_take_waits_while_its_branch_is_submitted_to_its_base`, `a_branch_is_refused_at_its_base_while_its_take_is_queued` |
| Submissions keep their order | NUM-10 | sluice-core: `a_submission_under_test_is_not_overtaken`, `a_submission_keeps_its_place_when_its_host_stops` |
| A stop at any moment loses nothing | the brief | sluice-store: `the_restart_cases_hold_on_sluices_function_and_acts` |
| **outside-acts** | | |
| Each act has a begin, an end and a time limit | DEC-14 | sluice-conformance: `an_act_past_its_limit_ends_as_timed_out`, `an_acts_begin_is_recorded_before_it_runs` |
| A merge has no place in the record | the brief | sluice-store: `the_restart_cases_hold_on_sluices_function_and_acts` |
| Each try of an act has an id of its own | the brief | sluice-conformance: `a_push_made_again_has_a_new_id_with_its_own_begin_and_end`, `a_restart_keeps_the_id_of_an_act_with_no_end` |
| An act with no end is looked at before anything is done again | DEC-14, LEAD-13 | sluice-conformance: `a_change_of_lead_goes_event_ref_read_act`, `a_landing_is_never_done_twice` |
| What is owed is read from the record | DEC-15 | sluice-core: `no_owed_outcome_is_dropped_for_a_newer_one`; sluice-conformance: `a_submission_with_an_owed_act_can_be_withdrawn` |
| A push names what it was decided on | RC-01, RC-02 | sluice-conformance: `a_push_carries_the_lease_it_was_decided_on`, `a_push_is_sent_again_only_where_the_remote_never_judged_it` |
| A push with no read answer is settled by the branch | RC-03 | sluice-conformance: `a_push_with_no_read_answer_is_settled_by_reading_the_branch` |
| A landing that the forge refused waits for its submitters | OUT-09 | sluice-conformance: `a_landing_the_forge_refused_waits_with_its_words` |
| A read of the remote that failed is recorded once | RC-04, RC-05 | sluice-conformance: `a_refused_read_is_recorded_once_for_its_cause_and_host`, `a_refused_read_never_records_a_token` |
| **landing-proof** | | |
| The gate is the current revision's | PRF-01 | sluice-core: `a_landing_reads_the_gate_of_the_current_revision` |
| Two things prove a check | PRF-02, PRF-09 | sluice-conformance: `a_verdict_the_state_alone_holds_lands_nothing` |
| The reading counts only from a proven revision | PRF-03, PRF-04 | sluice-core: `the_checks_a_combination_cannot_change_are_read_by_name_and_by_tag`, `a_landing_says_why_each_pass_is_not_signed`; sluice-conformance: `an_uncovered_revision_runs_every_check` |
| A check that no task gives does not pass | PRF-05 | sluice-core: `a_check_no_task_gives_is_never_unaffected` |
| A result proves what it names | PRF-06, PRF-07 | sluice-core: `a_landing_says_why_each_pass_is_not_signed` |
| The reading clears no fail and no unproven replay | PRF-08 | sluice-core: `a_landing_says_why_each_pass_is_not_signed` |
| A landing verifies each signature again | PRF-10, PRF-11 | sluice-store: `a_landing_verifies_each_signature_again`; sluice: `reads_call_no_remote` |
| A result that the gate does not trust is missing | PRF-12, PRF-13 | sluice-core: `an_untrusted_result_is_missing_and_never_a_fail`; sluice-conformance: `a_run_no_listed_host_takes_is_not_passed_at_the_time_limit` |
| Of the results, only a trusted fail blames work | PRF-14 | sluice-core: `only_a_trusted_fail_of_an_affected_check_blames` |
| A result outlives its branch | PRF-15, PRF-16 | sluice-conformance: `a_removed_branchs_results_still_count`; sluice-store: `two_signers_record_at_once` |
| [runs_on] narrows who counts for a check | PRF-20 | sluice-core: `a_landing_counts_no_pass_from_outside_a_checks_places` |
| **submission-end** | | |
| A landed or withdrawn submission is finished | OUT-06 | sluice-core: `a_finished_submission_takes_no_amend_or_withdrawal` |
| A finished submission leaves the live rows | OUT-07 | sluice-store: `a_status_reads_live_and_recent_rows_alone`; sluice-core: `a_finished_submission_keeps_its_subject_in_the_index` |
| A blamed or conflicting submission stays its submitter's | OUT-08 | sluice-core: `a_blamed_submission_can_be_withdrawn_or_replaced` |
| **gate-mend** | | |
| A list that names a pool that is not there blames nobody and stops only its checks | a case to answer | sluice-core: `a_list_reads_without_a_pool_that_is_not_there`, `a_check_with_no_place_left_runs_nowhere_and_blames_nobody` |
| The mend of such a list can land | a case to answer | sluice-conformance: `a_mend_of_a_list_that_names_no_pool_lands`, `a_mend_that_no_queue_can_land_says_the_way_out` |
| A policy that does not parse says the way out | a case to answer | sluice-conformance: `a_policy_that_does_not_parse_names_the_line_and_the_way_out` |
| **telemetry** | | |
| A signal that cannot be sent is said once | a case to answer | sluice: `a_signal_that_cannot_be_sent_is_said_in_one_line` |
| **signer-trust** | | |
| A trust list names whose results count | PRF-17, PRF-18 | sluice-core: `a_landing_says_why_each_pass_is_not_signed`, `signers_with_no_trust_list_trust_nothing` |
| The policy lists each key of a signer | PRF-19 | sluice: `signed_runs_are_read_verified_by_the_listed_key`, `a_statement_verified_with_one_key_is_unverified_with_another` |
| Another host's unsigned result counts for nothing | PRF-21 | sluice-store: `an_unsigned_pass_of_another_computer_counts_for_nothing` |
| Pools that start jobs, and pull requests, need signers and a remote | PRF-22, PRF-23 | sluice-conformance: `pull_requests_and_a_pool_need_no_account`; sluice-core: `a_pull_request_table_on_records_each_host_keeps_refuses_its_branch_alone` |
| A laptop needs no key | PRF-24, the fourth reader | sluice-core: `a_branch_with_no_remote_asks_no_key` |
| **pool-hand-over** | | |
| A run in a pool that starts jobs is two jobs | POOL-14, POOL-15, POOL-24 | sluice-conformance: `a_run_job_gets_its_inputs_in_its_start`, `a_run_job_reads_and_writes_no_record` |
| The run job hands over an artifact of its run | the brief | sluice: `a_run_job_leaves_its_report_and_files_as_one_artifact` |
| The sign job runs nothing of the combination | POOL-16, POOL-18 | sluice: `a_sign_job_runs_no_file_of_the_tree`, `a_sign_job_drops_what_the_run_cannot_bear` |
| The registry holds the signed result | POOL-17 | sluice-conformance: `the_lead_records_a_signed_result_from_the_registry`, `each_attempt_leaves_a_result_of_its_own` |
| A drive with no account names a registry | the brief | sluice-core: `a_pool_with_no_account_and_no_registry_is_refused` |
| Only a whole run is signed | POOL-19, POOL-20 | sluice-conformance: `a_failed_step_voids_the_run`, `a_failed_check_is_signed_as_a_fail` |
| A late signed result is left out by the lead | the brief | sluice-conformance: `s20_a_lapsed_claim_runs_again_elsewhere_and_its_late_report_is_not_written` |
| The lead keeps only a bundle that it verified | the brief | sluice: `a_github_signers_run_counts_only_with_its_own_bundle`, `a_bundle_from_the_signers_workflow_counts` |
| A landing reads the bundle by its digest | the brief | sluice: `a_bundle_is_read_by_its_digest_from_the_policys_registries`, `a_bundle_that_cannot_be_read_is_read_again_at_the_next` |
| A pull request's own run is never signed | POOL-21 | sluice: `init_actions_writes_nothing_that_signs_a_pull_requests_run`, `the_sign_command_takes_a_claimed_run_alone` |
| The repository's own steps are the run job's | POOL-22, POOL-23 | sluice-core: `a_run_job_that_asks_to_write_is_refused`; sluice: `a_repositorys_own_steps_are_the_run_jobs` |
| **pool-choice** | | |
| A host with room comes before a pool | POOL-01, POOL-02, POOL-13 | sluice-conformance: `a_run_waits_the_pools_usual_start_while_the_box_is_full`, `a_run_goes_to_the_pool_at_once_with_no_host_or_no_start` |
| Which run a host may take | POOL-03 | sluice-core: `a_host_takes_only_a_run_that_its_gate_would_count` |
| The start of a pool's job is its claim | POOL-06 | sluice-conformance: `a_pools_run_is_claimed_before_its_job_is_dispatched` |
| How the lead counts room | POOL-09, POOL-10 | sluice-conformance: `a_host_that_declined_counts_for_nothing`, `another_repositorys_runs_leave_less_room_in_a_hosts_sign_of_life` |
| Which pool the lead takes | POOL-11, POOL-12 | sluice-conformance: `the_first_pool_that_can_take_the_run_takes_it`, `a_run_kept_to_pools_goes_to_its_pool_at_once` |
| **owed-deliveries** | | |
| An outcome is owed to its work | OUT-01, OUT-02 | sluice-conformance: `the_next_lead_records_an_owed_delivery` |
| A delivery that fails is tried again | OUT-03 | sluice-conformance: `a_delivery_whose_commit_fails_is_tried_each_minute` |
| A reader takes an outcome once | OUT-04 | sluice-conformance: `an_outcome_sent_twice_has_one_key_and_ends_when_confirmed` |
| What an old store owes stays owed there | OUT-05 | sluice-conformance: `a_moved_branch_leaves_what_is_owed_in_its_old_store` |
| **listener-feed** | | |
| Each connection gives the whole, then each change | READ-13 | sluice-conformance: `a_connection_gives_the_whole_then_each_change`, `an_outcome_comes_after_the_position_given` |
| The subscriber keeps its own position | READ-14, READ-15 | sluice: `sluice_host_keeps_no_position_of_a_subscriber`, `a_quiet_subscription_gives_a_line_every_ten_seconds` |
| **branch-reads** | | |
| A read shows every change before it | READ-01, READ-03 | sluice: `reads_during_a_held_pass_hold_the_change_before_them` |
| A read waits for no pass, run or remote | READ-02, READ-10, READ-12 | sluice: `reads_during_a_held_pass_hold_the_change_before_them`, `a_changes_state_read_asks_no_remote_and_no_forge`, `under_load_a_repository_asks_its_remote_only_for_an_act`, `a_read_with_no_host_starts_none_and_changes_nothing` |
| A fact from outside comes with its age | READ-04 | sluice: `a_read_that_finds_nothing_gives_its_copys_age_and_the_refresh` |
| A host answers from its copy while others are away | READ-05, READ-06, READ-07 | sluice-store: `a_branch_with_a_remote_waits_for_the_cloud_and_says_so_once` |
| A decision not yet ordered reads as waiting | the fourth reader | sluice-conformance: `a_decision_not_yet_ordered_reads_as_waiting` |
| A read that finds no submission gives the age of its copy | a case to answer | sluice: `a_read_that_finds_no_submission_gives_the_age_and_the_refresh` |
| Something that lasts says so every ten seconds | READ-11 | sluice: `a_wait_that_lasts_gives_a_line_every_ten_seconds`, `a_client_bounds_the_wait_for_a_line` |
| A branch that is gone still answers | READ-16 | sluice-conformance: `a_branch_is_removed_only_once_its_work_has_landed_into_another` |
| An ask joins a read in flight | READ-17 | sluice: `an_ask_after_a_change_makes_one_more_call` |
| History is read only when asked for | READ-08, READ-09 | sluice-store: `a_status_reads_live_and_recent_rows_alone`, `only_an_ask_for_history_reads_history` |
| **decision-events** | | |
| The store's events are the one record | REC-01, REC-13 | sluice-store: `one_host_and_several_write_one_form_of_record` |
| Each thing that happens is one event | DEC-01, DEC-02 | sluice-store: `work_lands_event_by_event`; sluice-core: the sequences of `machine/tests/sequences/stops.rs`, which stop the lead after each event |
| A decision stands only on what still holds | REC-02, DEC-03, DEC-05 | sluice-store: `of_two_decisions_from_one_state_one_stands`, `claims_of_two_runs_both_stand` |
| Which events stand at their commit | REC-03 | sluice-store: `an_event_of_a_branch_with_no_remote_stands_at_its_commit` |
| An event never changes and is never lost apart from its disk | REC-04, REC-05, the fourth reader | sluice-store: `an_event_passed_over_stays_with_why` |
| sluice writes only what it decided | REC-08, REC-12 | sluice-store: `a_state_is_worked_out_at_the_read` |
| What one host alone needs stays there | REC-07, REC-10 | sluice-store: `what_one_host_needs_never_reaches_the_drives_store` |
| Where commits and long texts are | REC-09, REC-11 | sluice-store: `a_long_text_is_named_by_digest_and_place` |
| Every list of an event has a bound | DEC-08, DEC-09 | sluice-store: `the_largest_decision_fits_the_stores_limit`, `a_version_it_does_not_know_stops_sluice` |
| A quiet store gains no event | the brief | sluice-store: `a_quiet_day_writes_signs_of_life_alone`, which the switch turns into a day with no event |
| **run-records** | | |
| A run's end is one event | DEC-04, POOL-07 | sluice-conformance: `a_change_of_lead_keeps_a_live_claim`, `s20_a_lapsed_claim_runs_again_elsewhere_and_its_late_report_is_not_written` |
| No check starts before its claim stands | POOL-04, POOL-05 | sluice-store: `a_lead_that_slept_before_its_push_acts_on_nothing`; sluice-conformance: `a_claim_holder_writes_its_own_runs_states` |
| Each host that can take runs shows that it is alive | POOL-08 | sluice-conformance: `a_long_run_keeps_its_claim_while_its_host_shows_it_is_alive`, `a_lead_shows_its_sign_of_life_as_any_claim_holder`; sluice: `a_long_pass_keeps_the_hosts_sign_of_life_on_its_own_clock` |
| **submission-numbers** | | |
| One count for the branches with a remote | NUM-02, NUM-03 | sluice-store: `a_first_number_follows_the_highest_landing`, `two_hosts_never_give_one_number` |
| A branch with no remote counts apart | NUM-04 | sluice-store: `a_branch_with_no_remote_counts_apart` |
| A number is read in the drive that the command names | NUM-05 | sluice-store: `a_repository_moves_only_with_empty_queues` |
| A number on two branches names neither alone | NUM-06, NUM-07, NUM-08 | sluice: `a_number_two_branches_hold_is_refused_naming_both`, `a_submits_answer_gives_the_wait_that_names_its_branch` |
| **failed-check-output** | | |
| The last twenty failed combinations keep their output | NUM-11, NUM-12 | sluice-store: `old_output_is_dropped_past_the_last_twenty_combinations`; sluice-conformance: `a_failed_runs_output_is_kept_beside_each_failed_tests` |
| A failure is read through sluice | READ-18 | sluice-conformance: `a_failed_runs_output_is_kept_beside_each_failed_tests`; sluice-store: `a_long_text_is_named_by_digest_and_place` |
| **branch-lead** | | |
| Each decision of the lead reads the lead | LEAD-02 | sluice-store: `a_lead_that_slept_before_its_push_acts_on_nothing` |
| The lead keeps its branch by an event of its own | LEAD-03 | sluice-conformance: `a_lead_keeps_its_branch_through_a_run_longer_than_the_lease` |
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
| **taken-branch-names** | | |
| A taken name is freed by moving the old branch aside | part N | sluice-conformance: `a_taken_name_moves_the_old_branch_aside` |
| A branch in use is never moved aside | part N | sluice-conformance: `a_branch_in_use_is_never_moved_aside` |
| The refusal of a taken name gives the command | part N | sluice: `a_refused_name_gives_the_command_that_frees_it` |
| **record-start** | | |
| No record is in a ref or a file | REC-06 | sluice-conformance: `refs_sluice_holds_only_its_five_kinds` |
| The old signed runs stay as history | REC-14 | sluice-conformance: `the_old_signed_runs_are_never_read_or_written` |
| The first start finds no earlier state | the brief | sluice: `an_earlier_record_is_named_and_never_read` |
| An older sluice stops at the mark | the brief | sluice-conformance: `an_older_sluice_refuses_at_the_mark`; sluice: `a_fresh_clone_marks_what_its_remote_holds`, `a_remote_that_no_policy_names_keeps_its_record` |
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
| `each-thing-that-happens-on-a-branch-is-one-event@3c31686ac9bd` | `drive-store` |
| `a-ref-on-the-remote-names-a-branchs-lead@0b2ac5d04332` | `branch-lead` |
| `a-branchs-records-are-in-the-store-of-the-drive-that-registers-its-repository@242be8dbd01a` | `decision-events`, `submission-numbers` |
| `sluice-takes-each-landing-into-each-branch-that-follows-its-base@8412dd3852ce` | `landing-takes` |
