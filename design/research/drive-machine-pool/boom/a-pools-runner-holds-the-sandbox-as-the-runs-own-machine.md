## Context and problem statement

The flake's gate runs its Linux checks on GitHub's runners through sluice's Actions pool (`the-flakes-merge-gate-builds-each-system-and-boots`). The flake's policy names `[executor] kind = "sandbox"`, which keeps each check on deneb from what the host holds (`a-sandboxed-run-writes-only-where-its-profile-allows`). sluice builds its sandbox on macOS alone, so a pool's run on Linux stops before its checks. The pool's run job also installs only Nix and sluice, and the flake's toolchain is devenv.

## Decision outcome

Option 1.

1. A pool's runner holds a branch's sandbox by being the run's own machine. GitHub makes it for the one run, the run job holds no identity and no secret, and nothing that a check writes outlives it but the report and manifests that the sign job checks against the tree.
2. On a pool's runner, `sluice job run` runs the checks under the open executor. Each check's key holds the pool's grant, so sluice never weighs a pool's results with a host's (`a-keys-results-are-weighed-only-under-one-grant`).
3. The machine holds a network limit, as it holds the sandbox. A check on the run's own machine that reaches the network reaches nothing of a host's: the machine holds no identity and no secret, and nothing that it reaches outlives the run. The pool's results count only through the sign job's signature. A memory limit that the runner cannot hold is refused as on any host, before anything runs.
4. The run job saves no cache that a later run restores, so no check writes into another run. Before the checks, `timber sync` writes into the machine's own cache the results that trusted passes name, each file by the digest that its pass names (`a-copy-takes-the-drives-results-before-its-first-build`). The run job restores nothing from GitHub's cache.
5. Before the checks, sluice's action installs the setup that the pool names, and the run job holds no setup step of its own (`a-pool-names-the-setup-of-its-machines`). The hosts keep the toolchain of `[tests] toolchain`.

- Not taken: option 2. sluice builds its Linux sandbox first. A throwaway runner with no identity holds what the sandbox holds on a shared host, and the flake's gate waits on work that changes nothing for it.
- Not taken: option 3. The flake's policy moves to the open executor. Every check on deneb would then reach what deneb holds.

## What the outcome means

- The run's own machine is a machine that the job service makes for the one run and discards after it. A GitHub-hosted runner is one.
- A self-hosted runner that a pool names can run job after job. A CodeBuild machine that runs GitHub's jobs is such a runner to GitHub, on a reserved fleet or on demand. Neither is the run's own machine to sluice, so a run there keeps the executor that the policy names.
- The workflow's runner states the run's own machine: sluice's action passes `--own-machine` where GitHub's `RUNNER_ENVIRONMENT` names the runner `github-hosted`, and on no other runner. sluice does not guess the machine from anything else.
- On the run's own machine, the checks and the checkout's release command run under the open executor, inside the team's own container image where the pool names one (`a-pool-names-the-setup-of-its-machines`).
- The pool's grant is the open executor's one grant, `open:1` (`an-open-run-is-never-confined-and-every-open-run-has-one-grant`). A host that runs the branch under the sandbox records an `sb1:` grant, so sluice never weighs the two together. A pool has no grant of its own, because two open runs under two grants break that invariant.

## Consequences

- Good: the flake's Linux checks run once the pool is proven live, with no Linux sandbox.
- Good: deneb's checks keep their sandbox.
- Bad: a pool's run and a host's run of the same check are two keys, and one does not replay the other.
- Good: a policy's network limit keeps its one meaning, the protection of a shared host, and a pool needs no second setting for it.
- Bad: a check on the run's own machine is not told that it is offline, so a check that reaches the network there does so where a host would keep it from it.

Deciders: the design agent, 2026-12-12, from the rules cited, on the question of the boomdrive place change--the-flakes-merge-gate-builds-every-system-and-boots. The person, 2026-12-16, on how sluice's own pool runs under `network = "localhost"`: the run's own machine meets the limit, since trust in a pool's results comes from its signing and provenance.
