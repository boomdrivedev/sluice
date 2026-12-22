# Tasks

Each check below is run in the place's shell as CLAUDE.md's "Running
checks" has it, with the place's base.

## 1. The two messages name the judging revision

- [x] 1.1 In `crates/sluice-core/src/text.rs`, `landing_message` and `beside_message` take `judged_at: &Rev` and write `Sluice-Judged-At: <judged_at>` as the message's last line, after `Sluice-Result`; in `crates/sluice-core/src/step.rs`, `choose_landing` and `choose_beside` pass `base`. Their comments, and the one on `LandingCommit::message` in `crates/sluice-seams/src/lib.rs`, say that the message names the revision whose gate judged the entry. `the_default_subject_names_the_work_by_its_subject` and `a_landing_beside_names_passed_and_what_covers_it` hold the whole message with the new line. Check: `cargo test -p sluice-core --lib text::tests`
- [x] 1.2 Both functions write the agent's name in `Sluice-From` through `text::shown`. A new test in `text.rs`, `no_word_of_a_submit_reads_as_the_judging_revision`, gives both functions an agent's name holding a line break and `Sluice-Judged-At: beef`, and, with the landing subject `{from}`, the subject `Sluice-Judged-At: beef`: the first line is the subject as written, and the last paragraph holds one line that starts `Sluice-Judged-At:`, naming the revision passed. Check: `cargo test -p sluice-core --lib no_word_of_a_submit_reads_as_the_judging_revision`

## 2. Each landing through the queue names the revision its push moved the branch from

- [ ] 2.1 `sluice-conformance` has one helper that reads the one `Sluice-Judged-At` of a landing commit's message, for the tests below, and `s11_a_landing_names_its_verdict_and_leaves_the_session_place` in `src/shared.rs` holds the whole message with the trailer naming the branch's revision before the landing. Check: `cargo test -p sluice-conformance --test scenarios s11_a_landing_names_its_verdict_and_leaves_the_session_place`
- [ ] 2.2 `deepest_first_the_longest_passes_and_all_land_on_its_verdict` in `src/shared.rs` asserts that all three commits name the branch's revision before the push, and that the second's and third's first parents are the commits before them. Check: `cargo test -p sluice-conformance --test landing deepest_first_the_longest_passes_and_all_land_on_its_verdict`
- [ ] 2.3 A new test in `tests/verdicts.rs`, `submissions_landed_with_a_gate_change_name_the_revision_before_the_push`: on a branch that tests deepest first, a submission that adds a required check and one after it land in one push, and both name the revision before the push. Check: `cargo test -p sluice-conformance --test verdicts submissions_landed_with_a_gate_change_name_the_revision_before_the_push`
- [ ] 2.4 `a_combination_behind_a_landing_that_adds_a_check_runs_it_before_it_lands` in `tests/verdicts.rs` asserts that the landing that adds the check names the revision before it, and that the combination behind it names that landing. Check: `cargo test -p sluice-conformance --test verdicts a_combination_behind_a_landing_that_adds_a_check_runs_it_before_it_lands`
- [ ] 2.5 `a_branch_made_again_stands_on_the_revision_it_was_made_at` in `tests/branches.rs` asserts that the made branch's opening landing names the revision it was made at. Check: `cargo test -p sluice-conformance --test branches a_branch_made_again_stands_on_the_revision_it_was_made_at`
- [ ] 2.6 `a_take_lands_with_one_push_and_no_ask` in `crates/sluice-core/src/step.rs` asserts that the take's landing commit on `bolt/x` names `bolt/x`'s revision before the push. Check: `cargo test -p sluice-core --lib a_take_lands_with_one_push_and_no_ask`

## 3. Each landing beside names it too

- [ ] 3.1 `docs_land_beside_two_code_submissions_under_test_and_they_land_carrying_them` in `crates/sluice-conformance/tests/beside.rs` asserts that the docs' commit names the revision before it, and that each commit of the combination formed before it names the docs' landing where one push lands both. Check: `cargo test -p sluice-conformance --test beside docs_land_beside_two_code_submissions_under_test_and_they_land_carrying_them`
- [ ] 3.2 `two_landings_beside_in_a_row_both_land_with_the_combination` asserts that the second's `Sluice-Result` names no revision of the first, in place of its whole message, and that its `Sluice-Judged-At` names the first. Check: `cargo test -p sluice-conformance --test beside two_landings_beside_in_a_row_both_land_with_the_combination`
- [ ] 3.3 `a_groups_leading_docs_heads_land_beside_in_the_acts_order` asserts that both commits of the one push name the revision before it. Check: `cargo test -p sluice-conformance --test beside a_groups_leading_docs_heads_land_beside_in_the_acts_order`

## 4. Git reads the trailer back

- [ ] 4.1 `the_local_refs_against_real_git` in `crates/sluice/tests/end_to_end/git.rs` commits the message `landing_message` writes, in place of the one typed there, and the one `beside_message` writes, each naming `onto`. `git interpret-trailers --parse --no-divider`, given each commit's message, prints every `Sluice-*` trailer sluice wrote, five for the landing and four for the one beside, among them one `Sluice-Judged-At` whose value is `onto` in full; it prints the same one for a landing whose first line is `Sluice-Judged-At: beef` and whose agent's name holds a line break and those words. The test needs git, so it is in the check-tools tier, which no gate runs, and is run here by name. Check: `cargo test -p sluice --features tools --test end_to_end git::the_local_refs_against_real_git`

## 5. The pages that show a landing commit

- [ ] 5.1 `site/src/content/docs/reference/state.md` ("What a landing looks like in history") and `site/src/content/docs/guides/walkthrough.md` show `Sluice-Judged-At` as the last trailer of each landing commit they print, with the full revision, and `state.md` says that it names the revision of the branch whose checks and policy the submission was judged by, that submissions landed together name the same one, and that the commit's first parent is another commit for all but the first of them. Check: `vale site/src/content/docs/reference/state.md site/src/content/docs/guides/walkthrough.md`
- [ ] 5.2 `docs/examples/README.md` and `plugins/sluice/skills/using-sluice/references/submit.md` ("Landing commits") show the trailer on each landing commit they print, and `submit.md` says what it names. Check: `treefmt --ci --no-cache docs/examples/README.md plugins/sluice/skills/using-sluice/references/submit.md`
