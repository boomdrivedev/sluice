A machine has no person to touch a key, and its key signs with no touch (`timber-manages-every-key-of-every-principal`). So a person answers for each machine's key, and that person is an owner. A pool at a provider starts machines with no person at hand. Its owner answers for each of them once, by the pool's enrolment, which names the provider's identity that a machine must prove (`a-machine-joins-a-pool-unattended-only-on-its-providers-proof`).

Breaks the rule:
- a machine's key that a member who is not an owner registers
- a machine's key that a machine registers for itself, under no owner's enrolment or with no provider's proof
- a machine's key that signs as a person

Does not break it:
- a machine's key that a machine of a pool registers at its join, under the enrolment that an owner signed, on its provider's proof
- a CI job that signs under Sigstore with its workflow's identity, which is no key in the ledger

Source: `timber-manages-every-key-of-every-principal`.
