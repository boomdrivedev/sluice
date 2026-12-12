# Tasks

## 1. The gate fences the files that call a remote

- [x] 1.1 `.config/ast-grep/rules/git-remote-calls.yml` holds a rule for each language the tree runs a program from, Rust, shell, YAML, Nix, TypeScript, its JSX, JavaScript and Python, each listing the files of its language that run git's `fetch`, `ls-remote`, `pull` or `remote update`, and `.config/ast-grep/tests/git-remote-calls-test.yml` holds each rule's cases (spec reader-tick: "The gate fences the files that call a remote"). Proved by `ast-grep test --config .config/sgconfig.yml --skip-snapshot-tests`.
- [x] 1.2 The unit test `a_remote_calls_git_names_sluice_host_to_the_hook` builds its fetch from the transport's own line, so `crates/sluice/src/profiles/pushed_refs.rs` names no call. Proved by `cargo nextest run -p sluice --lib a_remote_calls_git_names_sluice_host_to_the_hook`.
- [x] 1.3 `root:fence`, tagged `check-fast` and `check-static`, runs `check-fence.sh`, which fails where a rule has no cases or a case names no rule, and then scans the tree as git holds it; `devenv.nix` pins ast-grep 0.45.1, and `.moon/workspace.yml` says the tag holds it. Proved by `moon run root:fence`.

## 2. Each test's git reaches only the remotes the test makes

- [x] 2.1 `tests/git-fence.gitconfig` holds the fence, and `tests/git-fence.sh` writes it, with a folder rewritten to itself, for a shell test (spec reader-tick: "Each test's git reaches only the remotes the test makes").
- [x] 2.2 `test_git_config` writes the fence and the kit's folder into each kit's git configuration; `fenced_git` names it to a command, `isolated`, `host_env`, `started` and the kit's programs give it to every git a test starts, sluice's calls in the test's process among them. Proved by `cargo nextest run -p sluice --features tools --test end_to_end a_tests_git_reaches_only_the_remotes_the_test_makes`, and by the end-to-end set, whose tests reach the remotes they make.
- [x] 2.3 The shell tests, `plugins/sluice/tests/hooks.sh` and `lay-out.sh`, `plugins/herdr/tests/run.sh`, `e2e/e2e.sh`, `check-next-version.sh` and `plugins/screenshots-scene.sh`, name their folder's fenced configuration to git, and their tasks take the fence's files as inputs. Proved by `moon run plugin-sluice:hooks plugin-sluice:lay-out plugin-herdr:test-sh root:next-version`.

## 3. The spec

- [x] 3.1 The change's delta spec passes the repository's check of open changes. Proved by `openspec validate sluices-gate-fences-its-git-remote-calls --strict`, and by its line in `moon run root:changes`.
