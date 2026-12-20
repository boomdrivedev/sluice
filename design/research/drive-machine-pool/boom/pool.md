The word "pool" names a named group of machines where a check may run. A pool's type is how a run reaches its machines. A pool of hosts holds machines that run sluice and claim runs themselves, such as a Mac Studio set aside for checks or EC2 machines that grow and shrink. A GitHub pool starts a machine for each run, on GitHub's machines or on CodeBuild machines that run GitHub's jobs.

Breaks the rule:
- the word "pool" for one host's own runs
- the word "pool" for a list of hosts that a repository's policy writes out by name
- the word "pool" for flume's list of accounts, in sluice

Does not break it:
- a pool of hosts with one machine
- a pool's run job and sign job, which together run and sign one run
- a pool of hosts and a GitHub pool in one policy, each with its own name

Source: the claims `a-pools-job-start-is-its-claim-and-a-lost-job-lapses`, `a-run-is-taken-only-by-a-written-claim`, `a-pool-gets-a-run-only-when-no-live-host-has-room` and `a-machine-that-only-builds-is-a-host-with-no-agents`. The person, 2026-12-19: "Why can't they both be pools with just different providers?"; and 2026-12-20, taking "pool" for every kind: "Yes to your recommendations."
