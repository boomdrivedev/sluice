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
    rev = "a0c35e905f68204ee019336e1aa685d06b20773c";
    hash = "sha256-2vmUGbIgqVt1TeBrlwTn2JUwTqX/jh1KJLx/Pyyio24=";
  };
  "weir-bounded-0.0.0" = {
    rev = "a0c35e905f68204ee019336e1aa685d06b20773c";
    hash = "sha256-2vmUGbIgqVt1TeBrlwTn2JUwTqX/jh1KJLx/Pyyio24=";
  };
  "weir-branch-0.0.0" = {
    rev = "a0c35e905f68204ee019336e1aa685d06b20773c";
    hash = "sha256-2vmUGbIgqVt1TeBrlwTn2JUwTqX/jh1KJLx/Pyyio24=";
  };
  "weir-cadence-0.0.0" = {
    rev = "a0c35e905f68204ee019336e1aa685d06b20773c";
    hash = "sha256-2vmUGbIgqVt1TeBrlwTn2JUwTqX/jh1KJLx/Pyyio24=";
  };
  "weir-capture-0.0.0" = {
    rev = "a0c35e905f68204ee019336e1aa685d06b20773c";
    hash = "sha256-2vmUGbIgqVt1TeBrlwTn2JUwTqX/jh1KJLx/Pyyio24=";
  };
  "weir-decide-0.0.0" = {
    rev = "a0c35e905f68204ee019336e1aa685d06b20773c";
    hash = "sha256-2vmUGbIgqVt1TeBrlwTn2JUwTqX/jh1KJLx/Pyyio24=";
  };
  "weir-delivery-0.0.0" = {
    rev = "a0c35e905f68204ee019336e1aa685d06b20773c";
    hash = "sha256-2vmUGbIgqVt1TeBrlwTn2JUwTqX/jh1KJLx/Pyyio24=";
  };
  "weir-drive-id-0.0.0" = {
    rev = "a0c35e905f68204ee019336e1aa685d06b20773c";
    hash = "sha256-2vmUGbIgqVt1TeBrlwTn2JUwTqX/jh1KJLx/Pyyio24=";
  };
  "weir-duration-0.0.0" = {
    rev = "a0c35e905f68204ee019336e1aa685d06b20773c";
    hash = "sha256-2vmUGbIgqVt1TeBrlwTn2JUwTqX/jh1KJLx/Pyyio24=";
  };
  "weir-engine-0.0.0" = {
    rev = "a0c35e905f68204ee019336e1aa685d06b20773c";
    hash = "sha256-2vmUGbIgqVt1TeBrlwTn2JUwTqX/jh1KJLx/Pyyio24=";
  };
  "weir-instance-0.0.0" = {
    rev = "a0c35e905f68204ee019336e1aa685d06b20773c";
    hash = "sha256-2vmUGbIgqVt1TeBrlwTn2JUwTqX/jh1KJLx/Pyyio24=";
  };
  "weir-kinds-0.0.0" = {
    rev = "a0c35e905f68204ee019336e1aa685d06b20773c";
    hash = "sha256-2vmUGbIgqVt1TeBrlwTn2JUwTqX/jh1KJLx/Pyyio24=";
  };
  "weir-pack-0.0.0" = {
    rev = "a0c35e905f68204ee019336e1aa685d06b20773c";
    hash = "sha256-2vmUGbIgqVt1TeBrlwTn2JUwTqX/jh1KJLx/Pyyio24=";
  };
  "weir-policy-0.0.0" = {
    rev = "a0c35e905f68204ee019336e1aa685d06b20773c";
    hash = "sha256-2vmUGbIgqVt1TeBrlwTn2JUwTqX/jh1KJLx/Pyyio24=";
  };
  "weir-resident-0.0.0" = {
    rev = "a0c35e905f68204ee019336e1aa685d06b20773c";
    hash = "sha256-2vmUGbIgqVt1TeBrlwTn2JUwTqX/jh1KJLx/Pyyio24=";
  };
  "weir-schema-0.0.0" = {
    rev = "a0c35e905f68204ee019336e1aa685d06b20773c";
    hash = "sha256-2vmUGbIgqVt1TeBrlwTn2JUwTqX/jh1KJLx/Pyyio24=";
  };
  "weir-sign-0.0.0" = {
    rev = "a0c35e905f68204ee019336e1aa685d06b20773c";
    hash = "sha256-2vmUGbIgqVt1TeBrlwTn2JUwTqX/jh1KJLx/Pyyio24=";
  };
  "weir-testing-0.0.0" = {
    rev = "a0c35e905f68204ee019336e1aa685d06b20773c";
    hash = "sha256-2vmUGbIgqVt1TeBrlwTn2JUwTqX/jh1KJLx/Pyyio24=";
  };
  "weir-tree-0.0.0" = {
    rev = "a0c35e905f68204ee019336e1aa685d06b20773c";
    hash = "sha256-2vmUGbIgqVt1TeBrlwTn2JUwTqX/jh1KJLx/Pyyio24=";
  };
  "weir-words-0.0.0" = {
    rev = "a0c35e905f68204ee019336e1aa685d06b20773c";
    hash = "sha256-2vmUGbIgqVt1TeBrlwTn2JUwTqX/jh1KJLx/Pyyio24=";
  };
}
