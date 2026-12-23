{
  pkgs,
  lib,
  config,
  inputs,
  ...
}:

let
  # nixpkgs trails proto and worktrunk, so these take their release builds: the
  # static musl one on Linux, which needs no patched loader.
  fromRelease =
    {
      name,
      repo,
      version,
      bins,
      hashes,
    }:
    let
      system = pkgs.stdenv.hostPlatform.system;
      target =
        {
          aarch64-darwin = "aarch64-apple-darwin";
          x86_64-darwin = "x86_64-apple-darwin";
          aarch64-linux = "aarch64-unknown-linux-musl";
          x86_64-linux = "x86_64-unknown-linux-musl";
        }
        .${system} or (throw "${name} ${version}: no release build for ${system}");
    in
    pkgs.stdenvNoCC.mkDerivation {
      pname = name;
      inherit version;
      src = pkgs.fetchurl {
        url = "https://github.com/${repo}/releases/download/v${version}/${name}-${target}.tar.xz";
        sha256 = hashes.${target};
      };
      sourceRoot = "${name}-${target}";
      installPhase = ''
        runHook preInstall
        install -Dm755 -t $out/bin ${pkgs.lib.concatStringsSep " " bins}
        runHook postInstall
      '';
    };

  proto = fromRelease {
    name = "proto_cli";
    repo = "moonrepo/proto";
    version = "0.63.1";
    bins = [
      "proto"
      "proto-shim"
    ];
    hashes = {
      aarch64-apple-darwin = "8bfde4c862381eeb6e82d0858bb6215732cbd1e384e4eae45da8fa08095e0ffd";
      x86_64-apple-darwin = "aaaff78c7125de1b765f00177f35da75ee16fb1363e07632ace27213ff5d893b";
      aarch64-unknown-linux-musl = "111f5b6a38d3979ebafbc095c8d91ef69c99d1f018addb3582179d4ab91b3441";
      x86_64-unknown-linux-musl = "8596b98ccd833d1203e71931ba25e866d3239f9d3859c922a035a7b830f29d17";
    };
  };

  worktrunk = fromRelease {
    name = "worktrunk";
    repo = "max-sixty/worktrunk";
    version = "0.85.1";
    bins = [
      "wt"
      "git-wt"
    ];
    hashes = {
      aarch64-apple-darwin = "58e5182d116be12fd9b2d7a7b2393a8de06154ef03e3fa2aa9b3e9619995eb53";
      x86_64-apple-darwin = "b861f3e28ad3eda738bcef6b8e352718ee722d38ee13103c4701688a079a25ab";
      aarch64-unknown-linux-musl = "359e36e01b95b9ae4d52fef8ecc53d91b628a4e133a231dc636c990dd20c25fb";
      x86_64-unknown-linux-musl = "abda9cc2e5f1193d3634def3c4da0bddcfe00c5c223bd79824f3b4122c9b8122";
    };
  };

  # In the git common dir, so every worktree shares one proto home, and never the
  # user's own, whose moon would shadow this repository's.
  protoHome = ''
    PROTO_HOME="$(${lib.getExe pkgs.git} rev-parse --path-format=absolute --git-common-dir)/proto"
    export PROTO_HOME
  '';
  # proto's bun puts ~/.bun/bin on PATH, whose global packages would shadow the
  # pinned tools, so it is dropped again.
  activate = ''
    ${protoHome}
    eval "$(${proto}/bin/proto activate bash --export --no-bin --config-mode upwards 2>/dev/null)"
    PATH="$(printf '%s' "$PATH" | tr ':' '\n' | grep -Fvx "''${BUN_INSTALL:-$HOME/.bun}/bin" | paste -sd: -)"
    export PATH
  '';

  # treefmt's rustfmt: the pinned toolchain's.
  rustfmt = pkgs.writeShellApplication {
    name = "rustfmt";
    text = ''
      ${activate}
      exec rustfmt "$@"
    '';
  };

  # To bump: the version, and the four hashes from the release's checksums file.
  valeVersion = "3.24.0";
  valeAssets = {
    aarch64-darwin = {
      os = "macOS_arm64";
      sha256 = "87b513f26499f6657c15cf7175ba5b058a7c1ff2bb2d4e07265db2dd43451e44";
    };
    x86_64-darwin = {
      os = "macOS_64-bit";
      sha256 = "eeb39e86f1daac27cc2a77fef3af1824d50559bdc22329fb25fb921c80c79472";
    };
    aarch64-linux = {
      os = "Linux_arm64";
      sha256 = "104cbd349279e50c4cb40adb70adf345d93cc4a3a0191f9e68bdccb97086b582";
    };
    x86_64-linux = {
      os = "Linux_64-bit";
      sha256 = "867534ddb678abca7f214bc4706ead0922bd5252ffe8035fc227013f66c8b214";
    };
  };
  valeAsset = valeAssets.${pkgs.stdenv.hostPlatform.system};
  vale = pkgs.stdenvNoCC.mkDerivation {
    pname = "vale";
    version = valeVersion;
    src = pkgs.fetchurl {
      url = "https://github.com/errata-ai/vale/releases/download/v${valeVersion}/vale_${valeVersion}_${valeAsset.os}.tar.gz";
      inherit (valeAsset) sha256;
    };
    sourceRoot = ".";
    installPhase = "install -Dm755 vale $out/bin/vale";
  };

  # nixpkgs holds no Allium. To bump: the version, and the four hashes from the
  # release's assets' digests.
  alliumVersion = "3.7.2";
  alliumAssets = {
    aarch64-darwin = {
      target = "aarch64-apple-darwin";
      sha256 = "3de3acfbc7874d92c63ce4fbb92ff4333348743471b885ed15318e9401f6fc36";
    };
    x86_64-darwin = {
      target = "x86_64-apple-darwin";
      sha256 = "15bf4e8e46fb76634572a03b90b9ccb7c53bb3a05db8cbd5080634c783911393";
    };
    aarch64-linux = {
      target = "aarch64-unknown-linux-gnu";
      sha256 = "6a21afc1347bfcdb82e566ddf696e1e0b5aa56fe4acbc3428bd29f33c00a2465";
    };
    x86_64-linux = {
      target = "x86_64-unknown-linux-gnu";
      sha256 = "f299548d8401a761ea5059abd202d1918da4c4ec445dc6c62db287755bf961da";
    };
  };
  alliumAsset = alliumAssets.${pkgs.stdenv.hostPlatform.system};
  allium = pkgs.stdenvNoCC.mkDerivation {
    pname = "allium";
    version = alliumVersion;
    src = pkgs.fetchurl {
      url = "https://github.com/juxt/allium-tools/releases/download/v${alliumVersion}/allium-${alliumAsset.target}.tar.gz";
      inherit (alliumAsset) sha256;
    };
    sourceRoot = ".";
    installPhase = "install -Dm755 allium $out/bin/allium";
  };

  # Pinned, since the user's own `claude` may be a wrapper adding options that
  # `claude plugin test` refuses. To bump: the version, the four checksums from the
  # release's manifest.zst.json, and the board's engine-types, copied from a
  # session of it (plugins/sluice-board/README.md).
  claudeVersion = "2.1.296";
  claudeAssets = {
    aarch64-darwin = {
      platform = "darwin-arm64";
      sha256 = "26426aa3dcf41b0f554951766c3c583cf243345ca3d32fa590caf84685be5f97";
    };
    x86_64-darwin = {
      platform = "darwin-x64";
      sha256 = "6f1d6f926a303c423eb4815a01764165ed4375054bfa8ef6203e55fc806f50ac";
    };
    aarch64-linux = {
      platform = "linux-arm64";
      sha256 = "23aa91437a06eff80a65bfc32b0e4b5a6dda3e821019c543696c154274e56913";
    };
    x86_64-linux = {
      platform = "linux-x64";
      sha256 = "fac1d78be9446052ac084878c04c2648abb6b22d53279a685fa19ee517d74410";
    };
  };
  claudeAsset = claudeAssets.${pkgs.stdenv.hostPlatform.system};
  claude = pkgs.stdenvNoCC.mkDerivation {
    pname = "claude-code";
    version = claudeVersion;
    src = pkgs.fetchurl {
      url = "https://downloads.claude.ai/claude-code-releases/${claudeVersion}/${claudeAsset.platform}/claude.zst";
      inherit (claudeAsset) sha256;
    };
    dontUnpack = true;
    # The binary carries its program after the runtime; stripping drops it.
    dontStrip = true;
    nativeBuildInputs = [
      pkgs.zstd
      pkgs.makeBinaryWrapper
    ]
    ++ lib.optionals pkgs.stdenv.hostPlatform.isElf [ pkgs.autoPatchelfHook ];
    installPhase = ''
      mkdir -p $out/bin
      unzstd -q $src -o $out/bin/.claude
      chmod 755 $out/bin/.claude
      makeWrapper $out/bin/.claude $out/bin/claude \
        --set DISABLE_AUTOUPDATER 1 \
        --set DISABLE_INSTALLATION_CHECKS 1
    '';
  };

  # nixpkgs' builds, as devenv.lock gives them, are asserted to be the versions
  # named here, so a lock that moves one fails to evaluate.
  nixVersion = "2.34.8";
  statixVersion = "0.5.8-unstable-2026-07-17";

  nextestVersion = "0.9.143";

  astGrepVersion = "0.45.1";

  cargoDenyVersion = "0.20.2";

  gitCliffVersion = "2.14.1";

  cfnLintVersion = "1.43.3";
  cfnLint =
    assert pkgs.python3Packages.cfn-lint.version == cfnLintVersion;
    pkgs.python3Packages.cfn-lint;

  # To bump: the version, each hash from the mismatch the build reports, then
  # .claude/'s skills and commands, by `sh write-openspec-claude.sh`.
  openspecVersion = "1.14.3";
  openspec = pkgs.openspec.overrideAttrs (
    finalAttrs: _: {
      version = openspecVersion;
      src = pkgs.fetchFromGitHub {
        owner = "Fission-AI";
        repo = "OpenSpec";
        tag = "v${finalAttrs.version}";
        hash = "sha256-tdTX0nkDe/aNZgLckh6/B6BtoSb40w0Y5qzg+d1LjHU=";
      };
      pnpmDeps = pkgs.fetchPnpmDeps {
        inherit (finalAttrs) pname version src;
        pnpm = pkgs.pnpm_10;
        fetcherVersion = 3;
        hash = "sha256-fKm4sBdTDeQfIiE0k301jtRbiuJrBE7YIEBu8RZxuXI=";
      };
    }
  );

  writeFiles = ''
    cd ${lib.escapeShellArg config.devenv.root} || exit
    ${config.tasks."devenv:files".exec}
  '';
in
{
  # The application tools (moon, Rust, zig, cargo-zigbuild, bun, Node.js) are
  # .prototools', installed by the sluice:proto:install task.
  packages = [
    pkgs.git
    pkgs.jq
    # The herdr plugin's tests run under dash, Debian's /bin/sh, and GNU awk too.
    pkgs.dash
    pkgs.gawk
    proto
    worktrunk
    vale
    allium
    claude
    openspec
    # The board's engine-types ask for 5.4 or later.
    pkgs.typescript
    pkgs.bun
    pkgs.nodejs_22
    # The stack acceptance test runs `docker`, which not every host's PATH holds.
    pkgs.docker-client
    pkgs.playwright-test
    # plugins/screenshots-capture.sh optimizes with it.
    pkgs.oxipng
    (
      assert pkgs.nix.version == nixVersion;
      pkgs.nix
    )
    (
      assert pkgs.statix.version == statixVersion;
      pkgs.statix
    )
    (
      assert pkgs.cargo-nextest.version == nextestVersion;
      pkgs.cargo-nextest
    )
    (
      assert pkgs.ast-grep.version == astGrepVersion;
      pkgs.ast-grep
    )
    (
      assert pkgs.cargo-deny.version == cargoDenyVersion;
      pkgs.cargo-deny
    )
    (
      assert pkgs.git-cliff.version == gitCliffVersion;
      pkgs.git-cliff
    )
  ]
  # bindgen reads sqlite3.h at each build. On Linux the shell's loader cannot load
  # the host's libclang, so it gets nixpkgs'; macOS finds Xcode's.
  ++ lib.optionals pkgs.stdenv.hostPlatform.isLinux [ pkgs.rustPlatform.bindgenHook ];

  # Fetched by the shell, outside the gate's sandbox, which has no network.
  env.SLUICE_FLAKE_INPUTS = builtins.toJSON (import ./nix/inputs.nix { }).paths;
  env.SLUICE_GIT_TREES = builtins.toJSON (import ./nix/git-trees.nix { });

  # sluice's store is its stores/sluice/, which sluice-store's tests read.
  env.SLUICE_PUBLISHED_SCHEMAS = "${inputs.schemas}";

  env.PLAYWRIGHT_BROWSERS_PATH = "${pkgs.playwright-driver.browsers-chromium}";

  # Naming a server replaces devenv's default list, so devenv's own is named.
  claude.code = {
    enable = true;
    mcpServers."mcp.devenv.sh" = {
      type = "http";
      url = "https://mcp.devenv.sh";
    };
    hooks.vale = {
      name = "Vale on the site's and the docs' prose";
      hookType = "PostToolUse";
      matcher = "Write|Edit";
      command = ''"$CLAUDE_PROJECT_DIR"/.claude/hooks/vale.sh'';
    };
  };
  # Copies, never links: Claude Code watches a settings file by its real path,
  # and a link has it watch the whole store.
  files.${config.claude.code.settingsPath} = {
    json.enabledMcpjsonServers = lib.attrNames config.claude.code.mcpServers;
    copyMode = "copy";
  };
  files.".mcp.json".copyMode = "copy";

  enterShell = ''
    # A place's readiness sources this script and runs no devenv task, so
    # devenv's files are written here too, silently, since the caller reads the
    # environment from the output.
    if ! (${writeFiles}) >/dev/null; then
      echo "devenv.nix: Claude Code's files were not written in ${config.devenv.root}" >&2
    fi
    # moon's task archives are shared by every worktree, where the sandbox lets
    # them be; the rest of .moon/cache records the checkout's absolute paths and
    # stays its own.
    if _moon_root="$(git rev-parse --show-toplevel 2>/dev/null)" &&
      _moon_common="$(git rev-parse --path-format=absolute --git-common-dir 2>/dev/null)"; then
      _moon_cache="$_moon_root/.moon/cache"
      [ -L "$_moon_cache" ] && rm -f "$_moon_cache"
      mkdir -p "$_moon_cache"
      if mkdir -p "$_moon_common/moon-outputs" 2>/dev/null &&
        [ -w "$_moon_common/moon-outputs" ] &&
        [ ! -L "$_moon_cache/outputs" ]; then
        rm -rf "$_moon_cache/outputs"
        ln -s "$_moon_common/moon-outputs" "$_moon_cache/outputs"
      fi
      # moon puts $MOON_HOME/bin on every task's PATH: this repository's, so no
      # moon of the user's runs in a task.
      MOON_HOME="$_moon_common/moon-home"
      export MOON_HOME
    fi
    unset _moon_root _moon_common _moon_cache
    # A sluice run keeps to its share of the host's cores.
    if [ -n "''${SLUICE_JOBS:-}" ]; then
      CARGO_BUILD_JOBS="$SLUICE_JOBS"
      RUST_TEST_THREADS="$SLUICE_JOBS"
      NEXTEST_TEST_THREADS="$SLUICE_JOBS"
      export CARGO_BUILD_JOBS RUST_TEST_THREADS NEXTEST_TEST_THREADS
    fi
    # Only a session's own shell runs rustc under sccache; a gate's run and CI
    # build unwrapped.
    if [ -z "''${SLUICE_CHECKOUT:-}" ] && [ -z "''${CI:-}" ]; then
      RUSTC_WRAPPER="${pkgs.sccache}/bin/sccache"
      export RUSTC_WRAPPER
    fi
    # Only activates: sluice sources this where nothing may be installed.
    ${activate}
  '';

  # A task, not enterShell, so a check run that sources enterShell installs
  # nothing.
  tasks."sluice:proto:install" = {
    exec = ''
      ${protoHome}
      ${proto}/bin/proto install --config-mode upwards
    '';
    before = [ "devenv:enterShell" ];
  };

  treefmt.enable = true;
  treefmt.config = {
    imports = [ ./treefmt.nix ];
    # Found from where treefmt runs: devenv's evaluated root would have a wrapper
    # evaluated elsewhere check the other tree.
    projectRootFile = "devenv.nix";
    programs.rustfmt.package = rustfmt;
    # Given no standard input by treefmt, cfn-lint fails reading it.
    settings.formatter.cfn-lint.command = "${pkgs.writeShellScript "cfn-lint" ''
      exec ${cfnLint}/bin/cfn-lint "$@" </dev/null
    ''}";
  };

  scripts.cargo-tests = {
    description = "Every crate's cargo tests: moon run of the tasks tagged cargo-test";
    exec = ''
      set -euo pipefail
      cd "$(git rev-parse --show-toplevel)"
      moon run ':#cargo-test' "$@" </dev/null
    '';
  };

  scripts.cargo-tests-affected = {
    description = "The cargo tests of what changed since main: moon run --affected";
    exec = ''
      set -euo pipefail
      cd "$(git rev-parse --show-toplevel)"
      moon run ':#cargo-test' --affected --downstream deep "$@" </dev/null
    '';
  };

  scripts.release-preview = {
    description = "The next release's version and notes: git cliff --unreleased --bump";
    exec = ''
      set -euo pipefail
      cd "$(git rev-parse --show-toplevel)"
      git cliff --unreleased --bump --strip all "$@"
    '';
  };
  scripts.prose = {
    description = "The documentation site's prose, checked by Vale (.vale.ini)";
    exec = ''
      set -euo pipefail
      cd "$(git rev-parse --show-toplevel)"
      vale site/src/content/docs "$@"
    '';
  };
}
