# run-signing Specification

## Purpose
Lets a branch's gate know who made a result when several hosts write to
one store: a result counts only when a signer the policy names has signed
it, and what it claims about how it ran counts only when that signer may
claim it (78, 79, 108, 27, 28, 29, 69).

## Requirements

### Requirement: A remote branch's gate trusts signers by name

On a branch with signers and a remote, `trust` SHALL list signer names
and `confined = true` SHALL ask for confined results. A name that is no
signer, or an executor kind, in that `trust` SHALL be refused with a
message naming it. Such a branch with no `trust` SHALL trust no signer
(27, 28).

#### Scenario: An executor kind on a remote branch

- **WHEN** `[branches.main]` has `trust = ["sandbox"]` and `main` has
  signers and a remote
- **THEN** the policy is refused, and the message names `sandbox` and
  says `trust` lists signers

#### Scenario: No trust named

- **WHEN** the table of a branch with signers and a remote has no
  `trust`
- **THEN** no result counts for its gate

### Requirement: A claim counts only when its signer may make it
A result's executor kind, whether it was confined, and its system SHALL
be claims in its signed record. A result SHALL be read as confined only
when its record claims it and its signer has `confined = true`, and as
on a system only when its signer's `systems` include it. sluice SHALL
never infer confinement (79, 29).
(`a-claim-counts-only-when-its-signer-may-make-it@e1caead038ec`)

#### Scenario: An unconfined signer claims confinement
- **WHEN** a result signed by `sessions`, whose table has `confined = false`, claims it was confined
- **THEN** a branch with `confined = true` reads it as not confined, and a bolt whose `trust` lists `sessions` reads it as it is, unconfined

#### Scenario: A signed pass on no system
- **WHEN** `bolt/x`'s policy names `macos-arm64` alone, a host the policy names no system for signs a pass of `a:test` as `sessions` on no system, and a macOS host's run of a combination replays `a:test`
- **THEN** the run reads the replay as unproven, its follow-up runs `a:test` with no replay on `macos-arm64`, and the submission lands with no check read as not signed
  (`a_signed_pass_on_no_system_proves_no_replay_on_a_named_one` in
  `crates/sluice-conformance/tests/conformance/peers.rs`)

#### Scenario: A run's end and its landing agree on a replay
- **WHEN** a macOS host's run of a combination of `bolt/x` replays `a:test`, and the only pass of its key is a worktree's, signed as `sessions`
- **THEN** the run's end and the landing both read the replay as proven where that pass names `macos-arm64`, and both read it as unproven where it names no system
  (`a_runs_end_and_its_landing_agree_on_a_replay_only_a_session_pass_proves`
  in `crates/sluice-core/src/step.rs`)

### Requirement: A host signs with the key its own config names

A host SHALL sign its results as the signer and with the key its config
names under `[signing]`, as `signer` and `key`. A host with no
`[signing]` table SHALL record no result on a branch with signers and a
remote, and say so. The key SHALL be refused when anyone but its owner
may read it.

#### Scenario: A host with no signing key

- **WHEN** a host with no `[signing]` table finishes a run for `main`,
  which has signers and a remote
- **THEN** no result is recorded, and the run's output says the host has
  no signing key and names `[signing]`

### Requirement: A branch with no signers or no remote counts its own host's results unsigned

On a branch with no signers or no remote, the results of the runs that
its leading host started SHALL count unsigned, and `trust` SHALL list
executor kinds (78).

#### Scenario: A local branch

- **WHEN** a branch has no `remote` and `trust = ["sandbox"]`
- **THEN** a sandboxed run's results count for its gate with no
  signature

### Requirement: A replay counts only through a signed pass

A result the task runner answered from its cache SHALL count only when a
signer the gate trusts has a pass recorded for the same key on the same
system, or, on a branch with no signers or no remote, when that host
recorded one. `cache` in `trust` SHALL be ignored with a warning naming
this rule (108).

#### Scenario: A replay with no signed pass

- **WHEN** the task runner replays `#check-fast` from its cache and no
  signer `main` trusts has a pass for that key on that system
- **THEN** the replay counts for nothing and the check runs (S42)

#### Scenario: A replay with one

- **WHEN** the `box` signer recorded a pass for the key on `linux-x64`,
  and `main` trusts `box` and needs `linux-x64`
- **THEN** a replay of that key on `linux-x64` counts

#### Scenario: An old policy

- **WHEN** a policy has `trust = ["open", "cache"]`
- **THEN** it is read as `trust = ["open"]`, and `sluice status` warns
  that `cache` no longer counts

### Requirement: A run's end asks what its landing asks

On a branch with signers and a remote, a run's end SHALL read each check
that reads passed as the landing does: by what the signed records hold
for it on the run's combination. A check with a counted result there
SHALL pass. One with results there only by signers the gate does not
count SHALL pass on to the landing, which blames the entry with why. A
worktree's run SHALL be read as before, and a tag whose run named no
task SHALL be asked for no result.

#### Scenario: Each answer

- **WHEN** a check passes at a run's end by a counted result, by a
  replay with no result on the combination, and by a pass that ran and
  was not read back
- **THEN** the first passes, the others run again, and the landing that
  follows finds nothing missing
  (`what_passes_at_a_runs_end_has_what_its_landing_asks_for` in
  `crates/sluice-conformance/tests/conformance/runs_end.rs`)

#### Scenario: A signer the gate does not count

- **WHEN** the run's replays are signed by a signer that the policy does
  not trust, or that `[runs_on]` does not admit, and their keys have
  counted passes
- **THEN** nothing runs again, and the landing blames the entry with why
  (`a_result_by_a_signer_the_gate_does_not_count_is_blamed_at_the_landing_with_why`
  in `crates/sluice-conformance/tests/conformance/runs_end.rs`)

#### Scenario: A run asked for

- **WHEN** an asked run replays `a:tools`, whose key passed at another
  revision, and its manifest is gone
- **THEN** it runs again with no replay, and the answer is its signed
  result at the revision asked for
  (`an_asked_replay_whose_manifest_is_gone_runs_again_with_no_replay` in
  `crates/sluice-conformance/tests/conformance/asked.rs`)

#### Scenario: A worktree's run

- **WHEN** a worktree's run replays a check whose key has a counted
  pass, and its manifest is gone
- **THEN** the check is not run again
  (`a_worktrees_replay_with_a_counted_pass_of_its_key_is_not_run_again`
  in `crates/sluice-conformance/tests/conformance/runs_end.rs`)

### Requirement: A pass that nothing stands for runs again
A check that passes at a run's end, and that no result on the combination
stands for, SHALL run again with nobody blamed. A replay SHALL be
unproven, its follow-up run with no replay. A check that ran, or that was
replayed in a run asked for no replay, SHALL be not run with why, and
count toward the runs in a row with no outcome.

#### Scenario: A manifest gone under a replay
- **WHEN** the gate's run replays `a:test`, a counted pass of its key is recorded, and `a:test`'s manifest, or that of a task it depends on, is gone
- **THEN** the run ends with `a:test` unproven, one follow-up runs it with no replay, and the change lands (`a_replay_whose_manifest_is_gone_runs_again_with_no_replay_and_lands` and `one_missing_manifest_of_a_shared_dependency_runs_each_replay_of_it_again` in `crates/sluice-conformance/tests/conformance/runs_end.rs`)

#### Scenario: Proof that never comes
- **WHEN** the follow-ups of such a replay keep no proof either, or its key is refused each time with no file named
- **THEN** the combination ends after four runs, one unproven and three counted, as not passed, naming the check and why (`a_replay_whose_manifest_stays_missing_ends_after_four_runs` and `a_replay_whose_key_stays_refused_ends_at_the_bound_with_why` in `crates/sluice-conformance/tests/conformance/runs_end.rs`)

#### Scenario: A pass never read back
- **WHEN** `a:test` runs and passes, a counted pass of its key is recorded on another commit, and the run's own result is never read back
- **THEN** it is not run at each run's end, and the third run in a row ends the combination as not passed (`a_pass_never_read_back_is_noticed_at_the_runs_end_and_ends_at_the_bound` in `crates/sluice-conformance/tests/conformance/runs_end.rs`)

### Requirement: A shared branch's run is taken only by a host whose signature its gate would count

On a branch with signers and a remote, a run SHALL be taken only by a
host signing as a signer its policy names, with a key the policy lists
for it at the revision the round read, or by a pool signing as a
`github` signer it names; the name alone SHALL take nothing. A run none
takes SHALL end at the time limit with no outcome, its candidate not
passed (87, 66). A result signed with an unlisted key SHALL be missing,
never a fail (28, S18).

#### Scenario: A host whose key the branch does not list takes no run

- **WHEN** host a signs as a signer `main`'s gate trusts, with a key
  `main`'s policy does not list, and a submission waits on `main`
- **THEN** host a's rounds leave the run open and unclaimed, and host b,
  whose key `main` lists, claims it and the submission lands

#### Scenario: A run no listed host takes is not passed at the time limit

- **WHEN** the only live host signs with a key `main`'s policy does not
  list, and `main`'s time limit passes with the run still open
- **THEN** the run ends with no outcome, the candidate reads as not
  passed, no submission is blamed, and no run of it was started

#### Scenario: A result signed with a key the branch does not list is missing (S18)

- **WHEN** host a runs `main`'s candidate, `main`'s policy stops listing
  host a's key before the result is read, and the run reports
- **THEN** its checks are missing, not failed: the submission is not
  failed, a follow-up run holds those checks, the log records the checks
  as uncounted for host a, and once host b's rounds run it the
  submission lands

### Requirement: A branch that lands or is removed keeps every result it recorded

No landing, removal of a branch or release of a place SHALL remove a
recorded result or a signed run record. A result belongs to its key and
its system, not to a branch, and results are only added to (69, 109;
C.6; record 0093 as amended 2026-11-13).

#### Scenario: A removed bolt's pass counts for main

- **WHEN** a bolt's combination passed `cli:test` under its key, the
  bolt landed onto `main` and was removed, and `main`'s next
  combination's tree gives `cli:test` the same key
- **THEN** `main`'s gate counts that pass as a replay, and the store
  still holds it (`a_removed_branchs_results_still_count` in
  `crates/sluice-conformance/tests/conformance/verdicts.rs`)

### Requirement: A forge signer signs keylessly

A `github` signer's run record SHALL be the envelope of the run's
statement, signed with the sign job's workload identity, with Sigstore's
verification material beside the signature. It is signed through the
sigstore instance GitHub uses for the repository: the
public-good instance for a public repository, GitHub's own for a
private one (78, 141).

#### Scenario: A sign job on main

- **WHEN** `sluice.yml`'s sign job on `main` signs a pass of `cli:build`
  on `linux-x64`, and `[signers.forge] github` names that workflow on
  `main`
- **THEN** every host reads the pass as signed by `forge`
  (`a_bundle_from_the_signers_workflow_counts` in
  `crates/sluice/tests/profiles/forge.rs`)

#### Scenario: A private repository's bundle

- **WHEN** the bundle comes from GitHub's own instance, with a timestamp
  and no transparency log entry
- **THEN** it verifies against GitHub's trusted root and counts as
  `forge` (`a_bundle_of_githubs_own_instance_counts` in
  `crates/sluice/tests/profiles/forge.rs`)

### Requirement: Every host verifies a keyless record from the records alone

Every host that reads a `github` signer's record SHALL verify it from the
envelope, its signature's material and the trusted roots sluice carries, calling no service, and
SHALL count it only when the certificate's workflow, ref, repository and
issuer match `[signers.<name>] github` at the branch's revision (78, 79).

#### Scenario: A pull request's workflow

- **WHEN** a bundle's certificate names `sluice.yml` on a pull request's
  ref
- **THEN** the record counts for nothing, and why, which the reading
  process's warning that leaves it out gives, names the identity it
  carried (`a_bundle_from_a_pull_requests_ref_counts_for_nothing` in
  `crates/sluice/tests/profiles/forge.rs`)

#### Scenario: A bundle no root sluice carries verifies

- **WHEN** a bundle's certificate chains to no trusted root sluice
  carries
- **THEN** the record counts for nothing, read as unverified with why,
  never as a pass (`a_bundle_no_carried_root_verifies_counts_for_nothing`
  in `crates/sluice/tests/profiles/forge.rs`)

### Requirement: A landing reads a tag through the tasks its own runs named
A check by name that the combination affects SHALL pass a landing's
reading through a result for the combination that a signer the gate
trusts signed and the gate counts. A tag SHALL pass it through such a
result for each task that the combination's own runs named under it. A
result of a task those runs never named, from another test of the same
combination, SHALL weigh nothing.

#### Scenario: A dependency that failed an earlier test of the same combination
- **WHEN** `bolt/x` requires `#gate`, `a:test` depends on `a:install`, which no tag carries, `#1`'s test of a combination fails `a:install` and its fail is signed, and `#2` submits the same head, whose test of the same combination passes `a:install` unnamed and `a:test`
- **THEN** the landing reads `#gate` passed through `a:test`'s signed pass, `#2` lands, and the log holds no `unsigned` line (`a_dependency_that_failed_an_earlier_test_of_the_combination_leaves_its_pass_signed` in `crates/sluice-conformance/tests/conformance/unsigned_pass.rs`)

### Requirement: sluice exec refuses an agent's checks on a host whose signer may not claim its system

On a branch with signers and a remote, `sluice exec <branch>` SHALL
refuse to run the branch's checks, running and recording nothing, where
the policy at the revision it read trusts the signer this host signs as
and that signer may not claim this host's system. A command after `--`
SHALL never be refused for it
(`a-host-where-agents-run-checks-signs-for-its-own-system@17a997c1608a`).

#### Scenario: A signer that may claim no system

- **WHEN** `main` has signers and a remote, its policy trusts `lead`,
  whose `systems = []`, this host signs as `lead`, and an agent runs
  `sluice exec main` in a worktree holding a change
- **THEN** nothing runs or is recorded, exec exits 2, and it says
  `refused: this host signs as lead, which main's policy lets claim no
  system (systems = []), so main's gate would count none of its passes;
  a host where agents run their checks signs as a signer that names its
  system ([signing] signer)`
  (`exec_refuses_the_checks_of_a_host_whose_signer_claims_no_system` in
  `crates/sluice/tests/in_process/exec.rs`)

#### Scenario: A signer that names another system

- **WHEN** `main`'s policy names `linux-x64` and `macos-arm64`, trusts
  `box`, whose `systems = ["linux-x64"]`, and this host, a macOS host on
  aarch64, signs as `box`, and an agent runs `sluice exec main`
- **THEN** nothing runs or is recorded, exec exits 2, and it says
  `refused: this host signs as box, which main's policy lets claim only
  linux-x64, not macos-arm64, the system this host is, so main's gate
  would count none of its passes; name macos-arm64 in [signers.box]
  systems, or sign as a signer that names it ([signing] signer)`
  (`exec_refuses_the_checks_of_a_host_whose_signer_names_another_system`
  in `crates/sluice/tests/in_process/exec.rs`)

#### Scenario: The refusal for scripts

- **WHEN** the agent of the first scenario runs `sluice exec main
  --json`
- **THEN** its one document is `{"error": {"kind": "refused", "message":
  …}}`, the message the same words without `refused: `
  (`exec_refuses_the_checks_of_a_host_whose_signer_claims_no_system`)

#### Scenario: A command runs

- **WHEN** the agent of the first scenario runs `sluice exec main --
  true`
- **THEN** the command runs, nothing is recorded, and exec exits 0
  (`exec_refuses_the_checks_of_a_host_whose_signer_claims_no_system`)

#### Scenario: A signer that names this host's system

- **WHEN** this host, a macOS host on aarch64, signs as `box`, and
  `main`'s policy gives `box` `systems = ["linux-x64", "macos-arm64"]`,
  or no `systems`
- **THEN** `sluice exec main` is not refused for it, and runs the checks
  (`a_session_is_refused_only_where_a_trusted_signer_may_not_claim_the_hosts_system`
  in `crates/sluice-core/src/session.rs`)

#### Scenario: A host the policy names no system for

- **WHEN** `main`'s policy names only `macos-arm64`, this host is a
  Linux host on x86_64, and it signs as `box`, whose `systems =
  ["macos-arm64"]`
- **THEN** `sluice exec main` is not refused for it, since `box` may
  claim a run that names no system, and its passes count for a check
  that needs none
  (`a_session_is_refused_only_where_a_trusted_signer_may_not_claim_the_hosts_system`)

#### Scenario: What exec never refuses for it

- **WHEN** this host signs as `lead`, whose `systems = []`, and `main`'s
  trust does not name `lead`, or this host has no `[signing]`, or the
  branch has no signers or no remote
- **THEN** `sluice exec main` is not refused for it
  (`a_session_is_refused_only_where_a_trusted_signer_may_not_claim_the_hosts_system`)

### Requirement: Every host reads a signed result on the system its record claims
sluice SHALL never infer a signed result's system: every host SHALL read
a signed result on the system its record claims, and on no system where
its record claims none. A run's own reading and its landing's reading
SHALL agree on it.
(`a-replay-counts-only-through-a-trusted-pass-for-its-key@36c75975cce1`)

#### Scenario: A pass that names no system, read on a named system
- **WHEN** a pass of `a:test` signed as `sessions` names no system, and a macOS host whose policy names `macos-arm64` reads it for a replay of `a:test`
- **THEN** it reads the pass on no system, never on `macos-arm64`, and the replay as unproven
  (`a_signed_pass_on_no_system_proves_no_replay_on_a_named_one` in
  `crates/sluice-conformance/tests/conformance/peers.rs`)

#### Scenario: The run and its landing read one system
- **WHEN** the only pass of a replayed key is a worktree's, signed as `sessions`, read once at the run's end and once at the landing
- **THEN** both read it on the system its record names, or on none, and so read the replay alike
  (`a_runs_end_and_its_landing_agree_on_a_replay_only_a_session_pass_proves`
  in `crates/sluice-core/src/step.rs`)

### Requirement: A landing passes a tag whose runs named no task where the gate reads nothing of the change
Where a combination's runs named no task of a tag, a landing SHALL pass
the tag only where the check's affected reading of the change, from the
branch's revision to the combination, reads no task of it. A verdict
SHALL cover that revision, and the candidate SHALL have been tested on
it; otherwise, or where the reading fails, the tag SHALL read unsigned
(`a-landing-reads-its-verdict-again-from-the-signed-runs@0abb63a3b98c`).

#### Scenario: Work the branch already holds
- **WHEN** a verdict covers `bolt/x`, `#1` changes `a/lib`, `#2`'s head is a merge of `#1`'s head and `bolt/x`, `#2` is formed on `#1`'s candidate, and `#2`'s run starts once `#1` has landed, its combination's tree the tree `#1` landed as
- **THEN** `#2`'s run runs nothing and signs nothing, the landing's reading of its combination reads no check, `#2` lands, and the log holds no `unsigned` line (`work_the_branch_already_holds_lands_with_nothing_run` in `crates/sluice-conformance/tests/conformance/unsigned_pass.rs`)

#### Scenario: A file no check reads beyond work the branch holds
- **WHEN** the same, and `#2`'s head also adds `notes.md`, which no required check reads
- **THEN** `#2` lands with nothing run, `notes.md` on `bolt/x`, and the log holds no `unsigned` line (`work_no_check_reads_beyond_what_the_branch_holds_lands_with_nothing_run` in `crates/sluice-conformance/tests/conformance/unsigned_pass.rs`)

#### Scenario: A pass naming no task of work the gate reads
- **WHEN** a verdict covers `bolt/x`, `#1` changes `a/lib`, and a host that can write the state writes its run ended passed for `#gate`, naming no task, with no signed result behind it
- **THEN** the landing reads what the combination changes, a check reads it, `#1` is blamed once with `#gate` unsigned, and nothing lands (`a_pass_naming_no_task_of_work_the_gate_reads_stays_unsigned` in `crates/sluice-conformance/tests/conformance/unsigned_pass.rs`)

#### Scenario: A reading that fails
- **WHEN** `#2` of the first scenario reaches its landing while the affected reading fails
- **THEN** `#2` is blamed once with `#gate` unsigned, and the same head submitted again once the reading answers lands beside the chain (`a_reading_that_fails_holds_the_pass_unsigned_until_the_entry_is_submitted_again` in `crates/sluice-conformance/tests/conformance/unsigned_pass.rs`)

#### Scenario: The reading is asked only of runs that named no task
- **WHEN** the landing reads a candidate whose runs named tasks, each with a signed pass, and one whose runs named none
- **THEN** it asks the reading of the second alone, once, however many tags and checks of it have no signed result (`a_landing_says_why_each_pass_is_not_signed` in `crates/sluice-core/src/step.rs`)

### Requirement: A replay says its key passed only where its check may not run

Where a replay's key ran on the run's system only under signers that the
branch counts and the check's `[runs_on]` does not admit, the replay
SHALL be unproven, and its why SHALL be `no result of its key is signed
by a signer its [runs_on] admits`.

#### Scenario: A pass from outside the pool

- **WHEN** `[runs_on]` keeps `a:test` to the pool `studio`, and a run on
  `studio` replays `a:test`, whose key only `sessions`, which the branch
  trusts, passed on that system
- **THEN** the log's `unproven` line names `a:test` with its key and
  `no result of its key is signed by a signer its [runs_on] admits`

#### Scenario: A signer the branch does not trust

- **WHEN** the same key was passed only under a signer the branch does
  not trust
- **THEN** its why stays `no result of its key is signed by a signer the
  branch counts`

### Requirement: A landing takes no result of a test never cached from another commit

A landing SHALL read a test that its runner never caches from signed
results on the combination's own commit alone. The run's end SHALL keep
the names of those tests, so a landing reads them after the run's files
are gone.
(`a-never-cached-tasks-result-counts-for-the-revision-it-ran-on@5ef2c0fd8f59`).

#### Scenario: Only another commit's pass is left

- **WHEN** a run's end reads `a:live` passed under `flaky = "pass"`, and
  at the landing the signed results that the gate counts are a fail on
  the combination and a pass on another commit
- **THEN** the landing reads `a:live` failed, saying `its signed result
  on this combination failed`, and the same results of a test that is
  cached bear its pass out
  (`a_landing_takes_no_never_cached_pass_of_another_commit` in
  `crates/sluice-core/src/step.rs`)

#### Scenario: The end keeps the names

- **WHEN** a run whose report names `a:live` as never cached ends, and
  the branch's records are read again
- **THEN** the run's `ended` has `never_cached` `["a:live"]`
  (`an_end_keeps_its_tests_never_cached_and_an_older_one_has_none` in
  `crates/sluice-core/src/records.rs`)

#### Scenario: A pool's run

- **WHEN** a pool's run job hands over a report that names `a:e2e` as
  never cached, and the run is written ended
- **THEN** the run's `ended` has `never_cached` `["a:e2e"]`
  (`a_pools_report_tells_how_its_asked_run_ended` in
  `crates/sluice-conformance/tests/conformance/asked.rs`)

### Requirement: A replay that only another commit's pass would prove says so

A replay of a test that its runner never caches SHALL be unproven where no
run of its key on the replay's own commit is recorded. Where a run of its
key on another commit is, its why SHALL be `its runner never caches it,
and no run of it on this commit is recorded`, read after `no run of its
key is recorded` and before every other why.

#### Scenario: A pass on another commit

- **WHEN** a run replays `a:live`, which is never cached, and the only
  pass of its key is on another commit
- **THEN** the replay is unproven with that why, and a pass on the run's
  own commit proves it
  (`a_replay_of_a_never_cached_check_is_proven_on_its_commit_alone` in
  `crates/sluice-core/src/verdict.rs`)

### Requirement: A signed run names each file of a check by the check's key
A check of a signed run SHALL name each file that it made as a subject
after its own, by the file's name with the SHA-256 of its bytes. The name SHALL be the result's key,
alone or followed by `.` and an ending, in ASCII letters, digits, `.`,
`_` and `-`. A run that names a file in another form SHALL count for
nothing (`a-pass-names-the-digest-of-each-file-its-check-made@57ec1c98b5a8`).

#### Scenario: A pass that names one file
- **WHEN** a signed run's `cli:build` passed under the key `8819…3a0d` on `linux-x64` and names `8819…3a0d.tar.gz` with the digest `e815…407e`, and its subjects are `cli:build@linux-x64` with the key and then `8819…3a0d.tar.gz` with that digest
- **THEN** sluice reads the run, with that file and digest on `cli:build`

#### Scenario: A file named for another check's key
- **WHEN** the subject after `cli:build`'s is a file whose name starts with the key of `cli:dist`
- **THEN** the run counts for nothing, and the warning names `cli:build` and the file

#### Scenario: A name or a digest in another form
- **WHEN** a result names `<its key>/web.js`, `<its key>.` or `<its key>.tar gz`, or gives a digest that is not 64 lowercase hex digits
- **THEN** the run counts for nothing, and the warning names the check and the file

### Requirement: A signed run's subjects are its checks and their files
A signed run's subjects SHALL be, for each check in order, the check's
own, named `<check>@<system>` with its key, and then one per file it made,
in the byte order of the names, with the file's digest. A run with any
other subjects SHALL count for nothing. A run with no result SHALL have its
claim as its one subject, by the SHA-256 of the claim's text.

#### Scenario: A name that is neither a check nor a file of one
- **WHEN** a signed run has one more subject, `notes.txt`
- **THEN** the run counts for nothing, each of its checks reads as missing, and the reading process's warning names `notes.txt`

#### Scenario: A file out of its place
- **WHEN** a signed run's first subject is a file, or a file of `cli:build` stands after the subject of `cli:test`
- **THEN** the run counts for nothing (`a_files_subject_out_of_its_place_is_refused` in `crates/sluice/src/signing/statement.rs`)

### Requirement: Only a check that ran and passed names files
A result that failed, or that the task runner replayed, SHALL name no
file, and a signed run SHALL name one file once. A run that breaks either
SHALL count for nothing
(`a-run-ends-with-the-push-of-its-cache-entries@f90f88c1f612`, point 3).

#### Scenario: A failed check that names a file
- **WHEN** a signed run's `cli:test` failed and names a file under its key
- **THEN** the run counts for nothing, and the warning names `cli:test`

#### Scenario: A replayed check that names a file
- **WHEN** a signed run's `site:archive` was replayed and names a file under its key
- **THEN** the run counts for nothing, and the warning names `site:archive`

#### Scenario: One file named by two results
- **WHEN** two checks of a signed run hold one key and both have the subject `<key>.tar.gz`
- **THEN** the run counts for nothing, and the warning names the file

### Requirement: A landing passes a check that its combination cannot change with no signed result
A landing SHALL pass a check by name that no trusted signer signed a
result of for the combination only where the landing host's own affected
reading says that the combination cannot change it. The landing SHALL
make that reading itself, whatever the records say of the check, on a
revision that a verdict covers. A signed fail, and a replay that no
counted pass proves, SHALL still read unsigned.

#### Scenario: A check whose run started no job
- **WHEN** `#2` changes only `a/lib`, the lead ended the run that holds `b:test` with no job, and `a:test` passed signed
- **THEN** the landing asks what `#2`'s combination changes, `b:test` passes with no signed result, `#2` lands, and the log holds no `unsigned` line (`an_unaffected_check_lands_with_no_job` in `crates/sluice-conformance/tests/conformance/run_life/pool_reading.rs`)

#### Scenario: A pass that the records alone hold
- **WHEN** a host that can write the state writes the run of `b:test` ended passed with nothing run, and `#2` changes `b/lib`
- **THEN** the landing's reading names `b:test`, `#2` is blamed once with `b:test` unsigned, and nothing lands (`a_pass_written_for_a_check_the_combination_affects_lands_nothing` in `crates/sluice-conformance/tests/conformance/run_life/pool_reading.rs`)

#### Scenario: The landing's reading fails
- **WHEN** the lead ended the run that holds `b:test` with no job, and the affected reading fails at the landing
- **THEN** nothing lands, and `#2` is blamed once with `b:test` unsigned (`a_landing_whose_reading_fails_passes_no_unsigned_check` in `crates/sluice-conformance/tests/conformance/run_life/pool_reading.rs`)

#### Scenario: A tag beside an unaffected check
- **WHEN** a run holds `#lint` and `b:test`, both written passed with nothing signed, and the combination affects a task of `#lint` and not `b:test`
- **THEN** `b:test` passes and `#lint` reads unsigned: a check with no signed result bears out no tag (`a_landing_says_why_each_pass_is_not_signed` in `crates/sluice-core/src/step.rs`)

### Requirement: The signers a branch counts are read from its revision on the remote

On a branch with signers and a remote, the signers whose runs count, and
the keys their runs are verified by, SHALL be read from the policy at
the branch's revision on that remote, as last fetched, and never from
the host's own copy of the branch. A branch's runs SHALL be verified
with the signers and keys that its own policy names, and never with
those that another branch names.

#### Scenario: A host whose own copy is refused

- **WHEN** `main`'s policy on origin names `[signers.box]` with box's
  key, and this host's own `main` holds that policy with a
  `[[checkout.cache]]` table added
- **THEN** a round on this host counts the runs box signed, and lands
  the submission they pass

#### Scenario: Another branch's key for the same signer

- **WHEN** `main`'s policy on origin lists key A for `[signers.box]`,
  and `release`'s lists key B
- **THEN** a pass signed with key A counts for `main` and is missing for
  `release`, and a pass signed with key B counts for `release` and is
  missing for `main`

### Requirement: The policy names each signer and what it may claim

The policy SHALL accept `[signers.<name>]` tables, each with exactly one
identity, `ssh` (an allowed-signers line, or the path of a file of them
in the repository), `github` (a workflow path and ref) or `kms` (the ARN of
a key of AWS's key service, with its `public` half), and the claims it may
make: `confined`, default false, and `systems`, default every system. A signer with no identity or two SHALL be refused.

#### Scenario: Two identities

- **WHEN** `[signers.box]` has both `ssh` and `github`
- **THEN** the policy is refused and the message names `signers.box`

#### Scenario: A file of session keys

- **WHEN** `[signers.sessions]` has `ssh = ".config/sluice.sessions"`
- **THEN** a result signed by any key listed in that file, read from the
  branch's revision, is signed by `sessions`

#### Scenario: A signer that may claim no system

- **WHEN** `[signers.lead]` has `systems = []` and `main` trusts it
- **THEN** a host signing as `lead` claims no run of `main`, whatever
  the run's system, one naming none included, and a result it signed
  counts for nothing (`a_signer_that_may_claim_no_system_claims_nothing`
  in `crates/sluice-core/src/policy.rs`)

#### Scenario: A kind of signer that sluice does not have

- **WHEN** `[signers.build]` names an identity that is none of `ssh`,
  `github` and `kms`
- **THEN** the policy is refused, naming the key
  (`a_signer_of_an_unknown_kind_is_refused` in
  `crates/sluice-core/src/policy.rs`)

#### Scenario: A key of AWS's key service

- **WHEN** `[signers.aws]` has `kms =
  "arn:aws:kms:us-west-2:111122223333:key/1234abcd-12ab-34cd-56ef-1234567890ab"`
  and `public`, the base64 of that key's public half
- **THEN** the policy reads, and a result that the key signed is signed by
  `aws`

#### Scenario: A name that can move

- **WHEN** `kms` names an alias or a key's bare id
- **THEN** the policy is refused, naming `[signers.aws] kms`, and asks for
  the key's ARN (`a-signers-name-names-one-key-and-never-moves@5a406da09a24`)

#### Scenario: A key without its public half

- **WHEN** `[signers.aws]` has `kms` and no `public`, a `public` that is no
  P-256 key, or `public` beside `ssh`
- **THEN** the policy is refused, naming `[signers.aws] public`

### Requirement: A result counts only where a trusted signer signed it

A result SHALL count for a gate only when its record is signed by a
signer the gate trusts and the signature verifies from the records and
the policy alone. A record with no signature, or one by a signer the
gate does not trust, SHALL never satisfy the gate, whatever its outcome
(78, 28). The signature SHALL verify with a key the policy of the gate's
own branch lists for that signer; a key another branch's policy lists
for a signer of the same name SHALL count for nothing on it.

#### Scenario: Signed by a key the policy does not name

- **WHEN** a result claiming a confined pass is signed by a key `main`'s
  policy does not list
- **THEN** `main` reads the check as missing until a result its signers
  signed settles it (S18)

#### Scenario: A record's executor field alone

- **WHEN** an unsigned record of another host says its executor was a
  confined container
- **THEN** it counts for no gate

#### Scenario: A key only another branch lists

- **WHEN** `release` trusts `box`, `release`'s policy lists key B for
  `box`, `main`'s lists key A, and a pass for `release`'s candidate is
  signed as `box` with key A
- **THEN** `release` reads the check as missing until a pass signed with
  key B settles it, while the same pass counts for `main`

#### Scenario: A branch with no signers or no remote

- **WHEN** `scratch` has no signers, its policy at its revision names no
  signers, and `main` on origin names `[signers.box]`
- **THEN** none of box's signed runs counts for `scratch`'s gate

### Requirement: Each run record is a signed statement

Every result recorded on a branch with signers and a remote SHALL be an
in-toto statement in a DSSE envelope. An `ssh` signer SHALL sign with its SSH
key and a `github` signer keylessly. The envelope SHALL have one form for
both: the payload once, and each signature with its `signer` and, where a
workflow made it, its `material`. A record whose signature sluice cannot
verify SHALL count for nothing.

#### Scenario: A box's result

- **WHEN** the `box` host records a pass of `cli:build` on `linux-x64`
- **THEN** the record of the run's end holds a DSSE envelope over an
  in-toto statement with a subject for that key on `linux-x64`, signed
  by the box's SSH key

#### Scenario: A forge job's result

- **WHEN** the pool's sign job signs a pass of `cli:build` on
  `macos-arm64`, and the host that leads the branch records it
- **THEN** the record is the same envelope of the same kind of statement,
  signed with the sign job's keyless identity, the signature's material
  beside it (`a_workflows_bundle_becomes_the_one_envelope` in
  `crates/sluice/src/profiles/github/keyless.rs`)

### Requirement: A signature has its signer's own form

A workflow's `material` SHALL be Sigstore's bundle without its envelope: its
`mediaType`, `application/vnd.dev.sigstore.bundle.v0.3+json`, and its
`verificationMaterial`, and nothing else. An SSH signature's `sig` SHALL be the
base64 of the `.sig` file as `ssh-keygen` writes it. A record with either in
another form SHALL count for nothing.

#### Scenario: A material that does not name its form

- **WHEN** a workflow's signature has the bare verification material as its
  `material`, with no `mediaType`
- **THEN** it counts for nothing, though the signature is true
  (`a_material_in_another_form_is_refused` in
  `crates/sluice/src/profiles/github/keyless.rs`)

#### Scenario: The bare bytes of an SSH signature

- **WHEN** an envelope's `sig` is the base64 of an SSH signature's bytes, and
  not of the `.sig` file
- **THEN** it verifies nothing (`a_signature_is_the_file_that_ssh_keygen_writes`
  in `crates/sluice/src/signing/ssh.rs`)

### Requirement: A signed run is in-toto's Test Result

A signed run's statement SHALL be of in-toto's own kind
`https://in-toto.io/attestation/test-result/v0.1`
(`every-record-a-signer-signs-is-a-kind-from-in-totos-catalogue@f002c5157e5b`).
`passedTests` and `failedTests` SHALL name the checks that ran. A replayed
check SHALL be in neither, and its subject SHALL have the annotation
`replayed`. `result` SHALL be `PASSED` where a check is named and none
failed, else `FAILED`.

#### Scenario: A run with a replay

- **WHEN** a run's `cli:build` passed, its `cli:test` failed and its
  `site:archive` was replayed
- **THEN** its statement lists the first as passed and the second as failed,
  and the third's subject alone says that it was replayed
  (`a_run_is_in_totos_test_result` in
  `crates/sluice/src/signing/statement.rs`)

#### Scenario: A run that found nothing

- **WHEN** a pool's run could not start
- **THEN** its statement's `result` is `FAILED`, since no check passed
  (`a_result_is_passed_only_where_something_passed` in
  `crates/sluice/src/signing/statement.rs`)

### Requirement: A signed run's configuration is its combination and its executor

A signed run's `configuration` SHALL have one entry `combination`, the
revision as `gitCommit` with its branch, and one entry `executor`, its kind
as `content`. The executor's annotations SHALL hold the signer's claims, the
limits, the claim it ran under and the time. They SHALL name in `platform`
the system that the run was on by Nix's name for it, beside the policy's own
name in `system`.

#### Scenario: A run on a Mac

- **WHEN** a host with Apple silicon signs a run on `macos-arm64`
- **THEN** the executor has `platform` `aarch64-darwin` and `system`
  `macos-arm64`

### Requirement: A signed run names its repository's address

The annotations of a signed run's `executor` SHALL name in `repository` the
address of the repository that the run is of, as its signer read it itself: a
host from the branch's remote as `remote.<name>.url` writes it, an SSH host as
ssh says it, and a sign job from what GitHub says of its job. It SHALL be the text of Timber's rule
(`each-claim-that-timber-signs-names-its-repository-and-its-component@073e6f40211d`),
and null, never left out, where the remote gives no address.

#### Scenario: A remote written in SSH's form

- **WHEN** a host whose remote is `git@github.com:acme/shop.git` signs a run
- **THEN** the executor has `repository` `https://github.com/acme/shop`

### Requirement: A signed run counts only in the repository that it names

A signed run SHALL count only where its `repository` is the address of the
reader's own repository, compared without case, whoever signed it. One that
names another repository or an earlier address of the reader's own, one that
names none where the reader's has an address, and one without the field SHALL
count for nothing, with why in the reading process's warning. A check whose
pass is refused so SHALL run again, and blame nobody.

#### Scenario: A true signature of another repository's run

- **WHEN** `acme/shop` and `acme/site` list one key for `box`, and `acme/shop`
  reads a pass that `box` signed for `acme/site`
- **THEN** the pass counts for nothing, and the warning names
  `https://github.com/acme/site`
  (`a_run_of_another_repository_is_refused_though_its_signature_holds` in
  `crates/sluice/src/signing/runs.rs`)

#### Scenario: A pass with no repository

- **WHEN** the only signed pass of `cli:build` has no `repository`
- **THEN** the pass counts for nothing, and `cli:build` runs once more

#### Scenario: A repository with no address

- **WHEN** a repository's remote is a path, and its host signs a run
- **THEN** the run's `repository` is null, and it counts for that host and in
  no repository that has an address
  (`a_hosts_result_counts_only_in_the_repository_that_it_names` in
  `crates/sluice/src/profiles/branch_git/tests.rs`)

#### Scenario: A repository with a new address

- **WHEN** `acme/store` becomes `acme/shop`, and a pass names
  `https://github.com/acme/store`
- **THEN** the pass counts for nothing, and its check runs once more
  (`an_older_result_counts_for_nothing_beside_a_new_one` in
  `crates/sluice/src/profiles/branch_git/tests.rs`)

### Requirement: A run with no address counts by the reader's own key alone

Where neither a signed run nor the reader's repository has an address, the run
SHALL count only where the key that the reading host itself signs with made its
signature. A workflow's run SHALL count for nothing there.

#### Scenario: Two repositories with no address

- **WHEN** two repositories on paths list the keys of two hosts, and one reads a
  pass that the other's host signed
- **THEN** the pass counts for nothing
  (`two_repositories_with_no_address_take_none_of_each_others_runs` in
  `crates/sluice/src/profiles/branch_git/tests.rs`)

### Requirement: The repository that git reaches is the one that a result names

A host SHALL compare the address of the branch's remote with each address that
its own fetches and pushes go to, by git's settings wherever git reads them
from. As sluice's identity on a forge, that is the HTTPS address. Where the host, its port or the path differs, or only one gives an
address, it SHALL sign no result of the branch and count none, and SHALL refuse
the branch alone with both addresses, the setting and no secret.

#### Scenario: Settings that send a repository to another

- **WHEN** a host's settings hold `insteadOf` or `pushInsteadOf` from
  `https://github.com/acme/shop` to `git@github.com:acme/site`
- **THEN** it signs and counts no result of `acme/shop`, and says both addresses
  and the setting
  (`a_host_whose_git_reaches_another_repository_signs_and_counts_nothing` in
  `crates/sluice/src/profiles/branch_git/tests.rs`)

#### Scenario: A setting for the address that the app fetches from

- **WHEN** the remote is `git@github.com:acme/shop.git`, the host fetches as
  GitHub's app, and its settings send `https://github.com/acme/shop.git` to
  `acme/site`
- **THEN** it signs and counts no result of `acme/shop`
  (`a_fetch_by_the_app_is_judged_by_the_address_that_it_goes_to` in
  `crates/sluice/src/profiles/pushed_refs.rs`)

### Requirement: A fetch or a push goes to the address that was judged

sluice SHALL work out where a fetch or a push goes once, judge that address, and
give git that one, so no git setting changed after it moves the call. Once
sluice has read signed results on a remote's branch, it SHALL make no push of
that remote to another repository. What a fetch brought from another repository
SHALL count for no signed result until a whole fetch goes to the remote's own.

#### Scenario: A setting written after the address is worked out

- **WHEN** a rule for the very address that a call goes to is written before git
  starts
- **THEN** the call goes to the address that was judged
  (`a_call_goes_where_its_way_was_worked_out_whatever_is_set_after` in
  `crates/sluice/tests/end_to_end/git.rs`)

#### Scenario: Settings set right after a fetch

- **WHEN** a fetch went to another repository, and the settings are right again
- **THEN** the branch is refused until the next fetch of the remote
  (`a_copy_fetched_from_another_repository_counts_nothing_until_the_next_fetch`
  in `crates/sluice/src/profiles/branch_git/tests.rs`)

### Requirement: A whole fetch comes first after each start

After each start of a sluice process, a whole fetch of a remote SHALL end before
the process signs a result of a branch there or counts one for an act, one fetch
for all the branches on it. An act's ask SHALL take no answer from before the
start. A read SHALL count results from the copy as it is and ask the remote
nothing.

#### Scenario: A host that starts again after a fetch from elsewhere

- **WHEN** a fetch went to another repository, the settings are right again, and
  sluice host starts again
- **THEN** it makes one whole fetch of the remote before it signs or counts a
  result, and does neither while the remote is out of reach
  (`a_host_that_starts_again_fetches_whole_before_it_signs_or_counts` in
  `crates/sluice/src/profiles/branch_git/tests.rs`)

#### Scenario: A read after a start

- **WHEN** sluice host starts again, and a person reads the results of a branch
- **THEN** the remote is asked nothing
  (`a_read_of_a_host_that_starts_again_asks_its_remote_nothing` in
  `crates/sluice/src/profiles/branch_git/tests.rs`)

### Requirement: Another way to one repository is no difference

Another way to one host and path, such as SSH in place of HTTPS or HTTPS in place
of SSH, SHALL be no difference.

#### Scenario: Settings that change the way alone

- **WHEN** a host's settings hold `insteadOf` from `https://github.com/` to
  `git@github.com:`, or from `git@github.com:` and `ssh://git@github.com/` to
  `https://github.com/`
- **THEN** its results name `https://github.com/acme/shop` and count as before
  (`a_rewrite_to_another_way_is_no_difference` in
  `crates/sluice/src/profiles/repository_address.rs`)

### Requirement: An SSH address is at the host that ssh says

The host of an SSH address that git goes to SHALL be the `hostname` that
`ssh -G` prints for it by the ssh that git runs, with its `port` where that is
not 22. Where git goes elsewhere than the remote's own SSH address, as sluice's
app does over HTTPS, ssh SHALL be asked of that address only where its text
names another repository than git goes to. `ssh.github.com`, `altssh.gitlab.com` and
`altssh.bitbucket.org`, each only with port 443, SHALL be `github.com`,
`gitlab.com` and `bitbucket.org`.

#### Scenario: An alias from the SSH settings

- **WHEN** a remote is `git@gh-work:acme/shop`, or a rule sends
  `https://github.com/` to `git@gh-work:`, and ssh says that `gh-work` is
  `github.com`
- **THEN** its results name `https://github.com/acme/shop` and count
  (`an_alias_is_the_host_that_ssh_says` in
  `crates/sluice/src/profiles/repository_address.rs`)

#### Scenario: An alias of another host

- **WHEN** a rule sends `https://github.com/` to `git@gh-work:`, and ssh says
  that `gh-work` is another host, or `github.com` at port 2222
- **THEN** it is another repository, and the host signs and counts nothing
  (`an_alias_of_another_host_or_port_is_another_repository` in
  `crates/sluice/src/profiles/repository_address.rs`)

### Requirement: An SSH address at an IP address or at localhost is refused

Where ssh says an IP address, in any form, `localhost` or a name under
`.localhost` for the host of an SSH address, the branch SHALL be refused, with
that host and with the words to give the forge its name: as `HostName` where the
address writes another host, and in the address itself where it writes that one.
A remote over HTTPS that git reaches over HTTPS SHALL be at the host that it
says.

#### Scenario: A tunnel in the SSH settings

- **WHEN** a remote is `git@gh-work:acme/shop`, and ssh says that `gh-work` is
  `127.0.0.1`
- **THEN** the host signs and counts nothing, and says to give the forge its name
  (`an_alias_of_an_ip_address_or_of_localhost_is_refused` in
  `crates/sluice/src/profiles/repository_address.rs`)

#### Scenario: A remote written as an IP address

- **WHEN** a remote is `git@10.0.0.5:acme/shop`, `ssh://git@[::1]/acme/shop` or
  `git@localhost:acme/shop`, and the SSH settings give it no other host
- **THEN** the host signs and counts nothing, and says to write the forge's name,
  also where git goes there over HTTPS
  (`an_ssh_address_at_an_ip_address_or_at_localhost_is_refused` in
  `crates/sluice/src/profiles/repository_address.rs`)

#### Scenario: An IP address that ssh gives a name

- **WHEN** a remote is `git@10.0.0.5:acme/shop`, and ssh says that `10.0.0.5` is
  `github.com`
- **THEN** its results name `https://github.com/acme/shop` and count
  (`an_ip_address_that_ssh_names_and_one_over_https_are_read` in
  `crates/sluice/src/profiles/repository_address.rs`)

### Requirement: A host that ssh cannot say is refused

Where an address needs ssh and ssh is not there, gives no host or takes more than
10 seconds, the branch SHALL be refused with the host as it is written. The host's text SHALL never be
an option of ssh.

#### Scenario: A computer with no ssh

- **WHEN** a remote is `git@github.com:acme/shop.git`, there is no ssh, and the
  host fetches and pushes as GitHub's app
- **THEN** its results name `https://github.com/acme/shop` and count
  (`a_computer_with_no_ssh_reads_the_repository_by_the_apps_way` in
  `crates/sluice/src/profiles/pushed_refs.rs`)

#### Scenario: A host that ssh cannot say

- **WHEN** ssh is not there
- **THEN** the refusal names the alias and a `core.sshCommand` of the repository's
  own with `IdentitiesOnly=yes`
  (`a_host_that_ssh_cannot_say_is_refused_with_its_name` in
  `crates/sluice/src/profiles/repository_address.rs`)

### Requirement: sluice reads one form of a signed run

sluice SHALL read a signed run in the form that it writes and in no other
(`until-an-outside-account-holds-data-each-tool-reads-only-the-newest-format@f1f4d796bb82`).
A run in another form, and one whose subjects, lists, `result` and
annotations contradict one another, SHALL count for nothing, with why in the
reading process's warning. A field, an annotation, a digest or an entry of
`configuration` that sluice does not know SHALL be passed over.

#### Scenario: A pass that the store holds in another form

- **WHEN** a run replays `cli:build`, and the only pass of its key is signed
  in a statement of another kind
- **THEN** that pass counts for nothing, and `cli:build` runs once more

#### Scenario: A statement that contradicts itself

- **WHEN** a signed run lists `cli:test` as passed and as failed, or marks a
  check as replayed and lists it
- **THEN** the run counts for nothing
  (`a_statement_that_contradicts_itself_is_refused` in
  `crates/sluice/src/signing/statement.rs`)

#### Scenario: A field that sluice does not know

- **WHEN** a signed run has a `url`, and an annotation on a check that sluice
  does not know
- **THEN** each of its results counts as it does without them
  (`what_sluice_does_not_know_is_passed_over` in
  `crates/sluice/src/signing/statement.rs`)

### Requirement: A run past one statement is signed in several

A host's statement SHALL hold at most 400,000 bytes, checked before
anything is signed. A run whose results need more SHALL be signed in
several statements that count as one run. One result that is past them by
itself SHALL end its run with no result, in words that name the check and
the size. A statement SHALL name the first 50 flaky tests of a result,
with their count, and each failed one.

#### Scenario: Two statements of one run

- **WHEN** a run's results take 900,000 bytes, and the branch's gate reads
  them
- **THEN** its record holds at least two signed statements, and each of
  its checks counts once

#### Scenario: One of them is lost or forged

- **WHEN** one of a run's two statements is not there, or does not verify
- **THEN** the checks of the other count, and those of this one stay
  unsigned

### Requirement: A landing reads its result again from signed results

Before a landing is pushed, the lead SHALL read the combination's result
again from the signed run records, and SHALL land it only when that
reading passes; a recorded verdict alone SHALL never land a submission.
A combination that does not pass the reading SHALL read failed, blaming
its newest submission once, and SHALL never be run again for it.

#### Scenario: A recorded verdict alone

- **WHEN** `main`'s records hold a passing verdict for a combination
  with no signed results behind it
- **THEN** the lead reads the combination's checks as missing, does not
  land it, and blames its newest submission once, running nothing again
  (`a_verdict_the_state_alone_holds_lands_nothing` in
  `crates/sluice-conformance/tests/conformance/peers.rs`)

### Requirement: A replay that no counted pass proves is logged with its key and why

Where a run replays checks that no counted pass proves, the branch's log
SHALL record, beside the combination and its tasks, each replay's task,
key and why no counted pass proves it, as `keys` on the `unproven` line.
A replay with no result on the combination SHALL be named there alike,
with why the run kept no proof of it. (108, 19, 78, 79, 83; rule
core.41).

#### Scenario: Each why

- **WHEN** a run's replays are read against results that hold no run of
  the first key, a run of the second on another system alone, a run of
  the third by an executor or signer the branch does not count, a run of
  the fourth by a trusted executor held to other limits, and a counted
  fail of the fifth
- **THEN** each replay is unproven, its why in turn `no run of its key
  is recorded`, `its key ran only on another system`, `no result of its
  key is signed by a signer the branch counts` on a branch with signers
  and a remote or `no result of its key is by a run the branch trusts`
  on a branch with no signers or no remote, `no result of its key was
  held to this run's limits`, and `no result the branch counts for its
  key is a pass` (`an_unproven_replay_says_why_by_its_key` in
  `crates/sluice-core/src/verdict.rs`)

#### Scenario: The unproven line

- **WHEN** a run on a branch held to a container engine replays three
  checks whose only passes were recorded by runs held to none
- **THEN** the log's `unproven` line names the three tasks and, under
  `keys`, each task with its key and `no result of its key was held to
  this run's limits`
  (`a_replay_no_trusted_pass_proves_runs_again_with_no_replay` in
  `crates/sluice-conformance/tests/conformance/verdicts.rs`)

### Requirement: A run counts the same whether or not it names its files

On a branch that does not push its runs' files, sluice SHALL count each
result of a signed run that names files as it counts the same result in
the same run with no file, whether the run pushed them or not. On every
branch it SHALL count so each result of a check that makes no file.

#### Scenario: A run that names files

- **WHEN** a signer `main` trusts signed a run whose `cli:build` passed
  and names its file, whose `cli:lint` passed, whose
  `cli:test` failed and whose `site:archive` was replayed
- **THEN** a host reads the four results, each with the check, key,
  outcome, system, executor, limits and signer it reads from the same
  run signed with no files

#### Scenario: Files that were not pushed

- **WHEN** the record says that the same run pushed nothing
- **THEN** a host reads the same four results

#### Scenario: A pool's run that names files

- **WHEN** the lead records a pool's signed run that names its files,
  under the claim that holds the run
- **THEN** the run ends with the outcomes the signed run holds, and its
  statement is kept byte for byte

#### Scenario: A run that names no files

- **WHEN** a host reads a signed run with no file
- **THEN** it reads its results as those of any run

### Requirement: A signed run says nothing of the push
A signed run SHALL say nothing of a push, which comes after the signature.
Whether its files were pushed SHALL be read from the record of its end
alone. A check that made a file SHALL name it whether or not the policy
names a push
(`a-run-ends-with-the-push-of-its-cache-entries@f90f88c1f612`, point 4).

#### Scenario: A run that made a file
- **WHEN** a run's `cli:build` passed and left a file, on a branch whose policy names no push
- **THEN** its signed result names the file with its digest, and says nothing of a push

#### Scenario: A statement that says pushed
- **WHEN** a signed run has an annotation `pushed`, `true` or `false`
- **THEN** it is passed over as any annotation that sluice does not know, and the record of the run's end says whether its files were pushed (`a_signed_run_says_nothing_of_its_push` in `crates/sluice/src/signing/statement.rs`)

### Requirement: A signed result has one stored form
sluice SHALL write a signed result in one form, whether a host's key or a
forge's workflow signed it: its one envelope, as JSON with the keys of each
object sorted and no space between its parts. What a push writes and what
the records give back SHALL be the same bytes
(`a-landing-commit-names-the-signed-result-of-each-check-that-makes-files@1ba0b71e8f78`).

#### Scenario: A host's result, from its record
- **WHEN** a host signed a run, pushed it, and another host writes the result again from the records
- **THEN** both are the same bytes

#### Scenario: A bundle that the action wrote with other spacing
- **WHEN** the bundle of a sign job has its keys in another order and spaces between them
- **THEN** the push writes the envelope of it in the one form, with the material beside the signature, and the lead writes the same bytes from its record (`a_signed_result_has_one_stored_form_on_every_host` in `crates/sluice/src/signing/runs.rs`)

### Requirement: The results that name files are in one signed result
Where a run's results take more than one statement, those that name files
SHALL be in the first, and the push SHALL write that one alone. Where they
do not fit in one statement, the run SHALL be lost, naming the size and
the bound.

#### Scenario: A run of two statements
- **WHEN** a host's run has 900,000 bytes of results, of which `cli:build` alone names a file
- **THEN** the push writes the one signed result that holds `cli:build`, and the records hold each of them

#### Scenario: A check reported twice
- **WHEN** a run reports `cli:build` twice, and the later pass names its file
- **THEN** the first signed result holds that pass, and the push writes it (`a_check_reported_twice_is_signed_in_two_statements` in `crates/sluice/src/signing/runs.rs`)
