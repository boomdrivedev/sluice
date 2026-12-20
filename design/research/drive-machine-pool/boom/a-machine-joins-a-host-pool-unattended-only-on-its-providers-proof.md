A machine joins a pool of hosts in one of two ways. A member who attaches a machine, with an attach code, may place it in a pool. A pool at a provider starts its machines with no person at hand: a member enrols the pool once, and names the identity that its machines run under at their provider, such as an AWS role. Such a machine joins only by its provider's signed proof that it runs under that identity. So no machine image, setting or start script holds a secret that lets a machine join.

The cloud checks the proof with the provider: the machine signs a request to AWS's identity service with its role's own short-lived credentials, the cloud sends that request to AWS, and AWS answers with the account and the role. A machine's join registers its own key in the account's ledger under the pool, as an attach registers a host's key. The registration names the member who enrolled the pool, as an attach names the member of its code.

Breaks the rule:
- an attach code, a token or a key baked into a machine image or its start script
- a join that the cloud takes without the provider's proof, or with a proof of another identity
- a machine's key in the ledger with no member named for its pool
- a pool whose machines share one key

Does not break it:
- a person who attaches one machine with an attach code and places it in a pool
- a machine that reads its provider's proof from its own provider's metadata service
- a member who removes the pool, which ends every machine's join

Source: `a-hosts-attach-entry-carries-the-hosts-own-signature`, `a-machine-attaches-once-through-weir-attach-for-every-tool`, `the-hosts-key-is-kept-only-in-the-hosts-credential-store`.
