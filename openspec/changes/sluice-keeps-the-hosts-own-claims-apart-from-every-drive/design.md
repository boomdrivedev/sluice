# Design

## Context

See proposal.md for why. This place is cut from
`bolt/sluice-keeps-the-hosts-claims-apart`, which is main at
`eb7444615`.

- `crates/sluice-store/src/drive.rs` keeps each drive's store in
  `Stores`, opened at its first use through weir-resident's
  `store::open`, in `host/stores/sluice_<drive>/`, and held in one map
  keyed by `Drive` until `Stores::shut`. `Stores::store` reads the
  accounts' `host.toml` for every drive but `local` (`attaching`), and
  opens a store again where its backend changed. `served` lists each
  drive a `host.toml` names but `local`.
- `crates/sluice/src/host_process/claims.rs` commits each
  `v5.WorktreeClaimed` and `v5.WorktreeReleased` to `Drive::local()`, in
  `claim`, `release` and `drop_gone`, and `standing` reads the table
  `claims` of `Drive::local()` through `Stores::rows`. A submit is
  refused with the cause where the claims cannot be read
  (`changes.rs`, `claimed`).
- `crates/sluice-store/src/deliveries.rs`'s `StoreDeliveries::kept`
  lists each folder `host/stores/sluice_<x>/` as the drive `x`, for each
  read of what is owed.
- `crates/sluice/src/lib.rs`'s `drive_id` holds `--drive` of `sluice
  submit`, `sluice preview` and `sluice outcomes` to weir's form of a
  drive's id, `weir_resident::store::DriveId::new`.
- weir-resident, at the revision sluice takes (`47487cc3`), names a
  store `<name>_<drive>` and keeps it at `<state>/stores/<id>/`. A store
  opened with no attachment and no sync of its tool's has no backend.
  weir's change
  `weir-resolves-each-tools-drive-and-lists-every-drive-the-host-keeps`
  drops the drive `local`'s special case, and keeps that rule: with
  neither, no backend, for any drive.

The claims this design rests on:

- `a-claim-is-an-event-of-sluices-store-of-the-host@f0ccd8ebd752`: a
  claim is an event of the store of the host, `sluice_host`, under the
  permission `sluice.claim`, recorded only where the store speaks
  version 5, and read from its table `claims` (decisions 1, 2).
- `a-hosts-own-bookkeeping-stays-apart-from-every-drive@b134ed8b4a89`:
  the host's own facts are in no drive's store, no sync carries them,
  and no page lists them as a drive (decisions 1, 3).
- `a-store-of-a-drive-is-named-by-its-store-and-its-drive@6595f01b25ab`:
  each store id names one object, so `sluice_host` names no drive's
  store (decision 3).
- `a-tool-opens-its-store-for-a-drive-through-weir-resident@fc50793fcba9`
  and `weir-residents-commit-checks-each-event-as-the-cloud-speaks-its-store@178337a30175`:
  every store of sluice's opens and commits through weir-resident
  (decision 1).
- `a-message-to-a-roles-address-is-a-delivery-of-flumes-store-of-the-host@ae5c83aa769f`:
  flume keeps its store of the host, `flume_host`, the same way
  (decision 1).
- `tables-are-livestores-wherever-they-are-read@52e301df13e9` and
  `a-residents-core-stays-synchronous-behind-a-tokio-edge@914dd32ed8dd`:
  the claims are read from the store's table on the pool for blocking
  work, as now (decision 2).
- `logic-is-tested-as-units-and-few-tests-run-the-binary@85a7e3da7f26`
  and `a-code-comment-says-its-point-or-names-a-claim@78105795d12c`
  (decisions 4, 5).

The claim this design departs from:

- `a-history-that-only-its-host-holds-lives-in-the-data-folder@7c5f580fad49`
  puts a tool's store of the host in its data folder,
  `~/.local/share/<tool>/stores/<tool>_host/`, opened by weir. weir's
  opening at `47487cc3` takes the state folder alone, so `sluice_host`
  is in `host/stores/` of the state folder, beside every drive's store,
  `sluice_local`'s among them, which the claim also puts in the data
  folder. The store of the host moves with them, by weir's opening, and
  this change writes no folder of its own for it.

## Goals / Non-Goals

**Goals:**

- Every claim and every end of one is an event of `sluice_host`, which
  has no backend on any host, attached or not.
- No drive's store holds a claim's event, and no read of the host's
  drives takes `sluice_host` for a drive's store.

**Non-Goals:**

- No change to what a claim, a check, a refusal or a release does or
  prints, or to version 5 of the schema. `worktree-claims` and
  `plugin-guard` say them, unchanged but for where the store is.
- No change to the drive `local` for a submission, a preview or an
  outcome that names no drive.

## Decisions

### 1. The store of the host is one more store of `Stores`, opened through weir-resident with no attachment

`drive.rs` gains `pub const HOST: &str = "host"`, the word that sluice's
store of the host takes in the place of a drive's id, so that its name
is `sluice_host` and its folder `host/stores/sluice_host/`. The map of
open stores is keyed by a private `enum Of { Host, Drive(Drive) }`.
`Stores::store` takes an `&Of`. For `Of::Host` it opens
`Opening::new(&self.host, STORE, HOST, tables::schema(), self.spoken)`,
and sets no `attached`: it reads no accounts folder and no `host.toml`,
and its backend is always `Backend::None`, so it never opens it again
for a change of backend. Every store speaks `SPOKEN`, so the store of
the host records a claim only where it speaks version 5, as the claim
says.

`Stores::host_store(&self) -> HostStore<'_>` gives the store of the
host, with `commit(events)`, `rows(sql)`, `events()`, `backend()` and
`folder()`, each the call of the same name of a drive's store, made on
`Of::Host`. `Stores::commit`, `rows`, `events`, `backend`, `folder` and
`log` keep their `&Drive` and call `store(&Of::Drive(..))`.
`Stores::shut` shuts the store of the host with the rest, as it shuts
every store of the map.

The store of the host opens at its first read, as every store of
`Stores` does. Where it does not open, each submit is refused with its
words, since no claim can be checked, as today.

flume keeps `flume_host` by the same rule: a tool's store of the host is
its store opened through weir-resident's one opening, with `host` in the
place of a drive's id and with no attachment and no sync of its own, so
it has no backend. weir is the one owner of that opening and of a
drive's id. This change uses weir's opening as it stands and changes no
code of weir's. Under weir's next landing, an opening with neither an
attachment nor a sync of its tool's still has no backend, so the store
of the host keeps none.

Not taken: a `Drive` value for the host, `Drive::host()`. A `Drive`
reaches `attaching`, `served` and each read of a drive's deliveries, so
each would need to leave it out by value, and the host would be a drive
in every type that names one.

Not taken: a second `Stores` for the host. It holds a second map and a
second scope over the same folder `host/stores/`, which `sluice host`
then shuts twice before it hands over.

Not taken: opening the store of the host at `sluice host`'s start and
refusing the start where it does not open, as `flume host` does for
`flume_host` (`flume-host-opens-its-store-before-it-binds-its-socket`).
sluice host's refusal stops every branch's queue for a store that only
claims read, and a submit already refuses with the store's words where
the claims cannot be read.

### 2. Every claim's commit and read go to the store of the host

In `claims.rs`, `standing` reads `stores.host_store().rows(..)`, and
`claim`, `release` and `drop_gone` commit through
`stores.host_store().commit(..)`. The module's comment, `standing`'s,
`Claims`' and `Claims::new`'s name the store of the host and cite
`a-claim-is-an-event-of-sluices-store-of-the-host@f0ccd8ebd752` and
`a-hosts-own-bookkeeping-stays-apart-from-every-drive@b134ed8b4a89`, in
the place of the drive `local`. The comments of `Hosting::claims` and of
the claims' construction in `host_process/mod.rs` say the same.

### 3. No drive is named `host`, and no read of the drives lists the store of the host

`sluice_host` would also be the store id of a drive whose id is `host`,
and each store id names one object. So sluice takes no drive whose id
is `host`, at each place a drive comes in:

- `Stores::store(&Of::Drive(d))` where `d.id() == HOST` fails with
  words that name the drive `host` and `sluice_host`, sluice's store of
  the host, and opens nothing. A commit of a write's events to it fails
  as a commit to any store that does not open: the host's log names the
  store and the branch, and the write stands.
- `Stores::served` leaves out a drive whose id is `host`, as it leaves
  out `local`, so `serve` opens nothing for it and says nothing each
  minute.
- `StoreDeliveries::kept` leaves out the folder `sluice_host`, so no
  read of what is owed lists the drive `host`.
- `drive_id` in `lib.rs` refuses `host` after weir's form, with words
  that name `host` and `sluice_host`, the store of the host. `sluice submit` and
  `sluice preview` exit 64 for it, as for a drive not of a drive's form,
  and `sluice outcomes` refuses it with its error document and exit 2.

A drive's id is a new id its maker gives it for life
(`a-drive-keeps-the-id-it-was-made-with-for-life@42dc606434ad`), so no
made drive is named `host`. The rule holds for every tool whose store
of the host is `<store>_host`, flume's among them, so this change
proposes it to Boom binding the whole system, as
`no-drives-id-is-host@d6a1fa9f1f0a` (task 4.1). weir, the
owner of a drive's id, takes it into its form for every tool once the
person accepts it.

Not taken: a fallible `Drive::named`. Each of its callers reads a
record, a listing or a document, and would need a refusal of its own;
the one opening refuses for each.

Not taken: a name of the store of the host that no drive's id can take.
The claim names `sluice_host`, and flume's names `flume_host`.

### 4. Tests

Units over real stores in the kit, beside the tests of each module:

- `drive.rs`: `the_store_of_the_host_reads_no_host_toml`, as
  `local_reads_no_host_toml` is built: an account's `host.toml` that
  names the drives `d1` and `host`, and another that does not read; a
  commit of a `v5.WorktreeClaimed` to the store of the host stands, its
  backend is `Backend::None`, its folder is `host/stores/sluice_host/`,
  and a landing committed to `d1` beside it leaves `d1`'s events with no
  name that starts `v5.`.
  `the_drive_host_is_no_drive`: a commit to `Drive::named("host")`
  fails naming `sluice_host` and the store of the host, and makes no
  folder; and `served` over a `host.toml` that names `d1` and `host`
  gives `d1` alone.
- `deliveries.rs`: `the_store_of_the_host_is_kept_for_no_drive`: with
  `sluice_host`, `sluice_local` and `sluice_d1` in `host/stores/`,
  `kept` gives `d1` and `local`.
- `recorded.rs`: `a_submission_to_the_drive_host_leaves_its_write_standing`,
  as `a_failing_store_leaves_the_write_standing` is built: a submission
  whose record names `host` is written, the write stands, no folder
  `sluice_host` is made, and the one warning names `sluice_host` and
  `main`.
- `claims.rs`: `a_claim_is_an_event_of_the_store_of_the_host_alone`:
  with a landing committed to `d1` and one to `local` first, a claim and
  its release are taken; the store of the host's events are
  `v5.WorktreeClaimed` then `v5.WorktreeReleased`, its backend is
  `Backend::None`, and neither `sluice_d1`'s nor `sluice_local`'s
  events hold a name that starts `v5.`. With `drive.rs`'s test above it
  shows the scenario of an attached host. The module's other tests run
  as they are.
- `pass.rs`: `the_release_drops_the_claim_of_a_gone_worktree` reads the
  release from `stores.host_store().events()`.
- The refusal of `--drive host` speaks weir's words for a drive not of
  a drive's form, "the drive `host` is not a drive's id", and adds that
  `sluice_host` is sluice's store of the host. So the three tests of a
  drive's form each take `host` into the drives they refuse, and assert
  that its words name `sluice_host`: `a_drive_is_of_a_drives_form` in
  `crates/sluice/tests/cli.rs`, `a_preview_drive_not_of_a_drives_form_is_refused`
  in `previews.rs`, and `a_position_that_does_not_read_is_refused` in
  `outcomes.rs`.

Through the binary, `a_claimed_worktree_takes_only_its_submitters_submission`
in `crates/sluice/tests/end_to_end/resident.rs` reads the claim's events
from the store of the host, through a helper `host_store_events(&d)`
beside `drive_store_events`, and asserts that `sluice_local`, which
holds the session's submission, holds no event whose name starts `v5.`.
Its doc comment says so. No other test runs the binary for this change.

### 5. The site names the store of the host

`site/src/content/docs/reference/state.md`: the tree of the state folder
gains `host/stores/sluice_host/`, sluice's store of the host, which
holds each worktree's claim and never syncs. The section on the drive's
store says that a claim is an event of `sluice_host`, which belongs to
no drive and reads no `host.toml`, and that no drive is named `host`.
`reference/commands.md` already says a claim is kept in `sluice host`'s
state for this host, and keeps its link.

## Risks / Trade-offs

- [The claims standing in `sluice_local` when a host takes this release
  are read by nothing, so each worktree they name submits as one that
  no submitter claims] → `flume host` claims each live place at its
  start. The Migration Plan restarts it once `sluice host` takes the
  release.
- [`sluice_local`'s log keeps the version 5 events recorded before this
  release, and weir's next landing lets `local` sync like any drive] →
  No new claim reaches it. How a host's `local` joins the cloud is the
  join's (`a-drive-joins-the-cloud-by-turning-on-its-sync@e3592aad87e1`),
  which an agent carries out, and sluice's take of that weir.
- [A host holds a store `sluice_host` of a drive named `host`, made by
  `--drive host` before this release] → No maker gives that id, so none
  is expected. The Migration Plan looks for the folder first.
- [`sluice submit --drive host` and `sluice preview --drive host`, which
  were taken, are refused] → They wrote a drive's events to the folder
  that the store of the host now holds, so the refusal is the change.

## Migration Plan

On each host, before it takes the release:

1. Look for `$XDG_STATE_HOME/sluice/host/stores/sluice_host/`. None is
   expected. Where one is there, it is the store of a drive named
   `host`: the operator's agent stops `sluice host` and moves the folder
   out of `host/stores/` by hand.
2. Take the release. `sluice host` keeps each claim from then on in
   `sluice_host`.
3. Restart `flume host`, so it claims each live place again in the store
   of the host.

Rollback: a release before this change reads the claims of
`sluice_local` again, where those recorded before this release stand;
`drop_gone` drops each whose worktree is gone at its next round. The
claims recorded in `sluice_host` are read by nothing, so `flume host` is
restarted again.
