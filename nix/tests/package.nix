# nix:test: the type check's case "Each git crate's hash is its tree's"
# (nix/tests/git-crates.nix) fails as it must, each failure naming the
# package: over a Cargo.lock that moves weir, over weir's hash at
# fb6e9003, which the flake kept from v0.117.0 while Cargo.toml moved
# weir, over trees the shell did not fetch, and over a file that leaves a
# git crate out or holds one Cargo.lock has not. The type check runs the
# case over the tree's own files, where it holds.
t:
let
  inherit (t)
    cargoLock
    gitCrates
    lib
    trees
    ;
  checkGitCrates = import ./git-crates.nix { inherit lib; };
  file = "nix/git-crates.nix";

  isWeir = lib.hasPrefix "git+https://github.com/boomdrivedev/weir";
  weirSource = (lib.findFirst (package: isWeir (package.source or "")) null cargoLock.package).source;
  weirCrates = map (package: "${package.name}-${package.version}") (
    builtins.filter (package: (package.source or "") == weirSource) cargoLock.package
  );

  # What fails where `found` is not one line for each of `crates`, each
  # starting with its crate and holding each of `infixes`.
  linesFor =
    found: crates: infixes:
    t.expect (builtins.length found == builtins.length crates) "it gives ${builtins.toJSON found}"
    ++ lib.concatMap (
      crate:
      t.expect (builtins.any (
        line: lib.hasPrefix "${crate}: " line && builtins.all (infix: lib.hasInfix infix line) infixes
      ) found) "no line names ${crate} with ${builtins.toJSON infixes}: ${builtins.toJSON found}"
    ) crates;
in
{
  "weir moved without its hash" =
    let
      moved = "1111111111111111111111111111111111111111";
      lock = cargoLock // {
        package = map (
          package:
          if (package.source or "") == weirSource then
            package // { source = "git+https://github.com/boomdrivedev/weir?rev=${moved}#${moved}"; }
          else
            package
        ) cargoLock.package;
      };
    in
    linesFor (checkGitCrates file lock gitCrates trees) weirCrates [
      moved
      gitCrates.${builtins.head weirCrates}.rev
    ];

  "A hash that is not its tree's" =
    let
      # weir's tree at fb6e9003, which v0.116.8 built with.
      old = "sha256-MCJ9GAFa06Jo2Luc+FNW/phIWYIWv6MN+gq9IS4IKSY=";
      crates = lib.mapAttrs (
        crate: held: if builtins.elem crate weirCrates then held // { hash = old; } else held
      ) gitCrates;
    in
    linesFor (checkGitCrates file cargoLock crates trees) weirCrates [
      old
      "nix hash path ${trees.${weirSource}}"
    ];

  "A tree the shell did not fetch" =
    let
      fetched = removeAttrs trees [ weirSource ];
    in
    linesFor (checkGitCrates file cargoLock gitCrates fetched) weirCrates [ weirSource ];

  "A git crate with no hash" =
    let
      crate = "livestore-core-0.0.0";
      crates = removeAttrs gitCrates [ crate ];
    in
    linesFor (checkGitCrates file cargoLock crates trees) [ crate ] [ "holds no hash for it" ];

  "A hash for no git crate" =
    let
      crate = "weir-gone-0.0.0";
      crates = gitCrates // {
        ${crate} = gitCrates.${builtins.head weirCrates};
      };
    in
    linesFor (checkGitCrates file cargoLock crates trees)
      [ crate ]
      [ "Cargo.lock names no such git package" ];
}
