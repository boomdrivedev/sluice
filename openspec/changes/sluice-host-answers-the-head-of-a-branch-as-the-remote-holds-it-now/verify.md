# Verify: sluice-host-answers-the-head-of-a-branch-as-the-remote-holds-it-now

Verified on `change/sluice-host-answers-the-head-of-a-branch-as-the-remote-holds-it-now`
at `12c9afbd4`, against `bolt/sluice-host-answers-heads-and-refreshes-on-request`
at `dcf902d41`.

## The gate's checks

`sluice exec bolt/sluice-host-answers-heads-and-refreshes-on-request`, run
once with no command: the checks for what the branch changed since
`dcf902d` on the bolt. It exited 0: 4 tasks passed, with their results
recorded for `12c9afb`.

| task | outcome |
|---|---|
| `root:format` | passed: 566 files formatted, 0 changed |
| `root:lint` | passed |
| `nix:typecheck` | passed: every case holds |
| `cli:count` | passed: 8 tests run, 8 passed, 870 skipped |

In `cli:count`, nextest marked `refresh::tests::refreshes_within_a_floor_make_one_fetch`
as `LEAK`. `.config/nextest.toml` sets `leak-timeout` to pass, because on
macOS a test's output pipe can be inherited by another test process that
nextest starts at the same time. Under `a-leaked-child-fails-its-test@9a82a5147ba6`,
the gate's real check for leaks is `tests/leaks.sh`, which wraps the task.
It found no process left behind, and the task exited 0.

As the stage's brief requires, nothing wider was run. The task proofs
outside the gate were not run by this stage: the other library tests, the
`end_to_end` test, the `plugin_docs` test and `vale`. They were checked
by reading what they assert, below.

## OpenSpec

- `openspec instructions apply --change … --json`: `state` is `all_done`,
  with 11 of 11 tasks complete.
- `openspec validate sluice-host-answers-the-head-of-a-branch-as-the-remote-holds-it-now --strict`:
  the change is valid.

## The tasks against the work

| task | where it stands |
|---|---|
| 1.1 | `Branches::on_remote` (`profiles/branches.rs`) opens a remote's `PushedRefs` once, and the private `pushed` and `pushed_refs` are replaced by it in `branches.rs` and `records.rs`. `refresh::refresh` chooses the remotes as D2 says, refuses a remote the repository lacks before any ask, and answers a branch that its policy keeps on this host from `LocalRefs::read` with nothing fetched. Tests: `a_refresh_fetches_each_remote_or_the_one_named`, `a_refresh_of_a_branch_gives_its_head_on_its_remote`, `a_branch_this_host_keeps_is_answered_with_nothing_fetched`. |
| 1.2 | `refresh::fetched` keeps the copy's `refused` from `fetches::copies` when the ask fails, and fails only where no words were kept. Test: `a_refused_refresh_gives_the_copy_its_age_and_the_words`, which checks that only the first of two refreshes calls `origin`, and that a refresh of the copies in the wait calls it no more. |
| 1.3 | `refreshes_within_a_floor_make_one_fetch` is in the `count` filter of `crates/sluice/moon.yml`, and it passed in the gate's `cli:count`. |
| 1.4 | `refresh::said` gives the document under `--json` whatever the exit, the text from the shared `overview::copy_line`, and the exits 0, 1, 2 and 3, with each refusal's words on stderr. Test: `a_refreshs_text_and_exit_say_what_it_found`. |
| 2.1 | `Command::Refresh`, with its help, examples and exits, is in `lib.rs`, and the command's telemetry names it `refresh`. `Request::Refresh` is in `protocol.rs`. `asks::change_request_from` turns the command into the request, so the request is sent as a change is sent. Test: `refresh_asks_sluice_host_with_its_folder_and_arguments`. |
| 2.2 | `profiles::forge_app` holds what `Bound::bind` used to do inline, and `host_process::refresh::bound` calls it too. `host_process/refresh.rs` resolves the folder as a read does, logs one line, and runs the act on the pool for blocking work, inside `caller::in_folder` and with no `changing` lock. Until it answers, it sends a line every `STILL_MAKING` through `changes::alive`. `host_process::answer` handles it after the claim, the hook's transaction and the guard, and before `no_queue::answer` and `protection::put`. `protection::asked` puts back no hook for it. Tests: `a_refresh_is_answered_while_a_pass_is_in_flight`, `a_slow_refresh_sends_a_line_every_ten_seconds`. |
| 2.3 | `sluice_refresh_brings_the_copy_up_and_gives_its_age` is in `tests/end_to_end/remote.rs`, against a bare remote with no host running at first, followed by the socket ask as flume makes it. |
| 2.4 | `reference/commands.md` gives the table row, the section `sluice refresh` (its forms, its document, its exits, the 10-second floor, the line every ten seconds, the socket ask with an example) and a refresh among the acts in "One-shot reads". |
| 2.5 | `guides/github.md` and `remote-branches.md` name `sluice refresh` where they named `git fetch`. |
| 2.6 | `using-sluice/SKILL.md` names `sluice refresh main` under "Seeing the queue", and tells an agent to run `sluice refresh <branch>` before merging after a conflict. |
| 3.1 | `boom show the-head-of-a-branch-is-asked-as-sluices-refresh-of-the-branch` prints version `6cd552a63362` proposed, with `sluice-host-alone-fetches-and-only-when-an-act-asks@8b34f363a28c` as its source. |

## The specs against the work

### remote-refresh

- **A refresh fetches each remote of the repository.**
  - "Another clone pushed main": tested by the `end_to_end` test, through
    the command against a bare remote.
  - "One remote named": `refresh` asks `upstream` alone, and the unit test
    counts no fetch of `origin`. The line `upstream as fetched at <began>`
    comes from `copy_line`, which `a_refreshs_text_and_exit_say_what_it_found`
    checks.
  - "A remote the repository lacks": `Refreshed::NoRemote`, made before
    any ask, names the remotes and exits 2.
  - "No sluice host runs": the command goes through `change_request`,
    which starts sluice host, and the `end_to_end` test checks that no
    host runs before and one runs after.
- **A refresh of a branch gives its head as its remote holds it now.**
  - "A branch another clone moved": the revision is `R2`, with the fetch's
    times, and the text is `main on origin at <R2> · origin as fetched at <began>`.
  - "A branch the remote lacks": `revision` is null, the text says
    `origin has no branch bolt/gone`, and the exit is 1.
  - "A repository with no queue on this host": in a repository with no
    `.config/sluice.toml`, `--remote origin` fetches and answers `main`.
    In sluice host, the refresh is answered before `no_queue::answer`.
- **A branch kept in this host's own refs is answered with nothing fetched.**
  - "A branch with no remote": `remote`, `began`, `ended` and `refused`
    are null, no remote is called, and the text and exit are as the spec
    says.
- **Refreshes within the floor share one fetch.**
  - "A burst of refreshes and a submit": 21 acts make one fetch and give
    one `began`, and the refresh a floor later makes a second fetch. The
    gate ran this test.
- **A refused remote gives the copy, its age and its words.**
  - "origin cannot be reached": both refreshes answer `R1` with the times
    of the answered fetch and git's words, and only the first calls the
    remote. Exit 3 and the words on stderr are checked in the text test.
- **sluice host answers a refresh with no wait for a round.**
  - "A round runs a long check": the refresh is answered while the pass is
    in flight and a change waits behind it, and the pass is counted once.
  - "A slow fetch": two lines, ten seconds apart, come before the answer.
  - Writes no record, puts back no hook, wakes no pass: the act binds
    `Branches` alone, `protection::asked` returns nothing for it, and the
    path calls no scheduler or index.
- **A resident asks the refresh on sluice host's socket.**
  - "flume's ask for a base": the `end_to_end` test says `hello`, sends
    the ask as JSON, and reads an `output` with the branch's document and
    code 0.

### reader-tick

- **sluice host asks a remote only for an act**: a refresh is among the
  acts. Reads still ask no remote (`reads_call_no_remote` and
  `under_load_a_repository_asks_its_remote_only_for_an_act` passed in the
  gate), and the refresh is reached only through `Request::Refresh`.

## Verdict

The gate passes, OpenSpec validates the change strictly, all tasks are
done, and the work meets each requirement and scenario. The change is
ready to archive.
