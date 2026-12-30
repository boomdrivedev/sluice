---
title: Running checks on a pool
description: "Let a pool take the runs no host of yours has room for, or a system none of them runs: GitHub Actions or AWS CodeBuild, a run's checks in one job and its signature in another."
sidebar:
  order: 8
---

With [several hosts sharing a queue](/guides/executors-and-systems/),
a run waits until a host of its system has room. A pool takes the runs
no host takes: a burst your hosts can't keep up with, or a system none
of them runs. sluice starts one job on the pool for each such run, and
the pool's own signer signs its results, so they count as a host's do.

Two pools start jobs. On **GitHub Actions** each run is one workflow
run, signed by the workflow's own identity. It suits a few runs a day, or
a system such as macOS that none of your hosts runs. On
[**AWS CodeBuild**](#aws-codebuild) each run is a build in your own AWS
account, signed by a key that stays there. A pool can also be
[some of your own hosts](#a-pool-of-your-own-hosts), which starts nothing.

GitHub Actions needs sluice's [GitHub App](/guides/github-app/) set up
for the branch, and a policy with `[signers]`.

## When a pool takes a run

A pool takes a run only when no host could take it now. None of its
system has room, or none of its system is there at all, or no host
signs as a signer the branch's `trust` names. A host that may take the
run and has room takes it first. A pool's runs hold no part of any
host's allocation.

A host has room for a run where the run's cost fits what its allocation
leaves free, in cores and in memory, by what the host last
said over its connection to the drive's store. The run's cost on that host is what the policy's
[`[costs]`](/reference/configuration/#costs-what-a-check-costs-a-host)
declares for its checks, or the host's even share where a check declares
none. So a host with four cores free has room for a run of format
checks and none for a release build of eight.

While a host that could take the run is full, the run waits before it
goes to a pool, for the pool's usual start: the time its jobs took to
start. A host that frees within that time takes the run, and no job
starts. A
host that stays full leaves the run to the pool at the first round past
it. The wait counts from the last round that found room for the run, or
else from the first round that saw it open, on the clock of the host
that leads the branch. That host keeps the count in memory, so a host
that takes the lead counts afresh from its own first round.
A run that no host of its system could take, or bound for a pool with
no usual start yet, goes to the pool at once.

A take that sluice made to bring a branch up to date with
[the branch it follows](/reference/configuration/#follow_base), and that
nobody waits for, stays with your hosts. While a host that can run it is
connected, it waits for that host's room, however long, and no job
starts for it. Once somebody submits work to its branch, its run goes to
a pool as any other does.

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
last twenty runs on the branch. The branch's record keeps those twenty
times, each written as the host that leads the branch sees the pool's job
start. Where there are an even number of them, the lower of the two
middle times counts.

A gate that trusts the pool's signer, and a signer of your hosts with
`systems = []`, sends the pool every run. Your hosts may lead the branch,
since the gate trusts their signer, and take none of its runs. A host
where agents run their checks signs as a signer that names its system, or
`sluice exec` refuses its checks. The pool then takes only the runs that
no such host has room for:

```toml
[signers.box]
ssh = ".config/sluice.boxes"       # hosts that only run the queue
systems = []                       # it may claim no run

[signers.sessions]
ssh = ".config/sluice.sessions"    # hosts where agents run their checks
systems = ["linux-x64"]            # the system those hosts are

[branches.main]
remote = "origin"
trust = ["box", "sessions", "github"]
systems = ["linux-x64"]
```

`sluice pool check main` says whether a host may run the branch's queue,
and lists its pools ([`sluice pool
check`](/reference/commands/#sluice-pool-check)).

A run the pool can't take either, with no runner named for its system,
waits for a host. When the branch's `timeout` passes with nothing able
to take it, the combination is not passed: no one is blamed, and the
combination is formed again.

sluice claims the run, writes the claim in the store, and then starts the
pool's job, under the claim, `pool/github/12-4f2c9e1b7a30`. The next round
starts a claim written and not started, and never starts one twice.
The host that runs the queue reads the run as running from the job's
own start, and its time limit counts from there.
A job that ends with no signed result is a claim that lapsed: its checks
run again in a run of their own.

### A run the pool couldn't start

A run whose tests never began on the pool's machine is the queue's own
fault. Its checkout couldn't be equipped, for one, or GitHub or AWS
refused the job. No submission is blamed, and the run counts toward no runs in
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

The step is `equip`, `runner`, `executor`, `checkout`, `room`, `setup` or
`start`. `setup` is a setup of the machine that couldn't be installed, or
one the tree under test names that sluice can't read. That can be an older
sluice in the job, which refuses a setup that the host leading the branch
knows: the fault then gives the version that refused it. The sign job
signs such a run too, so the host reads why it could not start. A job that
leaves nothing is a claim that lapsed, and counts toward the runs in a
row.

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
.config/sluice.toml: [pools.github] names setup = ["proto"], for the tools .prototools pins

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
setup = ["proto"]
```

Each workflow run keeps its own signed result, as the artifact
`sluice-signed`, and the host that leads the branch reads it from there with
sluice's app, which needs Actions, read and write.

The signer is the workflow itself, at the branch it runs from: a result
counts only when that workflow on that branch signed it. The pool names
the runner GitHub gives each system. Add a new runner on the default
branch first: the sign job reads the policy there, and signs nothing for a
runner that it doesn't name. The pool also names the
[setup](/reference/configuration/#setup-the-tools-on-a-pools-machine)
its machines install: `proto` where the repository's root holds
`.prototools`, and none where it doesn't, so the checks run in the
job's own environment. Add `github` to the `trust` of each branch whose
runs it may take, and name in its `systems` the systems its runs need.

A policy that already names a pool on GitHub, under any name, keeps it,
and `sluice init actions` writes only the workflows. Where that pool
names no setup and the root holds `.prototools`, it says that the pool's
checks run in the job's own environment until the pool names
`setup = ["proto"]`.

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
    runs-on: ${{ inputs.runner }}
    permissions:
      contents: read
    steps:
      - uses: boomdrivedev/sluice-action@v3
        id: sluice
      # sluice: your own steps, after the checks, in $SLUICE_CHECKOUT
      # sluice: end of your own steps
  sign:
    needs: checks
    runs-on: ubuntu-latest
    permissions:
      actions: read
      contents: read
      id-token: write
      packages: write
    steps:
      - uses: boomdrivedev/sluice-action/sign@v3
```

- **checks**, on the system's runner. The action installs sluice, then
  the setup that the tree under test names for the pool, which
  [`sluice job setup`](/reference/commands/#sluice-job) reads
  from the combination. The job is given its whole run as it is started,
  and reads and writes no record of the branch. Before any check starts, the job asks the
  task runner for the combination's own list of tasks, and starts none
  where a gate of its policy requires a check no task gives. It hands
  over what it read, and the host that runs the queue reads that
  combination too before it blames a submission. Otherwise it starts the
  claimed run as a host would, with that setup in place of
  `[tests] toolchain`, so the job installs no Nix unless the tree names
  `nix` or `devenv`, and hands the run's report over. It keeps the checkout
  the checks ran in for
  [your own steps](#your-own-steps-after-the-checks); the action's last
  step releases it after them, whatever they came to. The job reads the repository and nothing else: it holds
  no key, no identity and no secret of sluice's, so nothing the
  combination's checks do can sign anything.
- **sign**, after it, once every step of the checks job succeeded. A check
  that failed is a result, and fails no step. It runs none of the
  combination's code. It keeps only the results whose keys the
  combination's tree bears out, and signs them with the workflow's own
  identity. Then it pushes the files of the passed checks, with the signed
  result beside them, where
  [`[cache]`](/reference/configuration/#cache-the-push-of-a-runs-files)
  names a push at the commit the workflow runs from. Only once that push
  ends well does it leave the signed result as the run's artifact
  `sluice-signed`. It holds no key of the app's and names no environment.

The host that runs the branch's queue reads the tree's setup before it
starts the workflow. Where the tree names a
[setup sluice does not know](/reference/configuration/#setup-the-tools-on-a-pools-machine),
or no pool of that name, no job starts: the combination fails the
settings check, and the submission that made it so is blamed. For a check
asked for at a landed revision it's a
[run the pool couldn't start](#a-run-the-pool-couldnt-start) instead, at
the step `setup`, and the host reads the tree again only once the pool's
wait is over.

That host records the run. Once the workflow run has ended, it takes the
signed result from the run's artifact, checks it against the pool's signer
and against the run it started, and writes it whole with the run's end in the
store. A signed result that doesn't verify ends the run with no outcome,
saying why. A landing checks the same result again from the store alone.

A host that is given no app for GitHub cannot ask the pool. While such a host
leads the branch, it starts no job there, and `sluice status` says why. A run
that only the pool can take waits.

Where GitHub gives no result, `sluice status` says so with GitHub's words. A
result that is gone, also a minute later, loses the run, and its checks run
again. Where sluice's app may not read it, the run waits until the app has the
right, or until you withdraw the work. Where GitHub gives no answer, the host
waits.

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
after job, so a run on one keeps the executor the policy names. The action saves no cache, so no run restores what an earlier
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
same tree. One thing in them stays yours: your own steps between the two
`# sluice:` lines. The `checks` job runs the combination's code, so sluice
refuses `packages: write` and `id-token: write` there.

sluice refuses a submission for either file only when the submission
changes that file, or changes the settings it's written from, and the
file then isn't what sluice writes. The refusal gives its line number, what
your file holds there, what sluice writes, and the version of the sluice
that judged it:

```text
.github/workflows/sluice.yml line 51: it holds "runs-on: ours", where sluice writes "runs-on: ubuntu-latest"; sluice init actions --force writes it again and keeps your own steps (judged by sluice 0.138.0) (sluice-runs-in-a-workflow-by-its-own-action)
```

A change to the pool's `runners` or `action` changes what sluice writes,
so run `sluice init actions --force` in the same work.

A new version of sluice may write the files differently too. sluice
leaves the older files alone: a submission that keeps them as the branch
holds them lands, and so does one that brings them from the branch that
yours [follows](/reference/configuration/#follow_base). So your hosts can
take a newer sluice one at a time. Run `sluice init actions --force`
once every host of the branch runs the newer sluice, since a host with an
older one refuses the new files.

It's the same for a workflow that a pool names and sluice can't start a
run in. When the branch already holds the file that way, a submission
that leaves it alone isn't blamed for it. One that changes the file and
still leaves it unusable is refused.

With no pool that names `sluice.yml`, sluice holds a file of either name
to the same form only when it names sluice's action.

sluice reads no other workflow of your repository, whatever it runs.

### Your own steps after the checks

The `checks` job leaves room for steps of your own after the checks,
such as pushing what the checks built to a shared cache. Write them
between its two `# sluice:` lines, after the action's step:

```yaml
      - uses: boomdrivedev/sluice-action@v3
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
kept none. A step of yours that fails fails the job: nothing of the run
is signed, and its checks run again.

Your steps hold the credential you give them, never one of sluice's: a
secret of the repository's, `${{ secrets.NAME }}`, allowed to write your
store's cache and nothing else. No other permission, environment or
identity token belongs in the `checks` job. To push what passed checks
built with the sign job's `packages: write`, name the push in
[`[cache]`](/reference/configuration/#cache-the-push-of-a-runs-files)
instead: no code of the combination runs beside that credential.

A pull request from a fork gets no secrets and a token that only reads,
so its `checks` job's steps push nothing. `sluice-pr.yml`'s `checks`
job leaves the same room as `sluice.yml`'s.

`sluice init actions` reads a workflow that differs only between those
lines as it writes it, and
`sluice init actions --force` keeps them when it writes a newer
release's workflow. A line between them that would reach past the
`checks` job's steps, such as `environment:` at the job's own
indentation, is refused, by `sluice init actions` with `--force` or not
and by `sluice forge check`, which names that line of the workflow.

An earlier sluice wrote each workflow's run job as `run`, with steps
that install Nix and sluice and run sluice's commands. Over such a
workflow, `sluice init actions --force` writes the jobs above, and
carries the steps between the run job's `# sluice:` lines into `checks`. A step you added outside those lines
is written over: move it between them first. A carried step that needs
a tool the job no longer installs, such as Nix, is yours to change.

### Pull requests

`sluice-pr.yml` runs each pull request's head on each of the pool's
systems, with no secret and no identity. Its `checks` job runs once for
each system on its runner, its one step the same action, naming the
system:

```yaml
      - uses: boomdrivedev/sluice-action@v3
        id: sluice
        with:
          system: ${{ matrix.system }}
```

Each run holds only the required checks that may run in the pool and
that the gate asks of its system: one that `systems_for` keeps to
`linux-arm64` is not in the run on `linux-x64`. Where the branch asks
nothing of the pool on that system, the job says so in one line and ends
green. Nothing ran, so nothing counts as passed, and there is no checkout:
a step of your own there needs `if: ${{ env.SLUICE_CHECKOUT != '' }}`.

```console
sluice job run: main asks nothing of the pool github on linux-x64, so no check ran
```

Nothing of a pull request's own run is signed or recorded: the job shows
the result of each check. A combination that holds the head runs each
required check itself.

### When a job is red

Open the job and read the end of sluice's step. It names each check that
failed, with the last lines that the check printed:

```console
Why the run is red, by what each failed check printed last:
failed: web:test. The last 2 lines that it printed:
expected 3 items, found 2
1 test failed
```

You see up to 80 lines of each check. When many fail, they share 400 lines
evenly, and every one is named. On a claimed run a failed check doesn't turn
the job red, but its log ends the same way.

Anyone who can read the repository's jobs can read this log. sluice takes out
the secrets it knows and whatever looks like one, as it does in a pull
request's report. A path or a name that a check prints stays.

### Checks from other systems

A `pull_requests.checks` entry names checks other systems post. One
that names `sluice`, or one of sluice's own checks of a task, is
refused: sluice runs the required checks on the combination itself.

## AWS CodeBuild

Choose this pool when your checks must run in your own AWS account. It
serves repositories on github.com. Keep a repository on another forge to
your own computers.

1. Make a GitHub App for the pool, and install it on each repository that
   uses the pool. It is not the App that sluice pushes as.
2. Set the pool up in AWS, once for the account, from Boomdrive's template,
   with the App's id. Then put the App's key into the secret that the
   template's outputs name.
3. Name the profile that may start builds under
   [`[aws]`](/reference/configuration/#aws) on each host that
   leads a branch.
4. Land [the signer, the pool](/reference/configuration/#codebuild-a-pool-in-your-aws-account)
   and the branch's `trust` in `.config/sluice.toml`, as below. If your checks
   make files that a release takes, set `push = "timber push {folder}"` under
   `[cache]`. The pool runs no other push command.
5. Run `sluice pool check main`.

```toml
[signers.aws]
kms = "arn:aws:kms:us-west-2:111122223333:key/1234abcd-12ab-34cd-56ef-1234567890ab"
public = "MFkwEwYHKoZIzj0CAQYIKoZIzj0DAQcDQgAE..."

[pools.aws]
codebuild = { region = "us-west-2", pool = "acme-pool" }
signer = "aws"
runners = { linux-x64 = "linux-x64" }

[branches.main]
trust = ["sessions", "aws"]
```

Your default branch's policy must name the pool. The build that signs reads
it there, whatever branch the run is for.

A check in this pool gets the commit it tests and the one it is based on,
and no older history. `git diff main` and `git merge-base main HEAD` work. A
check that reads an older commit fails.

Each run costs one build for its checks and one for its signature, in CodeBuild's
minutes, on machines that your account pays for. The hosts take runs first. A
signature that fails is started again without its checks, three times at most.

What each build may reach:

- The build that runs your checks holds no key and no token of GitHub. It gets
  the two commits, and its role may write one file, with what the checks came
  to, and its log.
- The build that signs runs no file of your repository. It holds the pool's key
  and reads this one repository at GitHub, and it signs only for a commit that
  GitHub holds for the run.

[`sluice pool check`](/reference/commands/#sluice-pool-check) reads the pool's
projects in AWS and names each thing that differs from the policy.

| What you see | What to do |
|---|---|
| `this host names no [aws], so it starts no build on [pools.aws]` | Add `[aws]` to this host's settings. |
| `AWS refused the profile acme-builds: ...` | Sign in to AWS again as that profile. The run waits, and nobody is blamed. |
| `[pools.aws] reads repositories on github.com alone, and origin is on git.example.com` | Keep these checks to a host. |
| `pool/aws/12-4f2c9e1b7a30's build ended with no result; its log is at ...` | Read the log. The run opens again by itself. |
| `pool/aws/12-4f2c9e1b7a30 was not signed after 3 tries; the last log is at ...` | Read the log: it names what differed, such as the push command or a default branch that does not name the pool. Then run `sluice pool check main`. |

### Coming from an older sluice

A sluice older than the release that reads `codebuild` and `kms` refuses
the whole policy. Install the new sluice on every computer that submits to
the branch, leads it or runs its checks, start `sluice host` again on each,
and land the pool after that.

## With every host off

A pool takes runs; it doesn't run the queue. A round runs on the host
of yours that leads the branch, so with every host off a
submission waits.
Rounds run as a job of their own are [designed, not built](/roadmap/).
