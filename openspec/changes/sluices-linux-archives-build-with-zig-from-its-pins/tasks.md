# Tasks

Work in this change's place on
`change/sluices-linux-archives-build-with-zig-from-its-pins`, cut from
`bolt/sluice-builds-its-linux-archives-with-zig`, the base every `sluice
exec` below names (S66). Read the proposal, the design and the delta
spec first. The decision the change carries is accepted in Boom,
`the-linux-archives-build-with-zig-from-the-trees-pins@abbffdfad5ef`, so
no task proposes a claim; each comment the change writes names the
claims it rests on. deneb builds no Linux archive: no task runs a
`cli:dist-*` task to its end (design D6, D8). Commit by pathspec,
Conventional Commits scoped to the part of the tree touched, citing the
decision and the design's D-numbers.

## 1. The releases `.prototools` lists

- [x] 1.1 `.prototools` lists `zig = "0.17.1"` and `"cargo:cargo-zigbuild" = "0.24.1"` beside moon and Rust, its comment saying that they compile and link the Linux archives on a host and on a pool set up by proto alike, that both come by tools built into proto, and citing the decision; `rust-toolchain.toml`'s comment says the two musl targets are the Linux archives', built with zig, and that rustup adds each target it lists at the first cargo in the tree, since proto's Rust plugin adds none (design D1). True when `sluice exec bolt/sluice-builds-its-linux-archives-with-zig -- zig version` prints `0.17.1` and `sluice exec bolt/sluice-builds-its-linux-archives-with-zig -- cargo-zigbuild --version` prints `cargo-zigbuild 0.24.1` (cargo-zigbuild's `zigbuild` subcommand takes no version option, and cargo's home holds no cargo-zigbuild on deneb).
- [ ] 1.2 `check-toolchain.sh` reads the zig and cargo-zigbuild releases from `.prototools`, fails naming the tool and both releases where `zig version`, or the cargo-zigbuild that `cargo zigbuild` runs (the one in `${CARGO_HOME:-$HOME/.cargo}/bin` where it exists, else the one on `PATH`), answers another, and says which releases it found; its opening comment and the comment of `root:toolchain` in `moon.yml` name zig and cargo-zigbuild beside rustc, cargo, clippy and rustfmt (`tools-at-their-pinned-versions@274efe1244ff`; spec "The tools of a host that runs the gate"). True when `sluice exec bolt/sluice-builds-its-linux-archives-with-zig -- moon run root:toolchain` passes and says zig is `0.17.1` and cargo-zigbuild is `0.24.1`.

## 2. What zig compiles

- [ ] 2.1 zig compiles the C code of `ring`, `aws-lc-sys` and `libsqlite3-sys` for each musl target, with the features the archive's build gives them, linking no binary (design D6). True when `sluice exec bolt/sluice-builds-its-linux-archives-with-zig -- sh -c 'ZIG_GLOBAL_CACHE_DIR="$PWD/target/zig/global" ZIG_LOCAL_CACHE_DIR="$PWD/target/zig/local" CARGO_ZIGBUILD_CACHE_DIR="$PWD/target/zig/cargo-zigbuild" CARGO_TARGET_DIR="$PWD/target/zig/build" cargo zigbuild --locked -p ring -p aws-lc-sys -p libsqlite3-sys --target aarch64-unknown-linux-musl'` passes, and the same command with `--target x86_64-unknown-linux-musl` passes. Where either fails because zig cannot compile a crate's C code, stop short with `flume needs`, naming the crate, the target and zig's error, and change nothing further: no patched crate, no other compiler, since the next way needs the person. A failure of another cause, such as the run's sandbox refusing a write or a tool it cannot find, is found and fixed or reported as CLAUDE.md's Running checks says, and is not zig's.

## 3. The archive's script

- [ ] 3.1 `crates/sluice/dist.sh` builds `x86_64-linux` and `aarch64-linux` with `cargo zigbuild --release --locked -p sluice --target <musl target>` and `aarch64-darwin` with `cargo build --release --locked -p sluice --target aarch64-apple-darwin`, as before, asking nothing of zig there; it keeps its refusal of another system, its check of the revision line and its check that each Linux binary asks for no program interpreter; its opening comment says how each archive builds and cites the decision, and drops devenv.nix's C compiler (design D2, D3). `crates/sluice/tests/dist.rs` holds `the_cargo_command_of_each_system`, which runs a scratch copy of `dist.sh` with stand-ins first on `PATH` for `uname`, `zig`, `cargo`, `cargo-zigbuild` and `readelf`, and `CARGO_HOME` and `CARGO_TARGET_DIR` in the scratch tree, once as an arm64 Linux host and once as an Apple-silicon Mac, and asserts each cargo command as spec "The cargo command of each system" gives it and each archive packed (design D7). True when `sluice exec bolt/sluice-builds-its-linux-archives-with-zig -- cargo test -p sluice --test dist the_cargo_command_of_each_system` passes.
- [ ] 3.2 Before it builds a Linux archive, `dist.sh` reads the zig release from `.prototools` and fails, naming both releases, running no cargo and packing nothing, unless `zig version` answers it (design D2; spec "A zig other than the one listed"). `a_zig_other_than_the_one_listed_builds_nothing` in `crates/sluice/tests/dist.rs` runs it for `x86_64-linux` with a stand-in zig answering `0.16.0` against `zig = "0.17.1"`. True when `sluice exec bolt/sluice-builds-its-linux-archives-with-zig -- cargo test -p sluice --test dist a_zig_other_than_the_one_listed_builds_nothing` passes.
- [ ] 3.3 Before it builds a Linux archive, `dist.sh` reads the cargo-zigbuild release from `.prototools` and fails in the same way unless the cargo-zigbuild that `cargo zigbuild` would run answers it: the one in `${CARGO_HOME:-$HOME/.cargo}/bin` where it exists, else the one on `PATH` (design D2; spec "A cargo-zigbuild in cargo's home other than the one listed"). `a_cargo_zigbuild_in_cargos_home_other_than_the_one_listed_builds_nothing` in `crates/sluice/tests/dist.rs` puts the listed release on `PATH` and another in the scratch `CARGO_HOME`'s `bin`. True when `sluice exec bolt/sluice-builds-its-linux-archives-with-zig -- cargo test -p sluice --test dist a_cargo_zigbuild_in_cargos_home_other_than_the_one_listed_builds_nothing` passes.

## 4. The shell

- [ ] 4.1 `devenv.nix` gives no musl C compiler: `muslTarget`, `muslUnderscored`, `muslCc` and the module that set `CC_`, `AR_` and the linker of the host's musl target on Linux go, and the comment on `packages` says the shell gives zig and cargo-zigbuild through proto, as it gives moon and Rust, and no C compiler for the archives. On Linux alone, `packages` takes `pkgs.rustPlatform.bindgenHook`, its comment citing `sluices-package-takes-bindgens-libclang-from-nixpkgs-on-linux-alone@7edf9966c4ff`, saying that macOS takes nothing for bindgen, and that on a pool set up by proto alone bindgen loads the runner's libclang (design D4, D5; spec "The devenv shell gives no musl C compiler"). True when `sluice exec bolt/sluice-builds-its-linux-archives-with-zig -- moon run root:format` passes, its deadnix finding no binding left unused, in a run whose equip evaluated the edited `devenv.nix` on deneb.

## 5. The spec

- [ ] 5.1 The change's delta of `releases` holds what tasks 3.1 to 4.1 built, each scenario's names as the tests and the shell have them, and checks as it would archive. True when `sluice exec bolt/sluice-builds-its-linux-archives-with-zig -- moon run root:changes` passes.

## Workflow follow-up

- The proof is main's gate, at the bolt's landing: `cli:dist-x86_64-linux` on the pool's `ubuntu-24.04` runner and `cli:dist-aarch64-linux` on its `ubuntu-24.04-arm` runner, each set up by proto, each passing `dist.sh`'s static check (design D8).
- That proof waits on sluice's own pool running under proto, by sluice's action, and on a pool's `proto install` giving a Rust with `rustc` and `cargo` (proposal, Out of scope).
