# Verify: sluice-pushes-a-head-or-combination-only-when-another-machine-builds-it

Verified 2026-12-12 on `change/sluice-pushes-a-head-or-combination-only-when-another-machine-builds-it`
at `05329d096`, cut from `bolt/sluice-keeps-a-branchs-records-in-its-store`
at `dcf902d41`.

## Verdict

The checks pass and the work holds: every task is done, the change is
valid, and each requirement and scenario of its four delta specs is met
by the work. The change is ready for `openspec archive`.

## The gate

`sluice exec bolt/sluice-keeps-a-branchs-records-in-its-store`, run once
with no command after it: the bolt's gate, `#check-static`, for what the
head touched.

- 4 tasks completed, 4 passed, exit 0; sluice recorded the 4 results
  under their keys for `05329d0`.
- Among them `cli:count`: nextest ran 7 tests, 7 passed, 866 skipped
  (`under_load_a_repository_asks_its_remote_only_for_an_act`,
  `reads_call_no_remote`, `acts_within_a_floor_make_one_call`,
  `refusals_in_a_row_double_the_wait_to_a_minute`,
  `an_ask_in_flight_joins_the_call`,
  `an_ask_fetches_every_branch_and_the_records_in_one_call`,
  `the_remotes_head_is_read_once_an_hour_where_unset`).

## OpenSpec

- `openspec instructions apply --change sluice-pushes-a-head-or-combination-only-when-another-machine-builds-it --json`:
  progress 17 of 17 complete, 0 remaining.
- `openspec validate sluice-pushes-a-head-or-combination-only-when-another-machine-builds-it --strict`:
  `Change 'sluice-pushes-a-head-or-combination-only-when-another-machine-builds-it' is valid`.

## The claims

Task 1.1's two new versions are in Boom and accepted, each citing
`sluice-host-alone-fetches-and-only-when-an-act-asks@8b34f363a28c` as
its cause and this change's design as its origin:

- `a-head-and-a-candidate-are-fetchable-by-every-host-that-can-act-on-them@31f5f6683fe2`,
  accepted in entry 4648.
- `a-submission-reaches-its-outcome-with-its-submitters-host-off@06dcdeb9ed6d`,
  accepted in entry 4648.

## Requirements against the work

Each test named below exists where the tasks say it does.

### remote-heads-and-combinations (added)

| Requirement | Where the work meets it | Proved by |
|---|---|---|
| A submit pushes its head only for another lead | `ops.rs` submit publishes heads only where `Sluice::another_forms` holds (`step.rs`): no push where the records are this host's own (`home.at == HERE`); a push where the records name another lead, or where the signed rules do not accept this host | `the_lead_submits_and_pushes_no_head`, `a_submit_to_a_branch_another_host_leads_pushes_its_head`, `a_host_the_branch_does_not_accept_as_its_lead_pushes_its_head` |
| A host pushes its heads to another lead | `Sluice::execute` publishes the head of each of this host's live submissions; `RemoteRefs::publish_head` pushes only where `refs/sluice-fetched/<remote>/` lacks it, and writes that copy after a push the remote took, so a head is pushed once | `a_host_back_after_another_took_its_branch_pushes_its_head_once`, `a_head_on_the_remote_is_pushed_no_more` |
| A lead waits for a head it cannot fetch | `arrange` ends the chain at a head the host lacks, returning the rest as `unformed`; `derive_states` keeps those queued; `read_beside` skips work it lacks; `Status::waits_for_head` with `words::waits_for_head` | `a_lead_lacking_a_head_lands_what_is_ahead_and_blames_no_one`, `a_lead_forms_a_head_once_it_arrives`, `a_submission_waiting_for_its_head_names_its_host` |
| A combination is pushed only before another machine may run it | `Sluice::offer` pushes a combination under test only where an open, unclaimed run may be taken by another live host (`another_host_takes`); the opening and each lead round call it; `launch_on_pools` publishes before the pool's claim is written | `one_host_alone_pushes_no_head_and_no_combination`, `a_combination_is_pushed_before_its_run_opens_to_another_live_host`, `a_combination_is_pushed_once_another_host_shows_a_sign_of_life`, `a_pools_combination_is_on_the_remote_before_its_dispatch` |
| A host claims only a combination it can fetch | `execute`'s claims filter to combinations the host holds after its ask | `a_host_claims_no_run_of_a_combination_it_cannot_fetch` |
| A forecast leaves out a submission whose head it lacks | `forecast_on` collects `LeftOut { id, host }` and drops it from entries, pins and `after`; `forecast_text` says `left out #<id>: its head is on <host>`; `forecast_json` carries `left_out` | `a_forecast_leaves_out_a_head_another_host_holds`, `a_forecast_names_what_it_left_out` |
| A head or a combination leaves the remote once nothing needs it | `RemoteRefs::unpublish` calls the remote only where the copy holds the ref and clears it after; `unpublish_head`, `unpublish_candidate` and the records' write that finishes a submission go through it | `a_combination_never_pushed_is_removed_with_no_call`, `a_finished_submissions_head_leaves_the_remote_with_its_write` |

### peer-lead (modified)

"A submission goes on without its submitter's host": the head is pushed
where remote-heads-and-combinations says, and a lead's own submission
waits for its host. Proved by `a_submission_one_host_made_lands_by_another`
(submitted from a host the branch does not accept as its lead) and
`the_leads_own_submission_waits_for_its_host`.

### forecast (modified)

- "A forecast takes the round's combinations": `forecast_on` takes a
  formed combination only where `branch.holds` its revision, and forms it
  again otherwise. Proved by `a_missing_head_gives_none`, which asserts
  the forecast formed again equals the one that took it.
- "A forecast with no current reader has the host process read":
  `forecast_onto` fetches nothing when read held, and `Unheld` names only
  a branch; `sluice submit --check` asks a reading afresh once where its
  forecast left something out, then forms again. Proved by
  `a_forecast_lacking_a_head_leaves_it_out_after_a_reading_afresh`, which
  asserts exit 0, the `left out` line, no fetch and one reading afresh.

### remote-records (removed)

"Submitted heads and open combinations are fetchable by every host" is
removed. No code path pushes a head or a combination unconditionally:
the submit's push is gated by `another_forms`, and the opening's by
`offer`.

## The site

`site/src/content/docs/reference/state.md` says when
`refs/sluice/heads/<commit>` and `refs/sluice/combinations/<branch>/<id>`
are on the remote (tasks 3.2, 5.5), and
`site/src/content/docs/reference/commands.md` names `left_out` and the
`left out` line (task 6.2).
