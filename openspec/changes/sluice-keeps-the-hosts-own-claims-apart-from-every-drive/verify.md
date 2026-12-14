# Verify

The verify stage of `sluice-keeps-the-hosts-own-claims-apart-from-every-drive`,
on `change/sluice-keeps-the-hosts-own-claims-apart-from-every-drive` at
`4bb4ed358`, cut from `bolt/sluice-keeps-the-hosts-claims-apart` at
`eb7444615`. The work holds, and the change is archived.

## The checks

`sluice exec bolt/sluice-keeps-the-hosts-claims-apart`, run once with no
command, ran the checks the repository names for what the branch touched
since `eb74446`, and exited 0: "passed: 5 tasks", recorded under their
keys for `4bb4ed3`.

| Task | Outcome |
|---|---|
| `root:format` | passed |
| `root:lint` | passed |
| `root:fence` | passed, 8 cases |
| `nix:typecheck` | passed |
| `cli:count` | passed, 29 tests run, 29 passed (1 leaky), 900 skipped |

The one leaky test, `host_process::index::tests::a_look_pushes_no_held_landing`,
passed; it is outside the code this change touched.

## OpenSpec

- `openspec instructions apply --change sluice-keeps-the-hosts-own-claims-apart-from-every-drive --json`:
  state `all_done`, 13 of 13 tasks complete.
- `openspec validate sluice-keeps-the-hosts-own-claims-apart-from-every-drive --strict`:
  "Change 'sluice-keeps-the-hosts-own-claims-apart-from-every-drive' is valid".

## The requirements

### drive-store

**sluice's store of the host belongs to no drive and never syncs.**
`crates/sluice-store/src/drive.rs` adds `HOST`, the private `Of { Host, Drive }`
that keys the open stores, and `Stores::host_store()`, whose `HostStore`
commits, reads rows and events, and gives its backend and folder.
`Stores::store(&Of::Host)` opens with no attachment, so it reads no
`host.toml` and its backend is `Backend::None`; `shut` shuts it with the
rest.

- "An attached host" and "A host.toml that does not read":
  `drive::tests::the_store_of_the_host_reads_no_host_toml` attaches
  `acct-1` for `d1` and `host` beside an `acct-2` whose `host.toml` does
  not read; a `v5.WorktreeClaimed` stands in `stores/sluice_host/`, its
  backend is `Backend::None`, and `d1`'s events hold no `v5.` name.
- "The store of the host after a restart":
  `resident::a_claimed_worktree_takes_only_its_submitters_submission`
  stops and starts the real `sluice host` while the claim stands, then
  reads one `v5.WorktreeClaimed` from `sluice_host`; the existing
  scenario "The host starts again" of `worktree-claims` keeps the claim
  standing across the restart.

**No read of the host's drives takes the store of the host for a drive.**

- "The stores kept for what is owed": `StoreDeliveries::kept` leaves out
  `sluice_host`; `deliveries::tests::the_store_of_the_host_is_kept_for_no_drive`
  gives `["d1", "local"]` beside `sluice_host`.
- "A host.toml that names a drive host": `Stores::served` leaves out a
  drive whose id is `HOST`; `drive::tests::the_drive_host_is_no_drive`
  gives `served` as `["d1"]`, and a commit to `Drive::named("host")`
  fails naming `the drive host`, `sluice_host` and `store of the host`,
  opening no folder.
- "A record that names the drive host":
  `recorded::tests::a_submission_to_the_drive_host_leaves_its_write_standing`
  writes `submit_to(4, Some("host"))`: `Written::Written`, the branch's
  log holds it, no `sluice_host` folder is made, and the one warning
  names `sluice_host` and `main`.

**The drive host is refused.** `drive_id` in `crates/sluice/src/lib.rs`
refuses `host` after weir's form, naming `` `sluice_host` ``; the three
`--drive` options' docs say `host` is no drive.

- "A submit to the drive host": `cli::a_drive_is_of_a_drives_form` takes
  `host` and asserts its words name `` `sluice_host` `` and nothing is
  queued.
- "A preview of the drive host":
  `previews::a_preview_drive_not_of_a_drives_form_is_refused` takes
  `host`, asserts `` `sluice_host` ``, no live preview and no request.
- "The outcomes of the drive host":
  `outcomes::a_position_that_does_not_read_is_refused` takes `host`,
  refused naming `--drive`.

**The store keeps each worktree's claim** (modified). The table `claims`
and version 5's events are unchanged; the claims' reads and commits in
`crates/sluice/src/host_process/claims.rs` now go to
`stores.host_store()`, so the row of each worktree is the store of the
host's. Its three scenarios stay with the existing tests of the table in
`crates/sluice-store/src/tables.rs`: `a_claim_and_its_release_make_one_row`,
`a_release_for_another_socket_ends_no_claim` and `a_new_claim_clears_its_end`.

### worktree-claims

**A claim is kept in sluice's store on every host and nowhere in the
worktree** (modified). `claims.rs`'s `standing`, `claim`, `release` and
`drop_gone` name no `Drive::local()`; `pass.rs`'s
`the_release_drops_the_claim_of_a_gone_worktree` reads the release from
`host_store().events()`.

- "An attached host keeps its claims apart from every drive":
  `host_process::claims::tests::a_claim_is_an_event_of_the_store_of_the_host_alone`
  commits a landing to `d1` and to `local`, then a claim and its release:
  the store of the host holds `v5.WorktreeClaimed` then
  `v5.WorktreeReleased` with `Backend::None`, and neither `d1` nor
  `local` holds a `v5.` name.
- "A claim through the real sluice host":
  `resident::a_claimed_worktree_takes_only_its_submitters_submission`
  reads the claim's events through `host_store_events`, and asserts that
  `sluice_local` holds the session's `v1.Submitted` and no `v5.` event.
- "The host starts again" and "The worktree holds nothing of it" keep
  their existing tests; the change moves which store holds the events,
  not what stands.

## The site and Boom

- `site/src/content/docs/reference/state.md` names `host/stores/sluice_host/`
  in the state folder's tree, says a claim is an event of `sluice_host`
  alone, and that no drive is named `host`; `reference/commands.md`'s rows
  for the three commands say `--drive host` is refused, linking there.
- `boom show no-drives-id-is-host`: version `d6a1fa9f1f0a`, proposed,
  binding the whole system, sourced on
  `a-hosts-own-bookkeeping-stays-apart-from-every-drive@b134ed8b4a89`,
  `a-store-of-a-drive-is-named-by-its-store-and-its-drive@6595f01b25ab`,
  `a-claim-is-an-event-of-sluices-store-of-the-host@f0ccd8ebd752`,
  `a-message-to-a-roles-address-is-a-delivery-of-flumes-store-of-the-host@ae5c83aa769f`
  and `a-drive-keeps-the-id-it-was-made-with-for-life@42dc606434ad`.
- design.md names the claim it departs from,
  `a-history-that-only-its-host-holds-lives-in-the-data-folder@7c5f580fad49`,
  and why: weir's opening takes the state folder alone.
- No file of `schema/` and no line of `crates/sluice-store/src/events/`
  changed.
