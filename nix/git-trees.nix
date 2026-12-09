# Each git source of Cargo.lock, fetched at the revision it names, by the
# source as Cargo.lock writes it, to its tree's store path: the JSON of
# SLUICE_GIT_TREES. nixpkgs' importCargoLock fetches a git package it holds
# no hash for this way, by builtins.fetchGit with every ref and the
# submodules, and the tree is the one fetchgit fixes by the package's hash.
# The devenv shell fetches them outside the gate's sandbox, as it fetches
# the flake's inputs (inputs.nix), and nix:typecheck holds each git crate's
# hash in git-crates.nix to its tree (nix/tests/git-crates.nix).
{
  lock ? builtins.fromTOML (builtins.readFile ../Cargo.lock),
}:
let
  inherit (builtins)
    elemAt
    filter
    listToAttrs
    map
    match
    ;

  # `git+<url>?rev=<rev>#<rev>`, as importCargoLock parses it.
  parts = source: match "git\\+([^?#]+)(\\?[^#]*)?#(.+)" source;
  sources = filter (source: parts source != null) (map (package: package.source or "") lock.package);

  treeOf =
    source:
    (builtins.fetchGit {
      url = elemAt (parts source) 0;
      rev = elemAt (parts source) 2;
      allRefs = true;
      submodules = true;
    }).outPath;
in
# A source many packages share is fetched once: listToAttrs keeps its
# first.
listToAttrs (
  map (source: {
    name = source;
    value = treeOf source;
  }) sources
)
