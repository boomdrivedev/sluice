## Context and problem statement

A host pool's machines come and go, and each one makes its own key at its join. A pass counts only through a signer that the branch's policy trusts. A host's pass counts only with a key that the policy lists for its signer at the branch's revision (`a-run-is-taken-only-by-its-system-and-a-listed-key`). So each new machine would need a landing in every repository before its passes count. The person, 2026-12-19: "I don't want to have to set up infrastructure with CloudFormation stacks, one for each repo."

## Considered options

1. The account's ledger vouches for each machine: the policy names the pool and the account's trust domain once, and a pass counts while the ledger holds the machine's key under that pool (chosen).
2. One key for the whole pool: every machine reads one private key from a vault, and the policy lists its public half once.
3. A certificate authority for the pool: the policy lists the authority's key, and the authority signs each machine's own key for a day.

## Decision outcome

Option 1, the person's choice on 2026-12-19.

1. A branch's policy names the account's trust domain by the digest of its first entry, and a signer that names a pool of the account's ledger. The pool of hosts names that signer:

   ```toml
   [account]
   domain = "sha256:4c1f…"

   [signers.aws-ec2]
   pool = "aws-ec2"
   systems = ["linux-arm64"]

   [pools.aws-ec2]
   hosts = {}
   signer = "aws-ec2"
   ```

2. A pass that a machine signs counts while the host's copy of the ledger holds the machine's key under that pool, by the rule of a revocation (`an-act-counts-for-good-once-its-head-is-in-the-ledger-before-any-revocation`).
3. A machine's join registers its key under the pool, naming the member who enrolled the pool or who attached the machine (`a-machine-joins-a-host-pool-unattended-only-on-its-providers-proof`). A machine's leaving revokes it.
5. A signer that lists keys, as `sessions` lists deneb's, stays a signer of its own type. A pool of hosts may name such a signer for machines that a team keeps itself, such as one Mac Studio.
4. timber names every machine of a trust domain for reports in the same way (`a-policy-signer-names-every-machine-of-its-domain-for-reports`). sluice reads the same ledger.

- Not taken: option 2. One key on many machines names no machine. A leak of it lets anyone sign passes until every repository lands a new key.
- Not taken: option 3. The authority's key is a new secret to guard, and a second way to trust a key beside the ledger.

## Consequences

- Good: a machine joins and leaves with no landing in any repository.
- Good: a leaked machine key is revoked once, in the ledger, for every repository.
- Good: no new secret exists for the pool.
- Bad: sluice reads the account's ledger, so a pool whose signer names the ledger needs an account. A drive with no account lists its hosts' keys.
