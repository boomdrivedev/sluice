## Context

See proposal.md for why. Today:

- `sluice_core::policy::Setup` is an enum of three names, with
  `entering()` for devenv alone, and `Pool::entering()` takes the last
  setup of the chain that has a command
  (`crates/sluice-core/src/policy.rs`).
- `sluice job setup` prints the names alone, `{"pool":…,"setup":[…]}`,
  read from the branch's policy at its current revision
  (`crates/sluice/src/job.rs`, `setup`). `sluice job run` puts
  `Pool::entering()` in place of `[tests] toolchain` through the
  `Entering` seam (`pool_toolchain`).
- sluice-action reads that answer, knows `proto` alone, and installs it
  from its own `action/setups.json`. It pins sluice's release
  `sluice-a70d071`, so it does not read a later sluice's answer until
  its own change moves that pin.
- The check profile's toolchain step runs one command and sources what
  it printed before every command of the run
  (`crates/sluice/src/profiles/checks.rs`, `toolchain`,
  `Context::argv`).

## Goals / Non-Goals

**Goals:**

- One crate owns every fact of a setup that two tools must answer alike:
  the list, each release and digest, the chain's resolution, the
  version a tree names, and the one command that enters a chain.
- sluice's policy, `sluice job setup` and `sluice job run` read those
  facts from the crate and keep none of their own.

**Non-Goals:**

- Installing a setup. The actions install; sluice answers.
- Several releases of one setup. The crate holds one release of each,
  and a tree that names another is refused.

## Decisions

### 1. A crate of constants that builds alone

`crates/sluice-setup`, package `sluice-setup`, holds the setups as Rust
constants, checked by the compiler and its tests, and reads no file at
run time. Its dependencies are `serde` (the answer's form) and `toml`
(the tree's version), with `serde_json` for its tests, each the
workspace's. It takes no sluice crate, so timber names it as a git
dependency at a revision of sluice and builds nothing else of sluice's
(`a-rule-two-tools-apply-has-one-owner@9141538ac2c2`).

Not taken: the list in `sluice-core`, which timber would take with weir,
LiveStore and the rest of sluice's dependencies; a JSON file, as each
action keeps today, which needs a reader and its refusals in each tool.

### 2. What the crate holds

```rust
pub struct Setup {
    pub name: &'static str,
    pub release: Release,
    /// Setups whose install this one's takes first, unless an earlier
    /// setup of the chain gives them: devenv needs nix.
    pub needs: &'static [&'static str],
    /// Setups an install of this one gives besides itself.
    pub gives: &'static [&'static str],
    /// The command that prints the setup's shell variables.
    pub entering: Option<&'static [&'static str]>,
    /// The file and top-level key where a tree names its version.
    pub version_in: Option<(&'static str, &'static str)>,
}
pub struct Release { pub version: &'static str, pub archives: [Archive; 3] }
pub struct Archive { pub os: &'static str, pub arch: &'static str, pub from: From, pub sha256: &'static str }
pub enum From { Url(&'static str), StorePath(&'static str) }
```

Systems are named as sluice's `[systems]` names them: `os` `linux` or
`macos`, `arch` `x86_64` or `aarch64`. Each SHA-256 is 64 lowercase
hexadecimal digits.

| setup | release | archives | needs | gives | entering | version in |
|---|---|---|---|---|---|---|
| `proto` | 0.64.2 | GitHub release archives | | | none | `.prototools`, `proto` |
| `nix` | 2.36.0 | releases.nixos.org archives | | | none | none |
| `devenv` | 2.4.0 | cache.nixos.org store paths | `nix` | `nix`, `proto` | `devenv print-dev-env` | none |

The values, each checked on 2026-12-17:

- proto 0.64.2, from
  `https://github.com/moonrepo/proto/releases/download/v0.64.2/`:
  `proto_cli-x86_64-unknown-linux-gnu.tar.xz`
  `2148571ecd36f85fb76a671515dccd73d187cc628c487d987b27f645d964c8a2`,
  `proto_cli-aarch64-unknown-linux-gnu.tar.xz`
  `9259e0b72944ab1780fcbe9149dc806865e85b857e83332d7e8442e0f5409aa1`,
  `proto_cli-aarch64-apple-darwin.tar.xz`
  `5bbcae319320c61aecf4a3a2f448b30e86b239ba4bca256677262048846e1fab`.
  They are sluice-action's `action/setups.json` at its main `ae218a1`,
  and the downloaded bytes hash to them. It is the release whose Rust
  plugin installs rustc and cargo, as sluice-action's `action:live-rust`
  proves live.
- Nix 2.36.0, from `https://releases.nixos.org/nix/nix-2.36.0/`:
  `nix-2.36.0-x86_64-linux.tar.xz`
  `c4d1aed088f62aa729823cffa3269e880de6ce6102fecb8909f2821eedb2f2eb`,
  `nix-2.36.0-aarch64-linux.tar.xz`
  `ee696971de946d311699f6dd639cccc8c6734aec9a061b8e205de0ce6515e5ae`,
  `nix-2.36.0-aarch64-darwin.tar.xz`
  `0e1cadd91de1580f1c5c34d9004b65c6465f0eba055a33c203c305bf68c1e765`.
  The downloaded bytes hash to them, as do the release's own `.sha256`
  files. It is the newest Nix release at least two weeks old: 2.36.1
  was four days old.
- devenv 2.4.0, nixpkgs's build at revision
  `1e69be93f90631933f1b6cb823bc985c152d2575` (nixpkgs-unstable,
  `nixpkgs-27.05pre1144026`), each a store path that
  `https://cache.nixos.org` serves, with the SHA-256 of its NAR, the
  narinfo's `NarHash` in hexadecimal:
  x86_64 Linux `/nix/store/hjx1wsj7r5zgmzsj3fw9r5g4qafxhj45-devenv-2.4.0`
  `963bea01138724aad2fc8a44fd2ba53eac63fed439059d483b530dc5d70025d1`,
  arm64 Linux `/nix/store/ipsch3mipk0f177354gsnw59lrn40fhp-devenv-2.4.0`
  `f89db292b6cd324d723197d012a31e159ee8677175d3de9a7c3e924fb299e0eb`,
  arm64 macOS `/nix/store/gh411anz5b210m9az4f1n1pkb98mli35-devenv-2.4.0`
  `0a5d9fdba4a4008da2428f083ab1351dbc9ba7799db4d16724b5b44d4636aa25`.

Each constant's comment names where its value came from, as above, so a
later change that moves a release says the same.

### 3. devenv's archive is a store path of nixpkgs's build

devenv publishes no archive: none of its last 30 GitHub releases holds
an asset, and it installs only through Nix. So the crate holds, for each
system, the store path of nixpkgs's devenv that cache.nixos.org serves,
and the SHA-256 of that path's NAR. An action installs it by realising
the path from cache.nixos.org, whose key Nix trusts as it installs, and
then checks the path's NAR hash, as `nix path-info --json` reports it,
against the crate's. The path names its whole closure by its inputs,
and Nix checks each path of the closure against the cache's signature.
In the answer such an archive has `store_path` where a download has
`url`, so an action that knows only downloads refuses it, never misreads
it.

This is the design's own decision, and cheap to change: no action
installs devenv yet, since sluice-action refuses it. How the crate pins
a setup with no archive is the crate's own construction, and timber
takes the crate whole at a named revision, so no second tool needs a
rule of it and no claim in Boom holds it
(`boom-holds-an-invariant-or-a-decision-only-where-it-guides-other-work@4d6946a8e551`).
Not taken: devenv's flake at its tag by its `narHash`, one digest for
all systems, with devenv built on every run or taken from
devenv.cachix.org, whose key each machine would have to trust; and
`nix profile add nixpkgs#devenv`, which checks no digest of the crate's
(`a-tool-runs-in-a-workflow-only-as-one-step-of-its-own-action@f003ba29d660`).

Realising a store path needs Nix on the machine, and Nix is installed
on a GitHub-hosted runner only in a job that builds Nix packages
(`nix-is-installed-on-a-github-hosted-runner-only-to-build-nix-packages@0d6f717edaec`).
So on a GitHub-hosted runner the action refuses a pool that names
devenv, naming that claim, and the crate's devenv serves only machines
that may run Nix, such as a pool's sandbox, as its doc comment says.
No pool names devenv on GitHub's runners today.

### 4. A chain is resolved by needs and gives

`resolve(chain, tree)` walks the chain in order with the set of setups
given so far. A setup in that set is given by the setup that gave it:
it installs nothing and is entered. Any other setup installs, in order,
each of its `needs` that is not given, then its own release, and adds
itself, its needs and its `gives` to the set.

devenv gives `proto` because the decision says so:
"in `["devenv", "proto"]`, proto's activation uses the devenv shell's
proto, so the pool has one proto, as a host does"
(`a-pool-names-the-setup-of-its-machines@0f8ba9b0548e`, point 2). A
policy names `proto` after `devenv` only where the devenv shell holds
proto, as each family repository's does. Not taken: deciding at run time
whether the shell holds proto, which needs devenv entered before the
answer, and a copy of that rule in each action that installs.

### 5. The version a tree names

For a setup with `version_in`, `resolve` reads the file through a
closure the caller gives, `Fn(&str) -> Option<String>`, and its
top-level key with `toml`. No file or no key: the crate's release. A
string equal to the release's version: that release. Anything else, a
range, an alias, another version or a value of another form, is
refused, naming the setup, what the tree names, the file and the
version the crate holds; a file that is not TOML is refused naming the
file. A given setup reads no version, since nothing installs it.

`sluice job setup` reads the tree at the branch's current revision, the
revision whose policy names the setup, through the branch seam's
`read_file`, never the combination or the clone's work tree. Not taken:
the run's combination, which `sluice job setup` cannot read before the
run's checkout exists, and which would let a submission change the
setup that equips the checks judging it
(`a-branchs-gate-is-read-from-its-current-revision@69972742d595`).

### 6. One command enters a chain

`entering(chain)` gives the commands of the chain's setups that have
one, given or installed, in order: none gives no command; one gives that
command; several give `["bash", "-c", <script>]`, where the script runs
each command with what the ones before it printed evaluated, and prints
it all:

```sh
set -e
s=
p=$('devenv' 'print-dev-env'); s="$s$p
"
p=$(eval "$s" >&2 && 'second' 'command'); s="$s$p
"
printf '%s' "$s"
```

Each word is quoted by the crate with single quotes, a `'` in a word
written `'\''`. bash, because what a toolchain prints is written for a
current bash, as `Context::argv` sources it. A failing command fails the
script with its exit code. With today's three setups no chain has two
commands, so the script form runs only in the crate's own test.

`Pool::entering()` returns `entering` of its chain, and `sluice job run`
puts it in place of `[tests] toolchain` through the `Entering` seam as
today, so the check profile's toolchain step still runs one command.
timber enters a chain the same way. Not taken: a toolchain step that
runs a list of commands, which changes the run request's settings,
lets a policy's `[tests] toolchain` take a form no policy needs, and
leaves timber a copy of the rule.

### 7. The policy reads the crate's setups

`sluice_core::policy::Setup` goes. `Pool.setup` holds
`&'static sluice_setup::Setup`, and the refusal of an unknown, repeated
or ill-formed `setup` names the crate's setups as it names them today,
"proto, nix and devenv". `sluice-core` and `sluice` take `sluice-setup`
by path.

### 8. `sluice job setup`'s answer

The crate's resolved setup implements `Serialize`, so timber's answer of
a setup has the same form. `--json` prints, for `["devenv", "proto"]`:

```json
{"pool":"github","setup":[
 {"name":"devenv","given_by":null,
  "installs":[
   {"name":"nix","version":"2.36.0","archives":[
    {"os":"linux","arch":"x86_64","url":"https://releases.nixos.org/nix/nix-2.36.0/nix-2.36.0-x86_64-linux.tar.xz","sha256":"c4d1…"},
    …]},
   {"name":"devenv","version":"2.4.0","archives":[
    {"os":"linux","arch":"x86_64","store_path":"/nix/store/hjx1…-devenv-2.4.0","sha256":"963b…"},
    …]}],
  "entering":["devenv","print-dev-env"]},
 {"name":"proto","given_by":"devenv","installs":[],"entering":null}]}
```

on one line. Every setup has the four keys. With no `--json`, a line
for each setup: `proto 0.64.2`; `devenv 2.4.0, with nix 2.36.0` where
it installs a setup it needs; `proto, given by devenv`. A refusal of the
tree's version goes to telemetry's error, as the refusal of a pool the
policy does not name, prints nothing on standard output and exits
`FAILED`. `sluice job run` resolves no version: its entering does not
depend on one.

### 9. The crate is a moon project

`.moon/workspace.yml` names `setup: 'crates/sluice-setup'`. Its
`moon.yml` declares `language: 'rust'`, `dependsOn: []`, and `test`
and `test-files` as each crate's are, tagged `cargo-test` and
`check-fast`. Its format, lint and typecheck are root's `format` and
`lint`, treefmt and `cargo clippy --workspace`, as for every crate here
(`each-part-is-a-moon-project@561ca40fb85c`). Each project whose crate
takes `sluice-setup`, directly or through `sluice-core`, adds `setup` to
`dependsOn` and `/crates/sluice-setup/**/*` to each task's inputs that
name `/crates/sluice-core/**/*`, so a change to the list changes their
keys.

## Risks / Trade-offs

- [The answer's form changes] → sluice-action pins `sluice-a70d071`; its
  own change moves the pin and reads the new form together. No released
  action reads it before then.
- [cache.nixos.org no longer serves a devenv path] → the install fails,
  naming the path, and a change moves devenv's revision.
- [A devenv shell with no proto, under `["devenv", "proto"]`] → the
  run's equipping fails where proto is needed, a failed step that blames
  nobody; the configuration reference says to name proto after devenv
  only where its shell holds proto.
- [A tree naming a range of proto] → refused, naming it. The crate
  installs one release, so the tree names that release.

## Migration Plan

Nothing on a host changes. The change lands on
`bolt/sluice-runs-a-pool-by-its-own-action` and with it on main. Then
sluice-action's change moves its pin of sluice and reads the new
answer, and timber's change takes the crate at main's revision; each
drops its own `action/setups.json`.
