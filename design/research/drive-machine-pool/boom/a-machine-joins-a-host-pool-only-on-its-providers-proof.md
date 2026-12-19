A host pool's machines start with no person at hand. A member enrols the pool once, and names the identity that its machines run under at their provider, such as an AWS role. A machine joins the pool only by its provider's signed proof that it runs under that identity. So no machine image, setting or start script holds a secret that lets a machine join.

A machine's join registers its own key in the account's ledger under the pool, as an attach registers a host's key. The registration names the member who enrolled the pool, as an attach names the member of its code.

Breaks the rule:
- an attach code, a token or a key baked into a machine image or its start script
- a join that the cloud takes without the provider's proof, or with a proof of another identity
- a machine's key in the ledger with no member named for its pool
- a pool whose machines share one key

Does not break it:
- a person who attaches one machine with an attach code, as any host
- a machine that reads its provider's proof from its own provider's metadata service
- a member who removes the pool, which ends every machine's join

Source: `a-hosts-attach-entry-carries-the-hosts-own-signature`, `a-machine-attaches-once-through-weir-attach-for-every-tool`, `the-hosts-key-is-kept-only-in-the-hosts-credential-store`.
