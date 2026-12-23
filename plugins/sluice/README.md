# sluice for Claude Code

Teaches Claude Code to install sluice, set a repository up for it, and land
work through the queue instead of merging.

```
/plugin marketplace add boomdrivedev/sluice#v<version>
/plugin install sluice@sluice
```

Add the marketplace at the tag of the sluice you run, or of the newest
version where you run none yet, so the plugin and the binary are of one
tree.

| skill | for |
|---|---|
| `setting-up-sluice` | installing the binary, `.config/sluice.toml`, GitHub, pull requests |
| `using-sluice` | submitting, reading failures and conflicts, `sluice exec`, previews |
| `worktrees` | the bare repository and worktrees layout |

Two hooks: at session start, a note naming the branches sluice protects;
before each shell command, a guard that refuses a push, merge or ref
update onto one, naming `sluice submit` instead (`scripts/`, tested by
`tests/hooks.sh`). Each reaches sluice's host process through `sluice`
alone, and starts no git and no `gh`: the note runs `sluice protect --list
--json` once, and the guard starts no program for a command that names no
push, merge, ref update or `gh pr merge`, and hands any other to the
hidden `sluice guard`, which `sluice host` judges.

Guide: <https://agentplot.github.io/sluice/guides/claude-code/>.

This directory sits outside sluice's core: no crate imports it, so it may
name the tools it sets up (ADR 0023, rule core.1).
