# Tasks

Work in this change's place on its branch, cut from main. Run suites
through sluice (`sluice exec main`); a quick check may run directly.
Commit by pathspec, Conventional Commits, scoped to the part of the
tree.

## 1. The release names the Linux archives alone

- [x] 1.1 In `.config/timber.toml`, drop `sluice-aarch64-darwin.tar.gz` from the component's `outputs` and `projections`, `[build.outputs]`, `[signers.forge]`'s `checks`, `[acceptance]` and the `github` installation's assets; each place's comment says why sluice publishes no macOS archive, quoting the user. Check: timber at timber's main reads the policy (`timber policy --branch <this branch>`).
- [x] 1.2 In `.config/sluice.toml`, drop `cli:dist-aarch64-darwin` from `[branches.main]`'s `required` and `[branches.main.systems_for]`; `[systems]` keeps both macOS names, and the comments say why. Check: `sluice exec main -- cargo test -p sluice-core sluices_own_policy_reads` passes.
- [x] 1.3 In `check-release.sh`, hold the component to the two Linux archives and main's gate to no dist task whose archive the release does not publish; `check-release-cases.sh` plants each. Check: `root:release-cases`' cases of the archives hold, and `root:release` names no archive on the tree as it lands.

## 2. The install pages

- [x] 2.1 The README, the site's home page, roadmap and configuration reference, and the setup skill install the release archive on Linux, and on a Mac by nix or cargo. Check: `sluice exec main` passes, which runs the site's Vale.
- [x] 2.2 Add the requirements to `releases`' and `plugin-setup`'s delta specs. Check: `openspec validate sluice-publishes-its-linux-archives --strict` passes.
