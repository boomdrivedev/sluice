## Context and problem statement

The original modelled installable packages, pools of hosts made from an image, and services, which were dev servers in a bolt's own place. Each had decisions of its own: install a package, give a package its secret, and handle a failed service. In the cloud, each would be state over what hosts and their tools do, which no one needs. The user accepted the choice on 2026-11-01, on the domain model's ledger.

## Considered options

1. Carry packages, pools and services into the cloud.
2. Leave them out. A bolt shows the previews that sluice reports and what Flume's stages made (chosen).

## Decision outcome

1. The control plane has no model, table, method or decision kind for a package or a service. A pool of hosts is the account's, enrolled by an owner, and follows the rules for host pools (`leave-a-managed-hosts-machine-to-its-manager-and-send-it-policy-controls-and-what-the-cloud-issues`, `a-machine-joins-a-pool-unattended-only-on-its-providers-proof`).
2. The decision kinds `package-install`, `package-secret` and `service-failed` do not exist.
3. A bolt shows sluice's previews and the addresses of what Flume's stages made, read from their copies.

## Consequences

- Good: the cloud keeps no state over what hosts and their tools do.
- Good: a Flume pool of accounts is Flume's, on its host, and is not the original's pool of hosts.
- Bad: a need for any of these is a decision of its own, which says what of this one it replaces.
