A pool of hosts shrinks when its machines idle. A machine that left while it held a run would lose the run's work, and the run would wait for its claim to lapse. So a machine of a pool of hosts leaves only while it holds no run, and it starts protected from the provider's own scale-in. It never takes the pool below its minimum, and the pool never grows past its maximum.

Breaks the rule:
- a machine that the pool ends while it holds a claim
- a provider's own rule that ends a busy machine to shrink the pool, such as a scale-in of a machine with no protection
- a pool with fewer machines than its minimum, while the provider can start one
- a pool with more machines than its maximum

Does not break it:
- a machine that the provider takes back, such as a reclaimed spot machine; its claims lapse, and another machine takes the runs
- a machine that ends after it released its last claim
- a check that waits while the pool holds its maximum of machines, all busy

Source: `a-claim-lapses-only-when-its-holder-shows-no-sign-of-life`, `a-run-is-taken-only-by-a-written-claim`.
