# sluice as a nix package, for `nix profile install github:agentplot/sluice`
# and for the GHA build, and services.sluice, the nix-darwin and NixOS
# modules that write the host's own settings and install the package
# (`sluices-flake-module-writes-the-hosts-own-settings-alone`). The
# development shell is devenv's (devenv.nix); everything else of the flake's
# is under nix/, the moon project `nix`. Rust is the version .prototools
# names, so the package is built by the compiler the checks ran with. The
# release's archives are cargo's, built by main's gate on sluice's pool to
# run on a host with no Nix (crates/sluice/dist.sh), and not this package,
# which links against the store.
#
# No file of the tree carries sluice's version, and the package names
# none: its build is given the revision it is built from, the flake's own,
# and `sluice --version` names it
# (`no-file-of-a-tree-carries-a-version`,
# `a-build-names-its-revision-and-takes-nothing-from-outside-its-tree`).
# A running sluice reads its version from its package
# (`a-tool-reads-its-version-from-the-package-that-installed-it`):
# `withVersion "<x.y.z>"` gives the same binaries, copied, with
# `bin/sluice.version` beside them, for an installer that takes a
# version's tag. It compiles nothing.
{
  description = "sluice: a merge queue for agents in worktrees";

  inputs = {
    nixpkgs.url = "github:NixOS/nixpkgs/nixos-unstable";
    rust-overlay = {
      url = "github:oxalica/rust-overlay";
      inputs.nixpkgs.follows = "nixpkgs";
    };
    # The tests' nix-darwin; a host's configuration brings its own.
    nix-darwin = {
      url = "github:nix-darwin/nix-darwin";
      inputs.nixpkgs.follows = "nixpkgs";
    };
  };

  outputs =
    {
      self,
      nixpkgs,
      rust-overlay,
      ...
    }:
    let
      # nixpkgs refuses x86_64-darwin since 26.11, and no release builds it.
      systems = [
        "aarch64-darwin"
        "aarch64-linux"
        "x86_64-linux"
      ];
      forAll =
        f:
        nixpkgs.lib.genAttrs systems (
          system:
          f (
            import nixpkgs {
              inherit system;
              overlays = [ rust-overlay.overlays.default ];
            }
          )
        );
      rustVersion = (builtins.fromTOML (builtins.readFile ./.prototools)).rust;
      # The commit the flake is at, which the build names; a tree with
      # changes names its dirty revision.
      revision = self.rev or self.dirtyRev or "unknown";
      packages = forAll (
        pkgs:
        let
          rust = pkgs.rust-bin.stable.${rustVersion}.minimal;
          platform = pkgs.makeRustPlatform {
            cargo = rust;
            rustc = rust;
          };
          # The package `default` at the version `v`, three release numbers:
          # its files copied, not linked, since a running sluice resolves
          # its executable through every link before it reads the version
          # beside it, and `v` written to `bin/sluice.version`.
          withVersion =
            v:
            if builtins.match "[0-9]+\\.[0-9]+\\.[0-9]+" v == null then
              throw "sluice's withVersion: ${v} is no version: it takes three release numbers, as 0.127.0"
            else
              pkgs.stdenvNoCC.mkDerivation {
                pname = "sluice";
                version = v;
                buildCommand = ''
                  cp -R ${default} "$out"
                  chmod u+w "$out/bin"
                  printf '%s\n' '${v}' > "$out/bin/sluice.version"
                '';
                inherit (default) meta;
              };
          # `sluice` and `wt-submit`, which worktrunk runs as `wt submit`.
          default = platform.buildRustPackage {
            # No version: a pname needs one beside it.
            name = "sluice";
            src = self;
            env.SLUICE_REVISION = revision;
            passthru = { inherit withVersion; };
            cargoLock = {
              lockFile = ./Cargo.lock;
              # The git crates, weir's and LiveStore's (the drive's
              # store), by the hashes nix/git-crates.nix holds beside the
              # revisions Cargo.lock names, which nix:typecheck holds to
              # their trees.
              outputHashes = pkgs.lib.mapAttrs (_: crate: crate.hash) (import ./nix/git-crates.nix);
            };
            # bindgen's libclang and C headers from nixpkgs, on Linux alone.
            # LiveStore's crates turn on rusqlite's `session` feature, which
            # turns on libsqlite3-sys's `buildtime_bindgen`, so bindgen runs
            # at each build. In the sandbox on Linux it finds no libclang
            # without the hook. On macOS the package builds as it did, and
            # its derivation is the one it was.
            nativeBuildInputs = pkgs.lib.optionals pkgs.stdenv.hostPlatform.isLinux [
              platform.bindgenHook
            ];
            # The crates build the C libraries their features ask for, as
            # Cargo.lock locks them: rusqlite's `bundled` SQLite, which its
            # `session` feature needs compiled in, and aws-lc-sys's own
            # AWS-LC, as a cargo build in the devenv shell does
            # (`each-tools-package-builds-sqlite-and-aws-lc-from-their-crates-sources`).
            # Since nixpkgs 26.11, cargoSetupHook points libsqlite3-sys,
            # aws-lc-sys and others at nixpkgs' own libraries, which the
            # build has none of, unless a package opts out.
            dontCargoUseSystemLibs = true;
            cargoBuildFlags = [
              "-p"
              "sluice"
            ];
            # The tests need git, moon and worktrunk; CI runs them in the
            # devenv shell, by tier.
            doCheck = false;
            meta = {
              description = "A merge queue for agents in worktrees";
              homepage = "https://github.com/agentplot/sluice";
              # MIT OR Apache-2.0, of which each user takes one
              # (`each-tool-is-licensed-mit-or-apache-2-0`).
              license = [
                pkgs.lib.licenses.mit
                pkgs.lib.licenses.asl20
              ];
              mainProgram = "sluice";
            };
          };
        in
        {
          inherit default;
        }
      );

      # A module of a platform, keyed as Flume's flake keys its own, so a
      # configuration that imports it twice, directly and through
      # Boomdrive's flake, declares services.sluice once.
      moduleOf = platform: file: {
        _file = file;
        key = "github:agentplot/sluice#${platform}Modules.sluice";
        imports = [ (import file { inherit packages; }) ];
      };
    in
    {
      inherit packages;

      # services.sluice, the host's own settings and the package
      # (`sluices-flake-module-writes-the-hosts-own-settings-alone`).
      darwinModules = rec {
        sluice = moduleOf "darwin" ./nix/modules/darwin.nix;
        default = sluice;
      };
      nixosModules = rec {
        sluice = moduleOf "nixos" ./nix/modules/nixos.nix;
        default = sluice;
      };
    };
}
