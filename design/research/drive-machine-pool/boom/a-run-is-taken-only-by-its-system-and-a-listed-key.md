An executor takes a run only when it is the system that the run requires. On a branch whose records are on its remote, a host takes a run only when the gate of the branch counts its result. The host must sign as a signer that the policy of the branch names. It must sign with a key that the policy lists for that signer at the revision of the branch, or, for a signer that names a pool of the account's ledger, a key that the ledger holds under that pool. The name of the signer alone takes nothing, because another branch can give that name another key. A run that no live executor or pool can take stays open. At the time limit of the candidate, the candidate is not passed, and sluice blames no one. A result signed with a key that the branch does not list is missing for the gate. It is never a fail.

A signer that names a pool of the account's ledger lists no key. Its keys are the keys that the ledger holds under that pool, in the trust domain that the policy names. A machine of the pool takes a run only while the host's copy of the ledger holds the machine's key under that pool.

Breaks the rule:
- A host that takes a run of a system that it is not.
- A host that takes a run because the name of its signer matches, with a key that the branch does not list. On 2026-10-30, two hosts both signed as `box`. `main` listed the key of one host and `release` listed the key of the other, and the wrong host claimed a run of `main`.
- A machine that takes a run as a pool's signer while the ledger holds its key under another pool, or under none.
- A result signed with a key that the branch does not list, read as a fail.
- A run that no host can take, read as failed or blamed.

Does not break it:
- Any host that takes a run on a branch whose records are in the files of the host. That branch names no signer.
- A machine of a pool of hosts that takes a run while the ledger holds its key under the pool that the signer names. No policy lists that key.
- A run that stays open until the time limit of its candidate, where no host that the branch counts is live.

Source: the claims `runs-are-claimed-earliest-first`, `a-run-counts-only-through-a-signer-the-gate-trusts`, `a-run-past-its-time-limit-ends-and-reads-as-failed`, `the-lease-and-the-sign-of-life-bound-are-the-hosts-settings` and `the-accounts-ledger-vouches-for-each-machine-of-a-pool`.
