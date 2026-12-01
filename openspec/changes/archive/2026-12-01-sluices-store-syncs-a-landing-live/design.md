# Design

## Context

See proposal.md for why. This section holds what shapes the approach.

**sluice's store since S1.** sluice host commits each write's events to a
drive's store: `Recorded` wraps the branch's records, and once the records
take a write it commits the write's events through `drive::Stores`
(`crates/sluice-store`). `drive::of(repository)` answers `local` for every
repository, so every event goes to `sluice_local`, in
`$XDG_STATE_HOME/sluice/host/stores/sluice_local/`. sluice opens the store in
its own way (`open.rs`): LiveStore's in-process adapter over a leader whose
storage is the folder, with no backend, and the host's name as its client
id. The host process's `host/lock` keeps one leader.

**weir-resident.** W3 landed on weir's main at `bfc066e`. `weir_resident::store::open`
takes an `Opening`: the tool's state folder, the store's name, the drive, the
LiveStore schema and, for a tool that syncs, an `Attached`: the path of a
`host.toml` and a source of sync tokens. It keeps the store in
`<state>/stores/<name>_<drive>/`, holds `leader.lock` there, and keeps the
client id in `client-id`. Where the `host.toml` given names the drive, the
backend is the cloud's object at `/sync` of the file's `cloud_origin`, and
each connection asks the token source for a token. The drive `local`, a
drive the file does not name, and no file give no backend. A file that does
not read refuses the opening. The backend stays fixed while the store is
open (`OpenStore::backend`). A commit returns once the leader holds its
events on disk. The opening's end runs on the tool's `TaskTracker`, and a
stop token or `OpenStore::shut` ends it. `weir_resident::store::DriveId::new`
holds a drive's id to its form: letters, digits, `-` and `_`, not empty.
`weir_resident::sync::AttachedTokens` asks `weir-attach` for a token, signed
by the key that a `KeyStore` keeps for the file's path, under the calls'
words that its caller gives.

**The weir fix.** `fix--weir-resident-keeps-its-rules` runs now. It removes
`first_client_id` from `Opening`, keeps a refused token from being asked for
again, and builds the socket's URL with `url`. This change builds on weir's
main once the fix lands, and gives no first client id.

**host.toml.** flume's attach writes one `host.toml` for each account, at
`$XDG_CONFIG_HOME/flume/accounts/<account>/host.toml`, else under
`~/.config/flume/accounts`, and each tool of the host reads each one there
(the proposed `a-hosts-attachment-lies-in-flumes-configuration-folder`). A
file names the account's drives by id. It names no repository: weir's form
refuses a `repositories` key in a drive, and the cloud's attach answer gives
none. The calls' words of host calls version 1 are `boomdrive` and the scheme
`BoomdriveHost`, as flume's attach names them.

**The cloud.** C3, `the-cloud-pins-each-tools-store-schema`, runs now. It pins
sluice's schema at `8296fe83` and marks version 1 spoken, gives a host the
four permissions of sluice's events, and makes a drive's `sluice` store on its
first sync. The cloud's object accepts a version's events only once it is
spoken. The proof against the cloud's local stage needs it landed. weir's
own proof, `crates/weir-resident/tests/cloud.rs`, serves the Worker in its
local stage from a checkout of the cloud by the cloud's `control-plane:preview`
task, and its stand-in member makes a drive and takes attach codes through
the Worker's routes `/api/account/drives` and `/api/account/attach-codes`.

**flume.** F4, `flume-takes-a-launch-from-its-store-under-a-lease`, has flume
take a launch from the offer in `flume_<drive>`, so flume knows the drive of
each place it launches for the cloud. flume's `drive_of` answers `local` for
every place until then.

This design relies on these claims:

- `a-store-syncs-only-through-boomdrive-cloud` and
  `no-open-source-tool-needs-the-cloud`: a store syncs only with its object,
  while the host is attached, and sluice works the same without the cloud.
- `one-accounts-connection-carries-only-that-accounts-work`: a store syncs
  only its own account's repositories, so sluice never guesses a drive.
- `a-drives-repositories-are-the-ones-registered-to-it` and
  `a-drive-counts-only-what-its-own-launches-made`: a repository that the
  host keeps is not a drive's for that reason, and the caller under a drive's
  launch knows the drive.
- `each-tool-keeps-its-own-store-for-each-drive`: each drive has its own
  store of sluice's.
- The proposed `a-tool-opens-its-store-for-a-drive-through-weir-resident`,
  `a-store-syncs-with-its-object-while-host-toml-names-its-drive` and
  `each-tool-takes-livestores-rust-crates-at-weirs-source-and-revision`:
  sluice opens each store through `weir-resident`, its backend follows
  `host.toml`, and sluice takes LiveStore at weir's source and revision.
- The proposed `a-host-that-is-not-attached-serves-one-drive-named-local`
  and `a-store-of-a-drive-is-named-by-its-store-and-its-drive`: the drive
  `local`, and the store `sluice_<drive>`.
- The proposed `a-hosts-attachment-lies-in-flumes-configuration-folder`:
  where each account's `host.toml` lies.
- `the-shared-framework-is-livestore-and-effect`: no framework enters beyond
  LiveStore.
- `an-event-holds-its-text-inline-and-erasing-a-customer-deletes-all-their-stores`:
  a drive's id holds no text of the customer, so `sluice_<drive>` does not
  either.
- `a-tools-store-holds-no-repository-content` and
  `a-tools-store-carries-only-the-fields-its-schema-names`: the events stay
  version 1's, and the drive is the store's, never an event's field.
- `a-branchs-records-are-json-documents-and-json-lines-logs`,
  `a-finished-submission-leaves-the-live-records-unchanged-in-form`,
  `a-carried-submission-keeps-its-number-where-the-new-home-holds-none` and
  `a-submission-names-its-after-entries-its-priority-and-its-submitter`: the
  submission's record gains one optional field, kept as the record moves.
- `residents-do-the-network-and-git-work` and `clients-never-fetch-or-start-a-tool`:
  only sluice host opens a store and syncs it.
- `logic-is-tested-as-units-and-few-tests-run-the-binary`,
  `a-leaked-child-fails-its-test`, `a-gate-test-asserts-no-real-time-bound`
  and `no-credential-in-the-repository`: the tests' shape, and no test reads
  the host's credential store.

The design departs from one proposed claim. Its version
`a-tool-opens-its-store-for-a-drive-through-weir-resident@fc50793fcba9` has
as a consequence that sluice gives its host's name as the first client id.
The weir fix removes the first client id, and the brief asks for no
transition code. So sluice gives none, and an agent writes the client id of
the one folder that S1's code wrote, once, by a step that is not committed
(decision 9).

## Goals / Non-Goals

**Goals:**

- Each submission carries the drive its caller names, and each event reaches
  the store of each drive that its submissions carry.
- Each drive's store opens through `weir-resident`, and syncs while a
  `host.toml` names its drive.
- A test against the cloud's local stage proves that a landing reaches the
  cloud and a second host.

**Non-Goals:**

- A drive guessed from the host, the repository, its remote or the forge.
- Moving events that a store already holds to another drive's store.
- A drive for a write that names no submission. Every event of version 1
  names one.

## Decisions

### 1. A submission's drive is the one its caller names

The caller of a submit names the drive with `--drive <id>`, and sluice never
guesses it. flume, which takes each launch from the offer in `flume_<drive>`,
passes the drive of the launch that made the place. F4,
`flume-takes-a-launch-from-its-store-under-a-lease`, is the step that sets
`--drive`. A submission with no drive goes to the drive `local`.

This is proposed to Boom as the decision
`a-submissions-drive-is-the-one-its-caller-names`, from the answer of
2026-12-01 to this change's question.

Alternatives: `host.toml` names each drive's repositories. The cloud's attach
answer, weir's form and flume's attach change, and the list goes stale when a
repository is registered after the attach. sluice asks flume host which drive
holds a repository. flume gets a command for it, and sluice calls another
tool for each write. A host attached to one drive puts every repository in
it. A repository outside the drive then syncs into it, which
`one-accounts-connection-carries-only-that-accounts-work` forbids.

### 2. The drive travels with the submit, and the record keeps it

`sluice submit` takes `--drive <id>` beside `--subject`. It applies to the
submission from a worktree, to one by name (`--head`), and to each
submission of one act of several worktrees alike. It conflicts with
`--check` and `--status`, which make no submission. The submit refuses a
drive that `weir_resident::store::DriveId::new` refuses, with the usage exit
64 and the words of the refusal, before it reads the branch: weir owns a
drive's form, so sluice and the store agree on it. `--drive local` is taken,
and gives the drive `local`.

The drive goes from the command to sluice host in the submit's request,
`SubmitAsk.drive`, then into the core's `SubmitRequest.drive` and
`GroupRequest.drive`, and into the submission's record as `drive`, beside
`trace`. The field is optional and left out where there is none, so a record
with no drive reads and writes as before, and its format stays
`sluice/submission@1`. A carry copies the record whole, so it keeps the
drive. An amendment does not change it. A new submission from the same place
carries the drive that its own submit names. A submission taken in from a
pull request carries none, as it carries no trace context.

Alternatives: a drive kept for each repository on the host, learned from the
first submit that names one. A repository's registration is the cloud's, and
a guess from the past breaks decision 1. The drive in each log line. The
submission's record is the one place that every line names by number.

### 3. Each event goes to the store of each drive its submissions carry

`written::events` gives, beside each event, the submissions it names: its
own for `v1.Submitted` and `v1.Blamed`, the combination's for `v1.Combined`
and `v1.Landed`, and for `v1.Judged`, the submissions of the candidate whose
revision is the combination. `Recorded::write` reads the drive of each of
those before it hands the write to the records: from the documents that the
write puts, else from the branch's records as the host holds them, with no
fetch (`read_held`, then the finished records), and the candidate from the
`branch.json` that the write puts, else the held one. A write's events are
read before the write, as in S1, so a landing that moves its submissions to
the finished records in the same write still finds them.

Once the records take the write, `Recorded` commits, for each drive in the
order it first appears, that drive's events in the log's order, each event
once to each of its drives. A drive whose commit fails holds back no other
drive. A submission or a candidate whose record cannot be read sends its
event to `local`, and the host's log says so once, naming the branch and the
number. `local` never syncs, so no event reaches a drive it was not named
for. `drive::of` goes, and `Recorded::new` no longer takes a drive.

Alternatives: each branch-wide event to `local` alone. The page then sees a
submission and never its verdict or its landing. The drive of a combination
as the drive of its first submission. A second drive's store then holds its
submission and never its landing.

### 4. Each drive's store opens through weir-resident

`drive::Stores` opens each drive's store through `weir_resident::store::open`,
with the host process's folder as the state folder, the name `sluice`, the
drive, `tables::schema()`, and the `Attached` of decision 5 or none. The
store stays in `host/stores/sluice_<drive>/`, the folder S1 used. weir's
`leader.lock` keeps one leader, beside the host process's `host/lock`. The
folder's `client-id` keeps the client id, a random one where the folder
holds none. `Stores` holds one `TaskTracker` and one stop token for every
store it opens. `Stores::shut` shuts each store, then waits for the tracker.
`Stores::new` takes no client name. `open.rs`, sluice's own way to open a
store, goes, and the tests open a store as `Stores` does.

### 5. The host.toml that names a drive

`Stores` is given the accounts' folder, the key store and the calls' words,
which sluice host gives from the environment: `$XDG_CONFIG_HOME/flume/accounts`
where `XDG_CONFIG_HOME` names an absolute folder, else
`$HOME/.config/flume/accounts`, the host's credential store through
`weir_attach::credential_store`, and the words `boomdrive` and
`BoomdriveHost`. A test gives a scratch folder and a key store in memory, so
no test reads the host's credential store. Given none, `Stores` reads no
`host.toml`, as on a host that was never attached.

For a drive other than `local`, `Stores` reads each `accounts/<account>/host.toml`
through `weir_attach::read_attachment`, in the order of the accounts' ids.
The first file that reads and names the drive gives the opening its
`Attached`: that file's path, and `AttachedTokens` over it, the key store
and the words. Where none names the drive and every file reads, the opening
has no `Attached`, so the store has no backend. Where none that reads names
the drive and a file does not read, `Stores` opens no store: the commit
fails naming the file and its refusals, the host's log says it, the write
stands, and the next commit of the drive tries again. This keeps weir's
rule that a `host.toml` that does not read refuses the opening, for the one
file that could name the drive. The drive `local` reads no file.

Alternatives: each tool keeps its own list of the drives it syncs. Two lists
of one fact. A file that does not read is passed over. A store could then
open with no backend for a drive that the unread file names.

### 6. The backend follows host.toml at each commit

At each commit to a drive other than `local`, `Stores` reads the backend
that the accounts' files give the drive, as decision 5 does, and compares it
with the open store's `backend()`. Where they differ, it shuts the store and
opens it again with the new `Attached`. So a host that attaches, or a drive
that `host.toml` adds or drops, takes effect at the drive's next commit, with
no restart of sluice host, and the store's events that never left the host
are pushed once its backend is the cloud. Reading the files is a few small
reads, and only for a drive that a submission names.

`weir-resident` fixes a store's backend while it is open, so the check is
sluice's. flume's F4 meets the same need. Where flume needs it too, the
check moves into `weir-resident`, one owner that both call.

Alternatives: a watch of the accounts' folder. A task and a watcher for a
change that happens once in a host's life. A restart of sluice host. A host
that runs as a service would never sync a drive attached after it started.

### 7. weir's and LiveStore's revisions move in one commit

The workspace takes every weir crate, `weir-resident` and `weir-attach`
among them, from `https://github.com/boomdrivedev/weir` at weir's main at or
after the landing of `fix--weir-resident-keeps-its-rules`. In the same
commit, `livestore`, `livestore-schema` and `livestore-sync` move to the
source and revision that weir's workspace names:
`https://github.com/afterthought/livestore-contrib` at
`cf7fd4cb121b046e8785303ec9d06faf3b9b75e5`
(`each-tool-takes-livestores-rust-crates-at-weirs-source-and-revision`), so
one build holds one copy of each crate. `livestore-sync-cf` comes through
`weir-resident`, and sluice names it nowhere. The flake's
`cargoLock.outputHashes` names the hashes of both sources at their new
revisions. What changed in weir's crates since `1170d080` is fixed where
sluice uses them.

### 8. The proof against the cloud's local stage

`crates/sluice-store/tests/cloud.rs` holds one test, ignored unless named,
as weir's own proof is. `crates/sluice-store/cloud.sh` serves the cloud's
Worker in its local stage from a checkout of the cloud, which
`SLUICE_STORE_CLOUD_TREE` names, by the cloud's `control-plane:preview`
task on a free port. It runs the test with the Worker's origin in
`SLUICE_STORE_ORIGIN`, and ends the preview on exit, whether the test passed
or not. The moon task `store:cloud` runs the script, never cached and never
run by a gate, since it needs a checkout of a private repository.

The test's stand-in member makes a drive and takes two attach codes. Each of
two hosts attaches with `weir_attach::attach`, its key in a key store in
memory, and writes its `host.toml` into an accounts folder of its own. The
first host's `Stores`, given that folder, backs `Recorded` over
`sluice-fakes`, and a life runs through `sluice-core`: a submission with the
drive is submitted, tested in a combination that passes, and landed. The
second host opens `sluice_<drive>` through `weir-resident`, attached, and
within 30 seconds its event log holds the submission's `v1.Submitted`,
`v1.Combined`, `v1.Judged` and `v1.Landed` in that order, and its
`landings` table holds the landing. Neither host's store folder holds a
sync token's secret. The test is outside the gate, so its 30 seconds bound
no gate run.

Alternatives: the proof through the binary. The binary reads the host's
credential store for its key. A proof at the level of `Stores` takes a key
store in memory, as weir's does, and runs the same `Recorded` that sluice
host runs.

### 9. The client id of S1's one folder

S1's code opened `sluice_local` with the host's name as its client id, and
wrote no `client-id`. On a host where that folder holds events and no
`client-id`, an agent writes the host's name into `client-id`, once, before
a sluice with this change opens it, by a step that is not committed. On
deneb that is `deneb`, the `[peers] name` of its settings, in
`~/.local/state/sluice/host/stores/sluice_local/client-id`. No code of
sluice reads or writes a client id, and no code serves a folder that S1
wrote.

## Risks / Trade-offs

- [flume passes no drive until F4 lands.] → Until then, every submission
  that flume makes goes to `local`, and the page sees none. The proof passes
  `--drive` itself, so this change shows a landing reaching the cloud.
- [A submission taken in from a pull request carries no drive.] → It stays
  on the host, as with no drive. A later change carries the drive through
  the request.
- [A combination that holds submissions of two drives puts each drive's
  `v1.Combined`, `v1.Judged` and `v1.Landed`, with every submission's
  number, in both stores.] → The numbers are of one branch of one
  repository, and an event holds no text of another submission.
- [A `host.toml` that does not read keeps a drive's store closed, and the
  events of each write meanwhile never reach the store.] → The host's log
  names the file at each commit, the branch's records keep every write, and
  every reader reads the records. This is S1's accepted cost of a commit
  that fails.
- [Reading the accounts' files at each commit costs a few reads.] → Only for
  a drive that a submission names, never for `local`.
- [LiveStore's Rust client comes from a fork, `afterthought/livestore-contrib`.]
  → weir's workspace names it, and a move to upstream is a new revision of
  weir that sluice follows with its pin.
- [Two TLS providers in one build: `ring` through weir's socket and
  `aws-lc-rs` through sigstore.] → `weir-resident` installs `ring` as the
  process's default where none is installed (weir's design 9).
- [A random client id for a new store folder.] → The folder keeps it, so a
  store keeps one client id for its life.

## Migration Plan

1. `fix--weir-resident-keeps-its-rules` lands on weir's main, and C3 lands on
   the cloud's main.
2. This change lands. On deneb, the step of decision 9 runs where the
   folder holds events and no `client-id`.
3. Once a release holds it, sluice host keeps each drive's store in
   `host/stores/sluice_<drive>/`. A submission with no drive goes to
   `sluice_local` as before.

Rolling back is a release without it. Each `sluice_<drive>` folder stays,
unread, and removing one loses nothing that sluice reads.
