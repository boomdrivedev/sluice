# Tasks

## 1. A sluice of no version

- [ ] 1.1 `init::codebuild_stack` takes the host's version. With none, `sluice init codebuild --stack` reads no key and writes no policy, exits 2, and says that it needs a sluice installed from a release, naming its revision (spec codebuild-pool: "sluice init codebuild and sluice pool check need a sluice with a version", its scenario "A sluice of no version"). Proved by `cargo test -p sluice --test cli pool_setup_refuses_a_sluice_of_no_version`.

## 2. Each pool install writes the version

- [ ] 2.1 Each step that installs sluice in `crates/sluice/src/profiles/github/workflows/sluice.yml` and `sluice-pr.yml` writes `$SLUICE_VERSION` to `$RUNNER_TEMP/bin/sluice.version` once it has unpacked the release (spec actions-pool: "Each install in a pool's workflows writes the version it downloaded"). Proved by `cargo test -p sluice --lib each_install_writes_the_version_it_downloaded_beside_sluice`.
- [ ] 2.2 In `crates/sluice/src/profiles/codebuild/templates/stack.yml`, each run project and the sign project write `$SLUICE_VERSION` to `$HOME/.local/bin/sluice.version` once they have unpacked the release, and a run project downloads only where that file is missing or is not `$SLUICE_VERSION`, never reading `sluice --version` (spec codebuild-pool: "Each build of a pool's stack writes the version it downloaded"). Proved by `cargo test -p sluice --lib each_build_writes_the_version_it_downloaded_beside_sluice`.
- [ ] 2.3 `site/src/content/docs/guides/pools.md` says that a pool's install writes the version and that a run build downloads only for another version, and `site/src/content/docs/reference/commands.md` and `crates/sluice/src/version.rs` say that each install from a release's archive writes `sluice.version`. Proved by `vale site/src/content/docs/guides/pools.md site/src/content/docs/reference/commands.md`, with no warning.

## 3. The spec

- [ ] 3.1 The change's delta specs pass the repository's check of open changes. Proved by `moon run root:changes`.
