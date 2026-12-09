# nix:typecheck: everything the flake gives evaluates, each module in a
# system of its platform, and each git crate the package fetches is
# fetched by its tree's hash.
t:
let
  inherit (t) lib outputs systems;
  checkGitCrates = import ./git-crates.nix { inherit lib; };

  # A system's `default`: a derivation whose path evaluates.
  evaluates =
    system:
    let
      package = outputs.packages.${system}.default or null;
      drvPath = builtins.tryEval (builtins.seq package.drvPath true);
    in
    if !lib.isDerivation package then
      [ "packages.${system}.default is not a derivation" ]
    else
      t.expect drvPath.success "packages.${system}.default does not evaluate to a derivation";
in
{
  "Every system's package" =
    t.expect (
      builtins.attrNames outputs.packages == lib.sort lib.lessThan systems
    ) "packages gives ${toString (builtins.attrNames outputs.packages)}, not ${toString systems}"
    ++ lib.concatMap (
      system: if outputs.packages ? ${system} then evaluates system else [ "packages gives no ${system}" ]
    ) systems;

  # Each git package of Cargo.lock has the hash nix/git-crates.nix holds
  # for it, taken at the revision Cargo.lock names, and the hash is its
  # tree's there: a package whose hash is not builds nowhere, and this
  # evaluation fetches nothing that would show it otherwise.
  "Each git crate's hash is its tree's" =
    checkGitCrates "nix/git-crates.nix" t.cargoLock t.gitCrates
      t.trees;

  # The nix-darwin module in a minimal system of its platform, whose
  # derivation throws on a failed assertion.
  "The nix-darwin module" =
    t.expect (builtins.tryEval (t.darwinSystem { }).system.drvPath).success
      "a nix-darwin system with services.sluice enabled does not evaluate";

  # The NixOS module in a minimal system of its platform, whose toplevel
  # throws on a failed assertion.
  "The NixOS module" =
    t.expect (builtins.tryEval (t.nixosSystem { }).config.system.build.toplevel.drvPath).success
      "a NixOS system with services.sluice enabled does not evaluate";
}
