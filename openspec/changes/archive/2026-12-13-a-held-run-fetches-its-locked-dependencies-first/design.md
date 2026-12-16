## Context

See proposal.md for why. The sequence lives in
`crates/sluice/src/profiles/checks.rs` as `Equipping`: the toolchain, then
the runner's steps (`Moon::sequence` in `profiles/moon.rs`), each with the
stop it belongs to, `Through::Reading` or `Through::Running`. `start`
equips through `Reading`, asks moon what to run, and equips on through
`Running` only where a check or a command runs. `reads` equips through
`Reading`. The check seam's `equip`, which `sluice equip` reaches through
`Sluice::equip` in `crates/sluice-core/src/equip.rs`, builds a
`RunRequest` with `Limits::default()` and equips through what it is asked.

A run held from the network is one whose policy says `[executor] network`
is `false` (`Network::Denied`) or `"localhost"`. The open executor refuses
such a run in `choose` before anything is equipped, so every held run that
reaches equipping is sandboxed. `offline()` gives such a run's command
`PROTO_OFFLINE=1`, after equipping and never to it. The sandbox confines
writes and lets a run read anywhere, so a held run's cargo reads the cargo
home the environment names; on deneb the host declares `~/.cargo` as a
cache, so the run may write it too.

Claims this design rests on:
`every-working-copy-is-equipped-by-one-sequence@690712ac387f` (the fetch
and its rules), `shared-caches-are-the-hosts-and-change-no-outcome@96658cee6331`,
`sluice-runs-no-readiness-command@50cd45991fbf`,
`a-sandboxed-run-writes-only-where-its-profile-allows@4735b5caf8bd`,
`clients-never-fetch-or-start-a-tool@8aa9c57f19b2` and
`a-branchs-gate-is-its-policys@7356e93803fa`.

## Goals / Non-Goals

**Goals:**

- One test of whether a run is held, read by the offline word and by the
  sequence, so the two never disagree.
- The fetch as one more step of `Equipping`, so every path that equips,
  a combination's run, a session's checks or command, a preview, a pool's
  job and `sluice equip`, gets it with no copy of its own.
- No network call where the caches already hold what the lock names.

**Non-Goals:**

- Any new configuration key. Whether a run is held is the policy's
  `[executor] network`, and where cargo keeps its packages is the run's
  environment, which the host's `[[caches]]` set.
- A time limit of the fetch's own. No step of the sequence has one.

## Decisions

### The fetch is the last step, in `Through::Running`

`Equipping` gains a third part after the runner's steps: the fetch, where
the request is held and its place's top holds `Cargo.lock` beside
`Cargo.toml`. It belongs to `Through::Running`, so `reads`, a submitter's
read and a combination that runs nothing never reach it. Under the moon
runner it follows `moon setup`; under the command runner, the toolchain.

The claim orders it last, and cargo is not there before the setup: under
moon, `proto install` and `moon setup` install the Rust toolchain cargo
comes from. A fetch before `moon setup` would fail on a fresh host.

### One step, `cargo fetch`, two calls

The step is named `cargo fetch`, as sluice runs it, beside `proto install`
and `moon setup`. It calls `cargo fetch --locked --offline` first; only
where that exits non-zero does it call `cargo fetch --locked`. Its outcome
and words are its last call's. Neither call names `--target`, so cargo
fetches every platform's packages: flume's #110 failed in `cargo deny`,
which reads every platform, for `redox_syscall` and `winreg`, which no
build on macOS fetches.

The offline call is what keeps the fetch to what the caches lack. With
every package present, cargo 1.99.1 answered it in 0.6 s with no network
on sluice's own lock, and with an empty `CARGO_HOME` it exited 101 at
once. A single `cargo fetch --locked` asks the registry's index on every
held run even with a warm cache, and with the registry down it would make
every held run on the host one that could not start.

Paths not taken: sluice reading `Cargo.lock` and downloading each crate
itself would be "from the lock alone" to the letter, but would make sluice
write cargo's registry layout, a tool of the cache rather than the lock's
reader, which `shared-caches-are-the-hosts-and-change-no-outcome` keeps
sluice from being. cargo reads the manifests as well as the lock, and with
`--locked` it fetches nothing the lock does not name and writes nothing:
on a workspace whose manifest gained a path dependency the lock lacked,
both calls exited 101 with `cannot update the lock file … because --locked
was passed`, and the lock was byte for byte as before.

### Which lock files

The fetch reads the `Cargo.lock` at the working copy's top, beside its
`Cargo.toml`: the lock of the workspace the gate builds. Every held
branch in the family (sluice, flume, boom, rollway) has exactly that and
no other. Path not taken: every tracked `Cargo.lock` in the tree, which
would fetch for a test's fixture whose lock names crates no check builds,
and so could fail a run for nothing it runs. A nested workspace's lock
waits on its own change (proposal.md). sluice knows the lock by its name
and its reader, cargo, as it knows `.prototools` and proto.

### One test of held, read twice

`held(network: Option<Network>) -> bool` is true for `Denied` and
`Localhost`. `offline()` becomes `kind == Sandbox && held(network)` and
`Equipping` reads `held(request.limits.network)`. Path not taken: the
sequence reading the executor's kind too. The open executor refuses a held
network before equipping, so held alone gives the same answer and also
serves `sluice equip`, which chooses no executor.

### `sluice equip` passes its policy's network

`Equip` in `crates/sluice-seams` gains `network: Option<Network>`, the
policy's `[executor] network`. `Sluice::equip` fills it from
`policy.limits.network`, and the check seam's `equip` builds its
`RunRequest` with `Limits { network, ..Limits::default() }`. The fake check
seam keeps it with the rest of the `Equip`. So a place Flume has sluice
equip (`sluice equip <base> --at <revision> --json`) gets its crates before
its agent's first held `sluice exec`; Flume reads the steps by whatever
name they carry. The fetch runs in sluice host's check seam, as the other
steps do, so the `sluice equip` client fetches nothing itself
(`clients-never-fetch-or-start-a-tool`). Path not taken: `sluice equip`
never fetching, which would make its sequence differ from a run's, which
`every-working-copy-is-equipped-by-one-sequence` names as breaking it.

### A fetch that fails is a failed step, whatever failed it

Either call's failure leaves the step failed, its words cargo's, and
`Equipping::ready` fails the start at `StartFailed::EQUIP` as for any
step: the run could not start, nobody is blamed, and the branch's state
names the host and the step until it starts a run again, all of it
`run-outcome`'s machinery, unchanged. A lock its manifests outgrew fails
the same way, as a stale `flake.lock` fails the toolchain today.

Path not taken: reading cargo's error text to let a lock refusal pass, so
the check would fail and blame the submission. Telling a fault of the code
from one of the host by what a command prints is the probe
`sluice-runs-no-readiness-command` rules out. Such a lock rarely reaches
the queue: an agent's `sluice exec` fails the same way, and work enters the
queue only once its gate's checks pass in its worktree
(`a-branchs-gate-is-its-policys`). One that a combination forms shows in
`sluice status` with cargo's words.

### The fetch's environment

The step runs as the moon steps run, through `Context::argv`, so the
toolchain's script is sourced; with the environment `start` builds for the
run before `offline()` is added, so it has the host's caches' variables
and no `PROTO_OFFLINE`; at the working copy's top. cargo writes where the
run's environment points it, `CARGO_HOME` from a cache's `env` or the
home's `.cargo`, which is where the held run's cargo reads. sluice checks
nothing of that home: the host declares it.

### Tests

Unit tests in `checks.rs` drive `start` over the fake host's scripted
programs, as `a_run_that_runs_a_check_is_set_up` does: `moon_answers`
answers `cargo fetch` and each test scripts the exits it needs. The
`sluice equip` path gets a test over the fakes in `tests/equip.rs`, and
the end-to-end `sluice equip` test a sibling with a stand-in `cargo` that
logs its calls. No test reaches a registry or the host's cargo home.

### The fence reads cargo's fetch as cargo's

`root:fence` fails where a file it does not list runs git's `fetch`
(`a-host-fetches-only-for-an-act-even-under-load@19964faff924`), and its
rules read a string that is exactly `fetch` in an argument list as git's
call. The step's argument lists, `["cargo", "fetch", ...]`, run no git.
Each rule that reads an argument list, in
`.config/ast-grep/rules/git-remote-calls.yml`, leaves out a `fetch`,
`ls-remote` or `pull` that follows `cargo` as its list's first string;
`checks.rs` is not added to the fence's list, since it calls no remote.
A list that names `cargo` after another word, such as git's `-C cargo`,
is still git's. Each rule has a case for each reading.

## Risks / Trade-offs

- [A cold host's first held run downloads every platform's crates] → once
  per host and lock; later runs make one offline call.
- [A git dependency the cache lacks, whose remote needs a credential the
  run's environment lacks] → the fetch is refused, a failed step with
  cargo's words; lending it a credential is a later change (proposal.md).
- [A fetch that hangs holds the run's start, outside the run's time limit]
  → as `proto install` and `moon setup` do today; no step has a limit.
- [Two runs on one host fetch into one cargo home at once] → cargo holds
  its own lock on its package cache; sluice holds none
  (`shared-caches-are-the-hosts-and-change-no-outcome`).
- [A host whose cargo home is not a declared cache] → the fetch still
  fills it, outside the executor, and the held run reads it; a write there
  is refused as before.
