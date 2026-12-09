# Proposal

## Why

sluice's own flake has not built its package since v0.117.0.
`flake.nix` kept one hash for weir's git crates,
`sha256-MCJ9GAFa06Jo2Luc+FNW/phIWYIWv6MN+gq9IS4IKSY=`, the hash of
weir's tree at fb6e9003, which v0.116.8 built with. `Cargo.toml` moved
every weir crate to 184d9747 at v0.117.0 and to 47487cc3 since. On main
at f4d79a9d, `nix build .#packages.aarch64-darwin.default` fails:

```
error: hash mismatch in fixed-output derivation '/nix/store/7kj7fas3ygwfvwkdcm1nm9r2bdfz7mmr-weir-47487cc.drv':
         specified: sha256-MCJ9GAFa06Jo2Luc+FNW/phIWYIWv6MN+gq9IS4IKSY=
            got:    sha256-3yBI24XXq6xeTnCORX6UFgNt1cxSPnKoofLUB73irDw=
```

The Boomdrive fix `the-set-takes-flume-v0-49-0` found it when it could
not take sluice v0.119.1. Nothing in sluice caught it. `nix:typecheck`,
the gate's only check of the flake, evaluates each package's derivation.
It fetches nothing and builds nothing, so a hash that no longer matches
its tree passes. CI builds the flake only on a push to main that no
landing made, and every change lands through sluice.

Boomdrive and Flume already hold each git crate's hash beside the
revision it was taken at, in `nix/packages/git-crates.nix`. Their test
fails where an entry's revision is not `Cargo.lock`'s
(agentplot/boomdrive's `nix/tests/git-crates.nix`). sluice's flake took
none of it.

## What Changes

- **sluice's git crates are held as Boomdrive's and Flume's are.**
  `nix/git-crates.nix` holds each git package of `Cargo.lock`, by
  `<name>-<version>`, to the revision its hash was taken at and the
  hash. `flake.nix` fetches the git crates by those hashes. Each hash
  comes from a real fetch at the revision `Cargo.lock` names: weir's at
  47487cc3 is `sha256-3yBI24XXq6xeTnCORX6UFgNt1cxSPnKoofLUB73irDw=`,
  and LiveStore's at fc59ceea stays
  `sha256-xty8D/x79vKqFaaip14B9lIQFM25SILwKBTH+XaM90k=`.
- **The gate holds each hash to its tree.** The devenv shell fetches
  each git source of `Cargo.lock` at its revision, outside the gate's
  sandbox, in the way it fetches the flake's inputs. It gives their trees'
  store paths as `SLUICE_GIT_TREES`. `nix:typecheck`'s new case, "Each
  git crate's hash is its tree's", fails where a git package has no
  entry, an entry names no git package, an entry's revision is not
  `Cargo.lock`'s, or an entry's hash is not its tree's. It runs offline
  against the dummy store, and it builds nothing.
- **`nix:test` proves the case.** It fails where weir moved without its
  hash, where a hash is not its tree's (fb6e9003's hash, which v0.117.0
  kept, held for 47487cc3), where
  a git crate has no entry, where an entry names no git crate, and where
  the shell fetched no tree.
- **`nix:build` builds the host's system's package**, in no tier, as
  Flume's does. It needs the nix daemon and the network, which the
  gate's sandbox denies.

Claims: none proposed. `boom query` and `boom propose` do not run on
this host, which has no Boom store. The decisions are in this change's
design, for a claim when Boom runs.

## Capabilities

### New Capabilities

None.

### Modified Capabilities

- `repository-gate`: `nix:typecheck` holds each git crate's hash to its
  tree. It reads the trees where the devenv shell fetched them.
  `nix:build`, in no tier, builds the package.

## Out of scope

- **CI's build of a landed push.** `.github/workflows/ci.yml` builds the
  flake only on a push that no landing made, since a landing's tree
  passed sluice's gate (`a-landing-commit-holds-the-tested-tree`).
  Since 2026-12-03 that gate builds nothing. Whether CI builds each
  landed push is for the design that owns that decision. This change
  closes the gap of the hashes in the gate.
- **Boomdrive's and Flume's tests.** Their tests compare each revision
  only, so a hash taken wrongly at the right revision passes there too.
  Holding the hash to its tree there is for their own changes. This
  change tells the orchestrator.
- **Moving weir.** The revisions are as `Cargo.lock` names them.

## Impact

- `nix/git-crates.nix` (new), `flake.nix`: the git crates' revisions
  and hashes, and the package's `outputHashes` from them.
- `nix/git-trees.nix` (new), `devenv.nix`: `SLUICE_GIT_TREES`.
- `nix/check.sh`, `nix/tests/default.nix`, `nix/tests/lib.nix`: the
  trees are given to the cases.
- `nix/tests/git-crates.nix` (new), `nix/tests/typecheck.nix`: the case.
- `nix/tests/package.nix` (new): the cases that prove it.
- `nix/moon.yml`: `nix:build`, and the type check's words.
