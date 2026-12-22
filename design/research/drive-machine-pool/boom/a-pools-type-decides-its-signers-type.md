A pool's type decides the type of its signer. A pool of hosts counts through the keys of its machines: each machine signs with its own key, which its signer lists or which the account's ledger holds under the pool. A GitHub pool's sign job signs with the workflow's own identity, through Sigstore, with no key, on GitHub's machines and on CodeBuild's machines alike. A reader checks each signature with no call out: a GitHub signature against the roots that sluice carries in its build, and a key's signature against the public half that the policy lists or the ledger holds.

sluice refuses a policy whose pool signs as a signer of another type. A GitHub pool's machine that runs the checks never holds the identity that signs them (`a-launched-run-runs-in-one-job-and-is-signed-in-another`). A pool of hosts signs on the machine that ran the check, so its executor keeps the check from the key (`a-check-never-reaches-a-credential-of-its-host`). No sluice signer is a key in a key service.

| Where the run ran | Signer type | What signs |
|---|---|---|
| a host, or a machine of a pool of hosts | `ssh`, or `machines` of the account's trust domain, narrowed to a `pool` | the machine's own key |
| a GitHub job, on GitHub's or CodeBuild's machine | `github` | the sign job's workflow identity, with no key |

A pool on another provider adds a signer type only where the provider gives its sign job an identity of its own.

Breaks the rule:
- a GitHub pool whose signer is an `ssh` or a `pool` signer
- a pool of hosts whose signer is a `github` signer
- a signer whose key is held in a key service, in sluice
- a reader that asks Sigstore or a key service for a key to check a signature

Does not break it:
- two pools of one type in one policy, each with a signer of its own
- a host that signs its own runs beside a pool's, each with its own signer
- timber's own key-service signer, which signs timber's acts and no run of sluice

Source: the claims `a-run-counts-only-through-a-signer-the-gate-trusts`, `a-launched-run-runs-in-one-job-and-is-signed-in-another`, `a-run-record-is-an-in-toto-statement-in-a-dsse-envelope`, `the-accounts-ledger-vouches-for-each-machine-of-a-pool` and `codebuild-runs-the-github-pools-jobs`.
