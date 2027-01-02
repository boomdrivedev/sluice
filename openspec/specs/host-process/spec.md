# host-process Specification

## Purpose
sluice's one host process for each state folder, and so one for each user
by default: how a command reaches it or starts it, how it moves every repository's queues apart and holds
the host's bound, how it finds its repositories again, when it ends, and
how a newer sluice takes over, with nothing installed and nothing lost
when it stops, and how every read of a queue follows it (135, 129, 71,
150; rules core.31, core.25, core.49; record 0093).

## Requirements

### Requirement: A command that needs the queues moved reaches the host process or starts it

A command of sluice's that needs its host's queues moved, a submit among them, SHALL reach sluice's host process. Where none answers, it SHALL start one, unless the host's settings say `[daemon] managed = true`. Nothing SHALL be installed for this, and no policy key SHALL be needed (135, rule core.31, `the-service-manager-starts-each-resident@d0e66e466414`).

#### Scenario: A withdrawal with no host process running

- **WHEN** a submission's combination is under test, no host process
  runs, and `sluice withdraw` takes the submission out
- **THEN** a host process is running, and its next pass ends the run and
  releases the combination's checkout

### Requirement: A submit writes its submission and tells the host process

A submit, waiting or not, SHALL write its submission and then tell the
host process of it. A submit with `--no-wait` SHALL then return at once,
and a waiting one SHALL then follow the host process as `sluice wait`
does (135).

#### Scenario: A submit with no host process running

- **WHEN** no sluice process runs on a host, and an agent runs `sluice
  submit main --no-wait` in a repository whose `main` holds a policy
- **THEN** the submit exits 0 with the submission's number, a sluice host
  process is running, and that process lands the submission with no
  other command run

#### Scenario: Ten submits at once

- **WHEN** ten worktrees of one repository each run `sluice submit main
  --no-wait` at the same moment, with no host process running
- **THEN** each exits 0 with its own number, and exactly one host process
  runs on the host

### Requirement: One host process for each state folder

Each state folder, `$XDG_STATE_HOME/sluice`, SHALL have at most one sluice
host process, whatever repositories its commands run in, and so each user
on a host has one by default, with its own bound (135;
`sluice-never-limits-a-host-to-one-host-process`). A second `sluice host`
started for a folder whose first lives SHALL end at once and move nothing,
and a `sluice daemon` SHALL take the first's place or wait for it
(host-daemon).

#### Scenario: Two repositories, one process

- **WHEN** a submission is queued in repository A and another in
  repository B, by the same user, each with `--no-wait`
- **THEN** one host process runs, and it lands both

#### Scenario: A second host process

- **WHEN** a host process runs and `sluice host` is started by hand with
  the same state folder
- **THEN** the second exits at once, and the first goes on

### Requirement: No sluice host is refused for another state folder's

No lock, check or setting SHALL refuse a `sluice host` because another
runs for another state folder
(`sluice-never-limits-a-host-to-one-host-process`).

#### Scenario: Two state folders

- **WHEN** two installs on one computer have two state folders, and the
  service of each runs
- **THEN** both go on, each answering for its own folder
  (`a_branch_deleted_from_another_installs_shell_leaves_that_install_as_it_was`
  in `crates/sluice/tests/end_to_end/git.rs`)

### Requirement: Each repository's queues are moved apart

The host process SHALL move every repository it holds, each in a task of
its own, so a branch it cannot read, a refused policy or a slow fetch in
one repository holds no round of another (26). A fault in one
repository's task SHALL end only that task. The task SHALL be started
again at the next tick, and the fault SHALL be written to the host
process's log with the repository named.

#### Scenario: One repository's policy is refused

- **WHEN** repository A's `main` holds a policy sluice refuses, and a
  submission is queued on repository B's `main`
- **THEN** B's submission lands, and the overview of A shows the refusal
  in its words

### Requirement: The host process's look at an idle repository holds no command

The host process's look at a repository it holds no task for SHALL hold
neither a command's connection nor another repository's look while that
repository's remote is slow to answer, and SHALL pass a spent allowance
by rather than wait it out (129, 134; rule core.29).

#### Scenario: An idle repository's remote does not answer

- **WHEN** the host process looks at idle repository A, whose branches
  are on a remote that does not answer, and a command in repository B
  reaches the host process
- **THEN** B's command is answered at once, and A is given a task only
  once its look ends and finds work in play

### Requirement: A pass reads a branch while a combination is under test

At each of its passes of a repository, the host process SHALL run a
round for every branch whose records hold a submission queued, a
combination under test or a checkout waiting to be released, even when no
submission of it is queued, so a run is read and an obsolete combination
dropped at its next pass. Whether a branch is in play SHALL be read from
its records alone, and a branch with nothing in play SHALL cost the pass
its records' read alone (129; rule core.31).

#### Scenario: The queue emptied while a run went on

- **WHEN** the one submission on `main` is withdrawn while its
  combination is under test, and nothing else is queued
- **THEN** the host process's next pass runs a round for `main`, which
  ends the run and releases its checkout

#### Scenario: Nothing under test and nothing queued

- **WHEN** `main`'s records hold no submission in the queue, no
  combination under test and no checkout to release
- **THEN** the host process's pass runs no round for `main` and reads no
  revision or file of it

### Requirement: sluice step is one round of the host process

`sluice step <branch>` SHALL ask the host process for one round of the
branch, starting it where none answers, and SHALL print that round's
outcome, its releases and its hold as it prints them today, as text or
under `--json`, with the same exits, and every warning the round's
intake met on stderr. The round SHALL be the one a pass of the host
process runs for the branch, so a step and a pass behave alike (rule
core.14).

#### Scenario: A step with a submission queued

- **WHEN** `main` has one submission queued and nothing under test, and
  `sluice step main --json` runs
- **THEN** it prints one document with `"outcome": "stepped"`, `main`'s
  records hold the submission's combination, and the round ran in the
  host process

#### Scenario: A step whose intake met a request it cannot read

- **WHEN** main takes pull requests, the host keeps it, GitHub serves no
  head for `#12`, and `sluice step main --json` runs
- **THEN** it prints `sluice: warning: taking in main's pull requests:
  pull/12:` and the failed fetch on stderr, and its document on stdout

### Requirement: The host process finds its repositories again from an index

Every command of sluice's that finds a repository has sluice, records or
a policy at a revision the host holds, SHALL add the repository to an
index in the host's state where it is not there yet. A host process
SHALL find the repositories it holds in that index when it starts, and
SHALL move each that has work in play, whichever repository the command
that started it ran in. A repository whose directory is gone, or which
has no sluice, SHALL be taken out of the index (135).

#### Scenario: Started from another repository

- **WHEN** repository A has a submission queued, no host process runs,
  and `sluice submit main --no-wait` runs in repository B
- **THEN** the host process that starts lands both A's submission and
  B's

#### Scenario: A repository removed

- **WHEN** a repository in the index is deleted from disk
- **THEN** the host process takes it out of the index at its next tick,
  and runs no task for it

### Requirement: The host process ends once nothing is in play and nothing follows it

The host process SHALL end once no repository it holds has work in play and nothing follows it, unless it is a daemon or a `host.toml` attaches it to a drive. Work in play is a submission queued or under test, a checkout to release or a preview to drop. A follower is a watch, a wait or a `sluice run`. A run waiting for room or holding it from its count to its start keeps it too. It SHALL end at its next tick once its state folder is gone. A command that meets it ending SHALL start another (135).

#### Scenario: The queue empties

- **WHEN** the one submission queued on a host lands, and nothing
  follows the host process
- **THEN** the host process has ended within two ticks of the landing

#### Scenario: A watch keeps it

- **WHEN** `sluice overview --json --watch` runs in a repository with
  nothing queued
- **THEN** the host process runs for as long as the watch does, and ends
  within two ticks of the watch's end

#### Scenario: The state folder is removed

- **WHEN** a host process runs with work in play and its state folder is
  deleted
- **THEN** it has ended within two ticks, and its socket is gone

#### Scenario: A daemon's queues empty

- **WHEN** the one submission queued on a host whose host process is
  `sluice daemon` lands, and nothing follows it
- **THEN** the daemon still runs three ticks after the landing
  (`an_idle_daemon_keeps_running` in `crates/sluice/tests/host_process.rs`)

#### Scenario: An attached host's queues empty

- **WHEN** the one submission queued on a host whose account's `host.toml` names the drive `d1` lands, and nothing follows the host process, which is no daemon
- **THEN** the host process still runs three ticks after the landing, and ends within two ticks once that `host.toml` is removed

### Requirement: A host process that stops loses nothing

The host process SHALL keep nothing that the records and the host's state do not hold. A run SHALL end with the host process that owns it, unless a hand-over passes it on. The next host process SHALL carry the work on from the records, and SHALL run no check again for a combination that has a result.

Before: a run continued after its host process ended. Now: a run ends with its owner. (`sluices-runs-end-with-its-host-process@e814b716f3b1`)

#### Scenario: Killed while a combination is under test

- **WHEN** the host process is killed while a combination's checks run, and `sluice status main` then runs
- **THEN** a host process is running again, and it ended the checks' process group before it started a worker
- **AND** the run has no outcome, and the combination is tested again

#### Scenario: A result read before the kill

- **WHEN** a combination's checks ended with a result, and the host process is killed before it lands the combination
- **THEN** the next host process lands the combination with no check run again

### Requirement: The host process carries nothing of the command that started it

The host process SHALL start with the host's own environment and SHALL
keep none of the starting command's repository, worktree, index,
multiplexer session or preview, nor its working folder. A run SHALL be equipped
from its repository's policy (147), never from the environment of the
command that started the host process (135).

#### Scenario: Started from inside a hook and a pane

- **WHEN** `sluice submit main --no-wait` runs with `GIT_DIR`,
  `GIT_WORK_TREE`, `HERDR_PANE_ID` and `HERDR_SOCKET_PATH` set, and
  starts the host process
- **THEN** the combination's checks run with none of those variables
  set, and the host process's working folder is `/`

### Requirement: A newer sluice's command has an older host process hand over

A newer sluice's command SHALL have an older host process hand over. The older process SHALL finish each task's round. It SHALL then start the newer sluice in its place, with the same pid and its workers. It SHALL hand it the host's lock, the start lock and its two sockets. No other process SHALL get the lock between the two. Where the older process ends instead, the command SHALL start its own (`sluices-runs-end-with-its-host-process@e814b716f3b1`).

#### Scenario: The host's sluice is upgraded

- **WHEN** a host process of sluice 0.71.0 runs, and a submit of sluice 0.72.0 runs on the host
- **THEN** a 0.72.0 host process answers with the pid of the 0.71.0 process, and the submission lands

#### Scenario: A round that outlasts a start's wait

- **WHEN** a 0.72.0 command asks a 0.71.0 host process to hand over
- **AND** the process ends after one of its tasks takes twelve seconds to finish its round
- **THEN** the command waits for the 0.71.0 process to end, and then reaches a 0.72.0 host process of its own start

#### Scenario: Another process asks for the lock during the hand-over

- **WHEN** a newer command has a host process hand over, and another process asks for the host's lock all through the hand-over
- **THEN** that process never gets the lock
- **AND** the host process that answers has the first pid and a later `since`
  (`a_host_process_starting_afresh_in_place_keeps_the_hosts_lock` in
  `crates/sluice/tests/host_process.rs`)

### Requirement: The overview names the host process and the runs waiting

`sluice overview --json` SHALL give `host_process`, the host process's
`version`, `pid`, `since` and `daemon`, or null where none answers,
beside `host`, the host's name. Its `room` SHALL give `waiting`, the runs
waiting for room by kind, `turn`, whose the next room a combination and
a session both want is, `queue` or `sessions`, and `repositories`, each
repository's runs under test and runs waiting. `sluice status` with no
target SHALL print the same room on its line (150, 71).

#### Scenario: A session's check waits behind a combination

- **WHEN** the bound is one, a combination's run holds it, and `sluice
  exec main` waits for room
- **THEN** `sluice overview --json` gives `room.waiting.sessions` 1 and
  `host_process.pid` the host process's pid

#### Scenario: Two repositories' runs

- **WHEN** repository A has two runs under test and repository B has one
  combination waiting for room
- **THEN** `sluice overview --json` in either repository gives
  `room.repositories` with A's two runs under test and B's one waiting

#### Scenario: A daemon

- **WHEN** `sluice daemon` runs, and `sluice overview --json` runs in a
  repository
- **THEN** it gives `host_process.daemon` true and `host_process.pid` the
  daemon's pid; with a host process a wait started, `host_process.daemon`
  is false
  (`the_overview_names_a_daemon` in `crates/sluice/tests/host_process.rs`)

### Requirement: The host process reads each result once and answers by key

The host process SHALL read each result and each signed run record once
for its life, and verify each signature once. It SHALL answer a gate, a
status, a verdict and a session run by the keys and combinations that
they ask for. A command SHALL get results only from the host process.
Where none answers, the command SHALL exit 3.

Before: a command that could not ask the host process read the results
itself. Now: it exits 3. (`reads-go-through-the-resident@69134e5825d7`)

#### Scenario: A signed record verified once

- **WHEN** a branch has signers and a remote with forty signed run
  records, and the host process passes the repository ten times
- **AND** `sluice status <n>` runs three times for a submission under
  test
- **THEN** each of the forty records was verified once, and no command
  verified any

#### Scenario: A status reads what it asks for

- **WHEN** the repository's results log holds results of two hundred
  combinations
- **AND** `sluice status <n> --json` runs for a submission whose
  combination has three results
- **THEN** the status shows the three, and the command read no line of
  the results log itself

#### Scenario: A result recorded after the index was read

- **WHEN** the host process read the results log, and a run then records
  a pass under a key
- **THEN** the next gate that asks for that key reads the pass
- **AND** the host process read the log from the point where it last
  read it

#### Scenario: Results with no host process that answers

- **WHEN** a `sluice exec` needs the results of a key, and no host
  process answers it
- **THEN** it says that sluice's host process did not answer, reads no
  line of the results log, and exits 3

### Requirement: A newer host process names the sluice to run for an older command's request

A host process SHALL answer only the requests of its own release. It SHALL answer a request of an older command that it does not know with an error. The error SHALL name both versions and the sluice to run. (`never-break-an-existing-client@b539ef8e2413`)

Before: a newer host process answered each request that an older command sends. Now: it answers only the requests of its own release, and names the sluice to run for any other.

#### Scenario: An older command asks what a newer host process does not know

- **WHEN** a command of sluice 0.71.0 sends a request that a host process of sluice 9.0.0 does not know
- **THEN** the command gets an error that names both versions and tells it to run sluice 9.0.0

### Requirement: A host process records the newest sluice that has run

Each host process SHALL record, as it starts, the newest sluice that has run as the host process of its state folder, in `host/newest`, with its version and its executable. It SHALL raise the record and never lower it. (`a-newer-command-replaces-an-older-host-process`)

#### Scenario: A host process starts

- **WHEN** a host process starts, and `host/newest` cannot be read
- **THEN** `host/newest` names the host process's version and its executable

### Requirement: A sluice older than the newest host process that has run starts no host process

A command, `sluice host` or `sluice daemon` of a sluice older than `host/newest` SHALL start no host process. It SHALL exit 3, and its words SHALL name its own version, the newer version, the sluice to run and the file to remove to run the older one. `sluice daemon` SHALL ask no host process to hand over first. (`a-newer-command-replaces-an-older-host-process`)

#### Scenario: An older command finds no host process answering

- **WHEN** `host/newest` names sluice 9.0.0, no host process answers, and an `overview --json` of an older sluice runs
- **THEN** it starts no host process, exits 3, and says that it starts no host process, that sluice 9.0.0 has run, that sluice 9.0.0 or newer is the one to run, and which file to remove

#### Scenario: An older `sluice host` or `sluice daemon` starts

- **WHEN** `host/newest` names sluice 9.0.0, and `sluice host` or `sluice daemon` of an older sluice starts
- **THEN** each exits 3 with the same words on its standard error, and the host's lock stays free

#### Scenario: An older daemon starts while a newer host process runs

- **WHEN** a host process runs, `host/newest` names sluice 9.0.0, and `sluice daemon` of an older sluice starts
- **THEN** the daemon asks the host process nothing and exits 3, and the host process answers with its pid and its `since` as before

### Requirement: A command older than the newest host process that has run asks for no hand-over

A command older than `host/newest` SHALL ask for no hand-over, and SHALL use the host process that answers as it is. `sluice hand-over` of such a sluice SHALL ask nothing and exit 3, with the words of a sluice that starts no host process. (`a-newer-command-replaces-an-older-host-process`)

#### Scenario: A command between the host process and the newest

- **WHEN** a host process of sluice 0.0.0 runs, `host/newest` names sluice 9.0.0, and a command of sluice 1.0.0 reaches the host process
- **THEN** it asks for no hand-over, and uses the host process with its pid and its `since` as before

#### Scenario: An older `sluice hand-over`

- **WHEN** a host process runs, `host/newest` names sluice 9.0.0, and `sluice hand-over` of an older sluice runs
- **THEN** it asks nothing and exits 3 with those words, and the host process answers with its pid and its `since` as before

### Requirement: A host process hands over to no sluice older than the newest that has run

A host process SHALL refuse a hand-over, and a daemon's ask to end, from a sluice older than `host/newest` or than itself. It SHALL answer with an error that names both versions, say so in its log, and go on as it was. A command whose hand-over gets an error SHALL fail at once with the error's words. (`a-newer-command-replaces-an-older-host-process`)

#### Scenario: An older sluice asks a host process to hand over

- **WHEN** `host/newest` names sluice 9.0.0, and a connection that says sluice 1.0.0 asks the host process to hand over, or to end for a daemon
- **THEN** the host process answers with an error that names sluice 1.0.0 and sluice 9.0.0, its log says so, and it answers with its pid and its `since` as before

#### Scenario: A newer command's hand-over is refused

- **WHEN** a command of sluice 0.72.0 asks a host process of sluice 0.71.0 to hand over, and the host process answers with an error
- **THEN** the command fails at once with the error's words, and waits for no hand-over

### Requirement: A wait's step is at the wait's time where sluice host passes only when asked

Each step that a wait asks of `sluice host` SHALL carry the wait's time. Where `sluice host` passes only when asked, it SHALL run the step at that time. It runs a pass at the time of the command that asks it in the same way. Elsewhere it SHALL run the step at its own time.

#### Scenario: A wait that skips its pauses

- **WHEN** `sluice host` passes only when asked, and it read a pull request before a wait began
- **AND** the wait follows that request for one minute of its clock, and skips its pauses
- **THEN** `sluice host` reads the request from GitHub one to four times (`a_wait_reads_its_pull_request_once_in_a_quarter_of_the_interval` in `crates/sluice/tests/profiles/pull_requests.rs`)

### Requirement: A command starts no host process where the service manager keeps the daemon

Where `[daemon] managed` is true and no host process answers, a command SHALL start no host process. It SHALL fail at once, its words naming the socket, the setting and the log. The git hook SHALL fail the same way (`clients-never-fetch-or-start-a-tool@8aa9c57f19b2`).

Before: a command started one wherever none answered. Now: it starts none there.

#### Scenario: No daemon answers where the service manager keeps it

- **WHEN** the host's settings say `[daemon] managed = true`, no host process runs, and a command reaches for one
- **THEN** the command fails at once, its words naming the socket, `[daemon] managed` and the host process's log
- **AND** no host process runs after it

#### Scenario: A daemon answers where the service manager keeps it

- **WHEN** the host's settings say `[daemon] managed = true`, and a host process answers
- **THEN** the command reaches that host process

### Requirement: A command reads [daemon] managed alone

A command SHALL read `[daemon] managed` alone of the host's settings file, and pass over every other table. A file that is not there, or that the command cannot read, SHALL give false.

#### Scenario: A settings file with other tables

- **WHEN** the host's settings hold `[runs]` and `[forge]` but no `[daemon]`, and no host process runs
- **THEN** a command starts the host process, and the host process answers

### Requirement: A command starts the host process through process-wrap

A command SHALL start the host process through process-wrap, in a session of its own. It SHALL reap the process if the process ends while the command runs (`each-worker-starts-through-process-wrap@025fae162990`).

Before: the command wrote a `setsid` of its own in the child. Now: process-wrap makes the session.

#### Scenario: A started host process is in a session of its own

- **WHEN** no host process runs, and a command starts one
- **THEN** the host process leads a session of its own, apart from the command's

### Requirement: A command stops sluice host and waits for its end

`sluice host --stop` SHALL ask the host process of the user's state folder to end, as its service manager's stop ends it, and SHALL return once that host process has exited. The host process SHALL end each of its workers before it exits. Where no host process runs, the command SHALL exit 0 at once and SHALL start none. (`workers-end-with-their-owner@292e869158d6`, `sluices-runs-end-with-its-host-process@e814b716f3b1`)

#### Scenario: A stop while a combination is under test

- **WHEN** `sluice host` runs a combination's checks, and `sluice host --stop` runs
- **THEN** the command exits 0 once the host process has exited, and no process of the checks runs

#### Scenario: No host process

- **WHEN** no host process runs, and `sluice host --stop` runs
- **THEN** the command exits 0 at once, and no host process runs after it

### Requirement: A command's hello gives its version, its revision and its build

A command SHALL say in its hello its version, empty where its package
names none, its revision and its build. `host/version` SHALL name the
host process's revision and build beside its version, pid and start. The
overview's `host_process` SHALL give `revision` and `build`, and
`version` null where the host process has no version.
(`a-tool-reads-its-version-from-the-package-that-installed-it@41afd6e985c5`)

#### Scenario: A sluice with a version

- **WHEN** a copy of sluice whose `sluice.version` holds `9.8.7` starts
  the host process with `sluice daemon`
- **THEN** its hello says `9.8.7`, its revision and its build
- **AND** `host_process` gives `version` `9.8.7`, and the revision and
  build that `sluice --version` names
  (`the_hello_names_the_version_the_revision_and_the_build` in
  `crates/sluice/tests/end_to_end/resident.rs`)

#### Scenario: A sluice of no version

- **WHEN** a sluice whose folder holds no `sluice.version` starts the
  host process
- **THEN** its hello's version is empty, and `host_process.version` is
  null beside its revision and build

### Requirement: A sluice of no version counts older than every version

A sluice of no version SHALL count older than every version, and as old
as another of no version. It SHALL ask no host process to hand over or
to end. It SHALL use the host process that answers as it is. It SHALL
start a host process only where `host/newest` names no version. Where it
starts none, its words SHALL call it a sluice of no version and name its
revision.
(`a-tool-reads-its-version-from-the-package-that-installed-it@41afd6e985c5`)

#### Scenario: A versioned host process answers

- **WHEN** a host process of sluice 9.0.0 answers, and a command of a
  sluice of no version runs
- **THEN** the command asks for no hand-over, and uses the host process
  with its pid and its `since` as before
  (`a_sluice_of_no_version_uses_a_versioned_host_process_as_it_is` in
  `crates/sluice/tests/end_to_end/resident.rs`)

#### Scenario: A versioned host process has run, and none answers

- **WHEN** `host/newest` names sluice 9.0.0, no host process answers, and
  `sluice host` of a sluice of no version runs
- **THEN** it starts no host process and exits 3, saying that a sluice of
  no version, at its revision, starts no host process where sluice 9.0.0
  has run, and which file to remove

#### Scenario: No versioned host process has run

- **WHEN** `host/newest` is absent, or names no version, and `sluice
  daemon` of a sluice of no version runs
- **THEN** it starts the host process, and the overview gives its pid

#### Scenario: An ask to hand over or to end

- **WHEN** a connection of a sluice of no version asks a host process of
  sluice 9.0.0 to hand over, or a `sluice daemon` of no version asks it
  to end
- **THEN** the host process answers with an error that names sluice 9.0.0
  and a sluice of no version, and goes on as it was

### Requirement: The status shows the line of waiting runs in its order

`sluice status` with no target SHALL print, after the host's line, one
line for each session's or preview's run that waits for room on the host,
first to start first: its place in the line, its worktree, or its preview
and repository, and its branch. `sluice status --json` and `sluice
overview --json` SHALL give the same runs in the same order as
`room.in_line`, each with its `repository`, `worktree` and `branch`, and
an empty list where none waits or no host process answers.

#### Scenario: Three runs of two worktrees wait

- **WHEN** the host is full, and two `sluice exec main` of worktree `/w/a`
  wait, then one of worktree `/w/b`, and `/w/a`'s first run starts
- **THEN** `sluice status` prints `waiting 1: /w/b → main` and then
  `waiting 2: /w/a → main`, and `room.in_line` gives `/w/b` and then
  `/w/a` in both documents
  (`the_status_lists_the_line_in_its_order` in
  `crates/sluice/tests/in_process/cli.rs`)

#### Scenario: A preview waits

- **WHEN** the command of the preview `preview/0a1b2c3d4e5f` of `main` in
  the repository `/r/app/.git` waits alone for room
- **THEN** `sluice status` prints `waiting 1: preview/0a1b2c3d4e5f of
  /r/app/.git → main`
  (`a_waiting_preview_is_named_with_its_repository` in
  `crates/sluice/src/overview.rs`)

#### Scenario: Only a combination waits

- **WHEN** a combination's run waits for room and no session's or
  preview's run does
- **THEN** `sluice status` prints no `waiting 1:` line, and
  `room.in_line` is empty
  (`a_waiting_combination_is_not_in_the_line` in
  `crates/sluice/src/overview.rs`)

### Requirement: The status names each combination that waits for room and why

`sluice status` with no target SHALL print, after the host's line, one
line for each branch whose combination waits for room on the host, of any
repository, in the order in which they start: its place, branch,
repository, since when it waits, and why. `sluice status --json` and
`sluice overview --json` SHALL give the same in the same order as
`room.combinations`, an empty list where none waits or no host process
answers.

#### Scenario: The fewest runs first

- **WHEN** repository `/r/a.git` has two runs under test and `/r/b.git`
  one, the host is full, and `main` of each has a combination that waits
- **THEN** `sluice status` prints `combination 1: main of /r/b.git · since
  <time> · 1 run of its repository under test` and then `combination 2:
  main of /r/a.git · since <time> · 2 runs of its repository under test`
  (`the_status_says_why_each_combination_waits` in
  `crates/sluice/src/overview.rs`)

#### Scenario: A document that a watch follows

- **WHEN** a combination waits, and the overview is read twice with no
  change of the room between
- **THEN** both documents give the same `room.combinations`
  (`the_waiting_combinations_read_the_same_until_the_room_changes` in
  `crates/sluice/src/overview.rs`)

#### Scenario: No host process answers

- **WHEN** no host process answers `sluice status --json`
- **THEN** `room.combinations` is an empty list

### Requirement: The status says when a take that goes last gets its turn

For a run that goes last, the line SHALL name the base that it takes in
and the time until which it goes last, and once that time is past, that
each second part goes to it. For a run whose repository's pass has run for
five minutes, it SHALL say that no room is kept for it.

#### Scenario: A take before its hour

- **WHEN** a take of `main` into `bolt/x` waits, nobody waits for it, and
  the landing that it carries was at 13:40
- **THEN** its line ends `takes main in and nobody waits for it: it goes
  last until 2026-12-29T14:40:00Z`, and its entry gives `why` as
  `goes_last`, `takes` as `main` and `hour_ends_at` as that time
  (`the_status_says_until_when_a_take_goes_last` in
  `crates/sluice/src/overview.rs`)

#### Scenario: A take past its hour

- **WHEN** the same take still waits at 14:41
- **THEN** its line ends `takes main in: each second part goes to it`, and
  its `why` is `second_part`
  (`the_status_says_until_when_a_take_goes_last` in
  `crates/sluice/src/overview.rs`)

#### Scenario: A long pass

- **WHEN** a pass of a repository whose combination waits has run for five
  minutes
- **THEN** its line ends `its repository's pass has run for 5 minutes: no
  room is kept for it`, and its `why` is `long_pass`
  (`the_status_says_that_a_long_pass_keeps_no_room` in
  `crates/sluice/src/overview.rs`)

### Requirement: A read that is answered well is no line of the host's log

The host process SHALL write one line to `host/log` for each start and end of it, each change that it makes and each command that it runs. It SHALL write a refusal and a failure with its reason, and a read of ten seconds or more with its time. It SHALL write no line for a read that is answered well in less.

Before: each read was a line. Now: only one that failed or was slow is.

#### Scenario: A listener reads the overview

- **WHEN** a daemon answers five overviews of a repository
- **THEN** its log has its start with its version, its end, and no line of an overview (`a_daemons_log_holds_no_line_for_a_read_that_is_answered` in `crates/sluice/tests/end_to_end/commands.rs`)

### Requirement: What fails the same way again is one line and then a count

Where a failure, a refusal or a slow read comes again the same way, the host process SHALL write it once. It SHALL then write how often it came again, once an hour while it comes and once as the process ends or starts afresh. One that did not come for an hour SHALL be new when it comes next.

#### Scenario: A listener that fails again and again

- **WHEN** a listener asks for the overview of a folder in no repository five times
- **THEN** the log has one line with the reason, and as the daemon ends one that says it came again 4 times

### Requirement: The host's log is turned over at a size

The host process SHALL turn `host/log` over at 16 MiB: it becomes `host/log.1`, each kept one moves on by one, and the oldest of four goes. It SHALL do so as it starts too, where the log is that big already. It SHALL delete nothing of the log that it turns over. A process that starts SHALL write on in a smaller log. Neither number is a setting.

Before: the log had no end within one process. Now: it is turned over.

#### Scenario: A log that is too big already

- **WHEN** a daemon starts and `host/log` is over 16 MiB
- **THEN** `host/log.1` holds all of it, and `host/log` begins with this start (`a_log_that_is_too_big_is_turned_over_at_the_next_start` in `crates/sluice/tests/end_to_end/commands.rs`)

### Requirement: A log that the service manager opened is turned over in place

Where the file that `sluice daemon` was given for its output is 16 MiB or more as it starts, the daemon SHALL copy it to a file beside it, named with `.1`, and empty it only once the copy is whole. It SHALL keep the file itself, which the service manager holds. A pipe, a journal or a terminal SHALL stay as it is.

#### Scenario: launchd's file

- **WHEN** the daemon starts, and launchd's `sluice-daemon.log` is over 16 MiB
- **THEN** `sluice-daemon.log.1` holds what it held, and what the daemon says next is in the same file, emptied

### Requirement: The host's log holds no secret and no variable of a caller

A line of the host's log SHALL hold no variable of the environment of the command that asked, and no argument of a command that `sluice exec` runs. What reads as a secret, and the user of an address, SHALL be taken out of each line (`no-tool-repeats-a-secret-or-a-private-name@05fee066a88b`).

Before: a line held the request whole, a token of `sluice forge check` in it. Now: it holds neither.

#### Scenario: A forge check with a token

- **WHEN** `sluice forge check` asks the daemon with `GH_TOKEN` set
- **THEN** no line of the log holds its value
