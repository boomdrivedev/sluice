# key-hold Specification

## Purpose
A branch held on a check whose key names a file the combination's tree does not hold: no submission is blamed and nothing is recorded under the key. The held submissions stay queued, work not yet tried is tested, and the hold ends at the first revision of the branch that changes the check's inputs.

## Requirements

### Requirement: A key naming a file the tree does not hold blames no one and holds the branch

Where a check's key names a file the combination's tree does not hold,
nothing SHALL be recorded under the key and no submission SHALL be
blamed for it. Where no check of its run failed on files the combination
has, the branch SHALL hold on the check, the file named, its records
keeping the hold as `key_held` and its log one `key_held` line. The
combination's submissions SHALL stay queued, waiting, and SHALL NOT be
run again while it holds (C.6, 17, 20).

#### Scenario: A file the tree does not hold

- **WHEN** a signed run of #1 reports `a:test` under a key that names
  `a/settings`, which the tree does not hold
- **THEN** #1 is waiting and blamed for nothing, no result is recorded
  under `a:test`, and the branch holds on `a:test` and `a/settings`
  with #1, logged once
  (`a_key_naming_a_file_the_tree_lacks_blames_no_one_and_holds_the_branch`
  in `crates/sluice-conformance/tests/conformance/key_hold.rs`)

#### Scenario: Rounds while it holds

- **WHEN** five rounds run while the branch holds on #1
- **THEN** no run starts and the hold is logged once
  (`a_held_entry_is_not_run_again_while_the_branch_holds` in
  `crates/sluice-conformance/tests/conformance/key_hold.rs`)

#### Scenario: The check profile names the file

- **WHEN** a moon run's checkout holds an input other than the tree does
- **THEN** `proven` refuses the key with the file and the words
  `alpha:test: alpha/notes.md is not what the tree holds`
  (`proven_names_the_file_a_key_names_that_the_tree_does_not_hold` in
  `crates/sluice/tests/profiles/moon.rs`;
  `a_file_the_tree_does_not_hold_is_named` in
  `crates/sluice/src/profiles/moon.rs`)

### Requirement: The hold ends at a revision that changes the check's inputs

The hold SHALL end, logged once as `key_hold_ended`, at the first
revision of the branch whose change from the revision the hold was read
on the check's affected reading says the check reads, or where the
reading fails. A revision that does not change the check's inputs SHALL
leave it standing. Once it ends, its submissions SHALL be formed again
on the branch (10, 140).

#### Scenario: A move that does not change its inputs

- **WHEN** the branch moves by a change to `c/lib`, which `a:test` does
  not read
- **THEN** the hold stands and nothing is formed
  (`a_move_that_does_not_change_the_checks_inputs_keeps_the_hold` in
  `crates/sluice-conformance/tests/conformance/key_hold.rs`)

#### Scenario: A revision that changes its inputs

- **WHEN** the branch moves to a revision that adds `a/settings`
- **THEN** the hold ends at that revision, and #1 is tested and lands
  (`a_revision_that_changes_the_checks_inputs_takes_the_entries_again`
  in `crates/sluice-conformance/tests/conformance/key_hold.rs`)

### Requirement: Work not yet tried is tested while the branch holds

While the branch holds, a submission that was in no combination refused
so SHALL be formed and tested as any is, so work that changes the
check's inputs lands and ends the hold. One refused alike, with no check
of its run failed on files its combination has, SHALL join the hold,
blamed for nothing (6, 10).

#### Scenario: Work that changes its inputs

- **WHEN** #2, which adds `a/settings`, is submitted while the branch
  holds on #1
- **THEN** #2 is tested and lands, the hold ends, and #1 lands after it
  (`an_entry_that_changes_the_checks_inputs_lands_and_ends_the_hold` in
  `crates/sluice-conformance/tests/conformance/key_hold.rs`)

#### Scenario: Work refused alike

- **WHEN** #2, which changes `b/lib`, is submitted while the branch
  holds on #1
- **THEN** #2 is tested once, blamed for nothing, and joins the hold
  (`an_entry_refused_alike_joins_the_hold` in
  `crates/sluice-conformance/tests/conformance/key_hold.rs`)

#### Scenario: Work that fails while the branch holds

- **WHEN** #2, which breaks `b:test`, is submitted while the branch
  holds on #1, and its run also reports `a:test` under a key that names
  `a/settings`
- **THEN** #2 is blamed for `b:test` alone, and the hold keeps #1 alone
  (`an_entry_that_fails_while_the_branch_holds_is_blamed` in
  `crates/sluice-conformance/tests/conformance/key_hold.rs`)

### Requirement: A held submission stays its submitter's

A submission the hold holds SHALL be withdrawn as any queued one is,
leaving the hold; the hold SHALL end, logged with no revision, once no
submission it holds is left (5, 67).

#### Scenario: Its entries are their submitters'

- **WHEN** the operator withdraws #1, the one submission the hold holds
- **THEN** #1 is withdrawn and the hold ends
  (`a_held_entry_is_withdrawn_and_the_hold_ends_with_its_last` in
  `crates/sluice-conformance/tests/conformance/key_hold.rs`)

### Requirement: The branch's status says the hold

`sluice status <branch>` SHALL say a hold with the check, the file, the
submissions it holds and that they are tested again once a revision of
the branch changes the check's inputs, and its `--json` SHALL give the
hold as `key_held` (26).

#### Scenario: The branch's status

- **WHEN** `main` holds on `root:format`, whose key names
  `.claude/settings.json`, with #5 and #6
- **THEN** its status says `held: root:format's key names
  .claude/settings.json, which the tree of main does not hold, so nobody
  is blamed and #5 and #6 wait; they are tested again once a revision of
  main changes root:format's inputs`, with the check profile's words
  (`a_hold_on_a_key_is_said_with_its_check_file_and_entries` in
  `crates/sluice/src/words.rs`;
  `a_key_naming_a_file_the_tree_lacks_blames_no_one_and_holds_the_branch`
  in `crates/sluice-conformance/tests/conformance/key_hold.rs`)

### Requirement: A failure is reported before a hold

Where a run holds a check that failed on files its combination has, or
its time limit ended it, sluice SHALL report that failure to the
submission it blames, as any failure, whatever other check of the run
has a key that names a file the combination's tree does not hold. That
other check SHALL have no outcome, and the branch SHALL NOT hold for the
run (`a-key-the-tree-does-not-bear-out-holds-the-branch@96f536086318`).

#### Scenario: A failed format check beside a check that read a changed file

- **WHEN** a signed run of #1 fails `a:format`, and reports `a:test`
  under a key that names `a/settings`, which the tree does not hold
- **THEN** #1 is blamed for `a:format` alone, its session is told
  `1:failed` naming `a:format`, nothing is recorded under `a:test`'s
  key, and the log holds no `key_held` line
  (`a_failure_beside_a_key_the_tree_lacks_is_told_and_holds_nothing` in
  `crates/sluice-conformance/tests/conformance/key_hold.rs`)

#### Scenario: The work behind the one blamed

- **WHEN** #1 breaks `a:format`, #2 does not, both are tested, and each
  run reports `a:test` under a key that names `a/settings`
- **THEN** #1 is blamed for `a:format`, #2 is tested again without #1
  and blamed for nothing, and the branch then holds with #2 alone
  (`the_work_behind_a_failure_holds_alone` in
  `crates/sluice-conformance/tests/conformance/key_hold.rs`)

#### Scenario: A run past its time limit

- **WHEN** the time limit ends a run of #1 that reports `a:test` under a
  key that names `a/settings`
- **THEN** #1 is blamed as timed out, and the branch does not hold
  (`a_run_past_its_time_limit_holds_nothing` in
  `crates/sluice-conformance/tests/conformance/key_hold.rs`)

### Requirement: Each waiting submission's session is told once of a hold

Once for each hold, sluice SHALL tell the session of each submission the
hold keeps waiting, one queued after a held one among them. The notice
SHALL name the submission, the branch, the check and the file, SHALL say
that nobody is blamed and what ends the hold, and SHALL be told as an
outcome is, under a key of that hold. It SHALL decide no outcome
(`a-key-the-tree-does-not-bear-out-holds-the-branch@96f536086318`).

#### Scenario: Three waiting sessions

- **WHEN** #1, #2 and #3, each from its own session, are held on
  `a:test` and `a/settings`, and five more rounds run
- **THEN** each of the three sessions is told once, its notice naming
  its own submission, `a:test` and `a/settings`, and all three are
  waiting and blamed for nothing
  (`a_hold_is_told_once_to_each_waiting_session` in
  `crates/sluice-conformance/tests/conformance/key_hold.rs`)

#### Scenario: A submission that joins the hold

- **WHEN** #2 is refused alike while the branch holds on #1, whose
  session was told
- **THEN** #2's session is told once, and #1's is told nothing more
  (`an_entry_that_joins_a_hold_is_told_alone` in
  `crates/sluice-conformance/tests/conformance/key_hold.rs`)

#### Scenario: A submission queued after a held one

- **WHEN** #2 is submitted after #1, which the branch holds on
- **THEN** #2 is not tested, and its session is told once of the hold
  (`an_entry_queued_after_a_held_one_is_told` in
  `crates/sluice-conformance/tests/conformance/key_hold.rs`)

#### Scenario: A second hold

- **WHEN** the hold on #1 ends, #1 is tested again, and a second hold
  takes it
- **THEN** #1's session is told once of the second hold, under another
  key (`a_second_hold_is_told_again` in
  `crates/sluice-conformance/tests/conformance/key_hold.rs`)

#### Scenario: The words

- **WHEN** #12 waits on `main` while it holds on `root:format`, whose
  key names `src/lib.rs`
- **THEN** its notice is `[sluice] #12 waits on main, and nobody is
  blamed: root:format read src/lib.rs, which its combination does not
  have as root:format read it. It is tested again once a revision of
  main changes root:format's inputs. sluice status main shows the hold.`
  (`a_holds_notice_is_one_line` in `crates/sluice-core/src/notice.rs`)

### Requirement: A hold's notice is collected while the hold keeps its submission

`sluice inbox` in the worktree of a submission that a hold keeps waiting
SHALL hand over the hold's notice, its record as it stands, until its
reader confirms it. Once the hold ends or the submission leaves it, no
inbox and no wait SHALL hand the notice over, and it SHALL never be
given as the submission's outcome (50, 51).

#### Scenario: A session that could not be prompted

- **WHEN** #1 is held, the push of its notice is refused, and `sluice
  inbox --json` runs in its worktree
- **THEN** it gives #1 with `state` `waiting`, a `notice` naming
  `a:test` and `a/settings`, and a `delivery` under the hold's key
  (`a_holds_notice_is_collected_while_it_stands` in
  `crates/sluice-conformance/tests/conformance/key_hold.rs`;
  `a_hold_on_a_key_is_given_by_the_inbox` in `crates/sluice/tests/in_process/cli.rs`)

#### Scenario: The hold has ended

- **WHEN** #1's session never confirmed the hold's notice, the hold
  ends, and #1 lands
- **THEN** its inbox gives its landing under `1:landed` and nothing
  under the hold's key (`an_ended_holds_notice_is_handed_over_no_more`
  in `crates/sluice-conformance/tests/conformance/key_hold.rs`)

### Requirement: The operator is told once of a hold

`sluice host` SHALL say each hold once on its log, naming the
repository, the branch, the check and the file, and that nobody is
blamed, whichever host's run opened the hold
(`a-key-the-tree-does-not-bear-out-holds-the-branch@96f536086318`).

#### Scenario: The host's log

- **WHEN** the branch holds on `a:test` and `a/settings` with #1, #2
  joins the hold, and five more rounds run
- **THEN** the host's log has one line naming the branch, `a:test` and
  `a/settings` (`a_hold_is_said_once_on_the_hosts_log` in
  `crates/sluice-conformance/tests/conformance/key_hold.rs`)

### Requirement: A pull request's check says that it waits on a hold

Where a hold keeps a pull request's submission waiting, its `sluice`
check SHALL read as queued, name the check and the file, and say that
nobody is blamed. sluice SHALL post no comment for the hold and SHALL
NOT mark the request a draft (C.5).

#### Scenario: A held request

- **WHEN** the submission of pull request 41 is held on `a:test` and
  `a/settings`
- **THEN** 41's `sluice` check is queued and names both, and 41 has no
  new comment (`a_hold_shows_a_request_waiting` in
  `crates/sluice/src/profiles/github/pulls.rs`)
