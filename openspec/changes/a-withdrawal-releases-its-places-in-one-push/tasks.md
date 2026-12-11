# Tasks

Work in the place on `fix/main--a-withdrawal-releases-its-places-in-one-push`,
cut from `main`, the base every `sluice exec` below names. A quick check
runs directly in the place's dev environment. Each commit cites
`a-host-claims-no-run-while-a-place-it-left-stands@f8be9df479a4` and the
claims its task names.

## 1. Only open runs' checkouts are released

- [x] 1.1 `Sluice::drop_withdrawn` in `crates/sluice-core/src/step.rs` lists `Sluice::unclosed(c)` for each obsolete combination, the checkouts of this host's runs not yet closed, as the landing's and the chain's drops do. A new test, `a_withdrawal_releases_only_the_places_its_runs_still_hold`, proves the scenario "Tested many times". Proved by `sluice exec main -- cargo test -p sluice-core --lib -- step::tests::a_withdrawal_releases_only_the_places_its_runs_still_hold`.

## 2. A round's releases are one write

- [x] 2.1 `crates/sluice-core/src/release.rs` gains `try_releases`, which tries each place's release through the checkout seam and writes nothing, and `write_releases`, which writes what became of each, with what its caller writes beside them, in one `update`. `release_made` and `release_held` go through both, so every release of a candidate's place has one path (`a-failed-release-holds-its-place-and-never-its-branch@93765c6b99be`, `a-place-whose-working-copy-is-gone-is-released-once-and-freed@8f15fe78307a`).
- [x] 2.2 `perform_releases` releases the listed places, the held places gone since and the places this host left (`left_places`, which was `release_left`) together through `release_all`; `perform_closes` releases the ended runs' checkouts together and closes each run whose checkout was freed in the same write; the instance that does not keep the branch releases what it left through `release_all`. A new test, `a_withdrawals_places_are_released_in_one_write`, proves the scenario "Six checkouts in one write". Proved by `sluice exec main -- cargo test -p sluice-core --lib -- step::tests::a_withdrawals_places_are_released_in_one_write`.

## 3. A round releases for a bounded time

- [x] 3.1 `RELEASING_FOR`, ten seconds, in `crates/sluice-core/src/release.rs`: `try_releases`, given it, tries no place once that long has passed since its first, read on the core's clock only where a second place could be left, and says it left places. `crates/sluice-fakes/src/lib.rs` gains `World::release_takes`, a release that moves the world's clock.
- [x] 3.2 A round whose recovery left places ends after it; a round whose own releases or closes left places starts no run and, where its closes left them, lands nothing that round; the instance that does not keep the branch claims and starts nothing (`a-host-claims-no-run-while-a-place-it-left-stands@f8be9df479a4`). A new test, `a_round_releases_for_its_time_and_the_next_goes_on`, proves the scenario "A long release goes on in the next round". Proved by `sluice exec main -- cargo test -p sluice-core --lib -- step::tests::a_round_releases_for_its_time_and_the_next_goes_on`.
- [x] 3.3 A new test in `crates/sluice/src/host_process/tasks.rs`, `a_status_read_is_answered_while_a_withdrawals_places_are_released`, drives the core's rounds over the fakes on a repository's worker, and proves the scenario "A status read while the release runs". Proved by `sluice exec main -- cargo test -p sluice --lib -- host_process::tasks::tests::a_status_read_is_answered_while_a_withdrawals_places_are_released`.

## 4. The rule, and the gate

- [x] 4.1 The rule that a long release keeps no read or change of a repository waiting past one round is proposed to Boom as `a-long-release-keeps-no-ask-waiting-past-one-round@9ee46bab6762`, citing this change's design.
- [x] 4.2 The gate's checks pass: `sluice exec main`.
