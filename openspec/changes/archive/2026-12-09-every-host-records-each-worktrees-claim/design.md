# Design

## Context

See proposal.md for why. This bolt, `bolt/sluice-records-each-worktrees-claim`,
is cut from main at `e1142f9ec`, which holds the claim of a worktree
(`a-worktree-refuses-a-submission-from-any-but-its-named-submitter`)
and the deliveries that version 4 records
(`every-host-delivers-sluices-outcomes-through-its-drives-store`):

- `SPOKEN` in `crates/sluice-store/src/drive.rs` names versions 1 to 4.
  `Stores::new` takes the versions every store opens speaking as its
  parameter `spoken`, and `sluice host` gives it `SPOKEN`. weir's commit
  refuses any event of a version that list does not name, so each
  `v5.WorktreeClaimed` fails, and `sluice host` answers the claim with
  the store's words naming version 5.
- Three test consts give a list that names 5, so a claim's units commit:
  `SPEAKS_5` in `crates/sluice/src/host_process/claims.rs`, which its
  test helper `claims` gives `Stores::new` and which `pass.rs`'s test
  `the_release_drops_the_claim_of_a_gone_worktree` takes through that
  helper; `SPEAKS_5` in `crates/sluice-store/src/tables.rs`, which the
  three tests of the table `claims` give the kit's store; and
  `SPEAKS_1_TO_5` in `drive.rs`, which
  `a_store_of_versions_1_to_4_opens_with_the_claims_table` gives.
- `crates/sluice/tests/end_to_end/resident.rs` holds
  `a_claim_the_store_does_not_speak_records_nothing`: the real `sluice
  host` refuses a claim naming `v5.WorktreeClaimed` and version 5, and a
  submit in the worktree is queued. Its doc comment names this change as
  the one that proves through the binary each step that needs a claim
  recorded.
- `crates/sluice/tests/end_to_end/processes.rs` holds
  `the_kernel_names_the_process_serving_a_socket`, which proves the
  kernel's two reports through the real `sluice host`. Every other step
  of a claim is a unit over a fake kernel and a real store.

boomdrive-cloud's main marks version 5 spoken in
`workers/control-plane/stores/sluice/pin.json`. The pin names sluice at
`1a1fb48d7`, an ancestor of this bolt, and the trees of `schema/v1/` to
`schema/v5/` on this bolt are the five trees it pins.

## Goals / Non-Goals

**Goals:**

- Each build of sluice speaks the versions the cloud's pin on main marks
  spoken, 1 to 5, and no other.
- Each unit test of a claim opens its store as `sluice host` opens it.
- The real `sluice host` is shown to take a claim, refuse every submit
  from the claimed worktree but its submitter's, keep the claim across a
  restart, and take its release, with both events in the store of
  `local`.

**Non-Goals:**

- No change to the claim, the check, the refusal, a claim's end or the
  session note. What they do and print is in the specs `worktree-claims`,
  `drive-store` and `plugin-guard`, unchanged here but for the
  requirement of `worktree-claims` that keeps a claim in the store,
  which loses its condition on version 5.

## Decisions

### 1. `SPOKEN` names versions 1 to 5

`SPOKEN.versions` is `&[1, 2, 3, 4, 5]`. Its comment says that it names
each version boomdrive-cloud's pin on main marks spoken and no other,
citing `each-tool-offers-only-schema-versions-the-cloud-speaks@91d76824b72e`
and `a-tools-store-schema-is-spoken-once-the-clouds-pin-on-main-marks-it@37ee35a78192`,
and names version 5 as a worktree's claim and its release.

The decision follows the order that claim gives: the tool's main, then
the cloud's pin, then the cloud's mark, then the tool's release. The
first three steps stand, and the pinned trees are this bolt's, so a
release cut after this change offers exactly what the cloud speaks.

Not taken: a list of spoken versions for the drive `local` alone.
`a-worktree-refuses-a-submission-from-any-but-its-named-submitter`
refused it, and with every store now able to take version 5 it would
only give one store a list of its own.

### 2. The claims' unit tests open each store speaking `SPOKEN`, and the three test lists go

The test helper `claims` in `claims.rs` gives `Stores::new` `SPOKEN`,
and its comment no longer says its stores speak version 5 alone.
`tables.rs`'s three tests of the table `claims` give the kit's store
`SPOKEN`, as its other tests do. `drive.rs`'s
`a_store_of_versions_1_to_4_opens_with_the_claims_table` gives `SPOKEN`
both to the store it opens with the tables before version 5 and to the
`Stores` that opens it again. The consts `SPEAKS_5` (twice) and
`SPEAKS_1_TO_5` go, with the `use` of `Spoken` each module's tests
needed for them alone.

`a-tool-has-no-mode-that-only-its-tests-use@5c166944dc3e` decides this:
a list that names what `SPOKEN` names is a second spelling of the one
list every build speaks.

`Stores::new` keeps its parameter `spoken`. That rule names a parameter
that each call reads, to which a test gives another value, as the seam
it allows. Each new version of the store lands on main unspoken and
waits for the cloud's mark, as versions 4 and 5 did, and its units give
this parameter a list that names it until then.

Not taken: removing the parameter, so `Opening::new` takes `SPOKEN`
again. It would change each call of `Stores::new`, in the host and in
every store test, and the next version of the store would add the
parameter back.

### 3. One test through the binary follows a claim from its claim to its release

`a_claim_the_store_does_not_speak_records_nothing` goes. What it proved
no longer happens in any build.

`a_claimed_worktree_takes_only_its_submitters_submission` runs the real
`sluice host` over a repository with a worktree `W` on `change/x`
holding one commit, the host started by a submit of the session `a`.
The test serves a socket `S` with a listener it holds and never accepts
on, so the test's own process is the one the kernel reports serving
`S`. Its steps:

- The test asks `sluice host`, on a connection of its own, to claim `W`
  on `change/x` for `S`. The answer is `ok`.
- No file under `W` and no line of `git config --list` in `W` names `S`.
- `sluice submit main --no-wait` in `W` exits `7`, and its output names
  `W`, `change/x` and `S` and says that nothing was submitted.
- `sluice submit main --check --json` in `W` exits `0` with `conflict`
  null, as a forecast with no conflict does.
- `sluice protect --list --json` in `W` gives `submitter` with `S` and
  `change/x` (`plugin-guard`'s scenario "The read gives the claim").
- The host stops, and a command starts it again. `sluice submit main
  --no-wait` in `W` exits `7` again.
- The test asks, on a new connection, for a submit of `W` to `main` with
  no wait: a `submit` request whose folder is `W`. It is queued, with a
  number.
- The branch's live submissions are `a`'s and that one alone, so the
  refused submits queued nothing.
- The test asks to release `W`'s claim for `S`. The answer is `ok`.
- Once the host stops, `sluice_local` holds one `v5.WorktreeClaimed` of
  `W` for `S` on `change/x` and one `v5.WorktreeReleased` of `W` for `S`
  naming `released`.

The submitter's submit and release go over the socket, as `flume host`
sends them (`a-worktree-names-its-one-submitter@e3f949d727a0`, point 5).
A `sluice` command started by the test is another process, which the
check refuses.

The test is one, not one for each step, by
`logic-is-tested-as-units-and-few-tests-run-the-binary@0846785784c9`.
The units over the fake kernel prove each case of the claim, the check
and the release. This test proves what only the binary shows: the real
store takes each claim event, the real host reads the claim back on
each check, across a restart, and the real kernel's reports pass the
submitter and refuse a command.

Not taken: a step that removes `W` and reads the claim's drop.
`the_release_drops_the_claim_of_a_gone_worktree` proves it over a real
store, and the drop needs no report of the kernel. A step that submits
from `W` after the release: `a_release_by_its_submitter_ends_the_claim`
proves the worktree is then unclaimed, and a second submission of `W`
beside the submitter's would test the queue, not the claim.

### 4. The site says every host records a claim

`reference/commands.md`'s section "A worktree's submitter" loses its
paragraph on a sluice whose state does not speak version 5.
`reference/state.md`'s section on the drive's store loses its sentence
that the host records a claim only where its store speaks version 5.
Neither page names the versions a release speaks elsewhere.

### 5. No new claim

Each decision follows from a claim cited above. The change proposes
nothing to Boom. The proposed claim
`a-claim-is-an-event-of-the-local-drives-store@292907102db8` says a
claim is recorded only where the store speaks version 5, which still
holds, now on every host.

## Risks / Trade-offs

- [A worktree is claimed only once flume's own change makes `flume host`
  claim it, and that change is not built] → Until it is, no claim is
  sent, and every submission is taken as before this change. A claim
  sent before then by another resident is checked as the specs say.
- [A rollback to a release that holds the check but speaks 1 to 4 reads
  each claim recorded before it, since weir checks the versions at a
  commit and not at a read, yet refuses each release and each drop, as
  it refuses every version 5 event] → A claimed worktree then stays
  claimed, and its submitter still submits it, until the host takes a
  release that speaks 5 again. A rollback that far is the operator's
  call, made knowing it; this change adds nothing for it.
- [The gate does not check `SPOKEN` against the cloud's pin] → This
  change names only what the pin marks, checked by hand against
  boomdrive-cloud's main at `0696da0c9`. The check in the gate is out of
  scope (proposal.md).
- [The test through the binary is in the check-tools tier, which no
  gate runs] → Its task names it, and the verify stage runs the
  repository's whole checks once before the change lands.

## Migration Plan

None beyond the release. A host takes it only once the cloud it syncs
with speaks version 5
(`a-host-takes-a-release-only-once-its-cloud-speaks-its-versions@7fc1f50ecc16`,
proposed). A rollback to a release that speaks 1 to 4 refuses each new
claim again; the claims already recorded stay in the log of
`sluice_local`, as every event does, with what Risks says of them.
