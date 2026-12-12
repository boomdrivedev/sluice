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
- Nothing of sluice's makes a version, a tag or a release.

**Non-Goals:**

- Declaring sluice to timber, in `.config/timber.toml` with its outputs
  and installations, and main's job that runs `timber publish` and
  `timber follow`. The proposal says why.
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
`check-fast`. The tasks `root:release` and `root:next-version` go, with
their scripts and `set-version.sh`.

### 9. CI and git-cliff

- `.github/workflows/ci.yml` loses the `version`, `binaries` and
  `release` jobs. It also loses its `release` concurrency group, which
  only serialized the reckoning of versions. The jobs `landing`, `build`,
  `fast`, `linux` and `conventional` stay.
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
the capability (`retire_capabilities: true`) and adds `versioning`,
whose Purpose says what holds now.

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
- [No release until the timber change lands] → Existing workflows pin
  released versions, and those releases stay.

## Migration Plan

- `host/version` and `host/newest` gain fields with defaults. Older
  records read, and older commands read the new ones. No state moves.
- A host moves to a version of this change through the set's
  `withVersion`.
- The rollback is a revert of the change. A host that ran a versioned
  release of it keeps `host/newest`, which older releases read.
