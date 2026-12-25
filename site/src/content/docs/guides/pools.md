---
title: Running checks on a pool
description: "Let a pool take the runs no host of yours has room for, or a system none of them runs: GitHub Actions, or a CodeBuild fleet of your own, one job per run, its checks in one step and its signature in another."
sidebar:
  order: 8
---

With [several hosts sharing a queue](/guides/executors-and-systems/),
a run waits until a host of its system has room. A pool takes the runs
no host takes: a burst your hosts can't keep up with, or a system none
of them runs. sluice starts one job on the pool for each such run, and
the pool's own signer signs its results, so they count as a host's do.

sluice has two pools:

- **GitHub Actions**, which runs each run as one workflow run, signed by
  the workflow's own identity. It suits a few runs a day, or a system
  such as macOS that none of your hosts runs.
- **A CodeBuild fleet** in your own AWS account, which runs each run as
  a build on a reserved-capacity fleet of warm instances, signed by a
  key in AWS KMS. It suits a queue whose every run goes to the pool.

Either needs sluice's [GitHub App](/guides/github-app/) set up
for the branch, and a policy with `[signers]`, so the queue lives on the
remote where a pool's job can read it.

## When a pool takes a run

A pool takes a run only when no host could take it now. None of its
system has room, or none of its system is there at all, or no host
signs as a signer the branch's `trust` names. A host that may take the
run and has room takes it first. A pool's runs hold no part of any
host's allocation.

A host has room for a run where the run's cost fits what its allocation
leaves free, in cores and in memory, by the host's last sign of life.
The run's cost on that host is what the policy's
[`[costs]`](/reference/configuration/#costs-what-a-check-costs-a-host)
declares for its checks, or the host's even share where a check declares
none. So a host with four cores free has room for a run of format
checks and none for a release build of eight. A host running a sluice
too old to say its allocation counts as having no room, and still claims
runs by its own count.

While a host that could take the run is full, the run waits before it
goes to a pool, for the pool's usual start: the time its jobs took to
start. A host that frees within that time takes the run, and no job
starts. A
host that stays full leaves the run to the pool at the first round past
it. The wait counts from the last round that found room for the run, or
else from the first round that saw it open, on the clock of the host
that runs the queue. That host keeps the count in its own files, so a
host that takes the queue over counts afresh from its own first round.
A run that no host of its system could take, or bound for a pool with
no usual start yet, goes to the pool at once.

A pool takes only a run whose checks may run in it. A policy's
[`[runs_on]`](/reference/configuration/#runs_on-where-a-check-may-run)
lists where a check may run: the branch's hosts, some of its pools, or
both. A check it doesn't name runs on a host first, then in the first
pool the policy writes with a runner for its system. A run whose
checks may run only in pools that start jobs goes at once to the first of them with a
runner for its system, and no host takes it, whatever room it has. That
keeps a release build off the machines your agents work on:

```toml
[runs_on]
"cli:dist-*" = ["github"]
```

A run whose checks may run only in pools that have no runner for its
system waits, as any run nothing can take waits.

Before a pool's job starts, sluice reads which of the run's tests the
combination can change, from the files it changed and the files each test
reads. The job holds those tests alone. The rest pass with nothing run,
and where there are no others, no job starts. As the combination lands,
sluice makes the same reading again for each test with no signed result.

A test stays in the job wherever sluice can't rule it out:

- That reading fails. The job then runs every test of the run.
- The branch's revision has no result yet, so every test runs.
- No task in the combination's files gives the test.

A pool takes a check you ask for with
[`sluice check`](/reference/commands/#sluice-check) in the same way: at
a revision the branch already holds, in a job of its own, signed by the
pool's signer. It suits a heavy check, such as an end-to-end suite,
that no branch requires and that you want on a revision before you
release it. Say where that check runs in the policy, though no
`require` lists it: the pool in `[runs_on]`, and its systems in
[`systems_for`](/reference/configuration/#branchespatternsystems_for).

```toml
[runs_on]
"#check-e2e" = ["github"]

[branches.main.systems_for]
"#check-e2e" = ["linux-x64"]
```

A pool's usual start is the median time from dispatch to start of its
last twenty runs on the branch. The branch's state keeps those twenty
times, each written as the host that runs the queue sees the pool's job
start. Where there are an even number of them, the lower of the two
middle times counts.

A gate that trusts the pool's signer, and a signer of your hosts that
may claim no system, sends the pool every run. Your hosts may run the
branch's queue, since the gate trusts their signer, and take none of its
runs.
That is how a branch runs every check on a CodeBuild fleet.

A run the pool can't take either, with no runner named for its system,
waits for a host. When the branch's `timeout` passes with nothing able
to take it, the combination is not passed: no one is blamed, and the
combination is formed again.

sluice claims the run, writes the claim in the branch's state, and then
starts the pool's job, under the claim, `pool/github/12-4f2c9e1b7a30`. The next round
starts a claim written and not started, and never starts one twice.
The host that runs the queue reads the run as running from the job's
own start, and its time limit counts from there.
A job that ends with nothing recorded is a claim that lapsed: its checks
run again in a run of their own.

### A run the pool couldn't start

A run whose tests never began on the pool's machine is the queue's own
fault. Its checkout couldn't be equipped, for one, or the forge refused
the job. No submission is blamed, and the run counts toward no runs in
a row. `sluice status <branch>` names the pool, the system, the step
that failed and its words:

```
could not start: 5 runs of main on pool/forge (linux-x64) since 2026-12-23T12:37:10Z, its equip failing, so nobody is blamed and its submissions wait to be tried again at 2026-12-23T13:20:00Z: proto install: could not be run: No such file or directory
```

The pool then waits before it gets a run of that branch on that system
again: one minute after the first failure, and twice as long after each
further one in a row, up to thirty minutes. While it waits:

- The next pool in the policy's order that may take the run gets it, and
  so does a host that may take it.
- Runs on another system and runs of another branch go on.
- The run stays open, however long the wait, past the branch's `timeout`
  too.

A change of the branch's first combination ends the wait at once: its
first submission withdrawn, or a landing. The fault itself stands until
a job of the pool on that system starts its run, whatever the run comes
to. A host that couldn't start a run waits in the same way.

The run job hands over two files that say this, in the directory
`sluice job run --out` names:

- `why` says why the run has no report, as `could not start: proto
  install: could not be run`.
- `step` names the step that failed, on one line: `equip`, `runner`,
  `executor`, `checkout`, `room`, `setup` or `start`. With no `step`, or
  another word in it, sluice reads `start`.

`setup` is a setup of the machine that couldn't be installed, or one the
tree under test names that sluice can't read. That can be an older sluice
in the job, which refuses a setup that the host running the queue knows:
the fault then gives the version that refused it. The step that installs a
setup writes both files itself, since `sluice job run` never ran. A job that leaves no report and no `why` is a claim that lapsed,
and counts toward the runs in a row.

## A pool of your own hosts

A pool can also be some of your own hosts, such as a Mac set aside for
checks beside the Mac your agents work on. Both run the same system, so
any run of it could go to either. Name the one as a pool, by the signer it
signs as, and keep the checks you choose to it:

```toml
[signers.studio]
ssh = "studio ssh-ed25519 AAAAC3NzaC1lZDI1NTE5AAAA..."
systems = ["macos-arm64"]

[pools.studio]
hosts = {}
signer = "studio"

[runs_on]
"control-plane:test-*" = ["studio"]
```

Name `studio` in the branch's `trust` too, or no result of the pool
counts. Give the pool a signer of its own: every host that signs as it is
one of the pool's machines.

sluice starts no job for a pool of hosts. The Mac runs `sluice host` as
any host does and takes the runs itself. A check kept to the pool waits
for a machine of it with room, even while another host is idle, the one
that runs the branch's queue among them. When the branch's `timeout`
passes with no machine of the pool there, the combination is not passed:
no one is blamed, and the combination is formed again.

A check may also list a pool that starts jobs, as
`["studio", "github"]` does. It goes to `github` once `studio` has been
full for `github`'s usual start, or at once where no machine of `studio`
is there.

Checks you keep nowhere still run on either Mac. `sluice exec` on the
agents' Mac leaves out what is kept to the other, and says so.
[`hosts`](/reference/configuration/#hosts-a-pool-of-your-own-hosts) gives
every key.

## GitHub Actions

In a working copy of the branch the workflow runs from, such as `main`,
with a sluice of any version:

```console
$ sluice init actions
.github/workflows/sluice.yml: written
.github/workflows/sluice-pr.yml: written
.config/sluice.toml: [signers.github] and [pools.github] appended; a branch's `systems` names the systems its runs need, and `trust` names github
.config/sluice.toml: [pools.github] names setup = "proto", for the tools .prototools pins

Then, on GitHub:
  - give sluice's app the permission to run workflows: Actions, read and write
  - land these files on main, where the workflow runs from
```

It appends two tables to the policy, leaving your own lines as they
were:

```toml
[signers.github]
github = { workflow = ".github/workflows/sluice.yml", ref = "refs/heads/main" }

[pools.github]
github = { workflow = ".github/workflows/sluice.yml" }
signer = "github"
runners = { linux-x64 = "ubuntu-24.04", macos-arm64 = "macos-15" }
setup = "proto"
```

The signer is the workflow itself, at the branch it runs from: a result
counts only when that workflow on that branch signed it. The pool names
the runner GitHub gives each system, and the
[setup](/reference/configuration/#setup-the-tools-on-a-pools-machine)
its machines install: `proto` where the repository's root holds
`.prototools`, and none where it doesn't, so the checks run in the
job's own environment. Add `github` to the `trust` of each branch whose
runs it may take, and name in its `systems` the systems its runs need.

A policy that already names a pool on GitHub, under any name, keeps it,
and `sluice init actions` writes only the workflows. Where that pool
names no setup and the root holds `.prototools`, it says that the pool's
checks run in the job's own environment until the pool names
`setup = "proto"`.

Then do what it printed on GitHub. In the app's settings, give it
**Actions: Read and write**, so sluice can start the workflow, and land
the files on the branch the workflow runs from. The workflows hold no
key of the app's, so there is no secret and no environment to make.

`sluice forge check main` reads all of it back:

```console
$ sluice forge check main
...
ok      the signer github verifies .github/workflows/sluice.yml at refs/heads/main
ok      .github/workflows/sluice.yml on main is as sluice init actions writes it
ok      the app may run acme/widgets's workflows
```

Each workflow run uses the repository's Actions minutes, and a macOS
runner uses them faster than a Linux one, so keep the hosts you have
and let the pool take what they can't.

### What a workflow run does

Each job of the two workflows is one step of sluice's own action,
`boomdrivedev/sluice-action`. The workflows name its major version,
`v1`, and no release of sluice's: each release of the action names the
release of sluice it installs, and checks its digest. A sluice of any
version writes them, and the pool runs the sluice its action's release
names. `sluice.yml` holds two jobs:

```yaml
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

- **checks**, on the system's runner. The action installs sluice, then
  the setup that the tree under test names for the pool, which
  [`sluice job setup`](/reference/commands/#sluice-job) reads
  from the combination. Before any check starts, the job asks the
  task runner for the combination's own list of tasks, and starts none
  where a gate of its policy requires a check no task gives. It hands
  over what it read, and the host that runs the queue reads that
  combination too before it blames a submission. Otherwise it starts the
  claimed run as a host would, with that setup in place of
  `[tests] toolchain`, so the job installs no Nix unless the tree names
  `nix` or `devenv`, and keeps the run's report. It keeps the checkout
  the checks ran in for
  [your own steps](#your-own-steps-after-the-checks); the action's last
  step releases it after them, whatever they came to, and hands the
  report over. The job reads the repository and nothing else: it holds
  no key, no identity and no secret of sluice's, so nothing the
  combination's checks do can sign anything.
- **sign**, after it, whatever it came to. It runs none of the
  combination's code. It keeps only the results whose keys the
  combination's tree bears out, signs them with the workflow's own
  identity through GitHub's attestations, and leaves them on the
  workflow run. It holds no key of the app's and names no environment.

The host that runs the branch's queue reads the tree's setup before it
starts the workflow. Where the tree names a
[setup sluice does not know](/reference/configuration/#setup-the-tools-on-a-pools-machine),
or no pool of that name, no job starts: the combination fails the
settings check, and the submission that made it so is blamed. For a check
asked for at a landed revision it's a
[run the pool couldn't start](#a-run-the-pool-couldnt-start) instead, at
the step `setup`, and the host reads the tree again only once the pool's
wait is over.

That host records the run. Once the workflow run
has completed and its sign job is done, the host downloads what the two
jobs left on it, checks the signed result against the pool's signer,
and writes the run's end, before the branch's next round reads it. A
signed result that doesn't verify ends the run with no outcome, saying
why.

A signed result is checked on every host that reads it against the
roots sluice carries, with nothing fetched, by the workflow and the
branch the signer names. A result signed by any other workflow, or by
this one on another branch, counts for nothing.

On a runner GitHub hosts, the machine is made for this one run and is
gone after it, so the machine itself holds the policy's
[`sandbox`](/reference/configuration/#executor-what-the-tests-may-touch).
sluice's action passes `--own-machine` to `sluice job run` and
`sluice job release` there, where `RUNNER_ENVIRONMENT` is
`github-hosted`, and the checks and the
checkout's release command run under the open executor. Their results
are recorded under the open executor's grant, so they're never weighed
with a host's sandboxed results. The machine holds the policy's
`network = "denied"` or `"localhost"` the same way: it holds no identity
and no secret, nothing the checks reach outlives the run, and their
results count only once the sign job signs them. So the checks run with
the network open and aren't told they're offline, and a check that
needs the network passes there where a host would keep it off. A policy
that names a memory limit is refused before anything runs, since the
open executor can't hold it. A self-hosted runner can run job
after job, and a [CodeBuild fleet](#a-codebuild-fleet)'s instance runs
build after build, so a run on either keeps the executor the policy
names. The action saves no cache, so no run restores what an earlier
one saved.

### What sluice needs of the workflow

Each submission can change the workflow file, so sluice reads it in
every combination before it starts a run, and refuses the submission
that leaves a file it can't start a run in. The workflow each pool names
must:

- be in the tree, and be YAML;
- take the inputs sluice sends, and require no other;
- name the claim in its `run-name`, by which sluice finds the run;
- run `boomdrivedev/sluice-action` as a step of a job;
- keep the sign job's name.

Where a pool names `sluice.yml`, both `sluice.yml` and `sluice-pr.yml`
must also be what `sluice init actions` writes from the policy in the
same tree. Two things in them stay yours: your own steps between the two
`# sluice:` lines, and `packages: write` in the `checks` job. sluice
refuses any other difference, naming its line number, what your file
holds there and what sluice writes:

```text
.github/workflows/sluice.yml line 51: it holds "runs-on: ours", where sluice writes "runs-on: ubuntu-latest"; sluice init actions --force writes it again and keeps your own steps (sluice-runs-in-a-workflow-by-its-own-action)
```

A change to the pool's `runners` or `action` changes what sluice writes,
so run `sluice init actions --force` in the same work. A new version of
sluice may write the files differently too. sluice then refuses each
submission until one of them brings the files as
`sluice init actions --force` writes them.

With no pool that names `sluice.yml`, sluice holds a file of either name
to the same form only when it names sluice's action.

### No workflow runs a check of its own

A check runs in the gate, on your hosts or in a pool, and never by a
step of a workflow. sluice reads each `.yml` and `.yaml` file in
`.github/workflows`, and refuses a submission that leaves one it can't
read as YAML, or one with a step that runs a check. The refusal names
the job, the step and the command. Your own steps between the
`# sluice:` lines count too. Move such a check to a task that the
branch's [`require`](/reference/configuration/#require) names, and take
its step out of the workflow. To run it on a system your hosts don't
have, name that system for it and let a pool take it.

With the moon runner, any task that a step starts counts as a check.
With the command runner, the policy's own `command` does. sluice also
knows these commands and actions:

| tool | runs a check with |
|---|---|
| `moon` | `run`, `r`, `check`, `c`, `ci`, `exec`, `x` |
| `sluice` | `exec`, `job run` |
| `cargo` | `test`, `nextest`, `clippy`, `fmt`, `check`, `deny` |
| `npm`, `pnpm`, `yarn`, `bun` | `test`, `run test`, `run lint`, `run check`, `run typecheck`, `run format` |
| `go` | `test`, `vet` |
| `playwright` | `test` |
| `pre-commit` | `run` |
| `openspec` | `validate` |
| `nix` | `flake check` |
| `convco` | `check` |
| `vitest`, `jest`, `pytest`, `tox`, `eslint`, `prettier`, `biome`, `ruff`, `mypy`, `golangci-lint`, `shellcheck`, `actionlint`, `treefmt`, `commitlint` | any words |
| `pre-commit/action`, `golangci/golangci-lint-action`, `wagoid/commitlint-github-action`, `EmbarkStudios/cargo-deny-action`, `super-linter/super-linter` | the action itself |

The list doesn't prove that no workflow runs a check. A check behind a
script of yours, an action of your own or a workflow of another
repository passes unseen. A step that builds a package, such as
`nix build`, is no check.

### Your own steps after the checks

The `checks` job leaves room for steps of your own after the checks,
such as pushing what the checks built to a shared cache. Write them
between its two `# sluice:` lines, after the action's step:

```yaml
      - uses: boomdrivedev/sluice-action@v1
        id: sluice
      # sluice: your own steps, after the checks, in $SLUICE_CHECKOUT
      - name: Push what the checks built
        if: ${{ !cancelled() && env.SLUICE_CHECKOUT != '' }}
        working-directory: ${{ env.SLUICE_CHECKOUT }}
        run: ./scripts/push-cache
        env:
          CACHE_KEY: ${{ secrets.CACHE_WRITE_KEY }}
      # sluice: end of your own steps
```

They run in the checkout the checks ran in, which the action names as
`SLUICE_CHECKOUT` and as its output `checkout`:
`${{ env.SLUICE_CHECKOUT }}` or `${{ steps.sluice.outputs.checkout }}`
as a step's `working-directory`, or `cd "$SLUICE_CHECKOUT"` in its
`run`. The checkout still holds what the checks wrote. The action
releases it after your steps, whatever they came to. A step with no
`if:` runs after any run that kept its report, whether its checks
passed or failed; `if: ${{ !cancelled() }}` runs it even where the run
kept none.

Your steps hold the credential you give them, never one of sluice's:

- **A secret of the repository's**, `${{ secrets.NAME }}`, allowed to
  write your store's cache and nothing else.
- **For a store on GitHub's registry**, the job's own token, given
  `packages: write` directly below `contents: read` in the
  `checks` job's `permissions`:

  ```yaml
      permissions:
        contents: read
        packages: write
  ```

  The token reaches the checks too, so keep the repository's other
  packages out of its Actions access in each package's settings. No
  other permission, environment or identity token belongs in the
  `checks` job.

A pull request from a fork gets no secrets and a token that only reads,
so its `checks` job's steps push nothing. `sluice-pr.yml`'s `checks`
job leaves the same room as `sluice.yml`'s.

`sluice init actions` reads a workflow that differs only between those
lines, and in that `packages: write`, as it writes it, and
`sluice init actions --force` keeps them when it writes a newer
release's workflow. A line between them that would reach past the
`checks` job's steps, such as `environment:` at the job's own
indentation, is refused, by `sluice init actions` with `--force` or not
and by `sluice forge check`, which names that line of the workflow.

An earlier sluice wrote each workflow's run job as `run`, with steps
that install Nix and sluice and run sluice's commands. Over such a
workflow, `sluice init actions --force` writes the jobs above, and
carries the steps between the run job's `# sluice:` lines, and its
`packages: write`, into `checks`. A step you added outside those lines
is written over: move it between them first. A carried step that needs
a tool the job no longer installs, such as Nix, is yours to change.

### Pull requests

`sluice-pr.yml` runs each pull request's head on each of the pool's
systems, with no secret and no identity. Its `checks` job runs once for
each system on its runner, its one step the same action, naming the
system:

```yaml
      - uses: boomdrivedev/sluice-action@v1
        id: sluice
        with:
          system: ${{ matrix.system }}
```

Each run holds only the required checks that may run in the pool and
that the gate asks of its system: one that `systems_for` keeps to
`linux-arm64` is not in the run on `linux-x64`.

When the `sluice-pr` run ends, `sluice.yml`'s sign job signs what each
system's run bears out, as it signs a claimed run. A combination that
holds the same work reads them by key: a check whose key passed on the
head runs nothing again. A pull request that edits `sluice.yml` runs
its own copy of the workflow, from its own branch, so nothing it signs
counts.

A `pull_requests.checks` entry names checks other systems post. One
that names `sluice`, or one of sluice's own checks of a task, is
refused: a head's runs already count by key.

## A CodeBuild fleet

A CodeBuild pool runs on reserved-capacity fleets in your own AWS
account: instances kept warm, one fleet for each Linux system, `linux-x64`
and `linux-arm64`. A warm instance keeps the image layers and the
toolchain's store between builds, so a run starts without pulling them
again.

### Write the stack

The stack's builds download the release of the sluice that wrote its
template, and write its version to `sluice.version` beside the binaries
they unpack, so the pool's sluice has the version they pin.
`sluice init codebuild` and `sluice pool check` need a sluice installed
from a release, whose package names its version. A sluice built from
source, or installed from the flake alone, has no version: each writes
and reads nothing, and exits `2`:

```console
$ sluice init codebuild
sluice init codebuild needs a sluice installed from a release: this sluice's package names no version (revision 8d41b7c0e5a2f3d9b6c1e4a7f0d3b8c2e5f1a9d4)
```

In a working copy of the branch, write the stack's template:

```console
$ sluice init codebuild
.config/sluice-codebuild.yml: written, a fleet and a run project for linux-x64

Then, in AWS:
  - deploy it, as `sluice` or a name of your own:
    aws cloudformation deploy --template-file .config/sluice-codebuild.yml --stack-name sluice --capabilities CAPABILITY_IAM --parameter-overrides StartPrincipal=<the ARN the hosts that may run the branch's queue reach AWS as> AppId=<sluice's app id> MaxCapacity=<the branch's parallel> RunPolicies=<the ARNs of the managed policies your own commands after the checks need, comma-separated, or nothing>
  - fill the secret sluice-app-key with the app's private key:
    aws secretsmanager put-secret-value --secret-id sluice-app-key --secret-string file://<the app's key>
  - name the profile that assumes the stack's start role as [aws] profile on each host that may run the branch's queue
  - then `sluice init codebuild --stack sluice`, which names the pool in .config/sluice.toml
```

It writes a fleet and a run project for each system the policy's
`[systems]` names that CodeBuild runs on Linux, or for those
`--systems` names, and says which systems it leaves out. A template
that differs from what sluice writes is left as it is, with how it
differs, unless `--force`.

The template holds:

- each system's **fleet**, its base and maximum instances parameters,
  queuing a run past the maximum;
- each system's **run project** on its fleet, with no source and its
  buildspec inline;
- the **sign project**, on demand, in a small container;
- the **bucket** a run build hands its report to the sign build in;
- the **key** in AWS KMS, `ECC_NIST_P256` for signing, aliased
  `alias/<stack>-sign`, which only the sign build's role may sign with;
- the **secret** for the app's private key, empty until you fill it;
- the **rule** that starts the sign build when a run build ends;
- the **start role**, which the hosts that may run the branch's queue
  assume to start run builds.

### Deploy it

Deploy the template with the command it printed. `StartPrincipal` is
the ARN the hosts that may run the branch's queue reach AWS as, which
may assume the start role. `AppId` is sluice's app's id. `MaxCapacity` is the most
instances a fleet grows to, and `BaseCapacity` the instances it keeps
warm. `RunPolicies` names the managed policies your [own
commands](#your-own-commands-after-the-checks) need, none by default.
Fill the secret with the app's private key.

On each host that may run the branch's queue, name the AWS profile that
assumes the start role in the host's settings:

```toml
[aws]
profile = "sluice-start"
```

Every call sluice makes to the fleet uses that profile, whatever profile
the command that started sluice names. With no `[aws]`, sluice finds
credentials as the AWS tools do.

### Name the pool

Then name the pool in the policy, from the stack you deployed:

```console
$ sluice init codebuild --stack sluice --region us-east-1
.config/sluice.toml: [signers.codebuild], naming the key arn:aws:kms:us-east-1:111122223333:key/1234abcd-12ab-34cd-56ef-1234567890ab, and [pools.codebuild] appended; a branch's `trust` names codebuild and the signer the hosts that may run its queue sign as, its `systems` naming theirs where agents run their checks on them, or `systems = []` where they only run its queue, and the branch's `systems` the systems its runs need
```

It reads the stack's key with your own AWS credentials, `--profile`
where you name one, and appends two tables, leaving your own lines as
they were:

```toml
[signers.codebuild]
kms = { key = "arn:aws:kms:us-east-1:111122223333:key/1234abcd-12ab-34cd-56ef-1234567890ab", public = "MFkwEwYHKoZIzj0CAQYIKoZIzj0DAQcDQgAE..." }
systems = ["linux-x64"]

[pools.codebuild]
codebuild = { region = "us-east-1", sign = "sluice-sign" }
signer = "codebuild"
runners = { linux-x64 = "sluice-run-linux-x64" }
```

The signer is the key, by its ARN, and its public half, which every host
verifies a result with, asking AWS nothing. The pool names the stack's
region, its sign project and the run project for each system.

### Test side by side

A host of yours runs the branch's queue: its rounds, and the start of
each run on the fleet. A host runs the queue of a branch held on its
remote only when it signs as a signer the branch's gate trusts. A
branch whose `trust` names only the pool's signer has no host to run
its queue, and nothing happens. Name the signers your hosts sign as,
and trust them beside `codebuild`:

```toml
[signers.box]
ssh = ".config/sluice.boxes"       # hosts that only run the queue
systems = []                       # it may claim no run

[signers.sessions]
ssh = ".config/sluice.sessions"    # hosts where agents run their checks
systems = ["linux-x64"]            # the system those hosts are

[branches.main]
remote = "origin"
trust = ["box", "sessions", "codebuild"]
systems = ["linux-x64"]
batch = false
parallel = 8
```

A signer whose `systems` is empty claims no run and counts for no
result, whatever the run's system. So a host signing as `box` takes
none of the branch's runs, whatever executors it has.

A host where agents run their checks signs as a signer that names its
system, here `sessions`, so the gate counts each pass it signs. The
host that runs the queue gives such a host runs first, and the fleet
takes only the runs no such host has room for. `sluice exec` refuses an
agent's checks on a host signing as a signer with `systems = []`, since
the gate would count none of their passes.

A host can't sign as `codebuild`: its one key is the key in AWS KMS.

A fleet runs as many runs at once as it has instances, so test each
combination side by side at the fleet's size. `batch = false` tests each
combination as it forms, rather than waiting to test the deepest, and
`parallel` at the fleet's maximum keeps every instance busy. See
[Parallel and batch](/guides/parallel-and-batch/).

`sluice pool check main` reads the pool back from AWS:

```console
$ sluice pool check main
ok      main's queue is run by a host signing as box or sessions
ok      [pools.codebuild] is reached in us-east-1 as arn:aws:sts::111122223333:assumed-role/sluice-start/host-a
ok      sluice-run-linux-x64 runs linux-x64 on the reserved-capacity fleet sluice-linux-x64, LINUX_EC2
ok      sluice-run-linux-x64's buildspec is as sluice 1.2.3 writes it, cloning acme/widgets
ok      sluice-run-linux-x64 may take 90 minutes, longer than the branch's timeout of 45
ok      sluice-sign's buildspec is as sluice 1.2.3 writes it
ok      the key arn:aws:kms:us-east-1:111122223333:key/1234abcd-12ab-34cd-56ef-1234567890ab is ECC_NIST_P256, SIGN_VERIFY, and its public half is the one [signers.codebuild] lists
```

It fails naming each that does not hold, a branch whose trust names no
signer a host signs as among them. Where the branch doesn't test side by
side at the fleet's size, it says so, failing nothing. Land the
policy, and the next round starts the first run on the fleet.

### What a run does

A run is two builds:

- **The run build**, on the system's fleet. The host that runs the
  queue starts it with the claim, the branch, the combination, the
  system and a token of sluice's app that reads the repository for an
  hour, and nothing else. The start role it assumes may change nothing
  the build runs. It clones the
  repository, starts the claimed run as a host would, and keeps its
  report. It keeps the checkout the checks ran in for [your own
  commands](#your-own-commands-after-the-checks), releases it after
  them, whatever they came to, and hands its report over as a zip. It
  holds no key and no secret.
- **The sign build**, which the rule starts when the run build ends,
  whatever it came to, unless someone stopped it. It runs none of the
  combination's code. It keeps the run build's report only where its
  SHA-256 is the one CodeBuild recorded as the run build uploaded it.
  It keeps only the results whose keys the combination's tree bears
  out, signs them with the key, and writes the run ended in the
  branch's state.

A run build someone stopped starts no sign build: the host that runs
the queue ends its run with no outcome, saying the build was stopped. So does a run build no
sign build took within the host's `[peers] alive`, naming the rule.

An instance runs one build at a time. A build releases its checkout,
and everything the run started in it, before it ends. A build CodeBuild
stopped may end before that, so each run build starts by ending every
container the instance runs and removing sluice's scratch and state, and
the file naming a checkout it kept, an earlier build left. Images stay, as the instance's caches do.
So does the sluice an earlier build installed: a run build downloads the
release again only where the `sluice.version` beside it is missing, or
names a version other than the one the stack pins. The runs
an instance takes in turn share it, so a run's result claims no
confinement.

### Your own commands after the checks

Each run project's buildspec, in `.config/sluice-codebuild.yml`, leaves
room among its `post_build` commands for commands of your own after the
checks, such as pushing what the checks built to a shared cache. Write
them between its two `# sluice:` lines, at their indentation:

```yaml
                # sluice: your own commands, after the checks, in $SLUICE_CHECKOUT
                - |
                  if [ -n "${SLUICE_CHECKOUT:-}" ]; then
                    cd "$SLUICE_CHECKOUT"
                    ./scripts/push-cache
                  fi
                # sluice: end of your own commands
```

They run in the checkout the checks ran in, `cd "$SLUICE_CHECKOUT"`,
which still holds what the checks wrote. CodeBuild runs `post_build`
whatever the checks came to, so your commands run whether they passed
or failed; `$CODEBUILD_BUILD_SUCCEEDING` is `0` where a command before
them failed, a run that kept no report among them. The build releases the checkout in its `post_build` phase's
`finally` block, after your commands, whatever they came to. Then
deploy the stack again.

Your commands hold the run build's role, never sluice's keys. Give it a
managed policy of your own as `RunPolicies` when you deploy, allowing
writes to your store's cache and nothing else. The role's own policy
denies itself the signing key, the app's key, every CodeBuild action
and every IAM action, which no policy you give it can lift. GitHub
gives no token that writes one repository's packages alone outside
Actions, so a store on GitHub's registry is for the GitHub Actions
pool.

`sluice init codebuild` reads a template that differs only between
those lines as it writes it, and `sluice init codebuild --force` keeps
each run project's commands for the same system when it writes a newer
release's template, saying which it drops for a system it no longer
writes. A command you added after `sluice job run` before this room
existed would be written over: move it between the lines first. A line
between them that would reach past the `post_build` commands, such as
`artifacts:` at the buildspec's top level, is refused, by
`sluice init codebuild` with `--force` or not and by
`sluice pool check`, which names the run project and that line of the
buildspec.

### What it costs

Instances bill while they run, each for an hour at least, whether or not
a run is on them. Size the fleet's base capacity from the first runs' times
and how long they waited, and its maximum from the branch's `parallel`.
The sign builds run on demand, for a minute or two each.

## With every host off

A pool takes runs; it doesn't run the queue. A round runs on the host
of yours that runs the branch's queue, so with every host off a
submission waits.
Rounds run as a job of their own are [designed, not built](/roadmap/).
