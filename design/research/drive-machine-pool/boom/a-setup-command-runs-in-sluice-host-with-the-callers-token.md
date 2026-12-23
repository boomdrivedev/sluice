## Context

`sluice forge check`, `sluice init actions` and `sluice pool check` read the repository, run the credential command, and call the forge. Each ran in the command's own process, as a second GitHub client on the host. `sluice forge check` started `gh auth token` for the operator's token.

## Options

1. Each setup command is an ask of `sluice host`. The command sends its folder, its arguments, and the caller's `GH_TOKEN` or `GITHUB_TOKEN` where it is set.
2. Each setup command stays in the client, and reads the repository with gix.

## Outcome

Option 1. `sluice host` runs each setup command on its blocking pool, and sends its output and exit. It reads the repository with gix, runs the credential command and calls the forge.

`sluice forge check` takes the operator's token from the request's `GH_TOKEN` or `GITHUB_TOKEN` alone, and starts no `gh`. A check that needs the operator's token and has none says to set `GH_TOKEN`.

Option 2 still starts a credential command, calls the forge as a second client on the host, and reads the repository outside `sluice host`.

## Consequences

- A command opens a repository in its own process only for a pool's job, `sluice job`, whose machine runs no `sluice host`.
- No setup command calls AWS: a CodeBuild machine runs GitHub's jobs, set up once for the account outside sluice (`codebuild-runs-the-github-pools-jobs`).
