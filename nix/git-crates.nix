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
    rev = "edeedc8a6522c08229500c429f71e0ccf4d11b4f";
    hash = "sha256-Wc3Qlge5Yx/Gx4YAJ5aljWiz8Ev0nU+rL1SI5InPzBI=";
  };
  "livestore-core-0.0.0" = {
    rev = "edeedc8a6522c08229500c429f71e0ccf4d11b4f";
    hash = "sha256-Wc3Qlge5Yx/Gx4YAJ5aljWiz8Ev0nU+rL1SI5InPzBI=";
  };
  "livestore-macros-0.0.0" = {
    rev = "edeedc8a6522c08229500c429f71e0ccf4d11b4f";
    hash = "sha256-Wc3Qlge5Yx/Gx4YAJ5aljWiz8Ev0nU+rL1SI5InPzBI=";
  };
  "livestore-schema-0.0.0" = {
    rev = "edeedc8a6522c08229500c429f71e0ccf4d11b4f";
    hash = "sha256-Wc3Qlge5Yx/Gx4YAJ5aljWiz8Ev0nU+rL1SI5InPzBI=";
  };
  "livestore-sqlite-0.0.0" = {
    rev = "edeedc8a6522c08229500c429f71e0ccf4d11b4f";
    hash = "sha256-Wc3Qlge5Yx/Gx4YAJ5aljWiz8Ev0nU+rL1SI5InPzBI=";
  };
  "livestore-sync-0.0.0" = {
    rev = "edeedc8a6522c08229500c429f71e0ccf4d11b4f";
    hash = "sha256-Wc3Qlge5Yx/Gx4YAJ5aljWiz8Ev0nU+rL1SI5InPzBI=";
  };
  "livestore-sync-cf-0.0.0" = {
    rev = "edeedc8a6522c08229500c429f71e0ccf4d11b4f";
    hash = "sha256-Wc3Qlge5Yx/Gx4YAJ5aljWiz8Ev0nU+rL1SI5InPzBI=";
  };
  "weir-attach-0.0.0" = {
    rev = "1cc2a9c5202fa964dcba52a06045e586260b917f";
    hash = "sha256-Z/Nj4jShzJ65SLqrLd3/lE2tdmcorzI5p6rAAqNUiyE=";
  };
  "weir-bounded-0.0.0" = {
    rev = "1cc2a9c5202fa964dcba52a06045e586260b917f";
    hash = "sha256-Z/Nj4jShzJ65SLqrLd3/lE2tdmcorzI5p6rAAqNUiyE=";
  };
  "weir-branch-0.0.0" = {
    rev = "1cc2a9c5202fa964dcba52a06045e586260b917f";
    hash = "sha256-Z/Nj4jShzJ65SLqrLd3/lE2tdmcorzI5p6rAAqNUiyE=";
  };
  "weir-cadence-0.0.0" = {
    rev = "1cc2a9c5202fa964dcba52a06045e586260b917f";
    hash = "sha256-Z/Nj4jShzJ65SLqrLd3/lE2tdmcorzI5p6rAAqNUiyE=";
  };
  "weir-capture-0.0.0" = {
    rev = "1cc2a9c5202fa964dcba52a06045e586260b917f";
    hash = "sha256-Z/Nj4jShzJ65SLqrLd3/lE2tdmcorzI5p6rAAqNUiyE=";
  };
  "weir-decide-0.0.0" = {
    rev = "1cc2a9c5202fa964dcba52a06045e586260b917f";
    hash = "sha256-Z/Nj4jShzJ65SLqrLd3/lE2tdmcorzI5p6rAAqNUiyE=";
  };
  "weir-delivery-0.0.0" = {
    rev = "1cc2a9c5202fa964dcba52a06045e586260b917f";
    hash = "sha256-Z/Nj4jShzJ65SLqrLd3/lE2tdmcorzI5p6rAAqNUiyE=";
  };
  "weir-drive-id-0.0.0" = {
    rev = "1cc2a9c5202fa964dcba52a06045e586260b917f";
    hash = "sha256-Z/Nj4jShzJ65SLqrLd3/lE2tdmcorzI5p6rAAqNUiyE=";
  };
  "weir-duration-0.0.0" = {
    rev = "1cc2a9c5202fa964dcba52a06045e586260b917f";
    hash = "sha256-Z/Nj4jShzJ65SLqrLd3/lE2tdmcorzI5p6rAAqNUiyE=";
  };
  "weir-engine-0.0.0" = {
    rev = "1cc2a9c5202fa964dcba52a06045e586260b917f";
    hash = "sha256-Z/Nj4jShzJ65SLqrLd3/lE2tdmcorzI5p6rAAqNUiyE=";
  };
  "weir-instance-0.0.0" = {
    rev = "1cc2a9c5202fa964dcba52a06045e586260b917f";
    hash = "sha256-Z/Nj4jShzJ65SLqrLd3/lE2tdmcorzI5p6rAAqNUiyE=";
  };
  "weir-kinds-0.0.0" = {
    rev = "1cc2a9c5202fa964dcba52a06045e586260b917f";
    hash = "sha256-Z/Nj4jShzJ65SLqrLd3/lE2tdmcorzI5p6rAAqNUiyE=";
  };
  "weir-pack-0.0.0" = {
    rev = "1cc2a9c5202fa964dcba52a06045e586260b917f";
    hash = "sha256-Z/Nj4jShzJ65SLqrLd3/lE2tdmcorzI5p6rAAqNUiyE=";
  };
  "weir-policy-0.0.0" = {
    rev = "1cc2a9c5202fa964dcba52a06045e586260b917f";
    hash = "sha256-Z/Nj4jShzJ65SLqrLd3/lE2tdmcorzI5p6rAAqNUiyE=";
  };
  "weir-resident-0.0.0" = {
    rev = "1cc2a9c5202fa964dcba52a06045e586260b917f";
    hash = "sha256-Z/Nj4jShzJ65SLqrLd3/lE2tdmcorzI5p6rAAqNUiyE=";
  };
  "weir-schema-0.0.0" = {
    rev = "1cc2a9c5202fa964dcba52a06045e586260b917f";
    hash = "sha256-Z/Nj4jShzJ65SLqrLd3/lE2tdmcorzI5p6rAAqNUiyE=";
  };
  "weir-sign-0.0.0" = {
    rev = "1cc2a9c5202fa964dcba52a06045e586260b917f";
    hash = "sha256-Z/Nj4jShzJ65SLqrLd3/lE2tdmcorzI5p6rAAqNUiyE=";
  };
  "weir-testing-0.0.0" = {
    rev = "1cc2a9c5202fa964dcba52a06045e586260b917f";
    hash = "sha256-Z/Nj4jShzJ65SLqrLd3/lE2tdmcorzI5p6rAAqNUiyE=";
  };
  "weir-tree-0.0.0" = {
    rev = "1cc2a9c5202fa964dcba52a06045e586260b917f";
    hash = "sha256-Z/Nj4jShzJ65SLqrLd3/lE2tdmcorzI5p6rAAqNUiyE=";
  };
  "weir-words-0.0.0" = {
    rev = "1cc2a9c5202fa964dcba52a06045e586260b917f";
    hash = "sha256-Z/Nj4jShzJ65SLqrLd3/lE2tdmcorzI5p6rAAqNUiyE=";
  };
}
