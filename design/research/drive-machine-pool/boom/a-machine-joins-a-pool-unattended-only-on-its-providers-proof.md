A machine joins a pool of hosts in one of two ways. An owner who attaches a machine, or who approves another member's attach, places it in a pool by an entry that the owner's key signs. A pool at a provider starts its machines with no person at hand. So an owner enrols the pool once, by an entry that the owner's key signs, naming the pool, the provider's account and the role that its machines run under. Such a machine joins only by its provider's signed proof of that identity, and no machine image, setting or start script holds a secret that lets a machine join.

The proof binds the machine's new key and nothing else. The machine signs a request to AWS's identity service with its role's own short-lived credentials. The request's signed headers carry the digest of the new public key, the cloud as its audience and a value that the cloud gave for this join alone. The cloud sends the request to AWS, and AWS answers with the account, the role and the machine's instance id. The cloud admits one key for each instance id, and refuses a second join of an instance id or a value that it has seen.

The join is a call of its own, `join`, that the machine's new key signs over the pool, the enrolment's entry, the proof's digest and the instance id. The account registers the key in the ledger under the pool, naming the owner who enrolled it.

Breaks the rule:
- an attach code, a token or a key baked into a machine image or its start script
- a join that the cloud takes without the provider's proof, with a proof of another identity, or with a proof that does not carry the key's digest
- a proof taken twice, or a second key for one instance id
- a pool's enrolment, or a machine's place in a pool, that no owner signed
- a pool whose machines share one key

Does not break it:
- a machine that reads its role's credentials from its own provider's metadata service, in a process that no check reaches
- an owner who attaches one machine with an attach code and places it in a pool
- an owner who removes the pool, which ends every machine's join

Source: `a-hosts-attach-entry-carries-the-hosts-own-signature`, `only-an-owner-adds-or-revokes-a-machines-key`, `a-machine-attaches-once-through-weir-attach-for-every-tool`, `the-hosts-key-is-kept-only-in-the-hosts-credential-store`, `a-check-never-reaches-a-credential-of-its-host`.
