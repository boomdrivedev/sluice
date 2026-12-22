Take a branch whose records are on its remote. A run counts for its gate only when a signer that the gate trusts signed the run's record. Each host verifies the signature from the records and the policy alone, and, for a signer that names a pool of the account's ledger, from the host's copy of the ledger at the head that the record names. A run that no trusted signer signed never satisfies the gate, whatever its outcome.

Breaks the rule:
- A run that counts because of what its record says of its executor, with no trusted signature.
- A run that counts with a key that the policy does not list for the name of its signer, and that the ledger does not hold under the pool that the signer names. On 2026-10-30, two hosts signed as `box`, and the wrong host claimed a run of `main`.
- A pass of a check counted from a signer that the check's `[runs_on]` does not admit.
- A branch's runs that sluice verifies with the signers or keys of another branch's policy. Or runs that it verifies with a list from a revision that the branch left.
- A result signed with a key that the branch does not list, read as a fail. The result is missing, not failed.
- A `github` signer's record verified against roots that sluice fetches at the read, or a pool signer's record verified with a call to the cloud.

Does not break it:
- A run that stays open, and a candidate that does not pass at its time limit, where no host that the branch counts is live.
- A Sigstore bundle verified against the roots that sluice carries in its build, with nothing fetched.

Source: the claims `a-branchs-gate-is-read-from-its-current-revision`, `a-run-is-taken-only-by-its-system-and-a-listed-key` and `runs-are-claimed-earliest-first`.
