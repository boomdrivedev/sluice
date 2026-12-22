# Tasks

Read the proposal, the design and the delta spec first. Each check below
is written as it runs from the place's root in its development shell. Run
each through sluice, as CLAUDE.md's "Running checks" has it. Each is one
test, or the lint of the files its task touches. A test this list names
is new unless its task says otherwise. The tests in
`crates/sluice-conformance/tests/key_hold.rs` use its own `rig`, `signer`
and `settle`, with a task `a:format` tagged `gate` where one is named.

## 1. A failure before a hold

- [x] 1.1 `finish_run` returns the lacking check instead of holding on it, and `poll` opens or joins the hold only where no run of the combination failed on a key the tree bears out (design D1). A run of #1 that fails `a:format` beside `a:test`'s key naming `a/settings` blames #1 for `a:format` alone, tells its session `1:failed`, records nothing under `a:test`'s key, logs no `key_held` line and says no hold in `a:test`'s why; verify with `cargo test -p sluice-conformance --test key_hold a_failure_beside_a_key_the_tree_lacks_is_told_and_holds_nothing`
- [x] 1.2 With #1 breaking `a:format` and #2 behind it, #1 is blamed, #2 is tested again without it, and the branch then holds with #2 alone; verify with `cargo test -p sluice-conformance --test key_hold the_work_behind_a_failure_holds_alone`
- [x] 1.3 A submission that fails its own check while the branch holds on another is blamed, and does not join the hold; verify with `cargo test -p sluice-conformance --test key_hold an_entry_that_fails_while_the_branch_holds_is_blamed`
- [x] 1.4 A run its time limit ended is a failure: its submission is blamed as timed out and the branch does not hold; verify with `cargo test -p sluice-conformance --test key_hold a_run_past_its_time_limit_holds_nothing`
- [x] 1.5 The report of a host that does not lead the branch follows design D1 as `poll` does: a failure beside a lacking key opens no hold, and the lead blames its submission; verify with `cargo test -p sluice-conformance --test key_hold a_failure_another_host_reports_is_told_before_a_hold`
- [x] 1.6 A forged key beside a lacking one is no failure on a key the tree bears out, so the branch holds and nobody is blamed while it does (design D1); verify with `cargo test -p sluice-conformance --test key_hold a_forged_key_beside_one_the_tree_lacks_holds`
- [x] 1.7 A combination behind one that failed opens no hold until that one's entry is blamed (design D1): #1 breaks a check that #2 mends, #1 is blamed, and the branch then holds with #2 alone; verify with `cargo test -p sluice-conformance --test key_hold a_failure_ahead_is_blamed_before_the_work_that_mends_it_holds`

## 2. The notice

- [x] 2.1 `Decided` and `DecidedRecord` gain `Held { check, file }` with the word `held`, each `match` on them takes it, and `notice` gives the delta spec's words for it; verify with `cargo test -p sluice-core --lib notice::tests::a_holds_notice_is_one_line`
- [x] 2.2 `KeyHold` gains `told`, left out where empty and read as empty from a record without it, and `KeyHold` gives an entry's key `<id>:held-<start>` (design D3, D4), which `StoreKey` reads back; verify with `cargo test -p sluice-core --lib records::tests::a_hold_keeps_who_was_told_and_keys_its_notices`
- [x] 2.3 `Line` gives the entries a hold keeps waiting, those it holds and each entry `after` one of them, and `arrange` leaves out by that reading (design D2); verify with `cargo test -p sluice-core --lib line::tests::a_hold_keeps_what_is_queued_after_its_entries`

## 3. Each waiting session is told once

- [x] 3.1 After the chain is arranged, a round queues one outbox item for each kept entry not in `told` and writes it there (design D3). Three submissions held from three sessions are each told once over five more rounds, each notice naming its own submission, the check and the file; verify with `cargo test -p sluice-conformance --test key_hold a_hold_is_told_once_to_each_waiting_session`
- [x] 3.2 A submission that joins a hold is told, and those told before are told nothing more; verify with `cargo test -p sluice-conformance --test key_hold an_entry_that_joins_a_hold_is_told_alone`
- [x] 3.3 A submission queued after a held one is told and not tested; verify with `cargo test -p sluice-conformance --test key_hold an_entry_queued_after_a_held_one_is_told`
- [x] 3.4 A second hold of the same submission, started at a later time, is told once under its own key; verify with `cargo test -p sluice-conformance --test key_hold a_second_hold_is_told_again`
- [x] 3.5 A submission by name that a hold keeps records no delivery and is told to nobody; verify with `cargo test -p sluice-conformance --test key_hold a_held_submission_by_name_is_told_to_no_one`

## 4. The inbox and the operator

- [x] 4.1 `owed_in` takes a waiting submission under the standing hold's key, and `decided_of` reads a `held-` key from its outbox item or that hold alone (design D5), so a notice whose push was refused is collected while the hold stands; verify with `cargo test -p sluice-conformance --test key_hold a_holds_notice_is_collected_while_it_stands`
- [x] 4.2 Once the hold ends and its submission lands, the inbox gives the landing and nothing under the hold's key; verify with `cargo test -p sluice-conformance --test key_hold an_ended_holds_notice_is_handed_over_no_more`
- [x] 4.3 `sluice inbox --json` gives the held submission with `state` `waiting`, the notice, and its `delivery` under the hold's key; verify with `cargo test -p sluice --test cli a_hold_on_a_key_is_given_by_the_inbox`
- [x] 4.4 The round whose write first tells an entry of a hold says the hold once on the host's log, after the write stands (design D6), and no join and no later round says it again; verify with `cargo test -p sluice-conformance --test key_hold a_hold_is_said_once_on_the_hosts_log`
- [ ] 4.5 `reference/commands.md` gains a section on a check that holds a branch, beside "A landing the forge refused": a failure is reported first, who is told and once, what the inbox gives, and what ends the hold; verify with `vale site/src/content/docs/reference/commands.md`, clear of every warning
- [ ] 4.6 `reference/state.md` describes `key_held` with `told`, the `key_held` and `key_hold_ended` lines, the outbox's `held` item and the `<id>:held-<start>` key, and says that a held submission is `waiting`; verify with `vale site/src/content/docs/reference/state.md`, clear of every warning
- [ ] 4.7 The `using-sluice` skill's `references/verdicts.md` says that `waiting` is also a submission a hold keeps, that its notice asks no change of the agent's work, and what ends the hold; verify with `cargo test -p sluice --test plugin_docs every_command_is_named_in_the_skills`, an existing test of the skills' pages, and by reading the page

## 5. A pull request

- [x] 5.1 `queue_shown` and `notify` show a held request's `sluice` check as queued, naming the check and the file and that nobody is blamed, with no comment and no draft mark (design D7); verify with `cargo test -p sluice --lib profiles::github::pulls::tests::a_hold_shows_a_request_waiting`
- [ ] 5.2 `guides/pull-requests.md` lists the check's title for a held request among those it lists; verify with `vale site/src/content/docs/guides/pull-requests.md`, clear of every warning
