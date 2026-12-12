# Verify

The change `sluice-host-bounds-its-fetches-across-the-whole-host`, on
`change/sluice-host-bounds-its-fetches-across-the-whole-host` at
`b52c5a1bc`, cut from `bolt/sluice-host-fetches-only-for-its-acts` at
`dcf902d41`. Verified 2026-12-12.

The work holds. The checks pass, every task is done, the change is valid,
and every requirement and scenario is met. The branch does not merge
cleanly onto its bolt as the bolt stands now: see "Landing on the bolt".

## The checks

`sluice exec bolt/sluice-host-fetches-only-for-its-acts` ran once and
passed with exit 0. It ran the gate `#check-static` for the projects the
branch affects since `dcf902d` on the bolt, which is now at `9326cc3`:

- `cli:count` passed: 16 tests, each new test of this change among them.
- `root:format` and `root:lint` passed.
- `nix:typecheck` passed.

sluice recorded 4 results under their keys for `b52c5a1`.

Before it ran, sluice said: `would conflict: crates/sluice/moon.yml,
crates/sluice/src/profiles/fetches.rs with
bolt/sluice-host-fetches-only-for-its-acts`.

Tasks 1.1 and 1.2 name `the_age_of_the_copy_is_kept_across_a_restart`,
which the count does not run. It passed when run alone from the count's
build.

`vale site/src/content/docs/reference/commands.md
site/src/content/docs/reference/state.md` reports 0 errors and 0
warnings. None of its suggestions is on a line that this change added.

## OpenSpec

- `openspec instructions apply --change
  sluice-host-bounds-its-fetches-across-the-whole-host --json` reads 17
  of 17 tasks done, state `all_done`.
- `openspec validate sluice-host-bounds-its-fetches-across-the-whole-host
  --strict` says the change is valid.
- `sh check-changes.sh` passes this change. It fails on three other open
  changes, `a-places-scratch-fits-a-socket`,
  `sluice-host-makes-each-change` and `the-git-hook-asks-sluice-host`,
  which this branch does not touch.
- Task 5.2's claim
  `a-users-sluice-hosts-share-the-hold-of-a-remote-host-and-the-bound-of-reads@86f6acf5b626`
  is proposed in Boom. The decision it cites,
  `sluice-host-alone-fetches-and-only-when-an-act-asks@34b95f7bcec1`, is
  now superseded by `@8b34f363a28c`, which is accepted. Item 4 reads the
  same in both versions, so the work holds under the version that binds.

## Requirements

All are in `reader-tick`. Each test named is in
`crates/sluice/src/profiles/fetches.rs` unless noted otherwise, and each
ran in the count.

- "A refusal of a remote host's sign-in or rate holds back every
  repository on it": "GitHub refuses one repository's rate" and "GitHub
  refuses the sign-in" by
  `a_refused_sign_in_or_rate_holds_every_repository_on_its_host`. The
  held ask makes no call. It gets the remote's words, with sluice's words
  naming `github.com`, the refused repository and the hold's end. Its own
  record stays unwritten, and the first ask after the hold makes one
  call. A repository on `git.example.org` makes its call. The same hold
  reaches reads made outside the fetcher, a fetch of a head by its id
  among them, by `a_held_remote_host_is_read_by_no_try` in
  `crates/sluice/src/profiles/pushed_refs.rs`.
- "A refusal of the sign-in or the rate is read from git's words": "An
  address over SSH" and "A rate limit in the remote's words" by
  `a_refusals_remote_host_is_read_from_the_address`. It covers the
  address forms, each sign-in and rate wording, and the refusals that
  hold one repository alone.
- "A refusal of one repository holds that repository alone": "A
  repository not found" by `a_refusal_of_one_repository_holds_it_alone`,
  with a 404 and a 403 that names no rate besides.
- "Every sluice host of the user honours a hold, and a restart keeps it":
  "sluice host starts again within a hold" by
  `a_hold_is_kept_across_a_restart`. The hold is a file in
  `fetch-holds/` in the user's own directory, which `Bound` names to
  every binding through `UserDir::named`.
- "A wait the remote's words name is kept where it is longer": "The
  remote names five minutes" and "The remote names a shorter wait" by
  `a_wait_the_remote_names_is_kept_where_it_is_longer`. The hold of a
  remote host ends at the later of the wait and the named wait
  (`Flight::drop`).
- "At most 4 reads of a remote run at one time on a host": "Six acts on
  six repositories at one time" by
  `at_most_four_reads_of_a_remote_run_at_one_time_on_a_host`, and "A
  landing while four reads run" by `a_push_waits_for_no_read_of_a_remote`
  in `crates/sluice/src/profiles/pushed_refs.rs`. A try that finds no
  slot is `Attempt::Held(Waited::Slots)`, which the retry policy tries
  again. A push takes no slot.
- "After a restart the floor and the wait resume from the saved record of
  each fetch": "A restart within the floor" and "A restart within the
  wait" by `the_floor_and_the_wait_resume_after_a_restart`. A record with
  no `last_fetch` resumes nothing.
- "The gate counts the calls to a remote under load" takes the tests that
  this spec names: `cli:count`'s filter in `crates/sluice/moon.yml` names
  each of them.

## Landing on the bolt

The bolt took in two changes after this branch was cut:
`sluices-gate-fences-its-git-remote-calls` and
`the-count-runs-the-hosts-own-pass-look-wait-and-intake`. Taking the
bolt in calls for these:

- `crates/sluice/moon.yml`: both sides changed `cli:count`'s comment and
  filter. The filter has to keep the bolt's new tests and this change's
  tests.
- `crates/sluice/src/profiles/fetches.rs`: the bolt added
  `Refusal::read`, `Fetcher::holds_back` and `Fetcher::standing`, and
  `ask` reads `standing`. This branch added `Refusal::words` and
  `Refusal::error`, and the named wait in `ask`. `standing` has to keep
  `named_until`, so `holds_back` holds an ask back for a named wait as
  `ask` does. For `PushedRefs::holds_back` to report a hold of the remote
  host, it has to read the hold through `held_under`, as `ask` does.
- Text merges cleanly, but the build fails: the bolt's
  `under_load_a_repository_asks_its_remote_only_for_an_act` in
  `crates/sluice/src/host_process/tasks.rs` and
  `a_refusal_of_sluices_own_keeps_its_words` call `Fetcher::ask` with one
  argument. This branch gives `ask` two.
- `openspec/specs/reader-tick/spec.md`: the bolt's two changes added
  requirements, and this archive adds this change's. Keep every one.
