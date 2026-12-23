A run record on a signer's ref is an in-toto statement in a DSSE envelope. Its subjects are each check's key and system, and the digest of each file that each check made (`a-pass-names-the-digest-of-each-file-its-check-made`). Its predicate holds the outcomes, the signer's claims of the run, the candidate, the claim and the time. Each signer computes the keys and the digests that it signs from the candidate and the run itself. A forge's job signs with the job's workload identity. Any other signer signs with an SSH key or a key in a key service, which the policy lists by its public half.

Breaks the rule:
- a record whose subject is a key that the signer took from another signer's record
- a record of a check that made files, with no subject for the digest of each file
- a record that a reader verifies only by asking a service for the key
- a signed record outside a DSSE envelope

Does not break it:
- a forge job's keyless bundle, verified against the roots that sluice carries in its build
- a pool signer's record, verified by the key that the host's copy of the ledger holds under the pool, with no service asked
- a record of a test that made no files, whose subjects are its key and system alone

Source: the claims `a-run-counts-only-through-a-signer-the-gate-trusts`, `a-claim-counts-only-when-its-signer-may-make-it`, `a-signers-run-records-are-only-added-to` and `a-pass-names-the-digest-of-each-file-its-check-made`.
