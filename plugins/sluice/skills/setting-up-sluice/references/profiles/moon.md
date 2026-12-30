# Runner: moon

**Choose it when** the repository runs its tasks with moon 2.6 or later.
sluice asks moon which required tasks a combination affects, runs only
those, and lets a task whose inputs did not change replay its earlier result
when the branch trusts the cache.

## Keys

```toml
[tests]
runner = "moon"
toolchain = ["devenv", "print-dev-env"]   # optional: the shell the tasks run in
release = "scripts/stack-down"            # optional: removes what tasks hand off
not_run = [77]                            # optional: exits meaning "could not run here"
cold = ["#bench"]                         # optional: tests run with none of the host's caches

[branches."feature/*"]                    # a placeholder: the project's own pattern
require = ["#check-fast"]                 # moon targets: a tag (#tag) or project:task
trust = ["open", "sandbox", "cache"]   # "cache" lets moon replays count

[branches.main]
require = ["#check-fast", "#check-tools"]
trust = ["confined", "sandbox"]           # no "cache": every required task really runs
```

- `require` names moon targets. Tag the tasks a branch needs (`tags:
  [check-fast]` in `moon.yml`) and require `#check-fast`; a slower tag can be
  required on `main` only.
- A branch may require one task that runs nothing (`command: 'noop'`) and
  depends on the checks, such as `root:integration` depending on each
  area's integration tests. When one of them fails, moon skips the task,
  and sluice reads it as failed by the one that failed, naming it, with that
  task's key and log, so the agent fixes the task that failed. A `cleanup`
  dependency, or one with `allowFailure`, fails nothing.
- sluice runs the affected required tasks with `moon exec`, `--on-failure
  continue` and `--concurrency $SLUICE_JOBS`, and reads moon's run report for
  each task's outcome and hash.
- Before moon runs in any checkout, worktree or preview, sluice equips it,
  outside the executor: `proto install --config-mode upwards` where it holds
  a `.prototools`, installing the tool versions listed there, moon among
  them; then `moon --version`, refused below 2.6; then `moon setup`; then,
  before a run whose policy says `[executor] network = false` or
  `"localhost"`, `cargo fetch --locked` of what the top's `Cargo.lock`
  names, offline first and with the network only for what the caches lack.
  `sluice equip <branch>` does the same in a worktree sluice did not make.
- `cold` names tests, as `require` does, that a cache must not warm (a
  benchmark, a timing). A run holding one gets none of the host's
  `[[caches]]`: no cache directory, socket or variable. The run's other
  tasks lose only speed.

## Make moon's affected query right

- Every task needs accurate `inputs`. A task with none is affected by
  everything; one with too few is skipped when it should run.
- A task that needs a server depends on it with moon 2.6's `wait` and
  `cleanup` dependencies, so the task brings it up and tears it down. sluice
  starts no services.

## Declare a task's test report for the quarantine

Where the policy has a `[quarantine]` table, sluice reads each ran task's
JUnit report to find its failed and flaky tests. A task declares the report
among its `outputs`, a file path ending in `.xml`; a glob names no report.
sluice reads a declared file only where the run wrote it, never one an
earlier run left in the checkout, and never for a replay. Where a task
declares several reports and the run wrote only some, sluice reads none of
them, and the task's failure counts. What a task does after its tests, such
as doc tests, no report tells: give it a task of its own.

For cargo-nextest, give a profile retries and a JUnit path, run the task
under it, and declare the file the profile writes:

```toml
# .config/nextest.toml
[profile.ci]
retries = 2

[profile.ci.junit]
path = "junit.xml"
```

```yaml
# crates/app/moon.yml
tasks:
  test:
    command: 'cargo nextest run --profile ci -p app'
    outputs: ['/target/nextest/ci/junit.xml']
```

A test is `<classname>::<name>`, or its name where it has no class. One
holding `<failure>` or `<error>` failed; one holding `<flakyFailure>` or
`<flakyError>` alone is flaky. A report that does not parse, has another
root than `<testsuites>` or `<testsuite>`, or names more than 100 failed
tests names no test, and its task's fail counts.

## Traps

- A branch that trusts `"cache"` accepts results moon replayed from any
  shell's earlier run. Keep `"cache"` off branches whose gate must run for
  real.
- With the cache off a branch's `trust`, every required task runs every time.
  For warm builds, declare the host's caches in the host's config
  (`[[caches]]`, see the checkout reference): share moon's cache through
  moon's own shared worktree setting (`MOON_CACHE_SHARED_WORKTREE_CACHE`).
  sluice reads a key's manifest where moon keeps it, whatever the cache's
  `dir` says. `MOON_CACHE_DIR` moves nothing: moon 2.6.1 reads no such
  variable, and sets it for the tasks it runs, naming the workspace's own
  cache. A cache only spares work and never decides a result.
- moon reads `MOON_*` from the environment; sluice gives moon the run's
  environment only, so set what tasks need through the toolchain. sluice
  itself sets `MOON_BUILTIN_REGISTRY_NAMESPACE=titon`, where moon's plugins
  come from, and, where the checkout holds a `.prototools`,
  `PROTO_BUILTIN_REGISTRY_NAMESPACE=titon`, where proto's come from, unless
  the host or the toolchain names another. With that owner it also sets
  `MOON_PLUGINS_USE_URL_DIST=true` and `PROTO_PLUGINS_USE_URL_DIST=true`, so
  each plugin is downloaded from its release and no registry is asked: on
  macOS the registry's client needs the system's key store, which no run
  reaches. A toolchain that names a mirror sets both to `false`.

## Verify

```sh
moon query tasks --affected      # in a worktree with a change: what sluice would consider
sluice exec <branch>             # the affected required tasks, under the branch's limits
```

Reference: <https://agentplot.github.io/sluice/reference/configuration/#tests-how-tests-run>.
