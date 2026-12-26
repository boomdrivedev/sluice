---
title: Upgrade to the drive's store
description: The steps from a sluice that kept its queue in files or refs to the one that keeps it in the drive's store, which starts with an empty queue.
sidebar:
  order: 9
---

An earlier sluice kept the record of a branch's queue in the clone's git
directory, or in a ref on the branch's remote. This one keeps it in [the
drive's store](/reference/state/#the-drives-store), and reads nothing of
the old record. The first version whose `sluice --help` names
`mark-earlier` is the first that does.

So this upgrade needs an empty queue. What is still open in the old record
is in no queue afterwards, and nobody is told. An older sluice on another
host would go on landing the same branch from the old record. The steps
below prevent both. Later upgrades need none of this: [`sluice
hand-over`](/reference/commands/#sluice-hand-over) is enough.

**Don't install the new sluice first.** Its first command has the running
host process start afresh as the new one, whatever is queued.

## The steps

1. **Check the cloud, where a drive of yours syncs.** A branch on a remote
   waits until its drive's cloud has ordered each decision. Upgrade once
   your cloud takes this version's events. If it doesn't yet, nothing on
   such a branch moves, and `sluice status` says what waits, with the
   cloud's words.

2. **Empty the queue.** Submit nothing more. `sluice overview` names each
   submission that is open: let it land, or take it out with `sluice
   withdraw <id>`. Then run `sluice inbox` in each worktree that submitted,
   and `sluice confirm <key>` for each outcome. The new sluice doesn't know
   an outcome that is left. Do this before any `sluice drain`: a drained
   host starts no test, so what is open there would never end.

3. **Stop the old sluice on every host.** Run `sluice host --stop` on each
   one. Where a service manager keeps `sluice daemon`, stop that service.
   Every host that serves the repository must have stopped before the next
   step.

4. **Install the new sluice, and start it on one host.** Any command that
   changes something starts it, or the service does. The command that
   starts it says at the terminal which branches of its repository had a
   record, and the host's log says it for each clone.

5. **Mark the old records.** Run this in each clone on each host:

   ```sh
   sluice mark-earlier
   ```

   It marks the records in that clone, and those that each of its remotes
   holds. An older sluice refuses a branch at the mark, and says to take a
   newer version. If a remote refuses, the command goes on with the others
   and names it. Run it again once that remote answers.

6. **Bring a pool's workflow up to date.** Skip this without a [pool on
   GitHub Actions](/guides/pools/#github-actions). Set the pool's `action`
   in the policy to the release of sluice's action for this version, run
   `sluice init actions --force`, and commit both to the default branch by
   hand. Do it before the first submission: the old workflow doesn't know
   what the new sluice sends it, and a queue that needs the pool can't land
   the pool's own mend.

7. **Submit again** what you withdrew.

8. **Start the other hosts.** Several hosts share a queue only through a
   drive that syncs. Hosts that shared one through the remote alone don't
   any more: one of them leads the branch, and the others are refused with
   its name. [Attach them to one
   drive](/guides/executors-and-systems/#what-the-hosts-share) first.

9. **Restart `flume host`**, if you run Flume beside sluice. It keeps what
   it read of a branch by the branch's version, and the versions begin
   again.

## What to expect after

The first gate of each branch runs every check once, since no old result
counts. The numbers of submissions go on after the last one that landed on
the remote. `refs/sluice/runs` stays on the remote as history, and nothing
reads it.

If you already installed the new sluice over a queue that wasn't empty,
start at step 3 and submit again whatever was open.
