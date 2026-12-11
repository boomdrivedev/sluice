# Tasks

Each slow check runs through sluice: `sluice exec main -- <command>`.

## 1. A tag is read through its own runs' tasks

- [x] 1.1 A conformance test reproduces atlas-kit's bolt: a dependency no tag carries fails a combination's first test, the same head is submitted again and passes, and on main its landing reads `#gate` unsigned in each round. Check: `cargo test -p sluice-conformance --test unsigned_pass a_dependency_that_failed_an_earlier_test_of_the_combination_leaves_its_pass_signed`.
- [x] 1.2 `unsigned_checks` reads a tag through each task the combination's runs named, as a check by name, and says why for each check not borne out, in `crates/sluice-core/src/step.rs`; a fake task no tag carries, in `crates/sluice-fakes/src/lib.rs`. Check: the test of 1.1 passes.

## 2. An unsigned pass ends its submission once

- [x] 2.1 `choose_landing` reads a combination the signed results do not bear out failed, each check with `unsigned_pass`, logs `unsigned` with its checks, opens no follow-up, and the round arranges the chain again, blaming its newest submission, in `crates/sluice-core/src/step.rs` and `crates/sluice-core/src/records.rs`. Check: `cargo test -p sluice-conformance --test unsigned_pass an_unsigned_pass_ends_its_submission_once_with_why_and_runs_nothing_again` and `--test peers a_verdict_the_state_alone_holds_lands_nothing`.
- [x] 2.2 `sluice wait` and `sluice status <n>` say `not signed:`, each check with why, and the way on, in `crates/sluice/src/lib.rs` and `crates/sluice/src/words.rs`. Check: `cargo test -p sluice --test cli wait_says_why_a_pass_is_not_signed_and_what_to_do` and `cargo test -p sluice --lib an_unsigned_pass_is_said_with_why_and_its_way_on`.
- [x] 2.3 A row of the report carries `unsigned_pass`, and a pull request's row says it in its Info, in `crates/sluice-seams/src/lib.rs`, `crates/sluice-core/src/verdict_view.rs` and `crates/sluice/src/profiles/github/render.rs`. Check: `cargo test -p sluice --lib a_check_whose_pass_is_not_signed_says_why`.
- [x] 2.4 The state reference names `unsigned_pass`, in `site/src/content/docs/reference/state.md`. Check: `vale site/src/content/docs/reference/state.md` gives no warning.

## 3. The change

- [x] 3.1 Run `openspec validate an-unsigned-pass-ends-its-submission-and-says-why --strict`, and the gate. Check: `sluice exec main`.
- [x] 3.2 Archive the change with `openspec archive an-unsigned-pass-ends-its-submission-and-says-why`.
