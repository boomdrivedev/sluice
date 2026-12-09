# Verify

The change `every-host-records-each-worktrees-claim` on
`change/every-host-records-each-worktrees-claim` at `856356d99`, cut
from `bolt/sluice-records-each-worktrees-claim` at `e1142f9ec`. The
work holds: the gate's checks pass, OpenSpec reads every task done and
the change valid, and the tests each task names pass through sluice.

## The gate's checks

`sluice exec bolt/sluice-records-each-worktrees-claim` ran once, on the
branch as it stands, and exited 0. It ran the `#check-static` tasks the
change affects:

| Task | Outcome |
|---|---|
| `nix:typecheck` | passed, "every case holds" |
| `root:format` | passed, 554 files, 0 changed |
| `root:lint` | passed |

sluice recorded the 3 results under their keys for `856356d`.

## OpenSpec

- `openspec instructions apply --change every-host-records-each-worktrees-claim --json`
  gives `"state": "all_done"`, 5 tasks of 5 complete.
- `openspec validate every-host-records-each-worktrees-claim --strict`
  gives "Change 'every-host-records-each-worktrees-claim' is valid",
  exit 0.

## The tests each task names

Run once each, through sluice against the bolt:

- `sluice exec bolt/sluice-records-each-worktrees-claim -- cargo test -p sluice-store --lib -- drive::tests::a_store_of_versions_1_to_4_opens_with_the_claims_table tables::tests::a_claim_and_its_release_make_one_row tables::tests::a_release_for_another_socket_ends_no_claim tables::tests::a_new_claim_clears_its_end`:
  4 passed, 0 failed (1.1, 1.2).
- `sluice exec bolt/sluice-records-each-worktrees-claim -- cargo test -p sluice --lib -- host_process::claims::tests:: host_process::pass::tests::the_release_drops_the_claim_of_a_gone_worktree`:
  20 passed, 0 failed (1.3).
- `sluice exec bolt/sluice-records-each-worktrees-claim -- cargo test -p sluice --features tools --test end_to_end resident::a_claimed_worktree_takes_only_its_submitters_submission`:
  1 passed, 0 failed (2.1). This test is in the `check-tools` tier, so no
  gate runs it.
- `devenv shell -- vale site/src/content/docs/reference/commands.md site/src/content/docs/reference/state.md`:
  0 errors and 0 warnings (1.4). Vale gave 60 suggestions on the two
  pages, and none is on a line this change touches.

## Tasks against the work

- **1.1** `SPOKEN` in `crates/sluice-store/src/drive.rs` names
  `&[1, 2, 3, 4, 5]`. Its comment names the two claims, says that it
  names each version boomdrive-cloud's pin on main marks spoken and no
  other, and names version 5 as a worktree's claim and its release.
  `Stores::new` keeps `spoken`, and its comment says the host process
  gives it `SPOKEN`. `a_store_of_versions_1_to_4_opens_with_the_claims_table`
  gives `SPOKEN` to the `Opening::new` with `tables::schema_of_version_4()`
  and to the `Stores::new` that opens it again. `SPEAKS_1_TO_5` is gone.
- **1.2** The three claims' table tests in `tables.rs` open the kit's
  store with `crate::drive::SPOKEN`. `SPEAKS_5` and its `use` of
  `Spoken` are gone.
- **1.3** The test helper `claims` in `host_process/claims.rs` gives
  `Stores::new` `sluice_store::drive::SPOKEN`, and its comment says its
  stores speak what the host process's stores speak. `SPEAKS_5` and its
  `use` of `Spoken` are gone. `pass.rs` is not changed. No tracked file
  names `SPEAKS_5`, `SPEAKS_1_TO_5` or
  `a_claim_the_store_does_not_speak_records_nothing`. Every
  `Stores::new` call in the host process, and in every store test, gives
  `SPOKEN`.
- **1.4** `reference/commands.md` loses the paragraph on a sluice whose
  state does not speak version 5. `reference/state.md` loses the
  sentence that the host records a claim only where its store speaks
  version 5. No site page says a host may not speak version 5.
- **2.1** `a_claim_the_store_does_not_speak_records_nothing` and its doc
  comment are gone. `a_claimed_worktree_takes_only_its_submitters_submission`
  does each step of design decision 3, in order. Its doc comment cites
  `a-worktree-names-its-one-submitter@e3f949d727a0` and
  `logic-is-tested-as-units-and-few-tests-run-the-binary@0846785784c9`.

No file of `schema/` and no line of `crates/sluice-store/src/events/`
changes: `git diff e1142f9ec..856356d99` touches neither.

## The spec against the work

`worktree-claims`, "A claim is kept in sluice's store on every host and
nowhere in the worktree":

- **The host starts again.** After `stopped(&d)`, the test's
  `sluice submit main --no-wait` in `W` starts the host again and exits
  `7`.
- **The worktree holds nothing of it.** No file under `W` and no line of
  `git config --list` in `W` names `S`.
- **A claim through the real sluice host.** The claim and the release
  each get `Answer::Ok`. Each `sluice submit main --no-wait` in `W`
  exits `7`, and its output names `W`, `change/x`, `S` and "nothing was
  submitted". The `--check --json` exits `0` with `conflict` null. The
  submitter's `Request::Submit` is queued with a number. `main`'s
  submissions are the session's and the submitter's alone. After the
  host stops, the `v5.` events of `sluice_local` are exactly one
  `v5.WorktreeClaimed` of `W` for `S` on `change/x` and one
  `v5.WorktreeReleased` of `W` for `S` with `why` `released`.

The requirement this change removes is the one that had the condition on
version 5 and the scenario "A store that does not speak version 5". The
two scenarios that it kept stay, word for word, in the requirement that
replaces it.

## Note

The module comment of `crates/sluice/src/host_process/claims.rs` still
says "a claim is recorded only where the store speaks version 5". With
`SPOKEN` naming 5 this is true on every host. It is the claim
`a-claim-is-an-event-of-the-local-drives-store@292907102db8` that design
decision 5 keeps, so it is not a gap.
