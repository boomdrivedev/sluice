# Verify: sluice-takes-each-landing-into-each-following-branch

Verified on `change/sluice-takes-each-landing-into-each-following-branch`
at `3f0263def`, against its base
`bolt/sluice-takes-each-landing-into-following-branches` at `eb7444615`.

**Verdict: the checks pass and the work holds the change.** The change is
ready to archive.

## The gate's checks

`sluice exec bolt/sluice-takes-each-landing-into-following-branches`,
run once, with no command after it, ran the checks that the branch's
changes since `eb7444615` affect. It ended `passed: 6 tasks` and
recorded six results for `3f0263d`:

| Task | Outcome |
|---|---|
| `root:format` | passed |
| `root:lint` | passed |
| `root:fence` | passed |
| `nix:typecheck` | passed |
| `core:count` | passed: 12 of 12, with `a_landing_with_takes_on_asks_only_for_itself` and `a_take_whose_lease_is_refused_asks_once` |
| `cli:count` | passed: 29 of 29, with `under_load_a_repository_asks_its_remote_only_for_an_act` |

`root:licenses` was not one of the affected checks: the branch changes
no dependency. This stage ran no other suite. The unit and CLI tests
that the tasks name, other than the counts, were not run again here.
They are judged from the code below.

## OpenSpec

- `openspec instructions apply --change sluice-takes-each-landing-into-each-following-branch --json`:
  `state` is `all_done`, with 29 of 29 tasks complete.
- `openspec validate sluice-takes-each-landing-into-each-following-branch --strict`:
  `Change 'sluice-takes-each-landing-into-each-following-branch' is valid`.

## Requirements and scenarios

Each requirement of `specs/following-branches/spec.md` and where the
work meets it.

**A branch sluice makes from another follows it.** `make_branch`
(`crates/sluice-core/src/branches.rs`) writes `made_from` in the write
that sets `landed`. The status gives `follows` from `takes::followed`
(`ops.rs`, `status_json` in `crates/sluice/src/lib.rs`).
- A bolt made from main follows main: `a_branch_made_from_another_follows_it` (`crates/sluice/tests/cli.rs`).
- A branch sluice never made follows nothing: the same test, with `main`.
- Made again from another base: `a_branch_made_from_another_records_it` (`branches.rs`). It reads `made_from` `release` after a removal, and `follows` comes from `made_from`.

**A branch's policy can say it follows no base.** `RulesForm.follow_base`
is an `Option<bool>`, and `Rules.follow_base` defaults to `true`
(`policy.rs`).
- A bolt whose policy opts out: `bolt/y` in `the_branches_that_follow_a_base_are_listed` (`takes.rs`), the CLI test's last status, and the opted-out run in `a_landing_with_takes_on_asks_only_for_itself`.
- A wrong type is refused: `a_follow_base_that_is_no_boolean_is_refused` names `follow_base` and `line 4`.

**Each landing on a base is taken into each branch that follows it.**
`perform_landing` (`step.rs`) lists `following(branch, &intent.to)`.
`write_take` records `from.agent`, `from.worktree` and `from.head` as
the base, `from.host` as this host, and the head as the landing's
revision.
- Taken into a bolt, and into two bolts: `a_landing_is_taken_into_each_branch_that_follows_its_base` and `a_take_is_written_as_a_submission_by_name_of_the_base`.
- A removed branch takes nothing: `bolt/w` in both listing and landing tests.

**A take is owed until it is written.** `owed_takes` is written in the
`update` that confirms the landing. `write_owed_takes` runs after it,
and again in `step_held` before `decide`. `holds_take` keeps a second
write from making a second take. `in_play` and `has_work` count owed
takes as work.
- A round that stopped before its take: `a_take_owed_by_a_round_that_stopped_is_written_once`.

**A take asks no remote.** `write_take` reads only what the host holds.
`decide`'s `acts` and `perform_landing` skip the ask for a combination
or landing of takes alone (`takes_alone`).
- Formed and landed with no ask: `a_round_forms_a_take_with_no_ask` and `a_take_lands_with_one_push_and_no_ask` (one move, leased on the revision it was formed on).

**A take whose lease is refused asks once and forms again.** In the
`Moved::Elsewhere` arm, a landing of takes alone asks once after its
submissions go back in the queue.
- A person pushed to the bolt: `a_take_whose_lease_is_refused_asks_once`, which `core:count` ran.

**A take goes through its branch's own queue and gate.** A take is an
ordinary queued submission on the following branch. Its gate is read by
`self.gate(branch, &tip)`. `Line::push_outcome` and `delivery_of`
deliver nothing of a submission by name.
- The bolt's own gate judges the take: `a_take_is_judged_by_its_branchs_gate`.

**A branch holds one take under test and one waiting.** `write_take`
withdraws each waiting take that no combination holds `by`
`resubmission`. `arrange` leaves out a take behind another take of the
base.
- A third landing replaces the waiting take, and the waiting take is formed once the one ahead leaves: `a_take_waits_behind_the_take_under_test`, with `a_new_take_replaces_the_waiting_one` in `takes.rs`.

**No take is made into a branch its base already holds.** `takes_in`
takes only where the base's new revision does not contain the branch's
`landed`.
- A bolt that landed into main, and a bolt with no landing of its own: `no_take_is_made_into_a_branch_its_base_holds`, with `remove_branch` deleting the bolt.

**A take waits while its branch is submitted to its base.** `takes_wait`
reads the base's records as the host holds them for a submission not
out whose `from.worktree`, the session's branch, is the following
branch. `withdraw_landed_takes`, and `withdraw_held_takes` for a branch
another step held, withdraw `by` `landing`.
- The bolt lands into main while its take waits: `a_take_waits_while_its_branch_is_submitted_to_its_base`, with and without the bolt's lock held.
- The bolt is blamed on main: `a_take_is_formed_once_its_branch_is_blamed_on_its_base`.

**A take's outcome is its branch's own work.**
- A take that conflicts: `a_take_that_conflicts_is_its_branchs_own_work` checks the status as `conflict` on `src/lib.rs`, no `delivery`, and an inbox with `outcomes` `[]`.

**A take's runs are under the host's bound.**
- A take at the host's bound: `a_takes_run_waits_for_room_at_the_hosts_bound`.

**The gate counts a landing's remote calls with takes on.** `core:count`'s
filter names both new tests, and `cli:count`'s comment names the
following branch (`crates/sluice-core/moon.yml`, `crates/sluice/moon.yml`).
- Three following branches: `a_landing_with_takes_on_asks_only_for_itself` (only the landing's own asks, and four moves), which passed in the gate.
- One refused lease: `a_take_whose_lease_is_refused_asks_once`, on one bolt, as design decision 8 sets it. It passed in the gate.
- Under load: `under_load_a_repository_asks_its_remote_only_for_an_act` holds `bolt/x` and asserts that its take calls nothing beyond the landing's. It passed in the gate.

## Documentation and Boom

- The site documents `follow_base` (`reference/configuration.md`), the take, its waits, its lease and its outcomes (`reference/commands.md`), and `made_from` and `owed_takes` (`reference/state.md`). `setting-up-sluice` names `follow_base` among the rules per branch.
- Task 5.1: the decision `sluice-takes-each-landing-into-each-branch-that-follows-its-base@19c074ecf19a` is accepted. Its five new versions are proposed, bind sluice and name it as source and cause: `a-branch-sluice-makes-from-another-follows-it@6efbc0f8c142`, `a-take-is-a-submission-by-name-of-the-base@c928e53df42a`, `a-landing-owes-its-takes-until-each-is-written@a0212bf91959`, `no-take-is-made-into-a-branch-its-base-holds@bc5df15adf5c` and `a-take-waits-while-its-branch-is-in-its-bases-queue@5b84ca178d4d`. They wait on the person's `boom accept --cause sluice-takes-each-landing-into-each-branch-that-follows-its-base@19c074ecf19a`.
