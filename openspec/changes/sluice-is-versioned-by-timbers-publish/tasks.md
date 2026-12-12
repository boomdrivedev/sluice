# Tasks

The base is `bolt/sluice-is-released-by-timbers-publish`. A check that
runs through `sluice exec` names that base. The design's decision numbers
are in brackets.

## 1. The binary names its revision and its build

- [x] 1.1 Copy timber's `crates/timber/build.rs` and
  `build/revision.rs` into `crates/sluice/build.rs` and
  `crates/sluice/build/revision.rs`, named for sluice [1]:
  - `SLUICE_REVISION` comes from the variable of that name where it is
    set and not empty. Otherwise it is `revision::head` of the checkout,
    else `unknown`.
  - `SLUICE_BUILD` is `<rustc -V> for <TARGET>`.
  - The script reruns when `SLUICE_REVISION` changes, and when each file
    that `revision::watched` names changes.

  In `crates/sluice/src/lib.rs`:
  - add `REVISION`, `BUILD` and `VERSION_LINE`, which is `revision
    <REVISION>, built by <BUILD>`;
  - give clap `version = VERSION_LINE`;
  - replace `the_version_is_the_workspaces` with
    `the_version_line_names_the_revision_and_the_build`. That test
    asserts that `sluice --version` prints `sluice revision {REVISION},
    built by {BUILD}` and nothing more, that `REVISION` is 40 hex digits
    or `unknown`, and that the line ends ` for ` and the build's target.

  Check: `cargo test -p sluice --lib
  the_version_line_names_the_revision_and_the_build`.
- [x] 1.2 Add the unit test `a_build_names_the_revision_its_checkout_is_at`
  in `crates/sluice/src/lib.rs`, which includes `build/revision.rs` by
  `#[path]`. It works in a scratch repository whose git reads no
  configuration and no credentials of the user (`GIT_CONFIG_GLOBAL` and
  `GIT_CONFIG_SYSTEM` set to `/dev/null`, `GIT_TERMINAL_PROMPT=0`, no
  credential helper). It checks three things:
  - `revision::head` gives commit `C`, and `D` after a commit `D`;
  - `revision::watched` names `HEAD` and the branch's own file;
  - on a detached HEAD, `revision::watched` names `HEAD` alone.

  Check: `cargo test -p sluice --lib
  a_build_names_the_revision_its_checkout_is_at`.

## 2. A running sluice reads its version from its package

- [x] 2.1 Add `crates/sluice/src/version.rs` [2]:
  - `Version` is three release numbers, with `parse`, `Display` and
    `Ord`.
  - `beside(exe: &Path) -> Option<Version>` canonicalizes `exe` and reads
    `sluice.version` in its folder: one line, a trailing newline allowed,
    anything else none.
  - `own()` reads `std::env::current_exe()` through `beside` once per
    process.

  Its unit tests:
  - `a_version_is_read_beside_the_executable_through_links`: a file
    beside a scratch executable, read through a link from another folder;
  - `anything_but_three_release_numbers_is_no_version`: `9.8`,
    `9.8.7.6`, `v9.8.7`, `9.8.7-pre.1`, an empty file and no file are
    each none.

  Check: `cargo test -p sluice --lib version::tests`.
- [x] 2.2 Remove `crate::VERSION` and its comment of
  `a-build-takes-its-version-from-its-tree`. `Host::version()` in
  `crates/sluice/src/exec.rs` gives `Option<&Version>`: on a real host
  `version::own()`, and on the fakes' host the version that
  `tests/support/fake_host.rs` keeps for each thread, `9.8.7` unless a
  test sets another or none. Each test that named `sluice::VERSION`
  names the fakes' version or `VERSION_LINE`. Check:
  `sluice exec bolt/sluice-is-released-by-timbers-publish -- moon run root:lint`.
- [x] 2.3 Telemetry [4]:
  - `service.version` is the host's version, left out where there is
    none.
  - `sluice.revision` and `sluice.build` are given always, in
    `crates/sluice/src/telemetry.rs`'s resource and its logs' resource.
  - `a_failure_s_output_is_sent_under_its_verdict_scrubbed` and
    `telemetry_goes_to_the_tables_collector_as_otlp_over_http` expect
    them.

  Check: `cargo test -p sluice --test telemetry_logs
  a_failure_s_output_is_sent_under_its_verdict_scrubbed`.

## 3. The hello and the host process

- [x] 3.1 `host_process/version.rs`'s `older` compares
  `Option<&Version>` [3]:
  - none is older than every version;
  - two nones are as old as each other;
  - two versions compare by release numbers.

  `versions_compare_as_release_numbers` gains these cases. Check:
  `cargo test -p sluice --lib versions_compare_as_release_numbers`.
- [x] 3.2 Change the hello and `host/version` [3]:
  - `Hello` keeps `hello`, the version or empty, and adds `revision` and
    `build`, each `#[serde(default)]`.
  - `Named`, in `host/version`, adds `revision` and `build` with
    defaults. Its `version` stays a string, empty where there is none.
  - `host/newest` is written by a host process of no version only where
    the record is absent or unreadable.
  - `refused_start`, `refused_hand_over` and the client's reach use the
    new `older`.
  - A refusal of a sluice of no version calls it `a sluice of no
    version (revision <r>)` in place of a version.
  - The resident's start line, `sluice daemon … started`, names the
    version or `no version`, then the revision.
  - A unit test, `a_hello_of_an_earlier_release_still_reads`, reads
    `{"hello":"0.126.0"}` into `Hello`, with empty `revision` and
    `build`.

  Check: `cargo test -p sluice --lib
  a_hello_of_an_earlier_release_still_reads`.
- [x] 3.3 `sluice overview --json` gives `host_process.version`, null
  where it is empty, and `host_process.revision` and
  `host_process.build`. `the_overview_names_the_runs_waiting_and_the_turn`
  expects them. Check: `cargo test -p sluice --test cli
  the_overview_names_the_runs_waiting_and_the_turn`.
- [x] 3.4 Add the end-to-end tests of the hello to
  `crates/sluice/tests/end_to_end/resident.rs`. Each runs a copy of the
  binary through the file's `copied`, with `sluice.version` written
  beside it or not:
  - `a_sluice_reads_its_version_beside_its_executable`: `9.8.7` beside a
    copy, run directly and through a link from another folder, gives
    `host_process.version` `9.8.7`; with no file, or `9.8`, it gives
    null.
  - `the_hello_names_the_version_the_revision_and_the_build`:
    `host_process.revision` and `build` match the copy's `--version`.

  Also make `a_daemon_keeps_running_and_lands_what_it_is_given` expect
  the new start line. Check: `sluice exec
  bolt/sluice-is-released-by-timbers-publish -- cargo test -p sluice
  --features tools --test end_to_end
  the_hello_names_the_version_the_revision_and_the_build`.
- [x] 3.5 Add `a_sluice_of_no_version_uses_a_versioned_host_process_as_it_is`
  to `crates/sluice/tests/end_to_end/resident.rs`. It walks the four
  scenarios of "A sluice of no version counts older than every version":
  - a host process of `9.0.0` answers a copy with no version, which asks
    for nothing;
  - with `host/newest` at `9.0.0` and no host process, the copy starts
    none, exits 3 and names its revision and the file to remove;
  - with `host/newest` absent, the copy starts one;
  - the copy's ask to hand over is refused, naming `9.0.0`.

  Each hand-over test of that file that relied on two equal versions
  writes the versions it needs beside its copies. Check: `sluice exec
  bolt/sluice-is-released-by-timbers-publish -- cargo test -p sluice
  --features tools --test end_to_end
  a_sluice_of_no_version_uses_a_versioned_host_process_as_it_is`.
- [x] 3.6 Change the site's pages:
  - `site/src/content/docs/reference/commands.md`: what `--version`
    prints; where a sluice finds its version; `sluice hand-over` and the
    start refusal for a sluice of no version.
  - `site/src/content/docs/reference/state.md`: `host/version`'s
    revision and build, and `host/newest` naming no version.

  Each warning of Vale is cleared. Check: `devenv shell -- prose`, which
  runs Vale over the site's pages and is run by hand, since no task
  reads Markdown (`no-task-reads-markdown`), then `sluice exec
  bolt/sluice-is-released-by-timbers-publish -- moon run root:format`.

## 4. The pools need a version

- [x] 4.1 `sluice init actions` takes the host's version [10]:
  - Its workflows render with that version.
  - With none, it writes nothing and exits 2, saying `sluice init
    actions needs a sluice installed from a release: this sluice's
    package names no version (revision <r>)`.
  - Add `init_actions_pins_the_version_its_package_names` and
    `init_actions_refuses_a_sluice_of_no_version` to
    `crates/sluice/tests/cli.rs`.
  - `init_actions_writes_both_workflows_and_the_pool` and
    `init_actions_keeps_the_repositorys_own_steps` render with the fakes'
    version.

  Check: `cargo test -p sluice --test cli
  init_actions_refuses_a_sluice_of_no_version`.
- [x] 4.2 `sluice init codebuild` and `sluice pool check` take the host's
  version in place of `crate::VERSION` [10]:
  - With none, each writes and reads nothing of the pool, exits 2, and
    gives the same words, naming its own command.
  - Add `init_codebuild_pins_the_version_its_package_names` and
    `pool_setup_refuses_a_sluice_of_no_version` to
    `crates/sluice/tests/cli.rs`.
  - `init_codebuild_writes_the_stack` and the `pool_check_*` tests use
    the fakes' version.

  Check: `cargo test -p sluice --test cli
  pool_setup_refuses_a_sluice_of_no_version`.
- [x] 4.3 Make the site's pages on `sluice init actions`, `sluice init
  codebuild` and `sluice pool check` say that each needs a sluice
  installed from a release, and what it says without one. Each warning
  of Vale is cleared. Check: `devenv shell -- prose` by hand, then
  `sluice exec bolt/sluice-is-released-by-timbers-publish -- moon run
  root:format`.

## 5. No file of the tree carries a version, and CI makes none

- [x] 5.1 Remove the versions from the manifests [6, 7]:
  - `version` from `Cargo.toml`'s `[workspace.package]`, with its
    comment;
  - `version.workspace = true` from each `crates/*/Cargo.toml`;
  - `"version"` from `plugins/sluice/.claude-plugin/plugin.json` and
    `plugins/sluice-board/.claude-plugin/plugin.json`.

  `plugins/herdr/herdr-plugin.toml` gives `version = "unversioned"`, with
  a comment that says why herdr needs the key and who writes the version.
  `Cargo.lock` stays as cargo writes it. Check: `cargo metadata
  --format-version 1 --no-deps --locked` exits 0, and
  `sluice exec bolt/sluice-is-released-by-timbers-publish -- moon run
  plugin-herdr:manifest` passes.
- [x] 5.2 Write `check-versions.sh [<root>]` again as decision 8 has it.
  It fails, one line `versions: <file>: <what>` per finding, on:
  - a version in `Cargo.toml` or a crate's manifest;
  - a version in a plugin's `plugin.json` or a marketplace entry;
  - a herdr manifest that does not give `unversioned`;
  - a `cliff.toml` `[changelog]` that names an `output`;
  - a workflow line that runs `git tag`, pushes `refs/tags/`, runs
    `gh release` or names `set-version`.

  Rewrite `root:versions`' comment and inputs in `moon.yml`. Check:
  `sluice exec bolt/sluice-is-released-by-timbers-publish -- moon run
  root:versions`.
- [x] 5.3 Add `check-versions-cases.sh`, after `check-changes-cases.sh`.
  It plants each break of 5.2 in a scratch copy of the files that the
  check reads, and checks the exit and the line for each:
  - a plugin manifest's `0.1.0`;
  - a crate's `version = "0.0.0"`;
  - a herdr manifest's `0.0.0`;
  - `output = "CHANGELOG.md"`;
  - a job that runs `git tag "$TAG"`.

  It also checks that the tree's own files pass. Add the task
  `root:versions-cases`, `check-fast`, whose inputs are the two scripts
  and `devenv.nix`/`devenv.lock`. Check: `sluice exec
  bolt/sluice-is-released-by-timbers-publish -- moon run
  root:versions-cases`.
- [x] 5.4 Change `.github/workflows/ci.yml` [9]:
  - Remove the `version`, `binaries` and `release` jobs and the
    workflow-wide `concurrency` block.
  - Rewrite the header comment, and `conventional`'s comment, which
    keeps its range from the newest `v*` tag by version.
  - Delete `set-version.sh`, `next-version.sh` and
    `check-next-version.sh`, and the task `root:next-version` from
    `moon.yml`.
  - Delete `check-release.sh`'s checks of the removed jobs. Task 9.3
    writes the script again, and `root:release` fails until then.

  Check: `sluice exec bolt/sluice-is-released-by-timbers-publish -- moon
  run root:format`, whose actionlint reads the workflow, and
  `root:versions`.
- [x] 5.5 Rewrite comments, keeping their settings [9]:
  - `cliff.toml`'s head: timber's publish reads it, it names no output,
    and sluice takes no release commit;
  - `devenv.nix`'s `release-preview` and the commit hook's comment.

  Then make `README.md` say the same:
  - its flake-input section: a build names its revision, and
    `withVersion` gives a version's package;
  - its development section: timber's publish names, tags and releases
    each version.

  Check: `sluice exec bolt/sluice-is-released-by-timbers-publish -- moon
  run root:format`.

## 6. The flake

- [x] 6.1 Change `flake.nix` [5]:
  - The package takes `name = "sluice"` in place of `pname` and
    `version`.
  - It sets `env.SLUICE_REVISION = self.rev or self.dirtyRev or
    "unknown"`.
  - It drops the workspace version read.
  - Add `passthru.withVersion`, which throws naming a version that is
    not three release numbers. It copies the package with `cp -R`, makes
    `bin` writable, writes the version to `bin/sluice.version`, and is
    `pname = "sluice"` at that version with the package's `meta`.
  - Rewrite the head comment.

  Check: `sluice exec bolt/sluice-is-released-by-timbers-publish -- moon
  run nix:typecheck`.
- [x] 6.2 Write `nix/tests/version.nix` again with two cases:
  - "The package names no version": no `version` attribute;
    `SLUICE_REVISION` is the flake's revision; no `SLUICE_VERSION`.
  - "withVersion writes the version beside the binaries": `version` is
    `98.76.54`, the builder's script copies the package and writes
    `98.76.54` to `bin/sluice.version`, and `builtins.tryEval` of
    `withVersion "0.88"` fails.

  Rewrite `nix/check.sh` where it exports `SLUICE_VERSION` for the old
  case, and the comments of `nix/moon.yml` that name the workspace's
  version. Check: `sluice exec bolt/sluice-is-released-by-timbers-publish
  -- moon run nix:test`.
- [x] 6.3 Build the package and its versioned copy on this host:
  - `nix build .#default` gives a `bin/sluice` whose `--version` names
    the flake's revision.
  - `nix build --impure --expr
    '(builtins.getFlake (toString ./.)).packages.${builtins.currentSystem}.default.withVersion
    "98.76.54"'` gives `bin/sluice.version` holding `98.76.54`, and a
    `bin/sluice` with the same bytes as the package's.

  Check: `sluice exec bolt/sluice-is-released-by-timbers-publish -- moon
  run nix:build` for the first. The second is run by hand, since it
  needs the nix daemon and the network, as `nix:build` does.

## 7. The archives

- [x] 7.1 Make the musl builds possible on Linux [14]:
  - `rust-toolchain.toml` lists the targets `x86_64-unknown-linux-musl`
    and `aarch64-unknown-linux-musl`, and `check-toolchain.sh` holds the
    list.
  - On Linux, `devenv.nix` gives the musl C compiler of the host's
    architecture, and the variables that cargo and the `cc` crate read
    for that target's compiler and linker. It gives nothing new on macOS.

  Check: `sluice exec bolt/sluice-is-released-by-timbers-publish -- moon
  run root:toolchain`.
- [x] 7.2 Add `crates/sluice/dist.sh <system>` and the three tasks
  `cli:dist-aarch64-darwin`, `cli:dist-x86_64-linux` and
  `cli:dist-aarch64-linux` to `crates/sluice/moon.yml` [14]:
  - Each is tagged `check-binary`, and its one output is
    `dist/sluice-<system>.tar.gz`.
  - Each task's inputs are the paths of decision 14.
  - The script refuses another system, naming both. It builds into
    `target/dist`, checks the revision line and, on Linux, that both
    binaries are static, and then packs `sluice` and `wt-submit`.
  - `crates/sluice/tests/gate_targets.rs` holds the tasks to their
    folder.

  Check: `cargo test -p sluice --test gate_targets`, and `sluice exec
  bolt/sluice-is-released-by-timbers-publish -- moon run
  cli:dist-x86_64-linux` on deneb exits non-zero, naming
  `x86_64-linux` and `aarch64-darwin` and packing nothing. A build is
  not run on deneb, whose processor the user keeps free (decision 13).
  The builds' first run is on the pool.

## 8. sluice's own pool and main's gate

- [x] 8.1 Change `.config/sluice.toml` [15]:
  - Add `[systems]`, `[signers.sessions] systems = ["macos-arm64"]`,
    `[signers.forge]` and `[pools.forge]` as decision 15 has them.
  - `main` requires `#check-static` and the three dist tasks, with
    `systems = ["macos-arm64"]`, `systems_for` naming each dist task's
    system, and `trust = ["sessions", "forge"]`.
  - `bolt/*` stays as it is.
  - Rewrite the comment that cites 2026-12-03, to say that the slow
    tests stay out of every gate, and that main's gate runs the binary
    tier
    (`a-bolts-gate-runs-the-unit-and-seam-tiers-and-mains-gate-adds-the-binary-tier@fe209f764601`).
  - `sluices_own_policy_reads` in `crates/sluice-core/src/policy.rs`
    asserts each of these.

  Check: `cargo test -p sluice-core --lib sluices_own_policy_reads`.
- [x] 8.2 Write `.github/workflows/sluice.yml` and `sluice-pr.yml`:
  - Run `sluice init actions` from the released sluice installed on
    this host, which has a version.
  - Add one of the repository's own steps to `sluice.yml`'s run job,
    between its `# sluice:` lines: install Nix where the job has none,
    write timber's bindings with `[store] registry` from
    `vars.TIMBER_REGISTRY`, give the registry `GITHUB_TOKEN`, and run
    `nix run "$TIMBER" -- push --left --json` in `$SLUICE_CHECKOUT`
    [16].
  - `TIMBER` is the job's env, `github:boomdrivedev/timber/<tag>`, the
    newest timber release that has `push --left`, `publish`, `follow`
    and the workflow identity.
  - Grant the run job `packages: write` as the repository's own.

  Check: `sluice exec bolt/sluice-is-released-by-timbers-publish -- moon
  run root:format`, whose actionlint reads both workflows.

## 9. timber's policy and the publish job

- [x] 9.1 Write `.config/timber.toml` as decision 20 has it:
  - the component `sluice`, its outputs, paths, prefix and projections;
  - each output's task;
  - the signers `forge` and `main`;
  - `[acceptance]`;
  - `[installations.sluice.github]`.

  Each table has a comment that says why, as boomdrive-cloud's does.
  Check: `sluice exec bolt/sluice-is-released-by-timbers-publish -- moon
  run root:format`, whose taplo reads the file. Task 9.3's
  `root:release` holds the file's content. `timber policy` reads only a
  landed revision, so it cannot read the file in a place.
- [x] 9.2 Add `ci.yml`'s job `publish` [17]:
  - It needs `landing`, and runs where `needs.landing.outputs.tested`
    is not empty on a push to `main`.
  - It is granted `contents: write` and `id-token: write`.
  - It is in `concurrency: { group: timber-publish, cancel-in-progress:
    false }`.
  - It checks out the whole history with its tags, installs Nix, and
    writes timber's bindings: the registry, the drive from
    `vars.TIMBER_DRIVE`, and `[signing] workflow = "github-actions"`.
  - It runs `nix run "$TIMBER" -- publish "$GITHUB_SHA" --json`, reads
    the version it named, and runs `nix run "$TIMBER" -- follow
    <version>`.
  - `TIMBER` names the tag that `sluice.yml` names.
  - No other job is granted `id-token`.
  - Rewrite the header comment to say how a landing is released.

  Check: `sluice exec bolt/sluice-is-released-by-timbers-publish -- moon
  run root:format`.
- [x] 9.3 Write `check-release.sh` again as decision 19 has it. It holds
  the tree to each requirement of `releases` and fails one line
  `release: <what>` per finding:
  - the component's outputs, tasks and paths against `cli`'s tasks;
  - main's and the bolts' gates, the systems, the signers and the pool;
  - the run job's own step and its `TIMBER`;
  - the acceptance and the signers of timber's policy against sluice's;
  - the `publish` job, its trigger, its group, its identity and its
    `TIMBER`;
  - the installation.

  Rewrite `root:release`'s comment and inputs in `moon.yml`. Check:
  `sluice exec bolt/sluice-is-released-by-timbers-publish -- moon run
  root:release`.
- [x] 9.4 Add `check-release-cases.sh`, after `check-changes-cases.sh`.
  It plants each break of the scenarios of `releases` in a scratch copy
  of the files that the check reads, and checks the exit and the line
  for each:
  - "a task moon lacks";
  - an input outside the component;
  - a dist task that deneb could take;
  - another workflow as the verdicts' signer;
  - a test job given the identity;
  - two `TIMBER` tags that differ.

  It also checks that the tree's own files pass. Add the task
  `root:release-cases`, `check-fast`. Check: `sluice exec
  bolt/sluice-is-released-by-timbers-publish -- moon run
  root:release-cases`.
- [x] 9.5 Change the site's pages so that they say how sluice is
  released:
  - `site/src/content/docs/reference/configuration.md`'s example of two
    names for one system, used to keep a run off a host;
  - the README's development section: main's gate builds the archives
    on the pool, and timber's publish releases each landing.

  Each warning of Vale is cleared. Check: `devenv shell -- prose` by
  hand, then `sluice exec bolt/sluice-is-released-by-timbers-publish --
  moon run root:format`.

## 10. The plugins

- [x] 10.1 In `plugins/sluice-board/hooks/board.ts`, make `releaseOf`
  read a release only where the first line is `sluice <x.y.z>`. Add the
  test "a sluice that names its revision" to
  `plugins/sluice-board/tests/board.test.ts`: `unsupported` of `sluice
  revision 8d41b7c, built by rustc 1.99.1 (2026-11-01) for
  aarch64-apple-darwin` with the range `0.115.0`–`1.0.0` is null.
  `sluice 0.114.0` is still refused. Check: `sluice exec
  bolt/sluice-is-released-by-timbers-publish -- moon run
  plugin-board:test`.
- [x] 10.2 Change `plugins/sluice/skills/setting-up-sluice/SKILL.md` [11]:
  - A `--version` that names a revision is a sluice newer than 0.12.
  - The archive install finds the latest release's tag, downloads that
    tag's archive, and writes its version to `~/.local/bin/sluice.version`.
  - The nix and cargo rows give a sluice of no version, which `sluice
    init actions`, `sluice init codebuild` and `sluice pool check`
    refuse.

  Check: `sluice exec bolt/sluice-is-released-by-timbers-publish -- moon
  run plugin-sluice:validate`, which reads the plugin as Claude Code does. Its
  words are read by hand, since no task reads Markdown
  (`no-task-reads-markdown`).
- [x] 10.3 `claude plugin validate --strict` warns of a plugin manifest
  that names no version, which 5.1 leaves out. Add `plugins/validate.sh
  <dir>`, which runs it through `plugins/claude.sh` and takes that
  warning alone, and any other warning or error fails as `--strict`
  fails it. `plugin-sluice:validate`, `plugin-board:validate` and
  `plugins/check-marketplace.sh` run it. Check: `sluice exec
  bolt/sluice-is-released-by-timbers-publish -- moon run
  plugin-board:validate root:marketplace`.

## 11. The decisions

- [ ] 11.1 Propose to Boom, with the `boom:proposing-claims` skill, the
  decisions this change makes beyond the ruling that it cites. Each
  names this change's design as its provenance and the path not taken:
  - sluice's version line is timber's form [1];
  - a running sluice reads `sluice.version` beside its executable,
    resolved through links, and the flake's `withVersion` writes it [2, 5];
  - the herdr manifest gives `unversioned` [6];
  - `Cargo.lock`'s `0.0.0` is cargo's record and carries no version [7];
  - a second system name, `pool-macos-arm64`, keeps the macOS archive's
    run off deneb [15];
  - timber runs in CI from the tag that the workflows name, not from
    the devenv shell [16];
  - the component's paths are the dist tasks' inputs, plugins and flake
    among them [14];
  - the `publish` jobs share one group, and a pending one that GitHub
    replaces is published within the next version [17];
  - the plugins' strict validation takes a manifest's missing version,
    and no other warning (10.3).

  Check: `boom search --proposed` lists each proposal under sluice.
