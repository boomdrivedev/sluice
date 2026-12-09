# Design

## Context

`flake.nix` builds sluice with `buildRustPackage`. Its git crates, weir's
and LiveStore's, are fixed outputs. nixpkgs' `importCargoLock` fetches
each one by `fetchgit` under the hash `cargoLock.outputHashes` gives it.
A hash that is not its tree's fails only when the package is built. The
gate's `nix:typecheck` evaluates each package's derivation against a
dummy store, offline and read-only. That builds nothing and fetches
nothing, so it passed while the build failed.

Boomdrive and Flume hold each git crate as `{ rev; hash; }` in
`nix/packages/git-crates.nix`. Their test (agentplot/boomdrive's
`nix/tests/git-crates.nix`) fails where a git package of `Cargo.lock`
has no entry, an entry names no git package, or an entry's revision is
not `Cargo.lock`'s.

## Decisions

### 1. One file of git crates, in Boomdrive's form

`nix/git-crates.nix` holds every git package of `Cargo.lock`, by
`<name>-<version>`, as `{ rev; hash; }`. `flake.nix` takes
`outputHashes` from it, as Flume's `nix/packages/flume.nix` does. The
form and the revision test are Boomdrive's, cited and not rewritten.
The file sits under `nix/` beside `inputs.nix`, since sluice's package
is in `flake.nix` and has no `nix/packages/`.

### 2. The gate holds each hash to its tree, not only to its revision

A test of revisions alone passes a hash taken wrongly at the right
revision. It also passes a revision moved by hand without a new hash.
So the case also compares the hash with the tree:

- The devenv shell fetches each git source of `Cargo.lock` at its
  revision. It runs outside the gate's sandbox, and it fetches the
  flake's inputs there too (`nix/inputs.nix`). `nix/git-trees.nix`
  fetches each source with `builtins.fetchGit { url; rev; allRefs =
  true; submodules = true; }`. nixpkgs' `importCargoLock` fetches a git
  package it holds no hash for in the same way. Its tree is the tree
  `fetchgit` fixes. At 47487cc3, the narHash of weir's tree is the hash
  the failed build got. The shell gives the trees' store paths, by
  source, as `SLUICE_GIT_TREES`.
- `nix:typecheck` runs against the dummy store, which gives no
  narHash during evaluation: `fetchTree` of a path is refused there.
  So the case compares store paths. `builtins.path` of the tree gives
  the path that the tree's own content fixes. A fixed output of the
  held hash, recursive sha256 under the same name, gives the path that
  the hash fixes. The two paths are one only where the two hashes are
  one. The dummy store computes both and writes neither.
- A failure names the crate, the hash held and the revision, and it
  says `nix hash path <tree>`, which gives the tree's hash.

Paths not taken:

- `nix hash path` in `nix/check.sh`. It names the hash it got. But it
  puts the case outside the cases that `nix/tests` gives, where the
  cases that prove it cannot call it.
- `cargoLock.allowBuiltinFetchGit` and no hashes. Evaluation then
  fetches each git crate, which `nix:typecheck` cannot do in the gate's
  sandbox, and Boomdrive's and Flume's flakes would differ from
  sluice's.

### 3. The case is in the type check, so the gate runs it

At a landing, only the gate's `#check-static` runs: a landed push
builds nothing in CI, and the fast tier is for agents and people to run
by hand. A case in `nix:test` would not have stopped v0.117.0. The case
builds nothing and runs no test. It hashes two trees already fetched,
in the same evaluation that holds each package to a derivation. So it
keeps the user's ruling of 2026-12-03 that no test and no build runs
in any gate.

### 4. `nix:build` in no tier

The package is built by `nix build --no-link .#default`, a task of the
`nix` project in no tier, as Flume's `nix:build` is. The gate's sandbox
denies the nix daemon and the network, so no tier can hold the task. The
task is not cached, since nix keeps the build: a tree that built before
builds again at once.

## Risks

- **A fetch at each new revision.** The shell fetches weir's
  repository once at each revision `Cargo.lock` names, with all its
  refs, as `importCargoLock` would. Nix's git cache keeps it after
  that.
- **A shell entered before the lock moved.** If `SLUICE_GIT_TREES`
  names no tree for a source, the case fails and says to enter the
  shell again. It does not pass.
