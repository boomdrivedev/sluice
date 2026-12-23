# Tasks

Read the proposal, the design and the delta spec first. Each check below
is written as it runs from the place's root in its development shell; a
test runs through sluice, as CLAUDE.md's "Running checks" has it. Each is
one test, or the lint of the file a task touches.

## 1. One reading of a tree's setup

- [ ] 1.1 `policy::setup_in(text, pool)` reads `[pools.<pool>] setup` alone, as design 2 says: a chain in order, none for a table with no `setup`, a why for a setup that sluice does not know and for no table of that name, and no refusal for an unknown key elsewhere in the file; verify with `cargo test -p sluice-core --lib policy::tests::a_trees_setup_is_read_alone`, a new test that holds "Another part of the tree's policy cannot be read"
- [ ] 1.2 `Sluice::setup_at(rev, pool)` answers the setups of the tree at `rev`, or why with the revision, a tree with no policy file among them; a read that failed is an error; verify with `cargo test -p sluice-core --lib a_trees_setup_is_read_at_its_own_revision`, a new test

## 2. The pool's job

- [ ] 2.1 `sluice job setup --claim` answers the setup and the versions of the combination that the claim holds, the pool still found in the branch's policy, and exits 1 for a claim that holds no run; the cases of the test that name a claim hold a real one; verify with `cargo test -p sluice --test cli job_setup_names_the_pools_setup`, extended with "A claim that holds no run"
- [ ] 2.2 `sluice job setup` takes `--head`, which excludes `--claim`, and with neither reads the commit checked out in its folder; the tests' host answers `HEAD` with the revision a test sets; verify with `cargo test -p sluice --test cli job_setup_of_a_head_reads_the_heads_tree`, a new test of "A pull request's head" and "Neither a claim nor a head"
- [ ] 2.3 A version that the setup crate does not hold is refused from the tree under test, with that tree's revision in the words, and the branch's own `.prototools` decides nothing; verify with `cargo test -p sluice --test cli job_setup_refuses_a_version_the_setup_crate_does_not_hold`
- [ ] 2.4 `sluice job run` enters the setup of the claim's combination, or of the head, in place of `[tests] toolchain`, where the branch names another or none; a CodeBuild pool's run keeps `[tests]`; verify with `cargo test -p sluice --test cli job_run_on_a_pool_on_github_enters_its_setup_in_place_of_the_toolchain`, extended with "A submission that brings a new setup" and the head whose branch names none
- [ ] 2.5 A tree whose setup cannot be read has `sluice job setup` print nothing and exit 1, and `sluice job run` start nothing, hand over `why` and exit 3, with the step `setup` where `sluice job run` hands over a step; verify with `cargo test -p sluice --test cli a_pools_job_says_why_its_trees_setup_cannot_be_read`, a new test of both scenarios of that requirement
- [ ] 2.6 The help of `sluice job setup` in `crates/sluice/src/lib.rs` and the notes in `crates/sluice/src/job.rs` say which tree is read, name `--head`, show an example whose output is what the command prints, and cite the two claims at the versions the design names; verify with `cargo clippy -p sluice --lib -- -D warnings`
- [ ] 2.7 `reference/commands.md` says of `sluice job setup` and `sluice job run` that the setup is the tree's under test, what `--head` and neither do, and what a claim with no run and an unknown setup come to; verify with `vale site/src/content/docs/reference/commands.md`, clear of every warning

## 3. Before a job starts

- [ ] 3.1 `perform_dispatches` reads the combination's setup before it launches on a pool of the kind `github`; on a why it starts no job, ends the run with no outcome, keeps the fault under `pool/<pool>` with the step `setup`, warns the operator as it begins, and goes on with the round; verify with `cargo test -p sluice-conformance --test could_not_start a_tree_whose_setup_sluice_does_not_list_starts_no_job`, a new test of the first three scenarios of that requirement
- [ ] 3.2 A CodeBuild pool's job starts with no reading of the tree's setup; verify with `cargo test -p sluice-conformance --test could_not_start a_codebuild_pools_job_reads_no_setup_of_the_tree`, a new test
- [ ] 3.3 `sluice status main` names that fault, `pool/github`, `setup`, the unknown setup and the setups that sluice knows, and blames nobody; verify with `cargo test -p sluice --test cli status_names_a_setup_that_sluice_does_not_list`, a new test
- [ ] 3.4 A tree that names a new setup and also another `require` and another runner gets its job on the branch's runner, its run given the branch's checks; verify with `cargo test -p sluice --test cli a_tree_that_brings_a_setup_changes_no_part_of_its_gate`, a new test
- [ ] 3.5 The proof: `bolt/x` names its pool with no setup, takes in a `main` that names `setup = "proto"`, and its first job starts, is answered `proto` and starts its run with no toolchain step, with no run before it that could not start; verify with `cargo test -p sluice --test cli an_older_branch_takes_in_a_setup_and_its_first_run_starts`, a new test, seen to fail on the code before 2.1
- [ ] 3.6 `reference/configuration.md` says that `setup` is read from the tree under test and every other key from the branch, that one submission can bring a setup with the work that needs it, what an unknown setup comes to, and to rename a pool by adding its new table first and removing the old one after it lands; verify with `vale site/src/content/docs/reference/configuration.md`, clear of every warning
- [ ] 3.7 `guides/pools.md` says that the action installs the setup the tree under test names, and that a tree whose setup sluice does not list starts no job; verify with `vale site/src/content/docs/guides/pools.md`, clear of every warning

## Workflow follow-up

- After sluice's release, `boomdrivedev/sluice-action` installs that
  version, and may pass `--head` for a pull request's head. Each
  repository's policy and workflows then name that action.
