## ADDED Requirements

### Requirement: The gate fences the files that call a remote

Every branch's gate SHALL run `root:fence`, tagged `check-static`, which
SHALL fail where a file that the fence does not list runs git's `fetch`,
`ls-remote`, `pull` or `remote update`, naming the file and the line
(`a-host-fetches-only-for-an-act-even-under-load@19964faff924`).

#### Scenario: sluice host calls a remote from one module

- **WHEN** the fence's list, `.config/ast-grep/rules/git-remote-calls.yml`,
  is read
- **THEN** of sluice host's own code it lists
  `crates/sluice/src/profiles/pushed_refs/transport.rs` alone, each entry
  saying what it calls the remote for
  (`sluice-host-alone-fetches-and-only-when-an-act-asks@34b95f7bcec1`)

#### Scenario: A file outside the fence runs a fetch

- **WHEN** a file that the fence does not list runs `git fetch`, by an
  argument list or by a command line, in Rust, shell, YAML, Nix,
  TypeScript, JavaScript or Python
- **THEN** `root:fence` fails, naming the file and the line (the rules'
  cases in `.config/ast-grep/tests/git-remote-calls-test.yml`, run by
  `check-fence.sh`)

#### Scenario: A word that runs nothing

- **WHEN** a test counts a fake remote's fetches by the key `fetch`, a
  message says `git fetch`, or a command sets `remote.origin.fetch`
- **THEN** `root:fence` passes

### Requirement: Each test's git reaches only the remotes the test makes

Every git that a test of sluice runs, sluice's own among them, SHALL reach
only the repositories in the test's own folder and the servers that the
test starts on the loopback, and SHALL refuse any other remote before it
reaches it
(`a-host-fetches-only-for-an-act-even-under-load@19964faff924`).

#### Scenario: A test's git names a remote it did not make

- **WHEN** a test's git, or a call that sluice makes to a remote in the
  test's process, names GitHub, an http address off the loopback, or a
  repository outside the test's folder
- **THEN** git fails, saying that the transport is not allowed, and
  reaches nothing; and the test's own repositories are reached
  (`a_tests_git_reaches_only_the_remotes_the_test_makes` in
  `crates/sluice/tests/end_to_end/git.rs`)
