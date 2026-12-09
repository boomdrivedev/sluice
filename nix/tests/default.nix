# The nix project's cases, which nix/check.sh evaluates against no store:
# `typecheck` and `test`, one for each task, read the flake's inputs from
# SLUICE_FLAKE_INPUTS, the devenv shell's JSON of their store paths, and
# the trees of Cargo.lock's git sources from SLUICE_GIT_TREES, its JSON of
# theirs (nix/git-trees.nix). Each case is a list of what fails, empty
# where it holds, so one failing case never stops the rest. A check's
# result is one line for each failure, `nix: <case>: <what>`.
let
  t = import ./lib.nix {
    paths = builtins.fromJSON (builtins.getEnv "SLUICE_FLAKE_INPUTS");
    trees = builtins.fromJSON (builtins.getEnv "SLUICE_GIT_TREES");
  };
  inherit (t.lib)
    concatLists
    concatMap
    concatStringsSep
    mapAttrsToList
    ;

  # Each file's cases kept apart, so two platforms' cases of one name both
  # run.
  lines =
    files:
    concatStringsSep "\n" (
      concatMap (
        file: concatLists (mapAttrsToList (case: map (what: "nix: ${case}: ${what}")) (import file t))
      ) files
    );
in
{
  typecheck = lines [ ./typecheck.nix ];
  test = lines [
    ./file.nix
    ./darwin.nix
    ./nixos.nix
    ./version.nix
    ./package.nix
  ];
}
