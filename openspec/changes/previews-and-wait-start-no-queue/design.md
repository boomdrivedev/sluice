# Design

## Context

See proposal.md for why. The brief of the fix main--previews-starts-no-queue, 2026-12-07, from afterthought-ops' signal `sluice-previews-starts-a-repositorys-queue`, states what holds:

> `sluice previews`, and every other command that only reads (status, wait, inbox, previews and the like), starts no queue, makes no queue's state and runs no executor. Where a repository has no queue yet, the read says so and changes nothing. Only an act that asks for work (a submit, an exec, a preview, a release) may start a queue. Nothing else in sluice's behaviour changes.

The accepted claims that bind it:

- `a-read-of-sluice-changes-nothing@08ee49e27b00`: a read starts no host process, has no hook put back, writes no record or ref, takes no pass and has no remote asked. Its body names `sluice previews` and `sluice wait` as changes that start `sluice host` where none answers.
- `the-host-process-keeps-nothing-the-records-do-not-hold@f3fce0cc01d9`: the host process finds its repositories in an index in the state of the host.

What main holds now:

- `host_process::answer` calls `protection::put` before each change. `protection::asked` gives `sluice previews` `Put::Back` and a wait `Put::Install`.
- `changes::answer` makes the change, then calls `note`, `Tasks::told` and wakes the repository's task, so a pass begins, for every change that `changes::is_read` does not name. `sluice previews` is one of those changes.
- `reads::wait` calls `note` and `Tasks::read` for each step, which makes the repository's task where none is and makes a reading due.
- `note` writes the repository into the host's index. A host that starts reads its index and holds each repository it lists.
- The other reads, the home view, status, overview, forecast, inbox and outcomes, note nothing and make no task (`a-read-of-sluice-changes-nothing`).

The other tools of the family have no queue of their own to start, so no other tool does this act. flume's reads start no agent, as sluice's reads start no queue; nothing in flume or boomdrive differs from this design.

## Decisions

### D1. A repository has a queue where the host's index lists it

A repository's queue on a host is the host's note of it in its index: the host takes up each listed repository when it starts, passes it, and takes in its pull requests. So `sluice host` reads its index to tell whether a repository has a queue on this host.

Options: the index; the repository's task in the scheduler; or the records of its branches. A watch makes a task of a repository that no change noted, so a task tells nothing of a queue. A branch's records can stand on its remote, kept by another host, while this host serves none of it. The index is what makes a host take a queue up, so the index is taken.

### D2. A listing and a wait of a repository with no queue are answered first

`no_queue::answer` takes each request that the connection reads. For a listing of previews and a wait's step, it resolves the folder to its repository, as a read does, and reads the host's index. Where the index lists the repository, it gives nothing, and the request goes on as now. Where it does not, it answers the request at once. `host_process::answer` asks it before `protection::put`, so no hook is put back or installed, and before `changes::answer` and `reads::wait`, so nothing is bound, noted or woken. The host's log says each such answer in one line.

An index that cannot be read tells nothing of a queue. The request then starts none, and fails with exit 3, naming what it could not read.

Options: check inside `changes::answer` and `reads::wait`, after the hook; or check once, before the hook. The hook is part of what a change does to a repository, so the check comes first, in one place.

### D3. What each one says

`sluice previews` in a repository with no queue says `no previews: this repository has no queue on this host`, and exits 0: it lists the previews on the host, and there are none. With `--json`, it prints `[]`, the list that crew and boomdrive read, and says the words on standard error, so no reader of the list breaks.

`sluice wait` says `nothing to wait for: this repository has no queue on this host`, as a wait says a submission that it does not find: kind `not_found`, exit 1. Where the wait names a branch, by `--branch` or as its target, `next` names `sluice submit <branch>`.

Options: exit 3 for the wait, as sluice failing itself; or exit 1, as a wait for a number that names no submission. Nothing failed: the wait read the host and found no queue. Exit 1 is taken.

### D4. What stays as it is

In a repository that the index lists, `sluice previews` frees each preview whose checkout is gone and lists the rest, and a wait takes its steps, each as now. Both still start `sluice host` where none answers, as the accepted claim says.

The other changes, `sluice amend`, `sluice withdraw`, `sluice confirm`, `sluice branch`, `sluice protect` and `sluice init`, keep noting the repository. Each changes something. The brief asks that nothing else change, so this change leaves them.

### D5. The claim

The rule is a new version of `a-read-of-sluice-changes-nothing`: its statement adds that `sluice previews` and `sluice wait` start no queue of a repository that has none on the host, and say so. Its body names the listing of 2026-12-06 among what breaks the rule. The version rests on `the-host-process-keeps-nothing-the-records-do-not-hold@f3fce0cc01d9` for the index. Its provenance is this brief.

## Risks / Trade-offs

- [A waiting submit whose note of the repository failed] → its wait's first step finds no queue, and ends with exit 1. `note` fails only where the host's state folder cannot be written, and the host's log says so.
- [A wait on a pull request of a repository that no host here served] → it ends at once, where it once started the queue to take the request in. A submit or `sluice exec` starts the queue.
