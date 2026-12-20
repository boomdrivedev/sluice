## Context

A drive's machines are its own hosts, hosts that it pays for by the hour, and GitHub's machines. The drive's broker offers each launch to the connected hosts, and the first host that takes it runs it (`each-drive-has-one-broker-that-hands-its-work-to-its-machines`). sluice gives a check to GitHub's machines only when no host has had room for their usual start time (`a-pool-gets-a-run-only-when-no-live-host-has-room`). No rule says how a host that the drive pays for by use takes work.

## Options

1. A paid machine takes work only after the work has waited longer than that machine's usual start time.
2. Each host states a price for each hour, and the broker offers work to the cheapest host with room, with no wait.
3. No rule of cost: any host with room takes the work.

## Outcome

Option 1, the person's choice on 2026-12-17.

1. A machine that the drive pays for by use takes an agent's launch or a check only after the work has waited longer than that machine's usual start time.
2. The drive's own hosts take each piece of work that they have room for, with no wait.
3. A host's operator marks the host as paid by use. The usual start time is read from the records of the work that the host took.
4. The broker offers a launch to a paid host only once the launch has waited that time. sluice host on a paid host claims a check only once the check has waited that time.
5. GitHub's machines keep their rule (`a-pool-gets-a-run-only-when-no-live-host-has-room`).
6. A machine that the drive pays for while it stands ready, used or not, is not paid by use. A machine of a pool of hosts at a provider is such a machine while it stands: it takes a check at once, as any host with room does. The pool adds a machine only for a check that waited longer than the pool's usual start time, so the wait comes before the pay (`a-host-pools-own-machines-grow-and-shrink-it`).

- Not taken: option 2. A price list moves work to the cheapest machine even when the drive's own host frees in a minute.
- Not taken: option 3. A paid host takes work that the drive's own hosts would take for no cost.

## Consequences

- Good: one rule of cost holds for agents and for checks, on every machine that the drive pays for by use.
- Good: a drive's own hosts fill before it pays.
- Bad: work waits for the usual start time before a paid host takes it, while that host stands idle.

Sources: the claims `each-drive-has-one-broker-that-hands-its-work-to-its-machines` and `a-pool-gets-a-run-only-when-no-live-host-has-room`.
