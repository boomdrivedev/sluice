# Tasks

Work in the place on `fix/main--its-flake-builds-its-package-again`,
cut from `main`, the base every `sluice exec` below names. No claim is
cited: Boom has no store on this host (proposal, Claims).

## 1. The git crates' hashes beside their revisions

- [x] 1.1 `nix/git-crates.nix` holds each git package of `Cargo.lock` as `{ rev; hash; }`, each hash from a fetch at its revision, and `flake.nix` takes `outputHashes` from it (design Decision 1). True when `moon run nix:build` builds the package, run by hand since it needs the nix daemon and the network the gate's sandbox denies.

## 2. The gate holds each hash to its tree

- [x] 2.1 `nix/git-trees.nix` fetches each git source of `Cargo.lock` at its revision, and `devenv.nix` gives the trees as `SLUICE_GIT_TREES`, which `nix/check.sh` requires and `nix/tests/lib.nix` gives the cases (design Decision 2). True when `sluice exec main -- moon run nix:typecheck` passes.
- [x] 2.2 `nix/tests/git-crates.nix` and `nix:typecheck`'s case "Each git crate's hash is its tree's" (design Decisions 2 and 3). True when `sluice exec main -- moon run nix:typecheck` passes.
- [x] 2.3 `nix/tests/package.nix` holds the spec's "weir moved without its hash", "A hash that is not its tree's" and "A tree the shell did not fetch", and cases for a git crate with no entry and an entry for no git crate. True when `sluice exec main -- moon run nix:test` passes.

## 3. The package's build is a task

- [x] 3.1 `nix:build`, in no tier, builds the host's system's package (design Decision 4). True when `moon run nix:build` passes, run by hand for task 1.1's reason.

## 4. The spec

- [ ] 4.1 The specs of this change check as they would archive. True when `moon run root:changes` passes.
