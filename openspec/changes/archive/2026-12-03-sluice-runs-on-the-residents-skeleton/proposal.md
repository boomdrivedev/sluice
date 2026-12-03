# Proposal

## Why

sluice wrote its own waits, children, tasks and test setup by hand, and the
bad code was there. `crates/sluice/src/workers.rs` starts each worker with
process-wrap's `KillOnDrop` on tokio. In process-wrap 11 that ends only the
group's leader, so a dropped worker leaves the rest of its group running. The
person, 2026-12-02: "I want the fucking code written correctly". weir's
resident skeleton in `weir-resident` now holds each of these parts once, and
the person approved its design. Its section on sluice is this change's plan.

## What Changes

- sluice takes every weir crate at weir's main `fb6e9003`, and LiveStore
  at weir's revision. That revision lands weir's fix
  `a-direct-child-looks-and-ends-with-its-grace`, which gives
  `DirectChild` a look that does not block and an end with the call's
  grace, and gives `Children` a count of its live children. It then lands
  weir's fix `a-stores-end-lets-its-locks-go`: a store's end returns only
  once its locks are free. Last, it lands weir's fix
  `a-core-call-can-answer-its-panic-as-words`: `Tasks::core_caught` gives
  a core call's panic back to its caller as words.
- `workers.rs` goes. `sluice host` starts each worker through `Children`. A
  run's supervisor and a pool's job start each process through `Direct`.
  Each seam of sluice's to a real program takes the skeleton's `Run`. A
  command runs each of its children as on main, in its own process group,
  with no record in sluice's state folder.
- A worker that `sluice host` drops now ends with its whole group. What is
  left of a worker's group once its leader ends is killed at once. weir's
  child call holds this, and weir's own tests prove it, so no spec of
  sluice's states it again.
- The records of the workers move from `host/workers/`, in JSON, to the
  skeleton's `host/children/`, in its `weir-child/1` form.
- The core never blocks on the start of a run's supervisor. The core answers
  that the supervisor starts. The edge starts it through `Children` and gives
  the child to a task of the runs' scope, and the core hears the outcome.
- `sluice host`'s runtime, its tasks, its stop and its schedulers run on the
  skeleton's `tasks::runtime`, `Tasks` and its scopes. Each repository's
  thread becomes a task whose core calls run through `Tasks::core`. The
  store's own tracker and token take the resident's `Tasks`.
- A core call that answers a client or a hook runs through
  `Tasks::core_caught`, so its panic ends that request alone. The client
  gets the words of the call that ended, the connection stops being
  counted, a shared read lets its next ask call again, and the host serves
  on, as on main.
- A command's pause and its stop flag, with their 20 ms sleep loop, take the
  stop token.
- `sluice host`'s idle check and its wake read `Children`'s count of live
  children.
- `sluice host --stop` asks the host process of the state folder to end,
  and returns once it has exited. Until now nothing stopped a host and
  waited for its end but a test's own helper.
- Each test that makes a folder, opens a store, reads the time or runs a
  program runs in the kit. `tests/support/guard.rs`, `Scratch` and its
  helpers, and the tests' own child call go. Each test that starts
  `sluice host` gives the kit `sluice host --stop` through `serve`.
- **BREAKING** for a host only: a hand-over from an image before this change
  to one after it does not pass its runs on. The deploy stops `sluice host`
  first.

## Out of scope

- The skeleton's socket, its `hello`, the start or reach of a resident, its
  hand-over and its end when idle. A command's start of `sluice host` in a
  session of its own stays as it is until a change of weir's designs them.
- How a command runs git, `gh`, `wt` or `sluice`. The change
  `sluices-clients-reach-sluice-host-alone` takes those calls out of the
  commands.
- The waits. No wait of sluice's reads its store, so sluice takes no
  `Watch`. Its watches on memory stay tokio's `watch`.
- Any check of a pattern: no lint list, no crate ban, no count of tests and
  no leak guard.
- sluice's fakes of its own seams, such as git and the forge. They stay
  sluice's, built on the kit.
- The store's sync test against the cloud, `crates/sluice-store/tests/cloud.rs`.
  It needs real time and a store that syncs, and the kit gives neither.
- The code waits on sluice's chore
  `chore--sluices-gate-holds-each-code-rule`, which rewrites sluice's tests
  and must land first.

## Capabilities

### New Capabilities

None.

### Modified Capabilities

- `host-process`: a command stops `sluice host` and waits for its end.
- `test-children`: the kit, not a guard, ends what a test starts. A test
  gives the kit the stop command of each `sluice host` it starts. The
  requirements of the guard go.

## Impact

- Code: `crates/sluice/src/workers.rs` goes. `runs.rs`, `protect.rs`,
  `identity.rs`, `init.rs`, the profiles that run a program, and
  `host_process/mod.rs`, `commands.rs` and `tasks.rs` change.
  `crates/sluice-store/src/drive.rs` takes the resident's `Tasks`.
- Tests: `tests/support/guard.rs`, `tests/support/child.rs` and `Scratch`
  go. Each test of the kinds above runs in `weir_resident::kit::run`.
- Dependencies: `weir-resident` and every weir crate move to one new weir
  revision. `weir-resident` with its feature `kit` joins the
  dev-dependencies of `sluice` and `sluice-store`. `sluice` keeps
  `process-wrap` only for a command's start of `sluice host` in a session of
  its own.
- State: the host's worker records move to `host/children/`.
  `tests/leaks.sh` reads them there.
- Site: `reference/commands.md` names `sluice host --stop`, and
  `reference/state.md` names `host/children/`.
