# Design

## Context

See proposal.md for why. This change's plan is the section "sluice:
`sluice-runs-on-the-residents-skeleton`" of weir's design, at weir's main
`01b8517c`:
`openspec/changes/archive/2026-12-02-the-residents-skeleton-gives-its-waits-children-tasks-and-test-kit/design.md`.
weir's specs `resident-children`, `resident-tasks`, `resident-test-kit` and
`resident-waits` state what the skeleton does. This design cites them and
does not restate them.

What `weir-resident` gives at weir's main `fb6e9003`, which lands weir's
fixes `a-direct-child-looks-and-ends-with-its-grace`,
`a-stores-end-lets-its-locks-go` and
`a-core-call-can-answer-its-panic-as-words`:

- `Children`, on a resident's edge. `Children::own(state, tasks, limit)`
  sweeps `children/` and holds the limit. `Children::start(call)` gives a
  `Child` with its wait and its end. `Children::output(call)` runs a call
  to its end. `Children::owner()` gives the variable `WEIR_RESIDENT_OWNER`
  for a child that starts children on the resident's behalf.
  `Children::count()` gives the count of the live children as a tokio
  `watch::Receiver<usize>`, which a child of an earlier image counts in.
- `Direct`, in a process with no runtime. `Direct::start(call)` gives a
  `DirectChild`. `DirectChild::try_wait()` looks without blocking: once
  the leader has ended, it kills what is left of the group, removes the
  record and gives the exit. `DirectChild::end()` ends the child with the
  call's grace, as `Child::end` does, and `DirectChild::grace()` gives
  that grace. `Direct::output(call)` runs a call to its end through
  weir-bounded.
- The seam `Run`, whose `output(call)` is synchronous. `Children`,
  `Direct` and the kit's `Scripted` serve it.
- `Tasks`, its scopes, `Tasks::core`, `Tasks::core_caught`,
  `tasks::runtime(blocking)` and `Clock`. `Tasks::core_caught` runs a core
  call as `Tasks::core` does, and gives its panic back as `Panicked`, which
  holds the panic's words.
- The feature `kit`: `kit::run(setup, test)` and a `Kit` with its state
  folder, clock, tasks, store, children, scripted child call and `serve`.
- `wait::BACKSTOP`, 60 seconds.

What sluice holds now, read at its main `f0d019d7c`:

- `crates/sluice/src/workers.rs`, 1,511 lines, owns the workers through
  process-wrap's tokio form, five statics and records in `host/workers/`
  in JSON. Its `Owned::drop` kills the leader alone.
- `crates/sluice/src/runs.rs` starts a run's supervisor as a `Worker`
  and polls it in `began`. `sluice supervise` starts its checks and its
  watch with std's `Command`, polls them every 100 ms and 20 ms, and ends
  them with weir-bounded's `end_group`.
- 23 call sites run a program through sluice's own `Run`, the methods
  `worker_output` and `worker_output_with` on std's `Command`.
- `host_process/mod.rs` builds its own runtime and stop. `commands.rs`
  pauses a command with a stop flag and a 20 ms sleep loop. `tasks.rs`
  keeps a tracker and a token for each scheduler, and a thread for each
  repository's bound core. `sluice-store`'s `Stores` keeps its own
  runtime handle, tracker and token.
- The tests make their folders with `Scratch`, build their own runtimes,
  and end what they leave with `tests/support/guard.rs`.

sluice's chore `chore--sluices-gate-holds-each-code-rule` rewrites sluice's
tests, and parts of `workers.rs`, `runs.rs` and the profiles, and must land
first. Its tip on 2026-12-02 adds `tests/support/child.rs`, the tests' own
child call through process-wrap, and moves the tests that start a process
into the test binary `end_to_end`. The line ranges in weir's section are
from `f0d019d7c`. The code stage reads each file again at the chore's
landing, and works from the items that this design names.

## Goals / Non-Goals

**Goals:**

- sluice keeps no copy of a part that the skeleton holds: no start, record,
  sweep, stop, group kill or bridge of its own, no runtime of its own, no
  tracker or token of its own, and no test guard or scratch folder of its
  own.
- What stays sluice's is sluice's logic alone: its supervisor's loop over
  its run, its hook's variable, its reads of a process for its protection.

**Non-Goals:**

- Any check of a pattern, as proposal.md says.
- Moving sluice's fakes of git or the forge into weir.
- Reading `host/workers/`. Nothing migrates.

## Decisions

### sluice takes weir at fb6e9003

The workspace takes every weir crate at weir's main
`fb6e9003a0214ffb1857bdd1a581f1d5f15c5ea9`, the landing of weir's fix
`a-core-call-can-answer-its-panic-as-words`. It comes after weir's fixes
`a-direct-child-looks-and-ends-with-its-grace` and
`a-stores-end-lets-its-locks-go`. A store's end returns only once its locks
are free, and `OpenStore::shut` gives a `Result` that sluice reads.
`Tasks::core_caught` gives a core call's panic back to its caller as
words. LiveStore's crates take the
source and revision that weir's workspace names there
(`each-tool-takes-livestores-rust-crates-at-weirs-source-and-revision`):
`afterthought/livestore-contrib` at
`fc59ceea48433714d97ba23bd27273d40aac11a2`, which sluice takes now.
`weir-resident` with the feature `kit` joins the dev-dependencies of
`sluice` and `sluice-store`.

Option not taken: weir at `01b8517c`, the skeleton's own landing.
`DirectChild` there gives only a wait that blocks and a drop with no grace,
so the supervisor could not take it without writing its own end and wait
around it.

### sluice host owns its children through Children

`sluice host` calls `Children::own(host, tasks, limit)` on its runtime,
before its first worker, with `host` its state folder. The records move to
`host/children/`. The sweep, the re-owning of the children of an earlier
image after a hand-over, the stop with each child's grace, the record and
the guard that kills a dropped child's whole group are the skeleton's.
`own`, `edge`, `sweep`, `stop`, `prune`, `records`, `adopt`, `reap_ended`,
`Owned`, `Worker` and the five statics go with `workers.rs`.

The limit is the bound of the host's blocking pool, `BLOCKING_THREADS`.
A child of `sluice host` is a run's supervisor, which `[runs] max` already
bounds, or a call of a core call on the blocking pool, which the pool's
bound already holds. No git command or credential command waits for a slot
of `[runs] max` (`runs-max-counts-checks-only@2409f7ec2f4f`).

Options not taken:
- `[runs] max` as the limit. Each supervisor holds a permit for its whole
  run, so a git command would wait on a slot of `[runs] max`, which
  `runs-max-counts-checks-only` forbids.
- A new setting `[workers] max`. It adds a setting that no person asked
  for. A version of `one-worker-limit-per-tool` that named it was
  withdrawn on 2026-11-27.

This departs in part from `workers-within-their-tools-limit@205585d82c6b`,
which asks that the host's settings give the limit: the settings give
`[runs] max` for checks, and the rest of the limit is the pool's bound. The
two rules already differ for git work, and this change follows
`runs-max-counts-checks-only`.

### Each seam to a real program takes the skeleton's Run

Each profile and each part of sluice that runs a program takes an
`Arc<dyn Run>` from what builds it, and gives it a `Call`. The 23 call
sites of sluice's own `Run` take the skeleton's: `worker_output` becomes
`run.output(Call::new(what, command))`, and `worker_output_with(input)`
becomes the same with `Call::with_input`. Each reads `Ended`: its exit is
`status`, and no exit, or `stopped`, is a failure that names the call.

What builds the profiles gives them their `Run`: `Children` in `sluice
host`, served from the blocking pool, a command's own child call in a
command, as the next section says, and the kit's `Scripted` or `Children`
in a test. `identity.rs`'s credential command and `profiles/checks.rs`'s
equip steps take the `Run` that they are given. A command's start of
`sluice host` in a session of its own stays in `host_process/client.rs`,
and the hand-over's start in place stays: the latter replaces the
process's image and starts no child.

### A command runs its children as on main

This change does not decide how a command runs git, `gh`, `wt` or
`sluice`: the change `sluices-clients-reach-sluice-host-alone` takes those
calls out of the commands. A command's children run as on main, in the
command's own process group, with no record in sluice's state folder and
no `Direct`.

- `Programs::of_command` gives a command's profiles a child call that runs
  each call as std's `Command` runs it, its input from an unnamed
  temporary file. A call with its own limit, a release command or a
  credential command, runs through weir-bounded, in a process group of its
  own that its limit ends, as main ran it.
- The client starts with std's `Command` stay as on main: `gh auth token`
  in `profiles/mod.rs`, `git symbolic-ref` in `init.rs`, and the starts of
  `sluice` and `wt` in `profiles/worktrunk/mod.rs` and `wt_submit.rs`. The
  `sluice release` and `wt remove` that `wt submit` runs stay in its
  process group, so the terminal's interrupt reaches them.
- A command that runs a program makes nothing in sluice's state folder. A
  release with nothing to free leaves the state folder as it was.

Option not taken: a command's children through one `Direct` on sluice's
host state folder, which weir's section names for `gh auth token` and `git
symbolic-ref`. It records each child of a command in the state folder,
starts the children of `wt submit` outside the terminal's process
group, and decides how a command runs git while the next change removes
those calls.

### What stays sluice's moves next to its use

- The git hook's variable. A git command of `sluice host` names the host to
  the hook through `protect::HOST_VAR`, and each other command of `sluice
  host` removes it (the change `the-git-hook-asks-sluice-host`). What
  builds the profiles gives them the host's name where they run in `sluice
  host`, from `Children::owner_of()`. Each profile's builder of a git
  command sets the variable from it. In any other process the builders set
  none.
- `STOP_GRACE`, 15 seconds, becomes the grace of the supervisor's call.
- `started`, `parent` and `arguments` move to `protect.rs`, which reads
  them through sysinfo.
- `VAR`, `own_from_env` and `var` go. `Children::owner()` gives the
  supervisor's owner, and `Direct` reads it.

### A run's supervisor and a pool's job start their children through Direct

A run's supervisor makes one `Direct` with `Direct::new(host)`, `host`
sluice's host state folder, which sluice makes where it is not. A pool's
job makes one there at each start of a run's supervisor, so a command that
starts none makes nothing there. Where `WEIR_RESIDENT_OWNER` names `sluice
host`, the records go to its `children/` under its name. Otherwise they go
to the process's own folder under its own name.

### The run's supervisor keeps its own loop, and Direct starts, looks and ends

`sluice supervise` catches `SIGTERM` and `SIGINT` where its `Direct`'s
owner is not itself, that is, where it runs for `sluice host`, as now. It
then:

1. Starts its watch, where its run has one, with `Direct::start` and the
   word `watch`, its output to `watch.out` and its errors to `watch.err`.
   The call carries the run's grace. It reads `watch.out` for a first line,
   and looks at the watch with `DirectChild::try_wait`, until the line
   comes, the watch ends, or `WATCH_READY` passes. A watch that ends first
   or writes no line is ended with `DirectChild::end`.
2. Starts its checks with `Direct::start` and the word `checks`, their
   output and errors to `out.log`, with the run's grace. It writes the
   leader's pid, `DirectChild::pid`, to `pgid`.
3. Loops every 100 ms: it looks at the checks with `try_wait`, stops at the
   run's limit or at the stop, notes `out.times`, and looks at the watch.
4. Ends the checks with `DirectChild::end` where they did not end by
   themselves. Where `try_wait` finds the leader ended, it has already
   killed what was left of the group.
5. After the checks, looks at the watch for `WATCH_AFTER` at most, then
   ends it with `DirectChild::end`, and writes the result as now.

The polls stay because the supervisor has no runtime, and each reads a file
of the run's or the run's limit, which no event gives it. `end_group`,
`forget`, and the watch's own `Watch` with its `reap` and `end` go.

### A run whose host was killed has no outcome

The move to weir's sweep needs this fix. sluice's own sweep gave each
group that a killed host left `SIGTERM` and its grace at once, so a run's
supervisor caught the signal and wrote no result. weir's sweep kills each
recorded group with `SIGKILL`, one at a time, in the folder's order. A
run's checks can then end before its supervisor, which would read their
end as a failed check.

So the supervisor reads its owner's start time. Where its owner, `sluice
host`, no longer runs with the start time that its records name, it
writes no result when its checks end, as a supervisor that its owner
asked to stop writes none
(`sluices-runs-end-with-its-host-process@e814b716f3b1`). The next host
tests the combination again. `the_host_process_owns_its_workers` proves
it: it kills the host while a check runs, and reads that the next host
tests the combination again.

### The core answers that a run's supervisor starts, and the edge starts it

The core never blocks on a start
(`a-residents-core-stays-synchronous-behind-a-tokio-edge@914dd32ed8dd`).
`Runs::start` writes the request and gives the supervisor's call to a
start seam of sluice's, then returns. The skeleton has no start that
outlives its call from a synchronous caller, so the seam is sluice's.

- In `sluice host`, the seam hands the call to the edge and returns at
  once. The call carries `Children::owner()` and the grace `STOP_GRACE`.
  The edge starts it with `Children::start`, its standard output piped,
  and gives the `Child` to a task of a `runs` scope of the host's
  `Tasks`. The supervisor says `held` on its standard output once it
  holds the run's lock, and then lets its standard output go. The task
  hears the start when it reads that word, or when the child ends, or at
  `start_within`, where it reads once whether the supervisor holds the run
  and ends the child with its grace where it does not. The task tells the
  scheduler of the run's repository the outcome: started, ended first, or
  failed to start, with the words that `Runs::start` gives now. The core
  keeps the run as starting until it hears the outcome, and reads its
  state only after. Once the start is heard, the task holds the child for
  its whole run.
- A supervisor that the host's stop ends before its start is heard writes
  no result, and the edge writes none for it either, nor for a start that
  the stop refused: the run has no outcome, as a run that the stop ended
  has none (`sluices-runs-end-with-its-host-process@e814b716f3b1`). An end
  of the run asked before its start is heard ends the supervisor with its
  grace, and `Runs::end` returns once it has ended. Once its start is
  heard, `Runs::end` ends the run's checks, and the supervisor writes the
  run's end, as on main.
- The edge decides over a seam of what it starts: a start, and of each
  supervisor started its word, its end and its end asked. Units over a
  fake of the seam read each outcome in the kit.
- In a pool's job, the seam starts the supervisor with `Direct::start`,
  and waits for it to hold its run on the clock of the `Processes` seam
  of `Runs`, its `now` and its `pause`, so a unit times it on the kit's
  clock. It looks at the child with `DirectChild::try_wait`, and ends it
  with `DirectChild::end` where it never holds its run. It holds the
  `DirectChild` until the run ends, and waits for it once the run reads as
  finished, so its record goes before the job exits. The job no longer
  hands the supervisor to the system's first process.

### sluice host's tasks run on the skeleton's Tasks

- `runtime()` in `host_process/mod.rs` goes. `main` takes
  `tasks::runtime(BLOCKING_THREADS)`.
- The host's root stop token and its trackers go to one `Tasks`. Each
  connection, each subscription, each timer and the `runs` scope run as
  its tasks or its scopes.
- Each scheduler's tracker and token in `host_process/tasks.rs` go to a
  scope of `Tasks`. Each repository's thread becomes a task of its scope,
  whose core calls run through `Tasks::core`. The bound repository then
  moves between threads of the blocking pool, so it is `Send`, as
  `a-residents-core-stays-synchronous-behind-a-tokio-edge` asks of each
  core. The profiles that it holds take `Arc` for `Rc` and `Mutex` for
  `RefCell`. weir's section does not name this.
- `sluice-store`'s `Stores` takes the resident's `Tasks` in place of its
  runtime handle, its tracker and its token. It opens each store under a
  scope of them. `Stores::shut` stops that scope, and a commit after a
  shut opens its store under a new scope.
- `IDLE_ASK` takes `wait::BACKSTOP`.

### A core call's panic ends its request alone

On main, each core call of a connection ran on tokio's blocking pool, and
the edge answered a panic with words. `Tasks::core` hands a panic on to
its caller, so a panic would end the connection's task with no answer.
Three parts keep a panic to its one request:

- Each core call that answers a client or a hook runs through
  `Tasks::core_caught`, and answers its `Panicked` with the words that main
  gave: "the read ended", "the wait ended", "the change ended", "the
  command ended", "the judgment ended" to the git hook, "resolving the
  folder", "finding the hooks folder", "writing the hook", "reading the
  results" and "waiting for the start lock". The host serves the next
  request. sluice writes no `catch_unwind` of its own.
- A connection is counted open by a guard that its task holds. The guard's
  drop subtracts it and nudges the idle check, on every end of the task, a
  panic too. So a host that is no daemon still ends for being idle.
- A shared read's call is held by a guard in its task. Where the task ends
  with no answer, a panic too, the guard ends the call in flight: the key
  leaves, and each ask that waits on it ends with no answer. The next ask
  makes a call of its own, so no read of the folder waits for ever.

The core calls of a repository's scheduler stay on `Tasks::core`: their
panic reaches the scheduler, as section "sluice host's tasks run on the
skeleton's Tasks" says. The binding of the host's settings stays on
`Tasks::core` in a task of its own, whose end gives its words.

Option not taken: one wrapper of sluice's own around `Tasks::core`. weir's
call gives each tool the same form, and each call site keeps its own
words.

### A command's pause waits on the stop token

A command that `sluice host` runs for a client pauses through `Pause`.
`Stopping` holds the command's stop token, a child of the connection's
token, in place of its flag. Its pause waits, through the runtime's
handle, for the first of tokio's sleep of `every` and the token's cancel.
The stop flag and the 20 ms loop go. The client's close and the host's stop
cancel the token where they set the flag now.

### The idle check and the wake read Children's count

`idle` reads `*Children::count().borrow() == 0` in place of
`workers::children()`. The host's loop wakes on the count's `changed()` in
place of the `worker_ended` channel. A supervisor that a hand-over re-owned counts in,
so a host never ends while one runs (`an-idle-host-process-ends@6928bb83d559`).

### sluice host --stop stops the host and waits for its end

The kit runs a server's stop command at its end, and that command must
return only once the server has ended, or the kit's kill of the group that
follows ends the host before it ends its workers. sluice has no such
command. `sluice host --stop` asks the host of the state folder to end, as
a daemon's `hand-over` with `ends` asks, then takes the host's lock, which
it gets once the host has exited, and exits 0. Where no host answers it
exits 0. It starts no host. See the spec `host-process`.

Options not taken:
- A stop command of `kill` and a shell loop on `kill -0`: a sleep loop
  that a test writes.
- The kit's kill of the host's group: a host killed with no grace leaves
  its workers, whose groups are their own.

### Each test takes the kit

- Each test that makes a folder, opens a store, reads the time or runs a
  program runs in `kit::run`, with the setup of sluice's tests, whose
  blocking bound is `BLOCKING_THREADS`. A test of a pure function needs
  nothing of the kit and takes none.
- Its folders are under `Kit::state()`. Its clock is `Kit::clock()`. Its
  store is `Kit::store`. A program that a fake stands for is scripted on
  `Kit::scripted()`. A real program runs through `Kit::children()`.
- `Scratch`, `test_user_scratch`, `no_host_settings`, `soon` and
  `kill_host_process` in `tests/support/mod.rs`, `tests/support/guard.rs`
  and `tests/support/child.rs` go.
- A test that starts `sluice host` serves it with `Kit::serve`, with the
  host's environment under the kit's state folder and `sluice host
  --stop` as its stop command. The helpers of `tests/host_process.rs` that
  wait on a clock, read a pid, or signal and wait for a host go.
- The fake workers of `host_process/tasks.rs`'s tests wait on the paused
  clock, and their `thread::sleep` goes.
- The store harnesses of `drive.rs`, `recorded.rs`, `tables.rs` and
  `tests/lives.rs` take `Kit::store`, or build `Stores` in the kit's state
  folder on the kit's tasks.
- `tests/leaks.sh` reads the records of `host/children/`.

Option not taken: `crates/sluice-store/tests/cloud.rs` on the kit. It
syncs with the cloud's local stage over real sockets, and the kit's store
never syncs and its clock is paused. It keeps its own harness.

## Where weir's sluice section did not fit

- `Direct` at `01b8517c` could not carry the run's supervisor. weir's fix,
  landed at `434304cb`, gives `DirectChild` its `try_wait` and its `end`.
- The skeleton has no start that outlives its call for a synchronous
  caller. The core answers that the supervisor starts, and the edge starts
  it, as ruled on 2026-12-02.
- `Children` gave no count of its children. weir's fix gives
  `Children::count()`.
- `Children::own` needs a limit, and sluice's settings give none for all
  its workers. This design takes the pool's bound.
- The kit needs a stop command for `sluice host`, and sluice had none.
  This change adds `sluice host --stop`.
- Each repository's bound core is not `Send`, so it could not run through
  `Tasks::core` as it stands. This change makes it `Send`.
- `tests/cloud.rs` cannot take `Kit::store`, which never syncs.
- weir's section gives `gh auth token` and `git symbolic-ref` a
  command's `Direct`. A command's children run as on main, and the change
  `sluices-clients-reach-sluice-host-alone` takes those calls out of the
  commands.
- The sweep returns nothing of what it ended, so `sluice host`'s log lines
  of the groups that a stopped host left go.
- weir's section gave no core call whose panic comes back as words, and a
  host that serves clients needs one. weir's fix gives
  `Tasks::core_caught`.

## Risks / Trade-offs

- [A hand-over from an image before this change to one after it does not
  re-own the old image's workers: their records are in `host/workers/`,
  which nothing reads.] → The deploy of this change stops `sluice host`
  with its service manager, and starts it again, in place of the
  activation's `sluice hand-over`. A run that the stop ends has no outcome,
  and its combination is tested again.
- [A supervisor killed with `SIGKILL` leaves its checks, whose groups are
  their own.] → Their records name `sluice host`. Its next start sweeps
  them where the host ended, as `resident-children` states.
- [A dropped worker's group is killed with no grace.] → A worker is
  dropped only where its caller is gone or the runtime drops its tasks
  with no stop. A stop gives each worker its grace.
- [What is left of a group after its leader ends is killed at once, with
  no grace.] → A process that a check left behind is no part of the
  check's result. weir chose this so that no timer lies between the
  leader's end and the kill.
- [Each repository's bound core changes from `Rc` and `RefCell` to `Arc`
  and `Mutex` across the profiles.] → Each lock is held within one core
  call, and the core calls of one repository run one at a time.
- [The kit's clock stands still while a real child runs.] → A test that
  starts `sluice host` holds the gate for its own limit at most, which the
  kit measures on the system's clock.

## Migration Plan

Nothing migrates. `host/workers/` is left as it is, and nothing reads it.
The deploy stops `sluice host` and starts it again, as the first risk says.
Rollback is the previous release, deployed the same way: an older image
reads no `host/children/`.

## The claims

This design relies on these accepted claims:
- `each-worker-starts-through-process-wrap@025fae162990`, and its proposed
  version `each-worker-starts-through-process-wrap@c93117613de5`, which
  says that a guard kills the whole group
- `workers-end-with-their-owner@292e869158d6`
- `nothing-detached@f807c7f5fcea`
- `a-resident-ends-its-leftover-worker-groups-when-it-starts@245f577cf927`
- `sluices-runs-end-with-its-host-process@e814b716f3b1`
- `a-residents-core-stays-synchronous-behind-a-tokio-edge@914dd32ed8dd`
- `a-resident-tracks-its-tasks-with-tokio-util-and-uses-no-actor-crate@c8571790c0d3`
- `the-runtime-flavour-is-chosen-in-main-and-tests-pause-tokios-clock@aed40c61e3b7`
- `one-weir-crate-holds-the-residents-skeleton-and-its-child-ownership@fd35205765db`
- `an-idle-host-process-ends@6928bb83d559`
- `runs-max-counts-checks-only@2409f7ec2f4f`
- `a-newer-command-replaces-an-older-host-process@0bd99319aba5`
- `a-leaked-child-fails-its-test@9a82a5147ba6`
- `a-gate-test-asserts-no-real-time-bound@9698ec61dc28`
- `logic-is-tested-as-units-and-few-tests-run-the-binary@aaa03cb1719c`
- `residents-learn-of-change-from-events-and-poll-once-a-minute-as-a-backstop@93e1b76a8138`
- `each-tool-takes-livestores-rust-crates-at-weirs-source-and-revision`

It relies on these proposed claims, which wait on the person:
`each-process-a-tool-starts-goes-through-weir-residents-child-call` and
`weir-residents-kit-makes-a-unit-test-the-easy-test`. It departs in part
from the first: a command's children run as on main, not through
weir-resident's child call, since the change
`sluices-clients-reach-sluice-host-alone` takes them out of the commands.

It departs in part from `workers-within-their-tools-limit@205585d82c6b`,
as the decision on the limit says.

It proposes no claim.
