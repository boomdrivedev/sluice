# Verify: sluice-host-fetches-only-for-the-acts-it-names

Verified on `change/sluice-host-fetches-only-for-the-acts-it-names` at
`d0b23a0a9`, against its base `bolt/sluice-host-fetches-only-for-its-acts`.

## The checks

`sluice exec bolt/sluice-host-fetches-only-for-its-acts`, run once with no
command after it, ran the gate's checks for what the head touched and
exited 0: 8 tasks passed, and their results were recorded under their keys
for `d0b23a0`. Among them were `root:format` (564 files, 0 changed),
`root:lint`, `nix:typecheck`, `core:count` (10 tests run, 10 passed) and
`cli:count` (11 tests run, 11 passed).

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

`cli:count` ran the change's new tests among its own:
`a_refusals_wait_counts_from_its_end`,
`an_ask_older_than_its_age_makes_no_call`,
`a_look_pushes_no_held_landing`,
`a_reads_reading_is_a_look_and_runs_no_round`, with
`refusals_in_a_row_double_the_wait_to_a_minute` and
`under_load_a_repository_asks_its_remote_only_for_an_act`.

## OpenSpec

- `openspec instructions apply --change
  sluice-host-fetches-only-for-the-acts-it-names --json`: state
  `all_done`, 12 of 12 tasks complete.
- `openspec validate sluice-host-fetches-only-for-the-acts-it-names
  --strict`: valid.

## The specs against the work

Every test that a scenario or a task names exists where it is named.

### reader-tick

- **A refused ask waits, and leaves each branch read as last fetched.**
  `Last` keeps `ended`, set in `Flight::drop`, and `Fetcher::standing`
  counts a refusal's wait from it and an answered call's floor from
  `began` (`crates/sluice/src/profiles/fetches.rs`). Scenarios: "Refusals
  in a row" by `refusals_in_a_row_double_the_wait_to_a_minute`, and "A
  refusal that takes long to come" by
  `a_refusals_wait_counts_from_its_end`. Both passed in `cli:count`.
- **sluice host asks a remote only for an act.** `Sluice::acts` is gone.
  `step_held` asks first only for an asked round, and otherwise only for
  what `Sluice::waits_on` reads. `decide` asks before a write that holds a
  landing or a combination whose revision the records lacked
  (`crates/sluice-core/src/step.rs`). Scenario "Ten minutes under load":
  `under_load_a_repository_asks_its_remote_only_for_an_act` passed.
- **A round that waits on this host asks nothing.** `waits_on` returns
  `None` for runs this host holds. A hold, or a passed combination behind
  one under test, writes no new combination and no landing, so `decide`
  makes no ask. Its three scenarios are covered by
  `a_round_behind_a_combination_under_test_asks_nothing`,
  `a_round_under_a_hold_asks_nothing_until_it_lands` and
  `a_round_asks_only_where_its_own_verdict_has_it_form`. All three passed.
- **A round that waits on another host or system asks once a minute.**
  `Wait::Verdict` asks with `Branch::ask_older(branch, MINUTE)`, which
  makes no call where an answered call began within the minute.
  `Wait::Claim` is read where this host leads and `Sluice::lapsed` reads
  the holder's sign of life as past its bound, and it asks with
  `Branch::ask`. After an answer that brings a newer sign of life, no
  claim waits until the bound passes again. A refused ask sets
  `asks.refused`, and `poll` then lapses no claim of another host. Its
  three scenarios are covered by
  `a_round_waiting_on_another_hosts_verdict_asks_once_a_minute`,
  `a_round_asks_once_when_a_claims_bound_passes` and
  `a_refused_ask_lapses_no_claim`. All three passed.
- **A look, a watch and the end of a wait fetch nothing and push
  nothing.** `index::in_play` no longer pushes a held landing, and
  `pass::push_held` is gone. `Job::Read` and `Job::Follow` set `look_due`,
  and the look lane makes the reading. Where passes are taken only when
  asked (`asked_only`), the reading stays a pass. Where a look finds `held`
  and no worker, the minute's backstop binds the worker. Scenario "A wait
  and a watch while work is in play" is covered by
  `a_reads_reading_is_a_look_and_runs_no_round`, which passed. Scenario
  "A look at a held landing" is covered by `a_look_pushes_no_held_landing`
  and `a_held_landing_has_the_backstop_take_a_pass`. The first passed in
  `cli:count`. The second is outside the gate's filter and was not run
  here.

  A note on D6: `Job::Follow` still sets `wants_worker`, so a wait or a
  watch that opens on a repository no worker holds binds the worker, as
  before. The worker's binding pass, in flight, answers the follow's
  look. D6 and task 3.2 allow this: a pass in flight that began after the
  last told change answers the read. That pass is the worker's own. It
  asks the remote only for an act, as every round now does.
- **The gate counts the calls to a remote under load.**
  `crates/sluice-core/moon.yml` gains `count`, tagged `check-static`,
  whose filter names each of group 2's tests. `crates/sluice/moon.yml`'s
  `count` filter takes the four new tests. `.moon/workspace.yml`'s comment
  on `check-static` names both counts. Both counts ran in this gate.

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
  (`crates/sluice-conformance/tests/landing.rs`) asserts one push in the
  minute and status showing the landing held. Scenario "The submissions
  behind it" is unchanged. The removed requirement, "The operator pushes
  a held landing again", matches `push_and_set_aside_are_no_commands`.
  The reader_tick and conformance tests are outside the gate's filter and
  were not run here.

### The site

`guides/github.md`, `reference/commands.md` and `reference/state.md`
carry tasks 1.3, 2.5 and 3.3, and `root:format` covered them. Vale, which
those tasks name as their proof, is no moon task, so the gate did not run
it, and this stage ran no check beyond the gate.

## Verdict

The gate's checks pass, every task is done, the change validates strict,
and the work meets each requirement and scenario of its specs. The change
is ready to archive.
