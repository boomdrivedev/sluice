# Verify: sluices-clients-reach-sluice-host-alone

The verify stage's report on `change/sluices-clients-reach-sluice-host-alone`,
cut from `main`, at `84ffce98a`.

## The whole checks

`sluice exec main`, once, on `84ffce98a`: **failed, exit 1.** sluice ran
the checks the worktree's changes affect since `4b71454` on main, then
at `730b7e1`, and recorded 26 results under their keys for `84ffce9`.
It ended:

```
failed: cli:tools, plugin-herdr:test-sh
sluice's sandbox refused the run network-outbound /private/var/run/mDNSResponder (a name lookup, by git)
recorded 26 results under their keys for 84ffce9
```

- **`cli:tools`** failed on one test, and nextest cancelled the 17 still
  running:

  ```
  FAIL [   2.345s] (29/63) sluice::end_to_end git::sluice_protect_and_its_hook_through_sluice_host
  thread 'tokio-rt-worker' panicked at crates/sluice/tests/end_to_end/git.rs:1379:9:
  sluice: sluice's host process did not answer: sluice's host process could not be started from /private/tmp/sluice-501/8b9fa53964/2e408c5df9/lk.wHF3sN/.tmpYZWL5G/protect-host/.git/sluice: No such file or directory (os error 2); see /private/tmp/sluice-501/8b9fa53964/2e408c5df9/lk.wHF3sN/.tmpYZWL5G/protect-host/.git/host-state/sluice/host/log
  Summary [  15.114s] 46/63 tests run: 45 passed, 1 failed, 3 skipped
  ```

  At line 1379 the test runs `sluice status main` from the sluice it
  linked at `.git/host-sluice`, and expects it to start `sluice host`;
  the command tried to start `sluice host` from `.git/sluice`, which
  does not exist. Three of the change's own tests were among those
  cancelled, and so did not run:
  `sluice_host_starts_git_only_to_reach_a_remote_or_change_the_repository`,
  `a_followed_worktree_gets_its_line` and
  `a_followed_worktree_gets_each_change_once`
  (`tests/end_to_end/resident.rs`).
- **`plugin-herdr:test-sh`** failed one of its tests, in group 2 of 4,
  under bash as `sh`; the same suite passed under dash
  (`plugin-herdr:test-dash`, all 39 passed, 1 skipped):

  ```
  FAIL watch: a watcher stopped as its source starts leaves no process: the source outlived its watcher
  1 failed of 40, 0 skipped
  ```
- **The sandbox's refusal.** sluice's sandbox, whose network is
  `localhost` alone, refused a name lookup by git during the run, as
  quoted above. The run does not say which check's git it was.
- Every other check passed: `cli:test`, `cli:e2e`, `conformance:test`,
  `store:test`, `core:test`, `root:lint`, `seams:test`,
  `plugin-board:test`, `plugin-board:typecheck`, `plugin-board:validate`,
  `plugin-sluice:hooks`, `plugin-herdr:manifest`,
  `plugin-herdr:test-dash` and the rest of the 25 tasks of the first
  pass and the 6 of the second.

## OpenSpec

- **Tasks.** `openspec instructions apply --change
  sluices-clients-reach-sluice-host-alone --json` reads 43 tasks, 43
  done, none remaining.
- **Validation.** `openspec validate sluices-clients-reach-sluice-host-alone
  --strict` says the change is valid, and exits 0.
- **Claims.** Task 1.1's decisions stand in Boom; for one,
  `the-guards-judgment-runs-in-sluice-host@b04938df0b0c` is found by
  `boom search` for sluice. No version of the change waits on a person
  in `boom accept --waiting`.

## The specs against the work

Each requirement and scenario of the change's twelve delta specs, and
the code and test that meet it.

### host-clients

- **A command opens no repository on a host that sluice host serves.**
  `main` hands every command to `asks::run` (`crates/sluice/src/asks.rs`)
  but `job`, `supervise`, `credential`, `host`, `daemon`, `hand-over` and
  `hook`, and refuses any other with "opens no repository itself" before
  it opens one (`crates/sluice/src/main.rs`). *Every command with no git
  on its path*: `no_command_but_a_job_opens_a_repository`
  (`tests/end_to_end/commands.rs`) runs 21 command lines with a
  recording `git`, `gh` and `wt` and asserts none is started by the
  command. `amend`, `equip`, `preview`, `branch` and `run` are not among
  its lines; each is an ask in `asks.rs`, and `init` and `pool` have
  tests of their own (below). *A usage refused before the repository*:
  `asks::run` refuses `submit --check` or `--status` with several
  worktrees first, asserted in the same test with the same words.
- **A pool's job keeps its own programs.** `main` opens a repository
  for `sluice job` alone, with its programs, as before.
- **The processes an agent's session starts are measured.** Not met by
  the branch, by the design: design.md's section The measure runs it
  after landing, with a release that holds the change installed on
  deneb, and writes `measure.md` in the archived change's folder. Tasks
  section 11 says the same. It is owed after landing.

### resident-reads

- **sluice host reads a worktree with no git process.** gix reads in
  `profiles/worktrunk/mod.rs`, `profiles/mod.rs`, `protect.rs`,
  `profiles/places/worktrees.rs`, `profiles/local_refs.rs` and
  `profiles/pushed_refs/transport.rs`, each compared with git's own
  output by `a_worktrees_session_reads_as_git_shows_it`,
  `a_worktrees_top_and_a_revision_read_with_no_git`,
  `a_hooks_folder_is_found_as_git_finds_it`,
  `a_places_entry_and_cleanness_read_as_git_shows_them`,
  `the_commit_that_landed_a_revision_is_found_with_no_git` and
  `a_remotes_address_and_header_read_as_git_reads_them`
  (`tests/end_to_end/git.rs`).
- **git stays a worker only where it reaches a remote or changes the
  repository.** `sluice_host_starts_git_only_to_reach_a_remote_or_change_the_repository`
  (`tests/end_to_end/resident.rs`).
- **A setup command is an ask of sluice host.** `forge check`, `init`
  and `pool check` are `Request::ForgeCheck`, `Request::Init` and
  `Request::PoolCheck` in `asks.rs`, run by `host_process/changes.rs`.
  `forge_check_runs_in_sluice_host` (`tests/end_to_end/forge.rs`),
  `init_actions_reads_origins_head_with_no_git`
  (`tests/end_to_end/commands.rs`),
  `pool_check_reads_aws_as_the_callers_profile`
  (`tests/end_to_end/aws.rs`).

### resident-subscriptions

- **A subscription follows a worktree.** The ask and line,
  `a_worktree_ask_and_line_read_as_written`
  (`host_process/subscription.rs`); the line with `branch`, `head`,
  `ahead`, `remotes`, and `repository` null for a folder in no
  repository, `a_followed_worktree_gets_its_line`
  (`tests/end_to_end/resident.rs`).
- **A worktree's line is read from file events and once a minute.** A
  commit, a landing from another worktree and an event that changes
  nothing, each sent once or not at all,
  `a_followed_worktree_gets_each_change_once`; the minute's read with no
  event, `a_worktree_with_no_event_is_read_once_a_minute`
  (`host_process/worktrees.rs`).
- **The watch command follows a worktree named on its input.**
  `the_watch_follows_a_worktree_named_on_its_input`
  (`tests/end_to_end/commands.rs`); the site's command reference gives
  both lines.

### place-release

- **A worktree sluice holds nothing for is released by the policy's
  release command; Nothing to release only where no release command is
  named.** The release asks `sluice host`, which reads the policy
  (`asks.rs`); `release_runs_the_policys_release_command_once` and
  `an_unheld_release_under_a_policy_that_cannot_be_read_runs_nothing`
  (`tests/cli.rs`) start `sluice host` first; `nothing to release` is
  asserted in `tests/end_to_end/commands.rs`. The two scenarios' cited
  tests, `an_unheld_worktrees_release_runs_its_release_command` in
  `tests/exec.rs` and `equip_adopts_nothing` in `tests/equip_tools.rs`,
  exist under neither name nor file; the citations were already stale
  in `openspec/specs/place-release/spec.md` on main, and the change
  carries them unchanged. The behaviour is tested under the names
  above and by `an_unheld_worktrees_release_runs_its_command_and_keeps_nothing`
  (`profiles/places/checkout_tests.rs`).
- **A worktree's release with no sluice host frees nothing.**
  `no_host_released` in `asks.rs` asks only a host that answers
  (`Client::found`, `command_if_answering`);
  `a_release_with_no_host_frees_nothing`
  (`tests/end_to_end/commands.rs`).

### worktrunk-submit

- **wt submit asks sluice host in its own process.**
  `wt_submit_starts_no_sluice` (`tests/end_to_end/commands.rs`), with a
  recording `sluice` and `wt`, for a waiting submit that lands and a run
  again that times out.
- **wt submit reads worktrunk's setting from its file.**
  `worktrunks_remove_is_read_from_its_file`
  (`profiles/worktrunk/mod.rs`).

### branch-protection

- **The hook's script starts sluice only to decide.**
  `the_shim_starts_sluice_only_to_decide` (`protect.rs`),
  `one_commit_starts_one_sluice_from_the_hook`
  (`tests/end_to_end/git.rs`).
- **sluice host finds a repository's hooks folder with no git.**
  `a_hooks_folder_is_found_as_git_finds_it`.

### plugin-guard

- **The guard asks sluice host; The guard starts no program for any
  other Bash call.** `plugins/sluice/scripts/guard.sh` reads its input
  with `read -d ''`, tests it with `[[ =~ ]]`, and `exec`s `sluice
  guard` on a match; `sluice_guard_refuses_a_push_to_main_with_no_git`
  (`tests/end_to_end/commands.rs`) and `plugins/sluice/tests/hooks.sh`.
- **The guard reads a pull request's base through sluice host.**
  `HostReads::pull_base` (`crates/sluice/src/guard.rs`) finds the base
  among the requests the forge state holds, and refuses where the policy
  takes pull requests and none is held; the parser's and judgment's
  cases are `guard::` unit tests.
- **The session start reads the protected branches through sluice
  host.** `plugins/sluice/scripts/session-context.sh` finds the worktree
  with shell tests, runs `sluice protect --list --json` once, and says
  the sluice is older on exit 64 or 2; `protect_lists_the_patterns_at_the_folders_head`
  and `hooks.sh`.

### plugin-board

- **The board reads the queue only through its watch; The board follows
  its worktree on its watch.** `register.tsx` spawns `sluice overview
  --json --watch --stdin` alone for the queue, with the input
  `add <folder>` and `worktree <folder>` (`board.ts`, `watchInput`).
- **The board runs no git.** The board's processes are that watch,
  `sluice submit <branch> --check --json` and `sluice --version`; no git.
- **The board reads a log's last lines itself.** `READ_MOST`, 4 MiB, and
  the last 20 lines in `board.ts`; `register.test.tsx`.

### herdr-watch, herdr-sidebar, herdr-status

- The watcher writes `worktree <folder>` and `remove <folder>` on its
  source's input and keeps each line in `$state/worktrees/`
  (`plugins/herdr/bin/watch.sh`); `forecast.sh` takes the head and the
  count from the kept line; `segment.sh` reads `segment/folders` and the
  repository's line with `read` and expansions alone; no script of the
  plugin starts git. `plugins/herdr/tests/run.sh` under sh and dash.

### forge-identity

- **forge check runs in sluice host.** `forge_check_runs_in_sluice_host`
  (`tests/end_to_end/forge.rs`).

## Outcome

**Not archived.** OpenSpec's own checks pass: every task is done and
the change validates under `--strict`. Read against the code, each
requirement of the specs has its code and its test, but for the
measure, which design.md runs after landing. The whole checks fail, so
the change goes back to its code stage:

1. `git::sluice_protect_and_its_hook_through_sluice_host`
   (`crates/sluice/tests/end_to_end/git.rs:1379`): a command of a sluice
   at `.git/host-sluice` starts `sluice host` from `.git/sluice`, which
   does not exist.
2. `plugin-herdr:test-sh`, "watch: a watcher stopped as its source
   starts leaves no process: the source outlived its watcher", under
   bash as `sh`.
3. The three tests of `tests/end_to_end/resident.rs` named above, which
   the failure cancelled, are to run in the next gate.
4. The sandbox's refusal of a name lookup by git, which a check under
   `network = "localhost"` should not make.
