# Verify: sluice-is-versioned-by-timbers-publish

The verify stage's report on `change/sluice-is-versioned-by-timbers-publish`
at `3c6de41`, against `bolt/sluice-is-released-by-timbers-publish`.

## Outcome

The checks pass, every task is done, the change validates under
`--strict`, and every requirement of its eight specs is met by the work.
The change is ready to archive.

## The checks

`sluice exec bolt/sluice-is-released-by-timbers-publish`, run once at
`3c6de41` with no command after it: **passed**, exit 0. sluice ran the
7 tasks that the repository names for what the head touched against the
bolt, and recorded 7 results under their keys for `3c6de41`. Its last
task, `cli:count`, ran 7 tests, all passed, 866 skipped.

## OpenSpec

- `openspec instructions apply --change sluice-is-versioned-by-timbers-publish --json`:
  `state: all_done`, 35 of 35 tasks complete.
- `openspec validate sluice-is-versioned-by-timbers-publish --strict`:
  `Change 'sluice-is-versioned-by-timbers-publish' is valid`.
- `openspec archive`, tried on a scratch copy of `openspec/` before it
  ran here: creates `releases` (7 requirements) and `versioning`
  (6 requirements), adds 7 requirements across `actions-pool`,
  `codebuild-pool`, `host-process`, `plugin-board` and `plugin-setup`,
  and retires `release-version`, whose 10 requirements the change
  removes. 20 added and 10 removed in total.

## Requirements against the work

### versioning (new)

- **No file of the tree carries sluice's version.** `Cargo.toml` and
  each crate's `Cargo.toml` give no version. Both plugin manifests give
  none. `plugins/herdr/herdr-plugin.toml` gives `unversioned`.
  `check-versions.sh` (`root:versions`) fails on each.
  `check-versions-cases.sh` plants the plugin manifest at `0.1.0`, the
  crate at `0.0.0` and the herdr manifest at `0.0.0`. Its tree as it
  lands copies `Cargo.lock`, which the check never reads, and passes.
- **Only timber names, tags and releases a version.** `set-version.sh`,
  `next-version.sh` and `check-next-version.sh` are removed. The check
  fails a workflow line that runs `git tag` (not a listing),
  `gh release` (not `view`, `list` or `download`) or `set-version`, and
  pushes to `refs/tags/`. It also fails a `cliff.toml` whose
  `[changelog]` names an `output`. The cases plant a tagging job and a
  `CHANGELOG.md` output.
- **sluice --version names its revision and its build.** `build.rs` and
  `build/revision.rs` stamp `SLUICE_REVISION` (the flake's, or git's
  HEAD) and `SLUICE_BUILD` (`rustc -V` for the target). The build
  re-runs when HEAD or its branch moves. `VERSION_LINE` is
  `revision <rev>, built by <build>`.
  `the_version_line_names_the_revision_and_the_build` and
  `a_build_names_the_revision_its_checkout_is_at` (in an isolated
  scratch repository) are in `crates/sluice/src/lib.rs`.
- **The flake's package names no version.** `flake.nix` gives `name`
  and no `version`, and hands `env.SLUICE_REVISION` as
  `self.rev or self.dirtyRev`. "The package names no version" in
  `nix/tests/version.nix` checks that the package hands its build no
  version and no `SLUICE_VERSION`.
- **withVersion writes the version beside the binaries.** `withVersion`
  matches three release numbers or throws, naming the text. It copies
  the package and writes `bin/sluice.version`, and it has no cargo
  build. "withVersion writes the version beside the binaries" checks
  `98.76.54` and the refusal of `0.88`.
- **A running sluice reads its version from its package.**
  `crates/sluice/src/version.rs` reads `sluice.version` beside the
  canonicalized executable, one line of three release numbers or none.
  Its unit tests cover links and refused texts.
  `a_sluice_reads_its_version_beside_its_executable` is in
  `crates/sluice/tests/end_to_end/resident.rs`.

### host-process

- **A command's hello gives its version, its revision and its build.**
  The hello carries `version` (empty where there is none), `revision`
  and `build`. `host/version` and the overview's `host_process` give
  `revision` and `build`, and `version` null where there is none.
  `the_hello_names_the_version_the_revision_and_the_build` is in
  `resident.rs`. `the_overview_names_the_runs_waiting_and_the_turn`
  expects the fields.
- **A sluice of no version counts older than every version.**
  `host_process/version.rs`'s `older` compares `Option<&Version>`, so
  none counts older than every version. `reaching` gives `Use`, never
  `HandOver`, to a command of no version. `refused_start` refuses only
  where `host/newest` names a version. `refused_hand_over` answers the
  ask of a sluice of no version to hand over or to end with an error
  that names both sluices. `naming` gives "a sluice of no version
  (revision …)". `a_sluice_of_no_version_uses_a_versioned_host_process_as_it_is`
  walks the four scenarios: it uses the host process as it is, `--stop`
  is refused while the host process goes on, `sluice host` exits 3
  naming the file to remove, and `host/newest` absent or of no version
  starts the host process.

### actions-pool, codebuild-pool

- `init::actions`, `init::codebuild` and `pool::check` take
  `Option<&Version>`. With none, each writes and reads nothing, exits 2
  and says "sluice <command> needs a sluice installed from a release:
  this sluice's package names no version (revision …)". With a version,
  the templates download `releases/download/v<x.y.z>/`.
  `init_actions_pins_the_version_its_package_names`,
  `init_actions_refuses_a_sluice_of_no_version`,
  `init_codebuild_pins_the_version_its_package_names` and
  `pool_setup_refuses_a_sluice_of_no_version` are in
  `crates/sluice/tests/cli.rs`.

### releases (new)

- **sluice is one component of timber's policy.** `.config/timber.toml`
  declares `sluice` with prefix `v`, the three archives packed as
  `file`, `build.outputs` naming `cli:dist-<system>`, and paths that
  match the tasks' inputs. `check-release.sh` (`root:release`) holds
  both. `check-release-cases.sh` plants "A task moon lacks" and "An
  input outside the component".
- **Each archive is built on its own system.** `crates/sluice/dist.sh`
  refuses another host, naming both systems, and packs nothing. It
  builds `--release --locked` for the target, with musl on Linux. It
  fails unless `sluice --version` gives the revision line, and on Linux
  unless both binaries have no `INTERP`. It packs
  `dist/sluice-<system>.tar.gz`. Three `cli:dist-*` tasks in
  `crates/sluice/moon.yml` run it.
- **Main's gate requires the archives, built on the pool.** `main`
  requires `#check-static` and the three dist tasks, with `systems_for`
  `pool-macos-arm64`, `linux-x64` and `linux-arm64`. `[pools.forge]`
  has runners for those. `[signers.sessions]` claims `macos-arm64`
  alone. `bolt/*` requires `#check-static` alone. The case "A dist task
  deneb could take" fails as the scenario says.
- **The pool's run job pushes each archive's cache entry.**
  `.github/workflows/sluice.yml` runs `timber push --left` in
  `$SLUICE_CHECKOUT` after the checks, at
  `github:boomdrivedev/timber/v0.16.0`, the release the `publish` job
  names. The case "Two TIMBER tags that differ" fails a mismatch.
- **A version is accepted on the pool's verdicts of the archives.**
  `[acceptance]` requires a verdict of each dist task by `forge`, whose
  workflow is `sluice.yml@refs/heads/main`, as sluice's
  `[signers.forge]` names it. `main` is `ci.yml`, with provenance and
  promotion alone. The case "Another workflow as the verdicts' signer"
  fails as the scenario says.
- **Main's publish job publishes and follows each landing.** `ci.yml`'s
  `publish` needs `landing`, runs only on a push whose `landing` output
  `tested` is set, and runs `timber publish`, then `timber follow`
  with the version it named. It is the one job with `id-token: write`,
  in group `timber-publish` with `cancel-in-progress: false`. The case
  "A test job given the identity" fails `fast`.
- **The GitHub release follows beta.** `[installations.sluice.github]`
  gives `channel = "beta"`, `runs = { ci = "github-actions" }`, and
  `target.github_release` with credential `sluice-releases` and the
  three archives as assets.

### plugin-board

- `releaseOf` reads a release only from a first line `sluice <x.y.z>`.
  The test "a sluice that names its revision" in
  `plugins/sluice-board/tests/board.test.ts` checks that the revision
  line names no release, with no refusal for the range
  `0.115.0`–`1.0.0`, and that `sluice 0.114.0` is still refused.

### plugin-setup

- `plugins/sluice/skills/setting-up-sluice/SKILL.md` takes the revision
  line as newer than every release and proposes no upgrade for its age.
  Its release install takes the latest release's tag and writes
  `${tag#v}` to `~/.local/bin/sluice.version`. It says that a sluice
  from cargo or the flake alone has no version, which the three pool
  commands refuse.

### release-version (removed)

- Each of the 10 removed requirements has its replacement on this branch
  as its migration says. `set-version.sh` is removed, CI's release jobs
  are replaced by `publish`, and `versioning` and `releases` carry what
  stands.

## Observations

These are outside the change's specs, and none of them holds the archive:

- The setup skill and the pool templates name
  `github.com/agentplot/sluice` for release downloads, while `origin`
  and `.config/timber.toml` name `boomdrivedev/sluice`. This was so on
  the bolt before this change. GitHub redirects a moved repository's
  release URLs.
- The scenario "Not a version" asks that the evaluation name `0.88`. The
  throw names it, but `builtins.tryEval` cannot read a message, so the
  nix test checks only that the evaluation fails.
