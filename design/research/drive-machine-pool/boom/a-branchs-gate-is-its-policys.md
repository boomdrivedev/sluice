A branch's gate is what its policy states. The policy states the checks that the gate requires, the signers that it trusts, and what each signer may claim. It states the systems for each check, where each check may run, and how a flaky key reads. It states whether sluice tests each candidate or the deepest first. It states the bounds of the window, the hold, and the time limit of a candidate. sluice gives no gate a meaning of its own. Where no gate run is recorded at a worktree's head, the submit first checks that the work merges onto the branch. It then runs, in the worktree, the gate's checks that may run on the branch's hosts. A worktree is on a host, so a check that the policy's `[runs_on]` keeps to pools stays out of that run, and runs on the combination in its pool (`a-policy-lists-where-a-check-may-run`). Work that fails there never enters the queue.

Breaks the rule:
- A gate setting that sluice reads from a source other than the branch's policy, such as the host's settings.
- A submission that sluice refuses for a reason that is not in the branch's gate, such as which files its work touches.
- A submit option that sets a check, a signer or a time limit for one submission.

Does not break it:
- A submit that sluice refuses because the worktree holds changes that are not committed, or because the worktree has no branch checked out. These refusals say nothing of the gate.
- A submit that stops before the queue because the gate's checks failed in the worktree, or because the work does not merge onto the branch.
- A worktree's run that leaves out a check that the policy's `[runs_on]` keeps to pools, and a submission that enters the queue with no run of that check.
- The defaults that apply when a branch's table leaves a key out. sluice tests each candidate, with a window of one to four. A flaky key reads as failed, and each candidate has one hour.

Source: the claims `a-branchs-window-grows-on-a-pass-and-shrinks-on-a-failure`, `a-run-is-taken-only-by-a-written-claim`, `deepest-first-blames-only-after-the-skipped-candidates-have-verdicts`, `a-flaky-key-reads-as-the-policy-says-whatever-came-first`, `a-run-past-its-time-limit-ends-and-reads-as-failed`, `the-lease-and-the-sign-of-life-bound-are-the-hosts-settings`, `a-passed-candidate-waits-for-a-deeper-one-no-longer-than-the-hold`, `work-with-no-gate-run-at-its-head-runs-the-gate-before-the-queue` and `a-policy-lists-where-a-check-may-run`.
