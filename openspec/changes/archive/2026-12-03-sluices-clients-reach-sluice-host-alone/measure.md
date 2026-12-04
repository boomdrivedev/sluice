# Measure: sluices-clients-reach-sluice-host-alone

The measure that design.md names in its section "The measure", run on
deneb on 2026-12-04. Each run counts the processes that sluice's clients
and its host start, from `sudo eslogger exec fork`.

## Result

| | Before, v0.115.3 | After, v0.116.5 |
|---|---:|---:|
| Processes started in 15 minutes | 3987 | 2346 |
| In minute 0, while the session ran | 1691 | 1310 |
| In each of minutes 1 to 14, idle | 164 | 74 |
| Clients' starts of git | 191 | 10 |
| Clients' starts of `gh` or `wt` | 0 | 0 |

The change does not hold as written. The second run's count is the
lower: 2346 against 3987. But clients of the second run start git 10
times, and the design asks for none.

Each of the 10 is `git rev-parse --path-format=absolute --git-common-dir`.
The `sluice` that deneb installs starts it before each `sluice` command
that a client runs. That `sluice` is a shell wrapper from swancloud,
`packages/sluice-telemetry`, around the release's binary. The wrapper
reads the repository's folder to turn telemetry off for some folders.
Then it starts the binary. As a client, the release's own binary starts
no git, `gh` or `wt`. Its plugins and its git hook start none either. No
code changed.

The clients that start git in the second run:

| Client | Its `sluice` command | git started |
|---|---|---:|
| sluice plugin, the guard on a push | `sluice guard` | 5 |
| sluice plugin, the session start note | `sluice protect --list --json` | 1 |
| board | `sluice --version`, `sluice inbox`, `sluice overview` | 3 |
| herdr plugin, the watcher's source | `sluice overview --json --watch --stdin` | 1 |

In the first run, the clients' own scripts start git 191 times. The tab
bar's segment starts 179 of them, one every 5 seconds.

## The runs

The two runs ran one at a time, each for 15 minutes from its start.

| | Before | After |
|---|---|---|
| sluice | v0.115.3, `sluice-aarch64-darwin.tar.gz` of the release | v0.116.5, deneb's installed `sluice` |
| Plugins | sluice, sluice-board and herdr from the tree at tag v0.115.3 | the same from the tree at tag v0.116.5 |
| Span | 18:39:33Z to 18:54:33Z | 18:54:49Z to 19:09:49Z |
| The session | 18:39:44Z to 18:40:19Z | 18:55:00Z to 18:55:36Z |
| Load average at start | 9.43 7.99 9.12 | 7.06 6.62 7.33 |
| Load average at end | 7.25 6.64 7.34 | 10.46 9.48 8.28 |

Each run had these parts, all in a folder of its own, `/tmp/sm-before`
or `/tmp/sm-after`. herdr's socket path must be short, so the folders
are in `/tmp`.

- **The host.** `sluice daemon` of the run's release, as deneb's
  service manager runs it, with `XDG_STATE_HOME` and `XDG_CONFIG_HOME`
  in the run's folder. The daemon started in that folder, which no
  repository holds. Its config is the user's sluice config without
  `[forge]` and `[signing]`, under the peer name `measure-before` or
  `measure-after`, with telemetry off. The host was no GitHub client
  (`one-github-client-per-host@786dccccffe1`). Its git commands named
  only the run's scratch repository and its origin. The run's state
  folder had no host of another release: `host/newest` names the run's
  release (`a-newer-command-replaces-an-older-host-process@0bd99319aba5`,
  `the-host-process-writes-only-into-the-state-folder-it-started-with@fb694671a4a8`).
  deneb's own host, `org.nixos.sluice`, served nothing of the run.
- **The herdr session.** `herdr --session measure-v0.115.3 server` or
  `measure-v0.116.5`, herdr 0.9.5, with `XDG_CONFIG_HOME` and
  `XDG_STATE_HOME` in the run's folder. Its `plugins.json` links the
  run's herdr plugin alone, and its `config.toml` holds the plugin's
  sidebar rows and tab-bar segment, every 5 seconds. No herdr session
  that runs on deneb changed. No client was attached: the server runs
  the segment all the same.
- **The scratch repository.** sluice at the run's tag, with a local bare
  repository as `origin`, so no push reached GitHub. Its
  `.git/hooks/reference-transaction` is branch protection's hook, put in
  place before the run by the run's own `sluice protect`, as a
  repository on deneb has it once work is submitted from it.
- **The session.** One `claude -p` of Claude Code 2.1.327, model Sonnet,
  in a pane of the run's herdr server, in the scratch repository. It
  loaded the run's sluice and sluice-board plugins with `--plugin-dir`,
  and none of the user's plugins, hooks or MCP servers
  (`--setting-sources project,local --strict-mcp-config`). The script
  is the same for both runs: 30 Bash calls, each as written, in order.
  Five calls commit, five push the branch to `origin`, one after each
  commit, and the other 20 are no push. Both sessions ran the 30 calls exactly as written.

```
git switch -c measure/script, ls, pwd, date -u,
  commit round 1, git push -q origin measure/script,
echo round 2, wc -l README.md, head -3 README.md, uname -s,
  commit round 2, push,
echo round 3, ls .config, head -5 .config/sluice.toml, whoami,
  commit round 3, push,
echo round 4, ls plugins, date -u, true,
  commit round 4, push,
echo round 5, ls crates, pwd, date -u,
  commit round 5, push
```

A commit is `printf 'round N\n' >> measure.txt && git add measure.txt
&& git commit -q -m "chore: measure round N"`.

- **eslogger.** `/usr/bin/eslogger exec fork --format json` ran as the
  root launchd job `dev.boomdrive.sluice-measure-eslogger` in the system
  domain, from before each run's start to after its end. The system
  refuses an Endpoint Security client to a process under herdr or a
  shell, and the person gave `/usr/bin/eslogger` alone Full Disk Access.
- **ops.** Each run's start and end went to ops with
  `flume message boomdrive/ops`.
- **The end.** At each run's end, the measure ended the host and the
  herdr server by their process IDs, then each of their processes still
  running, by its process ID. No process of a run ran on after it
  (`nothing-detached@f807c7f5fcea`,
  `an-agent-ends-only-the-processes-it-started@0512a79835ee`).

## How the processes were counted

`count.py`, below, reads the run's eslogger file and the process IDs of
the run's host, herdr server, pane and claude process. It follows each
`fork` from parent to child, and counts each `exec` of a process that
descends from:

- the run's sluice host (source **host**);
- the claude process (sources **sluice plugin**, **board**, **git hook**,
  **script** and **Claude Code**);
- a tab-bar segment run or a plugin run of the run's herdr server
  (sources **herdr segment** and **herdr plugin**).

The clients are the herdr segment, the herdr plugin, the sluice plugin,
the board and the git hook. The script's own commands and Claude Code's
own commands count in the total but are no client: they are the same in
both runs. The host and the server themselves, and the claude process
itself, do not count. An `exec` counts once, under its program: the
base name of the file it runs. A shell script counts under its
interpreter, `sh` or `bash`. `/bin/sh` runs bash, so a `sh` script
counts as `sh` and `bash`.

Counted apart, and not in the totals: the pane's shell before it ran
the session, and herdr's own children that are no segment and no plugin
run (24 `curl` in each run). The events are in eslogger's order, and
none came out of order.

The host's own git commands run the git hook too: 135 times in each run,
for the host's fetches. Those runs descend from the host, and count
there. In each run, the host's git is 45 fetches from `origin`, three
each minute, with the `git-upload-pack`, `rev-list` and `maintenance`
that each fetch starts. In the after run, the host's one
`git rev-parse` is the wrapper's, before the daemon starts.

## Processes by source

Both runs, each over its 15 minutes.

| Source | Before | After |
|---|---:|---:|
| host | 908 | 499 |
| herdr segment | 1834 | 720 |
| herdr plugin | 433 | 642 |
| sluice plugin | 289 | 144 |
| board | 3 | 9 |
| git hook | 320 | 134 |
| script | 98 | 98 |
| Claude Code | 102 | 100 |
| **all** | **3987** | **2346** |

## Processes by source and program

| Source | Program | Before | After |
|---|---|---:|---:|
| host | `git` | 187 | 183 |
| host | `bash` | 181 | 181 |
| host | `sh` | 135 | 135 |
| host | `cat` | 135 | 0 |
| host | `dirname` | 135 | 0 |
| host | `sluice` | 135 | 0 |
| herdr segment | `bash` | 360 | 360 |
| herdr segment | `path_helper` | 180 | 180 |
| herdr segment | `sh` | 180 | 180 |
| herdr segment | `dirname` | 358 | 0 |
| herdr segment | `cksum` | 187 | 0 |
| herdr segment | `cut` | 187 | 0 |
| herdr segment | `git` | 179 | 0 |
| herdr segment | `mkdir` | 179 | 0 |
| herdr segment | `basename` | 8 | 0 |
| herdr segment | `date` | 8 | 0 |
| herdr segment | `jq` | 8 | 0 |
| herdr plugin | `jq` | 128 | 173 |
| herdr plugin | `sleep` | 60 | 60 |
| herdr plugin | `cksum` | 31 | 68 |
| herdr plugin | `cut` | 31 | 68 |
| herdr plugin | `mkdir` | 33 | 45 |
| herdr plugin | `mv` | 26 | 46 |
| herdr plugin | `bash` | 18 | 27 |
| herdr plugin | `rm` | 18 | 26 |
| herdr plugin | `dirname` | 17 | 25 |
| herdr plugin | `date` | 20 | 17 |
| herdr plugin | `cat` | 14 | 22 |
| herdr plugin | `basename` | 6 | 26 |
| herdr plugin | `ps` | 5 | 12 |
| herdr plugin | `tr` | 5 | 12 |
| herdr plugin | `herdr` | 4 | 4 |
| herdr plugin | `git` | 6 | 1 |
| herdr plugin | `cp` | 3 | 2 |
| herdr plugin | `sed` | 2 | 2 |
| herdr plugin | `touch` | 2 | 2 |
| herdr plugin | `awk` | 1 | 1 |
| herdr plugin | `ln` | 1 | 1 |
| herdr plugin | `mkfifo` | 1 | 1 |
| herdr plugin | `sluice` | 1 | 1 |
| sluice plugin | `bash` | 62 | 68 |
| sluice plugin | `jq` | 62 | 2 |
| sluice plugin | `env` | 31 | 31 |
| sluice plugin | `sh` | 31 | 31 |
| sluice plugin | `cat` | 31 | 0 |
| sluice plugin | `grep` | 31 | 0 |
| sluice plugin | `sed` | 14 | 0 |
| sluice plugin | `git` | 6 | 6 |
| sluice plugin | `sluice` | 1 | 6 |
| sluice plugin | `awk` | 6 | 0 |
| sluice plugin | `dirname` | 6 | 0 |
| sluice plugin | `sort` | 6 | 0 |
| sluice plugin | `head` | 1 | 0 |
| sluice plugin | `paste` | 1 | 0 |
| board | `sluice` | 3 | 3 |
| board | `bash` | 0 | 3 |
| board | `git` | 0 | 3 |
| git hook | `bash` | 64 | 64 |
| git hook | `sh` | 64 | 64 |
| git hook | `sluice` | 64 | 6 |
| git hook | `cat` | 64 | 0 |
| git hook | `dirname` | 64 | 0 |
| script | `git` | 51 | 51 |
| script | `zsh` | 30 | 30 |
| script | `bash` | 5 | 5 |
| script | `eza` | 4 | 4 |
| script | `date` | 3 | 3 |
| script | `head` | 2 | 2 |
| script | `uname` | 1 | 1 |
| script | `wc` | 1 | 1 |
| script | `whoami` | 1 | 1 |
| Claude Code | `git` | 47 | 45 |
| Claude Code | `bash` | 14 | 14 |
| Claude Code | `.gh-wrapped` | 13 | 13 |
| Claude Code | `.claude-wrapped` | 3 | 3 |
| Claude Code | `ps` | 3 | 3 |
| Claude Code | `security` | 3 | 3 |
| Claude Code | `uname` | 3 | 3 |
| Claude Code | `sops` | 2 | 2 |
| Claude Code | `starship` | 2 | 2 |
| Claude Code | `wt` | 2 | 2 |
| Claude Code | `zsh` | 2 | 2 |
| Claude Code | `awk` | 1 | 1 |
| Claude Code | `cat` | 1 | 1 |
| Claude Code | `dirname` | 1 | 1 |
| Claude Code | `env` | 1 | 1 |
| Claude Code | `grep` | 1 | 1 |
| Claude Code | `head` | 1 | 1 |
| Claude Code | `mkdir` | 1 | 1 |
| Claude Code | `sed` | 1 | 1 |

## Before: processes each minute, by program

Minute 0 starts at the run's start, 18:39:33Z.

| Program | 0 | 1 | 2 | 3 | 4 | 5 | 6 | 7 | 8 | 9 | 10 | 11 | 12 | 13 | 14 | All |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| `bash` | 256 | 32 | 32 | 32 | 32 | 32 | 32 | 32 | 32 | 32 | 32 | 32 | 32 | 32 | 32 | 704 |
| `dirname` | 161 | 30 | 30 | 30 | 30 | 30 | 30 | 30 | 30 | 30 | 30 | 30 | 30 | 30 | 30 | 581 |
| `git` | 196 | 20 | 20 | 20 | 20 | 20 | 20 | 20 | 20 | 20 | 20 | 20 | 20 | 20 | 20 | 476 |
| `sh` | 158 | 18 | 18 | 18 | 18 | 18 | 18 | 18 | 18 | 18 | 18 | 18 | 18 | 18 | 18 | 410 |
| `cat` | 161 | 6 | 6 | 6 | 6 | 6 | 6 | 6 | 6 | 6 | 6 | 6 | 6 | 6 | 6 | 245 |
| `cksum` | 50 | 12 | 12 | 12 | 12 | 12 | 12 | 12 | 12 | 12 | 12 | 12 | 12 | 12 | 12 | 218 |
| `cut` | 50 | 12 | 12 | 12 | 12 | 12 | 12 | 12 | 12 | 12 | 12 | 12 | 12 | 12 | 12 | 218 |
| `mkdir` | 45 | 12 | 12 | 12 | 12 | 12 | 12 | 12 | 12 | 12 | 12 | 12 | 12 | 12 | 12 | 213 |
| `sluice` | 120 | 6 | 6 | 6 | 6 | 6 | 6 | 6 | 6 | 6 | 6 | 6 | 6 | 6 | 6 | 204 |
| `jq` | 198 | 0 | 0 | 0 | 0 | 0 | 0 | 0 | 0 | 0 | 0 | 0 | 0 | 0 | 0 | 198 |
| `path_helper` | 12 | 12 | 12 | 12 | 12 | 12 | 12 | 12 | 12 | 12 | 12 | 12 | 12 | 12 | 12 | 180 |
| `sleep` | 4 | 4 | 4 | 4 | 4 | 4 | 4 | 4 | 4 | 4 | 4 | 4 | 4 | 4 | 4 | 60 |
| `env` | 32 | 0 | 0 | 0 | 0 | 0 | 0 | 0 | 0 | 0 | 0 | 0 | 0 | 0 | 0 | 32 |
| `grep` | 32 | 0 | 0 | 0 | 0 | 0 | 0 | 0 | 0 | 0 | 0 | 0 | 0 | 0 | 0 | 32 |
| `zsh` | 32 | 0 | 0 | 0 | 0 | 0 | 0 | 0 | 0 | 0 | 0 | 0 | 0 | 0 | 0 | 32 |
| `date` | 31 | 0 | 0 | 0 | 0 | 0 | 0 | 0 | 0 | 0 | 0 | 0 | 0 | 0 | 0 | 31 |
| `mv` | 26 | 0 | 0 | 0 | 0 | 0 | 0 | 0 | 0 | 0 | 0 | 0 | 0 | 0 | 0 | 26 |
| `rm` | 18 | 0 | 0 | 0 | 0 | 0 | 0 | 0 | 0 | 0 | 0 | 0 | 0 | 0 | 0 | 18 |
| `sed` | 17 | 0 | 0 | 0 | 0 | 0 | 0 | 0 | 0 | 0 | 0 | 0 | 0 | 0 | 0 | 17 |
| `basename` | 14 | 0 | 0 | 0 | 0 | 0 | 0 | 0 | 0 | 0 | 0 | 0 | 0 | 0 | 0 | 14 |
| `.gh-wrapped` | 13 | 0 | 0 | 0 | 0 | 0 | 0 | 0 | 0 | 0 | 0 | 0 | 0 | 0 | 0 | 13 |
| `awk` | 8 | 0 | 0 | 0 | 0 | 0 | 0 | 0 | 0 | 0 | 0 | 0 | 0 | 0 | 0 | 8 |
| `ps` | 8 | 0 | 0 | 0 | 0 | 0 | 0 | 0 | 0 | 0 | 0 | 0 | 0 | 0 | 0 | 8 |
| `sort` | 6 | 0 | 0 | 0 | 0 | 0 | 0 | 0 | 0 | 0 | 0 | 0 | 0 | 0 | 0 | 6 |
| `tr` | 5 | 0 | 0 | 0 | 0 | 0 | 0 | 0 | 0 | 0 | 0 | 0 | 0 | 0 | 0 | 5 |
| `eza` | 4 | 0 | 0 | 0 | 0 | 0 | 0 | 0 | 0 | 0 | 0 | 0 | 0 | 0 | 0 | 4 |
| `head` | 4 | 0 | 0 | 0 | 0 | 0 | 0 | 0 | 0 | 0 | 0 | 0 | 0 | 0 | 0 | 4 |
| `herdr` | 4 | 0 | 0 | 0 | 0 | 0 | 0 | 0 | 0 | 0 | 0 | 0 | 0 | 0 | 0 | 4 |
| `uname` | 4 | 0 | 0 | 0 | 0 | 0 | 0 | 0 | 0 | 0 | 0 | 0 | 0 | 0 | 0 | 4 |
| `.claude-wrapped` | 3 | 0 | 0 | 0 | 0 | 0 | 0 | 0 | 0 | 0 | 0 | 0 | 0 | 0 | 0 | 3 |
| `cp` | 3 | 0 | 0 | 0 | 0 | 0 | 0 | 0 | 0 | 0 | 0 | 0 | 0 | 0 | 0 | 3 |
| `security` | 3 | 0 | 0 | 0 | 0 | 0 | 0 | 0 | 0 | 0 | 0 | 0 | 0 | 0 | 0 | 3 |
| `sops` | 2 | 0 | 0 | 0 | 0 | 0 | 0 | 0 | 0 | 0 | 0 | 0 | 0 | 0 | 0 | 2 |
| `starship` | 2 | 0 | 0 | 0 | 0 | 0 | 0 | 0 | 0 | 0 | 0 | 0 | 0 | 0 | 0 | 2 |
| `touch` | 2 | 0 | 0 | 0 | 0 | 0 | 0 | 0 | 0 | 0 | 0 | 0 | 0 | 0 | 0 | 2 |
| `wt` | 2 | 0 | 0 | 0 | 0 | 0 | 0 | 0 | 0 | 0 | 0 | 0 | 0 | 0 | 0 | 2 |
| `ln` | 1 | 0 | 0 | 0 | 0 | 0 | 0 | 0 | 0 | 0 | 0 | 0 | 0 | 0 | 0 | 1 |
| `mkfifo` | 1 | 0 | 0 | 0 | 0 | 0 | 0 | 0 | 0 | 0 | 0 | 0 | 0 | 0 | 0 | 1 |
| `paste` | 1 | 0 | 0 | 0 | 0 | 0 | 0 | 0 | 0 | 0 | 0 | 0 | 0 | 0 | 0 | 1 |
| `wc` | 1 | 0 | 0 | 0 | 0 | 0 | 0 | 0 | 0 | 0 | 0 | 0 | 0 | 0 | 0 | 1 |
| `whoami` | 1 | 0 | 0 | 0 | 0 | 0 | 0 | 0 | 0 | 0 | 0 | 0 | 0 | 0 | 0 | 1 |
| **all** | **1691** | **164** | **164** | **164** | **164** | **164** | **164** | **164** | **164** | **164** | **164** | **164** | **164** | **164** | **164** | **3987** |

## After: processes each minute, by program

Minute 0 starts at the run's start, 18:54:49Z.

| Program | 0 | 1 | 2 | 3 | 4 | 5 | 6 | 7 | 8 | 9 | 10 | 11 | 12 | 13 | 14 | All |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| `bash` | 274 | 32 | 32 | 32 | 32 | 32 | 32 | 32 | 32 | 32 | 32 | 32 | 32 | 32 | 32 | 722 |
| `sh` | 158 | 18 | 18 | 18 | 18 | 18 | 18 | 18 | 18 | 18 | 18 | 18 | 18 | 18 | 18 | 410 |
| `git` | 177 | 8 | 8 | 8 | 8 | 8 | 8 | 8 | 8 | 8 | 8 | 8 | 8 | 8 | 8 | 289 |
| `path_helper` | 12 | 12 | 12 | 12 | 12 | 12 | 12 | 12 | 12 | 12 | 12 | 12 | 12 | 12 | 12 | 180 |
| `jq` | 175 | 0 | 0 | 0 | 0 | 0 | 0 | 0 | 0 | 0 | 0 | 0 | 0 | 0 | 0 | 175 |
| `cksum` | 68 | 0 | 0 | 0 | 0 | 0 | 0 | 0 | 0 | 0 | 0 | 0 | 0 | 0 | 0 | 68 |
| `cut` | 68 | 0 | 0 | 0 | 0 | 0 | 0 | 0 | 0 | 0 | 0 | 0 | 0 | 0 | 0 | 68 |
| `sleep` | 4 | 4 | 4 | 4 | 4 | 4 | 4 | 4 | 4 | 4 | 4 | 4 | 4 | 4 | 4 | 60 |
| `mkdir` | 46 | 0 | 0 | 0 | 0 | 0 | 0 | 0 | 0 | 0 | 0 | 0 | 0 | 0 | 0 | 46 |
| `mv` | 46 | 0 | 0 | 0 | 0 | 0 | 0 | 0 | 0 | 0 | 0 | 0 | 0 | 0 | 0 | 46 |
| `env` | 32 | 0 | 0 | 0 | 0 | 0 | 0 | 0 | 0 | 0 | 0 | 0 | 0 | 0 | 0 | 32 |
| `zsh` | 32 | 0 | 0 | 0 | 0 | 0 | 0 | 0 | 0 | 0 | 0 | 0 | 0 | 0 | 0 | 32 |
| `basename` | 26 | 0 | 0 | 0 | 0 | 0 | 0 | 0 | 0 | 0 | 0 | 0 | 0 | 0 | 0 | 26 |
| `dirname` | 26 | 0 | 0 | 0 | 0 | 0 | 0 | 0 | 0 | 0 | 0 | 0 | 0 | 0 | 0 | 26 |
| `rm` | 26 | 0 | 0 | 0 | 0 | 0 | 0 | 0 | 0 | 0 | 0 | 0 | 0 | 0 | 0 | 26 |
| `cat` | 23 | 0 | 0 | 0 | 0 | 0 | 0 | 0 | 0 | 0 | 0 | 0 | 0 | 0 | 0 | 23 |
| `date` | 20 | 0 | 0 | 0 | 0 | 0 | 0 | 0 | 0 | 0 | 0 | 0 | 0 | 0 | 0 | 20 |
| `sluice` | 16 | 0 | 0 | 0 | 0 | 0 | 0 | 0 | 0 | 0 | 0 | 0 | 0 | 0 | 0 | 16 |
| `ps` | 15 | 0 | 0 | 0 | 0 | 0 | 0 | 0 | 0 | 0 | 0 | 0 | 0 | 0 | 0 | 15 |
| `.gh-wrapped` | 13 | 0 | 0 | 0 | 0 | 0 | 0 | 0 | 0 | 0 | 0 | 0 | 0 | 0 | 0 | 13 |
| `tr` | 12 | 0 | 0 | 0 | 0 | 0 | 0 | 0 | 0 | 0 | 0 | 0 | 0 | 0 | 0 | 12 |
| `eza` | 4 | 0 | 0 | 0 | 0 | 0 | 0 | 0 | 0 | 0 | 0 | 0 | 0 | 0 | 0 | 4 |
| `herdr` | 4 | 0 | 0 | 0 | 0 | 0 | 0 | 0 | 0 | 0 | 0 | 0 | 0 | 0 | 0 | 4 |
| `uname` | 4 | 0 | 0 | 0 | 0 | 0 | 0 | 0 | 0 | 0 | 0 | 0 | 0 | 0 | 0 | 4 |
| `.claude-wrapped` | 3 | 0 | 0 | 0 | 0 | 0 | 0 | 0 | 0 | 0 | 0 | 0 | 0 | 0 | 0 | 3 |
| `head` | 3 | 0 | 0 | 0 | 0 | 0 | 0 | 0 | 0 | 0 | 0 | 0 | 0 | 0 | 0 | 3 |
| `security` | 3 | 0 | 0 | 0 | 0 | 0 | 0 | 0 | 0 | 0 | 0 | 0 | 0 | 0 | 0 | 3 |
| `sed` | 3 | 0 | 0 | 0 | 0 | 0 | 0 | 0 | 0 | 0 | 0 | 0 | 0 | 0 | 0 | 3 |
| `awk` | 2 | 0 | 0 | 0 | 0 | 0 | 0 | 0 | 0 | 0 | 0 | 0 | 0 | 0 | 0 | 2 |
| `cp` | 2 | 0 | 0 | 0 | 0 | 0 | 0 | 0 | 0 | 0 | 0 | 0 | 0 | 0 | 0 | 2 |
| `sops` | 2 | 0 | 0 | 0 | 0 | 0 | 0 | 0 | 0 | 0 | 0 | 0 | 0 | 0 | 0 | 2 |
| `starship` | 2 | 0 | 0 | 0 | 0 | 0 | 0 | 0 | 0 | 0 | 0 | 0 | 0 | 0 | 0 | 2 |
| `touch` | 2 | 0 | 0 | 0 | 0 | 0 | 0 | 0 | 0 | 0 | 0 | 0 | 0 | 0 | 0 | 2 |
| `wt` | 2 | 0 | 0 | 0 | 0 | 0 | 0 | 0 | 0 | 0 | 0 | 0 | 0 | 0 | 0 | 2 |
| `grep` | 1 | 0 | 0 | 0 | 0 | 0 | 0 | 0 | 0 | 0 | 0 | 0 | 0 | 0 | 0 | 1 |
| `ln` | 1 | 0 | 0 | 0 | 0 | 0 | 0 | 0 | 0 | 0 | 0 | 0 | 0 | 0 | 0 | 1 |
| `mkfifo` | 1 | 0 | 0 | 0 | 0 | 0 | 0 | 0 | 0 | 0 | 0 | 0 | 0 | 0 | 0 | 1 |
| `wc` | 1 | 0 | 0 | 0 | 0 | 0 | 0 | 0 | 0 | 0 | 0 | 0 | 0 | 0 | 0 | 1 |
| `whoami` | 1 | 0 | 0 | 0 | 0 | 0 | 0 | 0 | 0 | 0 | 0 | 0 | 0 | 0 | 0 | 1 |
| **all** | **1310** | **74** | **74** | **74** | **74** | **74** | **74** | **74** | **74** | **74** | **74** | **74** | **74** | **74** | **74** | **2346** |

## Before: processes each minute, by source

| Source | 0 | 1 | 2 | 3 | 4 | 5 | 6 | 7 | 8 | 9 | 10 | 11 | 12 | 13 | 14 | All |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| host | 348 | 40 | 40 | 40 | 40 | 40 | 40 | 40 | 40 | 40 | 40 | 40 | 40 | 40 | 40 | 908 |
| herdr segment | 154 | 120 | 120 | 120 | 120 | 120 | 120 | 120 | 120 | 120 | 120 | 120 | 120 | 120 | 120 | 1834 |
| herdr plugin | 377 | 4 | 4 | 4 | 4 | 4 | 4 | 4 | 4 | 4 | 4 | 4 | 4 | 4 | 4 | 433 |
| sluice plugin | 289 | 0 | 0 | 0 | 0 | 0 | 0 | 0 | 0 | 0 | 0 | 0 | 0 | 0 | 0 | 289 |
| board | 3 | 0 | 0 | 0 | 0 | 0 | 0 | 0 | 0 | 0 | 0 | 0 | 0 | 0 | 0 | 3 |
| git hook | 320 | 0 | 0 | 0 | 0 | 0 | 0 | 0 | 0 | 0 | 0 | 0 | 0 | 0 | 0 | 320 |
| script | 98 | 0 | 0 | 0 | 0 | 0 | 0 | 0 | 0 | 0 | 0 | 0 | 0 | 0 | 0 | 98 |
| Claude Code | 102 | 0 | 0 | 0 | 0 | 0 | 0 | 0 | 0 | 0 | 0 | 0 | 0 | 0 | 0 | 102 |

## After: processes each minute, by source

| Source | 0 | 1 | 2 | 3 | 4 | 5 | 6 | 7 | 8 | 9 | 10 | 11 | 12 | 13 | 14 | All |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| host | 191 | 22 | 22 | 22 | 22 | 22 | 22 | 22 | 22 | 22 | 22 | 22 | 22 | 22 | 22 | 499 |
| herdr segment | 48 | 48 | 48 | 48 | 48 | 48 | 48 | 48 | 48 | 48 | 48 | 48 | 48 | 48 | 48 | 720 |
| herdr plugin | 586 | 4 | 4 | 4 | 4 | 4 | 4 | 4 | 4 | 4 | 4 | 4 | 4 | 4 | 4 | 642 |
| sluice plugin | 144 | 0 | 0 | 0 | 0 | 0 | 0 | 0 | 0 | 0 | 0 | 0 | 0 | 0 | 0 | 144 |
| board | 9 | 0 | 0 | 0 | 0 | 0 | 0 | 0 | 0 | 0 | 0 | 0 | 0 | 0 | 0 | 9 |
| git hook | 134 | 0 | 0 | 0 | 0 | 0 | 0 | 0 | 0 | 0 | 0 | 0 | 0 | 0 | 0 | 134 |
| script | 98 | 0 | 0 | 0 | 0 | 0 | 0 | 0 | 0 | 0 | 0 | 0 | 0 | 0 | 0 | 98 |
| Claude Code | 100 | 0 | 0 | 0 | 0 | 0 | 0 | 0 | 0 | 0 | 0 | 0 | 0 | 0 | 0 | 100 |

## Before: clients' starts of git, gh and wt

The command's first three words, and the command that started it.

| Source | Command | Started by | Times |
|---|---|---|---:|
| herdr plugin | `git -C /private/tmp/sm-before/repo` | `sh /private/tmp/sm-before/plugins/herdr/bin/forecast.sh` | 5 |
| herdr plugin | `git -C /private/tmp/sm-before/repo` | `sh bin/watch.sh` | 1 |
| herdr segment | `git -C /private/tmp/sm-before` | `sh /tmp/sm-before/state/herdr/plugins/agentplot.sluice/segment/bin/segment.sh` | 171 |
| herdr segment | `git -C /private/tmp/sm-before/repo` | `sh /tmp/sm-before/state/herdr/plugins/agentplot.sluice/segment/bin/segment.sh` | 8 |
| sluice plugin | `git -C /private/tmp/sm-before/repo` | `bash /tmp/sm-before/plugins/sluice/scripts/guard.sh` | 5 |
| sluice plugin | `git -C /private/tmp/sm-before/repo` | `bash /tmp/sm-before/plugins/sluice/scripts/session-context.sh` | 1 |

## After: clients' starts of git, gh and wt

Each is started by the `sluice` wrapper that deneb installs, before the command it names.

| Source | Command | Started by | Times |
|---|---|---|---:|
| board | `/nix/store/k2gwsgaz167hlzxlwgrd9y8awj1ks2c1-git-2.54.0/bin/git rev-parse --path-format=absolute` | `/tmp/sm-after/bin/sluice --version` | 1 |
| board | `/nix/store/k2gwsgaz167hlzxlwgrd9y8awj1ks2c1-git-2.54.0/bin/git rev-parse --path-format=absolute` | `/tmp/sm-after/bin/sluice inbox` | 1 |
| board | `/nix/store/k2gwsgaz167hlzxlwgrd9y8awj1ks2c1-git-2.54.0/bin/git rev-parse --path-format=absolute` | `/tmp/sm-after/bin/sluice overview` | 1 |
| herdr plugin | `/nix/store/k2gwsgaz167hlzxlwgrd9y8awj1ks2c1-git-2.54.0/bin/git rev-parse --path-format=absolute` | `/tmp/sm-after/bin/sluice overview` | 1 |
| sluice plugin | `/nix/store/k2gwsgaz167hlzxlwgrd9y8awj1ks2c1-git-2.54.0/bin/git rev-parse --path-format=absolute` | `/tmp/sm-after/bin/sluice guard` | 5 |
| sluice plugin | `/nix/store/k2gwsgaz167hlzxlwgrd9y8awj1ks2c1-git-2.54.0/bin/git rev-parse --path-format=absolute` | `/tmp/sm-after/bin/sluice protect` | 1 |

## Not counted

| Where | Program | Before | After |
|---|---|---:|---:|
| herdr's own | `curl` | 24 | 24 |
| pane | `atuin` | 3 | 3 |
| pane | `bash` | 4 | 4 |
| pane | `cat` | 1 | 1 |
| pane | `date` | 2 | 2 |
| pane | `dirname` | 1 | 1 |
| pane | `env` | 2 | 2 |
| pane | `git` | 6 | 6 |
| pane | `mkdir` | 1 | 1 |
| pane | `path_helper` | 1 | 1 |
| pane | `ps` | 1 | 1 |
| pane | `sh` | 1 | 1 |
| pane | `sops` | 2 | 2 |
| pane | `starship` | 4 | 4 |
| pane | `sw_vers` | 1 | 1 |
| pane | `uname` | 1 | 1 |
| pane | `wt` | 2 | 2 |
| pane | `zsh` | 1 | 1 |

## The host's context

ops sampled the whole host every 30 seconds, 30 samples in each run's
span (`~/.local/state/boomdrive-ops/cycles-v0.40.1.jsonl`). Other work
ran on deneb in each span, so these readings are the host's, not the
measure's. The eslogger count above is the measure's result.

| Span | sluice | Load average, mean | Highest | Processes, most | sluice processes, most | git, most |
|---|---|---:|---:|---:|---:|---:|
| 18:39:31Z to 18:54:42Z, the before run | v0.115.3 | 6.5 | 9.9 | 1,535 | 19 | 11 |
| 18:54:48Z to 19:09:59Z, the after run | v0.116.5 | 8.1 | 11.9 | 1,560 | 19 | 11 |
| 18:08:35Z to 18:23:47Z, first pair, before | v0.115.3 | 12.7 | 28.7 | 1,577 | 44 | 15 |
| 18:23:55Z to 18:39:06Z, first pair, after | v0.116.5 | 8.1 | 15.7 | 1,560 | 28 | 15 |

In the first pair's before span, a sluice fix and the runner unit built
on deneb: cargo and rustc ran up to 7 each near 18:17Z. In the second
pair, neither ran in the before run, and in the after run cargo ran up
to 1 and rustc up to 4.

## A first pair, without the git hook

A first pair of runs, at 18:08:37Z and 18:23:56Z, had all the parts
above but the git hook. A new repository has no hook until its first
submission, so neither scratch repository had one. That pair repeats the
result:

| | Before | After |
|---|---:|---:|
| Processes started in 15 minutes | 3003 | 1935 |
| In minute 0 | 1127 | 1067 |
| In each of minutes 1 to 14 | 134 | 62 |
| Clients' starts of git | 191 | 10 |

The 10 starts of git are the wrapper's, for the same `sluice` commands
as in the second pair. Each source other than the host and the git hook
counts within 23 of the second pair's figure.

## A start that was stopped

The first start of the before run, at 18:04:49Z, was stopped after about
70 seconds and is not counted. Its `sluice daemon` started in this
place's folder, a worktree of deneb's sluice repository, with the user's
config. A daemon notes the repository of the folder it starts in (D8 of
`sluice-runs-as-a-daemon`). So the run's host held deneb's sluice
repository as the peer `deneb`, with the forge's credential. It fetched
`https://github.com/boomdrivedev/sluice.git` into that repository 5
times, with a token from `boomdrive forge-token`. For those 70 seconds,
deneb had two GitHub clients (`one-github-client-per-host@786dccccffe1`).
The host pushed nothing to GitHub. Its git commands in that repository
were the 5 fetches, and it did not change the repository's git hook.
ops heard that start's end.

The runs above start each daemon in its run's folder, with a config
that has no forge credential.

## The counting script

`python3 -I count.py <eslogger file> <run folder> > counts.json`. The
tables above come from its output.

```python
#!/usr/bin/env python3
"""Count the processes one run of the measure started, by program and by minute.

Usage: python3 -I count.py <eslogger file> <run folder> > counts.json

The eslogger file holds `eslogger exec fork --format json`, one event a line,
for the whole host. The run folder's `out/` names the run's processes: the
sluice host (`daemon.pid`), the herdr server (`herdr.pid`), the pane the
session runs in (`pane.pid`) and the session's claude process (`claude.pid`),
and the span (`t0`, `t1`, seconds since the epoch).

Each process gets a source from its parent when it is forked. A process whose
parent has no source gets none, so a process ID used again by a process of
another tool loses the source of the run's earlier one. An exec event is
counted where its process has a source that counts and its time is in the
span, in whole minutes from t0. The roots themselves are not counted: the
measure started the host, the herdr server and the claude process.

Sources:
- host: descends from the run's sluice host, or is a `sluice host` or
  `sluice daemon` started anywhere in the run.
- herdr segment: a tab-bar segment run of the herdr server, and its children.
- herdr plugin: a run of the herdr plugin (HERDR_PLUGIN_ID=agentplot.sluice
  in its environment), and its children.
- sluice plugin: a hook of the sluice plugin for Claude Code
  (CLAUDE_PLUGIN_ROOT is the run's plugins/sluice), and its children.
- board: a command the sluice-board mod runs in the claude process: `sluice`,
  `tail`, or the git reads its source names (rev-parse, remote, rev-list),
  and their children.
- git hook: a hook that git runs from .git/hooks for the session's own git
  commands, and its children. A hook that git runs for the host's own git
  commands descends from the host, and counts there.
- script: a command of the fixed script, run by Claude Code's Bash tool, and
  its children other than git hooks.
- Claude Code: what the claude process starts of its own (its git status
  reads, rg, its shell snapshot, gh pr view, the keychain), and its children.

Counted apart and not in the total: herdr's own children that are no segment
and no plugin run (herdr's own), and the pane's shell before it becomes the
session.
"""
import collections
import datetime
import json
import os
import sys

CLIENTS = ("herdr segment", "herdr plugin", "sluice plugin", "board", "git hook")
COUNTED = ("host",) + CLIENTS + ("script", "Claude Code")
BOARD_GIT = ("rev-parse", "remote", "rev-list")


def read(path):
    with open(path) as f:
        return f.read().strip()


def epoch(stamp):
    # "2026-12-04T18:00:35.830396013Z": keep microseconds.
    day, frac = stamp.rstrip("Z").split(".")
    t = datetime.datetime.strptime(day, "%Y-%m-%dT%H:%M:%S").replace(tzinfo=datetime.timezone.utc)
    return t.timestamp() + float("0." + frac)


def command_of(ev):
    """The command as it was invoked: where the exec runs a script, the
    script's path and arguments without the interpreter's line, so that a
    `sluice` that is a shell wrapper is still `sluice`."""
    args = ev.get("args") or []
    script = (ev.get("script") or {}).get("path")
    if script:
        name = os.path.basename(script)
        for i in range(1, len(args)):
            if os.path.basename(args[i]) == name:
                return args[i:]
    return args


def env_of(ev):
    out = {}
    for item in ev.get("env", []):
        k, _, v = item.partition("=")
        out[k] = v
    return out


def main():
    events, root = sys.argv[1], sys.argv[2]
    out = os.path.join(root, "out")
    t0, t1 = float(read(os.path.join(out, "t0"))), float(read(os.path.join(out, "t1")))
    # The span is counted in whole minutes from t0: t1 can fall a second past the last one.
    span_minutes = int((t1 - t0) // 60)
    t1 = t0 + 60 * span_minutes
    daemon = int(read(os.path.join(out, "daemon.pid")))
    herdr = int(read(os.path.join(out, "herdr.pid")))
    pane = int(read(os.path.join(out, "pane.pid")))
    claude = int(read(os.path.join(out, "claude.pid")))
    sluice_plugin = os.path.realpath(os.path.join(root, "plugins", "sluice"))
    board_plugin = os.path.realpath(os.path.join(root, "plugins", "sluice-board"))

    source = {}          # pid -> source, or a mark for a root or a child not yet sorted
    command = {}         # pid -> the command its last exec ran, for naming who starts a client's git
    counts = collections.Counter()          # (source, program) -> exec events
    minutes = collections.Counter()         # (minute, program) -> exec events
    by_source_minute = collections.Counter()  # (minute, source) -> exec events
    apart = collections.Counter()           # (where, program) -> exec events, not counted
    client_programs = collections.Counter()  # (source, argv[:3], its starter) for git, gh and wt from clients
    out_of_order = 0
    last_seq = -1
    lines = 0

    for line in open(events):
        lines += 1
        try:
            e = json.loads(line)
        except ValueError:
            continue
        seq = e.get("global_seq_num", 0)
        if seq < last_seq:
            out_of_order += 1
        last_seq = seq
        ev = e["event"]
        parent = e["process"]["audit_token"]["pid"]

        if "fork" in ev:
            child = ev["fork"]["child"]["audit_token"]["pid"]
            if child == daemon:
                source[child] = "host-root"
            elif child == herdr:
                source[child] = "herdr-root"
            elif child == claude and source.get(parent) == "pane":
                source[child] = "claude-root"
            else:
                command[child] = command.get(parent, [])
                s = source.get(parent)
                if s == "herdr-root":
                    source[child] = "herdr-child"
                elif s == "claude-root":
                    source[child] = "claude-child"
                elif s == "host-root":
                    source[child] = "host"
                elif s is None:
                    source.pop(child, None)
                else:
                    source[child] = s
            continue

        if "exec" not in ev:
            continue
        x = ev["exec"]
        target = x["target"]
        pid = target["audit_token"]["pid"]
        args = command_of(x)
        starter = command.get(pid, [])
        command[pid] = args
        exe = target["executable"]["path"]
        program = os.path.basename(exe)
        s = source.get(pid)
        if s is None:
            continue

        # Sort a direct child of the herdr server or of the claude process at its first exec.
        if s == "herdr-child":
            env = env_of(x)
            if pid == pane:
                s = "pane"
            elif env.get("HERDR_PLUGIN_ID") == "agentplot.sluice":
                s = "herdr plugin"
            elif any("agentplot.sluice/segment/" in a for a in args):
                s = "herdr segment"
            else:
                s = "herdr's own"
            source[pid] = s
        elif s == "claude-child":
            env = env_of(x)
            plugin_root = os.path.realpath(env["CLAUDE_PLUGIN_ROOT"]) if env.get("CLAUDE_PLUGIN_ROOT") else ""
            first = os.path.basename(args[0]) if args else program
            if plugin_root == sluice_plugin:
                s = "sluice plugin"
            elif plugin_root == board_plugin or first in ("sluice", "tail") or (
                first == "git" and len(args) > 1 and args[1] in BOARD_GIT
            ):
                s = "board"
            elif program == "zsh" and len(args) > 2 and args[1] == "-c" and args[2].startswith("source ") and "shell-snapshots" in args[2]:
                s = "script"
            else:
                s = "Claude Code"
            source[pid] = s

        # A hook git runs, and a sluice host started from anywhere in the run.
        # git runs a worktree's hook by the path `.git/hooks/<name>`, relative to the worktree.
        if s in ("script", "Claude Code") and any(".git/hooks/" in a for a in [exe] + args[:1]):
            s = source[pid] = "git hook"
        if args and os.path.basename(args[0]) == "sluice" and len(args) > 1 and args[1] in ("host", "daemon") and s not in ("host-root",):
            s = source[pid] = "host"

        t = epoch(e["time"])
        if not (t0 <= t < t1):
            continue
        if s in ("host-root", "herdr-root", "claude-root"):
            continue
        if s in ("pane", "herdr's own"):
            apart[(s, program)] += 1
            continue
        if s not in COUNTED:
            continue
        minute = int((t - t0) // 60)
        counts[(s, program)] += 1
        minutes[(minute, program)] += 1
        by_source_minute[(minute, s)] += 1
        if s in CLIENTS and program in ("git", "gh", "wt"):
            client_programs[(s, " ".join(args[:3]), " ".join(starter[:2]))] += 1

    result = {
        "span": {"t0": t0, "t1": t1, "minutes": span_minutes},
        "events_read": lines,
        "out_of_order": out_of_order,
        "total": sum(counts.values()),
        "by_source": {k: sum(v for (s, _), v in counts.items() if s == k) for k in COUNTED},
        "by_source_and_program": sorted([[s, p, v] for (s, p), v in counts.items()], key=lambda r: (COUNTED.index(r[0]), -r[2])),
        "by_minute_and_program": sorted([[m, p, v] for (m, p), v in minutes.items()]),
        "by_minute_and_source": sorted([[m, s, v] for (m, s), v in by_source_minute.items()]),
        "clients_starting_git_gh_wt": sorted([[s, a, via, v] for (s, a, via), v in client_programs.items()]),
        "not_counted": sorted([[w, p, v] for (w, p), v in apart.items()]),
    }
    json.dump(result, sys.stdout, indent=1)
    print()


if __name__ == "__main__":
    main()
```
