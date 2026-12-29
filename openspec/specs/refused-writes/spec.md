# refused-writes Specification

## Purpose
How a write sluice's branch protection refused is kept once per cause
and host in the branch's state, counted, shown by `sluice status` and
`sluice overview` until a day passes with none, and ended in the log, so
an operator and a tool that watches the host read it from sluice (124,
148).

## Requirements

### Requirement: A record of a refused write holds only what the host found

A record of a refused write SHALL hold only what the host process found
itself: the ref, the two commits, the kind of the rule that refused it, and
what wrote, as the kernel names the process behind the connection. No word of
the one that asked SHALL be in it, its command and its folder among them.
This holds for the branch's records and log, the host's events, the host
process's log and what telemetry sends
(`a-check-never-reaches-a-credential-of-its-host`).

#### Scenario: A command with words of its own

- **WHEN** a refused command holds words that its author chose
- **THEN** the one that ran it is told them, and no record holds one
  (`a_record_holds_no_word_of_the_one_that_asks` in
  `crates/sluice/src/protect.rs`)

### Requirement: A record says what wrote in the host process's words

A record's `command`, and the `by` of a `protected` line, SHALL be `git`,
`a program that is not git`, or `a program that had ended` where the
kernel names none; then ` in a sandboxed run` where it asked at such a
run's door; then `, under a [branches] table that names the branch` or
`, under a [branches] pattern`, the kind of the policy's table that guards
it. Another program's own name SHALL be said nowhere, since
whoever started it may have chosen it.

#### Scenario: Another program

- **WHEN** what wrote is a program that is not git
- **THEN** its record says `a program that is not git`, and not its name
  (`a_writer_is_named_in_sluices_words`)

### Requirement: A record holds no text of the policy that guards the branch

The policy that guards a branch is the one at the branch's own tip, which
whoever made the branch wrote. A record SHALL say the kind of the table that
refused, and SHALL NOT hold its pattern.

#### Scenario: A policy that a check wrote

- **WHEN** a check makes a branch whose tip's policy guards it by a pattern of
  its own choice, and a write to that branch is refused
- **THEN** the record says `under a [branches] pattern`, and holds no text of
  it (`a_record_holds_no_text_that_the_branchs_maker_chose` in
  `crates/sluice/src/protect.rs`)

### Requirement: A branch's name in a record is one git allows, in 255 bytes

A record names the branch, since the refusal is about it. A line of a
transaction whose branch has a name that git allows no ref SHALL be judged as
none, since git moves no such branch. A write to a guarded branch whose name is
longer than 255 bytes SHALL be refused and told to whoever ran it, and the host's log
SHALL say so by the name's length; no record SHALL be made, since a branch's
records are kept by its name.

#### Scenario: A long name

- **WHEN** a write to a guarded branch is refused, whose name has 255 bytes,
  and another whose name has 256
- **THEN** both are refused, and the first alone is recorded
  (`a_record_holds_no_text_that_the_branchs_maker_chose`)

### Requirement: A record names no commit that the host does not hold

A record's `to` SHALL be the whole name of a commit that the host holds,
or the commit of the branch here that the write would have the ref point
to. For anything else that was asked for it SHALL be zeros, as many as a
commit's name has, and status SHALL say `a commit this host does not
hold`.

#### Scenario: A made-up commit

- **WHEN** a write asks to set `bolt/x` to a word that is no object name, to
  an object name the host does not hold, or to a ref that is no branch here
- **THEN** it is refused, its record's `to` is zeros, and no record holds
  what was asked for (`a_record_holds_no_word_of_the_one_that_asks`,
  `status_names_a_commit_the_host_does_not_hold`)

### Requirement: A refused write's cause is what wrote, on its host

A refused write's cause SHALL be the branch's ref, the host whose ref was
tried, and its record's `command`. Two refused writes SHALL be one cause
exactly when all three are the same, whatever commands git ran and
whatever commits they named (148). A cause that an older sluice recorded
names its command, with every whole word of it that is 40 or 64
hexadecimal digits as `<revision>`, until it ends.

#### Scenario: Several git commands

- **WHEN** a merge, a reset and an `update-ref` of `bolt/x` are refused on
  one host
- **THEN** they are one cause, whose `command` is `git, under a [branches]
  pattern`, and whose `times` counts each
  (`the_branch_protection_against_real_git` in
  `crates/sluice/tests/end_to_end/git.rs`)

#### Scenario: Two hosts

- **WHEN** git's writes are refused on `build-1` and on `build-2`,
  for the same branch of one remote
- **THEN** they are two causes, one per host
  (`two_hosts_are_two_causes`)

### Requirement: A cause's first refusal is logged, and the rest counted

The first refusal of a cause that does not stand SHALL be logged as
`protected`, as branch protection records it. While a cause stands, each
later refusal of it SHALL add no line to the log. It SHALL add one to the
cause's `times`, set its `last` to when it was refused, and set its
`from` and `to` to that write's (148; rule core.47).

#### Scenario: Three refusals of one cause

- **WHEN** git's writes are refused three times on `build-1` within an
  hour
- **THEN** the branch's log has one `protected` line for it, and its
  cause has `times` 3, `first` the first refusal's time, `last` the
  third's, and the third's `from` and `to`
  (`one_line_for_a_cause_refused_three_times`)

### Requirement: A cause stands until a day passes with none of its writes refused

A cause SHALL stand while less than a day has passed since its `last`. A
cause that no longer stands SHALL be shown nowhere. The first change of
the branch's records after its day SHALL take it out and log
`protected-ended` with its `host`, `ref`, `command`, `times`, `first`
and `last`, at its `last` and a day. A write of it refused later SHALL
open it anew, logged as its first was (148).

#### Scenario: Refused again within the day

- **WHEN** a cause was last refused 23 hours ago and is refused again
- **THEN** no line is added and its `times` grows by one
  (`a_cause_refused_within_its_day_still_stands`)

#### Scenario: A fixed caller

- **WHEN** a cause's last refusal was at 16:01:20 on 2026-11-02 and
  nothing of it is refused after
- **THEN** from 16:01:20 on 2026-11-03 `sluice status` and `sluice
  overview` show it no more, and the branch's next write logs
  `protected-ended` at `2026-11-03T16:01:20Z` with its `times`, `first`
  and `last` (`a_fixed_caller_ends_a_day_after_its_last`)

#### Scenario: Refused after its end

- **WHEN** a write of that cause is refused again on 2026-11-04
- **THEN** the log gains a new `protected` line and its cause has
  `times` 1 (`a_cause_refused_after_its_end_opens_anew`)

### Requirement: At most twenty causes stand per host and branch

A host SHALL keep at most twenty causes standing on one branch. A
twenty-first SHALL end at once the cause of that host whose `last` is
oldest, its `protected-ended` line logged at that time (148; record
0082).

#### Scenario: Twenty-one causes on main

- **WHEN** writes of twenty-one causes are refused on `main` on one host
- **THEN** twenty causes stand, and the log has twenty-one `protected`
  lines and one `protected-ended`, for the first
  (`a_twenty_first_cause_ends_the_oldest`)

### Requirement: Status shows each standing cause above the queue

`sluice status <branch>` SHALL say, above the queue, that sluice refused
writes to the branch in the last day by programs that are not sluice.
Then, for each standing cause, newest `last` first, it SHALL give the
first line of its `command`, cut after 100 characters with `…`, and under
it the host, `times`, `first`, `last` and the last write's revisions, or
`deleting it` for a deletion (148; rule core.47).

#### Scenario: The timer's cause in status

- **WHEN** `main` names `remote = "origin"` and its cause on `build-1`
  has `times` 2024, `first` 2026-10-30T05:50:23Z, `last`
  2026-11-02T16:01:20Z, `from` `10e4791` and `to` `8079db3`
- **THEN** `sluice status main` says `sluice refused writes to main in
  the last day, by programs that are not sluice:`, then `git, under a
  [branches] table that names the branch`, then
  `on build-1: 2024 times, first 2026-10-30T05:50:23Z, last
  2026-11-02T16:01:20Z, from 10e4791 to 8079db3`, then `sluice sets each
  host's main to each landing itself: stop what writes it`; and
  `--json` carries `refused_writes` with that cause
  (`status_shows_the_writes_its_protection_refused` in
  `crates/sluice/tests/in_process/cli.rs`)

#### Scenario: None standing

- **WHEN** no cause stands on `main`
- **THEN** status says nothing of refused writes, and `--json` carries
  `"refused_writes": []` (`status_says_nothing_of_no_refused_writes`)

### Requirement: Status says what to do and carries the causes in `--json`

After the causes, status SHALL say what to do: on a branch whose policy
names a remote, `sluice sets each host's <branch> to each landing
itself: stop what writes it`; on any other, `only sluice moves
<branch>: submit the change to sluice instead`. `sluice status <branch>
--json` SHALL carry `refused_writes`, each standing cause whole, newest
`last` first, and `[]` when none stand (124, 148).

#### Scenario: A branch kept in this host's repository

- **WHEN** `bolt/x` names no remote and a cause stands on it
- **THEN** status's last line of it says `only sluice moves bolt/x:
  submit the change to sluice instead`
  (`status_tells_a_local_branchs_refused_writes_what_to_do`)

#### Scenario: A deletion

- **WHEN** a standing cause's last refused write was `git branch -D
  bolt/x` at `10e4791`
- **THEN** status says `from 10e4791, deleting it`, and `--json` gives
  its `to` as `null` (`status_names_a_refused_deletion`)

### Requirement: The overview shows them under the branch's line

`sluice overview` SHALL give each branch with standing causes, under its
line, a line per cause, newest `last` first and at most three: `sluice
refused <times> writes on <host>, last <last>: <command>`, the command
cut as status cuts it. Where more stand, a last line SHALL say `and <n>
more: sluice status <branch>` (26, 148).

#### Scenario: Five causes standing

- **WHEN** five causes stand on `main`
- **THEN** the overview shows the three refused last, then `and 2 more:
  sluice status main` (`the_overview_shows_three_and_how_many_more`)

### Requirement: The overview's document carries them

`sluice overview --json` SHALL give each branch `refused_writes`, as
status lists them, read from the branch's records, so every host's
reader, watch and follower gives them, and `[]` where none stand (26,
129, 131).

#### Scenario: Five causes in the document

- **WHEN** five causes stand on `main`
- **THEN** `sluice overview --json` lists all five under `main`'s
  `refused_writes` (`the_overviews_document_carries_every_cause`)

#### Scenario: A follower

- **WHEN** `sluice run` reads the queue on the host and a watch follows
  its document
- **THEN** the watch's document gives `main` the same `refused_writes`

### Requirement: Nothing is decided from a refused write

No round, gate, landing or submission SHALL read `refused_writes`, and
a standing cause SHALL make no branch in play for `sluice run` (rule
core.14).

#### Scenario: A round beside a standing cause

- **WHEN** a cause stands on `main` and a submission is queued
- **THEN** the round forms, tests and lands as it would with none
  (`a_round_beside_a_standing_cause_is_unchanged`)

### Requirement: A tool that watches the host reads them from sluice

The site's commands page and the setup skill SHALL tell an operator, and
a tool that watches the host, to read refused writes from `sluice
overview --json`'s `branches[].refused_writes`, or `sluice status
<branch> --json`'s `refused_writes` (148; the user, 2026-11-05). What
the pages say is kept by their writers and reviewers; no task reads them
(principle 16; core.21).

#### Scenario: The pages say where

- **WHEN** an operator reads the overview's fields on the commands page
  and the traps of the remote branches profile
- **THEN** each names `refused_writes` and says not to read the log for
  them

### Requirement: The count is kept in the branch's records

Each standing cause SHALL be kept in the branch's records with its
`host`, `ref`, `command`, `times`, `first`, `last`, `from` and `to`,
`to` being `null` for a deletion. Nothing SHALL count a cause from the
log's lines, and the age of a log line SHALL change no cause and nothing
that status or the overview shows of it (131, 132; rule core.41).

#### Scenario: The line is far back in the log

- **WHEN** git's writes have been refused twice on `bolt/x`, and more log
  lines than a status reads came after its `protected` line
- **THEN** `sluice status bolt/x --json` still gives its cause with
  `times` 2
