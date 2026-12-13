## Why

The invariant `a-host-fetches-only-for-an-act-even-under-load@19964faff924`
has each tool's suite count its calls to a remote, which `cli:count`
does since `sluice-host-fetches-a-repository-only-when-an-act-asks`, and
has each tool's `check-static` check the fence: it lists the modules of
the tool that run git's `fetch`, `ls-remote`, `pull` or `remote update`,
and fails where any other file runs one; and each test's git reaches only
the remotes that the test makes. Its list of what breaks it names a file
outside the fence that runs one of those calls, and a test whose git
reaches a remote that the test did not make. sluice's gate checks
neither, and a test's git reads a global configuration that lets it reach
any remote: GitHub, or a repository of the host's.

## What Changes

- **The gate fences the files that call a remote.** ast-grep, which
  `the-gates-use-cargo-deny-ast-grep-and-gitleaks` lets a gate use for a
  pattern that clippy cannot limit to a path, reads every file of the
  tree in each language that runs a program: Rust, shell, YAML, Nix,
  TypeScript, JavaScript and Python. Its rules,
  `.config/ast-grep/rules/git-remote-calls.yml`, fail an argument list
  that names one of the calls, or a command line that runs one after
  `git` and its options, in any file but those each rule lists: sluice
  host's way to a remote, `crates/sluice/src/profiles/pushed_refs/transport.rs`;
  the workflow sluice writes for a repository whose gate runs on GitHub's
  runners; and the two test files that fetch from a remote their test
  made. The task `root:fence`, tagged `check-static`, proves each rule by
  its cases and then scans the tree (`check-fence.sh`).
- **Each test's git reaches only the remotes the test makes.** The global
  git configuration of every git a test runs, sluice's own among them,
  holds the fence, `tests/git-fence.gitconfig`: git reaches a remote by
  a path or by http alone, and a path outside the test's folder, any path
  that climbs with `..`, and an http address off the loopback are
  rewritten to a transport no setting allows, so the call fails before it
  reaches anything. The test's own folder is rewritten to itself. The
  Rust tests write it into each kit's configuration, and name it to every
  git they start, the calls sluice makes in the test's own process among
  them; the shell tests write it into their folder by
  `tests/git-fence.sh`.

## Capabilities

### New Capabilities

None.

### Modified Capabilities

- `reader-tick`: the gate fences the files that run a call to a remote,
  beside its count of the calls, and each test's git reaches only the
  remotes the test makes.

## Out of scope

- flume's and Boomdrive's own fences, which the same invariant binds:
  each in its own repository, which can take these rules' shape and the
  fence's git configuration.
- A call to the forge's API, which `one-github-client-per-host` and the
  forge's own claims keep.

## Impact

- `.config/sgconfig.yml`, `.config/ast-grep/`, `check-fence.sh`,
  `moon.yml` (`root:fence`), `.moon/workspace.yml`, `devenv.nix`
  (ast-grep 0.45.1).
- `tests/git-fence.gitconfig`, `tests/git-fence.sh`, `treefmt.nix`.
- `crates/sluice/tests/support/isolation.rs`,
  `crates/sluice/tests/support/mod.rs`,
  `crates/sluice/tests/end_to_end/git.rs`,
  `crates/sluice/src/profiles/pushed_refs.rs` (a unit test builds its
  fetch from the transport's line).
- The shell tests: `plugins/sluice/tests/hooks.sh`,
  `plugins/sluice/tests/lay-out.sh`, `plugins/herdr/tests/run.sh`,
  `e2e/e2e.sh`, `check-next-version.sh`, `plugins/screenshots-scene.sh`,
  and the inputs of their tasks.
