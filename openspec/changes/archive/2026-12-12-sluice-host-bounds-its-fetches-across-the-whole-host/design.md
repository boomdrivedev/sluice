# Design

## Context

Each repository's asks of a remote go to its fetcher
(`crates/sluice/src/profiles/fetches.rs`), one for each repository and
remote in the process. The fetcher keeps the floor and the wait after
refusals in memory, on tokio's clock, and keeps the age of the copy in
`<common>/sluice-fetched/<remote>.json`, which the overview reads as
`copies`. Every call to a remote goes through `PushedRefs::call`
(`crates/sluice/src/profiles/pushed_refs.rs`), which takes the
repository's fetch lock for each try of a fetch, a file lock waited for
in steps of 20 ms for as long as a try may take, and reads the remote's
address afresh at each call.

`sluice-never-limits-a-host-to-one-host-process@b77d8a75ca15` lets a
host run more than one sluice host, one for each state folder. So a
bound held in one process's memory, or in one state folder, does not
hold the host.

The change `sluice-host-fetches-only-for-the-acts-it-names` on the same
bolt counts the wait after a refused fetch from that fetch's end. Both
changes edit the fetcher's `ask` and its record of the last call.

## Goals / Non-Goals

**Goals:**

- One hold of a remote host, and one bound of 4 reads, that every sluice
  host process of the user honours, and that a restart keeps.
- The floor and the wait resumed from what the host already keeps for
  each repository, so no fetch is made only because sluice host started
  again.
- Every test of these runs on tokio's paused clock, in the count.

**Non-Goals:**

- A bound on the forge's API: forge-allowance keeps its own pause.
- A bound on pushes: a push is the host's own write.
- Sharing the floor of one repository between two sluice host
  processes: the repository's fetch lock keeps one fetch of it at a
  time, as it does today.

## Decisions

### The hold and the slots are kept in the user's own directory

The user's own directory, `/tmp/sluice-<uid>` (`SLUICE_USER_SCRATCH`
where the tests name one), holds `fetching/`, the bound's slots, and
`fetch-holds/`, a file for each held remote host. Every sluice host
process of the user reaches it, whatever its state folder, and a
process restart keeps it.

- Not taken: the state folder, as forge-allowance keeps its pauses in
  `<state>/forge/pauses/`. Each sluice host has its own, so two of them
  would run 8 reads at once and each would meet a refusal for itself.
- Not taken: the process's memory alone. A restart forgets it, and
  another sluice host never sees it.
- Not taken: one folder for every user of the host. No folder lets
  every user write it safely, and a user's processes are the ones that
  share their credentials and so the remote's refusal. The claim's "on
  a host" is read as the user's processes on the host. The family runs
  one user on each host.

The binding names the directory to the fetchers and to `PushedRefs`,
as it names the checkouts' scratch root to `Places`, and a unit test
names a folder of its own. sluice makes `fetching/` and `fetch-holds/`
as it makes the checkouts' scratch, the user's alone. Where the user's
directory fails that check, a read of a remote takes no slot and reads
no hold, as before this change, and sluice host logs why one time;
sluice makes no checkout there either, and says so.

### The bound is 4 slot files, taken for each try

`fetching/1.lock` to `fetching/4.lock` are file locks. Each try of a
read of a remote, `Call::Fetch`, `Call::List` and `Call::Head`, takes
the first free slot after the repository's fetch lock, in steps of
20 ms for as long as a try may take, and lets it go when its git ends,
as `PushedRefs::fetching` does for the fetch lock. A try that finds no
slot within that time is a try the remote never judged
(`Attempt::Held`), which the retry policy tries again. A process that
runs under a fetch of sluice's own takes no slot, since it fetches
nothing. A push takes none.

The repository's lock comes first, so no try holds a slot while it
waits for its own repository, and every waiter takes the two in one
order.

- Not taken: an in-process counter. It does not hold across sluice host
  processes.
- Not taken: one file with a count in it. A process that dies leaves
  its count behind; the kernel lets a dead process's lock go.

### A hold is a file read before each call, written by the fetcher

`fetch-holds/<remote host>.json` holds the remote host, when the hold
ends, the remote's words, and the repository and remote whose fetch was
refused. The fetcher writes it when its call is refused for the sign-in
or the rate, to end when the refused repository's wait ends: its wait
after refusals in a row, or the named wait where longer. A hold that
ends later than the one standing replaces it; one that ends sooner
changes nothing.

The fetcher reads it before it makes a call. An ask that meets a hold
gets the refusal and leaves the fetcher's last call and its refusals in
a row as they were, since no call was made. Each try of a read of the
remote in `PushedRefs::call` reads it too, so a read made outside the
fetcher, a head fetched by its id or a listing, is held as well. Both
reads are of a file, and start no process. A hold that has ended reads
as none.

The answer during a hold is a `ReadRefused` with the remote's words, as
the refused repository's own answer is, so every reader that shows a
refusal shows it. sluice's words beside them name the remote host, the
refused repository and when the hold ends.

The remote host is the host of the remote's address as the host's
configuration holds it when the call begins: `github.com` for
`https://github.com/o/r`, `git@github.com:o/r.git` and
`ssh://git@github.com:22/o/r`, lower-cased, with no user and no port. A
path or a `file://` address names no remote host, and its refusal holds
its repository alone.

### Sign-in and rate are read from git's words alone

A refusal of the sign-in is one whose words hold `Authentication
failed`, `could not read Username`, `could not read Password`,
`Invalid username or password`, `Permission denied (publickey)`,
`error: 401` or `HTTP 401`. A refusal of the rate holds `error: 429`,
`HTTP 429` or `rate limit` in any case. Every other refusal holds its
repository alone.

- Not taken: the retry policy's list of refused credentials
  (`REFUSED`). It holds `not found`, 403 and 404, which GitHub answers a
  token that may not read one repository; one missing or renamed
  repository would then stop every repository on `github.com`.

### A named wait is read from the remote's words and honoured whole

A refusal names a wait where its words hold `Retry-After: <n>`, in
seconds, or `retry after <n>` or `try again in <n>` followed by
`second`, `seconds`, `minute` or `minutes`, in any case. The fetcher's
wait after the refusal is the longer of its wait after refusals in a
row and the named wait. The named wait is honoured whole, past the
minute, as forge-allowance honours `retry-after` whole, and as the
decision's item 4 says.

### The record of each fetch is the copy's file, grown

`<common>/sluice-fetched/<remote>.json` keeps, beside `began`, `ended`
and `refused`, the last fetch whether answered or refused,
`last_fetch: {began, ended}`, `refusals_in_a_row`, and
`named_wait_until`. The fetcher writes it at the end of each call, as it
writes the copy's times today. `copies` reads only its own fields, so
the overview's document does not change.

A fetcher made afresh reads the record and sets its last call and its
refusals in a row from it: each time on the wall clock becomes an
instant of tokio's clock that far before now. From then on the floor
and the wait are reckoned as for a call made in this process. A record
with no `last_fetch`, one written before this change, resumes nothing,
and the first ask makes its call, as today.

The record keeps both the start and the end of the last fetch, so the
wait resumes whether it is counted from the start, as on the bolt
today, or from the end, as the change
`sluice-host-fetches-only-for-the-acts-it-names` counts it. Whichever
of the two changes lands second keeps both times in the fetcher's last
call.

### The fetcher's wall time moves with tokio's clock

The fetcher reads the wall time from one `TokioClock`
(`crates/sluice/src/host_process/clock.rs`) for the process: the copy's
times, the record of the last fetch, the end of a hold and of a named
wait. A test that pauses tokio's clock and moves it then moves every
one of them, so the hold, the named wait and the restart are counted on
the paused clock as the floor is
(`the-runtime-flavour-is-chosen-in-main-and-tests-pause-tokios-clock`).

### The tests are the fetcher's, and the count runs them

The tests of the hold, the named wait and the restart drive the
fetcher with a call of the test's own, as the tests of the floor do,
with the holds' folder in the kit's state. The test of the bound runs
six asks on six threads against one slots folder, each call held on a
channel, and counts the most calls under way at one time, as
`an_ask_in_flight_joins_the_call` uses threads. The test of the push
takes the 4 slots itself and pushes through the fake transport.
`cli:count`'s filter names each of them, so each landing runs them
(`a-host-fetches-only-for-an-act-even-under-load@19964faff924`).

### Looking across the tools

On a host with sluice, sluice host alone fetches the clones (item 1 of
the decision), so the hold and the bound have one owner, and flume and
the runner keep none of their own. flume's fetch at a launch on a host
with no sluice keeps its floor alone (item 10), since no other fetcher
shares the host there. sluice's other host-wide hold is the forge's
API pause (forge-allowance). The git hold takes its shape: a file read
before each call, no call made to learn whether it ended, and the time
the remote names honoured whole. They stay apart, since GitHub counts
git's calls apart from its API's. The API's pause stays in the state
folder, so two sluice hosts of one user each meet it; moving it to the
user's directory would give it the git hold's reach, and no change
carries that yet.

## Risks / Trade-offs

- [`/tmp` is emptied when the machine starts again, and a hold with
  it] → The refused repository's own wait is kept in its record in the
  repository. Every other repository asks once and meets the refusal,
  which starts the hold again.
- [A named wait read from words that are not the remote's meaning holds
  the remote for long] → The answer to each act names when the hold
  ends. The words read are a short list, and each test names them.
- [A forge's words for its sign-in or rate that the lists lack] → That
  refusal holds its repository alone, as every refusal does before this
  change.
- [A git `429` is tried again within its call under the retry policy
  (remote-retry), so the hold starts only when the call ends] → The
  count's refused call that takes time to end holds the budget; a git
  `429` as an allowance's pause waits on a later change.
- [Polling the slots every 20 ms while more than 4 acts wait] → Each
  waiter polls for one try's time at most, and only acts wait.
- [The two changes on the bolt edit `ask` and the record of the last
  call] → The record keeps both times, so the second to land keeps both
  meanings.

## Migration Plan

Nothing to migrate. The slots, the holds and the record's new fields
are written at the first call after the change. An older sluice reads
the record's old fields and passes the new ones by, and makes no use of
`fetching/` or `fetch-holds/`.
