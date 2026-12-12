# Design

## Context

See proposal.md for why. Today `crate::VERSION` is `CARGO_PKG_VERSION`,
the workspace's `0.0.0` on `main`. Several parts read it:

- clap's `--version` reads it.
- A command says it in its hello: `Hello { hello }` in
  `crates/sluice/src/host_process/protocol.rs`.
- The host process records it in `host/version` (`Named`) and
  `host/newest` (`Newest`). It compares versions as release numbers in
  `host_process/version.rs`.
- Telemetry gives it as `service.version`.
- `sluice init actions`, `sluice init codebuild` and `sluice pool check`
  write it as `{{version}}` into the pools' download URL.
- The board parses `sluice --version` with `/(\d+)\.(\d+)\.(\d+)/`.
- The setup skill reads `sluice --version`.

The flake reads the workspace version from `Cargo.toml`. CI's `version`,
`binaries` and `release` jobs reckon the next version, write it with
`set-version.sh`, tag a commit off `main` and publish a GitHub release.

The claims that bind this change:

- `no-file-of-a-tree-carries-a-version@05cb6ae7f0ac`
- `a-versions-tag-names-the-commit-that-main-landed@ade12a012b73`
- `a-build-names-its-revision-and-takes-nothing-from-outside-its-tree@07614aabced1`
- `a-version-is-timbers-name-for-a-landing-and-beta-and-stable-share-it@d130dd4a3ec3`
- `a-release-commit-is-an-option-that-writes-only-git-cliffs-outputs@f9ee780abce3`
- `a-newer-command-replaces-an-older-host-process@0bd99319aba5`
- `an-older-client-never-ends-a-newer-resident@354bd512a4c9`
- `a-bolts-gate-runs-the-unit-and-seam-tiers-and-mains-gate-adds-the-binary-tier@fe209f764601`
- `a-publish-with-verdicts-asks-the-build-seam-for-nothing@46d5e8f58815`
- `mains-ci-job-runs-timber-follow-after-its-publish@5271b38ab406`
- `beta-takes-each-landing-and-stable-waits-where-others-take-it@aafdb71b8de2`

This change makes `a-tool-reads-its-version-from-the-package-that-installed-it@41afd6e985c5`
hold for sluice. That is the design agent's ruling of 2026-12-12 on this
change's question. It binds boom, flume, sluice and weir, and it is
proposed: it waits for the person's accept.

## Goals / Non-Goals

**Goals:**

- No file of sluice's tree carries a version. The binary names its
  revision and its build.
- A running sluice gets its version from the package that installed it.
  Only a published release hands over the host process.
- The pools keep pinning the release of the sluice that wrote them.
- Only timber's publish names, tags and releases a version. It takes the
  archives that main's gate built on sluice's pool, with no build of its
  own.
- The release's pattern is one that boom's, flume's and weir's changes of
  this name follow for their binaries.

**Non-Goals:**

- `stable`'s policy. It stays as timber gives it, until a change has
  `stable` require the verdict of sluice's slower suite
  (`beta-takes-each-landing-and-stable-waits-where-others-take-it@aafdb71b8de2`).
- The job that applies the GitHub release. timber's setup writes it,
  with `boomdrivedev/timber-action`
  (`timber-runs-in-a-ci-job-by-its-own-action@0c68e560ce61`), and neither
  is built yet.
- What runs sluice's pool under the open executor and equips its
  toolchain (`a-pools-runner-holds-the-sandbox-as-the-runs-own-machine@54ff29c383d8`).
  This change names that work as a prerequisite and does not build it.
- The Boomdrive set's use of `withVersion`, and its write of the version
  into the herdr manifest it copies. Both are the set's own change.
- Moving sluice's version comparison into weir-resident.

## Decisions

### 1. The version line is timber's

`sluice --version` prints `sluice revision <revision>, built by
<rustc -V> for <target>`. This is the form that timber's own binary
prints (`timbers-binary-names-its-revision-and-its-build@0961172594e9`,
timber's `VERSION_LINE`). sluice copies timber's `crates/timber/build.rs`
and `build/revision.rs`:

- A new `crates/sluice/build.rs` sets `SLUICE_REVISION` from the
  variable of that name where the flake gives one. Otherwise it reads
  `git rev-parse HEAD` in the checkout. It reruns when HEAD, or the
  branch that HEAD names, moves.
- It sets `SLUICE_BUILD` to `<rustc -V> for <TARGET>`.
- `crate::REVISION`, `crate::BUILD` and `crate::VERSION_LINE` replace
  `crate::VERSION`.

timber owns the form, and sluice cites it, so the family's binaries read
alike.

- Not taken: the shorter `sluice 8d41b7c (rustc 1.91.0,
  aarch64-apple-darwin)` shown as an example in
  `a-version-is-timbers-name-for-a-landing-and-beta-and-stable-share-it`.
  timber built the longer form first, and two forms in one family would
  differ for no reason.
- Not taken: printing the package's version in `--version`. The rule
  lists "a binary that prints a version" as a break.

### 2. A running sluice reads `sluice.version` beside its executable

A new module, `crates/sluice/src/version.rs`, reads the version once per
process. It reads the file `sluice.version` in the folder of
`std::env::current_exe()`, resolved through every link with
`std::fs::canonicalize`. The file is one line of three release numbers,
and a trailing newline is allowed. Anything else, or no file, is no
version: `Option<Version>` is `None`. Both binaries, `sluice` and
`wt-submit`, read the same file, because one package installs both.

Commands get the version through the host seam. `Host::version()`,
which `exec.rs` already declares, becomes `Option<&Version>`. On a real
host it gives `version::own()`. On the fakes' host it gives the version
that `tests/support/fake_host.rs` keeps for each thread. So a test that
runs a command in its own process sets a version without a file. A test
that starts the binary copies it into a folder with `sluice.version`
beside it, as `copied` in `tests/end_to_end/resident.rs` already copies
the binary.

- **The flake** writes the file through `withVersion` (decision 5).
- **The setup skill's release install** writes the version of the tag it
  downloads. That makes it "the package that installed the binary" for a
  sluice installed from an archive.
- **A pool's job** pins its version in the workflow and needs none
  beside the binary.

timber's file projection packs an archive's bytes unchanged ("The version
is never in the bytes", timber's `file-projection`). So a GitHub release
archive holds no version file. Its installer writes one.

- Not taken: `../share/sluice/version`. An archive that is unpacked flat
  into `~/.local/bin`, as the skill and the pools unpack it, has no
  `share/`.
- Not taken: a variable of the environment. Any caller could set one,
  and the ruling names the package.
- Not taken: the store path's name. Only a nix install has one.

For the family: boom, flume and weir take the same ruling. Each reads
`<tool>.version` beside its binary in this form, so the set writes one
kind of file for every tool.

### 3. No version counts older than every version

`host_process/version.rs` compares `Option<Version>`:

- `None` is older than every `Some`.
- Two `None`s are as old as each other.
- Two `Some`s compare by their release numbers, as before.

From this rule, without other changes:

- A sluice of no version never asks for a hand-over or an end, because
  it is never newer.
- It uses the host process that answers as it is.
- It is refused a start where `host/newest` names a version.
- The host process refuses its ask, because the version it names is
  older.

A host process of no version writes `host/newest` naming no version, and
only where the record is absent or unreadable. Any versioned host process
raises it.

**The hello** keeps `hello` as the version string, empty where there is
none. It adds `revision` and `build`, each `#[serde(default)]`.

- A new host process reads an older command's hello as before.
- A host process of a release before this change reads `hello` from a
  new command as it reads any version.
- An empty `hello` is no version to that host process. Its old rule
  calls no version "never older". That does no harm: a new command of no
  version asks it for nothing.

`Named`, in `host/version`, adds `revision` and `build` with defaults.
Its `version` stays a string, empty where there is none, so older
commands still read the file. The overview gives `version` as null where
the string is empty.

The ruling gives this rule
(`a-tool-reads-its-version-from-the-package-that-installed-it@41afd6e985c5`).
weir's proposed
`weir-resident-keeps-a-residents-version-and-its-run-in-the-tools-state-folder@d94c1eeb8724`
says that no version is "not older and not newer than any version". The
two disagree on this point, and the design agent's ruling is the newer
of them. When sluice's socket code moves to weir-resident, weir's rule
must say what the ruling says first.

### 4. Telemetry

- `service.version` is the package's version, left out where there is
  none.
- `sluice.revision` and `sluice.build` are always given, so each trace
  names what ran.
- Not taken: the revision in `service.version`. That field would then
  hold two kinds of value.

### 5. The flake

`packages.<system>.default` changes in three ways:

- It takes `name = "sluice"` in place of `pname` and `version`, because
  mkDerivation needs a version beside a `pname`. So it gives no
  `version`.
- It sets `env.SLUICE_REVISION = self.rev or self.dirtyRev or "unknown"`.
- It drops the read of `Cargo.toml`'s workspace version.

`passthru.withVersion = v: …` makes a package with
`pname = "sluice"` and `version = v`:

- It checks `v` against `^[0-9]+\.[0-9]+\.[0-9]+$` and throws, naming
  `v`, where it does not match.
- It copies the default package whole, with `cp -R`. The binaries are
  copied, not linked. On Linux, `current_exe` resolves
  `/proc/self/exe`, and on macOS sluice canonicalizes, so a link would
  resolve into the unversioned package and miss the file.
- It writes `v` to `bin/sluice.version`.
- It compiles nothing.

`nix/tests/version.nix` gives these cases:

- "The package names no version": no `version`, `SLUICE_REVISION` given,
  no `SLUICE_VERSION`.
- "withVersion writes the version beside the binaries": the version, the
  builder's text and a `tryEval` refusal of `0.88`.

The modules take `services.sluice.package` as they are given it. The
Boomdrive set gives `withVersion` with its pin's version.

- Not taken: building again with the version, through `override`. That
  compiles each version again, and it hands the build a version, which
  breaks `a-build-names-its-revision-and-takes-nothing-from-outside-its-tree`.
- Not taken: a wrapper script that exports the version. That is a
  version taken from the environment.

### 6. The herdr manifest gives `unversioned`

herdr 0.9.5 refuses a manifest with no `version`. Its `manifest.rs`
requires a non-empty value and reads no form. So
`plugins/herdr/herdr-plugin.toml` gives `version = "unversioned"`, a word
that names no version. Whoever installs the plugin from a version writes
that version into its copy.

- Not taken: leaving the field out. herdr would refuse
  `herdr plugin install agentplot/sluice/plugins/herdr`, which the README
  and the setup skill give.
- Not taken: keeping `0.0.0`. The rule lists `0.0.0` in a tracked file as
  a break.

The watch's lease (`bin/watch.sh`) reads the manifest's version beside
the plugin's folder. With `unversioned`, the folder alone tells two
installs apart, as it did with `0.0.0` on `main`.

### 7. Cargo.lock

With no version in `Cargo.toml`, cargo writes `version = "0.0.0"` in
`Cargo.lock` for each of sluice's crates. That is cargo's default for a
package whose manifest gives none, since Rust 1.75. That line is cargo's
record. No one sets it, and it names no release. This is how this change
reads `no-file-of-a-tree-carries-a-version`: a manifest leaves its
version out where its ecosystem allows it, and the lock is cargo's own.
`root:versions` does not read `Cargo.lock`.

- Not taken: untracking `Cargo.lock`. `--locked` builds and the flake's
  `cargoLock` need it.

### 8. root:versions checks the tree, and its cases check it

`check-versions.sh [<root>]` reads the tree at `<root>`, the repository
by default. It fails, one line per finding, naming the file:

- a `version` in `Cargo.toml`'s `[workspace.package]` or in a crate's
  `[package]`;
- a `version` in a plugin's `plugin.json` or in a marketplace entry;
- a herdr manifest whose `version` is not `unversioned`;
- a `cliff.toml` `[changelog]` that names an `output`;
- a workflow line that runs `git tag`, pushes `refs/tags/`, runs
  `gh release` or names `set-version`.

`check-versions-cases.sh` plants each break in a scratch copy and checks
the exit and the words. It follows `check-changes-cases.sh`. The two
moon tasks are `root:versions` and `root:versions-cases`, both
`check-fast`. The task `root:next-version` goes, with its scripts and
`set-version.sh`. `root:release` stays, and checks the release's wiring
(decision 19).

### 9. CI and git-cliff

- `.github/workflows/ci.yml` loses the `version`, `binaries` and
  `release` jobs. It also loses its workflow-wide `release` concurrency
  group, which only serialized the reckoning of versions. The jobs
  `landing`, `build`, `fast`, `linux` and `conventional` stay. The job
  `publish` is new (decision 17).
- `conventional` still checks the commits since the newest `v*` tag by
  version. Each such tag now names a commit on `main`'s history.
- `cliff.toml` stays as timber's publish reads it, with its comment
  rewritten and no `output`, so sluice takes no release commit
  (`a-release-commit-is-an-option-that-writes-only-git-cliffs-outputs`).
- `release-preview` stays. It shows what git-cliff would name next under
  `cliff.toml`.

### 10. The pools need a version

- `init::actions` and `init::codebuild` take the host's version.
- `pool::check` takes it too, where today it reads `crate::VERSION`.
- With `None`, each writes and reads nothing and returns exit 2 with
  `sluice <command> needs a sluice installed from a release: this
  sluice's package names no version (revision <r>)`.
- The templates keep `{{version}}`.

The tests in `tests/cli.rs` set the fakes' version (decision 2). The
template functions keep taking the version as an argument.

### 11. The plugins

- **The board:** `releaseOf` reads a release only from a first line that
  is `sluice <x.y.z>`. A line naming a revision gives `null`, and
  `unsupported` already runs on `null`.
- **The setup skill:** it reads a revision line as a sluice newer than
  0.12. It installs an archive from a named tag and writes
  `sluice.version`. It says that a sluice from the flake alone, or from
  cargo, has no version.

### 12. release-version is retired, and versioning is new

A delta cannot rewrite a spec's Purpose. `release-version`'s Purpose
describes the release that sluice's own CI made. So the change retires
the capability (`retire_capabilities: true`). It adds `versioning` and
`releases`, whose Purposes say what holds now.

### 13. The release's pattern: main's gate builds the binaries on the pool

This is the design agent's ruling of 2026-12-12, and it departs from no
claim:

- **The build is the binary tier.** Main's gate runs the binary tier for
  each candidate it lands
  (`a-bolts-gate-runs-the-unit-and-seam-tiers-and-mains-gate-adds-the-binary-tier@fe209f764601`).
  A release build is that tier, not a slow test. The cloud already does
  the same (`mains-gate-builds-and-runs-the-control-planes-archive@a7dfa4ae103b`).
- **The gate's verdicts name the builds.** A publish takes each archive
  from the cache entry that a passing verdict of the landing names
  (`a-publish-with-verdicts-asks-the-build-seam-for-nothing@46d5e8f58815`),
  so the landing's verdicts name the build of each archive.
- **All three build on sluice's Actions pool**, on GitHub's runners, the
  macOS archive on the pool's macOS runner. deneb's processor is
  saturated, and `boomdrivedev/sluice` is public, so the runners cost
  nothing.
- **Each tool follows this pattern.** boom, flume and weir each release
  binaries, and their changes of this name follow it: main's gate builds
  each system's archive on the pool, the pool's run job pushes the cache
  entry, and CI's `publish` job publishes and follows.

`.config/sluice.toml`'s comment that cites the ruling of 2026-12-03 for
"no cargo build in any gate" reads that ruling wider than
`fe209f764601`. It is rewritten to say that the slow tests stay out of
every gate, and that main's gate runs the binary tier.

### 14. The dist tasks

Each of `cli:dist-aarch64-darwin`, `cli:dist-x86_64-linux` and
`cli:dist-aarch64-linux` runs one script, `crates/sluice/dist.sh
<system>`. The targets are `aarch64-apple-darwin`,
`x86_64-unknown-linux-musl` and `aarch64-unknown-linux-musl`. The
script:

1. refuses, naming both systems, where the host's operating system and
   architecture are not the task's;
2. builds with `CARGO_TARGET_DIR=target/dist`, `cargo build --release
   --locked -p sluice --target <target>`, in a folder of its own, as
   `tests/gate_targets.rs` holds each binary's task to;
3. fails unless the built `sluice --version` starts `sluice revision `;
4. on Linux, fails unless both binaries are static;
5. packs `sluice` and `wt-submit` into
   `crates/sluice/dist/sluice-<system>.tar.gz`, the task's one output.

Each task is tagged `check-binary`. Its inputs are everything a version
of sluice is made from:

- the crates, `schema/**`, `Cargo.toml`, `Cargo.lock`,
  `rust-toolchain.toml`, `.prototools`, `devenv.nix` and `devenv.lock`;
- the plugins, `.claude-plugin/**`, `flake.nix`, `flake.lock` and
  `nix/**`, because the set takes the plugins and the flake at the
  version's tag (`plugins-come-from-the-tools-flake`);
- the script.

The component's paths are those same inputs. So each landing that
changes a version builds the archives again and has their verdicts, and
no other landing makes a version.

- Not taken: paths of the crates alone. A change to a plugin would then
  make no version, and the set would never take it.

For musl, `rust-toolchain.toml` lists the two targets. On Linux,
`devenv.nix` gives the musl C compiler of the host's architecture and
the linker settings that cargo reads for that target. The C code that
LiveStore's crates build is the reason.

### 15. sluice's own policy

`.config/sluice.toml` gains these entries:

- `[systems]`: `macos-arm64`, `pool-macos-arm64`, `linux-x64` and
  `linux-arm64`. The two macOS names are of one operating system and one
  architecture.
- `[signers.sessions]` claims `systems = ["macos-arm64"]` alone.
- `[signers.forge]`: `github = { workflow = ".github/workflows/sluice.yml",
  ref = "refs/heads/main" }`.
- `[pools.forge]`, with runners `pool-macos-arm64 = "macos-15"`,
  `linux-x64 = "ubuntu-24.04"` and `linux-arm64 = "ubuntu-24.04-arm"`.

`main` changes:

- It requires `#check-static` and the three dist tasks by name.
- `systems = ["macos-arm64"]`, so `#check-static` stays on deneb, and
  joins no pool's run.
- `systems_for` names each dist task's system.
- `trust` adds `forge`.

`bolt/*` does not change.

A run of `pool-macos-arm64` goes to the pool because only a signer that
claims that name takes it (check-systems, "A run is taken only on its
system"). deneb's signer does not claim it. So
`a-pool-gets-a-run-only-when-no-live-host-has-room` gives it to the pool
even while deneb has room.

- Not taken: one name, `macos-arm64`, for the macOS archive. deneb would
  take that run whenever it had room.

The pool's workflows, `sluice.yml` and `sluice-pr.yml`, are the ones
that `sluice init actions` writes, run from a released sluice. The run
job's own step (decision 16) is the one line this change adds.

### 16. The pool's run job pushes the cache entries

The run job's own step, after the checks, runs `timber push --left` in
`$SLUICE_CHECKOUT` (timber's cache-push: "A check job's push replays on
a fresh host after the landing").

- It runs timber with `nix run` from `github:boomdrivedev/timber/<tag>`,
  the same tag the `publish` job names.
- It writes timber's bindings file with `[store] registry` from the
  repository's variable `TIMBER_REGISTRY`, which ops sets at
  registration.
- It gives the registry the job's `GITHUB_TOKEN` through the run job's
  `packages: write`. That permission is the repository's own, which
  `sluice init actions` keeps (repository-steps).

Ops' values stay out of the tree.

- Not taken: pinning timber in `devenv.nix`. Every place's shell on deneb
  would then build timber.
- Not taken: the sign job pushes. It runs none of the combination's code,
  and the ruling puts the push in the repository's own step.

### 17. Main's publish job

`ci.yml`'s new job `publish`:

- needs `landing`, and runs only on a push to `main` whose head carries
  a `Sluice-Tested` trailer;
- is granted `contents: write`, for timber's tag, and `id-token: write`.
  No other job has `id-token`;
- belongs to `concurrency: { group: timber-publish, cancel-in-progress:
  false }`;
- checks out the whole history and its tags, installs Nix, and writes
  timber's bindings: the registry, and the drive from the variable
  `TIMBER_DRIVE`, which ops sets at registration;
- signs as `[signing] workflow = "github-actions"`
  (`timber-signs-in-a-ci-job-by-its-workflow-identity`);
- runs `timber publish "$GITHUB_SHA" --json`, reads the version it named,
  and runs `timber follow <version>`;
- runs no step of the build or of its tests.

This departs, in one case, from
`mains-ci-job-runs-timber-follow-after-its-publish@5271b38ab406`'s "and
cancels none". GitHub keeps one pending job in a group, and a later push
replaces a pending one. The next publish versions every commit since the
last tag, so the replaced landing's work is in the next version. No
publish or follow that has started is cancelled.

- Not taken: `boomdrivedev/timber-action`. It applies an installation
  and is not built.
- Not taken: one publish job for each landing with no group. Two follows
  from one head would race, and timber's ledger would refuse one.

### 18. The GitHub release follows beta

`.config/timber.toml` holds `[installations.sluice.github]` with:

- `channel = "beta"`;
- `runs = { ci = "github-actions" }`;
- `target.github_release = { credential = "sluice-releases", assets =
  [the three archives] }`.

Every stable version was a beta version first, so each version that a
host runs has its archives, and a pool can pin it.

The job that applies the installation is timber's setup's, with
`boomdrivedev/timber-action` (`timber-runs-in-a-ci-job-by-its-own-action`).
Neither is built, so no GitHub release is made until they are. The
releases made before this change stay.

### 19. root:release checks the release's wiring

`check-release.sh` is written again. It reads `.config/timber.toml`,
`.config/sluice.toml`, `cli`'s tasks as `moon query tasks` gives them,
`ci.yml` and `sluice.yml`, and holds the requirements of `releases` to
them. It fails one line `release: <what>` per finding.

`check-release-cases.sh` plants each break in a scratch copy, as
`check-changes-cases.sh` does. The tasks are `root:release` and
`root:release-cases`, both `check-fast`.

### 20. The policy of timber

`.config/timber.toml` holds:

- `[[component]]` `sluice`: its three outputs, its paths (decision 14),
  `prefix = "v"`, and `projections` naming `file` for each output;
- `[build.outputs."<output>"] task` for each output;
- `[signers.forge]`: `workflow =
  "https://github.com/boomdrivedev/sluice/.github/workflows/sluice.yml@refs/heads/main"`,
  `kinds = ["verdict"]`, and `checks` naming the three tasks;
- `[signers.main]`: `ci.yml`'s identity on `main`, with `kinds =
  ["provenance", "promotion"]`;
- `[acceptance] require`: a verdict of each dist task, signed by
  `forge`;
- the installation of decision 18.

`beta` and `stable` are timber's givens. The prefix `v` carries on from
sluice's releases. Their tags, up to `v0.126`, name release commits off
`main`. timber orders tags by version, so the first publish bumps from
the newest of them.

## Risks / Trade-offs

- [Every build in a place has no version] → It never starts a host
  process on a host where a release has run. Tests start their host
  processes in their own state folders. An agent who tests a host process
  of its build ends the old one by hand, as the ruling's consequences
  say.
- [The set pins a sluice of this change before it calls `withVersion`]
  → The hosts' sluice has no version and never hands over. The bolt does
  not land until sluice releases through timber's publish, and the set's
  own change takes `withVersion`.
- [An older board beside a new sluice] → Its pattern would read
  `rustc 1.99.1` as sluice 1.99.1 and refuse. Plugins come from the
  tool's flake at the tool's version (`plugins-come-from-the-tools-flake`),
  so a host's board and sluice move together.
- [`build.rs` reruns on each commit] → Each commit relinks the `sluice`
  crate in a checkout. timber accepted the same cost.
- [No GitHub release until timber's setup and its action exist] →
  Existing workflows pin released versions, and those releases stay. The
  bolt does not land until sluice releases through timber's publish.
- [sluice may refuse two system names of one operating system and one
  architecture] → check-systems forbids it nowhere. Where the code
  refuses, the apply stage stops short and names it. Decision 15 rests
  on it.
- [The run job holds a registry credential while the combination's code
  runs] → A publish takes an entry only where the pool's signed verdict
  names its build identity. The design agent's ruling puts the push in
  that job.
- [The first publish reads tags off `main`'s history] → timber orders
  tags by version, and the commits after the newest tag's parent are the
  ones on `main` since that release.
- [A Linux musl build differs on the runner from what deneb can try] →
  The Linux tasks run only on the pool. Their first build is in the
  pool's live trial, before the first publish.

## Migration Plan

Before the first publish, these must stand. The planner orders them:

1. ops registers `boomdrivedev/sluice` with the drive
   (`a-ci-job-reaches-its-drives-timber-store-by-its-forge-identity@d49745a67d91`),
   and sets the repository's variables `TIMBER_DRIVE` and
   `TIMBER_REGISTRY`.
2. The pool's live trial passes (`sluices-actions-pool-is-proven-live`).
3. sluice's pool runs under the open executor and equips the policy's
   toolchain (`a-pools-runner-holds-the-sandbox-as-the-runs-own-machine@54ff29c383d8`).
4. For the GitHub release only: timber's setup and
   `boomdrivedev/timber-action` exist.

The rest of the migration:

- `host/version` and `host/newest` gain fields with defaults. Older
  records read, and older commands read the new ones. No state moves.
- A host moves to a version of this change through the set's
  `withVersion`.
- The rollback is a revert of the change. A host that ran a versioned
  release of it keeps `host/newest`, which older releases read.
