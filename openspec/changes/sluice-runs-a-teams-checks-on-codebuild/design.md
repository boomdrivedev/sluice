# Design

## Context

sluice has two types of pool. A pool on GitHub starts a workflow run for
each run; its run job runs the checks, its sign job signs, and the host that
leads the branch reads the signed result from an artifact. A pool of hosts
starts nothing. `Checks` in `crates/sluice/src/profiles/checks.rs` holds one
`Launcher` for each kind of pool, and `docs/pool-hand-over.md` holds the form
of each document between the jobs.

The other half of a CodeBuild pool, what stands in AWS, is built apart in
boomdrivedev/boomdrive. The two meet at a seam that the drive's design states
on the page "A pool on AWS CodeBuild". This design holds the part of it that
sluice speaks, in D2 and D5 to D12, so that sluice builds from this change
alone.

sluice had an older CodeBuild pool until commit `c2fb3f6d2`. It read the
repository from GitHub inside the build that ran checks, and stood once for
each repository. Two parts of it serve here, both in `c2fb3f6d2^`:
`crates/sluice/src/signing/kms.rs` and the calls of
`crates/sluice/src/profiles/codebuild/sdk.rs`. Its fleet, its start rights,
its read token and its event rule do not.

The claims that bind this design:

- `a-codebuild-pool-runs-with-nothing-of-github@fea9d7239645`
- `a-pools-type-decides-its-signers-type@37b660681d7e`
- `no-build-of-a-codebuild-pool-reaches-a-drives-store@d617226aa51a`
- `one-public-template-makes-a-codebuild-pool-of-three-sorts-of-project@a3e3b420ec17`
- `a-confined-executor-is-started-with-names-alone@64f5ab7b5ac8`
- `a-launched-run-runs-in-one-job-and-is-signed-in-another@df51963fdcd7`
- `a-run-ends-with-the-push-of-its-cache-entries@f90f88c1f612`
- `a-pool-names-the-setup-of-its-machines@6f5c735edc51`
- `a-signers-name-names-one-key-and-never-moves@5a406da09a24`
- `the-leading-host-records-a-pools-signed-result@0a7e051fabe7`
- `every-call-to-a-remote-runs-under-one-retry-policy@eed044751088`

## Goals / Non-Goals

**Goals:**

- One program reads the documents of both pools that start jobs.
- A round that repeats after any stop starts nothing twice.
- Each name of the seam stands in one module and on one page, so a name that
  design changes is changed in two places.

**Non-Goals:**

- A second way to hand over the source, such as a fetch in the run build.
- A stop of a build whose run nobody waits for. It ends at its own limit, as
  a GitHub job does.
- A call to AWS in a test.

## Decisions

### D1. The policy

```toml
[signers.aws]
kms = "arn:aws:kms:us-west-2:111122223333:key/1234abcd-12ab-34cd-56ef-1234567890ab"
public = "MFkwEwYHKoZIzj0CAQYIKoZIzj0DAQcDQgAE…"

[pools.aws]
codebuild = { region = "us-west-2", pool = "acme-pool" }
signer = "aws"
runners = { linux-x64 = "linux-x64" }
setup = ["proto"]
```

- `POOL_SIGNERS` gains `("codebuild", "kms")`. A signer's identity stays one
  key; `public` is taken from the table before, as `confined` is, and is
  refused beside another identity. The identity of a `kms` signer is
  `("kms", Setting::Tables)` with `arn` and `public`, so whoever holds a
  signer holds both.
- `kms` is the ARN of a key, in any partition. An alias is refused.
- A policy that was read holds the ARN of its signer's key in the pool's kind
  too, as `key`. The ARN names the account, so the kind alone gives each name
  of D2. A policy's text has no such key.
- The core checks the forms: the ARN by its parts, `pool` and each runner by
  letters, digits and dashes. The curve point of `public` is checked in the
  `sluice` crate, which has the cryptography, where the policy is read
  whole; the core checks that it is base64 of 91 bytes.
- A `pool` name has 30 characters at most and begins with a letter. It leaves room for the account and the longest
  region in a bucket's 63.
- Where the code asks whether a pool's kind is `github` and means a pool
  that starts jobs, it asks `starts_jobs()`: `step.rs` (the setup before a
  start), `step/settings_check.rs` and `job.rs`. Where it means GitHub, as
  for a pull request's own head, it stays.

Not taken: the ARNs of the projects in the policy. The template's names
follow from the pool's, and a policy with six ARNs can name parts of two
pools.

### D2. The names of the seam

`profiles/codebuild/names.rs` makes every name, from the region, the pool
and the signer's ARN, which gives the account and the partition:

| Thing | Name |
|---|---|
| a run machine: its project and its door | `<pool>-run-<runner>` |
| the sign machine: its project and its door | `<pool>-sign` |
| the bucket | `<pool>-<account>-<region>` |
| the role that a host takes | `<pool>-starter` |

A door is a Step Functions state machine whose one step starts its project.
No host may call `StartBuild`, since AWS can't refuse each thing that its
caller changes.

`<start>` is the first 32 hex digits of the SHA-256 of the pool's name, the
repository's address and the claim, with a line feed between them. The
address is the one of D14, put in lower case before it is hashed, so each
remote of one repository gives one name.

| Start | Its name | Its input |
|---|---|---|
| run | `<start>` | `SLUICE_CLAIM`, `SLUICE_RUN`, `SLUICE_RUN_SHA256`, `SLUICE_SOURCE` |
| sign | `<start>-sign-1`, then `-2`, `-3` | `SLUICE_REPOSITORY`, `SLUICE_CLAIM`, `SLUICE_RUN`, `SLUICE_RUN_SHA256`, `SLUICE_RUN_BUILD` |

`run.json` is the `run` of `docs/pool-hand-over.md`, as a file beside
`source.pack` in `in/<start>/`, so a run of a thousand checks starts as one of
two does. `SLUICE_RUN_SHA256` is the SHA-256 of its bytes, in hex. For the run
machine `SLUICE_RUN` and `SLUICE_SOURCE` are signed addresses of the two
files; for the sign machine `SLUICE_RUN` is the file's key in the bucket. One
type, `start::RunFile`, writes the file and reads it in both builds, each time
held to the SHA-256.

A run machine is for x64 or for arm64. Which one it is comes from the run's
system in the policy and from the machine that a build finds itself on, and no
code takes one for granted.

The build's
ARN is in the output of the execution, at `Build.Arn`, as Step Functions gives
what `StartBuild` answered.

The project gives its build `POOL_NAME` and `POOL_BUCKET`, and the sign
machine `POOL_KEY`, `POOL_APP_ID`, `POOL_APP_SECRET`,
`POOL_PUSH` and `POOL_REGISTRY` too. A
build writes `runs/<its whole ARN>/sluice-run.zip` or
`runs/<its whole ARN>/signed-result.json`, each with `If-None-Match: *`.

`docs/codebuild-pool.md` says all this for a reader, and a test holds its
examples to the code, as `docs/pool-hand-over.md` has it.

### D3. AWS behind one trait

`profiles/codebuild/aws.rs` holds a trait with the calls that sluice makes,
and nothing of the rest of AWS: `start_execution`, `describe_execution`,
`batch_get_builds`, `batch_get_projects`, `put_new`, `signed_address`,
`get_object`, `sign` and `secret`. `sdk.rs` makes them through Amazon's
crates on rustls with ring, the crypto that sluice's other calls use, each
under sluice's one retry policy with the SDK's own retries off. A put and a
start may be sent again: a second put is refused as there already, and a
second start by its name.

`fake.rs` is AWS for the tests: the doors, the builds, the bucket that takes
each file once, and a P-256 key. One suite in the same folder says what the
trait promises, and the fake passes it
(`a-fake-is-proved-by-its-seams-suite-alone`). `sdk.rs` has tests over
recorded answers, with no network.

Not taken: requests that sluice signs itself. S3, STS and the four JSON
services have three forms of request, and the clients own them.

### D4. How a host reaches AWS

`[aws]` in `~/.config/sluice/config.toml` lets a host start builds, with
`profile` or with none, which takes the machine's own identity. The binding
gives `Checks` the CodeBuild launcher only where the table is there; else
`cannot_ask` says so, and the lead tries the next pool. The environment of
`sluice host` is not read, so a variable of whoever started it gives no
right.

The launcher takes the starter role with it, and no other. It takes a new
session for each start, since a signed address ends with the session that
signed it. For its reads it keeps a session until five minutes before its
end.

### D5. The source

The launcher makes `source.pack` with `git pack-objects` from the ids of the
two commits, their trees and their blobs. git lists them with
`rev-list --objects --no-walk`, so no parent is in it. It sends the file in
one part, 5 GiB at most, and refuses a larger one by its size.

`sluice job run --codebuild` makes an empty repository of the commits' hash,
reads the pack with `git index-pack`, which works out each id, and asks for
both commits by name and for every object of their trees. It then writes:

1. the base into `shallow`, so it has no parents;
2. `refs/heads/<branch>` at the base;
3. `git replace --graft <revision> <base>`, so the commit under test has the
   base as its one parent, unless it has that already: git refuses a graft
   that changes nothing.

The graft is needed. With both commits marked as having no parents,
`git merge-base` finds none and exits 1. With the graft, git 2.54 lists the
files, compares the commits, finds where they part and gives the short id,
and the commit's own id stays (tried on 29 December 2026). `git fsck` names
the older parent as missing. Where the revision is the base, there is no
graft.

Not taken: a tar of each tree. The build could not work out a commit's id
from it, and a check that asks git for its files would find no repository.

### D6. The start, and finding it again

`launch` sends the pack and `run.json`, takes a new session, signs the two
addresses for 60 minutes with it and starts the door at once. The pack is made through a trait, `source_pack::Source`,
so a test starts a run with no git repository. A file that is
there already is this start's own, since its folder is named by the claim;
`run.json` is then read back, and one with other bytes refuses the start.
`ExecutionAlreadyExists` is a start that happened, where its input has this
claim and this SHA-256, and else refuses the start.

`job` asks for the execution by its name, which it works out from the claim,
and then asks CodeBuild about the build:

| AWS says | `Job` |
|---|---|
| no such execution | `None` |
| the execution goes, or the build waits for a machine | `Queued` |
| the build runs, or a signature is still to come | `Running`, since the build left its queue |
| the execution ended with no build | `Unstarted`, with AWS's words |
| the run build ended, and not as succeeded | `Ended`, not recorded, with the build and its log |
| the third sign build failed | the same, with that build and its log |
| a sign build succeeded | `Ended`, recorded |

`Job::Unstarted` is new. The core ends such a run as it ends one whose
dispatch the pool refused, at the step `dispatch`, which counts toward no
runs in a row. Each check of either run says `could not start:` and
the pool's words, on the round that ends it and as the log is read back. A result of another run under the same name
counts for nothing by the checks of D12.

Nothing is kept on the host, so another host finds the same. AWS knows a name
for 90 days, and a claim stands for hours.

`Launcher::cannot_ask` takes the pool's name and the branch's remote, since
its words name the pool, and a remote off github.com is one of its reasons.

### D7. Who starts the signature

`Launcher` gains `sign(&Asked)`, which starts what a run still waits for, and
does nothing for a pool on GitHub. It takes the claim and the SHA-256 from the
input of the run's own execution. `job::record_ended`, which each round of
the leading host makes first, calls it before `handed`. So a read of a run
starts nothing, and the round starts it. The name of the next signature is
the first of the three whose execution isn't there, once the one before it
ended without success.

Not taken: a rule in AWS that starts the sign machine when a run build ends.
It would start for each build of the project, also one that no host asked
for.

### D8. The build that runs checks

`sluice job run --codebuild` is `sluice job run --event` with another
reader of the start and another end:

1. it reads the four variables and both files, holds `run.json` to its
   SHA-256, and then removes each variable of AWS, of
   the pool and of the start from its own environment;
2. it makes the repository of D5 and the checkout, and runs the checks on
   its own machine, under the open executor and the grant `open:1`
   (`a-pools-runner-holds-the-sandbox-as-the-runs-own-machine@56fe15bdf488`);
3. it installs the setups of the tree under test, D9;
4. once each process of the checks has ended, it packs what
   `docs/pool-hand-over.md` part 2 names, within the same limits, and writes
   the zip under the build's own ARN.

It takes the role's session before step 1 and keeps it in memory. What
it keeps is the provider, which gets a new session when one ends, so a run may
last longer than its first session. The checks
get the environment that each run gets, which holds none of these variables.
A check runs as the build's own user, so one that looks through the machine
can find the role. That role can write one file, once, in the build's own
folder, and its log, so the check gains what it had: its own run's result.
Where the check writes that file first, the program's write is refused and
the build fails.

### D9. The setups

On GitHub sluice's action installs the setups. A CodeBuild build has no
action, so sluice installs them itself, from the same list in `sluice-setup`:
`crates/sluice/src/setup_install.rs` takes what `sluice_setup::resolve`
answers. It downloads each archive, holds the bytes to the SHA-256 before it
unpacks one, and refuses a path that leaves the folder. proto goes into
`PROTO_HOME`, and Nix into `/nix` for one user, with no daemon. devenv's
store path comes from `cache.nixos.org`, held to the SHA-256 of its NAR. It
keeps no cache for a later run. A failure is `unstarted` at the step
`setup`, which the sign build signs.

The run gets the setups' `PATH` and `PROTO_HOME` as its own variables. The
process's own environment stays as it is.

### D10. The build that signs

`sluice job sign --codebuild` takes these steps, and the first that fails
ends the build with nothing signed:

1. It reads its five variables, each in its own form, and `run.json`, held to
   its SHA-256.
2. It asks CodeBuild about `SLUICE_RUN_BUILD` and its project. The project's
   name must be `POOL_NAME`, `-run-` and a runner, in its own account and
   region. The status must be `SUCCEEDED`. The build's machine, image, role,
   commands, source and each setting of it, other sources and their versions,
   cache, fleet, time limits, limit of retries, encryption key, place of the
   log, network, file systems and variables must be the project's, with the
   four variables of the start beside them, and no session open to a person.
   Neither may have artifacts: a build answers where they went, and not how
   they were asked for, so whether they are the project's can't be told. Its claim and its SHA-256 of
   the run must be the two that this build got.
3. It reads the App's key from the secret, and gets a token for the one
   repository with `contents: read` alone. GitHub refuses one for a
   repository that the App isn't installed on.
4. It fetches the default branch, the run's branch and the commit under
   test, with the blobs left for later. The commit is the one at
   `refs/sluice/combinations/<branch>/<combination>`, or one of the branch
   where the run names no combination.
5. It reads the policy at the default branch's newest commit. A pool of it
   must have the claim's name, this region and this `POOL_NAME`, a signer
   whose `kms` is `POOL_KEY`, and the runner of step 2 for the run's system.
   A `[branches]` table must govern the run's branch. The base must be an
   ancestor of the branch and of the commit under test.
6. Where that policy has a `[cache] push`, it must be the text of
   `POOL_PUSH`.
7. It takes `sluice-run.zip` apart and makes the statement, by the code that
   `sluice job sign --event` runs, with the policy of step 5 where that code
   takes the one at `GITHUB_SHA`. `repository` in it is the address that
   this build read, since one key signs for many repositories.
8. KMS signs the SHA-256 of the envelope's encoding. The build then verifies
   the envelope with the policy's `public`.
9. It pushes with `run_push`, in a checkout of the default branch's newest
   commit, D11.
10. It writes `signed-result.json`, the envelope in its stored form, with the
    commit of step 5 as the object's metadata `policy`.

Each refusal names the step and what differed, in the build's log.

The signer that the statement names is the pool's `signer` in the policy of
step 5. The bounds that GitHub sets for what a sign job may sign don't hold
here: KMS signs a SHA-256, so the limits of the envelope and of the 16 MiB of
D12 are the only ones.

This build reads the forge itself, through `profiles/codebuild/forge.rs`,
which the fence on git's calls to a remote lists. Its machine has no sluice
host and no host's clone, so `sluice-host-alone-fetches-and-only-when-an-act-asks@c45a9078d6ce`
keeps its hold on every host.

### D11. The push

`run_push::push` runs a policy's command in a shell. The sign machine holds
the pool's key, so it takes another way in: the command is split at its
spaces, `{folder}` becomes the folder's path within its word, the program is
looked for on the image's own `PATH`, never in the checkout, and it starts
with no shell. A `POOL_PUSH` with a quote or a sign of the shell is refused.
The project alone fixes the registry and the path in it, as `POOL_REGISTRY`.
The build refuses one that is missing or in another form, and gives it to the
push as that variable. No start, no record and no file of a repository names
another, and the push program holds to it.
The limits of 15 minutes and 2 GiB stay.

### D12. The result comes back

`handed` reads `runs/<the sign build's ARN>/signed-result.json` of the build
that the execution names. It holds the bytes to 16 MiB, verifies the envelope
with the signer's `public`, and asks `Of::is_of` with the repository's
address beside. A statement with another `repository`, or none, counts for
nothing. The result then goes the way of a GitHub pool's into the store.

Whether the run pushed is read as for GitHub: the lead takes the commit from
the object's metadata, which that build alone can write, and reads the policy
there with `pool_pushed`. `workflow_branch` answers the remote's default
branch for a `kms` signer, which it finds from the remote that it is
given, so the lead starts no run of a check that makes
files where that branch names no push.

`SignerKey` gains `Kms { public, arn }`. A P-256 signature is accepted with a
high S too, since KMS gives one. A landing and any other host verify by the
same code.

### D13. `sluice pool check`

The starter role may read the builds' projects. So the command reads the sign
project's `POOL_KEY` and `POOL_PUSH` and the name of each run project, and
compares them with the policy. The starter role may read the public half
and the state of the pool's key (`kms:GetPublicKey`, `kms:DescribeKey`), and never
sign. So the command also names a key that isn't enabled, and a `public` that
isn't the key's. It reads them only where the policy names the pool's key, since
the role may read no other. On a host
without `[aws]` it says so and fails for the pool.

The command reaches AWS through `Host::aws`, which the binding answers from
the host's settings, so a test hands it the fake.

### D14. The repository's address in a signed result

Another place of this bolt puts `repository` into the annotations of
`executor` of every signed result, on a host and in each pool: https, the
host in lower case, the owner and the name as the remote spells them, with no
user, no `.git` and no slash at the end; null where the repository has none.
This change takes that commit in, and builds no second one. Two addresses are
compared without case.

### D15. The draft documentation

The site gains these texts as written here. They are the settings' draft
documentation
(`a-settings-names-are-settled-on-its-draft-documentation@0a38fb85ae53`). The
person approved both settings pages on 29 December 2026, with `setup` written
as a list in each example. One name with no list is still read
(`a-pool-names-the-setup-of-its-machines@6f5c735edc51`).

In `reference/configuration.md`, under `[pools."<name>"]`:

> ### `codebuild`: a pool in your AWS account
>
> A pool on AWS CodeBuild runs your checks in your own AWS account. sluice
> starts one build for each run that no host has room for, and a second one
> that signs the result.
>
> ```toml
> [signers.aws]
> kms = "arn:aws:kms:us-west-2:111122223333:key/1234abcd-12ab-34cd-56ef-1234567890ab"
> public = "MFkwEwYHKoZIzj0CAQYIKoZIzj0DAQcDQgAE..."
>
> [pools.aws]
> codebuild = { region = "us-west-2", pool = "acme-pool" }
> signer = "aws"
> runners = { linux-x64 = "linux-x64", linux-arm64 = "linux-arm64" }
> setup = ["proto"]
>
> [branches.main]
> trust = ["sessions", "aws"]
> ```
>
> | key | meaning |
> |---|---|
> | `codebuild.region` | The AWS region that the pool stands in. |
> | `codebuild.pool` | The name that you gave the pool when you set it up in AWS: up to 30 lower-case letters, digits and dashes, a letter first. |
> | `signer` | A signer with a `kms` key. No other type of signer can sign for this pool. |
> | `runners` | For each system, the last part of a run machine's name. `linux-x64 = "linux-x64"` runs on `acme-pool-run-linux-x64`. For checks that need an image of your own, name its machine, such as `linux-x64 = "linux-x64-java"`. |
> | `setup` | The [setups](#setup-the-tools-on-a-pools-machine) of its machines, in the order they are installed. With none, the checks use the tools of the machine's image. |
>
> ### `kms`: a key that stays in AWS
>
> | key | meaning |
> |---|---|
> | `kms` | The ARN of the pool's key for checks. An alias is refused, since it can be pointed at another key. |
> | `public` | The key's public half, in base64. sluice checks each signature against it, and asks AWS nothing. |
>
> The outputs of the pool's template give the ARN, and the command that prints
> the public half.

In `reference/configuration.md`, among the host's tables:

> ### `[aws]`
>
> How this host reaches AWS, to start the builds of a
> [CodeBuild pool](#codebuild-a-pool-in-your-aws-account). A host without this
> table starts none, and leaves those runs to other pools and hosts.
>
> ```toml
> [aws]
> profile = "acme-builds"
> ```
>
> | key | meaning |
> |---|---|
> | `profile` | A profile of `~/.aws/config`. Where unset, sluice uses the machine's own identity, as an EC2 instance has one. It never reads `AWS_PROFILE`. |
>
> The profile needs one right: to take the pool's role `acme-pool-starter`.
> Don't name an administrator's profile here. It could change the pool itself.

In `guides/pools.md`, a section of its own:

> ## AWS CodeBuild
>
> Choose this pool when your checks must run in your own AWS account. It
> serves repositories on github.com. Keep a repository on another forge to
> your own computers.
>
> 1. Make a GitHub App for the pool, and install it on each repository that
>    uses the pool. It is not the App that sluice pushes as.
> 2. Set the pool up in AWS, once for the account, from Boomdrive's template,
>    with the App's id. Then put the App's key into the secret that the
>    template's outputs name.
> 3. Name the profile that may start builds under `[aws]` on each host that
>    leads a branch.
> 4. Land the signer, the pool and the branch's `trust` in
>    `.config/sluice.toml`. If your checks make files that a release takes,
>    set `push = "timber push {folder}"` under `[cache]`. The pool runs no
>    other push command.
> 5. Run `sluice pool check main`.
>
> Your default branch's policy must name the pool. The build that signs reads
> it there, whatever branch the run is for.
>
> A check in this pool gets the commit it tests and the one it is based on,
> and no older history. `git diff main` and `git merge-base main HEAD` work. A
> check that reads an older commit fails.
>
> | What you see | What to do |
> |---|---|
> | `this host names no [aws], so it starts no build on [pools.aws]` | Add `[aws]` to this host's settings. |
> | `AWS refused the profile acme-builds: ...` | Sign in to AWS again as that profile. The run waits, and nobody is blamed. |
> | `[pools.aws] reads repositories on github.com alone, and origin is on git.example.com` | Keep these checks to a host. |
> | `pool/aws/12-4f2c9e1b7a30's build ended with no result; its log is at ...` | Read the log. The run opens again by itself. |
> | `pool/aws/12-4f2c9e1b7a30 was not signed after 3 tries; the last log is at ...` | Read the log: it names what differed, such as the push command or a default branch that does not name the pool. Then run `sluice pool check main`. |
>
> ### Coming from an older sluice
>
> A sluice older than the release that reads `codebuild` and `kms` refuses
> the whole policy. Install the new sluice on every computer that submits to
> the branch, leads it or runs its checks, start `sluice host` again on each,
> and land the pool after that.

## Risks / Trade-offs

- [A check can forge its own run's result, as on GitHub] → The sign build
  drops each key that the tree does not bear out, and the role reaches no
  other run.
- [Each start uploads both trees] → One pack holds each blob once, and a file
  that both trees have is sent once.
- [An upload longer than the five minutes of a dispatch] → The act ends as
  not known, and the next round looks the start up and sends it again.
- [Six more client crates make the build longer] → Each is taken with no
  default feature, and only in `crates/sluice`.
- [AWS keeps the texts of a start for 90 days, and two are signed addresses]
  → They end after 60 minutes, and their files after one day.
- [A host's profile that administers the account can go past the door] → The
  guide says to give sluice a profile that may take the starter role alone.
- [Nobody has run the whole in AWS] → The template's change shows it in a
  real account, with the sluice of this change in its images.

## Migration Plan

A policy that names no CodeBuild pool changes in nothing. A sluice that is
older than this change refuses a policy with a `kms` signer or a `codebuild`
pool, so a team names one once each of its hosts runs the newer sluice. To go
back, the team lands a policy without the pool; its open runs lapse and open
again elsewhere.
