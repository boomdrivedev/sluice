# Verify: a-landing-commit-names-the-revision-whose-gate-judged-it

Branch `change/a-landing-commit-names-the-revision-whose-gate-judged-it`
at `d383c5646`, cut from
`bolt/each-landing-names-the-revision-whose-gate-judged-it`. Verified
2026-12-22. The bolt stood at `ea25c304f`, which this branch holds.

## The gate's checks

`sluice exec bolt/each-landing-names-the-revision-whose-gate-judged-it`,
run once in the place with no command, exited 0: 38 tasks passed, 16 of
them replayed, and 22 results were recorded under their keys for
`d383c56`. Among them `root:format`, `root:lint`, `root:commits`,
`root:licenses`, `root:specs`, `root:changes`, `core:test`,
`conformance:test` and `cli:test`.

`core:test` and `conformance:test` ran and passed every test that tasks
1.1 to 3.3 name. `cli:count` reported one of its 31 passing tests as
leaky, `a_refusal_of_sluices_own_keeps_its_words`, in
`profiles::fetches`, which this change does not touch.

Two named checks are in no gate, and each was run once by name through
`sluice exec`:

- `cargo test -p sluice --features tools --test end_to_end
  git::the_local_refs_against_real_git` (task 4.1): passed.
- `vale` on `state.md` and `walkthrough.md` (task 5.1): 0 errors, 0
  warnings and 24 suggestions, exit 0.

## OpenSpec

Run in the place's shell, with OpenSpec 1.14.3:

- `openspec instructions apply --change
  a-landing-commit-names-the-revision-whose-gate-judged-it --json`: 14 of
  14 tasks done, state `all_done`.
- `openspec validate
  a-landing-commit-names-the-revision-whose-gate-judged-it --strict`: the
  change is valid.

## The specs against the work

### A landing commit names the revision whose gate judged it

Met. `landing_message` and `beside_message` in
`crates/sluice-core/src/text.rs` write `Sluice-Judged-At` as the last
line. Their only callers outside tests, `choose_landing` and
`choose_beside` in `crates/sluice-core/src/step.rs`, pass `base`, which
the landing's rules are read at and the branch is moved from.

- One submission lands:
  `s11_a_landing_names_its_verdict_and_leaves_the_session_place` holds the
  whole message, and `B` as the first parent.
- A combination formed before a landing beside:
  `docs_land_beside_two_code_submissions_under_test_and_they_land_carrying_them`.
- A landing behind one that changed the gate:
  `a_combination_behind_a_landing_that_adds_a_check_runs_it_before_it_lands`.
- A bolt's opening landing:
  `a_branch_made_again_stands_on_the_revision_it_was_made_at`, on a branch
  that was deleted and made again.
- A landing of the base taken into a branch that follows it:
  `a_take_lands_with_one_push_and_no_ask`.

### Submissions that land in one push name one revision

Met. Each commit of a push is given the same `base`, while `parent` and
`tip` move on. Each test below asserts one move of the branch.

- Three submissions land on the deepest result:
  `deepest_first_the_longest_passes_and_all_land_on_its_verdict`, first
  parents included.
- An act's docs land beside in one push:
  `a_groups_leading_docs_heads_land_beside_in_the_acts_order`.
- An earlier submission of the push changes the gate:
  `submissions_landed_with_a_gate_change_name_the_revision_before_the_push`.

### No word of a submit reads as the judging revision

Met. Both functions write the agent's name through `text::shown`, which
makes each run of control characters one space.

- Git reads it back: `the_local_refs_against_real_git` reads both messages
  with `git interpret-trailers --parse --no-divider`.
- A subject written as the trailer, and an agent's name that holds a line
  break: `no_word_of_a_submit_reads_as_the_judging_revision` for both
  functions, and `the_local_refs_against_real_git` through git for a
  landing through the queue.

### A landing beside's result reads as passed with nothing run

Met. `a_landing_beside_names_passed_and_what_covers_it` holds the whole
message, with `Sluice-Judged-At` and no `Sluice-Tested`.
`the_local_refs_against_real_git` reads its `Sluice-Result` through
`git log`. `docs_land_beside_two_code_submissions_under_test_and_they_land_carrying_them`
holds that the combination's commits carry `Sluice-Tested`.

### A landing beside names the result that covers it

Met. `two_landings_beside_in_a_row_both_land_with_the_combination` asserts
that both are covered by the result at `L`, that the second's
`Sluice-Result` does not name the first, and that its `Sluice-Judged-At`
does. The other two scenarios are as they were:
`a_landing_beside_names_its_result_and_the_result_that_covers_it` holds
docs landed after a tested landing, and
`docs_land_beside_two_code_submissions_under_test_and_they_land_carrying_them`
holds docs landed after the combination.

## The pages

`state.md`, `walkthrough.md`, `docs/examples/README.md` and `submit.md`
show the trailer last on each landing commit they print. `state.md` and
`submit.md` say what it names.
