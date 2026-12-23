## Context and problem statement

A pool of hosts at a provider keeps its minimum of machines, and adds machines when checks wait (`a-pool-at-a-provider-keeps-one-warm-machine-of-each-system`). Something must see the waiting checks, ask the provider for machines, and end the idle ones. The person wants the reference design to scale in maintenance and operations, and a client's own delivery platform to build it in.

## Considered options

1. The pool's own machines: a machine that sees checks wait sets the provider's count, and an idle machine past the minimum ends itself (chosen).
2. The provider's autoscaler: each machine reports how many checks wait, and the provider's target tracking adds and ends machines.
3. Boomdrive Cloud: the broker sees the waiting checks and sets the count, through a role into the customer's cloud account.

## Decision outcome

Option 1, the person's choice on 2026-12-19.

1. A pool at a provider is one group of machines of one system. Each machine reads the branch's records of every repository of its drives.
2. A machine counts a run as waiting for its pool only when a machine of the pool may claim it: the run is of the pool's system, the branch trusts the pool's signer, `[runs_on]` admits the pool, and no machine of the pool declined it. A counted run that waited longer than the pool's usual start time, with no machine of the pool free, needs a machine (`a-paid-machine-takes-only-work-that-has-waited`).
3. The pool's usual start time is the median time from a machine's start to its first claim, of the pool's last 20 starts, which each machine records in its signs of life.
4. A machine that finds such runs reads the group's maximum from the provider, and sets the provider's count to the busy machines and the needed ones, up to that maximum. Every machine reads the same records and the same group, so each sets the same count.
5. Every machine starts protected from the provider's own scale-in. So a count lower than the machines that stand ends no machine, and only a machine's own leave ends it.
6. A machine past the minimum that held no run for its idle time removes its own records, ends itself, and lowers the count by one (`a-pools-machine-leaves-only-while-it-holds-no-run`). The provider refuses a leave below the minimum.
7. The host's own settings name the provider's commands, and sluice runs each as the provider gives it:

   ```toml
   [pool]
   name = "aws-ec2"
   maximum = ["aws", "autoscaling", "describe-auto-scaling-groups",
     "--auto-scaling-group-names", "aws-ec2",
     "--query", "AutoScalingGroups[0].MaxSize", "--output", "text"]
   grow = ["aws", "autoscaling", "set-desired-capacity",
     "--auto-scaling-group-name", "aws-ec2", "--desired-capacity", "{count}"]
   leave = ["aws", "autoscaling", "terminate-instance-in-auto-scaling-group",
     "--instance-id", "{machine}", "--should-decrement-desired-capacity"]
   idle = "10m"
   ```

8. The machines' role may read its own group, change its own group's count and end its own group's machines, and nothing else. No check reaches the role (`a-check-never-reaches-a-credential-of-its-host`).

- Not taken: option 2. The autoscaler can end a busy machine, unless each machine protects itself at each run's start. A provider with no autoscaler gets no pool.
- Not taken: option 3. The cloud would hold a role into each customer's account, and learn each provider's interface.

## Consequences

- Good: no run is cut off by a shrink.
- Good: nothing outside the customer's cloud account starts or ends a machine.
- Good: another provider takes three commands in the host's settings.
- Bad: a pool at zero machines cannot grow by itself, so its minimum is one.
- Bad: a machine that the provider takes back, such as a reclaimed spot machine, leaves its claims to lapse.
