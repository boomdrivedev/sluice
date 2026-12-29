# codebuild-pool Specification

## Purpose

Runs a team's checks on AWS CodeBuild in the team's own AWS account. One
build runs the checks and holds no credential of a forge, another signs what
they came to, and the host that leads the branch starts both and records the
signed result.

## Requirements

### Requirement: A policy names a pool on CodeBuild by its region and its name

`[pools.<name>] codebuild` SHALL take two keys, `region` and `pool`, and
every other name of the pool SHALL follow from the two and from the account
of its signer's key. `pool` SHALL have 30 characters at most: lower-case
letters, digits and dashes, a letter first. sluice SHALL refuse another key, another
form, and a region that is not the one of the signer's key, naming the pool
and the key.

#### Scenario: A pool

- **WHEN** `[pools.aws]` has `codebuild = { region = "us-west-2", pool =
  "acme-pool" }`, `signer = "aws"` and `runners = { linux-x64 = "linux-x64"
  }`, and `[signers.aws]` names a key in `us-west-2`
- **THEN** the policy reads, and a run for `linux-x64` goes to the run
  machine `acme-pool-run-linux-x64`

#### Scenario: Two architectures

- **WHEN** `runners = { linux-x64 = "linux-x64", linux-arm64 =
  "linux-arm64" }`
- **THEN** a run for `linux-arm64` goes to `acme-pool-run-linux-arm64`, and
  its results name `linux-arm64`

#### Scenario: A region of another key

- **WHEN** the same pool has `region = "eu-west-1"`
- **THEN** the policy is refused, naming `[pools.aws] codebuild`, both
  regions and the signer `aws`

#### Scenario: A project named in its place

- **WHEN** `codebuild` has a key `project`
- **THEN** the policy is refused, naming `[pools.aws] codebuild` and
  `project`

### Requirement: The host that leads the branch hands the source over

For each run of a CodeBuild pool, the host that leads the branch SHALL hand
over the commit under test and its base, each with its whole tree and no
older history, and SHALL start one build of the pool's run machine for the
run's system, with the run's claim and signed addresses of the run
and of that source. It SHALL give the build nothing else
(`a-codebuild-pool-runs-with-nothing-of-github@fea9d7239645`).

#### Scenario: A run

- **WHEN** a run of `main + #3` needs `linux-x64`, no live host has room,
  and `[pools.aws]` is the first pool with a runner for it
- **THEN** the run is claimed under `pool/aws/<n>-<revision>`, the source
  holds the two commits and no parent of either, and one build is started
  with the claim, the two addresses and the digest of the run

#### Scenario: No call to the forge

- **WHEN** that build is started, runs its checks and ends
- **THEN** no request for it reached the forge, and none of its texts holds
  a token

#### Scenario: A check of a commit that the branch holds

- **WHEN** the run is of a commit that is its own base
- **THEN** the source holds that one commit

### Requirement: A start is found again by the claim alone

A build SHALL be started under a name made from the pool, the repository's
address and the run's claim. sluice SHALL look the name up before it starts
a build and after a start whose answer it lost. Any host that leads the
branch SHALL find the build so, with nothing that another host kept.

#### Scenario: The answer was lost

- **WHEN** AWS took a start and its answer never came
- **THEN** the next round finds the build by its name, and no second one is
  started

#### Scenario: Another host takes the lead

- **WHEN** the host that started the build stops, and another host leads the
  branch
- **THEN** that host reads the run as running since the build's own start,
  and records its end

#### Scenario: The name is another run's

- **WHEN** the start of that name holds another run than the claim's
- **THEN** its build counts for nothing, and the run ends with no outcome
  that says so

### Requirement: A run in a CodeBuild pool reads as any pool's run

A run SHALL read as claimed while its build waits for a machine, and as
running from the build's own start until its signed result is read. A build
that ends with no hand-over SHALL be a lapsed claim: the run opens again,
nobody is blamed, and its words name the build and the address of its log. A
start that AWS refused SHALL be a run that could not start.

#### Scenario: The build runs

- **WHEN** AWS says that the build left its queue at 09:00
- **THEN** the run reads running since 09:00

#### Scenario: Someone stops the build

- **WHEN** the run build ends as stopped
- **THEN** the run ends with no outcome, naming the build and its log, no
  build that signs is started, and a follow-up run holds its checks

#### Scenario: AWS has no room for one more build

- **WHEN** the start ended with no build, and AWS says that the account's
  builds are at their limit
- **THEN** the run could not start, the status gives AWS's words, and it
  counts toward no runs in a row

### Requirement: The run build proves both commits before it runs anything

`sluice job run --codebuild` SHALL work out the id of each commit from the
source that it got, and SHALL run nothing where one differs from the commit
that it was started with, or where a file of either tree is missing.

#### Scenario: Another commit

- **WHEN** the source holds a commit whose id is not the run's revision
- **THEN** no setup is installed, no check runs, and the build fails naming
  the commit that is missing

#### Scenario: Another run

- **WHEN** the run that the build reads doesn't have the digest that it was
  started with
- **THEN** no check runs, and the build fails

#### Scenario: A run of many checks

- **WHEN** the run names 1,000 checks
- **THEN** it starts, runs and is signed as a run of two checks

#### Scenario: A tree with a hole

- **WHEN** the source lacks one file of the base's tree
- **THEN** no check runs, and the build fails naming the file's id

### Requirement: The checks of a run build run in a real checkout

The checks SHALL run in a checkout with its index, with the base under its
branch's own name and as the parent of the commit under test. A check that
reads older history SHALL find none.

#### Scenario: What git answers

- **WHEN** a check of `main + #3` asks git for the files, for what one file
  differs in from `main`, for the short id of its commit, and for where it
  parted from `main`
- **THEN** git gives the files, the difference, the short id, and `main`'s
  commit

#### Scenario: The commit keeps its name

- **WHEN** a check reads the id of the commit under test
- **THEN** it is the run's revision

### Requirement: A run build holds nothing of a forge

A run build SHALL ask for no credential of a forge, a registry, a key or a
drive's store, and SHALL hold none. No check SHALL get a variable that names
AWS, the pool or the source's address. The one right of the build SHALL be
to write its own result and its log
(`a-check-never-reaches-a-credential-of-its-host@9a19d6c34b60`,
`no-build-of-a-codebuild-pool-reaches-a-drives-store@d617226aa51a`).

#### Scenario: What a check can read

- **WHEN** a check of a run build prints its environment and reads git's
  configuration
- **THEN** it finds no variable of AWS or of the pool, no remote and no
  credential

### Requirement: A run build installs the setup that the tree names

`sluice job run --codebuild` SHALL install each setup that the tree under
test names for the pool, from the release and digest that `known-setups`
gives for it, and SHALL enter it in place of `[tests] toolchain`. A setup
that can't be installed SHALL be a run that could not start, with the step
and its words (`a-pool-names-the-setup-of-its-machines@6f5c735edc51`).

#### Scenario: proto

- **WHEN** the tree's `[pools.aws]` names `setup = "proto"`
- **THEN** proto is installed from the release that sluice holds, and the
  checks find it on their `PATH`

#### Scenario: Another digest

- **WHEN** the bytes of the release don't have the digest that sluice holds
- **THEN** nothing of them is unpacked or run, no check runs, and the signed
  result says that the setup could not be installed

#### Scenario: No setup

- **WHEN** the pool names no setup
- **THEN** the checks run with the tools of the machine's image, and no
  toolchain step runs

### Requirement: A run build leaves one result, once

A run build SHALL leave one file, with what a GitHub run job hands over, and
SHALL succeed where it wrote that file, also where a check failed or the run
could not start. It SHALL fail where it could not write the file itself, a
file of that name being there already among the reasons.

#### Scenario: A check fails

- **WHEN** `a:test` fails
- **THEN** the build succeeds, and the fail is signed

#### Scenario: A check wrote the result first

- **WHEN** a check found the build's own right and wrote a result of that
  name
- **THEN** the build fails, its claim lapses, and nothing is signed

### Requirement: The host starts the signature by names alone

Once AWS says that a run build succeeded, the host that leads the branch
SHALL start a build of the pool's sign machine with the repository's
address, the claim, the run with its digest, and the run build's name. It SHALL hand over no
source, policy or result
(`a-confined-executor-is-started-with-names-alone@64f5ab7b5ac8`).

#### Scenario: The checks ended

- **WHEN** the run build of `pool/aws/12-4f2c9e1b7a30` succeeded
- **THEN** the next round starts one build that signs, with these names, and
  the run still reads running

### Requirement: A signature that failed is tried again without its checks

Where a build that signs fails, the host that leads the branch SHALL start
another for the same run build, once the one before it ended, and three at
most. After the third the claim SHALL lapse, naming the third build and its
log.

#### Scenario: The registry was away

- **WHEN** the push of the first build that signs fails, and the second's
  passes
- **THEN** the checks ran once, and the run is recorded from the second

#### Scenario: Three in a row

- **WHEN** three builds that sign fail
- **THEN** the claim lapses with the third's log, and the run opens again
  with nobody blamed

### Requirement: The sign build believes nothing that a run says of itself

`sluice job sign --codebuild` SHALL ask AWS about the run build. It SHALL
sign only where the build is of this pool's run machine for the run's
system, AWS says that it succeeded, its claim and its run's digest are those
that the sign build got, and its image, role, commands, source and every other
setting are the run machine's own.

#### Scenario: A build that a start changed

- **WHEN** the run build ran another image, other commands or another role
  than its project's, had one more variable, or was open to a person's
  session
- **THEN** nothing is signed, and the log names the setting

#### Scenario: Another project's build

- **WHEN** the name is of a build of a project outside the pool
- **THEN** nothing is signed

#### Scenario: Another run's build

- **WHEN** the run build's claim or the digest of its run is not the one
  that the sign build got
- **THEN** nothing is signed

### Requirement: The sign build reads the repository and its policy at the forge

The sign build SHALL read the default branch, its policy and the commit
under test at the forge at that moment, with a token of that one repository
that only reads. It SHALL sign only where the policy names this pool with
this pool's key, governs the run's branch and gives the run machine for its
system
(`a-confined-executor-is-started-with-names-alone@64f5ab7b5ac8`).

#### Scenario: A repository that doesn't name the pool

- **WHEN** the default branch's policy names no such pool, or names it with
  another key
- **THEN** nothing is signed, though the commit under test names the pool

#### Scenario: A repository that the App isn't installed on

- **WHEN** the start names a public repository that the pool's App can't
  reach
- **THEN** nothing is signed

### Requirement: The sign build signs only a commit that the forge holds for the run

The sign build SHALL sign only where the base is a commit of the run's
branch at the forge, the commit under test stands on that base, and it is
the commit that sluice pushed there for the run's combination, or, with no
combination, a commit of the branch. A pull request's head SHALL never be
signed.

#### Scenario: A commit that nobody pushed for the run

- **WHEN** the forge holds another commit for the run's combination, or none
- **THEN** nothing is signed

#### Scenario: A pull request's head

- **WHEN** a start names the head of a pull request as the commit under test
- **THEN** nothing is signed

### Requirement: The sign build signs what the tree bears out

The sign build SHALL take the run's result apart, drop what the tree does
not bear out and make the statement, each as a GitHub sign job does, with
the repository's address that it read at the forge. The build SHALL sign it
with the pool's key, and SHALL check the signature against the public half
that the policy names before it pushes anything.

#### Scenario: A key that the tree doesn't bear out

- **WHEN** the run build's report names a pass of `cli:build` under a key
  that the tree does not bear out
- **THEN** the signed result leaves that pass out

#### Scenario: Another public half

- **WHEN** the policy's `public` is not the half of the pool's key
- **THEN** nothing is pushed or left, and the log names `[signers.aws]
  public`

### Requirement: The sign build runs only the pool's own push command

The sign build SHALL push the run's files and the signed result with the
default branch's `[cache] push`, and only where that command is the one that
the pool names. It SHALL start the program of its own image with no shell,
each word one argument. Where the command differs, nothing SHALL be signed.
No file of the repository SHALL run there.

#### Scenario: A command with one more word

- **WHEN** the pool names `timber push {folder}`, and the policy names
  `timber push {folder} --force`
- **THEN** nothing is signed, and the log gives both commands

#### Scenario: A program that the repository brings

- **WHEN** the repository holds an executable file `timber` at its root
- **THEN** the push runs the image's `timber`

### Requirement: The pool's project alone fixes the registry

The sign build SHALL give the push the registry that the pool's project
fixes as `POOL_REGISTRY`, and SHALL take none from a start, a record or a
file of the repository. Where the project gives none, or one in another form,
nothing SHALL be signed.

#### Scenario: The registry of the pool

- **WHEN** the sign machine's project fixes `POOL_REGISTRY`
- **THEN** the push gets that registry, whatever the start and the repository
  say

#### Scenario: A project with no registry

- **WHEN** the project fixes no `POOL_REGISTRY`
- **THEN** the build ends before it signs, naming the variable

### Requirement: A signed result is left only after the push

The sign build SHALL leave the signed result only once the push exited 0,
or where the run made no file or the default branch's policy names no push.
It SHALL leave with it the commit whose policy it read. A push that failed
SHALL fail the build and leave nothing
(`a-run-ends-with-the-push-of-its-cache-entries@f90f88c1f612`).

#### Scenario: The push fails

- **WHEN** the push exits 1
- **THEN** the build fails with what the command said, and no signed result
  is there

#### Scenario: The record of the push

- **WHEN** the lead records the run
- **THEN** the record says whether the run pushed its files by the policy at
  that commit, as for a run of a pool on GitHub

### Requirement: The leading host checks a signed result before it records it

The host that leads the branch SHALL take the signed result from the build
that it started, and SHALL record it only where the pool's key signed it and
it is of this repository, commit, claim, branch, system, checks and base. A
result that fails SHALL end the run with no outcome, saying why
(`no-build-of-a-codebuild-pool-reaches-a-drives-store@d617226aa51a`).

#### Scenario: A result that counts

- **WHEN** the build that signs succeeded and its result holds a pass of
  each check
- **THEN** the lead records the run's end with the signed result whole, and
  the combination lands on it

#### Scenario: Another repository's result

- **WHEN** a result that the pool's key signed names another repository, and
  the same commit, claim and checks
- **THEN** it counts for nothing, and the run's words name both repositories

#### Scenario: A drive with no account

- **WHEN** the leading host's drive has no account in the cloud
- **THEN** the run starts, ends and is recorded the same way

### Requirement: Whoever reads a pool's result asks AWS nothing

Every host SHALL check a CodeBuild pool's signed result from the branch's
records and the policy alone, against the public half that the policy names,
with no call to AWS.

#### Scenario: A host with no AWS

- **WHEN** a host with no `[aws]` in its settings leads the branch and lands
  a combination that the pool passed
- **THEN** it counts the signed result, and calls nobody

### Requirement: A host reaches AWS as its own settings say

A host SHALL start a CodeBuild pool's builds only where its own settings
hold `[aws]`, as the profile that `profile` names, else as the machine's own
identity. It SHALL take the pool's starter role with it, and use no other
right. A host without `[aws]`, a repository whose remote is not on
github.com, and one whose git reaches another repository than the remote
names, SHALL start none, and the branch's status SHALL say why
(`what-is-the-hosts-is-set-in-the-hosts-own-settings@51bcf1bcc3e8`).

#### Scenario: A host with no [aws]

- **WHEN** the leading host's settings hold no `[aws]`, and a run could go
  to `[pools.aws]` or to the next pool of the policy
- **THEN** the run goes to the next pool, and the status says that this host
  names no `[aws]`

#### Scenario: A sign-in that ended

- **WHEN** AWS refuses the host's profile because its sign-in ended
- **THEN** no build is started, the status gives AWS's words and the
  profile's name, and nobody is blamed

#### Scenario: Another forge

- **WHEN** the branch's remote is `https://git.example.com/acme/shop`
- **THEN** no build is started, and the status says that the pool reads
  repositories on github.com alone

#### Scenario: Settings that send the repository to another

- **WHEN** the branch's remote is `https://github.com/acme/shop`, and the
  host's git settings send it to `https://github.com/acme/site`
- **THEN** no build is started, neither one that runs nor one that signs, no
  result of the pool is taken, and the status says both addresses
  (`a_host_whose_git_reaches_another_repository_asks_the_pool_nothing` in
  `crates/sluice/src/profiles/codebuild/builds_tests.rs`)

### Requirement: Each text of a start is a name and never a command

Each program of a build SHALL take each text that it was started with only
in that text's own form, and SHALL refuse one that starts with a dash. It
SHALL never make one a part of a command line.

#### Scenario: A branch with shell signs

- **WHEN** the run's branch is named `x"; $(touch y)`
- **THEN** it is refused or passed on whole, and no file `y` is made

#### Scenario: A repository that is an option

- **WHEN** the repository's address is `--upload-pack=x`
- **THEN** the build ends before it calls git, naming the variable

### Requirement: sluice pool check reads a CodeBuild pool in AWS

For each CodeBuild pool of the branch's policy, `sluice pool check` SHALL
read in AWS whether the sign machine and the run machine of each runner are
there, whether the pool's key is the signer's, is enabled and has the public
half that the policy names, and whether the pool's push command is the
policy's. It SHALL name each that differs, exit 1, and change
nothing.

#### Scenario: A pool that holds

- **WHEN** each of them agrees with the policy
- **THEN** it says so for `[pools.aws]`, and exits 0 where the rest of the
  policy holds

#### Scenario: A runner with no machine

- **WHEN** `runners` names `linux-arm64`, and the pool has no such machine
- **THEN** it names `acme-pool-run-linux-arm64` as missing, and exits 1

#### Scenario: Another key

- **WHEN** the pool signs with another key than `[signers.aws] kms`
- **THEN** it names both, and exits 1

#### Scenario: Another public half than the key's

- **WHEN** the pool's key is the signer's, and `public` is not its public half
- **THEN** it names the signer and the key, and exits 1

#### Scenario: A key that is not enabled

- **WHEN** the pool's key is disabled
- **THEN** it names the key and its state, and exits 1
