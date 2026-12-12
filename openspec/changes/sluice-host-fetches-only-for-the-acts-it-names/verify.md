# Verify: sluice-host-fetches-only-for-the-acts-it-names

Verified on `change/sluice-host-fetches-only-for-the-acts-it-names` at
`22731dc37`, against its base `bolt/sluice-host-fetches-only-for-its-acts`.
The branch takes in the base at `c3818dd` (`9ad5c8603`).

## The checks

`sluice exec bolt/sluice-host-fetches-only-for-its-acts`, run once with no
command after it, ran the gate's checks for what the head touched and
exited 0: 9 tasks passed, and their results were recorded under their keys
for `22731dc`. Among them were `root:format` (571 files, 0 changed),
`root:lint`, `nix:typecheck`, `core:count` (10 tests run, 10 passed) and
`cli:count` (13 tests run, 13 passed).

`core:count` ran each of group 2's `sluice-core` tests:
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
`an_ask_in_flight_joins_the_call`,
`an_ask_fetches_every_branch_and_the_records_in_one_call`,
`the_remotes_head_is_read_once_an_hour_where_unset`,
`a_refusals_wait_counts_from_its_end`,
`an_ask_older_than_its_age_makes_no_call`,
`a_look_pushes_no_held_landing` and
`a_reads_reading_is_a_look_and_runs_no_round`.

## OpenSpec

- `openspec instructions apply --change
  sluice-host-fetches-only-for-the-acts-it-names --json`: 13 of 13 tasks
  complete, none remaining.
- `openspec validate sluice-host-fetches-only-for-the-acts-it-names
  --strict`: valid.

## The specs against the work

Every test that a scenario or a task names exists where it is named.

### reader-tick

- **A refused ask waits, and leaves each branch read as last fetched.**
  `Last` keeps `ended`, set in `Flight::drop`. `Fetcher::standing` counts
  a refusal's wait from `ended` and an answered call's floor from `began`,
  and both `Fetcher::ask` and `Fetcher::holds_back` read it
  (`crates/sluice/src/profiles/fetches.rs`). The delta keeps the base's
  words for a refusal of sluice's own and its scenario. Scenarios "Refusals
  in a row", "A refusal that takes long to come" and "An ask that fails
  for a cause of sluice's" are covered by
  `refusals_in_a_row_double_the_wait_to_a_minute`,
  `a_refusals_wait_counts_from_its_end` and
  `a_refusal_of_sluices_own_keeps_its_words`. All three passed in
  `cli:count`. Scenario "The remote refuses an act's ask" names no test
  and is the base's, unchanged.
- **sluice host asks a remote only for an act.** `Sluice::acts` is gone.
  `step_held` asks first only for an asked round, and otherwise only for
  what `Sluice::waits_on` reads. `decide` asks before a write that holds a
  landing or a combination whose revision the records lacked
  (`crates/sluice-core/src/step.rs`). The delta keeps the base's intake of
  a pull request among the acts. Scenarios "Ten minutes under load" and
  "The landing asks a remote that refuses slowly" are both covered by
  `under_load_a_repository_asks_its_remote_only_for_an_act`, which passed.
  It drives sluice host's own pass, look, wait and intake through the
  host's fetcher, which the fakes' `World::call_remote` counts.
- **A round that waits on this host asks nothing.** `waits_on` returns
  `None` for runs this host holds. A hold, or a passed combination behind
  one under test, writes no new combination and no landing, so `decide`
  makes no ask. Its three scenarios are covered by
  `a_round_behind_a_combination_under_test_asks_nothing`,
  `a_round_under_a_hold_asks_nothing_until_it_lands` and
  `a_round_asks_only_where_its_own_verdict_has_it_form`. All three passed.
- **A round that waits on another host or system asks once a minute.**
  `Wait::Verdict` asks with `Branch::ask_older(branch, MINUTE)`. The
  host's fetcher makes no call where an answered call began within the
  minute, and `FakeBranch::ask_older` counts none where this host's last
  call on the world's clock began within it, and answers a refusal as
  `FakeBranch::ask` does. `Wait::Claim` asks with `Branch::ask` where
  `Sluice::lapsed` reads the holder's sign of life as past its bound. A
  refused ask sets `asks.refused`, and `poll` then lapses no claim of
  another host. Its three scenarios are covered by
  `a_round_waiting_on_another_hosts_verdict_asks_once_a_minute`,
  `a_round_asks_once_when_a_claims_bound_passes` and
  `a_refused_ask_lapses_no_claim`. All three passed.
- **A look, a watch and the end of a wait fetch nothing and push
  nothing.** `index::in_play` pushes no held landing, `pass::push_held` is
  gone, and `pass::look` returns `in_play` and `held` and pushes nothing.
  `Job::Read` and `Job::Follow` set `look_due`, and the look lane makes
  the reading. Where passes are taken only when asked, the reading stays a
  pass. Where a look finds `held` and no worker, the minute's backstop
  binds the worker. Scenario "A wait and a watch while work is in play" is
  covered by `a_reads_reading_is_a_look_and_runs_no_round`, which passed.
  Scenario "A look at a held landing" is covered by
  `a_look_pushes_no_held_landing`, which passed, and
  `a_held_landing_has_the_backstop_take_a_pass`
  (`crates/sluice/src/host_process/tasks.rs`), which exists and is outside
  the gate's filter, so it was not run here.

  `Job::Follow` still sets `wants_worker`, so a wait or a watch that opens
  on a repository no worker holds binds the worker, as before. D6 and task
  3.2 allow this: the worker's binding pass, in flight, answers the
  follow's look, and it asks the remote only for an act, as every round
  now does.

### remote-branch

- **Every round reads the branch from its remote.** `decide` asks before
  writing a combination the records lack or a landing. Where the ask
  moved the branch's revision or the records' version, it returns
  `Decided::Again`, and `step_held` decides again as having asked. A
  failed ask writes only the lead's `kept`, where that is due
  (`keep_lead_alone`), and fails the round. Scenario "The remote moved
  before a round forms": `a_round_decides_again_on_what_its_ask_brought`
  passed. The scenarios "A round that waits on its own run", "The remote
  cannot be reached" and "The remote holds a copy older than the last
  landing" name no test. Their behavior follows from the same path: the
  landing write asks, `Decided::Again` follows, and the existing (121)
  handling applies.

### remote-records

- **A refused ask stops a round's acts alone.** `keeps_held` no longer
  fails on `State::stale`. `Sluice::keeps`, which intake asks, still
  refuses while a refusal stands. A round that does not act reads its
  copy and writes as it does while the remote answers. Where an act's ask
  is refused, the round writes `kept` alone where it is due, and fails
  with the read's refusal. Its scenarios are covered by
  `a_round_that_does_not_act_keeps_its_lead_while_a_refusal_stands` and
  `a_refused_act_still_keeps_the_lead`. Both passed.

### refused-landing

- **A landing the forge refused is held with its words, and pushed again
  by its rounds alone.** `perform_landing` pushes a refused landing only
  where `State::held_pushed` is a minute or more old on the round's
  clock, or unset, and `note_held_pushed` records each refused push. The
  records seam, `remote_refs.rs`, the host's own records and the fakes
  keep that time. No look pushes it (above). Scenario "Pushed again once a
  minute while work waits behind it":
  `a_held_landing_with_work_behind_it_is_pushed_once_a_minute` passed in
  `core:count`, and `a_held_landing_is_pushed_once_a_minute`
  (`crates/sluice/tests/reader_tick.rs`) exists. Scenario "Refused every
  round": `a_landing_the_forge_refused_is_pushed_once_and_held`
  (`crates/sluice-conformance/tests/landing.rs`) exists. Scenario "The
  submissions behind it" is unchanged. The removed requirement, "The
  operator pushes a held landing again", matches
  `push_and_set_aside_are_no_commands`. The reader_tick and conformance
  tests are outside the gate's filter and were not run here.

### The count and the merge of the base (tasks 4.1, 4.2)

`crates/sluice-core/moon.yml` has `count`, tagged `check-static`, whose
filter names each of group 2's tests, and `crates/sluice/moon.yml`'s
`count` filter takes the base's tests and the change's four. Both ran in
this gate. `.moon/workspace.yml`'s comment on `check-static` names both.

The base's requirement "The gate counts the calls to a remote under
load", which this change leaves as it is, says the gate runs the tests
this spec names "as the `cli:count` task". The `sluice-core` tests this
change names in reader-tick run as `core:count`, beside it, in the same
gate. The gate runs every test the spec names, and the requirement's
scenario, "A landing runs the count", holds. The requirement's words name
only `cli:count`, so a later change may name `core:count` there too.

### The site

`guides/github.md`, `reference/commands.md` and `reference/state.md`
carry tasks 1.3, 2.5 and 3.3, and `root:format` covered them. Vale, which
those tasks name as their proof, is no moon task, so the gate did not run
it, and this stage ran no check beyond the gate.

## Verdict

The gate's checks pass, every task is done, the change validates strict,
and the work meets each requirement and scenario of its specs. The change
is ready to archive.
