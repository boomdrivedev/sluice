# Proposal

## Why

Asking sluice how things stand can change things. On 2026-12-02, on a client's live repositories, a status read started a background `sluice host`, and that host rewrote a repository's git hooks. The punch list of afterthought-design named it a hand-off to fix first. boomdrive-design ruled: a read never starts a host or rewrites hooks.

Today each read reaches `sluice host` with `Client::reach`, which starts one where none answers. `sluice host` then puts back the branch protection's hook of each folder a read names, notes the repository in its index, and makes a reading due, which can ask the repository's remote and take a pass. A forecast's second ask has the remote asked at once, and a watch's opening does too.

## What Changes

- **BREAKING**: a read starts no `sluice host`. The reads are the home view, `sluice status`, `sluice overview` with or without `--watch`, `sluice submit --check`, `sluice submit --status`, `sluice inbox`, `sluice protect --list`, `sluice forge check` and `sluice pool check`. Where no `sluice host` answers, a read says that no sluice host runs and that a read starts none, names `sluice daemon`, and exits 3; with `--json`, that is the one error document on its output. It makes no folder of the host's state. A read still has an older `sluice host` that answers hand over, as each command does.
- `sluice previews` and `sluice wait` stay changes: listing the previews frees each one whose checkout is gone, and a wait takes its submission's steps. `wt submit`, a change, reaches `sluice host` before it reads what stands.
- `sluice host` puts back and installs no hook for a read. A command that changes something keeps what it does: a submit, a wait, a step and `sluice run` install the hook, and every other change puts it back where it stands for another sluice.
- `sluice host` notes no repository in its index for a read, makes no task for it, makes no reading due for it, and calls for no ask of a remote. A one-shot read waits only for a reading in flight that covers a command's last change, and otherwise answers from the reading the host last kept. A forecast forms from what the host keeps, and reads nothing afresh.
- A watch's opening calls for no ask of a remote. A watch of a repository that no change noted has `sluice host` look at the repository alone: it binds no worker, takes no pass and asks no remote. The repository stays in the host's file watch while something follows it.
- `sluice inbox` hands over what is owed where a `sluice host` answers, and records that hand-over, as `the-round-pushes-an-outcome-at-most-once@a0cf3c266a25` needs. Where none answers, it hands over nothing, and each outcome stays owed.
- The session start note, where `sluice protect --list` says that no sluice host runs, says that the repository lands work through sluice and that its protected branches could not be read, and tells the session to submit rather than push.
- The setup skill starts `sluice daemon` before `sluice forge check` and `sluice pool check` where no `sluice host` runs.

Claims that this change makes hold: `reads-go-through-the-resident@69134e5825d7`, `clients-never-fetch-or-start-a-tool@8aa9c57f19b2`, `a-forecast-forms-what-a-submit-would-and-changes-nothing@d4928ce8b735`, `the-round-pushes-an-outcome-at-most-once@a0cf3c266a25`.

Claims that this change proposes or amends: a new invariant `a-read-of-sluice-changes-nothing`, a new version of `the-service-manager-starts-each-resident@d0e66e466414` (a read starts no resident on a bare install), and a new version of `the-hook-runs-the-sluice-that-installed-it@10c9c99ccc85` (a read rewrites no hook).

## Out of scope

- The git hook and the Claude Code guard. Each judges a write that git or a session makes, so each keeps starting `sluice host` where none answers. Neither has `sluice host` put back a hook.
- `sluice wait`. A wait takes the steps of its submission, a round among them, so it is a change, and keeps starting `sluice host`.
- A watch of a repository that a change noted. `sluice host` serves that repository, and a watch keeps following its passes as it does now.
- flume's and boomdrive's reads. `flume status` starts `flume host` on a bare install. The new version of `the-service-manager-starts-each-resident` binds each tool, and each tool's own change builds its row.

## Capabilities

### New Capabilities

None.

### Modified Capabilities

- `host-clients`: a read reaches `sluice host` only where one answers, and starts none.
- `resident-reads`: `sluice host` answers a read and changes nothing for it.
- `overview-reader`: a one-shot read starts no host, and waits for no reading of its own.
- `forecast`: a forecast forms from what the host keeps, starting no host and reading nothing afresh.
- `branch-protection`: only a command that changes something puts the hook back.
- `resident-subscriptions`: a watch's opening asks no remote, and a watch of a repository that no change noted takes looks alone.
- `inbox`: an inbox with no `sluice host` hands over nothing.
- `plugin-guard`: the session start note where no `sluice host` runs.

## Impact

- `crates/sluice/src/host_process/client.rs`: a way to the host that starts none.
- `crates/sluice/src/asks.rs`: each read asks only a host that answers.
- `crates/sluice/src/subscriber.rs`, `crates/sluice/src/host_process/ask.rs`: a watch starts no host.
- `crates/sluice/src/host_process/protection.rs`: a read puts back no hook.
- `crates/sluice/src/host_process/reads.rs`, `tasks.rs`, `mod.rs`: a read notes nothing, makes no task and no reading due; a watch-only repository takes looks alone.
- `plugins/sluice/scripts/session-context.sh`, `plugins/sluice/skills/setting-up-sluice/SKILL.md`.
- The site's command reference, where it says a read starts `sluice host`.
