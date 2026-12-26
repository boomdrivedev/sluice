# run-signing Specification

## Purpose
Lets a branch's gate know who made a result when several hosts write to
one store: a result counts only when a signer the policy names has signed
it, and what it claims about how it ran counts only when that signer may
claim it (78, 79, 108, 27, 28, 29, 69).

## Requirements

### Requirement: The policy names signers and what each may claim
The policy SHALL accept `[signers.<name>]` tables, each with exactly one
identity, `ssh` (an allowed-signers line, or the path of a file of them
in the repository), `github` (a workflow path and ref) or `kms` (a key
in AWS KMS, by its key ARN and its public half), and the claims it may
make: `confined`, default false, and `systems`, default every system. A
signer with no identity or two SHALL be refused.

#### Scenario: Two identities
- **WHEN** `[signers.box]` has both `ssh` and `github`
- **THEN** the policy is refused and the message names `signers.box`

#### Scenario: A file of session keys
- **WHEN** `[signers.sessions]` has `ssh = ".config/sluice.sessions"`
- **THEN** a result signed by any key listed in that file, read from the branch's revision, is signed by `sessions`

#### Scenario: A key in KMS
- **WHEN** `[signers.codebuild]` has `kms = { key = "arn:aws:kms:us-east-1:111122223333:key/1234abcd-12ab-34cd-56ef-1234567890ab", public = "<a P-256 key's SubjectPublicKeyInfo, base64>" }`
- **THEN** the policy reads `codebuild` as a signer whose records verify by that public half
  (`a_kms_signer_names_its_key_and_public_half` in
  `crates/sluice-core/src/policy.rs`)

#### Scenario: A signer that may claim no system
- **WHEN** `[signers.lead]` has `systems = []` and `main` trusts it
- **THEN** a host signing as `lead` claims no run of `main`, whatever the run's system, one naming none included, and a result it signed counts for nothing
  (`a_signer_that_may_claim_no_system_claims_nothing` in
  `crates/sluice-core/src/policy.rs`)

#### Scenario: A KMS signer by an alias or with no public half
- **WHEN** `[signers.codebuild] kms` names an alias's ARN, a bare key id, no `public`, or a public half that is no P-256 key
- **THEN** the policy is refused, naming `signers.codebuild` and the field
  (`a_kms_signer_needs_a_key_arn_and_a_p256_public_half` in
  `crates/sluice-core/src/policy.rs`)

### Requirement: A remote branch's gate trusts signers by name
On a branch whose state is on the remote, `trust` SHALL list signer
names and `confined = true` SHALL ask for confined results. A name that
is no signer, or an executor kind, in that `trust` SHALL be refused with
a message naming it. A remote branch with no `trust` SHALL trust no
signer (27, 28).

#### Scenario: An executor kind on a remote branch
- **WHEN** `[branches.main]` has `trust = ["sandbox"]` and `main`'s state is on the remote
- **THEN** the policy is refused, and the message names `sandbox` and says `trust` lists signers

#### Scenario: No trust named
- **WHEN** a remote branch's table has no `trust`
- **THEN** no result counts for its gate, and `sluice status` says its gate trusts no signer

### Requirement: A result counts only when a trusted signer signed it
A result SHALL count for a gate only when its record is signed by a
signer the gate trusts and the signature verifies from the records and
the policy alone. A record with no signature, or one by a signer the
gate does not trust, SHALL never satisfy the gate, whatever its outcome
(78, 28). The signature SHALL verify with a key the policy of the
gate's own branch lists for that signer; a key another branch's policy
lists for a signer of the same name SHALL count for nothing on it.

#### Scenario: Signed by a key the policy does not name
- **WHEN** a result claiming a confined pass is signed by a key `main`'s policy does not list
- **THEN** `main` reads the check as missing until a result its signers signed settles it (S18)

#### Scenario: A record's executor field alone
- **WHEN** an unsigned record on the remote says its executor was a confined container
- **THEN** it counts for no gate

#### Scenario: A key only another branch lists
- **WHEN** `release` trusts `box`, `release`'s policy lists key B for `box`, `main`'s lists key A, and a pass for `release`'s candidate is signed as `box` with key A
- **THEN** `release` reads the check as missing until a pass signed with key B settles it, while the same pass counts for `main`

#### Scenario: A branch in the host's own files
- **WHEN** `scratch` keeps its records in the host's own files, its policy at its revision names no signers, and `main` on origin names `[signers.box]`
- **THEN** none of box's signed runs on origin is read for `scratch`'s gate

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

### Requirement: Run records are signed statements
Every result recorded on a branch whose state is on the remote SHALL be
an in-toto statement in a DSSE envelope: a subject per check, its key and
system, and per file it names, its contents the outcome, the claims, the
combination, the claim it ran under and the time. An `ssh` signer SHALL
sign with its SSH key, a `github` signer keylessly, as a sigstore bundle
holding the envelope, and a `kms` signer with its key in KMS. A record
whose signature sluice cannot verify SHALL count for nothing.

#### Scenario: A box's result
- **WHEN** the `box` host records a pass of `cli:build` on `linux-x64`
- **THEN** `refs/sluice/runs/box` holds a DSSE envelope over an in-toto statement with a subject for that key on `linux-x64`, signed by the box's SSH key

#### Scenario: A forge job's result
- **WHEN** the pool's sign job signs a pass of `cli:build` on `macos-arm64`, and the host that leads the branch records it
- **THEN** `refs/sluice/runs/forge` holds a sigstore bundle whose envelope is the same statement, signed with the sign job's keyless identity
  (`a_keyless_bundle_holds_the_runs_statement` in
  `crates/sluice/src/profiles/github/keyless.rs`)

#### Scenario: A CodeBuild sign build's result
- **WHEN** the CodeBuild pool's sign build records a pass of `cli:build` on `linux-x64`
- **THEN** `refs/sluice/runs/codebuild` holds a DSSE envelope over the same statement, its signature the KMS key's and its `keyid` the key's ARN
  (`a_kms_envelope_holds_the_runs_statement` in
  `crates/sluice/src/signing/kms.rs`)

### Requirement: A host signs with the key its own config names
A host SHALL sign its results as the signer and with the key its config
names under `[signing]`, as `signer` and `key`. A host with no
`[signing]` table SHALL record no result on a branch whose state is on
the remote, and say so. The key SHALL be refused when anyone but its
owner may read it.

#### Scenario: A host with no signing key
- **WHEN** a host with no `[signing]` table finishes a run for `main`, whose state is on the remote
- **THEN** no result is recorded, and the run's output says the host has no signing key and names `[signing]`

### Requirement: One host with its own files signs nothing
On a branch whose state is in the host's own files, the results that
host's sluice starts SHALL count unsigned, as that host's, and `trust`
SHALL keep listing executor kinds as today (78).

#### Scenario: A local branch
- **WHEN** a branch has no `remote` and `trust = ["sandbox"]`
- **THEN** a sandboxed run's results count for its gate with no signature

### Requirement: A replay counts only through a signed pass
A result the task runner answered from its cache SHALL count only when
a signer the gate trusts has a pass recorded for the same key on the
same system, or, on a branch in the host's own files, when that host
recorded one. `cache` in `trust` SHALL be ignored with a warning naming
this rule (108).

#### Scenario: A replay with no signed pass
- **WHEN** the task runner replays `#check-fast` from its cache and no signer `main` trusts has a pass for that key on that system
- **THEN** the replay counts for nothing and the check runs (S42)

#### Scenario: A replay with one
- **WHEN** the `box` signer recorded a pass for the key on `linux-x64`, and `main` trusts `box` and needs `linux-x64`
- **THEN** a replay of that key on `linux-x64` counts

#### Scenario: An old policy
- **WHEN** a policy has `trust = ["open", "cache"]`
- **THEN** it is read as `trust = ["open"]`, and `sluice status` warns that `cache` no longer counts

### Requirement: A landing reads its verdict from signed results
Before a landing is pushed, the lead SHALL read the combination's result
again from the signed run records, and SHALL land it only when that
reading passes; a verdict written in the branch's state alone SHALL
never land a submission. A combination that does not pass the reading
SHALL read failed, blaming its newest submission once, and SHALL never
be run again for it.

#### Scenario: A forged verdict in the state
- **WHEN** a host writes a passing verdict for a combination into `main`'s state with no signed results behind it
- **THEN** the lead reads the combination's checks as missing, does not land it, and blames its newest submission once, running nothing again (`a_verdict_the_state_alone_holds_lands_nothing` in `crates/sluice-conformance/tests/conformance/peers.rs`)

### Requirement: A run's end asks what its landing asks
On a branch whose records are on its remote, a run's end SHALL read each
check that reads passed as the landing does: by what the signed records
hold for it on the run's combination. A check with a counted result there
SHALL pass. One with results there only by signers the gate does not count
SHALL pass on to the landing, which blames the entry with why. A
worktree's run SHALL be read as before, and a tag whose run named no task
SHALL be asked for no result.

#### Scenario: Each answer
- **WHEN** a check passes at a run's end by a counted result, by a replay with no result on the combination, and by a pass that ran and was not read back
- **THEN** the first passes, the others run again, and the landing that follows finds nothing missing (`what_passes_at_a_runs_end_has_what_its_landing_asks_for` in `crates/sluice-conformance/tests/conformance/runs_end.rs`)

#### Scenario: A signer the gate does not count
- **WHEN** the run's replays are signed by a signer that the policy does not trust, or that `[runs_on]` does not admit, and their keys have counted passes
- **THEN** nothing runs again, and the landing blames the entry with why (`a_result_by_a_signer_the_gate_does_not_count_is_blamed_at_the_landing_with_why` in `crates/sluice-conformance/tests/conformance/runs_end.rs`)

#### Scenario: A run asked for
- **WHEN** an asked run replays `a:tools`, whose key passed at another revision, and its manifest is gone
- **THEN** it runs again with no replay, and the answer is its signed result at the revision asked for (`an_asked_replay_whose_manifest_is_gone_runs_again_with_no_replay` in `crates/sluice-conformance/tests/conformance/asked.rs`)

#### Scenario: A worktree's run
- **WHEN** a worktree's run replays a check whose key has a counted pass, and its manifest is gone
- **THEN** the check is not run again (`a_worktrees_replay_with_a_counted_pass_of_its_key_is_not_run_again` in `crates/sluice-conformance/tests/conformance/runs_end.rs`)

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

### Requirement: A run's end is judged on its signer's runs as new as the end
A round that reads a run's end SHALL read the runs of the signer that
signs it as one fetch of the remote gave them at the moment it fetched
the state holding that end, or later, never older (remote-records). An
unsigned pass SHALL be recorded only where the signer's runs, read so,
hold no signed result of the run.

#### Scenario: A pool's pass read after a refused write
- **WHEN** a pool's sign job adds its signed record of a pass and then writes the run's end, and the lead's leased write of `main`'s state is refused before its next round
- **THEN** that round reads the end with the pool signer's record and lands the combination, and logs no `unsigned` line (`a_round_judges_a_pool_runs_end_on_its_signers_runs_as_new_as_the_end` in `crates/sluice/src/profiles/records.rs`)

### Requirement: A shared branch's run is taken only by a host whose signature its gate would count
On a branch whose records are on its remote, a run SHALL be taken only by
a host signing as a signer its policy names, with a key the policy
lists for it at the revision the round read, or by a pool signing as a
`github` or `kms` signer it names; the name alone SHALL take nothing. A
run none takes SHALL end at the time limit with no outcome, its
candidate not passed (87, 66). A result signed with an unlisted key
SHALL be missing, never a fail (28, S18). The records seam SHALL read
the key.

#### Scenario: A host whose key the branch does not list takes no run
- **WHEN** host a signs as a signer `main`'s gate trusts, with a key `main`'s policy does not list, and a submission waits on `main`
- **THEN** host a's rounds leave the run open and unclaimed, and host b, whose key `main` lists, claims it and the submission lands

#### Scenario: A run no listed host takes is not passed at the time limit
- **WHEN** the only live host signs with a key `main`'s policy does not list, and `main`'s time limit passes with the run still open
- **THEN** the run ends with no outcome, the candidate reads as not passed, no submission is blamed, and no run of it was started

#### Scenario: A result signed with a key the branch does not list is missing (S18)
- **WHEN** host a runs `main`'s candidate, `main`'s policy stops listing host a's key before the result is read, and the run reports
- **THEN** its checks are missing, not failed: the submission is not failed, a follow-up run holds those checks, the log records the checks as uncounted for host a, and once host b's rounds run it the submission lands

### Requirement: A replay no counted pass proves is logged with its key and why
Where a run replays checks that no counted pass proves, the branch's
log SHALL record, beside the combination and its tasks, each replay's
task, key and why no counted pass proves it, as `keys` on the
`unproven` line. A replay with no result on the combination SHALL be
named there alike, with why the run kept no proof of it. A line written before `keys` SHALL read with none
(108, 19, 78, 79, 83; rule core.41).

#### Scenario: Each why
- **WHEN** a run's replays are read against results that hold no run of
  the first key, a run of the second on another system alone, a run of
  the third by an executor or signer the branch does not count, a run
  of the fourth by a trusted executor held to other limits, and a
  counted fail of the fifth
- **THEN** each replay is unproven, its why in turn `no run of its key
  is recorded`, `its key ran only on another system`, `no result of its
  key is signed by a signer the branch counts` on a branch whose
  records are on its remote or `no result of its key is by a run the
  branch trusts` on one in a host's own files, `no result of its key
  was held to this run's limits`, and `no result the branch counts for
  its key is a pass`
  (`an_unproven_replay_says_why_by_its_key` in
  `crates/sluice-core/src/verdict.rs`)

#### Scenario: The unproven line
- **WHEN** a run on a branch held to a container engine replays three
  checks whose only passes were recorded by runs held to none
- **THEN** the log's `unproven` line names the three tasks and, under
  `keys`, each task with its key and `no result of its key was held to
  this run's limits`
  (`a_replay_no_trusted_pass_proves_runs_again_with_no_replay` in
  `crates/sluice-conformance/tests/conformance/verdicts.rs`)

#### Scenario: An older line
- **WHEN** the log holds an `unproven` line written with no `keys`
- **THEN** it reads with none, and is written again without them
  (`an_unproven_line_and_an_unsigned_check_read_back` in
  `crates/sluice-core/src/records.rs`)

### Requirement: A branch that lands or is removed keeps every result it recorded

No landing, removal of a branch or release of a place SHALL remove a
result from the results log or a signed run record from a signer's ref.
A result belongs to its key and its system, not to a branch, and a
signer's records are only added to (69, 109; C.6; record 0093 as amended
2026-11-13).

#### Scenario: A removed bolt's pass counts for main

- **WHEN** a bolt's combination passed `cli:test` under its key, the bolt
  landed onto `main` and was removed, and `main`'s next combination's
  tree gives `cli:test` the same key
- **THEN** `main`'s gate counts that pass as a replay, and the results
  log and the signer's ref still hold it
  (`a_removed_branchs_results_still_count` in
  `crates/sluice-conformance/tests/conformance/verdicts.rs`)

### Requirement: A forge signer signs keylessly

A `github` signer's run record SHALL be a sigstore bundle whose envelope
is the run's statement, signed with the sign job's workload identity
through the sigstore instance GitHub uses for the repository: the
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
bundle and the trusted roots sluice carries, calling no service, and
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

### Requirement: A key-service signer signs as timber's does

A `kms` signer's record SHALL be signed by an `ECC_NIST_P256` key made in
KMS with the usage `SIGN_VERIFY`, by `ECDSA_SHA_256` over the SHA-256 of
the envelope's pre-authentication encoding sent as a digest, the
signature KMS's DER bytes and the envelope's `keyid` the key's ARN, as
timber's key-service signer signs its claims (timber C.7, timber record
0017; 78, 141).

#### Scenario: What the sign build asks of KMS

- **WHEN** the sign build signs a run's statement with the key
  `arn:aws:kms:us-east-1:111122223333:key/1234abcd-12ab-34cd-56ef-1234567890ab`
- **THEN** it sends KMS one `Sign` with `ECDSA_SHA_256`, `DIGEST` and
  the 32 bytes of the encoding's SHA-256, and the envelope carries the
  answer's signature under that ARN
  (`a_kms_sign_sends_the_encodings_digest` in
  `crates/sluice/src/signing/kms.rs`)

### Requirement: Every host verifies a KMS record from the records alone

Every host that reads a `kms` signer's record SHALL verify it with the
public half `[signers.<name>] kms` lists at the branch's revision,
normalizing the signature's S low first, calling no service, and SHALL
count it only where its `keyid` is the listed key's ARN and the half
verifies it. A record that does not verify SHALL count for nothing, and
the reading process's warning that leaves it out SHALL say why (78, 79).

#### Scenario: A record by the listed key

- **WHEN** `refs/sluice/runs/codebuild` holds an envelope the listed key
  signed, with a high S, and the host reaches no AWS service
- **THEN** its pass reads as signed by `codebuild`
  (`a_kms_record_verifies_by_the_listed_half_alone` in
  `crates/sluice/tests/remote_refs.rs`)

#### Scenario: A host signing as a KMS signer

- **WHEN** a host's `[signing]` names `codebuild`, a `kms` signer, with
  an SSH key
- **THEN** the branch's policy lists none of its keys: it is not
  accepted, leads nothing and claims nothing
  (`a_kms_record_is_never_a_hosts` in
  `crates/sluice/tests/remote_refs.rs`)

#### Scenario: A record by another key

- **WHEN** an envelope under the listed ARN was signed by another P-256
  key
- **THEN** it counts for nothing, its check reads as missing, never
  failed, and the warning names the signer and the key
  (`a_kms_record_by_another_key_counts_for_nothing` in
  `crates/sluice/tests/remote_refs.rs`)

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
On a branch whose records are on its remote, `sluice exec <branch>` SHALL
refuse to run the branch's checks, running and recording nothing, where
the policy at the revision it read trusts the signer this host signs as
and that signer may not claim this host's system. A command after `--`
SHALL never be refused for it
(`a-host-where-agents-run-checks-signs-for-its-own-system@17a997c1608a`).

#### Scenario: A signer that may claim no system
- **WHEN** `main` is on its remote, its policy trusts `lead`, whose `systems = []`, this host signs as `lead`, and an agent runs `sluice exec main` in a worktree holding a change
- **THEN** nothing runs or is recorded, exec exits 2, and it says `refused: this host signs as lead, which main's policy lets claim no system (systems = []), so main's gate would count none of its passes; a host where agents run their checks signs as a signer that names its system ([signing] signer)`
  (`exec_refuses_the_checks_of_a_host_whose_signer_claims_no_system` in
  `crates/sluice/tests/in_process/exec.rs`)

#### Scenario: A signer that names another system
- **WHEN** `main`'s policy names `linux-x64` and `macos-arm64`, trusts `box`, whose `systems = ["linux-x64"]`, and this host, a macOS host on aarch64, signs as `box`, and an agent runs `sluice exec main`
- **THEN** nothing runs or is recorded, exec exits 2, and it says `refused: this host signs as box, which main's policy lets claim only linux-x64, not macos-arm64, the system this host is, so main's gate would count none of its passes; name macos-arm64 in [signers.box] systems, or sign as a signer that names it ([signing] signer)`
  (`exec_refuses_the_checks_of_a_host_whose_signer_names_another_system`
  in `crates/sluice/tests/in_process/exec.rs`)

#### Scenario: The refusal for scripts
- **WHEN** the agent of the first scenario runs `sluice exec main --json`
- **THEN** its one document is `{"error": {"kind": "refused", "message": …}}`, the message the same words without `refused: `
  (`exec_refuses_the_checks_of_a_host_whose_signer_claims_no_system`)

#### Scenario: A command runs
- **WHEN** the agent of the first scenario runs `sluice exec main -- true`
- **THEN** the command runs, nothing is recorded, and exec exits 0
  (`exec_refuses_the_checks_of_a_host_whose_signer_claims_no_system`)

#### Scenario: A signer that names this host's system
- **WHEN** this host, a macOS host on aarch64, signs as `box`, and `main`'s policy gives `box` `systems = ["linux-x64", "macos-arm64"]`, or no `systems`
- **THEN** `sluice exec main` is not refused for it, and runs the checks
  (`a_session_is_refused_only_where_a_trusted_signer_may_not_claim_the_hosts_system`
  in `crates/sluice-core/src/session.rs`)

#### Scenario: A host the policy names no system for
- **WHEN** `main`'s policy names only `macos-arm64`, this host is a Linux host on x86_64, and it signs as `box`, whose `systems = ["macos-arm64"]`
- **THEN** `sluice exec main` is not refused for it, since `box` may claim a run that names no system, and its passes count for a check that needs none
  (`a_session_is_refused_only_where_a_trusted_signer_may_not_claim_the_hosts_system`)

#### Scenario: What exec never refuses for it
- **WHEN** this host signs as `lead`, whose `systems = []`, and `main`'s trust does not name `lead`, or this host has no `[signing]`, or the branch keeps its records in the host's own files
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
are gone. An end that an older sluice wrote SHALL read with none
(`a-never-cached-tasks-result-counts-for-the-revision-it-ran-on@5ef2c0fd8f59`).

#### Scenario: Only another commit's pass is left

- **WHEN** a run's end reads `a:live` passed under `flaky = "pass"`, and
  at the landing the signed results that the gate counts are a fail on the
  combination and a pass on another commit
- **THEN** the landing reads `a:live` failed, saying `its signed result on
  this combination failed`, and the same results of a test that is cached
  bear its pass out
  (`a_landing_takes_no_never_cached_pass_of_another_commit` in
  `crates/sluice-core/src/step.rs`)

#### Scenario: The end keeps the names

- **WHEN** a run whose report names `a:live` as never cached ends, and
  `branch.json` is read again
- **THEN** the run's `ended` has `never_cached` `["a:live"]`, and one
  written with no `never_cached` reads with none and is written again
  without it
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
A result in a signed run SHALL name its files in `files`, each by its
name with the SHA-256 of its bytes. The name SHALL be the result's key,
alone or followed by `.` and an ending, in ASCII letters, digits, `.`,
`_` and `-`. A run that names a file in another form SHALL count for
nothing (`a-pass-names-the-digest-of-each-file-its-check-made@57ec1c98b5a8`).

#### Scenario: A pass that names one file
- **WHEN** a signed run's `cli:build` passed under the key `8819…3a0d` on `linux-x64` and names `8819…3a0d.tar.gz` with the digest `e815…407e`, and its subjects are `cli:build@linux-x64` with the key and then `8819…3a0d.tar.gz` with that digest
- **THEN** sluice reads the run, with that file and digest on `cli:build`

#### Scenario: A file named for another check's key
- **WHEN** `cli:build`'s result names a file whose name starts with the key of `cli:dist`, and the file's subject says the same
- **THEN** the run counts for nothing, and the warning names `cli:build` and the file

#### Scenario: A name or a digest in another form
- **WHEN** a result names `<its key>/web.js`, `<its key>.` or `<its key>.tar gz`, or gives a digest that is not 64 lowercase hex digits
- **THEN** the run counts for nothing, and the warning names the check and the file

### Requirement: A signed run's subjects are its checks and their files
A signed run's subjects SHALL be, for each result in order, its check's
and then one per file it names, in the byte order of the names, named as
the file is, with the file's digest. A run with any other subjects SHALL
count for nothing.

#### Scenario: A name that is neither a check nor a file of one
- **WHEN** a signed run has one more subject, `notes.txt`, which none of its results names
- **THEN** the run counts for nothing, each of its checks reads as missing, and the reading process's warning says that its subjects are not its results

#### Scenario: A subject whose digest is not the result's
- **WHEN** a result names a file with one digest, and the file's subject holds another
- **THEN** the run counts for nothing

#### Scenario: A file with no subject
- **WHEN** a result names a file, and the statement has no subject for it, or has it before its check's
- **THEN** the run counts for nothing

### Requirement: Only a check that ran and passed names files
A result that failed, or that the task runner replayed, SHALL name no
file, and a signed run SHALL name one file once. A run that breaks either
SHALL count for nothing
(`a-run-ends-with-the-push-of-its-cache-entries@ee8b1cb91132`, point 3).

#### Scenario: A failed check that names a file
- **WHEN** a signed run's `cli:test` failed and names a file under its key
- **THEN** the run counts for nothing, and the warning names `cli:test`

#### Scenario: A replayed check that names a file
- **WHEN** a signed run's `site:archive` was replayed and names a file under its key
- **THEN** the run counts for nothing, and the warning names `site:archive`

#### Scenario: One file named by two results
- **WHEN** two results of a signed run hold one key and both name `<key>.tar.gz`
- **THEN** the run counts for nothing, and the warning names the file

### Requirement: A signed run says whether it pushed its files
A signed run in which a result names a file SHALL say in `pushed` whether
the run pushed the files its results name, `true` or `false`. A run whose
results name no file SHALL have no `pushed`. A run that breaks either
SHALL count for nothing
(`a-run-ends-with-the-push-of-its-cache-entries@ee8b1cb91132`, point 4).

#### Scenario: A run that pushed, and one that did not
- **WHEN** two signed runs name the same file, one with `pushed` true and one with `pushed` false
- **THEN** sluice reads both, each with what it says

#### Scenario: Files with no word of the push
- **WHEN** a signed run names a file and has no `pushed`
- **THEN** the run counts for nothing, and the warning says that it names files and does not say whether it pushed them

#### Scenario: A push of no file
- **WHEN** a signed run names no file and has `pushed`
- **THEN** the run counts for nothing, and the warning says so

### Requirement: A run that names its files counts as the same run without them
sluice SHALL count each result of a signed run that names files as it
counts the same result in the same run with no `files` and no `pushed`,
whether the run pushed them or not and whether the policy names a push or
not. A signed run with neither SHALL read as before.

#### Scenario: A run in the new form
- **WHEN** a signer `main` trusts signed a run whose `cli:build` passed and names its file with `pushed` true, whose `cli:lint` passed, whose `cli:test` failed and whose `site:archive` was replayed
- **THEN** a host reads the four results, each with the check, key, outcome, system, executor, limits and signer it reads from the same run signed with no files

#### Scenario: Files that were not pushed
- **WHEN** the same run says `pushed` false
- **THEN** a host reads the same four results

#### Scenario: A pool's run in the new form
- **WHEN** `sluice job record` is given a pool's signed run that names its files, under the claim that holds the run
- **THEN** the run ends with the outcomes the signed run holds, and the signed run is added to the signer's runs byte for byte

#### Scenario: A run signed before the new form
- **WHEN** a host reads a signed run with no `files` and no `pushed`
- **THEN** it reads the same results as before, and signs its own runs with neither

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
