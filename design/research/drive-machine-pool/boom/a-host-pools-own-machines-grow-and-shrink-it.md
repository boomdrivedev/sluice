## Context and problem statement

A host pool keeps its minimum of machines, and adds machines when checks wait (`a-host-pool-keeps-one-warm-machine-of-each-system`). Something must see the waiting checks, ask the provider for machines, and end the idle ones. The person wants the reference design to scale in maintenance and operations, and a client's own delivery platform to build it in.

## Considered options

1. The pool's own machines: a machine that sees checks wait sets the provider's count, and an idle machine past the minimum ends itself (chosen).
2. The provider's autoscaler: each machine reports how many checks wait, and the provider's target tracking adds and ends machines.
3. Boomdrive Cloud: the broker sees the waiting checks and sets the count, through a role into the customer's cloud account.

## Decision outcome

Option 1, the person's choice on 2026-12-19.

1. Each machine of a host pool reads the branch's records of every repository of its drives. A check of the pool's system that waited longer than the pool's usual start time, with no machine of the pool free, needs a machine (`a-paid-machine-takes-only-work-that-has-waited`).
2. A machine that finds such checks sets the provider's count to the machines that the pool needs, up to the maximum. Every machine reads the same records, so each sets the same count. This step only raises the count.
3. A machine past the minimum that held no run for its idle time removes its own records and ends itself, and lowers the count by one (`a-host-pools-machine-leaves-only-while-it-holds-no-run`).
4. The host's own settings name the provider's two commands, and sluice runs each as the provider gives it:

   ```toml
   [pool]
   name = "linux-arm"
   grow = ["aws", "autoscaling", "set-desired-capacity",
     "--auto-scaling-group-name", "linux-arm", "--desired-capacity", "{count}"]
   leave = ["aws", "autoscaling", "terminate-instance-in-auto-scaling-group",
     "--instance-id", "{machine}", "--should-decrement-desired-capacity"]
   idle = "10m"
   ```

5. The provider holds the minimum and the maximum, and refuses a count outside them. The machines' role may change only its own group's count and end only its own group's machines.

- Not taken: option 2. The autoscaler can end a busy machine, unless each machine protects itself at each run's start. A provider with no autoscaler gets no pool.
- Not taken: option 3. The cloud would hold a role into each customer's account, and learn each provider's interface.

## Consequences

- Good: no run is cut off by a shrink.
- Good: nothing outside the customer's cloud account starts or ends a machine.
- Good: another provider takes two commands in the host's settings.
- Bad: a pool at zero machines cannot grow by itself, so its minimum is one.
