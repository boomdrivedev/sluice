A check runs the code of a combination that no one has judged yet. A host signs the check's result with the host's own key. A check that can read or use that key can sign a pass for any combination. So the executor keeps every check from the key: the check cannot read the key's file, its credential store or its agent, and cannot ask the host to sign.

A pool that starts a job for each run keeps the key in a second job, which runs none of the combination's code. A host, a host pool's machine among them, runs the check and signs on one machine, so its executor holds the line.

Breaks the rule:
- a sandbox profile that lets a check read the folder of the host's signing key
- a check that runs as the user whose credential store gives up the key with no ask
- a check that can reach the socket of an agent that holds the key, or the host's signing call
- a host whose executor cannot keep its checks from the key, and that signs passes all the same

Does not break it:
- a check that runs as a user who cannot read the key
- a pool's run job that holds no key, beside a sign job that runs none of the combination's code
- a host that signs a result after its check ended, from the check's report

Source: `a-launched-run-runs-in-one-job-and-is-signed-in-another`, `a-run-counts-only-through-a-signer-the-gate-trusts`, `the-hosts-key-is-kept-only-in-the-hosts-credential-store`.
