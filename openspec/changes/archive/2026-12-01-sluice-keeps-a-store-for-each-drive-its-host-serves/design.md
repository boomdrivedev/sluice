# Design

## Context

See proposal.md for why. This section holds what shapes the approach.

**sluice's records.** A branch's records are files that the records seam
reads and writes: `branch.json`, one document for each submission under
`submissions/` (and under `.finished/` once it is done with), and `log.jsonl`,
which every write only appends to. One write is a `Changes`: files put, bytes
appended and files removed, all or nothing from the version read
(`a-records-write-is-all-or-nothing-from-the-version-it-read`). Each line of
the log is a `LogLine` of `sluice-core`: `submitted`, `testing`, `result`,
`blamed`, `landed`, `found_landed` and about forty more.

**sluice host writes every record.** `sluice host` makes each change
(the change `sluice-host-makes-each-change`) and runs every round
(`residents-do-the-network-and-git-work`). A submit, an amendment and a
withdrawal are calls that `sluice host` runs on its pool for blocking work,
with a binding of the repository that it makes. Every write of a branch's
records goes through the binding's records seam, `Records`, and its
`State::write`. The host process runs a tokio runtime at its edge, and the
core and its seams stay synchronous.

**weir's generator.** W1 landed at weir
`1170d080929c3fc2471d14c8b3a00ac59cceaf5f`. `weir schema gen <schema> --rust
<dir>` writes `mod.rs` and `v<N>.rs` into `<dir>`. Each event is a serde
struct that derives LiveStore's `Event` under its name, and refuses a field
that its schema does not name. The generated code needs `serde`,
`serde_json` and `livestore-schema` in the crate that holds it.
`weir_schema::check(schema, outputs)` compares what the generator would write
with the committed folder, so a tool's test holds them alike with no binary
and no Node. The cloud writes the TypeScript from its pin of the schema
(C3). weir needs Rust 1.99.1.

**LiveStore's Rust client.** It is livestore-contrib's `rust/crates`, at
`a5346d4ac60f9046f39a10353dbe199e20703e39`, the revision that weir's tests
build against. No crate of it is on crates.io. `livestore-sync`'s `Leader`
keeps a store's event log and state in a folder (`Storage::Folder`) and
takes no backend where none is given. `Leader::push` resolves once the batch
is durable. `livestore`'s in-process adapter boots a leader in the same
process, and its `Store` commits typed events. A store's `Schema` names its
tables and a materializer for each event. The client needs tokio, and
`rusqlite` 0.37 with SQLite bundled. Its workspace turns on `serde_json`'s
`preserve_order`.

**No host is attached yet.** `host.toml` will name the drives of an attached
host (`a-hosts-attachment-is-host-toml-alone`), written by F2 and read
through W2's crate. Neither has landed. A host that is not attached is one
drive (`a-store-syncs-only-through-boomdrive-cloud`). W3 builds the one way
a tool opens its store for a drive, and S2 moves sluice to it.

**The sibling change.** flume's F1, `flume-keeps-a-store-for-each-drive-its-host-serves`,
is built beside this one. It meets the same two questions: which drive a
place belongs to on a host that is not attached, and where its store is
kept. Decision 5 answers them for every tool, and proposes the answer to
Boom, so that F1 takes the same one.

This design relies on these claims:

- `each-tool-keeps-its-own-store-for-each-drive`: sluice's store holds
  sluice's records alone, and it is a store of a drive.
- `each-stores-events-have-one-schema-and-one-generator`: the schema is in
  sluice's repository, and weir's generator writes its Rust.
- `the-shared-framework-is-livestore-and-effect`: the store is a LiveStore
  store, through LiveStore's Rust client. No other framework enters.
- `the-residents-skeleton-is-the-one-weir-crate-that-keeps-state`: one
  process leads a store on a host. sluice host is that process.
- `each-stores-schema-is-closed-json-schema-one-folder-per-version` and
  `a-tools-store-carries-only-the-fields-its-schema-names`: every object of
  the schema is closed.
- `a-tools-store-holds-no-repository-content`: no path, task output or file
  of the repository goes into an event.
- `a-store-syncs-only-through-boomdrive-cloud` and
  `no-open-source-tool-needs-the-cloud`: the store has no backend, and
  sluice works the same without the cloud.
- `a-records-write-is-all-or-nothing-from-the-version-it-read`: a write that
  the records refuse commits nothing.
- `residents-do-the-network-and-git-work` and
  `clients-never-fetch-or-start-a-tool`: only sluice host writes records, so
  only sluice host commits events.
- `logic-is-tested-as-units-and-few-tests-run-the-binary`,
  `a-leaked-child-fails-its-test`, `a-gate-test-asserts-no-real-time-bound`:
  the tests' shape.
- `each-part-is-a-moon-project`, `one-task-per-check`,
  `each-tracked-file-has-a-formatter`, `tools-at-their-pinned-versions`,
  `a-tasks-key-names-only-files-the-commit-holds`,
  `no-credential-in-the-repository`, `main-names-version-0-0-0` and
  `the-gate-validates-specs-strictly`: the new crate, its files and the
  toolchain's move.
- The proposed `a-store-of-a-drive-is-named-by-its-store-and-its-drive`
  (C1's, not yet accepted): a store's id is its store's name, an underscore
  and its drive's id. This design follows it.

The design departs from one claim, `a-branchs-records-are-events-in-sluices-store`.
It says a branch's records are events in sluice's store, and the store's
order takes the place of a push leased on the commit read. This change keeps
the branch's records as they are, and the store sits beside them, as the
roadmap's S1 and its brief ask. The store's events are the records' events,
in the records' order, so a later change can make the store the records. No
change of wave 1 does it.

## Goals / Non-Goals

**Goals:**

- sluice's schema, and its Rust generated by weir and held to it by a test.
- Each record that the schema names is an event in the drive's store once
  sluice host writes it, with nothing more and nothing less.
- No reader and no round of sluice changes: a store that fails costs a line
  in the host's log, never a landing.

**Non-Goals:**

- Reading the store. No command of sluice's reads it in this change.
- Taking in what the records held before this change. The store starts
  empty, and holds what sluice host writes from then on.
- Another host's records. On a branch whose records are on its remote, each
  host's store holds the events of what that host wrote.

## Decisions

### 1. The schema: one event for each kind of log line it names

```
schema/
  v1/
    shared.schema.json         repository, branch, revision, submission's number
    Submitted.schema.json      v1.Submitted   sluice.submit
    Combined.schema.json       v1.Combined    sluice.test
    Judged.schema.json         v1.Judged      sluice.judge
    Blamed.schema.json         v1.Blamed      sluice.judge
    Landed.schema.json         v1.Landed      sluice.land
```

Each event is the store's form of one kind of line that sluice already
writes to a branch's log, with the same facts:

| Event | From the log's line | Fields |
|---|---|---|
| `v1.Submitted` | `submitted`, with the submission's document that the same write puts | `repository`, `branch`, `submission`, `head`, `work`, `agent`, `subject` (not required), `after`, `priority`, `attempt`, `submitted_at` |
| `v1.Combined` | `testing` | `repository`, `branch`, `combination`, `submissions`, `combined_at` |
| `v1.Judged` | `result` | `repository`, `branch`, `combination`, `result`, `failed`, `judged_at` |
| `v1.Blamed` | `blamed` | `repository`, `branch`, `submission`, `combination`, `blamed_at` |
| `v1.Landed` | `landed`, and `found_landed` | `repository`, `branch`, `submissions`, `revision`, `how`, `landed_at` |

- `repository` is the repository as sluice names it in its metrics, `o/r`
  from its `origin`, else its folder's name. One host process holds every
  repository of its user, and one drive's store holds many repositories.
- `submission` and `submissions` are the numbers that the branch's records
  give. `head`, `combination` and `revision` are a commit's id, held by the
  pattern of a SHA-1 or a SHA-256 id.
- `work` is the submitter's work as its driver names it: a worktree's
  branch, or a pull request's `pull/<n>`.
- `subject` is the submitter's own words for what lands, which the landing
  commit names it by. It is sluice's record of the submit, not the
  repository's content.
- `result` is sluice's word for a combination's result: `passed`, `failed`,
  `timed out` or `not passed`. `failed` lists the names of the checks that
  failed, by the names that the branch's gate gives them.
- `how` is `tested`, `beside` (a `landed` line marked `beside`) or
  `elsewhere` (a `found_landed` line).
- Each time is the line's own `at`, RFC 3339, `format: date-time`.

A result names its combination, and the combination's `v1.Combined` names
its submissions. So the store reads a submission's verdicts as the records
do, and no event repeats what another holds. The brief names a submission,
its verdicts and its landing. `v1.Combined` and `v1.Blamed` are the parts of
a verdict that the log keeps on lines of their own.

Left out, each by its reason: the worktree's path, the session, the trace
context and the submitting host are of the host, not of the drive
(`a-tools-store-holds-no-repository-content`). A conflict's paths are the
repository's content. The place a combination runs in is a folder on the
host. The runs, their claims and their hosts' signs of life are how sluice
reaches a result, and the result is the event.

The permissions are the cloud's to give a meaning to, by its roles. A
host's principal pushes all five. `sluice.test` and `sluice.judge` are apart
so that a role can see a combination start and not its result. Each file
gives `examples`, which the round-trip test reads.

Alternatives: one event for each line of the log. Most lines are how sluice
works, not what it decided, and the page reads none of them. One
`v1.Judged` that names its submissions and its blame. The blame is written
in a later round than the result where the branch tests the deepest
combination first (`deepest-first-blames-only-after-the-skipped-candidates-have-verdicts`),
and its submissions are on the earlier `testing` line, which the write of
the result does not hold.

### 2. One crate, `sluice-store`, beside the core

`crates/sluice-store` is the moon project `store`, language `rust`. It
holds:

- `src/events/`: `mod.rs` and `v1.rs`, as `weir schema gen schema --rust
  crates/sluice-store/src/events` writes them. No one edits them. treefmt
  leaves the folder out by name, since rustfmt would lay out again what
  prettyplease laid out and the test compares bytes.
- `src/tables.rs`: the store's LiveStore `Schema`, its tables and a
  materializer for each event (decision 7).
- `src/written.rs`: the events of one write (decision 3).
- `src/recorded.rs`: the records seam that commits a write's events
  (decision 4).
- `src/drive.rs`: which drive a repository belongs to, and the drive's store
  on the host (decisions 5 and 6).

It depends on `sluice-seams` and `sluice-core` for the records' types, on
`livestore`, `livestore-schema` and `livestore-sync` at `a5346d4a`, and on
`serde`, `serde_json`, `anyhow` and `tokio`. Its dev-dependencies are
`weir-schema`, `sluice-fakes` and `tempfile`. `crates/sluice` depends on it.
`sluice-core`, `sluice-seams` and `sluice-fakes` do not, so the core's own
build takes no LiveStore, no SQLite and no change of `serde_json`'s
features.

Alternatives: the generated types in `sluice-seams`. Every crate would then
build LiveStore's schema crate, and the core's JSON would be written with
`preserve_order`. A hook in the core's write (`Sluice::carry`). The core
would hold a store's type at each of the ten places that make it, for a
change that only watches the records.

### 3. A write's events come from what the write appends

`written::events(repository, branch, changes) -> Result<Vec<Event>>` reads a
write's `Changes` and nothing else. It reads the lines that the write
appends to `log.jsonl`, in order, and gives one event for each line of a
kind that decision 1 names. A `submitted` line takes its fields from the
submission's document that the same write puts, under `submissions/` or,
for one done with in that write, under `.finished/`. A `submitted` line
whose document the write does not put is an error that names the branch and
the number. Any other line gives no event. A write that appends no line
gives none.

It is a function of its inputs, so each line kind is tested as a unit. What
the records took is what the store gets.

### 4. The records seam that commits, around the one that writes

`Recorded` is a `State` that holds the binding's records and the drive's
store. Every method but `write` asks the records it holds. `write` asks the
records first. Where they answer `Written`, it reads the write's events and
commits them to the drive's store, then answers `Written`. Where they answer
`Refused`, it commits nothing. A commit that fails, or events that cannot be
read, are said once on the host's log through `tracing::warn!`, naming the
store, the repository and the branch. The write stands, and `Recorded` still
answers `Written`: the records decide each round, and the store does not.

`Bound::open_holding` takes the host's drives beside its tokens, as each
binding that sluice host makes shares its tokens. Where it is given them,
the binding's records are `Recorded` around `Records`, with the store of the
repository's drive. A binding with none, as in a command's own process or a
job's, has `Records` alone. Only sluice host writes records, so only its
bindings commit.

Alternatives: a host that reads each branch's log after a write and commits
what its store lacks, by a cursor. On a branch whose records are on its
remote, every host would commit every host's lines, and the cloud would get
each event once from each host. Commit before the write. A write that the
records then refuse would leave events of what never happened.

### 5. A host that is not attached serves one drive, `local`

`drive::of(repository)` answers the drive that a repository belongs to. On
a host that is not attached it answers `local` for every repository: a host
with no cloud is one drive (`a-store-syncs-only-through-boomdrive-cloud`).
The drive's store is named `sluice_local`, by the proposed
`a-store-of-a-drive-is-named-by-its-store-and-its-drive`: the store's name,
an underscore and the drive's id. A drive id of the cloud is a UUID, so
`local` names no drive of the cloud.

The store is kept in the host process's own folder,
`$XDG_STATE_HOME/sluice/host/stores/sluice_local/`, which LiveStore's leader
fills with `eventlog.db` and its `state<hash>.db`. The host process's
`host/lock` holds it, so one process leads it. Removing `host/` removes it
with the rest of the host's state.

This answers, for every tool, the two questions that S1 and F1 meet before
W2, F2 and W3 land. It is proposed to Boom as a decision for the whole
system, `a-host-that-is-not-attached-serves-one-drive-named-local`, so
that flume's store is `flume_local` by the same rule. W3 owns the one way a
tool opens its store, its id and its folder, and S2 moves sluice to it.
`drive::of` is the one place that reads `host.toml`'s drives then.

Alternatives: a drive for each repository. A drive holds many repositories,
and the page reads one store of sluice's for a drive. The host's own id.
The host has no key, and so no id, before W2. Reading `host.toml` here. No
host has one before F2, and W2's crate is its one reader.

### 6. sluice host opens each drive's store once and shuts it

`drive::Stores` lives in the host process's `Hosting`. At the first commit
for a drive, it boots the drive's store through `livestore`'s in-process
adapter: a leader whose storage is the drive's folder and that has no sync
backend, the store's schema, and the host as its peers name it as the
client. `create_store` runs on the host's tokio runtime. A drive whose store
does not open is said on the log, and is tried again at its next commit.

A commit runs on the pool for blocking work, inside the write's call. It
commits the events to the store, then waits until the leader holds them in
its event log, as `Leader::push` resolves once a batch is durable. So a
write's call returns only once its events are on disk, and a hand-over that
follows loses none.

Before the host process ends, idle or stopped, and before it hands over to a
newer sluice, it shuts each store it opened, after every task has finished
its round. A second `sluice host` ends at once at the `host/lock`, before it
opens any store (host-process, "One host process for each user on a host").

### 7. The store's tables are sluice's own

Only events are shared. Each side keeps its own tables
(`each-stores-events-have-one-schema-and-one-generator`). sluice host's
tables are `submissions`, `combinations`, `results`, `blames` and
`landings`, one for each event, each keyed by what names its record: a
submission by its repository, branch and number, a combination and its
result by the repository, branch and combination, a landing by the
repository, branch and revision. Each materializer writes its row by its
key, replacing the row it finds, so an event read twice leaves one row. No
command reads them yet. The tests read them, and a later change's reader
starts from them.

### 8. The dependencies and the toolchain

- livestore-contrib at `a5346d4a`, `livestore`, `livestore-schema` and
  `livestore-sync`, taken by git revision, as weir takes `livestore-schema`.
- weir's crates move from `agentplot/weir` at `9cba691` to
  `boomdrivedev/weir` at `1170d080`, W1's landing, the repository's own name
  now. `weir-delivery`, `weir-pack` and `weir-bounded` move with
  `weir-schema`, so every weir crate is at one revision. What changed in them
  between the two revisions is fixed in sluice in the same task.
- Rust moves to 1.99.1 in `.prototools` and `rust-toolchain.toml`, the least
  release that builds LiveStore's Rust client. A lint that the new release
  adds is fixed where it fires.
- The flake's `cargoLock.outputHashes` names the hash of weir at its new
  revision and of livestore-contrib. On macOS, the package takes `libiconv`
  if its link needs it, as livestore-contrib's own shell gives it.
- `serde_json`'s `preserve_order` reaches `crates/sluice`'s build through
  LiveStore. It changes the order of a `serde_json::Value` object's keys
  only. The cli project's tests hold sluice's records and outputs byte for
  byte, and run with it in the same task that adds the dependency.

### 9. Running weir's generator

weir's binary is built from weir's main, at the revision that sluice's
crates take: `cargo install --locked --git https://github.com/boomdrivedev/weir
--rev 1170d080929c3fc2471d14c8b3a00ac59cceaf5f weir --root <scratch>`. Then
`<scratch>/bin/weir schema gen schema --rust crates/sluice-store/src/events`
writes the Rust, and `weir schema check schema --rust
crates/sluice-store/src/events` passes. sluice commits the schema and the
Rust. The gate holds them alike through the store's own test, which calls
`weir_schema::check` with the Rust output alone, so the gate needs no weir
binary and no Node. sluice writes no TypeScript: the cloud writes it from
its pin (C3).

### 10. The tests

- `sluice-store`'s unit tests, with no process: the generated Rust is what
  weir writes; each example reads and writes back through its type; each
  line kind's event, and the lines that give none; `Recorded` over
  `sluice-fakes`' records, for a write taken, refused, changing nothing, and
  with a store that fails; each materializer's row; and two whole lives
  through `sluice-core` over the fakes and a store in a temporary folder,
  one that lands and one that is blamed, each read back from the tables in
  order.
- `crates/sluice/tests/host_process.rs`, through the binary, a few: two
  repositories' landings in the one store, read once the host stops; a
  landing across a hand-over; a store whose folder cannot be written, while
  the submission still lands; a second host process that opens no store.

## Risks / Trade-offs

- [LiveStore's Rust client is experimental, and its API can change.] →
  sluice takes it at the one revision that weir's tests build against. Only
  `sluice-store` names it. A move of the revision is a change of its own.
- [A commit that fails after its write leaves the store without that
  write's events, and nothing commits them later.] → The records keep them,
  and every reader reads the records. The failure is on the host's log. The
  change that makes the store the records commits before it acts.
- [Each host's store holds only what that host wrote, on a branch whose
  records are on its remote.] → Each host commits its own writes once, so
  the drive's object in the cloud gets each event once when S2 syncs them.
  Without the cloud, such a branch spans hosts that are not one drive.
- [`serde_json`'s `preserve_order` changes the key order of a JSON value
  that sluice writes from a `serde_json::Value`.] → The cli project's tests
  compare sluice's records and outputs byte for byte, in the task that adds
  the dependency. Where one differs, that value is written from a type, or
  its keys are sorted, in the same task.
- [SQLite is built from source with the crate, a longer first build and a C
  compiler in each environment.] → devenv's shell and the flake's build
  already give one. sccache keeps the gate's builds of it.
- [Rust 1.99.1 adds lints.] → The task that moves the toolchain fixes each
  in the crate where it fires.
- [A hand-over or an end that skips the shutdown, a kill, leaves the leader
  with what it already made durable.] → Each commit waits until its events
  are durable, so a kill loses no committed event.
- [`local` is a name, not a drive of the cloud. A host that attaches later
  keeps `sluice_local` with what it wrote before.] → S2 decides what an
  attached host does with it, once W3 names each drive's store.

## Migration Plan

Nothing reads the store, so nothing moves. Once a release holds this
change, sluice host makes `host/stores/sluice_local/` at the first write
after it starts, and commits from then on. Rolling back is a release
without it: the folder stays, unread, and removing it loses nothing that
sluice reads.
