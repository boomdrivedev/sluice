# Spec Delta

## MODIFIED Requirements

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

## ADDED Requirements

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
