## Context and problem statement

A pool of hosts at a provider is a group of machines of one setup, each an ordinary host that holds no agents (`a-machine-that-only-builds-is-a-host-with-no-agents`). Its size sets its cost and how fast a check starts. A CodeBuild stack for each repository keeps a warm fleet for each repository: about $2,100 a month idle for five repositories of one system, read from AWS's price list on 2026-12-18. The person, 2026-12-19: "I don't think we want five idle machines. I think we want to scale it down as far as it can, which I think is one. I don't think you can scale to zero and then let it scale up with a cap."

## Considered options

1. One warm machine of each system the pool runs, more as checks wait, up to a maximum, and back down to one (chosen).
2. No machine while no check waits: an Auto Scaling group can sit at zero, and something outside the pool asks for the first machine.
3. A fixed number of machines.

## Decision outcome

Option 1, the person's choice on 2026-12-19.

1. A pool of hosts at a provider has a minimum of one machine of each system that it runs, and its maximum is the operator's. A pool of machines that a team keeps itself, such as one Mac Studio, has no provider and no minimum.
2. The pool adds a machine for checks that waited, and an idle machine past the minimum leaves (`a-host-pools-own-machines-grow-and-shrink-it`).
3. The warm machine takes checks at once, keeps its caches, and leads a branch whose lead has gone (`a-taker-measures-the-lease-by-its-own-observation`).
4. At us-east-1's prices of 2026-12-19, one m8g.2xlarge on demand, 8 cores and 32 GiB on Arm, costs about $262 a month, and its 128 GB disk about $10. Each added machine costs $0.36 an hour, by the second.

- Not taken: option 2. At zero, nothing in the pool sees a waiting check. A person's host would ask for the first machine, with a role into the customer's cloud account. While every person's host is off, nothing leads a branch and nothing asks. Each first check pays a boot, a join, its clones and a build with empty compile caches.
- Not taken: option 3. It pays for machines that idle, or makes checks wait at a peak.

## Consequences

- Good: a check starts at once on warm caches, and the merge queue moves while every person's host is off.
- Good: the pool grows by itself, since the warm machine sees the waiting checks.
- Bad: one machine of each system costs its month, used or not.
