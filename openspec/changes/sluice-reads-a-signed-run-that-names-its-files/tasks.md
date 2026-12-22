# Tasks

Read the proposal, the design and the delta specs first. Each check below
runs from the place's root in its development shell, as CLAUDE.md's
"Running checks" has it. Each is one test by name, or the lint of the
page a task touches.

## 1. A signed run that names its files

- [ ] 1.1 The example stands at `crates/sluice/tests/signing/run-with-files/`, `signed-run.json` and `statement.json` moved there with `git mv` from this change's `example/`, their bytes unchanged. `RunResult` holds `files` and `Run` holds `pushed` (design 1), every signer gives neither (design 7), and `Statement::of` gives each file its subject after its check's. The envelope of `signed-run.json` reads through `Statement::from_envelope` as `statement.json`, its file, its digest and `pushed` with it, and `Statement::of` its predicate serializes to the same JSON value; verify with `cargo test -p sluice --lib signing::statement::tests::a_run_that_names_its_files_reads_whole`, a new test of run-signing's "A pass that names one file"
- [ ] 1.2 A run with no files is written with no `files` and no `pushed`, and one with neither reads as before; verify with `cargo test -p sluice --lib signing::statement::tests::a_run_with_no_files_says_nothing_of_them`, a new test of "A run signed before the new form"
- [ ] 1.3 A result with two files gives their subjects in the byte order of their names, and a run reads with `pushed` true and with it false; verify with `cargo test -p sluice --lib signing::statement::tests::each_file_is_a_subject_after_its_check`, a new test of "A run that pushed, and one that did not"
- [ ] 1.4 `Statement::checked` refuses a statement with a subject that no result names, a file's subject with another digest, a file with no subject and a file's subject before its check's, each with design 5's words; verify with `cargo test -p sluice --lib signing::statement::tests::subjects_that_say_other_than_the_results_are_refused`, extended with the scenarios of "A signed run's subjects are its checks and their files"
- [ ] 1.5 `Statement::checked` refuses a name with another check's key, a name or a digest in another form, files on a failed or a replayed result, one file named by two results, files with no `pushed`, and `pushed` with no files, with subjects that agree in every case, each refusal naming the check and the file where it has them; verify with `cargo test -p sluice --lib signing::statement::tests::files_and_the_push_in_another_form_are_refused`, a new test of the refusals of "A signed run names each file of a check by the check's key", "Only a check that ran and passed names files" and "A signed run says whether it pushed its files"

## 2. Its results count as today

- [ ] 2.1 `verify` reads `signed-run.json`, listed under the key that proposal.md gives, as four lines, each equal to the line of the same run signed by a test's own key with no `files` and no `pushed`, and the same with `pushed` false; verify with `cargo test -p sluice --lib profiles::remote_refs::tests::a_run_that_names_its_files_counts_as_one_that_names_none`, a new test of "A run in the new form" and "Files that were not pushed"
- [ ] 2.2 `sluice job record`, given a pool's bundle whose `a:test` names a file under its key with `pushed` true, ends the run with the outcomes that the bundle holds and adds the bundle to the signer's runs byte for byte; verify with `cargo test -p sluice --test cli job_record_takes_a_run_that_names_its_files`, a new test of "A pool's run in the new form"
- [ ] 2.3 `reference/state.md` says, where it describes a signed result, that a result may name the files its test made, each by the test's key and its SHA-256, that each is a subject after its test's, that `pushed` says whether the run pushed them, and that sluice counts the result the same either way and signs neither yet; verify with `vale site/src/content/docs/reference/state.md`, clear of every warning

## 3. A policy that names the push

- [ ] 3.1 `Policy::parse` reads `[cache]` into `Policy::cache` and refuses a table with no `push`, a `push` that is no string or holds no `{folder}`, and any other key, naming `[cache]` and the key (design 8); verify with `cargo test -p sluice-core --lib policy::tests::reads_and_refuses_the_cache_table`, a new test of each scenario of cache-push's "The policy names the push to the cache in [cache]"
- [ ] 3.2 A policy with signers, pools, `[runs_on]` and two branches reads the same with and without `[cache]`, but for `Policy::cache`: its branches' rules, systems, signers, pools and warnings are equal; verify with `cargo test -p sluice-core --lib policy::tests::a_policy_that_names_a_push_gates_as_one_that_names_none`, a new test of "The same policy with and without the table"
- [ ] 3.3 `reference/configuration.md` gains a section on `[cache]` before the host's config: the one key with an example, what `{folder}` is, what is refused, that this version reads the table and runs no push, and that an older sluice refuses the whole policy for it; verify with `vale site/src/content/docs/reference/configuration.md`, clear of every warning
