# Verify: a-landings-first-line-is-its-submits-conventional-subject

Branch `change/a-landings-first-line-is-its-submits-conventional-subject`
at `644e78231`, cut from
`bolt/a-merges-first-line-is-the-title-of-its-work` at `b45b4b83d`.
Verified 2026-12-23.

**Outcome: the checks pass and every requirement is met.**

## The gate's checks

`sluice exec bolt/a-merges-first-line-is-the-title-of-its-work`, run once
in the place with no command, exited 0: 17 tasks passed.

They are `root:format`, `root:lint`, `root:fence`, `root:changes`,
`root:commits`, `nix:typecheck`, `plugin-sluice:validate`, `core:test`
(351 tests), `core:count`, `cli:test` (1706 tests), `cli:count`,
`cli:aws`, `forge:test`, `forge-fake:test`, `fakes:test`, `store:test` and
`conformance:test` (519 tests).

The run left out `cli:dist-x86_64-linux`, `cli:dist-aarch64-linux` and
`site:archive`, which run only in the forge.

## OpenSpec

With the repository's pinned OpenSpec, 1.14.3:

- `openspec validate <change> --strict`: the change is valid.
- `openspec instructions apply --change <change> --json`: 12 of 12 tasks
  done, state `all_done`.
- In a scratch copy of `openspec`, `openspec archive <change> --yes`, then
  `openspec validate landing-subject --type spec --strict`, pass.

## The specs against the work

Delta spec `specs/landing-subject/spec.md`: two modified requirements and
two added. Each test named here passed in the gate's run, unless said.

### A landing commit names the work by its subject or its branch

Met.

- No pull requests:
  `a_subject_on_a_branch_with_no_pull_requests_names_its_landing`.
- No subject: `with_no_subject_a_landing_is_named_by_its_branch`.
- A policy's own subject: `a_policys_own_subject_takes_it_as_from`.
- No subject field in the record:
  `with_no_subject_the_work_is_named_by_its_branch`, whose record has none.

### A submission taken from a pull request keeps its title

Met.

- Opened by sluice:
  `a_request_sluice_opened_with_a_subject_lands_named_by_it`.
- Opened by a person: `a_request_a_person_opened_lands_named_by_its_title`.
- A Conventional title:
  `a_request_titled_by_a_conventional_commit_lands_with_that_line`.

### A Conventional Commit subject is the landing's first line whole

Met, by `first_line` and `conventional` in `crates/sluice-core/src/text.rs`.

- A feature: `a_conventional_subject_is_its_landings_first_line`.
- A scope, a breaking change, and a landing beside the queue:
  `a_conventional_subject_is_the_first_line_whole`, which reads
  `landing_message` and `beside_message` alike. It holds no `docs:`
  subject; `conventional` lists no types, so `docs:` reads as `feat:` does.
- A subject that only looks like one:
  `a_subject_of_another_form_follows_chore_land`.
- The default written out, and a policy's own form:
  `a_policys_own_form_holds_for_a_conventional_subject`.

### No line of a subject counts as a landing's trailer

Met. `no_line_of_a_subject_counts_as_a_trailer`,
`a_conventional_subject_is_the_first_line_whole` and
`a_subject_of_another_form_follows_chore_land` hold both scenarios'
messages. `git interpret-trailers --parse`, run by hand on a message of
each shape, read one `Sluice-Submission`, `7`. The extended
`the_local_refs_against_real_git` reads both through `git log`; it is in
`check-tools`, which no gate runs, and was read here but not run.

## The docs

The site's three pages, the `using-sluice` skill with its
`references/submit.md`, and `docs/examples/README.md` say what the default
gives for each kind of subject. They were read against the spec here.
`vale` was not run again: it found 0 errors and 0 warnings on the three site
pages on 2026-12-22, and they have not changed since.
