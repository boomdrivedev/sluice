## Why

The family's target for a repository's GitHub Actions is two tools'
workflows and nothing else: timber's `timber.yml`, which `timber init
actions` writes, and sluice's pool, `sluice.yml` and `sluice-pr.yml`,
which `sluice init actions` writes
(`every-merge-and-each-deploy-runs-one-timber-workflow@9bd399a55c1e`,
`sluice-runs-in-a-workflow-by-its-own-action@e0bc9dd12448`). Every
check is the gate's. The person, 2026-12-18: "Agents shouldn't be
running by hand. They need to be part of the merge sluice gate and then
they could run by hand using `sluice exec`". The person, 2026-12-03:
"we do not want the slow tests running anywhere".

sluice's `ci.yml` still runs the fast tier on Linux for each pull
request, the slow tiers on Linux, and the commits' messages, each in a
devenv shell that a job installs Nix for, against
`nix-is-installed-on-a-github-hosted-runner-only-to-build-nix-packages`.
`pages.yml` runs Vale over the site's pages in the same way, against
`no-task-reads-markdown@a25dda6425d7`. And the fast tier fails on
sluice's own tree: `root:release` still reads the pool's push and the
publish as the steps that ran timber by hand, three specs hold a
requirement past OpenSpec's 500 characters, three open changes would
not archive, and one test of `cli` compares two submissions' random
trace ids.

## What Changes

- Every branch's gate requires `#check-fast` beside `#check-static`.
  No gate requires `#check-tools` or `#check-e2e`. `root:release`
  holds the policy to it.
- A new check-static task, `root:commits`, runs the commit hook's
  convco over each commit since the newest `v*` tag, in place of CI's
  `conventional` job.
- `ci.yml` keeps its `landing`, `build` and `publish` jobs. Its `fast`,
  `linux` and `conventional` jobs go, and it runs on no pull request.
  `pages.yml` keeps its build and deploy, and its `prose` job goes:
  Vale is a writer's tool from the shell.
- `root:release` reads the pool's push as `boomdrivedev/timber-action/push`
  given the checkout that sluice's action names, and the publish job as
  one step of `boomdrivedev/timber-action`. It finds a job of `ci.yml`
  that runs a check.
- The three requirements past 500 characters lose their before-and-now
  lines, and the hook's requirement is said shorter.
- The open changes `a-places-scratch-fits-a-socket`,
  `sluice-host-makes-each-change` and `the-git-hook-asks-sluice-host`
  are refreshed against the specs that later changes archived, so each
  archives cleanly again.
- `refused_alone::status_amend_and_withdraw_answer_as_when_every_branch_reads`
  compares the two worlds' answers with each submission's span left out.

## Capabilities

### New Capabilities

None.

### Modified Capabilities

- `releases`: every gate's tiers; the pool's push and the publish by
  timber's action; CI runs no check.
- `repository-gate`: the commits' messages are a check of the gate.
- `branch-protection`, `forecast`, `overview-reader`: one requirement
  each, said within 500 characters.

## Impact

- `.config/sluice.toml`, `moon.yml`, `.moon/workspace.yml`,
  `.github/workflows/ci.yml`, `.github/workflows/pages.yml`,
  `check-release.sh`, `check-release-cases.sh`,
  `crates/sluice/tests/cli.rs`, three open changes' delta specs,
  `CLAUDE.md`, `CONTRIBUTING.md`.

## Out of scope

Each waits on a feature of a family tool:

- `timber.yml`. `timber init actions` writes timber's action at its
  release, `v1`, which installs timber 0.18.0. That timber reads no run
  record that the pool signs, so it cannot publish sluice. timber names
  no commit of a stuck release's fix build from the policy, as
  `a-tools-workflows-run-its-release-or-a-stuck-releases-fix-build@dead0e25f435`
  asks. So `ci.yml`'s `publish` job, at timber-action `ac1f566`, stays,
  with the `landing` job that it needs.
- `sluice init actions` for `sluice.yml` and `sluice-pr.yml`. It writes
  `boomdrivedev/sluice-action@v1` and `sluice-action/sign@v1`.
  sluice-action has no release, and sluice names no commit of a stuck
  release's fix build from the policy either. The sign jobs keep their
  record step, so they keep their own install of sluice's fix build:
  the person, 2026-12-17, "the sign job keeps today's record step",
  until the leading host records a pool's signed result
  (`the-leading-host-records-a-pools-signed-result`).
- The flake's build in `ci.yml`. It is a check that the gate's sandbox
  cannot run, since a Nix build needs the daemon and the network, and
  sluice's flake gives no package that the family's Nix cache holds.
- The site as a component of timber's policy, deployed by its
  installation
  (`a-site-is-a-component-that-timber-publishes-and-applies@745e48ce99fd`,
  `boomdrives-own-sites-deploy-to-cloudflare-workers-through-timber@239a34727949`).
  timber's publish runs in `ci.yml` until `timber.yml` can take it. The
  site's build draws its diagrams in a headless Chromium that no setup
  of timber's action installs. The site has no Worker, no Alchemy
  program and no deploy key yet. So `pages.yml` builds and deploys it.
