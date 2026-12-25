# Proposal

## Why

The bolt's settings check refuses a tree for a rule of a release whether or not the submission has anything to do with it. A host that takes this sluice would so stop every repository whose `sluice.yml` an older sluice wrote, and every one that runs a check in a workflow of its own. No change breaks a published client (Boom `never-break-an-existing-client@2def4f699c5f`), and a newer sluice on a host refuses no unchanged tree for a rule of a release (Boom `each-family-rule-of-a-release-is-a-refusal-of-the-tool-that-owns-it@9965c8b7fe27`, which amends `@a39698f075c2`).

## What Changes

- sluice reads `sluice.yml`, `sluice-pr.yml` and each workflow that a pool names, and leaves every other workflow of a repository alone. The refusals of a check run by a workflow's own step, and of another workflow that is not YAML, go. The rule on a family repository's workflows (Boom `a-workflow-runs-the-repositorys-tasks-with-the-tools-the-tree-pins@007084705ab0`) is `timber check`'s, where the repository asks for it.
- The settings check compares a tree with what has landed: the branch's current revision, and that of the branch it follows. A submit reads the head alone, so it counts the revision that the head was cut from too: work cut before a landing is refused for nothing that it left alone.
  - `sluice.yml` or `sluice-pr.yml` is refused only where the submission edits it, or the settings it is written from, and it is then not what sluice writes.
  - A check that no trusted signer can give is refused only where the submission brings that gap.
  - A pool's workflow that cannot take a run, and that the branch's own revision holds so, blames no submission that leaves it as it was.
- A `[runs_on]` list may name a pool that only some branches trust. The refusal of a gate for that alone goes, since a gate means what its policy says (Boom `a-branchs-gate-is-its-policys@c9ed6f99ab85`).
- The refusal of a workflow names the version of the sluice that judged it and the command that writes the file again.

A tree that gives no readable gate still fails, two patterns that tie and tasks that cannot be listed among them (Boom `a-candidate-whose-tree-gives-no-readable-gate-fails-the-settings-check@61672927766c`).

So the hosts of a repository take a newer sluice one at a time.

Out of scope:

- `timber check --strict-workflows`, which holds the rules on a repository's other workflows. It is a change of timber's, on or right after its bolt `timber-checks-a-repositorys-policy-before-it-lands`, and takes the list of commands from this repository at `3f182c19f`.
- Any setting of sluice's for these rules. There is none.
- The end of `check-release.sh`, which waits on that change of timber's.

## Capabilities

### New Capabilities

None.

### Modified Capabilities

- `settings-check`: which workflows it reads, what it compares a tree with, and which rules of a release it refuses.

## Impact

- `crates/sluice-seams`: the check seam is given the landed trees beside the tree it reads, and no longer the policy's `[tests]`; the tree and the branch seam list no folder.
- `crates/sluice-core`: `settings.rs`, the reading of a revision's settings and each place that asks for it, the submit's among them, which a pull request's shares.
- `crates/sluice`: the GitHub profile's reading of the workflows, `own_steps.rs`, and the end of `profiles/github/steps.rs`.
- `crates/sluice-fakes` and the tests of the settings check.
- The site's pools, configuration and commands pages, and the plugin's two skills.
- `crates/sluice` depends on `shlex` no more.
- No record, key of the policy or field of `--json` changes.
