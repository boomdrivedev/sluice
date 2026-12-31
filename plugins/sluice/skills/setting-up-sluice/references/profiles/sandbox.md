# Executor: open or sandbox

**Choose `sandbox`** on macOS when the gate should hold tests to their
checkout: they may write only the checkout, their scratch directory and the
host's declared caches, and reach only the network the policy allows
(Seatbelt). **Choose `open`** on
Linux today, or when tests need what a sandbox refuses. `container` is
designed and not built.

## Keys

```toml
[executor]
kind = "sandbox"
network = "localhost"   # false: none; "localhost": 127.0.0.1 and ::1; true: anywhere
memory = "8G"           # refused where the executor cannot hold it
docker = true           # tests may reach the host's container engine

[branches.main]
trust = ["confined", "sandbox"]   # which results satisfy the branch
```

- Every result records which executor ran it and what it held. A branch's
  `trust` says which it accepts: `"confined"` (no agent could reach the
  run), an executor kind, and `"cache"` for moon replays.
- A branch with no `trust` accepts every run sluice starts and no replay.
- `docker = true` means a container may mount any path, so such a run never
  counts as confined. A branch that trusts only `"confined"` then starts
  nothing and says why: trust `"sandbox"` too.
- A submission is tested under the policy that its branch holds already, so
  the one that adds `docker = true` runs without the engine. Land the line
  before the first test that needs it, and before you update a sluice that
  let the sandbox reach the engine without it.
- `docker = true` also asks the host for a container engine that answers, as
  the user sluice runs as, where the tests would reach it: at `DOCKER_HOST`,
  a unix socket (`unix://…`) or a TCP address (`tcp://host:port`), and at
  the usual sockets. A TCP address is asked plainly, or over TLS when
  `DOCKER_TLS_VERIFY` or `DOCKER_TLS` is set, with the certificates in
  `DOCKER_CERT_PATH`, as the engine's own client does; the sandbox lets the
  tests reach that address whatever `network` says. An `ssh://` address and
  Docker contexts are not read. A host where no engine answers runs none of
  the branch's tests and leaves them for a host that can, and
  `sluice exec <branch>` there refuses the tests, saying where it looked. A
  test that did not pass, after which the engine no longer answers, has no
  result: nothing is recorded and nobody is blamed.
- A host whose executor cannot hold a stated limit runs none of the
  branch's tests and leaves them for a host that can; it never runs them
  without it.

## Traps

- Tests that write outside the checkout (`~/.cache`, `/tmp`) fail in the
  sandbox. Point their scratch files at `SLUICE_TMP`. A cache every build on
  the host shares (a compile server's, moon's shared worktree cache) is the
  host's: declare it in the host's file, `[[caches]]` in
  `~/.config/sluice/config.toml` or where the host's configuration is
  managed (the skill's step 6, *The host's file*), with its `dir`, its server's `socket` and
  the `env` its clients read. The sandbox opens each `dir` and `socket`, and
  every run gets the `env`. A repository's policy declares no cache.
- A sandboxed test reaches no server's unix socket outside the folders it
  may write, whatever `network` says: a database's, for example. The
  refusal gives the line that allows it: `socket = "/private/tmp/db/s"`, in a
  `[[caches]]` of the host's file whose `dir` a test may write. Under
  `kind = "open"` it reaches each, but those in `[credentials] deny`.
- No test reaches sluice's host process, so `sluice submit`, `sluice exec`
  and the like fail inside a run, under either executor. Run them outside.
- On macOS a sandboxed test starts no `launchctl`, finds no service of a
  launchd job of the user's, and its notifications reach nobody. A test that
  needs one of these runs under `kind = "open"`.
- Tests that call out to the internet need `network = true`; prefer fakes.
- No test reaches a credential of the host, under either executor: a key,
  a sign-in, the system's key store or an agent. A test that needs one gets
  a read-only one made for it, by `[[credentials.give]]` in the host's file.
  On Linux the host needs `bwrap` for this, from the system's package
  `bubblewrap`: without it the host runs no test, and `sluice exec` and
  `sluice status` say so.
- A test runs without administrator rights, under either executor: `sudo`
  and `su` fail, in `[tests] toolchain` and a task's setup too. A step that
  needs root belongs to the host's own setup.
- That does not cover a container engine: a container may mount any path of
  the host. Tests reach the engine with `docker = true`, and without it
  under `kind = "open"`.
  Nor does it cover what `[preview] command` hands to an engine or a
  process manager, or what an open run writes: whatever its user can. Say
  so to the person who sets the repository up, before they choose one of
  these.
- A host that keeps a release key runs every repository's tests with
  `kind = "sandbox"`, `network = "localhost"` or `false`, and no
  `docker = true`. An open run can write what its user can and reach the
  container engine and other servers' sockets.
- On macOS a test, a sandboxed one too, can read the environment of the
  user's other processes. Keep no secret in the environment of any process
  of the user whose tests run on the host. Only a user of its own for the
  tests closes this.

## Verify

```sh
sluice exec <branch>      # same executor and limits as the gate
```

Reference: <https://agentplot.github.io/sluice/reference/configuration/#executor-what-the-tests-may-touch>.
