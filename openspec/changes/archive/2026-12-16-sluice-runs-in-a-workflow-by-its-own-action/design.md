# Design

## Context

See proposal.md for why. Today `sluice init actions` renders
`crates/sluice/src/profiles/github/workflows/sluice.yml` (jobs `run`,
`sign` and `sign-head`) and `sluice-pr.yml` (a `run` job for each system)
with the writing sluice's version, and `init.rs` appends `[signers.forge]`
and `[pools.forge]` and asks for the `sluice` environment. The run job
installs Nix because `sluice job run` equips the checkout with
`[tests] toolchain`, which for the family is `devenv print-dev-env`
(`crates/sluice/src/profiles/checks.rs`, `Equipping`). A run keeps
`PATH` and `PROTO_HOME` of the environment it starts from (`KEEP` in the
same file), and the moon runner's equipping runs `proto install` where
the checkout holds `.prototools`.

`boomdrivedev/sluice-action` is a public repository of its own, empty
today. Its two actions are built there, in timber-action's shape: one
`action.yml` at the root and a second at `sign/`, each release naming the
sluice release it installs and the SHA-256 of each archive, `v1` moving
to the newest release of major version 1
(`sluice-runs-in-a-workflow-by-its-own-action@fbaccfb06e52`, point 1;
`timbers-action-is-a-github-marketplace-action@ce4e1f263377`, option 2
not taken). This change is sluice's side: what it writes, what it reads,
and what it answers the actions.

## Goals / Non-Goals

**Goals:**

- A pool's workflows hold sluice's two actions and the repository's own
  steps, and nothing else of sluice's.
- The actions read every fact of a pool from sluice, never from the
  policy file, as timber's action reads an installation's setup from
  `timber status`
  (`timbers-action-installs-the-installations-setup-from-its-own-pins`,
  option 2 not taken).
- The checks on a pool's machine run with the setup the pool names, and
  no Nix, where the pool names none of `nix` and `devenv`.

**Non-Goals:**

- Any code of the actions, the lead's record of a signed result, or
  sluice's own workflows and policy (proposal.md, "Out of scope").
- A check that a pool naming `nix` or `devenv` builds Nix packages:
  that is the repository's rule to keep
  (`nix-is-installed-on-a-github-hosted-runner-only-to-build-nix-packages@0d6f717edaec`),
  and sluice cannot tell what a check builds.

## Decisions

### 1. The workflows sluice writes

`sluice.yml`:

```yaml
# Written by `sluice init actions`: one run of a combination that no
# standing host takes, on the runner its system names, then its
# signature, each job one step of sluice's own action. ...
name: sluice
run-name: sluice ${{ inputs.claim || github.event.workflow_run.head_sha }}
on:
  workflow_dispatch:
    inputs: { claim, branch, combination, system, runner }   # as today
  workflow_run:
    workflows: [sluice-pr]
    types: [completed]
permissions: {}
jobs:
  checks:
    if: github.event_name == 'workflow_dispatch'
    runs-on: ${{ inputs.runner }}
    permissions:
      contents: read
    steps:
      - uses: boomdrivedev/sluice-action@v1
        id: sluice
      # sluice: your own steps, after the checks, in $SLUICE_CHECKOUT
      # sluice: end of your own steps
  sign:
    needs: checks
    if: ${{ !cancelled() }}
    runs-on: ubuntu-latest
    permissions:
      contents: read
      actions: read
      id-token: write
      attestations: write
    steps:
      - uses: boomdrivedev/sluice-action/sign@v1
```

`sluice-pr.yml` keeps its `pull_request` trigger and its matrix of the
pool's runners, its job named `checks`, its one step
`boomdrivedev/sluice-action@v1` with `id: sluice` and `with: { system:
${{ matrix.system }} }`, then the room. The input names the system,
since a pull request's event does not; a dispatch names it in its own
inputs.

- The one `sign` job signs both events: on a dispatch it signs the
  claimed run, and on the end of a `sluice-pr` run, where `checks` is
  skipped and `!cancelled()` still lets it run, it signs each system's
  run of the head. This replaces `sign-head` and its matrix of systems;
  the action finds each system's run on the triggering workflow run.
- The sign job keeps `contents: read`, which the decision's example
  leaves out: `sluice job sign` reads the combination's tree, so the
  action clones the repository, and a private one needs the token's
  read.
- The workflows name the action at `@v1` and no release of sluice's, so
  the header names no version and `sluice init actions` runs from a
  sluice of any version. This departs from the clause of
  `a-tool-reads-its-version-from-the-package-that-installed-it@a33ec83c0784`
  that a pool pins the version of the sluice that wrote it:
  `sluice-runs-in-a-workflow-by-its-own-action@fbaccfb06e52`, the later
  ruling, has the pool run the sluice that the action's release names.
- The room's two lines are kept as they are written today, so every
  reading of an earlier sluice's workflow finds its rooms. The action
  names the checkout both as its output `checkout` and as
  `SLUICE_CHECKOUT` in the job's environment, which the room's line
  names.
- Not taken: one action with an input naming its step, or a shared
  workflow (the decision's options 3 and 4).

### 2. An earlier sluice's run job is carried as `checks`

`job_of` in `workflows.rs`, the key a room is carried by, reads a job
named `run` as `checks`, and the layout's own line, `packages: write`,
is keyed `checks`. So `sluice init actions --force` on a workflow an
earlier sluice wrote carries the repository's own steps and its
`packages: write` into `checks`, as repository-steps' "Setting up keeps
the repository's own steps" has it, and a reading of the new file is
unchanged. A carried step that needs Nix, which the new job no longer
installs, is the repository's to change; the carry keeps the person's
work rather than dropping it.

### 3. The pool and its signer are named `github`

`pool_of` in `init.rs` appends `[signers.github]` and `[pools.github]`
(decision point 5), with `setup = "proto"` where the repository's root
holds `.prototools`, and none where it does not, so a repository with no
proto pins keeps the job's own environment. It refuses a policy that
names `[signers.github]` with no pool on GitHub, or a `[pools.github]`
of another kind, as it refuses those of `forge` today. A policy that
already names a pool on GitHub under any name keeps it; where that pool
names no setup and the root holds `.prototools`, init says that its
checks run in the job's own environment until it names `setup =
"proto"`, and edits nothing. The lines it prints for GitHub are the
app's permission to run workflows and the landing of the files.

### 4. `[pools.<name>] setup` in the policy

`Pool` in `crates/sluice-core/src/policy.rs` gains `setup`, an ordered
list of the setups sluice knows, `proto`, `nix` and `devenv`, read before
the table's one remaining key is taken as the pool's kind. A string is
one name; an array of strings is names in their install order; `[]` and
no key name none. A name sluice does not know, a name given twice,
another form, or a setup on a CodeBuild pool refuses the policy, naming
`[pools.<name>] setup` and the setups sluice knows. Each setup knows how
it is entered: `devenv` by the command `["devenv", "print-dev-env"]`,
`proto` and `nix` by none.

The setup is the job machine's, not the action's step alone
(`a-pool-names-the-setup-of-its-machines@51b44af9a58d`): sluice's action
adds the setup's folders to the job's `PATH` through `GITHUB_PATH`,
proto's shims and bin folders for `proto`, so `moon` and each tool the
setup's pins name, and adds them only once it has installed the setup
and checked each digest. So each later step of the job runs with the
machine's setup: the repository's own steps in `$SLUICE_CHECKOUT`, and an
action such as `timber-action/push`, which needs `moon` while it
installs timber 0.18.0.

A sluice before this change refuses a pool that names `setup`, as it
refuses any key it does not know. A repository names `setup` once its
hosts run this sluice.

### 5. `sluice job setup`

A new `JobCommand::Setup { branch, claim, json }`. It reads the
branch's current revision as `sluice job sign --head` does (`base_of`),
and the policy there. The pool is the one the claim `pool/<name>/<n>`
names, or, with no claim, the branch's one pool on GitHub, as
`pool_signer` finds it for a head. It prints the setup's names one to a
line, or `{"pool":"<name>","setup":[...]}` with `--json`. Where the
policy names no such pool on GitHub it prints nothing on its standard
output, says why, and exits 1. It reads no record and no combination,
so the action may run it before it installs anything but sluice. Like
every `sluice job` command, it runs in its own process in the job's
clone.

- Not taken: the action reading `.config/sluice.toml` itself, whose
  reader could differ from sluice's; and an input of the action naming
  the setup, which would name it in a second place.

### 6. The setup in place of the toolchain

`sluice job run` finds the run's pool the same way. For a pool on
GitHub, it starts the run with the pool's setup in place of `[tests]
toolchain`: the `toolchain` setting of the run's `[tests]` replaced by
the entering command of the last setup that has one (`devenv`), or
removed where none has one. `Equipping` then runs as it does for any
working copy, its first step that command or none, then the moon
runner's `proto install`, `moon --version` and `moon setup`, with the
job's `PATH` and `PROTO_HOME` kept. A CodeBuild pool's run, and every
host's run, take `[tests]` as the policy writes it.

## What the actions take from sluice

The actions' change, in `boomdrivedev/sluice-action`, builds on these,
all of which this change or sluice today provides:

| The action | What it runs of sluice's, in the job's clone |
|---|---|
| `sluice-action`, before the checks | `sluice job setup --branch <b> [--claim <c>] --json`, then each setup from the action's own pinned release, its digest checked |
| `sluice-action`, the checks | `sluice job run --claim <c> --branch <b>`, or `--head <h> --branch <b> --system <s>`, with `--out <dir> --checkout <file>` |
| `sluice-action`, its outputs | `checkout`, the first line of `<file>`, also set as `SLUICE_CHECKOUT` |
| `sluice-action`, its post step | `sluice job release --checkout <file> --out <dir>`, then `<dir>` kept on the workflow run as `sluice-run`, or `sluice-run-<system>` for a head |
| `sluice-action/sign` | for each run it signs, `sluice job sign --claim <c> --branch <b>`, or `--head <h> --branch <base> --system <s>`, `--from <dir> --out <sign>`, then the attestation of `<sign>`'s subjects and predicate with the workflow's identity, left on the workflow run |

The dispatch's inputs, the pull request's head and base, and the
triggering run of a `workflow_run` come from the event. The action
passes `--own-machine` once the sandbox bolt gives `sluice job run` that
flag.

## Risks / Trade-offs

- [The workflows name an action that is not yet released] → Nothing on
  this bolt runs them: sluice's own workflows change in their own bolt,
  and no repository runs `sluice init actions --force` before the
  action's first release. The out-of-scope list names the action's
  change.
- [The sign job writes no record until the next change on this bolt] →
  The bolt lands on main only with `the-leading-host-records-a-pools-signed-result`.
- [A pool that names no setup no longer runs `[tests] toolchain`] → A
  repository whose pool's workflow an earlier sluice wrote installs that
  earlier sluice, which still runs the toolchain; a repository that moves
  to the action names its setup, and `sluice init actions` says so where
  `.prototools` stands.
- [The pool runs the sluice its action's release names, not the
  writer's] → Every released format stays readable
  (`a-policy-names-its-format-and-every-released-format-stays-readable`),
  and the pool's job writes no record, so a newer sluice on the pool
  reads what older hosts wrote.

## Migration Plan

A repository with a pool runs `sluice init actions --force` once the
action is released, adds `setup = "proto"` to its pool where its tools
come from `.prototools`, and deletes the `sluice` environment once the
leading host records the pool's results. Renaming an existing pool and
signer to `github` is the repository's choice, and changes the signer
name its branches' `trust` lists.
