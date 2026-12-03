# Verify: sluices-clients-reach-sluice-host-alone

The verify stage's report on `change/sluices-clients-reach-sluice-host-alone`,
cut from `main`, at `476bfa8ad`: the work at `e69598bbc` and this report.

## The whole checks

`sluice exec main` on `476bfa8ad`, from 23:31:31Z to 23:34:23Z:
**passed, exit 0.** sluice ran the checks the worktree's changes affect
since `2cb88a2` on main. It ended:

```
passed: 26 tasks (18 replayed)
recorded 8 results under their keys for 476bfa8
```

- `cli:test`: 1323 tests run, 1323 passed. Among them
  `profiles::checks::tests::two_equips_at_once_in_one_process_each_have_their_own_scratch`.
- `cli:tools`: 62 tests run, 62 passed (1 slow), 3 skipped.
- `cli:e2e`: every line `ok`, through S30.
- `conformance:test` (442 passed), `core:test` (188 passed),
  `store:test` (44 passed, 1 skipped), `forge-fake:test` (9 passed),
  `fakes:test` (18 passed), `seams:test` (5 passed), `forge:test`
  (2 passed), `plugin-board:test` (171 pass, 0 fail),
  `plugin-sluice:hooks` (0 failed), `plugin-sluice:lay-out` (0 failed),
  `plugin-herdr:test-sh` and `plugin-herdr:test-dash` (each group
  passed), `root:lint`, `root:format`, `root:changes`, `root:versions`,
  `root:screenshots-scene`, `nix:test`, `nix:typecheck`,
  `plugin-board:typecheck`, `plugin-board:validate`,
  `plugin-sluice:validate` and `plugin-herdr:manifest` passed.
- sluice replayed `cli:test`, `cli:tools`, `nix:typecheck` and
  `root:lint` with no result it had recorded, and ran them again; each
  passed.
- The run names no refusal by sluice's sandbox. The herdr plugin's
  tests skip the cases that need `ps`, which the sandbox does not let
  run, as they are written to.

This run was the stage's second. The first, on `e69598bbc` at 23:23:32Z,
exited 3 after eight seconds: `sluice: sluice's host process, sluice
0.112.4 (pid 3325), ended before the command did: the host process
closed the connection`. At 23:23:38Z a command of sluice 0.115.1 had
deneb's daemon of 0.112.4 start afresh in place
(`~/.local/state/sluice/host/log.1`). This is what the requirement "A
newer sluice's command has a daemon start afresh in place" of
`openspec/specs/host-daemon/spec.md` states, and the command whose host
process ended exits 3. Every task that finished in that run passed. The
orchestrator had the checks run again once the daemon answered as
0.115.1.

## OpenSpec

- **Tasks.** `openspec instructions apply --change
  sluices-clients-reach-sluice-host-alone --json` gives the state
  `all_done`: 54 tasks, 54 complete, 0 remaining.
- **Validation.** `openspec validate sluices-clients-reach-sluice-host-alone
  --strict`: "Change 'sluices-clients-reach-sluice-host-alone' is
  valid", exit 0.
- **Claims.** `boom show` gives each claim the change's specs cite as
  accepted at the version cited:
  `clients-never-fetch-or-start-a-tool@8aa9c57f19b2`,
  `residents-do-the-network-and-git-work@a2d68cf95ffe`,
  `reads-go-through-the-resident@69134e5825d7`,
  `a-refused-read-ends-no-watch@ea8e09104f65`,
  `one-subscription-per-plugin@57eb4dfbd366` and
  `a-worktrees-release-that-frees-nothing-writes-nothing-and-starts-no-host-process@654dbdd80fb0`.
  Task 1.1's guard decision is
  `the-guards-judgment-runs-in-sluice-host@b04938df0b0c`, accepted.

## Tasks 10.7 and 10.8

- **10.7.** The merge of main, `871aeab2a`, gives
  `two_equips_at_once_in_one_process_each_have_their_own_scratch`
  (`crates/sluice/src/profiles/checks.rs`) the call
  `moon_answers(Default::default())`, the one argument `moon_answers`
  takes. Its checks pass: the test in `cli:test`, and `root:lint`.
- **10.8.** `plugins/screenshots-scene.sh` writes a git configuration
  that names the scene's user and points `GIT_CONFIG_GLOBAL` at it
  (`e69598bbc`). `root:screenshots-scene` passed, and no line of it
  names a refusal by sluice's sandbox.

## The specs against the work

Each requirement of the change's twelve delta specs, and the code and
test that meet it. A scenario that says a client starts no program is
met by the code named; by the design's section The measure, the measure
on deneb after landing is the proof of the process count, and no test
counts the programs a command starts.

### host-clients

- **A command opens no repository on a host that sluice host serves.**
  `main` hands every command to `asks::run` (`crates/sluice/src/asks.rs`)
  but `job`, `supervise`, `credential`, `host`, `daemon`, `hand-over` and
  `hook` (`crates/sluice/src/main.rs`). *A usage refused before the
  repository*: `submit_check_takes_one_worktree`
  (`tests/end_to_end/commands.rs`).
- **A pool's job keeps its own programs.** `main` opens a repository
  for `sluice job` alone, with its programs.
- **The processes an agent's session starts are measured.** Not met by
  the branch, by the design: design.md's section The measure runs it
  after landing, once a release that holds the change is installed on
  deneb, as a step of the plan and no task of the code, and writes
  `measure.md` in the archived change's folder. Its rule is the second
  run's count the lower and no client starting git, `gh` or `wt`, with
  `jq` counted beside every other program. Owed after landing.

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
  (`tests/end_to_end/git.rs`). `transport.rs` reads the rewritten
  address with gix's remote and parses each pattern with
  `gix::url::parse` (task 2.8).
- **git stays a worker only where it reaches a remote or changes the
  repository.** *A round that lands*:
  `remote::sluice_submit_lands_on_the_remote`.
- **A setup command is an ask of sluice host.** `forge check`, `init`
  and `pool check` are `Request::ForgeCheck`, `Request::Init` and
  `Request::PoolCheck` in `asks.rs`, with `caller::set_up()` taking the
  tokens and AWS variables, run by `host_process/changes.rs`.
  `sluice_forge_check_starts_the_hosts_credential_command`
  (`tests/end_to_end/forge.rs`),
  `init_actions_runs_the_signer_from_origins_head`
  (`tests/end_to_end/commands.rs`),
  `pool_check_reads_aws_as_the_callers_profile`
  (`tests/end_to_end/aws.rs`).

### resident-subscriptions

- **A subscription follows a worktree.** The ask and line,
  `a_worktree_ask_and_line_read_as_written`; an `add` that keeps the
  follow, `an_add_keeps_the_folders_worktree_followed`
  (`host_process/subscription.rs`); the line, a commit, and a folder in
  no repository, `a_followed_worktree_gets_its_line` and
  `a_followed_worktree_gets_each_change_once`
  (`tests/end_to_end/resident.rs`).
- **A worktree is followed only in a repository sluice serves.**
  `host_process/worktrees.rs` sends one line with `set_up` false and
  ends the follow; `a_followed_worktree_gets_its_line`, with a folder of
  a repository with no sluice.
- **A worktree's read that fails ends no follow.** The last line with
  `error`, and a read again; `a_read_error_ends_no_follow`
  (`host_process/worktrees.rs`).
- **A worktree's line is read from file events and once a minute.**
  `a_followed_worktree_gets_each_change_once`, with a landing from
  another worktree and an event that changes nothing; the edge's one
  backstop, `the_backstop_reads_each_followed_worktree_once`
  (`host_process/worktrees.rs`).
- **The watch command follows a worktree named on its input.**
  `the_watch_follows_a_worktree_named_on_its_input`
  (`tests/end_to_end/commands.rs`); the site's command reference gives
  the input line and the output line, with `error` and `set_up`.

### place-release

- **A worktree sluice holds nothing for is released by the policy's
  release command; Nothing to release only where no release command is
  named.** The release asks `sluice host`, which reads the policy
  (`asks.rs`). `release_runs_the_policys_release_command_once` and
  `an_unheld_release_under_a_policy_that_cannot_be_read_runs_nothing`
  (`tests/cli.rs`) start `sluice host` first; `nothing to release` is
  asserted in `tests/end_to_end/commands.rs`;
  `an_unheld_worktrees_release_runs_its_command_and_keeps_nothing`
  (`profiles/places/checkout_tests.rs`). The two scenarios cite
  `an_unheld_worktrees_release_runs_its_release_command` in
  `tests/exec.rs` and `equip_adopts_nothing` in `tests/equip_tools.rs`,
  which exist under neither name nor file; the citations stand so in
  `openspec/specs/place-release/spec.md` on main, and the change keeps
  them as they are. The behaviour is tested under the names above.
- **A worktree's release with no sluice host frees nothing.**
  `a_release_with_no_host_frees_nothing`
  (`tests/end_to_end/commands.rs`): `no sluice host answers: nothing was
  released`, exit 0.

### worktrunk-submit

- **wt submit asks sluice host in its own process.**
  `wt_submit_lands_and_removes_the_worktree`
  (`tests/end_to_end/commands.rs`), for a run that times out and a
  waiting run again that lands; its `Tools` call `asks::run`, and the
  one program `profiles/worktrunk` starts is `wt remove`.
- **wt submit reads worktrunk's setting from its file.**
  `worktrunks_remove_is_read_from_its_file`
  (`profiles/worktrunk/mod.rs`).

### branch-protection

- **The hook's script starts sluice only to decide.** `protect::shim`
  reads its input with `read`, finds its folder with `${0%/*}`, starts
  the installed `sluice` only in `prepared` for `refs/heads/`, and
  hands the chained hook the whole input with `printf`;
  `a_chained_hook_gets_each_transaction_whole`
  (`tests/end_to_end/git.rs`), and the unit tests of `protect.rs`.
- **sluice host finds a repository's hooks folder with no git.**
  `a_hooks_folder_is_found_as_git_finds_it`, and
  `sluice_protect_and_its_hook_through_sluice_host`.

### plugin-guard

- **The guard and the session note wait for sluice host a few seconds
  at most.** `GUARD_WAIT` and `PROTECTED_WAIT`, three seconds each, in
  `asks.rs`; `guard` says an `Unanswered` ask on its standard error and
  exits 0, and the `Protected` read fails as exit 3;
  `an_ask_past_its_deadline_is_unanswered`
  (`host_process/client.rs`). `session-context.sh` adds no note on any
  exit but 64 or 2 without a `protected` document.
- **The guard asks sluice host; The guard starts no program for any
  other Bash call.** `plugins/sluice/scripts/guard.sh` reads its input
  with `read -d ''`, tests it with `[[ =~ ]]`, and `exec`s `sluice
  guard` on a match; `sluice_guard_refuses_a_push_to_main`
  (`tests/end_to_end/commands.rs`), the `guard::` unit tests, and
  `plugins/sluice/tests/hooks.sh`.
- **The guard reads a pull request's base through sluice host.**
  `HostReads::pull_base` (`crates/sluice/src/guard.rs`) finds the base
  among the requests the forge state holds, and refuses where the policy
  takes pull requests and none is held; the `guard::` unit tests.
- **The session start reads the protected branches through sluice
  host.** `session-context.sh` finds the worktree with shell tests, runs
  `sluice protect --list --json` once, and says the sluice is older on
  exit 64 or 2; `protect_lists_the_patterns_at_the_folders_head`
  (`tests/end_to_end/commands.rs`) and `hooks.sh`, whose cases "no note
  outside a worktree" and "an older sluice is said to need an upgrade"
  pass.

### plugin-board

- **The board reads the queue only through its watch; The board follows
  its worktree on its watch.** `register.tsx` spawns `sluice overview
  --json --watch --stdin` alone for the queue, with the input
  `add <folder>` and `worktree <folder>`; `register.test.tsx`.
- **The board runs no git.** The board's processes are that watch,
  `sluice submit <branch> --check --json`, `sluice status <id>` and
  `sluice --version`; `register.test.tsx` and `board.test.ts`.
- **The board reads a log's last lines itself.** `READ_MOST`, 4 MiB,
  and the last 20 lines in `board.ts`; `register.test.tsx`.

### herdr-watch, herdr-sidebar, herdr-status

- The watcher writes `worktree <folder>` and `remove <folder>` on its
  source's input and keeps each line in `$state/worktrees/`
  (`plugins/herdr/bin/watch.sh`); its `stop` turns globbing on and sets
  IFS back first; `forecast.sh` takes the head and the count from the
  kept line; `segment.sh` reads `segment/folders` and the repository's
  line with `read` and expansions alone; no script of the plugin starts
  git. `plugins/herdr/tests/run.sh` under sh and dash.

### forge-identity

- **forge check runs in sluice host.**
  `forge_check_takes_the_operators_token_from_the_command`
  (`tests/end_to_end/forge.rs`).

## Outcome

**Archived.** The whole checks pass, every task is done, the change
validates under `--strict`, and each requirement of its specs has its
code and its test, except the measure, which design.md runs on deneb
after landing and which writes `measure.md` in the archived change's
folder.
