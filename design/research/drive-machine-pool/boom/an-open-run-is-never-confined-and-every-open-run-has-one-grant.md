The open executor runs the command in the place as one process group, which ends with its run. It holds the cores that sluice gives the run. On Linux, in a `sluice host` whose unit delegates it a cgroup, it also holds the memory that the policy states, as the `memory.max` of the run's own cgroup. A memory limit is no part of what a run can reach.

It keeps every run from the credentials of the host: the signing key, the identity of the host at its provider, and the tokens and sockets of the tools (`a-check-never-reaches-a-credential-of-its-host`). It keeps each run from the same ones, so every open run has the same grant. It holds nothing else, and it confines no run. A run still reads the other files of the host, other checkouts among them. So a record of an open run never says that the run was confined.

Breaks the rule:
- an open run recorded as confined
- an open run that starts under a memory limit or a network limit that it cannot hold
- two open runs recorded under two grants, such as a run under a memory limit and a run under none
- an open run that reaches a credential of the host that another open run is kept from

Does not break it:
- an open run refused before it starts because its policy asks for a limit that the open executor cannot hold
- an open run on Linux that its own cgroup holds to the memory of the policy, recorded with that memory as held
- an open run that finds no way to the signing key of the host, recorded as open

Source: the claims `a-check-never-reaches-a-credential-of-its-host`, `a-run-is-recorded-with-what-its-executor-enforced`, `a-run-that-needs-an-engine-goes-only-to-a-host-with-one`, `a-run-the-hosts-system-switched-under-has-no-outcome`, `sluice-runs-no-readiness-command`, `a-keys-results-are-weighed-only-under-one-grant`, `a-replay-counts-only-through-a-trusted-pass-for-its-key` and `a-memory-kill-ends-only-the-run-that-it-kills-in`.
