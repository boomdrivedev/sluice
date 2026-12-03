# Tasks

Each slow check runs through sluice: `sluice exec main -- <command>`.

## 1. The report's row says why

- [x] 1.1 A row of a submission's report carries, as `unsigned`, the check profile's words for why the combination's tree does not bear its key out, read from the submission's failed check, and no other row carries any, in `crates/sluice-seams/src/lib.rs` and `crates/sluice-core/src/verdict_view.rs`. Check: `cargo test -p sluice-conformance --test unkept_proof the_report_says_why_the_tree_does_not_bear_a_key_out`.
- [x] 1.2 The pull request's row says `the combination's tree does not bear its key out: <why>` in its Info, and the row's check in its title, with the words `sluice wait` says after the check's name, from `words::key_not_borne_out`. Check: `cargo test -p sluice --lib a_check_whose_key_the_tree_does_not_bear_out_says_why`.
- [x] 1.3 The pull requests guide says a row says why the combination's tree doesn't bear out a failed test's key, in `site/src/content/docs/guides/pull-requests.md`. Check: `vale site/src/content/docs/guides/pull-requests.md` gives no warning; no gate task reads the site's pages (record 0127).

## 2. The change

- [ ] 2.1 Run `openspec validate a-row-says-why-the-tree-does-not-bear-its-key-out --strict`. Check: `sluice exec main -- moon run root:specs root:changes`.
- [ ] 2.2 Archive the change with `openspec archive a-row-says-why-the-tree-does-not-bear-its-key-out`.
