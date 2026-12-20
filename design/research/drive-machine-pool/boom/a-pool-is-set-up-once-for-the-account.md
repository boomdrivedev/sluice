A pool's machines, its identity and its keys are set up once for the account. Nothing in a pool's setup names a repository, so a repository that joins or leaves a drive changes none of it. Each repository names the pool in its own policy, and that is the repository's whole part.

A host serves every repository with one sluice. A pool serves every repository of its drives in the same way. A setup for one repository makes the operator apply, watch and pay for one copy of the same machines for each repository. The machines that a drive adds for its checks are the account's, and the account assigns them drives as it assigns any host.

Breaks the rule:
- a stack, a fleet, a key or a role made for one repository
- a pool's definition that lists the repositories that it serves
- a run project or a machine image that names a repository
- a step outside the repository that a person repeats for each repository before a pool takes its checks

Does not break it:
- a repository's policy that names the pool, its signer and where its checks may run
- the lead that names the repository of a run when it starts a job on a pool
- a repository's own workflow file, which GitHub reads from the repository, and the chore that writes it
- one group of machines for each system, set up once each

Source: `one-sluice-serves-every-repository-on-a-host`, `a-host-keeps-a-drive-only-through-its-assignment`, `a-machine-that-only-builds-is-a-host-with-no-agents`.
