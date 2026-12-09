# Proposal

## Why

boomdrive-cloud now speaks version 5 of sluice's store: its pin on main,
`workers/control-plane/stores/sluice/pin.json`, marks version 5 spoken
(boomdrive-cloud `0696da0c9`), pinned at sluice's `1a1fb48d7` with the
tree `aa775a8fb67e`, the tree of `schema/v5/` on this bolt. `SPOKEN` in
`crates/sluice-store/src/drive.rs` still names versions 1 to 4, so weir
refuses each `v5.WorktreeClaimed`, `sluice host` answers each claim with
that refusal, and no worktree is ever claimed: the check that
`a-worktree-names-its-one-submitter@e3f949d727a0` rules never refuses
anything. The cloud's mark is the step before a tool's release offers a
version
(`a-tools-store-schema-is-spoken-once-the-clouds-pin-on-main-marks-it@37ee35a78192`),
so sluice may now offer it
(`each-tool-offers-only-schema-versions-the-cloud-speaks@91d76824b72e`).

## What Changes

- `SPOKEN` names versions 1 to 5, each a version the cloud's pin on main
  marks spoken. Every host records each claim of a worktree and its end
  in the store of the drive `local`, and refuses a submission from a
  claimed worktree by any process but the one serving the claim's
  socket.
- The unit tests that gave their own list of spoken versions so a claim
  would commit, `SPEAKS_5` in `claims.rs` and `tables.rs` and
  `SPEAKS_1_TO_5` in `drive.rs`, open their stores speaking `SPOKEN`, and
  the three lists go.
- The test through the binary of a claim the store does not speak,
  `a_claim_the_store_does_not_speak_records_nothing`, goes.
- The steps through the binary that
  `a-worktree-refuses-a-submission-from-any-but-its-named-submitter`
  moved out to this change come in as one test of the real `sluice
  host`: a submitter's claim is taken and nothing in the worktree names
  it; a submit in the worktree exits `7` and queues nothing; `--check`
  is answered there; the session note's read names the submitter; the
  claim stands across a restart; the submitter's own submit is queued;
  and its release is taken, with both events in the store of `local`.
- The site's `reference/commands.md` and `reference/state.md` no longer
  say that a host may not speak version 5.

## Capabilities

### New Capabilities

None.

### Modified Capabilities

- `worktree-claims`: the requirement that keeps a claim in sluice's
  store gives way to one that keeps it there on every host, with no
  condition on the versions sluice speaks and no scenario of a store
  that does not speak version 5, and with a scenario that follows one
  claim through the real `sluice host`, from its claim to its release.

## Out of scope

- flume's part, by which `flume host` claims each place's worktree when
  it makes the place, sends each submission of a place itself over
  sluice host's socket, and releases the claim when it removes the
  place. It is flume's own change. Until it lands no worktree is
  claimed, and every submission is taken as before this change.
- The way-on lines of sluice's reports (`submit-hints`) and the board's
  wake texts (`plugin-board`), which still tell an agent in a claimed
  worktree to submit again. A later change of sluice's names the
  submitter there.
- A check in sluice's gate that reads the cloud's pin and refuses a
  `SPOKEN` that names a version the pin does not mark spoken. No tool of
  the family has one, and it waits on a change for the family that no
  repository has proposed yet.
- No file of `schema/` and no line of `crates/sluice-store/src/events/`
  changes; the cloud pinned each version at the tree this bolt holds.
- No change to how `sluice host` takes a claim, checks a submission,
  refuses one or drops a claim, or to what any of them prints. Each
  already does what `worktree-claims`, `drive-store` and `plugin-guard`
  say once the store takes version 5's events.

## Impact

- `crates/sluice-store/src/drive.rs`: `SPOKEN` and its comment; the test
  const `SPEAKS_1_TO_5` goes, and
  `a_store_of_versions_1_to_4_opens_with_the_claims_table` speaks
  `SPOKEN`.
- `crates/sluice-store/src/tables.rs`: the test const `SPEAKS_5` goes,
  and the claims' table tests speak `SPOKEN`.
- `crates/sluice/src/host_process/claims.rs`: the test const `SPEAKS_5`
  goes, and the test helper `claims` opens its stores speaking `SPOKEN`,
  as `pass.rs`'s test of a gone worktree's claim takes them.
- `crates/sluice/tests/end_to_end/resident.rs`: one test goes and one is
  new.
- `site/src/content/docs/reference/commands.md` and `reference/state.md`.
- Every host that runs a release cut after this change records the
  claims it is sent, and refuses a claimed worktree's submissions from
  any process but its submitter's. A host takes that release only once
  the cloud it syncs with speaks version 5
  (`a-host-takes-a-release-only-once-its-cloud-speaks-its-versions@7fc1f50ecc16`,
  proposed).
