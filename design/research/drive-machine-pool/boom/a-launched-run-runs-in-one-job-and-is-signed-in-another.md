A pool that starts a job for each run starts one on a machine of the run's system: a job of a GitHub workflow, on GitHub's machine or on a CodeBuild machine that runs GitHub's jobs. A pool of hosts starts no job: its machine runs the checks and signs, and its executor keeps each check from the key (`a-check-never-reaches-the-key-that-signs-its-result`). The run job fetches the combination and runs its checks. It holds no signing identity and no key. The sign job runs none of the combination's code. It signs only the keys that the combination's tree bears out, and leaves the signed result in the drive's registry, beside the run's report (`a-pools-run-hands-over-through-the-drives-registry`). The host that leads the branch checks the signature and adds the result to the signer's records (`the-leading-host-records-a-pools-signed-result`).

In sluice's action's one step, the run job runs sluice's checks. Where every check passed, sluice's action runs the push of the run's cache entries in its own process, the command that the branch's policy names (`a-run-ends-with-the-push-of-its-cache-entries`). The repository's own steps after sluice's action are steps of the run job too.

A failed check is a result of the run, and it fails no step. A failed push is a result of the run too: the report says `push failed`, and the sign job signs it with no pass. A failed step voids the run. The sign job then signs nothing, the job ends with no signed result, and its claim lapses, so the run opens again (`a-pools-job-start-is-its-claim-and-a-lost-job-lapses`). So a pass stands only when its run's push passed and each step of its job passed.

Breaks the rule:
- one job that runs the checks and signs the record
- a run job that holds the signing identity, the app's key or a secret of sluice's
- a sign job that runs the combination's checks, its runner or any file of its tree
- a sign job that writes the branch's records, or holds the app's key
- a job on a machine of a system other than the run's
- a sign job that signs a result of a run whose job has a failed step

Does not break it:
- the run job's token, which reads the repository that it checks out
- the run job's report, handed to the sign job through the drive's registry
- a run whose check failed and whose steps all passed, which the sign job signs with the check's fail

Source: the claims `a-head-and-a-candidate-are-fetchable-by-every-host-that-can-act-on-them`, `a-run-is-taken-only-by-its-system-and-a-listed-key`, `runs-are-claimed-earliest-first`, `a-pools-job-start-is-its-claim-and-a-lost-job-lapses`, `a-run-is-taken-only-by-a-written-claim`, `a-signers-run-records-are-only-added-to`, `a-run-ends-with-the-push-of-its-cache-entries` and `a-pools-run-hands-over-through-the-drives-registry`. The person, 2026-12-17, who chose that a failed step of the job, the push of its cache entries among them, leaves no pass.
