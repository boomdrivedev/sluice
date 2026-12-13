# Verify

The change `sluice-host-bounds-its-fetches-across-the-whole-host`, on
`change/sluice-host-bounds-its-fetches-across-the-whole-host` at
`1be0037c9`, cut from `bolt/sluice-host-fetches-only-for-its-acts` and
taking it in at `9326cc33b`. Verified 2026-12-12.

The work holds. The checks pass, every task is done, the change is valid,
and every requirement and scenario is met.

## The checks

`sluice exec bolt/sluice-host-fetches-only-for-its-acts` ran once and
passed with exit 0. It ran the gate `#check-static` for the projects the
branch affects since `9326cc3` on the bolt, which is now at `c3818dd`:

- `cli:count` passed: 19 tests, each of this change's among them. nextest
  reported `a_refusals_remote_host_is_read_from_the_address` and
  `a_push_waits_for_no_read_of_a_remote` as leaky, which
  `.config/nextest.toml` passes; `tests/leaks.sh` found no process left.
- `root:format`, `root:lint` and `root:fence` passed.
- `nix:typecheck` passed.

sluice recorded 5 results under their keys for `1be0037`. It said no
conflict with the bolt, and `git merge-tree` of the branch and the bolt
at `c3818dd` merges with no conflict.

Tasks 1.1 and 1.2 name `the_age_of_the_copy_is_kept_across_a_restart`,
which the count does not run. It passed when run alone from the count's
build.

`vale site/src/content/docs/reference/commands.md
site/src/content/docs/reference/state.md` reports 0 errors and 0
warnings.

## OpenSpec

- `openspec instructions apply --change
  sluice-host-bounds-its-fetches-across-the-whole-host --json` reads 18
  of 18 tasks done, state `all_done`.
- `openspec validate sluice-host-bounds-its-fetches-across-the-whole-host
  --strict` says the change is valid.
- Task 5.2's claim
  `a-users-sluice-hosts-share-the-hold-of-a-remote-host-and-the-bound-of-reads@86f6acf5b626`
  is proposed in Boom. The decision it cites,
  `sluice-host-alone-fetches-and-only-when-an-act-asks@34b95f7bcec1`, is
  superseded by `@8b34f363a28c`, which is accepted. Item 4 of the
  accepted version holds the hold of a remote host, the named wait, the
  bound of 4 and the restart as this change builds them, so the work
  holds under the version that binds.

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
  `fetch-holds/` in the user's own directory, which `UserDir::named`
  names to every binding.
- "A wait the remote's words name is kept where it is longer": "The
  remote names five minutes" and "The remote names a shorter wait" by
  `a_wait_the_remote_names_is_kept_where_it_is_longer`. `Fetcher::standing`
  keeps an ask unanswered by a call while a named wait stands, so
  `Fetcher::ask` and `Fetcher::holds_back` both honour it.
- "At most 4 reads of a remote run at one time on a host": "Six acts on
  six repositories at one time" by
  `at_most_four_reads_of_a_remote_run_at_one_time_on_a_host`, and "A
  landing while four reads run" by `a_push_waits_for_no_read_of_a_remote`
  in `crates/sluice/src/profiles/pushed_refs.rs`. A try that finds no
  slot is held, and the retry policy tries it again. A push takes no
  slot.
- "After a restart the floor and the wait resume from the saved record of
  each fetch": "A restart within the floor" and "A restart within the
  wait" by `the_floor_and_the_wait_resume_after_a_restart`. A record with
  no `last_fetch` resumes nothing.
- "The cloud's asks of previews wait out a refusal" (modified): "A
  refusal's wait" by `a_refused_ask_holds_asks_back_for_its_wait` in
  `crates/sluice/src/profiles/branches.rs`, and "A hold of the remote
  host" by `a_hold_of_the_remote_host_holds_asks_back` in
  `crates/sluice/src/profiles/pushed_refs.rs`. `Fetcher::holds_back` is
  told the remote host as `Fetcher::ask` is and gives the hold's refusal
  where no refusal of the repository's own stands, so
  `PushedRefs::holds_back` and `Branches::holds_back` report it, and the
  pass takes no ask of a preview of `o/b` while `github.com` is held.
  Before `o/a`'s refusal, `o/b` held nothing back.
- "The gate counts the calls to a remote under load" takes the tests that
  this spec names: `cli:count`'s filter in `crates/sluice/moon.yml` names
  each of them.
