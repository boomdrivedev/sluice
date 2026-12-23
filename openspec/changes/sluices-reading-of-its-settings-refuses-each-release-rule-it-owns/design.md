# Design

## Context

See proposal.md for why. What shapes the approach:

- `settings::read` (`crates/sluice-core/src/settings.rs`) reads a tree's policy and asks the check seam for the workflows. The submit, each combination and the work beside the queue all call it, through `settings_at`. A refusal added there is made in all three places, and blames as any other.
- `readable.rs` in the GitHub profile reads the workflow that each pool names, and `sluice.yml` and `sluice-pr.yml` for a step of the action. It is given a file by its path and can list no folder.
- `workflows::read(had, wants)` already reads a file against what sluice writes, the room's steps and `packages: write` aside. `sluice init actions` and `sluice forge check` use it.
- `init.rs` reads the pool from the policy's text, in `pool_of`, and makes the text of both workflows from it.
- A round gives a run to a pool only where the gate trusts the pool's signer and `[place]` lets each check of the run go there (`step.rs`, the search over `policy.pools`).
- `timber check` holds its half of the same claim on timber's bolt `timber-checks-a-repositorys-policy-before-it-lands`. It knows what publishes or deploys by a list of commands and actions, which it calls a net and no proof.
- Read at their `main`s on 2026-12-23, each repository of the family with a pool holds both workflows as `sluice init actions` writes them, each signed policy meets the two trust rules, and a search of the family's workflows for the commands listed below found none.

## Goals / Non-Goals

**Goals:**

- One reading says what `sluice init actions` writes, for the command, `sluice forge check` and the settings check.
- A repository is told each breach at once, with the command that mends it where there is one.

**Non-Goals:**

- To prove that no workflow runs a check. A step that runs a script of the repository's, a composite action and a workflow of another repository are not looked into.
- To judge whether a pool's signer verifies the pool's own workflow. `sluice forge check` does.

## Decisions

### D1. A refusal carries its rule

`SettingsRefusal` gains `rule: Option<String>`, the name of the claim with no version, since a version changes with no change of the rule. Its `Display` ends with ` (<rule>)`. The three names are constants beside the code that refuses by them. The field is optional in the records, as the others are.

```console
$ sluice submit main
refused: export fails the settings check:
  .github/workflows/ci.yml, jobs.test.steps[2]: it runs moon run, a check by a step of its own; a check runs in the gate, on the hosts or in a pool (a-workflow-runs-the-repositorys-tasks-with-the-tools-the-tree-pins)
  .config/sluice.toml, the gate of bolt/*, trust: it lists no forge, the signer of the pool forge, where [place] sends cli:dist-x86_64-linux (a-run-counts-only-through-a-signer-the-gate-trusts)
```

`settings_mend` in `words.rs` says "adds the task or stops requiring it" for any refusal with an entry. It says so only where every refusal is of a check nothing gives, names `sluice init actions --force` where every refusal is of the two workflows' form, and else says "mends the settings".

### D2. The check seam is given the tree, not one function

`Tests::workflows` takes one struct in place of its two arguments:

```rust
pub struct WorkflowsOf<'a> {
    pub pools: &'a [PoolRead],          // gains `runners`
    pub tests: &'a Settings,            // the policy's [tests]
    pub tree: &'a dyn Tree,
}
pub trait Tree {
    fn file(&self, path: &str) -> Result<Option<Vec<u8>>>;
    /// The names of the files directly in `dir`, none where it is not there.
    fn names(&self, dir: &str) -> Result<Vec<String>>;
}
```

`settings::read` takes the same `Tree`. The branch seam gains `names_in(rev, dir)`, with no default, so that no wrapper can forget it: `LocalRefs` answers from git's tree at the revision, and `PushedRefs`, `Branches`, `FetchedOnce`, the fake and the tests' own implementation forward or answer it. It lists files alone, sorted.

Alternative: ask for a fixed set of names. A workflow may have any name.

### D3. The two workflows are read against what the command writes

One pure function gives the two files from a policy's text. `sluice init actions` writes from it and `readable.rs` reads against it:

- the pool is the first on GitHub, as `pool_of` finds it, with its runners and its `action`;
- with no such pool, the runners are those that `sluice init actions` would name in the pool it appends;
- where the command itself would refuse the policy, a file held to the form is refused with the command's words.

It moves from `init.rs` to the GitHub profile, beside the templates, since the profile must not call the command. `workflows::read` gives `AsWritten`, `Differs` with a line, what it holds and what sluice writes, or `Leaves` with the line. The refusal carries the line, and ends by naming `sluice init actions --force`, or, for `Leaves`, by saying to move the line between the `# sluice:` lines, as the command says.

Both files are held where a GitHub pool names `sluice.yml`: the command writes both, and `sluice.yml` runs on the end of `sluice-pr`. Else each is held only where it names the action, as now.

What a round needs of a pool's workflow is still read, for each pool, since a pool may name a file of another name. A `sluice.yml` that lacks an input is told both ways: by what the round misses, and by the line that differs.

The comparison is of sluice's text, not of its meaning alone. timber compares `timber.yml` by its meaning, since those files carry comments by hand. sluice's reading makes both comparisons already, the command reports by it, and each family file passes it. A second, looser reading would pass a file that `sluice init actions` then calls different.

### D4. What runs a check is the runner's commands and a list

A new file `steps.rs` in the GitHub profile reads each `run` and `uses` of each step of each job. A refused step is named `jobs.<job>.steps[<n>]`.

| Kind | What it names |
|---|---|
| The policy's runner | For moon, `moon run`, `check`, `ci` and `exec`, and each short name moon gives them. For the command runner, its `command` |
| sluice | `sluice exec`, `sluice job run` |
| Commands of two words or more | `cargo test`, `nextest`, `clippy`, `fmt`, `check` and `deny`; `npm`, `pnpm`, `yarn` and `bun`, each with `test`, and with `run` and `test`, `lint`, `check`, `typecheck` or `format`; `go test` and `go vet`; `playwright test`; `pre-commit run`; `openspec validate`; `nix flake check`; `convco check` |
| Commands of one word | `vitest`, `jest`, `pytest`, `tox`, `eslint`, `prettier`, `biome`, `ruff`, `mypy`, `golangci-lint`, `shellcheck`, `actionlint`, `treefmt`, `commitlint` |
| Actions | `pre-commit/action`, `golangci/golangci-lint-action`, `wagoid/commitlint-github-action`, `EmbarkStudios/cargo-deny-action`, `super-linter/super-linter` |

- The runner's words come from the runner's own profile, which gives them from `[tests]`, so the GitHub profile names no runner.
- A script is read line by line: a line that ends in `\` is joined to the next, a comment dropped, the line split at `;`, `&&`, `||`, `|` and `(` outside quotes, and each part split into words by `shlex`, or at spaces where a quote does not close.
- A command matches only where a command starts: at the first word after assignments and the shell's own words such as `if` and `!`; after `--`; after `npx`, `bunx`, `pnpm exec`, `sudo`, `time`, `env` and `exec`; and in the text that `sh -c` or `bash -c` is given. Options between a command's words are passed over. So `echo "moon run"` and `npm install eslint` match nothing.
- An action matches by its name before `@`, whatever its case.
- The list is a net and no proof, and the pools guide prints it and says so.
- `nix build` is not in it: a job may build Nix packages, checks of a flake among them.

`moon run` counts whatever task it names. The settings reading has no list of tasks, and a job that runs any task by its own step breaks the same rule. `timber.yml` is read as each other workflow is, by its place in the folder: the code names no tool that wrote it. timber's policy, `.config/timber.toml`, is not opened.

Alternative: compare each step with the commands of the tree's own tasks. That needs the runner's list, which is read in the run's checkout, after a pool's job may have started. Alternative: refuse every `run` step. It would refuse what is `timber check`'s to refuse, and each step that runs neither a check nor a publish.

### D5. A workflow that cannot be read fails the tree

A file that is no YAML may run a check as far as sluice can tell, and a check never counts what it did not see as passing (Boom `a-gate-check-fails-what-it-cannot-read@8591711fbf84`). So each `.yml` and `.yaml` of the folder must parse. One that parses and has no `jobs` holds no step, and passes.

### D6. A gate's trust is read in the core

`settings.rs` reads each table of `[branches]` whose records are on its remote (`Rules::signed`), and for each check of `require`:

1. **The pools it is sent to.** Each pool that `places_of(check)` names must have its signer in `trust`. A check with no `[place]` entry is sent to no pool by name. A round starts no run of a branch in a pool whose signer it does not trust, so such a pool runs none of its checks.
2. **Someone who can give it.** For each system of `systems_of(check)`, or for no system where it names none, one signer must have `trusts_signed(signer, true, system)` and stand where the check may run: the signer of a pool that `may_run_in_pool` admits and that has a runner for the system; or a signer that is no pool's, where `may_run_on_hosts` admits the check. The refusal names the signers that would do but for `trust`, or says that the policy names none.

A refusal has the gate, the entry `trust` and no line. Checks refused for the same pool, or for the same system, share one refusal that lists them. A tag is read by its own name, as a round reads it for a run that holds it.

`main` has a kind of pool that this branch lacks, a pool of hosts, whose machines claim runs and which names no runner. Whoever takes `main` in reads such a pool in rule 2 by the systems its signer may claim, through `Rules::admits`, and keeps rule 1 as it is.

Alternative: ask each gate to trust every pool of the policy. A repository may keep a pool for `main` alone, and the claim speaks of the pools that run the gate's checks.

### D7. This repository's own files

`sluice.yml` and `sluice-pr.yml` become `main`'s, byte for byte, and `[pools.forge] action` names the commit they name, 75d2ebbfb17e05ddce3367d74c13dc93c9114bbe. The hand-written run job stood until deneb ran a sluice whose leading host records a run, and `main` has dropped it. A pool runs `main`'s workflow, so nothing runs otherwise for this. `check-release.sh` reads the pool's job by its name, `run` here and `checks` on `main`, so it and its cases take `main`'s lines for that job.

They land no later than the refusal that reads them, so that no commit of the change refuses itself. When the bolt takes `main` in, `main`'s `.config/sluice.toml` wins whole.

## Risks / Trade-offs

- [A repository outside the family runs its tests in a workflow too, and lands nothing once its hosts run this sluice] → The rule binds the whole system, and no setting turns the check off. Two repositories outside the family, on the same hosts, run `moon run` in workflows today. Whoever moves the hosts to this version clears those workflows first (Migration Plan). If the rule is meant for the family alone, its claim needs a new version before then.
- [A new version of sluice changes what it writes, and each tree is refused until its workflows are written again] → The refusal names `sluice init actions --force`, which keeps the repository's own steps, and is given at the submit. One submission mends a branch.
- [Two hosts of one branch run sluices that write the workflows differently, so one refuses what the other passes] → Move the hosts of a branch together. Only hosts make this reading: a pool's job reads the list of tasks alone.
- [A bolt cut before its repository's workflows were mended is refused] → It takes its base in, and that take passes.
- [The list misses a way to run a check, or names a step that runs none] → One table holds it, and a row is one line.
- [`yaml-rust2` refuses a file that GitHub reads] → The refusal names the line. timber reads the same files by the same crate.

## Migration Plan

1. Before a host takes this version, run `sluice init actions` in each repository that it serves and that names a pool, and look in every served repository's workflows for the commands of D4. Mend `main` first, then let each bolt take it in.
2. Hosts take the version up as any other. The new field of the records is optional.
3. Going back is running the older version, which ignores the field.
