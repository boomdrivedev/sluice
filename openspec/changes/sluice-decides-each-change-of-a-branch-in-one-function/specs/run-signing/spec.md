## RENAMED Requirements

- FROM: `### Requirement: One host with its own files signs nothing`
- TO: `### Requirement: A branch with no signers or no remote counts its own host's results unsigned`

## ADDED Requirements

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
in the repository) or `github` (a workflow path and ref), and the claims
it may make: `confined`, default false, and `systems`, default every
system. A signer with no identity or two SHALL be refused.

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

- **WHEN** `[signers.build]` names an identity that is neither `ssh` nor
  `github`
- **THEN** the policy is refused, naming the key
  (`a_kms_signer_is_refused_as_an_unknown_kind` in
  `crates/sluice-core/src/policy.rs`)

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
in-toto statement in a DSSE envelope: a subject per check, its key and
system, and per file it names, its contents the outcome, the claims, the
combination, the claim it ran under and the time. An `ssh` signer SHALL
sign with its SSH key and a `github` signer keylessly, as a sigstore
bundle holding the envelope. A record whose signature sluice cannot
verify SHALL count for nothing.

#### Scenario: A box's result

- **WHEN** the `box` host records a pass of `cli:build` on `linux-x64`
- **THEN** the record of the run's end holds a DSSE envelope over an
  in-toto statement with a subject for that key on `linux-x64`, signed
  by the box's SSH key

#### Scenario: A forge job's result

- **WHEN** the pool's sign job signs a pass of `cli:build` on
  `macos-arm64`, and the host that leads the branch records it
- **THEN** the record names by its digest a sigstore bundle whose
  envelope is the same statement, signed with the sign job's keyless
  identity (`a_keyless_bundle_holds_the_runs_statement` in
  `crates/sluice/src/profiles/github/keyless.rs`)

### Requirement: A run past one statement is signed in several

A host's statement SHALL hold at most 600,000 bytes, checked before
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

sluice SHALL count each result of a signed run that names files as it
counts the same result in the same run with no `files` and no `pushed`,
whether the run pushed them or not and whether the policy names a push
or not. A signed run MAY hold neither.

#### Scenario: A run that names files

- **WHEN** a signer `main` trusts signed a run whose `cli:build` passed
  and names its file with `pushed` true, whose `cli:lint` passed, whose
  `cli:test` failed and whose `site:archive` was replayed
- **THEN** a host reads the four results, each with the check, key,
  outcome, system, executor, limits and signer it reads from the same
  run signed with no files

#### Scenario: Files that were not pushed

- **WHEN** the same run says `pushed` false
- **THEN** a host reads the same four results

#### Scenario: A pool's run that names files

- **WHEN** the lead records a pool's signed run that names its files,
  under the claim that holds the run
- **THEN** the run ends with the outcomes the signed run holds, and its
  bundle is kept byte for byte

#### Scenario: A run that names no files

- **WHEN** a host reads a signed run with no `files` and no `pushed`
- **THEN** it reads its results as those of any run

## MODIFIED Requirements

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

## REMOVED Requirements

### Requirement: A run's end is judged on its signer's runs as new as the end

**Reason**: The end of a run and its signed result are one event, so no
reading of one can be older than the other.

**Migration**: `run-records`' "A run's end is one event" states it.

### Requirement: A key-service signer signs as timber's does

**Reason**: sluice has no signer whose key a key service holds.

**Migration**: A policy that names one is refused. A pool on GitHub
signs as a `github` signer, and a host as an `ssh` signer.

### Requirement: Every host verifies a KMS record from the records alone

**Reason**: sluice has no signer whose key a key service holds.

**Migration**: A policy that names one is refused. A pool on GitHub
signs as a `github` signer, and a host as an `ssh` signer.

### Requirement: The policy names signers and what each may claim

**Reason**: "The policy names each signer and what it may claim" states
it for a branch's records as they are, without the scenarios that they
made untrue.

**Migration**: Read "The policy names each signer and what it may claim"
in this spec.

### Requirement: A result counts only when a trusted signer signed it

**Reason**: "A result counts only where a trusted signer signed it"
states it for a branch's records as they are, without the scenarios that
they made untrue.

**Migration**: Read "A result counts only where a trusted signer signed
it" in this spec.

### Requirement: Run records are signed statements

**Reason**: "Each run record is a signed statement" states it for a
branch's records as they are, without the scenarios that they made
untrue.

**Migration**: Read "Each run record is a signed statement" in this
spec.

### Requirement: A landing reads its verdict from signed results

**Reason**: "A landing reads its result again from signed results"
states it for a branch's records as they are, without the scenarios that
they made untrue.

**Migration**: Read "A landing reads its result again from signed
results" in this spec.

### Requirement: A replay no counted pass proves is logged with its key and why

**Reason**: "A replay that no counted pass proves is logged with its key
and why" states it for a branch's records as they are, without the
scenarios that they made untrue.

**Migration**: Read "A replay that no counted pass proves is logged with
its key and why" in this spec.

### Requirement: A run that names its files counts as the same run without them

**Reason**: "A run counts the same whether or not it names its files"
states it for a branch's records as they are, without the scenarios that
they made untrue.

**Migration**: Read "A run counts the same whether or not it names its
files" in this spec.
