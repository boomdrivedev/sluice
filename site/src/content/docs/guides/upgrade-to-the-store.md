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
   cloud's words. Check too that each host's [`[peers]
   name`](/reference/configuration/#peers), or its host name where it sets
   none, is the name that it attached to the drive under.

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

4. **Keep a copy of the old records.** Step 6 replaces a record on a remote
   whole, and with it the only list of what was open there. In one clone,
   run this for each remote that your policy names and each that the clone
   fetched a record from, here `origin`:

   ```sh
   git for-each-ref --format='%(refname)' refs/sluice-fetched
   git fetch origin '+refs/sluice/state/*:refs/sluice-earlier/origin/*'
   git for-each-ref --format='%(refname)' refs/sluice-earlier
   ```

   The first command names the remotes that the clone fetched a record from,
   as `refs/sluice-fetched/<remote>/state/<branch>`. The last one names each
   branch that has a record, after its remote. If step 2 left nothing open,
   that is all. Otherwise read [what was open](#what-was-open) now.

5. **Install the new sluice, and start it on one host.** Any command that
   changes something starts it, or the service does. The command that
   starts it says at the terminal which branches of its repository had a
   record, and the host's log says it for each clone.

6. **Mark the old records of that host and of the remotes.** Run this in
   each clone on that host:

   ```sh
   sluice mark-earlier
   ```

   It marks the records in that clone, and those on each remote that
   any table of the default branch's policy names or that the clone fetched a
   record from. It says which policy it could not read, and takes no remote
   from it.
   An older sluice refuses a branch at the mark, and says to take a newer
   version. If a remote refuses, the command goes on with the others and
   names it. Run it again once that remote answers.

   It leaves every other remote alone and names it, because that remote can
   be another team's, whose queue the mark would stop. If the records there
   are yours, give its name: `sluice mark-earlier upstream`.

7. **Bring a pool's workflow up to date.** Skip this without a [pool on
   GitHub Actions](/guides/pools/#github-actions). Set the pool's `action`
   in the policy to the release of sluice's action for this version, run
   `sluice init actions --force`, and commit both to the default branch by
   hand. Take out each step of your own that writes with the job's token,
   such as a push of what the checks built: the job that runs your steps may
   only read now, so such a step fails, and nothing of that run is signed.
   The command names each right that the job had before. A push goes into the
   policy in its place, under
   [`[cache]`](/reference/configuration/#cache-the-push-of-a-runs-files). Do it before the first submission: the old workflow doesn't know
   what the new sluice sends it, and a queue that needs the pool can't land
   the pool's own mend.

8. **Submit again** what you withdrew.

9. **Bring in each other host,** one at a time. Several hosts share a queue
   only through a drive that syncs. Hosts that shared one through the remote
   alone don't any more: one of them leads the branch, and the others are
   refused with its name. So on each:

   1. [Attach it to the drive](/guides/executors-and-systems/#what-the-hosts-share).
   2. Install the new sluice, and start it.
   3. Run `sluice mark-earlier` in each of its clones, for the records in
      them.

10. **Restart `flume host`**, if you run Flume beside sluice. It keeps what
    it read of a branch by the branch's version, and the versions begin
    again.

## Move every computer and the pool's action together

This holds for every repository, whatever its policy says of a
[`[cache]`](/reference/configuration/#cache-the-push-of-a-runs-files). Every
computer that serves the repository, and the `action` of its
[pool](/guides/pools/#github-actions), move to this version at once.

This sluice names the files of each passed test in the result it signs, on a
branch that pushes nothing too. An older sluice doesn't take such a result.
If one runs the queue, it reads the good run of a newer one as signed by
nobody, and blames the submission. One required test that makes files, such
as a site's build, is enough for that. An older sluice also reads a
`sluice check --again` as a plain `sluice check`.

## Name the push, in this order

Skip this if your policy has no
[`[cache]`](/reference/configuration/#cache-the-push-of-a-runs-files) and
needs none.

Every landing commit of this sluice has a
[`Sluice-Signed-Result`](/reference/state/#the-signed-results-a-landing-names)
trailer. Once a branch has a landing with one, a release refuses a later
landing without it. An older sluice writes none, so one host left behind
stops your releases. Move every computer of the repository at once, then go
on:

1. **The computers.** Install the new sluice on each one that serves the
   repository, by the steps above.
2. **The workflow's action.** Set the pool's `action` to the release for this
   version, as step 7 says.
3. **The push on the default branch.** Add `[cache]` to its
   `.config/sluice.toml`. The workflow runs from this branch, so a pool pushes
   by this file.
4. **The push on each open bolt.** Add the same table there. A bolt without
   it lands with `Sluice-Signed-Result: none`, and `sluice submit` warns
   of it.

If you name the push on a bolt first, its pool gets no run of a test that
makes files until the default branch names it too. `sluice status` says so.
The first landing on each branch after its push is named runs each test that
makes files once, whatever it changes.

## What was open

An old record holds one file for each submission that wasn't finished, and
the outcomes that were still to be told. In the copy of step 4, for `main` on `origin`:

```sh
git ls-tree --name-only refs/sluice-earlier/origin/main submissions/
git show refs/sluice-earlier/origin/main:submissions/14.json
git show refs/sluice-earlier/origin/main:branch.json
```

The first command prints a file for each submission. In such a file,
`state` says where it stood, `head` is its commit and `from` is who
submitted it. In `branch.json`, `outbox` lists the outcomes that nobody
was told yet, each with its submission's number.

A branch on no remote has its record in the clone, in the folder
`sluice/<branch>/` of the directory that `git rev-parse --git-common-dir`
prints. Its `submissions/` and `branch.json` read the same way. The mark
replaces the file `version` there and leaves the others, but read them
before you mark.

Once you need the copy no more, remove its refs with `git update-ref -d
refs/sluice-earlier/origin/main`.

## What to expect after

The first gate of each branch runs every check once, since no old result
counts. The numbers of submissions go on after the last one that landed on
the remote. `refs/sluice/runs` stays on the remote as history, and nothing
reads it.

The list of quarantined tests starts empty. A test that was quarantined
fails its check again until a run finds it flaky once more, or passes for
good.

## If you installed it over a queue that wasn't empty

Nothing is lost yet: the new sluice leaves the old records as they were
until you mark them. Go on at step 3, and don't leave out step 4: its copy
tells you what was open and which outcomes nobody was told. Submit that
work again at step 8.
