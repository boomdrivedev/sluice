## MODIFIED Requirements

### Requirement: sluice host serves each repository its drives register

`sluice host` SHALL serve each repository that an account's `host.toml`
registers to a drive the file names, where the host's clone of it has
sluice: records, or a policy at a revision the host holds. It SHALL
serve it as it serves a repository that a command of sluice's ran in,
whether or not one ever ran there. A repository that a command ran in
SHALL be served as before, registered or not.
(`one-sluice-serves-every-repository-on-a-host@c122dfd48228`)

#### Scenario: A machine where no command ran

- **WHEN** a host's `host.toml` registers `acme/atlas` to the drive
  `d1`, its `[clones] root` holds the clone, `[clones] refresh` is on,
  and it runs `sluice daemon`, started in no repository, and no other
  command
- **AND** another host submits to `acme/atlas`'s `main`, which has
  signers and a remote and whose policy trusts the daemon's signer
- **THEN** the daemon's host runs the submission's checks and lands it
- **AND** the host's index lists no repository

#### Scenario: A clone that no drive registers

- **WHEN** the clone root holds clones of `acme/atlas` and `acme/other`,
  both with a policy, the host's index is empty, and `host.toml`
  registers `acme/atlas` alone
- **THEN** the host serves `acme/atlas` and does not serve `acme/other`

#### Scenario: A repository in the index too

- **WHEN** the index lists the clone of `acme/atlas`, and a drive
  registers `acme/atlas`
- **THEN** the host serves it once

#### Scenario: A registered repository with no sluice

- **WHEN** a drive registers `acme/plain`, whose clone holds no policy
  at any revision and no records
- **THEN** the host does not serve it
