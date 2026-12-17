# Verify

The verify stage checked
`change/sluices-linux-archives-build-with-zig-from-its-pins` at
df35c127b on deneb on 2026-12-17. The base is
`bolt/sluice-builds-its-linux-archives-with-zig`, at cfd0e10e9. The
checks pass and the work holds, so the change is archived.

## The gate's checks

`sluice exec bolt/sluice-builds-its-linux-archives-with-zig`, with no
command, exited 0: "passed: 10 tasks", with the results recorded under
their keys for df35c12. moon's run report names each task, and each
passed:

| Task | Outcome |
|---|---|
| `models:typecheck` | passed |
| `plugin-board:typecheck` | passed |
| `nix:lint` | passed |
| `nix:typecheck` | passed |
| `root:fence` | passed |
| `root:licenses` | passed |
| `root:format` | passed (task 4.1's check: deadnix finds no unused binding in `devenv.nix`) |
| `root:lint` | passed |
| `core:count` | passed |
| `cli:count` | passed, 31 tests run, 31 passed |

The gate runs no task that holds `root:toolchain`, `root:changes` or the
tests of `crates/sluice/tests/dist.rs`. The check that each of tasks
1.1 to 3.3 and 5.1 names is the apply stage's, and each task is ticked.

## OpenSpec

- `openspec instructions apply --change
  sluices-linux-archives-build-with-zig-from-its-pins --json`: 8 of 8
  tasks complete, state `all_done`.
- `openspec validate sluices-linux-archives-build-with-zig-from-its-pins
  --strict`: "Change 'sluices-linux-archives-build-with-zig-from-its-pins'
  is valid".

## The delta of `releases`, against the work

| Requirement or scenario | Where the work meets it |
|---|---|
| Each archive is built on its own system | `crates/sluice/dist.sh` runs `cargo zigbuild` for `x86_64-linux` and `aarch64-linux`, and `cargo build` for `aarch64-darwin`. It keeps its refusal of another system, its check of the revision line, and its `readelf` check for a program interpreter on Linux. |
| Scenario: Another system | `dist.sh` is unchanged here: it fails, naming both systems, before it builds anything. |
| Scenario: The cargo command of each system | `the_cargo_command_of_each_system` asserts each command, the `CARGO_ZIGBUILD_ZIG_PATH` that `zig env` names on Linux, no call of zig, cargo-zigbuild or readelf on macOS, and each archive's `sluice` and `wt-submit`. |
| The Linux archives link with the zig that .prototools lists | `.prototools` lists `zig = "0.17.1"` and `"cargo:cargo-zigbuild" = "0.24.1"`. `dist.sh`'s `zig_tools` holds both to these releases before any cargo runs. |
| Scenario: A zig other than the one listed | `a_zig_other_than_the_one_listed_builds_nothing`: the run exits non-zero naming `0.17.1` and `0.16.0`, with no cargo call and no `dist/` folder. |
| Scenario: A cargo-zigbuild in cargo's home other than the one listed | `a_cargo_zigbuild_in_cargos_home_other_than_the_one_listed_builds_nothing`: only the cargo-zigbuild in cargo's home is asked, and the run fails naming `0.24.1` and `0.23.0`, with no cargo call. |
| Scenario: The tools of a host that runs the gate | `check-toolchain.sh` reads both releases from `.prototools`, asks the zig on `PATH` and the cargo-zigbuild that `cargo zigbuild` runs, and fails naming the tool and both releases. The comment of `root:toolchain` in `moon.yml` names them. |
| The devenv shell gives no musl C compiler | `devenv.nix` drops `muslTarget`, `muslUnderscored`, `muslCc` and the module that set `CC_`, `AR_` and the linker. On Linux alone, `packages` takes `pkgs.rustPlatform.bindgenHook`, citing `sluices-package-takes-bindgens-libclang-from-nixpkgs-on-linux-alone@7edf9966c4ff`. |
| Scenario: An Apple-silicon Mac's shell | On macOS, `devenv.nix` sets no musl variable and takes no bindgen hook. |

On deneb, the zig 0.17.1 in the repository's proto home answers
`zig version` with `0.17.1`. `dist.sh`'s `sed` reads that zig's own
file from `zig env`'s `.zig_exe` line. The cargo-zigbuild in the proto
home answers `cargo-zigbuild 0.24.1`. So `dist.sh`'s parse of `zig env`
holds for the listed release, and not only for the test's stand-in. No
file other than the change refers to `devenv.nix`'s musl compiler.

Four scenarios need a Linux machine, and no Linux machine checks them
in this change (design D6, D8):

- A Linux archive
- An arm64 Linux archive
- A pool's machine
- A Linux host's shell

The first three are proved at main's gate on the pool. That proof
waits on the work that the proposal puts out of scope. deneb builds no
Linux archive. Task 2.1 compiled the C code of `ring`, `aws-lc-sys` and
`libsqlite3-sys` with zig for each musl target, and linked no binary.

## Failures outside this change

`moon run root:changes`, task 5.1's check, ran under `sluice exec
bolt/sluice-builds-its-linux-archives-with-zig` on 2026-12-17 at
27828e6ae. This change passes it: the change validates `--strict` and
archives cleanly. Three other open changes fail it. The base holds them
as main does at cfd0e10e9, and this branch does not touch them:

| Open change | Why `openspec archive` refuses it |
|---|---|
| `a-places-scratch-fits-a-socket` | its `place-scratch` RENAMED finds no source requirement "A checkout from an older sluice is released where it was made" |
| `sluice-host-makes-each-change` | its `resident-reads` MODIFIED of "sluice host answers each read from the state that it keeps" drops the scenario "Outcomes after a position" |
| `the-git-hook-asks-sluice-host` | its `branch-protection` MODIFIED of "The hook runs the sluice that installed it" drops the scenario "A read leaves the hook as it stands" |

These refusals belong to those three changes, and they do not block
this change's archive
(`a-known-failure-outside-a-change-does-not-block-its-archive@0ed5d1e615cf`,
as boomdrive-planner answered this change's apply stage on 2026-12-17).
This change writes nothing in them.
