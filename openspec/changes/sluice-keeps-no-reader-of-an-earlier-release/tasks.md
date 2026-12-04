# Tasks

Work in the place on `chore/sluice-keeps-no-reader-of-an-earlier-release`,
cut from `bolt/sluice-reads-no-earlier-releases-state`, the base every
`sluice exec` below names. Each commit cites
`an-upgrade-of-flume-or-sluice-starts-with-no-state@3df6bbb4825a`.
Nothing takes the place of what each task removes.

## 1. A pull request's check and a hand-over's withdrawal

- [x] 1.1 Read a check with no block as open in `told`, and drop `held_title`'s, `BLAMED`'s and `CONFLICTED`'s reading of a check's title; they stay the titles sluice writes. Rewrite `the_fields_decide_over_the_words` and `a_request_across_hosts_reads_as_its_check_says` for a check with no block read as open, and remove `an_older_sluices_check_reads_by_its_words` from `crates/sluice/tests/requests.rs`. True when `cargo test -p sluice --lib profiles::github::pulls` passes.
- [x] 1.2 Remove `named_no_host`, so a withdrawal is a hand-over only where its record names `handed_over_to`. Fold `an_older_hand_overs_withdrawal_reads_as_it_was` into `a_hand_overs_withdrawal_holds_no_request` as the request-intake-host spec's "A hand-over's words with no host named". True when `cargo test -p sluice --lib profiles::github::pulls::tests::a_hand_overs_withdrawal_holds_no_request` passes.

## 2. The host's record of running checks

- [ ] 2.1 Drop an older sluice from `host_count.rs` and `host_process/room.rs`: the module and field documentation, the comment on an admission the registry refused, and `a_room_counts_an_older_sluices_admission`. An entry with no branch is one admitted for no branch. True when `cargo test -p sluice --lib host_count host_process::room` passes.

## 3. A checkout's scratch and method

- [ ] 3.1 Make a checkout record's `scratch` a path it must name; remove the scratch under `sluice/.tmp/`, its move at a worktree's next run, and the sweep of `sluice/.tmp/`. A record that names no scratch does not read, and its scratch is kept as an unreadable record's is. Rewrite `an_older_record_names_no_scratch` as `a_record_that_names_no_scratch_does_not_read`, remove `a_place_from_before_takes_the_short_scratch_at_its_next_run` and `a_place_in_the_repository_takes_the_short_scratch_at_its_next_run`, and rewrite `scratch_no_record_names_is_removed` and `a_users_directory_not_its_own_is_not_swept` for the place-scratch spec. True when `cargo test -p sluice --lib profiles::places` passes.
- [ ] 3.2 Refuse `method = "git-worktree"` as any other method: `a_policy_need_not_name_the_method` makes a place from no method alone, `an_unknown_method_is_refused` refuses `"git-worktree"` too, and `refuses_a_checkout_cache` reads `ports` and `ports_from` with no method. True when `cargo test -p sluice --lib profiles::places::checkout_tests` and `cargo test -p sluice-core policy::` pass.

## 4. A run's request

- [ ] 4.1 Make a run's `started_ms` a time its request must name, and a moon run's `store` a path its request must name, with no reading of a moon run's manifests in its place's `.moon/cache` alone for a request that names none. Drop an older sluice from the documentation of `deps`, `nix_system` and `mark`. Rewrite `a_run_noted_with_no_system_reads_no_switch` for a run on a host Nix doesn't manage, and `moon.rs`'s `a_run_with_no_map_reads_a_skipped_target_as_before` for a run its time limit ended. True when `cargo test -p sluice --lib profiles::checks profiles::moon` passes.

## 5. The site

- [ ] 5.1 Drop from `site/src/content/docs` what the configuration page says of `method = "git-worktree"`, what the state page says of `.tmp/`, and what the pull-requests guide says of a check with no block. True when `vale` reports nothing on the three pages.

## 6. The gate

- [ ] 6.1 Validate with `openspec validate sluice-keeps-no-reader-of-an-earlier-release --strict`, and run `sluice exec bolt/sluice-reads-no-earlier-releases-state`. True when both pass.
