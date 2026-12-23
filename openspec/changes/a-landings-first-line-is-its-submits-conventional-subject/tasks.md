# Tasks

Read the proposal, the design and the delta spec first. Each check below
is written as it runs from the place's root in its development shell,
through sluice as CLAUDE.md's "Running checks" has it. Each is one test,
or the lint of the files a task touches.

## 1. The first line

- [x] 1.1 `first_line` in `crates/sluice-core/src/text.rs` folds the recorded subject to one line as `shown` does, a subject that shows as nothing giving way to the branch's name, and fills the policy's form with it (design 3), its doc comments saying so; verify with `cargo test -p sluice-core --lib text::tests::no_line_of_a_subject_counts_as_a_trailer`, a new test that a recorded subject of `Batch review cards`, a blank line and `Sluice-Submission: 99`, under the default form and under `land {from} on {to}`, gives one first line, a blank line and sluice's trailers alone, with one line that starts `Sluice-Submission: `, holding 7, and that a subject of line breaks alone gives the branch's name
- [x] 1.2 `first_line` gives a Conventional subject whole where the policy's form is `LANDING_SUBJECT`, by a private `conventional` (designs 1 and 2); verify with `cargo test -p sluice-core --lib text::tests::a_conventional_subject_is_the_first_line_whole`, a new test over `landing_message` and `beside_message` with `feat: a place keeps its launch`, `fix(gate): count each run once`, `feat(cli)!: exec takes a branch`, `Fix: count each run once` and the spec's recorded subject with line breaks, each message holding `Sluice-Submission: 7` in its last paragraph
- [x] 1.3 Every other subject follows `chore(land): #<number>`; verify with `cargo test -p sluice-core --lib text::tests::a_subject_of_another_form_follows_chore_land`, a new test over `Review cards: first pass`, `feat:no space`, `feat:`, `feat(): no scope`, `Revert "feat: a place keeps its launch"` and `Sluice-Submission: 99`
- [x] 1.4 A policy that writes the default out reads as the default, and a policy's own form holds for a Conventional subject; the comments of `LANDING_SUBJECT` and `Policy::landing_subject` in `crates/sluice-core/src/policy.rs` say both; verify with `cargo test -p sluice-core --lib text::tests::a_policys_own_form_holds_for_a_conventional_subject`, a new test that reads each form through `Policy::parse`
- [x] 1.5 `crates/sluice-core/src/text.rs` stands as treefmt writes it; verify with `treefmt --ci crates/sluice-core/src/text.rs`, which changes no file

## 2. Landings end to end

- [x] 2.1 A submit with `--subject "feat: a place keeps its launch"` to a branch with no pull requests lands with that first line, and its trailers hold its `Sluice-Submission` and `Sluice-From`; verify with `cargo test -p sluice --test cli a_conventional_subject_is_its_landings_first_line`, a new test beside `a_subject_on_a_branch_with_no_pull_requests_names_its_landing`
- [x] 2.2 A pull request a person titled `feat: batch review cards` lands with that first line and its number in `Sluice-Submission`; verify with `cargo test -p sluice --test requests a_request_titled_by_a_conventional_commit_lands_with_that_line`, a new test beside `a_request_a_person_opened_lands_named_by_its_title`
- [x] 2.3 Real git reads one `Sluice-Submission`, the submission's own, from a landing whose subject is `Sluice-Submission: 99` and from one whose recorded subject holds that line after a blank line; verify with `cargo test -p sluice --features tools --test end_to_end the_local_refs_against_real_git`, extended with both messages as `landing_message` writes them. It needs real git, so it is in the `check-tools` tier, which no gate runs; the test of 1.1 holds the message's shape in the gate

## 3. What the docs say

- [x] 3.1 The `[landing]` row of `site/src/content/docs/reference/configuration.md` says that under the default a Conventional subject is the first line whole and any other follows `chore(land): #<number>`, that a policy's own form holds for every subject, and that `Sluice-Submission` holds the number in each case; verify with `vale site/src/content/docs/reference/configuration.md`, clear of every warning
- [x] 3.2 `site/src/content/docs/guides/pull-requests.md` says the same of a pull request's title, with an example of each, and `site/src/content/docs/reference/commands.md` says it once where it gives `--subject`; verify with `vale site/src/content/docs/guides/pull-requests.md site/src/content/docs/reference/commands.md`, clear of every warning
- [x] 3.3 The `using-sluice` skill's `SKILL.md`, where it gives `--subject`, and its `references/submit.md`, under "Landing commits", say to give a Conventional subject where the landing is to read as a feature or a fix, and what first line each kind of subject gives; verify with `grep -n "Conventional" plugins/sluice/skills/using-sluice/SKILL.md plugins/sluice/skills/using-sluice/references/submit.md`, which prints a line of each
- [x] 3.4 The `[landing]` section of `docs/examples/README.md` says that `{from}` is the submit's subject, or the branch with none, and what the default gives for a Conventional subject; verify with `grep -n "Conventional" docs/examples/README.md`, which prints the section's line
