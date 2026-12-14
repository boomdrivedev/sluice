# Proposal

## Why

A worktree's claim names a worktree and a socket of one host, so it is a
fact of the host itself. sluice keeps it in `sluice_local`, its store of
the drive `local`. No drive is special any more
(`a-drive-is-the-same-with-or-without-the-cloud@055d3dfccbb2`): `local`
is a drive like any other, and weir's next landing syncs its stores by
the same rule as every drive's. The person ruled that a tool's facts of
the host stay on the host apart from every drive and never sync
(`a-hosts-own-bookkeeping-stays-apart-from-every-drive@b134ed8b4a89`).
sluice keeps each claim in its store of the host, `sluice_host`, which
belongs to no drive and never syncs
(`a-claim-is-an-event-of-sluices-store-of-the-host@f0ccd8ebd752`, which
supersedes `a-claim-is-an-event-of-the-local-drives-store@292907102db8`).

## What Changes

- sluice keeps a store of the host, `sluice_host`, in
  `host/stores/sluice_host/`. It is opened through weir-resident as every
  store is, with no attachment and no sync of its own, so it has no
  backend, reads no `host.toml`, and never syncs, whatever drives the
  host's `host.toml` files name.
- Each claim, `v5.WorktreeClaimed`, and each end of one,
  `v5.WorktreeReleased`, is an event of the store of the host. `sluice
  host` reads the standing claims from that store's table `claims`, and
  keeps no copy. No drive's store, `sluice_local` among them, takes a
  claim's event.
- The store of the host is no drive's store. No read of the host's
  drives lists it: the stores of deliveries and the drives `sluice host`
  serves leave it out.
- **BREAKING**: sluice takes no drive whose id is `host`, the word of
  the store of the host. `sluice submit`, `sluice preview` and `sluice
  outcomes` refuse `--drive host`, before anything is read, as they
  refuse a drive that is not of a drive's form. A drive's id is a new id
  that its maker gives it for life, so no drive that a person made is
  named `host`.
- The site's `reference/state.md` names the store of the host and says
  that it holds each claim.
- The decision that no drive's id is `host` is proposed to Boom.

## Capabilities

### New Capabilities

None.

### Modified Capabilities

- `worktree-claims`: the requirement that keeps a claim in sluice's
  store keeps it in the store of the host, which belongs to no drive and
  never syncs, and its scenario through the real `sluice host` reads the
  claim's events there.
- `drive-store`: the table of claims is the store of the host's; a new
  requirement says what the store of the host is, its name, its folder,
  that it never syncs and that no read of the drives lists it; and the
  requirement on a drive's form refuses the drive `host`.

## Out of scope

- The host's default drive in the place of `local`, for a submission,
  a preview and an outcome that name no drive
  (`a-submissions-drive-is-the-one-its-caller-names@baecdd947821`,
  `a-tool-takes-the-named-drive-else-its-repositorys-else-the-default@cd4a7477c082`).
  It waits on weir's change
  `weir-resolves-each-tools-drive-and-lists-every-drive-the-host-keeps`,
  and on sluice's take of the weir that lands it.
- The sync of `sluice_local` by the rule of every drive. It comes with
  sluice's take of that same weir.
- flume's store of the host, `flume_host`, which holds each message to
  a role's address
  (`a-message-to-a-roles-address-is-a-delivery-of-flumes-store-of-the-host@ae5c83aa769f`).
  It is flume's change, `flume-keeps-role-messages-apart-from-every-drive`.
- weir's form of a drive's id refusing `host` for every tool. It is
  weir's, once the person accepts the claim that this change proposes.
- Moving the claims that `sluice_local` already holds. No code carries
  them over. `flume host` claims each live place at its start, so a
  restart of `flume host` after `sluice host` takes this release claims
  each one again in the store of the host (design.md, Migration Plan).

## Impact

- `crates/sluice-store/src/drive.rs`: the store of the host, its name
  and its opening; `Stores` refuses the drive `host`, and `served`
  leaves it out.
- `crates/sluice-store/src/deliveries.rs`: `kept` leaves out the store
  of the host.
- `crates/sluice/src/host_process/claims.rs`: each claim's commit and
  read go to the store of the host.
- `crates/sluice/src/host_process/pass.rs` and `mod.rs`: a test and the
  comments that name the store of `local` for the claims.
- `crates/sluice/src/lib.rs`: `drive_id` refuses `host`.
- `crates/sluice/tests/cli.rs` and
  `crates/sluice/tests/end_to_end/resident.rs`: a test of the refusal,
  and the test through the binary reads the claims from the store of
  the host.
- `site/src/content/docs/reference/state.md`.
- No file of `schema/` and no line of `crates/sluice-store/src/events/`
  changes: version 5's two events and the table `claims` stay as they
  are, and the store of the host speaks `SPOKEN`, as every store does.
- A host that takes this release keeps no claim in any drive's store.
  The claims recorded before it stay in the log of `sluice_local`, which
  nothing reads for a claim again.
