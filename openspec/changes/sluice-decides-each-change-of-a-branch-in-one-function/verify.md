# Verify

The work holds. One thing is open before the change can go to its bolt: see
"What is open". This page is for the person who decides on the merge into
`main`. Written on 26 December 2026, at
`e45e4a416`.

## What becomes different for whoever uses Sluice

- **A slow push or test no longer holds a queue.** Each branch has one queue,
  and one function decides each change of it. Merges, tests and pushes run
  beside the queue, each with a time limit.
- **A crash or a restart repeats no landing.** Each decision is an event in the
  drive's store, and Sluice goes on from there. No record is in files or in Git
  refs any more.
- **Several computers share a queue only through a drive that syncs.** A shared
  Git remote alone is no longer enough. A branch on a remote waits while the
  cloud is away, and says so. A branch with no remote needs no cloud.
- **A computer that lost the lead of a branch can't push to it late.** The
  remote refuses the push.
- **Reads answer at once** from the computer's own copy, and say how old it is.
  Flume can be told of each change in place of asking.
- **A pool on GitHub Actions** hands its signed result over as a file of its
  workflow run. The job that runs the branch's code can no longer write.
- **CodeBuild pools are gone.** A policy that names one is refused.
- **New commands:** `sluice branch lead` shows or moves the lead,
  `sluice branch set-aside` frees a taken branch name, and
  `sluice mark-earlier` stops an older Sluice.

## What each computer has to do at the switch

The merge installs nothing. Each computer goes on with the version that it has,
and nothing runs differently until somebody switches it. The new Sluice starts
with an empty queue and reads nothing of the old one, so the order matters:

1. Check that the drive's cloud takes the new events.
2. Let the open work land or withdraw it, and confirm each outcome.
3. Stop the old Sluice on every computer that serves the repository.
4. Keep a copy of the old records.
5. Install the new Sluice, and start it on one computer.
6. Run `sluice mark-earlier` in each clone there.
7. In a repository with a pool, name the new release of Sluice's action and run
   `sluice init actions --force`.
8. Submit the withdrawn work again.
9. Bring in the other computers one at a time, each attached to the drive.
10. Restart `flume host`.

The first gate of each branch then runs every check once. The commands are in
`site/src/content/docs/guides/upgrade-to-the-store.md`.

## What is not in it

- **Ten runs in a row of each test program**, by the person's ruling.
- **The known failures: 163 points**, counted today in the part "Sluice" of
  `tonight/after-the-merge.md` in the trackers folder. They hold faults, doubts,
  missing tests and wrong words. At least one is mended since and still listed.
  Points that lose work, stop a branch for good, let a failed check land or leak
  a secret were to go back to work, by that list's own rule. Three to know:
  - While one decision waits for the cloud, no submit, withdraw or confirm goes
    through on any branch of that repository.
  - Two submissions in one push are both judged by the checks from before the
    push, so the second can land without a check that the first adds.
  - With a remote and no signers, a new lead lands what the earlier lead's
    computer said passed, with no second look.
- **What has to be done before a repository switches**, such as the release of
  Sluice's action that fits this version. It is in `tonight/before-the-move.md`
  and at the end of the list above.
- **The later pieces** that `proposal.md` names under "Out of scope".

Main will write records in a new form that production can't read yet. No computer gets this version before the switch, because each one names its version by hand. One of your rules says main should wait for production; that starts to hold with the first production deploy that reads the new form.

The tool's site will describe the new tool while every computer still runs the old one.

## What is open

The archive of this change succeeds, and every spec that it writes is valid.
After it, `root:changes` fails, which the bolt's gate requires, because two
other open changes amend a requirement that this change replaced:

- `sluice-host-makes-each-change`: "A held landing's submissions are their
  submitters'" now has the name "The submissions of a held landing stay their
  submitters'".
- `sluices-actions-pool-is-proven-live`: "Run records are signed statements" is
  gone. That change, with none of its 5 tasks done, keeps signed runs in
  `refs/sluice/runs`, which nothing reads any more.

In a scratch copy, the new name in the first and the second one removed make
`check-changes.sh` pass, with 13 open changes. Both changes belong to other
work, so boomdrive-planner decides.

## What was checked, and by whom

| Check | Outcome |
|---|---|
| The whole gate, on the Mac Studio at `3f70c3abf` | 36 tasks and 3,470 tests, no failure, as boomdrive-planner reports. Only `tasks.md` changed since |
| Format, lint and types, by this stage at `e45e4a416` | passed, 7 tasks |
| `origin/main` | nothing new to merge |
| The tasks, as `openspec instructions apply` reads them | 83 of 83 done |
| `openspec validate --strict` | valid |
| `root:format`, `root:specs` and `root:changes` with the change archived, uncommitted | `root:changes` failed, as "What is open" says |
| The code against the requirements | read by a second agent, commit by commit, as boomdrive-planner reports. This stage read no code again. `design.md` names the tests of each requirement |
