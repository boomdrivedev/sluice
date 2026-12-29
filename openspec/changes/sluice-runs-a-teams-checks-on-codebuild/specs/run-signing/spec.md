# Spec Delta

## MODIFIED Requirements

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
