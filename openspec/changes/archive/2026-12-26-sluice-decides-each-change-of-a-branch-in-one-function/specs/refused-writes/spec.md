## ADDED Requirements

### Requirement: The count is kept in the branch's records

Each standing cause SHALL be kept in the branch's records with its
`host`, `ref`, `command`, `times`, `first`, `last`, `from` and `to`,
`to` being `null` for a deletion. Nothing SHALL count a cause from the
log's lines, and the age of a log line SHALL change no cause and nothing
that status or the overview shows of it (131, 132; rule core.41).

#### Scenario: The line is far back in the log

- **WHEN** a command has been refused twice on `bolt/x`, and more log
  lines than a status reads came after its `protected` line
- **THEN** `sluice status bolt/x --json` still gives its cause with
  `times` 2

## MODIFIED Requirements

### Requirement: A refused write's cause is its command on its host

A refused write's cause SHALL be the branch's ref, the host whose ref
was tried, and the command that tried it, with every whole word of the
command that is 40 or 64 hexadecimal digits read as `<revision>`.
Nothing else of the command SHALL change. Two refused writes SHALL be
one cause exactly when all three are the same (148; record 0082).

#### Scenario: A timer's update-ref with new revisions each run

- **WHEN** the protection on `build-1` refuses `git -C /home/me/app
  update-ref refs/heads/main 8079db3… 10e4791…`, each in full, and later
  the same command with two other full revisions
- **THEN** both are one cause, whose command is `git -C /home/me/app
  update-ref refs/heads/main <revision> <revision>`
  (`the_same_command_with_other_revisions_is_one_cause` in
  `crates/sluice-conformance/tests/conformance/refused_writes.rs`)

#### Scenario: An abbreviated revision is kept as written

- **WHEN** the command is `git branch -f main 8079db3`
- **THEN** its cause's command is `git branch -f main 8079db3`
  (`command_of` unit tests in
  `crates/sluice-core/src/refused_writes.rs`)

#### Scenario: Two hosts

- **WHEN** the same command is refused on `build-1` and on `build-2`,
  for the same branch of one remote
- **THEN** they are two causes, one per host
  (`two_hosts_are_two_causes`)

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

- **WHEN** that command is refused again on 2026-11-04
- **THEN** the log gains a new `protected` line and its cause has
  `times` 1 (`a_cause_refused_after_its_end_opens_anew`)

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

## REMOVED Requirements

### Requirement: The count is kept in the branch's state

**Reason**: "The count is kept in the branch's records" states it for a
branch's records as they are, without the scenarios that they made
untrue.

**Migration**: Read "The count is kept in the branch's records" in this
spec.
