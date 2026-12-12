# Tasks

## 1. The licenses and the manifests

- [ ] 1.1 `LICENSE` becomes `LICENSE-MIT`, the MIT license under the line `Copyright (c) 2026 MadSwan LLC`, and `LICENSE-APACHE` holds the Apache License, Version 2.0, each byte for byte boom's; `treefmt.nix` excludes both by name, with the reason (design: Context). Check: `sluice exec bolt/sluice-is-licensed -- moon run root:format`.
- [ ] 1.2 The Cargo workspace's `license` is `MIT OR Apache-2.0`, which each crate takes with `license.workspace = true`; the `meta.license` of the flake's package lists `mit` and `asl20`; `plugins/sluice/.claude-plugin/plugin.json`, `plugins/sluice-board/.claude-plugin/plugin.json` and `site/package.json` state `MIT OR Apache-2.0`. Check: `sluice exec bolt/sluice-is-licensed -- moon run nix:typecheck`.

## 2. The licenses of sluice's crates

- [ ] 2.1 `devenv.nix` puts cargo-deny 0.20.2 in the shell, asserted of nixpkgs' build, and `check-toolchain.sh` holds it to that version. Check: `sluice exec bolt/sluice-is-licensed -- moon run root:toolchain`.
- [ ] 2.2 `deny.toml` lists boom's licenses with CC0-1.0, reads every target and every feature, allows MPL-2.0 for `uluru` alone, and clarifies LiveStore's crates to Apache-2.0 by their repository's `LICENSE`; `root:licenses` runs `cargo deny --locked --workspace check licenses`, its inputs `deny.toml`, `Cargo.toml`, `Cargo.lock` and each crate's `Cargo.toml`, tagged `check-fast` and `check-static` (design D1 to D5). Check: `sluice exec bolt/sluice-is-licensed -- moon run root:licenses`.
- [ ] 2.3 `check-licenses-cases.sh` runs cargo-deny with the tree's `deny.toml` over scratch workspaces whose crate takes a path crate under MIT, under MIT OR GPL-3.0, under GPL-3.0, with no license, under MPL-2.0 by another name than `uluru`, under LGPL-2.1 by a feature alone, and under AGPL-3.0 for another platform alone, and `root:licenses-cases` runs it, tagged `check-fast` (design D6). Check: `sluice exec bolt/sluice-is-licensed -- moon run root:licenses-cases`.
- [ ] 2.4 The decision of design D4 is proposed to Boom as `sluices-license-check-allows-mpl-2-0-only-for-a-crate-it-names`, citing `a-tools-dependencies-leave-its-license-free@76620f367e51`. Check: `boom show sluices-license-check-allows-mpl-2-0-only-for-a-crate-it-names`.

## 3. The words

- [ ] 3.1 The README's badge and license section name the two licenses and MadSwan LLC; `CONTRIBUTING.md` states the Developer Certificate of Origin 1.1 and `git commit -s`; CLAUDE.md and `.moon/workspace.yml` name `root:licenses` among the gate's tasks. Check: `sluice exec bolt/sluice-is-licensed -- moon run root:format`.

## 4. The spec

- [ ] 4.1 `dependency-licenses` as this change gives it. Check: `sluice exec bolt/sluice-is-licensed -- moon run root:changes`.
