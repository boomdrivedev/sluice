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
    rev = "fc59ceea48433714d97ba23bd27273d40aac11a2";
    hash = "sha256-xty8D/x79vKqFaaip14B9lIQFM25SILwKBTH+XaM90k=";
  };
  "livestore-core-0.0.0" = {
    rev = "fc59ceea48433714d97ba23bd27273d40aac11a2";
    hash = "sha256-xty8D/x79vKqFaaip14B9lIQFM25SILwKBTH+XaM90k=";
  };
  "livestore-macros-0.0.0" = {
    rev = "fc59ceea48433714d97ba23bd27273d40aac11a2";
    hash = "sha256-xty8D/x79vKqFaaip14B9lIQFM25SILwKBTH+XaM90k=";
  };
  "livestore-schema-0.0.0" = {
    rev = "fc59ceea48433714d97ba23bd27273d40aac11a2";
    hash = "sha256-xty8D/x79vKqFaaip14B9lIQFM25SILwKBTH+XaM90k=";
  };
  "livestore-sqlite-0.0.0" = {
    rev = "fc59ceea48433714d97ba23bd27273d40aac11a2";
    hash = "sha256-xty8D/x79vKqFaaip14B9lIQFM25SILwKBTH+XaM90k=";
  };
  "livestore-sync-0.0.0" = {
    rev = "fc59ceea48433714d97ba23bd27273d40aac11a2";
    hash = "sha256-xty8D/x79vKqFaaip14B9lIQFM25SILwKBTH+XaM90k=";
  };
  "livestore-sync-cf-0.0.0" = {
    rev = "fc59ceea48433714d97ba23bd27273d40aac11a2";
    hash = "sha256-xty8D/x79vKqFaaip14B9lIQFM25SILwKBTH+XaM90k=";
  };
  "weir-attach-0.0.0" = {
    rev = "9485643a3366cf0215df4f05cbd8b484aa65cbf6";
    hash = "sha256-wbo/N1k7H2YKYhmm3maybH5fRsWCY+uu7kKI+RrMf+c=";
  };
  "weir-bounded-0.0.0" = {
    rev = "9485643a3366cf0215df4f05cbd8b484aa65cbf6";
    hash = "sha256-wbo/N1k7H2YKYhmm3maybH5fRsWCY+uu7kKI+RrMf+c=";
  };
  "weir-branch-0.0.0" = {
    rev = "9485643a3366cf0215df4f05cbd8b484aa65cbf6";
    hash = "sha256-wbo/N1k7H2YKYhmm3maybH5fRsWCY+uu7kKI+RrMf+c=";
  };
  "weir-cadence-0.0.0" = {
    rev = "9485643a3366cf0215df4f05cbd8b484aa65cbf6";
    hash = "sha256-wbo/N1k7H2YKYhmm3maybH5fRsWCY+uu7kKI+RrMf+c=";
  };
  "weir-capture-0.0.0" = {
    rev = "9485643a3366cf0215df4f05cbd8b484aa65cbf6";
    hash = "sha256-wbo/N1k7H2YKYhmm3maybH5fRsWCY+uu7kKI+RrMf+c=";
  };
  "weir-delivery-0.0.0" = {
    rev = "9485643a3366cf0215df4f05cbd8b484aa65cbf6";
    hash = "sha256-wbo/N1k7H2YKYhmm3maybH5fRsWCY+uu7kKI+RrMf+c=";
  };
  "weir-drive-id-0.0.0" = {
    rev = "9485643a3366cf0215df4f05cbd8b484aa65cbf6";
    hash = "sha256-wbo/N1k7H2YKYhmm3maybH5fRsWCY+uu7kKI+RrMf+c=";
  };
  "weir-engine-0.0.0" = {
    rev = "9485643a3366cf0215df4f05cbd8b484aa65cbf6";
    hash = "sha256-wbo/N1k7H2YKYhmm3maybH5fRsWCY+uu7kKI+RrMf+c=";
  };
  "weir-instance-0.0.0" = {
    rev = "9485643a3366cf0215df4f05cbd8b484aa65cbf6";
    hash = "sha256-wbo/N1k7H2YKYhmm3maybH5fRsWCY+uu7kKI+RrMf+c=";
  };
  "weir-kinds-0.0.0" = {
    rev = "9485643a3366cf0215df4f05cbd8b484aa65cbf6";
    hash = "sha256-wbo/N1k7H2YKYhmm3maybH5fRsWCY+uu7kKI+RrMf+c=";
  };
  "weir-pack-0.0.0" = {
    rev = "9485643a3366cf0215df4f05cbd8b484aa65cbf6";
    hash = "sha256-wbo/N1k7H2YKYhmm3maybH5fRsWCY+uu7kKI+RrMf+c=";
  };
  "weir-policy-0.0.0" = {
    rev = "9485643a3366cf0215df4f05cbd8b484aa65cbf6";
    hash = "sha256-wbo/N1k7H2YKYhmm3maybH5fRsWCY+uu7kKI+RrMf+c=";
  };
  "weir-resident-0.0.0" = {
    rev = "9485643a3366cf0215df4f05cbd8b484aa65cbf6";
    hash = "sha256-wbo/N1k7H2YKYhmm3maybH5fRsWCY+uu7kKI+RrMf+c=";
  };
  "weir-schema-0.0.0" = {
    rev = "9485643a3366cf0215df4f05cbd8b484aa65cbf6";
    hash = "sha256-wbo/N1k7H2YKYhmm3maybH5fRsWCY+uu7kKI+RrMf+c=";
  };
  "weir-sign-0.0.0" = {
    rev = "9485643a3366cf0215df4f05cbd8b484aa65cbf6";
    hash = "sha256-wbo/N1k7H2YKYhmm3maybH5fRsWCY+uu7kKI+RrMf+c=";
  };
}
