# Tasks

Work in the place on `fix/main--release-removes-a-read-only-scratch`,
cut from `main`, the base every `sluice exec` below names. Each commit
cites `a-release-ends-everything-started-in-its-place@982f76710ebc`.

## 1. One removal for a checkout's folder and its scratch

- [x] 1.1 Name the removal of what is left of a checkout's folder `remove_tree`, and remove each checkout's scratch by it, through `remove_scratch`, which names the scratch and its checkout: at a release and an acceptance (`let_go`), when a checkout or a preview is made again, at a preview's release, and in the sweep of scratch no record names. True when `cargo test -p sluice --lib profiles::places::checkout_tests::a_scratch_holding_a_read_only_directory_is_removed` passes.
- [x] 1.2 A scratch that cannot be removed fails the release with the path that refused it, and the checkout is held with those words. True when `cargo test -p sluice --lib profiles::places::checkout_tests::a_scratch_that_cannot_be_removed_is_named` passes.
- [x] 1.3 The sweep of scratch no record names removes a directory holding a read-only directory. True when `cargo test -p sluice --lib profiles::places::checkout_tests::scratch_no_record_names_is_removed` passes.
