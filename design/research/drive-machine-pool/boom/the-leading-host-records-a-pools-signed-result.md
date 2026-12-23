## Context and problem statement

A branch's records are events in sluice's store of the drive that registers its repository (`a-branchs-records-are-events-in-sluices-store`, `a-branchs-records-are-in-the-store-of-the-drive-that-registers-its-repository`). The sign job of a pool's run writes the signed result itself, with `sluice job record`, as the Boomdrive App. A ruleset lets only the App write the branch's records, so each repository with a pool keeps the App's id as a variable and its private key as a secret of a GitHub environment. A sign job holds no host key, so it cannot write to sluice's store.

The leading host writes the pool's claim, starts the workflow, and reads the run back by its title (`a-pools-job-start-is-its-claim-and-a-lost-job-lapses`). It already writes the branch's records as the App.

## Considered options

1. The sign job signs and writes nothing. The leading host reads the signed result when the run ends, checks the signature, and adds the result to the records.
2. The sign job writes the result as the App, with the App's key kept in GitHub.

## Decision outcome

Option 1. The person chose it from the researcher's options on 2026-12-15.

1. The sign job signs the result with its own identity and leaves the signed result in the drive's registry, beside the run's report (`a-pools-run-hands-over-through-the-drives-registry`). It holds no key of the App, and writes no record.
2. When the provider says that the run ended, the host that leads the branch pulls the signed result from the drive's registry by the run's claim. It checks the signature against the pool's signer in the policy, and adds the result to sluice's store for the drive, as one event. A pull request's head result is added by the host that takes the pull request in.
3. Trust comes from the signature, which names the repository's own workflow on its governed branch, and never from the writer.
4. No repository keeps the App's id or key, and the workflow names no `sluice` environment.

Before: the sign job wrote the signed result to the branch's records as the App, with the App's key in the repository's `sluice` environment.

Now: the sign job signs and writes nothing. The leading host checks the signature and adds the result to sluice's store.

## Consequences

- Good: no long-lived key of the App lives in GitHub.
- Good: one host writes each of a branch's events, the claim and its result alike.
- Bad: the leading host reads each finished run's signed result, where it read the run only to find a lapsed job.
- Bad: a result waits in the registry while no host leads the branch.
