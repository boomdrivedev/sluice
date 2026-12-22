A repository of the family runs some of its work in GitHub Actions workflows. That work fits the family's own tools. sluice gates each landing, and runs checks in a pool under the pool's setup (`a-pool-names-the-setup-of-its-machines`). timber's publish takes each output that a passing verdict names from the gate's cache entry. It builds a site's archive under the setup that the site's component names (`a-publish-runs-no-build-tool`, `a-component-that-a-ci-publish-builds-names-its-setup`). timber's apply deploys each version under the installation's setup (`an-installation-applied-in-ci-names-its-setup`). So every job of a family repository's workflow runs family tools' actions alone, or builds Nix packages.

Each tool runs as one step of its own action (`a-tool-runs-in-a-workflow-only-as-one-step-of-its-own-action`). No job builds a site or runs a check by steps of its own. Every merge and each deploy run one workflow of timber's, and no job of another workflow publishes (`every-merge-and-each-deploy-runs-one-timber-workflow`).

- **A site.** timber's publish builds it under its component's setup; timber's apply deploys it (`a-site-is-a-component-that-timber-publishes-and-applies`).
- **A check.** A check runs in the gate, on the hosts or in a pool. A plugin's check runs in a pool with the plugin's version that the repository names and the account trusts, which sluice's action installs (`a-tool-runs-in-a-workflow-only-as-one-step-of-its-own-action`, `a-plugins-checks-are-commands-that-sluice-runs-under-any-runner`). A check that needs a tool which neither the pool's setup nor such a plugin gives runs on the hosts, where the policy's `[runs_on]` keeps it (`a-policy-lists-where-a-check-may-run`).
- **The tree's tools.** Each tool of a check, of a publish's build or of an apply is the version that the tree pins. The named setup installs it, such as proto from `.prototools` (`tools-at-their-pinned-versions`). A plugin's own program is the one that the plugin's version gives, at the version that the repository names.
- **The commit check.** A task tagged `check-static` checks commit messages. It runs the commit hook's checker, with the hook's version, configuration and flags. So a commit that passes the hook passes the gate.
- **Actions by their versions.** A job names a family tool's action by its major version. In a workflow that a stuck version stops, it names the action's commit by its full hash (`a-tools-workflows-run-its-release-or-a-stuck-releases-fix-build`). A job names each action from outside the family by the full hash of a commit, with its version in a comment.
- **Nix.** A job gets Nix only from a setup that its policy names, which the family tool's action installs (`a-github-hosted-job-gets-nix-only-from-a-setup-its-policy-names`).

Breaks it:

- a pages job that builds a site by steps of its own, such as `oven-sh/setup-bun` and `bun run build`
- a job of a workflow other than timber's that publishes or deploys
- a job that runs a tier of checks, or a `--version` or `--help` check, by its own commands
- a setup step in a workflow, or a version of a tool that the tree pins, such as setup-bun's `bun-version`
- a check in a pool that runs a tool outside the tree's pin, such as the runner's Node.js where the hosts run Astro under bun
- a check that needs a tool which neither the pool's setup nor a plugin that the repository names gives, run in that pool
- a job that checks commit messages
- a commit task whose checker, version, configuration or flags differ from the commit hook's
- an action from outside the family named by a tag
- Nix that a job installs by a step of its own, or from a setup that its policy does not name

Does not break it:

- a site's archive that timber's publish builds under its component's setup, and that timber's apply deploys
- each tool of a check, a publish's build or an apply at the tree's pin, which the named setup installs
- a check that the policy's `[runs_on]` keeps on the hosts, because the pool's setup lacks its tool
- a plugin's check in a pool, with the plugin's own program, which sluice's action installs with the plugin
- the push of a run's cache entries as the run's last command, which sluice's action runs in its one step, and sluice's sign job (`a-run-ends-with-the-push-of-its-cache-entries`)
- a family tool's action named by its major version, or by the full hash of a commit that names a stuck version's fix build
- a job that builds a flake's packages, with each action from outside the family named by its full commit hash

Source: the person, 2026-12-16: "It should fit into our standard sluice timber. If we have timber doing publish and then timber doing apply, that's my point." The mistakes it prevents: nine pages workflows each built a site by a recipe of its own. Five named a bun version that no check held to the tree's. Two ran Astro under the runner's Node.js, where the shell runs it under bun. headwater's commit job ran convco 0.7.2 while its hook ran 0.6.3. flume's fast job ran tasks that need the devenv shell on a runner that had none.
