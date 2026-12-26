# actions-pool Specification

## Purpose
A pool on GitHub Actions: the workflows `sluice init actions` writes, a run's two jobs and `sluice job`, what each job may hold, and how a pool's runs are claimed, dispatched, followed and ended (record 0119).

## Requirements

### Requirement: sluice init actions writes the workflows

`sluice init actions` SHALL write `.github/workflows/sluice.yml` and
`.github/workflows/sluice-pr.yml` from the templates sluice carries. It
SHALL leave a workflow file that differs from what it would write, the
repository's own steps and its run job's `packages: write` aside
(repository-steps), saying how and exiting non-zero, and write it only
with `--force` (88, C.8).

#### Scenario: A workflow already there

- **WHEN** `.github/workflows/sluice.yml` exists and differs from what
  sluice would write
- **THEN** `sluice init actions` leaves it, prints how it differs, exits
  non-zero, and writes it with `--force`
  (`init_actions_leaves_a_differing_workflow_unless_forced` in
  `crates/sluice/tests/in_process/cli.rs`)

### Requirement: sluice init actions names the pool and its signer

`sluice init actions` SHALL add `[signers.github]`, naming `sluice.yml`
on the remote's default branch, else `main`, and `[pools.github]`, with
a runner for each system the policy names that GitHub hosts and `setup =
"proto"` where the root holds `.prototools`, to `.config/sluice.toml`
where the policy names no pool on GitHub. It SHALL print what the
operator must still do on GitHub: the app's permission to run workflows.

#### Scenario: A repository with no pool

- **WHEN** `sluice init actions` runs on `main` in a repository whose
  policy names no pool and systems `linux-x64` and `macos-arm64`, and
  whose root holds `.prototools`
- **THEN** it writes both workflows, adds `[signers.github]` with
  `github = { workflow = ".github/workflows/sluice.yml", ref =
  "refs/heads/main" }` and `[pools.github]` with a runner for each
  system and `setup = "proto"`, prints the permission to set, and names
  no environment and no key of the app's
  (`init_actions_writes_both_workflows_and_the_pool` in
  `crates/sluice/tests/in_process/cli.rs`)

#### Scenario: A repository that pins nothing

- **WHEN** the repository's root holds no `.prototools`
- **THEN** `[pools.github]` names no setup
  (`init_actions_names_no_setup_where_nothing_is_pinned` in
  `crates/sluice/tests/in_process/cli.rs`)

#### Scenario: A system GitHub hosts no runner for

- **WHEN** the policy's `[systems]` also names `riscv`, `linux` on
  `riscv64`
- **THEN** `[pools.github]` names no runner for it, and `sluice init
  actions` says GitHub hosts none for it
  (`init_actions_writes_both_workflows_and_the_pool` in
  `crates/sluice/tests/in_process/cli.rs`)

#### Scenario: A policy naming no systems

- **WHEN** the policy names no `[systems]`
- **THEN** `sluice init actions` appends `[systems]` naming `linux-x64`
  with the pool, a runner for it, and says so
  (`init_actions_writes_both_workflows_and_the_pool` in
  `crates/sluice/tests/in_process/cli.rs`)

#### Scenario: A pool already named

- **WHEN** the policy already names a pool on GitHub and its signer,
  under any name, such as `[signers.forge]` and `[pools.forge]`
- **THEN** `sluice init actions` changes neither and writes only the
  workflows, and where the pool names no setup and the repository's
  root holds `.prototools`, it says that the pool's checks run in the
  job's own environment until it names `setup = "proto"`
  (`init_actions_keeps_a_pool_the_policy_names` in
  `crates/sluice/tests/in_process/cli.rs`)

### Requirement: A pool's run is claimed before its job is dispatched

The lead SHALL start a run no live standing host may take on the first
pool the policy lists for its system (107) by writing the run `claimed`
under `pool/<pool>/<n>-<revision>`, and only then dispatching
`sluice.yml` for that claim on the runner the pool names for the system.
The workflow run,
titled `sluice <claim>`, SHALL be the dispatch's proof: a round that
finds one SHALL dispatch nothing more (88; run-life).

#### Scenario: A run for macOS

- **WHEN** a run of `main + #3` needs `macos-arm64`, no live host of it
  has room, and `[pools.forge] runners` names `macos-15` for it
- **THEN** the run is written `claimed` by `pool/forge/<n>-<revision>`
  before one dispatch of `sluice.yml` with that claim and `macos-15`
  (`a_pools_run_is_claimed_before_its_job_is_dispatched` in
  `crates/sluice-conformance/tests/conformance/run_life.rs`)

#### Scenario: The dispatch's answer was lost

- **WHEN** the lead wrote the claim and its dispatch went unanswered, and
  the next round finds a workflow run titled
  `sluice pool/forge/<n>-<revision>`
- **THEN** nothing is dispatched again
  (`a_pools_dispatch_found_done_is_not_made_again` in
  `crates/sluice-conformance/tests/conformance/run_life.rs`)

### Requirement: A pool's claim names one run of one combination

A pool's claim SHALL be named `pool/<pool>/<n>-<revision>`: `<n>` counts
within the branch, and `<revision>` is the first 12 characters of the
combination's revision. A job of another combination SHALL NOT be read as
the claim's, and a claim SHALL be asked of its pool by its name as the
records hold it.

#### Scenario: An earlier branch's job of the same number

- **WHEN** the pool holds the ended workflow run of an earlier branch
  whose claim had this claim's number, with or without a signed result
- **THEN** the round dispatches a job of its own for the claim, and reads
  nothing of the earlier run
  (`an_earlier_branchs_job_of_the_same_number_is_not_this_claims` in
  `crates/sluice-conformance/tests/conformance/run_life.rs`)

#### Scenario: A claim an older sluice wrote

- **WHEN** the records hold a run claimed by `pool/forge/<n>`, a name
  with no revision, whose job still runs
- **THEN** the round finds that job by the claim as it is written, and
  dispatches nothing
  (`a_claim_an_older_sluice_wrote_finds_its_job` in
  `crates/sluice-conformance/tests/conformance/run_life.rs`)

### Requirement: A pool's run is running from its run job's start

A pool's run SHALL be written `running` by the lead from the run job's
own start as the forge gives it, its limit counting from then, and
`ended` and `closed` under its claim by the host that leads the branch,
from what its sign job left. A workflow run the pool lost, cancelled or
timed out before its sign job signed SHALL be a lapsed claim, whose run
ends with no outcome naming the workflow run, where GitHub keeps its
log, and counts toward the runs in a row (88, 77, 115; run-life).

#### Scenario: A run job starts

- **WHEN** the run job of `pool/forge/<n>-<revision>`'s workflow run starts on
  `macos-15`
- **THEN** the run reads `running` from that start, and its end is
  written by the host that leads the branch
  (`a_pools_run_is_running_from_its_run_jobs_start` in
  `crates/sluice-conformance/tests/conformance/run_life.rs`)

#### Scenario: A run job that handed over nothing, run after run

- **WHEN** `pool/forge/<n>-<revision>`'s run job exits before sluice starts, so it
  hands over no report and no why, and its sign job's `sluice job record`
  ends the run, three times in a row
- **THEN** each run counts toward the runs in a row; at the third the
  combination reads failed, each check named not run with "the run job
  kept no report" and where GitHub keeps the workflow run's log, nothing
  is recorded under a key, and no job of the combination is dispatched
  again; a run job whose why says it could not start counts toward
  nothing, run after run
  (`a_pools_runs_recorded_with_no_report_count_toward_the_runs_in_a_row`,
  `a_pools_runs_recorded_lost_count_toward_the_runs_in_a_row` and
  `a_pools_runs_that_could_not_start_count_toward_nothing` in
  `crates/sluice/tests/in_process/cli.rs`)

#### Scenario: A job that signed nothing where the gate names no check

- **WHEN** the gate requires no check by name, and the sign job of
  `main + #1`'s run signs nothing, the run job having kept no report,
  handed over one that names a task, or, for a suite of one command, one
  that names none, three times in a row
- **THEN** each run ends with no outcome for every check of it and counts
  toward the runs in a row; at the third the combination reads failed,
  and no job of it is dispatched again
  (`a_pools_job_that_signed_nothing_for_an_empty_gate_is_sent_again_up_to_the_bound`
  in `crates/sluice/tests/in_process/cli.rs`)

#### Scenario: A cancelled workflow run

- **WHEN** someone cancels the workflow run while its run job runs, the
  first of its combination's runs to lapse
- **THEN** the run ends with no outcome, saying its job ended with no
  record, nothing of it is recorded, nobody is blamed, and a follow-up
  run holds its checks
  (`a_pools_job_ended_with_no_record_is_a_lapsed_claim` in
  `crates/sluice-conformance/tests/conformance/run_life.rs`)

#### Scenario: A lost job names its workflow run

- **WHEN** `pool/forge/11`'s workflow run completes with its sign job
  skipped
- **THEN** its job reads ended with no record, naming the workflow run's
  address, where GitHub keeps its log
  (`the_pools_calls` in `crates/sluice/tests/profiles/forge.rs`)

### Requirement: A run job holds no identity

A run job, the job `checks` of `sluice.yml` and of `sluice-pr.yml`,
SHALL run the combination's checks with no environment, no `id-token`,
no attestations and no secret of sluice's, its permissions `contents:
read` and, where the repository adds it for its own steps, `packages:
write`, and nothing else, so no check can obtain the job's identity
token or the app's key. The repository's own steps MAY name the
repository's own secrets (79, 109; timber 135; record 0119).

#### Scenario: The run job in the template

- **WHEN** `sluice init actions` writes `sluice.yml` and `sluice-pr.yml`
- **THEN** every `checks` job names no environment, no `id-token` and no
  secret
  (`the_run_job_holds_no_identity_and_the_sign_job_runs_no_check` in
  `crates/sluice/src/profiles/github/workflows.rs`)

#### Scenario: A run job whose token writes the repository's packages

- **WHEN** `sluice.yml`'s `checks` job's `permissions` hold `packages:
  write` after `contents: read`, and the file is otherwise as this
  sluice writes it
- **THEN** `sluice init actions` reads it as sluice writes it and
  `--force` keeps the line, and the same file with `id-token: write`
  there instead differs
  (`init_actions_takes_the_run_jobs_packages_write_alone` in
  `crates/sluice/tests/in_process/cli.rs`)

### Requirement: A sign job runs none of the combination's code

A sign job, which needs the run job and runs whatever that came to,
SHALL run none of the combination's code and write nothing. Its one step
SHALL be `boomdrivedev/sluice-action/sign`, its permissions `contents:
read`, `actions: read`, `id-token: write` and `attestations: write`,
with no environment and no secret. `sluice job sign` SHALL keep of the
run job's report only the keys the combination's tree bears out (78,
109; `a-launched-run-runs-in-one-job-and-is-signed-in-another@f2ca38c4e15a`).

What a sign job runs, what it installs and where its credentials go SHALL
come from the commit that its workflow runs from, `GITHUB_SHA`, and from the
policy there, whichever branch the run is of: the push that `[cache]` names,
the checkout that it runs in and that checkout's settings, and the setup with
its versions, which `sluice job setup --event <e> --sign` answers. The policy
at the run's base SHALL say what the gate asks of the run. Where that commit
has no policy, or one that does not name the run's pool, the sign job SHALL
answer no setup, push nothing and sign the run
(`a_sign_job_of_a_pool_that_its_own_commit_does_not_name_signs` in
`crates/sluice/tests/in_process/pool_hand_over.rs`).

#### Scenario: A run of another branch

- **WHEN** `sluice.yml` runs on `main` for a run of the branch `x`, and the
  policies of `main` and `x` each name a push and a setup of their own
- **THEN** the sign job runs the push of `main` in a checkout of `main`'s
  commit and installs the setup of `main`, at the version pinned there
  (`a_sign_job_pushes_by_the_commit_its_workflow_runs_from` and
  `a_sign_job_installs_the_setup_of_the_commit_its_workflow_runs_from` in
  `crates/sluice/tests/in_process/pool_hand_over.rs`)

#### Scenario: The sign job in the template

- **WHEN** `sluice init actions` writes `sluice.yml`
- **THEN** its `sign` job alone names `id-token: write`, names no
  environment and no secret, and its one step is
  `boomdrivedev/sluice-action/sign@v1`
  (`the_run_job_holds_no_identity_and_the_sign_job_runs_no_check` in
  `crates/sluice/src/profiles/github/workflows.rs`)

#### Scenario: A key the tree does not bear out

- **WHEN** a run job's report names a pass of `cli:build` under a key
  the combination's tree does not bear out
- **THEN** `sluice job sign` leaves that key out of the statement, and
  the check reads as left without a result, a follow-up run holding it,
  whatever tag the branch's gate names
  (`job_sign_signs_only_what_the_tree_bears_out` and
  `job_record_leaves_a_key_the_tree_does_not_bear_out_without_a_result`
  in `crates/sluice/tests/in_process/cli.rs`;
  `a_run_jobs_kept_proof_proves_its_keys_and_no_forged_one` in
  `crates/sluice/tests/profiles/moon.rs`)

### Requirement: The host that leads the branch records a pool's run from its workflow run

Before a branch's round, the host that leads it SHALL record each run
of a pool on GitHub whose workflow run completed with its sign job done,
from the newest artifact `sluice-signed` of that workflow run whose bundle
the pool's signer signed of that very run. It SHALL record the signed result
whole with the run's end: the parts of the envelope, and beside them the
bundle without its `dsseEnvelope`, as JSON in base64. A landing SHALL verify
it again from that record alone, on any computer. Where no bundle counts, the
run SHALL end with no outcome, saying why
(`the-leading-host-records-a-pools-signed-result`).

A bundle whose rest has more than 64,000 characters SHALL be refused by the
sign job, which fails with the number, and by the host, which ends the run as
`RunLost` with the reason `result_refused`. It SHALL never be cleaned or cut.

What GitHub answers in place of an artifact SHALL be in the branch's status
with its words from the first time. An artifact that is gone, 404 or 410,
also when it is asked for again a minute later, SHALL end the run as `RunLost`
with the reason `result_refused`, counting among the three runs in a row with
no outcome. An answer that refuses the app, 401 or a 403 that is no rate limit,
SHALL leave the run waiting, with nobody blamed, until the right is there or
the work is withdrawn. No answer, a 5xx and a rate limit SHALL be waited out.

The statement SHALL name
the checks that the run was given and the revision that the affected ones
were taken against. A result SHALL count only where those checks hold each
one that the host gives the run, and that revision is none or the host's own
(`a_result_of_a_run_given_less_counts_for_nothing` in
`crates/sluice/tests/in_process/pool_hand_over.rs`). Each job SHALL refuse a
runner that the policy at the run's base does not name for the run's system.
Where `GITHUB_SHA` has a policy, the sign job SHALL sign only if one of that
policy's pools on GitHub, by whatever name, names the runner for that system
(`a_sign_job_signs_no_run_of_another_runner` in
`crates/sluice/tests/in_process/pool_hand_over.rs`).

#### Scenario: A run that ended signed

- **WHEN** `pool/forge/10`'s workflow run completed, its sign job done,
  and it keeps `sluice-signed`
- **THEN** its bundle is read from that artifact, the archive asked with the
  token and then at its signed address with none; a run still going, and one
  whose sign job failed, hand over nothing
  (`a_signed_result_is_read_from_the_runs_artifact_and_verified` in
  `crates/sluice/src/profiles/github/actions.rs`)

#### Scenario: A bundle another identity signed

- **WHEN** the bundle the run keeps was signed by a workflow other than
  the pool's signer's
- **THEN** its signed result counts for nothing, and the run ends with no
  outcome (`a_signed_result_is_read_from_the_runs_artifact_and_verified` in
  `crates/sluice/src/profiles/github/actions.rs`)

#### Scenario: A landing on another computer

- **WHEN** a computer that never saw the artifact reads a signed result from
  the store's events, and then the same with one character of its proof changed
- **THEN** the first verifies as the bundle itself does, and the second counts
  for nothing
  (`a_workflows_signature_is_verified_again_from_the_events_alone` in
  `crates/sluice/src/profiles/branch_git/tests.rs`)

#### Scenario: A signed result that is not to be had

- **WHEN** GitHub answers for its artifact with 403, then with nothing, and
  then twice with 410, more than a minute apart
- **THEN** the run waits through the first two, and is lost as refused at the
  last (`a_run_whose_signed_result_is_gone_is_lost_and_any_other_waits` in
  `crates/sluice/tests/in_process/pool_hand_over.rs`)

### Requirement: A host that cannot ask a pool gives it no run

A host that leads a branch and can ask no pool of a kind, such as one with no
app for GitHub, SHALL choose no such pool for a run, SHALL write no run as sent
to it, and SHALL say why in the branch's status. A read of a job that such a
host cannot make SHALL be an error, and SHALL lapse no claim.

#### Scenario: A lead with no app

- **WHEN** the lead can ask no pool, and a run waits that only the pool can take
- **THEN** no job starts, the run stays open, and the status says that the host
  cannot ask the pool; once it can, the run goes there
  (`a_lead_that_cannot_ask_a_pool_sends_it_no_run` in
  `crates/sluice-conformance/tests/conformance/run_life.rs`)

### Requirement: sluice job run records nothing

`sluice job run --claim <c> --branch <b>` SHALL make the claimed run's
checkout at its combination, fetching the combination's own ref, run its
checks under the branch's policy at its revision, and write the run's
report and moon's manifests to a directory the job uploads. It SHALL
record nothing, write no state and hold no key (82, 88).

#### Scenario: A run job records nothing

- **WHEN** `sluice job run --claim pool/forge/4 --branch main` runs in a
  scratch clone of a repository whose `main` has that claim
- **THEN** it writes the report and the manifests to its directory, and
  neither `refs/sluice/state/main` nor any `refs/sluice/runs/` ref moved
  (`job_run_writes_its_report_and_records_nothing` in
  `crates/sluice/tests/in_process/cli.rs`)

### Requirement: sluice job record writes the run's end only under a claim that holds it

`sluice job record --claim <c> --branch <b> --bundle <file>` SHALL add
the bundle to the signer's ref and write the run `ended` and `closed`
under the claim, and SHALL refuse, writing nothing, where the claim no
longer holds the run (77; run-life).

#### Scenario: A record under a claim that lapsed

- **WHEN** `sluice job record` runs for `pool/forge/4` after the lead
  ended that run as lapsed
- **THEN** it exits non-zero, saying the claim no longer holds the run,
  and the run's written end is unchanged
  (`job_record_under_a_lapsed_claim_is_refused` in
  `crates/sluice/tests/in_process/cli.rs`)

### Requirement: Each job of a pool's workflows is one step of sluice's action

Each job that `sluice init actions` writes SHALL hold one step of
sluice's own action: `sluice-action@v1` in each run job, then the room
for the repository's own steps, and `sluice-action/sign@v1` in the sign
job, at the pool's `action` commit while sluice's release is stuck. No
job SHALL install Nix, sluice or a setup, or run a command of sluice's
(`a-tool-runs-in-a-workflow-only-as-one-step-of-its-own-action@12e7e66d6bbd`,
`sluice-runs-in-a-workflow-by-its-own-action@fbaccfb06e52`).

#### Scenario: The pool's workflow

- **WHEN** `sluice init actions` writes `sluice.yml`
- **THEN** its `checks` job runs on a dispatch alone, on the runner the
  dispatch names, and holds the one step `uses:
  boomdrivedev/sluice-action@v1` with `id: sluice`, then its `#
  sluice:` lines; its `sign` job needs `checks`, runs unless the
  workflow run is cancelled, on a dispatch and on the end of a
  `sluice-pr` run, and holds the one step `uses:
  boomdrivedev/sluice-action/sign@v1`; and no line of it names `nix`,
  `curl`, `sluice job`, `actions/checkout` or `actions/attest`
  (`each_job_is_one_step_of_sluices_action` in
  `crates/sluice/src/profiles/github/workflows.rs`)

#### Scenario: A stuck release's commit

- **WHEN** the pool's `github` table names `action =
  "1d8f0b597d684172bf3a7cf15592889d1210b481"`
- **THEN** `sluice init actions` writes both workflows with each step of
  sluice's action at that commit, and refuses an `action` that names a
  commit by less than its full hash, writing nothing
  (`init_actions_names_the_action_at_the_commit_the_pool_names` in
  `crates/sluice/src/profiles/github/actions.rs`;
  `a_stuck_release_names_the_action_at_its_commit` in
  `crates/sluice/src/profiles/github/workflows.rs`)

#### Scenario: The pull requests' workflow

- **WHEN** the pool's runners name `linux-x64` on `ubuntu-24.04` and
  `linux-arm64` on `ubuntu-24.04-arm`, and `sluice init actions` writes
  `sluice-pr.yml`
- **THEN** its `checks` job runs once for each system on its runner,
  and holds the one step `uses: boomdrivedev/sluice-action@v1` with `id:
  sluice` and the input `system` naming that system, then its `#
  sluice:` lines
  (`each_job_is_one_step_of_sluices_action` in
  `crates/sluice/src/profiles/github/workflows.rs`)

### Requirement: A pool on GitHub names the setup of its machines

`[pools.<name>] setup` SHALL name the setup of a pool on GitHub's
machines: one name, or a list of names in the order of their install,
each once, of the setups sluice knows, `proto`, `nix` and `devenv`.
sluice SHALL refuse the policy where a pool's `setup` names another,
names one twice or is of another form, or where a CodeBuild pool names
a setup, naming the setups it knows
(`a-pool-names-the-setup-of-its-machines@51b44af9a58d`).

#### Scenario: One setup

- **WHEN** `[pools.github]` names `setup = "proto"`
- **THEN** the policy reads, the pool's setup `proto`
  (`a_pool_on_github_names_its_setup` in
  `crates/sluice-core/src/policy.rs`)

#### Scenario: A pool that names no setup

- **WHEN** `[pools.github]` names no `setup`
- **THEN** the policy reads, the pool naming no setup
  (`a_pool_on_github_names_its_setup` in
  `crates/sluice-core/src/policy.rs`)

#### Scenario: A setup sluice does not know

- **WHEN** `[pools.github]` names `setup = ["proto", "bun"]`
- **THEN** the policy is refused, naming `[pools.github] setup`, `bun`,
  and `proto`, `nix` and `devenv`
  (`a_setup_sluice_does_not_know_is_refused` in
  `crates/sluice-core/src/policy.rs`)

#### Scenario: A CodeBuild pool

- **WHEN** `[pools.codebuild]` names `setup = "proto"`
- **THEN** the policy is refused, saying that only a pool on GitHub
  names a setup
  (`a_setup_sluice_does_not_know_is_refused` in
  `crates/sluice-core/src/policy.rs`)

### Requirement: A pool's setup reaches each later step of its job

The setup a pool on GitHub names SHALL be the job machine's, not the
action's step alone: sluice's action SHALL add the setup's folders to
the job's `PATH` through `GITHUB_PATH`, proto's shims and bin folders
for `proto`, only once it has installed the setup and checked each
digest, so that each later step of the job runs with the setup
(`a-pool-names-the-setup-of-its-machines@51b44af9a58d`).

#### Scenario: A later step of the job

- **WHEN** `[pools.github]` names `setup = "proto"`, the checkout's
  `.prototools` pins a release of moon, and a step of the repository's
  own, between the `checks` job's `# sluice:` lines, runs `moon
  --version`
- **THEN** it prints the release that `.prototools` pins, since the step
  follows sluice's action in the job
  (`each_run_job_leaves_room_for_the_repositorys_own_steps` in
  `crates/sluice/src/profiles/github/workflows.rs`) and the action put
  proto's shims and bin folders on the job's `PATH` (the action's own
  test, in `boomdrivedev/sluice-action`, out of this change)

### Requirement: sluice job setup names the setup a pool's job installs

`sluice job setup --branch <b>` SHALL answer the setups that the tree
under test names for the pool of `--claim <c>`, or with no claim for the
branch's one pool on GitHub: each in order, with each release it
installs, its version and archives with their SHA-256, the command that
enters it, or the earlier setup that gives it, as `known-setups` resolves
them. It SHALL write nothing, and SHALL exit 1 with why where the
branch's policy names no such pool on GitHub.

#### Scenario: A claimed run

- **WHEN** `pool/github/4` holds the run of a combination of `main`
  whose policy names `[pools.github]` with `setup = ["nix", "proto"]`,
  its tree names no version of proto, and `sluice job setup --claim
  pool/github/4 --branch main --json` runs
- **THEN** it prints one JSON document naming the pool `github` and, in
  order, `nix`, installing Nix 2.36.0, and `proto`, installing proto
  0.64.2, each release with its archive and SHA-256 for Linux on x86_64,
  Linux on arm64 and macOS on arm64, neither given by another nor
  entered by a command, and exits 0; the records of `main` are as they
  were (`job_setup_names_the_pools_setup` in
  `crates/sluice/tests/in_process/cli.rs`)

#### Scenario: One line for each setup

- **WHEN** the same pool's setup is asked with no `--json`
- **THEN** it prints `nix 2.36.0` and then `proto 0.64.2`, one to a line
  (`job_setup_names_the_pools_setup` in `crates/sluice/tests/in_process/cli.rs`)

#### Scenario: A setup that an earlier one gives

- **WHEN** `[pools.github]` names `setup = ["devenv", "proto"]`
- **THEN** `devenv` installs Nix 2.36.0 and devenv 2.4.0 and is entered
  by `devenv print-dev-env`, and `proto` is given by `devenv` and
  installs nothing; with no `--json` it prints `devenv 2.4.0, with nix
  2.36.0` and then `proto, given by devenv`
  (`job_setup_names_the_pools_setup` in `crates/sluice/tests/in_process/cli.rs`)

#### Scenario: A pull request's head

- **WHEN** `main`'s policy names one pool on GitHub, `[pools.github]`,
  with `setup = "proto"`, a pull request's head names that pool with no
  setup, and `sluice job setup --head <the head> --branch main --json`
  runs
- **THEN** it prints `{"pool":"github","setup":[]}` and exits 0
  (`job_setup_of_a_head_reads_the_heads_tree` in
  `crates/sluice/tests/in_process/cli.rs`)

#### Scenario: Neither a claim nor a head

- **WHEN** `sluice job setup --branch main` runs in a clone whose `HEAD`
  is a pull request's head, as sluice's action makes it, and that head
  names `setup = "proto"` where `main` names none
- **THEN** it prints `proto 0.64.2`, the head's setup, and exits 0

#### Scenario: A claim that holds no run

- **WHEN** `main`'s policy names `[pools.github]`, no run of `main` is
  held under `pool/github/9`, and `sluice job setup --claim
  pool/github/9 --branch main` runs
- **THEN** it prints nothing on its standard output, says that no run of
  `main` is held under `pool/github/9`, and exits 1

#### Scenario: A claim of a pool the policy does not name

- **WHEN** `sluice job setup --claim pool/other/4 --branch main` runs
  and `main`'s policy names no pool `other` on GitHub
- **THEN** it prints nothing on its standard output, says that `main`'s
  policy names no pool `other` on GitHub, and exits 1
  (`job_setup_names_the_pools_setup` in `crates/sluice/tests/in_process/cli.rs`)

### Requirement: A pool's job on GitHub enters its setup in place of the toolchain

On a pool on GitHub, `sluice job run` SHALL equip the checkout with the
setups that the tree under test names, in place of `[tests] toolchain`,
by the one command `known-setups` gives the chain, `devenv print-dev-env`
for `devenv`; the run keeps the job's `PATH` and `PROTO_HOME`. With no
setup there SHALL be no toolchain step. A host's run, and a CodeBuild
pool's, SHALL keep `[tests] toolchain`
(`a-pool-names-the-setup-of-its-machines@6ba3a963658c`).

#### Scenario: A pool that names proto

- **WHEN** `main`'s policy names `[tests] toolchain = ["devenv",
  "print-dev-env"]` and `[pools.github]` with `setup = "proto"`, and
  `sluice job run --claim pool/github/4 --branch main` starts the
  claimed run
- **THEN** the run is equipped with no toolchain step, and `devenv` is
  not run
  (`job_run_on_a_pool_on_github_enters_its_setup_in_place_of_the_toolchain`
  in `crates/sluice/tests/in_process/cli.rs`)

#### Scenario: A pool that names devenv

- **WHEN** `[pools.github]` names `setup = "devenv"` and `[tests]
  toolchain` names `["direnv", "export", "bash"]`
- **THEN** the run's toolchain step runs `devenv print-dev-env`, and
  not the policy's toolchain
  (`job_run_on_a_pool_on_github_enters_its_setup_in_place_of_the_toolchain`
  in `crates/sluice/tests/in_process/cli.rs`)

#### Scenario: A chain of devenv and proto

- **WHEN** `[pools.github]` names `setup = ["devenv", "proto"]`, or
  `setup = ["proto", "devenv"]`, and `[tests] toolchain` names
  `["direnv", "export", "bash"]`
- **THEN** the run's toolchain step runs `devenv print-dev-env` alone
  (`job_run_on_a_pool_on_github_enters_its_setup_in_place_of_the_toolchain`
  in `crates/sluice/tests/in_process/cli.rs`)

#### Scenario: A host's run

- **WHEN** `main`'s policy names `[tests] toolchain = ["devenv",
  "print-dev-env"]` and `[pools.github]` with `setup = "proto"`, and
  `sluice exec main` runs main's checks on a host
- **THEN** its run's toolchain step runs `devenv print-dev-env`, as
  `[tests] toolchain` names
  (`a_hosts_run_keeps_the_toolchain_where_its_pool_names_a_setup` in
  `crates/sluice/tests/in_process/exec.rs`)

### Requirement: A run on its own machine runs its checks under the open executor

`sluice job run --own-machine` SHALL hold a policy's `sandbox` and
network limit by the machine and run its checks under the open
executor, each result under `open:1`, telling no check it is offline;
`sluice job release --own-machine` SHALL run the release command so. Without the flag, each SHALL keep the policy's executor.
(`a-pools-runner-holds-the-sandbox-as-the-runs-own-machine@09f8c603e3f9`,
`a-release-command-runs-under-its-checks-executor-and-may-run-again@609ca25759ff`)

#### Scenario: A sandboxed policy on the run's own machine

- **WHEN** `sluice job run --own-machine` starts the run a claim holds of
  a branch whose policy names `[executor] kind = "sandbox"` and
  `network = "localhost"`
- **THEN** each check runs with no sandbox around it, its command gets
  no `PROTO_OFFLINE`, and the report's executor reads `open`, not
  confined, holding no network, under the grant `open:1`
  (`a_run_on_its_own_machine_runs_under_the_open_executor` in
  `crates/sluice/src/profiles/checks.rs`)

#### Scenario: The release command on the run's own machine

- **WHEN** `sluice job release --own-machine` releases the checkout of
  that run, and the policy names a release command
- **THEN** it binds the instance `sluice job run --own-machine` bound, on
  the run's own machine, and the release command runs with no sandbox
  around it and no `PROTO_OFFLINE`
  (`a_job_release_on_its_own_machine_binds_its_instance_so` in
  `crates/sluice/src/job.rs`; `a_release_on_its_own_machine_runs_open`
  in `crates/sluice/src/profiles/checks.rs`)

#### Scenario: A run job's machine that is not its own

- **WHEN** `sluice job run` starts the same run with no `--own-machine`
  on Linux
- **THEN** the run is refused before anything runs, saying the sandbox
  is not built on this host yet, as on any Linux host
  (`a_run_on_a_shared_machine_keeps_the_policys_executor` in
  `crates/sluice/src/profiles/checks.rs`)

#### Scenario: A release on a machine that is not its own

- **WHEN** `sluice job release` releases a checkout with no
  `--own-machine`
- **THEN** it binds the machine as the host's settings read it, and the
  release command runs under the executor the policy names, on macOS in
  the sandbox
  (`a_job_release_on_its_own_machine_binds_its_instance_so` in
  `crates/sluice/src/job.rs`)

#### Scenario: A pool's results beside a sandboxed host's

- **WHEN** a key holds a fail of `a:test` that deneb ran under the
  sandbox, and a run on its own machine passes it, on a branch with
  `flaky = "fail"`
- **THEN** the run reads the test passed, and names no flake, since the
  two results are under two grants
  (`a_fail_under_another_grant_is_never_weighed_against_a_pass` in
  `crates/sluice-conformance/tests/conformance/verdicts.rs`)

### Requirement: A run on its own machine refuses a memory limit the runner cannot hold

A run that `sluice job run --own-machine` starts under a policy naming a
memory limit SHALL be refused before anything runs, naming the limit, as
on any host, and the job's directory SHALL say why and hold no report.
A policy naming the container executor SHALL be refused as before. A
network limit SHALL refuse nothing there.
(`a-pools-runner-holds-the-sandbox-as-the-runs-own-machine@09f8c603e3f9`,
`a-run-is-recorded-with-what-its-executor-enforced@7fb45d1de721`)

#### Scenario: A memory limit, and the container executor

- **WHEN** the policy names a memory limit, or `kind = "container"`,
  and `sluice job run --own-machine` starts its run
- **THEN** nothing of the run runs, and its refusal names the memory
  limit, or the container executor not built yet
  (`a_run_on_its_own_machine_refuses_a_memory_limit_and_holds_the_network`
  in `crates/sluice/src/profiles/checks.rs`)

#### Scenario: A network limit on the run's own machine

- **WHEN** the policy names `network = "denied"` or `"localhost"`, its
  executor `sandbox`, `open` or none, and `sluice job run --own-machine`
  starts its run
- **THEN** the run is not refused, and runs under the open executor
  (`a_run_on_its_own_machine_refuses_a_memory_limit_and_holds_the_network`)

#### Scenario: A network the open executor cannot hold

- **WHEN** the policy names `kind = "open"` and `network = "localhost"`,
  and a run starts with no `--own-machine`, on a machine that outlives it
- **THEN** nothing of the run runs, and its refusal names the network
  (`the_open_executor_refuses_what_it_cannot_hold`)

### Requirement: sluice's action runs on the run's own machine only on GitHub's runners

sluice's action SHALL pass `--own-machine` to `sluice job run` and to
`sluice job release` only where `RUNNER_ENVIRONMENT` is `github-hosted`,
a runner GitHub makes for the one job, and to neither on a self-hosted
runner, whose run keeps the policy's executor. No workflow
`sluice init actions` writes SHALL name it
(`a-pools-runner-holds-the-sandbox-as-the-runs-own-machine@0ca915b0a864`,
`a-tool-runs-in-a-workflow-only-as-one-step-of-its-own-action@12e7e66d6bbd`).

#### Scenario: The workflows

- **WHEN** `sluice init actions` writes `sluice.yml` and `sluice-pr.yml`
- **THEN** each `checks` job holds sluice's action as its one step, with
  no input naming the machine, and no line runs `sluice job`
  (`each_job_is_one_step_of_sluices_action` in
  `crates/sluice/src/profiles/github/workflows.rs`)

#### Scenario: A runner GitHub hosts, and a self-hosted one

- **WHEN** sluice's action runs a `checks` job on a runner whose
  `RUNNER_ENVIRONMENT` is `github-hosted`, and on a self-hosted runner
- **THEN** its `sluice job run` and its `sluice job release` pass
  `--own-machine` on the first and not on the second (the action's own
  test, in `boomdrivedev/sluice-action`, out of this change)

### Requirement: sluice's action keeps no cache

sluice's action SHALL restore no cache that an earlier run saved and save
none that a later run restores, for sluice's release, the setups it
installs and the checks, so no check writes into another run
(`a-pools-runner-holds-the-sandbox-as-the-runs-own-machine@0ca915b0a864`,
`a-pool-names-the-setup-of-its-machines@51b44af9a58d`).

#### Scenario: The workflows

- **WHEN** `sluice init actions` writes `sluice.yml` and `sluice-pr.yml`
- **THEN** no job holds a step of sluice's but sluice's action, so none
  uses `actions/cache` or a setup action's cache
  (`each_job_is_one_step_of_sluices_action` in
  `crates/sluice/src/profiles/github/workflows.rs`)

#### Scenario: The action's steps

- **WHEN** sluice's action installs sluice's release and the pool's
  setup, and runs the checks
- **THEN** none of its steps restores or saves a cache (the action's own
  test, in `boomdrivedev/sluice-action`, out of this change)

### Requirement: Only the commands that run a check or a release take --own-machine

Of the `sluice job` commands, `run` and `release` SHALL take
`--own-machine`, by one flag with one meaning. `setup`, `sign` and
`record`, which run no check and no release command, SHALL take none,
and SHALL bind the machine as the host's settings read it
(`a-pools-runner-holds-the-sandbox-as-the-runs-own-machine@0ca915b0a864`,
`a-launched-run-runs-in-one-job-and-is-signed-in-another@f2ca38c4e15a`).

#### Scenario: A command that runs nothing of the run

- **WHEN** `sluice job setup`, `sluice job sign` or `sluice job record`
  is given `--own-machine`
- **THEN** it is refused as a flag it does not take, and run without it,
  it binds the machine as the host's settings read it
  (`only_run_and_release_take_the_runs_own_machine` in
  `crates/sluice/src/job.rs`)

### Requirement: sluice job setup refuses a version the setup crate does not hold

Where the tree under test names a version of a
setup that the pool installs, and sluice's setup crate does not hold
that version's release, `sluice job setup` SHALL print nothing on its
standard output, say which setup, version and file, and the version the
crate holds, and exit 1, so sluice's action installs nothing
(`a-pool-names-the-setup-of-its-machines@6ba3a963658c`, point 6).

#### Scenario: A proto the crate does not hold

- **WHEN** `pool/github/4` holds the run of a combination whose policy
  names `[pools.github]` with `setup = "proto"` and whose `.prototools`
  holds `proto = "0.63.1"`, and `sluice job setup --claim pool/github/4
  --branch main --json` runs
- **THEN** it prints nothing on its standard output, says that
  `.prototools` names proto 0.63.1 and that sluice holds proto 0.64.2,
  and exits 1
  (`job_setup_refuses_a_version_the_setup_crate_does_not_hold` in
  `crates/sluice/tests/in_process/cli.rs`)

#### Scenario: The same version given by an earlier setup

- **WHEN** that combination names `setup = ["devenv", "proto"]` for the
  pool, and its `.prototools` holds `proto = "0.63.1"`
- **THEN** it answers with `proto` given by `devenv`, and exits 0
  (`job_setup_refuses_a_version_the_setup_crate_does_not_hold` in
  `crates/sluice/tests/in_process/cli.rs`)

### Requirement: sluice reads a pool's run by the job names its workflow writes

sluice SHALL find a pool's run job and sign job in GitHub's run of
`sluice.yml` by the names that `sluice.yml`, as `sluice init actions`
writes it, gives them, and by no other name. The run job is the job
that holds the room for the repository's own steps, and the sign job is
the job that needs it. So a run of the workflow that `sluice init
actions` writes reads `running` from its run job's start.

#### Scenario: A run of the workflow sluice init actions writes

- **WHEN** `sluice init actions` writes `sluice.yml`, and GitHub's run
  of it titled `sluice pool/forge/7` lists each of its jobs by the name
  the workflow gives it, the run job started at `2026-11-16T09:00:00Z`
  and the sign job queued
- **THEN** the pool reads `pool/forge/7`'s job running since
  `2026-11-16T09:00:00Z`, and, once every job of that run succeeded,
  ended and recorded
  (`a_run_of_the_workflow_init_actions_writes_reads_back` in
  `crates/sluice/src/profiles/github/actions.rs`)

#### Scenario: A template that names its run job checks

- **WHEN** the template of `sluice.yml` names the job that holds the
  room for the repository's own steps `checks`, and its job `sign`
  needs `checks`
- **THEN** sluice reads the run job as `checks` and the sign job as
  `sign`
  (`the_run_and_sign_jobs_are_named_by_the_template` in
  `crates/sluice/src/profiles/github/workflows.rs`)

### Requirement: A pool's setup is read from the tree under test

sluice SHALL read a pool's `setup`, and the version of each setup, from
the tree under test: a claimed run's combination, or a pull request's
head. It SHALL read the pool's other keys, and the gate, from the
branch's current revision, so no submission changes the checks that
judge it (`a-pool-names-the-setup-of-its-machines@6ba3a963658c`,
`a-branchs-gate-is-read-from-its-current-revision@53ce3bf5686b`).

#### Scenario: An older branch takes in a main that names a setup

- **WHEN** `bolt/x`'s policy names `[pools.github]` with no setup and
  `[tests] toolchain = ["devenv", "print-dev-env"]`, `main`'s names
  `setup = "proto"` for that pool, and `bolt/x` takes `main` in
- **THEN** the first job of that combination is answered `proto` by
  `sluice job setup`, and its `sluice job run` starts the run with no
  toolchain step

#### Scenario: A submission that brings a new setup

- **WHEN** `main` names `setup = "proto"`, and #1's tree names `setup =
  "devenv"`
- **THEN** the job of `main + #1` is answered `devenv`, and the run's
  toolchain step runs `devenv print-dev-env`

#### Scenario: A submission that changes its gate beside its setup

- **WHEN** #1's tree names a new setup, and also another `require` for
  `main` and another runner for the pool
- **THEN** the job starts on the runner that `main` names, and the run
  is given the checks that `main` requires

#### Scenario: A pull request's head

- **WHEN** `main` names no setup for its pool, a pull request's head
  names `setup = "devenv"`, and `sluice job run --head <the head>
  --branch main` runs
- **THEN** the run's toolchain step runs `devenv print-dev-env`

#### Scenario: Another part of the tree's policy cannot be read

- **WHEN** the tree names `setup = "proto"` for the pool, and a key
  elsewhere in its policy that sluice does not know
- **THEN** the setup is read as `proto`

### Requirement: A tree whose setup cannot be read starts no job

Before it starts a job on a pool on GitHub, sluice SHALL read the setup
that the combination names. Where the tree names a setup that sluice does
not list, or names no such pool, it SHALL start no job, and the
combination SHALL fail the settings check
(`a-candidate-whose-tree-gives-no-readable-gate-fails-the-settings-check@61672927766c`).

#### Scenario: A setup that sluice does not list

- **WHEN** #1's tree names `setup = "bun"` for the pool `github`, whose
  setup at `main` is `proto`, and the host that leads `main` reaches it
- **THEN** no job starts, #1 fails the settings check, which names
  `.config/sluice.toml`, `[pools.github] setup`, `bun` and the setups
  that sluice knows, its sender is told, no fault of `pool/github` is
  kept, and the queue goes on with #2

#### Scenario: A tree that does not name the pool

- **WHEN** #1's tree renames `[pools.github]` to `[pools.actions]`
- **THEN** no job starts, and #1 fails the settings check, which says
  that the policy at the combination's revision names no pool `github`

#### Scenario: Another run in the same round

- **WHEN** #1's combination on `main` names `bun`, and a check asked for
  at `main`'s landed revision, which names `proto`, waits for its job in
  the same pool
- **THEN** the asked check's job starts

#### Scenario: A CodeBuild pool

- **WHEN** the branch's pool is on CodeBuild, and the combination's tree
  names no pool of that name
- **THEN** the job starts, since no setup is read for that pool

### Requirement: An asked check whose tree's setup cannot be read is a fault

A check asked for at a revision that has landed is brought by no
submission. Where that revision's tree names no setup that sluice can
read for the pool, sluice SHALL start no job. It SHALL keep the fault
under `pool/<pool>` with the step `setup` and why, blame no submission,
and go on with the round
(`a-run-whose-gate-never-started-blames-no-one@37faf01a03a0`).

#### Scenario: The landed revision names a setup that sluice does not list

- **WHEN** a check is asked for at a landed revision whose tree names
  `setup = "bun"` for the pool `github`
- **THEN** no job starts, `sluice status main` names `pool/github`, the
  step `setup`, `bun` and the setups that sluice knows, and the operator
  is warned

### Requirement: A pool's job says why its tree's setup cannot be read

Where the setup of the tree under test cannot be read, `sluice job setup`
SHALL print nothing on its standard output, say why and exit 1. `sluice
job run` SHALL start nothing and hand over why, "could not start: " and
the words, so the run is one that could not start.

#### Scenario: A pull request's head

- **WHEN** a pull request's head names `setup = "bun"`, and `sluice job
  setup --head <the head> --branch main` runs
- **THEN** it prints nothing on its standard output, names `bun` and the
  setups that sluice knows, and exits 1

#### Scenario: A run job

- **WHEN** `sluice job run` starts the run of a tree that names `bun`
- **THEN** no check runs, `why` begins "could not start: " and names
  `bun`, no report is kept, and it exits 3

### Requirement: A run job's report never says that a check is unaffected

A check that a pool's run was given and that its job signed nothing for
SHALL have no outcome, whatever the run job's report says, since the
combination's code ran beside it. Only the leading host's own affected
reading SHALL say that the combination cannot change a check.

#### Scenario: A report that passed and named no check

- **WHEN** `bolt/x` requires `a:test`, `#2` changes `a/lib`, and the run
  job hands over a report that passed, names no task, and has nothing
  signed
- **THEN** `a:test` has no outcome, a job of a follow-up run holds it,
  and nothing lands before `a:test` passes signed
  (`a_run_jobs_report_never_passes_an_unsigned_check` in
  `crates/sluice-conformance/tests/conformance/run_life/pool_reading.rs`)

### Requirement: A run job hands over the step its start failed at

Where a run job's run could not start, its directory SHALL hold `why`,
which says so with the step's words, and `step`, one line that names the
step: `equip`, `runner`, `executor`, `checkout`, `room`, `setup` or
`start`. Whoever records the run SHALL read both. With no `step`, or one
that is not in the list, sluice SHALL take the step as `start`.

#### Scenario: Equipping fails in the run job

- **WHEN** `sluice job run --claim pool/forge/4-4f2c9e1b7a30 --branch
  main` runs, and `proto install` could not be run
- **THEN** its directory holds `why`, "could not start: proto install:
  could not be run: No such file or directory", and `step`, `equip`, and
  it exits 3

#### Scenario: The checkout cannot be made

- **WHEN** the claimed run's checkout cannot be made on the pool's
  machine
- **THEN** `step` holds `checkout`, and `why` holds the error's words

#### Scenario: The setup of the tree cannot be read

- **WHEN** `sluice job run` starts the run of a tree that names `setup =
  "bun"` for the pool, which sluice does not list
- **THEN** `step` holds `setup`, `why` begins "could not start: " and
  names `bun`, and it exits 3

#### Scenario: A run job of an older sluice

- **WHEN** a run job hands over `why` alone, saying that it could not
  start
- **THEN** the record keeps the pool's fault with the step `start` and
  those words

#### Scenario: A run that was lost

- **WHEN** `why` says that the run's executor stopped before it reported
- **THEN** no fault is kept, any fault of that pool on that system ends,
  and the run counts toward the runs in a row

### Requirement: A setup that could not be installed is a run that could not start

A run job whose directory holds no report, a `why` and the step `setup`
SHALL be recorded as a run that could not start: a setup of the pool's
machine could not be installed, or `sluice job setup` failed. It SHALL
be kept as the pool's fault with the step `setup` and the words of
`why`, blame no submission and count toward no runs in a row. A job that
leaves no `why` SHALL stay a lapsed claim.

#### Scenario: A setup's archive has another digest

- **WHEN** a run job hands over `step`, `setup`, and `why`, "could not
  start: the archive of proto 0.64.2 has another SHA-256", four times in
  a row
- **THEN** `sluice status main` names `pool/forge`, `setup` and those
  words, no submission is blamed, and the runs in a row stay at 0

#### Scenario: A job that stopped before it could say why

- **WHEN** the run job hands over neither a report nor a `why`
- **THEN** the run ends as a lapsed claim, with "the run job kept no
  report", and counts toward the runs in a row
