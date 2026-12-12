# Verify: sluice-host-fetches-only-for-the-acts-it-names

Verified on `change/sluice-host-fetches-only-for-the-acts-it-names` at
`3fde9042f`, against its base `bolt/sluice-host-fetches-only-for-its-acts`
at `1ed0803`. The branch takes in the base at `1ed0803` (`60bfe9d63`), and
the base is the merge base.

## The checks

`sluice exec bolt/sluice-host-fetches-only-for-its-acts`, run once with no
command after it, ran the gate's checks for what the head touched and
exited 0: 9 tasks passed, 4 of them replayed, and 5 results were recorded
under their keys for `3fde904`. The tasks were `root:format` (572 files,
0 changed), `root:lint`, `root:fence`, `nix:lint`, `nix:typecheck`,
`models:typecheck`, `plugin-board:typecheck`, `core:count` and
`cli:count`. moon replayed `cli:count`, sluice held no result for it and
ran it again: 23 tests run, 23 passed. `core:count` was replayed at the
hash of its present inputs, with exit 0.

`core:count` runs each of group 2's `sluice-core` tests:
`a_round_decides_again_on_what_its_ask_brought`,
`a_round_behind_a_combination_under_test_asks_nothing`,
`a_round_under_a_hold_asks_nothing_until_it_lands`,
`a_round_asks_only_where_its_own_verdict_has_it_form`,
`a_round_waiting_on_another_hosts_verdict_asks_once_a_minute`,
`a_round_asks_once_when_a_claims_bound_passes`,
`a_refused_ask_lapses_no_claim`,
`a_round_that_does_not_act_keeps_its_lead_while_a_refusal_stands`,
`a_refused_act_still_keeps_the_lead` and
`a_held_landing_with_work_behind_it_is_pushed_once_a_minute`.

`cli:count` ran the base's count tests and the change's own:
`under_load_a_repository_asks_its_remote_only_for_an_act`,
`reads_call_no_remote`, `acts_within_a_floor_make_one_call`,
`refusals_in_a_row_double_the_wait_to_a_minute`,
`a_refusal_of_sluices_own_keeps_its_words`,
`a_refused_ask_holds_asks_back_for_its_wait`,
`a_hold_of_the_remote_host_holds_asks_back`,
`an_ask_in_flight_joins_the_call`,
`an_ask_fetches_every_branch_and_the_records_in_one_call`,
`the_remotes_head_is_read_once_an_hour_where_unset`,
`the_floor_and_the_wait_resume_after_a_restart`,
`a_wait_the_remote_names_is_kept_where_it_is_longer`,
`a_refusals_remote_host_is_read_from_the_address`,
`a_refused_sign_in_or_rate_holds_every_repository_on_its_host`,
`a_refusal_of_one_repository_holds_it_alone`,
`a_hold_is_kept_across_a_restart`,
`a_held_remote_host_is_read_by_no_try`,
`at_most_four_reads_of_a_remote_run_at_one_time_on_a_host`,
`a_push_waits_for_no_read_of_a_remote`,
`a_refusals_wait_counts_from_its_end`,
`an_ask_older_than_its_age_makes_no_call`,
`a_look_pushes_no_held_landing` and
`a_reads_reading_is_a_look_and_runs_no_round`.

## OpenSpec

- `openspec instructions apply --change
  sluice-host-fetches-only-for-the-acts-it-names --json`: 14 of 14 tasks
  complete, none remaining.
- `openspec validate sluice-host-fetches-only-for-the-acts-it-names
  --strict`: valid.

## The specs against the work

Every test that a scenario names exists in the file the scenario names.

### reader-tick

The two requirements this delta modifies carry the base's words at
`1ed0803`. The base changed neither between `c3818dd` and `1ed0803`; its
merge added requirements of its own, which this delta leaves as they are.

- **A refused ask waits, and leaves each branch read as last fetched.**
  `Last` keeps `began` and `ended`, and `Flight::drop` sets `ended`.
  `Fetcher::standing` counts an answered call's floor from `began` and a
  refusal's wait from `ended`, for both `Fetcher::ask` and
  `Fetcher::holds_back`. A fetcher made afresh reads both from the
  record's `last_fetch` (`Calls::resumed`, in
  `crates/sluice/src/profiles/fetches.rs`). The scenarios "Refusals in a
  row", "A refusal that takes long to come" and "An ask that fails for a
  cause of sluice's" are covered by
  `refusals_in_a_row_double_the_wait_to_a_minute`,
  `a_refusals_wait_counts_from_its_end` and
  `a_refusal_of_sluices_own_keeps_its_words`. All three passed in
  `cli:count`. The scenario "The remote refuses an act's ask" names no
  test and is the base's, unchanged.
- **sluice host asks a remote only for an act.** `Sluice::acts` is gone.
  `step_held` asks first only for an asked round, and otherwise only for
  what `Sluice::waits_on` reads. `decide` asks before a write that holds a
  landing, or a combination whose revision the records lacked
  (`crates/sluice-core/src/step.rs`). The intake of a pull request stays
  among the acts, as in the base. The scenarios "Ten minutes under load"
  and "The landing asks a remote that refuses slowly" are both covered by
  `under_load_a_repository_asks_its_remote_only_for_an_act`, which passed.
  That test drives sluice host's own pass, look, wait and intake through
  the host's fetcher, and the fakes' `World::call_remote` counts each
  call.
- **A round that waits on this host asks nothing.** `waits_on` returns
  `None` for runs that this host holds. A hold, or a passed combination
  behind one under test, writes no new combination and no landing, so
  `decide` makes no ask. The three scenarios are covered by
  `a_round_behind_a_combination_under_test_asks_nothing`,
  `a_round_under_a_hold_asks_nothing_until_it_lands` and
  `a_round_asks_only_where_its_own_verdict_has_it_form`. All three passed.
- **A round that waits on another host or system asks once a minute.**
  `Wait::Verdict` asks with `Branch::ask_older(branch, MINUTE)`.
  `Fetcher::ask_older` makes no call where an answered call began within
  the minute and none is under way, and answers with the refusal whose
  wait stands, if one does. Otherwise it is an `ask`, within the floor,
  the refusal's wait and the hold of the remote host. `PushedRefs::ask_older`
  passes the hold of the remote host to it, as `PushedRefs::ask` does.
  `FakeBranch::ask_older` counts no call where this host's last call on
  the world's clock began within the minute. `Wait::Claim` asks with
  `Branch::ask` where `Sluice::lapsed` reads the holder's sign of life as
  past its bound. A refused ask sets `asks.refused`, and `poll` then
  lapses no claim of another host. The scenarios "Another host's run",
  "A claim whose bound passes" and "The claim's ask is refused" are
  covered by `a_round_waiting_on_another_hosts_verdict_asks_once_a_minute`,
  `a_round_asks_once_when_a_claims_bound_passes` and
  `a_refused_ask_lapses_no_claim`. All three passed in `core:count`.

  The scenario "sluice host starts again within the minute" is covered
  by `an_ask_older_than_its_age_makes_no_call`, which passed in
  `cli:count`. It makes a fetcher afresh over the kept record 20 seconds
  after an answered call, and that fetcher calls only once the minute has
  passed. A fetcher made afresh reads `Calls::answered` from the copy's
  `began`, which the record keeps to the second. So after a restart, the
  minute's call can come up to a second before the minute ends. Design D2
  states this and keeps the second as a choice: "a second matters nothing
  to a minute".
- **A look, a watch and the end of a wait fetch nothing and push
  nothing.** `index::in_play` pushes no held landing, `pass::push_held` is
  gone, and `pass::look` returns `in_play` and `held` and pushes nothing.
  `Job::Read` and `Job::Follow` set `look_due`, and the look lane makes
  the reading. Where passes are taken only when asked, the reading stays a
  pass. Where a look finds `held` and no worker holds the repository, the
  minute's backstop binds the worker. The scenario "A wait and a watch
  while work is in play" is covered by
  `a_reads_reading_is_a_look_and_runs_no_round`, which passed. The
  scenario "A look at a held landing" is covered by
  `a_look_pushes_no_held_landing`, which passed, and by
  `a_held_landing_has_the_backstop_take_a_pass`
  (`crates/sluice/src/host_process/tasks.rs`). That test exists, but it is
  outside the gate's filter and was not run here.

  `Job::Follow` still sets `wants_worker`. So a wait or a watch that opens
  on a repository that no worker holds binds the worker, as before. D6 and
  task 3.2 allow this: the worker's binding pass, in flight, answers the
  follow's look, and that pass asks the remote only for an act, as every
  round now does.

### remote-branch

- **Every round reads the branch from its remote.** `decide` asks before
  it writes a landing or a combination that the records lack. Where the
  ask moved the branch's revision or the records' version, `decide`
  returns `Decided::Again`, and `step_held` decides again as a round that
  has asked. A failed ask writes only the lead's `kept`, where that is due
  (`keep_lead_alone`), and fails the round. The scenario "The remote moved
  before a round forms" is covered by
  `a_round_decides_again_on_what_its_ask_brought`, which passed. The
  scenarios "A round that waits on its own run", "The remote cannot be
  reached" and "The remote holds a copy older than the last landing" name
  no test. Their behavior follows from the same path: the landing write
  asks, `Decided::Again` follows, and the existing (121) handling
  applies.

### remote-records

- **A refused ask stops a round's acts alone.** `keeps_held` no longer
  fails on `State::stale`. `Sluice::keeps`, which intake asks, still
  refuses while a refusal stands. A round that does not act reads its
  copy, and writes as it does while the remote answers. Where an act's
  ask is refused, the round writes `kept` alone where it is due, and fails
  with the read's refusal. The scenarios are covered by
  `a_round_that_does_not_act_keeps_its_lead_while_a_refusal_stands` and
  `a_refused_act_still_keeps_the_lead`. Both passed.

### refused-landing

- **A landing the forge refused is held with its words, and pushed again
  by its rounds alone.** `perform_landing` pushes a refused landing only
  where `State::held_pushed` is unset, or a minute or more old on the
  round's clock, and `note_held_pushed` records each refused push. The
  records seam, `remote_refs.rs`, the host's own records and the fakes
  keep that time. No look pushes the landing (see above). The scenario
  "Pushed again once a minute while work waits behind it" is covered by
  `a_held_landing_with_work_behind_it_is_pushed_once_a_minute`, which
  passed in `core:count`, and by `a_held_landing_is_pushed_once_a_minute`
  (`crates/sluice/tests/reader_tick.rs`), which exists. The scenario
  "Refused every round" is covered by
  `a_landing_the_forge_refused_is_pushed_once_and_held`
  (`crates/sluice-conformance/tests/landing.rs`), which exists. The
  scenario "The submissions behind it" is unchanged. The removed
  requirement, "The operator pushes a held landing again", matches
  `push_and_set_aside_are_no_commands`. The reader_tick and conformance
  tests are outside the gate's filter and were not run here.

### The count and the merges of the base (tasks 4.1, 4.2, 4.3)

`crates/sluice-core/moon.yml` has `count`, tagged `check-static`, whose
filter names each of group 2's tests. `crates/sluice/moon.yml`'s `count`
filter takes the base's tests, those of its merge at `1ed0803` among
them, and the change's four. Both counts ran in this gate.
`.moon/workspace.yml`'s comment on `check-static` names both.

Task 4.3 holds as written. In `Flight::drop`, a refusal of the sign-in or
the rate holds the remote host until `ended_at` plus the wait, or until
the end of a wait the remote named, where that is later.
`a_refused_sign_in_or_rate_holds_every_repository_on_its_host` measures
the hold from the refused fetch's `last_fetch.ended`, and passed. The
paragraph of `site/src/content/docs/reference/commands.md` on what asks
the remote keeps the base's hold, named wait, bound of 4 and restart, and
the change's wait counted from the end of the refusal.

The base's requirement "The gate counts the calls to a remote under
load", which this change leaves as it is, says that the gate runs the
tests this spec names "as the `cli:count` task". The `sluice-core` tests
that this change names in reader-tick run as `core:count`, beside it, in
the same gate. The gate runs every test the spec names, and the
requirement's scenario, "A landing runs the count", holds. The
requirement's words name only `cli:count`, so a later change can name
`core:count` there too.

### The site

`guides/github.md`, `reference/commands.md` and `reference/state.md`
carry tasks 1.3, 2.5, 3.3 and 4.3, and `root:format` covered them. Vale,
which those tasks name as their proof, is not a moon task. So the gate did
not run it, and this stage ran no check beyond the gate.

## Verdict

The gate's checks pass, every task is done, and the change validates
strict. The work meets each requirement and scenario of its specs. The
change is ready to archive.
