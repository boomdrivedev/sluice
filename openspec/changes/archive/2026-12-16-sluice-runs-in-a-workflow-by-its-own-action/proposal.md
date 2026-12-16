# Proposal

## Why

`sluice init actions` writes every step of a pool's two jobs into the
repository's workflow: a Nix install, a `curl` of sluice's release, sluice's
own commands and flags, the hand-over of the report, the attestation and
the release of the checkout. The person read that workflow on 2026-12-15
and ruled that a family tool runs in a job only as one step of its own
action (`a-tool-runs-in-a-workflow-only-as-one-step-of-its-own-action@12e7e66d6bbd`),
that sluice runs by `boomdrivedev/sluice-action@v1` and
`boomdrivedev/sluice-action/sign@v1`
(`sluice-runs-in-a-workflow-by-its-own-action@fbaccfb06e52`), and that a
pool names the setup of its machines in place of a Nix install
(`a-pool-names-the-setup-of-its-machines@51b44af9a58d`,
`nix-is-installed-on-a-github-hosted-runner-only-to-build-nix-packages@0d6f717edaec`).
This change makes sluice's side of that: what it writes, what it reads
from the policy, and what it gives the action.

## What Changes

- **BREAKING** `sluice init actions` writes `sluice.yml` as two jobs of one
  step each: a `checks` job whose step is `boomdrivedev/sluice-action@v1`,
  with the room for the repository's own steps after it, and a `sign` job
  whose step is `boomdrivedev/sluice-action/sign@v1`, which signs a
  dispatch's claimed run and each system's run of a pull request's head.
  `sluice-pr.yml` holds one `checks` job for each system of the pool, its
  one step the same action. No workflow installs Nix or sluice, names a
  command of sluice's, or names the `sluice` environment.
- **BREAKING** `sluice init actions` names the pool and its signer `github`,
  `[pools.github]` and `[signers.github]`, so a claim reads
  `pool/github/<n>`, and names `setup = "proto"` where the repository's
  root holds `.prototools`. It no longer asks for the `sluice` environment
  or the app's key, and no longer refuses a sluice of no version, since
  the workflows name the action's major version and no release of
  sluice's.
- `[pools.<name>] setup` names the setup of a pool on GitHub: one name, or
  a list in the order of their install, of the setups sluice knows,
  `proto`, `nix` and `devenv`. sluice refuses any other name, and a setup
  on a CodeBuild pool.
- `sluice job setup` answers the setup that a claimed run's pool, or the
  branch's one pool on GitHub, names, read from the branch's policy at its
  current revision, so the action installs it before the checks without
  reading the policy itself.
- On a pool on GitHub, `sluice job run` enters the pool's setup in place of
  `[tests] toolchain`: `devenv` by `devenv print-dev-env`, and `proto` and
  `nix` by nothing, keeping the job's `PATH` and `PROTO_HOME`. A pool that
  names no setup runs its checks in the job's own environment.
- `sluice forge check` no longer asks for the `sluice` environment, and
  `sluice init actions --force` carries the repository's own steps of a
  run job an earlier sluice named `run` into `checks`.
- The site's pool guide, configuration and command reference, and the
  setup skill, say each of these.

## Capabilities

### New Capabilities

None.

### Modified Capabilities

- `actions-pool`: the workflows `sluice init actions` writes, the pool and
  signer it names, the setup a pool on GitHub names and its reach to each
  later step of the job, `sluice job setup`, and the setup entered in
  place of the toolchain; the requirements that
  the workflows pin and install sluice's release, and that the app's key
  reaches the sign job, go.
- `repository-steps`: the room follows the action's one step, and a run
  job an earlier sluice named `run` is carried as `checks`.
- `place-release`: the workflows name no release step; the action's post
  step frees the checkout after the repository's own steps.
- `forge-identity`: `sluice forge check` asks for no `sluice` environment.
- `plugin-setup`: the skill no longer says that `sluice init actions`
  needs a sluice with a version.

## Out of scope

- The two actions' own code, in `boomdrivedev/sluice-action`, a public
  repository of its own in timber-action's shape
  (`timbers-action-is-a-github-marketplace-action@ce4e1f263377`): the
  download of sluice's release and the check of its digest, the install of
  each setup that `sluice job setup` names and its folders on the job's
  `PATH` for each later step of the job, the claimed run's checks, the
  output `checkout`, the report carried to the sign job, the post step
  that frees the checkout, the signature and the result left on the
  workflow run. It waits on a change in that repository that builds
  against what this change gives (design.md, "What the actions take from
  sluice").
- The run's end: the leading host reading the signed result from the
  workflow run and adding it to the branch's records, and `sluice job
  record` and the requirements that name it going. It is the next change
  on this bolt, `the-leading-host-records-a-pools-signed-result`
  (`the-leading-host-records-a-pools-signed-result@46f640ae22ba`).
- sluice's own workflows and its own policy's pool, renamed `github` with
  `setup = "proto"`: the bolt `sluices-own-workflows-run-by-its-action-without-nix`.
- `--own-machine` and the open executor on a GitHub-hosted runner
  (`a-pools-runner-holds-the-sandbox-as-the-runs-own-machine@0ca915b0a864`,
  points 1 to 4): the bolt `sluice-runs-a-pools-sandbox-on-githubs-runners`.
- A setup on a CodeBuild pool, whose job keeps `[tests] toolchain`: a
  change of its own once a CodeBuild pool needs one.
- The action at a commit that names a stuck release's fix build
  (`a-tools-workflows-run-its-release-or-a-stuck-releases-fix-build`, still
  proposed): the action's repository, once that claim is accepted.

## Impact

- `crates/sluice-core/src/policy.rs`: `Pool` gains `setup`, read and
  checked with the pool.
- `crates/sluice/src/profiles/github/workflows.rs` and its templates
  `workflows/sluice.yml` and `workflows/sluice-pr.yml`; `crates/sluice/src/init.rs`.
- `crates/sluice/src/job.rs` and `JobCommand` in `crates/sluice/src/lib.rs`:
  `sluice job setup`, and the setup in place of the toolchain in `sluice job
  run`.
- `site/src/content/docs/guides/pools.md`, `reference/configuration.md`
  and `reference/commands.md`.
- A repository whose workflows an earlier sluice wrote keeps them until it
  runs `sluice init actions --force`, which writes the new jobs and says
  that the old run job's own steps are not carried. A policy that names
  `setup` is refused by a sluice before this change.
