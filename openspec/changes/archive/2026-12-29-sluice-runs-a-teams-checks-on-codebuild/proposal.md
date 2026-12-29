# Sluice runs a team's checks on CodeBuild

## Why

A team whose checks must run in its own AWS account has no pool in sluice
today: a pool is either GitHub's jobs or the team's own standing hosts. A
check also runs code that nobody has judged, so the machine that runs it
must hold nothing of the forge that the code could take. The accepted
claims `a-codebuild-pool-runs-with-nothing-of-github@fea9d7239645`,
`a-pools-type-decides-its-signers-type@37b660681d7e` and
`no-build-of-a-codebuild-pool-reaches-a-drives-store@d617226aa51a` say how
such a pool works.

## What Changes

- A policy names a pool on CodeBuild, `[pools.<name>] codebuild = { region,
  pool }`, and its signer by a key of AWS's key service, `[signers.<name>]
  kms` with the key's `public` half beside it. sluice refuses a CodeBuild
  pool with another type of signer, and a pool of another type with a `kms`
  signer.
- The host that leads the branch starts each run through AWS. It hands over
  the commit under test and its base, each with its whole tree and no older
  history, and starts one build that runs the checks and then one that
  signs. It starts each by names, and finds each again by the run's claim
  alone.
- `sluice job run --codebuild` runs the checks in a build that holds no
  credential of a forge, no key and no right but to write its own result.
  It installs the setup that the tree names, and runs nothing where a commit
  that it got is not the one it was started with.
- `sluice job sign --codebuild` runs no code of the repository. It asks AWS
  how the run build ended, reads the repository and the policy at the forge
  itself, signs with the pool's key, pushes the files, and only then leaves
  the signed result.
- The leading host collects the signed result, checks its signature, its
  repository, its commit and its run, and records it. No build reaches the
  drive's store. Each computer checks the signature again from the records
  and the policy, and asks AWS nothing.
- A signature that failed is tried again, three times at most, and the
  checks don't run again for it.
- A host names how it reaches AWS in its own settings, `[aws]`. A host
  without it starts no build, and the branch's status says why.
- `sluice pool check` reads a CodeBuild pool in AWS: its projects, its key
  and its push command against the policy.

## Capabilities

### New Capabilities

- `codebuild-pool`: a pool on AWS CodeBuild: how its runs are started,
  found again and ended, what the build that runs checks gets and holds,
  what the build that signs asks and refuses, and how the signed result
  comes back.

### Modified Capabilities

- `run-claims`: a policy may name a `codebuild` pool, and such a pool signs
  as a `kms` signer.
- `run-signing`: a signer's identity may be a key of AWS's key service with
  its public half.
- `actions-pool`: each pool that starts jobs may name the setup of its
  machines, and a pool of hosts still names none.
- `pool-hand-over`: the hand-over through artifacts of a workflow run is a
  GitHub pool's.

## Impact

- `crates/sluice-core`: the policy's signers and pools, and each place that
  asks whether a pool is GitHub's where it means a pool that starts jobs.
- `crates/sluice`: a new launcher `profiles/codebuild`, the signature
  `signing/kms.rs`, the two builds in `job.rs`, an installer of setups, the
  host's `[aws]` settings, in the flake's module too, and `sluice pool check`.
- New dependencies: Amazon's client crates for CodeBuild, Step Functions,
  S3, KMS, STS and Secrets Manager, and `p256`.
- `docs/codebuild-pool.md` for the seam to AWS, the site's pages on pools, the
  configuration and the commands, and the skill `setting-up-sluice`.

## Out of Scope

- **What stands in AWS**: the template with the projects, the roles, the
  bucket and the keys, the images that the builds run in, and the proof in
  a real account. The claim is
  `one-public-template-makes-a-codebuild-pool-of-three-sorts-of-project@a3e3b420ec17`,
  and the unit `one-template-makes-the-run-sign-and-release-projects` of the
  bolt `boomdrive-next` in boomdrivedev/boomdrive plans it. This change
  waits on nothing of it: its tests run against a fake. A team's first run
  waits on both.
- **`repository` in every signed result**, by which a result of another
  repository is refused. Another place of this bolt builds it, and this
  change takes it in.
- **The build that publishes, moves and deploys**, points 5 and 6 of
  `no-build-of-a-codebuild-pool-reaches-a-drives-store@d617226aa51a`. It is
  timber's, on the same seam.
- **A repository on a forge other than GitHub.** The pool reads a
  repository through one GitHub App. sluice starts no build for another
  address, and says so. No part of the start, the run build or the hand-over
  names GitHub, so another forge adds one way to read a repository in the
  build that signs. No unit plans that way yet.
- **The run of a pull request's own head**, which nobody signs. It stays
  GitHub's workflow, as `pool-hand-over` has it.
