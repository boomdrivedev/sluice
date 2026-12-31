# sluice's git crates: each git package of Cargo.lock, by
# `<name>-<version>`, to the revision its hash was taken at and the hash of
# fetchgit's tree there, which the package fetches it by. A revision moves
# with its hash, in one commit. nix:typecheck fails where a git package has
# no entry, an entry is of no git package, an entry's revision is not
# Cargo.lock's, or its hash is not the hash of the tree the devenv shell
# fetched at that revision (nix/tests/git-crates.nix), and the failure says
# how to take the hash: `nix hash path <tree>`. agentplot/boomdrive's
# nix/packages/git-crates.nix, as Flume's holds its own.
{
  "livestore-0.0.0" = {
    rev = "e25663e62255c4c09cedadc5088c56ec6d2f4d22";
    hash = "sha256-ASvvXLm8M6sKa8rZTNXBKxItwmqvem8c35LcPfsLBNI=";
  };
  "livestore-core-0.0.0" = {
    rev = "e25663e62255c4c09cedadc5088c56ec6d2f4d22";
    hash = "sha256-ASvvXLm8M6sKa8rZTNXBKxItwmqvem8c35LcPfsLBNI=";
  };
  "livestore-macros-0.0.0" = {
    rev = "e25663e62255c4c09cedadc5088c56ec6d2f4d22";
    hash = "sha256-ASvvXLm8M6sKa8rZTNXBKxItwmqvem8c35LcPfsLBNI=";
  };
  "livestore-schema-0.0.0" = {
    rev = "e25663e62255c4c09cedadc5088c56ec6d2f4d22";
    hash = "sha256-ASvvXLm8M6sKa8rZTNXBKxItwmqvem8c35LcPfsLBNI=";
  };
  "livestore-sqlite-0.0.0" = {
    rev = "e25663e62255c4c09cedadc5088c56ec6d2f4d22";
    hash = "sha256-ASvvXLm8M6sKa8rZTNXBKxItwmqvem8c35LcPfsLBNI=";
  };
  "livestore-sync-0.0.0" = {
    rev = "e25663e62255c4c09cedadc5088c56ec6d2f4d22";
    hash = "sha256-ASvvXLm8M6sKa8rZTNXBKxItwmqvem8c35LcPfsLBNI=";
  };
  "livestore-sync-cf-0.0.0" = {
    rev = "e25663e62255c4c09cedadc5088c56ec6d2f4d22";
    hash = "sha256-ASvvXLm8M6sKa8rZTNXBKxItwmqvem8c35LcPfsLBNI=";
  };
  "weir-attach-0.0.0" = {
    rev = "82dd09b8aa599602b35fc83044beff0c0415822b";
    hash = "sha256-vtJ498cGz/jlTiOdmisDOI4U9QTzLeTVeqjcmQWBhLc=";
  };
  "weir-bounded-0.0.0" = {
    rev = "82dd09b8aa599602b35fc83044beff0c0415822b";
    hash = "sha256-vtJ498cGz/jlTiOdmisDOI4U9QTzLeTVeqjcmQWBhLc=";
  };
  "weir-branch-0.0.0" = {
    rev = "82dd09b8aa599602b35fc83044beff0c0415822b";
    hash = "sha256-vtJ498cGz/jlTiOdmisDOI4U9QTzLeTVeqjcmQWBhLc=";
  };
  "weir-cadence-0.0.0" = {
    rev = "82dd09b8aa599602b35fc83044beff0c0415822b";
    hash = "sha256-vtJ498cGz/jlTiOdmisDOI4U9QTzLeTVeqjcmQWBhLc=";
  };
  "weir-capture-0.0.0" = {
    rev = "82dd09b8aa599602b35fc83044beff0c0415822b";
    hash = "sha256-vtJ498cGz/jlTiOdmisDOI4U9QTzLeTVeqjcmQWBhLc=";
  };
  "weir-decide-0.0.0" = {
    rev = "82dd09b8aa599602b35fc83044beff0c0415822b";
    hash = "sha256-vtJ498cGz/jlTiOdmisDOI4U9QTzLeTVeqjcmQWBhLc=";
  };
  "weir-delivery-0.0.0" = {
    rev = "82dd09b8aa599602b35fc83044beff0c0415822b";
    hash = "sha256-vtJ498cGz/jlTiOdmisDOI4U9QTzLeTVeqjcmQWBhLc=";
  };
  "weir-drive-id-0.0.0" = {
    rev = "82dd09b8aa599602b35fc83044beff0c0415822b";
    hash = "sha256-vtJ498cGz/jlTiOdmisDOI4U9QTzLeTVeqjcmQWBhLc=";
  };
  "weir-duration-0.0.0" = {
    rev = "82dd09b8aa599602b35fc83044beff0c0415822b";
    hash = "sha256-vtJ498cGz/jlTiOdmisDOI4U9QTzLeTVeqjcmQWBhLc=";
  };
  "weir-engine-0.0.0" = {
    rev = "82dd09b8aa599602b35fc83044beff0c0415822b";
    hash = "sha256-vtJ498cGz/jlTiOdmisDOI4U9QTzLeTVeqjcmQWBhLc=";
  };
  "weir-instance-0.0.0" = {
    rev = "82dd09b8aa599602b35fc83044beff0c0415822b";
    hash = "sha256-vtJ498cGz/jlTiOdmisDOI4U9QTzLeTVeqjcmQWBhLc=";
  };
  "weir-kinds-0.0.0" = {
    rev = "82dd09b8aa599602b35fc83044beff0c0415822b";
    hash = "sha256-vtJ498cGz/jlTiOdmisDOI4U9QTzLeTVeqjcmQWBhLc=";
  };
  "weir-pack-0.0.0" = {
    rev = "82dd09b8aa599602b35fc83044beff0c0415822b";
    hash = "sha256-vtJ498cGz/jlTiOdmisDOI4U9QTzLeTVeqjcmQWBhLc=";
  };
  "weir-policy-0.0.0" = {
    rev = "82dd09b8aa599602b35fc83044beff0c0415822b";
    hash = "sha256-vtJ498cGz/jlTiOdmisDOI4U9QTzLeTVeqjcmQWBhLc=";
  };
  "weir-resident-0.0.0" = {
    rev = "82dd09b8aa599602b35fc83044beff0c0415822b";
    hash = "sha256-vtJ498cGz/jlTiOdmisDOI4U9QTzLeTVeqjcmQWBhLc=";
  };
  "weir-schema-0.0.0" = {
    rev = "82dd09b8aa599602b35fc83044beff0c0415822b";
    hash = "sha256-vtJ498cGz/jlTiOdmisDOI4U9QTzLeTVeqjcmQWBhLc=";
  };
  "weir-sign-0.0.0" = {
    rev = "82dd09b8aa599602b35fc83044beff0c0415822b";
    hash = "sha256-vtJ498cGz/jlTiOdmisDOI4U9QTzLeTVeqjcmQWBhLc=";
  };
  "weir-testing-0.0.0" = {
    rev = "82dd09b8aa599602b35fc83044beff0c0415822b";
    hash = "sha256-vtJ498cGz/jlTiOdmisDOI4U9QTzLeTVeqjcmQWBhLc=";
  };
  "weir-tree-0.0.0" = {
    rev = "82dd09b8aa599602b35fc83044beff0c0415822b";
    hash = "sha256-vtJ498cGz/jlTiOdmisDOI4U9QTzLeTVeqjcmQWBhLc=";
  };
  "weir-words-0.0.0" = {
    rev = "82dd09b8aa599602b35fc83044beff0c0415822b";
    hash = "sha256-vtJ498cGz/jlTiOdmisDOI4U9QTzLeTVeqjcmQWBhLc=";
  };
}
