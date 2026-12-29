# A pool on AWS CodeBuild

A pool on CodeBuild runs a run's checks in a team's own AWS account. sluice
starts one build that runs them, and a second one that signs what they came to.
This page is what sluice and the pool in AWS ask of each other: the names, the
starts, the files, the variables, the steps of each build and what each role
needs. The pool in AWS is made from Boomdrive's template, and sluice never makes
one.

sluice's part is in `crates/sluice/src/profiles/codebuild/` and
`crates/sluice/src/job/codebuild.rs`. A test there reads each example below with
the code that uses it. All the examples are of one run, of the repository
`https://github.com/Acme/shop`. What the checks report and what is signed have
the forms of [`pool-hand-over.md`](pool-hand-over.md), parts 2 to 4.

| Step | Who | What it does |
|---|---|---|
| 1 | the host that leads the branch | sends the run and its source to the bucket, and starts the run machine |
| 2 | the run machine | runs the checks, and leaves `sluice-run.zip` |
| 3 | the host that leads the branch | starts the sign machine, once the build of step 2 succeeded |
| 4 | the sign machine | signs, pushes the files, and leaves `signed-result.json` |
| 5 | the host that leads the branch | verifies the result, and records it |

Another host may lead the branch at each step, since each name follows from the
run's claim. No host keeps anything of a start.

## 1. The names

A policy names the region and the pool. The pool's key, by its ARN, gives the
account and the partition. The rest follows:

| Thing | Name |
|---|---|
| a run machine: its project and its door | `<pool>-run-<runner>` |
| the sign machine: its project and its door | `<pool>-sign` |
| the bucket | `<pool>-<account>-<region>` |
| the role that a host takes | `<pool>-starter` |

A door is a Step Functions state machine whose one step starts its project, with
the variables of the start's input and nothing else of it. It ends at once, and
its output holds the answer of `StartBuild`, so the build's ARN is at
`Build.Arn`. No host may call `StartBuild` itself, because its caller could
change the image, the commands or the role.

`<runner>` is what the policy's `runners` names for the run's system. A run
machine is for x64 or for arm64.

A start is named `<start>`: the first 32 hexadecimal digits of the SHA-256 of the
pool's name, the repository's address and the claim, with a line feed between
them. The address is `https://github.com/<owner>/<name>` in lower case, with no
`.git`.

| Start | Name |
|---|---|
| of the run machine | `<start>` |
| of the sign machine | `<start>-sign-1`, then `-2` and `-3`, each once the one before it failed |

For this run they are:

```json names
{
  "start": "65ed806a20ef9413761a9f4e4f3377b3",
  "run": "arn:aws:states:us-west-2:111122223333:execution:acme-pool-run-linux-x64:65ed806a20ef9413761a9f4e4f3377b3",
  "sign": "arn:aws:states:us-west-2:111122223333:execution:acme-pool-sign:65ed806a20ef9413761a9f4e4f3377b3-sign-1"
}
```

## 2. The files

| File in the bucket | Who writes | What |
|---|---|---|
| `in/<start>/run.json` | the host | the run |
| `in/<start>/source.pack` | the host | the commit under test and its base, with no older history |
| `runs/<the build's ARN>/sluice-run.zip` | the run machine | what the run came to |
| `runs/<the build's ARN>/signed-result.json` | the sign machine | the signed result |

Each is written once, with `If-None-Match: *`, and no one writes over it.

`run.json` is the input `run` of `pool-hand-over.md`, part 1, as compact JSON. It
holds at most 10,000 checks and 4 MiB:

```json run
{"branch":"main","base":"0d6a1c37e95b4f8820c1d3e5f7a9b1c3d5e7f901","combination":"c3","revision":"4f2c9e1b7a30d5c86e0f1a2b3c4d5e6f70819203","checks":["cli:build","cli:test"],"since":"0d6a1c37e95b4f8820c1d3e5f7a9b1c3d5e7f901","system":"linux-x64","no_replay":false}
```

`source.pack` is a git pack of the two commits, their trees and their files, 5
GiB at most. The build makes a repository of it in which the base has no parent,
and the commit under test has the base as its one parent. The branch is at the
base.

`sluice-run.zip` holds `hand-over.json`, the proof and the folder `files/`, as
`pool-hand-over.md`, part 2, says, within the same limits.

`signed-result.json` is the signed envelope as the branch's records keep it, at
most 16 MiB. Its statement is that of `pool-hand-over.md`, part 4. The object's
metadata `policy` names the commit of the default branch whose policy the build
pushed by.

## 3. The variables

The host gives the run machine these four, and no more:

```json start-run
{
  "SLUICE_CLAIM": "pool/aws/12-4f2c9e1b7a30",
  "SLUICE_RUN": "https://acme-pool-111122223333-us-west-2.s3.us-west-2.amazonaws.com/in/65ed806a20ef9413761a9f4e4f3377b3/run.json?X-Amz-Algorithm=AWS4-HMAC-SHA256&X-Amz-Expires=3600&X-Amz-Signature=0f1e2d",
  "SLUICE_RUN_SHA256": "f8904ab41f8c86cd8af6566439d1dc793bc1df82c6138c88526f83eea1a4cf6d",
  "SLUICE_SOURCE": "https://acme-pool-111122223333-us-west-2.s3.us-west-2.amazonaws.com/in/65ed806a20ef9413761a9f4e4f3377b3/source.pack?X-Amz-Algorithm=AWS4-HMAC-SHA256&X-Amz-Expires=3600&X-Amz-Signature=0f1e2d"
}
```

`SLUICE_RUN` and `SLUICE_SOURCE` are signed addresses of the two files, which
work for 60 minutes. `SLUICE_RUN_SHA256` is the SHA-256 of the bytes of
`run.json`.

It gives the sign machine these five:

```json start-sign
{
  "SLUICE_CLAIM": "pool/aws/12-4f2c9e1b7a30",
  "SLUICE_REPOSITORY": "https://github.com/Acme/shop",
  "SLUICE_RUN": "in/65ed806a20ef9413761a9f4e4f3377b3/run.json",
  "SLUICE_RUN_BUILD": "arn:aws:codebuild:us-west-2:111122223333:build/acme-pool-run-linux-x64:7d1f4b52-0c8e-4a3b-9f6d-2e5a8c1b3d70",
  "SLUICE_RUN_SHA256": "f8904ab41f8c86cd8af6566439d1dc793bc1df82c6138c88526f83eea1a4cf6d"
}
```

Here `SLUICE_RUN` is the file's key in the bucket. `SLUICE_RUN_BUILD` is the build
that ran the checks.

The project of a run machine sets `POOL_NAME` and `POOL_BUCKET`, and CodeBuild
names the build:

```json project-run
{
  "CODEBUILD_BUILD_ARN": "arn:aws:codebuild:us-west-2:111122223333:build/acme-pool-run-linux-x64:7d1f4b52-0c8e-4a3b-9f6d-2e5a8c1b3d70",
  "POOL_BUCKET": "acme-pool-111122223333-us-west-2",
  "POOL_NAME": "acme-pool"
}
```

The project of the sign machine sets these too:

```json project-sign
{
  "CODEBUILD_BUILD_ARN": "arn:aws:codebuild:us-west-2:111122223333:build/acme-pool-sign:1a2b3c4d-5e6f-4071-8293-a4b5c6d7e8f9",
  "POOL_APP_ID": "4242",
  "POOL_APP_SECRET": "acme-pool/app",
  "POOL_BUCKET": "acme-pool-111122223333-us-west-2",
  "POOL_KEY": "arn:aws:kms:us-west-2:111122223333:key/1234abcd-12ab-34cd-56ef-1234567890ab",
  "POOL_NAME": "acme-pool",
  "POOL_PUSH": "timber push {folder}",
  "POOL_REGISTRY": "111122223333.dkr.ecr.us-west-2.amazonaws.com/acme"
}
```

`POOL_APP_SECRET` is the name of the secret in Secrets Manager that holds the
App's private key. `POOL_PUSH` is empty, or left out, for a pool that pushes no
files. It is a program and its words with a space between them, and has no quote
and no sign of a shell.

`POOL_REGISTRY` is the one registry, and the path in it, that the push writes to.
The push gets it as this variable. No start, no record and no file of a repository
names another.

A build refuses a variable that is not in its own form, by the variable's name.

## 4. The run machine

Its one command is `sluice job run --codebuild`. The command

1. takes its role's session into memory, reads the four variables, and gets both
   files. It refuses a `run.json` with another SHA-256;
2. removes each variable whose name starts with `AWS_`, `CODEBUILD_` or `POOL_`,
   and those of the start, from its own environment;
3. makes the repository from the source, and refuses one without the two
   commits;
4. installs the setups that the policy of the tree under test names for the pool;
5. runs the checks on its own machine;
6. ends each process of the checks, and writes `sluice-run.zip` under its own
   ARN.

It exits 0 for a check that failed, and for setups that could not be installed,
because the sign machine signs that too. It fails where it was stopped, where the
run was lost, and where its file is there already.

Its project has no artifacts of CodeBuild's own (`NO_ARTIFACTS`). A build's answer
does not say how its artifacts were asked for, so the sign machine refuses a build
that has them, or whose project does.

A check runs as the build's user, so it can find the role. The role can write one
file in the build's own folder and its log, and nothing else.

## 5. The sign machine

Its one command is `sluice job sign --codebuild`. The first step that fails ends
the build, and nothing is left:

1. It reads its variables, and `run.json`, held to its SHA-256.
2. It asks CodeBuild about the build of `SLUICE_RUN_BUILD` and its project. The
   build must be of a run machine of this pool, must have succeeded, and must
   have run with each setting of its project: the machine, the image, the role, the
   source and the commands, the time limits, the encryption key, the artifacts,
   the place of the log, the network, the file systems and the rest that a start
   can change. It must be of this claim and of this `run.json`.
3. It takes the App's key, and gets a token that reads the one repository.
4. It fetches the default branch, the run's branch and the commit under test. That
   commit must be at `refs/sluice/combinations/<branch>/<combination>`, or in the
   branch where the run names no combination.
5. It reads the policy at the default branch's newest commit. The policy must have
   this pool, with this key, and with the runner of step 2 for the run's system. A
   `[branches]` table must govern the run's branch. The run's base must be in the
   branch and in the commit under test.
6. Where that policy names a push, it must be the text of `POOL_PUSH`.
7. It keeps each result that the tree bears out, and makes the statement.
8. It signs with the pool's key, and verifies the signature with the `public` of
   the policy.
9. It pushes the files that the statement names, in a checkout of the default
   branch's newest commit, by `POOL_PUSH` with no shell. The program is the
   image's own. The push takes 15 minutes and 2 GiB at most.
10. It leaves `signed-result.json`.

It runs no file of the repository. Where it fails, sluice starts it again, three
times at most, and the checks do not run again.

## 6. What each role needs

| Role | What it may do |
|---|---|
| `<pool>-starter`, which a host takes | start the doors and read their starts; read the builds and the projects; write to `in/` with `If-None-Match`; read `in/` and the signed results in `runs/`; read the public half and the state of the pool's key (`kms:GetPublicKey`, `kms:DescribeKey`), and never sign |
| the doors' | start the one project of the door, and read its builds |
| a run machine's | write `runs/<its own ARN>/sluice-run.zip` with `If-None-Match`, and its log |
| the sign machine's | read `in/` and `runs/`; read the builds and the projects; sign with the pool's key; read the App's secret; write `runs/<its own ARN>/signed-result.json` with `If-None-Match`, and its log; and what the push needs |

A host's own profile needs one right: to take the starter role.
