# Tasks

Each check runs through sluice: `sluice exec main -- <command>`.

## 1. The sign of life keeps its own clock

- [x] 1.1 Keep the sign of life a round shows in `SignOfLife`, and show it again with `Sluice::show_alive_again`, in `crates/sluice-core`. Check: `sluice exec main -- cargo test -p sluice-conformance --test run_life a_claim_holds_while_its_holder_shows_its_sign_of_life_between_rounds`.
- [x] 1.2 Write one sign of life at a time on each remote, in `crates/sluice/src/profiles/remote_refs.rs`.
- [x] 1.3 Show it on the worker's own clock, half the bound apart, while its work is in play, in `crates/sluice/src/host_process/tasks.rs`. Check: `sluice exec main -- cargo test -p sluice --lib a_long_pass_keeps_the_hosts_sign_of_life_on_its_own_clock`.

## 2. The release runs apart from the pass

- [x] 2.1 A round of a sluice that releases apart leaves the places nobody can use to that release (`Sluice::releasing_apart`). Check: `sluice exec main -- cargo test -p sluice-core --lib a_round_that_releases_apart_leaves_a_gone_place_to_the_release`.
- [x] 2.2 Begin the release at each pass where none is under way, tell what it freed at the next pass, and run a step's release one at a time with it, in `crates/sluice/src/host_process/pass.rs` and `tasks.rs`. Check: `sluice exec main -- cargo test -p sluice --lib a_release_apart_from_the_passes_holds_none_of_them`.

## 3. The change

- [ ] 3.1 Run `openspec validate a-hosts-sign-of-life-keeps-its-own-clock --strict`. Check: `sluice exec main -- moon run root:specs root:changes`.
- [ ] 3.2 Run the gate's checks: `sluice exec main`.
- [ ] 3.3 Archive the change with `openspec archive a-hosts-sign-of-life-keeps-its-own-clock`.
