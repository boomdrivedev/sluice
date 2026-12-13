## Context

See proposal.md for why. The code that decides today:

- `choose` in `crates/sluice/src/profiles/checks.rs` maps the policy's
  `[executor] kind` to `Kind::Open` or `Kind::Sandbox`, and refuses what
  each cannot hold. On any system but macOS it refuses `sandbox` as not
  built yet. Three callers read it: `Tests::start` for a run's checks,
  `Tests::unmet` for the lead's question whether this host can take a
  run, and `release_request` for a checkout's release command.
- `Tests::start` records `Enforced { kind: "open", grant: "open:1" }`
  for an open run, and the sandbox profile's `sb1:` digest for a
  sandboxed one.
- `main.rs` binds a pool's job, the one command that opens a repository
  in its own process, through `Bound::open_with`, which builds the check
  profile and the checkout's release closure from one `Instance`, and
  already special-cases `sluice job` to read the app from the
  environment.
- `workflows::sluice` and `workflows::sluice_pr` in
  `crates/sluice/src/profiles/github/workflows.rs` render the templates
  from the release and the pool's runners. Two callers compare a
  workflow with what they render: `sluice init actions`
  (`crates/sluice/src/init.rs`), from the working copy's policy, and
  `sluice forge check` (`crates/sluice/src/profiles/mod.rs`), from the
  policy at the branch's revision.
- The Boomdrive flake's policy names `kind = "sandbox"`,
  `network = true`, `toolchain = ["devenv", "print-dev-env"]` and a
  release command, so its runs need no limit the open executor cannot
  hold, and its release runs on the pool too.

## Goals / Non-Goals

**Goals:**

- One flag, set by the workflow, decides that the machine is the run's
  own, and every executor choice in that process reads it: the checks,
  the release command, and the lead's question.
- A pool's run on its own machine records exactly what a host's open run
  records, so the grant reading needs no new case.
- The workflows sluice writes stay a function of the release, the pool
  and the policy, so both readers compare against one rendering.

**Non-Goals:**

- The executor of a run on a host, and of a CodeBuild pool's run build.
- A pool's grant of its own.
- Installing a toolchain program other than devenv.

## Decisions

### 1. The workflow says the machine is the run's own, with `--own-machine`

`sluice job run` takes `--own-machine`. `main.rs` reads it before
binding and marks the instance the job binds with the machine it runs
on: a new field `machine` on `Instance`, `Machine::Shared` by default
and `Machine::RunsOwn` from the flag. No host setting names it. A
function in `crates/sluice/src/job.rs` takes the parsed command and the
instance and gives the instance the job binds, so the wiring is tested
without the binary (`a_job_run_on_its_own_machine_binds_its_instance_so`).

`choose` takes the machine. On `Machine::RunsOwn` it reads `sandbox` as
`Kind::Open`, then refuses what the open executor cannot hold, as it
does for `open`. `container` stays refused. `Tests::start`,
`Tests::unmet` and `release_request` pass the instance's machine, so a
run's checks, the lead's reading of what this process can take, and the
release command never disagree.

The instance is the one value `Bound::open_with` hands both the check
profile and the release closure, so carrying the machine there reaches
both without a second path.

Alternatives:

- Every `sluice job run` on its own machine, with no flag. A CodeBuild
  fleet's warm instance runs build after build and keeps the toolchain's
  store between them, so it is not the run's own machine, and nothing in
  the job tells the two apart. Not taken.
- Reading `GITHUB_ACTIONS` or `RUNNER_ENVIRONMENT` in sluice. It hides
  the choice from the workflow a person reads, and ties the check
  profile to one forge. Not taken.
- A builder on the check profile alone. The release closure is built
  beside it from the instance, so it would miss the release command. Not
  taken.

### 2. Only GitHub's own runners pass the flag

Each run job's `sluice job run` step passes `--own-machine` through an
environment variable set from
`${{ runner.environment == 'github-hosted' && '--own-machine' || '' }}`.
GitHub makes each hosted runner for one job and discards it, which is
the decision's ground. A self-hosted runner that `[pools.forge] runners`
names may run job after job, so its run keeps the policy's executor.

Alternative: pass the flag on every runner, as the decision words it for
"a pool's runner". A self-hosted runner would then drop the sandbox on a
machine that outlives the run, which the decision's ground does not
hold for. Not taken.

### 3. A pool's grant is the open executor's one grant

A run on its own machine records `kind = "open"`, not confined, and the
grant `open:1`, as every open run does
(`an-open-run-is-never-confined-and-every-open-run-has-one-grant`). The
decision's "the pool's grant" is that grant: on a branch whose hosts
run under the sandbox, their results carry an `sb1:` grant, so a pool's
results are never weighed with theirs
(`a-keys-results-are-weighed-only-under-one-grant`). On a branch whose
hosts run open, both are open runs with one reach, which is what one
grant means.

Alternative: a grant of the pool's own, such as `pool:1`. It would
record two open runs under two grants, which the invariant names as
breaking it. Not taken.

On a branch whose state is on its remote, the gate trusts a signer, not
an executor kind (`Rules::trusts_signed`), so an open run the forge
signer signs counts as its sandboxed runs did.

### 4. The toolchain's steps are rendered from the policy

`workflows::sluice` and `workflows::sluice_pr` take the policy's
toolchain, read from `[tests] toolchain`. Where its command's file name
is `devenv`, the run job gets, after `cachix/install-nix-action` and
before `sluice job run`:

```yaml
      - name: Install devenv, which the policy's toolchain runs
        run: nix profile add nixpkgs#devenv
```

The template marks the place with one line that the renderer replaces
with the step, or removes. `sluice init actions` passes its working
copy's policy, and `sluice forge check` the policy at the branch's
revision, so both compare against one rendering. Where the command is
neither `devenv` nor `nix`, `sluice init actions` adds a line saying the
runner must hold that program.

The step is what sluice's own `ci.yml` and `pages.yml` run. Nix itself
is installed as before. The toolchain step of the equip sequence then
runs `devenv print-dev-env` as on any host
(`every-working-copy-is-equipped-by-one-sequence`).

Alternatives:

- `sluice job run` installing devenv itself when the toolchain names it.
  The decision gives the steps to the workflow `sluice init actions`
  writes, and a step a person can read in the workflow is plainer than
  one sluice runs unseen. Not taken.
- A devenv release pinned in the template. sluice would then carry a
  devenv version for every repository; `nixpkgs#devenv` follows the
  runner's Nix as sluice's own CI does. Not taken.
- `cachix/cachix-action` for devenv's binary cache. It speeds the
  install only and adds a third-party action to the run job. Not taken.

### 5. No cache in a run job

The templates hold no `actions/cache` and no setup action's cache. A
test over both templates keeps it so. The repository's own steps, after
the checks, are the repository's.

## Risks / Trade-offs

- [A policy with `network = "localhost"` or `"denied"`, as sluice's own,
  is refused on its own machine, where a macOS runner's sandbox held it
  before] → The decision takes this: the open executor holds no network.
  No repository's pool runs such a policy today; sluice's names no pool.
- [A repository's workflows written by an older sluice lack the steps]
  → `sluice init actions` and `sluice forge check` read them as
  differing, and `sluice init actions --force` writes them, keeping the
  repository's own steps.
- [A policy's toolchain changes after its workflows were written] →
  Both readers say the workflow differs, as for any other difference.
- [`nixpkgs#devenv` moves with nixpkgs] → A newer devenv changes how
  fast the toolchain step runs, not what a check reports; the shell it
  prints comes from the repository's own `devenv.lock`.

## Migration Plan

The Boomdrive flake writes its workflows again with
`sluice init actions --force` on a release holding this change, and
lands them on its signer's branch. No record changes shape, and an older
workflow's runs keep failing at the sandbox, as today, until then.
