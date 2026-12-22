The lead starts a job for an open run on a pool only when no live host that can take the run has had room for it for that pool's usual time from dispatch to start (`a-hosts-room-is-the-gates-allocation-less-the-costs-it-holds`). The lead reads the room of each host from the last sign of life of that host: its allocation less the costs that it holds. A host can take the run when the run's system is the host's own or one of the systems that it lists, it signs as a signer that the gate trusts, it has not declined the run, and every check of the run may run on it (`a-policy-lists-where-a-check-may-run`). A machine of a pool of hosts is such a host: it claims the run itself, and the lead starts nothing for it. A pool of hosts that may take the run, and whose machines report that it can grow, counts as a host with room for its own usual start time, so a pool that starts a job takes the run only after that pool of hosts had its time to grow. The lead counts its own room first. Among the pools that start a job for each run, the lead takes the first one in the order of the policy that can take the run. That pool has a runner of the system of the run and a signer that the gate trusts, and every check of the run may run in it.

Breaks the rule:
- A run that goes to a pool while a live host that can take it has room. A host that lists the run's system among its systems can take it.
- A run that goes to a pool before it has waited that pool's usual time from dispatch to start, while a live host that can take it is full.
- A run that waits on the room of a host that declined it.
- A run that goes to a pool whose signer the gate does not trust, that has no runner of the system of the run, or that a check of the run may not use.
- A pool that the lead takes in an order other than the order of the policy.

Does not break it:
- A run that goes to a pool while the only live host with room signs as a signer that the gate does not trust.
- A run that goes to a pool because the only live host with room is of another system, or declined the run.
- A run that goes to a pool at once because its checks may run only in pools that start a job.
- A run that goes to a pool at once because the pool has no recorded start.
- A run that a machine of a pool of hosts claims at once, while every other host is full.
- A run that stays open because no pool has a runner of its system. At the time limit of the candidate, the candidate is not passed.

Source: the claims `a-claim-lapses-only-when-its-holder-shows-no-sign-of-life`, `a-run-counts-only-through-a-signer-the-gate-trusts`, `a-run-is-taken-only-by-its-system-and-a-listed-key`, `runs-are-claimed-earliest-first`, `a-hosts-room-is-the-gates-allocation-less-the-costs-it-holds` and `a-policy-lists-where-a-check-may-run`.
