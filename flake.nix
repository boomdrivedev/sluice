# sluice as a nix package, for `nix profile install github:agentplot/sluice`
# and for the GHA build, and services.sluice, the nix-darwin and NixOS
# modules that write the host's own settings and install the package
# (`sluices-flake-module-writes-the-hosts-own-settings-alone`). The
# development shell is devenv's (devenv.nix); everything else of the flake's
# is under nix/, the moon project `nix`. Rust is the version .prototools
# names, so the package is built by the compiler the checks ran with. The
# release's binaries are cargo's, built by CI's binaries job to run on a
# host with no Nix, and not this package, which links against the store. The
# version is the tree's, Cargo.toml's workspace version: 0.0.0 on main, and
# the release's in the release commit its tag names (set-version.sh). A
# build is given nothing: `nix build github:agentplot/sluice/v<x.y.z>` says
# that release's version (`a-build-takes-its-version-from-its-tree`).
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
      workspace = (builtins.fromTOML (builtins.readFile ./Cargo.toml)).workspace.package;
      inherit (workspace) version;
      packages = forAll (
        pkgs:
        let
          rust = pkgs.rust-bin.stable.${rustVersion}.minimal;
          platform = pkgs.makeRustPlatform {
            cargo = rust;
            rustc = rust;
          };
        in
        {
          # `sluice` and `wt-submit`, which worktrunk runs as `wt submit`.
          default = platform.buildRustPackage {
            pname = "sluice";
            inherit version;
            src = self;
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
