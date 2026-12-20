## Context and problem statement

An installation with a roster takes each member's machine that joins it, and each machine reports the version that it runs (`a-members-mac-applies-stable-once-a-day`). A report counts only through a signer that the policy names (`a-claim-counts-only-through-a-signer-the-policy-names`). A policy names a signer as one principal of its pinned trust domain (`a-policy-pins-its-trust-domain-by-its-first-entry`). The repository never declares a roster's instances (`an-environment-kinds-instances-are-the-targets-roster`), so it cannot name each machine.

## Decision outcome

Option 1.

```toml
[roots.boomdrive]
domain = "sha256:4c1f…"

[signers.machines]
machines = "boomdrive"             # every machine principal of the root's domain
kinds    = ["report"]
```

1. `[signers.<name>] machines = "<root>"` names every machine principal of that root's pinned trust domain. Such a signer may make reports alone, and timber refuses a policy that gives it any other kind.
4. `[signers.<name>] machines = "<root>"` with `pool = "<pool>"` names the machines that the domain's ledger holds under that pool. Such a signer may sign sluice's verdicts, the same signer as in sluice's policy, so a publish rests on a pool's passes (`timber-reads-sluice-and-moon-and-neither-knows-timber`, `the-accounts-ledger-vouches-for-each-machine-of-a-pool`).
2. A report counts through it only where the domain's ledger holds the machine's key, and only for the instance that the roster gives that machine. A machine's key signs only for its machine (`only-an-owner-adds-or-revokes-a-machines-key`).
3. An owner adds a member's machine to the domain by a ledger entry that the owner's key signs. The repository changes for no machine.

- Not taken: option 2. A `[signers]` line for each machine changes the repository for each instance.
- Not taken: option 3. The roster lists each machine's key. The ledger already holds the keys, and two lists would disagree.

## Consequences

- Good: a member's machine joins a roster with one owner's entry in the ledger, and no landing.
- Good: no machine counts for a promotion or for another machine's instance.
- Bad: every machine of the domain can report for its own instance on every roster that names the signer.

Deciders: the design agent, 2026-12-12, from the rules cited, on the question of the boomdrive place change--an-installation-with-a-roster-takes-each-members-machine.
