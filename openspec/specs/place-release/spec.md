# place-release Specification

## Purpose
Says what happens when sluice releases a checkout it made or a
worktree's place it adopted: what was started there ends first, a
release that fails holds the checkout, never the branch or its host's
claims, and a checkout whose working copy is gone has its stored release
run once and is freed whatever it did (123, 81, 25, 34).

## Requirements

### Requirement: What a combination's check left running ends before its release command

On macOS, before the release command of a combination's checkout, sluice
SHALL itself, outside the sandbox, end each process that the checkout's
run left in a session or a group of its own, as it ends
[a preview's](../preview-release/spec.md)
(`nothing-started-in-a-candidates-place-outlives-it@588ea40f6978`). One
that it cannot end SHALL fail the release, named by its number and its
program.

#### Scenario: Two combinations, each with a server

- **WHEN** a check of each of two combinations left a server in a session
  of its own, and the first one's checkout is released
- **THEN** the first server has ended before the release command ran, and
  the second goes on until its own checkout is released
  (`a_candidates_release_ends_the_server_its_check_left_and_no_others` in
  `crates/sluice/tests/end_to_end/processes.rs`)

#### Scenario: A server that cannot be ended

- **WHEN** a process that the check left goes on after `SIGKILL`
- **THEN** the release fails naming it, its release command does not run,
  and the checkout is held
  (`a_candidates_release_ends_what_its_check_left_and_no_others` in
  `crates/sluice/src/runs.rs`)

### Requirement: What a process of a run started ends with it

On macOS a release SHALL end, with each process of a run that it finds, what
descends from that process, though it shows no id and runs in a process group
that was not written down, and SHALL end it too once its parent has ended.
sluice's own host process, and what descends from it, SHALL go on
(`a-release-ends-everything-started-in-its-place@982f76710ebc`).

#### Scenario: A process manager that outlives its run

- **WHEN** a process manager that a run left starts a program that hides its
  environment, in a group of its own, and the program ignores `SIGTERM`
- **THEN** the release asks both to end, and kills the program
  (`what_a_found_process_started_is_ended_with_it` in
  `crates/sluice/src/runs/left.rs`)

### Requirement: A combination's release names what still runs in its checkout

On macOS, before it removes a combination's checkout, sluice SHALL say each
process that still has the checkout as its working folder, by its number and
its program, SHALL end none of them, and SHALL tell its reader to end only
what they started (`an-agent-ends-only-the-processes-it-started@0512a79835ee`).

#### Scenario: A process that no run started

- **WHEN** a process that no run of a combination started has a folder of its
  checkout as its working folder, and the checkout is released
- **THEN** the process is named, and the checkout is removed
  (`a_candidates_release_names_what_still_has_its_checkout` in
  `crates/sluice/src/runs.rs`)

### Requirement: What an agent's commands left in a worktree ends with its release

On macOS, before the release command of a worktree's place, `sluice
release` SHALL end, in the same way, each process that any run there left
in a session or a group of its own. One that it cannot end SHALL hold the
place. Where the worktree is gone, or the operator accepts the failure,
sluice SHALL end them too, name each that stays and free the place
(`a-release-ends-everything-started-in-its-place@982f76710ebc`).

#### Scenario: Two servers and a person's

- **WHEN** two `sluice exec` commands each left a server in a worktree, a
  person started a third there by hand, and the worktree is released
- **THEN** the first two have ended before the release command runs, and
  the third goes on
  (`a_worktrees_release_ends_what_its_agents_commands_left_and_no_persons`
  in `crates/sluice/tests/end_to_end/processes.rs`)

#### Scenario: Many runs

- **WHEN** a worktree with more than one run is released
- **THEN** each look reads the host's processes once for all of them, and
  the environments only of processes that are new since the last look
  (`a_worktrees_release_ends_what_each_of_its_runs_left` in
  `crates/sluice/src/runs.rs`)

### Requirement: A worktree has one release at a time

While a release of a worktree's place is under way, sluice SHALL refuse
another of it at once, saying that one is under way. The refused one SHALL
end nothing, SHALL hold nothing and SHALL write no failure. A place whose worktree has gone meanwhile SHALL wait
for a later pass (`a-release-ends-everything-started-in-its-place@982f76710ebc`).

#### Scenario: Two releases at once

- **WHEN** `sluice release` is asked of a worktree whose release command
  still runs for an earlier `sluice release`
- **THEN** the second is refused, and the release command of the first ends
  whole (`a_second_release_of_a_worktree_ends_nothing_of_the_first` in
  `crates/sluice/tests/end_to_end/processes.rs`)

### Requirement: Accepting a failure ends the release under way

`sluice release --accept-failure` in a worktree SHALL end the release command
that sluice's host process runs for it, with its grace, and then free the
place. The release that ran it SHALL fail saying that its failure was
accepted, and SHALL hold nothing. Where that release is another process's,
has not begun to end the worktree's runs, or goes on after 30 seconds,
sluice SHALL refuse, saying that one is under way.

#### Scenario: A release command that hangs

- **WHEN** a worktree's release command does not end, and
  `sluice release --accept-failure` is asked
- **THEN** the command ends, the worktree's ports are free, and the first
  release fails saying that its failure was accepted
  (`an_accepted_failure_ends_a_release_command_that_hangs` in
  `crates/sluice/tests/end_to_end/processes.rs`)

### Requirement: A worktree's release names what a person still runs there

On macOS, once `sluice release` has released a worktree or found nothing
to release there, it SHALL name each process whose working folder is still
in the worktree, by number and program, and end none. It SHALL say whose
they may be, and SHALL tell its reader to end only what they started
(`an-agent-ends-only-the-processes-it-started@0512a79835ee`). It SHALL leave
out the process that asks, its ancestors and sluice's host process.
`--json`'s document SHALL stay as it is.

#### Scenario: A server started by hand

- **WHEN** a person's `node` and `vim` run in a worktree that is released
- **THEN** a line after the answer names both, says that they may be a
  person's, another agent's or the reader's own, and asks to leave the
  worktree in place while the others run; `--json` prints it to stderr
  (`a_release_names_what_a_person_still_runs_in_the_worktree` in
  `crates/sluice/tests/in_process/cli.rs`)

#### Scenario: The shell that asks

- **WHEN** the process that asks stands in the worktree itself
- **THEN** it is not named
  (`a_child_in_a_folder_is_named_but_for_the_one_that_asks` in
  `crates/sluice/src/runs/left.rs`)

### Requirement: Each run on macOS has a mark of its own

On macOS each run but a preview's SHALL be given `SLUICE_RUN_ID`, an id
that no other run has, which every process of the run inherits. A release
SHALL take as a run's only a process that has the run's id, that runs in a
process group written down beside the run while its command ran, or that
descends from one of these. No program of sluice's own SHALL carry the id
on.

#### Scenario: Two runs

- **WHEN** two runs start
- **THEN** each has an id of its own (`each_run_has_a_mark_of_its_own` in
  `crates/sluice/src/runs/left.rs`)

#### Scenario: A server that its run's id alone tells

- **WHEN** a check of a combination and a command in a worktree each left a
  server that no group written down holds and whose parent has ended
- **THEN** the release of each place ends its own server and not the other
  (`a_release_ends_a_later_server_by_its_runs_mark_alone` in
  `crates/sluice/tests/end_to_end/processes.rs`)

#### Scenario: A check of many groups

- **WHEN** a process group that a check made ends while the check runs
- **THEN** its file goes, and the file of one that still runs stays
  (`a_group_that_ended_under_its_command_is_let_go` in
  `crates/sluice/src/runs.rs`)

### Requirement: A run's supervisor reads a process's arguments twice at most

While a run's command goes on, its supervisor SHALL look for the process
groups that the command made. To pass over sluice's own host process it reads
a process's arguments. It SHALL remember what they said by the process's
number, start and program, and SHALL NOT read them at more than two looks. On
macOS it SHALL read the start and the program of one process in one call that
reads no other. A release SHALL read the arguments afresh.

#### Scenario: A process that goes on over many looks

- **WHEN** five looks find the same process, and then another process that was
  given its number
- **THEN** the arguments of the first are read at two looks, and those of the
  other are read anew
  (`a_processs_arguments_are_read_twice_at_most` in
  `crates/sluice/src/runs/groups.rs`)

#### Scenario: What one call tells

- **WHEN** a process runs, and then has ended though nobody waited for it
- **THEN** the call gives the start and the parent that sluice's files of it
  hold, and then that it runs no more
  (`a_process_is_told_as_sysinfo_tells_it` in
  `crates/sluice/src/protect.rs`)

### Requirement: A failed release holds its checkout, named with what failed

When the release of a combination's checkout fails, sluice SHALL keep
the checkout and SHALL record in the branch's state its name, what
failed and how many times its release was tried; the branch's log SHALL
hold a `release_failed` event naming it and what failed (123).

#### Scenario: The release command fails

- **WHEN** a combination's result is read and its checkout's release
  command exits 2 printing `usage: scripts/preview up`
- **THEN** the checkout still exists, `sluice status <branch> --json`
  lists it with that output and one try, and the log holds
  `release_failed` naming it

### Requirement: A failed release's words hold no secret

What a release command that failed printed SHALL be cleaned, before it is
cut, of the secrets of sluice's environment and of the environment that
the command was given, its toolchain's variables among it, in the forms
that a failed check's output is cleaned of
(`no-tool-repeats-a-secret-or-a-private-name@05fee066a88b`).

#### Scenario: The release command prints a password

- **WHEN** the release command exits 1 printing the value of the
  `CACHE_PASSWORD` that it was given
- **THEN** what failed holds `[redacted]` in its place
  (`a_failed_releases_words_hold_no_secret` in
  `crates/sluice/src/runs.rs`)

### Requirement: A failed release is tried again a bounded number of times

sluice SHALL try a held combination's checkout's release again on each
round, as many more times as the branch's `release_retries` states, read
from the branch's current revision, or 3 times when it states none. Once
they are spent sluice SHALL stop trying and SHALL report the checkout
held, once, in the round's output and in its branch's log (123, 56).

#### Scenario: No retries named

- **WHEN** a checkout's release fails on every try and the policy names
  no `release_retries`
- **THEN** the release is run four times in all, over four rounds, and
  the fifth and later rounds run nothing for it and print nothing of it

#### Scenario: Retries named

- **WHEN** the branch's policy says `release_retries = 1` and the
  release fails twice
- **THEN** the checkout is reported held after the second failure, with
  what failed

#### Scenario: A retry succeeds

- **WHEN** a checkout's release fails once and succeeds on the next
  round
- **THEN** the checkout is gone, its ports are free, the branch's state
  no longer lists it, and the log holds `released` naming it

### Requirement: A held checkout never holds its branch

Whatever a release does, the round SHALL go on with the branch's work:
it SHALL land what passed, tell outcomes, and form and start
combinations in other checkouts. A failed release SHALL never be
reported as the submission's outcome (123, 122).

#### Scenario: The queue goes on

- **WHEN** a combination's checkout's release fails and another
  submission is waiting
- **THEN** the same round starts the waiting submission's combination in
  a new checkout, and it lands when it passes

#### Scenario: A checkout left from a run that never started

- **WHEN** a round stopped after deciding a checkout and before its run
  started, and the checkout's release fails on the next round
- **THEN** the run is opened again and started in another checkout, and
  the failed checkout is held as above

### Requirement: A held checkout bars no claim

A host that releases the checkouts it left before it claims (81) SHALL
treat a failed release as above: held, named, tried again, then
reported. Once each checkout it left is released or held, the host
SHALL claim the branch's open runs as usual, up to its bound; a held
checkout SHALL never keep its host from claiming (81, 123).

#### Scenario: Back with a checkout that will not release

- **WHEN** host A returns with a checkout left from a lapsed claim whose
  release fails, and the branch has open runs
- **THEN** host A shows the checkout held with what failed, claims open
  runs in other checkouts in the same round, and reports their results

### Requirement: The operator releases a held checkout by its name

`sluice release <name>` SHALL release the held checkout of that name on
this host, running its release once more; on success the checkout is
gone and its branch's state no longer lists it, and on failure it stays
held with what failed and the command exits 1. A name that names no
checkout SHALL exit 0 saying there is nothing to release (123).

#### Scenario: Released once more

- **WHEN** the operator fixes what the release needed and runs `sluice
  release sluice/try/main/48`
- **THEN** the release command runs, the checkout is removed, its ports
  are free, and the log holds `released` naming it

#### Scenario: Still failing

- **WHEN** the operator runs `sluice release sluice/try/main/48` and the
  release fails again
- **THEN** the command prints what failed, exits 1, and the checkout is
  still listed held

### Requirement: The operator may accept a release's failure

`sluice release <name> --accept-failure` SHALL free what sluice itself
holds for the checkout without running its release command: end its
runs, remove the checkout sluice made, its scratch directory and record,
and let its ports go. The log SHALL hold `released` naming it and the
failure accepted. In a worktree, `sluice release --accept-failure` SHALL
do the same for the worktree's place and leave the worktree (123).

#### Scenario: Accepted

- **WHEN** a checkout is held because its release command fails, and the
  operator runs `sluice release sluice/try/main/48 --accept-failure`
- **THEN** the release command is not run, the checkout is removed, its
  ports are free for the next checkout, and `sluice status main` no
  longer lists it

#### Scenario: Accepted where git no longer lists the checkout

- **WHEN** `sluice/try/main/63` is held because git no longer lists its
  directory as a worktree, the directory still holds the checkout's
  files and a directory a check left read-only, and the operator runs
  `sluice release sluice/try/main/63 --accept-failure`
- **THEN** nothing is run, the directory is removed, its ports are free,
  and `sluice status main` no longer lists it
  (`a_checkout_git_no_longer_lists_is_freed` in
  `crates/sluice/tests/profiles/places.rs` for the checkout, and
  `release_accepting_the_failure_frees_a_held_checkout` in
  `crates/sluice/tests/in_process/cli.rs` for the command)

### Requirement: A worktree's or a preview's failed release holds it

A failed `sluice release` in a worktree, or a failed release of a
preview, SHALL leave the place held with what failed: `sluice status`
lists the worktree with it, and `sluice previews` the preview. sluice
SHALL try a preview's release again as a combination's checkout's is,
and SHALL never release a worktree whose directory exists on its own
(123, 25, 101).

#### Scenario: A worktree's release fails

- **WHEN** an agent runs `sluice release` in its worktree and the
  release command exits 1
- **THEN** the command exits 1 with the command's output, the worktree
  keeps its ports, and `sluice status` lists it with what failed, and no
  round releases it

### Requirement: A checkout whose working copy is gone is released once and freed

When the working copy of a checkout sluice holds is gone, whether a
worktree's, a combination's or a preview's, the next run or round on the
host SHALL run its release once, from what sluice itself holds for it:
the release command its last run stored, with its stored environment
and ports, in the checkout's scratch directory, entering no toolchain
and reading no policy. A checkout whose runs stored no release command,
or whose stored release has run already, SHALL have nothing run (123).

#### Scenario: A worktree removed by hand

- **WHEN** an agent's worktree that ran `sluice exec` under a policy
  with a `[tests] toolchain` and a release command is removed with
  `rm -rf`, and another agent runs `sluice submit` and waits
- **THEN** the first round runs the stored release command once, from
  the worktree's scratch directory with the worktree's port in its
  environment, the toolchain is not run, the round says once that the
  worktree is gone and its ports are free, the log holds `gone` naming
  it, and no later round runs its release or mentions it

### Requirement: A gone checkout is freed whatever its release did

Once a gone checkout's release has run, or found nothing to run, sluice
SHALL end its runs and let go its scratch directory, ports and record,
whatever the release did. Its branch's log SHALL hold `gone` naming it
and saying how the release went, and sluice SHALL never run its release
again (123).

#### Scenario: A gone checkout's release fails

- **WHEN** a removed worktree's stored release command exits 2
- **THEN** its ports and record are freed all the same, the log holds
  `gone` with what the command printed, and the release is never run
  again

#### Scenario: A combination's checkout deleted

- **WHEN** a combination's checkout directory is deleted before its
  result is read
- **THEN** on release its stored release command runs once in its
  scratch directory, git no longer lists it as a worktree, its ports are
  free, and the log holds `gone` naming it

#### Scenario: Nothing stored to run

- **WHEN** a removed worktree's runs stored no release command
- **THEN** nothing is run, its ports and record are freed, and the log
  holds `gone` saying no release ran

#### Scenario: A checkout held because git refused it

- **WHEN** `sluice/try/main/63`'s first release ran its release command
  and then failed in git, `Directory not empty`, and its later tries
  were refused with `is not a working tree` until it was held
- **THEN** the next round reads it as gone, runs nothing, since its
  release command ran already, removes what is left of its directory,
  logs `gone` naming it, and `sluice status main` no longer lists it
  (`a_checkout_git_no_longer_lists_is_freed` in
  `crates/sluice/tests/profiles/places.rs` for the checkout, and
  `a_held_checkout_deleted_since_is_released_once_and_freed` in
  `crates/sluice-conformance/tests/conformance/places.rs` for the round)

### Requirement: The overview's document carries a branch's held checkouts

`sluice overview --json` SHALL give each branch `held_checkouts`, every
checkout its state names whose release failed, each with `place`,
`failed`, `tries`, `at`, `stopped` and, on a branch with signers and a
remote, `host`, as `sluice status <branch> --json` lists them. It SHALL
read them from the branch's state alone, so each host's overview shows
them, and SHALL leave the list empty when there are none (123, 26, 61).

#### Scenario: A held checkout in the document

- **WHEN** `main`'s checkout `sluice/try/main/48` has had its release
  fail four times with `usage: scripts/preview up` and is tried no more
- **THEN** `sluice overview --json` lists under `main` a
  `held_checkouts` entry with `place` `sluice/try/main/48`, `tries` 4,
  `stopped` true and `failed` ending `usage: scripts/preview up`

#### Scenario: Another host's overview

- **WHEN** `main` has signers and a remote, host `deneb` holds
  `sluice/try/main/48`, and the overview is read on host `vega`
- **THEN** `vega`'s document lists the same entry with `host` `deneb`

#### Scenario: Nothing held

- **WHEN** no release of `main` has failed
- **THEN** `main`'s `held_checkouts` is an empty list

### Requirement: The overview names each held place under its branch

`sluice overview` SHALL show under each branch every checkout, worktree
and preview of that branch held because its release failed and tried no
more: its name, how many times its release failed, the last line of what
failed, and the command that runs its release again and the one that
frees it without. A held checkout of another host SHALL name that host.
A branch with no records SHALL get its own line for them (123, 26).

#### Scenario: A held checkout

- **WHEN** `sluice/try/main/48` is held after four failed releases ending
  `usage: scripts/preview up`
- **THEN** under `main`'s line `sluice overview` prints
  `sluice/try/main/48 is held: its release failed 4 times: usage:
  scripts/preview up`, then `sluice release sluice/try/main/48 runs it
  again; sluice release sluice/try/main/48 --accept-failure frees it
  without`

#### Scenario: A held worktree

- **WHEN** the worktree `/work/app/unit-a`, whose runs are held to
  `main`, had its `sluice release` fail once
- **THEN** under `main`'s line the overview names `/work/app/unit-a` as
  held with that failure, and gives `sluice release --worktree
  /work/app/unit-a` and the same with `--accept-failure`

#### Scenario: A held preview

- **WHEN** a preview of `main` had its release fail until its tries were
  spent
- **THEN** under `main`'s line the overview names the preview as held
  with what failed, and gives `sluice release <preview>` and the same
  with `--accept-failure`

#### Scenario: Another host's checkout

- **WHEN** the overview is read on `vega` and `sluice/try/main/48` is
  held by `deneb`
- **THEN** its line says it is held on `deneb`, and its commands are
  given as to run on `deneb`

#### Scenario: Still being tried

- **WHEN** `sluice/try/main/48`'s release has failed once and the next
  round will try it again
- **THEN** `sluice overview` prints nothing of it, and `sluice status
  main` lists it as tried again by the next round

#### Scenario: A worktree's branch with no records

- **WHEN** a worktree held to `release`, a branch with no records, is
  held because its release failed
- **THEN** the overview prints `release · no records` followed by the
  worktree's held lines

### Requirement: Showing a held place changes nothing

Reading the overview, and any view drawn from it, SHALL run no release,
count no try and write nothing; a held place SHALL stay held until the
operator's `sluice release` asks for it (123, 61).

#### Scenario: Read many times

- **WHEN** `sluice overview --json --watch` runs for ten minutes while
  `sluice/try/main/48` is held
- **THEN** its release is never run, its tries stay as they were, and
  the branch's state and log are unchanged

### Requirement: A worktree sluice holds nothing for is released by the policy's release command

`sluice release` in a worktree of the repository that sluice holds no
ports, runs or record for SHALL have `sluice host` run the release
command named by the policy of the repository's default branch, read at
its current revision. It SHALL run it at the worktree's top as a held
worktree's release runs it: under the executor the policy's limits
choose, entering the toolchain alone, with a scratch its own record
names and no ports (95, 34, 56; rules core.10, core.30, core.46).

#### Scenario: A release that leaves a mark

- **WHEN** `sluice host` serves the repository, and a worktree on
  `unit/a`, in which `sluice exec` never ran, is released with
  `sluice release`, and `main`'s policy names a release command that
  writes the folder it runs in to a mark file
- **THEN** the mark names the worktree, the command says the worktree
  was released and exits 0, and `sluice status` lists no worktree held
  (`an_unheld_worktrees_release_runs_its_release_command` in
  `crates/sluice/tests/in_process/exec.rs`)

### Requirement: An unheld worktree's release answers as a held one's and keeps nothing

The release of a worktree sluice holds nothing for SHALL answer as a
held worktree's release does: `released` and exit 0 when the command
passed, and what the command printed and exit 1 when it failed. Either
way sluice SHALL keep nothing for the worktree once it answers, and a
release asked again SHALL run the command again (95, 123).

#### Scenario: A failing release

- **WHEN** `main`'s policy names a release command that prints
  `emulator still answers` and exits 3, and `sluice release` runs in a
  worktree sluice holds nothing for
- **THEN** the command exits 1 with `emulator still answers` in what it
  says, and `sluice status` lists no worktree held
  (`an_unheld_worktrees_release_runs_its_release_command`)

#### Scenario: Released again

- **WHEN** `sluice release` runs in a worktree whose place it has just
  released, and the policy still names a release command
- **THEN** the release command runs again, and the command says the
  worktree was released and exits 0
  (`release_runs_the_policys_release_command_once` in
  `crates/sluice/tests/in_process/cli.rs`)

### Requirement: Nothing to release only where no release command is named

In a worktree sluice holds nothing for, `sluice release` SHALL say
`nothing to release` and exit 0 only where the default branch's policy
names no release command, or where the folder is in no worktree of the
repository. Where the default branch or its policy cannot be read, the
release SHALL fail, exit 1, naming the branch and the words it was
refused with, and run nothing (rule core.10). `sluice host` SHALL read
the policy; the command SHALL read nothing.

#### Scenario: A policy that cannot be read

- **WHEN** `sluice host` serves the repository, `main`'s policy names a
  key sluice does not know, and `sluice release` runs in a worktree
  sluice holds nothing for
- **THEN** the command exits 1 naming `main`, and nothing is run
  (`an_unheld_worktrees_release_runs_its_release_command`)

#### Scenario: A policy that names no release command

- **WHEN** `sluice host` serves the repository, and `sluice release`
  runs in a worktree sluice holds nothing for, under a policy that names
  no release command
- **THEN** it says `nothing to release` and exits 0
  (`equip_adopts_nothing` in `crates/sluice/tests/equip_tools.rs`)

### Requirement: A checkout or a preview git no longer lists is gone

A combination's checkout or a preview, each made by sluice, SHALL be
read as gone when its directory is gone, and also when git no longer
lists its directory as a worktree of the repository, whether or not the
directory is still there. sluice SHALL match the directory by the
directory itself, never by how its path is spelled, and SHALL start no
process to read it. A reading that fails SHALL never be read as gone
(123; rule core.31).

#### Scenario: A checkout git stopped removing part way

- **WHEN** git's removal of `sluice/try/main/63` stopped part way, so
  its directory still holds the checkout's files while git no longer
  lists it as a worktree
- **THEN** the checkout is read as gone (`a_checkout_git_no_longer_lists_is_gone`
  in `crates/sluice/tests/profiles/places.rs`)

#### Scenario: A checkout git lists under another spelling of its path

- **WHEN** a checkout was made through a path that reaches the
  repository by a symbolic link, and git lists its directory by another
  spelling
- **THEN** the checkout is not read as gone
  (`a_checkout_git_no_longer_lists_is_gone`)

#### Scenario: A preview git no longer lists

- **WHEN** git no longer lists a preview's checkout as a worktree, and
  its directory is still there
- **THEN** `sluice previews` reads it as gone
  (`a_checkout_git_no_longer_lists_is_gone`), and the next pass frees it
  as any gone preview (`a_preview_whose_checkout_is_gone_is_freed` in
  `crates/sluice-conformance/tests/conformance/previews.rs`)

### Requirement: A worktree's place is gone only once its directory is

A worktree's place SHALL be read as gone only once the worktree's
directory is gone, whether or not git lists the worktree, so no round or
run releases the place of a worktree whose directory is still there
(123; rule core.16).

#### Scenario: A worktree git no longer lists

- **WHEN** git no longer lists an agent's worktree, which sluice holds a
  place for, and its directory is still there
- **THEN** its place is not read as gone, and no round or run releases
  it (`a_checkout_git_no_longer_lists_is_gone` in
  `crates/sluice/tests/profiles/places.rs`)

### Requirement: sluice removes what is left of a checkout git no longer lists

When sluice frees a checkout or a preview it made, by a round or by
`--accept-failure`, it SHALL remove the directory through git where git
lists it as a worktree, and otherwise SHALL remove what is left of the
directory itself, first making writable every directory in it that its
owner cannot write. A directory it still cannot remove SHALL be a
failure to free, named with the directory and what refused it, and the
checkout SHALL stay held with it (123).

#### Scenario: What git left of a checkout

- **WHEN** git no longer lists `sluice/try/main/63`, its directory still
  holds the checkout's files and a directory a check left read-only, and
  its run stored a release command
- **THEN** the release command runs once from its scratch directory, the
  directory is removed, git lists nothing there, its scratch directory
  and record are gone, and its ports go to the next checkout
  (`a_checkout_git_no_longer_lists_is_freed` in
  `crates/sluice/tests/profiles/places.rs`)

### Requirement: A checkout git left locked mid-way is undone

Where git lists a checkout sluice made as locked with the reason
`initializing`, which git writes while its `worktree add` is going and
which an add that never finished leaves, sluice SHALL unlock it, remove
it and prune git's entry of it before it makes the checkout again or
releases it. A checkout locked for any other reason SHALL be held, named
with git's words (123; record 0122; rule core.16).

#### Scenario: A release after an add that never finished

- **WHEN** `sluice/try/main/6`'s `git worktree add` was stopped part way,
  leaving the checkout locked `initializing`, and its release runs
- **THEN** the checkout is unlocked, removed and pruned, its record goes,
  and git lists it no more
  (`a_checkout_git_left_locked_initializing_is_released` in
  `crates/sluice/tests/profiles/places.rs`)

#### Scenario: Made again after an add that never finished

- **WHEN** a claimed run's checkout is found locked `initializing` as
  its run is started
- **THEN** it is undone and made again at the combination, and the run
  starts in it
  (`a_checkout_git_left_locked_initializing_is_made_again` in
  `crates/sluice/tests/profiles/places.rs`)

#### Scenario: Another lock

- **WHEN** a checkout sluice made is locked with the reason `kept by
  hand`
- **THEN** its release fails and holds it, naming the lock and its
  words, and nothing unlocks it
  (`a_checkout_locked_for_another_reason_is_held` in
  `crates/sluice/tests/profiles/places.rs`)

### Requirement: A pool's job releases its checkout before it ends

`sluice job run` SHALL keep the checkout it made for the job's own
steps, naming it in `--checkout`'s file, or, stopped, release it at
once. `sluice job release` SHALL release it after the repository's own
steps, on every pool, whatever they came to, by the release the policy
names, freeing its ports and scratch. A release that fails SHALL be said
in its output, exiting 1, and decide nothing of the run's outcome
(core.10; record 0016; 123).

#### Scenario: A run that passed

- **WHEN** `sluice job run --event <event> --checkout <file>` keeps its
  run's report
- **THEN** the checkout stands with its ports and scratch held, its
  release has not run, and `<file>` names it
  (`job_run_keeps_its_checkout_for_the_jobs_own_steps` in
  `crates/sluice/tests/in_process/cli.rs`)

#### Scenario: The release after the repository's own steps

- **WHEN** `sluice job release --checkout <file>` runs after that run,
  and `main`'s policy names a release command
- **THEN** the release command has run in the checkout, the checkout is
  gone, its ports and scratch are free and `<file>` is gone; and where
  the release fails, it is said in the output, the report stands, and
  the command exits 1 (`job_release_releases_the_kept_checkout` in
  `crates/sluice/tests/in_process/cli.rs`)

#### Scenario: Nothing kept

- **WHEN** `sluice job release --checkout <file>` runs where `<file>`
  does not exist
- **THEN** it releases nothing, says so and exits 0
  (`job_release_with_nothing_kept_releases_nothing` in
  `crates/sluice/tests/in_process/cli.rs`)

#### Scenario: A job stopped while its run goes

- **WHEN** `sluice job run` is stopped while its run's checks run
- **THEN** it ends the run's process group, runs the release, says it
  kept no report, writes no `--checkout` file, and exits
  (`job_run_stopped_releases_its_checkout` in
  `crates/sluice/tests/in_process/cli.rs`)

#### Scenario: The templates release last

- **WHEN** `sluice init actions` writes its workflows
- **THEN** each run job's last lines are its `# sluice:` lines, after
  its one step, sluice's action, whose post step frees the checkout
  after every other step of the job, and the workflows name no step of
  their own after the repository's
  (`each_run_job_leaves_room_for_the_repositorys_own_steps` in
  `crates/sluice/src/profiles/github/workflows.rs`)

### Requirement: A release with nothing to free makes nothing

A release in a worktree sluice holds nothing for, under a policy that
names no release command, SHALL read only: it SHALL make no record,
lock, scratch or folder, neither under the repository's git directory
nor under the user's scratch directory, and SHALL say
`nothing to release` and exit 0 (95; record 0120 as amended
2026-11-17; rule core.10).

#### Scenario: Nothing to free, nothing made

- **WHEN** `sluice release` runs in a worktree sluice holds nothing
  for, under a policy that names no release command, the user's
  scratch directory not yet made
- **THEN** it says `nothing to release` and exits 0, the user's scratch
  directory is still not made, and nothing under the repository's
  `sluice/` changed
  (`an_unheld_release_with_nothing_to_free_makes_nothing` in
  `crates/sluice/tests/in_process/exec.rs`)

### Requirement: A worktree's release with no sluice host frees nothing

Where no `sluice host` answers, `sluice release` of a worktree SHALL say that no sluice host answers and that nothing was released, and exit 0. It SHALL start no `sluice host`, open no repository, run no git, fetch nothing, ask no token and run no release command. (`a-worktrees-release-that-frees-nothing-writes-nothing-and-starts-no-host-process@654dbdd80fb0`, `clients-never-fetch-or-start-a-tool@8aa9c57f19b2`)

#### Scenario: No host answers

- **WHEN** no `sluice host` runs for the host's state folder, and `sluice release` runs in a worktree whose policy keeps `main` on a remote and names a release command
- **THEN** it says no sluice host answers and nothing was released, exits 0, the release command did not run, and no `sluice host` runs after it

### Requirement: A round's releases are one write

A round SHALL release the checkouts it releases together, and SHALL
write what became of all of them, with the runs it closes once their
checkouts are freed, in one write of the branch's records, never one
write for each checkout.

#### Scenario: Six checkouts in one write

- **WHEN** the first of six submissions under test on this host is
  withdrawn, which makes every combination of the chain obsolete
- **THEN** the round's release of their six checkouts is one write of
  `main`'s records, and its log holds `released` for each
  (`a_withdrawals_places_are_released_in_one_write` in
  `crates/sluice-core/src/step.rs`)

#### Scenario: An ended run's checkout and listed ones in one write

- **WHEN** one round of `main` finds a run of this host ended with its
  checkout still made, and two checkouts listed for release
- **THEN** one write of `main`'s records holds the three `released`
  lines and the run closed
  (`a_round_releases_ended_and_listed_places_in_one_write` in
  `crates/sluice-core/src/step.rs`)

### Requirement: A landing waits for no process that a check left

A round SHALL wait one second at most, in all, for what still runs in the
checkouts that it releases to end. A checkout where something goes on SHALL
be left to a later round, as no failure, each process keeping the grace it
has. It SHALL hold no landing. Until it is released, or its release fails,
the host SHALL start and claim no run of the branch
(`a-host-claims-no-run-while-a-place-it-left-stands@f8be9df479a4`).

#### Scenario: A server that ignores its end

- **WHEN** a combination passed, and a server that its check left goes on
  after `SIGTERM`
- **THEN** the round lands the combination, no run starts while the server
  goes on, and the round after it ended releases the checkout and starts the
  next run (`a_landing_waits_for_no_server_that_a_check_left` in
  `crates/sluice-core/src/step.rs`)

#### Scenario: A checkout that is released by name meanwhile

- **WHEN** a round began to end what a check left, and `sluice release <name>`
  frees the checkout before the next round
- **THEN** the checkout keeps its branch in play no more
  (`a_place_that_another_binding_freed_ends_no_more` in
  `crates/sluice/src/runs.rs`)

#### Scenario: A server that no kill ends

- **WHEN** rounds ask what a check left to end, and it goes on after
  `SIGKILL`
- **THEN** each round waits no longer than it may, and the release fails
  naming the process
  (`what_a_check_left_ends_over_more_than_one_ask` in
  `crates/sluice/src/runs.rs`)

### Requirement: A round releases for a bounded time

A round SHALL try releases for ten seconds at most from its first, and
SHALL always try the first. The checkouts it did not try SHALL stay
listed for its next round, and until a round has tried each, the host
SHALL start and claim no run of the branch. So a long release SHALL keep
no change of the repository waiting for more than one round.
(`a-long-release-keeps-no-ask-waiting-past-one-round@8c5938363245`)

#### Scenario: A long release goes on in the next round

- **WHEN** each release takes four seconds, and a withdrawal leaves six
  checkouts to release
- **THEN** the round after it releases some of them, writes them, and
  starts no run; the rounds after it release the rest; and the next
  starts the combinations formed again without the withdrawn submission
  (`a_round_releases_for_its_time_and_the_next_goes_on` in
  `crates/sluice-core/src/step.rs`)

#### Scenario: Ended runs and listed checkouts share one time

- **WHEN** each release takes four seconds, and one round of `main`
  finds three ended runs with their checkouts still made and three
  checkouts listed
- **THEN** that round tries three releases, starts and claims no run,
  and leaves the other three for the next round
  (`a_round_has_one_time_for_every_release` in
  `crates/sluice-core/src/step.rs`)

#### Scenario: An instance that does not lead the branch

- **WHEN** an instance that does not lead `main` finds, in one round,
  ended runs and left checkouts of its own, six in all, and each release
  takes four seconds
- **THEN** it tries three releases in that round, writes them in one
  write, and claims no run until a round has tried the rest
  (`an_instance_that_does_not_lead_has_one_time_for_every_release` in
  `crates/sluice-conformance/tests/conformance/peers.rs`)

#### Scenario: A status read while the release runs

- **WHEN** a status read comes after that withdrawal, the repository
  passed at once as `sluice host` passes it after a change
- **THEN** the read is answered before the round that releases ends, as
  current and with the submission withdrawn, and the repository's next
  passes release the rest
  (`a_status_read_is_answered_while_a_withdrawals_places_are_released` in
  `crates/sluice/src/host_process/tasks.rs`)
