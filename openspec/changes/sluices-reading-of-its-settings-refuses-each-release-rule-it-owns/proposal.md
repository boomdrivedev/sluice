# Proposal

## Why

Five repositories of the family keep a copied script, `check-release.sh`, that asserts the family's rules of a release. The copies differ, and two assert the opposite of an accepted rule. Each rule has one owner (Boom `each-family-rule-of-a-release-is-a-refusal-of-the-tool-that-owns-it@f34029dff84b`, `a-rule-two-tools-apply-has-one-owner@9141538ac2c2`), and three of them are sluice's.

sluice reads its own settings in each tree before the tree lands (Boom `a-candidate-whose-tree-gives-no-readable-gate-fails-the-settings-check@61672927766c`). That reading refuses none of the three today.

## What Changes

- The settings check refuses a tree that breaks a rule of a release that sluice owns:
  - A workflow runs a check by steps of its own, such as `moon run` or `cargo test`.
  - `sluice.yml` or `sluice-pr.yml` is not what `sluice init actions` writes from the tree's own policy. The repository's own steps stay free between the two `# sluice:` lines, as does the `checks` job's `packages: write`.
  - A gate does not trust the signer of a pool that `[place]` sends its checks to, or requires a check that no signer it trusts can give.
- Each such refusal names the file, the entry and the rule, by the name of the rule's claim in Boom. `--json` and the records carry it as `rule`.
- **BREAKING**: the check reads every workflow in `.github/workflows`, and fails a tree where one is not YAML. It read two, and those a pool names, before.
- **BREAKING**: a repository whose workflows run its checks by their own steps lands nothing until those steps go. No setting turns the check off.
- This repository's `sluice.yml`, which this branch still holds written by hand, becomes the one that `sluice init actions` writes, as on `main`.

The check opens no file of timber's policy, and refuses no gate for the layers it requires, since Boom judges those.

Out of scope:

- The end of any `check-release.sh`, sluice's among them. Each goes in a chore of its repository, once `timber check` refuses the rules it owns too.
- A refusal of `packages: write` in the run job, which Boom `a-launched-run-runs-in-one-job-and-is-signed-in-another@021fb0b865e3` asks for. Every pool of the family pushes its cache entries with that permission today. It waits on the bolt `each-run-ends-with-the-push-of-its-cache-entries`, which moves the push to the sign job.
- What a workflow publishes, deploys, builds as a site or installs Nix with. `timber check` owns those rules.

## Capabilities

### New Capabilities

None.

### Modified Capabilities

- `settings-check`: the rules of a release that it refuses, how a refusal names its rule, and which files it reads.

## Impact

- `crates/sluice-seams`: a refusal carries its rule; the branch seam lists a folder at a revision; the check seam's reading of the workflows is given each pool's runners, the policy's `[tests]` and that list.
- `crates/sluice-core`: `settings.rs` reads each gate's trust.
- `crates/sluice`: the GitHub profile's reading of the workflows; `init.rs` gives what it writes to that reading; the profiles that implement the branch seam; the words of a refusal.
- `crates/sluice-fakes`, and the worlds of the tests whose policies name a pool or a signer.
- `.github/workflows/sluice.yml`, `sluice-pr.yml`, `[pools.forge] action`, and `check-release.sh` with its cases.
- The site's configuration, commands, state and pools pages, and the plugin's two skills.
- One dependency of `crates/sluice`, `shlex`, which `Cargo.lock` holds already.
- The records gain one optional field, which an older sluice ignores.
