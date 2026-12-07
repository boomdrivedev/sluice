# Proposal

## Why

Listing previews starts a repository's queue. On 2026-12-06 at 21:20:55Z, on the host chuck-herdr-alpha (sluice 0.116.8), `sluice previews` ran in five Willdan repositories that the host had never read: cortex-kit, willdan-marketplace, geoiq, gvc-kit and knowledgebase-spike, each with `.config/sluice.toml` since 12-04. `sluice host` took each listing as a change and noted each repository in its index. Within two seconds the host took each queue, took the open pull requests in, could not start equip, and sent cortex-kit #29 and #31 and willdan-marketplace #24 back as blamed. afterthought-ops raised it as the signal `sluice-previews-starts-a-repositorys-queue`, in afterthought/crew-state under `signals/`.

`sluice host` answers `sluice previews` as a change, because a listing frees each preview whose checkout is gone. After every change, `changes::answer` notes the repository in the host's index, tells its scheduler of a change and wakes its task, so a pass begins. A wait's step notes the repository the same way in `reads::wait`. Both put back or install the branch protection's hook first.

## What Changes

- `sluice previews` and `sluice wait` start no queue. Where the host's index lists no queue of the repository, `sluice host` answers each one before it puts back a hook or binds the repository. It notes nothing, makes none of the queue's state, takes no pass and runs no check.
- `sluice previews` in such a repository prints `no previews: this repository has no queue on this host` and exits 0. With `--json`, it prints the empty list, `[]`, and says the words on standard error.
- `sluice wait` in such a repository says `nothing to wait for: this repository has no queue on this host`, as a wait says a submission that it does not find, and exits 1. With `--json`, its output is the error document of kind `not_found`, whose `next` names `sluice submit <branch>` where the wait names a branch.
- In a repository whose queue the host holds, both commands do what they do now.
- A command that changes something keeps starting the queue: a submit, `sluice exec`, `sluice preview`, `sluice release` and every other change.
- Both commands still start `sluice host` where none answers. A host started so takes up the queues that its index lists, and no other.

Claims that this change makes hold: `a-read-of-sluice-changes-nothing@08ee49e27b00` and `the-host-process-keeps-nothing-the-records-do-not-hold@f3fce0cc01d9`.

Claims that this change proposes or amends: a new version of `a-read-of-sluice-changes-nothing`, which says that `sluice previews` and `sluice wait` start no queue.

## Out of scope

- The other changes: `sluice amend`, `sluice withdraw`, `sluice confirm`, `sluice branch`, `sluice protect` and `sluice init`. Each changes something, and keeps starting the queue as now. Whether a setup command starts a queue is a question for its own change.
- `sluice previews` and `sluice wait` as reads that start no host process. The accepted claim names both as changes that start `sluice host` where none answers, and this change keeps that.
- The queues that the five Willdan repositories hold now. Each one is the host's to keep or forget, by its operator.

## Capabilities

### New Capabilities

None.

### Modified Capabilities

- `resident-reads`: `sluice host` answers a listing of previews and a wait of a repository with no queue, and starts none.

## Impact

- `crates/sluice/src/host_process/no_queue.rs`: the answer to a listing or a wait of a repository with no queue.
- `crates/sluice/src/host_process/mod.rs`: the connection asks it first, before the hook and any binding.
- `crates/sluice/tests/end_to_end/commands.rs`: the regression test.
- The site's command reference, where it says what `sluice previews` and a change do.
