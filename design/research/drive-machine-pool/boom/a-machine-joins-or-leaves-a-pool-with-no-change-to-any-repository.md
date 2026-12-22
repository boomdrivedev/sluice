The machines of a pool of hosts come and go with its queue, and each one holds a key of its own. A repository's policy names the pool once. A pass that a machine of the pool signs counts while the account's ledger holds the machine's key under that pool. So a machine that joins counts at once, and a machine that leaves counts no more, and no repository lands a change for either.

Breaks the rule:
- a policy that must list each machine's key before the machine's passes count
- a landing in a repository when a machine joins or leaves a pool of hosts
- a pass that counts after the ledger revoked its machine's key, where its store's head reached the ledger after the revocation
- a pass of a machine that the ledger holds under another pool, counted for this pool

Does not break it:
- a policy that names the pool and its account's trust domain once
- a pass signed before the machine left, whose store's head reached the ledger before the revocation
- a person's host whose key the policy lists, beside the pool

Source: `who-signed-is-read-from-the-key`, `an-act-counts-for-good-once-its-head-is-in-the-ledger-before-any-revocation`, `a-hosts-attach-entry-carries-the-hosts-own-signature`.
