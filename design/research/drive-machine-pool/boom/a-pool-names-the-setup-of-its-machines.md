## Context and problem statement

sluice equips each checkout by one sequence: the toolchain that `[tests] toolchain` names, then the runner's install of the pinned tools, its version check and its setup (`every-working-copy-is-equipped-by-one-sequence`). The toolchain is a command that prints the shell's variables, such as `devenv print-dev-env`. A host has the toolchain's program. A pool's machine is fresh and has none. The family's toolchain is devenv with proto, and devenv installs only with Nix, which a GitHub-hosted runner gets only from a setup that the policy names (`a-github-hosted-job-gets-nix-only-from-a-setup-its-policy-names`). The pool's run job installed Nix in a step of the workflow.

A CodeBuild fleet's machine runs build after build and keeps its disk. Its build steps installed Nix by Nix's install script and sluice by its version, neither by digest. A team's tools can come from any manager, or from a container image that the team builds.

## Considered options

1. A pool names the setup of its machines by name, and sluice's action installs it.
2. A pool names the setup, and `sluice init actions` writes the setup's own action as a step before sluice's.
3. One toolchain on hosts and pools alike: proto.
4. One toolchain on hosts and pools alike: devenv, with Nix on each pool's machine.
5. Nothing in the policy: the repository writes its own setup step, and sluice takes the job's `PATH`.
6. A machine image of each provider with a supported set of toolchains built in.
7. On every provider, a setup from sluice's list, or the team's own container image, each by its digest.

## Decision outcome

Option 1. The person chose a setup named by the pool on 2026-12-15, and then that each tool's action installs it, for every tool of the family (`a-tool-runs-in-a-workflow-only-as-one-step-of-its-own-action`).

1. `[pools.<name>] setup` names the setup of the pool's machines: one name, or a list of names that chain. sluice installs and enters each in order, and enters a later one inside the environment that the earlier ones made, as two steps of a job would run.
2. sluice knows each setup by name: the release that installs it and the command that enters it. `proto` installs proto's release, and sluice runs nothing to enter it. sluice keeps `PATH` and `PROTO_HOME` for each run, and the moon runner's install puts `.prototools`' pins in place. `nix` installs Nix. `devenv` installs Nix and devenv, and enters by `devenv print-dev-env`. In a chain, a setup that an earlier one already gives is entered, not installed again: in `["devenv", "proto"]`, proto's activation uses the devenv shell's proto, so the pool has one proto, as a host does.
3. sluice's action asks sluice for the pool's setups, with the release and the digests that sluice's setup crate holds for each (point 7). It installs each setup from its own release and checks its digest. It saves no cache that a later run restores.
4. On a pool's machine, the setup takes the place of `[tests] toolchain`. A pool that names no setup takes the job's own environment.
5. A pool names `proto` alone where `.prototools` pins every tool and library that its checks need. It names `nix` or `devenv` only where its checks build Nix packages, or need what `.prototools` cannot pin (`a-github-hosted-job-gets-nix-only-from-a-setup-its-policy-names`).
6. A setup takes no options. Where the toolchain's own file names the manager's version, the action reads it there, such as `proto = "…"` in `.prototools`. It installs that version only where sluice's setup crate holds the version's digest, and otherwise refuses, naming the version. Every other choice lives in the toolchain's own files: its pins, plugins and variables.
7. sluice's setup crate holds each setup that the family knows: its name, its release, the digest of each archive, and the command that enters it. The crate is the one owner of that list (`a-rule-two-tools-apply-has-one-owner`). timber compiles it in at a named revision of sluice, and installs a setup from the same list.

On 2026-12-18 the person chose option 7 for every provider, in place of option 6.

8. Every pool that starts a job for each run names its setup, on GitHub's machines, on CodeBuild's machines that run GitHub's jobs, and on any other runner. On a runner that runs job after job, sluice keeps an installed setup while its digest matches, and installs nothing again. A pool of hosts names no setup: its machines are hosts, and each checkout on them gets the host's one sequence (`every-working-copy-is-equipped-by-one-sequence`).
9. A pool may name the team's own container image, by its digest, in place of a setup. The checks then run inside the image on the pool's machine. The image holds the tools that the team builds into it.
10. sluice's list of setups grows as the build tools do. A manager such as mise, or Bazel's own installer, joins with its release and digests in sluice's setup crate.
11. A provider's machine image, such as the image of a CodeBuild runner's reserved fleet, only makes a start faster. The pool's setup or image still names the team's tools, and sluice checks their digests.

The person, 2026-12-16, on the research of each toolchain's setup action: "I do think we should support chaining the toolchain setup"; and of the versions read from the tree, "I think this sounds fine."

The person, 2026-12-21, on point 5: "My guess is that a lot of times it could be just `proto` and then it would be the exception when we use `devenv`, like if we had more substantial system requirements."

```toml
[tests]
runner = "moon"
toolchain = ["devenv", "print-dev-env"]

[pools.github]
github = { workflow = ".github/workflows/sluice.yml" }
signer = "github"
runners = { linux-x64 = "ubuntu-24.04", linux-arm64 = "ubuntu-24.04-arm" }
setup = "proto"
```

- Not taken: option 2. The workflow holds a step that the policy already says, and an outside setup action restores a cache of an earlier run by default.
- Not taken: option 3. proto gives no linter or C compiler that a host's devenv gives the checks.
- Not taken: option 4. It puts Nix on every pool's machine, also where `.prototools` pins all that the checks need.
- Not taken: option 6. A team whose tools are outside the set, or are in a container image of its own, is shut out, and GitHub's machines take no provider's image.
- Not taken: option 5. sluice clears every variable of a run but `PATH`, the tools' homes and a few more, so a toolchain that sets other variables does not reach the checks.

Before: the pool's run job installed Nix always, and devenv where the toolchain runs devenv, in steps that `sluice init actions` wrote.

Now: the pool names its setup, sluice's action installs it, and the run job holds no setup step.

## Consequences

- Good: a repository with any toolchain uses a pool, and its workflow does not change with the toolchain.
- Good: moon and Rust come from the one `.prototools` on hosts and pools alike.
- Bad: a tool that devenv gives a host and proto does not pin needs a pin of its own for a pool's checks. sluice's and timber's Linux archives take zig from `.prototools` for this (`the-linux-archives-build-with-zig-from-the-trees-pins`).
- Good: the version of each manager lives in the tree, beside the tools it installs, so a pool and a host read one line.
- Bad: a download that needs a secret token, such as a private plugin or a private Nix cache, has no way in. No family repository needs one.
- Good: sluice and timber install a setup from one list, so the two never disagree on a release or a digest.
- Bad: a new setup, or a manager's new version, reaches timber only in a version of timber that takes a newer revision of sluice's crate.
- Good: a team built on containers names its own image, and any tool reaches the checks.
- Bad: a run inside the team's image needs sluice's container executor on the pool's machine.
