# Proposal

## Why

deneb's git storm comes from sluice's clients. Its git hook starts twelve processes for each ref change. The Claude Code guard starts five processes on each Bash call. The herdr segment runs git every five seconds, and the herdr forecast and the board run git on each overview. `wt-submit` starts `sluice` up to five times and `wt` up to three times in one run. `sluice host` itself starts five git processes to read one worktree. The accepted host design says each client reaches its resident alone, and the resident reads git in process. The resident half is built or in flight. The client half was never built. The person, 2026-12-03: "we knew this a month ago and are still trying to fix it... we have a daemon that manages the sub processes and commands attach to daemon. this isn't new."

This change builds sluice's row of that design whole. The inventory of every caller, read on main at `028928cc`, is the list of what changes: `~/.local/state/boomdrive-unstick/reviews/sluice-command-programs.md`.

Claims that this change makes hold:

- `clients-never-fetch-or-start-a-tool@8aa9c57f19b2`, for every command, `wt-submit`, the git hook and the plugins.
- `reads-go-through-the-resident@69134e5825d7`, for the Claude Code hooks, the board and the herdr plugin.
- `residents-do-the-network-and-git-work@a2d68cf95ffe` and `one-github-client-per-host@786dccccffe1`, for `sluice forge check`, `sluice init` and `sluice pool check`.
- `residents-learn-of-change-from-events-and-poll-once-a-minute-as-a-backstop@93e1b76a8138`, for a worktree's head, branch and remotes.

Claims that this change keeps holding: `one-subscription-per-plugin@57eb4dfbd366`, `a-forecast-goes-to-the-reader-that-can-act-and-sluice-keeps-none@45e677ba2813`, `a-worktrees-release-that-frees-nothing-writes-nothing-and-starts-no-host-process@654dbdd80fb0`, `wt-submit-is-sluice-submit-and-removes-the-worktree-on-landing@96ff9eeebca7`, `the-git-hook-asks-sluice-host@33bf194a52c8`, `the-hook-runs-the-sluice-that-installed-it@10c9c99ccc85`, `the-service-manager-starts-each-resident@d0e66e466414`, `every-call-to-a-remote-runs-under-one-retry-policy@eed044751088`, `one-forge-read-per-repository-per-interval@b3b6757cea2d`.

## What Changes

- `sluice host` reads each worktree, branch, head and remote address in process with gix. It starts no git to read them. git stays a worker only for a call that reaches a remote, for forming a combination's tree, and for a change to the worktrees.
- A subscription follows a worktree. A client asks `{"worktree":"<folder>"}`, and `sluice host` sends a `worktree` line: the repository, the worktree's top, its branch, its head, how many commits it is ahead of each branch that sluice lands on there, and its remotes' addresses. `sluice host` sends the line again when a file event says one of these changed, and reads it again once a minute where no event came.
- `sluice overview --json --watch --stdin` takes `worktree <folder>` on its input, and prints each `worktree` line.
- **BREAKING**: `sluice release` of a worktree asks `sluice host` alone. Where no `sluice host` answers, it says so, frees nothing and exits 0. It opens no repository and starts no git, no fetch and no token command.
- `wt-submit` asks `sluice host` on its socket, in its own process, as `sluice` does. It starts no `sluice`. It reads worktrunk's `[merge] remove` from worktrunk's user config file, and starts no `wt` to read it. It starts `wt remove`, on purpose, and nothing else.
- The git hook's script starts `sluice` only in the `prepared` state. It reads its input and finds its folder with shell built-ins.
- **BREAKING**: the Claude Code guard asks `sluice host` through the new hidden command `sluice guard`, which judges the Bash call. The guard script starts no program for a Bash call that names no push, merge, ref update or pull request merge. `sluice host` finds a pull request's base among the open pull requests it holds. The guard starts no git and no `gh`.
- The session start hook asks `sluice protect --list --json` for the protected branches. It starts no git, and no `sluice --version`.
- **BREAKING**: the board holds `sluice overview --json --watch --stdin` as its one subscription, and follows its session's worktree on it. It takes the head and the commits ahead from the worktree's line, and starts no git. It reads a log's last lines in its own process.
- The herdr plugin follows each pane's worktree on its one subscription. Its watcher, its forecast, its popup and its segment start no git. The segment starts no program at all: it reads the line that the watcher writes from the subscription.
- **BREAKING**: `sluice forge check`, `sluice init actions`, `sluice init codebuild` and `sluice pool check` are asks of `sluice host`, as every other command is. The command sends its folder, its arguments, and `GH_TOKEN` or `GITHUB_TOKEN`, `AWS_PROFILE` and `AWS_REGION` from its environment where they are set. `sluice host` reads the repository, runs the credential command and calls the forge and AWS. The command starts no `gh`: a check that needs the operator's own token reads it from `GH_TOKEN` or `GITHUB_TOKEN`.
- `sluice submit --check` with several worktrees is refused before the command opens a repository.
- A command opens a repository in its own process only for a pool's job, `sluice job`, whose machine runs no `sluice host`.

## Out of scope

- The resident's skeleton: its runtime, its children and its tasks. The change `sluice-runs-on-the-residents-skeleton` moves `sluice host` onto `weir-resident`. This change's code waits until that change lands, since both change `sluice host` and the commands.
- `sluice job run`, `job sign`, `job record` and `job release`. A pool's machine runs no `sluice host`, so a job keeps its git and its programs.
- `sluice supervise` and `sluice credential`. `sluice host` starts the first as its worker, and git under a worker of `sluice host` starts the second.
- The herdr plugin's reads of herdr, `herdr pane list` and `report-metadata`, and its own state files at herdr's events. They read nothing of sluice or git.
- flume's and boomdrive's clients. Each tool's change builds its own row.

## Capabilities

### New Capabilities

- `host-clients`: what each client of `sluice host` starts and opens. A command, `wt-submit`, the hooks and the plugins reach `sluice host` only through its socket or one subscription.

### Modified Capabilities

- `resident-reads`: `sluice host` reads a worktree, a branch, a head and a remote's address with no git process. A setup command is an ask of `sluice host`.
- `resident-subscriptions`: a subscription follows a worktree. The watch command takes `worktree <folder>` on its input.
- `place-release`: a worktree's release goes through `sluice host` alone, and frees nothing where none answers.
- `worktrunk-submit`: `wt submit` asks `sluice host` in its own process, and reads worktrunk's setting from its file.
- `branch-protection`: the hook's script starts `sluice` only to decide.
- `plugin-guard`: the guard asks `sluice host` through `sluice guard`, and the session start note takes the protected branches from `sluice protect --list --json`.
- `plugin-board`: the board's one subscription is `sluice overview --json --watch --stdin`. It follows its worktree there, and runs no git.
- `herdr-watch`: the watcher follows each pane's worktree on its subscription, and runs no git.
- `herdr-sidebar`: the ahead token takes its head and its count from the worktree line.
- `herdr-status`: the segment starts no program, and the popup finds its repository from the watcher's state.
- `forge-identity`: `sluice forge check` runs in `sluice host`, and reads the operator's token from the caller's environment.

## Impact

- The protocol of `sluice host`: the subscription's `worktree` ask and line; the requests `guard`, `protected`, `forge-check`, `init` and `pool-check`. `release` of a worktree asks only a host that answers.
- `crates/sluice/src/profiles/worktrunk/mod.rs`, `profiles/mod.rs`, `profiles/places/worktrees.rs`, `profiles/local_refs.rs`, `profiles/pushed_refs/transport.rs` and `protect.rs`: each git read becomes a gix read.
- `crates/sluice/src/main.rs`: the client half moves into the library, so `wt-submit` calls it. The release's own path and the setup commands' own paths go.
- `crates/sluice/src/profiles/worktrunk/wt_submit.rs` and `flow.rs`: `Tools` over the socket.
- `crates/sluice/src/protect.rs`: the shim.
- `plugins/sluice/scripts/`: `guard.sh`, `session-context.sh`; `protected.sh` goes.
- `plugins/sluice-board/hooks/register.tsx` and `board.ts`.
- `plugins/herdr/bin/` and `lib/`: `watch.sh`, `document.sh`, `forecast.sh`, `segment.sh`, `status.sh`, `common.sh`, `panes.sh`, `keep.jq`.
- The site's command reference, the README and the using-sluice skill, for `sluice guard`, `sluice protect --list` and a release with no host.
- A measure of the processes started each minute on deneb, before and after.
