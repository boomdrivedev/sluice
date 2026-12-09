# A Cargo.lock's git packages against the file of hashes the package that
# builds it holds for them, as agentplot/boomdrive's nix/tests/git-crates.nix
# holds its own: each git package has an entry, each entry is a git
# package, and each entry's revision is the one Cargo.lock names. And each
# entry's hash is the hash of the package's tree at that revision, which
# `trees` gives by source, as the devenv shell fetched it
# (nix/git-trees.nix). The dummy store gives no tree's hash in an
# evaluation, so the two are held by the paths they fix: the tree added by
# its own content, and a fixed output of the hash, recursive sha256 under
# the same name, are at one path only where the two hashes are one. The
# store computes both paths and writes neither. Each failure names the
# package.
{ lib }:
file: cargoLock: crates: trees:
let
  git = builtins.filter (package: lib.hasPrefix "git+" (package.source or "")) cargoLock.package;
  locked = builtins.listToAttrs (
    map (package: lib.nameValuePair "${package.name}-${package.version}" package.source) git
  );
  revOf = source: lib.last (lib.splitString "#" source);

  name = "git-crate";
  # Each tree's path, by its source: taken once for the crates a source
  # holds.
  byContent = builtins.mapAttrs (
    _: tree:
    builtins.path {
      path = tree;
      inherit name;
    }
  ) trees;
  # Never built: a fixed output's path is its hash's and its name's alone.
  byHash =
    hash:
    (derivation {
      inherit name;
      system = "none";
      builder = "none";
      outputHashMode = "recursive";
      outputHash = hash;
    }).outPath;

  ofLocked =
    crate: source:
    let
      rev = revOf source;
      held = crates.${crate};
    in
    if !(crates ? ${crate}) then
      [ "${crate}: Cargo.lock names it at ${rev}, and ${file} holds no hash for it" ]
    else if held.rev != rev then
      [
        "${crate}: Cargo.lock names ${rev}, and ${file}'s hash is of ${held.rev}: the hash moves with the revision, in one commit"
      ]
    else if !(trees ? ${source}) then
      [
        "${crate}: the devenv shell fetched no tree of ${source}: enter the shell again, which fetches Cargo.lock's git sources"
      ]
    else
      lib.optional (byContent.${source} != byHash held.hash)
        "${crate}: ${file} holds ${held.hash}, which is not the hash of its tree at ${rev}: `nix hash path ${trees.${source}}` gives that";
  ofEntry =
    crate:
    lib.optional (
      !(locked ? ${crate})
    ) "${crate}: ${file} holds a hash for it, and Cargo.lock names no such git package";
in
lib.concatLists (lib.mapAttrsToList ofLocked locked)
++ lib.concatMap ofEntry (builtins.attrNames crates)
