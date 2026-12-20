## Context

A pool's run happens on a provider's machine: GitHub's, or a CodeBuild fleet's. The run job's report reaches the sign job, and the signed result reaches the host that leads the branch (`a-launched-run-runs-in-one-job-and-is-signed-in-another`, `the-leading-host-records-a-pools-signed-result`). On GitHub, sluice's action keeps the report as an artifact of the workflow run, and the host downloads the result through GitHub's API. On CodeBuild, the stack makes an S3 bucket for the same hand-over. The run's last command, the push of its cache entries, takes the run's files to the drive's registry before the report (`a-run-ends-with-the-push-of-its-cache-entries`).

## Options

1. Each provider's own store: GitHub's artifacts, CodeBuild's S3 bucket, and a new store for each new provider.
2. The drive's registry, for every provider.
3. sluice's store of the drive, which the sign job writes through Boomdrive Cloud.

## Outcome

Option 2, the person's choice on 2026-12-18. The person ruled the same day: "A GitHub or AWS pool works on every drive, with or without an account. Its jobs never touch sluice's store; the result comes back to the leading host, which records it."

1. A pool's run job pushes its report to the drive's registry, beside the run's files.
2. The sign job reads the report from the registry, signs the result, and pushes the signed result beside the report.
3. The host that leads the branch learns from the provider that the run ended. It pulls the signed result from the registry by the run's claim, and records it (`the-leading-host-records-a-pools-signed-result`).
4. Trust comes from the signature alone (`a-run-counts-only-through-a-signer-the-gate-trusts`). Where the report and the result lay decides nothing.
5. The registry is the drive's registry, which a job learns from Boomdrive Cloud at sign-in. A drive with no account names an OCI registry in the pool's policy, such as GitHub's own. So a pool works on every drive.
6. On every provider, the run's last command pushes the run's files before sluice's run in the job or the build pushes the report (`a-run-ends-with-the-push-of-its-cache-entries`).
7. A pool's job writes no store. The host that leads the branch holds sluice's store of the drive, and it alone records the pool's result.

- Not taken: option 1. Each provider brings its own hand-over, its own code in sluice and its own store to keep, and the files travel apart from the result.
- Not taken: option 3. sluice's store syncs with the cloud only on a Boomdrive plan (`an-account-on-a-timber-plan-alone-syncs-timbers-store-alone`), so a pool would need a paid plan, and a drive with no account would get no way to use a pool, against `no-open-source-tool-needs-the-cloud`. It also needs a sign-in of CI jobs to sluice's store, to save the host one small read at the moment the host already reads the run's end.

## Consequences

- Good: one hand-over serves every provider, and the code for GitHub's artifacts and CodeBuild's bucket goes.
- Good: the run's files, its report and its signed result reach the host from one place, each by its digest.
- Bad: a pool's run needs a token that writes the registry, and the registry keeps the hand-over for its keeping time.

Sources: the claims `a-launched-run-runs-in-one-job-and-is-signed-in-another`, `the-leading-host-records-a-pools-signed-result`, `a-run-counts-only-through-a-signer-the-gate-trusts`, `a-run-ends-with-the-push-of-its-cache-entries` and `no-open-source-tool-needs-the-cloud`.
