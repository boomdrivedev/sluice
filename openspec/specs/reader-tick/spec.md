# reader-tick Specification

## Purpose
What one tick of a reader, a pass of `sluice run` or a tick of the overview
watch that reads for its host, reads and starts, so that a reader with
nothing to do costs its host nothing a person can measure (129, 135).

## Requirements

### Requirement: A tick fetches a branch only to act on it

A tick SHALL read every branch on a remote, and the records the remote
keeps, as the last ask of that remote left them. Only an act SHALL ask
the remote (see "sluice host asks a remote only for an act") (121, 129).

#### Scenario: A branch on a remote moved there and nothing in play

- **WHEN** `main` lands on `origin`, nothing is queued, and another host
  lands on `origin`'s `main`
- **THEN** a watch shows `main` at its revision as last fetched, and the
  next submission asks `origin` before its round forms anything (121)

### Requirement: A branch's policy is read once per revision

A reader SHALL read a branch's policy at a revision once, and SHALL read
it again only once the branch's revision has changed; every round, idle
check, intake and overview of a pass that reads the policy at a revision
already read SHALL take what was read then, its refusal included. A
policy read at no revision a branch still names MAY be forgotten (56,
129).

#### Scenario: Policy read once while the revision stands

- **WHEN** `sluice run --rounds 6` passes over an idle `main` whose
  revision stands
- **THEN** `main`'s policy is read from git once, at its first pass

#### Scenario: Policy read again once the branch moves

- **WHEN** `main` moves to a revision whose policy sets `parallel = 4` while
  a watch is running
- **THEN** the watch's next line shows `main` testing up to 4 at once

#### Scenario: A refused policy stays refused at its revision

- **WHEN** `main`'s revision holds a policy sluice refuses, and `sluice
  run` passes over it three times
- **THEN** each pass says `main` passed by in the same words as today, the
  words said once as today, and the policy is read from git once

### Requirement: A folder's hooks folder is found once

`sluice host` SHALL find the hooks folder of a folder that a request
names one time, and SHALL keep it while it runs. A request that names
the folder while that finding goes SHALL wait for the finding and SHALL
start no git of its own. No git of a finding SHALL start after the
requests that name its folder are answered (129, 135, rule core.31). A
finding that fails SHALL NOT be kept.

#### Scenario: Two requests name one folder at the same time

- **WHEN** a watch's subscription and `sluice run --rounds 1` name one
  repository at the same time, and git on the path counts every start
- **THEN** git starts for the hooks folder only in one finding, and
  `sluice run --rounds 6` after them starts no git

#### Scenario: A finding that fails is found again

- **WHEN** a request names a folder that is in no repository, and the
  folder becomes a repository
- **THEN** the next request that names it finds its hooks folder

### Requirement: A worker that could not start is said once for each cause

Where the host process cannot bind a worker for a repository, it SHALL
log the cause one time. A command's ask SHALL bind the repository
again. Where that binding is refused for the same cause, the host
process SHALL log nothing more. After a worker binds the repository, a
later refusal SHALL be logged again (87, 129).

#### Scenario: Two asks, one cause

- **WHEN** the host's settings name a system that the host is not, a
  `--no-wait` submit queues work in the repository, and `sluice step
  main` runs after it
- **THEN** the host process's log holds `this host claims no run of it`
  for the repository one time

### Requirement: A refused ask waits, and leaves each branch read as last fetched

When an ask of a remote is refused, every branch on that remote SHALL be
read as last fetched and said to be so, in the remote's words, or in
sluice's own where the ask failed for a cause of sluice's, until an ask
is answered. The remote SHALL go unasked for one floor counted from the
end of the refused call, each further refusal in a row doubling the
wait, to a minute at most, and an answered ask SHALL set it back to the
floor. An act within the wait SHALL get the refusal (80, 133).

#### Scenario: The remote refuses an act's ask

- **WHEN** `main` and `release` have signers and are on `origin` and a
  round's ask of `origin` is refused
- **THEN** the watch's line shows both branches as last fetched, each
  saying it could not refresh, in the remote's words

#### Scenario: Refusals in a row

- **WHEN** `origin` refuses each ask, and acts keep asking it
- **THEN** it is asked again one floor after the end of the first
  refusal, two floors after the end of the second, four after the end of
  the third, and a minute after the end of each one after, and once it
  answers, one floor after its answer began
  (`refusals_in_a_row_double_the_wait_to_a_minute` in
  `crates/sluice/src/profiles/fetches.rs`)

#### Scenario: A refusal that takes long to come

- **WHEN** `origin` takes 30 seconds to refuse an ask, and acts ask it
  again 5 seconds and then 10 seconds after the refusal came
- **THEN** the act 5 seconds after gets the refusal and no call is made,
  and the act 10 seconds after makes one call
  (`a_refusals_wait_counts_from_its_end` in
  `crates/sluice/src/profiles/fetches.rs`)

#### Scenario: An ask that fails for a cause of sluice's

- **WHEN** an ask of `origin` fails before the remote answers, for a
  cause of sluice's own
- **THEN** the failure stands in its own words, as a refusal of the
  remote's does, and holds an ask back for the floor; once the floor
  passes, nothing is held back, and once an ask is answered, nothing
  stands (`a_refusal_of_sluices_own_keeps_its_words` in
  `crates/sluice/src/profiles/fetches.rs`)

### Requirement: sluice host asks a remote only for an act

sluice host SHALL ask a repository's remote only for an act: a submit, a
refresh, the intake of a pull request, `sluice step`'s round, a round
that writes a combination the records lack or a landing, the push of a
landing, and the ask of a round that waits on a verdict that another
host or system signs or on a claim that another host holds. No tick,
backstop, look, watch, wait, end of a wait, forecast or read SHALL ask
it (`sluice-host-alone-fetches-and-only-when-an-act-asks@8b34f363a28c`).

#### Scenario: Ten minutes under load

- **WHEN** `main` has signers and is on a remote, with two submissions
  under test in runs this host holds, as `main`'s `parallel = 2` lets
  it, one queued behind them and a pull request the intake took in; a
  watch and a wait follow the repository; another branch's records
  cannot be read; and for ten minutes a file event comes every 100
  milliseconds, and each second a read, a look, a status, a forecast and
  a wait's step on each queued submission
- **THEN** no remote is called
  (`under_load_a_repository_asks_its_remote_only_for_an_act` in
  `crates/sluice/src/host_process/tasks.rs`)

#### Scenario: The landing asks a remote that refuses slowly

- **WHEN** the runs under test end while the remote refuses each call,
  each call taking twenty seconds, for three minutes, and then answers
- **THEN** the round that lands calls the remote, no two calls are under
  way at once, each begins a floor or more after the last began, and
  nothing lands while it refuses; once it answers and the wait passes,
  the landing is made
  (`under_load_a_repository_asks_its_remote_only_for_an_act` in
  `crates/sluice/src/host_process/tasks.rs`)

### Requirement: No timer but the refresh of the copies and the early check asks a remote

The refresh of the copies, where the host's settings turn it on, and
the early check for conflicts, unless the host's settings turn it off,
SHALL each ask a remote on its timer, as copy-refresh and conflict-check
say, and no other timer SHALL ask one
(`sluice-host-alone-fetches-and-only-when-an-act-asks@bc314639bc63`,
item 5).

#### Scenario: The two timers left unset

- **WHEN** the host's settings leave the refresh of the copies and the
  early check unset, sluice holds no worktree with work, and sluice host
  runs for an hour on a paused clock with no act
- **THEN** no remote is asked
  (`with_the_refresh_off_no_clone_is_fetched` in
  `crates/sluice/src/host_process/clones.rs`;
  `the_early_check_asks_each_branch_once_an_interval`, its third
  repository, in `crates/sluice/src/host_process/conflicts.rs`)

#### Scenario: The two timers turned off

- **WHEN** the host's settings leave the refresh of the copies unset and
  hold `[conflicts] early_check = false`, and sluice host runs for an
  hour on a paused clock with no act
- **THEN** no remote is asked
  (`with_the_refresh_off_no_clone_is_fetched` in
  `crates/sluice/src/host_process/clones.rs`;
  `with_the_early_check_off_no_worktree_is_checked` in
  `crates/sluice/src/host_process/conflicts.rs`)

### Requirement: Asks within the floor make one call

An ask SHALL fetch every branch of the remote, the submitted heads, the
combinations and the refs that name the branches' leads in one call. An
ask while a call is under way, or within the floor of 10 seconds after
one began, SHALL get that call's answer and make none
(`a-remote-is-asked-once-a-tick-and-an-idle-one-once-a-minute@9a7d29380509`).

#### Scenario: Twenty acts within a floor

- **WHEN** twenty acts ask `origin` within one floor, then acts ask it a
  floor apart
- **THEN** the twenty make one call, and each act a floor apart one
  (`acts_within_a_floor_make_one_call` in
  `crates/sluice/src/profiles/fetches.rs`;
  `an_ask_fetches_every_branch_and_the_records_in_one_call` in
  `crates/sluice/src/profiles/pushed_refs.rs`)

#### Scenario: A head that comes within the floor

- **WHEN** another host pushes a submitted head within the floor of this
  host's last ask
- **THEN** the first round past the floor brings it, in one call
  (`a_head_that_comes_within_the_floor_is_fetched_at_the_floors_end` in
  `crates/sluice/src/host_process/tasks.rs`)

#### Scenario: Reads between asks

- **WHEN** a host reads `main` on `origin` and the list of branches,
  every 100 milliseconds for ten minutes
- **THEN** none of them calls `origin` (`reads_call_no_remote` in
  `crates/sluice/src/profiles/branch_git/tests.rs`)

### Requirement: An ask sets the remote's HEAD where the host has none

Where the host has no `refs/remotes/<remote>/HEAD`, an ask SHALL read the
remote's HEAD, with `git ls-remote --symref`, one time in each hour at
most for the repository, and SHALL point that ref at the branch it names,
as `git remote set-head` does, since a fetch with refspecs of its own
sets none
(`sluice-host-alone-fetches-and-only-when-an-act-asks@6356e2d574f7`).

#### Scenario: A clone with no HEAD of its remote

- **WHEN** a host's clone has no `refs/remotes/origin/HEAD`, and acts ask
  `origin` for more than an hour
- **THEN** the first ask reads `origin`'s HEAD and sets the ref to
  `origin/main`, and no ask within the hour after reads it again
  (`the_remotes_head_is_read_once_an_hour_where_unset` in
  `crates/sluice/src/profiles/pushed_refs.rs`)

### Requirement: The gate counts the calls to a remote under load

Every branch's gate SHALL run the tests that count a repository's calls
to its remote on a paused clock, those this spec names, among each
crate's tests, in `cli:test` and `core:test`, tagged `check-fast`
(`a-host-fetches-only-for-an-act-even-under-load@c0d95988d7a2`).

#### Scenario: A landing runs the count

- **WHEN** a submission to `main` is tested by its gate
- **THEN** the gate's run includes `cli:test` and `core:test`, which run
  every test of the count

### Requirement: The cloud's asks of previews wait out a refusal

sluice host SHALL take none of the cloud's asks of a repository's
previews while a refused ask of the repository's remote holds asks of it
back, within the wait after the refusal, or while a hold of the remote's
remote host holds asks of it back, until the hold ends, and SHALL take
them once the wait or the hold passes, when a preview's own fetch asks
the remote again
(`sluice-host-alone-fetches-and-only-when-an-act-asks@34b95f7bcec1`,
item 4).

#### Scenario: A refusal's wait

- **WHEN** an ask of `origin` is refused, and the cloud has asked for a
  preview of the repository
- **THEN** the repository's remote holds asks back within the wait
  after the refusal, so no ask of the preview is taken, and holds
  nothing back once the wait passes, the refusal still standing until
  an ask is answered
  (`a_refused_ask_holds_asks_back_for_its_wait` in
  `crates/sluice/src/profiles/branches.rs`)

#### Scenario: A hold of the remote host

- **WHEN** `o/a` and `o/b` each have `origin` on `https://github.com/`,
  an act's fetch of `o/a` is refused for its rate, and the cloud has
  asked for a preview of `o/b`
- **THEN** `o/b`'s `origin` holds asks back while `github.com` is held,
  with the hold's refusal naming `github.com`, so no ask of `o/b`'s
  preview is taken; and before `o/a`'s refusal it held nothing back
  (`a_hold_of_the_remote_host_holds_asks_back` in
  `crates/sluice/src/profiles/pushed_refs.rs`)

### Requirement: The count drives sluice host's own code

The count under load SHALL drive sluice host's own scheduler, pass,
look, wait and pull request intake, never a stand-in for one, and SHALL
make each call to the remote through a fetcher of sluice host's own, so
that it counts calls and not asks
(`a-host-fetches-only-for-an-act-even-under-load@19964faff924`;
`sluice-host-alone-fetches-and-only-when-an-act-asks@34b95f7bcec1`,
item 13).

#### Scenario: A pass that asks

- **WHEN** sluice host's pass is made to ask the remote at each pass
- **THEN** the count fails within the first floor of its load
  (`under_load_a_repository_asks_its_remote_only_for_an_act` in
  `crates/sluice/src/host_process/tasks.rs`)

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

### Requirement: A refusal of a remote host's sign-in or rate holds back every repository on it

When the remote refuses a fetch's sign-in or its rate, no repository
whose remote is on the same remote host SHALL be fetched until the
refused repository's wait ends. An act's ask of one SHALL then make no
call, and SHALL get its copy as last fetched and a refusal in the
remote's words, naming the remote host and when the hold ends; its own
last fetch and wait SHALL stay as they were
(`sluice-host-alone-fetches-and-only-when-an-act-asks@34b95f7bcec1`).

#### Scenario: GitHub refuses one repository's rate

- **WHEN** `o/a` and `o/b` each have `origin` on `https://github.com/`,
  an act's fetch of `o/a` is refused with `The requested URL returned
  error: 429`, and an act asks `o/b`'s `origin` within `o/a`'s wait
- **THEN** `o/b`'s ask makes no call, and its answer names `github.com`
  held until `o/a`'s wait ends, with the remote's words; the first act
  that asks `o/b` after that makes one call
  (`a_refused_sign_in_or_rate_holds_every_repository_on_its_host` in
  `crates/sluice/src/profiles/fetches.rs`)

#### Scenario: GitHub refuses the sign-in

- **WHEN** an act's fetch of `o/a` on `https://github.com/` is refused
  with `fatal: Authentication failed for 'https://github.com/o/a/'`
- **THEN** `o/b` on `github.com` is held as for a refusal of the rate,
  and an act's ask of a repository on `git.example.org` makes its call

### Requirement: A refusal of the sign-in or the rate is read from git's words

A refused fetch SHALL be a refusal of the sign-in where git says
`Authentication failed`, `could not read Username`, `could not read
Password`, `Invalid username or password`, `Permission denied
(publickey)` or an HTTP 401, and a refusal of the rate where git says an
HTTP 429 or a rate limit, in any case. The remote host SHALL be the host
the remote's address names when the fetch began, its user and port left
out.

#### Scenario: An address over SSH

- **WHEN** `o/a`'s `origin` is `git@github.com:o/a.git`, `o/b`'s is
  `https://github.com/o/b`, and `o/a`'s fetch is refused with
  `Permission denied (publickey).`
- **THEN** `o/b` is held, as on the same remote host `github.com`
  (`a_refusals_remote_host_is_read_from_the_address` in
  `crates/sluice/src/profiles/fetches.rs`)

#### Scenario: A rate limit in the remote's words

- **WHEN** `o/a`'s fetch is refused with `remote: API rate limit
  exceeded` and an HTTP 403
- **THEN** every repository on `github.com` is held

### Requirement: A refusal of one repository holds that repository alone

A refused fetch that git's words do not say is of the sign-in or the
rate, `Repository not found`, an HTTP 404 and an HTTP 403 that names no
rate among them, SHALL hold back only the repository it fetched, for its
own wait.

#### Scenario: A repository not found

- **WHEN** `o/a` and `o/b` each have `origin` on `https://github.com/`,
  an act's fetch of `o/a` is refused with `remote: Repository not
  found.`, and an act asks `o/b`'s `origin` within `o/a`'s wait
- **THEN** `o/b`'s ask makes one call
  (`a_refusal_of_one_repository_holds_it_alone` in
  `crates/sluice/src/profiles/fetches.rs`)

### Requirement: Every sluice host of the user honours a hold, and a restart keeps it

A hold of a remote host SHALL be honoured by every sluice host process
of the user on the host until it ends, a process started after the hold
began among them.

#### Scenario: sluice host starts again within a hold

- **WHEN** `github.com` is held after `o/a`'s fetch was refused for its
  rate, and sluice host stops and starts again within the hold
- **THEN** an act's ask of `o/b` on `github.com` makes no call until the
  hold ends, and makes one after it
  (`a_hold_is_kept_across_a_restart` in
  `crates/sluice/src/profiles/fetches.rs`)

### Requirement: A wait the remote's words name is kept where it is longer

Where a refused fetch's words name a wait, as `Retry-After: <seconds>`,
`retry after <n> seconds` and `try again in <n> minutes` do, the remote
SHALL go unasked for that wait where it is longer than the wait after
refusals in a row, past the minute that wait reaches, and a hold of the
remote host SHALL last as long. A named wait that is shorter SHALL
change nothing.

#### Scenario: The remote names five minutes

- **WHEN** `origin` refuses an act's fetch with `remote: rate limit
  exceeded, try again in 5 minutes`, and acts keep asking it
- **THEN** no call is made for five minutes, each ask in them gets the
  refusal, and the first ask after them makes one call
  (`a_wait_the_remote_names_is_kept_where_it_is_longer` in
  `crates/sluice/src/profiles/fetches.rs`)

#### Scenario: The remote names a shorter wait

- **WHEN** `origin` refuses an act's fetch for the first time, with
  `Retry-After: 3`
- **THEN** `origin` goes unasked for one floor, as for a refusal that
  names no wait

### Requirement: At most 4 reads of a remote run at one time on a host

sluice SHALL run at most 4 reads of a remote at one time on a host,
fetches and listings of every repository, across every sluice host
process of the user. A fifth SHALL wait for one to end, for as long as
a try may take, and a wait past that SHALL be a try the remote never
judged, which the retry policy tries again. A push SHALL NOT wait for
one (`sluice-host-alone-fetches-and-only-when-an-act-asks@34b95f7bcec1`).

#### Scenario: Six acts on six repositories at one time

- **WHEN** acts on six repositories ask their remotes at one time, and
  each fetch takes a second
- **THEN** no more than 4 fetches run at any one time, and each of the
  six asks is answered
  (`at_most_four_reads_of_a_remote_run_at_one_time_on_a_host` in
  `crates/sluice/src/profiles/fetches.rs`)

#### Scenario: A landing while four reads run

- **WHEN** four reads of remotes run on the host and a round pushes a
  landing
- **THEN** the push runs at once, and a fetch asked then waits for one
  of the four reads to end
  (`a_push_waits_for_no_read_of_a_remote` in
  `crates/sluice/src/profiles/pushed_refs.rs`)

### Requirement: After a restart the wait resumes from the saved record of each fetch, and the first ask fetches

sluice host SHALL keep, for each repository and remote, when its last
fetch began and ended, answered or refused, the refusals in a row, and
the end of a wait the remote named. After a restart, an ask within the
wait of a refused fetch SHALL get its refusal, with no call, and the next
refusal SHALL double the wait from the refusals kept. The first act's ask
after a restart SHALL take no answer from before it, since the process does
not know which repository that fetch went to. The asks within the floor of
its own call SHALL join it.

#### Scenario: A restart within the floor

- **WHEN** an act's fetch of `origin` is answered, sluice host starts
  again, and an act asks `origin` within the floor after that fetch
  began
- **THEN** the ask makes one call, and an ask within the floor after it
  makes none
  (`the_wait_resumes_after_a_restart_and_the_first_ask_makes_a_call` in
  `crates/sluice/src/profiles/fetches.rs`)

#### Scenario: A restart within the wait

- **WHEN** `origin` refused three fetches in a row, and sluice host
  starts again one floor after the third
- **THEN** asks of `origin` make no call until the third's wait of four
  floors ends, each getting the refusal, and a fourth refusal after it
  waits a minute

### Requirement: A round that waits on this host asks nothing

A round SHALL ask no remote where its combinations wait only on runs
that this host holds, on a hold until a deeper combination's verdict, or
behind another combination in the chain. The verdict of a run that this
host holds SHALL be read with no ask; the round asks only where that
verdict has it write a combination or a landing
(`a-host-fetches-only-for-an-act-even-under-load@19964faff924`).

#### Scenario: A combination behind one under test

- **WHEN** `main` is on `origin`, a combination passed behind one under
  test in a run this host holds, and rounds of `main` run every second
  for ten minutes
- **THEN** no round asks `origin` until the run ends, and the round that
  lands after it asks `origin` once
  (`a_round_behind_a_combination_under_test_asks_nothing` in
  `crates/sluice-core/src/step.rs`)

#### Scenario: A combination under a hold

- **WHEN** `main` is on `origin`, and a passed submission waits under a
  hold to land with a deeper combination under test in a run this host
  holds
- **THEN** no round asks `origin` while the hold stands, and the round
  that lands once the hold runs out asks `origin` once
  (`a_round_under_a_hold_asks_nothing_until_it_lands` in
  `crates/sluice-core/src/step.rs`)

#### Scenario: A failed verdict of this host's run

- **WHEN** `main` is on `origin`, a run this host holds fails its
  combination, and the round that reads the verdict forms the queue
  again without the blamed submission
- **THEN** that round asks `origin` once, before it writes the new
  combination, and no round before it asks
  (`a_round_asks_only_where_its_own_verdict_has_it_form` in
  `crates/sluice-core/src/step.rs`)

### Requirement: A round that waits on another host or system asks once a minute

A round whose combinations wait on a run that another host holds, or
that only a system this host does not run may take, SHALL ask the remote
only where this host last fetched it a minute ago or more. A round that
would lapse another host's claim SHALL ask once when the claim's bound
passes, and SHALL lapse it only where that ask shows no newer sign of
life. Where the ask is refused, it SHALL lapse nothing
(`a-claim-lapses-only-when-its-holder-shows-no-sign-of-life@d68023230433`).

#### Scenario: Another host's run

- **WHEN** `main` has signers and is on `origin`, its one combination is
  under test in a run that another host holds, and rounds of `main` run
  every second for ten minutes
- **THEN** `origin` is called one time in each minute of the ten, and no
  more (`a_round_waiting_on_another_hosts_verdict_asks_once_a_minute` in
  `crates/sluice-core/src/step.rs`)

#### Scenario: sluice host starts again within the minute

- **WHEN** this host's fetch of `origin` was answered, and sluice host
  starts again 20 seconds later, with `main`'s one combination under
  test in a run that another host holds
- **THEN** `main`'s rounds call `origin` no sooner than a minute after
  that fetch began (`an_ask_older_than_its_age_makes_no_call` in
  `crates/sluice/src/profiles/fetches.rs`)

#### Scenario: A claim whose bound passes

- **WHEN** another host holds a run of `main`, it is not connected, and
  rounds of `main` run every second
- **THEN** the round at which the bound passes asks `origin` once and
  lapses the claim, and where the host is connected again by then, it
  lapses nothing and no round asks again for the claim until the bound
  passes once more (`a_round_asks_once_when_a_claims_bound_passes` in
  `crates/sluice-core/src/step.rs`)

#### Scenario: The claim's ask is refused

- **WHEN** another host's claim on a run of `main` passes its bound, and
  the round's ask of `origin` is refused
- **THEN** the round lapses nothing, and this host shows that it is
  alive as it does in a round that does not act
  (`a_refused_ask_lapses_no_claim` in `crates/sluice-core/src/step.rs`)

### Requirement: A look, a watch and the end of a wait fetch nothing and push nothing

A look, a watch's opening, a wait's step and the end of a wait SHALL
call no remote and push nothing. The reading each makes SHALL be a look,
which runs no round, and the worker's passes at its own tick SHALL go on
as before. Where sluice host passes only when asked, a follower's ask
SHALL be a pass, as before
(`a-read-of-sluice-changes-nothing@0da3064ddbf7`).

#### Scenario: A wait and a watch while work is in play

- **WHEN** a worker holds a repository with a combination under test in
  a run this host holds, and between two of the worker's ticks a watch
  opens and a wait takes a step and then ends
- **THEN** each reading they make is a look, and no pass begins until
  the worker's next tick
  (`a_reads_reading_is_a_look_and_runs_no_round` in
  `crates/sluice/src/host_process/tasks.rs`)

#### Scenario: A look at a held landing

- **WHEN** a repository's one work is a landing the forge refused, and
  sluice host looks at it
- **THEN** the look pushes nothing and asks `origin` nothing, and the
  worker's pass at the minute's backstop has the branch's round push it
  (`a_look_pushes_no_held_landing` in
  `crates/sluice/src/host_process/index.rs`;
  `a_held_landing_has_the_backstop_take_a_pass` in
  `crates/sluice/src/host_process/tasks.rs`)

### Requirement: The refresh of the copies asks each clone once in each interval, spread across it

Where the host's settings turn on the refresh of the copies, sluice host
SHALL ask each clone under the root one time in each interval, and SHALL
spread the asks across the interval, so they do not start together. A
clone whose last answered fetch an act made within the interval, a
refresh among the acts, SHALL not be asked by the refresh of the copies
in that interval
(`sluice-host-alone-fetches-and-only-when-an-act-asks@8b34f363a28c`,
item 5).

#### Scenario: Four clones in an hour

- **WHEN** the refresh of the copies is on with an interval of 4
  minutes, the root holds four clones, and sluice host runs for an hour
  on a paused clock with no act
- **THEN** each clone's remote is asked 15 times, and no two asks start
  within a minute of each other
  (`the_refresh_asks_each_clone_once_an_interval_spread_across_it` in
  `crates/sluice/src/host_process/clones.rs`)

#### Scenario: A clone an act just fetched

- **WHEN** the refresh of the copies is on with an interval of 5
  minutes, and an act fetches a clone's remote one minute before the
  refresh of the copies would ask it
- **THEN** the refresh of the copies does not ask that clone in that
  interval, and asks it in the next
  (`the_refresh_passes_over_a_clone_an_act_fetched_within_the_interval`
  in `crates/sluice/src/host_process/clones.rs`)

### Requirement: The early check asks each branch it checks against once in each interval

While the early check for conflicts is on, sluice host SHALL ask the
remote of each branch that a worktree with work is checked against one
time in each interval, and not where an act's answered fetch of it began
within the interval. A branch in this host's own refs SHALL need no ask.
It SHALL ask nothing for a repository with no such worktree
(`sluice-host-alone-fetches-and-only-when-an-act-asks@bc314639bc63`,
item 5).

#### Scenario: Two worktrees against one branch for an hour

- **WHEN** the early check is on with an interval of 5 minutes, two
  worktrees with work are held against `main` on `origin`, a third
  repository holds no worktree with work, and sluice host runs for an
  hour on a paused clock with no act
- **THEN** `origin` is asked 12 times, and the third repository's
  remote is asked nothing
  (`the_early_check_asks_each_branch_once_an_interval` in
  `crates/sluice/src/host_process/conflicts.rs`)

#### Scenario: A worktree at a following branch's head alone

- **WHEN** the early check is on, and the only worktree with work held
  against `main` is at the head of `bolt/x`, which follows `main`
- **THEN** `main`'s remote is asked nothing
  (`a_worktree_at_a_following_branchs_head_is_passed_over` in
  `crates/sluice/src/host_process/conflicts.rs`)

### Requirement: The count takes the refresh of the copies and the early check

The count of the calls to a remote under load, in `cli:test`, SHALL run
the tests that this spec names for the refresh of the copies and the
early check for conflicts, each on a paused clock, beside the tests it
runs already
(`a-host-fetches-only-for-an-act-even-under-load@19964faff924`).

#### Scenario: The count's tests

- **WHEN** `cli:test` runs
- **THEN** it runs
  `the_refresh_asks_each_clone_once_an_interval_spread_across_it`,
  `the_refresh_passes_over_a_clone_an_act_fetched_within_the_interval`,
  `with_the_refresh_off_no_clone_is_fetched`,
  `the_early_check_asks_each_branch_once_an_interval`,
  `with_the_early_check_off_no_worktree_is_checked`,
  `the_early_check_left_unset_checks_each_worktree_with_work` and
  `a_worktree_at_a_following_branchs_head_is_passed_over`, and each
  passes
  (`cli:test` in `crates/sluice/moon.yml`)

### Requirement: A tick with nothing in play starts no process

In a repository where nothing is in play, no submission queued or under
test, no place to release and no preview to drop, a pass of the host
process after its first, at its own tick or a follower's ask, SHALL
start no process, no git, credential helper or other command (129, 135).
A follower SHALL start none of its own.

#### Scenario: sluice run in a set-up repository with nothing queued

- **WHEN** a repository's `main` holds `.config/sluice.toml`, its
  records hold one landed submission and nothing queued, and git on the
  path counts every start
- **THEN** `sluice run --rounds 6` starts git exactly as many times as
  `sluice run --rounds 1`, the host process's starts counted with its
  own

#### Scenario: A watch of a set-up repository with nothing queued

- **WHEN** the same repository is watched by `sluice overview --json
  --watch`, which the host process reads for, with git on the path
  counting every start
- **THEN** once the watch has printed its first line, git starts no more
  while it goes on watching

#### Scenario: A branch on a remote

- **WHEN** `main` lands on `origin`, nothing is queued, and git counts
  every start
- **THEN** `sluice run --rounds 6` starts git exactly as many times as
  `sluice run --rounds 1`, and fetches nothing

#### Scenario: A branch that takes pull requests between discoveries

- **WHEN** `main` takes pull requests, none is open, the host's
  discovery interval is a minute, and `sluice run --rounds 6` passes
  within it
- **THEN** it starts git exactly as many times as `sluice run --rounds
  1` and asks GitHub nothing after its first pass

#### Scenario: Held worktrees are named without git

- **WHEN** a worktree has `main` checked out and a watch follows the
  host process, with git counting every start
- **THEN** each line the watch prints names that worktree under
  `sessions` as before, and git starts no more after its first line

### Requirement: A tick with nothing in play reads only what tells it of a change

A tick in a repository where nothing is in play SHALL read nothing but
the records' list of branches, the version of each branch's records and
each branch's revision, as the host holds them, and sluice's own state
of the host's places, previews and runs. It SHALL read a branch's
records whole only once their version moved since it last read them (26,
129).

#### Scenario: Records read again once they moved

- **WHEN** `sluice run` passes three times over an idle `main`, then a
  submission is written to `main`'s records by another process, then it
  passes again
- **THEN** it reads `main`'s records whole at its first pass and at the
  pass after the submission, and only their version between, and the
  submission is queued at that pass as it is today

### Requirement: sluice host reads a repository when another host writes of it

`sluice host` SHALL read a repository when its drive's store brings an
event of another host that names it, and each repository of a drive in
the cloud when who is connected changes, without waiting for the
minute's look
(`residents-learn-of-change-from-events-and-poll-once-a-minute-as-a-backstop@3d0e00e2473a`).
Events that come together SHALL make one reading. This host's own events
SHALL wake no reading, and a look SHALL ask no remote.

#### Scenario: Work submitted on another host

- **WHEN** host A submits to `main` while host B, on the same drive, has
  nothing in play
- **THEN** B reads the clones of that repository as the event comes in,
  and of no other, and A hears nothing of its own event
  (`work_submitted_on_one_computer_is_news_to_the_other_alone` in
  `crates/sluice-store/tests/store/two_hosts.rs`)

#### Scenario: A host comes back with hundreds of events

- **WHEN** 300 events of another host that name one repository come in
  together
- **THEN** the repository is read once for all of them
  (`an_event_of_another_host_has_its_idle_repository_read_at_once` in
  `crates/sluice/src/host_process/tasks.rs`)

#### Scenario: A lead goes away

- **WHEN** the host that leads `main` is connected no more while its work
  waits
- **THEN** the other host hears of it at the change of who is connected,
  with no event (`a_lead_that_went_away_is_news_with_no_event` in
  `crates/sluice-store/tests/store/two_hosts.rs`), and leads `main` as the
  lease ends (`a_lead_that_left_is_followed_as_its_lease_ends` in
  `crates/sluice/src/host_process/tasks.rs`)
