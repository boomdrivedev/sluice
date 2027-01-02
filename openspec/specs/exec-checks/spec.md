# exec-checks Specification

## Purpose
An agent's own checks (`sluice exec`) shown as load on the host: the
tasks its run keeps while it goes, the host's room against its bound,
what a finished check is worth, and when checks hold the queue back.

## Requirements

### Requirement: A check's tasks are kept while it runs

While a session run goes, `sluice exec` SHALL keep on its record in the
host's state the run's tasks, as its runner gives them, rewritten when
they change, and the command of a run of a command; a run of a command
SHALL have no tasks. The record SHALL go when the run ends, as it does
today. Keeping them SHALL write nothing to any branch's records.

#### Scenario: Tasks fill as the check goes

- **WHEN** an agent runs `sluice exec main` in a clean worktree under the
  moon runner, and one of its two tasks has ended
- **THEN** the run's record in the host's state lists both tasks, one
  `passed` and one `running`

#### Scenario: A command's run

- **WHEN** an agent runs `sluice exec main -- cargo test`
- **THEN** the record names the command `cargo test` and lists no tasks

#### Scenario: No branch's version moves

- **WHEN** a session run's tasks are rewritten three times
- **THEN** every branch's records keep their version

### Requirement: The overview shows a check on its worktree

`sluice overview --json` SHALL give each entry of `sessions[]` whose
worktree has a session run going a `run`, `{started, command?, tasks[]}`:
when it started, the command of a run of a command, and the tasks kept
for it, absent when none were. An entry with no run going SHALL have no
`run`. The text form SHALL list each such run as `checking <worktree> →
<branch>` with its count of ended tasks and when it started.

#### Scenario: A check under way

- **WHEN** a worktree of the repository is running its checks against
  `main`, three of eight tasks ended
- **THEN** its `sessions[]` entry has `run.started`, and `run.tasks` lists
  eight tasks, three of them ended

#### Scenario: A command

- **WHEN** a worktree is running `sluice exec main -- ./scripts/e2e.sh`
- **THEN** its entry's `run` names `command` and has no `tasks`

#### Scenario: The watch prints when a task ends

- **WHEN** `sluice overview --json --watch` is running and a task of a
  session run ends
- **THEN** the watch prints the document again

### Requirement: A check that is starting is going

A session run SHALL be going from its start, while its supervisor has not
yet taken it, and the start of another run SHALL NOT remove its record. A
run whose start failed, or that was ended, SHALL NOT be going.

#### Scenario: Another check starts while a check is starting

- **WHEN** the supervisor of one worktree's run has not yet taken its
  run, and another worktree's run starts
- **THEN** the `sessions[]` entry of each of the two has a `run`

#### Scenario: A check whose start failed

- **WHEN** the supervisor of a worktree's run fails to start
- **THEN** the worktree's `sessions[]` entry has no `run`

### Requirement: The overview gives the host's room

`sluice overview --json` SHALL give a top-level `room`, `{bound, queue,
sessions, reserve}`: the host's `[runs] max`, the submissions' runs
running on the host, every repository's, the session runs on the host,
and the even shares kept from session runs (session-runs-1 clause 91;
71). `sluice exec` SHALL start a session run only where its cost fits
the room's `cores` and `memory` left, less the part of the reserve the
submissions' runs don't hold, so the two read the same numbers.

#### Scenario: Room

- **WHEN** the allocation is twelve cores with `max = 3` and none
  reserved, no cost is declared, `main` has 2 combinations under test and
  one agent's checks are running
- **THEN** `room` is `{bound: 3, queue: 2, sessions: 1, reserve: 0}`
  beside its `cores` and `memory`

#### Scenario: Another repository's check

- **WHEN** an agent in another repository on the host is running its
  checks
- **THEN** `room.sessions` counts it and no entry of `sessions[]` has its
  `run`

#### Scenario: Another repository's submission

- **WHEN** another repository on the host has one combination's run
  running
- **THEN** `room.queue` counts it, and no branch of this repository shows
  it under test

#### Scenario: An agent waits on another repository's queue

- **WHEN** the allocation holds two runs of the even share (`max = 2`)
  with none reserved and no cost declared, and two other repositories
  each have one combination's run running
- **THEN** `sluice exec` prints `waiting: the host is full` and starts
  once one of them ends

### Requirement: The counts say when checks hold the queue back

The counts line of `sluice`, `sluice status <branch>` and `sluice
overview` SHALL add `· held back by 1 agent's checks`, or `· held back
by N agents' checks`, to a branch when the host has no room for a run of
the even share, at least one session run holds room, and that branch has
a submission queued while fewer of its candidates are under test than
its window; and SHALL add nothing otherwise.

#### Scenario: Held back

- **WHEN** the allocation holds three runs of the even share, `main`
  tests 2 combinations of a window of 3 with a third submission queued,
  and one agent's checks of the even share are running
- **THEN** `main`'s line reads `testing 2 at once (up to 3) · held back
  by 1 agent's checks`

#### Scenario: Not held back

- **WHEN** an agent's checks are running and the host has room for a run
  of the even share
- **THEN** the line says nothing of checks

#### Scenario: A build and a check leave less than the even share

- **WHEN** the allocation is twelve cores with an even share of four, a
  combination's run costing eight cores is under test, an agent's checks
  costing one core are running, and `main` has a submission queued with
  room in its window
- **THEN** `main`'s line ends `· held back by 1 agent's checks`, though
  only two runs hold room

### Requirement: Checks decide nothing

A session run's tasks, command and `room` SHALL be read by no round,
gate, verdict, blame or replay, and SHALL never be a run or a result
(16, 38; rules core.7, core.9, core.18).

#### Scenario: A task reads failed

- **WHEN** a session run's task reads `failed` while the run goes, and
  the run ends passing
- **THEN** its recorded results and `last_result` are those of the
  finished run

### Requirement: A worktree's checks are those its own changes affect

`sluice exec <branch>` SHALL run the branch's required checks that the
worktree's own changes affect, with what depends on them (36). Its own
changes SHALL be the files that differ between the merge base of its
head and the branch's revision and the worktree as it stands. Every path
it holds beyond its head SHALL count among them, and so SHALL an
untracked file git does not ignore. The branch's commits since that
merge base SHALL never count as the worktree's.

#### Scenario: The branch moved on

- **WHEN** a worktree cut from `bolt/x` committed a change to `b/lib`
  alone, and `bolt/x` has since landed changes to `a/lib` and
  `a/moon.yml`
- **THEN** `sluice exec bolt/x` runs `b:test` and does not run `a:test`

#### Scenario: An edit not committed

- **WHEN** a worktree whose head is `bolt/x`'s revision holds an
  unstaged change to `a/lib`
- **THEN** `sluice exec bolt/x` runs `a:test`, does not run `b:test`,
  and says `not recorded: worktree is not clean`

#### Scenario: A file not yet tracked

- **WHEN** a worktree whose head is `bolt/x`'s revision holds an
  untracked file `b/new` that git does not ignore
- **THEN** `sluice exec bolt/x` runs `b:test` and does not run `a:test`

#### Scenario: Nothing of its own

- **WHEN** a worktree holds exactly `bolt/x`'s revision
- **THEN** `sluice exec bolt/x` runs no check and exits 0

### Requirement: A change to the runner's own settings runs every check

Where a worktree's own changes include a setting every check reads,
`.moon/`, the toolchain's files or the branch's policy, `sluice exec`
SHALL run every required check. A project's own `moon.yml` SHALL
affect that project's checks and what depends on them, as a
combination's run reads it
(`a-projects-own-moon-yml-affects-that-projects-checks`). So SHALL a worktree whose head shares no
history with the branch run every check (70). Under the script runner
every check SHALL run (C.2).

#### Scenario: Its own moon.yml

- **WHEN** a worktree's own commit changes `b/moon.yml`
- **THEN** `sluice exec bolt/x` runs `b:test` and does not run `a:test`

#### Scenario: The toolchain

- **WHEN** a worktree's own commit changes `devenv.nix`
- **THEN** `sluice exec bolt/x` runs `a:test` and `b:test`

#### Scenario: No history in common

- **WHEN** a worktree's head shares no commit with `bolt/x`
- **THEN** `sluice exec bolt/x` says `running every required check: the
  worktree's head shares no history with bolt/x` and runs `a:test` and
  `b:test`

### Requirement: A check sluice already passed on the same files is replayed

A worktree's run of the checks SHALL let the runner answer a check from
its cache. A replay SHALL stand only where the branch's records hold a
pass its gate counts for the check's key, held to the run's limits,
grant and system, as a combination's replay is (108, 138). A key with a
counted fail too SHALL read as the branch's `flaky` says. A replay SHALL
never be recorded as a run (16; rule core.9).

#### Scenario: The same files again

- **WHEN** a clean worktree's `sluice exec bolt/x` passed `a:test` and
  `b:test` and recorded both, and it runs `sluice exec bolt/x` again
  with nothing changed
- **THEN** both checks are replayed and none runs, it says `passed: 2
  tasks (2 replayed)`, and no result is added to the records

#### Scenario: After a fix

- **WHEN** a clean worktree's run recorded a pass of `b:test` and a fail
  of `a:test`, and the worktree commits a change to `a/lib` alone
- **THEN** the next `sluice exec bolt/x` runs `a:test` and replays
  `b:test`

### Requirement: A replay sluice holds no pass for runs again

Where a worktree's run replayed a check whose key holds no pass the
branch's gate counts, `sluice exec` SHALL say `replayed with no result
sluice recorded: <task>, …; running them again`. It SHALL then run those
checks again in the worktree with no replay, waiting for room in the
host's bound as its first run did. Their results SHALL stand in place of
the replays, recorded as the first run's are (92).

#### Scenario: A pass sluice never recorded

- **WHEN** a worktree's `sluice exec bolt/x` passed `a:test` with the
  change to `a/lib` unstaged, recording nothing, and the worktree then
  commits that change as it was
- **THEN** the next `sluice exec bolt/x` says `replayed with no result
  sluice recorded: a:test; running them again`, runs `a:test`, and
  records its pass under its key

### Requirement: The output says what was read and what was replayed

`sluice exec` SHALL open with `running the checks the worktree's own
changes affect since <revision> on <branch>`, the merge base's short
revision, adding `, now at <revision>` where the branch has moved past
it. Its pass line SHALL count the replays, `passed: N tasks (K
replayed)`, and give `passed: N tasks` where none was replayed. `--json`
SHALL give `since`, the merge base's full revision or `null`, and each
task's `replayed`.

#### Scenario: A worktree behind its branch

- **WHEN** a worktree was cut from `feature/x` at `1a2b3c4`, and
  `feature/x` is now at `c41e8f2`
- **THEN** `sluice exec feature/x` opens with `running the checks the
  worktree's own changes affect since 1a2b3c4 on feature/x, now at
  c41e8f2`

#### Scenario: The document for scripts

- **WHEN** `sluice exec bolt/x --json` replays `b:test` and runs
  `a:test`
- **THEN** its document's `since` is the merge base's full revision,
  `tasks` gives `b:test` with `replayed` true and `recorded` false, and
  `a:test` with `replayed` false

### Requirement: The output that exec sends is cleaned

`sluice exec` SHALL send what its run prints as it comes, each line once
it is whole, cleaned of the secrets that a failed check's output is
cleaned of, in the same forms
(`no-tool-repeats-a-secret-or-a-private-name@05fee066a88b`).
What a secret of several lines may begin in SHALL wait for the lines
after it, or for the run's end.

#### Scenario: A secret printed in two parts

- **WHEN** the host's `[[caches]]` give every run `CACHE_PASSWORD`, and a
  check prints one half of its value, then the other and a line's end
- **THEN** the first half is not sent, and the whole line is sent with
  `[redacted]` in the value's place
  (`a_runs_output_is_sent_with_no_secret_of_the_hosts` in
  `crates/sluice/src/exec.rs`)

### Requirement: exec says what it could not clean

A secret too short to take out SHALL be named by its variable once the
run ends. Where the host's settings do not read, or what the toolchain
gave the run is not known, `sluice exec` SHALL send none of the output
and say where it is kept.

#### Scenario: Settings that do not read

- **WHEN** the host's settings file does not read as `sluice exec` begins
  to follow its run
- **THEN** none of the output is sent, and the words say where it is kept
  (`a_runs_output_is_sent_with_no_secret_of_the_hosts`)

### Requirement: exec says how old this host's copy of the branch is
For a branch on a remote, `sluice exec` SHALL say first, once it does
not refuse the run, `read <branch> at <revision> from this host's copy: `
and the copy's words as the overview says them, `<remote> as fetched at
<began>` or `<remote> never fetched on this host`, with the first line
of a refusal that stands. `--json` SHALL give `copy`, as an entry of the
overview's `copies`, or `null` for a branch in this host's own refs
(`sluice-host-alone-fetches-and-only-when-an-act-asks@34b95f7bcec1`).

#### Scenario: A branch on a remote
- **WHEN** `main` is on `origin`, this host's last answered fetch of `origin` began at `2026-12-12T09:58:02Z` with `main` at `c41e8f2`, and `sluice exec main` runs
- **THEN** its first line is `read main at c41e8f2 from this host's copy: origin as fetched at 2026-12-12T09:58:02Z`, and under `--json` its document's `copy` is `{"remote": "origin", "began": "2026-12-12T09:58:02Z", "ended": <ended>, "refused": null}` (`exec_says_how_old_the_copy_is` in `crates/sluice/tests/in_process/exec.rs`)

#### Scenario: A refusal that stands
- **WHEN** a later fetch of `origin` was refused with `remote: Repository not found.`, and `sluice exec main` runs
- **THEN** its first line ends ` · its last fetch was refused: remote: Repository not found.`, and the run goes on (`exec_says_how_old_the_copy_is`)

#### Scenario: A branch in this host's own refs
- **WHEN** `main` is on no remote, and `sluice exec main --json` runs
- **THEN** it says no line of a copy, and its document's `copy` is `null` (`exec_says_how_old_the_copy_is`)

#### Scenario: A run carried through a hand-over
- **WHEN** a host process passes a run of `sluice exec main --json` on `origin` on at a hand-over, and the next one follows it on
- **THEN** the run's document gives the `copy` it was started under; a run passed on by an older host process, which kept no copy, gives `null` (`where_an_exec_had_got_reads_back_as_written` in `crates/sluice/src/host_process/commands.rs`)

### Requirement: exec's forecast forms on what this host last fetched
`sluice exec`'s forecast SHALL form on the branch's revision its run is
held to and on the submissions and combinations as this host last
fetched them, and SHALL fetch nothing. Where this host lacks a
submission's head or a combination it would form on, exec SHALL form no
forecast, say nothing of one, give `forecast` as `null`, and run as it
would otherwise
(`sluice-host-alone-fetches-and-only-when-an-act-asks@34b95f7bcec1`).

#### Scenario: Another host's submission this host lacks
- **WHEN** `main` is on `origin`, another host queued `#4` on it, this host's records name `#4` but this host lacks `#4`'s head, and `sluice exec main --json` runs
- **THEN** nothing is fetched, the document's `forecast` is `null`, and the checks run and decide the exit (`exec_forms_no_forecast_on_work_this_host_lacks` in `crates/sluice/tests/in_process/exec.rs`)

#### Scenario: Work this host holds
- **WHEN** this host holds the head of every submission queued on `main`, one of which changed `a.txt` differently from the worktree's head, and `sluice exec main` runs
- **THEN** it says `would conflict: a.txt with #<n> (<agent>, <worktree>)`, nothing is fetched, and the checks run (`exec_forms_no_forecast_on_work_this_host_lacks`)

### Requirement: The overview's room gives the host's cores and memory

`room` SHALL also give `cores`, `{allocation, queue, sessions, reserve,
share}`, and `memory`, `{allocation, queue, sessions}` in bytes: the
gate's allocation, what the submissions' runs and the session runs on
the host hold, the cores kept from session runs, and the even share.
`sluice status` with no target SHALL print the cores and memory held of
the allocation at the head of its host line.

#### Scenario: A release build and an agent's checks

- **WHEN** the allocation is twelve cores and 48 GiB with `max = 3` and
  none reserved, a combination's run costing eight cores and 12 GiB is
  under test, and an agent's checks costing one core are running
- **THEN** `room.cores` is `{allocation: 12, queue: 8, sessions: 1,
  reserve: 0, share: 4}`, `room.memory` gives 48 GiB, 12 GiB and 0 in
  bytes, and the host line begins `host: 9 of 12 cores and 12G of 48G
  held`

### Requirement: exec runs only the checks that may run on its host

`sluice exec <branch>` SHALL leave out each required check that the
branch's policy does not let run on this host, and SHALL say so on its own
line, `left out: <check> runs only in <places>`, before its checks run.
`--json` SHALL give `left_out`, each check left out with the places it
may run in. A check left out SHALL be neither run nor replayed, and SHALL
not count against the host's room.

#### Scenario: A release build kept off the host

- **WHEN** `main` requires `#check-static` and `cli:dist-x86_64-linux`,
  `[runs_on]` gives `"cli:dist-*" = ["github"]`, and a worktree's own
  changes affect both
- **THEN** `sluice exec main` says `left out: cli:dist-x86_64-linux runs
  only in github`, runs `#check-static`, and runs no task of
  `cli:dist-x86_64-linux`

#### Scenario: The document for scripts

- **WHEN** `sluice exec main --json` runs under the same policy
- **THEN** its document's `left_out` gives `cli:dist-x86_64-linux` with
  the places `["github"]`

#### Scenario: Every check left out

- **WHEN** `main` requires `cli:dist-x86_64-linux` alone, and `[runs_on]`
  gives `"cli:dist-*" = ["github"]`
- **THEN** `sluice exec main` says the check is left out, runs no check
  and exits 0

#### Scenario: A check kept to a pool of hosts

- **WHEN** `[runs_on]` gives `"a:test" = ["studio"]`, a pool of hosts
- **THEN** `sluice exec main` on a host that signs as another signer says
  `left out: a:test runs only in studio` and runs no task of it, and on
  a host that signs as `studio`'s signer runs `a:test`

### Requirement: exec runs only the checks of its host's system

`sluice exec <branch>` SHALL leave out each other required check that
the gate requires only on systems other than the one the policy names
for this host, and SHALL say so on its own line, `left out: <check>
runs only on <systems>`, before its checks run. `--json` SHALL give it
in `left_out` with those `systems`. Such a check SHALL be neither run,
replayed nor recorded, and the run SHALL exit by the checks it holds
(`a-branchs-gate-is-its-policys@c9ed6f99ab85`).

#### Scenario: A check kept to another system

- **WHEN** `main` requires `#check-static` on `macos-arm64` and
  `cli:dist-x86_64-linux` on `linux-x64` alone by `systems_for`, no
  `[runs_on]` key names either, and `sluice exec main` runs on a
  `macos-arm64` host whose worktree's own changes affect both
- **THEN** it says `left out: cli:dist-x86_64-linux runs only on
  linux-x64`, runs and records `#check-static` alone, and exits by it;
  `--json` gives `cli:dist-x86_64-linux` with the systems `["linux-x64"]`

#### Scenario: A check on the host's system

- **WHEN** the same `main` requires `cli:dist-x86_64-linux` on
  `linux-x64` and `macos-arm64`
- **THEN** `sluice exec main` on the `macos-arm64` host runs it, and
  leaves out no check

### Requirement: The overview names each branch that checks hold back

`sluice overview --json` SHALL give each branch whose counts line says
agents' checks hold its queue back `held_by_checks`, the number of
agents' checks that line names, and SHALL give no other branch the key,
so a reader of the document says a queue is held back exactly when the
counts line does.

#### Scenario: A branch held back

- **WHEN** the host has no room for a run of the even share, one agent's
  checks are running, and `main` has a submission queued with room in its
  window
- **THEN** `main`'s entry of `branches[]` gives `held_by_checks: 1`

#### Scenario: A branch with room

- **WHEN** an agent's checks are running and the host has room for a run
  of the even share
- **THEN** no entry of `branches[]` gives `held_by_checks`

### Requirement: The host line leads with the room

The host line of `sluice status` with no target and `sluice overview`
SHALL read `host: C of A cores and M of N held`, then
`Q queue`, `S agent(s)`, `waiting: ...` while runs wait for room, and
`an agent's next` where the next contested run is an agent's, leaving out
a part that is zero, while any run holds room or waits. It SHALL give no
count of runs against `[runs] max`. Memory SHALL read in G, M or K to
one decimal place, a whole number without it.

#### Scenario: A combination, an agent and a wait

- **WHEN** the allocation is twelve cores and 48 GiB, a combination's run
  holds eight cores and 12 GiB, an agent's checks hold one core, and one
  combination waits for room
- **THEN** the host line reads `host: 9 of 12 cores and 12G of 48G held ·
  1 queue · 1 agent · waiting: 1 combination`

#### Scenario: More runs than max

- **WHEN** the allocation is twelve cores and 48 GiB with `max = 3`, and
  twelve agents' checks costing one core each are running
- **THEN** the host line reads `host: 12 of 12 cores held, memory not
  declared · 12 agents`, and names no `of 3 runs`

### Requirement: A room that holds no memory says memory is not declared

Where the runs a host holds hold no memory, since no check of them
declares memory, the host line of `sluice status` and `sluice overview`
SHALL read `host: C of A cores held, memory not declared` in place of the
memory held of the allocation, and SHALL never say the memory is free.

#### Scenario: Checks that declare no memory

- **WHEN** the allocation is twelve cores and 48 GiB, and an agent's
  checks costing one core, declaring no memory, are running
- **THEN** the host line reads `host: 1 of 12 cores held, memory not
  declared · 1 agent`, and gives no `of 48G`
  (`a_room_that_holds_no_memory_says_it_is_not_declared` in
  `crates/sluice/tests/in_process/cli.rs`)

### Requirement: The host line says that the host is drained

While the host is drained, the host line of `sluice status` with no target and `sluice overview` SHALL end with `drained`, and SHALL stand though no run holds room or waits.

#### Scenario: A drained host with nothing running

- **WHEN** the allocation is twelve cores and 48 GiB, nothing runs or waits, and the host is drained
- **THEN** the host line stands, and ends with ` · drained`

#### Scenario: An open host with nothing running

- **WHEN** nothing runs or waits, and the host is not drained
- **THEN** no host line is printed

### Requirement: exec says how its checks ended before it records them

`sluice exec` SHALL say how its checks ended before it records their
results. It SHALL then say what was recorded. Where the store took only
some of the results, it SHALL say `not all recorded`, with how many
stand and why. The recording SHALL not change the checks' exit code.

#### Scenario: A run that the store takes in part

- **WHEN** 201 checks of a run passed, and the store takes the event of
  the first 200 and refuses the next
- **THEN** exec says that the results were not all recorded, that 200
  stand and why, and exits 0 (`a_run_recorded_in_part_says_so` in
  `crates/sluice/tests/in_process/exec.rs`)

### Requirement: Ctrl-C leaves a recording that waits to sluice host

Where a command is stopped after its checks ended and before the store
took their results, it SHALL say that they are not recorded yet and that
`sluice host` goes on recording them. It SHALL exit with the checks'
exit code, and `--json` SHALL give the words as `not_recorded_yet`.

#### Scenario: The store is away

- **WHEN** a run's checks passed, the store does not answer, and the
  command is stopped with Ctrl-C
- **THEN** it says that the results are not recorded yet and exits 0,
  and `sluice host` records them once the store answers
  (`a_caller_that_stops_while_the_store_is_away_has_the_checks_exit` in
  `crates/sluice/tests/in_process/exec.rs`)
